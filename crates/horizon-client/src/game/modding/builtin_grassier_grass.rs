//! Built-in runtime port of **Grassier Grass** (`grassiergrass` 1.4.5+mc26.3 by leonardoinc22).
//!
//! Ports the audited Java shader constants, noise texture sampling, Voronoi clump field, entity
//! interaction trail grid, cubic-Bézier blade spine, flower companion layout, drifting wind-blade
//! particles, `/grassiergrass` commands, and 3-tab configuration screen. Wind scroll, trail and
//! particle spawning follow `GrassRenderPass.prepare` per rendered frame; particle motion follows
//! the client's `ParticleEngine` tick. It is not full Java
//! parity yet: per-section GPU-buffer retention/precise lifecycle, original-plant
//! visibility/sway, Sodium Config API and Iris integration are recorded as known gaps in
//! `tools/studio/runtime_port_contracts.json`. The live path draws GPU-baked blade sections
//! outside the 18-block CPU fallback ring; the GPU cache currently aggregates them into one
//! dynamic buffer and re-uploads it each frame.
//! - `GrassConfig` & `FabricConfig` (`<game_dir>/config/grassier-grass.json`)
//! - `GrassHueNoise` (`assets/grassiergrass/textures/effect/grainy.png`)
//! - `GrassClumpField` (`assets/grassiergrass/textures/effect/noise.png`)
//! - `GrassTrailField` (`128x128` world-locked `48.0`-block ring buffer)
//! - `GrassShaderUniforms` (`GrassInfoUniform` in `horizon_client::gfx::grass_blades`)
//! - `GrassGeometry` + `GrassSectionBuilder` + `HiddenGrass` + `FlowerDensity`
//! - `GrassWindParticles` + `GrassBladeParticle` (`grassiergrass:entity/wind_blade`)
//! - `GrassCommandService` (`/grassiergrass ...`) & `GrassierGrassConfigScreen`

use super::Game;
use horizon_client::gfx::grass_blades::GrassInfoUniform;
use horizon_client::hud::{HudBatch, rgba};
use horizon_client::mesher::Vertex;
use horizon_client::text::Text;
use horizon_core::random::{LegacyRandom, RandomSource};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;
use std::f32::consts::TAU;
use std::path::PathBuf;
use std::sync::OnceLock;

// === Exact Java constants from GrassConfig, GrassGeometry, GrassTrailField, GrassShaderUniforms, grass_blades.vsh ===

pub(crate) const DEFAULT_BLADES_PER_BLOCK: u32 = 64;
pub(crate) const DEFAULT_GRASS_SPARSITY: f32 = 0.1;
pub(crate) const DEFAULT_BLADE_HEIGHT: f32 = 0.3;
pub(crate) const DEFAULT_HEIGHT_VARIATION: f32 = 1.35;
pub(crate) const DEFAULT_BLADE_WIDTH: f32 = 0.95;
pub(crate) const DEFAULT_RENDER_RADIUS: u32 = 160;
pub(crate) const MAX_RENDER_RADIUS: u32 = 160;
pub(crate) const DEFAULT_DYNAMIC_WIND_SPEED_LIMIT: f32 = 0.8;
pub(crate) const DEFAULT_BLADE_HUE_JITTER_DEGREES: f32 = 8.0;
pub(crate) const MAX_BLADE_HUE_JITTER_DEGREES: f32 = 30.0;
pub(crate) const DEFAULT_BLADE_GRADIENT_BOTTOM: f32 = 0.8;
pub(crate) const DEFAULT_BLADE_GRADIENT_TOP: f32 = 1.0;
pub(crate) const DEFAULT_BLADE_GRADIENT_CURVE: f32 = 1.9;
pub(crate) const MAX_WIND_SPEED: u32 = 500;
pub(crate) const DYNAMIC_WIND_MIN_SPEED: f32 = 70.0;
pub(crate) const DYNAMIC_WIND_MAX_SPEED: f32 = 110.0;

const DYNAMIC_WIND_DIRECTION_DRIFT_DEGREES: f32 = 80.0;
const DYNAMIC_WIND_DIRECTION_DRIFT_SPEED: f64 = 0.0025;
const DYNAMIC_WIND_INTENSITY_DRIFT_SPEED: f64 = 0.0035;

const NOISE_WORLD_TILE_BLOCKS: f32 = 32.0;
const HUE_TILE_BLOCKS: f32 = 96.0;
const HUE_VARIATION_RANGE: f32 = 0.04;

const TRAIL_TEXTURE_SIZE: usize = 128;
const TRAIL_WORLD_SIZE: f64 = 48.0;
const TRAIL_CELL_SIZE: f64 = 0.375;
const TRAIL_STAMP_RADIUS: f32 = 0.5;
const TRAIL_STAMP_STRENGTH: f32 = 0.72;
const TRAIL_RECOVERY_PER_FRAME: f32 = 0.997;
const TRAIL_REFERENCE_ENTITY_WIDTH: f32 = 0.6;
const TRAIL_MIN_FOOTPRINT_SCALE: f32 = 0.35;
const TRAIL_MAX_FOOTPRINT_SCALE: f32 = 4.0;
const TRAIL_VERTICAL_REACH: f64 = 1.0;
const TRAIL_MAX_SURFACE_GAP: f64 = 1.15;
const TRAIL_SHADER_STRENGTH: f32 = 0.45;

const NOISE_SCALE: f32 = 0.8;
const DEFAULT_NOISE_SCROLL_SPEED: f32 = 0.005;
const WIND_FLUTTER_IDLE_SPEED: f32 = 0.1;
const WIND_FLUTTER_ACTIVE_SPEED: f32 = 0.24;
const WIND_FLUTTER_WRAP: f32 = 402.12387;
const PLANT_BOB_SPEED: f32 = 0.5;

const MAX_WIND_INTENSITY: f32 = 5.0;
const MAX_ROTATION_RADIANS: f32 = 1.05;
const BEND_AMOUNT: f32 = 0.1;
const BEND_LOWER_CONTROL_HEIGHT: f32 = 0.45;
const BEND_UPPER_CONTROL_HEIGHT: f32 = 0.82;
const BEND_UPPER_CONTROL_FRACTION: f32 = 0.22;
const WIND_CURVE_ROTATION: f32 = 0.4;
const WIND_CURVE_PEAK_ROTATION: f32 = 0.52;
const WIND_CURVE_LOWER_ROTATION_FRACTION: f32 = 0.30;
const WIND_CURVE_UPPER_ROTATION_FRACTION: f32 = 0.72;
const REST_CURVE_ROTATION_MIN: f32 = -0.52;
const REST_CURVE_ROTATION_MAX: f32 = 0.52;
const REST_CURVE_FADE_END: f32 = 0.35;
const FLUTTER_SPEED_STEPS: f32 = 64.0;
const FLUTTER_SPEED_MIN_STEP: f32 = 58.0;
const FLUTTER_SPEED_MAX_STEP: f32 = 70.0;
const TRAIL_FLUTTER_SUPPRESSION: f32 = 1.0;

const HEIGHT_NOISE_CONTRAST: f32 = 1.35;
const HEIGHT_NOISE_BIAS: f32 = 0.5;
const HEIGHT_NOISE_SHORT_MULTIPLIER: f32 = 0.1;
const HEIGHT_NOISE_TALL_MULTIPLIER: f32 = 1.28;
const REGIONAL_LENGTH_FRACTION: f32 = 0.59;
const DEFAULT_ANIMATION_BLADE_LENGTH: f32 = 0.5075;
const TALL_PLANT_LENGTH_MULTIPLIER: f32 = 3.0;
const SEGMENTED_HEIGHT_MULTIPLIER: f32 = 1.45;
const MIN_BLADE_LENGTH: f32 = 0.02;
const PER_BLADE_HEIGHT_MIN: f32 = 0.88;
const PER_BLADE_HEIGHT_MAX: f32 = 1.14;
const PER_BLADE_WIDTH_COMPENSATION: f32 = 0.12;
const CLUMP_WIDTH_MIN: f32 = 0.92;
const CLUMP_WIDTH_MAX: f32 = 1.08;
const CLUMP_COORD_SCALE: f32 = 2.0;
const CLUMP_LEAN_COHESION: f32 = 0.42;
const CLUMP_REST_COHESION: f32 = 0.55;
const CLUMP_INWARD_ROTATION: f32 = 0.21;
const CLUMP_INWARD_DISTANCE_CURVE: f32 = 0.55;
const RANDOM_PRIORITY_SHARE: f32 = 0.15;
const GRASS_LOD_DISTANCE: [f32; 3] = [32.0, 80.0, 128.0];
const GRASS_LOD_DENSITY: [f32; 4] = [1.0, 0.6, 0.35, 0.2];

const SEGMENT_MAX_COUNT: f32 = 4.0;
const SEGMENT_MIN_BAND_HEIGHT: f32 = 0.14;
const SEGMENT_BAND_VARIANTS: f32 = 8.0;

const BAKED_BASE_WIDTH: f32 = 0.040;
const BAKED_MIDDLE_WIDTH: f32 = 0.050;
const BAKED_TIP_WIDTH: f32 = 0.013;
const BAKED_SEGMENTED_WIDTH: f32 = 0.050;
const TAPERED_WIDTH_SCALE: f32 = 0.8947368;
const CAMERA_FACE_STRENGTH: f32 = 0.38;
const CAMERA_FACE_START_DISTANCE: f32 = 2.0;
const CAMERA_FACE_END_DISTANCE: f32 = 42.0;
const CAMERA_FACE_MIN_HEIGHT: f32 = 0.08;
const LEAN_RESPONSE_MIN: f32 = 0.3;
const LEAN_RESPONSE_MAX: f32 = 0.58;
const TRAIL_WIND_SUPPRESSION: f32 = 0.95;
const TRAIL_CURVE_SUPPRESSION: f32 = 0.9;
const WAVE_DARK_MULTIPLIER: f32 = 0.85;
const WAVE_BRIGHT_MULTIPLIER: f32 = 1.0;
const COLOR_WAVE_CONTRAST: f32 = 1.0;
const COLOR_WAVE_BIAS: f32 = 0.5;
const COLOR_WAVE_SOFTNESS: f32 = 0.0;
const TAPERED_GRADIENT_BASE_SCALE: f32 = 0.75;

// GrassWindParticles constants
const WIND_PARTICLE_SPAWN_INTERVAL_TICKS: i64 = 3;
const WIND_PARTICLE_MAX_ATTEMPTS: usize = 8;
const WIND_PARTICLE_HORIZONTAL_RADIUS: i32 = 16;
const WIND_PARTICLE_BLADE_SIZE: f32 = 0.2;
const WIND_PARTICLE_MIN_WIND_SPEED: f32 = 20.0;
const WIND_PARTICLE_GLIDE_SPEED: f32 = 0.32;
const WIND_PARTICLE_LIFETIME_BASE: u32 = 10;
const WIND_PARTICLE_LIFETIME_VARIATION: u32 = 13;
const WIND_PARTICLE_SPAWN_SPEED_DENOMINATOR: f32 = 150.0;
const WIND_PARTICLE_COLOR_MULTIPLIER: f32 = 0.75;
const WIND_PARTICLE_GLIDE_VARIATION_MIN: f32 = 0.75;
const WIND_PARTICLE_GLIDE_VARIATION_RANGE: f32 = 0.5;

// FlowerDensity constants
const FLOWER_SPREAD: f64 = 0.42;
const FLOWER_MIN_SPACING: f64 = 0.42;
const FLOWER_MAX_COMPANIONS: usize = 2;
const FLOWER_PLACEMENT_ATTEMPTS: usize = 3;
const FLOWER_SEED_SALT: u64 = 0x9E37_79B9_7F4A_7C15; // -7046029254386353131i64 as u64

pub(crate) const DEFAULT_PLANT_BLACKLIST: &[&str] = &[
    "minecraft:seagrass",
    "minecraft:tall_seagrass",
    "minecraft:sea_pickle",
];

/// The sprites the renderer samples, packed by `assets/grassiergrass/atlases/blocks.json`
/// (the Java mod ships only `textures/block/`).
const GRASS_TAPERED_SPRITE: &str = "grassiergrass:block/grass_tapered";
const GRASS_SEGMENTED_SPRITE: &str = "grassiergrass:block/grass_bands";
const GRASS_WIND_SPRITE: &str = "grassiergrass:block/wind_blade";

pub(crate) const CONVERTIBLE_GRASS_BLOCKS: &[&str] =
    &["minecraft:short_grass", "minecraft:tall_grass"];

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "UPPERCASE")]
pub(crate) enum GrassStyle {
    #[default]
    #[serde(alias = "Tapered")]
    Tapered,
    #[serde(alias = "Segmented")]
    Segmented,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub(crate) struct GrassConfig {
    #[serde(alias = "blades_per_block")]
    pub blades_per_block: u32,
    #[serde(alias = "grass_sparsity")]
    pub grass_sparsity: f32,
    #[serde(alias = "blade_height")]
    pub blade_height: f32,
    #[serde(alias = "height_variation")]
    pub height_variation: f32,
    #[serde(alias = "blade_width")]
    pub blade_width: f32,
    #[serde(alias = "render_radius")]
    pub render_radius: u32,
    #[serde(alias = "grass_style")]
    pub grass_style: GrassStyle,
    #[serde(alias = "grass_plants_as_blades")]
    pub grass_plants_as_blades: bool,
    #[serde(alias = "render_lod")]
    pub render_lod: bool,
    #[serde(alias = "dense_flowers")]
    pub dense_flowers: bool,
    #[serde(alias = "blade_particles")]
    pub blade_particles: bool,
    #[serde(alias = "grass_through_snow")]
    pub grass_through_snow: bool,
    #[serde(alias = "shader_pack_shadows")]
    pub shader_pack_shadows: bool,
    #[serde(alias = "grass_brightness")]
    pub grass_brightness: f32,
    #[serde(alias = "blade_hue_jitter_degrees")]
    pub blade_hue_jitter_degrees: f32,
    #[serde(alias = "blade_gradient_bottom")]
    pub blade_gradient_bottom: f32,
    #[serde(alias = "blade_gradient_top")]
    pub blade_gradient_top: f32,
    #[serde(alias = "blade_gradient_curve")]
    pub blade_gradient_curve: f32,
    #[serde(alias = "wind_speed")]
    pub wind_speed: u32,
    #[serde(alias = "wind_direction_degrees")]
    pub wind_direction_degrees: f32,
    #[serde(alias = "dynamic_wind")]
    pub dynamic_wind: bool,
    #[serde(alias = "dynamic_wind_speed_limit")]
    pub dynamic_wind_speed_limit: f32,
    #[serde(alias = "plant_blacklist")]
    pub plant_blacklist: BTreeSet<String>,
    #[serde(alias = "plant_whitelist")]
    pub plant_whitelist: BTreeSet<String>,
}

impl Default for GrassConfig {
    fn default() -> Self {
        Self {
            blades_per_block: DEFAULT_BLADES_PER_BLOCK,
            grass_sparsity: DEFAULT_GRASS_SPARSITY,
            blade_height: DEFAULT_BLADE_HEIGHT,
            height_variation: DEFAULT_HEIGHT_VARIATION,
            blade_width: DEFAULT_BLADE_WIDTH,
            render_radius: DEFAULT_RENDER_RADIUS,
            grass_style: GrassStyle::Tapered,
            grass_plants_as_blades: true,
            render_lod: true,
            dense_flowers: true,
            blade_particles: true,
            grass_through_snow: false,
            shader_pack_shadows: false,
            grass_brightness: 1.0,
            blade_hue_jitter_degrees: DEFAULT_BLADE_HUE_JITTER_DEGREES,
            blade_gradient_bottom: DEFAULT_BLADE_GRADIENT_BOTTOM,
            blade_gradient_top: DEFAULT_BLADE_GRADIENT_TOP,
            blade_gradient_curve: DEFAULT_BLADE_GRADIENT_CURVE,
            wind_speed: 100,
            wind_direction_degrees: 0.0,
            dynamic_wind: true,
            dynamic_wind_speed_limit: DEFAULT_DYNAMIC_WIND_SPEED_LIMIT,
            plant_blacklist: DEFAULT_PLANT_BLACKLIST
                .iter()
                .map(|s| (*s).to_owned())
                .collect(),
            plant_whitelist: BTreeSet::new(),
        }
    }
}

#[inline]
fn dynamic_wind_phase_sin(time: f64, speed: f64, offset: f64) -> f32 {
    // `GrassConfig.sinPhase`: reduce the double phase modulo 2π, round to float,
    // then call Mojang Mth.sin (Java Math.sin on that float widened back to double).
    let phase = time * speed + offset;
    let wrapped = phase - (phase / std::f64::consts::TAU).floor() * std::f64::consts::TAU;
    horizon_core::jmath::sin(f64::from(wrapped as f32)) as f32
}

fn parse_plant_id(raw: &str) -> Option<String> {
    let id = raw.trim();
    let id = if id.contains(':') {
        id.to_owned()
    } else {
        format!("minecraft:{id}")
    };
    let (namespace, path) = id.split_once(':')?;
    let namespace_valid = !namespace.is_empty()
        && namespace.bytes().all(|b| {
            b.is_ascii_lowercase() || b.is_ascii_digit() || matches!(b, b'_' | b'-' | b'.')
        });
    let path_valid = !path.is_empty()
        && path.bytes().all(|b| {
            b.is_ascii_lowercase() || b.is_ascii_digit() || matches!(b, b'_' | b'-' | b'.' | b'/')
        });
    (namespace_valid && path_valid).then_some(id)
}

impl GrassConfig {
    pub(crate) fn clamp_all(&mut self) {
        // FabricConfig$Candidate.validate exact bounds from Java 1.4.5.
        self.blades_per_block = self.blades_per_block.clamp(1, 64);
        self.grass_sparsity = self.grass_sparsity.clamp(0.0, 1.0);
        self.blade_height = self.blade_height.clamp(0.1, 1.3);
        self.height_variation = self.height_variation.clamp(0.0, 2.0);
        self.blade_width = self.blade_width.clamp(0.25, 2.0);
        self.render_radius = self.render_radius.clamp(16, MAX_RENDER_RADIUS);
        self.grass_brightness = self.grass_brightness.clamp(0.25, 2.0);
        self.blade_hue_jitter_degrees = self
            .blade_hue_jitter_degrees
            .clamp(0.0, MAX_BLADE_HUE_JITTER_DEGREES);
        self.blade_gradient_bottom = self.blade_gradient_bottom.clamp(0.25, 2.0);
        self.blade_gradient_top = self.blade_gradient_top.clamp(0.25, 2.0);
        self.blade_gradient_curve = self.blade_gradient_curve.clamp(0.1, 4.0);
        self.wind_speed = self.wind_speed.min(MAX_WIND_SPEED);
        self.wind_direction_degrees = self.wind_direction_degrees.rem_euclid(360.0);
        self.dynamic_wind_speed_limit = self.dynamic_wind_speed_limit.clamp(0.0, 1.0);
    }

    /// `FabricConfig$Candidate.validate` + `parseIds`: strict bounds and valid plant ids.
    fn validate_loaded(&self) -> Result<(), ()> {
        let range_int = |v: u32, lo: u32, hi: u32| (lo..=hi).contains(&v);
        let range_f32 = |v: f32, lo: f32, hi: f32| v.is_finite() && (lo..=hi).contains(&v);
        if !range_int(self.blades_per_block, 1, 64)
            || !range_f32(self.grass_sparsity, 0.0, 1.0)
            || !range_f32(self.blade_height, 0.1, 1.3)
            || !range_f32(self.height_variation, 0.0, 2.0)
            || !range_f32(self.blade_width, 0.25, 2.0)
            || !range_int(self.render_radius, 16, MAX_RENDER_RADIUS)
            || !range_f32(self.grass_brightness, 0.25, 2.0)
            || !range_f32(
                self.blade_hue_jitter_degrees,
                0.0,
                MAX_BLADE_HUE_JITTER_DEGREES,
            )
            || !range_f32(self.blade_gradient_bottom, 0.25, 2.0)
            || !range_f32(self.blade_gradient_top, 0.25, 2.0)
            || !range_f32(self.blade_gradient_curve, 0.1, 4.0)
            || !range_int(self.wind_speed, 0, MAX_WIND_SPEED)
            || !range_f32(self.wind_direction_degrees, 0.0, 360.0)
            || !range_f32(self.dynamic_wind_speed_limit, 0.0, 1.0)
        {
            return Err(());
        }
        for set in [&self.plant_blacklist, &self.plant_whitelist] {
            for id in set {
                parse_plant_id(id).ok_or(())?;
            }
        }
        Ok(())
    }

    pub(crate) fn visual_blade_height(&self) -> f32 {
        // GrassGeometry.visualBladeHeight multiplies both styles by 1.45 in Java 1.4.5.
        self.blade_height * SEGMENTED_HEIGHT_MULTIPLIER
    }

    pub(crate) fn is_plant_blacklisted(&self, block_id: &str) -> bool {
        self.plant_blacklist.contains(block_id)
    }

    pub(crate) fn is_blade_grass_plant(&self, block_id: &str) -> bool {
        !self.is_plant_blacklisted(block_id)
            && self.grass_plants_as_blades
            && CONVERTIBLE_GRASS_BLOCKS.contains(&block_id)
    }

    pub(crate) fn hides_block(&self, block_id: &str) -> bool {
        // The native mesher visibility table is keyed only by block state, not world position.
        // This CPU renderer has a smaller view radius than the configured 160-block cap, so
        // globally hiding converted states would make distant/out-of-view plants disappear.
        // Keep the vanilla model visible until section-cached replacement geometry can hide it
        // only where a replacement mesh exists.
        let _ = block_id;
        false
    }

    pub(crate) fn effective_wind(&self, anim_ticks: f64) -> (f32, f32) {
        if !self.dynamic_wind {
            return (self.wind_speed as f32, self.wind_direction_degrees);
        }
        let dir_wave =
            (dynamic_wind_phase_sin(anim_ticks, DYNAMIC_WIND_DIRECTION_DRIFT_SPEED, 0.0)
                + 0.35 * dynamic_wind_phase_sin(anim_ticks, 0.005_925, 1.6))
                / 1.35;
        let dir_deg = (self.wind_direction_degrees
            + dir_wave * DYNAMIC_WIND_DIRECTION_DRIFT_DEGREES)
            .rem_euclid(360.0);
        let speed_wave = 0.5
            + 0.5
                * ((dynamic_wind_phase_sin(anim_ticks, DYNAMIC_WIND_INTENSITY_DRIFT_SPEED, 0.0)
                    + 0.25 * dynamic_wind_phase_sin(anim_ticks, 0.007_385, 2.4))
                    / 1.25);
        let spd = (DYNAMIC_WIND_MIN_SPEED
            + (DYNAMIC_WIND_MAX_SPEED - DYNAMIC_WIND_MIN_SPEED) * speed_wave.clamp(0.0, 1.0))
            * self.dynamic_wind_speed_limit;
        (spd, dir_deg)
    }
}

/// Decoded RGBA texture buffer for `noise.png` (`GrassClumpField`) and `grainy.png` (`GrassHueNoise`).
#[derive(Clone, Debug)]
struct NoiseTexture {
    width: usize,
    height: usize,
    rgba: Vec<u8>,
}

impl NoiseTexture {
    fn size(&self) -> [u32; 2] {
        [self.width as u32, self.height as u32]
    }
    fn rgba(&self) -> &[u8] {
        &self.rgba
    }

    fn from_png_bytes(bytes: &[u8]) -> Option<Self> {
        let mut decoder = png::Decoder::new(std::io::Cursor::new(bytes));
        decoder.set_transformations(
            png::Transformations::EXPAND
                | png::Transformations::STRIP_16
                | png::Transformations::ALPHA,
        );
        let mut reader = decoder.read_info().ok()?;
        let mut buf = vec![0u8; reader.output_buffer_size()?];
        let info = reader.next_frame(&mut buf).ok()?;
        let w = info.width as usize;
        let h = info.height as usize;
        if w == 0 || h == 0 {
            return None;
        }
        let pixels = &buf[..info.buffer_size()];
        let rgba = match info.color_type {
            png::ColorType::Rgba => pixels.to_vec(),
            png::ColorType::Rgb => {
                let mut out = Vec::with_capacity(w * h * 4);
                for ch in pixels.chunks_exact(3) {
                    out.extend_from_slice(&[ch[0], ch[1], ch[2], 255]);
                }
                out
            }
            png::ColorType::GrayscaleAlpha => {
                let mut out = Vec::with_capacity(w * h * 4);
                for ch in pixels.chunks_exact(2) {
                    out.extend_from_slice(&[ch[0], ch[0], ch[0], ch[1]]);
                }
                out
            }
            png::ColorType::Grayscale => {
                let mut out = Vec::with_capacity(w * h * 4);
                for &g in pixels {
                    out.extend_from_slice(&[g, g, g, 255]);
                }
                out
            }
            _ => return None,
        };
        Some(Self {
            width: w,
            height: h,
            rgba,
        })
    }

    fn texel(&self, x: isize, y: isize) -> [f32; 4] {
        let ix = x.rem_euclid(self.width as isize) as usize;
        let iy = y.rem_euclid(self.height as isize) as usize;
        let base = (iy * self.width + ix) * 4;
        [
            f32::from(self.rgba[base]) / 255.0,
            f32::from(self.rgba[base + 1]) / 255.0,
            f32::from(self.rgba[base + 2]) / 255.0,
            f32::from(self.rgba[base + 3]) / 255.0,
        ]
    }

    fn sample_smooth_r(&self, u: f32, v: f32) -> f32 {
        let px = u.rem_euclid(1.0) * self.width as f32 - 0.5;
        let py = v.rem_euclid(1.0) * self.height as f32 - 0.5;
        let fx = px.floor() as isize;
        let fy = py.floor() as isize;
        let bx = smoothstep(0.0, 1.0, px - px.floor());
        let by = smoothstep(0.0, 1.0, py - py.floor());
        let bl = self.texel(fx, fy)[0];
        let br = self.texel(fx + 1, fy)[0];
        let tl = self.texel(fx, fy + 1)[0];
        let tr = self.texel(fx + 1, fy + 1)[0];
        let bot = bl + (br - bl) * bx;
        let top = tl + (tr - tl) * bx;
        bot + (top - bot) * by
    }

    fn sample_nearest_r(&self, u: f32, v: f32) -> f32 {
        let x = (u.rem_euclid(1.0) * self.width as f32).floor() as isize;
        let y = (v.rem_euclid(1.0) * self.height as f32).floor() as isize;
        self.texel(x, y)[0]
    }

    fn sample_clump_gba(&self, u: f32, v: f32) -> [f32; 3] {
        let px = (u.rem_euclid(1.0) * self.width as f32).floor() as isize;
        let py = (v.rem_euclid(1.0) * self.height as f32).floor() as isize;
        let t = self.texel(px, py);
        [t[1], t[2], t[3]]
    }
}

/// World-locked `128x128` entity-interaction trail ring grid (`GrassTrailField`).
#[derive(Clone, Debug)]
pub(crate) struct GrassTrailField {
    dir_x: Vec<f32>,
    dir_z: Vec<f32>,
    strength: Vec<f32>,
    origin_cell_x: i64,
    origin_cell_z: i64,
    origin_world_x: f64,
    origin_world_z: f64,
    initialized: bool,
}

impl Default for GrassTrailField {
    fn default() -> Self {
        let n = TRAIL_TEXTURE_SIZE * TRAIL_TEXTURE_SIZE;
        Self {
            dir_x: vec![0.0; n],
            dir_z: vec![0.0; n],
            strength: vec![0.0; n],
            origin_cell_x: 0,
            origin_cell_z: 0,
            origin_world_x: 0.0,
            origin_world_z: 0.0,
            initialized: false,
        }
    }
}

impl GrassTrailField {
    fn recenter(&mut self, cam_x: f64, cam_z: f64) {
        let half = (TRAIL_TEXTURE_SIZE / 2) as i64;
        let new_ox = (cam_x / TRAIL_CELL_SIZE).floor() as i64 - half;
        let new_oz = (cam_z / TRAIL_CELL_SIZE).floor() as i64 - half;
        if !self.initialized {
            self.origin_cell_x = new_ox;
            self.origin_cell_z = new_oz;
            self.origin_world_x = new_ox as f64 * TRAIL_CELL_SIZE;
            self.origin_world_z = new_oz as f64 * TRAIL_CELL_SIZE;
            self.initialized = true;
            return;
        }
        // `GrassTrailField.shiftArrays` writes the old cell at i into the new
        // cell at i + (oldOrigin - newOrigin); with destination-index iteration,
        // that is equivalent to reading source cell x + (newOrigin - oldOrigin).
        let dx = new_ox - self.origin_cell_x;
        let dz = new_oz - self.origin_cell_z;
        if dx == 0 && dz == 0 {
            return;
        }
        let n = TRAIL_TEXTURE_SIZE;
        let mut ndx = vec![0.0; n * n];
        let mut ndz = vec![0.0; n * n];
        let mut nstr = vec![0.0; n * n];
        if dx.abs() < n as i64 && dz.abs() < n as i64 {
            for z in 0..n as i64 {
                let oz = z + dz;
                if oz < 0 || oz >= n as i64 {
                    continue;
                }
                for x in 0..n as i64 {
                    let ox = x + dx;
                    if ox < 0 || ox >= n as i64 {
                        continue;
                    }
                    let dst = z as usize * n + x as usize;
                    let src = oz as usize * n + ox as usize;
                    ndx[dst] = self.dir_x[src];
                    ndz[dst] = self.dir_z[src];
                    nstr[dst] = self.strength[src];
                }
            }
        }
        self.dir_x = ndx;
        self.dir_z = ndz;
        self.strength = nstr;
        self.origin_cell_x = new_ox;
        self.origin_cell_z = new_oz;
        self.origin_world_x = new_ox as f64 * TRAIL_CELL_SIZE;
        self.origin_world_z = new_oz as f64 * TRAIL_CELL_SIZE;
    }

    fn decay(&mut self) {
        // `GrassTrailField.decay`: strength *= 0.997 and clear the cell below 0.004.
        for i in 0..self.strength.len() {
            let s = self.strength[i];
            if s <= 0.0 {
                continue;
            }
            let next = s * TRAIL_RECOVERY_PER_FRAME;
            if next < 0.004 {
                self.dir_x[i] = 0.0;
                self.dir_z[i] = 0.0;
                self.strength[i] = 0.0;
            } else {
                self.strength[i] = next;
            }
        }
    }

    fn stamp(&mut self, wx: f64, wz: f64, radius: f32, strength: f32) {
        let r_cells = (radius as f64 / TRAIL_CELL_SIZE).ceil() as i64;
        let cx = ((wx - self.origin_world_x) / TRAIL_CELL_SIZE).floor() as i64;
        let cz = ((wz - self.origin_world_z) / TRAIL_CELL_SIZE).floor() as i64;
        let n = TRAIL_TEXTURE_SIZE as i64;
        for dz in -r_cells..=r_cells {
            let gz = cz + dz;
            if gz < 0 || gz >= n {
                continue;
            }
            for dx in -r_cells..=r_cells {
                let gx = cx + dx;
                if gx < 0 || gx >= n {
                    continue;
                }
                let cell_wx = self.origin_world_x + (gx as f64 + 0.5) * TRAIL_CELL_SIZE;
                let cell_wz = self.origin_world_z + (gz as f64 + 0.5) * TRAIL_CELL_SIZE;
                let rx = (cell_wx - wx) as f32;
                let rz = (cell_wz - wz) as f32;
                let dist = (rx * rx + rz * rz).sqrt();
                if dist >= radius {
                    continue;
                }
                let idx = gz as usize * TRAIL_TEXTURE_SIZE + gx as usize;
                let nx = if dist > 0.001 {
                    rx / dist
                } else {
                    self.dir_x[idx]
                };
                let nz = if dist > 0.001 {
                    rz / dist
                } else {
                    self.dir_z[idx]
                };
                let nlen = (nx * nx + nz * nz).sqrt().max(0.001);
                let nx = nx / nlen;
                let nz = nz / nlen;
                let falloff = 1.0 - smoothstep(0.15, 1.0, dist / radius);
                let add = falloff * TRAIL_STAMP_STRENGTH * strength;
                let old = self.strength[idx];
                let next_strength = (old + add * (1.0 - old)).clamp(0.0, 1.0);
                let mix_x = self.dir_x[idx] * old + nx * add;
                let mix_z = self.dir_z[idx] * old + nz * add;
                let mix_len = (mix_x * mix_x + mix_z * mix_z).sqrt();
                if mix_len > 0.001 {
                    self.dir_x[idx] = mix_x / mix_len;
                    self.dir_z[idx] = mix_z / mix_len;
                }
                self.strength[idx] = next_strength;
            }
        }
    }

    /// The `128x128` RGBA bytes `GrassTrailField.upload` writes to its dynamic texture:
    /// R = lean x, G = lean z (both stored 0..1 from -1..1), B = strength, A = 255. Java
    /// writes them with `NativeImage.setPixelABGR`, so the byte order is RGBA and each
    /// channel is `round(clamp(v, 0, 1) * 255)`.
    #[allow(dead_code)] // uploaded by the Grassier GPU pass once it is wired into the world pass
    pub(crate) fn rgba(&self) -> Vec<u8> {
        let mut out = Vec::with_capacity(self.strength.len() * 4);
        let byte = |v: f32| (v.clamp(0.0, 1.0) * 255.0).round() as u8;
        for i in 0..self.strength.len() {
            out.push(byte(self.dir_x[i] * 0.5 + 0.5));
            out.push(byte(self.dir_z[i] * 0.5 + 0.5));
            out.push(byte(self.strength[i]));
            out.push(255);
        }
        out
    }

    fn sample(&self, wx: f64, wz: f64) -> ([f32; 2], f32) {
        if !self.initialized {
            return ([1.0, 0.0], 0.0);
        }
        let fx = (wx - self.origin_world_x) / TRAIL_CELL_SIZE;
        let fz = (wz - self.origin_world_z) / TRAIL_CELL_SIZE;
        if fx < 0.0
            || fz < 0.0
            || fx >= TRAIL_TEXTURE_SIZE as f64
            || fz >= TRAIL_TEXTURE_SIZE as f64
        {
            return ([1.0, 0.0], 0.0);
        }
        // `texture(Sampler4, trailUv)` is linear-filtered. Its texel-space coordinate
        // is uv * size - 0.5; clamp edge taps like the uploaded trail texture.
        let px = fx as f32 - 0.5;
        let pz = fz as f32 - 0.5;
        let x_floor = px.floor();
        let z_floor = pz.floor();
        let tx = px - x_floor;
        let tz = pz - z_floor;
        let x0 = (x_floor as isize).clamp(0, TRAIL_TEXTURE_SIZE as isize - 1) as usize;
        let x1 = (x_floor as isize + 1).clamp(0, TRAIL_TEXTURE_SIZE as isize - 1) as usize;
        let z0 = (z_floor as isize).clamp(0, TRAIL_TEXTURE_SIZE as isize - 1) as usize;
        let z1 = (z_floor as isize + 1).clamp(0, TRAIL_TEXTURE_SIZE as isize - 1) as usize;
        let at = |x: usize, z: usize| {
            let i = z * TRAIL_TEXTURE_SIZE + x;
            (self.dir_x[i], self.dir_z[i], self.strength[i])
        };
        let mix = |a: f32, b: f32, t: f32| a + (b - a) * t;
        let bl = at(x0, z0);
        let br = at(x1, z0);
        let tl = at(x0, z1);
        let tr = at(x1, z1);
        let sample = |channel: fn((f32, f32, f32)) -> f32| {
            let bottom = mix(channel(bl), channel(br), tx);
            let top = mix(channel(tl), channel(tr), tx);
            mix(bottom, top, tz)
        };
        let dx = sample(|v| v.0);
        let dz = sample(|v| v.1);
        let len = (dx * dx + dz * dz).sqrt();
        let dir = if len > 0.001 {
            [dx / len, dz / len]
        } else {
            [0.0, 0.0]
        };
        let strength = (sample(|v| v.2) * TRAIL_SHADER_STRENGTH).clamp(0.0, 1.0);
        (dir, strength)
    }
}

/// Drifting grass-blade particle (`GrassBladeParticle`).
#[derive(Clone, Debug)]
pub(crate) struct GrassBladeParticle {
    pub x: f64,
    pub y: f64,
    pub z: f64,
    pub vx: f64,
    pub vy: f64,
    pub vz: f64,
    pub glide_speed: f32,
    pub age: u32,
    pub max_age: u32,
    pub max_size: f32,
    pub roll: f32,
    /// `SingleQuadParticle.oRoll`: the roll at the start of the tick, blended for drawing.
    pub previous_roll: f32,
    pub roll_speed: f32,
    pub rgb: u32,
}

#[derive(Clone, Debug, Default)]
pub(crate) struct GrassConfigUi {
    pub category: usize, // 0 = Grass Blades, 1 = World & Effects, 2 = Color & Lighting
}

#[derive(Clone, Debug)]
pub(crate) struct GrassierGrassState {
    pub config: GrassConfig,
    pub loaded: bool,
    pub textures_loaded: bool,
    noise_tex: Option<NoiseTexture>,
    grainy_tex: Option<NoiseTexture>,
    pub trail: GrassTrailField,
    pub anim_ticks: f64,
    pub wind_noise_scroll: [f32; 2],
    pub wind_flutter_phase: f32,
    pub plant_wave_phase: f32,
    pub current_wind_dir: [f32; 2],
    pub current_wind_speed: f32,
    pub particles: Vec<GrassBladeParticle>,
    pub last_particle_spawn_tick: i64,
    pub particle_random: LegacyRandom,
    pub last_uniform: GrassInfoUniform,
    pub config_ui: Option<GrassConfigUi>,
    /// CPU section meshes waiting for the Grassier GPU pass to consume them. The pass
    /// cache policy lives in horizon-client-render; payloads stay alongside the game
    /// world so block/tint/config reloads can invalidate them.
    pub section_cache: horizon_client::gfx::grass_sections::GrassSectionCachePlan,
    pub section_meshes: std::collections::HashMap<
        [i32; 3],
        horizon_client::gfx::grass_sections::GrassSectionMeshData,
    >,
    pub section_cache_config: Option<GrassConfig>,
    pub section_cache_world_revision: u64,
    pub section_cache_membership_revision: u64,
    pub section_cache_camera_xz: Option<[f64; 2]>,
}

impl Default for GrassierGrassState {
    fn default() -> Self {
        Self {
            config: GrassConfig::default(),
            loaded: false,
            textures_loaded: false,
            noise_tex: None,
            grainy_tex: None,
            trail: GrassTrailField::default(),
            anim_ticks: 0.0,
            wind_noise_scroll: [0.0, 0.0],
            wind_flutter_phase: 0.0,
            plant_wave_phase: 0.0,
            current_wind_dir: [1.0, 0.0],
            current_wind_speed: 80.0,
            particles: Vec::new(),
            last_particle_spawn_tick: 0,
            particle_random: horizon_client::random_source::create(),
            last_uniform: GrassInfoUniform::default(),
            config_ui: None,
            section_cache: Default::default(),
            section_meshes: Default::default(),
            section_cache_config: None,
            section_cache_world_revision: 0,
            section_cache_membership_revision: 0,
            section_cache_camera_xz: None,
        }
    }
}

impl GrassierGrassState {
    pub(crate) fn noise_texture(&self) -> Option<(&[u8], [u32; 2])> {
        self.noise_tex
            .as_ref()
            .map(|texture| (texture.rgba(), texture.size()))
    }

    pub(crate) fn to_uniform(&self, cam_x: f64, cam_z: f64) -> GrassInfoUniform {
        let mut u = GrassInfoUniform::default();
        u.wind_params = [
            self.current_wind_dir[0],
            self.current_wind_dir[1],
            self.wind_flutter_phase,
            self.plant_wave_phase,
        ];
        u.wind_params2 = [
            self.wind_noise_scroll[0],
            self.wind_noise_scroll[1],
            NOISE_SCALE,
            self.config.blade_width,
        ];
        u.style_params = [
            if self.config.grass_style == GrassStyle::Segmented {
                1.0
            } else {
                0.0
            },
            self.current_wind_speed / 100.0,
            self.config.visual_blade_height(),
            self.config.grass_brightness,
        ];
        u.gradient_params = [
            self.config.blade_gradient_bottom,
            self.config.blade_gradient_top,
            self.config.blade_gradient_curve,
            self.config.height_variation,
        ];
        u.trail_params2 = [
            (self.trail.origin_world_x as f32).rem_euclid(NOISE_WORLD_TILE_BLOCKS),
            (self.trail.origin_world_z as f32).rem_euclid(NOISE_WORLD_TILE_BLOCKS),
            0.0,
            0.0,
        ];
        u.entity_pushers[0] = [
            (self.trail.origin_world_x - cam_x) as f32,
            (self.trail.origin_world_z - cam_z) as f32,
            (1.0 / TRAIL_WORLD_SIZE) as f32,
            TRAIL_SHADER_STRENGTH,
        ];
        u
    }
}

/// What the Grassier section builder reads from the world at one block position. The live
/// world answers through [`WorldGrassSource`]; tests answer from a fixed map.
pub(crate) trait GrassSectionSource {
    fn block_name(&self, pos: [i32; 3]) -> &str;
    /// Packed light: sky in the high nibble, block in the low one.
    fn light(&self, pos: [i32; 3]) -> u8;
    /// The block's tint source colour (ARGB), blended over the biome blend radius.
    fn grass_tint(&self, pos: [i32; 3]) -> u32;
    fn snowy(&self, pos: [i32; 3]) -> bool;
    /// A grass slab's `type=bottom` state (all other types have a full-block top face).
    fn grass_slab_bottom(&self, pos: [i32; 3]) -> bool;
    /// A double plant's upper half.
    fn half_upper(&self, pos: [i32; 3]) -> bool;
    /// The biome's precipitation here is snow.
    fn snow_covered(&self, pos: [i32; 3]) -> bool;
}

/// The live world as a [`GrassSectionSource`].
struct WorldGrassSource<'a, 'w> {
    game: &'a Game<'w>,
}

impl GrassSectionSource for WorldGrassSource<'_, '_> {
    fn block_name(&self, pos: [i32; 3]) -> &str {
        &self
            .game
            .res
            .facts()
            .get(self.game.world.block(pos[0], pos[1], pos[2]))
            .name
    }
    fn light(&self, pos: [i32; 3]) -> u8 {
        self.game.world.light(pos[0], pos[1], pos[2])
    }
    fn grass_tint(&self, pos: [i32; 3]) -> u32 {
        let state = self.game.world.block(pos[0], pos[1], pos[2]);
        self.game.grassier_grass_block_tint(state, pos)
    }
    fn snowy(&self, pos: [i32; 3]) -> bool {
        let state = self.game.world.block(pos[0], pos[1], pos[2]);
        self.game
            .pack
            .assets
            .registry
            .state(state)
            .and_then(|state| state.properties.get("snowy"))
            .is_some_and(|value| value == "true")
    }
    fn grass_slab_bottom(&self, pos: [i32; 3]) -> bool {
        let state = self.game.world.block(pos[0], pos[1], pos[2]);
        self.game
            .pack
            .assets
            .registry
            .state(state)
            .and_then(|state| state.properties.get("type"))
            .is_some_and(|kind| kind == "bottom")
    }
    fn half_upper(&self, pos: [i32; 3]) -> bool {
        let state = self.game.world.block(pos[0], pos[1], pos[2]);
        self.game
            .pack
            .assets
            .registry
            .state(state)
            .and_then(|state| state.properties.get("half"))
            .is_some_and(|half| half == "upper")
    }
    fn snow_covered(&self, pos: [i32; 3]) -> bool {
        self.game
            .world
            .noise_biome(pos[0], pos[1], pos[2])
            .and_then(|bid| {
                world_biomes!(self.game)
                    .get(bid)
                    .snows_at(pos[0], pos[1], pos[2])
            })
            .unwrap_or(false)
    }
}

#[inline]
fn smoothstep(edge0: f32, edge1: f32, x: f32) -> f32 {
    let t = ((x - edge0) / (edge1 - edge0).max(1e-6)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

#[inline]
fn block_pos_as_long(x: i32, y: i32, z: i32) -> i64 {
    (x as i64 & 0x3ff_ffff) << 38 | (z as i64 & 0x3ff_ffff) << 12 | (y as i64 & 0xfff)
}

#[inline]
fn blade_sparsity_random(x: i32, y: i32, z: i32, blade: i32) -> f32 {
    let mut value =
        block_pos_as_long(x, y, z) as u64 ^ (blade as u64).wrapping_mul(FLOWER_SEED_SALT);
    value = (value ^ (value >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    value = (value ^ (value >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    value ^= value >> 31;
    (value >> 40) as f32 * (1.0 / 16_777_216.0)
}

#[inline]
fn converted_grass_height_class(block_name: &str) -> u8 {
    if block_name == "minecraft:tall_grass" {
        2
    } else {
        0
    }
}

/// `GrassSectionBuilder.emitSection`: geometry anchored to a grass block/slab sits on its top
/// (slabs: 0.5 for bottom, 1.0 otherwise). Converted plants and whitelisted plants instead use
/// their own block y, shifted down 0.5 when a bottom grass slab is directly below.
/// `GrassWindParticles.tick`: `base * (0.75 + rent.nextIntFloat() * 0.5)`.
#[inline]
fn wind_particle_glide_speed(base_speed: f32, random_float: f32) -> f32 {
    base_speed
        * (WIND_PARTICLE_GLIDE_VARIATION_MIN + random_float * WIND_PARTICLE_GLIDE_VARIATION_RANGE)
}

/// `GrassTrailField.update`: footprint scale is the entity's current bounding-box width, not its
/// registered/default type width (baby and attribute-scaled mobs have different dimensions).
#[inline]
fn trail_footprint_scale(width: f32) -> f32 {
    (width / TRAIL_REFERENCE_ENTITY_WIDTH)
        .clamp(TRAIL_MIN_FOOTPRINT_SCALE, TRAIL_MAX_FOOTPRINT_SCALE)
}

/// The per-entity values `GrassTrailField.update` feeds `stamp`: the feet offset from the
/// interpolated position to the box bottom, the stamp radius (the larger of half the footprint
/// scale and 90% of the entity width) and the stamp strength.
#[inline]
fn trail_stamp_params(box_width: f32, bb_width: f32) -> (f32, f32) {
    let scale = trail_footprint_scale(box_width);
    (
        (TRAIL_STAMP_RADIUS * scale).max(bb_width * 0.9),
        (0.65 + scale * 0.35).clamp(0.5, 1.6),
    )
}

/// `GrassBladeParticle.getQuadSize(partialTick)`: the sine envelope over its lifetime.
#[inline]
fn blade_particle_quad_size(max_size: f32, age: u32, max_age: u32, partial: f32) -> f32 {
    let life = ((age as f32 + partial) / max_age.max(1) as f32).clamp(0.0, 1.0);
    max_size * (std::f32::consts::PI * life).sin()
}

/// One control's cell in `GrassierGrassConfigScreen`'s two-column grid: `gridX` puts even
/// indices in the left column, and `gridY` moves down one 24-high row every two controls.
/// Returns `[x, y, width, height]`.
#[inline]
fn grass_config_cell(index: usize, px: f32, py: f32, panel_width: f32) -> [f32; 4] {
    let column_width = (panel_width - 24.0) * 0.5;
    let column = (index % 2) as f32;
    let row = (index / 2) as f32;
    [
        px + 8.0 + column * (column_width + 8.0),
        py + 32.0 + row * 24.0,
        column_width,
        20.0,
    ]
}

/// `GrassierGrassConfigScreen`'s render-radius IntSlider uses a step of 8 blocks.
#[inline]
fn render_radius_after_slider_step(radius: u32, direction: i32) -> u32 {
    (radius as i32 + direction * 8).clamp(16, MAX_RENDER_RADIUS as i32) as u32
}

#[inline]
fn grass_surface_y(
    block_y: i32,
    grass_block: bool,
    grass_slab: bool,
    slab_is_bottom: bool,
    below_is_bottom_grass_slab: bool,
) -> f32 {
    if grass_block {
        block_y as f32 + 1.0
    } else if grass_slab {
        block_y as f32 + if slab_is_bottom { 0.5 } else { 1.0 }
    } else if below_is_bottom_grass_slab {
        block_y as f32 - 0.5
    } else {
        block_y as f32
    }
}

#[inline]
fn block_blade_count(configured: u32, distance_sqr: f32, lod: bool) -> usize {
    let distance = distance_sqr.sqrt();
    let density = if !lod || distance <= GRASS_LOD_DISTANCE[0] {
        1.0
    } else if distance <= GRASS_LOD_DISTANCE[1] {
        let t =
            (distance - GRASS_LOD_DISTANCE[0]) / (GRASS_LOD_DISTANCE[1] - GRASS_LOD_DISTANCE[0]);
        GRASS_LOD_DENSITY[0] + (GRASS_LOD_DENSITY[1] - GRASS_LOD_DENSITY[0]) * t
    } else if distance <= GRASS_LOD_DISTANCE[2] {
        let t =
            (distance - GRASS_LOD_DISTANCE[1]) / (GRASS_LOD_DISTANCE[2] - GRASS_LOD_DISTANCE[1]);
        GRASS_LOD_DENSITY[1] + (GRASS_LOD_DENSITY[2] - GRASS_LOD_DENSITY[1]) * t
    } else {
        GRASS_LOD_DENSITY[3]
    };
    (configured as f32 * density).round().max(1.0) as usize
}

/// Mirrors `GrassGeometry.blockLodForDistanceSqr` and `GrassSectionBuilder.emitBlock`.
fn grass_column_offsets(radius: i32) -> std::sync::Arc<[(i32, i32)]> {
    static CACHE: OnceLock<
        std::sync::Mutex<std::collections::HashMap<i32, std::sync::Arc<[(i32, i32)]>>>,
    > = OnceLock::new();
    let cache = CACHE.get_or_init(|| std::sync::Mutex::new(std::collections::HashMap::new()));
    let mut cache = cache
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    if let Some(offsets) = cache.get(&radius) {
        return std::sync::Arc::clone(offsets);
    }
    let mut offsets = Vec::new();
    for dz in -radius..=radius {
        for dx in -radius..=radius {
            if dx * dx + dz * dz <= radius * radius {
                offsets.push((dx, dz));
            }
        }
    }
    offsets.sort_by_key(|&(dx, dz)| dx * dx + dz * dz);
    let offsets: std::sync::Arc<[(i32, i32)]> = offsets.into();
    cache.insert(radius, std::sync::Arc::clone(&offsets));
    offsets
}

#[inline]
fn block_segment_count(distance_sqr: f32, lod: bool) -> usize {
    if distance_sqr <= GRASS_LOD_DISTANCE[0] * GRASS_LOD_DISTANCE[0] {
        4
    } else if lod {
        // Vanilla blockLodForDistanceSqr returns LOD 1 immediately beyond 32 blocks;
        // emitBlock selects one baked segment for LOD >= 1.
        1
    } else {
        2
    }
}

/// `GrassGeometry.bladeWidthAt`: the half-width of the CPU-baked quad, which
/// `grass_blades.vsh` uses only to recover the centerline before drawing its constant
/// strip. Kept as the documented, tested reference of the baked profile.
#[inline]
fn blade_width_at(height: f32, style: GrassStyle, multiplier: f32) -> f32 {
    if style == GrassStyle::Segmented {
        return BAKED_SEGMENTED_WIDTH * multiplier;
    }
    let scale = multiplier * TAPERED_WIDTH_SCALE;
    if height <= 2.0 / 3.0 {
        (BAKED_BASE_WIDTH + (BAKED_MIDDLE_WIDTH - BAKED_BASE_WIDTH) * (height / (2.0 / 3.0)))
            * scale
    } else {
        (BAKED_MIDDLE_WIDTH
            + (BAKED_TIP_WIDTH - BAKED_MIDDLE_WIDTH) * ((height - 2.0 / 3.0) / (1.0 / 3.0)))
            * scale
    }
}

#[inline]
fn quantized_blade_angle(angle: f32) -> f32 {
    let positive = angle.rem_euclid(TAU);
    let bucket = (positive / TAU * 31.0).floor().clamp(0.0, 31.0);
    bucket / 31.0 * TAU
}

#[inline]
fn clump_to_center_dir(texture: &NoiseTexture, u: f32, v: f32) -> [f32; 2] {
    let du = 2.0 / texture.width as f32;
    let dv = 2.0 / texture.height as f32;
    let xp = texture.sample_clump_gba(u + du, v)[2];
    let xn = texture.sample_clump_gba(u - du, v)[2];
    let yp = texture.sample_clump_gba(u, v + dv)[2];
    let yn = texture.sample_clump_gba(u, v - dv)[2];
    let gx = xp - xn;
    let gz = yp - yn;
    let length = (gx * gx + gz * gz).sqrt();
    if length > 0.0001 {
        [-gx / length, -gz / length]
    } else {
        [0.0, 0.0]
    }
}

#[inline]
fn keep_blade(height_noise: f32, sparsity_random: f32, sparsity: f32) -> bool {
    if sparsity <= 0.0 {
        return true;
    }
    if sparsity >= 1.0 {
        return false;
    }
    // GrassClumpField.keepBlade keeps taller regions and fades the low-height field first.
    let score = (1.0 - height_noise) * (1.0 - RANDOM_PRIORITY_SHARE)
        + sparsity_random.clamp(0.0, 1.0) * RANDOM_PRIORITY_SHARE;
    score < 1.0 - sparsity
}

#[inline]
fn shade_snow_blend(
    snow_covered: bool,
    blade_length_multiplier: f32,
    snow_coverage: f32,
    h: f32,
) -> f32 {
    // `GrassSectionBuilder.snowBlend(boolean, float, float, float)`: the first float is
    // `GrassClumpField.bladeLengthMultiplier` and gates the base band; the second is
    // `GrassClumpField.snowCoverage`, which shifts both bands and the green-patch strength.
    if !snow_covered {
        return 0.0;
    }
    let n = snow_coverage - 0.5;
    let tip_start = 0.42 - n * 0.24;
    let tip_end = 0.90 - n * 0.10;
    let mut tip = ((h - tip_start) / (tip_end - tip_start)).clamp(0.0, 1.0);
    tip = tip * tip * (3.0 - 2.0 * tip);
    let base_start = 0.58 + n * 0.18;
    let base_end = 0.75 + n * 0.14;
    let mut base =
        1.0 - ((blade_length_multiplier - base_start) / (base_end - base_start)).clamp(0.0, 1.0);
    base = base * base * (3.0 - 2.0 * base);
    let mut pure = ((snow_coverage - 0.12) / (0.38 - 0.12)).clamp(0.0, 1.0);
    pure = pure * pure * (3.0 - 2.0 * pure);
    let green_strength = 0.62 + (1.0 - 0.62) * pure;
    tip.max(base) * green_strength
}

#[inline]
fn lerp_to_white(channel: u32, white: f32) -> u32 {
    (channel as f32 + white.clamp(0.0, 1.0) * (255.0 - channel as f32))
        .round()
        .clamp(0.0, 255.0) as u32
}

/// `grass_blades.fsh`'s segmented band column: a stable per-blade variant of
/// `SEGMENT_BAND_VARIANTS` columns, sampled at the texel centre. `fract` is GLSL's,
/// which is positive for negative inputs.
#[inline]
fn segmented_band_u(noise_u: f32, noise_v: f32) -> f32 {
    let variant = ((noise_u * 12.9898 + noise_v * 78.233).sin() * 43758.5453).rem_euclid(1.0);
    ((variant * SEGMENT_BAND_VARIANTS).floor() + 0.5) / SEGMENT_BAND_VARIANTS
}

/// `grass_blades.fsh`'s segmented band row: bands follow the blade's final length,
/// clamped inside the top texel so the tip does not wrap to the base.
#[inline]
fn segmented_band_v(height: f32, segment_count: f32) -> f32 {
    (height * segment_count / SEGMENT_MAX_COUNT).min(0.999)
}

/// `grass_blades.fsh`'s colour-wave shaping: the wind noise is biased and contrasted around
/// 0.5, clamped, then smoothed. The shipped constants make it `smoothstep(0, 1, noise)`.
#[inline]
fn color_wave(wind_noise: f32) -> f32 {
    let shaped =
        ((wind_noise - COLOR_WAVE_BIAS) * COLOR_WAVE_CONTRAST + COLOR_WAVE_BIAS).clamp(0.0, 1.0);
    smoothstep(-COLOR_WAVE_SOFTNESS, 1.0 + COLOR_WAVE_SOFTNESS, shaped)
}

/// `GrassSectionBuilder.bladeTint` followed by `grass_blades.fsh`: the CPU tint is lerped
/// toward white by the snow amount (each channel rounded to a byte first), then the
/// gradient/wave decoration is mixed toward 1 by the same amount and scaled by brightness.
/// Returns the vertex colour without alpha, packed as the vertex format reads it
/// (`0x00BBGGRR`: red in the low byte).
#[inline]
fn shaded_blade_rgb(
    base_rgb: [f32; 3],
    gradient: f32,
    wave_mult: f32,
    snow: f32,
    brightness: f32,
) -> u32 {
    let snow = snow.clamp(0.0, 1.0);
    let decoration = gradient * wave_mult;
    let mix = (decoration + (1.0 - decoration) * snow) * brightness;
    let channel = |c: f32| {
        let tint = lerp_to_white((c.clamp(0.0, 1.0) * 255.0).round() as u32, snow);
        (tint as f32 * mix).round().clamp(0.0, 255.0) as u32
    };
    channel(base_rgb[2]) << 16 | channel(base_rgb[1]) << 8 | channel(base_rgb[0])
}

#[inline]
fn hash2d(x: f32, y: f32) -> f32 {
    let mut px = (x * 0.1031).fract();
    let mut py = (y * 0.1031).fract();
    let mut pz = (x * 0.1031).fract();
    if px < 0.0 {
        px += 1.0;
    }
    if py < 0.0 {
        py += 1.0;
    }
    if pz < 0.0 {
        pz += 1.0;
    }
    let d = px * (py + 33.33) + py * (pz + 33.33) + pz * (px + 33.33);
    px += d;
    py += d;
    pz += d;
    ((px + py) * pz).rem_euclid(1.0)
}

#[inline]
fn mix_direction(from: [f32; 2], to: [f32; 2], amount: f32) -> [f32; 2] {
    let angle = (from[0] * to[1] - from[1] * to[0]).atan2(from[0] * to[0] + from[1] * to[1])
        * amount.clamp(0.0, 1.0);
    let (s, c) = angle.sin_cos();
    [from[0] * c - from[1] * s, from[0] * s + from[1] * c]
}

#[inline]
fn cubic_bezier(p0: [f32; 3], p1: [f32; 3], p2: [f32; 3], p3: [f32; 3], t: f32) -> [f32; 3] {
    let inv = 1.0 - t;
    let a = inv * inv * inv;
    let b = 3.0 * inv * inv * t;
    let c = 3.0 * inv * t * t;
    let d = t * t * t;
    [
        a * p0[0] + b * p1[0] + c * p2[0] + d * p3[0],
        a * p0[1] + b * p1[1] + c * p2[1] + d * p3[1],
        a * p0[2] + b * p1[2] + c * p2[2] + d * p3[2],
    ]
}

/// Exact RGB -> HSV -> RGB hue shift (`GrassHueNoise.shiftHue`).
pub(crate) fn shift_hue_rgb(rgb: u32, delta_degrees: f32) -> [f32; 3] {
    let r = ((rgb >> 16) & 0xFF) as f32 / 255.0;
    let g = ((rgb >> 8) & 0xFF) as f32 / 255.0;
    let b = (rgb & 0xFF) as f32 / 255.0;
    if delta_degrees.abs() < 0.01 {
        return [r, g, b];
    }
    let max = r.max(g).max(b);
    let min = r.min(g).min(b);
    let d = max - min;
    if d < 1e-5 {
        return [r, g, b];
    }
    let mut h = if (max - r).abs() < 1e-5 {
        ((g - b) / d) % 6.0
    } else if (max - g).abs() < 1e-5 {
        (b - r) / d + 2.0
    } else {
        (r - g) / d + 4.0
    };
    h = (h * 60.0 + delta_degrees).rem_euclid(360.0);
    let s = d / max;
    let v = max;
    let c = v * s;
    let x = c * (1.0 - ((h / 60.0) % 2.0 - 1.0).abs());
    let m = v - c;
    let (rr, gg, bb) = match (h / 60.0) as i32 {
        0 => (c, x, 0.0),
        1 => (x, c, 0.0),
        2 => (0.0, c, x),
        3 => (0.0, x, c),
        4 => (x, 0.0, c),
        _ => (c, 0.0, x),
    };
    // `java.awt.Color.HSBtoRGB` packs each channel with `(int)(v * 255 + 0.5)`;
    // retain those 8-bit values before later grass shading, as Java does.
    let channel = |v: f32| ((v.clamp(0.0, 1.0) * 255.0 + 0.5).floor() as u32) as f32 / 255.0;
    [channel(rr + m), channel(gg + m), channel(bb + m)]
}

/// Returns the flower petal RGB color for small vanilla flowers (`FlowerDensity` companion filter).
fn flower_petal_rgb(block_name: &str) -> Option<u32> {
    match block_name {
        "minecraft:dandelion" => Some(0xFED83D),
        "minecraft:golden_dandelion" => Some(0xF2C230),
        "minecraft:poppy" => Some(0xD82C20),
        "minecraft:blue_orchid" => Some(0x3AB3DA),
        "minecraft:allium" => Some(0xB878F8),
        "minecraft:azure_bluet" => Some(0xE8EEF2),
        "minecraft:red_tulip" => Some(0xD83828),
        "minecraft:orange_tulip" => Some(0xF08020),
        "minecraft:white_tulip" => Some(0xF2F2EE),
        "minecraft:pink_tulip" => Some(0xF38BAA),
        "minecraft:oxeye_daisy" => Some(0xF4F4D8),
        "minecraft:cornflower" => Some(0x3C68DC),
        "minecraft:lily_of_the_valley" => Some(0xF5F7F5),
        "minecraft:wither_rose" => Some(0x282022),
        "minecraft:torchflower" => Some(0xFF9E2C),
        "minecraft:open_eyeblossom" => Some(0xFF8C1A),
        "minecraft:closed_eyeblossom" => Some(0x706878),
        _ => None,
    }
}

/// `GrassSectionBuilder.emitSection` reaches the swaying-plant companion pass only for a
/// dense-enabled, non-whitelisted `FlowerBlock`; whitelisted flowers take the earlier
/// whitelist branch instead.
fn flower_companion_petal_rgb(cfg: &GrassConfig, block_name: &str) -> Option<u32> {
    if !cfg.dense_flowers || cfg.plant_whitelist.contains(block_name) {
        return None;
    }
    flower_petal_rgb(block_name)
}

/// Exact deterministic companion flower offsets (`FlowerDensity.collectExtras`).
pub(crate) fn flower_companion_offsets(
    bx: i32,
    by: i32,
    bz: i32,
    neighbor_flowers: usize,
    base_offset: [f64; 2],
) -> Vec<[f64; 2]> {
    if neighbor_flowers == 0 {
        return Vec::new();
    }
    let packed = (((bx as i64) & 0x3ff_ffff) << 38)
        | (((bz as i64) & 0x3ff_ffff) << 12)
        | ((by as i64) & 0xfff);
    let seed = packed as u64 ^ FLOWER_SEED_SALT;
    let mut random = LegacyRandom::new(seed as i64);
    let count = neighbor_flowers.min(FLOWER_MAX_COMPANIONS);
    let mut out: Vec<[f64; 2]> = Vec::with_capacity(count);
    for _ in 0..count {
        for _ in 0..FLOWER_PLACEMENT_ATTEMPTS {
            // Preserve Java's exact `((nextDouble() - 0.5) * 2.0) * spread` float64 order.
            // Preserve Java's `((nextDouble() - 0.5) * 2.0) * spread` evaluation order.
            let ox = (random.next_double() - 0.5) * 2.0 * FLOWER_SPREAD;
            let oz = (random.next_double() - 0.5) * 2.0 * FLOWER_SPREAD;
            if !flower_offset_is_clear(ox, oz, base_offset, &out) {
                continue;
            }
            out.push([ox, oz]);
            break;
        }
    }
    out
}

fn flower_offset_is_clear(ox: f64, oz: f64, base_offset: [f64; 2], existing: &[[f64; 2]]) -> bool {
    let clear_of = |x: f64, z: f64| {
        let dx = (ox - x).abs();
        let dz = (oz - z).abs();
        if dx * dx + dz * dz < FLOWER_MIN_SPACING * FLOWER_MIN_SPACING {
            return false;
        }
        dx.min(dz) <= 0.8 * dx.max(dz)
    };
    // Java tests against the model's actual base flower offset before prior companions.
    clear_of(base_offset[0], base_offset[1]) && existing.iter().all(|p| clear_of(p[0], p[1]))
}

impl Game<'_> {
    /// `BlockColors.getTintSource(...).colorInWorld(...)` for grass geometry and particles,
    /// including the world's biome blend, biome modifiers and registered tint sources.
    fn grassier_grass_block_tint(
        &self,
        state: horizon_world::registry::BlockStateId,
        pos: [i32; 3],
    ) -> u32 {
        let chunks = &self.world.chunks;
        let (cx, cz) = (pos[0] >> 4, pos[2] >> 4);
        let region: [[Option<&horizon_client::chunk::Chunk>; 3]; 3] = std::array::from_fn(|dz| {
            std::array::from_fn(|dx| {
                chunks
                    .get(&(cx + dx as i32 - 1, cz + dz as i32 - 1))
                    .map(|chunk| &**chunk)
            })
        });
        self.pack.context.tables.block_tints(
            state,
            pos,
            &region,
            world_biomes!(self),
            self.streaming.biome_zoom,
            self.streaming.biome_blend,
            self.streaming.nether_shading,
        )(0)
        // Java's null BlockTintSource is passed as -1, which leaves white vertex tint.
        .unwrap_or(0xFFFFFF)
    }

    /// Java `GrassTrailField.nearGrassSurface`: test the center and four footprint
    /// offsets against the top of grass blocks or trail vegetation near the entity's feet.
    fn grassier_trail_near_surface(&self, x: f64, y: f64, z: f64, entity_width: f32) -> bool {
        let offset = f64::from(entity_width * 0.55).min(0.65);
        [
            (0.0, 0.0),
            (offset, 0.0),
            (-offset, 0.0),
            (0.0, offset),
            (0.0, -offset),
        ]
        .into_iter()
        .any(|(dx, dz)| {
            let bx = (x + dx).floor() as i32;
            let bz = (z + dz).floor() as i32;
            let top = (y + 0.25).floor() as i32;
            let bottom = (y - TRAIL_MAX_SURFACE_GAP).floor() as i32 - 1;
            for by in (bottom..=top).rev() {
                let state = self.world.block(bx, by, bz);
                let fact = self.res.facts().get(state);
                let name = fact.name.as_ref();
                let blade_plant = self.grassier_grass.config.grass_plants_as_blades
                    && CONVERTIBLE_GRASS_BLOCKS.contains(&name);
                let vegetation = fact.classes.iter().any(|c| c.ends_with("VegetationBlock"));
                let blacklisted = self.grassier_grass.config.is_plant_blacklisted(name);
                let swaying = vegetation && !blade_plant && !blacklisted;
                let trail_vegetation = blade_plant
                    || swaying
                    || self.grassier_grass.config.plant_whitelist.contains(name);
                let surface_y = if name == "minecraft:grass_block" {
                    Some(f64::from(by + 1))
                } else if trail_vegetation {
                    Some(f64::from(by))
                } else {
                    None
                };
                if surface_y.is_some_and(|surface| (y - surface).abs() <= TRAIL_MAX_SURFACE_GAP) {
                    return true;
                }
            }
            false
        })
    }

    pub(crate) fn has_grassier_grass_mod(&self) -> bool {
        self.gui.atlas.sprites.contains_key(GRASS_TAPERED_SPRITE)
            || self
                .mods
                .selected
                .iter()
                .any(|m| m.package.manifest.id == "grassiergrass")
    }

    fn grassier_grass_config_path(&self) -> PathBuf {
        Self::game_dir().join("config").join("grassier-grass.json")
    }

    fn grassier_grass_legacy_config_path(&self) -> PathBuf {
        Self::game_dir().join("config").join("grassiergrass.json")
    }

    /// Rebuilds the Java `GrassResourceReloadListener` snapshots after a successful pack reload.
    pub(crate) fn grassier_grass_resources_reloaded(&mut self) {
        if !self.grassier_grass.loaded && !self.grassier_grass.textures_loaded {
            return;
        }
        self.grassier_grass.noise_tex = None;
        self.grassier_grass.grainy_tex = None;
        self.grassier_grass.textures_loaded = false;
        self.grassier_grass.section_cache = Default::default();
        self.grassier_grass.section_meshes.clear();
        self.grassier_grass.section_cache_config = None;
        self.ensure_grassier_grass_loaded();
    }

    pub(crate) fn ensure_grassier_grass_loaded(&mut self) {
        if !self.grassier_grass.loaded {
            self.grassier_grass.loaded = true;
            let primary = self.grassier_grass_config_path();
            let legacy = self.grassier_grass_legacy_config_path();
            let path = if primary.exists() { &primary } else { &legacy };
            match std::fs::read_to_string(path) {
                Ok(raw) => match serde_json::from_str::<GrassConfig>(&raw) {
                    Ok(config) if config.validate_loaded().is_ok() => {
                        let mut config = config;
                        config.wind_direction_degrees =
                            config.wind_direction_degrees.rem_euclid(360.0);
                        config.plant_blacklist = config
                            .plant_blacklist
                            .iter()
                            .filter_map(|id| parse_plant_id(id))
                            .collect();
                        config.plant_whitelist = config
                            .plant_whitelist
                            .iter()
                            .filter_map(|id| parse_plant_id(id))
                            .collect();
                        self.grassier_grass.config = config;
                        if path == &legacy {
                            self.save_grassier_grass_config();
                        }
                    }
                    _ => {
                        let filename = path
                            .file_name()
                            .and_then(|s| s.to_str())
                            .unwrap_or("grassier-grass.json");
                        let stamp = chrono::Local::now().format("%Y%m%d-%H%M%S-%3f");
                        let mut backup = path.with_file_name(format!("{filename}.invalid-{stamp}"));
                        let mut suffix = 1u32;
                        while backup.exists() {
                            backup =
                                path.with_file_name(format!("{filename}.invalid-{stamp}-{suffix}"));
                            suffix += 1;
                        }
                        if std::fs::rename(path, backup).is_ok() {
                            self.save_grassier_grass_config();
                        }
                    }
                },
                Err(err) if err.kind() == std::io::ErrorKind::NotFound => {
                    self.save_grassier_grass_config();
                }
                Err(_) => {}
            }
        }
        if !self.grassier_grass.textures_loaded {
            self.grassier_grass.textures_loaded = true;
            if let Ok(bytes) = self
                .pack
                .source
                .read("assets/grassiergrass/textures/effect/noise.png")
            {
                self.grassier_grass.noise_tex = NoiseTexture::from_png_bytes(&bytes);
            }
            if let Ok(bytes) = self
                .pack
                .source
                .read("assets/grassiergrass/textures/effect/grainy.png")
            {
                self.grassier_grass.grainy_tex = NoiseTexture::from_png_bytes(&bytes);
            }
        }
    }

    pub(crate) fn save_grassier_grass_config(&self) {
        let path = self.grassier_grass_config_path();
        if let Some(parent) = path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        let Ok(json) = serde_json::to_string_pretty(&self.grassier_grass.config) else {
            return;
        };
        // `FabricConfig.save` writes a temporary file beside the config and moves it
        // into place (atomically where the platform allows), so a crash never leaves a
        // half-written config; the temporary file is removed either way.
        let tmp = path.with_extension("tmp");
        if std::fs::write(&tmp, json).is_err() {
            let _ = std::fs::remove_file(&tmp);
            return;
        }
        if std::fs::rename(&tmp, &path).is_err() {
            // Windows refuses to rename over an existing file; Java replaces it.
            let _ = std::fs::remove_file(&path);
            let _ = std::fs::rename(&tmp, &path);
        }
        let _ = std::fs::remove_file(&tmp);
    }

    /// Per-tick Grassier Grass setup: load the config and textures, and refresh model visibility
    /// once they arrive. Wind, trail and particle spawning follow Java's frame scheduling
    /// ([`Self::prepare_grassier_grass_frame`]); particle motion follows the client's
    /// `ParticleEngine` ([`Self::tick_grassier_blade_particles`]).
    pub(crate) fn tick_grassier_grass(&mut self) {
        if !self.has_grassier_grass_mod() {
            return;
        }
        let was_loaded = self.grassier_grass.loaded;
        self.ensure_grassier_grass_loaded();
        if !was_loaded {
            self.refresh_render_visibility();
        }
    }

    /// `GrassBladeParticle.tick` in `ParticleEngine`: constant horizontal glide from the wind
    /// uniform, no gravity or vertical drift, with its own fixed spawn-time glide speed.
    pub(crate) fn tick_grassier_blade_particles(&mut self) {
        if self.grassier_grass.particles.is_empty() {
            return;
        }
        let [wx, wz] = self.grassier_grass.current_wind_dir;
        self.grassier_grass.particles.retain_mut(|p| {
            p.age += 1;
            if p.age >= p.max_age {
                return false;
            }
            p.vx = f64::from(wx * p.glide_speed);
            p.vy = 0.0;
            p.vz = f64::from(wz * p.glide_speed);
            p.x += p.vx;
            p.y += p.vy;
            p.z += p.vz;
            p.previous_roll = p.roll;
            p.roll += p.roll_speed;
            true
        });
    }

    /// `GrassRenderPass.prepare`'s client-side work, once per rendered frame: the entity
    /// interaction trail (`GrassTrailField.update`) and wind particle spawning
    /// (`GrassWindParticles.tick`), both over the interpolated entities around the camera.
    pub(crate) fn prepare_grassier_grass_frame(&mut self, camera: glam::DVec3, alpha: f32) {
        if self.title.is_some() || !self.has_grassier_grass_mod() {
            return;
        }
        self.ensure_grassier_grass_loaded();
        // Java's order in the frame: `GrassWindParticles.tick` in `GrassRenderPass.prepare`,
        // then `GrassTrailField.update` and the uniform write in `GrassDrawDispatcher`.
        self.spawn_grassier_wind_particles(camera);
        self.grassier_grass.trail.recenter(camera.x, camera.z);
        self.grassier_grass.trail.decay();
        // `GrassTrailField.update`'s box: the whole trail texture, one block below the
        // camera to one above, and 16 blocks past that on each side.
        let origin = [
            self.grassier_grass.trail.origin_world_x,
            self.grassier_grass.trail.origin_world_z,
        ];
        let vertical = 16.0 + TRAIL_VERTICAL_REACH;
        let in_box = |min: [f64; 3], max: [f64; 3]| {
            max[0] >= origin[0]
                && min[0] <= origin[0] + TRAIL_WORLD_SIZE
                && max[2] >= origin[1]
                && min[2] <= origin[1] + TRAIL_WORLD_SIZE
                && max[1] >= camera.y - vertical
                && min[1] <= camera.y + vertical
        };
        let mut stamps: Vec<(f64, f64, f32, f32)> = Vec::new();
        {
            use super::entity::{Entity as _, entity_lists_of, for_each_entity};
            let lists = entity_lists_of!(self);
            for_each_entity!(lists, e => {
                // `getEntities` skips removed entities; the predicate is `isAlive`.
                if e.is_removed() || !e.is_alive() {
                    continue;
                }
                let at = e.previous_position().lerp(e.position(), f64::from(alpha));
                let bounds = e.bounds();
                let min = bounds.min_position();
                let max = bounds.max_position();
                if !in_box([min.x, min.y, min.z], [max.x, max.y, max.z]) {
                    continue;
                }
                let box_width = (max.x - min.x).max(max.z - min.z) as f32;
                let (radius, strength) = trail_stamp_params(box_width, e.bb_width());
                // `Entity.getY()` is the tick position, not the interpolated one.
                let feet = at.y + min.y - e.position().y;
                if self.grassier_trail_near_surface(at.x, feet, at.z, radius) {
                    stamps.push((at.x, at.z, radius, strength));
                }
            });
        }
        if let Some(p) = &self.player {
            // The local player is not one of `entity_lists!`'s rows.
            let at = self
                .previous_position
                .lerp(p.position, self.clock.camera_fraction());
            let bounds = p.bounds();
            let min = bounds.min_position();
            let max = bounds.max_position();
            if in_box([min.x, min.y, min.z], [max.x, max.y, max.z]) {
                let box_width = (max.x - min.x).max(max.z - min.z) as f32;
                let (radius, strength) = trail_stamp_params(box_width, p.dimensions.width);
                let feet = at.y + min.y - p.position.y;
                if self.grassier_trail_near_surface(at.x, feet, at.z, radius) {
                    stamps.push((at.x, at.z, radius, strength));
                }
            }
        }
        for (x, z, radius, strength) in stamps {
            self.grassier_grass.trail.stamp(x, z, radius, strength);
        }
        self.grassier_grass.last_uniform = self.grassier_grass.to_uniform(camera.x, camera.z);
    }

    /// `GrassWindParticles.tick`: consume the interval even when wind is below the
    /// threshold, then make ceil(8 * speed / 150) attempts, clamped to [1, 8].
    fn spawn_grassier_wind_particles(&mut self, camera: glam::DVec3) {
        let eff_speed = self.grassier_grass.current_wind_speed;
        let [wx, wz] = self.grassier_grass.current_wind_dir;
        let (px, pz) = (camera.x, camera.z);
        let cfg_visual_height = self.grassier_grass.config.visual_blade_height();
        let cfg_brightness = self.grassier_grass.config.grass_brightness;
        let cfg_blade_plants = self.grassier_grass.config.grass_plants_as_blades;
        let cfg_whitelist = self.grassier_grass.config.plant_whitelist.clone();
        let gt = self.world.game_time;
        if self.grassier_grass.config.blade_particles
            && gt.saturating_sub(self.grassier_grass.last_particle_spawn_tick)
                >= WIND_PARTICLE_SPAWN_INTERVAL_TICKS
        {
            self.grassier_grass.last_particle_spawn_tick = gt;
            if eff_speed >= WIND_PARTICLE_MIN_WIND_SPEED {
                let attempts = ((WIND_PARTICLE_MAX_ATTEMPTS as f32 * eff_speed
                    / WIND_PARTICLE_SPAWN_SPEED_DENOMINATOR)
                    .ceil() as usize)
                    .clamp(1, WIND_PARTICLE_MAX_ATTEMPTS);
                let facts = self.res.facts();
                for _ in 0..attempts {
                    let rx = px.floor() as i32
                        + self
                            .grassier_grass
                            .particle_random
                            .next_int_bound(33)
                            .unwrap_or(0)
                        - WIND_PARTICLE_HORIZONTAL_RADIUS;
                    let rz = pz.floor() as i32
                        + self
                            .grassier_grass
                            .particle_random
                            .next_int_bound(33)
                            .unwrap_or(0)
                        - WIND_PARTICLE_HORIZONTAL_RADIUS;
                    let y = self
                        .world
                        .world_surface(rx, rz, |state| facts.is_air(state))
                        - 1;
                    let state = self.world.block(rx, y, rz);
                    let blk = facts.get(state).name.as_ref();
                    // `GrassGeometry.RENDERS_GRASS`: grass blocks, convertible grass
                    // plants (no blacklist check here), whitelisted plants, grass slabs.
                    let is_grass_plant =
                        cfg_blade_plants && CONVERTIBLE_GRASS_BLOCKS.contains(&blk);
                    let is_whitelisted = cfg_whitelist.contains(blk);
                    let is_grass_slab = blk == "terrain_slabs:grass_slab";
                    if blk != "minecraft:grass_block"
                        && !is_grass_plant
                        && !is_whitelisted
                        && !is_grass_slab
                    {
                        continue;
                    }
                    // Java resolves BlockColors.getTintSource before it draws particle
                    // position/speed randoms; untinted states consume none of those draws.
                    if self.pack.context.tables.tint_source(state, 0).is_none() {
                        continue;
                    }
                    let canopy_y = if blk == "minecraft:grass_block" {
                        y as f32 + 1.0 + cfg_visual_height
                    } else if blk == "minecraft:tall_grass" {
                        // `grassCanopyTopY`: a tall grass upper half is one block above
                        // its lower-half origin; a lone lower half already is the origin.
                        let upper = self
                            .pack
                            .assets
                            .registry
                            .state(state)
                            .and_then(|state| state.properties.get("half"))
                            .is_some_and(|half| half == "upper");
                        y as f32 - f32::from(u8::from(upper)) + cfg_visual_height * 3.0
                    } else {
                        y as f32 + cfg_visual_height
                    };
                    let base_rgb = self.grassier_grass_block_tint(state, [rx, y, rz]);
                    let brightness = cfg_brightness * WIND_PARTICLE_COLOR_MULTIPLIER;
                    let rgb = [16, 8, 0].map(|shift| {
                        (((base_rgb >> shift) & 0xFF) as f32 * brightness)
                            .round()
                            .clamp(0.0, 255.0) as u32
                    });
                    let rgb = (rgb[0] << 16) | (rgb[1] << 8) | rgb[2];
                    let ox = self.grassier_grass.particle_random.next_double();
                    let oz = self.grassier_grass.particle_random.next_double();
                    let glide_variation_rand = self.grassier_grass.particle_random.next_float();
                    let glide_speed = wind_particle_glide_speed(
                        WIND_PARTICLE_GLIDE_SPEED * eff_speed / 100.0,
                        glide_variation_rand,
                    );
                    // `GrassWindParticles.tick` consumes one shared-RNG float for each
                    // candidate's glide variation before the particle constructor gets its own
                    // `RandomSource.create()` for lifetime and roll.
                    let mut random = horizon_client::random_source::create();
                    // Java constructor calls `random.nextInt(13)` (`nextInt(int)` in 26.3).
                    let max_age = WIND_PARTICLE_LIFETIME_BASE
                        + random
                            .next_int_bound(WIND_PARTICLE_LIFETIME_VARIATION as i32)
                            .unwrap_or(0) as u32;
                    let roll_speed = (0.1 + random.next_float() * 0.14)
                        * if random.next_boolean() { 1.0 } else { -1.0 };
                    let roll = random.next_float() * TAU;
                    self.grassier_grass.particles.push(GrassBladeParticle {
                        x: f64::from(rx) + ox,
                        y: f64::from(canopy_y),
                        z: f64::from(rz) + oz,
                        vx: f64::from(wx * glide_speed),
                        vy: 0.0,
                        vz: f64::from(wz * glide_speed),
                        glide_speed,
                        age: 0,
                        max_age,
                        max_size: WIND_PARTICLE_BLADE_SIZE,
                        roll,
                        previous_roll: roll,
                        roll_speed,
                        rgb,
                    });
                }
            }
        }
    }

    /// The GPU section builder's first slice: one section of blade geometry as
    /// [`GrassBladeVertex`]s, fed by the live Grassier state and the world. It covers the
    /// converted grass cases (grass block, short grass on ordinary support, tall grass's
    /// lower half); swaying plants and flower companions stay on the CPU stream.
    #[allow(dead_code)] // drawn by the Grassier GPU pass once it is wired into the world pass
    pub(crate) fn build_grassier_section_vertices(
        &self,
        origin: [i32; 3],
        camera: glam::DVec3,
        out: &mut Vec<horizon_client::gfx::grass_blades::GrassBladeVertex>,
    ) {
        if !self
            .gui
            .atlas
            .sprites
            .contains_key(match self.grassier_grass.config.grass_style {
                GrassStyle::Segmented => GRASS_SEGMENTED_SPRITE,
                GrassStyle::Tapered => GRASS_TAPERED_SPRITE,
            })
        {
            return;
        }
        let source = WorldGrassSource { game: self };
        self.build_grassier_baked_section(origin, camera, 18.0, &source, out);
    }

    /// Java `GrassSectionBuilder.emitBlock` geometry before the blade vertex shader: straight
    /// stacked quads, with the baked centreline, per-vertex colour/light, noise coordinates,
    /// and packed blade identity that `grass_blades.vsh` reconstructs and animates.
    fn build_grassier_baked_section<S: GrassSectionSource>(
        &self,
        origin: [i32; 3],
        camera: glam::DVec3,
        exclude_inner_radius: f32,
        source: &S,
        out: &mut Vec<horizon_client::gfx::grass_blades::GrassBladeVertex>,
    ) {
        use horizon_client::gfx::grass_blades::GrassBladeVertex;
        let cfg = &self.grassier_grass.config;
        let base = [origin[0] * 16, origin[1] * 16, origin[2] * 16];
        for lx in 0..16 {
            for ly in 0..16 {
                for lz in 0..16 {
                    let wp = [base[0] + lx, base[1] + ly, base[2] + lz];
                    if exclude_inner_radius > 0.0 {
                        let dx = (wp[0] as f64 + 0.5 - camera.x) as f32;
                        let dz = (wp[2] as f64 + 0.5 - camera.z) as f32;
                        if dx * dx + dz * dz <= exclude_inner_radius * exclude_inner_radius {
                            continue;
                        }
                    }
                    let name = source.block_name(wp);
                    if cfg.is_plant_blacklisted(name) {
                        continue;
                    }
                    let above_pos = [wp[0], wp[1] + 1, wp[2]];
                    let above = source.block_name(above_pos);
                    let converted_short =
                        above == "minecraft:short_grass" && cfg.is_blade_grass_plant(above);
                    let through_snow = cfg.grass_through_snow && above == "minecraft:snow";
                    let (base_y_local, height_class, len_mult, light_pos, tint_pos, snow_covered) =
                        if name == "minecraft:grass_block" {
                            if (source.snowy(wp) && !through_snow)
                                || (above != "minecraft:air" && !through_snow && !converted_short)
                            {
                                continue;
                            }
                            (
                                ly as f32 + 1.0,
                                if converted_short { 1 } else { 0 },
                                1.0,
                                above_pos,
                                wp,
                                source.snow_covered(wp),
                            )
                        } else if name == "terrain_slabs:grass_slab" {
                            if (source.snowy(wp) && !through_snow)
                                || (above != "minecraft:air" && !through_snow && !converted_short)
                            {
                                continue;
                            }
                            (
                                ly as f32
                                    + if source.grass_slab_bottom(wp) {
                                        0.5
                                    } else {
                                        1.0
                                    },
                                if converted_short { 1 } else { 0 },
                                1.0,
                                above_pos,
                                wp,
                                source.snow_covered(wp),
                            )
                        } else if name == "minecraft:short_grass" && cfg.is_blade_grass_plant(name)
                        {
                            let below = source.block_name([wp[0], wp[1] - 1, wp[2]]);
                            if below == "minecraft:grass_block"
                                || below == "terrain_slabs:grass_slab"
                            {
                                continue;
                            }
                            let below_slab = [wp[0], wp[1] - 1, wp[2]];
                            let slab_shift = if source.block_name(below_slab)
                                == "terrain_slabs:grass_slab"
                                && source.grass_slab_bottom(below_slab)
                            {
                                -0.5
                            } else {
                                0.0
                            };
                            (
                                ly as f32 + slab_shift,
                                1,
                                1.0,
                                wp,
                                wp,
                                source.snow_covered(wp),
                            )
                        } else if name == "minecraft:tall_grass"
                            && !source.half_upper(wp)
                            && cfg.is_blade_grass_plant(name)
                        {
                            let support = [wp[0], wp[1] - 1, wp[2]];
                            let slab_offset = if source.block_name(support)
                                == "terrain_slabs:grass_slab"
                                && source.grass_slab_bottom(support)
                            {
                                -0.5
                            } else {
                                0.0
                            };
                            (
                                ly as f32 + slab_offset,
                                2,
                                3.0,
                                wp,
                                wp,
                                source.snow_covered(wp),
                            )
                        } else {
                            continue;
                        };
                    let light_byte = source.light(light_pos);
                    let rgb = source.grass_tint(tint_pos);
                    let block_dx = (wp[0] as f64 + 0.5 - camera.x) as f32;
                    let block_dz = (wp[2] as f64 + 0.5 - camera.z) as f32;
                    let distance_sqr = block_dx * block_dx + block_dz * block_dz;
                    let blades =
                        block_blade_count(cfg.blades_per_block, distance_sqr, cfg.render_lod);
                    let segments = block_segment_count(distance_sqr, cfg.render_lod);
                    let mut random = LegacyRandom::new(block_pos_as_long(wp[0], wp[1], wp[2]));
                    for blade in 0..blades {
                        let fx = 0.08 + random.next_float();
                        let fz = 0.08 + random.next_float();
                        let angle = quantized_blade_angle(random.next_float() * TAU);
                        let world_x = wp[0] as f32 + fx;
                        let world_z = wp[2] as f32 + fz;
                        let nu = (world_x / NOISE_WORLD_TILE_BLOCKS).rem_euclid(1.0);
                        let nv = (world_z / NOISE_WORLD_TILE_BLOCKS).rem_euclid(1.0);
                        let raw_height = self
                            .grassier_grass
                            .noise_tex
                            .as_ref()
                            .map(|noise| noise.sample_smooth_r(nu, nv))
                            .unwrap_or(0.5 + 0.35 * ((nu * TAU).sin() * (nv * TAU).cos()));
                        let height_noise = smoothstep(
                            0.0,
                            1.0,
                            ((raw_height - HEIGHT_NOISE_BIAS) * HEIGHT_NOISE_CONTRAST
                                + HEIGHT_NOISE_BIAS)
                                .clamp(0.0, 1.0),
                        );
                        if cfg.grass_sparsity > 0.0
                            && !keep_blade(
                                height_noise,
                                blade_sparsity_random(wp[0], wp[1], wp[2], blade as i32),
                                cfg.grass_sparsity,
                            )
                        {
                            continue;
                        }
                        let height_mult = HEIGHT_NOISE_SHORT_MULTIPLIER
                            + (HEIGHT_NOISE_TALL_MULTIPLIER - HEIGHT_NOISE_SHORT_MULTIPLIER)
                                * height_noise;
                        let angle_bucket = (angle / TAU * 31.0).floor().clamp(0.0, 31.0);
                        let blade_random = smoothstep(
                            0.0,
                            1.0,
                            hash2d(
                                nu + angle_bucket * 0.071,
                                nv + f32::from(height_class) * 13.37,
                            ),
                        );
                        let per_height = PER_BLADE_HEIGHT_MIN
                            + (PER_BLADE_HEIGHT_MAX - PER_BLADE_HEIGHT_MIN) * blade_random;
                        let base_length = cfg.visual_blade_height() * len_mult;
                        let blade_length = (base_length
                            + (base_length * (height_mult - 1.0) * REGIONAL_LENGTH_FRACTION
                                + base_length * (per_height - 1.0))
                                * cfg.height_variation)
                            .max(MIN_BLADE_LENGTH);
                        let hue_noise = self
                            .grassier_grass
                            .grainy_tex
                            .as_ref()
                            .map(|grainy| {
                                grainy.sample_nearest_r(
                                    (world_x / HUE_TILE_BLOCKS).rem_euclid(1.0),
                                    (world_z / HUE_TILE_BLOCKS).rem_euclid(1.0),
                                )
                            })
                            .unwrap_or(0.5);
                        let hue_turns = (hue_noise - 0.5) * HUE_VARIATION_RANGE
                            + (angle / TAU - 0.5) * cfg.blade_hue_jitter_degrees / 180.0;
                        let base_rgb = shift_hue_rgb(rgb, hue_turns * 360.0);
                        let snow_coverage = self
                            .grassier_grass
                            .noise_tex
                            .as_ref()
                            .map(|noise| noise.sample_smooth_r(nu, nv))
                            .unwrap_or(0.5);
                        let side_angle = angle_bucket / 31.0 * TAU;
                        let side = [side_angle.cos(), side_angle.sin()];
                        for seg in 0..segments {
                            let h0 = seg as f32 / segments as f32;
                            let h1 = (seg + 1) as f32 / segments as f32;
                            let p0 = [
                                lx as f32 + fx,
                                base_y_local + cfg.visual_blade_height() * len_mult * h0,
                                lz as f32 + fz,
                            ];
                            let p1 = [
                                lx as f32 + fx,
                                base_y_local + cfg.visual_blade_height() * len_mult * h1,
                                lz as f32 + fz,
                            ];
                            let width0 = blade_width_at(h0, cfg.grass_style, 1.0);
                            let width1 = blade_width_at(h1, cfg.grass_style, 1.0);
                            let quad = [
                                (
                                    [p0[0] - side[0] * width0, p0[1], p0[2] - side[1] * width0],
                                    false,
                                    h0,
                                    0.0,
                                ),
                                (
                                    [p0[0] + side[0] * width0, p0[1], p0[2] + side[1] * width0],
                                    true,
                                    h0,
                                    1.0,
                                ),
                                (
                                    [p1[0] + side[0] * width1, p1[1], p1[2] + side[1] * width1],
                                    true,
                                    h1,
                                    1.0,
                                ),
                                (
                                    [p1[0] - side[0] * width1, p1[1], p1[2] - side[1] * width1],
                                    false,
                                    h1,
                                    0.0,
                                ),
                            ];
                            for (position, right, h, u) in quad {
                                let snow = shade_snow_blend(
                                    snow_covered,
                                    blade_length / base_length.max(0.001),
                                    snow_coverage,
                                    h,
                                );
                                let tint = [0, 1, 2].map(|channel| {
                                    lerp_to_white(
                                        (base_rgb[channel].clamp(0.0, 1.0) * 255.0).round() as u32,
                                        snow,
                                    ) as u8
                                });
                                let noise = GrassBladeVertex::noise_coord_bytes([nu, nv]);
                                out.push(GrassBladeVertex {
                                    position,
                                    color: [
                                        tint[0],
                                        tint[1],
                                        tint[2],
                                        GrassBladeVertex::pack_alpha(
                                            right,
                                            height_class,
                                            angle_bucket as u8,
                                        ),
                                    ],
                                    uv0: [u, snow],
                                    uv2: GrassBladeVertex::light_uv(
                                        light_byte & 15,
                                        light_byte >> 4,
                                    ),
                                    normal: [
                                        noise[0],
                                        noise[1],
                                        GrassBladeVertex::snorm8(h * 2.0 - 1.0),
                                        0,
                                    ],
                                });
                            }
                        }
                    }
                }
            }
        }
    }

    /// [`Self::build_grassier_section_vertices`] against any source of blocks, so the
    /// geometry can be tested without a world.
    #[allow(dead_code)] // see `build_grassier_section_vertices`
    pub(crate) fn build_grassier_section_from<S: GrassSectionSource>(
        &self,
        origin: [i32; 3],
        camera: glam::DVec3,
        source: &S,
        sprite: horizon_client::hud::Rect,
        out: &mut Vec<horizon_client::gfx::grass_blades::GrassBladeVertex>,
    ) {
        use horizon_client::gfx::grass_blades::GrassBladeVertex;
        let cfg = &self.grassier_grass.config;
        let wind_dir = self.grassier_grass.current_wind_dir;
        let wind_intensity_base = (self.grassier_grass.current_wind_speed / 100.0).max(0.0);
        let scroll = self.grassier_grass.wind_noise_scroll;
        let flutter_phase = self.grassier_grass.wind_flutter_phase;
        let vis_height = cfg.visual_blade_height();
        let is_segmented = cfg.grass_style == GrassStyle::Segmented;
        let base = [
            origin[0] as f32 * 16.0,
            origin[1] as f32 * 16.0,
            origin[2] as f32 * 16.0,
        ];
        for lx in 0..16 {
            for ly in 0..16 {
                for lz in 0..16 {
                    let wp = [
                        origin[0] * 16 + lx,
                        origin[1] * 16 + ly,
                        origin[2] * 16 + lz,
                    ];
                    let name = source.block_name(wp);
                    let above_pos = [wp[0], wp[1] + 1, wp[2]];
                    let above = source.block_name(above_pos);
                    // `GrassSectionBuilder.emitSection`: grass blocks render through a snow
                    // layer only when enabled, and consume convertible short grass as height
                    // class 1 while remaining field-height.
                    let converted_short_above =
                        above == "minecraft:short_grass" && cfg.is_blade_grass_plant(above);
                    let through_snow = cfg.grass_through_snow && above == "minecraft:snow";
                    let (base_y, len_mult, height_class, light_pos, model_pos) = if name
                        == "minecraft:grass_block"
                    {
                        if (source.snowy(wp) && !through_snow)
                            || (above != "minecraft:air" && !through_snow && !converted_short_above)
                        {
                            continue;
                        }
                        (
                            wp[1] as f32 + 1.0,
                            1.0,
                            if converted_short_above { 1 } else { 0 },
                            above_pos,
                            wp,
                        )
                    } else if name == "minecraft:short_grass" && cfg.is_blade_grass_plant(name) {
                        let below = source.block_name([wp[0], wp[1] - 1, wp[2]]);
                        if below == "minecraft:grass_block" || below == "terrain_slabs:grass_slab" {
                            continue;
                        }
                        (wp[1] as f32, 1.0, 0u8, wp, wp)
                    } else if name == "minecraft:tall_grass"
                        && !source.half_upper(wp)
                        && cfg.is_blade_grass_plant(name)
                    {
                        (wp[1] as f32, 3.0, 2u8, wp, wp)
                    } else {
                        continue;
                    };
                    let light_byte = source.light(light_pos);
                    let sky_resp = (f32::from(light_byte >> 4) / 15.0).clamp(0.0, 1.0);
                    let wind_intensity = wind_intensity_base * sky_resp;
                    let wind_amount = wind_intensity.clamp(0.0, 1.0);
                    let noise_bias = (wind_intensity / MAX_WIND_INTENSITY).clamp(0.0, 1.0);
                    let biome_rgb = source.grass_tint(model_pos);
                    let snow_covered = source.snow_covered(model_pos);
                    let block_dx = (f64::from(wp[0]) + 0.5 - camera.x) as f32;
                    let block_dz = (f64::from(wp[2]) + 0.5 - camera.z) as f32;
                    let distance_sqr = block_dx * block_dx + block_dz * block_dz;
                    let blades_here =
                        block_blade_count(cfg.blades_per_block, distance_sqr, cfg.render_lod);
                    let segs = block_segment_count(distance_sqr, cfg.render_lod);
                    let mut blade_random =
                        LegacyRandom::new(block_pos_as_long(wp[0], wp[1], wp[2]));
                    for bi in 0..blades_here {
                        let fx = 0.08 + blade_random.next_float();
                        let fz = 0.08 + blade_random.next_float();
                        let angle = quantized_blade_angle(blade_random.next_float() * TAU);
                        let wx = f64::from(wp[0]) + f64::from(fx);
                        let wz = f64::from(wp[2]) + f64::from(fz);
                        let nu = (wx as f32 / NOISE_WORLD_TILE_BLOCKS).rem_euclid(1.0);
                        let nv = (wz as f32 / NOISE_WORLD_TILE_BLOCKS).rem_euclid(1.0);
                        let (raw_h_noise, clump) = if let Some(nt) =
                            self.grassier_grass.noise_tex.as_ref()
                        {
                            (
                                nt.sample_smooth_r(nu, nv),
                                nt.sample_clump_gba(nu * CLUMP_COORD_SCALE, nv * CLUMP_COORD_SCALE),
                            )
                        } else {
                            let h = 0.5 + 0.35 * ((nu * TAU).sin() * (nv * TAU).cos());
                            (h, [0.5, 0.5, 0.4])
                        };
                        let h_noise = smoothstep(
                            0.0,
                            1.0,
                            ((raw_h_noise - HEIGHT_NOISE_BIAS) * HEIGHT_NOISE_CONTRAST
                                + HEIGHT_NOISE_BIAS)
                                .clamp(0.0, 1.0),
                        );
                        if cfg.grass_sparsity > 0.0 {
                            let sparsity_rand =
                                blade_sparsity_random(wp[0], wp[1], wp[2], bi as i32);
                            if !keep_blade(h_noise, sparsity_rand, cfg.grass_sparsity) {
                                continue;
                            }
                        }
                        let clump_inf = 0.6 + 0.4 * (1.0 - smoothstep(0.25, 0.85, clump[2]));
                        let clump_w_mult = 1.0
                            + (CLUMP_WIDTH_MIN
                                + (CLUMP_WIDTH_MAX - CLUMP_WIDTH_MIN)
                                    * smoothstep(0.0, 1.0, clump[1])
                                - 1.0)
                                * clump_inf;
                        let height_mult = HEIGHT_NOISE_SHORT_MULTIPLIER
                            + (HEIGHT_NOISE_TALL_MULTIPLIER - HEIGHT_NOISE_SHORT_MULTIPLIER)
                                * h_noise;
                        let base_len = vis_height * len_mult;
                        let angle_bucket = (angle / TAU * 31.0).floor().clamp(0.0, 31.0);
                        let blade_rand = smoothstep(
                            0.0,
                            1.0,
                            hash2d(
                                nu + angle_bucket * 0.071,
                                nv + f32::from(height_class) * 13.37,
                            ),
                        );
                        let per_h_mult = PER_BLADE_HEIGHT_MIN
                            + (PER_BLADE_HEIGHT_MAX - PER_BLADE_HEIGHT_MIN) * blade_rand;
                        let per_w_mult = (1.0 + PER_BLADE_WIDTH_COMPENSATION)
                            - 2.0 * PER_BLADE_WIDTH_COMPENSATION * blade_rand;
                        let reg_extra = base_len * (height_mult - 1.0) * REGIONAL_LENGTH_FRACTION;
                        let per_extra = base_len * (per_h_mult - 1.0);
                        let blade_len = (base_len + (reg_extra + per_extra) * cfg.height_variation)
                            .max(MIN_BLADE_LENGTH);
                        let anim_len = blade_len.max(DEFAULT_ANIMATION_BLADE_LENGTH * len_mult);
                        let width_mult = cfg.blade_width * clump_w_mult * per_w_mult;
                        let drawn_half_width = if is_segmented {
                            BAKED_SEGMENTED_WIDTH
                        } else {
                            BAKED_BASE_WIDTH * TAPERED_WIDTH_SCALE
                        } * width_mult;
                        let band_u = if is_segmented {
                            segmented_band_u(nu, nv)
                        } else {
                            0.0
                        };
                        let wind_noise = self
                            .grassier_grass
                            .noise_tex
                            .as_ref()
                            .map(|nt| {
                                nt.sample_smooth_r(
                                    nu * NOISE_SCALE + scroll[0],
                                    nv * NOISE_SCALE + scroll[1],
                                )
                            })
                            .unwrap_or(0.5 + 0.4 * ((nu * NOISE_SCALE + scroll[0]) * TAU).sin());
                        let local_wind = wind_noise + (1.0 - wind_noise) * noise_bias;
                        let lean_rand = hash2d(nu + 43.17, nv + 11.91)
                            * (1.0 - CLUMP_LEAN_COHESION * clump_inf)
                            + clump[1] * (CLUMP_LEAN_COHESION * clump_inf);
                        let lean_resp =
                            LEAN_RESPONSE_MIN + (LEAN_RESPONSE_MAX - LEAN_RESPONSE_MIN) * lean_rand;
                        let mut resisted = local_wind * wind_amount * lean_resp;
                        let mut wind_rot = resisted.clamp(0.0, 1.0) * MAX_ROTATION_RADIANS;
                        let (trail_dir, trail_eff) = self.grassier_grass.trail.sample(wx, wz);
                        let tw_mult = 1.0 - trail_eff * TRAIL_WIND_SUPPRESSION;
                        resisted *= tw_mult;
                        wind_rot *= tw_mult;
                        let trail_rot = trail_eff * MAX_ROTATION_RADIANS;
                        let inward_rot = clump[2].clamp(0.0, 1.0).powf(CLUMP_INWARD_DISTANCE_CURVE)
                            * CLUMP_INWARD_ROTATION
                            * (1.0 - wind_amount);
                        let active_rot = wind_rot + trail_rot;
                        let active_dir =
                            mix_direction(wind_dir, trail_dir, trail_rot / active_rot.max(0.0001));
                        let to_clump = self
                            .grassier_grass
                            .noise_tex
                            .as_ref()
                            .map(|nt| {
                                clump_to_center_dir(
                                    nt,
                                    nu * CLUMP_COORD_SCALE,
                                    nv * CLUMP_COORD_SCALE,
                                )
                            })
                            .unwrap_or([0.0, 0.0]);
                        let to_clump_len =
                            (to_clump[0] * to_clump[0] + to_clump[1] * to_clump[1]).sqrt();
                        let rest_dir = if to_clump_len > 0.001 {
                            [to_clump[0] / to_clump_len, to_clump[1] / to_clump_len]
                        } else {
                            active_dir
                        };
                        let lean_dir = mix_direction(
                            rest_dir,
                            active_dir,
                            active_rot / (inward_rot + active_rot).max(0.0001),
                        );
                        let lean_vec = [
                            wind_dir[0] * wind_rot
                                + trail_dir[0] * trail_rot
                                + to_clump[0] * inward_rot,
                            wind_dir[1] * wind_rot
                                + trail_dir[1] * trail_rot
                                + to_clump[1] * inward_rot,
                        ];
                        let rotation = (lean_vec[0] * lean_vec[0] + lean_vec[1] * lean_vec[1])
                            .sqrt()
                            .clamp(0.0, MAX_ROTATION_RADIANS);
                        let cross_lean = [-lean_dir[1], lean_dir[0]];
                        let wind_force = resisted.max(trail_eff).clamp(0.0, 1.0);
                        let base_pt = [
                            (wx - camera.x) as f32,
                            (base_y - camera.y as f32),
                            (wz - camera.z) as f32,
                        ];
                        let bend_eligibility = smoothstep(0.0, 0.1, h_noise)
                            .max(if height_class >= 2 { 1.0 } else { 0.0 });
                        let wind_curve_resp = smoothstep(0.0, WIND_CURVE_PEAK_ROTATION, rotation)
                            * (1.0
                                - smoothstep(
                                    WIND_CURVE_PEAK_ROTATION,
                                    MAX_ROTATION_RADIANS,
                                    rotation,
                                ));
                        let wind_curve_rot = WIND_CURVE_ROTATION
                            * wind_curve_resp
                            * bend_eligibility
                            * (1.0 - trail_eff * TRAIL_CURVE_SUPPRESSION);
                        let rest_rand = hash2d(nu + 7.13, nv + 91.77)
                            * (1.0 - CLUMP_REST_COHESION * clump_inf)
                            + clump[0] * (CLUMP_REST_COHESION * clump_inf);
                        let rest_fade = 1.0 - smoothstep(0.0, REST_CURVE_FADE_END, wind_force);
                        let rest_rot = (REST_CURVE_ROTATION_MIN
                            + (REST_CURVE_ROTATION_MAX - REST_CURVE_ROTATION_MIN) * rest_rand)
                            * rest_fade
                            * (bend_eligibility + 0.25)
                            * (1.0 - trail_eff * TRAIL_CURVE_SUPPRESSION);
                        let calmness = 1.0 - smoothstep(0.25, 0.85, wind_force);
                        let bend_phase = nu * 97.0 + nv * 151.0;
                        let speed_rand = hash2d(
                            nu + angle_bucket * 1.913 + 73.17,
                            nv + f32::from(height_class) * 11.71 + 29.43,
                        );
                        let speed_step = (FLUTTER_SPEED_MIN_STEP
                            + (FLUTTER_SPEED_MAX_STEP + 1.0 - FLUTTER_SPEED_MIN_STEP) * speed_rand)
                            .floor();
                        let bend =
                            (flutter_phase * (speed_step / FLUTTER_SPEED_STEPS) + bend_phase).sin()
                                * BEND_AMOUNT
                                * anim_len
                                * bend_eligibility
                                * calmness
                                * (1.0 - trail_eff * TRAIL_FLUTTER_SUPPRESSION);
                        let rot_pt = |h: f32, r: f32, bx_off: f32| -> [f32; 3] {
                            let (sr, cr) = r.sin_cos();
                            [
                                base_pt[0]
                                    + lean_dir[0] * sr * anim_len * h
                                    + cross_lean[0] * bx_off,
                                base_pt[1] + cr * blade_len * h,
                                base_pt[2]
                                    + lean_dir[1] * sr * anim_len * h
                                    + cross_lean[1] * bx_off,
                            ]
                        };
                        let lo_ctrl = rot_pt(
                            BEND_LOWER_CONTROL_HEIGHT,
                            rotation
                                + wind_curve_rot * WIND_CURVE_LOWER_ROTATION_FRACTION
                                + rest_rot * WIND_CURVE_LOWER_ROTATION_FRACTION,
                            0.0,
                        );
                        let hi_ctrl = rot_pt(
                            BEND_UPPER_CONTROL_HEIGHT,
                            rotation
                                + wind_curve_rot * WIND_CURVE_UPPER_ROTATION_FRACTION
                                + rest_rot * WIND_CURVE_UPPER_ROTATION_FRACTION,
                            bend * BEND_UPPER_CONTROL_FRACTION,
                        );
                        let tip_pt = rot_pt(1.0, rotation + wind_curve_rot + rest_rot, bend);
                        let side_ang = (angle_bucket / 31.0) * TAU;
                        let orig_side = [side_ang.cos(), side_ang.sin()];
                        let to_cam = [-base_pt[0], -base_pt[2]];
                        let cdist = (to_cam[0] * to_cam[0] + to_cam[1] * to_cam[1]).sqrt();
                        let side_for = |h: f32| -> [f32; 2] {
                            if cdist < 0.001 || h < CAMERA_FACE_MIN_HEIGHT {
                                return orig_side;
                            }
                            let mut cs = [-to_cam[1] / cdist, to_cam[0] / cdist];
                            if cs[0] * orig_side[0] + cs[1] * orig_side[1] < 0.0 {
                                cs = [-cs[0], -cs[1]];
                            }
                            let edge_on = 1.0 - (orig_side[0] * cs[0] + orig_side[1] * cs[1]).abs();
                            let df = 1.0
                                - smoothstep(
                                    CAMERA_FACE_START_DISTANCE,
                                    CAMERA_FACE_END_DISTANCE,
                                    cdist,
                                );
                            let amt = CAMERA_FACE_STRENGTH * edge_on * df;
                            let mx = orig_side[0] + (cs[0] - orig_side[0]) * amt;
                            let mz = orig_side[1] + (cs[1] - orig_side[1]) * amt;
                            let ml = (mx * mx + mz * mz).sqrt().max(1e-5);
                            [mx / ml, mz / ml]
                        };
                        let hue_noise = self
                            .grassier_grass
                            .grainy_tex
                            .as_ref()
                            .map(|gt| {
                                gt.sample_nearest_r(
                                    (wx as f32 / HUE_TILE_BLOCKS).rem_euclid(1.0),
                                    (wz as f32 / HUE_TILE_BLOCKS).rem_euclid(1.0),
                                )
                            })
                            .unwrap_or(0.5);
                        let snow_coverage = self
                            .grassier_grass
                            .noise_tex
                            .as_ref()
                            .map(|nt| nt.sample_smooth_r(nu, nv))
                            .unwrap_or(0.5);
                        let hue_turns = (hue_noise - 0.5) * HUE_VARIATION_RANGE
                            + (angle / TAU - 0.5) * cfg.blade_hue_jitter_degrees / 180.0;
                        let base_rgb = shift_hue_rgb(biome_rgb, hue_turns * 360.0);
                        // The fragment shader owns the gradient/wave: the vertex only
                        // carries the snow-lerped tint.
                        let section_delta = [
                            base[0] - camera.x as f32,
                            base[1] - camera.y as f32,
                            base[2] - camera.z as f32,
                        ];
                        for s_idx in 0..segs {
                            let h0 = s_idx as f32 / segs as f32;
                            let h1 = (s_idx + 1) as f32 / segs as f32;
                            let next_c = cubic_bezier(base_pt, lo_ctrl, hi_ctrl, tip_pt, h1);
                            let prev_c = if s_idx == 0 {
                                base_pt
                            } else {
                                cubic_bezier(
                                    base_pt,
                                    lo_ctrl,
                                    hi_ctrl,
                                    tip_pt,
                                    s_idx as f32 / segs as f32,
                                )
                            };
                            for (h, at, right) in [
                                (h0, prev_c, false),
                                (h0, prev_c, true),
                                (h1, next_c, true),
                                (h1, next_c, false),
                            ] {
                                let snow_amt = shade_snow_blend(
                                    snow_covered,
                                    blade_len / base_len.max(0.001),
                                    snow_coverage,
                                    h,
                                );
                                let tint = [0, 1, 2].map(|c| {
                                    lerp_to_white(
                                        (base_rgb[c].clamp(0.0, 1.0) * 255.0).round() as u32,
                                        snow_amt,
                                    ) as f32
                                        / 255.0
                                });
                                let side = side_for(h);
                                let edge = if right { 1.0 } else { -1.0 };
                                let u = if is_segmented {
                                    sprite.u0 + (sprite.u1 - sprite.u0) * band_u
                                } else {
                                    sprite.u0
                                        + (sprite.u1 - sprite.u0) * 0.5
                                        + edge * (sprite.u1 - sprite.u0) * 0.5
                                };
                                out.push(GrassBladeVertex {
                                    position: [
                                        at[0] - section_delta[0]
                                            + side[0] * edge * drawn_half_width,
                                        at[1] - section_delta[1],
                                        at[2] - section_delta[2]
                                            + side[1] * edge * drawn_half_width,
                                    ],
                                    color: [
                                        (tint[0] * 255.0).round() as u8,
                                        (tint[1] * 255.0).round() as u8,
                                        (tint[2] * 255.0).round() as u8,
                                        GrassBladeVertex::pack_alpha(
                                            right,
                                            height_class,
                                            angle_bucket as u8,
                                        ),
                                    ],
                                    uv0: [u, snow_amt],
                                    uv2: GrassBladeVertex::light_uv(
                                        light_byte & 15,
                                        light_byte >> 4,
                                    ),
                                    normal: [
                                        GrassBladeVertex::noise_coord_bytes([nu, nv])[0],
                                        GrassBladeVertex::noise_coord_bytes([nu, nv])[1],
                                        GrassBladeVertex::snorm8(h * 2.0 - 1.0),
                                        0,
                                    ],
                                });
                            }
                        }
                    }
                }
            }
        }
    }

    /// Plans/builds a bounded number of GPU section meshes and returns the cached
    /// vertices camera-relative for a frame. The renderer pass consumes this buffer;
    /// section rebuilds stay on the main thread until the source snapshot is worker-safe.
    #[allow(dead_code)] // the world-pass bridge consumes this payload next
    pub(crate) fn prepare_grassier_gpu_sections(
        &mut self,
        camera: glam::DVec3,
    ) -> Vec<horizon_client::gfx::grass_blades::GrassBladeVertex> {
        if self.title.is_some() {
            return Vec::new();
        }
        if !self.has_grassier_grass_mod() {
            self.grassier_grass.section_cache = Default::default();
            self.grassier_grass.section_meshes.clear();
            self.grassier_grass.section_cache_config = None;
            self.grassier_grass.section_cache_camera_xz = None;
            return Vec::new();
        }
        self.ensure_grassier_grass_loaded();
        let range = horizon_client::gfx::grass_sections::GrassSectionRange::new(
            camera.to_array(),
            self.grassier_grass.config.render_radius as i32,
        );
        let config = self.grassier_grass.config.clone();
        let revision = self.world.revision;
        let membership_revision = self.world.chunks.membership_revision();
        let config_changed = self.grassier_grass.section_cache_config.as_ref() != Some(&config);
        let world_changed = self.grassier_grass.section_cache_world_revision != revision
            || self.grassier_grass.section_cache_membership_revision != membership_revision;
        if config_changed || world_changed {
            let cached: Vec<_> = self.grassier_grass.section_meshes.keys().copied().collect();
            for section in cached {
                self.grassier_grass.section_cache.mark_dirty(section);
            }
            self.grassier_grass.section_cache_config = Some(config.clone());
            self.grassier_grass.section_cache_world_revision = revision;
            self.grassier_grass.section_cache_membership_revision = membership_revision;
        }
        self.grassier_grass.section_cache.evict_out_of_range(&range);
        self.grassier_grass
            .section_meshes
            .retain(|section, _| range.in_range(*section));
        let previous_camera = self.grassier_grass.section_cache_camera_xz;
        let moved = previous_camera.is_none_or(|previous| {
            (camera.x - previous[0]).powi(2) + (camera.z - previous[1]).powi(2)
                >= horizon_client::gfx::grass_sections::GrassSectionRange::REFRESH_MOVE_THRESHOLD_SQR
        });
        if moved {
            // The CPU fallback and GPU section path meet at an 18-block ring. When that
            // ring moves, rebuild cached sections that intersect either the old or new
            // boundary; collected quads are also filtered against the current ring below.
            let crosses_fallback_ring = |section: [i32; 3], at: [f64; 2]| {
                let x0 = f64::from(section[0] * 16);
                let x1 = x0 + 16.0;
                let z0 = f64::from(section[2] * 16);
                let z1 = z0 + 16.0;
                let near_dx = if at[0] < x0 {
                    x0 - at[0]
                } else if at[0] > x1 {
                    at[0] - x1
                } else {
                    0.0
                };
                let near_dz = if at[1] < z0 {
                    z0 - at[1]
                } else if at[1] > z1 {
                    at[1] - z1
                } else {
                    0.0
                };
                let far_dx = (x0 - at[0]).abs().max((x1 - at[0]).abs());
                let far_dz = (z0 - at[1]).abs().max((z1 - at[1]).abs());
                near_dx * near_dx + near_dz * near_dz <= 18.0 * 18.0
                    && far_dx * far_dx + far_dz * far_dz >= 18.0 * 18.0
            };
            if let Some(previous) = previous_camera {
                let boundary: Vec<_> = self
                    .grassier_grass
                    .section_meshes
                    .keys()
                    .copied()
                    .filter(|section| {
                        crosses_fallback_ring(*section, previous)
                            || crosses_fallback_ring(*section, [camera.x, camera.z])
                    })
                    .collect();
                for section in boundary {
                    self.grassier_grass.section_cache.mark_dirty(section);
                }
            }
            self.grassier_grass.section_cache_camera_xz = Some([camera.x, camera.z]);
        }
        // The legacy CPU entity-stream fallback still covers the nearest 18 blocks.
        // Sections intersecting the outer edge are still built; their builder filters
        // individual anchors inside the fallback radius, avoiding both duplicates and a
        // one-section-wide coverage hole.
        let section_has_gpu_area = |section: [i32; 3]| {
            let min_x = f64::from(section[0] * 16);
            let max_x = min_x + 16.0;
            let min_z = f64::from(section[2] * 16);
            let max_z = min_z + 16.0;
            let dx = (min_x - camera.x).abs().max((max_x - camera.x).abs());
            let dz = (min_z - camera.z).abs().max((max_z - camera.z).abs());
            dx * dx + dz * dz > 18.0 * 18.0
        };
        let section_visible = |section: [i32; 3]| {
            let min = glam::Vec3::new(
                (section[0] * 16) as f32,
                (section[1] * 16) as f32,
                (section[2] * 16) as f32,
            );
            let max = min + glam::Vec3::splat(16.0);
            section_has_gpu_area(section)
                && self
                    .view_frustum
                    .is_none_or(|frusta| frusta.intersects(min, max))
        };
        let plan = self.grassier_grass.section_cache.plan(
            &range,
            config.render_lod,
            camera.to_array(),
            self.world.game_time,
            moved,
            |section| section_visible(section),
        );
        for step in plan {
            let section = match step {
                horizon_client::gfx::grass_sections::GrassSectionPlan::Build(section)
                | horizon_client::gfx::grass_sections::GrassSectionPlan::Refresh(section) => {
                    section
                }
            };
            let mut vertices = Vec::new();
            self.build_grassier_section_vertices(section, camera, &mut vertices);
            let mesh = horizon_client::gfx::grass_sections::GrassSectionMeshData {
                vertices,
                lod: range.lod(section, config.render_lod),
                built_at_tick: self.world.game_time,
            };
            self.grassier_grass
                .section_cache
                .insert_mesh(section, mesh.meta());
            self.grassier_grass.section_meshes.insert(section, mesh);
        }
        let mut frame = Vec::new();
        let mut visible: Vec<[i32; 3]> = range
            .sections()
            .into_iter()
            .filter(|section| section_visible(*section))
            .collect();
        visible.sort_by(|a, b| {
            let distance = |s: [i32; 3]| {
                let dx = (f64::from(s[0]) * 16.0 + 8.0) - camera.x;
                let dy = (f64::from(s[1]) * 16.0 + 8.0) - camera.y;
                let dz = (f64::from(s[2]) * 16.0 + 8.0) - camera.z;
                dx * dx + dy * dy + dz * dz
            };
            distance(*a).total_cmp(&distance(*b))
        });
        const MAX_GPU_VERTICES: usize =
            horizon_client::gfx::grass_blades::GrassBladesFrame::MAX_QUADS as usize * 4;
        for section in visible {
            let Some(mesh) = self.grassier_grass.section_meshes.get(&section) else {
                continue;
            };
            let origin = [
                (section[0] * 16) as f32 - camera.x as f32,
                (section[1] * 16) as f32 - camera.y as f32,
                (section[2] * 16) as f32 - camera.z as f32,
            ];
            let remaining = MAX_GPU_VERTICES.saturating_sub(frame.len());
            let mut taken = 0usize;
            for quad in mesh.vertices.chunks_exact(4) {
                if remaining.saturating_sub(taken) < 4 {
                    break;
                }
                let center_x = quad.iter().map(|v| v.position[0]).sum::<f32>() * 0.25 + origin[0];
                let center_z = quad.iter().map(|v| v.position[2]).sum::<f32>() * 0.25 + origin[2];
                let dx = center_x as f64 - camera.x;
                let dz = center_z as f64 - camera.z;
                // A cached section may have been built before the moving fallback ring
                // crossed it. Filter per blade until the bounded refresh reaches it.
                if dx * dx + dz * dz <= 18.0 * 18.0 {
                    continue;
                }
                frame.extend(quad.iter().copied().map(|mut vertex| {
                    for axis in 0..3 {
                        vertex.position[axis] += origin[axis];
                    }
                    vertex
                }));
                taken += 4;
            }
            if frame.len() >= MAX_GPU_VERTICES {
                break;
            }
        }
        frame
    }

    /// `GrassSectionBuilder.emitSwayingPlant`'s dense-flower companion pass, run when the
    /// FlowerBlock itself is processed (independent of its support block).
    #[allow(clippy::too_many_arguments)]
    fn emit_grassier_flower_companions(
        &self,
        bx: i32,
        by: i32,
        bz: i32,
        camera: glam::DVec3,
        sprite: horizon_client::hud::Rect,
        petal_rgb: u32,
        wind_dir: [f32; 2],
        wind_intensity_base: f32,
        out: &mut Vec<Vertex>,
    ) {
        let mut neighbor_flowers = 0usize;
        for (dx, dz) in [(0, -1), (1, 0), (0, 1), (-1, 0)] {
            let name: &str = &self
                .res
                .facts()
                .get(self.world.block(bx + dx, by, bz + dz))
                .name;
            if flower_petal_rgb(name).is_some() {
                neighbor_flowers += 1;
            }
        }
        let flower_state = self.world.block(bx, by, bz);
        let base_offset = self
            .pack
            .context
            .tables
            .offset(flower_state, bx, bz)
            .unwrap_or([0.0; 3]);
        let offsets = flower_companion_offsets(
            bx,
            by,
            bz,
            neighbor_flowers,
            [base_offset[0], base_offset[2]],
        );
        let light = horizon_client::block_entity_render::vertex_light(self.world.light(bx, by, bz));
        let sway =
            self.grassier_grass.plant_wave_phase.sin() * 0.04 * wind_intensity_base.clamp(0.1, 1.5);
        let stem_color = 0xFF3E_8B2E_u32;
        let petal_color = 0xFF00_0000
            | ((petal_rgb & 0xFF) << 16)
            | (petal_rgb & 0xFF00)
            | ((petal_rgb >> 16) & 0xFF);
        for [ox, oz] in offsets {
            // `emitPlant` gets companion `Vec3(ox, 0, oz)` as its whole offset; the original
            // flower's model offset participates only in FlowerDensity's spacing check.
            let fx = (f64::from(bx) + 0.5 + ox - camera.x) as f32;
            let fy = (f64::from(by) - camera.y) as f32;
            let fz = (f64::from(bz) + 0.5 + oz - camera.z) as f32;
            let half_width = 0.075_f32;
            let height = 0.34_f32;
            for (sx, sz) in [(half_width, half_width), (half_width, -half_width)] {
                let quad = [
                    ([fx - sx, fy, fz - sz], [sprite.u0, sprite.v1], stem_color),
                    ([fx + sx, fy, fz + sz], [sprite.u1, sprite.v1], stem_color),
                    (
                        [
                            fx + sx + wind_dir[0] * sway,
                            fy + height,
                            fz + sz + wind_dir[1] * sway,
                        ],
                        [sprite.u1, sprite.v0],
                        petal_color,
                    ),
                    (
                        [
                            fx - sx + wind_dir[0] * sway,
                            fy + height,
                            fz - sz + wind_dir[1] * sway,
                        ],
                        [sprite.u0, sprite.v0],
                        petal_color,
                    ),
                ];
                for (pos, uv, color) in quad {
                    out.push(Vertex {
                        pos,
                        uv,
                        normal: [0, 127, 0, 0],
                        layer: 0,
                        color,
                        light,
                        glint_uv: [0.0, 0.0],
                    });
                }
            }
        }
    }

    /// Advances the render-time animation used by `GrassShaderUniforms.write`. Java measures
    /// elapsed wall-clock time in render ticks (capped at five) every frame, rather than adding
    /// one tick from the world simulation; this keeps wind scroll and sway smooth at high FPS and
    /// naturally pauses when no world frame is being prepared.
    pub(crate) fn advance_grassier_grass_render_animation(&mut self, elapsed_ticks: f32) {
        if self.title.is_some()
            || !self.has_grassier_grass_mod()
            || !elapsed_ticks.is_finite()
            || elapsed_ticks <= 0.0
        {
            return;
        }
        self.ensure_grassier_grass_loaded();
        let dt_ticks = elapsed_ticks.min(5.0);
        if dt_ticks <= 0.0 {
            return;
        }
        self.grassier_grass.anim_ticks = (self.grassier_grass.anim_ticks + f64::from(dt_ticks))
            .rem_euclid(1_256_637.061_435_917_2);
        let (eff_speed, dir_deg) = self
            .grassier_grass
            .config
            .effective_wind(self.grassier_grass.anim_ticks);
        let radians = dir_deg.to_radians();
        let wx = radians.cos();
        let wz = radians.sin();
        self.grassier_grass.current_wind_dir = [wx, wz];
        self.grassier_grass.current_wind_speed = eff_speed;

        // `GrassShaderUniforms.updateWindAnimation`: speed is normalized by 100 here.
        let wind_norm = (eff_speed / 100.0).clamp(0.0, 5.0);
        let scroll_step = DEFAULT_NOISE_SCROLL_SPEED * wind_norm * dt_ticks;
        self.grassier_grass.wind_noise_scroll[0] =
            (self.grassier_grass.wind_noise_scroll[0] - wx * scroll_step).rem_euclid(1.0);
        self.grassier_grass.wind_noise_scroll[1] =
            (self.grassier_grass.wind_noise_scroll[1] - wz * scroll_step).rem_euclid(1.0);
        let flutter_speed = WIND_FLUTTER_IDLE_SPEED
            + (WIND_FLUTTER_ACTIVE_SPEED - WIND_FLUTTER_IDLE_SPEED) * wind_norm.clamp(0.0, 1.0);
        self.grassier_grass.wind_flutter_phase = (self.grassier_grass.wind_flutter_phase
            + flutter_speed * dt_ticks)
            .rem_euclid(WIND_FLUTTER_WRAP);
        self.grassier_grass.plant_wave_phase = (self.grassier_grass.plant_wave_phase
            + wind_norm.max(0.001) * PLANT_BOB_SPEED * dt_ticks)
            .rem_euclid(TAU);
    }

    /// Emits the active drifting particles independently from the block-blade settings. A
    /// particle already spawned must keep rendering through its lifetime even if blade density is
    /// later set to zero (or the blade sprite cannot be resolved).
    fn emit_grassier_wind_particles(&self, camera: glam::DVec3, alpha: f32, out: &mut Vec<Vertex>) {
        let Some(sprite) = self.gui.atlas.sprites.get(GRASS_WIND_SPRITE).copied() else {
            return;
        };
        let (yaw_rad, pitch_rad) = (self.yaw.to_radians(), self.pitch.to_radians());
        let cam_fwd = glam::Vec3::new(
            -yaw_rad.sin() * pitch_rad.cos(),
            -pitch_rad.sin(),
            yaw_rad.cos() * pitch_rad.cos(),
        );
        let cam_right = cam_fwd.cross(glam::Vec3::Y).normalize_or_zero();
        let cam_up = cam_right.cross(cam_fwd).normalize_or_zero();
        let partial = alpha.clamp(0.0, 1.0);
        for p in &self.grassier_grass.particles {
            let c = (glam::DVec3::new(p.x, p.y, p.z) - camera).as_vec3();
            let sz = blade_particle_quad_size(p.max_size, p.age, p.max_age, partial);
            if sz <= 0.005 {
                continue;
            }
            let roll = p.previous_roll + (p.roll - p.previous_roll) * partial;
            let (sr, cr) = roll.sin_cos();
            let rx = cam_right * cr + cam_up * sr;
            let ry = cam_up * cr - cam_right * sr;
            let light = horizon_client::block_entity_render::vertex_light(self.world.light(
                p.x.floor() as i32,
                p.y.floor() as i32,
                p.z.floor() as i32,
            ));
            let r = (p.rgb >> 16) & 0xFF;
            let g = (p.rgb >> 8) & 0xFF;
            let b = p.rgb & 0xFF;
            let color = 0xFF00_0000 | (b << 16) | (g << 8) | r;
            let corners = [
                (c - rx * sz - ry * sz, [sprite.u0, sprite.v1]),
                (c + rx * sz - ry * sz, [sprite.u1, sprite.v1]),
                (c + rx * sz + ry * sz, [sprite.u1, sprite.v0]),
                (c - rx * sz + ry * sz, [sprite.u0, sprite.v0]),
            ];
            for (pos, uv) in corners {
                out.push(Vertex {
                    pos: pos.to_array(),
                    uv,
                    normal: [0, 127, 0, 0],
                    layer: 0,
                    color,
                    light,
                    glint_uv: [0.0, 0.0],
                });
            }
        }
    }

    /// Emits live 1:1 curved Bézier 3D grass blades (`GrassSectionBuilder` + `grass_blades.vsh`)
    /// and drifting `GrassBladeParticle` quads directly into the world entity vertex stream
    /// (rendered with full depth buffer, lightmap, and HDR light preservation).
    pub(crate) fn emit_grassier_grass_geometry(
        &self,
        camera: glam::DVec3,
        alpha: f64,
        out: &mut Vec<Vertex>,
    ) {
        if !self.has_grassier_grass_mod() {
            return;
        }
        self.emit_grassier_wind_particles(camera, alpha as f32, out);
        let cfg = &self.grassier_grass.config;
        let sprite_key = match cfg.grass_style {
            GrassStyle::Segmented => GRASS_SEGMENTED_SPRITE,
            GrassStyle::Tapered => GRASS_TAPERED_SPRITE,
        };
        let Some(sprite) = self.gui.atlas.sprites.get(sprite_key).copied() else {
            return;
        };

        let (yaw_rad, pitch_rad) = (self.yaw.to_radians(), self.pitch.to_radians());
        let cam_fwd = glam::Vec3::new(
            -yaw_rad.sin() * pitch_rad.cos(),
            -pitch_rad.sin(),
            yaw_rad.cos() * pitch_rad.cos(),
        );
        // Keep CPU emission bounded until per-section meshes are cached. The configured
        // Java radius (up to 160) is recorded as a known gap in the parity contracts.
        let radius = (cfg.render_radius as i32).min(18);
        let column_offsets = grass_column_offsets(radius);
        let cx = camera.x.floor() as i32;
        let cy = camera.y.floor() as i32;
        let cz = camera.z.floor() as i32;

        let wind_dir = self.grassier_grass.current_wind_dir;
        let wind_intensity_base = (self.grassier_grass.current_wind_speed / 100.0).max(0.0);
        let scroll = self.grassier_grass.wind_noise_scroll;
        let flutter_phase = self.grassier_grass.wind_flutter_phase;
        let vis_height = cfg.visual_blade_height();
        let is_segmented = cfg.grass_style == GrassStyle::Segmented;
        let max_blades_frame: usize = 6000;
        let mut emitted_blades: usize = 0;
        // Visit columns nearest-first so the per-frame blade budget spends on grass around
        // the player rather than an arbitrary corner of the render radius.
        for &(dx, dz) in column_offsets.iter() {
            if emitted_blades >= max_blades_frame {
                break;
            }
            let bz = cz + dz;
            let dist_sq = dx * dx + dz * dz;
            let bx = cx + dx;
            // Coarse horizontal frustum cull behind camera
            let rel_x = (f64::from(bx) + 0.5 - camera.x) as f32;
            let rel_z = (f64::from(bz) + 0.5 - camera.z) as f32;
            if dist_sq > 9 && rel_x * cam_fwd.x + rel_z * cam_fwd.z < -2.0 {
                continue;
            }

            // `GrassSectionBuilder.horizontalBlockDistanceSqr` measures from the block
            // center, not from the camera's floored integer cell.
            let block_dx = (f64::from(bx) + 0.5 - camera.x) as f32;
            let block_dz = (f64::from(bz) + 0.5 - camera.z) as f32;
            let distance_sqr = block_dx * block_dx + block_dz * block_dz;
            let blades_here = block_blade_count(cfg.blades_per_block, distance_sqr, cfg.render_lod);
            let segs = block_segment_count(distance_sqr, cfg.render_lod);

            for dy in -4..=4 {
                let by = cy + dy;
                let below_state = self.world.block(bx, by, bz);
                let below_name: &str = &self.res.facts().get(below_state).name;
                // Java skips the whole candidate position before its type dispatch when the
                // current block is plant-blacklisted (including grass bases).
                if cfg.is_plant_blacklisted(below_name) {
                    continue;
                }
                let above_state = self.world.block(bx, by + 1, bz);
                let above_name: &str = &self.res.facts().get(above_state).name;
                let registry_state = self.pack.assets.registry.state(below_state);
                let tall_grass_lower = below_name == "minecraft:tall_grass"
                    && registry_state
                        .and_then(|state| state.properties.get("half"))
                        .is_some_and(|half| half == "lower");
                // Java emits dense-flower companions while processing the FlowerBlock itself,
                // independent of its support. A whitelisted flower follows the earlier whitelist
                // branch instead (blade geometry in Java), so it is not a swaying companion here.
                if let Some(petal_rgb) = flower_companion_petal_rgb(cfg, below_name) {
                    self.emit_grassier_flower_companions(
                        bx,
                        by,
                        bz,
                        camera,
                        sprite,
                        petal_rgb,
                        wind_dir,
                        wind_intensity_base,
                        out,
                    );
                    continue;
                }
                // Wind particles are emitted before this scan; a zero-density setting
                // suppresses blades but not dense-flower companions above.
                if cfg.grass_sparsity >= 1.0 || cfg.blades_per_block == 0 {
                    continue;
                }
                let grass_block = below_name == "minecraft:grass_block";
                let grass_slab = below_name == "terrain_slabs:grass_slab";
                let support_state = self.world.block(bx, by - 1, bz);
                let support_name: &str = &self.res.facts().get(support_state).name;
                let support_registry_state = self.pack.assets.registry.state(support_state);
                let below_is_bottom_grass_slab = support_name == "terrain_slabs:grass_slab"
                    && support_registry_state
                        .and_then(|state| state.properties.get("type"))
                        .is_some_and(|slab_type| slab_type == "bottom");
                let grass_slab_bottom = registry_state
                    .and_then(|state| state.properties.get("type"))
                    .is_some_and(|slab_type| slab_type == "bottom");
                let light_y = if grass_block || grass_slab {
                    by + 1
                } else {
                    by
                };
                let base_y = grass_surface_y(
                    by,
                    grass_block,
                    grass_slab,
                    grass_slab_bottom,
                    below_is_bottom_grass_slab,
                );
                // `emitSection` handles converted short grass itself on ordinary support,
                // and tall grass only from its lower half. Grass blocks are handled once
                // at their own position, so the above plant isn't emitted a second time.
                let short_grass_supported_by_grass = support_name == "minecraft:grass_block"
                    || support_name == "terrain_slabs:grass_slab";
                let short_grass_self = below_name == "minecraft:short_grass"
                    && cfg.is_blade_grass_plant(below_name)
                    && !short_grass_supported_by_grass;
                let tall_grass_self = tall_grass_lower && cfg.is_blade_grass_plant(below_name);
                if !grass_block && !grass_slab && !short_grass_self && !tall_grass_self {
                    continue;
                }
                // `GrassSectionBuilder.emitSection`: a snowy grass block or slab is skipped
                // unless a snow layer above it is drawn through (`grassThroughSnow`).
                let snowy = registry_state
                    .and_then(|state| state.properties.get("snowy"))
                    .is_some_and(|value| value == "true");
                let snow_above = cfg.grass_through_snow && above_name == "minecraft:snow";
                if (grass_block || grass_slab) && snowy && !snow_above {
                    continue;
                }
                let height_class = if short_grass_self || tall_grass_self {
                    converted_grass_height_class(below_name)
                } else if above_name == "minecraft:air" {
                    0u8
                } else if above_name == "minecraft:snow" {
                    if !cfg.grass_through_snow {
                        continue;
                    }
                    0u8
                } else if above_name == "minecraft:short_grass"
                    && cfg.is_blade_grass_plant(above_name)
                {
                    // Only short grass is consumed from a grass-block support. Tall grass
                    // emits once from its own lower-half state below.
                    converted_grass_height_class(above_name)
                } else {
                    continue;
                };

                let light_byte = self.world.light(bx, light_y, bz);
                let sky_resp = (f32::from(light_byte >> 4) / 15.0).clamp(0.0, 1.0);
                let light_packed = horizon_client::block_entity_render::vertex_light(light_byte);
                let biome_rgb = self.grassier_grass_block_tint(below_state, [bx, by, bz]);
                // Java passes biome.getPrecipitationAt(pos, seaLevel) == SNOW to
                // emitBlock; this is independent of grassThroughSnow's block check.
                let snow_covered = self
                    .world
                    .noise_biome(bx, by, bz)
                    .and_then(|bid| world_biomes!(self).get(bid).snows_at(bx, by, bz))
                    .unwrap_or(false);

                let wind_intensity = wind_intensity_base * sky_resp;
                let wind_amount = wind_intensity.clamp(0.0, 1.0);
                let noise_bias = (wind_intensity / MAX_WIND_INTENSITY).clamp(0.0, 1.0);

                let mut blade_random = LegacyRandom::new(block_pos_as_long(bx, by, bz));
                for bi in 0..blades_here {
                    if emitted_blades >= max_blades_frame {
                        break;
                    }
                    // `GrassSectionBuilder.emitBlock` adds each of its first two
                    // nextFloat draws directly to 0.08 (no 0.84 scale), then quantizes
                    // the third draw as the blade angle.
                    let fx = 0.08 + blade_random.next_float();
                    let fz = 0.08 + blade_random.next_float();
                    let angle = quantized_blade_angle(blade_random.next_float() * TAU);
                    let wx = f64::from(bx) + f64::from(fx);
                    let wz = f64::from(bz) + f64::from(fz);
                    let nu = (wx as f32 / NOISE_WORLD_TILE_BLOCKS).rem_euclid(1.0);
                    let nv = (wz as f32 / NOISE_WORLD_TILE_BLOCKS).rem_euclid(1.0);

                    // Sample real `noise.png` (`GrassClumpField`) or analytic fallback
                    let (raw_h_noise, clump) = if let Some(ref nt) = self.grassier_grass.noise_tex {
                        (
                            nt.sample_smooth_r(nu, nv),
                            nt.sample_clump_gba(nu * CLUMP_COORD_SCALE, nv * CLUMP_COORD_SCALE),
                        )
                    } else {
                        let h = 0.5 + 0.35 * ((nu * TAU).sin() * (nv * TAU).cos());
                        (h, [0.5, 0.5, 0.4])
                    };
                    let h_noise = smoothstep(
                        0.0,
                        1.0,
                        ((raw_h_noise - HEIGHT_NOISE_BIAS) * HEIGHT_NOISE_CONTRAST
                            + HEIGHT_NOISE_BIAS)
                            .clamp(0.0, 1.0),
                    );

                    // Sparsity thinning (`GrassClumpField.keepBlade`)
                    if cfg.grass_sparsity > 0.0 {
                        let sparsity_rand = blade_sparsity_random(bx, by, bz, bi as i32);
                        if !keep_blade(h_noise, sparsity_rand, cfg.grass_sparsity) {
                            continue;
                        }
                    }

                    let clump_inf = 0.6 + 0.4 * (1.0 - smoothstep(0.25, 0.85, clump[2]));
                    let clump_w_mult = 1.0
                        + (CLUMP_WIDTH_MIN
                            + (CLUMP_WIDTH_MAX - CLUMP_WIDTH_MIN) * smoothstep(0.0, 1.0, clump[1])
                            - 1.0)
                            * clump_inf;
                    let height_mult = HEIGHT_NOISE_SHORT_MULTIPLIER
                        + (HEIGHT_NOISE_TALL_MULTIPLIER - HEIGHT_NOISE_SHORT_MULTIPLIER) * h_noise;
                    let len_mult = if height_class >= 2 {
                        TALL_PLANT_LENGTH_MULTIPLIER
                    } else {
                        1.0
                    };
                    let base_len = vis_height * len_mult;
                    let angle_bucket = (angle / TAU * 31.0).floor().clamp(0.0, 31.0);
                    let blade_rand = smoothstep(
                        0.0,
                        1.0,
                        hash2d(
                            nu + angle_bucket * 0.071,
                            nv + f32::from(height_class) * 13.37,
                        ),
                    );
                    let per_h_mult = PER_BLADE_HEIGHT_MIN
                        + (PER_BLADE_HEIGHT_MAX - PER_BLADE_HEIGHT_MIN) * blade_rand;
                    let per_w_mult = (1.0 + PER_BLADE_WIDTH_COMPENSATION)
                        - 2.0 * PER_BLADE_WIDTH_COMPENSATION * blade_rand;
                    let reg_extra = base_len * (height_mult - 1.0) * REGIONAL_LENGTH_FRACTION;
                    let per_extra = base_len * (per_h_mult - 1.0);
                    let blade_len = (base_len + (reg_extra + per_extra) * cfg.height_variation)
                        .max(MIN_BLADE_LENGTH);
                    let anim_len = blade_len.max(DEFAULT_ANIMATION_BLADE_LENGTH * len_mult);
                    // `regionalWidth` also has HEIGHT_NOISE_THIN_WIDTH = 1.0; kept explicit so
                    // both CPU blade emission and the WGSL shader share the same formula.
                    let width_mult = cfg.blade_width * clump_w_mult * per_w_mult;
                    // `grass_blades.vsh` STEP 8: the baked width only recovers the
                    // centerline; the drawn strip has the style's constant half-width
                    // (the texture alpha carves the taper) times the regional width.
                    let drawn_half_width = if is_segmented {
                        BAKED_SEGMENTED_WIDTH
                    } else {
                        BAKED_BASE_WIDTH * TAPERED_WIDTH_SCALE
                    } * width_mult;
                    // `grass_blades.fsh` samples the segmented band texture by height and a
                    // stable per-blade variant column, ignoring the vertex U.
                    let band_segments = (blade_len / SEGMENT_MIN_BAND_HEIGHT)
                        .floor()
                        .clamp(1.0, SEGMENT_MAX_COUNT);
                    let band_u = if is_segmented {
                        segmented_band_u(nu, nv)
                    } else {
                        0.0
                    };
                    let blade_u = |edge_u: f32| {
                        if is_segmented {
                            sprite.u0 + (sprite.u1 - sprite.u0) * band_u
                        } else {
                            edge_u
                        }
                    };
                    // Scrolling wind + entity interaction trail
                    let wind_noise = if let Some(ref nt) = self.grassier_grass.noise_tex {
                        nt.sample_smooth_r(
                            nu * NOISE_SCALE + scroll[0],
                            nv * NOISE_SCALE + scroll[1],
                        )
                    } else {
                        0.5 + 0.4 * (((nu * NOISE_SCALE + scroll[0]) * TAU).sin())
                    };
                    let local_wind = wind_noise + (1.0 - wind_noise) * noise_bias;
                    let lean_rand = hash2d(nu + 43.17, nv + 11.91)
                        * (1.0 - CLUMP_LEAN_COHESION * clump_inf)
                        + clump[1] * (CLUMP_LEAN_COHESION * clump_inf);
                    let lean_resp =
                        LEAN_RESPONSE_MIN + (LEAN_RESPONSE_MAX - LEAN_RESPONSE_MIN) * lean_rand;
                    let mut resisted = local_wind * wind_amount * lean_resp;
                    let mut wind_rot = resisted.clamp(0.0, 1.0) * MAX_ROTATION_RADIANS;

                    let (trail_dir, trail_eff) = self.grassier_grass.trail.sample(wx, wz);
                    let tw_mult = 1.0 - trail_eff * TRAIL_WIND_SUPPRESSION;
                    resisted *= tw_mult;
                    wind_rot *= tw_mult;
                    let trail_rot = trail_eff * MAX_ROTATION_RADIANS;

                    let inward_rot = clump[2].clamp(0.0, 1.0).powf(CLUMP_INWARD_DISTANCE_CURVE)
                        * CLUMP_INWARD_ROTATION
                        * (1.0 - wind_amount);
                    let active_rot = wind_rot + trail_rot;
                    let active_dir =
                        mix_direction(wind_dir, trail_dir, trail_rot / active_rot.max(0.0001));
                    let to_clump = self
                        .grassier_grass
                        .noise_tex
                        .as_ref()
                        .map(|nt| {
                            clump_to_center_dir(nt, nu * CLUMP_COORD_SCALE, nv * CLUMP_COORD_SCALE)
                        })
                        .unwrap_or([0.0, 0.0]);
                    let to_clump_len =
                        (to_clump[0] * to_clump[0] + to_clump[1] * to_clump[1]).sqrt();
                    let rest_dir = if to_clump_len > 0.001 {
                        [to_clump[0] / to_clump_len, to_clump[1] / to_clump_len]
                    } else {
                        active_dir
                    };
                    let lean_dir = mix_direction(
                        rest_dir,
                        active_dir,
                        active_rot / (inward_rot + active_rot).max(0.0001),
                    );
                    // `grass_blades.vsh` clamps the vector sum of the wind, trail and
                    // inward-clump lean terms, not the scalar sum of their angles.
                    let lean_vec = [
                        wind_dir[0] * wind_rot
                            + trail_dir[0] * trail_rot
                            + to_clump[0] * inward_rot,
                        wind_dir[1] * wind_rot
                            + trail_dir[1] * trail_rot
                            + to_clump[1] * inward_rot,
                    ];
                    let rotation = (lean_vec[0] * lean_vec[0] + lean_vec[1] * lean_vec[1])
                        .sqrt()
                        .clamp(0.0, MAX_ROTATION_RADIANS);
                    let cross_lean = [-lean_dir[1], lean_dir[0]];
                    let wind_force = resisted.max(trail_eff).clamp(0.0, 1.0);

                    // Cubic Bézier spine (`grass_blades.vsh` STEP 7)
                    let base_pt = [
                        (wx - camera.x) as f32,
                        (f64::from(base_y) - camera.y) as f32,
                        (wz - camera.z) as f32,
                    ];
                    let bend_eligibility = smoothstep(0.0, 0.1, h_noise)
                        .max(if height_class >= 2 { 1.0 } else { 0.0 });
                    let wind_curve_resp = smoothstep(0.0, WIND_CURVE_PEAK_ROTATION, rotation)
                        * (1.0
                            - smoothstep(WIND_CURVE_PEAK_ROTATION, MAX_ROTATION_RADIANS, rotation));
                    let wind_curve_rot = WIND_CURVE_ROTATION
                        * wind_curve_resp
                        * bend_eligibility
                        * (1.0 - trail_eff * TRAIL_CURVE_SUPPRESSION);
                    let rest_rand = hash2d(nu + 7.13, nv + 91.77)
                        * (1.0 - CLUMP_REST_COHESION * clump_inf)
                        + clump[0] * (CLUMP_REST_COHESION * clump_inf);
                    let rest_fade = 1.0 - smoothstep(0.0, REST_CURVE_FADE_END, wind_force);
                    let rest_rot = (REST_CURVE_ROTATION_MIN
                        + (REST_CURVE_ROTATION_MAX - REST_CURVE_ROTATION_MIN) * rest_rand)
                        * rest_fade
                        * (bend_eligibility + 0.25)
                        * (1.0 - trail_eff * TRAIL_CURVE_SUPPRESSION);

                    let calmness = 1.0 - smoothstep(0.25, 0.85, wind_force);
                    let bend_phase = nu * 97.0 + nv * 151.0;
                    let speed_rand = hash2d(
                        nu + angle_bucket * 1.913 + 73.17,
                        nv + f32::from(height_class) * 11.71 + 29.43,
                    );
                    let speed_step = (FLUTTER_SPEED_MIN_STEP
                        + (FLUTTER_SPEED_MAX_STEP + 1.0 - FLUTTER_SPEED_MIN_STEP) * speed_rand)
                        .floor();
                    let bend = (flutter_phase * (speed_step / FLUTTER_SPEED_STEPS) + bend_phase)
                        .sin()
                        * BEND_AMOUNT
                        * anim_len
                        * bend_eligibility
                        * calmness
                        * (1.0 - trail_eff * TRAIL_FLUTTER_SUPPRESSION);
                    let rot_pt = |h: f32, r: f32, bx_off: f32| -> [f32; 3] {
                        let (sr, cr) = r.sin_cos();
                        [
                            base_pt[0] + lean_dir[0] * sr * anim_len * h + cross_lean[0] * bx_off,
                            base_pt[1] + cr * blade_len * h,
                            base_pt[2] + lean_dir[1] * sr * anim_len * h + cross_lean[1] * bx_off,
                        ]
                    };
                    let lo_ctrl = rot_pt(
                        BEND_LOWER_CONTROL_HEIGHT,
                        rotation
                            + wind_curve_rot * WIND_CURVE_LOWER_ROTATION_FRACTION
                            + rest_rot * WIND_CURVE_LOWER_ROTATION_FRACTION,
                        0.0,
                    );
                    let hi_ctrl = rot_pt(
                        BEND_UPPER_CONTROL_HEIGHT,
                        rotation
                            + wind_curve_rot * WIND_CURVE_UPPER_ROTATION_FRACTION
                            + rest_rot * WIND_CURVE_UPPER_ROTATION_FRACTION,
                        bend * BEND_UPPER_CONTROL_FRACTION,
                    );
                    let tip_pt = rot_pt(1.0, rotation + wind_curve_rot + rest_rot, bend);

                    // Camera-facing width side vector (`cameraFacingSideDir`), per height:
                    // the lowest part of a blade keeps its baked side.
                    let side_ang = (angle_bucket / 31.0) * TAU;
                    let orig_side = [side_ang.cos(), side_ang.sin()];
                    let to_cam = [-base_pt[0], -base_pt[2]];
                    let cdist = (to_cam[0] * to_cam[0] + to_cam[1] * to_cam[1]).sqrt();
                    let side_for = |h: f32| -> [f32; 2] {
                        if cdist < 0.001 || h < CAMERA_FACE_MIN_HEIGHT {
                            return orig_side;
                        }
                        let mut cs = [-to_cam[1] / cdist, to_cam[0] / cdist];
                        if cs[0] * orig_side[0] + cs[1] * orig_side[1] < 0.0 {
                            cs = [-cs[0], -cs[1]];
                        }
                        let edge_on = 1.0 - (orig_side[0] * cs[0] + orig_side[1] * cs[1]).abs();
                        let df = 1.0
                            - smoothstep(
                                CAMERA_FACE_START_DISTANCE,
                                CAMERA_FACE_END_DISTANCE,
                                cdist,
                            );
                        let amt = CAMERA_FACE_STRENGTH * edge_on * df;
                        let mx = orig_side[0] + (cs[0] - orig_side[0]) * amt;
                        let mz = orig_side[1] + (cs[1] - orig_side[1]) * amt;
                        let ml = (mx * mx + mz * mz).sqrt().max(1e-5);
                        [mx / ml, mz / ml]
                    };

                    // Biome tint + `GrassHueNoise.shiftHue` (Java: hue offset in degrees),
                    // then the scrolling wave shimmer.
                    let hue_noise = if let Some(ref gt) = self.grassier_grass.grainy_tex {
                        gt.sample_nearest_r(
                            (wx as f32 / HUE_TILE_BLOCKS).rem_euclid(1.0),
                            (wz as f32 / HUE_TILE_BLOCKS).rem_euclid(1.0),
                        )
                    } else {
                        0.5
                    };
                    let snow_coverage = self
                        .grassier_grass
                        .noise_tex
                        .as_ref()
                        .map(|nt| nt.sample_smooth_r(nu, nv))
                        .unwrap_or(0.5);
                    let hue_turns = (hue_noise - 0.5) * HUE_VARIATION_RANGE
                        + (angle / TAU - 0.5) * cfg.blade_hue_jitter_degrees / 180.0;
                    let base_rgb = shift_hue_rgb(biome_rgb, hue_turns * 360.0);
                    let wave_mult = WAVE_DARK_MULTIPLIER
                        + (WAVE_BRIGHT_MULTIPLIER - WAVE_DARK_MULTIPLIER) * color_wave(wind_noise);
                    let grad_base = if is_segmented {
                        1.0
                    } else {
                        TAPERED_GRADIENT_BASE_SCALE
                    };

                    // Emit stacked Bézier quads along the blade spine.
                    // Java `GrassSectionBuilder`: 4 segments when close, 2 at mid LOD,
                    // 1 at far LOD.
                    let mut prev_c = base_pt;
                    for s_idx in 0..segs {
                        let h0 = s_idx as f32 / segs as f32;
                        let h1 = (s_idx + 1) as f32 / segs as f32;
                        let next_c = cubic_bezier(base_pt, lo_ctrl, hi_ctrl, tip_pt, h1);
                        let w0 = drawn_half_width;
                        let w1 = drawn_half_width;
                        let shade = |h: f32| -> u32 {
                            let g = cfg.blade_gradient_bottom * grad_base
                                + (cfg.blade_gradient_top - cfg.blade_gradient_bottom * grad_base)
                                    * h.powf(cfg.blade_gradient_curve.max(0.001));
                            let snow_amt = shade_snow_blend(
                                snow_covered,
                                blade_len / (vis_height * len_mult).max(0.001),
                                snow_coverage,
                                h,
                            );
                            0xFF00_0000
                                | shaded_blade_rgb(
                                    base_rgb,
                                    g,
                                    wave_mult,
                                    snow_amt,
                                    cfg.grass_brightness,
                                )
                        };
                        let col0 = shade(h0);
                        let col1 = shade(h1);
                        let side0 = side_for(h0);
                        let side1 = side_for(h1);
                        let band_v = |h: f32| {
                            if is_segmented {
                                // Texture V grows downward, so the base is the first row.
                                sprite.v0
                                    + (sprite.v1 - sprite.v0) * segmented_band_v(h, band_segments)
                            } else {
                                // Tapered: the fragment samples `1.0 - height`.
                                sprite.v1 + (sprite.v0 - sprite.v1) * h
                            }
                        };
                        let v0 = band_v(h0);
                        let v1 = band_v(h1);
                        let (u_left, u_right) = (blade_u(sprite.u0), blade_u(sprite.u1));
                        let quad = [
                            (
                                [
                                    prev_c[0] - side0[0] * w0,
                                    prev_c[1],
                                    prev_c[2] - side0[1] * w0,
                                ],
                                [u_left, v0],
                                col0,
                            ),
                            (
                                [
                                    prev_c[0] + side0[0] * w0,
                                    prev_c[1],
                                    prev_c[2] + side0[1] * w0,
                                ],
                                [u_right, v0],
                                col0,
                            ),
                            (
                                [
                                    next_c[0] + side1[0] * w1,
                                    next_c[1],
                                    next_c[2] + side1[1] * w1,
                                ],
                                [u_right, v1],
                                col1,
                            ),
                            (
                                [
                                    next_c[0] - side1[0] * w1,
                                    next_c[1],
                                    next_c[2] - side1[1] * w1,
                                ],
                                [u_left, v1],
                                col1,
                            ),
                        ];
                        for (pos, uv, color) in quad {
                            out.push(Vertex {
                                pos,
                                uv,
                                normal: [0, 127, 0, 0],
                                layer: 0,
                                color,
                                light: light_packed,
                                glint_uv: [0.0, 0.0],
                            });
                        }
                        prev_c = next_c;
                    }
                    emitted_blades += 1;
                }
            }
        }
    }

    /// Handles `/grassiergrass` client command tree (`ShortGrassFabric.registerCommands` + `GrassCommandService`).
    pub(crate) fn try_run_grassier_grass_command(&mut self, command: &str) -> bool {
        let mut parts = command.trim_start_matches('/').split_whitespace();
        let Some(root) = parts.next() else {
            return false;
        };
        if root != "grassiergrass" {
            return false;
        }
        self.ensure_grassier_grass_loaded();
        let Some(sub) = parts.next() else {
            return false;
        };
        match sub {
            "wind" => {
                let what = parts.next().unwrap_or("");
                match what {
                    "dynamic" => {
                        if let Some(val) = parts.next() {
                            if parts.next().is_some() {
                                return false;
                            }
                            let enabled = match val {
                                "true" => true,
                                "false" => false,
                                _ => return false,
                            };
                            self.grassier_grass.config.dynamic_wind = enabled;
                            self.save_grassier_grass_config();
                            let st = if enabled { "on" } else { "off" };
                            self.send_overlay_message(Text::literal(format!(
                                "Grassier Grass dynamic wind: {st}"
                            )));
                            true
                        } else {
                            self.grassier_grass.config.dynamic_wind =
                                !self.grassier_grass.config.dynamic_wind;
                            self.save_grassier_grass_config();
                            let st = if self.grassier_grass.config.dynamic_wind {
                                "on"
                            } else {
                                "off"
                            };
                            self.send_overlay_message(Text::literal(format!(
                                "Grassier Grass dynamic wind: {st}"
                            )));
                            true
                        }
                    }
                    "speed" => {
                        if let Some(val) = parts.next()
                            && parts.next().is_none()
                            && let Ok(n) = val.parse::<i32>()
                            && (0..=MAX_WIND_SPEED as i32).contains(&n)
                        {
                            self.grassier_grass.config.wind_speed = n as u32;
                            self.save_grassier_grass_config();
                            self.send_overlay_message(Text::literal(format!(
                                "Grassier Grass wind speed: {}",
                                self.grassier_grass.config.wind_speed
                            )));
                            true
                        } else {
                            false
                        }
                    }
                    "direction" => {
                        if let Some(val) = parts.next()
                            && parts.next().is_none()
                            && let Ok(deg) = val.parse::<f32>()
                            && deg.is_finite()
                        {
                            let normalized = deg.rem_euclid(360.0);
                            self.grassier_grass.config.wind_direction_degrees = normalized;
                            self.save_grassier_grass_config();
                            self.send_overlay_message(Text::literal(format!(
                                "Grassier Grass wind direction: {} degrees",
                                self.grassier_grass.config.wind_direction_degrees.round() as i32
                            )));
                            true
                        } else {
                            false
                        }
                    }
                    _ => false,
                }
            }
            "blacklist" | "whitelist" => {
                let is_white = sub == "whitelist";
                let Some(act) = parts.next() else {
                    return false;
                };
                let blk = parts.collect::<Vec<_>>().join(" ");
                let before = if is_white {
                    self.grassier_grass.config.plant_whitelist.clone()
                } else {
                    self.grassier_grass.config.plant_blacklist.clone()
                };
                let msg = match act {
                    "list" if blk.is_empty() => {
                        let set = if is_white {
                            &self.grassier_grass.config.plant_whitelist
                        } else {
                            &self.grassier_grass.config.plant_blacklist
                        };
                        if set.is_empty() {
                            format!("Grassier Grass {sub}: (empty)")
                        } else {
                            let joined: Vec<&str> = set.iter().map(String::as_str).collect();
                            format!("Grassier Grass {sub}: {}", joined.join(", "))
                        }
                    }
                    "add" if !blk.is_empty() => {
                        let id = if blk.contains(':') {
                            blk.to_owned()
                        } else {
                            format!("minecraft:{blk}")
                        };
                        if self.pack.assets.registry.default_state(&id).is_none() {
                            format!("{sub}: unknown block {id}")
                        } else {
                            let set = if is_white {
                                &mut self.grassier_grass.config.plant_whitelist
                            } else {
                                &mut self.grassier_grass.config.plant_blacklist
                            };
                            let added = set.insert(id.clone());
                            if added {
                                format!("{id} added")
                            } else {
                                format!("{id} was already present")
                            }
                        }
                    }
                    "remove" if !blk.is_empty() => {
                        let id = if blk.contains(':') {
                            blk.to_owned()
                        } else {
                            format!("minecraft:{blk}")
                        };
                        if self.pack.assets.registry.default_state(&id).is_none() {
                            format!("{sub}: unknown block {id}")
                        } else {
                            let set = if is_white {
                                &mut self.grassier_grass.config.plant_whitelist
                            } else {
                                &mut self.grassier_grass.config.plant_blacklist
                            };
                            let removed = set.remove(&id);
                            if removed {
                                format!("{id} removed")
                            } else {
                                format!("{id} was not present")
                            }
                        }
                    }
                    "clear" if blk.is_empty() => {
                        let set = if is_white {
                            &mut self.grassier_grass.config.plant_whitelist
                        } else {
                            &mut self.grassier_grass.config.plant_blacklist
                        };
                        set.clear();
                        format!("Grassier Grass plant {sub} cleared")
                    }
                    "reset" if blk.is_empty() => {
                        if is_white {
                            self.grassier_grass.config.plant_whitelist.clear();
                        } else {
                            self.grassier_grass.config.plant_blacklist = DEFAULT_PLANT_BLACKLIST
                                .iter()
                                .map(|s| (*s).to_owned())
                                .collect();
                        }
                        format!("Grassier Grass plant {sub} reset")
                    }
                    _ => format!("Usage: /grassiergrass {sub} list|add|remove|clear|reset"),
                };
                let after = if is_white {
                    &self.grassier_grass.config.plant_whitelist
                } else {
                    &self.grassier_grass.config.plant_blacklist
                };
                let changed = &before != after;
                if changed {
                    self.save_grassier_grass_config();
                    self.refresh_render_visibility();
                }
                self.send_overlay_message(Text::literal(msg));
                true
            }
            _ => false,
        }
    }

    /// Opens the 3-tab config screen over the inventory, where it is drawn and
    /// its clicks are routed (`/grassiergrass config`).
    pub(crate) fn open_grassier_grass_config_ui(&mut self) {
        self.grassier_grass.config_ui = Some(GrassConfigUi::default());
        if !matches!(
            self.screen,
            crate::game::Screen::Inventory | crate::game::Screen::Creative
        ) {
            self.set_screen(crate::game::Screen::Inventory);
        }
    }

    /// Draws the authentic 3-tab `GrassierGrassConfigScreen` using `grassiergrass.configuration.*` keys.
    pub(crate) fn draw_grassier_grass_config_ui(
        &self,
        batch: &mut HudBatch,
        sw: f32,
        sh: f32,
        cx: f32,
        cy: f32,
    ) {
        let Some(ref ui) = self.grassier_grass.config_ui else {
            return;
        };
        let atlas = &self.gui.atlas;
        // Java's two columns are up to 260 wide each (`min(260, (width - 8 - 20) / 2)`).
        let pw = 560.0_f32.min(sw - 24.0);
        let ph = 228.0_f32.min(sh - 24.0);
        let px = (sw - pw) * 0.5;
        let py = (sh - ph) * 0.5;

        batch.fill(atlas, 0.0, 0.0, sw, sh, rgba(0, 0, 0, 150));
        batch.fill(
            atlas,
            px - 2.0,
            py - 2.0,
            pw + 4.0,
            ph + 4.0,
            rgba(48, 86, 44, 245),
        );
        batch.fill(atlas, px, py, pw, ph, rgba(22, 30, 22, 240));

        // 3 Category tabs matching `en_us.json` / `vi_vn.json`
        let tabs = [
            "grassiergrass.configuration.category.grassBlades",
            "grassiergrass.configuration.category.worldEffects",
            "grassiergrass.configuration.category.colorLighting",
        ];
        let tab_w = (pw - 28.0) / 3.0;
        for (i, key) in tabs.iter().enumerate() {
            let tx = px + 6.0 + i as f32 * (tab_w + 2.0);
            let ty = py + 6.0;
            let active = ui.category == i;
            let hov = cx >= tx && cx <= tx + tab_w && cy >= ty && cy <= ty + 18.0;
            let bg = if active {
                rgba(66, 118, 56, 255)
            } else if hov {
                rgba(44, 68, 42, 235)
            } else {
                rgba(30, 40, 30, 220)
            };
            batch.fill(atlas, tx, ty, tab_w, 18.0, bg);
            let lbl = horizon_client::lang::get(key);
            let lw = HudBatch::text_width(atlas, &lbl);
            batch.text(
                atlas,
                &lbl,
                tx + (tab_w - lw) * 0.5,
                ty + 5.0,
                u32::MAX,
                true,
            );
        }
        // Close button
        let close_x = px + pw - 20.0;
        let close_y = py + 6.0;
        batch.fill(atlas, close_x, close_y, 14.0, 14.0, rgba(130, 36, 36, 230));
        batch.text(atlas, "X", close_x + 4.0, close_y + 3.0, u32::MAX, true);

        let cfg = &self.grassier_grass.config;
        let style_key = match cfg.grass_style {
            GrassStyle::Tapered => "grassiergrass.configuration.grassStyle.tapered",
            GrassStyle::Segmented => "grassiergrass.configuration.grassStyle.segmented",
        };
        let toggle_label = |enabled: bool| {
            horizon_client::lang::get(if enabled { "options.on" } else { "options.off" })
        };
        let rows: Vec<(&str, String)> = match ui.category {
            0 => vec![
                (
                    "grassiergrass.configuration.bladesPerBlock",
                    format!("{}", cfg.blades_per_block),
                ),
                (
                    "grassiergrass.configuration.grassSparsity",
                    format!("{:.2}", cfg.grass_sparsity),
                ),
                (
                    "grassiergrass.configuration.bladeHeight",
                    format!("{:.2}", cfg.blade_height),
                ),
                (
                    "grassiergrass.configuration.heightVariation",
                    format!("{:.2}x", cfg.height_variation),
                ),
                (
                    "grassiergrass.configuration.bladeWidth",
                    format!("{:.2}x", cfg.blade_width),
                ),
                (
                    "grassiergrass.configuration.renderRadius",
                    horizon_client::lang::tr(
                        "grassiergrass.configuration.value.blocks",
                        &[&cfg.render_radius],
                    ),
                ),
                (
                    "grassiergrass.configuration.dynamicWindSpeedLimit",
                    format!("{:.2}x", cfg.dynamic_wind_speed_limit),
                ),
                (
                    "grassiergrass.configuration.grassStyle",
                    horizon_client::lang::get(style_key),
                ),
                (
                    "grassiergrass.configuration.grassPlantsAsBlades",
                    toggle_label(cfg.grass_plants_as_blades),
                ),
                (
                    "grassiergrass.configuration.renderLod",
                    toggle_label(cfg.render_lod),
                ),
            ],
            1 => vec![
                (
                    "grassiergrass.configuration.denseFlowers",
                    toggle_label(cfg.dense_flowers),
                ),
                (
                    "grassiergrass.configuration.bladeParticles",
                    toggle_label(cfg.blade_particles),
                ),
                (
                    "grassiergrass.configuration.grassThroughSnow",
                    toggle_label(cfg.grass_through_snow),
                ),
            ],
            _ => vec![
                (
                    "grassiergrass.configuration.grassBrightness",
                    format!("{:.2}", cfg.grass_brightness),
                ),
                (
                    "grassiergrass.configuration.bladeHueJitter",
                    horizon_client::lang::tr(
                        "grassiergrass.configuration.value.degrees",
                        &[&(cfg.blade_hue_jitter_degrees.round() as i32)],
                    ),
                ),
                (
                    "grassiergrass.configuration.bladeGradientBottom",
                    format!("{:.2}", cfg.blade_gradient_bottom),
                ),
                (
                    "grassiergrass.configuration.bladeGradientTop",
                    format!("{:.2}", cfg.blade_gradient_top),
                ),
                (
                    "grassiergrass.configuration.bladeGradientCurve",
                    format!("{:.2}", cfg.blade_gradient_curve),
                ),
            ],
        };

        for (idx, (k, val)) in rows.iter().enumerate() {
            let [rx, ry, rw, rh] = grass_config_cell(idx, px, py, pw);
            let hov = cx >= rx && cx <= rx + rw && cy >= ry && cy <= ry + rh;
            batch.fill(
                atlas,
                rx,
                ry,
                rw,
                rh,
                if hov {
                    rgba(44, 62, 44, 220)
                } else {
                    rgba(30, 38, 30, 200)
                },
            );
            let label = horizon_client::lang::get(k);
            batch.text(atlas, &label, rx + 6.0, ry + 6.0, u32::MAX, true);
            let vw = HudBatch::text_width(atlas, val);
            batch.text(
                atlas,
                val,
                rx + rw - vw - 32.0,
                ry + 6.0,
                rgba(170, 240, 150, 255),
                true,
            );
            // `-` / `+` controls
            batch.fill(
                atlas,
                rx + rw - 28.0,
                ry + 3.0,
                10.0,
                14.0,
                rgba(60, 74, 60, 230),
            );
            batch.text(atlas, "-", rx + rw - 25.0, ry + 6.0, u32::MAX, true);
            batch.fill(
                atlas,
                rx + rw - 16.0,
                ry + 3.0,
                10.0,
                14.0,
                rgba(60, 94, 60, 230),
            );
            batch.text(atlas, "+", rx + rw - 13.0, ry + 6.0, u32::MAX, true);
            if hov {
                let tooltip = horizon_client::lang::get(&format!("{k}.tooltip"));
                self.draw_tooltip_lines(batch, &[(Text::literal(tooltip), 0xFFFF_FFFF)], cx, cy);
            }
        }
    }

    pub(crate) fn try_click_grassier_grass_config_ui(
        &mut self,
        cx: f32,
        cy: f32,
        sw: f32,
        sh: f32,
    ) -> bool {
        let Some(ref mut ui) = self.grassier_grass.config_ui else {
            return false;
        };
        let pw = 560.0_f32.min(sw - 24.0);
        let ph = 228.0_f32.min(sh - 24.0);
        let px = (sw - pw) * 0.5;
        let py = (sh - ph) * 0.5;
        let close_x = px + pw - 20.0;
        let close_y = py + 6.0;
        if cx >= close_x && cx <= close_x + 14.0 && cy >= close_y && cy <= close_y + 14.0 {
            self.grassier_grass.config_ui = None;
            return true;
        }
        let tab_w = (pw - 28.0) / 3.0;
        for i in 0..3 {
            let tx = px + 6.0 + i as f32 * (tab_w + 2.0);
            let ty = py + 6.0;
            if cx >= tx && cx <= tx + tab_w && cy >= ty && cy <= ty + 18.0 {
                ui.category = i;
                return true;
            }
        }
        let cat = ui.category;
        let row_count = match cat {
            0 => 10,
            1 => 3,
            _ => 5,
        };
        let mut changed = false;
        let mut visibility_changed = false;
        let cfg = &mut self.grassier_grass.config;
        for idx in 0..row_count {
            let [rx, ry, rw, rh] = grass_config_cell(idx, px, py, pw);
            if cy < ry || cy > ry + rh {
                continue;
            }
            // Java's IntSlider: the left half steps down and the right half up; a toggle
            // button flips from either side.
            let delta = if cx >= rx + rw - 28.0 && cx <= rx + rw - 18.0 {
                -1.0_f32
            } else if cx >= rx + rw - 16.0 && cx <= rx + rw - 6.0 {
                1.0_f32
            } else if cx >= rx && cx <= rx + rw {
                // Toggles ignore the direction; sliders keep their -/+ affording.
                if matches!(
                    (cat, idx),
                    (0, 7) | (0, 8) | (0, 9) | (1, 0) | (1, 1) | (1, 2)
                ) {
                    1.0
                } else {
                    continue;
                }
            } else {
                continue;
            };
            if delta == 0.0 {
                continue;
            }
            match (cat, idx) {
                (0, 0) => {
                    cfg.blades_per_block =
                        (cfg.blades_per_block as i32 + delta as i32).clamp(1, 64) as u32
                }
                (0, 1) => cfg.grass_sparsity = (cfg.grass_sparsity + delta * 0.05).clamp(0.0, 1.0),
                (0, 2) => cfg.blade_height = (cfg.blade_height + delta * 0.05).clamp(0.1, 1.3),
                (0, 3) => {
                    // Java IntSlider uses 5 percentage points per notch (step 5 / 100).
                    cfg.height_variation = (cfg.height_variation + delta * 0.05).clamp(0.0, 2.0)
                }
                (0, 4) => cfg.blade_width = (cfg.blade_width + delta * 0.05).clamp(0.25, 2.0),
                (0, 5) => {
                    cfg.render_radius =
                        render_radius_after_slider_step(cfg.render_radius, delta as i32)
                }
                (0, 6) => {
                    cfg.dynamic_wind_speed_limit =
                        (cfg.dynamic_wind_speed_limit + delta * 0.05).clamp(0.0, 1.0)
                }
                (0, 7) => {
                    cfg.grass_style = if cfg.grass_style == GrassStyle::Tapered {
                        GrassStyle::Segmented
                    } else {
                        GrassStyle::Tapered
                    }
                }
                (0, 8) => {
                    cfg.grass_plants_as_blades = !cfg.grass_plants_as_blades;
                    visibility_changed = true;
                }
                (0, 9) => cfg.render_lod = !cfg.render_lod,
                (1, 0) => cfg.dense_flowers = !cfg.dense_flowers,
                (1, 1) => cfg.blade_particles = !cfg.blade_particles,
                (1, 2) => cfg.grass_through_snow = !cfg.grass_through_snow,
                (2, 0) => {
                    cfg.grass_brightness = (cfg.grass_brightness + delta * 0.05).clamp(0.25, 2.0)
                }
                (2, 1) => {
                    cfg.blade_hue_jitter_degrees = (cfg.blade_hue_jitter_degrees + delta * 1.0)
                        .clamp(0.0, MAX_BLADE_HUE_JITTER_DEGREES)
                }
                (2, 2) => {
                    cfg.blade_gradient_bottom =
                        (cfg.blade_gradient_bottom + delta * 0.05).clamp(0.25, 2.0)
                }
                (2, 3) => {
                    cfg.blade_gradient_top =
                        (cfg.blade_gradient_top + delta * 0.05).clamp(0.25, 2.0)
                }
                (2, 4) => {
                    cfg.blade_gradient_curve =
                        (cfg.blade_gradient_curve + delta * 0.05).clamp(0.1, 4.0)
                }
                _ => continue,
            }
            changed = true;
            break;
        }
        if changed {
            self.grassier_grass.config.clamp_all();
            self.save_grassier_grass_config();
            if visibility_changed {
                self.refresh_render_visibility();
            }
            return true;
        }
        cx >= px && cx <= px + pw && cy >= py && cy <= py + ph
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn section_builder_emits_blades_only_for_converted_grass() {
        // Full `Game` setup needs the prepared 26.3 resource tree. CI supplies it;
        // ordinary local unit runs may not, in which case this integration slice is
        // exercised by the pure block/packing tests below instead.
        if std::env::var_os("HORIZON_TEST_RESOURCES").is_none() {
            return;
        }
        struct Blocks(std::collections::HashMap<[i32; 3], &'static str>);
        impl GrassSectionSource for Blocks {
            fn block_name(&self, pos: [i32; 3]) -> &str {
                self.0.get(&pos).copied().unwrap_or("minecraft:air")
            }
            fn light(&self, _pos: [i32; 3]) -> u8 {
                0xF0 // sky 15, block 0
            }
            fn grass_tint(&self, _pos: [i32; 3]) -> u32 {
                0x0080_FF20
            }
            fn snowy(&self, _pos: [i32; 3]) -> bool {
                false
            }
            fn grass_slab_bottom(&self, _pos: [i32; 3]) -> bool {
                false
            }
            fn half_upper(&self, _pos: [i32; 3]) -> bool {
                false
            }
            fn snow_covered(&self, _pos: [i32; 3]) -> bool {
                false
            }
        }
        let mut blocks = std::collections::HashMap::new();
        // Origin [0, 4, 0] is section y 64..79.
        blocks.insert([1, 64, 1], "minecraft:grass_block");
        blocks.insert([2, 64, 2], "minecraft:grass_block");
        blocks.insert([2, 65, 2], "minecraft:short_grass");
        blocks.insert([3, 64, 3], "minecraft:short_grass");
        blocks.insert([3, 63, 3], "minecraft:dirt");
        blocks.insert([5, 64, 5], "minecraft:tall_grass");
        blocks.insert([7, 64, 7], "minecraft:short_grass");
        blocks.insert([7, 63, 7], "minecraft:grass_block");
        blocks.insert([9, 64, 9], "minecraft:grass_block");
        blocks.insert([9, 65, 9], "minecraft:stone");
        let source = Blocks(blocks);

        let mut game = None;
        // The builder needs the live Grassier state; a game's state defaults are
        // enough to exercise the pure builder against this source.
        crate::game::native_entity_refs::tests::with_client_game(|g| {
            let mut config = GrassConfig::default();
            config.blades_per_block = 4;
            config.grass_sparsity = 0.0;
            g.grassier_grass.config = config;
            let mut out = Vec::new();
            g.build_grassier_baked_section(
                [0, 4, 0],
                glam::DVec3::new(0.5, 64.0, 0.5),
                0.0,
                &source,
                &mut out,
            );
            // Four positions emit blades: bare grass block, grass block consuming
            // short grass above, short grass on dirt, and tall grass's lower half.
            // Grass under stone and short grass on grass are skipped.
            assert!(!out.is_empty());
            assert_eq!(out.len() % 4, 0);
            // Every vertex stays inside the section and keeps the packed identity.
            for v in &out {
                assert!(v.position.iter().all(|c| *c >= 0.0 && *c < 16.0), "{v:?}");
                assert_eq!(v.uv2, [0, 240], "sky 15, block 0");
                let alpha = f32::from(v.color[3]) / 255.0;
                let (_, class, _) =
                    horizon_client::gfx::grass_blades::GrassBladeVertex::unpack_alpha(alpha);
                assert!(class <= 2);
            }
            // Grass blocks are height class 0, short grass on dirt is class 0,
            // converted short grass above a grass block is class 1, and tall grass is
            // class 2. Every quad has four vertices and both sides encoded.
            let mut sides = [0u32; 2];
            let mut classes = [0u32; 3];
            for v in &out {
                let alpha = f32::from(v.color[3]) / 255.0;
                let (right, class, _) =
                    horizon_client::gfx::grass_blades::GrassBladeVertex::unpack_alpha(alpha);
                sides[usize::from(right)] += 1;
                classes[usize::from(class)] += 1;
            }
            assert!(sides[0] > 0 && sides[1] > 0);
            assert!(classes[0] > 0 && classes[1] > 0 && classes[2] > 0);
            game = Some(out.len());
        });
        assert!(game.unwrap() > 0);
    }

    #[test]
    fn flower_companion_blocks_match_java_flower_block_scope() {
        assert_eq!(flower_petal_rgb("minecraft:poppy"), Some(0xD82C20));
        assert_eq!(
            flower_petal_rgb("minecraft:golden_dandelion"),
            Some(0xF2C230)
        );
        assert_eq!(flower_petal_rgb("minecraft:pink_petals"), None);
        assert_eq!(flower_petal_rgb("minecraft:wildflowers"), None);

        let mut config = GrassConfig::default();
        assert_eq!(
            flower_companion_petal_rgb(&config, "minecraft:poppy"),
            Some(0xD82C20)
        );
        config.dense_flowers = false;
        assert_eq!(flower_companion_petal_rgb(&config, "minecraft:poppy"), None);
        config.dense_flowers = true;
        config.plant_whitelist.insert("minecraft:poppy".into());
        assert_eq!(flower_companion_petal_rgb(&config, "minecraft:poppy"), None);
    }

    #[test]
    fn flower_companion_spacing_matches_java_filter() {
        assert!(!flower_offset_is_clear(0.0, 0.0, [0.0, 0.0], &[]));
        assert!(!flower_offset_is_clear(0.3, 0.0, [0.0, 0.0], &[]));
        assert!(flower_offset_is_clear(0.42, 0.0, [0.0, 0.0], &[]));
        assert!(!flower_offset_is_clear(0.3, 0.3, [0.0, 0.0], &[]));
        assert!(!flower_offset_is_clear(0.5, 0.5, [0.0, 0.0], &[]));
        assert!(flower_offset_is_clear(
            0.84,
            0.0,
            [0.0, 0.0],
            &[[0.42, 0.0]]
        ));
        assert!(!flower_offset_is_clear(0.0, 0.0, [0.0, 0.0], &[]));
        assert!(!flower_offset_is_clear(0.1, 0.0, [0.1, 0.0], &[]));
        assert!(flower_companion_offsets(17, 64, -9, 0, [0.0, 0.0]).is_empty());
        assert!(flower_companion_offsets(17, 64, -9, 4, [0.0, 0.0]).len() <= FLOWER_MAX_COMPANIONS);
    }

    #[test]
    fn config_controls_follow_java_two_column_grid() {
        // Width 560: columns are 268 wide with an 8 gap and 8 margins.
        let [x0, y0, w, h] = grass_config_cell(0, 10.0, 20.0, 560.0);
        assert_eq!([x0, y0, w, h], [18.0, 52.0, 268.0, 20.0]);
        // Index 1 is the right column of the same row.
        let [x1, y1, ..] = grass_config_cell(1, 10.0, 20.0, 560.0);
        assert_eq!([x1, y1], [18.0 + 268.0 + 8.0, 52.0]);
        // Index 2 wraps to the next row of the left column, 24 below.
        let [x2, y2, ..] = grass_config_cell(2, 10.0, 20.0, 560.0);
        assert_eq!([x2, y2], [18.0, 76.0]);
        // Cells never overlap and stay inside the panel's margins.
        let [.., w] = grass_config_cell(9, 10.0, 20.0, 560.0);
        assert!(x1 + w <= 10.0 + 560.0 - 8.0);
    }

    #[test]
    fn segmented_band_lookup_stays_in_one_variant_column() {
        // A column is chosen per blade, at a texel centre, and never leaves 0..1.
        for (u, v) in [(0.0_f32, 0.0_f32), (0.25, 0.75), (0.9, 0.1), (-0.3, 1.4)] {
            let band = segmented_band_u(u, v);
            assert!((0.0..1.0).contains(&band), "band {band}");
            let texel = band * SEGMENT_BAND_VARIANTS - 0.5;
            assert!((texel - texel.round()).abs() < 1e-4, "not a texel centre");
            // The same blade always picks the same column.
            assert_eq!(band, segmented_band_u(u, v));
        }
        // Bands follow height and stop inside the top texel.
        assert_eq!(segmented_band_v(0.0, 2.0), 0.0);
        assert!((segmented_band_v(0.5, 2.0) - 0.25).abs() < 1e-6);
        assert_eq!(segmented_band_v(1.0, 4.0), 0.999);
    }

    #[test]
    fn colour_wave_is_smoothed_wind_noise() {
        // smoothstep(0, 1, n) = n^2 (3 - 2n).
        for n in [0.0_f32, 0.1, 0.25, 0.5, 0.75, 1.0] {
            let expected = n * n * (3.0 - 2.0 * n);
            assert!((color_wave(n) - expected).abs() < 1e-6, "n={n}");
        }
        // Out-of-range noise is clamped before the smoothstep.
        assert_eq!(color_wave(-2.0), 0.0);
        assert_eq!(color_wave(3.0), 1.0);
    }

    #[test]
    fn blade_shading_applies_snow_before_the_gradient_like_the_shader() {
        let base = [0.5, 0.5, 0.5];
        // No snow: the gradient scales the byte-rounded tint.
        assert_eq!(shaded_blade_rgb(base, 0.5, 1.0, 0.0, 1.0), 0x0040_4040);
        // Full snow: the tint is white and the decoration is mixed away.
        assert_eq!(shaded_blade_rgb(base, 0.5, 1.0, 1.0, 1.0), 0x00FF_FFFF);
        // Half snow: tint = round(128 + 0.5 * 127) = 192, decoration = 0.75,
        // so each channel is round(192 * 0.75) = 144. Applying snow after the
        // gradient instead would give round(64 + 0.5 * 191) = 160.
        assert_eq!(shaded_blade_rgb(base, 0.5, 1.0, 0.5, 1.0), 0x0090_9090);
        // Brightness scales the result last.
        assert_eq!(shaded_blade_rgb(base, 0.5, 1.0, 0.0, 0.5), 0x0020_2020);
    }

    #[test]
    fn blade_particle_size_uses_lifetime_and_partial_tick() {
        let close = |a: f32, b: f32| (a - b).abs() < 1e-5;
        // At birth and at the end of a 20-tick life the sine envelope is zero.
        assert!(close(blade_particle_quad_size(0.2, 0, 20, 0.0), 0.0));
        assert!(close(blade_particle_quad_size(0.2, 20, 20, 0.0), 0.0));
        // Halfway through, it peaks at the full size.
        assert!(close(blade_particle_quad_size(0.2, 10, 20, 0.0), 0.2));
        // The partial tick advances the envelope, not just the integer age:
        // age 5.5 of 20 is sin(0.275 * pi) * 0.2.
        assert!(close(blade_particle_quad_size(0.2, 5, 20, 0.5), 0.152_081));
        // A degenerate lifetime never divides by zero.
        assert!(close(blade_particle_quad_size(0.2, 0, 0, 0.0), 0.0));
    }

    #[test]
    fn trail_stamp_params_follow_box_width_and_entity_width() {
        let close = |a: f32, b: f32| (a - b).abs() < 1e-5;
        // A 0.6-wide entity: scale 1, radius max(0.5, 0.54), strength 1.0.
        let (radius, strength) = trail_stamp_params(0.6, 0.6);
        assert!(close(radius, 0.54));
        assert!(close(strength, 1.0));
        // A baby half as wide shrinks scale to 0.5.
        let (radius, strength) = trail_stamp_params(0.3, 0.3);
        assert!(close(radius, 0.27));
        assert!(close(strength, 0.825));
        // A turned painting has a thin box but a full block of dimension width.
        let (radius, _) = trail_stamp_params(0.0625, 1.0);
        assert!(close(radius, 0.9));
        // Scale is clamped to 4, strength to 1.6.
        let (radius, strength) = trail_stamp_params(10.0, 10.0);
        assert!(close(radius, 9.0));
        assert!(close(strength, 1.6));
    }

    #[test]
    fn trail_texture_bytes_match_java_upload() {
        let mut trail = GrassTrailField::default();
        trail.recenter(0.0, 0.0);
        let i = 64 * TRAIL_TEXTURE_SIZE + 64;
        trail.dir_x[i] = 1.0;
        trail.dir_z[i] = 0.0;
        trail.strength[i] = 1.0;
        let j = i + 1;
        trail.dir_x[j] = -1.0;
        trail.dir_z[j] = 0.0;
        trail.strength[j] = 0.5;
        let bytes = trail.rgba();
        assert_eq!(bytes.len(), TRAIL_TEXTURE_SIZE * TRAIL_TEXTURE_SIZE * 4);
        assert_eq!(&bytes[i * 4..i * 4 + 4], &[255, 128, 255, 255]);
        // A negative direction is the low end of the 0..1 encoding, and 0.5 strength
        // rounds to 128.
        assert_eq!(&bytes[j * 4..j * 4 + 4], &[0, 128, 128, 255]);
        // An untouched cell is neutral: half direction, no strength.
        assert_eq!(&bytes[0..4], &[128, 128, 0, 255]);
    }

    #[test]
    fn trail_recenter_keeps_world_locked_cells_and_samples_linearly() {
        let mut trail = GrassTrailField::default();
        trail.recenter(0.0, 0.0);
        let cell_x = 32usize;
        let cell_z = 32usize;
        let i0 = cell_z * TRAIL_TEXTURE_SIZE + cell_x;
        let i1 = i0 + 1;
        trail.strength[i0] = 0.0;
        trail.strength[i1] = 1.0;
        trail.dir_x[i0] = 1.0;
        trail.dir_x[i1] = 0.0;
        trail.dir_z[i1] = 1.0;
        let world_x = trail.origin_world_x + (cell_x as f64 + 1.0) * TRAIL_CELL_SIZE;
        let world_z = trail.origin_world_z + (cell_z as f64 + 0.5) * TRAIL_CELL_SIZE;

        let (direction, strength) = trail.sample(world_x, world_z);
        assert!((direction[0] * direction[0] + direction[1] * direction[1] - 1.0).abs() < 1e-4);
        assert!((strength - TRAIL_SHADER_STRENGTH * 0.5).abs() < 1e-5);

        trail.recenter(TRAIL_CELL_SIZE, 0.0);
        let new_x = (world_x - trail.origin_world_x) / TRAIL_CELL_SIZE;
        let new_z = (world_z - trail.origin_world_z) / TRAIL_CELL_SIZE;
        assert!((new_x - cell_x as f64).abs() < 1e-9);
        assert!((new_z - (cell_z as f64 + 0.5)).abs() < 1e-9);
        let (_, moved_strength) = trail.sample(world_x, world_z);
        assert!((moved_strength - strength).abs() < 1e-5);
    }

    #[test]
    fn trail_stamp_blends_inward_and_decay_uses_java_cutoff() {
        let mut trail = GrassTrailField::default();
        trail.recenter(0.0, 0.0);
        trail.stamp(0.0, 0.0, 0.54, 1.0);
        // Sample the center of a stamped texel, avoiding the texel-boundary
        // bilinear blend between opposite directions from the stamp.
        let cell_wx = trail.origin_world_x + 64.5 * TRAIL_CELL_SIZE;
        let cell_wz = trail.origin_world_z + 64.5 * TRAIL_CELL_SIZE;
        let (dir, strength) = trail.sample(cell_wx, cell_wz);
        assert!(strength > 0.0);
        assert!((dir[0] * dir[0] + dir[1] * dir[1] - 1.0).abs() < 1e-4);

        // Find a nonzero cell from stamping, then force its value under the cutoff.
        let idx = trail
            .strength
            .iter()
            .position(|&v| v > 0.0)
            .expect("stamp should fill a cell");
        trail.strength[idx] = 0.0039;
        trail.dir_x[idx] = 1.0;
        trail.dir_z[idx] = 1.0;
        let neighbor = (idx + 1).min(trail.strength.len() - 1);
        trail.strength[neighbor] = 0.01;
        trail.decay();
        assert_eq!(trail.strength[idx], 0.0);
        assert_eq!(trail.dir_x[idx], 0.0);
        assert_eq!(trail.dir_z[idx], 0.0);
        assert!((trail.strength[neighbor] - 0.00997).abs() < 1e-6);
    }

    #[test]
    fn loaded_config_validation_rejects_bad_values_and_normalizes_ids() {
        let mut valid = GrassConfig::default();
        valid.plant_whitelist.insert(" fern ".into());
        assert!(valid.validate_loaded().is_ok());
        assert_eq!(parse_plant_id(" fern "), Some("minecraft:fern".to_owned()));

        let mut invalid = GrassConfig::default();
        invalid.blade_height = 1.31;
        assert!(invalid.validate_loaded().is_err());
        let mut invalid_id = GrassConfig::default();
        invalid_id.plant_whitelist.insert("minecraft:bad id".into());
        assert!(invalid_id.validate_loaded().is_err());
    }

    #[test]
    fn partial_config_preserves_defaults_and_uses_java_json_names() {
        let legacy: GrassConfig = serde_json::from_str(r#"{"blade_height":0.7}"#).unwrap();
        assert_eq!(legacy.blade_height, 0.7);
        assert_eq!(legacy.wind_speed, 100);
        assert!(legacy.grass_plants_as_blades);
        assert!(legacy.plant_blacklist.contains("minecraft:seagrass"));

        let java: GrassConfig =
            serde_json::from_str(r#"{"bladeHeight":0.8,"grassPlantsAsBlades":false}"#).unwrap();
        assert_eq!(java.blade_height, 0.8);
        assert!(!java.grass_plants_as_blades);
        let saved = serde_json::to_value(&java).unwrap();
        assert!(saved.get("bladeHeight").is_some());
        assert!(saved.get("grassPlantsAsBlades").is_some());
        assert!(saved.get("blade_height").is_none());
        let style: GrassConfig = serde_json::from_str(r#"{"grassStyle":"SEGMENTED"}"#).unwrap();
        assert_eq!(style.grass_style, GrassStyle::Segmented);
        assert_eq!(
            serde_json::to_value(style).unwrap()["grassStyle"],
            "SEGMENTED"
        );
    }

    #[test]
    fn only_short_and_tall_grass_convert_to_blades_by_default() {
        let config = GrassConfig::default();
        assert!(config.is_blade_grass_plant("minecraft:short_grass"));
        assert!(config.is_blade_grass_plant("minecraft:tall_grass"));
        assert!(!config.is_blade_grass_plant("minecraft:fern"));
        assert!(!config.is_blade_grass_plant("minecraft:large_fern"));
        assert!(!config.hides_block("minecraft:seagrass"));
        // Native block visibility is global per state; do not hide vanilla grass outside the
        // rendered replacement radius.
        assert!(!config.hides_block("minecraft:short_grass"));
        assert!(!config.hides_block("minecraft:tall_grass"));
    }

    /// `GrassConfig` value clamping mirrors `FabricConfig$Candidate.validate` in Java 1.4.5.
    #[test]
    fn visual_height_and_snow_blend_match_java_geometry() {
        let mut config = GrassConfig::default();
        assert!((config.visual_blade_height() - 0.435).abs() < 1e-6);
        config.grass_style = GrassStyle::Segmented;
        assert!((config.visual_blade_height() - 0.435).abs() < 1e-6);

        assert_eq!(shade_snow_blend(false, 1.0, 0.5, 1.0), 0.0);
        assert_eq!(shade_snow_blend(true, 1.0, 0.5, 0.0), 0.0);
        assert!(shade_snow_blend(true, 0.6, 0.5, 0.0) > 0.9);
        assert_eq!(shade_snow_blend(true, 1.0, 0.5, 1.0), 1.0);
    }

    #[test]
    fn config_clamps_match_java_bounds() {
        let mut config = GrassConfig::default();
        config.blades_per_block = 200;
        config.blade_height = 2.0;
        config.blade_width = 0.1;
        config.blade_gradient_curve = 9.0;
        config.clamp_all();
        assert_eq!(config.blades_per_block, 64);
        assert!((config.blade_height - 1.3).abs() < 1e-6);
        assert!((config.blade_width - 0.25).abs() < 1e-6);
        assert!((config.blade_gradient_curve - 4.0).abs() < 1e-6);
    }

    #[test]
    fn hue_shift_quantizes_channels_like_java_hsb_to_rgb() {
        let rgb = shift_hue_rgb(0x79C05A, 17.0);
        for channel in rgb {
            let byte = channel * 255.0;
            assert!(
                (byte - byte.round()).abs() < 1e-4,
                "channel {channel} is not 8-bit"
            );
        }
        assert_eq!(
            shift_hue_rgb(0x79C05A, 0.0),
            [
                0x79 as f32 / 255.0,
                0xC0 as f32 / 255.0,
                0x5A as f32 / 255.0,
            ]
        );
    }

    #[test]
    fn converted_grass_height_classes_match_java_emit_section() {
        assert_eq!(converted_grass_height_class("minecraft:short_grass"), 0);
        assert_eq!(converted_grass_height_class("minecraft:tall_grass"), 2);
    }

    /// `GrassSectionBuilder.emitSection`: grass blocks/slabs anchor their geometry to their
    /// top surface; converted and whitelisted plants sit at their own block y, lowered by
    /// 0.5 when directly above a bottom grass slab.
    #[test]
    fn grass_surface_y_matches_java_slab_offsets() {
        assert_eq!(grass_surface_y(64, true, false, false, false), 65.0);
        assert_eq!(grass_surface_y(64, false, true, true, false), 64.5);
        assert_eq!(grass_surface_y(64, false, true, false, false), 65.0);
        assert_eq!(grass_surface_y(64, false, false, false, true), 63.5);
        assert_eq!(grass_surface_y(64, false, false, false, false), 64.0);
    }

    #[test]
    fn wind_particle_speed_variation_matches_java_random_envelope() {
        let base = WIND_PARTICLE_GLIDE_SPEED * 1.1;
        assert!((wind_particle_glide_speed(base, 0.0) - base * 0.75).abs() < 1e-6);
        assert!((wind_particle_glide_speed(base, 0.5) - base).abs() < 1e-6);
        assert!((wind_particle_glide_speed(base, 1.0) - base * 1.25).abs() < 1e-6);
    }

    #[test]
    fn render_radius_slider_matches_java_eight_block_steps_and_bounds() {
        assert_eq!(render_radius_after_slider_step(80, -1), 72);
        assert_eq!(render_radius_after_slider_step(80, 1), 88);
        assert_eq!(render_radius_after_slider_step(16, -1), 16);
        assert_eq!(render_radius_after_slider_step(160, 1), 160);
    }

    #[test]
    fn trail_footprint_scale_uses_actual_box_width_and_java_clamps() {
        assert!((trail_footprint_scale(0.6) - 1.0).abs() < 1e-6);
        assert!((trail_footprint_scale(0.15) - TRAIL_MIN_FOOTPRINT_SCALE).abs() < 1e-6);
        assert!((trail_footprint_scale(10.0) - TRAIL_MAX_FOOTPRINT_SCALE).abs() < 1e-6);
    }

    #[test]
    fn radial_column_offsets_are_cached_nearest_first_and_within_radius() {
        let small = grass_column_offsets(3);
        assert_eq!(small.first().copied(), Some((0, 0)));
        assert!(small.iter().all(|&(x, z)| x * x + z * z <= 9));
        assert!(small.windows(2).all(|pair| {
            pair[0].0 * pair[0].0 + pair[0].1 * pair[0].1
                <= pair[1].0 * pair[1].0 + pair[1].1 * pair[1].1
        }));
        assert!(std::sync::Arc::ptr_eq(&small, &grass_column_offsets(3)));
    }

    #[test]
    fn blade_lod_rings_match_grass_geometry() {
        assert_eq!(block_blade_count(64, 16.0, true), 64);
        assert_eq!(block_blade_count(64, 50.0 * 50.0, true), 54);
        assert_eq!(block_blade_count(64, 100.0 * 100.0, true), 32);
        assert_eq!(block_blade_count(64, 130.0 * 130.0, true), 13);
        assert_eq!(block_blade_count(64, 200.0 * 200.0, false), 64);
    }

    #[test]
    fn blade_segments_follow_block_lod_rings() {
        // `GrassSectionBuilder.emitBlock`: 4 segments within 32 blocks, 1 once the block is
        // in LOD level 1 or beyond, and 2 otherwise (LOD disabled).
        assert_eq!(block_segment_count(32.0 * 32.0, true), 4);
        assert_eq!(block_segment_count(32.0 * 32.0 + 0.5, true), 1);
        assert_eq!(block_segment_count(80.0 * 80.0, true), 1);
        assert_eq!(block_segment_count(130.0 * 130.0, true), 1);
        assert_eq!(block_segment_count(50.0 * 50.0, false), 2);
        assert_eq!(block_segment_count(16.0 * 16.0, false), 4);
    }

    #[test]
    fn sparsity_keeps_taller_areas_first() {
        // Java `GrassClumpField.keepBlade`: score = (1 - h) * 0.85 + clamp(rand) * 0.15,
        // kept when score < 1 - sparsity. Taller areas survive; the 15% random share
        // can rescue shorter blades only against small sparsity.
        assert!(!keep_blade(0.0, 0.0, 0.5));
        assert!(keep_blade(1.0, 0.0, 0.5));
        assert!(!keep_blade(0.0, 1.0, 0.5));
        assert!(keep_blade(1.0, 1.0, 0.5));
        assert!(keep_blade(0.5, 0.0, 0.5));
        assert!(keep_blade(1.0, 0.0, 0.9));
        assert!(!keep_blade(1.0, 1.0, 0.9));
        assert!(!keep_blade(0.0, 0.0, 1.0));
        assert!(keep_blade(0.0, 0.0, 0.0));
    }

    #[test]
    fn blade_width_tapers_at_java_split_fraction() {
        let base = blade_width_at(0.0, GrassStyle::Tapered, 1.0);
        let mid = blade_width_at(2.0 / 3.0, GrassStyle::Tapered, 1.0);
        let tip = blade_width_at(1.0, GrassStyle::Tapered, 1.0);
        assert!(base < mid);
        assert!(mid > tip);
        assert!((tip - BAKED_TIP_WIDTH * TAPERED_WIDTH_SCALE).abs() < 1e-5);
    }

    #[test]
    fn whitelist_is_not_misrendered_as_grass_blades() {
        let mut config = GrassConfig::default();
        config.plant_whitelist.insert("minecraft:fern".into());
        assert!(!config.is_blade_grass_plant("minecraft:fern"));
        assert!(!config.hides_block("minecraft:fern"));
        config.plant_blacklist.insert("minecraft:fern".into());
        assert!(!config.is_blade_grass_plant("minecraft:fern"));
        assert!(!config.hides_block("minecraft:fern"));
    }

    /// Every sprite the renderer samples is packed by the mod's own atlas, so the
    /// blades are not silently skipped when a lookup misses.
    #[test]
    fn sampled_sprites_are_in_the_mod_atlas() {
        let dir =
            PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../horizon-mods/grassiergrass");
        let atlas: serde_json::Value = serde_json::from_slice(
            &std::fs::read(dir.join("assets/grassiergrass/atlases/blocks.json")).unwrap(),
        )
        .unwrap();
        let packed: Vec<&str> = atlas["sources"]
            .as_array()
            .unwrap()
            .iter()
            .filter_map(|s| s["resource"].as_str())
            .collect();
        for sprite in [
            GRASS_TAPERED_SPRITE,
            GRASS_SEGMENTED_SPRITE,
            GRASS_WIND_SPRITE,
        ] {
            assert!(packed.contains(&sprite), "atlas does not pack {sprite}");
        }
    }
}
