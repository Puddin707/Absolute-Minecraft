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

#[derive(Clone, Debug)]
pub(crate) struct ScorchingHornPet {
    pub(crate) mob_id: u32,
    pub(crate) species: String,
    pub(crate) health: f32,
    pub(crate) max_health: f32,
    pub(crate) distance: i32,
    pub(crate) dim_label: Option<&'static str>,
}

#[derive(Clone, Debug)]
pub(crate) struct ScorchingHornState {
    pub(crate) pets: Vec<ScorchingHornPet>,
}

/// Persistent cross-dimension pet snapshot for `ScorchingHornScreen` / `TeleportPetMessage`.
#[derive(Clone, Debug)]
pub(crate) struct CrossDimPet {
    pub(crate) mob_id: u32,
    pub(crate) species: String,
    pub(crate) health: f32,
    pub(crate) max_health: f32,
    pub(crate) claw_tier: i32,
    pub(crate) is_baby: bool,
    pub(crate) age: i32,
}

#[derive(Default)]
pub(crate) struct ArchiesDinosaursState {
    pub(crate) anim: HashMap<u32, AnimProgress>,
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
    /// `SculksaurHandler`: ticks a Warden has been active near the player & spawn cooldown.
    pub(crate) warden_bait_ticks: u32,
    pub(crate) sculksaur_spawn_cooldown: u32,
    /// `SculksaurEmerging`: active ground-eruption animations `mob_id -> (remaining_ticks, surface_y, target_warden)`.
    pub(crate) sculksaur_emerging: HashMap<u32, (u16, f64, Option<u32>)>,
    /// `ArchieHandler`: natural spawn timer and ambient speech cooldown.
    pub(crate) archie_spawn_timer: u32,
    pub(crate) archie_chatter_cooldown: u32,
    /// Fueled placed Totems: block pos -> (totem_block_id, remaining_ticks).
    pub(crate) active_totems: HashMap<[i32; 3], (String, u32)>,
    /// Waxed placed Dino Eggs (Honeycomb right-click prevents hatching, matching `DinoEggBlock.WAXED`).
    pub(crate) waxed_eggs: HashSet<[i32; 3]>,
    /// Cross-dimension registry of owned tamed `ec_ad` pets for `ScorchingHorn`.
    pub(crate) known_pets: HashMap<(Dim, u32), CrossDimPet>,
    /// Old `(dim, mob_id)` copies already summoned to another dimension, pruned on return.
    pub(crate) pending_dim_removals: HashSet<(Dim, u32)>,
}

fn ec_ad_dim_label(dim: Dim) -> &'static str {
    match dim {
        Dim::Overworld => "Overworld",
        Dim::Nether => "Nether",
        Dim::End => "End",
        Dim::Extra(_) => "Dimension",
    }
}

fn ec_ad_dim_from_label(label: &str) -> Option<&'static str> {
    match label {
        "Overworld" => Some("Overworld"),
        "Nether" => Some("Nether"),
        "End" => Some("End"),
        "Dimension" => Some("Dimension"),
        _ => None,
    }
}

const EC_AD_UI_CHANNEL: &str = "ec_ad:ui";

pub(in crate::game) fn handle_ec_ad_ability_packet(
    game: &mut Game<'_>,
    ctx: &crate::game::mod_contracts::AbilityDispatchContext<'_>,
) {
    match ctx.ability_id {
        "ec_ad:armor_ability" => game.execute_ec_ad_armor_ability(),
        "ec_ad:mount_attack" => game.execute_ec_ad_mount_attack(false),
        "ec_ad:mount_special" => game.execute_ec_ad_mount_attack(true),
        "ec_ad:archie_trade" => {
            game.open_custom_merchant(
                archie_merchant_offers(),
                horizon_client::text::Text::tr("entity.ec_ad.archie", &[]),
            );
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

/// Returns `(species_short, dino_id, fuel_item, aura_a, aura_b, sound_id, required_stamps)`.
fn totem_spec(
    id: &str,
) -> Option<(
    &'static str,
    &'static str,
    &'static str,
    &'static str,
    &'static str,
    &'static str,
    usize,
)> {
    match id {
        "ec_ad:lush_totem" => Some((
            "lushsaur",
            "ec_ad:lushsaur",
            "ec_ad:lush_core",
            "resistance",
            "regeneration",
            "ec_ad:mob.lushsaur.idle",
            3,
        )),
        "ec_ad:tropic_totem" => Some((
            "therimoss",
            "ec_ad:therimoss",
            "ec_ad:mossy_claw",
            "speed",
            "ec_ad:hunger_reduction",
            "ec_ad:mob.therimoss.idle",
            3,
        )),
        "ec_ad:burning_totem" => Some((
            "obsidiceratops",
            "ec_ad:obsidiceratops",
            "ec_ad:obsidian_horn",
            "fire_resistance",
            "strength",
            "ec_ad:mob.obsidiceratops.idle",
            3,
        )),
        "ec_ad:tidal_totem" => Some((
            "coralosaur",
            "ec_ad:coralosaur",
            "ec_ad:coral_rib",
            "water_breathing",
            "conduit_power",
            "ec_ad:mob.coralosaur.idle",
            3,
        )),
        "ec_ad:soaring_totem" => Some((
            "chorusoatl",
            "ec_ad:chorusoatl",
            "ec_ad:chorus_fossil",
            "slow_falling",
            "ec_ad:fall_negation",
            "ec_ad:mob.chorusoatl.idle",
            3,
        )),
        "ec_ad:echo_totem" => Some((
            "sculkraptor",
            "ec_ad:sculkraptor",
            "ec_ad:raptor_talon",
            "night_vision",
            "speed",
            "ec_ad:mob.sculkraptor.idle",
            3,
        )),
        "ec_ad:fearful_totem" => Some((
            "sculksaur",
            "ec_ad:sculksaur",
            "ec_ad:sculk_toxin",
            "strength",
            "resistance",
            "ec_ad:mob.sculksaur.idle",
            2,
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

fn archie_species_voice_key(species: &str) -> &'static str {
    match species {
        "therimoss" => "ec_ad:mob.archie.therimoss_1",
        "lushsaur" => "ec_ad:mob.archie.lushsaur_1",
        "obsidiceratops" => "ec_ad:mob.archie.obsidiceratops_1",
        "coralosaur" => "ec_ad:mob.archie.coralosaur_1",
        "chorusoatl" => "ec_ad:mob.archie.chorusoatl_1",
        "sculkraptor" => "ec_ad:mob.archie.sculk_raptor_1",
        _ => "ec_ad:mob.archie.sculksaur_1",
    }
}

fn archie_species_talk_key(species: &str) -> &'static str {
    match species {
        "therimoss" => "gui.ec_ad.archie.talk.therimoss_1",
        "lushsaur" => "gui.ec_ad.archie.talk.lushsaur_1",
        "obsidiceratops" => "gui.ec_ad.archie.talk.obsidiceratops_1",
        "coralosaur" => "gui.ec_ad.archie.talk.coralosaur_1",
        "chorusoatl" => "gui.ec_ad.archie.talk.chorusoatl_1",
        "sculkraptor" => "gui.ec_ad.archie.talk.sculk_raptor_1",
        _ => "gui.ec_ad.archie.talk.sculksaur_1",
    }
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

struct DinoEggBer {
    model: horizon_client_render::block_entity_render::AstemirBlockModel,
    sprite: &'static str,
    glow: Option<&'static str>,
}

impl horizon_client_render::block_entity_render::ModBlockEntityRenderer for DinoEggBer {
    fn render(
        &self,
        ctx: &mut horizon_client_render::block_entity_render::ModBerContext<'_, '_, '_>,
    ) {
        let t = ctx.scene.game_time as f32 + ctx.scene.partial;
        let wobble = (t * 0.12).sin() * 0.035;
        let _ = ctx.emit_astemir_model(
            &self.model,
            self.sprite,
            &|_name, pose| {
                pose[5] += wobble;
            },
            0xFFFF_FFFF,
            false,
            self.glow,
        );
    }
}

fn ensure_ec_ad_egg_renderers() {
    static INIT: std::sync::Once = std::sync::Once::new();
    INIT.call_once(|| {
        use horizon_client_render::block_entity_render::{
            AstemirBlockModel, ModBerMatcher, register_global_mod_renderer,
        };
        let specs: &[(&str, &[u8], &'static str, Option<&'static str>)] = &[
            (
                "ec_ad:therimoss_egg",
                include_bytes!(
                    "../../../../../horizon-mods/archies_dinosaurs/assets/ec_ad/models/block/egg_model/therimoss_egg.json"
                ),
                "ec_ad:block/egg_model/therimoss_egg_0",
                None,
            ),
            (
                "ec_ad:lushsaur_egg",
                include_bytes!(
                    "../../../../../horizon-mods/archies_dinosaurs/assets/ec_ad/models/block/egg_model/lushsaur_egg.json"
                ),
                "ec_ad:block/egg_model/lushsaur_egg_0",
                None,
            ),
            (
                "ec_ad:obsidiceratops_egg",
                include_bytes!(
                    "../../../../../horizon-mods/archies_dinosaurs/assets/ec_ad/models/block/egg_model/obsidiceratops_egg.json"
                ),
                "ec_ad:block/egg_model/obsidiceratops_egg_0",
                Some("ec_ad:block/egg_model/emissive"),
            ),
            (
                "ec_ad:sculkraptor_egg",
                include_bytes!(
                    "../../../../../horizon-mods/archies_dinosaurs/assets/ec_ad/models/block/egg_model/sculkraptor_egg.json"
                ),
                "ec_ad:block/egg_model/sculkraptor_egg_0",
                None,
            ),
            (
                "ec_ad:chorusoatl_egg",
                include_bytes!(
                    "../../../../../horizon-mods/archies_dinosaurs/assets/ec_ad/models/block/egg_model/chorusoatl_egg.json"
                ),
                "ec_ad:block/egg_model/chorusoatl_egg_0",
                None,
            ),
        ];
        for &(block_id, json_bytes, sprite, glow) in specs {
            if let Ok(model) = AstemirBlockModel::from_json(json_bytes) {
                register_global_mod_renderer(
                    ModBerMatcher::BlockId(block_id.to_owned()),
                    std::sync::Arc::new(DinoEggBer {
                        model,
                        sprite,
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
}

impl horizon_world::worldgen::structure::custom_processor::CustomStructureProcessor
    for EcAdStructureProcessor
{
    fn type_id(&self) -> &str {
        self.id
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
        let block_name = ctx
            .resources
            .registry
            .state(current.state)
            .map(|s| s.name.as_str())
            .unwrap_or("");
        match self.id {
            "ec_ad:bone_processor" => {
                // Vanilla `BoneProcessor`: replace occasional `minecraft:bone_block` with `ec_ad:raw_amber_block`.
                if block_name == "minecraft:bone_block"
                    && ctx.random.float() < 0.08
                    && let Some(amber) = ctx
                        .resources
                        .registry
                        .default_state("ec_ad:raw_amber_block")
                {
                    current.state = amber;
                }
                Ok(Some(current))
            }
            "ec_ad:coral_processor" => Ok(Some(current)),
            "ec_ad:crater_processor" => {
                if block_name == "minecraft:air" {
                    // Never carve weird rectangular air pockets underwater; keep water filled.
                    if ctx.world.water_at(position)?
                        && let Some(water) = ctx.resources.registry.default_state("minecraft:water")
                    {
                        current.state = water;
                    }
                    return Ok(Some(current));
                }
                // Avoid floating scorched dirt overhangs on steep slopes/cliffs.
                if matches!(
                    block_name,
                    "minecraft:coarse_dirt" | "minecraft:rooted_dirt"
                ) {
                    let here = ctx.world.block_state(position)?;
                    let below =
                        ctx.world
                            .block_state([position[0], position[1] - 1, position[2]])?;
                    if !ctx.world.can_occlude(here)? && !ctx.world.can_occlude(below)? {
                        return Ok(None);
                    }
                }
                // Always keep meteor core (`obsidian`, `amber_ore`, `raw_amber_block`) solid and intact.
                Ok(Some(current))
            }
            _ => Ok(Some(current)),
        }
    }
}

struct EcAdProcessorFactory(&'static str);

impl horizon_world::worldgen::structure::custom_processor::CustomProcessorFactory
    for EcAdProcessorFactory
{
    fn decode(
        &self,
        _value: &serde_json::Value,
        _resources: &horizon_world::worldgen::structure::StructureResources,
        _bindings: &horizon_world::worldgen::block_feature::FeatureBlockBindings<'_>,
    ) -> std::result::Result<
        std::sync::Arc<
            dyn horizon_world::worldgen::structure::custom_processor::CustomStructureProcessor,
        >,
        horizon_world::worldgen::DecodeError,
    > {
        Ok(std::sync::Arc::new(EcAdStructureProcessor { id: self.0 }))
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
    });
}

fn archie_merchant_offers() -> Vec<horizon_client::merchant::MerchantOffer> {
    use horizon_client::merchant::{ItemCost, MerchantOffer};
    let offer =
        |in_id: &str, in_n: u32, out_id: &str, out_n: u32, max_uses: i32, xp: i32| MerchantOffer {
            base_cost_a: ItemCost {
                stack: ItemStack::new(in_id, in_n),
            },
            cost_b: None,
            result: ItemStack::new(out_id, out_n),
            uses: 0,
            max_uses,
            reward_exp: xp > 0,
            special_price_diff: 0,
            demand: 0,
            price_multiplier: 0.05,
            xp,
        };
    vec![
        // Core Archie trades (from data/ec_ad/recipe/archie_trade/*.json)
        offer("minecraft:book", 1, "ec_ad:dinosaur_guidebook", 1, 1, 0),
        offer("ec_ad:amber", 1, "minecraft:emerald", 3, 16, 0),
        offer("minecraft:emerald", 4, "minecraft:compass", 1, 3, 5),
        offer("minecraft:emerald", 2, "minecraft:map", 1, 3, 5),
        offer("minecraft:emerald", 4, "minecraft:spyglass", 1, 3, 5),
        // Taming foods & utility trades
        offer("minecraft:emerald", 4, "minecraft:melon", 4, 12, 5),
        offer("minecraft:emerald", 4, "minecraft:glow_berries", 3, 12, 5),
        offer("minecraft:emerald", 4, "minecraft:magma_block", 3, 12, 5),
        offer("minecraft:emerald", 4, "ec_ad:coral_stew", 1, 12, 5),
        // Sell dino drops for emeralds
        offer("ec_ad:mossy_claw", 1, "minecraft:emerald", 8, 12, 5),
        offer("ec_ad:lush_core", 1, "minecraft:emerald", 10, 12, 5),
        offer("ec_ad:obsidian_horn", 1, "minecraft:emerald", 12, 12, 5),
        offer("ec_ad:coral_rib", 1, "minecraft:emerald", 12, 12, 5),
        offer("ec_ad:raptor_talon", 1, "minecraft:emerald", 6, 12, 5),
        offer("ec_ad:chorus_fossil", 1, "minecraft:emerald", 12, 12, 5),
        // Convert dino drops into biome resources
        offer("ec_ad:obsidian_horn", 1, "minecraft:obsidian", 4, 12, 5),
        offer("ec_ad:coral_rib", 1, "minecraft:tube_coral_block", 4, 12, 5),
        offer("ec_ad:raptor_talon", 1, "minecraft:echo_shard", 1, 12, 5),
        // Buy dino drops with emeralds
        offer("minecraft:emerald", 14, "ec_ad:mossy_claw", 1, 12, 5),
        offer("minecraft:emerald", 18, "ec_ad:lush_core", 1, 12, 5),
        offer("minecraft:emerald", 18, "ec_ad:obsidian_horn", 1, 12, 5),
        offer("minecraft:emerald", 18, "ec_ad:coral_rib", 1, 12, 5),
        offer("minecraft:emerald", 20, "ec_ad:chorus_fossil", 1, 12, 5),
        // Dino egg trades
        offer("minecraft:emerald", 32, "ec_ad:therimoss_egg", 1, 12, 5),
        offer("minecraft:emerald", 32, "ec_ad:lushsaur_egg", 1, 12, 5),
        offer(
            "minecraft:emerald",
            32,
            "ec_ad:obsidiceratops_egg",
            1,
            12,
            5,
        ),
        offer("minecraft:emerald", 32, "ec_ad:sculkraptor_egg", 1, 12, 5),
        offer("minecraft:emerald", 32, "ec_ad:chorusoatl_egg", 1, 12, 5),
        // Exchange spare eggs for dino drops
        offer("ec_ad:therimoss_egg", 1, "ec_ad:mossy_claw", 3, 12, 5),
        offer("ec_ad:lushsaur_egg", 1, "ec_ad:lush_core", 2, 12, 5),
        offer(
            "ec_ad:obsidiceratops_egg",
            1,
            "ec_ad:obsidian_horn",
            3,
            12,
            5,
        ),
        offer("ec_ad:sculkraptor_egg", 1, "ec_ad:raptor_talon", 3, 12, 5),
        offer("ec_ad:chorusoatl_egg", 1, "ec_ad:chorus_fossil", 3, 12, 5),
    ]
}

impl Game<'_> {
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

    fn ec_ad_acting_player_uuid(&self) -> Option<[i32; 4]> {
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

    fn send_or_open_scorching_horn(&mut self, state: ScorchingHornState) {
        if self.lan_acting.is_some() {
            let mut w = horizon_protocol::buf::Writer::new();
            w.u8(2);
            let count = state.pets.len().min(64);
            w.u16(count as u16);
            for pet in state.pets.iter().take(count) {
                w.u32(pet.mob_id);
                w.string(&pet.species);
                w.f32(pet.health);
                w.f32(pet.max_health);
                w.i32(pet.distance);
                w.string(pet.dim_label.unwrap_or(""));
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
                let mut pets = Vec::with_capacity(usize::from(count).min(64));
                for _ in 0..usize::from(count).min(64) {
                    let (
                        Ok(mob_id),
                        Ok(species),
                        Ok(health),
                        Ok(max_health),
                        Ok(distance),
                        Ok(dim_str),
                    ) = (
                        r.u32(),
                        r.string(128),
                        r.f32(),
                        r.f32(),
                        r.i32(),
                        r.string(64),
                    )
                    else {
                        break;
                    };
                    pets.push(ScorchingHornPet {
                        mob_id,
                        species,
                        health,
                        max_health,
                        distance,
                        dim_label: ec_ad_dim_from_label(&dim_str),
                    });
                }
                self.open_scorching_horn_screen(ScorchingHornState { pets });
            }
            _ => {}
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
        if let Some((_sp, _dino, _fuel, _a, _b, sound_id, _req)) = totem_spec(&bname) {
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
                self.archies_dinosaurs.waxed_eggs.remove(&bpos);
                let item = ItemStack::new(bname.as_str(), 1);
                let at = [
                    bpos[0] as f64 + 0.5,
                    bpos[1] as f64 + 0.4,
                    bpos[2] as f64 + 0.5,
                ];
                if let Some(rest) = self.add_stack_to_inventory(item) {
                    self.spawn_item(rest, at, [0.0, 0.2, 0.0], 10);
                }
                self.emit_sound("minecraft:entity.item.pickup", at, 0.7, 1.1);
                self.swing_arm();
                return true;
            }
        }
        false
    }

    /// Teleports a single tamed `ec_ad` pet (or all owned `ec_ad` pets when `target_id` is `None`),
    /// supporting cross-dimension summoning from `known_pets` (Overworld / Nether / End).
    pub(crate) fn scorching_horn_teleport(&mut self, target_id: Option<u32>) {
        let Some(p) = self.player.as_ref() else {
            return;
        };
        let ppos = p.position;
        let pat = [ppos.x, ppos.y + 1.0, ppos.z];
        self.add_cooldown("ec_ad:scorching_horn".into(), 100);
        self.emit_sound("ec_ad:item.scorching_horn", pat, 3.0, 1.0);
        self.swing_arm();
        self.award_stat("used", "ec_ad:scorching_horn", 1);

        if self.remote.is_none() {
            let owner = self.ec_ad_acting_player_uuid();
            let mut summoned: Vec<[f64; 3]> = Vec::new();
            let mut last_name: Option<String> = None;
            // 1. Teleport matching live pets in the current dimension.
            for m in &mut self.mobs {
                if m.kind.id.starts_with("ec_ad:")
                    && m.kind.id != "ec_ad:sculkraptor_nest"
                    && m.alive()
                    && !m.removed
                    && m.extra.tame
                    && m.extra.owner == owner
                    && target_id.is_none_or(|id| m.id == id)
                {
                    let idx = summoned.len() as f64;
                    let angle = idx * 1.25;
                    m.position = Vec3::new(
                        ppos.x + angle.cos() * 1.6,
                        ppos.y,
                        ppos.z + angle.sin() * 1.6,
                    );
                    m.extra.sitting = false;
                    m.extra.sitting_pose = false;
                    last_name = Some(m.kind.id.trim_start_matches("ec_ad:").replace('_', " "));
                    summoned.push([m.position.x, m.position.y + 0.8, m.position.z]);
                }
            }
            // 2. Cross-dimension transfer for matching pets recorded in another dimension.
            let cur_dim = self.dim;
            let remote_keys: Vec<(Dim, u32)> = self
                .archies_dinosaurs
                .known_pets
                .iter()
                .filter(|&(&(d, id), _)| d != cur_dim && target_id.is_none_or(|want| id == want))
                .map(|(&k, _)| k)
                .collect();
            for key in remote_keys {
                if let Some(pet) = self.archies_dinosaurs.known_pets.remove(&key) {
                    let idx = summoned.len() as f64;
                    let angle = idx * 1.25;
                    let spawn_pos = Vec3::new(
                        ppos.x + angle.cos() * 1.8,
                        ppos.y + 0.05,
                        ppos.z + angle.sin() * 1.8,
                    );
                    if self.spawn_alexs_mob_at(&pet.species, spawn_pos, pet.is_baby)
                        && let Some(m) = self.mobs.last_mut()
                    {
                        m.extra.tame = true;
                        m.extra.owner = owner;
                        m.extra.sitting = false;
                        m.extra.sitting_pose = false;
                        m.extra.ints[2] = pet.claw_tier;
                        m.extra.age = pet.age;
                        m.health = pet.health.clamp(1.0, m.kind.max_health);
                        let new_id = m.id;
                        self.archies_dinosaurs.pending_dim_removals.insert(key);
                        self.archies_dinosaurs.known_pets.insert(
                            (cur_dim, new_id),
                            CrossDimPet {
                                mob_id: new_id,
                                ..pet.clone()
                            },
                        );
                        last_name =
                            Some(pet.species.trim_start_matches("ec_ad:").replace('_', " "));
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
            // Wax a placed Dino Egg with Honeycomb (`DinoEggBlock.useItemOn`).
            if is_ec_ad_egg_block(&block_name) && &*stack.item == "minecraft:honeycomb" {
                if self.remote.is_some() {
                    return Ok(true);
                }
                if self.archies_dinosaurs.waxed_eggs.insert(hit.pos) {
                    if !self.creative {
                        self.consume_held();
                    }
                    let at = [
                        hit.pos[0] as f64 + 0.5,
                        hit.pos[1] as f64 + 0.5,
                        hit.pos[2] as f64 + 0.5,
                    ];
                    self.emit_sound("minecraft:item.honeycomb.wax_on", at, 1.0, 1.0);
                    self.spawn_mob_particles(ParticleType::HappyVillager, at, 0.4, 8);
                    self.swing_arm();
                    return Ok(true);
                }
            }
            if let Some((_species, dino_id, fuel_item, aura_a, aura_b, sound_id, _req)) =
                totem_spec(&block_name)
                && &*stack.item == fuel_item
            {
                if self.remote.is_some() {
                    return Ok(true);
                }
                if !self.creative {
                    self.consume_held();
                }
                let at = [
                    hit.pos[0] as f64 + 0.5,
                    hit.pos[1] as f64 + 1.0,
                    hit.pos[2] as f64 + 0.5,
                ];
                // Flip blockstate `powered=true` (emits light level 5, matching `TotemBlock.java`).
                if let Some(powered_state) =
                    self.ec_ad_block_with_property(cur_state, "powered", "true")
                    && powered_state != cur_state
                {
                    self.with_level(|b, level, ticks| {
                        b.set_block(
                            level,
                            ticks,
                            BlockPos::new(hit.pos[0], hit.pos[1], hit.pos[2]),
                            powered_state,
                            276,
                        );
                    });
                }
                self.archies_dinosaurs
                    .active_totems
                    .insert(hit.pos, (block_name.clone(), 4800));
                self.potions.effects.add(EffectInstance {
                    ambient: true,
                    ..EffectInstance::new(aura_a, 300, 0)
                });
                self.potions.effects.add(EffectInstance {
                    ambient: true,
                    ..EffectInstance::new(aura_b, 300, 0)
                });
                self.emit_sound(sound_id, at, 1.3, 1.0);
                self.emit_sound("minecraft:block.beacon.activate", at, 1.0, 1.15);
                self.spawn_mob_particles(ParticleType::HappyVillager, at, 0.8, 12);
                self.spawn_mob_particles(ParticleType::Enchant, at, 1.0, 18);
                // Attract & highlight nearby dinosaurs of this Totem's species.
                if self.remote.is_none() {
                    let tpos = Vec3::new(at[0], at[1], at[2]);
                    for m in &mut self.mobs {
                        if m.kind.id == dino_id
                            && m.alive()
                            && !m.removed
                            && m.position.distance_squared(tpos) <= 4096.0
                        {
                            m.add_effect("glowing", 240, 0);
                            let dx = tpos.x - m.position.x;
                            let dz = tpos.z - m.position.z;
                            let d = (dx * dx + dz * dz).sqrt().max(1.0);
                            m.velocity.x += (dx / d) * 0.25;
                            m.velocity.z += (dz / d) * 0.25;
                        }
                    }
                }
                self.swing_arm();
                return Ok(true);
            }
        }

        // 2. Totem placement stamp check (`TotemItem`): require all species stamps in survival.
        if block_hit.is_some()
            && !self.creative
            && let Some((species, _dino_id, _fuel, _a, _b, _snd, req)) = totem_spec(&stack.item)
            && self.ec_ad_species_stamp_count(species) < req
        {
            self.send_overlay_message(horizon_client::text::Text::tr(
                "message.ec_ad.totem.cant_place",
                &[&req],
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
            if self.remote.is_some() {
                // Let the Integrated/Dedicated Server build the authoritative cross-dim pet list
                // and open `ScorchingHornScreen` via `ec_ad:ui`.
                return Ok(false);
            }
            if self.cooldowns.is_on_cooldown("ec_ad:scorching_horn") {
                return Ok(true);
            }
            let Some(p) = self.player.as_ref() else {
                return Ok(false);
            };
            let ppos = p.position;
            let owner = self.ec_ad_acting_player_uuid();
            let mut pets: Vec<ScorchingHornPet> = Vec::new();
            for m in &self.mobs {
                if m.kind.id.starts_with("ec_ad:")
                    && m.kind.id != "ec_ad:sculkraptor_nest"
                    && m.alive()
                    && !m.removed
                    && m.extra.tame
                    && m.extra.owner == owner
                {
                    let dist = m.position.distance_squared(ppos).sqrt().round() as i32;
                    pets.push(ScorchingHornPet {
                        mob_id: m.id,
                        species: m.kind.id.clone(),
                        health: m.health,
                        max_health: m.kind.max_health,
                        distance: dist,
                        dim_label: None,
                    });
                }
            }
            // Include owned tamed pets recorded in other dimensions (`ADPetData` cross-dim list).
            for (&(d, _), pet) in &self.archies_dinosaurs.known_pets {
                if d != self.dim {
                    pets.push(ScorchingHornPet {
                        mob_id: pet.mob_id,
                        species: pet.species.clone(),
                        health: pet.health,
                        max_health: pet.max_health,
                        distance: 0,
                        dim_label: Some(ec_ad_dim_label(d)),
                    });
                }
            }
            if pets.is_empty() {
                self.scorching_horn_teleport(None);
            } else {
                self.send_or_open_scorching_horn(ScorchingHornState { pets });
                self.swing_arm();
            }
            return Ok(true);
        }

        // RaptorTalonItem.useOn: rally owned tamed Sculkraptors to the clicked block (`WALK_COMMAND`, 600t CD).
        if &*stack.item == "ec_ad:raptor_talon"
            && let Some(hit) = block_hit
        {
            if self.cooldowns.is_on_cooldown("ec_ad:raptor_talon") {
                return Ok(true);
            }
            let target = Vec3::new(
                hit.pos[0] as f64 + 0.5,
                hit.pos[1] as f64 + 1.0,
                hit.pos[2] as f64 + 0.5,
            );
            let at = [target.x, target.y, target.z];
            self.add_cooldown("ec_ad:raptor_talon".into(), 600);
            self.emit_sound("ec_ad:mob.sculkraptor.tendril_clicks", at, 1.3, 1.15);
            self.spawn_mob_particles(ParticleType::SculkSoul, at, 0.5, 8);
            self.swing_arm();
            self.award_stat("used", "ec_ad:raptor_talon", 1);
            if self.remote.is_none() {
                let owner = self
                    .collect_live_players()
                    .first()
                    .map(|lp| lp.uuid)
                    .or(self.level.player_uuid);
                for m in &mut self.mobs {
                    if m.kind.id == "ec_ad:sculkraptor"
                        && m.alive()
                        && !m.removed
                        && m.extra.tame
                        && m.extra.owner == owner
                    {
                        m.extra.sitting = false;
                        m.extra.sitting_pose = false;
                        let dx = target.x - m.position.x;
                        let dz = target.z - m.position.z;
                        let d = (dx * dx + dz * dz).sqrt().max(1e-4);
                        if d <= 64.0 {
                            m.velocity.x += (dx / d) * 0.45;
                            m.velocity.z += (dz / d) * 0.45;
                            m.yaw = (-dx).atan2(dz).to_degrees() as f32;
                            m.body_yaw = m.yaw;
                            m.head_yaw = m.yaw;
                        }
                    }
                }
            }
            return Ok(true);
        }

        if &*stack.item == "ec_ad:obsidian_horn" {
            if self.cooldowns.is_on_cooldown("ec_ad:obsidian_horn") {
                return Ok(true);
            }
            let Some(p) = self.player.as_ref() else {
                return Ok(false);
            };
            let ppos = p.position;
            let pat = [ppos.x, ppos.y + 1.0, ppos.z];
            self.add_cooldown("ec_ad:obsidian_horn".into(), 140);
            self.emit_sound("minecraft:item.goat_horn.sound.0", pat, 3.0, 0.75);
            self.swing_arm();
            self.award_stat("used", "ec_ad:obsidian_horn", 1);
            // ObsidiceratopsHornItem: grants Speed + Strength to player & nearby allies/dinos within 10 blocks.
            self.potions
                .effects
                .add(EffectInstance::new("speed", 160, 1));
            self.potions
                .effects
                .add(EffectInstance::new("strength", 160, 0));

            if self.remote.is_none() {
                let mut buffed: Vec<[f64; 3]> = Vec::new();
                let mut stunned: Vec<[f64; 3]> = Vec::new();
                for m in &mut self.mobs {
                    if !m.alive() || m.removed {
                        continue;
                    }
                    let d2 = m.position.distance_squared(ppos);
                    // Guidebook parity: blowing an Obsidian Horn near a wild/hostile Obsidiceratops stuns it!
                    if m.kind.id == "ec_ad:obsidiceratops" && !m.extra.tame && d2 <= 256.0 {
                        m.add_effect("ec_ad:dazed", 120, 0);
                        m.add_effect("slowness", 120, 3);
                        m.ai.target = None;
                        m.nav_stop();
                        m.velocity.x *= 0.1;
                        m.velocity.z *= 0.1;
                        stunned.push([m.position.x, m.position.y + 1.6, m.position.z]);
                    } else if (m.kind.id == "ec_ad:obsidiceratops" || m.extra.tame) && d2 <= 100.0 {
                        m.add_effect("speed", 160, 1);
                        m.add_effect("strength", 160, 0);
                        if m.kind.id == "ec_ad:obsidiceratops" {
                            m.health = (m.health + 10.0).min(m.kind.max_health);
                            m.extra.ints[1] = 160;
                        }
                        buffed.push([m.position.x, m.position.y + 1.4, m.position.z]);
                    }
                }
                for at in buffed {
                    self.spawn_mob_particles(ParticleType::Flame, at, 0.6, 8);
                }
                for at in stunned {
                    self.emit_sound("ec_ad:mob.obsidiceratops.hurt", at, 1.1, 0.8);
                    self.spawn_mob_particles(ParticleType::Crit, at, 0.8, 12);
                }
            }
            return Ok(true);
        }

        if &*stack.item == "ec_ad:chorus_scythe" {
            if self.cooldowns.is_on_cooldown("ec_ad:chorus_scythe") {
                return Ok(true);
            }
            let Some(p) = self.player.as_ref() else {
                return Ok(false);
            };
            let ppos = p.position;
            let r = p.yaw.to_radians();
            let look = (-f64::from(r.sin()), f64::from(r.cos()));
            let pat = [ppos.x, ppos.y + 1.0, ppos.z];
            self.add_cooldown("ec_ad:chorus_scythe".into(), 400);
            self.emit_sound("ec_ad:item.chorus_scythe.spin", pat, 3.0, 1.0);
            self.spawn_mob_particles(ParticleType::SweepAttack, pat, 2.5, 16);
            self.swing_arm();
            self.award_stat("used", "ec_ad:chorus_scythe", 1);

            if self.remote.is_none() {
                let owner = self
                    .collect_live_players()
                    .first()
                    .map(|lp| lp.uuid)
                    .or(self.level.player_uuid);
                let mut targets: Vec<(u32, f64, f64)> = Vec::new();
                for m in &self.mobs {
                    if !m.alive() || m.removed {
                        continue;
                    }
                    if m.extra.tame && m.extra.owner.is_some() && m.extra.owner == owner {
                        continue;
                    }
                    let dx = m.position.x - ppos.x;
                    let dy = m.position.y - ppos.y;
                    let dz = m.position.z - ppos.z;
                    if dx * dx + dy * dy + dz * dz <= 36.0 {
                        let horiz = (dx * dx + dz * dz).sqrt();
                        let (nx, nz) = if horiz > 1e-4 {
                            (dx / horiz, dz / horiz)
                        } else {
                            look
                        };
                        targets.push((m.id, nx, nz));
                    }
                }
                for (tid, nx, nz) in targets {
                    let hit = self.mob_hits_mob(
                        tid,
                        15.0,
                        Damage {
                            kind: DamageKind::MaceSmash,
                            attacker: Some(Who::Player),
                            from: Some([ppos.x, ppos.y, ppos.z]),
                            attacker_species: None,
                        },
                    );
                    if hit && let Some(t) = self.mobs.iter_mut().find(|m| m.id == tid) {
                        t.velocity.x += nx * 3.2;
                        t.velocity.y += 1.35;
                        t.velocity.z += nz * 3.2;
                    }
                }
            }
            return Ok(true);
        }

        if &*stack.item == "ec_ad:lush_mace" {
            if self.cooldowns.is_on_cooldown("ec_ad:lush_mace") {
                return Ok(true);
            }
            let Some(p) = self.player.as_ref() else {
                return Ok(false);
            };
            let ppos = p.position;
            let r = p.yaw.to_radians();
            let look = (-f64::from(r.sin()), f64::from(r.cos()));
            let pat = [ppos.x, ppos.y + 1.0, ppos.z];
            self.add_cooldown("ec_ad:lush_mace".into(), 600);
            self.emit_sound("ec_ad:item.lushsaur_mace.spin", pat, 3.0, 1.0);
            self.spawn_mob_particles(ParticleType::SweepAttack, pat, 1.8, 12);
            self.swing_arm();
            self.award_stat("used", "ec_ad:lush_mace", 1);

            if self.remote.is_none() {
                let owner = self
                    .collect_live_players()
                    .first()
                    .map(|lp| lp.uuid)
                    .or(self.level.player_uuid);
                let mut targets: Vec<(u32, f64, f64)> = Vec::new();
                for m in &self.mobs {
                    if !m.alive() || m.removed {
                        continue;
                    }
                    if m.extra.tame && m.extra.owner.is_some() && m.extra.owner == owner {
                        continue;
                    }
                    let dx = m.position.x - ppos.x;
                    let dy = m.position.y - ppos.y;
                    let dz = m.position.z - ppos.z;
                    if dx * dx + dy * dy + dz * dz <= 9.0 {
                        let horiz = (dx * dx + dz * dz).sqrt();
                        let (nx, nz) = if horiz > 1e-4 {
                            (dx / horiz, dz / horiz)
                        } else {
                            look
                        };
                        targets.push((m.id, nx, nz));
                    }
                }
                for (tid, nx, nz) in targets {
                    let hit = self.mob_hits_mob(
                        tid,
                        15.0,
                        Damage {
                            kind: DamageKind::MaceSmash,
                            attacker: Some(Who::Player),
                            from: Some([ppos.x, ppos.y, ppos.z]),
                            attacker_species: None,
                        },
                    );
                    if hit && let Some(t) = self.mobs.iter_mut().find(|m| m.id == tid) {
                        t.velocity.x += nx * 1.6;
                        t.velocity.y += 0.45;
                        t.velocity.z += nz * 1.6;
                    }
                }
            }
            return Ok(true);
        }

        let (entity_id, spawn_sound, is_egg) = match &*stack.item {
            "ec_ad:lushsaur_spawn_egg" => ("ec_ad:lushsaur", "ec_ad:mob.lushsaur.idle", false),
            "ec_ad:therimoss_spawn_egg" => ("ec_ad:therimoss", "ec_ad:mob.therimoss.idle", false),
            "ec_ad:obsidiceratops_spawn_egg" => (
                "ec_ad:obsidiceratops",
                "ec_ad:mob.obsidiceratops.idle",
                false,
            ),
            "ec_ad:sculkraptor_spawn_egg" => {
                ("ec_ad:sculkraptor", "ec_ad:mob.sculkraptor.idle", false)
            }
            "ec_ad:sculksaur_spawn_egg" => ("ec_ad:sculksaur", "ec_ad:mob.sculksaur.spawn", false),
            "ec_ad:coralosaur_spawn_egg" => {
                ("ec_ad:coralosaur", "ec_ad:mob.coralosaur.idle", false)
            }
            "ec_ad:chorusoatl_spawn_egg" => {
                ("ec_ad:chorusoatl", "ec_ad:mob.chorusoatl.idle", false)
            }
            "ec_ad:lushsaur_egg" if self.keys.held(Mapping::Sneak) => {
                ("ec_ad:lushsaur", "ec_ad:mob.dino.egg.hatches", true)
            }
            "ec_ad:therimoss_egg" if self.keys.held(Mapping::Sneak) => {
                ("ec_ad:therimoss", "ec_ad:mob.dino.egg.hatches", true)
            }
            "ec_ad:obsidiceratops_egg" if self.keys.held(Mapping::Sneak) => {
                ("ec_ad:obsidiceratops", "ec_ad:mob.dino.egg.hatches", true)
            }
            "ec_ad:sculkraptor_egg" if self.keys.held(Mapping::Sneak) => {
                ("ec_ad:sculkraptor", "ec_ad:mob.dino.egg.hatches", true)
            }
            "ec_ad:chorusoatl_egg" if self.keys.held(Mapping::Sneak) => {
                ("ec_ad:chorusoatl", "ec_ad:mob.dino.egg.hatches", true)
            }
            _ => {
                // Check right-clicking placed Totem blocks for passive blessing!
                if let Some(hit) = block_hit {
                    let bpos = hit.pos;
                    let bname = self
                        .res
                        .facts()
                        .get(self.world.block(bpos[0], bpos[1], bpos[2]))
                        .name
                        .clone();
                    let effect = match &*bname {
                        "ec_ad:lush_totem" => Some("regeneration"),
                        "ec_ad:tropic_totem" => Some("speed"),
                        "ec_ad:burning_totem" => Some("fire_resistance"),
                        "ec_ad:echo_totem" => Some("night_vision"),
                        "ec_ad:fearful_totem" => Some("strength"),
                        "ec_ad:tidal_totem" => Some("water_breathing"),
                        "ec_ad:soaring_totem" => Some("slow_falling"),
                        _ => None,
                    };
                    if let Some(eff) = effect {
                        self.potions.effects.add(EffectInstance::new(eff, 1200, 0));
                        let at = [
                            bpos[0] as f64 + 0.5,
                            bpos[1] as f64 + 1.0,
                            bpos[2] as f64 + 0.5,
                        ];
                        self.emit_sound("minecraft:block.amethyst_block.chime", at, 1.0, 1.0);
                        self.spawn_mob_particles(ParticleType::HappyVillager, at, 0.5, 8);
                        self.swing_arm();
                        return Ok(true);
                    }
                }
                return Ok(false);
            }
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
        if self.spawn_alexs_mob_at(entity_id, pos, is_egg) {
            if is_egg {
                let owner = self
                    .collect_live_players()
                    .first()
                    .map(|lp| lp.uuid)
                    .or(self.level.player_uuid);
                if let Some(baby) = self.mobs.last_mut() {
                    baby.extra.tame = true;
                    baby.extra.owner = owner;
                }
                self.spawn_mob_particles(
                    ParticleType::HappyVillager,
                    [pos.x, pos.y + 0.6, pos.z],
                    0.5,
                    8,
                );
            }
            self.emit_sound(spawn_sound, [pos.x, pos.y, pos.z], 0.9, 1.0);
            self.consume_held();
            self.swing_arm();
        }
        Ok(true)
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

        // ec_ad:sculksaur boss: pop DATA_WARTS (max 3) to harvest sculk_toxin & enrage Sculksaur.
        if kind_id == "ec_ad:sculksaur" {
            if self.mobs[idx].extra.ints[2] < 3 {
                self.mobs[idx].extra.ints[2] += 1;
                let count = 1 + self.world.random.next_int_bound(2).unwrap_or(0) as u32;
                self.spawn_item(
                    ItemStack::new("ec_ad:sculk_toxin", count),
                    at,
                    [0.0, 0.25, 0.0],
                    10,
                );
                self.emit_sound("ec_ad:mob.sculksaur.wart_pop", at, 1.4, 1.0);
                self.spawn_mob_particles(ParticleType::SculkSoul, at, 0.8, 10);
                if held_item == "minecraft:shears" && !self.creative {
                    self.damage_held(1);
                }
                let _ = self.mob_hits_mob(
                    mob_id,
                    4.0,
                    Damage {
                        kind: DamageKind::MobAttack,
                        attacker: Some(Who::Player),
                        from: self
                            .player
                            .as_ref()
                            .map(|p| [p.position.x, p.position.y, p.position.z]),
                        attacker_species: None,
                    },
                );
                if !self.creative
                    && let Some(m) = self.mobs.iter_mut().find(|m| m.id == mob_id && m.alive())
                {
                    m.ai.target = Some(Who::Player);
                }
                self.swing_arm();
                return Ok(true);
            }
            return Ok(false);
        }

        // ec_ad:archie NPC: interactive ArchieDialogScreen (Info / Trade / Follow) + Shift+Right-click quick follow/stop.
        if kind_id == "ec_ad:archie" {
            self.grant_ec_ad_advancement("ec_ad:root");
            let owner = self
                .collect_live_players()
                .first()
                .map(|p| p.uuid)
                .or(self.level.player_uuid)
                .unwrap_or([0, 0, 0, 1]);
            let was_tame = self.mobs[idx].extra.tame;
            self.mobs[idx].extra.tame = true;
            self.mobs[idx].extra.owner = Some(owner);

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

            let following = !self.mobs[idx].extra.sitting;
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

        // ec_ad:sculkraptor_nest: harvest Sculkraptor Egg & alert nearby Sculkraptors.
        if kind_id == "ec_ad:sculkraptor_nest" {
            if self.mobs[idx].extra.ints[0] == 0 {
                self.mobs[idx].extra.ints[0] = 1;
                let egg = ItemStack::new("ec_ad:sculkraptor_egg", 1);
                if let Some(rest) = self.add_stack_to_inventory(egg) {
                    self.spawn_item(rest, at, [0.0, 0.25, 0.0], 10);
                }
                self.emit_sound("ec_ad:mob.sculkraptor.nest.egg", at, 1.0, 1.0);
                self.spawn_mob_particles(ParticleType::SculkSoul, at, 0.5, 6);
                let nest_pos = self.mobs[idx].position;
                for m in &mut self.mobs {
                    if m.kind.id == "ec_ad:sculkraptor"
                        && m.alive()
                        && !m.extra.tame
                        && m.position.distance_squared(nest_pos) <= 400.0
                    {
                        m.ai.target = Some(Who::Player);
                    }
                }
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
                    let owner = self
                        .collect_live_players()
                        .first()
                        .map(|p| p.uuid)
                        .or(self.level.player_uuid)
                        .unwrap_or([0, 0, 0, 1]);
                    self.consume_held();
                    if self.world.random.next_int_bound(3).unwrap_or(0) == 0 {
                        self.mobs[idx].extra.tame = true;
                        self.mobs[idx].extra.owner = Some(owner);
                        self.mobs[idx].extra.sitting = false;
                        self.mobs[idx].extra.sitting_pose = false;
                        self.spawn_mob_particles(ParticleType::Heart, at, 0.7, 7);
                        self.emit_sound("ec_ad:mob.lushsaur.idle", at, 1.0, 1.15);
                    } else {
                        self.spawn_mob_particles(ParticleType::Smoke, at, 0.5, 5);
                    }
                    self.swing_arm();
                    return Ok(true);
                }

                let max_hp = self.mobs[idx].kind.max_health;
                if self.mobs[idx].health < max_hp {
                    self.mobs[idx].health = (self.mobs[idx].health + 6.0).min(max_hp);
                    self.mobs[idx].extra.ints[1] = 1200;
                    self.consume_held();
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
                    self.consume_held();
                    self.spawn_mob_particles(ParticleType::Heart, at, 0.7, 7);
                    self.emit_sound("ec_ad:mob.lushsaur.eat", at, 0.9, 1.0);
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
                        self.mobs[idx].extra.ints[2] = tier;
                        if !self.creative {
                            self.consume_held();
                        }
                        self.emit_sound("minecraft:item.armor.equip_iron", at, 0.9, 1.0);
                        self.spawn_mob_particles(ParticleType::Crit, at, 0.6, 8);
                        self.swing_arm();
                        return Ok(true);
                    }
                }
                if sneaking || self.mobs[idx].is_baby() {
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
                    self.mobs[idx].extra.sitting = false;
                    self.mobs[idx].extra.sitting_pose = false;
                    self.start_riding(mob_id);
                }
                self.swing_arm();
                return Ok(true);
            }
            return Ok(false);
        }

        if kind_id == "ec_ad:therimoss" {
            if is_therimoss_food(&held_item) {
                if !self.mobs[idx].extra.tame {
                    let owner = self
                        .collect_live_players()
                        .first()
                        .map(|p| p.uuid)
                        .or(self.level.player_uuid)
                        .unwrap_or([0, 0, 0, 1]);
                    self.consume_held();
                    if self.world.random.next_int_bound(3).unwrap_or(0) == 0 {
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

                let max_hp = self.mobs[idx].kind.max_health;
                if self.mobs[idx].health < max_hp {
                    self.mobs[idx].health = (self.mobs[idx].health + 6.0).min(max_hp);
                    self.consume_held();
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
                    self.consume_held();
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
                        self.mobs[idx].extra.ints[2] = tier;
                        let claw_stack = self.held().cloned().map(|mut s| {
                            s.count = 1;
                            s
                        });
                        self.mobs[idx].extra.set_body_stack(claw_stack);
                        if !self.creative {
                            self.consume_held();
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
                    self.mobs[idx].extra.sitting = false;
                    self.mobs[idx].extra.sitting_pose = false;
                    self.start_riding(mob_id);
                }
                self.swing_arm();
                return Ok(true);
            }
            return Ok(false);
        }

        if kind_id == "ec_ad:sculkraptor" {
            let is_food = matches!(
                held_item.as_str(),
                "minecraft:echo_shard" | "minecraft:sculk_vein" | "minecraft:rotten_flesh"
            );
            if is_food {
                if !self.mobs[idx].extra.tame {
                    let owner = self
                        .collect_live_players()
                        .first()
                        .map(|p| p.uuid)
                        .or(self.level.player_uuid)
                        .unwrap_or([0, 0, 0, 1]);
                    self.consume_held();
                    if self.world.random.next_int_bound(3).unwrap_or(0) == 0 {
                        self.mobs[idx].extra.tame = true;
                        self.mobs[idx].extra.owner = Some(owner);
                        self.mobs[idx].extra.sitting = false;
                        self.mobs[idx].extra.sitting_pose = false;
                        self.spawn_mob_particles(ParticleType::Heart, at, 0.6, 7);
                        self.emit_sound("ec_ad:mob.sculkraptor.idle", at, 1.0, 1.2);
                    } else {
                        self.spawn_mob_particles(ParticleType::Smoke, at, 0.5, 5);
                        self.emit_sound("ec_ad:mob.sculkraptor.sniff", at, 0.9, 1.0);
                    }
                    self.swing_arm();
                    return Ok(true);
                }

                let max_hp = self.mobs[idx].kind.max_health;
                if self.mobs[idx].health < max_hp {
                    self.mobs[idx].health = (self.mobs[idx].health + 6.0).min(max_hp);
                    self.consume_held();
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
                    self.consume_held();
                    self.spawn_mob_particles(ParticleType::Heart, at, 0.6, 7);
                    self.swing_arm();
                    return Ok(true);
                }
            }

            if self.mobs[idx].extra.tame {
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
            return Ok(false);
        }

        if kind_id == "ec_ad:chorusoatl" {
            if held_item == "minecraft:chorus_fruit" {
                if !self.mobs[idx].extra.tame {
                    let owner = self
                        .collect_live_players()
                        .first()
                        .map(|p| p.uuid)
                        .or(self.level.player_uuid)
                        .unwrap_or([0, 0, 0, 1]);
                    self.consume_held();
                    if self.world.random.next_int_bound(3).unwrap_or(0) == 0 {
                        self.mobs[idx].extra.tame = true;
                        self.mobs[idx].extra.owner = Some(owner);
                        self.mobs[idx].extra.sitting = false;
                        self.mobs[idx].extra.sitting_pose = false;
                        self.spawn_mob_particles(ParticleType::Heart, at, 0.7, 7);
                        self.emit_sound("ec_ad:mob.chorusoatl.tame", at, 1.0, 1.0);
                    } else {
                        self.spawn_mob_particles(ParticleType::Smoke, at, 0.5, 5);
                        self.emit_sound("ec_ad:mob.chorusoatl.idle", at, 0.9, 1.0);
                    }
                    self.swing_arm();
                    return Ok(true);
                }

                let max_hp = self.mobs[idx].kind.max_health;
                if self.mobs[idx].health < max_hp {
                    self.mobs[idx].health = (self.mobs[idx].health + 10.0).min(max_hp);
                    self.consume_held();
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
                    self.consume_held();
                    self.spawn_mob_particles(ParticleType::Heart, at, 0.7, 7);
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
                        self.mobs[idx].extra.ints[2] = tier;
                        if !self.creative {
                            self.consume_held();
                        }
                        self.emit_sound("minecraft:item.armor.equip_iron", at, 0.9, 1.0);
                        self.spawn_mob_particles(ParticleType::Crit, at, 0.6, 8);
                        self.swing_arm();
                        return Ok(true);
                    }
                }
                if sneaking || self.mobs[idx].is_baby() {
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
                    self.mobs[idx].extra.sitting = false;
                    self.mobs[idx].extra.sitting_pose = false;
                    self.start_riding(mob_id);
                }
                self.swing_arm();
                return Ok(true);
            }
            return Ok(false);
        }

        if kind_id == "ec_ad:coralosaur" {
            if held_item == "ec_ad:coral_stew" {
                let mut fed = false;
                if !self.mobs[idx].extra.tame {
                    let owner = self
                        .collect_live_players()
                        .first()
                        .map(|p| p.uuid)
                        .or(self.level.player_uuid)
                        .unwrap_or([0, 0, 0, 1]);
                    if self.world.random.next_int_bound(3).unwrap_or(0) == 0 {
                        self.mobs[idx].extra.tame = true;
                        self.mobs[idx].extra.owner = Some(owner);
                        self.mobs[idx].extra.sitting = false;
                        self.mobs[idx].extra.sitting_pose = false;
                        self.spawn_mob_particles(ParticleType::Heart, at, 0.8, 7);
                        self.emit_sound("ec_ad:mob.coralosaur.wake", at, 1.0, 1.1);
                    } else {
                        self.spawn_mob_particles(ParticleType::Smoke, at, 0.6, 5);
                        self.emit_sound("ec_ad:mob.coralosaur.idle", at, 0.9, 1.0);
                    }
                    fed = true;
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
                        *self.held_mut() = Some(ItemStack::new("minecraft:bowl", 1));
                    }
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
                        self.mobs[idx].extra.ints[2] = tier;
                        if !self.creative {
                            self.consume_held();
                        }
                        self.emit_sound("minecraft:item.armor.equip_iron", at, 0.9, 1.0);
                        self.spawn_mob_particles(ParticleType::Crit, at, 0.6, 8);
                        self.swing_arm();
                        return Ok(true);
                    }
                }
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
                    self.mobs[idx].extra.sitting = false;
                    self.mobs[idx].extra.sitting_pose = false;
                    self.start_riding(mob_id);
                }
                self.swing_arm();
                return Ok(true);
            }
            return Ok(false);
        }

        // ec_ad:obsidiceratops interaction:
        // 1. Lava bucket feeds & heals + speed boost, returning empty bucket and refilling glow layer.
        if held_item == "minecraft:lava_bucket" {
            let max_hp = self.mobs[idx].kind.max_health;
            self.mobs[idx].health = (self.mobs[idx].health + 15.0).min(max_hp);
            self.mobs[idx].extra.ints[1] = 600;
            self.mobs[idx].extra.ints[2] = 0; // full glowing lava
            self.mobs[idx].extra.flag = false; // refilled lava
            if !self.creative {
                *self.held_mut() = Some(ItemStack::new("minecraft:bucket", 1));
            }
            self.spawn_mob_particles(ParticleType::Flame, at, 0.6, 8);
            self.emit_sound("ec_ad:mob.obsidiceratops.feed_lava", at, 1.0, 1.0);
            self.swing_arm();
            return Ok(true);
        }

        // 2. Empty bucket harvests lava from an adult Obsidiceratops (0 -> 1 lava_low -> 2 lava_empty).
        if held_item == "minecraft:bucket"
            && !self.mobs[idx].is_baby()
            && self.mobs[idx].extra.ints[2] < 2
        {
            self.mobs[idx].extra.ints[2] = (self.mobs[idx].extra.ints[2] + 1).min(2);
            self.mobs[idx].extra.flag = self.mobs[idx].extra.ints[2] >= 2;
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

        // 3. Magma block tames, heals, and breeds Obsidiceratops.
        if held_item == "minecraft:magma_block" {
            if !self.mobs[idx].extra.tame {
                let owner = self
                    .collect_live_players()
                    .first()
                    .map(|p| p.uuid)
                    .or(self.level.player_uuid)
                    .unwrap_or([0, 0, 0, 1]);
                self.consume_held();
                if self.world.random.next_int_bound(3).unwrap_or(0) == 0 {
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

            let max_hp = self.mobs[idx].kind.max_health;
            if self.mobs[idx].health < max_hp {
                self.mobs[idx].health = (self.mobs[idx].health + 10.0).min(max_hp);
                self.consume_held();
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
                self.consume_held();
                self.spawn_mob_particles(ParticleType::Heart, at, 0.8, 7);
                self.emit_sound("ec_ad:mob.obsidiceratops.eat", at, 0.9, 1.0);
                self.swing_arm();
                return Ok(true);
            }
        }

        if self.mobs[idx].extra.tame {
            if sneaking || self.mobs[idx].is_baby() {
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

    /// Returns which full `ec_ad` dinosaur armor set the acting player is wearing, if any.
    fn equipped_ec_ad_armor_set(&self) -> Option<&'static str> {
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
        match set {
            "therimoss" => {
                if let Some(p) = self.player.as_mut() {
                    let yaw = p.yaw.to_radians();
                    let pitch = p.pitch.to_radians();
                    let dx = -f64::from(yaw.sin() * pitch.cos());
                    let dz = f64::from(yaw.cos() * pitch.cos());
                    p.velocity.x += dx * 1.35;
                    p.velocity.y = p.velocity.y.max(0.0) + 0.25;
                    p.velocity.z += dz * 1.35;
                    p.fall_distance = 0.0;
                    let pat = [p.position.x, p.position.y + 1.0, p.position.z];
                    self.add_cooldown(cd_key.into(), 200);
                    self.potions.effects.add(EffectInstance {
                        ambient: true,
                        ..EffectInstance::new("speed", 300, 1)
                    });
                    self.potions.effects.add(EffectInstance {
                        ambient: true,
                        ..EffectInstance::new("ec_ad:fall_negation", 80, 0)
                    });
                    self.emit_sound("ec_ad:item.armor.equip_therimoss", pat, 1.2, 1.15);
                    self.particles.spawn_astemir_particle(
                        "ec_ad:emitter/leaves",
                        pat,
                        [dx * 0.15, 0.12, dz * 0.15],
                        0.18,
                        28,
                        0.3,
                        None,
                        Some([0.0, 0.0, 0.25, 1.0]),
                        [1.0; 4],
                    );
                }
            }
            "sculksaur" => {
                if let Some(p) = self.player.as_ref() {
                    let ppos = p.position;
                    let pat = [ppos.x, ppos.y + 1.0, ppos.z];
                    self.add_cooldown(cd_key.into(), 600);
                    self.emit_sound("ec_ad:item.armor.explosion", pat, 3.0, 1.0);
                    self.spawn_mob_particles(ParticleType::SonicBoom, pat, 2.0, 6);
                    if self.remote.is_none() {
                        let mut blasted: Vec<(u32, f64, f64)> = Vec::new();
                        for m in &self.mobs {
                            if !m.alive() || m.removed || m.extra.tame {
                                continue;
                            }
                            let dx = m.position.x - ppos.x;
                            let dy = m.position.y - ppos.y;
                            let dz = m.position.z - ppos.z;
                            let d2 = dx * dx + dy * dy + dz * dz;
                            if d2 <= 1024.0 {
                                let hd = (dx * dx + dz * dz).sqrt().max(1e-4);
                                blasted.push((m.id, dx / hd, dz / hd));
                            }
                        }
                        for (tid, nx, nz) in blasted {
                            let hit = self.mob_hits_mob(
                                tid,
                                10.0,
                                Damage {
                                    kind: DamageKind::SonicBoom,
                                    attacker: Some(Who::Player),
                                    from: Some(pat),
                                    attacker_species: None,
                                },
                            );
                            if hit && let Some(t) = self.mobs.iter_mut().find(|m| m.id == tid) {
                                t.velocity.x += nx * 1.4;
                                t.velocity.y += 0.45;
                                t.velocity.z += nz * 1.4;
                                t.add_effect("ec_ad:dazed", 80, 0);
                                t.add_effect("blindness", 100, 0);
                                t.add_effect("nausea", 100, 0);
                            }
                        }
                    }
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
                        let owner = self.ec_ad_acting_player_uuid();
                        for ox in [-1.5, 1.5] {
                            let gpos = Vec3::new(ppos.x + ox, ppos.y + 0.5, ppos.z + 1.5);
                            if self.spawn_alexs_mob_at("minecraft:guardian", gpos, false)
                                && let Some(g) = self.mobs.last_mut()
                            {
                                g.extra.tame = true;
                                g.extra.owner = owner;
                            }
                        }
                    }
                }
            }
            "chorusoatl" => {
                if let Some(p) = self.player.as_mut() {
                    let yaw = p.yaw.to_radians();
                    let pitch = p.pitch.to_radians();
                    let dir_x = -f64::from(yaw.sin() * pitch.cos());
                    let dir_y = -f64::from(pitch.sin());
                    let dir_z = f64::from(yaw.cos() * pitch.cos());
                    let start = p.position;
                    let mut best = start;
                    let facts = self.res.facts();
                    for step in 1..=45 {
                        let d = step as f64;
                        let nx = start.x + dir_x * d;
                        let ny = start.y + dir_y * d;
                        let nz = start.z + dir_z * d;
                        let bx = nx.floor() as i32;
                        let by = ny.floor() as i32;
                        let bz = nz.floor() as i32;
                        let feet = self.world.block(bx, by, bz);
                        let head = self.world.block(bx, by + 1, bz);
                        if !facts.is_air(feet) && facts.get(feet).fluid == Fluid::None {
                            break;
                        }
                        if !facts.is_air(head) && facts.get(head).fluid == Fluid::None {
                            break;
                        }
                        best = Vec3::new(nx, ny, nz);
                    }
                    p.position = best;
                    p.velocity = Vec3::ZERO;
                    p.fall_distance = 0.0;
                    p.teleported = true;
                    p.teleported_delta = [false; 3];
                    let pat = [best.x, best.y + 1.0, best.z];
                    self.add_cooldown(cd_key.into(), 300);
                    self.emit_sound("ec_ad:item.armor.teleport", pat, 1.2, 1.0);
                    self.spawn_mob_particles(ParticleType::Portal, pat, 1.0, 24);
                }
            }
            _ => {}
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
        let mpos = self.mobs[midx].position;
        let (pyaw, ppitch) = (self.yaw, self.pitch);

        match mkind.as_str() {
            "ec_ad:therimoss" => {
                if special {
                    if self.cooldowns.is_on_cooldown("ec_ad:theri_mount_throw") {
                        return;
                    }
                    self.add_cooldown("ec_ad:theri_mount_throw".into(), 50);
                    let claw_tier = self.mobs[midx].extra.ints[2];
                    self.mobs[midx].extra.ints[1] = 3;
                    let st = self.archies_dinosaurs.anim.entry(mount_id).or_default();
                    st.attack = 5.0;
                    citadel::set_anim_progress(mount_id, *st);
                    let yaw_r = pyaw.to_radians();
                    let pitch_r = ppitch.to_radians();
                    let dir = [
                        -f64::from(yaw_r.sin() * pitch_r.cos()),
                        -f64::from(pitch_r.sin()) + 0.12,
                        f64::from(yaw_r.cos() * pitch_r.cos()),
                    ];
                    let start = Vec3::new(mpos.x, mpos.y + 2.4, mpos.z);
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
                    proj.shoot(&mut rng, dir, 1.6, 0.5);
                    self.add_projectile(proj);
                    self.emit_sound(
                        "ec_ad:mob.therimoss.throw",
                        [start.x, start.y, start.z],
                        1.2,
                        1.0,
                    );
                    self.emit_sound(
                        "ec_ad:mob.therimoss.block.throw",
                        [start.x, start.y, start.z],
                        1.0,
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
                    }
                    let targets: Vec<u32> = self
                        .mobs
                        .iter()
                        .filter(|o| {
                            o.id != mount_id
                                && o.alive()
                                && !o.removed
                                && !o.extra.tame
                                && o.position.distance_squared(mpos) <= 22.0
                        })
                        .map(|o| o.id)
                        .collect();
                    for tid in targets {
                        self.mob_hits_mob(
                            tid,
                            dmg,
                            Damage {
                                kind: DamageKind::MobAttack,
                                attacker: Some(Who::Mob(mount_id)),
                                from: Some([mpos.x, mpos.y, mpos.z]),
                                attacker_species: None,
                            },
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
                    let st = self.archies_dinosaurs.anim.entry(mount_id).or_default();
                    st.attack = 5.0;
                    citadel::set_anim_progress(mount_id, *st);
                    self.emit_sound(
                        "ec_ad:mob.chorusoatl.bite",
                        [mpos.x, mpos.y + 1.8, mpos.z],
                        1.2,
                        1.0,
                    );
                    let targets: Vec<u32> = self
                        .mobs
                        .iter()
                        .filter(|o| {
                            o.id != mount_id
                                && o.alive()
                                && !o.removed
                                && !o.extra.tame
                                && o.position.distance_squared(mpos) <= 25.0
                        })
                        .map(|o| o.id)
                        .collect();
                    for tid in targets {
                        self.mob_hits_mob(
                            tid,
                            10.0,
                            Damage {
                                kind: DamageKind::MobAttack,
                                attacker: Some(Who::Mob(mount_id)),
                                from: Some([mpos.x, mpos.y, mpos.z]),
                                attacker_species: None,
                            },
                        );
                    }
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
                self.add_cooldown(cd_key.into(), if special { 40 } else { 22 });
                self.mobs[midx].extra.ints[1] = if special { 2 } else { 1 };
                let st = self.archies_dinosaurs.anim.entry(mount_id).or_default();
                st.attack = 5.0;
                citadel::set_anim_progress(mount_id, *st);
                let (dmg, range2, snd) = match (mkind.as_str(), special) {
                    ("ec_ad:lushsaur", false) => (12.0, 25.0, "ec_ad:mob.lushsaur.stomp_explosion"),
                    ("ec_ad:lushsaur", true) => (9.0, 49.0, "ec_ad:mob.lushsaur.roar"),
                    ("ec_ad:obsidiceratops", false) => {
                        let rad = f64::from(pyaw.to_radians());
                        self.mobs[midx].velocity.x += -rad.sin() * 0.9;
                        self.mobs[midx].velocity.z += rad.cos() * 0.9;
                        (14.0, 28.0, "ec_ad:mob.obsidiceratops.charge_attack")
                    }
                    ("ec_ad:obsidiceratops", true) => (11.0, 36.0, "ec_ad:mob.obsidiceratops.roar"),
                    ("ec_ad:coralosaur", false) => (11.0, 25.0, "ec_ad:mob.coralosaur.bite"),
                    _ => (10.0, 64.0, "ec_ad:mob.coralosaur.roar"),
                };
                self.emit_sound(snd, [mpos.x, mpos.y + 1.5, mpos.z], 1.25, 1.0);
                let targets: Vec<u32> = self
                    .mobs
                    .iter()
                    .filter(|o| {
                        o.id != mount_id
                            && o.alive()
                            && !o.removed
                            && !o.extra.tame
                            && o.position.distance_squared(mpos) <= range2
                    })
                    .map(|o| o.id)
                    .collect();
                for tid in targets {
                    let hit = self.mob_hits_mob(
                        tid,
                        dmg,
                        Damage {
                            kind: DamageKind::MobAttack,
                            attacker: Some(Who::Mob(mount_id)),
                            from: Some([mpos.x, mpos.y, mpos.z]),
                            attacker_species: None,
                        },
                    );
                    if hit && let Some(t) = self.mobs.iter_mut().find(|m| m.id == tid) {
                        if special && mkind == "ec_ad:lushsaur" {
                            t.add_effect("ec_ad:dazed", 80, 0);
                        } else if mkind == "ec_ad:obsidiceratops" {
                            t.fire_ticks = t.fire_ticks.max(100);
                        } else if special && mkind == "ec_ad:coralosaur" {
                            t.add_effect("slowness", 80, 1);
                            let dx = t.position.x - mpos.x;
                            let dz = t.position.z - mpos.z;
                            let d = (dx * dx + dz * dz).sqrt().max(0.1);
                            t.velocity.x += (dx / d) * 0.9;
                            t.velocity.z += (dz / d) * 0.9;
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
        // 0. Custom ec_ad status effects on the player:
        //    - ec_ad:fall_negation: cancels accumulated fall distance.
        //    - ec_ad:hunger_reduction: halves hunger exhaustion buildup.
        //    - ec_ad:dazed: applies brief slowness + camera stagger.
        //    - ec_ad:tracked: alerts nearby sculk predators every 20 ticks.
        if self.potions.effects.get("ec_ad:fall_negation").is_some()
            && let Some(p) = self.player.as_mut()
        {
            p.fall_distance = 0.0;
        }
        if self.potions.effects.get("ec_ad:hunger_reduction").is_some()
            && let Some(p) = self.player.as_mut()
        {
            p.health.food.exhaustion = (p.health.food.exhaustion * 0.5).min(0.4);
        }
        if self.potions.effects.get("ec_ad:dazed").is_some() {
            self.potions.effects.add(EffectInstance {
                ambient: true,
                visible: false,
                ..EffectInstance::new("slowness", 20, 2)
            });
            if let Some(p) = self.player.as_mut() {
                p.velocity.x *= 0.65;
                p.velocity.z *= 0.65;
            }
        }
        if self.remote.is_none()
            && self.world.game_time % 20 == 0
            && self.potions.effects.get("ec_ad:tracked").is_some()
            && let Some(ppos) = self.player.as_ref().map(|p| p.position)
        {
            let mut alerted = false;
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
                    alerted = true;
                }
            }
            if alerted {
                self.emit_sound(
                    "ec_ad:mob.sculkraptor.sculk_tracker",
                    [ppos.x, ppos.y + 1.0, ppos.z],
                    0.9,
                    1.0,
                );
            }
        }

        // 1. Theri Claws wall-sliding when airborne against a solid block.
        let holding_claws = self.held().is_some_and(|s| is_theri_claws(&s.item))
            || self
                .offhand
                .as_ref()
                .is_some_and(|s| is_theri_claws(&s.item));
        if holding_claws
            && let Some(p) = self.player.as_mut()
            && !p.ground.on_ground
            && p.velocity.y < -0.12
        {
            let px = p.position.x;
            let py = (p.position.y + 0.9).floor() as i32;
            let pz = p.position.z;
            let facts = self.res.facts();
            let against_wall = [
                ((px + 0.55).floor() as i32, pz.floor() as i32),
                ((px - 0.55).floor() as i32, pz.floor() as i32),
                (px.floor() as i32, (pz + 0.55).floor() as i32),
                (px.floor() as i32, (pz - 0.55).floor() as i32),
            ]
            .into_iter()
            .any(|(bx, bz)| {
                let b = self.world.block(bx, py, bz);
                !facts.is_air(b) && facts.get(b).fluid == Fluid::None
            });
            if against_wall {
                p.velocity.y = -0.12;
                p.fall_distance = 0.0;
                self.potions.effects.add(EffectInstance {
                    ambient: true,
                    visible: false,
                    ..EffectInstance::new("ec_ad:fall_negation", 30, 0)
                });
            }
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
                if sneak_held && let Some(p) = self.player.as_ref() {
                    let moving = p.velocity.x * p.velocity.x + p.velocity.z * p.velocity.z > 0.0005;
                    if !moving {
                        self.potions.effects.add(
                            EffectInstance::new("invisibility", 10, 0).with_flags(false, false),
                        );
                    }
                    if self.remote.is_none() {
                        let ppos = p.position;
                        let max_d2 = if moving { 64.0 } else { 4.0 };
                        for m in &mut self.mobs {
                            if m.ai.target.is_some() && m.position.distance_squared(ppos) > max_d2 {
                                m.ai.target = None;
                            }
                        }
                    }
                }
            }
            Some("therimoss") => {
                self.potions.effects.add(EffectInstance {
                    ambient: true,
                    ..EffectInstance::new("ec_ad:hunger_reduction", 25, 0)
                });
                if let Some(p) = self.player.as_mut() {
                    p.health.food.exhaustion = (p.health.food.exhaustion * 0.5).min(0.4);
                }
            }
            Some("obsidiceratops") => {
                self.potions.effects.add(EffectInstance {
                    ambient: true,
                    ..EffectInstance::new("fire_resistance", 25, 0)
                });
                if !sneak_held && let Some(p) = self.player.as_mut() {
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
                self.potions.effects.add(EffectInstance {
                    ambient: true,
                    ..EffectInstance::new("water_breathing", 25, 0)
                });
                self.potions.effects.add(EffectInstance {
                    ambient: true,
                    ..EffectInstance::new("conduit_power", 25, 0)
                });
                self.potions.effects.add(EffectInstance {
                    ambient: true,
                    ..EffectInstance::new("dolphins_grace", 25, 0)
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

        // 3. Double-tap Sneak fallback for touch / Android players (routes through `horizon:mod_ability`
        //    when on a remote/Integrated client; PC players can also press `R`).
        if matches!(
            armor_set,
            Some("therimoss" | "sculksaur" | "coralosaur" | "chorusoatl")
        ) && sneak_edge
            && self.lan_acting.is_none()
        {
            let now = self.world.game_time;
            if now - self.archies_dinosaurs.last_sneak_tap_tick <= 8 {
                self.trigger_ec_ad_armor_ability();
                self.archies_dinosaurs.last_sneak_tap_tick = 0;
            } else {
                self.archies_dinosaurs.last_sneak_tap_tick = now;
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
                !facts.is_air(b) && facts.get(b).fluid == Fluid::None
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
                        !facts.is_air(b) && facts.get(b).fluid == Fluid::None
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
            if jumping {
                self.mobs[midx].velocity.y = 0.35;
                self.mobs[midx].extra.flag = true;
                self.mobs[midx].fall_distance = 0.0;
            } else if !self.mobs[midx].on_ground && self.mobs[midx].velocity.y < -0.12 {
                self.mobs[midx].velocity.y = -0.12;
                self.mobs[midx].fall_distance = 0.0;
            }
            if swinging {
                self.execute_ec_ad_mount_attack(true);
            }
        } else if swinging && is_ec_ad_mount_species(&mkind) {
            self.execute_ec_ad_mount_attack(false);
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

        // Placed Dino Egg block cracking (`hatch=0 -> 1 -> 2`) & hatching near any live player.
        if self.remote.is_none() && self.world.game_time % 200 == 0 {
            let live_players = self.collect_live_players();
            let mut visited: HashSet<[i32; 3]> = HashSet::new();
            let mut crack_list: Vec<([i32; 3], BlockStateId, bool)> = Vec::new();
            let mut hatch_list: Vec<([i32; 3], &'static str, Option<[i32; 4]>)> = Vec::new();
            for lp in &live_players {
                let px = lp.pos.x.floor() as i32;
                let py = lp.pos.y.floor() as i32;
                let pz = lp.pos.z.floor() as i32;
                for dx in -8..=8 {
                    for dy in -3..=3 {
                        for dz in -8..=8 {
                            let bpos = [px + dx, py + dy, pz + dz];
                            if !visited.insert(bpos)
                                || self.archies_dinosaurs.waxed_eggs.contains(&bpos)
                            {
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
                            if let Some(kind) = baby_kind {
                                let near_heat = kind == "ec_ad:obsidiceratops"
                                    && [(0, -1, 0), (1, 0, 0), (-1, 0, 0), (0, 0, 1), (0, 0, -1)]
                                        .into_iter()
                                        .any(|(ox, oy, oz)| {
                                            let nb = self.res.facts().get(self.world.block(
                                                bpos[0] + ox,
                                                bpos[1] + oy,
                                                bpos[2] + oz,
                                            ));
                                            nb.fluid == Fluid::Lava
                                                || matches!(
                                                    &*nb.name,
                                                    "minecraft:magma_block"
                                                        | "minecraft:fire"
                                                        | "minecraft:soul_fire"
                                                )
                                        });
                                let bound = if near_heat {
                                    2
                                } else if kind == "ec_ad:obsidiceratops" && self.dim != Dim::Nether
                                {
                                    10
                                } else {
                                    4
                                };
                                if self.world.random.next_int_bound(bound).unwrap_or(1) == 0 {
                                    let cur_hatch = self
                                        .ec_ad_block_property(cur_state, "hatch")
                                        .and_then(|v| v.parse::<u8>().ok())
                                        .unwrap_or(2);
                                    if cur_hatch < 2
                                        && let Some(next_state) = self.ec_ad_block_with_property(
                                            cur_state,
                                            "hatch",
                                            if cur_hatch == 0 { "1" } else { "2" },
                                        )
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
                for (bpos, kind, owner) in hatch_list {
                    self.with_level(|b, level, ticks| {
                        b.set_block(
                            level,
                            ticks,
                            BlockPos::new(bpos[0], bpos[1], bpos[2]),
                            air,
                            276,
                        );
                    });
                    self.archies_dinosaurs.waxed_eggs.remove(&bpos);
                    let pos = Vec3::new(
                        bpos[0] as f64 + 0.5,
                        bpos[1] as f64 + 0.05,
                        bpos[2] as f64 + 0.5,
                    );
                    if self.spawn_alexs_mob_at(kind, pos, true)
                        && let Some(baby) = self.mobs.last_mut()
                    {
                        baby.extra.tame = true;
                        baby.extra.owner = owner.or(self.level.player_uuid);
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
        let mut drops: Vec<(ItemStack, [f64; 3])> = Vec::new();
        let mut sounds: Vec<(&'static str, [f64; 3], f32, f32)> = Vec::new();
        let mut particles: Vec<(ParticleType, [f64; 3], f64, usize)> = Vec::new();
        let mut roar_impulses: Vec<(u32, Vec3)> = Vec::new();
        let mut theri_throws: Vec<(u32, u32, Vec3, u8)> = Vec::new();
        let mut obsidi_charges: Vec<(u32, u32, Vec3)> = Vec::new();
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

        // Tick ec_ad:dazed and ec_ad:tracked on all living mobs.
        let mut tracked_mobs: Vec<(u32, Vec3)> = Vec::new();
        if self.remote.is_none() {
            for m in &mut self.mobs {
                if !m.alive() || m.removed {
                    continue;
                }
                if m.has_effect("ec_ad:dazed") {
                    m.velocity.x *= 0.55;
                    m.velocity.z *= 0.55;
                    m.nav_stop();
                }
                if self.world.game_time % 20 == 0 && m.has_effect("ec_ad:tracked") {
                    tracked_mobs.push((m.id, m.position));
                }
            }
            for (tid, tpos) in tracked_mobs {
                let mut alerted = false;
                for m in &mut self.mobs {
                    if m.id != tid
                        && matches!(
                            m.kind.id.as_str(),
                            "ec_ad:sculkraptor" | "ec_ad:sculksaur" | "minecraft:warden"
                        )
                        && m.alive()
                        && !m.removed
                        && !m.extra.tame
                        && m.position.distance_squared(tpos) <= 2304.0
                    {
                        m.ai.target = Some(Who::Mob(tid));
                        alerted = true;
                    }
                }
                if alerted {
                    self.emit_sound(
                        "ec_ad:mob.sculkraptor.sculk_tracker",
                        [tpos.x, tpos.y + 1.0, tpos.z],
                        0.9,
                        1.0,
                    );
                }
            }
        }

        let player_pos_opt = self.collect_live_players().first().map(|lp| lp.pos);
        let mut coral_grabs: Vec<(u32, Vec3, Who)> = Vec::new();
        let target_positions: HashMap<u32, Vec3> = self
            .mobs
            .iter()
            .filter(|m| m.alive() && !m.removed)
            .map(|m| (m.id, m.position))
            .collect();

        for m in &mut self.mobs {
            let is_lush = m.kind.id == "ec_ad:lushsaur";
            let is_theri = m.kind.id == "ec_ad:therimoss";
            let is_obsidi = m.kind.id == "ec_ad:obsidiceratops";
            let is_raptor = m.kind.id == "ec_ad:sculkraptor";
            let is_sculksaur = m.kind.id == "ec_ad:sculksaur";
            let is_coral = m.kind.id == "ec_ad:coralosaur";
            let is_chorus = m.kind.id == "ec_ad:chorusoatl";
            if !is_lush
                && !is_theri
                && !is_obsidi
                && !is_raptor
                && !is_sculksaur
                && !is_coral
                && !is_chorus
            {
                continue;
            }
            if !m.alive() || m.removed {
                if !m.removed {
                    if let Some(sp) = ec_ad_species_short(&m.kind.id) {
                        dead_species.push(sp);
                    }
                    let at = [m.position.x, m.position.y + 0.5, m.position.z];
                    if is_sculksaur {
                        let toxin = 5 + self.world.random.next_int_bound(2).unwrap_or(0) as u32;
                        let shards = 2 + self.world.random.next_int_bound(2).unwrap_or(0) as u32;
                        drops.push((ItemStack::new("ec_ad:sculk_toxin", toxin), at));
                        drops.push((ItemStack::new("minecraft:echo_shard", shards), at));
                        for _ in 0..2 {
                            let ore_roll = self.world.random.next_int_bound(15).unwrap_or(0);
                            if ore_roll < 2 {
                                let c = 1 + self.world.random.next_int_bound(2).unwrap_or(0) as u32;
                                drops.push((ItemStack::new("minecraft:netherite_scrap", c), at));
                            } else if ore_roll < 7 {
                                let c = 3 + self.world.random.next_int_bound(2).unwrap_or(0) as u32;
                                drops.push((ItemStack::new("minecraft:diamond", c), at));
                            } else {
                                let c = 5 + self.world.random.next_int_bound(5).unwrap_or(0) as u32;
                                drops.push((ItemStack::new("minecraft:gold_ingot", c), at));
                            }
                        }
                        let rare_roll = self.world.random.next_int_bound(39).unwrap_or(0);
                        if rare_roll == 0 {
                            drops.push((ItemStack::new("ec_ad:sculk_bow", 1), at));
                        } else if rare_roll <= 4 {
                            let xp = 20 + self.world.random.next_int_bound(13).unwrap_or(0) as u32;
                            drops.push((ItemStack::new("minecraft:experience_bottle", xp), at));
                        } else if rare_roll <= 8 {
                            drops.push((ItemStack::new("minecraft:enchanted_book", 1), at));
                        }
                        let bonus = match self.world.random.next_int_bound(4).unwrap_or(0) {
                            0 => "minecraft:disc_fragment_5",
                            1 => "minecraft:ender_pearl",
                            2 => "minecraft:saddle",
                            _ => "minecraft:name_tag",
                        };
                        drops.push((ItemStack::new(bonus, 1), at));
                    } else {
                        let count = 1 + self.world.random.next_int_bound(3).unwrap_or(0) as u32;
                        let drop_id = if is_lush {
                            "ec_ad:lush_core"
                        } else if is_theri {
                            "ec_ad:mossy_claw"
                        } else if is_obsidi {
                            "ec_ad:obsidian_horn"
                        } else if is_raptor {
                            "ec_ad:raptor_talon"
                        } else if is_coral {
                            "ec_ad:coral_rib"
                        } else {
                            "ec_ad:chorus_fossil"
                        };
                        drops.push((ItemStack::new(drop_id, count), at));
                    }
                }
                dead_ids.push(m.id);
                continue;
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

            if is_theri {
                let against = wall_check.get(&m.id).copied().unwrap_or(false);
                let moving_or_riding = m.rider.is_some()
                    || m.ai.target.is_some()
                    || m.velocity.x * m.velocity.x + m.velocity.z * m.velocity.z > 0.002;
                m.extra.flag2 = against && moving_or_riding;
                if m.extra.flag2 {
                    m.velocity.y = if m.rider.is_some_and(|r| r.forward < -0.1) {
                        -0.18
                    } else {
                        0.22
                    };
                }
            }

            if let Some(rider) = m.rider {
                m.extra.sitting = false;
                m.extra.sitting_pose = false;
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

            if is_lush {
                let roar_cd = self
                    .archies_dinosaurs
                    .roar_cooldown
                    .entry(m.id)
                    .or_insert(0);
                if *roar_cd > 0 {
                    *roar_cd -= 1;
                }
                let st = self.archies_dinosaurs.anim.entry(m.id).or_default();
                st.begin_tick();
                st.sit = if m.extra.sitting {
                    (st.sit + 1.0).min(10.0)
                } else {
                    (st.sit - 1.0).max(0.0)
                };
                if self.remote.is_none() && m.ai.target.is_some() && *roar_cd == 0 {
                    *roar_cd = 160;
                    st.attack = 10.0;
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
                } else if m.hurt_time >= 8 {
                    st.attack = 5.0;
                } else {
                    st.attack = (st.attack - 1.0).max(0.0);
                }
                citadel::set_anim_progress(m.id, *st);
            } else if is_theri {
                let throw_cd = self
                    .archies_dinosaurs
                    .theri_throw_cooldown
                    .entry(m.id)
                    .or_insert(0);
                if *throw_cd > 0 {
                    *throw_cd -= 1;
                }
                let st = self.archies_dinosaurs.anim.entry(m.id).or_default();
                st.begin_tick();
                st.sit = if m.extra.sitting {
                    (st.sit + 1.0).min(10.0)
                } else {
                    (st.sit - 1.0).max(0.0)
                };
                if self.remote.is_none()
                    && let Some(Who::Mob(tid)) = m.ai.target
                    && *throw_cd == 0
                    && let Some(&tpos) = target_positions.get(&tid)
                {
                    let d2 = m.position.distance_squared(tpos);
                    if (25.0..=256.0).contains(&d2) {
                        *throw_cd = 90;
                        st.attack = 5.0;
                        sounds.push((
                            "ec_ad:mob.therimoss.throw",
                            [m.position.x, m.position.y + 1.4, m.position.z],
                            1.2,
                            1.0,
                        ));
                        particles.push((
                            ParticleType::SweepAttack,
                            [m.position.x, m.position.y + 1.8, m.position.z],
                            0.8,
                            2,
                        ));
                        particles.push((
                            ParticleType::Composter,
                            [m.position.x, m.position.y + 1.8, m.position.z],
                            0.6,
                            8,
                        ));
                        theri_throws.push((m.id, tid, m.position, 0));
                    }
                } else if m.hurt_time >= 8 {
                    st.attack = 5.0;
                } else {
                    st.attack = (st.attack - 1.0).max(0.0);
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
                citadel::set_anim_progress(m.id, *st);
            } else if is_obsidi {
                // Obsidiceratops charge attack
                let charge_cd = self
                    .archies_dinosaurs
                    .obsidi_charge_cooldown
                    .entry(m.id)
                    .or_insert(0);
                if *charge_cd > 0 {
                    *charge_cd -= 1;
                }
                let st = self.archies_dinosaurs.anim.entry(m.id).or_default();
                st.begin_tick();
                st.sit = if m.extra.sitting {
                    (st.sit + 1.0).min(10.0)
                } else {
                    (st.sit - 1.0).max(0.0)
                };
                if self.remote.is_none()
                    && let Some(Who::Mob(tid)) = m.ai.target
                    && *charge_cd == 0
                    && let Some(&tpos) = target_positions.get(&tid)
                {
                    let dx = tpos.x - m.position.x;
                    let dz = tpos.z - m.position.z;
                    let d2 = dx * dx + dz * dz;
                    if (9.0..=144.0).contains(&d2) {
                        *charge_cd = 120;
                        st.attack = 10.0;
                        let d = d2.sqrt();
                        m.velocity.x += (dx / d) * 1.1;
                        m.velocity.z += (dz / d) * 1.1;
                        sounds.push((
                            "ec_ad:mob.obsidiceratops.charge_attack",
                            [m.position.x, m.position.y + 1.2, m.position.z],
                            1.4,
                            1.0,
                        ));
                        obsidi_charges.push((m.id, tid, m.position));
                    }
                } else if m.hurt_time >= 8 {
                    st.attack = 5.0;
                } else {
                    st.attack = (st.attack - 1.0).max(0.0);
                }
                citadel::set_anim_progress(m.id, *st);
            } else if is_raptor {
                // Sculkraptor ranged sculk spit + sonic scream
                let spit_cd = self
                    .archies_dinosaurs
                    .sculkraptor_spit_cooldown
                    .entry(m.id)
                    .or_insert(0);
                if *spit_cd > 0 {
                    *spit_cd -= 1;
                }
                let st = self.archies_dinosaurs.anim.entry(m.id).or_default();
                st.begin_tick();
                st.sit = if m.extra.sitting {
                    (st.sit + 1.0).min(10.0)
                } else {
                    (st.sit - 1.0).max(0.0)
                };
                if self.remote.is_none()
                    && let Some(Who::Mob(tid)) = m.ai.target
                    && *spit_cd == 0
                    && let Some(&tpos) = target_positions.get(&tid)
                {
                    let d2 = m.position.distance_squared(tpos);
                    if (25.0..=256.0).contains(&d2) {
                        *spit_cd = 75;
                        st.attack = 5.0;
                        sounds.push((
                            "ec_ad:mob.sculkraptor.ranged_attack",
                            [m.position.x, m.position.y + 1.0, m.position.z],
                            1.2,
                            1.0,
                        ));
                        sounds.push((
                            "ec_ad:mob.sculkraptor.sculk_projectile",
                            [tpos.x, tpos.y + 0.8, tpos.z],
                            1.0,
                            1.0,
                        ));
                        particles.push((
                            ParticleType::SculkSoul,
                            [tpos.x, tpos.y + 0.8, tpos.z],
                            0.5,
                            8,
                        ));
                        theri_throws.push((m.id, tid, m.position, 1));
                    } else if d2 <= 25.0 {
                        *spit_cd = 100;
                        st.attack = 9.0;
                        sounds.push((
                            "ec_ad:mob.sculkraptor.scream",
                            [m.position.x, m.position.y + 1.0, m.position.z],
                            1.4,
                            1.0,
                        ));
                        particles.push((
                            ParticleType::SonicBoom,
                            [tpos.x, tpos.y + 0.8, tpos.z],
                            0.4,
                            2,
                        ));
                        obsidi_charges.push((m.id, tid, m.position));
                    }
                } else if m.hurt_time >= 8 {
                    st.attack = 3.0;
                } else {
                    st.attack = (st.attack - 1.0).max(0.0);
                }
                citadel::set_anim_progress(m.id, *st);
            } else if is_sculksaur {
                // Sculksaur boss sonic explosion + roar
                let burst_cd = self
                    .archies_dinosaurs
                    .sculksaur_burst_cooldown
                    .entry(m.id)
                    .or_insert(0);
                if *burst_cd > 0 {
                    *burst_cd -= 1;
                }
                let st = self.archies_dinosaurs.anim.entry(m.id).or_default();
                st.begin_tick();
                if self.remote.is_none() && m.ai.target.is_some() && *burst_cd == 0 {
                    *burst_cd = 160;
                    st.attack = 10.0;
                    sounds.push((
                        "ec_ad:mob.sculksaur.roar",
                        [m.position.x, m.position.y + 2.0, m.position.z],
                        2.2,
                        1.0,
                    ));
                    sounds.push((
                        "ec_ad:mob.sculksaur.explosion",
                        [m.position.x, m.position.y + 1.5, m.position.z],
                        2.0,
                        1.0,
                    ));
                    particles.push((
                        ParticleType::SonicBoom,
                        [m.position.x, m.position.y + 1.5, m.position.z],
                        1.6,
                        5,
                    ));
                    roar_impulses.push((m.id, m.position));
                } else if m.hurt_time >= 8 {
                    st.attack = 5.0;
                } else {
                    st.attack = (st.attack - 1.0).max(0.0);
                }
                citadel::set_anim_progress(m.id, *st);
            } else if is_coral {
                // Coralosaur animation progress + underwater DATA_VICTIM grab/drag-down
                let st = self.archies_dinosaurs.anim.entry(m.id).or_default();
                st.begin_tick();
                st.sit = if m.extra.sitting {
                    (st.sit + 1.0).min(10.0)
                } else {
                    (st.sit - 1.0).max(0.0)
                };
                if self.remote.is_none()
                    && m.fluids.in_water
                    && !m.extra.sitting
                    && self.world.game_time % 10 == 0
                    && let Some(target) = m.ai.target
                {
                    let near = match target {
                        Who::Player => player_pos_opt
                            .is_some_and(|pp| m.position.distance_squared(pp) <= 20.25),
                        Who::Mob(tid) => target_positions
                            .get(&tid)
                            .is_some_and(|tp| m.position.distance_squared(*tp) <= 20.25),
                    };
                    if near {
                        st.attack = 6.0;
                        coral_grabs.push((m.id, m.position, target));
                    }
                }
                if m.hurt_time >= 8 {
                    st.attack = 5.0;
                } else {
                    st.attack = (st.attack - 1.0).max(0.0);
                }
                citadel::set_anim_progress(m.id, *st);
            } else {
                // Chorusoatl ranged chorus spit + flight anim
                let spit_cd = self
                    .archies_dinosaurs
                    .chorus_spit_cooldown
                    .entry(m.id)
                    .or_insert(0);
                if *spit_cd > 0 {
                    *spit_cd -= 1;
                }
                let st = self.archies_dinosaurs.anim.entry(m.id).or_default();
                st.begin_tick();
                st.sit = if m.extra.sitting {
                    (st.sit + 1.0).min(10.0)
                } else {
                    (st.sit - 1.0).max(0.0)
                };
                if self.remote.is_none()
                    && let Some(Who::Mob(tid)) = m.ai.target
                    && *spit_cd == 0
                    && let Some(&tpos) = target_positions.get(&tid)
                {
                    let d2 = m.position.distance_squared(tpos);
                    if (16.0..=256.0).contains(&d2) {
                        *spit_cd = 80;
                        st.attack = 5.0;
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
                        theri_throws.push((m.id, tid, m.position, 2));
                    }
                } else if m.hurt_time >= 8 {
                    st.attack = 5.0;
                } else {
                    st.attack = (st.attack - 1.0).max(0.0);
                }
                citadel::set_anim_progress(m.id, *st);
            }
        }

        for (roarer_id, rpos) in roar_impulses {
            let roarer_tame = self
                .mobs
                .iter()
                .find(|m| m.id == roarer_id)
                .is_some_and(|m| m.extra.tame);
            if !roarer_tame {
                if let Some(ppos) = self.player.as_ref().map(|p| p.position)
                    && ppos.distance_squared(rpos) <= 36.0
                {
                    self.potions
                        .effects
                        .add(EffectInstance::new("ec_ad:dazed", 80, 0));
                }
                if self.lan.is_some() && self.lan_acting.is_none() {
                    for conn in self.ec_ad_live_guest_conns_in_dim() {
                        self.as_guest(conn, |g| {
                            if let Some(ppos) = g.player.as_ref().map(|p| p.position)
                                && ppos.distance_squared(rpos) <= 36.0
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
                if d2 > 0.001 && d2 <= 25.0 {
                    let d = d2.sqrt();
                    m.velocity.x += (dx / d) * 0.75;
                    m.velocity.y += 0.25;
                    m.velocity.z += (dz / d) * 0.75;
                    m.add_effect("ec_ad:dazed", 80, 0);
                }
            }
        }
        // Coralosaur DATA_VICTIM grab & underwater drag-down.
        for (_coral_id, cpos, victim) in coral_grabs {
            match victim {
                Who::Player => {
                    if let Some(p) = self.player.as_mut() {
                        let dx = cpos.x - p.position.x;
                        let dz = cpos.z - p.position.z;
                        p.velocity.x += dx * 0.08;
                        p.velocity.y = p.velocity.y.min(-0.45);
                        p.velocity.z += dz * 0.08;
                        let at = [p.position.x, p.position.y + 0.5, p.position.z];
                        sounds.push(("ec_ad:mob.coralosaur.bury", at, 1.1, 1.0));
                        particles.push((ParticleType::Bubble, at, 0.7, 10));
                        self.send_overlay_message(horizon_client::text::Text::tr(
                            "message.ec_ad.status.buried",
                            &[],
                        ));
                    } else if self.lan.is_some() && self.lan_acting.is_none() {
                        for conn in self.ec_ad_live_guest_conns_in_dim() {
                            if let Some(Some(at)) = self.as_guest(conn, |g| {
                                let p = g.player.as_mut()?;
                                if p.position.distance_squared(cpos) > 36.0 {
                                    return None;
                                }
                                let dx = cpos.x - p.position.x;
                                let dz = cpos.z - p.position.z;
                                p.velocity.x += dx * 0.08;
                                p.velocity.y = p.velocity.y.min(-0.45);
                                p.velocity.z += dz * 0.08;
                                let at = [p.position.x, p.position.y + 0.5, p.position.z];
                                g.send_overlay_message(horizon_client::text::Text::tr(
                                    "message.ec_ad.status.buried",
                                    &[],
                                ));
                                Some(at)
                            }) {
                                sounds.push(("ec_ad:mob.coralosaur.bury", at, 1.1, 1.0));
                                particles.push((ParticleType::Bubble, at, 0.7, 10));
                            }
                        }
                    }
                }
                Who::Mob(tid) => {
                    if let Some(t) = self.mobs.iter_mut().find(|m| m.id == tid && m.alive()) {
                        let dx = cpos.x - t.position.x;
                        let dz = cpos.z - t.position.z;
                        t.velocity.x += dx * 0.08;
                        t.velocity.y = t.velocity.y.min(-0.45);
                        t.velocity.z += dz * 0.08;
                        let at = [t.position.x, t.position.y + 0.5, t.position.z];
                        sounds.push(("ec_ad:mob.coralosaur.bury", at, 1.0, 1.0));
                        particles.push((ParticleType::Bubble, at, 0.7, 8));
                    }
                }
            }
        }
        let mut theri_eat_blocks: Vec<(usize, [i32; 3], Vec3)> = Vec::new();
        if self.remote.is_none() && self.world.game_time % 100 == 0 {
            for (idx, m) in self.mobs.iter().enumerate() {
                if m.kind.id == "ec_ad:therimoss"
                    && m.alive()
                    && !m.removed
                    && !m.extra.sitting
                    && m.health < m.kind.max_health
                {
                    let bx = m.position.x.floor() as i32;
                    let by = m.position.y.floor() as i32;
                    let bz = m.position.z.floor() as i32;
                    'scan: for dx in -3..=3 {
                        for dy in -1..=2 {
                            for dz in -3..=3 {
                                let name = &*self
                                    .res
                                    .facts()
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
                                    theri_eat_blocks.push((
                                        idx,
                                        [bx + dx, by + dy, bz + dz],
                                        m.position,
                                    ));
                                    break 'scan;
                                }
                            }
                        }
                    }
                }
            }
        }
        if !theri_eat_blocks.is_empty()
            && let Some(air) = self.pack.assets.registry.default_state("minecraft:air")
        {
            for (idx, bpos, mpos) in theri_eat_blocks {
                self.with_level(|b, level, ticks| {
                    b.set_block(
                        level,
                        ticks,
                        BlockPos::new(bpos[0], bpos[1], bpos[2]),
                        air,
                        276,
                    );
                });
                if let Some(m) = self.mobs.get_mut(idx) {
                    m.health = (m.health + 4.0).min(m.kind.max_health);
                }
                self.emit_sound(
                    "ec_ad:mob.therimoss.eat",
                    [mpos.x, mpos.y + 1.2, mpos.z],
                    0.9,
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
                    4,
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

        for (attacker_id, tid, from, proj_kind) in theri_throws {
            let claw_tier = self
                .mobs
                .iter()
                .find(|m| m.id == attacker_id)
                .map_or(0, |m| m.extra.ints[2]);
            let Some(target_pos) = self
                .mobs
                .iter()
                .find(|m| m.id == tid && m.alive() && !m.removed)
                .map(|m| m.position)
            else {
                continue;
            };
            let start = Vec3::new(from.x, from.y + 2.0, from.z);
            let dx = target_pos.x - start.x;
            let dy = (target_pos.y + 0.8) - start.y;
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
        for (attacker_id, tid, from) in obsidi_charges {
            let hit = self.mob_hits_mob(
                tid,
                14.0,
                Damage {
                    kind: DamageKind::MobAttack,
                    attacker: Some(Who::Mob(attacker_id)),
                    from: Some([from.x, from.y, from.z]),
                    attacker_species: None,
                },
            );
            if hit && let Some(t) = self.mobs.iter_mut().find(|m| m.id == tid) {
                let dx = t.position.x - from.x;
                let dz = t.position.z - from.z;
                let d = (dx * dx + dz * dz).sqrt().max(1e-4);
                t.velocity.x += (dx / d) * 1.2;
                t.velocity.y += 0.4;
                t.velocity.z += (dz / d) * 1.2;
            }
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
            self.archies_dinosaurs.anim.remove(&id);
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
        for (stack, at) in drops {
            self.spawn_item(stack, at, [0.0, 0.15, 0.0], 10);
        }
        Ok(())
    }

    /// Client-side animation progress & armor bonus tick on remote servers.
    pub(crate) fn tick_archies_dinosaurs_client(&mut self, running: bool) {
        if !running {
            return;
        }
        ensure_ec_ad_egg_renderers();
        self.tick_archies_gear_effects();
        for m in &self.mobs {
            if !matches!(
                m.kind.id.as_str(),
                "ec_ad:lushsaur"
                    | "ec_ad:therimoss"
                    | "ec_ad:obsidiceratops"
                    | "ec_ad:sculkraptor"
                    | "ec_ad:sculksaur"
                    | "ec_ad:coralosaur"
                    | "ec_ad:chorusoatl"
            ) || !m.alive()
                || m.removed
            {
                continue;
            }
            let st = self.archies_dinosaurs.anim.entry(m.id).or_default();
            st.begin_tick();
            st.sit = if m.extra.sitting {
                (st.sit + 1.0).min(10.0)
            } else {
                (st.sit - 1.0).max(0.0)
            };
            citadel::set_anim_progress(m.id, *st);
        }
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
                self.send_overlay_message(horizon_client::text::Text::tr(
                    archie_species_talk_key(sp),
                    &[],
                ));
                self.emit_sound(
                    archie_species_voice_key(sp),
                    [apos.x, apos.y + 1.4, apos.z],
                    1.1,
                    1.0,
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
            for m in &self.mobs {
                if m.kind.id.starts_with("ec_ad:")
                    && m.kind.id != "ec_ad:sculkraptor_nest"
                    && m.alive()
                    && !m.removed
                    && m.extra.tame
                    && (m.extra.owner == owner
                        || live_players.iter().any(|lp| m.extra.owner == Some(lp.uuid)))
                {
                    live_ids.insert(m.id);
                    self.archies_dinosaurs.known_pets.insert(
                        (cur_dim, m.id),
                        CrossDimPet {
                            mob_id: m.id,
                            species: m.kind.id.clone(),
                            health: m.health,
                            max_health: m.kind.max_health,
                            claw_tier: m.extra.ints[2],
                            is_baby: m.is_baby(),
                            age: m.extra.age,
                        },
                    );
                    if let Some(sp) = ec_ad_species_short(&m.kind.id) {
                        tamed_species.push(sp);
                    }
                }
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
        if self.archies_dinosaurs.sculksaur_spawn_cooldown > 0 {
            self.archies_dinosaurs.sculksaur_spawn_cooldown -= 1;
        }
        if gt % 10 == 0 {
            let warden = self
                .mobs
                .iter()
                .find(|m| {
                    m.kind.id == "minecraft:warden"
                        && m.alive()
                        && !m.removed
                        && m.position.distance_squared(ppos) <= 4096.0
                })
                .map(|m| (m.id, m.position));
            let has_sculksaur = self.mobs.iter().any(|m| {
                m.kind.id == "ec_ad:sculksaur"
                    && m.alive()
                    && !m.removed
                    && m.position.distance_squared(ppos) <= 6400.0
            });
            if let Some((warden_id, wpos)) = warden
                && !has_sculksaur
                && self.archies_dinosaurs.sculksaur_spawn_cooldown == 0
            {
                self.archies_dinosaurs.warden_bait_ticks += 10;
                if self.archies_dinosaurs.warden_bait_ticks >= 200 {
                    self.archies_dinosaurs.warden_bait_ticks = 0;
                    self.archies_dinosaurs.sculksaur_spawn_cooldown = 6000;
                    let surface_y = wpos.y;
                    let spawn_pos = Vec3::new(wpos.x + 6.0, surface_y - 3.2, wpos.z + 6.0);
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
                }
            } else {
                self.archies_dinosaurs.warden_bait_ticks = 0;
            }
        }

        // 2. ArchieHandler: natural Overworld spawn near player + ambient contextual speech.
        if self.archies_dinosaurs.archie_chatter_cooldown > 0 {
            self.archies_dinosaurs.archie_chatter_cooldown -= 1;
        }
        if gt % 20 == 0 {
            let archie_near = self
                .mobs
                .iter()
                .find(|m| {
                    m.kind.id == "ec_ad:archie"
                        && m.alive()
                        && !m.removed
                        && m.position.distance_squared(ppos) <= 9216.0
                })
                .map(|m| (m.position, m.extra.tame, !m.extra.sitting));
            if archie_near.is_none() && self.dim == Dim::Overworld {
                self.archies_dinosaurs.archie_spawn_timer += 20;
                if self.archies_dinosaurs.archie_spawn_timer >= 2400 {
                    self.archies_dinosaurs.archie_spawn_timer = 0;
                    let rad = f64::from((gt as f32 * 0.13).sin() * std::f32::consts::PI);
                    let sx = (ppos.x + rad.cos() * 14.0).floor() as i32;
                    let sz = (ppos.z + rad.sin() * 14.0).floor() as i32;
                    let py = ppos.y.floor() as i32;
                    let facts = self.res.facts();
                    let mut chosen_y = None;
                    for dy in -4..=4 {
                        let y = py + dy;
                        let floor_b = self.world.block(sx, y - 1, sz);
                        let feet_b = self.world.block(sx, y, sz);
                        let head_b = self.world.block(sx, y + 1, sz);
                        if !facts.is_air(floor_b)
                            && facts.get(floor_b).fluid == Fluid::None
                            && facts.is_air(feet_b)
                            && facts.is_air(head_b)
                        {
                            chosen_y = Some(y);
                            break;
                        }
                    }
                    if let Some(sy) = chosen_y {
                        let apos = Vec3::new(sx as f64 + 0.5, sy as f64 + 0.05, sz as f64 + 0.5);
                        if self.spawn_alexs_mob_at("ec_ad:archie", apos, false) {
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
                        }
                    }
                }
            } else if let Some((apos, true, true)) = archie_near
                && self.archies_dinosaurs.archie_chatter_cooldown == 0
                && apos.distance_squared(ppos) <= 400.0
            {
                self.archies_dinosaurs.archie_chatter_cooldown = 1800;
                let pick = (gt.unsigned_abs() % 2) as usize;
                let (text_key, sound_key) = if self.dim != Dim::Overworld {
                    if pick == 0 {
                        (
                            "gui.ec_ad.archie.talk.dimensions_1",
                            "ec_ad:mob.archie.dimensions_1",
                        )
                    } else {
                        (
                            "gui.ec_ad.archie.talk.dimensions_2",
                            "ec_ad:mob.archie.dimensions_2",
                        )
                    }
                } else if ppos.y < 52.0 {
                    if pick == 0 {
                        (
                            "gui.ec_ad.archie.talk.underground_1",
                            "ec_ad:mob.archie.underground_1",
                        )
                    } else {
                        (
                            "gui.ec_ad.archie.talk.underground_2",
                            "ec_ad:mob.archie.underground_2",
                        )
                    }
                } else if pick == 0 {
                    (
                        "gui.ec_ad.archie.talk.aboveground_1",
                        "ec_ad:mob.archie.aboveground_1",
                    )
                } else {
                    (
                        "gui.ec_ad.archie.talk.aboveground_2",
                        "ec_ad:mob.archie.aboveground_2",
                    )
                };
                self.broadcast_ec_ad_overlay(horizon_client::text::Text::tr(text_key, &[]));
                self.emit_sound(sound_key, [apos.x, apos.y + 1.4, apos.z], 1.0, 1.0);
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

        // 4. TotemBlockEntity: tick active fueled totems + powered placed totems (40-block / 1600 sq
        //    range, 80-tick pulse, 300-tick duration, matching `TotemBlock.java`).
        if gt % 20 == 0 {
            let mut expired: Vec<[i32; 3]> = Vec::new();
            let mut pulse_sources: Vec<([i32; 3], &'static str, &'static str)> = Vec::new();
            let do_pulse = gt % 80 == 0;
            for (pos, (block_id, rem)) in &mut self.archies_dinosaurs.active_totems {
                if *rem <= 20 {
                    expired.push(*pos);
                    continue;
                }
                *rem -= 20;
                if do_pulse
                    && let Some((_sp, _dino_id, _fuel, aura_a, aura_b, _snd, _req)) =
                        totem_spec(block_id)
                {
                    pulse_sources.push((*pos, aura_a, aura_b));
                }
            }
            for k in expired {
                self.archies_dinosaurs.active_totems.remove(&k);
                let cur_state = self.world.block(k[0], k[1], k[2]);
                if let Some(off_state) =
                    self.ec_ad_block_with_property(cur_state, "powered", "false")
                    && off_state != cur_state
                {
                    self.with_level(|b, level, ticks| {
                        b.set_block(
                            level,
                            ticks,
                            BlockPos::new(k[0], k[1], k[2]),
                            off_state,
                            276,
                        );
                    });
                }
            }
            // Scan nearby placed `ec_ad:*_totem` blocks every 80 ticks so `powered=true` totems
            // persisted across world reloads continue pulsing cleanly.
            if do_pulse {
                let mut seen: HashSet<[i32; 3]> = pulse_sources.iter().map(|(p, ..)| *p).collect();
                for lp in &live_players {
                    let px = lp.pos.x.floor() as i32;
                    let py = lp.pos.y.floor() as i32;
                    let pz = lp.pos.z.floor() as i32;
                    'totem_scan: for dx in -12..=12 {
                        for dy in -4..=4 {
                            for dz in -12..=12 {
                                let bpos = [px + dx, py + dy, pz + dz];
                                if !seen.insert(bpos) {
                                    continue;
                                }
                                let st = self.world.block(bpos[0], bpos[1], bpos[2]);
                                let name = &*self.res.facts().get(st).name;
                                if let Some((_sp, _dino, _fuel, aura_a, aura_b, _snd, _req)) =
                                    totem_spec(name)
                                    && self.ec_ad_block_property(st, "powered") == Some("true")
                                {
                                    pulse_sources.push((bpos, aura_a, aura_b));
                                    if pulse_sources.len() >= 8 {
                                        break 'totem_scan;
                                    }
                                }
                            }
                        }
                    }
                }
                for (pos, aura_a, aura_b) in pulse_sources {
                    let tp = Vec3::new(
                        pos[0] as f64 + 0.5,
                        pos[1] as f64 + 0.5,
                        pos[2] as f64 + 0.5,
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
                                        ..EffectInstance::new(aura_a, 300, 0)
                                    });
                                    g.potions.effects.add(EffectInstance {
                                        ambient: true,
                                        ..EffectInstance::new(aura_b, 300, 0)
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
                            ..EffectInstance::new(aura_a, 300, 0)
                        });
                        self.potions.effects.add(EffectInstance {
                            ambient: true,
                            ..EffectInstance::new(aura_b, 300, 0)
                        });
                    }
                    self.spawn_mob_particles(
                        ParticleType::Enchant,
                        [tp.x, pos[1] as f64 + 1.1, tp.z],
                        0.4,
                        4,
                    );
                }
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

        // 8. Coralosaur Boat Towing (`BoatMixin` / `BoatLeadLayer`) & `MultiPassengerLayer` Archie hitching.
        let swimming_corals: Vec<(u32, Vec3, f32, Vec3, bool)> = self
            .mobs
            .iter()
            .filter(|m| {
                m.kind.id == "ec_ad:coralosaur"
                    && m.alive()
                    && !m.removed
                    && m.extra.tame
                    && m.fluids.in_water
            })
            .map(|m| (m.id, m.position, m.yaw, m.velocity, m.rider.is_some()))
            .collect();
        for (_cid, cpos, cyaw, cvel, _) in &swimming_corals {
            let rad = f64::from(cyaw.to_radians());
            let back_x = rad.sin();
            let back_z = -rad.cos();
            let anchor = Vec3::new(cpos.x + back_x * 3.6, cpos.y, cpos.z + back_z * 3.6);
            for i in 0..self.boats.len() {
                let bpos = self.boats[i].position;
                let d2 = bpos.distance_squared(*cpos);
                if (4.0..=64.0).contains(&d2) {
                    let dx = anchor.x - bpos.x;
                    let dz = anchor.z - bpos.z;
                    let dist = (dx * dx + dz * dz).sqrt();
                    if dist > 0.6 {
                        self.boats.update(i, |b| {
                            b.velocity.x =
                                (b.velocity.x * 0.6 + dx * 0.14 + cvel.x * 0.35).clamp(-0.6, 0.6);
                            b.velocity.z =
                                (b.velocity.z * 0.6 + dz * 0.14 + cvel.z * 0.35).clamp(-0.6, 0.6);
                            b.yaw = *cyaw;
                        });
                    }
                }
            }
        }
        // When riding Coralosaur (local or LAN guest), tamed following Archie hitches right beside it over water.
        if let Some((_, cpos, cyaw, _, _)) = swimming_corals
            .iter()
            .find(|(id, _, _, _, has_rider)| *has_rider || self.riding == Some(*id))
        {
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
                    && m.position.distance_squared(*cpos) <= 144.0
                {
                    m.position = hitch;
                    m.velocity = Vec3::ZERO;
                    m.fall_distance = 0.0;
                }
            }
        }
    }

    /// Draws the interactive `ArchieDialogScreen` (Info / 7-Dino Lore + Voice / Trade / Follow).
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

        let panel_w = 276.0_f32;
        let panel_h = 204.0_f32;
        let px = ((w - panel_w) / 2.0).floor();
        let py = ((h - panel_h) / 2.0).max(8.0).floor();
        if let Some(r) = atlas.sprites.get("ec_ad:gui/talk").copied() {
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
            batch.fill(atlas, px, py, panel_w, panel_h, rgba(0x1B, 0x17, 0x13, 242));
        }

        let title = Text::tr("entity.ec_ad.archie", &[]).plain();
        let tw = horizon_client::hud::HudBatch::text_width(atlas, &title);
        batch.text(
            atlas,
            &title,
            px + (panel_w - tw) * 0.5,
            py + 10.0,
            rgba(0xFF, 0xD8, 0x6B, 255),
            true,
        );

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
        let mut cy = py + 26.0;
        let max_line_w = panel_w - 24.0;
        for para in body.split('\n') {
            if para.trim().is_empty() {
                cy += 6.0;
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
                    batch.text(
                        atlas,
                        &cur,
                        px + 12.0,
                        cy,
                        rgba(0xF0, 0xEA, 0xDC, 255),
                        false,
                    );
                    cy += 10.0;
                    cur = word.to_owned();
                } else {
                    cur = candidate;
                }
            }
            if !cur.is_empty() {
                batch.text(
                    atlas,
                    &cur,
                    px + 12.0,
                    cy,
                    rgba(0xF0, 0xEA, 0xDC, 255),
                    false,
                );
                cy += 10.0;
            }
        }

        let bx = px + 18.0;
        let bw = panel_w - 36.0;
        match state.page {
            ArchieDialogPage::Main => {
                let y0 = py + 114.0;
                ui::button(
                    batch,
                    atlas,
                    bx,
                    y0,
                    bw,
                    20.0,
                    &Text::tr("gui.ec_ad.archie.on_trade", &[]),
                    true,
                    hover(bx, y0, bw, 20.0),
                );
                let y1 = y0 + 22.0;
                ui::button(
                    batch,
                    atlas,
                    bx,
                    y1,
                    bw,
                    20.0,
                    &Text::tr("gui.ec_ad.archie.a_question", &[]),
                    true,
                    hover(bx, y1, bw, 20.0),
                );
                let y2 = y1 + 22.0;
                let follow_key = if state.following {
                    "gui.ec_ad.archie.stop"
                } else {
                    "gui.ec_ad.archie.follow"
                };
                ui::button(
                    batch,
                    atlas,
                    bx,
                    y2,
                    bw,
                    20.0,
                    &Text::tr(follow_key, &[]),
                    true,
                    hover(bx, y2, bw, 20.0),
                );
                let y3 = y2 + 22.0;
                ui::button(
                    batch,
                    atlas,
                    bx,
                    y3,
                    bw,
                    20.0,
                    &Text::tr("gui.done", &[]),
                    true,
                    hover(bx, y3, bw, 20.0),
                );
            }
            ArchieDialogPage::AskDino => {
                let dinos: &[(&str, &str)] = &[
                    ("therimoss", "gui.ec_ad.archie.therimoss"),
                    ("lushsaur", "gui.ec_ad.archie.lushsaur"),
                    ("obsidiceratops", "gui.ec_ad.archie.obsidiceratops"),
                    ("coralosaur", "gui.ec_ad.archie.coralosaur"),
                    ("chorusoatl", "gui.ec_ad.archie.chorusoatl"),
                    ("sculkraptor", "gui.ec_ad.archie.sculkraptor"),
                    ("sculksaur", "gui.ec_ad.archie.sculksaur"),
                ];
                let col_w = (bw - 6.0) * 0.5;
                let start_y = py + 84.0;
                for (i, &(_sp, label_key)) in dinos.iter().enumerate() {
                    let col = (i % 2) as f32;
                    let row = (i / 2) as f32;
                    let x = bx + col * (col_w + 6.0);
                    let y = start_y + row * 22.0;
                    ui::button(
                        batch,
                        atlas,
                        x,
                        y,
                        col_w,
                        20.0,
                        &Text::tr(label_key, &[]),
                        true,
                        hover(x, y, col_w, 20.0),
                    );
                }
                let back_x = bx + (col_w + 6.0);
                let back_y = start_y + 3.0 * 22.0;
                ui::button(
                    batch,
                    atlas,
                    back_x,
                    back_y,
                    col_w,
                    20.0,
                    &Text::tr("gui.back", &[]),
                    true,
                    hover(back_x, back_y, col_w, 20.0),
                );
            }
            ArchieDialogPage::Lore(_) => {
                let y0 = py + 152.0;
                ui::button(
                    batch,
                    atlas,
                    bx,
                    y0,
                    bw,
                    20.0,
                    &Text::tr("gui.ec_ad.archie.a_question", &[]),
                    true,
                    hover(bx, y0, bw, 20.0),
                );
                let y1 = y0 + 24.0;
                ui::button(
                    batch,
                    atlas,
                    bx,
                    y1,
                    bw,
                    20.0,
                    &Text::tr("gui.done", &[]),
                    true,
                    hover(bx, y1, bw, 20.0),
                );
            }
        }
    }

    /// Handles clicks inside `ArchieDialogScreen`.
    pub(crate) fn click_archie_dialog(&mut self, size: [u32; 2]) {
        let b = horizon_client::hud::HudBatch::new(size, self.settings.gui_scale_inputs());
        let (w, h) = (b.width, b.height);
        let (mx, my) = self.cursor;
        let inside =
            |x: f32, y: f32, bw: f32, bh: f32| mx >= x && my >= y && mx < x + bw && my < y + bh;
        let panel_w = 276.0_f32;
        let panel_h = 204.0_f32;
        let px = ((w - panel_w) / 2.0).floor();
        let py = ((h - panel_h) / 2.0).max(8.0).floor();
        let bx = px + 18.0;
        let bw = panel_w - 36.0;

        let state = match self.book.as_ref() {
            Some(super::books::BookScreen::ArchieDialog(st)) => st.clone(),
            _ => return,
        };
        match state.page {
            ArchieDialogPage::Main => {
                let y0 = py + 114.0;
                let y1 = y0 + 22.0;
                let y2 = y1 + 22.0;
                let y3 = y2 + 22.0;
                if inside(bx, y0, bw, 20.0) {
                    self.audio
                        .play("minecraft:ui.button.click", None, 0.25, 1.0);
                    self.close_book();
                    if self.remote.is_some() {
                        let _ = self.send_mod_ability_action(
                            &horizon_protocol::mod_abilities::AbilityActionPacket {
                                mod_id: "ec_ad".to_owned(),
                                ability_id: "ec_ad:archie_trade".to_owned(),
                                item_id: Some(state.mob_id.to_string()),
                                slot: None,
                                kind:
                                    horizon_protocol::mod_abilities::AbilityTriggerKind::CastStart,
                            },
                        );
                    } else {
                        self.open_custom_merchant(
                            archie_merchant_offers(),
                            horizon_client::text::Text::tr("entity.ec_ad.archie", &[]),
                        );
                    }
                } else if inside(bx, y1, bw, 20.0) {
                    self.audio
                        .play("minecraft:ui.button.click", None, 0.25, 1.0);
                    if let Some(super::books::BookScreen::ArchieDialog(st)) = self.book.as_mut() {
                        st.page = ArchieDialogPage::AskDino;
                    }
                } else if inside(bx, y2, bw, 20.0) {
                    self.audio
                        .play("minecraft:ui.button.click", None, 0.25, 1.0);
                    if self.remote.is_some() {
                        let _ = self.send_mod_ability_action(
                            &horizon_protocol::mod_abilities::AbilityActionPacket {
                                mod_id: "ec_ad".to_owned(),
                                ability_id: "ec_ad:archie_toggle_follow".to_owned(),
                                item_id: Some(state.mob_id.to_string()),
                                slot: None,
                                kind:
                                    horizon_protocol::mod_abilities::AbilityTriggerKind::CastStart,
                            },
                        );
                    } else {
                        self.toggle_archie_follow(state.mob_id);
                    }
                    self.close_book();
                } else if inside(bx, y3, bw, 20.0) {
                    self.audio
                        .play("minecraft:ui.button.click", None, 0.25, 1.0);
                    self.close_book();
                }
            }
            ArchieDialogPage::AskDino => {
                let dinos = [
                    "therimoss",
                    "lushsaur",
                    "obsidiceratops",
                    "coralosaur",
                    "chorusoatl",
                    "sculkraptor",
                    "sculksaur",
                ];
                let col_w = (bw - 6.0) * 0.5;
                let start_y = py + 84.0;
                for (i, sp) in dinos.into_iter().enumerate() {
                    let col = (i % 2) as f32;
                    let row = (i / 2) as f32;
                    let x = bx + col * (col_w + 6.0);
                    let y = start_y + row * 22.0;
                    if inside(x, y, col_w, 20.0) {
                        self.audio
                            .play("minecraft:ui.button.click", None, 0.25, 1.0);
                        if let Some(m) = self.mobs.iter().find(|m| m.id == state.mob_id) {
                            let at = [m.position.x, m.position.y + 1.4, m.position.z];
                            self.emit_sound(archie_species_voice_key(sp), at, 1.1, 1.0);
                        }
                        if let Some(super::books::BookScreen::ArchieDialog(st)) = self.book.as_mut()
                        {
                            st.page = ArchieDialogPage::Lore(sp);
                        }
                        return;
                    }
                }
                let back_x = bx + (col_w + 6.0);
                let back_y = start_y + 3.0 * 22.0;
                if inside(back_x, back_y, col_w, 20.0) {
                    self.audio
                        .play("minecraft:ui.button.click", None, 0.25, 1.0);
                    if let Some(super::books::BookScreen::ArchieDialog(st)) = self.book.as_mut() {
                        st.page = ArchieDialogPage::Main;
                    }
                }
            }
            ArchieDialogPage::Lore(_) => {
                let y0 = py + 152.0;
                let y1 = y0 + 24.0;
                if inside(bx, y0, bw, 20.0) {
                    self.audio
                        .play("minecraft:ui.button.click", None, 0.25, 1.0);
                    if let Some(super::books::BookScreen::ArchieDialog(st)) = self.book.as_mut() {
                        st.page = ArchieDialogPage::AskDino;
                    }
                } else if inside(bx, y1, bw, 20.0) {
                    self.audio
                        .play("minecraft:ui.button.click", None, 0.25, 1.0);
                    self.close_book();
                }
            }
        }
    }

    /// Draws the interactive `ScorchingHornScreen` pet selector UI.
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

        let panel_w = 280.0_f32;
        let visible = state.pets.len().min(6);
        let panel_h = (74.0 + visible as f32 * 24.0).max(116.0);
        let px = ((w - panel_w) / 2.0).floor();
        let py = ((h - panel_h) / 2.0).max(8.0).floor();
        if let Some(r) = atlas.sprites.get("ec_ad:gui/scorching_horn").copied() {
            batch.rect_uv(px, py, panel_w, panel_h, r, u32::MAX);
        } else {
            batch.fill(
                atlas,
                px - 2.0,
                py - 2.0,
                panel_w + 4.0,
                panel_h + 4.0,
                rgba(0xE0, 0x6A, 0x24, 240),
            );
            batch.fill(atlas, px, py, panel_w, panel_h, rgba(0x1D, 0x13, 0x10, 242));
        }

        let title = Text::tr("gui.ec_ad.scorching_horn.title", &[]).plain();
        let tw = horizon_client::hud::HudBatch::text_width(atlas, &title);
        batch.text(
            atlas,
            &title,
            px + (panel_w - tw) * 0.5,
            py + 10.0,
            rgba(0xFF, 0xB8, 0x60, 255),
            true,
        );

        let tp_label = Text::tr("gui.ec_ad.scorching_horn.teleport", &[]);
        for (i, pet) in state.pets.iter().take(6).enumerate() {
            let y = py + 28.0 + i as f32 * 24.0;
            let short = pet.species.trim_start_matches("ec_ad:");
            let name = Text::tr(&format!("entity.ec_ad.{short}"), &[]).plain();
            let loc = match pet.dim_label {
                Some(dim) => format!("[{dim}]"),
                None => format!("{}m", pet.distance),
            };
            let info = format!(
                "{name}  ({:.0}/{:.0} HP, {loc})",
                pet.health, pet.max_health
            );
            batch.text(
                atlas,
                &info,
                px + 12.0,
                y + 6.0,
                rgba(0xF5, 0xEC, 0xE2, 255),
                false,
            );
            let bx = px + panel_w - 78.0;
            ui::button(
                batch,
                atlas,
                bx,
                y,
                68.0,
                20.0,
                &tp_label,
                true,
                hover(bx, y, 68.0, 20.0),
            );
        }

        let foot_y = py + panel_h - 30.0;
        let half = (panel_w - 30.0) * 0.5;
        ui::button(
            batch,
            atlas,
            px + 12.0,
            foot_y,
            half,
            20.0,
            &tp_label,
            true,
            hover(px + 12.0, foot_y, half, 20.0),
        );
        ui::button(
            batch,
            atlas,
            px + 18.0 + half,
            foot_y,
            half,
            20.0,
            &Text::tr("gui.done", &[]),
            true,
            hover(px + 18.0 + half, foot_y, half, 20.0),
        );
    }

    /// Handles clicks inside `ScorchingHornScreen`.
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
        let panel_w = 280.0_f32;
        let visible = state.pets.len().min(6);
        let panel_h = (74.0 + visible as f32 * 24.0).max(116.0);
        let px = ((w - panel_w) / 2.0).floor();
        let py = ((h - panel_h) / 2.0).max(8.0).floor();

        for (i, pet) in state.pets.iter().take(6).enumerate() {
            let y = py + 28.0 + i as f32 * 24.0;
            let bx = px + panel_w - 78.0;
            if inside(bx, y, 68.0, 20.0) {
                self.audio
                    .play("minecraft:ui.button.click", None, 0.25, 1.0);
                self.close_book();
                if self.remote.is_some() {
                    let _ = self.send_mod_ability_action(
                        &horizon_protocol::mod_abilities::AbilityActionPacket {
                            mod_id: "ec_ad".to_owned(),
                            ability_id: "ec_ad:scorching_horn_tp".to_owned(),
                            item_id: Some(pet.mob_id.to_string()),
                            slot: None,
                            kind: horizon_protocol::mod_abilities::AbilityTriggerKind::CastStart,
                        },
                    );
                } else {
                    self.scorching_horn_teleport(Some(pet.mob_id));
                }
                return;
            }
        }
        let foot_y = py + panel_h - 30.0;
        let half = (panel_w - 30.0) * 0.5;
        if inside(px + 12.0, foot_y, half, 20.0) {
            self.audio
                .play("minecraft:ui.button.click", None, 0.25, 1.0);
            self.close_book();
            if self.remote.is_some() {
                let _ = self.send_mod_ability_action(
                    &horizon_protocol::mod_abilities::AbilityActionPacket {
                        mod_id: "ec_ad".to_owned(),
                        ability_id: "ec_ad:scorching_horn_tp".to_owned(),
                        item_id: None,
                        slot: None,
                        kind: horizon_protocol::mod_abilities::AbilityTriggerKind::CastStart,
                    },
                );
            } else {
                self.scorching_horn_teleport(None);
            }
        } else if inside(px + 18.0 + half, foot_y, half, 20.0) {
            self.audio
                .play("minecraft:ui.button.click", None, 0.25, 1.0);
            self.close_book();
        }
    }
}
