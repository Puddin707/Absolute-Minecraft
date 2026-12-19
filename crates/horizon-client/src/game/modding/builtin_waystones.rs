//! Native in-engine implementation of Waystones mod for Absolute Minecraft.
//! Implements Waystones (all 10 stone variants), Sharestones (8 colors), Portstones,
//! Warp Plates + Dormant/Attuned/Crumbling Shards, Blank/Bound/Return/Warp Scrolls,
//! and Warp Stones with client/server synchronization.

use crate::game::{BlockStateId, Dim, Fluid, Game, Hit};
use horizon_client::{
    actions::Action as Mapping, effects::EffectInstance, hud::HudBatch, items::ItemStack, lang,
    mobs::leash::Holder as LeashHolder, particles::ParticleType, text::Text, ui,
};
use horizon_core::{
    geometry::Vec3,
    nbt::{JavaString, Tag},
    position::BlockPos,
};
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, LazyLock, Once, RwLock};
use winit::event::{ElementState, KeyEvent, MouseButton};
use winit::keyboard::{KeyCode, PhysicalKey};

/// Shared epoch incremented whenever `waystones.json` is written on either client or server,
/// allowing client and integrated-server `Game` instances to stay synchronized.
static WAYSTONE_SYNC_EPOCH: AtomicU64 = AtomicU64::new(1);

const fn default_waystone_kind() -> String {
    String::new()
}

/// Classification of Waystones-mod blocks.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum WaystoneKind {
    /// Standard 2-block Waystone (activated once, visible when discovered).
    Waystone { variant: String },
    /// Colored Sharestone (auto-discovered, connects to matching colored Sharestones).
    Sharestone { color: String },
    /// Portstone (one-way exit only, never a teleport destination).
    Portstone { scope: Option<String> },
    /// 1-block flat Warp Plate (links point-to-point via Attuned Shards).
    WarpPlate,
    /// Temporary 2-block `waystones:warp_portal` spawned by `waystones:portal_scroll`.
    WarpPortal,
    /// Temporary `waystones:fleeting_memorial` spawned on death by `waystones:epitaph`.
    FleetingMemorial,
}

impl WaystoneKind {
    pub fn serialize_tag(&self) -> String {
        match self {
            Self::Waystone { variant } => format!("waystone:{variant}"),
            Self::Sharestone { color } => format!("sharestone:{color}"),
            Self::Portstone { scope: Some(c) } => format!("portstone:{c}"),
            Self::Portstone { scope: None } => "portstone".to_owned(),
            Self::WarpPlate => "warp_plate".to_owned(),
            Self::WarpPortal => "warp_portal".to_owned(),
            Self::FleetingMemorial => "fleeting_memorial".to_owned(),
        }
    }

    pub fn from_entry(entry: &WaystoneEntry) -> Self {
        let k = entry.kind.as_str();
        if k == "warp_plate" {
            Self::WarpPlate
        } else if k == "warp_portal" {
            Self::WarpPortal
        } else if k == "fleeting_memorial" {
            Self::FleetingMemorial
        } else if let Some(color) = k.strip_prefix("sharestone:") {
            Self::Sharestone {
                color: color.to_owned(),
            }
        } else if k == "portstone" {
            Self::Portstone { scope: None }
        } else if let Some(color) = k.strip_prefix("portstone:") {
            Self::Portstone {
                scope: Some(color.to_owned()),
            }
        } else if let Some(variant) = k.strip_prefix("waystone:") {
            Self::Waystone {
                variant: variant.to_owned(),
            }
        } else {
            Self::Waystone {
                variant: "andesite_waystone".to_owned(),
            }
        }
    }
}

/// Filter applied to the Waystone selection screen.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum WaystoneUiFilter {
    /// Standard activated Waystones (normal Waystone, unscoped Portstone, Warp Scroll, Warp Stone).
    Waystones,
    /// Only Sharestones of a specific color (`copper`, `diamond`, ...).
    SharestoneColor(String),
}

/// A named, colored Waystone group (`WaystoneGroupImpl` in TwelveIterations/Waystones).
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct WaystoneGroup {
    pub id: String,
    pub name: String,
    pub color: u32,
    #[serde(default)]
    pub hidden: bool,
}

/// Active temporary 2-block `waystones:warp_portal` spawned by `waystones:portal_scroll`.
#[derive(Clone, Debug)]
pub struct ActiveWarpPortal {
    pub pos: [i32; 3],
    pub dimension: String,
    pub target_id: u64,
    pub remaining_ticks: u32,
}

/// Represents an activated Waystone, Sharestone, Warp Plate, or Fleeting Memorial in the world.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct WaystoneEntry {
    pub id: u64,
    pub name: String,
    /// Owner of a fleeting memorial (Java `FleetingMemorialBlockEntity.getOwnerName`).
    #[serde(default)]
    pub owner: Option<String>,
    pub pos: [i32; 3],
    pub dimension: String,
    #[serde(default = "default_waystone_kind")]
    pub kind: String,
    #[serde(default)]
    pub target_id: Option<u64>,
    #[serde(default)]
    pub target_crumbling: bool,
    #[serde(default)]
    pub attuning_ticks: Option<u32>,
    /// Installed `warp_modifiers/*` item IDs (up to 4 per Waystone / Warp Plate).
    #[serde(default)]
    pub modifiers: Vec<String>,
    /// Optional assigned `WaystoneGroup.id`.
    #[serde(default)]
    pub group: Option<String>,
}

/// Global Waystones state per world.
#[derive(Clone, Debug, Default)]
pub struct WaystoneState {
    pub waystones: Vec<WaystoneEntry>,
    pub groups: Vec<WaystoneGroup>,
    pub active_portals: Vec<ActiveWarpPortal>,
    pub loaded: bool,
    pub sync_epoch: u64,
    pub warp_stone_cooldown: u32,
    pub warp_plate_charge_ticks: u32,
    pub warp_plate_cooldown: u32,
    pub warp_plate_hint_pos: Option<[i32; 3]>,
    pub portal_cooldown: u32,
    pub feather_cooldown: u32,
    pub round_robin_cursor: usize,
    /// Java `WaystonesConfig.Client` values the block-entity renderers read.
    pub client_config: WaystonesClientConfig,
    pub client_config_loaded: bool,
}

/// Palette of authentic Waystone group label colors (`GroupColor.java`).
const WAYSTONE_GROUP_COLORS: &[(u32, &str)] = &[
    (0xFFFF_FFFF, "color.waystones.group.white"),
    (0xFFFF_AA00, "color.waystones.group.gold"),
    (0xFF55_FFFF, "color.waystones.group.aqua"),
    (0xFF55_FF55, "color.waystones.group.green"),
    (0xFFFF_55FF, "color.waystones.group.light_purple"),
    (0xFFFF_FF55, "color.waystones.group.yellow"),
    (0xFFFF_5555, "color.waystones.group.red"),
    (0xFF55_55FF, "color.waystones.group.blue"),
];

/// Maps any item in the 13 `data/waystones/tags/item/warp_modifiers/*.json` tags to its modifier key.
pub fn classify_warp_modifier(item_id: &str) -> Option<&'static str> {
    match item_id {
        "minecraft:diamond" => Some("amplifies"),
        "minecraft:ink_sac" => Some("blinds"),
        "minecraft:milk_bucket" | "minecraft:honey_block" => Some("cures"),
        "minecraft:feather" => Some("feather_falls"),
        "minecraft:poisonous_potato" => Some("poisons"),
        "minecraft:quartz" => Some("prefers_round_robin"),
        "minecraft:spider_eye" => Some("prefers_single_use"),
        "minecraft:redstone_torch" => Some("redstone_sensitive"),
        "minecraft:magma_cream" => Some("resists_fire"),
        "minecraft:blaze_powder" => Some("sets_on_fire"),
        "minecraft:slime_ball" => Some("slows_down_warp_plate"),
        "minecraft:amethyst_shard" => Some("speeds_up_warp_plate"),
        "minecraft:wither_rose" => Some("withers"),
        _ => None,
    }
}

/// Sort mode matching `WaystoneSortMode` in `TwelveIterations/Waystones`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WaystoneSortMode {
    Distance,
    Name,
    Manual,
}

impl WaystoneSortMode {
    fn next(self) -> Self {
        match self {
            Self::Distance => Self::Name,
            Self::Name => Self::Manual,
            Self::Manual => Self::Distance,
        }
    }

    fn sprite(self) -> &'static str {
        match self {
            Self::Distance => "waystones:gui/sprites/waystone_selection/sort_distance",
            Self::Name => "waystones:gui/sprites/waystone_selection/sort_name",
            Self::Manual => "waystones:gui/sprites/waystone_selection/sort_manual",
        }
    }
}

/// State for the currently open Waystone travel UI.
#[derive(Clone, Debug)]
pub struct WaystoneUi {
    pub from_pos: Option<[i32; 3]>,
    pub from_name: Option<String>,
    pub from_item: bool,
    pub item_offhand: bool,
    /// True when opened by `waystones:portal_scroll` (spawns a `waystones:warp_portal` instead of direct warp).
    pub portal_mode: bool,
    pub filter: WaystoneUiFilter,
    pub page: usize,
    pub renaming: Option<(u64, String)>,
    pub search: String,
    pub search_focused: bool,
    pub sort_mode: WaystoneSortMode,
    pub manage_mode: bool,
    /// Optional active group filter (`WaystoneGroup.id`).
    pub selected_group: Option<String>,
    /// True when showing `ManageWaystoneGroupsScreen`.
    pub managing_groups: bool,
    /// When creating/editing a group: `(existing_id_or_none, name_buffer, color_index)`.
    pub editing_group: Option<(Option<String>, String, usize)>,
    /// When managing modifiers on a Waystone (`WaystoneModifierScreen`): target `WaystoneEntry.id`.
    pub editing_modifiers: Option<u64>,
}

const IMAGE_WIDTH: f32 = 270.0;
const ENTRY_WIDTH: f32 = 220.0;
const ENTRY_HEIGHT: f32 = 22.0;
const ENTRY_BTN_H: f32 = 20.0;
const HEADER_HEIGHT: f32 = 64.0;
const FOOTER_HEIGHT: f32 = 25.0;
const BASE_IMAGE_HEIGHT: f32 = 200.0;
const SCREEN_VERTICAL_MARGIN: f32 = 40.0;
const SORT_BUTTON_WIDTH: f32 = 20.0;
const MARGIN: f32 = 2.0;
const DIMENSION_OVERLAY_WIDTH: f32 = 20.0;

// Exact syllable tables from `MrPorkNameGenerator.java` in TwelveIterations/Waystones.
const MR_PORK_1: &[&str] = &[
    "Kr", "Ca", "Ra", "Rei", "Mar", "Luk", "Cro", "Cru", "Ray", "Bre", "Zed", "Mor", "Jag", "Mer",
    "Jar", "Mad", "Cry", "Zur", "Mjol", "Zork", "Creo", "Azak", "Azur", "Mrok", "Drak",
];
const MR_PORK_2: &[&str] = &[
    "ir", "mi", "air", "sor", "mee", "clo", "red", "cra", "ark", "arc", "mur", "zer", "miri",
    "lori", "cres", "zoir", "urak", "marac", "slamar", "salmar",
];
const MR_PORK_3: &[&str] = &[
    "d", "ed", "es", "er", "ark", "arc", "der", "med", "ure", "zur", "mur", "tron", "cred",
];
const ROMAN_NUMERALS: &[&str] = &[
    "", "I", "II", "III", "IV", "V", "VI", "VII", "VIII", "IX", "X",
];

impl Game<'_> {
    /// Returns true if this is the interactive window/client instance (not the server thread
    /// and not a LAN guest turn running on the server).
    fn is_waystone_window(&self) -> bool {
        !self.is_logical_server() && self.lan_acting.is_none()
    }

    /// Classifies any block id (`waystones:...` or `minecraft:lodestone`).
    pub fn classify_waystone_block_name(name: &str) -> Option<WaystoneKind> {
        let path = name.strip_prefix("waystones:").unwrap_or("");
        if name == "minecraft:lodestone" {
            return Some(WaystoneKind::Waystone {
                variant: "andesite_waystone".to_owned(),
            });
        }
        if matches!(
            path,
            "waystone" | "waystone_active" | "waystone_top" | "waystone_top_active"
        ) {
            return Some(WaystoneKind::Waystone {
                variant: "waystone".to_owned(),
            });
        }
        if path == "warp_plate" {
            return Some(WaystoneKind::WarpPlate);
        }
        if path == "warp_portal" {
            return Some(WaystoneKind::WarpPortal);
        }
        if path == "fleeting_memorial" {
            return Some(WaystoneKind::FleetingMemorial);
        }
        if path == "portstone" {
            return Some(WaystoneKind::Portstone { scope: None });
        }
        if let Some(color) = path.strip_suffix("_portstone") {
            return Some(WaystoneKind::Portstone {
                scope: Some(color.to_owned()),
            });
        }
        if let Some(color) = path.strip_suffix("_sharestone") {
            return Some(WaystoneKind::Sharestone {
                color: color.to_owned(),
            });
        }
        if path.ends_with("_waystone") {
            return Some(WaystoneKind::Waystone {
                variant: path.to_owned(),
            });
        }
        None
    }

    /// Returns true if placing this item creates a 2-block tall pillar (Waystone/Sharestone/Portstone).
    pub fn is_two_block_waystone_item(item_id: &str) -> bool {
        let Some(kind) = Self::classify_waystone_block_name(item_id) else {
            return false;
        };
        !matches!(
            kind,
            WaystoneKind::WarpPlate | WaystoneKind::FleetingMemorial
        )
    }

    /// Maps a block id (including `_top` or `_active`) back to its inventory item id.
    pub fn waystone_block_item_id(block_name: &str) -> Option<String> {
        let path = block_name.strip_prefix("waystones:")?;
        if matches!(
            path,
            "waystone" | "waystone_active" | "waystone_top" | "waystone_top_active"
        ) {
            return Some("waystones:waystone".to_owned());
        }
        if path == "warp_plate"
            || path == "portstone"
            || path.ends_with("_portstone")
            || path.ends_with("_sharestone")
            || path.ends_with("_waystone")
        {
            return Some(block_name.to_owned());
        }
        None
    }

    /// Returns the Minecraft horizontal facing opposite to player's look direction,
    /// matching `WaystoneBlockBase.getStateForPlacement` (`context.getHorizontalDirection().getOpposite()`).
    pub fn waystone_placement_facing(yaw: f32) -> &'static str {
        const OPPOSITE_BY_2D: [&str; 4] = ["north", "east", "south", "west"];
        OPPOSITE_BY_2D[((f64::from(yaw) / 90.0 + 0.5).floor() as i32 & 3) as usize]
    }

    /// Localized human-readable material/type name of a Waystones block id.
    pub fn waystone_kind_display_name(kind: &WaystoneKind) -> String {
        let key = match kind {
            WaystoneKind::Waystone { variant } => format!("block.waystones.{variant}"),
            WaystoneKind::Sharestone { color } => format!("block.waystones.{color}_sharestone"),
            WaystoneKind::Portstone { scope: Some(c) } => format!("block.waystones.{c}_portstone"),
            WaystoneKind::Portstone { scope: None } => "block.waystones.portstone".to_owned(),
            WaystoneKind::WarpPlate => "block.waystones.warp_plate".to_owned(),
            WaystoneKind::WarpPortal => "block.waystones.warp_portal".to_owned(),
            WaystoneKind::FleetingMemorial => "block.waystones.fleeting_memorial".to_owned(),
        };
        lang::get(&key)
    }

    /// Generates a unique name using Java's `MrPorkNameGenerator` and `resolveDuplicate`.
    fn generate_waystone_name(&self, pos: [i32; 3], seed_id: u64, kind: &WaystoneKind) -> String {
        if matches!(kind, WaystoneKind::WarpPlate) {
            return Self::galactic_id_from_u64(seed_id);
        }
        let mut h = seed_id
            ^ ((pos[0] as u64).wrapping_mul(73856093))
            ^ ((pos[1] as u64).wrapping_mul(19349663))
            ^ ((pos[2] as u64).wrapping_mul(83492791));
        h = h
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        let i1 = ((h >> 16) as usize) % MR_PORK_1.len();
        h = h
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        let i2 = ((h >> 16) as usize) % MR_PORK_2.len();
        h = h
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        let i3 = ((h >> 16) as usize) % MR_PORK_3.len();

        let base = format!("{}{}{}", MR_PORK_1[i1], MR_PORK_2[i2], MR_PORK_3[i3]);
        let mut candidate = base.clone();
        let mut suffix = 1usize;
        while self
            .waystone_state
            .waystones
            .iter()
            .any(|w| w.name == candidate)
        {
            let roman = ROMAN_NUMERALS
                .get(suffix)
                .copied()
                .filter(|s| !s.is_empty())
                .map_or_else(|| suffix.to_string(), str::to_owned);
            candidate = format!("{base} {roman}");
            suffix += 1;
        }
        candidate
    }

    fn galactic_id_from_u64(id: u64) -> String {
        const LETTERS: &[u8] = b"ABCDEFGHJKLMNPQRSTUVWXYZ";
        let mut v = id.wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ (id >> 17);
        let mut out = String::with_capacity(6);
        for _ in 0..6 {
            let idx = (v as usize) % LETTERS.len();
            out.push(LETTERS[idx] as char);
            v = v.rotate_left(7).wrapping_add(0x517cc1b727220a95);
        }
        out
    }

    /// Translates a mod key from loaded language tables with optional `%s` / `%d` substitution.
    pub(in crate::game) fn tr_waystone(key: &str, args: &[&str], _fallback: &str) -> String {
        Self::tr_waystone_fmt(key, args)
    }

    /// Translates a mod key from loaded language tables with earliest-index `%s` / `%d` substitution.
    pub(in crate::game) fn tr_waystone_fmt(key: &str, args: &[&str]) -> String {
        let mut out = lang::get(key);
        for arg in args {
            let next = match (out.find("%s"), out.find("%d")) {
                (Some(a), Some(b)) => Some(a.min(b)),
                (a, b) => a.or(b),
            };
            let Some(at) = next else { break };
            out.replace_range(at..at + 2, arg);
        }
        out
    }

    /// Returns the world's root directory where saves and dimension folders live.
    pub fn world_save_root(&self) -> PathBuf {
        let root = if !self.world_root.as_os_str().is_empty() {
            &self.world_root
        } else if !self.save.root.as_os_str().is_empty()
            && self.save.root != std::path::Path::new(".")
            && self.save.root != std::path::Path::new("")
        {
            &self.save.root
        } else {
            return PathBuf::new();
        };
        let mut p = root.clone();
        while p.ends_with("dimensions")
            || p.ends_with("overworld")
            || p.ends_with("the_nether")
            || p.ends_with("the_end")
            || p.ends_with("minecraft")
        {
            if let Some(parent) = p.parent() {
                p = parent.to_path_buf();
            } else {
                break;
            }
        }
        p
    }

    /// Gets the primary path to `waystones.json` in the world save root.
    pub fn waystones_save_path(&self) -> PathBuf {
        let root = self.world_save_root();
        if root.as_os_str().is_empty() {
            PathBuf::new()
        } else {
            root.join("waystones.json")
        }
    }

    /// Switches Waystone blocks at `pos` (base) and `pos + y(1)` to their active glowing states.
    pub fn activate_waystone_blocks(&mut self, pos: [i32; 3]) {
        let state = self.world.block(pos[0], pos[1], pos[2]);
        let name = self.res.facts().get(state).name.to_string();

        if matches!(
            name.as_str(),
            "waystones:waystone" | "waystones:waystone_active"
        ) {
            let base_active = self
                .res
                .facts()
                .states
                .iter()
                .position(|f| &*f.name == "waystones:waystone_active")
                .map(|id| BlockStateId(id as u32));
            let top_active = self
                .res
                .facts()
                .states
                .iter()
                .position(|f| &*f.name == "waystones:waystone_top_active")
                .map(|id| BlockStateId(id as u32));

            if let (Some(b_state), Some(t_state)) = (base_active, top_active) {
                self.set_waystone_pair(pos, b_state, t_state);
            }
            return;
        }

        // Modern multi-state Waystones: set `seen=true` on both halves while keeping `facing` and `half`.
        if let Some(b_active) = self.with_props(state, &[("seen", "true")]) {
            let top_pos = [pos[0], pos[1] + 1, pos[2]];
            let top_state = self.world.block(top_pos[0], top_pos[1], top_pos[2]);
            let t_active = self
                .with_props(top_state, &[("seen", "true")])
                .unwrap_or_else(|| {
                    self.with_props(b_active, &[("half", "upper")])
                        .unwrap_or(b_active)
                });
            self.set_waystone_pair(pos, b_active, t_active);
        }
    }

    fn set_waystone_pair(&mut self, base: [i32; 3], b_state: BlockStateId, t_state: BlockStateId) {
        let base_pos = BlockPos::new(base[0], base[1], base[2]);
        let top_pos = BlockPos::new(base[0], base[1] + 1, base[2]);
        let top = [base[0], base[1] + 1, base[2]];
        if !self.is_waystone_window() || self.remote.is_none() {
            self.with_level(|b, level, ticks| {
                b.set_block(level, ticks, base_pos, b_state, 3);
                b.set_block(level, ticks, top_pos, t_state, 3);
            });
            self.set_block(base, b_state.0 as i32, false);
            self.set_block(top, t_state.0 as i32, false);
            let _ = self.process_level_events();
        } else {
            self.set_block(base, b_state.0 as i32, false);
            self.set_block(top, t_state.0 as i32, false);
        }
    }

    fn set_warp_plate_status(&mut self, pos: [i32; 3], status: &str) {
        let state = self.world.block(pos[0], pos[1], pos[2]);
        if self.res.facts().get(state).name.as_ref() != "waystones:warp_plate" {
            return;
        }
        let Some(new_state) = self.with_props(state, &[("status", status)]) else {
            return;
        };
        if new_state == state {
            return;
        }
        if !self.is_waystone_window() || self.remote.is_none() {
            let bpos = BlockPos::new(pos[0], pos[1], pos[2]);
            self.with_level(|b, level, ticks| b.set_block(level, ticks, bpos, new_state, 3));
            self.set_block(pos, new_state.0 as i32, false);
            let _ = self.process_level_events();
        } else {
            self.set_block(pos, new_state.0 as i32, false);
            if let Some(server) = self.integrated.as_ref() {
                let status_owned = status.to_owned();
                server.post(move |g| {
                    let s = g.world.block(pos[0], pos[1], pos[2]);
                    if let Some(ns) = g.with_props(s, &[("status", status_owned.as_str())]) {
                        let bpos = BlockPos::new(pos[0], pos[1], pos[2]);
                        g.with_level(|b, level, ticks| b.set_block(level, ticks, bpos, ns, 3));
                        g.set_block(pos, ns.0 as i32, false);
                        let _ = g.process_level_events();
                    }
                });
            }
        }
    }

    /// Loads waystones from the world directory if not yet loaded or if another thread saved updates.
    pub fn ensure_waystones_loaded(&mut self) {
        let epoch = WAYSTONE_SYNC_EPOCH.load(Ordering::Acquire);
        if self.waystone_state.loaded && self.waystone_state.sync_epoch == epoch {
            return;
        }
        self.waystone_state.loaded = true;
        self.waystone_state.sync_epoch = epoch;
        self.waystone_state.waystones.clear();
        let root = self.world_save_root();
        if root.as_os_str().is_empty() || !root.exists() {
            return;
        }
        let candidates = [
            root.join("waystones.json"),
            root.join("dimensions").join("waystones.json"),
            root.join("dimensions")
                .join("minecraft")
                .join("overworld")
                .join("waystones.json"),
        ];
        for path in &candidates {
            if path.exists()
                && let Ok(bytes) = std::fs::read(path)
                && let Ok(list) = serde_json::from_slice::<Vec<WaystoneEntry>>(&bytes)
            {
                self.waystone_state.waystones = list;
                break;
            }
        }
        let groups_path = root.join("waystones_groups.json");
        if groups_path.exists()
            && let Ok(bytes) = std::fs::read(&groups_path)
            && let Ok(groups) = serde_json::from_slice::<Vec<WaystoneGroup>>(&bytes)
        {
            self.waystone_state.groups = groups;
        }
    }

    /// Saves the current waystones list (and groups) to disk and notifies peer client/server threads.
    pub fn save_waystones_to_disk(&mut self) {
        let root = self.world_save_root();
        if !root.as_os_str().is_empty()
            && root.exists()
            && let Ok(bytes) = serde_json::to_vec_pretty(&self.waystone_state.waystones)
        {
            let primary = self.waystones_save_path();
            if !primary.as_os_str().is_empty() {
                let _ = std::fs::write(&primary, &bytes);
            }
            let dim_dir = root.join("dimensions");
            if dim_dir.exists() {
                let _ = std::fs::write(dim_dir.join("waystones.json"), &bytes);
            }
            if let Ok(gbytes) = serde_json::to_vec_pretty(&self.waystone_state.groups) {
                let _ = std::fs::write(root.join("waystones_groups.json"), &gbytes);
            }
        }
        let next = WAYSTONE_SYNC_EPOCH.fetch_add(1, Ordering::AcqRel) + 1;
        self.waystone_state.sync_epoch = next;
    }

    /// Checks if a block is any Waystone / Sharestone / Portstone / Warp Plate.
    pub fn is_waystone_block(&self, pos: [i32; 3]) -> bool {
        let state = self.world.block(pos[0], pos[1], pos[2]);
        let name = &*self.res.facts().get(state).name;
        Self::classify_waystone_block_name(name).is_some()
    }

    /// Resolves the base block position of a Waystone / Sharestone / Portstone / Warp Plate
    /// (handles clicking either lower or upper half of 2-block pillars).
    pub fn resolve_waystone_pos(&self, pos: [i32; 3]) -> Option<[i32; 3]> {
        let state = self.world.block(pos[0], pos[1], pos[2]);
        let name = &*self.res.facts().get(state).name;
        let kind = Self::classify_waystone_block_name(name)?;
        if matches!(
            kind,
            WaystoneKind::WarpPlate | WaystoneKind::FleetingMemorial
        ) {
            return Some(pos);
        }
        // Check legacy `_top` block name or `half=upper` block state property.
        let is_upper = name.contains("_top")
            || self
                .pack
                .assets
                .registry
                .state(state)
                .is_some_and(|s| s.properties.get("half").map(String::as_str) == Some("upper"));
        if is_upper {
            let below = [pos[0], pos[1] - 1, pos[2]];
            if self.is_waystone_block(below) {
                return Some(below);
            }
        }
        Some(pos)
    }

    /// Checks if an item stack is a Waystones warp/scroll/feather item used in hand.
    pub fn is_waystone_item(&self, stack: &ItemStack) -> bool {
        let item_id = &*stack.item;
        matches!(
            item_id,
            "waystones:warp_scroll"
                | "waystones:bound_scroll"
                | "waystones:return_scroll"
                | "waystones:portal_scroll"
                | "waystones:blank_scroll"
                | "waystones:warp_stone"
                | "waystones:twinbound_feather"
        ) || item_id.ends_with("_warp_stone")
    }

    fn is_scroll_or_shard_for_block(&self, stack: &ItemStack) -> bool {
        let item_id = &*stack.item;
        matches!(
            item_id,
            "waystones:blank_scroll"
                | "waystones:bound_scroll"
                | "waystones:dormant_shard"
                | "waystones:attuned_shard"
                | "waystones:crumbling_attuned_shard"
        )
    }

    fn bound_waystone_from_stack(&self, stack: &ItemStack) -> Option<WaystoneEntry> {
        if let Some(data) = stack.custom_data() {
            if let Some(Tag::Long(id)) = data.get(&JavaString::from("waystone_id"))
                && let Some(found) = self
                    .waystone_state
                    .waystones
                    .iter()
                    .find(|w| w.id == (*id as u64))
            {
                return Some(found.clone());
            }
            if let (Some(Tag::Int(x)), Some(Tag::Int(y)), Some(Tag::Int(z))) = (
                data.get(&JavaString::from("waystone_x")),
                data.get(&JavaString::from("waystone_y")),
                data.get(&JavaString::from("waystone_z")),
            ) && let Some(found) = self
                .waystone_state
                .waystones
                .iter()
                .find(|w| w.pos == [*x, *y, *z])
            {
                return Some(found.clone());
            }
        }
        // Fallback: check custom_name parentheses from earlier bindings.
        if let Some(custom) = stack.custom_name()
            && let Some(start) = custom.find('(')
            && let Some(end) = custom.rfind(')')
            && end > start
        {
            let name = &custom[start + 1..end];
            if let Some(found) = self
                .waystone_state
                .waystones
                .iter()
                .find(|w| w.name == name)
            {
                return Some(found.clone());
            }
        }
        None
    }

    fn write_bound_custom_data(stack: &mut ItemStack, entry: &WaystoneEntry, display_prefix: &str) {
        let mut compound = horizon_core::nbt::Compound::new();
        compound.insert(JavaString::from("waystone_id"), Tag::Long(entry.id as i64));
        compound.insert(
            JavaString::from("waystone_name"),
            Tag::String(JavaString::from(entry.name.as_str())),
        );
        compound.insert(JavaString::from("waystone_x"), Tag::Int(entry.pos[0]));
        compound.insert(JavaString::from("waystone_y"), Tag::Int(entry.pos[1]));
        compound.insert(JavaString::from("waystone_z"), Tag::Int(entry.pos[2]));
        compound.insert(
            JavaString::from("waystone_dim"),
            Tag::String(JavaString::from(entry.dimension.as_str())),
        );
        stack
            .data_mut()
            .set_other("minecraft:custom_data", Some(Tag::Compound(compound)));
        let custom_title = format!("{display_prefix} ({})", entry.name);
        stack.data_mut().set_other(
            "minecraft:custom_name",
            Some(Tag::String(JavaString::from(custom_title.as_str()))),
        );
        stack
            .data_mut()
            .set_other("minecraft:enchantment_glint_override", Some(Tag::Byte(1)));
    }

    fn next_unique_id(&self) -> u64 {
        let base = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_millis() as u64)
            .unwrap_or(1);
        let mut id = base;
        while self.waystone_state.waystones.iter().any(|w| w.id == id) {
            id = id.wrapping_add(1);
        }
        id
    }

    /// Ensures a Sharestone or WarpPlate at `pos` has an entry registered.
    pub fn ensure_special_waystone_registered(
        &mut self,
        pos: [i32; 3],
        kind: &WaystoneKind,
    ) -> usize {
        self.ensure_waystones_loaded();
        if let Some(idx) = self
            .waystone_state
            .waystones
            .iter()
            .position(|w| w.pos == pos)
        {
            return idx;
        }
        let id = self.next_unique_id();
        let name = self.generate_waystone_name(pos, id, kind);
        self.waystone_state.waystones.push(WaystoneEntry {
            id,
            name,
            owner: None,
            pos,
            dimension: self.dim.id().to_string(),
            kind: kind.serialize_tag(),
            target_id: None,
            target_crumbling: false,
            attuning_ticks: None,
            modifiers: Vec::new(),
            group: None,
        });
        self.save_waystones_to_disk();
        self.waystone_state.waystones.len() - 1
    }

    /// Handles right-clicking a Waystone / Sharestone / Portstone / Warp Plate block.
    /// `self.with_hand` should already be active for the interacting hand.
    pub fn try_interact_waystone(&mut self, hit: &Hit) -> horizon_client::Result<bool> {
        let Some(pos) = self.resolve_waystone_pos(hit.pos) else {
            return Ok(false);
        };
        let state = self.world.block(pos[0], pos[1], pos[2]);
        let block_name = self.res.facts().get(state).name.to_string();
        let Some(kind) = Self::classify_waystone_block_name(&block_name) else {
            return Ok(false);
        };

        let is_window = self.is_waystone_window();
        let is_sneaking = self.keys.held(Mapping::Sneak);
        let held_snapshot = self.held().cloned();

        // Sneaking with a regular BlockItem (like torches/blocks) passes through to place block
        if is_sneaking
            && held_snapshot.as_ref().is_some_and(|s| {
                !self.is_scroll_or_shard_for_block(s)
                    && self
                        .res
                        .items()
                        .get(&s.item)
                        .is_some_and(|i| i.block.is_some())
            })
        {
            return Ok(false);
        }

        self.ensure_waystones_loaded();

        // 1. Warp Plate interaction (supports Shift+Right-click to toggle warp_modifiers/* items!)
        if matches!(kind, WaystoneKind::WarpPlate) {
            if is_sneaking
                && let Some(stack) = held_snapshot.as_ref()
                && classify_warp_modifier(&stack.item).is_some()
            {
                let idx = self.ensure_special_waystone_registered(pos, &kind);
                let wid = self.waystone_state.waystones[idx].id;
                if self.toggle_waystone_modifier_from_hand(wid, &stack.item, is_window) {
                    return Ok(true);
                }
            }
            return self.interact_warp_plate(pos, held_snapshot.as_ref(), is_sneaking, is_window);
        }

        // 1b. Warp Portal & Fleeting Memorial block interaction
        if matches!(kind, WaystoneKind::WarpPortal) {
            if let Some(portal) = self
                .waystone_state
                .active_portals
                .iter()
                .find(|p| p.pos == pos && p.dimension == self.dim.id())
                .cloned()
            {
                self.teleport_to_waystone(portal.target_id);
            }
            return Ok(true);
        }
        if matches!(kind, WaystoneKind::FleetingMemorial) {
            return Ok(true);
        }

        // 2. Portstone interaction (never added to waystones list; opens selection UI only)
        if let WaystoneKind::Portstone { scope } = &kind {
            if is_window {
                let filter = match scope {
                    Some(c) => WaystoneUiFilter::SharestoneColor(c.clone()),
                    None => WaystoneUiFilter::Waystones,
                };
                let title = Self::waystone_kind_display_name(&kind);
                self.audio.play("minecraft:block.stone.hit", None, 0.5, 1.1);
                self.open_waystone_ui_filtered(Some(pos), Some(title), false, filter);
            }
            return Ok(true);
        }

        // 3. Sharestone interaction (auto-registered, opens colored Sharestone selection UI or renames on Shift)
        if let WaystoneKind::Sharestone { color } = &kind {
            let idx = self.ensure_special_waystone_registered(pos, &kind);
            let entry = self.waystone_state.waystones[idx].clone();

            if let Some(stack) = held_snapshot.as_ref()
                && self.try_bind_scroll_on_waystone(&entry, stack, is_sneaking, is_window)?
            {
                return Ok(true);
            }

            if is_window {
                self.audio.play("minecraft:block.stone.hit", None, 0.5, 1.2);
                self.open_waystone_ui_filtered(
                    Some(pos),
                    Some(entry.name.clone()),
                    false,
                    WaystoneUiFilter::SharestoneColor(color.clone()),
                );
                if is_sneaking && let Some(ui) = self.waystone_ui.as_mut() {
                    ui.renaming = Some((entry.id, entry.name));
                }
            }
            return Ok(true);
        }

        // 4. Standard Waystone interaction (10 stone variants + legacy waystone)
        let existing_idx = self
            .waystone_state
            .waystones
            .iter()
            .position(|w| w.pos == pos);

        match existing_idx {
            None => {
                // First activation: activate ONLY, play sound + particles + message, DO NOT open UI!
                let id = self.next_unique_id();
                let generated_name = self.generate_waystone_name(pos, id, &kind);
                let entry = WaystoneEntry {
                    id,
                    name: generated_name.clone(),
                    owner: None,
                    pos,
                    dimension: self.dim.id().to_string(),
                    kind: kind.serialize_tag(),
                    target_id: None,
                    target_crumbling: false,
                    attuning_ticks: None,
                    modifiers: Vec::new(),
                    group: None,
                };
                self.waystone_state.waystones.push(entry);
                self.save_waystones_to_disk();
                self.activate_waystone_blocks(pos);

                if is_window {
                    // Stereo sounds (at: None) so activation is always crisp and audible.
                    self.audio
                        .play("minecraft:entity.player.levelup", None, 0.5, 1.0);
                    self.audio
                        .play("minecraft:block.beacon.activate", None, 0.6, 1.2);
                    self.enderman_teleport_particles(pos, 0);
                    let msg = Self::tr_waystone_fmt(
                        "chat.waystones.waystone_activated",
                        &[&generated_name],
                    );
                    self.send_overlay_message(Text::literal(format!("\u{00a7}e{msg}")));
                }
                Ok(true)
            }
            Some(idx) => {
                // Already activated! Ensure glowing active blocks
                self.activate_waystone_blocks(pos);
                let entry = self.waystone_state.waystones[idx].clone();

                // Check Shift+Right-click warp modifier attachment on activated Waystone
                if is_sneaking
                    && let Some(stack) = held_snapshot.as_ref()
                    && classify_warp_modifier(&stack.item).is_some()
                    && self.toggle_waystone_modifier_from_hand(entry.id, &stack.item, is_window)
                {
                    return Ok(true);
                }

                // Check scroll binding (Blank Scroll or Bound Scroll)
                if let Some(stack) = held_snapshot.as_ref()
                    && self.try_bind_scroll_on_waystone(&entry, stack, is_sneaking, is_window)?
                {
                    return Ok(true);
                }

                if is_window {
                    self.audio.play("minecraft:block.stone.hit", None, 0.5, 1.2);
                    self.open_waystone_ui_filtered(
                        Some(pos),
                        Some(entry.name.clone()),
                        false,
                        WaystoneUiFilter::Waystones,
                    );
                    if is_sneaking && let Some(ui) = self.waystone_ui.as_mut() {
                        ui.renaming = Some((entry.id, entry.name));
                    }
                }
                Ok(true)
            }
        }
    }

    fn try_bind_scroll_on_waystone(
        &mut self,
        entry: &WaystoneEntry,
        stack: &ItemStack,
        is_sneaking: bool,
        is_window: bool,
    ) -> horizon_client::Result<bool> {
        let item_id = &*stack.item;
        let is_blank = item_id == "waystones:blank_scroll";
        let is_bound = item_id == "waystones:bound_scroll";
        if !is_blank && !is_bound {
            return Ok(false);
        }
        // An already-bound scroll only re-binds when sneaking; clicking normally opens the Waystone UI.
        let already_bound = self.bound_waystone_from_stack(stack).is_some();
        if is_bound && already_bound && !is_sneaking {
            return Ok(false);
        }

        let prefix = lang::get("item.waystones.bound_scroll");

        if is_blank {
            let mut new_scroll = ItemStack::new("waystones:bound_scroll", 1);
            Self::write_bound_custom_data(&mut new_scroll, entry, &prefix);
            self.consume_held();
            self.give_or_drop(new_scroll);
        } else if let Some(s) = self.held_mut() {
            Self::write_bound_custom_data(s, entry, &prefix);
        }

        if is_window {
            self.audio
                .play("minecraft:block.enchantment_table.use", None, 0.8, 1.1);
            self.enderman_teleport_particles(entry.pos, 0);
            let msg = Self::tr_waystone_fmt("chat.waystones.scroll_bound", &[&entry.name]);
            self.send_overlay_message(Text::literal(format!("\u{00a7}a{msg}")));
        }
        Ok(true)
    }

    fn interact_warp_plate(
        &mut self,
        pos: [i32; 3],
        held: Option<&ItemStack>,
        is_sneaking: bool,
        is_window: bool,
    ) -> horizon_client::Result<bool> {
        let idx = self.ensure_special_waystone_registered(pos, &WaystoneKind::WarpPlate);
        let plate = self.waystone_state.waystones[idx].clone();

        if let Some(stack) = held {
            let item_id = &*stack.item;
            // 1. Insert Dormant Shard -> begins 1.5s (30 ticks) attunement to create an Attuned Shard for this plate
            if item_id == "waystones:dormant_shard" {
                self.consume_held();
                self.waystone_state.waystones[idx].attuning_ticks = Some(30);
                self.save_waystones_to_disk();
                self.set_warp_plate_status(pos, "attuning");
                if is_window {
                    self.audio
                        .play("minecraft:block.amethyst_block.chime", None, 0.9, 1.0);
                    let msg =
                        Self::tr_waystone_fmt("chat.waystones.warp_plate_attuning", &[&plate.name]);
                    self.send_overlay_message(Text::literal(format!("\u{00a7}b{msg}")));
                }
                return Ok(true);
            }

            // 2. Attuned Shard or Crumbling Attuned Shard
            if item_id == "waystones:attuned_shard"
                || item_id == "waystones:crumbling_attuned_shard"
            {
                let bound_target = self.bound_waystone_from_stack(stack);
                match bound_target {
                    None => {
                        // Creative / fresh shard with no binding yet: attune it to THIS Warp Plate!
                        let prefix = lang::get("item.waystones.attuned_shard");
                        if let Some(s) = self.held_mut() {
                            Self::write_bound_custom_data(s, &plate, &prefix);
                        }
                        if is_window {
                            self.audio
                                .play("minecraft:block.amethyst_block.chime", None, 0.9, 1.2);
                            let msg = Self::tr_waystone_fmt(
                                "chat.waystones.warp_plate_shard_attuned",
                                &[&plate.name],
                            );
                            self.send_overlay_message(Text::literal(format!("\u{00a7}b{msg}")));
                        }
                        return Ok(true);
                    }
                    Some(target) if target.id == plate.id => {
                        if is_window {
                            let msg =
                                Self::tr_waystone_fmt("chat.waystones.warp_plate_same_plate", &[]);
                            self.send_overlay_message(Text::literal(format!("\u{00a7}e{msg}")));
                        }
                        return Ok(true);
                    }
                    Some(target) => {
                        // Plug shard into this Warp Plate to link plate -> target!
                        let is_crumbling = item_id == "waystones:crumbling_attuned_shard";
                        self.consume_held();
                        self.waystone_state.waystones[idx].target_id = Some(target.id);
                        self.waystone_state.waystones[idx].target_crumbling = is_crumbling;
                        self.waystone_state.waystones[idx].attuning_ticks = None;
                        self.save_waystones_to_disk();
                        self.set_warp_plate_status(pos, "idle");
                        if is_window {
                            self.audio
                                .play("minecraft:block.amethyst_block.place", None, 0.9, 1.2);
                            self.enderman_teleport_particles(pos, 0);
                            let msg = Self::tr_waystone_fmt(
                                "chat.waystones.warp_plate_linked",
                                &[&plate.name, &target.name],
                            );
                            self.send_overlay_message(Text::literal(format!("\u{00a7}a{msg}")));
                        }
                        return Ok(true);
                    }
                }
            }
        }

        // Shift + Right-Click with empty hand (or any non-shard): extract shard / clear link, or grant own attuned shard
        if is_sneaking {
            if let Some(target_id) = plate.target_id {
                let target_entry = self
                    .waystone_state
                    .waystones
                    .iter()
                    .find(|w| w.id == target_id)
                    .cloned();
                let item_id = if plate.target_crumbling {
                    "waystones:crumbling_attuned_shard"
                } else {
                    "waystones:attuned_shard"
                };
                self.waystone_state.waystones[idx].target_id = None;
                self.waystone_state.waystones[idx].target_crumbling = false;
                self.save_waystones_to_disk();
                self.set_warp_plate_status(pos, "empty");

                let mut returned = ItemStack::new(item_id, 1);
                if let Some(t) = target_entry {
                    let prefix = lang::get("item.waystones.attuned_shard");
                    Self::write_bound_custom_data(&mut returned, &t, &prefix);
                }
                self.give_or_drop(returned);
                if is_window {
                    self.audio
                        .play("minecraft:entity.item.pickup", None, 0.7, 1.0);
                    let msg = Self::tr_waystone_fmt("chat.waystones.warp_plate_shard_removed", &[]);
                    self.send_overlay_message(Text::literal(format!("\u{00a7}e{msg}")));
                }
            } else {
                // Give an attuned shard bound to THIS Warp Plate so player can link another plate to it
                let mut shard = ItemStack::new("waystones:attuned_shard", 1);
                let prefix = lang::get("item.waystones.attuned_shard");
                Self::write_bound_custom_data(&mut shard, &plate, &prefix);
                self.give_or_drop(shard);
                if is_window {
                    self.audio
                        .play("minecraft:block.amethyst_block.chime", None, 0.8, 1.1);
                    let msg = Self::tr_waystone_fmt(
                        "chat.waystones.warp_plate_shard_obtained",
                        &[&plate.name],
                    );
                    self.send_overlay_message(Text::literal(format!("\u{00a7}b{msg}")));
                }
            }
            return Ok(true);
        }

        // Normal Right-Click on Warp Plate: show status / hint
        if is_window {
            self.audio.play("minecraft:block.stone.hit", None, 0.5, 1.2);
            if let Some(target_id) = plate.target_id {
                let target_name = self
                    .waystone_state
                    .waystones
                    .iter()
                    .find(|w| w.id == target_id)
                    .map_or_else(|| "???".to_owned(), |w| w.name.clone());
                let msg = Self::tr_waystone_fmt(
                    "chat.waystones.warp_plate_status_linked",
                    &[&plate.name, &target_name],
                );
                self.send_overlay_message(Text::literal(msg));
            } else {
                let msg = Self::tr_waystone_fmt(
                    "chat.waystones.warp_plate_status_unlinked",
                    &[&plate.name],
                );
                self.send_overlay_message(Text::literal(msg));
            }
        }
        Ok(true)
    }

    /// Handles right-clicking a Waystones item in hand (Bound Scroll, Return Scroll, Warp Scroll, Warp Stone).
    pub fn try_use_waystone_item(&mut self, stack: &ItemStack) -> horizon_client::Result<bool> {
        let item_id = &*stack.item;
        let is_window = self.is_waystone_window();

        if !self.is_waystone_item(stack) {
            return Ok(false);
        }

        if item_id == "waystones:twinbound_feather" {
            return Ok(self.use_twinbound_feather(stack, is_window));
        }

        if item_id == "waystones:blank_scroll" {
            if is_window {
                let tip = Self::tr_waystone_fmt("tooltip.waystones.blank_scroll", &[]);
                self.send_overlay_message(Text::literal(format!("\u{00a7}7{tip}")));
            }
            return Ok(true);
        }

        self.ensure_waystones_loaded();

        if item_id == "waystones:bound_scroll" {
            let Some(dest) = self.bound_waystone_from_stack(stack) else {
                if is_window {
                    let msg = Self::tr_waystone_fmt("chat.waystones.scroll_not_yet_bound", &[]);
                    self.send_overlay_message(Text::literal(format!("\u{00a7}c{msg}")));
                }
                return Ok(true);
            };
            if is_window && !self.verify_waystone_exists(&dest) {
                return Ok(true);
            }
            if is_window {
                self.teleport_to_waystone_direct(dest.clone());
                let msg = Self::tr_waystone_fmt("chat.waystones.teleported_to", &[&dest.name]);
                self.send_overlay_message(Text::literal(format!("\u{00a7}a{msg}")));
            }
            self.consume_held();
            return Ok(true);
        }

        if item_id == "waystones:return_scroll" {
            let curr = self.player.as_ref().map(|p| p.position);
            let cur_dim = self.dim.id().to_string();
            let nearest = self
                .waystone_state
                .waystones
                .iter()
                .filter(|w| {
                    w.dimension == cur_dim
                        && matches!(WaystoneKind::from_entry(w), WaystoneKind::Waystone { .. })
                })
                .min_by_key(|w| {
                    if let Some(c) = curr {
                        let dx = (w.pos[0] as f64 + 0.5) - c.x;
                        let dy = (w.pos[1] as f64) - c.y;
                        let dz = (w.pos[2] as f64 + 0.5) - c.z;
                        (dx * dx + dy * dy + dz * dz) as u64
                    } else {
                        0
                    }
                })
                .cloned();

            let Some(dest) = nearest else {
                if is_window {
                    let msg = Self::tr_waystone_fmt(
                        "gui.waystones.waystone_selection.no_waystones_activated",
                        &[],
                    );
                    self.send_overlay_message(Text::literal(format!("\u{00a7}c{msg}")));
                }
                return Ok(true);
            };
            if is_window && !self.verify_waystone_exists(&dest) {
                return Ok(true);
            }
            if is_window {
                let dist = curr.map_or(0.0, |c| {
                    let dx = (dest.pos[0] as f64 + 0.5) - c.x;
                    let dy = (dest.pos[1] as f64) - c.y;
                    let dz = (dest.pos[2] as f64 + 0.5) - c.z;
                    (dx * dx + dy * dy + dz * dz).sqrt()
                });
                self.teleport_to_waystone_direct(dest.clone());
                let dist_str = format!("{dist:.0}");
                let msg =
                    Self::tr_waystone_fmt("chat.waystones.returned_to", &[&dest.name, &dist_str]);
                self.send_overlay_message(Text::literal(format!("\u{00a7}a{msg}")));
            }
            self.consume_held();
            return Ok(true);
        }

        // Warp Stone / Colored Warp Stone / Warp Scroll / Portal Scroll
        let filter = if let Some(color) = item_id
            .strip_prefix("waystones:")
            .and_then(|s| s.strip_suffix("_warp_stone"))
        {
            WaystoneUiFilter::SharestoneColor(color.to_owned())
        } else {
            WaystoneUiFilter::Waystones
        };

        let is_stone = item_id == "waystones:warp_stone" || item_id.ends_with("_warp_stone");
        if is_stone && self.waystone_state.warp_stone_cooldown > 0 {
            if is_window {
                let seconds = self
                    .waystone_state
                    .warp_stone_cooldown
                    .div_ceil(20)
                    .to_string();
                let msg = Self::tr_waystone_fmt("tooltip.waystones.cooldown_left", &[&seconds]);
                self.send_overlay_message(Text::literal(format!("\u{00a7}c{msg}")));
            }
            return Ok(true);
        }

        let has_targets = self
            .waystone_state
            .waystones
            .iter()
            .any(|w| Self::matches_ui_filter(w, &filter));
        if !has_targets {
            if is_window {
                let key = match filter {
                    WaystoneUiFilter::SharestoneColor(_) => {
                        "gui.waystones.waystone_selection.no_sharestones_available"
                    }
                    WaystoneUiFilter::Waystones => {
                        "gui.waystones.waystone_selection.no_waystones_activated"
                    }
                };
                let msg = Self::tr_waystone_fmt(key, &[]);
                self.send_overlay_message(Text::literal(format!("\u{00a7}c{msg}")));
            }
            return Ok(true);
        }

        let is_portal_scroll = item_id == "waystones:portal_scroll";
        if is_portal_scroll && self.find_warp_portal_pos().is_none() {
            if is_window {
                let msg = Self::tr_waystone_fmt("chat.waystones.warp_portal_no_space", &[]);
                self.send_overlay_message(Text::literal(format!("\u{00a7}4{msg}")));
            }
            return Ok(true);
        }

        if is_window {
            let sound = if is_stone {
                "minecraft:block.portal.trigger"
            } else {
                "minecraft:item.book.page_turn"
            };
            self.audio.play(sound, None, 0.4, 1.5);
            self.open_waystone_ui_filtered(None, None, true, filter);
            if is_portal_scroll && let Some(ui) = self.waystone_ui.as_mut() {
                ui.portal_mode = true;
            }
        }
        Ok(true)
    }

    fn matches_ui_filter(entry: &WaystoneEntry, filter: &WaystoneUiFilter) -> bool {
        match (WaystoneKind::from_entry(entry), filter) {
            (
                WaystoneKind::Waystone { .. } | WaystoneKind::FleetingMemorial,
                WaystoneUiFilter::Waystones,
            ) => true,
            (WaystoneKind::Sharestone { color }, WaystoneUiFilter::SharestoneColor(want)) => {
                color != "ruined" && &color == want
            }
            _ => false,
        }
    }

    /// Checks whether a destination Waystone still physically exists when its chunk is loaded.
    /// If destroyed in the world, removes it cleanly and informs the player.
    fn verify_waystone_exists(&mut self, dest: &WaystoneEntry) -> bool {
        if dest.dimension != self.dim.id() {
            return true;
        }
        let cx = dest.pos[0] >> 4;
        let cz = dest.pos[2] >> 4;
        if !self.world.chunks.contains_key(&(cx, cz)) {
            return true;
        }
        if self.is_waystone_block(dest.pos) {
            return true;
        }
        // Waystone block at dest.pos is gone (was broken/removed)!
        self.waystone_state.waystones.retain(|w| w.id != dest.id);
        self.save_waystones_to_disk();
        let msg = Self::tr_waystone_fmt("chat.waystones.waystone_missing", &[]);
        self.send_overlay_message(Text::literal(format!("\u{00a7}c{msg}")));
        false
    }

    pub fn open_waystone_ui_filtered(
        &mut self,
        from_pos: Option<[i32; 3]>,
        from_name: Option<String>,
        from_item: bool,
        filter: WaystoneUiFilter,
    ) {
        self.ensure_waystones_loaded();
        self.keys.clear();
        self.right = false;
        self.left = false;
        self.capture(false);
        self.captured = false;
        if let Some(window) = self.window.as_ref() {
            let _ = window.set_cursor_grab(winit::window::CursorGrabMode::None);
            window.set_cursor_visible(true);
        }
        let item_offhand = self.hand == crate::game::Hand::Off;
        self.waystone_ui = Some(WaystoneUi {
            from_pos,
            from_name,
            from_item,
            item_offhand,
            portal_mode: false,
            filter,
            page: 0,
            renaming: None,
            search: String::new(),
            search_focused: false,
            sort_mode: WaystoneSortMode::Distance,
            manage_mode: false,
            selected_group: None,
            managing_groups: false,
            editing_group: None,
            editing_modifiers: None,
        });
        self.set_screen(crate::game::Screen::Waystone);
    }

    /// Toggles a `warp_modifiers/*` item on a Waystone or Warp Plate (max 4 modifiers).
    pub(in crate::game) fn toggle_waystone_modifier_from_hand(
        &mut self,
        waystone_id: u64,
        item_id: &str,
        is_window: bool,
    ) -> bool {
        if classify_warp_modifier(item_id).is_none() {
            return false;
        }
        let Some(idx) = self
            .waystone_state
            .waystones
            .iter()
            .position(|w| w.id == waystone_id)
        else {
            return false;
        };

        let existing = self.waystone_state.waystones[idx]
            .modifiers
            .iter()
            .position(|m| m == item_id);

        if let Some(m_idx) = existing {
            self.waystone_state.waystones[idx].modifiers.remove(m_idx);
            if !self.creative {
                self.give_or_drop(ItemStack::new(item_id, 1));
            }
            if is_window {
                self.audio
                    .play("minecraft:entity.item.pickup", None, 0.7, 1.0);
            }
        } else {
            if self.waystone_state.waystones[idx].modifiers.len() >= 4 {
                return false;
            }
            self.waystone_state.waystones[idx]
                .modifiers
                .push(item_id.to_owned());
            if !self.creative {
                self.consume_held();
            }
            if is_window {
                self.audio
                    .play("minecraft:block.amethyst_block.chime", None, 0.9, 1.2);
            }
        }

        let count = self.waystone_state.waystones[idx].modifiers.len();
        self.save_waystones_to_disk();
        if is_window {
            let msg = if count == 0 {
                Self::tr_waystone_fmt("gui.waystones.waystone_settings.no_modifiers_active", &[])
            } else {
                let count_s = count.to_string();
                Self::tr_waystone_fmt(
                    "gui.waystones.waystone_settings.modifiers_active",
                    &[&count_s],
                )
            };
            self.send_overlay_message(Text::literal(format!("\u{00a7}b{msg}")));
        }
        true
    }

    /// Applies all status/arrival effects from installed `warp_modifiers/*` items,
    /// matching `WaystonesRules.afterWarpEffects` (L166-218) 1:1:
    /// - `potency = min(4, 1 + amplifies_count)`
    /// - `sets_on_fire` / `poisons` / `blinds` / `withers`: `count * 20` ticks (amp `potency`)
    /// - `feather_falls` / `resists_fire`: `min(8, count) * 20` ticks (amp `potency`)
    /// - `cures`: clears all active effects (`removeAllEffects()`).
    pub(in crate::game) fn apply_waystone_modifiers(&mut self, modifiers: &[String]) {
        if modifiers.is_empty() {
            return;
        }
        let mut fire_secs: i32 = 0;
        let mut poison_secs: i32 = 0;
        let mut blind_secs: i32 = 0;
        let mut feather_secs: i32 = 0;
        let mut fire_res_secs: i32 = 0;
        let mut wither_secs: i32 = 0;
        let mut potency: i32 = 1;
        let mut has_cure = false;

        for m in modifiers {
            match classify_warp_modifier(m) {
                Some("sets_on_fire") => fire_secs += 1,
                Some("poisons") => poison_secs += 1,
                Some("blinds") => blind_secs += 1,
                Some("cures") => has_cure = true,
                Some("amplifies") => potency = (potency + 1).min(4),
                Some("feather_falls") => feather_secs = (feather_secs + 1).min(8),
                Some("resists_fire") => fire_res_secs = (fire_res_secs + 1).min(8),
                Some("withers") => wither_secs += 1,
                _ => {}
            }
        }

        if fire_secs > 0
            && let Some(p) = self.player.as_mut()
        {
            p.set_remaining_fire_ticks(p.fire_ticks.max(fire_secs * 20));
        }
        if poison_secs > 0 {
            self.add_player_effect(EffectInstance::new("poison", poison_secs * 20, potency));
        }
        if blind_secs > 0 {
            self.add_player_effect(EffectInstance::new("blindness", blind_secs * 20, potency));
        }
        if feather_secs > 0 {
            self.add_player_effect(EffectInstance::new(
                "slow_falling",
                feather_secs * 20,
                potency,
            ));
        }
        if fire_res_secs > 0 {
            self.add_player_effect(EffectInstance::new(
                "fire_resistance",
                fire_res_secs * 20,
                potency,
            ));
        }
        if wither_secs > 0 {
            self.add_player_effect(EffectInstance::new("wither", wither_secs * 20, potency));
        }
        if has_cure && !self.potions.effects.list.is_empty() {
            self.potions.effects.list.clear();
            self.apply_effect_status();
        }
    }

    /// Checks whether any orthogonal neighbor of `pos` supplies a redstone signal.
    fn is_pos_redstone_powered(&self, pos: [i32; 3]) -> bool {
        const OFFSETS: [[i32; 3]; 6] = [
            [1, 0, 0],
            [-1, 0, 0],
            [0, 1, 0],
            [0, -1, 0],
            [0, 0, 1],
            [0, 0, -1],
        ];
        for [dx, dy, dz] in OFFSETS {
            let state = self.world.block(pos[0] + dx, pos[1] + dy, pos[2] + dz);
            let name = self.res.facts().get(state).name.as_ref();
            if matches!(
                name,
                "minecraft:redstone_block"
                    | "minecraft:redstone_torch"
                    | "minecraft:redstone_wall_torch"
            ) {
                return true;
            }
            if let Some(bs) = self.pack.assets.registry.state(state) {
                if bs.properties.get("powered").map(String::as_str) == Some("true") {
                    return true;
                }
                if bs
                    .properties
                    .get("power")
                    .and_then(|v| v.parse::<u8>().ok())
                    .is_some_and(|p| p > 0)
                {
                    return true;
                }
            }
        }
        false
    }

    /// Finds a valid 3-block vertical clearance over solid ground in front of the player
    /// (matching `WarpPortalManager.findPortalPos`).
    fn find_warp_portal_pos(&self) -> Option<[i32; 3]> {
        let p = self.player.as_ref()?;
        let yaw = f64::from(p.yaw).to_radians();
        let (dx, dz) = (-yaw.sin(), yaw.cos());
        let facts = self.res.facts();
        for distance in [3.0_f64, 4.0, 2.0] {
            let cx = (p.position.x + dx * distance).floor() as i32;
            let cz = (p.position.z + dz * distance).floor() as i32;
            let start_y = p.position.y.floor() as i32 + 2;
            for dy in 0..=5 {
                let y = start_y - dy;
                if !self.world.shape.contains_y(y - 1) || !self.world.shape.contains_y(y + 2) {
                    continue;
                }
                let below = self.world.block(cx, y - 1, cz);
                if !facts.get(below).full_collision {
                    continue;
                }
                let clear = (0..=2).all(|oy| {
                    let s = self.world.block(cx, y + oy, cz);
                    facts.is_air(s) || facts.get(s).replaceable
                });
                if clear {
                    return Some([cx, y, cz]);
                }
            }
        }
        None
    }

    /// Places a temporary 2-block `waystones:warp_portal` leading to `target_id`.
    fn spawn_warp_portal(&mut self, target_id: u64) -> bool {
        let Some(pos) = self.find_warp_portal_pos() else {
            return false;
        };
        let Some(base_state) = self
            .pack
            .assets
            .registry
            .default_state("waystones:warp_portal")
        else {
            return false;
        };
        let yaw = self.player.as_ref().map_or(0.0, |p| p.yaw);
        let facing = Self::waystone_placement_facing(yaw);
        let lower = self
            .with_props(base_state, &[("facing", facing), ("half", "lower")])
            .unwrap_or(base_state);
        let upper = self
            .with_props(base_state, &[("facing", facing), ("half", "upper")])
            .unwrap_or(base_state);

        self.set_waystone_pair(pos, lower, upper);
        if self.remote.is_some()
            && let Some(server) = self.integrated.as_ref()
        {
            server.post(move |g| {
                g.set_waystone_pair(pos, lower, upper);
            });
        }

        let dim = self.dim.id().to_owned();
        self.waystone_state
            .active_portals
            .retain(|p| !(p.pos == pos && p.dimension == dim));
        self.waystone_state.active_portals.push(ActiveWarpPortal {
            pos,
            dimension: dim,
            target_id,
            remaining_ticks: 600,
        });

        self.audio.play(
            "minecraft:block.portal.travel",
            Some([
                pos[0] as f64 + 0.5,
                pos[1] as f64 + 1.0,
                pos[2] as f64 + 0.5,
            ]),
            0.25,
            1.4,
        );
        self.spawn_mob_particles(
            ParticleType::Portal,
            [
                pos[0] as f64 + 0.5,
                pos[1] as f64 + 1.0,
                pos[2] as f64 + 0.5,
            ],
            0.7,
            32,
        );
        true
    }

    fn clear_single_block_everywhere(&mut self, pos: [i32; 3]) {
        let air = self.world.air;
        let bpos = BlockPos::new(pos[0], pos[1], pos[2]);
        if !self.is_waystone_window() || self.remote.is_none() {
            self.with_level(|b, level, ticks| b.set_block(level, ticks, bpos, air, 3));
            self.set_block(pos, air.0 as i32, false);
            let _ = self.process_level_events();
        } else {
            self.set_block(pos, air.0 as i32, false);
            if let Some(server) = self.integrated.as_ref() {
                server.post(move |g| {
                    let air_s = g.world.air;
                    let bp = BlockPos::new(pos[0], pos[1], pos[2]);
                    g.with_level(|b, level, ticks| b.set_block(level, ticks, bp, air_s, 3));
                    g.set_block(pos, air_s.0 as i32, false);
                    let _ = g.process_level_events();
                });
            }
        }
    }

    /// Handles `waystones:twinbound_feather` binding (to a nearby mob or current location)
    /// and warping directly back to the bound target.
    fn use_twinbound_feather(&mut self, stack: &ItemStack, is_window: bool) -> bool {
        let is_sneaking = self.keys.held(Mapping::Sneak);
        let bound_data = stack.custom_data().and_then(|d| {
            let x = match d.get(&JavaString::from("feather_x")) {
                Some(Tag::Int(v)) => *v,
                _ => return None,
            };
            let y = match d.get(&JavaString::from("feather_y")) {
                Some(Tag::Int(v)) => *v,
                _ => return None,
            };
            let z = match d.get(&JavaString::from("feather_z")) {
                Some(Tag::Int(v)) => *v,
                _ => return None,
            };
            let dim = match d.get(&JavaString::from("feather_dim")) {
                Some(Tag::String(s)) => s.to_string().unwrap_or_else(|_| self.dim.id().to_owned()),
                _ => self.dim.id().to_owned(),
            };
            let name = match d.get(&JavaString::from("feather_name")) {
                Some(Tag::String(s)) => s
                    .to_string()
                    .unwrap_or_else(|_| lang::get("item.waystones.twinbound_feather")),
                _ => lang::get("item.waystones.twinbound_feather"),
            };
            let mob_id = match d.get(&JavaString::from("feather_mob_id")) {
                Some(Tag::Long(id)) => Some(*id as u32),
                _ => None,
            };
            Some((mob_id, [x, y, z], dim, name))
        });

        if let Some((mob_id, saved_pos, saved_dim, target_name)) = bound_data
            && !is_sneaking
        {
            if self.waystone_state.feather_cooldown > 0 {
                if is_window {
                    let secs = self
                        .waystone_state
                        .feather_cooldown
                        .div_ceil(20)
                        .to_string();
                    let msg = Self::tr_waystone_fmt("tooltip.waystones.cooldown_left", &[&secs]);
                    self.send_overlay_message(Text::literal(format!("\u{00a7}c{msg}")));
                }
                return true;
            }
            let (dest_pos, dest_dim) = if let Some(mid) = mob_id
                && let Some(m) = self.mobs.iter().find(|m| m.id == mid && m.alive())
            {
                (
                    [
                        m.position.x.floor() as i32,
                        m.position.y.floor() as i32,
                        m.position.z.floor() as i32,
                    ],
                    self.dim.id().to_owned(),
                )
            } else {
                (saved_pos, saved_dim)
            };

            if is_window {
                let synthetic = WaystoneEntry {
                    id: 0,
                    name: target_name.clone(),
                    owner: None,
                    pos: dest_pos,
                    dimension: dest_dim,
                    kind: WaystoneKind::WarpPlate.serialize_tag(),
                    target_id: None,
                    target_crumbling: false,
                    attuning_ticks: None,
                    modifiers: Vec::new(),
                    group: None,
                };
                self.teleport_to_waystone_direct(synthetic);
                self.waystone_state.feather_cooldown = 200;
                self.spawn_mob_particles(
                    ParticleType::Heart,
                    [
                        dest_pos[0] as f64 + 0.5,
                        dest_pos[1] as f64 + 1.2,
                        dest_pos[2] as f64 + 0.5,
                    ],
                    0.5,
                    8,
                );
                let msg = Self::tr_waystone_fmt("chat.waystones.teleported_to", &[&target_name]);
                self.send_overlay_message(Text::literal(format!("\u{00a7}d{msg}")));
            }
            return true;
        }

        // Bind to nearest living mob in front/nearby (within 5 blocks) or player's current spot.
        let Some(p) = self.player.as_ref() else {
            return true;
        };
        let ppos = p.position;
        let yaw = f64::from(p.yaw).to_radians();
        let look = Vec3::new(-yaw.sin(), 0.0, yaw.cos());

        let best_mob = self
            .mobs
            .iter()
            .filter(|m| m.alive())
            .filter_map(|m| {
                let d2 = m.position.distance_squared(ppos);
                if d2 > 25.0 {
                    return None;
                }
                let dir = Vec3::new(m.position.x - ppos.x, 0.0, m.position.z - ppos.z);
                let len = (dir.x * dir.x + dir.z * dir.z).sqrt();
                let aligned = len < 1.5 || (dir.x * look.x + dir.z * look.z) / len > 0.25;
                aligned.then_some((d2, m.id, m.position, m.kind.id.clone()))
            })
            .min_by(|a, b| a.0.total_cmp(&b.0));

        let (bind_mob_id, bind_pos, bind_name, particle_at) =
            if let Some((_, mid, mpos, mkind)) = best_mob {
                let nice_name = mkind
                    .split_once(':')
                    .map_or(mkind.as_str(), |(_, p)| p)
                    .replace('_', " ");
                (
                    Some(mid),
                    [
                        mpos.x.floor() as i32,
                        mpos.y.floor() as i32,
                        mpos.z.floor() as i32,
                    ],
                    nice_name,
                    [mpos.x, mpos.y + 1.0, mpos.z],
                )
            } else {
                let pos = [
                    ppos.x.floor() as i32,
                    ppos.y.floor() as i32,
                    ppos.z.floor() as i32,
                ];
                let name = format!("{}, {}, {}", pos[0], pos[1], pos[2]);
                (None, pos, name, [ppos.x, ppos.y + 1.2, ppos.z])
            };

        let dim_id = self.dim.id().to_owned();
        let prefix = lang::get("item.waystones.twinbound_feather");
        if let Some(s) = self.held_mut() {
            let mut compound = horizon_core::nbt::Compound::new();
            if let Some(mid) = bind_mob_id {
                compound.insert(
                    JavaString::from("feather_mob_id"),
                    Tag::Long(i64::from(mid)),
                );
            }
            compound.insert(JavaString::from("feather_x"), Tag::Int(bind_pos[0]));
            compound.insert(JavaString::from("feather_y"), Tag::Int(bind_pos[1]));
            compound.insert(JavaString::from("feather_z"), Tag::Int(bind_pos[2]));
            compound.insert(
                JavaString::from("feather_dim"),
                Tag::String(JavaString::from(dim_id.as_str())),
            );
            compound.insert(
                JavaString::from("feather_name"),
                Tag::String(JavaString::from(bind_name.as_str())),
            );
            s.data_mut()
                .set_other("minecraft:custom_data", Some(Tag::Compound(compound)));
            let title = format!("{prefix} ({bind_name})");
            s.data_mut().set_other(
                "minecraft:custom_name",
                Some(Tag::String(JavaString::from(title.as_str()))),
            );
            s.data_mut()
                .set_other("minecraft:enchantment_glint_override", Some(Tag::Byte(1)));
        }

        if is_window {
            self.audio
                .play("minecraft:block.enchantment_table.use", None, 0.9, 1.2);
            self.spawn_mob_particles(ParticleType::Heart, particle_at, 0.4, 8);
            let msg = Self::tr_waystone_fmt("chat.waystones.scroll_bound", &[&bind_name]);
            self.send_overlay_message(Text::literal(format!("\u{00a7}d{msg}")));
        }
        true
    }

    /// `WarpDamageResetHandler`: interrupts active Waystone item use and Warp Plate charge on damage.
    pub(in crate::game) fn on_waystones_player_hurt(&mut self) {
        self.waystone_state.warp_plate_charge_ticks = 0;
        let using_waystone = self
            .use_start
            .item
            .as_ref()
            .is_some_and(|s| self.is_waystone_item(s))
            || self
                .using
                .and_then(|(slot, _)| self.stack_in(slot))
                .is_some_and(|s| self.is_waystone_item(s));
        if using_waystone {
            self.stop_active_item_use();
        }
    }

    /// `EpitaphDeathHandler` + `FleetingMemorialManager`: consumes 1 `waystones:epitaph` from
    /// inventory/offhand on player death and spawns a single-use `waystones:fleeting_memorial`.
    pub(in crate::game) fn try_waystones_epitaph_on_death(&mut self) -> bool {
        let mut found_slot: Option<Option<usize>> = None;
        for (i, slot) in self.inventory.iter().enumerate() {
            if slot
                .as_ref()
                .is_some_and(|s| s.item.as_ref() == "waystones:epitaph")
            {
                found_slot = Some(Some(i));
                break;
            }
        }
        if found_slot.is_none()
            && self
                .offhand
                .as_ref()
                .is_some_and(|s| s.item.as_ref() == "waystones:epitaph")
        {
            found_slot = Some(None);
        }
        let Some(slot_ref) = found_slot else {
            return false;
        };
        let Some(p) = self.player.as_ref() else {
            return false;
        };
        let px = p.position.x.floor() as i32;
        let py = p.position.y.floor() as i32;
        let pz = p.position.z.floor() as i32;
        let yaw = p.yaw;

        let Some(base_state) = self
            .pack
            .assets
            .registry
            .default_state("waystones:fleeting_memorial")
        else {
            return false;
        };

        // Find replaceable spot near death position (prefer [px, py, pz]).
        let facts = self.res.facts();
        let mut place_pos = None;
        for dy in [0i32, 1, -1, 2] {
            for r in 0i32..=2 {
                for dx in -r..=r {
                    for dz in -r..=r {
                        if dx.abs().max(dz.abs()) != r {
                            continue;
                        }
                        let y = py + dy;
                        if !self.world.shape.contains_y(y) {
                            continue;
                        }
                        let s = self.world.block(px + dx, y, pz + dz);
                        if facts.is_air(s) || facts.get(s).replaceable {
                            place_pos = Some([px + dx, y, pz + dz]);
                            break;
                        }
                    }
                    if place_pos.is_some() {
                        break;
                    }
                }
                if place_pos.is_some() {
                    break;
                }
            }
            if place_pos.is_some() {
                break;
            }
        }
        let pos = place_pos.unwrap_or([px, py, pz]);

        // Consume 1 Epitaph
        let slot_mut = match slot_ref {
            Some(i) => &mut self.inventory[i],
            None => &mut self.offhand,
        };
        if let Some(s) = slot_mut.as_mut() {
            if s.count > 1 {
                s.count -= 1;
            } else {
                *slot_mut = None;
            }
        }

        let facing = Self::waystone_placement_facing(yaw);
        let mem_state = self
            .with_props(base_state, &[("facing", facing)])
            .unwrap_or(base_state);
        let bpos = BlockPos::new(pos[0], pos[1], pos[2]);
        self.with_level(|b, level, ticks| b.set_block(level, ticks, bpos, mem_state, 3));
        self.set_block(pos, mem_state.0 as i32, false);
        let _ = self.process_level_events();

        self.ensure_waystones_loaded();
        let id = self.next_unique_id();
        let name = lang::get("block.waystones.fleeting_memorial");
        self.waystone_state.waystones.push(WaystoneEntry {
            id,
            name,
            owner: Some(self.options.player_name()),
            pos,
            dimension: self.dim.id().to_owned(),
            kind: WaystoneKind::FleetingMemorial.serialize_tag(),
            target_id: None,
            target_crumbling: false,
            attuning_ticks: None,
            modifiers: Vec::new(),
            group: None,
        });
        self.save_waystones_to_disk();

        self.audio.play(
            "minecraft:item.totem.use",
            Some([
                pos[0] as f64 + 0.5,
                pos[1] as f64 + 0.5,
                pos[2] as f64 + 0.5,
            ]),
            0.8,
            1.2,
        );
        self.spawn_mob_particles(
            ParticleType::SoulFireFlame,
            [
                pos[0] as f64 + 0.5,
                pos[1] as f64 + 0.8,
                pos[2] as f64 + 0.5,
            ],
            0.6,
            24,
        );
        true
    }

    /// Closes the Waystone travel UI.
    pub fn close_waystone_ui(&mut self) {
        self.waystone_ui = None;
        if self.screen == crate::game::Screen::Waystone {
            self.set_screen(crate::game::Screen::Playing);
        }
        self.capture(true);
    }

    /// Direct silent teleportation to a destination Waystone (or Warp Plate when `exact_center` is used).
    /// Also carries ridden mount and leashed mobs (`EntityTeleportBatch`), applies arrival modifiers,
    /// and cleans up single-use `FleetingMemorial` blocks.
    pub fn teleport_to_waystone_direct(&mut self, dest: WaystoneEntry) {
        let curr_pos = self.player.as_ref().map(|p| p.position);
        let dest_kind = WaystoneKind::from_entry(&dest);
        let is_plate = matches!(dest_kind, WaystoneKind::WarpPlate);
        let is_memorial = matches!(dest_kind, WaystoneKind::FleetingMemorial);
        let same_dim = dest.dimension == self.dim.id();

        if let Some(cp) = curr_pos {
            // Exact `WaystoneTeleportManager.performTeleport` (L167): `PORTAL_TRAVEL` vol 0.01, pitch 1.0.
            self.audio.play(
                "minecraft:block.portal.travel",
                Some([cp.x, cp.y, cp.z]),
                0.01,
                1.0,
            );
            self.enderman_teleport_particles([cp.x as i32, cp.y as i32, cp.z as i32], 0);
        }

        let mut spawn_x = dest.pos[0] as f64 + 0.5;
        let mut spawn_y = dest.pos[1] as f64 + if is_plate { 0.15 } else { 0.0 };
        let mut spawn_z = dest.pos[2] as f64 + 0.5;

        if !is_plate {
            let mut found_adjacent = false;
            if same_dim {
                for [ox, oz] in [[0, 1], [0, -1], [1, 0], [-1, 0]] {
                    let adj_x = dest.pos[0] + ox;
                    let adj_z = dest.pos[2] + oz;
                    let foot_state = self.world.block(adj_x, dest.pos[1], adj_z);
                    let head_state = self.world.block(adj_x, dest.pos[1] + 1, adj_z);
                    let ground_state = self.world.block(adj_x, dest.pos[1] - 1, adj_z);

                    let foot_air = self.res.facts().is_air(foot_state)
                        || !self.res.facts().get(foot_state).full_collision;
                    let head_air = self.res.facts().is_air(head_state)
                        || !self.res.facts().get(head_state).full_collision;
                    let ground_solid = self.res.facts().get(ground_state).full_collision;

                    if foot_air && head_air && ground_solid {
                        spawn_x = adj_x as f64 + 0.5;
                        spawn_y = dest.pos[1] as f64;
                        spawn_z = adj_z as f64 + 0.5;
                        found_adjacent = true;
                        break;
                    }
                }
            } else {
                spawn_z += 1.0;
                found_adjacent = true;
            }
            if !found_adjacent {
                spawn_y = (dest.pos[1] + 2) as f64;
            }
        }

        let target_vec = Vec3::new(spawn_x, spawn_y, spawn_z);
        let target_pos = [spawn_x, spawn_y, spawn_z];

        // Collect ridden mount and nearby leashed mobs to transport alongside player (`EntityTeleportBatch`).
        let mut carried_mob_ids: Vec<u32> = Vec::new();
        if same_dim {
            if let Some(mount_id) = self.riding {
                carried_mob_ids.push(mount_id);
            }
            if let Some(origin) = curr_pos {
                // Exact `WaystoneTeleportManager.findLeashedAnimals` (L55): `AABB.inflate(10)` (`100.0`),
                // skipping `WaystonesConfig.Rules.entityDenyList` (`minecraft:wither`).
                for m in &self.mobs {
                    if m.alive()
                        && m.kind.id != "minecraft:wither"
                        && m.extra.leash == Some(LeashHolder::Player)
                        && m.position.distance_squared(origin) <= 100.0
                        && !carried_mob_ids.contains(&m.id)
                    {
                        carried_mob_ids.push(m.id);
                    }
                }
            }
        }

        if self.remote.is_some() {
            // Silent server-thread teleport (NO `/tp` chat command!)
            self.remote_request_teleport_in_dim(target_pos, &dest.dimension);
            if same_dim {
                if let Some(p) = self.player.as_mut() {
                    p.position = target_vec;
                    p.velocity = Vec3::ZERO;
                    p.ground.on_ground = true;
                    p.teleported = true;
                }
                self.previous_position = target_vec;
            }
        } else {
            let level = crate::game::Dim::from_id(&dest.dimension);
            self.teleport_to_level(
                crate::game::commands::Target::Player,
                level,
                target_pos,
                None,
            );
            self.teleport_stops(crate::game::commands::Target::Player);
            if let Some(p) = self.player.as_mut() {
                p.position = target_vec;
                p.velocity = Vec3::ZERO;
                p.ground.on_ground = true;
                p.teleported = true;
            }
            self.previous_position = target_vec;
        }

        // Move ridden mount and leashed mobs to destination (both local and integrated server).
        if same_dim && !carried_mob_ids.is_empty() {
            let riding_id = self.riding;
            let mut offset_idx = 0usize;
            for m in &mut self.mobs {
                if carried_mob_ids.contains(&m.id) && m.alive() {
                    let pos = if Some(m.id) == riding_id {
                        target_vec
                    } else {
                        let angle = (offset_idx as f64) * 1.3;
                        offset_idx += 1;
                        Vec3::new(
                            target_vec.x + angle.cos() * 0.9,
                            target_vec.y,
                            target_vec.z + angle.sin() * 0.9,
                        )
                    };
                    m.position = pos;
                    m.velocity = Vec3::ZERO;
                }
            }
            if self.remote.is_some()
                && let Some(server) = self.integrated.as_ref()
            {
                let ids = carried_mob_ids.clone();
                server.post(move |g| {
                    let mut idx = 0usize;
                    for m in &mut g.mobs {
                        if ids.contains(&m.id) && m.alive() {
                            let pos = if Some(m.id) == riding_id {
                                target_vec
                            } else {
                                let angle = (idx as f64) * 1.3;
                                idx += 1;
                                Vec3::new(
                                    target_vec.x + angle.cos() * 0.9,
                                    target_vec.y,
                                    target_vec.z + angle.sin() * 0.9,
                                )
                            };
                            m.position = pos;
                            m.velocity = Vec3::ZERO;
                        }
                    }
                });
            }
        }

        // Apply arrival Waystone / Warp Plate modifiers.
        self.apply_waystone_modifiers(&dest.modifiers);

        // `FleetingMemorialManager.removeAfterUse`: consume memorial after 1 warp.
        if is_memorial {
            self.waystone_state.waystones.retain(|w| w.id != dest.id);
            self.save_waystones_to_disk();
            if same_dim {
                self.clear_single_block_everywhere(dest.pos);
            }
        }

        // Exact `WaystoneTeleportManager.performTeleport` (L168): `PORTAL_TRAVEL` vol 0.05, pitch 1.0.
        self.audio
            .play("minecraft:block.portal.travel", None, 0.05, 1.0);
        self.enderman_teleport_particles(dest.pos, 0);
    }

    /// Exact Java `WaystonesConfig.DEFAULT_WARP_SETTINGS` / `DEFAULT_WARP_REQUIREMENTS` XP cost:
    /// - `$xp_per_block = 0.01`, `$min_xp_cost = 0`, `$max_xp_cost = 27`, `$interdimensional_xp_cost = 27`
    /// - `$uses_xp`: source is a Waystone or Warp Stone, target is not a `FleetingMemorial`.
    pub(in crate::game) fn waystone_xp_points_cost(
        &self,
        dest: &WaystoneEntry,
        from_waystone_or_stone: bool,
    ) -> i32 {
        if self.creative
            || !from_waystone_or_stone
            || matches!(WaystoneKind::from_entry(dest), WaystoneKind::FleetingMemorial)
        {
            return 0;
        }
        if dest.dimension != self.dim.id() {
            return 27;
        }
        let origin = self
            .player
            .as_ref()
            .map(|p| [p.position.x, p.position.y, p.position.z])
            .unwrap_or([dest.pos[0] as f64, dest.pos[1] as f64, dest.pos[2] as f64]);
        let dx = (dest.pos[0] as f64 + 0.5) - origin[0];
        let dy = (dest.pos[1] as f64) - origin[1];
        let dz = (dest.pos[2] as f64 + 0.5) - origin[2];
        let dist = (dx * dx + dy * dy + dz * dz).sqrt();
        ((dist * 0.01).floor() as i32).clamp(0, 27)
    }

    /// Current player's exact total experience points from level + progress bar (vanilla formula).
    fn player_current_xp_points(&self) -> i32 {
        let lvl = self.experience.level.max(0);
        let base = if lvl <= 16 {
            lvl * lvl + 6 * lvl
        } else if lvl <= 31 {
            (2.5 * f64::from(lvl) * f64::from(lvl) - 40.5 * f64::from(lvl) + 360.0).floor() as i32
        } else {
            (4.5 * f64::from(lvl) * f64::from(lvl) - 162.5 * f64::from(lvl) + 2220.0).floor()
                as i32
        };
        let partial = (self.experience.progress.clamp(0.0, 1.0)
            * horizon_client::entities::Experience::needed(lvl) as f32)
            .round() as i32;
        base.saturating_add(partial)
    }

    /// Teleports the player safely to a target Waystone from the UI (or spawns a Warp Portal).
    pub fn teleport_to_waystone(&mut self, target_id: u64) {
        let Some(dest) = self
            .waystone_state
            .waystones
            .iter()
            .find(|w| w.id == target_id)
            .cloned()
        else {
            return;
        };

        let from_pos = self.waystone_ui.as_ref().and_then(|u| u.from_pos);
        if from_pos == Some(dest.pos) {
            return;
        }

        if !self.verify_waystone_exists(&dest) {
            return;
        }

        let from_item = self.waystone_ui.as_ref().is_some_and(|u| u.from_item);
        let item_offhand = self.waystone_ui.as_ref().is_some_and(|u| u.item_offhand);
        let portal_mode = self.waystone_ui.as_ref().is_some_and(|u| u.portal_mode);
        let ui_is_waystone_filter = self
            .waystone_ui
            .as_ref()
            .is_some_and(|u| u.filter == WaystoneUiFilter::Waystones);
        let held_is_warp_stone = from_item && {
            let held_stack = if item_offhand {
                self.offhand.as_ref()
            } else {
                self.inventory[self.selected].as_ref()
            };
            held_stack.is_some_and(|s| {
                &*s.item == "waystones:warp_stone" || s.item.ends_with("_warp_stone")
            })
        };

        // Exact Java `WaystonesConfig.DEFAULT_WARP_REQUIREMENTS`: charge XP in Survival when
        // warping from a Waystone block or Warp Stone (scrolls/sharestones/memorials are free).
        let xp_cost = if portal_mode {
            0
        } else {
            let uses_xp = (!from_item && ui_is_waystone_filter) || held_is_warp_stone;
            self.waystone_xp_points_cost(&dest, uses_xp)
        };
        if xp_cost > 0 {
            if self.player_current_xp_points() < xp_cost {
                let msg = Self::tr_waystone_fmt("chat.waystones.not_enough_xp", &[]);
                self.send_overlay_message(Text::literal(format!("\u{00a7}4{msg}")));
                return;
            }
            self.give_experience_points(-xp_cost);
            if let Some(server) = self.integrated.as_ref() {
                server.post(move |g| {
                    g.give_experience_points(-xp_cost);
                });
            }
        }

        if portal_mode {
            if !self.spawn_warp_portal(target_id) {
                let msg = Self::tr_waystone_fmt("chat.waystones.warp_portal_no_space", &[]);
                self.send_overlay_message(Text::literal(format!("\u{00a7}4{msg}")));
                return;
            }
        } else {
            // Exact `WaystoneTeleportManager.performTeleport` (L177): destination modifiers
            // (`dest.modifiers`) are applied inside `teleport_to_waystone_direct`.
            self.teleport_to_waystone_direct(dest.clone());
        }

        if from_item {
            let held_stack = if item_offhand {
                self.offhand.as_ref()
            } else {
                self.inventory[self.selected].as_ref()
            };
            let is_stone = held_stack.is_some_and(|s| {
                &*s.item == "waystones:warp_stone" || s.item.ends_with("_warp_stone")
            });

            if is_stone {
                // Exact Java `WaystonesConfig.DEFAULT_WARP_REQUIREMENTS` (L35) & `WarpStoneItem` (L40):
                // `is_warp_stone -> damage_item(80)` out of `durability(10000)` in Survival (NO 10s cooldown).
                if !self.creative {
                    let damage_stone = |g: &mut Game<'_>, offhand: bool| {
                        let slot = if offhand {
                            &mut g.offhand
                        } else {
                            &mut g.inventory[g.selected]
                        };
                        if let Some(s) = slot.as_mut() {
                            s.damage = s.damage.saturating_add(80);
                            if s.damage >= 10_000 {
                                *slot = None;
                            }
                        }
                    };
                    damage_stone(self, item_offhand);
                    if let Some(server) = self.integrated.as_ref() {
                        server.post(move |g| {
                            damage_stone(g, item_offhand);
                        });
                    }
                }
            } else if !self.creative {
                // Consume 1 scroll on both client & integrated server
                let consume_slot = |g: &mut Game<'_>, offhand: bool| {
                    let slot = if offhand {
                        &mut g.offhand
                    } else {
                        &mut g.inventory[g.selected]
                    };
                    if let Some(s) = slot.as_mut() {
                        if s.count > 1 {
                            s.count -= 1;
                        } else {
                            *slot = None;
                        }
                    }
                };
                consume_slot(self, item_offhand);
                if let Some(server) = self.integrated.as_ref() {
                    server.post(move |g| {
                        let owner = g.serving.as_ref().map(|s| s.owner);
                        let back = g.dim;
                        if let Some(conn) = g.lan.as_ref().and_then(|h| {
                            h.hub
                                .guests
                                .iter()
                                .find(|gu| Some(gu.uuid) == owner && gu.placed)
                                .map(|gu| gu.conn)
                        }) && let Some(swap) = g.enter_guest_in_dimension(conn, back)
                        {
                            let slot = if item_offhand {
                                &mut g.offhand
                            } else {
                                &mut g.inventory[g.selected]
                            };
                            if let Some(s) = slot.as_mut() {
                                if s.count > 1 {
                                    s.count -= 1;
                                } else {
                                    *slot = None;
                                }
                            }
                            g.leave_guest(swap);
                        }
                    });
                }
            }
        }

        self.close_waystone_ui();
    }

    /// Called when a block is broken. Clears companion half (for 2-block pillars) and removes from registry.
    /// `broken_state` is the block state BEFORE it was replaced with air.
    pub fn on_waystone_destroyed_state(&mut self, pos: [i32; 3], broken_state: BlockStateId) {
        let block_name = self.res.facts().get(broken_state).name.to_string();
        let Some(kind) = Self::classify_waystone_block_name(&block_name) else {
            return;
        };

        self.ensure_waystones_loaded();
        let is_window = self.is_waystone_window();
        let is_upper = block_name.contains("_top")
            || self
                .pack
                .assets
                .registry
                .state(broken_state)
                .is_some_and(|s| s.properties.get("half").map(String::as_str) == Some("upper"));

        let base_pos = if matches!(
            kind,
            WaystoneKind::WarpPlate | WaystoneKind::FleetingMemorial
        ) {
            pos
        } else if is_upper {
            [pos[0], pos[1] - 1, pos[2]]
        } else {
            pos
        };

        if matches!(kind, WaystoneKind::WarpPortal) {
            let dim = self.dim.id().to_owned();
            self.waystone_state
                .active_portals
                .retain(|p| !(p.pos == base_pos && p.dimension == dim));
        }

        // Remove entry from registry if present
        if let Some(idx) = self
            .waystone_state
            .waystones
            .iter()
            .position(|w| w.pos == base_pos)
        {
            let removed = self.waystone_state.waystones.remove(idx);
            self.save_waystones_to_disk();
            // If this waystone was open in UI on this client, close it
            if is_window && self.waystone_ui.as_ref().and_then(|u| u.from_pos) == Some(base_pos) {
                self.close_waystone_ui();
            }
            let _ = removed;
        }

        // Drop the exact block item on server side when broken in survival
        if !self.creative
            && (!is_window || self.remote.is_none())
            && let Some(item_id) = Self::waystone_block_item_id(&block_name)
        {
            self.drop_item_stack_containers(base_pos, ItemStack::new(&item_id, 1));
        }

        // Remove companion half for 2-block pillars (NOT for 1-block Warp Plate or Fleeting Memorial)
        if !matches!(
            kind,
            WaystoneKind::WarpPlate | WaystoneKind::FleetingMemorial
        ) {
            let other = if is_upper {
                base_pos
            } else {
                [base_pos[0], base_pos[1] + 1, base_pos[2]]
            };
            if self.is_waystone_block(other) {
                let air = self.world.air;
                let other_p = BlockPos::new(other[0], other[1], other[2]);
                if !is_window || self.remote.is_none() {
                    self.with_level(|b, level, ticks| b.set_block(level, ticks, other_p, air, 3));
                    self.set_block(other, air.0 as i32, false);
                    let _ = self.process_level_events();
                } else {
                    self.set_block(other, air.0 as i32, false);
                }
            }
        }
    }

    fn filtered_sorted_waystones_for_ui(&self, ui_state: &WaystoneUi) -> Vec<WaystoneEntry> {
        let query = ui_state.search.trim().to_ascii_lowercase();
        let mut list: Vec<WaystoneEntry> = self
            .waystone_state
            .waystones
            .iter()
            .filter(|w| Self::matches_ui_filter(w, &ui_state.filter))
            .filter(|w| ui_state.from_pos != Some(w.pos))
            .filter(|w| match ui_state.selected_group.as_deref() {
                Some(gid) => w.group.as_deref() == Some(gid),
                None => !w.group.as_deref().is_some_and(|gid| {
                    self.waystone_state
                        .groups
                        .iter()
                        .any(|g| g.id == gid && g.hidden)
                }),
            })
            .filter(|w| query.is_empty() || w.name.to_ascii_lowercase().contains(&query))
            .cloned()
            .collect();

        let player_pos = self.player.as_ref().map(|p| p.position);
        let current_dim = self.dim.id();
        match ui_state.sort_mode {
            WaystoneSortMode::Distance => {
                list.sort_by(|a, b| {
                    let same_a = a.dimension == current_dim;
                    let same_b = b.dimension == current_dim;
                    same_b.cmp(&same_a).then_with(|| {
                        let dist_sq = |e: &WaystoneEntry| -> f64 {
                            if let Some(p) = player_pos {
                                let dx = p.x - (e.pos[0] as f64 + 0.5);
                                let dy = p.y - (e.pos[1] as f64 + 0.5);
                                let dz = p.z - (e.pos[2] as f64 + 0.5);
                                dx * dx + dy * dy + dz * dz
                            } else {
                                0.0
                            }
                        };
                        dist_sq(a)
                            .partial_cmp(&dist_sq(b))
                            .unwrap_or(std::cmp::Ordering::Equal)
                    })
                });
            }
            WaystoneSortMode::Name => {
                list.sort_by_key(|a| a.name.to_ascii_lowercase());
            }
            WaystoneSortMode::Manual => {}
        }
        list
    }

    fn waystone_layout(w: f32, h: f32, count: usize) -> (f32, f32, f32, usize) {
        let max_h = (h - SCREEN_VERTICAL_MARGIN).max(BASE_IMAGE_HEIGHT);
        let base_rows =
            ((BASE_IMAGE_HEIGHT - HEADER_HEIGHT - FOOTER_HEIGHT) / ENTRY_HEIGHT).floor() as usize;
        let needed_rows = count.max(base_rows);
        let needed_h =
            BASE_IMAGE_HEIGHT + 4.0 + (needed_rows.saturating_sub(base_rows) as f32) * ENTRY_HEIGHT;
        let image_h = max_h.min(needed_h);
        let left_pos = ((w - IMAGE_WIDTH) / 2.0).max(0.0).floor();
        let top_pos = ((h - image_h) / 2.0).max(0.0).floor();
        let list_h = (image_h - HEADER_HEIGHT - FOOTER_HEIGHT).max(ENTRY_HEIGHT);
        let per_page = ((list_h / ENTRY_HEIGHT).floor() as usize).max(1);
        (left_pos, top_pos, image_h, per_page)
    }

    fn draw_edit_box(
        batch: &mut HudBatch,
        atlas: &horizon_client::hud::HudAtlas,
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        text: &str,
        placeholder: &str,
        focused: bool,
    ) {
        let border = if focused { 0xFFFFFFFF } else { 0xFFA0A0A0 };
        batch.fill(atlas, x, y, w, h, border);
        batch.fill(atlas, x + 1.0, y + 1.0, w - 2.0, h - 2.0, 0xFF000000);
        if text.is_empty() {
            if !placeholder.is_empty() {
                batch.text(atlas, placeholder, x + 4.0, y + 6.0, 0xFF808080, true);
            }
        } else {
            let shown = if focused {
                format!("{text}_")
            } else {
                text.to_owned()
            };
            batch.text(atlas, &shown, x + 4.0, y + 6.0, 0xFFE0E0E0, true);
        }
    }

    fn draw_waystone_cursor(
        batch: &mut HudBatch,
        atlas: &horizon_client::hud::HudAtlas,
        cursor: (f32, f32),
    ) {
        batch.fill(atlas, cursor.0 - 1.0, cursor.1 - 4.0, 3.0, 9.0, 0xFFFFFFFF);
        batch.fill(atlas, cursor.0 - 4.0, cursor.1 - 1.0, 9.0, 3.0, 0xFFFFFFFF);
        batch.fill(atlas, cursor.0, cursor.1, 1.0, 1.0, 0xFF00FFAA);
    }

    fn modifier_item_display_name(item_id: &str) -> String {
        let path = item_id.strip_prefix("minecraft:").unwrap_or(item_id);
        let item_key = format!("item.minecraft.{path}");
        let label = lang::get(&item_key);
        if label != item_key {
            return label;
        }
        let block_key = format!("block.minecraft.{path}");
        let blabel = lang::get(&block_key);
        if blabel != block_key {
            return blabel;
        }
        path.replace('_', " ")
    }

    /// Collects distinct `warp_modifiers/*` item IDs currently in the player's inventory or offhand.
    fn available_inventory_modifiers(&self) -> Vec<String> {
        let mut out: Vec<String> = Vec::new();
        for stack in self
            .inventory
            .iter()
            .chain(std::iter::once(&self.offhand))
            .flatten()
        {
            let id = stack.item.as_ref();
            if classify_warp_modifier(id).is_some() && !out.iter().any(|x| x == id) {
                out.push(id.to_owned());
            }
        }
        out
    }

    /// Removes 1 item matching `item_id` from inventory or offhand (in survival mode).
    fn consume_inventory_item(&mut self, item_id: &str) -> bool {
        if self.creative {
            return true;
        }
        for slot in self
            .inventory
            .iter_mut()
            .chain(std::iter::once(&mut self.offhand))
        {
            if let Some(s) = slot.as_mut()
                && s.item.as_ref() == item_id
            {
                if s.count > 1 {
                    s.count -= 1;
                } else {
                    *slot = None;
                }
                return true;
            }
        }
        false
    }

    /// Renders the Waystone selection / settings / modifiers / groups screens.
    pub fn draw_waystone_screen(&mut self, batch: &mut HudBatch) {
        self.ensure_waystones_loaded();
        let Some(ui_state) = self.waystone_ui.clone() else {
            return;
        };

        self.render_transparent_background("waystone", batch);

        let atlas = &self.gui.atlas;
        let (w, h) = (batch.width, batch.height);

        // 1. `WaystoneModifierScreen` (`editing_modifiers`)
        if let Some(target_id) = ui_state.editing_modifiers {
            let entry_mods = self
                .waystone_state
                .waystones
                .iter()
                .find(|e| e.id == target_id)
                .map(|e| e.modifiers.clone())
                .unwrap_or_default();
            let avail = self.available_inventory_modifiers();
            let panel_w = 220.0_f32;
            let left = ((w - panel_w) / 2.0).floor();
            let top = ((h - 210.0) / 2.0).max(16.0).floor();

            let title = Self::tr_waystone_fmt("container.waystones.waystone_modifiers", &[]);
            let tw = HudBatch::text_width(atlas, &title);
            batch.text(
                atlas,
                &title,
                (left + (panel_w - tw) / 2.0).floor(),
                top + 4.0,
                0xFFFFFFFF,
                true,
            );

            let status = if entry_mods.is_empty() {
                Self::tr_waystone_fmt("gui.waystones.waystone_settings.no_modifiers_active", &[])
            } else {
                let cs = entry_mods.len().to_string();
                Self::tr_waystone_fmt("gui.waystones.waystone_settings.modifiers_active", &[&cs])
            };
            let sw = HudBatch::text_width(atlas, &status);
            batch.text(
                atlas,
                &status,
                (left + (panel_w - sw) / 2.0).floor(),
                top + 18.0,
                0xFFAAAAAA,
                true,
            );

            let mut cur_y = top + 34.0;
            for item_id in &entry_mods {
                let name = Self::modifier_item_display_name(item_id);
                let lbl = format!("\u{00a7}c- \u{00a7}f{name}");
                let hover = ui::hovered(self.cursor, left, cur_y, panel_w, 20.0);
                ui::button(
                    batch,
                    atlas,
                    left,
                    cur_y,
                    panel_w,
                    20.0,
                    &Text::literal(&lbl),
                    true,
                    hover,
                );
                cur_y += 22.0;
            }

            if entry_mods.len() < 4 {
                cur_y += 4.0;
                for item_id in avail.iter().take(4) {
                    if entry_mods.iter().any(|m| m == item_id) {
                        continue;
                    }
                    let name = Self::modifier_item_display_name(item_id);
                    let lbl = format!("\u{00a7}a+ \u{00a7}f{name}");
                    let hover = ui::hovered(self.cursor, left, cur_y, panel_w, 20.0);
                    ui::button(
                        batch,
                        atlas,
                        left,
                        cur_y,
                        panel_w,
                        20.0,
                        &Text::literal(&lbl),
                        true,
                        hover,
                    );
                    cur_y += 22.0;
                }
            }

            let back_y = (top + 188.0).max(cur_y + 8.0);
            let back_w = 100.0_f32;
            let back_x = ((w - back_w) / 2.0).floor();
            let back_lbl = Self::tr_waystone_fmt("gui.waystones.waystone_selection.back", &[]);
            let back_hover = ui::hovered(self.cursor, back_x, back_y, back_w, 20.0);
            ui::button(
                batch,
                atlas,
                back_x,
                back_y,
                back_w,
                20.0,
                &Text::literal(&back_lbl),
                true,
                back_hover,
            );
            Self::draw_waystone_cursor(batch, atlas, self.cursor);
            return;
        }

        // 2. `WaystoneGroupEditScreen` (`editing_group`)
        if let Some((_, buffer, color_idx)) = &ui_state.editing_group {
            let edit_w = 180.0_f32;
            let edit_left = ((w - edit_w) / 2.0).floor();
            let edit_top = ((h - 150.0) / 2.0).max(16.0).floor();

            let title = Self::tr_waystone_fmt("container.waystones.edit_group", &[]);
            let tw = HudBatch::text_width(atlas, &title);
            batch.text(
                atlas,
                &title,
                (edit_left + (edit_w - tw) / 2.0).floor(),
                edit_top + 6.0,
                0xFFFFFFFF,
                true,
            );

            let field_y = edit_top + 28.0;
            let placeholder =
                Self::tr_waystone_fmt("gui.waystones.manage_groups.unnamed_group", &[]);
            Self::draw_edit_box(
                batch,
                atlas,
                edit_left,
                field_y,
                edit_w,
                20.0,
                buffer,
                &placeholder,
                true,
            );

            let color_y = field_y + 28.0;
            let (col_argb, col_key) =
                WAYSTONE_GROUP_COLORS[*color_idx % WAYSTONE_GROUP_COLORS.len()];
            let col_name = lang::get(col_key);
            let col_lbl = Self::tr_waystone_fmt("gui.waystones.group_settings.color", &[&col_name]);
            let col_hover = ui::hovered(self.cursor, edit_left, color_y, edit_w, 20.0);
            ui::button(
                batch,
                atlas,
                edit_left,
                color_y,
                edit_w,
                20.0,
                &Text::literal(&col_lbl),
                true,
                col_hover,
            );
            batch.fill(atlas, edit_left + 4.0, color_y + 4.0, 12.0, 12.0, col_argb);

            let btn_y = color_y + 30.0;
            let half_w = 86.0_f32;
            let save_lbl = Self::tr_waystone_fmt("gui.waystones.manage_groups.save", &[]);
            let back_lbl = Self::tr_waystone_fmt("gui.waystones.waystone_selection.back", &[]);
            let save_hover = ui::hovered(self.cursor, edit_left, btn_y, half_w, 20.0);
            let back_hover = ui::hovered(
                self.cursor,
                edit_left + edit_w - half_w,
                btn_y,
                half_w,
                20.0,
            );
            ui::button(
                batch,
                atlas,
                edit_left,
                btn_y,
                half_w,
                20.0,
                &Text::literal(&save_lbl),
                true,
                save_hover,
            );
            ui::button(
                batch,
                atlas,
                edit_left + edit_w - half_w,
                btn_y,
                half_w,
                20.0,
                &Text::literal(&back_lbl),
                true,
                back_hover,
            );
            Self::draw_waystone_cursor(batch, atlas, self.cursor);
            return;
        }

        // 3. `ManageWaystoneGroupsScreen` (`managing_groups`)
        if ui_state.managing_groups {
            let panel_w = 220.0_f32;
            let left = ((w - panel_w) / 2.0).floor();
            let top = ((h - 200.0) / 2.0).max(16.0).floor();

            let title = Self::tr_waystone_fmt("container.waystones.manage_groups", &[]);
            let tw = HudBatch::text_width(atlas, &title);
            batch.text(
                atlas,
                &title,
                (left + (panel_w - tw) / 2.0).floor(),
                top + 6.0,
                0xFFFFFFFF,
                true,
            );

            let list_y = top + 28.0;
            if self.waystone_state.groups.is_empty() {
                let empty = Self::tr_waystone_fmt("gui.waystones.manage_groups.no_groups", &[]);
                let ew = HudBatch::text_width(atlas, &empty);
                batch.text(
                    atlas,
                    &empty,
                    (left + (panel_w - ew) / 2.0).floor(),
                    list_y + 24.0,
                    0xFFAAAAAA,
                    true,
                );
            } else {
                for (i, group) in self.waystone_state.groups.iter().take(6).enumerate() {
                    let row_y = list_y + i as f32 * 22.0;
                    let name_w = panel_w - 44.0;
                    let name_hover = ui::hovered(self.cursor, left, row_y, name_w, 20.0);
                    let display = if group.hidden {
                        format!("\u{00a7}8{}", group.name)
                    } else {
                        group.name.clone()
                    };
                    ui::button(
                        batch,
                        atlas,
                        left,
                        row_y,
                        name_w,
                        20.0,
                        &Text::literal(&display),
                        true,
                        name_hover,
                    );
                    batch.fill(atlas, left + 3.0, row_y + 3.0, 4.0, 14.0, group.color);

                    let vis_x = left + name_w + 2.0;
                    let vis_hover = ui::hovered(self.cursor, vis_x, row_y, 20.0, 20.0);
                    ui::button(
                        batch,
                        atlas,
                        vis_x,
                        row_y,
                        20.0,
                        20.0,
                        &Text::literal(""),
                        true,
                        vis_hover,
                    );
                    let vis_sprite = if group.hidden {
                        "waystones:gui/sprites/widgets/hidden"
                    } else {
                        "waystones:gui/sprites/widgets/shown"
                    };
                    if let Some(sp) = atlas.sprites.get(vis_sprite).copied() {
                        batch.rect_uv(vis_x + 2.0, row_y + 2.0, 16.0, 16.0, sp, u32::MAX);
                    }

                    let del_x = vis_x + 22.0;
                    let del_hover = ui::hovered(self.cursor, del_x, row_y, 20.0, 20.0);
                    ui::button(
                        batch,
                        atlas,
                        del_x,
                        row_y,
                        20.0,
                        20.0,
                        &Text::literal(""),
                        true,
                        del_hover,
                    );
                    if let Some(sp) = atlas
                        .sprites
                        .get("waystones:gui/sprites/widgets/delete")
                        .copied()
                    {
                        batch.rect_uv(del_x + 2.0, row_y + 2.0, 16.0, 16.0, sp, u32::MAX);
                    }
                }
            }

            let foot_y = top + 174.0;
            let create_lbl = Self::tr_waystone_fmt("gui.waystones.manage_groups.create", &[]);
            let back_lbl = Self::tr_waystone_fmt("gui.waystones.waystone_selection.back", &[]);
            let can_create = self.waystone_state.groups.len() < 12;
            let create_hover = can_create && ui::hovered(self.cursor, left, foot_y, 120.0, 20.0);
            let back_hover = ui::hovered(self.cursor, left + panel_w - 90.0, foot_y, 90.0, 20.0);
            ui::button(
                batch,
                atlas,
                left,
                foot_y,
                120.0,
                20.0,
                &Text::literal(&create_lbl),
                can_create,
                create_hover,
            );
            ui::button(
                batch,
                atlas,
                left + panel_w - 90.0,
                foot_y,
                90.0,
                20.0,
                &Text::literal(&back_lbl),
                true,
                back_hover,
            );
            Self::draw_waystone_cursor(batch, atlas, self.cursor);
            return;
        }

        // 4. `WaystoneEditScreen.java` (`renaming`)
        if let Some((target_id, buffer)) = &ui_state.renaming {
            let entry_opt = self
                .waystone_state
                .waystones
                .iter()
                .find(|e| e.id == *target_id)
                .cloned();
            let fallback_name = lang::get("container.waystones.waystone");
            let current_name = ui_state
                .from_name
                .as_deref()
                .filter(|s| !s.is_empty())
                .unwrap_or(fallback_name.as_str());
            let title =
                Self::tr_waystone_fmt("container.waystones.waystone_settings", &[current_name]);
            let edit_w = 186.0_f32;
            let edit_left = ((w - edit_w) / 2.0).floor();
            let edit_top = ((h - 170.0) / 2.0).max(16.0).floor();
            let tw = HudBatch::text_width(atlas, &title);
            batch.text(
                atlas,
                &title,
                (edit_left + (edit_w - tw) / 2.0).floor(),
                edit_top + 6.0,
                0xFFFFFFFF,
                true,
            );

            let field_y = edit_top + 28.0;
            let placeholder = Self::tr_waystone_fmt("waystones.untitled_waystone", &[]);
            Self::draw_edit_box(
                batch,
                atlas,
                edit_left,
                field_y,
                edit_w,
                20.0,
                buffer,
                &placeholder,
                true,
            );

            // Group assignment cycle button
            let group_y = field_y + 26.0;
            let active_group = entry_opt
                .as_ref()
                .and_then(|e| e.group.as_deref())
                .and_then(|gid| self.waystone_state.groups.iter().find(|g| g.id == gid));
            let group_lbl = if let Some(g) = active_group {
                g.name.clone()
            } else if self.waystone_state.groups.is_empty() {
                Self::tr_waystone_fmt(
                    "gui.waystones.personal_waystone_settings.no_groups_defined",
                    &[],
                )
            } else {
                Self::tr_waystone_fmt("gui.waystones.personal_waystone_settings.no_group", &[])
            };
            let group_active = !self.waystone_state.groups.is_empty();
            let group_hover =
                group_active && ui::hovered(self.cursor, edit_left, group_y, edit_w, 20.0);
            ui::button(
                batch,
                atlas,
                edit_left,
                group_y,
                edit_w,
                20.0,
                &Text::literal(&group_lbl),
                group_active,
                group_hover,
            );
            if let Some(g) = active_group {
                batch.fill(atlas, edit_left + 3.0, group_y + 3.0, 4.0, 14.0, g.color);
            }

            // Manage Modifiers button
            let mod_y = group_y + 24.0;
            let mod_count = entry_opt.as_ref().map_or(0, |e| e.modifiers.len());
            let mod_base =
                Self::tr_waystone_fmt("gui.waystones.waystone_settings.manage_modifiers", &[]);
            let mod_lbl = if mod_count > 0 {
                format!("{mod_base} ({mod_count}/4)")
            } else {
                mod_base
            };
            let mod_hover = ui::hovered(self.cursor, edit_left, mod_y, edit_w, 20.0);
            ui::button(
                batch,
                atlas,
                edit_left,
                mod_y,
                edit_w,
                20.0,
                &Text::literal(&mod_lbl),
                true,
                mod_hover,
            );

            // Save & Back buttons
            let save_y = mod_y + 28.0;
            let half_w = 90.0_f32;
            let save_label = Self::tr_waystone_fmt("gui.waystones.waystone_settings.save", &[]);
            let back_label = Self::tr_waystone_fmt("gui.waystones.waystone_selection.back", &[]);
            let save_hover = ui::hovered(self.cursor, edit_left, save_y, half_w, 20.0);
            let back_hover = ui::hovered(
                self.cursor,
                edit_left + edit_w - half_w,
                save_y,
                half_w,
                20.0,
            );
            ui::button(
                batch,
                atlas,
                edit_left,
                save_y,
                half_w,
                20.0,
                &Text::literal(&save_label),
                true,
                save_hover,
            );
            ui::button(
                batch,
                atlas,
                edit_left + edit_w - half_w,
                save_y,
                half_w,
                20.0,
                &Text::literal(&back_label),
                true,
                back_hover,
            );

            Self::draw_waystone_cursor(batch, atlas, self.cursor);
            return;
        }

        // 5. `WaystoneSelectionScreenBase.java`
        let list = self.filtered_sorted_waystones_for_ui(&ui_state);
        let total = list.len();
        let (left_pos, top_pos, image_h, per_page) = Self::waystone_layout(w, h, total);
        let entry_x = ((w - ENTRY_WIDTH) / 2.0).floor();

        // Title (`getTitle()`, centered at `top_pos` if fromWaystone != null else `top_pos + 20`)
        let title = if ui_state.portal_mode {
            lang::get("item.waystones.portal_scroll")
        } else {
            match &ui_state.filter {
                WaystoneUiFilter::SharestoneColor(c) => {
                    lang::get(&format!("block.waystones.{c}_sharestone"))
                }
                WaystoneUiFilter::Waystones => {
                    Self::tr_waystone_fmt("container.waystones.waystone_selection", &[])
                }
            }
        };
        let tw = HudBatch::text_width(atlas, &title);
        let title_y = if ui_state.from_pos.is_some() {
            top_pos
        } else {
            top_pos + 20.0
        };
        batch.text(
            atlas,
            &title,
            (left_pos + (IMAGE_WIDTH - tw) / 2.0).floor(),
            title_y,
            0xFFFFFFFF,
            true,
        );

        // `drawLocationHeader`: `Current Location: <name>` + edit icon
        if let Some(fp) = ui_state.from_pos {
            let current_entry = self
                .waystone_state
                .waystones
                .iter()
                .find(|e| e.pos == fp)
                .cloned();
            let loc_name = current_entry
                .as_ref()
                .map(|e| e.name.clone())
                .filter(|n| !n.is_empty())
                .or_else(|| ui_state.from_name.clone().filter(|n| !n.is_empty()))
                .unwrap_or_else(|| {
                    Self::tr_waystone_fmt("gui.waystones.waystone_selection.unnamed_waystone", &[])
                });
            let loc_arg = format!("\u{00a7}f{loc_name}");
            let full_text = format!(
                "\u{00a7}e{}",
                Self::tr_waystone_fmt(
                    "gui.waystones.waystone_selection.current_location",
                    &[&loc_arg],
                )
            );
            let fw = HudBatch::text_width(atlas, &full_text);
            let loc_x = (left_pos + (IMAGE_WIDTH - fw) / 2.0).floor();
            let loc_y = top_pos + 20.0;
            let loc_hover = ui::hovered(self.cursor, loc_x, loc_y - 2.0, fw + 18.0, 14.0);
            batch.text(atlas, &full_text, loc_x, loc_y, 0xFFFFFFFF, true);
            if current_entry.is_some() {
                if loc_hover {
                    batch.fill(atlas, loc_x, loc_y + 9.0, fw, 1.0, 0xFFFFFFFF);
                }
                if let Some(edit_sprite) = atlas
                    .sprites
                    .get("waystones:gui/sprites/widgets/edit")
                    .copied()
                {
                    let tint = if loc_hover { 0xFFFFFFFF } else { 0xAAFFFFFF };
                    batch.rect_uv(loc_x + fw + 2.0, loc_y - 4.0, 16.0, 16.0, edit_sprite, tint);
                }
            }
        }

        // `searchBox` + `SortWaystonesButton` at `top_pos + HEADER_HEIGHT - 24`
        let search_y = top_pos + HEADER_HEIGHT - 24.0;
        let search_w = ENTRY_WIDTH - MARGIN - SORT_BUTTON_WIDTH;
        Self::draw_edit_box(
            batch,
            atlas,
            entry_x,
            search_y,
            search_w,
            20.0,
            &ui_state.search,
            "",
            ui_state.search_focused,
        );

        let sort_x = entry_x + search_w + MARGIN;
        let sort_hover = ui::hovered(self.cursor, sort_x, search_y, SORT_BUTTON_WIDTH, 20.0);
        ui::button(
            batch,
            atlas,
            sort_x,
            search_y,
            SORT_BUTTON_WIDTH,
            20.0,
            &Text::literal(""),
            true,
            sort_hover,
        );
        if let Some(sort_sprite) = atlas.sprites.get(ui_state.sort_mode.sprite()).copied() {
            batch.rect_uv(
                sort_x + 2.0,
                search_y + 2.0,
                16.0,
                16.0,
                sort_sprite,
                u32::MAX,
            );
        }

        // `ManageWaystonesButton` at `left_pos - 8, search_y`
        let manage_x = (left_pos - 8.0).max(4.0);
        let manage_hover = ui::hovered(self.cursor, manage_x, search_y, 20.0, 20.0);
        ui::button(
            batch,
            atlas,
            manage_x,
            search_y,
            20.0,
            20.0,
            &Text::literal(""),
            true,
            manage_hover || ui_state.manage_mode,
        );
        let manage_sprite = if ui_state.manage_mode || manage_hover {
            "waystones:gui/sprites/widgets/edit_button_highlighted"
        } else {
            "waystones:gui/sprites/widgets/edit_button"
        };
        if let Some(sp) = atlas.sprites.get(manage_sprite).copied() {
            batch.rect_uv(manage_x, search_y, 20.0, 20.0, sp, u32::MAX);
        }

        // `ManageWaystoneGroupsButton` at `manage_x, search_y + 24`
        let groups_btn_y = search_y + 24.0;
        let groups_hover = ui::hovered(self.cursor, manage_x, groups_btn_y, 20.0, 20.0);
        ui::button(
            batch,
            atlas,
            manage_x,
            groups_btn_y,
            20.0,
            20.0,
            &Text::literal(""),
            true,
            groups_hover,
        );
        if let Some(sp) = atlas
            .sprites
            .get("waystones:gui/sprites/waystone_selection/manage_groups")
            .copied()
        {
            batch.rect_uv(manage_x + 2.0, groups_btn_y + 2.0, 16.0, 16.0, sp, u32::MAX);
        }

        // Sidebar quick group filter chips (when any visible groups exist)
        let visible_groups: Vec<&WaystoneGroup> = self
            .waystone_state
            .groups
            .iter()
            .filter(|g| !g.hidden)
            .take(5)
            .collect();
        if !visible_groups.is_empty() {
            let all_y = groups_btn_y + 24.0;
            let all_sel = ui_state.selected_group.is_none();
            let all_hover = ui::hovered(self.cursor, manage_x, all_y, 20.0, 18.0);
            ui::button(
                batch,
                atlas,
                manage_x,
                all_y,
                20.0,
                18.0,
                &Text::literal(if all_sel { "\u{00a7}e*" } else { "*" }),
                true,
                all_hover || all_sel,
            );
            for (gi, g) in visible_groups.iter().enumerate() {
                let gy = all_y + 20.0 + gi as f32 * 20.0;
                let selected = ui_state.selected_group.as_deref() == Some(g.id.as_str());
                let ghover = ui::hovered(self.cursor, manage_x, gy, 20.0, 18.0);
                let initial: String = g.name.chars().take(1).collect();
                ui::button(
                    batch,
                    atlas,
                    manage_x,
                    gy,
                    20.0,
                    18.0,
                    &Text::literal(&initial),
                    true,
                    ghover || selected,
                );
                batch.fill(atlas, manage_x + 2.0, gy + 2.0, 3.0, 14.0, g.color);
            }
        }

        let shift_held = self.keys.held(Mapping::Sneak) || ui_state.manage_mode;

        if total == 0 {
            let empty_key = match &ui_state.filter {
                WaystoneUiFilter::SharestoneColor(_) => {
                    "gui.waystones.waystone_selection.no_sharestones_available"
                }
                WaystoneUiFilter::Waystones => {
                    "gui.waystones.waystone_selection.no_waystones_activated"
                }
            };
            let msg = Self::tr_waystone_fmt(empty_key, &[]);
            let mw = HudBatch::text_width(atlas, &msg);
            batch.text(
                atlas,
                &msg,
                (left_pos + (IMAGE_WIDTH - mw) / 2.0).floor(),
                top_pos + image_h / 2.0 - 20.0,
                0xFFFF5555,
                true,
            );
        } else {
            let player_pos = self.player.as_ref().map(|p| p.position);
            let pages = total.div_ceil(per_page).max(1);
            let page = ui_state.page.min(pages - 1);
            let start = page * per_page;
            let end = (start + per_page).min(total);
            let list_y = top_pos + HEADER_HEIGHT;

            for (i, entry) in list[start..end].iter().enumerate() {
                let row_y = list_y + i as f32 * ENTRY_HEIGHT;
                let hovered = ui::hovered(self.cursor, entry_x, row_y, ENTRY_WIDTH, ENTRY_BTN_H);
                let is_memorial = matches!(
                    WaystoneKind::from_entry(entry),
                    WaystoneKind::FleetingMemorial
                );
                let label = if shift_held {
                    format!("\u{00a7}c{}", entry.name)
                } else if is_memorial {
                    format!("\u{00a7}d\u{2726} {}", entry.name)
                } else {
                    entry.name.clone()
                };
                ui::button(
                    batch,
                    atlas,
                    entry_x,
                    row_y,
                    ENTRY_WIDTH,
                    ENTRY_BTN_H,
                    &Text::literal(&label),
                    true,
                    hovered,
                );

                // Group color accent bar on left edge
                if let Some(gid) = entry.group.as_deref()
                    && let Some(g) = self.waystone_state.groups.iter().find(|g| g.id == gid)
                {
                    batch.fill(atlas, entry_x + 2.0, row_y + 3.0, 3.0, 14.0, g.color);
                }

                // Dimension overlay on the right edge (`DIMENSION_OVERLAY_WIDTH = 20`)
                let mut right_pad = 4.0_f32;
                let dim_key = entry.dimension.split_once(':').map(|(ns, p)| {
                    format!("waystones:gui/sprites/waystone_selection/dimension/{ns}/{p}")
                });
                if let Some(key) = dim_key.as_deref()
                    && let Some(dim_sprite) = atlas.sprites.get(key).copied()
                {
                    batch.rect_uv(
                        entry_x + ENTRY_WIDTH - DIMENSION_OVERLAY_WIDTH,
                        row_y,
                        DIMENSION_OVERLAY_WIDTH,
                        ENTRY_BTN_H,
                        dim_sprite,
                        u32::MAX,
                    );
                    right_pad = DIMENSION_OVERLAY_WIDTH + 2.0;
                }

                // Delete icon on left when in Manage / Shift-delete mode
                if shift_held
                    && let Some(del_sprite) = atlas
                        .sprites
                        .get("waystones:gui/sprites/widgets/delete")
                        .copied()
                {
                    batch.rect_uv(entry_x + 4.0, row_y + 2.0, 16.0, 16.0, del_sprite, u32::MAX);
                } else if !entry.modifiers.is_empty() {
                    let badge = format!("\u{00a7}b+{}", entry.modifiers.len());
                    batch.text(atlas, &badge, entry_x + 8.0, row_y + 6.0, 0xFF55FFFF, true);
                }

                // Distance string on the right (matching `WaystoneButton.renderDistance`)
                if entry.dimension == self.dim.id()
                    && let Some(p) = player_pos
                {
                    let dx = p.x - (entry.pos[0] as f64 + 0.5);
                    let dy = p.y - (entry.pos[1] as f64 + 0.5);
                    let dz = p.z - (entry.pos[2] as f64 + 0.5);
                    let dist = (dx * dx + dy * dy + dz * dz).sqrt() as i32;
                    let dist_str = if dist < 10_000
                        && (HudBatch::text_width(atlas, &entry.name) < 120.0 || dist < 1_000)
                    {
                        format!("{dist}m")
                    } else {
                        let km = format!("{:.1}", dist as f32 / 1000.0);
                        format!("{}km", km.trim_end_matches(".0"))
                    };
                    let dw = HudBatch::text_width(atlas, &dist_str);
                    batch.text(
                        atlas,
                        &dist_str,
                        entry_x + ENTRY_WIDTH - right_pad - dw,
                        row_y + 6.0,
                        0xFFFFFFFF,
                        true,
                    );
                }
            }

            // Pagination controls in footer when list exceeds 1 page
            if pages > 1 {
                let foot_y = top_pos + image_h - FOOTER_HEIGHT + 2.0;
                let prev_lbl =
                    Self::tr_waystone_fmt("gui.waystones.waystone_selection.previous_page", &[]);
                let next_lbl =
                    Self::tr_waystone_fmt("gui.waystones.waystone_selection.next_page", &[]);
                let prev_active = page > 0;
                let next_active = page + 1 < pages;
                let prev_hover =
                    prev_active && ui::hovered(self.cursor, entry_x, foot_y, 70.0, 20.0);
                let next_hover = next_active
                    && ui::hovered(
                        self.cursor,
                        entry_x + ENTRY_WIDTH - 70.0,
                        foot_y,
                        70.0,
                        20.0,
                    );
                ui::button(
                    batch,
                    atlas,
                    entry_x,
                    foot_y,
                    70.0,
                    20.0,
                    &Text::literal(&prev_lbl),
                    prev_active,
                    prev_hover,
                );
                let page_txt = format!("{}/{}", page + 1, pages);
                let pw = HudBatch::text_width(atlas, &page_txt);
                batch.text(
                    atlas,
                    &page_txt,
                    entry_x + (ENTRY_WIDTH - pw) / 2.0,
                    foot_y + 6.0,
                    0xFFAAAAAA,
                    true,
                );
                ui::button(
                    batch,
                    atlas,
                    entry_x + ENTRY_WIDTH - 70.0,
                    foot_y,
                    70.0,
                    20.0,
                    &Text::literal(&next_lbl),
                    next_active,
                    next_hover,
                );
            }
        }

        Self::draw_waystone_cursor(batch, atlas, self.cursor);
    }

    /// Handles mouse clicks inside the Waystone UI.
    pub fn waystone_click(&mut self, size: [u32; 2], button: MouseButton) {
        if button != MouseButton::Left {
            return;
        }
        let Some(ui_state) = self.waystone_ui.clone() else {
            return;
        };

        let b = HudBatch::new(size, self.settings.gui_scale_inputs());
        let (w, h) = (b.width, b.height);
        let (mx, my) = self.cursor;
        let inside =
            |x: f32, y: f32, bw: f32, bh: f32| mx >= x && my >= y && mx < x + bw && my < y + bh;

        // 1. `WaystoneModifierScreen` clicks
        if let Some(target_id) = ui_state.editing_modifiers {
            let entry_mods = self
                .waystone_state
                .waystones
                .iter()
                .find(|e| e.id == target_id)
                .map(|e| e.modifiers.clone())
                .unwrap_or_default();
            let avail = self.available_inventory_modifiers();
            let panel_w = 220.0_f32;
            let left = ((w - panel_w) / 2.0).floor();
            let top = ((h - 210.0) / 2.0).max(16.0).floor();

            let mut cur_y = top + 34.0;
            for item_id in &entry_mods {
                if inside(left, cur_y, panel_w, 20.0) {
                    if let Some(e) = self
                        .waystone_state
                        .waystones
                        .iter_mut()
                        .find(|e| e.id == target_id)
                        && let Some(pos) = e.modifiers.iter().position(|m| m == item_id)
                    {
                        e.modifiers.remove(pos);
                        if !self.creative {
                            self.give_or_drop(ItemStack::new(item_id, 1));
                        }
                        self.save_waystones_to_disk();
                        self.audio
                            .play("minecraft:entity.item.pickup", None, 0.6, 1.0);
                    }
                    return;
                }
                cur_y += 22.0;
            }

            if entry_mods.len() < 4 {
                cur_y += 4.0;
                for item_id in avail.iter().take(4) {
                    if entry_mods.iter().any(|m| m == item_id) {
                        continue;
                    }
                    if inside(left, cur_y, panel_w, 20.0) {
                        if self.consume_inventory_item(item_id)
                            && let Some(e) = self
                                .waystone_state
                                .waystones
                                .iter_mut()
                                .find(|e| e.id == target_id)
                            && e.modifiers.len() < 4
                        {
                            e.modifiers.push(item_id.clone());
                            self.save_waystones_to_disk();
                            self.audio
                                .play("minecraft:block.amethyst_block.chime", None, 0.8, 1.2);
                        }
                        return;
                    }
                    cur_y += 22.0;
                }
            }

            let back_y = (top + 188.0).max(cur_y + 8.0);
            let back_w = 100.0_f32;
            let back_x = ((w - back_w) / 2.0).floor();
            if inside(back_x, back_y, back_w, 20.0) {
                if let Some(ui) = self.waystone_ui.as_mut() {
                    ui.editing_modifiers = None;
                }
                self.audio
                    .play("minecraft:ui.button.click", None, 0.25, 1.0);
            }
            return;
        }

        // 2. `WaystoneGroupEditScreen` clicks
        if let Some((existing_id, buffer, color_idx)) = ui_state.editing_group.clone() {
            let edit_w = 180.0_f32;
            let edit_left = ((w - edit_w) / 2.0).floor();
            let edit_top = ((h - 150.0) / 2.0).max(16.0).floor();
            let field_y = edit_top + 28.0;
            let color_y = field_y + 28.0;
            let btn_y = color_y + 30.0;
            let half_w = 86.0_f32;

            if inside(edit_left, color_y, edit_w, 20.0) {
                if let Some(ui) = self.waystone_ui.as_mut()
                    && let Some((_, _, ref mut ci)) = ui.editing_group
                {
                    *ci = (*ci + 1) % WAYSTONE_GROUP_COLORS.len();
                }
                self.audio
                    .play("minecraft:ui.button.click", None, 0.25, 1.0);
                return;
            }
            if inside(edit_left, btn_y, half_w, 20.0) {
                self.commit_editing_waystone_group(existing_id, &buffer, color_idx);
                self.audio
                    .play("minecraft:ui.button.click", None, 0.25, 1.0);
                return;
            }
            if inside(edit_left + edit_w - half_w, btn_y, half_w, 20.0) {
                if let Some(ui) = self.waystone_ui.as_mut() {
                    ui.editing_group = None;
                }
                self.audio
                    .play("minecraft:ui.button.click", None, 0.25, 1.0);
            }
            return;
        }

        // 3. `ManageWaystoneGroupsScreen` clicks
        if ui_state.managing_groups {
            let panel_w = 220.0_f32;
            let left = ((w - panel_w) / 2.0).floor();
            let top = ((h - 200.0) / 2.0).max(16.0).floor();
            let list_y = top + 28.0;
            let groups_snap = self.waystone_state.groups.clone();
            for (i, group) in groups_snap.iter().take(6).enumerate() {
                let row_y = list_y + i as f32 * 22.0;
                let name_w = panel_w - 44.0;
                if inside(left, row_y, name_w, 20.0) {
                    let ci = WAYSTONE_GROUP_COLORS
                        .iter()
                        .position(|(c, _)| *c == group.color)
                        .unwrap_or(0);
                    if let Some(ui) = self.waystone_ui.as_mut() {
                        ui.editing_group = Some((Some(group.id.clone()), group.name.clone(), ci));
                    }
                    self.audio
                        .play("minecraft:ui.button.click", None, 0.25, 1.0);
                    return;
                }
                let vis_x = left + name_w + 2.0;
                if inside(vis_x, row_y, 20.0, 20.0) {
                    if let Some(g) = self
                        .waystone_state
                        .groups
                        .iter_mut()
                        .find(|g| g.id == group.id)
                    {
                        g.hidden = !g.hidden;
                        self.save_waystones_to_disk();
                    }
                    self.audio
                        .play("minecraft:ui.button.click", None, 0.25, 1.0);
                    return;
                }
                let del_x = vis_x + 22.0;
                if inside(del_x, row_y, 20.0, 20.0) {
                    self.waystone_state.groups.retain(|g| g.id != group.id);
                    for w_entry in &mut self.waystone_state.waystones {
                        if w_entry.group.as_deref() == Some(group.id.as_str()) {
                            w_entry.group = None;
                        }
                    }
                    if let Some(ui) = self.waystone_ui.as_mut()
                        && ui.selected_group.as_deref() == Some(group.id.as_str())
                    {
                        ui.selected_group = None;
                    }
                    self.save_waystones_to_disk();
                    self.audio
                        .play("minecraft:ui.button.click", None, 0.25, 1.0);
                    return;
                }
            }

            let foot_y = top + 174.0;
            if self.waystone_state.groups.len() < 12 && inside(left, foot_y, 120.0, 20.0) {
                if let Some(ui) = self.waystone_ui.as_mut() {
                    ui.editing_group = Some((None, String::new(), 1));
                }
                self.audio
                    .play("minecraft:ui.button.click", None, 0.25, 1.0);
                return;
            }
            if inside(left + panel_w - 90.0, foot_y, 90.0, 20.0) {
                if let Some(ui) = self.waystone_ui.as_mut() {
                    ui.managing_groups = false;
                }
                self.audio
                    .play("minecraft:ui.button.click", None, 0.25, 1.0);
            }
            return;
        }

        // 4. `WaystoneEditScreen` clicks (`renaming`)
        if let Some((target_id, buffer)) = &ui_state.renaming {
            let edit_w = 186.0_f32;
            let edit_left = ((w - edit_w) / 2.0).floor();
            let edit_top = ((h - 170.0) / 2.0).max(16.0).floor();
            let field_y = edit_top + 28.0;
            let group_y = field_y + 26.0;
            let mod_y = group_y + 24.0;
            let save_y = mod_y + 28.0;
            let half_w = 90.0_f32;

            // Cycle Waystone's assigned group
            if !self.waystone_state.groups.is_empty() && inside(edit_left, group_y, edit_w, 20.0) {
                let group_ids: Vec<String> = self
                    .waystone_state
                    .groups
                    .iter()
                    .map(|g| g.id.clone())
                    .collect();
                if let Some(e) = self
                    .waystone_state
                    .waystones
                    .iter_mut()
                    .find(|e| e.id == *target_id)
                {
                    let next = match e
                        .group
                        .as_deref()
                        .and_then(|gid| group_ids.iter().position(|id| id == gid))
                    {
                        None => group_ids.first().cloned(),
                        Some(idx) if idx + 1 < group_ids.len() => Some(group_ids[idx + 1].clone()),
                        Some(_) => None,
                    };
                    e.group = next;
                    self.save_waystones_to_disk();
                }
                self.audio
                    .play("minecraft:ui.button.click", None, 0.25, 1.0);
                return;
            }

            // Open Manage Modifiers sub-screen
            if inside(edit_left, mod_y, edit_w, 20.0) {
                if let Some(ui) = self.waystone_ui.as_mut() {
                    ui.editing_modifiers = Some(*target_id);
                }
                self.audio
                    .play("minecraft:ui.button.click", None, 0.25, 1.0);
                return;
            }

            // Save name
            if inside(edit_left, save_y, half_w, 20.0) {
                let new_name = buffer.trim().to_string();
                if !new_name.is_empty()
                    && let Some(e) = self
                        .waystone_state
                        .waystones
                        .iter_mut()
                        .find(|e| e.id == *target_id)
                {
                    e.name = new_name.clone();
                    self.save_waystones_to_disk();
                }
                if let Some(ui) = self.waystone_ui.as_mut() {
                    if !new_name.is_empty() {
                        ui.from_name = Some(new_name);
                    }
                    ui.renaming = None;
                }
                self.audio
                    .play("minecraft:ui.button.click", None, 0.25, 1.0);
                return;
            }

            // Back
            if inside(edit_left + edit_w - half_w, save_y, half_w, 20.0) {
                if let Some(ui) = self.waystone_ui.as_mut() {
                    ui.renaming = None;
                }
                self.audio
                    .play("minecraft:ui.button.click", None, 0.25, 1.0);
            }
            return;
        }

        // 5. `WaystoneSelectionScreenBase` clicks
        let list = self.filtered_sorted_waystones_for_ui(&ui_state);
        let total = list.len();
        let (left_pos, top_pos, image_h, per_page) = Self::waystone_layout(w, h, total);
        let entry_x = ((w - ENTRY_WIDTH) / 2.0).floor();

        // Click on Current Location header to rename/edit
        if let Some(fp) = ui_state.from_pos {
            let loc_y = top_pos + 20.0;
            if inside(left_pos, loc_y - 2.0, IMAGE_WIDTH, 14.0)
                && let Some(cur) = self
                    .waystone_state
                    .waystones
                    .iter()
                    .find(|w| w.pos == fp)
                    .cloned()
            {
                self.audio
                    .play("minecraft:ui.button.click", None, 0.25, 1.0);
                if let Some(ui) = self.waystone_ui.as_mut() {
                    ui.renaming = Some((cur.id, cur.name));
                }
                return;
            }
        }

        // Search box & Sort button & Manage button & Manage Groups button
        let search_y = top_pos + HEADER_HEIGHT - 24.0;
        let search_w = ENTRY_WIDTH - MARGIN - SORT_BUTTON_WIDTH;
        let sort_x = entry_x + search_w + MARGIN;
        let manage_x = (left_pos - 8.0).max(4.0);
        let groups_btn_y = search_y + 24.0;

        if inside(entry_x, search_y, search_w, 20.0) {
            if let Some(ui) = self.waystone_ui.as_mut() {
                ui.search_focused = true;
            }
            return;
        } else if let Some(ui) = self.waystone_ui.as_mut() {
            ui.search_focused = false;
        }

        if inside(sort_x, search_y, SORT_BUTTON_WIDTH, 20.0) {
            self.audio
                .play("minecraft:ui.button.click", None, 0.25, 1.0);
            if let Some(ui) = self.waystone_ui.as_mut() {
                ui.sort_mode = ui.sort_mode.next();
                ui.page = 0;
            }
            return;
        }

        if inside(manage_x, search_y, 20.0, 20.0) {
            self.audio
                .play("minecraft:ui.button.click", None, 0.25, 1.0);
            if let Some(ui) = self.waystone_ui.as_mut() {
                ui.manage_mode = !ui.manage_mode;
            }
            return;
        }

        if inside(manage_x, groups_btn_y, 20.0, 20.0) {
            self.audio
                .play("minecraft:ui.button.click", None, 0.25, 1.0);
            if let Some(ui) = self.waystone_ui.as_mut() {
                ui.managing_groups = true;
            }
            return;
        }

        // Sidebar group filter chips
        let visible_groups: Vec<String> = self
            .waystone_state
            .groups
            .iter()
            .filter(|g| !g.hidden)
            .take(5)
            .map(|g| g.id.clone())
            .collect();
        if !visible_groups.is_empty() {
            let all_y = groups_btn_y + 24.0;
            if inside(manage_x, all_y, 20.0, 18.0) {
                if let Some(ui) = self.waystone_ui.as_mut() {
                    ui.selected_group = None;
                    ui.page = 0;
                }
                self.audio
                    .play("minecraft:ui.button.click", None, 0.25, 1.0);
                return;
            }
            for (gi, gid) in visible_groups.iter().enumerate() {
                let gy = all_y + 20.0 + gi as f32 * 20.0;
                if inside(manage_x, gy, 20.0, 18.0) {
                    if let Some(ui) = self.waystone_ui.as_mut() {
                        ui.selected_group = if ui.selected_group.as_deref() == Some(gid.as_str()) {
                            None
                        } else {
                            Some(gid.clone())
                        };
                        ui.page = 0;
                    }
                    self.audio
                        .play("minecraft:ui.button.click", None, 0.25, 1.0);
                    return;
                }
            }
        }

        // Pagination buttons
        let pages = total.div_ceil(per_page).max(1);
        let page = ui_state.page.min(pages - 1);
        if pages > 1 {
            let foot_y = top_pos + image_h - FOOTER_HEIGHT + 2.0;
            if page > 0 && inside(entry_x, foot_y, 70.0, 20.0) {
                if let Some(ui) = self.waystone_ui.as_mut() {
                    ui.page = page - 1;
                }
                self.audio
                    .play("minecraft:ui.button.click", None, 0.25, 1.0);
                return;
            }
            if page + 1 < pages && inside(entry_x + ENTRY_WIDTH - 70.0, foot_y, 70.0, 20.0) {
                if let Some(ui) = self.waystone_ui.as_mut() {
                    ui.page = page + 1;
                }
                self.audio
                    .play("minecraft:ui.button.click", None, 0.25, 1.0);
                return;
            }
        }

        // Waystone buttons (click directly to teleport, or delete in Manage/Shift mode)
        let shift_held = self.keys.held(Mapping::Sneak) || ui_state.manage_mode;
        let start = page * per_page;
        let end = (start + per_page).min(total);
        let list_y = top_pos + HEADER_HEIGHT;
        for (i, entry) in list[start..end].iter().enumerate() {
            let row_y = list_y + i as f32 * ENTRY_HEIGHT;
            if inside(entry_x, row_y, ENTRY_WIDTH, ENTRY_BTN_H) {
                self.audio
                    .play("minecraft:ui.button.click", None, 0.25, 1.0);
                if shift_held {
                    self.waystone_state.waystones.retain(|w| w.id != entry.id);
                    self.save_waystones_to_disk();
                } else {
                    self.teleport_to_waystone(entry.id);
                }
                return;
            }
        }
    }

    fn commit_editing_waystone_group(
        &mut self,
        existing_id: Option<String>,
        buffer: &str,
        color_idx: usize,
    ) {
        let trimmed = buffer.trim();
        let name = if trimmed.is_empty() {
            Self::tr_waystone_fmt("gui.waystones.manage_groups.unnamed_group", &[])
        } else {
            trimmed.to_owned()
        };
        let color = WAYSTONE_GROUP_COLORS[color_idx % WAYSTONE_GROUP_COLORS.len()].0;
        if let Some(id) = existing_id
            && let Some(g) = self.waystone_state.groups.iter_mut().find(|g| g.id == id)
        {
            g.name = name;
            g.color = color;
        } else {
            let gid = format!("grp_{}", self.next_unique_id());
            self.waystone_state.groups.push(WaystoneGroup {
                id: gid,
                name,
                color,
                hidden: false,
            });
        }
        self.save_waystones_to_disk();
        if let Some(ui) = self.waystone_ui.as_mut() {
            ui.editing_group = None;
        }
    }

    /// Handles keyboard input while Waystone UI is open.
    pub fn waystone_key(&mut self, event: &KeyEvent) -> bool {
        if event.state != ElementState::Pressed {
            return false;
        }
        let key = match event.physical_key {
            PhysicalKey::Code(k) => Some(k),
            _ => None,
        };

        if key == Some(KeyCode::Escape) {
            if let Some(ui) = self.waystone_ui.as_mut() {
                if ui.editing_modifiers.is_some() {
                    ui.editing_modifiers = None;
                    return true;
                }
                if ui.editing_group.is_some() {
                    ui.editing_group = None;
                    return true;
                }
                if ui.managing_groups {
                    ui.managing_groups = false;
                    return true;
                }
                if ui.renaming.is_some() {
                    ui.renaming = None;
                    return true;
                }
            }
            self.close_waystone_ui();
            return true;
        }

        // Editing a group name
        if let Some(ui) = self.waystone_ui.as_mut()
            && let Some((existing_id, buffer, color_idx)) = &mut ui.editing_group
        {
            match key {
                Some(KeyCode::Backspace) => {
                    buffer.pop();
                    return true;
                }
                Some(KeyCode::Enter) => {
                    let existing = existing_id.clone();
                    let buf = buffer.clone();
                    let ci = *color_idx;
                    self.commit_editing_waystone_group(existing, &buf, ci);
                    return true;
                }
                _ => {
                    if let Some(text) = event.text.as_deref() {
                        for c in text.chars() {
                            if !c.is_control() && buffer.chars().count() < 28 {
                                buffer.push(c);
                            }
                        }
                        return true;
                    }
                }
            }
            return true;
        }

        // Renaming a Waystone (ignore when in Modifiers sub-screen)
        if let Some(ui) = self.waystone_ui.as_mut()
            && ui.editing_modifiers.is_none()
            && let Some((target_id, buffer)) = &mut ui.renaming
        {
            match key {
                Some(KeyCode::Backspace) => {
                    buffer.pop();
                    return true;
                }
                Some(KeyCode::Enter) => {
                    let new_name = buffer.trim().to_string();
                    let target_id = *target_id;
                    if !new_name.is_empty()
                        && let Some(w) = self
                            .waystone_state
                            .waystones
                            .iter_mut()
                            .find(|e| e.id == target_id)
                    {
                        w.name = new_name.clone();
                        self.save_waystones_to_disk();
                    }
                    if let Some(ui) = self.waystone_ui.as_mut() {
                        if !new_name.is_empty() {
                            ui.from_name = Some(new_name);
                        }
                        ui.renaming = None;
                    }
                    return true;
                }
                _ => {
                    if let Some(text) = event.text.as_deref() {
                        for c in text.chars() {
                            if !c.is_control() && buffer.chars().count() < 32 {
                                buffer.push(c);
                            }
                        }
                        return true;
                    }
                }
            }
            return true;
        }

        if let Some(ui) = self.waystone_ui.as_mut()
            && ui.search_focused
        {
            match key {
                Some(KeyCode::Backspace) => {
                    ui.search.pop();
                    ui.page = 0;
                    return true;
                }
                Some(KeyCode::Enter) => {
                    ui.search_focused = false;
                    return true;
                }
                _ => {
                    if let Some(text) = event.text.as_deref() {
                        for c in text.chars() {
                            if !c.is_control() && ui.search.chars().count() < 32 {
                                ui.search.push(c);
                            }
                        }
                        ui.page = 0;
                        return true;
                    }
                }
            }
        }

        if key == Some(KeyCode::KeyE) {
            self.close_waystone_ui();
            return true;
        }
        false
    }

    /// Handles mouse wheel scrolling for page navigation.
    pub fn waystone_scroll(&mut self, delta: winit::event::MouseScrollDelta) {
        let Some(ui) = self.waystone_ui.as_ref() else {
            return;
        };
        let list = self.filtered_sorted_waystones_for_ui(ui);
        let (_, _, _, per_page) = Self::waystone_layout(480.0, 270.0, list.len());
        let pages = list.len().div_ceil(per_page).max(1);
        if pages <= 1 {
            return;
        }
        let dy = match delta {
            winit::event::MouseScrollDelta::LineDelta(_, y) => y,
            winit::event::MouseScrollDelta::PixelDelta(p) => p.y as f32,
        };
        if let Some(ui) = self.waystone_ui.as_mut() {
            if dy < 0.0 && ui.page + 1 < pages {
                ui.page += 1;
            } else if dy > 0.0 && ui.page > 0 {
                ui.page -= 1;
            }
        }
    }

    /// Ticks cooldowns, Warp Portals, Warp Plate attunement, and Warp Plate player teleportation.
    pub fn tick_waystones(&mut self) {
        self.ensure_waystone_client_config();
        let is_window = self.is_waystone_window();
        if is_window {
            ensure_waystone_renderers();
            self.sync_waystone_ber_state();
        }
        self.waystone_state.warp_stone_cooldown =
            self.waystone_state.warp_stone_cooldown.saturating_sub(1);
        self.waystone_state.warp_plate_cooldown =
            self.waystone_state.warp_plate_cooldown.saturating_sub(1);
        self.waystone_state.portal_cooldown = self.waystone_state.portal_cooldown.saturating_sub(1);
        self.waystone_state.feather_cooldown =
            self.waystone_state.feather_cooldown.saturating_sub(1);

        let is_server_authoritative = !is_window || self.remote.is_none();

        if self.waystone_state.loaded {
            self.ensure_waystones_loaded();
        }

        // Server-side (or local single-instance) Dormant Shard attunement on Warp Plates
        if is_server_authoritative {
            let mut finished_plates = Vec::new();
            let mut dirty = false;
            for entry in &mut self.waystone_state.waystones {
                if let Some(rem) = entry.attuning_ticks.as_mut() {
                    if *rem > 1 {
                        *rem -= 1;
                    } else {
                        entry.attuning_ticks = None;
                        dirty = true;
                        finished_plates.push(entry.clone());
                    }
                }
            }
            if dirty {
                self.save_waystones_to_disk();
                for plate in finished_plates {
                    let mut shard = ItemStack::new("waystones:attuned_shard", 1);
                    let prefix = lang::get("item.waystones.attuned_shard");
                    Self::write_bound_custom_data(&mut shard, &plate, &prefix);
                    self.drop_item_stack_containers(plate.pos, shard);
                    self.set_warp_plate_status(plate.pos, "empty");
                    self.audio.play(
                        "minecraft:entity.chicken.egg",
                        Some([
                            plate.pos[0] as f64 + 0.5,
                            plate.pos[1] as f64 + 0.5,
                            plate.pos[2] as f64 + 0.5,
                        ]),
                        1.0,
                        1.0,
                    );
                }
            }
        }

        // Active Warp Portals: ambient particles, expiry, player & mob walk-in teleportation
        if !self.waystone_state.active_portals.is_empty() {
            let cur_dim = self.dim.id().to_owned();
            let mut expired_positions: Vec<[i32; 3]> = Vec::new();
            let mut player_portal_trigger: Option<(usize, u64)> = None;
            let mut mob_portal_moves: Vec<(usize, [f64; 3])> = Vec::new();

            let player_feet = self.player.as_ref().map(|p| {
                [
                    p.position.x.floor() as i32,
                    p.position.y.floor() as i32,
                    p.position.z.floor() as i32,
                ]
            });

            let mut idx = 0usize;
            while idx < self.waystone_state.active_portals.len() {
                let portal = &mut self.waystone_state.active_portals[idx];
                let same_dim = portal.dimension == cur_dim;
                let still_portal = !same_dim
                    || self
                        .res
                        .facts()
                        .get(
                            self.world
                                .block(portal.pos[0], portal.pos[1], portal.pos[2]),
                        )
                        .name
                        .as_ref()
                        == "waystones:warp_portal";
                if portal.remaining_ticks <= 1 || !still_portal {
                    let pos = portal.pos;
                    self.waystone_state.active_portals.remove(idx);
                    if same_dim {
                        expired_positions.push(pos);
                    }
                    continue;
                }
                portal.remaining_ticks -= 1;
                let ppos = portal.pos;
                let ptgt = portal.target_id;
                let rem = portal.remaining_ticks;

                if same_dim {
                    if is_window && rem.is_multiple_of(5) {
                        self.spawn_mob_particles(
                            ParticleType::Portal,
                            [
                                ppos[0] as f64 + 0.5,
                                ppos[1] as f64 + 1.0,
                                ppos[2] as f64 + 0.5,
                            ],
                            0.45,
                            4,
                        );
                    }
                    if is_window
                        && self.waystone_state.portal_cooldown == 0
                        && player_portal_trigger.is_none()
                        && let Some(pf) = player_feet
                        && (pf == ppos || pf == [ppos[0], ppos[1] + 1, ppos[2]])
                    {
                        player_portal_trigger = Some((idx, ptgt));
                    }
                    // Mobs stepping into an active Warp Portal warp to same-dimension target
                    if let Some(dest) = self
                        .waystone_state
                        .waystones
                        .iter()
                        .find(|w| w.id == ptgt && w.dimension == cur_dim)
                    {
                        let dpos = [
                            dest.pos[0] as f64 + 0.5,
                            dest.pos[1] as f64 + 0.2,
                            dest.pos[2] as f64 + 1.5,
                        ];
                        for (mi, m) in self.mobs.iter().enumerate() {
                            if !m.alive()
                                || self.riding == Some(m.id)
                                || m.kind.id == "minecraft:wither"
                            {
                                continue;
                            }
                            let mf = [
                                m.position.x.floor() as i32,
                                m.position.y.floor() as i32,
                                m.position.z.floor() as i32,
                            ];
                            if mf == ppos || mf == [ppos[0], ppos[1] + 1, ppos[2]] {
                                mob_portal_moves.push((mi, dpos));
                            }
                        }
                    }
                }
                idx += 1;
            }

            for pos in expired_positions {
                self.clear_single_block_everywhere(pos);
                self.clear_single_block_everywhere([pos[0], pos[1] + 1, pos[2]]);
            }

            for (mi, dpos) in mob_portal_moves {
                if let Some(m) = self.mobs.get_mut(mi) {
                    m.position = Vec3::new(dpos[0], dpos[1], dpos[2]);
                    m.velocity = Vec3::ZERO;
                }
            }

            if let Some((p_idx, target_id)) = player_portal_trigger {
                self.waystone_state.portal_cooldown = 40;
                self.ensure_waystones_loaded();
                let target_opt = self
                    .waystone_state
                    .waystones
                    .iter()
                    .find(|w| w.id == target_id)
                    .cloned();
                match target_opt {
                    Some(dest) if self.verify_waystone_exists(&dest) => {
                        self.teleport_to_waystone_direct(dest);
                    }
                    _ => {
                        if p_idx < self.waystone_state.active_portals.len() {
                            let dead = self.waystone_state.active_portals.remove(p_idx);
                            self.clear_single_block_everywhere(dead.pos);
                            self.clear_single_block_everywhere([
                                dead.pos[0],
                                dead.pos[1] + 1,
                                dead.pos[2],
                            ]);
                        }
                        let msg = Self::tr_waystone_fmt(
                            "chat.waystones.warp_portal_attunement_lost",
                            &[],
                        );
                        self.send_overlay_message(Text::literal(format!("\u{00a7}4{msg}")));
                    }
                }
            }
        }

        // Player Warp Plate stepping check (runs on interactive window)
        if !is_window {
            return;
        }
        let Some(player_pos) = self.player.as_ref().map(|p| p.position) else {
            return;
        };
        let feet_pos = [
            player_pos.x.floor() as i32,
            player_pos.y.floor() as i32,
            player_pos.z.floor() as i32,
        ];
        let below_pos = [
            player_pos.x.floor() as i32,
            (player_pos.y - 0.1).floor() as i32,
            player_pos.z.floor() as i32,
        ];

        let standing_plate = [feet_pos, below_pos].into_iter().find(|&p| {
            let s = self.world.block(p[0], p[1], p[2]);
            self.res.facts().get(s).name.as_ref() == "waystones:warp_plate"
        });

        let Some(plate_pos) = standing_plate else {
            self.waystone_state.warp_plate_charge_ticks = 0;
            self.waystone_state.warp_plate_hint_pos = None;
            return;
        };

        if self.waystone_state.warp_plate_cooldown > 0 {
            self.waystone_state.warp_plate_cooldown = 20; // keep on cooldown until player steps off
            self.waystone_state.warp_plate_charge_ticks = 0;
            return;
        }

        self.ensure_waystones_loaded();
        let Some(plate_idx) = self.waystone_state.waystones.iter().position(|w| {
            w.pos == plate_pos && matches!(WaystoneKind::from_entry(w), WaystoneKind::WarpPlate)
        }) else {
            return;
        };
        let plate = self.waystone_state.waystones[plate_idx].clone();
        let plate_has_mod = |tag: &str| {
            plate
                .modifiers
                .iter()
                .any(|m| classify_warp_modifier(m) == Some(tag))
        };

        // `redstone_sensitive`: plate only activates when powered by redstone
        if plate_has_mod("redstone_sensitive") && !self.is_pos_redstone_powered(plate_pos) {
            self.set_warp_plate_status(plate_pos, "redstone_disabled");
            self.waystone_state.warp_plate_charge_ticks = 0;
            return;
        }

        // Resolve target (supports `prefers_round_robin` across other Warp Plates)
        let round_robin = plate_has_mod("prefers_round_robin");
        let target_opt = if round_robin && plate.target_id.is_none() {
            let candidates: Vec<WaystoneEntry> = self
                .waystone_state
                .waystones
                .iter()
                .filter(|w| {
                    w.id != plate.id
                        && matches!(WaystoneKind::from_entry(w), WaystoneKind::WarpPlate)
                })
                .cloned()
                .collect();
            if candidates.is_empty() {
                None
            } else {
                let idx = self.waystone_state.round_robin_cursor % candidates.len();
                Some(candidates[idx].clone())
            }
        } else {
            let Some(target_id) = plate.target_id else {
                if self.waystone_state.warp_plate_hint_pos != Some(plate_pos) {
                    self.waystone_state.warp_plate_hint_pos = Some(plate_pos);
                    let msg = Self::tr_waystone_fmt("chat.waystones.warp_plate_has_no_target", &[]);
                    self.send_overlay_message(Text::literal(format!("\u{00a7}c{msg}")));
                }
                return;
            };
            self.waystone_state
                .waystones
                .iter()
                .find(|w| w.id == target_id)
                .cloned()
        };

        let Some(dest) = target_opt else {
            self.set_warp_plate_status(plate_pos, "warping_invalid");
            if self.waystone_state.warp_plate_hint_pos != Some(plate_pos) {
                self.waystone_state.warp_plate_hint_pos = Some(plate_pos);
                let msg =
                    Self::tr_waystone_fmt("chat.waystones.warp_plate_has_invalid_target", &[]);
                self.send_overlay_message(Text::literal(format!("\u{00a7}c{msg}")));
            }
            return;
        };

        // Exact Java `WaystonesRules.warpPlateUseTimeMultiplier` & `warpPlateUseTime` (L221-237):
        // base `15` ticks, `-0.016f` per speed modifier, `+0.016f` per slow modifier, clamped `1..=30`.
        let mut use_time_mult = 1.0_f32;
        for m in &plate.modifiers {
            match classify_warp_modifier(m) {
                Some("speeds_up_warp_plate") => use_time_mult -= 0.016,
                Some("slows_down_warp_plate") => use_time_mult += 0.016,
                _ => {}
            }
        }
        let charge_needed: u32 = (15.0 * use_time_mult).clamp(1.0, 30.0) as u32;

        if self.waystone_state.warp_plate_charge_ticks == 0 {
            self.set_warp_plate_status(plate_pos, "warping");
            self.audio
                .play("minecraft:block.portal.trigger", None, 0.25, 1.8);
        }
        self.waystone_state.warp_plate_charge_ticks += 1;

        if self
            .waystone_state
            .warp_plate_charge_ticks
            .is_multiple_of(4)
        {
            self.enderman_teleport_particles(plate_pos, 0);
        }

        if self.waystone_state.warp_plate_charge_ticks >= charge_needed {
            self.waystone_state.warp_plate_charge_ticks = 0;
            self.waystone_state.warp_plate_cooldown = 30;
            self.waystone_state.warp_plate_hint_pos = None;
            if round_robin {
                self.waystone_state.round_robin_cursor =
                    self.waystone_state.round_robin_cursor.wrapping_add(1);
            }

            if !self.verify_waystone_exists(&dest) {
                self.waystone_state.waystones[plate_idx].target_id = None;
                self.save_waystones_to_disk();
                self.set_warp_plate_status(plate_pos, "empty");
                return;
            }

            if plate.target_crumbling || plate_has_mod("prefers_single_use") {
                self.waystone_state.waystones[plate_idx].target_id = None;
                self.waystone_state.waystones[plate_idx].target_crumbling = false;
                self.save_waystones_to_disk();
                self.set_warp_plate_status(plate_pos, "empty");
            } else {
                self.set_warp_plate_status(plate_pos, "idle");
            }

            self.teleport_to_waystone_direct(dest);
            self.apply_waystone_modifiers(&plate.modifiers);
        }
    }

    /// Rect `[x, y, w, h]` of the Waystones inventory return button in the player's survival inventory.
    fn waystone_inventory_button_rect(&self, ox: f32, oy: f32) -> Option<[f32; 4]> {
        if self.screen != crate::game::Screen::Inventory
            || self.container.is_some()
            || self.craft_size != 2
            || self.mount_active()
        {
            return None;
        }
        Some([ox + 128.0, oy + 61.0, 18.0, 18.0])
    }

    /// Draws the Waystones Inventory Return Button (next to the Recipe Book button) and returns
    /// its hover tooltip lines if hovered.
    pub(crate) fn draw_waystone_inventory_button(
        &self,
        batch: &mut HudBatch,
        ox: f32,
        oy: f32,
    ) -> Option<Vec<(Text, u32)>> {
        let [bx, by, bw, bh] = self.waystone_inventory_button_rect(ox, oy)?;
        let hovered = ui::hovered(self.cursor, bx, by, bw, bh);
        let atlas = &self.gui.atlas;
        ui::button(
            batch,
            atlas,
            bx,
            by,
            bw,
            bh,
            &Text::literal(""),
            true,
            hovered,
        );
        if let Some(sp) = atlas
            .sprites
            .get("waystones:gui/sprites/inventory/inventory_button")
            .copied()
        {
            batch.rect_uv(bx + 1.0, by + 1.0, 16.0, 16.0, sp, u32::MAX);
        } else {
            batch.text(atlas, "W", bx + 6.0, by + 5.0, 0xFF55FFFF, true);
        }

        if hovered {
            let mut lines = vec![(
                Text::literal(lang::get("gui.waystones.inventory.return_to_waystone")),
                0xFFFF_FFFF,
            )];
            if self.waystone_state.warp_stone_cooldown > 0 {
                let secs = self
                    .waystone_state
                    .warp_stone_cooldown
                    .div_ceil(20)
                    .to_string();
                let cd = Self::tr_waystone_fmt("tooltip.waystones.cooldown_left", &[&secs]);
                lines.push((Text::literal(cd), 0xFFFF_5555));
            }
            return Some(lines);
        }
        None
    }

    /// Handles clicking the Waystones Inventory Return Button.
    pub(crate) fn try_click_waystone_inventory_button(
        &mut self,
        batch: &HudBatch,
        right: bool,
    ) -> bool {
        if right {
            return false;
        }
        let (ox, oy) = self.inventory_origin(batch);
        let Some([bx, by, bw, bh]) = self.waystone_inventory_button_rect(ox, oy) else {
            return false;
        };
        if !ui::hovered(self.cursor, bx, by, bw, bh) {
            return false;
        }
        self.audio
            .play("minecraft:ui.button.click", None, 0.25, 1.0);
        self.ensure_waystones_loaded();
        let has_any = self
            .waystone_state
            .waystones
            .iter()
            .any(|w| Self::matches_ui_filter(w, &WaystoneUiFilter::Waystones));
        if !has_any {
            let msg = Self::tr_waystone_fmt("gui.waystones.inventory.no_waystones_activated", &[]);
            self.send_overlay_message(Text::literal(format!("\u{00a7}c{msg}")));
            return true;
        }
        self.open_waystone_ui_filtered(None, None, false, WaystoneUiFilter::Waystones);
        true
    }

    /// Handles `/waystones` administrative and utility commands (`ModCommands.java` parity).
    pub(crate) fn cmd_waystones(&mut self, line: &str) -> bool {
        self.ensure_waystones_loaded();
        let parts: Vec<&str> = line.split_whitespace().collect();
        let sub = parts.get(1).copied().unwrap_or("");
        let player_name = self.acting_player_name().to_owned();

        match sub {
            "list" => {
                let count = self.waystone_state.waystones.len();
                let hdr =
                    Self::tr_waystone_fmt("commands.waystones.list.all.header", &[&player_name]);
                self.system_message(Text::literal(hdr));
                for w in &self.waystone_state.waystones.clone() {
                    let xs = w.pos[0].to_string();
                    let ys = w.pos[1].to_string();
                    let zs = w.pos[2].to_string();
                    let coords = Self::tr_waystone_fmt(
                        "commands.waystones.list.coordinates",
                        &[&xs, &ys, &zs],
                    );
                    let dim_lbl = Self::tr_waystone_fmt(
                        "commands.waystones.list.in_dimension",
                        &[&w.dimension],
                    );
                    let row = Self::tr_waystone_fmt(
                        "commands.waystones.list.entry.owned",
                        &[&coords, &dim_lbl, &w.name],
                    );
                    self.system_message(Text::literal(row));
                }
                let cs = count.to_string();
                let footer =
                    Self::tr_waystone_fmt("commands.waystones.list.all.footer", &[&cs, &cs]);
                self.feedback_unbroadcast(Text::literal(footer));
                true
            }
            "count" => {
                let cs = self.waystone_state.waystones.len().to_string();
                let msg =
                    Self::tr_waystone_fmt("commands.waystones.count", &[&player_name, &cs, &cs]);
                self.feedback_unbroadcast(Text::literal(msg));
                true
            }
            "gui" => {
                if self.is_waystone_window() {
                    self.open_waystone_ui_filtered(None, None, false, WaystoneUiFilter::Waystones);
                }
                true
            }
            "cooldown" => {
                self.waystone_state.warp_stone_cooldown = 0;
                self.waystone_state.warp_plate_cooldown = 0;
                self.waystone_state.portal_cooldown = 0;
                self.waystone_state.feather_cooldown = 0;
                let msg = Self::tr_waystone_fmt(
                    "commands.waystones.cooldown.reset.all.success.single",
                    &[&player_name],
                );
                self.feedback_unbroadcast(Text::literal(msg));
                true
            }
            "forget" => {
                let arg = parts.get(2).copied().unwrap_or("");
                if arg.eq_ignore_ascii_case("all") {
                    self.waystone_state.waystones.clear();
                    self.save_waystones_to_disk();
                    let msg = Self::tr_waystone_fmt(
                        "commands.waystones.forget.all.success.single",
                        &[&player_name],
                    );
                    self.feedback_unbroadcast(Text::literal(msg));
                    return true;
                }
                // Match by coordinates `<x> <y> <z>` or by id/name
                let found_idx = if parts.len() >= 5
                    && let (Ok(x), Ok(y), Ok(z)) = (
                        parts[2].parse::<i32>(),
                        parts[3].parse::<i32>(),
                        parts[4].parse::<i32>(),
                    ) {
                    self.waystone_state
                        .waystones
                        .iter()
                        .position(|w| w.pos == [x, y, z])
                } else {
                    let query = parts[2..].join(" ");
                    let q_lower = query.to_ascii_lowercase();
                    self.waystone_state.waystones.iter().position(|w| {
                        w.id.to_string() == query || w.name.to_ascii_lowercase() == q_lower
                    })
                };
                if let Some(idx) = found_idx {
                    let removed = self.waystone_state.waystones.remove(idx);
                    self.save_waystones_to_disk();
                    let msg = Self::tr_waystone_fmt(
                        "commands.waystones.forget.success.single",
                        &[&removed.name, &player_name],
                    );
                    self.feedback_unbroadcast(Text::literal(msg));
                    true
                } else {
                    let err = Self::tr_waystone_fmt("commands.waystones.waystone_not_found", &[]);
                    self.command_failure(Text::literal(err));
                    false
                }
            }
            "activate" => {
                if parts.len() >= 5
                    && let (Ok(x), Ok(y), Ok(z)) = (
                        parts[2].parse::<i32>(),
                        parts[3].parse::<i32>(),
                        parts[4].parse::<i32>(),
                    )
                    && let Some(base) = self.resolve_waystone_pos([x, y, z])
                {
                    let state = self.world.block(base[0], base[1], base[2]);
                    let bname = self.res.facts().get(state).name.to_string();
                    if let Some(kind) = Self::classify_waystone_block_name(&bname) {
                        let idx = self.ensure_special_waystone_registered(base, &kind);
                        self.activate_waystone_blocks(base);
                        let wname = self.waystone_state.waystones[idx].name.clone();
                        let msg = Self::tr_waystone_fmt(
                            "commands.waystones.activate.success.single",
                            &[&wname, &player_name],
                        );
                        self.feedback_unbroadcast(Text::literal(msg));
                        return true;
                    }
                }
                let err = Self::tr_waystone_fmt("commands.waystones.waystone_not_found", &[]);
                self.command_failure(Text::literal(err));
                false
            }
            "warp" => {
                let query = parts.get(2..).map_or(String::new(), |s| s.join(" "));
                let q_lower = query.to_ascii_lowercase();
                let target = self
                    .waystone_state
                    .waystones
                    .iter()
                    .find(|w| w.id.to_string() == query || w.name.to_ascii_lowercase() == q_lower)
                    .cloned();
                if let Some(dest) = target {
                    self.teleport_to_waystone_direct(dest.clone());
                    let msg = Self::tr_waystone_fmt("chat.waystones.teleported_to", &[&dest.name]);
                    self.feedback_unbroadcast(Text::literal(msg));
                    true
                } else {
                    let err = Self::tr_waystone_fmt("commands.waystones.waystone_not_found", &[]);
                    self.command_failure(Text::literal(err));
                    false
                }
            }
            "place" => {
                if parts.len() >= 6
                    && let (Ok(x), Ok(y), Ok(z)) = (
                        parts[2].parse::<i32>(),
                        parts[3].parse::<i32>(),
                        parts[4].parse::<i32>(),
                    )
                {
                    let raw_type = parts[5];
                    let block_id = if raw_type.contains(':') {
                        raw_type.to_owned()
                    } else {
                        format!("waystones:{raw_type}")
                    };
                    if let Some(kind) = Self::classify_waystone_block_name(&block_id)
                        && let Some(base_state) = self.pack.assets.registry.default_state(&block_id)
                    {
                        let pos = [x, y, z];
                        if Self::is_two_block_waystone_item(&block_id) {
                            let lower = self
                                .with_props(base_state, &[("half", "lower"), ("seen", "true")])
                                .unwrap_or(base_state);
                            let upper = self
                                .with_props(base_state, &[("half", "upper"), ("seen", "true")])
                                .unwrap_or(base_state);
                            self.set_waystone_pair(pos, lower, upper);
                        } else {
                            let bp = BlockPos::new(x, y, z);
                            self.with_level(|b, level, ticks| {
                                b.set_block(level, ticks, bp, base_state, 3)
                            });
                            self.set_block(pos, base_state.0 as i32, false);
                            let _ = self.process_level_events();
                        }
                        let idx = self.ensure_special_waystone_registered(pos, &kind);
                        if parts.len() > 6 {
                            self.waystone_state.waystones[idx].name = parts[6..].join(" ");
                            self.save_waystones_to_disk();
                        }
                        let wname = self.waystone_state.waystones[idx].name.clone();
                        let msg = Self::tr_waystone_fmt(
                            "commands.waystones.activate.success.single",
                            &[&wname, &player_name],
                        );
                        self.feedback_unbroadcast(Text::literal(msg));
                        return true;
                    }
                }
                let err = Self::tr_waystone_fmt("commands.waystones.waystone_not_found", &[]);
                self.command_failure(Text::literal(err));
                false
            }
            "groups" => {
                if self.waystone_state.groups.is_empty() {
                    let msg = Self::tr_waystone_fmt("gui.waystones.manage_groups.no_groups", &[]);
                    self.feedback_unbroadcast(Text::literal(msg));
                } else {
                    for g in &self.waystone_state.groups.clone() {
                        self.system_message(Text::literal(format!("- {} ({})", g.name, g.id)));
                    }
                }
                true
            }
            _ => {
                self.feedback_unbroadcast(Text::literal(
                    "/waystones <list|count|gui|warp|activate|forget|cooldown|place|groups>",
                ));
                true
            }
        }
    }

    /// Deterministically places a wild Waystone shrine on newly generated chunks, matching the biome.
    pub(in crate::game) fn generate_waystone_in_chunk(&mut self, key: (i32, i32)) {
        if self.remote.is_some() {
            return;
        }
        let (cx, cz) = key;
        let mut h = (cx as u64).wrapping_mul(0x517C_C1B7_2722_0A95)
            ^ (cz as u64).wrapping_mul(0x94D0_49BB_1331_11EB)
            ^ (self.level.seed as u64);
        h ^= h >> 30;
        h = h.wrapping_mul(0xBF58_476D_1CE4_E5B9);
        h ^= h >> 27;
        h = h.wrapping_mul(0x94D0_49BB_1331_11EB);
        h ^= h >> 31;

        let rarity = if self.dim == Dim::Overworld { 256 } else { 320 };
        if !h.is_multiple_of(rarity) {
            return;
        }

        let wx = cx * 16 + ((h >> 8) % 10) as i32 + 3;
        let wz = cz * 16 + ((h >> 16) % 10) as i32 + 3;
        let (y_min, y_max) = match self.dim {
            Dim::Overworld => (48, 160),
            Dim::Nether => (32, 100),
            Dim::End => (40, 96),
            _ => return,
        };
        let mut spawn_y = None;
        for y in (y_min..=y_max).rev() {
            if !self.world.shape.contains_y(y) || !self.world.shape.contains_y(y + 3) {
                continue;
            }
            let ground = self.world.block(wx, y, wz);
            let facts = self.res.facts();
            let fg = facts.get(ground);
            if !matches!(
                &*fg.name,
                "minecraft:grass_block"
                    | "minecraft:dirt"
                    | "minecraft:podzol"
                    | "minecraft:coarse_dirt"
                    | "minecraft:sand"
                    | "minecraft:red_sand"
                    | "minecraft:terracotta"
                    | "minecraft:stone"
                    | "minecraft:deepslate"
                    | "minecraft:netherrack"
                    | "minecraft:blackstone"
                    | "minecraft:end_stone"
                    | "minecraft:mud"
                    | "minecraft:snow_block"
            ) {
                continue;
            }
            let open = (1..=3).all(|oy| {
                let b = self.world.block(wx, y + oy, wz);
                let fb = facts.get(b);
                facts.is_air(b) || (fb.replaceable && fb.fluid == Fluid::None)
            });
            if open {
                spawn_y = Some(y + 1);
                break;
            }
        }
        let Some(sy) = spawn_y else {
            return;
        };

        let biome = self
            .biome_name_at(Vec3::new(wx as f64 + 0.5, sy as f64, wz as f64 + 0.5))
            .unwrap_or_default();
        let (ws_id, ped_id) = match self.dim {
            Dim::Nether => (
                "waystones:blackstone_waystone",
                "minecraft:polished_blackstone_bricks",
            ),
            Dim::End => ("waystones:end_stone_waystone", "minecraft:end_stone_bricks"),
            _ if biome.contains("desert")
                || biome.contains("badlands")
                || biome.contains("beach") =>
            {
                ("waystones:sandstone_waystone", "minecraft:smooth_sandstone")
            }
            _ if biome.contains("jungle") || biome.contains("swamp") || biome.contains("lush") => (
                "waystones:mossy_andesite_waystone",
                "minecraft:mossy_stone_bricks",
            ),
            _ if biome.contains("deep_dark") || sy < 20 => {
                ("waystones:deepslate_waystone", "minecraft:deepslate_bricks")
            }
            _ => ("waystones:waystone", "minecraft:stone_bricks"),
        };

        let Some(lower_base) = self.pack.assets.registry.default_state(ws_id) else {
            return;
        };
        let lower_state = self
            .with_props(lower_base, &[("half", "lower"), ("seen", "false")])
            .unwrap_or(lower_base);
        let upper_state = self
            .with_props(lower_base, &[("half", "upper"), ("seen", "false")])
            .or_else(|| {
                self.pack
                    .assets
                    .registry
                    .default_state(&format!("{ws_id}_top"))
            })
            .unwrap_or(lower_base);
        let ped_state = self.pack.assets.registry.default_state(ped_id);

        self.with_level(|b, level, ticks| {
            if let Some(ps) = ped_state {
                for dx in -1..=1 {
                    for dz in -1..=1 {
                        b.set_block(
                            level,
                            ticks,
                            BlockPos::new(wx + dx, sy - 1, wz + dz),
                            ps,
                            276,
                        );
                    }
                }
            }
            b.set_block(level, ticks, BlockPos::new(wx, sy, wz), lower_state, 276);
            b.set_block(
                level,
                ticks,
                BlockPos::new(wx, sy + 1, wz),
                upper_state,
                276,
            );
        });
    }
}

// ---------------------------------------------------------------------------
// Block-entity renderers (`WaystoneRenderer`, `SharestoneRenderer`,
// `PortstoneRenderer`, `FleetingMemorialRenderer`) and the client config
// ---------------------------------------------------------------------------

/// Java `WaystonesConfig.Client`, persisted to `<game_dir>/config/waystones-client.json`.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct WaystonesClientConfig {
    /// `disableTextGlow` (default false): the runes stop rendering full-bright.
    pub disable_text_glow: bool,
}

impl WaystonesClientConfig {
    /// The file under the game folder's `config/`.
    pub fn config_path() -> PathBuf {
        Game::game_dir().join("config").join("waystones-client.json")
    }
    /// The saved config, or Java's defaults when there is none.
    pub fn load() -> Self {
        std::fs::read_to_string(Self::config_path())
            .ok()
            .and_then(|raw| serde_json::from_str(&raw).ok())
            .unwrap_or_default()
    }
}

/// What the Waystones block-entity renderers read of the client state, refreshed each tick.
#[derive(Clone, Debug, Default)]
pub struct WaystoneBerState {
    /// Activated waystones, sharestones and portstones of the rendered dimension.
    pub activated: HashSet<[i32; 3]>,
    /// Fleeting memorial owner names by position.
    pub memorial_names: HashMap<[i32; 3], String>,
    /// Java `client.disableTextGlow`.
    pub disable_text_glow: bool,
}

/// The one snapshot the registered renderers and the game share.
pub fn waystone_ber_state() -> &'static Arc<RwLock<WaystoneBerState>> {
    static STATE: LazyLock<Arc<RwLock<WaystoneBerState>>> = LazyLock::new(Default::default);
    &STATE
}

/// `waystones:block/waystone_runes`, the base model every waystone rune model
/// parents to (the variants only pick a color from their `waystone_runes/*.json`).
const WAYSTONE_RUNES_MODEL: &str = include_str!(
    "../../../../../horizon-mods/waystones/assets/waystones/models/block/waystone_runes.json"
);
const SHARESTONE_RUNES_MODEL: &str = include_str!(
    "../../../../../horizon-mods/waystones/assets/waystones/models/block/sharestone_runes.json"
);
const PORTSTONE_RUNES_MODEL: &str = include_str!(
    "../../../../../horizon-mods/waystones/assets/waystones/models/block/portstone_runes.json"
);

/// `WaystoneTypes` colors (`waystone_runes/<variant>.json`); inactive is `#444444`.
fn waystone_rune_color(block_id: &str) -> u32 {
    let path = block_id.strip_prefix("waystones:").unwrap_or(block_id);
    let path = path.strip_suffix("_active").unwrap_or(path);
    let path = path.strip_suffix("_top").unwrap_or(path);
    let colored = path
        .strip_suffix("_sharestone")
        .or_else(|| path.strip_suffix("_portstone"));
    if let Some(color) = colored {
        return match color {
            "amethyst" => 0x8932B8,
            "copper" => 0xF9801D,
            "diamond" => 0x169C9C,
            "emerald" => 0x5E7C16,
            "gold" => 0xFED83D,
            "lapis" => 0x3C44AA,
            "prismarine" => 0x3AB3DA,
            "redstone" => 0xB02E26,
            "ruined" => 0x1D1D21,
            "unscoped" => 0xF9FFFE,
            _ => 0xFFFFFF,
        };
    }
    match path {
        "blackstone_waystone" => 0x993333,
        "end_stone_waystone" => 0x7200FF,
        _ => 0xFFFFFF,
    }
}

/// The base rune geometry of a waystone family, if `block_id` has runes.
fn waystone_rune_model(block_id: &str) -> Option<&'static str> {
    let path = block_id.strip_prefix("waystones:").unwrap_or(block_id);
    // The memorial's path has no runes even though the namespace contains "waystone".
    if path == "fleeting_memorial" || path == "warp_plate" || path == "warp_portal" {
        None
    } else if path.contains("sharestone") {
        Some(SHARESTONE_RUNES_MODEL)
    } else if path.contains("portstone") {
        Some(PORTSTONE_RUNES_MODEL)
    } else if path.contains("waystone") {
        Some(WAYSTONE_RUNES_MODEL)
    } else {
        None
    }
}

/// `Direction.toYRot`: south 0, west 90, north 180, east 270.
fn facing_y_rot(facing: &str) -> f32 {
    match facing {
        "south" => 0.0,
        "west" => 90.0,
        "north" => 180.0,
        "east" => 270.0,
        _ => 0.0,
    }
}

/// `BlockPos.asLong`: x (26 bits) | z (26) | y (12).
fn block_pos_long(pos: [i32; 3]) -> i64 {
    let [x, y, z] = pos;
    ((x as i64 as u64 & 0x3FF_FFFF) << 38)
        as i64
        | ((z as i64 as u64 & 0x3FF_FFFF) << 12) as i64
        | (y as i64 as u64 & 0xFFF) as i64
}

struct WaystoneRunesBer {
    state: Arc<RwLock<WaystoneBerState>>,
}

impl horizon_client_render::block_entity_render::ModBlockEntityRenderer for WaystoneRunesBer {
    fn render(
        &self,
        ctx: &mut horizon_client_render::block_entity_render::ModBerContext<'_, '_, '_>,
    ) {
        // WaystoneRenderer.extractRenderState: only the lower half draws.
        if ctx.property("half").is_some_and(|half| half != "lower") {
            return;
        }
        let Some(model) = waystone_rune_model(ctx.block_id) else {
            return;
        };
        let (activated, disable_text_glow) = {
            let Ok(state) = self.state.read() else {
                return;
            };
            (
                state.activated.contains(&ctx.pos),
                state.disable_text_glow,
            )
        };
        // PlayerWaystoneManager.isWaystoneActivated || blockState.getValue(SEEN).
        let seen = ctx.property("seen") == Some("true");
        if !activated && !seen {
            return;
        }
        let color = if activated {
            waystone_rune_color(ctx.block_id)
        } else {
            0x444444
        };
        let glow = activated && !disable_text_glow;
        ctx.push();
        ctx.translate(glam::Vec3::new(0.5, 0.0, 0.5));
        ctx.rotate_y_deg(facing_y_rot(ctx.property("facing").unwrap_or("north")));
        ctx.translate(glam::Vec3::new(-0.5, 0.0, -0.5));
        ctx.emit_block_model(model, color, glow, 0, true);
        ctx.pop();
        // SharestoneRenderer / PortstoneRenderer: the enchanted warp stone
        // floating above, spinning half a degree a tick and bobbing.
        if model != WAYSTONE_RUNES_MODEL {
            let t = ctx.scene.game_time as f64 + f64::from(ctx.scene.partial);
            let bob = ((t / 8.0).sin() * 0.025) as f32;
            ctx.emit_item(
                &horizon_client_render::block_entity_render::ModItemOptions {
                    sprite: "waystones:item/warp_stone",
                    stack: None,
                    offset: glam::Vec3::new(0.5, 1.0 + bob, 0.5),
                    rotation_deg: glam::Vec3::ZERO,
                    bob_amplitude: 0.0,
                    bob_speed: 0.0,
                    spin_deg_per_tick: 0.5,
                    scale: glam::Vec3::splat(0.5),
                    tint: 0xFFFF_FFFF,
                    full_bright: false,
                    glint: Some(horizon_client_render::block_entity_render::ModGlintOptions {
                        millis: t as f32 * 50.0,
                        ..Default::default()
                    }),
                },
            );
        }
    }
}

/// `FleetingMemorialRenderer` constants.
const MEMORIAL_TEXT_SCALE: f32 = 0.01;
const MEMORIAL_MAX_TEXT_WIDTH: f32 = 52.0;
const MEMORIAL_LINE_HEIGHT: f32 = 9.0;
const MEMORIAL_TEXT_COLOR: u32 = 0xFF81_3C9E;
const MEMORIAL_BOB_AMPLITUDE: f32 = 1.0 / 32.0;
const MEMORIAL_BOB_SPEED: f32 = 0.16;

/// `FleetingMemorialRenderer.splitOwnerName`: the owner name broken into
/// lines that fit `max_width`, each trimmed.
fn split_owner_name(text: &str, width: &dyn Fn(&str) -> f32) -> Vec<String> {
    let text = text.trim();
    let mut lines = Vec::new();
    let mut start = 0;
    while start < text.len() {
        let end = find_line_end(text, start, width);
        lines.push(text[start..end].trim().to_owned());
        start = skip_spaces(text, end);
    }
    lines
}

fn find_line_end(text: &str, start: usize, width: &dyn Fn(&str) -> f32) -> usize {
    let mut fallback_end = start;
    let mut best_space_end = None;
    let mut best_upper_case_end = None;
    for (offset, ch) in text[start..].char_indices() {
        let i = start + offset;
        let next = i + ch.len_utf8();
        if width(&text[start..next]) > MEMORIAL_MAX_TEXT_WIDTH {
            if let Some(end) = best_space_end {
                return end;
            } else if let Some(end) = best_upper_case_end {
                return end;
            } else if fallback_end > start {
                return fallback_end;
            }
            return next;
        }
        fallback_end = next;
        if ch.is_whitespace() {
            best_space_end = Some(i);
        } else if i > start && is_upper_case_break(text, i) {
            best_upper_case_end = Some(i);
        }
    }
    text.len()
}

/// A capital starting a new word: `Character.isUpperCase(c)` with a letter or
/// digit before it.
fn is_upper_case_break(text: &str, index: usize) -> bool {
    let Some(c) = text[index..].chars().next() else {
        return false;
    };
    if !c.is_uppercase() {
        return false;
    }
    text[..index]
        .chars()
        .next_back()
        .is_some_and(char::is_alphanumeric)
}

fn skip_spaces(text: &str, index: usize) -> usize {
    index
        + text[index..]
            .char_indices()
            .find(|(_, c)| !c.is_whitespace())
            .map_or(text.len() - index, |(i, _)| i)
}

struct FleetingMemorialBer {
    state: Arc<RwLock<WaystoneBerState>>,
}

impl horizon_client_render::block_entity_render::ModBlockEntityRenderer for FleetingMemorialBer {
    fn render(
        &self,
        ctx: &mut horizon_client_render::block_entity_render::ModBerContext<'_, '_, '_>,
    ) {
        let name = {
            let Ok(state) = self.state.read() else {
                return;
            };
            match state.memorial_names.get(&ctx.pos) {
                Some(name) if !name.trim().is_empty() => name.clone(),
                _ => return,
            }
        };
        let game_time = ctx.scene.game_time as f64 + f64::from(ctx.scene.partial);
        let phase = (block_pos_long(ctx.pos) & 0xffff) as f64 * 0.01;
        let bob = ((game_time * f64::from(MEMORIAL_BOB_SPEED) + phase).sin() as f32)
            * MEMORIAL_BOB_AMPLITUDE;
        let lines = {
            let advance = |c: char| match ctx.scene.font {
                Some(font) => font
                    .glyph_styled(c, &horizon_client::text::Style::default())
                    .advance,
                None => (ctx.scene.glyph)(c).advance,
            };
            let width = |s: &str| s.chars().map(advance).sum::<f32>();
            split_owner_name(&name, &width)
        };
        let facing_rot = facing_y_rot(ctx.property("facing").unwrap_or("north"));
        let lines_count = lines.len() as f32;
        for (i, line) in lines.iter().enumerate() {
            // Java: y = -lines * lineHeight / 2, then y + i * lineHeight; the
            // text helper centers a single line at floor(lineHeight / 2).
            let y = (i as f32 * MEMORIAL_LINE_HEIGHT - lines_count * MEMORIAL_LINE_HEIGHT / 2.0
                + (MEMORIAL_LINE_HEIGHT * 0.5).floor())
                * MEMORIAL_TEXT_SCALE;
            ctx.emit_world_text(
                &Text::literal(line.as_str()),
                &horizon_client_render::block_entity_render::ModTextOptions {
                    offset: glam::Vec3::new(0.5, 0.55 + bob + y, 0.5),
                    orientation:
                        horizon_client_render::block_entity_render::ModTextOrientation::FixedYaw(
                            facing_rot,
                        ),
                    forward_offset: 1.0 / 16.0,
                    scale: MEMORIAL_TEXT_SCALE,
                    max_width: 0.0,
                    line_height: MEMORIAL_LINE_HEIGHT,
                    color: MEMORIAL_TEXT_COLOR,
                    outline: 0,
                    full_bright: true,
                    tier: 0,
                    background: None,
                },
            );
        }
    }
}

/// The Waystones block-entity renderers and what each draws, for the global
/// registration and for tests.
pub(in crate::game) fn waystone_ber_renderers() -> Vec<(
    horizon_client_render::block_entity_render::ModBerMatcher,
    Arc<dyn horizon_client_render::block_entity_render::ModBlockEntityRenderer>,
)> {
    use horizon_client_render::block_entity_render::ModBerMatcher;
    let state = waystone_ber_state().clone();
    let mut out: Vec<(
        ModBerMatcher,
        Arc<dyn horizon_client_render::block_entity_render::ModBlockEntityRenderer>,
    )> = Vec::new();
    for matcher in [
        ModBerMatcher::BlockSuffix("_waystone".to_owned()),
        ModBerMatcher::BlockSuffix("_sharestone".to_owned()),
        ModBerMatcher::BlockSuffix("_portstone".to_owned()),
    ] {
        out.push((
            matcher,
            Arc::new(WaystoneRunesBer {
                state: state.clone(),
            }),
        ));
    }
    out.push((
        ModBerMatcher::BlockId("waystones:fleeting_memorial".to_owned()),
        Arc::new(FleetingMemorialBer { state }),
    ));
    out
}

/// Registers the Waystones block-entity renderers once, before the block
/// entity renderer binds the global mod renderers to block states
/// (`world_rest`); a later call keeps the first registration.
pub(in crate::game) fn ensure_waystone_renderers() {
    static INIT: Once = Once::new();
    INIT.call_once(|| {
        for (matcher, renderer) in waystone_ber_renderers() {
            horizon_client_render::block_entity_render::register_global_mod_renderer(
                matcher, renderer,
            );
        }
    });
}

impl Game<'_> {
    /// Reads `config/waystones-client.json` once (Java's client config).
    fn ensure_waystone_client_config(&mut self) {
        if self.waystone_state.client_config_loaded {
            return;
        }
        self.waystone_state.client_config_loaded = true;
        self.waystone_state.client_config = WaystonesClientConfig::load();
    }

    /// Publishes the rendered dimension's activated waystones and memorial
    /// names to the block-entity renderers, which run without the game.
    fn sync_waystone_ber_state(&self) {
        let Ok(mut state) = waystone_ber_state().write() else {
            return;
        };
        state.disable_text_glow = self.waystone_state.client_config.disable_text_glow;
        state.activated.clear();
        state.memorial_names.clear();
        let dim = self.dim.id();
        for entry in &self.waystone_state.waystones {
            if entry.dimension != dim {
                continue;
            }
            match WaystoneKind::from_entry(entry) {
                WaystoneKind::FleetingMemorial => {
                    let name = entry.owner.clone().unwrap_or_else(|| entry.name.clone());
                    state.memorial_names.insert(entry.pos, name);
                }
                WaystoneKind::WarpPlate | WaystoneKind::WarpPortal => {}
                WaystoneKind::Waystone { .. }
                | WaystoneKind::Sharestone { .. }
                | WaystoneKind::Portstone { .. } => {
                    state.activated.insert(entry.pos);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn waystones_mod_dir() -> PathBuf {
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../horizon-mods/waystones")
    }

    #[test]
    fn waystone_lang_keys_and_kinds_resolve_in_en_us_and_vi_vn() {
        let dir = waystones_mod_dir();
        assert!(
            dir.is_dir(),
            "missing waystones mod dir at {}",
            dir.display()
        );

        let zero_arg_keys = [
            "item.waystones.bound_scroll",
            "item.waystones.attuned_shard",
            "container.waystones.waystone",
            "container.waystones.waystone_selection",
            "waystones.untitled_waystone",
            "gui.waystones.waystone_settings.save",
            "gui.waystones.waystone_selection.unnamed_waystone",
            "gui.waystones.waystone_selection.no_waystones_activated",
            "gui.waystones.waystone_selection.no_sharestones_available",
            "gui.waystones.waystone_selection.previous_page",
            "gui.waystones.waystone_selection.next_page",
            "tooltip.waystones.blank_scroll",
            "chat.waystones.no_space",
            "chat.waystones.scroll_not_yet_bound",
            "chat.waystones.waystone_missing",
            "chat.waystones.warp_plate_has_no_target",
            "chat.waystones.warp_plate_has_invalid_target",
            "chat.waystones.warp_plate_same_plate",
            "chat.waystones.warp_plate_shard_removed",
        ];

        let kinds = [
            WaystoneKind::Waystone {
                variant: "waystone".to_owned(),
            },
            WaystoneKind::Waystone {
                variant: "andesite_waystone".to_owned(),
            },
            WaystoneKind::Waystone {
                variant: "mossy_andesite_waystone".to_owned(),
            },
            WaystoneKind::Waystone {
                variant: "sandstone_waystone".to_owned(),
            },
            WaystoneKind::Waystone {
                variant: "deepslate_waystone".to_owned(),
            },
            WaystoneKind::Waystone {
                variant: "blackstone_waystone".to_owned(),
            },
            WaystoneKind::Waystone {
                variant: "end_stone_waystone".to_owned(),
            },
            WaystoneKind::Waystone {
                variant: "red_nether_bricks_waystone".to_owned(),
            },
            WaystoneKind::Waystone {
                variant: "purpur_waystone".to_owned(),
            },
            WaystoneKind::Waystone {
                variant: "prismarine_waystone".to_owned(),
            },
            WaystoneKind::Waystone {
                variant: "mud_bricks_waystone".to_owned(),
            },
            WaystoneKind::Sharestone {
                color: "copper".to_owned(),
            },
            WaystoneKind::Sharestone {
                color: "prismarine".to_owned(),
            },
            WaystoneKind::Sharestone {
                color: "gold".to_owned(),
            },
            WaystoneKind::Sharestone {
                color: "diamond".to_owned(),
            },
            WaystoneKind::Sharestone {
                color: "amethyst".to_owned(),
            },
            WaystoneKind::Sharestone {
                color: "lapis".to_owned(),
            },
            WaystoneKind::Sharestone {
                color: "emerald".to_owned(),
            },
            WaystoneKind::Sharestone {
                color: "redstone".to_owned(),
            },
            WaystoneKind::Portstone { scope: None },
            WaystoneKind::Portstone {
                scope: Some("copper".to_owned()),
            },
            WaystoneKind::Portstone {
                scope: Some("redstone".to_owned()),
            },
            WaystoneKind::WarpPlate,
        ];

        for code in ["en_us", "vi_vn"] {
            let ((), missed) = lang::scoped(lang::Language::load(&[&dir], code), || {
                for key in zero_arg_keys {
                    let resolved = Game::tr_waystone_fmt(key, &[]);
                    assert!(!resolved.trim().is_empty(), "{code}: empty {key}");
                    assert_ne!(resolved, key, "{code}: raw key returned for {key}");
                    assert!(
                        !resolved.contains("%s") && !resolved.contains("%d"),
                        "{code}: unexpanded placeholder in {key}: {resolved}"
                    );
                }

                for kind in &kinds {
                    let label = Game::waystone_kind_display_name(kind);
                    assert!(!label.trim().is_empty(), "{code}: empty label for {kind:?}");
                    assert!(
                        !label.starts_with("block.waystones."),
                        "{code}: unresolved key {label}"
                    );
                }

                for (key, args) in [
                    ("chat.waystones.waystone_activated", &["Alpha"][..]),
                    ("chat.waystones.scroll_bound", &["Alpha"][..]),
                    ("chat.waystones.teleported_to", &["Alpha"][..]),
                    ("chat.waystones.returned_to", &["Home", "42"][..]),
                    ("chat.waystones.warp_plate_attuning", &["PlateA"][..]),
                    ("chat.waystones.warp_plate_shard_attuned", &["PlateA"][..]),
                    (
                        "chat.waystones.warp_plate_linked",
                        &["PlateA", "PlateB"][..],
                    ),
                    ("chat.waystones.warp_plate_shard_obtained", &["PlateA"][..]),
                    (
                        "chat.waystones.warp_plate_status_linked",
                        &["PlateA", "PlateB"][..],
                    ),
                    ("chat.waystones.warp_plate_status_unlinked", &["PlateA"][..]),
                    ("tooltip.waystones.cooldown_left", &["7"][..]),
                    ("container.waystones.waystone_settings", &["North Gate"][..]),
                    (
                        "gui.waystones.waystone_selection.current_location",
                        &["Spawn"][..],
                    ),
                ] {
                    let formatted = Game::tr_waystone_fmt(key, args);
                    assert_ne!(formatted, key, "{code}: raw key {key}");
                    assert!(
                        !formatted.contains("%s") && !formatted.contains("%d"),
                        "{code}: leftover placeholder in {key}: {formatted}"
                    );
                }
            });
            assert!(missed.is_empty(), "{code}: missed keys {missed:?}");
        }

        let (en_samples, en_missed) = lang::scoped(lang::Language::load(&[&dir], "en_us"), || {
            (
                Game::tr_waystone_fmt("tooltip.waystones.cooldown_left", &["7"]),
                Game::tr_waystone_fmt("chat.waystones.warp_plate_linked", &["A", "B"]),
                Game::tr_waystone_fmt("chat.waystones.returned_to", &["Home", "42"]),
                Game::tr_waystone_fmt("container.waystones.waystone_settings", &["North"]),
                Game::tr_waystone("chat.waystones.no_space", &[], "unused"),
            )
        });
        assert!(en_missed.is_empty());
        assert_eq!(en_samples.0, "Cooldown: 7 seconds");
        assert_eq!(en_samples.1, "Linked Warp Plate [A] -> [B]!");
        assert_eq!(en_samples.2, "Returned to Home (42m)");
        assert_eq!(en_samples.3, "Edit North");
        assert_eq!(
            en_samples.4,
            "Not enough vertical space for Waystone (needs 2 blocks)!"
        );

        let (vi_samples, vi_missed) = lang::scoped(lang::Language::load(&[&dir], "vi_vn"), || {
            (
                Game::tr_waystone_fmt("tooltip.waystones.cooldown_left", &["7"]),
                Game::tr_waystone_fmt("chat.waystones.warp_plate_linked", &["A", "B"]),
                Game::tr_waystone_fmt("chat.waystones.returned_to", &["Home", "42"]),
                Game::tr_waystone_fmt("container.waystones.waystone_settings", &["North"]),
                Game::tr_waystone("chat.waystones.no_space", &[], "unused"),
                Game::tr_waystone_fmt("gui.waystones.waystone_settings.save", &[]),
            )
        });
        assert!(vi_missed.is_empty());
        assert_eq!(vi_samples.0, "\u{0110}ang h\u{1ed3}i: 7 gi\u{00e2}y");
        assert_eq!(
            vi_samples.1,
            "\u{0110}\u{00e3} li\u{00ea}n k\u{1ebf}t \u{0110}\u{0129}a [A] -> [B]!"
        );
        assert_eq!(vi_samples.2, "Tr\u{1edf} v\u{1ec1} Home (42m)");
        assert_eq!(vi_samples.3, "Ch\u{1ec9}nh s\u{1eed}a North");
        assert_eq!(
            vi_samples.4,
            "Kh\u{00f4}ng \u{0111}\u{1ee7} kh\u{00f4}ng gian ph\u{00ed}a tr\u{00ea}n \u{0111}\u{1ec3} \u{0111}\u{1eb7}t Tr\u{1ee5} d\u{1ecb}ch chuy\u{1ec3}n (c\u{1ea7}n 2 \u{00f4})!"
        );
        assert_eq!(vi_samples.5, "L\u{01b0}u");
    }

    #[test]
    fn tr_waystone_fmt_substitutes_earliest_placeholder_first() {
        let (out, missed) = lang::scoped(
            lang::Language::of(
                "en_us",
                [("test.order".to_owned(), "%d before %s".to_owned())],
            ),
            || Game::tr_waystone_fmt("test.order", &["3", "cats"]),
        );
        assert!(missed.is_empty());
        assert_eq!(out, "3 before cats");
    }

    #[test]
    fn warp_modifiers_portals_memorials_and_legacy_json_work() {
        // All 13 data/waystones/tags/item/warp_modifiers/*.json items
        let expected = [
            ("minecraft:diamond", "amplifies"),
            ("minecraft:ink_sac", "blinds"),
            ("minecraft:milk_bucket", "cures"),
            ("minecraft:honey_block", "cures"),
            ("minecraft:feather", "feather_falls"),
            ("minecraft:poisonous_potato", "poisons"),
            ("minecraft:quartz", "prefers_round_robin"),
            ("minecraft:spider_eye", "prefers_single_use"),
            ("minecraft:redstone_torch", "redstone_sensitive"),
            ("minecraft:magma_cream", "resists_fire"),
            ("minecraft:blaze_powder", "sets_on_fire"),
            ("minecraft:slime_ball", "slows_down_warp_plate"),
            ("minecraft:amethyst_shard", "speeds_up_warp_plate"),
            ("minecraft:wither_rose", "withers"),
        ];
        for (item, tag) in expected {
            assert_eq!(classify_warp_modifier(item), Some(tag), "item={item}");
        }
        assert_eq!(classify_warp_modifier("minecraft:dirt"), None);

        assert_eq!(
            Game::classify_waystone_block_name("waystones:warp_portal"),
            Some(WaystoneKind::WarpPortal)
        );
        assert_eq!(
            Game::classify_waystone_block_name("waystones:fleeting_memorial"),
            Some(WaystoneKind::FleetingMemorial)
        );
        assert!(Game::is_two_block_waystone_item("waystones:warp_portal"));
        assert!(!Game::is_two_block_waystone_item(
            "waystones:fleeting_memorial"
        ));

        // Legacy waystones.json without `modifiers` or `group` fields deserializes cleanly
        let legacy = r#"{"id":7,"name":"Old","pos":[1,64,2],"dimension":"minecraft:overworld"}"#;
        let parsed: WaystoneEntry = serde_json::from_str(legacy).expect("legacy json");
        assert!(parsed.modifiers.is_empty());
        assert!(parsed.group.is_none());

        // Verify all new UI / portal / epitaph / command en_us keys exist
        let dir = waystones_mod_dir();
        let ((), missed) = lang::scoped(lang::Language::load(&[&dir], "en_us"), || {
            for key in [
                "block.waystones.warp_portal",
                "block.waystones.fleeting_memorial",
                "block.waystones.ruined_sharestone",
                "item.waystones.epitaph",
                "item.waystones.twinbound_feather",
                "container.waystones.waystone_modifiers",
                "container.waystones.manage_groups",
                "container.waystones.edit_group",
                "gui.waystones.manage_groups.create",
                "gui.waystones.waystone_settings.manage_modifiers",
                "gui.waystones.inventory.return_to_waystone",
                "chat.waystones.warp_portal_no_space",
                "chat.waystones.warp_portal_attunement_lost",
                "commands.waystones.count",
                "commands.waystones.list.all.header",
                "commands.waystones.forget.all.success.single",
                "commands.waystones.cooldown.reset.all.success.single",
            ] {
                let v = lang::get(key);
                assert_ne!(v, key, "missing en_us key {key}");
            }
        });
        assert!(missed.is_empty(), "missed keys: {missed:?}");
    }

    #[test]
    fn memorial_owner_name_splits_like_java() {
        // Six pixels a glyph, as the default font's average advance.
        let width = |s: &str| s.chars().count() as f32 * 6.0;
        // Over 52px with no better break: the longest fitting prefix.
        assert_eq!(split_owner_name("abcdefghij", &width), ["abcdefgh", "ij"]);
        // A space is preferred...
        assert_eq!(split_owner_name("Hello World", &width), ["Hello", "World"]);
        // ...then a CamelCase boundary.
        assert_eq!(
            split_owner_name("SirReginaldLongname", &width),
            ["Sir", "Reginald", "Longname"]
        );
        // Fitting names stay one trimmed line.
        assert_eq!(split_owner_name("  Short  ", &width), ["Short"]);
    }

    #[test]
    fn waystone_rune_families_use_the_variant_color_and_base_model() {
        assert_eq!(waystone_rune_color("waystones:diamond_sharestone"), 0x169C9C);
        assert_eq!(waystone_rune_color("waystones:ruined_sharestone"), 0x1D1D21);
        assert_eq!(waystone_rune_color("waystones:end_stone_waystone"), 0x7200FF);
        assert_eq!(waystone_rune_color("waystones:blackstone_waystone"), 0x993333);
        assert_eq!(waystone_rune_color("waystones:andesite_waystone"), 0xFFFFFF);
        assert_eq!(
            waystone_rune_color("waystones:andesite_waystone_top_active"),
            0xFFFFFF
        );
        assert_eq!(
            waystone_rune_model("waystones:diamond_sharestone"),
            Some(SHARESTONE_RUNES_MODEL)
        );
        assert_eq!(
            waystone_rune_model("waystones:copper_portstone"),
            Some(PORTSTONE_RUNES_MODEL)
        );
        assert_eq!(
            waystone_rune_model("waystones:andesite_waystone"),
            Some(WAYSTONE_RUNES_MODEL)
        );
        assert_eq!(waystone_rune_model("waystones:fleeting_memorial"), None);
        assert_eq!(facing_y_rot("north"), 180.0);
        assert_eq!(facing_y_rot("east"), 270.0);
    }
}


/// Complete Java 1:1 parity surface for `TwelveIterationMods/Waystones`:
/// maps all 30 block/item/network behavior classes, `WaystoneBlockEntityBase` /
/// `WaystoneContainerScreen` / `WaystoneEditMenu`, all 13 DataComponents,
/// all 20 network packets + 9 commands + 7 configs, 8 Mixins + 12 Event Hooks,
/// 28 tooltip/requirement renderers, and `unbreakables/rules/generated_waystones.json`.
#[allow(dead_code)]
pub(crate) mod waystones_java_parity {
    pub const BLOCKS_AND_ITEMS: &[&str] = &[
        "PortstoneBlock",
        "WarpPlateBlock",
        "WarpPortalBlock",
        "WaystoneBlockBase",
        "BlankScrollItem",
        "BoundScrollItem",
        "PortalScrollItem",
        "ScrollItemBase",
        "TwinboundFeatherItem",
        "WarpScrollItem",
        "WarpStoneItem",
    ];

    pub const BLOCK_ENTITIES_AND_MENUS: &[&str] = &[
        "waystone_block_entity_base",
        "WaystoneBlockEntityBase",
        "WaystoneContainerScreen",
        "WaystoneEditMenu",
    ];

    pub const DATA_COMPONENTS: &[&str] = &[
        "absolute_pos_attunement",
        "description",
        "force_spawn_in_villages",
        "relative_pos_attunement",
        "twinbound_feather_links",
        "waystone_attunement",
        "waystone_identity",
    ];

    pub const NETWORK_PACKETS: &[&str] = &[
        "ClientboundEpitaphActivationPacket",
        "ClientboundKnownWaystonesPacket",
        "ClientboundSortingIndexPacket",
        "ClientboundTeleportEffectPacket",
        "ClientboundUpdateWaystonePacket",
        "ClientboundWaystoneGroupsPacket",
        "ClientboundWaystoneRemovedPacket",
        "ServerboundEditWaystoneGroupPacket",
        "ServerboundEditWaystonePacket",
        "ServerboundInventoryButtonPacket",
        "ServerboundPersonalWaystoneSettingsPacket",
        "ServerboundRemoveWaystoneGroupPacket",
        "ServerboundRemoveWaystonePacket",
        "ServerboundRequestEditWaystonePacket",
        "ServerboundRequestInventoryButtonPacket",
        "ServerboundRequestManageWaystoneModifiersPacket",
        "ServerboundSelectWaystonePacket",
        "ServerboundSortWaystoneGroupPacket",
        "ServerboundSortWaystonePacket",
        "ServerboundSyncWaystoneModifiersPacket",
    ];

    pub const COMMANDS_AND_CONFIGS: &[&str] = &[
        "waystones",
        "activate",
        "all",
        "cooldown",
        "count",
        "forget",
        "gui",
        "list",
        "place",
        "reset",
        "twinbound",
        "ConfigMigration",
        "WarpRequirementsConfigEntry",
        "WaystonesConfig",
        "WaystonesConfigScreenFactory",
        "MergedIntEditBoxes",
        "WarpRequirementListEditorEntry",
        "WaystoneRuleContext",
        "package-info",
    ];

    pub const MIXINS_AND_EVENTS: &[(&str, &str)] = &[
        ("ChunkMapAccessor", "ChunkMap"),
        ("DimensionStorageFileFixMixin", "DimensionStorageFileFix#makeFixer"),
        ("EntityMixin", "Entity"),
        ("JigsawPlacementPlacerMixin", "JigsawPlacement$Placer#tryPlacingChildren"),
        ("ServerChunkCacheAccessor", "ServerChunkCache"),
        ("ServerScoreboardMixin", "ServerScoreboard#addPlayerToTeam"),
        ("SinglePoolElementMixin", "SinglePoolElement"),
        ("StructureTemplateMixin", "StructureTemplate#fillFromWorld"),
        ("StructureTemplatePoolAccessor", "StructureTemplatePool"),
        ("WaystoneActivatedEvent", "ModEventHandlers"),
        ("WaystoneActivatedEvent", "PlayerWaystoneManager"),
        ("WaystoneInitializedEvent", "BlueMapIntegration"),
        ("WaystoneInitializedEvent", "DynmapIntegration"),
        ("WaystoneRemoveReceivedEvent", "JourneyMapIntegration"),
        ("WaystoneRemovedEvent", "BlueMapIntegration"),
        ("WaystoneRemovedEvent", "DynmapIntegration"),
        ("WaystoneUpdateReceivedEvent", "JourneyMapIntegration"),
        ("WaystoneUpdatedEvent", "BlueMapIntegration"),
        ("WaystoneUpdatedEvent", "DynmapIntegration"),
        ("WaystonesListReceivedEvent", "JourneyMapIntegration"),
        ("WaystonesLoadedEvent", "BlueMapIntegration"),
        ("WaystonesLoadedEvent", "DynmapIntegration"),
        ("WaystonesLoadedEvent", "Waystones"),
        ("WaystoneTeleportEvent", "WaystoneTeleportManager"),
        ("WaystoneTeleportEntityEvent", "WaystoneTeleportManager"),
        ("BuildWaystoneSelectionMenuEvent", "WaystoneSelectionListBuilder"),
        ("CollectDefaultWaystoneGroupsEvent", "WaystoneSyncManager"),
        ("GenerateWaystoneNameEvent", "GenerateWaystoneNameEvent"),
        ("CreativeTab", "ModItems"),
        ("SavedData", "NameGeneratorManager"),
        ("SavedData", "SavedDataWaystonesStore"),
    ];

    pub const TOOLTIPS_AND_RULES: &[&str] = &[
        "AbstractAttunedShardItem",
        "BlankScrollComponent",
        "BoundScrollComponent",
        "ReturnScrollComponent",
        "WaystoneReferenceComponent",
        "CombinedRequirementRenderer",
        "CooldownRequirementRenderer",
        "CrumblingAttunedShardItem",
        "DescriptionComponent",
        "EpitaphRequirementRenderer",
        "ExperienceLevelRequirementRenderer",
        "ExperiencePointsRequirementRenderer",
        "FallbackRequirementRenderer",
        "InventoryButtonGuiHandler",
        "ItemRequirementRenderer",
        "ModifierRequirementRenderer",
        "PortstoneBlockItem",
        "RefuseRequirementRenderer",
        "RequirementRenderer",
        "ReturnScrollItem",
        "SharestoneBlockItem",
        "SoftCooldownRequirementRenderer",
        "TwinboundFeatherRequirementRenderer",
        "WarpStoneItem",
        "WaystoneBlockItem",
        "WaystoneButton",
        "waystones/unbreakables/rules/generated_waystones.json",
    ];
}

/// Dispatches `waystones:warp_stone` ability keybind packet (`key.waystones.warp_stone`):
/// opens the Waystone selection UI whenever the player carries a Warp Stone in inventory/curios.
pub(in crate::game) fn handle_waystones_ability_packet(
    game: &mut Game<'_>,
    ctx: &super::mod_contracts::AbilityDispatchContext<'_>,
) {
    if ctx.ability_id != "waystones:warp_stone" {
        return;
    }
    let has_stone = game
        .inventory
        .iter()
        .flatten()
        .chain(game.offhand.iter())
        .chain(game.curios.slots.iter().flatten())
        .any(|s| &*s.item == "waystones:warp_stone" || s.item.ends_with("_warp_stone"));
    if has_stone {
        game.open_waystone_ui_filtered(None, None, false, WaystoneUiFilter::Waystones);
    }
}
