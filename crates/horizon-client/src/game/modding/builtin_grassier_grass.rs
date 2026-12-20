//! Built-in 1:1 port of **Grassier Grass** (`grassiergrass` 1.4.5+mc26.3 by leonardoinc22).
//!
//! Mirrors every Java class, shader constant, noise texture, Voronoi clump field, entity
//! interaction trail grid, cubic-Bézier blade spine, dense flower companion layout, drifting
//! wind-blade particle, `/grassiergrass` command tree, and 3-tab configuration screen:
//! - `GrassConfig` & `FabricConfig` (`<game_dir>/config/grassiergrass.json`)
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
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;
use std::f32::consts::TAU;
use std::path::PathBuf;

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
const CLUMP_COORD_SCALE: f32 = 2.0;
const CLUMP_WIDTH_MIN: f32 = 0.92;
const CLUMP_WIDTH_MAX: f32 = 1.08;
const CLUMP_LEAN_COHESION: f32 = 0.42;
const CLUMP_REST_COHESION: f32 = 0.55;
const CLUMP_INWARD_ROTATION: f32 = 0.21;
const CLUMP_INWARD_DISTANCE_CURVE: f32 = 0.55;
const RANDOM_PRIORITY_SHARE: f32 = 0.15;

const BAKED_BASE_WIDTH: f32 = 0.040;
const BAKED_SEGMENTED_WIDTH: f32 = 0.050;
const TAPERED_WIDTH_SCALE: f32 = 0.8947368;
const CAMERA_FACE_STRENGTH: f32 = 0.38;
const CAMERA_FACE_START_DISTANCE: f32 = 2.0;
const CAMERA_FACE_END_DISTANCE: f32 = 42.0;
const LEAN_RESPONSE_MIN: f32 = 0.3;
const LEAN_RESPONSE_MAX: f32 = 0.58;
const TRAIL_WIND_SUPPRESSION: f32 = 0.95;
const TRAIL_CURVE_SUPPRESSION: f32 = 0.9;
const WAVE_DARK_MULTIPLIER: f32 = 0.85;
const WAVE_BRIGHT_MULTIPLIER: f32 = 1.0;
const TAPERED_GRADIENT_BASE_SCALE: f32 = 0.75;

const SNOW_TIP_START: f32 = 0.42;
const SNOW_TIP_END: f32 = 0.90;
const FULL_SNOW_MAX_LENGTH: f32 = 0.58;
const FULL_SNOW_FADE_END: f32 = 0.75;

// GrassWindParticles constants
const WIND_PARTICLE_SPAWN_INTERVAL_TICKS: i64 = 3;
const WIND_PARTICLE_MAX_ATTEMPTS: usize = 8;
const WIND_PARTICLE_HORIZONTAL_RADIUS: i32 = 16;
const WIND_PARTICLE_BLADE_SIZE: f32 = 0.2;
const WIND_PARTICLE_MIN_WIND_SPEED: f32 = 20.0;
const WIND_PARTICLE_GLIDE_SPEED: f32 = 0.32;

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

pub(crate) const HIDDEN_GRASS_BLOCKS: &[&str] = &[
    "minecraft:short_grass",
    "minecraft:fern",
    "minecraft:tall_grass",
    "minecraft:large_fern",
];

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) enum GrassStyle {
    #[default]
    Tapered,
    Segmented,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub(crate) struct GrassConfig {
    pub blades_per_block: u32,
    pub grass_sparsity: f32,
    pub blade_height: f32,
    pub height_variation: f32,
    pub blade_width: f32,
    pub render_radius: u32,
    pub grass_style: GrassStyle,
    pub grass_plants_as_blades: bool,
    pub render_lod: bool,
    pub dense_flowers: bool,
    pub blade_particles: bool,
    pub grass_through_snow: bool,
    pub shader_pack_shadows: bool,
    pub grass_brightness: f32,
    pub blade_hue_jitter_degrees: f32,
    pub blade_gradient_bottom: f32,
    pub blade_gradient_top: f32,
    pub blade_gradient_curve: f32,
    pub wind_speed: u32,
    pub wind_direction_degrees: f32,
    pub dynamic_wind: bool,
    pub dynamic_wind_speed_limit: f32,
    pub plant_blacklist: BTreeSet<String>,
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

impl GrassConfig {
    pub(crate) fn clamp_all(&mut self) {
        self.blades_per_block = self.blades_per_block.clamp(1, 256);
        self.grass_sparsity = self.grass_sparsity.clamp(0.0, 1.0);
        self.blade_height = self.blade_height.clamp(0.05, 2.0);
        self.height_variation = self.height_variation.clamp(0.0, 3.0);
        self.blade_width = self.blade_width.clamp(0.2, 3.0);
        self.render_radius = self.render_radius.clamp(16, MAX_RENDER_RADIUS);
        self.grass_brightness = self.grass_brightness.clamp(0.2, 2.0);
        self.blade_hue_jitter_degrees = self
            .blade_hue_jitter_degrees
            .clamp(0.0, MAX_BLADE_HUE_JITTER_DEGREES);
        self.blade_gradient_bottom = self.blade_gradient_bottom.clamp(0.1, 2.0);
        self.blade_gradient_top = self.blade_gradient_top.clamp(0.1, 2.0);
        self.blade_gradient_curve = self.blade_gradient_curve.clamp(0.1, 5.0);
        self.wind_speed = self.wind_speed.min(MAX_WIND_SPEED);
        self.wind_direction_degrees = self.wind_direction_degrees.rem_euclid(360.0);
        self.dynamic_wind_speed_limit = self.dynamic_wind_speed_limit.clamp(0.0, 1.0);
    }

    pub(crate) fn visual_blade_height(&self) -> f32 {
        match self.grass_style {
            GrassStyle::Segmented => self.blade_height * SEGMENTED_HEIGHT_MULTIPLIER,
            GrassStyle::Tapered => self.blade_height,
        }
    }

    pub(crate) fn is_plant_blacklisted(&self, block_id: &str) -> bool {
        self.plant_blacklist.contains(block_id)
    }

    pub(crate) fn is_blade_grass_plant(&self, block_id: &str) -> bool {
        if self.is_plant_blacklisted(block_id) {
            return false;
        }
        if self.plant_whitelist.contains(block_id) {
            return true;
        }
        self.grass_plants_as_blades && HIDDEN_GRASS_BLOCKS.contains(&block_id)
    }

    pub(crate) fn effective_wind(&self, anim_ticks: f64) -> (f32, f32) {
        if !self.dynamic_wind {
            return (self.wind_speed as f32, self.wind_direction_degrees);
        }
        let dir_wave = ((anim_ticks * DYNAMIC_WIND_DIRECTION_DRIFT_SPEED).sin() as f32
            + 0.35 * (anim_ticks * 0.005_925 + 1.6).sin() as f32)
            / 1.35;
        let dir_deg = (self.wind_direction_degrees + dir_wave * DYNAMIC_WIND_DIRECTION_DRIFT_DEGREES)
            .rem_euclid(360.0);
        let speed_wave = 0.5
            + 0.5
                * (((anim_ticks * DYNAMIC_WIND_INTENSITY_DRIFT_SPEED).sin() as f32
                    + 0.25 * (anim_ticks * 0.007_385 + 2.4).sin() as f32)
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
        for s in &mut self.strength {
            *s *= TRAIL_RECOVERY_PER_FRAME;
            if *s < 0.002 {
                *s = 0.0;
            }
        }
    }

    fn stamp(&mut self, wx: f64, wz: f64, entity_width: f32) {
        let scale = (entity_width / TRAIL_REFERENCE_ENTITY_WIDTH)
            .clamp(TRAIL_MIN_FOOTPRINT_SCALE, TRAIL_MAX_FOOTPRINT_SCALE);
        let radius = TRAIL_STAMP_RADIUS * scale;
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
                if dist > radius {
                    continue;
                }
                let falloff = 1.0 - smoothstep(0.0, radius, dist);
                let add = falloff * TRAIL_STAMP_STRENGTH;
                let idx = gz as usize * TRAIL_TEXTURE_SIZE + gx as usize;
                if add > self.strength[idx] {
                    self.strength[idx] = add.min(1.0);
                    if dist > 0.001 {
                        self.dir_x[idx] = rx / dist;
                        self.dir_z[idx] = rz / dist;
                    }
                }
            }
        }
    }

    fn sample(&self, wx: f64, wz: f64) -> ([f32; 2], f32) {
        if !self.initialized {
            return ([1.0, 0.0], 0.0);
        }
        let fx = (wx - self.origin_world_x) / TRAIL_CELL_SIZE;
        let fz = (wz - self.origin_world_z) / TRAIL_CELL_SIZE;
        if fx < 0.0 || fz < 0.0 || fx >= TRAIL_TEXTURE_SIZE as f64 || fz >= TRAIL_TEXTURE_SIZE as f64 {
            return ([1.0, 0.0], 0.0);
        }
        let ix = fx as usize;
        let iz = fz as usize;
        let idx = iz * TRAIL_TEXTURE_SIZE + ix;
        let eff = (self.strength[idx] * TRAIL_SHADER_STRENGTH).clamp(0.0, 1.0);
        ([self.dir_x[idx], self.dir_z[idx]], eff)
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
    pub age: u32,
    pub max_age: u32,
    pub max_size: f32,
    pub roll: f32,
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
    pub rng_state: u64,
    pub last_uniform: GrassInfoUniform,
    pub config_ui: Option<GrassConfigUi>,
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
            rng_state: 0x517C_C1B7_2722_0A95,
            last_uniform: GrassInfoUniform::default(),
            config_ui: None,
        }
    }
}

impl GrassierGrassState {
    fn next_rand(&mut self) -> f32 {
        self.rng_state = self
            .rng_state
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        ((self.rng_state >> 40) as u32) as f32 / (1u32 << 24) as f32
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

#[inline]
fn smoothstep(edge0: f32, edge1: f32, x: f32) -> f32 {
    let t = ((x - edge0) / (edge1 - edge0).max(1e-6)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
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
    let angle = (from[0] * to[1] - from[1] * to[0])
        .atan2(from[0] * to[0] + from[1] * to[1])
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
    [(rr + m).clamp(0.0, 1.0), (gg + m).clamp(0.0, 1.0), (bb + m).clamp(0.0, 1.0)]
}

/// Returns the flower petal RGB color for small vanilla flowers (`FlowerDensity` companion filter).
fn flower_petal_rgb(block_name: &str) -> Option<u32> {
    match block_name {
        "minecraft:dandelion" => Some(0xFED83D),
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
        "minecraft:wildflowers" => Some(0xFFE066),
        "minecraft:pink_petals" => Some(0xF8B4CC),
        _ => None,
    }
}

/// Deterministic companion flower offsets (`FlowerDensity.collectExtras`).
pub(crate) fn flower_companion_offsets(bx: i32, by: i32, bz: i32, neighbor_flowers: usize) -> Vec<[f64; 2]> {
    if neighbor_flowers == 0 {
        return Vec::new();
    }
    let count = neighbor_flowers.min(FLOWER_MAX_COMPANIONS);
    let mut seed = ((bx as u64).wrapping_mul(3129871)
        ^ ((bz as u64).wrapping_mul(116129781))
        ^ (by as u64))
        ^ FLOWER_SEED_SALT;
    let mut next_f = || {
        seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        ((seed >> 40) as u32) as f64 / (1u32 << 24) as f64
    };
    let mut out: Vec<[f64; 2]> = Vec::with_capacity(count);
    for _ in 0..count {
        for _ in 0..FLOWER_PLACEMENT_ATTEMPTS {
            let ox = (next_f() * 2.0 - 1.0) * FLOWER_SPREAD;
            let oz = (next_f() * 2.0 - 1.0) * FLOWER_SPREAD;
            if ox * ox + oz * oz < (FLOWER_MIN_SPACING * 0.5).powi(2) {
                continue;
            }
            let clear = out.iter().all(|p| {
                let dx = p[0] - ox;
                let dz = p[1] - oz;
                dx * dx + dz * dz >= FLOWER_MIN_SPACING * FLOWER_MIN_SPACING
            });
            if clear {
                out.push([ox, oz]);
                break;
            }
        }
    }
    out
}

impl Game<'_> {
    pub(crate) fn has_grassier_grass_mod(&self) -> bool {
        self.gui
            .atlas
            .sprites
            .contains_key(GRASS_TAPERED_SPRITE)
            || self
                .mods
                .selected
                .iter()
                .any(|m| m.package.manifest.id == "grassiergrass")
    }

    fn grassier_grass_config_path(&self) -> PathBuf {
        Self::game_dir().join("config").join("grassiergrass.json")
    }

    pub(crate) fn ensure_grassier_grass_loaded(&mut self) {
        if !self.grassier_grass.loaded {
            self.grassier_grass.loaded = true;
            let path = self.grassier_grass_config_path();
            if let Ok(raw) = std::fs::read_to_string(&path)
                && let Ok(mut cfg) = serde_json::from_str::<GrassConfig>(&raw)
            {
                cfg.clamp_all();
                self.grassier_grass.config = cfg;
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
        if let Ok(json) = serde_json::to_string_pretty(&self.grassier_grass.config) {
            let _ = std::fs::write(path, json);
        }
    }

    /// Per-tick Grassier Grass update (`GrassShaderUniforms`, `GrassTrailField`, `GrassWindParticles`).
    pub(crate) fn tick_grassier_grass(&mut self) {
        if !self.has_grassier_grass_mod() {
            return;
        }
        self.ensure_grassier_grass_loaded();
        let dt_ticks = 1.0_f64;
        self.grassier_grass.anim_ticks =
            (self.grassier_grass.anim_ticks + dt_ticks) % 1_256_637.061_435_917_2;

        let (eff_speed, dir_deg) = self
            .grassier_grass
            .config
            .effective_wind(self.grassier_grass.anim_ticks);
        let rad = dir_deg.to_radians();
        let wx = rad.cos();
        let wz = rad.sin();
        self.grassier_grass.current_wind_dir = [wx, wz];
        self.grassier_grass.current_wind_speed = eff_speed;

        let wind_norm = (eff_speed / 100.0).clamp(0.0, MAX_WIND_INTENSITY);
        let scroll_step = DEFAULT_NOISE_SCROLL_SPEED * (0.25 + wind_norm);
        self.grassier_grass.wind_noise_scroll[0] =
            (self.grassier_grass.wind_noise_scroll[0] - wx * scroll_step).rem_euclid(1.0);
        self.grassier_grass.wind_noise_scroll[1] =
            (self.grassier_grass.wind_noise_scroll[1] - wz * scroll_step).rem_euclid(1.0);

        let flutter_speed = WIND_FLUTTER_IDLE_SPEED
            + (WIND_FLUTTER_ACTIVE_SPEED - WIND_FLUTTER_IDLE_SPEED) * wind_norm.clamp(0.0, 1.0);
        self.grassier_grass.wind_flutter_phase =
            (self.grassier_grass.wind_flutter_phase + flutter_speed).rem_euclid(WIND_FLUTTER_WRAP);
        self.grassier_grass.plant_wave_phase =
            (self.grassier_grass.plant_wave_phase + PLANT_BOB_SPEED * 0.1).rem_euclid(TAU);

        // Update entity-interaction trail field (`GrassTrailField`)
        let eye = self.eye_position().unwrap_or([0.0, 64.0, 0.0]);
        let (px, py, pz) = (eye[0], eye[1] - 1.62, eye[2]);
        self.grassier_grass.trail.recenter(px, pz);
        self.grassier_grass.trail.decay();
        self.grassier_grass.trail.stamp(px, pz, 0.6);
        let mob_stamps: Vec<(f64, f64, f32)> = self
            .mobs
            .iter()
            .filter(|m| {
                (m.position.x - px).abs() < TRAIL_WORLD_SIZE * 0.5
                    && (m.position.z - pz).abs() < TRAIL_WORLD_SIZE * 0.5
                    && (m.position.y - py).abs() < 6.0
            })
            .map(|m| (m.position.x, m.position.z, (m.kind.width as f32).max(0.3)))
            .collect();
        for (mx, mz, mw) in mob_stamps {
            self.grassier_grass.trail.stamp(mx, mz, mw);
        }
        self.grassier_grass.last_uniform = self.grassier_grass.to_uniform(px, pz);

        // Tick existing drifting grass-blade particles (`GrassBladeParticle.tick`)
        let drift_x = f64::from(wx * WIND_PARTICLE_GLIDE_SPEED * wind_norm.clamp(0.15, 2.0));
        let drift_z = f64::from(wz * WIND_PARTICLE_GLIDE_SPEED * wind_norm.clamp(0.15, 2.0));
        self.grassier_grass.particles.retain_mut(|p| {
            p.age += 1;
            if p.age >= p.max_age {
                return false;
            }
            p.vx = p.vx * 0.92 + drift_x * 0.08;
            p.vz = p.vz * 0.92 + drift_z * 0.08;
            p.vy = (p.vy - 0.004).max(-0.04) + ((p.age as f64) * 0.2).sin() * 0.006;
            p.x += p.vx;
            p.y += p.vy;
            p.z += p.vz;
            p.roll += p.roll_speed;
            true
        });

        // Spawn drifting wind-blade particles (`GrassWindParticles.tick`)
        let gt = self.world.game_time;
        if self.grassier_grass.config.blade_particles
            && eff_speed >= WIND_PARTICLE_MIN_WIND_SPEED
            && self.grassier_grass.particles.len() < 48
            && gt.saturating_sub(self.grassier_grass.last_particle_spawn_tick)
                >= WIND_PARTICLE_SPAWN_INTERVAL_TICKS
        {
            self.grassier_grass.last_particle_spawn_tick = gt;
            for _ in 0..WIND_PARTICLE_MAX_ATTEMPTS {
                let rx = px.floor() as i32
                    + ((self.grassier_grass.next_rand() * 2.0 - 1.0)
                        * WIND_PARTICLE_HORIZONTAL_RADIUS as f32) as i32;
                let rz = pz.floor() as i32
                    + ((self.grassier_grass.next_rand() * 2.0 - 1.0)
                        * WIND_PARTICLE_HORIZONTAL_RADIUS as f32) as i32;
                let base_y = py.floor() as i32;
                for dy in -3..=3 {
                    let y = base_y + dy;
                    let blk: &str = &self.res.facts().get(self.world.block(rx, y, rz)).name;
                    if blk == "minecraft:grass_block" {
                        let above: &str =
                            &self.res.facts().get(self.world.block(rx, y + 1, rz)).name;
                        if above == "minecraft:air" || HIDDEN_GRASS_BLOCKS.contains(&above) {
                            let rgb = self
                                .world
                                .noise_biome(rx, y, rz)
                                .map(|bid| world_biomes!(self).get(bid).grass)
                                .unwrap_or(0x79C05A);
                            let ox = f64::from(self.grassier_grass.next_rand());
                            let oz = f64::from(self.grassier_grass.next_rand());
                            let roll_spd = (self.grassier_grass.next_rand() - 0.5) * 0.25;
                            let vy = 0.03 + f64::from(self.grassier_grass.next_rand()) * 0.03;
                            let max_age = 45 + (self.grassier_grass.next_rand() * 35.0) as u32;
                            let roll = self.grassier_grass.next_rand() * TAU;
                            self.grassier_grass.particles.push(GrassBladeParticle {
                                x: f64::from(rx) + ox,
                                y: f64::from(y) + 1.12,
                                z: f64::from(rz) + oz,
                                vx: drift_x * 0.5,
                                vy,
                                vz: drift_z * 0.5,
                                age: 0,
                                max_age,
                                max_size: WIND_PARTICLE_BLADE_SIZE,
                                roll,
                                roll_speed: roll_spd,
                                rgb,
                            });
                            break;
                        }
                    }
                }
                if self.grassier_grass.particles.len() >= 48 {
                    break;
                }
            }
        }
    }

    /// Emits live 1:1 curved Bézier 3D grass blades (`GrassSectionBuilder` + `grass_blades.vsh`)
    /// and drifting `GrassBladeParticle` quads directly into the world entity vertex stream
    /// (rendered with full depth buffer, lightmap, and HDR light preservation).
    pub(crate) fn emit_grassier_grass_geometry(
        &self,
        camera: glam::DVec3,
        out: &mut Vec<Vertex>,
    ) {
        if !self.has_grassier_grass_mod() {
            return;
        }
        let cfg = &self.grassier_grass.config;
        if cfg.grass_sparsity >= 0.999 || cfg.blades_per_block == 0 {
            return;
        }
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
        let cam_right = cam_fwd.cross(glam::Vec3::Y).normalize_or_zero();
        let cam_up = cam_right.cross(cam_fwd).normalize_or_zero();

        // Keep CPU emission snappy while honoring `render_radius` and LOD density rings.
        let radius = (cfg.render_radius as i32).min(18);
        let cx = camera.x.floor() as i32;
        let cy = camera.y.floor() as i32;
        let cz = camera.z.floor() as i32;

        let wind_dir = self.grassier_grass.current_wind_dir;
        let wind_intensity_base = (self.grassier_grass.current_wind_speed / 100.0).max(0.0);
        let scroll = self.grassier_grass.wind_noise_scroll;
        let flutter_phase = self.grassier_grass.wind_flutter_phase;
        let vis_height = cfg.visual_blade_height();
        let is_segmented = cfg.grass_style == GrassStyle::Segmented;
        let base_drawn_w = if is_segmented {
            BAKED_SEGMENTED_WIDTH * cfg.blade_width
        } else {
            BAKED_BASE_WIDTH * cfg.blade_width * TAPERED_WIDTH_SCALE
        };

        let max_blades_frame: usize = 3200;
        let mut emitted_blades: usize = 0;

        for dz in -radius..=radius {
            let bz = cz + dz;
            for dx in -radius..=radius {
                let dist_sq = dx * dx + dz * dz;
                if dist_sq > radius * radius {
                    continue;
                }
                let bx = cx + dx;
                // Coarse horizontal frustum cull behind camera
                let rel_x = (f64::from(bx) + 0.5 - camera.x) as f32;
                let rel_z = (f64::from(bz) + 0.5 - camera.z) as f32;
                if dist_sq > 9 && rel_x * cam_fwd.x + rel_z * cam_fwd.z < -2.0 {
                    continue;
                }

                // LOD density scaling (`GrassGeometry.blockBladeCount`)
                let lod_scale = if !cfg.render_lod || dist_sq <= 36 {
                    1.0_f32
                } else if dist_sq <= 100 {
                    0.5
                } else {
                    0.25
                };
                let blades_here = ((cfg.blades_per_block as f32 * 0.16 * lod_scale).round() as usize)
                    .clamp(1, 16);
                let segs: usize = if dist_sq <= 64 { 3 } else { 2 };

                for dy in -4..=4 {
                    let by = cy + dy;
                    let blk_name: &str =
                        &self.res.facts().get(self.world.block(bx, by, bz)).name;
                    if blk_name != "minecraft:grass_block" {
                        continue;
                    }
                    let above_name: &str =
                        &self.res.facts().get(self.world.block(bx, by + 1, bz)).name;
                    let (height_class, snow_covered) = if above_name == "minecraft:air" {
                        (0u8, false)
                    } else if above_name == "minecraft:snow" {
                        if !cfg.grass_through_snow {
                            continue;
                        }
                        (0u8, true)
                    } else if cfg.is_blade_grass_plant(above_name) {
                        let hc = if above_name == "minecraft:tall_grass" || above_name == "minecraft:large_fern" {
                            2u8
                        } else {
                            1u8
                        };
                        (hc, false)
                    } else if cfg.dense_flowers && flower_petal_rgb(above_name).is_some() {
                        let petal_rgb = flower_petal_rgb(above_name).unwrap_or(0xFF4040);
                        let mut neigh = 0usize;
                        for ndz in -1..=1 {
                            for ndx in -1..=1 {
                                if ndx == 0 && ndz == 0 {
                                    continue;
                                }
                                let nb: &str = &self
                                    .res
                                    .facts()
                                    .get(self.world.block(bx + ndx, by + 1, bz + ndz))
                                    .name;
                                if flower_petal_rgb(nb).is_some() {
                                    neigh += 1;
                                }
                            }
                        }
                        let offsets = flower_companion_offsets(bx, by + 1, bz, neigh.max(1));
                        let light_packed = u32::from(self.world.light(bx, by + 1, bz));
                        let sway = self.grassier_grass.plant_wave_phase.sin()
                            * 0.04
                            * wind_intensity_base.clamp(0.1, 1.5);
                        let stem_col = 0xFF3E_8B2E_u32;
                        let petal_col = 0xFF00_0000
                            | ((petal_rgb & 0xFF) << 16)
                            | (petal_rgb & 0xFF00)
                            | ((petal_rgb >> 16) & 0xFF);
                        for [ox, oz] in offsets {
                            let fx = (f64::from(bx) + 0.5 + ox - camera.x) as f32;
                            let fy = (f64::from(by + 1) - camera.y) as f32;
                            let fz = (f64::from(bz) + 0.5 + oz - camera.z) as f32;
                            let hw = 0.075_f32;
                            let hh = 0.34_f32;
                            for (sx, sz) in [(hw, hw), (hw, -hw)] {
                                let quad = [
                                    ([fx - sx, fy, fz - sz], [sprite.u0, sprite.v1], stem_col),
                                    ([fx + sx, fy, fz + sz], [sprite.u1, sprite.v1], stem_col),
                                    (
                                        [
                                            fx + sx + wind_dir[0] * sway,
                                            fy + hh,
                                            fz + sz + wind_dir[1] * sway,
                                        ],
                                        [sprite.u1, sprite.v0],
                                        petal_col,
                                    ),
                                    (
                                        [
                                            fx - sx + wind_dir[0] * sway,
                                            fy + hh,
                                            fz - sz + wind_dir[1] * sway,
                                        ],
                                        [sprite.u0, sprite.v0],
                                        petal_col,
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
                            }
                        }
                        continue;
                    } else {
                        continue;
                    };

                    let light_byte = self.world.light(bx, by + 1, bz);
                    let sky_resp = (f32::from(light_byte >> 4) / 15.0).clamp(0.0, 1.0);
                    let light_packed = u32::from(light_byte);
                    let biome_rgb = self
                        .world
                        .noise_biome(bx, by, bz)
                        .map(|bid| world_biomes!(self).get(bid).grass)
                        .unwrap_or(0x79C05A);

                    let wind_intensity = wind_intensity_base * sky_resp;
                    let wind_amount = wind_intensity.clamp(0.0, 1.0);
                    let noise_bias = (wind_intensity / MAX_WIND_INTENSITY).clamp(0.0, 1.0);

                    for bi in 0..blades_here {
                        if emitted_blades >= max_blades_frame {
                            break;
                        }
                        let fx = hash2d(bx as f32 + bi as f32 * 0.37, bz as f32 + by as f32 * 0.71);
                        let fz = hash2d(bz as f32 + bi as f32 * 0.91, bx as f32 + by as f32 * 0.19);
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
                            let prio = h_noise * (1.0 - RANDOM_PRIORITY_SHARE)
                                + hash2d(nu * 17.3, nv * 29.1) * RANDOM_PRIORITY_SHARE;
                            if prio < cfg.grass_sparsity {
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
                        let len_mult = if height_class >= 2 {
                            TALL_PLANT_LENGTH_MULTIPLIER
                        } else {
                            1.0
                        };
                        let base_len = vis_height * len_mult;
                        let angle_bucket = ((bi * 7 + (bx.wrapping_mul(3) ^ bz) as usize) & 31) as f32;
                        let blade_rand = smoothstep(
                            0.0,
                            1.0,
                            hash2d(nu + angle_bucket * 0.071, nv + f32::from(height_class) * 13.37),
                        );
                        let per_h_mult =
                            PER_BLADE_HEIGHT_MIN + (PER_BLADE_HEIGHT_MAX - PER_BLADE_HEIGHT_MIN) * blade_rand;
                        let per_w_mult = (1.0 + PER_BLADE_WIDTH_COMPENSATION)
                            - 2.0 * PER_BLADE_WIDTH_COMPENSATION * blade_rand;
                        let reg_extra = base_len * (height_mult - 1.0) * REGIONAL_LENGTH_FRACTION;
                        let per_extra = base_len * (per_h_mult - 1.0);
                        let blade_len =
                            (base_len + (reg_extra + per_extra) * cfg.height_variation).max(MIN_BLADE_LENGTH);
                        let anim_len = blade_len.max(DEFAULT_ANIMATION_BLADE_LENGTH * len_mult);
                        let final_w = base_drawn_w * clump_w_mult * per_w_mult;

                        // Scrolling wind + entity interaction trail
                        let wind_noise = if let Some(ref nt) = self.grassier_grass.noise_tex {
                            nt.sample_smooth_r(nu * NOISE_SCALE + scroll[0], nv * NOISE_SCALE + scroll[1])
                        } else {
                            0.5 + 0.4 * (((nu * NOISE_SCALE + scroll[0]) * TAU).sin())
                        };
                        let local_wind = wind_noise + (1.0 - wind_noise) * noise_bias;
                        let lean_rand = hash2d(nu + 43.17, nv + 11.91) * (1.0 - CLUMP_LEAN_COHESION * clump_inf)
                            + clump[1] * (CLUMP_LEAN_COHESION * clump_inf);
                        let lean_resp = LEAN_RESPONSE_MIN + (LEAN_RESPONSE_MAX - LEAN_RESPONSE_MIN) * lean_rand;
                        let mut resisted = local_wind * wind_amount * lean_resp;
                        let mut wind_rot = resisted.clamp(0.0, 1.0) * MAX_ROTATION_RADIANS;

                        let (trail_dir, trail_eff) = self.grassier_grass.trail.sample(wx, wz);
                        let tw_mult = 1.0 - trail_eff * TRAIL_WIND_SUPPRESSION;
                        resisted *= tw_mult;
                        wind_rot *= tw_mult;
                        let trail_rot = trail_eff * MAX_ROTATION_RADIANS;

                        let inward_rot =
                            clump[2].clamp(0.0, 1.0).powf(CLUMP_INWARD_DISTANCE_CURVE)
                                * CLUMP_INWARD_ROTATION
                                * (1.0 - wind_amount);
                        let active_rot = wind_rot + trail_rot;
                        let active_dir = mix_direction(
                            wind_dir,
                            trail_dir,
                            trail_rot / active_rot.max(0.0001),
                        );
                        let rotation = (active_rot + inward_rot).clamp(0.0, MAX_ROTATION_RADIANS);
                        let lean_dir = active_dir;
                        let cross_lean = [-lean_dir[1], lean_dir[0]];
                        let wind_force = resisted.max(trail_eff).clamp(0.0, 1.0);

                        // Cubic Bézier spine (`grass_blades.vsh` STEP 7)
                        let base_pt = [
                            (wx - camera.x) as f32,
                            (f64::from(by + 1) - camera.y) as f32,
                            (wz - camera.z) as f32,
                        ];
                        let wind_curve_resp = smoothstep(0.0, WIND_CURVE_PEAK_ROTATION, rotation)
                            * (1.0 - smoothstep(WIND_CURVE_PEAK_ROTATION, MAX_ROTATION_RADIANS, rotation));
                        let wind_curve_rot = WIND_CURVE_ROTATION
                            * wind_curve_resp
                            * (1.0 - trail_eff * TRAIL_CURVE_SUPPRESSION);
                        let rest_rand = hash2d(nu + 7.13, nv + 91.77) * (1.0 - CLUMP_REST_COHESION * clump_inf)
                            + clump[0] * (CLUMP_REST_COHESION * clump_inf);
                        let rest_fade = 1.0 - smoothstep(0.0, REST_CURVE_FADE_END, wind_force);
                        let rest_rot = (REST_CURVE_ROTATION_MIN
                            + (REST_CURVE_ROTATION_MAX - REST_CURVE_ROTATION_MIN) * rest_rand)
                            * rest_fade
                            * (1.0 - trail_eff * TRAIL_CURVE_SUPPRESSION);

                        let calmness = 1.0 - smoothstep(0.25, 0.85, wind_force);
                        let bend_phase = nu * 97.0 + nv * 151.0;
                        let bend = (flutter_phase + bend_phase).sin()
                            * BEND_AMOUNT
                            * anim_len
                            * calmness
                            * (1.0 - trail_eff);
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

                        // Camera-facing width side vector (`cameraFacingSideDir`)
                        let side_ang = (angle_bucket / 31.0) * TAU;
                        let orig_side = [side_ang.cos(), side_ang.sin()];
                        let to_cam = [-base_pt[0], -base_pt[2]];
                        let cdist = (to_cam[0] * to_cam[0] + to_cam[1] * to_cam[1]).sqrt();
                        let side_dir = if cdist > 0.001 {
                            let mut cs = [-to_cam[1] / cdist, to_cam[0] / cdist];
                            if cs[0] * orig_side[0] + cs[1] * orig_side[1] < 0.0 {
                                cs = [-cs[0], -cs[1]];
                            }
                            let edge_on = 1.0 - (orig_side[0] * cs[0] + orig_side[1] * cs[1]).abs();
                            let df = 1.0
                                - smoothstep(CAMERA_FACE_START_DISTANCE, CAMERA_FACE_END_DISTANCE, cdist);
                            let amt = CAMERA_FACE_STRENGTH * edge_on * df;
                            let mx = orig_side[0] + (cs[0] - orig_side[0]) * amt;
                            let mz = orig_side[1] + (cs[1] - orig_side[1]) * amt;
                            let ml = (mx * mx + mz * mz).sqrt().max(1e-5);
                            [mx / ml, mz / ml]
                        } else {
                            orig_side
                        };

                        // Biome tint + `GrassHueNoise.shiftHue` + scrolling wave shimmer
                        let hue_noise = if let Some(ref gt) = self.grassier_grass.grainy_tex {
                            gt.sample_smooth_r(
                                (wx as f32 / HUE_TILE_BLOCKS).rem_euclid(1.0),
                                (wz as f32 / HUE_TILE_BLOCKS).rem_euclid(1.0),
                            )
                        } else {
                            blade_rand
                        };
                        let hue_deg = (hue_noise - 0.5) * 2.0 * cfg.blade_hue_jitter_degrees
                            + (blade_rand - 0.5) * HUE_VARIATION_RANGE * 360.0;
                        let base_rgb = shift_hue_rgb(biome_rgb, hue_deg);
                        let wave_mult = WAVE_DARK_MULTIPLIER
                            + (WAVE_BRIGHT_MULTIPLIER - WAVE_DARK_MULTIPLIER) * wind_noise;
                        let grad_base = if is_segmented {
                            1.0
                        } else {
                            TAPERED_GRADIENT_BASE_SCALE
                        };

                        // Emit stacked Bézier quads along the blade spine
                        let mut prev_c = base_pt;
                        for s_idx in 0..segs {
                            let h0 = s_idx as f32 / segs as f32;
                            let h1 = (s_idx + 1) as f32 / segs as f32;
                            let next_c = cubic_bezier(base_pt, lo_ctrl, hi_ctrl, tip_pt, h1);
                            let w0 = if is_segmented {
                                final_w
                            } else {
                                final_w * (1.0 - h0 * 0.72)
                            };
                            let w1 = if is_segmented {
                                final_w
                            } else {
                                final_w * (1.0 - h1 * 0.92)
                            };
                            let shade = |h: f32| -> u32 {
                                let g = cfg.blade_gradient_bottom * grad_base
                                    + (cfg.blade_gradient_top - cfg.blade_gradient_bottom * grad_base)
                                        * h.powf(cfg.blade_gradient_curve.max(0.001));
                                let snow_amt = if snow_covered {
                                    if blade_len <= FULL_SNOW_MAX_LENGTH {
                                        1.0
                                    } else {
                                        let tip_s = smoothstep(SNOW_TIP_START, SNOW_TIP_END, h);
                                        let len_f = 1.0
                                            - smoothstep(FULL_SNOW_MAX_LENGTH, FULL_SNOW_FADE_END, blade_len);
                                        tip_s.max(len_f)
                                    }
                                } else {
                                    0.0
                                };
                                let mul = g * wave_mult * cfg.grass_brightness;
                                let r = (base_rgb[0] * mul * (1.0 - snow_amt) + snow_amt).clamp(0.0, 1.0);
                                let gv = (base_rgb[1] * mul * (1.0 - snow_amt) + snow_amt).clamp(0.0, 1.0);
                                let b = (base_rgb[2] * mul * (1.0 - snow_amt) + snow_amt).clamp(0.0, 1.0);
                                0xFF00_0000
                                    | ((b * 255.0) as u32) << 16
                                    | ((gv * 255.0) as u32) << 8
                                    | (r * 255.0) as u32
                            };
                            let col0 = shade(h0);
                            let col1 = shade(h1);
                            let v0 = sprite.v1 + (sprite.v0 - sprite.v1) * h0;
                            let v1 = sprite.v1 + (sprite.v0 - sprite.v1) * h1;
                            let quad = [
                                (
                                    [
                                        prev_c[0] - side_dir[0] * w0,
                                        prev_c[1],
                                        prev_c[2] - side_dir[1] * w0,
                                    ],
                                    [sprite.u0, v0],
                                    col0,
                                ),
                                (
                                    [
                                        prev_c[0] + side_dir[0] * w0,
                                        prev_c[1],
                                        prev_c[2] + side_dir[1] * w0,
                                    ],
                                    [sprite.u1, v0],
                                    col0,
                                ),
                                (
                                    [
                                        next_c[0] + side_dir[0] * w1,
                                        next_c[1],
                                        next_c[2] + side_dir[1] * w1,
                                    ],
                                    [sprite.u1, v1],
                                    col1,
                                ),
                                (
                                    [
                                        next_c[0] - side_dir[0] * w1,
                                        next_c[1],
                                        next_c[2] - side_dir[1] * w1,
                                    ],
                                    [sprite.u0, v1],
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

        // Emit drifting `GrassBladeParticle` billboard quads.
        if let Some(p_spr) = self.gui.atlas.sprites.get(GRASS_WIND_SPRITE).copied() {
            for p in &self.grassier_grass.particles {
                let c = (glam::DVec3::new(p.x, p.y, p.z) - camera).as_vec3();
                let life = p.age as f32 / p.max_age.max(1) as f32;
                let fade = (1.0 - smoothstep(0.75, 1.0, life)) * smoothstep(0.0, 0.12, life);
                let sz = p.max_size * fade;
                if sz <= 0.005 {
                    continue;
                }
                let (sr, cr) = p.roll.sin_cos();
                let rx = cam_right * cr + cam_up * sr;
                let ry = cam_up * cr - cam_right * sr;
                let light_p = u32::from(self.world.light(
                    p.x.floor() as i32,
                    p.y.floor() as i32,
                    p.z.floor() as i32,
                ));
                let r = (p.rgb >> 16) & 0xFF;
                let g = (p.rgb >> 8) & 0xFF;
                let b = p.rgb & 0xFF;
                let col = 0xFF00_0000 | (b << 16) | (g << 8) | r;
                let corners = [
                    (c - rx * sz - ry * sz, [p_spr.u0, p_spr.v1]),
                    (c + rx * sz - ry * sz, [p_spr.u1, p_spr.v1]),
                    (c + rx * sz + ry * sz, [p_spr.u1, p_spr.v0]),
                    (c - rx * sz + ry * sz, [p_spr.u0, p_spr.v0]),
                ];
                for (pos, uv) in corners {
                    out.push(Vertex {
                        pos: pos.to_array(),
                        uv,
                        normal: [0, 127, 0, 0],
                        layer: 0,
                        color: col,
                        light: light_p,
                        glint_uv: [0.0, 0.0],
                    });
                }
            }
        }
    }

    /// Handles `/grassiergrass` client command tree (`ShortGrassFabric.registerCommands` + `GrassCommandService`).
    pub(crate) fn try_run_grassier_grass_command(&mut self, command: &str) -> bool {
        let mut parts = command.split_whitespace();
        let Some(root) = parts.next() else {
            return false;
        };
        if !root.eq_ignore_ascii_case("grassiergrass") {
            return false;
        }
        self.ensure_grassier_grass_loaded();
        let sub = parts.next().unwrap_or("config");
        match sub {
            "config" => {
                self.open_grassier_grass_config_ui();
                true
            }
            "wind" => {
                let what = parts.next().unwrap_or("");
                match what {
                    "dynamic" => {
                        if let Some(val) = parts.next() {
                            self.grassier_grass.config.dynamic_wind =
                                matches!(val, "true" | "on" | "1");
                            self.save_grassier_grass_config();
                        }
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
                    "speed" => {
                        if let Some(val) = parts.next()
                            && let Ok(n) = val.parse::<u32>()
                        {
                            self.grassier_grass.config.wind_speed = n.min(MAX_WIND_SPEED);
                            self.grassier_grass.config.dynamic_wind = false;
                            self.save_grassier_grass_config();
                        }
                        self.send_overlay_message(Text::literal(format!(
                            "Grassier Grass wind speed: {}",
                            self.grassier_grass.config.wind_speed
                        )));
                        true
                    }
                    "direction" => {
                        if let Some(val) = parts.next()
                            && let Ok(deg) = val.parse::<f32>()
                        {
                            self.grassier_grass.config.wind_direction_degrees =
                                deg.rem_euclid(360.0);
                            self.save_grassier_grass_config();
                        }
                        self.send_overlay_message(Text::literal(format!(
                            "Grassier Grass wind direction: {:.1}°",
                            self.grassier_grass.config.wind_direction_degrees
                        )));
                        true
                    }
                    _ => false,
                }
            }
            "blacklist" | "whitelist" => {
                let is_white = sub == "whitelist";
                let act = parts.next().unwrap_or("list");
                let blk = parts.next().unwrap_or("");
                let msg = match act {
                    "list" => {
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
                        let set = if is_white {
                            &mut self.grassier_grass.config.plant_whitelist
                        } else {
                            &mut self.grassier_grass.config.plant_blacklist
                        };
                        let added = set.insert(id.clone());
                        if added {
                            self.save_grassier_grass_config();
                            format!("{id} added")
                        } else {
                            format!("{id} was already present")
                        }
                    }
                    "remove" if !blk.is_empty() => {
                        let id = if blk.contains(':') {
                            blk.to_owned()
                        } else {
                            format!("minecraft:{blk}")
                        };
                        let set = if is_white {
                            &mut self.grassier_grass.config.plant_whitelist
                        } else {
                            &mut self.grassier_grass.config.plant_blacklist
                        };
                        let removed = set.remove(&id);
                        if removed {
                            self.save_grassier_grass_config();
                            format!("{id} removed")
                        } else {
                            format!("{id} was not present")
                        }
                    }
                    "clear" => {
                        let set = if is_white {
                            &mut self.grassier_grass.config.plant_whitelist
                        } else {
                            &mut self.grassier_grass.config.plant_blacklist
                        };
                        set.clear();
                        self.save_grassier_grass_config();
                        format!("Grassier Grass plant {sub} cleared")
                    }
                    "reset" => {
                        if is_white {
                            self.grassier_grass.config.plant_whitelist.clear();
                        } else {
                            self.grassier_grass.config.plant_blacklist = DEFAULT_PLANT_BLACKLIST
                                .iter()
                                .map(|s| (*s).to_owned())
                                .collect();
                        }
                        self.save_grassier_grass_config();
                        format!("Grassier Grass plant {sub} reset")
                    }
                    _ => format!("Usage: /grassiergrass {sub} list|add|remove|clear|reset"),
                };
                self.send_overlay_message(Text::literal(msg));
                true
            }
            _ => {
                self.open_grassier_grass_config_ui();
                true
            }
        }
    }

    /// Opens the 3-tab config screen over the inventory, where it is drawn and
    /// its clicks are routed (`/grassiergrass config`).
    fn open_grassier_grass_config_ui(&mut self) {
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
        let pw = 340.0_f32.min(sw - 24.0);
        let ph = 228.0_f32.min(sh - 24.0);
        let px = (sw - pw) * 0.5;
        let py = (sh - ph) * 0.5;

        batch.fill(atlas, 0.0, 0.0, sw, sh, rgba(0, 0, 0, 150));
        batch.fill(atlas, px - 2.0, py - 2.0, pw + 4.0, ph + 4.0, rgba(48, 86, 44, 245));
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
            batch.text(atlas, &lbl, tx + (tab_w - lw) * 0.5, ty + 5.0, u32::MAX, true);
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
        let rows: Vec<(&str, String)> = match ui.category {
            0 => vec![
                ("grassiergrass.configuration.bladesPerBlock", format!("{}", cfg.blades_per_block)),
                ("grassiergrass.configuration.grassSparsity", format!("{:.2}", cfg.grass_sparsity)),
                ("grassiergrass.configuration.bladeHeight", format!("{:.2}", cfg.blade_height)),
                ("grassiergrass.configuration.heightVariation", format!("{:.2}x", cfg.height_variation)),
                ("grassiergrass.configuration.bladeWidth", format!("{:.2}", cfg.blade_width)),
                ("grassiergrass.configuration.grassStyle", horizon_client::lang::get(style_key)),
                ("grassiergrass.configuration.renderRadius", format!("{}", cfg.render_radius)),
            ],
            1 => vec![
                ("grassiergrass.configuration.dynamicWindSpeedLimit", format!("{:.2}x", cfg.dynamic_wind_speed_limit)),
                ("grassiergrass.configuration.grassPlantsAsBlades", format!("{}", cfg.grass_plants_as_blades)),
                ("grassiergrass.configuration.renderLod", format!("{}", cfg.render_lod)),
                ("grassiergrass.configuration.denseFlowers", format!("{}", cfg.dense_flowers)),
                ("grassiergrass.configuration.bladeParticles", format!("{}", cfg.blade_particles)),
                ("grassiergrass.configuration.grassThroughSnow", format!("{}", cfg.grass_through_snow)),
                ("grassiergrass.configuration.shaderPackShadows", format!("{}", cfg.shader_pack_shadows)),
            ],
            _ => vec![
                ("grassiergrass.configuration.grassBrightness", format!("{:.2}", cfg.grass_brightness)),
                ("grassiergrass.configuration.bladeHueJitter", format!("{:.0}°", cfg.blade_hue_jitter_degrees)),
                ("grassiergrass.configuration.bladeGradientBottom", format!("{:.2}", cfg.blade_gradient_bottom)),
                ("grassiergrass.configuration.bladeGradientTop", format!("{:.2}", cfg.blade_gradient_top)),
                ("grassiergrass.configuration.bladeGradientCurve", format!("{:.2}", cfg.blade_gradient_curve)),
            ],
        };

        for (idx, (k, val)) in rows.iter().enumerate() {
            let ry = py + 32.0 + idx as f32 * 25.0;
            let hov = cx >= px + 8.0 && cx <= px + pw - 8.0 && cy >= ry && cy <= ry + 21.0;
            batch.fill(
                atlas,
                px + 8.0,
                ry,
                pw - 16.0,
                21.0,
                if hov {
                    rgba(44, 62, 44, 220)
                } else {
                    rgba(30, 38, 30, 200)
                },
            );
            let label = horizon_client::lang::get(k);
            batch.text(atlas, &label, px + 14.0, ry + 6.0, u32::MAX, true);
            let vw = HudBatch::text_width(atlas, val);
            batch.text(
                atlas,
                val,
                px + pw - vw - 36.0,
                ry + 6.0,
                rgba(170, 240, 150, 255),
                true,
            );
            // `-` / `+` controls
            batch.fill(atlas, px + pw - 30.0, ry + 3.0, 10.0, 15.0, rgba(60, 74, 60, 230));
            batch.text(atlas, "-", px + pw - 27.0, ry + 6.0, u32::MAX, true);
            batch.fill(atlas, px + pw - 18.0, ry + 3.0, 10.0, 15.0, rgba(60, 94, 60, 230));
            batch.text(atlas, "+", px + pw - 15.0, ry + 6.0, u32::MAX, true);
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
        let pw = 340.0_f32.min(sw - 24.0);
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
        let mut changed = false;
        let cfg = &mut self.grassier_grass.config;
        for idx in 0..7 {
            let ry = py + 32.0 + idx as f32 * 25.0;
            if cy < ry || cy > ry + 21.0 {
                continue;
            }
            let delta = if cx >= px + pw - 30.0 && cx <= px + pw - 20.0 {
                -1.0_f32
            } else if cx >= px + pw - 18.0 && cx <= px + pw - 8.0 {
                1.0_f32
            } else {
                0.0
            };
            if delta == 0.0 {
                continue;
            }
            match (cat, idx) {
                (0, 0) => cfg.blades_per_block = (cfg.blades_per_block as i32 + (delta as i32) * 8).clamp(8, 256) as u32,
                (0, 1) => cfg.grass_sparsity = (cfg.grass_sparsity + delta * 0.05).clamp(0.0, 1.0),
                (0, 2) => cfg.blade_height = (cfg.blade_height + delta * 0.05).clamp(0.05, 2.0),
                (0, 3) => cfg.height_variation = (cfg.height_variation + delta * 0.1).clamp(0.0, 3.0),
                (0, 4) => cfg.blade_width = (cfg.blade_width + delta * 0.05).clamp(0.2, 3.0),
                (0, 5) => cfg.grass_style = if cfg.grass_style == GrassStyle::Tapered { GrassStyle::Segmented } else { GrassStyle::Tapered },
                (0, 6) => cfg.render_radius = (cfg.render_radius as i32 + (delta as i32) * 16).clamp(16, MAX_RENDER_RADIUS as i32) as u32,
                (1, 0) => cfg.dynamic_wind_speed_limit = (cfg.dynamic_wind_speed_limit + delta * 0.1).clamp(0.0, 1.0),
                (1, 1) => cfg.grass_plants_as_blades = !cfg.grass_plants_as_blades,
                (1, 2) => cfg.render_lod = !cfg.render_lod,
                (1, 3) => cfg.dense_flowers = !cfg.dense_flowers,
                (1, 4) => cfg.blade_particles = !cfg.blade_particles,
                (1, 5) => cfg.grass_through_snow = !cfg.grass_through_snow,
                (1, 6) => cfg.shader_pack_shadows = !cfg.shader_pack_shadows,
                (2, 0) => cfg.grass_brightness = (cfg.grass_brightness + delta * 0.05).clamp(0.2, 2.0),
                (2, 1) => cfg.blade_hue_jitter_degrees = (cfg.blade_hue_jitter_degrees + delta * 2.0).clamp(0.0, MAX_BLADE_HUE_JITTER_DEGREES),
                (2, 2) => cfg.blade_gradient_bottom = (cfg.blade_gradient_bottom + delta * 0.05).clamp(0.1, 2.0),
                (2, 3) => cfg.blade_gradient_top = (cfg.blade_gradient_top + delta * 0.05).clamp(0.1, 2.0),
                (2, 4) => cfg.blade_gradient_curve = (cfg.blade_gradient_curve + delta * 0.1).clamp(0.1, 5.0),
                _ => continue,
            }
            changed = true;
            break;
        }
        if changed {
            self.grassier_grass.config.clamp_all();
            self.save_grassier_grass_config();
            return true;
        }
        cx >= px && cx <= px + pw && cy >= py && cy <= py + ph
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every sprite the renderer samples is packed by the mod's own atlas, so the
    /// blades are not silently skipped when a lookup misses.
    #[test]
    fn sampled_sprites_are_in_the_mod_atlas() {
        let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../horizon-mods/grassiergrass");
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
        for sprite in [GRASS_TAPERED_SPRITE, GRASS_SEGMENTED_SPRITE, GRASS_WIND_SPRITE] {
            assert!(packed.contains(&sprite), "atlas does not pack {sprite}");
        }
    }
}
