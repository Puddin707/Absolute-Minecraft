//! Native in-engine implementation of Alex's Mobs (`AlexModGuy/AlexsMobs`) — Phase 0 + Pack 1 + cross-linked mobs (1:1 parity):
//! - Animal Dictionary (`alexsmobs:animal_dictionary`): clickable chapter links & right-click creature lookup
//! - Phase 0: Grizzly Bear, Roadrunner, Crow
//! - Pack 1 & Cross-linked: Rattlesnake, Fly, Raccoon, Bald Eagle (full Falconry), Jerboa, Cockroach, Blue Jay, Blobfish, Crimson Mosquito

#[path = "builtin_alexs_mobs/armors.rs"]
pub(crate) mod armors;
#[path = "builtin_alexs_mobs/falconry.rs"]
pub(crate) mod falconry;
#[path = "builtin_alexs_mobs/pack1.rs"]
pub(crate) mod pack1;
#[path = "builtin_alexs_mobs/pack2.rs"]
pub(crate) mod pack2;
#[path = "builtin_alexs_mobs/pack3.rs"]
pub(crate) mod pack3;
#[path = "builtin_alexs_mobs/pack4.rs"]
pub(crate) mod pack4;
#[path = "builtin_alexs_mobs/systems.rs"]
pub(crate) mod systems;

use crate::game::{Game, Hit, Mapping};
use horizon_client::beehive::Release;
use horizon_client::blocks::Fluid;
use horizon_client::items::ItemStack;
use horizon_client::mobs::citadel::{self, AnimProgress, BearAnim};
use horizon_client::mobs::{Damage, DamageKind, Mob, Who};
use horizon_client::particles::{ParticleOptions, ParticleType};
use horizon_client::text::Text;
use horizon_core::geometry::Vec3;
use horizon_core::random::RandomSource;
use std::collections::{HashMap, HashSet};

#[derive(Default, Clone, Copy)]
struct AprilFoolsState {
    active: bool,
    run_delay: i32,
    power_out: i32,
    music_box: i32,
    max_music_box: i32,
    leap: i32,
    phase: u8,
    target_conn: Option<u32>,
}

/// Exact port of `AlexsMobs.isAprilFools()` (April 1st UTC/system calendar).
fn is_april_fools_date() -> bool {
    let Ok(dur) = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH) else {
        return false;
    };
    let z = (dur.as_secs() / 86_400) as i64 + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = (z - era * 146_097) as u64;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    month == 4 && day == 1
}

#[derive(Default, Clone, Copy)]
pub(crate) struct RattlesnakeRuntime {
    curl_time: i32,
    bite_tick: i32,
    loop_tick: i32,
    tongue_ticks: i32,
}

#[derive(Default, Clone)]
pub(crate) struct RaccoonRuntime {
    wash_pos: Option<[i32; 3]>,
    wash_ticks: i32,
    eat_water_timer: i32,
    egg_thrower: Option<[i32; 4]>,
    chest_pos: Option<[i32; 3]>,
    chest_open_ticks: i32,
    steal_cooldown: i32,
    pickup_cooldown: i32,
}

#[derive(Default, Clone, Copy)]
pub(crate) struct EagleRuntime {
    launch_time: i32,
    return_control_time: i32,
    tackle_cap_cooldown: i32,
    controlled_flag: bool,
    last_player_control_time: i32,
    target_yaw: f32,
    target_pitch: f32,
}

/// Per-world runtime timers for Alex's Mobs smooth animation transitions, aggro, and shedding.
#[derive(Default)]
pub(crate) struct AlexsMobsState {
    anim: HashMap<u32, AnimProgress>,
    next_shed_tick: HashMap<u32, i64>,
    honey_until_tick: HashMap<u32, i64>,
    stand_until_tick: HashMap<u32, i64>,
    hay_heal_tick: HashMap<u32, i64>,
    /// Grizzly Bear 100-tick eating animation: `(item_id, ticks_eaten, thrower_uuid)`.
    bear_eating: HashMap<u32, (String, i32, Option<[i32; 4]>)>,
    /// Bears that sat purely for eating (not command 2 stay), so they stand up when finished.
    bear_eat_forced_sit: HashSet<u32>,
    /// Grizzly Bear natural sit/stand timers `(idle_sit_ticks, max_sit_ticks, stand_ticks, max_stand_ticks)`.
    bear_posture_timers: HashMap<u32, (i32, i32, i32, i32)>,
    /// Grizzly Bear snow check timer (`snowTimer = 200 + nextInt(400)`).
    bear_snow_timer: HashMap<u32, i32>,
    /// Grizzly Bear Citadel keyframe animation: `(kind, elapsed_ticks)`.
    bear_anim_timer: HashMap<u32, (BearAnim, i32)>,
    /// Client-side last seen server anim sequence per mob (`ints[2] >> 8`).
    client_anim_seq: HashMap<u32, i32>,
    /// Monotonic sequence counter for triggering synced Citadel animations on clients.
    next_anim_seq: i32,
    /// Grizzly Bear beehive raid state: `(hive_pos, ticks_at_hive)`.
    beehive_raid: HashMap<u32, ([i32; 3], i32)>,
    /// Freddy bear April Fools (`GrizzlyBearAIAprilFools`) 5-phase sequence state.
    freddy_states: HashMap<u32, AprilFoolsState>,
    /// Roadrunner synced `ATTACK_TICK` (5 -> 0).
    roadrunner_attack_tick: HashMap<u32, i32>,
    /// Crow synced `ATTACK_TICK` (7 -> 0).
    crow_attack_tick: HashMap<u32, i32>,
    /// Crow last hurt age so hurt drops beak item cleanly once per hit.
    crow_last_hurt_age: HashMap<u32, i32>,
    /// Crow held item in beak + `held_item_time` ticks + thrower UUID.
    crow_beak_ticks: HashMap<u32, (i32, Option<[i32; 4]>)>,
    /// Crow circling time for `CrowAIFollowOwner` shoulder perch / melee / crop raid.
    crow_circle_ticks: HashMap<u32, i32>,
    /// Crow active crop raid target: `([x, y, z], circle_ticks)`.
    crow_crop_raid: HashMap<u32, ([i32; 3], i32)>,
    /// Wild Crow pumpkin fear countdown.
    crow_pumpkin_flee: HashMap<u32, i32>,
    /// Crow `AIWalkIdle` active target: `(flight_target, [x, y, z], ttl_ticks)`.
    crow_walk_idle: HashMap<u32, (bool, [f64; 3], i32)>,
    /// Pack 1 runtime maps:
    rattlesnake_runtime: HashMap<u32, RattlesnakeRuntime>,
    fly_nether_ticks: HashMap<u32, i32>,
    raccoon_runtime: HashMap<u32, RaccoonRuntime>,
    eagle_runtime: HashMap<u32, EagleRuntime>,
    blue_jay_blue_time: HashMap<u32, i32>,
    mosquito_drink_ticks: HashMap<u32, i32>,
    /// Falconry active FPV camera eagle & steering angles + forced chunk tickets:
    falconry_eagle: Option<u32>,
    falconry_yaw: f32,
    falconry_pitch: f32,
    falconry_tickets: HashSet<(i32, i32)>,
    death_looted: HashSet<u32>,
    boots_speed_active: bool,
    power_down_speed_active: bool,
    frontier_cap_speed_active: bool,
    fleet_footed_coyote: i32,
    fleet_footed_speed_active: bool,
    pub(crate) transmutation_table_pos: Option<[i32; 3]>,
    /// `TileEntityTransmutationTable.totalTransmuteCount` (`>= 1000` -> `alexsmobs:transmute_1000_items`).
    pub(crate) total_transmute_count: u32,
    /// Monotonic reroll sequence bumped on each transmutation (`TileEntityTransmutationTable.randomizeResults`).
    pub(crate) transmute_reroll_seq: u32,
    /// `BlockHummingbirdFeeder.CONTENTS` (`0`=empty, `1`=water, `2`=sweetener, `3`=nectar).
    pub(crate) hummingbird_feeder_contents: HashMap<[i32; 3], u8>,
    /// Tracks whether the player was standing on `alexsmobs:leafcutter_anthill` on the previous tick.
    pub(crate) was_on_anthill: bool,
    /// `RockyChestplateUtil`: active armadillo-roll countdown (`MAX_ROLL_TICKS = 30`) & start tick.
    pub(crate) rocky_rolling_ticks: i32,
    pub(crate) rocky_roll_timestamp: i64,
    /// `FlyingFishBootsUtil`: active water-launch glide countdown (`MIN_BOOST_TIME = 35`).
    pub(crate) flying_fish_boost_ticks: i32,
    /// `MessageMosquitoMountPlayer` / `MessageMosquitoDismount`: Crimson Mosquito latched onto player.
    pub(crate) crimson_mosquito_latched_id: Option<u32>,
    /// `MessageSetPupfishChunkOnClient`: Devil's Hole Pupfish home chunk coordinates.
    pub(crate) pupfish_chunk: Option<(i32, i32)>,
    /// `CommonConfig` & `BiomeConfig` (`ConfigHolder`) runtime parameters.
    pub(crate) common_config: systems::CommonConfig,
    #[allow(dead_code)]
    pub(crate) biome_config: systems::BiomeConfig,
}

#[derive(Clone)]
pub(crate) struct LivePlayerInfo {
    pub(crate) conn: Option<u32>,
    pub(crate) uuid: [i32; 4],
    pub(crate) pos: Vec3,
    pub(crate) crouching: bool,
    fall_flying: bool,
    pub(crate) survival: bool,
    riding: Option<u32>,
    last_hurt_mob: Option<(u32, i64)>,
}

fn is_grizzly_honey(item: &str) -> bool {
    matches!(
        item,
        "minecraft:honeycomb"
            | "minecraft:honey_bottle"
            | "minecraft:honey_block"
            | "minecraft:honeycomb_block"
    )
}

fn is_grizzly_food(item: &str) -> bool {
    // Exact 1:1 `AMTagRegistry.GRIZZLY_FOODSTUFFS`:
    // `#alexsmobs:grizzly_honey`, `minecraft:salmon`, `minecraft:bee_nest`, `minecraft:beetroot`.
    is_grizzly_honey(item)
        || matches!(
            item,
            "minecraft:salmon" | "minecraft:bee_nest" | "minecraft:beetroot"
        )
}

fn is_crow_edible(item: &str) -> bool {
    matches!(
        item,
        "minecraft:pumpkin_seeds"
            | "minecraft:wheat_seeds"
            | "minecraft:melon_seeds"
            | "minecraft:beetroot_seeds"
            | "minecraft:torchflower_seeds"
            | "minecraft:pitcher_pod"
            | "minecraft:bread"
            | "minecraft:sugar"
            | "minecraft:egg"
    )
}

fn is_crow_edible_stack(stack: &ItemStack, items: &horizon_client::items::Items) -> bool {
    is_crow_edible(&stack.item)
        || items.get(&stack.item).is_some_and(|d| d.food.is_some())
        || horizon_client::item_sync::food(stack, None).is_some()
}

impl Game<'_> {
    fn acting_owner_uuid(&self) -> [i32; 4] {
        self.lan_acting_uuid
            .map(horizon_client::lan::playerdata::uuid_ints)
            .or(self.level.player_uuid)
            .unwrap_or([0, 0, 0, 1])
    }

    pub(crate) fn collect_live_players(&self) -> Vec<LivePlayerInfo> {
        let mut out = Vec::new();
        if let Some(p) = self.player.as_ref() {
            out.push(LivePlayerInfo {
                conn: None,
                uuid: self.level.player_uuid.unwrap_or([0, 0, 0, 1]),
                pos: p.position,
                crouching: self.keys.held(Mapping::Sneak),
                fall_flying: p.fall_flying,
                survival: !self.creative && !self.spectator() && !p.health.dead_or_dying(),
                riding: self.riding,
                last_hurt_mob: self.combat.last_hurt_mob,
            });
        }
        if let Some(host) = self.lan.as_ref() {
            for g in &host.hub.guests {
                if !host.hub.here(g) || !g.loaded || g.dead || g.health <= 0.0 || g.is_fake() {
                    continue;
                }
                let mode = crate::game::game_mode::mode_from_id(g.game_mode);
                let survival = !matches!(
                    mode,
                    horizon_client::command::args::GameMode::Creative
                        | horizon_client::command::args::GameMode::Spectator
                );
                let last_hurt_mob = self
                    .guest_combat
                    .get(&g.conn)
                    .and_then(|c| c.last_hurt_mob);
                out.push(LivePlayerInfo {
                    conn: Some(g.conn),
                    uuid: horizon_client::lan::playerdata::uuid_ints(g.uuid),
                    pos: Vec3::new(g.position[0], g.position[1], g.position[2]),
                    crouching: g.sneaking,
                    fall_flying: g.fall_flying,
                    survival,
                    riding: g.vehicle,
                    last_hurt_mob,
                });
            }
        }
        out
    }

    pub(crate) fn emit_sound(&mut self, sound: &str, at: [f64; 3], volume: f32, pitch: f32) {
        if self.lan.is_some() {
            let level = self.level_ref(self.lend_epoch(), self.dim.key());
            let _ = self.level_play_sound(
                level,
                sound,
                at,
                mod_api::SoundSource::Neutral,
                volume,
                pitch,
            );
        }
        if self.player.is_some() && self.remote.is_none() {
            self.audio.play(sound, Some(at), volume, pitch);
        }
    }

    fn emit_particle(
        &mut self,
        kind: ParticleType,
        at: [f64; 3],
        spread: [f64; 3],
        speed: [f64; 3],
        count: i32,
    ) {
        let opts = ParticleOptions::simple(kind);
        if self.lan.is_some() {
            self.lan_send_particles(super::lan_particles::QueuedParticle {
                dimension: self.dim.id(),
                options: opts.clone(),
                state: None,
                at,
                spread,
                speed,
                count,
                randomization: 0,
            });
        }
        if self.player.is_some() && self.remote.is_none() {
            for _ in 0..count.max(1) {
                let ox = (self.world.random.next_double() * 2.0 - 1.0) * spread[0];
                let oy = self.world.random.next_double() * spread[1];
                let oz = (self.world.random.next_double() * 2.0 - 1.0) * spread[2];
                self.particles.add_with(
                    &opts,
                    [at[0] + ox, at[1] + oy, at[2] + oz],
                    speed,
                    false,
                    false,
                );
            }
        }
    }

    /// Opens the Alex's Mobs Animal Dictionary directly (optionally jumping to a creature's entry).
    pub(crate) fn open_animal_dictionary(&mut self, entity_id: Option<&str>) {
        let owned_name;
        let entry = match entity_id {
            Some("alexsmobs:grizzly_bear") => "grizzly_bear",
            Some("alexsmobs:roadrunner") => "roadrunner",
            Some("alexsmobs:crow") => "crow",
            other => match pack1::pack1_dictionary_entry(other) {
                Some(e) => e,
                None => match other.and_then(|id| id.strip_prefix("alexsmobs:")) {
                    Some(mob) => {
                        owned_name = mob.to_owned();
                        &owned_name
                    }
                    None => "root",
                },
            },
        };
        self.open_animal_dictionary_screen(entry);
    }

    /// Exact 1:1 `RecipeBisonUpgrade` (`alexsmobs:bison_upgrade`) & `RecipeMimicreamRepair`
    /// (`alexsmobs:mimicream_repair`) special crafting-grid recipes.
    pub(crate) fn try_alexs_mobs_special_craft(
        &self,
        grid: &[Option<ItemStack>],
        n: usize,
    ) -> Option<(String, ItemStack)> {
        // 1. `RecipeBisonUpgrade`: 1x `alexsmobs:bison_fur_block` + 1x non-furred boots (`EquipmentSlot.FEET`).
        if n * n >= 2 {
            let mut fur_count = 0usize;
            let mut boots: Option<&ItemStack> = None;
            let mut other = false;
            for stack in grid.iter().flatten() {
                if &*stack.item == "alexsmobs:bison_fur_block" {
                    fur_count += 1;
                } else if stack.item.ends_with("_boots")
                    || matches!(
                        &*stack.item,
                        "alexsmobs:roadrunner_boots" | "alexsmobs:flying_fish_boots"
                    )
                {
                    let already_furred = stack
                        .custom_data()
                        .and_then(|c| c.get(&horizon_core::nbt::JavaString::from("BisonFur")))
                        .is_some_and(|t| matches!(t, horizon_core::nbt::Tag::Byte(b) if *b != 0));
                    if !already_furred && boots.is_none() {
                        boots = Some(stack);
                    } else {
                        other = true;
                    }
                } else {
                    other = true;
                }
            }
            if !other && fur_count == 1 && let Some(b) = boots {
                let mut out = b.clone();
                out.count = 1;
                let mut cd = out.custom_data().cloned().unwrap_or_default();
                cd.insert(
                    horizon_core::nbt::JavaString::from("BisonFur"),
                    horizon_core::nbt::Tag::Byte(1),
                );
                let _ = out.set_custom_data(cd);
                return Some(("alexsmobs:bison_upgrade".to_owned(), out));
            }
        }

        // 2. `RecipeMimicreamRepair`: 3x3 grid with 8x `alexsmobs:mimicream` + 1x damageable item
        // -> duplicates item with `mending` stripped and full damage (`max_damage`), keeping original in grid.
        if n >= 3 && self.alexs_mobs.common_config.mimicream_repair {
            let mut mimicream = 0usize;
            let mut target: Option<&ItemStack> = None;
            let mut invalid = false;
            for stack in grid.iter().flatten() {
                if &*stack.item == "alexsmobs:mimicream" {
                    mimicream += 1;
                } else if let Some(info) = self.res.items().get(&stack.item)
                    && info.max_damage > 0
                    && target.is_none()
                {
                    target = Some(stack);
                } else {
                    invalid = true;
                }
            }
            if !invalid && mimicream >= 8 && let Some(src) = target {
                let mut out = src.clone();
                out.count = 1;
                let max_dmg = self
                    .res
                    .items()
                    .get(&out.item)
                    .map_or(1, |i| i.max_damage);
                out.damage = max_dmg;
                // Strip `minecraft:mending` per `RecipeMimicreamRepair.assemble`
                if out.data().is_some() {
                    out.data_mut()
                        .enchantments
                        .retain(|(k, _)| &**k != "minecraft:mending" && &**k != "mending");
                }
                return Some(("alexsmobs:mimicream_repair".to_owned(), out));
            }
        }
        None
    }

    /// Exact 1:1 `RecipeMimicreamRepair.getRemainingItems`: keeps the original damageable item in the grid.
    pub(crate) fn alexs_mobs_craft_remainders(
        &self,
        recipe: &str,
        grid: &[Option<ItemStack>],
    ) -> Option<Vec<Option<ItemStack>>> {
        if recipe != "alexsmobs:mimicream_repair" {
            return None;
        }
        let mut kept_once = false;
        let out = grid
            .iter()
            .map(|slot| {
                let s = slot.as_ref()?;
                if !kept_once
                    && &*s.item != "alexsmobs:mimicream"
                    && self
                        .res
                        .items()
                        .get(&s.item)
                        .is_some_and(|i| i.max_damage > 0)
                {
                    kept_once = true;
                    let mut copy = s.clone();
                    copy.count = 1;
                    Some(copy)
                } else {
                    self.crafting_remainder(s)
                }
            })
            .collect();
        Some(out)
    }

    /// Handles right-click use of Alex's Mobs items (Animal Dictionary, Bear Dust, Pack 1 items & Spawn Eggs).
    pub(crate) fn try_use_alexs_mobs_item(
        &mut self,
        block_hit: Option<&Hit>,
        stack: &ItemStack,
    ) -> crate::Result<bool> {
        if &*stack.item == "alexsmobs:cockroach_wing" || &*stack.item == "alexsmobs:tab_icon" {
            return Ok(false);
        }
        if &*stack.item == "alexsmobs:animal_dictionary" {
            self.open_animal_dictionary(None);
            self.swing_arm();
            self.award_stat("used", &stack.item, 1);
            return Ok(true);
        }
        if &*stack.item == "alexsmobs:bear_dust" {
            if self.cooldowns.is_on_cooldown("alexsmobs:bear_dust") {
                return Ok(true);
            }
            if let Some(p) = self.player.as_ref() {
                let at = [p.position.x, p.position.y + 1.0, p.position.z];
                let pitch = 0.9 + self.world.random.next_float() * 0.2;
                self.emit_sound("alexsmobs:bear_dust", at, 0.75, pitch);
            }
            self.add_cooldown("alexsmobs:bear_dust".into(), 3);
            self.award_stat("used", "alexsmobs:bear_dust", 1);
            self.swing_arm();
            return Ok(true);
        }
        if self.remote.is_none() && self.try_use_pack1_item(block_hit, stack)? {
            return Ok(true);
        }
        if self.remote.is_none() && self.try_use_pack2_to_4_item(block_hit, stack) {
            return Ok(true);
        }

        let owned_entity;
        let entity_id = match &*stack.item {
            "alexsmobs:spawn_egg_grizzly_bear" => "alexsmobs:grizzly_bear",
            "alexsmobs:spawn_egg_roadrunner" => "alexsmobs:roadrunner",
            "alexsmobs:spawn_egg_crow" => "alexsmobs:crow",
            "alexsmobs:spawn_egg_centipede" => "alexsmobs:centipede_head",
            other => match pack1::pack1_spawn_egg_entity(other) {
                Some(id) => id,
                None => match other.strip_prefix("alexsmobs:spawn_egg_") {
                    Some(mob) => {
                        owned_entity = format!("alexsmobs:{mob}");
                        if self.res.mob_types().contains_key(owned_entity.as_str()) {
                            &owned_entity
                        } else {
                            return Ok(false);
                        }
                    }
                    None => return Ok(false),
                },
            },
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
            // The placed mob's own ambient sound; a type without one stays silent.
            let idle = match entity_id {
                "alexsmobs:grizzly_bear" => "alexsmobs:grizzly_bear_idle",
                "alexsmobs:roadrunner" => "alexsmobs:roadrunner_idle",
                "alexsmobs:crow" => "alexsmobs:crow_idle",
                other => self
                    .res
                    .mob_types()
                    .get(other)
                    .map_or("", |kind| kind.sounds[0]),
            };
            if !idle.is_empty() {
                self.emit_sound(idle, [pos.x, pos.y, pos.z], 0.9, 1.0);
            }
            self.consume_held();
            self.swing_arm();
        }
        Ok(true)
    }

    /// Handles real right-click mechanics for Pack 2–4 Alex's Mobs items
    /// (weapons, grapples, carvers, locators, blasters, buckets, eggs, straddleboard).
    fn try_use_pack2_to_4_item(&mut self, block_hit: Option<&Hit>, stack: &ItemStack) -> bool {
        let item: &str = &stack.item;
        if self.cooldowns.is_on_cooldown(item) {
            return true;
        }
        // 1. Creature buckets: place creature cleanly at aimed block.
        let bucket_mob = match item {
            "alexsmobs:lobster_bucket" => Some("alexsmobs:lobster"),
            "alexsmobs:comb_jelly_bucket" => Some("alexsmobs:comb_jelly"),
            "alexsmobs:cosmic_cod_bucket" => Some("alexsmobs:cosmic_cod"),
            "alexsmobs:devils_hole_pupfish_bucket" => Some("alexsmobs:devils_hole_pupfish"),
            "alexsmobs:flying_fish_bucket" => Some("alexsmobs:flying_fish"),
            "alexsmobs:frilled_shark_bucket" => Some("alexsmobs:frilled_shark"),
            "alexsmobs:mimic_octopus_bucket" => Some("alexsmobs:mimic_octopus"),
            "alexsmobs:platypus_bucket" => Some("alexsmobs:platypus"),
            "alexsmobs:small_catfish_bucket"
            | "alexsmobs:medium_catfish_bucket"
            | "alexsmobs:large_catfish_bucket" => Some("alexsmobs:catfish"),
            "alexsmobs:stradpole_bucket" => Some("alexsmobs:stradpole"),
            "alexsmobs:terrapin_bucket" => Some("alexsmobs:terrapin"),
            "alexsmobs:triops_bucket" => Some("alexsmobs:triops"),
            "alexsmobs:mudskipper_bucket" => Some("alexsmobs:mudskipper"),
            "alexsmobs:straddleboard" => Some("alexsmobs:straddleboard"),
            _ => None,
        };
        if let Some(mob_id) = bucket_mob {
            let Some(hit) = block_hit else {
                return false;
            };
            let sp = hit.beside();
            let pos = Vec3::new(sp[0] as f64 + 0.5, sp[1] as f64 + 0.05, sp[2] as f64 + 0.5);
            if self.spawn_alexs_mob_at(mob_id, pos, false) {
                // Exact 1:1 `ItemStraddleboard.use`: copy board stack enchantments onto the entity
                // (`lavawax`, `serpentfriend`, `board_return`, `straddle_jump`).
                if mob_id == "alexsmobs:straddleboard"
                    && let Some(m) = self.mobs.last_mut()
                {
                    m.extra.ints[0] = stack.enchantment_level("alexsmobs:lavawax") as i32;
                    m.extra.ints[1] = stack.enchantment_level("alexsmobs:serpentfriend") as i32;
                    m.extra.ints[2] = stack.enchantment_level("alexsmobs:board_return") as i32;
                    m.extra.ints[3] = stack.enchantment_level("alexsmobs:straddle_jump") as i32;
                    if !self.creative {
                        self.consume_held();
                    }
                } else {
                    self.emit_sound("minecraft:item.bucket.empty_fish", [pos.x, pos.y, pos.z], 0.9, 1.0);
                    if !self.creative
                        && let Some(held) = self.held_mut().as_mut()
                    {
                        *held = ItemStack::new("minecraft:bucket", 1);
                    }
                }
                self.swing_arm();
            }
            return true;
        }

        let Some(eye) = self.eye_position() else {
            return false;
        };
        let yaw_r = self.yaw.to_radians();
        let pitch_r = self.pitch.to_radians();
        let dir = [
            -f64::from(yaw_r.sin() * pitch_r.cos()),
            -f64::from(pitch_r.sin()),
            f64::from(yaw_r.cos() * pitch_r.cos()),
        ];
        let raycast_mob = |mobs: &[Mob], max_dist: f64, radius_pad: f64| -> Option<(usize, f64)> {
            let mut best: Option<(usize, f64)> = None;
            for (i, m) in mobs.iter().enumerate() {
                if !m.alive() || m.removed {
                    continue;
                }
                let cx = m.position.x - eye[0];
                let cy = (m.position.y + m.kind.height * 0.5) - eye[1];
                let cz = m.position.z - eye[2];
                let proj = cx * dir[0] + cy * dir[1] + cz * dir[2];
                if proj < 0.4 || proj > max_dist {
                    continue;
                }
                let px = cx - dir[0] * proj;
                let py = cy - dir[1] * proj;
                let pz = cz - dir[2] * proj;
                let r = (m.kind.width.max(m.kind.height) * 0.65 + radius_pad).max(0.75);
                if px * px + py * py + pz * pz <= r * r && best.is_none_or(|(_, d)| proj < d) {
                    best = Some((i, proj));
                }
            }
            best
        };

        match item {
            "alexsmobs:dimensional_carver" | "alexsmobs:shattered_dimensional_carver" => {
                // Exact 1:1 `ItemDimensionalCarver` (`durability 20`, respawn destination, lifespan `1200`,
                // `GLASS_BREAK` pitch `0.5`, cooldown `200`) & `ItemShatteredDimensionalCarver`
                // (`durability 4`, shattered rift, lifespan `2000`, cooldown `200`).
                let is_shattered = item == "alexsmobs:shattered_dimensional_carver";
                let max_dur = if is_shattered { 4 } else { 20 };
                if stack.damage >= max_dur {
                    return false;
                }
                let portal_pos = Vec3::new(
                    eye[0] + dir[0] * 1.5,
                    eye[1] + dir[1] * 1.5,
                    eye[2] + dir[2] * 1.5,
                );
                let _ = self.spawn_alexs_mob_at("alexsmobs:void_portal", portal_pos, false);
                if let Some(portal) = self.mobs.last_mut()
                    && portal.kind.id == "alexsmobs:void_portal"
                {
                    portal.extra.flag = is_shattered;
                    portal.extra.ints[0] = if is_shattered { 2000 } else { 1200 };
                }
                let dest = if !is_shattered {
                    let [sx, sy, sz] = self
                        .respawn_config
                        .map(|c| c.pos)
                        .or(self.level.world_spawn)
                        .unwrap_or([0, 70, 0]);
                    [f64::from(sx) + 0.5, f64::from(sy + 2), f64::from(sz) + 0.5]
                } else {
                    let mut target = [eye[0], eye[1], eye[2]];
                    for step in 1..=24 {
                        let nx = eye[0] + dir[0] * f64::from(step);
                        let ny = eye[1] + dir[1] * f64::from(step);
                        let nz = eye[2] + dir[2] * f64::from(step);
                        let st = self
                            .world
                            .block(nx.floor() as i32, ny.floor() as i32, nz.floor() as i32);
                        if self.res.facts().get(st).legacy_solid {
                            break;
                        }
                        target = [nx, ny, nz];
                    }
                    target
                };
                if let Some(p) = self.player.as_mut() {
                    p.position = Vec3::new(dest[0], dest[1], dest[2]);
                    p.fall_distance = 0.0;
                }
                self.spawn_mob_particles(ParticleType::Portal, dest, 0.5, 24);
                self.emit_sound("minecraft:block.glass.break", eye, 1.0, 0.5);
                self.emit_sound("alexsmobs:void_portal_open", dest, 1.0, 1.0);
                if !self.creative {
                    self.damage_held(1);
                }
                self.add_cooldown(item.into(), 200);
                self.swing_arm();
                true
            }
            "alexsmobs:squid_grapple" => {
                // Exact 1:1 `ItemSquidGrapple.releaseUsing`: blocked while fall-flying,
                // durability `450` (`hurtAndBreak(1)`), `alexsmobs:giant_squid_tentacle`.
                if self.player.as_ref().is_some_and(|p| p.fall_flying) {
                    return false;
                }
                let mut hit_pt = [eye[0] + dir[0] * 14.0, eye[1] + dir[1] * 14.0, eye[2] + dir[2] * 14.0];
                let mut anchored = false;
                for step in 1..=24 {
                    let x = eye[0] + dir[0] * f64::from(step);
                    let y = eye[1] + dir[1] * f64::from(step);
                    let z = eye[2] + dir[2] * f64::from(step);
                    let st = self.world.block(x.floor() as i32, y.floor() as i32, z.floor() as i32);
                    if self.res.facts().get(st).legacy_solid {
                        hit_pt = [x, y, z];
                        anchored = true;
                        break;
                    }
                }
                let pitch = 1.0 + (self.world.random.next_float() - self.world.random.next_float()) * 0.2;
                if anchored {
                    if let Some(p) = self.player.as_mut() {
                        p.velocity.x = dir[0] * 1.25;
                        p.velocity.y = (dir[1] * 1.15 + 0.35).clamp(-0.8, 1.25);
                        p.velocity.z = dir[2] * 1.25;
                        p.fall_distance = 0.0;
                    }
                    self.spawn_mob_particles(ParticleType::Splash, hit_pt, 0.3, 12);
                    self.emit_sound("alexsmobs:giant_squid_tentacle", hit_pt, 1.0, pitch);
                } else {
                    self.emit_sound("alexsmobs:giant_squid_tentacle", eye, 1.0, pitch);
                }
                if !self.creative {
                    self.damage_held(1);
                }
                self.swing_arm();
                true
            }
            "alexsmobs:vine_lasso" => {
                // Exact 1:1 `ItemVineLasso.releaseUsing`: consumes 1 lasso on release (`stack.shrink(1)`),
                // pulls hooked mob without dealing damage, `alexsmobs:vine_lasso`.
                let pitch = 1.0 + (self.world.random.next_float() - self.world.random.next_float()) * 0.2;
                if let Some((idx, dist)) = raycast_mob(&self.mobs, 16.0, 0.4) {
                    let mpos = self.mobs[idx].position;
                    let at = [mpos.x, mpos.y + 0.8, mpos.z];
                    if let Some(m) = self.mobs.get_mut(idx) {
                        let pull = 0.85;
                        m.velocity.x += ((eye[0] - mpos.x) / dist.max(1.0)) * pull;
                        m.velocity.y += 0.32;
                        m.velocity.z += ((eye[2] - mpos.z) / dist.max(1.0)) * pull;
                    }
                    self.spawn_mob_particles(ParticleType::Crit, at, 0.25, 6);
                    self.emit_sound("alexsmobs:vine_lasso", at, 1.0, pitch);
                } else {
                    self.emit_sound("alexsmobs:vine_lasso", eye, 1.0, pitch);
                }
                if !self.creative {
                    self.consume_held();
                }
                self.swing_arm();
                true
            }
            "alexsmobs:hemolymph_blaster" => {
                // Exact 1:1 `ItemHemolymphBlaster` (`durability 150`, reloads from `alexsmobs:hemolymph_sac`
                // with `20`t cooldown; fires `EntityHemolymph` = `7.0` dmg, `LAVA_POP` pitch `0.5 ± 0.2`).
                if stack.damage >= 149 {
                    let reloaded = if self.creative {
                        true
                    } else if let Some(slot) = self.inventory_find("alexsmobs:hemolymph_sac") {
                        self.inventory_consume_slot(slot, 1);
                        true
                    } else {
                        false
                    };
                    if reloaded {
                        if let Some(held) = self.held_mut().as_mut() {
                            held.damage = 0;
                        }
                        self.add_cooldown(item.into(), 20);
                        self.swing_arm();
                    }
                    return true;
                }
                for step in 1..=12 {
                    let t = f64::from(step) * (22.0 / 12.0);
                    self.spawn_mob_particles(
                        ParticleType::DamageIndicator,
                        [eye[0] + dir[0] * t, eye[1] - 0.1 + dir[1] * t, eye[2] + dir[2] * t],
                        0.15,
                        2,
                    );
                }
                if let Some((idx, _)) = raycast_mob(&self.mobs, 22.0, 0.6) {
                    let at = [self.mobs[idx].position.x, self.mobs[idx].position.y + 0.8, self.mobs[idx].position.z];
                    let source = self.attack_source(eye);
                    let _ = self.hurt_by_player(idx, 7.0, source);
                    self.spawn_mob_particles(ParticleType::DamageIndicator, at, 0.35, 8);
                }
                let pitch = 0.5 + (self.world.random.next_float() - self.world.random.next_float()) * 0.2;
                self.emit_sound("minecraft:block.lava.pop", eye, 1.0, pitch);
                if !self.creative
                    && let Some(held) = self.held_mut().as_mut()
                {
                    held.damage = (held.damage + 1).min(149);
                }
                self.swing_arm();
                true
            }
            "alexsmobs:stink_ray" => {
                // Exact 1:1 `ItemStinkRay` (`durability 5`, reloads from `alexsmobs:stink_bottle`
                // returning `minecraft:glass_bottle`; fires `EntityFart` = `0.0` dmg + `nausea` `300`t).
                if stack.damage >= 4 {
                    let reloaded = if self.creative {
                        true
                    } else if let Some(slot) = self.inventory_find("alexsmobs:stink_bottle") {
                        self.inventory_consume_slot(slot, 1);
                        self.give_or_drop(ItemStack::new("minecraft:glass_bottle", 1));
                        true
                    } else {
                        false
                    };
                    if reloaded {
                        if let Some(held) = self.held_mut().as_mut() {
                            held.damage = 0;
                        }
                        self.swing_arm();
                    }
                    return true;
                }
                for step in 1..=10 {
                    let t = f64::from(step);
                    self.spawn_mob_particles(
                        ParticleType::Smoke,
                        [eye[0] + dir[0] * t, eye[1] - 0.1 + dir[1] * t, eye[2] + dir[2] * t],
                        0.15,
                        2,
                    );
                }
                if let Some((idx, _)) = raycast_mob(&self.mobs, 10.0, 0.6) {
                    let at = [self.mobs[idx].position.x, self.mobs[idx].position.y + 0.8, self.mobs[idx].position.z];
                    if let Some(m) = self.mobs.get_mut(idx) {
                        m.velocity.x += dir[0] * 0.45;
                        m.velocity.y += 0.22;
                        m.velocity.z += dir[2] * 0.45;
                        m.add_effect("nausea", 300, 0);
                    }
                    self.spawn_mob_particles(ParticleType::Smoke, at, 0.35, 10);
                }
                let pitch = 0.9 + (self.world.random.next_float() - self.world.random.next_float()) * 0.2;
                self.emit_sound("alexsmobs:stink_ray", eye, 1.0, pitch);
                if !self.creative
                    && let Some(held) = self.held_mut().as_mut()
                {
                    held.damage = (held.damage + 1).min(4);
                }
                self.swing_arm();
                true
            }
            "alexsmobs:pocket_sand" => {
                // Exact 1:1 `ItemPocketSand` (`durability 220`, consumes 1 `#minecraft:sand` ammo from
                // inventory + `hurtAndBreak(1)`, `SAND_BREAK`, cooldown `2`, `EntitySandShot`:
                // `2.5` dmg + `blindness` `100`t).
                let ammo_slot = if self.creative {
                    None
                } else {
                    self.inventory_find("minecraft:sand")
                        .or_else(|| self.inventory_find("minecraft:red_sand"))
                        .or_else(|| self.inventory_find("minecraft:suspicious_sand"))
                };
                if !self.creative && ammo_slot.is_none() {
                    return true;
                }
                for step in 1..=7 {
                    let t = f64::from(step);
                    self.spawn_mob_particles(
                        ParticleType::Cloud,
                        [eye[0] + dir[0] * t, eye[1] - 0.1 + dir[1] * t, eye[2] + dir[2] * t],
                        0.15,
                        2,
                    );
                }
                if let Some((idx, _)) = raycast_mob(&self.mobs, 7.0, 0.6) {
                    let at = [self.mobs[idx].position.x, self.mobs[idx].position.y + 0.8, self.mobs[idx].position.z];
                    let source = self.attack_source(eye);
                    let _ = self.hurt_by_player(idx, 2.5, source);
                    if let Some(m) = self.mobs.get_mut(idx) {
                        m.add_effect("blindness", 100, 0);
                    }
                    self.spawn_mob_particles(ParticleType::Cloud, at, 0.35, 8);
                }
                let pitch = 0.4 + (self.world.random.next_float() * 0.4 + 0.8);
                self.emit_sound("minecraft:block.sand.break", eye, 0.5, pitch);
                if let Some(slot) = ammo_slot {
                    self.inventory_consume_slot(slot, 1);
                    self.damage_held(1);
                }
                self.add_cooldown(item.into(), 2);
                self.swing_arm();
                true
            }
            "alexsmobs:echolocator" | "alexsmobs:endolocator" | "alexsmobs:pupfish_locator" => {
                // Exact 1:1 `ItemEcholocator.java`:
                // - `endolocator`: finds nearest `minecraft:end_portal_frame` (`AMPointOfInterestRegistry.END_PORTAL_FRAME`).
                // - `pupfish_locator`: directs toward saved `AMWorldData.pupfishChunk`.
                // - `echolocator`: probes up to 256 samples for dark cave air (`is_air && sky_light == 0 && block_light < 4`).
                // Sound `alexsmobs:cachalot_whale_click` (vol 1.0, pitch 1.0), cooldown 5 ticks.
                let px = eye[0].floor() as i32;
                let py = eye[1].floor() as i32;
                let pz = eye[2].floor() as i32;
                let target_pos: Option<[i32; 3]> = match item {
                    "alexsmobs:endolocator" => {
                        let facts = self.res.facts();
                        let mut best: Option<(i32, [i32; 3])> = None;
                        for dx in (-32i32..=32).step_by(2) {
                            for dy in (-16i32..=16).step_by(2) {
                                for dz in (-32i32..=32).step_by(2) {
                                    let st = self.world.block(px + dx, py + dy, pz + dz);
                                    if &*facts.get(st).name == "minecraft:end_portal_frame" {
                                        let d2 = dx * dx + dy * dy + dz * dz;
                                        if best.is_none_or(|(bd, _)| d2 < bd) {
                                            best = Some((d2, [px + dx, py + dy, pz + dz]));
                                        }
                                    }
                                }
                            }
                        }
                        best.map(|(_, p)| p)
                    }
                    "alexsmobs:pupfish_locator" => self.alexs_mobs.pupfish_chunk.map(|(cx, cz)| {
                        [cx * 16 + 8, py, cz * 16 + 8]
                    }),
                    _ => {
                        let facts = self.res.facts();
                        let mut found = None;
                        for _ in 0..256 {
                            let ox = self.world.random.next_int_bound(64).unwrap_or(0) - 32;
                            let oy = self.world.random.next_int_bound(32).unwrap_or(0) - 32;
                            let oz = self.world.random.next_int_bound(64).unwrap_or(0) - 32;
                            let cx = px + ox;
                            let cy = py + oy;
                            let cz = pz + oz;
                            if facts.is_air(self.world.block(cx, cy, cz)) {
                                let light = self.world.light(cx, cy, cz);
                                if (light >> 4) == 0 && (light & 0x0F) < 4 {
                                    found = Some([cx, cy, cz]);
                                    break;
                                }
                            }
                        }
                        found
                    }
                };
                if let Some(tp) = target_pos {
                    let dx = (tp[0] as f64 + 0.5) - eye[0];
                    let dy = (tp[1] as f64 + 0.5) - eye[1];
                    let dz = (tp[2] as f64 + 0.5) - eye[2];
                    let len = (dx * dx + dy * dy + dz * dz).sqrt().max(0.1);
                    for step in 1..=4 {
                        let t = f64::from(step) * 1.1;
                        self.spawn_mob_particles(
                            ParticleType::SculkChargePop,
                            [
                                eye[0] + (dx / len) * t,
                                eye[1] + (dy / len) * t,
                                eye[2] + (dz / len) * t,
                            ],
                            0.12,
                            2,
                        );
                    }
                    self.emit_sound("alexsmobs:cachalot_whale_click", eye, 1.0, 1.0);
                    let key = format!("item.{}", item.replace(':', "."));
                    let tr = horizon_client::lang::get(&key);
                    let label = if tr.is_empty() || tr == key {
                        item.to_owned()
                    } else {
                        tr
                    };
                    self.send_overlay_message(horizon_client::text::Text::literal(format!(
                        "{label}: {:.0}m",
                        len
                    )));
                }
                self.add_cooldown(item.into(), 5);
                self.swing_arm();
                true
            }
            "alexsmobs:emu_egg" => {
                // Exact 1:1 `ItemAnimalEgg` -> `EntityEmuEgg.onHit`:
                // Throwable in mid-air or onto block (`SoundEvents.EGG_THROW`),
                // 1/8 chance to hatch 1 baby Emu (1/32 for 4; variant 2 = 1/50, variant 1 = 1/3).
                let pos = block_hit
                    .map(|hit| {
                        let sp = hit.beside();
                        Vec3::new(sp[0] as f64 + 0.5, sp[1] as f64 + 0.1, sp[2] as f64 + 0.5)
                    })
                    .unwrap_or_else(|| {
                        Vec3::new(
                            eye[0] + dir[0] * 4.5,
                            (eye[1] + dir[1] * 4.5).max(1.0),
                            eye[2] + dir[2] * 4.5,
                        )
                    });
                let pitch = 0.4 / (self.world.random.next_float() * 0.4 + 0.8);
                self.emit_sound("minecraft:entity.egg.throw", eye, 0.5, pitch);
                self.spawn_mob_particles(ParticleType::Crit, [pos.x, pos.y + 0.2, pos.z], 0.25, 8);
                if self.world.random.next_int_bound(8).unwrap_or(1) == 0 {
                    let count = if self.world.random.next_int_bound(32).unwrap_or(1) == 0 {
                        4
                    } else {
                        1
                    };
                    for _ in 0..count {
                        if self.spawn_alexs_mob_at("alexsmobs:emu", pos, true)
                            && let Some(m) = self.mobs.last_mut()
                        {
                            let variant = if self.world.random.next_int_bound(50).unwrap_or(1) == 0 {
                                2
                            } else if self.world.random.next_int_bound(3).unwrap_or(1) == 0 {
                                1
                            } else {
                                0
                            };
                            m.extra.variant = variant;
                        }
                    }
                    self.emit_sound("alexsmobs:emu_idle", [pos.x, pos.y, pos.z], 0.9, 1.2);
                }
                if !self.creative {
                    self.consume_held();
                }
                self.swing_arm();
                true
            }
            "alexsmobs:mysterious_worm" => {
                // Exact 1:1 `ItemMysteriousWorm.java`: NO right-click summon; only summons
                // `alexsmobs:void_worm` when dropped below `y < -60` in `minecraft:the_end`
                // (`onEntityItemUpdate`, handled in `tick_alexs_mobs_potion_effects`).
                false
            }
            "alexsmobs:enderiophage_rocket" => {
                // Exact 1:1 `ItemEnderiophageRocket`: `use()` ONLY boosts while `isFallFlying()`
                // (Elytra firework boost); `useOn(block)` launches a firework rocket from the block face.
                let fall_flying = self.player.as_ref().is_some_and(|p| p.fall_flying);
                if fall_flying {
                    if let Some(p) = self.player.as_mut() {
                        p.velocity.x += dir[0] * 1.2;
                        p.velocity.y = (p.velocity.y + dir[1] * 0.9 + 0.45).clamp(-0.4, 1.3);
                        p.velocity.z += dir[2] * 1.2;
                    }
                    if !self.creative {
                        self.consume_held();
                    }
                    self.spawn_mob_particles(ParticleType::Portal, eye, 0.5, 20);
                    self.emit_sound("minecraft:entity.firework_rocket.launch", eye, 3.0, 1.0);
                    self.swing_arm();
                    true
                } else if let Some(hit) = block_hit {
                    let sp = hit.beside();
                    let at = [f64::from(sp[0]) + 0.5, f64::from(sp[1]) + 0.5, f64::from(sp[2]) + 0.5];
                    if !self.creative {
                        self.consume_held();
                    }
                    self.spawn_mob_particles(ParticleType::Portal, at, 0.5, 24);
                    self.emit_sound("minecraft:entity.firework_rocket.launch", at, 3.0, 1.0);
                    self.swing_arm();
                    true
                } else {
                    false
                }
            }
            "alexsmobs:potted_flutter" => {
                // Exact 1:1 `ItemFlutterPot.useOn`: spawns adult `alexsmobs:flutter` & plays `BUCKET_EMPTY_FISH`.
                let Some(hit) = block_hit else {
                    return false;
                };
                let sp = hit.beside();
                let pos = Vec3::new(sp[0] as f64 + 0.5, sp[1] as f64 + 0.1, sp[2] as f64 + 0.5);
                if self.spawn_alexs_mob_at("alexsmobs:flutter", pos, false) {
                    if !self.creative {
                        self.consume_held();
                    }
                    self.emit_sound("minecraft:item.bucket.empty_fish", [pos.x, pos.y, pos.z], 1.0, 1.0);
                }
                self.swing_arm();
                true
            }
            "alexsmobs:stink_bottle" => {
                // Exact 1:1 `ItemStinkBottle extends AMBlockItem(AMBlockRegistry.SKUNK_SPRAY)`:
                // places `alexsmobs:skunk_spray` block & returns `minecraft:glass_bottle` (NO AoE damage!).
                let Some(hit) = block_hit else {
                    return false;
                };
                let sp = hit.beside();
                if self.world.shape.contains_y(sp[1])
                    && self.res.facts().is_air(self.world.block(sp[0], sp[1], sp[2]))
                    && let Some(spray) = self.pack.assets.registry.default_state("alexsmobs:skunk_spray")
                {
                    let _ = self.level_set(sp, spray);
                    if !self.creative {
                        self.consume_held();
                    }
                    self.give_or_drop(ItemStack::new("minecraft:glass_bottle", 1));
                    self.emit_sound(
                        "alexsmobs:skunk_spray",
                        [f64::from(sp[0]) + 0.5, f64::from(sp[1]) + 0.5, f64::from(sp[2]) + 0.5],
                        0.9,
                        1.0,
                    );
                    self.swing_arm();
                    return true;
                }
                false
            }
            "alexsmobs:shield_of_the_deep" | "alexsmobs:skelewag_sword" => {
                // Exact 1:1 `ItemShieldOfTheDeep` & `ItemSkelewagSword`: both carry native
                // `minecraft:blocks_attacks` for vanilla shield-blocking (`UseAnim.BLOCK`, 72000t).
                false
            }
            "alexsmobs:leafcutter_ant_pupa" => {
                // Exact 1:1 `ItemLeafcutterPupa.useOn`: converts two stacked dirt/grass/podzol/mud blocks
                // (`LEAFCUTTER_PUPA_USABLE_ON`) into `leafcutter_anthill` + `leafcutter_ant_chamber`,
                // plays `AXE_STRIP`, and spawns a colony of 3 Leafcutter Ants (1 Queen + 2 Workers).
                let Some(h) = block_hit else {
                    return false;
                };
                let is_usable_soil = |name: &str| {
                    matches!(
                        name,
                        "minecraft:dirt"
                            | "minecraft:grass_block"
                            | "minecraft:podzol"
                            | "minecraft:coarse_dirt"
                            | "minecraft:rooted_dirt"
                            | "minecraft:mud"
                            | "minecraft:mycelium"
                    )
                };
                let top_ok = {
                    let st = self.world.block(h.pos[0], h.pos[1], h.pos[2]);
                    is_usable_soil(&self.res.facts().get(st).name)
                };
                let below_ok = {
                    let st = self.world.block(h.pos[0], h.pos[1] - 1, h.pos[2]);
                    is_usable_soil(&self.res.facts().get(st).name)
                };
                if top_ok && below_ok {
                    let anthill = self
                        .pack
                        .assets
                        .registry
                        .default_state("alexsmobs:leafcutter_anthill");
                    let chamber = self
                        .pack
                        .assets
                        .registry
                        .default_state("alexsmobs:leafcutter_ant_chamber");
                    if let (Some(hill_st), Some(cham_st)) = (anthill, chamber) {
                        self.with_level(|b, level, ticks| {
                            b.set_block(
                                level,
                                ticks,
                                horizon_core::position::BlockPos::new(h.pos[0], h.pos[1], h.pos[2]),
                                hill_st,
                                11,
                            );
                            b.set_block(
                                level,
                                ticks,
                                horizon_core::position::BlockPos::new(
                                    h.pos[0],
                                    h.pos[1] - 1,
                                    h.pos[2],
                                ),
                                cham_st,
                                11,
                            );
                        });
                    }
                    let pos = Vec3::new(
                        h.pos[0] as f64 + 0.5,
                        h.pos[1] as f64 + 1.05,
                        h.pos[2] as f64 + 0.5,
                    );
                    for k in 0..3 {
                        if self.spawn_alexs_mob_at("alexsmobs:leafcutter_ant", pos, false)
                            && let Some(ant) = self.mobs.last_mut()
                        {
                            ant.extra.variant = if k == 0 { 1 } else { 0 };
                        }
                    }
                    if !self.creative {
                        self.consume_held();
                    }
                    self.emit_sound("minecraft:item.axe.strip", [pos.x, pos.y, pos.z], 1.0, 1.0);
                    self.swing_arm();
                    return true;
                }
                false
            }
            // Note: `fish_oil` (`minecraft:consumable`: 40t drink -> `alexsmobs:oiled` 1200t + `glass_bottle`)
            // and `rainbow_jelly` (`minecraft:food` + `interactLivingEntity`) use native vanilla eating/drinking;
            // `mimicream`, `bison_fur`, `lava_bottle`, `poison_bottle`, `komodo_spit_bottle`, `warped_mixture`,
            // `ghostly_pickaxe`, `pigshoes`, and `chorus_on_a_stick` have no right-click `use()` in Java.
            _ => false,
        }
    }

    /// Spawns an Alex's Mobs entity directly at `pos`.
    pub(crate) fn spawn_alexs_mob_at(&mut self, entity_id: &str, pos: Vec3, baby: bool) -> bool {
        let Some(kind) = self.res.mob_types().get(entity_id).cloned() else {
            return false;
        };
        self.next_entity += 1;
        let id = self.next_entity;
        let yaw = self.world.random.next_float() * 360.0;
        let mut mob = Mob::new(id, kind, pos, yaw);
        mob.head_yaw = yaw;
        mob.body_yaw = yaw;
        mob.previous_head_yaw = yaw;
        mob.previous_body_yaw = yaw;
        if baby {
            mob.extra.age = -24000;
        }
        if entity_id == "alexsmobs:grizzly_bear" {
            mob.extra.ints[5] = 24000 + self.world.random.next_int_bound(24000).unwrap_or(12000);
        }
        if entity_id == "alexsmobs:roadrunner" {
            mob.extra.ints[5] = 24000 + self.world.random.next_int_bound(24000).unwrap_or(12000);
            if self.world.random.next_int_bound(25).unwrap_or(1) == 0 {
                mob.extra.flag = true; // rare natural Meep variant
            }
        }
        self.init_pack1_mob_spawn(entity_id, &mut mob);
        self.mobs.push(mob);
        true
    }

    pub(crate) fn spawn_mob_particles(&mut self, kind: ParticleType, center: [f64; 3], spread: f64, count: usize) {
        self.emit_particle(
            kind,
            center,
            [spread, spread, spread],
            [0.0, 0.04, 0.0],
            count as i32,
        );
    }

    /// Right-click interaction on an Alex's Mobs creature (or any mob with `alexsmobs:rainbow_jelly`).
    pub(crate) fn interact_alexs_mob(&mut self, mob_id: u32) -> crate::Result<bool> {
        let Some(idx) = self.mobs.iter().position(|m| m.id == mob_id && m.alive()) else {
            return Ok(false);
        };
        let held_item = self.held().map(|s| s.item.to_string()).unwrap_or_default();

        // Exact 1:1 `ItemRainbowJelly.interactLivingEntity`: works on ANY living mob,
        // plays `SoundEvents.SLIME_SQUISH_SMALL`, consumes 1 jelly in survival.
        if held_item == "alexsmobs:rainbow_jelly" {
            if self.remote.is_some() {
                return Ok(true);
            }
            let at = [
                self.mobs[idx].position.x,
                self.mobs[idx].position.y + 0.6,
                self.mobs[idx].position.z,
            ];
            if self.mobs[idx].extra.variant == 0 {
                self.mobs[idx].extra.variant = 1;
            }
            if !self.creative {
                self.consume_held();
            }
            self.spawn_mob_particles(ParticleType::ItemSlime, at, 0.35, 7);
            self.emit_sound("minecraft:entity.slime.squish_small", at, 1.0, 1.0);
            self.swing_arm();
            return Ok(true);
        }

        if !self.mobs[idx].kind.id.starts_with("alexsmobs:") {
            return Ok(false);
        }
        let kind_id = self.mobs[idx].kind.id.clone();

        // Holding Animal Dictionary and right-clicking a creature opens its encyclopedia chapter!
        if held_item == "alexsmobs:animal_dictionary" {
            self.open_animal_dictionary(Some(&kind_id));
            self.swing_arm();
            self.award_stat("used", "alexsmobs:animal_dictionary", 1);
            return Ok(true);
        }

        if self.remote.is_some() {
            return Ok(true);
        }

        let sneaking = self.keys.held(Mapping::Sneak);
        let at = [
            self.mobs[idx].position.x,
            self.mobs[idx].position.y + 0.6,
            self.mobs[idx].position.z,
        ];

        match kind_id.as_str() {
            "alexsmobs:grizzly_bear" => {
                // 1. Exact `EntityGrizzlyBear.mobInteract`: `Items.SNOW` sets Snowy + SnowPerm; Shovel clears without snowball drop.
                if held_item == "minecraft:snow" && !self.mobs[idx].extra.flag2 {
                    self.mobs[idx].extra.flag2 = true;
                    self.mobs[idx].extra.ints[3] = 1; // SnowPerm
                    self.consume_held();
                    self.emit_sound("minecraft:block.snow.place", at, 0.9, 1.0);
                    self.swing_arm();
                    return Ok(true);
                }
                if held_item.ends_with("_shovel") && self.mobs[idx].extra.flag2 {
                    self.mobs[idx].extra.flag2 = false;
                    self.mobs[idx].extra.ints[3] = 0; // SnowPerm cleared
                    if !self.creative {
                        self.damage_held(1);
                    }
                    self.emit_sound("minecraft:block.snow.break", at, 0.9, 1.0);
                    self.swing_arm();
                    return Ok(true);
                }
                // 2. `isFood`: tamed bears breed via right-click `minecraft:salmon` (wild bears eat only dropped items).
                let can_breed = self.mobs[idx].extra.tame
                    && held_item == "minecraft:salmon"
                    && !self.mobs[idx].is_baby()
                    && self.mobs[idx].extra.in_love <= 0
                    && self.mobs[idx].extra.age == 0;
                if can_breed {
                    self.mobs[idx].extra.in_love = 600;
                    self.consume_held();
                    self.spawn_mob_particles(ParticleType::Heart, at, 0.5, 7);
                    self.swing_arm();
                    return Ok(true);
                }
                // 3. Tamed Grizzly Bear: right-click to mount/ride; Shift+right-click cycles commands!
                if self.mobs[idx].extra.tame {
                    if !sneaking && !self.mobs[idx].is_baby() {
                        self.mobs[idx].extra.sitting = false;
                        self.mobs[idx].extra.sitting_pose = false;
                        self.start_riding(mob_id);
                        self.swing_arm();
                        return Ok(true);
                    } else {
                        let cmd = (self.mobs[idx].extra.counter + 1).rem_euclid(3);
                        self.mobs[idx].extra.counter = cmd;
                        let sit = cmd == 2;
                        self.mobs[idx].extra.ints[4] = i32::from(sit); // ForcedToSit
                        self.mobs[idx].extra.sitting = sit;
                        self.mobs[idx].extra.sitting_pose = sit;
                        let name = self.mobs[idx]
                            .custom_name
                            .clone()
                            .unwrap_or_else(|| horizon_client::lang::get("entity.alexsmobs.grizzly_bear"));
                        let msg = horizon_client::lang::tr(
                            &format!("entity.alexsmobs.all.command_{cmd}"),
                            &[&name],
                        );
                        self.send_overlay_message(Text::literal(msg));
                        self.swing_arm();
                        return Ok(true);
                    }
                }
                Ok(true)
            }
            "alexsmobs:roadrunner" => {
                // Exact 1:1 `EntityRoadrunner.isFood` (`AMTagRegistry.ROADRUNNER_BREEDABLES` = `#alexsmobs:insect_items`).
                if pack1::is_insect_item(&held_item)
                    && !self.mobs[idx].is_baby()
                    && self.mobs[idx].extra.in_love <= 0
                    && self.mobs[idx].extra.age == 0
                {
                    self.mobs[idx].extra.in_love = 600;
                    self.consume_held();
                    self.spawn_mob_particles(ParticleType::Heart, at, 0.4, 7);
                    self.swing_arm();
                    return Ok(true);
                }
                Ok(true)
            }
            "alexsmobs:crow" => {
                // `EntityCrow.mobInteract`: drop held beak item if non-empty first!
                if let Some(beak) = self.mobs[idx]
                    .extra
                    .slot_stack(horizon_items::equipment::MAINHAND)
                    .cloned()
                {
                    self.mobs[idx]
                        .extra
                        .set_slot_stack(horizon_items::equipment::MAINHAND, None);
                    self.alexs_mobs.crow_beak_ticks.remove(&mob_id);
                    self.spawn_item(beak, at, [0.0, 0.16, 0.0], 5);
                    self.swing_arm();
                    return Ok(true);
                }
                let held_edible = self
                    .held()
                    .is_some_and(|s| is_crow_edible_stack(s, self.res.items()));
                if held_edible {
                    let owner_uuid = self.acting_owner_uuid();
                    let tameable = held_item == "minecraft:pumpkin_seeds";
                    let roll = self.world.random.next_int_bound(3).unwrap_or(0);
                    let mut consumed_as_food = false;
                    let m = &mut self.mobs[idx];
                    if !m.extra.tame && tameable {
                        if roll == 0 {
                            m.extra.tame = true;
                            m.extra.owner = Some(owner_uuid);
                            m.extra.counter = 1; // Follow
                            m.extra.sitting = false;
                            m.extra.sitting_pose = false;
                            m.health = m.kind.max_health;
                            self.spawn_mob_particles(ParticleType::Heart, at, 0.3, 6);
                            self.emit_sound("alexsmobs:crow_idle", at, 0.9, 1.1);
                        } else {
                            self.spawn_mob_particles(ParticleType::Smoke, at, 0.3, 4);
                            self.emit_sound("alexsmobs:crow_hurt", at, 0.7, 0.95);
                        }
                        consumed_as_food = true;
                    } else if m.extra.tame && !m.is_baby() && m.extra.in_love <= 0 && m.extra.age == 0 && tameable {
                        m.extra.in_love = 600;
                        self.spawn_mob_particles(ParticleType::Heart, at, 0.3, 6);
                        consumed_as_food = true;
                    }
                    if consumed_as_food {
                        self.consume_held();
                        self.swing_arm();
                        return Ok(true);
                    }
                }
                if self.mobs[idx].extra.tame {
                    // Tamed crow: placing edible item into beak on command interact also mirrors EntityCrow.java:255!
                    if held_edible
                        && self.mobs[idx]
                            .extra
                            .slot_stack(horizon_items::equipment::MAINHAND)
                            .is_none()
                    {
                        self.mobs[idx].extra.set_slot_stack(
                            horizon_items::equipment::MAINHAND,
                            Some(ItemStack::new(held_item.as_str(), 1)),
                        );
                        self.alexs_mobs
                            .crow_beak_ticks
                            .insert(mob_id, (0, Some(self.acting_owner_uuid())));
                        self.consume_held();
                    }
                    let cmd = (self.mobs[idx].extra.counter + 1).rem_euclid(4);
                    self.mobs[idx].extra.counter = cmd;
                    let sit = cmd == 2;
                    self.mobs[idx].extra.sitting = sit;
                    self.mobs[idx].extra.sitting_pose = sit;
                    if sit {
                        self.mobs[idx].extra.flag = false;
                    }
                    let name = self.mobs[idx]
                        .custom_name
                        .clone()
                        .unwrap_or_else(|| horizon_client::lang::get("entity.alexsmobs.crow"));
                    let key = if cmd == 3 {
                        "entity.alexsmobs.crow.command_3".to_owned()
                    } else {
                        format!("entity.alexsmobs.all.command_{cmd}")
                    };
                    let msg = horizon_client::lang::tr(&key, &[&name]);
                    self.send_overlay_message(Text::literal(msg));
                    self.swing_arm();
                    return Ok(true);
                }
                Ok(true)
            }
            _ => self.try_interact_pack1_mob(idx, &kind_id, &held_item, at),
        }
    }

    /// Ticks all active Alex's Mobs behaviors, Roadrunner Boots, Pack 1 effects/gear, Falconry camera, and biome spawning.
    pub(crate) fn tick_alexs_mobs(&mut self) -> crate::Result<()> {
        let now = self.world.game_time;
        let april_fools = is_april_fools_date();
        self.tick_roadrunner_boots();
        self.tick_power_down();
        self.tick_pack1_effects();
        self.tick_falconry_camera();
        systems::tick_alexs_mobs_pack2_to_4_ai(self);

        let live_players = self.collect_live_players();

        let default_owner = live_players
            .first()
            .map(|p| p.uuid)
            .or(self.level.player_uuid)
            .unwrap_or([0, 0, 0, 1]);

        let mut drops: Vec<(ItemStack, [f64; 3])> = Vec::new();
        let mut particles_to_spawn: Vec<(ParticleType, [f64; 3], [f64; 3])> = Vec::new();
        let mut item_crumbs: Vec<(ItemStack, [f64; 3], [f64; 3])> = Vec::new();
        let mut sounds_to_play: Vec<(&'static str, [f64; 3], f32, f32)> = Vec::new();
        let mut dead_ids: Vec<u32> = Vec::new();
        let mut consumed_dropped_indices: Vec<usize> = Vec::new();
        let mut hive_raids_completed: Vec<(u32, [i32; 3], Vec3)> = Vec::new();
        let mut crop_destroys: Vec<[i32; 3]> = Vec::new();
        let mut chest_deposits: Vec<(u32, (i32, i32, i32), ItemStack)> = Vec::new();
        let mut shoulder_perches: Vec<(u32, Option<u32>)> = Vec::new();
        let mut crow_hurt_dismounts: Vec<u32> = Vec::new();
        let mut mob_melee_hits: Vec<(u32, u32, f32, Vec3, Option<[f64; 2]>)> = Vec::new();
        let mut player_melee_hits: Vec<(u32, f32, [f64; 3], Option<[f64; 2]>, Option<u32>)> =
            Vec::new();
        let mut bred_babies: Vec<(&'static str, Vec3)> = Vec::new();
        let mut freddy_jumpscares: Vec<([f64; 3], Option<u32>)> = Vec::new();
        let mut power_down_grants: Vec<(i32, [f64; 3], Option<u32>)> = Vec::new();
        let mut pack1_indices: Vec<usize> = Vec::new();

        // Snapshots for cross-entity queries without aliasing `self.mobs`.
        let mob_snap: Vec<(u32, String, Vec3, bool, i32, i32, f64, Option<[i32; 4]>)> = self
            .mobs
            .iter()
            .filter(|m| m.alive() && !m.removed)
            .map(|m| {
                (
                    m.id,
                    m.kind.id.clone(),
                    m.position,
                    m.is_baby(),
                    m.extra.anger,
                    m.extra.in_love,
                    f64::from(m.width()),
                    m.extra.owner,
                )
            })
            .collect();
        let bear_snowy_biome: HashMap<u32, bool> = mob_snap
            .iter()
            .filter(|(_, kind, ..)| kind == "alexsmobs:grizzly_bear")
            .map(|(id, _, pos, ..)| {
                let snowy = self.biome_name_at(*pos).is_some_and(|b| {
                    b.contains("snow")
                        || b.contains("frozen")
                        || b.contains("ice")
                        || b.contains("peaks")
                        || b.contains("grove")
                });
                (*id, snowy)
            })
            .collect();
        let bear_can_see_survival: HashMap<u32, bool> = mob_snap
            .iter()
            .filter(|(_, kind, ..)| kind == "alexsmobs:grizzly_bear")
            .map(|(id, _, pos, ..)| {
                let sees = live_players
                    .iter()
                    .filter(|p| p.survival && p.pos.distance_squared(*pos) < 25.0)
                    .min_by_key(|p| (p.pos.distance_squared(*pos) * 100.0) as i64)
                    .is_some_and(|p| {
                        self.can_see(
                            [pos.x, pos.y + 1.1, pos.z],
                            [p.pos.x, p.pos.y + 1.5, p.pos.z],
                        )
                    });
                (*id, sees)
            })
            .collect();
        let mob_griefing = self
            .ui
            .rules
            .bool_at(horizon_client::gamerules::vanilla::MOB_GRIEFING);
        let frames_snap: Vec<([i32; 3], [i32; 3], String)> = self
            .item_frames
            .iter()
            .filter_map(|f| {
                let s = f.item.as_ref()?;
                let step = f.step();
                let attached = [f.pos[0] - step[0], f.pos[1] - step[1], f.pos[2] - step[2]];
                Some((attached, f.pos, s.item.to_string()))
            })
            .collect();
        let mut matched_love_pairs: HashSet<u32> = HashSet::new();

        let mut idx = 0usize;
        #[allow(clippy::explicit_counter_loop)]
        for m in &mut self.mobs {
            let cur_idx = idx;
            idx += 1;
            if !m.kind.id.starts_with("alexsmobs:") {
                continue;
            }
            if !m.alive() || m.removed {
                if !m.alive()
                    && self.remote.is_none()
                    && self.alexs_mobs.death_looted.insert(m.id)
                {
                    // Base & variant loot tables (`alexsmobs:entities/<mob>` plus
                    // `cockroach_maracas`, `crimson_mosquito_full`, `guster_{red,soul}`, etc.)
                    // are rolled once by `drops::roll_death` with exact Looting & gamerule parity.
                    // Here we only drop Java `dropEquipment()` items not in JSON loot tables.
                    let pos = [m.position.x, m.position.y + 0.5, m.position.z];
                    match m.kind.id.as_str() {
                        "alexsmobs:raccoon" if m.extra.variant > 0 => {
                            let ci = usize::from(m.extra.variant - 1).min(15);
                            drops.push((ItemStack::new(pack1::WOOL_CARPET_ITEMS[ci], 1), pos));
                        }
                        "alexsmobs:bald_eagle" if m.extra.variant > 0 => {
                            drops.push((ItemStack::new("alexsmobs:falconry_hood", 1), pos));
                        }
                        "alexsmobs:platypus" if m.extra.variant > 0 => {
                            drops.push((ItemStack::new("alexsmobs:fedora", 1), pos));
                        }
                        "alexsmobs:capuchin_monkey" if m.extra.variant > 0 => {
                            drops.push((ItemStack::new("alexsmobs:ancient_dart", 1), pos));
                        }
                        "alexsmobs:endergrade"
                        | "alexsmobs:komodo_dragon"
                        | "alexsmobs:tusklin"
                            if m.extra.saddled() =>
                        {
                            drops.push((ItemStack::new("minecraft:saddle", 1), pos));
                        }
                        "alexsmobs:laviathan" if m.extra.saddled() => {
                            drops.push((ItemStack::new("alexsmobs:straddle_saddle", 1), pos));
                        }
                        "alexsmobs:elephant" if m.extra.chested => {
                            drops.push((ItemStack::new("minecraft:chest", 1), pos));
                        }
                        "alexsmobs:flutter" if m.extra.variant > 0 => {
                            drops.push((ItemStack::new("minecraft:flower_pot", 1), pos));
                        }
                        _ => {}
                    }
                    if let Some(beak) = m.extra.slot_stack(horizon_items::equipment::MAINHAND).cloned() {
                        drops.push((beak, pos));
                    }
                }
                dead_ids.push(m.id);
                continue;
            }
            let st = self.alexs_mobs.anim.entry(m.id).or_default();
            st.begin_tick();
            let mob_at = [m.position.x, m.position.y + 0.5, m.position.z];
            if m.extra.in_love > 0 {
                m.extra.in_love -= 1;
            }

            let _nearest_player = live_players
                .iter()
                .min_by_key(|p| (p.pos.distance_squared(m.position) * 100.0) as i64);
            let nearest_survival = live_players
                .iter()
                .filter(|p| p.survival)
                .min_by_key(|p| (p.pos.distance_squared(m.position) * 100.0) as i64);
            let owner_player = m.extra.owner.and_then(|own| {
                live_players
                    .iter()
                    .find(|p| p.uuid == own)
                    .or_else(|| live_players.first())
            });

            match m.kind.id.as_str() {
                "alexsmobs:grizzly_bear" => {
                    let custom_freddy = m
                        .custom_name
                        .as_deref()
                        .is_some_and(|n| n.eq_ignore_ascii_case("Freddy"));
                    if custom_freddy {
                        m.extra.variant = 3;
                    }
                    let freddy_mode = m.extra.variant > 1 || custom_freddy;
                    if let Some(&until) = self.alexs_mobs.honey_until_tick.get(&m.id)
                        && now >= until
                    {
                        m.extra.flag = false;
                        self.alexs_mobs.honey_until_tick.remove(&m.id);
                    }
                    // Snow melts on water/fire/rain unless `SnowPerm`; snows in snowy precipitation (`snowTimer`).
                    let bx = m.position.x.floor() as i32;
                    let by = m.position.y.floor() as i32;
                    let bz = m.position.z.floor() as i32;
                    let facts = self.res.facts();
                    let perm_snow = m.extra.ints[3] != 0;
                    let snow_timer = self.alexs_mobs.bear_snow_timer.entry(m.id).or_insert(0);
                    if *snow_timer > 0 {
                        *snow_timer -= 1;
                    }
                    if *snow_timer == 0 && self.remote.is_none() {
                        *snow_timer = 200 + self.world.random.next_int_bound(400).unwrap_or(200);
                        let in_water = facts.get(self.world.block(bx, by, bz)).fluid == Fluid::Water;
                        let is_raining = self.world.weather.rain_level.1 > 0.2;
                        let is_snowy_biome = is_raining
                            && (self.world.light(bx, by, bz) >> 4 == 15)
                            && bear_snowy_biome.get(&m.id).copied().unwrap_or(false);
                        if m.extra.flag2 {
                            if !perm_snow && (m.fire_ticks > 0 || in_water || (is_raining && !is_snowy_biome)) {
                                m.extra.flag2 = false;
                            }
                        } else if is_snowy_biome
                            || matches!(&*facts.get(self.world.block(bx, by, bz)).name, "minecraft:snow")
                        {
                            m.extra.flag2 = true;
                        }
                    }

                    // FollowParent for bear cubs.
                    if self.remote.is_none() && m.is_baby() && !m.extra.sitting
                        && let Some((_, _, ppos, ..)) = mob_snap.iter().find(|(id, k, pos, baby, ..)| {
                            *id != m.id && k == "alexsmobs:grizzly_bear" && !baby && pos.distance_squared(m.position) < 256.0
                        }) {
                            let d2 = ppos.distance_squared(m.position);
                            if d2 > 9.0 {
                                m.ai.mov.set_wanted(ppos.x, ppos.y, ppos.z, 1.15);
                            }
                        }

                    // BreedGoal for adult tamed bears in love.
                    if self.remote.is_none()
                        && !m.is_baby()
                        && !m.extra.sitting
                        && m.extra.in_love > 0
                        && !matched_love_pairs.contains(&m.id)
                        && let Some((partner_id, _, ppos, ..)) = mob_snap.iter().find(|(id, k, pos, baby, _, love, ..)| {
                            *id != m.id
                                && k == "alexsmobs:grizzly_bear"
                                && !baby
                                && *love > 0
                                && !matched_love_pairs.contains(id)
                                && pos.distance_squared(m.position) < 64.0
                        }) {
                            let d2 = ppos.distance_squared(m.position);
                            if d2 < 4.5 {
                                matched_love_pairs.insert(m.id);
                                matched_love_pairs.insert(*partner_id);
                                m.extra.in_love = 0;
                                bred_babies.push((
                                    "alexsmobs:grizzly_bear",
                                    Vec3::new((m.position.x + ppos.x) * 0.5, m.position.y, (m.position.z + ppos.z) * 0.5),
                                ));
                                particles_to_spawn.push((ParticleType::Heart, mob_at, [0.0, 0.05, 0.0]));
                            } else {
                                m.ai.mov.set_wanted(ppos.x, ppos.y, ppos.z, 1.0);
                            }
                        }

                    // PanicGoal: baby grizzly bears panic away from danger when hurt or burning.
                    if self.remote.is_none() && m.is_baby() && (m.hurt_time > 0 || m.fire_ticks > 0) {
                        let ox = ((m.age.wrapping_mul(37) % 15) as f64) - 7.0;
                        let oz = ((m.age.wrapping_mul(53) % 15) as f64) - 7.0;
                        m.ai.mov.set_wanted(m.position.x + ox, m.position.y, m.position.z + oz, 1.25);
                    }

                    // GrizzlyBearAIFleeBees: wild, non-sitting bears flee angry bees.
                    let mut fleeing_bees = false;
                    if self.remote.is_none() && !m.extra.tame && !m.extra.sitting
                        && let Some((_, _, bpos, ..)) = mob_snap.iter().find(|(_, k, pos, _, anger, ..)| {
                            k == "minecraft:bee" && *anger > 0 && pos.distance_squared(m.position) < 100.0
                        }) {
                            let away = m.position.subtract(*bpos);
                            let len = (away.x * away.x + away.z * away.z).sqrt().max(0.1);
                            m.ai.mov.set_wanted(
                                m.position.x + (away.x / len) * 14.0,
                                m.position.y,
                                m.position.z + (away.z / len) * 14.0,
                                1.25,
                            );
                            m.ai.target = None;
                            fleeing_bees = true;
                        }

                    // Exact `GrizzlyBearAIAprilFools`: 5-phase Freddy sequence on April 1st or `"Freddy"` nametag.
                    if self.remote.is_none() && !m.is_baby() && !m.extra.tame && (april_fools || custom_freddy) {
                        let fs = self.alexs_mobs.freddy_states.entry(m.id).or_default();
                        if !fs.active {
                            if fs.run_delay > 0 {
                                fs.run_delay -= 1;
                            } else if self.world.random.next_int_bound(30).unwrap_or(1) == 0 {
                                fs.run_delay = 400 + self.world.random.next_int_bound(350).unwrap_or(150);
                                if let Some(p) = nearest_survival
                                    && p.pos.distance_squared(m.position) <= 169.0
                                    && bear_can_see_survival.get(&m.id).copied().unwrap_or(false)
                                {
                                    fs.active = true;
                                    fs.target_conn = p.conn;
                                    fs.max_music_box = 100 + self.world.random.next_int_bound(130).unwrap_or(50);
                                    fs.power_out = 0;
                                    fs.music_box = 0;
                                    fs.leap = 0;
                                    fs.phase = 1;
                                }
                            }
                            if custom_freddy && fs.phase < 2 {
                                fs.phase = 2;
                            }
                        } else if let Some(p) = live_players
                            .iter()
                            .find(|p| p.survival && p.conn == fs.target_conn)
                            .or(nearest_survival)
                            .filter(|p| p.pos.distance_squared(m.position) < 676.0)
                        {
                            let d2 = p.pos.distance_squared(m.position);
                            let dx = p.pos.x - m.position.x;
                            let dz = p.pos.z - m.position.z;
                            let yaw = (-dx.atan2(dz)).to_degrees() as f32;
                            m.yaw = yaw;
                            m.head_yaw = yaw;
                            m.body_yaw = yaw;
                            if d2 <= 36.0 {
                                m.nav_stop();
                                if fs.phase == 5 {
                                    fs.leap += 1;
                                    if fs.leap >= 10 {
                                        fs.active = false;
                                        fs.run_delay = 100 + self.world.random.next_int_bound(100).unwrap_or(50);
                                        fs.phase = if custom_freddy { 2 } else { 0 };
                                        freddy_jumpscares.push((mob_at, p.conn));
                                    }
                                } else if fs.phase < 4 {
                                    if fs.power_out == 0 {
                                        power_down_grants.push((
                                            2 * (fs.max_music_box + 100),
                                            [p.pos.x, p.pos.y, p.pos.z],
                                            p.conn,
                                        ));
                                    }
                                    fs.power_out += 1;
                                    if fs.power_out >= 60 {
                                        fs.phase = 4;
                                        fs.power_out = 0;
                                        sounds_to_play.push(("alexsmobs:april_fools_music_box", mob_at, 1.5, 1.0));
                                    } else {
                                        fs.phase = 3;
                                    }
                                } else {
                                    fs.music_box += 1;
                                    if fs.music_box >= fs.max_music_box {
                                        fs.phase = 5;
                                        fs.music_box = 0;
                                        sounds_to_play.push(("alexsmobs:april_fools_scream", mob_at, 3.0, 1.0));
                                    }
                                }
                            } else {
                                m.ai.mov.set_wanted(p.pos.x, p.pos.y, p.pos.z, 1.2);
                                if fs.phase < 1 {
                                    fs.phase = 1;
                                }
                            }
                            m.extra.variant = fs.phase;
                        } else {
                            fs.active = false;
                            fs.run_delay = 100 + self.world.random.next_int_bound(100).unwrap_or(50);
                            fs.phase = if custom_freddy { 2 } else { 0 };
                            m.extra.variant = fs.phase;
                        }
                    } else if custom_freddy {
                        m.extra.variant = m.extra.variant.max(2);
                    }

                    // Retaliate immediately when hurt (even if honeyed or sitting to eat; matches EntityGrizzlyBear.hurt).
                    if self.remote.is_none()
                        && m.hurt_time >= 7
                        && let Some(by) = m.ai.last_hurt_by
                        && (by != Who::Player || nearest_survival.is_some())
                    {
                        if let Some((eaten_id, _, _)) = self.alexs_mobs.bear_eating.remove(&m.id) {
                            m.extra.set_slot_stack(horizon_items::equipment::MAINHAND, None);
                            drops.push((ItemStack::new(eaten_id.as_str(), 1), mob_at));
                            self.alexs_mobs.bear_eat_forced_sit.remove(&m.id);
                        }
                        if !m.is_baby() && (!m.extra.tame || by != Who::Player) {
                            m.extra.sitting = false;
                            m.extra.sitting_pose = false;
                            if m.ai.target != Some(by) {
                                m.ai.nav.stop();
                            }
                            m.ai.target = Some(by);
                            m.extra.anger = 400;
                            self.alexs_mobs.stand_until_tick.insert(m.id, now + 50);
                        }
                    }

                    // Rider command attack (`EntityGrizzlyBear.java:479-490`): rider's lastHurtMob becomes attack target!
                    let mut rider_prey: Option<u32> = None;
                    let controlled_by = live_players.iter().find(|p| p.riding == Some(m.id));
                    if let Some(rider) = controlled_by {
                        m.extra.sitting = false;
                        m.extra.sitting_pose = false;
                        if let Some((prey_id, hurt_tick)) = rider.last_hurt_mob
                            && now - hurt_tick <= 60
                            && prey_id != m.id
                            && let Some((_, _, ppos, _, _, _, _, p_owner)) =
                                mob_snap.iter().find(|(id, ..)| *id == prey_id)
                        {
                            let allied = m.extra.tame && *p_owner == m.extra.owner;
                            let reach = f64::from(m.width()) + 3.0;
                            if !allied && ppos.distance_squared(m.position) < reach * reach {
                                rider_prey = Some(prey_id);
                            }
                        }
                    }

                    // Wild bear aggro when visible survival player approaches within 5 blocks without honey (`AttackPlayerGoal`).
                    let near_survival = nearest_survival
                        .is_some_and(|p| p.pos.distance_squared(m.position) < 25.0)
                        && bear_can_see_survival.get(&m.id).copied().unwrap_or(false);
                    if self.remote.is_none()
                        && !fleeing_bees
                        && !m.extra.tame
                        && !m.extra.flag
                        && !m.is_baby()
                        && !custom_freddy
                        && near_survival
                    {
                        if m.ai.target.is_none() {
                            sounds_to_play.push(("alexsmobs:grizzly_bear_idle", mob_at, 1.0, 0.85));
                        }
                        m.ai.target = Some(Who::Player);
                        m.extra.anger = 400;
                        self.alexs_mobs.stand_until_tick.insert(m.id, now + 75);
                    } else if nearest_survival.is_none() && m.ai.target == Some(Who::Player) {
                        m.ai.target = None;
                        m.extra.anger = 0;
                    }

                    // Cancel idle sniff immediately when acquiring a combat target or rider prey.
                    let active_combat_target = rider_prey.map(Who::Mob).or(m.ai.target);
                    if let Some((BearAnim::Sniff, _)) = self.alexs_mobs.bear_anim_timer.get(&m.id)
                        && active_combat_target.is_some()
                    {
                        self.alexs_mobs.bear_anim_timer.remove(&m.id);
                    }

                    // Relentlessly turn and pursue target (`EntityGrizzlyBear.tick()` sets sprinting + move).
                    if self.remote.is_none()
                        && controlled_by.is_none()
                        && let Some(t) = active_combat_target
                        && !m.extra.sitting
                        && !fleeing_bees
                    {
                        let tpos_opt = match t {
                            Who::Player => nearest_survival.map(|p| p.pos),
                            Who::Mob(tid) => mob_snap
                                .iter()
                                .find(|(id, ..)| *id == tid)
                                .map(|(_, _, p, ..)| *p),
                        };
                        if let Some(tp) = tpos_opt {
                            let dx = tp.x - m.position.x;
                            let dz = tp.z - m.position.z;
                            let yaw = (-dx.atan2(dz)).to_degrees() as f32;
                            m.yaw = yaw;
                            m.head_yaw = yaw;
                            m.body_yaw = yaw;
                            let d2 = tp.distance_squared(m.position);
                            if d2 > 6.5 && (m.ai.nav.is_done() || d2 < 64.0) {
                                m.ai.mov.set_wanted(tp.x, tp.y, tp.z, 1.25);
                            }
                        }
                    }

                    // Advance active Citadel keyframe timer (`BearAnim`) and deal exact Java swipe/maul hits.
                    if let Some((kind, tick)) = self.alexs_mobs.bear_anim_timer.get_mut(&m.id) {
                        *tick += 1;
                        let dur = match kind {
                            BearAnim::Maul => 20,
                            BearAnim::SwipeR | BearAnim::SwipeL => 15,
                            BearAnim::Sniff => 12,
                            BearAnim::None => 0,
                        };
                        st.bear_anim = *kind;
                        st.bear_anim_tick = *tick;
                        let attack_hit_tick = (*kind == BearAnim::Maul && *tick % 5 == 0 && *tick > 3)
                            || (matches!(kind, BearAnim::SwipeR | BearAnim::SwipeL) && *tick == 7);
                        if self.remote.is_none()
                            && attack_hit_tick
                            && let Some(t) = active_combat_target
                        {
                            let dmg = if m.attrs.attack_damage > 0.0 {
                                m.attrs.attack_damage
                            } else {
                                8.0
                            };
                            let bear_w = f64::from(m.width());
                            let swipe_knock = match kind {
                                BearAnim::SwipeL => {
                                    let rot = (m.yaw + 90.0).to_radians() as f64;
                                    Some([rot.sin() * 0.5, -rot.cos() * 0.5])
                                }
                                BearAnim::SwipeR => {
                                    let rot = (m.yaw - 90.0).to_radians() as f64;
                                    Some([rot.sin() * 0.5, -rot.cos() * 0.5])
                                }
                                _ => None,
                            };
                            match t {
                                Who::Player => {
                                    let reach = bear_w + 0.6 + 2.5;
                                    if let Some(p) = nearest_survival
                                        && p.pos.distance_squared(m.position) < reach * reach
                                    {
                                        player_melee_hits.push((
                                            m.id,
                                            dmg,
                                            [m.position.x, m.position.y, m.position.z],
                                            swipe_knock,
                                            p.conn,
                                        ));
                                    }
                                }
                                Who::Mob(tid) => {
                                    if let Some((_, _, tpos, _, _, _, tw, _)) =
                                        mob_snap.iter().find(|(id, ..)| *id == tid)
                                    {
                                        let reach = bear_w + *tw + 2.5;
                                        if tpos.distance_squared(m.position) < reach * reach {
                                            mob_melee_hits.push((
                                                m.id,
                                                tid,
                                                dmg,
                                                m.position,
                                                swipe_knock,
                                            ));
                                        }
                                    }
                                }
                            }
                        }
                        if *tick >= dur {
                            self.alexs_mobs.bear_anim_timer.remove(&m.id);
                            st.bear_anim = BearAnim::None;
                            st.bear_anim_tick = 0;
                            m.extra.ints[2] = 0;
                        }
                    } else if self.remote.is_none() && active_combat_target.is_some() {
                        // Start swipe/maul cycle within Java `getAttackReachSqr` / approach range.
                        let target_dist2 = match active_combat_target {
                            Some(Who::Player) => {
                                nearest_survival.map_or(99.0, |p| p.pos.distance_squared(m.position))
                            }
                            Some(Who::Mob(tid)) => mob_snap
                                .iter()
                                .find(|(id, ..)| *id == tid)
                                .map_or(99.0, |(_, _, p, ..)| p.distance_squared(m.position)),
                            None => 99.0,
                        };
                        if target_dist2 < 16.0 {
                            let roll = self.world.random.next_int_bound(3).unwrap_or(0);
                            let anim = match roll {
                                0 => BearAnim::Maul,
                                1 => BearAnim::SwipeR,
                                _ => BearAnim::SwipeL,
                            };
                            self.alexs_mobs.bear_anim_timer.insert(m.id, (anim, 0));
                            self.alexs_mobs.next_anim_seq =
                                self.alexs_mobs.next_anim_seq.wrapping_add(1).max(1);
                            m.extra.ints[2] = (anim.as_i32()) | (self.alexs_mobs.next_anim_seq << 8);
                            let max_s = if anim == BearAnim::Maul {
                                21
                            } else {
                                2 + self.world.random.next_int_bound(5).unwrap_or(2)
                            };
                            self.alexs_mobs.stand_until_tick.insert(m.id, now + i64::from(max_s));
                        }
                    } else if self.remote.is_none()
                        && !self.alexs_mobs.bear_eating.contains_key(&m.id)
                        && !freddy_mode
                        && self.world.random.next_int_bound(if m.extra.ints[0] != 0 { 350 } else { 2500 }).unwrap_or(1) == 0
                    {
                        self.alexs_mobs.bear_anim_timer.insert(m.id, (BearAnim::Sniff, 0));
                        self.alexs_mobs.next_anim_seq =
                            self.alexs_mobs.next_anim_seq.wrapping_add(1).max(1);
                        m.extra.ints[2] =
                            (BearAnim::Sniff.as_i32()) | (self.alexs_mobs.next_anim_seq << 8);
                    }

                    // 100-tick `EntityGrizzlyBear` eating state (`CreatureAITargetItems` + `LayerGrizzlyItem`).
                    if let Some((item_id, eat_ticks, thrower)) = self.alexs_mobs.bear_eating.get_mut(&m.id) {
                        *eat_ticks += 1;
                        m.nav_stop();
                        self.alexs_mobs.stand_until_tick.remove(&m.id);
                        m.extra.sitting = true;
                        m.extra.sitting_pose = true;
                        st.eating = true;
                        if m.extra.slot_stack(horizon_items::equipment::MAINHAND).is_none() {
                            m.extra.set_slot_stack(
                                horizon_items::equipment::MAINHAND,
                                Some(ItemStack::new(item_id.as_str(), 1)),
                            );
                        }
                        let crumb_stack = ItemStack::new(item_id.as_str(), 1);
                        let w = m.kind.width;
                        let h = m.kind.height;
                        for _ in 0..3 {
                            let ox = f64::from(self.world.random.next_float()) * w - w * 0.5;
                            let oy = h * 0.5 + f64::from(self.world.random.next_float()) * h * 0.5;
                            let oz = f64::from(self.world.random.next_float()) * w - w * 0.5;
                            let vx = self.world.random.next_gaussian() * 0.02;
                            let vy = self.world.random.next_gaussian() * 0.02;
                            let vz = self.world.random.next_gaussian() * 0.02;
                            item_crumbs.push((
                                crumb_stack.clone(),
                                [m.position.x + ox, m.position.y + oy, m.position.z + oz],
                                [vx, vy, vz],
                            ));
                        }
                        if *eat_ticks % 5 == 0 {
                            sounds_to_play.push(("minecraft:entity.generic.eat", mob_at, 0.9, 0.9));
                        }
                        if *eat_ticks > 100 {
                            let eaten_id = item_id.clone();
                            let thrower = *thrower;
                            self.alexs_mobs.bear_eating.remove(&m.id);
                            m.extra.set_slot_stack(horizon_items::equipment::MAINHAND, None);
                            st.eating = false;
                            if self.alexs_mobs.bear_eat_forced_sit.remove(&m.id) && m.extra.counter != 2 {
                                m.extra.sitting = false;
                                m.extra.sitting_pose = false;
                            }
                            if is_grizzly_honey(&eaten_id) {
                                m.extra.flag = true;
                                m.extra.anger = 0;
                                m.ai.target = None;
                                self.alexs_mobs.honey_until_tick.insert(m.id, now + 700);
                                m.health = (m.health + 10.0).min(m.kind.max_health);
                                if eaten_id == "minecraft:honey_bottle" {
                                    drops.push((ItemStack::new("minecraft:glass_bottle", 1), mob_at));
                                }
                            } else {
                                m.health = (m.health + 4.0).min(m.kind.max_health);
                                if !m.extra.tame && m.extra.flag && eaten_id == "minecraft:salmon" && thrower.is_some() {
                                    if self.world.random.next_float() < 0.3 {
                                        m.extra.tame = true;
                                        m.extra.owner = thrower.or(Some(default_owner));
                                        m.extra.counter = 1;
                                        m.extra.sitting = false;
                                        m.extra.sitting_pose = false;
                                        m.extra.ints[4] = 0;
                                        particles_to_spawn.push((ParticleType::Heart, mob_at, [0.0, 0.05, 0.0]));
                                    } else {
                                        particles_to_spawn.push((ParticleType::Smoke, mob_at, [0.0, 0.04, 0.0]));
                                    }
                                }
                            }
                            sounds_to_play.push(("minecraft:entity.player.burp", mob_at, 0.8, 0.9));
                        }
                    } else {
                        st.eating = false;
                    }

                    // Seek & pick up dropped honeycomb / salmon (`CreatureAITargetItems`).
                    if self.remote.is_none()
                        && !m.extra.sitting
                        && !fleeing_bees
                        && !self.alexs_mobs.bear_eating.contains_key(&m.id)
                        && m.ai.target.is_none()
                    {
                        let mut found_food: Option<(usize, Vec3, String, Option<[i32; 4]>)> = None;
                        for (di, item) in self.dropped.iter().enumerate() {
                            if consumed_dropped_indices.contains(&di) {
                                continue;
                            }
                            let id_str = &*item.stack.item;
                            if is_grizzly_food(id_str) && item.position.distance_squared(m.position) < 100.0 {
                                found_food = Some((di, item.position, id_str.to_owned(), item.thrower));
                                break;
                            }
                        }
                        if let Some((di, fpos, id_str, thrower)) = found_food {
                            if fpos.distance_squared(m.position) < 4.0 {
                                consumed_dropped_indices.push(di);
                                if m.extra.counter != 2 {
                                    self.alexs_mobs.bear_eat_forced_sit.insert(m.id);
                                }
                                m.extra.sitting = true;
                                m.extra.sitting_pose = true;
                                m.extra.set_slot_stack(
                                    horizon_items::equipment::MAINHAND,
                                    Some(ItemStack::new(id_str.as_str(), 1)),
                                );
                                self.alexs_mobs.bear_eating.insert(m.id, (id_str, 0, thrower));
                            } else {
                                m.ai.mov.set_wanted(fpos.x, fpos.y, fpos.z, 1.1);
                            }
                        }
                    }

                    // GrizzlyBearAIBeehive: raid nearby beehive / bee_nest with `honey_level > 0`.
                    if self.remote.is_none()
                        && !m.is_baby()
                        && !m.extra.tame
                        && !m.extra.sitting
                        && !fleeing_bees
                        && m.ai.target.is_none()
                    {
                        if let Some((hpos, idle)) = self.alexs_mobs.beehive_raid.get_mut(&m.id) {
                            let center = Vec3::new(hpos[0] as f64 + 0.5, hpos[1] as f64, hpos[2] as f64 + 0.5);
                            let dx = m.position.x - center.x;
                            let dz = m.position.z - center.z;
                            if dx * dx + dz * dz < 4.8 && (m.position.y - center.y).abs() <= 3.0 {
                                m.ai.nav.stop();
                                self.alexs_mobs.stand_until_tick.insert(m.id, now + 25);
                                if let std::collections::hash_map::Entry::Vacant(e) = self.alexs_mobs.bear_anim_timer.entry(m.id) {
                                    e.insert((BearAnim::SwipeR, 0));
                                    self.alexs_mobs.next_anim_seq =
                                        self.alexs_mobs.next_anim_seq.wrapping_add(1).max(1);
                                    m.extra.ints[2] = (BearAnim::SwipeR.as_i32())
                                        | (self.alexs_mobs.next_anim_seq << 8);
                                }
                                *idle += 1;
                                if *idle >= 20 {
                                    hive_raids_completed.push((m.id, *hpos, m.position));
                                    self.alexs_mobs.beehive_raid.remove(&m.id);
                                }
                            } else if center.distance_squared(m.position) < 1024.0 {
                                m.ai.mov.set_wanted(center.x, center.y, center.z, 1.0);
                            } else {
                                self.alexs_mobs.beehive_raid.remove(&m.id);
                            }
                        } else if now % 25 == 0 {
                            let mut found_hive = None;
                            'hscan: for dx in -10..=10 {
                                for dy in -4..=6 {
                                    for dz in -10..=10 {
                                        let state = self.world.block(bx + dx, by + dy, bz + dz);
                                        if matches!(&*facts.get(state).name, "minecraft:beehive" | "minecraft:bee_nest")
                                            && self.pack.assets.registry.state(state).and_then(|s| s.properties.get("honey_level")).and_then(|v| v.parse::<i32>().ok()).unwrap_or(0) > 0
                                        {
                                            found_hive = Some([bx + dx, by + dy, bz + dz]);
                                            break 'hscan;
                                        }
                                    }
                                }
                            }
                            if let Some(hp) = found_hive {
                                self.alexs_mobs.beehive_raid.insert(m.id, (hp, 0));
                            }
                        }
                    }

                    // Tamed Bear: Follow command (counter == 1).
                    if self.remote.is_none()
                        && m.extra.tame
                        && m.extra.counter == 1
                        && !m.extra.sitting
                        && controlled_by.is_none()
                        && let Some(op) = owner_player
                    {
                        let d2 = op.pos.distance_squared(m.position);
                        if d2 > 36.0 && d2 < 1024.0 {
                            m.ai.mov.set_wanted(op.pos.x, op.pos.y, op.pos.z, 1.2);
                        }
                    }

                    // Natural sitting/standing timers (`EntityGrizzlyBear.java:449-477`).
                    let forced_sit = m.extra.ints[4] != 0 || m.extra.counter == 2;
                    let stand_active = self.alexs_mobs.stand_until_tick.get(&m.id).is_some_and(|&t| now < t);
                    let angry = m.extra.anger > 0 || m.ai.target.is_some();
                    let should_stand = freddy_mode
                        || (!m.extra.sitting
                            && !m.extra.flag
                            && (stand_active || (angry && near_survival)));
                    if self.remote.is_none() {
                        let timers = self
                            .alexs_mobs
                            .bear_posture_timers
                            .entry(m.id)
                            .or_insert((0, 75, 0, 75));
                        if forced_sit && controlled_by.is_none() && m.extra.tame {
                            m.extra.sitting = true;
                        } else if m.extra.sitting && !forced_sit {
                            timers.0 += 1;
                            if timers.0 > timers.1
                                && !self.alexs_mobs.bear_eating.contains_key(&m.id)
                            {
                                m.extra.sitting = false;
                                timers.0 = 0;
                                timers.1 =
                                    75 + self.world.random.next_int_bound(50).unwrap_or(20);
                            }
                        } else if !m.extra.sitting
                            && !should_stand
                            && !freddy_mode
                            && active_combat_target.is_none()
                            && !self.alexs_mobs.bear_anim_timer.contains_key(&m.id)
                            && self.world.random.next_int_bound(1500).unwrap_or(1) == 0
                        {
                            timers.1 = 300 + self.world.random.next_int_bound(250).unwrap_or(100);
                            timers.0 = 0;
                            m.extra.sitting = true;
                        }
                        if !forced_sit
                            && m.extra.sitting
                            && (active_combat_target.is_some() || should_stand)
                            && !st.eating
                        {
                            m.extra.sitting = false;
                        }
                        m.extra.sitting_pose = m.extra.sitting;
                        m.extra.ints[0] = i32::from(should_stand);
                        m.extra.ints[1] = i32::from(st.eating);
                    }

                    if m.extra.sitting {
                        st.sit = (st.sit + 1.0).min(10.0);
                        m.nav_stop();
                    } else {
                        st.sit = (st.sit - 1.0).max(0.0);
                    }
                    if (should_stand || m.extra.ints[0] != 0) && st.sit <= 0.0 {
                        st.stand = (st.stand + 0.8).min(10.0);
                    } else {
                        st.stand = (st.stand - 0.8).max(0.0);
                    }
                    st.honey = m.extra.flag;
                    st.snowy = m.extra.flag2;
                    st.freddy = m.extra.variant > 1 || custom_freddy;

                    // `timeUntilNextFur = 24000 + nextInt(24000)` (`FurTime` persisted).
                    if self.remote.is_none() && m.extra.tame && !m.is_baby() {
                        if m.extra.ints[5] <= 0 {
                            m.extra.ints[5] =
                                24000 + self.world.random.next_int_bound(24000).unwrap_or(12000);
                        }
                        m.extra.ints[5] -= 1;
                        if m.extra.ints[5] <= 0 {
                            drops.push((
                                ItemStack::new("alexsmobs:bear_fur", 1),
                                [m.position.x, m.position.y + 0.6, m.position.z],
                            ));
                            m.extra.ints[5] =
                                24000 + self.world.random.next_int_bound(24000).unwrap_or(12000);
                        }
                    }
                }
                "alexsmobs:roadrunner" => {
                    let is_meep = m.extra.flag
                        || april_fools
                        || m.custom_name
                            .as_deref()
                            .is_some_and(|n| n.to_ascii_lowercase().contains("meep"));
                    m.extra.flag = is_meep;
                    st.meep = is_meep;
                    m.attrs.speed = if is_meep { 1.0 } else { 0.45 };

                    if self.remote.is_none()
                        && !is_meep
                        && self.world.random.next_int_bound(2000).unwrap_or(1) == 0
                    {
                        sounds_to_play.push(("alexsmobs:roadrunner_meep", mob_at, 0.9, 1.0));
                    }

                    let horiz_sq = m.velocity.x * m.velocity.x + m.velocity.z * m.velocity.z;
                    if self.remote.is_none()
                        && is_meep
                        && m.on_ground
                        && !m.fluids.in_water
                        && horiz_sq > 0.025
                    {
                        let yaw_rad = f64::from(m.yaw).to_radians();
                        for side in [-0.25_f64, 0.25_f64] {
                            let sx = m.position.x + yaw_rad.cos() * side;
                            let sz = m.position.z + yaw_rad.sin() * side;
                            particles_to_spawn.push((
                                ParticleType::CampfireCosySmoke,
                                [sx, m.position.y + 0.12, sz],
                                [0.0, 0.02, 0.0],
                            ));
                        }
                    }

                    // FollowParent & BreedGoal for Roadrunner.
                    if self.remote.is_none() && m.is_baby()
                        && let Some((_, _, ppos, ..)) = mob_snap.iter().find(|(id, k, pos, baby, ..)| {
                            *id != m.id && k == "alexsmobs:roadrunner" && !baby && pos.distance_squared(m.position) < 256.0
                        })
                            && ppos.distance_squared(m.position) > 6.25 {
                                m.ai.mov.set_wanted(ppos.x, ppos.y, ppos.z, 1.1);
                            }
                    if self.remote.is_none()
                        && !m.is_baby()
                        && m.extra.in_love > 0
                        && !matched_love_pairs.contains(&m.id)
                        && let Some((partner_id, _, ppos, ..)) = mob_snap.iter().find(|(id, k, pos, baby, _, love, ..)| {
                            *id != m.id
                                && k == "alexsmobs:roadrunner"
                                && !baby
                                && *love > 0
                                && !matched_love_pairs.contains(id)
                                && pos.distance_squared(m.position) < 64.0
                        }) {
                            if ppos.distance_squared(m.position) < 3.0 {
                                matched_love_pairs.insert(m.id);
                                matched_love_pairs.insert(*partner_id);
                                m.extra.in_love = 0;
                                bred_babies.push(("alexsmobs:roadrunner", m.position));
                                particles_to_spawn.push((ParticleType::Heart, mob_at, [0.0, 0.05, 0.0]));
                            } else {
                                m.ai.mov.set_wanted(ppos.x, ppos.y, ppos.z, 1.0);
                            }
                        }

                    // `AnimalAIWanderRanged(this, 50, 1.0, 25, 7)`: wide desert sprint bursts when idle.
                    if self.remote.is_none()
                        && m.ai.target.is_none()
                        && !m.ai.mov.has_wanted()
                        && m.on_ground
                        && self.world.random.next_int_bound(50).unwrap_or(1) == 0
                    {
                        let angle = self.world.random.next_float() * std::f32::consts::TAU;
                        let dist = 10.0 + self.world.random.next_float() * 14.0;
                        let tx = m.position.x + f64::from(angle.cos() * dist);
                        let tz = m.position.z + f64::from(angle.sin() * dist);
                        let gx = tx.floor() as i32;
                        let gz = tz.floor() as i32;
                        let cy = m.position.y.floor() as i32;
                        let facts = self.res.facts();
                        for gy in (cy - 5..=cy + 5).rev() {
                            if self.world.shape.contains_y(gy) && self.world.shape.contains_y(gy + 1) {
                                let b = self.world.block(gx, gy, gz);
                                let above = self.world.block(gx, gy + 1, gz);
                                if !facts.is_air(b) && facts.get(b).full_collision && facts.get(b).fluid == Fluid::None && facts.is_air(above) {
                                    m.ai.mov.set_wanted(tx, f64::from(gy) + 1.0, tz, 1.0);
                                    break;
                                }
                            }
                        }
                    }

                    // `ATTACK_TICK = 5`: synced bite lunge & 2 dmg at tick 2 (< 1.3 blocks).
                    if let Some(tick) = self.alexs_mobs.roadrunner_attack_tick.get_mut(&m.id) {
                        if *tick == 2
                            && self.remote.is_none()
                            && let Some(Who::Mob(tid)) = m.ai.target
                            && let Some((_, _, tpos, ..)) = mob_snap.iter().find(|(id, ..)| *id == tid)
                            && tpos.distance_squared(m.position) < 1.69
                        {
                            mob_melee_hits.push((m.id, tid, 2.0, m.position, None));
                        }
                        *tick -= 1;
                        st.attack = (st.attack + 1.0).min(5.0);
                        m.extra.ints[1] = 1;
                        if *tick <= 0 {
                            self.alexs_mobs.roadrunner_attack_tick.remove(&m.id);
                            m.extra.ints[1] = 0;
                        }
                    } else {
                        st.attack = (st.attack - 1.0).max(0.0);
                        m.extra.ints[1] = 0;
                        if self.remote.is_none()
                            && let Some(Who::Mob(tid)) = m.ai.target
                            && let Some((_, _, tpos, ..)) = mob_snap.iter().find(|(id, ..)| *id == tid)
                            && tpos.distance_squared(m.position) < 2.25
                        {
                            self.alexs_mobs.roadrunner_attack_tick.insert(m.id, 5);
                            m.extra.ints[1] = 1;
                        }
                    }

                    // Hunt spiders / silverfish / endermites nearby.
                    if self.remote.is_none() && m.ai.target.is_none() && now % 15 == 0
                        && let Some((prey_id, ..)) = mob_snap.iter().find(|(id, kind, pos, ..)| {
                            *id != m.id
                                && matches!(
                                    kind.as_str(),
                                    "minecraft:silverfish"
                                        | "minecraft:endermite"
                                        | "minecraft:spider"
                                        | "minecraft:cave_spider"
                                        | "alexsmobs:rattlesnake"
                                )
                                && pos.distance_squared(m.position) < 144.0
                        }) {
                            m.ai.target = Some(Who::Mob(*prey_id));
                        }

                    // `timeUntilNextFeather = 24000 + nextInt(24000)` (`FeatherTime` persisted).
                    if self.remote.is_none() && !m.is_baby() {
                        if m.extra.ints[5] <= 0 {
                            m.extra.ints[5] =
                                24000 + self.world.random.next_int_bound(24000).unwrap_or(12000);
                        }
                        m.extra.ints[5] -= 1;
                        if m.extra.ints[5] <= 0 {
                            drops.push((
                                ItemStack::new("alexsmobs:roadrunner_feather", 1),
                                [m.position.x, m.position.y + 0.4, m.position.z],
                            ));
                            m.extra.ints[5] =
                                24000 + self.world.random.next_int_bound(24000).unwrap_or(12000);
                        }
                    }
                }
                "alexsmobs:crow" => {
                    // `EntityCrow.hurt`: drop beak item and dismount shoulder on hurt!
                    if self.remote.is_none() && m.hurt_time >= 9 {
                        let prev = self.alexs_mobs.crow_last_hurt_age.get(&m.id).copied();
                        if prev != Some(m.age as i32 - (10 - m.hurt_time)) {
                            self.alexs_mobs
                                .crow_last_hurt_age
                                .insert(m.id, m.age as i32 - (10 - m.hurt_time));
                            if let Some(beak) =
                                m.extra.slot_stack(horizon_items::equipment::MAINHAND).cloned()
                            {
                                m.extra.set_slot_stack(horizon_items::equipment::MAINHAND, None);
                                self.alexs_mobs.crow_beak_ticks.remove(&m.id);
                                drops.push((beak, mob_at));
                            }
                            if m.extra.passenger {
                                crow_hurt_dismounts.push(m.id);
                            }
                        }
                    }

                    if m.extra.sitting || m.extra.passenger || m.extra.in_love > 0 {
                        m.extra.flag = false;
                        self.alexs_mobs.crow_walk_idle.remove(&m.id);
                    } else if !m.on_ground && !m.fluids.in_water && !m.is_baby() && m.velocity.y < -0.05 {
                        // Spread wings smoothly while airborne/falling so Crow never looks hunched/sitting!
                        m.extra.flag = true;
                    }
                    if m.extra.flag && m.on_ground && m.extra.counter2 > 10 {
                        m.extra.flag = false;
                        self.alexs_mobs.crow_walk_idle.remove(&m.id);
                    }
                    let is_sitting_or_passenger = m.extra.sitting || m.extra.passenger;
                    if is_sitting_or_passenger {
                        st.sit = (st.sit + 1.0).min(5.0);
                        st.fly = (st.fly - 1.0).max(0.0);
                        m.nav_stop();
                    } else {
                        st.sit = (st.sit - 1.0).max(0.0);
                        if m.extra.flag {
                            st.fly = (st.fly + 1.0).min(5.0);
                        } else {
                            st.fly = (st.fly - 1.0).max(0.0);
                        }
                    }

                    // BreedGoal: adult crows in love seek a nearby partner to breed.
                    if self.remote.is_none()
                        && !m.is_baby()
                        && !is_sitting_or_passenger
                        && m.extra.in_love > 0
                        && !matched_love_pairs.contains(&m.id)
                        && let Some((partner_id, _, ppos, ..)) = mob_snap.iter().find(|(id, k, pos, baby, _, love, ..)| {
                            *id != m.id
                                && k == "alexsmobs:crow"
                                && !baby
                                && *love > 0
                                && !matched_love_pairs.contains(id)
                                && pos.distance_squared(m.position) < 64.0
                        })
                    {
                        if ppos.distance_squared(m.position) < 4.0 {
                            matched_love_pairs.insert(m.id);
                            matched_love_pairs.insert(*partner_id);
                            m.extra.in_love = 0;
                            bred_babies.push(("alexsmobs:crow", Vec3::new((m.position.x + ppos.x) * 0.5, m.position.y, (m.position.z + ppos.z) * 0.5)));
                            particles_to_spawn.push((ParticleType::Heart, mob_at, [0.0, 0.05, 0.0]));
                        } else {
                            m.ai.mov.set_wanted(ppos.x, ppos.y, ppos.z, 1.0);
                        }
                    }

                    // Decay pumpkin flee flag & advance peck animation.
                    if let Some(f) = self.alexs_mobs.crow_pumpkin_flee.get_mut(&m.id) {
                        *f -= 1;
                        if *f <= 0 {
                            self.alexs_mobs.crow_pumpkin_flee.remove(&m.id);
                        }
                    }
                    if let Some(atick) = self.alexs_mobs.crow_attack_tick.get_mut(&m.id) {
                        *atick -= 1;
                        st.attack = (st.attack + 1.0).min(5.0);
                        m.extra.ints[1] = 1;
                        if *atick <= 0 {
                            self.alexs_mobs.crow_attack_tick.remove(&m.id);
                            m.extra.ints[1] = 0;
                        }
                    } else {
                        st.attack = (st.attack - 1.0).max(0.0);
                        m.extra.ints[1] = 0;
                    }

                    // CrowAIMelee: circle overhead (`yLevel + 2`) before diving in to peck (`4` undead, `1` else).
                    if self.remote.is_none()
                        && !m.extra.sitting
                        && m.extra.counter != 3
                        && let Some(Who::Mob(tid)) = m.ai.target
                        && let Some((_, tkind, tpos, ..)) = mob_snap.iter().find(|(id, ..)| *id == tid)
                    {
                        m.extra.flag = true;
                        let cticks = self.alexs_mobs.crow_circle_ticks.entry(m.id).or_insert(0);
                        *cticks += 1;
                        if (*cticks % 50) < 20 && tpos.distance_squared(m.position) > 9.0 {
                            let angle = (*cticks as f64) * 0.22;
                            m.ai.mov.set_wanted(
                                tpos.x + angle.sin() * 3.0,
                                tpos.y + 2.2,
                                tpos.z + angle.cos() * 3.0,
                                1.25,
                            );
                        } else {
                            m.ai.mov.set_wanted(tpos.x, tpos.y + 1.2, tpos.z, 1.3);
                        }
                        if tpos.distance_squared(m.position) < 4.0
                            && !self.alexs_mobs.crow_attack_tick.contains_key(&m.id)
                        {
                            self.alexs_mobs.crow_attack_tick.insert(m.id, 7);
                            m.extra.ints[1] = 1;
                            let is_undead = matches!(
                                tkind.as_str(),
                                "minecraft:zombie"
                                    | "minecraft:zombie_villager"
                                    | "minecraft:husk"
                                    | "minecraft:drowned"
                                    | "minecraft:skeleton"
                                    | "minecraft:stray"
                                    | "minecraft:wither_skeleton"
                                    | "minecraft:bogged"
                                    | "minecraft:phantom"
                                    | "minecraft:zombified_piglin"
                                    | "minecraft:zoglin"
                            );
                            let dmg = if is_undead { 4.0 } else { 1.0 };
                            mob_melee_hits.push((m.id, tid, dmg, m.position, None));
                        }
                    }

                    // Beak held item tick: edible after 60t -> 30% pumpkin_seeds tame; Command 3 -> AIDepositChests!
                    let holding_item = m.extra.slot_stack(horizon_items::equipment::MAINHAND).cloned();
                    if let Some(held) = holding_item {
                        let gather_mode = m.extra.tame && m.extra.counter == 3;
                        if gather_mode {
                            if let Some((chest_pos, frame_pos, _)) = frames_snap
                                .iter()
                                .filter(|(_, _, item_id)| *item_id == *held.item)
                                .min_by_key(|(_, fp, _)| {
                                    let dx = fp[0] as f64 - m.position.x;
                                    let dy = fp[1] as f64 - m.position.y;
                                    let dz = fp[2] as f64 - m.position.z;
                                    (dx * dx + dy * dy + dz * dz) as i64
                                })
                            {
                                let fvec = Vec3::new(frame_pos[0] as f64 + 0.5, frame_pos[1] as f64 + 0.5, frame_pos[2] as f64 + 0.5);
                                if fvec.distance_squared(m.position) < 4.0 {
                                    chest_deposits.push((m.id, (chest_pos[0], chest_pos[1], chest_pos[2]), held.clone()));
                                    self.alexs_mobs.crow_attack_tick.insert(m.id, 7);
                                    m.extra.ints[1] = 1;
                                } else {
                                    m.extra.flag = true;
                                    m.ai.mov.set_wanted(fvec.x, fvec.y + 0.4, fvec.z, 1.1);
                                }
                            }
                        } else if is_crow_edible_stack(&held, self.res.items())
                            && (!m.extra.tame || m.health < m.kind.max_health)
                        {
                            let (ht, thrower) = self.alexs_mobs.crow_beak_ticks.entry(m.id).or_insert((0, None));
                            *ht += 1;
                            if *ht > 60 {
                                let thrower_uuid = *thrower;
                                let is_pumpkin = &*held.item == "minecraft:pumpkin_seeds";
                                m.extra.set_slot_stack(horizon_items::equipment::MAINHAND, None);
                                self.alexs_mobs.crow_beak_ticks.remove(&m.id);
                                m.health = (m.health + 4.0).min(m.kind.max_health);
                                if !m.extra.tame
                                    && is_pumpkin
                                    && self.world.random.next_int_bound(3).unwrap_or(1) == 0
                                {
                                    m.extra.tame = true;
                                    m.extra.owner = thrower_uuid.or(Some(default_owner));
                                    m.extra.counter = 1;
                                    particles_to_spawn.push((ParticleType::Heart, mob_at, [0.0, 0.04, 0.0]));
                                }
                                sounds_to_play.push(("minecraft:entity.parrot.eat", mob_at, 0.8, 1.1));
                            }
                        }
                    }

                    // Hay Block regeneration (`CROW_HOME_BLOCKS`), `PerchPos` persistence & Gather home return.
                    let facts = self.res.facts();
                    let px = m.position.x.floor() as i32;
                    let py = (m.position.y - 0.2).floor() as i32;
                    let pz = m.position.z.floor() as i32;
                    let below = self.world.block(px, py, pz);
                    if self.remote.is_none() && m.extra.tame {
                        if &*facts.get(below).name == "minecraft:hay_block" {
                            m.extra.home = Some([px, py, pz]);
                            let next_heal = *self.alexs_mobs.hay_heal_tick.entry(m.id).or_insert(now + 50);
                            if now >= next_heal {
                                if m.health < m.kind.max_health {
                                    m.health = (m.health + 1.0).min(m.kind.max_health);
                                }
                                self.alexs_mobs.hay_heal_tick.insert(m.id, now + 50);
                                particles_to_spawn.push((
                                    ParticleType::HappyVillager,
                                    [m.position.x, m.position.y + 0.4, m.position.z],
                                    [0.0, 0.03, 0.0],
                                ));
                            }
                        } else if m.extra.counter == 3
                            && m.extra.slot_stack(horizon_items::equipment::MAINHAND).is_none()
                            && let Some([hx, hy, hz]) = m.extra.home
                        {
                            let hvec = Vec3::new(hx as f64 + 0.5, hy as f64 + 1.1, hz as f64 + 0.5);
                            let d2 = hvec.distance_squared(m.position);
                            if d2 > 9.0 && d2 < 2304.0 {
                                m.extra.flag = true;
                                m.ai.mov.set_wanted(hvec.x, hvec.y, hvec.z, 1.0);
                            } else if &*facts.get(self.world.block(hx, hy, hz)).name != "minecraft:hay_block" {
                                m.extra.home = None;
                                particles_to_spawn.push((
                                    ParticleType::AngryVillager,
                                    [m.position.x, m.position.y + 0.4, m.position.z],
                                    [0.0, 0.03, 0.0],
                                ));
                            }
                        }
                    }

                    // Scare away from Carved Pumpkins & Jack o'Lanterns (`AIAvoidPumpkins`).
                    let mut avoiding_pumpkin = self.alexs_mobs.crow_pumpkin_flee.contains_key(&m.id);
                    if self.remote.is_none() && !m.extra.tame && now % 10 == 0 && !m.extra.sitting {
                        let cx = m.position.x.floor() as i32;
                        let cy = m.position.y.floor() as i32;
                        let cz = m.position.z.floor() as i32;
                        let mut pumpkin_at = None;
                        'scan: for dx in -6..=6 {
                            for dy in -2..=3 {
                                for dz in -6..=6 {
                                    let b = self.world.block(cx + dx, cy + dy, cz + dz);
                                    if matches!(&*facts.get(b).name, "minecraft:carved_pumpkin" | "minecraft:jack_o_lantern") {
                                        pumpkin_at = Some(Vec3::new(
                                            f64::from(cx + dx) + 0.5,
                                            f64::from(cy + dy),
                                            f64::from(cz + dz) + 0.5,
                                        ));
                                        break 'scan;
                                    }
                                }
                            }
                        }
                        if let Some(ppos) = pumpkin_at {
                            self.alexs_mobs.crow_pumpkin_flee.insert(m.id, 200);
                            avoiding_pumpkin = true;
                            m.extra.flag = true;
                            let away = m.position.subtract(ppos);
                            let len = (away.x * away.x + away.z * away.z).sqrt().max(0.1);
                            m.ai.mov.set_wanted(
                                m.position.x + (away.x / len) * 10.0,
                                m.position.y + 4.0,
                                m.position.z + (away.z / len) * 10.0,
                                1.25,
                            );
                        }
                    }

                    // `AIScatter`: wild crows fly away upward when non-sneaking survival player nears < 4 blocks.
                    let mut scattering = false;
                    if self.remote.is_none()
                        && !m.extra.tame
                        && let Some(p) = nearest_survival
                        && !p.crouching
                        && p.pos.distance_squared(m.position) < 16.0
                    {
                        scattering = true;
                        m.extra.flag = true;
                        let away = m.position.subtract(p.pos);
                        let len = (away.x * away.x + away.z * away.z).sqrt().max(0.1);
                        m.ai.mov.set_wanted(
                            m.position.x + (away.x / len) * 10.0,
                            m.position.y + 4.5,
                            m.position.z + (away.z / len) * 10.0,
                            1.15,
                        );
                    }

                    // Seek & pick up dropped seeds/food (or any item in Command 3 Gather) into beak.
                    let mut busy_seeking_item = false;
                    let beak_empty = m.extra.slot_stack(horizon_items::equipment::MAINHAND).is_none();
                    if self.remote.is_none() && !m.extra.sitting && beak_empty && !avoiding_pumpkin && !scattering {
                        let gather_mode = m.extra.tame && m.extra.counter == 3;
                        for (di, item) in self.dropped.iter().enumerate() {
                            if consumed_dropped_indices.contains(&di) {
                                continue;
                            }
                            let edible = is_crow_edible_stack(&item.stack, self.res.items());
                            if (edible || gather_mode) && item.position.distance_squared(m.position) < 256.0 {
                                busy_seeking_item = true;
                                if item.position.distance_squared(m.position) < 2.5 {
                                    consumed_dropped_indices.push(di);
                                    let single = ItemStack { count: 1, ..item.stack.clone() };
                                    m.extra.set_slot_stack(horizon_items::equipment::MAINHAND, Some(single));
                                    self.alexs_mobs.crow_beak_ticks.insert(m.id, (0, item.thrower));
                                    self.alexs_mobs.crow_attack_tick.insert(m.id, 7);
                                    m.extra.ints[1] = 1;
                                } else {
                                    if item.position.distance_squared(m.position) > 9.0 || !m.on_ground {
                                        m.extra.flag = true;
                                    }
                                    m.ai.mov.set_wanted(
                                        item.position.x,
                                        item.position.y + 0.3,
                                        item.position.z,
                                        1.1,
                                    );
                                }
                                break;
                            }
                        }
                    }

                    // `CrowAICircleCrops`: circle crops up to 200t, then descend and peck (`age - 1` or destroy when 0).
                    if self.remote.is_none()
                        && mob_griefing
                        && !m.extra.tame
                        && !m.is_baby()
                        && beak_empty
                        && !avoiding_pumpkin
                        && !scattering
                        && !busy_seeking_item
                    {
                        if let Some((cp, ctick)) = self.alexs_mobs.crow_crop_raid.get_mut(&m.id) {
                            let b = self.world.block(cp[0], cp[1], cp[2]);
                            let bname = &*facts.get(b).name;
                            if !matches!(
                                bname,
                                "minecraft:wheat" | "minecraft:carrots" | "minecraft:potatoes" | "minecraft:beetroots"
                            ) {
                                self.alexs_mobs.crow_crop_raid.remove(&m.id);
                            } else {
                                busy_seeking_item = true;
                                *ctick += 1;
                                let cvec = Vec3::new(cp[0] as f64 + 0.5, cp[1] as f64 + 0.4, cp[2] as f64 + 0.5);
                                if *ctick < 160 {
                                    let angle = (*ctick as f64) * 0.16;
                                    m.extra.flag = true;
                                    m.ai.mov.set_wanted(
                                        cvec.x + angle.sin() * 2.4,
                                        cvec.y + 2.2,
                                        cvec.z + angle.cos() * 2.4,
                                        1.05,
                                    );
                                } else if cvec.distance_squared(m.position) < 2.5 {
                                    self.alexs_mobs.crow_attack_tick.insert(m.id, 7);
                                    m.extra.ints[1] = 1;
                                    crop_destroys.push(*cp);
                                    self.alexs_mobs.crow_crop_raid.remove(&m.id);
                                } else {
                                    m.extra.flag = true;
                                    m.ai.mov.set_wanted(cvec.x, cvec.y, cvec.z, 1.1);
                                }
                            }
                        } else if now % 20 == 0 {
                            let cx = m.position.x.floor() as i32;
                            let cy = m.position.y.floor() as i32;
                            let cz = m.position.z.floor() as i32;
                            'cscan: for dx in -6..=6 {
                                for dy in -2..=2 {
                                    for dz in -6..=6 {
                                        let b = self.world.block(cx + dx, cy + dy, cz + dz);
                                        let bname = &*facts.get(b).name;
                                        if matches!(bname, "minecraft:wheat" | "minecraft:carrots" | "minecraft:potatoes" | "minecraft:beetroots") {
                                            let age = self.pack.assets.registry.state(b).and_then(|s| s.properties.get("age")).and_then(|v| v.parse::<i32>().ok()).unwrap_or(0);
                                            if age > 0 {
                                                self.alexs_mobs.crow_crop_raid.insert(m.id, ([cx + dx, cy + dy, cz + dz], 0));
                                                break 'cscan;
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    }

                    // Tamed Crow: `CrowAIFollowOwner` + Shoulder Perching (Command 1).
                    if self.remote.is_none()
                        && m.extra.tame
                        && m.extra.counter == 1
                        && !m.extra.sitting
                        && let Some(op) = owner_player
                    {
                        let d2 = op.pos.distance_squared(m.position);
                        let circle = self.alexs_mobs.crow_circle_ticks.entry(m.id).or_insert(0);
                        *circle += 1;
                        if d2 > 64.0 || m.extra.flag {
                            m.extra.flag = true;
                        }
                        if d2 > 225.0 {
                            m.ai.mov.set_wanted(op.pos.x, op.pos.y + 1.8, op.pos.z, 1.25);
                        } else if *circle > 50 && !op.crouching && !op.fall_flying {
                            m.extra.flag = true;
                            m.ai.mov.set_wanted(op.pos.x, op.pos.y + 1.6, op.pos.z, 0.9);
                            if d2 < 4.0 {
                                *circle = 0;
                                shoulder_perches.push((m.id, op.conn));
                            }
                        } else if d2 > 16.0 {
                            let angle = (*circle as f64) * 0.14;
                            m.ai.mov.set_wanted(
                                op.pos.x + angle.sin() * 2.2,
                                op.pos.y + 2.1,
                                op.pos.z + angle.cos() * 2.2,
                                0.95,
                            );
                        }
                    } else if self.remote.is_none()
                        && !m.extra.sitting
                        && !m.extra.passenger
                        && !avoiding_pumpkin
                        && !scattering
                        && !busy_seeking_item
                        && m.ai.target.is_none()
                        && beak_empty
                    {
                        // `EntityCrow.AIWalkIdle`: alternating flight (`timeFlying < 50` -> soar, `>= 50` -> `getBlockGrounding`) and ground stroll (`LandRandomPos`).
                        let cx = m.position.x.floor() as i32;
                        let cy = m.position.y.floor() as i32;
                        let cz = m.position.z.floor() as i32;
                        let over_water = {
                            let mut found_water = false;
                            for dy in 1..=8 {
                                let b = self.world.block(cx, cy - dy, cz);
                                if facts.get(b).fluid == Fluid::Water || facts.get(b).full_collision {
                                    found_water = facts.get(b).fluid == Fluid::Water;
                                    break;
                                }
                            }
                            found_water
                        };
                        if let Some((flight_target, target, ttl)) = self.alexs_mobs.crow_walk_idle.get_mut(&m.id) {
                            *ttl -= 1;
                            let dx = target[0] - m.position.x;
                            let dy = target[1] - m.position.y;
                            let dz = target[2] - m.position.z;
                            let dist2 = dx * dx + dy * dy + dz * dz;
                            if *flight_target {
                                if (m.on_ground && m.extra.counter2 > 10) || dist2 < 2.25 || *ttl <= 0 {
                                    if m.on_ground {
                                        m.extra.flag = false;
                                    }
                                    self.alexs_mobs.crow_walk_idle.remove(&m.id);
                                } else {
                                    m.extra.flag = true;
                                    m.ai.mov.set_wanted(target[0], target[1], target[2], 1.0);
                                }
                            } else if !m.on_ground {
                                m.extra.flag = true;
                                self.alexs_mobs.crow_walk_idle.remove(&m.id);
                            } else {
                                m.extra.flag = false;
                                if dist2 < 1.5 || *ttl <= 0 {
                                    self.alexs_mobs.crow_walk_idle.remove(&m.id);
                                } else {
                                    m.ai.mov.set_wanted(target[0], target[1], target[2], 1.0);
                                }
                            }
                        } else if m.extra.flag || over_water || !m.on_ground || self.world.random.next_int_bound(30).unwrap_or(1) == 0 {
                            let flight_target = if over_water || !m.on_ground {
                                true
                            } else {
                                self.world.random.next_boolean()
                            };
                            if flight_target {
                                let want_grounding = (m.extra.counter2 >= 50 || !m.on_ground) && !over_water;
                                let angle = self.world.random.next_float() * std::f32::consts::TAU;
                                let dist = if want_grounding {
                                    4.0 + self.world.random.next_float() * 6.0
                                } else {
                                    6.0 + self.world.random.next_float() * 8.0
                                };
                                let tx = m.position.x + f64::from(angle.cos() * dist);
                                let tz = m.position.z + f64::from(angle.sin() * dist);
                                let gx = tx.floor() as i32;
                                let gz = tz.floor() as i32;
                                let ty = if want_grounding {
                                    let mut ground_y = None;
                                    for gy in (cy - 14..=cy + 4).rev() {
                                        if self.world.shape.contains_y(gy) && self.world.shape.contains_y(gy + 1) {
                                            let b = self.world.block(gx, gy, gz);
                                            let above = self.world.block(gx, gy + 1, gz);
                                            if !facts.is_air(b) && facts.get(b).full_collision && facts.get(b).fluid == Fluid::None && facts.is_air(above) {
                                                ground_y = Some(f64::from(gy) + 1.02);
                                                break;
                                            }
                                        }
                                    }
                                    ground_y.unwrap_or(m.position.y - 2.0)
                                } else {
                                    m.position.y + 2.0 + f64::from(self.world.random.next_int_bound(4).unwrap_or(1))
                                };
                                m.extra.flag = true;
                                m.ai.mov.set_wanted(tx, ty, tz, 1.0);
                                self.alexs_mobs.crow_walk_idle.insert(m.id, (true, [tx, ty, tz], 90));
                            } else {
                                let dx = self.world.random.next_int_bound(13).unwrap_or(6) - 6;
                                let dz = self.world.random.next_int_bound(13).unwrap_or(6) - 6;
                                if dx != 0 || dz != 0 {
                                    let (gx, gz) = (cx + dx, cz + dz);
                                    for gy in (cy - 3..=cy + 3).rev() {
                                        if self.world.shape.contains_y(gy) && self.world.shape.contains_y(gy + 1) {
                                            let b = self.world.block(gx, gy, gz);
                                            let above = self.world.block(gx, gy + 1, gz);
                                            if !facts.is_air(b) && facts.get(b).full_collision && facts.get(b).fluid == Fluid::None && facts.is_air(above) {
                                                let (tx, ty, tz) = (f64::from(gx) + 0.5, f64::from(gy) + 1.0, f64::from(gz) + 0.5);
                                                m.ai.mov.set_wanted(tx, ty, tz, 1.0);
                                                self.alexs_mobs.crow_walk_idle.insert(m.id, (false, [tx, ty, tz], 60));
                                                break;
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
                _ => {
                    pack1_indices.push(cur_idx);
                    continue;
                }
            }

            citadel::set_anim_progress(m.id, *st);
        }

        if self.remote.is_none() {
            for pi in pack1_indices {
                self.tick_pack1_mob_server(
                    pi,
                    now,
                    &live_players,
                    &mob_snap,
                    &mut drops,
                    &mut particles_to_spawn,
                    &mut item_crumbs,
                    &mut sounds_to_play,
                    &mut consumed_dropped_indices,
                    &mut mob_melee_hits,
                    &mut player_melee_hits,
                    &mut bred_babies,
                    &mut matched_love_pairs,
                );
            }
        }

        // Apply post-loop world effects safely without `&mut self.mobs` borrow conflicts.
        for di in {
            consumed_dropped_indices.sort_unstable();
            consumed_dropped_indices.dedup();
            consumed_dropped_indices.into_iter().rev()
        } {
            if di < self.dropped.len() {
                if self.dropped[di].stack.count > 1 {
                    self.dropped[di].stack.count -= 1;
                } else {
                    self.dropped.remove(di);
                }
            }
        }
        for (bear_id, hpos, bear_pos) in hive_raids_completed {
            let state = self.world.block(hpos[0], hpos[1], hpos[2]);
            let level = self
                .pack
                .assets
                .registry
                .state(state)
                .and_then(|s| s.properties.get("honey_level"))
                .and_then(|v| v.parse::<i32>().ok())
                .unwrap_or(0);
            if level > 0 {
                for _ in 0..level {
                    drops.push((
                        ItemStack::new("minecraft:honeycomb", 1),
                        [hpos[0] as f64 + 0.5, hpos[1] as f64 + 0.5, hpos[2] as f64 + 0.5],
                    ));
                }
                if let Some(reset) = self.with_props(state, &[("honey_level", "0")]) {
                    let _ = self.level_set(hpos, reset);
                }
                let facing = self
                    .pack
                    .assets
                    .registry
                    .state(state)
                    .and_then(|s| s.properties.get("facing").map(String::as_str))
                    .unwrap_or("north");
                let dir_vec = match facing {
                    "south" => [0, 1],
                    "east" => [1, 0],
                    "west" => [-1, 0],
                    _ => [0, -1],
                };
                self.empty_hive(hpos, dir_vec, Release::Emergency);
                for m in &mut self.mobs {
                    if m.kind.id == "minecraft:bee" && m.position.distance_squared(bear_pos) < 225.0 {
                        m.extra.anger = 100;
                        m.ai.target = Some(Who::Mob(bear_id));
                    }
                }
                self.emit_sound(
                    "minecraft:block.beehive.shear",
                    [hpos[0] as f64 + 0.5, hpos[1] as f64 + 0.5, hpos[2] as f64 + 0.5],
                    1.0,
                    0.8,
                );
            }
        }
        for cp in crop_destroys {
            let state = self.world.block(cp[0], cp[1], cp[2]);
            let age = self
                .pack
                .assets
                .registry
                .state(state)
                .and_then(|s| s.properties.get("age"))
                .and_then(|v| v.parse::<i32>().ok())
                .unwrap_or(0);
            if age > 0 {
                let next_age = (age - 1).to_string();
                if let Some(updated) = self.with_props(state, &[("age", &next_age)]) {
                    let _ = self.level_set(cp, updated);
                }
            } else {
                let bpos = horizon_core::position::BlockPos::new(cp[0], cp[1], cp[2]);
                self.with_level(|_, level, _| level.drop_resources_now(bpos, state));
                if let Some(air) = self.pack.assets.registry.default_state("minecraft:air") {
                    let _ = self.level_set(cp, air);
                }
            }
            self.emit_sound(
                "minecraft:block.crop.break",
                [cp[0] as f64 + 0.5, cp[1] as f64 + 0.5, cp[2] as f64 + 0.5],
                0.8,
                1.0,
            );
        }
        for (crow_id, chest_pos, stack) in chest_deposits {
            let remaining = self.insert_stack_into_container(chest_pos, stack);
            if let Some(crow) = self.mobs.iter_mut().find(|m| m.id == crow_id) {
                crow.extra.set_slot_stack(horizon_items::equipment::MAINHAND, remaining);
            }
        }
        for (crow_id, conn_opt) in shoulder_perches {
            match conn_opt {
                Some(conn) => {
                    let _ = self.as_guest(conn, |g| g.crow_to_shoulder(crow_id));
                }
                None => {
                    let _ = self.crow_to_shoulder(crow_id);
                }
            }
        }
        for crow_id in crow_hurt_dismounts {
            if let Some(crow) = self.mobs.iter_mut().find(|m| m.id == crow_id) {
                crow.extra.mount = None;
                crow.extra.passenger = false;
            }
        }
        for (mob_id, dmg, from, swipe_knock, conn_opt) in player_melee_hits {
            match conn_opt {
                Some(conn) => {
                    let _ = self.as_guest(conn, |g| {
                        let hit = g.hurt_player_from(
                            dmg,
                            Some(from),
                            "minecraft:mob_attack",
                            Some(Some(mob_id)),
                            false,
                        );
                        if hit
                            && let Some([kx, kz]) = swipe_knock
                            && let Some(p) = g.player.as_mut()
                        {
                            p.velocity.x += kx;
                            p.velocity.z += kz;
                            p.health.sync_velocity = true;
                        }
                        hit
                    });
                }
                None => {
                    let hit = self.hurt_player_from(
                        dmg,
                        Some(from),
                        "minecraft:mob_attack",
                        Some(Some(mob_id)),
                        false,
                    );
                    if hit
                        && let Some([kx, kz]) = swipe_knock
                        && let Some(p) = self.player.as_mut()
                    {
                        p.velocity.x += kx;
                        p.velocity.z += kz;
                    }
                }
            }
        }
        for (attacker_id, target_id, dmg, from, knockback) in mob_melee_hits {
            let hit = self.mob_hits_mob(
                target_id,
                dmg,
                Damage {
                    kind: DamageKind::MobAttack,
                    attacker: Some(Who::Mob(attacker_id)),
                    from: Some([from.x, from.y, from.z]),
                    attacker_species: None,
                },
            );
            if hit && let Some([kx, kz]) = knockback
                && let Some(t) = self.mobs.iter_mut().find(|m| m.id == target_id) {
                    t.velocity.x += kx;
                    t.velocity.y += 0.2;
                    t.velocity.z += kz;
                }
        }
        for (kind, pos) in bred_babies {
            let _ = self.spawn_alexs_mob_at(kind, pos, true);
        }
        for (at, conn_opt) in freddy_jumpscares {
            match conn_opt {
                Some(conn) => {
                    let _ = self.as_guest(conn, |g| {
                        let max_hp = g
                            .player
                            .as_mut()
                            .and_then(|p| p.attribute("minecraft:max_health").ok())
                            .unwrap_or(20.0) as f32;
                        let amount = if g.level.hardcore { (max_hp - 1.0).max(0.0) } else { max_hp + 1000.0 };
                        g.mob_hits_player(amount, at, "minecraft:mob_attack")
                    });
                }
                None => {
                    let max_hp = self
                        .player
                        .as_mut()
                        .and_then(|p| p.attribute("minecraft:max_health").ok())
                        .unwrap_or(20.0) as f32;
                    let amount = if self.level.hardcore { (max_hp - 1.0).max(0.0) } else { max_hp + 1000.0 };
                    self.mob_hits_player(amount, at, "minecraft:mob_attack");
                }
            }
            self.emit_sound("alexsmobs:grizzly_bear_hurt", at, 1.6, 0.7);
        }
        for (duration, p_at, conn_opt) in power_down_grants {
            if let Some(def) = horizon_client::brewing::effect("alexsmobs:power_down") {
                let mut inst = horizon_client::effects::EffectInstance::from_def(def, duration, 0);
                inst.visible = false;
                inst.show_icon = true;
                match conn_opt {
                    Some(conn) => {
                        let _ = self.as_guest(conn, |g| g.add_player_effect(inst));
                    }
                    None => {
                        let _ = self.add_player_effect(inst);
                    }
                }
                self.emit_sound("alexsmobs:april_fools_power_outage", p_at, 1.5, 1.0);
            }
        }

        for id in dead_ids {
            self.alexs_mobs.anim.remove(&id);
            self.alexs_mobs.next_shed_tick.remove(&id);
            self.alexs_mobs.honey_until_tick.remove(&id);
            self.alexs_mobs.stand_until_tick.remove(&id);
            self.alexs_mobs.hay_heal_tick.remove(&id);
            self.alexs_mobs.bear_eating.remove(&id);
            self.alexs_mobs.bear_eat_forced_sit.remove(&id);
            self.alexs_mobs.bear_posture_timers.remove(&id);
            self.alexs_mobs.bear_snow_timer.remove(&id);
            self.alexs_mobs.bear_anim_timer.remove(&id);
            self.alexs_mobs.client_anim_seq.remove(&id);
            self.alexs_mobs.beehive_raid.remove(&id);
            self.alexs_mobs.freddy_states.remove(&id);
            self.alexs_mobs.roadrunner_attack_tick.remove(&id);
            self.alexs_mobs.crow_attack_tick.remove(&id);
            self.alexs_mobs.crow_last_hurt_age.remove(&id);
            self.alexs_mobs.crow_beak_ticks.remove(&id);
            self.alexs_mobs.crow_circle_ticks.remove(&id);
            self.alexs_mobs.crow_crop_raid.remove(&id);
            self.alexs_mobs.crow_pumpkin_flee.remove(&id);
            self.alexs_mobs.crow_walk_idle.remove(&id);
            self.alexs_mobs.rattlesnake_runtime.remove(&id);
            self.alexs_mobs.fly_nether_ticks.remove(&id);
            self.alexs_mobs.raccoon_runtime.remove(&id);
            self.alexs_mobs.eagle_runtime.remove(&id);
            self.alexs_mobs.blue_jay_blue_time.remove(&id);
            self.alexs_mobs.mosquito_drink_ticks.remove(&id);
            citadel::remove_anim_progress(id);
        }
        for (stack, pos, vel) in item_crumbs {
            let opts = self.item_particle(&stack);
            if self.player.is_some() && self.remote.is_none() {
                self.particles.add_with(&opts, pos, vel, false, false);
            }
        }
        for (kind, pos, vel) in particles_to_spawn {
            self.emit_particle(kind, pos, [0.15, 0.15, 0.15], vel, 1);
        }
        for (sound, at, vol, pitch) in sounds_to_play {
            self.emit_sound(sound, at, vol, pitch);
        }
        self.tick_pack2();
        self.tick_pack3();
        self.tick_pack4();
        for (stack, at) in drops {
            self.spawn_item(stack, at, [0.0, 0.15, 0.0], 10);
        }

        Ok(())
    }

    /// Client-side per-tick Alex's Mobs animation progression & client particles (`tick_remote`).
    pub(crate) fn tick_alexs_mobs_client(&mut self, running: bool) {
        self.tick_roadrunner_boots();
        self.tick_power_down();
        self.tick_pack1_effects();
        if !running {
            return;
        }
        let mut item_crumbs: Vec<(ItemStack, [f64; 3], [f64; 3])> = Vec::new();
        let mut pack1_client_updates: Vec<(u32, AnimProgress)> = Vec::new();

        for m in &mut self.mobs {
            if !m.kind.id.starts_with("alexsmobs:") || !m.alive() || m.removed {
                continue;
            }
            let st = self.alexs_mobs.anim.entry(m.id).or_default();
            st.begin_tick();

            match m.kind.id.as_str() {
                "alexsmobs:grizzly_bear" => {
                    if m.extra.sitting {
                        st.sit = (st.sit + 1.0).min(10.0);
                    } else {
                        st.sit = (st.sit - 1.0).max(0.0);
                    }
                    let standing = m.extra.ints[0] != 0 || m.extra.variant == 3;
                    if standing && st.sit <= 0.0 {
                        st.stand = (st.stand + 0.8).min(10.0);
                    } else {
                        st.stand = (st.stand - 0.8).max(0.0);
                    }
                    st.eating = m.extra.ints[1] != 0;
                    st.honey = m.extra.flag;
                    st.snowy = m.extra.flag2;
                    st.freddy = m.extra.variant > 1;

                    let packed_anim = m.extra.ints[2];
                    let seq = packed_anim >> 8;
                    if seq != 0 && self.alexs_mobs.client_anim_seq.get(&m.id).copied() != Some(seq) {
                        self.alexs_mobs.client_anim_seq.insert(m.id, seq);
                        let kind = BearAnim::from_i32(packed_anim & 0xFF);
                        if kind != BearAnim::None {
                            self.alexs_mobs.bear_anim_timer.insert(m.id, (kind, 0));
                        }
                    }
                    if let Some((kind, tick)) = self.alexs_mobs.bear_anim_timer.get_mut(&m.id) {
                        *tick += 1;
                        let dur = match kind {
                            BearAnim::Maul => 20,
                            BearAnim::SwipeR | BearAnim::SwipeL => 15,
                            BearAnim::Sniff => 12,
                            BearAnim::None => 0,
                        };
                        st.bear_anim = *kind;
                        st.bear_anim_tick = *tick;
                        if *tick >= dur {
                            self.alexs_mobs.bear_anim_timer.remove(&m.id);
                            st.bear_anim = BearAnim::None;
                            st.bear_anim_tick = 0;
                        }
                    } else if packed_anim == 0 {
                        st.bear_anim = BearAnim::None;
                        st.bear_anim_tick = 0;
                    }

                    if st.eating
                        && let Some(stack) = m.extra.slot_stack(horizon_items::equipment::MAINHAND).cloned()
                    {
                        let w = m.kind.width;
                        let h = m.kind.height;
                        for _ in 0..3 {
                            let ox = f64::from(self.world.random.next_float()) * w - w * 0.5;
                            let oy = h * 0.5 + f64::from(self.world.random.next_float()) * h * 0.5;
                            let oz = f64::from(self.world.random.next_float()) * w - w * 0.5;
                            let vx = self.world.random.next_gaussian() * 0.02;
                            let vy = self.world.random.next_gaussian() * 0.02;
                            let vz = self.world.random.next_gaussian() * 0.02;
                            item_crumbs.push((
                                stack.clone(),
                                [m.position.x + ox, m.position.y + oy, m.position.z + oz],
                                [vx, vy, vz],
                            ));
                        }
                    }
                }
                "alexsmobs:roadrunner" => {
                    st.meep = m.extra.flag
                        || is_april_fools_date()
                        || m.custom_name
                            .as_deref()
                            .is_some_and(|n| n.to_ascii_lowercase().contains("meep"));
                    if m.extra.ints[1] != 0 {
                        st.attack = (st.attack + 1.0).min(5.0);
                    } else {
                        st.attack = (st.attack - 1.0).max(0.0);
                    }
                }
                "alexsmobs:crow" => {
                    if m.extra.sitting || m.extra.mount.is_some() {
                        st.sit = (st.sit + 1.0).min(5.0);
                        st.fly = (st.fly - 1.0).max(0.0);
                    } else {
                        st.sit = (st.sit - 1.0).max(0.0);
                        if m.extra.flag {
                            st.fly = (st.fly + 1.0).min(5.0);
                        } else {
                            st.fly = (st.fly - 1.0).max(0.0);
                        }
                    }
                    if m.extra.ints[1] != 0 {
                        st.attack = (st.attack + 1.0).min(5.0);
                    } else {
                        st.attack = (st.attack - 1.0).max(0.0);
                    }
                }
                _ => {
                    pack1_client_updates.push((m.id, *st));
                }
            }
            citadel::set_anim_progress(m.id, *st);
        }
        for (mid, mut st) in pack1_client_updates {
            if let Some(m) = self.mobs.iter().find(|m| m.id == mid) {
                self.tick_pack1_mob_client(m, &mut st);
                if let Some(entry) = self.alexs_mobs.anim.get_mut(&mid) {
                    *entry = st;
                }
                citadel::set_anim_progress(mid, st);
            }
        }

        for (stack, pos, vel) in item_crumbs {
            let opts = self.item_particle(&stack);
            self.particles.add_with(&opts, pos, vel, false, false);
        }
    }

    fn tick_power_down(&mut self) {
        systems::tick_alexs_mobs_potion_effects(self);
        let active = self.potions.effects.get("alexsmobs:power_down").is_some();
        if active && let Some(p) = self.player.as_mut()
            && p.velocity.y > 0.0 && !p.fluids.was_touching_water {
                p.velocity.y = 0.0;
            }
        if active != self.alexs_mobs.power_down_speed_active {
            if let Some(p) = self.player.as_mut() {
                let _ = p.set_modifier(
                    "minecraft:movement_speed",
                    "alexsmobs:power_down",
                    -1.0,
                    "add_multiplied_base",
                    active,
                );
            }
            self.alexs_mobs.power_down_speed_active = active;
        }
    }

    fn tick_roadrunner_boots(&mut self) {
        let boots_equipped = self.armor[3]
            .as_ref()
            .is_some_and(|s| &*s.item == "alexsmobs:roadrunner_boots");
        let on_sand = if boots_equipped && let Some(p) = &self.player {
            let bx = p.position.x.floor() as i32;
            let by = (p.position.y - 0.1).floor() as i32;
            let bz = p.position.z.floor() as i32;
            let state = self.world.block(bx, by, bz);
            let block_id = &*self.res.facts().get(state).name;
            matches!(
                block_id,
                "minecraft:sand" | "minecraft:red_sand" | "minecraft:suspicious_sand"
            )
        } else {
            false
        };

        let should_boost = boots_equipped && on_sand;
        if should_boost != self.alexs_mobs.boots_speed_active {
            if let Some(p) = self.player.as_mut() {
                let _ = p.set_modifier(
                    "minecraft:movement_speed",
                    "alexsmobs:roadrunner_boots",
                    0.1,
                    "add_value",
                    should_boost,
                );
            }
            self.alexs_mobs.boots_speed_active = should_boost;
        }
    }

}
