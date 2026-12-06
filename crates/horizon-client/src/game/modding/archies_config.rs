//! Archie's Dinosaurs (`ec_ad`) `ServerConfig`, `SyncSettingsMessage`, and `IMultipartEntity`
//! (`SimplePart`) multi-hitbox geometry matching PC Java `1.21.1-1.0.8`.

use super::*;
use horizon_client::mobs::citadel::astemir::ec_ad_anim;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

/// Custom payload channel mirroring Java `SyncSettingsMessage.ID` (`ec_ad:sync_settings`).
pub(in crate::game) const EC_AD_SYNC_SETTINGS_CHANNEL: &str = "ec_ad:sync_settings";

/// Maximum wire size accepted for `ec_ad:sync_settings` JSON payloads (64 KiB).
const MAX_SYNC_PAYLOAD_BYTES: usize = 64 * 1024;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct EcAdServerConfig {
    pub entity_settings: EntitySettings,
    pub weapon_settings: WeaponSettings,
    pub armor_settings: ArmorSettings,
}

impl Default for EcAdServerConfig {
    fn default() -> Self {
        Self {
            entity_settings: EntitySettings::default(),
            weapon_settings: WeaponSettings::default(),
            armor_settings: ArmorSettings::default(),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct EntityStats {
    pub movement_speed: f64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub flying_speed: Option<f64>,
    pub max_health: f64,
    pub knockback_resistance: f64,
    pub armor: f64,
    pub follow_range: f64,
    pub attack_damage: f64,
    pub attack_knockback: f64,
}

impl Default for EntityStats {
    fn default() -> Self {
        Self {
            movement_speed: 0.25,
            flying_speed: None,
            max_health: 20.0,
            knockback_resistance: 0.0,
            armor: 0.0,
            follow_range: 48.0,
            attack_damage: 4.0,
            attack_knockback: 0.0,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct ArchieSettings {
    pub should_spawn_near_players_in_dino_territory: bool,
    pub should_run_away_when_out_of_health: bool,
    pub settings: EntityStats,
}

impl Default for ArchieSettings {
    fn default() -> Self {
        Self {
            should_spawn_near_players_in_dino_territory: true,
            should_run_away_when_out_of_health: true,
            settings: EntityStats {
                movement_speed: 0.2,
                flying_speed: None,
                max_health: 30.0,
                knockback_resistance: 0.0,
                armor: 4.0,
                follow_range: 48.0,
                attack_damage: 6.0,
                attack_knockback: 0.5,
            },
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct TameableDinoSettings {
    pub despawns_on_peaceful: bool,
    pub untamed_can_target_players: bool,
    pub tamed_can_target_other_players: bool,
    pub settings: EntityStats,
}

impl Default for TameableDinoSettings {
    fn default() -> Self {
        Self {
            despawns_on_peaceful: false,
            untamed_can_target_players: true,
            tamed_can_target_other_players: true,
            settings: EntityStats::default(),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct WildDinoSettings {
    pub despawns_on_peaceful: bool,
    pub can_target_players: bool,
    pub settings: EntityStats,
}

impl Default for WildDinoSettings {
    fn default() -> Self {
        Self {
            despawns_on_peaceful: true,
            can_target_players: true,
            settings: EntityStats::default(),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct SculksaurSettings {
    pub can_spawn_due_to_wardens: bool,
    pub is_boss: bool,
    pub spawn_cooldown: i32,
    pub min_spawn_time: i32,
    pub stats: WildDinoSettings,
}

impl Default for SculksaurSettings {
    fn default() -> Self {
        Self {
            can_spawn_due_to_wardens: true,
            is_boss: true,
            spawn_cooldown: 18_000,
            min_spawn_time: 600,
            stats: WildDinoSettings {
                despawns_on_peaceful: true,
                can_target_players: true,
                settings: EntityStats {
                    movement_speed: 0.4,
                    flying_speed: None,
                    max_health: 500.0,
                    knockback_resistance: 1.0,
                    armor: 8.0,
                    follow_range: 48.0,
                    attack_damage: 8.0,
                    attack_knockback: 1.5,
                },
            },
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct EntitySettings {
    pub archie: ArchieSettings,
    pub lushsaur: TameableDinoSettings,
    pub obsidiceratops: TameableDinoSettings,
    pub therimoss: TameableDinoSettings,
    pub chorusoatl: TameableDinoSettings,
    pub sculkraptor: TameableDinoSettings,
    pub sculksaur: SculksaurSettings,
    pub coralosaur: TameableDinoSettings,
}

impl Default for EntitySettings {
    fn default() -> Self {
        Self {
            archie: ArchieSettings::default(),
            lushsaur: TameableDinoSettings {
                despawns_on_peaceful: false,
                untamed_can_target_players: true,
                tamed_can_target_other_players: true,
                settings: EntityStats {
                    movement_speed: 0.2,
                    flying_speed: None,
                    max_health: 120.0,
                    knockback_resistance: 0.9,
                    armor: 8.0,
                    follow_range: 48.0,
                    attack_damage: 6.0,
                    attack_knockback: 1.0,
                },
            },
            obsidiceratops: TameableDinoSettings {
                despawns_on_peaceful: false,
                untamed_can_target_players: true,
                tamed_can_target_other_players: true,
                settings: EntityStats {
                    movement_speed: 0.3,
                    flying_speed: None,
                    max_health: 100.0,
                    knockback_resistance: 0.9,
                    armor: 16.0,
                    follow_range: 48.0,
                    attack_damage: 8.0,
                    attack_knockback: 1.5,
                },
            },
            therimoss: TameableDinoSettings {
                despawns_on_peaceful: false,
                untamed_can_target_players: true,
                tamed_can_target_other_players: true,
                settings: EntityStats {
                    movement_speed: 0.3,
                    flying_speed: None,
                    max_health: 98.0,
                    knockback_resistance: 0.9,
                    armor: 0.0,
                    follow_range: 48.0,
                    attack_damage: 10.0,
                    attack_knockback: 0.5,
                },
            },
            chorusoatl: TameableDinoSettings {
                despawns_on_peaceful: false,
                untamed_can_target_players: true,
                tamed_can_target_other_players: true,
                settings: EntityStats {
                    movement_speed: 0.2,
                    flying_speed: Some(1.0),
                    max_health: 140.0,
                    knockback_resistance: 0.8,
                    armor: 0.0,
                    follow_range: 96.0,
                    attack_damage: 6.0,
                    attack_knockback: 0.0,
                },
            },
            sculkraptor: TameableDinoSettings {
                despawns_on_peaceful: false,
                untamed_can_target_players: true,
                tamed_can_target_other_players: true,
                settings: EntityStats {
                    movement_speed: 0.4,
                    flying_speed: None,
                    max_health: 34.0,
                    knockback_resistance: 0.0,
                    armor: 0.0,
                    follow_range: 48.0,
                    attack_damage: 3.0,
                    attack_knockback: 0.0,
                },
            },
            sculksaur: SculksaurSettings::default(),
            coralosaur: TameableDinoSettings {
                despawns_on_peaceful: false,
                untamed_can_target_players: true,
                tamed_can_target_other_players: true,
                settings: EntityStats {
                    movement_speed: 0.2,
                    flying_speed: None,
                    max_health: 224.0,
                    knockback_resistance: 0.9,
                    armor: 2.0,
                    follow_range: 48.0,
                    attack_damage: 10.0,
                    attack_knockback: 1.5,
                },
            },
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct WeaponStats {
    pub damage: i32,
    pub attack_speed: f32,
    pub durability: i32,
    pub disable_fancy_attacks: bool,
}

impl Default for WeaponStats {
    fn default() -> Self {
        Self {
            damage: 5,
            attack_speed: -2.4,
            durability: 325,
            disable_fancy_attacks: false,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct BowStats {
    pub bonus_power: i32,
    pub durability: i32,
}

impl Default for BowStats {
    fn default() -> Self {
        Self {
            bonus_power: 1,
            durability: 2048,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct WeaponSettings {
    pub chorus_scythe: WeaponStats,
    pub lushsaur_mace: WeaponStats,
    pub copper_claws: WeaponStats,
    pub iron_claws: WeaponStats,
    pub gold_claws: WeaponStats,
    pub diamond_claws: WeaponStats,
    pub netherite_claws: WeaponStats,
    pub rib_bow: BowStats,
    pub sculk_bow: BowStats,
}

impl Default for WeaponSettings {
    fn default() -> Self {
        Self {
            chorus_scythe: WeaponStats {
                damage: 11,
                attack_speed: -2.8,
                durability: 2048,
                disable_fancy_attacks: false,
            },
            lushsaur_mace: WeaponStats {
                damage: 10,
                attack_speed: -3.0,
                durability: 2048,
                disable_fancy_attacks: false,
            },
            copper_claws: WeaponStats {
                damage: 4,
                attack_speed: -2.4,
                durability: 247,
                disable_fancy_attacks: false,
            },
            iron_claws: WeaponStats {
                damage: 5,
                attack_speed: -2.4,
                durability: 325,
                disable_fancy_attacks: false,
            },
            gold_claws: WeaponStats {
                damage: 3,
                attack_speed: -2.4,
                durability: 156,
                disable_fancy_attacks: false,
            },
            diamond_claws: WeaponStats {
                damage: 6,
                attack_speed: -2.4,
                durability: 2029,
                disable_fancy_attacks: false,
            },
            netherite_claws: WeaponStats {
                damage: 7,
                attack_speed: -2.4,
                durability: 2640,
                disable_fancy_attacks: false,
            },
            rib_bow: BowStats {
                bonus_power: 1,
                durability: 2048,
            },
            sculk_bow: BowStats {
                bonus_power: 2,
                durability: 2048,
            },
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct SlotStats {
    pub defense: i32,
    pub durability: i32,
}

impl Default for SlotStats {
    fn default() -> Self {
        Self {
            defense: 2,
            durability: 350,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct ArmorStats {
    pub helmet: SlotStats,
    pub chestplate: SlotStats,
    pub leggings: SlotStats,
    pub boots: SlotStats,
    pub enchantment_value: i32,
    pub toughness: f32,
    pub knockback_resistance: f32,
}

impl Default for ArmorStats {
    fn default() -> Self {
        Self {
            helmet: SlotStats {
                defense: 2,
                durability: 350,
            },
            chestplate: SlotStats {
                defense: 6,
                durability: 530,
            },
            leggings: SlotStats {
                defense: 3,
                durability: 470,
            },
            boots: SlotStats {
                defense: 2,
                durability: 400,
            },
            enchantment_value: 10,
            toughness: 0.0,
            knockback_resistance: 0.0,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct ArmorSettings {
    pub lushsaur_armor: ArmorStats,
    pub obsidiceratops_armor: ArmorStats,
    pub therimoss_armor: ArmorStats,
    pub chorusoatl_armor: ArmorStats,
    pub sculksaur_armor: ArmorStats,
    pub coralosaur_armor: ArmorStats,
}

impl Default for ArmorSettings {
    fn default() -> Self {
        let slot = |defense, durability| SlotStats {
            defense,
            durability,
        };
        Self {
            lushsaur_armor: ArmorStats {
                helmet: slot(2, 350),
                chestplate: slot(8, 530),
                leggings: slot(5, 470),
                boots: slot(3, 400),
                enchantment_value: 10,
                toughness: 0.0,
                knockback_resistance: 0.1,
            },
            obsidiceratops_armor: ArmorStats {
                helmet: slot(2, 350),
                chestplate: slot(6, 530),
                leggings: slot(3, 470),
                boots: slot(2, 400),
                enchantment_value: 10,
                toughness: 0.0,
                knockback_resistance: 0.0,
            },
            therimoss_armor: ArmorStats {
                helmet: slot(2, 350),
                chestplate: slot(6, 530),
                leggings: slot(2, 470),
                boots: slot(1, 400),
                enchantment_value: 15,
                toughness: 0.0,
                knockback_resistance: 0.1,
            },
            chorusoatl_armor: ArmorStats {
                helmet: slot(2, 350),
                chestplate: slot(6, 530),
                leggings: slot(3, 470),
                boots: slot(2, 400),
                enchantment_value: 10,
                toughness: 0.0,
                knockback_resistance: 0.0,
            },
            sculksaur_armor: ArmorStats {
                helmet: slot(2, 350),
                chestplate: slot(6, 530),
                leggings: slot(5, 470),
                boots: slot(2, 400),
                enchantment_value: 15,
                toughness: 0.0,
                knockback_resistance: 0.0,
            },
            coralosaur_armor: ArmorStats {
                helmet: slot(2, 350),
                chestplate: slot(5, 530),
                leggings: slot(2, 470),
                boots: slot(1, 400),
                enchantment_value: 15,
                toughness: 0.0,
                knockback_resistance: 0.1,
            },
        }
    }
}

impl EcAdServerConfig {
    /// `<game_dir>/config/ec_ad/server_config.json`, matching Java `ADConfig("server_config")`.
    pub(crate) fn default_path() -> Option<PathBuf> {
        std::env::current_dir()
            .ok()
            .map(|dir| dir.join("config").join("ec_ad").join("server_config.json"))
    }

    /// Reads `path` as JSON (filling missing keys from Java defaults); creates it with pretty
    /// defaults if absent (matching `ADConfig.load` / `ADConfig.save`).
    pub(crate) fn load_or_create(path: &Path) -> Self {
        match std::fs::read_to_string(path) {
            Ok(text) => match serde_json::from_str::<Self>(&text) {
                Ok(cfg) => cfg,
                Err(e) => {
                    log::warn!(
                        "ec_ad: Failed to parse '{}', using defaults: {e}",
                        path.display()
                    );
                    Self::default()
                }
            },
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                let cfg = Self::default();
                if let Some(parent) = path.parent() {
                    let _ = std::fs::create_dir_all(parent);
                }
                if let Ok(json) = serde_json::to_string_pretty(&cfg)
                    && let Err(write_err) = std::fs::write(path, json)
                {
                    log::warn!(
                        "ec_ad: Failed to save default config '{}': {write_err}",
                        path.display()
                    );
                }
                cfg
            }
            Err(e) => {
                log::warn!(
                    "ec_ad: Failed to read config '{}', using defaults: {e}",
                    path.display()
                );
                Self::default()
            }
        }
    }

    pub(crate) fn encode_sync_payload(&self) -> Vec<u8> {
        serde_json::to_vec(self).unwrap_or_default()
    }

    pub(crate) fn decode_sync_payload(data: &[u8]) -> Option<Self> {
        if data.is_empty() || data.len() > MAX_SYNC_PAYLOAD_BYTES {
            return None;
        }
        serde_json::from_slice(data).ok()
    }

    pub(crate) fn entity_stats(&self, kind_id: &str) -> Option<&EntityStats> {
        match kind_id {
            "ec_ad:archie" => Some(&self.entity_settings.archie.settings),
            "ec_ad:lushsaur" => Some(&self.entity_settings.lushsaur.settings),
            "ec_ad:obsidiceratops" => Some(&self.entity_settings.obsidiceratops.settings),
            "ec_ad:therimoss" => Some(&self.entity_settings.therimoss.settings),
            "ec_ad:chorusoatl" => Some(&self.entity_settings.chorusoatl.settings),
            "ec_ad:sculkraptor" => Some(&self.entity_settings.sculkraptor.settings),
            "ec_ad:sculksaur" => Some(&self.entity_settings.sculksaur.stats.settings),
            "ec_ad:coralosaur" => Some(&self.entity_settings.coralosaur.settings),
            _ => None,
        }
    }

    pub(crate) fn despawns_on_peaceful(&self, kind_id: &str) -> bool {
        match kind_id {
            "ec_ad:lushsaur" => self.entity_settings.lushsaur.despawns_on_peaceful,
            "ec_ad:obsidiceratops" => self.entity_settings.obsidiceratops.despawns_on_peaceful,
            "ec_ad:therimoss" => self.entity_settings.therimoss.despawns_on_peaceful,
            "ec_ad:chorusoatl" => self.entity_settings.chorusoatl.despawns_on_peaceful,
            "ec_ad:sculkraptor" => self.entity_settings.sculkraptor.despawns_on_peaceful,
            "ec_ad:sculksaur" => self.entity_settings.sculksaur.stats.despawns_on_peaceful,
            "ec_ad:coralosaur" => self.entity_settings.coralosaur.despawns_on_peaceful,
            _ => false,
        }
    }

    pub(crate) fn can_target_players(&self, kind_id: &str, tamed: bool) -> bool {
        let tameable = |cfg: &TameableDinoSettings| {
            if tamed {
                cfg.tamed_can_target_other_players
            } else {
                cfg.untamed_can_target_players
            }
        };
        match kind_id {
            "ec_ad:lushsaur" => tameable(&self.entity_settings.lushsaur),
            "ec_ad:obsidiceratops" => tameable(&self.entity_settings.obsidiceratops),
            "ec_ad:therimoss" => tameable(&self.entity_settings.therimoss),
            "ec_ad:chorusoatl" => tameable(&self.entity_settings.chorusoatl),
            "ec_ad:sculkraptor" => tameable(&self.entity_settings.sculkraptor),
            "ec_ad:sculksaur" => self.entity_settings.sculksaur.stats.can_target_players,
            "ec_ad:coralosaur" => tameable(&self.entity_settings.coralosaur),
            _ => true,
        }
    }

    pub(crate) fn weapon_stats(&self, item_id: &str) -> Option<&WeaponStats> {
        match item_id {
            "ec_ad:chorus_scythe" => Some(&self.weapon_settings.chorus_scythe),
            "ec_ad:lush_mace" => Some(&self.weapon_settings.lushsaur_mace),
            "ec_ad:theri_claw_copper" => Some(&self.weapon_settings.copper_claws),
            "ec_ad:theri_claw_iron" => Some(&self.weapon_settings.iron_claws),
            "ec_ad:theri_claw_gold" => Some(&self.weapon_settings.gold_claws),
            "ec_ad:theri_claw_diamond" => Some(&self.weapon_settings.diamond_claws),
            "ec_ad:theri_claw_netherite" => Some(&self.weapon_settings.netherite_claws),
            _ => None,
        }
    }

    pub(crate) fn bow_bonus_power(&self, item_id: &str) -> Option<i32> {
        match item_id {
            "ec_ad:rib_bow" => Some(self.weapon_settings.rib_bow.bonus_power.max(0)),
            "ec_ad:sculk_bow" => Some(self.weapon_settings.sculk_bow.bonus_power.max(0)),
            _ => None,
        }
    }

    pub(crate) fn armor_slot_stats(&self, item_id: &str) -> Option<(&ArmorStats, &SlotStats)> {
        let rest = item_id.strip_prefix("ec_ad:")?;
        let (species, slot) = rest.rsplit_once('_')?;
        let armor = match species {
            "lushsaur" => &self.armor_settings.lushsaur_armor,
            "obsidiceratops" => &self.armor_settings.obsidiceratops_armor,
            "therimoss" => &self.armor_settings.therimoss_armor,
            "chorusoatl" => &self.armor_settings.chorusoatl_armor,
            "sculksaur" => &self.armor_settings.sculksaur_armor,
            "coralosaur" => &self.armor_settings.coralosaur_armor,
            _ => return None,
        };
        let slot_stats = match slot {
            "helmet" => &armor.helmet,
            "chestplate" => &armor.chestplate,
            "leggings" => &armor.leggings,
            "boots" => &armor.boots,
            _ => return None,
        };
        Some((armor, slot_stats))
    }

    /// Applies configured `EntityStats` live to a mob's base attributes (`Mob::attrs`),
    /// honoring Java `PetComponent` baby and tamed health multipliers.
    pub(crate) fn apply_to_mob(&self, mob: &mut Mob, reset_health: bool) {
        let Some(stats) = self.entity_stats(&mob.kind.id) else {
            return;
        };
        let baby_mult = if mob.is_baby() {
            match mob.kind.id.as_str() {
                "ec_ad:chorusoatl" => 0.214_285_72_f32,
                "ec_ad:coralosaur" => 0.223_214_28_f32,
                "ec_ad:lushsaur" => 0.375_f32,
                "ec_ad:obsidiceratops" => 0.45_f32,
                "ec_ad:therimoss" => 0.408_163_28_f32,
                "ec_ad:sculkraptor" => 0.5_f32,
                _ => 1.0_f32,
            }
        } else {
            1.0_f32
        };
        let tamed_mult = if mob.extra.tame && !mob.is_baby() {
            match mob.kind.id.as_str() {
                "ec_ad:coralosaur" => 0.46875_f32,
                "ec_ad:obsidiceratops" => 1.1_f32,
                _ => 1.0_f32,
            }
        } else {
            1.0_f32
        };
        let max_hp = ((stats.max_health as f32) * baby_mult * tamed_mult).max(1.0);
        mob.attrs.max_health = max_hp;
        mob.attrs.speed = stats.movement_speed.max(0.01);
        horizon_client::mobs::finalize::set_base(
            mob,
            horizon_client::mobs::finalize::Attr::Armor,
            stats.armor.max(0.0),
        );
        mob.attrs.knockback_resistance = stats.knockback_resistance.clamp(0.0, 1.0);
        mob.attrs.follow_range = stats.follow_range.max(1.0);
        mob.attrs.attack_damage = (stats.attack_damage as f32).max(0.0);
        mob.attrs.attack_knockback = stats.attack_knockback.max(0.0);
        if reset_health {
            mob.health = max_hp;
        } else if mob.health > max_hp {
            mob.health = max_hp;
        }
    }
}

/// Exact Java `SimplePart` specification `(width, height, offset_x, offset_y, offset_z, is_head)`.
#[derive(Clone, Copy, Debug)]
struct SimplePartSpec {
    width: f32,
    height: f32,
    ox: f64,
    oy: f64,
    oz: f64,
    is_head: bool,
}

const CORALOSAUR_PARTS: &[SimplePartSpec] = &[
    // headParts (3)
    SimplePartSpec { width: 2.0, height: 2.0, ox: 0.0, oy: 0.0, oz: 2.0, is_head: true },
    SimplePartSpec { width: 2.0, height: 2.0, ox: 0.0, oy: 0.0, oz: 4.0, is_head: true },
    SimplePartSpec { width: 2.0, height: 2.0, ox: 0.0, oy: 0.0, oz: 6.0, is_head: true },
    // tailParts (4)
    SimplePartSpec { width: 2.0, height: 2.0, ox: 0.0, oy: 0.0, oz: -2.0, is_head: false },
    SimplePartSpec { width: 2.0, height: 2.0, ox: 0.0, oy: 0.0, oz: -4.0, is_head: false },
    SimplePartSpec { width: 2.0, height: 2.0, ox: 0.0, oy: 0.0, oz: -6.0, is_head: false },
    SimplePartSpec { width: 2.0, height: 2.0, ox: 0.0, oy: 0.0, oz: -8.0, is_head: false },
];

const LUSHSAUR_PARTS: &[SimplePartSpec] = &[
    SimplePartSpec { width: 1.5, height: 1.2, ox: 0.0, oy: 1.0, oz: 2.5, is_head: true },
    SimplePartSpec { width: 1.5, height: 1.2, ox: 0.0, oy: 1.0, oz: -2.5, is_head: false },
];

const OBSIDICERATOPS_PARTS: &[SimplePartSpec] = &[
    SimplePartSpec { width: 1.5, height: 1.2, ox: 0.0, oy: 1.5, oz: 2.5, is_head: true },
    SimplePartSpec { width: 1.5, height: 1.2, ox: 0.0, oy: 1.0, oz: -2.5, is_head: false },
];

const SCULKSAUR_PARTS: &[SimplePartSpec] = &[
    SimplePartSpec { width: 2.0, height: 2.5, ox: 0.0, oy: 2.1, oz: 2.2, is_head: true },
    SimplePartSpec { width: 2.0, height: 2.0, ox: 0.0, oy: 3.5, oz: 4.1, is_head: true },
    SimplePartSpec { width: 1.5, height: 2.0, ox: 0.0, oy: 2.0, oz: -2.2, is_head: false },
    SimplePartSpec { width: 1.0, height: 1.0, ox: 0.0, oy: 2.5, oz: -3.9, is_head: false },
];

const THERIMOSS_PARTS: &[SimplePartSpec] = &[
    SimplePartSpec { width: 1.0, height: 2.0, ox: 0.0, oy: 2.5, oz: 1.8, is_head: true },
    SimplePartSpec { width: 1.0, height: 1.0, ox: 0.0, oy: 4.5, oz: 2.5, is_head: true },
];

/// Pure `SimplePart.tick` world-space AABB calculator for all 5 `IMultipartEntity` dinosaurs.
pub(in crate::game) fn ec_ad_multipart_parts_at(
    kind_id: &str,
    position: Vec3,
    body_yaw: f32,
    pitch: f32,
    scale: f64,
    buried: bool,
) -> Vec<(Aabb, bool)> {
    let (specs, sync_x_rot, extra_y) = match kind_id {
        "ec_ad:coralosaur" => (CORALOSAUR_PARTS, true, if buried { -2.0_f64 } else { 0.0 }),
        "ec_ad:lushsaur" => (LUSHSAUR_PARTS, false, if buried { -1.0_f64 } else { 0.0 }),
        "ec_ad:obsidiceratops" => (OBSIDICERATOPS_PARTS, false, 0.0),
        "ec_ad:sculksaur" => (SCULKSAUR_PARTS, false, 0.0),
        "ec_ad:therimoss" => (THERIMOSS_PARTS, false, 0.0),
        _ => return Vec::new(),
    };
    let x_rot = if sync_x_rot {
        f64::from(pitch.to_radians())
    } else {
        0.0
    };
    let y_rot = f64::from((-body_yaw).to_radians());
    let (sin_y, cos_y) = y_rot.sin_cos();
    let (sin_x, cos_x) = x_rot.sin_cos();
    let mut out = Vec::with_capacity(specs.len());
    for part in specs {
        let ox = part.ox * scale;
        let oy = (part.oy + extra_y) * scale;
        let oz = part.oz * scale;
        // Exact `SimplePart.tick` X-then-Y rotation around entity origin.
        let ry = oy * cos_x - oz * sin_x;
        let rz = oz * cos_x + oy * sin_x;
        let rx = ox;
        let wx = position.x + (rx * cos_y + rz * sin_y);
        let wy = position.y + ry;
        let wz = position.z + (rz * cos_y - rx * sin_y);
        let half_w = f64::from(part.width) * scale * 0.5;
        let height = f64::from(part.height) * scale;
        out.push((
            Aabb::new(
                Vec3::new(wx - half_w, wy, wz - half_w),
                Vec3::new(wx + half_w, wy + height, wz + half_w),
            ),
            part.is_head,
        ));
    }
    out
}

/// Exact Java `SimplePart.tick(extraX, extraY, extraZ)` world-space AABBs for all 5
/// `IMultipartEntity` dinosaurs (`Coralosaur`, `Lushsaur`, `Obsidiceratops`, `Sculksaur`,
/// `Therimoss`), returning `(part_aabb, is_head)`.
pub(in crate::game) fn ec_ad_multipart_parts(mob: &Mob) -> Vec<(Aabb, bool)> {
    let scale = f64::from(mob.model_scale()) * if mob.is_baby() { 0.5 } else { 1.0 };
    let buried = (mob.kind.id == "ec_ad:coralosaur"
        && mob.extra.ints[0] == ec_ad_anim::CORAL_BURIED)
        || (mob.kind.id == "ec_ad:lushsaur" && mob.extra.ints[0] == ec_ad_anim::LUSH_BURIED);
    ec_ad_multipart_parts_at(
        &mob.kind.id,
        mob.position,
        mob.body_yaw,
        mob.head_pitch,
        scale,
        buried,
    )
}

/// World-space `SimplePart` AABBs for melee, interact, spear, and projectile collision checks.
pub(in crate::game) fn ec_ad_multipart_boxes(mob: &Mob) -> Vec<Aabb> {
    ec_ad_multipart_parts(mob)
        .into_iter()
        .map(|(aabb, _)| aabb)
        .collect()
}

/// Union of `mob.bounds()` with all `SimplePart` sub-hitboxes (and saddled Coralosaur chests)
/// for LAN server interaction/attack reach checks.
pub(in crate::game) fn ec_ad_multipart_union_bounds(mob: &Mob) -> Aabb {
    let mut lo = mob.bounds().min_position();
    let mut hi = mob.bounds().max_position();
    for b in ec_ad_multipart_boxes(mob) {
        let bmin = b.min_position();
        let bmax = b.max_position();
        lo = Vec3::new(lo.x.min(bmin.x), lo.y.min(bmin.y), lo.z.min(bmin.z));
        hi = Vec3::new(hi.x.max(bmax.x), hi.y.max(bmax.y), hi.z.max(bmax.z));
    }
    if mob.kind.id == "ec_ad:coralosaur" && mob.extra.saddled() && !mob.is_baby() {
        for slot in 0..8 {
            let s = builtin_archies_dinosaurs::coralosaur_chest_world_pos(mob, slot);
            lo = Vec3::new(lo.x.min(s[0] - 0.55), lo.y.min(s[1] - 0.35), lo.z.min(s[2] - 0.55));
            hi = Vec3::new(hi.x.max(s[0] + 0.55), hi.y.max(s[1] + 0.35), hi.z.max(s[2] + 0.55));
        }
    }
    Aabb::new(lo, hi)
}

impl Game<'_> {
    /// Lazily loads `<game_dir>/config/ec_ad/server_config.json` once on real world sessions.
    pub(in crate::game) fn ensure_ec_ad_server_config_loaded(&mut self) {
        if self.remote.is_some() || self.archies_dinosaurs.config_loaded {
            return;
        }
        self.archies_dinosaurs.config_loaded = true;
        if cfg!(test) || self.world_root.as_os_str().is_empty() {
            return;
        }
        if let Some(path) = EcAdServerConfig::default_path() {
            self.archies_dinosaurs.server_config = EcAdServerConfig::load_or_create(&path);
        }
    }

    /// Reloads `config/ec_ad/server_config.json` from disk, reapplies to live `ec_ad` mobs and
    /// player equipment, and broadcasts `ec_ad:sync_settings` to all connected LAN guests.
    pub(in crate::game) fn reload_ec_ad_server_config(&mut self) {
        if self.remote.is_some() {
            return;
        }
        self.archies_dinosaurs.config_loaded = true;
        if !cfg!(test)
            && let Some(path) = EcAdServerConfig::default_path()
        {
            self.archies_dinosaurs.server_config = EcAdServerConfig::load_or_create(&path);
        }
        let cfg = self.archies_dinosaurs.server_config.clone();
        for m in &mut self.mobs {
            if m.kind.id.starts_with("ec_ad:") {
                cfg.apply_to_mob(m, false);
            }
        }
        self.apply_equipment();
        self.lan_broadcast_ec_ad_config();
    }

    /// Sends `ec_ad:sync_settings` (`SyncSettingsMessage`) to a single newly joined LAN guest.
    pub(in crate::game) fn lan_send_ec_ad_config_to(&self, conn: u32) {
        let Some(host) = self.lan.as_ref() else {
            return;
        };
        let Some(guest) = host.hub.guest(conn) else {
            return;
        };
        if guest.brand != "horizon" {
            return;
        }
        let data = self.archies_dinosaurs.server_config.encode_sync_payload();
        guest.send(&horizon_protocol::packets::play::Clientbound::CustomPayload(
            horizon_protocol::packets::configuration::CustomPayload {
                channel: EC_AD_SYNC_SETTINGS_CHANNEL.to_owned(),
                data,
            },
        ));
    }

    /// Broadcasts `ec_ad:sync_settings` (`SyncSettingsMessage`) to all connected Horizon guests.
    pub(in crate::game) fn lan_broadcast_ec_ad_config(&self) {
        let Some(host) = self.lan.as_ref() else {
            return;
        };
        let data = self.archies_dinosaurs.server_config.encode_sync_payload();
        let pkt = horizon_protocol::packets::play::Clientbound::CustomPayload(
            horizon_protocol::packets::configuration::CustomPayload {
                channel: EC_AD_SYNC_SETTINGS_CHANNEL.to_owned(),
                data,
            },
        );
        for guest in &host.hub.guests {
            if guest.brand == "horizon" {
                guest.send(&pkt);
            }
        }
    }

    /// Clientbound handler for `ec_ad:sync_settings` (`SyncSettingsMessage.execute`).
    pub(in crate::game) fn remote_ec_ad_sync_settings(&mut self, data: &[u8]) {
        if let Some(cfg) = EcAdServerConfig::decode_sync_payload(data) {
            self.archies_dinosaurs.server_config = cfg;
            self.archies_dinosaurs.config_loaded = true;
            self.apply_equipment();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn server_config_json_defaults_partial_override_and_sync_roundtrip() {
        let defaults = EcAdServerConfig::default();
        assert_eq!(defaults.entity_settings.sculksaur.stats.settings.max_health, 500.0);
        assert_eq!(defaults.entity_settings.coralosaur.settings.max_health, 224.0);
        assert_eq!(defaults.weapon_settings.chorus_scythe.damage, 11);
        assert_eq!(defaults.weapon_settings.sculk_bow.bonus_power, 2);
        assert_eq!(defaults.armor_settings.lushsaur_armor.chestplate.defense, 8);

        let partial = r#"{"weapon_settings":{"chorus_scythe":{"damage":18,"attack_speed":-2.2,"durability":4096,"disable_fancy_attacks":true}}}"#;
        let parsed: EcAdServerConfig = serde_json::from_str(partial).unwrap();
        assert_eq!(parsed.weapon_settings.chorus_scythe.damage, 18);
        assert!(parsed.weapon_settings.chorus_scythe.disable_fancy_attacks);
        assert_eq!(parsed.weapon_settings.lushsaur_mace.damage, 10);
        assert_eq!(parsed.entity_settings.lushsaur.settings.max_health, 120.0);

        let wire = parsed.encode_sync_payload();
        assert_eq!(EcAdServerConfig::decode_sync_payload(&wire), Some(parsed));
        assert!(EcAdServerConfig::decode_sync_payload(&vec![b' '; MAX_SYNC_PAYLOAD_BYTES + 1]).is_none());
    }

    #[test]
    fn multipart_boxes_match_java_simple_part_geometry() {
        let pos = Vec3::new(10.0, 64.0, 20.0);
        let parts = ec_ad_multipart_parts_at("ec_ad:sculksaur", pos, 0.0, 0.0, 1.0, false);
        assert_eq!(parts.len(), 4);
        // neck2 at yaw=0 (facing +Z): offset (0, 3.5, 4.1), size 2x2
        let neck2 = parts[1].0;
        assert!((neck2.min_position().z - (20.0 + 4.1 - 1.0)).abs() < 1e-4);
        assert!((neck2.min_position().y - (64.0 + 3.5)).abs() < 1e-4);

        // Coralosaur facing West (yaw=90 -> forward -X): headParts[2] at oz=6.0 -> wx = 10 - 6 = 4.0
        let cparts = ec_ad_multipart_parts_at("ec_ad:coralosaur", pos, 90.0, 0.0, 1.0, false);
        assert_eq!(cparts.len(), 7);
        let snout = cparts[2].0;
        assert!(((snout.min_position().x + snout.max_position().x) * 0.5 - 4.0).abs() < 1e-4);

        // Buried Coralosaur drops all 7 parts by -2.0 on Y.
        let bparts = ec_ad_multipart_parts_at("ec_ad:coralosaur", pos, 0.0, 0.0, 1.0, true);
        assert!((bparts[0].0.min_position().y - 62.0).abs() < 1e-4);

        // Baby Lushsaur scales offsets & dimensions by 0.5.
        let lparts = ec_ad_multipart_parts_at("ec_ad:lushsaur", pos, 0.0, 0.0, 0.5, false);
        assert_eq!(lparts.len(), 2);
        assert!(((lparts[0].0.min_position().z + lparts[0].0.max_position().z) * 0.5 - 21.25).abs() < 1e-4);

        // Buried Lushsaur drops both parts by -1.0 * scale on Y (`LushsaurEntity.aiStep`).
        let lbparts = ec_ad_multipart_parts_at("ec_ad:lushsaur", pos, 0.0, 0.0, 1.0, true);
        let lnormal = ec_ad_multipart_parts_at("ec_ad:lushsaur", pos, 0.0, 0.0, 1.0, false);
        assert!((lbparts[0].0.min_position().y - (lnormal[0].0.min_position().y - 1.0)).abs() < 1e-4);
        assert!((lbparts[1].0.min_position().y - (lnormal[1].0.min_position().y - 1.0)).abs() < 1e-4);
    }
}
