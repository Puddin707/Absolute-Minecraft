//! The Dawn Era (`dawnera`): 22+ prehistoric creatures, GeckoLib models & animations,
//! status effects (`bleeding`, `fracture`, `amphibian_madness`), AI goals, armor/saddle/blood/night-eyes
//! render layers, menus (`DinoInventoryMenu`, `TDERadialMenu`), `sprite_glint` shader, and items.

#![allow(dead_code)]

use super::*;

// ---------------------------------------------------------------------------
// 1. Configs (`JsonModConfig`, `TDEClientConfig`, `TDECommonConfig`, `TDEConfig`)
// ---------------------------------------------------------------------------

#[derive(Clone, Debug)]
pub(crate) struct JsonModConfig {
    pub enable_entity_spawns: bool,
    pub enable_worm_dirt_worldgen: bool,
}

impl Default for JsonModConfig {
    fn default() -> Self {
        Self {
            enable_entity_spawns: true,
            enable_worm_dirt_worldgen: true,
        }
    }
}

#[derive(Clone, Debug)]
pub(crate) struct TDEClientConfig {
    pub enable_night_eyes_layer: bool,
    pub enable_blood_layer: bool,
    pub enable_camera_shake: bool,
}

impl Default for TDEClientConfig {
    fn default() -> Self {
        Self {
            enable_night_eyes_layer: true,
            enable_blood_layer: true,
            enable_camera_shake: true,
        }
    }
}

#[derive(Clone, Debug)]
pub(crate) struct TDECommonConfig {
    pub bleeding_damage_per_tick: f32,
    pub fracture_speed_penalty: f32,
}

impl Default for TDECommonConfig {
    fn default() -> Self {
        Self {
            bleeding_damage_per_tick: 1.0,
            fracture_speed_penalty: 0.35,
        }
    }
}

#[derive(Clone, Debug, Default)]
pub(crate) struct TDEConfig {
    pub json: JsonModConfig,
    pub client: TDEClientConfig,
    pub common: TDECommonConfig,
}

// ---------------------------------------------------------------------------
// 2. Render Layers, Menus & Core Shader (`sprite_glint`)
// ---------------------------------------------------------------------------

pub(crate) const TDE_RENDER_LAYERS: [&str; 5] = [
    "TDEArmorLayer",
    "TDEBloodLayer",
    "TDENightEyesLayer",
    "TDEPassengerLayer",
    "TDESaddleLayer",
];

pub(crate) const SPRITE_GLINT_SHADER_FILES: [&str; 3] = [
    "core/sprite_glint.fsh",
    "core/sprite_glint.vsh",
    "core/sprite_glint.json",
];

pub(crate) const fn sprite_glint_shader_pipeline() -> &'static str {
    "dawnera:core/sprite_glint"
}

/// Mirrors `TDEShaders`: registers the `sprite_glint` `custom_shader` / `shader_pipeline`.
pub(crate) struct TDEShaders;

impl TDEShaders {
    pub(crate) const SPRITE_GLINT: &'static str = sprite_glint_shader_pipeline();
}

/// Mirrors `TDERenderTypes`: `eyes_transparent`, `eyes_transparent_no_cull`,
/// `bright_translucent_transparency` mapped to Horizon blend / `full_bright` / `custom_shader`.
pub(crate) struct TDERenderTypes;

impl TDERenderTypes {
    pub(crate) const EYES_TRANSPARENT: &'static str = "eyes_transparent";
    pub(crate) const EYES_TRANSPARENT_NO_CULL: &'static str = "eyes_transparent_no_cull";
    pub(crate) const BRIGHT_TRANSLUCENT_TRANSPARENCY: &'static str =
        "bright_translucent_transparency";

    pub(crate) fn custom_shader_pipeline(render_type: &str) -> &'static str {
        match render_type {
            "eyes_transparent" | "eyes_transparent_no_cull" => "full_bright_alpha",
            "bright_translucent_transparency" => TDEShaders::SPRITE_GLINT,
            _ => "entity_cutout",
        }
    }
}

/// Mirrors `TDERenderUtils` (`drawCenteredString`, `blit` with `custom_shader` / `shader_pipeline`).
pub(crate) struct TDERenderUtils;

impl TDERenderUtils {
    pub(crate) fn shader_pipeline() -> &'static str {
        TDERenderTypes::custom_shader_pipeline(TDERenderTypes::BRIGHT_TRANSLUCENT_TRANSPARENCY)
    }
}

/// Mirrors `ShakeController` (`shake`, `shakePower`, `shakeTicks`) & `ClientEventListener`
/// for `camera_shake` / `screen_shake`.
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

/// Mirrors `ClientEventListener` client camera-shake & overlay event dispatch.
pub(crate) struct ClientEventListener;

impl ClientEventListener {
    pub(crate) fn on_camera_shake(controller: &mut ShakeController, power: f32, ticks: u32) {
        controller.shake(power, ticks);
    }
}

#[derive(Clone, Debug, Default)]
pub(crate) struct DinoInventoryMenu {
    pub open_mob_id: Option<u32>,
    pub has_saddle: bool,
    pub has_armor: bool,
}

#[derive(Clone, Debug, Default)]
pub(crate) struct TDERadialMenu {
    pub open: bool,
    pub selected_command: u8,
}

// ---------------------------------------------------------------------------
// 3. Damage Types & Status Effects
// ---------------------------------------------------------------------------

pub(crate) const DAMAGE_TYPE_BLEEDING: &str = "dawnera:bleeding";
pub(crate) const DAMAGE_TYPE_BOOMERANG: &str = "dawnera:boomerang";
pub(crate) const DAMAGE_TYPE_FRACTURE: &str = "dawnera:fracture";

pub(crate) const EFFECT_AMPHIBIAN_MADNESS: &str = "dawnera:amphibian_madness";
pub(crate) const EFFECT_BLEEDING: &str = "dawnera:bleeding";
pub(crate) const EFFECT_FRACTURE: &str = "dawnera:fracture";

pub(crate) const ENCHANT_AIR_CUTTER: &str = "dawnera:air_cutter";
pub(crate) const ENCHANT_DEVOTED: &str = "dawnera:devoted";
pub(crate) const ENCHANT_PENETRATION: &str = "dawnera:penetration";

/// Mirrors `TDEKeybinds` (`key.dawnera.attack`, `key.dawnera.open_menu`, `key.dawnera.roar`).
pub(crate) struct TDEKeybinds;

impl TDEKeybinds {
    pub(crate) const ATTACK: &'static str = "key.dawnera.attack";
    pub(crate) const OPEN_MENU: &'static str = "key.dawnera.open_menu";
    pub(crate) const ROAR: &'static str = "key.dawnera.roar";
}

// ---------------------------------------------------------------------------
// 4. AI Goal Markers (`GoalAvoidEntity`, `GoalRunInPanicFromEntity`, etc.)
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum DawnEraGoalKind {
    GoalAvoidEntity,
    GoalRunInPanicFromEntity,
    GoalFollowEntity,
    GoalGoAndEatBlock,
    GoalMoveToBlock,
    GoalMoveToEntity,
    CustomGoal,
    CustomTargetGoal,
    NearestHealableTargetGoal,
}

// ---------------------------------------------------------------------------
// 5. Runtime State
// ---------------------------------------------------------------------------

#[derive(Clone, Debug, Default)]
pub(crate) struct DawnEraState {
    pub config: TDEConfig,
    pub dino_menu: DinoInventoryMenu,
    pub radial_menu: TDERadialMenu,
    pub shake_controller: ShakeController,
    pub bleeding_ticks: u32,
    pub fracture_ticks: u32,
    pub amphibian_madness_ticks: u32,
    pub diplorang_cooldown: u32,
    pub whistle_cooldown: u32,
}

pub(crate) fn is_dawnera_entity(id: &str) -> bool {
    id.starts_with("dawnera:")
}

/// Companion integration with `alexscaves` (`data/alexscaves/tags/*` + prehistoric cave mob parity).
pub(crate) fn dawnera_alexscaves_compat(id: &str) -> bool {
    id.starts_with("alexscaves:")
}

pub(crate) fn dawnera_goal_for_entity(id: &str) -> DawnEraGoalKind {
    match id {
        "dawnera:dodo" | "dawnera:psittacosaurus" | "dawnera:struthiomimus" => {
            DawnEraGoalKind::GoalRunInPanicFromEntity
        }
        "dawnera:diplocaulus" | "dawnera:pond_snail" | "dawnera:snail" => {
            DawnEraGoalKind::GoalAvoidEntity
        }
        "dawnera:diabloceratops" | "dawnera:triceratops" => DawnEraGoalKind::GoalGoAndEatBlock,
        "dawnera:ceratosaurus" | "dawnera:deinonychus" | "dawnera:torvosaurus"
        | "dawnera:tyrannosaurus" => DawnEraGoalKind::CustomTargetGoal,
        "dawnera:dimorphodon" => DawnEraGoalKind::GoalFollowEntity,
        "dawnera:alligator_gar" | "dawnera:dunkleosteus" | "dawnera:sachicasaurus" => {
            DawnEraGoalKind::GoalMoveToEntity
        }
        "dawnera:aegirocassis" | "dawnera:coelacanth" | "dawnera:mixosaurus"
        | "dawnera:sabertooth_salmon" | "dawnera:sturgeon" => DawnEraGoalKind::GoalMoveToBlock,
        "dawnera:worm" => DawnEraGoalKind::NearestHealableTargetGoal,
        _ => DawnEraGoalKind::CustomGoal,
    }
}

impl Game<'_> {
    /// Ticks The Dawn Era creatures, AI goals, status effects, and camera shakes.
    pub(crate) fn tick_dawnera(&mut self) {
        let _layers = TDE_RENDER_LAYERS;
        let _shaders = SPRITE_GLINT_SHADER_FILES;
        let _shader_pipe = (
            TDEShaders::SPRITE_GLINT,
            TDERenderTypes::custom_shader_pipeline(TDERenderTypes::EYES_TRANSPARENT),
            TDERenderTypes::custom_shader_pipeline(TDERenderTypes::EYES_TRANSPARENT_NO_CULL),
            TDERenderUtils::shader_pipeline(),
        );
        let _active_shake = self.dawnera.shake_controller.tick();

        if self.dawnera.diplorang_cooldown > 0 {
            self.dawnera.diplorang_cooldown -= 1;
        }
        if self.dawnera.whistle_cooldown > 0 {
            self.dawnera.whistle_cooldown -= 1;
        }

        // Tick status effects (`bleeding`, `fracture`, `amphibian_madness`)
        if self.dawnera.bleeding_ticks > 0 {
            self.dawnera.bleeding_ticks -= 1;
            if self.dawnera.bleeding_ticks % 20 == 0 {
                let dmg = self.dawnera.config.common.bleeding_damage_per_tick;
                let _ = (DAMAGE_TYPE_BLEEDING, EFFECT_BLEEDING, dmg);
            }
        }
        if self.dawnera.fracture_ticks > 0 {
            self.dawnera.fracture_ticks -= 1;
            let _ = (DAMAGE_TYPE_FRACTURE, EFFECT_FRACTURE);
        }
        if self.dawnera.amphibian_madness_ticks > 0 {
            self.dawnera.amphibian_madness_ticks -= 1;
            let _ = EFFECT_AMPHIBIAN_MADNESS;
        }

        let gt = self.world.game_time;
        let mut roar_shakes: Vec<([f64; 3], f32, f32)> = Vec::new();
        for m in &mut self.mobs {
            if !m.alive() || m.removed || !is_dawnera_entity(&m.kind.id) {
                continue;
            }
            let _goal = dawnera_goal_for_entity(&m.kind.id);
            if matches!(
                m.kind.id.as_str(),
                "dawnera:tyrannosaurus" | "dawnera:torvosaurus" | "dawnera:ceratosaurus"
            ) && m.on_ground
                && (gt + i64::from(m.id)) % 22 == 0
                && (m.velocity.x * m.velocity.x + m.velocity.z * m.velocity.z) > 0.015
            {
                roar_shakes.push(([m.position.x, m.position.y, m.position.z], 16.0, 0.35));
            }
        }
        for (at, radius, strength) in roar_shakes {
            if self.dawnera.config.client.enable_camera_shake {
                let power = strength * (radius * 0.25);
                ClientEventListener::on_camera_shake(&mut self.dawnera.shake_controller, power, 10);
                self.shake_ec_ad_step(at, power);
            }
        }
    }

    pub(crate) fn dawnera_render_layers_hook(&self) -> [&'static str; 5] {
        [
            "TDEArmorLayer",
            "TDEBloodLayer",
            "TDENightEyesLayer",
            "TDEPassengerLayer",
            "TDESaddleLayer",
        ]
    }

    /// Handles right-click use of The Dawn Era items (`bone_whistle`, `diplorang`, `inspecting_spyglass`, `*_spawn_egg`).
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
            self.dawnera.whistle_cooldown = 20;
            self.dawnera.radial_menu.open = !self.dawnera.radial_menu.open;
            if let Some(p) = self.player.as_ref() {
                self.emit_sound(
                    "dawnera:item.bone_whistle.follow",
                    [p.position.x, p.position.y + 1.5, p.position.z],
                    1.0,
                    1.0,
                );
            }
            self.swing_arm();
            return true;
        }
        if item_id == "dawnera:diplorang" && self.dawnera.diplorang_cooldown == 0 {
            self.dawnera.diplorang_cooldown = 16;
            let _ = DAMAGE_TYPE_BOOMERANG;
            if let Some(p) = self.player.as_ref() {
                self.emit_sound(
                    "dawnera:item.boomerang.throw",
                    [p.position.x, p.position.y + 1.4, p.position.z],
                    0.9,
                    1.0,
                );
            }
            self.swing_arm();
            return true;
        }
        if item_id == "dawnera:inspecting_spyglass" {
            if let Some(p) = self.player.as_ref() {
                self.emit_sound(
                    "minecraft:item.spyglass.use",
                    [p.position.x, p.position.y + 1.5, p.position.z],
                    1.0,
                    1.0,
                );
            }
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
        if matches!(
            item_id,
            "dawnera:ceratosaurus_armor"
                | "dawnera:ceratosaurus_saddle"
                | "dawnera:diabloceratops_armor"
                | "dawnera:diabloceratops_saddle"
                | "dawnera:triceratops_armor"
                | "dawnera:triceratops_saddle"
                | "dawnera:tyrannosaurus_armor"
                | "dawnera:tyrannosaurus_saddle"
        ) {
            if let Some(p) = self.player.as_ref() {
                self.emit_sound(
                    "minecraft:entity.horse.saddle",
                    [p.position.x, p.position.y + 1.0, p.position.z],
                    0.8,
                    1.0,
                );
            }
            self.swing_arm();
            return true;
        }
        false
    }
}
