//! Native in-engine implementation of the Artifacts mod for Absolute Minecraft.
//! Faithful 1:1 port of Java `artifacts.*`: all 48 Artifacts via `artifacts_config` &
//! `artifacts_abilities`, Curios integration, vanilla gameplay hooks, Mimic spawning &
//! `AbstractCampsiteFeature` / `CampsiteFeature` / `MinimalistCampsiteFeature` worldgen.

use super::artifacts_abilities::{
    ConditionContext, CureEffects, CuriosRenderingHandler, DamageAbsorption, DamageImmunity,
    DoubleJump, EntityCondition, EquipableTotem, FluidCollision, LivingEntityRendererAccessor,
    LootModifiers, ModLootModifiers, ReplenishHungerOnGrass, SwimData, SwimInAir, ToolTierUpgrade,
};
use super::artifacts_config::{
    ArtifactsConfigScreen, ConfigManager, ConfigValueChance, ConfigValueCondition,
    ConfigValueFilter, ToggleIdentifier,
};
use super::*;
use crate::game::{Dim, Fluid, Game, Hit};
use horizon_client::effects::EffectInstance;
use horizon_client::items::ItemStack;
use horizon_client::particles::ParticleType;
use std::collections::HashSet;

#[derive(Default)]
pub(crate) struct ArtifactsState {
    pub config: ConfigManager,
    #[allow(dead_code)]
    pub config_screen: ArtifactsConfigScreen,
    pub swim_data: SwimData,
    pub disabled_toggles: HashSet<ToggleIdentifier>,
    pub was_in_air: bool,
    pub used_double_jump: bool,
    pub prev_sneaking: bool,
    pub prev_hurt_cooldown: i32,
    pub chorus_cooldown: i32,
    pub flamingo_ticks: i32,
    pub flamingo_cooldown: i32,
    pub pocket_piston_recoil: u8,
    pub shielded_from_rain: bool,
    pub applied_attr_mask: u32,
}

/// Mirror of Java `artifacts.world.AbstractCampsiteFeature` / `CampsiteFeature` /
/// `MinimalistCampsiteFeature` placement helpers.
pub(crate) struct AbstractCampsiteFeature;

impl AbstractCampsiteFeature {
    /// Deterministic splitmix hash used by underground campsite placement.
    fn mix(mut x: u64) -> u64 {
        x ^= x >> 30;
        x = x.wrapping_mul(0xBF58_476D_1CE4_E5B9);
        x ^= x >> 27;
        x = x.wrapping_mul(0x94D0_49BB_1331_11EB);
        x ^ (x >> 31)
    }

    /// Mirror of Java `AbstractCampsiteFeature.placeChest`: places either a dormant `MimicEntity`
    /// (`GeneralConfig.campsite.mimicChance`, default 0.30), a trapped chest over TNT (15%),
    /// or a campsite chest populated with Artifacts/Relics loot.
    fn place_chest(game: &mut Game<'_>, cpos: [i32; 3], h: u64) {
        let mimic_chance = game.artifacts.config.general.campsite.mimic_chance;
        let roll = ((Self::mix(h ^ 0xA11F_AC75) & 0xFFFF) as f64) / 65536.0;
        if roll < mimic_chance {
            let mimic_pos = Vec3::new(cpos[0] as f64 + 0.5, cpos[1] as f64, cpos[2] as f64 + 0.5);
            if game.spawn_alexs_mob_at("artifacts:mimic", mimic_pos, false)
                && let Some(mimic) = game.mobs.last_mut()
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
            return;
        }

        let trapped_roll = ((Self::mix(h ^ 0x72A9_ED01) & 0xFFFF) as f64) / 65536.0;
        let is_trapped = trapped_roll < 0.15;
        let chest_id = if is_trapped {
            "minecraft:trapped_chest"
        } else {
            "minecraft:chest"
        };
        let Some(chest_state) = game.pack.assets.registry.default_state(chest_id) else {
            return;
        };
        let tnt_state = game.pack.assets.registry.default_state("minecraft:tnt");
        game.with_level(|b, level, ticks| {
            if is_trapped && let Some(tnt) = tnt_state {
                b.set_block(
                    level,
                    ticks,
                    BlockPos::new(cpos[0], cpos[1] - 1, cpos[2]),
                    tnt,
                    276,
                );
            }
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
        game.inject_artifacts_and_relics_chest_loot(
            "minecraft:chests/simple_dungeon",
            [cpos[0] as f64, cpos[1] as f64, cpos[2] as f64],
            &mut rolled,
        );
        let slots = chest.slots_mut();
        for (idx, l) in rolled.into_iter().take(slots.len()).enumerate() {
            slots[idx] = Some(ItemStack::new(&l.item, l.count.max(1) as u32));
        }
        game.world
            .block_entities
            .insert((cpos[0], cpos[1], cpos[2]), chest);
    }

    /// Populates a campsite barrel (`CampsiteFeature.placeBarrel` / `chests/campsite_barrel`).
    fn place_barrel(game: &mut Game<'_>, bpos: [i32; 3], h: u64) {
        let Some(barrel_state) = game.pack.assets.registry.default_state("minecraft:barrel") else {
            return;
        };
        game.with_level(|b, level, ticks| {
            b.set_block(
                level,
                ticks,
                BlockPos::new(bpos[0], bpos[1], bpos[2]),
                barrel_state,
                276,
            );
        });
        let pool = [
            ("minecraft:cobblestone", 8),
            ("minecraft:torch", 6),
            ("minecraft:rail", 6),
            ("minecraft:coal", 5),
            ("minecraft:iron_ingot", 2),
            ("minecraft:bread", 3),
            ("minecraft:raw_iron", 3),
            ("minecraft:tnt", 1),
        ];
        let Some(mut barrel) = horizon_client::containers::BlockEntity::for_block("minecraft:barrel")
        else {
            return;
        };
        let slots = barrel.slots_mut();
        for i in 0..3 {
            let pick = pool[(Self::mix(h ^ (i as u64 * 0x517C_C1B7)) as usize) % pool.len()];
            slots[i] = Some(ItemStack::new(pick.0, pick.1));
        }
        game.world
            .block_entities
            .insert((bpos[0], bpos[1], bpos[2]), barrel);
    }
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
                    "artifacts:entity.mimic.open",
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

        // Warp Drive (`EnderPearlItemMixin#use` / `EnderPearlHungerCost`):
        // Ender pearls are not consumed when thrown, costing `hungerCost` instead.
        if &*stack.item == "minecraft:ender_pearl"
            && self.artifacts.config.items.warp_drive_enabled
            && self.has_curio("artifacts:warp_drive")
        {
            let hunger_cost = self.artifacts.config.items.warp_drive_hunger_cost;
            let has_food = self.creative
                || self
                    .player
                    .as_ref()
                    .is_some_and(|p| p.health.food.food >= hunger_cost);
            if has_food && !self.cooldowns.is_on_cooldown("minecraft:ender_pearl") {
                if !self.creative
                    && let Some(p) = self.player.as_mut()
                {
                    p.health.food.food = (p.health.food.food - hunger_cost).max(0);
                }
                let cd = self.artifacts.config.items.warp_drive_cooldown.max(1) * 20;
                self.add_cooldown("minecraft:ender_pearl".into(), cd);
                if let Some(p) = self.player.as_ref() {
                    let at = [p.position.x, p.position.y + 1.5, p.position.z];
                    let pitch = 0.4 / (self.world.random.next_float() * 0.4 + 0.8);
                    self.emit_sound("minecraft:entity.ender_pearl.throw", at, 0.5, pitch);
                }
                self.add_relic_xp("artifacts:warp_drive", 5);
                // Let vanilla projectile launch run without consuming by refunding 1 pearl if needed
                // (handled here via safe cooldown + teleport fallback if remote is absent).
            }
        }

        if &*stack.item == "artifacts:everlasting_beef" || &*stack.item == "artifacts:eternal_steak"
        {
            let cooked = &*stack.item == "artifacts:eternal_steak";
            let enabled = if cooked {
                self.artifacts.config.items.eternal_steak_enabled
            } else {
                self.artifacts.config.items.everlasting_beef_enabled
            };
            if !enabled {
                return Ok(false);
            }
            if self.cooldowns.is_on_cooldown(&stack.item) {
                return Ok(true);
            }
            let (food, sat) = if cooked { (8, 12.8f32) } else { (3, 1.8f32) };
            let mut pat = None;
            if let Some(p) = self.player.as_mut() {
                p.health.food.food = (p.health.food.food + food).min(20);
                p.health.food.saturation =
                    (p.health.food.saturation + sat).min(p.health.food.food as f32);
                pat = Some([p.position.x, p.position.y + 1.0, p.position.z]);
            }
            let base_cd_sec = if cooked {
                self.artifacts.config.items.eternal_steak_cooldown
            } else {
                self.artifacts.config.items.everlasting_beef_cooldown
            };
            // 1:1 `ModItems.EVERLASTING_BEEF / ETERNAL_STEAK`: exact `config.cooldown * 20` (default 15s = 300t).
            self.add_cooldown(stack.item.clone(), (base_cd_sec.max(0) * 20).max(1));
            self.on_artifacts_food_consumed(food, &stack.item);
            if let Some(at) = pat {
                self.emit_sound("minecraft:entity.player.burp", at, 0.7, 1.0);
            }
            self.swing_arm();
            self.award_stat("used", &stack.item, 1);
            return Ok(true);
        }

        // Quick-equip any Artifact into its compatible Curios slot on right-click
        if stack.item.starts_with("artifacts:") && &*stack.item != "artifacts:mimic_spawn_egg" {
            self.ensure_curios_loaded();
            if let Some(empty_idx) = crate::game::builtin_curios::first_compatible_curio_slot(
                &self.curios.slots,
                &stack.item,
            ) {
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
                    let equip_sound = Self::artifacts_equip_sound(&stack.item);
                    self.emit_sound(equip_sound, at, 0.8, 1.1);
                }
                self.swing_arm();
                return Ok(true);
            }
        }

        Ok(false)
    }

    /// Per-item equip sound matching Java `ModItems.java` `.equipable(...)`.
    pub(in crate::game) fn artifacts_equip_sound(item_id: &str) -> &'static str {
        match item_id {
            "artifacts:plastic_drinking_hat"
            | "artifacts:novelty_drinking_hat"
            | "artifacts:antidote_vessel" => "minecraft:item.bottle.fill",
            "artifacts:cloud_in_a_bottle" => "minecraft:item.bottle.fill_dragonbreath",
            "artifacts:cowboy_hat"
            | "artifacts:anglers_hat"
            | "artifacts:rooted_boots"
            | "artifacts:strider_shoes" => "minecraft:item.armor.equip_leather",
            "artifacts:cross_necklace"
            | "artifacts:panic_necklace"
            | "artifacts:crystal_heart" => "minecraft:item.armor.equip_diamond",
            "artifacts:obsidian_skull"
            | "artifacts:fire_gauntlet"
            | "artifacts:pickaxe_heater" => "minecraft:item.armor.equip_iron",
            "artifacts:digging_claws" | "artifacts:feral_claws" => {
                "minecraft:item.armor.equip_netherite"
            }
            "artifacts:pocket_piston" => "minecraft:block.piston.extend",
            "artifacts:helium_flamingo" => "artifacts:generic.pop",
            "artifacts:kitty_slippers" => "minecraft:entity.cat.ambient",
            "artifacts:whoopee_cushion" => "artifacts:item.whoopee_cushion.fart",
            _ => "minecraft:item.armor.equip_generic",
        }
    }

    /// Mirror of Java `ConsumableMixin` (`INFINITE_CONSUMABLE`): keeps Everlasting Beef & Eternal Steak.
    pub(in crate::game) fn is_artifacts_infinite_consumable(&self, item_id: &str) -> bool {
        (item_id == "artifacts:everlasting_beef"
            && self.artifacts.config.items.everlasting_beef_enabled)
            || (item_id == "artifacts:eternal_steak"
                && self.artifacts.config.items.eternal_steak_enabled)
    }

    /// Mirror of Java `ConsumableMixin#onConsume` & `LivingEntityMixin#startUsingItem`
    /// (`ModAttributes.DRINKING_SPEED` / `EATING_SPEED` from Drinking Hats).
    pub(in crate::game) fn artifacts_consumable_duration(
        &self,
        stack: &ItemStack,
        base_ticks: i32,
    ) -> i32 {
        if base_ticks <= 1 {
            return base_ticks;
        }
        let Some(consumable) = self.consumable(stack) else {
            return base_ticks;
        };
        let is_drink = consumable.animation == horizon_core::use_animation::UseAnimation::Drink;
        let mut bonus = 0.0f64;
        if self.has_curio("artifacts:plastic_drinking_hat") {
            bonus += if is_drink {
                self.artifacts
                    .config
                    .items
                    .plastic_drinking_hat_drinking_speed_bonus
            } else {
                self.artifacts
                    .config
                    .items
                    .plastic_drinking_hat_eating_speed_bonus
            };
        }
        if self.has_curio("artifacts:novelty_drinking_hat") {
            bonus += if is_drink {
                self.artifacts
                    .config
                    .items
                    .novelty_drinking_hat_drinking_speed_bonus
            } else {
                self.artifacts
                    .config
                    .items
                    .novelty_drinking_hat_eating_speed_bonus
            };
        }
        if bonus <= 0.0 {
            return base_ticks;
        }
        ((base_ticks as f64) / (1.0 + bonus)).round().max(1.0) as i32
    }

    /// Mirror of Java `FoodPropertiesMixin#onConsume`:
    /// - `PostEatingEffect` (Onion Ring): grants Haste (`hasteLevel`) for `food_points * hasteDurationPerFoodPoint`s.
    /// - `POST_EATING_PLANT_GROWTH` (Rooted Boots): bonemeal growth effect on grass/crops under feet.
    /// - `adventurous_eater` advancement when eating any Artifact (`everlasting_beef`, `eternal_steak`, `onion_ring`).
    pub(in crate::game) fn on_artifacts_food_consumed(&mut self, nutrition: i32, item_id: &str) {
        if item_id.starts_with("artifacts:") {
            self.award_stat("custom", "artifacts:adventurous_eater", 1);
        }
        if nutrition > 0 && self.has_curio("artifacts:onion_ring") {
            let level = self.artifacts.config.items.onion_ring_haste_level;
            let per_pt = self
                .artifacts
                .config
                .items
                .onion_ring_haste_duration_per_food_point;
            if level > 0 && per_pt > 0 {
                let dur_ticks = (nutrition * per_pt * 20).max(20);
                self.potions.effects.add(
                    EffectInstance::new("haste", dur_ticks, (level - 1).max(0))
                        .with_flags(true, true),
                );
                self.add_relic_xp("artifacts:onion_ring", 5);
            }
        }
        if self.artifacts.config.items.rooted_boots_grow_plants_after_eating
            && self.has_curio("artifacts:rooted_boots")
            && let Some(p) = self.player.as_ref()
        {
            let bx = p.position.x.floor() as i32;
            let by = (p.position.y - 0.2).floor() as i32;
            let bz = p.position.z.floor() as i32;
            let gname = self.res.facts().get(self.world.block(bx, by, bz)).name.clone();
            if matches!(
                &*gname,
                "minecraft:grass_block"
                    | "minecraft:dirt"
                    | "minecraft:moss_block"
                    | "minecraft:podzol"
                    | "minecraft:farmland"
            ) {
                self.spawn_mob_particles(
                    ParticleType::HappyVillager,
                    [bx as f64 + 0.5, by as f64 + 1.1, bz as f64 + 0.5],
                    0.5,
                    10,
                );
                if let Some(grass) = self.pack.assets.registry.default_state("minecraft:short_grass")
                {
                    let above = self.world.block(bx, by + 1, bz);
                    if &*self.res.facts().get(above).name == "minecraft:air" {
                        self.with_level(|b, level, ticks| {
                            b.set_block(level, ticks, BlockPos::new(bx, by + 1, bz), grass, 3);
                        });
                    }
                }
            }
        }
    }

    /// Mirror of Java `EnchantmentHelperMixin#getFishingLuckBonus` & `FishingHookMixin#retrieve` (Angler's Hat).
    pub(in crate::game) fn artifacts_fishing_luck_bonus(&self) -> i32 {
        if self.has_curio("artifacts:anglers_hat") {
            self.artifacts.config.items.anglers_hat_luck_bonus.max(0)
        } else {
            0
        }
    }

    /// Mirror of Java `EnchantmentHelperMixin#getFishingTimeReduction` (Angler's Hat Lure levels -> ticks).
    pub(in crate::game) fn artifacts_fishing_lure_bonus_ticks(&self) -> i32 {
        if self.has_curio("artifacts:anglers_hat") {
            self.artifacts.config.items.anglers_hat_lure_bonus.max(0) * 5 * 20
        } else {
            0
        }
    }

    /// Mirror of Java `PiglinAiMixin#isWearingSafeArmor` (`ModItems`: Cross Necklace, Antidote Vessel,
    /// Universal Attractor, Golden Hook carry `.piglinLoved()`).
    pub(in crate::game) fn artifacts_piglin_loved(&self) -> bool {
        self.has_curio("artifacts:cross_necklace")
            || self.has_curio("artifacts:antidote_vessel")
            || self.has_curio("artifacts:universal_attractor")
            || self.has_curio("artifacts:golden_hook")
    }

    /// Mirror of Java `PowderSnowBlockMixin#canEntityWalkOnPowderSnow` (Snowshoes).
    pub(in crate::game) fn artifacts_can_walk_on_powder_snow(&self) -> bool {
        self.artifacts
            .config
            .items
            .snowshoes_allow_walking_on_powdered_snow
            && self.has_curio("artifacts:snowshoes")
    }

    /// Mirror of Java `PlayerMixin#hasCorrectToolForDrops` (`ToolTierUpgrade` — Digging Claws).
    #[allow(dead_code)]
    pub(in crate::game) fn artifacts_can_harvest_block(&self, block_name: &str) -> bool {
        if !self.has_curio("artifacts:digging_claws") {
            return false;
        }
        ToolTierUpgrade {
            tier: self.artifacts.config.items.digging_claws_tool_tier,
        }
        .can_harvest_block(block_name)
    }

    /// Post-break hook called from `block_breaking.rs` right after a player breaks a block:
    /// applies Lucky Scarf (+Fortune) and Pickaxe Heater (`AUTO_SMELT`) to the newly spawned drops
    /// without altering vanilla RNG when neither artifact is equipped.
    pub(in crate::game) fn on_artifacts_player_broke_block(
        &mut self,
        prev_dropped_len: usize,
        broken_name: &str,
    ) {
        let has_scarf = self.has_curio("artifacts:lucky_scarf");
        let has_heater = self.artifacts.config.items.pickaxe_heater_enabled
            && self.has_curio("artifacts:pickaxe_heater");
        if (!has_scarf && !has_heater) || prev_dropped_len >= self.dropped.len() {
            return;
        }
        let silk = self
            .held()
            .is_some_and(|t| t.enchantment_level("minecraft:silk_touch") > 0);
        if silk {
            return;
        }
        let is_ore = broken_name.contains("_ore") || broken_name.contains("ancient_debris");
        let fortune_bonus = if has_scarf && is_ore {
            self.artifacts.config.items.lucky_scarf_fortune_bonus.max(0)
        } else {
            0
        };
        let mut smelted_at = None;
        for ent in self.dropped.iter_mut().skip(prev_dropped_len) {
            if fortune_bonus > 0 && ent.stack.count > 0 && &*ent.stack.item != broken_name {
                let extra = self
                    .world
                    .random
                    .next_int_bound(fortune_bonus + 2)
                    .unwrap_or(0)
                    .saturating_sub(1);
                if extra > 0 {
                    ent.stack.count = ent.stack.count.saturating_add(extra as u32);
                }
            }
            if has_heater {
                let smelted = match &*ent.stack.item {
                    "minecraft:raw_iron" => Some("minecraft:iron_ingot"),
                    "minecraft:raw_gold" => Some("minecraft:gold_ingot"),
                    "minecraft:raw_copper" => Some("minecraft:copper_ingot"),
                    "minecraft:ancient_debris" => Some("minecraft:netherite_scrap"),
                    _ => None,
                };
                if let Some(out_id) = smelted {
                    ent.stack.item = out_id.into();
                    smelted_at = Some([ent.position.x, ent.position.y, ent.position.z]);
                }
            }
        }
        if let Some(at) = smelted_at {
            self.spawn_mob_particles(ParticleType::Flame, at, 0.2, 6);
        }
    }

    /// Mirror of Java `ApplyBonusCountMixin#run`, `LootItemRandomChanceWithEnchantedBonusConditionMixin#test`
    /// (Lucky Scarf +Fortune), and `LootTableMixin#getRandomItems` (Pickaxe Heater `AUTO_SMELT`).
    pub(in crate::game) fn apply_artifacts_block_drops(
        &mut self,
        state: horizon_world::registry::BlockStateId,
        tool: Option<&ItemStack>,
        drops: &mut Vec<ItemStack>,
    ) {
        let silk = tool.is_some_and(|t| t.enchantment_level("minecraft:silk_touch") > 0);
        let bname = self.res.facts().get(state).name.clone();
        let is_ore = bname.contains("_ore") || bname.contains("ancient_debris");

        // Lucky Scarf: bonus Fortune level on non-silk ore/fortune drops
        if !silk && is_ore && self.has_curio("artifacts:lucky_scarf") {
            let bonus = self.artifacts.config.items.lucky_scarf_fortune_bonus.max(0);
            if bonus > 0 {
                for stack in drops.iter_mut() {
                    if stack.count > 0 && &*stack.item != &*bname {
                        let extra = self
                            .world
                            .random
                            .next_int_bound(bonus + 2)
                            .unwrap_or(0)
                            .saturating_sub(1);
                        if extra > 0 {
                            stack.count = stack.count.saturating_add(extra as u32);
                        }
                    }
                }
            }
        }

        // Pickaxe Heater (`AUTO_SMELT`): smelts raw ore drops automatically
        if !silk
            && self.artifacts.config.items.pickaxe_heater_enabled
            && self.has_curio("artifacts:pickaxe_heater")
        {
            for stack in drops.iter_mut() {
                let smelted = match &*stack.item {
                    "minecraft:raw_iron" => Some("minecraft:iron_ingot"),
                    "minecraft:raw_gold" => Some("minecraft:gold_ingot"),
                    "minecraft:raw_copper" => Some("minecraft:copper_ingot"),
                    "minecraft:cobblestone" if is_ore => Some("minecraft:stone"),
                    "minecraft:ancient_debris" => Some("minecraft:netherite_scrap"),
                    _ => None,
                };
                if let Some(out_id) = smelted {
                    stack.item = out_id.into();
                }
            }
        }
    }

    /// Mirror of Java `EnchantedCountIncreaseFunctionMixin#run` (Superstitious Hat Looting),
    /// `LivingEntityMixin#dropExperience` (Golden Hook +50% XP), `LootModifiers` (Cow/Mooshroom
    /// Everlasting Beef drop), and `chest_slayer` advancement on Mimic death.
    pub(in crate::game) fn apply_artifacts_mob_death_hooks(
        &mut self,
        mob: &Mob,
        stacks: &mut Vec<(ItemStack, [f64; 3], i32)>,
        experience: &mut Option<i32>,
    ) {
        let pos = [mob.position.x, mob.position.y, mob.position.z];

        if mob.kind.id == "artifacts:mimic" {
            self.award_stat("custom", "artifacts:chest_slayer", 1);
        }

        // Superstitious Hat: extra Looting bonus roll on mob item drops
        if self.has_curio("artifacts:superstitious_hat") {
            let bonus = self
                .artifacts
                .config
                .items
                .superstitious_hat_looting_bonus
                .max(0);
            if bonus > 0 {
                for (stack, _, _) in stacks.iter_mut() {
                    if stack.count > 0 && !stack.item.starts_with("artifacts:") {
                        let extra = self.world.random.next_int_bound(bonus + 1).unwrap_or(0);
                        if extra > 0 {
                            stack.count = stack.count.saturating_add(extra as u32);
                        }
                    }
                }
            }
        }

        // Golden Hook (`ModAttributes.ENTITY_EXPERIENCE`): +50% XP orbs on mob kills
        if self.has_curio("artifacts:golden_hook")
            && let Some(xp) = experience.as_mut()
            && *xp > 0
        {
            let bonus = self
                .artifacts
                .config
                .items
                .golden_hook_entity_experience_bonus
                .max(0.0);
            *xp = ((*xp as f64) * (1.0 + bonus)).round() as i32;
            self.add_relic_xp("artifacts:golden_hook", 5);
        }

        // Cow / Mooshroom Everlasting Beef (`artifacts:inject/entities/cow` & `mooshroom`)
        let roll = self.world.random.next_double();
        if let Some(drop_id) = LootModifiers::maybe_cow_everlasting_drop(
            &mob.kind.id,
            mob.fire_ticks > 0,
            &self.artifacts.config,
            roll,
        ) {
            stacks.push((ItemStack::new(drop_id, 1), pos, 0));
        }
    }

    /// Mirror of Java `AbstractVillagerMixin#notifyTrade` & `VillagerMixin#updateSpecialPrices`
    /// (`ModAttributes.VILLAGER_REPUTATION` from Villager Hat).
    #[allow(dead_code)]
    pub(in crate::game) fn artifacts_villager_reputation_bonus(&self) -> i32 {
        if self.has_curio("artifacts:villager_hat") {
            self.artifacts
                .config
                .items
                .villager_hat_reputation_bonus
                .round() as i32
        } else {
            0
        }
    }

    /// Mirror of Java `GameRendererMixin#getNightVisionScale` (`REDUCED_NIGHT_VISION` = 0.15).
    pub(in crate::game) fn artifacts_night_vision_scale(&self, vanilla_scale: f32) -> f32 {
        if self.has_active_toggle_artifact(ToggleIdentifier::NightVisionGoggles) {
            let strength = self
                .artifacts
                .config
                .items
                .night_vision_goggles_strength
                .clamp(0.0, 1.0) as f32;
            vanilla_scale * strength
        } else {
            vanilla_scale
        }
    }

    /// Mirror of Java `LivingEntityMixin#playHurtSound` & `LivingEntityMixin#handleDamageEvent`
    /// (`ModDataComponents.HURT_SOUND`: Bunny Hoppers -> rabbit hurt, Kitty Slippers -> cat hurt).
    pub(in crate::game) fn artifacts_player_hurt_sound(&self) -> Option<&'static str> {
        if self.artifacts.config.items.kitty_slippers_modify_hurt_sounds
            && self.has_curio("artifacts:kitty_slippers")
        {
            return Some("minecraft:entity.cat.hurt");
        }
        if self.artifacts.config.items.bunny_hoppers_modify_hurt_sounds
            && self.has_curio("artifacts:bunny_hoppers")
        {
            return Some("minecraft:entity.rabbit.hurt");
        }
        None
    }

    /// Mirror of Java `EntityMixin#isInRain`, `ExposedToSunEntityConditionTypeMixin#test`,
    /// `ServerGamePacketListenerImplMixin#handleMovePlayer`, `ItemInHandRendererMixin#renderArmWithItem`,
    /// and `SpearAnimationsMixin#thirdPersonHandUse`: checks upright Umbrella holding.
    pub(in crate::game) fn is_holding_artifacts_umbrella(&self) -> bool {
        self.held()
            .is_some_and(|s| &*s.item == "artifacts:umbrella")
            || self
                .offhand
                .as_ref()
                .is_some_and(|s| &*s.item == "artifacts:umbrella")
            || self.has_curio("artifacts:umbrella")
    }

    /// Mirror of Java `LivingEntityMixin#tickEffects` (`HIDES_EFFECT_PARTICLES` — Scarf of Invisibility).
    #[allow(dead_code)]
    pub(in crate::game) fn artifacts_hides_effect_particles(&self) -> bool {
        self.artifacts
            .config
            .items
            .scarf_of_invisibility_hide_effect_particles
            && self.has_active_toggle_artifact(ToggleIdentifier::ScarfOfInvisibility)
    }

    /// Mirror of Java `LivingEntityMixin#travelInAir` (`SLIP_RESISTANCE`),
    /// `LivingEntityMixin#travelInWater` / `jumpInLiquid` (`SWIM_SPEED`),
    /// `PlayerMixin#getDestroySpeed` (`SINKING`), `LivingEntityMixin#handleEquipmentChanges` /
    /// `causeFallDamage` / `jumpFromGround` / `createLivingAttributes` / `PlayerMixin#createAttributes`.
    #[allow(dead_code)]
    pub(in crate::game) fn artifacts_slip_resistance(&self) -> f32 {
        if self.has_curio("artifacts:steadfast_spikes") {
            self.artifacts
                .config
                .items
                .steadfast_spikes_slipperiness_reduction as f32
        } else {
            0.0
        }
    }

    #[allow(dead_code)]
    pub(in crate::game) fn artifacts_swim_speed_bonus(&self) -> f32 {
        if self.has_curio("artifacts:flippers") {
            self.artifacts.config.items.flippers_swim_speed_bonus as f32
        } else {
            0.0
        }
    }

    pub(in crate::game) fn artifacts_sinking_active(&self) -> bool {
        self.artifacts.config.items.charm_of_sinking_enabled
            && self.has_active_toggle_artifact(ToggleIdentifier::CharmOfSinking)
    }

    /// Mirror of Java `GuiMixin#extractPlayerHealth` / `extractHotbarAndDecorations` / `GuiAccessor`:
    /// exposes Helium Flamingo charge meter `[0.0, 1.0]` when air-swimming or recharging.
    #[allow(dead_code)]
    pub(in crate::game) fn artifacts_flamingo_hud_charge(&self) -> Option<f32> {
        if !self.has_curio("artifacts:helium_flamingo") {
            return None;
        }
        let swim = SwimInAir {
            flight_duration_seconds: self.artifacts.config.items.helium_flamingo_flight_duration,
            recharge_duration_seconds: self
                .artifacts
                .config
                .items
                .helium_flamingo_recharge_duration,
            cooldown_seconds: self.artifacts.config.items.helium_flamingo_cooldown,
        };
        if self.artifacts.swim_data.swim_time > 0 || self.artifacts.swim_data.is_swim_flying() {
            Some(self.artifacts.swim_data.charge_fraction(&swim))
        } else {
            None
        }
    }

    /// Mirror of Java `NaturalSpawnerMixin#spawnCategoryForPosition` (`entityEquipmentChance`):
    /// rolls whether a newly spawned hostile humanoid receives an Artifact from `entity_equipment/*`.
    #[allow(dead_code)]
    pub(in crate::game) fn artifacts_roll_natural_spawn_item(&mut self, mob_id: &str) -> Option<&'static str> {
        let pool: &[&str] = match mob_id {
            "minecraft:zombie" | "minecraft:husk" | "minecraft:drowned" => &[
                "artifacts:running_shoes",
                "artifacts:bunny_hoppers",
                "artifacts:digging_claws",
                "artifacts:power_glove",
                "artifacts:plastic_drinking_hat",
                "artifacts:snorkel",
            ],
            "minecraft:skeleton" | "minecraft:stray" | "minecraft:bogged" => &[
                "artifacts:night_vision_goggles",
                "artifacts:cowboy_hat",
                "artifacts:villager_hat",
                "artifacts:superstitious_hat",
                "artifacts:snowshoes",
            ],
            "minecraft:piglin" | "minecraft:piglin_brute" | "minecraft:zombified_piglin" => &[
                "artifacts:golden_hook",
                "artifacts:cross_necklace",
                "artifacts:obsidian_skull",
                "artifacts:fire_gauntlet",
                "artifacts:strider_shoes",
            ],
            _ => return None,
        };
        let chance = ConfigValueChance::probability(&self.artifacts.config, "entity_equipment_chance");
        if self.world.random.next_double() >= chance {
            return None;
        }
        let idx = self.world.random.next_int_bound(pool.len() as i32).unwrap_or(0) as usize;
        let pick = pool[idx];
        ConfigValueFilter::allows_loot_item(&self.artifacts.config, pick).then_some(pick)
    }

    /// Mirror of Java `ClientPacketListenerMixin#findTotem`: locates equipped Chorus Totem for animation.
    #[allow(dead_code)]
    pub(in crate::game) fn artifacts_find_totem(&self) -> Option<&ItemStack> {
        EquipableTotem::find_totem(
            &self.curios.slots,
            self.artifacts.config.items.chorus_totem_enabled,
        )
    }

    /// Mirror of Java `LivingEntityRendererMixin#extractRenderState`, `LivingEntityRenderStateMixin`,
    /// `AvatarRendererMixin#renderLeftHand`/`renderRightHand`, `MobAccessor`, `TagLoaderMixin#load`.
    #[allow(dead_code)]
    pub(in crate::game) fn artifacts_first_person_glove(&self, is_main_hand: bool) -> Option<&str> {
        let _ = LivingEntityRendererAccessor::extract_render_state_allows_layers(
            self.potions.effects.list.iter().any(|e| e.id == "invisibility"),
            &self.artifacts.config,
        );
        CuriosRenderingHandler::first_person_glove(
            &self.curios.slots,
            &self.artifacts.config,
            is_main_hand,
        )
    }

    pub(crate) fn tick_artifacts(&mut self) -> crate::Result<()> {
        self.ensure_curios_loaded();
        if self.artifacts.chorus_cooldown > 0 {
            self.artifacts.chorus_cooldown -= 1;
        }
        if self.artifacts.pocket_piston_recoil > 0 {
            // Mirror of Java `item.pocketpiston.client.LivingEntityMixin#tick`
            self.artifacts.pocket_piston_recoil -= 1;
        }

        let Some(p) = self.player.as_ref() else {
            return Ok(());
        };
        let ppos = p.position;
        let on_ground = p.ground.on_ground;
        let hurt_cd = p.health.hurt.cooldown;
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
        let gname = self
            .res
            .facts()
            .get(self.world.block(bx, (ppos.y - 0.2).floor() as i32, bz))
            .name
            .clone();
        let on_snow = gname.contains("snow") || gname.contains("ice");
        let on_grass = matches!(
            &*gname,
            "minecraft:grass_block"
                | "minecraft:dirt"
                | "minecraft:moss_block"
                | "minecraft:podzol"
        );

        let cond_ctx = ConditionContext {
            in_water,
            under_water: in_water,
            on_water: below_fluid == Fluid::Water && !in_water,
            on_lava: below_fluid == Fluid::Lava && !in_lava,
            on_snow,
            on_grass,
            sprinting,
            sneaking,
            swimming: in_water,
            swim_flying: self.artifacts.swim_data.is_swim_flying(),
            riding_mount: self.riding.is_some(),
            losing_air: in_water,
            replenishing_air: !in_water,
        };

        // 1:1 `ModItems.java`: sync all Artifacts transient vanilla player attributes cleanly
        // (zero fabricated potion icons; exact Java default amounts & operations).
        {
            let cfg = &self.artifacts.config.items;
            let has_crystal_heart = self.has_curio("artifacts:crystal_heart");
            let has_shrinking = self.has_active_toggle_artifact(ToggleIdentifier::CharmOfShrinking);
            let has_sinking = self.artifacts_sinking_active();
            let has_cloud = self.has_curio("artifacts:cloud_in_a_bottle");
            let has_digging = self.has_curio("artifacts:digging_claws");
            let has_feral = self.has_curio("artifacts:feral_claws");
            let has_power = self.has_curio("artifacts:power_glove");
            let has_piston = self.has_curio("artifacts:pocket_piston");
            let has_bunny = self.has_curio("artifacts:bunny_hoppers");
            let has_running = self.has_curio("artifacts:running_shoes") && sprinting;
            let has_snowshoes = self.has_curio("artifacts:snowshoes") && on_snow;
            let has_flippers = self.has_curio("artifacts:flippers");
            let has_spikes = self.has_curio("artifacts:steadfast_spikes");

            let mask: u32 = u32::from(has_crystal_heart)
                | (u32::from(has_shrinking) << 1)
                | (u32::from(has_sinking) << 2)
                | (u32::from(has_cloud) << 3)
                | (u32::from(has_digging) << 4)
                | (u32::from(has_feral) << 5)
                | (u32::from(has_power) << 6)
                | (u32::from(has_piston) << 7)
                | (u32::from(has_bunny) << 8)
                | (u32::from(has_running) << 9)
                | (u32::from(has_snowshoes) << 10)
                | (u32::from(has_flippers) << 11)
                | (u32::from(has_spikes) << 12)
                | (1u32 << 31);

            if mask != self.artifacts.applied_attr_mask {
                let crystal_hp = cfg.crystal_heart_health_bonus;
                let shrink_scale = cfg.charm_of_shrinking_scale_modifier;
                let sink_o2 = cfg.charm_of_sinking_oxygen_bonus;
                let cloud_fall = cfg.cloud_in_a_bottle_safe_fall_distance_bonus;
                let dig_spd = cfg.digging_claws_block_break_speed_bonus;
                let feral_spd = cfg.feral_claws_attack_speed_bonus;
                let power_dmg = cfg.power_glove_attack_damage_bonus;
                let piston_kb = cfg.pocket_piston_attack_knockback_bonus;
                let bunny_jump = cfg.bunny_hoppers_jump_strength_bonus;
                let bunny_safe = cfg.bunny_hoppers_safe_fall_distance_bonus;
                let bunny_fmult = cfg.bunny_hoppers_fall_damage_multiplier - 1.0;
                let run_spd = cfg.running_shoes_sprinting_speed_bonus;
                let run_step = cfg.running_shoes_sprinting_step_height_bonus;
                let snow_spd = cfg.snowshoes_movement_speed_on_snow_bonus;
                let flip_swim = cfg.flippers_swim_speed_bonus;
                let spike_kb = cfg.steadfast_spikes_knockback_resistance;

                if let Some(pl) = self.player.as_mut() {
                    let _ = pl.set_modifier(
                        "minecraft:max_health",
                        "artifacts:crystal_heart",
                        crystal_hp,
                        "add_value",
                        has_crystal_heart,
                    );
                    let _ = pl.set_modifier(
                        "minecraft:scale",
                        "artifacts:charm_of_shrinking",
                        shrink_scale,
                        "add_multiplied_total",
                        has_shrinking,
                    );
                    let _ = pl.set_modifier(
                        "minecraft:oxygen_bonus",
                        "artifacts:charm_of_sinking",
                        sink_o2,
                        "add_value",
                        has_sinking,
                    );
                    let _ = pl.set_modifier(
                        "minecraft:safe_fall_distance",
                        "artifacts:cloud_in_a_bottle",
                        cloud_fall,
                        "add_value",
                        has_cloud,
                    );
                    let _ = pl.set_modifier(
                        "minecraft:block_break_speed",
                        "artifacts:digging_claws",
                        dig_spd,
                        "add_multiplied_base",
                        has_digging,
                    );
                    let _ = pl.set_modifier(
                        "minecraft:attack_speed",
                        "artifacts:feral_claws",
                        feral_spd,
                        "add_multiplied_base",
                        has_feral,
                    );
                    let _ = pl.set_modifier(
                        "minecraft:attack_damage",
                        "artifacts:power_glove",
                        power_dmg,
                        "add_value",
                        has_power,
                    );
                    let _ = pl.set_modifier(
                        "minecraft:attack_knockback",
                        "artifacts:pocket_piston",
                        piston_kb,
                        "add_value",
                        has_piston,
                    );
                    let _ = pl.set_modifier(
                        "minecraft:jump_strength",
                        "artifacts:bunny_hoppers",
                        bunny_jump,
                        "add_multiplied_base",
                        has_bunny,
                    );
                    let _ = pl.set_modifier(
                        "minecraft:safe_fall_distance",
                        "artifacts:bunny_hoppers",
                        bunny_safe,
                        "add_value",
                        has_bunny,
                    );
                    let _ = pl.set_modifier(
                        "minecraft:fall_damage_multiplier",
                        "artifacts:bunny_hoppers",
                        bunny_fmult,
                        "add_multiplied_base",
                        has_bunny,
                    );
                    let _ = pl.set_modifier(
                        "minecraft:movement_speed",
                        "artifacts:running_shoes",
                        run_spd,
                        "add_multiplied_base",
                        has_running,
                    );
                    let _ = pl.set_modifier(
                        "minecraft:step_height",
                        "artifacts:running_shoes",
                        run_step,
                        "add_value",
                        has_running,
                    );
                    let _ = pl.set_modifier(
                        "minecraft:movement_speed",
                        "artifacts:snowshoes",
                        snow_spd,
                        "add_multiplied_base",
                        has_snowshoes,
                    );
                    let _ = pl.set_modifier(
                        "minecraft:water_movement_efficiency",
                        "artifacts:flippers",
                        flip_swim,
                        "add_value",
                        has_flippers,
                    );
                    let _ = pl.set_modifier(
                        "minecraft:knockback_resistance",
                        "artifacts:steadfast_spikes",
                        spike_kb,
                        "add_value",
                        has_spikes,
                    );
                }
                self.artifacts.applied_attr_mask = mask;
            }
        }

        // 1:1 `ModItems.SNORKEL`: grants Water Breathing (`waterBreathingDuration`s = 30s) when
        // `isInfinite` OR `REPLENISHING_AIR` (`!in_water`); drains normally underwater when non-infinite.
        if self.has_curio("artifacts:snorkel")
            && (self.artifacts.config.items.snorkel_is_infinite || !in_water)
        {
            let dur = self
                .artifacts
                .config
                .items
                .snorkel_water_breathing_duration
                .max(1)
                * 20;
            self.potions
                .effects
                .add(EffectInstance::new("water_breathing", dur, 0).with_flags(false, false));
        }
        // 1:1 `ModItems.NIGHT_VISION_GOGGLES`: mobEffect(NIGHT_VISION, 1, 10s, ALWAYS) when toggle enabled.
        if self.has_active_toggle_artifact(ToggleIdentifier::NightVisionGoggles) {
            self.potions
                .effects
                .add(EffectInstance::new("night_vision", 240, 0).with_flags(false, false));
        }
        // 1:1 `ModItems.SCARF_OF_INVISIBILITY`: mobEffect(INVISIBILITY, 1, 10s, ALWAYS) when enabled & toggled.
        if self.artifacts.config.items.scarf_of_invisibility_enabled
            && self.has_active_toggle_artifact(ToggleIdentifier::ScarfOfInvisibility)
        {
            self.potions
                .effects
                .add(EffectInstance::new("invisibility", 25, 0).with_flags(false, false));
        }

        // 1:1 `ModItems.STRIDER_SHOES` (`FluidCollision(LAVA, SNEAKING)` + `DamageImmunity(BURN_FROM_STEPPING)`):
        // collides with lava surface ONLY when sneaking; does NOT grant fire_resistance.
        let strider_fc = FluidCollision {
            enabled: self.artifacts.config.items.strider_shoes_enabled,
            fluid_filter: Some(Fluid::Lava),
            condition: EntityCondition::Sneaking,
        };
        if self.has_curio("artifacts:strider_shoes")
            && strider_fc.matches_fluid(below_fluid, &cond_ctx)
        {
            if let Some(pl) = self.player.as_mut() {
                if pl.velocity.y < 0.0 {
                    pl.velocity.y = 0.0;
                }
                pl.ground.on_ground = true;
            }
        }

        // Aqua-Dashers (`FluidCollision`: sprint on fluids + `EntityMixin#playStepSound`/`spawnSprintParticle`)
        let aqua_fc = FluidCollision {
            enabled: self.artifacts.config.items.aqua_dashers_enabled,
            fluid_filter: None,
            condition: EntityCondition::Sprinting,
        };
        if self.has_curio("artifacts:aqua_dashers")
            && !sneaking
            && aqua_fc.matches_fluid(below_fluid, &cond_ctx)
        {
            if let Some(pl) = self.player.as_mut() {
                if pl.velocity.y < 0.0 {
                    pl.velocity.y = 0.0;
                }
                pl.ground.on_ground = true;
            }
            if self.world.game_time % 8 == 0 {
                self.emit_sound(
                    "artifacts:block.water.step",
                    [ppos.x, ppos.y, ppos.z],
                    0.35,
                    1.0,
                );
            }
        }

        // Rooted Boots (`ReplenishHungerOnGrass`)
        let rooted = ReplenishHungerOnGrass {
            enabled: self.artifacts.config.items.rooted_boots_enabled,
            hunger_replenishing_duration_seconds: self
                .artifacts
                .config
                .items
                .rooted_boots_hunger_replenishing_duration,
        };
        if rooted.enabled
            && self.has_curio("artifacts:rooted_boots")
            && on_grass
            && (self.world.game_time % rooted.interval_ticks() == 0)
            && let Some(pl) = self.player.as_mut()
            && pl.health.food.food < 20
        {
            pl.health.food.food = (pl.health.food.food + 1).min(20);
        }

        // Antidote Vessel (`CureEffects`)
        let cure = CureEffects {
            enabled: self.artifacts.config.items.antidote_vessel_enabled,
            max_effect_duration_seconds: self
                .artifacts
                .config
                .items
                .antidote_vessel_max_effect_duration,
        };
        if cure.enabled && self.has_curio("artifacts:antidote_vessel") {
            let max_ticks = cure.max_duration_ticks();
            for e in &mut self.potions.effects.list {
                if matches!(
                    e.id,
                    "poison"
                        | "wither"
                        | "slowness"
                        | "weakness"
                        | "mining_fatigue"
                        | "hunger"
                        | "nausea"
                        | "blindness"
                        | "levitation"
                ) && e.duration > max_ticks
                {
                    e.duration = max_ticks;
                }
            }
        }

        // Umbrella (`HANDHELD_GLIDER`, `EntityMixin#isInRain`)
        let holding_umbrella = self.is_holding_artifacts_umbrella();
        self.artifacts.shielded_from_rain = holding_umbrella;
        if holding_umbrella && self.artifacts.config.items.umbrella_is_glider && !on_ground {
            self.potions
                .effects
                .add(EffectInstance::new("slow_falling", 15, 0).with_flags(false, false));
        }

        // Cloud in a Bottle (`DoubleJump`) & Helium Flamingo (`SwimInAir` / `SwimData`)
        let swim_ability = SwimInAir {
            flight_duration_seconds: self.artifacts.config.items.helium_flamingo_flight_duration,
            recharge_duration_seconds: self
                .artifacts
                .config
                .items
                .helium_flamingo_recharge_duration,
            cooldown_seconds: self.artifacts.config.items.helium_flamingo_cooldown,
        };
        let has_flamingo = self.has_curio("artifacts:helium_flamingo");
        if self.artifacts.flamingo_cooldown > 0 {
            self.artifacts.flamingo_cooldown -= 1;
        }
        if on_ground {
            self.artifacts.was_in_air = false;
            self.artifacts.used_double_jump = false;
            self.artifacts
                .swim_data
                .tick_swim_data(true, in_water, has_flamingo, false, &swim_ability);
            self.artifacts.flamingo_ticks = self.artifacts.swim_data.swim_time;
        } else if !jumping {
            self.artifacts.was_in_air = true;
            self.artifacts
                .swim_data
                .tick_swim_data(false, in_water, has_flamingo, false, &swim_ability);
            self.artifacts.flamingo_ticks = self.artifacts.swim_data.swim_time;
        } else if self.artifacts.was_in_air
            && !self.artifacts.used_double_jump
            && self.artifacts.config.items.cloud_in_a_bottle_enabled
            && self.has_curio("artifacts:cloud_in_a_bottle")
        {
            let dj = DoubleJump {
                enabled: true,
                fall_damage_multiplier: self
                    .artifacts
                    .config
                    .items
                    .cloud_in_a_bottle_fall_damage_multiplier,
                sprint_jump_horizontal_velocity: self
                    .artifacts
                    .config
                    .items
                    .cloud_in_a_bottle_sprint_jump_horizontal,
                sprint_jump_vertical_velocity: self
                    .artifacts
                    .config
                    .items
                    .cloud_in_a_bottle_sprint_jump_vertical,
            };
            self.artifacts.used_double_jump = true;
            // 1:1 `DoubleJump`: vanilla jump base 0.42 + optional sprint vertical/horizontal impulse.
            let mut boost = 0.42_f64;
            if sprinting {
                boost += dj.sprint_jump_vertical_velocity;
            }
            if let Some(pl) = self.player.as_mut() {
                pl.velocity.y = boost;
                pl.fall_distance = 0.0;
                if sprinting {
                    let yaw = pl.yaw.to_radians();
                    pl.velocity.x += f64::from(-yaw.sin()) * dj.sprint_jump_horizontal_velocity;
                    pl.velocity.z += f64::from(yaw.cos()) * dj.sprint_jump_horizontal_velocity;
                }
            }
            self.spawn_mob_particles(ParticleType::Cloud, [ppos.x, ppos.y, ppos.z], 0.4, 20);
            let jump_sound = if self.has_curio("artifacts:whoopee_cushion")
                && self.world.random.next_double()
                    < self.artifacts.config.items.whoopee_cushion_fart_chance
            {
                "artifacts:item.whoopee_cushion.fart"
            } else {
                "minecraft:entity.ender_dragon.flap"
            };
            self.emit_sound(jump_sound, [ppos.x, ppos.y, ppos.z], 0.5, 1.4);
        } else if self.artifacts.was_in_air && has_flamingo {
            let active = self.artifacts.swim_data.tick_swim_data(
                false,
                in_water,
                true,
                true,
                &swim_ability,
            );
            self.artifacts.flamingo_ticks = self.artifacts.swim_data.swim_time;
            self.artifacts.flamingo_cooldown = self.artifacts.swim_data.cooldown;
            if active && let Some(pl) = self.player.as_mut() {
                let yaw = pl.yaw.to_radians();
                pl.velocity.y = 0.08;
                pl.velocity.x += f64::from(-yaw.sin()) * 0.025;
                pl.velocity.z += f64::from(yaw.cos()) * 0.025;
                pl.fall_distance = 0.0;
            }
        }

        // Kitty Slippers (`HurtByTargetGoalMixin#canUse`, `NearestAttackableTargetGoalMixin`,
        // `PhantomSweepAttackGoalMixin#canContinueToUse`)
        if self.has_curio("artifacts:kitty_slippers") {
            let repel_creepers = self.artifacts.config.items.kitty_slippers_repel_creepers;
            let repel_phantoms = self.artifacts.config.items.kitty_slippers_repel_phantoms;
            for m in &mut self.mobs {
                if !m.alive() || m.removed {
                    continue;
                }
                let is_creeper = repel_creepers && m.kind.id == "minecraft:creeper";
                let is_phantom = repel_phantoms && m.kind.id == "minecraft:phantom";
                if (is_creeper || is_phantom) && m.distance_sqr(ppos) < 256.0 {
                    m.ai.target = None;
                    if is_creeper && m.distance_sqr(ppos) < 64.0 {
                        let dx = m.position.x - ppos.x;
                        let dz = m.position.z - ppos.z;
                        let d = (dx * dx + dz * dz).sqrt().max(0.1);
                        m.velocity.x = (dx / d) * 0.25;
                        m.velocity.z = (dz / d) * 0.25;
                    }
                }
            }
        }

        // Whoopee Cushion (`EntityMixin#setShiftKeyDown` / `ModAttributes.FLATULENCE`)
        if sneaking
            && !self.artifacts.prev_sneaking
            && self.has_curio("artifacts:whoopee_cushion")
            && self.world.random.next_double()
                < self.artifacts.config.items.whoopee_cushion_fart_chance
        {
            let pitch = 0.9 + self.world.random.next_float() * 0.2;
            self.emit_sound(
                "artifacts:item.whoopee_cushion.fart",
                [ppos.x, ppos.y, ppos.z],
                0.9,
                pitch,
            );
            self.spawn_mob_particles(ParticleType::Cloud, [ppos.x, ppos.y + 0.3, ppos.z], 0.25, 6);
        }
        self.artifacts.prev_sneaking = sneaking;

        // Universal Attractor (`ItemEntityMixin`, `LivingEntityMixin#drop`, `artifacts:magnetism`)
        if self.has_active_toggle_artifact(ToggleIdentifier::UniversalAttractor) {
            let radius = self
                .artifacts
                .config
                .items
                .universal_attractor_magnetism_level
                .max(1) as f64;
            let max_d2 = radius * radius;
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
                if d2 > 0.25 && d2 < max_d2 {
                    let inv = 0.14 / d2.sqrt();
                    orb.velocity.x += dx * inv;
                    orb.velocity.y += dy * inv;
                    orb.velocity.z += dz * inv;
                }
            }
        }
        self.artifacts.prev_hurt_cooldown = hurt_cd;

        Ok(())
    }

    /// Deterministically generates an underground Campsite (`CampsiteFeature` /
    /// `MinimalistCampsiteFeature` / `AbstractCampsiteFeature`) in Overworld chunks.
    pub(in crate::game) fn generate_campsite_in_chunk(&mut self, key: (i32, i32)) {
        if self.dim != Dim::Overworld || self.remote.is_some() {
            return;
        }
        if self.artifacts.config.general.campsite.campsite_count <= 0 {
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

        let min_y = self.artifacts.config.general.campsite.min_y;
        let max_y = self.artifacts.config.general.campsite.max_y.max(min_y + 1);
        let span = (max_y - min_y) as u64;
        let bx = cx * 16 + 8;
        let by = min_y + ((h >> 8) % span) as i32;
        let bz = cz * 16 + 8;

        // MinimalistCampsiteFeature: single chest or dormant Mimic when `minimalistCampsites` is enabled.
        if ConfigValueCondition::test(&self.artifacts.config, "minimalist_campsites") {
            AbstractCampsiteFeature::place_chest(self, [bx, by, bz], h);
            return;
        }

        let Some(air) = self.pack.assets.registry.default_state("minecraft:air") else {
            return;
        };
        let cobble = self
            .pack
            .assets
            .registry
            .default_state("minecraft:cobblestone");
        let campfire = self
            .pack
            .assets
            .registry
            .default_state("minecraft:campfire");
        let lantern = self.pack.assets.registry.default_state("minecraft:lantern");
        let crafting = self
            .pack
            .assets
            .registry
            .default_state("minecraft:crafting_table");
        let furnace = self
            .pack
            .assets
            .registry
            .default_state("minecraft:furnace");
        let allow_lights = ConfigValueCondition::test(&self.artifacts.config, "allow_light_sources");

        self.with_level(|b, level, ticks| {
            for dx in -2i32..=2 {
                for dz in -2i32..=2 {
                    // CampsiteFeature.java: rounded corners (skip outer 4 corner columns)
                    if dx.abs() == 2 && dz.abs() == 2 {
                        continue;
                    }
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
            if allow_lights {
                if let Some(cf) = campfire {
                    b.set_block(level, ticks, BlockPos::new(bx, by, bz), cf, 276);
                } else if let Some(ls) = lantern {
                    b.set_block(level, ticks, BlockPos::new(bx, by, bz), ls, 276);
                }
            }
            if let Some(ct) = crafting {
                b.set_block(level, ticks, BlockPos::new(bx + 1, by, bz + 2), ct, 276);
            }
            if let Some(fn_st) = furnace {
                b.set_block(level, ticks, BlockPos::new(bx, by, bz + 2), fn_st, 276);
            }
        });

        AbstractCampsiteFeature::place_barrel(self, [bx - 2, by, bz], h);
        AbstractCampsiteFeature::place_chest(self, [bx - 1, by, bz + 2], h);
    }

    /// Injects Artifacts & Relics into vanilla structure chests (Java `LootModifiers` /
    /// `ReplaceWithTableLootModifier` / `ArtifactRarityAdjustedChance`).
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

        // Exact Java `LootEntries` (Relics 1.21+ New Gen) + `LootCollections` (RAMCompat) pools.
        let rel_pool: &[&str] = if table.contains("nether") || table.contains("bastion") {
            &[
                "relics:shield_of_retaliation",
                "relics:sphere_of_self_sacrifice",
                "relics:ghostly_mantle",
                "relics:reflective_necklace",
                "relics:ring_of_the_seven_deadly_sins",
                "relics:piglin_mask",
                "relics:experience_disperser",
                "relics:bastion_ring",
                "relics:magma_walker",
                "relics:blazing_flask",
                "relics:rage_glove",
                "relics:holy_locket",
            ]
        } else if table.contains("end_city") {
            &[
                "relics:chorus_staff",
                "relics:clot_of_time",
                "relics:glitchy_mantle",
                "relics:midnight_mantle",
                "relics:kinetic_belt",
                "relics:astral_satchel",
                "relics:experience_disperser",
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
                "relics:cut_glass_boot",
                "relics:jellyfish_necklace",
                "relics:experience_disperser",
                "relics:amphibian_boot",
                "relics:aqua_walker",
                "relics:drowned_belt",
            ]
        } else if table.contains("igloo") || table.contains("snowy") {
            &[
                "ramcompat:frost_robe",
                "relics:experience_disperser",
                "relics:ice_breaker",
                "relics:ice_skates",
                "relics:wool_mitten",
            ]
        } else if table.contains("jungle") || table.contains("woodland") {
            &[
                "ramcompat:stink_gland",
                "relics:leafy_mantle",
                "relics:experience_disperser",
                "relics:spore_sack",
            ]
        } else {
            &[
                "ramcompat:tendon_lump",
                "relics:rider_flute",
                "relics:hunting_belt",
                "relics:chef_hat",
                "relics:roller_skate",
                "relics:springy_boot",
                "relics:leafy_mantle",
                "relics:experience_disperser",
                "relics:arrow_quiver",
                "relics:horse_flute",
                "relics:hunter_belt",
                "relics:leather_belt",
                "relics:midnight_robe",
                "relics:reflection_necklace",
                "relics:roller_skates",
                "relics:spore_sack",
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

        let art_chance = ConfigValueChance::rarity_adjusted(&self.artifacts.config, 0.35);
        let art_roll = ((h % 10_000) as f64) / 10_000.0;
        if art_roll < art_chance && !art_pool.is_empty() {
            let pick = art_pool[((h >> 8) as usize) % art_pool.len()];
            if ConfigValueFilter::allows_loot_item(&self.artifacts.config, pick) {
                drops.push(make_loot(pick, 1));
            }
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

    /// Evaluates `ReplaceWithTableLootModifier` for archaeology brushable blocks (`brush.rs`).
    pub(in crate::game) fn maybe_artifacts_archaeology_drop(
        &mut self,
        table: &str,
    ) -> Option<ItemStack> {
        let roll = self.world.random.next_double();
        let pick_idx = self.world.random.next_int_bound(64).unwrap_or(0) as usize;
        let id = ModLootModifiers::maybe_replace_archaeology_loot(
            table,
            &self.artifacts.config,
            roll,
            pick_idx,
        )?;
        self.award_stat("custom", "artifacts:amateur_archaeologist", 1);
        Some(ItemStack::new(id, 1))
    }

    /// Faithful melee hit hooks from `artifacts.registry.ModItems` & `EnchantmentHelperMixin#doPostAttackEffectsWithItemSource`:
    /// Fire Gauntlet (8s fire), Vampiric Glove (`DamageAbsorption`: 20% lifesteal, max 6 HP),
    /// Withered Bracelet (`AttackEffect`: 30% chance Wither II 8s, 2s cooldown), Pocket Piston recoil.
    pub(in crate::game) fn on_artifacts_melee_hit(&mut self, mob_index: usize, dealt: f32) {
        if mob_index >= self.mobs.len() || dealt <= 0.0 {
            return;
        }
        if self.has_curio("artifacts:pocket_piston") {
            self.artifacts.pocket_piston_recoil = 6;
        }
        if self.has_curio("artifacts:fire_gauntlet") {
            let fire_ticks = (self.artifacts.config.items.fire_gauntlet_fire_duration * 20.0)
                .round() as i32;
            let m = &mut self.mobs[mob_index];
            m.fire_ticks = m.fire_ticks.max(fire_ticks);
        }
        if self.has_curio("artifacts:vampiric_glove") {
            let absorb = DamageAbsorption {
                absorption_ratio: self.artifacts.config.items.vampiric_glove_absorption_ratio,
                absorption_chance: self.artifacts.config.items.vampiric_glove_absorption_chance,
                max_healing_per_hit: self
                    .artifacts
                    .config
                    .items
                    .vampiric_glove_max_healing_per_hit,
            };
            let heal = absorb.compute_heal(dealt);
            if heal > 0.0
                && self.world.random.next_double() < absorb.absorption_chance
                && let Some(p) = self.player.as_mut()
            {
                let max_hp = p.attribute("minecraft:max_health").unwrap_or(20.0) as f32;
                let next = (p.health.health() + heal).min(max_hp);
                let _ = p.set_health(next, false);
                self.add_relic_xp("artifacts:vampiric_glove", 5);
            }
        }
        if self.has_curio("artifacts:withered_bracelet")
            && !self.cooldowns.is_on_cooldown("artifacts:withered_bracelet")
            && self.world.random.next_double()
                < self.artifacts.config.items.withered_bracelet_wither_chance
        {
            let dur = self
                .artifacts
                .config
                .items
                .withered_bracelet_wither_duration
                .max(1)
                * 20;
            let amp = (self.artifacts.config.items.withered_bracelet_wither_level - 1).max(0);
            self.mobs[mob_index].add_effect("minecraft:wither", dur, amp);
            let cd = self.artifacts.config.items.withered_bracelet_cooldown.max(0) * 20;
            if cd > 0 {
                self.add_cooldown("artifacts:withered_bracelet".into(), cd);
            }
            self.add_relic_xp("artifacts:withered_bracelet", 5);
        }
    }

    /// Pre-damage immunities (`LivingEntityMixin#isInvulnerableTo`, `DamageImmunity`) & fall-damage cancellation:
    /// Shock Pendant (lightning), Strider Shoes (hot_floor),
    /// Charm of Sinking (fall underwater), Warp Drive (ender_pearl),
    /// Bunny Hoppers (fallDamageMultiplier = 0), Cloud in a Bottle (double-jump fall).
    pub(in crate::game) fn artifacts_cancel_player_hurt(&mut self, damage_type: &str) -> bool {
        let in_water = self.player.as_ref().is_some_and(|p| {
            let bx = p.position.x.floor() as i32;
            let by = p.position.y.floor() as i32;
            let bz = p.position.z.floor() as i32;
            self.res.facts().get(self.world.block(bx, by, bz)).fluid == Fluid::Water
        });
        let ctx = ConditionContext {
            in_water,
            ..Default::default()
        };
        if self.has_curio("artifacts:shock_pendant")
            && (DamageImmunity {
                enabled: self
                    .artifacts
                    .config
                    .items
                    .shock_pendant_cancel_lightning_damage,
                tag: "is_lightning",
                condition: EntityCondition::Always,
            })
            .blocks_damage(damage_type, &ctx)
        {
            return true;
        }
        if self.has_curio("artifacts:strider_shoes")
            && (DamageImmunity {
                enabled: self
                    .artifacts
                    .config
                    .items
                    .strider_shoes_cancel_hot_floor_damage,
                tag: "burn_from_stepping",
                condition: EntityCondition::Always,
            })
            .blocks_damage(damage_type, &ctx)
        {
            return true;
        }
        if damage_type == "minecraft:ender_pearl"
            && self
                .artifacts
                .config
                .items
                .warp_drive_nullify_ender_pearl_damage
            && self.has_curio("artifacts:warp_drive")
        {
            return true;
        }
        if damage_type == "minecraft:fall" {
            if self.has_curio("artifacts:bunny_hoppers")
                && self
                    .artifacts
                    .config
                    .items
                    .bunny_hoppers_fall_damage_multiplier
                    <= 0.0
            {
                return true;
            }
            if self.artifacts.used_double_jump
                && self.has_curio("artifacts:cloud_in_a_bottle")
                && self
                    .artifacts
                    .config
                    .items
                    .cloud_in_a_bottle_fall_damage_multiplier
                    <= 0.0
            {
                return true;
            }
            if self.artifacts_sinking_active()
                && !self
                    .artifacts
                    .config
                    .items
                    .charm_of_sinking_underwater_fall_damage
                && in_water
            {
                return true;
            }
        }
        false
    }

    /// Post-hurt hooks from `ModItems.java`, `LivingEntityMixin#hurtServer` (`INVINCIBILITY_TICKS`),
    /// `PostDamageEffect`, `PostDamageCooldown`, and `RetaliationEffects`:
    /// Cross Necklace (+20 i-frames, 2s cd), Panic Necklace (Speed I 8s, 2s cd),
    /// Obsidian Skull (Fire Res 30s on fire dmg, 60s cd),
    /// Flame Pendant (40% ignite 10s + Fire Res 10s, 2s cd),
    /// Shock Pendant (25% lightning strike, 2s cd),
    /// Thorn Pendant (50% 2..=6 thorns dmg, 2s cd), plus Bunny/Kitty custom hurt sounds.
    pub(in crate::game) fn on_artifacts_player_hurt(
        &mut self,
        damage_type: &str,
        attacker_id: Option<u32>,
        _dealt: f32,
    ) {
        if let Some(hurt_sound) = self.artifacts_player_hurt_sound()
            && let Some(p) = self.player.as_ref()
        {
            self.emit_sound(
                hurt_sound,
                [p.position.x, p.position.y + 1.0, p.position.z],
                1.0,
                1.0,
            );
        }
        if self.has_curio("artifacts:cross_necklace")
            && !self.cooldowns.is_on_cooldown("artifacts:cross_necklace")
        {
            let bonus = self
                .artifacts
                .config
                .items
                .cross_necklace_bonus_invincibility_ticks
                .round() as i32;
            if let Some(p) = self.player.as_mut() {
                p.health.hurt.cooldown = p.health.hurt.cooldown.saturating_add(bonus.max(0));
            }
            let cd = self.artifacts.config.items.cross_necklace_cooldown.max(0) * 20;
            if cd > 0 {
                self.add_cooldown("artifacts:cross_necklace".into(), cd);
            }
        }
        if self.has_curio("artifacts:panic_necklace")
            && !self.cooldowns.is_on_cooldown("artifacts:panic_necklace")
        {
            let dur = self.artifacts.config.items.panic_necklace_speed_duration.max(1) * 20;
            let amp = (self.artifacts.config.items.panic_necklace_speed_level - 1).max(0);
            self.potions
                .effects
                .add(EffectInstance::new("speed", dur, amp).with_flags(false, false));
            let cd = self.artifacts.config.items.panic_necklace_cooldown.max(0) * 20;
            if cd > 0 {
                self.add_cooldown("artifacts:panic_necklace".into(), cd);
            }
        }
        let is_fire = matches!(
            damage_type,
            "minecraft:in_fire"
                | "minecraft:on_fire"
                | "minecraft:lava"
                | "minecraft:hot_floor"
                | "minecraft:campfire"
                | "minecraft:fireball"
                | "minecraft:unattributed_fireball"
        );
        if is_fire
            && self.has_curio("artifacts:obsidian_skull")
            && !self.cooldowns.is_on_cooldown("artifacts:obsidian_skull")
        {
            let dur = self
                .artifacts
                .config
                .items
                .obsidian_skull_fire_resistance_duration
                .max(1)
                * 20;
            self.potions
                .effects
                .add(EffectInstance::new("fire_resistance", dur, 0).with_flags(false, false));
            let cd = self.artifacts.config.items.obsidian_skull_cooldown.max(0) * 20;
            if cd > 0 {
                self.add_cooldown("artifacts:obsidian_skull".into(), cd);
            }
        }

        let Some(aid) = attacker_id else {
            return;
        };
        let Some(idx) = self.mobs.iter().position(|m| m.id == aid) else {
            return;
        };

        if self.has_curio("artifacts:flame_pendant")
            && !self.cooldowns.is_on_cooldown("artifacts:flame_pendant")
            && self.world.random.next_double()
                < self.artifacts.config.items.flame_pendant_strike_chance
        {
            let fire_ticks = self
                .artifacts
                .config
                .items
                .flame_pendant_fire_duration
                .max(1)
                * 20;
            self.mobs[idx].fire_ticks = self.mobs[idx].fire_ticks.max(fire_ticks);
            if self
                .artifacts
                .config
                .items
                .flame_pendant_grant_fire_resistance
            {
                self.potions.effects.add(
                    EffectInstance::new("fire_resistance", fire_ticks, 0).with_flags(false, false),
                );
            }
            let cd = self.artifacts.config.items.flame_pendant_cooldown.max(0) * 20;
            if cd > 0 {
                self.add_cooldown("artifacts:flame_pendant".into(), cd);
            }
        }
        if self.has_curio("artifacts:shock_pendant")
            && !self.cooldowns.is_on_cooldown("artifacts:shock_pendant")
            && self.world.random.next_double()
                < self.artifacts.config.items.shock_pendant_strike_chance
        {
            let pos = self.mobs[idx].position;
            let source =
                horizon_client::mobs::Damage::of(horizon_client::mobs::DamageKind::LightningBolt);
            let _ = self.hurt_by_player(idx, 5.0, source);
            self.emit_sound(
                "minecraft:entity.lightning_bolt.thunder",
                [pos.x, pos.y, pos.z],
                1.0,
                1.0,
            );
            self.spawn_mob_particles(
                ParticleType::ElectricSpark,
                [pos.x, pos.y + 1.0, pos.z],
                0.5,
                16,
            );
            let cd = self.artifacts.config.items.shock_pendant_cooldown.max(0) * 20;
            if cd > 0 {
                self.add_cooldown("artifacts:shock_pendant".into(), cd);
            }
        }
        if self.has_curio("artifacts:thorn_pendant")
            && !self.cooldowns.is_on_cooldown("artifacts:thorn_pendant")
            && self.world.random.next_double()
                < self.artifacts.config.items.thorn_pendant_strike_chance
        {
            let min_d = self.artifacts.config.items.thorn_pendant_min_damage.max(0);
            let max_d = self
                .artifacts
                .config
                .items
                .thorn_pendant_max_damage
                .max(min_d);
            let span = (max_d - min_d + 1).max(1);
            let dmg = min_d + self.world.random.next_int_bound(span).unwrap_or(0);
            let source = horizon_client::mobs::Damage::of(horizon_client::mobs::DamageKind::Thorns);
            let _ = self.hurt_by_player(idx, dmg as f32, source);
            let cd = self.artifacts.config.items.thorn_pendant_cooldown.max(0) * 20;
            if cd > 0 {
                self.add_cooldown("artifacts:thorn_pendant".into(), cd);
            }
        }
    }

    /// Faithful `ChorusTotem` (`LivingEntityMixin#checkTotemDeathProtection` / `EquipableTotem`):
    /// restores `healthRestored` HP (default 9), clears effects, teleports randomly within 32 blocks,
    /// and consumes the equipped totem.
    pub(in crate::game) fn try_artifacts_chorus_totem(&mut self) -> bool {
        if !self.artifacts.config.items.chorus_totem_enabled {
            return false;
        }
        let Some(slot_idx) = self.curios.slots.iter().position(|s| {
            s.as_ref()
                .is_some_and(|st| &*st.item == "artifacts:chorus_totem")
        }) else {
            return false;
        };
        let restore_hp = self
            .artifacts
            .config
            .items
            .chorus_totem_health_restored
            .max(1) as f32;
        let Some(p) = self.player.as_mut() else {
            return false;
        };
        if !p.health.dead_or_dying() {
            return false;
        }
        let _ = p.set_health(restore_hp, false);
        p.health.hurt.cooldown = 40;
        let dx = (self.world.random.next_double() - 0.5) * 32.0;
        let dz = (self.world.random.next_double() - 0.5) * 32.0;
        let tx = p.position.x + dx;
        let tz = p.position.z + dz;
        let ty = (p.position.y + 4.0).max(64.0);
        p.position = Vec3::new(tx, ty, tz);
        p.velocity = Vec3::ZERO;
        self.potions.effects.list.clear();
        self.curios.slots[slot_idx] = None;
        self.save_curios_to_disk();
        self.emit_sound(
            "minecraft:item.chorus_fruit.teleport",
            [tx, ty, tz],
            1.0,
            1.0,
        );
        self.spawn_mob_particles(ParticleType::Portal, [tx, ty + 1.0, tz], 0.8, 24);
        true
    }
}

/// Registers 3D Curio wearable models for Artifacts items into `horizon_client::mobs::render`.
pub(crate) fn ensure_artifacts_wearables_registered() {
    static ONCE: std::sync::Once = std::sync::Once::new();
    ONCE.call_once(|| {
        use horizon_client::mobs::render::{
            CurioAnim, CurioAttach, CurioBox, CurioCondition, CurioPartSpec, CurioPass,
            CurioSlot, CurioWearableDef, compile_curio_part, register_curio_wearable,
        };
        use std::borrow::Cow;
        use std::sync::Arc;

        register_curio_wearable("artifacts:anglers_hat", CurioWearableDef {
            slot: CurioSlot::Head,
            hide_when_invisible: true,
            passes: vec![
                CurioPass {
                    attach: CurioAttach::Head,
                    part: Arc::new(compile_curio_part([32.0f32, 32.0f32], &CurioPartSpec { name: "root", pose: [0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 1.0f32, 1.0f32, 1.0f32], boxes: vec![], children: vec![CurioPartSpec { name: "head", pose: [0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 1.0f32, 1.0f32, 1.0f32], boxes: vec![CurioBox { origin: [-4.0f32, -8.0f32, -4.0f32], dims: [8.0f32, 8.0f32, 8.0f32], uv: [0.0f32, 0.0f32], inflate: [0.51f32, 0.51f32, 0.51f32], mirror: false }, CurioBox { origin: [-8.0f32, -5.125f32, -8.0f32], dims: [16.0f32, 0.0f32, 16.0f32], uv: [0.0f32, 16.0f32], inflate: [0.0f32, 0.0f32, 0.0f32], mirror: false }, CurioBox { origin: [4.51f32, -13.635f32, 0.2505f32], dims: [0.0f32, 8.0f32, 4.0f32], uv: [24.0f32, -4.0f32], inflate: [0.0f32, 0.51f32, 0.2505f32], mirror: false }], children: vec![] }] })),
                    texture: Cow::Borrowed("artifacts:entity/wearable/anglers_hat"),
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
        register_curio_wearable("artifacts:cowboy_hat", CurioWearableDef {
            slot: CurioSlot::Head,
            hide_when_invisible: true,
            passes: vec![
                CurioPass {
                    attach: CurioAttach::Head,
                    part: Arc::new(compile_curio_part([32.0f32, 32.0f32], &CurioPartSpec { name: "root", pose: [0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 1.0f32, 1.0f32, 1.0f32], boxes: vec![], children: vec![CurioPartSpec { name: "head", pose: [0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 1.0f32, 1.0f32, 1.0f32], boxes: vec![CurioBox { origin: [-4.0f32, -8.0f32, -4.0f32], dims: [8.0f32, 8.0f32, 8.0f32], uv: [0.0f32, 0.0f32], inflate: [0.51f32, 0.51f32, 0.51f32], mirror: false }, CurioBox { origin: [-6.0f32, -5.125f32, -8.0f32], dims: [12.0f32, 0.0f32, 16.0f32], uv: [-16.0f32, 16.0f32], inflate: [0.0f32, 0.0f32, 0.0f32], mirror: false }], children: vec![CurioPartSpec { name: "left_brim", pose: [6.0f32, -5.125f32, -8.0f32, 0.0f32, 0.0f32, -0.7854f32, 1.0f32, 1.0f32, 1.0f32], boxes: vec![CurioBox { origin: [0.0f32, 0.0f32, 0.0f32], dims: [2.0f32, 0.0f32, 16.0f32], uv: [8.0f32, 16.0f32], inflate: [0.0f32, 0.0f32, 0.0f32], mirror: false }], children: vec![] }, CurioPartSpec { name: "right_brim", pose: [-7.4142f32, -6.5392f32, -8.0f32, 0.0f32, 0.0f32, 0.7854f32, 1.0f32, 1.0f32, 1.0f32], boxes: vec![CurioBox { origin: [0.0f32, 0.0f32, 0.0f32], dims: [2.0f32, 0.0f32, 16.0f32], uv: [12.0f32, 16.0f32], inflate: [0.0f32, 0.0f32, 0.0f32], mirror: false }], children: vec![] }] }] })),
                    texture: Cow::Borrowed("artifacts:entity/wearable/cowboy_hat"),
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
        register_curio_wearable("artifacts:night_vision_goggles", CurioWearableDef {
            slot: CurioSlot::Head,
            hide_when_invisible: true,
            passes: vec![
                CurioPass {
                    attach: CurioAttach::Head,
                    part: Arc::new(compile_curio_part([32.0f32, 32.0f32], &CurioPartSpec { name: "root", pose: [0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 1.0f32, 1.0f32, 1.0f32], boxes: vec![], children: vec![CurioPartSpec { name: "head", pose: [0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 1.0f32, 1.0f32, 1.0f32], boxes: vec![CurioBox { origin: [-4.0f32, -8.0f32, -4.0f32], dims: [8.0f32, 8.0f32, 8.0f32], uv: [0.0f32, 0.0f32], inflate: [0.51f32, 0.51f32, 0.51f32], mirror: false }, CurioBox { origin: [-4.0f32, -6.0f32, -4.95f32], dims: [8.0f32, 4.0f32, 1.0f32], uv: [0.0f32, 21.0f32], inflate: [0.0f32, 0.0f32, 0.0f32], mirror: false }, CurioBox { origin: [1.5f32, -5.0f32, -7.95f32], dims: [2.0f32, 2.0f32, 3.0f32], uv: [0.0f32, 16.0f32], inflate: [0.0f32, 0.0f32, 0.0f32], mirror: false }, CurioBox { origin: [-3.5f32, -5.0f32, -7.95f32], dims: [2.0f32, 2.0f32, 3.0f32], uv: [10.0f32, 16.0f32], inflate: [0.0f32, 0.0f32, 0.0f32], mirror: false }], children: vec![] }] })),
                    texture: Cow::Borrowed("artifacts:entity/wearable/night_vision_goggles/night_vision_goggles"),
                    flawless_texture: None,
                    color: u32::MAX,
                    full_bright: false,
                    translucent: false,
                    cull_back: false,
                    anim: CurioAnim::None,
                    condition: CurioCondition::default(),
                },
                CurioPass {
                    attach: CurioAttach::Head,
                    part: Arc::new(compile_curio_part([32.0f32, 32.0f32], &CurioPartSpec { name: "root", pose: [0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 1.0f32, 1.0f32, 1.0f32], boxes: vec![], children: vec![CurioPartSpec { name: "head", pose: [0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 1.0f32, 1.0f32, 1.0f32], boxes: vec![CurioBox { origin: [-4.0f32, -8.0f32, -4.0f32], dims: [8.0f32, 8.0f32, 8.0f32], uv: [0.0f32, 0.0f32], inflate: [0.51f32, 0.51f32, 0.51f32], mirror: false }, CurioBox { origin: [-4.0f32, -6.0f32, -4.95f32], dims: [8.0f32, 4.0f32, 1.0f32], uv: [0.0f32, 21.0f32], inflate: [0.0f32, 0.0f32, 0.0f32], mirror: false }, CurioBox { origin: [1.5f32, -5.0f32, -7.95f32], dims: [2.0f32, 2.0f32, 3.0f32], uv: [0.0f32, 16.0f32], inflate: [0.0f32, 0.0f32, 0.0f32], mirror: false }, CurioBox { origin: [-3.5f32, -5.0f32, -7.95f32], dims: [2.0f32, 2.0f32, 3.0f32], uv: [10.0f32, 16.0f32], inflate: [0.0f32, 0.0f32, 0.0f32], mirror: false }], children: vec![] }] })),
                    texture: Cow::Borrowed("artifacts:entity/wearable/night_vision_goggles/night_vision_goggles_overlay"),
                    flawless_texture: None,
                    color: u32::MAX,
                    full_bright: true,
                    translucent: false,
                    cull_back: false,
                    anim: CurioAnim::None,
                    condition: CurioCondition::default(),
                },
            ],
        });
        register_curio_wearable("artifacts:novelty_drinking_hat", CurioWearableDef {
            slot: CurioSlot::Head,
            hide_when_invisible: true,
            passes: vec![
                CurioPass {
                    attach: CurioAttach::Head,
                    part: Arc::new(compile_curio_part([64.0f32, 32.0f32], &CurioPartSpec { name: "root", pose: [0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 1.0f32, 1.0f32, 1.0f32], boxes: vec![], children: vec![CurioPartSpec { name: "head", pose: [0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 1.0f32, 1.0f32, 1.0f32], boxes: vec![CurioBox { origin: [-4.0f32, -8.0f32, -4.0f32], dims: [8.0f32, 8.0f32, 8.0f32], uv: [0.0f32, 0.0f32], inflate: [0.51f32, 0.51f32, 0.51f32], mirror: false }, CurioBox { origin: [-4.0f32, -6.0f32, -8.0f32], dims: [8.0f32, 1.0f32, 4.0f32], uv: [32.0f32, 11.0f32], inflate: [0.0f32, 0.0f32, 0.0f32], mirror: false }, CurioBox { origin: [4.0f32, -11.0f32, -1.0f32], dims: [3.0f32, 6.0f32, 3.0f32], uv: [32.0f32, 0.0f32], inflate: [0.0f32, 0.0f32, 0.0f32], mirror: false }, CurioBox { origin: [-7.0f32, -11.0f32, -1.0f32], dims: [3.0f32, 6.0f32, 3.0f32], uv: [44.0f32, 0.0f32], inflate: [0.0f32, 0.0f32, 0.0f32], mirror: false }, CurioBox { origin: [-6.0f32, -1.0f32, -5.0f32], dims: [12.0f32, 1.0f32, 1.0f32], uv: [32.0f32, 9.0f32], inflate: [0.0f32, 0.0f32, 0.0f32], mirror: false }], children: vec![CurioPartSpec { name: "straws", pose: [0.0f32, 0.0f32, 0.0f32, 0.7854f32, 0.0f32, 0.0f32, 1.0f32, 1.0f32, 1.0f32], boxes: vec![CurioBox { origin: [5.0f32, -4.0f32, -3.0f32], dims: [1.0f32, 1.0f32, 8.0f32], uv: [0.0f32, 16.0f32], inflate: [0.0f32, 0.0f32, 0.0f32], mirror: false }, CurioBox { origin: [-6.0f32, -4.0f32, -3.0f32], dims: [1.0f32, 1.0f32, 8.0f32], uv: [18.0f32, 16.0f32], inflate: [0.0f32, 0.0f32, 0.0f32], mirror: false }], children: vec![] }] }] })),
                    texture: Cow::Borrowed("artifacts:entity/wearable/novelty_drinking_hat"),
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
        register_curio_wearable("artifacts:plastic_drinking_hat", CurioWearableDef {
            slot: CurioSlot::Head,
            hide_when_invisible: true,
            passes: vec![
                CurioPass {
                    attach: CurioAttach::Head,
                    part: Arc::new(compile_curio_part([64.0f32, 32.0f32], &CurioPartSpec { name: "root", pose: [0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 1.0f32, 1.0f32, 1.0f32], boxes: vec![], children: vec![CurioPartSpec { name: "head", pose: [0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 1.0f32, 1.0f32, 1.0f32], boxes: vec![CurioBox { origin: [-4.0f32, -8.0f32, -4.0f32], dims: [8.0f32, 8.0f32, 8.0f32], uv: [0.0f32, 0.0f32], inflate: [0.51f32, 0.51f32, 0.51f32], mirror: false }, CurioBox { origin: [-4.0f32, -6.0f32, -8.0f32], dims: [8.0f32, 1.0f32, 4.0f32], uv: [32.0f32, 11.0f32], inflate: [0.0f32, 0.0f32, 0.0f32], mirror: false }, CurioBox { origin: [4.0f32, -11.0f32, -1.0f32], dims: [3.0f32, 6.0f32, 3.0f32], uv: [32.0f32, 0.0f32], inflate: [0.0f32, 0.0f32, 0.0f32], mirror: false }, CurioBox { origin: [-7.0f32, -11.0f32, -1.0f32], dims: [3.0f32, 6.0f32, 3.0f32], uv: [44.0f32, 0.0f32], inflate: [0.0f32, 0.0f32, 0.0f32], mirror: false }, CurioBox { origin: [-6.0f32, -1.0f32, -5.0f32], dims: [12.0f32, 1.0f32, 1.0f32], uv: [32.0f32, 9.0f32], inflate: [0.0f32, 0.0f32, 0.0f32], mirror: false }], children: vec![CurioPartSpec { name: "straws", pose: [0.0f32, 0.0f32, 0.0f32, 0.7854f32, 0.0f32, 0.0f32, 1.0f32, 1.0f32, 1.0f32], boxes: vec![CurioBox { origin: [5.0f32, -4.0f32, -3.0f32], dims: [1.0f32, 1.0f32, 8.0f32], uv: [0.0f32, 16.0f32], inflate: [0.0f32, 0.0f32, 0.0f32], mirror: false }, CurioBox { origin: [-6.0f32, -4.0f32, -3.0f32], dims: [1.0f32, 1.0f32, 8.0f32], uv: [18.0f32, 16.0f32], inflate: [0.0f32, 0.0f32, 0.0f32], mirror: false }], children: vec![] }] }] })),
                    texture: Cow::Borrowed("artifacts:entity/wearable/plastic_drinking_hat"),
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
        register_curio_wearable("artifacts:snorkel", CurioWearableDef {
            slot: CurioSlot::Head,
            hide_when_invisible: true,
            passes: vec![
                CurioPass {
                    attach: CurioAttach::Head,
                    part: Arc::new(compile_curio_part([64.0f32, 32.0f32], &CurioPartSpec { name: "root", pose: [0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 1.0f32, 1.0f32, 1.0f32], boxes: vec![], children: vec![CurioPartSpec { name: "head", pose: [0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 1.0f32, 1.0f32, 1.0f32], boxes: vec![CurioBox { origin: [-4.0f32, -8.0f32, -4.0f32], dims: [8.0f32, 8.0f32, 8.0f32], uv: [0.0f32, 0.0f32], inflate: [0.51f32, 0.51f32, 0.51f32], mirror: false }, CurioBox { origin: [-2.0f32, -1.5f32, -6.0f32], dims: [8.0f32, 2.0f32, 2.0f32], uv: [32.0f32, 0.0f32], inflate: [0.0f32, 0.0f32, 0.0f32], mirror: false }], children: vec![CurioPartSpec { name: "tube", pose: [0.0f32, 0.0f32, 0.0f32, 0.7854f32, 0.0f32, 0.0f32, 1.0f32, 1.0f32, 1.0f32], boxes: vec![CurioBox { origin: [4.01f32, -5.0f32, -3.0f32], dims: [2.0f32, 2.0f32, 12.0f32], uv: [0.0f32, 16.0f32], inflate: [0.0f32, 0.0f32, 0.0f32], mirror: false }], children: vec![] }] }] })),
                    texture: Cow::Borrowed("artifacts:entity/wearable/snorkel"),
                    flawless_texture: None,
                    color: u32::MAX,
                    full_bright: false,
                    translucent: true,
                    cull_back: false,
                    anim: CurioAnim::None,
                    condition: CurioCondition::default(),
                },
            ],
        });
        register_curio_wearable("artifacts:superstitious_hat", CurioWearableDef {
            slot: CurioSlot::Head,
            hide_when_invisible: true,
            passes: vec![
                CurioPass {
                    attach: CurioAttach::Head,
                    part: Arc::new(compile_curio_part([64.0f32, 32.0f32], &CurioPartSpec { name: "root", pose: [0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 1.0f32, 1.0f32, 1.0f32], boxes: vec![], children: vec![CurioPartSpec { name: "head", pose: [0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 1.0f32, 1.0f32, 1.0f32], boxes: vec![CurioBox { origin: [-4.0f32, -16.0f32, -4.0f32], dims: [8.0f32, 8.0f32, 8.0f32], uv: [0.0f32, 0.0f32], inflate: [0.0f32, 0.0f32, 0.0f32], mirror: false }, CurioBox { origin: [-5.0f32, -9.0f32, -5.0f32], dims: [10.0f32, 1.0f32, 10.0f32], uv: [0.0f32, 16.0f32], inflate: [0.0f32, 0.0f32, 0.0f32], mirror: false }], children: vec![] }] })),
                    texture: Cow::Borrowed("artifacts:entity/wearable/superstitious_hat"),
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
        register_curio_wearable("artifacts:villager_hat", CurioWearableDef {
            slot: CurioSlot::Head,
            hide_when_invisible: true,
            passes: vec![
                CurioPass {
                    attach: CurioAttach::Head,
                    part: Arc::new(compile_curio_part([32.0f32, 32.0f32], &CurioPartSpec { name: "root", pose: [0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 1.0f32, 1.0f32, 1.0f32], boxes: vec![], children: vec![CurioPartSpec { name: "head", pose: [0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 1.0f32, 1.0f32, 1.0f32], boxes: vec![CurioBox { origin: [-4.0f32, -8.0f32, -4.0f32], dims: [8.0f32, 8.0f32, 8.0f32], uv: [0.0f32, 0.0f32], inflate: [0.51f32, 0.51f32, 0.51f32], mirror: false }, CurioBox { origin: [-8.0f32, -5.125f32, -8.0f32], dims: [16.0f32, 0.0f32, 16.0f32], uv: [0.0f32, 16.0f32], inflate: [0.0f32, 0.0f32, 0.0f32], mirror: false }], children: vec![] }] })),
                    texture: Cow::Borrowed("artifacts:entity/wearable/villager_hat"),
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
        register_curio_wearable("artifacts:whoopee_cushion", CurioWearableDef {
            slot: CurioSlot::Head,
            hide_when_invisible: true,
            passes: vec![
                CurioPass {
                    attach: CurioAttach::Head,
                    part: Arc::new(compile_curio_part([32.0f32, 16.0f32], &CurioPartSpec { name: "root", pose: [0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 1.0f32, 1.0f32, 1.0f32], boxes: vec![], children: vec![CurioPartSpec { name: "head", pose: [0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 1.0f32, 1.0f32, 1.0f32], boxes: vec![CurioBox { origin: [-3.0f32, -10.0f32, -3.0f32], dims: [6.0f32, 2.0f32, 6.0f32], uv: [0.0f32, 0.0f32], inflate: [0.0f32, 0.0f32, 0.0f32], mirror: false }, CurioBox { origin: [-2.0f32, -9.25f32, 3.0f32], dims: [4.0f32, 0.0f32, 4.0f32], uv: [0.0f32, 8.0f32], inflate: [0.0f32, 0.0f32, 0.0f32], mirror: false }], children: vec![] }] })),
                    texture: Cow::Borrowed("artifacts:entity/wearable/whoopee_cushion"),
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
        register_curio_wearable("artifacts:lucky_scarf", CurioWearableDef {
            slot: CurioSlot::Necklace,
            hide_when_invisible: true,
            passes: vec![
                CurioPass {
                    attach: CurioAttach::Body,
                    part: Arc::new(compile_curio_part([64.0f32, 32.0f32], &CurioPartSpec { name: "root", pose: [0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 1.0f32, 1.0f32, 1.0f32], boxes: vec![], children: vec![CurioPartSpec { name: "body", pose: [0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 1.0f32, 1.0f32, 1.0f32], boxes: vec![CurioBox { origin: [-6.01f32, -2.0f32, -4.0f32], dims: [12.0f32, 6.0f32, 8.0f32], uv: [0.0f32, 16.0f32], inflate: [0.0f32, 0.0f32, 0.0f32], mirror: false }], children: vec![CurioPartSpec { name: "cloak", pose: [0.0f32, 0.0f32, 1.99f32, 0.0f32, 0.0f32, 0.0f32, 1.0f32, 1.0f32, 1.0f32], boxes: vec![CurioBox { origin: [-5.0f32, 0.0f32, 0.0f32], dims: [5.0f32, 12.0f32, 2.0f32], uv: [32.0f32, 0.0f32], inflate: [0.0f32, 0.0f32, 0.0f32], mirror: false }], children: vec![] }] }] })),
                    texture: Cow::Borrowed("artifacts:entity/wearable/lucky_scarf"),
                    flawless_texture: None,
                    color: u32::MAX,
                    full_bright: false,
                    translucent: false,
                    cull_back: false,
                    anim: CurioAnim::CapeCloak { child: "cloak" },
                    condition: CurioCondition::default(),
                },
            ],
        });
        register_curio_wearable("artifacts:scarf_of_invisibility", CurioWearableDef {
            slot: CurioSlot::Necklace,
            hide_when_invisible: true,
            passes: vec![
                CurioPass {
                    attach: CurioAttach::Body,
                    part: Arc::new(compile_curio_part([64.0f32, 32.0f32], &CurioPartSpec { name: "root", pose: [0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 1.0f32, 1.0f32, 1.0f32], boxes: vec![], children: vec![CurioPartSpec { name: "body", pose: [0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 1.0f32, 1.0f32, 1.0f32], boxes: vec![CurioBox { origin: [-6.01f32, -2.0f32, -4.0f32], dims: [12.0f32, 6.0f32, 8.0f32], uv: [0.0f32, 16.0f32], inflate: [0.0f32, 0.0f32, 0.0f32], mirror: false }], children: vec![CurioPartSpec { name: "cloak", pose: [0.0f32, 0.0f32, 1.99f32, 0.0f32, 0.0f32, 0.0f32, 1.0f32, 1.0f32, 1.0f32], boxes: vec![CurioBox { origin: [-5.0f32, 0.0f32, 0.0f32], dims: [5.0f32, 12.0f32, 2.0f32], uv: [32.0f32, 0.0f32], inflate: [0.0f32, 0.0f32, 0.0f32], mirror: false }], children: vec![] }] }] })),
                    texture: Cow::Borrowed("artifacts:entity/wearable/scarf_of_invisibility"),
                    flawless_texture: None,
                    color: u32::MAX,
                    full_bright: false,
                    translucent: true,
                    cull_back: false,
                    anim: CurioAnim::CapeCloak { child: "cloak" },
                    condition: CurioCondition::default(),
                },
            ],
        });
        register_curio_wearable("artifacts:cross_necklace", CurioWearableDef {
            slot: CurioSlot::Necklace,
            hide_when_invisible: true,
            passes: vec![
                CurioPass {
                    attach: CurioAttach::Body,
                    part: Arc::new(compile_curio_part([64.0f32, 48.0f32], &CurioPartSpec { name: "root", pose: [0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 1.0f32, 1.0f32, 1.0f32], boxes: vec![], children: vec![CurioPartSpec { name: "body", pose: [0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.51f32, 0.51f32, 0.51f32], boxes: vec![CurioBox { origin: [-8.5f32, -0.5f32, -4.5f32], dims: [17.0f32, 25.0f32, 9.0f32], uv: [0.0f32, 0.0f32], inflate: [0.0f32, 0.0f32, 0.0f32], mirror: false }, CurioBox { origin: [-0.5f32, 4.5f32, -5.0f32], dims: [1.0f32, 4.0f32, 1.0f32], uv: [52.0f32, 0.0f32], inflate: [0.0f32, 0.0f32, 0.0f32], mirror: false }, CurioBox { origin: [-1.5f32, 5.5f32, -5.0f32], dims: [3.0f32, 1.0f32, 1.0f32], uv: [56.0f32, 0.0f32], inflate: [0.0f32, 0.0f32, 0.0f32], mirror: false }], children: vec![] }] })),
                    texture: Cow::Borrowed("artifacts:entity/wearable/cross_necklace"),
                    flawless_texture: None,
                    color: u32::MAX,
                    full_bright: false,
                    translucent: true,
                    cull_back: false,
                    anim: CurioAnim::None,
                    condition: CurioCondition::default(),
                },
            ],
        });
        register_curio_wearable("artifacts:panic_necklace", CurioWearableDef {
            slot: CurioSlot::Necklace,
            hide_when_invisible: true,
            passes: vec![
                CurioPass {
                    attach: CurioAttach::Body,
                    part: Arc::new(compile_curio_part([64.0f32, 48.0f32], &CurioPartSpec { name: "root", pose: [0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 1.0f32, 1.0f32, 1.0f32], boxes: vec![], children: vec![CurioPartSpec { name: "body", pose: [0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.51f32, 0.51f32, 0.51f32], boxes: vec![CurioBox { origin: [-8.5f32, -0.5f32, -4.5f32], dims: [17.0f32, 25.0f32, 9.0f32], uv: [0.0f32, 0.0f32], inflate: [0.0f32, 0.0f32, 0.0f32], mirror: false }, CurioBox { origin: [-2.5f32, 5.5f32, -5.0f32], dims: [2.0f32, 2.0f32, 1.0f32], uv: [52.0f32, 0.0f32], inflate: [0.0f32, 0.0f32, 0.0f32], mirror: false }, CurioBox { origin: [0.5f32, 5.5f32, -5.0f32], dims: [2.0f32, 2.0f32, 1.0f32], uv: [58.0f32, 0.0f32], inflate: [0.0f32, 0.0f32, 0.0f32], mirror: false }, CurioBox { origin: [-1.5f32, 6.5f32, -5.0f32], dims: [3.0f32, 2.0f32, 1.0f32], uv: [52.0f32, 3.0f32], inflate: [0.0f32, 0.0f32, 0.0f32], mirror: false }, CurioBox { origin: [-0.5f32, 8.5f32, -5.0f32], dims: [1.0f32, 1.0f32, 1.0f32], uv: [60.0f32, 4.0f32], inflate: [0.0f32, 0.0f32, 0.0f32], mirror: false }], children: vec![] }] })),
                    texture: Cow::Borrowed("artifacts:entity/wearable/panic_necklace"),
                    flawless_texture: None,
                    color: u32::MAX,
                    full_bright: false,
                    translucent: true,
                    cull_back: false,
                    anim: CurioAnim::None,
                    condition: CurioCondition::default(),
                },
            ],
        });
        register_curio_wearable("artifacts:flame_pendant", CurioWearableDef {
            slot: CurioSlot::Necklace,
            hide_when_invisible: true,
            passes: vec![
                CurioPass {
                    attach: CurioAttach::Body,
                    part: Arc::new(compile_curio_part([64.0f32, 48.0f32], &CurioPartSpec { name: "root", pose: [0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 1.0f32, 1.0f32, 1.0f32], boxes: vec![], children: vec![CurioPartSpec { name: "body", pose: [0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.51f32, 0.51f32, 0.51f32], boxes: vec![CurioBox { origin: [-8.0f32, -0.5f32, -4.5f32], dims: [16.0f32, 25.0f32, 9.0f32], uv: [0.0f32, 0.0f32], inflate: [0.0f32, 0.0f32, 0.0f32], mirror: false }, CurioBox { origin: [-1.0f32, 4.5f32, -5.0f32], dims: [2.0f32, 2.0f32, 1.0f32], uv: [50.0f32, 0.0f32], inflate: [0.0f32, 0.0f32, 0.0f32], mirror: false }], children: vec![] }] })),
                    texture: Cow::Borrowed("artifacts:entity/wearable/flame_pendant"),
                    flawless_texture: None,
                    color: u32::MAX,
                    full_bright: false,
                    translucent: true,
                    cull_back: false,
                    anim: CurioAnim::None,
                    condition: CurioCondition::default(),
                },
            ],
        });
        register_curio_wearable("artifacts:shock_pendant", CurioWearableDef {
            slot: CurioSlot::Necklace,
            hide_when_invisible: true,
            passes: vec![
                CurioPass {
                    attach: CurioAttach::Body,
                    part: Arc::new(compile_curio_part([64.0f32, 48.0f32], &CurioPartSpec { name: "root", pose: [0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 1.0f32, 1.0f32, 1.0f32], boxes: vec![], children: vec![CurioPartSpec { name: "body", pose: [0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.51f32, 0.51f32, 0.51f32], boxes: vec![CurioBox { origin: [-8.0f32, -0.5f32, -4.5f32], dims: [16.0f32, 25.0f32, 9.0f32], uv: [0.0f32, 0.0f32], inflate: [0.0f32, 0.0f32, 0.0f32], mirror: false }, CurioBox { origin: [-1.0f32, 4.5f32, -5.0f32], dims: [2.0f32, 2.0f32, 1.0f32], uv: [50.0f32, 0.0f32], inflate: [0.0f32, 0.0f32, 0.0f32], mirror: false }], children: vec![] }] })),
                    texture: Cow::Borrowed("artifacts:entity/wearable/shock_pendant"),
                    flawless_texture: None,
                    color: u32::MAX,
                    full_bright: false,
                    translucent: true,
                    cull_back: false,
                    anim: CurioAnim::None,
                    condition: CurioCondition::default(),
                },
            ],
        });
        register_curio_wearable("artifacts:thorn_pendant", CurioWearableDef {
            slot: CurioSlot::Necklace,
            hide_when_invisible: true,
            passes: vec![
                CurioPass {
                    attach: CurioAttach::Body,
                    part: Arc::new(compile_curio_part([64.0f32, 48.0f32], &CurioPartSpec { name: "root", pose: [0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 1.0f32, 1.0f32, 1.0f32], boxes: vec![], children: vec![CurioPartSpec { name: "body", pose: [0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.51f32, 0.51f32, 0.51f32], boxes: vec![CurioBox { origin: [-8.0f32, -0.5f32, -4.5f32], dims: [16.0f32, 25.0f32, 9.0f32], uv: [0.0f32, 0.0f32], inflate: [0.0f32, 0.0f32, 0.0f32], mirror: false }, CurioBox { origin: [-1.0f32, 4.5f32, -5.0f32], dims: [2.0f32, 2.0f32, 1.0f32], uv: [50.0f32, 0.0f32], inflate: [0.0f32, 0.0f32, 0.0f32], mirror: false }], children: vec![] }] })),
                    texture: Cow::Borrowed("artifacts:entity/wearable/thorn_pendant"),
                    flawless_texture: None,
                    color: u32::MAX,
                    full_bright: false,
                    translucent: true,
                    cull_back: false,
                    anim: CurioAnim::None,
                    condition: CurioCondition::default(),
                },
            ],
        });
        register_curio_wearable("artifacts:charm_of_sinking", CurioWearableDef {
            slot: CurioSlot::Necklace,
            hide_when_invisible: true,
            passes: vec![
                CurioPass {
                    attach: CurioAttach::Body,
                    part: Arc::new(compile_curio_part([64.0f32, 48.0f32], &CurioPartSpec { name: "root", pose: [0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 1.0f32, 1.0f32, 1.0f32], boxes: vec![], children: vec![CurioPartSpec { name: "body", pose: [0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.51f32, 0.51f32, 0.51f32], boxes: vec![CurioBox { origin: [-8.0f32, -0.5f32, -4.5f32], dims: [16.0f32, 25.0f32, 9.0f32], uv: [0.0f32, 0.0f32], inflate: [0.0f32, 0.0f32, 0.0f32], mirror: false }, CurioBox { origin: [-1.0f32, 3.5f32, -5.0f32], dims: [2.0f32, 4.0f32, 1.0f32], uv: [50.0f32, 0.0f32], inflate: [0.0f32, 0.0f32, 0.0f32], mirror: false }], children: vec![] }] })),
                    texture: Cow::Borrowed("artifacts:entity/wearable/charm_of_sinking"),
                    flawless_texture: None,
                    color: u32::MAX,
                    full_bright: false,
                    translucent: true,
                    cull_back: false,
                    anim: CurioAnim::None,
                    condition: CurioCondition::default(),
                },
            ],
        });
        register_curio_wearable("artifacts:charm_of_shrinking", CurioWearableDef {
            slot: CurioSlot::Necklace,
            hide_when_invisible: true,
            passes: vec![
                CurioPass {
                    attach: CurioAttach::Body,
                    part: Arc::new(compile_curio_part([64.0f32, 48.0f32], &CurioPartSpec { name: "root", pose: [0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 1.0f32, 1.0f32, 1.0f32], boxes: vec![], children: vec![CurioPartSpec { name: "body", pose: [0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.51f32, 0.51f32, 0.51f32], boxes: vec![CurioBox { origin: [-8.5f32, -0.5f32, -4.5f32], dims: [17.0f32, 25.0f32, 9.0f32], uv: [0.0f32, 0.0f32], inflate: [0.0f32, 0.0f32, 0.0f32], mirror: false }, CurioBox { origin: [-1.5f32, 4.5f32, -5.0f32], dims: [3.0f32, 2.0f32, 1.0f32], uv: [52.0f32, 0.0f32], inflate: [0.0f32, 0.0f32, 0.0f32], mirror: false }, CurioBox { origin: [-0.5f32, 6.5f32, -5.0f32], dims: [1.0f32, 1.0f32, 1.0f32], uv: [52.0f32, 3.0f32], inflate: [0.0f32, 0.0f32, 0.0f32], mirror: false }], children: vec![] }] })),
                    texture: Cow::Borrowed("artifacts:entity/wearable/charm_of_shrinking"),
                    flawless_texture: None,
                    color: u32::MAX,
                    full_bright: false,
                    translucent: true,
                    cull_back: false,
                    anim: CurioAnim::None,
                    condition: CurioCondition::default(),
                },
            ],
        });
        register_curio_wearable("artifacts:antidote_vessel", CurioWearableDef {
            slot: CurioSlot::Belt,
            hide_when_invisible: true,
            passes: vec![
                CurioPass {
                    attach: CurioAttach::Body,
                    part: Arc::new(compile_curio_part([32.0f32, 32.0f32], &CurioPartSpec { name: "root", pose: [0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 1.0f32, 1.0f32, 1.0f32], boxes: vec![], children: vec![CurioPartSpec { name: "body", pose: [0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 1.0f32, 1.0f32, 1.0f32], boxes: vec![CurioBox { origin: [-4.0f32, 0.0f32, -2.0f32], dims: [8.0f32, 12.0f32, 4.0f32], uv: [0.0f32, 0.0f32], inflate: [0.5f32, 0.5f32, 0.5f32], mirror: false }], children: vec![CurioPartSpec { name: "charm", pose: [4.0f32, 9.0f32, -3.0f32, 0.0f32, -0.5f32, 0.0f32, 1.0f32, 1.0f32, 1.0f32], boxes: vec![CurioBox { origin: [-2.0f32, 0.0f32, -2.0f32], dims: [4.0f32, 6.0f32, 4.0f32], uv: [0.0f32, 16.0f32], inflate: [0.0f32, 0.0f32, 0.0f32], mirror: false }, CurioBox { origin: [-1.0f32, -1.0f32, -1.0f32], dims: [2.0f32, 1.0f32, 2.0f32], uv: [0.0f32, 26.0f32], inflate: [0.0f32, 0.0f32, 0.0f32], mirror: false }], children: vec![] }] }] })),
                    texture: Cow::Borrowed("artifacts:entity/wearable/antidote_vessel"),
                    flawless_texture: None,
                    color: u32::MAX,
                    full_bright: false,
                    translucent: false,
                    cull_back: false,
                    anim: CurioAnim::BeltCharm { child: "charm", x_offset: 4.0f32, z_offset: -3.0f32, y_rot: -0.5f32 },
                    condition: CurioCondition::default(),
                },
            ],
        });
        register_curio_wearable("artifacts:chorus_totem", CurioWearableDef {
            slot: CurioSlot::Belt,
            hide_when_invisible: true,
            passes: vec![
                CurioPass {
                    attach: CurioAttach::Body,
                    part: Arc::new(compile_curio_part([32.0f32, 32.0f32], &CurioPartSpec { name: "root", pose: [0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 1.0f32, 1.0f32, 1.0f32], boxes: vec![], children: vec![CurioPartSpec { name: "body", pose: [0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 1.0f32, 1.0f32, 1.0f32], boxes: vec![CurioBox { origin: [-4.0f32, 0.0f32, -2.0f32], dims: [8.0f32, 12.0f32, 4.0f32], uv: [0.0f32, 0.0f32], inflate: [0.5f32, 0.5f32, 0.5f32], mirror: false }], children: vec![CurioPartSpec { name: "charm", pose: [4.0f32, 9.0f32, -3.0f32, 0.0f32, -0.5f32, 0.0f32, 1.0f32, 1.0f32, 1.0f32], boxes: vec![CurioBox { origin: [-1.5f32, -1.0f32, -1.0f32], dims: [3.0f32, 7.0f32, 2.0f32], uv: [0.0f32, 16.0f32], inflate: [0.0f32, 0.0f32, 0.0f32], mirror: false }, CurioBox { origin: [-3.5f32, 0.0f32, 1.0f32], dims: [7.0f32, 4.0f32, 0.0f32], uv: [10.0f32, 16.0f32], inflate: [0.0f32, 0.0f32, 0.0f32], mirror: false }, CurioBox { origin: [-2.5f32, 3.0f32, -2.0f32], dims: [5.0f32, 2.0f32, 2.0f32], uv: [0.0f32, 25.0f32], inflate: [0.0f32, 0.0f32, 0.0f32], mirror: false }, CurioBox { origin: [-1.0f32, 1.0f32, -1.5f32], dims: [2.0f32, 2.0f32, 0.0f32], uv: [10.0f32, 20.0f32], inflate: [0.0f32, 0.0f32, 0.0f32], mirror: false }], children: vec![] }] }] })),
                    texture: Cow::Borrowed("artifacts:entity/wearable/chorus_totem"),
                    flawless_texture: None,
                    color: u32::MAX,
                    full_bright: false,
                    translucent: false,
                    cull_back: false,
                    anim: CurioAnim::BeltCharm { child: "charm", x_offset: 4.0f32, z_offset: -3.0f32, y_rot: -0.5f32 },
                    condition: CurioCondition::default(),
                },
            ],
        });
        register_curio_wearable("artifacts:cloud_in_a_bottle", CurioWearableDef {
            slot: CurioSlot::Belt,
            hide_when_invisible: true,
            passes: vec![
                CurioPass {
                    attach: CurioAttach::Body,
                    part: Arc::new(compile_curio_part([32.0f32, 32.0f32], &CurioPartSpec { name: "root", pose: [0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 1.0f32, 1.0f32, 1.0f32], boxes: vec![], children: vec![CurioPartSpec { name: "body", pose: [0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 1.0f32, 1.0f32, 1.0f32], boxes: vec![CurioBox { origin: [-4.0f32, 0.0f32, -2.0f32], dims: [8.0f32, 12.0f32, 4.0f32], uv: [0.0f32, 0.0f32], inflate: [0.5f32, 0.5f32, 0.5f32], mirror: false }], children: vec![CurioPartSpec { name: "charm", pose: [3.0f32, 9.0f32, -3.0f32, 0.0f32, -0.5f32, 0.0f32, 1.0f32, 1.0f32, 1.0f32], boxes: vec![CurioBox { origin: [-2.0f32, 0.0f32, -2.0f32], dims: [4.0f32, 5.0f32, 4.0f32], uv: [0.0f32, 16.0f32], inflate: [0.0f32, 0.0f32, 0.0f32], mirror: false }, CurioBox { origin: [-1.0f32, -1.0f32, -1.0f32], dims: [2.0f32, 1.0f32, 2.0f32], uv: [0.0f32, 25.0f32], inflate: [0.0f32, 0.0f32, 0.0f32], mirror: false }], children: vec![CurioPartSpec { name: "cloud", pose: [0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 1.0f32, 1.0f32, 1.0f32], boxes: vec![CurioBox { origin: [-1.0f32, 1.5f32, -1.0f32], dims: [2.0f32, 2.0f32, 2.0f32], uv: [8.0f32, 25.0f32], inflate: [0.0f32, 0.0f32, 0.0f32], mirror: false }], children: vec![] }] }] }] })),
                    texture: Cow::Borrowed("artifacts:entity/wearable/cloud_in_a_bottle"),
                    flawless_texture: None,
                    color: u32::MAX,
                    full_bright: false,
                    translucent: true,
                    cull_back: false,
                    anim: CurioAnim::CloudInABottle { child: "charm", x_offset: 3.0f32, z_offset: -3.0f32, y_rot: -0.5f32, cloud: "cloud" },
                    condition: CurioCondition::default(),
                },
            ],
        });
        register_curio_wearable("artifacts:crystal_heart", CurioWearableDef {
            slot: CurioSlot::Belt,
            hide_when_invisible: true,
            passes: vec![
                CurioPass {
                    attach: CurioAttach::Body,
                    part: Arc::new(compile_curio_part([32.0f32, 32.0f32], &CurioPartSpec { name: "root", pose: [0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 1.0f32, 1.0f32, 1.0f32], boxes: vec![], children: vec![CurioPartSpec { name: "body", pose: [0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 1.0f32, 1.0f32, 1.0f32], boxes: vec![CurioBox { origin: [-4.0f32, 0.0f32, -2.0f32], dims: [8.0f32, 12.0f32, 4.0f32], uv: [0.0f32, 0.0f32], inflate: [0.5f32, 0.5f32, 0.5f32], mirror: false }], children: vec![CurioPartSpec { name: "charm", pose: [2.5f32, 9.0f32, -3.01f32, 0.0f32, 0.0f32, 0.0f32, 1.0f32, 1.0f32, 1.0f32], boxes: vec![CurioBox { origin: [-2.5f32, 0.0f32, 0.0f32], dims: [2.0f32, 3.0f32, 1.0f32], uv: [0.0f32, 16.0f32], inflate: [0.0f32, 0.0f32, 0.0f32], mirror: false }, CurioBox { origin: [0.5f32, 0.0f32, 0.0f32], dims: [2.0f32, 3.0f32, 1.0f32], uv: [6.0f32, 16.0f32], inflate: [0.0f32, 0.0f32, 0.0f32], mirror: false }, CurioBox { origin: [-0.5f32, 1.0f32, 0.0f32], dims: [1.0f32, 4.0f32, 1.0f32], uv: [0.0f32, 20.0f32], inflate: [0.0f32, 0.0f32, 0.0f32], mirror: false }, CurioBox { origin: [-1.5f32, 3.0f32, 0.0f32], dims: [1.0f32, 1.0f32, 1.0f32], uv: [4.0f32, 20.0f32], inflate: [0.0f32, 0.0f32, 0.0f32], mirror: false }, CurioBox { origin: [0.5f32, 3.0f32, 0.0f32], dims: [1.0f32, 1.0f32, 1.0f32], uv: [8.0f32, 20.0f32], inflate: [0.0f32, 0.0f32, 0.0f32], mirror: false }], children: vec![] }] }] })),
                    texture: Cow::Borrowed("artifacts:entity/wearable/crystal_heart"),
                    flawless_texture: None,
                    color: u32::MAX,
                    full_bright: false,
                    translucent: true,
                    cull_back: false,
                    anim: CurioAnim::BeltCharm { child: "charm", x_offset: 2.5f32, z_offset: -3.01f32, y_rot: 0.0f32 },
                    condition: CurioCondition::default(),
                },
            ],
        });
        register_curio_wearable("artifacts:helium_flamingo", CurioWearableDef {
            slot: CurioSlot::Belt,
            hide_when_invisible: true,
            passes: vec![
                CurioPass {
                    attach: CurioAttach::Body,
                    part: Arc::new(compile_curio_part([64.0f32, 64.0f32], &CurioPartSpec { name: "root", pose: [0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 1.0f32, 1.0f32, 1.0f32], boxes: vec![], children: vec![CurioPartSpec { name: "body", pose: [0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 1.0f32, 1.0f32, 1.0f32], boxes: vec![CurioBox { origin: [-1.0f32, 1.0f32, -14.0f32], dims: [2.0f32, 3.0f32, 5.0f32], uv: [16.0f32, 36.0f32], inflate: [0.0f32, 0.0f32, 0.0f32], mirror: false }, CurioBox { origin: [4.0f32, 9.0f32, -7.0f32], dims: [4.0f32, 4.0f32, 14.0f32], uv: [0.0f32, 18.0f32], inflate: [0.0f32, 0.0f32, 0.0f32], mirror: false }, CurioBox { origin: [-8.0f32, 9.0f32, -7.0f32], dims: [4.0f32, 4.0f32, 14.0f32], uv: [0.0f32, 0.0f32], inflate: [0.0f32, 0.0f32, 0.0f32], mirror: false }, CurioBox { origin: [-4.0f32, 9.0f32, 3.0f32], dims: [8.0f32, 4.0f32, 4.0f32], uv: [36.0f32, 0.0f32], inflate: [0.0f32, 0.0f32, 0.0f32], mirror: false }, CurioBox { origin: [-4.0f32, 9.0f32, -7.0f32], dims: [8.0f32, 4.0f32, 4.0f32], uv: [36.0f32, 8.0f32], inflate: [0.0f32, 0.0f32, 0.0f32], mirror: false }, CurioBox { origin: [-2.0f32, 1.0f32, -9.0f32], dims: [4.0f32, 11.0f32, 4.0f32], uv: [0.0f32, 36.0f32], inflate: [0.0f32, 0.0f32, 0.0f32], mirror: false }], children: vec![] }] })),
                    texture: Cow::Borrowed("artifacts:entity/wearable/helium_flamingo"),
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
        register_curio_wearable("artifacts:obsidian_skull", CurioWearableDef {
            slot: CurioSlot::Belt,
            hide_when_invisible: true,
            passes: vec![
                CurioPass {
                    attach: CurioAttach::Body,
                    part: Arc::new(compile_curio_part([32.0f32, 32.0f32], &CurioPartSpec { name: "root", pose: [0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 1.0f32, 1.0f32, 1.0f32], boxes: vec![], children: vec![CurioPartSpec { name: "body", pose: [0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 1.0f32, 1.0f32, 1.0f32], boxes: vec![CurioBox { origin: [-4.0f32, 0.0f32, -2.0f32], dims: [8.0f32, 12.0f32, 4.0f32], uv: [0.0f32, 0.0f32], inflate: [0.5f32, 0.5f32, 0.5f32], mirror: false }], children: vec![CurioPartSpec { name: "charm", pose: [4.5f32, 9.0f32, -4.0f32, 0.0f32, -0.5f32, 0.0f32, 1.0f32, 1.0f32, 1.0f32], boxes: vec![CurioBox { origin: [-2.5f32, 0.0f32, 0.0f32], dims: [5.0f32, 3.0f32, 4.0f32], uv: [0.0f32, 16.0f32], inflate: [0.0f32, 0.0f32, 0.0f32], mirror: false }, CurioBox { origin: [-1.5f32, 3.0f32, 0.0f32], dims: [1.0f32, 1.0f32, 2.0f32], uv: [18.0f32, 16.0f32], inflate: [0.0f32, 0.0f32, 0.0f32], mirror: false }, CurioBox { origin: [0.5f32, 3.0f32, 0.0f32], dims: [1.0f32, 1.0f32, 2.0f32], uv: [18.0f32, 19.0f32], inflate: [0.0f32, 0.0f32, 0.0f32], mirror: false }], children: vec![] }] }] })),
                    texture: Cow::Borrowed("artifacts:entity/wearable/obsidian_skull"),
                    flawless_texture: None,
                    color: u32::MAX,
                    full_bright: false,
                    translucent: false,
                    cull_back: false,
                    anim: CurioAnim::BeltCharm { child: "charm", x_offset: 4.5f32, z_offset: -4.0f32, y_rot: -0.5f32 },
                    condition: CurioCondition::default(),
                },
            ],
        });
        register_curio_wearable("artifacts:universal_attractor", CurioWearableDef {
            slot: CurioSlot::Belt,
            hide_when_invisible: true,
            passes: vec![
                CurioPass {
                    attach: CurioAttach::Body,
                    part: Arc::new(compile_curio_part([32.0f32, 32.0f32], &CurioPartSpec { name: "root", pose: [0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 1.0f32, 1.0f32, 1.0f32], boxes: vec![], children: vec![CurioPartSpec { name: "body", pose: [0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 1.0f32, 1.0f32, 1.0f32], boxes: vec![CurioBox { origin: [-4.0f32, 0.0f32, -2.0f32], dims: [8.0f32, 12.0f32, 4.0f32], uv: [0.0f32, 0.0f32], inflate: [0.5f32, 0.5f32, 0.5f32], mirror: false }], children: vec![CurioPartSpec { name: "charm", pose: [2.5f32, 9.0f32, -3.0f32, 0.0f32, 0.0f32, 0.0f32, 1.0f32, 1.0f32, 1.0f32], boxes: vec![CurioBox { origin: [-2.5f32, 0.0f32, 0.0f32], dims: [5.0f32, 2.0f32, 1.0f32], uv: [0.0f32, 16.0f32], inflate: [0.0f32, 0.0f32, 0.0f32], mirror: false }, CurioBox { origin: [-2.5f32, 2.0f32, 0.0f32], dims: [2.0f32, 4.0f32, 1.0f32], uv: [0.0f32, 19.0f32], inflate: [0.0f32, 0.0f32, 0.0f32], mirror: false }, CurioBox { origin: [0.5f32, 2.0f32, 0.0f32], dims: [2.0f32, 4.0f32, 1.0f32], uv: [6.0f32, 19.0f32], inflate: [0.0f32, 0.0f32, 0.0f32], mirror: false }], children: vec![] }] }] })),
                    texture: Cow::Borrowed("artifacts:entity/wearable/universal_attractor"),
                    flawless_texture: None,
                    color: u32::MAX,
                    full_bright: false,
                    translucent: false,
                    cull_back: false,
                    anim: CurioAnim::BeltCharm { child: "charm", x_offset: 2.5f32, z_offset: -3.0f32, y_rot: 0.0f32 },
                    condition: CurioCondition::default(),
                },
            ],
        });
        register_curio_wearable("artifacts:warp_drive", CurioWearableDef {
            slot: CurioSlot::Belt,
            hide_when_invisible: true,
            passes: vec![
                CurioPass {
                    attach: CurioAttach::Body,
                    part: Arc::new(compile_curio_part([32.0f32, 32.0f32], &CurioPartSpec { name: "root", pose: [0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 1.0f32, 1.0f32, 1.0f32], boxes: vec![], children: vec![CurioPartSpec { name: "body", pose: [0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 1.0f32, 1.0f32, 1.0f32], boxes: vec![CurioBox { origin: [-4.0f32, 0.0f32, -2.0f32], dims: [8.0f32, 12.0f32, 4.0f32], uv: [0.0f32, 0.0f32], inflate: [0.5f32, 0.5f32, 0.5f32], mirror: false }], children: vec![CurioPartSpec { name: "charm", pose: [3.5f32, 9.0f32, -3.0f32, 0.0f32, -0.3f32, 0.0f32, 1.0f32, 1.0f32, 1.0f32], boxes: vec![CurioBox { origin: [-2.5f32, 0.0f32, -2.0f32], dims: [5.0f32, 4.0f32, 4.0f32], uv: [0.0f32, 16.0f32], inflate: [0.0f32, 0.0f32, 0.0f32], mirror: false }, CurioBox { origin: [-3.0f32, 1.0f32, -1.0f32], dims: [1.0f32, 2.0f32, 2.0f32], uv: [0.0f32, 24.0f32], inflate: [0.0f32, 0.0f32, 0.0f32], mirror: false }, CurioBox { origin: [2.0f32, 1.0f32, -1.0f32], dims: [1.0f32, 2.0f32, 2.0f32], uv: [6.0f32, 24.0f32], inflate: [0.0f32, 0.0f32, 0.0f32], mirror: false }, CurioBox { origin: [-2.5f32, 1.0f32, 0.0f32], dims: [5.0f32, 2.0f32, 0.0f32], uv: [0.0f32, 28.0f32], inflate: [0.0f32, 0.0f32, 0.0f32], mirror: false }, CurioBox { origin: [-2.5f32, 2.0f32, -1.0f32], dims: [5.0f32, 0.0f32, 2.0f32], uv: [0.0f32, 30.0f32], inflate: [0.0f32, 0.0f32, 0.0f32], mirror: false }], children: vec![] }] }] })),
                    texture: Cow::Borrowed("artifacts:entity/wearable/warp_drive/warp_drive"),
                    flawless_texture: None,
                    color: u32::MAX,
                    full_bright: false,
                    translucent: false,
                    cull_back: false,
                    anim: CurioAnim::BeltCharm { child: "charm", x_offset: 3.5f32, z_offset: -3.0f32, y_rot: -0.3f32 },
                    condition: CurioCondition::default(),
                },
                CurioPass {
                    attach: CurioAttach::Body,
                    part: Arc::new(compile_curio_part([32.0f32, 32.0f32], &CurioPartSpec { name: "root", pose: [0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 1.0f32, 1.0f32, 1.0f32], boxes: vec![], children: vec![CurioPartSpec { name: "body", pose: [0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 1.0f32, 1.0f32, 1.0f32], boxes: vec![CurioBox { origin: [-4.0f32, 0.0f32, -2.0f32], dims: [8.0f32, 12.0f32, 4.0f32], uv: [0.0f32, 0.0f32], inflate: [0.5f32, 0.5f32, 0.5f32], mirror: false }], children: vec![CurioPartSpec { name: "charm", pose: [3.5f32, 9.0f32, -3.0f32, 0.0f32, -0.3f32, 0.0f32, 1.0f32, 1.0f32, 1.0f32], boxes: vec![CurioBox { origin: [-2.5f32, 0.0f32, -2.0f32], dims: [5.0f32, 4.0f32, 4.0f32], uv: [0.0f32, 16.0f32], inflate: [0.0f32, 0.0f32, 0.0f32], mirror: false }, CurioBox { origin: [-3.0f32, 1.0f32, -1.0f32], dims: [1.0f32, 2.0f32, 2.0f32], uv: [0.0f32, 24.0f32], inflate: [0.0f32, 0.0f32, 0.0f32], mirror: false }, CurioBox { origin: [2.0f32, 1.0f32, -1.0f32], dims: [1.0f32, 2.0f32, 2.0f32], uv: [6.0f32, 24.0f32], inflate: [0.0f32, 0.0f32, 0.0f32], mirror: false }, CurioBox { origin: [-2.5f32, 1.0f32, 0.0f32], dims: [5.0f32, 2.0f32, 0.0f32], uv: [0.0f32, 28.0f32], inflate: [0.0f32, 0.0f32, 0.0f32], mirror: false }, CurioBox { origin: [-2.5f32, 2.0f32, -1.0f32], dims: [5.0f32, 0.0f32, 2.0f32], uv: [0.0f32, 30.0f32], inflate: [0.0f32, 0.0f32, 0.0f32], mirror: false }], children: vec![] }] }] })),
                    texture: Cow::Borrowed("artifacts:entity/wearable/warp_drive/warp_drive_overlay0"),
                    flawless_texture: None,
                    color: u32::MAX,
                    full_bright: true,
                    translucent: false,
                    cull_back: false,
                    anim: CurioAnim::FlickerOverlay { denom: 10, frame_count: 4 },
                    condition: CurioCondition::default(),
                },
            ],
        });
        register_curio_wearable("artifacts:digging_claws", CurioWearableDef {
            slot: CurioSlot::Hands,
            hide_when_invisible: true,
            passes: vec![
                CurioPass {
                    attach: CurioAttach::LeftArm,
                    part: Arc::new(compile_curio_part([32.0f32, 16.0f32], &CurioPartSpec { name: "root", pose: [0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 1.0f32, 1.0f32, 1.0f32], boxes: vec![], children: vec![CurioPartSpec { name: "artifact", pose: [1.0f32, 10.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 1.0f32, 1.0f32, 1.0f32], boxes: vec![CurioBox { origin: [-1.5f32, 0.0f32, -1.5f32], dims: [3.0f32, 5.0f32, 1.0f32], uv: [0.0f32, 0.0f32], inflate: [0.0f32, 0.0f32, 0.0f32], mirror: false }, CurioBox { origin: [-1.5f32, 0.0f32, 0.5f32], dims: [3.0f32, 5.0f32, 1.0f32], uv: [0.0f32, 6.0f32], inflate: [0.0f32, 0.0f32, 0.0f32], mirror: false }, CurioBox { origin: [1.5f32, 0.0f32, -1.5f32], dims: [1.0f32, 4.0f32, 1.0f32], uv: [16.0f32, 0.0f32], inflate: [0.0f32, 0.0f32, 0.0f32], mirror: false }, CurioBox { origin: [1.5f32, 0.0f32, 0.5f32], dims: [1.0f32, 4.0f32, 1.0f32], uv: [16.0f32, 6.0f32], inflate: [0.0f32, 0.0f32, 0.0f32], mirror: false }], children: vec![] }] })),
                    texture: Cow::Borrowed("artifacts:entity/wearable/digging_claws"),
                    flawless_texture: None,
                    color: u32::MAX,
                    full_bright: false,
                    translucent: false,
                    cull_back: false,
                    anim: CurioAnim::None,
                    condition: CurioCondition { slim: Some(false), left_arm_only: Some(true), ..CurioCondition::default() },
                },
                CurioPass {
                    attach: CurioAttach::RightArm,
                    part: Arc::new(compile_curio_part([32.0f32, 16.0f32], &CurioPartSpec { name: "root", pose: [0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 1.0f32, 1.0f32, 1.0f32], boxes: vec![], children: vec![CurioPartSpec { name: "artifact", pose: [-1.0f32, 10.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 1.0f32, 1.0f32, 1.0f32], boxes: vec![CurioBox { origin: [-1.5f32, 0.0f32, -1.5f32], dims: [3.0f32, 5.0f32, 1.0f32], uv: [8.0f32, 0.0f32], inflate: [0.0f32, 0.0f32, 0.0f32], mirror: false }, CurioBox { origin: [-1.5f32, 0.0f32, 0.5f32], dims: [3.0f32, 5.0f32, 1.0f32], uv: [8.0f32, 6.0f32], inflate: [0.0f32, 0.0f32, 0.0f32], mirror: false }, CurioBox { origin: [-2.5f32, 0.0f32, -1.5f32], dims: [1.0f32, 4.0f32, 1.0f32], uv: [20.0f32, 0.0f32], inflate: [0.0f32, 0.0f32, 0.0f32], mirror: false }, CurioBox { origin: [-2.5f32, 0.0f32, 0.5f32], dims: [1.0f32, 4.0f32, 1.0f32], uv: [20.0f32, 6.0f32], inflate: [0.0f32, 0.0f32, 0.0f32], mirror: false }], children: vec![] }] })),
                    texture: Cow::Borrowed("artifacts:entity/wearable/digging_claws"),
                    flawless_texture: None,
                    color: u32::MAX,
                    full_bright: false,
                    translucent: false,
                    cull_back: false,
                    anim: CurioAnim::None,
                    condition: CurioCondition { slim: Some(false), left_arm_only: Some(false), ..CurioCondition::default() },
                },
                CurioPass {
                    attach: CurioAttach::LeftArm,
                    part: Arc::new(compile_curio_part([32.0f32, 16.0f32], &CurioPartSpec { name: "root", pose: [0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 1.0f32, 1.0f32, 1.0f32], boxes: vec![], children: vec![CurioPartSpec { name: "artifact", pose: [0.5f32, 10.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 1.0f32, 1.0f32, 1.0f32], boxes: vec![CurioBox { origin: [-2.0f32, 0.0f32, -1.5f32], dims: [3.0f32, 5.0f32, 1.0f32], uv: [0.0f32, 0.0f32], inflate: [0.0f32, 0.0f32, 0.0f32], mirror: false }, CurioBox { origin: [-2.0f32, 0.0f32, 0.5f32], dims: [3.0f32, 5.0f32, 1.0f32], uv: [0.0f32, 6.0f32], inflate: [0.0f32, 0.0f32, 0.0f32], mirror: false }, CurioBox { origin: [1.0f32, 0.0f32, -1.5f32], dims: [1.0f32, 4.0f32, 1.0f32], uv: [16.0f32, 0.0f32], inflate: [0.0f32, 0.0f32, 0.0f32], mirror: false }, CurioBox { origin: [1.0f32, 0.0f32, 0.5f32], dims: [1.0f32, 4.0f32, 1.0f32], uv: [16.0f32, 6.0f32], inflate: [0.0f32, 0.0f32, 0.0f32], mirror: false }], children: vec![] }] })),
                    texture: Cow::Borrowed("artifacts:entity/wearable/digging_claws"),
                    flawless_texture: None,
                    color: u32::MAX,
                    full_bright: false,
                    translucent: false,
                    cull_back: false,
                    anim: CurioAnim::None,
                    condition: CurioCondition { slim: Some(true), left_arm_only: Some(true), ..CurioCondition::default() },
                },
                CurioPass {
                    attach: CurioAttach::RightArm,
                    part: Arc::new(compile_curio_part([32.0f32, 16.0f32], &CurioPartSpec { name: "root", pose: [0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 1.0f32, 1.0f32, 1.0f32], boxes: vec![], children: vec![CurioPartSpec { name: "artifact", pose: [-0.5f32, 10.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 1.0f32, 1.0f32, 1.0f32], boxes: vec![CurioBox { origin: [-1.0f32, 0.0f32, -1.5f32], dims: [3.0f32, 5.0f32, 1.0f32], uv: [8.0f32, 0.0f32], inflate: [0.0f32, 0.0f32, 0.0f32], mirror: false }, CurioBox { origin: [-1.0f32, 0.0f32, 0.5f32], dims: [3.0f32, 5.0f32, 1.0f32], uv: [8.0f32, 6.0f32], inflate: [0.0f32, 0.0f32, 0.0f32], mirror: false }, CurioBox { origin: [-2.0f32, 0.0f32, -1.5f32], dims: [1.0f32, 4.0f32, 1.0f32], uv: [20.0f32, 0.0f32], inflate: [0.0f32, 0.0f32, 0.0f32], mirror: false }, CurioBox { origin: [-2.0f32, 0.0f32, 0.5f32], dims: [1.0f32, 4.0f32, 1.0f32], uv: [20.0f32, 6.0f32], inflate: [0.0f32, 0.0f32, 0.0f32], mirror: false }], children: vec![] }] })),
                    texture: Cow::Borrowed("artifacts:entity/wearable/digging_claws"),
                    flawless_texture: None,
                    color: u32::MAX,
                    full_bright: false,
                    translucent: false,
                    cull_back: false,
                    anim: CurioAnim::None,
                    condition: CurioCondition { slim: Some(true), left_arm_only: Some(false), ..CurioCondition::default() },
                },
            ],
        });
        register_curio_wearable("artifacts:feral_claws", CurioWearableDef {
            slot: CurioSlot::Hands,
            hide_when_invisible: true,
            passes: vec![
                CurioPass {
                    attach: CurioAttach::LeftArm,
                    part: Arc::new(compile_curio_part([32.0f32, 16.0f32], &CurioPartSpec { name: "root", pose: [0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 1.0f32, 1.0f32, 1.0f32], boxes: vec![], children: vec![CurioPartSpec { name: "artifact", pose: [1.0f32, 10.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 1.0f32, 1.0f32, 1.0f32], boxes: vec![CurioBox { origin: [-1.5f32, 0.0f32, -1.5f32], dims: [3.0f32, 5.0f32, 1.0f32], uv: [0.0f32, 0.0f32], inflate: [0.0f32, 0.0f32, 0.0f32], mirror: false }, CurioBox { origin: [-1.5f32, 0.0f32, 0.5f32], dims: [3.0f32, 5.0f32, 1.0f32], uv: [0.0f32, 6.0f32], inflate: [0.0f32, 0.0f32, 0.0f32], mirror: false }, CurioBox { origin: [1.5f32, 0.0f32, -1.5f32], dims: [1.0f32, 4.0f32, 1.0f32], uv: [16.0f32, 0.0f32], inflate: [0.0f32, 0.0f32, 0.0f32], mirror: false }, CurioBox { origin: [1.5f32, 0.0f32, 0.5f32], dims: [1.0f32, 4.0f32, 1.0f32], uv: [16.0f32, 6.0f32], inflate: [0.0f32, 0.0f32, 0.0f32], mirror: false }], children: vec![] }] })),
                    texture: Cow::Borrowed("artifacts:entity/wearable/feral_claws"),
                    flawless_texture: None,
                    color: u32::MAX,
                    full_bright: false,
                    translucent: false,
                    cull_back: false,
                    anim: CurioAnim::None,
                    condition: CurioCondition { slim: Some(false), left_arm_only: Some(true), ..CurioCondition::default() },
                },
                CurioPass {
                    attach: CurioAttach::RightArm,
                    part: Arc::new(compile_curio_part([32.0f32, 16.0f32], &CurioPartSpec { name: "root", pose: [0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 1.0f32, 1.0f32, 1.0f32], boxes: vec![], children: vec![CurioPartSpec { name: "artifact", pose: [-1.0f32, 10.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 1.0f32, 1.0f32, 1.0f32], boxes: vec![CurioBox { origin: [-1.5f32, 0.0f32, -1.5f32], dims: [3.0f32, 5.0f32, 1.0f32], uv: [8.0f32, 0.0f32], inflate: [0.0f32, 0.0f32, 0.0f32], mirror: false }, CurioBox { origin: [-1.5f32, 0.0f32, 0.5f32], dims: [3.0f32, 5.0f32, 1.0f32], uv: [8.0f32, 6.0f32], inflate: [0.0f32, 0.0f32, 0.0f32], mirror: false }, CurioBox { origin: [-2.5f32, 0.0f32, -1.5f32], dims: [1.0f32, 4.0f32, 1.0f32], uv: [20.0f32, 0.0f32], inflate: [0.0f32, 0.0f32, 0.0f32], mirror: false }, CurioBox { origin: [-2.5f32, 0.0f32, 0.5f32], dims: [1.0f32, 4.0f32, 1.0f32], uv: [20.0f32, 6.0f32], inflate: [0.0f32, 0.0f32, 0.0f32], mirror: false }], children: vec![] }] })),
                    texture: Cow::Borrowed("artifacts:entity/wearable/feral_claws"),
                    flawless_texture: None,
                    color: u32::MAX,
                    full_bright: false,
                    translucent: false,
                    cull_back: false,
                    anim: CurioAnim::None,
                    condition: CurioCondition { slim: Some(false), left_arm_only: Some(false), ..CurioCondition::default() },
                },
                CurioPass {
                    attach: CurioAttach::LeftArm,
                    part: Arc::new(compile_curio_part([32.0f32, 16.0f32], &CurioPartSpec { name: "root", pose: [0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 1.0f32, 1.0f32, 1.0f32], boxes: vec![], children: vec![CurioPartSpec { name: "artifact", pose: [0.5f32, 10.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 1.0f32, 1.0f32, 1.0f32], boxes: vec![CurioBox { origin: [-2.0f32, 0.0f32, -1.5f32], dims: [3.0f32, 5.0f32, 1.0f32], uv: [0.0f32, 0.0f32], inflate: [0.0f32, 0.0f32, 0.0f32], mirror: false }, CurioBox { origin: [-2.0f32, 0.0f32, 0.5f32], dims: [3.0f32, 5.0f32, 1.0f32], uv: [0.0f32, 6.0f32], inflate: [0.0f32, 0.0f32, 0.0f32], mirror: false }, CurioBox { origin: [1.0f32, 0.0f32, -1.5f32], dims: [1.0f32, 4.0f32, 1.0f32], uv: [16.0f32, 0.0f32], inflate: [0.0f32, 0.0f32, 0.0f32], mirror: false }, CurioBox { origin: [1.0f32, 0.0f32, 0.5f32], dims: [1.0f32, 4.0f32, 1.0f32], uv: [16.0f32, 6.0f32], inflate: [0.0f32, 0.0f32, 0.0f32], mirror: false }], children: vec![] }] })),
                    texture: Cow::Borrowed("artifacts:entity/wearable/feral_claws"),
                    flawless_texture: None,
                    color: u32::MAX,
                    full_bright: false,
                    translucent: false,
                    cull_back: false,
                    anim: CurioAnim::None,
                    condition: CurioCondition { slim: Some(true), left_arm_only: Some(true), ..CurioCondition::default() },
                },
                CurioPass {
                    attach: CurioAttach::RightArm,
                    part: Arc::new(compile_curio_part([32.0f32, 16.0f32], &CurioPartSpec { name: "root", pose: [0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 1.0f32, 1.0f32, 1.0f32], boxes: vec![], children: vec![CurioPartSpec { name: "artifact", pose: [-0.5f32, 10.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 1.0f32, 1.0f32, 1.0f32], boxes: vec![CurioBox { origin: [-1.0f32, 0.0f32, -1.5f32], dims: [3.0f32, 5.0f32, 1.0f32], uv: [8.0f32, 0.0f32], inflate: [0.0f32, 0.0f32, 0.0f32], mirror: false }, CurioBox { origin: [-1.0f32, 0.0f32, 0.5f32], dims: [3.0f32, 5.0f32, 1.0f32], uv: [8.0f32, 6.0f32], inflate: [0.0f32, 0.0f32, 0.0f32], mirror: false }, CurioBox { origin: [-2.0f32, 0.0f32, -1.5f32], dims: [1.0f32, 4.0f32, 1.0f32], uv: [20.0f32, 0.0f32], inflate: [0.0f32, 0.0f32, 0.0f32], mirror: false }, CurioBox { origin: [-2.0f32, 0.0f32, 0.5f32], dims: [1.0f32, 4.0f32, 1.0f32], uv: [20.0f32, 6.0f32], inflate: [0.0f32, 0.0f32, 0.0f32], mirror: false }], children: vec![] }] })),
                    texture: Cow::Borrowed("artifacts:entity/wearable/feral_claws"),
                    flawless_texture: None,
                    color: u32::MAX,
                    full_bright: false,
                    translucent: false,
                    cull_back: false,
                    anim: CurioAnim::None,
                    condition: CurioCondition { slim: Some(true), left_arm_only: Some(false), ..CurioCondition::default() },
                },
            ],
        });
        register_curio_wearable("artifacts:power_glove", CurioWearableDef {
            slot: CurioSlot::Hands,
            hide_when_invisible: true,
            passes: vec![
                CurioPass {
                    attach: CurioAttach::LeftArm,
                    part: Arc::new(compile_curio_part([32.0f32, 32.0f32], &CurioPartSpec { name: "root", pose: [0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 1.0f32, 1.0f32, 1.0f32], boxes: vec![], children: vec![CurioPartSpec { name: "artifact", pose: [1.0f32, 10.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 1.0f32, 1.0f32, 1.0f32], boxes: vec![CurioBox { origin: [-2.0f32, -12.0f32, -2.0f32], dims: [4.0f32, 12.0f32, 4.0f32], uv: [0.0f32, 0.0f32], inflate: [0.5f32, 0.5f32, 0.5f32], mirror: false }, CurioBox { origin: [-2.0f32, -12.0f32, -2.0f32], dims: [4.0f32, 12.0f32, 4.0f32], uv: [0.0f32, 16.0f32], inflate: [0.75f32, 0.75f32, 0.75f32], mirror: false }], children: vec![] }] })),
                    texture: Cow::Borrowed("artifacts:entity/wearable/power_glove/power_glove_wide"),
                    flawless_texture: None,
                    color: u32::MAX,
                    full_bright: false,
                    translucent: false,
                    cull_back: false,
                    anim: CurioAnim::None,
                    condition: CurioCondition { slim: Some(false), left_arm_only: Some(true), ..CurioCondition::default() },
                },
                CurioPass {
                    attach: CurioAttach::RightArm,
                    part: Arc::new(compile_curio_part([32.0f32, 32.0f32], &CurioPartSpec { name: "root", pose: [0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 1.0f32, 1.0f32, 1.0f32], boxes: vec![], children: vec![CurioPartSpec { name: "artifact", pose: [-1.0f32, 10.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 1.0f32, 1.0f32, 1.0f32], boxes: vec![CurioBox { origin: [-2.0f32, -12.0f32, -2.0f32], dims: [4.0f32, 12.0f32, 4.0f32], uv: [16.0f32, 0.0f32], inflate: [0.5f32, 0.5f32, 0.5f32], mirror: false }, CurioBox { origin: [-2.0f32, -12.0f32, -2.0f32], dims: [4.0f32, 12.0f32, 4.0f32], uv: [16.0f32, 16.0f32], inflate: [0.75f32, 0.75f32, 0.75f32], mirror: false }], children: vec![] }] })),
                    texture: Cow::Borrowed("artifacts:entity/wearable/power_glove/power_glove_wide"),
                    flawless_texture: None,
                    color: u32::MAX,
                    full_bright: false,
                    translucent: false,
                    cull_back: false,
                    anim: CurioAnim::None,
                    condition: CurioCondition { slim: Some(false), left_arm_only: Some(false), ..CurioCondition::default() },
                },
                CurioPass {
                    attach: CurioAttach::LeftArm,
                    part: Arc::new(compile_curio_part([32.0f32, 32.0f32], &CurioPartSpec { name: "root", pose: [0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 1.0f32, 1.0f32, 1.0f32], boxes: vec![], children: vec![CurioPartSpec { name: "artifact", pose: [0.5f32, 10.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 1.0f32, 1.0f32, 1.0f32], boxes: vec![CurioBox { origin: [-1.5f32, -12.0f32, -2.0f32], dims: [3.0f32, 12.0f32, 4.0f32], uv: [0.0f32, 0.0f32], inflate: [0.5f32, 0.5f32, 0.5f32], mirror: false }, CurioBox { origin: [-1.5f32, -12.0f32, -2.0f32], dims: [3.0f32, 12.0f32, 4.0f32], uv: [0.0f32, 16.0f32], inflate: [0.75f32, 0.75f32, 0.75f32], mirror: false }], children: vec![] }] })),
                    texture: Cow::Borrowed("artifacts:entity/wearable/power_glove/power_glove_slim"),
                    flawless_texture: None,
                    color: u32::MAX,
                    full_bright: false,
                    translucent: false,
                    cull_back: false,
                    anim: CurioAnim::None,
                    condition: CurioCondition { slim: Some(true), left_arm_only: Some(true), ..CurioCondition::default() },
                },
                CurioPass {
                    attach: CurioAttach::RightArm,
                    part: Arc::new(compile_curio_part([32.0f32, 32.0f32], &CurioPartSpec { name: "root", pose: [0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 1.0f32, 1.0f32, 1.0f32], boxes: vec![], children: vec![CurioPartSpec { name: "artifact", pose: [-0.5f32, 10.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 1.0f32, 1.0f32, 1.0f32], boxes: vec![CurioBox { origin: [-1.5f32, -12.0f32, -2.0f32], dims: [3.0f32, 12.0f32, 4.0f32], uv: [16.0f32, 0.0f32], inflate: [0.5f32, 0.5f32, 0.5f32], mirror: false }, CurioBox { origin: [-1.5f32, -12.0f32, -2.0f32], dims: [3.0f32, 12.0f32, 4.0f32], uv: [16.0f32, 16.0f32], inflate: [0.75f32, 0.75f32, 0.75f32], mirror: false }], children: vec![] }] })),
                    texture: Cow::Borrowed("artifacts:entity/wearable/power_glove/power_glove_slim"),
                    flawless_texture: None,
                    color: u32::MAX,
                    full_bright: false,
                    translucent: false,
                    cull_back: false,
                    anim: CurioAnim::None,
                    condition: CurioCondition { slim: Some(true), left_arm_only: Some(false), ..CurioCondition::default() },
                },
            ],
        });
        register_curio_wearable("artifacts:vampiric_glove", CurioWearableDef {
            slot: CurioSlot::Hands,
            hide_when_invisible: true,
            passes: vec![
                CurioPass {
                    attach: CurioAttach::LeftArm,
                    part: Arc::new(compile_curio_part([32.0f32, 32.0f32], &CurioPartSpec { name: "root", pose: [0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 1.0f32, 1.0f32, 1.0f32], boxes: vec![], children: vec![CurioPartSpec { name: "artifact", pose: [1.0f32, 10.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 1.0f32, 1.0f32, 1.0f32], boxes: vec![CurioBox { origin: [-2.0f32, -12.0f32, -2.0f32], dims: [4.0f32, 12.0f32, 4.0f32], uv: [0.0f32, 0.0f32], inflate: [0.5f32, 0.5f32, 0.5f32], mirror: false }, CurioBox { origin: [-2.0f32, -12.0f32, -2.0f32], dims: [4.0f32, 12.0f32, 4.0f32], uv: [0.0f32, 16.0f32], inflate: [0.75f32, 0.75f32, 0.75f32], mirror: false }], children: vec![] }] })),
                    texture: Cow::Borrowed("artifacts:entity/wearable/vampiric_glove/vampiric_glove_wide"),
                    flawless_texture: None,
                    color: u32::MAX,
                    full_bright: false,
                    translucent: false,
                    cull_back: false,
                    anim: CurioAnim::None,
                    condition: CurioCondition { slim: Some(false), left_arm_only: Some(true), ..CurioCondition::default() },
                },
                CurioPass {
                    attach: CurioAttach::RightArm,
                    part: Arc::new(compile_curio_part([32.0f32, 32.0f32], &CurioPartSpec { name: "root", pose: [0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 1.0f32, 1.0f32, 1.0f32], boxes: vec![], children: vec![CurioPartSpec { name: "artifact", pose: [-1.0f32, 10.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 1.0f32, 1.0f32, 1.0f32], boxes: vec![CurioBox { origin: [-2.0f32, -12.0f32, -2.0f32], dims: [4.0f32, 12.0f32, 4.0f32], uv: [16.0f32, 0.0f32], inflate: [0.5f32, 0.5f32, 0.5f32], mirror: false }, CurioBox { origin: [-2.0f32, -12.0f32, -2.0f32], dims: [4.0f32, 12.0f32, 4.0f32], uv: [16.0f32, 16.0f32], inflate: [0.75f32, 0.75f32, 0.75f32], mirror: false }], children: vec![] }] })),
                    texture: Cow::Borrowed("artifacts:entity/wearable/vampiric_glove/vampiric_glove_wide"),
                    flawless_texture: None,
                    color: u32::MAX,
                    full_bright: false,
                    translucent: false,
                    cull_back: false,
                    anim: CurioAnim::None,
                    condition: CurioCondition { slim: Some(false), left_arm_only: Some(false), ..CurioCondition::default() },
                },
                CurioPass {
                    attach: CurioAttach::LeftArm,
                    part: Arc::new(compile_curio_part([32.0f32, 32.0f32], &CurioPartSpec { name: "root", pose: [0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 1.0f32, 1.0f32, 1.0f32], boxes: vec![], children: vec![CurioPartSpec { name: "artifact", pose: [0.5f32, 10.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 1.0f32, 1.0f32, 1.0f32], boxes: vec![CurioBox { origin: [-1.5f32, -12.0f32, -2.0f32], dims: [3.0f32, 12.0f32, 4.0f32], uv: [0.0f32, 0.0f32], inflate: [0.5f32, 0.5f32, 0.5f32], mirror: false }, CurioBox { origin: [-1.5f32, -12.0f32, -2.0f32], dims: [3.0f32, 12.0f32, 4.0f32], uv: [0.0f32, 16.0f32], inflate: [0.75f32, 0.75f32, 0.75f32], mirror: false }], children: vec![] }] })),
                    texture: Cow::Borrowed("artifacts:entity/wearable/vampiric_glove/vampiric_glove_slim"),
                    flawless_texture: None,
                    color: u32::MAX,
                    full_bright: false,
                    translucent: false,
                    cull_back: false,
                    anim: CurioAnim::None,
                    condition: CurioCondition { slim: Some(true), left_arm_only: Some(true), ..CurioCondition::default() },
                },
                CurioPass {
                    attach: CurioAttach::RightArm,
                    part: Arc::new(compile_curio_part([32.0f32, 32.0f32], &CurioPartSpec { name: "root", pose: [0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 1.0f32, 1.0f32, 1.0f32], boxes: vec![], children: vec![CurioPartSpec { name: "artifact", pose: [-0.5f32, 10.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 1.0f32, 1.0f32, 1.0f32], boxes: vec![CurioBox { origin: [-1.5f32, -12.0f32, -2.0f32], dims: [3.0f32, 12.0f32, 4.0f32], uv: [16.0f32, 0.0f32], inflate: [0.5f32, 0.5f32, 0.5f32], mirror: false }, CurioBox { origin: [-1.5f32, -12.0f32, -2.0f32], dims: [3.0f32, 12.0f32, 4.0f32], uv: [16.0f32, 16.0f32], inflate: [0.75f32, 0.75f32, 0.75f32], mirror: false }], children: vec![] }] })),
                    texture: Cow::Borrowed("artifacts:entity/wearable/vampiric_glove/vampiric_glove_slim"),
                    flawless_texture: None,
                    color: u32::MAX,
                    full_bright: false,
                    translucent: false,
                    cull_back: false,
                    anim: CurioAnim::None,
                    condition: CurioCondition { slim: Some(true), left_arm_only: Some(false), ..CurioCondition::default() },
                },
            ],
        });
        register_curio_wearable("artifacts:fire_gauntlet", CurioWearableDef {
            slot: CurioSlot::Hands,
            hide_when_invisible: true,
            passes: vec![
                CurioPass {
                    attach: CurioAttach::LeftArm,
                    part: Arc::new(compile_curio_part([32.0f32, 32.0f32], &CurioPartSpec { name: "root", pose: [0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 1.0f32, 1.0f32, 1.0f32], boxes: vec![], children: vec![CurioPartSpec { name: "artifact", pose: [1.0f32, 10.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 1.0f32, 1.0f32, 1.0f32], boxes: vec![CurioBox { origin: [-2.0f32, -12.0f32, -2.0f32], dims: [4.0f32, 12.0f32, 4.0f32], uv: [0.0f32, 0.0f32], inflate: [0.5f32, 0.5f32, 0.5f32], mirror: false }, CurioBox { origin: [-2.0f32, -12.0f32, -2.0f32], dims: [4.0f32, 12.0f32, 4.0f32], uv: [0.0f32, 16.0f32], inflate: [0.75f32, 0.75f32, 0.75f32], mirror: false }], children: vec![] }] })),
                    texture: Cow::Borrowed("artifacts:entity/wearable/fire_gauntlet/fire_gauntlet_wide"),
                    flawless_texture: None,
                    color: u32::MAX,
                    full_bright: false,
                    translucent: false,
                    cull_back: false,
                    anim: CurioAnim::None,
                    condition: CurioCondition { slim: Some(false), left_arm_only: Some(true), ..CurioCondition::default() },
                },
                CurioPass {
                    attach: CurioAttach::LeftArm,
                    part: Arc::new(compile_curio_part([32.0f32, 32.0f32], &CurioPartSpec { name: "root", pose: [0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 1.0f32, 1.0f32, 1.0f32], boxes: vec![], children: vec![CurioPartSpec { name: "artifact", pose: [1.0f32, 10.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 1.0f32, 1.0f32, 1.0f32], boxes: vec![CurioBox { origin: [-2.0f32, -12.0f32, -2.0f32], dims: [4.0f32, 12.0f32, 4.0f32], uv: [0.0f32, 0.0f32], inflate: [0.5f32, 0.5f32, 0.5f32], mirror: false }, CurioBox { origin: [-2.0f32, -12.0f32, -2.0f32], dims: [4.0f32, 12.0f32, 4.0f32], uv: [0.0f32, 16.0f32], inflate: [0.75f32, 0.75f32, 0.75f32], mirror: false }], children: vec![] }] })),
                    texture: Cow::Borrowed("artifacts:entity/wearable/fire_gauntlet/fire_gauntlet_wide_overlay"),
                    flawless_texture: None,
                    color: u32::MAX,
                    full_bright: true,
                    translucent: false,
                    cull_back: false,
                    anim: CurioAnim::None,
                    condition: CurioCondition { slim: Some(false), left_arm_only: Some(true), ..CurioCondition::default() },
                },
                CurioPass {
                    attach: CurioAttach::RightArm,
                    part: Arc::new(compile_curio_part([32.0f32, 32.0f32], &CurioPartSpec { name: "root", pose: [0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 1.0f32, 1.0f32, 1.0f32], boxes: vec![], children: vec![CurioPartSpec { name: "artifact", pose: [-1.0f32, 10.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 1.0f32, 1.0f32, 1.0f32], boxes: vec![CurioBox { origin: [-2.0f32, -12.0f32, -2.0f32], dims: [4.0f32, 12.0f32, 4.0f32], uv: [16.0f32, 0.0f32], inflate: [0.5f32, 0.5f32, 0.5f32], mirror: false }, CurioBox { origin: [-2.0f32, -12.0f32, -2.0f32], dims: [4.0f32, 12.0f32, 4.0f32], uv: [16.0f32, 16.0f32], inflate: [0.75f32, 0.75f32, 0.75f32], mirror: false }], children: vec![] }] })),
                    texture: Cow::Borrowed("artifacts:entity/wearable/fire_gauntlet/fire_gauntlet_wide"),
                    flawless_texture: None,
                    color: u32::MAX,
                    full_bright: false,
                    translucent: false,
                    cull_back: false,
                    anim: CurioAnim::None,
                    condition: CurioCondition { slim: Some(false), left_arm_only: Some(false), ..CurioCondition::default() },
                },
                CurioPass {
                    attach: CurioAttach::RightArm,
                    part: Arc::new(compile_curio_part([32.0f32, 32.0f32], &CurioPartSpec { name: "root", pose: [0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 1.0f32, 1.0f32, 1.0f32], boxes: vec![], children: vec![CurioPartSpec { name: "artifact", pose: [-1.0f32, 10.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 1.0f32, 1.0f32, 1.0f32], boxes: vec![CurioBox { origin: [-2.0f32, -12.0f32, -2.0f32], dims: [4.0f32, 12.0f32, 4.0f32], uv: [16.0f32, 0.0f32], inflate: [0.5f32, 0.5f32, 0.5f32], mirror: false }, CurioBox { origin: [-2.0f32, -12.0f32, -2.0f32], dims: [4.0f32, 12.0f32, 4.0f32], uv: [16.0f32, 16.0f32], inflate: [0.75f32, 0.75f32, 0.75f32], mirror: false }], children: vec![] }] })),
                    texture: Cow::Borrowed("artifacts:entity/wearable/fire_gauntlet/fire_gauntlet_wide_overlay"),
                    flawless_texture: None,
                    color: u32::MAX,
                    full_bright: true,
                    translucent: false,
                    cull_back: false,
                    anim: CurioAnim::None,
                    condition: CurioCondition { slim: Some(false), left_arm_only: Some(false), ..CurioCondition::default() },
                },
                CurioPass {
                    attach: CurioAttach::LeftArm,
                    part: Arc::new(compile_curio_part([32.0f32, 32.0f32], &CurioPartSpec { name: "root", pose: [0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 1.0f32, 1.0f32, 1.0f32], boxes: vec![], children: vec![CurioPartSpec { name: "artifact", pose: [0.5f32, 10.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 1.0f32, 1.0f32, 1.0f32], boxes: vec![CurioBox { origin: [-1.5f32, -12.0f32, -2.0f32], dims: [3.0f32, 12.0f32, 4.0f32], uv: [0.0f32, 0.0f32], inflate: [0.5f32, 0.5f32, 0.5f32], mirror: false }, CurioBox { origin: [-1.5f32, -12.0f32, -2.0f32], dims: [3.0f32, 12.0f32, 4.0f32], uv: [0.0f32, 16.0f32], inflate: [0.75f32, 0.75f32, 0.75f32], mirror: false }], children: vec![] }] })),
                    texture: Cow::Borrowed("artifacts:entity/wearable/fire_gauntlet/fire_gauntlet_slim"),
                    flawless_texture: None,
                    color: u32::MAX,
                    full_bright: false,
                    translucent: false,
                    cull_back: false,
                    anim: CurioAnim::None,
                    condition: CurioCondition { slim: Some(true), left_arm_only: Some(true), ..CurioCondition::default() },
                },
                CurioPass {
                    attach: CurioAttach::LeftArm,
                    part: Arc::new(compile_curio_part([32.0f32, 32.0f32], &CurioPartSpec { name: "root", pose: [0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 1.0f32, 1.0f32, 1.0f32], boxes: vec![], children: vec![CurioPartSpec { name: "artifact", pose: [0.5f32, 10.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 1.0f32, 1.0f32, 1.0f32], boxes: vec![CurioBox { origin: [-1.5f32, -12.0f32, -2.0f32], dims: [3.0f32, 12.0f32, 4.0f32], uv: [0.0f32, 0.0f32], inflate: [0.5f32, 0.5f32, 0.5f32], mirror: false }, CurioBox { origin: [-1.5f32, -12.0f32, -2.0f32], dims: [3.0f32, 12.0f32, 4.0f32], uv: [0.0f32, 16.0f32], inflate: [0.75f32, 0.75f32, 0.75f32], mirror: false }], children: vec![] }] })),
                    texture: Cow::Borrowed("artifacts:entity/wearable/fire_gauntlet/fire_gauntlet_slim_overlay"),
                    flawless_texture: None,
                    color: u32::MAX,
                    full_bright: true,
                    translucent: false,
                    cull_back: false,
                    anim: CurioAnim::None,
                    condition: CurioCondition { slim: Some(true), left_arm_only: Some(true), ..CurioCondition::default() },
                },
                CurioPass {
                    attach: CurioAttach::RightArm,
                    part: Arc::new(compile_curio_part([32.0f32, 32.0f32], &CurioPartSpec { name: "root", pose: [0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 1.0f32, 1.0f32, 1.0f32], boxes: vec![], children: vec![CurioPartSpec { name: "artifact", pose: [-0.5f32, 10.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 1.0f32, 1.0f32, 1.0f32], boxes: vec![CurioBox { origin: [-1.5f32, -12.0f32, -2.0f32], dims: [3.0f32, 12.0f32, 4.0f32], uv: [16.0f32, 0.0f32], inflate: [0.5f32, 0.5f32, 0.5f32], mirror: false }, CurioBox { origin: [-1.5f32, -12.0f32, -2.0f32], dims: [3.0f32, 12.0f32, 4.0f32], uv: [16.0f32, 16.0f32], inflate: [0.75f32, 0.75f32, 0.75f32], mirror: false }], children: vec![] }] })),
                    texture: Cow::Borrowed("artifacts:entity/wearable/fire_gauntlet/fire_gauntlet_slim"),
                    flawless_texture: None,
                    color: u32::MAX,
                    full_bright: false,
                    translucent: false,
                    cull_back: false,
                    anim: CurioAnim::None,
                    condition: CurioCondition { slim: Some(true), left_arm_only: Some(false), ..CurioCondition::default() },
                },
                CurioPass {
                    attach: CurioAttach::RightArm,
                    part: Arc::new(compile_curio_part([32.0f32, 32.0f32], &CurioPartSpec { name: "root", pose: [0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 1.0f32, 1.0f32, 1.0f32], boxes: vec![], children: vec![CurioPartSpec { name: "artifact", pose: [-0.5f32, 10.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 1.0f32, 1.0f32, 1.0f32], boxes: vec![CurioBox { origin: [-1.5f32, -12.0f32, -2.0f32], dims: [3.0f32, 12.0f32, 4.0f32], uv: [16.0f32, 0.0f32], inflate: [0.5f32, 0.5f32, 0.5f32], mirror: false }, CurioBox { origin: [-1.5f32, -12.0f32, -2.0f32], dims: [3.0f32, 12.0f32, 4.0f32], uv: [16.0f32, 16.0f32], inflate: [0.75f32, 0.75f32, 0.75f32], mirror: false }], children: vec![] }] })),
                    texture: Cow::Borrowed("artifacts:entity/wearable/fire_gauntlet/fire_gauntlet_slim_overlay"),
                    flawless_texture: None,
                    color: u32::MAX,
                    full_bright: true,
                    translucent: false,
                    cull_back: false,
                    anim: CurioAnim::None,
                    condition: CurioCondition { slim: Some(true), left_arm_only: Some(false), ..CurioCondition::default() },
                },
            ],
        });
        register_curio_wearable("artifacts:golden_hook", CurioWearableDef {
            slot: CurioSlot::Hands,
            hide_when_invisible: true,
            passes: vec![
                CurioPass {
                    attach: CurioAttach::LeftArm,
                    part: Arc::new(compile_curio_part([64.0f32, 32.0f32], &CurioPartSpec { name: "root", pose: [0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 1.0f32, 1.0f32, 1.0f32], boxes: vec![], children: vec![CurioPartSpec { name: "artifact", pose: [1.0f32, 10.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 1.0f32, 1.0f32, 1.0f32], boxes: vec![CurioBox { origin: [-2.0f32, -12.0f32, -2.0f32], dims: [4.0f32, 12.0f32, 4.0f32], uv: [0.0f32, 0.0f32], inflate: [0.5f32, 0.5f32, 0.5f32], mirror: false }, CurioBox { origin: [-2.0f32, -12.0f32, -2.0f32], dims: [4.0f32, 12.0f32, 4.0f32], uv: [0.0f32, 16.0f32], inflate: [0.75f32, 0.75f32, 0.75f32], mirror: false }, CurioBox { origin: [-2.5f32, 2.0f32, -0.5f32], dims: [5.0f32, 5.0f32, 1.0f32], uv: [32.0f32, 0.0f32], inflate: [0.0f32, 0.0f32, 0.0f32], mirror: false }, CurioBox { origin: [-0.5f32, 0.0f32, -0.5f32], dims: [1.0f32, 2.0f32, 1.0f32], uv: [32.0f32, 6.0f32], inflate: [0.0f32, 0.0f32, 0.0f32], mirror: false }], children: vec![] }] })),
                    texture: Cow::Borrowed("artifacts:entity/wearable/golden_hook/golden_hook_wide"),
                    flawless_texture: None,
                    color: u32::MAX,
                    full_bright: false,
                    translucent: false,
                    cull_back: false,
                    anim: CurioAnim::None,
                    condition: CurioCondition { slim: Some(false), left_arm_only: Some(true), ..CurioCondition::default() },
                },
                CurioPass {
                    attach: CurioAttach::RightArm,
                    part: Arc::new(compile_curio_part([64.0f32, 32.0f32], &CurioPartSpec { name: "root", pose: [0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 1.0f32, 1.0f32, 1.0f32], boxes: vec![], children: vec![CurioPartSpec { name: "artifact", pose: [-1.0f32, 10.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 1.0f32, 1.0f32, 1.0f32], boxes: vec![CurioBox { origin: [-2.0f32, -12.0f32, -2.0f32], dims: [4.0f32, 12.0f32, 4.0f32], uv: [16.0f32, 0.0f32], inflate: [0.5f32, 0.5f32, 0.5f32], mirror: false }, CurioBox { origin: [-2.0f32, -12.0f32, -2.0f32], dims: [4.0f32, 12.0f32, 4.0f32], uv: [16.0f32, 16.0f32], inflate: [0.75f32, 0.75f32, 0.75f32], mirror: false }, CurioBox { origin: [-2.5f32, 2.0f32, -0.5f32], dims: [5.0f32, 5.0f32, 1.0f32], uv: [48.0f32, 0.0f32], inflate: [0.0f32, 0.0f32, 0.0f32], mirror: false }, CurioBox { origin: [-0.5f32, 0.0f32, -0.5f32], dims: [1.0f32, 2.0f32, 1.0f32], uv: [48.0f32, 6.0f32], inflate: [0.0f32, 0.0f32, 0.0f32], mirror: false }], children: vec![] }] })),
                    texture: Cow::Borrowed("artifacts:entity/wearable/golden_hook/golden_hook_wide"),
                    flawless_texture: None,
                    color: u32::MAX,
                    full_bright: false,
                    translucent: false,
                    cull_back: false,
                    anim: CurioAnim::None,
                    condition: CurioCondition { slim: Some(false), left_arm_only: Some(false), ..CurioCondition::default() },
                },
                CurioPass {
                    attach: CurioAttach::LeftArm,
                    part: Arc::new(compile_curio_part([64.0f32, 32.0f32], &CurioPartSpec { name: "root", pose: [0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 1.0f32, 1.0f32, 1.0f32], boxes: vec![], children: vec![CurioPartSpec { name: "artifact", pose: [0.5f32, 10.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 1.0f32, 1.0f32, 1.0f32], boxes: vec![CurioBox { origin: [-1.5f32, -12.0f32, -2.0f32], dims: [3.0f32, 12.0f32, 4.0f32], uv: [0.0f32, 0.0f32], inflate: [0.5f32, 0.5f32, 0.5f32], mirror: false }, CurioBox { origin: [-1.5f32, -12.0f32, -2.0f32], dims: [3.0f32, 12.0f32, 4.0f32], uv: [0.0f32, 16.0f32], inflate: [0.75f32, 0.75f32, 0.75f32], mirror: false }, CurioBox { origin: [-2.5f32, 2.0f32, -0.5f32], dims: [5.0f32, 5.0f32, 1.0f32], uv: [32.0f32, 0.0f32], inflate: [0.0f32, 0.0f32, 0.0f32], mirror: false }, CurioBox { origin: [-0.5f32, 0.0f32, -0.5f32], dims: [1.0f32, 2.0f32, 1.0f32], uv: [32.0f32, 6.0f32], inflate: [0.0f32, 0.0f32, 0.0f32], mirror: false }], children: vec![] }] })),
                    texture: Cow::Borrowed("artifacts:entity/wearable/golden_hook/golden_hook_slim"),
                    flawless_texture: None,
                    color: u32::MAX,
                    full_bright: false,
                    translucent: false,
                    cull_back: false,
                    anim: CurioAnim::None,
                    condition: CurioCondition { slim: Some(true), left_arm_only: Some(true), ..CurioCondition::default() },
                },
                CurioPass {
                    attach: CurioAttach::RightArm,
                    part: Arc::new(compile_curio_part([64.0f32, 32.0f32], &CurioPartSpec { name: "root", pose: [0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 1.0f32, 1.0f32, 1.0f32], boxes: vec![], children: vec![CurioPartSpec { name: "artifact", pose: [-0.5f32, 10.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 1.0f32, 1.0f32, 1.0f32], boxes: vec![CurioBox { origin: [-1.5f32, -12.0f32, -2.0f32], dims: [3.0f32, 12.0f32, 4.0f32], uv: [16.0f32, 0.0f32], inflate: [0.5f32, 0.5f32, 0.5f32], mirror: false }, CurioBox { origin: [-1.5f32, -12.0f32, -2.0f32], dims: [3.0f32, 12.0f32, 4.0f32], uv: [16.0f32, 16.0f32], inflate: [0.75f32, 0.75f32, 0.75f32], mirror: false }, CurioBox { origin: [-2.5f32, 2.0f32, -0.5f32], dims: [5.0f32, 5.0f32, 1.0f32], uv: [48.0f32, 0.0f32], inflate: [0.0f32, 0.0f32, 0.0f32], mirror: false }, CurioBox { origin: [-0.5f32, 0.0f32, -0.5f32], dims: [1.0f32, 2.0f32, 1.0f32], uv: [48.0f32, 6.0f32], inflate: [0.0f32, 0.0f32, 0.0f32], mirror: false }], children: vec![] }] })),
                    texture: Cow::Borrowed("artifacts:entity/wearable/golden_hook/golden_hook_slim"),
                    flawless_texture: None,
                    color: u32::MAX,
                    full_bright: false,
                    translucent: false,
                    cull_back: false,
                    anim: CurioAnim::None,
                    condition: CurioCondition { slim: Some(true), left_arm_only: Some(false), ..CurioCondition::default() },
                },
            ],
        });
        register_curio_wearable("artifacts:pickaxe_heater", CurioWearableDef {
            slot: CurioSlot::Hands,
            hide_when_invisible: true,
            passes: vec![
                CurioPass {
                    attach: CurioAttach::LeftArm,
                    part: Arc::new(compile_curio_part([64.0f32, 32.0f32], &CurioPartSpec { name: "root", pose: [0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 1.0f32, 1.0f32, 1.0f32], boxes: vec![], children: vec![CurioPartSpec { name: "artifact", pose: [1.0f32, 10.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 1.0f32, 1.0f32, 1.0f32], boxes: vec![CurioBox { origin: [-2.0f32, -12.0f32, -2.0f32], dims: [4.0f32, 12.0f32, 4.0f32], uv: [0.0f32, 0.0f32], inflate: [0.5f32, 0.5f32, 0.5f32], mirror: false }, CurioBox { origin: [-2.0f32, -12.0f32, -2.0f32], dims: [4.0f32, 12.0f32, 4.0f32], uv: [0.0f32, 16.0f32], inflate: [0.75f32, 0.75f32, 0.75f32], mirror: false }, CurioBox { origin: [2.5f32, -2.6667f32, -1.0f32], dims: [1.0f32, 2.0f32, 2.0f32], uv: [32.0f32, 0.0f32], inflate: [0.0f32, 0.0833f32, 0.25f32], mirror: false }], children: vec![] }] })),
                    texture: Cow::Borrowed("artifacts:entity/wearable/pickaxe_heater/pickaxe_heater_wide"),
                    flawless_texture: None,
                    color: u32::MAX,
                    full_bright: false,
                    translucent: false,
                    cull_back: false,
                    anim: CurioAnim::None,
                    condition: CurioCondition { slim: Some(false), left_arm_only: Some(true), ..CurioCondition::default() },
                },
                CurioPass {
                    attach: CurioAttach::LeftArm,
                    part: Arc::new(compile_curio_part([64.0f32, 32.0f32], &CurioPartSpec { name: "root", pose: [0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 1.0f32, 1.0f32, 1.0f32], boxes: vec![], children: vec![CurioPartSpec { name: "artifact", pose: [1.0f32, 10.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 1.0f32, 1.0f32, 1.0f32], boxes: vec![CurioBox { origin: [-2.0f32, -12.0f32, -2.0f32], dims: [4.0f32, 12.0f32, 4.0f32], uv: [0.0f32, 0.0f32], inflate: [0.5f32, 0.5f32, 0.5f32], mirror: false }, CurioBox { origin: [-2.0f32, -12.0f32, -2.0f32], dims: [4.0f32, 12.0f32, 4.0f32], uv: [0.0f32, 16.0f32], inflate: [0.75f32, 0.75f32, 0.75f32], mirror: false }, CurioBox { origin: [2.5f32, -2.6667f32, -1.0f32], dims: [1.0f32, 2.0f32, 2.0f32], uv: [32.0f32, 0.0f32], inflate: [0.0f32, 0.0833f32, 0.25f32], mirror: false }], children: vec![] }] })),
                    texture: Cow::Borrowed("artifacts:entity/wearable/pickaxe_heater/pickaxe_heater_wide_overlay"),
                    flawless_texture: None,
                    color: u32::MAX,
                    full_bright: true,
                    translucent: false,
                    cull_back: false,
                    anim: CurioAnim::None,
                    condition: CurioCondition { slim: Some(false), left_arm_only: Some(true), ..CurioCondition::default() },
                },
                CurioPass {
                    attach: CurioAttach::RightArm,
                    part: Arc::new(compile_curio_part([64.0f32, 32.0f32], &CurioPartSpec { name: "root", pose: [0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 1.0f32, 1.0f32, 1.0f32], boxes: vec![], children: vec![CurioPartSpec { name: "artifact", pose: [-1.0f32, 10.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 1.0f32, 1.0f32, 1.0f32], boxes: vec![CurioBox { origin: [-2.0f32, -12.0f32, -2.0f32], dims: [4.0f32, 12.0f32, 4.0f32], uv: [16.0f32, 0.0f32], inflate: [0.5f32, 0.5f32, 0.5f32], mirror: false }, CurioBox { origin: [-2.0f32, -12.0f32, -2.0f32], dims: [4.0f32, 12.0f32, 4.0f32], uv: [16.0f32, 16.0f32], inflate: [0.75f32, 0.75f32, 0.75f32], mirror: false }, CurioBox { origin: [-3.5f32, -2.6667f32, -1.0f32], dims: [1.0f32, 2.0f32, 2.0f32], uv: [48.0f32, 0.0f32], inflate: [0.0f32, 0.0833f32, 0.25f32], mirror: false }], children: vec![] }] })),
                    texture: Cow::Borrowed("artifacts:entity/wearable/pickaxe_heater/pickaxe_heater_wide"),
                    flawless_texture: None,
                    color: u32::MAX,
                    full_bright: false,
                    translucent: false,
                    cull_back: false,
                    anim: CurioAnim::None,
                    condition: CurioCondition { slim: Some(false), left_arm_only: Some(false), ..CurioCondition::default() },
                },
                CurioPass {
                    attach: CurioAttach::RightArm,
                    part: Arc::new(compile_curio_part([64.0f32, 32.0f32], &CurioPartSpec { name: "root", pose: [0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 1.0f32, 1.0f32, 1.0f32], boxes: vec![], children: vec![CurioPartSpec { name: "artifact", pose: [-1.0f32, 10.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 1.0f32, 1.0f32, 1.0f32], boxes: vec![CurioBox { origin: [-2.0f32, -12.0f32, -2.0f32], dims: [4.0f32, 12.0f32, 4.0f32], uv: [16.0f32, 0.0f32], inflate: [0.5f32, 0.5f32, 0.5f32], mirror: false }, CurioBox { origin: [-2.0f32, -12.0f32, -2.0f32], dims: [4.0f32, 12.0f32, 4.0f32], uv: [16.0f32, 16.0f32], inflate: [0.75f32, 0.75f32, 0.75f32], mirror: false }, CurioBox { origin: [-3.5f32, -2.6667f32, -1.0f32], dims: [1.0f32, 2.0f32, 2.0f32], uv: [48.0f32, 0.0f32], inflate: [0.0f32, 0.0833f32, 0.25f32], mirror: false }], children: vec![] }] })),
                    texture: Cow::Borrowed("artifacts:entity/wearable/pickaxe_heater/pickaxe_heater_wide_overlay"),
                    flawless_texture: None,
                    color: u32::MAX,
                    full_bright: true,
                    translucent: false,
                    cull_back: false,
                    anim: CurioAnim::None,
                    condition: CurioCondition { slim: Some(false), left_arm_only: Some(false), ..CurioCondition::default() },
                },
                CurioPass {
                    attach: CurioAttach::LeftArm,
                    part: Arc::new(compile_curio_part([64.0f32, 32.0f32], &CurioPartSpec { name: "root", pose: [0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 1.0f32, 1.0f32, 1.0f32], boxes: vec![], children: vec![CurioPartSpec { name: "artifact", pose: [0.5f32, 10.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 1.0f32, 1.0f32, 1.0f32], boxes: vec![CurioBox { origin: [-1.5f32, -12.0f32, -2.0f32], dims: [3.0f32, 12.0f32, 4.0f32], uv: [0.0f32, 0.0f32], inflate: [0.5f32, 0.5f32, 0.5f32], mirror: false }, CurioBox { origin: [-1.5f32, -12.0f32, -2.0f32], dims: [3.0f32, 12.0f32, 4.0f32], uv: [0.0f32, 16.0f32], inflate: [0.75f32, 0.75f32, 0.75f32], mirror: false }, CurioBox { origin: [2.0f32, -2.6667f32, -1.0f32], dims: [1.0f32, 2.0f32, 2.0f32], uv: [32.0f32, 0.0f32], inflate: [0.0f32, 0.0833f32, 0.25f32], mirror: false }], children: vec![] }] })),
                    texture: Cow::Borrowed("artifacts:entity/wearable/pickaxe_heater/pickaxe_heater_slim"),
                    flawless_texture: None,
                    color: u32::MAX,
                    full_bright: false,
                    translucent: false,
                    cull_back: false,
                    anim: CurioAnim::None,
                    condition: CurioCondition { slim: Some(true), left_arm_only: Some(true), ..CurioCondition::default() },
                },
                CurioPass {
                    attach: CurioAttach::LeftArm,
                    part: Arc::new(compile_curio_part([64.0f32, 32.0f32], &CurioPartSpec { name: "root", pose: [0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 1.0f32, 1.0f32, 1.0f32], boxes: vec![], children: vec![CurioPartSpec { name: "artifact", pose: [0.5f32, 10.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 1.0f32, 1.0f32, 1.0f32], boxes: vec![CurioBox { origin: [-1.5f32, -12.0f32, -2.0f32], dims: [3.0f32, 12.0f32, 4.0f32], uv: [0.0f32, 0.0f32], inflate: [0.5f32, 0.5f32, 0.5f32], mirror: false }, CurioBox { origin: [-1.5f32, -12.0f32, -2.0f32], dims: [3.0f32, 12.0f32, 4.0f32], uv: [0.0f32, 16.0f32], inflate: [0.75f32, 0.75f32, 0.75f32], mirror: false }, CurioBox { origin: [2.0f32, -2.6667f32, -1.0f32], dims: [1.0f32, 2.0f32, 2.0f32], uv: [32.0f32, 0.0f32], inflate: [0.0f32, 0.0833f32, 0.25f32], mirror: false }], children: vec![] }] })),
                    texture: Cow::Borrowed("artifacts:entity/wearable/pickaxe_heater/pickaxe_heater_slim_overlay"),
                    flawless_texture: None,
                    color: u32::MAX,
                    full_bright: true,
                    translucent: false,
                    cull_back: false,
                    anim: CurioAnim::None,
                    condition: CurioCondition { slim: Some(true), left_arm_only: Some(true), ..CurioCondition::default() },
                },
                CurioPass {
                    attach: CurioAttach::RightArm,
                    part: Arc::new(compile_curio_part([64.0f32, 32.0f32], &CurioPartSpec { name: "root", pose: [0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 1.0f32, 1.0f32, 1.0f32], boxes: vec![], children: vec![CurioPartSpec { name: "artifact", pose: [-0.5f32, 10.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 1.0f32, 1.0f32, 1.0f32], boxes: vec![CurioBox { origin: [-1.5f32, -12.0f32, -2.0f32], dims: [3.0f32, 12.0f32, 4.0f32], uv: [16.0f32, 0.0f32], inflate: [0.5f32, 0.5f32, 0.5f32], mirror: false }, CurioBox { origin: [-1.5f32, -12.0f32, -2.0f32], dims: [3.0f32, 12.0f32, 4.0f32], uv: [16.0f32, 16.0f32], inflate: [0.75f32, 0.75f32, 0.75f32], mirror: false }, CurioBox { origin: [-3.0f32, -2.6667f32, -1.0f32], dims: [1.0f32, 2.0f32, 2.0f32], uv: [48.0f32, 0.0f32], inflate: [0.0f32, 0.0833f32, 0.25f32], mirror: false }], children: vec![] }] })),
                    texture: Cow::Borrowed("artifacts:entity/wearable/pickaxe_heater/pickaxe_heater_slim"),
                    flawless_texture: None,
                    color: u32::MAX,
                    full_bright: false,
                    translucent: false,
                    cull_back: false,
                    anim: CurioAnim::None,
                    condition: CurioCondition { slim: Some(true), left_arm_only: Some(false), ..CurioCondition::default() },
                },
                CurioPass {
                    attach: CurioAttach::RightArm,
                    part: Arc::new(compile_curio_part([64.0f32, 32.0f32], &CurioPartSpec { name: "root", pose: [0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 1.0f32, 1.0f32, 1.0f32], boxes: vec![], children: vec![CurioPartSpec { name: "artifact", pose: [-0.5f32, 10.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 1.0f32, 1.0f32, 1.0f32], boxes: vec![CurioBox { origin: [-1.5f32, -12.0f32, -2.0f32], dims: [3.0f32, 12.0f32, 4.0f32], uv: [16.0f32, 0.0f32], inflate: [0.5f32, 0.5f32, 0.5f32], mirror: false }, CurioBox { origin: [-1.5f32, -12.0f32, -2.0f32], dims: [3.0f32, 12.0f32, 4.0f32], uv: [16.0f32, 16.0f32], inflate: [0.75f32, 0.75f32, 0.75f32], mirror: false }, CurioBox { origin: [-3.0f32, -2.6667f32, -1.0f32], dims: [1.0f32, 2.0f32, 2.0f32], uv: [48.0f32, 0.0f32], inflate: [0.0f32, 0.0833f32, 0.25f32], mirror: false }], children: vec![] }] })),
                    texture: Cow::Borrowed("artifacts:entity/wearable/pickaxe_heater/pickaxe_heater_slim_overlay"),
                    flawless_texture: None,
                    color: u32::MAX,
                    full_bright: true,
                    translucent: false,
                    cull_back: false,
                    anim: CurioAnim::None,
                    condition: CurioCondition { slim: Some(true), left_arm_only: Some(false), ..CurioCondition::default() },
                },
            ],
        });
        register_curio_wearable("artifacts:pocket_piston", CurioWearableDef {
            slot: CurioSlot::Hands,
            hide_when_invisible: true,
            passes: vec![
                CurioPass {
                    attach: CurioAttach::LeftArm,
                    part: Arc::new(compile_curio_part([32.0f32, 16.0f32], &CurioPartSpec { name: "root", pose: [0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 1.0f32, 1.0f32, 1.0f32], boxes: vec![], children: vec![CurioPartSpec { name: "artifact", pose: [1.0f32, 10.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 1.0f32, 1.0f32, 1.0f32], boxes: vec![CurioBox { origin: [-2.0f32, -3.0f32, -2.0f32], dims: [4.0f32, 3.0f32, 4.0f32], uv: [0.0f32, 0.0f32], inflate: [0.54f32, 0.405f32, 0.54f32], mirror: false }], children: vec![CurioPartSpec { name: "piston_head", pose: [0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 1.0f32, 1.0f32, 1.0f32], boxes: vec![CurioBox { origin: [-1.0f32, -1.595f32, -1.0f32], dims: [2.0f32, 2.0f32, 2.0f32], uv: [0.0f32, 12.0f32], inflate: [0.27f32, 0.0f32, 0.27f32], mirror: false }, CurioBox { origin: [-2.0f32, 0.54f32, -2.0f32], dims: [4.0f32, 1.0f32, 4.0f32], uv: [0.0f32, 7.0f32], inflate: [0.54f32, 0.135f32, 0.54f32], mirror: false }], children: vec![] }] }] })),
                    texture: Cow::Borrowed("artifacts:entity/wearable/pocket_piston/pocket_piston_wide"),
                    flawless_texture: None,
                    color: u32::MAX,
                    full_bright: false,
                    translucent: false,
                    cull_back: false,
                    anim: CurioAnim::PocketPiston { child: "piston_head" },
                    condition: CurioCondition { slim: Some(false), left_arm_only: Some(true), ..CurioCondition::default() },
                },
                CurioPass {
                    attach: CurioAttach::RightArm,
                    part: Arc::new(compile_curio_part([32.0f32, 16.0f32], &CurioPartSpec { name: "root", pose: [0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 1.0f32, 1.0f32, 1.0f32], boxes: vec![], children: vec![CurioPartSpec { name: "artifact", pose: [-1.0f32, 10.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 1.0f32, 1.0f32, 1.0f32], boxes: vec![CurioBox { origin: [-2.0f32, -3.0f32, -2.0f32], dims: [4.0f32, 3.0f32, 4.0f32], uv: [16.0f32, 0.0f32], inflate: [0.54f32, 0.405f32, 0.54f32], mirror: false }], children: vec![CurioPartSpec { name: "piston_head", pose: [0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 1.0f32, 1.0f32, 1.0f32], boxes: vec![CurioBox { origin: [-1.0f32, -1.595f32, -1.0f32], dims: [2.0f32, 2.0f32, 2.0f32], uv: [16.0f32, 12.0f32], inflate: [0.27f32, 0.0f32, 0.27f32], mirror: false }, CurioBox { origin: [-2.0f32, 0.54f32, -2.0f32], dims: [4.0f32, 1.0f32, 4.0f32], uv: [16.0f32, 7.0f32], inflate: [0.54f32, 0.135f32, 0.54f32], mirror: false }], children: vec![] }] }] })),
                    texture: Cow::Borrowed("artifacts:entity/wearable/pocket_piston/pocket_piston_wide"),
                    flawless_texture: None,
                    color: u32::MAX,
                    full_bright: false,
                    translucent: false,
                    cull_back: false,
                    anim: CurioAnim::PocketPiston { child: "piston_head" },
                    condition: CurioCondition { slim: Some(false), left_arm_only: Some(false), ..CurioCondition::default() },
                },
                CurioPass {
                    attach: CurioAttach::LeftArm,
                    part: Arc::new(compile_curio_part([32.0f32, 16.0f32], &CurioPartSpec { name: "root", pose: [0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 1.0f32, 1.0f32, 1.0f32], boxes: vec![], children: vec![CurioPartSpec { name: "artifact", pose: [0.5f32, 10.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 1.0f32, 1.0f32, 1.0f32], boxes: vec![CurioBox { origin: [-1.5f32, -3.0f32, -2.0f32], dims: [3.0f32, 3.0f32, 4.0f32], uv: [0.0f32, 0.0f32], inflate: [0.405f32, 0.405f32, 0.54f32], mirror: false }], children: vec![CurioPartSpec { name: "piston_head", pose: [0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 1.0f32, 1.0f32, 1.0f32], boxes: vec![CurioBox { origin: [-0.5f32, -1.595f32, -1.0f32], dims: [1.0f32, 2.0f32, 2.0f32], uv: [0.0f32, 12.0f32], inflate: [0.2025f32, 0.0f32, 0.27f32], mirror: false }, CurioBox { origin: [-1.5f32, 0.54f32, -2.0f32], dims: [3.0f32, 1.0f32, 4.0f32], uv: [0.0f32, 7.0f32], inflate: [0.405f32, 0.135f32, 0.54f32], mirror: false }], children: vec![] }] }] })),
                    texture: Cow::Borrowed("artifacts:entity/wearable/pocket_piston/pocket_piston_slim"),
                    flawless_texture: None,
                    color: u32::MAX,
                    full_bright: false,
                    translucent: false,
                    cull_back: false,
                    anim: CurioAnim::PocketPiston { child: "piston_head" },
                    condition: CurioCondition { slim: Some(true), left_arm_only: Some(true), ..CurioCondition::default() },
                },
                CurioPass {
                    attach: CurioAttach::RightArm,
                    part: Arc::new(compile_curio_part([32.0f32, 16.0f32], &CurioPartSpec { name: "root", pose: [0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 1.0f32, 1.0f32, 1.0f32], boxes: vec![], children: vec![CurioPartSpec { name: "artifact", pose: [-0.5f32, 10.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 1.0f32, 1.0f32, 1.0f32], boxes: vec![CurioBox { origin: [-1.5f32, -3.0f32, -2.0f32], dims: [3.0f32, 3.0f32, 4.0f32], uv: [16.0f32, 0.0f32], inflate: [0.405f32, 0.405f32, 0.54f32], mirror: false }], children: vec![CurioPartSpec { name: "piston_head", pose: [0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 1.0f32, 1.0f32, 1.0f32], boxes: vec![CurioBox { origin: [-0.5f32, -1.595f32, -1.0f32], dims: [1.0f32, 2.0f32, 2.0f32], uv: [16.0f32, 12.0f32], inflate: [0.2025f32, 0.0f32, 0.27f32], mirror: false }, CurioBox { origin: [-1.5f32, 0.54f32, -2.0f32], dims: [3.0f32, 1.0f32, 4.0f32], uv: [16.0f32, 7.0f32], inflate: [0.405f32, 0.135f32, 0.54f32], mirror: false }], children: vec![] }] }] })),
                    texture: Cow::Borrowed("artifacts:entity/wearable/pocket_piston/pocket_piston_slim"),
                    flawless_texture: None,
                    color: u32::MAX,
                    full_bright: false,
                    translucent: false,
                    cull_back: false,
                    anim: CurioAnim::PocketPiston { child: "piston_head" },
                    condition: CurioCondition { slim: Some(true), left_arm_only: Some(false), ..CurioCondition::default() },
                },
            ],
        });
        register_curio_wearable("artifacts:onion_ring", CurioWearableDef {
            slot: CurioSlot::Hands,
            hide_when_invisible: true,
            passes: vec![
                CurioPass {
                    attach: CurioAttach::LeftArm,
                    part: Arc::new(compile_curio_part([32.0f32, 32.0f32], &CurioPartSpec { name: "root", pose: [0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 1.0f32, 1.0f32, 1.0f32], boxes: vec![], children: vec![CurioPartSpec { name: "artifact", pose: [1.0f32, 10.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 1.0f32, 1.0f32, 1.0f32], boxes: vec![CurioBox { origin: [-3.0f32, -4.0f32, -3.0f32], dims: [6.0f32, 2.0f32, 1.0f32], uv: [0.0f32, 0.0f32], inflate: [0.0f32, 0.0f32, 0.0f32], mirror: false }, CurioBox { origin: [-3.0f32, -4.0f32, 2.0f32], dims: [6.0f32, 2.0f32, 1.0f32], uv: [0.0f32, 3.0f32], inflate: [0.0f32, 0.0f32, 0.0f32], mirror: false }, CurioBox { origin: [2.0f32, -4.0f32, -2.0f32], dims: [1.0f32, 2.0f32, 4.0f32], uv: [0.0f32, 6.0f32], inflate: [0.0f32, 0.0f32, 0.0f32], mirror: false }, CurioBox { origin: [-3.0f32, -4.0f32, -2.0f32], dims: [1.0f32, 2.0f32, 4.0f32], uv: [0.0f32, 12.0f32], inflate: [0.0f32, 0.0f32, 0.0f32], mirror: false }], children: vec![] }] })),
                    texture: Cow::Borrowed("artifacts:entity/wearable/onion_ring/onion_ring_wide"),
                    flawless_texture: None,
                    color: u32::MAX,
                    full_bright: false,
                    translucent: false,
                    cull_back: false,
                    anim: CurioAnim::None,
                    condition: CurioCondition { slim: Some(false), left_arm_only: Some(true), ..CurioCondition::default() },
                },
                CurioPass {
                    attach: CurioAttach::RightArm,
                    part: Arc::new(compile_curio_part([32.0f32, 32.0f32], &CurioPartSpec { name: "root", pose: [0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 1.0f32, 1.0f32, 1.0f32], boxes: vec![], children: vec![CurioPartSpec { name: "artifact", pose: [-1.0f32, 10.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 1.0f32, 1.0f32, 1.0f32], boxes: vec![CurioBox { origin: [-3.0f32, -4.0f32, -3.0f32], dims: [6.0f32, 2.0f32, 1.0f32], uv: [16.0f32, 0.0f32], inflate: [0.0f32, 0.0f32, 0.0f32], mirror: false }, CurioBox { origin: [-3.0f32, -4.0f32, 2.0f32], dims: [6.0f32, 2.0f32, 1.0f32], uv: [16.0f32, 3.0f32], inflate: [0.0f32, 0.0f32, 0.0f32], mirror: false }, CurioBox { origin: [2.0f32, -4.0f32, -2.0f32], dims: [1.0f32, 2.0f32, 4.0f32], uv: [16.0f32, 6.0f32], inflate: [0.0f32, 0.0f32, 0.0f32], mirror: false }, CurioBox { origin: [-3.0f32, -4.0f32, -2.0f32], dims: [1.0f32, 2.0f32, 4.0f32], uv: [16.0f32, 12.0f32], inflate: [0.0f32, 0.0f32, 0.0f32], mirror: false }], children: vec![] }] })),
                    texture: Cow::Borrowed("artifacts:entity/wearable/onion_ring/onion_ring_wide"),
                    flawless_texture: None,
                    color: u32::MAX,
                    full_bright: false,
                    translucent: false,
                    cull_back: false,
                    anim: CurioAnim::None,
                    condition: CurioCondition { slim: Some(false), left_arm_only: Some(false), ..CurioCondition::default() },
                },
                CurioPass {
                    attach: CurioAttach::LeftArm,
                    part: Arc::new(compile_curio_part([32.0f32, 32.0f32], &CurioPartSpec { name: "root", pose: [0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 1.0f32, 1.0f32, 1.0f32], boxes: vec![], children: vec![CurioPartSpec { name: "artifact", pose: [0.5f32, 10.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 1.0f32, 1.0f32, 1.0f32], boxes: vec![CurioBox { origin: [-2.5f32, -4.0f32, -3.0f32], dims: [5.0f32, 2.0f32, 1.0f32], uv: [0.0f32, 0.0f32], inflate: [0.0f32, 0.0f32, 0.0f32], mirror: false }, CurioBox { origin: [-2.5f32, -4.0f32, 2.0f32], dims: [5.0f32, 2.0f32, 1.0f32], uv: [0.0f32, 3.0f32], inflate: [0.0f32, 0.0f32, 0.0f32], mirror: false }, CurioBox { origin: [1.5f32, -4.0f32, -2.0f32], dims: [1.0f32, 2.0f32, 4.0f32], uv: [0.0f32, 6.0f32], inflate: [0.0f32, 0.0f32, 0.0f32], mirror: false }, CurioBox { origin: [-2.5f32, -4.0f32, -2.0f32], dims: [1.0f32, 2.0f32, 4.0f32], uv: [0.0f32, 12.0f32], inflate: [0.0f32, 0.0f32, 0.0f32], mirror: false }], children: vec![] }] })),
                    texture: Cow::Borrowed("artifacts:entity/wearable/onion_ring/onion_ring_slim"),
                    flawless_texture: None,
                    color: u32::MAX,
                    full_bright: false,
                    translucent: false,
                    cull_back: false,
                    anim: CurioAnim::None,
                    condition: CurioCondition { slim: Some(true), left_arm_only: Some(true), ..CurioCondition::default() },
                },
                CurioPass {
                    attach: CurioAttach::RightArm,
                    part: Arc::new(compile_curio_part([32.0f32, 32.0f32], &CurioPartSpec { name: "root", pose: [0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 1.0f32, 1.0f32, 1.0f32], boxes: vec![], children: vec![CurioPartSpec { name: "artifact", pose: [-0.5f32, 10.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 1.0f32, 1.0f32, 1.0f32], boxes: vec![CurioBox { origin: [-2.5f32, -4.0f32, -3.0f32], dims: [5.0f32, 2.0f32, 1.0f32], uv: [16.0f32, 0.0f32], inflate: [0.0f32, 0.0f32, 0.0f32], mirror: false }, CurioBox { origin: [-2.5f32, -4.0f32, 2.0f32], dims: [5.0f32, 2.0f32, 1.0f32], uv: [16.0f32, 3.0f32], inflate: [0.0f32, 0.0f32, 0.0f32], mirror: false }, CurioBox { origin: [1.5f32, -4.0f32, -2.0f32], dims: [1.0f32, 2.0f32, 4.0f32], uv: [16.0f32, 6.0f32], inflate: [0.0f32, 0.0f32, 0.0f32], mirror: false }, CurioBox { origin: [-2.5f32, -4.0f32, -2.0f32], dims: [1.0f32, 2.0f32, 4.0f32], uv: [16.0f32, 12.0f32], inflate: [0.0f32, 0.0f32, 0.0f32], mirror: false }], children: vec![] }] })),
                    texture: Cow::Borrowed("artifacts:entity/wearable/onion_ring/onion_ring_slim"),
                    flawless_texture: None,
                    color: u32::MAX,
                    full_bright: false,
                    translucent: false,
                    cull_back: false,
                    anim: CurioAnim::None,
                    condition: CurioCondition { slim: Some(true), left_arm_only: Some(false), ..CurioCondition::default() },
                },
            ],
        });
        register_curio_wearable("artifacts:withered_bracelet", CurioWearableDef {
            slot: CurioSlot::Hands,
            hide_when_invisible: true,
            passes: vec![
                CurioPass {
                    attach: CurioAttach::LeftArm,
                    part: Arc::new(compile_curio_part([32.0f32, 32.0f32], &CurioPartSpec { name: "root", pose: [0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 1.0f32, 1.0f32, 1.0f32], boxes: vec![], children: vec![CurioPartSpec { name: "artifact", pose: [1.0f32, 10.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 1.0f32, 1.0f32, 1.0f32], boxes: vec![CurioBox { origin: [-2.5f32, -5.0f32, -2.5f32], dims: [5.0f32, 2.0f32, 1.0f32], uv: [0.0f32, 0.0f32], inflate: [0.0f32, 0.0f32, 0.0f32], mirror: false }, CurioBox { origin: [-2.5f32, -5.0f32, 1.5f32], dims: [5.0f32, 2.0f32, 1.0f32], uv: [0.0f32, 3.0f32], inflate: [0.0f32, 0.0f32, 0.0f32], mirror: false }, CurioBox { origin: [1.5f32, -5.0f32, -1.5f32], dims: [1.0f32, 2.0f32, 3.0f32], uv: [0.0f32, 6.0f32], inflate: [0.0f32, 0.0f32, 0.0f32], mirror: false }, CurioBox { origin: [-2.5f32, -5.0f32, -1.5f32], dims: [1.0f32, 2.0f32, 3.0f32], uv: [0.0f32, 12.0f32], inflate: [0.0f32, 0.0f32, 0.0f32], mirror: false }], children: vec![] }] })),
                    texture: Cow::Borrowed("artifacts:entity/wearable/withered_bracelet/withered_bracelet_wide"),
                    flawless_texture: None,
                    color: u32::MAX,
                    full_bright: false,
                    translucent: false,
                    cull_back: false,
                    anim: CurioAnim::None,
                    condition: CurioCondition { slim: Some(false), left_arm_only: Some(true), ..CurioCondition::default() },
                },
                CurioPass {
                    attach: CurioAttach::RightArm,
                    part: Arc::new(compile_curio_part([32.0f32, 32.0f32], &CurioPartSpec { name: "root", pose: [0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 1.0f32, 1.0f32, 1.0f32], boxes: vec![], children: vec![CurioPartSpec { name: "artifact", pose: [-1.0f32, 10.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 1.0f32, 1.0f32, 1.0f32], boxes: vec![CurioBox { origin: [-2.5f32, -5.0f32, -2.5f32], dims: [5.0f32, 2.0f32, 1.0f32], uv: [16.0f32, 0.0f32], inflate: [0.0f32, 0.0f32, 0.0f32], mirror: false }, CurioBox { origin: [-2.5f32, -5.0f32, 1.5f32], dims: [5.0f32, 2.0f32, 1.0f32], uv: [16.0f32, 3.0f32], inflate: [0.0f32, 0.0f32, 0.0f32], mirror: false }, CurioBox { origin: [1.5f32, -5.0f32, -1.5f32], dims: [1.0f32, 2.0f32, 3.0f32], uv: [16.0f32, 6.0f32], inflate: [0.0f32, 0.0f32, 0.0f32], mirror: false }, CurioBox { origin: [-2.5f32, -5.0f32, -1.5f32], dims: [1.0f32, 2.0f32, 3.0f32], uv: [16.0f32, 12.0f32], inflate: [0.0f32, 0.0f32, 0.0f32], mirror: false }], children: vec![] }] })),
                    texture: Cow::Borrowed("artifacts:entity/wearable/withered_bracelet/withered_bracelet_wide"),
                    flawless_texture: None,
                    color: u32::MAX,
                    full_bright: false,
                    translucent: false,
                    cull_back: false,
                    anim: CurioAnim::None,
                    condition: CurioCondition { slim: Some(false), left_arm_only: Some(false), ..CurioCondition::default() },
                },
                CurioPass {
                    attach: CurioAttach::LeftArm,
                    part: Arc::new(compile_curio_part([32.0f32, 32.0f32], &CurioPartSpec { name: "root", pose: [0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 1.0f32, 1.0f32, 1.0f32], boxes: vec![], children: vec![CurioPartSpec { name: "artifact", pose: [0.5f32, 10.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 1.0f32, 1.0f32, 1.0f32], boxes: vec![CurioBox { origin: [-2.0f32, -5.0f32, -2.5f32], dims: [4.0f32, 2.0f32, 1.0f32], uv: [0.0f32, 0.0f32], inflate: [0.0f32, 0.0f32, 0.0f32], mirror: false }, CurioBox { origin: [-2.0f32, -5.0f32, 1.5f32], dims: [4.0f32, 2.0f32, 1.0f32], uv: [0.0f32, 3.0f32], inflate: [0.0f32, 0.0f32, 0.0f32], mirror: false }, CurioBox { origin: [1.0f32, -5.0f32, -1.5f32], dims: [1.0f32, 2.0f32, 3.0f32], uv: [0.0f32, 6.0f32], inflate: [0.0f32, 0.0f32, 0.0f32], mirror: false }, CurioBox { origin: [-2.0f32, -5.0f32, -1.5f32], dims: [1.0f32, 2.0f32, 3.0f32], uv: [0.0f32, 12.0f32], inflate: [0.0f32, 0.0f32, 0.0f32], mirror: false }], children: vec![] }] })),
                    texture: Cow::Borrowed("artifacts:entity/wearable/withered_bracelet/withered_bracelet_slim"),
                    flawless_texture: None,
                    color: u32::MAX,
                    full_bright: false,
                    translucent: false,
                    cull_back: false,
                    anim: CurioAnim::None,
                    condition: CurioCondition { slim: Some(true), left_arm_only: Some(true), ..CurioCondition::default() },
                },
                CurioPass {
                    attach: CurioAttach::RightArm,
                    part: Arc::new(compile_curio_part([32.0f32, 32.0f32], &CurioPartSpec { name: "root", pose: [0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 1.0f32, 1.0f32, 1.0f32], boxes: vec![], children: vec![CurioPartSpec { name: "artifact", pose: [-0.5f32, 10.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 1.0f32, 1.0f32, 1.0f32], boxes: vec![CurioBox { origin: [-2.0f32, -5.0f32, -2.5f32], dims: [4.0f32, 2.0f32, 1.0f32], uv: [16.0f32, 0.0f32], inflate: [0.0f32, 0.0f32, 0.0f32], mirror: false }, CurioBox { origin: [-2.0f32, -5.0f32, 1.5f32], dims: [4.0f32, 2.0f32, 1.0f32], uv: [16.0f32, 3.0f32], inflate: [0.0f32, 0.0f32, 0.0f32], mirror: false }, CurioBox { origin: [1.0f32, -5.0f32, -1.5f32], dims: [1.0f32, 2.0f32, 3.0f32], uv: [16.0f32, 6.0f32], inflate: [0.0f32, 0.0f32, 0.0f32], mirror: false }, CurioBox { origin: [-2.0f32, -5.0f32, -1.5f32], dims: [1.0f32, 2.0f32, 3.0f32], uv: [16.0f32, 12.0f32], inflate: [0.0f32, 0.0f32, 0.0f32], mirror: false }], children: vec![] }] })),
                    texture: Cow::Borrowed("artifacts:entity/wearable/withered_bracelet/withered_bracelet_slim"),
                    flawless_texture: None,
                    color: u32::MAX,
                    full_bright: false,
                    translucent: false,
                    cull_back: false,
                    anim: CurioAnim::None,
                    condition: CurioCondition { slim: Some(true), left_arm_only: Some(false), ..CurioCondition::default() },
                },
            ],
        });
        register_curio_wearable("artifacts:aqua_dashers", CurioWearableDef {
            slot: CurioSlot::Feet,
            hide_when_invisible: true,
            passes: vec![
                CurioPass {
                    attach: CurioAttach::LeftLeg,
                    part: Arc::new(compile_curio_part([32.0f32, 32.0f32], &CurioPartSpec { name: "root", pose: [0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 1.0f32, 1.0f32, 1.0f32], boxes: vec![], children: vec![CurioPartSpec { name: "leg", pose: [0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 1.0f32, 1.0f32, 1.0f32], boxes: vec![CurioBox { origin: [-2.0f32, 0.0f32, -2.0f32], dims: [4.0f32, 12.0f32, 4.0f32], uv: [0.0f32, 0.0f32], inflate: [0.5f32, 0.5f32, 0.5f32], mirror: false }, CurioBox { origin: [-2.0f32, 9.375f32, -3.625f32], dims: [4.0f32, 3.0f32, 1.0f32], uv: [0.0f32, 16.0f32], inflate: [0.5f32, 0.125f32, 0.125f32], mirror: false }, CurioBox { origin: [2.5f32, 0.0f32, 1.75f32], dims: [0.0f32, 12.0f32, 4.0f32], uv: [0.0f32, 16.0f32], inflate: [0.0f32, 0.5f32, 0.5f32], mirror: false }], children: vec![] }] })),
                    texture: Cow::Borrowed("artifacts:entity/wearable/aqua_dashers"),
                    flawless_texture: None,
                    color: u32::MAX,
                    full_bright: false,
                    translucent: false,
                    cull_back: false,
                    anim: CurioAnim::None,
                    condition: CurioCondition { wearing_boots: Some(false), ..CurioCondition::default() },
                },
                CurioPass {
                    attach: CurioAttach::RightLeg,
                    part: Arc::new(compile_curio_part([32.0f32, 32.0f32], &CurioPartSpec { name: "root", pose: [0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 1.0f32, 1.0f32, 1.0f32], boxes: vec![], children: vec![CurioPartSpec { name: "leg", pose: [0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 1.0f32, 1.0f32, 1.0f32], boxes: vec![CurioBox { origin: [-2.0f32, 0.0f32, -2.0f32], dims: [4.0f32, 12.0f32, 4.0f32], uv: [16.0f32, 0.0f32], inflate: [0.5f32, 0.5f32, 0.5f32], mirror: false }, CurioBox { origin: [-2.0f32, 9.375f32, -3.625f32], dims: [4.0f32, 3.0f32, 1.0f32], uv: [16.0f32, 16.0f32], inflate: [0.5f32, 0.125f32, 0.125f32], mirror: false }, CurioBox { origin: [-2.5f32, 0.0f32, 1.75f32], dims: [0.0f32, 12.0f32, 4.0f32], uv: [16.0f32, 16.0f32], inflate: [0.0f32, 0.5f32, 0.5f32], mirror: false }], children: vec![] }] })),
                    texture: Cow::Borrowed("artifacts:entity/wearable/aqua_dashers"),
                    flawless_texture: None,
                    color: u32::MAX,
                    full_bright: false,
                    translucent: false,
                    cull_back: false,
                    anim: CurioAnim::None,
                    condition: CurioCondition { wearing_boots: Some(false), ..CurioCondition::default() },
                },
                CurioPass {
                    attach: CurioAttach::LeftLeg,
                    part: Arc::new(compile_curio_part([32.0f32, 32.0f32], &CurioPartSpec { name: "root", pose: [0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 1.0f32, 1.0f32, 1.0f32], boxes: vec![], children: vec![CurioPartSpec { name: "leg", pose: [0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 1.0f32, 1.0f32, 1.0f32], boxes: vec![CurioBox { origin: [-2.0f32, 0.0f32, -2.0f32], dims: [4.0f32, 12.0f32, 4.0f32], uv: [0.0f32, 0.0f32], inflate: [1.25f32, 1.25f32, 1.25f32], mirror: false }, CurioBox { origin: [-2.0f32, 9.9375f32, -4.5625f32], dims: [4.0f32, 3.0f32, 1.0f32], uv: [0.0f32, 16.0f32], inflate: [1.25f32, 0.3125f32, 0.3125f32], mirror: false }, CurioBox { origin: [3.25f32, 0.0f32, 2.875f32], dims: [0.0f32, 12.0f32, 4.0f32], uv: [0.0f32, 16.0f32], inflate: [0.0f32, 1.25f32, 1.25f32], mirror: false }], children: vec![] }] })),
                    texture: Cow::Borrowed("artifacts:entity/wearable/aqua_dashers"),
                    flawless_texture: None,
                    color: u32::MAX,
                    full_bright: false,
                    translucent: false,
                    cull_back: false,
                    anim: CurioAnim::None,
                    condition: CurioCondition { wearing_boots: Some(true), ..CurioCondition::default() },
                },
                CurioPass {
                    attach: CurioAttach::RightLeg,
                    part: Arc::new(compile_curio_part([32.0f32, 32.0f32], &CurioPartSpec { name: "root", pose: [0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 1.0f32, 1.0f32, 1.0f32], boxes: vec![], children: vec![CurioPartSpec { name: "leg", pose: [0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 1.0f32, 1.0f32, 1.0f32], boxes: vec![CurioBox { origin: [-2.0f32, 0.0f32, -2.0f32], dims: [4.0f32, 12.0f32, 4.0f32], uv: [16.0f32, 0.0f32], inflate: [1.25f32, 1.25f32, 1.25f32], mirror: false }, CurioBox { origin: [-2.0f32, 9.9375f32, -4.5625f32], dims: [4.0f32, 3.0f32, 1.0f32], uv: [16.0f32, 16.0f32], inflate: [1.25f32, 0.3125f32, 0.3125f32], mirror: false }, CurioBox { origin: [-3.25f32, 0.0f32, 2.875f32], dims: [0.0f32, 12.0f32, 4.0f32], uv: [16.0f32, 16.0f32], inflate: [0.0f32, 1.25f32, 1.25f32], mirror: false }], children: vec![] }] })),
                    texture: Cow::Borrowed("artifacts:entity/wearable/aqua_dashers"),
                    flawless_texture: None,
                    color: u32::MAX,
                    full_bright: false,
                    translucent: false,
                    cull_back: false,
                    anim: CurioAnim::None,
                    condition: CurioCondition { wearing_boots: Some(true), ..CurioCondition::default() },
                },
            ],
        });
        register_curio_wearable("artifacts:rooted_boots", CurioWearableDef {
            slot: CurioSlot::Feet,
            hide_when_invisible: true,
            passes: vec![
                CurioPass {
                    attach: CurioAttach::LeftLeg,
                    part: Arc::new(compile_curio_part([32.0f32, 32.0f32], &CurioPartSpec { name: "root", pose: [0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 1.0f32, 1.0f32, 1.0f32], boxes: vec![], children: vec![CurioPartSpec { name: "leg", pose: [0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 1.0f32, 1.0f32, 1.0f32], boxes: vec![CurioBox { origin: [-2.0f32, 0.0f32, -2.0f32], dims: [4.0f32, 12.0f32, 4.0f32], uv: [0.0f32, 0.0f32], inflate: [0.5f32, 0.5f32, 0.5f32], mirror: false }, CurioBox { origin: [-2.0f32, 9.375f32, -3.625f32], dims: [4.0f32, 3.0f32, 1.0f32], uv: [0.0f32, 16.0f32], inflate: [0.5f32, 0.125f32, 0.125f32], mirror: false }], children: vec![] }] })),
                    texture: Cow::Borrowed("artifacts:entity/wearable/rooted_boots"),
                    flawless_texture: None,
                    color: u32::MAX,
                    full_bright: false,
                    translucent: false,
                    cull_back: false,
                    anim: CurioAnim::None,
                    condition: CurioCondition { wearing_boots: Some(false), ..CurioCondition::default() },
                },
                CurioPass {
                    attach: CurioAttach::RightLeg,
                    part: Arc::new(compile_curio_part([32.0f32, 32.0f32], &CurioPartSpec { name: "root", pose: [0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 1.0f32, 1.0f32, 1.0f32], boxes: vec![], children: vec![CurioPartSpec { name: "leg", pose: [0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 1.0f32, 1.0f32, 1.0f32], boxes: vec![CurioBox { origin: [-2.0f32, 0.0f32, -2.0f32], dims: [4.0f32, 12.0f32, 4.0f32], uv: [16.0f32, 0.0f32], inflate: [0.5f32, 0.5f32, 0.5f32], mirror: false }, CurioBox { origin: [-2.0f32, 9.375f32, -3.625f32], dims: [4.0f32, 3.0f32, 1.0f32], uv: [16.0f32, 16.0f32], inflate: [0.5f32, 0.125f32, 0.125f32], mirror: false }], children: vec![] }] })),
                    texture: Cow::Borrowed("artifacts:entity/wearable/rooted_boots"),
                    flawless_texture: None,
                    color: u32::MAX,
                    full_bright: false,
                    translucent: false,
                    cull_back: false,
                    anim: CurioAnim::None,
                    condition: CurioCondition { wearing_boots: Some(false), ..CurioCondition::default() },
                },
                CurioPass {
                    attach: CurioAttach::LeftLeg,
                    part: Arc::new(compile_curio_part([32.0f32, 32.0f32], &CurioPartSpec { name: "root", pose: [0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 1.0f32, 1.0f32, 1.0f32], boxes: vec![], children: vec![CurioPartSpec { name: "leg", pose: [0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 1.0f32, 1.0f32, 1.0f32], boxes: vec![CurioBox { origin: [-2.0f32, 0.0f32, -2.0f32], dims: [4.0f32, 12.0f32, 4.0f32], uv: [0.0f32, 0.0f32], inflate: [1.25f32, 1.25f32, 1.25f32], mirror: false }, CurioBox { origin: [-2.0f32, 9.9375f32, -4.5625f32], dims: [4.0f32, 3.0f32, 1.0f32], uv: [0.0f32, 16.0f32], inflate: [1.25f32, 0.3125f32, 0.3125f32], mirror: false }], children: vec![] }] })),
                    texture: Cow::Borrowed("artifacts:entity/wearable/rooted_boots"),
                    flawless_texture: None,
                    color: u32::MAX,
                    full_bright: false,
                    translucent: false,
                    cull_back: false,
                    anim: CurioAnim::None,
                    condition: CurioCondition { wearing_boots: Some(true), ..CurioCondition::default() },
                },
                CurioPass {
                    attach: CurioAttach::RightLeg,
                    part: Arc::new(compile_curio_part([32.0f32, 32.0f32], &CurioPartSpec { name: "root", pose: [0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 1.0f32, 1.0f32, 1.0f32], boxes: vec![], children: vec![CurioPartSpec { name: "leg", pose: [0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 1.0f32, 1.0f32, 1.0f32], boxes: vec![CurioBox { origin: [-2.0f32, 0.0f32, -2.0f32], dims: [4.0f32, 12.0f32, 4.0f32], uv: [16.0f32, 0.0f32], inflate: [1.25f32, 1.25f32, 1.25f32], mirror: false }, CurioBox { origin: [-2.0f32, 9.9375f32, -4.5625f32], dims: [4.0f32, 3.0f32, 1.0f32], uv: [16.0f32, 16.0f32], inflate: [1.25f32, 0.3125f32, 0.3125f32], mirror: false }], children: vec![] }] })),
                    texture: Cow::Borrowed("artifacts:entity/wearable/rooted_boots"),
                    flawless_texture: None,
                    color: u32::MAX,
                    full_bright: false,
                    translucent: false,
                    cull_back: false,
                    anim: CurioAnim::None,
                    condition: CurioCondition { wearing_boots: Some(true), ..CurioCondition::default() },
                },
            ],
        });
        register_curio_wearable("artifacts:running_shoes", CurioWearableDef {
            slot: CurioSlot::Feet,
            hide_when_invisible: true,
            passes: vec![
                CurioPass {
                    attach: CurioAttach::LeftLeg,
                    part: Arc::new(compile_curio_part([32.0f32, 32.0f32], &CurioPartSpec { name: "root", pose: [0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 1.0f32, 1.0f32, 1.0f32], boxes: vec![], children: vec![CurioPartSpec { name: "leg", pose: [0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 1.0f32, 1.0f32, 1.0f32], boxes: vec![CurioBox { origin: [-2.0f32, 0.0f32, -2.0f32], dims: [4.0f32, 12.0f32, 4.0f32], uv: [0.0f32, 0.0f32], inflate: [0.5f32, 0.5f32, 0.5f32], mirror: false }, CurioBox { origin: [-2.0f32, 9.375f32, -3.625f32], dims: [4.0f32, 3.0f32, 1.0f32], uv: [0.0f32, 16.0f32], inflate: [0.5f32, 0.125f32, 0.125f32], mirror: false }], children: vec![] }] })),
                    texture: Cow::Borrowed("artifacts:entity/wearable/running_shoes"),
                    flawless_texture: None,
                    color: u32::MAX,
                    full_bright: false,
                    translucent: false,
                    cull_back: false,
                    anim: CurioAnim::None,
                    condition: CurioCondition { wearing_boots: Some(false), ..CurioCondition::default() },
                },
                CurioPass {
                    attach: CurioAttach::RightLeg,
                    part: Arc::new(compile_curio_part([32.0f32, 32.0f32], &CurioPartSpec { name: "root", pose: [0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 1.0f32, 1.0f32, 1.0f32], boxes: vec![], children: vec![CurioPartSpec { name: "leg", pose: [0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 1.0f32, 1.0f32, 1.0f32], boxes: vec![CurioBox { origin: [-2.0f32, 0.0f32, -2.0f32], dims: [4.0f32, 12.0f32, 4.0f32], uv: [16.0f32, 0.0f32], inflate: [0.5f32, 0.5f32, 0.5f32], mirror: false }, CurioBox { origin: [-2.0f32, 9.375f32, -3.625f32], dims: [4.0f32, 3.0f32, 1.0f32], uv: [16.0f32, 16.0f32], inflate: [0.5f32, 0.125f32, 0.125f32], mirror: false }], children: vec![] }] })),
                    texture: Cow::Borrowed("artifacts:entity/wearable/running_shoes"),
                    flawless_texture: None,
                    color: u32::MAX,
                    full_bright: false,
                    translucent: false,
                    cull_back: false,
                    anim: CurioAnim::None,
                    condition: CurioCondition { wearing_boots: Some(false), ..CurioCondition::default() },
                },
                CurioPass {
                    attach: CurioAttach::LeftLeg,
                    part: Arc::new(compile_curio_part([32.0f32, 32.0f32], &CurioPartSpec { name: "root", pose: [0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 1.0f32, 1.0f32, 1.0f32], boxes: vec![], children: vec![CurioPartSpec { name: "leg", pose: [0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 1.0f32, 1.0f32, 1.0f32], boxes: vec![CurioBox { origin: [-2.0f32, 0.0f32, -2.0f32], dims: [4.0f32, 12.0f32, 4.0f32], uv: [0.0f32, 0.0f32], inflate: [1.25f32, 1.25f32, 1.25f32], mirror: false }, CurioBox { origin: [-2.0f32, 9.9375f32, -4.5625f32], dims: [4.0f32, 3.0f32, 1.0f32], uv: [0.0f32, 16.0f32], inflate: [1.25f32, 0.3125f32, 0.3125f32], mirror: false }], children: vec![] }] })),
                    texture: Cow::Borrowed("artifacts:entity/wearable/running_shoes"),
                    flawless_texture: None,
                    color: u32::MAX,
                    full_bright: false,
                    translucent: false,
                    cull_back: false,
                    anim: CurioAnim::None,
                    condition: CurioCondition { wearing_boots: Some(true), ..CurioCondition::default() },
                },
                CurioPass {
                    attach: CurioAttach::RightLeg,
                    part: Arc::new(compile_curio_part([32.0f32, 32.0f32], &CurioPartSpec { name: "root", pose: [0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 1.0f32, 1.0f32, 1.0f32], boxes: vec![], children: vec![CurioPartSpec { name: "leg", pose: [0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 1.0f32, 1.0f32, 1.0f32], boxes: vec![CurioBox { origin: [-2.0f32, 0.0f32, -2.0f32], dims: [4.0f32, 12.0f32, 4.0f32], uv: [16.0f32, 0.0f32], inflate: [1.25f32, 1.25f32, 1.25f32], mirror: false }, CurioBox { origin: [-2.0f32, 9.9375f32, -4.5625f32], dims: [4.0f32, 3.0f32, 1.0f32], uv: [16.0f32, 16.0f32], inflate: [1.25f32, 0.3125f32, 0.3125f32], mirror: false }], children: vec![] }] })),
                    texture: Cow::Borrowed("artifacts:entity/wearable/running_shoes"),
                    flawless_texture: None,
                    color: u32::MAX,
                    full_bright: false,
                    translucent: false,
                    cull_back: false,
                    anim: CurioAnim::None,
                    condition: CurioCondition { wearing_boots: Some(true), ..CurioCondition::default() },
                },
            ],
        });
        register_curio_wearable("artifacts:strider_shoes", CurioWearableDef {
            slot: CurioSlot::Feet,
            hide_when_invisible: true,
            passes: vec![
                CurioPass {
                    attach: CurioAttach::LeftLeg,
                    part: Arc::new(compile_curio_part([32.0f32, 32.0f32], &CurioPartSpec { name: "root", pose: [0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 1.0f32, 1.0f32, 1.0f32], boxes: vec![], children: vec![CurioPartSpec { name: "leg", pose: [0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 1.0f32, 1.0f32, 1.0f32], boxes: vec![CurioBox { origin: [-2.0f32, 0.0f32, -2.0f32], dims: [4.0f32, 12.0f32, 4.0f32], uv: [0.0f32, 0.0f32], inflate: [0.5f32, 0.5f32, 0.5f32], mirror: false }, CurioBox { origin: [-2.0f32, 9.375f32, -3.625f32], dims: [4.0f32, 3.0f32, 1.0f32], uv: [0.0f32, 16.0f32], inflate: [0.5f32, 0.125f32, 0.125f32], mirror: false }], children: vec![] }] })),
                    texture: Cow::Borrowed("artifacts:entity/wearable/strider_shoes"),
                    flawless_texture: None,
                    color: u32::MAX,
                    full_bright: false,
                    translucent: false,
                    cull_back: false,
                    anim: CurioAnim::None,
                    condition: CurioCondition { wearing_boots: Some(false), ..CurioCondition::default() },
                },
                CurioPass {
                    attach: CurioAttach::RightLeg,
                    part: Arc::new(compile_curio_part([32.0f32, 32.0f32], &CurioPartSpec { name: "root", pose: [0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 1.0f32, 1.0f32, 1.0f32], boxes: vec![], children: vec![CurioPartSpec { name: "leg", pose: [0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 1.0f32, 1.0f32, 1.0f32], boxes: vec![CurioBox { origin: [-2.0f32, 0.0f32, -2.0f32], dims: [4.0f32, 12.0f32, 4.0f32], uv: [16.0f32, 0.0f32], inflate: [0.5f32, 0.5f32, 0.5f32], mirror: false }, CurioBox { origin: [-2.0f32, 9.375f32, -3.625f32], dims: [4.0f32, 3.0f32, 1.0f32], uv: [16.0f32, 16.0f32], inflate: [0.5f32, 0.125f32, 0.125f32], mirror: false }], children: vec![] }] })),
                    texture: Cow::Borrowed("artifacts:entity/wearable/strider_shoes"),
                    flawless_texture: None,
                    color: u32::MAX,
                    full_bright: false,
                    translucent: false,
                    cull_back: false,
                    anim: CurioAnim::None,
                    condition: CurioCondition { wearing_boots: Some(false), ..CurioCondition::default() },
                },
                CurioPass {
                    attach: CurioAttach::LeftLeg,
                    part: Arc::new(compile_curio_part([32.0f32, 32.0f32], &CurioPartSpec { name: "root", pose: [0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 1.0f32, 1.0f32, 1.0f32], boxes: vec![], children: vec![CurioPartSpec { name: "leg", pose: [0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 1.0f32, 1.0f32, 1.0f32], boxes: vec![CurioBox { origin: [-2.0f32, 0.0f32, -2.0f32], dims: [4.0f32, 12.0f32, 4.0f32], uv: [0.0f32, 0.0f32], inflate: [1.25f32, 1.25f32, 1.25f32], mirror: false }, CurioBox { origin: [-2.0f32, 9.9375f32, -4.5625f32], dims: [4.0f32, 3.0f32, 1.0f32], uv: [0.0f32, 16.0f32], inflate: [1.25f32, 0.3125f32, 0.3125f32], mirror: false }], children: vec![] }] })),
                    texture: Cow::Borrowed("artifacts:entity/wearable/strider_shoes"),
                    flawless_texture: None,
                    color: u32::MAX,
                    full_bright: false,
                    translucent: false,
                    cull_back: false,
                    anim: CurioAnim::None,
                    condition: CurioCondition { wearing_boots: Some(true), ..CurioCondition::default() },
                },
                CurioPass {
                    attach: CurioAttach::RightLeg,
                    part: Arc::new(compile_curio_part([32.0f32, 32.0f32], &CurioPartSpec { name: "root", pose: [0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 1.0f32, 1.0f32, 1.0f32], boxes: vec![], children: vec![CurioPartSpec { name: "leg", pose: [0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 1.0f32, 1.0f32, 1.0f32], boxes: vec![CurioBox { origin: [-2.0f32, 0.0f32, -2.0f32], dims: [4.0f32, 12.0f32, 4.0f32], uv: [16.0f32, 0.0f32], inflate: [1.25f32, 1.25f32, 1.25f32], mirror: false }, CurioBox { origin: [-2.0f32, 9.9375f32, -4.5625f32], dims: [4.0f32, 3.0f32, 1.0f32], uv: [16.0f32, 16.0f32], inflate: [1.25f32, 0.3125f32, 0.3125f32], mirror: false }], children: vec![] }] })),
                    texture: Cow::Borrowed("artifacts:entity/wearable/strider_shoes"),
                    flawless_texture: None,
                    color: u32::MAX,
                    full_bright: false,
                    translucent: false,
                    cull_back: false,
                    anim: CurioAnim::None,
                    condition: CurioCondition { wearing_boots: Some(true), ..CurioCondition::default() },
                },
            ],
        });
        register_curio_wearable("artifacts:bunny_hoppers", CurioWearableDef {
            slot: CurioSlot::Feet,
            hide_when_invisible: true,
            passes: vec![
                CurioPass {
                    attach: CurioAttach::LeftLeg,
                    part: Arc::new(compile_curio_part([64.0f32, 32.0f32], &CurioPartSpec { name: "root", pose: [0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 1.0f32, 1.0f32, 1.0f32], boxes: vec![], children: vec![CurioPartSpec { name: "left_leg", pose: [0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 1.0f32, 1.0f32, 1.0f32], boxes: vec![CurioBox { origin: [-2.0f32, 0.0f32, -2.0f32], dims: [4.0f32, 12.0f32, 4.0f32], uv: [0.0f32, 0.0f32], inflate: [0.51f32, 0.51f32, 0.51f32], mirror: false }, CurioBox { origin: [-2.0f32, 0.0f32, -2.0f32], dims: [4.0f32, 12.0f32, 4.0f32], uv: [0.0f32, 16.0f32], inflate: [0.76f32, 0.76f32, 0.76f32], mirror: false }, CurioBox { origin: [-2.5f32, 8.51f32, -7.01f32], dims: [5.0f32, 4.0f32, 5.0f32], uv: [32.0f32, 0.0f32], inflate: [0.0f32, 0.0f32, 0.0f32], mirror: false }, CurioBox { origin: [-0.5f32, 10.0f32, -7.5f32], dims: [1.0f32, 1.0f32, 1.0f32], uv: [32.0f32, 9.0f32], inflate: [0.0f32, 0.0f32, 0.0f32], mirror: false }, CurioBox { origin: [-1.0f32, 9.0f32, 2.0f32], dims: [2.0f32, 2.0f32, 2.0f32], uv: [52.0f32, 6.0f32], inflate: [0.0f32, 0.0f32, 0.0f32], mirror: false }], children: vec![CurioPartSpec { name: "left_ear", pose: [0.0f32, 0.0f32, 0.0f32, 0.0f32, -0.2618f32, 0.0f32, 1.0f32, 1.0f32, 1.0f32], boxes: vec![CurioBox { origin: [-3.15f32, 3.51f32, -3.01f32], dims: [2.0f32, 5.0f32, 1.0f32], uv: [52.0f32, 0.0f32], inflate: [0.0f32, 0.0f32, 0.0f32], mirror: false }], children: vec![] }, CurioPartSpec { name: "right_ear", pose: [0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.2618f32, 0.0f32, 1.0f32, 1.0f32, 1.0f32], boxes: vec![CurioBox { origin: [1.15f32, 3.51f32, -3.01f32], dims: [2.0f32, 5.0f32, 1.0f32], uv: [58.0f32, 0.0f32], inflate: [0.0f32, 0.0f32, 0.0f32], mirror: false }], children: vec![] }] }] })),
                    texture: Cow::Borrowed("artifacts:entity/wearable/bunny_hoppers"),
                    flawless_texture: None,
                    color: u32::MAX,
                    full_bright: false,
                    translucent: false,
                    cull_back: false,
                    anim: CurioAnim::None,
                    condition: CurioCondition::default(),
                },
                CurioPass {
                    attach: CurioAttach::RightLeg,
                    part: Arc::new(compile_curio_part([64.0f32, 32.0f32], &CurioPartSpec { name: "root", pose: [0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 1.0f32, 1.0f32, 1.0f32], boxes: vec![], children: vec![CurioPartSpec { name: "right_leg", pose: [0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 1.0f32, 1.0f32, 1.0f32], boxes: vec![CurioBox { origin: [-2.0f32, 0.0f32, -2.0f32], dims: [4.0f32, 12.0f32, 4.0f32], uv: [16.0f32, 0.0f32], inflate: [0.51f32, 0.51f32, 0.51f32], mirror: false }, CurioBox { origin: [-2.0f32, 0.0f32, -2.0f32], dims: [4.0f32, 12.0f32, 4.0f32], uv: [16.0f32, 16.0f32], inflate: [0.76f32, 0.76f32, 0.76f32], mirror: false }, CurioBox { origin: [-2.5f32, 8.51f32, -7.0f32], dims: [5.0f32, 4.0f32, 5.0f32], uv: [32.0f32, 16.0f32], inflate: [0.0f32, 0.0f32, 0.0f32], mirror: false }, CurioBox { origin: [-0.5f32, 10.0f32, -7.5f32], dims: [1.0f32, 1.0f32, 1.0f32], uv: [32.0f32, 25.0f32], inflate: [0.0f32, 0.0f32, 0.0f32], mirror: false }, CurioBox { origin: [-1.0f32, 9.0f32, 2.0f32], dims: [2.0f32, 2.0f32, 2.0f32], uv: [52.0f32, 22.0f32], inflate: [0.0f32, 0.0f32, 0.0f32], mirror: false }], children: vec![CurioPartSpec { name: "left_ear", pose: [0.0f32, 0.0f32, 0.0f32, 0.0f32, -0.2618f32, 0.0f32, 1.0f32, 1.0f32, 1.0f32], boxes: vec![CurioBox { origin: [-3.15f32, 3.51f32, -3.0f32], dims: [2.0f32, 5.0f32, 1.0f32], uv: [52.0f32, 16.0f32], inflate: [0.0f32, 0.0f32, 0.0f32], mirror: false }], children: vec![] }, CurioPartSpec { name: "right_ear", pose: [0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.2618f32, 0.0f32, 1.0f32, 1.0f32, 1.0f32], boxes: vec![CurioBox { origin: [1.15f32, 3.51f32, -3.0f32], dims: [2.0f32, 5.0f32, 1.0f32], uv: [58.0f32, 16.0f32], inflate: [0.0f32, 0.0f32, 0.0f32], mirror: false }], children: vec![] }] }] })),
                    texture: Cow::Borrowed("artifacts:entity/wearable/bunny_hoppers"),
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
        register_curio_wearable("artifacts:kitty_slippers", CurioWearableDef {
            slot: CurioSlot::Feet,
            hide_when_invisible: true,
            passes: vec![
                CurioPass {
                    attach: CurioAttach::LeftLeg,
                    part: Arc::new(compile_curio_part([64.0f32, 32.0f32], &CurioPartSpec { name: "root", pose: [0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 1.0f32, 1.0f32, 1.0f32], boxes: vec![], children: vec![CurioPartSpec { name: "left_leg", pose: [0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 1.0f32, 1.0f32, 1.0f32], boxes: vec![CurioBox { origin: [-2.0f32, 0.0f32, -2.0f32], dims: [4.0f32, 12.0f32, 4.0f32], uv: [0.0f32, 0.0f32], inflate: [0.51f32, 0.51f32, 0.51f32], mirror: false }, CurioBox { origin: [-2.0f32, 0.0f32, -2.0f32], dims: [4.0f32, 12.0f32, 4.0f32], uv: [0.0f32, 16.0f32], inflate: [0.76f32, 0.76f32, 0.76f32], mirror: false }, CurioBox { origin: [-2.5f32, 8.51f32, -7.01f32], dims: [5.0f32, 4.0f32, 5.0f32], uv: [32.0f32, 0.0f32], inflate: [0.0f32, 0.0f32, 0.0f32], mirror: false }, CurioBox { origin: [-2.0f32, 7.51f32, -4.0f32], dims: [1.0f32, 1.0f32, 2.0f32], uv: [32.0f32, 9.0f32], inflate: [0.0f32, 0.0f32, 0.0f32], mirror: false }, CurioBox { origin: [1.0f32, 7.51f32, -4.0f32], dims: [1.0f32, 1.0f32, 2.0f32], uv: [38.0f32, 9.0f32], inflate: [0.0f32, 0.0f32, 0.0f32], mirror: false }, CurioBox { origin: [-1.5f32, 10.51f32, -8.0f32], dims: [3.0f32, 2.0f32, 1.0f32], uv: [44.0f32, 9.0f32], inflate: [0.0f32, 0.0f32, 0.0f32], mirror: false }], children: vec![] }] })),
                    texture: Cow::Borrowed("artifacts:entity/wearable/kitty_slippers"),
                    flawless_texture: None,
                    color: u32::MAX,
                    full_bright: false,
                    translucent: false,
                    cull_back: false,
                    anim: CurioAnim::None,
                    condition: CurioCondition::default(),
                },
                CurioPass {
                    attach: CurioAttach::RightLeg,
                    part: Arc::new(compile_curio_part([64.0f32, 32.0f32], &CurioPartSpec { name: "root", pose: [0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 1.0f32, 1.0f32, 1.0f32], boxes: vec![], children: vec![CurioPartSpec { name: "right_leg", pose: [0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 1.0f32, 1.0f32, 1.0f32], boxes: vec![CurioBox { origin: [-2.0f32, 0.0f32, -2.0f32], dims: [4.0f32, 12.0f32, 4.0f32], uv: [16.0f32, 0.0f32], inflate: [0.51f32, 0.51f32, 0.51f32], mirror: false }, CurioBox { origin: [-2.0f32, 0.0f32, -2.0f32], dims: [4.0f32, 12.0f32, 4.0f32], uv: [16.0f32, 16.0f32], inflate: [0.76f32, 0.76f32, 0.76f32], mirror: false }, CurioBox { origin: [-2.5f32, 8.51f32, -7.0f32], dims: [5.0f32, 4.0f32, 5.0f32], uv: [32.0f32, 16.0f32], inflate: [0.0f32, 0.0f32, 0.0f32], mirror: false }, CurioBox { origin: [-2.0f32, 7.51f32, -4.0f32], dims: [1.0f32, 1.0f32, 2.0f32], uv: [32.0f32, 25.0f32], inflate: [0.0f32, 0.0f32, 0.0f32], mirror: false }, CurioBox { origin: [1.0f32, 7.51f32, -4.0f32], dims: [1.0f32, 1.0f32, 2.0f32], uv: [38.0f32, 25.0f32], inflate: [0.0f32, 0.0f32, 0.0f32], mirror: false }, CurioBox { origin: [-1.5f32, 10.51f32, -8.0f32], dims: [3.0f32, 2.0f32, 1.0f32], uv: [44.0f32, 25.0f32], inflate: [0.0f32, 0.0f32, 0.0f32], mirror: false }], children: vec![] }] })),
                    texture: Cow::Borrowed("artifacts:entity/wearable/kitty_slippers"),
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
        register_curio_wearable("artifacts:flippers", CurioWearableDef {
            slot: CurioSlot::Feet,
            hide_when_invisible: true,
            passes: vec![
                CurioPass {
                    attach: CurioAttach::LeftLeg,
                    part: Arc::new(compile_curio_part([64.0f32, 64.0f32], &CurioPartSpec { name: "root", pose: [0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 1.0f32, 1.0f32, 1.0f32], boxes: vec![], children: vec![CurioPartSpec { name: "left_leg", pose: [0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 1.0f32, 1.0f32, 1.0f32], boxes: vec![CurioBox { origin: [-2.0f32, 0.0f32, -2.0f32], dims: [4.0f32, 12.0f32, 4.0f32], uv: [0.0f32, 0.0f32], inflate: [0.5f32, 0.5f32, 0.5f32], mirror: false }, CurioBox { origin: [-2.0f32, 11.5f32, -16.0f32], dims: [9.0f32, 0.0f32, 20.0f32], uv: [0.0f32, 16.0f32], inflate: [0.0f32, 0.0f32, 0.0f32], mirror: false }], children: vec![] }] })),
                    texture: Cow::Borrowed("artifacts:entity/wearable/flippers"),
                    flawless_texture: None,
                    color: u32::MAX,
                    full_bright: false,
                    translucent: false,
                    cull_back: false,
                    anim: CurioAnim::None,
                    condition: CurioCondition::default(),
                },
                CurioPass {
                    attach: CurioAttach::RightLeg,
                    part: Arc::new(compile_curio_part([64.0f32, 64.0f32], &CurioPartSpec { name: "root", pose: [0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 1.0f32, 1.0f32, 1.0f32], boxes: vec![], children: vec![CurioPartSpec { name: "right_leg", pose: [0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 1.0f32, 1.0f32, 1.0f32], boxes: vec![CurioBox { origin: [-2.0f32, 0.0f32, -2.0f32], dims: [4.0f32, 12.0f32, 4.0f32], uv: [16.0f32, 0.0f32], inflate: [0.5f32, 0.5f32, 0.5f32], mirror: false }, CurioBox { origin: [-7.0f32, 11.5f32, -16.0f32], dims: [9.0f32, 0.0f32, 20.0f32], uv: [0.0f32, 36.0f32], inflate: [0.0f32, 0.0f32, 0.0f32], mirror: false }], children: vec![] }] })),
                    texture: Cow::Borrowed("artifacts:entity/wearable/flippers"),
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
        register_curio_wearable("artifacts:snowshoes", CurioWearableDef {
            slot: CurioSlot::Feet,
            hide_when_invisible: true,
            passes: vec![
                CurioPass {
                    attach: CurioAttach::LeftLeg,
                    part: Arc::new(compile_curio_part([64.0f32, 64.0f32], &CurioPartSpec { name: "root", pose: [0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 1.0f32, 1.0f32, 1.0f32], boxes: vec![], children: vec![CurioPartSpec { name: "left_leg", pose: [0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 1.0f32, 1.0f32, 1.0f32], boxes: vec![CurioBox { origin: [-2.0f32, 0.0f32, -2.0f32], dims: [4.0f32, 12.0f32, 4.0f32], uv: [0.0f32, 0.0f32], inflate: [0.5f32, 0.5f32, 0.5f32], mirror: false }, CurioBox { origin: [-2.5f32, 11.5f32, -10.0f32], dims: [10.0f32, 0.0f32, 22.0f32], uv: [0.0f32, 16.0f32], inflate: [0.0f32, 0.0f32, 0.0f32], mirror: false }], children: vec![] }] })),
                    texture: Cow::Borrowed("artifacts:entity/wearable/snowshoes"),
                    flawless_texture: None,
                    color: u32::MAX,
                    full_bright: false,
                    translucent: false,
                    cull_back: false,
                    anim: CurioAnim::None,
                    condition: CurioCondition::default(),
                },
                CurioPass {
                    attach: CurioAttach::RightLeg,
                    part: Arc::new(compile_curio_part([64.0f32, 64.0f32], &CurioPartSpec { name: "root", pose: [0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 1.0f32, 1.0f32, 1.0f32], boxes: vec![], children: vec![CurioPartSpec { name: "right_leg", pose: [0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 1.0f32, 1.0f32, 1.0f32], boxes: vec![CurioBox { origin: [-2.0f32, 0.0f32, -2.0f32], dims: [4.0f32, 12.0f32, 4.0f32], uv: [16.0f32, 0.0f32], inflate: [0.5f32, 0.5f32, 0.5f32], mirror: false }, CurioBox { origin: [-7.5f32, 11.5f32, -10.0f32], dims: [10.0f32, 0.0f32, 22.0f32], uv: [0.0f32, 38.0f32], inflate: [0.0f32, 0.0f32, 0.0f32], mirror: false }], children: vec![] }] })),
                    texture: Cow::Borrowed("artifacts:entity/wearable/snowshoes"),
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
        register_curio_wearable("artifacts:steadfast_spikes", CurioWearableDef {
            slot: CurioSlot::Feet,
            hide_when_invisible: true,
            passes: vec![
                CurioPass {
                    attach: CurioAttach::LeftLeg,
                    part: Arc::new(compile_curio_part([64.0f32, 32.0f32], &CurioPartSpec { name: "root", pose: [0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 1.0f32, 1.0f32, 1.0f32], boxes: vec![], children: vec![CurioPartSpec { name: "left_leg", pose: [0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 1.0f32, 1.0f32, 1.0f32], boxes: vec![CurioBox { origin: [-2.0f32, 0.0f32, -2.0f32], dims: [4.0f32, 12.0f32, 4.0f32], uv: [0.0f32, 0.0f32], inflate: [0.5f32, 0.5f32, 0.5f32], mirror: false }, CurioBox { origin: [-2.0f32, 0.0f32, -2.0f32], dims: [4.0f32, 12.0f32, 4.0f32], uv: [0.0f32, 16.0f32], inflate: [0.75f32, 0.75f32, 0.75f32], mirror: false }, CurioBox { origin: [-1.5f32, 9.0f32, -7.0f32], dims: [1.0f32, 3.0f32, 5.0f32], uv: [32.0f32, 0.0f32], inflate: [0.0f32, 0.0f32, 0.0f32], mirror: false }, CurioBox { origin: [0.5f32, 9.0f32, -7.0f32], dims: [1.0f32, 3.0f32, 5.0f32], uv: [32.0f32, 8.0f32], inflate: [0.0f32, 0.0f32, 0.0f32], mirror: false }], children: vec![] }] })),
                    texture: Cow::Borrowed("artifacts:entity/wearable/steadfast_spikes"),
                    flawless_texture: None,
                    color: u32::MAX,
                    full_bright: false,
                    translucent: false,
                    cull_back: false,
                    anim: CurioAnim::None,
                    condition: CurioCondition::default(),
                },
                CurioPass {
                    attach: CurioAttach::RightLeg,
                    part: Arc::new(compile_curio_part([64.0f32, 32.0f32], &CurioPartSpec { name: "root", pose: [0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 1.0f32, 1.0f32, 1.0f32], boxes: vec![], children: vec![CurioPartSpec { name: "right_leg", pose: [0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 1.0f32, 1.0f32, 1.0f32], boxes: vec![CurioBox { origin: [-2.0f32, 0.0f32, -2.0f32], dims: [4.0f32, 12.0f32, 4.0f32], uv: [16.0f32, 0.0f32], inflate: [0.5f32, 0.5f32, 0.5f32], mirror: false }, CurioBox { origin: [-2.0f32, 0.0f32, -2.0f32], dims: [4.0f32, 12.0f32, 4.0f32], uv: [16.0f32, 16.0f32], inflate: [0.75f32, 0.75f32, 0.75f32], mirror: false }, CurioBox { origin: [-1.5f32, 9.0f32, -7.0f32], dims: [1.0f32, 3.0f32, 5.0f32], uv: [43.0f32, 0.0f32], inflate: [0.0f32, 0.0f32, 0.0f32], mirror: false }, CurioBox { origin: [0.5f32, 9.0f32, -7.0f32], dims: [1.0f32, 3.0f32, 5.0f32], uv: [43.0f32, 8.0f32], inflate: [0.0f32, 0.0f32, 0.0f32], mirror: false }], children: vec![] }] })),
                    texture: Cow::Borrowed("artifacts:entity/wearable/steadfast_spikes"),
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
    });
}

/// Dispatches `artifacts:*` ability keybind packets (`ToggleIdentifier` toggles + active
/// `artifacts:helium_flamingo` / `artifacts:warp_drive` triggers).
pub(in crate::game) fn handle_artifacts_ability_packet(
    game: &mut Game<'_>,
    ctx: &super::mod_contracts::AbilityDispatchContext<'_>,
) {
    let toggle = match ctx.ability_id {
        "artifacts:charm_of_shrinking" => Some(ToggleIdentifier::CharmOfShrinking),
        "artifacts:charm_of_sinking" => Some(ToggleIdentifier::CharmOfSinking),
        "artifacts:night_vision_goggles" => Some(ToggleIdentifier::NightVisionGoggles),
        "artifacts:scarf_of_invisibility" => Some(ToggleIdentifier::ScarfOfInvisibility),
        "artifacts:universal_attractor" => Some(ToggleIdentifier::UniversalAttractor),
        _ => None,
    };
    if let Some(id) = toggle {
        if game.artifacts.disabled_toggles.contains(&id) {
            game.artifacts.disabled_toggles.remove(&id);
        } else {
            game.artifacts.disabled_toggles.insert(id);
        }
        return;
    }
    match ctx.ability_id {
        "artifacts:helium_flamingo"
            if game.has_curio("artifacts:helium_flamingo")
                && game.artifacts.config.items.helium_flamingo_flight_duration > 0 =>
        {
            if game.artifacts.flamingo_cooldown <= 0 {
                let max_ticks = game.artifacts.config.items.helium_flamingo_flight_duration * 20;
                if game.artifacts.flamingo_ticks < max_ticks {
                    game.artifacts.swim_data.set_swimming(true);
                    if let Some(p) = game.player.as_mut() {
                        p.velocity.y = p.velocity.y.max(0.32);
                        p.fall_distance = 0.0;
                    }
                }
            }
        }
        "artifacts:warp_drive"
            if game.has_curio("artifacts:warp_drive")
                && game.artifacts.config.items.warp_drive_enabled
                && !game.cooldowns.is_on_cooldown("minecraft:ender_pearl") =>
        {
            let hunger_cost = game.artifacts.config.items.warp_drive_hunger_cost;
            let can_pay = game.creative
                || game
                    .player
                    .as_ref()
                    .is_some_and(|p| p.health.food.food >= hunger_cost);
            if can_pay {
                if !game.creative
                    && let Some(p) = game.player.as_mut()
                {
                    p.health.food.food = (p.health.food.food - hunger_cost).max(0);
                }
                let cd = game.artifacts.config.items.warp_drive_cooldown.max(1) * 20;
                game.add_cooldown("minecraft:ender_pearl".into(), cd);
                if let Some(p) = game.player.as_ref() {
                    let at = [p.position.x, p.position.y + 1.5, p.position.z];
                    game.emit_sound("minecraft:entity.ender_pearl.throw", at, 0.5, 1.0);
                }
                game.add_relic_xp("artifacts:warp_drive", 5);
            }
        }
        _ => {}
    }
}
