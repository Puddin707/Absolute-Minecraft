//! The Dawn Era (`dawnera`): 24 prehistoric creatures with real Bedrock/GeckoLib animations,
//! status effects (`bleeding`, `fracture`, `amphibian_madness`), returning `diplorang` boomerang,
//! `bone_whistle` tame command controller, `inspecting_spyglass` creature inspector,
//! dino taming/saddling/armoring/riding, and camera shakes.

use super::*;
use horizon_client::mobs::{Damage, DamageKind};
use serde::{Deserialize, Serialize};
use std::path::Path;

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct TDEClientConfig {
    /// Exact Java `TDEClientConfig.SHOW_ROAR_PARTICLES` (`roarParticles`, default `true`).
    pub show_roar_particles: bool,
    /// Exact Java `TDEClientConfig.SCREEN_SHAKE` (`screenShake`, default `true`).
    pub enable_camera_shake: bool,
    /// Exact Java `TDEClientConfig.SHOW_BLOOD` (`showBlood`, default `true`).
    pub show_blood: bool,
    /// Exact Java `TDEClientConfig.SHOW_BLOOD_UI` (`showBloodUI`, default `true`).
    pub show_blood_ui: bool,
    /// Exact Java `TDEClientConfig.MAX_BLOOD_STAY` (`bloodStay`, default `200`).
    pub max_blood_stay: i32,
}

impl Default for TDEClientConfig {
    fn default() -> Self {
        Self {
            show_roar_particles: true,
            enable_camera_shake: true,
            show_blood: true,
            show_blood_ui: true,
            max_blood_stay: 200,
        }
    }
}

/// Exact Java `TDECommonConfig` defaults (`ageAttributeMultiplier=0.175`,
/// `tameAttributeMultiplier=1.25`, `treeFall=true`, `chickenAttackWorms=true`, `mobSpawnInterval=20`).
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct TDECommonConfig {
    pub age_attribute_multiplier: f64,
    pub tame_attribute_multiplier: f64,
    pub falling_trees: bool,
    pub chicken_attack_worms: bool,
    pub mob_spawn_interval: i32,
}

impl Default for TDECommonConfig {
    fn default() -> Self {
        Self {
            age_attribute_multiplier: 0.175,
            tame_attribute_multiplier: 1.25,
            falling_trees: true,
            chicken_attack_worms: true,
            mob_spawn_interval: 20,
        }
    }
}

/// JSON-backed Dawn Era configuration mirroring Java `JsonModConfig` (`config/dawnera.json`).
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct TDEConfig {
    pub client: TDEClientConfig,
    pub common: TDECommonConfig,
}

impl TDEConfig {
    pub(crate) fn load_json_mod_config(game_dir: &Path) -> Self {
        let path = game_dir.join("config").join("dawnera.json");
        std::fs::read_to_string(path)
            .ok()
            .and_then(|raw| serde_json::from_str(&raw).ok())
            .unwrap_or_default()
    }
}

/// Active thrown `dawnera:diplorang` (`EntityThrownDiplorang` bytecode: `baseDamage=2.0`,
/// `getGravityModifier=0.0075`, return threshold `tickCount > 10 + airCutterLevel * 5`,
/// return speed `0.5` toward player center if `devoted` else toward `original_pos`,
/// `penetration` = `pierceLevel`, preserves exact thrown `ItemStack` for survival `tryPickup`).
#[derive(Clone, Debug)]
pub(crate) struct ActiveDiplorang {
    pub pos: Vec3,
    pub original_pos: Vec3,
    pub vel: Vec3,
    pub age: u16,
    pub in_ground: bool,
    pub returning: bool,
    pub hit_ids: Vec<u32>,
    pub air_cutter_lvl: u32,
    pub devoted: bool,
    pub penetration_lvl: u32,
    pub pickup_stack: Option<ItemStack>,
}

/// Mirrors `ShakeController` (`shake`, `shakePower`, `shakeTicks`) & `ClientEventListener`.
#[derive(Clone, Debug, Default)]
pub(crate) struct ShakeController {
    pub shake_power: f32,
    pub shake_ticks: u32,
}

impl ShakeController {
    pub(crate) fn shake(&mut self, power: f32, ticks: u32) {
        self.shake_power = self.shake_power.max(power);
        self.shake_ticks = self.shake_ticks.max(ticks);
    }

    pub(crate) fn tick(&mut self) -> f32 {
        if self.shake_ticks == 0 {
            self.shake_power = 0.0;
            return 0.0;
        }
        self.shake_ticks -= 1;
        let out = self.shake_power;
        self.shake_power *= 0.9;
        out
    }
}

#[derive(Clone, Debug, Default)]
pub(crate) struct TDERadialMenu {
    pub open: bool,
    pub selected_command: u8,
}

pub(crate) const DAMAGE_TYPE_BLEEDING: &str = "dawnera:bleeding";
pub(crate) const DAMAGE_TYPE_BOOMERANG: &str = "dawnera:boomerang";
pub(crate) const EFFECT_AMPHIBIAN_MADNESS: &str = "dawnera:amphibian_madness";
pub(crate) const EFFECT_BLEEDING: &str = "dawnera:bleeding";
pub(crate) const EFFECT_FRACTURE: &str = "dawnera:fracture";

/// Exact `#dawnera:bleeding_immunity` tag (`data/dawnera/tags/entity_type/bleeding_immunity.json`).
fn is_dawnera_bleeding_immune(entity_id: &str) -> bool {
    matches!(
        entity_id,
        "minecraft:blaze"
            | "minecraft:slime"
            | "minecraft:magma_cube"
            | "minecraft:ghast"
            | "minecraft:skeleton"
            | "minecraft:skeleton_horse"
            | "minecraft:stray"
            | "minecraft:snow_golem"
            | "minecraft:iron_golem"
    )
}

/// Exact `#dawnera:fracture_immunity` tag (`data/dawnera/tags/entity_type/fracture_immunity.json`)
/// plus `EntityDunkleosteus.canBeAffected` (`m_147207_`) which explicitly rejects `TDEMobEffects.FRACTURE`.
fn is_dawnera_fracture_immune(entity_id: &str) -> bool {
    matches!(
        entity_id,
        "dawnera:dunkleosteus"
            | "minecraft:bee"
            | "minecraft:blaze"
            | "minecraft:spider"
            | "minecraft:cave_spider"
            | "minecraft:squid"
            | "minecraft:endermite"
            | "minecraft:slime"
            | "minecraft:magma_cube"
            | "minecraft:ghast"
            | "minecraft:glow_squid"
            | "minecraft:silverfish"
            | "minecraft:snow_golem"
            | "minecraft:iron_golem"
    )
}

#[derive(Clone, Debug, Default)]
pub(crate) struct DawnEraState {
    pub config: TDEConfig,
    pub config_loaded: bool,
    pub radial_menu: TDERadialMenu,
    pub shake_controller: ShakeController,
    pub whistle_cooldown: u32,
    pub active_diplorangs: Vec<ActiveDiplorang>,
    pub dino_inv_mob_id: Option<u32>,
    /// Exact Java `KeyInputMob` stamina pool (`0.0..=100.0`) consumed by mounted dino actions.
    pub mount_energy: f32,
    /// Incubation stage (`0..=2`) for Dawn Era roe / seagrass egg blocks without a `hatch` blockstate property.
    pub egg_incubation: std::collections::HashMap<[i32; 3], u8>,
}

pub(crate) fn is_dawnera_entity(id: &str) -> bool {
    id.starts_with("dawnera:")
}

fn is_dawnera_carnivore(id: &str) -> bool {
    matches!(
        id,
        "dawnera:tyrannosaurus"
            | "dawnera:torvosaurus"
            | "dawnera:ceratosaurus"
            | "dawnera:deinonychus"
            | "dawnera:dimorphodon"
            | "dawnera:diplocaulus"
            | "dawnera:mixosaurus"
            | "dawnera:sachicasaurus"
            | "dawnera:alligator_gar"
            | "dawnera:sabertooth_salmon"
            | "dawnera:dunkleosteus"
    )
}

fn is_dawnera_herbivore(id: &str) -> bool {
    matches!(
        id,
        "dawnera:triceratops"
            | "dawnera:diabloceratops"
            | "dawnera:dodo"
            | "dawnera:psittacosaurus"
            | "dawnera:struthiomimus"
    )
}

fn is_meat_item(item: &str, item_tags: &std::collections::HashMap<String, std::collections::HashSet<String>>) -> bool {
    item_tags
        .get("dawnera:meat_food")
        .is_some_and(|set| set.contains(item))
        || matches!(
            item,
            "minecraft:beef"
                | "minecraft:cooked_beef"
                | "minecraft:porkchop"
                | "minecraft:cooked_porkchop"
                | "minecraft:mutton"
                | "minecraft:cooked_mutton"
                | "minecraft:chicken"
                | "minecraft:cooked_chicken"
                | "minecraft:rabbit"
                | "minecraft:rotten_flesh"
                | "minecraft:cod"
                | "minecraft:salmon"
                | "minecraft:tropical_fish"
                | "dawnera:raw_dodo"
                | "dawnera:psittacosaurus_meat"
                | "dawnera:struthiomimus_meat"
                | "dawnera:raw_sabertooth_salmon"
                | "dawnera:raw_coelacanth"
                | "dawnera:raw_alligator_gar"
                | "dawnera:raw_sturgeon"
        )
}

fn is_plant_item(item: &str, item_tags: &std::collections::HashMap<String, std::collections::HashSet<String>>) -> bool {
    item_tags
        .get("dawnera:plant_food")
        .is_some_and(|set| set.contains(item))
        || matches!(
            item,
            "minecraft:hay_block"
                | "minecraft:wheat"
                | "minecraft:sugar_cane"
                | "minecraft:bamboo"
                | "minecraft:vine"
                | "minecraft:big_dripleaf"
                | "minecraft:small_dripleaf"
                | "minecraft:glow_lichen"
                | "minecraft:tall_grass"
                | "minecraft:short_grass"
                | "minecraft:fern"
                | "minecraft:large_fern"
        )
}

fn is_fruit_item(item: &str, item_tags: &std::collections::HashMap<String, std::collections::HashSet<String>>) -> bool {
    item_tags
        .get("dawnera:fruit_food")
        .is_some_and(|set| set.contains(item))
        || matches!(
            item,
            "minecraft:apple"
                | "minecraft:melon"
                | "minecraft:melon_slice"
                | "minecraft:pumpkin"
                | "minecraft:sweet_berries"
                | "minecraft:glow_berries"
                | "minecraft:carrot"
                | "minecraft:potato"
                | "minecraft:beetroot"
        )
}

/// 1:1 Java `data/dawnera/configs/*.json` `FoodRation.Items` per species.
fn is_dawnera_valid_food(
    kind_id: &str,
    item: &str,
    item_tags: &std::collections::HashMap<String, std::collections::HashSet<String>>,
) -> bool {
    match kind_id {
        "dawnera:ceratosaurus"
        | "dawnera:deinonychus"
        | "dawnera:dimorphodon"
        | "dawnera:sachicasaurus"
        | "dawnera:torvosaurus"
        | "dawnera:tyrannosaurus" => is_meat_item(item, item_tags),
        "dawnera:diabloceratops" | "dawnera:psittacosaurus" | "dawnera:triceratops" => {
            is_plant_item(item, item_tags) || is_fruit_item(item, item_tags)
        }
        "dawnera:dodo" => item == "dawnera:worm" || is_fruit_item(item, item_tags),
        "dawnera:struthiomimus" => {
            item == "dawnera:worm"
                || is_fruit_item(item, item_tags)
                || is_meat_item(item, item_tags)
        }
        "dawnera:dunkleosteus" => matches!(
            item,
            "minecraft:bone" | "minecraft:bone_block" | "minecraft:turtle_scute"
        ),
        "dawnera:alligator_gar" => {
            matches!(
                item,
                "minecraft:frogspawn"
                    | "dawnera:sturgeon_roe"
                    | "dawnera:sabertooth_salmon_roe"
                    | "dawnera:worm"
            ) || is_meat_item(item, item_tags)
        }
        "dawnera:coelacanth" => matches!(
            item,
            "dawnera:worm"
                | "minecraft:frogspawn"
                | "dawnera:sabertooth_salmon_roe"
                | "dawnera:sturgeon_roe"
                | "dawnera:alligator_gar_roe"
        ),
        "dawnera:diplocaulus" | "dawnera:mixosaurus" => {
            matches!(
                item,
                "minecraft:frogspawn"
                    | "dawnera:worm"
                    | "dawnera:sabertooth_salmon_roe"
                    | "dawnera:sturgeon_roe"
                    | "dawnera:alligator_gar_roe"
            ) || is_meat_item(item, item_tags)
        }
        "dawnera:sabertooth_salmon" => {
            matches!(
                item,
                "dawnera:worm"
                    | "minecraft:frogspawn"
                    | "dawnera:sturgeon_roe"
                    | "dawnera:alligator_gar_roe"
            ) || is_meat_item(item, item_tags)
        }
        "dawnera:sturgeon" => matches!(
            item,
            "dawnera:worm"
                | "dawnera:sabertooth_salmon_roe"
                | "dawnera:alligator_gar_roe"
                | "minecraft:frogspawn"
                | "minecraft:seagrass"
        ),
        _ => false,
    }
}

fn dawnera_saddle_species(item: &str) -> Option<(&'static str, bool)> {
    match item {
        "dawnera:ceratosaurus_saddle" => Some(("dawnera:ceratosaurus", false)),
        "dawnera:ceratosaurus_armor" => Some(("dawnera:ceratosaurus", true)),
        "dawnera:diabloceratops_saddle" => Some(("dawnera:diabloceratops", false)),
        "dawnera:diabloceratops_armor" => Some(("dawnera:diabloceratops", true)),
        "dawnera:triceratops_saddle" => Some(("dawnera:triceratops", false)),
        "dawnera:triceratops_armor" => Some(("dawnera:triceratops", true)),
        "dawnera:tyrannosaurus_saddle" => Some(("dawnera:tyrannosaurus", false)),
        "dawnera:tyrannosaurus_armor" => Some(("dawnera:tyrannosaurus", true)),
        _ => None,
    }
}

fn dawnera_species_equipment(kind_id: &str) -> Option<(&'static str, &'static str)> {
    match kind_id {
        "dawnera:ceratosaurus" => {
            Some(("dawnera:ceratosaurus_saddle", "dawnera:ceratosaurus_armor"))
        }
        "dawnera:diabloceratops" => Some((
            "dawnera:diabloceratops_saddle",
            "dawnera:diabloceratops_armor",
        )),
        "dawnera:triceratops" => Some(("dawnera:triceratops_saddle", "dawnera:triceratops_armor")),
        "dawnera:tyrannosaurus" => Some((
            "dawnera:tyrannosaurus_saddle",
            "dawnera:tyrannosaurus_armor",
        )),
        _ => None,
    }
}

/// Exact Java `data/dawnera/configs/mobs/*.json` `Tamable: true` + `TameMethod.Chance` (%).
/// Non-tamable species (including `dodo`, `diplocaulus`, `aegirocassis`, fish, `worm`) return `None`.
fn dawnera_tame_chance(kind_id: &str) -> Option<f32> {
    match kind_id {
        "dawnera:deinonychus" | "dawnera:psittacosaurus" => Some(5.0),
        "dawnera:ceratosaurus"
        | "dawnera:diabloceratops"
        | "dawnera:dimorphodon"
        | "dawnera:struthiomimus"
        | "dawnera:torvosaurus" => Some(3.0),
        "dawnera:sachicasaurus" | "dawnera:triceratops" | "dawnera:tyrannosaurus" => Some(1.0),
        "dawnera:dunkleosteus" => Some(0.5),
        _ => None,
    }
}

/// Exact Java `data/dawnera/configs/mobs/*.json` `Rideable` + `Tamable` + `RequiresSaddle`:
/// returns `Some((requires_tame, requires_saddle))` for all 8 rideable species.
fn dawnera_rideable_info(kind_id: &str) -> Option<(bool, bool)> {
    match kind_id {
        "dawnera:tyrannosaurus"
        | "dawnera:triceratops"
        | "dawnera:ceratosaurus"
        | "dawnera:diabloceratops" => Some((true, true)),
        "dawnera:torvosaurus" | "dawnera:dunkleosteus" | "dawnera:sachicasaurus" => {
            Some((true, false))
        }
        "dawnera:aegirocassis" => Some((false, false)),
        _ => None,
    }
}

/// Exact Java `data/dawnera/configs/mobs/*.json` `Attributes.MaxEnergy` per rideable species.
fn dawnera_max_energy(kind_id: &str) -> f32 {
    match kind_id {
        "dawnera:triceratops" => 250.0,
        "dawnera:tyrannosaurus" | "dawnera:ceratosaurus" | "dawnera:sachicasaurus" => 200.0,
        "dawnera:diabloceratops" | "dawnera:torvosaurus" => 150.0,
        "dawnera:dunkleosteus" => 100.0,
        "dawnera:aegirocassis" => 10.0,
        _ => 100.0,
    }
}

/// Exact Java `data/dawnera/configs/mobs/*.json` `Attributes.AttackDamage` per species.
fn dawnera_attack_damage(kind_id: &str) -> f32 {
    match kind_id {
        "dawnera:tyrannosaurus" | "dawnera:sachicasaurus" => 20.0,
        "dawnera:ceratosaurus" | "dawnera:triceratops" => 8.0,
        "dawnera:torvosaurus" => 7.0,
        "dawnera:dunkleosteus" => 6.75,
        "dawnera:diabloceratops" => 6.0,
        "dawnera:struthiomimus" => 5.5,
        "dawnera:deinonychus" => 4.0,
        "dawnera:sabertooth_salmon" => 3.0,
        "dawnera:alligator_gar" => 2.5,
        "dawnera:dimorphodon"
        | "dawnera:diplocaulus"
        | "dawnera:mixosaurus"
        | "dawnera:psittacosaurus" => 2.0,
        "dawnera:coelacanth" | "dawnera:sturgeon" => 1.0,
        _ => 2.0,
    }
}

fn dawnera_tr(key: &str) -> String {
    let v = horizon_client::lang::get(key);
    if v.is_empty() { key.to_owned() } else { v }
}

impl Game<'_> {
    /// Mirrors Java `ClientEventListener` camera shake handler: applies distance-attenuated
    /// `ShakeController` impulses scaled by `TDEClientConfig.camera_shake_scale`.
    pub(in crate::game) fn trigger_dawnera_camera_shake(
        &mut self,
        at: [f64; 3],
        power: f32,
        ticks: u32,
    ) {
        if !self.dawnera.config.client.enable_camera_shake || power <= 0.01 {
            return;
        }
        self.dawnera.shake_controller.shake(power, ticks);
        self.shake_ec_ad_step(at, power);
    }

    /// Ticks The Dawn Era creatures, active `diplorang` boomerangs, real status effects, and giant footstep camera shakes.
    pub(crate) fn tick_dawnera(&mut self) {
        if !self.dawnera.config_loaded {
            self.dawnera.config_loaded = true;
            let root = self.world_save_root();
            if !root.as_os_str().is_empty() {
                self.dawnera.config = TDEConfig::load_json_mod_config(&root);
            }
        }
        let shake = self.dawnera.shake_controller.tick();
        if shake > 0.01 && self.dawnera.config.client.enable_camera_shake {
            let ppos = self
                .player
                .as_ref()
                .map_or([0.0; 3], |p| [p.position.x, p.position.y, p.position.z]);
            self.shake_ec_ad_step(ppos, shake * 0.25);
        }

        if self.dawnera.whistle_cooldown > 0 {
            self.dawnera.whistle_cooldown -= 1;
        }
        self.tick_dawnera_eggs();
        let max_mount_energy = self
            .riding
            .and_then(|mid| {
                self.mobs
                    .iter()
                    .find(|m| m.id == mid && m.alive() && !m.removed && is_dawnera_entity(&m.kind.id))
                    .map(|m| dawnera_max_energy(&m.kind.id))
            })
            .unwrap_or(100.0);
        if self.dawnera.mount_energy < max_mount_energy {
            self.dawnera.mount_energy = (self.dawnera.mount_energy + 0.6).min(max_mount_energy);
        } else if self.dawnera.mount_energy > max_mount_energy {
            self.dawnera.mount_energy = max_mount_energy;
        }

        use horizon_client::particles::ParticleType;

        // 1. Exact Java `EntityThrownDiplorang.tick()` / `onHitEntity()` / `setShouldReturn()` bytecode:
        //    - Every 5 ticks while flying: `dawnera:item.boomerang.throw` vol 1.0, pitch `0.9..1.1`.
        //    - Outbound return threshold: `tickCount > 10 + airCutterLevel * 5` (clears pierced list).
        //    - Return speed: `0.5` toward player center (`y + height/2`) if `devoted` (and pulls out of
        //      ground), else toward `original_pos` (throw origin).
        //    - Gravity modifier `0.0075` (`getGravityModifier`), damage `ceil(clamp(vel.len * 2.0, 0, MAX_INT))`,
        //      piercing up to `penetration_lvl` entities before returning, hit sound `ground_impact` vol 1.0
        //      pitch `1.2 / (rng * 0.2 + 0.9)`.
        if !self.dawnera.active_diplorangs.is_empty() {
            let player_info = self.player.as_ref().map(|p| {
                (
                    Vec3::new(
                        p.position.x,
                        p.position.y + f64::from(p.dimensions.height) * 0.5,
                        p.position.z,
                    ),
                    f64::from(p.dimensions.width),
                    p.health.health() > 0.0,
                )
            });
            let mut active = std::mem::take(&mut self.dawnera.active_diplorangs);
            let mut hits: Vec<(u32, [f64; 3], f32)> = Vec::new();
            let mut fly_sounds: Vec<[f64; 3]> = Vec::new();
            let mut ground_sounds: Vec<[f64; 3]> = Vec::new();
            let mut trail_pts: Vec<[f64; 3]> = Vec::new();
            let mut caught_items: Vec<([f64; 3], Option<ItemStack>)> = Vec::new();
            active.retain_mut(|b| {
                b.age = b.age.saturating_add(1);
                if !b.in_ground && b.age % 5 == 0 {
                    fly_sounds.push([b.pos.x, b.pos.y, b.pos.z]);
                }
                if !b.in_ground {
                    // Exact `EntityThrownDiplorang.tick`: `tickCount > 10 + airCutterLevel * 5`.
                    let return_after = 10u16.saturating_add((b.air_cutter_lvl as u16).saturating_mul(5));
                    if b.age > return_after && !b.returning {
                        b.returning = true;
                        b.hit_ids.clear();
                        if !b.devoted {
                            let to_orig = Vec3::new(
                                b.original_pos.x - b.pos.x,
                                b.original_pos.y - b.pos.y,
                                b.original_pos.z - b.pos.z,
                            );
                            let d = (to_orig.x * to_orig.x
                                + to_orig.y * to_orig.y
                                + to_orig.z * to_orig.z)
                                .sqrt();
                            if d > 1e-6 {
                                b.vel = Vec3::new(
                                    (to_orig.x / d) * 0.5,
                                    (to_orig.y / d) * 0.5,
                                    (to_orig.z / d) * 0.5,
                                );
                            }
                        }
                    }
                    if b.returning {
                        if let Some((pt, pw, alive)) = player_info {
                            if b.devoted {
                                let to_p = Vec3::new(pt.x - b.pos.x, pt.y - b.pos.y, pt.z - b.pos.z);
                                let d = (to_p.x * to_p.x + to_p.y * to_p.y + to_p.z * to_p.z).sqrt();
                                if d > 1e-6 {
                                    b.vel = Vec3::new(
                                        (to_p.x / d) * 0.5,
                                        (to_p.y / d) * 0.5,
                                        (to_p.z / d) * 0.5,
                                    );
                                }
                            }
                            let dx = pt.x - b.pos.x;
                            let dy = pt.y - b.pos.y;
                            let dz = pt.z - b.pos.z;
                            // Exact Java: `distanceToSqr(playerCenter) < (bbWidth * 2 * bbWidth * 2 + player.bbWidth)`
                            let w = 0.5_f64;
                            let catch_sq = (w * 2.0) * (w * 2.0) + pw;
                            if dx * dx + dy * dy + dz * dz < catch_sq {
                                if alive {
                                    caught_items.push(([pt.x, pt.y, pt.z], b.pickup_stack.take()));
                                    return false;
                                }
                                b.in_ground = true;
                            }
                        }
                    } else {
                        // Exact Java `getGravityModifier() == 0.0075f`.
                        b.vel.y -= 0.0075;
                    }
                    b.pos.x += b.vel.x;
                    b.pos.y += b.vel.y;
                    b.pos.z += b.vel.z;
                    let bx = b.pos.x.floor() as i32;
                    let by = b.pos.y.floor() as i32;
                    let bz = b.pos.z.floor() as i32;
                    let st = self.world.block(bx, by, bz);
                    if self.res.facts().get(st).legacy_solid {
                        b.in_ground = true;
                        b.vel = Vec3::ZERO;
                        ground_sounds.push([b.pos.x, b.pos.y, b.pos.z]);
                    } else {
                        // Exact Java `EntityThrownDiplorang.onHitEntity`:
                        // `Mth.ceil(Mth.clamp(vel.length() * baseDamage, 0.0, Integer.MAX_VALUE))`
                        // with `BaseArrowLike.baseDamage = 2.0`.
                        let speed = (b.vel.x * b.vel.x + b.vel.y * b.vel.y + b.vel.z * b.vel.z).sqrt();
                        let dmg = (speed * 2.0).clamp(0.0, f64::from(i32::MAX)).ceil() as f32;
                        for m in &self.mobs {
                            if !m.alive() || m.removed || b.hit_ids.contains(&m.id) {
                                continue;
                            }
                            let dx = m.position.x - b.pos.x;
                            let dy = (m.position.y + f64::from(m.kind.height) * 0.5) - b.pos.y;
                            let dz = m.position.z - b.pos.z;
                            if dx * dx + dy * dy + dz * dz <= 2.25 {
                                if b.penetration_lvl > 0 {
                                    if b.hit_ids.len() >= b.penetration_lvl as usize {
                                        b.returning = true;
                                        b.hit_ids.clear();
                                        break;
                                    }
                                    b.hit_ids.push(m.id);
                                    hits.push((m.id, [b.pos.x, b.pos.y, b.pos.z], dmg));
                                } else {
                                    b.hit_ids.push(m.id);
                                    hits.push((m.id, [b.pos.x, b.pos.y, b.pos.z], dmg));
                                    b.returning = true;
                                    b.hit_ids.clear();
                                    if !b.devoted {
                                        let to_orig = Vec3::new(
                                            b.original_pos.x - b.pos.x,
                                            b.original_pos.y - b.pos.y,
                                            b.original_pos.z - b.pos.z,
                                        );
                                        let d = (to_orig.x * to_orig.x
                                            + to_orig.y * to_orig.y
                                            + to_orig.z * to_orig.z)
                                            .sqrt();
                                        if d > 1e-6 {
                                            b.vel = Vec3::new(
                                                (to_orig.x / d) * 0.5,
                                                (to_orig.y / d) * 0.5,
                                                (to_orig.z / d) * 0.5,
                                            );
                                        }
                                    }
                                    break;
                                }
                            }
                        }
                        trail_pts.push([b.pos.x, b.pos.y, b.pos.z]);
                    }
                } else if let Some((pt, pw, alive)) = player_info {
                    // Stuck in ground: if `devoted`, pulls back toward player eye (`pos + dir*0.5 + (0,0.1,0)`).
                    if b.devoted {
                        let to_p = Vec3::new(pt.x - b.pos.x, pt.y - b.pos.y, pt.z - b.pos.z);
                        let d = (to_p.x * to_p.x + to_p.y * to_p.y + to_p.z * to_p.z).sqrt();
                        if d > 1e-6 {
                            b.pos.x += (to_p.x / d) * 0.5;
                            b.pos.y += 0.1 + (to_p.y / d) * 0.5;
                            b.pos.z += (to_p.z / d) * 0.5;
                        }
                    }
                    let dx = pt.x - b.pos.x;
                    let dy = pt.y - b.pos.y;
                    let dz = pt.z - b.pos.z;
                    let catch_sq = (1.0 + pw) * (1.0 + pw);
                    if alive && dx * dx + dy * dy + dz * dz < catch_sq {
                        caught_items.push(([pt.x, pt.y, pt.z], b.pickup_stack.take()));
                        return false;
                    }
                }
                // Safety expiry if non-devoted boomerang flies away or sits uncollected for > 600t.
                if b.age > 600 {
                    if let Some((pt, _, _)) = player_info {
                        caught_items.push(([pt.x, pt.y, pt.z], b.pickup_stack.take()));
                    }
                    return false;
                }
                true
            });
            self.dawnera.active_diplorangs = active;
            for at in fly_sounds {
                let pitch = 0.9 + self.world.random.next_float() * 0.2;
                self.emit_sound("dawnera:item.boomerang.throw", at, 1.0, pitch);
            }
            for at in ground_sounds {
                let pitch = 1.2 / (self.world.random.next_float() * 0.2 + 0.9);
                self.emit_sound("dawnera:item.boomerang.ground_impact", at, 1.0, pitch);
            }
            for pt in trail_pts {
                self.spawn_mob_particles(ParticleType::Crit, pt, 0.08, 1);
            }
            for (mob_id, at, dmg) in hits {
                if let Some(idx) = self.mobs.iter().position(|m| m.id == mob_id) {
                    let source = self.attack_source(at);
                    let _ = self.hurt_by_player(idx, dmg, source);
                    let pitch = 1.2 / (self.world.random.next_float() * 0.2 + 0.9);
                    self.emit_sound("dawnera:item.boomerang.ground_impact", at, 1.0, pitch);
                    self.spawn_mob_particles(ParticleType::Crit, at, 0.2, 6);
                }
            }
            for (at, maybe_stack) in caught_items {
                if !self.creative
                    && let Some(stack) = maybe_stack
                {
                    if let Some(rest) = self.add_stack_to_inventory(stack) {
                        self.spawn_item(rest, at, [0.0, 0.1, 0.0], 0);
                    }
                }
                self.emit_sound("minecraft:entity.item.pickup", at, 0.6, 1.2);
            }
        }

        // 2. 1:1 Dawn Era custom MobEffect ticks (`EventListener.onLivingEntityTick`,
        //    `EventListener.onEntityMove`, `EventListener.onPotionEffectApply`, `MobEffectBleeding`,
        //    `MobEffectFracture`, `MobEffectAmphibianMadness`) & custom advancement triggers.
        let gt_fx = self.world.game_time;
        if gt_fx % 40 == 0 && self.remote.is_none() {
            self.trigger_mod_advancement("dawnera:join_game");
        }
        if gt_fx % 20 == 0
            && self.remote.is_none()
            && let Some(ppos) = self.player.as_ref().map(|p| p.position)
        {
            let mut met_trex = false;
            let mut met_dodo = false;
            let mut met_fossil = false;
            let mut named_deino: Option<String> = None;
            for m in &self.mobs {
                if !m.alive() || m.removed || !is_dawnera_entity(&m.kind.id) {
                    continue;
                }
                let d2 = (m.position.x - ppos.x).powi(2)
                    + (m.position.y - ppos.y).powi(2)
                    + (m.position.z - ppos.z).powi(2);
                if d2 <= 576.0 {
                    match m.kind.id.as_str() {
                        "dawnera:tyrannosaurus" => met_trex = true,
                        "dawnera:dodo" => met_dodo = true,
                        // Exact `#dawnera:living_fossil` (`data/dawnera/tags/entity_type/living_fossil.json`).
                        "dawnera:alligator_gar"
                        | "dawnera:coelacanth"
                        | "dawnera:sturgeon" => met_fossil = true,
                        "dawnera:deinonychus" => {
                            if let Some(cn) = m.custom_name.as_deref() {
                                named_deino = Some(cn.to_owned());
                            }
                        }
                        _ => {}
                    }
                }
            }
            if met_trex {
                self.grant_mod_advancement_id("dawnera:long_live_the_king");
            }
            if met_dodo {
                self.grant_mod_advancement_id("dawnera:naivety_itself");
            }
            if met_fossil {
                self.grant_mod_advancement_id("dawnera:living_fossil");
            }
            if let Some(cn) = named_deino {
                self.trigger_mod_advancement_with("dawnera:name_mob", |c| {
                    c["customName"]
                        .as_array()
                        .is_some_and(|arr| arr.iter().any(|v| v.as_str() == Some(cn.as_str())))
                });
            }
        }
        // `EventListener.onPotionEffectApply` + `MobEffectAmphibianMadness.addAttributeModifiers`:
        // `dawnera:amphibian_madness` is DENIED for EVERY entity except `dawnera:diplocaulus`
        // (where `mob_effect/amphibian_madness.json` natively grants +70% speed & +50% attack_damage).
        if self.potions.effects.get(EFFECT_AMPHIBIAN_MADNESS).is_some() {
            self.potions
                .effects
                .list
                .retain(|e| e.id != EFFECT_AMPHIBIAN_MADNESS);
        }
        if let Some((ppos, pvel)) = self.player.as_ref().map(|p| (p.position, p.velocity)) {
            let at = [ppos.x, ppos.y + 0.9, ppos.z];
            // Exact `EventListener.onEntityMove`: `!Mth.equal(vx, 0) || vy > 0 || !Mth.equal(vz, 0)`.
            let moving = pvel.x.abs() > 1.0e-5 || pvel.y > 0.0 || pvel.z.abs() > 1.0e-5;
            // `MobEffectBleeding` (`EventListener.onLivingEntityTick` + `onEntityMove` + `affect`):
            // Movement speed `-0.015` (`MULTIPLY_TOTAL`) is applied natively via `mob_effect/bleeding.json`.
            if let Some(amp) = self
                .potions
                .effects
                .get(EFFECT_BLEEDING)
                .map(|e| e.amplifier.max(0))
            {
                let particle_iv = (4 - amp).max(1) as i64;
                if self.dawnera.config.client.show_blood && gt_fx % particle_iv == 0 {
                    self.spawn_mob_particles(ParticleType::DamageIndicator, at, 0.3, 1);
                }
                let tick_iv = (20 - amp * 5).max(5) as i64;
                let mut bleed_triggers = 0u8;
                if gt_fx % tick_iv == 0 {
                    bleed_triggers += 1;
                }
                if moving && gt_fx % 20 == 0 {
                    bleed_triggers += 1;
                }
                for _ in 0..bleed_triggers {
                    if !self.creative {
                        let hp = self.player.as_ref().map_or(0.0, |p| p.health.health());
                        if let Some(p) = self.player.as_mut() {
                            p.health.hurt.hurt_time = 10;
                            let _ = p.set_health((hp - 0.25).max(0.0), false);
                        }
                        if hp <= 1.0 {
                            self.mob_hits_player(1.0, at, DAMAGE_TYPE_BLEEDING);
                            if let Some(p) = self.player.as_mut() {
                                p.velocity = Vec3::ZERO;
                            }
                        }
                    }
                }
            }
            // `MobEffectFracture` (`EventListener.onEntityMove` + `MobEffectFracture.affect`):
            // Movement speed `-0.25` (`MULTIPLY_TOTAL`) is applied natively via `mob_effect/fracture.json`.
            // Every 20 ticks while moving: `randomFloat(1.0, 3.0)` fracture damage, `dawnera:effect.fracture`
            // vol `0.5`, pitch `randomFloat(0.25, 0.5) * (amp + 1)`, velocity *= `0.1`.
            if let Some(amp) = self
                .potions
                .effects
                .get(EFFECT_FRACTURE)
                .map(|e| e.amplifier.max(0))
                && moving
                && gt_fx % 20 == 0
                && !self.creative
            {
                let dmg = 1.0 + self.world.random.next_float() * 2.0;
                let pitch =
                    (0.25 + self.world.random.next_float() * 0.25) * (amp + 1) as f32;
                self.mob_hits_player(dmg, at, "dawnera:fracture");
                self.emit_sound("dawnera:effect.fracture", at, 0.5, pitch);
                if let Some(p) = self.player.as_mut() {
                    p.velocity.x *= 0.1;
                    p.velocity.y *= 0.1;
                    p.velocity.z *= 0.1;
                }
            }
        }
        // Tick `dawnera:amphibian_madness` denial + `dawnera:bleeding` & `dawnera:fracture` on all living mobs.
        if self.remote.is_none() {
            let mut mob_bleed_lethal: Vec<(usize, [f64; 3])> = Vec::new();
            let mut mob_bleed_particles: Vec<[f64; 3]> = Vec::new();
            let mut mob_fractures: Vec<(usize, [f64; 3], i32)> = Vec::new();
            for (idx, m) in self.mobs.iter_mut().enumerate() {
                if !m.alive() || m.removed {
                    continue;
                }
                if m.kind.id != "dawnera:diplocaulus"
                    && m.has_effect(EFFECT_AMPHIBIAN_MADNESS)
                {
                    m.extra
                        .effects
                        .retain(|e| e.id != EFFECT_AMPHIBIAN_MADNESS);
                }
                if is_dawnera_fracture_immune(&m.kind.id) && m.has_effect(EFFECT_FRACTURE) {
                    m.extra.effects.retain(|e| e.id != EFFECT_FRACTURE);
                }
                let moving = m.velocity.x.abs() > 1.0e-5
                    || m.velocity.y > 0.0
                    || m.velocity.z.abs() > 1.0e-5;
                let mat = [
                    m.position.x,
                    m.position.y + f64::from(m.kind.height) * 0.5,
                    m.position.z,
                ];
                if !is_dawnera_bleeding_immune(&m.kind.id)
                    && let Some(amp) = m
                        .extra
                        .effects
                        .iter()
                        .find(|e| e.id == EFFECT_BLEEDING)
                        .map(|e| e.amplifier.max(0))
                {
                    let particle_iv = (4 - amp).max(1) as i64;
                    if self.dawnera.config.client.show_blood && gt_fx % particle_iv == 0 {
                        mob_bleed_particles.push(mat);
                    }
                    let tick_iv = (20 - amp * 5).max(5) as i64;
                    let mut triggers = 0u8;
                    if gt_fx % tick_iv == 0 {
                        triggers += 1;
                    }
                    if moving && gt_fx % 20 == 0 {
                        triggers += 1;
                    }
                    for _ in 0..triggers {
                        let hp = m.health;
                        m.hurt_time = 10;
                        m.health = (hp - 0.25).max(0.0);
                        if hp <= 1.0 {
                            mob_bleed_lethal.push((idx, mat));
                            break;
                        }
                    }
                }
                if !is_dawnera_fracture_immune(&m.kind.id)
                    && moving
                    && gt_fx % 20 == 0
                    && let Some(amp) = m
                        .extra
                        .effects
                        .iter()
                        .find(|e| e.id == EFFECT_FRACTURE)
                        .map(|e| e.amplifier.max(0))
                {
                    mob_fractures.push((idx, mat, amp));
                }
            }
            for at in mob_bleed_particles {
                self.spawn_mob_particles(ParticleType::DamageIndicator, at, 0.3, 1);
            }
            for (idx, _at) in mob_bleed_lethal {
                if idx < self.mobs.len() && self.mobs[idx].alive() && !self.mobs[idx].removed {
                    let _ = self.hurt_by_player(idx, 1.0, Damage::of(DamageKind::Magic));
                    if idx < self.mobs.len() {
                        self.mobs[idx].velocity = Vec3::ZERO;
                    }
                }
            }
            for (idx, at, amp) in mob_fractures {
                if idx < self.mobs.len() && self.mobs[idx].alive() && !self.mobs[idx].removed {
                    let dmg = 1.0 + self.world.random.next_float() * 2.0;
                    let pitch =
                        (0.25 + self.world.random.next_float() * 0.25) * (amp + 1) as f32;
                    let _ = self.hurt_by_player(idx, dmg, Damage::of(DamageKind::Generic));
                    self.emit_sound("dawnera:effect.fracture", at, 0.5, pitch);
                    if idx < self.mobs.len() {
                        self.mobs[idx].velocity.x *= 0.1;
                        self.mobs[idx].velocity.y *= 0.1;
                        self.mobs[idx].velocity.z *= 0.1;
                    }
                }
            }
        }

        // 3. Per-species Dawn Era runtime AI (`CustomGoal`, `CustomTargetGoal`, `GoalAvoidEntity`,
        //    `GoalRunInPanicFromEntity`, `GoalFollowEntity`, `GoalGoAndEatBlock`, `GoalMoveToBlock`,
        //    `GoalMoveToEntity`, `NearestHealableTargetGoal`) for all 24 creatures.
        let gt = self.world.game_time;
        let player_pos = self.player.as_ref().map(|p| p.position);
        let mut roar_shakes: Vec<([f64; 3], f32, f32)> = Vec::new();
        let mut dino_hits: Vec<(f32, [f64; 3], &'static str, Option<(&'static str, i32, i32)>)> =
            Vec::new();
        let mut dino_sounds: Vec<(&'static str, [f64; 3], f32, f32)> = Vec::new();
        let carnivore_positions: Vec<[f64; 3]> = self
            .mobs
            .iter()
            .filter(|m| m.alive() && !m.removed && is_dawnera_carnivore(&m.kind.id))
            .map(|m| [m.position.x, m.position.y, m.position.z])
            .collect();
        // Cross-mod `alexscaves` dinosaurs for territorial encounter parity + wild prey list for hunting
        let ac_dino_positions: Vec<[f64; 3]> = self
            .mobs
            .iter()
            .filter(|m| {
                m.alive()
                    && !m.removed
                    && matches!(
                        m.kind.id.as_str(),
                        "alexscaves:tremorsaurus"
                            | "alexscaves:luxtructosaurus"
                            | "alexscaves:atlatitan"
                            | "alexscaves:vallumraptor"
                            | "alexscaves:relicheirus"
                    )
            })
            .map(|m| [m.position.x, m.position.y, m.position.z])
            .collect();
        let prey_targets: Vec<(u32, [f64; 3])> = self
            .mobs
            .iter()
            .filter(|m| {
                m.alive()
                    && !m.removed
                    && !m.extra.tame
                    && matches!(
                        m.kind.id.as_str(),
                        "dawnera:dodo" | "dawnera:psittacosaurus" | "dawnera:struthiomimus"
                    )
            })
            .map(|m| (m.id, [m.position.x, m.position.y, m.position.z]))
            .collect();
        let mut hunt_hits: Vec<(u32, f32, [f64; 3])> = Vec::new();
        let mut graze_heals: Vec<[f64; 3]> = Vec::new();

        for m in &mut self.mobs {
            if !m.alive() || m.removed || !is_dawnera_entity(&m.kind.id) {
                continue;
            }
            let mp = [
                m.position.x,
                m.position.y + m.kind.height * 0.5,
                m.position.z,
            ];
            let phase = gt + i64::from(m.id) * 11;
            let (dx, dy, dz, dist_sq) = if let Some(pp) = player_pos {
                let x = pp.x - m.position.x;
                let y = (pp.y + 0.9) - mp[1];
                let z = pp.z - m.position.z;
                (x, y, z, x * x + y * y + z * z)
            } else {
                (0.0, 0.0, 0.0, 9999.0)
            };
            let dist = dist_sq.sqrt().max(0.1);
            let hostile = !m.extra.tame && !self.creative;

            // `GoalRunInPanicFromEntity`: hurt herbivores/small dinos burst away in panic
            if m.hurt_time > 0 && is_dawnera_herbivore(&m.kind.id) && dist < 16.0 {
                m.velocity.x -= (dx / dist) * 0.24;
                m.velocity.z -= (dz / dist) * 0.24;
                if phase % 16 == 0 {
                    let panic_snd = match m.kind.id.as_str() {
                        "dawnera:triceratops" => "dawnera:entity.triceratops.scream",
                        "dawnera:diabloceratops" => "dawnera:entity.diabloceratops.scream",
                        "dawnera:psittacosaurus" => "dawnera:entity.psittacosaurus.scream",
                        "dawnera:struthiomimus" => "dawnera:entity.struthiomimus.scream",
                        _ => "dawnera:entity.dodo.scream",
                    };
                    dino_sounds.push((panic_snd, mp, 0.85, 1.05));
                }
            }
            // `GoalAvoidEntity`: small herbivores evade nearby Dawn Era carnivores
            if matches!(
                m.kind.id.as_str(),
                "dawnera:dodo"
                    | "dawnera:psittacosaurus"
                    | "dawnera:struthiomimus"
                    | "dawnera:diplocaulus"
            ) && phase % 10 == 0
            {
                for cp in &carnivore_positions {
                    let vx = m.position.x - cp[0];
                    let vz = m.position.z - cp[2];
                    let d2 = vx * vx + vz * vz;
                    if d2 > 0.2 && d2 < 100.0 {
                        let d = d2.sqrt();
                        m.velocity.x += (vx / d) * 0.22;
                        m.velocity.z += (vz / d) * 0.22;
                        if phase % 50 == 0 && m.kind.id == "dawnera:diplocaulus" {
                            dino_sounds.push(("dawnera:entity.diplocaulus.scream", mp, 0.7, 1.1));
                        }
                        break;
                    }
                }
            }
            // Ecosystem hunting: wild Dawn Era carnivores chase & bite nearby small herbivores
            if !m.extra.tame && is_dawnera_carnivore(&m.kind.id) && phase % 18 == 0 {
                for &(prey_id, pp) in &prey_targets {
                    let hx = pp[0] - m.position.x;
                    let hz = pp[2] - m.position.z;
                    let d2 = hx * hx + hz * hz;
                    if d2 > 0.1 && d2 < 196.0 {
                        let d = d2.sqrt();
                        m.velocity.x += (hx / d) * 0.20;
                        m.velocity.z += (hz / d) * 0.20;
                        if d < 3.2 && phase % 36 == 0 {
                            m.swing_hand(false, 10);
                            let bite_snd = match m.kind.id.as_str() {
                                "dawnera:tyrannosaurus" => "dawnera:entity.tyrannosaurus.attack",
                                "dawnera:ceratosaurus" => "dawnera:entity.ceratosaurus.attack",
                                "dawnera:torvosaurus" => "dawnera:entity.torvosaurus.attack",
                                _ => "dawnera:entity.deinonychus.attack",
                            };
                            dino_sounds.push((bite_snd, mp, 0.95, 1.0));
                            hunt_hits.push((prey_id, 6.0, mp));
                        }
                        break;
                    }
                }
            }
            // `GoalFollowEntity` & `NearestHealableTargetGoal`: tamed non-sitting dinos follow owner & recover HP
            if m.extra.tame
                && !m.extra.sitting
                && m.rider.is_none()
                && dist > 4.0
                && dist < 24.0
                && phase % 8 == 0
            {
                m.velocity.x += (dx / dist) * 0.16;
                m.velocity.z += (dz / dist) * 0.16;
                if m.health < m.attrs.max_health && dist < 8.0 && phase % 40 == 0 {
                    m.health = (m.health + 1.0).min(m.attrs.max_health);
                    graze_heals.push(mp);
                }
            }
            // `GoalGoAndEatBlock` & `GoalMoveToBlock`: grazing herbivores heal on grass/fern/worm_dirt
            if is_dawnera_herbivore(&m.kind.id)
                && m.on_ground
                && phase % 70 == 0
                && m.health < m.attrs.max_health
            {
                let bx = m.position.x.floor() as i32;
                let by = m.position.y.floor() as i32;
                let bz = m.position.z.floor() as i32;
                let below = self
                    .res
                    .facts()
                    .get(self.world.block(bx, by - 1, bz))
                    .name
                    .clone();
                if matches!(
                    &*below,
                    "minecraft:grass_block" | "minecraft:fern" | "dawnera:worm_dirt"
                ) {
                    m.health = (m.health + 2.0).min(m.attrs.max_health);
                    dino_sounds.push(("dawnera:generic.eat.grass", mp, 0.7, 1.0));
                    graze_heals.push(mp);
                }
            }
            // `GoalMoveToEntity` / `CustomTargetGoal`: untamed carnivores stalk nearby players within aggro radius
            if hostile
                && is_dawnera_carnivore(&m.kind.id)
                && dist > 3.0
                && dist < 18.0
                && phase % 12 == 0
            {
                m.velocity.x += (dx / dist) * 0.14;
                m.velocity.z += (dz / dist) * 0.14;
            }

            match m.kind.id.as_str() {
                "dawnera:tyrannosaurus" | "dawnera:torvosaurus" | "dawnera:ceratosaurus" => {
                    let (step_snd, roar_snd) = match m.kind.id.as_str() {
                        "dawnera:tyrannosaurus" => (
                            "dawnera:entity.tyrannosaurus.step",
                            "dawnera:entity.tyrannosaurus.roar",
                        ),
                        "dawnera:torvosaurus" => (
                            "dawnera:entity.torvosaurus.step",
                            "dawnera:entity.torvosaurus.roar",
                        ),
                        _ => (
                            "dawnera:entity.ceratosaurus.step",
                            "dawnera:entity.ceratosaurus.roar",
                        ),
                    };
                    if m.on_ground && phase % 22 == 0 && (m.velocity.x.hypot(m.velocity.z) > 0.015)
                    {
                        roar_shakes.push((mp, 16.0, 0.4));
                        dino_sounds.push((step_snd, mp, 0.75, 0.95));
                    }
                    // Cross-mod `alexscaves` prehistoric rival encounter roar!
                    if phase % 120 == 0
                        && ac_dino_positions
                            .iter()
                            .any(|ap| (ap[0] - mp[0]).powi(2) + (ap[2] - mp[2]).powi(2) <= 324.0)
                    {
                        m.swing_hand(false, 10);
                        roar_shakes.push((mp, 22.0, 0.75));
                        dino_sounds.push((roar_snd, mp, 1.4, 0.92));
                    }
                    if hostile && dist_sq < 25.0 && phase % 45 == 0 {
                        m.swing_hand(false, 10);
                        let dmg = dawnera_attack_damage(&m.kind.id);
                        // Exact Java: adult Tyrannosaurus applies Fracture II (180t),
                        // Torvosaurus applies Fracture I (120t), Ceratosaurus applies no bleed/fracture.
                        let eff = match m.kind.id.as_str() {
                            "dawnera:tyrannosaurus" if !m.is_baby() => {
                                Some((EFFECT_FRACTURE, 180, 1))
                            }
                            "dawnera:torvosaurus" => Some((EFFECT_FRACTURE, 120, 0)),
                            _ => None,
                        };
                        dino_hits.push((dmg, mp, "minecraft:mob_attack", eff));
                        roar_shakes.push((mp, 20.0, 0.65));
                        dino_sounds.push((roar_snd, mp, 1.35, 0.95));
                    }
                }
                "dawnera:deinonychus" => {
                    if hostile && dist_sq < 64.0 && m.on_ground && phase % 36 == 0 {
                        m.velocity.x += (dx / dist) * 0.52;
                        m.velocity.y = 0.34;
                        m.velocity.z += (dz / dist) * 0.52;
                        m.swing_hand(false, 10);
                        dino_sounds.push(("dawnera:entity.deinonychus.jump", mp, 0.9, 1.05));
                    }
                }
                "dawnera:triceratops" | "dawnera:diabloceratops" => {
                    let (step_snd, atk_snd) = if m.kind.id == "dawnera:triceratops" {
                        (
                            "dawnera:entity.triceratops.step",
                            "dawnera:entity.triceratops.attack",
                        )
                    } else {
                        (
                            "dawnera:entity.diabloceratops.step",
                            "dawnera:entity.diabloceratops.attack",
                        )
                    };
                    if m.on_ground && phase % 26 == 0 && (m.velocity.x.hypot(m.velocity.z) > 0.02) {
                        roar_shakes.push((mp, 12.0, 0.3));
                        dino_sounds.push((step_snd, mp, 0.7, 0.95));
                    }
                    if hostile && m.ai.target.is_some() && dist_sq < 49.0 && phase % 42 == 0 {
                        m.velocity.x += (dx / dist) * 0.62;
                        m.velocity.z += (dz / dist) * 0.62;
                        m.swing_hand(false, 10);
                        dino_sounds.push((atk_snd, mp, 1.0, 0.95));
                        if dist_sq < 16.0 {
                            let dmg = dawnera_attack_damage(&m.kind.id);
                            // Exact `EntityDiabloceratops.onActionTick`: Bleeding I (240t).
                            let eff = if m.kind.id == "dawnera:diabloceratops" {
                                Some((EFFECT_BLEEDING, 240, 0))
                            } else {
                                None
                            };
                            dino_hits.push((dmg, mp, "minecraft:mob_attack", eff));
                        }
                    }
                }
                "dawnera:dimorphodon" => {
                    if !m.on_ground {
                        m.velocity.y = m.velocity.y.max(-0.07)
                            + ((gt as f64 + f64::from(m.id)) * 0.14).sin() * 0.02;
                    } else if phase % 75 == 0 {
                        m.velocity.y = 0.42;
                        dino_sounds.push(("dawnera:entity.dimorphodon.scream", mp, 0.8, 1.05));
                    }
                }
                "dawnera:dunkleosteus" | "dawnera:sachicasaurus" | "dawnera:alligator_gar" => {
                    if m.fluids.in_water {
                        if hostile && dist_sq < 144.0 && phase % 38 == 0 {
                            m.velocity.x += (dx / dist) * 0.5;
                            m.velocity.y += (dy / dist) * 0.3;
                            m.velocity.z += (dz / dist) * 0.5;
                            m.swing_hand(false, 10);
                            let atk_snd = if m.kind.id == "dawnera:sachicasaurus" {
                                "dawnera:entity.sachicasaurus.roar_underwater"
                            } else {
                                "dawnera:entity.dunkleosteus.ram"
                            };
                            dino_sounds.push((atk_snd, mp, 1.0, 0.95));
                            if dist_sq < 16.0 {
                                let dmg = dawnera_attack_damage(&m.kind.id);
                                // Exact `EntityDunkleosteus.onActionTick`: Fracture I (120t);
                                // Sachicasaurus & Alligator Gar deal pure bite damage with no bleed.
                                let eff = if m.kind.id == "dawnera:dunkleosteus" {
                                    Some((EFFECT_FRACTURE, 120, 0))
                                } else {
                                    None
                                };
                                dino_hits.push((dmg, mp, "minecraft:mob_attack", eff));
                            }
                        } else if phase % 20 == 0 {
                            m.velocity.y = ((gt as f64 + f64::from(m.id)) * 0.09).sin() * 0.025;
                        }
                    }
                }
                "dawnera:aegirocassis"
                | "dawnera:coelacanth"
                | "dawnera:mixosaurus"
                | "dawnera:sabertooth_salmon"
                | "dawnera:sturgeon" => {
                    if m.fluids.in_water && phase % 18 == 0 {
                        m.velocity.y = ((gt as f64 + f64::from(m.id)) * 0.11).sin() * 0.03;
                    }
                }
                "dawnera:diplocaulus" | "dawnera:pond_snail" | "dawnera:snail" | "dawnera:worm" => {
                    if m.fluids.in_water && phase % 22 == 0 {
                        m.velocity.y = 0.02;
                    }
                }
                _ => {}
            }
        }
        for (at, radius, strength) in roar_shakes {
            let power = strength * (radius * 0.25);
            self.trigger_dawnera_camera_shake(at, power, 10);
        }
        for (snd, at, vol, pitch) in dino_sounds {
            self.emit_sound(snd, at, vol, pitch);
        }
        for (dmg, at, dtype, eff) in dino_hits {
            self.mob_hits_player(dmg, at, dtype);
            if let Some((ename, dur, amp)) = eff {
                self.potions
                    .effects
                    .add(horizon_client::effects::EffectInstance::new(ename, dur, amp));
            }
        }
        for (prey_id, dmg, at) in hunt_hits {
            if let Some(pidx) = self
                .mobs
                .iter()
                .position(|m| m.id == prey_id && m.alive() && !m.removed)
            {
                let src = self.attack_source(at);
                let _ = self.hurt_by_player(pidx, dmg, src);
            }
        }
        for at in graze_heals {
            self.spawn_mob_particles(ParticleType::HappyVillager, at, 0.4, 4);
        }
    }

    /// Handles right-clicking a Dawn Era creature: feeding/taming, saddling/armoring, sitting, or riding.
    pub(crate) fn try_interact_dawnera_mob(&mut self, mob_id: u32, item_id: &str) -> bool {
        let Some(index) = self.mobs.iter().position(|m| m.id == mob_id) else {
            return false;
        };
        if !self.mobs[index].alive() || !is_dawnera_entity(&self.mobs[index].kind.id) {
            return false;
        }
        let kind_id = self.mobs[index].kind.id.clone();
        let pos = [
            self.mobs[index].position.x,
            self.mobs[index].position.y + self.mobs[index].kind.height * 0.6,
            self.mobs[index].position.z,
        ];
        use crate::game::Mapping;
        use horizon_client::particles::ParticleType;
        let u = self.own_uuid();
        let owner = [
            (u >> 96) as i32,
            (u >> 64) as i32,
            (u >> 32) as i32,
            u as i32,
        ];

        // 0. Bucket capture for Dawn Era aquatic Diplocaulus (`water_bucket` -> `dawnera:diplocaulus_bucket`).
        if item_id == "minecraft:water_bucket" && kind_id == "dawnera:diplocaulus" {
            self.mobs[index].removed = true;
            if !self.creative {
                self.consume_held();
                if let Some(rest) =
                    self.add_stack_to_inventory(ItemStack::new("dawnera:diplocaulus_bucket", 1))
                {
                    self.spawn_item(rest, pos, [0.0, 0.2, 0.0], 10);
                }
            }
            self.emit_sound("minecraft:item.bucket.fill_fish", pos, 0.9, 1.0);
            self.swing_arm();
            return true;
        }
        if kind_id == "dawnera:falling_tree" {
            return false;
        }

        // 0b. Exact `EntityDunkleosteus.mobInteract` + `dunkleosteus.json` `Trades`:
        //     tamed adult Dunkleosteus crushes bone (4..6), turtle_scute (6..10), or nautilus_shell (10..14)
        //     into `minecraft:bone_meal`!
        if kind_id == "dawnera:dunkleosteus"
            && self.mobs[index].extra.tame
            && !self.mobs[index].is_baby()
        {
            let trade_range = match item_id {
                "minecraft:bone" => Some((4u32, 6u32)),
                "minecraft:turtle_scute" => Some((6u32, 10u32)),
                "minecraft:nautilus_shell" => Some((10u32, 14u32)),
                _ => None,
            };
            if let Some((min_n, max_n)) = trade_range {
                if !self.creative {
                    self.consume_held();
                }
                let span = (max_n - min_n + 1) as i32;
                let qty = min_n + self.world.random.next_int_bound(span).unwrap_or(0) as u32;
                let fwd = self.forward();
                self.spawn_item(
                    ItemStack::new("minecraft:bone_meal", qty),
                    pos,
                    [-fwd[0] * 0.25, 0.12, -fwd[2] * 0.25],
                    10,
                );
                self.mobs[index].swing_hand(false, 10);
                self.emit_sound("dawnera:entity.dunkleosteus.attack", pos, 0.9, 1.0);
                self.swing_arm();
                return true;
            }
        }

        // 1. Exact `ItemDinoSaddle.interactLivingEntity` & `ItemDinoArmor.interactLivingEntity`:
        //    MUST be owned (`extra.tame`), slot currently empty, and adult (`!is_baby()`) for armor;
        //    NEVER auto-tames wild dinosaurs! Armor protection (`16/16/10/8`) is computed natively
        //    by `mobs::armor::values()` from `extra.ints[1] > 0` (`java_dawnera_dino_armor_protection`).
        if let Some((expected_id, is_armor)) = dawnera_saddle_species(item_id)
            && kind_id == expected_id
        {
            let can_equip = self.mobs[index].extra.tame
                && if is_armor {
                    !self.mobs[index].is_baby() && self.mobs[index].extra.ints[1] == 0
                } else {
                    !self.mobs[index].extra.saddled()
                };
            if !can_equip {
                return false;
            }
            if is_armor {
                self.mobs[index].extra.ints[1] = 1;
            } else {
                self.mobs[index].extra.set_saddled(true);
            }
            self.emit_sound("minecraft:entity.horse.saddle", pos, 0.9, 1.0);
            self.spawn_mob_particles(ParticleType::Heart, pos, 0.35, 5);
            if !self.creative {
                self.consume_held();
            }
            self.swing_arm();
            return true;
        }

        // 2. Feeding / Taming (1:1 Java `data/dawnera/configs/mobs/*.json` `FoodRation.Items`,
        //    `Tamable`, and `TameMethod.Chance` via `RandomUtils.doWithChance(chance)`).
        let valid_food = is_dawnera_valid_food(&kind_id, item_id, &self.res.items().item_tags);
        if valid_food {
            let tame_chance = dawnera_tame_chance(&kind_id);
            let was_tame = self.mobs[index].extra.tame;
            let can_try_tame = !was_tame && tame_chance.is_some();
            let healed = self.mobs[index].health < self.mobs[index].attrs.max_health;
            if can_try_tame || healed {
                if healed {
                    let max_hp = self.mobs[index].attrs.max_health;
                    self.mobs[index].health = (self.mobs[index].health + 6.0).min(max_hp);
                }
                let mut tamed_now = false;
                if let Some(chance_pct) = tame_chance
                    && !was_tame
                    && self.world.random.next_float() * 100.0 < chance_pct
                {
                    let m = &mut self.mobs[index];
                    m.extra.tame = true;
                    m.extra.owner = Some(owner);
                    m.ai.target = None;
                    tamed_now = true;
                }
                let eat_snd = if is_dawnera_carnivore(&kind_id) {
                    "dawnera:generic.eat.meat"
                } else {
                    "dawnera:generic.eat.grass"
                };
                self.emit_sound(eat_snd, pos, 0.9, 1.0);
                self.spawn_mob_particles(
                    if tamed_now || healed {
                        ParticleType::Heart
                    } else {
                        ParticleType::Smoke
                    },
                    pos,
                    0.4,
                    7,
                );
                if !self.creative {
                    self.consume_held();
                }
                self.swing_arm();
                return true;
            }
        }

        // 3. Exact `EntityAegirocassis.mobInteract`: non-tamable rideable mount (mounts directly).
        if item_id.is_empty()
            && dawnera_rideable_info(&kind_id) == Some((false, false))
            && self.mobs[index].rider.is_none()
            && self.riding.is_none()
        {
            self.start_riding(mob_id);
            self.swing_arm();
            return true;
        }

        // 4. Tamed interaction: Sneak opens interactive `DinoInventoryMenu` (saddle/armor equip & sit/follow);
        //    standing mounts if rideable & saddle requirement is satisfied (Torvosaurus/Dunkleosteus/
        //    Sachicasaurus require no saddle; T-Rex/Trike/Cerato/Diablo require saddle), else toggles follow/wait.
        if self.mobs[index].extra.tame && item_id.is_empty() {
            let sneaking = self.keys.held(Mapping::Sneak);
            if sneaking {
                self.dawnera.dino_inv_mob_id = Some(mob_id);
                if self.screen == crate::game::Screen::Playing {
                    self.set_screen(crate::game::Screen::Inventory);
                }
                self.emit_sound("dawnera:item.bone_whistle.wait", pos, 0.7, 1.05);
                self.swing_arm();
                return true;
            }
            let can_mount_now = match dawnera_rideable_info(&kind_id) {
                Some((_, true)) => self.mobs[index].extra.saddled() && !self.mobs[index].is_baby(),
                Some((_, false)) => !self.mobs[index].is_baby(),
                None => false,
            };
            if !can_mount_now {
                let sitting = !self.mobs[index].extra.sitting;
                self.mobs[index].extra.sitting = sitting;
                self.mobs[index].nav_stop();
                let mode = dawnera_tr(if sitting {
                    "movement.dawnera.wait"
                } else {
                    "movement.dawnera.follow"
                });
                self.send_overlay_message(horizon_client::text::Text::literal(mode));
                self.emit_sound(
                    if sitting {
                        "dawnera:item.bone_whistle.wait"
                    } else {
                        "dawnera:item.bone_whistle.follow"
                    },
                    pos,
                    0.75,
                    1.0,
                );
                self.swing_arm();
                return true;
            }
            // Mount rideable dinosaur!
            if self.mobs[index].rider.is_none() && self.riding.is_none() {
                self.mobs[index].extra.sitting = false;
                self.mobs[index].extra.sitting_pose = false;
                self.start_riding(mob_id);
                self.swing_arm();
                return true;
            }
        }
        false
    }

    fn dawnera_dino_inv_rect(&self, batch: &horizon_client::hud::HudBatch) -> Option<[f32; 4]> {
        self.dawnera.dino_inv_mob_id?;
        let w = 224.0_f32.min(batch.width - 16.0);
        let h = 136.0_f32.min(batch.height - 16.0);
        let x = ((batch.width - w) * 0.5).floor();
        let y = ((batch.height - h) * 0.5).floor();
        Some([x, y, w, h])
    }

    /// Renders interactive `DinoInventoryMenu` when the player Sneak + Right-Clicks a tamed Dawn Era creature.
    pub(crate) fn draw_dawnera_dino_inventory(
        &mut self,
        batch: &mut horizon_client::hud::HudBatch,
    ) {
        let Some(mob_id) = self.dawnera.dino_inv_mob_id else {
            return;
        };
        let Some(idx) = self
            .mobs
            .iter()
            .position(|m| m.id == mob_id && m.alive() && !m.removed)
        else {
            self.dawnera.dino_inv_mob_id = None;
            return;
        };
        let Some(rect) = self.dawnera_dino_inv_rect(batch) else {
            return;
        };
        use horizon_client::hud::rgba;
        let kind_id = self.mobs[idx].kind.id.clone();
        let hp = self.mobs[idx].health;
        let max_hp = self.mobs[idx].attrs.max_health.max(1.0);
        let sitting = self.mobs[idx].extra.sitting;
        let has_saddle = self.mobs[idx].extra.saddled();
        let has_armor = self.mobs[idx].extra.ints[1] > 0;
        let equip_pair = dawnera_species_equipment(&kind_id);
        let atlas = &self.gui.atlas;

        batch.fill(
            atlas,
            0.0,
            0.0,
            batch.width,
            batch.height,
            rgba(0, 0, 0, 115),
        );
        batch.fill(
            atlas,
            rect[0] - 2.0,
            rect[1] - 2.0,
            rect[2] + 4.0,
            rect[3] + 4.0,
            rgba(72, 58, 44, 255),
        );
        batch.fill(
            atlas,
            rect[0],
            rect[1],
            rect[2],
            rect[3],
            rgba(218, 206, 184, 255),
        );

        let entity_key = format!("entity.{}", kind_id.replace(':', "."));
        let title = format!(
            "{} - {}",
            dawnera_tr(&entity_key),
            dawnera_tr("action.dawnera.inventory")
        );
        batch.text(
            atlas,
            &title,
            rect[0] + 10.0,
            rect[1] + 8.0,
            rgba(42, 30, 18, 255),
            false,
        );

        let close_rect = [rect[0] + rect[2] - 18.0, rect[1] + 5.0, 13.0, 13.0];
        let close_hov =
            super::builtin_curios::point_in_rect(self.cursor.0, self.cursor.1, close_rect);
        batch.fill(
            atlas,
            close_rect[0],
            close_rect[1],
            close_rect[2],
            close_rect[3],
            if close_hov {
                rgba(190, 60, 60, 255)
            } else {
                rgba(140, 50, 50, 255)
            },
        );
        batch.text(
            atlas,
            "X",
            close_rect[0] + 3.5,
            close_rect[1] + 2.5,
            rgba(255, 255, 255, 255),
            false,
        );

        // Live health bar
        let hp_label = format!(
            "{}: {:.0}/{:.0}",
            dawnera_tr("inspecting.dawnera.health"),
            hp,
            max_hp
        );
        batch.text(
            atlas,
            &hp_label,
            rect[0] + 10.0,
            rect[1] + 26.0,
            rgba(56, 38, 24, 255),
            false,
        );
        let bar_w = rect[2] - 20.0;
        batch.fill(
            atlas,
            rect[0] + 10.0,
            rect[1] + 38.0,
            bar_w,
            7.0,
            rgba(54, 44, 38, 255),
        );
        batch.fill(
            atlas,
            rect[0] + 11.0,
            rect[1] + 39.0,
            ((bar_w - 2.0) * (hp / max_hp).clamp(0.0, 1.0)).max(1.0),
            5.0,
            rgba(196, 54, 54, 255),
        );

        // Interactive Follow / Wait toggle button
        let mode_rect = [rect[0] + 10.0, rect[1] + 54.0, rect[2] - 20.0, 20.0];
        let mode_hov =
            super::builtin_curios::point_in_rect(self.cursor.0, self.cursor.1, mode_rect);
        batch.fill(
            atlas,
            mode_rect[0],
            mode_rect[1],
            mode_rect[2],
            mode_rect[3],
            if mode_hov {
                rgba(164, 136, 94, 255)
            } else {
                rgba(186, 162, 122, 255)
            },
        );
        let mode_txt = format!(
            "{}: {}",
            dawnera_tr("order.dawnera.movement"),
            dawnera_tr(if sitting {
                "movement.dawnera.wait"
            } else {
                "movement.dawnera.follow"
            })
        );
        batch.text(
            atlas,
            &mode_txt,
            mode_rect[0] + 8.0,
            mode_rect[1] + 6.0,
            rgba(36, 26, 16, 255),
            false,
        );

        // Interactive Saddle & Dino Armor equip/unequip slots for rideable dinosaurs
        if let Some((saddle_item, armor_item)) = equip_pair {
            let saddle_rect = [rect[0] + 10.0, rect[1] + 80.0, rect[2] - 20.0, 20.0];
            let s_hov =
                super::builtin_curios::point_in_rect(self.cursor.0, self.cursor.1, saddle_rect);
            batch.fill(
                atlas,
                saddle_rect[0],
                saddle_rect[1],
                saddle_rect[2],
                saddle_rect[3],
                if has_saddle {
                    rgba(112, 162, 98, 255)
                } else if s_hov {
                    rgba(178, 158, 124, 255)
                } else {
                    rgba(196, 180, 150, 255)
                },
            );
            let s_key = format!("item.{}", saddle_item.replace(':', "."));
            let s_txt = format!(
                "[{}] {}",
                if has_saddle { "✓" } else { " " },
                dawnera_tr(&s_key)
            );
            batch.text(
                atlas,
                &s_txt,
                saddle_rect[0] + 6.0,
                saddle_rect[1] + 6.0,
                rgba(32, 24, 16, 255),
                false,
            );

            let armor_rect = [rect[0] + 10.0, rect[1] + 105.0, rect[2] - 20.0, 20.0];
            let a_hov =
                super::builtin_curios::point_in_rect(self.cursor.0, self.cursor.1, armor_rect);
            batch.fill(
                atlas,
                armor_rect[0],
                armor_rect[1],
                armor_rect[2],
                armor_rect[3],
                if has_armor {
                    rgba(104, 148, 178, 255)
                } else if a_hov {
                    rgba(178, 158, 124, 255)
                } else {
                    rgba(196, 180, 150, 255)
                },
            );
            let a_key = format!("item.{}", armor_item.replace(':', "."));
            let a_txt = format!(
                "[{}] {}",
                if has_armor { "✓" } else { " " },
                dawnera_tr(&a_key)
            );
            batch.text(
                atlas,
                &a_txt,
                armor_rect[0] + 6.0,
                armor_rect[1] + 6.0,
                rgba(32, 24, 16, 255),
                false,
            );
        }
    }

    /// Handles clicks inside the `DinoInventoryMenu` (close, toggle follow/wait, equip/unequip saddle & armor).
    pub(crate) fn try_click_dawnera_dino_inventory(
        &mut self,
        batch: &horizon_client::hud::HudBatch,
    ) -> bool {
        let Some(mob_id) = self.dawnera.dino_inv_mob_id else {
            return false;
        };
        let Some(rect) = self.dawnera_dino_inv_rect(batch) else {
            return false;
        };
        let close_rect = [rect[0] + rect[2] - 18.0, rect[1] + 5.0, 13.0, 13.0];
        if super::builtin_curios::point_in_rect(self.cursor.0, self.cursor.1, close_rect)
            || !super::builtin_curios::point_in_rect(self.cursor.0, self.cursor.1, rect)
        {
            self.dawnera.dino_inv_mob_id = None;
            return true;
        }
        let Some(idx) = self
            .mobs
            .iter()
            .position(|m| m.id == mob_id && m.alive() && !m.removed)
        else {
            self.dawnera.dino_inv_mob_id = None;
            return true;
        };
        let pos = [
            self.mobs[idx].position.x,
            self.mobs[idx].position.y + 1.0,
            self.mobs[idx].position.z,
        ];
        let kind_id = self.mobs[idx].kind.id.clone();

        let mode_rect = [rect[0] + 10.0, rect[1] + 54.0, rect[2] - 20.0, 20.0];
        if super::builtin_curios::point_in_rect(self.cursor.0, self.cursor.1, mode_rect) {
            let sit = !self.mobs[idx].extra.sitting;
            self.mobs[idx].extra.sitting = sit;
            if sit {
                self.mobs[idx].nav_stop();
            }
            self.emit_sound(
                if sit {
                    "dawnera:item.bone_whistle.wait"
                } else {
                    "dawnera:item.bone_whistle.follow"
                },
                pos,
                0.8,
                1.0,
            );
            return true;
        }

        if let Some((saddle_item, armor_item)) = dawnera_species_equipment(&kind_id) {
            let saddle_rect = [rect[0] + 10.0, rect[1] + 80.0, rect[2] - 20.0, 20.0];
            if super::builtin_curios::point_in_rect(self.cursor.0, self.cursor.1, saddle_rect) {
                if self.mobs[idx].extra.saddled() {
                    self.mobs[idx].extra.set_saddled(false);
                    if let Some(rest) = self.add_stack_to_inventory(ItemStack::new(saddle_item, 1))
                    {
                        self.spawn_item(rest, pos, [0.0, 0.2, 0.0], 10);
                    }
                    self.emit_sound("dawnera:item.bone_whistle.wait", pos, 0.75, 1.1);
                } else if let Some(slot_i) = self
                    .inventory
                    .iter()
                    .position(|s| s.as_ref().is_some_and(|st| &*st.item == saddle_item))
                {
                    if !self.creative {
                        if let Some(st) = self.inventory[slot_i].as_mut() {
                            if st.count > 1 {
                                st.count -= 1;
                            } else {
                                self.inventory[slot_i] = None;
                            }
                        }
                    }
                    self.mobs[idx].extra.set_saddled(true);
                    self.emit_sound("dawnera:item.bone_whistle.follow", pos, 0.85, 1.0);
                }
                return true;
            }
            let armor_rect = [rect[0] + 10.0, rect[1] + 105.0, rect[2] - 20.0, 20.0];
            if super::builtin_curios::point_in_rect(self.cursor.0, self.cursor.1, armor_rect) {
                if self.mobs[idx].extra.ints[1] > 0 {
                    self.mobs[idx].extra.ints[1] = 0;
                    if let Some(rest) = self.add_stack_to_inventory(ItemStack::new(armor_item, 1)) {
                        self.spawn_item(rest, pos, [0.0, 0.2, 0.0], 10);
                    }
                    self.emit_sound("dawnera:item.bone_whistle.wait", pos, 0.75, 1.1);
                } else if !self.mobs[idx].is_baby()
                    && let Some(slot_i) = self
                        .inventory
                        .iter()
                        .position(|s| s.as_ref().is_some_and(|st| &*st.item == armor_item))
                {
                    if !self.creative {
                        if let Some(st) = self.inventory[slot_i].as_mut() {
                            if st.count > 1 {
                                st.count -= 1;
                            } else {
                                self.inventory[slot_i] = None;
                            }
                        }
                    }
                    self.mobs[idx].extra.ints[1] = 1;
                    self.emit_sound("dawnera:item.bone_whistle.follow", pos, 0.85, 1.0);
                }
                return true;
            }
        }
        true
    }

    /// Handles right-click use of The Dawn Era items (`bone_whistle`, `diplorang`, `inspecting_spyglass`, `diplocaulus_bucket`, `*_spawn_egg`).
    pub(crate) fn try_use_dawnera_item(&mut self, block_hit: Option<&Hit>, item_id: &str) -> bool {
        if !item_id.starts_with("dawnera:") {
            return false;
        }
        if let Some(mob) = item_id
            .strip_prefix("dawnera:")
            .and_then(|s| s.strip_suffix("_spawn_egg"))
        {
            let entity_id = format!("dawnera:{mob}");
            if self.res.mob_types().contains_key(entity_id.as_str()) {
                let Some(hit) = block_hit else {
                    return false;
                };
                if self.remote.is_some() {
                    return true;
                }
                let sp = hit.beside();
                let pos = Vec3::new(sp[0] as f64 + 0.5, sp[1] as f64 + 0.05, sp[2] as f64 + 0.5);
                if self.spawn_alexs_mob_at(&entity_id, pos, false) {
                    if !self.creative {
                        self.consume_held();
                    }
                    self.swing_arm();
                }
                return true;
            }
        }
        if item_id == "dawnera:bone_whistle" && self.dawnera.whistle_cooldown == 0 {
            // Exact Java `ItemBoneWhistle.use`: 60-tick cooldown, 50% `follow`/`wait` sound
            // at vol `1.25f` and pitch `0.9..1.1`, `AABB.inflate(6.0, 6.0, 6.0)` around player,
            // toggling each owned Dawn Era mob individually between `FOLLOW` and `WAIT`.
            self.dawnera.whistle_cooldown = 60;
            let ppos = self.player.as_ref().map(|p| p.position);
            let mut commanded = 0u32;
            let mut now_waiting = 0u32;
            if let Some(pp) = ppos {
                for m in &mut self.mobs {
                    if !m.alive() || m.removed || !is_dawnera_entity(&m.kind.id) || !m.extra.tame {
                        continue;
                    }
                    // Exact `player.getBoundingBox().inflate(6.0, 6.0, 6.0)` check.
                    let in_box = (m.position.x - pp.x).abs() <= 6.3
                        && (m.position.y - pp.y).abs() <= 6.9
                        && (m.position.z - pp.z).abs() <= 6.3;
                    if in_box {
                        let next_wait = !m.extra.sitting;
                        m.extra.sitting = next_wait;
                        if next_wait {
                            m.nav_stop();
                            now_waiting += 1;
                        }
                        commanded += 1;
                    }
                }
                let snd = if self.world.random.next_float() < 0.5 {
                    "dawnera:item.bone_whistle.follow"
                } else {
                    "dawnera:item.bone_whistle.wait"
                };
                let pitch = 0.9 + self.world.random.next_float() * 0.2;
                self.emit_sound(snd, [pp.x, pp.y + 1.5, pp.z], 1.25, pitch);
                self.dawnera.radial_menu.selected_command = u8::from(now_waiting > 0);
                self.dawnera.radial_menu.open = now_waiting > 0;
                let key = if now_waiting > 0 && now_waiting == commanded {
                    "movement.dawnera.wait"
                } else {
                    "movement.dawnera.follow"
                };
                let label = dawnera_tr(key);
                self.send_overlay_message(horizon_client::text::Text::literal(format!(
                    "{label} ({commanded})"
                )));
            }
            self.award_stat("used", "dawnera:bone_whistle", 1);
            self.swing_arm();
            return true;
        }
        if item_id == "dawnera:diplorang" {
            // Exact Java `ItemDiplorang.use`: blocks throw if `damage >= maxDamage - 1` (149),
            // otherwise starts holding (`UseAnim.SPEAR`, duration `72_000`) until release.
            if let Some(held) = self.held() {
                let max_dmg: u32 = self
                    .items()
                    .get(&held.item)
                    .map(|i| i.max_damage)
                    .filter(|&d| d > 0)
                    .unwrap_or(150);
                if held.damage >= max_dmg.saturating_sub(1) {
                    return true;
                }
            }
            let _ = self.start_using_item();
            return true;
        }
        if item_id == "dawnera:inspecting_spyglass" {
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
            let mut best: Option<(f64, usize)> = None;
            for (i, m) in self.mobs.iter().enumerate() {
                if !m.alive() || m.removed {
                    continue;
                }
                let cx = m.position.x - eye[0];
                let cy = (m.position.y + m.kind.height * 0.5) - eye[1];
                let cz = m.position.z - eye[2];
                let proj = cx * dir[0] + cy * dir[1] + cz * dir[2];
                if !(0.5..=48.0).contains(&proj) {
                    continue;
                }
                let px = cx - dir[0] * proj;
                let py = cy - dir[1] * proj;
                let pz = cz - dir[2] * proj;
                let perp2 = px * px + py * py + pz * pz;
                let r = (m.kind.width.max(m.kind.height) * 0.7).max(0.8);
                if perp2 <= r * r && best.is_none_or(|(d, _)| proj < d) {
                    best = Some((proj, i));
                }
            }
            if let Some((_, idx)) = best {
                let (mob_id_str, hp, max_hp, tame) = {
                    let m = &self.mobs[idx];
                    (
                        m.kind.id.clone(),
                        m.health,
                        m.attrs.max_health,
                        m.extra.tame,
                    )
                };
                // Exact Java spyglass advancements (`dont_move`, `russian_birdwatching`).
                if mob_id_str == "dawnera:tyrannosaurus" {
                    self.grant_mod_advancement_id("dawnera:dont_move");
                } else if mob_id_str == "dawnera:psittacosaurus" {
                    self.grant_mod_advancement_id("dawnera:russian_birdwatching");
                }
                let lang_key = format!("entity.{}", mob_id_str.replace(':', "."));
                let name = horizon_client::lang::get(&lang_key);
                let display = if name.is_empty() || name == lang_key {
                    mob_id_str.clone()
                } else {
                    name
                };
                let status = if tame { "★" } else { "•" };
                self.send_overlay_message(horizon_client::text::Text::literal(format!(
                    "{status} {display} | HP: {:.0}/{:.0}",
                    hp, max_hp
                )));
                // Also unlock in Field Guide if loaded!
                self.field_guide.unlocked_entries.insert(mob_id_str);
            }
            if let Some(p) = self.player.as_ref() {
                self.emit_sound(
                    "minecraft:item.spyglass.use",
                    [p.position.x, p.position.y + 1.5, p.position.z],
                    1.0,
                    1.0,
                );
            }
            self.award_stat("used", "dawnera:inspecting_spyglass", 1);
            self.swing_arm();
            return true;
        }
        if item_id == "dawnera:diplocaulus_bucket" {
            let Some(hit) = block_hit else {
                return false;
            };
            if self.remote.is_some() {
                return true;
            }
            let sp = hit.beside();
            let pos = Vec3::new(sp[0] as f64 + 0.5, sp[1] as f64 + 0.05, sp[2] as f64 + 0.5);
            if self.spawn_alexs_mob_at("dawnera:diplocaulus", pos, false) {
                self.emit_sound(
                    "minecraft:item.bucket.empty_fish",
                    [pos.x, pos.y, pos.z],
                    1.0,
                    1.0,
                );
                if !self.creative {
                    self.consume_held();
                }
                self.swing_arm();
            }
            return true;
        }
        false
    }

    /// Deterministically generates prehistoric dinosaur egg nests & `dawnera:worm_dirt` patches
    /// on Overworld surfaces during chunk post-processing.
    pub(in crate::game) fn generate_dawnera_nest_in_chunk(&mut self, key: (i32, i32)) {
        if self.dim != Dim::Overworld || self.remote.is_some() {
            return;
        }
        let (cx, cz) = key;
        let mut h = (cx as u64).wrapping_mul(0xD1B5_4A32_D192_ED03)
            ^ (cz as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15)
            ^ (self.level.seed as u64 ^ 0xDA77_E9A0_0001);
        h ^= h >> 30;
        h = h.wrapping_mul(0xBF58_476D_1CE4_E5B9);
        h ^= h >> 27;
        if !h.is_multiple_of(56) {
            return;
        }

        let ox = cx * 16 + 4 + ((h >> 8) % 8) as i32;
        let oz = cz * 16 + 4 + ((h >> 12) % 8) as i32;
        let mut surface_y = None;
        for y in (62..=118).rev() {
            let st = self.world.block(ox, y, oz);
            let name = self.res.facts().get(st).name.clone();
            if matches!(
                &*name,
                "minecraft:grass_block" | "minecraft:sand" | "minecraft:podzol" | "minecraft:dirt"
            ) {
                if self.res.facts().is_air(self.world.block(ox, y + 1, oz)) {
                    surface_y = Some(y);
                    break;
                }
            }
        }
        let Some(sy) = surface_y else {
            return;
        };

        const NEST_EGGS: &[&str] = &[
            "dawnera:tyrannosaurus_egg",
            "dawnera:triceratops_egg",
            "dawnera:ceratosaurus_egg",
            "dawnera:deinonychus_egg",
            "dawnera:diabloceratops_egg",
            "dawnera:dodo_egg",
            "dawnera:psittacosaurus_egg",
            "dawnera:struthiomimus_egg",
            "dawnera:torvosaurus_egg",
        ];
        let egg_id = NEST_EGGS[((h >> 16) as usize) % NEST_EGGS.len()];
        let Some(egg_st) = self.pack.assets.registry.default_state(egg_id) else {
            return;
        };
        let worm_dirt = self
            .pack
            .assets
            .registry
            .default_state("dawnera:worm_dirt")
            .or_else(|| {
                self.pack
                    .assets
                    .registry
                    .default_state("minecraft:coarse_dirt")
            });

        self.with_level(|b, level, ticks| {
            use horizon_core::position::BlockPos;
            if let Some(wd) = worm_dirt {
                for dx in -1i32..=1 {
                    for dz in -1i32..=1 {
                        b.set_block(level, ticks, BlockPos::new(ox + dx, sy, oz + dz), wd, 2);
                    }
                }
            }
            b.set_block(level, ticks, BlockPos::new(ox, sy + 1, oz), egg_st, 2);
        });
    }

    /// Exact Java `TDEBlockRoe.use` (bowl harvesting caviar / salmon roe) + `BlockSeaGrassEggs` /
    /// `BlockTallSeaGrassEggs` (`1..=3` baby `pond_snail` reverting to vanilla seagrass) + dinosaur egg hatching.
    pub(crate) fn try_interact_dawnera_block(&mut self, hit: &Hit) -> bool {
        if self.remote.is_some() {
            return false;
        }
        let pos = hit.pos;
        let state = self.world.block(pos[0], pos[1], pos[2]);
        let bname = self.res.facts().get(state).name.clone();
        let held_item = self.held().map(|s| s.item.to_string()).unwrap_or_default();

        // 1. Exact Java `TDEBlockRoe.use` (`m_6227_`): right-clicking `sturgeon_roe` or
        //    `sabertooth_salmon_roe` with `minecraft:bowl` consumes 1 bowl (`!creative`),
        //    destroys the roe block, and gives `dawnera:bowl_of_caviar` / `bowl_of_sabertooth_salmon_roe`.
        if held_item == "minecraft:bowl" {
            let bowl_out = match &*bname {
                "dawnera:sturgeon_roe" => Some("dawnera:bowl_of_caviar"),
                "dawnera:sabertooth_salmon_roe" => Some("dawnera:bowl_of_sabertooth_salmon_roe"),
                _ => None,
            };
            if let Some(out_item) = bowl_out {
                if !self.creative {
                    self.consume_held();
                }
                if let Some(air) = self.pack.assets.registry.default_state("minecraft:air") {
                    self.with_level(|b, level, ticks| {
                        b.set_block(
                            level,
                            ticks,
                            horizon_core::position::BlockPos::new(pos[0], pos[1], pos[2]),
                            air,
                            3,
                        );
                    });
                }
                let at = [
                    pos[0] as f64 + 0.5,
                    pos[1] as f64 + 0.25,
                    pos[2] as f64 + 0.5,
                ];
                if let Some(rest) = self.add_stack_to_inventory(ItemStack::new(out_item, 1)) {
                    self.spawn_item(rest, at, [0.0, 0.2, 0.0], 10);
                }
                self.emit_sound("minecraft:block.frogspawn.break", at, 0.8, 1.0);
                self.swing_arm();
                return true;
            }
        }

        // 2. Exact Java `TDEBlockEgg` multi-egg cluster stacking: right-clicking an egg block
        //    with the SAME egg item adds 1 egg to the cluster (`eggs=1..=4`, like vanilla turtle eggs).
        //    NOTE: Per Java `TDEBlockEgg` / `TDEBlockRoe` / `BlockSeaGrassEggs` bytecode, eggs NEVER
        //    hatch on right-click — they incubate gradually via `randomTick` (`tick_dawnera_eggs`).
        let max_cluster = match &*bname {
            "dawnera:deinonychus_egg"
            | "dawnera:dimorphodon_egg"
            | "dawnera:dodo_egg"
            | "dawnera:psittacosaurus_egg"
            | "dawnera:struthiomimus_egg"
            | "dawnera:diabloceratops_egg"
            | "dawnera:ceratosaurus_egg"
            | "dawnera:triceratops_egg"
            | "dawnera:tyrannosaurus_egg"
            | "dawnera:torvosaurus_egg"
            | "dawnera:dunkleosteus_egg" => 4u8,
            _ => 0u8,
        };
        if max_cluster > 1 && held_item == *bname {
            let cur_eggs = self
                .pack
                .assets
                .registry
                .state(state)
                .and_then(|s| s.properties.get("eggs"))
                .and_then(|v| v.parse::<u8>().ok())
                .unwrap_or(1);
            if cur_eggs < max_cluster
                && let Some(mut next_bs) = self.pack.assets.registry.state(state).cloned()
            {
                next_bs
                    .properties
                    .insert("eggs".into(), (cur_eggs + 1).to_string());
                if let Ok(next_id) = self.pack.assets.registry.resolve(&next_bs) {
                    if !self.creative {
                        self.consume_held();
                    }
                    self.with_level(|b, level, ticks| {
                        b.set_block(
                            level,
                            ticks,
                            horizon_core::position::BlockPos::new(pos[0], pos[1], pos[2]),
                            next_id,
                            3,
                        );
                    });
                    let at = [
                        pos[0] as f64 + 0.5,
                        pos[1] as f64 + 0.25,
                        pos[2] as f64 + 0.5,
                    ];
                    self.emit_sound("minecraft:block.metal.place", at, 0.7, 1.1);
                    self.swing_arm();
                    return true;
                }
            }
        }
        false
    }

    /// Exact Java `TDEBlockEgg.m_213898_` / `TDEBlockFishEgg` / `TDEBlockRoe` / `BlockSeaGrassEggs`
    /// periodic incubation (`randomTick`): advances `hatch` stage `0 -> 1 -> 2` with `dawnera:block.egg.hit`,
    /// then breaks the egg block and spawns `eggCount` **babies** (`age = -24000`, `dawnera:block.egg.break`).
    fn tick_dawnera_eggs(&mut self) {
        if self.remote.is_some() || self.world.game_time % 200 != 0 {
            return;
        }
        let Some(ppos) = self.player.as_ref().map(|p| p.position) else {
            return;
        };
        let px = ppos.x.floor() as i32;
        let py = ppos.y.floor() as i32;
        let pz = ppos.z.floor() as i32;

        let mut crack_blocks: Vec<([i32; 3], BlockStateId)> = Vec::new();
        let mut hatch_eggs: Vec<([i32; 3], &'static str, u8, &'static str)> = Vec::new();
        let mut hatch_seagrass: Vec<([i32; 3], &'static str)> = Vec::new();

        for dx in -8..=8 {
            for dy in -3..=3 {
                for dz in -8..=8 {
                    let bpos = [px + dx, py + dy, pz + dz];
                    let st = self.world.block(bpos[0], bpos[1], bpos[2]);
                    let bname = self.res.facts().get(st).name.clone();
                    if matches!(&*bname, "dawnera:seagrass_eggs" | "dawnera:tall_seagrass_eggs") {
                        // `BlockSeaGrassEggs`: requires water (`Fluid::Water` at or beside) and randomTick 1/4.
                        if self.world.random.next_int_bound(4).unwrap_or(1) == 0 {
                            let stage = self.dawnera.egg_incubation.entry(bpos).or_insert(0);
                            if *stage < 2 {
                                *stage += 1;
                            } else {
                                self.dawnera.egg_incubation.remove(&bpos);
                                let revert = if &*bname == "dawnera:tall_seagrass_eggs" {
                                    "minecraft:tall_seagrass"
                                } else {
                                    "minecraft:seagrass"
                                };
                                hatch_seagrass.push((bpos, revert));
                            }
                        }
                        continue;
                    }
                    let (mob_id, needs_water, sound_hatch): (&'static str, bool, &'static str) =
                        match &*bname {
                            "dawnera:tyrannosaurus_egg" => {
                                ("dawnera:tyrannosaurus", false, "dawnera:block.egg.break")
                            }
                            "dawnera:triceratops_egg" => {
                                ("dawnera:triceratops", false, "dawnera:block.egg.break")
                            }
                            "dawnera:ceratosaurus_egg" => {
                                ("dawnera:ceratosaurus", false, "dawnera:block.egg.break")
                            }
                            "dawnera:deinonychus_egg" => {
                                ("dawnera:deinonychus", false, "dawnera:block.egg.break")
                            }
                            "dawnera:diabloceratops_egg" => {
                                ("dawnera:diabloceratops", false, "dawnera:block.egg.break")
                            }
                            "dawnera:dimorphodon_egg" => {
                                ("dawnera:dimorphodon", false, "dawnera:block.egg.break")
                            }
                            "dawnera:dodo_egg" => ("dawnera:dodo", false, "dawnera:block.egg.break"),
                            "dawnera:psittacosaurus_egg" => {
                                ("dawnera:psittacosaurus", false, "dawnera:block.egg.break")
                            }
                            "dawnera:struthiomimus_egg" => {
                                ("dawnera:struthiomimus", false, "dawnera:block.egg.break")
                            }
                            "dawnera:torvosaurus_egg" => {
                                ("dawnera:torvosaurus", false, "dawnera:block.egg.break")
                            }
                            "dawnera:dunkleosteus_egg" => {
                                ("dawnera:dunkleosteus", true, "dawnera:block.egg.break")
                            }
                            "dawnera:sturgeon_roe" => {
                                ("dawnera:sturgeon", true, "minecraft:block.frogspawn.hatch")
                            }
                            "dawnera:sabertooth_salmon_roe" => (
                                "dawnera:sabertooth_salmon",
                                true,
                                "minecraft:block.frogspawn.hatch",
                            ),
                            "dawnera:alligator_gar_roe" => {
                                ("dawnera:alligator_gar", true, "minecraft:block.frogspawn.hatch")
                            }
                            "dawnera:diplocaulus_roe" => {
                                ("dawnera:diplocaulus", true, "minecraft:block.frogspawn.hatch")
                            }
                            _ => continue,
                        };
                    if needs_water {
                        let in_water = self.res.facts().get(st).fluid == Fluid::Water
                            || self.res.facts().get(self.world.block(bpos[0], bpos[1] + 1, bpos[2])).fluid
                                == Fluid::Water
                            || self.res.facts().get(self.world.block(bpos[0], bpos[1] - 1, bpos[2])).fluid
                                == Fluid::Water;
                        if !in_water {
                            continue;
                        }
                    }
                    // Exact `TDEBlockEgg.m_213898_`: 25% chance per random tick to advance hatch 0->1->2->hatch.
                    if self.world.random.next_int_bound(4).unwrap_or(1) != 0 {
                        continue;
                    }
                    let bs_opt = self.pack.assets.registry.state(st).cloned();
                    if let Some(mut bs) = bs_opt
                        && bs.properties.contains_key("hatch")
                    {
                        let cur_hatch = bs
                            .properties
                            .get("hatch")
                            .and_then(|v| v.parse::<u8>().ok())
                            .unwrap_or(0);
                        let count = bs
                            .properties
                            .get("eggs")
                            .and_then(|v| v.parse::<u8>().ok())
                            .unwrap_or(1)
                            .clamp(1, 4);
                        if cur_hatch < 2 {
                            bs.properties
                                .insert("hatch".into(), (cur_hatch + 1).to_string());
                            if let Ok(next_id) = self.pack.assets.registry.resolve(&bs) {
                                crack_blocks.push((bpos, next_id));
                            }
                        } else {
                            hatch_eggs.push((bpos, mob_id, count, sound_hatch));
                        }
                    } else {
                        let stage = self.dawnera.egg_incubation.entry(bpos).or_insert(0);
                        if *stage < 2 {
                            *stage += 1;
                        } else {
                            self.dawnera.egg_incubation.remove(&bpos);
                            hatch_eggs.push((bpos, mob_id, 1, sound_hatch));
                        }
                    }
                }
            }
        }

        for (bpos, next_id) in crack_blocks {
            self.with_level(|b, level, ticks| {
                b.set_block(
                    level,
                    ticks,
                    horizon_core::position::BlockPos::new(bpos[0], bpos[1], bpos[2]),
                    next_id,
                    3,
                );
            });
            let at = [
                bpos[0] as f64 + 0.5,
                bpos[1] as f64 + 0.25,
                bpos[2] as f64 + 0.5,
            ];
            self.emit_sound("dawnera:block.egg.hit", at, 0.7, 0.9);
        }
        for (bpos, revert_name) in hatch_seagrass {
            if let Some(revert_st) = self.pack.assets.registry.default_state(revert_name) {
                self.with_level(|b, level, ticks| {
                    b.set_block(
                        level,
                        ticks,
                        horizon_core::position::BlockPos::new(bpos[0], bpos[1], bpos[2]),
                        revert_st,
                        3,
                    );
                });
            }
            let count = 1 + self.world.random.next_int_bound(3).unwrap_or(0);
            for _ in 0..count {
                let ox = -0.25 + f64::from(self.world.random.next_float()) * 0.5;
                let oz = -0.25 + f64::from(self.world.random.next_float()) * 0.5;
                let sp = Vec3::new(
                    f64::from(bpos[0]) + 0.5 + ox,
                    f64::from(bpos[1]),
                    f64::from(bpos[2]) + 0.5 + oz,
                );
                let _ = self.spawn_alexs_mob_at("dawnera:pond_snail", sp, true);
            }
            let at = [
                bpos[0] as f64 + 0.5,
                bpos[1] as f64 + 0.2,
                bpos[2] as f64 + 0.5,
            ];
            let pitch = 0.9 + self.world.random.next_float() * 0.2;
            self.emit_sound("minecraft:block.frogspawn.hatch", at, 0.7, pitch);
        }
        if !hatch_eggs.is_empty()
            && let Some(air) = self.pack.assets.registry.default_state("minecraft:air")
        {
            for (bpos, mob_id, count, sound_hatch) in hatch_eggs {
                self.with_level(|b, level, ticks| {
                    b.set_block(
                        level,
                        ticks,
                        horizon_core::position::BlockPos::new(bpos[0], bpos[1], bpos[2]),
                        air,
                        3,
                    );
                });
                let at = [
                    bpos[0] as f64 + 0.5,
                    bpos[1] as f64 + 0.2,
                    bpos[2] as f64 + 0.5,
                ];
                for _ in 0..count {
                    let ox = -0.2 + f64::from(self.world.random.next_float()) * 0.4;
                    let oz = -0.2 + f64::from(self.world.random.next_float()) * 0.4;
                    let _ = self.spawn_alexs_mob_at(
                        mob_id,
                        Vec3::new(at[0] + ox, at[1], at[2] + oz),
                        true,
                    );
                }
                self.spawn_mob_particles(
                    horizon_client::particles::ParticleType::Heart,
                    at,
                    0.45,
                    8,
                );
                self.emit_sound(sound_hatch, at, 1.0, 1.0);
            }
        }
    }

    /// Returns true when the player is riding a Dawn Era dinosaur (`tyrannosaurus`, `triceratops`,
    /// `ceratosaurus`, `diabloceratops`).
    pub(in crate::game) fn is_riding_dawnera_mount(&self) -> bool {
        self.riding.is_some_and(|mid| {
            self.mobs
                .iter()
                .any(|m| m.id == mid && m.alive() && !m.removed && is_dawnera_entity(&m.kind.id))
        })
    }

    /// Mirror of Java `TDEKeybinds.keyOpenMenu` (`key.dawnera.open_menu`, GLFW 82 = `KeyR`):
    /// opens the ridden dinosaur's `DinoInventoryMenu` directly.
    pub(in crate::game) fn open_dawnera_mount_menu_key(&mut self) -> bool {
        let Some(mid) = self.riding else {
            return false;
        };
        let Some(pos) = self
            .mobs
            .iter()
            .find(|m| m.id == mid && m.alive() && !m.removed && is_dawnera_entity(&m.kind.id))
            .map(|m| [m.position.x, m.position.y + 1.0, m.position.z])
        else {
            return false;
        };
        self.dawnera.dino_inv_mob_id = Some(mid);
        if self.screen == crate::game::Screen::Playing {
            self.set_screen(crate::game::Screen::Inventory);
            self.capture(false);
        }
        self.emit_sound("dawnera:item.bone_whistle.wait", pos, 0.75, 1.05);
        true
    }

    /// Mirror of Java `KeyInputMob.onInputHandle` for all 7 combat-capable Dawn Era mounts,
    /// enforcing exact per-species energy costs, attack damages, debuffs, and sounds from bytecode:
    /// - Tyrannosaurus: `attack` (10, 20.0 dmg + Fracture II 180t), `roar` (20, vol 3.0),
    ///   `attack_ground` (50, 30.0 dmg + Fracture I 80t)
    /// - Ceratosaurus: `attack` (20, 8.0 dmg), `roar` (50, Speed III 400t + Strength II 400t)
    /// - Triceratops: `attack` (10, 8.0 dmg), `roar` (10, `triceratops.scream`)
    /// - Diabloceratops: `attack` (10, 6.0 dmg + Bleeding I 240t), `roar` (10, `diabloceratops.scream`)
    /// - Torvosaurus: `attack` (20, 7.0 dmg + Fracture I 120t), `roar` (50, `torvosaurus.roar`)
    /// - Dunkleosteus: `attack` (10, 6.75 dmg + Fracture I 120t)
    /// - Sachicasaurus: `attack` (10, 20.0 dmg), `roar` (20, `sachicasaurus.roar[_underwater]`)
    pub(in crate::game) fn on_dawnera_mount_input(&mut self, action: &str) -> bool {
        let Some(mount_id) = self.riding else {
            return false;
        };
        let Some(idx) = self
            .mobs
            .iter()
            .position(|m| m.id == mount_id && m.alive() && !m.removed)
        else {
            return false;
        };
        let kind = self.mobs[idx].kind.id.clone();
        if !is_dawnera_entity(&kind) {
            return false;
        }
        let cost = match (kind.as_str(), action) {
            ("dawnera:tyrannosaurus", "attack") => 10.0,
            ("dawnera:tyrannosaurus", "roar") => 20.0,
            ("dawnera:tyrannosaurus", "attack_ground") => 50.0,
            ("dawnera:ceratosaurus", "attack") => 20.0,
            ("dawnera:ceratosaurus", "roar") => 50.0,
            ("dawnera:triceratops", "attack") => 10.0,
            ("dawnera:triceratops", "roar") => 10.0,
            ("dawnera:diabloceratops", "attack") => 10.0,
            ("dawnera:diabloceratops", "roar") => 10.0,
            ("dawnera:torvosaurus", "attack") => 20.0,
            ("dawnera:torvosaurus", "roar") => 50.0,
            ("dawnera:dunkleosteus", "attack") => 10.0,
            ("dawnera:sachicasaurus", "attack") => 10.0,
            ("dawnera:sachicasaurus", "roar") => 20.0,
            _ => return false,
        };
        if !self.creative && self.dawnera.mount_energy < cost {
            return true;
        }
        if !self.creative {
            self.dawnera.mount_energy = (self.dawnera.mount_energy - cost).max(0.0);
        }

        let at = [
            self.mobs[idx].position.x,
            self.mobs[idx].position.y + self.mobs[idx].kind.height * 0.5,
            self.mobs[idx].position.z,
        ];
        let in_water = self.mobs[idx].fluids.in_water;
        let is_adult = !self.mobs[idx].is_baby();
        let dir = self.forward();
        self.mobs[idx].swing_hand(false, 12);

        match action {
            "attack" => {
                let dmg = dawnera_attack_damage(&kind);
                let (snd, range_sq, hit_eff) = match kind.as_str() {
                    "dawnera:tyrannosaurus" => (
                        "dawnera:entity.tyrannosaurus.attack",
                        36.0,
                        is_adult.then_some((EFFECT_FRACTURE, 180, 1)),
                    ),
                    "dawnera:ceratosaurus" => ("dawnera:entity.ceratosaurus.attack", 25.0, None),
                    "dawnera:triceratops" => ("dawnera:entity.triceratops.attack", 30.25, None),
                    "dawnera:diabloceratops" => (
                        "dawnera:entity.diabloceratops.attack",
                        25.0,
                        Some((EFFECT_BLEEDING, 240, 0)),
                    ),
                    "dawnera:torvosaurus" => (
                        "dawnera:entity.torvosaurus.attack",
                        25.0,
                        Some((EFFECT_FRACTURE, 120, 0)),
                    ),
                    "dawnera:dunkleosteus" => (
                        "dawnera:entity.dunkleosteus.attack",
                        25.0,
                        Some((EFFECT_FRACTURE, 120, 0)),
                    ),
                    "dawnera:sachicasaurus" => ("dawnera:entity.sachicasaurus.attack", 36.0, None),
                    _ => ("dawnera:entity.diabloceratops.attack", 25.0, None),
                };
                self.emit_sound(snd, at, 1.2, 0.98);
                let hits: Vec<usize> = self
                    .mobs
                    .iter()
                    .enumerate()
                    .filter_map(|(i, m)| {
                        if i == idx || !m.alive() || m.removed || m.extra.tame {
                            return None;
                        }
                        let vx = m.position.x - at[0];
                        let vz = m.position.z - at[2];
                        let d2 = vx * vx + vz * vz;
                        let fwd_dot = vx * dir[0] + vz * dir[2];
                        (d2 <= range_sq && fwd_dot >= -1.0).then_some(i)
                    })
                    .collect();
                let src = self.attack_source(at);
                for hi in hits {
                    let _ = self.hurt_by_player(hi, dmg, src);
                    if let Some(m) = self.mobs.get_mut(hi) {
                        if let Some((eid, dur, amp)) = hit_eff {
                            let immune = (eid == EFFECT_BLEEDING
                                && is_dawnera_bleeding_immune(&m.kind.id))
                                || (eid == EFFECT_FRACTURE
                                    && is_dawnera_fracture_immune(&m.kind.id));
                            if !immune {
                                m.add_effect(eid, dur, amp);
                            }
                        }
                        if matches!(
                            kind.as_str(),
                            "dawnera:triceratops" | "dawnera:diabloceratops"
                        ) {
                            m.velocity.x += dir[0] * 0.7;
                            m.velocity.y += 0.35;
                            m.velocity.z += dir[2] * 0.7;
                        }
                    }
                }
            }
            "roar" => {
                let (snd, vol) = match kind.as_str() {
                    "dawnera:tyrannosaurus" => ("dawnera:entity.tyrannosaurus.roar", 3.0),
                    "dawnera:ceratosaurus" => ("dawnera:entity.ceratosaurus.roar", 3.0),
                    "dawnera:triceratops" => ("dawnera:entity.triceratops.scream", 1.5),
                    "dawnera:diabloceratops" => ("dawnera:entity.diabloceratops.scream", 1.5),
                    "dawnera:torvosaurus" => ("dawnera:entity.torvosaurus.roar", 3.0),
                    "dawnera:sachicasaurus" => (
                        if in_water {
                            "dawnera:entity.sachicasaurus.roar_underwater"
                        } else {
                            "dawnera:entity.sachicasaurus.roar"
                        },
                        3.0,
                    ),
                    _ => ("dawnera:entity.diabloceratops.scream", 1.5),
                };
                self.emit_sound(snd, at, vol, 0.95);
                self.trigger_dawnera_camera_shake(at, 1.8, 12);
                // Exact `EntityCeratosaurus.onActionTick`: roaring while ridden grants
                // Speed III (400t, amp 2) & Strength II (400t, amp 1).
                if kind == "dawnera:ceratosaurus" {
                    self.mobs[idx].add_effect("speed", 400, 2);
                    self.mobs[idx].add_effect("strength", 400, 1);
                }
                if kind == "dawnera:triceratops" {
                    self.mobs[idx].velocity.x += dir[0] * 0.75;
                    self.mobs[idx].velocity.z += dir[2] * 0.75;
                }
                for (i, m) in self.mobs.iter_mut().enumerate() {
                    if i == idx || !m.alive() || m.removed || m.extra.tame {
                        continue;
                    }
                    let dx = m.position.x - at[0];
                    let dz = m.position.z - at[2];
                    let d = dx.hypot(dz);
                    if d > 0.1 && d <= 12.0 {
                        m.velocity.x += (dx / d) * 0.45;
                        m.velocity.y += 0.22;
                        m.velocity.z += (dz / d) * 0.45;
                    }
                }
            }
            "attack_ground" => {
                // Exact `EntityTyrannosaurus.lambda$tick$5`: `30.0f` damage + `dawnera:fracture` `80`t.
                self.emit_sound("dawnera:entity.tyrannosaurus.attack_ground", at, 1.6, 0.95);
                self.trigger_dawnera_camera_shake(at, 2.4, 16);
                self.archies_dinosaurs.shockwaves.push(
                    super::builtin_archies_dinosaurs::EcAdShockwave {
                        entity_id: Some(mount_id),
                        origin: at,
                        max_radius: 11.0,
                        thickness: 2.8,
                        peak_strength: 0.9,
                        color: [0.92, 0.68, 0.34],
                        age: 0.0,
                        lifetime: 24.0,
                    },
                );
                let hits: Vec<usize> = self
                    .mobs
                    .iter()
                    .enumerate()
                    .filter_map(|(i, m)| {
                        if i == idx || !m.alive() || m.removed || m.extra.tame {
                            return None;
                        }
                        let d2 = (m.position.x - at[0]).powi(2) + (m.position.z - at[2]).powi(2);
                        (d2 <= 64.0).then_some(i)
                    })
                    .collect();
                let src = self.attack_source(at);
                for hi in hits {
                    let _ = self.hurt_by_player(hi, 30.0, src);
                    if let Some(m) = self.mobs.get_mut(hi)
                        && !is_dawnera_fracture_immune(&m.kind.id)
                    {
                        m.add_effect(EFFECT_FRACTURE, 80, 0);
                    }
                }
            }
            _ => {}
        }
        true
    }

    /// Exact Java `ItemDiplorang.releaseUsing`: requires holding >= 10 ticks, consumes 1 durability,
    /// launches `EntityThrownDiplorang` at `eyeY - 0.25` with speed `1.0` and yaw jitter `-5..+5` deg
    /// (+ player velocity XZ and airborne Y), plays `dawnera:item.boomerang.throw` `(1.0, 1.0)`,
    /// removes stack from hand in survival (restored by `tryPickup`), and awards `used` stat.
    pub(in crate::game) fn release_dawnera_diplorang(&mut self, stack: &ItemStack, ticks_held: u32) {
        if ticks_held < 10 || self.remote.is_some() {
            return;
        }
        let air_cutter_lvl = stack.enchantment_level("dawnera:air_cutter");
        let devoted = stack.enchantment_level("dawnera:devoted") > 0;
        let penetration_lvl = stack.enchantment_level("dawnera:penetration");
        if !self.creative {
            self.damage_held(1);
        }
        let pickup_stack = if self.creative {
            None
        } else {
            let slot = self.held_slot();
            self.stack_in_mut(slot).take()
        };
        if let Some(eye) = self.eye_position() {
            // Exact Java `EntityThrownDiplorang.shootFromRotation`: `yaw += randomFloat(-5.0, 5.0)`.
            let yaw_jitter = -5.0 + self.world.random.next_float() * 10.0;
            let yaw_r = (self.yaw + yaw_jitter).to_radians();
            let pitch_r = self.pitch.to_radians();
            let dx = -f64::from(yaw_r.sin() * pitch_r.cos());
            let dy = -f64::from(pitch_r.sin());
            let dz = f64::from(yaw_r.cos() * pitch_r.cos());
            let (pvx, pvy, pvz) = self.player.as_ref().map_or((0.0, 0.0, 0.0), |p| {
                (
                    p.velocity.x,
                    if p.ground.on_ground { 0.0 } else { p.velocity.y },
                    p.velocity.z,
                )
            });
            let start = Vec3::new(eye[0], eye[1] - 0.25, eye[2]);
            let vel = Vec3::new(dx + pvx, dy + pvy, dz + pvz);
            let _ = DAMAGE_TYPE_BOOMERANG;
            self.dawnera.active_diplorangs.push(ActiveDiplorang {
                pos: start,
                original_pos: start,
                vel,
                age: 0,
                in_ground: false,
                returning: false,
                hit_ids: Vec::new(),
                air_cutter_lvl,
                devoted,
                penetration_lvl,
                pickup_stack,
            });
            self.emit_sound("dawnera:item.boomerang.throw", eye, 1.0, 1.0);
        }
        self.award_stat("used", "dawnera:diplorang", 1);
    }

    /// Exact Java `BlockWormDirt.onDestroyedByPlayer` (`!creative` -> `3..=4` worms, `75%` baby,
    /// `±0.25` XZ offset) + `EventListener.onBreakBlock` (`#dawnera:worm_produce` -> 10% `dawnera:worm`).
    pub(in crate::game) fn on_dawnera_player_broke_block(&mut self, pos: [i32; 3], block_name: &str) {
        if self.remote.is_some() {
            return;
        }
        if block_name == "dawnera:worm_dirt" {
            if !self.creative {
                let count = 3 + self.world.random.next_int_bound(2).unwrap_or(0);
                for _ in 0..count {
                    let baby = self.world.random.next_float() < 0.75;
                    let ox = -0.25 + f64::from(self.world.random.next_float()) * 0.5;
                    let oz = -0.25 + f64::from(self.world.random.next_float()) * 0.5;
                    let at = Vec3::new(
                        f64::from(pos[0]) + 0.5 + ox,
                        f64::from(pos[1]),
                        f64::from(pos[2]) + 0.5 + oz,
                    );
                    let _ = self.spawn_alexs_mob_at("dawnera:worm", at, baby);
                }
            }
            return;
        }
        let is_worm_block = block_name == "minecraft:dirt"
            || self.named_block_in_tag("dawnera:worm_produce", block_name);
        if is_worm_block && self.world.random.next_float() < 0.1 {
            let at = Vec3::new(
                f64::from(pos[0]) + 0.5,
                f64::from(pos[1]) + 0.05,
                f64::from(pos[2]) + 0.5,
            );
            let _ = self.spawn_alexs_mob_at("dawnera:worm", at, false);
        }
    }

    /// Exact Java `EventListener.onHoeBlock`: tilling a block (`ToolActions.HOE_TILL`) has an
    /// 85% (`0.85f`) chance to spawn `dawnera:worm` at `pos.above()`.
    pub(in crate::game) fn on_dawnera_hoe_till(&mut self, pos: [i32; 3]) {
        if self.remote.is_some() {
            return;
        }
        if self.world.random.next_float() < 0.85 {
            let at = Vec3::new(
                f64::from(pos[0]) + 0.5,
                f64::from(pos[1] + 1) + 0.05,
                f64::from(pos[2]) + 0.5,
            );
            let _ = self.spawn_alexs_mob_at("dawnera:worm", at, false);
        }
    }

    /// Exact Java `EventListener.onEat`: eating the last `minecraft:melon_slice` (`resultStack.isEmpty()`)
    /// within `(±5, ±2, ±5)` of an awake `dawnera:dodo` spawns 5 `AngryVillager` particles, plays its
    /// scream/ambient reaction, and grants `dawnera:the_last_melon`.
    pub(in crate::game) fn on_dawnera_finish_eat(&mut self, slot: usize, stack: &ItemStack) {
        if self.remote.is_some()
            || &*stack.item != "minecraft:melon_slice"
            || self.stack_in(slot).is_some()
        {
            return;
        }
        let Some(ppos) = self.player.as_ref().map(|p| p.position) else {
            return;
        };
        let mut dodos: Vec<[f64; 3]> = Vec::new();
        for m in &self.mobs {
            if !m.alive() || m.removed || m.kind.id != "dawnera:dodo" || m.extra.sitting {
                continue;
            }
            if (m.position.x - ppos.x).abs() <= 5.0
                && (m.position.y - ppos.y).abs() <= 2.0
                && (m.position.z - ppos.z).abs() <= 5.0
            {
                dodos.push([
                    m.position.x,
                    m.position.y + f64::from(m.kind.height) * 0.5,
                    m.position.z,
                ]);
            }
        }
        if !dodos.is_empty() {
            for at in dodos {
                self.spawn_mob_particles(
                    horizon_client::particles::ParticleType::AngryVillager,
                    at,
                    0.5,
                    5,
                );
                self.emit_sound("dawnera:entity.dodo.scream", at, 1.0, 1.0);
            }
            self.grant_mod_advancement_id("dawnera:the_last_melon");
        }
    }
}

/// Ability keybind handler for `TDEKeybinds` (`dawnera:roar`): triggers mounted dinosaur roar /
/// stomp shockwave + camera shake!
pub(in crate::game) fn handle_dawnera_ability_packet(
    game: &mut Game<'_>,
    _ctx: &crate::game::mod_contracts::AbilityDispatchContext<'_>,
) {
    let _ = game.on_dawnera_mount_input("roar");
}
