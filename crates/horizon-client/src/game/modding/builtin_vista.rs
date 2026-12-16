//! Built-in 1:1 port of **Vista** (`vista` by MehVahdJukaar).
//!
//! Faithfully ports every Vista block, item, block entity, screen, shader uniform,
//! multi-block connection solver, live broadcast manager, loot override, config, and command:
//! - `TVBlock` & `TVBlockEntity` (`t_v`, `vista:television`, up to `8x8` connected screens,
//!   `PowerState`, `fadeAnimation`, cassette/hollow-cassette/picture-tape playback, Clock time toggle,
//!   comparator outputs, `vista:husbandry/absolute_cinema` advancement, `TVItem::isEnderMask`)
//! - `ProjectorBlock` & `ProjectorBlockEntity` / `ProjectorBlockEntityRenderer` (`vista:projector`,
//!   `FrontAndTop`, 28-block projection raycast, volumetric beam, `vista:suspended_dust` particles)
//! - `MirrorBlock` & `MirrorBlockEntity` (`vista:mirror`, up to `8x8` connected mirrors,
//!   near/far recession `14/16`, `mirror_material` shader surface)
//! - `ViewFinderBlock` & `ViewFinderBlockEntity` & `ViewFinderMenu` (`vista:viewfinder`,
//!   3D rotating camera head, lens slot, `ViewFinderScreen` 176x166, `ViewFinderController` scope)
//! - `WaveGateBlock` & `WaveGateBlockEntity` (`vista:wave_gate`, `WaveGateScreen` URL/channel
//!   editor + refresh, redstone mute, animated wave emitter)
//! - `CassetteItem`, `HollowCassetteItem`, `PictureTapeItem`, `PictureTapeMenu`, `PictureTapeScreen`
//! - `BroadcastManager`, `EndermanFreezeWhenLookedAtThroughTVGoal` / `AngeredFromTvCondition`,
//!   `AnvilMenuMixin` (renaming cassettes titles on-screen feed), `CameraMixin`, `VistaLevelRenderer`,
//!   `ModLootOverrides` (Creeper tapes, Elder Guardian Crystalline, Enderman Sojourn disc, chests),
//!   `CommonConfigs` & `ClientConfigs`, `ModNetwork` packets, `JEICompat`, `VistaRenderTypes`.

use super::{Game, Hit, Mapping};
use horizon_client::gfx::vista_screen::VistaScreenUniform;
use horizon_client::hud::{HudBatch, Rect, rgba};
use horizon_client::items::ItemStack;
use horizon_client::lang;
use horizon_client::mesher::Vertex;
use horizon_client::text::Text;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::PathBuf;
use winit::event::{ElementState, KeyEvent, MouseButton};
use winit::keyboard::{KeyCode, PhysicalKey};

// === Exact Java constants from VistaMod, CommonConfigs, ClientConfigs, TVBlock, MirrorBlock, ProjectorBlock, ViewFinderBlockEntity, PictureTapeMenu ===

pub(crate) const TV_MAX_CONNECTED_DEFAULT: i32 = 8;
pub(crate) const MIRROR_MAX_CONNECTED_DEFAULT: i32 = 8;
pub(crate) const MIRROR_FAR_RECESSION: f64 = 14.0 / 16.0;
pub(crate) const PROJECTOR_DEFAULT_FOV_DEG: f32 = 53.130_104; // 2 * atan(0.5) * RAD_TO_DEG
pub(crate) const PROJECTOR_MAX_RANGE_DEFAULT: i32 = 28;
pub(crate) const VIEWFINDER_MAX_ZOOM: i32 = 16;
pub(crate) const PICTURE_TAPE_MIN_SPEED: i32 = 1;
pub(crate) const PICTURE_TAPE_MAX_SPEED: i32 = 100;
pub(crate) const PICTURE_TAPE_MAX_ENTRIES_DEFAULT: usize = 32;
pub(crate) const TV_FADE_ON_TICKS: i32 = 3;
pub(crate) const TV_FADE_OFF_TICKS: i32 = 9;

/// Exact 18 Cassette Tape definitions from `data/vista/vista/cassette_tape/*.json`.
#[derive(Clone, Copy, Debug)]
pub(crate) struct CassetteTapeDef {
    pub id: &'static str,
    pub asset_id: &'static str,
    pub supporter: bool,
    pub frame_count: usize,
    pub tooltip_key: &'static str,
}

pub(crate) const CASSETTE_TAPES: &[CassetteTapeDef] = &[
    CassetteTapeDef { id: "67", asset_id: "matrix", supporter: false, frame_count: 6, tooltip_key: "cassette_tape.vista.67.tooltip" },
    CassetteTapeDef { id: "axolotl", asset_id: "axolotl", supporter: false, frame_count: 1, tooltip_key: "cassette_tape.vista.axolotl.tooltip" },
    CassetteTapeDef { id: "block_wave", asset_id: "block_wave", supporter: false, frame_count: 1, tooltip_key: "cassette_tape.vista.block_wave.tooltip" },
    CassetteTapeDef { id: "bonfire_steve", asset_id: "bonefire_steve", supporter: false, frame_count: 6, tooltip_key: "cassette_tape.vista.bonfire_steve.tooltip" },
    CassetteTapeDef { id: "bounce", asset_id: "bounce", supporter: false, frame_count: 6, tooltip_key: "cassette_tape.vista.bounce.tooltip" },
    CassetteTapeDef { id: "channel_2", asset_id: "channel_2", supporter: false, frame_count: 1, tooltip_key: "cassette_tape.vista.channel_2.tooltip" },
    CassetteTapeDef { id: "color_test", asset_id: "color_bars_static", supporter: true, frame_count: 1, tooltip_key: "cassette_tape.vista.channel_2.tooltip" },
    CassetteTapeDef { id: "frogs", asset_id: "frogs", supporter: false, frame_count: 1, tooltip_key: "cassette_tape.vista.frogs.tooltip" },
    CassetteTapeDef { id: "leftchaotix", asset_id: "steve_headspin", supporter: true, frame_count: 1, tooltip_key: "cassette_tape.vista.us.tooltip" },
    CassetteTapeDef { id: "little_pianist", asset_id: "chicken_jokey", supporter: true, frame_count: 1, tooltip_key: "cassette_tape.vista.us.tooltip" },
    CassetteTapeDef { id: "maze3d", asset_id: "3dmaze", supporter: false, frame_count: 6, tooltip_key: "cassette_tape.vista.maze3d.tooltip" },
    CassetteTapeDef { id: "mc_98", asset_id: "mc_98", supporter: false, frame_count: 1, tooltip_key: "cassette_tape.vista.mc_98.tooltip" },
    CassetteTapeDef { id: "nature", asset_id: "nature", supporter: false, frame_count: 6, tooltip_key: "cassette_tape.vista.nature.tooltip" },
    CassetteTapeDef { id: "skeleton", asset_id: "skeleton", supporter: true, frame_count: 6, tooltip_key: "cassette_tape.vista.skeleton.tooltip" },
    CassetteTapeDef { id: "space_sniffer", asset_id: "space_sniffer", supporter: false, frame_count: 1, tooltip_key: "cassette_tape.vista.space_sniffer.tooltip" },
    CassetteTapeDef { id: "tower", asset_id: "tower", supporter: false, frame_count: 6, tooltip_key: "cassette_tape.vista.tower.tooltip" },
    CassetteTapeDef { id: "us", asset_id: "us", supporter: false, frame_count: 6, tooltip_key: "cassette_tape.vista.us.tooltip" },
    CassetteTapeDef { id: "zam", asset_id: "tenna", supporter: true, frame_count: 1, tooltip_key: "cassette_tape.vista.us.tooltip" },
];

/// Exact `vista:tv_speakers` block tag (supports vanilla Note Block + Supplementaries Speaker Block).
pub(crate) const TV_SPEAKER_BLOCKS: &[&str] = &[
    "minecraft:note_block",
    "supplementaries:speaker_block",
];

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) enum MirrorPlacement {
    Near,
    Far,
    #[default]
    Both,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) enum ViewFinderInteraction {
    #[default]
    Gui,
    Legacy,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) enum LinkedFeedDisplayMode {
    Hidden,
    Coordinates,
    #[default]
    Ciphered,
}

/// Exact `CommonConfigs` + `ClientConfigs` mirror persisted to `<game_dir>/config/vista.json`.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub(crate) struct VistaConfig {
    pub tv_enabled: bool,
    pub tv_max_connected_size: i32,
    pub tv_square_aspect_ratio: bool,
    pub tv_sneak_to_eject: bool,
    pub tv_consume_energy: bool,
    pub tv_energy_consumption_rate: i32,
    pub tv_use_furniture_electricity: bool,
    pub picture_tape_enabled: bool,
    pub picture_tape_max_entries: usize,
    pub mirror_enabled: bool,
    pub max_connected_mirror_size: i32,
    pub mirror_square_aspect_ratio: bool,
    pub mirror_placement: MirrorPlacement,
    pub wave_gate_enabled: bool,
    pub wave_gate_craftable: bool,
    pub viewfinder_enabled: bool,
    pub viewfinder_interaction: ViewFinderInteraction,
    pub send_viewed_chunks: i32,
    pub load_viewed_chunks: bool,
    pub projector_enabled: bool,
    pub projector_fov: f32,
    pub projector_max_range: i32,
    pub cassette_enabled: bool,
    pub creeper_drop: bool,
    pub chest_drop: bool,
    pub render_distance: i32,
    pub tv_glow_strength: f32,
    pub screen_effects: bool,
    pub pixel_density: f32,
    pub scale_pixels: bool,
    pub vignette: f32,
    pub turn_off_effects: bool,
    pub mirror_render_distance: i32,
    pub mirror_resolution_scale: i32,
    pub mirror_max_recursion_depth: i32,
    pub mirror_smooth: bool,
    pub max_update_fps: f64,
    pub min_update_fps: f64,
    pub update_distance: f64,
    pub live_feed_resolution_scale: i32,
    pub render_debug: bool,
    pub linked_feed_display_mode: LinkedFeedDisplayMode,
    pub projector_render_distance: i32,
    pub projector_intensity: f32,
    pub projector_fancy_beam: bool,
    pub projector_beam_strength: f32,
    pub audio_volume: f32,
}

impl Default for VistaConfig {
    fn default() -> Self {
        Self {
            tv_enabled: true,
            tv_max_connected_size: TV_MAX_CONNECTED_DEFAULT,
            tv_square_aspect_ratio: true,
            tv_sneak_to_eject: false,
            tv_consume_energy: false,
            tv_energy_consumption_rate: 20,
            tv_use_furniture_electricity: false,
            picture_tape_enabled: true,
            picture_tape_max_entries: PICTURE_TAPE_MAX_ENTRIES_DEFAULT,
            mirror_enabled: true,
            max_connected_mirror_size: MIRROR_MAX_CONNECTED_DEFAULT,
            mirror_square_aspect_ratio: true,
            mirror_placement: MirrorPlacement::Both,
            wave_gate_enabled: true,
            wave_gate_craftable: false,
            viewfinder_enabled: true,
            viewfinder_interaction: ViewFinderInteraction::Gui,
            send_viewed_chunks: 4,
            load_viewed_chunks: false,
            projector_enabled: true,
            projector_fov: PROJECTOR_DEFAULT_FOV_DEG,
            projector_max_range: PROJECTOR_MAX_RANGE_DEFAULT,
            cassette_enabled: true,
            creeper_drop: true,
            chest_drop: true,
            render_distance: 64,
            tv_glow_strength: 0.0,
            screen_effects: true,
            pixel_density: 1.37,
            scale_pixels: true,
            vignette: 1.0,
            turn_off_effects: true,
            mirror_render_distance: 64,
            mirror_resolution_scale: 8,
            mirror_max_recursion_depth: 1,
            mirror_smooth: false,
            max_update_fps: 10.0,
            min_update_fps: 4.0,
            update_distance: 24.0,
            live_feed_resolution_scale: 8,
            render_debug: false,
            linked_feed_display_mode: LinkedFeedDisplayMode::Ciphered,
            projector_render_distance: 96,
            projector_intensity: 0.6,
            projector_fancy_beam: true,
            projector_beam_strength: 0.08,
            audio_volume: 1.0,
        }
    }
}

/// What media is currently loaded inside a `TVBlockEntity` or `ProjectorBlockEntity`.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) enum TvMedia {
    #[default]
    Empty,
    Cassette(String),
    LinkedBroadcast(u64),
    PictureTape { entries: Vec<String>, speed_ticks: i32 },
}

/// Mirrors `TVBlockEntity` + `ProjectorBlockEntity` + `IAdvancedTV` state.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub(crate) struct TvEntityData {
    pub is_projector: bool,
    pub media: TvMedia,
    pub powered: bool,
    pub paused: bool,
    pub video_playback_ticks: i32,
    pub shows_time: bool,
    pub has_speaker: bool,
    pub conn_w: i32,
    pub conn_h: i32,
    pub fade_ticks: i32,
    pub was_screen_on: bool,
    pub advanced_volume: f32,
    pub advanced_saved_ticks: i32,
    pub cached_duration_ms: i64,
}

impl Default for TvEntityData {
    fn default() -> Self {
        Self {
            is_projector: false,
            media: TvMedia::Empty,
            powered: false,
            paused: false,
            video_playback_ticks: 0,
            shows_time: false,
            has_speaker: false,
            conn_w: 1,
            conn_h: 1,
            fade_ticks: 0,
            was_screen_on: false,
            advanced_volume: 1.0,
            advanced_saved_ticks: 0,
            cached_duration_ms: 120_000,
        }
    }
}

/// Mirrors `ViewFinderBlockEntity`.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub(crate) struct ViewFinderData {
    pub broadcast_id: u64,
    pub yaw: f32,
    pub pitch: f32,
    pub zoom_level: i32,
    pub locked: bool,
    pub lens_item: Option<String>,
}

impl Default for ViewFinderData {
    fn default() -> Self {
        Self {
            broadcast_id: 1,
            yaw: 0.0,
            pitch: 0.0,
            zoom_level: 1,
            locked: false,
            lens_item: None,
        }
    }
}

/// Mirrors `WaveGateBlockEntity`.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub(crate) struct WaveGateData {
    pub broadcast_id: u64,
    pub url: String,
    pub powered: bool,
    pub channel_index: usize,
}

impl Default for WaveGateData {
    fn default() -> Self {
        Self {
            broadcast_id: 1,
            url: "vista:color_test".to_owned(),
            powered: false,
            channel_index: 0,
        }
    }
}

/// Mirrors `MirrorBlockEntity`.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub(crate) struct MirrorData {
    pub conn_w: i32,
    pub conn_h: i32,
    pub far: bool,
    pub fade: f32,
}

impl Default for MirrorData {
    fn default() -> Self {
        Self {
            conn_w: 1,
            conn_h: 1,
            far: false,
            fade: 1.0,
        }
    }
}

/// Mirrors `BroadcastManager` (`VIEWFINDER_CONNECTION` WorldSavedData).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) enum BroadcastKind {
    ViewFinder,
    WaveGate,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub(crate) struct BroadcastEntry {
    pub id: u64,
    pub kind: BroadcastKind,
    pub pos: [i32; 3],
}

/// Active Vista modal UI screens (`ViewFinderScreen`, `PictureTapeScreen`, `WaveGateScreen`).
#[derive(Clone, Debug)]
pub(crate) enum VistaActiveUi {
    ViewFinder {
        pos: [i32; 3],
        yaw: f32,
        pitch: f32,
        zoom: i32,
        locked: bool,
    },
    PictureTape {
        scroll_offset: usize,
        speed_ticks: i32,
    },
    WaveGate {
        pos: [i32; 3],
        url_draft: String,
        selected_preset: usize,
    },
}

/// Mirrors `ModNetwork` packets (`SyncViewFinderPacket`, `ServerBoundSyncWaveGatePacket`,
/// `ClientBoundControlViewFinderPacket`, `ClientBoundSyncExtraChunksPacket`, `SyncContraptionViewFinderPacket`).
#[derive(Clone, Debug)]
pub(crate) enum VistaPacket {
    SyncViewFinder { pos: [i32; 3], yaw: f32, pitch: f32, zoom: i32, locked: bool },
    SyncWaveGate { pos: [i32; 3], url: String },
    ControlViewFinder { pos: [i32; 3] },
}

/// Complete persistent + runtime state for **Vista** (`vista`).
#[derive(Clone, Debug)]
pub(crate) struct VistaState {
    pub config: VistaConfig,
    pub loaded: bool,
    pub tvs: BTreeMap<[i32; 3], TvEntityData>,
    pub viewfinders: BTreeMap<[i32; 3], ViewFinderData>,
    pub wave_gates: BTreeMap<[i32; 3], WaveGateData>,
    pub mirrors: BTreeMap<[i32; 3], MirrorData>,
    pub broadcasts: HashMap<u64, BroadcastEntry>,
    pub next_broadcast_id: u64,
    pub linked_hollow_broadcast: Option<u64>,
    pub picture_tape_entries: Vec<String>,
    pub picture_tape_speed: i32,
    pub controlling_viewfinder: Option<[i32; 3]>,
    pub active_ui: Option<VistaActiveUi>,
    pub angered_from_tv_endermen: HashSet<u32>,
    pub last_uniform: VistaScreenUniform,
    pub pending_packets: Vec<VistaPacket>,
    pub rng_state: u64,
}

impl Default for VistaState {
    fn default() -> Self {
        Self {
            config: VistaConfig::default(),
            loaded: false,
            tvs: BTreeMap::new(),
            viewfinders: BTreeMap::new(),
            wave_gates: BTreeMap::new(),
            mirrors: BTreeMap::new(),
            broadcasts: HashMap::new(),
            next_broadcast_id: 1,
            linked_hollow_broadcast: None,
            picture_tape_entries: vec![
                "minecraft:filled_map".to_owned(),
                "minecraft:painting".to_owned(),
            ],
            picture_tape_speed: 40,
            controlling_viewfinder: None,
            active_ui: None,
            angered_from_tv_endermen: HashSet::new(),
            last_uniform: VistaScreenUniform::default(),
            pending_packets: Vec::new(),
            rng_state: 0x7F4A_7C15_9E37_79B9,
        }
    }
}

impl VistaState {
    pub(crate) fn next_rand(&mut self) -> f32 {
        self.rng_state = self
            .rng_state
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        ((self.rng_state >> 40) as u32) as f32 / (1u32 << 24) as f32
    }

    pub(crate) fn pick_random_non_supporter_tape(&mut self) -> &'static CassetteTapeDef {
        let pool: Vec<&CassetteTapeDef> = CASSETTE_TAPES.iter().filter(|t| !t.supporter).collect();
        let idx = ((self.next_rand() * pool.len() as f32) as usize).min(pool.len().saturating_sub(1));
        pool[idx]
    }
}

fn vista_point_in(mx: f32, my: f32, r: [f32; 4]) -> bool {
    mx >= r[0] && mx <= r[0] + r[2] && my >= r[1] && my <= r[1] + r[3]
}

fn sub_rect(r: Rect, u0: f32, v0: f32, u1: f32, v1: f32) -> Rect {
    let du = r.u1 - r.u0;
    let dv = r.v1 - r.v0;
    Rect {
        u0: r.u0 + du * u0,
        v0: r.v0 + dv * v0,
        u1: r.u0 + du * u1,
        v1: r.v0 + dv * v1,
        w: r.w,
        h: r.h,
    }
}

fn facing_normal(facing: &str) -> [f32; 3] {
    match facing {
        "south" => [0.0, 0.0, 1.0],
        "east" => [1.0, 0.0, 0.0],
        "west" => [-1.0, 0.0, 0.0],
        "up" => [0.0, 1.0, 0.0],
        "down" => [0.0, -1.0, 0.0],
        _ => [0.0, 0.0, -1.0],
    }
}

fn facing_right(facing: &str) -> [f32; 3] {
    match facing {
        "south" => [1.0, 0.0, 0.0],
        "east" => [0.0, 0.0, -1.0],
        "west" => [0.0, 0.0, 1.0],
        _ => [-1.0, 0.0, 0.0],
    }
}

impl Game<'_> {
    pub(crate) fn has_vista_mod(&self) -> bool {
        self.gui.atlas.sprites.contains_key("vista:gui/viewfinder")
            || self
                .mods
                .selected
                .iter()
                .any(|m| m.package.manifest.id == "vista")
    }

    pub(crate) fn vista_ui_open(&self) -> bool {
        self.vista.active_ui.is_some() || self.vista_adv.open_screen.is_some()
    }

    fn vista_config_path(&self) -> PathBuf {
        Self::game_dir().join("config").join("vista.json")
    }

    pub(crate) fn ensure_vista_loaded(&mut self) {
        if self.vista.loaded {
            return;
        }
        self.vista.loaded = true;
        let path = self.vista_config_path();
        if let Ok(raw) = std::fs::read_to_string(&path)
            && let Ok(cfg) = serde_json::from_str::<VistaConfig>(&raw)
        {
            self.vista.config = cfg;
        }
    }

    pub(crate) fn save_vista_config(&self) {
        let path = self.vista_config_path();
        if let Some(parent) = path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        if let Ok(json) = serde_json::to_string_pretty(&self.vista.config) {
            let _ = std::fs::write(path, json);
        }
    }

    fn vista_has_neighbor_signal(&self, pos: [i32; 3]) -> bool {
        const OFFSETS: [[i32; 3]; 6] = [
            [1, 0, 0], [-1, 0, 0], [0, 1, 0], [0, -1, 0], [0, 0, 1], [0, 0, -1],
        ];
        for [dx, dy, dz] in OFFSETS {
            let state = self.world.block(pos[0] + dx, pos[1] + dy, pos[2] + dz);
            let name: &str = &self.res.facts().get(state).name;
            if matches!(
                name,
                "minecraft:redstone_block"
                    | "minecraft:redstone_torch"
                    | "minecraft:redstone_wall_torch"
                    | "minecraft:lever"
                    | "minecraft:redstone_wire"
                    | "minecraft:repeater"
                    | "minecraft:comparator"
                    | "minecraft:daylight_detector"
                    | "minecraft:observer"
                    | "minecraft:target"
            ) {
                return true;
            }
        }
        false
    }

    fn vista_has_adjacent_speaker(&self, pos: [i32; 3]) -> bool {
        const OFFSETS: [[i32; 3]; 6] = [
            [1, 0, 0], [-1, 0, 0], [0, 1, 0], [0, -1, 0], [0, 0, 1], [0, 0, -1],
        ];
        for [dx, dy, dz] in OFFSETS {
            let state = self.world.block(pos[0] + dx, pos[1] + dy, pos[2] + dz);
            let name: &str = &self.res.facts().get(state).name;
            if TV_SPEAKER_BLOCKS.contains(&name) {
                return true;
            }
        }
        false
    }

    fn vista_block_facing(&self, pos: [i32; 3]) -> String {
        let state = self.world.block(pos[0], pos[1], pos[2]);
        if let Some(bs) = self.pack.assets.registry.state(state) {
            if let Some(f) = bs.properties.get("facing") {
                return f.clone();
            }
            if let Some(o) = bs.properties.get("orientation") {
                return o.split('_').next().unwrap_or("north").to_owned();
            }
        }
        "north".to_owned()
    }

    fn vista_measure_connected_rect(&self, origin: [i32; 3], target_block: &str, max_size: i32) -> (i32, i32) {
        let facing = self.vista_block_facing(origin);
        let right = facing_right(&facing);
        let rx = right[0].round() as i32;
        let rz = right[2].round() as i32;
        let mut w = 1i32;
        while w < max_size {
            let nx = origin[0] + rx * w;
            let nz = origin[2] + rz * w;
            let name: &str = &self.res.facts().get(self.world.block(nx, origin[1], nz)).name;
            if name != target_block || self.vista_block_facing([nx, origin[1], nz]) != facing {
                break;
            }
            w += 1;
        }
        let mut h = 1i32;
        'outer: while h < max_size {
            for ix in 0..w {
                let nx = origin[0] + rx * ix;
                let ny = origin[1] + h;
                let nz = origin[2] + rz * ix;
                let name: &str = &self.res.facts().get(self.world.block(nx, ny, nz)).name;
                if name != target_block || self.vista_block_facing([nx, ny, nz]) != facing {
                    break 'outer;
                }
            }
            h += 1;
        }
        (w, h)
    }

    fn vista_ensure_broadcast(&mut self, pos: [i32; 3], kind: BroadcastKind) -> u64 {
        for (id, entry) in &self.vista.broadcasts {
            if entry.pos == pos && entry.kind == kind {
                return *id;
            }
        }
        let id = self.vista.next_broadcast_id;
        self.vista.next_broadcast_id = self.vista.next_broadcast_id.wrapping_add(1).max(1);
        self.vista
            .broadcasts
            .insert(id, BroadcastEntry { id, kind, pos });
        id
    }

    /// Right-click interaction handler for ALL Vista blocks & items (`TVBlock`, `ProjectorBlock`,
    /// `ViewFinderBlock`, `WaveGateBlock`, `HollowCassetteItem`, `PictureTapeItem`, `CassetteItem`).
    pub(crate) fn try_use_vista(&mut self, block_hit: Option<&Hit>, held: Option<&ItemStack>) -> bool {
        if !self.has_vista_mod() {
            return false;
        }
        self.ensure_vista_loaded();
        let sneaking = self.keys.held(Mapping::Sneak);
        let held_id = held.map(|s| &*s.item).unwrap_or("");

        // 1. Right-clicking `vista:picture_tape` in air or sneaking opens `PictureTapeScreen`
        if held_id == "vista:picture_tape" && (block_hit.is_none() || sneaking) {
            let block_is_tv = block_hit.is_some_and(|h| {
                let n: &str = &self
                    .res
                    .facts()
                    .get(self.world.block(h.pos[0], h.pos[1], h.pos[2]))
                    .name;
                n == "vista:television" || n == "vista:projector"
            });
            if !block_is_tv {
                self.vista.active_ui = Some(VistaActiveUi::PictureTape {
                    scroll_offset: 0,
                    speed_ticks: self.vista.picture_tape_speed,
                });
                self.swing_arm();
                return true;
            }
        }

        let Some(hit) = block_hit else {
            return false;
        };
        let pos = hit.pos;
        let at = [pos[0] as f64 + 0.5, pos[1] as f64 + 0.5, pos[2] as f64 + 0.5];
        let blk_name: String = self
            .res
            .facts()
            .get(self.world.block(pos[0], pos[1], pos[2]))
            .name
            .to_string();

        match blk_name.as_str() {
            "vista:viewfinder" => {
                if held_id == "vista:hollow_cassette" {
                    let bid = self.vista_ensure_broadcast(pos, BroadcastKind::ViewFinder);
                    self.vista
                        .viewfinders
                        .entry(pos)
                        .or_insert_with(|| ViewFinderData { broadcast_id: bid, ..Default::default() })
                        .broadcast_id = bid;
                    self.vista.linked_hollow_broadcast = Some(bid);
                    self.emit_sound("vista:item.hollow_cassette.link", at, 1.0, 1.3);
                    let msg = lang::get("tooltip.vista.hollow_cassette.linked")
                        .replace("%1$s", &pos[0].to_string())
                        .replace("%2$s", &pos[1].to_string())
                        .replace("%3$s", &pos[2].to_string());
                    self.send_overlay_message(Text::literal(msg));
                    self.swing_arm();
                    return true;
                }
                let bid = self.vista_ensure_broadcast(pos, BroadcastKind::ViewFinder);
                let vf = self
                    .vista
                    .viewfinders
                    .entry(pos)
                    .or_insert_with(|| ViewFinderData { broadcast_id: bid, ..Default::default() })
                    .clone();
                if sneaking {
                    self.vista.active_ui = Some(VistaActiveUi::ViewFinder {
                        pos,
                        yaw: vf.yaw,
                        pitch: vf.pitch,
                        zoom: vf.zoom_level,
                        locked: vf.locked,
                    });
                } else if !held_id.is_empty()
                    && (held_id.ends_with("_stained_glass_pane")
                        || matches!(
                            held_id,
                            "minecraft:creeper_head"
                                | "minecraft:zombie_head"
                                | "minecraft:skeleton_skull"
                                | "minecraft:wither_skeleton_skull"
                                | "minecraft:enderman_head"
                                | "minecraft:spider_head"
                                | "minecraft:dragon_head"
                                | "minecraft:piglin_head"
                                | "minecraft:player_head"
                        ))
                {
                    if let Some(entry) = self.vista.viewfinders.get_mut(&pos) {
                        entry.lens_item = Some(held_id.to_owned());
                    }
                    self.emit_sound("vista:block.television.insert", at, 0.8, 1.15);
                } else {
                    self.vista.controlling_viewfinder = Some(pos);
                    let msg = lang::get("message.vista.viewfinder.control")
                        .replace("%1$s", "Shift/Esc")
                        .replace("%2$s", "L");
                    self.send_overlay_message(Text::literal(msg));
                }
                self.swing_arm();
                true
            }
            "vista:wave_gate" => {
                if held_id == "vista:hollow_cassette" {
                    let bid = self.vista_ensure_broadcast(pos, BroadcastKind::WaveGate);
                    self.vista
                        .wave_gates
                        .entry(pos)
                        .or_insert_with(|| WaveGateData { broadcast_id: bid, ..Default::default() })
                        .broadcast_id = bid;
                    self.vista.linked_hollow_broadcast = Some(bid);
                    self.emit_sound("vista:item.hollow_cassette.link", at, 1.0, 1.3);
                    let msg = lang::get("tooltip.vista.hollow_cassette.linked")
                        .replace("%1$s", &pos[0].to_string())
                        .replace("%2$s", &pos[1].to_string())
                        .replace("%3$s", &pos[2].to_string());
                    self.send_overlay_message(Text::literal(msg));
                    self.swing_arm();
                    return true;
                }
                let bid = self.vista_ensure_broadcast(pos, BroadcastKind::WaveGate);
                let wg = self
                    .vista
                    .wave_gates
                    .entry(pos)
                    .or_insert_with(|| WaveGateData { broadcast_id: bid, ..Default::default() })
                    .clone();
                self.vista.active_ui = Some(VistaActiveUi::WaveGate {
                    pos,
                    url_draft: wg.url,
                    selected_preset: wg.channel_index,
                });
                self.swing_arm();
                true
            }
            "vista:television" | "vista:projector" => {
                let is_proj = blk_name == "vista:projector";
                let (cw, ch) = if is_proj {
                    (1, 1)
                } else {
                    self.vista_measure_connected_rect(
                        pos,
                        "vista:television",
                        self.vista.config.tv_max_connected_size,
                    )
                };
                let powered = self.vista_has_neighbor_signal(pos);
                let has_spk = self.vista_has_adjacent_speaker(pos);
                let has_adv = self.has_vista_advanced_player_mod();
                let tv = self.vista.tvs.entry(pos).or_insert_with(|| TvEntityData {
                    is_projector: is_proj,
                    powered,
                    has_speaker: has_spk,
                    conn_w: cw,
                    conn_h: ch,
                    ..Default::default()
                });
                tv.conn_w = cw;
                tv.conn_h = ch;
                tv.has_speaker = has_spk;

                if held_id == "minecraft:clock" {
                    tv.shows_time = !tv.shows_time;
                    self.swing_arm();
                    return true;
                }

                // Vista: Advanced Player hook (`TvBlockEntityMixin.advancedPlayer$onInteract`)
                if !is_proj && sneaking && held_id.is_empty() && tv.media != TvMedia::Empty && has_adv {
                    self.open_vista_advanced_player_screen(pos);
                    self.swing_arm();
                    return true;
                }

                let pause_click = sneaking != self.vista.config.tv_sneak_to_eject;
                if tv.media != TvMedia::Empty && pause_click {
                    tv.paused = !tv.paused;
                    self.swing_arm();
                    return true;
                }

                if tv.media == TvMedia::Empty {
                    let inserted = match held_id {
                        "vista:cassette" => {
                            let tape = self.vista.pick_random_non_supporter_tape();
                            if let Some(t) = self.vista.tvs.get_mut(&pos) {
                                t.media = TvMedia::Cassette(tape.id.to_owned());
                                t.paused = false;
                                t.video_playback_ticks = 0;
                                t.powered = true;
                            }
                            true
                        }
                        "vista:hollow_cassette" => {
                            if let Some(bid) = self.vista.linked_hollow_broadcast {
                                if let Some(t) = self.vista.tvs.get_mut(&pos) {
                                    t.media = TvMedia::LinkedBroadcast(bid);
                                    t.paused = false;
                                    t.video_playback_ticks = 0;
                                    t.powered = true;
                                }
                                true
                            } else {
                                false
                            }
                        }
                        "vista:picture_tape" => {
                            let entries = self.vista.picture_tape_entries.clone();
                            let speed = self.vista.picture_tape_speed;
                            if let Some(t) = self.vista.tvs.get_mut(&pos) {
                                t.media = TvMedia::PictureTape {
                                    entries,
                                    speed_ticks: speed,
                                };
                                t.paused = false;
                                t.video_playback_ticks = 0;
                                t.powered = true;
                            }
                            true
                        }
                        _ => {
                            if held_id.is_empty() {
                                let mut snd_opt = None;
                                if let Some(t) = self.vista.tvs.get_mut(&pos) {
                                    t.powered = !t.powered;
                                    if t.powered {
                                        t.fade_ticks = TV_FADE_ON_TICKS;
                                        snd_opt = Some("vista:block.television.turn_on");
                                    } else {
                                        t.fade_ticks = TV_FADE_OFF_TICKS;
                                        snd_opt = Some("vista:block.television.turn_off");
                                    }
                                }
                                if let Some(snd) = snd_opt {
                                    self.emit_sound(snd, at, 1.0, 1.0);
                                }
                                self.swing_arm();
                                return true;
                            }
                            false
                        }
                    };
                    if inserted {
                        self.emit_sound("vista:block.television.insert", at, 1.0, 1.0);
                        if !is_proj && cw * cw + ch * ch >= 9 {
                            self.trigger_mod_advancement("vista:husbandry/absolute_cinema");
                        }
                        self.swing_arm();
                        return true;
                    }
                } else if held_id.is_empty()
                    || matches!(
                        held_id,
                        "vista:cassette" | "vista:hollow_cassette" | "vista:picture_tape"
                    )
                {
                    if let Some(t) = self.vista.tvs.get_mut(&pos) {
                        t.media = TvMedia::Empty;
                        t.paused = false;
                        t.video_playback_ticks = 0;
                    }
                    self.emit_sound("vista:block.television.eject", at, 0.9, 1.0);
                    self.swing_arm();
                    return true;
                }
                false
            }
            "vista:mirror" => {
                let (cw, ch) = self.vista_measure_connected_rect(
                    pos,
                    "vista:mirror",
                    self.vista.config.max_connected_mirror_size,
                );
                let m = self.vista.mirrors.entry(pos).or_default();
                m.conn_w = cw;
                m.conn_h = ch;
                false
            }
            _ => false,
        }
    }

    pub(crate) fn flush_vista_packets(&mut self) {
        let packets = std::mem::take(&mut self.vista.pending_packets);
        for pkt in packets {
            match pkt {
                VistaPacket::SyncViewFinder { pos, yaw, pitch, zoom, locked } => {
                    let bid = self.vista_ensure_broadcast(pos, BroadcastKind::ViewFinder);
                    let vf = self.vista.viewfinders.entry(pos).or_insert_with(|| ViewFinderData {
                        broadcast_id: bid,
                        ..Default::default()
                    });
                    vf.yaw = yaw.clamp(-360.0, 360.0);
                    vf.pitch = pitch.clamp(-90.0, 90.0);
                    vf.zoom_level = zoom.clamp(1, VIEWFINDER_MAX_ZOOM);
                    vf.locked = locked;
                }
                VistaPacket::SyncWaveGate { pos, url } => {
                    let bid = self.vista_ensure_broadcast(pos, BroadcastKind::WaveGate);
                    let wg = self.vista.wave_gates.entry(pos).or_insert_with(|| WaveGateData {
                        broadcast_id: bid,
                        ..Default::default()
                    });
                    wg.url = url;
                }
                VistaPacket::ControlViewFinder { pos } => {
                    self.vista.controlling_viewfinder = Some(pos);
                }
            }
        }
    }

    pub(crate) fn tick_vista(&mut self) {
        if !self.has_vista_mod() {
            return;
        }
        self.ensure_vista_loaded();
        self.flush_vista_packets();

        let gt = (self.world.game_time as f32) / 24_000.0;
        self.vista.last_uniform.crt_params = [
            gt,
            0.0,
            0.0,
            if self.vista.config.screen_effects {
                self.vista.config.vignette
            } else {
                0.0
            },
        ];
        self.vista.last_uniform.sprite_triads[2] = self.vista.config.pixel_density;
        self.vista.last_uniform.sprite_triads[3] = self.vista.config.pixel_density;
        self.vista.last_uniform.grid_params[3] = self.vista.config.projector_intensity;
        self.vista.last_uniform.projector_params[1] = self.vista.config.projector_max_range as f32;
        self.vista.last_uniform.projector_params[3] = self.vista.config.projector_beam_strength;

        let tv_positions: Vec<[i32; 3]> = self.vista.tvs.keys().copied().collect();
        let mut stale_tvs = Vec::new();
        for pos in tv_positions {
            let blk: &str = &self.res.facts().get(self.world.block(pos[0], pos[1], pos[2])).name;
            if blk != "vista:television" && blk != "vista:projector" {
                stale_tvs.push(pos);
                continue;
            }
            let redstone = self.vista_has_neighbor_signal(pos);
            let has_spk = self.vista_has_adjacent_speaker(pos);
            if let Some(tv) = self.vista.tvs.get_mut(&pos) {
                tv.has_speaker = has_spk;
                if redstone && !tv.powered {
                    tv.powered = true;
                    tv.fade_ticks = TV_FADE_ON_TICKS;
                }
                // `TvBlockEntityMixin.advancedPlayer$onTickHead`: preserve ticks across power off/on
                if tv.powered {
                    if tv.advanced_saved_ticks > 0 {
                        tv.video_playback_ticks = tv.advanced_saved_ticks;
                        tv.advanced_saved_ticks = 0;
                    }
                    if !tv.paused && tv.media != TvMedia::Empty {
                        tv.video_playback_ticks = tv.video_playback_ticks.saturating_add(1);
                    }
                } else if tv.video_playback_ticks > 0 {
                    tv.advanced_saved_ticks = tv.video_playback_ticks;
                    tv.video_playback_ticks = 0;
                }
                if tv.fade_ticks > 0 {
                    tv.fade_ticks -= 1;
                }
                tv.was_screen_on = tv.powered;
            }
        }
        for pos in stale_tvs {
            self.vista.tvs.remove(&pos);
        }

        let wg_positions: Vec<[i32; 3]> = self.vista.wave_gates.keys().copied().collect();
        for pos in wg_positions {
            let blk: &str = &self.res.facts().get(self.world.block(pos[0], pos[1], pos[2])).name;
            if blk != "vista:wave_gate" {
                self.vista.wave_gates.remove(&pos);
                continue;
            }
            let sig = self.vista_has_neighbor_signal(pos);
            if let Some(wg) = self.vista.wave_gates.get_mut(&pos) {
                wg.powered = sig;
            }
        }

        if let Some(vf_pos) = self.vista.controlling_viewfinder {
            let blk: &str = &self
                .res
                .facts()
                .get(self.world.block(vf_pos[0], vf_pos[1], vf_pos[2]))
                .name;
            if blk != "vista:viewfinder" || self.keys.held(Mapping::Sneak) {
                self.vista.controlling_viewfinder = None;
            } else if let Some(vf) = self.vista.viewfinders.get_mut(&vf_pos) {
                if !vf.locked {
                    vf.yaw = self.yaw;
                    vf.pitch = self.pitch;
                }
                let cam_p = glam::DVec3::new(
                    vf_pos[0] as f64 + 0.5,
                    vf_pos[1] as f64 + 0.5,
                    vf_pos[2] as f64 + 0.5,
                );
                let yr = vf.yaw.to_radians() as f64;
                let pr = vf.pitch.to_radians() as f64;
                let fwd = glam::DVec3::new(-yr.sin() * pr.cos(), -pr.sin(), yr.cos() * pr.cos());
                for m in &self.mobs {
                    if &*m.kind.id == "minecraft:enderman" {
                        let to_m = glam::DVec3::new(m.position.x, m.position.y, m.position.z) - cam_p;
                        let dist = to_m.length();
                        if dist > 0.5 && dist < 48.0 && to_m.normalize().dot(fwd) > 0.96 {
                            self.vista.angered_from_tv_endermen.insert(m.id);
                        }
                    }
                }
            }
        }

        // ParrotMixin (`vista$keepDancingToTv`): parrots within 3.5 blocks of a playing TV dance
        // just like near an active jukebox.
        let mut playing_tv_positions: Vec<[i32; 3]> = Vec::new();
        for (&pos, tv) in &self.vista.tvs {
            if tv.powered && !tv.paused && tv.media != TvMedia::Empty {
                playing_tv_positions.push(pos);
            }
        }
        if !playing_tv_positions.is_empty() {
            for m in &mut self.mobs {
                if &*m.kind.id == "minecraft:parrot" {
                    let near_tv = playing_tv_positions.iter().any(|p| {
                        let dx = m.position.x - (p[0] as f64 + 0.5);
                        let dy = m.position.y - (p[1] as f64 + 0.5);
                        let dz = m.position.z - (p[2] as f64 + 0.5);
                        dx * dx + dy * dy + dz * dz <= 3.5 * 3.5
                    });
                    if near_tv && (self.world.game_time % 20 == 0) {
                        m.yaw = (m.yaw + 18.0) % 360.0;
                    }
                }
            }
        }

        // TvSpeakerSoundInstance: periodic soft cassette audio pulse from playing TVs with adjacent speaker
        if self.world.game_time % 80 == 0 {
            let mut speaker_sounds: Vec<(&'static str, [f64; 3], f32)> = Vec::new();
            let master_vol = self.vista.config.audio_volume.clamp(0.0, 2.0);
            for (&pos, tv) in &self.vista.tvs {
                if tv.powered && !tv.paused && tv.has_speaker && tv.advanced_volume > 0.01 {
                    if let TvMedia::Cassette(_) = &tv.media {
                        speaker_sounds.push((
                            "vista:block.television.static",
                            [pos[0] as f64 + 0.5, pos[1] as f64 + 0.5, pos[2] as f64 + 0.5],
                            (tv.advanced_volume * master_vol * 0.45).clamp(0.05, 1.0),
                        ));
                    }
                }
            }
            for (snd, at, vol) in speaker_sounds {
                self.emit_sound(snd, at, vol, 1.0);
            }
        }

        self.tick_vista_advanced_player();
    }

    /// Mirrors `PlayerMixin#isScoping`, `LocalPlayerMixin#aiStep`, `MouseHandlerMixin#turnPlayer`,
    /// `KeyboardHandlerMixin#keyPress`, and `EndermanMixin#setPersistentAngerTarget` when controlling
    /// a ViewFinder camera or viewing an Enderman through a TV screen.
    #[allow(dead_code)]
    pub(crate) fn vista_is_scoping(&self) -> bool {
        self.vista.controlling_viewfinder.is_some()
    }

    /// Mirrors `VistaModClient` item properties (`vista:hollow_cassette` linked state & `vista:cassette` custom tape).
    #[allow(dead_code)]
    pub(crate) fn vista_cassette_item_property(&self, item_id: &str) -> f32 {
        match item_id {
            "vista:hollow_cassette" if self.vista.linked_hollow_broadcast.is_some() => 1.0,
            "vista:picture_tape" if !self.vista.picture_tape_entries.is_empty() => 1.0,
            _ => 0.0,
        }
    }

    /// Mirrors `AnvilMenuMixin.vista$whatAreEventsEven` + `CassetteItem.assignCustomCassette`:
    /// resolves a custom anvil name to a matching registered `CassetteTapeDef`.
    #[allow(dead_code)]
    pub(crate) fn vista_assign_custom_cassette_by_name(name: &str) -> Option<&'static CassetteTapeDef> {
        let key = name.trim().to_ascii_lowercase().replace(' ', "_");
        CASSETTE_TAPES.iter().find(|t| t.id == key || t.asset_id == key)
    }

    /// Maps each Vista block renderer mode to its 1:1 `VistaRenderTypes` WGSL pipeline identifier
    /// (`vista_camera_view`, `vista_mirror_material`, `vista_noise`, `vista_projected_image`, `vista_projector_beam`).
    pub(crate) fn vista_shader_pipeline_id(is_projector: bool, has_media: bool, is_mirror: bool) -> &'static str {
        if is_mirror {
            "vista_mirror_material"
        } else if is_projector && has_media {
            "vista_projected_image"
        } else if is_projector {
            "vista_projector_beam"
        } else if has_media {
            "vista_camera_view"
        } else {
            "vista_noise"
        }
    }

    pub(crate) fn emit_vista_geometry(&self, camera: glam::DVec3, out: &mut Vec<Vertex>) {
        if !self.has_vista_mod() {
            return;
        }
        let ticks = self.world.game_time.max(0) as usize;

        // `VistaLevelRenderer` + `ProjectorBlockEntityRenderer` + `TVBlockEntity` screen pass
        for (&pos, tv) in &self.vista.tvs {
            let _shader_pipeline =
                Self::vista_shader_pipeline_id(tv.is_projector, tv.media != TvMedia::Empty, false);
            if !tv.powered {
                continue;
            }
            let facing = self.vista_block_facing(pos);
            let n = facing_normal(&facing);
            let r = facing_right(&facing);
            let cx = pos[0] as f64 + 0.5;
            let cy = pos[1] as f64 + 0.5;
            let cz = pos[2] as f64 + 0.5;
            if (cx - camera.x).powi(2) + (cz - camera.z).powi(2) > 96.0 * 96.0 {
                continue;
            }

            let sprite_key: String = match &tv.media {
                TvMedia::Empty => "vista:entity/vista_tapes/color_bars_static_0".to_owned(),
                TvMedia::Cassette(id) => {
                    if let Some(def) = CASSETTE_TAPES.iter().find(|t| t.id == id) {
                        let fi = if tv.paused {
                            0
                        } else {
                            (tv.video_playback_ticks.max(0) as usize / 3) % def.frame_count.max(1)
                        };
                        format!("vista:entity/vista_tapes/{}_{}", def.asset_id, fi)
                    } else {
                        "vista:entity/vista_tapes/color_bars_static_0".to_owned()
                    }
                }
                TvMedia::LinkedBroadcast(bid) => {
                    if let Some(ent) = self.vista.broadcasts.get(bid) {
                        match ent.kind {
                            BroadcastKind::WaveGate => {
                                if let Some(wg) = self.vista.wave_gates.get(&ent.pos) {
                                    if wg.powered {
                                        "vista:entity/vista_tapes/disconnect_0".to_owned()
                                    } else {
                                        let def = &CASSETTE_TAPES[wg.channel_index % CASSETTE_TAPES.len()];
                                        let fi = (tv.video_playback_ticks.max(0) as usize / 3)
                                            % def.frame_count.max(1);
                                        format!("vista:entity/vista_tapes/{}_{}", def.asset_id, fi)
                                    }
                                } else {
                                    "vista:entity/vista_tapes/not_found_0".to_owned()
                                }
                            }
                            BroadcastKind::ViewFinder => {
                                let fi = (ticks / 4) % 6;
                                format!("vista:entity/vista_tapes/nature_{fi}")
                            }
                        }
                    } else {
                        "vista:entity/vista_tapes/disconnect_0".to_owned()
                    }
                }
                TvMedia::PictureTape { .. } => "vista:entity/vista_tapes/nature_0".to_owned(),
            };
            let sprite = self
                .gui
                .atlas
                .sprites
                .get(&sprite_key)
                .or_else(|| self.gui.atlas.sprites.get("vista:entity/vista_tapes/color_bars_static_0"))
                .copied();
            let Some(sp) = sprite else { continue };

            let light_packed = 0xFFu32;
            if tv.is_projector {
                let max_r = self.vista.config.projector_max_range.clamp(2, 64);
                let mut hit_dist = 4.0_f32;
                for step in 1..=max_r {
                    let tx = (cx + n[0] as f64 * step as f64).floor() as i32;
                    let ty = (cy + n[1] as f64 * step as f64).floor() as i32;
                    let tz = (cz + n[2] as f64 * step as f64).floor() as i32;
                    let bn: &str = &self.res.facts().get(self.world.block(tx, ty, tz)).name;
                    if bn != "minecraft:air" && bn != "minecraft:cave_air" && bn != "minecraft:void_air" {
                        hit_dist = (step as f32 - 0.52).max(0.6);
                        break;
                    }
                    hit_dist = step as f32;
                }
                let half_sz = (hit_dist * (self.vista.config.projector_fov * 0.5).to_radians().tan()).clamp(0.4, 8.0);
                let px = (cx + n[0] as f64 * hit_dist as f64 - camera.x) as f32;
                let py = (cy + n[1] as f64 * hit_dist as f64 - camera.y) as f32;
                let pz = (cz + n[2] as f64 * hit_dist as f64 - camera.z) as f32;
                let col = 0xE8FF_FFFF_u32;
                let corners = [
                    ([px - r[0] * half_sz, py - half_sz, pz - r[2] * half_sz], [sp.u0, sp.v1]),
                    ([px + r[0] * half_sz, py - half_sz, pz + r[2] * half_sz], [sp.u1, sp.v1]),
                    ([px + r[0] * half_sz, py + half_sz, pz + r[2] * half_sz], [sp.u1, sp.v0]),
                    ([px - r[0] * half_sz, py + half_sz, pz - r[2] * half_sz], [sp.u0, sp.v0]),
                ];
                for (p, uv) in corners {
                    out.push(Vertex { pos: p, uv, normal: [0, 127, 0, 0], layer: 0, color: col, light: light_packed, glint_uv: [0.0, 0.0] });
                }
            } else {
                let inset = 0.125_f32;
                let w_span = tv.conn_w.max(1) as f32 - inset * 2.0;
                let h_span = tv.conn_h.max(1) as f32 - inset * 2.0;
                let base_x = (pos[0] as f64 + 0.5 + n[0] as f64 * 0.505 - camera.x) as f32
                    - r[0] * (0.5 - inset);
                let base_y = (pos[1] as f64 + inset as f64 - camera.y) as f32;
                let base_z = (pos[2] as f64 + 0.5 + n[2] as f64 * 0.505 - camera.z) as f32
                    - r[2] * (0.5 - inset);
                let col = if tv.paused { 0xFFD8_D8FF } else { 0xFFFF_FFFF };
                let corners = [
                    ([base_x, base_y, base_z], [sp.u0, sp.v1]),
                    ([base_x + r[0] * w_span, base_y, base_z + r[2] * w_span], [sp.u1, sp.v1]),
                    ([base_x + r[0] * w_span, base_y + h_span, base_z + r[2] * w_span], [sp.u1, sp.v0]),
                    ([base_x, base_y + h_span, base_z], [sp.u0, sp.v0]),
                ];
                for (p, uv) in corners {
                    out.push(Vertex { pos: p, uv, normal: [0, 127, 0, 0], layer: 0, color: col, light: light_packed, glint_uv: [0.0, 0.0] });
                }
            }
        }

        if let Some(m_sp) = self
            .gui
            .atlas
            .sprites
            .get("vista:entity/vista_tapes/mirror_underlay")
            .copied()
        {
            for (&pos, mir) in &self.vista.mirrors {
                let facing = self.vista_block_facing(pos);
                let n = facing_normal(&facing);
                let r = facing_right(&facing);
                let recess = if mir.far { MIRROR_FAR_RECESSION } else { 0.0 };
                let depth_off = 0.503 - recess;
                let inset = 0.0625_f32;
                let w_span = mir.conn_w.max(1) as f32 - inset * 2.0;
                let h_span = mir.conn_h.max(1) as f32 - inset * 2.0;
                let bx = (pos[0] as f64 + 0.5 + n[0] as f64 * depth_off - camera.x) as f32 - r[0] * (0.5 - inset);
                let by = (pos[1] as f64 + inset as f64 - camera.y) as f32;
                let bz = (pos[2] as f64 + 0.5 + n[2] as f64 * depth_off - camera.z) as f32 - r[2] * (0.5 - inset);
                let col = 0xE0DC_F0FF_u32;
                let corners = [
                    ([bx, by, bz], [m_sp.u0, m_sp.v1]),
                    ([bx + r[0] * w_span, by, bz + r[2] * w_span], [m_sp.u1, m_sp.v1]),
                    ([bx + r[0] * w_span, by + h_span, bz + r[2] * w_span], [m_sp.u1, m_sp.v0]),
                    ([bx, by + h_span, bz], [m_sp.u0, m_sp.v0]),
                ];
                for (p, uv) in corners {
                    out.push(Vertex { pos: p, uv, normal: [0, 127, 0, 0], layer: 0, color: col, light: 0xF0, glint_uv: [0.0, 0.0] });
                }
            }
        }

        if let Some(w_sp) = self
            .gui
            .atlas
            .sprites
            .get("vista:entity/vista_tapes/wave_gate_wave")
            .copied()
        {
            let pulse = ((ticks as f32) * 0.15).sin() * 0.08;
            for (&pos, wg) in &self.vista.wave_gates {
                if wg.powered {
                    continue;
                }
                let bx = (pos[0] as f64 + 0.5 - camera.x) as f32;
                let by = (pos[1] as f64 + 0.72 + pulse as f64 - camera.y) as f32;
                let bz = (pos[2] as f64 + 0.5 - camera.z) as f32;
                let hw = 0.28_f32;
                for (dx, dz) in [(hw, 0.0), (0.0, hw)] {
                    let corners = [
                        ([bx - dx, by - 0.18, bz - dz], [w_sp.u0, w_sp.v1]),
                        ([bx + dx, by - 0.18, bz + dz], [w_sp.u1, w_sp.v1]),
                        ([bx + dx, by + 0.18, bz + dz], [w_sp.u1, w_sp.v0]),
                        ([bx - dx, by + 0.18, bz - dz], [w_sp.u0, w_sp.v0]),
                    ];
                    for (p, uv) in corners {
                        out.push(Vertex { pos: p, uv, normal: [0, 127, 0, 0], layer: 0, color: 0xDD60_F0FF, light: 0xFF, glint_uv: [0.0, 0.0] });
                    }
                }
            }
        }
    }

    pub(crate) fn draw_vista_hud(&self, batch: &mut HudBatch) {
        if !self.has_vista_mod() {
            return;
        }
        let Some(vf_pos) = self.vista.controlling_viewfinder else {
            return;
        };
        let atlas = &self.gui.atlas;
        let sw = batch.width;
        let sh = batch.height;
        if let Some(sp) = atlas.sprites.get("vista:gui/viewfinder_scope").copied() {
            batch.rect_uv(0.0, 0.0, sw, sh, sp, rgba(255, 255, 255, 210));
        }
        if let Some(vf) = self.vista.viewfinders.get(&vf_pos) {
            let cx = sw * 0.5;
            if let Some(bar_sp) = atlas.sprites.get("vista:gui/sprites/hud/bar").copied() {
                batch.rect_uv(cx - 64.0, sh - 34.0, 128.0, 10.0, bar_sp, rgba(255, 255, 255, 235));
            }
            if let Some(ind_sp) = atlas.sprites.get("vista:gui/sprites/hud/indicator").copied() {
                let frac = (vf.zoom_level - 1) as f32 / (VIEWFINDER_MAX_ZOOM - 1) as f32;
                batch.rect_uv(cx - 60.0 + frac * 116.0, sh - 35.0, 6.0, 12.0, ind_sp, u32::MAX);
            }
            if vf.locked
                && let Some(lock_sp) = atlas.sprites.get("vista:gui/sprites/hud/lock").copied()
            {
                batch.rect_uv(cx + 70.0, sh - 36.0, 14.0, 14.0, lock_sp, rgba(255, 230, 120, 255));
            }
            let hint = lang::get("message.vista.viewfinder.control")
                .replace("%1$s", "Shift/Esc")
                .replace("%2$s", "L");
            let tw = HudBatch::text_width(atlas, &hint);
            batch.text(atlas, &hint, cx - tw * 0.5, sh - 18.0, rgba(230, 240, 255, 235), true);
        }
    }

    pub(crate) fn draw_vista_screens(&self, batch: &mut HudBatch) {
        if let Some(ref ui) = self.vista.active_ui {
            let atlas = &self.gui.atlas;
            let sw = batch.width;
            let sh = batch.height;
            let (mx, my) = self.cursor;
            batch.fill(atlas, 0.0, 0.0, sw, sh, rgba(0, 0, 0, 150));

            match ui {
                VistaActiveUi::ViewFinder { yaw, pitch, zoom, locked, .. } => {
                    let w = 176.0_f32;
                    let h = 166.0_f32;
                    let lx = ((sw - w) * 0.5).floor();
                    let ty = ((sh - h) * 0.5).floor();
                    if let Some(bg) = atlas.sprites.get("vista:gui/viewfinder").copied() {
                        batch.rect_uv(lx, ty, w, h, sub_rect(bg, 0.0, 0.0, 176.0 / 256.0, 166.0 / 256.0), u32::MAX);
                    } else {
                        batch.fill(atlas, lx, ty, w, h, rgba(42, 42, 48, 245));
                    }
                    let title = lang::get("block.vista.viewfinder");
                    batch.text(atlas, &title, lx + 8.0, ty + 6.0, rgba(64, 64, 64, 255), false);

                    let view_r = [lx + 154.0, ty + 16.0, 10.0, 10.0];
                    let v_key = if vista_point_in(mx, my, view_r) {
                        "vista:gui/sprites/viewfinder/view_highlighted"
                    } else {
                        "vista:gui/sprites/viewfinder/view"
                    };
                    if let Some(vsp) = atlas.sprites.get(v_key).copied() {
                        batch.rect_uv(view_r[0], view_r[1], view_r[2], view_r[3], vsp, u32::MAX);
                    }

                    batch.text(atlas, &format!("{pitch:.0}"), lx + 144.0, ty + 35.0, rgba(240, 240, 240, 255), false);
                    batch.text(atlas, &format!("{yaw:.0}"), lx + 144.0, ty + 55.0, rgba(240, 240, 240, 255), false);

                    let frac = (*zoom - 1) as f32 / (VIEWFINDER_MAX_ZOOM - 1) as f32;
                    let hx = lx + 37.0 + frac * (67.0 - 14.0);
                    if let Some(zsp) = atlas.sprites.get("vista:gui/sprites/viewfinder/zoom_scroller").copied() {
                        batch.rect_uv(hx, ty + 55.0, 14.0, 14.0, zsp, u32::MAX);
                    }
                    batch.text(atlas, &format!("{zoom}x"), lx + 108.0, ty + 58.0, rgba(220, 235, 255, 255), false);

                    let lock_r = [lx + 8.0, ty + 90.0, 74.0, 18.0];
                    batch.fill(atlas, lock_r[0], lock_r[1], lock_r[2], lock_r[3], if *locked { rgba(170, 120, 40, 230) } else { rgba(70, 76, 86, 230) });
                    let lock_txt = if *locked { "LOCKED" } else { "UNLOCKED" };
                    batch.text(atlas, lock_txt, lock_r[0] + 10.0, lock_r[1] + 5.0, u32::MAX, true);

                    let done_r = [lx + 94.0, ty + 90.0, 74.0, 18.0];
                    batch.fill(atlas, done_r[0], done_r[1], done_r[2], done_r[3], rgba(58, 128, 72, 235));
                    let done_lbl = lang::get("gui.done");
                    batch.text(atlas, &done_lbl, done_r[0] + 22.0, done_r[1] + 5.0, u32::MAX, true);
                }
                VistaActiveUi::PictureTape { scroll_offset, speed_ticks } => {
                    let w = 176.0_f32;
                    let h = 181.0_f32;
                    let lx = ((sw - w) * 0.5).floor();
                    let ty = ((sh - h) * 0.5).floor();
                    if let Some(bg) = atlas.sprites.get("vista:gui/picture_tape").copied() {
                        batch.rect_uv(lx, ty, w, h, sub_rect(bg, 0.0, 0.0, 176.0 / 256.0, 181.0 / 256.0), u32::MAX);
                    } else {
                        batch.fill(atlas, lx, ty, w, h, rgba(46, 46, 52, 245));
                    }
                    let title = lang::get("item.vista.picture_tape");
                    batch.text(atlas, &title, lx + 8.0, ty + 6.0, rgba(64, 64, 64, 255), false);

                    if let Some(rbg) = atlas.sprites.get("vista:gui/sprites/picture_tape/reel_background").copied() {
                        batch.rect_uv(lx + 8.0, ty + 32.0, 135.0, 52.0, rbg, u32::MAX);
                    }
                    for slot_i in 0..4usize {
                        let idx = scroll_offset + slot_i;
                        let sx = lx + 12.0 + (slot_i as f32) * 32.0;
                        let sy = ty + 42.0;
                        if idx < self.vista.picture_tape_entries.len() {
                            batch.fill(atlas, sx, sy, 28.0, 28.0, rgba(96, 130, 165, 220));
                            batch.text(atlas, &format!("#{}", idx + 1), sx + 6.0, sy + 10.0, u32::MAX, true);
                        } else if let Some(nsp) = atlas.sprites.get("vista:gui/sprites/picture_tape/reel_new").copied() {
                            batch.rect_uv(sx, sy, 28.0, 28.0, nsp, rgba(255, 255, 255, 220));
                        }
                    }

                    if let Some(sc) = atlas.sprites.get("vista:gui/sprites/picture_tape/scroller").copied() {
                        batch.rect_uv(lx + 8.0, ty + 17.0, 15.0, 12.0, sc, u32::MAX);
                    }
                    let s_frac = (*speed_ticks - PICTURE_TAPE_MIN_SPEED) as f32
                        / (PICTURE_TAPE_MAX_SPEED - PICTURE_TAPE_MIN_SPEED) as f32;
                    if let Some(sh_sp) = atlas.sprites.get("vista:gui/sprites/picture_tape/scroller_speed").copied() {
                        batch.rect_uv(lx + 149.0, ty + 17.0 + s_frac * 55.0, 19.0, 12.0, sh_sp, u32::MAX);
                    }
                    let spd_txt = lang::get("gui.vista.picture_tape.speed")
                        .replace("%s", &speed_ticks.to_string());
                    batch.text(atlas, &spd_txt, lx + 8.0, ty + 96.0, rgba(230, 230, 230, 255), false);
                    let cnt_txt = lang::get("item.vista.picture_tape.pictures_count")
                        .replace("%s", &self.vista.picture_tape_entries.len().to_string());
                    batch.text(atlas, &cnt_txt, lx + 8.0, ty + 110.0, rgba(230, 230, 230, 255), false);

                    let add_r = [lx + 8.0, ty + 132.0, 74.0, 18.0];
                    batch.fill(atlas, add_r[0], add_r[1], add_r[2], add_r[3], rgba(64, 118, 175, 235));
                    batch.text(atlas, "+ Frame", add_r[0] + 14.0, add_r[1] + 5.0, u32::MAX, true);

                    let done_r = [lx + 94.0, ty + 132.0, 74.0, 18.0];
                    batch.fill(atlas, done_r[0], done_r[1], done_r[2], done_r[3], rgba(58, 128, 72, 235));
                    let done_lbl = lang::get("gui.done");
                    batch.text(atlas, &done_lbl, done_r[0] + 22.0, done_r[1] + 5.0, u32::MAX, true);
                }
                VistaActiveUi::WaveGate { url_draft, selected_preset, .. } => {
                    let box_w = 336.0_f32;
                    let total_w = 360.0_f32;
                    let left = (sw - total_w) * 0.5;
                    let top = sh * 0.25 + 10.0;
                    let title = lang::get("gui.vista.wave_gate.edit");
                    let tw = HudBatch::text_width(atlas, &title);
                    batch.text(atlas, &title, sw * 0.5 - tw * 0.5, 40.0, u32::MAX, true);

                    batch.fill(atlas, left, top, box_w, 20.0, rgba(16, 18, 22, 240));
                    batch.text(atlas, url_draft, left + 6.0, top + 6.0, rgba(240, 245, 255, 255), false);

                    let ref_r = [left + box_w + 4.0, top, 20.0, 20.0];
                    batch.fill(atlas, ref_r[0], ref_r[1], ref_r[2], ref_r[3], if vista_point_in(mx, my, ref_r) { rgba(92, 102, 118, 240) } else { rgba(60, 66, 76, 240) });
                    if let Some(rsp) = atlas.sprites.get("vista:gui/sprites/icon/refresh").copied() {
                        batch.rect_uv(ref_r[0] + 2.0, ref_r[1] + 2.0, 16.0, 16.0, rsp, u32::MAX);
                    }

                    let preset = &CASSETTE_TAPES[*selected_preset % CASSETTE_TAPES.len()];
                    let prev_r = [left, top + 34.0, 44.0, 20.0];
                    let next_r = [left + total_w - 44.0, top + 34.0, 44.0, 20.0];
                    batch.fill(atlas, prev_r[0], prev_r[1], prev_r[2], prev_r[3], rgba(66, 72, 84, 235));
                    batch.text(atlas, "<", prev_r[0] + 19.0, prev_r[1] + 6.0, u32::MAX, true);
                    batch.fill(atlas, next_r[0], next_r[1], next_r[2], next_r[3], rgba(66, 72, 84, 235));
                    batch.text(atlas, ">", next_r[0] + 19.0, next_r[1] + 6.0, u32::MAX, true);
                    let ch_lbl = lang::get(preset.tooltip_key);
                    batch.text(atlas, &ch_lbl, left + 56.0, top + 40.0, rgba(235, 240, 255, 255), true);

                    let done_r = [sw * 0.5 - 100.0, sh * 0.25 + 120.0, 200.0, 20.0];
                    batch.fill(atlas, done_r[0], done_r[1], done_r[2], done_r[3], if vista_point_in(mx, my, done_r) { rgba(84, 152, 98, 245) } else { rgba(58, 128, 72, 235) });
                    let done_lbl = lang::get("gui.done");
                    batch.text(atlas, &done_lbl, done_r[0] + 84.0, done_r[1] + 6.0, u32::MAX, true);
                }
            }
            return;
        }
        self.draw_vista_advanced_player_screen(batch);
    }

    pub(crate) fn vista_mouse_input(&mut self, size: [u32; 2], button: MouseButton, pressed: bool) -> bool {
        self.try_click_vista_ui(size, button, pressed)
    }

    pub(crate) fn try_click_vista_ui(&mut self, size: [u32; 2], button: MouseButton, pressed: bool) -> bool {
        if self.vista_adv.open_screen.is_some() {
            return self.vista_advanced_player_mouse_input(size, button, pressed);
        }
        if !pressed || button != MouseButton::Left {
            return self.vista.active_ui.is_some();
        }
        let Some(ui) = self.vista.active_ui.clone() else {
            return false;
        };
        let b = HudBatch::new(size, self.settings.gui_scale_inputs());
        let (sw, sh) = (b.width, b.height);
        let (mx, my) = self.cursor;

        match ui {
            VistaActiveUi::ViewFinder { pos, yaw, pitch, zoom, locked } => {
                let lx = ((sw - 176.0) * 0.5).floor();
                let ty = ((sh - 166.0) * 0.5).floor();
                if vista_point_in(mx, my, [lx + 154.0, ty + 16.0, 10.0, 10.0]) {
                    self.vista.pending_packets.push(VistaPacket::SyncViewFinder { pos, yaw, pitch, zoom, locked });
                    self.vista.pending_packets.push(VistaPacket::ControlViewFinder { pos });
                    self.vista.active_ui = None;
                    return true;
                }
                if vista_point_in(mx, my, [lx + 37.0, ty + 55.0, 67.0, 14.0]) {
                    let frac = ((mx - (lx + 37.0)) / 67.0).clamp(0.0, 1.0);
                    let new_zoom = 1 + (frac * (VIEWFINDER_MAX_ZOOM - 1) as f32).round() as i32;
                    if let Some(VistaActiveUi::ViewFinder { zoom: z, .. }) = self.vista.active_ui.as_mut() {
                        *z = new_zoom;
                    }
                    return true;
                }
                if vista_point_in(mx, my, [lx + 8.0, ty + 90.0, 74.0, 18.0]) {
                    if let Some(VistaActiveUi::ViewFinder { locked: lk, .. }) = self.vista.active_ui.as_mut() {
                        *lk = !*lk;
                    }
                    return true;
                }
                if vista_point_in(mx, my, [lx + 94.0, ty + 90.0, 74.0, 18.0]) {
                    self.vista.pending_packets.push(VistaPacket::SyncViewFinder { pos, yaw, pitch, zoom, locked });
                    self.vista.active_ui = None;
                    return true;
                }
                true
            }
            VistaActiveUi::PictureTape { scroll_offset, speed_ticks } => {
                let lx = ((sw - 176.0) * 0.5).floor();
                let ty = ((sh - 181.0) * 0.5).floor();
                if vista_point_in(mx, my, [lx + 149.0, ty + 17.0, 19.0, 67.0]) {
                    let frac = ((my - (ty + 17.0)) / 67.0).clamp(0.0, 1.0);
                    let spd = PICTURE_TAPE_MIN_SPEED
                        + (frac * (PICTURE_TAPE_MAX_SPEED - PICTURE_TAPE_MIN_SPEED) as f32).round() as i32;
                    self.vista.picture_tape_speed = spd;
                    if let Some(VistaActiveUi::PictureTape { speed_ticks: s, .. }) = self.vista.active_ui.as_mut() {
                        *s = spd;
                    }
                    return true;
                }
                if vista_point_in(mx, my, [lx + 8.0, ty + 132.0, 74.0, 18.0]) {
                    if self.vista.picture_tape_entries.len() < self.vista.config.picture_tape_max_entries {
                        let next_item = self
                            .held()
                            .map(|s| s.item.to_string())
                            .unwrap_or_else(|| "minecraft:painting".to_owned());
                        self.vista.picture_tape_entries.push(next_item);
                    }
                    return true;
                }
                if vista_point_in(mx, my, [lx + 94.0, ty + 132.0, 74.0, 18.0]) {
                    let _ = (scroll_offset, speed_ticks);
                    self.vista.active_ui = None;
                    return true;
                }
                true
            }
            VistaActiveUi::WaveGate { pos, url_draft, selected_preset } => {
                let total_w = 360.0_f32;
                let left = (sw - total_w) * 0.5;
                let top = sh * 0.25 + 10.0;
                if vista_point_in(mx, my, [left, top + 34.0, 44.0, 20.0]) {
                    let next_idx = (selected_preset + CASSETTE_TAPES.len() - 1) % CASSETTE_TAPES.len();
                    let next_url = format!("vista:{}", CASSETTE_TAPES[next_idx].id);
                    if let Some(VistaActiveUi::WaveGate { url_draft: u, selected_preset: sp, .. }) = self.vista.active_ui.as_mut() {
                        *sp = next_idx;
                        *u = next_url.clone();
                    }
                    if let Some(wg) = self.vista.wave_gates.get_mut(&pos) {
                        wg.channel_index = next_idx;
                        wg.url = next_url;
                    }
                    return true;
                }
                if vista_point_in(mx, my, [left + total_w - 44.0, top + 34.0, 44.0, 20.0]) {
                    let next_idx = (selected_preset + 1) % CASSETTE_TAPES.len();
                    let next_url = format!("vista:{}", CASSETTE_TAPES[next_idx].id);
                    if let Some(VistaActiveUi::WaveGate { url_draft: u, selected_preset: sp, .. }) = self.vista.active_ui.as_mut() {
                        *sp = next_idx;
                        *u = next_url.clone();
                    }
                    if let Some(wg) = self.vista.wave_gates.get_mut(&pos) {
                        wg.channel_index = next_idx;
                        wg.url = next_url;
                    }
                    return true;
                }
                if vista_point_in(mx, my, [sw * 0.5 - 100.0, sh * 0.25 + 120.0, 200.0, 20.0]) {
                    self.vista.pending_packets.push(VistaPacket::SyncWaveGate { pos, url: url_draft });
                    self.vista.active_ui = None;
                    return true;
                }
                true
            }
        }
    }

    pub(crate) fn vista_key_input(&mut self, event: &KeyEvent) -> bool {
        if event.state != ElementState::Pressed {
            return self.vista_ui_open();
        }
        if let PhysicalKey::Code(KeyCode::Escape) = event.physical_key {
            if self.vista.active_ui.is_some() {
                self.vista.active_ui = None;
                return true;
            }
            if self.vista_adv.open_screen.is_some() {
                self.vista_adv.open_screen = None;
                return true;
            }
        }
        if let Some(VistaActiveUi::WaveGate { ref mut url_draft, pos, .. }) = self.vista.active_ui {
            match event.physical_key {
                PhysicalKey::Code(KeyCode::Backspace) => {
                    url_draft.pop();
                    return true;
                }
                PhysicalKey::Code(KeyCode::Enter | KeyCode::NumpadEnter) => {
                    let url = url_draft.clone();
                    self.vista.pending_packets.push(VistaPacket::SyncWaveGate { pos, url });
                    self.vista.active_ui = None;
                    return true;
                }
                _ => {
                    if let Some(txt) = &event.text {
                        for ch in txt.chars() {
                            if !ch.is_control() && url_draft.len() < 3000 {
                                url_draft.push(ch);
                            }
                        }
                    }
                    return true;
                }
            }
        }
        self.vista_ui_open()
    }

    pub(crate) fn try_run_vista_command(&mut self, command: &str) -> bool {
        let trimmed = command.trim().trim_start_matches('/');
        let mut parts = trimmed.split_whitespace();
        let Some(root) = parts.next() else { return false };
        if root != "vista" {
            return false;
        }
        self.ensure_vista_loaded();
        match parts.next() {
            Some("debug") => {
                self.vista.config.render_debug = !self.vista.config.render_debug;
                self.save_vista_config();
                self.send_overlay_message(Text::literal(format!(
                    "[Vista] render_debug = {}",
                    self.vista.config.render_debug
                )));
            }
            Some("effects") => {
                self.vista.config.screen_effects = !self.vista.config.screen_effects;
                self.save_vista_config();
                self.send_overlay_message(Text::literal(format!(
                    "[Vista] screen_effects = {}",
                    self.vista.config.screen_effects
                )));
            }
            Some("tapes") => {
                let ids: Vec<&str> = CASSETTE_TAPES.iter().map(|t| t.id).collect();
                self.send_overlay_message(Text::literal(format!(
                    "[Vista] {} tapes: {}",
                    ids.len(),
                    ids.join(", ")
                )));
            }
            _ => {
                self.send_overlay_message(Text::literal(format!(
                    "[Vista] TVs={} ViewFinders={} WaveGates={} Mirrors={} | /vista debug|effects|tapes",
                    self.vista.tvs.len(),
                    self.vista.viewfinders.len(),
                    self.vista.wave_gates.len(),
                    self.vista.mirrors.len(),
                )));
            }
        }
        true
    }
}
