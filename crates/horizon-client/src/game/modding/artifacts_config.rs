//! Artifacts mod configuration (`ClientConfig`, `GeneralConfig`, `ItemConfigs`, `ConfigManager`)
//! and custom-payload networking (`DoubleJumpPacket`, `PlaySoundAtPlayerPacket`,
//! `ToggleKeyPressedPacket`, `UpdateConfigValuePacket`, `UpdateSwimFlyingPacket`)
//! matching Java `artifacts.config.*` and `artifacts.network.*` 1:1.

use super::*;
use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use std::path::{Path, PathBuf};

/// Custom payload channels matching Java `artifacts.network.payload.*`.
pub(in crate::game) const ARTIFACTS_DOUBLE_JUMP_CHANNEL: &str = "artifacts:double_jump";
pub(in crate::game) const ARTIFACTS_PLAY_SOUND_CHANNEL: &str = "artifacts:play_sound_at_player";
pub(in crate::game) const ARTIFACTS_TOGGLE_KEY_CHANNEL: &str = "artifacts:toggle_key_pressed";
pub(in crate::game) const ARTIFACTS_UPDATE_CONFIG_CHANNEL: &str = "artifacts:update_config_value";
pub(in crate::game) const ARTIFACTS_UPDATE_SWIM_FLYING_CHANNEL: &str =
    "artifacts:update_swim_flying";

const MAX_ARTIFACTS_PAYLOAD_BYTES: usize = 64 * 1024;

/// Tool mining tier granted by `ToolTierUpgrade` (e.g. Digging Claws).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum ToolTier {
    None = 0,
    Wood = 1,
    #[default]
    Stone = 2,
    Iron = 3,
    Diamond = 4,
    Netherite = 5,
}

impl ToolTier {
    pub(crate) fn translation_key(self) -> &'static str {
        match self {
            Self::None => "artifacts.tooltip.tool_tier.none",
            Self::Wood => "artifacts.tooltip.tool_tier.wood",
            Self::Stone => "artifacts.tooltip.tool_tier.stone",
            Self::Iron => "artifacts.tooltip.tool_tier.iron",
            Self::Diamond => "artifacts.tooltip.tool_tier.diamond",
            Self::Netherite => "artifacts.tooltip.tool_tier.netherite",
        }
    }
}

/// Mirror of Java `artifacts.config.value.type.ValueType`.
#[allow(dead_code)]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) enum ValueType {
    Boolean,
    Int,
    NonNegativeInt,
    Double,
    NonNegativeDouble,
    Fraction,
    Duration,
    AttributeModifier,
    EnchantmentLevel,
    MobEffectLevel,
    ToolTier,
}

/// Mirror of Java `artifacts.config.value.ConfigValue<T>`.
#[allow(dead_code)]
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub(crate) struct ConfigValue<T> {
    pub key: String,
    pub value_type: ValueType,
    pub value: T,
    pub default_value: T,
    pub sync_to_clients: bool,
    pub requires_restart: bool,
}

#[allow(dead_code)]
impl<T: Clone> ConfigValue<T> {
    pub(crate) fn new(
        key: impl Into<String>,
        value_type: ValueType,
        default_value: T,
        sync_to_clients: bool,
    ) -> Self {
        Self {
            key: key.into(),
            value_type,
            value: default_value.clone(),
            default_value,
            sync_to_clients,
            requires_restart: false,
        }
    }

    pub(crate) fn get(&self) -> &T {
        &self.value
    }

    pub(crate) fn set(&mut self, value: T) {
        self.value = value;
    }

    pub(crate) fn reset(&mut self) {
        self.value = self.default_value.clone();
    }
}

/// Mirror of Java `artifacts.config.ClientConfig`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct ClientConfig {
    pub show_artifacts_on_players: bool,
    pub show_first_person_gloves: bool,
    pub show_tooltips: bool,
    pub use_modded_mimic_textures: bool,
    pub enable_cooldown_overlay: bool,
    pub cooldown_overlay_offset: i32,
    pub helium_flamingo_overlay_offset: i32,
}

impl Default for ClientConfig {
    fn default() -> Self {
        Self {
            show_artifacts_on_players: true,
            show_first_person_gloves: true,
            show_tooltips: true,
            use_modded_mimic_textures: true,
            enable_cooldown_overlay: true,
            cooldown_overlay_offset: 10,
            helium_flamingo_overlay_offset: 0,
        }
    }
}

/// Mirror of Java `GeneralConfig.Campsite`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct CampsiteConfig {
    pub campsite_count: i32,
    pub min_y: i32,
    pub max_y: i32,
    pub mimic_chance: f64,
    pub use_modded_chests: bool,
    pub allow_light_sources: bool,
    pub minimalist_campsites: bool,
}

impl Default for CampsiteConfig {
    fn default() -> Self {
        Self {
            campsite_count: 40,
            min_y: -60,
            max_y: 40,
            mimic_chance: 0.3,
            use_modded_chests: true,
            allow_light_sources: true,
            minimalist_campsites: false,
        }
    }
}

/// Mirror of Java `GeneralConfig.Durability`.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct DurabilityGeneralConfig {
    pub allow_durability_enchantments: bool,
}

/// Mirror of Java `GeneralConfig.Slots`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct SlotsConfig {
    pub enable_accessories_compat: bool,
    pub enable_curios_compat: bool,
    pub enable_trinkets_compat: bool,
    pub add_face_slot: bool,
    pub remove_slot_restrictions: bool,
}

impl Default for SlotsConfig {
    fn default() -> Self {
        Self {
            enable_accessories_compat: true,
            enable_curios_compat: true,
            enable_trinkets_compat: true,
            add_face_slot: false,
            remove_slot_restrictions: false,
        }
    }
}

/// Mirror of Java `artifacts.config.GeneralConfig`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct GeneralConfig {
    pub artifact_rarity: f64,
    pub entity_equipment_chance: f64,
    pub archaeology_chance: f64,
    pub campsite: CampsiteConfig,
    pub durability: DurabilityGeneralConfig,
    pub slots: SlotsConfig,
}

impl Default for GeneralConfig {
    fn default() -> Self {
        Self {
            artifact_rarity: 1.0,
            entity_equipment_chance: 0.0015,
            archaeology_chance: 1.0 / 16.0,
            campsite: CampsiteConfig::default(),
            durability: DurabilityGeneralConfig::default(),
            slots: SlotsConfig::default(),
        }
    }
}

/// Shared item durability knobs mirroring Java `ItemConfigs.ItemSubCategory.DurabilityCategory`.
#[allow(dead_code)]
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct ItemDurabilityConfig {
    pub can_be_damaged: bool,
    pub can_be_repaired: bool,
    pub indestructible: bool,
    pub max_damage: i32,
}

#[allow(dead_code)]
impl ItemDurabilityConfig {
    pub(crate) fn with_max_damage(max_damage: i32) -> Self {
        Self {
            can_be_damaged: false,
            can_be_repaired: false,
            indestructible: true,
            max_damage,
        }
    }
}

impl Default for ItemDurabilityConfig {
    fn default() -> Self {
        Self::with_max_damage(500)
    }
}

/// Mirror of Java `artifacts.config.ItemConfigs` — exact default values for all 48 Artifacts items.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct ItemConfigs {
    pub disabled_loot_items: HashSet<String>,

    // Head
    pub anglers_hat_luck_bonus: i32,
    pub anglers_hat_lure_bonus: i32,
    pub cowboy_hat_mount_speed_bonus: f64,
    pub night_vision_goggles_strength: f64,
    pub novelty_drinking_hat_drinking_speed_bonus: f64,
    pub novelty_drinking_hat_eating_speed_bonus: f64,
    pub plastic_drinking_hat_drinking_speed_bonus: f64,
    pub plastic_drinking_hat_eating_speed_bonus: f64,
    pub snorkel_is_infinite: bool,
    pub snorkel_water_breathing_duration: i32,
    pub superstitious_hat_looting_bonus: i32,
    pub villager_hat_reputation_bonus: f64,

    // Necklace
    pub charm_of_shrinking_scale_modifier: f64,
    pub charm_of_sinking_enabled: bool,
    pub charm_of_sinking_underwater_fall_damage: bool,
    pub charm_of_sinking_oxygen_bonus: f64,
    pub cross_necklace_bonus_invincibility_ticks: f64,
    pub cross_necklace_cooldown: i32,
    pub flame_pendant_strike_chance: f64,
    pub flame_pendant_fire_duration: i32,
    pub flame_pendant_grant_fire_resistance: bool,
    pub flame_pendant_cooldown: i32,
    pub lucky_scarf_fortune_bonus: i32,
    pub panic_necklace_speed_level: i32,
    pub panic_necklace_speed_duration: i32,
    pub panic_necklace_cooldown: i32,
    pub scarf_of_invisibility_enabled: bool,
    pub scarf_of_invisibility_hide_when_invisible: bool,
    pub scarf_of_invisibility_hide_effect_particles: bool,
    pub shock_pendant_strike_chance: f64,
    pub shock_pendant_cancel_lightning_damage: bool,
    pub shock_pendant_cooldown: i32,
    pub thorn_pendant_strike_chance: f64,
    pub thorn_pendant_min_damage: i32,
    pub thorn_pendant_max_damage: i32,
    pub thorn_pendant_cooldown: i32,

    // Belt
    pub antidote_vessel_enabled: bool,
    pub antidote_vessel_max_effect_duration: i32,
    pub chorus_totem_enabled: bool,
    pub chorus_totem_health_restored: i32,
    pub cloud_in_a_bottle_enabled: bool,
    pub cloud_in_a_bottle_sprint_jump_vertical: f64,
    pub cloud_in_a_bottle_sprint_jump_horizontal: f64,
    pub cloud_in_a_bottle_safe_fall_distance_bonus: f64,
    pub cloud_in_a_bottle_fall_damage_multiplier: f64,
    pub crystal_heart_health_bonus: f64,
    pub helium_flamingo_flight_duration: i32,
    pub helium_flamingo_recharge_duration: i32,
    pub helium_flamingo_cooldown: i32,
    pub obsidian_skull_fire_resistance_duration: i32,
    pub obsidian_skull_cooldown: i32,
    pub universal_attractor_magnetism_level: i32,
    pub warp_drive_enabled: bool,
    pub warp_drive_hunger_cost: i32,
    pub warp_drive_nullify_ender_pearl_damage: bool,
    pub warp_drive_cooldown: i32,

    // Hands
    pub digging_claws_block_break_speed_bonus: f64,
    pub digging_claws_tool_tier: ToolTier,
    pub feral_claws_attack_speed_bonus: f64,
    pub fire_gauntlet_fire_duration: f64,
    pub golden_hook_entity_experience_bonus: f64,
    pub onion_ring_haste_duration_per_food_point: i32,
    pub onion_ring_haste_level: i32,
    pub pickaxe_heater_enabled: bool,
    pub pocket_piston_attack_knockback_bonus: f64,
    pub power_glove_attack_damage_bonus: f64,
    pub vampiric_glove_absorption_ratio: f64,
    pub vampiric_glove_absorption_chance: f64,
    pub vampiric_glove_max_healing_per_hit: i32,
    pub withered_bracelet_wither_chance: f64,
    pub withered_bracelet_wither_duration: i32,
    pub withered_bracelet_wither_level: i32,
    pub withered_bracelet_cooldown: i32,

    // Feet
    pub aqua_dashers_enabled: bool,
    pub bunny_hoppers_modify_hurt_sounds: bool,
    pub bunny_hoppers_fall_damage_multiplier: f64,
    pub bunny_hoppers_jump_strength_bonus: f64,
    pub bunny_hoppers_safe_fall_distance_bonus: f64,
    pub flippers_swim_speed_bonus: f64,
    pub kitty_slippers_modify_hurt_sounds: bool,
    pub kitty_slippers_repel_creepers: bool,
    pub kitty_slippers_repel_phantoms: bool,
    pub rooted_boots_enabled: bool,
    pub rooted_boots_hunger_replenishing_duration: i32,
    pub rooted_boots_grow_plants_after_eating: bool,
    pub running_shoes_sprinting_speed_bonus: f64,
    pub running_shoes_sprinting_step_height_bonus: f64,
    pub snowshoes_allow_walking_on_powdered_snow: bool,
    pub snowshoes_movement_speed_on_snow_bonus: f64,
    pub steadfast_spikes_knockback_resistance: f64,
    pub steadfast_spikes_slipperiness_reduction: f64,
    pub strider_shoes_enabled: bool,
    pub strider_shoes_cancel_hot_floor_damage: bool,

    // Handheld / Curio
    pub everlasting_beef_enabled: bool,
    pub everlasting_beef_cooldown: i32,
    pub everlasting_beef_drop_rate: f64,
    pub eternal_steak_enabled: bool,
    pub eternal_steak_cooldown: i32,
    pub umbrella_is_shield: bool,
    pub umbrella_is_glider: bool,
    pub whoopee_cushion_fart_chance: f64,
}

impl Default for ItemConfigs {
    fn default() -> Self {
        Self {
            disabled_loot_items: HashSet::new(),

            // Head
            anglers_hat_luck_bonus: 1,
            anglers_hat_lure_bonus: 1,
            cowboy_hat_mount_speed_bonus: 0.40,
            night_vision_goggles_strength: 0.15,
            novelty_drinking_hat_drinking_speed_bonus: 1.50,
            novelty_drinking_hat_eating_speed_bonus: 0.50,
            plastic_drinking_hat_drinking_speed_bonus: 1.50,
            plastic_drinking_hat_eating_speed_bonus: 0.50,
            snorkel_is_infinite: false,
            snorkel_water_breathing_duration: 30,
            superstitious_hat_looting_bonus: 1,
            villager_hat_reputation_bonus: 75.0,

            // Necklace
            charm_of_shrinking_scale_modifier: -0.50,
            charm_of_sinking_enabled: true,
            charm_of_sinking_underwater_fall_damage: false,
            charm_of_sinking_oxygen_bonus: 1.5,
            cross_necklace_bonus_invincibility_ticks: 20.0,
            cross_necklace_cooldown: 2,
            flame_pendant_strike_chance: 0.40,
            flame_pendant_fire_duration: 10,
            flame_pendant_grant_fire_resistance: true,
            flame_pendant_cooldown: 2,
            lucky_scarf_fortune_bonus: 1,
            panic_necklace_speed_level: 1,
            panic_necklace_speed_duration: 8,
            panic_necklace_cooldown: 2,
            scarf_of_invisibility_enabled: true,
            scarf_of_invisibility_hide_when_invisible: false,
            scarf_of_invisibility_hide_effect_particles: false,
            shock_pendant_strike_chance: 0.25,
            shock_pendant_cancel_lightning_damage: true,
            shock_pendant_cooldown: 2,
            thorn_pendant_strike_chance: 0.50,
            thorn_pendant_min_damage: 2,
            thorn_pendant_max_damage: 6,
            thorn_pendant_cooldown: 2,

            // Belt
            antidote_vessel_enabled: true,
            antidote_vessel_max_effect_duration: 5,
            chorus_totem_enabled: true,
            chorus_totem_health_restored: 9,
            cloud_in_a_bottle_enabled: true,
            cloud_in_a_bottle_sprint_jump_vertical: 0.25,
            cloud_in_a_bottle_sprint_jump_horizontal: 0.25,
            cloud_in_a_bottle_safe_fall_distance_bonus: 3.0,
            cloud_in_a_bottle_fall_damage_multiplier: 0.0,
            crystal_heart_health_bonus: 10.0,
            helium_flamingo_flight_duration: 8,
            helium_flamingo_recharge_duration: 15,
            helium_flamingo_cooldown: 3,
            obsidian_skull_fire_resistance_duration: 30,
            obsidian_skull_cooldown: 60,
            universal_attractor_magnetism_level: 5,
            warp_drive_enabled: true,
            warp_drive_hunger_cost: 2,
            warp_drive_nullify_ender_pearl_damage: true,
            warp_drive_cooldown: 0,

            // Hands
            digging_claws_block_break_speed_bonus: 0.30,
            digging_claws_tool_tier: ToolTier::Stone,
            feral_claws_attack_speed_bonus: 0.30,
            fire_gauntlet_fire_duration: 8.0,
            golden_hook_entity_experience_bonus: 0.50,
            onion_ring_haste_duration_per_food_point: 6,
            onion_ring_haste_level: 2,
            pickaxe_heater_enabled: true,
            pocket_piston_attack_knockback_bonus: 0.75,
            power_glove_attack_damage_bonus: 4.0,
            vampiric_glove_absorption_ratio: 0.20,
            vampiric_glove_absorption_chance: 1.0,
            vampiric_glove_max_healing_per_hit: 6,
            withered_bracelet_wither_chance: 0.30,
            withered_bracelet_wither_duration: 8,
            withered_bracelet_wither_level: 2,
            withered_bracelet_cooldown: 2,

            // Feet
            aqua_dashers_enabled: true,
            bunny_hoppers_modify_hurt_sounds: true,
            bunny_hoppers_fall_damage_multiplier: 0.0,
            bunny_hoppers_jump_strength_bonus: 0.40,
            bunny_hoppers_safe_fall_distance_bonus: 10.0,
            flippers_swim_speed_bonus: 0.70,
            kitty_slippers_modify_hurt_sounds: true,
            kitty_slippers_repel_creepers: true,
            kitty_slippers_repel_phantoms: true,
            rooted_boots_enabled: true,
            rooted_boots_hunger_replenishing_duration: 10,
            rooted_boots_grow_plants_after_eating: true,
            running_shoes_sprinting_speed_bonus: 0.40,
            running_shoes_sprinting_step_height_bonus: 0.5,
            snowshoes_allow_walking_on_powdered_snow: true,
            snowshoes_movement_speed_on_snow_bonus: 0.30,
            steadfast_spikes_knockback_resistance: 1.00,
            steadfast_spikes_slipperiness_reduction: 1.00,
            strider_shoes_enabled: true,
            strider_shoes_cancel_hot_floor_damage: true,

            // Handheld / Curio
            everlasting_beef_enabled: true,
            everlasting_beef_cooldown: 15,
            everlasting_beef_drop_rate: 1.0 / 500.0,
            eternal_steak_enabled: true,
            eternal_steak_cooldown: 15,
            umbrella_is_shield: true,
            umbrella_is_glider: true,
            whoopee_cushion_fart_chance: 0.12,
        }
    }
}

impl ItemConfigs {
    /// Mirror of Java `ItemConfigs.generatesAsLoot(Item)`.
    pub(crate) fn generates_as_loot(&self, item_id: &str) -> bool {
        !self.disabled_loot_items.contains(item_id)
    }
}

/// Mirror of Java `artifacts.config.ConfigManager` + `ConfigEntries` root holder.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct ConfigManager {
    pub client: ClientConfig,
    pub general: GeneralConfig,
    pub items: ItemConfigs,
}

/// Named alias mirroring Java `artifacts.config.ConfigEntries`.
#[allow(dead_code)]
pub(crate) type ConfigEntries = ConfigManager;

/// Mirror of Java `artifacts.loot.ConfigValueChance`: evaluates loot drop probabilities
/// backed by `GeneralConfig` / `ItemConfigs` (`archaeologyChance`, `everlasting_beef.dropRate`, `artifactRarity`).
pub(crate) struct ConfigValueChance;

impl ConfigValueChance {
    pub(crate) fn probability(config: &ConfigManager, key: &str) -> f64 {
        match key {
            "archaeology_chance" | "artifacts:archaeology_chance" => {
                config.general.archaeology_chance.clamp(0.0, 1.0)
            }
            "everlasting_beef_drop_rate" | "artifacts:everlasting_beef_drop_rate" => {
                config.items.everlasting_beef_drop_rate.clamp(0.0, 1.0)
            }
            "entity_equipment_chance" | "artifacts:entity_equipment_chance" => {
                config.general.entity_equipment_chance.clamp(0.0, 1.0)
            }
            _ => 0.0,
        }
    }

    /// Mirror of Java `ArtifactRarityAdjustedChance`: scales a base chest chance by `1 / artifactRarity`.
    pub(crate) fn rarity_adjusted(config: &ConfigManager, base_chance: f64) -> f64 {
        let rarity = config.general.artifact_rarity;
        if rarity >= 10_000.0 {
            return 0.0;
        }
        if rarity <= 0.0 {
            return 1.0;
        }
        (base_chance / rarity).clamp(0.0, 1.0)
    }
}

/// Mirror of Java `artifacts.neoforge.condition.ConfigValueCondition` & `ConfigValueFilter`.
pub(crate) struct ConfigValueCondition;
pub(crate) struct ConfigValueFilter;

impl ConfigValueCondition {
    pub(crate) fn test(config: &ConfigManager, key: &str) -> bool {
        match key {
            "minimalist_campsites" => config.general.campsite.minimalist_campsites,
            "use_modded_chests" => config.general.campsite.use_modded_chests,
            "allow_light_sources" => config.general.campsite.allow_light_sources,
            "enable_curios_compat" => config.general.slots.enable_curios_compat,
            "enable_accessories_compat" => config.general.slots.enable_accessories_compat,
            "enable_trinkets_compat" => config.general.slots.enable_trinkets_compat,
            "add_face_slot" => config.general.slots.add_face_slot,
            "remove_slot_restrictions" => config.general.slots.remove_slot_restrictions,
            "allow_durability_enchantments" => {
                config.general.durability.allow_durability_enchantments
            }
            _ => true,
        }
    }
}

impl ConfigValueFilter {
    /// Mirror of Java `ConfigValueFilter`: filters out disabled items from loot pools.
    pub(crate) fn allows_loot_item(config: &ConfigManager, item_id: &str) -> bool {
        config.items.generates_as_loot(item_id)
    }
}

/// Mirror of Java `artifacts.config.screen.ArtifactsConfigScreen` runtime tab/dirty state.
#[allow(dead_code)]
#[derive(Clone, Debug, Default)]
pub(crate) struct ArtifactsConfigScreen {
    pub open: bool,
    pub active_tab: u8,
    pub dirty: bool,
}

#[allow(dead_code)]
impl ConfigManager {
    pub(crate) fn config_path(game_dir: &Path) -> PathBuf {
        game_dir.join("config").join("artifacts.json")
    }

    pub(crate) fn load_or_default(game_dir: &Path) -> Self {
        let path = Self::config_path(game_dir);
        let Ok(raw) = std::fs::read_to_string(&path) else {
            return Self::default();
        };
        serde_json::from_str(&raw).unwrap_or_default()
    }

    pub(crate) fn save_to_disk(&self, game_dir: &Path) -> std::io::Result<()> {
        let path = Self::config_path(game_dir);
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let body = serde_json::to_string_pretty(self)
            .map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidData, e))?;
        std::fs::write(path, body)
    }

    /// Apply a single synced config value (`UpdateConfigValuePacket`).
    pub(crate) fn apply_update(&mut self, pkt: &UpdateConfigValuePacket) -> bool {
        match pkt.key.as_str() {
            "general.artifactRarity" => {
                if let Some(v) = pkt.value.as_f64() {
                    self.general.artifact_rarity = v.max(0.0);
                    return true;
                }
            }
            "general.campsite.mimicChance" => {
                if let Some(v) = pkt.value.as_f64() {
                    self.general.campsite.mimic_chance = v.clamp(0.0, 1.0);
                    return true;
                }
            }
            "general.campsite.minimalistCampsites" => {
                if let Some(v) = pkt.value.as_bool() {
                    self.general.campsite.minimalist_campsites = v;
                    return true;
                }
            }
            "client.showTooltips" => {
                if let Some(v) = pkt.value.as_bool() {
                    self.client.show_tooltips = v;
                    return true;
                }
            }
            "client.showArtifactsOnPlayers" => {
                if let Some(v) = pkt.value.as_bool() {
                    self.client.show_artifacts_on_players = v;
                    return true;
                }
            }
            "client.showFirstPersonGloves" => {
                if let Some(v) = pkt.value.as_bool() {
                    self.client.show_first_person_gloves = v;
                    return true;
                }
            }
            "items.night_vision_goggles.strength" => {
                if let Some(v) = pkt.value.as_f64() {
                    self.items.night_vision_goggles_strength = v.clamp(0.0, 1.0);
                    return true;
                }
            }
            "items.power_glove.attackDamageBonus" => {
                if let Some(v) = pkt.value.as_f64() {
                    self.items.power_glove_attack_damage_bonus = v;
                    return true;
                }
            }
            "items.vampiric_glove.absorptionRatio" => {
                if let Some(v) = pkt.value.as_f64() {
                    self.items.vampiric_glove_absorption_ratio = v.max(0.0);
                    return true;
                }
            }
            "items.chorus_totem.healthRestored" => {
                if let Some(v) = pkt.value.as_i64() {
                    self.items.chorus_totem_health_restored = (v as i32).max(0);
                    return true;
                }
            }
            "items.warp_drive.hungerCost" => {
                if let Some(v) = pkt.value.as_i64() {
                    self.items.warp_drive_hunger_cost = (v as i32).max(0);
                    return true;
                }
            }
            _ => {}
        }
        false
    }
}

/// Mirror of Java `artifacts.component.ToggleIdentifier`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum ToggleIdentifier {
    NightVisionGoggles,
    ScarfOfInvisibility,
    CharmOfSinking,
    CharmOfShrinking,
    UniversalAttractor,
}

impl ToggleIdentifier {
    pub(crate) fn item_id(self) -> &'static str {
        match self {
            Self::NightVisionGoggles => "artifacts:night_vision_goggles",
            Self::ScarfOfInvisibility => "artifacts:scarf_of_invisibility",
            Self::CharmOfSinking => "artifacts:charm_of_sinking",
            Self::CharmOfShrinking => "artifacts:charm_of_shrinking",
            Self::UniversalAttractor => "artifacts:universal_attractor",
        }
    }

    #[allow(dead_code)]
    pub(crate) fn key_translation(self) -> &'static str {
        match self {
            Self::NightVisionGoggles => "artifacts.key.night_vision_goggles.toggle",
            Self::ScarfOfInvisibility => "artifacts.key.scarf_of_invisibility.toggle",
            Self::CharmOfSinking => "artifacts.key.charm_of_sinking.toggle",
            Self::CharmOfShrinking => "artifacts.key.charm_of_shrinking.toggle",
            Self::UniversalAttractor => "artifacts.key.universal_attractor.toggle",
        }
    }
}

/// Mirror of Java `artifacts.network.payload.DoubleJumpPacket` (`artifacts:double_jump`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct DoubleJumpPacket;

/// Mirror of Java `artifacts.network.payload.PlaySoundAtPlayerPacket` (`artifacts:play_sound_at_player`).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub(crate) struct PlaySoundAtPlayerPacket {
    pub sound_event: String,
    pub volume: f32,
    pub pitch: f32,
    pub seed: i64,
}

/// Mirror of Java `artifacts.network.payload.ToggleKeyPressedPacket` (`artifacts:toggle_key_pressed`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct ToggleKeyPressedPacket {
    pub identifier: ToggleIdentifier,
}

/// Mirror of Java `artifacts.network.payload.UpdateConfigValuePacket` (`artifacts:update_config_value`).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub(crate) struct UpdateConfigValuePacket {
    pub key: String,
    pub value: serde_json::Value,
}

/// Mirror of Java `artifacts.network.payload.UpdateSwimFlyingPacket` (`artifacts:update_swim_flying`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct UpdateSwimFlyingPacket {
    pub should_swim: bool,
}

/// Unified network facade mirroring Java `NetworkHandler`, `ConfigurationNetworkHandler`,
/// `FabricNetworkHandler`, `FabricClientNetworkHandler`, and `NeoForgeNetworkHandler`.
pub(crate) struct NetworkHandler;
#[allow(dead_code)]
pub(crate) struct ConfigurationNetworkHandler;
#[allow(dead_code)]
pub(crate) struct FabricNetworkHandler;
#[allow(dead_code)]
pub(crate) struct FabricClientNetworkHandler;
#[allow(dead_code)]
pub(crate) struct NeoForgeNetworkHandler;

impl NetworkHandler {
    #[allow(dead_code)]
    pub(crate) fn encode_payload<T: Serialize>(payload: &T) -> Option<Vec<u8>> {
        serde_json::to_vec(payload)
            .ok()
            .filter(|b| b.len() <= MAX_ARTIFACTS_PAYLOAD_BYTES)
    }

    pub(crate) fn decode_payload<T: for<'de> Deserialize<'de>>(bytes: &[u8]) -> Option<T> {
        if bytes.len() > MAX_ARTIFACTS_PAYLOAD_BYTES {
            return None;
        }
        serde_json::from_slice(bytes).ok()
    }
}

#[allow(dead_code)]
impl ConfigurationNetworkHandler {
    pub(crate) fn encode_config_sync(config: &ConfigManager) -> Vec<UpdateConfigValuePacket> {
        vec![
            UpdateConfigValuePacket {
                key: "general.artifactRarity".into(),
                value: serde_json::json!(config.general.artifact_rarity),
            },
            UpdateConfigValuePacket {
                key: "general.campsite.mimicChance".into(),
                value: serde_json::json!(config.general.campsite.mimic_chance),
            },
            UpdateConfigValuePacket {
                key: "general.campsite.minimalistCampsites".into(),
                value: serde_json::json!(config.general.campsite.minimalist_campsites),
            },
            UpdateConfigValuePacket {
                key: "items.night_vision_goggles.strength".into(),
                value: serde_json::json!(config.items.night_vision_goggles_strength),
            },
            UpdateConfigValuePacket {
                key: "items.power_glove.attackDamageBonus".into(),
                value: serde_json::json!(config.items.power_glove_attack_damage_bonus),
            },
            UpdateConfigValuePacket {
                key: "items.vampiric_glove.absorptionRatio".into(),
                value: serde_json::json!(config.items.vampiric_glove_absorption_ratio),
            },
            UpdateConfigValuePacket {
                key: "items.chorus_totem.healthRestored".into(),
                value: serde_json::json!(config.items.chorus_totem_health_restored),
            },
            UpdateConfigValuePacket {
                key: "items.warp_drive.hungerCost".into(),
                value: serde_json::json!(config.items.warp_drive_hunger_cost),
            },
        ]
    }
}

impl Game<'_> {
    /// Dispatch any incoming `artifacts:*` custom payload from LAN/remote server.
    pub(in crate::game) fn handle_artifacts_custom_payload(
        &mut self,
        channel: &str,
        data: &[u8],
    ) -> bool {
        match channel {
            ARTIFACTS_PLAY_SOUND_CHANNEL => {
                if let Some(pkt) = NetworkHandler::decode_payload::<PlaySoundAtPlayerPacket>(data)
                    && let Some(p) = self.player.as_ref()
                {
                    let at = [p.position.x, p.position.y + 0.5, p.position.z];
                    self.emit_sound(&pkt.sound_event, at, pkt.volume, pkt.pitch);
                }
                true
            }
            ARTIFACTS_UPDATE_CONFIG_CHANNEL => {
                if let Some(pkt) = NetworkHandler::decode_payload::<UpdateConfigValuePacket>(data) {
                    self.artifacts.config.apply_update(&pkt);
                }
                true
            }
            ARTIFACTS_TOGGLE_KEY_CHANNEL => {
                if let Some(pkt) = NetworkHandler::decode_payload::<ToggleKeyPressedPacket>(data) {
                    self.toggle_artifact_ability(pkt.identifier);
                }
                true
            }
            ARTIFACTS_UPDATE_SWIM_FLYING_CHANNEL => {
                if let Some(pkt) = NetworkHandler::decode_payload::<UpdateSwimFlyingPacket>(data) {
                    self.artifacts.swim_data.set_swimming(pkt.should_swim);
                }
                true
            }
            ARTIFACTS_DOUBLE_JUMP_CHANNEL => {
                if NetworkHandler::decode_payload::<DoubleJumpPacket>(data).is_some()
                    && let Some(p) = self.player.as_ref()
                {
                    let pos = p.position;
                    self.spawn_mob_particles(
                        horizon_client::particles::ParticleType::Cloud,
                        [pos.x, pos.y, pos.z],
                        0.4,
                        20,
                    );
                }
                true
            }
            _ => false,
        }
    }

    /// Toggles an artifact's active state (`ToggleKeyPressedPacket` / `DISABLED_BY_TOGGLE`).
    pub(in crate::game) fn toggle_artifact_ability(&mut self, id: ToggleIdentifier) -> bool {
        let now_disabled = if self.artifacts.disabled_toggles.contains(&id) {
            self.artifacts.disabled_toggles.remove(&id);
            false
        } else {
            self.artifacts.disabled_toggles.insert(id);
            true
        };
        if let Some(p) = self.player.as_ref() {
            let at = [p.position.x, p.position.y + 1.0, p.position.z];
            let pitch = if now_disabled { 0.8 } else { 1.2 };
            self.emit_sound("artifacts:generic.pop", at, 0.5, pitch);
        }
        !now_disabled
    }
}
