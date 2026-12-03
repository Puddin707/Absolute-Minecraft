//! Native in-engine implementation of Artifacts mod for Absolute Minecraft.
//! Hooks into Curios (30 slots) for all 48 Artifacts, Mimic mob spawning & drops,
//! and underground Campsite worldgen.

use super::*;
use crate::game::{Dim, Fluid, Game, Hit};
use horizon_client::effects::EffectInstance;
use horizon_client::items::ItemStack;
use horizon_client::particles::ParticleType;

#[derive(Default)]
pub(crate) struct ArtifactsState {
    pub was_in_air: bool,
    pub used_double_jump: bool,
    pub prev_sneaking: bool,
    pub prev_hurt_cooldown: i32,
    pub chorus_cooldown: i32,
}

impl Game<'_> {
    pub(crate) fn try_use_artifacts_item(
        &mut self,
        block_hit: Option<&Hit>,
        stack: &ItemStack,
    ) -> crate::Result<bool> {
        if &*stack.item == "artifacts:mimic_spawn_egg" {
            let Some(hit) = block_hit else {
                return Ok(false);
            };
            let sp = hit.beside();
            let pos = Vec3::new(sp[0] as f64 + 0.5, sp[1] as f64 + 0.05, sp[2] as f64 + 0.5);
            if self.spawn_alexs_mob_at("artifacts:mimic", pos, false) {
                self.emit_sound(
                    "minecraft:entity.zombie.ambient",
                    [pos.x, pos.y, pos.z],
                    0.8,
                    0.9,
                );
                self.swing_arm();
                if !self.creative {
                    self.consume_held();
                }
                return Ok(true);
            }
            return Ok(false);
        }

        if &*stack.item == "artifacts:everlasting_beef" || &*stack.item == "artifacts:eternal_steak"
        {
            if self.cooldowns.is_on_cooldown(&stack.item) {
                return Ok(true);
            }
            let cooked = &*stack.item == "artifacts:eternal_steak";
            let (food, sat) = if cooked { (8, 12.8f32) } else { (3, 1.8f32) };
            let mut pat = None;
            if let Some(p) = self.player.as_mut() {
                p.health.food.food = (p.health.food.food + food).min(20);
                p.health.food.saturation =
                    (p.health.food.saturation + sat).min(p.health.food.food as f32);
                pat = Some([p.position.x, p.position.y + 1.0, p.position.z]);
            }
            self.add_cooldown(
                stack.item.clone(),
                (300 - (i32::from(self.relic_level(&stack.item)) - 1) * 20).max(100),
            );
            self.add_relic_xp(&stack.item, 15);
            if let Some(at) = pat {
                self.emit_sound("minecraft:entity.player.burp", at, 0.7, 1.0);
            }
            self.swing_arm();
            self.award_stat("used", &stack.item, 1);
            return Ok(true);
        }

        // Quick-equip any Artifact into an empty Curios slot on right-click
        if stack.item.starts_with("artifacts:") && &*stack.item != "artifacts:mimic_spawn_egg" {
            self.ensure_curios_loaded();
            if let Some(empty_idx) = self.curios.slots.iter().position(|s| s.is_none()) {
                let mut eq = stack.clone();
                eq.count = 1;
                self.curios.slots[empty_idx] = Some(eq);
                self.save_curios_to_disk();
                if !self.creative {
                    self.consume_held();
                }
                if let Some(p) = self.player.as_ref() {
                    let at = [p.position.x, p.position.y + 1.0, p.position.z];
                    self.emit_sound("minecraft:item.armor.equip_generic", at, 0.8, 1.1);
                }
                self.swing_arm();
                return Ok(true);
            }
        }

        Ok(false)
    }

    pub(crate) fn tick_artifacts(&mut self) -> crate::Result<()> {
        self.ensure_curios_loaded();
        if self.artifacts.chorus_cooldown > 0 {
            self.artifacts.chorus_cooldown -= 1;
        }

        let Some(p) = self.player.as_ref() else {
            return Ok(());
        };
        let ppos = p.position;
        let on_ground = p.ground.on_ground;
        let hurt_cd = p.health.hurt.cooldown as i32;
        let cur_hp = p.health.health();
        let sneaking = self.keys.held(Mapping::Sneak);
        let jumping = self.keys.held(Mapping::Jump);
        let sprinting = self.keys.held(Mapping::Sprint);

        let bx = ppos.x.floor() as i32;
        let by = ppos.y.floor() as i32;
        let bz = ppos.z.floor() as i32;
        let feet_fluid = self.res.facts().get(self.world.block(bx, by, bz)).fluid;
        let below_fluid = self
            .res
            .facts()
            .get(self.world.block(bx, (ppos.y - 0.2).floor() as i32, bz))
            .fluid;
        let in_water = feet_fluid == Fluid::Water;
        let in_lava = feet_fluid == Fluid::Lava || below_fluid == Fluid::Lava;

        let tier = |lvl: u8| -> i32 {
            if lvl >= 7 {
                2
            } else if lvl >= 4 {
                1
            } else {
                0
            }
        };

        // Reliquified Artifacts: passive XP gain every 5s for equipped Artifacts & Relics
        if self.world.game_time % 100 == 0 {
            let equipped: Vec<String> = self
                .curios
                .slots
                .iter()
                .filter_map(|s| s.as_ref().map(|st| st.item.to_string()))
                .filter(|id| id.starts_with("artifacts:") || id.starts_with("relics:"))
                .collect();
            for id in equipped {
                self.add_relic_xp(&id, 5);
            }
        }

        if self.has_curio("artifacts:snorkel") {
            self.potions
                .effects
                .add(EffectInstance::new("water_breathing", 25, 0).with_flags(false, false));
        }
        if self.has_curio("artifacts:night_vision_goggles") {
            self.potions
                .effects
                .add(EffectInstance::new("night_vision", 240, 0).with_flags(false, false));
        }
        if self.has_curio("artifacts:charm_of_sinking") {
            self.potions
                .effects
                .add(EffectInstance::new("conduit_power", 25, 0).with_flags(false, false));
            self.potions
                .effects
                .add(EffectInstance::new("water_breathing", 25, 0).with_flags(false, false));
        }
        if self.has_curio("artifacts:scarf_of_invisibility") {
            self.potions
                .effects
                .add(EffectInstance::new("invisibility", 25, 0).with_flags(false, false));
        }
        if self.has_curio("artifacts:crystal_heart") {
            let amp = 2 + tier(self.relic_level("artifacts:crystal_heart"));
            self.potions
                .effects
                .add(EffectInstance::new("health_boost", 40, amp).with_flags(false, false));
        }
        if self.has_curio("artifacts:bunny_hoppers") {
            let amp = 1 + tier(self.relic_level("artifacts:bunny_hoppers"));
            self.potions
                .effects
                .add(EffectInstance::new("jump_boost", 25, amp).with_flags(false, false));
        }
        if self.has_curio("artifacts:running_shoes") && sprinting {
            let amp = 1 + tier(self.relic_level("artifacts:running_shoes"));
            self.potions
                .effects
                .add(EffectInstance::new("speed", 25, amp).with_flags(false, false));
        }
        if self.has_curio("artifacts:flippers") && in_water {
            self.potions
                .effects
                .add(EffectInstance::new("dolphins_grace", 25, 0).with_flags(false, false));
        }
        if self.has_curio("artifacts:digging_claws")
            || self.has_curio("artifacts:feral_claws")
            || self.has_curio("artifacts:onion_ring")
        {
            let lvl = self
                .relic_level("artifacts:digging_claws")
                .max(self.relic_level("artifacts:feral_claws"));
            self.potions
                .effects
                .add(EffectInstance::new("haste", 25, tier(lvl)).with_flags(false, false));
        }
        if self.has_curio("artifacts:power_glove") {
            let amp = tier(self.relic_level("artifacts:power_glove"));
            self.potions
                .effects
                .add(EffectInstance::new("strength", 25, amp).with_flags(false, false));
        }
        if self.has_curio("artifacts:lucky_scarf")
            || self.has_curio("artifacts:novelty_drinking_hat")
            || self.has_curio("artifacts:anglers_hat")
            || self.has_curio("artifacts:superstitious_hat")
        {
            let amp = tier(self.relic_level("artifacts:lucky_scarf"));
            self.potions
                .effects
                .add(EffectInstance::new("luck", 25, amp).with_flags(false, false));
        }
        if self.has_curio("artifacts:villager_hat") {
            self.potions
                .effects
                .add(EffectInstance::new("hero_of_the_village", 25, 0).with_flags(false, false));
        }
        if self.has_curio("artifacts:obsidian_skull") && in_lava {
            self.potions
                .effects
                .add(EffectInstance::new("fire_resistance", 100, 0).with_flags(false, false));
        }
        if self.has_curio("artifacts:strider_shoes") && below_fluid == Fluid::Lava {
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
        if self.has_curio("artifacts:aqua_dashers")
            && sprinting
            && !sneaking
            && below_fluid == Fluid::Water
        {
            if let Some(pl) = self.player.as_mut() {
                if pl.velocity.y < 0.0 {
                    pl.velocity.y = 0.0;
                }
                pl.ground.on_ground = true;
            }
        }
        if self.has_curio("artifacts:snowshoes") {
            let gname = &*self
                .res
                .facts()
                .get(self.world.block(bx, (ppos.y - 0.2).floor() as i32, bz))
                .name;
            if gname.contains("snow") || gname.contains("ice") {
                self.potions
                    .effects
                    .add(EffectInstance::new("speed", 25, 0).with_flags(false, false));
            }
        }
        if self.has_curio("artifacts:rooted_boots") && (self.world.game_time % 80 == 0) {
            let gname = &*self
                .res
                .facts()
                .get(self.world.block(bx, (ppos.y - 0.2).floor() as i32, bz))
                .name;
            if matches!(
                gname,
                "minecraft:grass_block"
                    | "minecraft:dirt"
                    | "minecraft:moss_block"
                    | "minecraft:podzol"
            ) && let Some(pl) = self.player.as_mut()
                && pl.health.food.food < 20
            {
                pl.health.food.food = (pl.health.food.food + 1).min(20);
            }
        }

        if self.has_curio("artifacts:antidote_vessel") {
            self.potions.effects.list.retain(|e| {
                !matches!(
                    &*e.id,
                    "poison"
                        | "wither"
                        | "slowness"
                        | "weakness"
                        | "mining_fatigue"
                        | "hunger"
                        | "nausea"
                        | "blindness"
                )
            });
        }

        let holding_umbrella = self
            .held()
            .is_some_and(|s| &*s.item == "artifacts:umbrella")
            || self
                .offhand
                .as_ref()
                .is_some_and(|s| &*s.item == "artifacts:umbrella")
            || self.has_curio("artifacts:umbrella");
        if holding_umbrella && !on_ground {
            self.potions
                .effects
                .add(EffectInstance::new("slow_falling", 15, 0).with_flags(false, false));
        }

        if on_ground {
            self.artifacts.was_in_air = false;
            self.artifacts.used_double_jump = false;
        } else if !jumping {
            self.artifacts.was_in_air = true;
        } else if self.artifacts.was_in_air
            && !self.artifacts.used_double_jump
            && self.has_curio("artifacts:cloud_in_a_bottle")
        {
            self.artifacts.used_double_jump = true;
            let boost = match tier(self.relic_level("artifacts:cloud_in_a_bottle")) {
                2 => 0.60,
                1 => 0.52,
                _ => 0.45,
            };
            if let Some(pl) = self.player.as_mut() {
                pl.velocity.y = boost;
            }
            self.add_relic_xp("artifacts:cloud_in_a_bottle", 10);
            self.spawn_mob_particles(ParticleType::Cloud, [ppos.x, ppos.y, ppos.z], 0.4, 12);
            self.emit_sound(
                "minecraft:entity.ender_dragon.flap",
                [ppos.x, ppos.y, ppos.z],
                0.5,
                1.4,
            );
        } else if self.has_curio("artifacts:helium_flamingo") {
            self.potions
                .effects
                .add(EffectInstance::new("slow_falling", 10, 0).with_flags(false, false));
        }

        if sneaking && !self.artifacts.prev_sneaking && self.has_curio("artifacts:whoopee_cushion")
        {
            self.emit_sound(
                "minecraft:entity.puffer_fish.blow_up",
                [ppos.x, ppos.y, ppos.z],
                0.9,
                0.6,
            );
            self.spawn_mob_particles(ParticleType::Cloud, [ppos.x, ppos.y + 0.3, ppos.z], 0.25, 6);
        }
        self.artifacts.prev_sneaking = sneaking;

        if self.has_curio("artifacts:universal_attractor") {
            let max_d2 = match tier(self.relic_level("artifacts:universal_attractor")) {
                2 => 196.0,
                1 => 100.0,
                _ => 49.0,
            };
            for item in &mut self.dropped {
                let dx = ppos.x - item.position.x;
                let dy = (ppos.y + 0.75) - item.position.y;
                let dz = ppos.z - item.position.z;
                let d2 = dx * dx + dy * dy + dz * dz;
                if d2 > 0.25 && d2 < max_d2 {
                    let inv = 0.12 / d2.sqrt();
                    item.velocity.x += dx * inv;
                    item.velocity.y += dy * inv;
                    item.velocity.z += dz * inv;
                }
            }
            for orb in &mut self.orbs {
                let dx = ppos.x - orb.position.x;
                let dy = (ppos.y + 0.75) - orb.position.y;
                let dz = ppos.z - orb.position.z;
                let d2 = dx * dx + dy * dy + dz * dz;
                if d2 > 0.25 && d2 < 81.0 {
                    let inv = 0.14 / d2.sqrt();
                    orb.velocity.x += dx * inv;
                    orb.velocity.y += dy * inv;
                    orb.velocity.z += dz * inv;
                }
            }
        }

        if self.artifacts.chorus_cooldown == 0
            && (ppos.y < -60.0 || cur_hp <= 2.0)
            && self.has_curio("artifacts:chorus_totem")
        {
            self.artifacts.chorus_cooldown = 200;
            self.potions
                .effects
                .add(EffectInstance::new("regeneration", 100, 1));
            self.potions
                .effects
                .add(EffectInstance::new("absorption", 100, 1));
            if let Some(pl) = self.player.as_mut() {
                pl.position.y = pl.position.y.max(68.0);
                pl.velocity = Vec3::ZERO;
            }
            self.emit_sound(
                "minecraft:item.chorus_fruit.teleport",
                [ppos.x, ppos.y, ppos.z],
                1.0,
                1.0,
            );
            self.spawn_mob_particles(
                ParticleType::Portal,
                [ppos.x, ppos.y + 1.0, ppos.z],
                0.8,
                24,
            );
        }

        if hurt_cd > 0
            && self.artifacts.prev_hurt_cooldown == 0
            && self.has_curio("artifacts:panic_necklace")
        {
            self.potions
                .effects
                .add(EffectInstance::new("speed", 160, 1));
        }
        self.artifacts.prev_hurt_cooldown = hurt_cd;

        Ok(())
    }

    /// Deterministically generates an underground Campsite cave room (with Mimic) in Overworld chunks.
    pub(in crate::game) fn generate_campsite_in_chunk(&mut self, key: (i32, i32)) {
        if self.dim != Dim::Overworld || self.remote.is_some() {
            return;
        }
        let (cx, cz) = key;
        let mut h = (cx as u64).wrapping_mul(0xD1B5_4A32_D192_ED03)
            ^ (cz as u64).wrapping_mul(0x94D0_49BB_1331_11EB)
            ^ (self.level.seed as u64);
        h ^= h >> 30;
        h = h.wrapping_mul(0xBF58_476D_1CE4_E5B9);
        h ^= h >> 27;
        h = h.wrapping_mul(0x94D0_49BB_1331_11EB);
        h ^= h >> 31;

        if !h.is_multiple_of(180) {
            return;
        }

        let bx = cx * 16 + 8;
        let by = -16 + ((h >> 8) % 48) as i32;
        let bz = cz * 16 + 8;

        let Some(air) = self.pack.assets.registry.default_state("minecraft:air") else {
            return;
        };
        let cobble = self
            .pack
            .assets
            .registry
            .default_state("minecraft:cobblestone");
        let lantern = self.pack.assets.registry.default_state("minecraft:lantern");
        let crafting = self
            .pack
            .assets
            .registry
            .default_state("minecraft:crafting_table");

        self.with_level(|b, level, ticks| {
            for dx in -2..=2 {
                for dz in -2..=2 {
                    if let Some(cs) = cobble {
                        b.set_block(
                            level,
                            ticks,
                            BlockPos::new(bx + dx, by - 1, bz + dz),
                            cs,
                            276,
                        );
                    }
                    for dy in 0..=2 {
                        b.set_block(
                            level,
                            ticks,
                            BlockPos::new(bx + dx, by + dy, bz + dz),
                            air,
                            276,
                        );
                    }
                }
            }
            if let Some(ls) = lantern {
                b.set_block(level, ticks, BlockPos::new(bx, by, bz), ls, 276);
            }
            if let Some(ct) = crafting {
                b.set_block(level, ticks, BlockPos::new(bx + 1, by, bz + 1), ct, 276);
            }
        });

        if (h >> 24) & 1 == 0 {
            let mimic_pos = Vec3::new(bx as f64 - 0.5, by as f64, bz as f64 - 0.5);
            if self.spawn_alexs_mob_at("artifacts:mimic", mimic_pos, false)
                && let Some(mimic) = self.mobs.last_mut()
            {
                let cardinal = (((h >> 26) % 4) as f32) * 90.0;
                mimic.yaw = cardinal;
                mimic.body_yaw = cardinal;
                mimic.head_yaw = cardinal;
                mimic.previous_yaw = cardinal;
                mimic.previous_body_yaw = cardinal;
                mimic.previous_head_yaw = cardinal;
                mimic.extra.flag = true; // MimicEntity.isDormant = true in Campsite
            }
        } else if let Some(chest_state) = self.pack.assets.registry.default_state("minecraft:chest")
        {
            let cpos = [bx - 1, by, bz - 1];
            self.with_level(|b, level, ticks| {
                b.set_block(
                    level,
                    ticks,
                    BlockPos::new(cpos[0], cpos[1], cpos[2]),
                    chest_state,
                    276,
                );
            });
            let mut chest = horizon_client::containers::BlockEntity::Chest(Default::default());
            let mut rolled = Vec::new();
            self.inject_artifacts_and_relics_chest_loot(
                "minecraft:chests/simple_dungeon",
                [cpos[0] as f64, cpos[1] as f64, cpos[2] as f64],
                &mut rolled,
            );
            let slots = chest.slots_mut();
            for (idx, l) in rolled.into_iter().take(slots.len()).enumerate() {
                slots[idx] = Some(ItemStack::new(&l.item, l.count.max(1) as u32));
            }
            self.world
                .block_entities
                .insert((cpos[0], cpos[1], cpos[2]), chest);
        }
    }

    /// Injects Artifacts & Relics into vanilla structure chests (just like Java LootTableLoadEvent / GLM).
    pub(in crate::game) fn inject_artifacts_and_relics_chest_loot(
        &self,
        table: &str,
        origin: [f64; 3],
        drops: &mut Vec<horizon_world::loot::LootStack>,
    ) {
        if !table.starts_with("minecraft:chests/") {
            return;
        }
        let mut h = (origin[0].floor() as i64 as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15)
            ^ (origin[1].floor() as i64 as u64).wrapping_mul(0xBF58_476D_1CE4_E5B9)
            ^ (origin[2].floor() as i64 as u64).wrapping_mul(0x94D0_49BB_1331_11EB)
            ^ (self.level.seed as u64);
        for b in table.bytes() {
            h = h.rotate_left(5) ^ u64::from(b);
        }
        h ^= h >> 30;
        h = h.wrapping_mul(0xBF58_476D_1CE4_E5B9);
        h ^= h >> 27;

        let art_pool: &[&str] = if table.contains("nether") || table.contains("bastion") {
            &[
                "artifacts:obsidian_skull",
                "artifacts:fire_gauntlet",
                "artifacts:flame_pendant",
                "artifacts:strider_shoes",
                "artifacts:withered_bracelet",
                "artifacts:power_glove",
                "artifacts:vampiric_glove",
            ]
        } else if table.contains("end_city") {
            &[
                "artifacts:chorus_totem",
                "artifacts:warp_drive",
                "artifacts:helium_flamingo",
                "artifacts:cloud_in_a_bottle",
                "artifacts:scarf_of_invisibility",
                "artifacts:eternal_steak",
            ]
        } else if table.contains("buried_treasure")
            || table.contains("shipwreck")
            || table.contains("underwater")
        {
            &[
                "artifacts:snorkel",
                "artifacts:flippers",
                "artifacts:aqua_dashers",
                "artifacts:charm_of_sinking",
                "artifacts:anglers_hat",
                "artifacts:lucky_scarf",
            ]
        } else if table.contains("igloo") || table.contains("snowy") {
            &[
                "artifacts:snowshoes",
                "artifacts:scarf_of_invisibility",
                "artifacts:plastic_drinking_hat",
                "artifacts:antidote_vessel",
            ]
        } else {
            &[
                "artifacts:cloud_in_a_bottle",
                "artifacts:running_shoes",
                "artifacts:bunny_hoppers",
                "artifacts:digging_claws",
                "artifacts:feral_claws",
                "artifacts:pocket_piston",
                "artifacts:universal_attractor",
                "artifacts:crystal_heart",
                "artifacts:night_vision_goggles",
                "artifacts:cross_necklace",
                "artifacts:panic_necklace",
                "artifacts:shock_pendant",
                "artifacts:thorn_pendant",
                "artifacts:kitty_slippers",
                "artifacts:steadfast_spikes",
                "artifacts:rooted_boots",
                "artifacts:umbrella",
                "artifacts:everlasting_beef",
                "artifacts:pickaxe_heater",
                "artifacts:golden_hook",
                "artifacts:villager_hat",
                "artifacts:superstitious_hat",
                "artifacts:cowboy_hat",
                "artifacts:novelty_drinking_hat",
                "artifacts:onion_ring",
                "artifacts:charm_of_shrinking",
                "artifacts:whoopee_cushion",
            ]
        };

        let rel_pool: &[&str] = if table.contains("nether") || table.contains("bastion") {
            &[
                "relics:bastion_ring",
                "relics:magma_walker",
                "relics:blazing_flask",
                "relics:rage_glove",
                "relics:holy_locket",
            ]
        } else if table.contains("end_city") {
            &[
                "relics:chorus_inhibitor",
                "relics:elytra_booster",
                "relics:enders_hand",
                "relics:spatial_sign",
                "relics:shadow_glaive",
            ]
        } else if table.contains("buried_treasure")
            || table.contains("shipwreck")
            || table.contains("underwater")
        {
            &[
                "relics:amphibian_boot",
                "relics:aqua_walker",
                "relics:drowned_belt",
                "relics:jellyfish_necklace",
            ]
        } else if table.contains("igloo") || table.contains("snowy") {
            &[
                "relics:ice_breaker",
                "relics:ice_skates",
                "relics:wool_mitten",
            ]
        } else {
            &[
                "relics:arrow_quiver",
                "relics:horse_flute",
                "relics:hunter_belt",
                "relics:leather_belt",
                "relics:midnight_robe",
                "relics:reflection_necklace",
                "relics:roller_skates",
                "relics:spore_sack",
                "relics:springy_boot",
                "relics:infinity_ham",
                "relics:spatial_sign",
            ]
        };

        let make_loot = |id: &str, count: i32| horizon_world::loot::LootStack {
            item: id.to_owned(),
            count,
            damage: 0,
            enchantments: Vec::new(),
            potion: None,
            map: false,
            exploration: None,
            ominous_amplifier: None,
            stew_effects: Vec::new(),
            names: Vec::new(),
            components: Vec::new(),
        };

        // ~35% chance for an Artifact, ~35% chance for a Relic, ~40% chance for Relic XP Bottle
        if (h % 100) < 35 && !art_pool.is_empty() {
            let pick = art_pool[((h >> 8) as usize) % art_pool.len()];
            drops.push(make_loot(pick, 1));
        }
        if ((h >> 16) % 100) < 35 && !rel_pool.is_empty() {
            let pick = rel_pool[((h >> 24) as usize) % rel_pool.len()];
            drops.push(make_loot(pick, 1));
        }
        if ((h >> 32) % 100) < 40 {
            drops.push(make_loot(
                "relics:relic_experience_bottle",
                1 + ((h >> 40) % 3) as i32,
            ));
        }
    }
}
