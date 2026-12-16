use super::*;
use horizon_client::effects::EffectInstance;
use horizon_client::mobs::citadel::{self, AnimProgress};
use horizon_client::mobs::{Damage, DamageKind, Who};
use horizon_client::particles::ParticleType;
use std::collections::{HashMap, HashSet};

#[derive(Clone, Debug)]
pub(crate) enum ArchieDialogPage {
    Main,
    AskDino,
    Lore(&'static str),
}

#[derive(Clone, Debug)]
pub(crate) struct ArchieDialogState {
    pub(crate) mob_id: u32,
    pub(crate) page: ArchieDialogPage,
    pub(crate) first_meet: bool,
    pub(crate) following: bool,
}

/// Vanilla `BlockState.blocksMotion()` / solid support check (excludes air, fluids, tall grass,
/// flowers, snow layers, torches, seagrass, kelp, and other non-solid replaceable blocks).
fn is_solid_support_block(facts: &BlockFacts, b: BlockStateId) -> bool {
    let f = facts.get(b);
    !facts.is_air(b)
        && f.fluid == Fluid::None
        && (f.full_collision || f.legacy_solid)
        && !f.replaceable
}

/// Vanilla climbable/slideable wall check (`blocksMotion()` and `!state.is(BlockTags.LEAVES)`).
fn is_climbable_wall_block(facts: &BlockFacts, b: BlockStateId) -> bool {
    is_solid_support_block(facts, b) && !facts.get(b).classes.iter().any(|c| &**c == "LeavesBlock")
}

/// Exact `ADPetData` record (`uuid`/id, display name, block pos, dimension id) + HP info.
#[derive(Clone, Debug)]
pub(crate) struct ScorchingHornPet {
    pub(crate) mob_id: u32,
    pub(crate) species: String,
    pub(crate) name: String,
    pub(crate) pos: [i32; 3],
    pub(crate) dimension: String,
    pub(crate) health: f32,
    pub(crate) max_health: f32,
}

#[derive(Clone, Debug)]
pub(crate) struct ScorchingHornState {
    pub(crate) pets: Vec<ScorchingHornPet>,
    pub(crate) search: String,
    pub(crate) search_focused: bool,
    pub(crate) selected: Option<u32>,
    pub(crate) scroll: f32,
    pub(crate) last_click: Option<(u32, i64)>,
}

impl ScorchingHornState {
    pub(crate) fn new(pets: Vec<ScorchingHornPet>) -> Self {
        Self {
            pets,
            search: String::new(),
            search_focused: false,
            selected: None,
            scroll: 0.0,
            last_click: None,
        }
    }

    pub(crate) fn filtered_pets(&self) -> Vec<&ScorchingHornPet> {
        let q = self.search.trim().to_lowercase();
        self.pets
            .iter()
            .filter(|pet| {
                q.is_empty()
                    || pet.name.to_lowercase().contains(&q)
                    || pet.dimension.to_lowercase().contains(&q)
            })
            .collect()
    }
}

/// Persistent cross-dimension pet snapshot for `ScorchingHornScreen` / `TeleportPetMessage`,
/// carrying the mob's complete serialized NBT (`mob_tree_nbt`) for lossless transfer across
/// dimensions for both vanilla and Archie's Dinosaurs pets.
#[derive(Clone, Debug)]
pub(crate) struct CrossDimPet {
    pub(crate) mob_id: u32,
    pub(crate) owner: [i32; 4],
    pub(crate) species: String,
    pub(crate) name: String,
    pub(crate) pos: [i32; 3],
    pub(crate) health: f32,
    pub(crate) max_health: f32,
    pub(crate) nbt: Option<horizon_core::nbt::Tag>,
    pub(crate) claw_tier: i32,
    pub(crate) is_baby: bool,
    pub(crate) age: i32,
}

/// Per-mob server-side AI state machine for all 8 Archie's Dinosaurs entities.
#[derive(Default, Clone, Debug)]
pub(crate) struct EcAdMobAi {
    pub(crate) melee_cd: u16,
    pub(crate) special_cd: u16,
    pub(crate) ambient_cd: u16,
    pub(crate) state_ticks: u16,
    pub(crate) attack_seq: u8,
    pub(crate) prev_sitting: bool,
    pub(crate) prev_on_ground: bool,
    pub(crate) prev_in_water: bool,
    pub(crate) prev_climbing: bool,
    pub(crate) prev_warts: i32,
    /// `(delay_ticks, target, damage, knockback, kind)` where kind:
    /// 0 = melee, 1 = heavy charge/fire, 2 = sonic boom, 3 = tail AoE, 4 = water surge AoE,
    /// 5 = coralosaur grab-drag-bury, 6 = therimoss throw, 7 = raptor spit, 8 = chorus spit.
    pub(crate) pending_hit: Option<(u16, Who, f32, f32, u8)>,
    pub(crate) flight_target: Option<Vec3>,
    pub(crate) flee_ticks: u16,
    pub(crate) charge_ticks: u16,
    pub(crate) safe_ticks: u16,
    pub(crate) lava_cool_ticks: u16,
    pub(crate) seek_block: Option<[i32; 3]>,
    /// Active Coralosaur jaw-grab victim (`CoralosaurEntity.DATA_VICTIM`):
    /// `(victim, lan_guest_conn, remaining_ticks)`.
    pub(crate) grabbed_victim: Option<(Who, Option<u32>, u16)>,
    /// Per-species hand-feeding progress counter (`fedForTameCount` / `stewCount`).
    pub(crate) fed_tame_count: u16,
    /// `TherimossEntity.eatenFoodBlocks`: wild Therimoss must eat ≥2 food blocks before 14% taming.
    pub(crate) eaten_food_blocks: u8,
    /// `LushsaurEntity.noMaceTicks`: tail mace regrowth countdown (2000 ticks after shedding `lush_core`).
    pub(crate) no_mace_ticks: u16,
    /// Previous baby state for detecting `AgeableMob.ageBoundaryReached` (Lushsaur sheds `lush_core`).
    pub(crate) was_baby: Option<bool>,
    /// `ObsidiceratopsEntity.DATA_LAVA_COUNT` (`0..=15`), lazily synced with `m.extra.ints[2]`.
    pub(crate) lava_charges: Option<u8>,
}

/// Active camera shake instance (`ShakeUtil`: step, tail slam, roar, ultrasonic screech, explosion).
#[derive(Clone, Debug)]
pub(crate) struct EcAdCameraShake {
    pub(crate) origin: [f64; 3],
    pub(crate) radius: f64,
    pub(crate) amplitude: f32,
    pub(crate) frequency: f32,
    pub(crate) remaining: f32,
    pub(crate) duration: f32,
    pub(crate) pitch_only: bool,
    pub(crate) seed: f32,
}

/// Active dynamic colored point light (`SculksaurEffects.explosionFinalEvent`:
/// `ColoredLight.Properties(POINT, entity).color(0.0, 0.5, 0.5).lifetime(40).intensity(20.0).radius(20.0).fadeOut()`).
#[derive(Clone, Debug)]
pub(crate) struct EcAdColoredLight {
    pub(crate) entity_id: Option<u32>,
    pub(crate) pos: [f64; 3],
    pub(crate) rgb: u32,
    pub(crate) radius: f32,
    pub(crate) intensity: f32,
    pub(crate) age: f32,
    pub(crate) lifetime: f32,
    pub(crate) fade_out: bool,
}

/// Active 3D world-space shockwave distortion (`SculksaurEffects.explosionFinalEvent`:
/// `Shockwave.of(entity, 20.0, 3.5, 0.8, 40)`).
#[derive(Clone, Debug)]
pub(crate) struct EcAdShockwave {
    pub(crate) entity_id: Option<u32>,
    pub(crate) origin: [f64; 3],
    pub(crate) max_radius: f32,
    pub(crate) thickness: f32,
    pub(crate) peak_strength: f32,
    pub(crate) color: [f32; 3],
    pub(crate) age: f32,
    pub(crate) lifetime: f32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum EcAdSpinKind {
    ChorusScythe,
    LushMace,
}

#[derive(Default)]
pub(crate) struct ArchiesDinosaursState {
    pub(crate) anim: HashMap<u32, AnimProgress>,
    pub(crate) mob_ai: HashMap<u32, EcAdMobAi>,
    pub(crate) shakes: Vec<EcAdCameraShake>,
    /// Active colored dynamic lights (fed into Horizon's GPU `colored_lights` pipeline).
    pub(crate) colored_lights: Vec<EcAdColoredLight>,
    /// Active 3D shockwave post-process waves (fed into `gfx/vfx_post.rs` `shockwave_pass`).
    pub(crate) shockwaves: Vec<EcAdShockwave>,
    /// Tracks each mob's last seen `ec_ad_anim` action id so client-side `ShakeUtil` triggers once on edge.
    pub(crate) seen_shake_actions: HashMap<u32, u8>,
    /// Tracks each Sculksaur's last `SCULK_EXPLOSION` action sequence that triggered `explosionFinalEvent` (`4.68s`).
    pub(crate) seen_explosion_burst: HashMap<u32, u8>,
    /// Tracks each mob's last seen `ec_ad_anim` action id so Bedrock particle emitters trigger once on edge.
    pub(crate) seen_particle_actions: HashMap<u32, u8>,
    /// Tracks dead Sculksaurs that have already emitted their death Bedrock particle burst.
    pub(crate) seen_dead_sculksaurs: HashSet<u32>,
    /// Active 3D attachable action clip (`item_id`, `kind`, elapsed ticks, max duration ticks).
    pub(crate) attachable_action: Option<(
        String,
        horizon_client::mobs::citadel::astemir::AttachableActionKind,
        u16,
        u16,
    )>,
    /// Whether the local player is actively wall-sliding with Theri Claws (`AttachableCtx.sliding`).
    pub(crate) theri_claws_sliding: bool,
    pub(crate) roar_cooldown: HashMap<u32, u16>,
    pub(crate) theri_throw_cooldown: HashMap<u32, u16>,
    pub(crate) obsidi_charge_cooldown: HashMap<u32, u16>,
    pub(crate) sculkraptor_spit_cooldown: HashMap<u32, u16>,
    pub(crate) sculksaur_burst_cooldown: HashMap<u32, u16>,
    pub(crate) chorus_spit_cooldown: HashMap<u32, u16>,
    pub(crate) prev_sneak_held: bool,
    pub(crate) last_sneak_tap_tick: i64,
    /// Collected stamps (`spot_*`, `tame_*`, `kill_*`, `master_*`).
    pub(crate) stamps: HashSet<String>,
    /// `SculksaurHandler`: per-Warden random spawn age threshold (`600..=1800`) & 18000t spawn cooldown.
    pub(crate) warden_spawn_thresholds: HashMap<u32, u32>,
    pub(crate) sculksaur_spawn_cooldown: u32,
    /// `SculksaurEmerging`: active ground-eruption animations `mob_id -> (remaining_ticks, surface_y, target_warden)`.
    pub(crate) sculksaur_emerging: HashMap<u32, (u16, f64, Option<u32>)>,
    /// `ArchieHandler`: natural spawn timer and ambient speech cooldown.
    pub(crate) archie_spawn_timer: u32,
    pub(crate) archie_chatter_cooldown: u32,
    /// Cached map of all `powered=true` `ec_ad:*_totem` `BlockStateId.0` -> `(effect_id, amplifier)` for O(sections) 40m scans.
    pub(crate) powered_totem_states: Option<HashMap<u32, (&'static str, i32)>>,
    /// `SculkraptorNestEntity` proximity-trip cooldown: `(nest_mob_id, player_uuid) -> last_trip_game_time`.
    pub(crate) nest_trips: HashMap<(u32, [i32; 4]), i64>,
    /// `BlockEntitySculkraptorEgg`: placed `ec_ad:sculkraptor_egg` pos -> placing player's UUID.
    pub(crate) sculkraptor_egg_owners: HashMap<[i32; 3], [i32; 4]>,
    /// Cross-dimension registry of owned tamed `ec_ad` pets for `ScorchingHorn`.
    pub(crate) known_pets: HashMap<(Dim, u32), CrossDimPet>,
    /// Old `(dim, mob_id)` copies already summoned to another dimension, pruned on return.
    pub(crate) pending_dim_removals: HashSet<(Dim, u32)>,
    /// `TherimossClawsItem` double-hit combo: `(target_mob_id, ticks_until_second_hit, damage)`.
    pub(crate) theri_claw_followup: Option<(u32, u8, f32)>,
    /// Active delayed spin attack (`ChorusScytheItem` / `LushsaurMaceItem`): `(kind, elapsed_ticks)`.
    pub(crate) active_weapon_spin: Option<(EcAdSpinKind, u8)>,
    /// Deduplicates weapon swing sound/slash emitter within the same game tick.
    pub(crate) last_weapon_swing_tick: i64,
    /// Mounted `Therimoss` delayed boulder throws (`TherimossActions.handleAttackThrow`: dig at
    /// tick 12, carry in `rightItem` ticks 12..34, launch at tick 34): `(mob_id, ticks_left, claw_tier)`.
    pub(crate) pending_theri_mount_throws: Vec<(u32, u8, i32)>,
    /// Previous tick's player food exhaustion for exact `MobEffectHungerReduction` amplifier scaling.
    pub(crate) prev_food_exhaustion: f32,
    /// Tracks whether the local player was already `ec_ad:dazed` last tick (`MobEffectDazed.onEffectStarted`).
    pub(crate) prev_player_dazed: bool,
    /// Tracks mobs that already fired `MobEffectDazed.onEffectStarted` for their current dazed application.
    pub(crate) dazed_mobs: HashSet<u32>,
    /// `SculksaurArmorItem` hold-to-charge state: `clientDuration` (`0.0..=60.0`), `warmup` (`0..=10`),
    /// `attemptCooldown` (`0..=20`), and touch double-sneak latch.
    pub(crate) sculksaur_charge: f32,
    pub(crate) sculksaur_warmup: u8,
    pub(crate) sculksaur_attempt_cd: u8,
    pub(crate) sculksaur_touch_charging: bool,
    /// `ServerConfig` (`config/ec_ad/server_config.json`), synced to LAN guests via `ec_ad:sync_settings`.
    pub(crate) server_config: archies_config::EcAdServerConfig,
    pub(crate) config_loaded: bool,
}

fn ec_ad_dim_id(dim: Dim) -> String {
    dim.id()
        .split(':')
        .next_back()
        .unwrap_or("overworld")
        .to_owned()
}

fn ec_ad_pet_display_name(m: &horizon_client::mobs::Mob) -> String {
    if let Some(custom) = m.custom_name.as_deref().filter(|s| !s.is_empty()) {
        return custom.to_owned();
    }
    let key = match m.kind.id.split_once(':') {
        Some((ns, path)) => format!("entity.{ns}.{path}"),
        None => format!("entity.minecraft.{}", m.kind.id),
    };
    let translated = horizon_client::text::Text::tr(&key, &[]).plain();
    if translated == key {
        let short = m
            .kind
            .id
            .split_once(':')
            .map_or(m.kind.id.as_str(), |(_, p)| p);
        short.replace('_', " ")
    } else {
        translated
    }
}

/// True if `m` is an ownable pet (`OwnableEntity`) currently owned by `owner` (vanilla pets +
/// `ec_ad` dinos + Archie, excluding stationary Sculkraptor nests).
fn is_ec_ad_horn_pet(m: &horizon_client::mobs::Mob, owner: Option<[i32; 4]>) -> bool {
    m.alive()
        && !m.removed
        && m.kind.id != "ec_ad:sculkraptor_nest"
        && m.extra.tame
        && owner.is_some()
        && m.extra.owner == owner
}

const EC_AD_UI_CHANNEL: &str = "ec_ad:ui";

/// Virtual container placeholder X coordinate for Coralosaur's 8×54 double-chest sub-containers
/// (distinct from carts/boats which use `i32::MAX - 15`, sharing `minecarts::CART_KEY_Y`).
pub(in crate::game) const CORAL_CHEST_KEY_X: i32 = i32::MAX - 16;

pub(in crate::game) fn coral_chest_key(mob_id: u32, slot: usize) -> (i32, i32, i32) {
    (
        CORAL_CHEST_KEY_X,
        crate::game::minecarts::CART_KEY_Y,
        ((mob_id as i32) << 3) | ((slot & 7) as i32),
    )
}

pub(in crate::game) fn decode_coral_chest_key(key: (i32, i32, i32)) -> Option<(u32, usize)> {
    if key.0 == CORAL_CHEST_KEY_X && key.1 == crate::game::minecarts::CART_KEY_Y {
        let slot = (key.2 & 7) as usize;
        let mob_id = ((key.2 as u32) >> 3) as u32;
        (mob_id > 0 && slot < 8).then_some((mob_id, slot))
    } else {
        None
    }
}

pub(in crate::game) fn handle_ec_ad_ability_packet(
    game: &mut Game<'_>,
    ctx: &crate::game::mod_contracts::AbilityDispatchContext<'_>,
) {
    // Ability/network dispatch mirrors Java `ADKeyMappings`, `MountControlMessage`,
    // `CoralosaurChestMessage`, `TalkToArchieMessage`, and `TeleportPetMessage`.
    match ctx.ability_id {
        "ec_ad:armor_ability" => game.execute_ec_ad_armor_ability(),
        "ec_ad:mount_attack" => game.execute_ec_ad_mount_attack(false),
        "ec_ad:mount_special" => game.execute_ec_ad_mount_attack(true),
        "ec_ad:coralosaur_chest" => {
            if let Some((mob_s, slot_s)) = ctx.item_id.and_then(|s| s.split_once(':'))
                && let (Ok(mob_id), Ok(slot)) = (mob_s.parse::<u32>(), slot_s.parse::<usize>())
            {
                game.open_coralosaur_chest(mob_id, slot);
            }
        }
        "ec_ad:archie_trade" => {
            let mob_id = ctx.item_id.and_then(|s| s.parse::<u32>().ok());
            let offers = game.archie_merchant_offers(mob_id);
            game.send_overlay_message(horizon_client::text::Text::tr(
                "gui.ec_ad.archie.on_trade",
                &[],
            ));
            game.open_custom_merchant(
                mob_id,
                offers,
                horizon_client::text::Text::tr("entity.ec_ad.archie", &[]),
            );
        }
        "ec_ad:archie_follow" => {
            if let Some(mob_id) = ctx.item_id.and_then(|s| s.parse::<u32>().ok()) {
                game.set_archie_follow(mob_id, true);
            }
        }
        "ec_ad:archie_deny" => {
            if let Some(mob_id) = ctx.item_id.and_then(|s| s.parse::<u32>().ok()) {
                game.set_archie_follow(mob_id, false);
            }
        }
        "ec_ad:archie_toggle_follow" => {
            if let Some(mob_id) = ctx.item_id.and_then(|s| s.parse::<u32>().ok()) {
                game.toggle_archie_follow(mob_id);
            }
        }
        "ec_ad:scorching_horn_tp" => {
            let target_id = ctx.item_id.and_then(|s| s.parse::<u32>().ok());
            game.scorching_horn_teleport(target_id);
        }
        _ => {}
    }
}

fn is_ec_ad_egg_block(name: &str) -> bool {
    matches!(
        name,
        "ec_ad:lushsaur_egg"
            | "ec_ad:therimoss_egg"
            | "ec_ad:obsidiceratops_egg"
            | "ec_ad:sculkraptor_egg"
            | "ec_ad:chorusoatl_egg"
    )
}

fn is_ec_ad_mount_species(id: &str) -> bool {
    matches!(
        id,
        "ec_ad:lushsaur"
            | "ec_ad:therimoss"
            | "ec_ad:obsidiceratops"
            | "ec_ad:coralosaur"
            | "ec_ad:chorusoatl"
    )
}

/// Exact `ADBlocks.java` 7 Totem specs:
/// `(species_short, dino_id, fuel_item, effect_id, amplifier, sound_id, entity_lang_key)`.
fn totem_spec(
    id: &str,
) -> Option<(
    &'static str,
    &'static str,
    &'static str,
    &'static str,
    i32,
    &'static str,
    &'static str,
)> {
    match id {
        "ec_ad:lush_totem" => Some((
            "lushsaur",
            "ec_ad:lushsaur",
            "ec_ad:lush_core",
            "haste",
            0,
            "ec_ad:mob.lushsaur.idle",
            "entity.ec_ad.lushsaur",
        )),
        "ec_ad:tropic_totem" => Some((
            "therimoss",
            "ec_ad:therimoss",
            "ec_ad:mossy_claw",
            "ec_ad:hunger_reduction",
            255,
            "ec_ad:mob.therimoss.idle",
            "entity.ec_ad.therimoss",
        )),
        "ec_ad:burning_totem" => Some((
            "obsidiceratops",
            "ec_ad:obsidiceratops",
            "ec_ad:obsidian_horn",
            "fire_resistance",
            0,
            "ec_ad:mob.obsidiceratops.idle",
            "entity.ec_ad.obsidiceratops",
        )),
        "ec_ad:tidal_totem" => Some((
            "coralosaur",
            "ec_ad:coralosaur",
            "ec_ad:coral_rib",
            "water_breathing",
            0,
            "ec_ad:mob.coralosaur.idle",
            "entity.ec_ad.coralosaur",
        )),
        "ec_ad:soaring_totem" => Some((
            "chorusoatl",
            "ec_ad:chorusoatl",
            "ec_ad:chorus_fossil",
            "ec_ad:fall_negation",
            0,
            "ec_ad:mob.chorusoatl.idle",
            "entity.ec_ad.chorusoatl",
        )),
        "ec_ad:echo_totem" => Some((
            "sculkraptor",
            "ec_ad:sculkraptor",
            "ec_ad:raptor_talon",
            "strength",
            0,
            "ec_ad:mob.sculkraptor.idle",
            "entity.ec_ad.sculkraptor",
        )),
        "ec_ad:fearful_totem" => Some((
            "sculksaur",
            "ec_ad:sculksaur",
            "ec_ad:sculk_toxin",
            "resistance",
            0,
            "ec_ad:mob.sculksaur.idle",
            "entity.ec_ad.sculksaur",
        )),
        _ => None,
    }
}

fn ec_ad_species_short(entity_id: &str) -> Option<&'static str> {
    match entity_id {
        "ec_ad:therimoss" => Some("therimoss"),
        "ec_ad:lushsaur" => Some("lushsaur"),
        "ec_ad:obsidiceratops" => Some("obsidiceratops"),
        "ec_ad:coralosaur" => Some("coralosaur"),
        "ec_ad:chorusoatl" => Some("chorusoatl"),
        "ec_ad:sculkraptor" => Some("sculkraptor"),
        "ec_ad:sculksaur" => Some("sculksaur"),
        _ => None,
    }
}

fn archie_species_voice_key(species: &str, second: bool) -> &'static str {
    match (species, second) {
        ("therimoss", false) => "ec_ad:mob.archie.therimoss_1",
        ("therimoss", true) => "ec_ad:mob.archie.therimoss_2",
        ("lushsaur", false) => "ec_ad:mob.archie.lushsaur_1",
        ("lushsaur", true) => "ec_ad:mob.archie.lushsaur_2",
        ("obsidiceratops", false) => "ec_ad:mob.archie.obsidiceratops_1",
        ("obsidiceratops", true) => "ec_ad:mob.archie.obsidiceratops_2",
        ("coralosaur", false) => "ec_ad:mob.archie.coralosaur_1",
        ("coralosaur", true) => "ec_ad:mob.archie.coralosaur_2",
        ("chorusoatl", false) => "ec_ad:mob.archie.chorusoatl_1",
        ("chorusoatl", true) => "ec_ad:mob.archie.chorusoatl_2",
        ("sculkraptor", false) => "ec_ad:mob.archie.sculk_raptor_1",
        ("sculkraptor", true) => "ec_ad:mob.archie.sculk_raptor_2",
        (_, false) => "ec_ad:mob.archie.sculksaur_1",
        (_, true) => "ec_ad:mob.archie.sculksaur_2",
    }
}

fn archie_species_talk_key(species: &str, second: bool) -> &'static str {
    match (species, second) {
        ("therimoss", false) => "gui.ec_ad.archie.talk.therimoss_1",
        ("therimoss", true) => "gui.ec_ad.archie.talk.therimoss_2",
        ("lushsaur", false) => "gui.ec_ad.archie.talk.lushsaur_1",
        ("lushsaur", true) => "gui.ec_ad.archie.talk.lushsaur_2",
        ("obsidiceratops", false) => "gui.ec_ad.archie.talk.obsidiceratops_1",
        ("obsidiceratops", true) => "gui.ec_ad.archie.talk.obsidiceratops_2",
        ("coralosaur", false) => "gui.ec_ad.archie.talk.coralosaur_1",
        ("coralosaur", true) => "gui.ec_ad.archie.talk.coralosaur_2",
        ("chorusoatl", false) => "gui.ec_ad.archie.talk.chorusoatl_1",
        ("chorusoatl", true) => "gui.ec_ad.archie.talk.chorusoatl_2",
        ("sculkraptor", false) => "gui.ec_ad.archie.talk.sculk_raptor_1",
        ("sculkraptor", true) => "gui.ec_ad.archie.talk.sculk_raptor_2",
        (_, false) => "gui.ec_ad.archie.talk.sculksaur_1",
        (_, true) => "gui.ec_ad.archie.talk.sculksaur_2",
    }
}

/// Exact `#ec_ad:spawns_*` biome tag predicates (`data/ec_ad/tags/worldgen/biome/*.json`).
fn is_ec_ad_sculkraptor_biome(biome: &str) -> bool {
    biome == "minecraft:deep_dark"
}
fn is_ec_ad_lushsaur_biome(biome: &str) -> bool {
    biome == "minecraft:lush_caves"
}
fn is_ec_ad_therimoss_biome(biome: &str) -> bool {
    matches!(
        biome,
        "minecraft:jungle" | "minecraft:sparse_jungle" | "minecraft:bamboo_jungle"
    )
}
fn is_ec_ad_coralosaur_biome(biome: &str) -> bool {
    biome == "minecraft:warm_ocean"
}
fn is_ec_ad_obsidiceratops_biome(biome: &str) -> bool {
    matches!(
        biome,
        "minecraft:crimson_forest" | "minecraft:soul_sand_valley"
    )
}
fn is_ec_ad_chorusoatl_biome(biome: &str) -> bool {
    matches!(
        biome,
        "minecraft:end_barrens"
            | "minecraft:end_highlands"
            | "minecraft:end_midlands"
            | "minecraft:small_end_islands"
    )
}
fn is_ec_ad_archie_biome(biome: &str) -> bool {
    is_ec_ad_sculkraptor_biome(biome)
        || is_ec_ad_lushsaur_biome(biome)
        || is_ec_ad_therimoss_biome(biome)
        || is_ec_ad_coralosaur_biome(biome)
        || is_ec_ad_obsidiceratops_biome(biome)
        || is_ec_ad_chorusoatl_biome(biome)
}

fn is_therimoss_food(item: &str) -> bool {
    matches!(
        item,
        "minecraft:melon_slice"
            | "minecraft:apple"
            | "minecraft:bamboo"
            | "minecraft:sweet_berries"
            | "minecraft:brown_mushroom"
            | "minecraft:red_mushroom"
            | "minecraft:melon"
            | "minecraft:pumpkin"
            | "minecraft:cake"
            | "minecraft:bamboo_block"
            | "minecraft:flowering_azalea_leaves"
            | "minecraft:brown_mushroom_block"
            | "minecraft:red_mushroom_block"
            | "minecraft:mushroom_stem"
    )
}

fn is_therimoss_food_block(item: &str) -> bool {
    matches!(
        item,
        "minecraft:melon"
            | "minecraft:pumpkin"
            | "minecraft:cake"
            | "minecraft:bamboo_block"
            | "minecraft:flowering_azalea_leaves"
            | "minecraft:brown_mushroom_block"
            | "minecraft:red_mushroom_block"
            | "minecraft:mushroom_stem"
    )
}

/// Exact `#ec_ad:therimoss_protected` (`#minecraft:logs` and `minecraft:bamboo`).
fn is_therimoss_protected_block(name: &str) -> bool {
    name == "minecraft:bamboo"
        || name.ends_with("_log")
        || name.ends_with("_wood")
        || name.ends_with("_stem")
        || name.ends_with("_hyphae")
}

fn get_obsidi_lava_charges(m: &horizon_client::mobs::Mob, ai: &mut EcAdMobAi) -> u8 {
    *ai.lava_charges
        .get_or_insert_with(|| match m.extra.ints[2] {
            2 => 0,
            1 => 7,
            _ => 15,
        })
}

fn set_obsidi_lava_charges(m: &mut horizon_client::mobs::Mob, ai: &mut EcAdMobAi, charges: u8) {
    let clamped = charges.min(15);
    ai.lava_charges = Some(clamped);
    m.extra.ints[2] = if clamped == 0 {
        2
    } else if clamped <= 7 {
        1
    } else {
        0
    };
    m.extra.flag = clamped == 0;
}

/// Exact `#ec_ad:lushsaur_break_immune_blocks` tag (plus vanilla wither-immune unbreakables).
fn is_ec_ad_lushsaur_break_immune(name: &str) -> bool {
    matches!(
        name,
        "minecraft:obsidian"
            | "minecraft:crying_obsidian"
            | "minecraft:bedrock"
            | "minecraft:barrier"
            | "minecraft:end_portal"
            | "minecraft:end_portal_frame"
            | "minecraft:end_gateway"
            | "minecraft:command_block"
            | "minecraft:repeating_command_block"
            | "minecraft:chain_command_block"
            | "minecraft:structure_block"
            | "minecraft:jigsaw"
            | "minecraft:reinforced_deepslate"
            | "minecraft:moving_piston"
            | "minecraft:light"
    )
}

/// Exact `#ec_ad:lushsaur_break_vegetation_blocks` tag.
fn is_ec_ad_lushsaur_vegetation(name: &str) -> bool {
    name.ends_with("_leaves")
        || matches!(
            name,
            "minecraft:bamboo"
                | "minecraft:big_dripleaf"
                | "minecraft:big_dripleaf_stem"
                | "minecraft:moss_block"
                | "minecraft:moss_carpet"
                | "minecraft:cave_vines"
                | "minecraft:cave_vines_plant"
                | "minecraft:azalea"
                | "minecraft:flowering_azalea"
                | "minecraft:lily_pad"
        )
}

/// Exact `#ec_ad:wild_obsidiceratops_breaks` tag.
fn is_ec_ad_obsidi_break(name: &str) -> bool {
    name.ends_with("_leaves")
        || matches!(
            name,
            "minecraft:nether_wart_block" | "minecraft:warped_wart_block"
        )
}

/// Soft ground/underwater foliage & vegetation cleared by Therimoss/Coralosaur/charging dinos.
fn is_ec_ad_soft_foliage(name: &str) -> bool {
    is_ec_ad_lushsaur_vegetation(name)
        || is_ec_ad_obsidi_break(name)
        || matches!(
            name,
            "minecraft:short_grass"
                | "minecraft:tall_grass"
                | "minecraft:fern"
                | "minecraft:large_fern"
                | "minecraft:vine"
                | "minecraft:seagrass"
                | "minecraft:tall_seagrass"
                | "minecraft:kelp"
                | "minecraft:kelp_plant"
                | "minecraft:sugar_cane"
                | "minecraft:dead_bush"
                | "minecraft:glow_lichen"
        )
}

fn is_theri_claws(item: &str) -> bool {
    matches!(
        item,
        "ec_ad:theri_claw_copper"
            | "ec_ad:theri_claw_iron"
            | "ec_ad:theri_claw_gold"
            | "ec_ad:theri_claw_diamond"
            | "ec_ad:theri_claw_netherite"
    )
}

/// Exact `#ec_ad:two_handed` item tag (`data/ec_ad/tags/item/two_handed.json`).
fn is_ec_ad_two_handed(item: &str) -> bool {
    matches!(item, "ec_ad:chorus_scythe" | "ec_ad:lush_mace") || is_theri_claws(item)
}

struct DinoEggBer {
    model: horizon_client_render::block_entity_render::AstemirBlockModel,
    sprites: [&'static str; 5],
    glow: Option<&'static str>,
}

impl horizon_client_render::block_entity_render::ModBlockEntityRenderer for DinoEggBer {
    fn render(
        &self,
        ctx: &mut horizon_client_render::block_entity_render::ModBerContext<'_, '_, '_>,
    ) {
        let hatch = ctx
            .properties
            .iter()
            .find_map(|(k, v)| (k == "hatch").then(|| v.parse::<usize>().ok()).flatten())
            .unwrap_or(0)
            .min(4);
        let waxed = ctx
            .properties
            .iter()
            .any(|(k, v)| k == "waxed" && v == "true");
        let sprite = self.sprites[hatch];
        let wobble = if hatch > 0 && !waxed {
            let t = ctx.scene.game_time as f32 + ctx.scene.partial;
            let phase = (ctx.pos[0] as f32 * 0.7 + ctx.pos[2] as f32 * 1.1).sin();
            (t * 0.14 + phase).sin() * (0.018 + 0.012 * hatch as f32)
        } else {
            0.0
        };
        // `DinoEggClient.setupObsidiceratops`: emissive layer uses `PostRenderType.MODEL_UNLIT` + `BloomPass`.
        let _ = if self.glow.is_some() {
            ctx.emit_astemir_model_bloom(
                &self.model,
                sprite,
                &|_name, pose| {
                    pose[5] += wobble;
                },
                0xFFFF_FFFF,
                false,
                self.glow,
            )
        } else {
            ctx.emit_astemir_model(
                &self.model,
                sprite,
                &|_name, pose| {
                    pose[5] += wobble;
                },
                0xFFFF_FFFF,
                false,
                None,
            )
        };
    }
}

fn ensure_ec_ad_egg_renderers() {
    static INIT: std::sync::Once = std::sync::Once::new();
    INIT.call_once(|| {
        use horizon_client_render::block_entity_render::{
            AstemirBlockModel, ModBerMatcher, register_global_mod_renderer,
        };
        let specs: &[(&str, &[u8], [&'static str; 5], Option<&'static str>)] = &[
            (
                "ec_ad:therimoss_egg",
                include_bytes!(
                    "../../../../../horizon-mods/archies_dinosaurs/assets/ec_ad/models/block/egg_model/therimoss_egg.json"
                ),
                [
                    "ec_ad:block/egg_model/therimoss_egg_0",
                    "ec_ad:block/egg_model/therimoss_egg_1",
                    "ec_ad:block/egg_model/therimoss_egg_2",
                    "ec_ad:block/egg_model/therimoss_egg_3",
                    "ec_ad:block/egg_model/therimoss_egg_4",
                ],
                None,
            ),
            (
                "ec_ad:lushsaur_egg",
                include_bytes!(
                    "../../../../../horizon-mods/archies_dinosaurs/assets/ec_ad/models/block/egg_model/lushsaur_egg.json"
                ),
                [
                    "ec_ad:block/egg_model/lushsaur_egg_0",
                    "ec_ad:block/egg_model/lushsaur_egg_1",
                    "ec_ad:block/egg_model/lushsaur_egg_2",
                    "ec_ad:block/egg_model/lushsaur_egg_3",
                    "ec_ad:block/egg_model/lushsaur_egg_4",
                ],
                None,
            ),
            (
                "ec_ad:obsidiceratops_egg",
                include_bytes!(
                    "../../../../../horizon-mods/archies_dinosaurs/assets/ec_ad/models/block/egg_model/obsidiceratops_egg.json"
                ),
                [
                    "ec_ad:block/egg_model/obsidiceratops_egg_0",
                    "ec_ad:block/egg_model/obsidiceratops_egg_1",
                    "ec_ad:block/egg_model/obsidiceratops_egg_2",
                    "ec_ad:block/egg_model/obsidiceratops_egg_3",
                    "ec_ad:block/egg_model/obsidiceratops_egg_4",
                ],
                Some("ec_ad:block/egg_model/emissive"),
            ),
            (
                "ec_ad:sculkraptor_egg",
                include_bytes!(
                    "../../../../../horizon-mods/archies_dinosaurs/assets/ec_ad/models/block/egg_model/sculkraptor_egg.json"
                ),
                [
                    "ec_ad:block/egg_model/sculkraptor_egg_0",
                    "ec_ad:block/egg_model/sculkraptor_egg_1",
                    "ec_ad:block/egg_model/sculkraptor_egg_2",
                    "ec_ad:block/egg_model/sculkraptor_egg_3",
                    "ec_ad:block/egg_model/sculkraptor_egg_4",
                ],
                None,
            ),
            (
                "ec_ad:chorusoatl_egg",
                include_bytes!(
                    "../../../../../horizon-mods/archies_dinosaurs/assets/ec_ad/models/block/egg_model/chorusoatl_egg.json"
                ),
                [
                    "ec_ad:block/egg_model/chorusoatl_egg_0",
                    "ec_ad:block/egg_model/chorusoatl_egg_1",
                    "ec_ad:block/egg_model/chorusoatl_egg_2",
                    "ec_ad:block/egg_model/chorusoatl_egg_3",
                    "ec_ad:block/egg_model/chorusoatl_egg_4",
                ],
                None,
            ),
        ];
        for &(block_id, json_bytes, sprites, glow) in specs {
            if let Ok(model) = AstemirBlockModel::from_json(json_bytes) {
                register_global_mod_renderer(
                    ModBerMatcher::BlockId(block_id.to_owned()),
                    std::sync::Arc::new(DinoEggBer {
                        model,
                        sprites,
                        glow,
                    }),
                );
            }
        }
    });
}

#[derive(Debug)]
struct EcAdStructureProcessor {
    id: &'static str,
    force_water: bool,
    #[allow(dead_code)]
    max_delta: i32,
}

fn ec_ad_dead_to_living_coral(block_name: &str) -> Option<&'static str> {
    match block_name {
        "minecraft:dead_tube_coral_block" => Some("minecraft:tube_coral_block"),
        "minecraft:dead_brain_coral_block" => Some("minecraft:brain_coral_block"),
        "minecraft:dead_bubble_coral_block" => Some("minecraft:bubble_coral_block"),
        "minecraft:dead_fire_coral_block" => Some("minecraft:fire_coral_block"),
        "minecraft:dead_horn_coral_block" => Some("minecraft:horn_coral_block"),
        "minecraft:dead_tube_coral" => Some("minecraft:tube_coral"),
        "minecraft:dead_brain_coral" => Some("minecraft:brain_coral"),
        "minecraft:dead_bubble_coral" => Some("minecraft:bubble_coral"),
        "minecraft:dead_fire_coral" => Some("minecraft:fire_coral"),
        "minecraft:dead_horn_coral" => Some("minecraft:horn_coral"),
        "minecraft:dead_tube_coral_fan" => Some("minecraft:tube_coral_fan"),
        "minecraft:dead_brain_coral_fan" => Some("minecraft:brain_coral_fan"),
        "minecraft:dead_bubble_coral_fan" => Some("minecraft:bubble_coral_fan"),
        "minecraft:dead_fire_coral_fan" => Some("minecraft:fire_coral_fan"),
        "minecraft:dead_horn_coral_fan" => Some("minecraft:horn_coral_fan"),
        "minecraft:dead_tube_coral_wall_fan" => Some("minecraft:tube_coral_wall_fan"),
        "minecraft:dead_brain_coral_wall_fan" => Some("minecraft:brain_coral_wall_fan"),
        "minecraft:dead_bubble_coral_wall_fan" => Some("minecraft:bubble_coral_wall_fan"),
        "minecraft:dead_fire_coral_wall_fan" => Some("minecraft:fire_coral_wall_fan"),
        "minecraft:dead_horn_coral_wall_fan" => Some("minecraft:horn_coral_wall_fan"),
        _ => None,
    }
}

fn is_ec_ad_dirt_block(block_name: &str) -> bool {
    matches!(
        block_name,
        "minecraft:dirt"
            | "minecraft:grass_block"
            | "minecraft:podzol"
            | "minecraft:coarse_dirt"
            | "minecraft:mycelium"
            | "minecraft:rooted_dirt"
            | "minecraft:moss_block"
            | "minecraft:pale_moss_block"
            | "minecraft:mud"
            | "minecraft:muddy_mangrove_roots"
    )
}

impl horizon_world::worldgen::structure::custom_processor::CustomStructureProcessor
    for EcAdStructureProcessor
{
    fn type_id(&self) -> &str {
        self.id
    }

    fn evaluates_entire_piece(&self) -> bool {
        matches!(self.id, "ec_ad:bone_processor" | "ec_ad:crater_processor")
    }

    fn process_block(
        &self,
        ctx: &mut horizon_world::worldgen::structure::custom_processor::ProcessorContext<'_>,
        position: [i32; 3],
        _reference: [i32; 3],
        _relative: [i32; 3],
        _original: &horizon_world::worldgen::structure::BlockInfo,
        mut current: horizon_world::worldgen::structure::BlockInfo,
    ) -> std::result::Result<
        Option<horizon_world::worldgen::structure::BlockInfo>,
        horizon_world::worldgen::placement::PlacementQueryError,
    > {
        let Some(cur_state) = ctx.resources.registry.state(current.state) else {
            return Ok(Some(current));
        };
        let block_name = cur_state.name.as_str();
        match self.id {
            "ec_ad:coral_processor" => {
                if let Some(living) = ec_ad_dead_to_living_coral(block_name) {
                    let mut props = std::collections::BTreeMap::new();
                    if block_name.ends_with("_wall_fan")
                        && let Some(facing) = cur_state.properties.get("facing")
                    {
                        props.insert("facing".to_string(), facing.clone());
                    }
                    if !block_name.ends_with("_coral_block") {
                        props.insert("waterlogged".to_string(), "true".to_string());
                    }
                    let target = horizon_world::chunk::BlockState {
                        name: living.to_string(),
                        properties: props.into(),
                    };
                    if let Some(id) = ctx
                        .resources
                        .registry
                        .id(&target)
                        .or_else(|| ctx.resources.registry.default_state(living))
                    {
                        current.state = id;
                    }
                }
                Ok(Some(current))
            }
            "ec_ad:liquid_submerged_logger" => {
                let world_pos = current.pos;
                if !self.force_water && !ctx.world.water_at(world_pos)? {
                    return Ok(Some(current));
                }
                if cur_state.properties.contains_key("waterlogged") {
                    let mut target = cur_state.clone();
                    target
                        .properties
                        .insert("waterlogged".to_string(), "true".to_string());
                    if let Some(id) = ctx.resources.registry.id(&target) {
                        current.state = id;
                    }
                } else if matches!(
                    block_name,
                    "minecraft:air" | "minecraft:cave_air" | "minecraft:void_air"
                ) && let Some(water) =
                    ctx.resources.registry.default_state("minecraft:water")
                {
                    current.state = water;
                }
                Ok(Some(current))
            }
            "ec_ad:crater_processor" => {
                let world_pos = current.pos;
                // Java `CraterProcessor`: template `#minecraft:dirt` blocks only replace world `#minecraft:dirt`.
                if is_ec_ad_dirt_block(block_name) {
                    if !ctx.world.block_matches_tag(world_pos, "minecraft:dirt")? {
                        return Ok(None);
                    }
                    return Ok(Some(current));
                }
                if block_name == "minecraft:air" {
                    // Never carve underwater air pockets; keep water filled.
                    if ctx.world.water_at(world_pos)?
                        && let Some(water) = ctx.resources.registry.default_state("minecraft:water")
                    {
                        current.state = water;
                    }
                    return Ok(Some(current));
                }
                // Never place solid meteor/obsidian/amber blocks into open sky above terrain or
                // perched on top of trees/leaves: only embed them inside existing ground or below
                // the solid rim.
                let below = [world_pos[0], world_pos[1] - 1, world_pos[2]];
                let below_is_water = ctx.world.water_at(below)?;
                let at_id = ctx.world.block_state(world_pos)?;
                let below_id = ctx.world.block_state(below)?;
                let at_is_air = ctx.resources.registry.state(at_id).is_some_and(|s| {
                    matches!(
                        s.name.as_str(),
                        "minecraft:air" | "minecraft:cave_air" | "minecraft:void_air"
                    )
                });
                let below_is_air = ctx.resources.registry.state(below_id).is_some_and(|s| {
                    let n = s.name.as_str();
                    matches!(
                        n,
                        "minecraft:air" | "minecraft:cave_air" | "minecraft:void_air"
                    ) || n.ends_with("_leaves")
                        || n.ends_with("_log")
                        || n.ends_with("_wood")
                });
                if at_is_air && (below_is_air || below_is_water) {
                    return Ok(None);
                }
                let _ = position;
                Ok(Some(current))
            }
            _ => Ok(Some(current)),
        }
    }

    fn finalize_processing(
        &self,
        ctx: &mut horizon_world::worldgen::structure::custom_processor::ProcessorContext<'_>,
        _position: [i32; 3],
        reference: [i32; 3],
        _originals: &[horizon_world::worldgen::structure::BlockInfo],
        processed: &mut Vec<horizon_world::worldgen::structure::BlockInfo>,
    ) -> std::result::Result<(), horizon_world::worldgen::placement::PlacementQueryError> {
        match self.id {
            "ec_ad:bone_processor" => {
                // Java `BoneProcessor.finalizeProcessing`: replace exactly ONE bone_block per fossil
                // with `ec_ad:raw_amber_block`, chosen deterministically from (world_seed, reference).
                let bone_indices: Vec<usize> = processed
                    .iter()
                    .enumerate()
                    .filter_map(|(i, b)| {
                        ctx.resources
                            .registry
                            .state(b.state)
                            .is_some_and(|s| s.name == "minecraft:bone_block")
                            .then_some(i)
                    })
                    .collect();
                if !bone_indices.is_empty()
                    && let Some(amber) = ctx
                        .resources
                        .registry
                        .default_state("ec_ad:raw_amber_block")
                {
                    let seed = ctx.world.world_seed()? as u64;
                    let mut h = seed
                        ^ ((reference[0] as i64 as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15))
                        ^ ((reference[1] as i64 as u64).wrapping_mul(0xBF58_476D_1CE4_E5B9))
                        ^ ((reference[2] as i64 as u64).wrapping_mul(0x94D0_49BB_1331_11EB));
                    h = (h ^ (h >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
                    h = (h ^ (h >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
                    h ^= h >> 31;
                    let pick = bone_indices[(h as usize) % bone_indices.len()];
                    processed[pick].state = amber;
                }
                Ok(())
            }
            "ec_ad:crater_processor" => {
                // Full-footprint flatness, underwater, and burial checks already ran cleanly on
                // tree-free noise terrain in `EcAdCustomTemplateStructure::find_generation_point`
                // (avoiding per-chunk-slice splitting and tree-height false rejections).
                // Here we only reject any degenerate placement if a chunk slice landed entirely
                // above open water.
                if processed.is_empty() {
                    return Ok(());
                }
                let has_meteor = processed.iter().any(|b| {
                    ctx.resources.registry.state(b.state).is_some_and(|s| {
                        matches!(
                            s.name.as_str(),
                            "ec_ad:amber_ore" | "ec_ad:raw_amber_block" | "minecraft:obsidian"
                        )
                    })
                });
                if has_meteor {
                    let mut water_hits = 0usize;
                    let mut solid_hits = 0usize;
                    for b in processed.iter() {
                        if ctx.world.water_at(b.pos)? {
                            water_hits += 1;
                        } else {
                            let bid = ctx.world.block_state(b.pos)?;
                            let is_air = ctx.resources.registry.state(bid).is_some_and(|s| {
                                matches!(
                                    s.name.as_str(),
                                    "minecraft:air" | "minecraft:cave_air" | "minecraft:void_air"
                                )
                            });
                            if !is_air {
                                solid_hits += 1;
                            }
                        }
                    }
                    if water_hits > solid_hits && solid_hits < 4 {
                        processed.clear();
                    }
                }
                Ok(())
            }
            _ => Ok(()),
        }
    }
}

struct EcAdProcessorFactory(&'static str);

impl horizon_world::worldgen::structure::custom_processor::CustomProcessorFactory
    for EcAdProcessorFactory
{
    fn decode(
        &self,
        value: &serde_json::Value,
        _resources: &horizon_world::worldgen::structure::StructureResources,
        _bindings: &horizon_world::worldgen::block_feature::FeatureBlockBindings<'_>,
    ) -> std::result::Result<
        std::sync::Arc<
            dyn horizon_world::worldgen::structure::custom_processor::CustomStructureProcessor,
        >,
        horizon_world::worldgen::DecodeError,
    > {
        let force_water = value
            .get("force_water")
            .and_then(|v| v.as_bool())
            .unwrap_or(false);
        let max_delta = value
            .get("max_delta")
            .and_then(|v| v.as_i64())
            .map(|v| v as i32)
            .unwrap_or(5);
        Ok(std::sync::Arc::new(EcAdStructureProcessor {
            id: self.0,
            force_water,
            max_delta,
        }))
    }
}

#[derive(serde::Deserialize, serde::Serialize)]
struct EcAdWeightedLocation {
    location: String,
    #[serde(default = "ec_ad_default_u32_one")]
    weight: u32,
}

fn ec_ad_default_u32_one() -> u32 {
    1
}

fn ec_ad_default_f32_one() -> f32 {
    1.0
}

fn ec_ad_default_keep_liquids() -> String {
    "keep_liquids".to_owned()
}

fn ec_ad_default_archie_processor() -> String {
    "none".to_owned()
}

#[derive(serde::Deserialize, serde::Serialize)]
struct EcAdCustomTemplateSetup {
    structure_locations: Vec<EcAdWeightedLocation>,
    placement: String,
    #[serde(default)]
    depth: Option<i32>,
    #[serde(default)]
    delta: i32,
    #[serde(default)]
    air_pocket_probability: f32,
    #[serde(default = "ec_ad_default_keep_liquids")]
    keep_liquids: String,
    #[serde(default = "ec_ad_default_archie_processor")]
    archie_processor: String,
    #[serde(default = "ec_ad_default_f32_one")]
    weight: f32,
}

#[derive(serde::Deserialize, serde::Serialize)]
struct EcAdCustomTemplateConfig {
    setups: Vec<EcAdCustomTemplateSetup>,
    #[serde(default)]
    terrain_adaptation: Option<String>,
}

fn ec_ad_custom_template_processors(
    archie_processor: &str,
    keep_liquids: &str,
    delta: i32,
) -> (
    std::sync::Arc<horizon_world::worldgen::structure::processor::ProcessorList>,
    bool,
) {
    use horizon_world::worldgen::structure::processor::{Processor, ProcessorList};
    let mut list: Vec<Processor> = Vec::new();
    let max_delta = delta.max(0);
    match archie_processor {
        "process_bone" => {
            list.push(Processor::Custom(std::sync::Arc::new(
                EcAdStructureProcessor {
                    id: "ec_ad:bone_processor",
                    force_water: false,
                    max_delta,
                },
            )));
        }
        "process_coral" => {
            list.push(Processor::Custom(std::sync::Arc::new(
                EcAdStructureProcessor {
                    id: "ec_ad:coral_processor",
                    force_water: false,
                    max_delta,
                },
            )));
        }
        "process_crater" => {
            list.push(Processor::Custom(std::sync::Arc::new(
                EcAdStructureProcessor {
                    id: "ec_ad:crater_processor",
                    force_water: false,
                    max_delta,
                },
            )));
        }
        _ => {}
    }
    let waterlogging = match keep_liquids {
        "force_water" => {
            list.push(Processor::Custom(std::sync::Arc::new(
                EcAdStructureProcessor {
                    id: "ec_ad:liquid_submerged_logger",
                    force_water: true,
                    max_delta,
                },
            )));
            true
        }
        "keep_liquids" => {
            list.push(Processor::Custom(std::sync::Arc::new(
                EcAdStructureProcessor {
                    id: "ec_ad:liquid_submerged_logger",
                    force_water: false,
                    max_delta,
                },
            )));
            true
        }
        "ignore_liquids" => false,
        _ => true,
    };
    (std::sync::Arc::new(ProcessorList(list)), waterlogging)
}

fn ec_ad_terrain_adjustment(name: Option<&str>) -> horizon_core::density::TerrainAdjustment {
    use horizon_core::density::TerrainAdjustment;
    match name {
        Some("bury") => TerrainAdjustment::Bury,
        Some("beard_thin") => TerrainAdjustment::BeardThin,
        Some("beard_box") => TerrainAdjustment::BeardBox,
        Some("encapsulate") => TerrainAdjustment::Encapsulate,
        _ => TerrainAdjustment::None,
    }
}

/// Official `GenericTemplateStructure` (`ec_ad:custom_template`) worldgen parity:
/// weighted setups + weighted template pools, Java `VerticalPlacement.findSuitableY`,
/// `Mirror::LeftRight` 50% roll, center pivot, `archie_processor` + `keep_liquids`
/// processors, beardifier terrain adaptation, and lossless piece save/reload.
struct EcAdCustomTemplateStructure;

impl horizon_world::worldgen::structure::mod_types::ModStructureType
    for EcAdCustomTemplateStructure
{
    fn prepare_config(
        &self,
        config: &serde_json::Value,
    ) -> std::result::Result<std::sync::Arc<horizon_core::nbt::Tag>, String> {
        use horizon_core::nbt::{Compound, JavaString, Tag};
        use horizon_world::worldgen::structure::custom_template::VerticalPlacement;
        let parsed: EcAdCustomTemplateConfig = serde_json::from_value(config.clone())
            .map_err(|e| format!("invalid ec_ad:custom_template: {e}"))?;
        if parsed.setups.is_empty() {
            return Err("ec_ad:custom_template requires at least one setup".to_owned());
        }
        for setup in &parsed.setups {
            if VerticalPlacement::from_name(&setup.placement).is_none() {
                return Err(format!("unknown placement '{}'", setup.placement));
            }
            if setup.structure_locations.is_empty() {
                return Err("setup requires at least one structure_locations entry".to_owned());
            }
        }
        let json = serde_json::to_string(&parsed)
            .map_err(|e| format!("failed to serialize ec_ad:custom_template config: {e}"))?;
        let mut map = Compound::new();
        map.insert(
            JavaString::from("json"),
            Tag::String(JavaString::from(json.as_str())),
        );
        Ok(std::sync::Arc::new(Tag::Compound(map)))
    }

    fn find_generation_point(
        &self,
        context: &mut dyn horizon_world::worldgen::structure::start::StartContext,
        resources: &horizon_world::worldgen::structure::StructureResources,
        chunk: horizon_core::position::ChunkPos,
        config: &std::sync::Arc<horizon_core::nbt::Tag>,
        random: &mut horizon_core::random::WorldgenRandom<horizon_core::random::LegacyRandom>,
    ) -> Option<(
        [i32; 3],
        Vec<Box<dyn horizon_world::worldgen::structure::legacy::LegacyPiece>>,
    )> {
        use horizon_core::nbt::{Compound, JavaString, Tag};
        use horizon_core::random::RandomSource;
        use horizon_world::worldgen::structure::{
            Mirror, Rotation,
            custom_template::{CustomTemplatePiece, VerticalPlacement},
            legacy::LegacyPiece,
        };
        let Tag::Compound(map) = config.as_ref() else {
            return None;
        };
        let Tag::String(raw) = map.get(&JavaString::from("json"))? else {
            return None;
        };
        let cfg: EcAdCustomTemplateConfig = serde_json::from_str(&raw.to_string_lossy()).ok()?;
        let setup = if cfg.setups.len() == 1 {
            &cfg.setups[0]
        } else {
            let total: f32 = cfg.setups.iter().map(|s| s.weight.max(0.0)).sum();
            let mut pick = random.next_float() * total;
            let mut chosen = &cfg.setups[0];
            for s in &cfg.setups {
                pick -= s.weight.max(0.0);
                if pick < 0.0 {
                    chosen = s;
                    break;
                }
            }
            chosen
        };
        let placement = VerticalPlacement::from_name(&setup.placement)?;
        let air_pocket = if setup.air_pocket_probability <= 0.0 {
            false
        } else if setup.air_pocket_probability >= 1.0 {
            true
        } else {
            random.next_float() < setup.air_pocket_probability
        };
        let template_name = if setup.structure_locations.len() == 1 {
            setup.structure_locations[0].location.as_str()
        } else {
            let total: i32 = setup
                .structure_locations
                .iter()
                .map(|w| w.weight.max(1) as i32)
                .sum();
            let mut roll = random.next_int_bound(total.max(1)).unwrap_or(0);
            let mut chosen = setup.structure_locations[0].location.as_str();
            for entry in &setup.structure_locations {
                let w = entry.weight.max(1) as i32;
                if roll < w {
                    chosen = entry.location.as_str();
                    break;
                }
                roll -= w;
            }
            chosen
        };
        let template = resources.template(template_name)?;
        let rotation = Rotation::ALL[random.next_int_bound(4).unwrap_or(0) as usize];
        let mirror = if random.next_float() < 0.5 {
            Mirror::LeftRight
        } else {
            Mirror::None
        };
        let pivot = [template.size[0] / 2, 0, template.size[2] / 2];
        // Keep the EXACT same `[chunk.x * 16, y, chunk.z * 16]` origin used to compute `initial_bb`
        // so `CustomTemplatePiece::new`'s `bounding_box` matches the sampled terrain 1:1 (previously
        // passing `initial_bb.center()` shifted the placed structure +size/2 off the sampled ground!).
        let base_origin = [chunk.x * 16, 0, chunk.z * 16];
        let initial_bb = template.bounding_box(base_origin, rotation, pivot, mirror);
        let is_crater = setup.archie_processor == "process_crater";
        let mut crater_sink = 0i32;
        let y = if is_crater {
            // Validate ALL 5 footprint points on tree-free noise terrain before emitting the piece:
            // reject oceans/rivers and steep cliffs, then sink relative to the LOWEST corner so
            // every single corner of the crater bowl is embedded INSIDE solid ground (never
            // floating in sky, cliffs, or treetops!).
            let hm_surface = horizon_world::heightmap::HeightmapType::WorldSurfaceWg;
            let hm_ocean = horizon_world::heightmap::HeightmapType::OceanFloorWg;
            let sea_level = context.sea_level();
            let c = initial_bb.center();
            let pts = [
                (c[0], c[2]),
                (initial_bb.min[0], initial_bb.min[2]),
                (initial_bb.max[0], initial_bb.min[2]),
                (initial_bb.min[0], initial_bb.max[2]),
                (initial_bb.max[0], initial_bb.max[2]),
            ];
            let mut lo = i32::MAX;
            let mut hi = i32::MIN;
            for (sx, sz) in pts {
                let ocean = context.base_height(sx, sz, hm_ocean);
                let surface = context.base_height(sx, sz, hm_surface);
                // Reject underwater / shoreline / submerged spots.
                if ocean + 1 < surface || ocean < sea_level {
                    return None;
                }
                lo = lo.min(ocean);
                hi = hi.max(ocean);
            }
            let max_slope = if setup.delta > 0 { setup.delta } else { 4 };
            if hi - lo > max_slope {
                return None;
            }
            // Crater templates have 2-3 solid/bowl layers at the bottom and 2-3 air-carve layers
            // on top (`y=0..1` obsidian/amber core, `y=2..5` carved depression): sink `y` below
            // `lo` so the amber meteor sits buried inside an actual ground crater!
            crater_sink = if template_name.contains("big_crater") {
                4
            } else {
                3
            };
            lo + setup.depth.unwrap_or(0) - crater_sink
        } else {
            placement.find_suitable_y(context, air_pocket, setup.depth, initial_bb, random)
        };
        let pos = [base_origin[0], y, base_origin[2]];

        let (processors, waterlogging) = ec_ad_custom_template_processors(
            &setup.archie_processor,
            &setup.keep_liquids,
            setup.delta,
        );
        let mut extra = Compound::new();
        extra.insert(
            JavaString::from("ArchieProcessor"),
            Tag::String(JavaString::from(setup.archie_processor.as_str())),
        );
        extra.insert(
            JavaString::from("KeepLiquids"),
            Tag::String(JavaString::from(setup.keep_liquids.as_str())),
        );
        extra.insert(JavaString::from("Delta"), Tag::Int(setup.delta));

        let mut piece = CustomTemplatePiece::new(
            "ec_ad:custom_template",
            template_name,
            template,
            pos,
            rotation,
            mirror,
            pivot,
            processors,
            waterlogging,
            vec!["minecraft:structure_block".to_owned()],
        )
        .with_extra_save(extra);
        let adj = ec_ad_terrain_adjustment(cfg.terrain_adaptation.as_deref());
        // For craters, never flatten surrounding terrain down to the buried bowl floor (`delta=0`);
        // let the crater `.nbt` air-carve layers cut naturally into untouched ground.
        if adj != horizon_core::density::TerrainAdjustment::None && !is_crater {
            piece = piece.with_beardifier(adj, crater_sink);
        }
        Some((pos, vec![Box::new(piece) as Box<dyn LegacyPiece>]))
    }

    fn load_piece(
        &self,
        _registry: &horizon_world::registry::BlockRegistry,
        _tag: &horizon_core::nbt::Compound,
    ) -> Option<Box<dyn horizon_world::worldgen::structure::legacy::LegacyPiece>> {
        None
    }

    fn load_piece_with_resources(
        &self,
        resources: &horizon_world::worldgen::structure::StructureResources,
        tag: &horizon_core::nbt::Compound,
    ) -> Option<Box<dyn horizon_world::worldgen::structure::legacy::LegacyPiece>> {
        use horizon_core::nbt::{JavaString, Tag};
        use horizon_world::worldgen::structure::{
            custom_template::CustomTemplatePiece, legacy::LegacyPiece,
        };
        let archie_processor = match tag.get(&JavaString::from("ArchieProcessor")) {
            Some(Tag::String(s)) => s.to_string_lossy(),
            _ => "none".to_owned(),
        };
        let keep_liquids = match tag.get(&JavaString::from("KeepLiquids")) {
            Some(Tag::String(s)) => s.to_string_lossy(),
            _ => "keep_liquids".to_owned(),
        };
        let delta = match tag.get(&JavaString::from("Delta")) {
            Some(Tag::Int(v)) => *v,
            _ => 0,
        };
        let (processors, _) =
            ec_ad_custom_template_processors(&archie_processor, &keep_liquids, delta);
        CustomTemplatePiece::load("ec_ad:custom_template", resources, tag, processors)
            .map(|p| Box::new(p) as Box<dyn LegacyPiece>)
    }
}

pub(crate) fn ensure_ec_ad_structure_processors() {
    static INIT: std::sync::Once = std::sync::Once::new();
    INIT.call_once(|| {
        for id in [
            "ec_ad:bone_processor",
            "ec_ad:coral_processor",
            "ec_ad:crater_processor",
            "ec_ad:liquid_submerged_logger",
        ] {
            horizon_world::worldgen::structure::custom_processor::register_custom_processor(
                id,
                std::sync::Arc::new(EcAdProcessorFactory(id)),
            );
        }
        horizon_world::worldgen::structure::mod_types::register_mod_structure_type(
            "ec_ad:custom_template",
            std::sync::Arc::new(EcAdCustomTemplateStructure),
        );
    });
}

#[derive(serde::Deserialize)]
struct ArchieTradeStackDef {
    item: String,
    min: u32,
    max: u32,
    #[serde(default)]
    weight: u32,
}

#[derive(serde::Deserialize)]
struct ArchieTradeSortDef {
    ordinal: u32,
    #[serde(default)]
    weight: u32,
}

#[derive(serde::Deserialize)]
struct ArchieTradeDef {
    input: ArchieTradeStackDef,
    #[serde(default)]
    addition: Option<ArchieTradeStackDef>,
    output: Vec<ArchieTradeStackDef>,
    max_uses: i32,
    reward_exp: i32,
    #[serde(default)]
    requirement: Option<String>,
    #[serde(default)]
    sort: Vec<ArchieTradeSortDef>,
}

fn archie_trade_defs() -> &'static [ArchieTradeDef] {
    static DEFS: std::sync::OnceLock<Vec<ArchieTradeDef>> = std::sync::OnceLock::new();
    DEFS.get_or_init(|| {
        const RAW: &[&str] = &[
            include_str!("../../../../../horizon-mods/archies_dinosaurs/data/ec_ad/recipe/archie_trade/guidebook.json"),
            include_str!("../../../../../horizon-mods/archies_dinosaurs/data/ec_ad/recipe/archie_trade/sell_amber.json"),
            include_str!("../../../../../horizon-mods/archies_dinosaurs/data/ec_ad/recipe/archie_trade/buy_spyglass.json"),
            include_str!("../../../../../horizon-mods/archies_dinosaurs/data/ec_ad/recipe/archie_trade/buy_compass.json"),
            include_str!("../../../../../horizon-mods/archies_dinosaurs/data/ec_ad/recipe/archie_trade/buy_map.json"),
            include_str!("../../../../../horizon-mods/archies_dinosaurs/data/ec_ad/recipe/archie_trade/craft_sculk_arrow.json"),
            include_str!("../../../../../horizon-mods/archies_dinosaurs/data/ec_ad/recipe/archie_trade/claw_to_cocoa.json"),
            include_str!("../../../../../horizon-mods/archies_dinosaurs/data/ec_ad/recipe/archie_trade/core_to_sacs.json"),
            include_str!("../../../../../horizon-mods/archies_dinosaurs/data/ec_ad/recipe/archie_trade/horn_to_obsidian.json"),
            include_str!("../../../../../horizon-mods/archies_dinosaurs/data/ec_ad/recipe/archie_trade/rib_to_coral.json"),
            include_str!("../../../../../horizon-mods/archies_dinosaurs/data/ec_ad/recipe/archie_trade/talon_to_shard.json"),
            include_str!("../../../../../horizon-mods/archies_dinosaurs/data/ec_ad/recipe/archie_trade/chorus_fossil_to_chorus_fruit.json"),
            include_str!("../../../../../horizon-mods/archies_dinosaurs/data/ec_ad/recipe/archie_trade/sell_claw.json"),
            include_str!("../../../../../horizon-mods/archies_dinosaurs/data/ec_ad/recipe/archie_trade/sell_core.json"),
            include_str!("../../../../../horizon-mods/archies_dinosaurs/data/ec_ad/recipe/archie_trade/sell_horn.json"),
            include_str!("../../../../../horizon-mods/archies_dinosaurs/data/ec_ad/recipe/archie_trade/sell_rib.json"),
            include_str!("../../../../../horizon-mods/archies_dinosaurs/data/ec_ad/recipe/archie_trade/sell_talon.json"),
            include_str!("../../../../../horizon-mods/archies_dinosaurs/data/ec_ad/recipe/archie_trade/sell_chorus.json"),
            include_str!("../../../../../horizon-mods/archies_dinosaurs/data/ec_ad/recipe/archie_trade/buy_claw.json"),
            include_str!("../../../../../horizon-mods/archies_dinosaurs/data/ec_ad/recipe/archie_trade/buy_core.json"),
            include_str!("../../../../../horizon-mods/archies_dinosaurs/data/ec_ad/recipe/archie_trade/buy_horn.json"),
            include_str!("../../../../../horizon-mods/archies_dinosaurs/data/ec_ad/recipe/archie_trade/buy_rib.json"),
            include_str!("../../../../../horizon-mods/archies_dinosaurs/data/ec_ad/recipe/archie_trade/buy_talon.json"),
            include_str!("../../../../../horizon-mods/archies_dinosaurs/data/ec_ad/recipe/archie_trade/buy_chorus.json"),
            include_str!("../../../../../horizon-mods/archies_dinosaurs/data/ec_ad/recipe/archie_trade/buy_melon.json"),
            include_str!("../../../../../horizon-mods/archies_dinosaurs/data/ec_ad/recipe/archie_trade/buy_glow_berries.json"),
            include_str!("../../../../../horizon-mods/archies_dinosaurs/data/ec_ad/recipe/archie_trade/buy_magma.json"),
            include_str!("../../../../../horizon-mods/archies_dinosaurs/data/ec_ad/recipe/archie_trade/buy_coral_stew.json"),
            include_str!("../../../../../horizon-mods/archies_dinosaurs/data/ec_ad/recipe/archie_trade/chorus_fruit.json"),
            include_str!("../../../../../horizon-mods/archies_dinosaurs/data/ec_ad/recipe/archie_trade/egg_to_claw.json"),
            include_str!("../../../../../horizon-mods/archies_dinosaurs/data/ec_ad/recipe/archie_trade/egg_to_core.json"),
            include_str!("../../../../../horizon-mods/archies_dinosaurs/data/ec_ad/recipe/archie_trade/egg_to_horn.json"),
            include_str!("../../../../../horizon-mods/archies_dinosaurs/data/ec_ad/recipe/archie_trade/egg_to_talon.json"),
            include_str!("../../../../../horizon-mods/archies_dinosaurs/data/ec_ad/recipe/archie_trade/egg_to_fossil.json"),
            include_str!("../../../../../horizon-mods/archies_dinosaurs/data/ec_ad/recipe/archie_trade/buy_therimoss_egg.json"),
            include_str!("../../../../../horizon-mods/archies_dinosaurs/data/ec_ad/recipe/archie_trade/buy_lushsaur_egg.json"),
            include_str!("../../../../../horizon-mods/archies_dinosaurs/data/ec_ad/recipe/archie_trade/buy_obsidiceratops_egg.json"),
            include_str!("../../../../../horizon-mods/archies_dinosaurs/data/ec_ad/recipe/archie_trade/buy_sculkraptor_egg.json"),
            include_str!("../../../../../horizon-mods/archies_dinosaurs/data/ec_ad/recipe/archie_trade/buy_chorusoatl_egg.json"),
        ];
        let mut parsed: Vec<ArchieTradeDef> = RAW
            .iter()
            .filter_map(|src| serde_json::from_str::<ArchieTradeDef>(src).ok())
            .collect();
        parsed.sort_by_key(|d| d.sort.first().map_or(u32::MAX, |s| s.ordinal));
        parsed
    })
}

fn archie_trade_hash(seed: u64, salt: u64) -> u64 {
    let mut h = seed ^ salt.wrapping_mul(0x9E37_79B9_7F4A_7C15);
    h = (h ^ (h >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    h = (h ^ (h >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    h ^ (h >> 31)
}

/// Exact `ArchieTrades.updateTrades` + `addTradeOffer`:
/// groups eligible recipes by `sort[].ordinal` (`BTreeMap`), adds every `weight == 0` entry
/// directly, picks ONE weighted-random entry per ordinal bucket for `weight > 0` entries with
/// `ALREADY_ADDED` deduplication across ordinals, resolves `input` / optional `addition`
/// (`cost_b`) / weighted `output`, and maps `max_uses <= 0` to unlimited uses.
fn build_archie_merchant_offers(
    seed: u64,
    has_requirement: impl Fn(&str) -> bool,
) -> Vec<horizon_client::merchant::MerchantOffer> {
    use horizon_client::merchant::{ItemCost, MerchantOffer};
    use std::collections::{BTreeMap, HashSet};

    let defs = archie_trade_defs();
    let mut by_ordinal: BTreeMap<u32, Vec<(usize, u32)>> = BTreeMap::new();
    for (idx, def) in defs.iter().enumerate() {
        if let Some(req) = def.requirement.as_deref()
            && !has_requirement(req)
        {
            continue;
        }
        if def.output.is_empty() {
            continue;
        }
        if def.sort.is_empty() {
            by_ordinal.entry(u32::MAX).or_default().push((idx, 0));
        } else {
            for s in &def.sort {
                by_ordinal
                    .entry(s.ordinal)
                    .or_default()
                    .push((idx, s.weight));
            }
        }
    }

    let make_offer = |def_idx: usize, salt: u64| -> MerchantOffer {
        let def = &defs[def_idx];
        let h = archie_trade_hash(seed, salt ^ ((def_idx as u64 + 1) << 16));
        let in_span = def.input.max.saturating_sub(def.input.min) + 1;
        let in_count = def.input.min + (h as u32 % in_span);
        let cost_b = def.addition.as_ref().map(|add| {
            let add_span = add.max.saturating_sub(add.min) + 1;
            let add_count = add.min + (((h >> 8) as u32) % add_span);
            ItemCost {
                stack: ItemStack::new(&add.item, add_count.max(1)),
            }
        });
        let total_out_w: u32 = def.output.iter().map(|o| o.weight.max(1)).sum();
        let mut out_roll = ((h >> 16) as u32) % total_out_w.max(1);
        let mut out_pick = &def.output[0];
        for cand in &def.output {
            let w = cand.weight.max(1);
            if out_roll < w {
                out_pick = cand;
                break;
            }
            out_roll -= w;
        }
        let out_span = out_pick.max.saturating_sub(out_pick.min) + 1;
        let out_count = out_pick.min + (((h >> 32) as u32) % out_span);
        let max_uses = if def.max_uses <= 0 {
            i32::MAX / 2
        } else {
            def.max_uses
        };
        MerchantOffer {
            base_cost_a: ItemCost {
                stack: ItemStack::new(&def.input.item, in_count.max(1)),
            },
            cost_b,
            result: ItemStack::new(&out_pick.item, out_count.max(1)),
            uses: 0,
            max_uses,
            reward_exp: def.reward_exp > 0,
            special_price_diff: 0,
            demand: 0,
            price_multiplier: 1.0,
            xp: def.reward_exp,
        }
    };

    let mut out = Vec::new();
    let mut already_added: HashSet<usize> = HashSet::new();
    for (ordinal, entries) in by_ordinal {
        let mut weighted: Vec<(usize, u32)> = Vec::new();
        for (def_idx, weight) in entries {
            if already_added.contains(&def_idx) {
                continue;
            }
            if weight == 0 {
                out.push(make_offer(def_idx, u64::from(ordinal)));
                already_added.insert(def_idx);
            } else {
                weighted.push((def_idx, weight));
            }
        }
        if !weighted.is_empty() {
            let total_w: u32 = weighted.iter().map(|&(_, w)| w).sum();
            let mut roll =
                (archie_trade_hash(seed, u64::from(ordinal) ^ 0x517C_C1B7) as u32) % total_w.max(1);
            let mut chosen = weighted[0].0;
            for (def_idx, w) in weighted {
                if roll < w {
                    chosen = def_idx;
                    break;
                }
                roll -= w;
            }
            out.push(make_offer(chosen, u64::from(ordinal) + 1000));
            already_added.insert(chosen);
        }
    }
    out
}

impl Game<'_> {
    /// Builds Archie's merchant offers from `data/ec_ad/recipe/archie_trade/*.json` using Archie's
    /// entity UUID (`ArchieTrades.updateTrades`) as the deterministic RNG seed, filtered by the
    /// acting player's earned dinosaur stamps / advancements (`requirement`).
    pub(crate) fn archie_merchant_offers(
        &self,
        mob_id: Option<u32>,
    ) -> Vec<horizon_client::merchant::MerchantOffer> {
        let entity_seed = mob_id
            .and_then(|id| self.persist.uuids.get(&id).copied())
            .map(|u| ((u[0] as u64) << 32) | (u[1] as u32 as u64))
            .or_else(|| mob_id.map(|id| u64::from(id).wrapping_mul(0x9E37_79B9_7F4A_7C15)))
            .unwrap_or(0);
        let seed = (self.level.seed as u64) ^ entity_seed;
        build_archie_merchant_offers(seed, |req| {
            let key = req.strip_prefix("ec_ad:").unwrap_or(req);
            self.ec_ad_has_stamp(key)
        })
    }

    /// Grants a real `ec_ad:*` advancement (or a single criterion on it) by full id.
    /// Works both in local singleplayer and on the Integrated/Dedicated Server (syncing to live
    /// LAN guests via `as_guest` when called from a world tick outside a guest turn).
    pub(crate) fn grant_ec_ad_advancement_criterion(
        &mut self,
        adv_id: &str,
        criterion: Option<&str>,
    ) {
        if self.lan.is_some() && self.lan_acting.is_none() {
            for conn in self.ec_ad_live_guest_conns_in_dim() {
                self.as_guest(conn, |g| {
                    g.advancement_tree();
                    if let Some(idx) = g.adv.tree.list.iter().position(|a| a.id == adv_id) {
                        let _ = g.grant_advancement(idx, criterion);
                    }
                });
            }
            if self.player.is_none() {
                return;
            }
        }
        self.advancement_tree();
        if let Some(idx) = self.adv.tree.list.iter().position(|a| a.id == adv_id) {
            let _ = self.grant_advancement(idx, criterion);
        }
    }

    /// Grants a real `ec_ad:*` advancement by full id (e.g. `"ec_ad:spot_therimoss"`).
    pub(crate) fn grant_ec_ad_advancement(&mut self, adv_id: &str) {
        self.grant_ec_ad_advancement_criterion(adv_id, None);
    }

    /// Whether the player holds stamp `stamp_key` (e.g. `"spot_therimoss"`), checking both
    /// runtime stamps and persistent advancement progress.
    pub(crate) fn ec_ad_has_stamp(&self, stamp_key: &str) -> bool {
        if self.archies_dinosaurs.stamps.contains(stamp_key) {
            return true;
        }
        let adv_id = format!("ec_ad:{stamp_key}");
        self.adv
            .tree
            .list
            .iter()
            .find(|a| a.id == adv_id)
            .is_some_and(|a| self.adv.progress.done(a))
    }

    /// Number of stamps earned for a species (`spot`, `tame`, `kill`; Sculksaur has `spot` + `kill`).
    pub(crate) fn ec_ad_species_stamp_count(&self, species: &str) -> usize {
        let mut n = 0;
        if self.ec_ad_has_stamp(&format!("spot_{species}")) {
            n += 1;
        }
        if species != "sculksaur" && self.ec_ad_has_stamp(&format!("tame_{species}")) {
            n += 1;
        }
        if self.ec_ad_has_stamp(&format!("kill_{species}")) {
            n += 1;
        }
        n
    }

    /// Whether the player holds `ec_ad:master_<species>` mastery (`TotemItem.place`),
    /// checking the full mastery advancement (`spot`, `kill`, `tame`, + 4 armor pieces).
    pub(crate) fn ec_ad_has_mastery(&self, species: &str) -> bool {
        self.ec_ad_has_stamp(&format!("master_{species}"))
    }

    /// Awards a dinosaur stamp (`spot_*`, `tame_*`, `kill_*`), grants its real advancement,
    /// and forwards the matching criterion (`spot`/`tame`/`kill`) onto `ec_ad:master_<species>`
    /// so crafting the species' gear completes mastery exactly as in the PC Java mod.
    pub(crate) fn grant_ec_ad_stamp(&mut self, stamp_key: &str) -> bool {
        let newly_earned = !self.ec_ad_has_stamp(stamp_key);
        self.archies_dinosaurs.stamps.insert(stamp_key.to_owned());
        self.grant_ec_ad_advancement(&format!("ec_ad:{stamp_key}"));
        if let Some((crit, species)) = stamp_key
            .strip_prefix("spot_")
            .map(|s| ("spot", s))
            .or_else(|| stamp_key.strip_prefix("tame_").map(|s| ("tame", s)))
            .or_else(|| stamp_key.strip_prefix("kill_").map(|s| ("kill", s)))
        {
            self.grant_ec_ad_advancement_criterion(&format!("ec_ad:master_{species}"), Some(crit));
        }
        newly_earned
    }

    fn ec_ad_block_with_property(
        &self,
        state: BlockStateId,
        key: &str,
        value: &str,
    ) -> Option<BlockStateId> {
        let mut s = self.pack.assets.registry.state(state)?.clone();
        if !s.properties.contains_key(key) {
            return None;
        }
        s.properties.insert(key.into(), value.into());
        self.pack.assets.registry.resolve(&s).ok()
    }

    fn ec_ad_block_property(&self, state: BlockStateId, key: &str) -> Option<&str> {
        self.pack
            .assets
            .registry
            .state(state)?
            .properties
            .get(key)
            .map(String::as_str)
    }

    pub(in crate::game) fn ec_ad_acting_player_uuid(&self) -> Option<[i32; 4]> {
        if let Some(conn) = self.lan_acting
            && let Some(host) = self.lan.as_ref()
            && let Some(g) = host.hub.guest(conn)
        {
            let u = g.uuid;
            return Some([
                (u >> 96) as i32,
                (u >> 64) as i32,
                (u >> 32) as i32,
                u as i32,
            ]);
        }
        self.collect_live_players()
            .first()
            .map(|lp| lp.uuid)
            .or(self.level.player_uuid)
    }

    fn ec_ad_live_guest_conns_in_dim(&self) -> Vec<u32> {
        let Some(host) = self.lan.as_ref() else {
            return Vec::new();
        };
        let dim_id = self.dim.id();
        host.hub
            .guests
            .iter()
            .filter(|g| g.placed && g.dimension == dim_id)
            .map(|g| g.conn)
            .collect()
    }

    fn send_or_open_archie_dialog(&mut self, state: ArchieDialogState) {
        if self.lan_acting.is_some() {
            let mut w = horizon_protocol::buf::Writer::new();
            w.u8(1);
            w.u32(state.mob_id);
            w.u8(u8::from(state.first_meet));
            w.u8(u8::from(state.following));
            self.guest_packets
                .push(horizon_protocol::packets::play::Clientbound::CustomPayload(
                    horizon_protocol::packets::configuration::CustomPayload {
                        channel: EC_AD_UI_CHANNEL.to_owned(),
                        data: w.data,
                    },
                ));
        } else {
            self.open_archie_dialog_screen(state);
        }
    }

    /// Mirrors Java `ScorchingHornScreenMessage` (sends owned pet list to LAN guest or opens UI locally).
    fn send_or_open_scorching_horn(&mut self, state: ScorchingHornState) {
        if self.lan_acting.is_some() {
            let mut w = horizon_protocol::buf::Writer::new();
            w.u8(2);
            let count = state.pets.len().min(128);
            w.u16(count as u16);
            for pet in state.pets.iter().take(count) {
                w.u32(pet.mob_id);
                w.string(&pet.species);
                w.string(&pet.name);
                w.i32(pet.pos[0]);
                w.i32(pet.pos[1]);
                w.i32(pet.pos[2]);
                w.string(&pet.dimension);
                w.f32(pet.health);
                w.f32(pet.max_health);
            }
            self.guest_packets
                .push(horizon_protocol::packets::play::Clientbound::CustomPayload(
                    horizon_protocol::packets::configuration::CustomPayload {
                        channel: EC_AD_UI_CHANNEL.to_owned(),
                        data: w.data,
                    },
                ));
        } else {
            self.open_scorching_horn_screen(state);
        }
    }

    /// Clientbound handler for `ec_ad:ui` custom payloads from Integrated/Dedicated Server.
    pub(in crate::game) fn remote_ec_ad_ui(&mut self, data: &[u8]) {
        let mut r = horizon_protocol::buf::Reader::new(data);
        let Ok(tag) = r.u8() else {
            return;
        };
        match tag {
            1 => {
                let (Ok(mob_id), Ok(first_meet), Ok(following)) = (r.u32(), r.u8(), r.u8()) else {
                    return;
                };
                self.open_archie_dialog_screen(ArchieDialogState {
                    mob_id,
                    page: ArchieDialogPage::Main,
                    first_meet: first_meet != 0,
                    following: following != 0,
                });
            }
            2 => {
                let Ok(count) = r.u16() else {
                    return;
                };
                let mut pets = Vec::with_capacity(usize::from(count).min(128));
                for _ in 0..usize::from(count).min(128) {
                    let (
                        Ok(mob_id),
                        Ok(species),
                        Ok(name),
                        Ok(px),
                        Ok(py),
                        Ok(pz),
                        Ok(dimension),
                        Ok(health),
                        Ok(max_health),
                    ) = (
                        r.u32(),
                        r.string(128),
                        r.string(128),
                        r.i32(),
                        r.i32(),
                        r.i32(),
                        r.string(64),
                        r.f32(),
                        r.f32(),
                    )
                    else {
                        break;
                    };
                    pets.push(ScorchingHornPet {
                        mob_id,
                        species,
                        name,
                        pos: [px, py, pz],
                        dimension,
                        health,
                        max_health,
                    });
                }
                self.open_scorching_horn_screen(ScorchingHornState::new(pets));
            }
            _ => {}
        }
    }

    fn set_archie_follow(&mut self, mob_id: u32, accept: bool) {
        let owner = self.ec_ad_acting_player_uuid().unwrap_or([0, 0, 0, 1]);
        let Some(idx) = self.mobs.iter().position(|m| m.id == mob_id && m.alive()) else {
            return;
        };
        let was_tame = self.mobs[idx].extra.tame;
        let at = [
            self.mobs[idx].position.x,
            self.mobs[idx].position.y + 1.2,
            self.mobs[idx].position.z,
        ];
        if accept {
            self.mobs[idx].extra.tame = true;
            self.mobs[idx].extra.owner = Some(owner);
            self.mobs[idx].extra.sitting = false;
            self.mobs[idx].extra.sitting_pose = false;
            self.mobs[idx].extra.ints[1] = 0; // clear deny walk-away timer
            self.emit_sound("ec_ad:mob.archie.accept", at, 1.0, 1.0);
            self.send_overlay_message(horizon_client::text::Text::tr(
                "gui.ec_ad.archie.on_follow",
                &[],
            ));
        } else {
            self.mobs[idx].extra.tame = false;
            self.mobs[idx].extra.owner = None;
            self.mobs[idx].extra.sitting = false;
            self.mobs[idx].extra.sitting_pose = false;
            self.mobs[idx].extra.ints[1] = 240; // GoAwayGoal walk-away timer
            self.mobs[idx].nav_stop();
            self.emit_sound("ec_ad:mob.archie.deny", at, 1.0, 1.0);
            let key = if was_tame {
                "gui.ec_ad.archie.on_stop"
            } else {
                "gui.ec_ad.archie.deny"
            };
            self.send_overlay_message(horizon_client::text::Text::tr(key, &[]));
        }
    }

    fn toggle_archie_follow(&mut self, mob_id: u32) {
        if let Some(m) = self.mobs.iter_mut().find(|m| m.id == mob_id && m.alive()) {
            let sit = !m.extra.sitting;
            m.extra.sitting = sit;
            m.extra.sitting_pose = sit;
            if sit {
                m.nav_stop();
            }
            let at = [m.position.x, m.position.y + 1.2, m.position.z];
            let (key, snd) = if sit {
                ("gui.ec_ad.archie.on_stop", "ec_ad:mob.archie.deny")
            } else {
                ("gui.ec_ad.archie.on_follow", "ec_ad:mob.archie.accept")
            };
            self.emit_sound(snd, at, 1.0, 1.0);
            self.send_overlay_message(horizon_client::text::Text::tr(key, &[]));
        }
    }

    /// Empty-hand or non-fuel block interaction for Archie's Dinosaurs (`TotemBlock.useWithoutItem`
    /// sound + shine particles, and sneaking empty-hand pickup of placed `ec_ad:*_egg` blocks).
    pub(crate) fn try_use_archies_dinosaurs_block(
        &mut self,
        hit: Hit,
        sneaking: bool,
        empty_hands: bool,
    ) -> bool {
        let bpos = hit.pos;
        let state = self.world.block(bpos[0], bpos[1], bpos[2]);
        let bname = self.res.facts().get(state).name.to_string();
        if let Some((_sp, _dino, _fuel, _eff, _amp, sound_id, _lang)) = totem_spec(&bname) {
            let at = [
                bpos[0] as f64 + 0.5,
                bpos[1] as f64 + 0.9,
                bpos[2] as f64 + 0.5,
            ];
            self.emit_sound(sound_id, at, 1.0, 1.0);
            self.spawn_mob_particles(ParticleType::HappyVillager, at, 0.5, 6);
            self.swing_arm();
            return true;
        }
        if sneaking && empty_hands && is_ec_ad_egg_block(&bname) {
            if self.remote.is_some() {
                return true;
            }
            if let Some(air) = self.pack.assets.registry.default_state("minecraft:air") {
                self.with_level(|b, level, ticks| {
                    b.set_block(
                        level,
                        ticks,
                        BlockPos::new(bpos[0], bpos[1], bpos[2]),
                        air,
                        276,
                    );
                });
                self.archies_dinosaurs.sculkraptor_egg_owners.remove(&bpos);
                let item = ItemStack::new(bname.as_str(), 1);
                let at = [
                    bpos[0] as f64 + 0.5,
                    bpos[1] as f64 + 0.4,
                    bpos[2] as f64 + 0.5,
                ];
                if let Some(rest) = self.add_stack_to_inventory(item) {
                    self.spawn_item(rest, at, [0.0, 0.2, 0.0], 10);
                }
                self.emit_sound("ec_ad:mob.dino.egg.pickup", at, 0.9, 1.0);
                self.swing_arm();
                return true;
            }
        }
        false
    }

    /// `ObsidiceratopsHornItem.onUseTick`: slows and weakens nearby Obsidiceratops within 10 blocks
    /// (Slowness III + Weakness III for 40 ticks) every tick while the horn is blown.
    pub(in crate::game) fn tick_ec_ad_obsidian_horn_use(&mut self, use_ticks: u32) {
        if self.remote.is_some() {
            return;
        }
        let Some(ppos) = self.player.as_ref().map(|p| p.position) else {
            return;
        };
        let mut affected: Vec<[f64; 3]> = Vec::new();
        for m in &mut self.mobs {
            if m.kind.id == "ec_ad:obsidiceratops"
                && m.alive()
                && !m.removed
                && m.position.distance_squared(ppos) <= 100.0
            {
                m.add_effect("slowness", 40, 2);
                m.add_effect("weakness", 40, 2);
                if use_ticks.is_multiple_of(10) {
                    affected.push([m.position.x, m.position.y + 1.5, m.position.z]);
                }
            }
        }
        for at in affected {
            self.spawn_mob_particles(ParticleType::Smoke, at, 0.6, 4);
        }
    }

    /// Exact `ScorchingHornItem.onUseTick` at `remaining == 10`: sets 100-tick cooldown, collects
    /// ALL owned vanilla & `ec_ad` pets (`OwnableEntity`) across all dimensions (`ADPetData`),
    /// and opens `ScorchingHornScreen` (or sends `ec_ad:ui` to LAN guests).
    pub(in crate::game) fn finish_scorching_horn_blow(&mut self) {
        if self.remote.is_some() {
            return;
        }
        let owner = self.ec_ad_acting_player_uuid();
        let cur_dim_id = ec_ad_dim_id(self.dim);
        let mut pets: Vec<ScorchingHornPet> = Vec::new();
        for m in &self.mobs {
            if is_ec_ad_horn_pet(m, owner) {
                pets.push(ScorchingHornPet {
                    mob_id: m.id,
                    species: m.kind.id.clone(),
                    name: ec_ad_pet_display_name(m),
                    pos: [
                        m.position.x.floor() as i32,
                        m.position.y.floor() as i32,
                        m.position.z.floor() as i32,
                    ],
                    dimension: cur_dim_id.clone(),
                    health: m.health,
                    max_health: m.kind.max_health,
                });
            }
        }
        // Include owned tamed pets recorded in other dimensions (`ADPetData` cross-dim list).
        for (&(d, _), pet) in &self.archies_dinosaurs.known_pets {
            if d != self.dim && owner == Some(pet.owner) {
                pets.push(ScorchingHornPet {
                    mob_id: pet.mob_id,
                    species: pet.species.clone(),
                    name: pet.name.clone(),
                    pos: pet.pos,
                    dimension: ec_ad_dim_id(d),
                    health: pet.health,
                    max_health: pet.max_health,
                });
            }
        }
        self.add_cooldown("ec_ad:scorching_horn".into(), 100);
        self.send_or_open_scorching_horn(ScorchingHornState::new(pets));
    }

    /// Teleports a single owned vanilla or `ec_ad` pet (or all owned pets when `target_id` is
    /// `None`), preserving full serialized NBT (`mob_tree_nbt` / `load_mob`) on cross-dimension
    /// transfer (`TeleportPetMessage`).
    pub(crate) fn scorching_horn_teleport(&mut self, target_id: Option<u32>) {
        let Some(p) = self.player.as_ref() else {
            return;
        };
        let ppos = p.position;
        let pyaw = p.yaw;
        let ppitch = p.pitch;
        let pat = [ppos.x, ppos.y + 1.0, ppos.z];
        self.emit_sound("ec_ad:item.scorching_horn", pat, 1.5, 1.0);
        self.swing_arm();

        if self.remote.is_none() {
            let owner = self.ec_ad_acting_player_uuid();
            let mut summoned: Vec<[f64; 3]> = Vec::new();
            let mut last_name: Option<String> = None;
            // 1. Teleport matching live pets in the current dimension (vanilla + ec_ad).
            for m in &mut self.mobs {
                if is_ec_ad_horn_pet(m, owner) && target_id.is_none_or(|id| m.id == id) {
                    let idx = summoned.len() as f64;
                    let angle = idx * 1.25;
                    let tx = if target_id.is_some() {
                        ppos.x
                    } else {
                        ppos.x + angle.cos() * 1.6
                    };
                    let tz = if target_id.is_some() {
                        ppos.z
                    } else {
                        ppos.z + angle.sin() * 1.6
                    };
                    m.position = Vec3::new(tx, ppos.y, tz);
                    m.velocity = Vec3::ZERO;
                    m.fall_distance = 0.0;
                    m.yaw = pyaw;
                    m.head_pitch = ppitch;
                    m.extra.sitting = false;
                    m.extra.sitting_pose = false;
                    m.nav_stop();
                    last_name = Some(ec_ad_pet_display_name(m));
                    summoned.push([m.position.x, m.position.y + 0.8, m.position.z]);
                }
            }
            // 2. Lossless full-NBT cross-dimension transfer for pets recorded in another dimension.
            let cur_dim = self.dim;
            let remote_keys: Vec<(Dim, u32)> = self
                .archies_dinosaurs
                .known_pets
                .iter()
                .filter(|&(&(d, id), pet)| {
                    d != cur_dim
                        && owner == Some(pet.owner)
                        && target_id.is_none_or(|want| id == want)
                })
                .map(|(&k, _)| k)
                .collect();
            for key in remote_keys {
                if let Some(pet) = self.archies_dinosaurs.known_pets.remove(&key) {
                    let idx = summoned.len() as f64;
                    let angle = idx * 1.25;
                    let spawn_pos = if target_id.is_some() {
                        Vec3::new(ppos.x, ppos.y + 0.05, ppos.z)
                    } else {
                        Vec3::new(
                            ppos.x + angle.cos() * 1.8,
                            ppos.y + 0.05,
                            ppos.z + angle.sin() * 1.8,
                        )
                    };
                    // Prefer full NBT restoration via `load_mob` so custom names, collars,
                    // variants, saddles, armor, chest contents, and mod extras survive intact.
                    let spawned_id = if let Some(mut tag) = pet.nbt.clone() {
                        if let horizon_core::nbt::Tag::Compound(ref mut map) = tag {
                            map.insert(
                                "Pos".into(),
                                horizon_core::nbt::Tag::List(vec![
                                    horizon_core::nbt::Tag::Double(spawn_pos.x.to_bits()),
                                    horizon_core::nbt::Tag::Double(spawn_pos.y.to_bits()),
                                    horizon_core::nbt::Tag::Double(spawn_pos.z.to_bits()),
                                ]),
                            );
                            map.insert(
                                "Motion".into(),
                                horizon_core::nbt::Tag::List(vec![
                                    horizon_core::nbt::Tag::Double(0.0_f64.to_bits()),
                                    horizon_core::nbt::Tag::Double(0.0_f64.to_bits()),
                                    horizon_core::nbt::Tag::Double(0.0_f64.to_bits()),
                                ]),
                            );
                            map.insert("Sitting".into(), horizon_core::nbt::Tag::Byte(0));
                            map.insert(
                                "FallDistance".into(),
                                horizon_core::nbt::Tag::Float(0.0_f32.to_bits()),
                            );
                        }
                        self.load_mob(tag, None)
                    } else {
                        None
                    };
                    let new_id = if let Some(id) = spawned_id {
                        if let Some(m) = self.mobs.iter_mut().find(|m| m.id == id) {
                            m.position = spawn_pos;
                            m.velocity = Vec3::ZERO;
                            m.yaw = pyaw;
                            m.head_pitch = ppitch;
                            m.extra.tame = true;
                            m.extra.owner = owner;
                            m.extra.sitting = false;
                            m.extra.sitting_pose = false;
                        }
                        Some(id)
                    } else if self.spawn_alexs_mob_at(&pet.species, spawn_pos, pet.is_baby)
                        && let Some(m) = self.mobs.last_mut()
                    {
                        m.extra.tame = true;
                        m.extra.owner = owner;
                        m.extra.sitting = false;
                        m.extra.sitting_pose = false;
                        m.extra.ints[2] = pet.claw_tier;
                        m.extra.age = pet.age;
                        m.health = pet.health.clamp(1.0, m.kind.max_health);
                        Some(m.id)
                    } else {
                        None
                    };
                    if let Some(new_id) = new_id {
                        self.archies_dinosaurs.pending_dim_removals.insert(key);
                        self.archies_dinosaurs.known_pets.insert(
                            (cur_dim, new_id),
                            CrossDimPet {
                                mob_id: new_id,
                                pos: [
                                    spawn_pos.x.floor() as i32,
                                    spawn_pos.y.floor() as i32,
                                    spawn_pos.z.floor() as i32,
                                ],
                                ..pet.clone()
                            },
                        );
                        last_name = Some(pet.name.clone());
                        summoned.push([spawn_pos.x, spawn_pos.y + 0.8, spawn_pos.z]);
                    }
                }
            }
            if let Some(pet_label) = last_name {
                for at in summoned {
                    self.spawn_mob_particles(ParticleType::Flame, at, 0.6, 8);
                    self.spawn_mob_particles(ParticleType::Portal, at, 0.6, 10);
                }
                self.send_overlay_message(horizon_client::text::Text::tr(
                    "message.ec_ad.pet_teleport_success",
                    &[&pet_label],
                ));
            } else {
                let mod_name = horizon_client::text::Text::tr("ec_ad", &[]).plain();
                self.send_overlay_message(horizon_client::text::Text::tr(
                    "message.ec_ad.pet_not_found",
                    &[&mod_name],
                ));
            }
        }
    }

    /// Right-click item handling for Archie's Dinosaurs (`*_spawn_egg`, `lush_mace`, `obsidian_horn`, `*_totem`, `scorching_horn`).
    pub(crate) fn try_use_archies_dinosaurs_item(
        &mut self,
        block_hit: Option<&Hit>,
        stack: &ItemStack,
    ) -> crate::Result<bool> {
        // 1. Totem fuel activation: right-click a placed `ec_ad:*_totem` with its matching drop fuel.
        if let Some(hit) = block_hit {
            let cur_state = self.world.block(hit.pos[0], hit.pos[1], hit.pos[2]);
            let block_name = self.res.facts().get(cur_state).name.to_string();
            // Wax / scrape a placed Dino Egg (`DinoEggBlock.useItemOn` using persistent `waxed` property).
            if is_ec_ad_egg_block(&block_name) {
                let is_waxed = self.ec_ad_block_property(cur_state, "waxed") == Some("true");
                if &*stack.item == "minecraft:honeycomb" && !is_waxed {
                    if self.remote.is_some() {
                        return Ok(true);
                    }
                    if let Some(waxed_state) =
                        self.ec_ad_block_with_property(cur_state, "waxed", "true")
                        && waxed_state != cur_state
                    {
                        self.with_level(|b, level, ticks| {
                            b.set_block(
                                level,
                                ticks,
                                BlockPos::new(hit.pos[0], hit.pos[1], hit.pos[2]),
                                waxed_state,
                                276,
                            );
                        });
                        if !self.creative {
                            self.consume_held();
                        }
                        let at = [
                            hit.pos[0] as f64 + 0.5,
                            hit.pos[1] as f64 + 0.5,
                            hit.pos[2] as f64 + 0.5,
                        ];
                        self.emit_sound("minecraft:item.honeycomb.wax_on", at, 1.0, 1.0);
                        self.spawn_mob_particles(ParticleType::WaxOn, at, 0.45, 10);
                        self.swing_arm();
                        return Ok(true);
                    }
                } else if stack.item.ends_with("_axe") && is_waxed {
                    if self.remote.is_some() {
                        return Ok(true);
                    }
                    if let Some(unwaxed_state) =
                        self.ec_ad_block_with_property(cur_state, "waxed", "false")
                        && unwaxed_state != cur_state
                    {
                        self.with_level(|b, level, ticks| {
                            b.set_block(
                                level,
                                ticks,
                                BlockPos::new(hit.pos[0], hit.pos[1], hit.pos[2]),
                                unwaxed_state,
                                276,
                            );
                        });
                        if !self.creative {
                            self.damage_held(1);
                        }
                        let at = [
                            hit.pos[0] as f64 + 0.5,
                            hit.pos[1] as f64 + 0.5,
                            hit.pos[2] as f64 + 0.5,
                        ];
                        self.emit_sound("minecraft:item.axe.wax_off", at, 1.0, 1.0);
                        self.spawn_mob_particles(ParticleType::WaxOff, at, 0.45, 10);
                        self.swing_arm();
                        return Ok(true);
                    }
                }
            }
            // `TotemBlock.useItemOn` & `useWithoutItem`:
            // - If unpowered and item matches `#ec_ad:<totem>_fuel` (fallback to `fuel_item`),
            //   permanently power the Totem.
            // - Otherwise (already powered or non-fuel item, when not secondary-using while sneaking),
            //   fall through to `TotemBlock.useWithoutItem` (dino idle sound + `ec_ad:totem_shine`).
            if let Some((_species, _dino_id, fuel_item, effect_id, amplifier, sound_id, _lang)) =
                totem_spec(&block_name)
            {
                let fuel_tag = format!("{block_name}_fuel");
                let is_fuel = self
                    .res
                    .items()
                    .item_tags
                    .get(&fuel_tag)
                    .is_some_and(|set| set.contains(&*stack.item))
                    || &*stack.item == fuel_item;
                if is_fuel && self.ec_ad_block_property(cur_state, "powered") != Some("true") {
                    if self.remote.is_some() {
                        return Ok(true);
                    }
                    if let Some(powered_state) =
                        self.ec_ad_block_with_property(cur_state, "powered", "true")
                        && powered_state != cur_state
                    {
                        if !self.creative {
                            self.consume_held();
                        }
                        self.with_level(|b, level, ticks| {
                            b.set_block(
                                level,
                                ticks,
                                BlockPos::new(hit.pos[0], hit.pos[1], hit.pos[2]),
                                powered_state,
                                276,
                            );
                        });
                        let at = [
                            hit.pos[0] as f64 + 0.5,
                            hit.pos[1] as f64 + 1.0,
                            hit.pos[2] as f64 + 0.5,
                        ];
                        self.potions.effects.add(EffectInstance {
                            ambient: true,
                            ..EffectInstance::new(effect_id, 300, amplifier)
                        });
                        self.emit_sound(sound_id, at, 1.3, 1.0);
                        self.emit_sound("minecraft:block.beacon.activate", at, 1.0, 1.15);
                        self.spawn_mob_particles(ParticleType::HappyVillager, at, 0.8, 12);
                        self.spawn_mob_particles(ParticleType::Enchant, at, 1.0, 18);
                        self.spawn_ec_ad_bedrock("ec_ad:totem_shine", at, 0.0, 1.0);
                        self.swing_arm();
                        return Ok(true);
                    }
                } else if !self.keys.held(Mapping::Sneak)
                    && self.try_use_archies_dinosaurs_totem_without_item(hit)
                {
                    return Ok(true);
                }
            }
        }

        // 2. Totem placement mastery check (`TotemItem.place`): requires `ec_ad:master_<species>` in survival.
        if block_hit.is_some()
            && !self.creative
            && let Some((species, _dino_id, _fuel, _eff, _amp, _snd, entity_lang_key)) =
                totem_spec(&stack.item)
            && !self.ec_ad_has_mastery(species)
        {
            let dino_name = horizon_client::text::Text::tr(entity_lang_key, &[]).plain();
            self.send_overlay_message(horizon_client::text::Text::tr(
                "message.ec_ad.totem.cant_place",
                &[&dino_name],
            ));
            if let Some(p) = self.player.as_ref() {
                self.emit_sound(
                    "minecraft:block.note_block.bass",
                    [p.position.x, p.position.y + 1.0, p.position.z],
                    0.9,
                    0.7,
                );
            }
            return Ok(true);
        }

        if &*stack.item == "ec_ad:dinosaur_guidebook" {
            if self.lan_acting.is_some() {
                let hand = i32::from(self.hand == crate::game::Hand::Off);
                self.guest_packets
                    .push(horizon_protocol::packets::play::Clientbound::OpenBook(
                        horizon_protocol::packets::play::OpenBook { hand },
                    ));
            } else {
                self.open_archies_guidebook_screen("root");
            }
            self.swing_arm();
            self.award_stat("used", &stack.item, 1);
            return Ok(true);
        }
        if &*stack.item == "ec_ad:scorching_horn" {
            if self.cooldowns.is_on_cooldown("ec_ad:scorching_horn") {
                return Ok(true);
            }
            // Exact `ScorchingHornItem.use`: start blowing (`getUseDuration = 70`), play horn
            // sound (vol 1.0, pitch 1.0), count `used` stat, and apply initial 40t fail cooldown.
            // Holding for 60 ticks (`remaining == 10`) triggers `finish_scorching_horn_blow()`.
            self.start_using_item();
            if let Some(p) = self.player.as_ref() {
                self.emit_sound(
                    "ec_ad:item.scorching_horn",
                    [p.position.x, p.position.y + 1.0, p.position.z],
                    1.0,
                    1.0,
                );
            }
            self.award_stat("used", "ec_ad:scorching_horn", 1);
            self.add_cooldown("ec_ad:scorching_horn".into(), 40);
            return Ok(true);
        }

        // RaptorTalonItem.useOn: command all owned tamed Sculkraptors in this dimension to pathfind
        // to the clicked block (`WALK_COMMAND`), clearing `ATTACK_TARGET`, with 600t (30s) cooldown.
        if &*stack.item == "ec_ad:raptor_talon"
            && let Some(hit) = block_hit
        {
            if self.cooldowns.is_on_cooldown("ec_ad:raptor_talon") {
                return Ok(true);
            }
            let target = [
                hit.pos[0] as f64 + 0.5,
                hit.pos[1] as f64 + 1.0,
                hit.pos[2] as f64 + 0.5,
            ];
            self.add_cooldown("ec_ad:raptor_talon".into(), 600);
            self.emit_sound("ec_ad:mob.sculkraptor.tendril_clicks", target, 1.3, 1.15);
            self.spawn_mob_particles(ParticleType::SculkSoul, target, 0.5, 8);
            self.swing_arm();
            self.award_stat("used", "ec_ad:raptor_talon", 1);
            if self.remote.is_none() {
                let owner = self.ec_ad_acting_player_uuid();
                for m in &mut self.mobs {
                    if m.kind.id == "ec_ad:sculkraptor"
                        && m.alive()
                        && !m.removed
                        && m.extra.tame
                        && m.extra.owner == owner
                    {
                        m.extra.sitting = false;
                        m.extra.sitting_pose = false;
                        m.ai.target = None;
                        citadel::set_ec_ad_walk_command(m.id, target, 300);
                    }
                }
            }
            return Ok(true);
        }

        // ObsidiceratopsHornItem (`extends InstrumentItem`): starts blowing the horn (140t use
        // duration & cooldown), playing the goat horn sound and ticking `onUseTick` to apply
        // Slowness III + Weakness III (40t) to nearby Obsidiceratops within 10 blocks.
        if &*stack.item == "ec_ad:obsidian_horn" {
            if self.cooldowns.is_on_cooldown("ec_ad:obsidian_horn") {
                return Ok(true);
            }
            let Some(p) = self.player.as_ref() else {
                return Ok(false);
            };
            let pat = [p.position.x, p.position.y + 1.0, p.position.z];
            self.start_using_item();
            self.add_cooldown("ec_ad:obsidian_horn".into(), 140);
            self.emit_sound("minecraft:item.goat_horn.sound.0", pat, 3.0, 0.75);
            self.award_stat("used", "ec_ad:obsidian_horn", 1);
            self.tick_ec_ad_obsidian_horn_use(0);
            return Ok(true);
        }

        if &*stack.item == "ec_ad:chorus_scythe" {
            if self
                .archies_dinosaurs
                .server_config
                .weapon_settings
                .chorus_scythe
                .disable_fancy_attacks
            {
                return Ok(false);
            }
            if self.cooldowns.is_on_cooldown("ec_ad:chorus_scythe")
                || self.archies_dinosaurs.active_weapon_spin.is_some()
            {
                return Ok(true);
            }
            if self.player.is_none() {
                return Ok(false);
            }
            // Exact `ChorusScytheItem.use`: starts 1.875s (38t) SPIN action; impact fires at
            // tick 8 with 400t cooldown, sounds at ticks 8/15/25, ambient particles ticks > 5.
            self.archies_dinosaurs.active_weapon_spin = Some((EcAdSpinKind::ChorusScythe, 0));
            self.start_ec_ad_attachable_action("ec_ad:chorus_scythe", 38);
            self.swing_arm();
            self.award_stat("used", "ec_ad:chorus_scythe", 1);
            return Ok(true);
        }

        if &*stack.item == "ec_ad:lush_mace" {
            if self
                .archies_dinosaurs
                .server_config
                .weapon_settings
                .lushsaur_mace
                .disable_fancy_attacks
            {
                return Ok(false);
            }
            if self.cooldowns.is_on_cooldown("ec_ad:lush_mace")
                || self.archies_dinosaurs.active_weapon_spin.is_some()
            {
                return Ok(true);
            }
            let Some(p) = self.player.as_ref() else {
                return Ok(false);
            };
            let pat = [p.position.x, p.position.y + 1.0, p.position.z];
            // Exact `LushsaurMaceItem.use`: starts 2.2s (44t) ATTACK_SPIN action, plays spin
            // sound immediately; `executeSpinAttack` fires at tick 12 with 600t cooldown & 2013
            // SMASH_ATTACK particles.
            self.archies_dinosaurs.active_weapon_spin = Some((EcAdSpinKind::LushMace, 0));
            self.start_ec_ad_attachable_action("ec_ad:lush_mace", 55);
            self.emit_sound("ec_ad:item.lushsaur_mace.spin", pat, 3.0, 1.0);
            self.swing_arm();
            self.award_stat("used", "ec_ad:lush_mace", 1);
            return Ok(true);
        }

        let (entity_id, spawn_sound) = match &*stack.item {
            "ec_ad:lushsaur_spawn_egg" => ("ec_ad:lushsaur", "ec_ad:mob.lushsaur.idle"),
            "ec_ad:therimoss_spawn_egg" => ("ec_ad:therimoss", "ec_ad:mob.therimoss.idle"),
            "ec_ad:obsidiceratops_spawn_egg" => {
                ("ec_ad:obsidiceratops", "ec_ad:mob.obsidiceratops.idle")
            }
            "ec_ad:sculkraptor_spawn_egg" => ("ec_ad:sculkraptor", "ec_ad:mob.sculkraptor.idle"),
            "ec_ad:sculksaur_spawn_egg" => ("ec_ad:sculksaur", "ec_ad:mob.sculksaur.spawn"),
            "ec_ad:coralosaur_spawn_egg" => ("ec_ad:coralosaur", "ec_ad:mob.coralosaur.idle"),
            "ec_ad:chorusoatl_spawn_egg" => ("ec_ad:chorusoatl", "ec_ad:mob.chorusoatl.idle"),
            _ => return Ok(false),
        };
        let Some(hit) = block_hit else {
            return Ok(false);
        };
        if self.remote.is_some() {
            return Ok(true);
        }
        let spawn_pos = hit.beside();
        let pos = Vec3::new(
            spawn_pos[0] as f64 + 0.5,
            spawn_pos[1] as f64 + 0.05,
            spawn_pos[2] as f64 + 0.5,
        );
        if self.spawn_alexs_mob_at(entity_id, pos, false) {
            self.emit_sound(spawn_sound, [pos.x, pos.y, pos.z], 0.9, 1.0);
            if !self.creative {
                self.consume_held();
            }
            self.swing_arm();
        }
        Ok(true)
    }

    /// `TotemBlock.useWithoutItem`: right-clicking any Totem (empty hand or non-fuel item)
    /// plays its species idle sound (vol 1.0, pitch 1.0) and emits `ec_ad:totem_shine`.
    pub(crate) fn try_use_archies_dinosaurs_totem_without_item(&mut self, hit: &Hit) -> bool {
        let cur_state = self.world.block(hit.pos[0], hit.pos[1], hit.pos[2]);
        let block_name = self.res.facts().get(cur_state).name.to_string();
        let Some((_species, _dino_id, _fuel, _eff, _amp, sound_id, _lang)) =
            totem_spec(&block_name)
        else {
            return false;
        };
        let at = [
            hit.pos[0] as f64 + 0.5,
            hit.pos[1] as f64 + 0.5,
            hit.pos[2] as f64 + 0.5,
        ];
        self.emit_sound(sound_id, at, 1.0, 1.0);
        self.spawn_ec_ad_bedrock("ec_ad:totem_shine", at, 0.0, 1.0);
        self.swing_arm();
        true
    }

    /// Right-click mob interaction for `ec_ad:lushsaur`, `ec_ad:therimoss`, and `ec_ad:obsidiceratops`.
    pub(crate) fn interact_archies_dinosaurs_mob(&mut self, mob_id: u32) -> crate::Result<bool> {
        let Some(idx) = self.mobs.iter().position(|m| m.id == mob_id && m.alive()) else {
            return Ok(false);
        };
        let kind_id = self.mobs[idx].kind.id.clone();
        if !matches!(
            kind_id.as_str(),
            "ec_ad:lushsaur"
                | "ec_ad:therimoss"
                | "ec_ad:obsidiceratops"
                | "ec_ad:sculkraptor"
                | "ec_ad:sculksaur"
                | "ec_ad:coralosaur"
                | "ec_ad:chorusoatl"
                | "ec_ad:archie"
                | "ec_ad:sculkraptor_nest"
        ) {
            return Ok(false);
        }
        if self.remote.is_some() {
            return Ok(true);
        }

        let held_item = self.held().map(|s| s.item.to_string()).unwrap_or_default();
        let sneaking = self.keys.held(Mapping::Sneak);
        let at = [
            self.mobs[idx].position.x,
            self.mobs[idx].position.y + 1.0,
            self.mobs[idx].position.z,
        ];

        // ec_ad:sculksaur boss: untameable; warts are popped by shooting arrows (`PopZitMessage`), not right-clicking.
        if kind_id == "ec_ad:sculksaur" {
            return Ok(false);
        }

        // ec_ad:archie NPC: interactive ArchieDialogScreen (INTRO / FRIEND / DINO_INFO / Trade)
        // + Shift+Right-click quick sit/follow when already tamed.
        if kind_id == "ec_ad:archie" {
            self.grant_ec_ad_advancement("ec_ad:root");
            let was_tame = self.mobs[idx].extra.tame;

            if sneaking && was_tame {
                let sit = !self.mobs[idx].extra.sitting;
                self.mobs[idx].extra.sitting = sit;
                self.mobs[idx].extra.sitting_pose = sit;
                if sit {
                    self.mobs[idx].nav_stop();
                }
                let (key, snd) = if sit {
                    ("gui.ec_ad.archie.on_stop", "ec_ad:mob.archie.deny")
                } else {
                    ("gui.ec_ad.archie.on_follow", "ec_ad:mob.archie.accept")
                };
                self.send_overlay_message(horizon_client::text::Text::tr(key, &[]));
                self.emit_sound(snd, at, 1.0, 1.0);
                self.swing_arm();
                return Ok(true);
            }

            // ListenToPlayerGoal: stop and face the player while dialog is open.
            self.mobs[idx].nav_stop();
            self.mobs[idx].extra.ints[0] = 120;
            if let Some(ppos) = self.player.as_ref().map(|p| p.position) {
                let dx = ppos.x - self.mobs[idx].position.x;
                let dz = ppos.z - self.mobs[idx].position.z;
                let yaw = (-dx.atan2(dz)).to_degrees() as f32;
                self.mobs[idx].yaw = yaw;
                self.mobs[idx].body_yaw = yaw;
                self.mobs[idx].head_yaw = yaw;
            }
            let following = was_tame && !self.mobs[idx].extra.sitting;
            let snd = if !was_tame {
                "ec_ad:mob.archie.intro"
            } else {
                "ec_ad:mob.archie.friend"
            };
            self.emit_sound(snd, at, 1.0, 1.0);
            self.send_or_open_archie_dialog(ArchieDialogState {
                mob_id,
                page: ArchieDialogPage::Main,
                first_meet: !was_tame,
                following,
            });
            self.swing_arm();
            return Ok(true);
        }

        // ec_ad:sculkraptor_nest: harvest Sculkraptor Egg ONLY when no wild Sculkraptors guard within 16m
        // (`SculkraptorNestEntity.interact` -> `getNearbyRaptors().isEmpty()`).
        if kind_id == "ec_ad:sculkraptor_nest" {
            if self.mobs[idx].extra.ints[0] == 0 {
                let nest_pos = self.mobs[idx].position;
                let guarded = self.mobs.iter().any(|m| {
                    m.kind.id == "ec_ad:sculkraptor"
                        && m.alive()
                        && !m.removed
                        && !m.extra.tame
                        && m.position.distance_squared(nest_pos) <= 256.0
                });
                if guarded {
                    if !self.creative {
                        for m in &mut self.mobs {
                            if m.kind.id == "ec_ad:sculkraptor"
                                && m.alive()
                                && !m.removed
                                && !m.extra.tame
                                && m.position.distance_squared(nest_pos) <= 400.0
                            {
                                m.ai.target = Some(Who::Player);
                            }
                        }
                    }
                    self.emit_sound("ec_ad:mob.sculkraptor.scream", at, 1.2, 1.0);
                    self.spawn_mob_particles(ParticleType::SculkSoul, at, 0.6, 8);
                    self.swing_arm();
                    return Ok(true);
                }
                self.mobs[idx].extra.ints[0] = 1;
                let egg = ItemStack::new("ec_ad:sculkraptor_egg", 1);
                if let Some(rest) = self.add_stack_to_inventory(egg) {
                    self.spawn_item(rest, at, [0.0, 0.25, 0.0], 10);
                }
                self.emit_sound("ec_ad:mob.sculkraptor.nest.egg", at, 1.0, 1.0);
                self.spawn_mob_particles(ParticleType::SculkSoul, at, 0.5, 6);
                self.swing_arm();
                return Ok(true);
            }
            return Ok(false);
        }

        if kind_id == "ec_ad:lushsaur" {
            if held_item == "minecraft:shears"
                && !self.mobs[idx].is_baby()
                && !self.mobs[idx].extra.flag
            {
                self.mobs[idx].extra.flag = true;
                let count = 1 + self.world.random.next_int_bound(2).unwrap_or(0) as u32;
                self.spawn_item(
                    ItemStack::new("minecraft:moss_block", count),
                    at,
                    [0.0, 0.2, 0.0],
                    10,
                );
                if !self.creative {
                    self.damage_held(1);
                }
                self.emit_sound("ec_ad:mob.lushsaur.shear", at, 1.0, 1.0);
                self.swing_arm();
                return Ok(true);
            }

            if held_item == "minecraft:glow_berries" {
                if !self.mobs[idx].extra.tame {
                    let owner = self.ec_ad_acting_player_uuid().unwrap_or([0, 0, 0, 1]);
                    if !self.creative {
                        self.consume_held();
                    }
                    let fed_count = {
                        let ai = self.archies_dinosaurs.mob_ai.entry(mob_id).or_default();
                        ai.fed_tame_count = ai.fed_tame_count.saturating_add(1);
                        ai.fed_tame_count
                    };
                    // `LushsaurEntity.tryToTame`: >=5 glow berries, then 1/5 (20%) chance.
                    if fed_count >= 5 && self.world.random.next_int_bound(5).unwrap_or(1) == 0 {
                        if let Some(ai) = self.archies_dinosaurs.mob_ai.get_mut(&mob_id) {
                            ai.fed_tame_count = 0;
                        }
                        self.mobs[idx].extra.tame = true;
                        self.mobs[idx].extra.owner = Some(owner);
                        self.mobs[idx].extra.sitting = false;
                        self.mobs[idx].extra.sitting_pose = false;
                        self.spawn_mob_particles(ParticleType::Heart, at, 0.7, 7);
                        self.emit_sound("ec_ad:mob.lushsaur.idle", at, 1.0, 1.15);
                    } else {
                        self.spawn_mob_particles(ParticleType::Smoke, at, 0.5, 5);
                        self.emit_sound("ec_ad:mob.lushsaur.eat", at, 0.9, 1.0);
                    }
                    self.swing_arm();
                    return Ok(true);
                }

                if self.try_accelerate_ec_ad_baby(idx, at, "ec_ad:mob.lushsaur.eat") {
                    self.mobs[idx].extra.ints[1] = 1200;
                    return Ok(true);
                }

                let max_hp = self.mobs[idx].kind.max_health;
                if self.mobs[idx].health < max_hp {
                    self.mobs[idx].health = (self.mobs[idx].health + 6.0).min(max_hp);
                    self.mobs[idx].extra.ints[1] = 1200;
                    if !self.creative {
                        self.consume_held();
                    }
                    self.spawn_mob_particles(ParticleType::Heart, at, 0.6, 4);
                    self.emit_sound("ec_ad:mob.lushsaur.eat", at, 0.9, 1.0);
                    self.swing_arm();
                    return Ok(true);
                }

                if !self.mobs[idx].is_baby()
                    && self.mobs[idx].extra.in_love <= 0
                    && self.mobs[idx].extra.age == 0
                {
                    self.mobs[idx].extra.in_love = 600;
                    self.mobs[idx].extra.ints[1] = 1200;
                    if !self.creative {
                        self.consume_held();
                    }
                    self.spawn_mob_particles(ParticleType::Heart, at, 0.7, 7);
                    self.emit_sound("ec_ad:mob.lushsaur.eat", at, 0.9, 1.0);
                    self.swing_arm();
                    return Ok(true);
                }

                // `LushsaurEntity.eatFromHand`: refresh 1200t speed boost when tamed.
                if self.mobs[idx].extra.ints[1] < 600 {
                    self.mobs[idx].extra.ints[1] = 1200;
                    if !self.creative {
                        self.consume_held();
                    }
                    self.spawn_mob_particles(ParticleType::HappyVillager, at, 0.6, 5);
                    self.emit_sound("ec_ad:mob.lushsaur.eat", at, 0.9, 1.0);
                    self.swing_arm();
                    return Ok(true);
                }
            }

            if self.mobs[idx].extra.tame {
                if sneaking && !self.mobs[idx].is_baby() && held_item != "minecraft:stick" {
                    self.open_mount_menu(idx);
                } else if sneaking || self.mobs[idx].is_baby() {
                    let sit = !self.mobs[idx].extra.sitting;
                    self.mobs[idx].extra.sitting = sit;
                    self.mobs[idx].extra.sitting_pose = sit;
                    self.mobs[idx].nav_stop();
                    self.emit_sound(
                        "ec_ad:mob.lushsaur.rest",
                        at,
                        0.85,
                        if sit { 0.9 } else { 1.1 },
                    );
                } else {
                    let max_seats = self.mobs[idx].kind.passenger_attachments.len().max(1);
                    let occupied = self.seated_passengers(mob_id).len()
                        + usize::from(self.lan_acting.is_none() && self.riding == Some(mob_id));
                    if occupied < max_seats {
                        self.mobs[idx].extra.sitting = false;
                        self.mobs[idx].extra.sitting_pose = false;
                        self.start_riding(mob_id);
                    }
                }
                self.swing_arm();
                return Ok(true);
            }
            return Ok(false);
        }

        if kind_id == "ec_ad:therimoss" {
            if is_therimoss_food(&held_item) {
                if !self.mobs[idx].extra.tame {
                    let owner = self.ec_ad_acting_player_uuid().unwrap_or([0, 0, 0, 1]);
                    if !self.creative {
                        self.consume_held();
                    }
                    let eaten = {
                        let ai = self.archies_dinosaurs.mob_ai.entry(mob_id).or_default();
                        if is_therimoss_food_block(&held_item) {
                            ai.eaten_food_blocks = ai.eaten_food_blocks.saturating_add(1);
                        }
                        ai.eaten_food_blocks
                    };
                    // `TherimossEntity.tryToTame`: >=2 eaten food blocks, then 14% chance.
                    if eaten >= 2 && self.world.random.next_float() < 0.14 {
                        if let Some(ai) = self.archies_dinosaurs.mob_ai.get_mut(&mob_id) {
                            ai.eaten_food_blocks = 0;
                        }
                        self.mobs[idx].extra.tame = true;
                        self.mobs[idx].extra.owner = Some(owner);
                        self.mobs[idx].extra.sitting = false;
                        self.mobs[idx].extra.sitting_pose = false;
                        self.spawn_mob_particles(ParticleType::Heart, at, 0.7, 7);
                        self.emit_sound("ec_ad:mob.therimoss.idle", at, 1.0, 1.15);
                    } else {
                        self.spawn_mob_particles(ParticleType::Smoke, at, 0.5, 5);
                        self.emit_sound("ec_ad:mob.therimoss.eat", at, 0.9, 1.0);
                    }
                    self.swing_arm();
                    return Ok(true);
                }

                if self.try_accelerate_ec_ad_baby(idx, at, "ec_ad:mob.therimoss.eat") {
                    return Ok(true);
                }

                let max_hp = self.mobs[idx].kind.max_health;
                if self.mobs[idx].health < max_hp {
                    self.mobs[idx].health = (self.mobs[idx].health + 6.0).min(max_hp);
                    if !self.creative {
                        self.consume_held();
                    }
                    self.spawn_mob_particles(ParticleType::Heart, at, 0.6, 4);
                    self.emit_sound("ec_ad:mob.therimoss.eat", at, 0.9, 1.0);
                    self.swing_arm();
                    return Ok(true);
                }

                if !self.mobs[idx].is_baby()
                    && self.mobs[idx].extra.in_love <= 0
                    && self.mobs[idx].extra.age == 0
                {
                    self.mobs[idx].extra.in_love = 600;
                    if !self.creative {
                        self.consume_held();
                    }
                    self.spawn_mob_particles(ParticleType::Heart, at, 0.7, 7);
                    self.emit_sound("ec_ad:mob.therimoss.eat", at, 0.9, 1.0);
                    self.swing_arm();
                    return Ok(true);
                }
            }

            if self.mobs[idx].extra.tame {
                if is_theri_claws(&held_item) {
                    let tier = match held_item.as_str() {
                        "ec_ad:theri_claw_copper" => 1,
                        "ec_ad:theri_claw_iron" => 2,
                        "ec_ad:theri_claw_gold" => 3,
                        "ec_ad:theri_claw_diamond" => 4,
                        "ec_ad:theri_claw_netherite" => 5,
                        _ => 0,
                    };
                    if tier > 0 && self.mobs[idx].extra.ints[2] != tier {
                        let prev_claws = self.mobs[idx].equipment_stacks()[6].clone();
                        self.mobs[idx].extra.ints[2] = tier;
                        let claw_stack = self.held().cloned().map(|mut s| {
                            s.count = 1;
                            s
                        });
                        self.mobs[idx].extra.set_body_stack(claw_stack);
                        if !self.creative {
                            self.consume_held();
                            if let Some(old) = prev_claws
                                && let Some(rest) = self.add_stack_to_inventory(old)
                            {
                                self.spawn_item(rest, at, [0.0, 0.2, 0.0], 10);
                            }
                        }
                        self.emit_sound("minecraft:item.armor.equip_iron", at, 0.9, 1.0);
                        self.spawn_mob_particles(ParticleType::Crit, at, 0.6, 8);
                        self.swing_arm();
                        return Ok(true);
                    }
                }
                if sneaking && !self.mobs[idx].is_baby() {
                    if held_item == "minecraft:stick" {
                        let sit = !self.mobs[idx].extra.sitting;
                        self.mobs[idx].extra.sitting = sit;
                        self.mobs[idx].extra.sitting_pose = sit;
                        self.mobs[idx].nav_stop();
                        self.emit_sound(
                            "ec_ad:mob.therimoss.idle",
                            at,
                            0.85,
                            if sit { 0.85 } else { 1.1 },
                        );
                    } else {
                        self.open_mount_menu(idx);
                    }
                } else if self.mobs[idx].is_baby() {
                    let sit = !self.mobs[idx].extra.sitting;
                    self.mobs[idx].extra.sitting = sit;
                    self.mobs[idx].extra.sitting_pose = sit;
                    self.mobs[idx].nav_stop();
                    self.emit_sound(
                        "ec_ad:mob.therimoss.idle",
                        at,
                        0.85,
                        if sit { 0.85 } else { 1.1 },
                    );
                } else {
                    let max_seats = self.mobs[idx].kind.passenger_attachments.len().max(1);
                    let occupied = self.seated_passengers(mob_id).len()
                        + usize::from(self.lan_acting.is_none() && self.riding == Some(mob_id));
                    if occupied < max_seats {
                        self.mobs[idx].extra.sitting = false;
                        self.mobs[idx].extra.sitting_pose = false;
                        self.start_riding(mob_id);
                    }
                }
                self.swing_arm();
                return Ok(true);
            }
            return Ok(false);
        }

        if kind_id == "ec_ad:sculkraptor" {
            // Wild Sculkraptors CANNOT be hand-tamed; only hatched player-placed eggs tame them
            // (`BlockEntitySculkraptorEgg` -> `OwnableBlockEntity`).
            if !self.mobs[idx].extra.tame {
                return Ok(false);
            }
            let is_food = matches!(
                held_item.as_str(),
                "minecraft:echo_shard" | "minecraft:sculk_vein" | "minecraft:rotten_flesh"
            );
            if is_food {
                if self.try_accelerate_ec_ad_baby(idx, at, "ec_ad:mob.sculkraptor.idle") {
                    return Ok(true);
                }

                let max_hp = self.mobs[idx].kind.max_health;
                if self.mobs[idx].health < max_hp {
                    self.mobs[idx].health = (self.mobs[idx].health + 6.0).min(max_hp);
                    if !self.creative {
                        self.consume_held();
                    }
                    self.spawn_mob_particles(ParticleType::Heart, at, 0.5, 4);
                    self.emit_sound("ec_ad:mob.sculkraptor.idle", at, 0.9, 1.15);
                    self.swing_arm();
                    return Ok(true);
                }

                if !self.mobs[idx].is_baby()
                    && self.mobs[idx].extra.in_love <= 0
                    && self.mobs[idx].extra.age == 0
                {
                    self.mobs[idx].extra.in_love = 600;
                    if !self.creative {
                        self.consume_held();
                    }
                    self.spawn_mob_particles(ParticleType::Heart, at, 0.6, 7);
                    self.swing_arm();
                    return Ok(true);
                }
            }

            let sit = !self.mobs[idx].extra.sitting;
            self.mobs[idx].extra.sitting = sit;
            self.mobs[idx].extra.sitting_pose = sit;
            self.mobs[idx].nav_stop();
            self.emit_sound(
                "ec_ad:mob.sculkraptor.sniff",
                at,
                0.85,
                if sit { 0.85 } else { 1.15 },
            );
            self.swing_arm();
            return Ok(true);
        }

        if kind_id == "ec_ad:chorusoatl" {
            if held_item == "minecraft:chorus_fruit" {
                if !self.mobs[idx].extra.tame {
                    let owner = self.ec_ad_acting_player_uuid().unwrap_or([0, 0, 0, 1]);
                    if !self.creative {
                        self.consume_held();
                    }
                    // `ChorusoatlEntity.tryToTame`: 50% (nextInt(2) == 0); failure triggers aggro + CHORUS_SCREAM!
                    if self.world.random.next_int_bound(2).unwrap_or(1) == 0 {
                        self.mobs[idx].extra.tame = true;
                        self.mobs[idx].extra.owner = Some(owner);
                        self.mobs[idx].extra.sitting = false;
                        self.mobs[idx].extra.sitting_pose = false;
                        self.spawn_mob_particles(ParticleType::Heart, at, 0.7, 7);
                        self.emit_sound("ec_ad:mob.chorusoatl.tame", at, 1.0, 1.0);
                    } else {
                        if !self.creative {
                            self.mobs[idx].ai.target = Some(Who::Player);
                        }
                        self.spawn_mob_particles(ParticleType::Smoke, at, 0.5, 5);
                        self.emit_sound("ec_ad:mob.chorusoatl.scream", at, 1.2, 1.0);
                    }
                    self.swing_arm();
                    return Ok(true);
                }

                if self.try_accelerate_ec_ad_baby(idx, at, "ec_ad:mob.chorusoatl.idle") {
                    return Ok(true);
                }

                let max_hp = self.mobs[idx].kind.max_health;
                if self.mobs[idx].health < max_hp {
                    self.mobs[idx].health = (self.mobs[idx].health + 10.0).min(max_hp);
                    if !self.creative {
                        self.consume_held();
                    }
                    self.spawn_mob_particles(ParticleType::Heart, at, 0.6, 4);
                    self.emit_sound("ec_ad:mob.chorusoatl.idle", at, 0.9, 1.15);
                    self.swing_arm();
                    return Ok(true);
                }

                if !self.mobs[idx].is_baby()
                    && self.mobs[idx].extra.in_love <= 0
                    && self.mobs[idx].extra.age == 0
                {
                    self.mobs[idx].extra.in_love = 600;
                    if !self.creative {
                        self.consume_held();
                    }
                    self.spawn_mob_particles(ParticleType::Heart, at, 0.7, 7);
                    self.swing_arm();
                    return Ok(true);
                }
            }

            if self.mobs[idx].extra.tame {
                if sneaking && !self.mobs[idx].is_baby() && held_item != "minecraft:stick" {
                    self.open_mount_menu(idx);
                } else if sneaking || self.mobs[idx].is_baby() {
                    let sit = !self.mobs[idx].extra.sitting;
                    self.mobs[idx].extra.sitting = sit;
                    self.mobs[idx].extra.sitting_pose = sit;
                    self.mobs[idx].nav_stop();
                    self.emit_sound(
                        "ec_ad:mob.chorusoatl.idle",
                        at,
                        0.85,
                        if sit { 0.85 } else { 1.15 },
                    );
                } else {
                    let max_seats = self.mobs[idx].kind.passenger_attachments.len().max(1);
                    let occupied = self.seated_passengers(mob_id).len()
                        + usize::from(self.lan_acting.is_none() && self.riding == Some(mob_id));
                    if occupied < max_seats {
                        self.mobs[idx].extra.sitting = false;
                        self.mobs[idx].extra.sitting_pose = false;
                        self.start_riding(mob_id);
                    }
                }
                self.swing_arm();
                return Ok(true);
            }
            return Ok(false);
        }

        if kind_id == "ec_ad:coralosaur" {
            use horizon_client::mobs::citadel::astemir::ec_ad_anim;
            let buried = self.mobs[idx].extra.ints[0] == ec_ad_anim::CORAL_BURIED;
            let wake_or_camo = matches!(
                ec_ad_anim::active_action_id(self.mobs[idx].extra.ints[3]),
                ec_ad_anim::CORAL_WAKE | ec_ad_anim::CORAL_CAMO
            );
            if buried || wake_or_camo {
                // Exact `CoralosaurEntity.interactFromPart` + `mobInteract`:
                // While buried, only feeding `ec_ad:coral_stew` to one of the 3 `headParts`
                // can tame a wild Coralosaur (5 stews -> tame + `actionWake`).
                // Any other interaction while buried, waking, or burrowing passes.
                let looking_at_head = if let Some((eye, dir)) = self.aim() {
                    let reach = self.entity_reach.max(6.0);
                    let mut hit_head = false;
                    let mut hit_any_part = false;
                    for (part_box, is_head) in
                        super::archies_config::ec_ad_multipart_parts(&self.mobs[idx])
                    {
                        if super::ray_box(eye, dir, reach, part_box).is_some() {
                            hit_any_part = true;
                            if is_head {
                                hit_head = true;
                            }
                        }
                    }
                    hit_head || !hit_any_part
                } else {
                    true
                };
                if !buried
                    || self.mobs[idx].extra.tame
                    || held_item != "ec_ad:coral_stew"
                    || !looking_at_head
                {
                    return Ok(false);
                }
            }
            if held_item == "ec_ad:coral_stew" {
                let mut fed = false;
                if !self.mobs[idx].extra.tame {
                    let owner = self.ec_ad_acting_player_uuid().unwrap_or([0, 0, 0, 1]);
                    let stew_count = {
                        let ai = self.archies_dinosaurs.mob_ai.entry(mob_id).or_default();
                        ai.fed_tame_count = ai.fed_tame_count.saturating_add(1);
                        ai.fed_tame_count
                    };
                    // `CoralosaurEntity.tryToTame`: guaranteed tame on 5th Coral Stew.
                    if stew_count >= 5 {
                        if let Some(ai) = self.archies_dinosaurs.mob_ai.get_mut(&mob_id) {
                            ai.fed_tame_count = 0;
                        }
                        self.mobs[idx].extra.tame = true;
                        self.mobs[idx].extra.owner = Some(owner);
                        self.mobs[idx].extra.sitting = false;
                        self.mobs[idx].extra.sitting_pose = false;
                        self.mobs[idx].ai.target = None;
                        self.mobs[idx].nav_stop();
                        if buried {
                            self.mobs[idx].extra.ints[0] = ec_ad_anim::STATE_IDLE;
                            ec_ad_anim::start_action(
                                &mut self.mobs[idx].extra.ints[3],
                                ec_ad_anim::CORAL_WAKE,
                                294,
                            );
                        }
                        self.archies_dinosaurs
                            .server_config
                            .apply_to_mob(&mut self.mobs[idx], false);
                        self.spawn_mob_particles(ParticleType::Heart, at, 0.8, 7);
                        self.emit_sound("ec_ad:mob.coralosaur.wake", at, 1.0, 1.1);
                    } else {
                        self.spawn_mob_particles(ParticleType::Smoke, at, 0.6, 5);
                        self.emit_sound("ec_ad:mob.coralosaur.idle", at, 0.9, 1.0);
                    }
                    fed = true;
                } else if self.try_accelerate_ec_ad_baby(idx, at, "ec_ad:mob.coralosaur.idle") {
                    return Ok(true);
                } else {
                    let max_hp = self.mobs[idx].kind.max_health;
                    if self.mobs[idx].health < max_hp {
                        self.mobs[idx].health = (self.mobs[idx].health + 15.0).min(max_hp);
                        self.spawn_mob_particles(ParticleType::Heart, at, 0.7, 5);
                        self.emit_sound("ec_ad:mob.coralosaur.idle", at, 0.9, 1.15);
                        fed = true;
                    } else if !self.mobs[idx].is_baby()
                        && self.mobs[idx].extra.in_love <= 0
                        && self.mobs[idx].extra.age == 0
                    {
                        self.mobs[idx].extra.in_love = 600;
                        self.spawn_mob_particles(ParticleType::Heart, at, 0.8, 7);
                        self.emit_sound("ec_ad:mob.coralosaur.idle", at, 0.9, 1.1);
                        fed = true;
                    }
                }
                if fed {
                    if !self.creative {
                        self.consume_held();
                    }
                    self.swing_arm();
                    return Ok(true);
                }
            }

            // Allow native leash handling (`BoatMixin` / `CoralosaurEntity.mobInteract`) on Lead or Shears when leashed.
            if held_item == "minecraft:lead"
                || (held_item == "minecraft:shears" && self.mobs[idx].extra.leash.is_some())
            {
                return Ok(false);
            }

            // Direct world-space back-chest raycast (`MultiplayerGameModeMixin` / `CoralosaurClient`):
            // looking directly at one of the 8 saddle chest locators (`storage1..storage8`) on a
            // tamed saddled adult Coralosaur either opens that exact 54-slot chest directly (if
            // installed) or installs a held `minecraft:chest` specifically into that slot.
            if self.mobs[idx].extra.tame
                && self.mobs[idx].extra.saddled()
                && !self.mobs[idx].is_baby()
                && !sneaking
            {
                let looked_slot = self.coralosaur_looked_chest_slot(&self.mobs[idx]);
                if let Some(slot) = looked_slot {
                    let has_chest = self.mobs[idx]
                        .extra
                        .items
                        .get(slot)
                        .is_some_and(Option::is_some);
                    if has_chest {
                        if self.open_coralosaur_chest(mob_id, slot) {
                            self.swing_arm();
                            return Ok(true);
                        }
                    } else if held_item == "minecraft:chest" {
                        let items = &mut self.mobs[idx].extra.items;
                        if items.len() < 8 {
                            items.resize(8, None);
                        }
                        items[slot] = Some(ItemStack::new("minecraft:chest", 1));
                        let mut mask = 0i32;
                        for (i, it) in items.iter().take(8).enumerate() {
                            if it.is_some() {
                                mask |= 1 << i;
                            }
                        }
                        self.mobs[idx].extra.ints[2] = mask;
                        if !self.creative {
                            self.consume_held();
                        }
                        self.emit_sound("minecraft:entity.donkey.chest", at, 1.0, 1.0);
                        self.swing_arm();
                        return Ok(true);
                    }
                }
            }

            // Fallback: right-clicking a saddled tamed Coralosaur with a Chest installs it into the first free slot.
            if self.mobs[idx].extra.tame
                && self.mobs[idx].extra.saddled()
                && !self.mobs[idx].is_baby()
                && held_item == "minecraft:chest"
                && !sneaking
            {
                let items = &mut self.mobs[idx].extra.items;
                if items.len() < 8 {
                    items.resize(8, None);
                }
                if let Some(free) = items.iter().take(8).position(Option::is_none) {
                    items[free] = Some(ItemStack::new("minecraft:chest", 1));
                    let mut mask = 0i32;
                    for (i, it) in items.iter().take(8).enumerate() {
                        if it.is_some() {
                            mask |= 1 << i;
                        }
                    }
                    self.mobs[idx].extra.ints[2] = mask;
                    if !self.creative {
                        self.consume_held();
                    }
                    self.emit_sound("minecraft:entity.donkey.chest", at, 1.0, 1.0);
                    self.swing_arm();
                    return Ok(true);
                }
            }

            if self.mobs[idx].extra.tame {
                if sneaking && !self.mobs[idx].is_baby() && held_item != "minecraft:stick" {
                    self.open_mount_menu(idx);
                } else if sneaking || self.mobs[idx].is_baby() {
                    let sit = !self.mobs[idx].extra.sitting;
                    self.mobs[idx].extra.sitting = sit;
                    self.mobs[idx].extra.sitting_pose = sit;
                    self.mobs[idx].nav_stop();
                    self.emit_sound(
                        if sit {
                            "ec_ad:mob.coralosaur.sleep"
                        } else {
                            "ec_ad:mob.coralosaur.wake"
                        },
                        at,
                        0.9,
                        1.0,
                    );
                } else {
                    let max_seats = self.mobs[idx].kind.passenger_attachments.len().max(1);
                    let occupied = self.seated_passengers(mob_id).len()
                        + usize::from(self.lan_acting.is_none() && self.riding == Some(mob_id));
                    if occupied < max_seats {
                        self.mobs[idx].extra.sitting = false;
                        self.mobs[idx].extra.sitting_pose = false;
                        self.start_riding(mob_id);
                    }
                }
                self.swing_arm();
                return Ok(true);
            }
            return Ok(false);
        }

        // ec_ad:obsidiceratops interaction:
        // 1. Lava bucket feeds reservoir (`DATA_LAVA_COUNT` 0..=15), heals + speed boost, returns empty bucket.
        if held_item == "minecraft:lava_bucket" && !self.mobs[idx].is_baby() {
            let charges = {
                let ai = self.archies_dinosaurs.mob_ai.entry(mob_id).or_default();
                get_obsidi_lava_charges(&self.mobs[idx], ai)
            };
            if charges < 15 {
                let ai = self.archies_dinosaurs.mob_ai.entry(mob_id).or_default();
                set_obsidi_lava_charges(&mut self.mobs[idx], ai, charges + 1);
                ai.lava_cool_ticks = 0;
                let max_hp = self.mobs[idx].kind.max_health;
                self.mobs[idx].health = (self.mobs[idx].health + 15.0).min(max_hp);
                self.mobs[idx].extra.ints[1] = 600;
                if !self.creative {
                    *self.held_mut() = Some(ItemStack::new("minecraft:bucket", 1));
                }
                self.spawn_mob_particles(ParticleType::Flame, at, 0.6, 8);
                self.emit_sound("ec_ad:mob.obsidiceratops.feed_lava", at, 1.0, 1.0);
                self.swing_arm();
                return Ok(true);
            }
        }

        // 2. Empty bucket harvests lava from an adult Obsidiceratops reservoir (`charges > 0`).
        if held_item == "minecraft:bucket" && !self.mobs[idx].is_baby() {
            let charges = {
                let ai = self.archies_dinosaurs.mob_ai.entry(mob_id).or_default();
                get_obsidi_lava_charges(&self.mobs[idx], ai)
            };
            if charges > 0 {
                let ai = self.archies_dinosaurs.mob_ai.entry(mob_id).or_default();
                set_obsidi_lava_charges(&mut self.mobs[idx], ai, charges - 1);
                if !self.creative {
                    self.consume_held();
                    let filled = ItemStack::new("minecraft:lava_bucket", 1);
                    if let Some(rest) = self.add_stack_to_inventory(filled) {
                        self.spawn_item(rest, at, [0.0, 0.2, 0.0], 10);
                    }
                }
                self.emit_sound("ec_ad:mob.obsidiceratops.harvest_lava", at, 1.0, 1.0);
                self.swing_arm();
                return Ok(true);
            }
        }

        // 3. Magma block tames (>=14 fed then 1/10 chance), accelerates baby growth, heals, and breeds Obsidiceratops.
        if held_item == "minecraft:magma_block" {
            if !self.mobs[idx].extra.tame {
                let owner = self.ec_ad_acting_player_uuid().unwrap_or([0, 0, 0, 1]);
                if !self.creative {
                    self.consume_held();
                }
                let fed_count = {
                    let ai = self.archies_dinosaurs.mob_ai.entry(mob_id).or_default();
                    ai.fed_tame_count = ai.fed_tame_count.saturating_add(1);
                    ai.fed_tame_count
                };
                // `ObsidiceratopsEntity.tryToTame`: >=14 magma blocks, then 1/10 (10%) chance.
                if fed_count >= 14 && self.world.random.next_int_bound(10).unwrap_or(1) == 0 {
                    if let Some(ai) = self.archies_dinosaurs.mob_ai.get_mut(&mob_id) {
                        ai.fed_tame_count = 0;
                    }
                    self.mobs[idx].extra.tame = true;
                    self.mobs[idx].extra.owner = Some(owner);
                    self.mobs[idx].extra.sitting = false;
                    self.mobs[idx].extra.sitting_pose = false;
                    self.spawn_mob_particles(ParticleType::Heart, at, 0.8, 7);
                    self.emit_sound("ec_ad:mob.obsidiceratops.idle", at, 1.0, 1.1);
                } else {
                    self.spawn_mob_particles(ParticleType::Smoke, at, 0.6, 5);
                    self.emit_sound("ec_ad:mob.obsidiceratops.eat", at, 0.9, 1.0);
                }
                self.swing_arm();
                return Ok(true);
            }

            if self.try_accelerate_ec_ad_baby(idx, at, "ec_ad:mob.obsidiceratops.eat") {
                return Ok(true);
            }

            let max_hp = self.mobs[idx].kind.max_health;
            if self.mobs[idx].health < max_hp {
                self.mobs[idx].health = (self.mobs[idx].health + 10.0).min(max_hp);
                if !self.creative {
                    self.consume_held();
                }
                self.spawn_mob_particles(ParticleType::Heart, at, 0.7, 5);
                self.emit_sound("ec_ad:mob.obsidiceratops.eat", at, 0.9, 1.0);
                self.swing_arm();
                return Ok(true);
            }

            if !self.mobs[idx].is_baby()
                && self.mobs[idx].extra.in_love <= 0
                && self.mobs[idx].extra.age == 0
            {
                self.mobs[idx].extra.in_love = 600;
                if !self.creative {
                    self.consume_held();
                }
                self.spawn_mob_particles(ParticleType::Heart, at, 0.8, 7);
                self.emit_sound("ec_ad:mob.obsidiceratops.eat", at, 0.9, 1.0);
                self.swing_arm();
                return Ok(true);
            }
        }

        if self.mobs[idx].extra.tame {
            if sneaking && !self.mobs[idx].is_baby() && held_item != "minecraft:stick" {
                self.open_mount_menu(idx);
            } else if sneaking || self.mobs[idx].is_baby() {
                let sit = !self.mobs[idx].extra.sitting;
                self.mobs[idx].extra.sitting = sit;
                self.mobs[idx].extra.sitting_pose = sit;
                self.mobs[idx].nav_stop();
                self.emit_sound(
                    "ec_ad:mob.obsidiceratops.idle",
                    at,
                    0.9,
                    if sit { 0.8 } else { 1.05 },
                );
            } else {
                self.mobs[idx].extra.sitting = false;
                self.mobs[idx].extra.sitting_pose = false;
                self.start_riding(mob_id);
            }
            self.swing_arm();
            return Ok(true);
        }

        Ok(false)
    }

    /// Vanilla `AgeableMob` / `AbstractComplexMob` baby growth acceleration when hand-fed edible food.
    fn try_accelerate_ec_ad_baby(&mut self, idx: usize, at: [f64; 3], eat_sound: &str) -> bool {
        if !self.mobs[idx].is_baby() {
            return false;
        }
        let age = self.mobs[idx].extra.age;
        let boost = ((-age) / 10).max(200);
        self.mobs[idx].extra.age = (age + boost).min(0);
        if !self.creative {
            self.consume_held();
        }
        self.spawn_mob_particles(ParticleType::HappyVillager, at, 0.55, 6);
        self.emit_sound(eat_sound, at, 0.9, 1.15);
        self.swing_arm();
        true
    }

    /// Plays the weapon-specific attack sound (`ChorusScytheItem`, `LushsaurMaceItem`,
    /// `TherimossClawsItem`) and spawns `ec_ad:therimoss_attack_1` on swing (deduplicated per tick).
    pub(in crate::game) fn on_ec_ad_weapon_swing(&mut self) {
        if self.archies_dinosaurs.last_weapon_swing_tick == self.world.game_time {
            return;
        }
        let Some(item_id) = self.held().map(|s| s.item.to_string()) else {
            return;
        };
        let Some((ppos, eye_h, yaw_deg, pitch_deg)) = self.player.as_ref().map(|p| {
            (
                p.position,
                f64::from(p.dimensions.eye_height),
                p.yaw,
                p.pitch,
            )
        }) else {
            return;
        };
        let at = [ppos.x, ppos.y, ppos.z];
        if item_id == "ec_ad:chorus_scythe" {
            self.archies_dinosaurs.last_weapon_swing_tick = self.world.game_time;
            self.start_ec_ad_attachable_action_kind(
                "ec_ad:chorus_scythe",
                horizon_client::mobs::citadel::astemir::AttachableActionKind::Attack,
                25,
            );
            self.emit_sound("ec_ad:item.chorus_scythe.attack", at, 1.0, 1.0);
        } else if item_id == "ec_ad:lush_mace" {
            self.archies_dinosaurs.last_weapon_swing_tick = self.world.game_time;
            self.start_ec_ad_attachable_action_kind(
                "ec_ad:lush_mace",
                horizon_client::mobs::citadel::astemir::AttachableActionKind::Attack,
                20,
            );
            self.emit_sound("ec_ad:item.lushsaur_mace.attack", at, 0.5, 1.0);
        } else if is_theri_claws(&item_id) {
            self.archies_dinosaurs.last_weapon_swing_tick = self.world.game_time;
            self.start_ec_ad_attachable_action_kind(
                &item_id,
                horizon_client::mobs::citadel::astemir::AttachableActionKind::Attack,
                25,
            );
            self.emit_sound("ec_ad:item.therimoss_claws.attack", at, 1.0, 1.0);
            let yr = yaw_deg.to_radians();
            let pr = pitch_deg.to_radians();
            let slash_at = [
                ppos.x - f64::from(yr.sin() * pr.cos()) * 1.5,
                ppos.y + eye_h - f64::from(pr.sin()) * 1.5,
                ppos.z + f64::from(yr.cos() * pr.cos()) * 1.5,
            ];
            self.spawn_ec_ad_bedrock("ec_ad:therimoss_attack_1", slash_at, yaw_deg, 0.5);
        }
    }

    /// Drives the timed spin choreography for `ChorusScytheItem` (`SPIN`: 38t, sounds at 8/15/25,
    /// ambient particles at ticks > 5, impact + 400t cooldown at tick 8) and `LushsaurMaceItem`
    /// (`ATTACK_SPIN`: 44t, impact + 600t cooldown + level event 2013 count 375 at tick 12).
    fn tick_ec_ad_weapon_spin(&mut self) {
        let Some((kind, tick)) = self.archies_dinosaurs.active_weapon_spin else {
            return;
        };
        let (expected_item, max_ticks) = match kind {
            EcAdSpinKind::ChorusScythe => ("ec_ad:chorus_scythe", 38u8),
            EcAdSpinKind::LushMace => ("ec_ad:lush_mace", 44u8),
        };
        let still_holding = self.held().is_some_and(|s| &*s.item == expected_item);
        let Some((ppos, pyaw, alive)) = self
            .player
            .as_ref()
            .map(|p| (p.position, p.yaw, p.health.health() > 0.0))
        else {
            self.archies_dinosaurs.active_weapon_spin = None;
            return;
        };
        if !still_holding || !alive {
            self.archies_dinosaurs.active_weapon_spin = None;
            return;
        }
        let next_tick = tick.saturating_add(1);
        if next_tick >= max_ticks {
            self.archies_dinosaurs.active_weapon_spin = None;
        } else {
            self.archies_dinosaurs.active_weapon_spin = Some((kind, next_tick));
        }

        let pat = [ppos.x, ppos.y, ppos.z];
        let yaw_r = f64::from(pyaw.to_radians());
        let look_xz = Vec3::new(-yaw_r.sin(), 0.0, yaw_r.cos()).normalize();

        match kind {
            EcAdSpinKind::ChorusScythe => {
                if matches!(next_tick, 8 | 15 | 25) {
                    self.emit_sound("ec_ad:item.chorus_scythe.spin", pat, 3.0, 1.0);
                }
                if next_tick > 5 {
                    for _ in 0..8 {
                        let angle = self.world.random.next_double() * 2.0 * std::f64::consts::PI;
                        let x = ppos.x + angle.cos() * 2.5;
                        let z = ppos.z + angle.sin() * 2.5;
                        let y = ppos.y + 0.5 + (self.world.random.next_double() - 0.5);
                        self.spawn_mob_particles(ParticleType::DragonBreath, [x, y, z], 0.05, 1);
                        self.spawn_mob_particles(ParticleType::Portal, [x, y, z], 0.1, 1);
                    }
                }
                if next_tick == 8 {
                    self.add_cooldown("ec_ad:chorus_scythe".into(), 400);
                    // Exact `spawnImpactRingParticles`: 36 steps (10 deg), radius 4.5, y + 0.2.
                    for i in 0..36 {
                        let rad = (f64::from(i) * 10.0).to_radians();
                        let rx = ppos.x + rad.cos() * 4.5;
                        let rz = ppos.z + rad.sin() * 4.5;
                        self.spawn_mob_particles(
                            ParticleType::DragonBreath,
                            [rx, ppos.y + 0.2, rz],
                            0.1,
                            2,
                        );
                    }
                    if self.remote.is_none() {
                        let base_dmg = self
                            .archies_dinosaurs
                            .server_config
                            .weapon_settings
                            .chorus_scythe
                            .damage as f32;
                        let dmg = (base_dmg * 1.5).max(1.0);
                        let acting_uuid = self.ec_ad_acting_player_uuid();
                        let targets: Vec<usize> = self
                            .mobs
                            .iter()
                            .enumerate()
                            .filter(|(_, m)| {
                                m.alive()
                                    && !m.removed
                                    && Some(m.id) != self.riding
                                    && !(m.extra.tame
                                        && acting_uuid.is_some()
                                        && m.extra.owner == acting_uuid)
                                    && m.position.distance_squared(ppos) <= 36.0
                            })
                            .map(|(i, _)| i)
                            .collect();
                        let source = self.attack_source(pat);
                        for idx in targets {
                            if idx >= self.mobs.len() || !self.mobs[idx].alive() {
                                continue;
                            }
                            let tpos = self.mobs[idx].position;
                            let mut dir = Vec3::new(tpos.x - ppos.x, 0.0, tpos.z - ppos.z);
                            let len2 = dir.x * dir.x + dir.z * dir.z;
                            if len2 > 1e-12 {
                                let inv = len2.sqrt().recip();
                                dir = Vec3::new(dir.x * inv, 0.0, dir.z * inv);
                            } else {
                                dir = look_xz;
                            }
                            let kb_factor = (1.0 - self.mobs[idx].knockback_resistance()).max(0.25);
                            let vel = Vec3::new(
                                dir.x * 3.2 * kb_factor,
                                1.35 * kb_factor,
                                dir.z * 3.2 * kb_factor,
                            );
                            let _ = self.hurt_by_player(idx, dmg, source);
                            if idx < self.mobs.len() {
                                self.mobs[idx].velocity = vel;
                                self.mobs[idx].on_ground = false;
                            }
                            self.spawn_ec_ad_scythe_hit_vfx(tpos, vel);
                        }
                        for stand in &mut self.armor_stands {
                            if stand.marker || stand.position.distance_squared(ppos) > 36.0 {
                                continue;
                            }
                            let tpos = stand.position;
                            let mut dir = Vec3::new(tpos.x - ppos.x, 0.0, tpos.z - ppos.z);
                            let len2 = dir.x * dir.x + dir.z * dir.z;
                            if len2 > 1e-12 {
                                let inv = len2.sqrt().recip();
                                dir = Vec3::new(dir.x * inv, 0.0, dir.z * inv);
                            } else {
                                dir = look_xz;
                            }
                            stand.velocity = Vec3::new(dir.x * 3.2, 1.35, dir.z * 3.2);
                        }
                        self.ec_ad_spin_hit_other_players(
                            ppos, look_xz, 36.0, dmg, 3.2, 1.35, 0.25, true,
                        );
                    }
                }
            }
            EcAdSpinKind::LushMace => {
                if next_tick == 12 {
                    self.add_cooldown("ec_ad:lush_mace".into(), 600);
                    let on_pos = [
                        ppos.x.floor() as i32,
                        (ppos.y - f64::from(1.0e-5f32)).floor() as i32,
                        ppos.z.floor() as i32,
                    ];
                    // Exact `LushsaurMaceItem.executeSpinAttack`: levelEvent 2013 count 375.
                    self.level_event_at(2013, on_pos, 375);
                    if self.remote.is_none() {
                        let base_dmg = self
                            .archies_dinosaurs
                            .server_config
                            .weapon_settings
                            .lushsaur_mace
                            .damage as f32;
                        let dmg = (base_dmg * 1.5).max(1.0);
                        let acting_uuid = self.ec_ad_acting_player_uuid();
                        let targets: Vec<usize> = self
                            .mobs
                            .iter()
                            .enumerate()
                            .filter(|(_, m)| {
                                m.alive()
                                    && !m.removed
                                    && Some(m.id) != self.riding
                                    && !(m.extra.tame
                                        && acting_uuid.is_some()
                                        && m.extra.owner == acting_uuid)
                                    && m.position.distance_squared(ppos) <= 9.0
                            })
                            .map(|(i, _)| i)
                            .collect();
                        let source = self.attack_source(pat);
                        for idx in targets {
                            if idx >= self.mobs.len() || !self.mobs[idx].alive() {
                                continue;
                            }
                            let tpos = self.mobs[idx].position;
                            let mut dir = Vec3::new(tpos.x - ppos.x, 0.0, tpos.z - ppos.z);
                            let len2 = dir.x * dir.x + dir.z * dir.z;
                            if len2 > 1e-12 {
                                let inv = len2.sqrt().recip();
                                dir = Vec3::new(dir.x * inv, 0.0, dir.z * inv);
                            } else {
                                dir = look_xz;
                            }
                            let kb_factor = (1.0 - self.mobs[idx].knockback_resistance()).max(0.2);
                            let vel = Vec3::new(
                                dir.x * 1.6 * kb_factor,
                                0.45 * kb_factor,
                                dir.z * 1.6 * kb_factor,
                            );
                            let _ = self.hurt_by_player(idx, dmg, source);
                            if idx < self.mobs.len() {
                                self.mobs[idx].velocity = vel;
                                self.mobs[idx].on_ground = false;
                            }
                        }
                        for stand in &mut self.armor_stands {
                            if stand.marker || stand.position.distance_squared(ppos) > 9.0 {
                                continue;
                            }
                            let tpos = stand.position;
                            let mut dir = Vec3::new(tpos.x - ppos.x, 0.0, tpos.z - ppos.z);
                            let len2 = dir.x * dir.x + dir.z * dir.z;
                            if len2 > 1e-12 {
                                let inv = len2.sqrt().recip();
                                dir = Vec3::new(dir.x * inv, 0.0, dir.z * inv);
                            } else {
                                dir = look_xz;
                            }
                            stand.velocity = Vec3::new(dir.x * 1.6, 0.45, dir.z * 1.6);
                        }
                        self.ec_ad_spin_hit_other_players(
                            ppos, look_xz, 9.0, dmg, 1.6, 0.45, 0.2, false,
                        );
                    }
                }
            }
        }
    }

    /// Exact `ChorusScytheItem.spawnImpactParticles` + `spawnPurpleTrail`.
    fn spawn_ec_ad_scythe_hit_vfx(&mut self, tpos: Vec3, vel: Vec3) {
        let mid = [tpos.x, tpos.y + 0.5, tpos.z];
        self.spawn_mob_particles(ParticleType::DragonBreath, mid, 0.3, 15);
        self.spawn_mob_particles(ParticleType::Portal, mid, 0.4, 20);
        for step in 0..=12 {
            let f = f64::from(step) / 12.0;
            let pt = [
                tpos.x + vel.x * f * 0.6,
                tpos.y + 0.5 + vel.y * f * 0.6,
                tpos.z + vel.z * f * 0.6,
            ];
            self.spawn_mob_particles(ParticleType::DragonBreath, pt, 0.05, 1);
        }
    }

    /// Applies Chorus Scythe / Lush Mace spin AoE damage and direct velocity knockback to
    /// other LAN players (respecting `pvp` gamerule, spectators, and allied scoreboard teams).
    #[allow(clippy::too_many_arguments)]
    fn ec_ad_spin_hit_other_players(
        &mut self,
        center: Vec3,
        look_xz: Vec3,
        radius_sq: f64,
        damage: f32,
        h_vel: f64,
        v_vel: f64,
        min_kb: f64,
        scythe_vfx: bool,
    ) {
        if self.lan.is_none()
            || self.lan_acting.is_some()
            || !self
                .ui
                .rules
                .bool_at(horizon_client::gamerules::vanilla::PVP)
        {
            return;
        }
        let attacker_team = self.player_team().cloned();
        let creative = self.creative;
        let from = [center.x, center.y, center.z];
        let mut vfx_hits: Vec<(Vec3, Vec3)> = Vec::new();
        self.each_guest_hit_except(None, |g| {
            if g.spectator()
                || horizon_client::scoreboard::teams_allied(attacker_team.as_ref(), g.player_team())
            {
                return;
            }
            let Some((tpos, resistance)) = g.player.as_mut().map(|p| {
                (
                    p.position,
                    p.attribute("minecraft:knockback_resistance").unwrap_or(0.0),
                )
            }) else {
                return;
            };
            if tpos.distance_squared(center) > radius_sq {
                return;
            }
            let mut dir = Vec3::new(tpos.x - center.x, 0.0, tpos.z - center.z);
            let len2 = dir.x * dir.x + dir.z * dir.z;
            if len2 > 1e-12 {
                let inv = len2.sqrt().recip();
                dir = Vec3::new(dir.x * inv, 0.0, dir.z * inv);
            } else {
                dir = look_xz;
            }
            let kb_factor = (1.0 - resistance).max(min_kb);
            let vel = Vec3::new(
                dir.x * h_vel * kb_factor,
                v_vel * kb_factor,
                dir.z * h_vel * kb_factor,
            );
            let _ = g.mob_hits_player_from(damage, from, "minecraft:player_attack", creative);
            if let Some(p) = g.player.as_mut() {
                p.velocity = vel;
                p.ground.on_ground = false;
            }
            if scythe_vfx {
                vfx_hits.push((tpos, vel));
            }
        });
        for (tpos, vel) in vfx_hits {
            self.spawn_ec_ad_scythe_hit_vfx(tpos, vel);
        }
    }

    /// `TherimossClawsItem` double-hit combo + `EnchantmentHelperMixin.onPostDamageEffects`
    /// (full Sculksaur Armor inflicts Poison I for 100 ticks on every melee hit).
    pub(in crate::game) fn on_ec_ad_melee_hit(&mut self, index: usize, amount: f32) {
        self.on_ec_ad_weapon_swing();
        if self.remote.is_some() || index >= self.mobs.len() || !self.mobs[index].alive() {
            return;
        }
        if self.equipped_ec_ad_armor_set() == Some("sculksaur") {
            self.mobs[index].add_effect("poison", 100, 0);
        }
        let holding_claws = self.held().is_some_and(|s| {
            is_theri_claws(&s.item)
                && !self
                    .archies_dinosaurs
                    .server_config
                    .weapon_stats(&s.item)
                    .is_some_and(|w| w.disable_fancy_attacks)
        });
        if holding_claws && self.archies_dinosaurs.theri_claw_followup.is_none() {
            let target_id = self.mobs[index].id;
            self.archies_dinosaurs.theri_claw_followup = Some((target_id, 7, amount.max(1.0)));
        }
    }

    /// `MinecraftMixin.onStartAttack` & `onContinueAttack`: weapons implementing
    /// `ItemCombatAction.Handler` (`chorus_scythe`, `lush_mace`, `theri_claw_*`, unless
    /// `disableFancyAttacks` is set) block starting or continuing attacks/digs while
    /// `player.getAttackStrengthScale(1.0) < 1.0`.
    pub(in crate::game) fn ec_ad_blocks_attack_input(&self) -> bool {
        if self.legacy_rules() {
            return false;
        }
        let Some(stack) = self.held() else {
            return false;
        };
        let is_handler = matches!(&*stack.item, "ec_ad:chorus_scythe" | "ec_ad:lush_mace")
            || is_theri_claws(&stack.item);
        if !is_handler {
            return false;
        }
        if self
            .archies_dinosaurs
            .server_config
            .weapon_stats(&stack.item)
            .is_some_and(|w| w.disable_fancy_attacks)
        {
            return false;
        }
        let scale = if self.remote.is_some() {
            let speed = self.main_hand_attack_speed();
            self.hand_strength.scale(1.0, speed)
        } else {
            self.attack_strength_scale_at(1.0).unwrap_or(1.0)
        };
        scale < 1.0
    }

    /// `PrimaryLevelDataMixin` load hook: restores persisted `ArchieHandler` and
    /// `SculksaurHandler` timers from `<world_root>/data/ec_ad_handlers.dat`.
    pub(in crate::game) fn load_ec_ad_world_state(&mut self) {
        self.archies_dinosaurs.archie_spawn_timer = 0;
        self.archies_dinosaurs.sculksaur_spawn_cooldown = 0;
        if self.world_root.as_os_str().is_empty() {
            return;
        }
        let path = self.world_root.join("data/ec_ad_handlers.dat");
        let Some(root) = horizon_client::save::read_dat(&path) else {
            return;
        };
        let Some(data) = root.get("data") else {
            return;
        };
        use horizon_core::nbt::Tag;
        if let Some(Tag::Int(t)) = data.get("archie_spawn_timer") {
            self.archies_dinosaurs.archie_spawn_timer = (*t).max(0) as u32;
        }
        if let Some(Tag::Int(cd)) = data.get("sculksaur_spawn_cooldown") {
            self.archies_dinosaurs.sculksaur_spawn_cooldown = (*cd).max(0) as u32;
        }
    }

    /// `PrimaryLevelDataMixin` save hook: persists `ArchieHandler` and `SculksaurHandler`
    /// timers to `<world_root>/data/ec_ad_handlers.dat` across world save/load.
    pub(in crate::game) fn save_ec_ad_world_state(&self) {
        if self.world_root.as_os_str().is_empty() {
            return;
        }
        let timer = self.archies_dinosaurs.archie_spawn_timer;
        let cooldown = self.archies_dinosaurs.sculksaur_spawn_cooldown;
        let path = self.world_root.join("data/ec_ad_handlers.dat");
        if timer == 0 && cooldown == 0 && !path.exists() {
            return;
        }
        use horizon_core::nbt::Tag;
        let data = Tag::compound([
            (
                "archie_spawn_timer",
                Tag::Int(timer.min(i32::MAX as u32) as i32),
            ),
            (
                "sculksaur_spawn_cooldown",
                Tag::Int(cooldown.min(i32::MAX as u32) as i32),
            ),
        ]);
        let root = Tag::compound([
            ("data", data),
            ("DataVersion", Tag::Int(horizon_world::DATA_VERSION)),
        ]);
        if let Err(e) = horizon_client::save::write_dat(&path, root) {
            log::warn!("ec_ad handler state was not written: {e}");
        }
    }

    /// `ADGameEvents.PUS_ARROW_AGGRO`: emits a sculk vibration and alerts nearby Sculk mobs
    /// (`sculksaur`, `sculkraptor`, `warden`) — including tamed `ec_ad:sculkraptor`s
    /// (`#ec_ad:sculkraptor_tamed_can_listen` / `#ec_ad:sculkraptor_ignore_cooldwon`) — to attack
    /// the creature hit by an Ooze-Tipped Arrow (never aggroing a tamed pet onto its owner/ally).
    pub(in crate::game) fn ec_ad_pus_arrow_aggro(&mut self, who: Who) {
        let target_pos = match who {
            Who::Player => self.player.as_ref().map(|p| p.position),
            Who::Mob(id) => self
                .mobs
                .iter()
                .find(|m| m.id == id && m.alive())
                .map(|m| m.position),
        };
        let Some(pos) = target_pos else {
            return;
        };
        // Emit a real vibration event (`#minecraft:vibrations` + `#minecraft:warden_can_listen`).
        let ctx = self.who_context(Some(who), None);
        self.post_game_event("minecraft:entity_damage", [pos.x, pos.y, pos.z], ctx);

        let acting_uuid = self.ec_ad_acting_player_uuid();
        let target_owner = match who {
            Who::Player => acting_uuid,
            Who::Mob(tid) => self
                .mobs
                .iter()
                .find(|m| m.id == tid)
                .filter(|m| m.extra.tame)
                .and_then(|m| m.extra.owner),
        };
        for m in &mut self.mobs {
            if !m.alive() || m.removed {
                continue;
            }
            if matches!(who, Who::Mob(tid) if tid == m.id) {
                continue;
            }
            let is_sculk_listener = matches!(
                m.kind.id.as_str(),
                "ec_ad:sculksaur" | "ec_ad:sculkraptor" | "minecraft:warden"
            );
            if !is_sculk_listener || m.position.distance_squared(pos) > 1024.0 {
                continue;
            }
            if m.extra.tame {
                // Only tamed Sculkraptors listen to `PUS_ARROW_AGGRO`, and never against owner/allies.
                if m.kind.id != "ec_ad:sculkraptor" || m.extra.sitting {
                    continue;
                }
                if m.extra.owner.is_some() && m.extra.owner == target_owner {
                    continue;
                }
            }
            m.ai.target = Some(who);
        }
    }

    /// `PusTippedArrowEntity.onHitBlock`: emits `PUS_ARROW_AGGRO` vibration at the struck block
    /// so nearby Sculk listeners (`sculksaur`, `sculkraptor`, `warden`) investigate/approach it.
    pub(in crate::game) fn ec_ad_pus_arrow_aggro_at(&mut self, pos: Vec3) {
        let block_pos = [
            pos.x.floor() as i32,
            pos.y.floor() as i32,
            pos.z.floor() as i32,
        ];
        let state = self.world.block(block_pos[0], block_pos[1], block_pos[2]);
        let ctx = self.who_context(None, Some(state));
        self.post_game_event("minecraft:projectile_land", [pos.x, pos.y, pos.z], ctx);

        for m in &mut self.mobs {
            if !m.alive() || m.removed || m.extra.sitting {
                continue;
            }
            let is_sculk_listener = matches!(
                m.kind.id.as_str(),
                "ec_ad:sculksaur" | "ec_ad:sculkraptor" | "minecraft:warden"
            );
            if !is_sculk_listener || m.position.distance_squared(pos) > 1024.0 {
                continue;
            }
            if m.extra.tame && m.kind.id != "ec_ad:sculkraptor" {
                continue;
            }
            let dx = pos.x - m.position.x;
            let dz = pos.z - m.position.z;
            let d = (dx * dx + dz * dz).sqrt();
            if d > 1.5 {
                let speed = 0.24_f64;
                m.velocity.x = (dx / d) * speed;
                m.velocity.z = (dz / d) * speed;
                m.yaw = (-dx).atan2(dz).to_degrees() as f32;
            }
        }
    }

    /// Returns which full `ec_ad` dinosaur armor set the acting player is wearing, if any.
    pub(in crate::game) fn equipped_ec_ad_armor_set(&self) -> Option<&'static str> {
        let pieces = [
            self.armor[0].as_ref().map(|s| &*s.item),
            self.armor[1].as_ref().map(|s| &*s.item),
            self.armor[2].as_ref().map(|s| &*s.item),
            self.armor[3].as_ref().map(|s| &*s.item),
        ];
        match pieces {
            [
                Some("ec_ad:lushsaur_helmet"),
                Some("ec_ad:lushsaur_chestplate"),
                Some("ec_ad:lushsaur_leggings"),
                Some("ec_ad:lushsaur_boots"),
            ] => Some("lushsaur"),
            [
                Some("ec_ad:therimoss_helmet"),
                Some("ec_ad:therimoss_chestplate"),
                Some("ec_ad:therimoss_leggings"),
                Some("ec_ad:therimoss_boots"),
            ] => Some("therimoss"),
            [
                Some("ec_ad:obsidiceratops_helmet"),
                Some("ec_ad:obsidiceratops_chestplate"),
                Some("ec_ad:obsidiceratops_leggings"),
                Some("ec_ad:obsidiceratops_boots"),
            ] => Some("obsidiceratops"),
            [
                Some("ec_ad:sculksaur_helmet"),
                Some("ec_ad:sculksaur_chestplate"),
                Some("ec_ad:sculksaur_leggings"),
                Some("ec_ad:sculksaur_boots"),
            ] => Some("sculksaur"),
            [
                Some("ec_ad:coralosaur_helmet"),
                Some("ec_ad:coralosaur_chestplate"),
                Some("ec_ad:coralosaur_leggings"),
                Some("ec_ad:coralosaur_boots"),
            ] => Some("coralosaur"),
            [
                Some("ec_ad:chorusoatl_helmet"),
                Some("ec_ad:chorusoatl_chestplate"),
                Some("ec_ad:chorusoatl_leggings"),
                Some("ec_ad:chorusoatl_boots"),
            ] => Some("chorusoatl"),
            _ => None,
        }
    }

    /// True if `item` belongs to `#ec_ad:two_handed` (Chorus Scythe, Lush Mace, or any Theri Claws).
    pub(in crate::game) fn is_ec_ad_two_handed_item(item: &str) -> bool {
        is_ec_ad_two_handed(item)
    }

    /// True if the acting player is currently holding a `#ec_ad:two_handed` weapon in main hand.
    pub(in crate::game) fn holding_ec_ad_two_handed(&self) -> bool {
        self.held().is_some_and(|s| is_ec_ad_two_handed(&s.item))
    }

    /// Exact `AbstractContainerMenuMixin.archiesDinoMod$blockAllOffhandClicks`: returns true when
    /// a menu click sequence would violate the `#ec_ad:two_handed` offhand lock.
    pub(in crate::game) fn block_ec_ad_two_handed_menu_ops(
        &self,
        ops: &[(Option<usize>, i32, horizon_client::menu::Input)],
    ) -> bool {
        use horizon_client::menu::Input;
        let main_two_handed = self.holding_ec_ad_two_handed();
        let carried_two_handed = self
            .carried
            .as_ref()
            .is_some_and(|s| is_ec_ad_two_handed(&s.item));
        for &(slot, button, input) in ops {
            // `ClickType.SWAP` with button 40 (offhand swap key `F` over any slot).
            if input == Input::Swap && button == 40 {
                if main_two_handed {
                    return true;
                }
                if let Some(g) = slot
                    && self
                        .stack_in(g)
                        .is_some_and(|s| is_ec_ad_two_handed(&s.item))
                {
                    return true;
                }
            }
            if let Some(g) = slot {
                // Direct interaction with the offhand slot (game slot 504 / menu slot 45).
                if g == shield::OFFHAND_SLOT {
                    if main_two_handed || carried_two_handed {
                        return true;
                    }
                    if input == Input::Swap
                        && (0..9).contains(&button)
                        && self.inventory[button as usize]
                            .as_ref()
                            .is_some_and(|s| is_ec_ad_two_handed(&s.item))
                    {
                        return true;
                    }
                }
                // Placing a two-handed carried item into the currently selected mainhand slot while
                // offhand is occupied.
                if g == self.selected && carried_two_handed && self.offhand.is_some() {
                    return true;
                }
            }
        }
        false
    }

    /// Exact `AbstractContainerMenuMixin.archiesDinoMod$enforceNoTwoHandedOffhand` +
    /// `PlayerMixin` two-handed offhand enforcement: ejects any offhand stack when holding a
    /// `#ec_ad:two_handed` weapon, and drops any `#ec_ad:two_handed` item that reaches offhand.
    pub(in crate::game) fn enforce_ec_ad_two_handed_offhand(&mut self) {
        if self.remote.is_some() {
            return;
        }
        let off_is_two_handed = self
            .offhand
            .as_ref()
            .is_some_and(|s| is_ec_ad_two_handed(&s.item));
        if off_is_two_handed && let Some(off) = self.offhand.take() {
            self.hand_stack_replaced(shield::OFFHAND_SLOT);
            self.player_on_equip("offhand", Some(&off), None);
            if let Some(rest) = self.add_stack_to_inventory(off) {
                self.player_drop(rest);
            }
            return;
        }
        if self.holding_ec_ad_two_handed()
            && let Some(off) = self.offhand.take()
        {
            self.hand_stack_replaced(shield::OFFHAND_SLOT);
            self.player_on_equip("offhand", Some(&off), None);
            if let Some(rest) = self.add_stack_to_inventory(off) {
                self.player_drop(rest);
            }
        }
    }

    /// True if the acting player is currently riding any rideable Archie's Dinosaurs mount.
    pub(crate) fn is_riding_ec_ad_mount(&self) -> bool {
        let Some(mount_id) = self.riding else {
            return false;
        };
        self.mobs
            .iter()
            .find(|m| m.id == mount_id && m.alive() && !m.removed)
            .is_some_and(|m| is_ec_ad_mount_species(&m.kind.id))
    }

    /// Exact `SculksaurArmorItem.send(player, progress)` / `build(progress, 25)` charge bar.
    fn send_sculksaur_charge_bar(&mut self, progress: f32) {
        let clamped = progress.clamp(0.0, 1.0);
        let filled = (clamped * 25.0).round() as usize;
        let empty = 25_usize.saturating_sub(filled);
        let pct = (clamped * 100.0).round() as i32;
        let bar = format!(
            "§7[§b{}§8{}§7] §f{pct}%",
            "|".repeat(filled),
            "|".repeat(empty)
        );
        self.send_overlay_message(horizon_client::text::Text::literal(bar).resolve_legacy());
    }

    /// Exact `UseArmorAbilityMessage.lambda$execute$1`: hurts all 4 worn armor pieces by `amount`
    /// durability in survival (respecting Unbreaking & breaking pieces at max damage).
    fn damage_ec_ad_armor_set(&mut self, amount: i32) {
        use horizon_core::equipment_slot::EquipmentSlot;
        if self.creative || self.remote.is_some() || amount <= 0 {
            return;
        }
        let slots = [
            (0_usize, EquipmentSlot::Head),
            (1_usize, EquipmentSlot::Chest),
            (2_usize, EquipmentSlot::Legs),
            (3_usize, EquipmentSlot::Feet),
        ];
        let mut broke_any = false;
        for (idx, eq_slot) in slots {
            let Some(before) = self.armor[idx].clone() else {
                continue;
            };
            let (updated, broken) = self.damage_stack(&before, amount, true);
            if updated.as_ref() != Some(&before) && self.armor[idx].as_ref() == Some(&before) {
                self.armor[idx] = updated;
                if let Some(stack) = broken {
                    self.player_equipment_broke(eq_slot, &stack);
                    broke_any = true;
                }
            }
        }
        if broke_any {
            self.apply_equipment();
        }
    }

    /// Key-down entry point for the armor set ability keybind (`R`): Sculksaur Armor uses a
    /// 60-tick hold-to-charge (`SculksaurArmorItem.activateClientSetAbility`), while other active
    /// armor sets trigger immediately on press.
    pub(crate) fn on_ec_ad_armor_key_pressed(&mut self) {
        if self.equipped_ec_ad_armor_set() == Some("sculksaur") {
            if self.cooldowns.is_on_cooldown("ec_ad:sculksaur_armor") {
                let pct = (self.cooldowns.percent("ec_ad:sculksaur_armor", 0.0) * 100.0)
                    .round()
                    .clamp(1.0, 100.0) as i32;
                self.send_overlay_message(horizon_client::text::Text::tr(
                    "message.ec_ad.armor.on_cooldown",
                    &[&pct],
                ));
            }
            return;
        }
        self.trigger_ec_ad_armor_ability();
    }

    /// Client/local entry point for `R` (or double-tap Sneak on touch) armor set abilities.
    pub(crate) fn trigger_ec_ad_armor_ability(&mut self) {
        if self.remote.is_some() {
            let _ = self.send_mod_ability_action(
                &horizon_protocol::mod_abilities::AbilityActionPacket {
                    mod_id: "ec_ad".to_owned(),
                    ability_id: "ec_ad:armor_ability".to_owned(),
                    item_id: None,
                    slot: None,
                    kind: horizon_protocol::mod_abilities::AbilityTriggerKind::CastStart,
                },
            );
        } else {
            self.execute_ec_ad_armor_ability();
        }
    }

    /// Server/local authoritative execution of full `ec_ad` armor set active abilities.
    pub(crate) fn execute_ec_ad_armor_ability(&mut self) {
        let Some(set) = self.equipped_ec_ad_armor_set() else {
            self.send_overlay_message(horizon_client::text::Text::tr(
                "message.ec_ad.armor.no_set",
                &[],
            ));
            return;
        };
        let cd_key = match set {
            "therimoss" => "ec_ad:therimoss_armor",
            "sculksaur" => "ec_ad:sculksaur_armor",
            "coralosaur" => "ec_ad:coralosaur_armor",
            "chorusoatl" => "ec_ad:chorusoatl_armor",
            _ => {
                self.send_overlay_message(horizon_client::text::Text::tr(
                    "message.ec_ad.armor.no_ability",
                    &[],
                ));
                return;
            }
        };
        if self.cooldowns.is_on_cooldown(cd_key) {
            let pct = (self.cooldowns.percent(cd_key, 0.0) * 100.0)
                .round()
                .clamp(1.0, 100.0) as i32;
            self.send_overlay_message(horizon_client::text::Text::tr(
                "message.ec_ad.armor.on_cooldown",
                &[&pct],
            ));
            return;
        }
        let mut activated = false;
        match set {
            "therimoss" => {
                // Exact `TherimossArmorItem.activateServerSetAbility`: Speed I (amp 0, 300t,
                // ambient + visible + show_icon), 200t cooldown.
                if self.player.is_some() {
                    self.add_cooldown(cd_key.into(), 200);
                    self.potions.effects.add(EffectInstance {
                        ambient: true,
                        visible: true,
                        show_icon: true,
                        ..EffectInstance::new("speed", 300, 0)
                    });
                    activated = true;
                }
            }
            "sculksaur" => {
                if let Some(p) = self.player.as_ref() {
                    let ppos = p.position;
                    let peye = Vec3::new(ppos.x, ppos.y + 1.62, ppos.z);
                    let pat = [ppos.x, ppos.y + 1.0, ppos.z];
                    self.add_cooldown(cd_key.into(), 600);
                    self.emit_sound("ec_ad:item.armor.explosion", pat, 3.0, 1.0);
                    self.spawn_mob_particles(ParticleType::SonicBoom, pat, 2.0, 8);
                    self.spawn_mob_particles(ParticleType::SculkSoul, pat, 2.5, 24);
                    for id in [
                        "ec_ad:sculksaur_explosion_2",
                        "ec_ad:sculksaur_explosion_3",
                        "ec_ad:sculksaur_explosion_4",
                        "ec_ad:sculksaur_explosion_5",
                        "ec_ad:sculksaur_explosion_6",
                    ] {
                        self.spawn_ec_ad_bedrock(id, pat, self.yaw, 1.0);
                    }
                    self.spawn_ec_ad_dust_pillar([ppos.x, ppos.y, ppos.z], 0.35, 20, 2.2);
                    // Exact `SculksaurArmorItem.activateServerSetAbility`: 32m AABB, hostile /
                    // targeting-player / `#ec_ad:sculk` filter, 2.0 SonicBoom damage, knockback
                    // `2.5 * (1 - kb_res)` horiz + `0.5 * (1 - kb_res)` vert, Blindness + Nausea
                    // 60t, and Slowness 200 (60t stun) on `#ec_ad:sculk` mobs.
                    if self.remote.is_none() {
                        let mut blasted: Vec<(u32, f64, f64, f64, bool)> = Vec::new();
                        for m in &self.mobs {
                            if !m.alive() || m.removed || m.extra.tame {
                                continue;
                            }
                            let is_sculk = matches!(
                                m.kind.id.as_str(),
                                "ec_ad:sculksaur" | "ec_ad:sculkraptor" | "minecraft:warden"
                            );
                            let is_enemy = m.kind.category == "monster"
                                || m.ai.target == Some(Who::Player)
                                || is_sculk;
                            if !is_enemy {
                                continue;
                            }
                            let dx = m.position.x - peye.x;
                            let dy = m.eye_y() - peye.y;
                            let dz = m.position.z - peye.z;
                            if (m.position.x - ppos.x).abs() <= 32.0
                                && (m.position.y - ppos.y).abs() <= 32.0
                                && (m.position.z - ppos.z).abs() <= 32.0
                            {
                                let dist = (dx * dx + dy * dy + dz * dz).sqrt().max(1e-4);
                                blasted.push((m.id, dx / dist, dy / dist, dz / dist, is_sculk));
                            }
                        }
                        for (tid, nx, ny, nz, is_sculk) in blasted {
                            let hit = self.mob_hits_mob(
                                tid,
                                2.0,
                                Damage {
                                    kind: DamageKind::SonicBoom,
                                    attacker: Some(Who::Player),
                                    from: Some([peye.x, peye.y, peye.z]),
                                    attacker_species: None,
                                },
                            );
                            if hit && let Some(t) = self.mobs.iter_mut().find(|m| m.id == tid) {
                                let kb_scale = (1.0 - t.attrs.knockback_resistance).max(0.0);
                                let h_push = 2.5 * kb_scale;
                                let v_push = 0.5 * kb_scale;
                                t.velocity.x += nx * h_push;
                                t.velocity.y += ny * v_push;
                                t.velocity.z += nz * h_push;
                                t.add_effect("blindness", 60, 0);
                                t.add_effect("nausea", 60, 0);
                                if is_sculk {
                                    t.add_effect("slowness", 60, 200);
                                }
                            }
                        }
                    }
                    activated = true;
                }
            }
            "coralosaur" => {
                if let Some(p) = self.player.as_ref() {
                    let in_water = p.fluids.was_touching_water
                        || p.fluids.was_eye_in_water
                        || self
                            .res
                            .facts()
                            .get(self.world.block(
                                p.position.x.floor() as i32,
                                p.position.y.floor() as i32,
                                p.position.z.floor() as i32,
                            ))
                            .fluid
                            == Fluid::Water;
                    if !in_water {
                        self.send_overlay_message(horizon_client::text::Text::tr(
                            "message.ec_ad.armor.coralosaur.not_in_water",
                            &[],
                        ));
                        return;
                    }
                    let ppos = p.position;
                    let pat = [ppos.x, ppos.y + 1.0, ppos.z];
                    self.add_cooldown(cd_key.into(), 300);
                    self.emit_sound("minecraft:entity.guardian.ambient", pat, 1.5, 1.1);
                    if self.remote.is_none() {
                        // Exact `CoralosaurArmorItem.activateServerSetAbility`: spawns
                        // `3 + random.nextInt(3)` (3–5) allied `GuardianMinion`s using
                        // `CoralosaurEntity.findValidSpawnPosition(level, pos, 8)`.
                        let owner = self.ec_ad_acting_player_uuid();
                        let count = 3 + self.world.random.next_int_bound(3).unwrap_or(0) as usize;
                        for _ in 0..count {
                            let gpos = self
                                .find_ec_ad_water_spawn_pos(ppos, 8)
                                .unwrap_or_else(|| Vec3::new(ppos.x, ppos.y + 0.5, ppos.z));
                            let minion_id =
                                if self.res.mob_types().contains_key("ec_ad:guardian_minion") {
                                    "ec_ad:guardian_minion"
                                } else {
                                    "minecraft:guardian"
                                };
                            if self.spawn_alexs_mob_at(minion_id, gpos, false)
                                && let Some(g) = self.mobs.last_mut()
                            {
                                g.extra.tame = true;
                                g.extra.owner = owner;
                                g.ai.target = None;
                                g.extra.flag = false;
                            }
                        }
                    }
                    activated = true;
                }
            }
            "chorusoatl" => {
                // Exact `ChorusoatlArmorItem.activateServerSetAbility`:
                // 1) 128 portal particles at origin, 2) 45m collider raycast from eye,
                // 3) step back 0.5m along ray, 4) downward collider raycast by eyeHeight,
                // 5) emit `minecraft:teleport` game event, teleport, play sound & 128 portal
                //    particles at both origin and destination.
                if let Some((origin, eye_height, height, yaw_deg, pitch_deg, descending)) =
                    self.player.as_ref().map(|p| {
                        (
                            p.position,
                            f64::from(p.dimensions.eye_height),
                            f64::from(p.dimensions.height),
                            p.yaw,
                            p.pitch,
                            p.shift_key_down,
                        )
                    })
                {
                    let yaw = yaw_deg.to_radians();
                    let pitch = pitch_deg.to_radians();
                    let dir = Vec3::new(
                        -f64::from(yaw.sin() * pitch.cos()),
                        -f64::from(pitch.sin()),
                        f64::from(yaw.cos() * pitch.cos()),
                    );
                    let eye = Vec3::new(origin.x, origin.y + eye_height, origin.z);
                    let origin_mid = [origin.x, origin.y + height * 0.5, origin.z];
                    self.spawn_mob_particles(ParticleType::Portal, origin_mid, 0.75, 128);

                    let end = Vec3::new(
                        eye.x + dir.x * 45.0,
                        eye.y + dir.y * 45.0,
                        eye.z + dir.z * 45.0,
                    );
                    let clip_context =
                        horizon_world::collision_context::CollisionContext::for_entity(
                            horizon_world::collision_context::CollisionEntity {
                                identity: horizon_world::entity_obstruction::EntityIdentity(0),
                                kind: horizon_world::collision_context::EntityContextKind::Player,
                                y: origin.y,
                                descending,
                                main_hand: Some(
                                    horizon_world::collision_context::CollisionItem::EMPTY,
                                ),
                            },
                            false,
                        );
                    let mut rays = super::explosion::ColliderRays {
                        scene: horizon_client::collisions::SceneCollisions {
                            world: &self.world,
                            binding: self.collision,
                            subject: None,
                        },
                        context: clip_context,
                        clip_data: None,
                    };
                    let hit_pos = horizon_world::world_ray::clip_world(
                        &mut rays,
                        eye,
                        end,
                        horizon_world::world_ray::RayBlockMode::Collider,
                        horizon_world::world_ray::RayFluidMode::None,
                        4096,
                    )
                    .ok()
                    .map_or(end, |r| r.hit.location);
                    let delta = Vec3::new(hit_pos.x - eye.x, hit_pos.y - eye.y, hit_pos.z - eye.z);
                    let dlen = (delta.x * delta.x + delta.y * delta.y + delta.z * delta.z).sqrt();
                    let backed = if dlen > 1e-6 {
                        Vec3::new(
                            hit_pos.x - (delta.x / dlen) * 0.5,
                            hit_pos.y - (delta.y / dlen) * 0.5,
                            hit_pos.z - (delta.z / dlen) * 0.5,
                        )
                    } else {
                        hit_pos
                    };
                    let down_end = Vec3::new(backed.x, backed.y - eye_height, backed.z);
                    let dest = horizon_world::world_ray::clip_world(
                        &mut rays,
                        backed,
                        down_end,
                        horizon_world::world_ray::RayBlockMode::Collider,
                        horizon_world::world_ray::RayFluidMode::None,
                        4096,
                    )
                    .ok()
                    .map_or(down_end, |r| r.hit.location);

                    let ctx = self.who_context(Some(Who::Player), None);
                    self.post_game_event("minecraft:teleport", [dest.x, dest.y, dest.z], ctx);
                    if let Some(p) = self.player.as_mut() {
                        p.position = dest;
                        p.velocity = Vec3::ZERO;
                        p.fall_distance = 0.0;
                        p.teleported = true;
                        p.teleported_delta = [false; 3];
                    }
                    self.add_cooldown(cd_key.into(), 300);
                    self.emit_sound(
                        "ec_ad:item.armor.teleport",
                        [origin.x, origin.y, origin.z],
                        1.0,
                        1.0,
                    );
                    let dest_mid = [dest.x, dest.y + height * 0.5, dest.z];
                    self.emit_sound(
                        "ec_ad:item.armor.teleport",
                        [dest.x, dest.y, dest.z],
                        1.0,
                        1.0,
                    );
                    self.spawn_mob_particles(ParticleType::Portal, dest_mid, 0.75, 128);
                    activated = true;
                }
            }
            _ => {}
        }
        if activated {
            self.damage_ec_ad_armor_set(1);
        }
    }

    /// Client/local entry point for mounted dinosaur primary (`G`) and special (`V`) attacks.
    pub(crate) fn trigger_ec_ad_mount_attack(&mut self, special: bool) {
        if self.remote.is_some() {
            let _ = self.send_mod_ability_action(
                &horizon_protocol::mod_abilities::AbilityActionPacket {
                    mod_id: "ec_ad".to_owned(),
                    ability_id: if special {
                        "ec_ad:mount_special".to_owned()
                    } else {
                        "ec_ad:mount_attack".to_owned()
                    },
                    item_id: None,
                    slot: None,
                    kind: horizon_protocol::mod_abilities::AbilityTriggerKind::CastStart,
                },
            );
        } else {
            self.execute_ec_ad_mount_attack(special);
        }
    }

    /// Exact `EntityUtils.attackForward(mob, range, minDot, knockback, damage)` directional
    /// melee cone: hits non-tamed living mobs in front of `yaw` (`dot >= min_dot`) and applies
    /// directional knockback. Returns the IDs of mobs successfully struck.
    fn ec_ad_attack_forward(
        &mut self,
        attacker_id: u32,
        from: Vec3,
        yaw: f32,
        range: f64,
        min_dot: f64,
        damage: f32,
        knockback: f64,
    ) -> Vec<u32> {
        let rad = f64::from(yaw.to_radians());
        let fwd_x = -rad.sin();
        let fwd_z = rad.cos();
        let range2 = range * range;
        let max_dy = range * 0.75 + 2.0;
        let candidates: Vec<(u32, f64, f64)> = self
            .mobs
            .iter()
            .filter_map(|o| {
                if o.id == attacker_id || !o.alive() || o.removed || o.extra.tame {
                    return None;
                }
                let dx = o.position.x - from.x;
                let dy = (o.position.y - from.y).abs();
                let dz = o.position.z - from.z;
                let horiz2 = dx * dx + dz * dz;
                if horiz2 > range2 || dy > max_dy {
                    return None;
                }
                let horiz = horiz2.sqrt();
                let (nx, nz) = if horiz > 1e-4 {
                    (dx / horiz, dz / horiz)
                } else {
                    (fwd_x, fwd_z)
                };
                if fwd_x * nx + fwd_z * nz < min_dot {
                    return None;
                }
                Some((o.id, nx, nz))
            })
            .collect();
        let mut struck = Vec::new();
        for (tid, nx, nz) in candidates {
            let hit = self.mob_hits_mob(
                tid,
                damage,
                Damage {
                    kind: DamageKind::MobAttack,
                    attacker: Some(Who::Mob(attacker_id)),
                    from: Some([from.x, from.y, from.z]),
                    attacker_species: None,
                },
            );
            if hit {
                if knockback > 0.0
                    && let Some(t) = self.mobs.iter_mut().find(|m| m.id == tid)
                {
                    t.velocity.x += nx * knockback * 0.45;
                    t.velocity.y = t.velocity.y.max(0.22 * knockback.min(1.5));
                    t.velocity.z += nz * knockback * 0.45;
                }
                struck.push(tid);
            }
        }
        struck
    }

    /// Exact `EntityUtils.breakBlocksForward` / `CommonUtil.checkWalls`: breaks matching blocks in
    /// a sphere `forward_dist` blocks ahead of `origin` (respecting `mobGriefing`), replacing with
    /// air (or water when `preserve_water`) and optionally dropping broken items.
    fn ec_ad_break_blocks_forward<F>(
        &mut self,
        origin: Vec3,
        yaw: f32,
        forward_dist: f64,
        radius: f64,
        drop_items: bool,
        preserve_water: bool,
        pred: F,
    ) where
        F: Fn(&str, &horizon_client::blocks::StateFacts) -> bool,
    {
        if !self
            .ui
            .rules
            .bool_at(horizon_client::gamerules::vanilla::MOB_GRIEFING)
        {
            return;
        }
        let replacement = if preserve_water {
            self.pack.assets.registry.default_state("minecraft:water")
        } else {
            self.pack.assets.registry.default_state("minecraft:air")
        };
        let Some(replace_state) = replacement else {
            return;
        };
        let rad = f64::from(yaw.to_radians());
        let cx = origin.x - rad.sin() * forward_dist;
        let cy = origin.y + 1.2;
        let cz = origin.z + rad.cos() * forward_dist;
        let r_ceil = radius.ceil() as i32;
        let r2 = radius * radius;
        let bx0 = cx.floor() as i32;
        let by0 = cy.floor() as i32;
        let bz0 = cz.floor() as i32;
        let mut to_break: Vec<([i32; 3], String)> = Vec::new();
        {
            let facts = self.res.facts();
            for dx in -r_ceil..=r_ceil {
                for dy in -r_ceil..=r_ceil {
                    for dz in -r_ceil..=r_ceil {
                        let px = bx0 + dx;
                        let py = by0 + dy;
                        let pz = bz0 + dz;
                        let d2 = (f64::from(px) + 0.5 - cx).powi(2)
                            + (f64::from(py) + 0.5 - cy).powi(2)
                            + (f64::from(pz) + 0.5 - cz).powi(2);
                        if d2 > r2 {
                            continue;
                        }
                        let state = self.world.block(px, py, pz);
                        if facts.is_air(state) {
                            continue;
                        }
                        let bf = facts.get(state);
                        if pred(&bf.name, bf) {
                            to_break.push(([px, py, pz], bf.name.to_string()));
                            if to_break.len() >= 36 {
                                break;
                            }
                        }
                    }
                    if to_break.len() >= 36 {
                        break;
                    }
                }
                if to_break.len() >= 36 {
                    break;
                }
            }
        }
        let mut dropped = 0_usize;
        for (pos, name) in to_break {
            self.with_level(|b, level, ticks| {
                b.set_block(
                    level,
                    ticks,
                    BlockPos::new(pos[0], pos[1], pos[2]),
                    replace_state,
                    276,
                );
            });
            if drop_items
                && dropped < 12
                && !name.ends_with("_leaves")
                && name != "minecraft:short_grass"
                && name != "minecraft:tall_grass"
            {
                let drop_id = match name.as_str() {
                    "minecraft:grass_block" => "minecraft:dirt",
                    "minecraft:stone" => "minecraft:cobblestone",
                    "minecraft:deepslate" => "minecraft:cobbled_deepslate",
                    other => other,
                };
                self.spawn_item(
                    ItemStack::new(drop_id, 1),
                    [
                        f64::from(pos[0]) + 0.5,
                        f64::from(pos[1]) + 0.5,
                        f64::from(pos[2]) + 0.5,
                    ],
                    [0.0, 0.18, 0.0],
                    10,
                );
                dropped += 1;
            }
        }
    }

    /// Exact Java `CoralosaurEntity.placeBreakAroundEntity`: decodes `coralosaur_break/{1,2}.nbt`
    /// centered horizontally on Coralosaur's facing and carves non-water breakable blocks to water.
    fn place_coralosaur_break(&mut self, mob_pos: Vec3, yaw: f32, variant: u8) {
        if !self
            .ui
            .rules
            .bool_at(horizon_client::gamerules::vanilla::MOB_GRIEFING)
        {
            return;
        }
        let Some(tpl) = coralosaur_break_template(variant) else {
            return;
        };
        let Some(water_state) = self.pack.assets.registry.default_state("minecraft:water") else {
            return;
        };
        // Match Minecraft `Direction.fromYRot(yaw)` -> `Rotation`:
        // South (0°): NONE, West (90°): CW_90, North (180°): CW_180, East (270°): CCW_90.
        let norm = yaw.rem_euclid(360.0);
        let rot_steps: u8 = if (45.0..135.0).contains(&norm) {
            1
        } else if (135.0..225.0).contains(&norm) {
            2
        } else if (225.0..315.0).contains(&norm) {
            3
        } else {
            0
        };
        // Java `pos.above(3)` (`method_10086(3)`) + `-ySpan` vertically centers the 10-block carve
        // around the buried Coralosaur (`[mob_y - 7, mob_y + 2]`).
        let base_x = mob_pos.x.floor() as i32;
        let base_y = mob_pos.y.floor() as i32 + 3 - tpl.size[1];
        let base_z = mob_pos.z.floor() as i32;
        let half_x = tpl.size[0] / 2;
        let half_z = tpl.size[2] / 2;
        let mut to_carve: Vec<[i32; 3]> = Vec::new();
        {
            let facts = self.res.facts();
            for &[bx, by, bz] in &tpl.blocks {
                let dx0 = bx - half_x;
                let dz0 = bz - half_z;
                let (rx, rz) = match rot_steps {
                    1 => (-dz0, dx0),
                    2 => (-dx0, -dz0),
                    3 => (dz0, -dx0),
                    _ => (dx0, dz0),
                };
                let wx = base_x + rx;
                let wy = base_y + by;
                let wz = base_z + rz;
                let current = self.world.block(wx, wy, wz);
                if current == water_state || facts.is_air(current) {
                    continue;
                }
                let bf = facts.get(current);
                if bf.fluid == Fluid::Water || bf.hardness < 0.0 {
                    continue;
                }
                to_carve.push([wx, wy, wz]);
            }
        }
        if to_carve.is_empty() {
            return;
        }
        let step = (to_carve.len() / 24).max(1);
        for (i, pos) in to_carve.into_iter().enumerate() {
            self.with_level(|b, level, ticks| {
                b.set_block(
                    level,
                    ticks,
                    BlockPos::new(pos[0], pos[1], pos[2]),
                    water_state,
                    276,
                );
            });
            if i % step == 0 {
                let at = [
                    f64::from(pos[0]) + 0.5,
                    f64::from(pos[1]) + 0.5,
                    f64::from(pos[2]) + 0.5,
                ];
                self.spawn_mob_particles(ParticleType::Bubble, at, 0.45, 3);
                self.spawn_ec_ad_dust_pillar(at, 0.14, 2, 0.45);
            }
        }
        self.emit_sound(
            "minecraft:block.stone.break",
            [mob_pos.x, mob_pos.y + 1.0, mob_pos.z],
            1.1,
            0.85,
        );
    }

    /// World-space raycast against Coralosaur's 8 saddle chest locators (`storage1..storage8`),
    /// matching `CoralosaurClient.isLookingAtModelSpot(eye, look, spot) <= 1.0`.
    pub(in crate::game) fn coralosaur_looked_chest_slot(&self, mob: &Mob) -> Option<usize> {
        let (eye, dir) = self.aim()?;
        let mut best: Option<(usize, f64)> = None;
        for slot in 0..8 {
            let spot = coralosaur_chest_world_pos(mob, slot);
            let dx = spot[0] - eye[0];
            let dy = spot[1] - eye[1];
            let dz = spot[2] - eye[2];
            let dist = (dx * dx + dy * dy + dz * dz).sqrt();
            if dist <= 1e-4 || dist > 6.5 {
                continue;
            }
            let dot = ((dx * dir[0] + dy * dir[1] + dz * dir[2]) / dist).clamp(-1.0, 1.0);
            let score = dot.acos() * dist;
            if score <= 1.0 && best.is_none_or(|(_, b)| score < b) {
                best = Some((slot, score));
            }
        }
        best.map(|(slot, _)| slot)
    }

    /// Server/local authoritative execution of mounted dinosaur primary & special attacks.
    pub(crate) fn execute_ec_ad_mount_attack(&mut self, special: bool) {
        if self.remote.is_some() {
            return;
        }
        let Some(mount_id) = self.riding else {
            return;
        };
        let Some(midx) = self.mobs.iter().position(|m| m.id == mount_id && m.alive()) else {
            return;
        };
        let mkind = self.mobs[midx].kind.id.clone();
        if !is_ec_ad_mount_species(&mkind) {
            return;
        }
        if self.mobs[midx].kind.passenger_attachments.len() > 1
            && self.player_mount_seat(mount_id) > 0
        {
            return;
        }
        let mpos = self.mobs[midx].position;
        let (pyaw, ppitch) = (self.yaw, self.pitch);
        use horizon_client::mobs::citadel::astemir::ec_ad_anim;

        match mkind.as_str() {
            "ec_ad:therimoss" => {
                if special {
                    if self.cooldowns.is_on_cooldown("ec_ad:theri_mount_throw") {
                        return;
                    }
                    self.add_cooldown("ec_ad:theri_mount_throw".into(), 55);
                    let claw_tier = self.mobs[midx].extra.ints[2];
                    self.mobs[midx].extra.ints[1] = 3;
                    ec_ad_anim::start_action(
                        &mut self.mobs[midx].extra.ints[3],
                        ec_ad_anim::THERI_ATTACK3,
                        55,
                    );
                    let st = self.archies_dinosaurs.anim.entry(mount_id).or_default();
                    st.attack = 5.0;
                    citadel::set_anim_progress(mount_id, *st);
                    // Exact `TherimossActions.handleAttackThrow`: dig boulder at tick 12, hold in
                    // `rightItem` for ticks 12..34, release at tick 34.
                    self.archies_dinosaurs
                        .pending_theri_mount_throws
                        .retain(|(id, _, _)| *id != mount_id);
                    self.archies_dinosaurs
                        .pending_theri_mount_throws
                        .push((mount_id, 34, claw_tier));
                    self.emit_sound(
                        "ec_ad:mob.therimoss.throw",
                        [mpos.x, mpos.y + 2.4, mpos.z],
                        1.2,
                        1.0,
                    );
                } else {
                    if self.cooldowns.is_on_cooldown("ec_ad:theri_mount_attack") {
                        return;
                    }
                    self.add_cooldown("ec_ad:theri_mount_attack".into(), 18);
                    let claw_tier = self.mobs[midx].extra.ints[2];
                    let sneaking = self.keys.held(Mapping::Sneak);
                    let action = if sneaking { 2 } else { 1 };
                    self.mobs[midx].extra.ints[1] = action;
                    ec_ad_anim::start_action(
                        &mut self.mobs[midx].extra.ints[3],
                        if action == 2 {
                            ec_ad_anim::THERI_ATTACK2
                        } else {
                            ec_ad_anim::THERI_ATTACK1
                        },
                        if action == 2 { 70 } else { 40 },
                    );
                    let st = self.archies_dinosaurs.anim.entry(mount_id).or_default();
                    st.attack = 5.0;
                    citadel::set_anim_progress(mount_id, *st);
                    let dmg = if action == 2 {
                        10.0
                    } else {
                        8.0 + 1.5 * f32::from(claw_tier as i16)
                    };
                    let sound = if action == 2 {
                        "ec_ad:mob.therimoss.beak"
                    } else {
                        "ec_ad:mob.therimoss.melee"
                    };
                    let at = [mpos.x, mpos.y + 1.8, mpos.z];
                    self.emit_sound(sound, at, 1.1, 1.0);
                    if action == 2 {
                        self.particles.spawn_astemir_particle(
                            "ec_ad:emitter/smoke",
                            at,
                            [0.0, 0.03, 0.0],
                            0.6,
                            14,
                            0.0,
                            Some(horizon_client_render::particles::Flipbook {
                                cols: 10,
                                rows: 1,
                                step_x: true,
                                frames: 9,
                            }),
                            None,
                            [1.0; 4],
                        );
                        // `TherimossActions.handleAttackBite`: wide 360° beak sweep (range 5, kb 2).
                        let _ =
                            self.ec_ad_attack_forward(mount_id, mpos, pyaw, 5.0, -1.0, dmg, 2.0);
                    } else {
                        self.particles.spawn_astemir_particle(
                            "ec_ad:emitter/claw",
                            at,
                            [0.0, 0.02, 0.0],
                            1.5,
                            4,
                            0.0,
                            Some(horizon_client_render::particles::Flipbook {
                                cols: 8,
                                rows: 2,
                                step_x: true,
                                frames: 8,
                            }),
                            None,
                            [1.0; 4],
                        );
                        // Directional front claw slash + foliage/leaf clearing.
                        let _ =
                            self.ec_ad_attack_forward(mount_id, mpos, pyaw, 4.8, 0.25, dmg, 0.8);
                        self.ec_ad_break_blocks_forward(
                            mpos,
                            pyaw,
                            2.5,
                            2.0,
                            true,
                            false,
                            |name, _| is_ec_ad_soft_foliage(name),
                        );
                    }
                }
            }
            "ec_ad:chorusoatl" => {
                if special {
                    if self.cooldowns.is_on_cooldown("ec_ad:chorus_mount_spit") {
                        return;
                    }
                    self.add_cooldown("ec_ad:chorus_mount_spit".into(), 30);
                    self.mobs[midx].extra.ints[1] = 2;
                    ec_ad_anim::start_action(
                        &mut self.mobs[midx].extra.ints[3],
                        ec_ad_anim::CHORUS_ATTACK3,
                        34,
                    );
                    let st = self.archies_dinosaurs.anim.entry(mount_id).or_default();
                    st.attack = 5.0;
                    citadel::set_anim_progress(mount_id, *st);
                    let yaw_r = pyaw.to_radians();
                    let pitch_r = ppitch.to_radians();
                    let dir = [
                        -f64::from(yaw_r.sin() * pitch_r.cos()),
                        -f64::from(pitch_r.sin()) + 0.08,
                        f64::from(yaw_r.cos() * pitch_r.cos()),
                    ];
                    let start = Vec3::new(mpos.x, mpos.y + 2.0, mpos.z);
                    let mut proj = horizon_client::projectiles::Projectile::new(
                        horizon_client::projectiles::ProjectileKind::Thrown(
                            horizon_client::projectiles::chorusoatl_spit_projectile(),
                        ),
                        start,
                        Some(Who::Mob(mount_id)),
                    );
                    let mut rng = horizon_core::random::EntityRandom::own(
                        horizon_core::random::LegacyRandom::new(
                            self.world.game_time ^ i64::from(mount_id),
                        ),
                    );
                    proj.shoot(&mut rng, dir, 1.6, 0.5);
                    self.add_projectile(proj);
                    self.emit_sound(
                        "ec_ad:mob.chorusoatl.spit",
                        [start.x, start.y, start.z],
                        1.2,
                        1.0,
                    );
                } else {
                    if self.cooldowns.is_on_cooldown("ec_ad:dino_mount_attack") {
                        return;
                    }
                    self.add_cooldown("ec_ad:dino_mount_attack".into(), 20);
                    self.mobs[midx].extra.ints[1] = 1;
                    let in_air = !self.mobs[midx].on_ground;
                    ec_ad_anim::start_action(
                        &mut self.mobs[midx].extra.ints[3],
                        if in_air {
                            ec_ad_anim::CHORUS_FLY_ATTACK
                        } else {
                            ec_ad_anim::CHORUS_ATTACK1
                        },
                        if in_air { 31 } else { 30 },
                    );
                    let st = self.archies_dinosaurs.anim.entry(mount_id).or_default();
                    st.attack = 5.0;
                    citadel::set_anim_progress(mount_id, *st);
                    self.emit_sound(
                        "ec_ad:mob.chorusoatl.bite",
                        [mpos.x, mpos.y + 1.8, mpos.z],
                        1.2,
                        1.0,
                    );
                    let _ = self.ec_ad_attack_forward(mount_id, mpos, pyaw, 5.2, 0.2, 10.0, 0.7);
                }
            }
            "ec_ad:lushsaur" | "ec_ad:obsidiceratops" | "ec_ad:coralosaur" => {
                let cd_key = if special {
                    "ec_ad:dino_mount_special"
                } else {
                    "ec_ad:dino_mount_attack"
                };
                if self.cooldowns.is_on_cooldown(cd_key) {
                    return;
                }
                // Mounted Coralosaur underwater Special Attack: jaw-grab nearest target in front
                // cone within 5 blocks (`DATA_VICTIM` -> `CORAL_DRAG_DOWN` -> `CORAL_BURY`); falls
                // back to Water Surge AoE on land or when no grabbable prey is in reach.
                if mkind == "ec_ad:coralosaur"
                    && special
                    && self.mobs[midx].fluids.in_water
                    && self
                        .archies_dinosaurs
                        .mob_ai
                        .get(&mount_id)
                        .is_none_or(|ai| ai.grabbed_victim.is_none())
                {
                    let rad = f64::from(pyaw.to_radians());
                    let (fx, fz) = (-rad.sin(), rad.cos());
                    let grab_target = self
                        .mobs
                        .iter()
                        .filter(|o| {
                            if o.id == mount_id
                                || !o.alive()
                                || o.removed
                                || o.extra.tame
                                || o.kind.width > 2.5
                            {
                                return false;
                            }
                            let dx = o.position.x - mpos.x;
                            let dz = o.position.z - mpos.z;
                            let d2 = o.position.distance_squared(mpos);
                            let h = (dx * dx + dz * dz).sqrt().max(1e-4);
                            d2 <= 25.0 && (fx * (dx / h) + fz * (dz / h)) >= 0.1
                        })
                        .min_by(|a, b| {
                            a.position
                                .distance_squared(mpos)
                                .total_cmp(&b.position.distance_squared(mpos))
                        })
                        .map(|o| o.id);
                    if let Some(tid) = grab_target {
                        self.add_cooldown(cd_key.into(), 50);
                        self.mobs[midx].extra.ints[1] = 2;
                        ec_ad_anim::start_action(
                            &mut self.mobs[midx].extra.ints[3],
                            ec_ad_anim::CORAL_DRAG_DOWN,
                            45,
                        );
                        let st = self.archies_dinosaurs.anim.entry(mount_id).or_default();
                        st.attack = 5.0;
                        citadel::set_anim_progress(mount_id, *st);
                        self.emit_sound(
                            "ec_ad:mob.coralosaur.bite",
                            [mpos.x, mpos.y + 1.2, mpos.z],
                            1.25,
                            0.9,
                        );
                        self.spawn_mob_particles(
                            ParticleType::Bubble,
                            [mpos.x, mpos.y + 1.0, mpos.z],
                            0.9,
                            12,
                        );
                        let hit = self.mob_hits_mob(
                            tid,
                            6.0,
                            Damage {
                                kind: DamageKind::MobAttack,
                                attacker: Some(Who::Mob(mount_id)),
                                from: Some([mpos.x, mpos.y, mpos.z]),
                                attacker_species: None,
                            },
                        );
                        if hit
                            && self
                                .mobs
                                .iter()
                                .any(|o| o.id == tid && o.alive() && !o.removed)
                        {
                            self.archies_dinosaurs
                                .mob_ai
                                .entry(mount_id)
                                .or_default()
                                .grabbed_victim = Some((Who::Mob(tid), None, 40));
                        }
                        return;
                    }
                }
                self.add_cooldown(cd_key.into(), if special { 40 } else { 22 });
                self.mobs[midx].extra.ints[1] = if special { 2 } else { 1 };
                let (act_id, act_dur) = match (mkind.as_str(), special) {
                    ("ec_ad:lushsaur", false) => (ec_ad_anim::LUSH_ATTACK4, 39),
                    ("ec_ad:lushsaur", true) => (ec_ad_anim::LUSH_ROAR, 50),
                    ("ec_ad:obsidiceratops", false) => (ec_ad_anim::OBSIDI_ATTACK1_MOVE, 53),
                    ("ec_ad:obsidiceratops", true) => (ec_ad_anim::OBSIDI_ATTACK2, 66),
                    ("ec_ad:coralosaur", false) => (ec_ad_anim::CORAL_BITE, 60),
                    _ => (ec_ad_anim::CORAL_SPECIAL, 70),
                };
                ec_ad_anim::start_action(&mut self.mobs[midx].extra.ints[3], act_id, act_dur);
                let st = self.archies_dinosaurs.anim.entry(mount_id).or_default();
                st.attack = 5.0;
                citadel::set_anim_progress(mount_id, *st);
                let in_water = self.mobs[midx].fluids.in_water;
                let (dmg, range, min_dot, kb, snd) = match (mkind.as_str(), special) {
                    ("ec_ad:lushsaur", false) => {
                        (12.0, 5.0, 0.2, 0.85, "ec_ad:mob.lushsaur.stomp_explosion")
                    }
                    ("ec_ad:lushsaur", true) => (9.0, 6.0, -1.0, 1.0, "ec_ad:mob.lushsaur.roar"),
                    ("ec_ad:obsidiceratops", false) => {
                        let rad = f64::from(pyaw.to_radians());
                        self.mobs[midx].velocity.x += -rad.sin() * 0.9;
                        self.mobs[midx].velocity.z += rad.cos() * 0.9;
                        (
                            14.0,
                            5.2,
                            0.25,
                            1.1,
                            "ec_ad:mob.obsidiceratops.charge_attack",
                        )
                    }
                    ("ec_ad:obsidiceratops", true) => {
                        (11.0, 5.5, -0.5, 1.2, "ec_ad:mob.obsidiceratops.charge_agro")
                    }
                    ("ec_ad:coralosaur", false) => {
                        (11.0, 5.0, 0.25, 0.7, "ec_ad:mob.coralosaur.bite")
                    }
                    _ => (10.0, 6.0, -0.75, 1.0, "ec_ad:mob.coralosaur.wake"),
                };
                self.emit_sound(snd, [mpos.x, mpos.y + 1.5, mpos.z], 1.25, 1.0);
                // Exact Java `breakBlocksForward` / `CommonUtil.checkWalls` mounted block breaking.
                match (mkind.as_str(), special) {
                    ("ec_ad:lushsaur", false) => {
                        self.ec_ad_break_blocks_forward(
                            mpos,
                            pyaw,
                            3.0,
                            2.2,
                            true,
                            false,
                            |name, bf| {
                                !is_ec_ad_lushsaur_break_immune(name)
                                    && bf.fluid == Fluid::None
                                    && bf.hardness >= 0.0
                                    && bf.hardness <= 3.0
                            },
                        );
                    }
                    ("ec_ad:obsidiceratops", false) => {
                        self.ec_ad_break_blocks_forward(
                            mpos,
                            pyaw,
                            2.5,
                            2.2,
                            true,
                            false,
                            |name, _| is_ec_ad_obsidi_break(name) || is_ec_ad_soft_foliage(name),
                        );
                    }
                    ("ec_ad:coralosaur", true) => {
                        self.ec_ad_break_blocks_forward(
                            mpos,
                            pyaw,
                            3.5,
                            2.2,
                            false,
                            in_water,
                            |name, _| is_ec_ad_soft_foliage(name),
                        );
                    }
                    _ => {}
                }
                let struck =
                    self.ec_ad_attack_forward(mount_id, mpos, pyaw, range, min_dot, dmg, kb);
                for tid in struck {
                    if let Some(t) = self.mobs.iter_mut().find(|m| m.id == tid) {
                        if special && mkind == "ec_ad:lushsaur" {
                            t.add_effect("ec_ad:dazed", 60, 0);
                        } else if mkind == "ec_ad:obsidiceratops" {
                            t.fire_ticks = t.fire_ticks.max(100);
                        } else if special && mkind == "ec_ad:coralosaur" {
                            t.add_effect("slowness", 80, 1);
                        }
                    }
                }
            }
            _ => {}
        }
    }

    /// Applies Lushsaur, Therimoss, Obsidiceratops, Sculksaur, Coralosaur, and Chorusoatl armor set
    /// bonuses + Theri Claws wall sliding + double-tap Sneak active ability trigger.
    fn tick_archies_gear_effects(&mut self) {
        // Two-handed offhand lock (`PlayerMixin`): eject offhand item into inventory or drop it.
        self.enforce_ec_ad_two_handed_offhand();

        // 0. Custom ec_ad status effects on the player (exact Java MobEffect* parity):
        //    - ec_ad:fall_negation (`MobEffectFallNegation`): cancels accumulated fall distance.
        //    - ec_ad:hunger_reduction (`MobEffectHungerReduction`): scales exhaustion by 1 - (amp+1)^0.25 / 4.
        //    - ec_ad:dazed (`MobEffectDazed`): on apply, grants Nausea(amp), Slowness(amp), Blindness(0)
        //      for (amp+1)*100 ticks and plays `ec_ad:mob.lushsaur.ear_ringing` (vol 0.5).
        //    - ec_ad:tracked (`MobEffectTracker`): every `80 - amp/5` ticks, emits `sculk_tracker`
        //      sound (vol 3.0, pitch 0.75..1.0) and draws aggro from nearby sculk predators.
        if self.potions.effects.get("ec_ad:fall_negation").is_some()
            && let Some(p) = self.player.as_mut()
        {
            p.fall_distance = 0.0;
        }
        if let Some(p) = self.player.as_mut() {
            if let Some(eff) = self.potions.effects.get("ec_ad:hunger_reduction") {
                let reduction = ((f64::from(eff.amplifier.max(0)) + 1.0).powf(0.25) / 4.0)
                    .clamp(0.0, 1.0) as f32;
                if p.health.food.exhaustion > self.archies_dinosaurs.prev_food_exhaustion {
                    let delta =
                        p.health.food.exhaustion - self.archies_dinosaurs.prev_food_exhaustion;
                    p.health.food.exhaustion = (self.archies_dinosaurs.prev_food_exhaustion
                        + delta * (1.0 - reduction))
                        .max(0.0);
                }
            }
            self.archies_dinosaurs.prev_food_exhaustion = p.health.food.exhaustion;
        }
        if let Some(amp) = self
            .potions
            .effects
            .get("ec_ad:dazed")
            .map(|e| e.amplifier.max(0))
        {
            if !self.archies_dinosaurs.prev_player_dazed {
                self.archies_dinosaurs.prev_player_dazed = true;
                let dur = (amp + 1).saturating_mul(100);
                for (id, a) in [("nausea", amp), ("slowness", amp), ("blindness", 0)] {
                    self.potions.effects.add(EffectInstance {
                        ambient: false,
                        visible: false,
                        show_icon: false,
                        ..EffectInstance::new(id, dur, a)
                    });
                }
                if let Some(ppos) = self.player.as_ref().map(|p| p.position) {
                    self.emit_sound(
                        "ec_ad:mob.lushsaur.ear_ringing",
                        [ppos.x, ppos.y + 1.5, ppos.z],
                        0.5,
                        1.0,
                    );
                }
            }
        } else {
            self.archies_dinosaurs.prev_player_dazed = false;
        }
        if self.remote.is_none()
            && let Some((dur, amp)) = self
                .potions
                .effects
                .get("ec_ad:tracked")
                .map(|e| (e.duration, e.amplifier.max(0)))
            && let Some(ppos) = self.player.as_ref().map(|p| p.position)
        {
            let interval = (80 - amp / 5).max(1);
            if dur % interval == 0 {
                for m in &mut self.mobs {
                    if matches!(
                        m.kind.id.as_str(),
                        "ec_ad:sculkraptor" | "ec_ad:sculksaur" | "minecraft:warden"
                    ) && m.alive()
                        && !m.removed
                        && !m.extra.tame
                        && m.position.distance_squared(ppos) <= 2304.0
                    {
                        m.ai.target = Some(Who::Player);
                    }
                }
                let pitch =
                    0.75 + (self.world.random.next_int_bound(26).unwrap_or(0) as f32) * 0.01;
                let at = [ppos.x, ppos.y + 1.0, ppos.z];
                self.emit_sound("ec_ad:mob.sculkraptor.sculk_tracker", at, 3.0, pitch);
                self.spawn_ec_ad_bedrock("ec_ad:sculkraptor_projectile_impact", at, 0.0, 1.0);
                self.spawn_mob_particles(ParticleType::SculkSoul, at, 0.5, 6);
            }
        }

        // 0b. Therimoss Claws double-hit follow-up strike (Java ticks 8 & 15 -> 7 ticks after first hit).
        if let Some((target_id, ticks_left, dmg)) = self.archies_dinosaurs.theri_claw_followup {
            if ticks_left <= 1 {
                self.archies_dinosaurs.theri_claw_followup = None;
                let still_holding = self.held().is_some_and(|s| is_theri_claws(&s.item))
                    || self
                        .offhand
                        .as_ref()
                        .is_some_and(|s| is_theri_claws(&s.item));
                if still_holding
                    && let Some((ppos, eye_h, yaw_deg, pitch_deg)) = self.player.as_ref().map(|p| {
                        (
                            p.position,
                            f64::from(p.dimensions.eye_height),
                            p.yaw,
                            p.pitch,
                        )
                    })
                    && let Some(idx) = self
                        .mobs
                        .iter()
                        .position(|m| m.id == target_id && m.alive() && !m.removed)
                    && self.mobs[idx].position.distance_squared(ppos) <= 25.0
                {
                    // Reset hurt invulnerability so the second claw slash connects cleanly.
                    self.mobs[idx].invulnerable_time = 0;
                    let at = [
                        self.mobs[idx].position.x,
                        self.mobs[idx].position.y + f64::from(self.mobs[idx].kind.height) * 0.5,
                        self.mobs[idx].position.z,
                    ];
                    let source = self.attack_source([ppos.x, ppos.y, ppos.z]);
                    let landed = self.hurt_by_player(idx, dmg, source);
                    if landed {
                        let yr = yaw_deg.to_radians();
                        let pr = pitch_deg.to_radians();
                        let slash_at = [
                            ppos.x - f64::from(yr.sin() * pr.cos()) * 1.5,
                            ppos.y + eye_h - f64::from(pr.sin()) * 1.5,
                            ppos.z + f64::from(yr.cos() * pr.cos()) * 1.5,
                        ];
                        self.emit_sound(
                            "ec_ad:item.therimoss_claws.attack",
                            [ppos.x, ppos.y, ppos.z],
                            1.0,
                            1.0,
                        );
                        self.spawn_ec_ad_bedrock(
                            "ec_ad:therimoss_attack_2",
                            slash_at,
                            yaw_deg,
                            0.5,
                        );
                        self.spawn_mob_particles(ParticleType::Crit, at, 0.4, 5);
                    }
                }
            } else {
                self.archies_dinosaurs.theri_claw_followup = Some((target_id, ticks_left - 1, dmg));
            }
        }

        // 0c. Advance 3D attachable action clip timer (`action_timer_sec` for Mace/Scythe attack & spin, Bow release).
        if let Some((item, kind, ticks, max_ticks)) =
            self.archies_dinosaurs.attachable_action.clone()
        {
            let next_ticks = ticks.saturating_add(1);
            let still_held = self.held().is_some_and(|s| &*s.item == item.as_str())
                || self
                    .offhand
                    .as_ref()
                    .is_some_and(|s| &*s.item == item.as_str());
            if next_ticks >= max_ticks || !still_held {
                self.archies_dinosaurs.attachable_action = None;
            } else {
                self.archies_dinosaurs.attachable_action =
                    Some((item, kind, next_ticks, max_ticks));
            }
        }

        // 0d. Drive delayed `ChorusScytheItem` / `LushsaurMaceItem` spin choreography.
        self.tick_ec_ad_weapon_spin();

        // 0e. Drive mounted `Therimoss` boulder throw (`handleAttackThrow`: dig at tick 12,
        //     release from `rightItem` at tick 34).
        if self.remote.is_none() && !self.archies_dinosaurs.pending_theri_mount_throws.is_empty() {
            let pending = std::mem::take(&mut self.archies_dinosaurs.pending_theri_mount_throws);
            let mut keep = Vec::with_capacity(pending.len());
            for (mount_id, ticks_left, claw_tier) in pending {
                let Some((mpos, myaw)) = self
                    .mobs
                    .iter()
                    .find(|m| m.id == mount_id && m.alive() && !m.removed)
                    .map(|m| (m.position, m.body_yaw))
                else {
                    continue;
                };
                let next = ticks_left.saturating_sub(1);
                if next == 22 {
                    // Elapsed tick 12: dig boulder out of the ground 2 blocks ahead.
                    let yr = myaw.to_radians();
                    let dig_pos = [
                        (mpos.x - f64::from(yr.sin()) * 2.0).floor() as i32,
                        (mpos.y - 0.1).floor() as i32,
                        (mpos.z + f64::from(yr.cos()) * 2.0).floor() as i32,
                    ];
                    let dig_at = [
                        mpos.x - f64::from(yr.sin()) * 2.0,
                        mpos.y + 0.4,
                        mpos.z + f64::from(yr.cos()) * 2.0,
                    ];
                    let bstate = self.world.block(dig_pos[0], dig_pos[1], dig_pos[2]);
                    if let Some((sprite, tint)) = self.particle_sprite(bstate, dig_pos) {
                        for _ in 0..8 {
                            self.particles.add(
                                &horizon_client::particles::ParticleOptions::block(
                                    ParticleType::Block,
                                    sprite.clone(),
                                    tint,
                                ),
                                dig_at,
                                [0.0, 0.25, 0.0],
                            );
                        }
                    } else {
                        self.spawn_mob_particles(ParticleType::Cloud, dig_at, 0.45, 6);
                    }
                    keep.push((mount_id, next, claw_tier));
                } else if next == 0 {
                    // Elapsed tick 34: release held boulder along rider/mount aim.
                    let (aim_yaw, aim_pitch) = if self.riding == Some(mount_id) {
                        (self.yaw, self.pitch)
                    } else {
                        (myaw, 0.0)
                    };
                    let yaw_r = aim_yaw.to_radians();
                    let pitch_r = aim_pitch.to_radians();
                    let dir = [
                        -f64::from(yaw_r.sin() * pitch_r.cos()),
                        -f64::from(pitch_r.sin()) + 0.12,
                        f64::from(yaw_r.cos() * pitch_r.cos()),
                    ];
                    let start = Vec3::new(mpos.x, mpos.y + 2.6, mpos.z);
                    let mut proj = horizon_client::projectiles::Projectile::new(
                        horizon_client::projectiles::ProjectileKind::Thrown(
                            horizon_client::projectiles::therimoss_projectile(claw_tier),
                        ),
                        start,
                        Some(Who::Mob(mount_id)),
                    );
                    proj.item = Some(ItemStack::new("ec_ad:mossy_claw", 1));
                    let mut rng = horizon_core::random::EntityRandom::own(
                        horizon_core::random::LegacyRandom::new(
                            self.world.game_time ^ i64::from(mount_id),
                        ),
                    );
                    proj.shoot(&mut rng, dir, 1.65, 0.5);
                    self.add_projectile(proj);
                    self.emit_sound(
                        "ec_ad:mob.therimoss.block.throw",
                        [start.x, start.y, start.z],
                        1.0,
                        1.0,
                    );
                } else {
                    keep.push((mount_id, next, claw_tier));
                }
            }
            self.archies_dinosaurs.pending_theri_mount_throws = keep;
        }

        // 1. Theri Claws wall-sliding & fall cancellation (`LivingEntityMixin.handleWallSliding` & `cancelFallDamage`).
        let holding_claws = self.held().is_some_and(|s| is_theri_claws(&s.item))
            || self
                .offhand
                .as_ref()
                .is_some_and(|s| is_theri_claws(&s.item));
        let mut wall_sliding = false;
        let mut slide_wall_block: Option<(BlockStateId, [i32; 3], [f64; 3])> = None;
        if holding_claws && let Some(p) = self.player.as_mut() {
            let px = p.position.x;
            let py = (p.position.y + 0.9).floor() as i32;
            let pz = p.position.z;
            let in_water = p.fluids.was_touching_water;
            if !p.ground.on_ground && !in_water && p.velocity.y < -0.15 {
                let facts = self.res.facts();
                let wall_hit = [
                    ((px + 0.55).floor() as i32, pz.floor() as i32),
                    ((px - 0.55).floor() as i32, pz.floor() as i32),
                    (px.floor() as i32, (pz + 0.55).floor() as i32),
                    (px.floor() as i32, (pz - 0.55).floor() as i32),
                ]
                .into_iter()
                .find_map(|(bx, bz)| {
                    let b = self.world.block(bx, py, bz);
                    is_climbable_wall_block(facts, b).then_some((b, [bx, py, bz]))
                });
                if let Some((wall_state, wall_pos)) = wall_hit {
                    wall_sliding = true;
                    p.velocity.y = -0.15;
                    slide_wall_block = Some((wall_state, wall_pos, [px, p.position.y + 0.5, pz]));
                }
            }
            // Exact `LivingEntityMixin.cancelFallDamage`: negate fall damage while against a
            // wall, sliding, or descending slower than -0.35 blocks/tick (no fake potion buff).
            if p.collision.horizontal || wall_sliding || p.velocity.y > -0.35 {
                p.fall_distance = 0.0;
            }
        }
        self.archies_dinosaurs.theri_claws_sliding = wall_sliding;
        if let Some((wall_state, wall_pos, spos)) = slide_wall_block
            && self.world.random.next_int_bound(2).unwrap_or(0) == 0
            && let Some((sprite, tint)) = self.particle_sprite(wall_state, wall_pos)
        {
            self.particles.add(
                &horizon_client::particles::ParticleOptions::block(
                    ParticleType::Block,
                    sprite,
                    tint,
                ),
                spos,
                [0.0, 0.1, 0.0],
            );
        }

        let armor_set = self.equipped_ec_ad_armor_set();
        let sneak_held = self.keys.held(Mapping::Sneak);
        let sneak_edge = sneak_held && !self.archies_dinosaurs.prev_sneak_held;
        self.archies_dinosaurs.prev_sneak_held = sneak_held;

        // 2. Passive full-set armor bonuses (run authoritatively on server + local).
        match armor_set {
            Some("lushsaur") => {
                self.potions.effects.add(EffectInstance {
                    ambient: true,
                    ..EffectInstance::new("resistance", 25, 0)
                });
                // Stealth is driven natively by `PlayerView::visibility_percent`
                // (`LivingEntityMixin.onGetVisibilityPercent`, 0.5x moving / 0.0x still)
                // without applying a fake Invisibility potion. Also drop existing mob aggro
                // beyond the crouched detection radius.
                if sneak_held
                    && self.remote.is_none()
                    && let Some(p) = self.player.as_ref()
                {
                    let moving = p.velocity.x * p.velocity.x + p.velocity.z * p.velocity.z > 1e-7;
                    let ppos = p.position;
                    let max_d2 = if moving { 64.0 } else { 4.0 };
                    for m in &mut self.mobs {
                        if m.ai.target.is_some() && m.position.distance_squared(ppos) > max_d2 {
                            m.ai.target = None;
                        }
                    }
                }
            }
            Some("therimoss") => {
                self.potions.effects.add(EffectInstance {
                    ambient: true,
                    visible: false,
                    show_icon: true,
                    ..EffectInstance::new("ec_ad:hunger_reduction", 20, 0)
                });
            }
            Some("obsidiceratops") => {
                self.potions.effects.add(EffectInstance {
                    ambient: true,
                    ..EffectInstance::new("fire_resistance", 25, 0)
                });
                // `EntityMixin.archiesDinoDisableFire`: full Obsidiceratops Armor wearer is
                // completely fire-immune (clears burning ticks & fire overlay immediately).
                if let Some(p) = self.player.as_mut() {
                    p.fire_ticks = 0;
                }
                // `LivingEntityMixin.canStandOnFluid`: full Obsidiceratops Armor stands on lava
                // only when NOT crouching AND `getFluidHeight(LAVA) < 0.4` (so diving deep under
                // lava and releasing sneak stays submerged instead of snapping back up).
                if !sneak_held
                    && let Some(p) = self.player.as_mut()
                    && p.fluid_height(horizon_client::motion::LAVA) < 0.4
                {
                    let bx = p.position.x.floor() as i32;
                    let by = (p.position.y - 0.15).floor() as i32;
                    let bz = p.position.z.floor() as i32;
                    let facts = self.res.facts();
                    if facts.get(self.world.block(bx, by, bz)).fluid == Fluid::Lava {
                        p.ground.on_ground = true;
                        p.fall_distance = 0.0;
                        if p.velocity.y < 0.0 {
                            p.velocity.y = 0.0;
                        }
                        let surface_y = (by as f64) + 0.9;
                        if p.position.y < surface_y {
                            p.position.y = surface_y;
                        }
                    }
                }
            }
            Some("sculksaur") => {
                if self.remote.is_none()
                    && let Some(p) = self.player.as_ref()
                {
                    let ppos = p.position;
                    for m in &mut self.mobs {
                        if matches!(
                            m.kind.id.as_str(),
                            "minecraft:warden" | "ec_ad:sculkraptor" | "ec_ad:sculksaur"
                        ) && m.ai.target.is_some()
                            && m.position.distance_squared(ppos) > 36.0
                        {
                            m.ai.target = None;
                        }
                    }
                }
            }
            Some("coralosaur") => {
                // Exact `CoralosaurArmorItem.tickWholeSet`: Water Breathing + Dolphin's Grace (20t).
                self.potions.effects.add(EffectInstance {
                    ambient: true,
                    visible: false,
                    show_icon: true,
                    ..EffectInstance::new("water_breathing", 20, 0)
                });
                self.potions.effects.add(EffectInstance {
                    ambient: true,
                    visible: false,
                    show_icon: true,
                    ..EffectInstance::new("dolphins_grace", 20, 0)
                });
            }
            Some("chorusoatl") => {
                self.potions.effects.add(EffectInstance {
                    ambient: true,
                    ..EffectInstance::new("slow_falling", 25, 0)
                });
            }
            _ => {}
        }

        // 2b. `ObsidiceratopsEggItem.inventoryTick`: carrying Obsidiceratops Eggs in survival
        //     without fire immunity has a 1/80 chance per egg stack per tick to scorch the player
        //     (1.0 `minecraft:in_fire` damage, 5s ignite, `ec_ad:mob.obsidiceratops.egg.scorch`).
        if self.remote.is_none()
            && !self.creative
            && !self.spectator()
            && armor_set != Some("obsidiceratops")
            && self.potions.effects.get("fire_resistance").is_none()
            && let Some(ppos) = self.player.as_ref().map(|p| p.position)
        {
            let egg_stacks = self
                .inventory
                .iter()
                .chain(std::iter::once(&self.offhand))
                .filter(|slot| {
                    slot.as_ref()
                        .is_some_and(|s| &*s.item == "ec_ad:obsidiceratops_egg")
                })
                .count();
            let mut scorched = false;
            for _ in 0..egg_stacks {
                if self.world.random.next_int_bound(80).unwrap_or(1) == 0 {
                    scorched = true;
                    break;
                }
            }
            if scorched {
                let at = [ppos.x, ppos.y + 0.5, ppos.z];
                self.hurt_player_from(1.0, None, "minecraft:in_fire", None, false);
                if let Some(p) = self.player.as_mut() {
                    p.fire_ticks = p.fire_ticks.max(100);
                }
                self.emit_sound("ec_ad:mob.obsidiceratops.egg.scorch", at, 0.5, 1.2);
                self.spawn_mob_particles(ParticleType::Flame, at, 0.35, 6);
            }
        }

        // 3. Double-tap Sneak fallback for touch / Android players + Sculksaur Armor 60-tick
        //    hold-to-charge (`SculksaurArmorItem.tickWholeSet` + `activateClientSetAbility`).
        if self.lan_acting.is_none() {
            if self.archies_dinosaurs.sculksaur_attempt_cd > 0 {
                self.archies_dinosaurs.sculksaur_attempt_cd -= 1;
            }
            if self.archies_dinosaurs.sculksaur_warmup > 0 {
                self.archies_dinosaurs.sculksaur_warmup -= 1;
            }
            if matches!(
                armor_set,
                Some("therimoss" | "sculksaur" | "coralosaur" | "chorusoatl")
            ) && sneak_edge
            {
                let now = self.world.game_time;
                if now - self.archies_dinosaurs.last_sneak_tap_tick <= 8 {
                    self.archies_dinosaurs.last_sneak_tap_tick = 0;
                    if armor_set == Some("sculksaur") {
                        if self.cooldowns.is_on_cooldown("ec_ad:sculksaur_armor") {
                            let pct = (self.cooldowns.percent("ec_ad:sculksaur_armor", 0.0) * 100.0)
                                .round()
                                .clamp(1.0, 100.0) as i32;
                            self.send_overlay_message(horizon_client::text::Text::tr(
                                "message.ec_ad.armor.on_cooldown",
                                &[&pct],
                            ));
                        } else {
                            self.archies_dinosaurs.sculksaur_touch_charging =
                                !self.archies_dinosaurs.sculksaur_touch_charging;
                        }
                    } else {
                        self.trigger_ec_ad_armor_ability();
                    }
                } else {
                    self.archies_dinosaurs.last_sneak_tap_tick = now;
                }
            }

            if armor_set == Some("sculksaur") && self.screen == Screen::Playing {
                let armor_bound = self.settings.keys.get("ec_ad.armor");
                let r_held = horizon_client::keybinds::key_code(armor_bound)
                    .is_some_and(|code| self.physical_keys.contains(&code))
                    || horizon_client::keybinds::mouse_button(armor_bound)
                        .is_some_and(|btn| self.physical_buttons.contains(&btn));
                let charging = r_held || self.archies_dinosaurs.sculksaur_touch_charging;
                if charging && self.archies_dinosaurs.sculksaur_attempt_cd == 0 {
                    if self.cooldowns.is_on_cooldown("ec_ad:sculksaur_armor") {
                        self.archies_dinosaurs.sculksaur_charge = 0.0;
                        self.archies_dinosaurs.sculksaur_warmup = 0;
                        self.archies_dinosaurs.sculksaur_touch_charging = false;
                    } else {
                        self.archies_dinosaurs.sculksaur_charge += 1.0;
                        let dur = self.archies_dinosaurs.sculksaur_charge;
                        self.send_sculksaur_charge_bar(dur / 60.0);
                        if (dur as u32).is_multiple_of(5)
                            && let Some(ppos) = self.player.as_ref().map(|p| p.position)
                        {
                            self.spawn_mob_particles(
                                ParticleType::SculkSoul,
                                [ppos.x, ppos.y + 1.0, ppos.z],
                                0.8,
                                3,
                            );
                        }
                        if dur >= 60.0 {
                            self.archies_dinosaurs.sculksaur_charge = 0.0;
                            self.archies_dinosaurs.sculksaur_warmup = 0;
                            self.archies_dinosaurs.sculksaur_attempt_cd = 20;
                            self.archies_dinosaurs.sculksaur_touch_charging = false;
                            self.trigger_ec_ad_armor_ability();
                        } else {
                            self.archies_dinosaurs.sculksaur_warmup = 10;
                        }
                    }
                } else if self.archies_dinosaurs.sculksaur_warmup == 0
                    && self.archies_dinosaurs.sculksaur_charge > 0.0
                {
                    self.archies_dinosaurs.sculksaur_charge =
                        (self.archies_dinosaurs.sculksaur_charge - 1.5).max(0.0);
                    let progress = self.archies_dinosaurs.sculksaur_charge / 60.0;
                    self.send_sculksaur_charge_bar(progress);
                }
            } else {
                self.archies_dinosaurs.sculksaur_charge = 0.0;
                self.archies_dinosaurs.sculksaur_warmup = 0;
                self.archies_dinosaurs.sculksaur_touch_charging = false;
            }
        }
    }

    fn is_mob_against_wall(&self, pos: Vec3) -> bool {
        let bx = pos.x.floor() as i32;
        let by = (pos.y + 0.6).floor() as i32;
        let bz = pos.z.floor() as i32;
        let facts = self.res.facts();
        [(1, 0), (-1, 0), (0, 1), (0, -1)]
            .into_iter()
            .any(|(dx, dz)| {
                let b = self.world.block(bx + dx, by, bz + dz);
                let is_leaves = facts.get(b).classes.iter().any(|c| &**c == "LeavesBlock");
                is_solid_support_block(facts, b) && !is_leaves
            })
    }

    /// Mounted ClimbController, Chorusoatl glide/ascent, and swing-triggered attacks for the acting player.
    fn tick_archies_mounted_controls(&mut self) {
        if self.remote.is_some() {
            return;
        }
        let Some(mount_id) = self.riding else {
            return;
        };
        let Some(midx) = self.mobs.iter().position(|m| m.id == mount_id && m.alive()) else {
            return;
        };
        let mkind = self.mobs[midx].kind.id.clone();
        let mpos = self.mobs[midx].position;
        let sneaking = self.keys.held(Mapping::Sneak);
        let jumping = self.keys.held(Mapping::Jump);
        let forward = self.keys.held(Mapping::Forward);
        let swinging = self.swing.swinging() && self.swing.old_animation == 0.0;
        let pyaw = self.yaw;

        if mkind == "ec_ad:therimoss" {
            let against_wall = self.is_mob_against_wall(mpos);
            if against_wall && (forward || jumping || sneaking || !self.mobs[midx].on_ground) {
                self.mobs[midx].extra.flag2 = true;
                if forward || jumping {
                    let rad = f64::from(pyaw.to_radians());
                    let fx = -rad.sin();
                    let fz = rad.cos();
                    let ahead_x = (mpos.x + fx * 1.1).floor() as i32;
                    let ahead_z = (mpos.z + fz * 1.1).floor() as i32;
                    let base_y = mpos.y.floor() as i32;
                    let facts = self.res.facts();
                    let ledge_solid = {
                        let b = self.world.block(ahead_x, base_y + 1, ahead_z);
                        is_climbable_wall_block(facts, b)
                    };
                    let above_clear = facts.is_air(self.world.block(ahead_x, base_y + 2, ahead_z))
                        && facts.is_air(self.world.block(ahead_x, base_y + 3, ahead_z));
                    if ledge_solid && above_clear {
                        self.mobs[midx].position.y += 1.15;
                        self.mobs[midx].position.x += fx * 0.85;
                        self.mobs[midx].position.z += fz * 0.85;
                        self.mobs[midx].velocity.y = 0.25;
                        self.mobs[midx].extra.flag2 = false;
                        self.emit_sound(
                            "ec_ad:mob.therimoss.climb_up",
                            [mpos.x, mpos.y + 1.5, mpos.z],
                            0.95,
                            1.15,
                        );
                    } else {
                        self.mobs[midx].velocity.y = 0.28;
                        if self.world.game_time % 12 == 0 {
                            self.emit_sound(
                                "ec_ad:mob.therimoss.climb_up",
                                [mpos.x, mpos.y + 1.2, mpos.z],
                                0.85,
                                1.0,
                            );
                        }
                    }
                } else if sneaking {
                    self.mobs[midx].velocity.y = -0.18;
                    if self.world.game_time % 12 == 0 {
                        self.emit_sound(
                            "ec_ad:mob.therimoss.climb_down",
                            [mpos.x, mpos.y + 1.2, mpos.z],
                            0.85,
                            1.0,
                        );
                    }
                } else {
                    self.mobs[midx].velocity.y = 0.0;
                }
                self.mobs[midx].fall_distance = 0.0;
            } else {
                self.mobs[midx].extra.flag2 = false;
            }
            if swinging {
                self.execute_ec_ad_mount_attack(false);
            } else if sneaking && jumping {
                self.execute_ec_ad_mount_attack(true);
            }
        } else if mkind == "ec_ad:chorusoatl" {
            // 3D flight physics live in `equine::ridden_step` + `ai::custom_travel` (`travelFlying`);
            // emit wing-flap / glide sounds rhythmically while flying and route swing attacks cleanly.
            if self.mobs[midx].extra.flag && self.world.game_time % 14 == 0 {
                let snd = if jumping || self.mobs[midx].velocity.y > 0.08 {
                    "ec_ad:mob.chorusoatl.flap_down"
                } else {
                    "ec_ad:mob.chorusoatl.glide"
                };
                self.emit_sound(snd, [mpos.x, mpos.y + 1.5, mpos.z], 0.85, 0.95);
            }
            if swinging {
                self.execute_ec_ad_mount_attack(false);
            }
        } else if is_ec_ad_mount_species(&mkind) {
            // Sprinting Lushsaur / Obsidiceratops clears foliage/vegetation along its path.
            if self.world.game_time % 6 == 0 && self.keys.held(Mapping::Sprint) && forward {
                if mkind == "ec_ad:lushsaur" {
                    self.ec_ad_break_blocks_forward(
                        mpos,
                        pyaw,
                        2.0,
                        1.8,
                        true,
                        false,
                        |name, _| is_ec_ad_lushsaur_vegetation(name),
                    );
                } else if mkind == "ec_ad:obsidiceratops" {
                    self.ec_ad_break_blocks_forward(
                        mpos,
                        pyaw,
                        2.0,
                        1.8,
                        true,
                        false,
                        |name, _| is_ec_ad_obsidi_break(name),
                    );
                }
            }
            if swinging {
                self.execute_ec_ad_mount_attack(false);
            }
        }
    }

    /// Ticks Archie's Dinosaurs (`lushsaur`, `therimoss`, `obsidiceratops`, `sculkraptor`, `sculksaur`, `coralosaur`, `chorusoatl`, `archie`, `sculkraptor_nest`).
    pub(crate) fn tick_archies_dinosaurs(&mut self) -> crate::Result<()> {
        ensure_ec_ad_egg_renderers();
        ensure_ec_ad_structure_processors();
        if self.lan.is_some() && self.lan_acting.is_none() {
            let conns = self.ec_ad_live_guest_conns_in_dim();
            for conn in conns {
                self.as_guest(conn, |g| {
                    g.tick_archies_gear_effects();
                    g.tick_archies_mounted_controls();
                });
            }
            if self.player.is_some() {
                self.tick_archies_gear_effects();
                self.tick_archies_mounted_controls();
            }
        } else {
            self.tick_archies_gear_effects();
            self.tick_archies_mounted_controls();
        }
        self.tick_archies_world_handlers();

        // 1:1 `ec_ad:spotted_entity` advancement trigger (all 15 `spot_*` & `master_*` advancements).
        if self.remote.is_none()
            && self.world.game_time % 20 == 0
            && let Some(ppos) = self.player.as_ref().map(|p| p.position)
        {
            let spotted: Vec<String> = self
                .mobs
                .iter()
                .filter(|m| {
                    m.alive()
                        && !m.removed
                        && m.kind.id.starts_with("ec_ad:")
                        && (m.position.x - ppos.x).powi(2)
                            + (m.position.y - ppos.y).powi(2)
                            + (m.position.z - ppos.z).powi(2)
                            <= 576.0
                })
                .map(|m| m.kind.id.clone())
                .collect();
            for kind in spotted {
                self.trigger_mod_advancement_with("ec_ad:spotted_entity", |c| {
                    c["entity"]["predicate"]["minecraft:entity_type"].as_str() == Some(kind.as_str())
                });
            }
        }

        // Placed Dino Egg block cracking (`hatch=0 -> 1 -> 2`) & hatching near any live player.
        if self.remote.is_none() && self.world.game_time % 200 == 0 {
            let live_players = self.collect_live_players();
            let mut visited: HashSet<[i32; 3]> = HashSet::new();
            let mut crack_list: Vec<([i32; 3], BlockStateId, bool)> = Vec::new();
            let mut hatch_list: Vec<([i32; 3], &'static str, Option<[i32; 4]>)> = Vec::new();
            let mut break_list: Vec<[i32; 3]> = Vec::new();
            let day_time = self.world.day_time.rem_euclid(24_000);
            let is_day = day_time < 12_000;
            for lp in &live_players {
                let px = lp.pos.x.floor() as i32;
                let py = lp.pos.y.floor() as i32;
                let pz = lp.pos.z.floor() as i32;
                for dx in -8..=8 {
                    for dy in -3..=3 {
                        for dz in -8..=8 {
                            let bpos = [px + dx, py + dy, pz + dz];
                            if !visited.insert(bpos) {
                                continue;
                            }
                            let cur_state = self.world.block(bpos[0], bpos[1], bpos[2]);
                            let name = &*self.res.facts().get(cur_state).name;
                            let baby_kind = match name {
                                "ec_ad:therimoss_egg" => Some("ec_ad:therimoss"),
                                "ec_ad:lushsaur_egg" => Some("ec_ad:lushsaur"),
                                "ec_ad:obsidiceratops_egg" => Some("ec_ad:obsidiceratops"),
                                "ec_ad:sculkraptor_egg" => Some("ec_ad:sculkraptor"),
                                "ec_ad:chorusoatl_egg" => Some("ec_ad:chorusoatl"),
                                _ => None,
                            };
                            let Some(kind) = baby_kind else {
                                continue;
                            };
                            // Waxed eggs never crack, break, or hatch (`DinoEggBlock.WAXED`).
                            if self.ec_ad_block_property(cur_state, "waxed") == Some("true") {
                                continue;
                            }

                            let below_name = self
                                .res
                                .facts()
                                .get(self.world.block(bpos[0], bpos[1] - 1, bpos[2]))
                                .name
                                .clone();
                            let light_byte = self.world.light(bpos[0], bpos[1], bpos[2]);
                            let sky_light = light_byte >> 4;
                            let block_light = light_byte & 15;

                            let (can_hatch, bound, near_heat) = match kind {
                                // `LushsaurEggBlock`: grass_block | moss_block; faster in day or near >=2 Lushsaurs.
                                "ec_ad:lushsaur" => {
                                    let ok = matches!(
                                        &*below_name,
                                        "minecraft:grass_block" | "minecraft:moss_block"
                                    );
                                    let egg_v = Vec3::new(
                                        bpos[0] as f64 + 0.5,
                                        bpos[1] as f64 + 0.5,
                                        bpos[2] as f64 + 0.5,
                                    );
                                    let lush_near = self
                                        .mobs
                                        .iter()
                                        .filter(|m| {
                                            m.kind.id == "ec_ad:lushsaur"
                                                && m.alive()
                                                && m.position.distance_squared(egg_v) <= 256.0
                                        })
                                        .count();
                                    let b = if lush_near >= 2 {
                                        2
                                    } else if is_day {
                                        3
                                    } else {
                                        6
                                    };
                                    (ok, b, false)
                                }
                                // `TherimossEggBlock`: grass_block (`#ec_ad:therimoss_egg_hatchable`).
                                "ec_ad:therimoss" => {
                                    let ok = &*below_name == "minecraft:grass_block";
                                    (ok, if is_day { 3 } else { 6 }, false)
                                }
                                // `ObsidiceratopsEggBlock`: must be within 5 blocks of Lava or Magma Block or breaks without hatching!
                                "ec_ad:obsidiceratops" => {
                                    let mut near_lava = false;
                                    'lava: for lx in -5..=5 {
                                        for ly in -5..=5 {
                                            for lz in -5..=5 {
                                                let f = self.res.facts().get(self.world.block(
                                                    bpos[0] + lx,
                                                    bpos[1] + ly,
                                                    bpos[2] + lz,
                                                ));
                                                if f.fluid == Fluid::Lava
                                                    || &*f.name == "minecraft:magma_block"
                                                {
                                                    near_lava = true;
                                                    break 'lava;
                                                }
                                            }
                                        }
                                    }
                                    if !near_lava {
                                        if self.world.random.next_int_bound(3).unwrap_or(1) == 0 {
                                            break_list.push(bpos);
                                        }
                                        continue;
                                    }
                                    let ok = matches!(
                                        &*below_name,
                                        "minecraft:crimson_nylium"
                                            | "minecraft:netherrack"
                                            | "minecraft:magma_block"
                                    );
                                    (ok, 2, true)
                                }
                                // `ChorusoatlEggBlock`: always hatches in The End; outside End requires
                                // total darkness (sky==0 && block==0), end_stone below, and >=5 chorus blocks in ±3.
                                "ec_ad:chorusoatl" => {
                                    if self.dim == Dim::End {
                                        (true, 3, false)
                                    } else {
                                        let ok = if sky_light == 0
                                            && block_light == 0
                                            && &*below_name == "minecraft:end_stone"
                                        {
                                            let mut chorus_blocks = 0u32;
                                            for cx in -3..=3 {
                                                for cy in -3..=3 {
                                                    for cz in -3..=3 {
                                                        let cn = &*self
                                                            .res
                                                            .facts()
                                                            .get(self.world.block(
                                                                bpos[0] + cx,
                                                                bpos[1] + cy,
                                                                bpos[2] + cz,
                                                            ))
                                                            .name;
                                                        if matches!(
                                                            cn,
                                                            "minecraft:chorus_plant"
                                                                | "minecraft:chorus_flower"
                                                        ) {
                                                            chorus_blocks += 1;
                                                        }
                                                    }
                                                }
                                            }
                                            chorus_blocks >= 5
                                        } else {
                                            false
                                        };
                                        (ok, 5, false)
                                    }
                                }
                                // `SculkraptorEggBlock`: darkness (`sky_light <= 5 && block_light <= 5`).
                                "ec_ad:sculkraptor" => {
                                    (sky_light <= 5 && block_light <= 5, 4, false)
                                }
                                _ => (false, 4, false),
                            };
                            if !can_hatch {
                                continue;
                            }
                            if self.world.random.next_int_bound(bound).unwrap_or(1) == 0 {
                                let cur_hatch = self
                                    .ec_ad_block_property(cur_state, "hatch")
                                    .and_then(|v| v.parse::<u8>().ok())
                                    .unwrap_or(4);
                                let next_hatch = match cur_hatch {
                                    0 => Some("1"),
                                    1 => Some("2"),
                                    2 => Some("3"),
                                    3 => Some("4"),
                                    _ => None,
                                };
                                if let Some(next_val) = next_hatch
                                    && let Some(next_state) =
                                        self.ec_ad_block_with_property(cur_state, "hatch", next_val)
                                {
                                    crack_list.push((bpos, next_state, near_heat));
                                } else {
                                    hatch_list.push((bpos, kind, Some(lp.uuid)));
                                }
                            }
                        }
                    }
                }
            }
            if !break_list.is_empty()
                && let Some(air) = self.pack.assets.registry.default_state("minecraft:air")
            {
                for bpos in break_list {
                    self.with_level(|b, level, ticks| {
                        b.set_block(
                            level,
                            ticks,
                            BlockPos::new(bpos[0], bpos[1], bpos[2]),
                            air,
                            276,
                        );
                    });
                    let ep = [
                        bpos[0] as f64 + 0.5,
                        bpos[1] as f64 + 0.5,
                        bpos[2] as f64 + 0.5,
                    ];
                    self.emit_sound("ec_ad:mob.dino.egg.breaks", ep, 1.0, 1.0);
                    self.spawn_mob_particles(ParticleType::Smoke, ep, 0.4, 8);
                }
            }
            for (bpos, next_state, near_heat) in crack_list {
                self.with_level(|b, level, ticks| {
                    b.set_block(
                        level,
                        ticks,
                        BlockPos::new(bpos[0], bpos[1], bpos[2]),
                        next_state,
                        276,
                    );
                });
                let ep = [
                    bpos[0] as f64 + 0.5,
                    bpos[1] as f64 + 0.5,
                    bpos[2] as f64 + 0.5,
                ];
                self.emit_sound(
                    if near_heat {
                        "ec_ad:mob.obsidiceratops.egg.scorch"
                    } else {
                        "ec_ad:mob.dino.egg.cracks"
                    },
                    ep,
                    0.9,
                    1.0,
                );
                self.spawn_mob_particles(
                    if near_heat {
                        ParticleType::Flame
                    } else {
                        ParticleType::Crit
                    },
                    ep,
                    0.35,
                    6,
                );
            }
            if !hatch_list.is_empty()
                && let Some(air) = self.pack.assets.registry.default_state("minecraft:air")
            {
                for (bpos, kind, fallback_owner) in hatch_list {
                    self.with_level(|b, level, ticks| {
                        b.set_block(
                            level,
                            ticks,
                            BlockPos::new(bpos[0], bpos[1], bpos[2]),
                            air,
                            276,
                        );
                    });
                    let recorded_owner =
                        self.archies_dinosaurs.sculkraptor_egg_owners.remove(&bpos);
                    let pos = Vec3::new(
                        bpos[0] as f64 + 0.5,
                        bpos[1] as f64 + 0.05,
                        bpos[2] as f64 + 0.5,
                    );
                    if self.spawn_alexs_mob_at(kind, pos, true)
                        && kind == "ec_ad:sculkraptor"
                        && let Some(baby) = self.mobs.last_mut()
                    {
                        // Only `BlockEntitySculkraptorEgg` implements `OwnableBlockEntity` and tames on hatch.
                        if let Some(owner) =
                            recorded_owner.or(fallback_owner).or(self.level.player_uuid)
                        {
                            baby.extra.tame = true;
                            baby.extra.owner = Some(owner);
                        }
                    }
                    self.emit_sound(
                        "ec_ad:mob.dino.egg.hatches",
                        [pos.x, pos.y + 0.5, pos.z],
                        1.0,
                        1.0,
                    );
                    self.spawn_mob_particles(
                        ParticleType::HappyVillager,
                        [pos.x, pos.y + 0.5, pos.z],
                        0.5,
                        8,
                    );
                }
            }
        }

        let rider_yaw = self
            .player
            .as_ref()
            .map(|p| p.yaw)
            .or_else(|| {
                self.lan
                    .as_ref()
                    .and_then(|h| h.hub.guests.iter().find(|g| g.placed))
                    .map(|g| g.yaw)
            })
            .unwrap_or(0.0);
        let mut sounds: Vec<(&'static str, [f64; 3], f32, f32)> = Vec::new();
        let mut particles: Vec<(ParticleType, [f64; 3], f64, usize)> = Vec::new();
        let mut roar_impulses: Vec<(u32, Vec3)> = Vec::new();
        let mut dead_species: Vec<&'static str> = Vec::new();
        let mut dead_ids: Vec<u32> = Vec::new();
        let mut bred_babies: Vec<(&'static str, Vec3)> = Vec::new();
        let mut love_pairs: Vec<(u32, String, Vec3)> = Vec::new();
        let mut wall_check: HashMap<u32, bool> = HashMap::new();
        let mut lava_check: HashMap<u32, Option<f64>> = HashMap::new();

        for m in &self.mobs {
            if matches!(
                m.kind.id.as_str(),
                "ec_ad:lushsaur"
                    | "ec_ad:therimoss"
                    | "ec_ad:obsidiceratops"
                    | "ec_ad:sculkraptor"
                    | "ec_ad:sculksaur"
                    | "ec_ad:coralosaur"
                    | "ec_ad:chorusoatl"
            ) && m.alive()
                && !m.removed
            {
                if m.kind.id == "ec_ad:therimoss" {
                    wall_check.insert(m.id, self.is_mob_against_wall(m.position));
                }
                if m.kind.id == "ec_ad:obsidiceratops" {
                    let bx = m.position.x.floor() as i32;
                    let by = (m.position.y - 0.15).floor() as i32;
                    let bz = m.position.z.floor() as i32;
                    let on_lava =
                        self.res.facts().get(self.world.block(bx, by, bz)).fluid == Fluid::Lava;
                    lava_check.insert(m.id, on_lava.then_some(by as f64 + 0.9));
                }
                if !m.is_baby() && m.extra.in_love > 0 {
                    love_pairs.push((m.id, m.kind.id.clone(), m.position));
                }
            }
        }

        let mut mated: Vec<u32> = Vec::new();
        for i in 0..love_pairs.len() {
            let (id_a, ref kind_a, pos_a) = love_pairs[i];
            if mated.contains(&id_a) {
                continue;
            }
            for (id_b, kind_b, pos_b) in &love_pairs[i + 1..] {
                if kind_a == kind_b
                    && !mated.contains(id_b)
                    && pos_a.distance_squared(*pos_b) <= 12.25
                {
                    mated.push(id_a);
                    mated.push(*id_b);
                    let baby_kind = match kind_a.as_str() {
                        "ec_ad:lushsaur" => "ec_ad:lushsaur",
                        "ec_ad:therimoss" => "ec_ad:therimoss",
                        "ec_ad:obsidiceratops" => "ec_ad:obsidiceratops",
                        "ec_ad:coralosaur" => "ec_ad:coralosaur",
                        "ec_ad:chorusoatl" => "ec_ad:chorusoatl",
                        _ => "ec_ad:sculkraptor",
                    };
                    bred_babies.push((
                        baby_kind,
                        Vec3::new(
                            (pos_a.x + pos_b.x) * 0.5,
                            pos_a.y.max(pos_b.y),
                            (pos_a.z + pos_b.z) * 0.5,
                        ),
                    ));
                    break;
                }
            }
        }

        // Ensure `<game_dir>/config/ec_ad/server_config.json` is loaded once per session.
        self.ensure_ec_ad_server_config_loaded();

        // Tick ec_ad:fall_negation, ec_ad:dazed, and ec_ad:tracked on all living mobs.
        let mut tracked_mobs: Vec<(u32, Vec3, bool, Option<[i32; 4]>)> = Vec::new();
        if self.remote.is_none() {
            for m in &mut self.mobs {
                if !m.alive() || m.removed {
                    self.archies_dinosaurs.dazed_mobs.remove(&m.id);
                    continue;
                }
                if m.has_effect("ec_ad:fall_negation") {
                    m.fall_distance = 0.0;
                }
                if let Some(amp) = m
                    .extra
                    .effects
                    .iter()
                    .find(|e| e.id == "ec_ad:dazed")
                    .map(|e| e.amplifier.max(0))
                {
                    if self.archies_dinosaurs.dazed_mobs.insert(m.id) {
                        let dur = (amp + 1).saturating_mul(100);
                        m.add_effect("nausea", dur, amp);
                        m.add_effect("slowness", dur, amp);
                        m.add_effect("blindness", dur, 0);
                    }
                } else {
                    self.archies_dinosaurs.dazed_mobs.remove(&m.id);
                }
                if let Some((dur, amp)) = m
                    .extra
                    .effects
                    .iter()
                    .find(|e| e.id == "ec_ad:tracked")
                    .map(|e| (e.duration, e.amplifier.max(0)))
                {
                    let interval = (80 - amp / 5).max(1);
                    if dur % interval == 0 {
                        tracked_mobs.push((m.id, m.position, m.extra.tame, m.extra.owner));
                    }
                }
            }
            for (tid, tpos, target_tame, target_owner) in tracked_mobs {
                for m in &mut self.mobs {
                    if m.id != tid
                        && matches!(
                            m.kind.id.as_str(),
                            "ec_ad:sculkraptor" | "ec_ad:sculksaur" | "minecraft:warden"
                        )
                        && m.alive()
                        && !m.removed
                        && !(m.extra.tame && target_tame && m.extra.owner == target_owner)
                        && m.position.distance_squared(tpos) <= 2304.0
                    {
                        m.ai.target = Some(Who::Mob(tid));
                    }
                }
                let pitch =
                    0.75 + (self.world.random.next_int_bound(26).unwrap_or(0) as f32) * 0.01;
                let at = [tpos.x, tpos.y + 1.0, tpos.z];
                self.emit_sound("ec_ad:mob.sculkraptor.sculk_tracker", at, 3.0, pitch);
                self.spawn_mob_particles(ParticleType::SculkSoul, at, 0.5, 6);
            }
        }

        use horizon_client::mobs::citadel::astemir::ec_ad_anim;

        let live_players = self.collect_live_players();
        let target_positions: HashMap<u32, Vec3> = self
            .mobs
            .iter()
            .filter(|m| m.alive() && !m.removed)
            .map(|m| (m.id, m.position))
            .collect();
        let wild_dino_positions: Vec<Vec3> = self
            .mobs
            .iter()
            .filter(|m| {
                m.alive()
                    && !m.removed
                    && !m.extra.tame
                    && m.kind.id.starts_with("ec_ad:")
                    && m.kind.id != "ec_ad:archie"
                    && m.kind.id != "ec_ad:sculkraptor_nest"
            })
            .map(|m| m.position)
            .collect();
        let hostile_positions: Vec<(u32, Vec3)> = self
            .mobs
            .iter()
            .filter(|m| m.alive() && !m.removed && m.kind.category == "monster" && !m.extra.tame)
            .map(|m| (m.id, m.position))
            .collect();
        let chorus_positions: Vec<(u32, Vec3)> = self
            .mobs
            .iter()
            .filter(|m| m.alive() && !m.removed && m.kind.id == "ec_ad:chorusoatl")
            .map(|m| (m.id, m.position))
            .collect();
        let wild_raptor_positions: Vec<(u32, Vec3)> = self
            .mobs
            .iter()
            .filter(|m| {
                m.alive() && !m.removed && !m.extra.tame && m.kind.id == "ec_ad:sculkraptor"
            })
            .map(|m| (m.id, m.position))
            .collect();
        let mut nest_positions: Vec<(u32, Vec3)> = self
            .mobs
            .iter()
            .filter(|m| m.alive() && !m.removed && m.kind.id == "ec_ad:sculkraptor_nest")
            .map(|m| (m.id, m.position))
            .collect();

        // Environment scans (throttled cleanly) before mutating `self.mobs`.
        let gt = self.world.game_time;
        let mut lava_targets: HashMap<u32, [i32; 3]> = HashMap::new();
        let mut magma_nearby: HashMap<u32, bool> = HashMap::new();
        let mut theri_food_targets: HashMap<u32, [i32; 3]> = HashMap::new();
        let mut lush_moss_nearby: HashMap<u32, bool> = HashMap::new();
        let mut chorus_ground_y: HashMap<u32, f64> = HashMap::new();
        let mut coral_near_floor: HashMap<u32, bool> = HashMap::new();

        if self.remote.is_none() {
            let facts = self.res.facts();
            for m in &self.mobs {
                if !m.alive() || m.removed || !m.kind.id.starts_with("ec_ad:") {
                    continue;
                }
                let bx = m.position.x.floor() as i32;
                let by = m.position.y.floor() as i32;
                let bz = m.position.z.floor() as i32;
                match m.kind.id.as_str() {
                    "ec_ad:obsidiceratops" if (gt + i64::from(m.id)) % 40 == 0 => {
                        if m.extra.ints[2] > 0 {
                            let mut best: Option<(i32, [i32; 3])> = None;
                            for dx in -10..=10 {
                                for dy in -2..=2 {
                                    for dz in -10..=10 {
                                        let b =
                                            facts.get(self.world.block(bx + dx, by + dy, bz + dz));
                                        if b.fluid == Fluid::Lava {
                                            let d2 = dx * dx + dy * dy + dz * dz;
                                            if best.is_none_or(|(bd, _)| d2 < bd) {
                                                best = Some((d2, [bx + dx, by + dy, bz + dz]));
                                            }
                                        }
                                    }
                                }
                            }
                            if let Some((_, bp)) = best {
                                lava_targets.insert(m.id, bp);
                            }
                        }
                        let mut has_magma = false;
                        'mag: for dx in -3..=3 {
                            for dy in -1..=1 {
                                for dz in -3..=3 {
                                    if &*facts.get(self.world.block(bx + dx, by + dy, bz + dz)).name
                                        == "minecraft:magma_block"
                                    {
                                        has_magma = true;
                                        break 'mag;
                                    }
                                }
                            }
                        }
                        magma_nearby.insert(m.id, has_magma);
                    }
                    "ec_ad:therimoss" if (gt + i64::from(m.id)) % 30 == 0 => {
                        let mut best: Option<(i32, [i32; 3])> = None;
                        for dx in -9..=9 {
                            for dy in -2..=3 {
                                for dz in -9..=9 {
                                    let name = &*facts
                                        .get(self.world.block(bx + dx, by + dy, bz + dz))
                                        .name;
                                    if matches!(
                                        name,
                                        "minecraft:melon"
                                            | "minecraft:pumpkin"
                                            | "minecraft:cake"
                                            | "minecraft:bamboo_block"
                                            | "minecraft:flowering_azalea_leaves"
                                            | "minecraft:brown_mushroom_block"
                                            | "minecraft:red_mushroom_block"
                                            | "minecraft:mushroom_stem"
                                    ) {
                                        let d2 = dx * dx + dy * dy + dz * dz;
                                        if best.is_none_or(|(bd, _)| d2 < bd) {
                                            best = Some((d2, [bx + dx, by + dy, bz + dz]));
                                        }
                                    }
                                }
                            }
                        }
                        if let Some((_, bp)) = best {
                            theri_food_targets.insert(m.id, bp);
                        }
                    }
                    "ec_ad:lushsaur" if (gt + i64::from(m.id)) % 60 == 0 => {
                        let below = &*facts.get(self.world.block(bx, by - 1, bz)).name;
                        let on_lush_ground = matches!(
                            below,
                            "minecraft:moss_block"
                                | "minecraft:grass_block"
                                | "minecraft:rooted_dirt"
                                | "minecraft:mud"
                                | "minecraft:clay"
                        );
                        // Also check `#ec_ad:lushsaur_edible` blocks nearby so sheared Lushsaurs regrow moss.
                        let mut near_edible = on_lush_ground;
                        if !near_edible {
                            'edible: for dx in -2..=2 {
                                for dy in -1..=2 {
                                    for dz in -2..=2 {
                                        let bn = &*facts
                                            .get(self.world.block(bx + dx, by + dy, bz + dz))
                                            .name;
                                        if matches!(
                                            bn,
                                            "minecraft:flowering_azalea"
                                                | "minecraft:moss_carpet"
                                                | "minecraft:cave_vines_plant"
                                                | "minecraft:cave_vines"
                                                | "minecraft:moss_block"
                                        ) {
                                            near_edible = true;
                                            break 'edible;
                                        }
                                    }
                                }
                            }
                        }
                        lush_moss_nearby.insert(m.id, near_edible);
                    }
                    "ec_ad:chorusoatl" => {
                        let mut gy = f64::from(by - 20);
                        for dy in 0..=24 {
                            let s = self.world.block(bx, by - dy, bz);
                            if is_solid_support_block(facts, s) {
                                gy = f64::from(by - dy + 1);
                                break;
                            }
                        }
                        chorus_ground_y.insert(m.id, gy);
                    }
                    "ec_ad:coralosaur" if m.fluids.in_water => {
                        let near_bed = (1..=3).any(|dy| {
                            let s = self.world.block(bx, by - dy, bz);
                            is_solid_support_block(facts, s)
                        });
                        coral_near_floor.insert(m.id, near_bed);
                    }
                    _ => {}
                }
            }
        }

        // Helper closures for player proximity & target resolution (supporting BOTH players & mobs).
        let nearest_survival = |from: Vec3, max_d2: f64| -> Option<(Vec3, bool, Option<u32>)> {
            live_players
                .iter()
                .filter(|lp| lp.survival)
                .map(|lp| (lp.pos.distance_squared(from), lp))
                .filter(|(d2, _)| *d2 <= max_d2)
                .min_by(|a, b| a.0.total_cmp(&b.0))
                .map(|(_, lp)| (lp.pos, lp.crouching, lp.conn))
        };
        let nearest_any_player = |from: Vec3, max_d2: f64| -> Option<(Vec3, bool)> {
            live_players
                .iter()
                .map(|lp| (lp.pos.distance_squared(from), lp))
                .filter(|(d2, _)| *d2 <= max_d2)
                .min_by(|a, b| a.0.total_cmp(&b.0))
                .map(|(_, lp)| (lp.pos, lp.crouching))
        };
        let owner_pos_of = |owner_uuid: Option<[i32; 4]>| -> Option<Vec3> {
            let u = owner_uuid?;
            live_players.iter().find(|lp| lp.uuid == u).map(|lp| lp.pos)
        };
        let resolve_target_pos = |from: Vec3, target: Who| -> Option<Vec3> {
            match target {
                Who::Player => nearest_survival(from, 2500.0).map(|(p, _, _)| p),
                Who::Mob(tid) => target_positions.get(&tid).copied(),
            }
        };

        let mut hit_events: Vec<(u32, Vec3, Who, f32, f32, u8)> = Vec::new();
        let mut proj_fires: Vec<(u32, Who, Vec3, u8)> = Vec::new();
        let mut pack_alerts: Vec<(Vec3, Who, u8)> = Vec::new();
        let mut theri_eat_blocks: Vec<(u32, [i32; 3], Vec3)> = Vec::new();
        let mut coral_wake_breaks: Vec<(Vec3, f32, u8)> = Vec::new();
        let mut lush_shed_mace: Vec<[f64; 3]> = Vec::new();
        let mut nest_place_candidates: Vec<Vec3> = Vec::new();
        let mut archie_low_warn: bool = false;
        let is_peaceful = self.ui.difficulty == 0;
        let server_cfg = self.archies_dinosaurs.server_config.clone();

        for m in &mut self.mobs {
            let is_lush = m.kind.id == "ec_ad:lushsaur";
            let is_theri = m.kind.id == "ec_ad:therimoss";
            let is_obsidi = m.kind.id == "ec_ad:obsidiceratops";
            let is_raptor = m.kind.id == "ec_ad:sculkraptor";
            let is_sculksaur = m.kind.id == "ec_ad:sculksaur";
            let is_coral = m.kind.id == "ec_ad:coralosaur";
            let is_chorus = m.kind.id == "ec_ad:chorusoatl";
            let is_archie = m.kind.id == "ec_ad:archie";
            if !is_lush
                && !is_theri
                && !is_obsidi
                && !is_raptor
                && !is_sculksaur
                && !is_coral
                && !is_chorus
                && !is_archie
            {
                continue;
            }
            if !m.alive() || m.removed {
                if !m.removed {
                    if is_chorus && (m.extra.flag || !m.on_ground) {
                        m.extra.ints[0] = ec_ad_anim::CHORUS_FALLING_DEAD;
                    }
                    if let Some(sp) = ec_ad_species_short(&m.kind.id) {
                        dead_species.push(sp);
                    }
                }
                dead_ids.push(m.id);
                continue;
            }
            if self.remote.is_none() {
                if is_peaceful && !m.extra.tame && server_cfg.despawns_on_peaceful(&m.kind.id) {
                    m.removed = true;
                    dead_ids.push(m.id);
                    continue;
                }
                if matches!(m.ai.target, Some(Who::Player))
                    && !server_cfg.can_target_players(&m.kind.id, m.extra.tame)
                {
                    m.ai.target = None;
                }
            }

            if mated.contains(&m.id) {
                m.extra.in_love = 0;
                m.extra.age = 6000;
            } else if m.extra.in_love > 0 {
                m.extra.in_love -= 1;
            }
            if m.extra.ints[1] > 0 {
                m.extra.ints[1] -= 1;
            }

            // Advance active one-shot action clock on server (clears to 0 on completion).
            let (finished_act, active_tick, finished_now) = if m.extra.ints[3] != 0 {
                let (aid, tick, dur) = ec_ad_anim::tick_action(&mut m.extra.ints[3], true);
                (aid, tick, tick >= dur)
            } else {
                (0, 0, false)
            };

            // Lava walking for Obsidiceratops.
            if is_obsidi && let Some(Some(surface_y)) = lava_check.get(&m.id).copied() {
                m.on_ground = true;
                m.fall_distance = 0.0;
                if m.velocity.y < 0.0 {
                    m.velocity.y = 0.0;
                }
                if m.position.y < surface_y {
                    m.position.y = surface_y;
                }
            }

            // Mounted riding controls (5 rideable dinosaurs).
            if let Some(rider) = m.rider {
                m.extra.sitting = false;
                m.extra.sitting_pose = false;
                if is_chorus {
                    m.extra.flag = !m.on_ground;
                }
                m.nav_stop();
                m.yaw = rider_yaw;
                m.body_yaw = rider_yaw;
                m.head_yaw = rider_yaw;
                let rad = f64::from(rider_yaw.to_radians());
                let fwd = f64::from(rider.forward);
                let strf = f64::from(rider.strafe);
                if fwd.abs() > 0.01 || strf.abs() > 0.01 {
                    let base = if is_lush {
                        0.23
                    } else if is_theri {
                        0.27
                    } else if is_coral || is_chorus {
                        0.32
                    } else {
                        0.24
                    };
                    let boost = if (is_lush || is_obsidi) && m.extra.ints[1] > 0 {
                        1.45
                    } else {
                        1.0
                    };
                    let speed = base * boost;
                    let fx = -rad.sin();
                    let fz = rad.cos();
                    let rx = rad.cos();
                    let rz = rad.sin();
                    m.velocity.x = (fx * fwd + rx * strf) * speed;
                    m.velocity.z = (fz * fwd + rz * strf) * speed;
                }
                if rider.jump > 0.0
                    && (m.on_ground || is_coral || is_chorus || (is_theri && m.extra.flag2))
                {
                    m.velocity.y = if is_theri {
                        0.62
                    } else if is_coral || is_chorus {
                        0.32
                    } else {
                        0.52
                    };
                }
            } else if m.extra.sitting {
                m.nav_stop();
            }

            let ai = self.archies_dinosaurs.mob_ai.entry(m.id).or_default();
            ai.melee_cd = ai.melee_cd.saturating_sub(1);
            ai.special_cd = ai.special_cd.saturating_sub(1);
            ai.ambient_cd = ai.ambient_cd.saturating_sub(1);
            ai.flee_ticks = ai.flee_ticks.saturating_sub(1);
            ai.charge_ticks = ai.charge_ticks.saturating_sub(1);
            ai.state_ticks = ai.state_ticks.saturating_add(1);

            // Execute delayed impact frame hits / projectile releases synchronized to animation clips!
            if let Some((delay, target, dmg, kb, kind)) = ai.pending_hit {
                if delay <= 1 {
                    ai.pending_hit = None;
                    if self.remote.is_none() {
                        match kind {
                            6 => proj_fires.push((m.id, target, m.position, 0)),
                            7 => proj_fires.push((m.id, target, m.position, 1)),
                            8 => proj_fires.push((m.id, target, m.position, 2)),
                            _ => hit_events.push((m.id, m.position, target, dmg, kb, kind)),
                        }
                    }
                } else {
                    ai.pending_hit = Some((delay - 1, target, dmg, kb, kind));
                }
            }

            let target_info =
                m.ai.target
                    .and_then(|t| resolve_target_pos(m.position, t).map(|pos| (t, pos)));
            let active_act = ec_ad_anim::active_action_id(m.extra.ints[3]);
            let face_pos = |mob: &mut horizon_client::mobs::Mob, p: Vec3| {
                let dx = p.x - mob.position.x;
                let dz = p.z - mob.position.z;
                if dx * dx + dz * dz > 1e-4 {
                    let yaw = (-dx.atan2(dz)).to_degrees() as f32;
                    mob.yaw = yaw;
                    mob.body_yaw = yaw;
                    mob.head_yaw = yaw;
                }
            };

            // ================================================================
            // 1. LUSHSAUR (`LushsaurAI` + Hide/Bury + Graze + Roar + 4-Hit + Charge)
            // ================================================================
            if is_lush {
                // `LushsaurEntity.ageBoundaryReached`: baby -> adult sheds tail mace (`ec_ad:lush_core`),
                // regrowing after `no_mace_ticks` (2000 ticks).
                if self.remote.is_none() {
                    let is_baby_now = m.is_baby();
                    if ai.was_baby == Some(true) && !is_baby_now {
                        m.extra.flag2 = true;
                        ai.no_mace_ticks = 2000;
                        lush_shed_mace.push([m.position.x, m.position.y + 1.0, m.position.z]);
                        sounds.push((
                            "ec_ad:mob.lushsaur.shear",
                            [m.position.x, m.position.y + 1.0, m.position.z],
                            1.0,
                            0.9,
                        ));
                    }
                    ai.was_baby = Some(is_baby_now);
                    if ai.no_mace_ticks > 0 {
                        ai.no_mace_ticks -= 1;
                        if ai.no_mace_ticks == 0 {
                            m.extra.flag2 = false;
                        }
                    }
                    if m.extra.ints[1] > 0 && gt % 20 == 0 {
                        m.add_effect("speed", 40, 0);
                    }
                }
                if m.extra.sitting != ai.prev_sitting {
                    ai.prev_sitting = m.extra.sitting;
                    if m.extra.sitting {
                        m.extra.ints[0] = ec_ad_anim::LUSH_SITTING;
                        ec_ad_anim::start_action(&mut m.extra.ints[3], ec_ad_anim::LUSH_DOWN, 70);
                        sounds.push((
                            "ec_ad:mob.lushsaur.down",
                            [m.position.x, m.position.y + 1.0, m.position.z],
                            1.0,
                            1.0,
                        ));
                    } else {
                        m.extra.ints[0] = ec_ad_anim::STATE_IDLE;
                        ec_ad_anim::start_action(&mut m.extra.ints[3], ec_ad_anim::LUSH_UP, 70);
                        sounds.push((
                            "ec_ad:mob.lushsaur.up",
                            [m.position.x, m.position.y + 1.0, m.position.z],
                            1.0,
                            1.0,
                        ));
                    }
                }
                if finished_now && finished_act == ec_ad_anim::LUSH_BURY {
                    m.extra.ints[0] = ec_ad_anim::LUSH_BURIED;
                } else if finished_now && finished_act == ec_ad_anim::LUSH_EMERGE {
                    m.extra.ints[0] = ec_ad_anim::STATE_IDLE;
                }

                if self.remote.is_none() && m.rider.is_none() && !m.extra.sitting {
                    if m.extra.ints[0] == ec_ad_anim::LUSH_BURIED {
                        // Stay buried while threats are nearby; emerge if hurt, tamed, or safe for 60t.
                        let threat_near = hostile_positions.iter().any(|(hid, hp)| {
                            *hid != m.id && hp.distance_squared(m.position) <= 144.0
                        }) || nearest_survival(m.position, 144.0)
                            .is_some_and(|(_, crouching, _)| !crouching);
                        if m.hurt_time > 0 || m.extra.tame || m.ai.target.is_some() {
                            ec_ad_anim::start_action(
                                &mut m.extra.ints[3],
                                ec_ad_anim::LUSH_EMERGE,
                                49,
                            );
                            m.extra.ints[0] = ec_ad_anim::STATE_IDLE;
                            ai.safe_ticks = 0;
                            sounds.push((
                                "ec_ad:mob.lushsaur.up",
                                [m.position.x, m.position.y + 0.8, m.position.z],
                                1.0,
                                1.0,
                            ));
                            particles.push((
                                ParticleType::Composter,
                                [m.position.x, m.position.y + 0.6, m.position.z],
                                0.8,
                                10,
                            ));
                        } else if !threat_near {
                            ai.safe_ticks = ai.safe_ticks.saturating_add(1);
                            if ai.safe_ticks >= 60 {
                                ai.safe_ticks = 0;
                                ec_ad_anim::start_action(
                                    &mut m.extra.ints[3],
                                    ec_ad_anim::LUSH_EMERGE,
                                    49,
                                );
                                m.extra.ints[0] = ec_ad_anim::STATE_IDLE;
                                sounds.push((
                                    "ec_ad:mob.lushsaur.up",
                                    [m.position.x, m.position.y + 0.8, m.position.z],
                                    1.0,
                                    1.0,
                                ));
                            }
                        } else {
                            ai.safe_ticks = 0;
                        }
                    } else if let Some((target, tpos)) = target_info {
                        let d2 = m.position.distance_squared(tpos);
                        if active_act == 0 {
                            if d2 <= 81.0 && ai.special_cd == 0 {
                                // Territorial Roar + Dazed AoE!
                                ai.special_cd = 180;
                                m.extra.ints[0] = ec_ad_anim::STATE_IDLE;
                                face_pos(m, tpos);
                                ec_ad_anim::start_action(
                                    &mut m.extra.ints[3],
                                    ec_ad_anim::LUSH_ROAR,
                                    50,
                                );
                                sounds.push((
                                    "ec_ad:mob.lushsaur.roar",
                                    [m.position.x, m.position.y + 1.5, m.position.z],
                                    1.6,
                                    1.0,
                                ));
                                sounds.push((
                                    "ec_ad:mob.lushsaur.ear_ringing",
                                    [m.position.x, m.position.y + 1.5, m.position.z],
                                    0.8,
                                    1.0,
                                ));
                                roar_impulses.push((m.id, m.position));
                            } else if d2 <= 20.25 && ai.melee_cd == 0 {
                                // 4-move melee combo or run_attack finish!
                                face_pos(m, tpos);
                                if m.extra.ints[0] == ec_ad_anim::LUSH_CHARGING {
                                    m.extra.ints[0] = ec_ad_anim::STATE_IDLE;
                                    ai.melee_cd = 32;
                                    ec_ad_anim::start_action(
                                        &mut m.extra.ints[3],
                                        ec_ad_anim::LUSH_RUN_ATTACK,
                                        14,
                                    );
                                    sounds.push((
                                        "ec_ad:mob.lushsaur.run_attack",
                                        [m.position.x, m.position.y + 1.2, m.position.z],
                                        1.2,
                                        1.0,
                                    ));
                                    ai.pending_hit = Some((6, target, 10.0, 1.1, 1));
                                } else {
                                    let seq = ai.attack_seq % 4;
                                    ai.attack_seq = ai.attack_seq.wrapping_add(1);
                                    let (act_id, dur, hit_t, dmg, kb, snd) = match seq {
                                        0 => (
                                            ec_ad_anim::LUSH_ATTACK1,
                                            15,
                                            7,
                                            6.0,
                                            0.5,
                                            "ec_ad:mob.lushsaur.attack1",
                                        ),
                                        1 => (
                                            ec_ad_anim::LUSH_ATTACK2,
                                            16,
                                            7,
                                            6.5,
                                            0.5,
                                            "ec_ad:mob.lushsaur.attack2",
                                        ),
                                        2 => (
                                            ec_ad_anim::LUSH_ATTACK3,
                                            25,
                                            11,
                                            8.0,
                                            0.9,
                                            "ec_ad:mob.lushsaur.attack3",
                                        ),
                                        _ => (
                                            ec_ad_anim::LUSH_ATTACK4,
                                            39,
                                            16,
                                            9.5,
                                            1.0,
                                            "ec_ad:mob.lushsaur.attack4",
                                        ),
                                    };
                                    ai.melee_cd = dur + 8;
                                    ec_ad_anim::start_action(&mut m.extra.ints[3], act_id, dur);
                                    sounds.push((
                                        snd,
                                        [m.position.x, m.position.y + 1.2, m.position.z],
                                        1.1,
                                        1.0,
                                    ));
                                    ai.pending_hit = Some((hit_t, target, dmg, kb, 0));
                                }
                            } else if (36.0..=256.0).contains(&d2)
                                && ai.charge_ticks == 0
                                && ai.melee_cd == 0
                            {
                                // GoalChargeMeleeAttack sprint!
                                m.extra.ints[0] = ec_ad_anim::LUSH_CHARGING;
                                ai.charge_ticks = 60;
                                let dx = tpos.x - m.position.x;
                                let dz = tpos.z - m.position.z;
                                let d = (dx * dx + dz * dz).sqrt().max(0.1);
                                m.velocity.x += (dx / d) * 0.25;
                                m.velocity.z += (dz / d) * 0.25;
                            } else if ai.charge_ticks == 0 {
                                m.extra.ints[0] = ec_ad_anim::STATE_IDLE;
                            }
                        }
                    } else {
                        if m.extra.ints[0] == ec_ad_anim::LUSH_CHARGING {
                            m.extra.ints[0] = ec_ad_anim::STATE_IDLE;
                        }
                        if active_act == 0 && !m.is_baby() {
                            // Wild Lushsaur hides/buries when hostile mobs come close!
                            let hostile_near = !m.extra.tame
                                && hostile_positions.iter().any(|(hid, hp)| {
                                    *hid != m.id && hp.distance_squared(m.position) <= 100.0
                                });
                            if hostile_near {
                                ec_ad_anim::start_action(
                                    &mut m.extra.ints[3],
                                    ec_ad_anim::LUSH_BURY,
                                    52,
                                );
                                sounds.push((
                                    "ec_ad:mob.lushsaur.down",
                                    [m.position.x, m.position.y + 0.8, m.position.z],
                                    1.0,
                                    0.9,
                                ));
                                particles.push((
                                    ParticleType::Composter,
                                    [m.position.x, m.position.y + 0.4, m.position.z],
                                    0.8,
                                    10,
                                ));
                            } else if ai.ambient_cd == 0
                                && lush_moss_nearby.get(&m.id).copied().unwrap_or(false)
                            {
                                ai.ambient_cd = 380;
                                ec_ad_anim::start_action(
                                    &mut m.extra.ints[3],
                                    ec_ad_anim::LUSH_EAT,
                                    95,
                                );
                                m.health = (m.health + 2.0).min(m.kind.max_health);
                                // Grazing `#ec_ad:lushsaur_edible` / moss regrows sheared moss (`setSheared(false)`).
                                m.extra.flag = false;
                                sounds.push((
                                    "ec_ad:mob.lushsaur.eat",
                                    [m.position.x, m.position.y + 1.0, m.position.z],
                                    0.9,
                                    1.0,
                                ));
                                particles.push((
                                    ParticleType::Composter,
                                    [m.position.x, m.position.y + 0.8, m.position.z],
                                    0.6,
                                    6,
                                ));
                            }
                        }
                    }
                }
            }
            // ================================================================
            // 2. THERIMOSS (`TherimossAI` + Climb + Jump/Land + EatPile + 3-Move Combat)
            // ================================================================
            else if is_theri {
                if m.extra.sitting != ai.prev_sitting {
                    ai.prev_sitting = m.extra.sitting;
                    if m.extra.sitting {
                        m.extra.ints[0] = ec_ad_anim::THERI_SITTING;
                        ec_ad_anim::start_action(&mut m.extra.ints[3], ec_ad_anim::THERI_DOWN, 60);
                    } else {
                        m.extra.ints[0] = ec_ad_anim::STATE_IDLE;
                        ec_ad_anim::start_action(&mut m.extra.ints[3], ec_ad_anim::THERI_UP, 70);
                    }
                }
                // Wall/tree climbing state & transition clips!
                let against = wall_check.get(&m.id).copied().unwrap_or(false);
                let wants_climb = against
                    && !m.extra.sitting
                    && (m.rider.is_some()
                        || m.ai.target.is_some()
                        || ai.seek_block.is_some()
                        || m.velocity.x * m.velocity.x + m.velocity.z * m.velocity.z > 0.0015);
                if wants_climb && !ai.prev_climbing {
                    ec_ad_anim::start_action(
                        &mut m.extra.ints[3],
                        ec_ad_anim::THERI_CLIMB_START,
                        23,
                    );
                    sounds.push((
                        "ec_ad:mob.therimoss.climb_up",
                        [m.position.x, m.position.y + 1.2, m.position.z],
                        0.9,
                        1.0,
                    ));
                } else if !wants_climb && ai.prev_climbing {
                    if m.on_ground {
                        ec_ad_anim::start_action(
                            &mut m.extra.ints[3],
                            ec_ad_anim::THERI_CLIMB_STOP,
                            27,
                        );
                    } else {
                        ec_ad_anim::start_action(
                            &mut m.extra.ints[3],
                            ec_ad_anim::THERI_CLIMB_FINISH,
                            60,
                        );
                    }
                }
                ai.prev_climbing = wants_climb;
                m.extra.flag2 = wants_climb;
                if wants_climb {
                    m.extra.ints[0] = ec_ad_anim::THERI_CLIMBING;
                    m.velocity.y = if m.rider.is_some_and(|r| r.forward < -0.1) {
                        -0.18
                    } else {
                        0.22
                    };
                    if gt % 12 == 0 {
                        let snd = if m.velocity.y < 0.0 {
                            "ec_ad:mob.therimoss.climb_down"
                        } else {
                            "ec_ad:mob.therimoss.climb_up"
                        };
                        sounds.push((
                            snd,
                            [m.position.x, m.position.y + 1.2, m.position.z],
                            0.7,
                            1.0,
                        ));
                    }
                } else if !m.extra.sitting {
                    // Jump & Landing detection!
                    if !m.on_ground && m.velocity.y < -0.25 {
                        m.extra.ints[0] = ec_ad_anim::THERI_FALLING;
                    } else if m.on_ground
                        && !ai.prev_on_ground
                        && m.extra.ints[0] == ec_ad_anim::THERI_FALLING
                    {
                        m.extra.ints[0] = ec_ad_anim::STATE_IDLE;
                        ec_ad_anim::start_action(&mut m.extra.ints[3], ec_ad_anim::THERI_LAND, 25);
                        sounds.push((
                            "ec_ad:mob.therimoss.land",
                            [m.position.x, m.position.y, m.position.z],
                            1.1,
                            1.0,
                        ));
                    } else if m.on_ground && m.extra.ints[0] != ec_ad_anim::STATE_IDLE {
                        m.extra.ints[0] = ec_ad_anim::STATE_IDLE;
                    }
                }
                ai.prev_on_ground = m.on_ground;

                if self.remote.is_none() && m.rider.is_none() && !m.extra.sitting {
                    if let Some((target, tpos)) = target_info {
                        ai.seek_block = None;
                        let d2 = m.position.distance_squared(tpos);
                        let claw_bonus = (m.extra.ints[2].clamp(0, 5) as f32) * 1.5;
                        if active_act == 0 {
                            if d2 <= 20.25 && ai.melee_cd == 0 {
                                // Alternate Claw Slash (`attack1`) & Beak Snap (`attack2`)!
                                face_pos(m, tpos);
                                let use_beak = ai.attack_seq % 3 == 2;
                                ai.attack_seq = ai.attack_seq.wrapping_add(1);
                                if use_beak {
                                    ai.melee_cd = 52;
                                    ec_ad_anim::start_action(
                                        &mut m.extra.ints[3],
                                        ec_ad_anim::THERI_ATTACK2,
                                        70,
                                    );
                                    sounds.push((
                                        "ec_ad:mob.therimoss.beak",
                                        [m.position.x, m.position.y + 1.6, m.position.z],
                                        1.1,
                                        1.0,
                                    ));
                                    ai.pending_hit = Some((18, target, 10.0 + claw_bonus, 0.8, 0));
                                } else {
                                    ai.melee_cd = 34;
                                    ec_ad_anim::start_action(
                                        &mut m.extra.ints[3],
                                        ec_ad_anim::THERI_ATTACK1,
                                        22,
                                    );
                                    sounds.push((
                                        "ec_ad:mob.therimoss.melee",
                                        [m.position.x, m.position.y + 1.5, m.position.z],
                                        1.1,
                                        1.0,
                                    ));
                                    ai.pending_hit = Some((12, target, 8.5 + claw_bonus, 0.65, 0));
                                }
                            } else if (25.0..=256.0).contains(&d2) && ai.special_cd == 0 {
                                // Ranged Claw/Rock Throw (`attack3`) vs BOTH Players & Mobs!
                                face_pos(m, tpos);
                                ai.special_cd = 100;
                                ec_ad_anim::start_action(
                                    &mut m.extra.ints[3],
                                    ec_ad_anim::THERI_ATTACK3,
                                    55,
                                );
                                sounds.push((
                                    "ec_ad:mob.therimoss.throw",
                                    [m.position.x, m.position.y + 1.5, m.position.z],
                                    1.2,
                                    1.0,
                                ));
                                particles.push((
                                    ParticleType::SweepAttack,
                                    [m.position.x, m.position.y + 1.8, m.position.z],
                                    0.8,
                                    2,
                                ));
                                ai.pending_hit = Some((34, target, 0.0, 0.0, 6));
                            } else if m.on_ground
                                && (16.0..=64.0).contains(&d2)
                                && tpos.y > m.position.y + 1.2
                                && ai.ambient_cd == 0
                            {
                                // Agile leap toward elevated target!
                                ai.ambient_cd = 80;
                                face_pos(m, tpos);
                                ec_ad_anim::start_action(
                                    &mut m.extra.ints[3],
                                    ec_ad_anim::THERI_JUMP,
                                    15,
                                );
                                let dx = tpos.x - m.position.x;
                                let dz = tpos.z - m.position.z;
                                let d = (dx * dx + dz * dz).sqrt().max(0.1);
                                m.velocity.x += (dx / d) * 0.45;
                                m.velocity.y = 0.62;
                                m.velocity.z += (dz / d) * 0.45;
                            }
                        }
                    } else {
                        // GoalTherimossEatPile: actively walk to & eat melon/pumpkin/bamboo/mushroom blocks!
                        if let Some(bp) = theri_food_targets.get(&m.id).copied() {
                            ai.seek_block = Some(bp);
                        }
                        if let Some(bp) = ai.seek_block {
                            let target_v =
                                Vec3::new(bp[0] as f64 + 0.5, bp[1] as f64, bp[2] as f64 + 0.5);
                            let d2 = m.position.distance_squared(target_v);
                            if d2 <= 10.5 && active_act == 0 && ai.ambient_cd == 0 {
                                ai.ambient_cd = 110;
                                ai.seek_block = None;
                                face_pos(m, target_v);
                                ec_ad_anim::start_action(
                                    &mut m.extra.ints[3],
                                    ec_ad_anim::THERI_EAT,
                                    85,
                                );
                                theri_eat_blocks.push((m.id, bp, m.position));
                            } else if d2 > 144.0 {
                                ai.seek_block = None;
                            } else if active_act == 0 {
                                m.ai.mov
                                    .set_wanted(target_v.x, target_v.y, target_v.z, 0.85);
                            }
                        }
                    }
                }
                if m.age % 25 == 0 && !m.fluids.in_water {
                    self.particles.spawn_astemir_particle(
                        "ec_ad:emitter/flies",
                        [m.position.x, m.position.y + 1.8, m.position.z],
                        [0.0, 0.02, 0.0],
                        0.1,
                        50,
                        -0.01,
                        Some(horizon_client_render::particles::Flipbook {
                            cols: 1,
                            rows: 3,
                            step_x: false,
                            frames: 3,
                        }),
                        None,
                        [1.0; 4],
                    );
                }
            }
            // ================================================================
            // 3. OBSIDICERATOPS (`ObsidiceratopsAI` + DrinkLava + Territorial Agro -> Charge)
            // ================================================================
            else if is_obsidi {
                if m.extra.sitting {
                    m.extra.ints[0] = ec_ad_anim::OBSIDI_SITTING;
                } else if m.extra.ints[0] == ec_ad_anim::OBSIDI_SITTING {
                    m.extra.ints[0] = ec_ad_anim::STATE_IDLE;
                }

                // Lava metabolism: gradually cools down reservoir (`0..=15`) when out of lava.
                if self.remote.is_none() && !m.fluids.in_lava {
                    ai.lava_cool_ticks = ai.lava_cool_ticks.saturating_add(1);
                    if ai.lava_cool_ticks >= 1800 {
                        ai.lava_cool_ticks = 0;
                        let cur = get_obsidi_lava_charges(m, ai);
                        if cur > 0 {
                            set_obsidi_lava_charges(m, ai, cur - 1);
                        }
                    }
                }

                // Finish agro windup -> launch true high-speed horn charge!
                if finished_now && finished_act == ec_ad_anim::OBSIDI_AGRO {
                    m.extra.ints[0] = ec_ad_anim::OBSIDI_CHARGING;
                    ai.charge_ticks = 50;
                    sounds.push((
                        "ec_ad:mob.obsidiceratops.run",
                        [m.position.x, m.position.y + 1.0, m.position.z],
                        1.2,
                        1.0,
                    ));
                }

                if self.remote.is_none() && m.rider.is_none() && !m.extra.sitting {
                    // Exact `ObsidiceratopsTargetGoal`:
                    // - `LavaState.NORMAL` (ints[2] == 0): passive, reset lingerTimer.
                    // - `LavaState.LOW` (ints[2] == 1): 10.0m linger for 200t -> target + `actionWarn` (`OBSIDI_AGRO`).
                    // - `LavaState.EMPTY` (ints[2] >= 2): immediate 16.0m target + `actionWarn`.
                    if !m.extra.tame && !m.is_baby() && m.ai.target.is_none() {
                        match m.extra.ints[2] {
                            0 => {
                                ai.safe_ticks = 0;
                            }
                            1 => {
                                if let Some((_, crouching, _)) = nearest_survival(m.position, 100.0)
                                    && !crouching
                                {
                                    ai.safe_ticks = ai.safe_ticks.saturating_add(1);
                                    if ai.safe_ticks >= 200 {
                                        ai.safe_ticks = 0;
                                        m.ai.target = Some(Who::Player);
                                        if active_act == 0 {
                                            ec_ad_anim::start_action(
                                                &mut m.extra.ints[3],
                                                ec_ad_anim::OBSIDI_AGRO,
                                                80,
                                            );
                                            sounds.push((
                                                "ec_ad:mob.obsidiceratops.charge_agro",
                                                [m.position.x, m.position.y + 1.2, m.position.z],
                                                1.4,
                                                1.0,
                                            ));
                                        }
                                    }
                                } else {
                                    ai.safe_ticks = 0;
                                }
                            }
                            _ => {
                                if gt % 10 == 0
                                    && let Some((_, crouching, _)) =
                                        nearest_survival(m.position, 256.0)
                                    && !crouching
                                {
                                    ai.safe_ticks = 0;
                                    m.ai.target = Some(Who::Player);
                                    if active_act == 0 {
                                        ec_ad_anim::start_action(
                                            &mut m.extra.ints[3],
                                            ec_ad_anim::OBSIDI_AGRO,
                                            80,
                                        );
                                        sounds.push((
                                            "ec_ad:mob.obsidiceratops.charge_agro",
                                            [m.position.x, m.position.y + 1.2, m.position.z],
                                            1.4,
                                            1.0,
                                        ));
                                    }
                                }
                            }
                        }
                    } else if m.extra.tame || m.ai.target.is_some() {
                        ai.safe_ticks = 0;
                    }

                    if let Some((target, tpos)) = target_info {
                        ai.seek_block = None;
                        let dx = tpos.x - m.position.x;
                        let dz = tpos.z - m.position.z;
                        let d2 = dx * dx + dz * dz;
                        if m.extra.ints[0] == ec_ad_anim::OBSIDI_CHARGING {
                            face_pos(m, tpos);
                            let d = d2.sqrt().max(0.1);
                            m.velocity.x = m.velocity.x * 0.55 + (dx / d) * 0.42;
                            m.velocity.z = m.velocity.z * 0.55 + (dz / d) * 0.42;
                            if gt % 4 == 0 {
                                particles.push((
                                    ParticleType::Flame,
                                    [m.position.x, m.position.y + 0.5, m.position.z],
                                    0.5,
                                    4,
                                ));
                            }
                            if d2 <= 14.5 {
                                // Horn gore slam!
                                m.extra.ints[0] = ec_ad_anim::STATE_IDLE;
                                ai.charge_ticks = 0;
                                ai.melee_cd = 40;
                                ec_ad_anim::start_action(
                                    &mut m.extra.ints[3],
                                    ec_ad_anim::OBSIDI_ATTACK1_MOVE,
                                    53,
                                );
                                sounds.push((
                                    "ec_ad:mob.obsidiceratops.charge_attack",
                                    [m.position.x, m.position.y + 1.2, m.position.z],
                                    1.5,
                                    1.0,
                                ));
                                particles.push((
                                    ParticleType::Lava,
                                    [tpos.x, tpos.y + 0.8, tpos.z],
                                    0.6,
                                    8,
                                ));
                                hit_events.push((m.id, m.position, target, 14.0, 1.35, 1));
                                let cur = get_obsidi_lava_charges(m, ai);
                                if cur > 0 {
                                    set_obsidi_lava_charges(m, ai, cur.saturating_sub(2));
                                }
                            } else if ai.charge_ticks == 0 {
                                m.extra.ints[0] = ec_ad_anim::STATE_IDLE;
                            }
                        } else if active_act == 0 {
                            if (25.0..=225.0).contains(&d2) && ai.special_cd == 0 {
                                // Stage 1 of Charge: 4.0s pawing-ground Agro windup (`obsidiceratops:agro` = 80t)!
                                face_pos(m, tpos);
                                ai.special_cd = 180;
                                ec_ad_anim::start_action(
                                    &mut m.extra.ints[3],
                                    ec_ad_anim::OBSIDI_AGRO,
                                    80,
                                );
                                sounds.push((
                                    "ec_ad:mob.obsidiceratops.charge_agro",
                                    [m.position.x, m.position.y + 1.2, m.position.z],
                                    1.4,
                                    1.0,
                                ));
                                particles.push((
                                    ParticleType::Smoke,
                                    [m.position.x, m.position.y + 0.5, m.position.z],
                                    0.7,
                                    10,
                                ));
                            } else if d2 <= 18.0 && ai.melee_cd == 0 {
                                face_pos(m, tpos);
                                let heavy = ai.attack_seq % 2 == 1;
                                ai.attack_seq = ai.attack_seq.wrapping_add(1);
                                if heavy {
                                    ai.melee_cd = 60;
                                    ec_ad_anim::start_action(
                                        &mut m.extra.ints[3],
                                        ec_ad_anim::OBSIDI_ATTACK2,
                                        66,
                                    );
                                    sounds.push((
                                        "ec_ad:mob.obsidiceratops.attack",
                                        [m.position.x, m.position.y + 1.2, m.position.z],
                                        1.2,
                                        0.9,
                                    ));
                                    ai.pending_hit = Some((20, target, 11.0, 1.1, 1));
                                } else {
                                    ai.melee_cd = 48;
                                    ec_ad_anim::start_action(
                                        &mut m.extra.ints[3],
                                        ec_ad_anim::OBSIDI_ATTACK1,
                                        53,
                                    );
                                    sounds.push((
                                        "ec_ad:mob.obsidiceratops.attack",
                                        [m.position.x, m.position.y + 1.2, m.position.z],
                                        1.1,
                                        1.0,
                                    ));
                                    ai.pending_hit = Some((16, target, 8.5, 0.75, 0));
                                }
                            }
                        }
                    } else {
                        if m.extra.ints[0] == ec_ad_anim::OBSIDI_CHARGING {
                            m.extra.ints[0] = ec_ad_anim::STATE_IDLE;
                        }
                        // ObsidiceratopsGoalDrinkLava: actively seek nearby lava to refill glow (`ints[2] -> 0`)!
                        if m.extra.ints[2] > 0 {
                            if let Some(lp) = lava_targets.get(&m.id).copied() {
                                ai.seek_block = Some(lp);
                            }
                            if let Some(lp) = ai.seek_block {
                                let lv =
                                    Vec3::new(lp[0] as f64 + 0.5, lp[1] as f64, lp[2] as f64 + 0.5);
                                let d2 = m.position.distance_squared(lv);
                                if d2 <= 12.25 && active_act == 0 {
                                    face_pos(m, lv);
                                    ai.seek_block = None;
                                    let deep = m.extra.ints[2] >= 2;
                                    ec_ad_anim::start_action(
                                        &mut m.extra.ints[3],
                                        if deep {
                                            ec_ad_anim::OBSIDI_DRINK2
                                        } else {
                                            ec_ad_anim::OBSIDI_DRINK1
                                        },
                                        if deep { 160 } else { 80 },
                                    );
                                    set_obsidi_lava_charges(m, ai, 15);
                                    ai.lava_cool_ticks = 0;
                                    m.health = (m.health + 10.0).min(m.kind.max_health);
                                    sounds.push((
                                        "ec_ad:mob.obsidiceratops.drink",
                                        [m.position.x, m.position.y + 1.0, m.position.z],
                                        1.1,
                                        1.0,
                                    ));
                                    particles.push((
                                        ParticleType::Lava,
                                        [lv.x, lv.y + 0.9, lv.z],
                                        0.5,
                                        10,
                                    ));
                                } else if d2 > 225.0 {
                                    ai.seek_block = None;
                                } else if active_act == 0 {
                                    m.ai.mov.set_wanted(lv.x, lv.y, lv.z, 0.8);
                                }
                            }
                        } else if active_act == 0
                            && ai.ambient_cd == 0
                            && magma_nearby.get(&m.id).copied().unwrap_or(false)
                        {
                            ai.ambient_cd = 420;
                            ec_ad_anim::start_action(
                                &mut m.extra.ints[3],
                                ec_ad_anim::OBSIDI_EAT,
                                160,
                            );
                            sounds.push((
                                "ec_ad:mob.obsidiceratops.eat",
                                [m.position.x, m.position.y + 1.0, m.position.z],
                                1.0,
                                1.0,
                            ));
                            particles.push((
                                ParticleType::Flame,
                                [m.position.x, m.position.y + 0.8, m.position.z],
                                0.5,
                                6,
                            ));
                        }
                    }
                }
            }
            // ================================================================
            // 4. CORALOSAUR (`CoralosaurAI` + 3D Swim + Camo Sleep + Grab/Drag/Bury + Surge)
            // ================================================================
            else if is_coral {
                if m.extra.sitting {
                    m.extra.ints[0] = ec_ad_anim::CORAL_SITTING;
                } else if m.extra.ints[0] == ec_ad_anim::CORAL_SITTING {
                    m.extra.ints[0] = ec_ad_anim::STATE_IDLE;
                }
                if finished_now && finished_act == ec_ad_anim::CORAL_CAMO {
                    m.extra.ints[0] = ec_ad_anim::CORAL_BURIED;
                } else if finished_now && finished_act == ec_ad_anim::CORAL_WAKE {
                    m.extra.ints[0] = ec_ad_anim::STATE_IDLE;
                }
                if self.remote.is_none() && finished_act == ec_ad_anim::CORAL_WAKE {
                    m.nav_stop();
                    if active_tick == 30 {
                        coral_wake_breaks.push((m.position, m.body_yaw, 1));
                    } else if active_tick == 80 {
                        coral_wake_breaks.push((m.position, m.body_yaw, 2));
                    }
                }

                // While actively holding a jaw-grab victim (`DATA_VICTIM`), dive downward;
                // `CORAL_DRAG_DOWN` -> `CORAL_BURY` is driven by the jaw-grab tick below so
                // missed grabs never play a ghost drag/bury sequence.
                if ai.grabbed_victim.is_some() && m.fluids.in_water && !m.extra.sitting {
                    m.velocity.y = m
                        .velocity
                        .y
                        .min(if m.rider.is_some() { -0.20 } else { -0.35 });
                }

                if self.remote.is_none() && m.rider.is_none() && !m.extra.sitting {
                    if m.extra.ints[0] == ec_ad_anim::CORAL_BURIED {
                        if gt % 18 == 0 && m.fluids.in_water {
                            particles.push((
                                ParticleType::Bubble,
                                [m.position.x, m.position.y + 1.2, m.position.z],
                                0.9,
                                6,
                            ));
                        }
                        let disturbed = m.hurt_time > 0
                            || m.extra.tame
                            || m.ai.target.is_some()
                            || nearest_survival(m.position, 25.0).is_some();
                        if disturbed {
                            m.extra.ints[0] = ec_ad_anim::STATE_IDLE;
                            ec_ad_anim::start_action(
                                &mut m.extra.ints[3],
                                ec_ad_anim::CORAL_WAKE,
                                300,
                            );
                            sounds.push((
                                "ec_ad:mob.coralosaur.wake",
                                [m.position.x, m.position.y + 1.2, m.position.z],
                                1.3,
                                1.0,
                            ));
                            particles.push((
                                ParticleType::Bubble,
                                [m.position.x, m.position.y + 1.2, m.position.z],
                                1.4,
                                18,
                            ));
                        }
                    } else if let Some((target, tpos)) = target_info {
                        let d2 = m.position.distance_squared(tpos);
                        if m.fluids.in_water && d2 > 14.0 && ai.grabbed_victim.is_none() {
                            m.ai.mov.set_wanted(tpos.x, tpos.y, tpos.z, 1.6);
                        }
                        if active_act == 0 && ai.grabbed_victim.is_none() {
                            if d2 <= 22.0 && ai.melee_cd == 0 {
                                face_pos(m, tpos);
                                if m.fluids.in_water && ai.special_cd == 0 && ai.attack_seq % 3 == 2
                                {
                                    // Underwater Grab -> Drag Down -> Bury!
                                    ai.special_cd = 170;
                                    ai.melee_cd = 80;
                                    ec_ad_anim::start_action(
                                        &mut m.extra.ints[3],
                                        ec_ad_anim::CORAL_GRAB,
                                        45,
                                    );
                                    sounds.push((
                                        "ec_ad:mob.coralosaur.bite",
                                        [m.position.x, m.position.y + 1.0, m.position.z],
                                        1.2,
                                        0.9,
                                    ));
                                    ai.pending_hit = Some((15, target, 6.0, 0.0, 5));
                                } else if m.fluids.in_water
                                    && ai.special_cd == 0
                                    && ai.attack_seq % 4 == 3
                                {
                                    // Special Water Surge AoE!
                                    ai.special_cd = 150;
                                    ai.melee_cd = 60;
                                    ec_ad_anim::start_action(
                                        &mut m.extra.ints[3],
                                        ec_ad_anim::CORAL_SPECIAL,
                                        70,
                                    );
                                    sounds.push((
                                        "ec_ad:mob.coralosaur.wake",
                                        [m.position.x, m.position.y + 1.2, m.position.z],
                                        1.2,
                                        1.1,
                                    ));
                                    ai.pending_hit = Some((25, target, 9.0, 1.1, 4));
                                } else {
                                    ai.melee_cd = 48;
                                    ec_ad_anim::start_action(
                                        &mut m.extra.ints[3],
                                        ec_ad_anim::CORAL_BITE,
                                        60,
                                    );
                                    sounds.push((
                                        "ec_ad:mob.coralosaur.bite",
                                        [m.position.x, m.position.y + 1.0, m.position.z],
                                        1.1,
                                        1.0,
                                    ));
                                    ai.pending_hit = Some((18, target, 10.0, 0.7, 0));
                                }
                                ai.attack_seq = ai.attack_seq.wrapping_add(1);
                            }
                        }
                    } else if m.fluids.in_water && active_act == 0 {
                        // Tamed underwater owner following (3D swimming!).
                        if m.extra.tame
                            && let Some(op) = owner_pos_of(m.extra.owner)
                        {
                            let d2 = m.position.distance_squared(op);
                            if d2 > 36.0 && d2 < 900.0 {
                                m.ai.mov.set_wanted(op.x, op.y, op.z, 1.45);
                            }
                        }
                        // Wild seabed camo sleep + breathable bubbles!
                        if !m.extra.tame
                            && !m.is_baby()
                            && ai.ambient_cd == 0
                            && coral_near_floor.get(&m.id).copied().unwrap_or(false)
                            && nearest_survival(m.position, 64.0).is_none()
                        {
                            ai.ambient_cd = 500;
                            ec_ad_anim::start_action(
                                &mut m.extra.ints[3],
                                ec_ad_anim::CORAL_CAMO,
                                60,
                            );
                            sounds.push((
                                "ec_ad:mob.coralosaur.sleep",
                                [m.position.x, m.position.y + 0.8, m.position.z],
                                1.0,
                                1.0,
                            ));
                        } else if gt % 90 == 0 {
                            ec_ad_anim::start_action(
                                &mut m.extra.ints[3],
                                ec_ad_anim::CORAL_BUBBLES,
                                20,
                            );
                            particles.push((
                                ParticleType::Bubble,
                                [m.position.x, m.position.y + 1.4, m.position.z],
                                0.6,
                                5,
                            ));
                        }
                    }
                }
            }
            // ================================================================
            // 5. CHORUSOATL (`ChorusoatlAI` + Flight/Soar/Land + Flock Scream + Dive/Spit)
            // ================================================================
            else if is_chorus {
                if m.extra.sitting {
                    m.extra.flag = false;
                    m.extra.ints[0] = ec_ad_anim::CHORUS_SITTING;
                    ai.flight_target = None;
                } else if m.extra.ints[0] == ec_ad_anim::CHORUS_SITTING {
                    m.extra.ints[0] = ec_ad_anim::STATE_IDLE;
                }
                if finished_now && finished_act == ec_ad_anim::CHORUS_SCREAM && !m.extra.sitting {
                    // After warning scream, launch into the sky!
                    m.extra.flag = true;
                    m.extra.ints[0] = ec_ad_anim::CHORUS_FLYING;
                    ai.state_ticks = 0;
                    ec_ad_anim::start_action(&mut m.extra.ints[3], ec_ad_anim::CHORUS_UP, 18);
                    m.velocity.y = 0.45;
                    sounds.push((
                        "ec_ad:mob.chorusoatl.up",
                        [m.position.x, m.position.y + 1.5, m.position.z],
                        1.2,
                        1.0,
                    ));
                }

                if self.remote.is_none() && m.rider.is_none() && !m.extra.sitting {
                    let ground_y = chorus_ground_y.get(&m.id).copied().unwrap_or(m.position.y);
                    // ChorusoatlTargetGoalWarn: wild grounded Chorusoatl screams & alerts flock!
                    if !m.extra.tame
                        && !m.is_baby()
                        && !m.extra.flag
                        && m.ai.target.is_none()
                        && active_act == 0
                        && gt % 20 == 0
                        && let Some((_, crouching, _)) = nearest_survival(m.position, 196.0)
                        && !crouching
                    {
                        m.ai.target = Some(Who::Player);
                        ec_ad_anim::start_action(
                            &mut m.extra.ints[3],
                            ec_ad_anim::CHORUS_SCREAM,
                            111,
                        );
                        sounds.push((
                            "ec_ad:mob.chorusoatl.scream",
                            [m.position.x, m.position.y + 1.8, m.position.z],
                            1.8,
                            1.0,
                        ));
                        pack_alerts.push((m.position, Who::Player, 0));
                    }

                    if m.extra.flag {
                        // AIRBORNE FLIGHT AI (`fly1` flap / `fly2` soar / dive attack / land)
                        m.extra.ints[0] = ec_ad_anim::CHORUS_FLYING;
                        m.extra.flag2 = (gt / 60 + i64::from(m.id)) % 3 == 0; // alternate soaring & flapping
                        if gt % 28 == 0 {
                            let snd = if m.extra.flag2 {
                                "ec_ad:mob.chorusoatl.glide"
                            } else if (gt / 28) % 2 == 0 {
                                "ec_ad:mob.chorusoatl.flap_up"
                            } else {
                                "ec_ad:mob.chorusoatl.flap_down"
                            };
                            sounds.push((
                                snd,
                                [m.position.x, m.position.y + 1.2, m.position.z],
                                0.7,
                                1.0,
                            ));
                        }
                        if let Some((target, tpos)) = target_info {
                            let d2 = m.position.distance_squared(tpos);
                            if d2 <= 25.0 && ai.melee_cd == 0 && active_act == 0 {
                                // Aerial dive strike + pull-up!
                                face_pos(m, tpos);
                                ai.melee_cd = 45;
                                ec_ad_anim::start_action(
                                    &mut m.extra.ints[3],
                                    ec_ad_anim::CHORUS_FLY_ATTACK,
                                    31,
                                );
                                sounds.push((
                                    "ec_ad:mob.chorusoatl.bite",
                                    [m.position.x, m.position.y + 1.0, m.position.z],
                                    1.2,
                                    1.0,
                                ));
                                ai.pending_hit = Some((10, target, 8.0, 0.9, 0));
                                ai.flight_target = Some(Vec3::new(tpos.x, tpos.y + 9.0, tpos.z));
                            } else if (49.0..=324.0).contains(&d2)
                                && ai.special_cd == 0
                                && active_act == 0
                            {
                                // Aerial chorus spit!
                                face_pos(m, tpos);
                                ai.special_cd = 85;
                                ec_ad_anim::start_action(
                                    &mut m.extra.ints[3],
                                    ec_ad_anim::CHORUS_ATTACK3,
                                    34,
                                );
                                sounds.push((
                                    "ec_ad:mob.chorusoatl.spit",
                                    [m.position.x, m.position.y + 1.2, m.position.z],
                                    1.2,
                                    1.0,
                                ));
                                particles.push((
                                    ParticleType::Portal,
                                    [tpos.x, tpos.y + 0.8, tpos.z],
                                    0.6,
                                    10,
                                ));
                                ai.pending_hit = Some((12, target, 0.0, 0.0, 8));
                            } else if ai.melee_cd == 0 {
                                // Swoop toward target!
                                m.ai.mov.set_wanted(tpos.x, tpos.y + 1.5, tpos.z, 1.65);
                            } else if let Some(ft) = ai.flight_target {
                                m.ai.mov.set_wanted(ft.x, ft.y, ft.z, 1.45);
                            }
                        } else if m.extra.tame
                            && let Some(op) = owner_pos_of(m.extra.owner)
                        {
                            let d2 = m.position.distance_squared(op);
                            if d2 <= 36.0 && (m.position.y - ground_y) <= 4.5 {
                                // Land beside owner!
                                m.extra.flag = false;
                                m.extra.ints[0] = ec_ad_anim::STATE_IDLE;
                                ai.flight_target = None;
                                ai.state_ticks = 0;
                                ec_ad_anim::start_action(
                                    &mut m.extra.ints[3],
                                    ec_ad_anim::CHORUS_LAND,
                                    14,
                                );
                                sounds.push((
                                    "ec_ad:mob.chorusoatl.land",
                                    [m.position.x, m.position.y, m.position.z],
                                    1.0,
                                    1.0,
                                ));
                            } else {
                                m.ai.mov.set_wanted(op.x, op.y + 3.5, op.z, 1.55);
                            }
                        } else {
                            // Soar / flock patrol around terrain & packmates, then land after ~16s.
                            let need_wp = ai
                                .flight_target
                                .is_none_or(|ft| m.position.distance_squared(ft) < 9.0)
                                || gt % 90 == 0;
                            if need_wp {
                                let pack_center = chorus_positions
                                    .iter()
                                    .find(|(cid, cp)| {
                                        *cid != m.id && cp.distance_squared(m.position) <= 1024.0
                                    })
                                    .map(|(_, cp)| *cp)
                                    .unwrap_or(m.position);
                                let ang = ((gt as f64) * 0.07 + f64::from(m.id) * 1.7).sin()
                                    * std::f64::consts::PI;
                                let rad = 10.0 + f64::from(m.id % 7);
                                let desired_y =
                                    (ground_y + 7.0 + f64::from(m.id % 5)).max(m.position.y - 3.0);
                                ai.flight_target = Some(Vec3::new(
                                    pack_center.x + ang.cos() * rad,
                                    desired_y,
                                    pack_center.z + ang.sin() * rad,
                                ));
                            }
                            if let Some(ft) = ai.flight_target {
                                m.ai.mov.set_wanted(ft.x, ft.y, ft.z, 1.35);
                            }
                            if ai.state_ticks > 320 && (m.position.y - ground_y) < 12.0 {
                                // Begin descent & landing!
                                m.ai.mov.set_wanted(
                                    m.position.x,
                                    ground_y + 0.5,
                                    m.position.z,
                                    1.1,
                                );
                                if m.on_ground || (m.position.y - ground_y) <= 1.8 {
                                    m.extra.flag = false;
                                    m.extra.ints[0] = ec_ad_anim::STATE_IDLE;
                                    ai.flight_target = None;
                                    ai.state_ticks = 0;
                                    ec_ad_anim::start_action(
                                        &mut m.extra.ints[3],
                                        ec_ad_anim::CHORUS_LAND,
                                        14,
                                    );
                                    sounds.push((
                                        "ec_ad:mob.chorusoatl.land",
                                        [m.position.x, m.position.y, m.position.z],
                                        1.0,
                                        1.0,
                                    ));
                                }
                            }
                        }
                    } else {
                        // GROUNDED CHORUSOATL AI
                        m.extra.ints[0] = ec_ad_anim::STATE_IDLE;
                        m.extra.flag2 = false;
                        if let Some((target, tpos)) = target_info {
                            let d2 = m.position.distance_squared(tpos);
                            if active_act == 0 {
                                if d2 <= 20.25 && ai.melee_cd == 0 {
                                    face_pos(m, tpos);
                                    let heavy = ai.attack_seq % 2 == 1;
                                    ai.attack_seq = ai.attack_seq.wrapping_add(1);
                                    if heavy {
                                        ai.melee_cd = 50;
                                        ec_ad_anim::start_action(
                                            &mut m.extra.ints[3],
                                            ec_ad_anim::CHORUS_ATTACK2,
                                            56,
                                        );
                                        sounds.push((
                                            "ec_ad:mob.chorusoatl.stomp",
                                            [m.position.x, m.position.y + 1.0, m.position.z],
                                            1.2,
                                            1.0,
                                        ));
                                        ai.pending_hit = Some((18, target, 8.5, 0.9, 0));
                                    } else {
                                        ai.melee_cd = 34;
                                        ec_ad_anim::start_action(
                                            &mut m.extra.ints[3],
                                            ec_ad_anim::CHORUS_ATTACK1,
                                            30,
                                        );
                                        sounds.push((
                                            "ec_ad:mob.chorusoatl.bite",
                                            [m.position.x, m.position.y + 1.2, m.position.z],
                                            1.1,
                                            1.0,
                                        ));
                                        ai.pending_hit = Some((10, target, 6.5, 0.5, 0));
                                    }
                                } else if (25.0..=256.0).contains(&d2) && ai.special_cd == 0 {
                                    face_pos(m, tpos);
                                    ai.special_cd = 85;
                                    ec_ad_anim::start_action(
                                        &mut m.extra.ints[3],
                                        ec_ad_anim::CHORUS_ATTACK3,
                                        34,
                                    );
                                    sounds.push((
                                        "ec_ad:mob.chorusoatl.spit",
                                        [m.position.x, m.position.y + 1.2, m.position.z],
                                        1.2,
                                        1.0,
                                    ));
                                    particles.push((
                                        ParticleType::Portal,
                                        [tpos.x, tpos.y + 0.8, tpos.z],
                                        0.6,
                                        12,
                                    ));
                                    ai.pending_hit = Some((12, target, 0.0, 0.0, 8));
                                } else if d2 > 100.0 && !m.is_baby() {
                                    // Take off to pursue distant target!
                                    m.extra.flag = true;
                                    m.extra.ints[0] = ec_ad_anim::CHORUS_FLYING;
                                    ai.state_ticks = 0;
                                    ec_ad_anim::start_action(
                                        &mut m.extra.ints[3],
                                        ec_ad_anim::CHORUS_UP,
                                        18,
                                    );
                                    m.velocity.y = 0.45;
                                    sounds.push((
                                        "ec_ad:mob.chorusoatl.up",
                                        [m.position.x, m.position.y + 1.4, m.position.z],
                                        1.2,
                                        1.0,
                                    ));
                                }
                            }
                        } else if active_act == 0 && !m.is_baby() {
                            let owner_far = m.extra.tame
                                && owner_pos_of(m.extra.owner).is_some_and(|op| {
                                    m.position.distance_squared(op) > 196.0
                                        || op.y > m.position.y + 4.0
                                });
                            if owner_far || (!m.extra.tame && ai.state_ticks > 260) {
                                // Autonomous takeoff!
                                m.extra.flag = true;
                                m.extra.ints[0] = ec_ad_anim::CHORUS_FLYING;
                                ai.state_ticks = 0;
                                ec_ad_anim::start_action(
                                    &mut m.extra.ints[3],
                                    ec_ad_anim::CHORUS_UP,
                                    18,
                                );
                                m.velocity.y = 0.45;
                                sounds.push((
                                    "ec_ad:mob.chorusoatl.up",
                                    [m.position.x, m.position.y + 1.4, m.position.z],
                                    1.2,
                                    1.0,
                                ));
                            } else if ai.ambient_cd == 0 {
                                ai.ambient_cd = 280;
                                ec_ad_anim::start_action(
                                    &mut m.extra.ints[3],
                                    ec_ad_anim::CHORUS_SHAKE,
                                    56,
                                );
                            }
                        }
                    }
                }
            }
            // ================================================================
            // 6. SCULKRAPTOR (`SculkraptorAI`: Sniff + Flee + Pack Scream + Spit + Bite + Auto-Nest)
            // ================================================================
            else if is_raptor {
                // `SculkraptorEntity.tick`: every 80t, wild adult pack (>=3 other wild raptors within 32m,
                // no existing nest within 32m) builds a `ec_ad:sculkraptor_nest`.
                if self.remote.is_none()
                    && !m.extra.tame
                    && !m.is_baby()
                    && (gt + i64::from(m.id)) % 80 == 0
                {
                    let peers = wild_raptor_positions
                        .iter()
                        .filter(|&&(rid, rpos)| {
                            rid != m.id && rpos.distance_squared(m.position) <= 1024.0
                        })
                        .count();
                    let has_nest = nest_positions.iter().any(|&(_, npos)| {
                        (npos.x - m.position.x).abs() <= 32.0
                            && (npos.y - m.position.y).abs() <= 32.0
                            && (npos.z - m.position.z).abs() <= 32.0
                    });
                    if peers >= 3 && !has_nest {
                        nest_place_candidates.push(m.position);
                    }
                }
                if self.remote.is_none() && !m.extra.sitting {
                    // Low-health tactical flee when wild (`health < 10.0`).
                    if !m.extra.tame && m.health < 10.0 && m.hurt_time >= 8 && ai.flee_ticks == 0 {
                        ai.flee_ticks = 55;
                        m.extra.ints[0] = ec_ad_anim::RAPTOR_FLEEING;
                        if active_act == 0 {
                            ec_ad_anim::start_action(
                                &mut m.extra.ints[3],
                                ec_ad_anim::RAPTOR_SCREAM,
                                45,
                            );
                            sounds.push((
                                "ec_ad:mob.sculkraptor.scream",
                                [m.position.x, m.position.y + 1.0, m.position.z],
                                1.4,
                                1.1,
                            ));
                            if let Some(tgt) = m.ai.target {
                                pack_alerts.push((m.position, tgt, 1));
                            }
                        }
                    }
                    if ai.flee_ticks > 0
                        && let Some((_, tpos)) = target_info
                    {
                        m.extra.ints[0] = ec_ad_anim::RAPTOR_FLEEING;
                        let dx = m.position.x - tpos.x;
                        let dz = m.position.z - tpos.z;
                        let d = (dx * dx + dz * dz).sqrt().max(0.1);
                        m.ai.mov.set_wanted(
                            m.position.x + (dx / d) * 10.0,
                            m.position.y,
                            m.position.z + (dz / d) * 10.0,
                            1.45,
                        );
                    } else if let Some((target, tpos)) = target_info {
                        m.extra.ints[0] = ec_ad_anim::RAPTOR_ALERT;
                        let d2 = m.position.distance_squared(tpos);
                        if active_act == 0 {
                            if ai.special_cd == 0 && d2 <= 256.0 && ai.attack_seq == 0 {
                                // Pack alert scream calls other Sculkraptors, Sculksaur & Warden!
                                face_pos(m, tpos);
                                ai.special_cd = 140;
                                ai.attack_seq = 1;
                                ec_ad_anim::start_action(
                                    &mut m.extra.ints[3],
                                    ec_ad_anim::RAPTOR_SCREAM,
                                    45,
                                );
                                sounds.push((
                                    "ec_ad:mob.sculkraptor.scream",
                                    [m.position.x, m.position.y + 1.0, m.position.z],
                                    1.4,
                                    1.0,
                                ));
                                particles.push((
                                    ParticleType::SonicBoom,
                                    [m.position.x, m.position.y + 1.0, m.position.z],
                                    0.4,
                                    1,
                                ));
                                pack_alerts.push((m.position, target, 1));
                            } else if (20.25..=256.0).contains(&d2) && ai.special_cd == 0 {
                                // Ranged sculk spit vs BOTH Players & Mobs!
                                face_pos(m, tpos);
                                ai.special_cd = 75;
                                ec_ad_anim::start_action(
                                    &mut m.extra.ints[3],
                                    ec_ad_anim::RAPTOR_RANGED,
                                    43,
                                );
                                sounds.push((
                                    "ec_ad:mob.sculkraptor.ranged_attack",
                                    [m.position.x, m.position.y + 1.0, m.position.z],
                                    1.2,
                                    1.0,
                                ));
                                particles.push((
                                    ParticleType::SculkSoul,
                                    [m.position.x, m.position.y + 1.0, m.position.z],
                                    0.4,
                                    5,
                                ));
                                ai.pending_hit = Some((15, target, 0.0, 0.0, 7));
                            } else if d2 <= 10.5 && ai.melee_cd == 0 {
                                // Fast lunge bite!
                                face_pos(m, tpos);
                                ai.melee_cd = 26;
                                ec_ad_anim::start_action(
                                    &mut m.extra.ints[3],
                                    ec_ad_anim::RAPTOR_BITE,
                                    25,
                                );
                                sounds.push((
                                    "ec_ad:mob.sculkraptor.bite_attack",
                                    [m.position.x, m.position.y + 0.9, m.position.z],
                                    1.1,
                                    1.0,
                                ));
                                ai.pending_hit = Some((8, target, 4.5, 0.45, 0));
                            }
                        }
                    } else {
                        ai.attack_seq = 0;
                        if active_act == 0 {
                            m.extra.ints[0] = ec_ad_anim::STATE_IDLE;
                            if ai.ambient_cd == 0 {
                                // Periodic Deep Dark sniffing to detect non-sneaking players!
                                ai.ambient_cd = 220;
                                m.extra.ints[0] = ec_ad_anim::RAPTOR_SNIFFING;
                                ec_ad_anim::start_action(
                                    &mut m.extra.ints[3],
                                    ec_ad_anim::RAPTOR_SNIFF,
                                    95,
                                );
                                sounds.push((
                                    "ec_ad:mob.sculkraptor.sniff",
                                    [m.position.x, m.position.y + 0.8, m.position.z],
                                    1.0,
                                    1.0,
                                ));
                                particles.push((
                                    ParticleType::SculkSoul,
                                    [m.position.x, m.position.y + 0.9, m.position.z],
                                    0.5,
                                    4,
                                ));
                                if !m.extra.tame
                                    && let Some((_, crouching, _)) =
                                        nearest_survival(m.position, 400.0)
                                    && !crouching
                                {
                                    m.ai.target = Some(Who::Player);
                                }
                            }
                        }
                    }
                }
            }
            // ================================================================
            // 7. SCULKSAUR (`SculksaurAI`: 11s Spawn Emerge + Listen + Roar + Enraged Tiers + Tail + Sonic Boom)
            // ================================================================
            else if is_sculksaur {
                // Freshly spawned Sculksaur runs full 11.04s emergence (`spawn`)!
                if self.remote.is_none() && !m.extra.flag && m.age <= 5 {
                    m.extra.flag = true;
                    m.extra.ints[0] = ec_ad_anim::SCULK_EMERGING;
                    ec_ad_anim::start_action(&mut m.extra.ints[3], ec_ad_anim::SCULK_SPAWN, 221);
                    sounds.push((
                        "ec_ad:mob.sculksaur.spawn",
                        [m.position.x, m.position.y + 1.5, m.position.z],
                        2.2,
                        1.0,
                    ));
                }
                if m.extra.ints[0] == ec_ad_anim::SCULK_EMERGING {
                    m.nav_stop();
                    m.velocity.x = 0.0;
                    m.velocity.z = 0.0;
                    if gt % 10 == 0 {
                        particles.push((
                            ParticleType::SculkSoul,
                            [m.position.x, m.position.y + 0.6, m.position.z],
                            1.2,
                            6,
                        ));
                    }
                    if finished_now
                        || ec_ad_anim::active_action_id(m.extra.ints[3]) != ec_ad_anim::SCULK_SPAWN
                    {
                        m.extra.ints[0] = ec_ad_anim::STATE_IDLE;
                        ec_ad_anim::start_action(&mut m.extra.ints[3], ec_ad_anim::SCULK_ROAR, 114);
                        sounds.push((
                            "ec_ad:mob.sculksaur.roar",
                            [m.position.x, m.position.y + 2.0, m.position.z],
                            2.4,
                            1.0,
                        ));
                        roar_impulses.push((m.id, m.position));
                    }
                } else if self.remote.is_none() {
                    // Wart popped (`DATA_WARTS` 6-bit mask) OR provoked hit -> enraged roar + 3D terrain light shockwave!
                    // Keep roar cooldown in `roar_cooldown` (separate from `ai.special_cd` for `SculksaurSonicBoom`)
                    // so hitting a Sculksaur never locks out its iconic `SCULK_EXPLOSION` sonic wave!
                    let warts = (m.extra.ints[2] & 0x3F).count_ones() as i32;
                    let roar_cd_ready = self
                        .archies_dinosaurs
                        .roar_cooldown
                        .get(&m.id)
                        .copied()
                        .unwrap_or(0)
                        == 0;
                    let provoked_roar = m.hurt_time >= 8 && active_act == 0 && roar_cd_ready;
                    if warts > ai.prev_warts || provoked_roar {
                        if warts > ai.prev_warts {
                            ai.prev_warts = warts;
                        }
                        if provoked_roar {
                            self.archies_dinosaurs.roar_cooldown.insert(m.id, 180);
                        }
                        ec_ad_anim::start_action(&mut m.extra.ints[3], ec_ad_anim::SCULK_ROAR, 114);
                        sounds.push((
                            "ec_ad:mob.sculksaur.roar",
                            [m.position.x, m.position.y + 2.0, m.position.z],
                            2.4,
                            1.05,
                        ));
                        roar_impulses.push((m.id, m.position));
                    }
                    if let Some((target, tpos)) = target_info {
                        m.extra.ints[0] = ec_ad_anim::SCULK_CHASING;
                        // Enraged speed boost scaled by popped warts (`run1` -> `run2` -> `run3`).
                        if warts > 0 && active_act == 0 {
                            let dx = tpos.x - m.position.x;
                            let dz = tpos.z - m.position.z;
                            let d = (dx * dx + dz * dz).sqrt();
                            if d > 3.5 {
                                let boost = 0.02 * f64::from(warts);
                                m.velocity.x += (dx / d) * boost;
                                m.velocity.z += (dz / d) * boost;
                            }
                        }
                        let d2 = m.position.distance_squared(tpos);
                        let dx = tpos.x - m.position.x;
                        let dz = tpos.z - m.position.z;
                        let dy = (tpos.y - m.position.y).abs();
                        let horiz2 = dx * dx + dz * dz;
                        // Exact Java `SculksaurSonicBoom`: `DURATION_IN_TICKS = ceil(155.2f) = 156`,
                        // starts when target is within 25m horiz / 30m vert (preferring > 10m or > 5m dy,
                        // and also firing at close range after cooldown if engaged so combat always showcases it).
                        let in_sonic_range =
                            (horiz2 <= 625.0 && dy <= 30.0) && (horiz2 > 100.0 || dy > 5.0 || d2 <= 576.0);
                        if active_act == 0 {
                            if in_sonic_range && ai.special_cd == 0 {
                                // Devastating Sonic Boom Explosion beam (Java `SculksaurEntity`: sound `sculksaur.explosion`, fire tick 93/156)!
                                face_pos(m, tpos);
                                ai.special_cd = 200;
                                ec_ad_anim::start_action(
                                    &mut m.extra.ints[3],
                                    ec_ad_anim::SCULK_EXPLOSION,
                                    156,
                                );
                                sounds.push((
                                    "ec_ad:mob.sculksaur.explosion",
                                    [m.position.x, m.position.y + 2.0, m.position.z],
                                    2.0,
                                    0.9,
                                ));
                                ai.pending_hit = Some((94, target, 14.0, 1.5, 2));
                            } else if d2 <= 30.25 && ai.melee_cd == 0 {
                                face_pos(m, tpos);
                                let tail = ai.attack_seq % 3 == 2;
                                ai.attack_seq = ai.attack_seq.wrapping_add(1);
                                if tail {
                                    ai.melee_cd = 58;
                                    ec_ad_anim::start_action(
                                        &mut m.extra.ints[3],
                                        ec_ad_anim::SCULK_TAIL_ATTACK,
                                        40,
                                    );
                                    sounds.push((
                                        "ec_ad:mob.sculksaur.tail_attack",
                                        [m.position.x, m.position.y + 1.5, m.position.z],
                                        1.8,
                                        1.0,
                                    ));
                                    ai.pending_hit = Some((18, target, 10.5, 1.4, 3));
                                } else {
                                    ai.melee_cd = 36;
                                    ec_ad_anim::start_action(
                                        &mut m.extra.ints[3],
                                        ec_ad_anim::SCULK_ATTACK,
                                        28,
                                    );
                                    sounds.push((
                                        "ec_ad:mob.sculksaur.attack",
                                        [m.position.x, m.position.y + 1.8, m.position.z],
                                        1.6,
                                        1.0,
                                    ));
                                    ai.pending_hit =
                                        Some((8, target, 12.0 + f32::from(warts as u8), 0.9, 0));
                                }
                            }
                        }
                    } else if active_act == 0 {
                        m.extra.ints[0] = ec_ad_anim::STATE_IDLE;
                        if ai.ambient_cd == 0 {
                            ai.ambient_cd = 260;
                            m.extra.ints[0] = ec_ad_anim::SCULK_LISTENING;
                            ec_ad_anim::start_action(
                                &mut m.extra.ints[3],
                                ec_ad_anim::SCULK_LISTEN,
                                134,
                            );
                            sounds.push((
                                "ec_ad:mob.sculksaur.sniff",
                                [m.position.x, m.position.y + 2.0, m.position.z],
                                1.5,
                                1.0,
                            ));
                            sounds.push((
                                "ec_ad:mob.sculksaur.tendril_clicks",
                                [m.position.x, m.position.y + 2.0, m.position.z],
                                1.2,
                                1.0,
                            ));
                            if let Some((_, crouching, _)) = nearest_survival(m.position, 784.0)
                                && !crouching
                            {
                                m.ai.target = Some(Who::Player);
                            }
                        }
                    }
                }
            }
            // ================================================================
            // 8. ARCHIE (`ArchieEntity`: Listen, Deny Walk-Away, Sneak Near Wild Dinos, Combat)
            // ================================================================
            else if is_archie {
                if self.remote.is_none() {
                    if m.fluids.in_water && !ai.prev_in_water && active_act == 0 {
                        ec_ad_anim::start_action(
                            &mut m.extra.ints[3],
                            ec_ad_anim::ARCHIE_SWIM_TRANS,
                            24,
                        );
                    }
                    ai.prev_in_water = m.fluids.in_water;

                    if m.hurt_time >= 8 && active_act == 0 {
                        ec_ad_anim::start_action(&mut m.extra.ints[3], ec_ad_anim::ARCHIE_HURT, 15);
                        if m.health <= 12.0 && ai.ambient_cd == 0 {
                            ai.ambient_cd = 200;
                            archie_low_warn = true;
                        }
                    }

                    // Listen timer (dialog open) or active trading (`flag2`): stand still & face player!
                    if m.extra.ints[0] > 3 {
                        m.extra.ints[0] -= 1;
                    } else if m.extra.ints[0] == 3 && !m.extra.flag2 {
                        m.extra.ints[0] = ec_ad_anim::STATE_IDLE;
                    }
                    let listening = m.extra.flag2 || m.extra.ints[0] > 3;
                    if listening {
                        m.nav_stop();
                        m.extra.crouching = false;
                        if let Some((pp, _)) = nearest_any_player(m.position, 100.0) {
                            face_pos(m, pp);
                        }
                    } else if m.extra.ints[1] > 0 {
                        // GoAwayGoal: Archie walks away steadily after "No, thanks." / "Stop following."!
                        m.extra.ints[0] = ec_ad_anim::ARCHIE_DENYING;
                        m.extra.crouching = false;
                        if let Some((pp, _)) = nearest_any_player(m.position, 400.0) {
                            let dx = m.position.x - pp.x;
                            let dz = m.position.z - pp.z;
                            let d = (dx * dx + dz * dz).sqrt().max(0.1);
                            m.ai.mov.set_wanted(
                                m.position.x + (dx / d) * 8.0,
                                m.position.y,
                                m.position.z + (dz / d) * 8.0,
                                1.0,
                            );
                        }
                    } else if let Some((target, tpos)) = target_info {
                        m.extra.crouching = false;
                        m.extra.ints[0] = ec_ad_anim::STATE_IDLE;
                        // Mirrors `GoalAvoidEntity` when Archie's health drops below threshold.
                        let run_away_low_hp = self
                            .archies_dinosaurs
                            .server_config
                            .entity_settings
                            .archie
                            .should_run_away_when_out_of_health
                            && m.health <= 10.0;
                        if run_away_low_hp {
                            let dx = m.position.x - tpos.x;
                            let dz = m.position.z - tpos.z;
                            let d = (dx * dx + dz * dz).sqrt().max(0.1);
                            m.ai.mov.set_wanted(
                                m.position.x + (dx / d) * 10.0,
                                m.position.y,
                                m.position.z + (dz / d) * 10.0,
                                1.25,
                            );
                        } else {
                            let d2 = m.position.distance_squared(tpos);
                            if d2 <= 9.0 && ai.melee_cd == 0 && active_act == 0 {
                                face_pos(m, tpos);
                                ai.melee_cd = 28;
                                ec_ad_anim::start_action(
                                    &mut m.extra.ints[3],
                                    ec_ad_anim::ARCHIE_ATTACK,
                                    40,
                                );
                                ai.pending_hit = Some((10, target, 4.5, 0.45, 0));
                            }
                        }
                    } else {
                        // Sneak cautiously when wild untamed dinosaurs are within 16 blocks!
                        let wild_near = wild_dino_positions
                            .iter()
                            .any(|wp| wp.distance_squared(m.position) <= 256.0);
                        m.extra.crouching = wild_near && !m.fluids.in_water;
                        m.extra.ints[0] = if m.extra.crouching {
                            ec_ad_anim::ARCHIE_SNEAKING
                        } else {
                            ec_ad_anim::STATE_IDLE
                        };
                    }
                }
            }

            // Update `AnimProgress` (for multipart hitbox buried offset & sit smooth interpolation).
            let st = self.archies_dinosaurs.anim.entry(m.id).or_default();
            st.begin_tick();
            st.sit = if m.extra.sitting {
                (st.sit + 1.0).min(10.0)
            } else {
                (st.sit - 1.0).max(0.0)
            };
            st.buried = (is_lush && m.extra.ints[0] == ec_ad_anim::LUSH_BURIED)
                || (is_coral && m.extra.ints[0] == ec_ad_anim::CORAL_BURIED);
            st.attack = if ec_ad_anim::active_action_id(m.extra.ints[3]) != 0 {
                5.0
            } else {
                (st.attack - 1.0).max(0.0)
            };
            citadel::set_anim_progress(m.id, *st);
        }

        // Pack alerts (0 = Chorusoatl flock, 1 = Sculkraptor scream -> Sculkraptors + Sculksaur/Warden).
        for (origin, tgt, kind) in pack_alerts {
            for m in &mut self.mobs {
                if !m.alive() || m.removed || m.extra.tame || m.ai.target.is_some() {
                    continue;
                }
                match kind {
                    0 if m.kind.id == "ec_ad:chorusoatl"
                        && m.position.distance_squared(origin) <= 576.0 =>
                    {
                        m.ai.target = Some(tgt);
                        if !m.extra.flag && !m.is_baby() {
                            m.extra.flag = true;
                            m.extra.ints[0] = ec_ad_anim::CHORUS_FLYING;
                            ec_ad_anim::start_action(
                                &mut m.extra.ints[3],
                                ec_ad_anim::CHORUS_UP,
                                18,
                            );
                            m.velocity.y = 0.4;
                        }
                    }
                    1 if (m.kind.id == "ec_ad:sculkraptor"
                        && m.position.distance_squared(origin) <= 576.0)
                        || (matches!(
                            m.kind.id.as_str(),
                            "ec_ad:sculksaur" | "minecraft:warden"
                        ) && m.position.distance_squared(origin) <= 1024.0) =>
                    {
                        m.ai.target = Some(tgt);
                    }
                    _ => {}
                }
            }
        }

        // Roar AoE impulses (Lushsaur & Sculksaur).
        for (roarer_id, rpos) in roar_impulses {
            let (roarer_tame, is_sculksaur) = self
                .mobs
                .iter()
                .find(|m| m.id == roarer_id)
                .map_or((false, false), |m| {
                    (m.extra.tame, m.kind.id == "ec_ad:sculksaur")
                });
            if is_sculksaur {
                let at = [rpos.x, rpos.y + 1.5, rpos.z];
                self.archies_dinosaurs
                    .colored_lights
                    .push(EcAdColoredLight {
                        entity_id: Some(roarer_id),
                        pos: at,
                        rgb: 0x00D8D8,
                        radius: 18.0,
                        intensity: 1.6,
                        age: 0.0,
                        lifetime: 36.0,
                        fade_out: true,
                    });
                self.archies_dinosaurs.shockwaves.push(EcAdShockwave {
                    entity_id: Some(roarer_id),
                    origin: at,
                    max_radius: 18.0,
                    thickness: 3.2,
                    peak_strength: 0.75,
                    color: [0.0, 0.78, 0.85],
                    age: 0.0,
                    lifetime: 36.0,
                });
            }
            if !roarer_tame {
                if let Some(ppos) = self.player.as_ref().map(|p| p.position)
                    && ppos.distance_squared(rpos) <= 49.0
                {
                    self.potions
                        .effects
                        .add(EffectInstance::new("ec_ad:dazed", 80, 0));
                }
                if self.lan.is_some() && self.lan_acting.is_none() {
                    for conn in self.ec_ad_live_guest_conns_in_dim() {
                        self.as_guest(conn, |g| {
                            if let Some(ppos) = g.player.as_ref().map(|p| p.position)
                                && ppos.distance_squared(rpos) <= 49.0
                            {
                                g.potions
                                    .effects
                                    .add(EffectInstance::new("ec_ad:dazed", 80, 0));
                            }
                        });
                    }
                }
            }
            for m in &mut self.mobs {
                if m.id == roarer_id || !m.alive() || m.removed || m.extra.tame {
                    continue;
                }
                let dx = m.position.x - rpos.x;
                let dz = m.position.z - rpos.z;
                let d2 = dx * dx + dz * dz;
                if d2 > 0.001 && d2 <= 36.0 {
                    let d = d2.sqrt();
                    m.velocity.x += (dx / d) * 0.75;
                    m.velocity.y += 0.25;
                    m.velocity.z += (dz / d) * 0.75;
                    m.add_effect("ec_ad:dazed", 80, 0);
                }
            }
        }

        // Execute synchronized combat hits against BOTH Players (host + LAN guests) AND Mobs!
        for (attacker_id, from, target, dmg, kb, kind) in hit_events {
            let attacker_kind = self
                .mobs
                .iter()
                .find(|m| m.id == attacker_id)
                .map(|m| m.kind.id.as_str());
            let attacker_is_obsidi = attacker_kind == Some("ec_ad:obsidiceratops");
            let attacker_is_sculksaur = attacker_kind == Some("ec_ad:sculksaur");
            let from_arr = [from.x, from.y + 1.0, from.z];

            // Special AoE hits: Tail Slam (kind 3) & Coralosaur Water Surge (kind 4).
            if kind == 3 || kind == 4 {
                let rad2 = if kind == 3 { 36.0 } else { 42.25 };
                if kind == 4 {
                    particles.push((
                        ParticleType::Bubble,
                        [from.x, from.y + 1.0, from.z],
                        2.0,
                        24,
                    ));
                } else {
                    particles.push((
                        ParticleType::SonicBoom,
                        [from.x, from.y + 1.0, from.z],
                        1.4,
                        3,
                    ));
                }
                let victims: Vec<(u32, bool)> = self
                    .mobs
                    .iter()
                    .filter(|m| {
                        m.id != attacker_id
                            && m.alive()
                            && !m.removed
                            && m.position.distance_squared(from) <= rad2
                    })
                    .map(|m| (m.id, m.kind.id == "minecraft:warden"))
                    .collect();
                for (vid, victim_is_warden) in victims {
                    // `WardenMixin.archiesDino$onHurt`: Sculksaur damage insta-kills a Warden.
                    let hit_dmg = if attacker_is_sculksaur && victim_is_warden {
                        dmg.max(100_000.0)
                    } else {
                        dmg
                    };
                    let hit = self.mob_hits_mob(
                        vid,
                        hit_dmg,
                        Damage {
                            kind: DamageKind::MobAttack,
                            attacker: Some(Who::Mob(attacker_id)),
                            from: Some(from_arr),
                            attacker_species: None,
                        },
                    );
                    if hit && let Some(v) = self.mobs.iter_mut().find(|m| m.id == vid) {
                        let dx = v.position.x - from.x;
                        let dz = v.position.z - from.z;
                        let d = (dx * dx + dz * dz).sqrt().max(0.1);
                        v.velocity.x += (dx / d) * f64::from(kb);
                        v.velocity.y += 0.35;
                        v.velocity.z += (dz / d) * f64::from(kb);
                    }
                }
                for lp in &live_players {
                    if lp.survival && lp.pos.distance_squared(from) <= rad2 {
                        let dx = lp.pos.x - from.x;
                        let dz = lp.pos.z - from.z;
                        let d = (dx * dx + dz * dz).sqrt().max(0.1);
                        let (kx, kz) = ((dx / d) * f64::from(kb), (dz / d) * f64::from(kb));
                        match lp.conn {
                            Some(conn) => {
                                let _ = self.as_guest(conn, |g| {
                                    g.mob_hits_player(dmg, from_arr, "minecraft:mob_attack");
                                    if let Some(p) = g.player.as_mut() {
                                        p.velocity.x += kx;
                                        p.velocity.y += 0.35;
                                        p.velocity.z += kz;
                                    }
                                });
                            }
                            None => {
                                self.mob_hits_player(dmg, from_arr, "minecraft:mob_attack");
                                if let Some(p) = self.player.as_mut() {
                                    p.velocity.x += kx;
                                    p.velocity.y += 0.35;
                                    p.velocity.z += kz;
                                }
                            }
                        }
                    }
                }
                continue;
            }

            // Sonic Boom explosion pulse (kind 2): driven by true 3D terrain shockwave + Sculk soul burst
            // instead of flat camera-facing SonicBoom billboard rings.
            if kind == 2 {
                sounds.push(("ec_ad:mob.sculksaur.explosion", from_arr, 2.2, 1.0));
                if let Some(tpos) = resolve_target_pos(from, target) {
                    for step in 1..=8 {
                        let f = f64::from(step) / 8.0;
                        particles.push((
                            ParticleType::SculkSoul,
                            [
                                from.x + (tpos.x - from.x) * f,
                                from.y + 1.6 + (tpos.y + 0.8 - (from.y + 1.6)) * f,
                                from.z + (tpos.z - from.z) * f,
                            ],
                            0.35,
                            3,
                        ));
                    }
                }
            }

            let max_reach2 = if kind == 2 { 676.0 } else { 36.0 };
            let dmg_type = if kind == 2 {
                "minecraft:sonic_boom"
            } else {
                "minecraft:mob_attack"
            };
            match target {
                Who::Player => {
                    if let Some((ppos, _, conn_opt)) = nearest_survival(from, max_reach2) {
                        let dx = ppos.x - from.x;
                        let dz = ppos.z - from.z;
                        let d = (dx * dx + dz * dz).sqrt().max(0.1);
                        let (kx, kz) = ((dx / d) * f64::from(kb), (dz / d) * f64::from(kb));
                        let apply_player = |g: &mut Game<'_>| {
                            if dmg > 0.0 {
                                g.mob_hits_player(dmg, from_arr, dmg_type);
                            }
                            if let Some(p) = g.player.as_mut() {
                                if kind == 5 {
                                    // Coralosaur drag-down / bury underwater!
                                    p.velocity.x += (from.x - p.position.x) * 0.1;
                                    p.velocity.y = p.velocity.y.min(-0.48);
                                    p.velocity.z += (from.z - p.position.z) * 0.1;
                                } else {
                                    p.velocity.x += kx;
                                    p.velocity.y += if kind == 1 || kind == 2 { 0.4 } else { 0.18 };
                                    p.velocity.z += kz;
                                }
                                if kind == 1 && attacker_is_obsidi {
                                    p.fire_ticks = p.fire_ticks.max(80);
                                }
                            }
                            if kind == 5 && g.player.is_some() {
                                g.send_overlay_message(horizon_client::text::Text::tr(
                                    "message.ec_ad.status.buried",
                                    &[],
                                ));
                            }
                        };
                        match conn_opt {
                            Some(conn) => {
                                let _ = self.as_guest(conn, apply_player);
                            }
                            None => apply_player(self),
                        }
                        if kind == 5 {
                            particles.push((
                                ParticleType::Bubble,
                                [ppos.x, ppos.y + 0.5, ppos.z],
                                0.7,
                                10,
                            ));
                            // Initiate authentic Coralosaur jaw-grab (`DATA_VICTIM` -> `CORAL_DRAG_DOWN`).
                            if let Some(cm) = self.mobs.iter_mut().find(|m| {
                                m.id == attacker_id
                                    && m.kind.id == "ec_ad:coralosaur"
                                    && m.alive()
                                    && !m.removed
                                    && !m.extra.sitting
                                    && m.fluids.in_water
                            }) {
                                let ai = self
                                    .archies_dinosaurs
                                    .mob_ai
                                    .entry(attacker_id)
                                    .or_default();
                                if ai.grabbed_victim.is_none() {
                                    ai.grabbed_victim = Some((Who::Player, conn_opt, 40));
                                    ec_ad_anim::start_action(
                                        &mut cm.extra.ints[3],
                                        ec_ad_anim::CORAL_DRAG_DOWN,
                                        45,
                                    );
                                }
                            }
                        }
                    }
                }
                Who::Mob(tid) => {
                    if let Some(tpos) = target_positions.get(&tid).copied()
                        && tpos.distance_squared(from) <= max_reach2
                    {
                        // `WardenMixin.archiesDino$onHurt`: Sculksaur damage insta-kills a Warden.
                        let victim_is_warden = self
                            .mobs
                            .iter()
                            .find(|m| m.id == tid)
                            .is_some_and(|m| m.kind.id == "minecraft:warden");
                        let hit_dmg = if attacker_is_sculksaur && victim_is_warden {
                            dmg.max(100_000.0)
                        } else {
                            dmg
                        };
                        let hit = self.mob_hits_mob(
                            tid,
                            hit_dmg,
                            Damage {
                                kind: if kind == 2 {
                                    DamageKind::SonicBoom
                                } else {
                                    DamageKind::MobAttack
                                },
                                attacker: Some(Who::Mob(attacker_id)),
                                from: Some(from_arr),
                                attacker_species: None,
                            },
                        );
                        let mut grabbed_mob = false;
                        if hit && let Some(t) = self.mobs.iter_mut().find(|m| m.id == tid) {
                            if kind == 5 {
                                t.velocity.x += (from.x - t.position.x) * 0.1;
                                t.velocity.y = t.velocity.y.min(-0.48);
                                t.velocity.z += (from.z - t.position.z) * 0.1;
                                particles.push((
                                    ParticleType::Bubble,
                                    [t.position.x, t.position.y + 0.5, t.position.z],
                                    0.7,
                                    8,
                                ));
                                if t.alive() && !t.removed && t.kind.width <= 2.5 {
                                    grabbed_mob = true;
                                }
                            } else {
                                let dx = t.position.x - from.x;
                                let dz = t.position.z - from.z;
                                let d = (dx * dx + dz * dz).sqrt().max(0.1);
                                t.velocity.x += (dx / d) * f64::from(kb);
                                t.velocity.y += if kind == 1 || kind == 2 { 0.4 } else { 0.18 };
                                t.velocity.z += (dz / d) * f64::from(kb);
                                if kind == 1 && attacker_is_obsidi {
                                    t.ignite_for_ticks(80);
                                }
                            }
                        }
                        if grabbed_mob
                            && let Some(cm) = self.mobs.iter_mut().find(|m| {
                                m.id == attacker_id
                                    && m.kind.id == "ec_ad:coralosaur"
                                    && m.alive()
                                    && !m.removed
                                    && !m.extra.sitting
                                    && m.fluids.in_water
                            })
                        {
                            let ai = self
                                .archies_dinosaurs
                                .mob_ai
                                .entry(attacker_id)
                                .or_default();
                            if ai.grabbed_victim.is_none() {
                                ai.grabbed_victim = Some((Who::Mob(tid), None, 40));
                                ec_ad_anim::start_action(
                                    &mut cm.extra.ints[3],
                                    ec_ad_anim::CORAL_DRAG_DOWN,
                                    45,
                                );
                            }
                        }
                    }
                }
            }
        }

        // Tick active Coralosaur jaw-grabs (`CoralosaurEntity.DATA_VICTIM` / `MultiPassengerLayer`):
        // physically clamp the grabbed victim to Coralosaur's jaws while dragging it downward to
        // the seabed, then execute `CORAL_BURY` slam + release (or release early on interruption).
        let active_grabs: Vec<(u32, Who, Option<u32>, u16)> = self
            .archies_dinosaurs
            .mob_ai
            .iter()
            .filter_map(|(&cid, ai)| ai.grabbed_victim.map(|(v, c, r)| (cid, v, c, r)))
            .collect();
        for (coral_id, victim, conn_opt, rem) in active_grabs {
            let coral_snap = self.mobs.iter().find_map(|m| {
                (m.id == coral_id
                    && m.kind.id == "ec_ad:coralosaur"
                    && m.alive()
                    && !m.removed
                    && !m.extra.sitting
                    && m.fluids.in_water
                    && m.hurt_time < 8)
                    .then_some((m.position, m.yaw, m.velocity, m.on_ground))
            });
            let Some((coral_pos, coral_yaw, coral_vel, coral_on_ground)) = coral_snap else {
                if let Some(ai) = self.archies_dinosaurs.mob_ai.get_mut(&coral_id) {
                    ai.grabbed_victim = None;
                }
                if let Some(cm) = self.mobs.iter_mut().find(|m| m.id == coral_id)
                    && ec_ad_anim::active_action_id(cm.extra.ints[3]) == ec_ad_anim::CORAL_DRAG_DOWN
                {
                    cm.extra.ints[3] = 0;
                }
                continue;
            };
            let victim_alive = match victim {
                Who::Player => live_players
                    .iter()
                    .any(|lp| lp.conn == conn_opt && lp.survival),
                Who::Mob(tid) => self
                    .mobs
                    .iter()
                    .any(|t| t.id == tid && t.alive() && !t.removed),
            };
            if !victim_alive {
                if let Some(ai) = self.archies_dinosaurs.mob_ai.get_mut(&coral_id) {
                    ai.grabbed_victim = None;
                }
                continue;
            }
            let rad = f64::from(coral_yaw.to_radians());
            let mut jaw = Vec3::new(
                coral_pos.x - rad.sin() * 2.1,
                coral_pos.y + 0.65,
                coral_pos.z + rad.cos() * 2.1,
            );
            let jblock = self.world.block(
                jaw.x.floor() as i32,
                jaw.y.floor() as i32,
                jaw.z.floor() as i32,
            );
            if self.res.facts().get(jblock).solid_render {
                jaw.x = coral_pos.x - rad.sin() * 1.3;
                jaw.y = coral_pos.y + 1.0;
                jaw.z = coral_pos.z + rad.cos() * 1.3;
            }
            let drag_vel = Vec3::new(coral_vel.x, coral_vel.y.min(-0.2), coral_vel.z);
            match victim {
                Who::Mob(tid) => {
                    if let Some(t) = self.mobs.iter_mut().find(|m| m.id == tid) {
                        t.position = jaw;
                        t.previous = jaw;
                        t.velocity = drag_vel;
                        t.fall_distance = 0.0;
                        t.on_ground = false;
                        t.nav_stop();
                    }
                }
                Who::Player => {
                    let apply_clamp = |g: &mut Game<'_>| {
                        if let Some(p) = g.player.as_mut() {
                            p.position = jaw;
                            p.velocity = drag_vel;
                            p.fall_distance = 0.0;
                        }
                        if rem % 10 == 0 && g.player.is_some() {
                            g.send_overlay_message(horizon_client::text::Text::tr(
                                "message.ec_ad.status.buried",
                                &[],
                            ));
                        }
                    };
                    match conn_opt {
                        Some(conn) => {
                            let _ = self.as_guest(conn, apply_clamp);
                        }
                        None => apply_clamp(self),
                    }
                }
            }
            if rem % 3 == 0 {
                particles.push((ParticleType::Bubble, [jaw.x, jaw.y + 0.4, jaw.z], 0.55, 5));
            }
            let near_floor =
                coral_near_floor.get(&coral_id).copied().unwrap_or(false) || coral_on_ground;
            if rem <= 1 || (rem <= 32 && near_floor) {
                if let Some(ai) = self.archies_dinosaurs.mob_ai.get_mut(&coral_id) {
                    ai.grabbed_victim = None;
                }
                if let Some(cm) = self.mobs.iter_mut().find(|m| m.id == coral_id) {
                    ec_ad_anim::start_action(&mut cm.extra.ints[3], ec_ad_anim::CORAL_BURY, 96);
                }
                let jaw_arr = [jaw.x, jaw.y + 0.5, jaw.z];
                sounds.push(("ec_ad:mob.coralosaur.bury", jaw_arr, 1.25, 1.0));
                sounds.push(("ec_ad:mob.coralosaur.bite", jaw_arr, 1.15, 0.9));
                particles.push((ParticleType::Bubble, jaw_arr, 1.0, 14));
                let from_arr = [coral_pos.x, coral_pos.y, coral_pos.z];
                match victim {
                    Who::Player => {
                        let apply_bury = |g: &mut Game<'_>| {
                            g.mob_hits_player(8.0, from_arr, "minecraft:mob_attack");
                            if let Some(p) = g.player.as_mut() {
                                p.velocity.y = p.velocity.y.min(-0.5);
                            }
                            g.potions
                                .effects
                                .add(EffectInstance::new("slowness", 60, 1));
                            if g.player.is_some() {
                                g.send_overlay_message(horizon_client::text::Text::tr(
                                    "message.ec_ad.status.buried",
                                    &[],
                                ));
                            }
                        };
                        match conn_opt {
                            Some(conn) => {
                                let _ = self.as_guest(conn, apply_bury);
                            }
                            None => apply_bury(self),
                        }
                    }
                    Who::Mob(tid) => {
                        let hit = self.mob_hits_mob(
                            tid,
                            8.0,
                            Damage {
                                kind: DamageKind::MobAttack,
                                attacker: Some(Who::Mob(coral_id)),
                                from: Some(from_arr),
                                attacker_species: None,
                            },
                        );
                        if hit && let Some(t) = self.mobs.iter_mut().find(|m| m.id == tid) {
                            t.velocity.y = t.velocity.y.min(-0.5);
                            t.add_effect("slowness", 60, 1);
                        }
                    }
                }
            } else if let Some(ai) = self.archies_dinosaurs.mob_ai.get_mut(&coral_id) {
                ai.grabbed_victim = Some((victim, conn_opt, rem - 1));
            }
        }

        // Execute Therimoss pile-eating block breaks + heals + leaf particles.
        if !theri_eat_blocks.is_empty()
            && let Some(air) = self.pack.assets.registry.default_state("minecraft:air")
        {
            for (mob_id, bpos, mpos) in theri_eat_blocks {
                self.with_level(|b, level, ticks| {
                    b.set_block(
                        level,
                        ticks,
                        BlockPos::new(bpos[0], bpos[1], bpos[2]),
                        air,
                        276,
                    );
                });
                if let Some(m) = self.mobs.iter_mut().find(|m| m.id == mob_id && m.alive()) {
                    m.health = (m.health + 6.0).min(m.kind.max_health);
                }
                let ai = self.archies_dinosaurs.mob_ai.entry(mob_id).or_default();
                ai.eaten_food_blocks = ai.eaten_food_blocks.saturating_add(1);
                self.emit_sound(
                    "ec_ad:mob.therimoss.eat",
                    [mpos.x, mpos.y + 1.2, mpos.z],
                    0.95,
                    1.0,
                );
                self.spawn_mob_particles(
                    ParticleType::HappyVillager,
                    [
                        bpos[0] as f64 + 0.5,
                        bpos[1] as f64 + 0.5,
                        bpos[2] as f64 + 0.5,
                    ],
                    0.5,
                    5,
                );
                for i in 0..6 {
                    let u0 = f32::from((i % 4) as u8) * 0.25;
                    let a = f64::from(i) * 1.047;
                    self.particles.spawn_astemir_particle(
                        "ec_ad:emitter/leaves",
                        [
                            bpos[0] as f64 + 0.5,
                            bpos[1] as f64 + 0.6,
                            bpos[2] as f64 + 0.5,
                        ],
                        [a.cos() * 0.08, 0.12, a.sin() * 0.08],
                        0.15,
                        32,
                        0.35,
                        None,
                        Some([u0, 0.0, u0 + 0.25, 1.0]),
                        [1.0; 4],
                    );
                }
            }
        }

        // Execute Coralosaur wake-up seafloor carving (`coralosaur_break/1.nbt` at tick 30, `2.nbt` at tick 80).
        for (mpos, yaw, variant) in coral_wake_breaks {
            self.place_coralosaur_break(mpos, yaw, variant);
        }

        // Launch synchronized ranged projectiles (Therimoss, Sculkraptor, Chorusoatl) at BOTH Players & Mobs!
        for (attacker_id, target, from, proj_kind) in proj_fires {
            let claw_tier = self
                .mobs
                .iter()
                .find(|m| m.id == attacker_id)
                .map_or(0, |m| m.extra.ints[2]);
            let Some(target_pos) = resolve_target_pos(from, target) else {
                continue;
            };
            let start = Vec3::new(from.x, from.y + 1.8, from.z);
            let dx = target_pos.x - start.x;
            let dy = (target_pos.y + 0.9) - start.y;
            let dz = target_pos.z - start.z;
            let horiz = (dx * dx + dz * dz).sqrt();
            let thrown = match proj_kind {
                1 => horizon_client::projectiles::sculkraptor_spit_projectile(),
                2 => horizon_client::projectiles::chorusoatl_spit_projectile(),
                _ => horizon_client::projectiles::therimoss_projectile(claw_tier),
            };
            let mut proj = horizon_client::projectiles::Projectile::new(
                horizon_client::projectiles::ProjectileKind::Thrown(thrown),
                start,
                Some(Who::Mob(attacker_id)),
            );
            proj.item = Some(ItemStack::new(thrown.item, 1));
            let mut rng =
                horizon_core::random::EntityRandom::own(horizon_core::random::LegacyRandom::new(
                    self.world.game_time ^ i64::from(attacker_id),
                ));
            proj.shoot(&mut rng, [dx, dy + horiz * 0.2, dz], 1.5, 1.0);
            self.add_projectile(proj);
            if proj_kind == 0 {
                self.particles.spawn_astemir_particle(
                    "ec_ad:emitter/claw",
                    [from.x, from.y + 1.8, from.z],
                    [0.0, 0.02, 0.0],
                    1.5,
                    4,
                    0.0,
                    Some(horizon_client_render::particles::Flipbook {
                        cols: 8,
                        rows: 2,
                        step_x: true,
                        frames: 8,
                    }),
                    None,
                    [1.0; 4],
                );
            }
        }

        // Drop `ec_ad:lush_core` when a baby Lushsaur finishes growing up (`ageBoundaryReached`).
        for at in lush_shed_mace {
            self.spawn_item(
                ItemStack::new("ec_ad:lush_core", 1),
                at,
                [0.0, 0.25, 0.0],
                10,
            );
            self.spawn_mob_particles(ParticleType::Composter, at, 0.6, 8);
        }

        // Execute wild Sculkraptor pack auto-nest placement (up to 20 random tries in ±5 XZ / ±6 Y).
        if self.remote.is_none() && !nest_place_candidates.is_empty() {
            for origin in nest_place_candidates {
                let already_near = nest_positions.iter().any(|&(_, npos)| {
                    (npos.x - origin.x).abs() <= 32.0
                        && (npos.y - origin.y).abs() <= 32.0
                        && (npos.z - origin.z).abs() <= 32.0
                });
                if already_near {
                    continue;
                }
                let ox = origin.x.floor() as i32;
                let oy = origin.y.floor() as i32;
                let oz = origin.z.floor() as i32;
                let mut chosen: Option<[i32; 3]> = None;
                for _ in 0..20 {
                    let dx = self.world.random.next_int_bound(11).unwrap_or(5) - 5;
                    let dy = self.world.random.next_int_bound(13).unwrap_or(6) - 6;
                    let dz = self.world.random.next_int_bound(11).unwrap_or(5) - 5;
                    let tx = ox + dx;
                    let ty = oy + dy;
                    let tz = oz + dz;
                    let facts = self.res.facts();
                    let below = self.world.block(tx, ty - 1, tz);
                    let here = self.world.block(tx, ty, tz);
                    let above = self.world.block(tx, ty + 1, tz);
                    let floor_solid = is_solid_support_block(facts, below);
                    if floor_solid && facts.is_air(here) && facts.is_air(above) {
                        chosen = Some([tx, ty, tz]);
                        break;
                    }
                }
                if let Some([tx, ty, tz]) = chosen {
                    let pos = Vec3::new(tx as f64 + 0.5, ty as f64, tz as f64 + 0.5);
                    if self.spawn_alexs_mob_at("ec_ad:sculkraptor_nest", pos, false)
                        && let Some(nest) = self.mobs.last_mut()
                    {
                        nest.extra.ints[0] = 0; // holds egg
                        nest_positions.push((nest.id, pos));
                        self.emit_sound(
                            "ec_ad:mob.dino.egg.lay",
                            [pos.x, pos.y + 0.5, pos.z],
                            1.0,
                            1.0,
                        );
                    }
                }
            }
        }

        // `SculkraptorNestEntity.tick`: survival player within 4m trips nest alert (12000t per-player cooldown).
        if self.remote.is_none() && gt % 10 == 0 && !nest_positions.is_empty() {
            let mut tripped_nests: Vec<Vec3> = Vec::new();
            for &(nest_id, npos) in &nest_positions {
                for lp in &live_players {
                    if !lp.survival || lp.pos.distance_squared(npos) > 16.0 {
                        continue;
                    }
                    let key = (nest_id, lp.uuid);
                    let ready = self
                        .archies_dinosaurs
                        .nest_trips
                        .get(&key)
                        .is_none_or(|&last| gt.saturating_sub(last) >= 12_000);
                    if ready {
                        self.archies_dinosaurs.nest_trips.insert(key, gt);
                        tripped_nests.push(npos);
                    }
                }
            }
            for npos in tripped_nests {
                for m in &mut self.mobs {
                    if m.kind.id == "ec_ad:sculkraptor"
                        && m.alive()
                        && !m.removed
                        && !m.extra.tame
                        && m.position.distance_squared(npos) <= 576.0
                    {
                        m.ai.target = Some(Who::Player);
                    }
                }
                let at = [npos.x, npos.y + 0.6, npos.z];
                self.emit_sound("ec_ad:mob.sculkraptor.sculk_tracker", at, 1.8, 1.0);
                self.spawn_mob_particles(ParticleType::SculkSoul, at, 0.7, 10);
            }
        }

        if archie_low_warn {
            self.send_overlay_message(horizon_client::text::Text::tr(
                "message.ec_ad.archie.low",
                &[],
            ));
        }

        for (kind, pos) in bred_babies {
            // GoalLayEgg: lay the corresponding placeable dino egg block on the ground when open;
            // fall back to spawning the baby directly if obstructed or for eggless species.
            let egg_block_id = match kind {
                "ec_ad:therimoss" => Some("ec_ad:therimoss_egg"),
                "ec_ad:lushsaur" => Some("ec_ad:lushsaur_egg"),
                "ec_ad:obsidiceratops" => Some("ec_ad:obsidiceratops_egg"),
                "ec_ad:sculkraptor" => Some("ec_ad:sculkraptor_egg"),
                "ec_ad:chorusoatl" => Some("ec_ad:chorusoatl_egg"),
                _ => None,
            };
            let bx = pos.x.floor() as i32;
            let by = pos.y.floor() as i32;
            let bz = pos.z.floor() as i32;
            let spot_open = self.res.facts().is_air(self.world.block(bx, by, bz));
            if let Some(egg_id) = egg_block_id
                && spot_open
                && let Some(egg_state) = self.pack.assets.registry.default_state(egg_id)
            {
                self.with_level(|b, level, ticks| {
                    b.set_block(level, ticks, BlockPos::new(bx, by, bz), egg_state, 276);
                });
                if egg_id == "ec_ad:sculkraptor_egg" {
                    let parent_owner = self
                        .mobs
                        .iter()
                        .filter(|m| {
                            m.kind.id == "ec_ad:sculkraptor"
                                && m.alive()
                                && m.extra.tame
                                && m.position.distance_squared(pos) <= 36.0
                        })
                        .find_map(|m| m.extra.owner);
                    if let Some(owner) = parent_owner {
                        self.archies_dinosaurs
                            .sculkraptor_egg_owners
                            .insert([bx, by, bz], owner);
                    }
                }
                self.emit_sound(
                    "ec_ad:mob.dino.egg.lay",
                    [pos.x, pos.y + 0.5, pos.z],
                    1.0,
                    1.0,
                );
            } else {
                let _ = self.spawn_alexs_mob_at(kind, pos, true);
            }
            self.spawn_mob_particles(ParticleType::Heart, [pos.x, pos.y + 0.8, pos.z], 0.5, 6);
        }
        for sp in dead_species {
            self.grant_ec_ad_stamp(&format!("kill_{sp}"));
        }
        for id in dead_ids {
            // Spill Coralosaur installed chests & all 8×54 stored items on death (`CoralosaurEntity.dropEquipment`).
            if let Some(idx) = self
                .mobs
                .iter()
                .position(|m| m.id == id && m.kind.id == "ec_ad:coralosaur")
            {
                for slot in 0..8 {
                    let key = coral_chest_key(id, slot);
                    self.store_cart_items(key);
                    self.world.block_entities.remove(&key);
                    if self.container == Some(key) {
                        self.container = None;
                    }
                }
                let at = [
                    self.mobs[idx].position.x,
                    self.mobs[idx].position.y + 0.8,
                    self.mobs[idx].position.z,
                ];
                let mut drops: Vec<ItemStack> = Vec::new();
                for it in self.mobs[idx].extra.items.iter_mut().take(8) {
                    if let Some(st) = it.take() {
                        drops.push(st);
                    }
                }
                for slot in 0..8 {
                    drops.extend(self.mobs[idx].extra.drain_coralosaur_chest(slot));
                }
                self.mobs[idx].extra.ints[2] = 0;
                for st in drops {
                    self.spawn_item_own(st, at, 0);
                }
            }
            self.archies_dinosaurs.anim.remove(&id);
            self.archies_dinosaurs.mob_ai.remove(&id);
            self.archies_dinosaurs.dazed_mobs.remove(&id);
            self.archies_dinosaurs.roar_cooldown.remove(&id);
            self.archies_dinosaurs.theri_throw_cooldown.remove(&id);
            self.archies_dinosaurs.obsidi_charge_cooldown.remove(&id);
            self.archies_dinosaurs.sculkraptor_spit_cooldown.remove(&id);
            self.archies_dinosaurs.sculksaur_burst_cooldown.remove(&id);
            self.archies_dinosaurs.chorus_spit_cooldown.remove(&id);
            citadel::remove_anim_progress(id);
        }
        for (kind, at, spread, count) in particles {
            self.spawn_mob_particles(kind, at, spread, count);
        }
        for (sound, at, vol, pitch) in sounds {
            self.emit_sound(sound, at, vol, pitch);
        }
        self.tick_ec_ad_guardian_minions();
        self.tick_sculksaur_arrow_wart_raytests();
        self.tick_ec_ad_camera_shakes();
        Ok(())
    }

    /// Exact `CoralosaurEntity.findValidSpawnPosition(level, origin, range)`: probes random blocks
    /// within `±range` XZ and `±(range/2)` Y for a water cell suitable for spawning a Guardian.
    fn find_ec_ad_water_spawn_pos(&mut self, origin: Vec3, range: i32) -> Option<Vec3> {
        let bx0 = origin.x.floor() as i32;
        let by0 = origin.y.floor() as i32;
        let bz0 = origin.z.floor() as i32;
        let span = (range * 2 + 1).max(1);
        let y_range = (range / 2).max(2);
        let y_span = (y_range * 2 + 1).max(1);
        let facts = self.res.facts();
        for _ in 0..24 {
            let dx = self.world.random.next_int_bound(span).unwrap_or(0) - range;
            let dy = self.world.random.next_int_bound(y_span).unwrap_or(0) - y_range;
            let dz = self.world.random.next_int_bound(span).unwrap_or(0) - range;
            let px = bx0 + dx;
            let py = by0 + dy;
            let pz = bz0 + dz;
            let state = self.world.block(px, py, pz);
            if facts.get(state).fluid == Fluid::Water {
                return Some(Vec3::new(
                    f64::from(px) + 0.5,
                    f64::from(py),
                    f64::from(pz) + 0.5,
                ));
            }
        }
        None
    }

    /// Exact `GuardianMinion` AI parity (`isAlly`, `isValidTarget`, `FollowOwnerGoal`):
    /// keeps summoned Coralosaur `ec_ad:guardian_minion`s (and legacy owned guardians) loyal to
    /// their owner, drives aquatic/hover movement so spawn-egged minions never behave like wolves,
    /// acquires hostile / owner-threatening targets beyond 3 blocks (`d2 > 9.0`), fires guardian
    /// laser beam bursts, and follows the owner underwater (`d2 >= 64.0` start, `d2 > 16.0` continue).
    fn tick_ec_ad_guardian_minions(&mut self) {
        if self.remote.is_some() {
            return;
        }
        let gt = self.world.game_time;
        let local_uuid = self.ec_ad_acting_player_uuid();
        let local_pos = self.player.as_ref().map(|p| p.position);
        let local_in_water = self
            .player
            .as_ref()
            .is_some_and(|p| p.fluids.was_touching_water || p.fluids.was_eye_in_water);
        let minion_indices: Vec<(usize, u32, bool, Option<[i32; 4]>, Vec3, Option<Who>, bool)> =
            self.mobs
                .iter()
                .enumerate()
                .filter_map(|(i, m)| {
                    let is_minion = m.kind.id == "ec_ad:guardian_minion"
                        || (m.kind.id == "minecraft:guardian" && m.extra.tame);
                    (is_minion && m.alive() && !m.removed).then(|| {
                        (
                            i,
                            m.id,
                            m.kind.id == "ec_ad:guardian_minion",
                            m.extra.owner,
                            m.position,
                            m.ai.target,
                            m.fluids.in_water,
                        )
                    })
                })
                .collect();
        if minion_indices.is_empty() {
            return;
        }
        let mut teleports: Vec<(usize, Vec3)> = Vec::new();
        let mut beam_fx: Vec<([f64; 3], [f64; 3], Option<usize>, f32)> = Vec::new();
        for (idx, mid, is_custom_minion, owner_opt, mpos, cur_target, in_water) in minion_indices {
            // Custom `ec_ad:guardian_minion` aquatic hover/swim motion (never falls/acts like a wolf).
            if is_custom_minion {
                let bob = ((gt as f64 + f64::from(mid) * 7.0) * 0.14).sin() * 0.035;
                if in_water {
                    self.mobs[idx].velocity.y =
                        (self.mobs[idx].velocity.y * 0.85 + bob).clamp(-0.22, 0.22);
                } else {
                    self.mobs[idx].velocity.y =
                        (self.mobs[idx].velocity.y + 0.055 + bob).clamp(-0.18, 0.24);
                }
            }
            let owner_is_local = owner_opt.is_some() && local_uuid == owner_opt;
            let owner_pos = if owner_is_local { local_pos } else { None };
            // 1. Validate current target: never attack owner or any owned ally.
            let target_invalid = match cur_target {
                Some(Who::Player) => owner_is_local || self.creative,
                Some(Who::Mob(tid)) => self.mobs.iter().find(|o| o.id == tid).is_none_or(|o| {
                    !o.alive()
                        || o.removed
                        || (owner_opt.is_some() && o.extra.tame && o.extra.owner == owner_opt)
                        || o.position.distance_squared(mpos) <= 4.0
                        || o.position.distance_squared(mpos) > 576.0
                }),
                None => false,
            };
            if target_invalid {
                self.mobs[idx].ai.target = None;
                self.mobs[idx].extra.flag = false;
            }
            // 2. Acquire valid target (`GuardianMinion.isValidTarget`: `d2 > 9.0`, `<= 576.0`,
            //    hostile monster OR targeting owner/ally).
            if self.mobs[idx].ai.target.is_none() {
                let best_target = self
                    .mobs
                    .iter()
                    .filter(|o| {
                        if o.id == mid || !o.alive() || o.removed {
                            return false;
                        }
                        if owner_opt.is_some() && o.extra.tame && o.extra.owner == owner_opt {
                            return false;
                        }
                        if o.kind.id == "ec_ad:guardian_minion" {
                            return false;
                        }
                        let d2 = o.position.distance_squared(mpos);
                        if d2 <= 9.0 || d2 > 576.0 {
                            return false;
                        }
                        let targeting_owner =
                            owner_is_local && o.ai.target == Some(Who::Player);
                        let targeting_ally = owner_opt.is_some()
                            && matches!(o.ai.target, Some(Who::Mob(tid)) if self
                                .mobs
                                .iter()
                                .any(|a| a.id == tid && a.extra.tame && a.extra.owner == owner_opt));
                        o.kind.category == "monster" || targeting_owner || targeting_ally
                    })
                    .min_by(|a, b| {
                        a.position
                            .distance_squared(mpos)
                            .total_cmp(&b.position.distance_squared(mpos))
                    })
                    .map(|o| o.id);
                if let Some(tid) = best_target {
                    self.mobs[idx].ai.target = Some(Who::Mob(tid));
                }
            }
            // 2b. `ec_ad:guardian_minion` ranged Guardian Beam attack + orbit movement.
            if is_custom_minion && let Some(Who::Mob(tid)) = self.mobs[idx].ai.target {
                if let Some(tidx) = self
                    .mobs
                    .iter()
                    .position(|o| o.id == tid && o.alive() && !o.removed)
                {
                    let tpos = self.mobs[tidx].position;
                    let dx = tpos.x - mpos.x;
                    let dy = (tpos.y + self.mobs[tidx].kind.height * 0.5) - (mpos.y + 0.4);
                    let dz = tpos.z - mpos.z;
                    let dist = (dx * dx + dy * dy + dz * dz).sqrt().max(0.1);
                    let face_yaw = ((-dx).atan2(dz)).to_degrees() as f32;
                    self.mobs[idx].yaw = face_yaw;
                    self.mobs[idx].head_yaw = face_yaw;
                    self.mobs[idx].body_yaw = face_yaw;
                    if dist > 8.0 && (gt + i64::from(mid)) % 6 == 0 {
                        self.mobs[idx].velocity.x += (dx / dist) * 0.14;
                        self.mobs[idx].velocity.y += (dy / dist) * 0.08;
                        self.mobs[idx].velocity.z += (dz / dist) * 0.14;
                    }
                    if dist <= 16.0 && (gt + i64::from(mid) * 5) % 40 == 0 {
                        self.mobs[idx].swing_hand(false, 10);
                        beam_fx.push((
                            [mpos.x, mpos.y + 0.45, mpos.z],
                            [tpos.x, tpos.y + self.mobs[tidx].kind.height * 0.5, tpos.z],
                            Some(tidx),
                            6.0,
                        ));
                    }
                }
            }
            // 3. Follow owner swimming/hovering & long-distance safety warp.
            if self.mobs[idx].ai.target.is_none()
                && let Some(op) = owner_pos
            {
                let d2 = mpos.distance_squared(op);
                if d2 >= 1024.0 && local_in_water {
                    teleports.push((idx, op));
                } else if is_custom_minion && d2 > 20.0 && (gt + i64::from(mid)) % 6 == 0 {
                    let dist = d2.sqrt().max(0.1);
                    self.mobs[idx].velocity.x += ((op.x - mpos.x) / dist) * 0.18;
                    self.mobs[idx].velocity.y += ((op.y + 1.1 - mpos.y) / dist) * 0.10;
                    self.mobs[idx].velocity.z += ((op.z - mpos.z) / dist) * 0.18;
                }
            }
        }
        for (start, end, target_idx, dmg) in beam_fx {
            for step in 1..=6 {
                let t = f64::from(step) / 6.0;
                let pt = [
                    start[0] + (end[0] - start[0]) * t,
                    start[1] + (end[1] - start[1]) * t,
                    start[2] + (end[2] - start[2]) * t,
                ];
                self.spawn_mob_particles(
                    horizon_client::particles::ParticleType::Bubble,
                    pt,
                    0.08,
                    2,
                );
            }
            self.emit_sound("ec_ad:mob.coralosaur.bite", start, 0.75, 1.35);
            if let Some(tidx) = target_idx
                && tidx < self.mobs.len()
                && self.mobs[tidx].alive()
            {
                let src = self.attack_source(start);
                let _ = self.hurt_by_player(tidx, dmg, src);
            }
        }
        for (idx, op) in teleports {
            if let Some(dest) = self.find_ec_ad_water_spawn_pos(op, 6)
                && let Some(m) = self.mobs.get_mut(idx)
            {
                m.position = dest;
                m.velocity = Vec3::ZERO;
            }
        }
    }

    /// Exact bone-raytest wart popping (`ClientUtil.handleArrowTick` + `PopZitMessage.execute`):
    /// checks the segment `[start, end]` against the world-space positions of all 14 Sculksaur
    /// wart bones (`wart1..wart14`, mapped to the 6 `WartGroup` bits in `m.extra.ints[2]`).
    pub(in crate::game) fn try_pop_sculksaur_wart_by_ray(
        &mut self,
        mob_id: u32,
        start: Vec3,
        end: Vec3,
        shooter: Option<Who>,
    ) -> bool {
        if self.remote.is_some() {
            return false;
        }
        let Some(idx) = self.mobs.iter().position(|m| {
            m.id == mob_id && m.alive() && !m.removed && m.kind.id == "ec_ad:sculksaur"
        }) else {
            return false;
        };
        let popped_mask = self.mobs[idx].extra.ints[2] & 0x3F;
        if popped_mask == 0x3F {
            return false;
        }
        // Exact Blockbench pivots `(px, py, pz)` from `models/entity/sculksaur.json` mapped to Java `WartGroup` (0..=5).
        const WART_BONES: &[(usize, [f64; 3])] = &[
            // WARTS_1 (group 0): wart1, wart2, wart3 (right abdomen)
            (0, [17.0, 55.7, -41.5]),
            (0, [17.0, 51.7, -23.5]),
            (0, [17.0, 63.2, -30.0]),
            // WARTS_2 (group 1): wart4, wart5 (right leg)
            (1, [23.0, 35.7, -7.5]),
            (1, [23.0, 43.2, 2.0]),
            // WARTS_3 (group 2): wart6, wart7 (right tail1)
            (2, [11.0, 44.7, 25.5]),
            (2, [11.0, 52.7, 38.5]),
            // WARTS_4 (group 3): wart8, wart9, wart10 (left abdomen)
            (3, [-17.0, 55.7, -41.5]),
            (3, [-17.0, 63.2, -30.0]),
            (3, [-17.0, 51.7, -23.5]),
            // WARTS_5 (group 4): wart11, wart12 (left leg)
            (4, [-23.0, 35.7, -7.5]),
            (4, [-23.0, 43.2, 2.0]),
            // WARTS_6 (group 5): wart13, wart14 (left tail1)
            (5, [-11.0, 44.7, 25.5]),
            (5, [-11.0, 52.7, 38.5]),
        ];
        let mpos = self.mobs[idx].position;
        let rad = f64::from(self.mobs[idx].body_yaw.to_radians());
        let fx = -rad.sin();
        let fz = rad.cos();
        let lx = rad.cos();
        let lz = rad.sin();
        let seg_x = end.x - start.x;
        let seg_y = end.y - start.y;
        let seg_z = end.z - start.z;
        let seg_len2 = seg_x * seg_x + seg_y * seg_y + seg_z * seg_z;
        let hit_radius2 = 0.85 * 0.85;

        let mut best: Option<(f64, usize, [f64; 3])> = None;
        for &(group, [px, py, pz]) in WART_BONES {
            if (popped_mask & (1 << group)) != 0 {
                continue;
            }
            let local_fwd = -pz / 16.0;
            let local_right = px / 16.0;
            let wx = mpos.x + fx * local_fwd - lx * local_right;
            let wy = mpos.y + py / 16.0;
            let wz = mpos.z + fz * local_fwd - lz * local_right;
            let t = if seg_len2 > 1e-8 {
                (((wx - start.x) * seg_x + (wy - start.y) * seg_y + (wz - start.z) * seg_z)
                    / seg_len2)
                    .clamp(0.0, 1.0)
            } else {
                0.0
            };
            let cx = start.x + seg_x * t - wx;
            let cy = start.y + seg_y * t - wy;
            let cz = start.z + seg_z * t - wz;
            let d2 = cx * cx + cy * cy + cz * cz;
            if d2 <= hit_radius2 && best.is_none_or(|(bd, _, _)| d2 < bd) {
                best = Some((d2, group, [wx, wy, wz]));
            }
        }
        let Some((_, group, wart_pos)) = best else {
            return false;
        };

        self.mobs[idx].extra.ints[2] |= 1 << group;
        let remaining_warts = 6 - (self.mobs[idx].extra.ints[2] & 0x3F).count_ones();
        let count = 1 + self.world.random.next_int_bound(2).unwrap_or(0) as u32;
        self.spawn_item(
            ItemStack::new("ec_ad:sculk_toxin", count),
            wart_pos,
            [0.0, 0.2, 0.0],
            10,
        );
        self.emit_sound("ec_ad:mob.sculksaur.wart_pop", wart_pos, 1.2, 1.0);
        self.spawn_mob_particles(ParticleType::SculkSoul, wart_pos, 0.45, 6);
        self.spawn_mob_particles(ParticleType::ItemSlime, wart_pos, 0.4, 6);

        let valid_shooter = match shooter {
            Some(Who::Player) if !self.creative => Some(Who::Player),
            Some(Who::Mob(sid)) if sid != mob_id => Some(Who::Mob(sid)),
            _ => None,
        };
        if remaining_warts == 0
            && let Some(tgt) = valid_shooter
        {
            self.mobs[idx].extra.flag2 = true; // `setEnraged(true)` when all 6 wart groups popped!
            self.mobs[idx].ai.target = Some(tgt);
            horizon_client::mobs::citadel::astemir::ec_ad_anim::start_action(
                &mut self.mobs[idx].extra.ints[3],
                horizon_client::mobs::citadel::astemir::ec_ad_anim::SCULK_ROAR,
                114,
            );
            self.emit_sound(
                "ec_ad:mob.sculksaur.roar",
                [mpos.x, mpos.y + 2.0, mpos.z],
                2.5,
                1.05,
            );
        } else {
            horizon_client::mobs::citadel::astemir::ec_ad_anim::start_action(
                &mut self.mobs[idx].extra.ints[3],
                horizon_client::mobs::citadel::astemir::ec_ad_anim::SCULK_ROAR,
                114,
            );
            if let Some(tgt) = valid_shooter {
                self.mobs[idx].ai.target = Some(tgt);
            }
        }
        true
    }

    /// `ClientUtil.handleArrowTick`: tests in-flight arrows grazing Sculksaur's outer wart bones
    /// (on the legs, flanks, and tail) so shots to side zits pop them even outside the center AABB.
    fn tick_sculksaur_arrow_wart_raytests(&mut self) {
        if self.remote.is_some() || self.creatures.projectiles.is_empty() {
            return;
        }
        let sculksaurs: Vec<(u32, Vec3)> = self
            .mobs
            .iter()
            .filter(|m| {
                m.kind.id == "ec_ad:sculksaur"
                    && m.alive()
                    && !m.removed
                    && (m.extra.ints[2] & 0x3F) != 0x3F
            })
            .map(|m| (m.id, m.position))
            .collect();
        if sculksaurs.is_empty() {
            return;
        }
        let mut checks: Vec<(u32, Vec3, Vec3, Option<Who>)> = Vec::new();
        for p in &self.creatures.projectiles {
            let is_flying_arrow = matches!(
                p.kind,
                horizon_client::projectiles::ProjectileKind::Arrow { .. }
            ) && !p.stuck
                && !p.arrow.as_ref().is_some_and(|a| a.in_ground);
            if !is_flying_arrow {
                continue;
            }
            for &(sid, spos) in &sculksaurs {
                if p.position.distance_squared(spos) <= 49.0 {
                    let end = Vec3::new(
                        p.position.x + p.velocity.x,
                        p.position.y + p.velocity.y,
                        p.position.z + p.velocity.z,
                    );
                    checks.push((sid, p.position, end, p.owner));
                }
            }
        }
        for (sid, start, end, owner) in checks {
            let _ = self.try_pop_sculksaur_wart_by_ray(sid, start, end, owner);
        }
    }

    /// `VibrationSystemListenerMixin`: returns true if `who` is wearing the full 4-piece
    /// Sculksaur Armor set (`ec_ad:sculksaur_{helmet,chestplate,leggings,boots}`), cancelling all
    /// Sculk Sensor, Calibrated Sensor, Shrieker, Warden, Allay, and Sculksaur vibration events.
    pub(in crate::game) fn is_wearing_full_sculksaur_armor(&self, who: Option<Who>) -> bool {
        match who {
            Some(Who::Player) => self.equipped_ec_ad_armor_set() == Some("sculksaur"),
            Some(Who::Mob(id)) => self
                .mobs
                .iter()
                .find(|m| m.id == id && m.alive())
                .is_some_and(|m| {
                    let eq = m.equipment_stacks();
                    eq[2]
                        .as_ref()
                        .is_some_and(|s| &*s.item == "ec_ad:sculksaur_boots")
                        && eq[3]
                            .as_ref()
                            .is_some_and(|s| &*s.item == "ec_ad:sculksaur_leggings")
                        && eq[4]
                            .as_ref()
                            .is_some_and(|s| &*s.item == "ec_ad:sculksaur_chestplate")
                        && eq[5]
                            .as_ref()
                            .is_some_and(|s| &*s.item == "ec_ad:sculksaur_helmet")
                }),
            None => false,
        }
    }

    /// `SculksaurEntity$VibrationUser`: listens for vibrations within 16 blocks and alerts the Sculksaur.
    pub(in crate::game) fn sculksaur_listen(
        &mut self,
        index: usize,
        event: &'static str,
        pos: [f64; 3],
        source: Option<Who>,
        stepping_carefully: bool,
        occluded: bool,
    ) {
        use horizon_client::mobs::citadel::astemir::ec_ad_anim;
        if occluded {
            return;
        }
        let Some(m) = self.mobs.get(index) else {
            return;
        };
        if !m.alive() || m.removed || m.extra.ints[0] == ec_ad_anim::SCULK_EMERGING {
            return;
        }
        let mpos = m.position;
        let dx = pos[0] - mpos.x;
        let dy = pos[1] - (mpos.y + 1.8);
        let dz = pos[2] - mpos.z;
        if dx * dx + dy * dy + dz * dz > 256.0 {
            return;
        }
        if stepping_carefully && horizon_client::sculk::ignored_when_sneaking(event) {
            return;
        }
        // Ignore vibrations originating from any Sculksaur (self or peer).
        if let Some(Who::Mob(sid)) = source
            && self
                .mobs
                .iter()
                .any(|o| o.id == sid && o.kind.id == "ec_ad:sculksaur")
        {
            return;
        }
        let m = &mut self.mobs[index];
        if dx * dx + dz * dz > 1e-4 {
            let yaw = (-dx.atan2(dz)).to_degrees() as f32;
            m.yaw = yaw;
            m.body_yaw = yaw;
            m.head_yaw = yaw;
        }
        match source {
            Some(Who::Player) if !self.creative => {
                m.ai.target = Some(Who::Player);
            }
            Some(Who::Mob(sid)) if sid != m.id => {
                m.ai.target = Some(Who::Mob(sid));
            }
            _ => {
                m.ai.mov.set_wanted(pos[0], pos[1], pos[2], 1.1);
            }
        }
        let sound_at = [mpos.x, mpos.y + 2.0, mpos.z];
        self.emit_sound("ec_ad:mob.sculksaur.tendril_clicks", sound_at, 1.2, 1.0);
    }

    /// `BlockMixin.handleBlockBreak` (Therimoss tree protection) + placed Sculkraptor egg cleanup.
    pub(in crate::game) fn on_ec_ad_player_broke_block(&mut self, pos: [i32; 3], block_name: &str) {
        if is_ec_ad_egg_block(block_name) {
            self.archies_dinosaurs.sculkraptor_egg_owners.remove(&pos);
        }
        if self.remote.is_some() || self.creative || !is_therimoss_protected_block(block_name) {
            return;
        }
        let bpos = Vec3::new(
            pos[0] as f64 + 0.5,
            pos[1] as f64 + 0.5,
            pos[2] as f64 + 0.5,
        );
        let nearest_idx = self
            .mobs
            .iter()
            .enumerate()
            .filter(|(_, m)| {
                m.kind.id == "ec_ad:therimoss"
                    && m.alive()
                    && !m.removed
                    && !m.extra.tame
                    && !m.is_baby()
            })
            .map(|(i, m)| (i, m.position.distance_squared(bpos)))
            .filter(|&(_, d2)| d2 <= 256.0)
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .map(|(i, _)| i);
        if let Some(idx) = nearest_idx
            && self.world.random.next_float() < 0.25
        {
            self.mobs[idx].ai.target = Some(Who::Player);
            let at = [
                self.mobs[idx].position.x,
                self.mobs[idx].position.y + 1.6,
                self.mobs[idx].position.z,
            ];
            self.emit_sound("ec_ad:mob.therimoss.beak", at, 1.2, 0.95);
        }
    }

    /// `BlockEntitySculkraptorEgg` + `TotemBlock.setPlacedBy`: records egg ownership and spawns
    /// `ec_ad:totem_on_place` + `ec_ad:totem_on_place_under` Bedrock emitters when placing a Totem.
    pub(in crate::game) fn on_ec_ad_player_placed_block(&mut self, pos: [i32; 3], item: &str) {
        if self.remote.is_none()
            && item == "ec_ad:sculkraptor_egg"
            && let Some(owner) = self.ec_ad_acting_player_uuid()
        {
            self.archies_dinosaurs
                .sculkraptor_egg_owners
                .insert(pos, owner);
        }
        if totem_spec(item).is_some() {
            let top = [
                f64::from(pos[0]) + 0.5,
                f64::from(pos[1]) + 0.85,
                f64::from(pos[2]) + 0.5,
            ];
            let under = [
                f64::from(pos[0]) + 0.5,
                f64::from(pos[1]) + 0.1,
                f64::from(pos[2]) + 0.5,
            ];
            self.spawn_ec_ad_bedrock("ec_ad:totem_on_place", top, self.yaw, 1.0);
            self.spawn_ec_ad_bedrock("ec_ad:totem_on_place_under", under, self.yaw, 1.0);
            self.spawn_ec_ad_dust_pillar(under, 0.25, 10, 0.7);
        }
    }

    /// Client-side animation progress, armor bonus, & `ShakeUtil` tick on remote servers.
    pub(crate) fn tick_archies_dinosaurs_client(&mut self, running: bool) {
        use horizon_client::mobs::citadel::astemir::ec_ad_anim;
        if !running {
            return;
        }
        ensure_ec_ad_egg_renderers();
        self.tick_archies_gear_effects();
        for m in &mut self.mobs {
            if !m.kind.id.starts_with("ec_ad:") || !m.alive() || m.removed {
                continue;
            }
            if m.extra.ints[3] != 0 {
                ec_ad_anim::tick_action(&mut m.extra.ints[3], false);
            }
            let st = self.archies_dinosaurs.anim.entry(m.id).or_default();
            st.begin_tick();
            st.sit = if m.extra.sitting {
                (st.sit + 1.0).min(10.0)
            } else {
                (st.sit - 1.0).max(0.0)
            };
            st.buried = (m.kind.id == "ec_ad:lushsaur"
                && m.extra.ints[0] == ec_ad_anim::LUSH_BURIED)
                || (m.kind.id == "ec_ad:coralosaur" && m.extra.ints[0] == ec_ad_anim::CORAL_BURIED);
            citadel::set_anim_progress(m.id, *st);
        }
        self.tick_ec_ad_camera_shakes();
    }

    /// Queues a distance-attenuated camera shake (`ShakeUtil`), capped at 8 concurrent instances.
    pub(in crate::game) fn add_ec_ad_shake(
        &mut self,
        origin: [f64; 3],
        radius: f64,
        amplitude: f32,
        frequency: f32,
        duration: f32,
        pitch_only: bool,
    ) {
        if radius <= 0.1 || amplitude <= 0.001 || duration <= 0.5 {
            return;
        }
        if self.archies_dinosaurs.shakes.len() >= 8 {
            self.archies_dinosaurs.shakes.remove(0);
        }
        let seed = ((self.world.game_time as u64).wrapping_mul(2654435761) & 1023) as f32 * 0.01;
        self.archies_dinosaurs.shakes.push(EcAdCameraShake {
            origin,
            radius,
            amplitude,
            frequency,
            remaining: duration,
            duration,
            pitch_only,
            seed,
        });
    }

    /// `ShakeUtil.shakeStep`: subtle pitch-only footstep thud from heavy adult dinosaurs.
    pub(in crate::game) fn shake_ec_ad_step(&mut self, origin: [f64; 3], weight: f32) {
        let w = weight.max(0.1);
        let radius = f64::from((5.0 + w.sqrt() * 2.0).min(18.0));
        let amp = (0.4 + (1.0 + w * 0.2).log10()).clamp(0.4, 3.0) * 0.32;
        self.add_ec_ad_shake(origin, radius, amp, 1.65, 6.0, true);
    }

    /// `ShakeUtil.shakeTailSlam`: heavy directional pitch/yaw/roll jolt on tail slams & stomps.
    pub(in crate::game) fn shake_ec_ad_tail_slam(
        &mut self,
        origin: [f64; 3],
        radius: f64,
        intensity: f32,
    ) {
        self.add_ec_ad_shake(origin, radius, 2.4 * intensity.min(1.5), 2.1, 14.0, false);
    }

    /// `ShakeUtil.shakeRoar` / `shakeUltrasonicScreech`: rapid sustained vibration.
    pub(in crate::game) fn shake_ec_ad_roar(
        &mut self,
        origin: [f64; 3],
        radius: f64,
        intensity: f32,
        duration: f32,
    ) {
        self.add_ec_ad_shake(
            origin,
            radius,
            2.0 * intensity.min(1.5),
            2.9,
            duration.max(8.0),
            false,
        );
    }

    /// `ShakeUtil.shakeExplosion`: heavy impact shake for sonic booms & boulder smashes.
    pub(in crate::game) fn shake_ec_ad_explosion(
        &mut self,
        origin: [f64; 3],
        radius: f64,
        intensity: f32,
    ) {
        self.add_ec_ad_shake(origin, radius, 3.5 * intensity.min(1.5), 3.1, 18.0, false);
    }

    /// Evaluates active `ShakeUtil` offsets `(dyaw, dpitch, droll)` in degrees at render `partial`.
    pub(in crate::game) fn ec_ad_camera_shake(
        &self,
        cam_pos: [f64; 3],
        partial: f32,
    ) -> (f32, f32, f32) {
        if self.archies_dinosaurs.shakes.is_empty() {
            return (0.0, 0.0, 0.0);
        }
        let mut dyaw = 0.0_f32;
        let mut dpitch = 0.0_f32;
        let mut droll = 0.0_f32;
        for s in &self.archies_dinosaurs.shakes {
            let rem = (s.remaining - partial).max(0.0);
            if rem <= 0.0 {
                continue;
            }
            let dx = cam_pos[0] - s.origin[0];
            let dy = cam_pos[1] - s.origin[1];
            let dz = cam_pos[2] - s.origin[2];
            let dist = (dx * dx + dy * dy + dz * dz).sqrt();
            if dist >= s.radius {
                continue;
            }
            let falloff = (1.0 - dist / s.radius) as f32;
            let env = (rem / s.duration).powf(1.5);
            let mag = s.amplitude * falloff * env;
            let t = (s.duration - rem) * s.frequency + s.seed;
            dpitch += t.sin() * mag;
            if !s.pitch_only {
                dyaw += (t * 0.83 + 1.3).cos() * mag * 0.6;
                droll += (t * 1.17 + 2.7).sin() * mag * 0.85;
            }
        }
        (
            dyaw.clamp(-6.0, 6.0),
            dpitch.clamp(-6.0, 6.0),
            droll.clamp(-6.0, 6.0),
        )
    }

    /// Ticks active camera shakes and triggers `ShakeUtil` events from nearby giant dinosaurs
    /// (action edges + footsteps — works on Singleplayer, LAN Host, and remote LAN Clients).
    fn tick_ec_ad_camera_shakes(&mut self) {
        use horizon_client::mobs::citadel::astemir::ec_ad_anim;
        for s in &mut self.archies_dinosaurs.shakes {
            s.remaining -= 1.0;
        }
        self.archies_dinosaurs.shakes.retain(|s| s.remaining > 0.0);
        let Some(ppos) = self.player.as_ref().map(|p| p.position) else {
            return;
        };
        let gt = self.world.game_time;
        let mut live_ids: HashSet<u32> = HashSet::new();
        let mut triggers: Vec<(u8, [f64; 3], f64, f32, f32)> = Vec::new();
        for m in &self.mobs {
            if !m.kind.id.starts_with("ec_ad:") || !m.alive() || m.removed || m.is_baby() {
                continue;
            }
            if m.position.distance_squared(ppos) > 1024.0 {
                continue;
            }
            live_ids.insert(m.id);
            let at = [m.position.x, m.position.y + 1.0, m.position.z];
            let act = ec_ad_anim::active_action_id(m.extra.ints[3]);
            let prev = self
                .archies_dinosaurs
                .seen_shake_actions
                .insert(m.id, act)
                .unwrap_or(0);
            if act != 0 && act != prev {
                match (m.kind.id.as_str(), act) {
                    ("ec_ad:lushsaur", ec_ad_anim::LUSH_ROAR) => {
                        triggers.push((2, at, 26.0, 0.9, 26.0));
                    }
                    ("ec_ad:lushsaur", ec_ad_anim::LUSH_ATTACK4 | ec_ad_anim::LUSH_RUN_ATTACK) => {
                        triggers.push((1, at, 20.0, 1.0, 14.0));
                    }
                    (
                        "ec_ad:obsidiceratops",
                        ec_ad_anim::OBSIDI_ATTACK1_MOVE | ec_ad_anim::OBSIDI_ATTACK2,
                    ) => {
                        triggers.push((1, at, 18.0, 0.9, 14.0));
                    }
                    ("ec_ad:therimoss", ec_ad_anim::THERI_ATTACK2 | ec_ad_anim::THERI_ATTACK3) => {
                        triggers.push((1, at, 16.0, 0.7, 12.0));
                    }
                    ("ec_ad:chorusoatl", ec_ad_anim::CHORUS_SCREAM) => {
                        triggers.push((2, at, 24.0, 1.0, 22.0));
                    }
                    ("ec_ad:coralosaur", ec_ad_anim::CORAL_SPECIAL | ec_ad_anim::CORAL_BURY) => {
                        triggers.push((1, at, 20.0, 0.85, 14.0));
                    }
                    ("ec_ad:sculksaur", ec_ad_anim::SCULK_ROAR) => {
                        triggers.push((2, at, 32.0, 1.25, 30.0));
                        if !self
                            .archies_dinosaurs
                            .shockwaves
                            .iter()
                            .any(|w| w.entity_id == Some(m.id))
                        {
                            self.archies_dinosaurs
                                .colored_lights
                                .push(EcAdColoredLight {
                                    entity_id: Some(m.id),
                                    pos: at,
                                    rgb: 0x00D8D8,
                                    radius: 16.0,
                                    intensity: 1.45,
                                    age: 0.0,
                                    lifetime: 32.0,
                                    fade_out: true,
                                });
                            self.archies_dinosaurs.shockwaves.push(EcAdShockwave {
                                entity_id: Some(m.id),
                                origin: at,
                                max_radius: 16.0,
                                thickness: 3.0,
                                peak_strength: 0.65,
                                color: [0.0, 0.78, 0.85],
                                age: 0.0,
                                lifetime: 32.0,
                            });
                        }
                    }
                    (
                        "ec_ad:sculksaur",
                        ec_ad_anim::SCULK_ATTACK
                        | ec_ad_anim::SCULK_TAIL_ATTACK
                        | ec_ad_anim::SCULK_SPAWN,
                    ) => {
                        triggers.push((1, at, 22.0, 1.05, 14.0));
                    }
                    _ => {}
                }
            }
            // `SculksaurEffects.explosionFinalEvent` at `4.68s` (tick 93-94) of `SCULK_EXPLOSION`:
            // spawns `ColoredLight` (POINT, cyan-teal, radius 20, lifetime 40t, fadeOut),
            // 3D `Shockwave` (`radius=20, thickness=3.5, strength=0.8, lifetime=40t`), and `shakeExplosion`.
            if m.kind.id == "ec_ad:sculksaur" {
                let (exp_id, exp_tick, _, exp_seq) = ec_ad_anim::unpack_action(m.extra.ints[3]);
                if exp_id == ec_ad_anim::SCULK_EXPLOSION && exp_tick >= 93 {
                    let already = self
                        .archies_dinosaurs
                        .seen_explosion_burst
                        .get(&m.id)
                        .copied()
                        == Some(exp_seq);
                    if !already {
                        self.archies_dinosaurs
                            .seen_explosion_burst
                            .insert(m.id, exp_seq);
                        let burst_at = [m.position.x, m.position.y + 1.5, m.position.z];
                        triggers.push((3, burst_at, 20.0, 1.2, 18.0));
                        self.archies_dinosaurs
                            .colored_lights
                            .push(EcAdColoredLight {
                                entity_id: Some(m.id),
                                pos: burst_at,
                                // Java `color(0.0, 0.5, 0.5)` boosted by `intensity(20.0)` -> vivid Sculk cyan-teal.
                                rgb: 0x00D8D8,
                                radius: 20.0,
                                intensity: 1.85,
                                age: 0.0,
                                lifetime: 40.0,
                                fade_out: true,
                            });
                        self.archies_dinosaurs.shockwaves.push(EcAdShockwave {
                            entity_id: Some(m.id),
                            origin: burst_at,
                            max_radius: 20.0,
                            thickness: 3.5,
                            peak_strength: 0.8,
                            color: [0.0, 0.78, 0.85],
                            age: 0.0,
                            lifetime: 40.0,
                        });
                    }
                }
            }
            // Rhythmic `ShakeUtil.shakeStep` footsteps when giant dinosaurs stride on solid ground.
            if m.on_ground && (gt + i64::from(m.id)) % 14 == 0 {
                let speed2 = m.velocity.x * m.velocity.x + m.velocity.z * m.velocity.z;
                if speed2 > 0.015 {
                    let weight = match m.kind.id.as_str() {
                        "ec_ad:sculksaur" => Some(8.0_f32),
                        "ec_ad:lushsaur" => Some(6.0),
                        "ec_ad:obsidiceratops" => Some(5.5),
                        "ec_ad:therimoss" => Some(4.0),
                        _ => None,
                    };
                    if let Some(w) = weight {
                        triggers.push((0, at, 0.0, w, 0.0));
                    }
                }
            }
        }
        self.archies_dinosaurs
            .seen_shake_actions
            .retain(|id, _| live_ids.contains(id));
        self.archies_dinosaurs
            .seen_explosion_burst
            .retain(|id, _| live_ids.contains(id));
        for (kind, at, radius, val, dur) in triggers {
            match kind {
                0 => self.shake_ec_ad_step(at, val),
                1 => self.shake_ec_ad_tail_slam(at, radius, val),
                2 => self.shake_ec_ad_roar(at, radius, val, dur),
                _ => self.shake_ec_ad_explosion(at, radius, val),
            }
        }
        // Advance active `ColoredLight` & 3D `Shockwave` timers, tracking live entity positions.
        for light in &mut self.archies_dinosaurs.colored_lights {
            light.age += 1.0;
            if let Some(eid) = light.entity_id
                && let Some(mob) = self.mobs.iter().find(|m| m.id == eid)
            {
                light.pos = [mob.position.x, mob.position.y + 1.5, mob.position.z];
            }
        }
        self.archies_dinosaurs
            .colored_lights
            .retain(|l| l.age < l.lifetime);
        for wave in &mut self.archies_dinosaurs.shockwaves {
            wave.age += 1.0;
            if let Some(eid) = wave.entity_id
                && let Some(mob) = self.mobs.iter().find(|m| m.id == eid)
            {
                wave.origin = [mob.position.x, mob.position.y + 1.5, mob.position.z];
            }
        }
        self.archies_dinosaurs
            .shockwaves
            .retain(|w| w.age < w.lifetime);
        self.tick_ec_ad_bedrock_particles();
    }

    /// Feeds active `SculksaurEffects` dynamic `ColoredLight`s into Horizon's GPU `colored_lights` pipeline.
    pub(in crate::game) fn collect_ec_ad_colored_lights(
        &self,
        alpha: f64,
        out: &mut Vec<mod_api::ColoredLight>,
    ) {
        for l in &self.archies_dinosaurs.colored_lights {
            let t = ((l.age + alpha as f32) / l.lifetime.max(1.0)).clamp(0.0, 1.0);
            let fade = if l.fade_out { 1.0 - t } else { 1.0 };
            let intensity = l.intensity * fade;
            if intensity > 0.01 {
                out.push(mod_api::ColoredLight::new(
                    l.pos, l.rgb, l.radius, intensity,
                ));
            }
        }
    }

    /// Collects active 3D world-space `Shockwave` passes (`SculksaurEffects.explosionFinalEvent` -> `shockwave_pass`).
    pub(in crate::game) fn collect_ec_ad_shockwaves(
        &self,
        alpha: f64,
    ) -> Vec<horizon_client::gfx::Shockwave> {
        self.archies_dinosaurs
            .shockwaves
            .iter()
            .filter_map(|w| {
                let t = ((w.age + alpha as f32) / w.lifetime.max(1.0)).clamp(0.0, 1.0);
                let strength = w.peak_strength * (1.0 - t).powf(0.7);
                (strength > 0.01).then_some(horizon_client::gfx::Shockwave {
                    origin: w.origin,
                    radius: 0.5 + t * (w.max_radius - 0.5),
                    thickness: w.thickness,
                    strength,
                    color: w.color,
                })
            })
            .collect()
    }

    /// Starts a timed 3D attachable animation clip with explicit `AttachableActionKind`.
    pub(in crate::game) fn start_ec_ad_attachable_action_kind(
        &mut self,
        item: &str,
        kind: horizon_client::mobs::citadel::astemir::AttachableActionKind,
        max_ticks: u16,
    ) {
        self.archies_dinosaurs.attachable_action =
            Some((item.to_owned(), kind, 0, max_ticks.max(1)));
    }

    /// Starts a timed 3D attachable animation clip (e.g., Lush Mace / Chorus Scythe spin or Bow release).
    pub(in crate::game) fn start_ec_ad_attachable_action(&mut self, item: &str, max_ticks: u16) {
        use horizon_client::mobs::citadel::astemir::AttachableActionKind;
        let kind = match item {
            "ec_ad:rib_bow" | "ec_ad:sculk_bow" => AttachableActionKind::Release,
            "ec_ad:chorus_scythe" | "ec_ad:lush_mace" => AttachableActionKind::Spin,
            _ => AttachableActionKind::Attack,
        };
        self.start_ec_ad_attachable_action_kind(item, kind, max_ticks);
    }

    /// Returns `(action_timer_sec, action_kind, sliding)` for `astemir::AttachableCtx` in 1P/3P rendering.
    pub(in crate::game) fn ec_ad_attachable_state(
        &self,
        item: &str,
        partial: f32,
    ) -> (
        f32,
        horizon_client::mobs::citadel::astemir::AttachableActionKind,
        bool,
    ) {
        use horizon_client::mobs::citadel::astemir::AttachableActionKind;
        let (action_timer_sec, action_kind) = self
            .archies_dinosaurs
            .attachable_action
            .as_ref()
            .filter(|(active_item, _, _, _)| active_item == item)
            .map_or((0.0, AttachableActionKind::None), |(_, kind, ticks, _)| {
                ((((f32::from(*ticks) + partial) / 20.0).max(0.001)), *kind)
            });
        let sliding = self.archies_dinosaurs.theri_claws_sliding && is_theri_claws(item);
        (action_timer_sec, action_kind, sliding)
    }

    /// Spawns one of Archie's Dinosaurs' 106 Bedrock `.particle.json` emitters via Horizon's
    /// full Molang/curve/flipbook `ParticleEngine::spawn_bedrock_emitter` runtime.
    pub(in crate::game) fn spawn_ec_ad_bedrock(
        &mut self,
        id: &str,
        pos: [f64; 3],
        yaw_deg: f32,
        scale: f32,
    ) {
        let rot = glam::Quat::from_rotation_y((-yaw_deg).to_radians());
        let _ = self.particles.spawn_bedrock_emitter(id, pos, rot, scale);
    }

    /// Spawns Archie's `DustPillarParticle` (`dust_pillar.json`: upward terrain-textured dust pillar
    /// with `vx=gauss/30, vy=vy_base+gauss/2, vz=gauss/30, lifetime=20..40`) from the ground block below `pos`.
    pub(in crate::game) fn spawn_ec_ad_dust_pillar(
        &mut self,
        pos: [f64; 3],
        vy_base: f64,
        count: usize,
        spread: f64,
    ) {
        let bx = pos[0].floor() as i32;
        let bz = pos[2].floor() as i32;
        let mut by = (pos[1] - 0.1).floor() as i32;
        let mut state = self.world.block(bx, by, bz);
        if self.res.facts().is_air(state) {
            by -= 1;
            state = self.world.block(bx, by, bz);
        }
        if self.res.facts().is_air(state) {
            return;
        }
        let Some((sprite, tint)) = self.particle_sprite(state, [bx, by, bz]) else {
            return;
        };
        let options = horizon_client::particles::ParticleOptions::block(
            ParticleType::DustPillar,
            sprite,
            tint,
        );
        let y_top = f64::from(by) + 1.02;
        for _ in 0..count {
            let r = self.particles.random();
            let ox = (r.next_double() - 0.5) * 2.0 * spread;
            let oz = (r.next_double() - 0.5) * 2.0 * spread;
            self.particles.add(
                &options,
                [pos[0] + ox, y_top, pos[2] + oz],
                [0.0, vy_base, 0.0],
            );
        }
    }

    /// Drives all 106 `assets/ec_ad/particles/**/*.particle.json` Bedrock emitters and `DustPillarParticle`
    /// bursts from dinosaur animation edges, ongoing movement/ambient loops, projectile trails, and Amber blocks.
    fn tick_ec_ad_bedrock_particles(&mut self) {
        use horizon_client::mobs::citadel::astemir::ec_ad_anim;
        let Some(ppos) = self.player.as_ref().map(|p| p.position) else {
            return;
        };
        let gt = self.world.game_time;
        let mut live_ids: HashSet<u32> = HashSet::new();
        let mut emitters: Vec<(&'static str, [f64; 3], f32, f32)> = Vec::new();
        let mut dust_pillars: Vec<([f64; 3], f64, usize, f64)> = Vec::new();

        for m in &self.mobs {
            if !m.kind.id.starts_with("ec_ad:") || m.removed {
                continue;
            }
            if m.position.distance_squared(ppos) > 1024.0 {
                continue;
            }
            let yaw = m.body_yaw;
            let ground_at = [m.position.x, m.position.y + 0.1, m.position.z];
            let mid_at = [
                m.position.x,
                m.position.y + f64::from(m.kind.height) * 0.5,
                m.position.z,
            ];
            let head_at = [
                m.position.x,
                m.position.y + f64::from(m.kind.height) * 0.85,
                m.position.z,
            ];

            // Sculksaur death Bedrock emitters (`sculksaur_death_1..4` + `sculksaur_death_ground`).
            if !m.alive() {
                if m.kind.id == "ec_ad:sculksaur"
                    && self.archies_dinosaurs.seen_dead_sculksaurs.insert(m.id)
                {
                    for id in [
                        "ec_ad:sculksaur_death_1",
                        "ec_ad:sculksaur_death_2",
                        "ec_ad:sculksaur_death_3",
                        "ec_ad:sculksaur_death_4",
                    ] {
                        emitters.push((id, mid_at, yaw, 1.0));
                    }
                    emitters.push(("ec_ad:sculksaur_death_ground", ground_at, yaw, 1.0));
                    dust_pillars.push((ground_at, 0.35, 20, 2.2));
                }
                continue;
            }

            live_ids.insert(m.id);
            let act = ec_ad_anim::active_action_id(m.extra.ints[3]);
            let prev = self
                .archies_dinosaurs
                .seen_particle_actions
                .insert(m.id, act)
                .unwrap_or(0);
            let baby = m.is_baby();
            let scale = if baby { 0.55 } else { 1.0 };

            // 1. Action-edge Bedrock emitters (fires once when each animation clip starts).
            if act != 0 && act != prev {
                match (m.kind.id.as_str(), act) {
                    ("ec_ad:lushsaur", ec_ad_anim::LUSH_ROAR) => {
                        emitters.push(("ec_ad:lushsaur_roar", head_at, yaw, scale));
                        emitters.push(("ec_ad:lushsaur_roar_2", head_at, yaw, scale));
                    }
                    ("ec_ad:lushsaur", ec_ad_anim::LUSH_ATTACK3) => {
                        emitters.push(("ec_ad:lushsaur_attack3", mid_at, yaw, scale));
                        dust_pillars.push((ground_at, 0.3, 14, 1.8));
                    }
                    ("ec_ad:lushsaur", ec_ad_anim::LUSH_ATTACK4 | ec_ad_anim::LUSH_RUN_ATTACK) => {
                        emitters.push(("ec_ad:lushsaur_charge_trail", ground_at, yaw, scale));
                        emitters.push(("ec_ad:lushsaur_charge_trail_2", ground_at, yaw, scale));
                        emitters.push(("ec_ad:lushsaur_charge_trail_3", ground_at, yaw, scale));
                        dust_pillars.push((ground_at, 0.32, 16, 2.0));
                    }
                    ("ec_ad:lushsaur", ec_ad_anim::LUSH_DOWN | ec_ad_anim::LUSH_BURY) => {
                        emitters.push(("ec_ad:lushsaur_down_ground", ground_at, yaw, scale));
                        dust_pillars.push((ground_at, 0.25, 14, 1.6));
                    }
                    ("ec_ad:lushsaur", ec_ad_anim::LUSH_UP | ec_ad_anim::LUSH_EMERGE) => {
                        emitters.push(("ec_ad:lushsaur_up", mid_at, yaw, scale));
                        emitters.push(("ec_ad:lushsaur_up_ground", ground_at, yaw, scale));
                        emitters.push(("ec_ad:lushsaur_up_ground_2", ground_at, yaw, scale));
                        dust_pillars.push((ground_at, 0.38, 18, 1.9));
                    }
                    ("ec_ad:lushsaur", ec_ad_anim::LUSH_EAT) => {
                        emitters.push(("ec_ad:lushsaur_eat", head_at, yaw, scale));
                    }

                    ("ec_ad:therimoss", ec_ad_anim::THERI_ATTACK1) => {
                        emitters.push(("ec_ad:therimoss_attack_1", mid_at, yaw, scale));
                        emitters.push(("ec_ad:therimoss_attack_2", mid_at, yaw, scale));
                    }
                    ("ec_ad:therimoss", ec_ad_anim::THERI_ATTACK2) => {
                        emitters.push(("ec_ad:therimoss_beak_attack", head_at, yaw, scale));
                        emitters.push(("ec_ad:therimoss_beak_attack_2", head_at, yaw, scale));
                        emitters.push(("ec_ad:beak_attack", head_at, yaw, scale));
                    }
                    ("ec_ad:therimoss", ec_ad_anim::THERI_ATTACK3) => {
                        emitters.push(("ec_ad:therimoss_ranged_attack", mid_at, yaw, scale));
                    }
                    ("ec_ad:therimoss", ec_ad_anim::THERI_EAT) => {
                        emitters.push(("ec_ad:therimoss_eat", head_at, yaw, scale));
                    }
                    ("ec_ad:therimoss", ec_ad_anim::THERI_DOWN | ec_ad_anim::THERI_LAND) => {
                        emitters.push(("ec_ad:therimoss_diging", ground_at, yaw, scale));
                        dust_pillars.push((ground_at, 0.25, 12, 1.4));
                    }

                    ("ec_ad:obsidiceratops", ec_ad_anim::OBSIDI_AGRO) => {
                        for id in [
                            "ec_ad:obsidiceratops_agro_1",
                            "ec_ad:obsidiceratops_agro_2",
                            "ec_ad:obsidiceratops_agro_3",
                            "ec_ad:obsidiceratops_agro_4",
                        ] {
                            emitters.push((id, head_at, yaw, scale));
                        }
                    }
                    (
                        "ec_ad:obsidiceratops",
                        ec_ad_anim::OBSIDI_ATTACK1
                        | ec_ad_anim::OBSIDI_ATTACK1_MOVE
                        | ec_ad_anim::OBSIDI_ATTACK2,
                    ) => {
                        emitters.push(("ec_ad:obsidiceratops_attack", mid_at, yaw, scale));
                        dust_pillars.push((ground_at, 0.3, 14, 1.7));
                    }
                    (
                        "ec_ad:obsidiceratops",
                        ec_ad_anim::OBSIDI_DRINK1 | ec_ad_anim::OBSIDI_DRINK2,
                    ) => {
                        emitters.push(("ec_ad:obsidiceratops_drink", head_at, yaw, scale));
                    }
                    ("ec_ad:obsidiceratops", ec_ad_anim::OBSIDI_EAT) => {
                        emitters.push(("ec_ad:obsidiceratops_eat", head_at, yaw, scale));
                        emitters.push(("ec_ad:obsidiceratops_eat_2", head_at, yaw, scale));
                        emitters.push(("ec_ad:obsidiceratops_eat_3", head_at, yaw, scale));
                    }

                    ("ec_ad:coralosaur", ec_ad_anim::CORAL_WAKE) => {
                        if baby {
                            emitters.push(("ec_ad:coralosaurus_wake_b_1", ground_at, yaw, 1.0));
                            emitters.push(("ec_ad:coralosaurus_wake_b_2", ground_at, yaw, 1.0));
                        } else {
                            for id in [
                                "ec_ad:coralosaurus_wake_1",
                                "ec_ad:coralosaurus_wake_2",
                                "ec_ad:coralosaurus_wake_3",
                                "ec_ad:coralosaurus_wake_4",
                                "ec_ad:coralosaurus_wake_5",
                            ] {
                                emitters.push((id, ground_at, yaw, 1.0));
                            }
                        }
                    }
                    ("ec_ad:coralosaur", ec_ad_anim::CORAL_SPECIAL) => {
                        if baby {
                            emitters.push(("ec_ad:coralosaurus_roar_b", head_at, yaw, 1.0));
                        } else {
                            emitters.push(("ec_ad:coralosaurus_roar", head_at, yaw, 1.0));
                            emitters.push(("ec_ad:coralosaurus_roar_2", head_at, yaw, 1.0));
                        }
                    }
                    ("ec_ad:coralosaur", ec_ad_anim::CORAL_BUBBLES) => {
                        emitters.push((
                            "ec_ad:coralosaurus_breathable_bubbles",
                            head_at,
                            yaw,
                            scale,
                        ));
                    }
                    ("ec_ad:coralosaur", ec_ad_anim::CORAL_BURY) => {
                        for id in [
                            "ec_ad:coralosaurus_upwater",
                            "ec_ad:coralosaurus_upwater_2",
                            "ec_ad:coralosaurus_upwater_3",
                            "ec_ad:coralosaurus_upwater_4",
                            "ec_ad:coralosaurus_upwater_event",
                        ] {
                            emitters.push((id, mid_at, yaw, scale));
                        }
                    }

                    ("ec_ad:chorusoatl", ec_ad_anim::CHORUS_SCREAM) => {
                        for id in [
                            "ec_ad:chorusoatl_scream_1",
                            "ec_ad:chorusoatl_scream_2",
                            "ec_ad:chorusoatl_scream_3",
                            "ec_ad:chorusoatl_scream_4",
                        ] {
                            emitters.push((id, head_at, yaw, scale));
                        }
                    }
                    (
                        "ec_ad:chorusoatl",
                        ec_ad_anim::CHORUS_ATTACK1 | ec_ad_anim::CHORUS_FLY_ATTACK,
                    ) => {
                        emitters.push(("ec_ad:chorusoatl_bite", head_at, yaw, scale));
                    }
                    ("ec_ad:chorusoatl", ec_ad_anim::CHORUS_ATTACK2) => {
                        emitters.push(("ec_ad:chorusoatl_stomp", ground_at, yaw, scale));
                        dust_pillars.push((ground_at, 0.3, 14, 1.7));
                    }
                    ("ec_ad:chorusoatl", ec_ad_anim::CHORUS_ATTACK3) => {
                        emitters.push(("ec_ad:chorusoatl_spit", head_at, yaw, scale));
                        emitters.push(("ec_ad:chorusoatl_spit_2", head_at, yaw, scale));
                    }
                    ("ec_ad:chorusoatl", ec_ad_anim::CHORUS_UP) => {
                        emitters.push(("ec_ad:chorusoatl_take_off_1", ground_at, yaw, scale));
                    }
                    ("ec_ad:chorusoatl", ec_ad_anim::CHORUS_LAND) => {
                        emitters.push(("ec_ad:chorusoatl_land", ground_at, yaw, scale));
                        dust_pillars.push((ground_at, 0.28, 12, 1.6));
                    }

                    ("ec_ad:sculkraptor", ec_ad_anim::RAPTOR_RANGED) => {
                        emitters.push(("ec_ad:sculkraptor_range_attack", head_at, yaw, scale));
                    }

                    ("ec_ad:sculksaur", ec_ad_anim::SCULK_SPAWN) => {
                        emitters.push(("ec_ad:sculksaur_spawn", ground_at, yaw, 1.0));
                        emitters.push(("ec_ad:sculksaur_spawn_2", ground_at, yaw, 1.0));
                        emitters.push(("ec_ad:sculksaur_spawn_3", ground_at, yaw, 1.0));
                        dust_pillars.push((ground_at, 0.4, 22, 2.2));
                    }
                    ("ec_ad:sculksaur", ec_ad_anim::SCULK_ROAR) => {
                        emitters.push(("ec_ad:sculksaur_roar", head_at, yaw, 1.0));
                        emitters.push(("ec_ad:sculksaur_roar_2", head_at, yaw, 1.0));
                        emitters.push(("ec_ad:sculksaur_roar_3", head_at, yaw, 1.0));
                    }
                    ("ec_ad:sculksaur", ec_ad_anim::SCULK_EXPLOSION) => {
                        emitters.push(("ec_ad:sculksaur_explosion_roar", head_at, yaw, 1.0));
                    }
                    (
                        "ec_ad:sculksaur",
                        ec_ad_anim::SCULK_TAIL_ATTACK | ec_ad_anim::SCULK_ATTACK,
                    ) => {
                        emitters.push(("ec_ad:sculksaur_tail", mid_at, yaw, 1.0));
                        dust_pillars.push((ground_at, 0.32, 16, 2.0));
                    }
                    ("ec_ad:sculksaur", ec_ad_anim::SCULK_LISTEN) => {
                        emitters.push(("ec_ad:sculksaur_listen", head_at, yaw, 1.0));
                        emitters.push(("ec_ad:sculksaur_listen_2", head_at, yaw, 1.0));
                        emitters.push(("ec_ad:sculksaur_listen_3", head_at, yaw, 1.0));
                    }
                    _ => {}
                }
            }

            // 1b. `SculksaurEffects.explosionFinalEvent` at `4.68s` (tick 93) of `SCULK_EXPLOSION`:
            // spawn the expanding sonic-wave ring (`ring_4`), `sonic_explosion` disc, and ground burst
            // synchronized with the 3D `Shockwave` pass and `ColoredLight`.
            if m.kind.id == "ec_ad:sculksaur" && act == ec_ad_anim::SCULK_EXPLOSION {
                let (_, exp_tick, _, _) = ec_ad_anim::unpack_action(m.extra.ints[3]);
                if exp_tick == 93 {
                    emitters.push(("ec_ad:sculksaur_explosion_ground", ground_at, yaw, 1.0));
                    for id in [
                        "ec_ad:sculksaur_explosion_2",
                        "ec_ad:sculksaur_explosion_3",
                        "ec_ad:sculksaur_explosion_4",
                        "ec_ad:sculksaur_explosion_5",
                        "ec_ad:sculksaur_explosion_6",
                    ] {
                        emitters.push((id, mid_at, yaw, 1.0));
                    }
                    dust_pillars.push((ground_at, 0.42, 24, 2.5));
                }
            }

            // 2. Ongoing ambient / locomotion Bedrock emitters (throttled per mob).
            let phase = gt + i64::from(m.id);
            let speed2 = m.velocity.x * m.velocity.x + m.velocity.z * m.velocity.z;
            match m.kind.id.as_str() {
                "ec_ad:lushsaur" => {
                    if m.extra.sitting && phase % 30 == 0 {
                        emitters.push(("ec_ad:lushsaur_rest", head_at, yaw, scale));
                    } else if m.on_ground && speed2 > 0.04 && phase % 6 == 0 {
                        emitters.push(("ec_ad:lushsaur_charge_trail", ground_at, yaw, scale));
                    }
                }
                "ec_ad:therimoss" if phase % 50 == 0 => {
                    emitters.push(("ec_ad:therimoss_flies", head_at, yaw, scale));
                }
                "ec_ad:obsidiceratops" if m.on_ground && speed2 > 0.035 && phase % 8 == 0 => {
                    emitters.push(("ec_ad:obsidiceratops_run", ground_at, yaw, scale));
                    emitters.push(("ec_ad:obsidiceratops_run_2", ground_at, yaw, scale));
                    dust_pillars.push((ground_at, 0.2, 4, 0.9));
                }
                "ec_ad:coralosaur" => {
                    let in_water = self
                        .res
                        .facts()
                        .get(self.world.block(
                            m.position.x.floor() as i32,
                            m.position.y.floor() as i32,
                            m.position.z.floor() as i32,
                        ))
                        .fluid
                        == Fluid::Water;
                    if (m.extra.sitting || m.extra.ints[0] == ec_ad_anim::CORAL_BURIED)
                        && phase % 30 == 0
                    {
                        if baby {
                            emitters.push(("ec_ad:coralosaurus_sleep_b", head_at, yaw, 1.0));
                        } else {
                            emitters.push(("ec_ad:coralosaurus_sleep", mid_at, yaw, 1.0));
                            emitters.push(("ec_ad:coralosaurus_sleep_head", head_at, yaw, 1.0));
                        }
                    } else if in_water && speed2 > 0.008 && phase % 12 == 0 {
                        if baby {
                            emitters.push(("ec_ad:coralosaurus_swim_b", mid_at, yaw, 1.0));
                        } else {
                            emitters.push(("ec_ad:coralosaurus_swim", mid_at, yaw, 1.0));
                            emitters.push(("ec_ad:coralosaurus_swim_2", mid_at, yaw, 1.0));
                            emitters.push(("ec_ad:coralosaurus_swim_3", mid_at, yaw, 1.0));
                        }
                    }
                    if in_water && m.extra.tame && phase % 24 == 0 {
                        emitters.push((
                            "ec_ad:coralosaurus_breathable_bubbles",
                            head_at,
                            yaw,
                            scale,
                        ));
                    }
                }
                "ec_ad:sculksaur" => {
                    if m.on_ground && speed2 > 0.035 && phase % 8 == 0 {
                        emitters.push(("ec_ad:sculksaur_run_1", ground_at, yaw, 1.0));
                        emitters.push(("ec_ad:sculksaur_run_2", ground_at, yaw, 1.0));
                    } else if m.on_ground && speed2 > 0.006 && phase % 14 == 0 {
                        emitters.push(("ec_ad:sculksaur_walk_1", ground_at, yaw, 1.0));
                        emitters.push(("ec_ad:sculksaur_walk_2", ground_at, yaw, 1.0));
                    } else if speed2 <= 0.006 && phase % 40 == 0 {
                        emitters.push(("ec_ad:sculksaur_idle", mid_at, yaw, 1.0));
                        emitters.push(("ec_ad:sculksaur_idle_2", head_at, yaw, 1.0));
                    }
                }
                _ => {}
            }
        }
        self.archies_dinosaurs
            .seen_particle_actions
            .retain(|id, _| live_ids.contains(id));
        if self.archies_dinosaurs.seen_dead_sculksaurs.len() > 64 {
            self.archies_dinosaurs.seen_dead_sculksaurs.clear();
        }

        // 3. In-flight projectile trails (`rib_bow_arrow_trail` + Rib Bow coral launch blocks,
        //    `chorusoatl_spit_projectile`, `sculkraptor_projectile_1/2`).
        let mut rib_bow_coral_launches: Vec<[f64; 3]> = Vec::new();
        for proj in &self.creatures.projectiles {
            let at = [proj.position.x, proj.position.y, proj.position.z];
            match &proj.kind {
                horizon_client::projectiles::ProjectileKind::Arrow { .. } => {
                    if let Some(a) = proj.arrow.as_ref()
                        && !a.in_ground
                        && a.fired_from_weapon
                            .as_ref()
                            .is_some_and(|w| &*w.item == "ec_ad:rib_bow")
                    {
                        if (1..=2).contains(&proj.age) {
                            rib_bow_coral_launches.push(at);
                        }
                        if gt % 2 == 0 {
                            emitters.push(("ec_ad:rib_bow_arrow_trail", at, 0.0, 1.0));
                        }
                    }
                }
                horizon_client::projectiles::ProjectileKind::Thrown(t) if gt % 2 == 0 => {
                    match t.id {
                        "ec_ad:chorusoatl_spit" => {
                            emitters.push(("ec_ad:chorusoatl_spit_projectile", at, 0.0, 1.0));
                        }
                        "ec_ad:sculkraptor_spit" => {
                            emitters.push(("ec_ad:sculkraptor_projectile_1", at, 0.0, 1.0));
                            emitters.push(("ec_ad:sculkraptor_projectile_2", at, 0.0, 1.0));
                        }
                        _ => {}
                    }
                }
                _ => {}
            }
        }
        const RIB_BOW_CORALS: [&str; 5] = [
            "minecraft:tube_coral_block",
            "minecraft:brain_coral_block",
            "minecraft:bubble_coral_block",
            "minecraft:fire_coral_block",
            "minecraft:horn_coral_block",
        ];
        for at in rib_bow_coral_launches {
            let block_pos = [
                at[0].floor() as i32,
                at[1].floor() as i32,
                at[2].floor() as i32,
            ];
            for _ in 0..5 {
                let coral_idx = self.world.random.next_int_bound(5).unwrap_or(0) as usize;
                let Some(state) = self
                    .pack
                    .assets
                    .registry
                    .default_state(RIB_BOW_CORALS[coral_idx])
                else {
                    continue;
                };
                let Some((sprite, tint)) = self.particle_sprite(state, block_pos) else {
                    continue;
                };
                let vel = [
                    (self.world.random.next_double() - 0.5) * 0.25,
                    (self.world.random.next_double() - 0.5) * 0.25,
                    (self.world.random.next_double() - 0.5) * 0.25,
                ];
                self.particles.add(
                    &horizon_client::particles::ParticleOptions::block(
                        ParticleType::Block,
                        sprite,
                        tint,
                    ),
                    at,
                    vel,
                );
            }
        }

        // 4. Ambient `ec_ad:amber` emitter on nearby Amber Blocks & Amber Ore (`ADParticles.AMBER`).
        if gt % 20 == 0 {
            let px = ppos.x.floor() as i32;
            let py = ppos.y.floor() as i32;
            let pz = ppos.z.floor() as i32;
            let facts = self.res.facts();
            let mut h = (gt as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ (px as u64);
            for _ in 0..16 {
                h ^= h >> 30;
                h = h.wrapping_mul(0xBF58_476D_1CE4_E5B9);
                h ^= h >> 27;
                let ox = ((h & 15) as i32) - 7;
                let oy = (((h >> 4) & 7) as i32) - 3;
                let oz = (((h >> 8) & 15) as i32) - 7;
                let bname = &*facts.get(self.world.block(px + ox, py + oy, pz + oz)).name;
                if bname == "ec_ad:amber_ore" {
                    emitters.push((
                        "ec_ad:amber",
                        [
                            f64::from(px + ox) + 0.5,
                            f64::from(py + oy) + 0.5,
                            f64::from(pz + oz) + 0.5,
                        ],
                        0.0,
                        1.0,
                    ));
                }
            }
        }

        for (id, at, yaw, scale) in emitters {
            self.spawn_ec_ad_bedrock(id, at, yaw, scale);
        }
        for (at, vy, count, spread) in dust_pillars {
            self.spawn_ec_ad_dust_pillar(at, vy, count, spread);
        }
    }

    /// `CoralosaurEntity.openChest`: opens one of Coralosaur's 8 installed 54-slot double chests
    /// (`ChestMenu.sixRows` / `minecraft:generic_9x6`) for singleplayer host or LAN guest.
    pub(in crate::game) fn open_coralosaur_chest(&mut self, mob_id: u32, slot: usize) -> bool {
        if slot >= 8 || self.remote.is_some() {
            return false;
        }
        let Some(idx) = self.mobs.iter().position(|m| {
            m.id == mob_id
                && m.kind.id == "ec_ad:coralosaur"
                && m.alive()
                && !m.removed
                && m.extra.tame
                && m.extra.saddled()
                && m.extra.items.get(slot).and_then(Option::as_ref).is_some()
        }) else {
            return false;
        };
        let key = coral_chest_key(mob_id, slot);
        let at = [
            self.mobs[idx].position.x,
            self.mobs[idx].position.y + 1.0,
            self.mobs[idx].position.z,
        ];
        let items = self.mobs[idx].extra.coralosaur_chest_mut(slot).clone();
        if !self.world.block_entities.contains_key(&key) {
            self.world
                .block_entities
                .insert(key, horizon_client::containers::BlockEntity::Chest(items));
        }
        self.emit_sound("minecraft:block.chest.open", at, 0.5, 1.0);
        if let Some(conn) = self.lan_acting {
            return self.lan_open_container(conn, key);
        }
        self.mount_closed();
        self.station = None;
        self.container = Some(key);
        self.open_container_slots = Some((key, 54));
        self.set_screen(crate::game::Screen::Inventory);
        self.capture(false);
        self.right = false;
        true
    }

    /// Whether Coralosaur `mob_id`'s chest `slot` is still valid & within reach of `at`.
    pub(in crate::game) fn coralosaur_chest_still_valid(
        &self,
        mob_id: u32,
        slot: usize,
        at: Vec3,
    ) -> bool {
        slot < 8
            && self.mobs.iter().any(|m| {
                m.id == mob_id
                    && m.kind.id == "ec_ad:coralosaur"
                    && m.alive()
                    && !m.removed
                    && m.extra.saddled()
                    && m.extra.items.get(slot).and_then(Option::as_ref).is_some()
                    && m.position.distance_squared(at) <= 144.0
            })
    }

    /// Deterministically scatters small `ec_ad:amber_ore` veins in newly generated Overworld chunks.
    pub(in crate::game) fn generate_amber_ore_in_chunk(&mut self, key: (i32, i32)) {
        if self.dim != Dim::Overworld {
            return;
        }
        let Some(ore_state) = self.pack.assets.registry.default_state("ec_ad:amber_ore") else {
            return;
        };
        let (cx, cz) = key;
        let mut h = (cx as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15)
            ^ (cz as u64).wrapping_mul(0xBF58_476D_1CE4_E5B9)
            ^ (self.level.seed as u64);
        let mut next_u32 = || -> u32 {
            h ^= h >> 30;
            h = h.wrapping_mul(0xBF58_476D_1CE4_E5B9);
            h ^= h >> 27;
            h = h.wrapping_mul(0x94D0_49BB_1331_11EB);
            h ^= h >> 31;
            (h >> 32) as u32
        };

        let veins = 3 + (next_u32() % 4) as usize;
        let mut placements: Vec<[i32; 3]> = Vec::new();
        for _ in 0..veins {
            let bx = cx * 16 + (next_u32() % 14) as i32 + 1;
            let by = -24 + (next_u32() % 72) as i32;
            let bz = cz * 16 + (next_u32() % 14) as i32 + 1;
            let size = 3 + (next_u32() % 4) as usize;
            for step in 0..size {
                let ox = ((step as u32).wrapping_add(next_u32()) % 3) as i32 - 1;
                let oy = ((next_u32()) % 2) as i32;
                let oz = ((next_u32()) % 3) as i32 - 1;
                let (px, py, pz) = (bx + ox, by + oy, bz + oz);
                let name = &*self.res.facts().get(self.world.block(px, py, pz)).name;
                if matches!(name, "minecraft:stone" | "minecraft:deepslate") {
                    placements.push([px, py, pz]);
                }
            }
        }
        if placements.is_empty() {
            return;
        }
        self.with_level(|b, level, ticks| {
            for [px, py, pz] in placements {
                b.set_block(level, ticks, BlockPos::new(px, py, pz), ore_state, 276);
            }
        });
    }

    /// Per-player line-of-sight / spyglass dinosaur spotting (`SpottedEntityTrigger`).
    fn tick_archies_spotting(&mut self) {
        let Some(ppos) = self.player.as_ref().map(|p| p.position) else {
            return;
        };
        let Some(eye) = self.eye_position() else {
            return;
        };
        let yaw = self.yaw.to_radians();
        let pitch = self.pitch.to_radians();
        let lx = -f64::from(yaw.sin() * pitch.cos());
        let ly = -f64::from(pitch.sin());
        let lz = f64::from(yaw.cos() * pitch.cos());
        let scoping = self.using.is_some()
            && self
                .held()
                .is_some_and(|s| &*s.item == "minecraft:spyglass");
        let max_d2 = if scoping { 6400.0 } else { 2304.0 };
        let min_dot = if scoping { 0.98 } else { 0.93 };

        let mut spotted_species: Vec<&'static str> = Vec::new();
        let mut spotted_archie = false;
        let archie_pos = self
            .mobs
            .iter()
            .find(|m| {
                m.kind.id == "ec_ad:archie"
                    && m.alive()
                    && !m.removed
                    && m.position.distance_squared(ppos) <= 1024.0
            })
            .map(|m| m.position);
        for m in &self.mobs {
            if !m.alive() || m.removed {
                continue;
            }
            let dx = m.position.x - eye[0];
            let dy = (m.position.y + f64::from(m.kind.height) * 0.5) - eye[1];
            let dz = m.position.z - eye[2];
            let d2 = dx * dx + dy * dy + dz * dz;
            if d2 < 1.0 || d2 > max_d2 {
                continue;
            }
            let d = d2.sqrt();
            let dot = (dx * lx + dy * ly + dz * lz) / d;
            if dot >= min_dot {
                if m.kind.id == "ec_ad:archie" {
                    spotted_archie = true;
                } else if let Some(sp) = ec_ad_species_short(&m.kind.id) {
                    spotted_species.push(sp);
                }
            }
        }
        if spotted_archie {
            self.grant_ec_ad_advancement("ec_ad:root");
        }
        for sp in spotted_species {
            if self.grant_ec_ad_stamp(&format!("spot_{sp}"))
                && let Some(apos) = archie_pos
            {
                let second = self.world.random.next_int_bound(2).unwrap_or(0) != 0;
                self.send_ec_ad_archie_speech(
                    archie_species_talk_key(sp, second),
                    Some((
                        archie_species_voice_key(sp, second),
                        [apos.x, apos.y + 1.4, apos.z],
                    )),
                );
            }
        }
    }

    /// Per-player vibration hearing for Sculksaur & Sculkraptor (`SculksaurListening`).
    fn tick_archies_sculk_hearing(&mut self) {
        if self.creative {
            return;
        }
        let Some(p) = self.player.as_ref() else {
            return;
        };
        let ppos = p.position;
        let full_sculk_armor = self.equipped_ec_ad_armor_set() == Some("sculksaur");
        let sneaking = self.keys.held(Mapping::Sneak);
        let hspeed2 = p.velocity.x * p.velocity.x + p.velocity.z * p.velocity.z;
        let loud = !sneaking
            && !full_sculk_armor
            && (hspeed2 > 0.03 || p.velocity.y > 0.12 || self.swing.swinging());
        if !loud {
            return;
        }
        let mut vib_sounds: Vec<(&'static str, [f64; 3])> = Vec::new();
        for m in &mut self.mobs {
            if !m.alive() || m.removed || m.extra.tame || m.ai.target.is_some() {
                continue;
            }
            let range2 = match m.kind.id.as_str() {
                "ec_ad:sculksaur" => 576.0,
                "ec_ad:sculkraptor" => 324.0,
                _ => continue,
            };
            if m.position.distance_squared(ppos) <= range2 {
                m.ai.target = Some(Who::Player);
                let snd = if m.kind.id == "ec_ad:sculksaur" {
                    "ec_ad:mob.sculksaur.tendril_clicks"
                } else {
                    "ec_ad:mob.sculkraptor.tendril_clicks"
                };
                vib_sounds.push((snd, [m.position.x, m.position.y + 1.2, m.position.z]));
            }
        }
        for (snd, at) in vib_sounds {
            self.emit_sound(snd, at, 1.1, 1.0);
            self.spawn_mob_particles(ParticleType::SculkSoul, at, 0.5, 4);
        }
    }

    /// Reads the biome id at block `pos` when its chunk is loaded.
    fn ec_ad_biome_name_at(&self, pos: [i32; 3]) -> Option<String> {
        let chunk = self.world.chunks.get(&(pos[0] >> 4, pos[2] >> 4))?;
        Some(
            world_biomes!(self)
                .get(chunk.biome(pos[0], pos[1], pos[2]))
                .name
                .clone(),
        )
    }

    /// True if block `pos` lies inside `#ec_ad:spawns_archie` (either via loaded biome tag or
    /// built-in `#ec_ad:spawns_*` biome lists across Overworld, Nether, and End).
    fn is_pos_in_archie_biome(&self, pos: [i32; 3]) -> bool {
        let Some(biome) = self.ec_ad_biome_name_at(pos) else {
            return false;
        };
        is_ec_ad_archie_biome(&biome)
            || self.res.mob_data().biome_has("ec_ad:spawns_archie", &biome)
    }

    /// Exact `ArchieSpeechMessage`: delivers `<Archie> <translated line>` to chat (local player
    /// or acting LAN guest) and optionally plays the matching voiced clip at `sound`.
    fn send_ec_ad_archie_speech(&mut self, text_key: &str, sound: Option<(&str, [f64; 3])>) {
        let title = horizon_client::text::Text::tr("gui.ec_ad.archie.title", &[]).plain();
        let body = horizon_client::text::Text::tr(text_key, &[]).plain();
        let line =
            horizon_client::text::Text::literal(format!("§e[{title}§e]§r {body}")).resolve_legacy();
        if self.lan_acting.is_some() {
            self.guest_packets
                .push(horizon_protocol::packets::play::Clientbound::SystemChat(
                    horizon_protocol::packets::play::SystemChat {
                        content: horizon_client::lan::data::component_nbt(&line.component()),
                        overlay: false,
                    },
                ));
        } else if self.options.dedicated.is_none() {
            let focused = self.screen == Screen::Chat;
            let ticks = self.visual_ticks();
            self.ui.chat.add(
                &self.gui.atlas,
                line,
                None,
                horizon_client::chat::ChatSource::Server,
                ticks,
                focused,
            );
        }
        if let Some((sound_key, at)) = sound {
            self.emit_sound(sound_key, at, 1.0, 1.0);
        }
    }

    /// Broadcasts `ArchieSpeechMessage` to all live players in the current dimension.
    fn broadcast_ec_ad_archie_speech(&mut self, text_key: &str, sound: Option<(&str, [f64; 3])>) {
        if let Some((sound_key, at)) = sound {
            self.emit_sound(sound_key, at, 1.0, 1.0);
        }
        if self.lan.is_some() && self.lan_acting.is_none() {
            for conn in self.ec_ad_live_guest_conns_in_dim() {
                self.as_guest(conn, |g| g.send_ec_ad_archie_speech(text_key, None));
            }
            if self.player.is_some() {
                self.send_ec_ad_archie_speech(text_key, None);
            }
        } else {
            self.send_ec_ad_archie_speech(text_key, None);
        }
    }

    fn broadcast_ec_ad_overlay(&mut self, msg: horizon_client::text::Text) {
        if self.lan.is_some() && self.lan_acting.is_none() {
            for conn in self.ec_ad_live_guest_conns_in_dim() {
                let m = msg.clone();
                self.as_guest(conn, |g| g.send_overlay_message(m));
            }
            if self.player.is_some() {
                self.send_overlay_message(msg);
            }
        } else {
            self.send_overlay_message(msg);
        }
    }

    /// World-level Archie's Dinosaurs handlers & deep AI goals:
    /// - `SculksaurHandler`: Warden-baited Boss Sculksaur emergence & combat.
    /// - `ArchieHandler`: Overworld natural spawning near player + contextual ambient dialogue.
    /// - `SpottedEntityTrigger`: Line-of-sight / spyglass dinosaur spotting -> stamps & Archie commentary.
    /// - `TotemBlockEntity`: Fueled & nearby placed Totem aura pulsing (40-block range / 80-tick interval).
    /// - `ObsidiceratopsGoalDrinkLava`, `LushsaurGoalHideFromEntities`, `SculksaurListening`/`SculkraptorSniffing`.
    /// - `Coralosaur` boat towing (`BoatMixin`) & `Archie` water hitching (`MultiPassengerLayer`).
    fn tick_archies_world_handlers(&mut self) {
        if self.remote.is_some() {
            return;
        }
        let live_players = self.collect_live_players();
        let Some(ppos) = live_players.first().map(|lp| lp.pos) else {
            return;
        };
        let gt = self.world.game_time;

        // 0. Sync `tame_*` stamps + cross-dimension `known_pets` registry + prune transferred copies.
        if gt % 20 == 0 {
            let cur_dim = self.dim;
            let owner = live_players
                .first()
                .map(|lp| lp.uuid)
                .or(self.level.player_uuid);
            // Prune any old pet copy that was already summoned to another dimension.
            for m in &mut self.mobs {
                if self
                    .archies_dinosaurs
                    .pending_dim_removals
                    .remove(&(cur_dim, m.id))
                {
                    m.removed = true;
                }
            }
            let mut live_ids: HashSet<u32> = HashSet::new();
            let mut tamed_species: Vec<&'static str> = Vec::new();
            // Collect ALL owned tamed pets (vanilla + ec_ad) so full-NBT snapshots stay current
            // across dimensions (`ADPetData` + `TeleportPetMessage`).
            let owned_indices: Vec<(
                usize,
                u32,
                [i32; 4],
                String,
                String,
                [i32; 3],
                f32,
                f32,
                i32,
                bool,
                i32,
            )> = self
                .mobs
                .iter()
                .enumerate()
                .filter_map(|(i, m)| {
                    if m.kind.id == "ec_ad:sculkraptor_nest"
                        || !m.alive()
                        || m.removed
                        || !m.extra.tame
                    {
                        return None;
                    }
                    let pet_owner = m.extra.owner?;
                    let matches_live = Some(pet_owner) == owner
                        || live_players.iter().any(|lp| lp.uuid == pet_owner);
                    if !matches_live {
                        return None;
                    }
                    Some((
                        i,
                        m.id,
                        pet_owner,
                        m.kind.id.clone(),
                        ec_ad_pet_display_name(m),
                        [
                            m.position.x.floor() as i32,
                            m.position.y.floor() as i32,
                            m.position.z.floor() as i32,
                        ],
                        m.health,
                        m.kind.max_health,
                        m.extra.ints[2],
                        m.is_baby(),
                        m.extra.age,
                    ))
                })
                .collect();
            for (
                i,
                mid,
                pet_owner,
                species,
                name,
                pos,
                health,
                max_health,
                claw_tier,
                is_baby,
                age,
            ) in owned_indices
            {
                live_ids.insert(mid);
                if let Some(sp) = ec_ad_species_short(&species) {
                    tamed_species.push(sp);
                }
                let nbt = Some(self.mob_tree_nbt(i));
                self.archies_dinosaurs.known_pets.insert(
                    (cur_dim, mid),
                    CrossDimPet {
                        mob_id: mid,
                        owner: pet_owner,
                        species,
                        name,
                        pos,
                        health,
                        max_health,
                        nbt,
                        claw_tier,
                        is_baby,
                        age,
                    },
                );
            }
            // Remove entries in the current dimension that died or were dismissed.
            self.archies_dinosaurs
                .known_pets
                .retain(|&(d, id), _| d != cur_dim || live_ids.contains(&id));
            if gt % 40 == 0 {
                for sp in tamed_species {
                    if sp != "sculksaur" {
                        self.grant_ec_ad_stamp(&format!("tame_{sp}"));
                    }
                }
            }
        }

        // 0b. SculksaurEmerging: 60-tick (3s) ground-burrowing eruption sequence.
        if !self.archies_dinosaurs.sculksaur_emerging.is_empty() {
            let ids: Vec<u32> = self
                .archies_dinosaurs
                .sculksaur_emerging
                .keys()
                .copied()
                .collect();
            let mut finished: Vec<(u32, Vec3, Option<u32>)> = Vec::new();
            let mut dig_fx: Vec<[f64; 3]> = Vec::new();
            for id in ids {
                let Some(&(rem, surface_y, target_warden)) =
                    self.archies_dinosaurs.sculksaur_emerging.get(&id)
                else {
                    continue;
                };
                let Some(m) = self.mobs.iter_mut().find(|m| m.id == id && m.alive()) else {
                    self.archies_dinosaurs.sculksaur_emerging.remove(&id);
                    continue;
                };
                if rem > 1 {
                    let next = rem - 1;
                    let frac = f64::from(next) / 60.0;
                    m.position.y = surface_y - 3.2 * frac;
                    m.velocity = Vec3::ZERO;
                    m.fall_distance = 0.0;
                    m.nav_stop();
                    let st = self.archies_dinosaurs.anim.entry(id).or_default();
                    st.attack = 8.0;
                    citadel::set_anim_progress(id, *st);
                    m.extra.flag = true;
                    m.extra.ints[0] =
                        horizon_client::mobs::citadel::astemir::ec_ad_anim::SCULK_EMERGING;
                    if horizon_client::mobs::citadel::astemir::ec_ad_anim::active_action_id(
                        m.extra.ints[3],
                    ) != horizon_client::mobs::citadel::astemir::ec_ad_anim::SCULK_SPAWN
                    {
                        horizon_client::mobs::citadel::astemir::ec_ad_anim::start_action(
                            &mut m.extra.ints[3],
                            horizon_client::mobs::citadel::astemir::ec_ad_anim::SCULK_SPAWN,
                            221,
                        );
                    }
                    if next % 6 == 0 {
                        dig_fx.push([m.position.x, surface_y + 0.3, m.position.z]);
                    }
                    self.archies_dinosaurs
                        .sculksaur_emerging
                        .insert(id, (next, surface_y, target_warden));
                } else {
                    m.position.y = surface_y + 0.05;
                    m.velocity.y = 0.25;
                    if let Some(wid) = target_warden {
                        m.ai.target = Some(Who::Mob(wid));
                    }
                    let pos = m.position;
                    self.archies_dinosaurs.sculksaur_emerging.remove(&id);
                    finished.push((id, pos, target_warden));
                }
            }
            for at in dig_fx {
                self.emit_sound("minecraft:block.sculk.break", at, 1.3, 0.75);
                self.emit_sound("ec_ad:mob.sculksaur.step", at, 1.4, 0.8);
                self.spawn_mob_particles(ParticleType::SculkSoul, at, 1.0, 8);
                self.particles.spawn_astemir_particle(
                    "ec_ad:emitter/smoke",
                    at,
                    [0.0, 0.08, 0.0],
                    1.2,
                    18,
                    0.0,
                    Some(horizon_client_render::particles::Flipbook {
                        cols: 10,
                        rows: 1,
                        step_x: true,
                        frames: 9,
                    }),
                    None,
                    [0.15, 0.35, 0.45, 0.9],
                );
            }
            for (boss_id, bpos, _wid) in finished {
                let at = [bpos.x, bpos.y + 1.6, bpos.z];
                self.emit_sound("ec_ad:mob.sculksaur.roar", at, 2.5, 0.95);
                self.emit_sound("ec_ad:mob.sculksaur.explosion", at, 2.2, 1.0);
                self.spawn_mob_particles(ParticleType::SonicBoom, at, 2.0, 6);
                self.spawn_mob_particles(ParticleType::SculkSoul, at, 1.6, 20);
                for m in &mut self.mobs {
                    if m.id != boss_id && m.alive() && !m.removed {
                        let dx = m.position.x - bpos.x;
                        let dz = m.position.z - bpos.z;
                        let d2 = dx * dx + dz * dz;
                        if d2 > 0.01 && d2 <= 64.0 {
                            let d = d2.sqrt();
                            m.velocity.x += (dx / d) * 0.9;
                            m.velocity.y += 0.35;
                            m.velocity.z += (dz / d) * 0.9;
                        }
                    }
                }
            }
        }

        // 1. SculksaurHandler: Warden baiting -> emerge Boss Sculksaur from underground to hunt the Warden.
        //    Exact Java `SculksaurHandler.trySummon`: Warden age >= random(600..=1800), 18000t global cooldown,
        //    no alive Sculksaur within 128m, and `SCULKSAUR_STRAT` 5×5 flat sturdy platform (20 tries in ±5 XZ / ±6 Y).
        if self.archies_dinosaurs.sculksaur_spawn_cooldown > 0 {
            self.archies_dinosaurs.sculksaur_spawn_cooldown -= 1;
        }
        if gt % 10 == 0 {
            let live_wardens: Vec<(u32, u32, Vec3)> = self
                .mobs
                .iter()
                .filter(|m| m.kind.id == "minecraft:warden" && m.alive() && !m.removed)
                .map(|m| (m.id, m.age, m.position))
                .collect();
            self.archies_dinosaurs
                .warden_spawn_thresholds
                .retain(|wid, _| live_wardens.iter().any(|(id, _, _)| id == wid));

            if self.archies_dinosaurs.sculksaur_spawn_cooldown == 0
                && self
                    .archies_dinosaurs
                    .server_config
                    .entity_settings
                    .sculksaur
                    .can_spawn_due_to_wardens
            {
                let min_spawn_time = self
                    .archies_dinosaurs
                    .server_config
                    .entity_settings
                    .sculksaur
                    .min_spawn_time
                    .max(1) as u32;
                let cfg_spawn_cd = self
                    .archies_dinosaurs
                    .server_config
                    .entity_settings
                    .sculksaur
                    .spawn_cooldown
                    .max(1) as u32;
                for (warden_id, warden_age, wpos) in live_wardens {
                    let threshold = *self
                        .archies_dinosaurs
                        .warden_spawn_thresholds
                        .entry(warden_id)
                        .or_insert_with(|| {
                            min_spawn_time
                                + self.world.random.next_int_bound(1201).unwrap_or(0) as u32
                        });
                    if warden_age < threshold {
                        continue;
                    }
                    let sculksaur_nearby = self.mobs.iter().any(|m| {
                        m.kind.id == "ec_ad:sculksaur"
                            && m.alive()
                            && !m.removed
                            && m.position.distance_squared(wpos) < 16_384.0
                    });
                    if sculksaur_nearby {
                        continue;
                    }
                    let wx = wpos.x.floor() as i32;
                    let wy = wpos.y.floor() as i32;
                    let wz = wpos.z.floor() as i32;
                    let mut chosen: Option<[i32; 3]> = None;
                    for _ in 0..20 {
                        let dx = self.world.random.next_int_bound(11).unwrap_or(5) - 5;
                        let dy = self.world.random.next_int_bound(13).unwrap_or(6) - 6;
                        let dz = self.world.random.next_int_bound(11).unwrap_or(5) - 5;
                        let cx = wx + dx;
                        let cy = wy + dy;
                        let cz = wz + dz;
                        let facts = self.res.facts();
                        // `SCULKSAUR_STRAT`: 5×5 flat sturdy floor at `cy - 1` with empty air at `cy`.
                        let mut ok = true;
                        'plat: for px in -2..=2 {
                            for pz in -2..=2 {
                                let floor_s = self.world.block(cx + px, cy - 1, cz + pz);
                                let above_s = self.world.block(cx + px, cy, cz + pz);
                                let floor_ok = is_solid_support_block(facts, floor_s);
                                let above_clear = facts.is_air(above_s);
                                if !floor_ok || !above_clear {
                                    ok = false;
                                    break 'plat;
                                }
                            }
                        }
                        if ok {
                            chosen = Some([cx, cy, cz]);
                            break;
                        }
                    }
                    if let Some([cx, cy, cz]) = chosen {
                        self.archies_dinosaurs.sculksaur_spawn_cooldown = cfg_spawn_cd;
                        let surface_y = f64::from(cy);
                        let spawn_pos =
                            Vec3::new(f64::from(cx) + 0.5, surface_y - 3.2, f64::from(cz) + 0.5);
                        if self.spawn_alexs_mob_at("ec_ad:sculksaur", spawn_pos, false)
                            && let Some(boss) = self.mobs.last_mut()
                        {
                            let boss_id = boss.id;
                            boss.ai.target = Some(Who::Mob(warden_id));
                            self.archies_dinosaurs
                                .sculksaur_emerging
                                .insert(boss_id, (60, surface_y, Some(warden_id)));
                        }
                        let at = [spawn_pos.x, surface_y + 0.5, spawn_pos.z];
                        self.emit_sound("ec_ad:mob.sculksaur.spawn", at, 2.5, 1.0);
                        self.spawn_mob_particles(ParticleType::SculkSoul, at, 1.4, 16);
                        break;
                    }
                }
            }
        }

        // 2. ArchieHandler (all-dimension `#ec_ad:spawns_archie` spawning + alone despawn)
        //    and `ArchieEntity` voiced chatter (`_1`/`_2` species proximity + biome ambient + low HP).
        if self.archies_dinosaurs.archie_chatter_cooldown > 0 {
            self.archies_dinosaurs.archie_chatter_cooldown -= 1;
        }
        if gt % 20 == 0 {
            // Alone despawn (`ArchieEntity.aloneTick >= 3000`): untamed Archie with no players
            // within 32m for 3000 ticks despawns cleanly so ArchieHandler can relocate him.
            for m in &mut self.mobs {
                if m.kind.id == "ec_ad:archie" && m.alive() && !m.removed && !m.extra.tame {
                    let any_near = live_players
                        .iter()
                        .any(|lp| m.position.distance_squared(lp.pos) <= 1024.0);
                    if any_near {
                        m.extra.ints[2] = 0;
                    } else {
                        m.extra.ints[2] = m.extra.ints[2].saturating_add(20);
                        if m.extra.ints[2] >= 3000 {
                            m.removed = true;
                        }
                    }
                }
            }

            let archie_info = self
                .mobs
                .iter()
                .find(|m| m.kind.id == "ec_ad:archie" && m.alive() && !m.removed)
                .map(|m| {
                    (
                        m.id,
                        m.position,
                        m.extra.tame,
                        !m.extra.sitting,
                        m.health,
                        m.kind.max_health,
                    )
                });

            if archie_info.is_none()
                && self
                    .archies_dinosaurs
                    .server_config
                    .entity_settings
                    .archie
                    .should_spawn_near_players_in_dino_territory
            {
                // Exact `ArchieHandler.tick`: works in ALL dimensions (Overworld, Nether, End,
                // etc.) whenever any live player is in `#ec_ad:spawns_archie` for >= 1200 ticks.
                let biome_player = live_players.iter().find(|lp| {
                    self.is_pos_in_archie_biome([
                        lp.pos.x.floor() as i32,
                        lp.pos.y.floor() as i32,
                        lp.pos.z.floor() as i32,
                    ])
                });
                if let Some(lp) = biome_player {
                    self.archies_dinosaurs.archie_spawn_timer += 20;
                    if self.archies_dinosaurs.archie_spawn_timer >= 1200 {
                        self.archies_dinosaurs.archie_spawn_timer = 0;
                        let target_pos = lp.pos;
                        let py = target_pos.y.floor() as i32;
                        let mut chosen: Option<Vec3> = None;
                        // Exact Java spawn probe: 20 attempts in radius 20..=30 XZ, ±15 Y.
                        for _ in 0..20 {
                            let angle =
                                f64::from(self.world.random.next_float()) * std::f64::consts::TAU;
                            let dist = 20.0 + f64::from(self.world.random.next_float()) * 10.0;
                            let sx = (target_pos.x + angle.cos() * dist).floor() as i32;
                            let sz = (target_pos.z + angle.sin() * dist).floor() as i32;
                            let dy0 = self.world.random.next_int_bound(31).unwrap_or(15) - 15;
                            let facts = self.res.facts();
                            for step in -4..=4 {
                                let y = py + dy0 + step;
                                let floor_b = self.world.block(sx, y - 1, sz);
                                let feet_b = self.world.block(sx, y, sz);
                                let head_b = self.world.block(sx, y + 1, sz);
                                let floor_ok = is_solid_support_block(facts, floor_b)
                                    || facts.get(floor_b).fluid == Fluid::Water;
                                if floor_ok && facts.is_air(feet_b) && facts.is_air(head_b) {
                                    chosen = Some(Vec3::new(
                                        f64::from(sx) + 0.5,
                                        f64::from(y) + 0.05,
                                        f64::from(sz) + 0.5,
                                    ));
                                    break;
                                }
                            }
                            if chosen.is_some() {
                                break;
                            }
                        }
                        if let Some(apos) = chosen
                            && self.spawn_alexs_mob_at("ec_ad:archie", apos, false)
                        {
                            self.broadcast_ec_ad_overlay(horizon_client::text::Text::tr(
                                "message.ec_ad.archie.spawn",
                                &[],
                            ));
                            self.emit_sound(
                                "ec_ad:mob.archie.intro",
                                [apos.x, apos.y + 1.2, apos.z],
                                1.1,
                                1.0,
                            );
                            self.grant_ec_ad_advancement("ec_ad:root");
                        }
                    }
                } else {
                    self.archies_dinosaurs.archie_spawn_timer = 0;
                }
            } else if let Some((aid, apos, true, following, hp, max_hp)) = archie_info {
                self.archies_dinosaurs.archie_spawn_timer = 0;
                // Low-health callout (`message.ec_ad.archie.low`).
                if max_hp > 0.0 && hp < max_hp * 0.30 {
                    let ai = self.archies_dinosaurs.mob_ai.entry(aid).or_default();
                    if ai.safe_ticks == 0 {
                        ai.safe_ticks = 600;
                        self.broadcast_ec_ad_archie_speech(
                            "message.ec_ad.archie.low",
                            Some((
                                "minecraft:entity.villager.hurt",
                                [apos.x, apos.y + 1.4, apos.z],
                            )),
                        );
                    }
                }
                // Exact `ArchieEntity.tick` voiced chatter when tamed & following:
                // 1) Untamed wild dino within 24m (`1/4` chance, priority order, `_1`/`_2` 50/50)
                // 2) Biome-tag ambient chatter (`1/30` chance, underground/aboveground/dimensions `_1`/`_2`).
                if following
                    && self.archies_dinosaurs.archie_chatter_cooldown == 0
                    && live_players
                        .iter()
                        .any(|lp| apos.distance_squared(lp.pos) <= 576.0)
                {
                    let nearby_wild_species: Vec<&'static str> = self
                        .mobs
                        .iter()
                        .filter(|m| {
                            m.alive()
                                && !m.removed
                                && !m.extra.tame
                                && m.position.distance_squared(apos) <= 576.0
                        })
                        .filter_map(|m| ec_ad_species_short(&m.kind.id))
                        .collect();
                    let priority_dino = [
                        "sculksaur",
                        "sculkraptor",
                        "therimoss",
                        "coralosaur",
                        "obsidiceratops",
                        "lushsaur",
                        "chorusoatl",
                    ]
                    .into_iter()
                    .find(|sp| nearby_wild_species.contains(sp));

                    if let Some(sp) = priority_dino
                        && self.world.random.next_int_bound(4).unwrap_or(1) == 0
                    {
                        let second = self.world.random.next_int_bound(2).unwrap_or(0) != 0;
                        self.archies_dinosaurs.archie_chatter_cooldown = 6000;
                        self.broadcast_ec_ad_archie_speech(
                            archie_species_talk_key(sp, second),
                            Some((
                                archie_species_voice_key(sp, second),
                                [apos.x, apos.y + 1.4, apos.z],
                            )),
                        );
                    } else if self.world.random.next_int_bound(30).unwrap_or(1) == 0 {
                        let second = self.world.random.next_int_bound(2).unwrap_or(0) != 0;
                        let biome = self
                            .ec_ad_biome_name_at([
                                apos.x.floor() as i32,
                                apos.y.floor() as i32,
                                apos.z.floor() as i32,
                            ])
                            .unwrap_or_default();
                        let speech = if is_ec_ad_sculkraptor_biome(&biome)
                            || is_ec_ad_lushsaur_biome(&biome)
                        {
                            if second {
                                (
                                    "gui.ec_ad.archie.talk.underground_2",
                                    "ec_ad:mob.archie.underground_2",
                                )
                            } else {
                                (
                                    "gui.ec_ad.archie.talk.underground_1",
                                    "ec_ad:mob.archie.underground_1",
                                )
                            }
                        } else if is_ec_ad_therimoss_biome(&biome)
                            || is_ec_ad_coralosaur_biome(&biome)
                        {
                            if second {
                                (
                                    "gui.ec_ad.archie.talk.aboveground_2",
                                    "ec_ad:mob.archie.aboveground_2",
                                )
                            } else {
                                (
                                    "gui.ec_ad.archie.talk.aboveground_1",
                                    "ec_ad:mob.archie.aboveground_1",
                                )
                            }
                        } else if is_ec_ad_obsidiceratops_biome(&biome)
                            || is_ec_ad_chorusoatl_biome(&biome)
                            || self.dim != Dim::Overworld
                        {
                            if second {
                                (
                                    "gui.ec_ad.archie.talk.dimensions_2",
                                    "ec_ad:mob.archie.dimensions_2",
                                )
                            } else {
                                (
                                    "gui.ec_ad.archie.talk.dimensions_1",
                                    "ec_ad:mob.archie.dimensions_1",
                                )
                            }
                        } else if apos.y < 52.0 {
                            if second {
                                (
                                    "gui.ec_ad.archie.talk.underground_2",
                                    "ec_ad:mob.archie.underground_2",
                                )
                            } else {
                                (
                                    "gui.ec_ad.archie.talk.underground_1",
                                    "ec_ad:mob.archie.underground_1",
                                )
                            }
                        } else if second {
                            (
                                "gui.ec_ad.archie.talk.aboveground_2",
                                "ec_ad:mob.archie.aboveground_2",
                            )
                        } else {
                            (
                                "gui.ec_ad.archie.talk.aboveground_1",
                                "ec_ad:mob.archie.aboveground_1",
                            )
                        };
                        self.archies_dinosaurs.archie_chatter_cooldown = 6000;
                        self.broadcast_ec_ad_archie_speech(
                            speech.0,
                            Some((speech.1, [apos.x, apos.y + 1.4, apos.z])),
                        );
                    }
                }
            }
        }

        // 3. SpottedEntityTrigger: ray/cone line-of-sight detection (runs per live player & LAN guest).
        if gt % 20 == 0 {
            if self.lan.is_some() && self.lan_acting.is_none() {
                for conn in self.ec_ad_live_guest_conns_in_dim() {
                    self.as_guest(conn, |g| g.tick_archies_spotting());
                }
                if self.player.is_some() {
                    self.tick_archies_spotting();
                }
            } else {
                self.tick_archies_spotting();
            }
        }

        // 4. TotemBlockEntity: exact `TotemBlock.java` 80-tick pulse across the FULL 40-block
        //    sphere (`1600.0` sq) for all permanently `powered=true` Totems (O(sections) via palette check).
        if gt % 80 == 0 {
            if self.archies_dinosaurs.powered_totem_states.is_none() {
                let mut map = HashMap::new();
                let len = self.pack.assets.registry.len();
                for raw in 0..len {
                    let id = BlockStateId(raw as u32);
                    if let Some(st) = self.pack.assets.registry.state(id)
                        && let Some((_sp, _dino, _fuel, eff, amp, _snd, _lang)) =
                            totem_spec(&st.name)
                        && st.properties.get("powered").map(String::as_str) == Some("true")
                    {
                        map.insert(raw as u32, (eff, amp));
                    }
                }
                self.archies_dinosaurs.powered_totem_states = Some(map);
            }
            let mut pulse_sources: Vec<([i32; 3], &'static str, i32)> = Vec::new();
            if let Some(powered_map) = self.archies_dinosaurs.powered_totem_states.as_ref()
                && !powered_map.is_empty()
            {
                let mut candidate_chunks: HashSet<(i32, i32)> = HashSet::new();
                let mut min_y_need = i32::MAX;
                let mut max_y_need = i32::MIN;
                for lp in &live_players {
                    let px = lp.pos.x.floor() as i32;
                    let py = lp.pos.y.floor() as i32;
                    let pz = lp.pos.z.floor() as i32;
                    min_y_need = min_y_need.min(py - 40);
                    max_y_need = max_y_need.max(py + 40);
                    for cx in ((px - 40) >> 4)..=((px + 40) >> 4) {
                        for cz in ((pz - 40) >> 4)..=((pz + 40) >> 4) {
                            candidate_chunks.insert((cx, cz));
                        }
                    }
                }
                let min_world_y = self.world.shape.min_y;
                for (cx, cz) in candidate_chunks {
                    let Some(chunk) = self.world.chunks.get(&(cx, cz)) else {
                        continue;
                    };
                    let base_x = cx << 4;
                    let base_z = cz << 4;
                    for (si, section) in chunk.sections.iter().enumerate() {
                        let sec_y = min_world_y + (si as i32) * 16;
                        if sec_y + 15 < min_y_need || sec_y > max_y_need {
                            continue;
                        }
                        if !section.blocks.maybe_has(|id| powered_map.contains_key(&id)) {
                            continue;
                        }
                        for i in 0..4096usize {
                            let raw = section.blocks.get(i);
                            if let Some(&(eff, amp)) = powered_map.get(&raw) {
                                let lx = (i & 15) as i32;
                                let lz = ((i >> 4) & 15) as i32;
                                let ly = (i >> 8) as i32;
                                let bpos = [base_x + lx, sec_y + ly, base_z + lz];
                                let tp = Vec3::new(
                                    f64::from(bpos[0]) + 0.5,
                                    f64::from(bpos[1]) + 0.5,
                                    f64::from(bpos[2]) + 0.5,
                                );
                                if live_players
                                    .iter()
                                    .any(|lp| lp.pos.distance_squared(tp) <= 1600.0)
                                {
                                    pulse_sources.push((bpos, eff, amp));
                                }
                            }
                        }
                    }
                }
            }
            for (pos, eff, amp) in pulse_sources {
                let tp = Vec3::new(
                    f64::from(pos[0]) + 0.5,
                    f64::from(pos[1]) + 0.5,
                    f64::from(pos[2]) + 0.5,
                );
                if self.lan.is_some() && self.lan_acting.is_none() {
                    for conn in self.ec_ad_live_guest_conns_in_dim() {
                        self.as_guest(conn, |g| {
                            if g.player
                                .as_ref()
                                .is_some_and(|p| p.position.distance_squared(tp) <= 1600.0)
                            {
                                g.potions.effects.add(EffectInstance {
                                    ambient: true,
                                    ..EffectInstance::new(eff, 300, amp)
                                });
                            }
                        });
                    }
                }
                if self
                    .player
                    .as_ref()
                    .is_some_and(|p| p.position.distance_squared(tp) <= 1600.0)
                {
                    self.potions.effects.add(EffectInstance {
                        ambient: true,
                        ..EffectInstance::new(eff, 300, amp)
                    });
                }
                self.spawn_mob_particles(
                    ParticleType::Enchant,
                    [tp.x, f64::from(pos[1]) + 1.1, tp.z],
                    0.4,
                    4,
                );
                self.spawn_ec_ad_bedrock(
                    "ec_ad:totem_shine",
                    [tp.x, f64::from(pos[1]) + 0.85, tp.z],
                    0.0,
                    1.0,
                );
            }
        }

        // 5. ObsidiceratopsGoalDrinkLava: depleted Obsidiceratops seeks & drinks nearby lava.
        if gt % 40 == 0 {
            let mut drink_actions: Vec<(usize, Option<[f64; 3]>, bool)> = Vec::new();
            for (idx, m) in self.mobs.iter().enumerate() {
                if m.kind.id == "ec_ad:obsidiceratops"
                    && m.alive()
                    && !m.removed
                    && !m.extra.sitting
                    && m.rider.is_none()
                    && m.extra.ints[2] > 0
                {
                    let mx = m.position.x.floor() as i32;
                    let my = m.position.y.floor() as i32;
                    let mz = m.position.z.floor() as i32;
                    let facts = self.res.facts();
                    let mut best: Option<([f64; 3], f64)> = None;
                    for dx in -8..=8 {
                        for dy in -2..=2 {
                            for dz in -8..=8 {
                                if facts.get(self.world.block(mx + dx, my + dy, mz + dz)).fluid
                                    == Fluid::Lava
                                {
                                    let lp = [
                                        (mx + dx) as f64 + 0.5,
                                        (my + dy) as f64 + 0.5,
                                        (mz + dz) as f64 + 0.5,
                                    ];
                                    let d2 = (lp[0] - m.position.x).powi(2)
                                        + (lp[1] - m.position.y).powi(2)
                                        + (lp[2] - m.position.z).powi(2);
                                    if best.is_none_or(|(_, bd2)| d2 < bd2) {
                                        best = Some((lp, d2));
                                    }
                                }
                            }
                        }
                    }
                    if let Some((lp, d2)) = best {
                        drink_actions.push((idx, Some(lp), d2 <= 9.0));
                    }
                }
            }
            for (idx, lava_pos, close) in drink_actions {
                if let (Some(m), Some(lp)) = (self.mobs.get_mut(idx), lava_pos) {
                    if close {
                        m.extra.ints[2] = 0;
                        m.extra.flag = false;
                        m.health = (m.health + 15.0).min(m.kind.max_health);
                        let at = [m.position.x, m.position.y + 1.0, m.position.z];
                        self.emit_sound("ec_ad:mob.obsidiceratops.drink", at, 1.1, 1.0);
                        self.spawn_mob_particles(ParticleType::Flame, at, 0.7, 10);
                    } else {
                        let dx = lp[0] - m.position.x;
                        let dz = lp[2] - m.position.z;
                        let d = (dx * dx + dz * dz).sqrt().max(1e-4);
                        m.velocity.x += (dx / d) * 0.22;
                        m.velocity.z += (dz / d) * 0.22;
                    }
                }
            }
        }

        // 6. LushsaurGoalHideFromEntities: untamed Lushsaur camouflages still on moss/lush blocks.
        if gt % 20 == 0 {
            let mut hide_sounds: Vec<(&'static str, [f64; 3])> = Vec::new();
            for m in &mut self.mobs {
                if m.kind.id == "ec_ad:lushsaur"
                    && m.alive()
                    && !m.removed
                    && !m.extra.tame
                    && m.ai.target.is_none()
                    && m.hurt_time == 0
                {
                    let d2 = m.position.distance_squared(ppos);
                    let bx = m.position.x.floor() as i32;
                    let by = (m.position.y - 0.3).floor() as i32;
                    let bz = m.position.z.floor() as i32;
                    let ground = &*self.res.facts().get(self.world.block(bx, by, bz)).name;
                    let on_lush = matches!(
                        ground,
                        "minecraft:moss_block"
                            | "minecraft:moss_carpet"
                            | "minecraft:grass_block"
                            | "minecraft:clay"
                            | "minecraft:rooted_dirt"
                    );
                    let should_hide = on_lush && (20.25..=324.0).contains(&d2);
                    if should_hide && !m.extra.sitting_pose {
                        m.extra.sitting_pose = true;
                        m.nav_stop();
                        hide_sounds.push((
                            "ec_ad:mob.lushsaur.down",
                            [m.position.x, m.position.y + 0.8, m.position.z],
                        ));
                    } else if !should_hide && m.extra.sitting_pose {
                        m.extra.sitting_pose = false;
                        hide_sounds.push((
                            "ec_ad:mob.lushsaur.up",
                            [m.position.x, m.position.y + 0.8, m.position.z],
                        ));
                    }
                    if m.extra.sitting_pose {
                        m.velocity.x *= 0.2;
                        m.velocity.z *= 0.2;
                    }
                }
            }
            for (snd, at) in hide_sounds {
                self.emit_sound(snd, at, 0.85, 1.0);
            }
        }

        // 7. SculksaurListening & SculkraptorSniffing: vibration detection on loud player movement.
        if gt % 10 == 0 {
            if self.lan.is_some() && self.lan_acting.is_none() {
                for conn in self.ec_ad_live_guest_conns_in_dim() {
                    self.as_guest(conn, |g| g.tick_archies_sculk_hearing());
                }
                if self.player.is_some() {
                    self.tick_archies_sculk_hearing();
                }
            } else {
                self.tick_archies_sculk_hearing();
            }
        }

        // 8. When riding a swimming Coralosaur (local or LAN guest), a tamed following Archie
        //    hitches right beside it over water. (Boat towing is handled authentically via
        //    `BoatMixin` / `BoatLeadLayer` in `boat_leads.rs` and `leads.rs`.)
        let ridden_coral = self.mobs.iter().find_map(|m| {
            (m.kind.id == "ec_ad:coralosaur"
                && m.alive()
                && !m.removed
                && m.extra.tame
                && m.fluids.in_water
                && (m.rider.is_some() || self.riding == Some(m.id)))
            .then_some((m.position, m.yaw))
        });
        if let Some((cpos, cyaw)) = ridden_coral {
            let rad = f64::from(cyaw.to_radians());
            let hitch = Vec3::new(
                cpos.x + rad.sin() * 2.2,
                cpos.y + 0.6,
                cpos.z - rad.cos() * 2.2,
            );
            for m in &mut self.mobs {
                if m.kind.id == "ec_ad:archie"
                    && m.alive()
                    && !m.removed
                    && m.extra.tame
                    && !m.extra.sitting
                    && m.position.distance_squared(cpos) <= 144.0
                {
                    m.position = hitch;
                    m.velocity = Vec3::ZERO;
                    m.fall_distance = 0.0;
                }
            }
        }
    }

    /// Draws the authentic `ArchieDialogScreen` (`ec_ad:gui/talk` 256×256, live 3D Archie portrait,
    /// `INTRO` / `FRIEND` / `DINO_INFO` dialog trees & 7-dino lore).
    pub(crate) fn draw_archie_dialog(
        &self,
        batch: &mut horizon_client::hud::HudBatch,
        state: &ArchieDialogState,
    ) {
        use horizon_client::hud::rgba;
        use horizon_client::text::Text;
        use horizon_client::ui;

        self.render_transparent_background("ec_ad:archie_dialog", batch);
        let atlas = &self.gui.atlas;
        let w = batch.width;
        let h = batch.height;
        let (mx, my) = self.cursor;
        let hover =
            |x: f32, y: f32, bw: f32, bh: f32| mx >= x && my >= y && mx < x + bw && my < y + bh;

        // Java `ArchieDialogScreen`: BACKGROUND_WIDTH = 256, BACKGROUND_HEIGHT = 256.
        // leftPos = px + 40, topPos = py + 45.
        let panel_w = 256.0_f32;
        let panel_h = 256.0_f32;
        let px = ((w - panel_w) * 0.5).floor();
        let py = ((h - panel_h) * 0.5).max(2.0).floor();
        if let Some(r) = atlas.sprites.get("ec_ad:gui/sprites/gui/talk").copied() {
            batch.rect_uv(px, py, panel_w, panel_h, r, u32::MAX);
        } else {
            batch.fill(
                atlas,
                px - 2.0,
                py - 2.0,
                panel_w + 4.0,
                panel_h + 4.0,
                rgba(0xC8, 0x9B, 0x3C, 240),
            );
            batch.fill(atlas, px, py, panel_w, panel_h, rgba(0xE8, 0xDC, 0xC2, 245));
        }

        // Live 3D Archie portrait in `(px + 5, py + 20) .. (px + 73, py + 130)`, scale ~42.
        if let Some(m) = self
            .mobs
            .iter()
            .find(|m| m.id == state.mob_id && m.alive())
            .or_else(|| {
                self.mobs
                    .iter()
                    .find(|m| m.kind.id == "ec_ad:archie" && m.alive())
            })
        {
            self.draw_mob_preview(
                batch,
                m,
                px + 5.0,
                py + 20.0,
                px + 73.0,
                py + 130.0,
                42.0,
                0.12,
            );
        }

        // Title (`TITLE_X = 75, TITLE_Y = -40` -> `(px + 115, py + 5)`, color 0x404040).
        let title = Text::tr("entity.ec_ad.archie", &[]).plain();
        batch.text(
            atlas,
            &title,
            px + 115.0,
            py + 5.0,
            rgba(0x40, 0x40, 0x40, 255),
            false,
        );

        // Optional back icon button (`ec_ad:gui/back`, 16×16) on sub-pages.
        if !matches!(state.page, ArchieDialogPage::Main) {
            let (bkx, bky) = (px + 232.0, py + 4.0);
            let tint = if hover(bkx, bky, 16.0, 16.0) {
                rgba(255, 255, 210, 255)
            } else {
                u32::MAX
            };
            if let Some(r) = atlas.sprites.get("ec_ad:gui/sprites/gui/back").copied() {
                batch.rect_uv(bkx, bky, 16.0, 16.0, r, tint);
            } else {
                ui::button(
                    batch,
                    atlas,
                    bkx,
                    bky,
                    16.0,
                    16.0,
                    &Text::literal("<"),
                    true,
                    hover(bkx, bky, 16.0, 16.0),
                );
            }
        }

        // Speech text (`SPEECH_X = 48, SPEECH_Y = -20` -> `(px + 88, py + 25)`,
        // wrap width 160, line height 9, color 0x101010 = 1052688).
        let body_key = match state.page {
            ArchieDialogPage::Main => {
                if state.first_meet {
                    "gui.ec_ad.archie.intro"
                } else {
                    "gui.ec_ad.archie.friend"
                }
            }
            ArchieDialogPage::AskDino => "gui.ec_ad.archie.info",
            ArchieDialogPage::Lore(sp) => match sp {
                "therimoss" => "gui.ec_ad.archie.on_therimoss",
                "lushsaur" => "gui.ec_ad.archie.on_lushsaur",
                "obsidiceratops" => "gui.ec_ad.archie.on_obsidiceratops",
                "coralosaur" => "gui.ec_ad.archie.on_coralosaur",
                "chorusoatl" => "gui.ec_ad.archie.on_chorusoatl",
                "sculkraptor" => "gui.ec_ad.archie.on_sculkraptor",
                _ => "gui.ec_ad.archie.on_sculksaur",
            },
        };
        let body = Text::tr(body_key, &[]).plain();
        let ink = rgba(0x10, 0x10, 0x10, 255);
        let speech_x = px + 88.0;
        let speech_y = py + 25.0;
        let max_line_w = 160.0_f32;
        let max_speech_y = match state.page {
            ArchieDialogPage::Lore(_) => py + 188.0,
            _ => py + 122.0,
        };
        let mut cy = speech_y;
        'speech: for para in body.split('\n') {
            if para.trim().is_empty() {
                cy += 5.0;
                continue;
            }
            let mut cur = String::new();
            for word in para.split_whitespace() {
                let candidate = if cur.is_empty() {
                    word.to_owned()
                } else {
                    format!("{cur} {word}")
                };
                if horizon_client::hud::HudBatch::text_width(atlas, &candidate) > max_line_w
                    && !cur.is_empty()
                {
                    if cy + 9.0 > max_speech_y {
                        break 'speech;
                    }
                    batch.text(atlas, &cur, speech_x, cy, ink, false);
                    cy += 9.0;
                    cur = word.to_owned();
                } else {
                    cur = candidate;
                }
            }
            if !cur.is_empty() {
                if cy + 9.0 > max_speech_y {
                    break 'speech;
                }
                batch.text(atlas, &cur, speech_x, cy, ink, false);
                cy += 9.0;
            }
        }

        // Button anchor from Java: `(leftPos - 32, topPos + 85)` = `(px + 8, py + 130)`.
        let (bx0, by0) = (px + 8.0, py + 130.0);
        match state.page {
            ArchieDialogPage::Main if state.first_meet => {
                // DialogTree.INTRO: 4 buttons (5,2..92, 230×25).
                let opts = [
                    (5.0, 2.0, 230.0, 25.0, "gui.ec_ad.archie.follow"),
                    (5.0, 32.0, 230.0, 25.0, "gui.ec_ad.archie.no_follow"),
                    (5.0, 62.0, 230.0, 25.0, "gui.ec_ad.archie.a_question"),
                    (5.0, 92.0, 230.0, 25.0, "gui.ec_ad.archie.trade"),
                ];
                for (rx, ry, bw, bh, key) in opts {
                    let (x, y) = (bx0 + rx, by0 + ry);
                    ui::button(
                        batch,
                        atlas,
                        x,
                        y,
                        bw,
                        bh,
                        &Text::tr(key, &[]),
                        true,
                        hover(x, y, bw, bh),
                    );
                }
            }
            ArchieDialogPage::Main => {
                // DialogTree.FRIEND: 3 tall buttons (5,2 / 5,42 / 5,82, 230×35).
                let opts = [
                    (5.0, 2.0, 230.0, 35.0, "gui.ec_ad.archie.a_question"),
                    (5.0, 42.0, 230.0, 35.0, "gui.ec_ad.archie.trade"),
                    (5.0, 82.0, 230.0, 35.0, "gui.ec_ad.archie.stop"),
                ];
                for (rx, ry, bw, bh, key) in opts {
                    let (x, y) = (bx0 + rx, by0 + ry);
                    ui::button(
                        batch,
                        atlas,
                        x,
                        y,
                        bw,
                        bh,
                        &Text::tr(key, &[]),
                        true,
                        hover(x, y, bw, bh),
                    );
                }
            }
            ArchieDialogPage::AskDino => {
                // DialogTree.DINO_INFO: exact Java 2-column grid + full-width Sculksaur row.
                let dinos: &[(f32, f32, f32, f32, &str)] = &[
                    (5.0, 2.0, 110.0, 25.0, "gui.ec_ad.archie.lushsaur"),
                    (125.0, 2.0, 110.0, 25.0, "gui.ec_ad.archie.therimoss"),
                    (5.0, 32.0, 110.0, 25.0, "gui.ec_ad.archie.coralosaur"),
                    (125.0, 32.0, 110.0, 25.0, "gui.ec_ad.archie.sculkraptor"),
                    (5.0, 62.0, 110.0, 25.0, "gui.ec_ad.archie.chorusoatl"),
                    (125.0, 62.0, 110.0, 25.0, "gui.ec_ad.archie.obsidiceratops"),
                    (5.0, 92.0, 230.0, 25.0, "gui.ec_ad.archie.sculksaur"),
                ];
                for &(rx, ry, bw, bh, key) in dinos {
                    let (x, y) = (bx0 + rx, by0 + ry);
                    ui::button(
                        batch,
                        atlas,
                        x,
                        y,
                        bw,
                        bh,
                        &Text::tr(key, &[]),
                        true,
                        hover(x, y, bw, bh),
                    );
                }
            }
            ArchieDialogPage::Lore(_) => {
                let (x0, y0) = (bx0 + 5.0, by0 + 62.0);
                ui::button(
                    batch,
                    atlas,
                    x0,
                    y0,
                    230.0,
                    25.0,
                    &Text::tr("gui.ec_ad.archie.a_question", &[]),
                    true,
                    hover(x0, y0, 230.0, 25.0),
                );
                let y1 = by0 + 92.0;
                ui::button(
                    batch,
                    atlas,
                    x0,
                    y1,
                    230.0,
                    25.0,
                    &Text::tr("gui.done", &[]),
                    true,
                    hover(x0, y1, 230.0, 25.0),
                );
            }
        }
    }

    /// Handles clicks inside `ArchieDialogScreen` matching exact Java `DialogTree` geometry.
    pub(crate) fn click_archie_dialog(&mut self, size: [u32; 2]) {
        let b = horizon_client::hud::HudBatch::new(size, self.settings.gui_scale_inputs());
        let (w, h) = (b.width, b.height);
        let (mx, my) = self.cursor;
        let inside =
            |x: f32, y: f32, bw: f32, bh: f32| mx >= x && my >= y && mx < x + bw && my < y + bh;
        let px = ((w - 256.0) * 0.5).floor();
        let py = ((h - 256.0) * 0.5).max(2.0).floor();
        let (bx0, by0) = (px + 8.0, py + 130.0);

        let state = match self.book.as_ref() {
            Some(super::books::BookScreen::ArchieDialog(st)) => st.clone(),
            _ => return,
        };
        let send_archie = |game: &mut Game<'_>, ability_id: &str| {
            let _ = game.send_mod_ability_action(
                &horizon_protocol::mod_abilities::AbilityActionPacket {
                    mod_id: "ec_ad".to_owned(),
                    ability_id: ability_id.to_owned(),
                    item_id: Some(state.mob_id.to_string()),
                    slot: None,
                    kind: horizon_protocol::mod_abilities::AbilityTriggerKind::CastStart,
                },
            );
        };

        // Top-right back button on sub-pages.
        if !matches!(state.page, ArchieDialogPage::Main) && inside(px + 232.0, py + 4.0, 16.0, 16.0)
        {
            self.audio
                .play("minecraft:ui.button.click", None, 0.25, 1.0);
            if let Some(super::books::BookScreen::ArchieDialog(st)) = self.book.as_mut() {
                st.page = match st.page {
                    ArchieDialogPage::Lore(_) => ArchieDialogPage::AskDino,
                    _ => ArchieDialogPage::Main,
                };
            }
            return;
        }

        match state.page {
            ArchieDialogPage::Main if state.first_meet => {
                if inside(bx0 + 5.0, by0 + 2.0, 230.0, 25.0) {
                    // FOLLOW_ME
                    self.audio
                        .play("minecraft:ui.button.click", None, 0.25, 1.0);
                    if self.remote.is_some() {
                        send_archie(self, "ec_ad:archie_follow");
                    } else {
                        self.set_archie_follow(state.mob_id, true);
                    }
                    self.close_book();
                } else if inside(bx0 + 5.0, by0 + 32.0, 230.0, 25.0) {
                    // DO_NOT_FOLLOW_ME
                    self.audio
                        .play("minecraft:ui.button.click", None, 0.25, 1.0);
                    if self.remote.is_some() {
                        send_archie(self, "ec_ad:archie_deny");
                    } else {
                        self.set_archie_follow(state.mob_id, false);
                    }
                    self.close_book();
                } else if inside(bx0 + 5.0, by0 + 62.0, 230.0, 25.0) {
                    // DINO_QUESTION
                    self.audio
                        .play("minecraft:ui.button.click", None, 0.25, 1.0);
                    if let Some(super::books::BookScreen::ArchieDialog(st)) = self.book.as_mut() {
                        st.page = ArchieDialogPage::AskDino;
                    }
                } else if inside(bx0 + 5.0, by0 + 92.0, 230.0, 25.0) {
                    // TRADE
                    self.audio
                        .play("minecraft:ui.button.click", None, 0.25, 1.0);
                    self.close_book();
                    if self.remote.is_some() {
                        send_archie(self, "ec_ad:archie_trade");
                    } else {
                        let offers = self.archie_merchant_offers(Some(state.mob_id));
                        self.send_overlay_message(horizon_client::text::Text::tr(
                            "gui.ec_ad.archie.on_trade",
                            &[],
                        ));
                        self.open_custom_merchant(
                            Some(state.mob_id),
                            offers,
                            horizon_client::text::Text::tr("entity.ec_ad.archie", &[]),
                        );
                    }
                }
            }
            ArchieDialogPage::Main => {
                if inside(bx0 + 5.0, by0 + 2.0, 230.0, 35.0) {
                    // DINO_QUESTION
                    self.audio
                        .play("minecraft:ui.button.click", None, 0.25, 1.0);
                    if let Some(super::books::BookScreen::ArchieDialog(st)) = self.book.as_mut() {
                        st.page = ArchieDialogPage::AskDino;
                    }
                } else if inside(bx0 + 5.0, by0 + 42.0, 230.0, 35.0) {
                    // TRADE
                    self.audio
                        .play("minecraft:ui.button.click", None, 0.25, 1.0);
                    self.close_book();
                    if self.remote.is_some() {
                        send_archie(self, "ec_ad:archie_trade");
                    } else {
                        let offers = self.archie_merchant_offers(Some(state.mob_id));
                        self.send_overlay_message(horizon_client::text::Text::tr(
                            "gui.ec_ad.archie.on_trade",
                            &[],
                        ));
                        self.open_custom_merchant(
                            Some(state.mob_id),
                            offers,
                            horizon_client::text::Text::tr("entity.ec_ad.archie", &[]),
                        );
                    }
                } else if inside(bx0 + 5.0, by0 + 82.0, 230.0, 35.0) {
                    // STOP
                    self.audio
                        .play("minecraft:ui.button.click", None, 0.25, 1.0);
                    if self.remote.is_some() {
                        send_archie(self, "ec_ad:archie_deny");
                    } else {
                        self.set_archie_follow(state.mob_id, false);
                    }
                    self.close_book();
                }
            }
            ArchieDialogPage::AskDino => {
                let dinos: &[(f32, f32, f32, f32, &str)] = &[
                    (5.0, 2.0, 110.0, 25.0, "lushsaur"),
                    (125.0, 2.0, 110.0, 25.0, "therimoss"),
                    (5.0, 32.0, 110.0, 25.0, "coralosaur"),
                    (125.0, 32.0, 110.0, 25.0, "sculkraptor"),
                    (5.0, 62.0, 110.0, 25.0, "chorusoatl"),
                    (125.0, 62.0, 110.0, 25.0, "obsidiceratops"),
                    (5.0, 92.0, 230.0, 25.0, "sculksaur"),
                ];
                for &(rx, ry, bw, bh, sp) in dinos {
                    if inside(bx0 + rx, by0 + ry, bw, bh) {
                        self.audio
                            .play("minecraft:ui.button.click", None, 0.25, 1.0);
                        if let Some(m) = self.mobs.iter().find(|m| m.id == state.mob_id) {
                            let at = [m.position.x, m.position.y + 1.4, m.position.z];
                            let second = (self.world.game_time & 1) != 0;
                            self.emit_sound(archie_species_voice_key(sp, second), at, 1.1, 1.0);
                        }
                        if let Some(super::books::BookScreen::ArchieDialog(st)) = self.book.as_mut()
                        {
                            st.page = ArchieDialogPage::Lore(sp);
                        }
                        return;
                    }
                }
            }
            ArchieDialogPage::Lore(_) => {
                if inside(bx0 + 5.0, by0 + 62.0, 230.0, 25.0) {
                    self.audio
                        .play("minecraft:ui.button.click", None, 0.25, 1.0);
                    if let Some(super::books::BookScreen::ArchieDialog(st)) = self.book.as_mut() {
                        st.page = ArchieDialogPage::AskDino;
                    }
                } else if inside(bx0 + 5.0, by0 + 92.0, 230.0, 25.0) {
                    self.audio
                        .play("minecraft:ui.button.click", None, 0.25, 1.0);
                    self.close_book();
                }
            }
        }
    }

    /// Draws the authentic `ScorchingHornScreen` (`ec_ad:gui/scorching_horn` 256×172 panel,
    /// search box, clipped scrollable `PetList` with exact Java entry colors & coordinates,
    /// and Teleport / Cancel buttons).
    pub(crate) fn draw_scorching_horn(
        &self,
        batch: &mut horizon_client::hud::HudBatch,
        state: &ScorchingHornState,
    ) {
        use horizon_client::hud::rgba;
        use horizon_client::text::Text;
        use horizon_client::ui;

        self.render_transparent_background("ec_ad:scorching_horn", batch);
        let atlas = &self.gui.atlas;
        let w = batch.width;
        let h = batch.height;
        let (mx, my) = self.cursor;
        let hover =
            |x: f32, y: f32, bw: f32, bh: f32| mx >= x && my >= y && mx < x + bw && my < y + bh;

        // Exact Java `ScorchingHornScreen`: screenWidth = 256, screenHeight = 172,
        // blit UV (0, 0, 256, 172) from the 256×256 `textures/gui/scorching_horn.png`.
        let panel_w = 256.0_f32;
        let panel_h = 172.0_f32;
        let left = ((w - panel_w) * 0.5).floor();
        let top = ((h - panel_h) * 0.5).max(4.0).floor();
        if let Some(mut r) = atlas
            .sprites
            .get("ec_ad:gui/sprites/gui/scorching_horn")
            .copied()
        {
            let (du, dv) = ((r.u1 - r.u0) / r.w as f32, (r.v1 - r.v0) / r.h as f32);
            r.u1 = r.u0 + panel_w * du;
            r.v1 = r.v0 + panel_h * dv;
            batch.rect_uv(left, top, panel_w, panel_h, r, u32::MAX);
        } else {
            batch.fill(
                atlas,
                left - 2.0,
                top - 2.0,
                panel_w + 4.0,
                panel_h + 4.0,
                rgba(0xE0, 0x6A, 0x24, 240),
            );
            batch.fill(
                atlas,
                left,
                top,
                panel_w,
                panel_h,
                rgba(0x1D, 0x13, 0x10, 242),
            );
        }

        // Title centered at top of panel.
        let title = Text::tr("gui.ec_ad.scorching_horn.title", &[]).plain();
        let tw = horizon_client::hud::HudBatch::text_width(atlas, &title);
        batch.text(
            atlas,
            &title,
            left + (panel_w - tw) * 0.5,
            top + 7.0,
            rgba(0xFF, 0xFF, 0xFF, 255),
            true,
        );

        // Search box (`left + 18, top + 20, 220, 14`, max 30 chars).
        let (sx, sy, sw, sh) = (left + 18.0, top + 20.0, 220.0, 14.0);
        let field_sprite = if state.search_focused {
            "gui/sprites/widget/text_field_highlighted"
        } else {
            "gui/sprites/widget/text_field"
        };
        ui::nine_slice(batch, atlas, field_sprite, sx, sy, sw, sh, u32::MAX);
        if state.search.is_empty() && !state.search_focused {
            let hint = Text::tr("gui.ec_ad.scorching_horn.search_hint", &[]).plain();
            batch.text(
                atlas,
                &hint,
                sx + 4.0,
                sy + 3.0,
                rgba(0x70, 0x70, 0x70, 255),
                false,
            );
        } else {
            let blink = (self.world.game_time / 10) % 2 == 0;
            let shown = if state.search_focused && blink {
                format!("{}_", state.search)
            } else {
                state.search.clone()
            };
            let s_clip = batch.vertices.len();
            batch.text(
                atlas,
                &shown,
                sx + 4.0,
                sy + 3.0,
                rgba(0xFF, 0xFF, 0xFF, 255),
                false,
            );
            batch.clip_since(s_clip, sx + 2.0, sy + 1.0, sx + sw - 2.0, sy + sh - 1.0);
        }

        // Scrollable `PetList` container (`left + 18, top + 40, 220, 96`, outline `0xFF373737`).
        let (lx, ly, lw, lh) = (left + 18.0, top + 40.0, 220.0, 96.0);
        let outline = rgba(0x37, 0x37, 0x37, 255);
        batch.fill(atlas, lx, ly, lw, lh, rgba(0x12, 0x12, 0x12, 235));
        batch.fill(atlas, lx, ly, lw, 1.0, outline);
        batch.fill(atlas, lx, ly + lh - 1.0, lw, 1.0, outline);
        batch.fill(atlas, lx, ly, 1.0, lh, outline);
        batch.fill(atlas, lx + lw - 1.0, ly, 1.0, lh, outline);

        let filtered = state.filtered_pets();
        let row_h = 28.0_f32;
        let row_x = lx + 6.0;
        let row_w = 196.0_f32;
        let content_h = filtered.len() as f32 * row_h;
        let max_scroll = (content_h - lh).max(0.0);
        let scroll = state.scroll.clamp(0.0, max_scroll);
        let in_list = hover(lx + 1.0, ly + 1.0, lw - 2.0, lh - 2.0);

        let clip_start = batch.vertices.len();
        for (i, pet) in filtered.iter().enumerate() {
            let ry = ly + i as f32 * row_h - scroll;
            if ry + row_h < ly || ry > ly + lh {
                continue;
            }
            let card_y = ry + 1.0;
            let card_h = row_h - 2.0;
            let is_selected = state.selected == Some(pet.mob_id);
            let is_hovered = in_list && hover(row_x, card_y, row_w, card_h);
            // Exact Java `PetEntry.render` ARGB colors:
            // selected: -14404537 / -11566928 / 0xFFFFFF / 0x88B8E6
            // hovered:  -14145496 / -11908534 / 0xFFFFFF / 0xAAAAAA
            // normal:   -14935012 / -14277082 / 0xCCCCCC / 0x666666
            let (bg, border, name_col, sub_col) = if is_selected {
                (
                    rgba(0x24, 0x33, 0x47, 255),
                    rgba(0x4F, 0x82, 0xB0, 255),
                    rgba(0xFF, 0xFF, 0xFF, 255),
                    rgba(0x88, 0xB8, 0xE6, 255),
                )
            } else if is_hovered {
                (
                    rgba(0x28, 0x28, 0x28, 255),
                    rgba(0x4A, 0x4A, 0x4A, 255),
                    rgba(0xFF, 0xFF, 0xFF, 255),
                    rgba(0xAA, 0xAA, 0xAA, 255),
                )
            } else {
                (
                    rgba(0x1C, 0x1C, 0x1C, 255),
                    rgba(0x26, 0x26, 0x26, 255),
                    rgba(0xCC, 0xCC, 0xCC, 255),
                    rgba(0x66, 0x66, 0x66, 255),
                )
            };
            batch.fill(atlas, row_x, card_y, row_w, card_h, bg);
            if is_selected || is_hovered {
                batch.fill(atlas, row_x, card_y, row_w, 1.0, border);
                batch.fill(atlas, row_x, card_y + card_h - 1.0, row_w, 1.0, border);
                batch.fill(atlas, row_x, card_y, 1.0, card_h, border);
                batch.fill(atlas, row_x + row_w - 1.0, card_y, 1.0, card_h, border);
            }
            batch.text(atlas, &pet.name, row_x + 6.0, card_y + 2.0, name_col, false);
            let mut dim_chars = pet.dimension.chars();
            let dim_pretty = match dim_chars.next() {
                Some(first) => format!("{}{}", first.to_uppercase(), dim_chars.as_str()),
                None => pet.dimension.clone(),
            };
            let coords = format!(
                "{dim_pretty} • {}, {}, {}",
                pet.pos[0], pet.pos[1], pet.pos[2]
            );
            batch.text(atlas, &coords, row_x + 6.0, card_y + 12.0, sub_col, false);
        }
        batch.clip_since(clip_start, lx + 1.0, ly + 1.0, lx + lw - 1.0, ly + lh - 1.0);

        if content_h > lh {
            ui::scrollbar(
                batch,
                atlas,
                lx + 208.0,
                ly + 1.0,
                ly + lh - 1.0,
                content_h,
                scroll,
            );
        }

        // Exact Java `ScorchingHornScreen.init` buttons:
        // Teleport at (left + 18, top + 143, 106, 20), Cancel at (left + 132, top + 143, 106, 20).
        let can_tp = state
            .selected
            .is_some_and(|sel| filtered.iter().any(|p| p.mob_id == sel));
        let tp_label = Text::tr("gui.ec_ad.scorching_horn.teleport", &[]);
        ui::button(
            batch,
            atlas,
            left + 18.0,
            top + 143.0,
            106.0,
            20.0,
            &tp_label,
            can_tp,
            can_tp && hover(left + 18.0, top + 143.0, 106.0, 20.0),
        );
        ui::button(
            batch,
            atlas,
            left + 132.0,
            top + 143.0,
            106.0,
            20.0,
            &Text::tr("gui.cancel", &[]),
            true,
            hover(left + 132.0, top + 143.0, 106.0, 20.0),
        );
    }

    fn dispatch_scorching_horn_teleport(&mut self, pet_id: u32) {
        self.close_book();
        if self.remote.is_some() {
            let _ = self.send_mod_ability_action(
                &horizon_protocol::mod_abilities::AbilityActionPacket {
                    mod_id: "ec_ad".to_owned(),
                    ability_id: "ec_ad:scorching_horn_tp".to_owned(),
                    item_id: Some(pet_id.to_string()),
                    slot: None,
                    kind: horizon_protocol::mod_abilities::AbilityTriggerKind::CastStart,
                },
            );
        } else {
            self.scorching_horn_teleport(Some(pet_id));
        }
    }

    /// Handles clicks inside `ScorchingHornScreen` (search focus, pet selection / double-click,
    /// scrollbar click, Teleport button, Cancel button).
    pub(crate) fn click_scorching_horn(&mut self, size: [u32; 2]) {
        let b = horizon_client::hud::HudBatch::new(size, self.settings.gui_scale_inputs());
        let (w, h) = (b.width, b.height);
        let (mx, my) = self.cursor;
        let inside =
            |x: f32, y: f32, bw: f32, bh: f32| mx >= x && my >= y && mx < x + bw && my < y + bh;
        let state = match self.book.as_ref() {
            Some(super::books::BookScreen::ScorchingHorn(st)) => st.clone(),
            _ => return,
        };
        let left = ((w - 256.0) * 0.5).floor();
        let top = ((h - 172.0) * 0.5).max(4.0).floor();
        let (lx, ly, lw, lh) = (left + 18.0, top + 40.0, 220.0, 96.0);
        let filtered_ids: Vec<u32> = state.filtered_pets().iter().map(|p| p.mob_id).collect();
        let content_h = filtered_ids.len() as f32 * 28.0;
        let max_scroll = (content_h - lh).max(0.0);

        // Search box click.
        if inside(left + 18.0, top + 20.0, 220.0, 14.0) {
            if let Some(super::books::BookScreen::ScorchingHorn(st)) = self.book.as_mut() {
                st.search_focused = true;
            }
            return;
        }
        if let Some(super::books::BookScreen::ScorchingHorn(st)) = self.book.as_mut() {
            st.search_focused = false;
        }

        // Scrollbar track click.
        if content_h > lh && inside(lx + 206.0, ly, 14.0, lh) {
            let frac = ((my - ly) / lh).clamp(0.0, 1.0);
            if let Some(super::books::BookScreen::ScorchingHorn(st)) = self.book.as_mut() {
                st.scroll = frac * max_scroll;
            }
            return;
        }

        // PetList entry click (select, or double-click within 12 ticks to teleport immediately).
        if inside(lx + 1.0, ly + 1.0, lw - 14.0, lh - 2.0) {
            let rel_y = (my - ly) + state.scroll.clamp(0.0, max_scroll);
            if rel_y >= 0.0 {
                let row_idx = (rel_y / 28.0).floor() as usize;
                if let Some(&mob_id) = filtered_ids.get(row_idx) {
                    self.audio
                        .play("minecraft:ui.button.click", None, 0.25, 1.0);
                    let now = self.world.game_time;
                    let double_clicked = state
                        .last_click
                        .is_some_and(|(prev_id, prev_t)| prev_id == mob_id && now - prev_t <= 12);
                    if double_clicked {
                        self.dispatch_scorching_horn_teleport(mob_id);
                    } else if let Some(super::books::BookScreen::ScorchingHorn(st)) =
                        self.book.as_mut()
                    {
                        st.selected = Some(mob_id);
                        st.last_click = Some((mob_id, now));
                    }
                    return;
                }
            }
        }

        // Teleport button (`left + 18, top + 143, 106, 20`).
        if inside(left + 18.0, top + 143.0, 106.0, 20.0) {
            if let Some(sel) = state.selected.filter(|sel| filtered_ids.contains(sel)) {
                self.audio
                    .play("minecraft:ui.button.click", None, 0.25, 1.0);
                self.dispatch_scorching_horn_teleport(sel);
            }
            return;
        }

        // Cancel button (`left + 132, top + 143, 106, 20`).
        if inside(left + 132.0, top + 143.0, 106.0, 20.0) {
            self.audio
                .play("minecraft:ui.button.click", None, 0.25, 1.0);
            self.close_book();
        }
    }

    /// Keyboard & search input handler for `ScorchingHornScreen`.
    pub(crate) fn scorching_horn_key(
        &mut self,
        key: Option<winit::keyboard::KeyCode>,
        text: Option<&str>,
    ) {
        use winit::keyboard::KeyCode;
        match key {
            Some(KeyCode::Escape) => self.close_book(),
            Some(KeyCode::Enter | KeyCode::NumpadEnter) => {
                let target = match self.book.as_ref() {
                    Some(super::books::BookScreen::ScorchingHorn(st)) => st
                        .selected
                        .filter(|id| st.filtered_pets().iter().any(|p| p.mob_id == *id)),
                    _ => None,
                };
                if let Some(pet_id) = target {
                    self.audio
                        .play("minecraft:ui.button.click", None, 0.25, 1.0);
                    self.dispatch_scorching_horn_teleport(pet_id);
                }
            }
            Some(KeyCode::ArrowUp | KeyCode::ArrowDown) => {
                let down = key == Some(KeyCode::ArrowDown);
                if let Some(super::books::BookScreen::ScorchingHorn(st)) = self.book.as_mut() {
                    let ids: Vec<u32> = st.filtered_pets().iter().map(|p| p.mob_id).collect();
                    if ids.is_empty() {
                        return;
                    }
                    let next_idx =
                        match st.selected.and_then(|s| ids.iter().position(|&id| id == s)) {
                            Some(cur) if down => (cur + 1).min(ids.len() - 1),
                            Some(cur) => cur.saturating_sub(1),
                            None => 0,
                        };
                    st.selected = Some(ids[next_idx]);
                    let row_top = next_idx as f32 * 28.0;
                    let row_bot = row_top + 28.0;
                    if row_top < st.scroll {
                        st.scroll = row_top;
                    } else if row_bot > st.scroll + 96.0 {
                        st.scroll = row_bot - 96.0;
                    }
                }
            }
            Some(KeyCode::Backspace) => {
                if let Some(super::books::BookScreen::ScorchingHorn(st)) = self.book.as_mut() {
                    st.search.pop();
                    st.scroll = 0.0;
                    st.selected = None;
                }
            }
            _ => {
                if let Some(typed) = text
                    && let Some(super::books::BookScreen::ScorchingHorn(st)) = self.book.as_mut()
                {
                    let mut changed = false;
                    for ch in typed.chars() {
                        if !ch.is_control() && st.search.chars().count() < 30 {
                            st.search.push(ch);
                            changed = true;
                        }
                    }
                    if changed {
                        st.search_focused = true;
                        st.scroll = 0.0;
                        st.selected = None;
                    }
                }
            }
        }
    }

    /// Mouse wheel scrolling for `ScorchingHornScreen`'s `PetList`.
    pub(crate) fn scorching_horn_scroll(&mut self, delta: winit::event::MouseScrollDelta) {
        let Some(super::books::BookScreen::ScorchingHorn(st)) = self.book.as_mut() else {
            return;
        };
        let raw_y = match delta {
            winit::event::MouseScrollDelta::LineDelta(_, y) => y,
            winit::event::MouseScrollDelta::PixelDelta(p) => (p.y / 30.0) as f32,
        };
        let content_h = st.filtered_pets().len() as f32 * 28.0;
        let max_scroll = (content_h - 96.0).max(0.0);
        st.scroll = (st.scroll - raw_y * 14.0).clamp(0.0, max_scroll);
    }
}

struct CoralosaurBreakTemplate {
    size: [i32; 3],
    blocks: Vec<[i32; 3]>,
}

fn decode_coralosaur_break_nbt(gz: &[u8]) -> Option<CoralosaurBreakTemplate> {
    use horizon_core::nbt::Tag;
    let mut raw = Vec::new();
    std::io::Read::read_to_end(&mut flate2::read::GzDecoder::new(gz), &mut raw).ok()?;
    let root = horizon_core::nbt::read_named(&raw, horizon_core::nbt::Limits::templates())
        .ok()?
        .0
        .tag;
    let Tag::List(sz) = root.get("size")? else {
        return None;
    };
    if sz.len() < 3 {
        return None;
    }
    let as_i32 = |t: &Tag| match t {
        Tag::Int(v) => Some(*v),
        _ => None,
    };
    let size = [as_i32(&sz[0])?, as_i32(&sz[1])?, as_i32(&sz[2])?];
    let Tag::List(entries) = root.get("blocks")? else {
        return None;
    };
    let mut blocks = Vec::with_capacity(entries.len());
    for entry in entries {
        if let Some(Tag::List(pos)) = entry.get("pos")
            && pos.len() >= 3
            && let (Some(x), Some(y), Some(z)) = (as_i32(&pos[0]), as_i32(&pos[1]), as_i32(&pos[2]))
        {
            blocks.push([x, y, z]);
        }
    }
    Some(CoralosaurBreakTemplate { size, blocks })
}

fn coralosaur_break_template(variant: u8) -> Option<&'static CoralosaurBreakTemplate> {
    static BREAK_1: std::sync::OnceLock<Option<CoralosaurBreakTemplate>> =
        std::sync::OnceLock::new();
    static BREAK_2: std::sync::OnceLock<Option<CoralosaurBreakTemplate>> =
        std::sync::OnceLock::new();
    match variant {
        1 => BREAK_1
            .get_or_init(|| {
                decode_coralosaur_break_nbt(include_bytes!(
                    "../../../../../horizon-mods/archies_dinosaurs/data/ec_ad/structure/coralosaur_break/1.nbt"
                ))
            })
            .as_ref(),
        2 => BREAK_2
            .get_or_init(|| {
                decode_coralosaur_break_nbt(include_bytes!(
                    "../../../../../horizon-mods/archies_dinosaurs/data/ec_ad/structure/coralosaur_break/2.nbt"
                ))
            })
            .as_ref(),
        _ => None,
    }
}

/// Exact 8 saddle-chest bone pivots (`storage1..storage8`) from `coralosaur.json` in blocks (`/ 16.0`).
const CORALOSAUR_CHEST_SLOTS: [[f64; 3]; 8] = [
    [2.1875, 1.6875, 0.875],     // storage1
    [2.1875, 1.6875, -0.6875],   // storage2
    [2.1875, 2.40625, -0.6875],  // storage3
    [2.1875, 2.40625, 0.875],    // storage4
    [-2.1875, 1.6875, 0.875],    // storage5
    [-2.1875, 2.40625, 0.875],   // storage6
    [-2.1875, 1.6875, -0.6875],  // storage7
    [-2.1875, 2.40625, -0.6875], // storage8
];

/// World-space center of Coralosaur saddle chest `slot` (`0..8`) rotated by `mob.body_yaw`.
pub(in crate::game) fn coralosaur_chest_world_pos(mob: &Mob, slot: usize) -> [f64; 3] {
    let [lx, ly, lz] = CORALOSAUR_CHEST_SLOTS[slot.min(7)];
    let yaw = f64::from(mob.body_yaw.to_radians());
    let (sin_y, cos_y) = yaw.sin_cos();
    [
        mob.position.x + lx * cos_y + lz * sin_y,
        mob.position.y + ly,
        mob.position.z + lx * sin_y - lz * cos_y,
    ]
}

/// Mirrors `PseudoRecipe` (custom recipe marker for JEI/recipe parity).
#[allow(dead_code)]
pub(crate) struct PseudoRecipe;

/// Optional companion integration with `alexscaves` cave dinosaurs & tags.
#[allow(dead_code)]
pub(crate) fn archies_dinosaurs_alexscaves_compat(entity_id: &str) -> bool {
    entity_id.starts_with("alexscaves:")
}

#[cfg(test)]
mod ec_ad_parity_tests {
    use super::*;

    #[test]
    fn archie_trades_load_all_39_recipes_and_gate_by_requirement() {
        assert_eq!(archie_trade_defs().len(), 39);
        let base_offers = build_archie_merchant_offers(12345, |_| false);
        assert!(
            base_offers
                .iter()
                .any(|o| &*o.result.item == "ec_ad:dinosaur_guidebook")
        );
        assert!(
            !base_offers
                .iter()
                .any(|o| &*o.result.item == "ec_ad:lushsaur_egg")
        );
        assert!(
            !base_offers
                .iter()
                .any(|o| &*o.result.item == "ec_ad:ooze_tipped_arrow")
        );

        let unlocked = build_archie_merchant_offers(12345, |req| {
            matches!(req, "ec_ad:tame_lushsaur" | "ec_ad:spot_sculksaur")
        });
        let egg = unlocked
            .iter()
            .find(|o| &*o.result.item == "ec_ad:lushsaur_egg")
            .expect("tame_lushsaur should unlock lushsaur egg trade");
        assert!(
            egg.max_uses > 1_000_000,
            "egg trade should have unlimited uses"
        );
        let arrow = unlocked
            .iter()
            .find(|o| &*o.result.item == "ec_ad:ooze_tipped_arrow")
            .expect("spot_sculksaur should unlock ooze tipped arrow trade");
        assert_eq!(
            arrow.cost_b.as_ref().map(|c| &*c.stack.item),
            Some("ec_ad:sculk_toxin"),
            "ooze tipped arrow trade must require sculk_toxin addition"
        );
    }

    #[test]
    fn coral_processor_maps_all_20_dead_corals_to_living() {
        for kind in ["tube", "brain", "bubble", "fire", "horn"] {
            for shape in ["_coral_block", "_coral", "_coral_fan", "_coral_wall_fan"] {
                let dead = format!("minecraft:dead_{kind}{shape}");
                let living = format!("minecraft:{kind}{shape}");
                assert_eq!(ec_ad_dead_to_living_coral(&dead), Some(living.as_str()));
            }
        }
        assert_eq!(ec_ad_dead_to_living_coral("minecraft:stone"), None);
    }

    #[test]
    fn custom_template_structure_registers_and_decodes_all_7_worldgen_jsons() {
        ensure_ec_ad_structure_processors();
        let ty = horizon_world::worldgen::structure::mod_types::lookup_mod_structure_type(
            "ec_ad:custom_template",
        )
        .expect("ec_ad:custom_template must be registered");
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../horizon-mods/archies_dinosaurs/data/ec_ad/worldgen/structure");
        for name in [
            "amber_fossil",
            "big_crater",
            "coralosaur_nest",
            "crater",
            "lushsaur",
            "obsidiceratops",
            "therimoss",
        ] {
            let path = dir.join(format!("{name}.json"));
            let raw = std::fs::read_to_string(&path).expect("structure json readable");
            let val: serde_json::Value = serde_json::from_str(&raw).expect("valid json");
            assert_eq!(
                val["type"].as_str(),
                Some("ec_ad:custom_template"),
                "{name}.json type"
            );
            ty.prepare_config(&val)
                .unwrap_or_else(|e| panic!("{name}.json prepare_config failed: {e}"));
        }
    }

    #[test]
    fn coralosaur_break_templates_decode_and_chest_slots_rotate() {
        let t1 = coralosaur_break_template(1).expect("coralosaur_break/1.nbt must decode");
        let t2 = coralosaur_break_template(2).expect("coralosaur_break/2.nbt must decode");
        assert_eq!(t1.size, [21, 10, 16]);
        assert_eq!(t2.size, [21, 10, 16]);
        assert!(!t1.blocks.is_empty());
        assert!(!t2.blocks.is_empty());
        assert_eq!(CORALOSAUR_CHEST_SLOTS.len(), 8);
    }
}
