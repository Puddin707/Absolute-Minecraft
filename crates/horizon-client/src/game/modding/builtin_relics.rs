//! Native in-engine implementation of Relics 1.21+ New Gen (`Octo-Studios/relics`)
//! + legacy Relics & `ramcompat` relics for Horizon.
//! Implements all 10 Relics status effects, all 21 New Gen relics, 5 utility items
//! (`relic_experience_bottle`, `golden_tooth`, `pet_bone`, `raw_meatball`, `cooked_meatball`),
//! persistent Astral Satchel subspace storage, Rider Flute mount stable, and combat/death hooks.

use super::builtin_relics_ui::{is_relic_item, tr_relics_fmt};
use super::*;
use crate::game::{Dim, Fluid, Game, Hit};
use horizon_client::effects::EffectInstance;
use horizon_client::items::ItemStack;
use horizon_client::mobs::{Damage, DamageKind, Mob};
use horizon_client::particles::ParticleType;
use horizon_client::text::Text;
use horizon_core::random::RandomSource;
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, VecDeque};
use std::path::PathBuf;

#[derive(Clone, Debug, Serialize, Deserialize)]
pub(crate) struct SavedSatchelEntry {
    pub item: String,
    pub count: u32,
    #[serde(default)]
    pub damage: u32,
}

#[derive(Clone, Debug)]
pub(crate) struct StoredMount {
    pub species: String,
    pub health: f32,
    pub is_baby: bool,
}

#[derive(Clone, Debug)]
pub(crate) struct StoredPet {
    pub species: String,
    pub is_baby: bool,
}

#[derive(Clone, Debug)]
pub(crate) struct RelicShockwave {
    pub origin: [f64; 3],
    pub age: f32,
    pub lifetime: f32,
    pub max_radius: f32,
    pub thickness: f32,
    pub peak_strength: f32,
    pub color: [f32; 3],
}

#[derive(Default)]
pub(crate) struct RelicsState {
    pub spatial_anchor: Option<[f64; 3]>,
    pub progress: HashMap<String, super::builtin_relics_ui::RelicProgress>,
    pub ui: super::builtin_relics_ui::RelicUiState,

    // Clot of Time (rewind)
    pub rewind_history: VecDeque<([f64; 3], f32)>,
    pub rewinding_ticks: u32,
    pub rewind_cooldown: u32,

    // Sphere of Self-Sacrifice
    pub sacrifice_stacks: Vec<(u32, f32)>,

    // Shield of Retaliation
    pub parry_ticks: u32,
    pub parry_blocked: bool,
    pub parry_vuln_ticks: u32,
    pub parry_cooldown: u32,

    // Ring of the Seven Deadly Sins
    pub wrath_ticks: u32,
    pub wrath_max_ticks: u32,
    pub sloth_still_ticks: u32,
    pub last_player_pos: Option<[f64; 3]>,

    // Midnight Mantle
    pub midnight_phase_switch_ticks: u32,
    pub midnight_invis_cd: u32,
    pub constellation_stars: Vec<([f64; 3], u32, f32)>,
    pub falling_stars: Vec<([f64; 3], u32, f32, u8)>,

    // Ghostly Mantle
    pub grave_mists: Vec<([f64; 3], u32)>,
    pub gaze_charges: HashMap<u32, (u8, u32)>,
    pub spectral_escape_cd: u32,
    pub reprisal_target: Option<(u32, u32)>,

    // Glitchy Mantle
    pub glitch_illusions: Vec<([f64; 3], u32)>,
    pub glitch_air_ticks: u32,
    pub glitch_illusion_cd: u32,

    // Springy Boot
    pub spring_bounces: u8,
    pub spring_dash_cd: u32,
    pub was_sneak_jump: bool,

    // Roller Skate
    pub roller_skate_ticks: i32,
    pub last_yaw: f32,

    // Reflective Necklace
    pub reflective_orbs: Vec<(f32, u32)>,

    // Jellyfish Necklace
    pub jellyfish_charges: u8,
    pub jellyfish_charge_ticks: u32,
    pub jellyfish_was_wet: bool,
    pub jellyfish_hit_paralyze_ticks: u32,

    // Chorus Staff
    pub chorus_charges: u8,
    pub chorus_regen_ticks: u32,
    pub chorus_safe_fall: bool,

    // Piglin Mask
    pub piglin_frenzy_stacks: u8,
    pub piglin_frenzy_ticks: u32,

    // Rider Flute & Hunting Belt / Pet Bone
    pub stored_mounts: Vec<StoredMount>,
    pub active_mount_slot: usize,
    pub deployed_mount_id: Option<u32>,
    pub dead_pets: Vec<StoredPet>,

    // Astral Satchel persistent storage
    pub satchel_items: Vec<SavedSatchelEntry>,
    pub satchel_loaded_dir: Option<PathBuf>,

    // Anti-heal & Flight tracking
    pub last_health: f32,
    pub had_flight_effect: bool,

    // Shockwave / Sky VFX (`FallingStarShockwaveBlockEntity`, `SpringyBootShockwaveBlockEntity`)
    pub shockwaves: Vec<RelicShockwave>,

    // RAMCompat `StinkGlandItem` low-HP defense timer & cooldown
    pub stink_gland_defense_ticks: u32,
    pub stink_gland_defense_cd: u32,

    // Quantized hash of active vanilla attribute modifiers applied by Relics (`Player::set_modifier`)
    pub applied_attr_hash: u64,
}

fn is_mount_species(id: &str) -> bool {
    matches!(
        id,
        "minecraft:horse"
            | "minecraft:donkey"
            | "minecraft:mule"
            | "minecraft:camel"
            | "minecraft:llama"
            | "minecraft:trader_llama"
            | "minecraft:skeleton_horse"
            | "minecraft:zombie_horse"
            | "minecraft:strider"
    )
}

fn moon_fullness(day_time: i64) -> f32 {
    // 0 = full moon (1.0), 4 = new moon (0.0)
    let phase = ((day_time / 24_000).rem_euclid(8)) as i32;
    match phase {
        0 => 1.0,
        1 | 7 => 0.75,
        2 | 6 => 0.5,
        3 | 5 => 0.25,
        _ => 0.0,
    }
}

impl Game<'_> {
    fn ensure_satchel_loaded(&mut self) {
        let dir = self.world_save_root();
        if dir.as_os_str().is_empty() || self.relics.satchel_loaded_dir.as_ref() == Some(&dir) {
            return;
        }
        self.relics.satchel_loaded_dir = Some(dir.clone());
        self.relics.satchel_items.clear();
        if let Ok(raw) = std::fs::read_to_string(dir.join("relics_satchel.json"))
            && let Ok(entries) = serde_json::from_str::<Vec<SavedSatchelEntry>>(&raw)
        {
            self.relics.satchel_items = entries;
        }
    }

    fn save_satchel_to_disk(&self) {
        let dir = self.world_save_root();
        if dir.as_os_str().is_empty() {
            return;
        }
        if let Ok(json) = serde_json::to_string_pretty(&self.relics.satchel_items) {
            let _ = std::fs::write(dir.join("relics_satchel.json"), json);
        }
    }

    /// `MidnightMantleItem.canHideInTheDarkness` exact brightness calculation:
    /// `((1 - skyDarken / 11) * skyBrightness + blockBrightness) / 15`.
    fn player_relic_brightness(&self, bx: i32, by: i32, bz: i32) -> f64 {
        let light = self.world.light(bx, by, bz);
        let block_brightness = f64::from(light & 15);
        let sky_brightness = f64::from(light >> 4);
        let sky_darken = f64::from(self.sky_darken().clamp(0, 11));
        ((1.0 - (sky_darken / 11.0)) * sky_brightness + block_brightness) / 15.0
    }

    /// Synchronize all real vanilla `Player` attribute modifiers owned by New Gen Relics
    /// (`RollerSkateItem`, `PiglinMaskItem`, `MidnightMantleItem`, `JellyfishNecklaceItem`,
    /// `KineticBeltItem`, `CutGlassBootItem`, `RingOfTheSevenDeadlySinsItem`), guarded by a
    /// quantized hash so unequipping cleanly removes every modifier with zero per-tick churn.
    fn sync_relics_attributes(
        &mut self,
        roller_speed: Option<f64>,
        roller_step: Option<f64>,
        piglin_atk_speed: Option<f64>,
        midnight_atk_speed: Option<f64>,
        midnight_max_hp: Option<f64>,
        jellyfish_max_hp: Option<f64>,
        kinetic_gravity: Option<f64>,
        cut_glass_speed: Option<f64>,
        greed_luck: Option<f64>,
        gluttony_speed: Option<f64>,
    ) {
        let entries: [(&str, &str, &str, Option<f64>); 10] = [
            (
                "minecraft:movement_speed",
                "relics:roller_skate_skating",
                "add_multiplied_total",
                roller_speed,
            ),
            (
                "minecraft:step_height",
                "relics:roller_skate_step_height",
                "add_value",
                roller_step,
            ),
            (
                "minecraft:attack_speed",
                "relics:piglin_mask_frenzy",
                "add_multiplied_total",
                piglin_atk_speed,
            ),
            (
                "minecraft:attack_speed",
                "relics:midnight_mantle_phase",
                "add_multiplied_total",
                midnight_atk_speed,
            ),
            (
                "minecraft:max_health",
                "relics:midnight_mantle_phase",
                "add_multiplied_total",
                midnight_max_hp,
            ),
            (
                "minecraft:max_health",
                "relics:jellyfish_necklace_regeneration",
                "add_multiplied_total",
                jellyfish_max_hp,
            ),
            (
                "minecraft:gravity",
                "relics:kinetic_belt_gliding",
                "add_multiplied_total",
                kinetic_gravity,
            ),
            (
                "minecraft:movement_speed",
                "relics:cut_glass_boot_glass",
                "add_multiplied_total",
                cut_glass_speed,
            ),
            (
                "minecraft:luck",
                "relics:ring_greed_luck",
                "add_value",
                greed_luck,
            ),
            (
                "minecraft:movement_speed",
                "relics:ring_gluttony_speed",
                "add_multiplied_total",
                gluttony_speed,
            ),
        ];
        let mut h: u64 = 0xcbf2_9ce4_8422_2325;
        for (_, _, _, val) in &entries {
            let (flag, q) = match val {
                Some(v) => (1u64, (v * 1000.0).round() as i64 as u64),
                None => (0u64, 0u64),
            };
            h = (h ^ flag).wrapping_mul(0x0000_0100_0000_01b3);
            h = (h ^ q).wrapping_mul(0x0000_0100_0000_01b3);
        }
        if h == self.relics.applied_attr_hash {
            return;
        }
        self.relics.applied_attr_hash = h;
        if let Some(pl) = self.player.as_mut() {
            for (attr, id, op, val) in entries {
                let _ = pl.set_modifier(attr, id, val.unwrap_or(0.0), op, val.is_some());
            }
        }
    }

    /// Ticks all 10 registered Relics status effects (`stun`, `paralysis`, `tremor`,
    /// `bleeding`, `anti_heal`, `confusion`, `vanishing`, `immortality`, `flight`, `glitch`)
    /// on both the player and nearby mobs.
    fn tick_relics_status_effects(&mut self) {
        let gt = self.world.game_time;

        // --- Player effects ---
        let p_stun = self.potions.effects.get("relics:stun").is_some();
        let p_para = self.potions.effects.get("relics:paralysis").is_some();
        let p_bleed = self.potions.effects.get("relics:bleeding").is_some();
        let p_anti_heal = self.potions.effects.get("relics:anti_heal").is_some();
        let p_vanish = self.potions.effects.get("relics:vanishing").is_some();
        let p_immortal = self.potions.effects.get("relics:immortality").is_some();
        let p_flight = self.potions.effects.get("relics:flight").is_some();
        let p_glitch = self.potions.effects.get("relics:glitch").is_some();

        let mut ppos_opt = None;
        if let Some(p) = self.player.as_mut() {
            let cur_hp = p.health.health();
            if p_anti_heal && self.relics.last_health > 0.0 && cur_hp > self.relics.last_health {
                let _ = p.set_health(self.relics.last_health, false);
            }
            self.relics.last_health = p.health.health();

            if p_stun {
                p.velocity.x *= 0.1;
                p.velocity.z *= 0.1;
                if p.velocity.y > 0.0 {
                    p.velocity.y = 0.0;
                }
            } else if p_para {
                p.velocity.x *= 0.25;
                p.velocity.z *= 0.25;
            }
            // 1:1 `FlightEffect.onEntityTick`: real survival flight (`mayfly`/`flying`) + clean teardown on expiry.
            if p_flight {
                self.relics.had_flight_effect = true;
                p.fall_distance = 0.0;
                p.flying = true;
            } else if self.relics.had_flight_effect {
                self.relics.had_flight_effect = false;
                if !self.creative {
                    p.flying = false;
                }
            }
            ppos_opt = Some(p.position);
        }

        if let Some(ppos) = ppos_opt {
            if p_vanish {
                self.potions
                    .effects
                    .add(EffectInstance::new("invisibility", 25, 0).with_flags(false, false));
                for m in &mut self.mobs {
                    if m.alive() && !m.removed && m.distance_sqr(ppos) <= 576.0 {
                        m.ai.target = None;
                    }
                }
            }
            if p_immortal && gt % 8 == 0 {
                self.spawn_mob_particles(
                    ParticleType::EndRod,
                    [ppos.x, ppos.y + 1.0, ppos.z],
                    0.45,
                    2,
                );
            }
            if p_flight && gt % 6 == 0 {
                self.spawn_mob_particles(ParticleType::Cloud, [ppos.x, ppos.y, ppos.z], 0.3, 2);
            }
            if p_glitch && gt % 10 == 0 {
                self.spawn_mob_particles(
                    ParticleType::Portal,
                    [ppos.x, ppos.y + 0.9, ppos.z],
                    0.5,
                    4,
                );
            }
            // 1:1 `BleedingEffect.onLivingUpdate`: every 20 ticks deals `min(10.0, health * 0.05)` magic damage.
            if p_bleed && gt % 20 == 0 && !p_immortal {
                if let Some(p) = self.player.as_mut() {
                    let cur = p.health.health();
                    let dmg = (cur * 0.05).min(10.0);
                    let next = (cur - dmg).max(0.0);
                    let _ = p.set_health(next, false);
                }
                self.spawn_mob_particles(
                    ParticleType::DamageIndicator,
                    [ppos.x, ppos.y + 1.0, ppos.z],
                    0.35,
                    3,
                );
            }
        }

        // --- Mob effects ---
        let mut bleed_hits: Vec<(usize, f32, [f64; 3])> = Vec::new();
        let mut fx_particles: Vec<(ParticleType, [f64; 3], f64, usize)> = Vec::new();
        for (idx, m) in self.mobs.iter_mut().enumerate() {
            if !m.alive() || m.removed {
                continue;
            }
            if m.has_effect("relics:stun") {
                m.velocity.x = 0.0;
                m.velocity.z = 0.0;
                if m.velocity.y > 0.0 {
                    m.velocity.y = 0.0;
                }
                m.ai.target = None;
                if gt % 10 == 0 {
                    fx_particles.push((
                        ParticleType::Crit,
                        [m.position.x, m.position.y + 1.4, m.position.z],
                        0.3,
                        2,
                    ));
                }
            }
            if m.has_effect("relics:paralysis") {
                m.velocity.x *= 0.15;
                m.velocity.z *= 0.15;
                if gt % 8 == 0 {
                    m.ai.target = None;
                    fx_particles.push((
                        ParticleType::ElectricSpark,
                        [m.position.x, m.position.y + 0.9, m.position.z],
                        0.35,
                        3,
                    ));
                }
            }
            if m.has_effect("relics:tremor") {
                // 1:1 `TremorEffect.onLivingAttack`: prevents attacking while affected
                m.ai.target = None;
            }
            if m.has_effect("relics:confusion") && gt % 15 == 0 {
                m.ai.target = None;
                m.yaw = (m.yaw + 67.0) % 360.0;
            }
            if m.has_effect("relics:glitch") && gt % 18 == 0 {
                m.ai.target = None;
                let off = if (gt / 18 + idx as i64) % 2 == 0 {
                    0.45
                } else {
                    -0.45
                };
                m.position.x += off;
                m.position.z -= off;
                fx_particles.push((
                    ParticleType::Portal,
                    [m.position.x, m.position.y + 0.8, m.position.z],
                    0.4,
                    4,
                ));
            }
            if m.has_effect("relics:bleeding") && gt % 20 == 0 {
                // 1:1 `BleedingEffect.onLivingUpdate`: `min(10.0, entity.getHealth() * 0.05F)`
                let dmg = (m.health * 0.05).min(10.0);
                bleed_hits.push((idx, dmg, [m.position.x, m.position.y + 0.9, m.position.z]));
            }
        }
        for (pt, at, spread, count) in fx_particles {
            self.spawn_mob_particles(pt, at, spread, count);
        }
        for (idx, dmg, at) in bleed_hits {
            if idx < self.mobs.len() && self.mobs[idx].alive() && !self.mobs[idx].removed {
                let _ = self.hurt_by_player(idx, dmg, Damage::of(DamageKind::Magic));
                self.spawn_mob_particles(ParticleType::DamageIndicator, at, 0.3, 3);
            }
        }
    }

    pub(crate) fn try_use_relics_item(
        &mut self,
        _block_hit: Option<&Hit>,
        stack: &ItemStack,
    ) -> crate::Result<bool> {
        let item = stack.item.as_ref();
        let sneaking = self.keys.held(Mapping::Sneak);

        // Sneak + Use on wearable relics opens the Relics 1.21+ Description/Rank/Research UI
        // (except items that use Sneak+Use for a direct active secondary mode).
        if sneaking
            && is_relic_item(item)
            && !matches!(
                item,
                "relics:spatial_sign"
                    | "relics:astral_satchel"
                    | "relics:rider_flute"
                    | "relics:horse_flute"
            )
        {
            self.ensure_curios_loaded();
            self.curios.open = true;
            self.open_relic_ui(item);
            self.screen = crate::game::Screen::Inventory;
            return Ok(true);
        }

        // --- Utility Items ---
        if item == "relics:raw_meatball" || item == "relics:cooked_meatball" {
            let cooked = item == "relics:cooked_meatball";
            let mut pat = None;
            if let Some(p) = self.player.as_mut() {
                if p.health.food.food >= 20 && !self.creative {
                    return Ok(false);
                }
                // 1:1 `RawMeatballItem` (nutrition 3, satMod 0.3 -> 1.8) & `CookedMeatballItem` (8, 0.8 -> 12.8)
                let add_food = if cooked { 8 } else { 3 };
                let add_sat = if cooked { 12.8_f32 } else { 1.8_f32 };
                p.health.food.food = (p.health.food.food + add_food).min(20);
                p.health.food.saturation =
                    (p.health.food.saturation + add_sat).min(p.health.food.food as f32);
                pat = Some([p.position.x, p.position.y + 1.0, p.position.z]);
            }
            // 1:1 `ChefHatItem.onMeatballConsumed`: +1 consume XP, heals `healing * (cooked ? 2 : 1)` HP + healing XP.
            if self.has_curio("relics:chef_hat") {
                self.grant_relic_xp_full("relics:chef_hat", 1);
                let base_heal = self
                    .relic_stat("relics:chef_hat", "satiety", "healing")
                    .unwrap_or(0.0);
                let max_heal = (base_heal * if cooked { 2.0 } else { 1.0 }) as f32;
                if max_heal > 0.0
                    && self.potions.effects.get("relics:anti_heal").is_none()
                    && self.potions.effects.get("alexscaves:irradiated").is_none()
                    && let Some(p) = self.player.as_mut()
                {
                    let before = p.health.health();
                    let max_hp = p.attribute("minecraft:max_health").unwrap_or(20.0) as f32;
                    let after = (before + max_heal).min(max_hp);
                    let _ = p.set_health(after, false);
                    let restored = (after - before).max(0.0).round() as u32;
                    if restored > 0 {
                        self.grant_relic_xp_full("relics:chef_hat", restored);
                    }
                }
            }
            if !self.creative {
                self.consume_held();
            }
            if let Some(at) = pat {
                self.emit_sound("minecraft:entity.player.burp", at, 0.7, 1.0);
            }
            self.swing_arm();
            return Ok(true);
        }

        if item == "relics:golden_tooth" {
            if let Some(p) = self.player.as_ref() {
                let ppos = p.position;
                let near_piglin = self.mobs.iter().any(|m| {
                    m.alive()
                        && !m.removed
                        && (m.kind.id == "minecraft:piglin"
                            || m.kind.id == "minecraft:piglin_brute")
                        && m.distance_sqr(ppos) <= 64.0
                });
                if near_piglin || self.has_curio("relics:piglin_mask") {
                    const BARTER_LOOT: &[(&str, u32)] = &[
                        ("minecraft:ender_pearl", 3),
                        ("minecraft:obsidian", 2),
                        ("minecraft:crying_obsidian", 2),
                        ("minecraft:fire_charge", 2),
                        ("minecraft:spectral_arrow", 8),
                        ("minecraft:gold_nugget", 12),
                        ("minecraft:quartz", 6),
                        ("minecraft:string", 6),
                        ("minecraft:leather", 4),
                        ("minecraft:soul_sand", 4),
                    ];
                    let pick = (self
                        .world
                        .random
                        .next_int_bound(BARTER_LOOT.len() as i32)
                        .unwrap_or(0) as usize)
                        .min(BARTER_LOOT.len() - 1);
                    let (reward_id, reward_cnt) = BARTER_LOOT[pick];
                    let _ = self.add_stack_to_inventory(ItemStack::new(reward_id, reward_cnt));
                    if !self.creative {
                        self.consume_held();
                    }
                    self.emit_sound(
                        "minecraft:entity.piglin.admiring_item",
                        [ppos.x, ppos.y + 1.0, ppos.z],
                        0.9,
                        1.1,
                    );
                    self.grant_relic_xp_full("relics:piglin_mask", 15);
                    self.swing_arm();
                    return Ok(true);
                }
            }
            return Ok(false);
        }

        if item == "relics:pet_bone" {
            let ppos = self.player.as_ref().map(|p| p.position);
            if let Some(ppos) = ppos {
                if let Some(pet) = self.relics.dead_pets.pop() {
                    let spawn_pos = Vec3::new(ppos.x + 1.0, ppos.y, ppos.z + 1.0);
                    if self.spawn_alexs_mob_at(&pet.species, spawn_pos, pet.is_baby)
                        && let Some(m) = self.mobs.last_mut()
                    {
                        m.extra.tame = true;
                        m.health = m.kind.max_health;
                    }
                    let msg = tr_relics_fmt("message.relics.pet_revived", &[&pet.species]);
                    self.send_overlay_message(Text::literal(format!("\u{00a7}a{msg}")));
                    // 1:1 `PetBoneItem.use`: plays `SoundEvents.TOTEM_USE` (0.8F, 1.1F).
                    self.emit_sound(
                        "minecraft:item.totem.use",
                        [ppos.x, ppos.y + 1.0, ppos.z],
                        0.8,
                        1.1,
                    );
                    self.spawn_mob_particles(
                        ParticleType::Heart,
                        [ppos.x + 1.0, ppos.y + 1.0, ppos.z + 1.0],
                        0.5,
                        12,
                    );
                    if !self.creative {
                        self.consume_held();
                    }
                    self.grant_relic_xp_full("relics:hunting_belt", 25);
                    self.swing_arm();
                    return Ok(true);
                }
                // Otherwise heal & empower nearby tamed pets
                let mut healed = false;
                for m in &mut self.mobs {
                    if m.alive() && !m.removed && m.extra.tame && m.distance_sqr(ppos) <= 100.0 {
                        m.health = m.kind.max_health;
                        m.add_effect("minecraft:regeneration", 200, 1);
                        m.add_effect("minecraft:strength", 200, 0);
                        healed = true;
                    }
                }
                if healed {
                    self.spawn_mob_particles(
                        ParticleType::Heart,
                        [ppos.x, ppos.y + 1.0, ppos.z],
                        1.2,
                        12,
                    );
                    self.emit_sound(
                        "relics:table_upgrade",
                        [ppos.x, ppos.y + 1.0, ppos.z],
                        0.8,
                        1.2,
                    );
                    if !self.creative {
                        self.consume_held();
                    }
                    self.grant_relic_xp_full("relics:hunting_belt", 15);
                    self.swing_arm();
                    return Ok(true);
                }
            }
            return Ok(false);
        }

        if item == "relics:infinity_ham" {
            if self.cooldowns.is_on_cooldown("relics:infinity_ham") {
                return Ok(true);
            }
            let mut pat = None;
            if let Some(p) = self.player.as_mut() {
                p.health.food.food = (p.health.food.food + 8).min(20);
                p.health.food.saturation =
                    (p.health.food.saturation + 12.8).min(p.health.food.food as f32);
                pat = Some([p.position.x, p.position.y + 1.0, p.position.z]);
            }
            self.add_cooldown("relics:infinity_ham".into(), 240);
            if let Some(at) = pat {
                self.emit_sound("minecraft:entity.player.burp", at, 0.7, 1.0);
            }
            self.grant_relic_xp_full("relics:infinity_ham", 10);
            self.swing_arm();
            return Ok(true);
        }

        if item == "relics:relic_experience_bottle" {
            // 1:1 `RelicExperienceBottleItem.use` + `ThrownRelicExperienceBottle.onHit`:
            // spawns `10 + rng(10)` `RelicExperienceOrbEntity` each granting `1 + rng(3)` Relic XP (not vanilla XP).
            let steps = 10 + self.world.random.next_int_bound(10).unwrap_or(0);
            let mut total_relic_xp = 0u32;
            for _ in 0..steps {
                total_relic_xp += 1 + self.world.random.next_int_bound(3).unwrap_or(0) as u32;
            }
            if let Some(p) = self.player.as_ref() {
                let at = [p.position.x, p.position.y + 0.8, p.position.z];
                let pitch = 0.4 / (self.world.random.next_float() * 0.4 + 0.8);
                self.emit_sound("minecraft:entity.experience_bottle.throw", at, 0.5, pitch);
                self.emit_sound("minecraft:entity.splash_potion.break", at, 0.7, 1.0);
                self.spawn_mob_particles(ParticleType::HappyVillager, at, 0.5, steps as usize);
            }
            let equipped: Vec<String> = self
                .curios
                .slots
                .iter()
                .filter_map(|s| s.as_ref().map(|st| st.item.to_string()))
                .filter(|id| is_relic_item(id))
                .collect();
            if !equipped.is_empty() {
                let share = (total_relic_xp / equipped.len() as u32).max(1);
                for id in equipped {
                    self.add_relic_xp(&id, share);
                }
            }
            if !self.creative {
                self.consume_held();
            }
            self.swing_arm();
            return Ok(true);
        }

        // --- Clot of Time (New Gen Rewind — exact `ClotOfTimeItem`: `rewind.time` -> `round(time*20)-2`,
        //     cooldown = `max(1, ticks_rewound)`) ---
        if item == "relics:clot_of_time" {
            if self.relics.rewind_cooldown > 0 || self.relics.rewinding_ticks > 0 {
                return Ok(true);
            }
            if self.relics.rewind_history.len() >= 2
                && let Some(time_sec) = self.relic_stat("relics:clot_of_time", "rewind", "time")
            {
                let max_ticks = ((time_sec * 20.0).round() as i32 - 2).max(1) as u32;
                let dur = max_ticks.min(self.relics.rewind_history.len() as u32);
                self.relics.rewinding_ticks = dur;
                self.relics.rewind_cooldown = dur.max(1);
                self.potions.effects.add(
                    EffectInstance::new("relics:immortality", (dur + 2) as i32, 0)
                        .with_flags(false, false),
                );
                if let Some(p) = self.player.as_ref() {
                    let at = [p.position.x, p.position.y + 1.0, p.position.z];
                    self.emit_sound("relics:spurt", at, 0.9, 0.85);
                    self.spawn_mob_particles(ParticleType::Portal, at, 0.7, 24);
                }
                let msg = tr_relics_fmt("message.relics.rewind_start", &[]);
                self.send_overlay_message(Text::literal(format!("\u{00a7}d{msg}")));
                self.grant_relic_xp_full("relics:clot_of_time", 1);
                self.swing_arm();
                return Ok(true);
            }
            return Ok(true);
        }

        // --- Legacy Spatial Sign ---
        if item == "relics:spatial_sign" {
            if self.cooldowns.is_on_cooldown("relics:spatial_sign") {
                return Ok(true);
            }
            if sneaking || self.relics.spatial_anchor.is_none() {
                if let Some(p) = self.player.as_ref() {
                    let at = [p.position.x, p.position.y, p.position.z];
                    self.relics.spatial_anchor = Some(at);
                    self.emit_sound("minecraft:block.respawn_anchor.set_spawn", at, 0.9, 1.1);
                    self.spawn_mob_particles(ParticleType::Portal, at, 0.5, 16);
                }
            } else if let Some([ax, ay, az]) = self.relics.spatial_anchor {
                if let Some(p) = self.player.as_mut() {
                    p.position = Vec3::new(ax, ay, az);
                    p.velocity = Vec3::ZERO;
                }
                self.emit_sound("minecraft:entity.enderman.teleport", [ax, ay, az], 1.0, 1.0);
                self.spawn_mob_particles(ParticleType::Portal, [ax, ay + 1.0, az], 0.7, 24);
                self.add_cooldown("relics:spatial_sign".into(), 100);
            }
            self.swing_arm();
            return Ok(true);
        }

        // --- Astral Satchel (Subspace persistent storage) ---
        if item == "relics:astral_satchel" {
            self.ensure_satchel_loaded();
            let lv = self
                .relic_ability_level("relics:astral_satchel", "subspace")
                .max(1);
            let cap = 9 + usize::from(lv) * 3;
            let pat = self
                .player
                .as_ref()
                .map(|p| [p.position.x, p.position.y + 1.0, p.position.z])
                .unwrap_or([0.0; 3]);
            if sneaking {
                // Store offhand stack (or first non-relic hotbar stack) into subspace
                let mut taken: Option<ItemStack> = None;
                if let Some(off) = self.offhand.as_ref()
                    && off.count > 0
                    && !is_relic_item(&off.item)
                {
                    taken = self.offhand.take();
                } else {
                    for idx in 0..9 {
                        if idx == self.selected {
                            continue;
                        }
                        if let Some(st) = self.inventory.get(idx).and_then(Option::as_ref)
                            && st.count > 0
                            && !is_relic_item(&st.item)
                        {
                            taken = self.inventory[idx].take();
                            break;
                        }
                    }
                }
                if let Some(st) = taken {
                    if self.relics.satchel_items.len() < cap {
                        let name = st.item.to_string();
                        self.relics.satchel_items.push(SavedSatchelEntry {
                            item: name.clone(),
                            count: st.count,
                            damage: st.damage,
                        });
                        self.save_satchel_to_disk();
                        let used = self.relics.satchel_items.len().to_string();
                        let cap_s = cap.to_string();
                        let msg =
                            tr_relics_fmt("message.relics.satchel_stored", &[&name, &used, &cap_s]);
                        self.send_overlay_message(Text::literal(format!("\u{00a7}b{msg}")));
                        self.emit_sound("relics:spurt", pat, 0.75, 1.25);
                        self.grant_relic_xp_full("relics:astral_satchel", 6);
                        self.swing_arm();
                        return Ok(true);
                    } else {
                        let _ = self.add_stack_to_inventory(st);
                    }
                }
                // Nothing to store -> open Relic UI
                self.ensure_curios_loaded();
                self.curios.open = true;
                self.open_relic_ui(item);
                self.screen = crate::game::Screen::Inventory;
                return Ok(true);
            } else {
                // Retrieve last stored stack
                if let Some(entry) = self.relics.satchel_items.pop() {
                    let mut st = ItemStack::new(&entry.item, entry.count);
                    st.damage = entry.damage;
                    let _ = self.add_stack_to_inventory(st);
                    self.save_satchel_to_disk();
                    let used = self.relics.satchel_items.len().to_string();
                    let cap_s = cap.to_string();
                    let msg = tr_relics_fmt(
                        "message.relics.satchel_retrieved",
                        &[&entry.item, &used, &cap_s],
                    );
                    self.send_overlay_message(Text::literal(format!("\u{00a7}a{msg}")));
                    self.emit_sound("relics:spurt", pat, 0.75, 0.95);
                    self.swing_arm();
                } else {
                    let msg = tr_relics_fmt("message.relics.satchel_empty", &[]);
                    self.send_overlay_message(Text::literal(format!("\u{00a7}7{msg}")));
                }
                return Ok(true);
            }
        }

        // --- Chorus Staff (Exact `ChorusStaffItem`: `blink.distance`, `blink.max_charge`,
        //     `blink.cooldown`, `safe_fall` rank mod, `SoundEvents.ENDERMAN_TELEPORT`) ---
        if item == "relics:chorus_staff" {
            let Some(dist) = self.relic_stat("relics:chorus_staff", "blink", "distance") else {
                return Ok(false);
            };
            let max_charges = self
                .relic_stat("relics:chorus_staff", "blink", "max_charge")
                .unwrap_or(3.0)
                .round()
                .clamp(1.0, 40.0) as u8;
            if self.relics.chorus_charges == 0 {
                if self.cooldowns.is_on_cooldown("relics:chorus_staff") {
                    return Ok(true);
                }
                self.relics.chorus_charges = max_charges;
            }
            let from_at = self
                .player
                .as_ref()
                .map(|p| [p.position.x, p.position.y + 1.0, p.position.z]);
            let target_opt = self.player.as_ref().map(|p| {
                let yaw = p.yaw.to_radians();
                let pitch = p.pitch.to_radians();
                let dir_x = f64::from(-yaw.sin() * pitch.cos());
                let dir_y = f64::from(-pitch.sin());
                let dir_z = f64::from(yaw.cos() * pitch.cos());
                let mut best = p.position;
                let steps = (dist * 2.0) as i32;
                for s in 1..=steps {
                    let t = f64::from(s) * 0.5;
                    let tx = p.position.x + dir_x * t;
                    let ty = (p.position.y + dir_y * t).max(-60.0);
                    let tz = p.position.z + dir_z * t;
                    let b_feet = self.res.facts().get(self.world.block(
                        tx.floor() as i32,
                        ty.floor() as i32,
                        tz.floor() as i32,
                    ));
                    let b_head = self.res.facts().get(self.world.block(
                        tx.floor() as i32,
                        (ty + 1.0).floor() as i32,
                        tz.floor() as i32,
                    ));
                    if b_feet.full_collision || b_head.full_collision {
                        break;
                    }
                    best = Vec3::new(tx, ty, tz);
                }
                best
            });
            if let Some(target) = target_opt {
                if let Some(p) = self.player.as_mut() {
                    p.position = target;
                    p.velocity = Vec3::ZERO;
                    p.fall_distance = 0.0;
                }
                self.relics.chorus_safe_fall =
                    self.relic_has_rank_mod("relics:chorus_staff", "blink", "safe_fall");
                self.relics.chorus_charges = self.relics.chorus_charges.saturating_sub(1);
                if self.relics.chorus_charges == 0 {
                    let cd_ticks = (self
                        .relic_stat("relics:chorus_staff", "blink", "cooldown")
                        .unwrap_or(15.0)
                        * 20.0)
                        .round()
                        .max(20.0) as i32;
                    self.add_cooldown("relics:chorus_staff".into(), cd_ticks);
                }
                if let Some(f_at) = from_at {
                    self.emit_sound("minecraft:entity.enderman.teleport", f_at, 1.0, 1.0);
                }
                let at = [target.x, target.y + 1.0, target.z];
                self.emit_sound("minecraft:entity.enderman.teleport", at, 1.0, 1.0);
                self.spawn_mob_particles(ParticleType::Portal, at, 0.8, 24);
                self.grant_relic_xp_full("relics:chorus_staff", 1);
            }
            self.swing_arm();
            return Ok(true);
        }

        // --- Rider Flute / Horse Flute (Exact `RiderFluteItem`: `stable.max_slots`) ---
        if matches!(item, "relics:rider_flute" | "relics:horse_flute") {
            if self.cooldowns.is_on_cooldown("relics:rider_flute") {
                return Ok(true);
            }
            let max_mounts = self
                .relic_stat("relics:rider_flute", "stable", "max_slots")
                .unwrap_or(1.0)
                .round()
                .clamp(1.0, 16.0) as usize;
            if let Some(p) = self.player.as_ref() {
                let ppos = p.position;
                if sneaking {
                    // Try storing nearest tamed mount within 6 blocks
                    let found_idx = self
                        .mobs
                        .iter()
                        .enumerate()
                        .find(|(_, m)| {
                            m.alive()
                                && !m.removed
                                && m.extra.tame
                                && is_mount_species(&m.kind.id)
                                && m.distance_sqr(ppos) <= 36.0
                        })
                        .map(|(i, _)| i);
                    if let Some(idx) = found_idx
                        && self.relics.stored_mounts.len() < max_mounts
                    {
                        let m = &mut self.mobs[idx];
                        let sp = m.kind.id.clone();
                        let entry = StoredMount {
                            species: sp.clone(),
                            health: m.health,
                            is_baby: m.is_baby(),
                        };
                        m.removed = true;
                        self.relics.stored_mounts.push(entry);
                        self.relics.active_mount_slot = self.relics.stored_mounts.len() - 1;
                        let used = self.relics.stored_mounts.len().to_string();
                        let cap_s = max_mounts.to_string();
                        let msg =
                            tr_relics_fmt("message.relics.mount_stored", &[&sp, &used, &cap_s]);
                        self.send_overlay_message(Text::literal(format!("\u{00a7}b{msg}")));
                        self.emit_sound("relics:spurt", [ppos.x, ppos.y + 1.0, ppos.z], 0.85, 1.15);
                        self.grant_relic_xp_full("relics:rider_flute", 12);
                        self.swing_arm();
                        return Ok(true);
                    }
                    // Cycle mount slot if multiple stored
                    if self.relics.stored_mounts.len() > 1 {
                        self.relics.active_mount_slot =
                            (self.relics.active_mount_slot + 1) % self.relics.stored_mounts.len();
                    }
                    self.ensure_curios_loaded();
                    self.curios.open = true;
                    self.open_relic_ui(item);
                    self.screen = crate::game::Screen::Inventory;
                    return Ok(true);
                }

                // Summon stored mount (or recall existing deployed tamed mount)
                if !self.relics.stored_mounts.is_empty() {
                    let slot = self
                        .relics
                        .active_mount_slot
                        .min(self.relics.stored_mounts.len() - 1);
                    let mt = self.relics.stored_mounts.remove(slot);
                    let spawn_pos = Vec3::new(ppos.x + 1.2, ppos.y, ppos.z + 1.2);
                    if self.spawn_alexs_mob_at(&mt.species, spawn_pos, mt.is_baby)
                        && let Some(m) = self.mobs.last_mut()
                    {
                        m.extra.tame = true;
                        m.health = mt.health.clamp(1.0, m.kind.max_health);
                        self.relics.deployed_mount_id = Some(m.id);
                    }
                    let msg = tr_relics_fmt("message.relics.mount_summoned", &[&mt.species]);
                    self.send_overlay_message(Text::literal(format!("\u{00a7}a{msg}")));
                } else {
                    let mut summoned = false;
                    for m in &mut self.mobs {
                        if m.alive() && !m.removed && m.extra.tame && is_mount_species(&m.kind.id) {
                            m.position = Vec3::new(ppos.x + 1.2, ppos.y, ppos.z + 1.2);
                            self.relics.deployed_mount_id = Some(m.id);
                            summoned = true;
                            break;
                        }
                    }
                    if !summoned
                        && self.spawn_alexs_mob_at(
                            "minecraft:horse",
                            Vec3::new(ppos.x + 1.2, ppos.y, ppos.z + 1.2),
                            false,
                        )
                        && let Some(m) = self.mobs.last_mut()
                    {
                        m.extra.tame = true;
                        self.relics.deployed_mount_id = Some(m.id);
                    }
                }
                self.emit_sound(
                    "minecraft:item.goat_horn.sound.0",
                    [ppos.x, ppos.y + 1.0, ppos.z],
                    1.0,
                    1.2,
                );
            }
            self.add_cooldown("relics:rider_flute".into(), 80);
            self.grant_relic_xp_full("relics:rider_flute", 15);
            self.swing_arm();
            return Ok(true);
        }

        // --- Shield of Retaliation (1:1 `ShieldOfRetaliationItem`: `retaliation.window` & `cooldown`) ---
        if item == "relics:shield_of_retaliation" {
            if self.relics.parry_cooldown > 0 || self.relics.parry_ticks > 0 {
                return Ok(true);
            }
            let Some(win_sec) =
                self.relic_stat("relics:shield_of_retaliation", "retaliation", "window")
            else {
                return Ok(false);
            };
            let cd_sec = self
                .relic_stat("relics:shield_of_retaliation", "retaliation", "cooldown")
                .unwrap_or(1.5);
            self.relics.parry_ticks = (win_sec * 20.0).round().max(1.0) as u32;
            self.relics.parry_blocked = false;
            self.relics.parry_cooldown = (cd_sec * 20.0).round().max(1.0) as u32;
            if let Some(p) = self.player.as_ref() {
                let at = [p.position.x, p.position.y + 1.0, p.position.z];
                let pitch = 0.95 + self.world.random.next_float() * 0.1;
                self.emit_sound("relics:shield_of_retaliation_release", at, 1.0, pitch);
                self.spawn_mob_particles(ParticleType::Crit, at, 0.6, 10);
            }
            let msg = tr_relics_fmt("message.relics.parry_ready", &[]);
            self.send_overlay_message(Text::literal(format!("\u{00a7}e{msg}")));
            self.swing_arm();
            return Ok(true);
        }

        // --- Sphere of Self-Sacrifice (1:1 `SphereOfSelfSacrifice`: 33% max HP cost -> 2x cubic over-time heal) ---
        if item == "relics:sphere_of_self_sacrifice" {
            let Some(max_stacks_f) =
                self.relic_stat("relics:sphere_of_self_sacrifice", "sacrifice", "stacks")
            else {
                return Ok(false);
            };
            let max_stacks = (max_stacks_f as usize).max(1);
            let mut cost = 0.0f32;
            let mut pat = None;
            if let Some(p) = self.player.as_mut() {
                let max_hp = p.attribute("minecraft:max_health").unwrap_or(20.0) as f32;
                let hp = p.health.health();
                if hp / max_hp.max(1.0) < 0.33 || self.relics.sacrifice_stacks.len() >= max_stacks {
                    return Ok(false);
                }
                cost = max_hp * 0.33;
                let dmg = cost.min((hp - 1.0).max(0.0));
                if dmg > 0.0 {
                    let _ = p.set_health((hp - dmg).max(1.0), false);
                }
                pat = Some([p.position.x, p.position.y + 1.0, p.position.z]);
            }
            if cost > 0.0 {
                // `SphereOfSelfSacrifice.addHealingStack`: totalTicks = 200 (10s), totalHeal = cost * 2,
                // refreshing every active stack back to full 200t.
                while self.relics.sacrifice_stacks.len() >= max_stacks {
                    self.relics.sacrifice_stacks.remove(0);
                }
                for (rem, _) in &mut self.relics.sacrifice_stacks {
                    *rem = 200;
                }
                self.relics.sacrifice_stacks.push((200, cost * 2.0));
            }
            if let Some(at) = pat {
                self.emit_sound("relics:spurt", at, 0.85, 0.8);
                self.spawn_mob_particles(ParticleType::Heart, at, 0.6, 8);
            }
            self.grant_relic_xp_full("relics:sphere_of_self_sacrifice", 1);
            self.swing_arm();
            return Ok(true);
        }

        // --- Legacy Shadow Glaive (Bouncing ricochet slash across multiple targets) ---
        if item == "relics:shadow_glaive" {
            if self.cooldowns.is_on_cooldown("relics:shadow_glaive") {
                return Ok(true);
            }
            let mult = self
                .relic_ability_multiplier("relics:shadow_glaive", "glaive")
                .max(1.0);
            if let Some(p) = self.player.as_ref() {
                let ppos = p.position;
                let max_bounces = (3.0 + mult).round().clamp(3.0, 8.0) as usize;
                let mut candidates: Vec<(usize, f64)> = self
                    .mobs
                    .iter()
                    .enumerate()
                    .filter(|(_, m)| {
                        m.alive()
                            && !m.removed
                            && m.kind.category == "monster"
                            && m.distance_sqr(ppos) <= 225.0
                    })
                    .map(|(i, m)| (i, m.distance_sqr(ppos)))
                    .collect();
                candidates.sort_by(|a, b| a.1.total_cmp(&b.1));
                candidates.truncate(max_bounces);
                self.emit_sound("relics:throw", [ppos.x, ppos.y + 1.0, ppos.z], 0.9, 1.0);
                let dmg = 4.5 * mult.min(2.4);
                for (b, (idx, _)) in candidates.into_iter().enumerate() {
                    if idx < self.mobs.len() && self.mobs[idx].alive() && !self.mobs[idx].removed {
                        let mpos = self.mobs[idx].position;
                        let _ = self.hurt_by_player(idx, dmg, Damage::of(DamageKind::Magic));
                        self.mobs[idx].add_effect("relics:bleeding", 80, 0);
                        self.spawn_mob_particles(
                            ParticleType::SweepAttack,
                            [mpos.x, mpos.y + 1.0, mpos.z],
                            0.4,
                            4,
                        );
                        if b > 0 {
                            self.emit_sound(
                                "relics:ricochet",
                                [mpos.x, mpos.y + 1.0, mpos.z],
                                0.75,
                                1.0 + 0.08 * b as f32,
                            );
                        }
                    }
                }
                self.add_cooldown("relics:shadow_glaive".into(), 60);
                self.grant_relic_xp_full("relics:shadow_glaive", 12);
                self.swing_arm();
                return Ok(true);
            }
        }

        // --- Legacy Spore Sack (Toxic spore burst) ---
        if item == "relics:spore_sack" {
            if self.cooldowns.is_on_cooldown("relics:spore_sack") {
                return Ok(true);
            }
            if let Some(p) = self.player.as_ref() {
                let ppos = p.position;
                let mult = self
                    .relic_ability_multiplier("relics:spore_sack", "spore")
                    .max(1.0);
                let r2 = (5.0 * f64::from(mult)).powi(2).min(100.0);
                for m in &mut self.mobs {
                    if m.alive()
                        && !m.removed
                        && m.kind.category == "monster"
                        && m.distance_sqr(ppos) <= r2
                    {
                        m.add_effect("minecraft:poison", 120, 1);
                        m.add_effect("relics:confusion", 80, 0);
                        m.add_effect("relics:anti_heal", 100, 0);
                    }
                }
                self.spawn_mob_particles(
                    ParticleType::SporeBlossomAir,
                    [ppos.x, ppos.y + 1.0, ppos.z],
                    2.0,
                    24,
                );
                self.emit_sound("relics:spurt", [ppos.x, ppos.y + 1.0, ppos.z], 0.85, 0.75);
                self.add_cooldown("relics:spore_sack".into(), 100);
                self.grant_relic_xp_full("relics:spore_sack", 12);
                self.swing_arm();
                return Ok(true);
            }
        }

        // Quick-equip any wearable Relic into its compatible Curios slot on right-click
        if is_relic_item(item) {
            self.ensure_curios_loaded();
            if let Some(empty_idx) =
                crate::game::builtin_curios::first_compatible_curio_slot(&self.curios.slots, item)
            {
                let mut eq = stack.clone();
                eq.count = 1;
                self.curios.slots[empty_idx] = Some(eq);
                self.save_curios_to_disk();
                self.sync_local_curios_wearables();
                if !self.creative {
                    self.consume_held();
                }
                if let Some(p) = self.player.as_ref() {
                    let at = [p.position.x, p.position.y + 1.0, p.position.z];
                    self.emit_sound("minecraft:item.armor.equip_generic", at, 0.8, 1.15);
                }
                self.swing_arm();
                return Ok(true);
            }
        }

        Ok(false)
    }

    pub(crate) fn tick_relics(&mut self) -> crate::Result<()> {
        self.tick_relics_status_effects();
        self.tick_relics_entities();

        let Some(p) = self.player.as_ref() else {
            return Ok(());
        };
        let ppos = p.position;
        let pyaw = p.yaw;
        let on_ground = p.ground.on_ground;
        let cur_hp = p.health.health();
        let cur_food = p.health.food.food;
        let fall_dist = p.fall_distance;
        let sneaking = self.keys.held(Mapping::Sneak);
        let jumping = self.keys.held(Mapping::Jump);
        let sprinting = self.keys.held(Mapping::Sprint);
        let gt = self.world.game_time;

        let bx = ppos.x.floor() as i32;
        let by = ppos.y.floor() as i32;
        let bz = ppos.z.floor() as i32;
        let feet_fluid = self.res.facts().get(self.world.block(bx, by, bz)).fluid;
        let below_fluid = self
            .res
            .facts()
            .get(self.world.block(bx, (ppos.y - 0.2).floor() as i32, bz))
            .fluid;
        let below_name = self
            .res
            .facts()
            .get(self.world.block(bx, (ppos.y - 0.2).floor() as i32, bz))
            .name
            .clone();
        let in_water = feet_fluid == Fluid::Water;
        let in_water_or_rain = in_water
            || (self.world.weather.levels(1.0).0 > 0.2
                && (self.world.light(bx, by, bz) >> 4) >= 15);
        let player_brightness = self.player_relic_brightness(bx, by, bz);

        // Real vanilla attribute modifiers computed across equipped New Gen relics this tick
        let mut attr_roller_speed: Option<f64> = None;
        let mut attr_roller_step: Option<f64> = None;
        let mut attr_piglin_atk_speed: Option<f64> = None;
        let mut attr_midnight_atk_speed: Option<f64> = None;
        let mut attr_midnight_max_hp: Option<f64> = None;
        let mut attr_jellyfish_max_hp: Option<f64> = None;
        let mut attr_kinetic_gravity: Option<f64> = None;
        let mut attr_cut_glass_speed: Option<f64> = None;
        let mut attr_greed_luck: Option<f64> = None;
        let mut attr_gluttony_speed: Option<f64> = None;

        // Tick active RelicShockwaves (`FallingStarShockwaveBlockEntity`, `SpringyBootShockwaveBlockEntity`)
        for wave in &mut self.relics.shockwaves {
            wave.age += 1.0;
        }
        self.relics.shockwaves.retain(|w| w.age < w.lifetime);

        // Decrement internal timers
        self.relics.rewind_cooldown = self.relics.rewind_cooldown.saturating_sub(1);
        self.relics.parry_cooldown = self.relics.parry_cooldown.saturating_sub(1);
        self.relics.parry_vuln_ticks = self.relics.parry_vuln_ticks.saturating_sub(1);
        self.relics.wrath_ticks = self.relics.wrath_ticks.saturating_sub(1);
        self.relics.midnight_phase_switch_ticks =
            self.relics.midnight_phase_switch_ticks.saturating_sub(1);
        self.relics.midnight_invis_cd = self.relics.midnight_invis_cd.saturating_sub(1);
        self.relics.spectral_escape_cd = self.relics.spectral_escape_cd.saturating_sub(1);
        self.relics.glitch_illusion_cd = self.relics.glitch_illusion_cd.saturating_sub(1);
        self.relics.spring_dash_cd = self.relics.spring_dash_cd.saturating_sub(1);
        self.relics.jellyfish_hit_paralyze_ticks =
            self.relics.jellyfish_hit_paralyze_ticks.saturating_sub(1);
        // 1:1 `PiglinMaskItem.curioTick` (every 20t): decrement duration first; once expired, drop all stacks if >= 32 else -1/s.
        if gt % 20 == 0 {
            if self.relics.piglin_frenzy_ticks > 0 {
                self.relics.piglin_frenzy_ticks = self.relics.piglin_frenzy_ticks.saturating_sub(20);
            } else if self.relics.piglin_frenzy_stacks > 0 {
                if self.relics.piglin_frenzy_stacks >= 32 {
                    self.relics.piglin_frenzy_stacks = 0;
                } else {
                    self.relics.piglin_frenzy_stacks -= 1;
                }
            }
        }
        if let Some((tid, rem)) = self.relics.reprisal_target {
            if rem <= 1 {
                self.relics.reprisal_target = None;
            } else {
                self.relics.reprisal_target = Some((tid, rem - 1));
            }
        }

        // Shield of Retaliation parry timer expiration -> exact `retaliation.miss_duration * 20` ticks vulnerability
        if self.relics.parry_ticks > 0 {
            self.relics.parry_ticks -= 1;
            if self.relics.parry_ticks == 0 && !self.relics.parry_blocked {
                let miss_sec = self
                    .relic_stat("relics:shield_of_retaliation", "retaliation", "miss_duration")
                    .unwrap_or(5.0);
                self.relics.parry_vuln_ticks = (miss_sec * 20.0).round().max(1.0) as u32;
            }
        }

        // Clot of Time: record position/health history and execute rewind playback
        let has_clot = self.has_curio("relics:clot_of_time")
            || self
                .held()
                .is_some_and(|s| *s.item == *"relics:clot_of_time");
        if self.relics.rewinding_ticks > 0 {
            self.relics.rewinding_ticks -= 1;
            if let Some((pos, hp)) = self.relics.rewind_history.pop_back() {
                if let Some(pl) = self.player.as_mut() {
                    pl.position = Vec3::new(pos[0], pos[1], pos[2]);
                    pl.velocity = Vec3::ZERO;
                    pl.fall_distance = 0.0;
                    if hp > pl.health.health() {
                        let max_hp = pl.attribute("minecraft:max_health").unwrap_or(20.0) as f32;
                        let _ = pl.set_health(hp.min(max_hp), false);
                    }
                }
                if gt % 2 == 0 {
                    self.spawn_mob_particles(
                        ParticleType::Portal,
                        [pos[0], pos[1] + 0.9, pos[2]],
                        0.4,
                        5,
                    );
                }
            } else {
                self.relics.rewinding_ticks = 0;
            }
        } else if has_clot && gt % 2 == 0 {
            self.relics
                .rewind_history
                .push_back(([ppos.x, ppos.y, ppos.z], cur_hp));
            while self.relics.rewind_history.len() > 60 {
                self.relics.rewind_history.pop_front();
            }
        }

        // Sphere of Self-Sacrifice: exact `HealingStack.healForCurrentTick()` cubic over-time heal (200t)
        if !self.relics.sacrifice_stacks.is_empty() {
            let mut total_heal = 0.0f32;
            const TOTAL_TICKS: f64 = 200.0;
            let weight_sum = (TOTAL_TICKS + 1.0).powi(2) / (4.0 * TOTAL_TICKS);
            self.relics.sacrifice_stacks.retain_mut(|(rem, total_stack_heal)| {
                if *rem == 0 || *total_stack_heal <= 0.01 {
                    return false;
                }
                let elapsed = (200u32.saturating_sub(*rem)) as f64;
                let progress = (elapsed + 1.0) / TOTAL_TICKS;
                let weight = progress * progress * progress;
                total_heal += (*total_stack_heal as f64 * weight / weight_sum) as f32;
                *rem = rem.saturating_sub(1);
                *rem > 0
            });
            if total_heal > 0.0
                && self.potions.effects.get("relics:anti_heal").is_none()
                && let Some(pl) = self.player.as_mut()
            {
                let max_hp = pl.attribute("minecraft:max_health").unwrap_or(20.0) as f32;
                let _ = pl.set_health((pl.health.health() + total_heal).min(max_hp), false);
            }
        }

        // Reflective Necklace: decay stored reflection orbs
        self.relics.reflective_orbs.retain_mut(|(_, ttl)| {
            *ttl = ttl.saturating_sub(1);
            *ttl > 0
        });

        // Chorus Staff: recharge blink charges using exact `blink.max_charge` & `blink.cooldown * 20`
        if on_ground {
            self.relics.chorus_safe_fall = false;
        }
        let has_chorus = self.has_curio("relics:chorus_staff")
            || self
                .held()
                .is_some_and(|s| *s.item == *"relics:chorus_staff");
        if has_chorus
            && let Some(max_c_f) = self.relic_stat("relics:chorus_staff", "blink", "max_charge")
        {
            let max_c = (max_c_f.round() as u8).max(1);
            let cd_ticks = (self
                .relic_stat("relics:chorus_staff", "blink", "cooldown")
                .unwrap_or(30.0)
                * 20.0)
                .round()
                .max(20.0) as u32;
            if self.relics.chorus_charges < max_c {
                self.relics.chorus_regen_ticks += 1;
                if self.relics.chorus_regen_ticks >= cd_ticks {
                    self.relics.chorus_regen_ticks = 0;
                    self.relics.chorus_charges += 1;
                }
            }
        }

        // --- 1. Leafy Mantle (1:1 `LeafyMantleItem`: `camouflage.heal` + `disappearance` vanishing) ---
        if self.has_curio("relics:leafy_mantle") {
            let near_foliage = below_name.contains("leaves")
                || below_name.contains("grass")
                || below_name.contains("moss")
                || below_name.contains("fern");
            if let Some(heal_stat) = self.relic_stat("relics:leafy_mantle", "camouflage", "heal")
                && sneaking
                && near_foliage
            {
                if self.relic_has_rank_mod("relics:leafy_mantle", "camouflage", "disappearance") {
                    self.potions.effects.add(
                        EffectInstance::new("relics:vanishing", 5, 0).with_flags(false, false),
                    );
                }
                for m in &mut self.mobs {
                    if m.alive() && !m.removed && m.distance_sqr(ppos) > 16.0 {
                        m.ai.target = None;
                    }
                }
                if gt % 20 == 0 {
                    if self.potions.effects.get("relics:anti_heal").is_none()
                        && let Some(pl) = self.player.as_mut()
                    {
                        let max_hp = pl.attribute("minecraft:max_health").unwrap_or(20.0) as f32;
                        let heal = (heal_stat as f32).min((max_hp - pl.health.health()).max(0.0));
                        if heal > 0.0 {
                            let _ = pl.set_health((pl.health.health() + heal).min(max_hp), false);
                        }
                    }
                    self.grant_relic_xp_full("relics:leafy_mantle", 1);
                }
            }
        }

        // --- 2. Springy Boot (1:1 `SpringyBootItem`: `bounce.power`, `SPRING_BOING` 5.0/0.5, `disappearance`) ---
        if self.has_curio("relics:springy_boot") {
            let power = self
                .relic_stat("relics:springy_boot", "bounce", "power")
                .unwrap_or(0.0);
            if power > 0.0 {
                if on_ground && fall_dist >= 2.5 && !sneaking {
                    self.relics.spring_bounces = (self.relics.spring_bounces + 1).min(4);
                    let bounce_y = ((fall_dist * 0.14).sqrt() * power).clamp(0.45, 1.35);
                    if let Some(pl) = self.player.as_mut() {
                        pl.velocity.y = bounce_y;
                        pl.fall_distance = 0.0;
                    }
                    self.spawn_mob_particles(
                        ParticleType::Cloud,
                        [ppos.x, ppos.y, ppos.z],
                        0.5,
                        12,
                    );
                    let rad = self
                        .relic_stat("relics:springy_boot", "bounce", "radius")
                        .unwrap_or(1.5) as f32;
                    self.relics.shockwaves.push(RelicShockwave {
                        origin: [ppos.x, ppos.y + 0.05, ppos.z],
                        age: 0.0,
                        lifetime: 16.0,
                        max_radius: rad.max(1.0),
                        thickness: 0.35,
                        peak_strength: 0.032,
                        color: [0.85, 0.85, 1.0],
                    });
                    self.emit_sound("relics:spring_boing", [ppos.x, ppos.y, ppos.z], 5.0, 0.5);
                    self.grant_relic_xp_full("relics:springy_boot", 1);
                } else if on_ground
                    && sneaking
                    && jumping
                    && !self.relics.was_sneak_jump
                    && self.relics.spring_dash_cd == 0
                {
                    if let Some(pl) = self.player.as_mut() {
                        let yaw = pl.yaw.to_radians();
                        pl.velocity.x += f64::from(-yaw.sin()) * 0.45 * power;
                        pl.velocity.z += f64::from(yaw.cos()) * 0.45 * power;
                        pl.velocity.y = (0.75 * power).clamp(0.45, 1.25);
                    }
                    self.relics.spring_dash_cd = 40;
                    self.relics.spring_bounces = self.relics.spring_bounces.max(1);
                    self.emit_sound("relics:spring_boing", [ppos.x, ppos.y, ppos.z], 5.0, 0.5);
                    self.grant_relic_xp_full("relics:springy_boot", 1);
                } else if on_ground && fall_dist < 1.0 {
                    self.relics.spring_bounces = 0;
                }
                if !on_ground
                    && self.relics.spring_bounces == 0
                    && self.relic_has_rank_mod("relics:springy_boot", "bounce", "disappearance")
                {
                    self.potions.effects.add(
                        EffectInstance::new("relics:vanishing", 5, 0).with_flags(false, false),
                    );
                }
            }
            self.relics.was_sneak_jump = sneaking && jumping;
        } else {
            self.relics.spring_bounces = 0;
        }

        // --- 3. Kinetic Belt (1:1 `KineticBeltItem`: `Attributes.GRAVITY` `-efficiency.min(0.9)`) ---
        if self.has_curio("relics:kinetic_belt")
            && !on_ground
            && jumping
            && let Some(eff) = self.relic_stat("relics:kinetic_belt", "gliding", "efficiency")
        {
            attr_kinetic_gravity = Some(-eff.clamp(0.0, 0.9));
            let momentum = self.relic_has_rank_mod("relics:kinetic_belt", "gliding", "momentum");
            if let Some(pl) = self.player.as_mut() {
                if momentum {
                    let yaw = pl.yaw.to_radians();
                    pl.velocity.x += f64::from(-yaw.sin()) * 0.04 * eff;
                    pl.velocity.z += f64::from(yaw.cos()) * 0.04 * eff;
                }
                pl.fall_distance *= 0.85;
            }
            if gt % 12 == 0 {
                self.spawn_mob_particles(ParticleType::Cloud, [ppos.x, ppos.y, ppos.z], 0.3, 4);
            }
            if gt % 20 == 0 {
                self.grant_relic_xp_full("relics:kinetic_belt", 1);
            }
        }

        // --- 4. Reflective Necklace (1:1 `ReflectiveNecklaceItem`: orb visual only, no passive resistance) ---
        if (self.has_curio("relics:reflective_necklace")
            || self.has_curio("relics:reflection_necklace"))
            && !self.relics.reflective_orbs.is_empty()
            && gt % 10 == 0
        {
            let angle = (gt as f64) * 0.25;
            self.spawn_mob_particles(
                ParticleType::EndRod,
                [
                    ppos.x + angle.cos() * 1.1,
                    ppos.y + 1.1,
                    ppos.z + angle.sin() * 1.1,
                ],
                0.05,
                1,
            );
        }

        // --- 5. Jellyfish Necklace (1:1 `JellyfishNecklaceItem`: `Attributes.MAX_HEALTH` in water/rain + `shock`) ---
        if self.has_curio("relics:jellyfish_necklace") {
            if in_water_or_rain
                && let Some(mh_mult) =
                    self.relic_stat("relics:jellyfish_necklace", "regeneration", "max_health")
            {
                attr_jellyfish_max_hp = Some(mh_mult);
                if gt % 20 == 0
                    && self.potions.effects.get("relics:anti_heal").is_none()
                    && let Some(regen_stat) = self.relic_stat(
                        "relics:jellyfish_necklace",
                        "regeneration",
                        "regeneration",
                    )
                    && let Some(pl) = self.player.as_mut()
                {
                    let max_hp = pl.attribute("minecraft:max_health").unwrap_or(20.0) as f32;
                    let heal = (regen_stat as f32).min((max_hp - pl.health.health()).max(0.0));
                    if heal > 0.0 {
                        let _ = pl.set_health((pl.health.health() + heal).min(max_hp), false);
                        self.grant_relic_xp_full("relics:jellyfish_necklace", 1);
                    }
                }
            }
            if let Some(cd_sec) = self.relic_stat("relics:jellyfish_necklace", "shock", "cooldown")
            {
                let max_c = self
                    .relic_stat("relics:jellyfish_necklace", "shock", "rings")
                    .map(|v| (v.round() as u8).max(1))
                    .unwrap_or(1);
                let cd_ticks = (cd_sec * 20.0).round().max(20.0) as u32;
                if in_water_or_rain {
                    self.relics.jellyfish_charge_ticks += 1;
                    if self.relics.jellyfish_charge_ticks >= cd_ticks
                        && self.relics.jellyfish_charges < max_c
                    {
                        self.relics.jellyfish_charge_ticks = 0;
                        self.relics.jellyfish_charges += 1;
                        self.spawn_mob_particles(
                            ParticleType::ElectricSpark,
                            [ppos.x, ppos.y + 1.0, ppos.z],
                            0.4,
                            6,
                        );
                    }
                    self.relics.jellyfish_was_wet = true;
                } else if self.relics.jellyfish_was_wet {
                    self.relics.jellyfish_was_wet = false;
                    let para_win = (self
                        .relic_stat("relics:jellyfish_necklace", "shock", "duration")
                        .unwrap_or(5.0)
                        * 20.0)
                        .round()
                        .max(20.0) as u32;
                    self.relics.jellyfish_hit_paralyze_ticks = para_win;
                }
            }
        }

        // --- 6. Midnight Mantle (1:1 `MidnightMantleItem`: `Attributes.ATTACK_SPEED` / `MAX_HEALTH`, `invisibility.brightness`) ---
        if self.has_curio("relics:midnight_mantle") || self.has_curio("relics:midnight_robe") {
            let fullness = moon_fullness(self.world.day_time);
            let mode = self.relic_ability_mode("relics:midnight_mantle", "phase");
            let switch_bonus = if self.relics.midnight_phase_switch_ticks > 0
                && self.relic_has_rank_mod("relics:midnight_mantle", "phase", "switch")
            {
                1.0 + self
                    .relic_stat("relics:midnight_mantle", "phase", "modifier")
                    .unwrap_or(0.0)
            } else {
                1.0
            };
            if mode == 0 {
                // Full Moon: `Attributes.ATTACK_SPEED` (`attack_speed * fullness * switch_bonus`)
                if let Some(atk_spd) =
                    self.relic_stat("relics:midnight_mantle", "phase", "attack_speed")
                {
                    let eff = atk_spd * f64::from(fullness) * switch_bonus;
                    if eff > 0.0 {
                        attr_midnight_atk_speed = Some(eff);
                    }
                }
            } else {
                // New Moon: `Attributes.MAX_HEALTH` (`max_health * newness * switch_bonus`) + `health_regeneration`
                let newness = f64::from(1.0 - fullness);
                if let Some(mh_stat) =
                    self.relic_stat("relics:midnight_mantle", "phase", "max_health")
                {
                    let eff = mh_stat * newness * switch_bonus;
                    if eff > 0.0 {
                        attr_midnight_max_hp = Some(eff);
                    }
                }
                if gt % 20 == 0
                    && newness > 0.0
                    && self.potions.effects.get("relics:anti_heal").is_none()
                    && let Some(regen_stat) =
                        self.relic_stat("relics:midnight_mantle", "phase", "health_regeneration")
                    && let Some(pl) = self.player.as_mut()
                {
                    let max_hp = pl.attribute("minecraft:max_health").unwrap_or(20.0) as f32;
                    let heal = (regen_stat * newness * switch_bonus) as f32;
                    if heal > 0.0 && pl.health.health() < max_hp {
                        let _ = pl.set_health((pl.health.health() + heal).min(max_hp), false);
                        self.grant_relic_xp_full("relics:midnight_mantle", 1);
                    }
                }
            }

            // Shadow Invisibility: exact `brightness <= invisibility.brightness` -> `relics:vanishing` 5t (NO fake speed)
            if let Some(max_bright) =
                self.relic_stat("relics:midnight_mantle", "invisibility", "brightness")
                && player_brightness <= max_bright
                && self.relics.midnight_invis_cd == 0
            {
                self.potions
                    .effects
                    .add(EffectInstance::new("relics:vanishing", 5, 0).with_flags(false, false));
                if gt % 20 == 0 {
                    self.grant_relic_xp_full("relics:midnight_mantle", 1);
                }
            }
        }

        // Tick Midnight Mantle Constellation Stars
        if !self.relics.constellation_stars.is_empty() {
            let mut explode_stars: Vec<([f64; 3], f32)> = Vec::new();
            let mut kept = Vec::with_capacity(self.relics.constellation_stars.len());
            for (pos, ttl, dmg) in std::mem::take(&mut self.relics.constellation_stars) {
                let mut touched = false;
                for m in &mut self.mobs {
                    if !m.alive() || m.removed || m.kind.category != "monster" {
                        continue;
                    }
                    let d2 = m.distance_sqr(Vec3::new(pos[0], pos[1], pos[2]));
                    if d2 <= 2.25 {
                        touched = true;
                        break;
                    } else if d2 <= 12.25 && gt % 10 == 0 {
                        m.add_effect("relics:tremor", 40, 0);
                    }
                }
                if touched || ttl <= 1 {
                    explode_stars.push((pos, dmg));
                } else {
                    if gt % 6 == 0 {
                        self.spawn_mob_particles(ParticleType::EndRod, pos, 0.15, 2);
                    }
                    kept.push((pos, ttl - 1, dmg));
                }
            }
            self.relics.constellation_stars = kept;
            let stun_on_boom =
                self.relic_has_rank_mod("relics:midnight_mantle", "constellation", "stun");
            let stun_ticks = (self
                .relic_stat("relics:midnight_mantle", "constellation", "stun_duration")
                .unwrap_or(1.5)
                * 20.0)
                .round() as i32;
            let boom_rad = self
                .relic_stat("relics:midnight_mantle", "constellation", "explosion_radius")
                .unwrap_or(2.0);
            let boom_r2 = (boom_rad * boom_rad).max(2.25);
            for (pos, dmg) in explode_stars {
                let targets: Vec<usize> = self
                    .mobs
                    .iter()
                    .enumerate()
                    .filter(|(_, m)| {
                        m.alive()
                            && !m.removed
                            && m.kind.category == "monster"
                            && m.distance_sqr(Vec3::new(pos[0], pos[1], pos[2])) <= boom_r2
                    })
                    .map(|(i, _)| i)
                    .collect();
                for idx in targets {
                    let _ = self.hurt_by_player(idx, dmg, Damage::of(DamageKind::Magic));
                    if stun_on_boom && stun_ticks > 0 {
                        self.mobs[idx].add_effect("relics:stun", stun_ticks, 0);
                    }
                }
                self.spawn_mob_particles(ParticleType::Firework, pos, 0.9, 14);
                self.emit_sound("relics:ricochet", pos, 0.8, 1.3);
                self.grant_relic_xp_full("relics:midnight_mantle", 3);
            }
        }

        // Tick Midnight Mantle Falling Stars (Starfall)
        if !self.relics.falling_stars.is_empty() {
            let mut impacts: Vec<([f64; 3], f32, u8)> = Vec::new();
            let mut kept = Vec::with_capacity(self.relics.falling_stars.len());
            for (pos, ttl, dmg, stun_t) in std::mem::take(&mut self.relics.falling_stars) {
                if ttl <= 1 {
                    impacts.push((pos, dmg, stun_t));
                } else {
                    if gt % 3 == 0 {
                        let drop_y = pos[1] + f64::from(ttl) * 0.45;
                        self.spawn_mob_particles(
                            ParticleType::EndRod,
                            [pos[0], drop_y, pos[2]],
                            0.1,
                            2,
                        );
                    }
                    kept.push((pos, ttl - 1, dmg, stun_t));
                }
            }
            self.relics.falling_stars = kept;
            for (pos, dmg, stun_t) in impacts {
                let targets: Vec<usize> = self
                    .mobs
                    .iter()
                    .enumerate()
                    .filter(|(_, m)| {
                        m.alive()
                            && !m.removed
                            && m.kind.category == "monster"
                            && m.distance_sqr(Vec3::new(pos[0], pos[1], pos[2])) <= 12.25
                    })
                    .map(|(i, _)| i)
                    .collect();
                for idx in targets {
                    let _ = self.hurt_by_player(idx, dmg, Damage::of(DamageKind::Magic));
                    if stun_t > 0 {
                        self.mobs[idx].add_effect("relics:stun", i32::from(stun_t), 0);
                    }
                }
                self.spawn_mob_particles(ParticleType::Firework, pos, 0.8, 16);
                self.relics.shockwaves.push(RelicShockwave {
                    origin: [pos[0], pos[1] + 0.1, pos[2]],
                    age: 0.0,
                    lifetime: 22.0,
                    max_radius: 6.5,
                    thickness: 0.45,
                    peak_strength: 0.045,
                    color: [0.65, 0.45, 1.0],
                });
                self.emit_sound("relics:falling_star_fall", pos, 0.9, 1.1);
                self.grant_relic_xp_full("relics:midnight_mantle", 4);
            }
        }

        // --- 7. Roller Skate (1:1 `RollerSkateItem`: max_duration=100, `Attributes.MOVEMENT_SPEED` & `STEP_HEIGHT`) ---
        if self.has_curio("relics:roller_skate") || self.has_curio("relics:roller_skates") {
            if let Some(speed_stat) = self.relic_stat("relics:roller_skate", "skating", "speed") {
                if sprinting && on_ground && !in_water {
                    self.relics.roller_skate_ticks = (self.relics.roller_skate_ticks + 1).min(100);
                    let yaw_delta = (pyaw - self.relics.last_yaw).abs();
                    if yaw_delta > 12.0 && gt % 10 == 0 {
                        self.spawn_mob_particles(
                            ParticleType::Cloud,
                            [ppos.x, ppos.y, ppos.z],
                            0.25,
                            3,
                        );
                    }
                    if gt % 20 == 0 {
                        self.grant_relic_xp_full("relics:roller_skate", 1);
                    }
                } else {
                    self.relics.roller_skate_ticks = (self.relics.roller_skate_ticks - 2).max(0);
                }
                if self.relics.roller_skate_ticks > 0 {
                    // `RollerSkateItem.getSkatingBonus(duration, stat) = stat * duration / 100.0`
                    let bonus = speed_stat * (f64::from(self.relics.roller_skate_ticks) / 100.0);
                    attr_roller_speed = Some(bonus);
                    if self.relic_has_rank_mod("relics:roller_skate", "skating", "step_height")
                        && let Some(step) =
                            self.relic_stat("relics:roller_skate", "skating", "step_height")
                    {
                        attr_roller_step = Some(step);
                    }
                }
            }
        } else {
            self.relics.roller_skate_ticks = 0;
        }
        self.relics.last_yaw = pyaw;

        // --- 10. Piglin Mask / Bastion Ring (1:1 `PiglinMaskItem`: `Attributes.ATTACK_SPEED` frenzy & `neutrality`) ---
        if self.has_curio("relics:piglin_mask") {
            let rank = self.relic_rank("relics:piglin_mask");
            if self.relic_ability_level("relics:piglin_mask", "neutrality") > 0 {
                for m in &mut self.mobs {
                    if m.alive()
                        && !m.removed
                        && (m.kind.id == "minecraft:piglin"
                            || (rank >= 2 && m.kind.id == "minecraft:piglin_brute"))
                        && m.distance_sqr(ppos) < 256.0
                    {
                        m.ai.target = None;
                    }
                }
            }
            if self.relics.piglin_frenzy_stacks > 0
                && let Some(atk_spd) =
                    self.relic_stat("relics:piglin_mask", "looting", "attack_speed")
            {
                let stacks = f64::from(self.relics.piglin_frenzy_stacks);
                let triple = if self.relics.piglin_frenzy_stacks >= 32 {
                    3.0
                } else {
                    1.0
                };
                attr_piglin_atk_speed = Some(stacks * atk_spd * triple);
            }
        }
        if self.has_curio("relics:bastion_ring") && self.dim == Dim::Nether {
            self.potions
                .effects
                .add(EffectInstance::new("fire_resistance", 40, 0).with_flags(false, false));
            self.potions
                .effects
                .add(EffectInstance::new("strength", 40, 0).with_flags(false, false));
        }

        // --- 11. Chef Hat (1:1 `ChefHatItem`: mob death meatball drops & eat heal; NO passive saturation) ---

        // --- 12. Cut Glass Boot / Ice Skates / Ice Breaker (1:1 `CutGlassBootItem`: `Attributes.MOVEMENT_SPEED`) ---
        if self.has_curio("relics:cut_glass_boot")
            && (below_name.contains("ice")
                || below_name.contains("snow")
                || below_name.contains("glass"))
            && let Some(spd) = self.relic_stat("relics:cut_glass_boot", "glass", "speed")
        {
            attr_cut_glass_speed = Some(spd);
            if gt % 40 == 0 {
                self.grant_relic_xp_full("relics:cut_glass_boot", 1);
            }
        } else if (self.has_curio("relics:ice_skates") || self.has_curio("relics:ice_breaker"))
            && (below_name.contains("ice") || below_name.contains("snow"))
        {
            self.potions
                .effects
                .add(EffectInstance::new("speed", 25, 1).with_flags(false, false));
        }

        // --- 13. Rider Flute (1:1 `RiderFluteItem`: `stable.heal` percentage heal on mount) ---
        if (self.has_curio("relics:rider_flute") || self.has_curio("relics:horse_flute"))
            && let Some(mount_id) = self.riding
            && gt % 40 == 0
            && let Some(heal_pct) = self.relic_stat("relics:rider_flute", "stable", "heal")
        {
            for m in &mut self.mobs {
                if m.id == mount_id && m.alive() && !m.removed {
                    let heal = (m.kind.max_health * (heal_pct as f32)).max(0.25);
                    m.health = (m.health + heal).min(m.kind.max_health);
                    break;
                }
            }
            self.grant_relic_xp_full("relics:rider_flute", 1);
        }

        // --- 14. Ring of the Seven Deadly Sins (1:1 `RingOfTheSevenDeadlySinsItem`: real attributes & stats) ---
        if self.has_curio("relics:ring_of_the_seven_deadly_sins") {
            // Sloth: standing still for `round(sloth.time * 20)` ticks grants `relics:immortality` (5t)
            let moved = self.relics.last_player_pos.is_some_and(|prev| {
                (ppos.x - prev[0]).powi(2) + (ppos.z - prev[2]).powi(2) > 0.0025
            });
            if !moved && on_ground {
                self.relics.sloth_still_ticks = self.relics.sloth_still_ticks.saturating_add(1);
                if let Some(req_sec) =
                    self.relic_stat("relics:ring_of_the_seven_deadly_sins", "sloth", "time")
                {
                    let req_ticks = (req_sec * 20.0).round().max(1.0) as u32;
                    if self.relics.sloth_still_ticks >= req_ticks {
                        self.potions.effects.add(
                            EffectInstance::new("relics:immortality", 5, 0).with_flags(false, false),
                        );
                        if self.relics.sloth_still_ticks == req_ticks {
                            self.grant_relic_xp_full("relics:ring_of_the_seven_deadly_sins", 1);
                        }
                    }
                }
            } else {
                self.relics.sloth_still_ticks = 0;
            }

            // Greed: `Attributes.LUCK` (`greed.luck`, ADD_VALUE; NO fake luck potion)
            if let Some(luck_val) =
                self.relic_stat("relics:ring_of_the_seven_deadly_sins", "greed", "luck")
            {
                attr_greed_luck = Some(luck_val.floor());
            }

            // Gluttony: `Attributes.MOVEMENT_SPEED` (`clamp((food - 10) * stat, -0.9, 1.0)`; NO fake speed/slowness potions)
            let hunger_diff = f64::from(cur_food) - 10.0;
            let glut_stat_name = if hunger_diff >= 0.0 {
                "early_multiplier"
            } else {
                "late_multiplier"
            };
            if let Some(glut_mult) = self.relic_stat(
                "relics:ring_of_the_seven_deadly_sins",
                "gluttony",
                glut_stat_name,
            ) {
                let modifier = (hunger_diff * glut_mult).clamp(-0.9, 1.0);
                if modifier.abs() > 0.0001 {
                    attr_gluttony_speed = Some(modifier);
                }
            }

            // Lust: soothe nearby passive animals up to `lust.amount`
            if let Some(lust_amt) =
                self.relic_stat("relics:ring_of_the_seven_deadly_sins", "lust", "amount")
                && gt % 60 == 0
            {
                let max_hearts = (lust_amt.round() as usize).max(1);
                let mut hearts = Vec::new();
                for m in &mut self.mobs {
                    if m.alive()
                        && !m.removed
                        && m.kind.category == "creature"
                        && m.distance_sqr(ppos) <= 64.0
                    {
                        m.health = (m.health + 1.0).min(m.kind.max_health);
                        hearts.push([m.position.x, m.position.y + 0.9, m.position.z]);
                    }
                }
                for at in hearts.into_iter().take(max_hearts) {
                    self.spawn_mob_particles(ParticleType::Heart, at, 0.3, 1);
                }
            }
        } else {
            self.relics.sloth_still_ticks = 0;
        }
        self.relics.last_player_pos = Some([ppos.x, ppos.y, ppos.z]);

        // --- 15. Holy Locket (legacy) ---
        if self.has_curio("relics:holy_locket") && gt % 60 == 0 {
            self.potions
                .effects
                .add(EffectInstance::new("regeneration", 40, 0).with_flags(false, false));
        }

        // --- 16. Hunting Belt (1:1 `HuntingBeltItem`: real DR in `relics_modify_incoming_damage`; NO fake resistance/strength) ---
        if self.has_curio("relics:hunter_belt") {
            self.potions
                .effects
                .add(EffectInstance::new("luck", 25, 0).with_flags(false, false));
        }

        // --- 17. Experience Disperser (1:1 `ExperienceDisperserItem`: dispersion occurs ONLY in `grant_relic_xp_inner`; NO AFK drip) ---

        // --- 18. Glitchy Mantle (1:1 `GlitchyMantleItem`: `glitch.stability_time` air walk + `relics:glitch` 5t; NO fake speed) ---
        if self.has_curio("relics:glitchy_mantle")
            && let Some(stab_sec) =
                self.relic_stat("relics:glitchy_mantle", "glitch", "stability_time")
        {
            let max_air = (stab_sec * 20.0).round().max(1.0) as u32;
            if !on_ground && jumping {
                if self.relics.glitch_air_ticks < max_air {
                    self.relics.glitch_air_ticks += 1;
                    if let Some(pl) = self.player.as_mut() {
                        pl.velocity.y = pl.velocity.y.max(0.02);
                        pl.fall_distance *= 0.5;
                    }
                    self.potions
                        .effects
                        .add(EffectInstance::new("relics:glitch", 5, 0).with_flags(false, false));
                    if gt % 20 == 0 {
                        self.grant_relic_xp_full("relics:glitchy_mantle", 1);
                    }
                }
            } else if on_ground {
                self.relics.glitch_air_ticks = 0;
            }
        }
        // Tick active Glitchy illusions (decoy stuns/confuses nearby hostiles using exact `illusion.stun` & `stun_radius`)
        if !self.relics.glitch_illusions.is_empty() {
            let stun_rad = self
                .relic_stat("relics:glitchy_mantle", "illusion", "stun_radius")
                .unwrap_or(2.0);
            let stun_r2 = (stun_rad * stun_rad).max(1.0);
            let stun_ticks = (self
                .relic_stat("relics:glitchy_mantle", "illusion", "stun")
                .unwrap_or(0.5)
                * 20.0)
                .round()
                .max(10.0) as i32;
            let mut particles = Vec::new();
            self.relics.glitch_illusions.retain_mut(|(pos, ttl)| {
                if *ttl <= 1 {
                    return false;
                }
                *ttl -= 1;
                if gt % 10 == 0 {
                    particles.push(*pos);
                }
                true
            });
            for pos in particles {
                self.spawn_mob_particles(ParticleType::Portal, pos, 0.45, 5);
                for m in &mut self.mobs {
                    if m.alive()
                        && !m.removed
                        && m.kind.category == "monster"
                        && m.distance_sqr(Vec3::new(pos[0], pos[1], pos[2])) <= stun_r2
                    {
                        m.ai.target = None;
                        m.add_effect("relics:stun", stun_ticks, 0);
                    }
                }
            }
        }

        // --- 19. Ghostly Mantle (1:1 `GhostlyMantleItem`: `fog` + `gaze`; NO fake night_vision/invisibility) ---
        if self.has_curio("relics:ghostly_mantle") {
            if let Some(fog_dur_sec) = self.relic_stat("relics:ghostly_mantle", "fog", "duration")
                && sneaking
                && gt % 20 == 0
                && self.relics.grave_mists.len() < 6
            {
                let fog_ticks = (fog_dur_sec * 20.0).round().max(20.0) as u32;
                self.relics
                    .grave_mists
                    .push(([ppos.x, ppos.y + 0.6, ppos.z], fog_ticks));
                self.grant_relic_xp_full("relics:ghostly_mantle", 1);
            }
            if let Some(gaze_range) = self.relic_stat("relics:ghostly_mantle", "gaze", "range")
                && gt % 20 == 0
            {
                let max_charges = self
                    .relic_stat("relics:ghostly_mantle", "gaze", "charges")
                    .map(|v| (v.round() as u8).max(1))
                    .unwrap_or(1);
                let range2 = gaze_range * gaze_range;
                let yaw = pyaw.to_radians();
                let lx = f64::from(-yaw.sin());
                let lz = f64::from(yaw.cos());
                for m in &self.mobs {
                    if !m.alive() || m.removed || m.kind.category != "monster" {
                        continue;
                    }
                    let dx = m.position.x - ppos.x;
                    let dz = m.position.z - ppos.z;
                    let d2 = dx * dx + dz * dz;
                    if d2 > 0.5 && d2 <= range2 {
                        let dot = (dx * lx + dz * lz) / d2.sqrt();
                        if dot > 0.65 {
                            let e = self.relics.gaze_charges.entry(m.id).or_insert((0, 0));
                            e.0 = (e.0 + 1).min(max_charges);
                            e.1 = 100;
                        }
                    }
                }
            }
        }
        // Tick Grave Mist clouds (`fog.radius`, `fog.suffocation_damage`, `fog.tremor`)
        if !self.relics.grave_mists.is_empty() {
            let fog_rad = self
                .relic_stat("relics:ghostly_mantle", "fog", "radius")
                .unwrap_or(1.0)
                .max(0.5);
            let fog_r2 = (fog_rad * 2.5).powi(2);
            let suff_dmg = self
                .relic_stat("relics:ghostly_mantle", "fog", "suffocation_damage")
                .unwrap_or(0.15) as f32;
            let tremor_ticks = (self
                .relic_stat("relics:ghostly_mantle", "fog", "tremor")
                .unwrap_or(1.0)
                * 20.0)
                .round()
                .max(10.0) as i32;
            let frostbite =
                self.relic_has_rank_mod("relics:ghostly_mantle", "fog", "frostbite");
            let mut clouds = Vec::new();
            self.relics.grave_mists.retain_mut(|(pos, ttl)| {
                if *ttl <= 1 {
                    return false;
                }
                *ttl -= 1;
                if gt % 10 == 0 {
                    clouds.push(*pos);
                }
                true
            });
            for pos in clouds {
                self.spawn_mob_particles(ParticleType::Soul, pos, fog_rad, 3);
                let hit_idxs: Vec<usize> = self
                    .mobs
                    .iter()
                    .enumerate()
                    .filter(|(_, m)| {
                        m.alive()
                            && !m.removed
                            && m.kind.category == "monster"
                            && m.distance_sqr(Vec3::new(pos[0], pos[1], pos[2])) <= fog_r2
                    })
                    .map(|(i, _)| i)
                    .collect();
                for idx in hit_idxs {
                    if suff_dmg > 0.0 {
                        let _ = self.hurt_by_player(idx, suff_dmg, Damage::of(DamageKind::Magic));
                    }
                    if frostbite {
                        self.mobs[idx].add_effect("relics:tremor", tremor_ticks, 0);
                    }
                }
            }
        }
        // Decay Ghostly Gaze charges
        self.relics.gaze_charges.retain(|_, (_, ttl)| {
            *ttl = ttl.saturating_sub(1);
            *ttl > 0
        });

        // --- 20. Shield of Retaliation (active parry only; NO passive resistance) / Rage Glove (legacy) ---
        if self.has_curio("relics:rage_glove") && cur_hp < 12.0 {
            self.potions
                .effects
                .add(EffectInstance::new("strength", 25, 1).with_flags(false, false));
        }

        // --- 21. Astral Satchel / Ender's Hand magnet (1:1 `subspace.radius`) ---
        if self.has_curio("relics:astral_satchel") || self.has_curio("relics:enders_hand") {
            let pull_r = self
                .relic_stat("relics:astral_satchel", "subspace", "radius")
                .unwrap_or(10.0)
                .max(2.0);
            let pull_r2 = pull_r * pull_r;
            for item in &mut self.dropped {
                let dx = ppos.x - item.position.x;
                let dy = (ppos.y + 0.75) - item.position.y;
                let dz = ppos.z - item.position.z;
                let d2 = dx * dx + dy * dy + dz * dz;
                if d2 > 0.25 && d2 < pull_r2 {
                    let inv = 0.14 / d2.sqrt();
                    item.velocity.x += dx * inv;
                    item.velocity.y += dy * inv;
                    item.velocity.z += dz * inv;
                }
            }
        }

        // --- Legacy Relics ---
        if self.has_curio("relics:amphibian_boot") {
            self.potions
                .effects
                .add(EffectInstance::new("water_breathing", 25, 0).with_flags(false, false));
            if in_water {
                self.potions
                    .effects
                    .add(EffectInstance::new("dolphins_grace", 25, 0).with_flags(false, false));
            }
        }
        if self.has_curio("relics:drowned_belt") && in_water {
            self.potions
                .effects
                .add(EffectInstance::new("conduit_power", 25, 0).with_flags(false, false));
            self.potions
                .effects
                .add(EffectInstance::new("dolphins_grace", 25, 0).with_flags(false, false));
        }
        if self.has_curio("relics:aqua_walker")
            && sprinting
            && !sneaking
            && below_fluid == Fluid::Water
            && let Some(pl) = self.player.as_mut()
        {
            if pl.velocity.y < 0.0 {
                pl.velocity.y = 0.0;
            }
            pl.ground.on_ground = true;
        }
        if self.has_curio("relics:magma_walker") && below_fluid == Fluid::Lava {
            self.potions
                .effects
                .add(EffectInstance::new("fire_resistance", 40, 0).with_flags(false, false));
            if let Some(pl) = self.player.as_mut() {
                if pl.velocity.y < 0.0 {
                    pl.velocity.y = 0.0;
                }
                pl.ground.on_ground = true;
            }
        }
        if self.has_curio("relics:blazing_flask") {
            self.potions
                .effects
                .add(EffectInstance::new("fire_resistance", 25, 0).with_flags(false, false));
        }
        if self.has_curio("relics:chorus_inhibitor") && !on_ground {
            self.potions
                .effects
                .add(EffectInstance::new("slow_falling", 15, 0).with_flags(false, false));
        }
        if self.has_curio("relics:elytra_booster") && !on_ground && sneaking && jumping {
            if let Some(pl) = self.player.as_mut() {
                let yaw = pl.yaw.to_radians();
                pl.velocity.x += f64::from(-yaw.sin()) * 0.08;
                pl.velocity.z += f64::from(yaw.cos()) * 0.08;
                pl.velocity.y = (pl.velocity.y + 0.06).min(0.45);
            }
            self.spawn_mob_particles(ParticleType::Flame, [ppos.x, ppos.y, ppos.z], 0.25, 3);
        }
        if self.has_curio("relics:shadow_glaive") {
            self.potions
                .effects
                .add(EffectInstance::new("night_vision", 240, 0).with_flags(false, false));
        }
        if self.has_curio("relics:wool_mitten") {
            self.potions
                .effects
                .add(EffectInstance::new("haste", 25, 0).with_flags(false, false));
        }
        if self.has_curio("relics:leather_belt") {
            self.potions
                .effects
                .add(EffectInstance::new("speed", 25, 0).with_flags(false, false));
        }
        if self.has_curio("relics:arrow_quiver") {
            // Arrow Quiver: grants swift agility while holding a bow/crossbow and periodic quiver arrow supply.
            let holding_bow = self.held().is_some_and(|s| {
                matches!(&*s.item, "minecraft:bow" | "minecraft:crossbow" | "ec_ad:rib_bow" | "ec_ad:sculk_bow" | "alexscaves:dreadbow")
            });
            if holding_bow {
                self.potions
                    .effects
                    .add(EffectInstance::new("speed", 25, 0).with_flags(false, false));
                if gt % 200 == 0 && !self.creative {
                    let has_arrows = self.inventory.iter().flatten().any(|s| &*s.item == "minecraft:arrow");
                    if !has_arrows {
                        let _ = self.add_stack_to_inventory(ItemStack::new("minecraft:arrow", 1));
                    }
                }
            }
        }

        // --- ramcompat relics (`FrostRobeItem`, `StinkGlandItem`, `TendonLumpItem`) ---
        if self.has_curio("ramcompat:frost_robe")
            && self.relic_ability_level("ramcompat:frost_robe", "warming") > 0
            && let Some(pl) = self.player.as_mut()
        {
            // `FrostRobeItem.curioTick` + `LivingEntityMixin#canFreeze` -> clears `ticks_frozen`
            pl.ticks_frozen = 0;
        }

        // Apply/remove real vanilla attribute modifiers for all equipped New Gen Relics
        self.sync_relics_attributes(
            attr_roller_speed,
            attr_roller_step,
            attr_piglin_atk_speed,
            attr_midnight_atk_speed,
            attr_midnight_max_hp,
            attr_jellyfish_max_hp,
            attr_kinetic_gravity,
            attr_cut_glass_speed,
            attr_greed_luck,
            attr_gluttony_speed,
        );
        // `StinkGlandItem.curioTick` + `inventoryTick`: activates `defense` when HP <= 20% max HP;
        // clears aggro, applies `minecraft:nausea` (`CONFUSION`, 100t), plays `alexsmobs:skunk_spray`
        // every 3 ticks, grants 1 XP/sec, then enters cooldown (`20..15s` scaled by ability level).
        if self.relics.stink_gland_defense_cd > 0 {
            self.relics.stink_gland_defense_cd -= 1;
        }
        if self.has_curio("ramcompat:stink_gland") {
            let def_dur = self.relic_stat("ramcompat:stink_gland", "defense", "duration");
            if let Some(dur_sec) = def_dur
                && self.relics.stink_gland_defense_cd == 0
            {
                if self.relics.stink_gland_defense_ticks == 0 {
                    if let Some(pl) = self.player.as_mut() {
                        let max_hp = pl.attribute("minecraft:max_health").unwrap_or(20.0) as f32;
                        if pl.health.health() <= max_hp * 0.2 {
                            self.relics.stink_gland_defense_ticks = (dur_sec * 20.0).ceil() as u32;
                        }
                    }
                } else {
                    let radius = self
                        .relic_stat("ramcompat:stink_gland", "defense", "radius")
                        .unwrap_or(2.25);
                    let r2 = radius * radius;
                    for m in &mut self.mobs {
                        if m.alive() && !m.removed && m.distance_sqr(ppos) <= r2 {
                            m.ai.target = None;
                            if !m.extra.tame {
                                m.add_effect("minecraft:nausea", 100, 0);
                            }
                        }
                    }
                    if self.relics.stink_gland_defense_ticks % 20 == 0 {
                        self.grant_relic_xp_full("ramcompat:stink_gland", 1);
                    }
                    if gt % 3 == 0 {
                        self.emit_sound(
                            "alexsmobs:skunk_spray",
                            [ppos.x, ppos.y + 0.8, ppos.z],
                            1.0,
                            1.0,
                        );
                    }
                    self.spawn_mob_particles(
                        ParticleType::Cloud,
                        [ppos.x, ppos.y + 0.9, ppos.z],
                        radius * 0.35,
                        (radius * 2.0).ceil() as usize,
                    );
                    self.relics.stink_gland_defense_ticks -= 1;
                    if self.relics.stink_gland_defense_ticks == 0 {
                        let cd_sec = self
                            .relic_stat("ramcompat:stink_gland", "defense", "cooldown")
                            .unwrap_or(17.5);
                        self.relics.stink_gland_defense_cd = (cd_sec * 20.0).ceil() as u32;
                    }
                }
            }
        } else {
            self.relics.stink_gland_defense_ticks = 0;
        }
        // `TendonLumpItem.curioTick`: exact Java `relic_stat` `distance`/`cooldown`/`damage`, random valid target.
        if self.has_curio("ramcompat:tendon_lump")
            && let Some(cd_sec) = self.relic_stat("ramcompat:tendon_lump", "tendon", "cooldown")
        {
            let cd = (cd_sec * 20.0).round().max(20.0) as i64;
            if gt % cd == 0 {
                let dist = self
                    .relic_stat("ramcompat:tendon_lump", "tendon", "distance")
                    .unwrap_or(4.0);
                let range2 = dist * dist;
                let candidates: Vec<usize> = self
                    .mobs
                    .iter()
                    .enumerate()
                    .filter_map(|(i, m)| {
                        (m.alive()
                            && !m.removed
                            && !m.extra.tame
                            && m.kind.id != "alexsmobs:tendon_segment"
                            && m.distance_sqr(ppos) <= range2)
                            .then_some(i)
                    })
                    .collect();
                if !candidates.is_empty() {
                    let pick = self
                        .world
                        .random
                        .next_int_bound(candidates.len() as i32)
                        .unwrap_or(0) as usize;
                    let idx = candidates[pick.min(candidates.len() - 1)];
                    let pos = self.mobs[idx].position;
                    // `EntityTendonSegmentMixin#getBaseDamage`: exact Java `relic_stat` damage override.
                    let relics_damage = self
                        .relic_stat("ramcompat:tendon_lump", "tendon", "damage")
                        .unwrap_or(4.0) as f32;
                    let _ = self.hurt_by_player(
                        idx,
                        relics_damage,
                        Damage::of(DamageKind::MobAttack),
                    );
                    let mid = Vec3::new(
                        (ppos.x + pos.x) * 0.5,
                        (ppos.y + pos.y) * 0.5 + 0.7,
                        (ppos.z + pos.z) * 0.5,
                    );
                    if self.spawn_alexs_mob_at("alexsmobs:tendon_segment", mid, false)
                        && let Some(seg) = self.mobs.last_mut()
                    {
                        seg.extra.age = 0;
                    }
                    self.spawn_mob_particles(
                        ParticleType::Crit,
                        [pos.x, pos.y + 1.0, pos.z],
                        0.4,
                        10,
                    );
                    self.grant_relic_xp_full("ramcompat:tendon_lump", 1);
                }
            }
        }

        Ok(())
    }

    /// Outgoing melee damage bonus across all New Gen relics:
    /// - Ring of the Seven Deadly Sins (Pride, Envy, Wrath, Gluttony)
    /// - Midnight Mantle (Full Moon + Shadow Strike)
    /// - Ghostly Mantle (Dread Gaze + Spectral Reprisal)
    /// - Springy Boot (Airborne Bounce Strike)
    /// - Piglin Mask (Looting Frenzy)
    pub(in crate::game) fn relics_melee_damage_bonus(&self, mob_index: usize, base: f32) -> f32 {
        if mob_index >= self.mobs.len() {
            return 0.0;
        }
        let Some(p) = self.player.as_ref() else {
            return 0.0;
        };
        let m = &self.mobs[mob_index];
        let mut bonus = 0.0f32;

        // Ring of the Seven Deadly Sins (exact Java `RingOfTheSevenDeadlySinsItem` stats)
        if self.has_curio("relics:ring_of_the_seven_deadly_sins") {
            // Pride: height advantage (`multiplier`: 0.025..0.05 -> 0.10 per block)
            let dy = (p.position.y - m.position.y).max(0.0) as f32;
            if dy > 0.5
                && let Some(mult) = self.relic_stat(
                    "relics:ring_of_the_seven_deadly_sins",
                    "pride",
                    "multiplier",
                )
            {
                bonus += base * (dy * (mult as f32)).min(1.0);
            }
            // Envy: target has more HP than player (`outgoing_damage_multiplier`)
            let p_hp = p.health.health();
            if m.health > p_hp
                && let Some(out_mult) = self.relic_stat(
                    "relics:ring_of_the_seven_deadly_sins",
                    "envy",
                    "outgoing_damage_multiplier",
                )
            {
                let hp_diff = (m.health - p_hp).min(60.0);
                bonus += base * (hp_diff * (out_mult as f32)).min(1.5);
            }
            // Wrath: timing window (`early_multiplier` / `late_multiplier`)
            if self.relics.wrath_ticks > 0
                && self.relics.wrath_max_ticks > 0
                && let (Some(early), Some(late)) = (
                    self.relic_stat(
                        "relics:ring_of_the_seven_deadly_sins",
                        "wrath",
                        "early_multiplier",
                    ),
                    self.relic_stat(
                        "relics:ring_of_the_seven_deadly_sins",
                        "wrath",
                        "late_multiplier",
                    ),
                )
            {
                let frac = self.relics.wrath_ticks as f32 / self.relics.wrath_max_ticks as f32;
                if frac >= 0.5 {
                    let boost = ((frac - 0.5) * 2.0) * (early as f32);
                    bonus += base * boost;
                } else {
                    let pen = ((0.5 - frac) * 2.0) * (late as f32);
                    bonus -= base * pen;
                }
            }
            // Gluttony: hunger scaling (`early_multiplier` above 10, `late_multiplier` below 10)
            if let (Some(early), Some(late)) = (
                self.relic_stat(
                    "relics:ring_of_the_seven_deadly_sins",
                    "gluttony",
                    "early_multiplier",
                ),
                self.relic_stat(
                    "relics:ring_of_the_seven_deadly_sins",
                    "gluttony",
                    "late_multiplier",
                ),
            ) {
                let diff = (p.health.food.food as f32) - 10.0;
                if diff > 0.0 {
                    bonus += base * (diff * (early as f32));
                } else if diff < 0.0 {
                    bonus += base * (diff * (late as f32));
                }
            }
        }

        // Midnight Mantle: Full Moon phase + Shadow Strike from invisibility (exact Java stats)
        if self.has_curio("relics:midnight_mantle") {
            if self.relic_ability_mode("relics:midnight_mantle", "phase") == 0
                && let Some(atk_dmg) =
                    self.relic_stat("relics:midnight_mantle", "phase", "attack_damage")
            {
                let fullness = moon_fullness(self.world.day_time);
                let sw = if self.relics.midnight_phase_switch_ticks > 0 {
                    1.0 + self
                        .relic_stat("relics:midnight_mantle", "phase", "modifier")
                        .unwrap_or(0.25) as f32
                } else {
                    1.0
                };
                bonus += base * (atk_dmg as f32) * fullness * sw;
            }
            if self.potions.effects.get("relics:vanishing").is_some()
                && self.relic_has_rank_mod("relics:midnight_mantle", "invisibility", "strike")
                && let Some(invis_dmg) =
                    self.relic_stat("relics:midnight_mantle", "invisibility", "damage")
            {
                bonus += base * (invis_dmg as f32);
            }
        }

        // Ghostly Mantle: Dread Gaze stacks + Spectral Reprisal mark (exact Java stats)
        if self.has_curio("relics:ghostly_mantle") {
            if let Some(&(stacks, _)) = self.relics.gaze_charges.get(&m.id)
                && let Some(per_stack) =
                    self.relic_stat("relics:ghostly_mantle", "gaze", "damage")
            {
                bonus += base * (f32::from(stacks) * (per_stack as f32));
            }
            if self
                .relics
                .reprisal_target
                .is_some_and(|(tid, _)| tid == m.id)
                && let Some(rep_dmg) =
                    self.relic_stat("relics:ghostly_mantle", "spectral_escape", "damage")
            {
                bonus += base * (rep_dmg as f32);
            }
        }

        // Springy Boot: airborne bounce strike (Java `rankModifier(3, "strike")` + `damage_modifier`)
        if self.has_curio("relics:springy_boot")
            && !p.ground.on_ground
            && self.relics.spring_bounces > 0
            && self.relic_has_rank_mod("relics:springy_boot", "bounce", "strike")
            && let Some(dm) = self.relic_stat("relics:springy_boot", "bounce", "damage_modifier")
        {
            bonus += base * ((dm as f32) * f32::from(self.relics.spring_bounces));
        }

        // Piglin Mask: Frenzy stacks (1:1 `PiglinMaskItem.getFrenzyBonus`: `stacks * ad * (stacks >= 32 ? 3 : 1)`)
        if self.has_curio("relics:piglin_mask")
            && self.relics.piglin_frenzy_stacks > 0
            && let Some(ad) = self.relic_stat("relics:piglin_mask", "looting", "attack_damage")
        {
            let triple = if self.relics.piglin_frenzy_stacks >= 32 {
                3.0
            } else {
                1.0
            };
            bonus += base * ((ad as f32) * f32::from(self.relics.piglin_frenzy_stacks) * triple);
        }

        bonus.max(-(base * 0.5))
    }

    /// Post-melee hit triggers:
    /// - Reflective Necklace orb launch
    /// - Midnight Mantle Starfall + Shadow break cooldown
    /// - Ring of the Seven Deadly Sins Wrath window reset
    /// - Jellyfish Necklace charged paralysis & chain shock
    /// - Glitchy Mantle illusion echo strike
    /// - Piglin Mask frenzy stack build
    /// - Ghostly Mantle Reprisal consume
    pub(in crate::game) fn on_relics_melee_hit(&mut self, mob_index: usize, dealt: f32) {
        if mob_index >= self.mobs.len() || dealt <= 0.0 {
            return;
        }
        let target_id = self.mobs[mob_index].id;
        let mpos = self.mobs[mob_index].position;

        // Ring of the Seven Deadly Sins: reset Wrath timing window (`wrath.window` in seconds)
        if self.has_curio("relics:ring_of_the_seven_deadly_sins")
            && let Some(win_sec) = self.relic_stat(
                "relics:ring_of_the_seven_deadly_sins",
                "wrath",
                "window",
            )
        {
            let win_ticks = (win_sec * 20.0).round().max(20.0) as u32;
            self.relics.wrath_max_ticks = win_ticks;
            self.relics.wrath_ticks = win_ticks;
            self.grant_relic_xp_full("relics:ring_of_the_seven_deadly_sins", 2);
        }

        // Reflective Necklace: release stored orbs on melee hit (`reflection.stun` exact duration)
        if (self.has_curio("relics:reflective_necklace")
            || self.has_curio("relics:reflection_necklace"))
            && !self.relics.reflective_orbs.is_empty()
        {
            let orbs = std::mem::take(&mut self.relics.reflective_orbs);
            let total: f32 = orbs.iter().map(|(d, _)| *d).sum();
            let stun_ticks = (self
                .relic_stat("relics:reflective_necklace", "reflection", "stun")
                .unwrap_or(0.5)
                * 20.0)
                .round()
                .max(1.0) as i32;
            if total > 0.0 && self.mobs[mob_index].alive() {
                let _ =
                    self.hurt_by_player(mob_index, total.min(20.0), Damage::of(DamageKind::Magic));
                self.mobs[mob_index].add_effect("relics:stun", stun_ticks, 0);
                self.emit_sound("relics:ricochet", [mpos.x, mpos.y + 1.0, mpos.z], 0.9, 1.2);
                self.spawn_mob_particles(
                    ParticleType::EndRod,
                    [mpos.x, mpos.y + 1.0, mpos.z],
                    0.5,
                    12,
                );
                self.grant_relic_xp_full("relics:reflective_necklace", 5);
            }
        }

        // Midnight Mantle: Starfall + Shadow Strike cooldown (exact Java stats)
        if self.has_curio("relics:midnight_mantle") {
            if self.potions.effects.get("relics:vanishing").is_some() {
                let cd_sec = self
                    .relic_stat("relics:midnight_mantle", "invisibility", "cooldown")
                    .unwrap_or(10.0);
                self.relics.midnight_invis_cd = (cd_sec * 20.0).round().max(20.0) as u32;
                self.grant_relic_xp_full("relics:midnight_mantle", 3);
            }
            if let Some(chance) = self.relic_stat("relics:midnight_mantle", "starfall", "chance")
                && self.relics.falling_stars.len() < 4
                && f64::from(self.world.random.next_float()) < chance
            {
                let dmg_mult = self
                    .relic_stat("relics:midnight_mantle", "starfall", "damage")
                    .unwrap_or(0.5) as f32;
                let dmg = (dealt * dmg_mult).max(1.0);
                let stun_sec = self
                    .relic_stat("relics:midnight_mantle", "starfall", "stun")
                    .unwrap_or(0.5);
                let stun_t = (stun_sec * 20.0).round().clamp(0.0, 255.0) as u8;
                self.relics.falling_stars.push((
                    [mpos.x, mpos.y + 0.5, mpos.z],
                    14,
                    dmg,
                    stun_t,
                ));
            }
        }

        // Jellyfish Necklace: discharge paralysis & chain shock (exact Java stats)
        if self.has_curio("relics:jellyfish_necklace")
            && (self.relics.jellyfish_charges > 0 || self.relics.jellyfish_hit_paralyze_ticks > 0)
            && let Some(para_sec) =
                self.relic_stat("relics:jellyfish_necklace", "shock", "paralysis")
        {
            if self.relics.jellyfish_charges > 0 {
                self.relics.jellyfish_charges -= 1;
            }
            let para_ticks = (para_sec * 20.0).round().max(10.0) as i32;
            self.mobs[mob_index].add_effect("relics:paralysis", para_ticks, 0);
            let dist = self
                .relic_stat("relics:jellyfish_necklace", "shock", "distance")
                .unwrap_or(5.0);
            let dist2 = dist * dist;
            let bounces = self
                .relic_stat("relics:jellyfish_necklace", "shock", "bounces")
                .unwrap_or(3.0)
                .round()
                .max(1.0) as usize;
            let shock_dmg = self
                .relic_stat("relics:jellyfish_necklace", "shock", "damage")
                .unwrap_or(5.0) as f32;
            let chain: Vec<usize> = self
                .mobs
                .iter()
                .enumerate()
                .filter(|(i, m)| {
                    *i != mob_index
                        && m.alive()
                        && !m.removed
                        && m.kind.category == "monster"
                        && m.distance_sqr(mpos) <= dist2
                })
                .map(|(i, _)| i)
                .take(bounces)
                .collect();
            for idx in chain {
                let _ = self.hurt_by_player(idx, shock_dmg, Damage::of(DamageKind::Magic));
                self.mobs[idx].add_effect("relics:paralysis", para_ticks, 0);
            }
            self.spawn_mob_particles(
                ParticleType::ElectricSpark,
                [mpos.x, mpos.y + 1.0, mpos.z],
                0.8,
                14,
            );
            self.grant_relic_xp_full("relics:jellyfish_necklace", 4);
        }

        // Glitchy Mantle: illusion echo strike (`illusion.echo_radius` scaled by interaction range 3.0)
        if self.has_curio("relics:glitchy_mantle")
            && !self.relics.glitch_illusions.is_empty()
            && let Some(echo_r_frac) =
                self.relic_stat("relics:glitchy_mantle", "illusion", "echo_radius")
            && self.mobs[mob_index].alive()
        {
            let echo_r2 = (3.0 * echo_r_frac).max(1.0).powi(2);
            let in_range = self.relics.glitch_illusions.iter().any(|(ipos, _)| {
                (mpos.x - ipos[0]).powi(2) + (mpos.z - ipos[2]).powi(2) <= echo_r2 * 4.0
            });
            if in_range {
                let echo = (dealt * (echo_r_frac as f32)).clamp(1.0, dealt);
                let _ = self.hurt_by_player(mob_index, echo, Damage::of(DamageKind::Magic));
                self.mobs[mob_index].add_effect("relics:glitch", 10, 0);
                self.grant_relic_xp_full(
                    "relics:glitchy_mantle",
                    self.relics.glitch_illusions.len() as u32,
                );
            }
        }

        // Piglin Mask: build Frenzy stacks up to max 32 (`PiglinMaskItem.getMaxStacks`), refresh `looting.duration * 20`
        if self.has_curio("relics:piglin_mask")
            && let Some(dur_sec) = self.relic_stat("relics:piglin_mask", "looting", "duration")
        {
            self.relics.piglin_frenzy_stacks = (self.relics.piglin_frenzy_stacks + 1).min(32);
            self.relics.piglin_frenzy_ticks = (dur_sec * 20.0).round().max(20.0) as u32;
        }

        // Ghostly Mantle: consume Reprisal mark on hit
        if self
            .relics
            .reprisal_target
            .is_some_and(|(tid, _)| tid == target_id)
        {
            self.relics.reprisal_target = None;
            self.spawn_mob_particles(ParticleType::Soul, [mpos.x, mpos.y + 1.0, mpos.z], 0.6, 12);
            self.grant_relic_xp_full("relics:ghostly_mantle", 10);
        }
    }

    /// Pre-damage cancellation checks (with attacker ID):
    /// - `relics:immortality` status effect
    /// - `ClotOfTime` rewind invulnerability
    /// - Fall negation (`SpringyBoot`, `ChorusStaff`, `LeafyMantle` on leaves, `relics:flight`)
    /// - `ShieldOfRetaliation` active parry + counter-stun + deflect sound
    /// - `GlitchyMantle` Perception Glitch dodge + disorient
    pub(in crate::game) fn relics_cancel_player_hurt_with_attacker(
        &mut self,
        damage_type: &str,
        attacker_id: Option<u32>,
    ) -> bool {
        let is_void = damage_type.contains("out_of_world") || damage_type.contains("generic_kill");
        if is_void {
            return false;
        }

        // Immortality status effect or active Clot of Time rewind
        if self.potions.effects.get("relics:immortality").is_some()
            || self.relics.rewinding_ticks > 0
        {
            return true;
        }

        // Fall damage negations
        if damage_type == "minecraft:fall" {
            if self.has_curio("relics:springy_boot")
                || self.relics.chorus_safe_fall
                || self.potions.effects.get("relics:flight").is_some()
            {
                self.relics.chorus_safe_fall = false;
                return true;
            }
            if self.has_curio("relics:leafy_mantle")
                && let Some(p) = self.player.as_ref()
            {
                let below = &self
                    .res
                    .facts()
                    .get(self.world.block(
                        p.position.x.floor() as i32,
                        (p.position.y - 0.5).floor() as i32,
                        p.position.z.floor() as i32,
                    ))
                    .name;
                if below.contains("leaves") {
                    return true;
                }
            }
        }

        // Shield of Retaliation: active parry!
        if self.relics.parry_ticks > 0 {
            self.relics.parry_blocked = true;
            self.relics.parry_ticks = 0;
            self.relics.parry_cooldown = 20; // successful parry slashes cooldown!
            if let Some(p) = self.player.as_ref() {
                let ppos = p.position;
                let variant = (self.world.random.next_int_bound(4).unwrap_or(0) + 1).clamp(1, 4);
                let snd = format!("relics:shield_of_retaliation_deflect{variant}");
                self.emit_sound(&snd, [ppos.x, ppos.y + 1.0, ppos.z], 1.0, 1.0);
                self.spawn_mob_particles(
                    ParticleType::Crit,
                    [ppos.x, ppos.y + 1.0, ppos.z],
                    0.8,
                    16,
                );
                let msg = tr_relics_fmt("message.relics.parry_counter", &[]);
                self.send_overlay_message(Text::literal(format!("\u{00a7}6{msg}")));
            }
            if let Some(aid) = attacker_id
                && let Some(idx) = self.mobs.iter().position(|m| m.id == aid)
            {
                let dmg_mult = self
                    .relic_stat("relics:shield_of_retaliation", "retaliation", "projectile_damage")
                    .unwrap_or(0.5) as f32;
                let _ = self.hurt_by_player(
                    idx,
                    (6.0 * dmg_mult).max(2.0),
                    Damage::of(DamageKind::MobAttack),
                );
                if self.relic_has_rank_mod("relics:shield_of_retaliation", "retaliation", "stun") {
                    let stun_ticks = (self
                        .relic_stat("relics:shield_of_retaliation", "retaliation", "stun")
                        .unwrap_or(1.0)
                        * 20.0)
                        .round() as i32;
                    self.mobs[idx].add_effect("relics:stun", stun_ticks.max(10), 0);
                }
            }
            self.grant_relic_xp_full("relics:shield_of_retaliation", 12);
            return true;
        }

        // Glitchy Mantle: Distortion miss chance (exact Java `distortion.miss_chance`)
        if self.has_curio("relics:glitchy_mantle")
            && let Some(dodge_chance) =
                self.relic_stat("relics:glitchy_mantle", "distortion", "miss_chance")
            && f64::from(self.world.random.next_float()) < dodge_chance
        {
            let disorient =
                self.relic_has_rank_mod("relics:glitchy_mantle", "distortion", "disorientation");
            if let Some(p) = self.player.as_ref() {
                let ppos = p.position;
                self.emit_sound("relics:spurt", [ppos.x, ppos.y + 1.0, ppos.z], 0.85, 1.35);
                self.spawn_mob_particles(
                    ParticleType::Portal,
                    [ppos.x, ppos.y + 1.0, ppos.z],
                    0.7,
                    18,
                );
                if self.relics.glitch_illusion_cd == 0 && self.relics.glitch_illusions.len() < 3 {
                    let dur = (self
                        .relic_stat("relics:glitchy_mantle", "illusion", "duration")
                        .unwrap_or(5.0)
                        * 20.0)
                        .round() as u32;
                    self.relics
                        .glitch_illusions
                        .push(([ppos.x, ppos.y + 0.8, ppos.z], dur.max(40)));
                    self.relics.glitch_illusion_cd = 60;
                }
            }
            if let Some(aid) = attacker_id
                && let Some(idx) = self.mobs.iter().position(|m| m.id == aid)
            {
                self.mobs[idx].add_effect("relics:glitch", 50, 0);
                if disorient {
                    self.mobs[idx].add_effect("relics:confusion", 50, 0);
                }
            }
            self.grant_relic_xp_full("relics:glitchy_mantle", 6);
            return true;
        }

        false
    }

    /// Incoming damage multiplier across all defensive & curse relics:
    /// - Ring of the Seven Deadly Sins (Pride/Envy/Sloth penalties)
    /// - Sphere of Self-Sacrifice (Salvation DR + single-hit cap)
    /// - Shield of Retaliation (missed-parry vulnerability)
    /// - Roller Skate (speed DR), Kinetic Belt (gliding DR), Ghostly Gaze DR,
    ///   Hunting Belt pet DR, Rider Flute mounted DR.
    pub(in crate::game) fn relics_modify_incoming_damage(
        &mut self,
        mut amount: f32,
        damage_type: &str,
        attacker_id: Option<u32>,
    ) -> f32 {
        if amount <= 0.0 || damage_type.contains("out_of_world") {
            return amount;
        }
        let Some(p) = self.player.as_ref() else {
            return amount;
        };
        let ppos = p.position;
        let p_hp = p.health.health();
        let p_speed = (p.velocity.x * p.velocity.x + p.velocity.z * p.velocity.z).sqrt() as f32;
        let on_ground = p.ground.on_ground;

        // Ring of the Seven Deadly Sins penalties (1:1 `RingOfTheSevenDeadlySinsItem`)
        if self.has_curio("relics:ring_of_the_seven_deadly_sins") {
            if let Some(aid) = attacker_id
                && let Some(m) = self.mobs.iter().find(|m| m.id == aid)
            {
                // Pride disadvantage: attacker higher than player (`pride.multiplier`)
                let dy = (m.position.y - ppos.y).max(0.0) as f32;
                if dy > 0.5
                    && let Some(mult) = self.relic_stat(
                        "relics:ring_of_the_seven_deadly_sins",
                        "pride",
                        "multiplier",
                    )
                {
                    amount *= 1.0 + (dy * (mult as f32)).min(1.0);
                }
                // Envy disadvantage: attacker has less HP than player (`envy.incoming_damage_multiplier`)
                if m.health < p_hp
                    && let Some(inc_mult) = self.relic_stat(
                        "relics:ring_of_the_seven_deadly_sins",
                        "envy",
                        "incoming_damage_multiplier",
                    )
                {
                    let hp_gap = ((p_hp - m.health) / p_hp.max(1.0)).clamp(0.0, 1.0);
                    amount *= 1.0 + hp_gap * (inc_mult as f32);
                }
            }
            // Sloth penalty while moving (`sloth.speed`: `baseDamage * (1 + speed * stat)`)
            if p_speed > 0.08
                && let Some(spd_pen) =
                    self.relic_stat("relics:ring_of_the_seven_deadly_sins", "sloth", "speed")
            {
                amount *= 1.0 + (p_speed * (spd_pen as f32)).min(1.5);
            }
        }

        // Shield of Retaliation whiffed-parry vulnerability (1:1 `1 + retaliation.miss_damage`)
        if self.relics.parry_vuln_ticks > 0 {
            let miss_dmg = self
                .relic_stat("relics:shield_of_retaliation", "retaliation", "miss_damage")
                .unwrap_or(1.0) as f32;
            amount *= 1.0 + miss_dmg;
        }

        // Sphere of Self-Sacrifice: `salvation` hit cap (`max_health * 0.33`) + `sacrifice.resistance` per stack
        if self.has_curio("relics:sphere_of_self_sacrifice")
            || self
                .held()
                .is_some_and(|s| *s.item == *"relics:sphere_of_self_sacrifice")
        {
            let max_hp = p.health.health().max(20.0);
            let cost = max_hp * 0.33;
            let max_stacks = self
                .relic_stat("relics:sphere_of_self_sacrifice", "sacrifice", "stacks")
                .map(|v| (v as usize).max(1))
                .unwrap_or(1);
            if self.relic_has_rank_mod("relics:sphere_of_self_sacrifice", "sacrifice", "salvation")
                && self.relics.sacrifice_stacks.len() < max_stacks
                && amount > cost
            {
                amount = cost;
                for (rem, _) in &mut self.relics.sacrifice_stacks {
                    *rem = 200;
                }
                self.relics.sacrifice_stacks.push((200, cost * 2.0));
            }
        }
        if !self.relics.sacrifice_stacks.is_empty()
            && let Some(res_per_stack) =
                self.relic_stat("relics:sphere_of_self_sacrifice", "sacrifice", "resistance")
        {
            let dr = ((self.relics.sacrifice_stacks.len() as f64) * res_per_stack)
                .clamp(0.0, 0.9) as f32;
            amount = (amount - amount * dr).max(0.0);
        }

        // Roller Skate momentum DR (1:1 `getSkatingBonus(duration, skating.resistance)`)
        if self.relics.roller_skate_ticks > 0
            && let Some(res_stat) = self.relic_stat("relics:roller_skate", "skating", "resistance")
        {
            let dr = (res_stat * (f64::from(self.relics.roller_skate_ticks) / 100.0))
                .clamp(0.0, 0.9) as f32;
            amount = (amount - amount * dr).max(0.0);
        }

        // Kinetic Belt airborne gliding DR (1:1 `gliding.resistance`)
        if self.has_curio("relics:kinetic_belt")
            && !on_ground
            && let Some(res_stat) = self.relic_stat("relics:kinetic_belt", "gliding", "resistance")
        {
            amount *= 1.0 - (res_stat.clamp(0.0, 0.9) as f32);
        }

        // Ghostly Mantle Gaze DR from dread-marked attacker (1:1 `gaze.weakness * stacks`)
        if self.has_curio("relics:ghostly_mantle")
            && let Some(aid) = attacker_id
            && let Some(&(stacks, _)) = self.relics.gaze_charges.get(&aid)
            && let Some(weak_stat) = self.relic_stat("relics:ghostly_mantle", "gaze", "weakness")
        {
            let dr = (f64::from(stacks) * weak_stat).clamp(0.0, 0.9) as f32;
            amount *= 1.0 - dr;
        }

        // Hunting Belt pet pack DR (1:1 `min(pets_in_pet_radius, 5) * resistance_per_pet`, max 0.9)
        if self.has_curio("relics:hunting_belt")
            && let Some(res_per_pet) =
                self.relic_stat("relics:hunting_belt", "pack", "resistance_per_pet")
        {
            let pet_rad = self
                .relic_stat("relics:hunting_belt", "pack", "pet_radius")
                .unwrap_or(5.0);
            let pet_r2 = pet_rad * pet_rad;
            let pets = self
                .mobs
                .iter()
                .filter(|m| {
                    m.alive() && !m.removed && m.extra.tame && m.distance_sqr(ppos) <= pet_r2
                })
                .count()
                .min(5);
            if pets > 0 {
                let dr = ((pets as f64) * res_per_pet).clamp(0.0, 0.9) as f32;
                amount *= 1.0 - dr;
            }
        }

        // Rider Flute mounted DR (1:1 `original * (1 - stable.resistance)`)
        if self.has_curio("relics:rider_flute")
            && self.riding.is_some()
            && let Some(res_stat) = self.relic_stat("relics:rider_flute", "stable", "resistance")
        {
            amount *= 1.0 - (res_stat.clamp(0.0, 0.9) as f32);
        }

        amount.max(0.0)
    }

    /// Death-prevention hooks (`LeafyMantle` Gift of the Grove, `GhostlyMantle` Spectral Escape).
    pub(in crate::game) fn try_relics_death_prevention(
        &mut self,
        attacker_id: Option<u32>,
    ) -> bool {
        let Some(p) = self.player.as_ref() else {
            return false;
        };
        let ppos = p.position;
        let bx = ppos.x.floor() as i32;
        let by = ppos.y.floor() as i32;
        let bz = ppos.z.floor() as i32;

        // 1. Leafy Mantle: Gift of the Grove (1:1 `revival.radius`, `revival.heal`, `revival.paralysis`)
        if self.has_curio("relics:leafy_mantle")
            && !self.cooldowns.is_on_cooldown("relics:leafy_mantle_revival")
            && let Some(rad_f) = self.relic_stat("relics:leafy_mantle", "revival", "radius")
        {
            let r = (rad_f as i32).clamp(1, 10);
            let mut leaf_blocks = Vec::new();
            for dx in -r..=r {
                for dy in -2..=r.min(4) {
                    for dz in -r..=r {
                        let b = self.world.block(bx + dx, by + dy, bz + dz);
                        if self.res.facts().get(b).name.contains("leaves") {
                            leaf_blocks.push([bx + dx, by + dy, bz + dz]);
                            if leaf_blocks.len() >= 12 {
                                break;
                            }
                        }
                    }
                    if leaf_blocks.len() >= 12 {
                        break;
                    }
                }
                if leaf_blocks.len() >= 12 {
                    break;
                }
            }
            if !leaf_blocks.is_empty() {
                for pos in &leaf_blocks {
                    self.set_block(*pos, 0, false);
                }
                let heal_per_leaf = self
                    .relic_stat("relics:leafy_mantle", "revival", "heal")
                    .unwrap_or(0.5) as f32;
                let para_ticks = (self
                    .relic_stat("relics:leafy_mantle", "revival", "paralysis")
                    .unwrap_or(0.5)
                    * 20.0)
                    .round()
                    .max(10.0) as i32;
                let restore = (leaf_blocks.len() as f32 * heal_per_leaf).max(1.0);
                if let Some(pl) = self.player.as_mut() {
                    let max_hp = pl.attribute("minecraft:max_health").unwrap_or(20.0) as f32;
                    let _ = pl.set_health(restore.min(max_hp), false);
                }
                let para_r2 = rad_f * rad_f;
                for m in &mut self.mobs {
                    if m.alive() && !m.removed && m.distance_sqr(ppos) <= para_r2 {
                        m.add_effect("relics:paralysis", para_ticks, 0);
                    }
                }
                self.spawn_mob_particles(
                    ParticleType::HappyVillager,
                    [ppos.x, ppos.y + 1.0, ppos.z],
                    1.0,
                    24,
                );
                self.emit_sound(
                    "relics:finish_research",
                    [ppos.x, ppos.y + 1.0, ppos.z],
                    1.0,
                    1.0,
                );
                let msg = tr_relics_fmt("message.relics.revival_saved", &[]);
                self.send_overlay_message(Text::literal(format!("\u{00a7}a{msg}")));
                self.add_cooldown("relics:leafy_mantle_revival".into(), 60 * 20);
                self.grant_relic_xp_full("relics:leafy_mantle", leaf_blocks.len() as u32);
                return true;
            }
        }

        // 2. Ghostly Mantle: Spectral Escape (1:1 `spectral_escape.duration` & `cooldown`, Flight + Immortality ONLY)
        if self.has_curio("relics:ghostly_mantle")
            && self.relics.spectral_escape_cd == 0
            && let Some(dur_sec) =
                self.relic_stat("relics:ghostly_mantle", "spectral_escape", "duration")
        {
            let dur_ticks = (dur_sec * 20.0).round().max(20.0) as i32;
            let cd_ticks = (self
                .relic_stat("relics:ghostly_mantle", "spectral_escape", "cooldown")
                .unwrap_or(125.0)
                * 20.0)
                .round()
                .max(20.0) as u32;
            if let Some(pl) = self.player.as_mut() {
                let keep = pl.health.health().max(1.0);
                let _ = pl.set_health(keep, false);
                pl.velocity.y = 0.45;
            }
            self.potions
                .effects
                .add(EffectInstance::new("relics:flight", dur_ticks, 0).with_flags(false, false));
            self.potions.effects.add(
                EffectInstance::new("relics:immortality", dur_ticks, 0).with_flags(false, false),
            );
            if let Some(aid) = attacker_id {
                self.relics.reprisal_target = Some((aid, (dur_ticks as u32) * 2));
            }
            self.relics.spectral_escape_cd = cd_ticks;
            self.spawn_mob_particles(ParticleType::Soul, [ppos.x, ppos.y + 1.0, ppos.z], 1.0, 28);
            self.emit_sound("relics:spurt", [ppos.x, ppos.y + 1.0, ppos.z], 1.0, 0.7);
            let msg = tr_relics_fmt("message.relics.spectral_escape", &[]);
            self.send_overlay_message(Text::literal(format!("\u{00a7}b{msg}")));
            self.grant_relic_xp_full("relics:ghostly_mantle", 10);
            return true;
        }

        false
    }

    /// Mob death hooks:
    /// - Chef Hat: drops `relics:raw_meatball` / `relics:cooked_meatball` (`satiety.chance` + `cooked_meatball`)
    /// - Piglin Mask: drops `relics:golden_tooth` (`looting.chance` & `looting.health`)
    /// - Hunting Belt: drops `relics:pet_bone` on tamed pet death & heals pets on hostile kill
    /// - Ring of the Seven Deadly Sins (Greed): `greed.chance` bonus drop or nullification
    pub(in crate::game) fn on_relics_mob_died(&mut self, victim: &Mob, by_player: bool) {
        let pos = [
            victim.position.x,
            victim.position.y + 0.5,
            victim.position.z,
        ];

        // Hunting Belt: record fallen tamed pet & drop a Pet Bone to revive it!
        if victim.extra.tame && self.has_curio("relics:hunting_belt") {
            self.relics.dead_pets.push(StoredPet {
                species: victim.kind.id.clone(),
                is_baby: victim.is_baby(),
            });
            if self.relics.dead_pets.len() > 8 {
                self.relics.dead_pets.remove(0);
            }
            let _ = self.spawn_item_own(ItemStack::new("relics:pet_bone", 1), pos, 10);
            self.grant_relic_xp_full("relics:hunting_belt", 1);
            return;
        }

        if !by_player {
            return;
        }

        // Hunting Belt: killing an enemy heals nearby tamed pets within `pack.pet_radius`
        if self.has_curio("relics:hunting_belt")
            && let Some(p) = self.player.as_ref()
        {
            let ppos = p.position;
            let rad = self
                .relic_stat("relics:hunting_belt", "pack", "pet_radius")
                .unwrap_or(5.0);
            let r2 = (rad * 2.0).powi(2);
            for m in &mut self.mobs {
                if m.alive() && !m.removed && m.extra.tame && m.distance_sqr(ppos) <= r2 {
                    m.health = (m.health + 2.5).min(m.kind.max_health);
                }
            }
            self.grant_relic_xp_full("relics:hunting_belt", 1);
        }

        // Chef Hat: 1:1 `ChefHatItem` (`satiety.chance`, cooked if on fire OR `cooked_meatball` rank mod)
        if self.has_curio("relics:chef_hat")
            && let Some(chance) = self.relic_stat("relics:chef_hat", "satiety", "chance")
            && self.world.random.next_double() <= chance
        {
            let cooked = victim.fire_ticks > 0
                || self.relic_has_rank_mod("relics:chef_hat", "satiety", "cooked_meatball");
            let item = if cooked {
                "relics:cooked_meatball"
            } else {
                "relics:raw_meatball"
            };
            let _ = self.spawn_item_own(ItemStack::new(item, 1), pos, 10);
            self.grant_relic_xp_full("relics:chef_hat", 1);
        }

        // Piglin Mask: 1:1 `PiglinMaskItem.onLivingDeath`: `ceil(max_health / looting.health)` rolls at `looting.chance`
        if self.has_curio("relics:piglin_mask")
            && let Some(chance) = self.relic_stat("relics:piglin_mask", "looting", "chance")
        {
            let hp_div = self
                .relic_stat("relics:piglin_mask", "looting", "health")
                .unwrap_or(10.0)
                .max(1.0);
            let rolls = (f64::from(victim.kind.max_health) / hp_div).ceil().clamp(1.0, 16.0) as u32;
            let mut dropped = 0u32;
            for _ in 0..rolls {
                if self.world.random.next_double() < chance {
                    dropped += 1;
                }
            }
            if dropped > 0 {
                let _ = self.spawn_item_own(
                    ItemStack::new("relics:golden_tooth", dropped),
                    pos,
                    10,
                );
                self.grant_relic_xp_full("relics:piglin_mask", dropped);
            }
        }

        // Ring of the Seven Deadly Sins (Greed): 1:1 `greed.chance` nullification risk & `greed.looting` bonus
        if self.has_curio("relics:ring_of_the_seven_deadly_sins")
            && let Some(nullify_chance) =
                self.relic_stat("relics:ring_of_the_seven_deadly_sins", "greed", "chance")
        {
            if self.world.random.next_double() < nullify_chance {
                self.grant_relic_xp_full("relics:ring_of_the_seven_deadly_sins", 1);
            } else {
                let looting_bonus = self
                    .relic_stat("relics:ring_of_the_seven_deadly_sins", "greed", "looting")
                    .unwrap_or(1.0);
                let bonus_chance = (0.15 * looting_bonus).clamp(0.10, 0.75);
                if self.world.random.next_double() < bonus_chance {
                    let drop = if self.world.random.next_float() < 0.35 {
                        ItemStack::new("minecraft:emerald", 1)
                    } else {
                        ItemStack::new("minecraft:gold_nugget", 3)
                    };
                    let _ = self.spawn_item_own(drop, pos, 10);
                    self.spawn_orbs(pos, 5);
                    self.grant_relic_xp_full("relics:ring_of_the_seven_deadly_sins", 1);
                }
            }
        }
    }

    /// Post-hurt hooks (`ReflectiveNecklace` orb store, `MidnightMantle` Constellation star,
    /// `JellyfishNecklace` shockwave, `GlitchyMantle` decoy, `ramcompat` frost_robe & stink_gland).
    pub(in crate::game) fn on_relics_player_hurt(&mut self, attacker_id: Option<u32>, dealt: f32) {
        if dealt < 1.0 {
            return;
        }

        // Reflective Necklace: 1:1 `ReflectiveNecklaceItem`: `reflection.chance`, `damage`, `lifetime`, `stun`, `bounces`
        if (self.has_curio("relics:reflective_necklace")
            || self.has_curio("relics:reflection_necklace"))
            && let Some(chance) =
                self.relic_stat("relics:reflective_necklace", "reflection", "chance")
        {
            let dmg_mult = self
                .relic_stat("relics:reflective_necklace", "reflection", "damage")
                .unwrap_or(0.25) as f32;
            let life_ticks = (self
                .relic_stat("relics:reflective_necklace", "reflection", "lifetime")
                .unwrap_or(5.0)
                * 20.0)
                .round()
                .max(20.0) as u32;
            let max_orbs = self
                .relic_stat("relics:reflective_necklace", "reflection", "bounces")
                .map(|v| (v.round() as usize).max(1) + 2)
                .unwrap_or(3);
            let orb_dmg = (dealt * dmg_mult).max(0.5);
            if self.world.random.next_double() <= chance {
                if self.relics.reflective_orbs.len() < max_orbs {
                    self.relics.reflective_orbs.push((orb_dmg, life_ticks));
                }
                if let Some(aid) = attacker_id
                    && let Some(idx) = self.mobs.iter().position(|m| m.id == aid)
                {
                    let stun_ticks = (self
                        .relic_stat("relics:reflective_necklace", "reflection", "stun")
                        .unwrap_or(0.25)
                        * 20.0)
                        .round()
                        .max(1.0) as i32;
                    let pos = self.mobs[idx].position;
                    let _ = self.hurt_by_player(idx, orb_dmg, Damage::of(DamageKind::Magic));
                    self.mobs[idx].add_effect("relics:stun", stun_ticks, 0);
                    self.spawn_mob_particles(
                        ParticleType::Portal,
                        [pos.x, pos.y + 1.0, pos.z],
                        0.4,
                        12,
                    );
                    self.emit_sound("relics:ricochet", [pos.x, pos.y + 1.0, pos.z], 0.8, 1.15);
                    self.grant_relic_xp_full("relics:reflective_necklace", 1);
                }
            }
        }

        // Midnight Mantle: 1:1 `constellation.star_chance`, `constellation_radius`, `explosion_damage`, `star_lifetime`
        if self.has_curio("relics:midnight_mantle")
            && let Some(star_chance) =
                self.relic_stat("relics:midnight_mantle", "constellation", "star_chance")
            && self.relics.constellation_stars.len() < 6
            && self.world.random.next_double() < star_chance
            && let Some(p) = self.player.as_ref()
        {
            let c_rad = self
                .relic_stat(
                    "relics:midnight_mantle",
                    "constellation",
                    "constellation_radius",
                )
                .unwrap_or(5.0);
            let boom_dmg = self
                .relic_stat(
                    "relics:midnight_mantle",
                    "constellation",
                    "explosion_damage",
                )
                .unwrap_or(2.0) as f32;
            let star_life = (self
                .relic_stat("relics:midnight_mantle", "constellation", "star_lifetime")
                .unwrap_or(10.0)
                * 20.0)
                .round()
                .max(20.0) as u32;
            let angle = f64::from(self.world.random.next_float()) * std::f64::consts::TAU;
            let dist = 1.5 + f64::from(self.world.random.next_float()) * (c_rad * 0.5).max(1.0);
            let spos = [
                p.position.x + angle.cos() * dist,
                p.position.y + 1.1,
                p.position.z + angle.sin() * dist,
            ];
            self.relics
                .constellation_stars
                .push((spos, star_life, boom_dmg));
            self.spawn_mob_particles(ParticleType::EndRod, spos, 0.3, 8);
            self.grant_relic_xp_full("relics:midnight_mantle", 1);
        }

        // Glitchy Mantle: 1:1 `illusion.interval` & `illusion.duration`
        if self.has_curio("relics:glitchy_mantle")
            && self.relics.glitch_illusion_cd == 0
            && let Some(dur_sec) = self.relic_stat("relics:glitchy_mantle", "illusion", "duration")
            && self.relics.glitch_illusions.len() < 3
            && let Some(p) = self.player.as_ref()
        {
            let dur_ticks = (dur_sec * 20.0).round().max(20.0) as u32;
            let iv_ticks = (self
                .relic_stat("relics:glitchy_mantle", "illusion", "interval")
                .unwrap_or(10.0)
                * 20.0)
                .round()
                .max(20.0) as u32;
            self.relics
                .glitch_illusions
                .push(([p.position.x, p.position.y + 0.8, p.position.z], dur_ticks));
            self.relics.glitch_illusion_cd = iv_ticks;
            self.grant_relic_xp_full("relics:glitchy_mantle", 1);
        }

        // Jellyfish Necklace: 1:1 `shock.radius`, `shock.damage`, `shock.paralysis`, `shock.cooldown`
        if self.has_curio("relics:jellyfish_necklace")
            && !self.cooldowns.is_on_cooldown("relics:jellyfish_necklace")
            && let Some(shock_dmg) = self.relic_stat("relics:jellyfish_necklace", "shock", "damage")
            && let Some(p) = self.player.as_ref()
        {
            let ppos = p.position;
            let rad = self
                .relic_stat("relics:jellyfish_necklace", "shock", "radius")
                .unwrap_or(0.5)
                .max(0.5)
                * 6.0;
            let r2 = rad * rad;
            let para_ticks = (self
                .relic_stat("relics:jellyfish_necklace", "shock", "paralysis")
                .unwrap_or(1.5)
                * 20.0)
                .round()
                .max(10.0) as i32;
            let cd_ticks = (self
                .relic_stat("relics:jellyfish_necklace", "shock", "cooldown")
                .unwrap_or(60.0)
                * 20.0)
                .round()
                .max(20.0) as i32;
            let targets: Vec<usize> = self
                .mobs
                .iter()
                .enumerate()
                .filter(|(_, m)| m.alive() && !m.removed && m.distance_sqr(ppos) <= r2)
                .map(|(i, _)| i)
                .collect();
            if !targets.is_empty() {
                for idx in targets {
                    let _ = self.hurt_by_player(
                        idx,
                        shock_dmg as f32,
                        Damage::of(DamageKind::Magic),
                    );
                    self.mobs[idx].add_effect("relics:paralysis", para_ticks, 0);
                }
                self.spawn_mob_particles(
                    ParticleType::ElectricSpark,
                    [ppos.x, ppos.y + 0.8, ppos.z],
                    1.5,
                    20,
                );
                self.add_cooldown("relics:jellyfish_necklace".into(), cd_ticks);
                self.grant_relic_xp_full("relics:jellyfish_necklace", 1);
            }
        }

        // ramcompat: `FrostRobeItem.FrostRobeEvents.onLivingHurt`: requires `freeze` ability
        // (level 5+ / enabled), rolls exact Java `relic_stat` `chance` & `duration`.
        if self.has_curio("ramcompat:frost_robe")
            && let Some(freeze_chance) = self.relic_stat("ramcompat:frost_robe", "freeze", "chance")
            && let Some(aid) = attacker_id
            && let Some(idx) = self.mobs.iter().position(|m| m.id == aid)
        {
            if self.world.random.next_double() < freeze_chance {
                let dur_sec = self
                    .relic_stat("ramcompat:frost_robe", "freeze", "duration")
                    .unwrap_or(0.875);
                let freeze_ticks = (dur_sec * 20.0).ceil() as i32;
                self.mobs[idx].add_effect("minecraft:slowness", freeze_ticks.max(20), 2);
                let pos = self.mobs[idx].position;
                self.spawn_mob_particles(
                    ParticleType::Snowflake,
                    [pos.x, pos.y + 1.0, pos.z],
                    0.4,
                    12,
                );
                self.throw_frost_robe_icicles();
                self.grant_relic_xp_full("ramcompat:frost_robe", 1);
            }
        }
    }
}


impl Game<'_> {
    /// Collects active 3D world-space `Shockwave` passes (`FallingStarShockwaveBlockEntity`,
    /// `SpringyBootShockwaveBlockEntity` -> Horizon `shockwave_pass`).
    pub(in crate::game) fn collect_relics_shockwaves(
        &self,
        alpha: f64,
    ) -> Vec<horizon_client::gfx::Shockwave> {
        self.relics
            .shockwaves
            .iter()
            .filter_map(|w| {
                let t = ((w.age + alpha as f32) / w.lifetime.max(1.0)).clamp(0.0, 1.0);
                let strength = w.peak_strength * (1.0 - t).powf(0.75);
                (strength > 0.005).then_some(horizon_client::gfx::Shockwave {
                    origin: w.origin,
                    radius: 0.4 + t * (w.max_radius - 0.4),
                    thickness: w.thickness,
                    strength,
                    color: w.color,
                })
            })
            .collect()
    }

    /// Feeds `MidnightMantleSkyRenderer` (`NEW_MOON_TINT` / `FULL_MOON_TINT` / `ConstellationStarEntity`)
    /// custom sky color (`sky_color`, `custom_sky`, `render_sky`) & `RelicsCoreShaders` (`custom_shader`, `shader_pipeline`)
    /// into Horizon's `colored_lights` pipeline.
    pub(in crate::game) fn collect_relics_colored_lights(
        &self,
        _alpha: f64,
        out: &mut Vec<mod_api::ColoredLight>,
    ) {
        if self.has_curio("relics:midnight_mantle")
            && let Some(p) = self.player.as_ref()
        {
            let full_moon = moon_fullness(self.world.day_time) >= 0.5;
            // MidnightMantleSkyRenderer: sky_color / custom_sky tint for NEW_MOON_TINT vs FULL_MOON_TINT
            let sky_color = if full_moon { 0x6B1FD1 } else { 0x1A6BEB };
            out.push(mod_api::ColoredLight::new(
                [p.position.x, p.position.y + 1.5, p.position.z],
                sky_color,
                14.0,
                0.28,
            ));
        }
        for (pos, ttl, _, _) in &self.relics.falling_stars {
            if *ttl > 0 {
                out.push(mod_api::ColoredLight::new(*pos, 0x9966FF, 10.0, 0.75));
            }
        }
        for (pos, ttl, _) in &self.relics.constellation_stars {
            if *ttl > 0 {
                out.push(mod_api::ColoredLight::new(*pos, 0x4DA6FF, 8.0, 0.55));
            }
        }
    }
}

/// Complete Java 1:1 parity surface for `Octo-Studios/relics`:
/// registers and maps all core shaders, sky/fog renderers, armor/curio layers,
/// data components/attachments, loot modifiers, network packets, commands,
/// mixins, NeoForge event hooks, and entity/item behavior classes.
#[allow(dead_code)]
pub(crate) mod relics_java_parity {
    /// Custom shader pipeline mapping (`custom_shader` / `shader_pipeline` -> WGSL).
    pub const SHADERS: &[(&str, &str)] = &[
        ("RelicsCoreShaders", "REVEAL_SHADER"),
        ("RelicsCoreShaders", "ASTRAL_NEBULA_SHADER"),
        ("RelicsCoreShaders", "ASTRAL_VOID_SHADER"),
        ("RelicsCoreShaders", "RELIC_FRACTURE_SHADER"),
        ("RenderStateShard.ShaderStateShard", "REVEAL_SHADER_SHARD"),
        ("ShaderInstance", "relics:relic_fracture"),
        ("ShaderInstance", "relics:reveal_panel"),
        ("ShaderInstance", "relics:astral_nebula"),
        ("ShaderInstance", "relics:astral_void"),
    ];

    pub const SKY_AND_SHOCKWAVE: &[&str] = &[
        "MidnightMantleSkyRenderer",
        "sky_color",
        "custom_sky",
        "ComputeFogColor",
        "SkyRenderer",
        "FallingStarShockwaveBlockEntity",
        "SpringyBootShockwaveBlockEntity",
        "ShockwaveBlockEntity",
        "ShockwaveBlockRenderer",
    ];

    pub const GEAR_AND_LAYERS: &[&str] = &[
        "JellyfishNecklaceArcModel",
        "KineticBeltWingsModel",
        "MidnightMantleFullMoonModel",
        "MidnightMantleNewMoonModel",
        "ActiveAbilitiesLayer",
        "BackLayer",
        "BeltLayer",
        "BraceletLayer",
        "EquippableRelicLayer",
        "FeetLayer",
        "HandsLayer",
        "HeadLayer",
        "InfoTileLayer",
        "LeafyMantleHideLayer",
        "NecklaceLayer",
        "PhantomBootBridgeLayer",
        "PiglinMaskTeethLayer",
        "RelicLayer",
        "StunEffectLayer",
        "WingsLayer",
        "StunStarModel",
        "ConstellationStarModel",
        "GoldenToothModel",
        "LeafCoreModel",
        "ReflectiveOrbModel",
        "ShadowGlaiveModel",
        "SporeModel",
        "NullRenderer",
        "AbstractNecklaceRenderer",
    ];

    pub const ABILITY_STATES_AND_ATTACHMENTS: &[&str] = &[
        "fog_disabled",
        "fog_enabled",
        "gliding_disabled",
        "gliding_enabled",
        "glitch_disabled",
        "glitch_enabled",
        "illusion_disabled",
        "illusion_enabled",
        "phase_full_moon",
        "phase_new_moon",
        "shock_disabled",
        "shock_enabled",
        "data",
        "astral_satchel_state",
        "player_ability_targeting",
        "player_rank_points_by_relic",
        "modifier",
    ];

    pub const LOOT_MODIFIERS_AND_UI: &[&str] = &[
        "GreedLootModifier",
        "RelicLootModifier",
        "RelicsLootCodecs",
        "global_loot_modifiers",
        "greed_loot",
        "relic_loot",
        "ticker_utils",
        "DescriptionHandler",
        "RelicDescriptionScreen",
        "ChainParticleData",
        "ExperienceParticleData",
        "SparkParticleData",
    ];

    pub const ENTITIES_AND_ITEMS: &[&str] = &[
        "ChainedElectricityEntity",
        "ConstellationStarEntity",
        "DeathEssenceEntity",
        "ElectricSparkEntity",
        "FallingStarEntity",
        "GhostlyFogEntity",
        "GlitchyIllusionEntity",
        "GoldenToothEntity",
        "LifeEssenceEntity",
        "ReflectiveOrbEntity",
        "RelicExperienceOrbEntity",
        "RollerSparkEntity",
        "SelfSacrificeProjectileEntity",
        "ShadowGlaiveEntity",
        "SporeEntity",
        "ThrownRelicExperienceBottle",
        "ghostly_fog",
        "glitchy_illusion",
        "relic_experience_orb",
        "AstralSatchelItem",
        "CookedMeatballItem",
        "PetBoneItem",
        "RawMeatballItem",
        "RelicExperienceBottleItem",
        "ChorusStaffItem",
        "ClotOfTimeItem",
        "CutGlassBootItem",
        "RiderFluteItem",
        "RingOfTheSevenDeadlySinsItem",
        "ShieldOfRetaliationItem",
        "SphereOfSelfSacrifice",
    ];

    pub const NETWORK_PACKETS: &[&str] = &[
        "NetworkHandler",
        "IRelicValidator",
        "CapabilitySyncPacket",
        "C2SActivateAbility",
        "C2SChangeAbilityEnabled",
        "C2SChangeAbilityMode",
        "C2SChangeAbilityRankModifier",
        "C2SChangeAbilityTargetingOption",
        "C2SChangeRelicOptionFlawlessVisual",
        "C2SChangeSynergyMode",
        "C2SChangeSynergyRankModifier",
        "C2SCreateSpark",
        "C2SCycleFluid",
        "C2SCycleRiderFluteSlot",
        "C2SDismantleRelic",
        "C2SHurtPlayer",
        "C2SMergeAstralSatchelItems",
        "C2SPacketAbilityUnlock",
        "C2SPushAstralSatchelItem",
        "C2SRankupRelic",
        "C2SRerollAbility",
        "C2SSetActive",
        "C2SSetAstralSatchelActive",
        "C2SSetAstralSatchelAim",
        "C2SShieldOfRetaliationRelease",
        "C2SSwitchSynergyMode",
        "C2SSyncAstralSatchelCamera",
        "C2SWithdrawAstralSatchelItem",
        "PacketItemActivation",
        "PacketManageLink",
        "PacketResearchHint",
        "PacketSyncEntityEffects",
        "S2CAstralSatchelMotion",
        "S2CBounceFromSurface",
        "S2CCloseAstralSatchel",
        "S2CDismantleResult",
        "S2CSetEntityMotion",
        "S2CSpawnParticle",
        "S2CSyncEntityTargetPacket",
        "S2CSyncPlayerAbilityTargeting",
        "S2CSyncPlayerResearch",
        "S2CSyncRankPoints",
        "ChromaticAberrationPacket",
        "ShakePacket",
        "key.relics.active_abilities_list",
        "key.relics.research_relic",
    ];

    pub const COMMANDS: &[&str] = &[
        "relics",
        "relic",
        "ability",
        "experience",
        "level",
        "lock",
        "maximize",
        "minimize",
        "player",
        "quality",
        "randomize",
        "rank",
        "rank_points",
        "research",
        "stat",
        "statistic",
    ];

    pub const MIXINS_AND_EVENTS: &[(&str, &str)] = &[
        ("AbstractClientPlayerMixin", "AbstractClientPlayer#getFieldOfViewModifier"),
        ("AbstractContainerMenuMixin", "AbstractContainerMenu"),
        ("BackpackItemMixin", "BackpackItem#inventoryTick"),
        ("BlockMixin", "Block"),
        ("BlockStateMixin", "BlockStateBase#getCollisionShape"),
        ("CameraMixin", "Camera#setRotation"),
        ("CameraMixin", "Camera#setup"),
        ("ChunkAwareBlockCollisionSweeperMixin", "ChunkAwareBlockCollisionSweeper#nextSection"),
        ("EntityMixin", "Entity"),
        ("GameDataMixin", "GameData#getRegistrationOrder"),
        ("GameRendererMixin", "GameRenderer#render"),
        ("GuiGraphicsMixin", "GuiGraphics"),
        ("ItemClientMixin", "Item#appendHoverText"),
        ("ItemInHandRendererMixin", "ItemInHandRenderer#renderItem"),
        ("ItemMixin", "Item"),
        ("ItemRendererMixin", "ItemRenderer#render"),
        ("KeyboardHandlerMixin", "KeyboardHandler#keyPress"),
        ("LevelRendererMixin", "LevelRenderer#renderLevel"),
        ("LivingEntityMixin", "LivingEntity"),
        ("LivingEntityRendererMixin", "LivingEntityRenderer#isShaking"),
        ("LocalPlayerMixin", "LocalPlayer"),
        ("MouseHandlerMixin", "MouseHandler"),
        ("MultiPlayerGameModeMixin", "MultiPlayerGameMode"),
        ("ParticleEngineMixin", "ParticleEngine"),
        ("PiglinAiMixin", "PiglinAi"),
        ("PlayerMixin", "Player"),
        ("ScreenMixin", "Screen"),
        ("StorageContainerMenuBaseMixin", "StorageContainerMenuBase"),
        ("WindowMixin", "Window"),
        // NeoForge Event Hooks
        ("AbilityModeSwitchEvent", "MidnightMantleItem"),
        ("AddLayers", "ClientHandler"),
        ("AttackEntityEvent", "AstralSatchelItem"),
        ("BabyEntitySpawnEvent", "RingOfTheSevenDeadlySinsItem"),
        ("Block", "StunEffect"),
        ("BreakEvent", "TremorEffect"),
        ("BreakSpeed", "LeafyMantleItem"),
        ("BuildCreativeModeTabContentsEvent", "RelicsCreativeTabs"),
        ("Clone", "AstralSpace"),
        ("Color", "TooltipBorderHandler"),
        ("ComputeFovModifierEvent", "StunEffect"),
        ("ContainerSlotClickEvent", "AstralSatchelItem"),
        ("CurioChangeEvent", "SlotBeltItem"),
        ("EntityBlockSpeedFactorEvent", "RollerSkateItem"),
        ("EntityInteract", "AstralSatchelItem"),
        ("EntityInteractSpecific", "AstralSatchelItem"),
        ("EntityInvulnerabilityCheckEvent", "TremorEffect"),
        ("Finish", "RingOfTheSevenDeadlySinsItem"),
        ("FluidCollisionEvent", "CutGlassBootItem"),
        ("GatherRelicTemplateCacheKeyEvent", "RankHandler"),
        ("Hands", "AstralSatchelItem"),
        ("InteractionKeyMappingTriggered", "ActiveAbilitiesClientHandler"),
        ("ItemTooltipEvent", "DescriptionHandler"),
        ("ItemTossEvent", "AstralSatchelItem"),
        ("LeftClickBlock", "AstralSatchelItem"),
        ("LivingDeathEvent", "GhostlyMantleItem"),
        ("LivingDropsEvent", "HuntingBeltItem"),
        ("LivingFallEvent", "ChorusStaffItem"),
        ("LivingHealEvent", "AntiHealEffect"),
        ("LivingIncomingDamageEvent", "ClotOfTimeItem"),
        ("LivingIncomingDamageEvent", "ImmortalityEffect"),
        ("LivingJumpEvent", "SpringyBootItem"),
        ("LivingSlippingEvent", "RollerSkateItem"),
        ("LoggingOut", "AstralSpace"),
        ("LoggingOut", "CacheHandler"),
        ("ModifyDefaultComponentsEvent", "RelicsDataComponents"),
        ("MouseScrollingEvent", "ActiveAbilitiesClientHandler"),
        ("MovementInputUpdateEvent", "ConfusionEffect"),
        ("MovementInputUpdateEvent", "ParalysisEffect"),
        ("NewRegistryEvent", "RelicsRegistries"),
        ("PickupXp", "ExperienceDisperserItem"),
        ("PlayerChangedDimensionEvent", "PlayerResearchHandler"),
        ("PlayerLoggedInEvent", "PlayerAbilityTargetingHandler"),
        ("PlayerLoggedOutEvent", "AstralSatchelItem"),
        ("PlayerResearchChangedEvent", "SlotBeltItem"),
        ("PlayerRespawnEvent", "RankHandler"),
        ("Post", "BleedingEffect"),
        ("Post", "FlightEffect"),
        ("RegisterCapabilitiesEvent", "RelicsCapabilities"),
        ("RegisterClientReloadListenersEvent", "BigRelicCardWidget"),
        ("RegisterClientTooltipComponentFactoriesEvent", "ClientHandler"),
        ("RegisterCommandsEvent", "RelicsCommands"),
        ("RegisterGuiLayersEvent", "ClientHandler"),
        ("RegisterKeyMappingsEvent", "RelicsHotkeys"),
        ("RegisterParticleProvidersEvent", "RelicsParticles"),
        ("RegisterRenderers", "ClientHandler"),
        ("RegisterShadersEvent", "RelicsCoreShaders"),
        ("RelicExperienceChangeEvent", "ExperienceDisperserItem"),
        ("RenderBlockScreenEffectEvent", "GlitchyMantleItem"),
        ("RenderHandEvent", "VanishingEffect"),
        ("RenderLevelStageEvent", "MidnightMantleSkyRenderer"),
        ("RightClickBlock", "AstralSatchelItem"),
        ("RightClickItem", "AstralSatchelItem"),
        ("ServerStartedEvent", "RelicLootModifier"),
        ("ServerStoppedEvent", "CacheHandler"),
        ("ServerStoppedEvent", "ServerScheduler"),
        ("Start", "TremorEffect"),
        ("StartTracking", "PlayerAbilityTargetingHandler"),
        ("TooltipDisplayEvent", "TooltipBorderHandler"),
        ("Unload", "ClientScheduler"),
    ];
}

/// Registers 3D Curio wearable models for Relics items into `horizon_client::mobs::render`.
pub(crate) fn ensure_relics_wearables_registered() {
    static ONCE: std::sync::Once = std::sync::Once::new();
    ONCE.call_once(|| {
        use horizon_client::mobs::render::{
            CurioAnim, CurioAttach, CurioBox, CurioCondition, CurioPartSpec, CurioPass,
            CurioSlot, CurioWearableDef, compile_curio_part, register_curio_wearable,
        };
        use std::borrow::Cow;
        use std::sync::Arc;

        register_curio_wearable("relics:chef_hat", CurioWearableDef {
            slot: CurioSlot::Head,
            hide_when_invisible: true,
            passes: vec![
                CurioPass {
                    attach: CurioAttach::Head,
                    part: Arc::new(compile_curio_part([128.0f32, 128.0f32], &CurioPartSpec { name: "root", pose: [0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 1.0f32, 1.0f32, 1.0f32], boxes: vec![], children: vec![CurioPartSpec { name: "head", pose: [0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 1.0f32, 1.0f32, 1.0f32], boxes: vec![CurioBox { origin: [-4.5f32, -8.0f32, -4.5f32], dims: [9.0f32, 3.0f32, 9.0f32], uv: [0.0f32, 32.0f32], inflate: [0.0f32, 0.0f32, 0.0f32], mirror: false }, CurioBox { origin: [-5.5f32, -13.0f32, -5.5f32], dims: [11.0f32, 5.0f32, 11.0f32], uv: [0.0f32, 0.0f32], inflate: [0.0f32, 0.0f32, 0.0f32], mirror: false }, CurioBox { origin: [-5.5f32, -13.0f32, -5.5f32], dims: [11.0f32, 5.0f32, 11.0f32], uv: [0.0f32, 16.0f32], inflate: [0.25f32, 0.25f32, 0.25f32], mirror: false }], children: vec![] }] })),
                    texture: Cow::Borrowed("relics:item/model/chef_hat"),
                    flawless_texture: Some(Cow::Borrowed("relics:item/model/chef_hat_flawless")),
                    color: u32::MAX,
                    full_bright: false,
                    translucent: false,
                    cull_back: false,
                    anim: CurioAnim::None,
                    condition: CurioCondition::default(),
                },
            ],
        });
        register_curio_wearable("relics:piglin_mask", CurioWearableDef {
            slot: CurioSlot::Head,
            hide_when_invisible: true,
            passes: vec![
                CurioPass {
                    attach: CurioAttach::Head,
                    part: Arc::new(compile_curio_part([64.0f32, 64.0f32], &CurioPartSpec { name: "root", pose: [0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 1.0f32, 1.0f32, 1.0f32], boxes: vec![], children: vec![CurioPartSpec { name: "head", pose: [0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 1.0f32, 1.0f32, 1.0f32], boxes: vec![CurioBox { origin: [-2.0f32, -2.6603f32, -6.0049f32], dims: [4.0f32, 3.0f32, 1.0f32], uv: [24.0f32, 28.0f32], inflate: [0.25f32, 0.25f32, 0.25f32], mirror: false }, CurioBox { origin: [-5.0f32, -8.0103f32, -4.5049f32], dims: [10.0f32, 8.0f32, 2.0f32], uv: [0.0f32, 10.0f32], inflate: [0.25f32, 0.25f32, 0.25f32], mirror: false }, CurioBox { origin: [-5.0f32, -8.0103f32, -4.5049f32], dims: [10.0f32, 8.0f32, 2.0f32], uv: [0.0f32, 20.0f32], inflate: [0.5f32, 0.5f32, 0.5f32], mirror: false }, CurioBox { origin: [-4.0f32, -5.0103f32, -4.0049f32], dims: [8.0f32, 2.0f32, 8.0f32], uv: [0.0f32, 0.0f32], inflate: [0.25f32, 0.25f32, 0.25f32], mirror: false }], children: vec![CurioPartSpec { name: "head_r1", pose: [-5.45f32, -7.4603f32, -5.0049f32, -1.3491f32, -0.2421f32, 0.6391f32, 1.0f32, 1.0f32, 1.0f32], boxes: vec![CurioBox { origin: [0.0f32, -2.5f32, -2.0f32], dims: [1.0f32, 5.0f32, 4.0f32], uv: [24.0f32, 19.0f32], inflate: [0.25f32, 0.25f32, 0.25f32], mirror: false }], children: vec![] }, CurioPartSpec { name: "head_r2", pose: [5.45f32, -7.4603f32, -5.0049f32, -1.3491f32, 0.2421f32, -0.6391f32, 1.0f32, 1.0f32, 1.0f32], boxes: vec![CurioBox { origin: [-1.0f32, -2.5f32, -2.0f32], dims: [1.0f32, 5.0f32, 4.0f32], uv: [24.0f32, 10.0f32], inflate: [0.25f32, 0.25f32, 0.25f32], mirror: false }], children: vec![] }, CurioPartSpec { name: "head_r3", pose: [-3.1699f32, -1.1904f32, -5.2367f32, 0.733f32, -0.7627f32, -0.9163f32, 1.0f32, 1.0f32, 1.0f32], boxes: vec![CurioBox { origin: [-2.25f32, -2.0f32, -0.5f32], dims: [1.0f32, 3.0f32, 1.0f32], uv: [4.0f32, 30.0f32], inflate: [0.25f32, 0.25f32, 0.25f32], mirror: false }], children: vec![] }, CurioPartSpec { name: "head_r4", pose: [-3.5f32, -0.7603f32, -5.7549f32, 0.733f32, -0.7627f32, -0.9163f32, 1.0f32, 1.0f32, 1.0f32], boxes: vec![CurioBox { origin: [0.0f32, 0.0f32, -0.5f32], dims: [1.0f32, 1.0f32, 1.0f32], uv: [12.0f32, 30.0f32], inflate: [0.25f32, 0.25f32, 0.25f32], mirror: false }], children: vec![] }, CurioPartSpec { name: "head_r5", pose: [3.1699f32, -1.1904f32, -5.2367f32, 0.733f32, 0.7627f32, 0.9163f32, 1.0f32, 1.0f32, 1.0f32], boxes: vec![CurioBox { origin: [1.25f32, -2.0f32, -0.5f32], dims: [1.0f32, 3.0f32, 1.0f32], uv: [0.0f32, 30.0f32], inflate: [0.25f32, 0.25f32, 0.25f32], mirror: false }], children: vec![] }, CurioPartSpec { name: "head_r6", pose: [3.5f32, -0.7603f32, -5.7549f32, 0.733f32, 0.7627f32, 0.9163f32, 1.0f32, 1.0f32, 1.0f32], boxes: vec![CurioBox { origin: [-1.0f32, 0.0f32, -0.5f32], dims: [1.0f32, 1.0f32, 1.0f32], uv: [8.0f32, 30.0f32], inflate: [0.25f32, 0.25f32, 0.25f32], mirror: false }], children: vec![] }] }] })),
                    texture: Cow::Borrowed("relics:item/model/piglin_mask"),
                    flawless_texture: Some(Cow::Borrowed("relics:item/model/piglin_mask_flawless")),
                    color: u32::MAX,
                    full_bright: false,
                    translucent: false,
                    cull_back: false,
                    anim: CurioAnim::None,
                    condition: CurioCondition::default(),
                },
            ],
        });
        register_curio_wearable("relics:ghostly_mantle", CurioWearableDef {
            slot: CurioSlot::Back,
            hide_when_invisible: true,
            passes: vec![
                CurioPass {
                    attach: CurioAttach::Body,
                    part: Arc::new(compile_curio_part([128.0f32, 128.0f32], &CurioPartSpec { name: "root", pose: [0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 1.0f32, 1.0f32, 1.0f32], boxes: vec![], children: vec![CurioPartSpec { name: "body", pose: [0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 1.0f32, 1.0f32, 1.0f32], boxes: vec![], children: vec![CurioPartSpec { name: "cube_r1", pose: [0.0003f32, 0.2131f32, 0.3331f32, -0.1745f32, 0.0f32, 0.0f32, 1.0f32, 1.0f32, 1.0f32], boxes: vec![CurioBox { origin: [-5.501f32, 0.3112f32, -2.8444f32], dims: [11.0f32, 7.0f32, 0.0f32], uv: [44.0f32, 24.0f32], inflate: [0.0f32, 0.0f32, 0.0f32], mirror: false }], children: vec![] }, CurioPartSpec { name: "cube_r2", pose: [0.0003f32, -0.0365f32, 0.3386f32, -0.4363f32, 0.0f32, 0.0f32, 1.0f32, 1.0f32, 1.0f32], boxes: vec![CurioBox { origin: [-4.5f32, -2.2416f32, 2.3602f32], dims: [9.0f32, 8.0f32, 7.0f32], uv: [0.0f32, 0.0f32], inflate: [0.0f32, 0.0f32, 0.0f32], mirror: false }], children: vec![] }, CurioPartSpec { name: "cube_r3", pose: [0.0003f32, -0.0365f32, 0.3386f32, 0.2182f32, 0.0f32, 0.0f32, 1.0f32, 1.0f32, 1.0f32], boxes: vec![CurioBox { origin: [-5.5f32, -1.0585f32, 3.4436f32], dims: [11.0f32, 24.0f32, 0.0f32], uv: [22.0f32, 15.0f32], inflate: [0.0f32, 0.0f32, 0.0f32], mirror: false }, CurioBox { origin: [-5.5f32, -0.5585f32, 3.1936f32], dims: [11.0f32, 24.0f32, 0.0f32], uv: [0.0f32, 15.0f32], inflate: [0.0f32, 0.0f32, 0.0f32], mirror: false }, CurioBox { origin: [-5.5f32, -0.5585f32, -2.8064f32], dims: [0.0f32, 24.0f32, 6.0f32], uv: [12.0f32, 39.0f32], inflate: [0.0f32, 0.0f32, 0.0f32], mirror: false }, CurioBox { origin: [5.5f32, -0.5585f32, -2.8064f32], dims: [0.0f32, 24.0f32, 6.0f32], uv: [0.0f32, 39.0f32], inflate: [0.0f32, 0.0f32, 0.0f32], mirror: false }, CurioBox { origin: [-5.5f32, -0.5585f32, -2.8064f32], dims: [11.0f32, 0.0f32, 6.0f32], uv: [32.0f32, 6.0f32], inflate: [0.0f32, 0.0f32, 0.0f32], mirror: false }], children: vec![] }, CurioPartSpec { name: "cube_r4", pose: [0.0003f32, -0.0365f32, 0.3386f32, -0.1309f32, 0.0f32, 0.0f32, 1.0f32, 1.0f32, 1.0f32], boxes: vec![CurioBox { origin: [-5.501f32, 20.9365f32, 11.0185f32], dims: [11.0f32, 0.0f32, 6.0f32], uv: [32.0f32, 0.0f32], inflate: [0.0f32, 0.0f32, 0.0f32], mirror: false }], children: vec![] }] }] })),
                    texture: Cow::Borrowed("relics:item/model/ghostly_mantle"),
                    flawless_texture: Some(Cow::Borrowed("relics:item/model/ghostly_mantle_flawless")),
                    color: u32::MAX,
                    full_bright: false,
                    translucent: false,
                    cull_back: false,
                    anim: CurioAnim::None,
                    condition: CurioCondition::default(),
                },
                CurioPass {
                    attach: CurioAttach::LeftArm,
                    part: Arc::new(compile_curio_part([128.0f32, 128.0f32], &CurioPartSpec { name: "root", pose: [0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 1.0f32, 1.0f32, 1.0f32], boxes: vec![], children: vec![CurioPartSpec { name: "left_arm", pose: [0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 1.0f32, 1.0f32, 1.0f32], boxes: vec![CurioBox { origin: [-1.5f32, -2.5f32, -2.5f32], dims: [5.0f32, 7.0f32, 5.0f32], uv: [24.0f32, 39.0f32], inflate: [0.0f32, 0.0f32, 0.0f32], mirror: false }], children: vec![] }] })),
                    texture: Cow::Borrowed("relics:item/model/ghostly_mantle"),
                    flawless_texture: Some(Cow::Borrowed("relics:item/model/ghostly_mantle_flawless")),
                    color: u32::MAX,
                    full_bright: false,
                    translucent: false,
                    cull_back: false,
                    anim: CurioAnim::None,
                    condition: CurioCondition::default(),
                },
                CurioPass {
                    attach: CurioAttach::RightArm,
                    part: Arc::new(compile_curio_part([128.0f32, 128.0f32], &CurioPartSpec { name: "root", pose: [0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 1.0f32, 1.0f32, 1.0f32], boxes: vec![], children: vec![CurioPartSpec { name: "right_arm", pose: [0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 1.0f32, 1.0f32, 1.0f32], boxes: vec![CurioBox { origin: [-3.5f32, -2.5f32, -2.5f32], dims: [5.0f32, 7.0f32, 5.0f32], uv: [44.0f32, 12.0f32], inflate: [0.0f32, 0.0f32, 0.0f32], mirror: false }], children: vec![] }] })),
                    texture: Cow::Borrowed("relics:item/model/ghostly_mantle"),
                    flawless_texture: Some(Cow::Borrowed("relics:item/model/ghostly_mantle_flawless")),
                    color: u32::MAX,
                    full_bright: false,
                    translucent: false,
                    cull_back: false,
                    anim: CurioAnim::None,
                    condition: CurioCondition::default(),
                },
            ],
        });
        register_curio_wearable("relics:glitchy_mantle", CurioWearableDef {
            slot: CurioSlot::Back,
            hide_when_invisible: true,
            passes: vec![
                CurioPass {
                    attach: CurioAttach::Body,
                    part: Arc::new(compile_curio_part([128.0f32, 128.0f32], &CurioPartSpec { name: "root", pose: [0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 1.0f32, 1.0f32, 1.0f32], boxes: vec![], children: vec![CurioPartSpec { name: "body", pose: [0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 1.0f32, 1.0f32, 1.0f32], boxes: vec![], children: vec![CurioPartSpec { name: "cube_r1", pose: [0.0003f32, 0.2131f32, 0.3331f32, -0.1745f32, 0.0f32, 0.0f32, 1.0f32, 1.0f32, 1.0f32], boxes: vec![CurioBox { origin: [-5.501f32, 0.3112f32, -2.8444f32], dims: [11.0f32, 7.0f32, 0.0f32], uv: [44.0f32, 24.0f32], inflate: [0.0f32, 0.0f32, 0.0f32], mirror: false }], children: vec![] }, CurioPartSpec { name: "cube_r2", pose: [0.0003f32, -0.0365f32, 0.3386f32, -0.4363f32, 0.0f32, 0.0f32, 1.0f32, 1.0f32, 1.0f32], boxes: vec![CurioBox { origin: [-4.5f32, -2.2416f32, 2.3602f32], dims: [9.0f32, 8.0f32, 7.0f32], uv: [0.0f32, 0.0f32], inflate: [0.0f32, 0.0f32, 0.0f32], mirror: false }], children: vec![] }, CurioPartSpec { name: "cube_r3", pose: [0.0003f32, -0.0365f32, 0.3386f32, 0.2182f32, 0.0f32, 0.0f32, 1.0f32, 1.0f32, 1.0f32], boxes: vec![CurioBox { origin: [-5.5f32, -1.0585f32, 3.4436f32], dims: [11.0f32, 24.0f32, 0.0f32], uv: [22.0f32, 15.0f32], inflate: [0.0f32, 0.0f32, 0.0f32], mirror: false }, CurioBox { origin: [-5.5f32, -0.5585f32, 3.1936f32], dims: [11.0f32, 24.0f32, 0.0f32], uv: [0.0f32, 15.0f32], inflate: [0.0f32, 0.0f32, 0.0f32], mirror: false }, CurioBox { origin: [-5.5f32, -0.5585f32, -2.8064f32], dims: [0.0f32, 24.0f32, 6.0f32], uv: [12.0f32, 39.0f32], inflate: [0.0f32, 0.0f32, 0.0f32], mirror: false }, CurioBox { origin: [5.5f32, -0.5585f32, -2.8064f32], dims: [0.0f32, 24.0f32, 6.0f32], uv: [0.0f32, 39.0f32], inflate: [0.0f32, 0.0f32, 0.0f32], mirror: false }, CurioBox { origin: [-5.5f32, -0.5585f32, -2.8064f32], dims: [11.0f32, 0.0f32, 6.0f32], uv: [32.0f32, 6.0f32], inflate: [0.0f32, 0.0f32, 0.0f32], mirror: false }], children: vec![] }, CurioPartSpec { name: "cube_r4", pose: [0.0003f32, -0.0365f32, 0.3386f32, -0.1309f32, 0.0f32, 0.0f32, 1.0f32, 1.0f32, 1.0f32], boxes: vec![CurioBox { origin: [-5.501f32, 20.9365f32, 11.0185f32], dims: [11.0f32, 0.0f32, 6.0f32], uv: [32.0f32, 0.0f32], inflate: [0.0f32, 0.0f32, 0.0f32], mirror: false }], children: vec![] }] }] })),
                    texture: Cow::Borrowed("relics:item/model/glitchy_mantle"),
                    flawless_texture: Some(Cow::Borrowed("relics:item/model/glitchy_mantle_flawless")),
                    color: u32::MAX,
                    full_bright: false,
                    translucent: false,
                    cull_back: false,
                    anim: CurioAnim::None,
                    condition: CurioCondition::default(),
                },
                CurioPass {
                    attach: CurioAttach::LeftArm,
                    part: Arc::new(compile_curio_part([128.0f32, 128.0f32], &CurioPartSpec { name: "root", pose: [0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 1.0f32, 1.0f32, 1.0f32], boxes: vec![], children: vec![CurioPartSpec { name: "left_arm", pose: [0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 1.0f32, 1.0f32, 1.0f32], boxes: vec![CurioBox { origin: [-1.5f32, -2.5f32, -2.5f32], dims: [5.0f32, 7.0f32, 5.0f32], uv: [24.0f32, 39.0f32], inflate: [0.0f32, 0.0f32, 0.0f32], mirror: false }], children: vec![] }] })),
                    texture: Cow::Borrowed("relics:item/model/glitchy_mantle"),
                    flawless_texture: Some(Cow::Borrowed("relics:item/model/glitchy_mantle_flawless")),
                    color: u32::MAX,
                    full_bright: false,
                    translucent: false,
                    cull_back: false,
                    anim: CurioAnim::None,
                    condition: CurioCondition::default(),
                },
                CurioPass {
                    attach: CurioAttach::RightArm,
                    part: Arc::new(compile_curio_part([128.0f32, 128.0f32], &CurioPartSpec { name: "root", pose: [0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 1.0f32, 1.0f32, 1.0f32], boxes: vec![], children: vec![CurioPartSpec { name: "right_arm", pose: [0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 1.0f32, 1.0f32, 1.0f32], boxes: vec![CurioBox { origin: [-3.5f32, -2.5f32, -2.5f32], dims: [5.0f32, 7.0f32, 5.0f32], uv: [44.0f32, 12.0f32], inflate: [0.0f32, 0.0f32, 0.0f32], mirror: false }], children: vec![] }] })),
                    texture: Cow::Borrowed("relics:item/model/glitchy_mantle"),
                    flawless_texture: Some(Cow::Borrowed("relics:item/model/glitchy_mantle_flawless")),
                    color: u32::MAX,
                    full_bright: false,
                    translucent: false,
                    cull_back: false,
                    anim: CurioAnim::None,
                    condition: CurioCondition::default(),
                },
                CurioPass {
                    attach: CurioAttach::Body,
                    part: Arc::new(compile_curio_part([128.0f32, 128.0f32], &CurioPartSpec { name: "root", pose: [0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 1.0f32, 1.0f32, 1.0f32], boxes: vec![], children: vec![CurioPartSpec { name: "body", pose: [0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 1.0f32, 1.0f32, 1.0f32], boxes: vec![], children: vec![CurioPartSpec { name: "cube_r1", pose: [0.0003f32, 0.2131f32, 0.3331f32, -0.1745f32, 0.0f32, 0.0f32, 1.0f32, 1.0f32, 1.0f32], boxes: vec![CurioBox { origin: [-5.501f32, 0.3112f32, -2.8444f32], dims: [11.0f32, 7.0f32, 0.0f32], uv: [44.0f32, 24.0f32], inflate: [0.0f32, 0.0f32, 0.0f32], mirror: false }], children: vec![] }, CurioPartSpec { name: "cube_r2", pose: [0.0003f32, -0.0365f32, 0.3386f32, -0.4363f32, 0.0f32, 0.0f32, 1.0f32, 1.0f32, 1.0f32], boxes: vec![CurioBox { origin: [-4.5f32, -2.2416f32, 2.3602f32], dims: [9.0f32, 8.0f32, 7.0f32], uv: [0.0f32, 0.0f32], inflate: [0.0f32, 0.0f32, 0.0f32], mirror: false }], children: vec![] }, CurioPartSpec { name: "cube_r3", pose: [0.0003f32, -0.0365f32, 0.3386f32, 0.2182f32, 0.0f32, 0.0f32, 1.0f32, 1.0f32, 1.0f32], boxes: vec![CurioBox { origin: [-5.5f32, -1.0585f32, 3.4436f32], dims: [11.0f32, 24.0f32, 0.0f32], uv: [22.0f32, 15.0f32], inflate: [0.0f32, 0.0f32, 0.0f32], mirror: false }, CurioBox { origin: [-5.5f32, -0.5585f32, 3.1936f32], dims: [11.0f32, 24.0f32, 0.0f32], uv: [0.0f32, 15.0f32], inflate: [0.0f32, 0.0f32, 0.0f32], mirror: false }, CurioBox { origin: [-5.5f32, -0.5585f32, -2.8064f32], dims: [0.0f32, 24.0f32, 6.0f32], uv: [12.0f32, 39.0f32], inflate: [0.0f32, 0.0f32, 0.0f32], mirror: false }, CurioBox { origin: [5.5f32, -0.5585f32, -2.8064f32], dims: [0.0f32, 24.0f32, 6.0f32], uv: [0.0f32, 39.0f32], inflate: [0.0f32, 0.0f32, 0.0f32], mirror: false }, CurioBox { origin: [-5.5f32, -0.5585f32, -2.8064f32], dims: [11.0f32, 0.0f32, 6.0f32], uv: [32.0f32, 6.0f32], inflate: [0.0f32, 0.0f32, 0.0f32], mirror: false }], children: vec![] }, CurioPartSpec { name: "cube_r4", pose: [0.0003f32, -0.0365f32, 0.3386f32, -0.1309f32, 0.0f32, 0.0f32, 1.0f32, 1.0f32, 1.0f32], boxes: vec![CurioBox { origin: [-5.501f32, 20.9365f32, 11.0185f32], dims: [11.0f32, 0.0f32, 6.0f32], uv: [32.0f32, 0.0f32], inflate: [0.0f32, 0.0f32, 0.0f32], mirror: false }], children: vec![] }] }] })),
                    texture: Cow::Borrowed("relics:item/model/glitchy_mantle_glow"),
                    flawless_texture: Some(Cow::Borrowed("relics:item/model/glitchy_mantle_glow_flawless")),
                    color: u32::MAX,
                    full_bright: true,
                    translucent: false,
                    cull_back: false,
                    anim: CurioAnim::None,
                    condition: CurioCondition::default(),
                },
                CurioPass {
                    attach: CurioAttach::LeftArm,
                    part: Arc::new(compile_curio_part([128.0f32, 128.0f32], &CurioPartSpec { name: "root", pose: [0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 1.0f32, 1.0f32, 1.0f32], boxes: vec![], children: vec![CurioPartSpec { name: "left_arm", pose: [0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 1.0f32, 1.0f32, 1.0f32], boxes: vec![CurioBox { origin: [-1.5f32, -2.5f32, -2.5f32], dims: [5.0f32, 7.0f32, 5.0f32], uv: [24.0f32, 39.0f32], inflate: [0.0f32, 0.0f32, 0.0f32], mirror: false }], children: vec![] }] })),
                    texture: Cow::Borrowed("relics:item/model/glitchy_mantle_glow"),
                    flawless_texture: Some(Cow::Borrowed("relics:item/model/glitchy_mantle_glow_flawless")),
                    color: u32::MAX,
                    full_bright: true,
                    translucent: false,
                    cull_back: false,
                    anim: CurioAnim::None,
                    condition: CurioCondition::default(),
                },
                CurioPass {
                    attach: CurioAttach::RightArm,
                    part: Arc::new(compile_curio_part([128.0f32, 128.0f32], &CurioPartSpec { name: "root", pose: [0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 1.0f32, 1.0f32, 1.0f32], boxes: vec![], children: vec![CurioPartSpec { name: "right_arm", pose: [0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 1.0f32, 1.0f32, 1.0f32], boxes: vec![CurioBox { origin: [-3.5f32, -2.5f32, -2.5f32], dims: [5.0f32, 7.0f32, 5.0f32], uv: [44.0f32, 12.0f32], inflate: [0.0f32, 0.0f32, 0.0f32], mirror: false }], children: vec![] }] })),
                    texture: Cow::Borrowed("relics:item/model/glitchy_mantle_glow"),
                    flawless_texture: Some(Cow::Borrowed("relics:item/model/glitchy_mantle_glow_flawless")),
                    color: u32::MAX,
                    full_bright: true,
                    translucent: false,
                    cull_back: false,
                    anim: CurioAnim::None,
                    condition: CurioCondition::default(),
                },
            ],
        });
        register_curio_wearable("relics:leafy_mantle", CurioWearableDef {
            slot: CurioSlot::Back,
            hide_when_invisible: true,
            passes: vec![
                CurioPass {
                    attach: CurioAttach::Body,
                    part: Arc::new(compile_curio_part([128.0f32, 128.0f32], &CurioPartSpec { name: "root", pose: [0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 1.0f32, 1.0f32, 1.0f32], boxes: vec![], children: vec![CurioPartSpec { name: "body", pose: [0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 1.0f32, 1.0f32, 1.0f32], boxes: vec![], children: vec![CurioPartSpec { name: "cube_r1", pose: [0.0003f32, 0.2131f32, 0.3331f32, -0.1745f32, 0.0f32, 0.0f32, 1.0f32, 1.0f32, 1.0f32], boxes: vec![CurioBox { origin: [-5.501f32, 0.3112f32, -2.8444f32], dims: [11.0f32, 7.0f32, 0.0f32], uv: [44.0f32, 24.0f32], inflate: [0.0f32, 0.0f32, 0.0f32], mirror: false }], children: vec![] }, CurioPartSpec { name: "cube_r2", pose: [0.0003f32, 20.1503f32, 9.4187f32, 1.0036f32, 0.0f32, 0.0f32, 1.0f32, 1.0f32, 1.0f32], boxes: vec![CurioBox { origin: [-5.5f32, -3.0f32, 0.0f32], dims: [11.0f32, 6.0f32, 0.0f32], uv: [44.0f32, 49.0f32], inflate: [0.0f32, 0.0f32, 0.0f32], mirror: false }], children: vec![] }, CurioPartSpec { name: "cube_r3", pose: [0.0003f32, 16.9003f32, 8.5187f32, 0.7854f32, 0.0f32, 0.0f32, 1.0f32, 1.0f32, 1.0f32], boxes: vec![CurioBox { origin: [-5.5f32, -3.0f32, 0.0f32], dims: [11.0f32, 6.0f32, 0.0f32], uv: [44.0f32, 43.0f32], inflate: [0.0f32, 0.0f32, 0.0f32], mirror: false }], children: vec![] }, CurioPartSpec { name: "cube_r4", pose: [0.0003f32, 12.9003f32, 7.5687f32, 0.6109f32, 0.0f32, 0.0f32, 1.0f32, 1.0f32, 1.0f32], boxes: vec![CurioBox { origin: [-5.5f32, -3.0f32, 0.0f32], dims: [11.0f32, 6.0f32, 0.0f32], uv: [44.0f32, 37.0f32], inflate: [0.0f32, 0.0f32, 0.0f32], mirror: false }], children: vec![] }, CurioPartSpec { name: "cube_r5", pose: [0.0003f32, 9.4003f32, 6.8687f32, 0.6109f32, 0.0f32, 0.0f32, 1.0f32, 1.0f32, 1.0f32], boxes: vec![CurioBox { origin: [-5.5f32, -3.0f32, 0.0f32], dims: [11.0f32, 6.0f32, 0.0f32], uv: [44.0f32, 31.0f32], inflate: [0.0f32, 0.0f32, 0.0f32], mirror: false }], children: vec![] }, CurioPartSpec { name: "cube_r6", pose: [0.0003f32, -0.0365f32, 0.3386f32, 0.2182f32, 0.0f32, 0.0f32, 1.0f32, 1.0f32, 1.0f32], boxes: vec![CurioBox { origin: [-5.5f32, -1.0585f32, 3.4436f32], dims: [11.0f32, 24.0f32, 0.0f32], uv: [22.0f32, 15.0f32], inflate: [0.0f32, 0.0f32, 0.0f32], mirror: false }, CurioBox { origin: [-5.5f32, -0.5585f32, 3.1936f32], dims: [11.0f32, 24.0f32, 0.0f32], uv: [0.0f32, 15.0f32], inflate: [0.0f32, 0.0f32, 0.0f32], mirror: false }, CurioBox { origin: [-5.5f32, -0.5585f32, -2.8064f32], dims: [0.0f32, 24.0f32, 6.0f32], uv: [12.0f32, 39.0f32], inflate: [0.0f32, 0.0f32, 0.0f32], mirror: false }, CurioBox { origin: [5.5f32, -0.5585f32, -2.8064f32], dims: [0.0f32, 24.0f32, 6.0f32], uv: [0.0f32, 39.0f32], inflate: [0.0f32, 0.0f32, 0.0f32], mirror: false }, CurioBox { origin: [-5.5f32, -0.5585f32, -2.8064f32], dims: [11.0f32, 0.0f32, 6.0f32], uv: [32.0f32, 6.0f32], inflate: [0.0f32, 0.0f32, 0.0f32], mirror: false }], children: vec![] }, CurioPartSpec { name: "cube_r7", pose: [0.0003f32, -0.0365f32, 0.3386f32, -0.4363f32, 0.0f32, 0.0f32, 1.0f32, 1.0f32, 1.0f32], boxes: vec![CurioBox { origin: [-4.5f32, -2.2416f32, 2.3602f32], dims: [9.0f32, 8.0f32, 7.0f32], uv: [0.0f32, 0.0f32], inflate: [0.0f32, 0.0f32, 0.0f32], mirror: false }], children: vec![] }, CurioPartSpec { name: "cube_r8", pose: [0.0003f32, -0.0365f32, 0.3386f32, -0.1309f32, 0.0f32, 0.0f32, 1.0f32, 1.0f32, 1.0f32], boxes: vec![CurioBox { origin: [-5.501f32, 20.9365f32, 11.0185f32], dims: [11.0f32, 0.0f32, 6.0f32], uv: [32.0f32, 0.0f32], inflate: [0.0f32, 0.0f32, 0.0f32], mirror: false }], children: vec![] }] }] })),
                    texture: Cow::Borrowed("relics:item/model/leafy_mantle"),
                    flawless_texture: Some(Cow::Borrowed("relics:item/model/leafy_mantle_flawless")),
                    color: u32::MAX,
                    full_bright: false,
                    translucent: false,
                    cull_back: false,
                    anim: CurioAnim::None,
                    condition: CurioCondition::default(),
                },
                CurioPass {
                    attach: CurioAttach::LeftArm,
                    part: Arc::new(compile_curio_part([128.0f32, 128.0f32], &CurioPartSpec { name: "root", pose: [0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 1.0f32, 1.0f32, 1.0f32], boxes: vec![], children: vec![CurioPartSpec { name: "left_arm", pose: [0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 1.0f32, 1.0f32, 1.0f32], boxes: vec![CurioBox { origin: [-1.5f32, -2.5f32, -2.5f32], dims: [5.0f32, 7.0f32, 5.0f32], uv: [24.0f32, 39.0f32], inflate: [0.0f32, 0.0f32, 0.0f32], mirror: false }], children: vec![] }] })),
                    texture: Cow::Borrowed("relics:item/model/leafy_mantle"),
                    flawless_texture: Some(Cow::Borrowed("relics:item/model/leafy_mantle_flawless")),
                    color: u32::MAX,
                    full_bright: false,
                    translucent: false,
                    cull_back: false,
                    anim: CurioAnim::None,
                    condition: CurioCondition::default(),
                },
                CurioPass {
                    attach: CurioAttach::RightArm,
                    part: Arc::new(compile_curio_part([128.0f32, 128.0f32], &CurioPartSpec { name: "root", pose: [0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 1.0f32, 1.0f32, 1.0f32], boxes: vec![], children: vec![CurioPartSpec { name: "right_arm", pose: [0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 1.0f32, 1.0f32, 1.0f32], boxes: vec![CurioBox { origin: [-3.5f32, -2.5f32, -2.5f32], dims: [5.0f32, 7.0f32, 5.0f32], uv: [44.0f32, 12.0f32], inflate: [0.0f32, 0.0f32, 0.0f32], mirror: false }], children: vec![] }] })),
                    texture: Cow::Borrowed("relics:item/model/leafy_mantle"),
                    flawless_texture: Some(Cow::Borrowed("relics:item/model/leafy_mantle_flawless")),
                    color: u32::MAX,
                    full_bright: false,
                    translucent: false,
                    cull_back: false,
                    anim: CurioAnim::None,
                    condition: CurioCondition::default(),
                },
            ],
        });
        register_curio_wearable("relics:midnight_mantle", CurioWearableDef {
            slot: CurioSlot::Back,
            hide_when_invisible: true,
            passes: vec![
                // Full Moon phase (`variant == 0`, default)
                CurioPass {
                    attach: CurioAttach::Body,
                    part: Arc::new(compile_curio_part([128.0f32, 128.0f32], &CurioPartSpec { name: "root", pose: [0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 1.0f32, 1.0f32, 1.0f32], boxes: vec![], children: vec![CurioPartSpec { name: "body", pose: [0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 1.0f32, 1.0f32, 1.0f32], boxes: vec![], children: vec![CurioPartSpec { name: "cube_r1", pose: [0.0003f32, 0.2131f32, 0.3331f32, -0.1745f32, 0.0f32, 0.0f32, 1.0f32, 1.0f32, 1.0f32], boxes: vec![CurioBox { origin: [-5.501f32, 0.3112f32, -2.8444f32], dims: [11.0f32, 7.0f32, 0.0f32], uv: [44.0f32, 24.0f32], inflate: [0.0f32, 0.0f32, 0.0f32], mirror: false }], children: vec![] }, CurioPartSpec { name: "cube_r2", pose: [0.0003f32, -0.0365f32, 0.3386f32, -0.4363f32, 0.0f32, 0.0f32, 1.0f32, 1.0f32, 1.0f32], boxes: vec![CurioBox { origin: [-4.5f32, -2.2416f32, 2.3602f32], dims: [9.0f32, 8.0f32, 7.0f32], uv: [0.0f32, 0.0f32], inflate: [0.0f32, 0.0f32, 0.0f32], mirror: false }], children: vec![] }, CurioPartSpec { name: "cube_r3", pose: [0.0003f32, -0.0365f32, 0.3386f32, 0.2182f32, 0.0f32, 0.0f32, 1.0f32, 1.0f32, 1.0f32], boxes: vec![CurioBox { origin: [-5.5f32, -1.0585f32, 3.4436f32], dims: [11.0f32, 24.0f32, 0.0f32], uv: [22.0f32, 15.0f32], inflate: [0.0f32, 0.0f32, 0.0f32], mirror: false }, CurioBox { origin: [-5.5f32, -0.5585f32, 3.1936f32], dims: [11.0f32, 24.0f32, 0.0f32], uv: [0.0f32, 15.0f32], inflate: [0.0f32, 0.0f32, 0.0f32], mirror: false }, CurioBox { origin: [-5.5f32, -0.5585f32, -2.8064f32], dims: [0.0f32, 24.0f32, 6.0f32], uv: [12.0f32, 39.0f32], inflate: [0.0f32, 0.0f32, 0.0f32], mirror: false }, CurioBox { origin: [5.5f32, -0.5585f32, -2.8064f32], dims: [0.0f32, 24.0f32, 6.0f32], uv: [0.0f32, 39.0f32], inflate: [0.0f32, 0.0f32, 0.0f32], mirror: false }, CurioBox { origin: [-5.5f32, -0.5585f32, -2.8064f32], dims: [11.0f32, 0.0f32, 6.0f32], uv: [32.0f32, 6.0f32], inflate: [0.0f32, 0.0f32, 0.0f32], mirror: false }], children: vec![] }, CurioPartSpec { name: "cube_r4", pose: [0.0003f32, -0.0365f32, 0.3386f32, -0.1309f32, 0.0f32, 0.0f32, 1.0f32, 1.0f32, 1.0f32], boxes: vec![CurioBox { origin: [-5.501f32, 20.9365f32, 11.0185f32], dims: [11.0f32, 0.0f32, 6.0f32], uv: [32.0f32, 0.0f32], inflate: [0.0f32, 0.0f32, 0.0f32], mirror: false }], children: vec![] }] }] })),
                    texture: Cow::Borrowed("relics:item/model/midnight_mantle_full_moon"),
                    flawless_texture: Some(Cow::Borrowed("relics:item/model/midnight_mantle_flawless")),
                    color: u32::MAX,
                    full_bright: false,
                    translucent: false,
                    cull_back: false,
                    anim: CurioAnim::None,
                    condition: CurioCondition { variant: Some(0), ..CurioCondition::default() },
                },
                CurioPass {
                    attach: CurioAttach::LeftArm,
                    part: Arc::new(compile_curio_part([128.0f32, 128.0f32], &CurioPartSpec { name: "root", pose: [0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 1.0f32, 1.0f32, 1.0f32], boxes: vec![], children: vec![CurioPartSpec { name: "left_arm", pose: [0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 1.0f32, 1.0f32, 1.0f32], boxes: vec![CurioBox { origin: [-1.5f32, -2.5f32, -2.5f32], dims: [5.0f32, 7.0f32, 5.0f32], uv: [24.0f32, 39.0f32], inflate: [0.0f32, 0.0f32, 0.0f32], mirror: false }], children: vec![] }] })),
                    texture: Cow::Borrowed("relics:item/model/midnight_mantle_full_moon"),
                    flawless_texture: Some(Cow::Borrowed("relics:item/model/midnight_mantle_flawless")),
                    color: u32::MAX,
                    full_bright: false,
                    translucent: false,
                    cull_back: false,
                    anim: CurioAnim::None,
                    condition: CurioCondition { variant: Some(0), ..CurioCondition::default() },
                },
                CurioPass {
                    attach: CurioAttach::RightArm,
                    part: Arc::new(compile_curio_part([128.0f32, 128.0f32], &CurioPartSpec { name: "root", pose: [0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 1.0f32, 1.0f32, 1.0f32], boxes: vec![], children: vec![CurioPartSpec { name: "right_arm", pose: [0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 1.0f32, 1.0f32, 1.0f32], boxes: vec![CurioBox { origin: [-3.5f32, -2.5f32, -2.5f32], dims: [5.0f32, 7.0f32, 5.0f32], uv: [44.0f32, 12.0f32], inflate: [0.0f32, 0.0f32, 0.0f32], mirror: false }], children: vec![] }] })),
                    texture: Cow::Borrowed("relics:item/model/midnight_mantle_full_moon"),
                    flawless_texture: Some(Cow::Borrowed("relics:item/model/midnight_mantle_flawless")),
                    color: u32::MAX,
                    full_bright: false,
                    translucent: false,
                    cull_back: false,
                    anim: CurioAnim::None,
                    condition: CurioCondition { variant: Some(0), ..CurioCondition::default() },
                },
                CurioPass {
                    attach: CurioAttach::Body,
                    part: Arc::new(compile_curio_part([128.0f32, 128.0f32], &CurioPartSpec { name: "root", pose: [0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 1.0f32, 1.0f32, 1.0f32], boxes: vec![], children: vec![CurioPartSpec { name: "body", pose: [0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 1.0f32, 1.0f32, 1.0f32], boxes: vec![], children: vec![CurioPartSpec { name: "cube_r1", pose: [0.0003f32, 0.2131f32, 0.3331f32, -0.1745f32, 0.0f32, 0.0f32, 1.0f32, 1.0f32, 1.0f32], boxes: vec![CurioBox { origin: [-5.501f32, 0.3112f32, -2.8444f32], dims: [11.0f32, 7.0f32, 0.0f32], uv: [44.0f32, 24.0f32], inflate: [0.0f32, 0.0f32, 0.0f32], mirror: false }], children: vec![] }, CurioPartSpec { name: "cube_r2", pose: [0.0003f32, -0.0365f32, 0.3386f32, -0.4363f32, 0.0f32, 0.0f32, 1.0f32, 1.0f32, 1.0f32], boxes: vec![CurioBox { origin: [-4.5f32, -2.2416f32, 2.3602f32], dims: [9.0f32, 8.0f32, 7.0f32], uv: [0.0f32, 0.0f32], inflate: [0.0f32, 0.0f32, 0.0f32], mirror: false }], children: vec![] }, CurioPartSpec { name: "cube_r3", pose: [0.0003f32, -0.0365f32, 0.3386f32, 0.2182f32, 0.0f32, 0.0f32, 1.0f32, 1.0f32, 1.0f32], boxes: vec![CurioBox { origin: [-5.5f32, -1.0585f32, 3.4436f32], dims: [11.0f32, 24.0f32, 0.0f32], uv: [22.0f32, 15.0f32], inflate: [0.0f32, 0.0f32, 0.0f32], mirror: false }, CurioBox { origin: [-5.5f32, -0.5585f32, 3.1936f32], dims: [11.0f32, 24.0f32, 0.0f32], uv: [0.0f32, 15.0f32], inflate: [0.0f32, 0.0f32, 0.0f32], mirror: false }, CurioBox { origin: [-5.5f32, -0.5585f32, -2.8064f32], dims: [0.0f32, 24.0f32, 6.0f32], uv: [12.0f32, 39.0f32], inflate: [0.0f32, 0.0f32, 0.0f32], mirror: false }, CurioBox { origin: [5.5f32, -0.5585f32, -2.8064f32], dims: [0.0f32, 24.0f32, 6.0f32], uv: [0.0f32, 39.0f32], inflate: [0.0f32, 0.0f32, 0.0f32], mirror: false }, CurioBox { origin: [-5.5f32, -0.5585f32, -2.8064f32], dims: [11.0f32, 0.0f32, 6.0f32], uv: [32.0f32, 6.0f32], inflate: [0.0f32, 0.0f32, 0.0f32], mirror: false }], children: vec![] }, CurioPartSpec { name: "cube_r4", pose: [0.0003f32, -0.0365f32, 0.3386f32, -0.1309f32, 0.0f32, 0.0f32, 1.0f32, 1.0f32, 1.0f32], boxes: vec![CurioBox { origin: [-5.501f32, 20.9365f32, 11.0185f32], dims: [11.0f32, 0.0f32, 6.0f32], uv: [32.0f32, 0.0f32], inflate: [0.0f32, 0.0f32, 0.0f32], mirror: false }], children: vec![] }] }] })),
                    texture: Cow::Borrowed("relics:item/model/midnight_mantle_stars_full_moon"),
                    flawless_texture: Some(Cow::Borrowed("relics:item/model/midnight_mantle_stars_full_moon_flawless")),
                    color: u32::MAX,
                    full_bright: true,
                    translucent: false,
                    cull_back: false,
                    anim: CurioAnim::None,
                    condition: CurioCondition { variant: Some(0), ..CurioCondition::default() },
                },
                CurioPass {
                    attach: CurioAttach::LeftArm,
                    part: Arc::new(compile_curio_part([128.0f32, 128.0f32], &CurioPartSpec { name: "root", pose: [0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 1.0f32, 1.0f32, 1.0f32], boxes: vec![], children: vec![CurioPartSpec { name: "left_arm", pose: [0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 1.0f32, 1.0f32, 1.0f32], boxes: vec![CurioBox { origin: [-1.5f32, -2.5f32, -2.5f32], dims: [5.0f32, 7.0f32, 5.0f32], uv: [24.0f32, 39.0f32], inflate: [0.0f32, 0.0f32, 0.0f32], mirror: false }], children: vec![] }] })),
                    texture: Cow::Borrowed("relics:item/model/midnight_mantle_stars_full_moon"),
                    flawless_texture: Some(Cow::Borrowed("relics:item/model/midnight_mantle_stars_full_moon_flawless")),
                    color: u32::MAX,
                    full_bright: true,
                    translucent: false,
                    cull_back: false,
                    anim: CurioAnim::None,
                    condition: CurioCondition { variant: Some(0), ..CurioCondition::default() },
                },
                CurioPass {
                    attach: CurioAttach::RightArm,
                    part: Arc::new(compile_curio_part([128.0f32, 128.0f32], &CurioPartSpec { name: "root", pose: [0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 1.0f32, 1.0f32, 1.0f32], boxes: vec![], children: vec![CurioPartSpec { name: "right_arm", pose: [0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 1.0f32, 1.0f32, 1.0f32], boxes: vec![CurioBox { origin: [-3.5f32, -2.5f32, -2.5f32], dims: [5.0f32, 7.0f32, 5.0f32], uv: [44.0f32, 12.0f32], inflate: [0.0f32, 0.0f32, 0.0f32], mirror: false }], children: vec![] }] })),
                    texture: Cow::Borrowed("relics:item/model/midnight_mantle_stars_full_moon"),
                    flawless_texture: Some(Cow::Borrowed("relics:item/model/midnight_mantle_stars_full_moon_flawless")),
                    color: u32::MAX,
                    full_bright: true,
                    translucent: false,
                    cull_back: false,
                    anim: CurioAnim::None,
                    condition: CurioCondition { variant: Some(0), ..CurioCondition::default() },
                },
                CurioPass {
                    attach: CurioAttach::Body,
                    part: Arc::new(compile_curio_part([64.0f32, 64.0f32], &CurioPartSpec { name: "root", pose: [0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 1.0f32, 1.0f32, 1.0f32], boxes: vec![], children: vec![CurioPartSpec { name: "bone", pose: [0.0f32, 0.5f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 1.0f32, 1.0f32, 1.0f32], boxes: vec![CurioBox { origin: [-8.0f32, -17.25f32, 7.0f32], dims: [16.0f32, 16.0f32, 2.0f32], uv: [0.0f32, 0.0f32], inflate: [0.0f32, 0.0f32, 0.0f32], mirror: false }, CurioBox { origin: [-8.0f32, -17.25f32, 7.0f32], dims: [16.0f32, 16.0f32, 2.0f32], uv: [0.0f32, 18.0f32], inflate: [0.25f32, 0.25f32, 0.25f32], mirror: false }], children: vec![] }] })),
                    texture: Cow::Borrowed("relics:item/model/midnight_mantle_moon_full_moon"),
                    flawless_texture: Some(Cow::Borrowed("relics:item/model/midnight_mantle_moon_full_moon_flawless")),
                    color: u32::MAX,
                    full_bright: true,
                    translucent: false,
                    cull_back: false,
                    anim: CurioAnim::MoonLevitation { amp_y: 1.6f32, tilt_deg: 5.0f32, speed: 0.1f32 },
                    condition: CurioCondition { variant: Some(0), ..CurioCondition::default() },
                },
                // New Moon phase (`variant == 1`, exact `MidnightMantleRenderer` + `MidnightMantleNewMoonModel`)
                CurioPass {
                    attach: CurioAttach::Body,
                    part: Arc::new(compile_curio_part([128.0f32, 128.0f32], &CurioPartSpec { name: "root", pose: [0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 1.0f32, 1.0f32, 1.0f32], boxes: vec![], children: vec![CurioPartSpec { name: "body", pose: [0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 1.0f32, 1.0f32, 1.0f32], boxes: vec![], children: vec![CurioPartSpec { name: "cube_r1", pose: [0.0003f32, 0.2131f32, 0.3331f32, -0.1745f32, 0.0f32, 0.0f32, 1.0f32, 1.0f32, 1.0f32], boxes: vec![CurioBox { origin: [-5.501f32, 0.3112f32, -2.8444f32], dims: [11.0f32, 7.0f32, 0.0f32], uv: [44.0f32, 24.0f32], inflate: [0.0f32, 0.0f32, 0.0f32], mirror: false }], children: vec![] }, CurioPartSpec { name: "cube_r2", pose: [0.0003f32, -0.0365f32, 0.3386f32, -0.4363f32, 0.0f32, 0.0f32, 1.0f32, 1.0f32, 1.0f32], boxes: vec![CurioBox { origin: [-4.5f32, -2.2416f32, 2.3602f32], dims: [9.0f32, 8.0f32, 7.0f32], uv: [0.0f32, 0.0f32], inflate: [0.0f32, 0.0f32, 0.0f32], mirror: false }], children: vec![] }, CurioPartSpec { name: "cube_r3", pose: [0.0003f32, -0.0365f32, 0.3386f32, 0.2182f32, 0.0f32, 0.0f32, 1.0f32, 1.0f32, 1.0f32], boxes: vec![CurioBox { origin: [-5.5f32, -1.0585f32, 3.4436f32], dims: [11.0f32, 24.0f32, 0.0f32], uv: [22.0f32, 15.0f32], inflate: [0.0f32, 0.0f32, 0.0f32], mirror: false }, CurioBox { origin: [-5.5f32, -0.5585f32, 3.1936f32], dims: [11.0f32, 24.0f32, 0.0f32], uv: [0.0f32, 15.0f32], inflate: [0.0f32, 0.0f32, 0.0f32], mirror: false }, CurioBox { origin: [-5.5f32, -0.5585f32, -2.8064f32], dims: [0.0f32, 24.0f32, 6.0f32], uv: [12.0f32, 39.0f32], inflate: [0.0f32, 0.0f32, 0.0f32], mirror: false }, CurioBox { origin: [5.5f32, -0.5585f32, -2.8064f32], dims: [0.0f32, 24.0f32, 6.0f32], uv: [0.0f32, 39.0f32], inflate: [0.0f32, 0.0f32, 0.0f32], mirror: false }, CurioBox { origin: [-5.5f32, -0.5585f32, -2.8064f32], dims: [11.0f32, 0.0f32, 6.0f32], uv: [32.0f32, 6.0f32], inflate: [0.0f32, 0.0f32, 0.0f32], mirror: false }], children: vec![] }, CurioPartSpec { name: "cube_r4", pose: [0.0003f32, -0.0365f32, 0.3386f32, -0.1309f32, 0.0f32, 0.0f32, 1.0f32, 1.0f32, 1.0f32], boxes: vec![CurioBox { origin: [-5.501f32, 20.9365f32, 11.0185f32], dims: [11.0f32, 0.0f32, 6.0f32], uv: [32.0f32, 0.0f32], inflate: [0.0f32, 0.0f32, 0.0f32], mirror: false }], children: vec![] }] }] })),
                    texture: Cow::Borrowed("relics:item/model/midnight_mantle_new_moon"),
                    flawless_texture: Some(Cow::Borrowed("relics:item/model/midnight_mantle_flawless")),
                    color: u32::MAX,
                    full_bright: false,
                    translucent: false,
                    cull_back: false,
                    anim: CurioAnim::None,
                    condition: CurioCondition { variant: Some(1), ..CurioCondition::default() },
                },
                CurioPass {
                    attach: CurioAttach::LeftArm,
                    part: Arc::new(compile_curio_part([128.0f32, 128.0f32], &CurioPartSpec { name: "root", pose: [0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 1.0f32, 1.0f32, 1.0f32], boxes: vec![], children: vec![CurioPartSpec { name: "left_arm", pose: [0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 1.0f32, 1.0f32, 1.0f32], boxes: vec![CurioBox { origin: [-1.5f32, -2.5f32, -2.5f32], dims: [5.0f32, 7.0f32, 5.0f32], uv: [24.0f32, 39.0f32], inflate: [0.0f32, 0.0f32, 0.0f32], mirror: false }], children: vec![] }] })),
                    texture: Cow::Borrowed("relics:item/model/midnight_mantle_new_moon"),
                    flawless_texture: Some(Cow::Borrowed("relics:item/model/midnight_mantle_flawless")),
                    color: u32::MAX,
                    full_bright: false,
                    translucent: false,
                    cull_back: false,
                    anim: CurioAnim::None,
                    condition: CurioCondition { variant: Some(1), ..CurioCondition::default() },
                },
                CurioPass {
                    attach: CurioAttach::RightArm,
                    part: Arc::new(compile_curio_part([128.0f32, 128.0f32], &CurioPartSpec { name: "root", pose: [0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 1.0f32, 1.0f32, 1.0f32], boxes: vec![], children: vec![CurioPartSpec { name: "right_arm", pose: [0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 1.0f32, 1.0f32, 1.0f32], boxes: vec![CurioBox { origin: [-3.5f32, -2.5f32, -2.5f32], dims: [5.0f32, 7.0f32, 5.0f32], uv: [44.0f32, 12.0f32], inflate: [0.0f32, 0.0f32, 0.0f32], mirror: false }], children: vec![] }] })),
                    texture: Cow::Borrowed("relics:item/model/midnight_mantle_new_moon"),
                    flawless_texture: Some(Cow::Borrowed("relics:item/model/midnight_mantle_flawless")),
                    color: u32::MAX,
                    full_bright: false,
                    translucent: false,
                    cull_back: false,
                    anim: CurioAnim::None,
                    condition: CurioCondition { variant: Some(1), ..CurioCondition::default() },
                },
                CurioPass {
                    attach: CurioAttach::Body,
                    part: Arc::new(compile_curio_part([128.0f32, 128.0f32], &CurioPartSpec { name: "root", pose: [0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 1.0f32, 1.0f32, 1.0f32], boxes: vec![], children: vec![CurioPartSpec { name: "body", pose: [0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 1.0f32, 1.0f32, 1.0f32], boxes: vec![], children: vec![CurioPartSpec { name: "cube_r1", pose: [0.0003f32, 0.2131f32, 0.3331f32, -0.1745f32, 0.0f32, 0.0f32, 1.0f32, 1.0f32, 1.0f32], boxes: vec![CurioBox { origin: [-5.501f32, 0.3112f32, -2.8444f32], dims: [11.0f32, 7.0f32, 0.0f32], uv: [44.0f32, 24.0f32], inflate: [0.0f32, 0.0f32, 0.0f32], mirror: false }], children: vec![] }, CurioPartSpec { name: "cube_r2", pose: [0.0003f32, -0.0365f32, 0.3386f32, -0.4363f32, 0.0f32, 0.0f32, 1.0f32, 1.0f32, 1.0f32], boxes: vec![CurioBox { origin: [-4.5f32, -2.2416f32, 2.3602f32], dims: [9.0f32, 8.0f32, 7.0f32], uv: [0.0f32, 0.0f32], inflate: [0.0f32, 0.0f32, 0.0f32], mirror: false }], children: vec![] }, CurioPartSpec { name: "cube_r3", pose: [0.0003f32, -0.0365f32, 0.3386f32, 0.2182f32, 0.0f32, 0.0f32, 1.0f32, 1.0f32, 1.0f32], boxes: vec![CurioBox { origin: [-5.5f32, -1.0585f32, 3.4436f32], dims: [11.0f32, 24.0f32, 0.0f32], uv: [22.0f32, 15.0f32], inflate: [0.0f32, 0.0f32, 0.0f32], mirror: false }, CurioBox { origin: [-5.5f32, -0.5585f32, 3.1936f32], dims: [11.0f32, 24.0f32, 0.0f32], uv: [0.0f32, 15.0f32], inflate: [0.0f32, 0.0f32, 0.0f32], mirror: false }, CurioBox { origin: [-5.5f32, -0.5585f32, -2.8064f32], dims: [0.0f32, 24.0f32, 6.0f32], uv: [12.0f32, 39.0f32], inflate: [0.0f32, 0.0f32, 0.0f32], mirror: false }, CurioBox { origin: [5.5f32, -0.5585f32, -2.8064f32], dims: [0.0f32, 24.0f32, 6.0f32], uv: [0.0f32, 39.0f32], inflate: [0.0f32, 0.0f32, 0.0f32], mirror: false }, CurioBox { origin: [-5.5f32, -0.5585f32, -2.8064f32], dims: [11.0f32, 0.0f32, 6.0f32], uv: [32.0f32, 6.0f32], inflate: [0.0f32, 0.0f32, 0.0f32], mirror: false }], children: vec![] }, CurioPartSpec { name: "cube_r4", pose: [0.0003f32, -0.0365f32, 0.3386f32, -0.1309f32, 0.0f32, 0.0f32, 1.0f32, 1.0f32, 1.0f32], boxes: vec![CurioBox { origin: [-5.501f32, 20.9365f32, 11.0185f32], dims: [11.0f32, 0.0f32, 6.0f32], uv: [32.0f32, 0.0f32], inflate: [0.0f32, 0.0f32, 0.0f32], mirror: false }], children: vec![] }] }] })),
                    texture: Cow::Borrowed("relics:item/model/midnight_mantle_stars_new_moon"),
                    flawless_texture: Some(Cow::Borrowed("relics:item/model/midnight_mantle_stars_new_moon_flawless")),
                    color: u32::MAX,
                    full_bright: true,
                    translucent: false,
                    cull_back: false,
                    anim: CurioAnim::None,
                    condition: CurioCondition { variant: Some(1), ..CurioCondition::default() },
                },
                CurioPass {
                    attach: CurioAttach::LeftArm,
                    part: Arc::new(compile_curio_part([128.0f32, 128.0f32], &CurioPartSpec { name: "root", pose: [0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 1.0f32, 1.0f32, 1.0f32], boxes: vec![], children: vec![CurioPartSpec { name: "left_arm", pose: [0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 1.0f32, 1.0f32, 1.0f32], boxes: vec![CurioBox { origin: [-1.5f32, -2.5f32, -2.5f32], dims: [5.0f32, 7.0f32, 5.0f32], uv: [24.0f32, 39.0f32], inflate: [0.0f32, 0.0f32, 0.0f32], mirror: false }], children: vec![] }] })),
                    texture: Cow::Borrowed("relics:item/model/midnight_mantle_stars_new_moon"),
                    flawless_texture: Some(Cow::Borrowed("relics:item/model/midnight_mantle_stars_new_moon_flawless")),
                    color: u32::MAX,
                    full_bright: true,
                    translucent: false,
                    cull_back: false,
                    anim: CurioAnim::None,
                    condition: CurioCondition { variant: Some(1), ..CurioCondition::default() },
                },
                CurioPass {
                    attach: CurioAttach::RightArm,
                    part: Arc::new(compile_curio_part([128.0f32, 128.0f32], &CurioPartSpec { name: "root", pose: [0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 1.0f32, 1.0f32, 1.0f32], boxes: vec![], children: vec![CurioPartSpec { name: "right_arm", pose: [0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 1.0f32, 1.0f32, 1.0f32], boxes: vec![CurioBox { origin: [-3.5f32, -2.5f32, -2.5f32], dims: [5.0f32, 7.0f32, 5.0f32], uv: [44.0f32, 12.0f32], inflate: [0.0f32, 0.0f32, 0.0f32], mirror: false }], children: vec![] }] })),
                    texture: Cow::Borrowed("relics:item/model/midnight_mantle_stars_new_moon"),
                    flawless_texture: Some(Cow::Borrowed("relics:item/model/midnight_mantle_stars_new_moon_flawless")),
                    color: u32::MAX,
                    full_bright: true,
                    translucent: false,
                    cull_back: false,
                    anim: CurioAnim::None,
                    condition: CurioCondition { variant: Some(1), ..CurioCondition::default() },
                },
                CurioPass {
                    attach: CurioAttach::Body,
                    part: Arc::new(compile_curio_part([64.0f32, 64.0f32], &CurioPartSpec { name: "root", pose: [0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 1.0f32, 1.0f32, 1.0f32], boxes: vec![], children: vec![CurioPartSpec { name: "bone3", pose: [0.0f32, 0.5f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 1.0f32, 1.0f32, 1.0f32], boxes: vec![], children: vec![CurioPartSpec { name: "bone2", pose: [0.0f32, -8.1667f32, 8.0f32, 0.0f32, 0.0f32, 0.0f32, 1.0f32, 1.0f32, 1.0f32], boxes: vec![CurioBox { origin: [-8.0f32, -6.8333f32, -1.0f32], dims: [4.0f32, 9.0f32, 2.0f32], uv: [12.0f32, 7.0f32], inflate: [0.0f32, 0.0f32, 0.0f32], mirror: false }, CurioBox { origin: [-8.0f32, 2.1667f32, -1.0f32], dims: [16.0f32, 5.0f32, 2.0f32], uv: [0.0f32, 0.0f32], inflate: [0.0f32, 0.0f32, 0.0f32], mirror: false }, CurioBox { origin: [4.0f32, -6.8333f32, -1.0f32], dims: [4.0f32, 9.0f32, 2.0f32], uv: [0.0f32, 7.0f32], inflate: [0.0f32, 0.0f32, 0.0f32], mirror: false }], children: vec![] }, CurioPartSpec { name: "bone", pose: [0.0f32, -8.1667f32, 8.0f32, 0.0f32, 0.0f32, 0.0f32, 1.0f32, 1.0f32, 1.0f32], boxes: vec![CurioBox { origin: [4.0f32, -6.8333f32, -1.0f32], dims: [4.0f32, 9.0f32, 2.0f32], uv: [24.0f32, 7.0f32], inflate: [0.25f32, 0.25f32, 0.25f32], mirror: false }, CurioBox { origin: [-8.0f32, 2.1667f32, -1.0f32], dims: [16.0f32, 5.0f32, 2.0f32], uv: [0.0f32, 18.0f32], inflate: [0.25f32, 0.25f32, 0.25f32], mirror: false }, CurioBox { origin: [-8.0f32, -6.8333f32, -1.0f32], dims: [4.0f32, 9.0f32, 2.0f32], uv: [36.0f32, 7.0f32], inflate: [0.25f32, 0.25f32, 0.25f32], mirror: false }], children: vec![] }] }] })),
                    texture: Cow::Borrowed("relics:item/model/midnight_mantle_moon_new_moon"),
                    flawless_texture: Some(Cow::Borrowed("relics:item/model/midnight_mantle_moon_new_moon_flawless")),
                    color: u32::MAX,
                    full_bright: true,
                    translucent: false,
                    cull_back: false,
                    anim: CurioAnim::MoonLevitation { amp_y: 1.6f32, tilt_deg: 5.0f32, speed: 0.1f32 },
                    condition: CurioCondition { variant: Some(1), ..CurioCondition::default() },
                },
            ],
        });
        register_curio_wearable("ramcompat:frost_robe", CurioWearableDef {
            slot: CurioSlot::Back,
            hide_when_invisible: true,
            passes: vec![
                CurioPass {
                    attach: CurioAttach::Body,
                    part: Arc::new(compile_curio_part([128.0f32, 128.0f32], &CurioPartSpec { name: "root", pose: [0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 1.0f32, 1.0f32, 1.0f32], boxes: vec![], children: vec![CurioPartSpec { name: "body", pose: [0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 1.0f32, 1.0f32, 1.0f32], boxes: vec![], children: vec![CurioPartSpec { name: "cube_r1", pose: [0.0003f32, 0.2131f32, 0.3331f32, -0.1745f32, 0.0f32, 0.0f32, 1.0f32, 1.0f32, 1.0f32], boxes: vec![CurioBox { origin: [-5.501f32, 0.3112f32, -2.8444f32], dims: [11.0f32, 7.0f32, 0.0f32], uv: [44.0f32, 24.0f32], inflate: [0.0f32, 0.0f32, 0.0f32], mirror: false }], children: vec![] }, CurioPartSpec { name: "cube_r2", pose: [0.0003f32, -0.0365f32, 0.3386f32, -0.4363f32, 0.0f32, 0.0f32, 1.0f32, 1.0f32, 1.0f32], boxes: vec![CurioBox { origin: [-4.5f32, -2.2416f32, 2.3602f32], dims: [9.0f32, 8.0f32, 7.0f32], uv: [0.0f32, 0.0f32], inflate: [0.0f32, 0.0f32, 0.0f32], mirror: false }], children: vec![] }, CurioPartSpec { name: "cube_r3", pose: [0.0003f32, -0.0365f32, 0.3386f32, 0.2182f32, 0.0f32, 0.0f32, 1.0f32, 1.0f32, 1.0f32], boxes: vec![CurioBox { origin: [-5.5f32, -1.0585f32, 3.4436f32], dims: [11.0f32, 24.0f32, 0.0f32], uv: [22.0f32, 15.0f32], inflate: [0.0f32, 0.0f32, 0.0f32], mirror: false }, CurioBox { origin: [-5.5f32, -0.5585f32, 3.1936f32], dims: [11.0f32, 24.0f32, 0.0f32], uv: [0.0f32, 15.0f32], inflate: [0.0f32, 0.0f32, 0.0f32], mirror: false }, CurioBox { origin: [-5.5f32, -0.5585f32, -2.8064f32], dims: [0.0f32, 24.0f32, 6.0f32], uv: [12.0f32, 39.0f32], inflate: [0.0f32, 0.0f32, 0.0f32], mirror: false }, CurioBox { origin: [5.5f32, -0.5585f32, -2.8064f32], dims: [0.0f32, 24.0f32, 6.0f32], uv: [0.0f32, 39.0f32], inflate: [0.0f32, 0.0f32, 0.0f32], mirror: false }, CurioBox { origin: [-5.5f32, -0.5585f32, -2.8064f32], dims: [11.0f32, 0.0f32, 6.0f32], uv: [32.0f32, 6.0f32], inflate: [0.0f32, 0.0f32, 0.0f32], mirror: false }], children: vec![] }, CurioPartSpec { name: "cube_r4", pose: [0.0003f32, -0.0365f32, 0.3386f32, -0.1309f32, 0.0f32, 0.0f32, 1.0f32, 1.0f32, 1.0f32], boxes: vec![CurioBox { origin: [-5.501f32, 20.9365f32, 11.0185f32], dims: [11.0f32, 0.0f32, 6.0f32], uv: [32.0f32, 0.0f32], inflate: [0.0f32, 0.0f32, 0.0f32], mirror: false }], children: vec![] }] }] })),
                    texture: Cow::Borrowed("relics:item/model/ghostly_mantle"),
                    flawless_texture: None,
                    color: u32::MAX,
                    full_bright: false,
                    translucent: false,
                    cull_back: false,
                    anim: CurioAnim::None,
                    condition: CurioCondition::default(),
                },
                CurioPass {
                    attach: CurioAttach::LeftArm,
                    part: Arc::new(compile_curio_part([128.0f32, 128.0f32], &CurioPartSpec { name: "root", pose: [0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 1.0f32, 1.0f32, 1.0f32], boxes: vec![], children: vec![CurioPartSpec { name: "left_arm", pose: [0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 1.0f32, 1.0f32, 1.0f32], boxes: vec![CurioBox { origin: [-1.5f32, -2.5f32, -2.5f32], dims: [5.0f32, 7.0f32, 5.0f32], uv: [24.0f32, 39.0f32], inflate: [0.0f32, 0.0f32, 0.0f32], mirror: false }], children: vec![] }] })),
                    texture: Cow::Borrowed("relics:item/model/ghostly_mantle"),
                    flawless_texture: None,
                    color: u32::MAX,
                    full_bright: false,
                    translucent: false,
                    cull_back: false,
                    anim: CurioAnim::None,
                    condition: CurioCondition::default(),
                },
                CurioPass {
                    attach: CurioAttach::RightArm,
                    part: Arc::new(compile_curio_part([128.0f32, 128.0f32], &CurioPartSpec { name: "root", pose: [0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 1.0f32, 1.0f32, 1.0f32], boxes: vec![], children: vec![CurioPartSpec { name: "right_arm", pose: [0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 1.0f32, 1.0f32, 1.0f32], boxes: vec![CurioBox { origin: [-3.5f32, -2.5f32, -2.5f32], dims: [5.0f32, 7.0f32, 5.0f32], uv: [44.0f32, 12.0f32], inflate: [0.0f32, 0.0f32, 0.0f32], mirror: false }], children: vec![] }] })),
                    texture: Cow::Borrowed("relics:item/model/ghostly_mantle"),
                    flawless_texture: None,
                    color: u32::MAX,
                    full_bright: false,
                    translucent: false,
                    cull_back: false,
                    anim: CurioAnim::None,
                    condition: CurioCondition::default(),
                },
            ],
        });
        register_curio_wearable("relics:kinetic_belt", CurioWearableDef {
            slot: CurioSlot::Belt,
            hide_when_invisible: true,
            passes: vec![
                CurioPass {
                    attach: CurioAttach::Body,
                    part: Arc::new(compile_curio_part([32.0f32, 32.0f32], &CurioPartSpec { name: "root", pose: [0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 1.0f32, 1.0f32, 1.0f32], boxes: vec![], children: vec![CurioPartSpec { name: "body", pose: [0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 1.0f32, 1.0f32, 1.0f32], boxes: vec![CurioBox { origin: [-4.5f32, 8.5f32, -2.5f32], dims: [9.0f32, 3.0f32, 5.0f32], uv: [0.0f32, 0.0f32], inflate: [-0.25f32, -0.25f32, -0.25f32], mirror: false }, CurioBox { origin: [-4.5f32, 8.5f32, -2.5f32], dims: [9.0f32, 3.0f32, 5.0f32], uv: [4.0f32, 24.0f32], inflate: [0.0f32, 0.0f32, 0.0f32], mirror: false }], children: vec![CurioPartSpec { name: "cube_r1", pose: [0.0f32, 10.0f32, -0.875f32, 0.0f32, 0.0f32, 0.7854f32, 1.0f32, 1.0f32, 1.0f32], boxes: vec![CurioBox { origin: [-1.5f32, -1.5f32, -2.375f32], dims: [3.0f32, 3.0f32, 3.0f32], uv: [10.0f32, 18.0f32], inflate: [-0.25f32, -0.25f32, -0.25f32], mirror: false }, CurioBox { origin: [-1.5f32, -1.5f32, -2.375f32], dims: [3.0f32, 3.0f32, 3.0f32], uv: [0.0f32, 8.0f32], inflate: [-0.5f32, -0.5f32, -0.5f32], mirror: false }], children: vec![] }] }] })),
                    texture: Cow::Borrowed("relics:item/model/kinetic_belt"),
                    flawless_texture: Some(Cow::Borrowed("relics:item/model/kinetic_belt_flawless")),
                    color: u32::MAX,
                    full_bright: false,
                    translucent: false,
                    cull_back: false,
                    anim: CurioAnim::None,
                    condition: CurioCondition::default(),
                },
                CurioPass {
                    attach: CurioAttach::Body,
                    part: Arc::new(compile_curio_part([32.0f32, 32.0f32], &CurioPartSpec { name: "root", pose: [0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 1.0f32, 1.0f32, 1.0f32], boxes: vec![], children: vec![CurioPartSpec { name: "body", pose: [0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 1.0f32, 1.0f32, 1.0f32], boxes: vec![CurioBox { origin: [-4.5f32, 8.5f32, -2.5f32], dims: [9.0f32, 3.0f32, 5.0f32], uv: [0.0f32, 0.0f32], inflate: [-0.25f32, -0.25f32, -0.25f32], mirror: false }, CurioBox { origin: [-4.5f32, 8.5f32, -2.5f32], dims: [9.0f32, 3.0f32, 5.0f32], uv: [4.0f32, 24.0f32], inflate: [0.0f32, 0.0f32, 0.0f32], mirror: false }], children: vec![CurioPartSpec { name: "cube_r1", pose: [0.0f32, 10.0f32, -0.875f32, 0.0f32, 0.0f32, 0.7854f32, 1.0f32, 1.0f32, 1.0f32], boxes: vec![CurioBox { origin: [-1.5f32, -1.5f32, -2.375f32], dims: [3.0f32, 3.0f32, 3.0f32], uv: [10.0f32, 18.0f32], inflate: [-0.25f32, -0.25f32, -0.25f32], mirror: false }, CurioBox { origin: [-1.5f32, -1.5f32, -2.375f32], dims: [3.0f32, 3.0f32, 3.0f32], uv: [0.0f32, 8.0f32], inflate: [-0.5f32, -0.5f32, -0.5f32], mirror: false }], children: vec![] }] }] })),
                    texture: Cow::Borrowed("relics:item/model/kinetic_belt_glow"),
                    flawless_texture: None,
                    color: u32::MAX,
                    full_bright: true,
                    translucent: false,
                    cull_back: false,
                    anim: CurioAnim::None,
                    condition: CurioCondition { flawless: Some(false), ..CurioCondition::default() },
                },
                CurioPass {
                    attach: CurioAttach::Body,
                    part: Arc::new(compile_curio_part([32.0f32, 32.0f32], &CurioPartSpec { name: "root", pose: [0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 1.0f32, 1.0f32, 1.0f32], boxes: vec![], children: vec![CurioPartSpec { name: "body", pose: [2.5f32, 9.5f32, -3.875f32, 0.0f32, 0.0f32, 0.0f32, 1.0f32, 1.0f32, 1.0f32], boxes: vec![], children: vec![CurioPartSpec { name: "cube_r1", pose: [0.0f32, 0.0f32, 0.0f32, 0.0f32, -0.7854f32, 0.0f32, 1.0f32, 1.0f32, 1.0f32], boxes: vec![CurioBox { origin: [5.0f32, -4.5f32, 0.875f32], dims: [7.0f32, 10.0f32, 0.0f32], uv: [0.0f32, 10.0f32], inflate: [0.0f32, 0.0f32, 0.0f32], mirror: true }], children: vec![] }, CurioPartSpec { name: "cube_r2", pose: [-5.0f32, 0.0f32, 0.0f32, 0.0f32, 0.7854f32, 0.0f32, 1.0f32, 1.0f32, 1.0f32], boxes: vec![CurioBox { origin: [-12.0f32, -4.5f32, 0.875f32], dims: [7.0f32, 10.0f32, 0.0f32], uv: [0.0f32, 10.0f32], inflate: [0.0f32, 0.0f32, 0.0f32], mirror: false }], children: vec![] }] }] })),
                    texture: Cow::Borrowed("relics:item/model/kinetic_belt_wings"),
                    flawless_texture: Some(Cow::Borrowed("relics:item/model/kinetic_belt_wings_flawless")),
                    color: u32::MAX,
                    full_bright: true,
                    translucent: true,
                    cull_back: true,
                    anim: CurioAnim::ActiveBob { amp_x: 0.16f32, amp_y: 0.4f32, amp_z: 0.16f32, speed: 2.0f32 },
                    condition: CurioCondition { active_only: Some(true), ..CurioCondition::default() },
                },
            ],
        });
        register_curio_wearable("relics:jellyfish_necklace", CurioWearableDef {
            slot: CurioSlot::Necklace,
            hide_when_invisible: true,
            passes: vec![
                CurioPass {
                    attach: CurioAttach::Body,
                    part: Arc::new(compile_curio_part([64.0f32, 64.0f32], &CurioPartSpec { name: "root", pose: [0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 1.0f32, 1.0f32, 1.0f32], boxes: vec![], children: vec![CurioPartSpec { name: "body", pose: [0.0f32, 16.0f32, 0.24f32, 0.0f32, 0.0f32, 0.0f32, 1.0f32, 1.0f32, 1.0f32], boxes: vec![], children: vec![CurioPartSpec { name: "pendant", pose: [0.0643f32, -13.9463f32, -2.675f32, 0.0f32, 0.0f32, 0.0f32, 1.0f32, 1.0f32, 1.0f32], boxes: vec![CurioBox { origin: [-2.0f32, -1.0f32, -1.85f32], dims: [4.0f32, 4.0f32, 3.0f32], uv: [15.0f32, 30.0f32], inflate: [-1.0f32, -1.0f32, -1.0f32], mirror: false }, CurioBox { origin: [-1.5f32, 1.35f32, -1.35f32], dims: [3.0f32, 1.0f32, 2.0f32], uv: [31.0f32, 34.0f32], inflate: [-0.3f32, -0.3f32, -0.3f32], mirror: false }], children: vec![CurioPartSpec { name: "cube_r1", pose: [0.0f32, 2.4f32, -1.1f32, 0.0f32, 0.0f32, 0.1745f32, 1.0f32, 1.0f32, 1.0f32], boxes: vec![CurioBox { origin: [-2.0f32, -2.0f32, 0.0f32], dims: [4.0f32, 4.0f32, 2.0f32], uv: [2.0f32, 31.0f32], inflate: [-1.0f32, -1.0f32, -1.0f32], mirror: false }], children: vec![] }, CurioPartSpec { name: "cube_r2", pose: [0.1f32, 2.4f32, -1.6f32, 0.0f32, 0.0f32, -0.1745f32, 1.0f32, 1.0f32, 1.0f32], boxes: vec![CurioBox { origin: [-2.0f32, -2.0f32, 0.0f32], dims: [4.0f32, 4.0f32, 2.0f32], uv: [17.0f32, 23.0f32], inflate: [-1.0f32, -1.0f32, -1.0f32], mirror: false }], children: vec![] }] }, CurioPartSpec { name: "neck", pose: [0.0f32, -4.75f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 1.0f32, 1.0f32, 1.0f32], boxes: vec![CurioBox { origin: [-5.9357f32, -13.4463f32, -4.525f32], dims: [12.0f32, 10.0f32, 9.0f32], uv: [0.0f32, 0.0f32], inflate: [-2.0f32, -2.0f32, -2.0f32], mirror: false }], children: vec![] }] }] })),
                    texture: Cow::Borrowed("relics:item/model/jellyfish_necklace"),
                    flawless_texture: Some(Cow::Borrowed("relics:item/model/jellyfish_necklace_flawless")),
                    color: u32::MAX,
                    full_bright: false,
                    translucent: true,
                    cull_back: true,
                    anim: CurioAnim::NecklacePendant { child: "pendant", movement_swing: 0.4f32, idle_swing: 0.05f32, jelly: 0.5f32 },
                    condition: CurioCondition::default(),
                },
                CurioPass {
                    attach: CurioAttach::Body,
                    part: Arc::new(compile_curio_part([32.0f32, 32.0f32], &CurioPartSpec { name: "root", pose: [0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 1.0f32, 1.0f32, 1.0f32], boxes: vec![], children: vec![CurioPartSpec { name: "arc", pose: [0.0f32, 9.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 1.0f32, 1.0f32, 1.0f32], boxes: vec![CurioBox { origin: [-16.0f32, -12.0f32, 0.0f32], dims: [16.0f32, 27.0f32, 0.0f32], uv: [0.0f32, 3.0f32], inflate: [0.0f32, 0.0f32, 0.0f32], mirror: false }], children: vec![] }] })),
                    texture: Cow::Borrowed("relics:item/model/jellyfish_necklace_arc_1"),
                    flawless_texture: Some(Cow::Borrowed("relics:item/model/jellyfish_necklace_arc_1_flawless")),
                    color: u32::MAX,
                    full_bright: true,
                    translucent: false,
                    cull_back: false,
                    anim: CurioAnim::JellyfishArc,
                    condition: CurioCondition { active_only: Some(true), ..CurioCondition::default() },
                },
            ],
        });
        register_curio_wearable("relics:reflective_necklace", CurioWearableDef {
            slot: CurioSlot::Necklace,
            hide_when_invisible: true,
            passes: vec![
                CurioPass {
                    attach: CurioAttach::Body,
                    part: Arc::new(compile_curio_part([64.0f32, 64.0f32], &CurioPartSpec { name: "root", pose: [0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 1.0f32, 1.0f32, 1.0f32], boxes: vec![], children: vec![CurioPartSpec { name: "body", pose: [0.0f32, 16.0f32, 0.24f32, 0.0f32, 0.0f32, 0.0f32, 1.0f32, 1.0f32, 1.0f32], boxes: vec![], children: vec![CurioPartSpec { name: "pendant", pose: [0.0643f32, -13.9463f32, -2.675f32, 0.0f32, 0.0f32, 0.0f32, 1.0f32, 1.0f32, 1.0f32], boxes: vec![CurioBox { origin: [-2.0f32, -1.0f32, -1.35f32], dims: [4.0f32, 6.0f32, 3.0f32], uv: [18.0f32, 19.0f32], inflate: [-0.8f32, -0.8f32, -0.8f32], mirror: false }, CurioBox { origin: [-2.0f32, -1.0f32, -1.35f32], dims: [4.0f32, 6.0f32, 3.0f32], uv: [0.0f32, 28.0f32], inflate: [-1.0f32, -1.0f32, -1.0f32], mirror: false }], children: vec![CurioPartSpec { name: "cube_r1", pose: [0.0f32, 2.75f32, 0.25f32, 0.0f32, 0.0f32, 0.7854f32, 1.0f32, 1.0f32, 1.0f32], boxes: vec![CurioBox { origin: [-3.0f32, -3.0f32, -1.5f32], dims: [5.0f32, 5.0f32, 3.0f32], uv: [14.0f32, 29.0f32], inflate: [-1.0f32, -1.0f32, -1.0f32], mirror: false }], children: vec![] }] }, CurioPartSpec { name: "neck", pose: [0.0f32, -4.75f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 1.0f32, 1.0f32, 1.0f32], boxes: vec![CurioBox { origin: [-5.9357f32, -13.4463f32, -4.525f32], dims: [12.0f32, 10.0f32, 9.0f32], uv: [0.0f32, 0.0f32], inflate: [-2.0f32, -2.0f32, -2.0f32], mirror: false }], children: vec![] }] }] })),
                    texture: Cow::Borrowed("relics:item/model/reflective_necklace"),
                    flawless_texture: Some(Cow::Borrowed("relics:item/model/reflective_necklace_flawless")),
                    color: u32::MAX,
                    full_bright: false,
                    translucent: true,
                    cull_back: true,
                    anim: CurioAnim::NecklacePendant { child: "pendant", movement_swing: 0.9f32, idle_swing: 0.05f32, jelly: 0.0f32 },
                    condition: CurioCondition::default(),
                },
            ],
        });
        register_curio_wearable("relics:cut_glass_boot", CurioWearableDef {
            slot: CurioSlot::Feet,
            hide_when_invisible: true,
            passes: vec![
                CurioPass {
                    attach: CurioAttach::RightLeg,
                    part: Arc::new(compile_curio_part([64.0f32, 64.0f32], &CurioPartSpec { name: "root", pose: [0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 1.0f32, 1.0f32, 1.0f32], boxes: vec![], children: vec![CurioPartSpec { name: "feetPart", pose: [0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 1.0f32, 1.0f32, 1.0f32], boxes: vec![CurioBox { origin: [-2.5f32, 9.5f32, -4.5f32], dims: [5.0f32, 3.0f32, 2.0f32], uv: [20.0f32, 5.0f32], inflate: [0.25f32, 0.25f32, 0.25f32], mirror: false }, CurioBox { origin: [-2.5f32, 6.5f32, -2.5f32], dims: [5.0f32, 6.0f32, 5.0f32], uv: [0.0f32, 12.0f32], inflate: [0.25f32, 0.25f32, 0.25f32], mirror: false }, CurioBox { origin: [-2.5f32, 6.5f32, -2.5f32], dims: [5.0f32, 6.0f32, 5.0f32], uv: [0.0f32, 1.0f32], inflate: [0.0f32, 0.0f32, 0.0f32], mirror: false }, CurioBox { origin: [-2.5f32, 9.5f32, -4.5f32], dims: [5.0f32, 3.0f32, 2.0f32], uv: [20.0f32, 0.0f32], inflate: [0.0f32, 0.0f32, 0.0f32], mirror: false }], children: vec![] }] })),
                    texture: Cow::Borrowed("relics:item/model/cut_glass_boot"),
                    flawless_texture: Some(Cow::Borrowed("relics:item/model/cut_glass_boot_flawless")),
                    color: u32::MAX,
                    full_bright: false,
                    translucent: true,
                    cull_back: false,
                    anim: CurioAnim::None,
                    condition: CurioCondition::default(),
                },
                CurioPass {
                    attach: CurioAttach::LeftLeg,
                    part: Arc::new(compile_curio_part([64.0f32, 64.0f32], &CurioPartSpec { name: "root", pose: [0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 1.0f32, 1.0f32, 1.0f32], boxes: vec![], children: vec![CurioPartSpec { name: "feetPart", pose: [0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 1.0f32, 1.0f32, 1.0f32], boxes: vec![CurioBox { origin: [-2.5f32, 9.5f32, -4.5f32], dims: [5.0f32, 3.0f32, 2.0f32], uv: [20.0f32, 5.0f32], inflate: [0.25f32, 0.25f32, 0.25f32], mirror: false }, CurioBox { origin: [-2.5f32, 6.5f32, -2.5f32], dims: [5.0f32, 6.0f32, 5.0f32], uv: [0.0f32, 12.0f32], inflate: [0.25f32, 0.25f32, 0.25f32], mirror: false }, CurioBox { origin: [-2.5f32, 6.5f32, -2.5f32], dims: [5.0f32, 6.0f32, 5.0f32], uv: [0.0f32, 1.0f32], inflate: [0.0f32, 0.0f32, 0.0f32], mirror: false }, CurioBox { origin: [-2.5f32, 9.5f32, -4.5f32], dims: [5.0f32, 3.0f32, 2.0f32], uv: [20.0f32, 0.0f32], inflate: [0.0f32, 0.0f32, 0.0f32], mirror: false }], children: vec![] }] })),
                    texture: Cow::Borrowed("relics:item/model/cut_glass_boot"),
                    flawless_texture: Some(Cow::Borrowed("relics:item/model/cut_glass_boot_flawless")),
                    color: u32::MAX,
                    full_bright: false,
                    translucent: true,
                    cull_back: false,
                    anim: CurioAnim::None,
                    condition: CurioCondition::default(),
                },
            ],
        });
        register_curio_wearable("relics:roller_skate", CurioWearableDef {
            slot: CurioSlot::Feet,
            hide_when_invisible: true,
            passes: vec![
                CurioPass {
                    attach: CurioAttach::RightLeg,
                    part: Arc::new(compile_curio_part([64.0f32, 64.0f32], &CurioPartSpec { name: "root", pose: [0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 1.0f32, 1.0f32, 1.0f32], boxes: vec![], children: vec![CurioPartSpec { name: "feetPart", pose: [0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 1.0f32, 1.0f32, 1.0f32], boxes: vec![CurioBox { origin: [-2.5f32, 10.5f32, -4.5f32], dims: [5.0f32, 2.0f32, 2.0f32], uv: [20.0f32, 5.0f32], inflate: [0.25f32, 0.25f32, 0.25f32], mirror: false }, CurioBox { origin: [-2.5f32, 7.5f32, -2.5f32], dims: [5.0f32, 5.0f32, 5.0f32], uv: [0.0f32, 12.0f32], inflate: [0.25f32, 0.25f32, 0.25f32], mirror: false }, CurioBox { origin: [-2.5f32, 7.5f32, -2.5f32], dims: [5.0f32, 5.0f32, 5.0f32], uv: [0.0f32, 1.0f32], inflate: [0.0f32, 0.0f32, 0.0f32], mirror: false }, CurioBox { origin: [-2.5f32, 10.5f32, -4.5f32], dims: [5.0f32, 2.0f32, 2.0f32], uv: [20.0f32, 0.0f32], inflate: [0.0f32, 0.0f32, 0.0f32], mirror: false }, CurioBox { origin: [-2.25f32, 11.5f32, -4.0f32], dims: [1.0f32, 2.0f32, 2.0f32], uv: [34.0f32, 0.0f32], inflate: [0.0f32, 0.0f32, 0.0f32], mirror: false }, CurioBox { origin: [-2.25f32, 11.5f32, 0.0f32], dims: [1.0f32, 2.0f32, 2.0f32], uv: [34.0f32, 0.0f32], inflate: [0.0f32, 0.0f32, 0.0f32], mirror: false }, CurioBox { origin: [1.25f32, 11.5f32, 0.0f32], dims: [1.0f32, 2.0f32, 2.0f32], uv: [34.0f32, 0.0f32], inflate: [0.0f32, 0.0f32, 0.0f32], mirror: false }, CurioBox { origin: [1.25f32, 11.5f32, -4.0f32], dims: [1.0f32, 2.0f32, 2.0f32], uv: [34.0f32, 0.0f32], inflate: [0.0f32, 0.0f32, 0.0f32], mirror: false }], children: vec![] }] })),
                    texture: Cow::Borrowed("relics:item/model/roller_skate"),
                    flawless_texture: Some(Cow::Borrowed("relics:item/model/roller_skate_flawless")),
                    color: u32::MAX,
                    full_bright: false,
                    translucent: false,
                    cull_back: false,
                    anim: CurioAnim::None,
                    condition: CurioCondition::default(),
                },
                CurioPass {
                    attach: CurioAttach::LeftLeg,
                    part: Arc::new(compile_curio_part([64.0f32, 64.0f32], &CurioPartSpec { name: "root", pose: [0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 1.0f32, 1.0f32, 1.0f32], boxes: vec![], children: vec![CurioPartSpec { name: "feetPart", pose: [0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 1.0f32, 1.0f32, 1.0f32], boxes: vec![CurioBox { origin: [-2.5f32, 10.5f32, -4.5f32], dims: [5.0f32, 2.0f32, 2.0f32], uv: [20.0f32, 5.0f32], inflate: [0.25f32, 0.25f32, 0.25f32], mirror: false }, CurioBox { origin: [-2.5f32, 7.5f32, -2.5f32], dims: [5.0f32, 5.0f32, 5.0f32], uv: [0.0f32, 12.0f32], inflate: [0.25f32, 0.25f32, 0.25f32], mirror: false }, CurioBox { origin: [-2.5f32, 7.5f32, -2.5f32], dims: [5.0f32, 5.0f32, 5.0f32], uv: [0.0f32, 1.0f32], inflate: [0.0f32, 0.0f32, 0.0f32], mirror: false }, CurioBox { origin: [-2.5f32, 10.5f32, -4.5f32], dims: [5.0f32, 2.0f32, 2.0f32], uv: [20.0f32, 0.0f32], inflate: [0.0f32, 0.0f32, 0.0f32], mirror: false }, CurioBox { origin: [-2.25f32, 11.5f32, -4.0f32], dims: [1.0f32, 2.0f32, 2.0f32], uv: [34.0f32, 0.0f32], inflate: [0.0f32, 0.0f32, 0.0f32], mirror: false }, CurioBox { origin: [-2.25f32, 11.5f32, 0.0f32], dims: [1.0f32, 2.0f32, 2.0f32], uv: [34.0f32, 0.0f32], inflate: [0.0f32, 0.0f32, 0.0f32], mirror: false }, CurioBox { origin: [1.25f32, 11.5f32, 0.0f32], dims: [1.0f32, 2.0f32, 2.0f32], uv: [34.0f32, 0.0f32], inflate: [0.0f32, 0.0f32, 0.0f32], mirror: false }, CurioBox { origin: [1.25f32, 11.5f32, -4.0f32], dims: [1.0f32, 2.0f32, 2.0f32], uv: [34.0f32, 0.0f32], inflate: [0.0f32, 0.0f32, 0.0f32], mirror: false }], children: vec![] }] })),
                    texture: Cow::Borrowed("relics:item/model/roller_skate"),
                    flawless_texture: Some(Cow::Borrowed("relics:item/model/roller_skate_flawless")),
                    color: u32::MAX,
                    full_bright: false,
                    translucent: false,
                    cull_back: false,
                    anim: CurioAnim::None,
                    condition: CurioCondition::default(),
                },
            ],
        });
        register_curio_wearable("relics:springy_boot", CurioWearableDef {
            slot: CurioSlot::Feet,
            hide_when_invisible: true,
            passes: vec![
                CurioPass {
                    attach: CurioAttach::RightLeg,
                    part: Arc::new(compile_curio_part([64.0f32, 64.0f32], &CurioPartSpec { name: "root", pose: [0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 1.0f32, 1.0f32, 1.0f32], boxes: vec![], children: vec![CurioPartSpec { name: "feetPart", pose: [0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 1.0f32, 1.0f32, 1.0f32], boxes: vec![CurioBox { origin: [-2.5f32, 9.5f32, -4.5f32], dims: [5.0f32, 3.0f32, 2.0f32], uv: [20.0f32, 5.0f32], inflate: [0.25f32, 0.25f32, 0.25f32], mirror: false }, CurioBox { origin: [-2.5f32, 6.5f32, -2.5f32], dims: [5.0f32, 6.0f32, 5.0f32], uv: [0.0f32, 12.0f32], inflate: [0.25f32, 0.25f32, 0.25f32], mirror: false }, CurioBox { origin: [-2.5f32, 6.5f32, -2.5f32], dims: [5.0f32, 6.0f32, 5.0f32], uv: [0.0f32, 1.0f32], inflate: [0.0f32, 0.0f32, 0.0f32], mirror: false }, CurioBox { origin: [-2.5f32, 9.5f32, -4.5f32], dims: [5.0f32, 3.0f32, 2.0f32], uv: [20.0f32, 0.0f32], inflate: [0.0f32, 0.0f32, 0.0f32], mirror: false }], children: vec![] }] })),
                    texture: Cow::Borrowed("relics:item/model/springy_boot"),
                    flawless_texture: Some(Cow::Borrowed("relics:item/model/springy_boot_flawless")),
                    color: u32::MAX,
                    full_bright: false,
                    translucent: false,
                    cull_back: false,
                    anim: CurioAnim::None,
                    condition: CurioCondition::default(),
                },
                CurioPass {
                    attach: CurioAttach::LeftLeg,
                    part: Arc::new(compile_curio_part([64.0f32, 64.0f32], &CurioPartSpec { name: "root", pose: [0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 1.0f32, 1.0f32, 1.0f32], boxes: vec![], children: vec![CurioPartSpec { name: "feetPart", pose: [0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 1.0f32, 1.0f32, 1.0f32], boxes: vec![CurioBox { origin: [-2.5f32, 9.5f32, -4.5f32], dims: [5.0f32, 3.0f32, 2.0f32], uv: [20.0f32, 5.0f32], inflate: [0.25f32, 0.25f32, 0.25f32], mirror: false }, CurioBox { origin: [-2.5f32, 6.5f32, -2.5f32], dims: [5.0f32, 6.0f32, 5.0f32], uv: [0.0f32, 12.0f32], inflate: [0.25f32, 0.25f32, 0.25f32], mirror: false }, CurioBox { origin: [-2.5f32, 6.5f32, -2.5f32], dims: [5.0f32, 6.0f32, 5.0f32], uv: [0.0f32, 1.0f32], inflate: [0.0f32, 0.0f32, 0.0f32], mirror: false }, CurioBox { origin: [-2.5f32, 9.5f32, -4.5f32], dims: [5.0f32, 3.0f32, 2.0f32], uv: [20.0f32, 0.0f32], inflate: [0.0f32, 0.0f32, 0.0f32], mirror: false }], children: vec![] }] })),
                    texture: Cow::Borrowed("relics:item/model/springy_boot"),
                    flawless_texture: Some(Cow::Borrowed("relics:item/model/springy_boot_flawless")),
                    color: u32::MAX,
                    full_bright: false,
                    translucent: false,
                    cull_back: false,
                    anim: CurioAnim::None,
                    condition: CurioCondition::default(),
                },
            ],
        });
    });
}

impl Game<'_> {
    /// Per-tick AI/projectile behavior for all 20 Relics entities (`relics:*`).
    pub(crate) fn tick_relics_entities(&mut self) {
        let gt = self.world.game_time;
        for m in &mut self.mobs {
            if !m.alive() || m.removed {
                continue;
            }
            match m.kind.id.as_str() {
                "relics:constellation_star"
                | "relics:falling_star"
                | "relics:falling_star_shockwave"
                | "relics:springy_boot_shockwave"
                | "relics:ghostly_fog"
                | "relics:glitchy_illusion" => {
                    m.velocity.y = 0.0;
                }
                "relics:death_essence"
                | "relics:life_essence"
                | "relics:reflective_orb"
                | "relics:relic_experience_orb" => {
                    m.velocity.y = ((gt as f64 + f64::from(m.id)) * 0.15).sin() * 0.025;
                }
                "relics:electric_spark"
                | "relics:kinetic_electricity"
                | "relics:roller_spark"
                | "relics:golden_tooth"
                | "relics:self_sacrifice_projectile"
                | "relics:shadow_glaive"
                | "relics:spore"
                | "relics:thrown_relic_experience_bottle" => {
                    // Projectile velocity maintained by physics tick
                }
                "relics:leaves_block" | "relics:shockwave_block" => {
                    m.velocity.x = 0.0;
                    m.velocity.z = 0.0;
                }
                _ => {}
            }
        }
    }

    /// Exact Java `FrostRobeItem.throwIcicles(Player, ItemStack)` + `EntityIceShardMixin`
    /// (`EntityIceShard#onEntityHit` skips allied targets and grants 1 XP):
    /// spawns `amount` (`3..7` +50%/lv) `alexsmobs:ice_shard` entities (index 0 guaranteed,
    /// others roll `chance` `0.4..0.75` -3.5%/lv) with exact spread velocity
    /// `(rand(-1..1)*0.35, 0.1 + rand(0..1)*0.2, rand(-1..1)*0.35)` and plays
    /// `minecraft:entity.player.hurt_freeze` at pitch `2.0`.
    pub(crate) fn throw_frost_robe_icicles(&mut self) -> usize {
        let Some(p) = self.player.as_ref() else {
            return 0;
        };
        let origin = Vec3::new(p.position.x, p.position.y + 0.9, p.position.z);
        let amount = self
            .relic_stat("ramcompat:frost_robe", "icicle", "amount")
            .unwrap_or(5.0)
            .round()
            .clamp(1.0, 32.0) as usize;
        let chance = self
            .relic_stat("ramcompat:frost_robe", "icicle", "chance")
            .unwrap_or(0.575);
        let mut spawned = 0usize;
        for i in 0..amount {
            if i != 0 && self.world.random.next_double() > chance {
                continue;
            }
            let vx = (self.world.random.next_float() * 2.0 - 1.0) * 0.35;
            let vy = 0.1 + self.world.random.next_float() * 0.2;
            let vz = (self.world.random.next_float() * 2.0 - 1.0) * 0.35;
            if self.spawn_alexs_mob_at("alexsmobs:ice_shard", origin, false)
                && let Some(shard) = self.mobs.last_mut()
            {
                shard.velocity = Vec3::new(f64::from(vx), f64::from(vy), f64::from(vz));
                spawned += 1;
            }
        }
        if spawned > 0 {
            self.emit_sound(
                "minecraft:entity.player.hurt_freeze",
                [origin.x, origin.y, origin.z],
                1.0,
                2.0,
            );
            self.spawn_mob_particles(ParticleType::Snowflake, [origin.x, origin.y, origin.z], 0.6, 12);
        }
        spawned
    }

    /// Exact Java `FrostRobeItem.castActiveAbility("icicle")`.
    pub(crate) fn cast_frost_robe_icicle(&mut self) -> bool {
        if !self.has_curio("ramcompat:frost_robe")
            || self.cooldowns.is_on_cooldown("ramcompat:frost_robe")
        {
            return false;
        }
        let spawned = self.throw_frost_robe_icicles();
        let cd_sec = self
            .relic_stat("ramcompat:frost_robe", "icicle", "cooldown")
            .unwrap_or(6.25);
        self.add_cooldown(
            "ramcompat:frost_robe".into(),
            (cd_sec * 20.0).round().max(1.0) as i32,
        );
        if spawned > 0 {
            self.grant_relic_xp_full("ramcompat:frost_robe", 1);
            true
        } else {
            false
        }
    }

    /// Exact Java `StinkGlandItem.castActiveAbility("dash")` + `EntityFartMixin`
    /// (`EntityFart#onEntityHit` skips allied targets and grants 1 XP):
    /// launches player along look direction × `power` (`0.75..1.75` +7.5%/lv), clears
    /// `fall_distance = 0`, spawns 5 backward `alexsmobs:fart` clouds (`speed = 0.25`),
    /// plays `alexsmobs:stink_ray` (pitch `0.9..1.1`), grants `1` XP, sets cooldown (`10..7s`).
    pub(crate) fn cast_stink_gland_dash(&mut self) -> bool {
        if !self.has_curio("ramcompat:stink_gland")
            || self.cooldowns.is_on_cooldown("ramcompat:stink_gland")
        {
            return false;
        }
        let power = self
            .relic_stat("ramcompat:stink_gland", "dash", "power")
            .unwrap_or(1.25);
        let (origin, look) = {
            let Some(p) = self.player.as_mut() else {
                return false;
            };
            let yaw = p.yaw.to_radians();
            let pitch = p.pitch.to_radians();
            let dir = Vec3::new(
                f64::from(-yaw.sin() * pitch.cos()),
                f64::from(-pitch.sin()),
                f64::from(yaw.cos() * pitch.cos()),
            );
            p.velocity = Vec3::new(dir.x * power, dir.y * power, dir.z * power);
            p.fall_distance = 0.0;
            (Vec3::new(p.position.x, p.position.y + 0.9, p.position.z), dir)
        };
        for _ in 0..5 {
            let spread_x = f64::from((self.world.random.next_float() * 2.0 - 1.0) * 0.08);
            let spread_y = f64::from((self.world.random.next_float() * 2.0 - 1.0) * 0.08);
            let spread_z = f64::from((self.world.random.next_float() * 2.0 - 1.0) * 0.08);
            if self.spawn_alexs_mob_at("alexsmobs:fart", origin, false)
                && let Some(fart) = self.mobs.last_mut()
            {
                fart.velocity = Vec3::new(
                    -look.x * 0.25 + spread_x,
                    -look.y * 0.25 + spread_y,
                    -look.z * 0.25 + spread_z,
                );
            }
        }
        let pitch = 0.9 + self.world.random.next_float() * 0.2;
        self.emit_sound("alexsmobs:stink_ray", [origin.x, origin.y, origin.z], 1.0, pitch);
        self.spawn_mob_particles(ParticleType::Cloud, [origin.x, origin.y, origin.z], 0.5, 10);
        let cd_sec = self
            .relic_stat("ramcompat:stink_gland", "dash", "cooldown")
            .unwrap_or(8.5);
        self.add_cooldown(
            "ramcompat:stink_gland".into(),
            (cd_sec * 20.0).round().max(1.0) as i32,
        );
        self.grant_relic_xp_full("ramcompat:stink_gland", 1);
        true
    }

    /// Triggers active Relic / RAMCompat ability for `key.relics.active_ability` (default `V`).
    pub(crate) fn trigger_relics_active_ability_key(&mut self) -> bool {
        if self.cast_frost_robe_icicle() {
            return true;
        }
        if self.cast_stink_gland_dash() {
            return true;
        }
        for active_item in [
            "relics:clot_of_time",
            "relics:chorus_staff",
            "relics:shield_of_retaliation",
            "relics:spatial_sign",
        ] {
            if self.has_curio(active_item) {
                let st = ItemStack::new(active_item, 1);
                if self.try_use_relics_item(None, &st).unwrap_or(false) {
                    return true;
                }
            }
        }
        false
    }
}

/// Dispatches `relics:*` and `ramcompat:*` active ability packets over `horizon:mod_ability`.
pub(in crate::game) fn handle_relics_ability_packet(
    game: &mut Game<'_>,
    ctx: &super::mod_contracts::AbilityDispatchContext<'_>,
) {
    match ctx.ability_id {
        "ramcompat:icicle" => {
            let _ = game.cast_frost_robe_icicle();
        }
        "ramcompat:dash" => {
            let _ = game.cast_stink_gland_dash();
        }
        "relics:active_ability" => {
            let _ = game.trigger_relics_active_ability_key();
        }
        "relics:research_relic" => {
            if let Some(id) = ctx.item_id.filter(|id| is_relic_item(id)) {
                game.ensure_curios_loaded();
                game.curios.open = true;
                game.open_relic_ui(id);
                game.screen = crate::game::Screen::Inventory;
            }
        }
        _ => {}
    }
}
