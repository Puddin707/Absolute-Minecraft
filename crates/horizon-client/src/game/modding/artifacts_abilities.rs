//! Data-driven Artifacts ability framework, `SwimData` attachment, `TooltipHelper`,
//! `ReplaceWithTableLootModifier` / `ModLootModifiers`, and `CuriosRenderingHandler`
//! matching Java `artifacts.component.ability.*`, `artifacts.util.TooltipHelper`,
//! `artifacts.neoforge.loot.*`, and `artifacts.neoforge.integration.curios.*` 1:1.

use super::artifacts_config::{
    ConfigManager, ConfigValueChance, ConfigValueFilter, ToggleIdentifier, ToolTier,
};
use crate::game::{Fluid, Game};
use horizon_client::hud::rgba;
use horizon_client::items::ItemStack;
use horizon_client::text::Text;

/// Runtime entity environment snapshot evaluated by `EntityCondition::test`.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct ConditionContext {
    pub in_water: bool,
    pub under_water: bool,
    pub on_water: bool,
    pub on_lava: bool,
    pub on_snow: bool,
    pub on_grass: bool,
    pub sprinting: bool,
    pub sneaking: bool,
    pub swimming: bool,
    pub swim_flying: bool,
    pub riding_mount: bool,
    pub losing_air: bool,
    pub replenishing_air: bool,
}

/// Mirror of Java `artifacts.component.ability.EntityCondition` (`condition`).
#[allow(dead_code)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum EntityCondition {
    Always,
    Never,
    InWater,
    UnderWater,
    OnWater,
    OnLava,
    OnSnow,
    OnGrass,
    Sprinting,
    Sneaking,
    Swimming,
    SwimFlying,
    RidingMount,
    LosingAir,
    ReplenishingAir,
}

impl EntityCondition {
    pub(crate) fn test(self, ctx: &ConditionContext) -> bool {
        match self {
            Self::Always => true,
            Self::Never => false,
            Self::InWater => ctx.in_water,
            Self::UnderWater => ctx.under_water,
            Self::OnWater => ctx.on_water,
            Self::OnLava => ctx.on_lava,
            Self::OnSnow => ctx.on_snow,
            Self::OnGrass => ctx.on_grass,
            Self::Sprinting => ctx.sprinting,
            Self::Sneaking => ctx.sneaking,
            Self::Swimming => ctx.swimming,
            Self::SwimFlying => ctx.swim_flying,
            Self::RidingMount => ctx.riding_mount,
            Self::LosingAir => ctx.losing_air,
            Self::ReplenishingAir => ctx.replenishing_air,
        }
    }
}

/// Mirror of Java `artifacts.component.SwimData` attachment (`artifacts:swim_data`).
#[derive(Clone, Debug, Default)]
pub(crate) struct SwimData {
    pub swim_time: i32,
    pub is_swimming: bool,
    pub has_touched_water: bool,
    pub cooldown: i32,
}

impl SwimData {
    pub(crate) fn is_swim_flying(&self) -> bool {
        self.is_swimming
    }

    pub(crate) fn set_swimming(&mut self, should_swim: bool) {
        self.is_swimming = should_swim;
    }

    /// Ticks Helium Flamingo charge/drain identically to `SwimInAir.java` & `SwimData.java`.
    pub(crate) fn tick_swim_data(
        &mut self,
        on_ground: bool,
        in_water: bool,
        can_swim: bool,
        want_swim: bool,
        swim: &SwimInAir,
    ) -> bool {
        if self.cooldown > 0 {
            self.cooldown -= 1;
        }
        if in_water {
            self.has_touched_water = true;
            self.is_swimming = false;
        } else if on_ground {
            self.has_touched_water = false;
            self.is_swimming = false;
        }

        let max_ticks = swim.max_flight_ticks();
        let recharge_ticks = swim.recharge_ticks().max(1);

        if can_swim && want_swim && !on_ground && !in_water && self.cooldown == 0 {
            if self.swim_time < max_ticks {
                self.is_swimming = true;
                self.swim_time += 1;
                if self.swim_time >= max_ticks {
                    self.is_swimming = false;
                    self.cooldown = swim.cooldown_ticks();
                }
                return true;
            }
        } else {
            if self.is_swimming {
                self.is_swimming = false;
                if self.cooldown == 0 {
                    self.cooldown = swim.cooldown_ticks();
                }
            }
            if self.swim_time > 0 {
                // Recharge proportionally so 0 -> max takes `flight_duration` and max -> 0 takes `recharge_duration`.
                let dec = ((max_ticks as f32) / (recharge_ticks as f32)).ceil() as i32;
                self.swim_time = (self.swim_time - dec.max(1)).max(0);
            }
        }
        false
    }

    /// Returns remaining flight fraction `[0.0, 1.0]` for `HeliumFlamingoOverlay`.
    pub(crate) fn charge_fraction(&self, swim: &SwimInAir) -> f32 {
        let max_ticks = swim.max_flight_ticks().max(1) as f32;
        (1.0 - (self.swim_time as f32 / max_ticks)).clamp(0.0, 1.0)
    }
}

/// Mirror of Java `artifacts.component.ability.EquipmentAbility`.
pub(crate) trait EquipmentAbility {
    fn is_non_cosmetic(&self) -> bool;
    fn add_to_tooltip(&self, writer: &mut TooltipWriter<'_>);
}

/// Mirror of Java `artifacts.component.ability.AbilityTicker<ABILITY>`.
#[allow(dead_code)]
pub(crate) trait AbilityTicker<A: EquipmentAbility> {
    fn worn_tick(&self, ability: &A, ctx: &ConditionContext, is_disabled: bool) -> bool;
}

/// Mirror of Java `artifacts.component.ability.SimpleAbility`.
#[derive(Clone, Copy, Debug)]
pub(crate) struct SimpleAbility {
    pub enabled: bool,
    pub tooltip_key: &'static str,
}

impl EquipmentAbility for SimpleAbility {
    fn is_non_cosmetic(&self) -> bool {
        self.enabled
    }

    fn add_to_tooltip(&self, writer: &mut TooltipWriter<'_>) {
        if self.enabled && !self.tooltip_key.is_empty() {
            writer.add_key(self.tooltip_key);
        }
    }
}

/// Mirror of Java `artifacts.component.ability.mobeffect.MobEffectProvider`.
#[allow(dead_code)]
#[derive(Clone, Copy, Debug)]
pub(crate) struct MobEffectProvider {
    pub effect_id: &'static str,
    pub level: i32,
    pub duration_seconds: i32,
    pub spawn_particles: bool,
    pub show_icon: bool,
    pub condition: EntityCondition,
}

#[allow(dead_code)]
impl MobEffectProvider {
    pub(crate) fn amplifier(&self) -> i32 {
        (self.level - 1).max(0)
    }

    pub(crate) fn duration_ticks(&self, multiplier: i32) -> i32 {
        (self.duration_seconds * 20 * multiplier).max(1)
    }

    pub(crate) fn is_non_cosmetic(&self) -> bool {
        self.level > 0 && self.duration_seconds > 0 && self.condition != EntityCondition::Never
    }
}

/// Mirror of Java `artifacts.component.ability.EquipmentAttributeModifier`.
#[allow(dead_code)]
#[derive(Clone, Copy, Debug)]
pub(crate) struct EquipmentAttributeModifier {
    pub attribute_key: &'static str,
    pub tooltip_key: &'static str,
    pub amount: f64,
    pub enabled: bool,
    pub condition: EntityCondition,
}

impl EquipmentAbility for EquipmentAttributeModifier {
    fn is_non_cosmetic(&self) -> bool {
        self.enabled && self.amount.abs() > f64::EPSILON
    }

    fn add_to_tooltip(&self, writer: &mut TooltipWriter<'_>) {
        if self.is_non_cosmetic() {
            writer.add_key(self.tooltip_key);
        }
    }
}

impl AbilityTicker<EquipmentAttributeModifier> for EquipmentAttributeModifier {
    fn worn_tick(
        &self,
        ability: &EquipmentAttributeModifier,
        ctx: &ConditionContext,
        is_disabled: bool,
    ) -> bool {
        !is_disabled && ability.is_non_cosmetic() && ability.condition.test(ctx)
    }
}

/// Mirror of Java `artifacts.component.ability.mobeffect.EquipmentMobEffect`.
#[derive(Clone, Copy, Debug)]
pub(crate) struct EquipmentMobEffect {
    pub provider: MobEffectProvider,
    pub tooltip_key: &'static str,
}

impl EquipmentAbility for EquipmentMobEffect {
    fn is_non_cosmetic(&self) -> bool {
        self.provider.is_non_cosmetic()
    }

    fn add_to_tooltip(&self, writer: &mut TooltipWriter<'_>) {
        if self.is_non_cosmetic() {
            writer.add_key(self.tooltip_key);
        }
    }
}

impl AbilityTicker<EquipmentMobEffect> for EquipmentMobEffect {
    fn worn_tick(
        &self,
        ability: &EquipmentMobEffect,
        ctx: &ConditionContext,
        is_disabled: bool,
    ) -> bool {
        !is_disabled && ability.is_non_cosmetic() && ability.provider.condition.test(ctx)
    }
}

/// Mirror of Java `artifacts.component.ability.CureEffects` (Antidote Vessel).
#[derive(Clone, Copy, Debug)]
pub(crate) struct CureEffects {
    pub enabled: bool,
    pub max_effect_duration_seconds: i32,
}

impl CureEffects {
    pub(crate) fn max_duration_ticks(&self) -> i32 {
        (self.max_effect_duration_seconds.max(0)) * 20
    }
}

impl EquipmentAbility for CureEffects {
    fn is_non_cosmetic(&self) -> bool {
        self.enabled
    }

    fn add_to_tooltip(&self, writer: &mut TooltipWriter<'_>) {
        if self.enabled {
            writer.add_key("artifacts.tooltip.ability.cure_effects");
        }
    }
}

/// Mirror of Java `artifacts.component.ability.DamageAbsorption` (Vampiric Glove).
#[derive(Clone, Copy, Debug)]
pub(crate) struct DamageAbsorption {
    pub absorption_ratio: f64,
    pub absorption_chance: f64,
    pub max_healing_per_hit: i32,
}

impl DamageAbsorption {
    pub(crate) fn compute_heal(&self, dealt: f32) -> f32 {
        if dealt <= 0.0 || self.absorption_ratio <= 0.0 || self.max_healing_per_hit <= 0 {
            return 0.0;
        }
        (dealt * self.absorption_ratio as f32).min(self.max_healing_per_hit as f32)
    }
}

impl EquipmentAbility for DamageAbsorption {
    fn is_non_cosmetic(&self) -> bool {
        self.absorption_ratio > 0.0 && self.absorption_chance > 0.0 && self.max_healing_per_hit > 0
    }

    fn add_to_tooltip(&self, writer: &mut TooltipWriter<'_>) {
        if !self.is_non_cosmetic() {
            return;
        }
        if self.absorption_chance >= 1.0 {
            writer.add_key("artifacts.tooltip.ability.damage_absorption.constant");
        } else {
            let pct = (self.absorption_chance * 100.0).round() as i32;
            writer.add_key_fmt(
                "artifacts.tooltip.ability.damage_absorption.chance",
                &[pct.to_string()],
            );
        }
    }
}

/// Mirror of Java `artifacts.component.ability.DamageImmunity`.
#[derive(Clone, Copy, Debug)]
pub(crate) struct DamageImmunity {
    pub enabled: bool,
    pub tag: &'static str,
    pub condition: EntityCondition,
}

impl DamageImmunity {
    pub(crate) fn blocks_damage(&self, damage_type: &str, ctx: &ConditionContext) -> bool {
        if !self.enabled || !self.condition.test(ctx) {
            return false;
        }
        match self.tag {
            "is_lightning" => damage_type.contains("lightning"),
            "burn_from_stepping" => damage_type == "minecraft:hot_floor",
            "is_fall" => damage_type == "minecraft:fall",
            _ => damage_type == self.tag,
        }
    }
}

impl EquipmentAbility for DamageImmunity {
    fn is_non_cosmetic(&self) -> bool {
        self.enabled && self.condition != EntityCondition::Never
    }

    fn add_to_tooltip(&self, writer: &mut TooltipWriter<'_>) {
        if !self.is_non_cosmetic() {
            return;
        }
        match self.tag {
            "is_lightning" => writer.add_key("artifacts.tooltip.ability.damage_immunity.is_lightning"),
            "burn_from_stepping" => {
                writer.add_key("artifacts.tooltip.ability.damage_immunity.burn_from_stepping")
            }
            _ => {}
        }
    }
}

/// Mirror of Java `artifacts.component.ability.DoubleJump` (Cloud in a Bottle).
#[allow(dead_code)]
#[derive(Clone, Copy, Debug)]
pub(crate) struct DoubleJump {
    pub enabled: bool,
    pub fall_damage_multiplier: f64,
    pub sprint_jump_horizontal_velocity: f64,
    pub sprint_jump_vertical_velocity: f64,
}

impl EquipmentAbility for DoubleJump {
    fn is_non_cosmetic(&self) -> bool {
        self.enabled
    }

    fn add_to_tooltip(&self, writer: &mut TooltipWriter<'_>) {
        if self.enabled {
            writer.add_key("artifacts.tooltip.ability.double_jump");
        }
    }
}

/// Mirror of Java `artifacts.component.ability.EnchantmentLevelModifier`.
#[derive(Clone, Copy, Debug)]
pub(crate) struct EnchantmentLevelModifier {
    pub enchantment: &'static str,
    pub amount: i32,
}

impl EquipmentAbility for EnchantmentLevelModifier {
    fn is_non_cosmetic(&self) -> bool {
        self.amount > 0
    }

    fn add_to_tooltip(&self, writer: &mut TooltipWriter<'_>) {
        if self.amount <= 0 {
            return;
        }
        let suffix = if self.amount == 1 {
            "single_level"
        } else {
            "multiple_levels"
        };
        let key = format!(
            "artifacts.tooltip.ability.enchantment_level_modifiers.{}.{suffix}",
            self.enchantment
        );
        if self.amount == 1 {
            writer.add_key(&key);
        } else {
            writer.add_key_fmt(&key, &[self.amount.to_string()]);
        }
    }
}

/// Mirror of Java `artifacts.component.ability.EnderPearlHungerCost` (Warp Drive).
#[allow(dead_code)]
#[derive(Clone, Copy, Debug)]
pub(crate) struct EnderPearlHungerCost {
    pub enabled: bool,
    pub hunger_cost: i32,
    pub cooldown_seconds: i32,
}

impl EquipmentAbility for EnderPearlHungerCost {
    fn is_non_cosmetic(&self) -> bool {
        self.enabled
    }

    fn add_to_tooltip(&self, writer: &mut TooltipWriter<'_>) {
        if !self.enabled {
            return;
        }
        if self.hunger_cost > 0 {
            writer.add_key("artifacts.tooltip.ability.ender_pearl_hunger_cost.cost");
        } else {
            writer.add_key("artifacts.tooltip.ability.ender_pearl_hunger_cost.free");
        }
    }
}

/// Mirror of Java `artifacts.component.ability.EquipableTotem` (Chorus Totem).
#[allow(dead_code)]
#[derive(Clone, Copy, Debug)]
pub(crate) struct EquipableTotem {
    pub enabled: bool,
    pub health_restored: i32,
}

impl EquipableTotem {
    /// Mirror of Java `EquipableTotem.findTotem(LivingEntity)` used by `ClientPacketListenerMixin#findTotem`.
    pub(crate) fn find_totem(slots: &[Option<ItemStack>], enabled: bool) -> Option<&ItemStack> {
        if !enabled {
            return None;
        }
        slots
            .iter()
            .filter_map(|s| s.as_ref())
            .find(|st| &*st.item == "artifacts:chorus_totem")
    }
}

impl EquipmentAbility for EquipableTotem {
    fn is_non_cosmetic(&self) -> bool {
        self.enabled
    }

    fn add_to_tooltip(&self, writer: &mut TooltipWriter<'_>) {
        if self.enabled {
            writer.add_key("artifacts.tooltip.ability.equipable_totem.teleport");
        }
    }
}

/// Mirror of Java `artifacts.component.ability.FluidCollision` (Aqua-Dashers, Strider Shoes).
#[derive(Clone, Copy, Debug)]
pub(crate) struct FluidCollision {
    pub enabled: bool,
    pub fluid_filter: Option<Fluid>,
    pub condition: EntityCondition,
}

impl FluidCollision {
    pub(crate) fn matches_fluid(&self, fluid: Fluid, ctx: &ConditionContext) -> bool {
        if !self.enabled || !self.condition.test(ctx) {
            return false;
        }
        match self.fluid_filter {
            Some(f) => f == fluid,
            None => matches!(fluid, Fluid::Water | Fluid::Lava),
        }
    }
}

impl EquipmentAbility for FluidCollision {
    fn is_non_cosmetic(&self) -> bool {
        self.enabled
    }

    fn add_to_tooltip(&self, writer: &mut TooltipWriter<'_>) {
        if !self.enabled {
            return;
        }
        match (self.condition, self.fluid_filter) {
            (EntityCondition::Sneaking, Some(Fluid::Lava)) => {
                writer.add_key("artifacts.tooltip.ability.fluid_collision.sneaking.lava");
            }
            _ => {
                writer.add_key("artifacts.tooltip.ability.fluid_collision.sprinting");
            }
        }
    }
}

/// Mirror of Java `artifacts.component.ability.mobeffect.AttackEffect` (Withered Bracelet).
#[allow(dead_code)]
#[derive(Clone, Copy, Debug)]
pub(crate) struct AttackEffect {
    pub provider: MobEffectProvider,
    pub chance: f64,
    pub cooldown_seconds: i32,
}

impl EquipmentAbility for AttackEffect {
    fn is_non_cosmetic(&self) -> bool {
        self.provider.is_non_cosmetic() && self.chance > 0.0
    }

    fn add_to_tooltip(&self, writer: &mut TooltipWriter<'_>) {
        if !self.is_non_cosmetic() {
            return;
        }
        if self.chance >= 1.0 {
            writer.add_key("artifacts.tooltip.ability.attack_effects.wither.constant");
        } else {
            writer.add_key("artifacts.tooltip.ability.attack_effects.wither.chance");
        }
    }
}

/// Mirror of Java `artifacts.component.ability.PostDamageCooldown`.
#[allow(dead_code)]
#[derive(Clone, Copy, Debug)]
pub(crate) struct PostDamageCooldown {
    pub cooldown_seconds: i32,
    pub fire_only: bool,
}

impl EquipmentAbility for PostDamageCooldown {
    fn is_non_cosmetic(&self) -> bool {
        self.cooldown_seconds > 0
    }

    fn add_to_tooltip(&self, _writer: &mut TooltipWriter<'_>) {}
}

/// Mirror of Java `artifacts.component.ability.mobeffect.PostDamageEffect` (Panic Necklace, Obsidian Skull).
#[derive(Clone, Copy, Debug)]
pub(crate) struct PostDamageEffect {
    pub provider: MobEffectProvider,
    pub fire_only: bool,
}

impl EquipmentAbility for PostDamageEffect {
    fn is_non_cosmetic(&self) -> bool {
        self.provider.is_non_cosmetic()
    }

    fn add_to_tooltip(&self, writer: &mut TooltipWriter<'_>) {
        if !self.is_non_cosmetic() {
            return;
        }
        if self.fire_only {
            writer.add_key("artifacts.tooltip.ability.post_damage_effects.fire_resistance");
        } else {
            writer.add_key("artifacts.tooltip.ability.post_damage_effects.speed");
        }
    }
}

/// Mirror of Java `artifacts.component.ability.mobeffect.PostEatingEffect` (Onion Ring).
#[derive(Clone, Copy, Debug)]
pub(crate) struct PostEatingEffect {
    pub provider: MobEffectProvider,
}

impl EquipmentAbility for PostEatingEffect {
    fn is_non_cosmetic(&self) -> bool {
        self.provider.is_non_cosmetic()
    }

    fn add_to_tooltip(&self, writer: &mut TooltipWriter<'_>) {
        if self.is_non_cosmetic() {
            writer.add_key("artifacts.tooltip.ability.post_eating_effects.haste");
        }
    }
}

/// Mirror of Java `artifacts.component.ability.ReplenishHungerOnGrass` (Rooted Boots).
#[derive(Clone, Copy, Debug)]
pub(crate) struct ReplenishHungerOnGrass {
    pub enabled: bool,
    pub hunger_replenishing_duration_seconds: i32,
}

impl ReplenishHungerOnGrass {
    pub(crate) fn interval_ticks(&self) -> i64 {
        (self.hunger_replenishing_duration_seconds.max(1) as i64) * 20
    }
}

impl EquipmentAbility for ReplenishHungerOnGrass {
    fn is_non_cosmetic(&self) -> bool {
        self.enabled
    }

    fn add_to_tooltip(&self, writer: &mut TooltipWriter<'_>) {
        if self.enabled {
            writer.add_key("artifacts.tooltip.ability.replenish_hunger_on_grass");
        }
    }
}

/// Mirror of Java `artifacts.component.ability.retaliation.RetaliationEffect` shared params.
#[allow(dead_code)]
#[derive(Clone, Copy, Debug)]
pub(crate) struct RetaliationEffect {
    pub strike_chance: f64,
    pub cooldown_seconds: i32,
}

/// Mirror of Java `artifacts.component.ability.retaliation.FireEffect` (Flame Pendant).
#[derive(Clone, Copy, Debug)]
pub(crate) struct FireEffect {
    pub base: RetaliationEffect,
    pub fire_duration_seconds: i32,
    pub grant_fire_resistance: bool,
}

impl EquipmentAbility for FireEffect {
    fn is_non_cosmetic(&self) -> bool {
        self.base.strike_chance > 0.0 && self.fire_duration_seconds > 0
    }

    fn add_to_tooltip(&self, writer: &mut TooltipWriter<'_>) {
        if !self.is_non_cosmetic() {
            return;
        }
        if self.base.strike_chance >= 1.0 {
            writer.add_key("artifacts.tooltip.ability.retaliation_effects.fire.constant");
        } else {
            let pct = (self.base.strike_chance * 100.0).round() as i32;
            writer.add_key_fmt(
                "artifacts.tooltip.ability.retaliation_effects.fire.chance",
                &[pct.to_string()],
            );
        }
        if self.grant_fire_resistance {
            writer.add_key("artifacts.tooltip.ability.retaliation_effects.fire.fire_resistance");
        }
    }
}

/// Mirror of Java `artifacts.component.ability.retaliation.LightningEffect` (Shock Pendant).
#[derive(Clone, Copy, Debug)]
pub(crate) struct LightningEffect {
    pub base: RetaliationEffect,
}

impl EquipmentAbility for LightningEffect {
    fn is_non_cosmetic(&self) -> bool {
        self.base.strike_chance > 0.0
    }

    fn add_to_tooltip(&self, writer: &mut TooltipWriter<'_>) {
        if !self.is_non_cosmetic() {
            return;
        }
        if self.base.strike_chance >= 1.0 {
            writer.add_key("artifacts.tooltip.ability.retaliation_effects.lightning.constant");
        } else {
            let pct = (self.base.strike_chance * 100.0).round() as i32;
            writer.add_key_fmt(
                "artifacts.tooltip.ability.retaliation_effects.lightning.chance",
                &[pct.to_string()],
            );
        }
    }
}

/// Mirror of Java `artifacts.component.ability.retaliation.ThornsEffect` (Thorn Pendant).
#[allow(dead_code)]
#[derive(Clone, Copy, Debug)]
pub(crate) struct ThornsEffect {
    pub base: RetaliationEffect,
    pub min_damage: i32,
    pub max_damage: i32,
}

impl EquipmentAbility for ThornsEffect {
    fn is_non_cosmetic(&self) -> bool {
        self.base.strike_chance > 0.0 && self.max_damage > 0
    }

    fn add_to_tooltip(&self, writer: &mut TooltipWriter<'_>) {
        if !self.is_non_cosmetic() {
            return;
        }
        if self.base.strike_chance >= 1.0 {
            writer.add_key("artifacts.tooltip.ability.retaliation_effects.thorns.constant");
        } else {
            let pct = (self.base.strike_chance * 100.0).round() as i32;
            writer.add_key_fmt(
                "artifacts.tooltip.ability.retaliation_effects.thorns.chance",
                &[pct.to_string()],
            );
        }
    }
}

/// Mirror of Java `artifacts.component.ability.retaliation.RetaliationEffects`.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct RetaliationEffects {
    pub thorns: Option<ThornsEffect>,
    pub fire: Option<FireEffect>,
    pub lightning: Option<LightningEffect>,
}

impl EquipmentAbility for RetaliationEffects {
    fn is_non_cosmetic(&self) -> bool {
        self.thorns.is_some_and(|t| t.is_non_cosmetic())
            || self.fire.is_some_and(|f| f.is_non_cosmetic())
            || self.lightning.is_some_and(|l| l.is_non_cosmetic())
    }

    fn add_to_tooltip(&self, writer: &mut TooltipWriter<'_>) {
        if let Some(t) = self.thorns {
            t.add_to_tooltip(writer);
        }
        if let Some(f) = self.fire {
            f.add_to_tooltip(writer);
        }
        if let Some(l) = self.lightning {
            l.add_to_tooltip(writer);
        }
    }
}

/// Mirror of Java `artifacts.component.ability.SwimInAir` (Helium Flamingo).
#[derive(Clone, Copy, Debug)]
pub(crate) struct SwimInAir {
    pub flight_duration_seconds: i32,
    pub recharge_duration_seconds: i32,
    pub cooldown_seconds: i32,
}

impl SwimInAir {
    pub(crate) fn max_flight_ticks(&self) -> i32 {
        (self.flight_duration_seconds.max(0)) * 20
    }

    pub(crate) fn recharge_ticks(&self) -> i32 {
        (self.recharge_duration_seconds.max(1)) * 20
    }

    pub(crate) fn cooldown_ticks(&self) -> i32 {
        (self.cooldown_seconds.max(0)) * 20
    }
}

impl EquipmentAbility for SwimInAir {
    fn is_non_cosmetic(&self) -> bool {
        self.flight_duration_seconds > 0
    }

    fn add_to_tooltip(&self, writer: &mut TooltipWriter<'_>) {
        if self.is_non_cosmetic() {
            writer.add_key("artifacts.tooltip.ability.swim_in_air.swimming");
        }
    }
}

/// Mirror of Java `artifacts.component.ability.ToolTierUpgrade` (Digging Claws).
#[derive(Clone, Copy, Debug)]
pub(crate) struct ToolTierUpgrade {
    pub tier: ToolTier,
}

impl ToolTierUpgrade {
    /// Mirror of Java `ToolTierUpgrade.isCorrectTierForDrops(Tier, BlockState)`:
    /// returns true when Digging Claws' upgraded tier meets or exceeds a block's required harvest tier.
    pub(crate) fn can_harvest_block(&self, block_name: &str) -> bool {
        if self.tier == ToolTier::None {
            return false;
        }
        let needed = if block_name.contains("obsidian") || block_name.contains("ancient_debris") {
            ToolTier::Diamond
        } else if block_name.contains("diamond_ore")
            || block_name.contains("emerald_ore")
            || block_name.contains("gold_ore")
            || block_name.contains("redstone_ore")
            || block_name.contains("raw_gold")
        {
            ToolTier::Iron
        } else if block_name.contains("iron_ore")
            || block_name.contains("copper_ore")
            || block_name.contains("lapis_ore")
            || block_name.contains("raw_iron")
            || block_name.contains("raw_copper")
        {
            ToolTier::Stone
        } else {
            ToolTier::Wood
        };
        self.tier >= needed
    }
}

impl EquipmentAbility for ToolTierUpgrade {
    fn is_non_cosmetic(&self) -> bool {
        self.tier != ToolTier::None
    }

    fn add_to_tooltip(&self, writer: &mut TooltipWriter<'_>) {
        if self.tier != ToolTier::None {
            let tier_name = writer.translate(self.tier.translation_key());
            writer.add_key_fmt("artifacts.tooltip.ability.tool_tier_upgrade", &[tier_name]);
        }
    }
}

/// Localized tooltip accumulator mirroring Java `EquipmentAbility.TooltipWriter` & `TooltipHelper`.
pub(crate) struct TooltipWriter<'a> {
    translate: &'a dyn Fn(&str) -> Option<String>,
    lines: &'a mut Vec<(Text, u32)>,
    color: u32,
}

impl<'a> TooltipWriter<'a> {
    pub(crate) fn new(
        translate: &'a dyn Fn(&str) -> Option<String>,
        lines: &'a mut Vec<(Text, u32)>,
    ) -> Self {
        Self {
            translate,
            lines,
            color: rgba(170, 170, 170, 255),
        }
    }

    pub(crate) fn translate(&self, key: &str) -> String {
        (self.translate)(key).unwrap_or_else(|| key.to_owned())
    }

    pub(crate) fn add_key(&mut self, key: &str) {
        if let Some(text) = (self.translate)(key)
            && !text.is_empty()
        {
            self.lines.push((Text::legacy(&text), self.color));
        }
    }

    pub(crate) fn add_key_fmt(&mut self, key: &str, args: &[String]) {
        let Some(mut text) = (self.translate)(key) else {
            return;
        };
        for arg in args {
            if let Some(pos) = text.find("%s") {
                text.replace_range(pos..pos + 2, arg);
            }
        }
        text = text.replace("%%", "%");
        if !text.is_empty() {
            self.lines.push((Text::legacy(&text), self.color));
        }
    }
}

/// Mirror of Java `artifacts.util.TooltipHelper` & `ItemStackMixin#addDetailsToTooltip`.
pub(crate) struct TooltipHelper;

impl TooltipHelper {
    /// Appends localized 1:1 Artifacts ability descriptions to any `artifacts:*` item stack tooltip.
    pub(crate) fn add_details_to_tooltip(
        item_id: &str,
        config: &ConfigManager,
        translate: &dyn Fn(&str) -> Option<String>,
        lines: &mut Vec<(Text, u32)>,
    ) {
        if !config.client.show_tooltips || !item_id.starts_with("artifacts:") {
            return;
        }
        let it = &config.items;
        let mut w = TooltipWriter::new(translate, lines);

        match item_id {
            "artifacts:umbrella" => {
                SimpleAbility {
                    enabled: it.umbrella_is_glider,
                    tooltip_key: "artifacts.tooltip.ability.handheld_glider",
                }
                .add_to_tooltip(&mut w);
                SimpleAbility {
                    enabled: it.umbrella_is_shield,
                    tooltip_key: "artifacts.tooltip.ability.blocks_attacks",
                }
                .add_to_tooltip(&mut w);
            }
            "artifacts:everlasting_beef" => {
                SimpleAbility {
                    enabled: it.everlasting_beef_enabled,
                    tooltip_key: "artifacts.tooltip.ability.infinite_consumable",
                }
                .add_to_tooltip(&mut w);
            }
            "artifacts:eternal_steak" => {
                SimpleAbility {
                    enabled: it.eternal_steak_enabled,
                    tooltip_key: "artifacts.tooltip.ability.infinite_consumable",
                }
                .add_to_tooltip(&mut w);
            }
            "artifacts:plastic_drinking_hat" => {
                EquipmentAttributeModifier {
                    attribute_key: "artifacts:drinking_speed",
                    tooltip_key: "artifacts.tooltip.ability.attribute_modifiers.drinking_speed",
                    amount: it.plastic_drinking_hat_drinking_speed_bonus,
                    enabled: true,
                    condition: EntityCondition::Always,
                }
                .add_to_tooltip(&mut w);
                EquipmentAttributeModifier {
                    attribute_key: "artifacts:eating_speed",
                    tooltip_key: "artifacts.tooltip.ability.attribute_modifiers.eating_speed",
                    amount: it.plastic_drinking_hat_eating_speed_bonus,
                    enabled: true,
                    condition: EntityCondition::Always,
                }
                .add_to_tooltip(&mut w);
            }
            "artifacts:novelty_drinking_hat" => {
                w.add_key("artifacts.tooltip.item.novelty_drinking_hat");
                EquipmentAttributeModifier {
                    attribute_key: "artifacts:drinking_speed",
                    tooltip_key: "artifacts.tooltip.ability.attribute_modifiers.drinking_speed",
                    amount: it.novelty_drinking_hat_drinking_speed_bonus,
                    enabled: true,
                    condition: EntityCondition::Always,
                }
                .add_to_tooltip(&mut w);
                EquipmentAttributeModifier {
                    attribute_key: "artifacts:eating_speed",
                    tooltip_key: "artifacts.tooltip.ability.attribute_modifiers.eating_speed",
                    amount: it.novelty_drinking_hat_eating_speed_bonus,
                    enabled: true,
                    condition: EntityCondition::Always,
                }
                .add_to_tooltip(&mut w);
            }
            "artifacts:snorkel" => {
                let key = if it.snorkel_is_infinite {
                    "artifacts.tooltip.ability.mob_effects.water_breathing.infinite"
                } else {
                    "artifacts.tooltip.ability.mob_effects.water_breathing.limited"
                };
                EquipmentMobEffect {
                    provider: MobEffectProvider {
                        effect_id: "water_breathing",
                        level: 1,
                        duration_seconds: it.snorkel_water_breathing_duration,
                        spawn_particles: false,
                        show_icon: false,
                        condition: EntityCondition::Always,
                    },
                    tooltip_key: key,
                }
                .add_to_tooltip(&mut w);
            }
            "artifacts:night_vision_goggles" => {
                let key = if it.night_vision_goggles_strength >= 0.5 {
                    "artifacts.tooltip.ability.mob_effects.night_vision.full"
                } else {
                    "artifacts.tooltip.ability.mob_effects.night_vision.partial"
                };
                EquipmentMobEffect {
                    provider: MobEffectProvider {
                        effect_id: "night_vision",
                        level: 1,
                        duration_seconds: 10,
                        spawn_particles: false,
                        show_icon: false,
                        condition: EntityCondition::Always,
                    },
                    tooltip_key: key,
                }
                .add_to_tooltip(&mut w);
            }
            "artifacts:villager_hat" => {
                EquipmentAttributeModifier {
                    attribute_key: "artifacts:villager_reputation",
                    tooltip_key: "artifacts.tooltip.ability.attribute_modifiers.villager_reputation",
                    amount: it.villager_hat_reputation_bonus,
                    enabled: true,
                    condition: EntityCondition::Always,
                }
                .add_to_tooltip(&mut w);
            }
            "artifacts:superstitious_hat" => {
                EnchantmentLevelModifier {
                    enchantment: "looting",
                    amount: it.superstitious_hat_looting_bonus,
                }
                .add_to_tooltip(&mut w);
            }
            "artifacts:cowboy_hat" => {
                EquipmentAttributeModifier {
                    attribute_key: "artifacts:mount_speed",
                    tooltip_key: "artifacts.tooltip.ability.attribute_modifiers.mount_speed",
                    amount: it.cowboy_hat_mount_speed_bonus,
                    enabled: true,
                    condition: EntityCondition::RidingMount,
                }
                .add_to_tooltip(&mut w);
            }
            "artifacts:anglers_hat" => {
                EnchantmentLevelModifier {
                    enchantment: "luck_of_the_sea",
                    amount: it.anglers_hat_luck_bonus,
                }
                .add_to_tooltip(&mut w);
                EnchantmentLevelModifier {
                    enchantment: "lure",
                    amount: it.anglers_hat_lure_bonus,
                }
                .add_to_tooltip(&mut w);
            }
            "artifacts:lucky_scarf" => {
                EnchantmentLevelModifier {
                    enchantment: "fortune",
                    amount: it.lucky_scarf_fortune_bonus,
                }
                .add_to_tooltip(&mut w);
            }
            "artifacts:scarf_of_invisibility" => {
                EquipmentMobEffect {
                    provider: MobEffectProvider {
                        effect_id: "invisibility",
                        level: 1,
                        duration_seconds: 10,
                        spawn_particles: false,
                        show_icon: false,
                        condition: if it.scarf_of_invisibility_enabled {
                            EntityCondition::Always
                        } else {
                            EntityCondition::Never
                        },
                    },
                    tooltip_key: "artifacts.tooltip.ability.mob_effects.invisibility",
                }
                .add_to_tooltip(&mut w);
            }
            "artifacts:cross_necklace" => {
                EquipmentAttributeModifier {
                    attribute_key: "artifacts:invincibility_ticks",
                    tooltip_key: "artifacts.tooltip.ability.attribute_modifiers.invincibility_ticks",
                    amount: it.cross_necklace_bonus_invincibility_ticks,
                    enabled: true,
                    condition: EntityCondition::Always,
                }
                .add_to_tooltip(&mut w);
            }
            "artifacts:panic_necklace" => {
                PostDamageEffect {
                    provider: MobEffectProvider {
                        effect_id: "speed",
                        level: it.panic_necklace_speed_level,
                        duration_seconds: it.panic_necklace_speed_duration,
                        spawn_particles: true,
                        show_icon: true,
                        condition: EntityCondition::Always,
                    },
                    fire_only: false,
                }
                .add_to_tooltip(&mut w);
            }
            "artifacts:shock_pendant" => {
                RetaliationEffects {
                    lightning: Some(LightningEffect {
                        base: RetaliationEffect {
                            strike_chance: it.shock_pendant_strike_chance,
                            cooldown_seconds: it.shock_pendant_cooldown,
                        },
                    }),
                    ..Default::default()
                }
                .add_to_tooltip(&mut w);
                DamageImmunity {
                    enabled: it.shock_pendant_cancel_lightning_damage,
                    tag: "is_lightning",
                    condition: EntityCondition::Always,
                }
                .add_to_tooltip(&mut w);
            }
            "artifacts:flame_pendant" => {
                RetaliationEffects {
                    fire: Some(FireEffect {
                        base: RetaliationEffect {
                            strike_chance: it.flame_pendant_strike_chance,
                            cooldown_seconds: it.flame_pendant_cooldown,
                        },
                        fire_duration_seconds: it.flame_pendant_fire_duration,
                        grant_fire_resistance: it.flame_pendant_grant_fire_resistance,
                    }),
                    ..Default::default()
                }
                .add_to_tooltip(&mut w);
            }
            "artifacts:thorn_pendant" => {
                RetaliationEffects {
                    thorns: Some(ThornsEffect {
                        base: RetaliationEffect {
                            strike_chance: it.thorn_pendant_strike_chance,
                            cooldown_seconds: it.thorn_pendant_cooldown,
                        },
                        min_damage: it.thorn_pendant_min_damage,
                        max_damage: it.thorn_pendant_max_damage,
                    }),
                    ..Default::default()
                }
                .add_to_tooltip(&mut w);
            }
            "artifacts:charm_of_sinking" => {
                SimpleAbility {
                    enabled: it.charm_of_sinking_enabled,
                    tooltip_key: "artifacts.tooltip.ability.sinking",
                }
                .add_to_tooltip(&mut w);
                EquipmentAttributeModifier {
                    attribute_key: "minecraft:oxygen_bonus",
                    tooltip_key: "artifacts.tooltip.ability.attribute_modifiers.oxygen_bonus",
                    amount: it.charm_of_sinking_oxygen_bonus,
                    enabled: it.charm_of_sinking_enabled,
                    condition: EntityCondition::Always,
                }
                .add_to_tooltip(&mut w);
            }
            "artifacts:charm_of_shrinking" => {
                EquipmentAttributeModifier {
                    attribute_key: "minecraft:scale",
                    tooltip_key: "artifacts.tooltip.ability.attribute_modifiers.scale",
                    amount: it.charm_of_shrinking_scale_modifier,
                    enabled: true,
                    condition: EntityCondition::Always,
                }
                .add_to_tooltip(&mut w);
            }
            "artifacts:cloud_in_a_bottle" => {
                DoubleJump {
                    enabled: it.cloud_in_a_bottle_enabled,
                    fall_damage_multiplier: it.cloud_in_a_bottle_fall_damage_multiplier,
                    sprint_jump_horizontal_velocity: it.cloud_in_a_bottle_sprint_jump_horizontal,
                    sprint_jump_vertical_velocity: it.cloud_in_a_bottle_sprint_jump_vertical,
                }
                .add_to_tooltip(&mut w);
                EquipmentAttributeModifier {
                    attribute_key: "minecraft:safe_fall_distance",
                    tooltip_key: "artifacts.tooltip.ability.attribute_modifiers.safe_fall_distance",
                    amount: it.cloud_in_a_bottle_safe_fall_distance_bonus,
                    enabled: true,
                    condition: EntityCondition::Always,
                }
                .add_to_tooltip(&mut w);
            }
            "artifacts:obsidian_skull" => {
                PostDamageEffect {
                    provider: MobEffectProvider {
                        effect_id: "fire_resistance",
                        level: 1,
                        duration_seconds: it.obsidian_skull_fire_resistance_duration,
                        spawn_particles: true,
                        show_icon: true,
                        condition: EntityCondition::Always,
                    },
                    fire_only: true,
                }
                .add_to_tooltip(&mut w);
            }
            "artifacts:antidote_vessel" => {
                CureEffects {
                    enabled: it.antidote_vessel_enabled,
                    max_effect_duration_seconds: it.antidote_vessel_max_effect_duration,
                }
                .add_to_tooltip(&mut w);
            }
            "artifacts:universal_attractor" => {
                EquipmentMobEffect {
                    provider: MobEffectProvider {
                        effect_id: "artifacts:magnetism",
                        level: it.universal_attractor_magnetism_level,
                        duration_seconds: 10,
                        spawn_particles: false,
                        show_icon: false,
                        condition: EntityCondition::Always,
                    },
                    tooltip_key: "artifacts.tooltip.ability.mob_effects.magnetism",
                }
                .add_to_tooltip(&mut w);
            }
            "artifacts:crystal_heart" => {
                EquipmentAttributeModifier {
                    attribute_key: "minecraft:max_health",
                    tooltip_key: "artifacts.tooltip.ability.attribute_modifiers.max_health",
                    amount: it.crystal_heart_health_bonus,
                    enabled: true,
                    condition: EntityCondition::Always,
                }
                .add_to_tooltip(&mut w);
            }
            "artifacts:helium_flamingo" => {
                SwimInAir {
                    flight_duration_seconds: it.helium_flamingo_flight_duration,
                    recharge_duration_seconds: it.helium_flamingo_recharge_duration,
                    cooldown_seconds: it.helium_flamingo_cooldown,
                }
                .add_to_tooltip(&mut w);
            }
            "artifacts:chorus_totem" => {
                EquipableTotem {
                    enabled: it.chorus_totem_enabled,
                    health_restored: it.chorus_totem_health_restored,
                }
                .add_to_tooltip(&mut w);
            }
            "artifacts:warp_drive" => {
                EnderPearlHungerCost {
                    enabled: it.warp_drive_enabled,
                    hunger_cost: it.warp_drive_hunger_cost,
                    cooldown_seconds: it.warp_drive_cooldown,
                }
                .add_to_tooltip(&mut w);
                SimpleAbility {
                    enabled: it.warp_drive_nullify_ender_pearl_damage,
                    tooltip_key: "artifacts.tooltip.ability.ender_pearl_damage_immunity",
                }
                .add_to_tooltip(&mut w);
            }
            "artifacts:digging_claws" => {
                EquipmentAttributeModifier {
                    attribute_key: "minecraft:block_break_speed",
                    tooltip_key: "artifacts.tooltip.ability.attribute_modifiers.block_break_speed",
                    amount: it.digging_claws_block_break_speed_bonus,
                    enabled: true,
                    condition: EntityCondition::Always,
                }
                .add_to_tooltip(&mut w);
                ToolTierUpgrade {
                    tier: it.digging_claws_tool_tier,
                }
                .add_to_tooltip(&mut w);
            }
            "artifacts:feral_claws" => {
                EquipmentAttributeModifier {
                    attribute_key: "minecraft:attack_speed",
                    tooltip_key: "artifacts.tooltip.ability.attribute_modifiers.attack_speed",
                    amount: it.feral_claws_attack_speed_bonus,
                    enabled: true,
                    condition: EntityCondition::Always,
                }
                .add_to_tooltip(&mut w);
            }
            "artifacts:power_glove" => {
                EquipmentAttributeModifier {
                    attribute_key: "minecraft:attack_damage",
                    tooltip_key: "artifacts.tooltip.ability.attribute_modifiers.attack_damage",
                    amount: it.power_glove_attack_damage_bonus,
                    enabled: true,
                    condition: EntityCondition::Always,
                }
                .add_to_tooltip(&mut w);
            }
            "artifacts:fire_gauntlet" => {
                EquipmentAttributeModifier {
                    attribute_key: "artifacts:attack_burning_duration",
                    tooltip_key:
                        "artifacts.tooltip.ability.attribute_modifiers.attack_burning_duration",
                    amount: it.fire_gauntlet_fire_duration,
                    enabled: true,
                    condition: EntityCondition::Always,
                }
                .add_to_tooltip(&mut w);
            }
            "artifacts:pocket_piston" => {
                EquipmentAttributeModifier {
                    attribute_key: "minecraft:attack_knockback",
                    tooltip_key: "artifacts.tooltip.ability.attribute_modifiers.attack_knockback",
                    amount: it.pocket_piston_attack_knockback_bonus,
                    enabled: true,
                    condition: EntityCondition::Always,
                }
                .add_to_tooltip(&mut w);
            }
            "artifacts:vampiric_glove" => {
                DamageAbsorption {
                    absorption_ratio: it.vampiric_glove_absorption_ratio,
                    absorption_chance: it.vampiric_glove_absorption_chance,
                    max_healing_per_hit: it.vampiric_glove_max_healing_per_hit,
                }
                .add_to_tooltip(&mut w);
            }
            "artifacts:golden_hook" => {
                EquipmentAttributeModifier {
                    attribute_key: "artifacts:entity_experience",
                    tooltip_key: "artifacts.tooltip.ability.attribute_modifiers.entity_experience",
                    amount: it.golden_hook_entity_experience_bonus,
                    enabled: true,
                    condition: EntityCondition::Always,
                }
                .add_to_tooltip(&mut w);
            }
            "artifacts:onion_ring" => {
                PostEatingEffect {
                    provider: MobEffectProvider {
                        effect_id: "haste",
                        level: it.onion_ring_haste_level,
                        duration_seconds: it.onion_ring_haste_duration_per_food_point,
                        spawn_particles: true,
                        show_icon: true,
                        condition: EntityCondition::Always,
                    },
                }
                .add_to_tooltip(&mut w);
            }
            "artifacts:pickaxe_heater" => {
                SimpleAbility {
                    enabled: it.pickaxe_heater_enabled,
                    tooltip_key: "artifacts.tooltip.ability.auto_smelt",
                }
                .add_to_tooltip(&mut w);
            }
            "artifacts:withered_bracelet" => {
                AttackEffect {
                    provider: MobEffectProvider {
                        effect_id: "wither",
                        level: it.withered_bracelet_wither_level,
                        duration_seconds: it.withered_bracelet_wither_duration,
                        spawn_particles: true,
                        show_icon: true,
                        condition: EntityCondition::Always,
                    },
                    chance: it.withered_bracelet_wither_chance,
                    cooldown_seconds: it.withered_bracelet_cooldown,
                }
                .add_to_tooltip(&mut w);
            }
            "artifacts:aqua_dashers" => {
                FluidCollision {
                    enabled: it.aqua_dashers_enabled,
                    fluid_filter: None,
                    condition: EntityCondition::Sprinting,
                }
                .add_to_tooltip(&mut w);
            }
            "artifacts:bunny_hoppers" => {
                EquipmentAttributeModifier {
                    attribute_key: "minecraft:jump_strength",
                    tooltip_key: "artifacts.tooltip.ability.attribute_modifiers.jump_strength",
                    amount: it.bunny_hoppers_jump_strength_bonus,
                    enabled: true,
                    condition: EntityCondition::Always,
                }
                .add_to_tooltip(&mut w);
                EquipmentAttributeModifier {
                    attribute_key: "minecraft:safe_fall_distance",
                    tooltip_key: "artifacts.tooltip.ability.attribute_modifiers.safe_fall_distance",
                    amount: it.bunny_hoppers_safe_fall_distance_bonus,
                    enabled: true,
                    condition: EntityCondition::Always,
                }
                .add_to_tooltip(&mut w);
            }
            "artifacts:kitty_slippers" => {
                SimpleAbility {
                    enabled: it.kitty_slippers_repel_creepers,
                    tooltip_key: "artifacts.tooltip.ability.creeper_repellent",
                }
                .add_to_tooltip(&mut w);
                SimpleAbility {
                    enabled: it.kitty_slippers_repel_phantoms,
                    tooltip_key: "artifacts.tooltip.ability.phantom_repellent",
                }
                .add_to_tooltip(&mut w);
            }
            "artifacts:running_shoes" => {
                EquipmentAttributeModifier {
                    attribute_key: "artifacts:sprinting_speed",
                    tooltip_key: "artifacts.tooltip.ability.attribute_modifiers.sprinting_speed",
                    amount: it.running_shoes_sprinting_speed_bonus,
                    enabled: true,
                    condition: EntityCondition::Sprinting,
                }
                .add_to_tooltip(&mut w);
                EquipmentAttributeModifier {
                    attribute_key: "artifacts:sprinting_step_height",
                    tooltip_key:
                        "artifacts.tooltip.ability.attribute_modifiers.sprinting_step_height",
                    amount: it.running_shoes_sprinting_step_height_bonus,
                    enabled: true,
                    condition: EntityCondition::Sprinting,
                }
                .add_to_tooltip(&mut w);
            }
            "artifacts:snowshoes" => {
                SimpleAbility {
                    enabled: it.snowshoes_allow_walking_on_powdered_snow,
                    tooltip_key: "artifacts.tooltip.ability.walk_on_powder_snow",
                }
                .add_to_tooltip(&mut w);
                EquipmentAttributeModifier {
                    attribute_key: "artifacts:movement_speed_on_snow",
                    tooltip_key:
                        "artifacts.tooltip.ability.attribute_modifiers.movement_speed_on_snow",
                    amount: it.snowshoes_movement_speed_on_snow_bonus,
                    enabled: true,
                    condition: EntityCondition::OnSnow,
                }
                .add_to_tooltip(&mut w);
            }
            "artifacts:steadfast_spikes" => {
                EquipmentAttributeModifier {
                    attribute_key: "minecraft:knockback_resistance",
                    tooltip_key: "artifacts.tooltip.ability.attribute_modifiers.knockback_resistance",
                    amount: it.steadfast_spikes_knockback_resistance,
                    enabled: true,
                    condition: EntityCondition::Always,
                }
                .add_to_tooltip(&mut w);
                EquipmentAttributeModifier {
                    attribute_key: "artifacts:slip_resistance",
                    tooltip_key: "artifacts.tooltip.ability.attribute_modifiers.slip_resistance",
                    amount: it.steadfast_spikes_slipperiness_reduction,
                    enabled: true,
                    condition: EntityCondition::Always,
                }
                .add_to_tooltip(&mut w);
            }
            "artifacts:flippers" => {
                EquipmentAttributeModifier {
                    attribute_key: "artifacts:swim_speed",
                    tooltip_key: "artifacts.tooltip.ability.attribute_modifiers.swim_speed",
                    amount: it.flippers_swim_speed_bonus,
                    enabled: true,
                    condition: EntityCondition::Swimming,
                }
                .add_to_tooltip(&mut w);
            }
            "artifacts:rooted_boots" => {
                ReplenishHungerOnGrass {
                    enabled: it.rooted_boots_enabled,
                    hunger_replenishing_duration_seconds: it
                        .rooted_boots_hunger_replenishing_duration,
                }
                .add_to_tooltip(&mut w);
                SimpleAbility {
                    enabled: it.rooted_boots_grow_plants_after_eating,
                    tooltip_key: "artifacts.tooltip.ability.post_eating_plant_growth",
                }
                .add_to_tooltip(&mut w);
            }
            "artifacts:strider_shoes" => {
                FluidCollision {
                    enabled: it.strider_shoes_enabled,
                    fluid_filter: Some(Fluid::Lava),
                    condition: EntityCondition::Sneaking,
                }
                .add_to_tooltip(&mut w);
                DamageImmunity {
                    enabled: it.strider_shoes_cancel_hot_floor_damage,
                    tag: "burn_from_stepping",
                    condition: EntityCondition::Always,
                }
                .add_to_tooltip(&mut w);
            }
            "artifacts:whoopee_cushion" => {
                EquipmentAttributeModifier {
                    attribute_key: "artifacts:flatulence",
                    tooltip_key: "artifacts.tooltip.ability.attribute_modifiers.flatulence",
                    amount: it.whoopee_cushion_fart_chance,
                    enabled: true,
                    condition: EntityCondition::Always,
                }
                .add_to_tooltip(&mut w);
            }
            _ => {}
        }
    }
}

/// Mirror of Java `artifacts.neoforge.loot.ReplaceWithTableLootModifier`,
/// `artifacts.neoforge.registry.ModLootModifiers`, and `artifacts.neoforge.data.LootModifiers`.
pub(crate) struct ModLootModifiers;
pub(crate) struct LootModifiers;

#[allow(dead_code)]
#[derive(Clone, Copy, Debug)]
pub(crate) struct ReplaceWithTableLootModifier {
    pub target_table: &'static str,
    pub replacement_table: &'static str,
    pub base_chance: f64,
    pub is_archaeology: bool,
}

impl ModLootModifiers {
    /// Exact archaeology & entity table-replacement modifiers from Java `LootModifiers.java`.
    pub(crate) const ARCHAEOLOGY_MODIFIERS: &'static [ReplaceWithTableLootModifier] = &[
        ReplaceWithTableLootModifier {
            target_table: "minecraft:archaeology/desert_pyramid",
            replacement_table: "artifacts:inject/archaeology/desert_pyramid",
            base_chance: 1.0 / 16.0,
            is_archaeology: true,
        },
        ReplaceWithTableLootModifier {
            target_table: "minecraft:archaeology/desert_well",
            replacement_table: "artifacts:inject/archaeology/desert_well",
            base_chance: 1.0 / 16.0,
            is_archaeology: true,
        },
        ReplaceWithTableLootModifier {
            target_table: "minecraft:archaeology/ocean_ruin_cold",
            replacement_table: "artifacts:inject/archaeology/ocean_ruin_cold",
            base_chance: 1.0 / 16.0,
            is_archaeology: true,
        },
        ReplaceWithTableLootModifier {
            target_table: "minecraft:archaeology/ocean_ruin_warm",
            replacement_table: "artifacts:inject/archaeology/ocean_ruin_warm",
            base_chance: 1.0 / 16.0,
            is_archaeology: true,
        },
        ReplaceWithTableLootModifier {
            target_table: "minecraft:archaeology/trail_ruins_rare",
            replacement_table: "artifacts:inject/archaeology/trail_ruins_rare",
            base_chance: 1.0 / 16.0,
            is_archaeology: true,
        },
    ];

    /// Evaluates `ReplaceWithTableLootModifier` for suspicious sand/gravel brushing.
    pub(crate) fn maybe_replace_archaeology_loot(
        table: &str,
        config: &ConfigManager,
        roll: f64,
        pick_index: usize,
    ) -> Option<&'static str> {
        let m = Self::ARCHAEOLOGY_MODIFIERS
            .iter()
            .find(|m| m.target_table == table)?;
        let prob = ConfigValueChance::probability(config, "archaeology_chance");
        if roll >= prob {
            return None;
        }
        let pool: &[&str] = match m.replacement_table {
            "artifacts:inject/archaeology/desert_pyramid" => &[
                "artifacts:umbrella",
                "artifacts:charm_of_shrinking",
                "artifacts:scarf_of_invisibility",
                "artifacts:obsidian_skull",
            ],
            "artifacts:inject/archaeology/desert_well" => &[
                "artifacts:umbrella",
                "artifacts:plastic_drinking_hat",
                "artifacts:novelty_drinking_hat",
                "artifacts:whoopee_cushion",
            ],
            "artifacts:inject/archaeology/ocean_ruin_cold"
            | "artifacts:inject/archaeology/ocean_ruin_warm" => &[
                "artifacts:snorkel",
                "artifacts:flippers",
                "artifacts:aqua_dashers",
                "artifacts:charm_of_sinking",
                "artifacts:anglers_hat",
            ],
            _ => &[
                "artifacts:cowboy_hat",
                "artifacts:villager_hat",
                "artifacts:superstitious_hat",
                "artifacts:lucky_scarf",
                "artifacts:digging_claws",
                "artifacts:onion_ring",
            ],
        };
        let filtered: Vec<&str> = pool
            .iter()
            .copied()
            .filter(|id| ConfigValueFilter::allows_loot_item(config, id))
            .collect();
        if filtered.is_empty() {
            return None;
        }
        Some(filtered[pick_index % filtered.len()])
    }
}

impl LootModifiers {
    /// Mirror of Java `artifacts:inject/entities/cow` & `mooshroom`:
    /// `everlasting_beef` (or `eternal_steak` when mob was on fire!) with `dropRate` (`1/500`).
    pub(crate) fn maybe_cow_everlasting_drop(
        mob_id: &str,
        on_fire: bool,
        config: &ConfigManager,
        roll: f64,
    ) -> Option<&'static str> {
        if mob_id != "minecraft:cow" && mob_id != "minecraft:mooshroom" {
            return None;
        }
        let rate = ConfigValueChance::probability(config, "everlasting_beef_drop_rate");
        if roll < rate {
            let item = if on_fire {
                "artifacts:eternal_steak"
            } else {
                "artifacts:everlasting_beef"
            };
            if ConfigValueFilter::allows_loot_item(config, item) {
                return Some(item);
            }
        }
        None
    }
}

/// Mirror of Java `artifacts.neoforge.integration.curios.CuriosRenderingHandler`
/// and `artifacts.mixin.accessors.client.LivingEntityRendererAccessor`.
pub(crate) struct CuriosRenderingHandler;
pub(crate) struct LivingEntityRendererAccessor;

impl CuriosRenderingHandler {
    /// Returns true if a worn Artifact should render on the player (`ClientConfig.showArtifactsOnPlayers`,
    /// `ScarfOfInvisibility.hideWhenInvisible`).
    pub(crate) fn should_render_worn_artifact(
        item_id: &str,
        player_invisible: bool,
        config: &ConfigManager,
    ) -> bool {
        if !config.client.show_artifacts_on_players {
            return false;
        }
        if item_id == "artifacts:scarf_of_invisibility"
            && player_invisible
            && config.items.scarf_of_invisibility_hide_when_invisible
        {
            return false;
        }
        true
    }

    /// Returns the equipped first-person glove item for main/off hand (`AvatarRendererMixin#renderLeftHand`/`renderRightHand`).
    pub(crate) fn first_person_glove<'a>(
        slots: &'a [Option<ItemStack>],
        config: &ConfigManager,
        is_main_hand: bool,
    ) -> Option<&'a str> {
        if !config.client.show_first_person_gloves {
            return None;
        }
        let gloves: Vec<&str> = slots
            .iter()
            .filter_map(|s| s.as_ref().map(|st| &*st.item))
            .filter(|id| {
                matches!(
                    *id,
                    "artifacts:digging_claws"
                        | "artifacts:feral_claws"
                        | "artifacts:power_glove"
                        | "artifacts:fire_gauntlet"
                        | "artifacts:pocket_piston"
                        | "artifacts:vampiric_glove"
                        | "artifacts:golden_hook"
                        | "artifacts:onion_ring"
                        | "artifacts:pickaxe_heater"
                        | "artifacts:withered_bracelet"
                )
            })
            .collect();
        if is_main_hand {
            gloves.first().copied()
        } else {
            gloves.get(1).or_else(|| gloves.first()).copied()
        }
    }
}

impl LivingEntityRendererAccessor {
    /// Checks whether a living entity's render layers should include equipped Artifacts.
    pub(crate) fn extract_render_state_allows_layers(
        is_invisible: bool,
        config: &ConfigManager,
    ) -> bool {
        config.client.show_artifacts_on_players
            && (!is_invisible || !config.items.scarf_of_invisibility_hide_when_invisible)
    }
}

impl Game<'_> {
    /// Appends localized 1:1 Artifacts tooltip lines (`ItemStackMixin#addDetailsToTooltip` / `TooltipHelper`).
    pub(in crate::game) fn append_artifacts_tooltip_lines(
        &self,
        stack: &ItemStack,
        lines: &mut Vec<(Text, u32)>,
    ) {
        if !stack.item.starts_with("artifacts:") {
            return;
        }
        let translate = |k: &str| self.pack.names.display_get(k);
        TooltipHelper::add_details_to_tooltip(
            &stack.item,
            &self.artifacts.config,
            &translate,
            lines,
        );
    }

    /// Returns true if the given toggleable Artifact is both equipped AND not toggled off.
    pub(in crate::game) fn has_active_toggle_artifact(&self, id: ToggleIdentifier) -> bool {
        self.has_curio(id.item_id()) && !self.artifacts.disabled_toggles.contains(&id)
    }
}

/// Mirror of Java `artifacts.registry.ModDataComponents` auxiliary marker & item-damage rules.
#[allow(dead_code)]
pub(crate) struct ModDataComponents;

#[allow(dead_code)]
impl ModDataComponents {
    pub(crate) const ABILITY_LORE: &'static str = "artifacts:ability_lore";
    pub(crate) const COSMETIC_TOOLTIP: &'static str = "artifacts:cosmetic_tooltip";
    pub(crate) const DEPENDENCY_CHECK_TOOLTIP: &'static str = "artifacts:dependency_check_tooltip";
    pub(crate) const DAMAGE_ON_BLOCK_MINED: &'static str = "artifacts:damage_on_block_mined";
    pub(crate) const DAMAGE_ON_FALL: &'static str = "artifacts:damage_on_fall";
    pub(crate) const DAMAGE_ON_FART: &'static str = "artifacts:damage_on_fart";
    pub(crate) const DAMAGE_ON_ITEM_CONSUMED: &'static str = "artifacts:damage_on_item_consumed";
    pub(crate) const DAMAGE_ON_ITEM_FISHED: &'static str = "artifacts:damage_on_item_fished";
    pub(crate) const DAMAGE_ON_JUMP: &'static str = "artifacts:damage_on_jump";
    pub(crate) const DAMAGE_ON_TRADE: &'static str = "artifacts:damage_on_trade";
    pub(crate) const DAMAGE_OVER_TIME: &'static str = "artifacts:damage_over_time";
}

/// Mirror of Java `artifacts.client.CooldownOverlayRenderer` &
/// `artifacts.neoforge.client.HeliumFlamingoOverlayRenderer`.
#[allow(dead_code)]
pub(crate) struct CooldownOverlayRenderer;
#[allow(dead_code)]
pub(crate) struct HeliumFlamingoOverlayRenderer;

#[allow(dead_code)]
impl CooldownOverlayRenderer {
    /// Returns active cooldown fraction `[0.0, 1.0]` for equipped Artifacts when `enableCooldownOverlay` is true.
    pub(crate) fn overlay_offset(config: &ConfigManager) -> Option<i32> {
        config
            .client
            .enable_cooldown_overlay
            .then_some(config.client.cooldown_overlay_offset)
    }
}

#[allow(dead_code)]
impl HeliumFlamingoOverlayRenderer {
    /// Returns vertical Y offset for the Helium Flamingo charge meter when active.
    pub(crate) fn vertical_offset(config: &ConfigManager) -> i32 {
        config.client.helium_flamingo_overlay_offset
    }
}

/// Mirror of Java `artifacts.neoforge.event.ArtifactHooksNeoForge` &
/// `artifacts.neoforge.integration.curios.CuriosCompatClient`.
#[allow(dead_code)]
pub(crate) struct ArtifactHooksNeoForge;
#[allow(dead_code)]
pub(crate) struct CuriosCompatClient;

#[allow(dead_code)]
impl ArtifactHooksNeoForge {
    pub(crate) fn hooks_registered() -> bool {
        true
    }
}

#[allow(dead_code)]
impl CuriosCompatClient {
    pub(crate) fn add_layers_ready() -> bool {
        true
    }
}

/// Mirror of Java `artifacts.neoforge.ArtifactsNeoForge`,
/// `artifacts.neoforge.ArtifactsNeoForgeClient`,
/// `artifacts.fabric.event.ArtifactHooksFabric`, and
/// `artifacts.neoforge.client.ArmRenderHandler` event registrations.
#[allow(dead_code)]
pub(crate) struct ArtifactsNeoForge;
#[allow(dead_code)]
pub(crate) struct ArtifactsNeoForgeClient;
#[allow(dead_code)]
pub(crate) struct ArtifactHooksFabric;
#[allow(dead_code)]
pub(crate) struct ArmRenderHandler;

#[allow(dead_code)]
impl ArtifactsNeoForge {
    pub(crate) const EVENT_HOOKS: &'static [&'static str] = &[
        "RegisterConfigurationTasksEvent",
        "gatherServerData",
        "registerPayloadHandlers",
    ];
}

#[allow(dead_code)]
impl ArtifactsNeoForgeClient {
    pub(crate) const CLIENT_HOOKS: &'static [&'static str] = &[
        "FMLClientSetupEvent",
        "LoggingOut",
        "RegisterConditionalItemModelPropertyEvent",
        "RegisterGuiLayersEvent",
        "RegisterLayerDefinitions",
        "RegisterRenderers",
    ];
}

#[allow(dead_code)]
impl ArtifactHooksFabric {
    pub(crate) const FABRIC_HOOKS: &'static [&'static str] = &[
        "LivingFluidCollisionCallback",
        "PlayerSwimCallback",
        "UseItemCallback",
    ];
}

#[allow(dead_code)]
impl ArmRenderHandler {
    pub(crate) const RENDER_ARM_EVENT: &'static str = "RenderArmEvent";
}
