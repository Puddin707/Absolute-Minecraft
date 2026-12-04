//! Native in-engine implementation of Waystones mod for Absolute Minecraft.
//! Implements Waystones (all 10 stone variants), Sharestones (8 colors), Portstones,
//! Warp Plates + Dormant/Attuned/Crumbling Shards, Blank/Bound/Return/Warp Scrolls,
//! and Warp Stones with client/server synchronization.

use crate::game::{BlockStateId, Dim, Fluid, Game, Hit};
use horizon_client::{
    actions::Action as Mapping, hud::HudBatch, items::ItemStack, lang, text::Text, ui,
};
use horizon_core::{
    geometry::Vec3,
    nbt::{JavaString, Tag},
    position::BlockPos,
};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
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
}

impl WaystoneKind {
    pub fn serialize_tag(&self) -> String {
        match self {
            Self::Waystone { variant } => format!("waystone:{variant}"),
            Self::Sharestone { color } => format!("sharestone:{color}"),
            Self::Portstone { scope: Some(c) } => format!("portstone:{c}"),
            Self::Portstone { scope: None } => "portstone".to_owned(),
            Self::WarpPlate => "warp_plate".to_owned(),
        }
    }

    pub fn from_entry(entry: &WaystoneEntry) -> Self {
        let k = entry.kind.as_str();
        if k == "warp_plate" {
            Self::WarpPlate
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

/// Represents an activated Waystone, Sharestone, or Warp Plate in the world.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct WaystoneEntry {
    pub id: u64,
    pub name: String,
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
}

/// Global Waystones state per world.
#[derive(Clone, Debug, Default)]
pub struct WaystoneState {
    pub waystones: Vec<WaystoneEntry>,
    pub loaded: bool,
    pub sync_epoch: u64,
    pub warp_stone_cooldown: u32,
    pub warp_plate_charge_ticks: u32,
    pub warp_plate_cooldown: u32,
    pub warp_plate_hint_pos: Option<[i32; 3]>,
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
    pub filter: WaystoneUiFilter,
    pub page: usize,
    pub renaming: Option<(u64, String)>,
    pub search: String,
    pub search_focused: bool,
    pub sort_mode: WaystoneSortMode,
    pub manage_mode: bool,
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
        !matches!(kind, WaystoneKind::WarpPlate)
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
    }

    /// Saves the current waystones list to `waystones.json` and notifies peer client/server threads.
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
        if matches!(kind, WaystoneKind::WarpPlate) {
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

    /// Checks if an item stack is a Waystones warp/scroll item used in hand.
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
            pos,
            dimension: self.dim.id().to_string(),
            kind: kind.serialize_tag(),
            target_id: None,
            target_crumbling: false,
            attuning_ticks: None,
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

        // 1. Warp Plate interaction
        if matches!(kind, WaystoneKind::WarpPlate) {
            return self.interact_warp_plate(pos, held_snapshot.as_ref(), is_sneaking, is_window);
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
                    pos,
                    dimension: self.dim.id().to_string(),
                    kind: kind.serialize_tag(),
                    target_id: None,
                    target_crumbling: false,
                    attuning_ticks: None,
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

        if is_window {
            let sound = if is_stone {
                "minecraft:block.portal.trigger"
            } else {
                "minecraft:item.book.page_turn"
            };
            self.audio.play(sound, None, 0.4, 1.5);
            self.open_waystone_ui_filtered(None, None, true, filter);
        }
        Ok(true)
    }

    fn matches_ui_filter(entry: &WaystoneEntry, filter: &WaystoneUiFilter) -> bool {
        match (WaystoneKind::from_entry(entry), filter) {
            (WaystoneKind::Waystone { .. }, WaystoneUiFilter::Waystones) => true,
            (WaystoneKind::Sharestone { color }, WaystoneUiFilter::SharestoneColor(want)) => {
                &color == want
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
            filter,
            page: 0,
            renaming: None,
            search: String::new(),
            search_focused: false,
            sort_mode: WaystoneSortMode::Distance,
            manage_mode: false,
        });
        self.set_screen(crate::game::Screen::Waystone);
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
    pub fn teleport_to_waystone_direct(&mut self, dest: WaystoneEntry) {
        let curr_pos = self.player.as_ref().map(|p| p.position);
        let is_plate = matches!(WaystoneKind::from_entry(&dest), WaystoneKind::WarpPlate);

        if let Some(cp) = curr_pos {
            self.audio.play(
                "minecraft:entity.enderman.teleport",
                Some([cp.x, cp.y, cp.z]),
                0.9,
                1.0,
            );
            self.enderman_teleport_particles([cp.x as i32, cp.y as i32, cp.z as i32], 0);
        }

        let mut spawn_x = dest.pos[0] as f64 + 0.5;
        let mut spawn_y = dest.pos[1] as f64 + if is_plate { 0.15 } else { 0.0 };
        let mut spawn_z = dest.pos[2] as f64 + 0.5;

        if !is_plate {
            let mut found_adjacent = false;
            if dest.dimension == self.dim.id() {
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

        if self.remote.is_some() {
            // Silent server-thread teleport (NO `/tp` chat command!)
            self.remote_request_teleport_in_dim(target_pos, &dest.dimension);
            if dest.dimension == self.dim.id() {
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

        // Play arrival sound cleanly at listener (at: None) so teleport is clearly heard
        self.audio
            .play("minecraft:entity.enderman.teleport", None, 0.85, 1.0);
        self.enderman_teleport_particles(dest.pos, 0);
    }

    /// Teleports the player safely to a target Waystone from the UI.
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

        self.teleport_to_waystone_direct(dest.clone());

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
                self.waystone_state.warp_stone_cooldown = 200; // 10s cooldown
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

        let base_pos = if matches!(kind, WaystoneKind::WarpPlate) {
            pos
        } else if is_upper {
            [pos[0], pos[1] - 1, pos[2]]
        } else {
            pos
        };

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

        // Remove companion half for 2-block pillars (NOT for 1-block Warp Plate)
        if !matches!(kind, WaystoneKind::WarpPlate) {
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

    /// Renders the Waystone selection / settings screen (matching `WaystoneSelectionScreenBase.java` & `WaystoneEditScreen.java`).
    pub fn draw_waystone_screen(&mut self, batch: &mut HudBatch) {
        self.ensure_waystones_loaded();
        let Some(ui_state) = self.waystone_ui.clone() else {
            return;
        };

        self.render_transparent_background("waystone", batch);

        let atlas = &self.gui.atlas;
        let (w, h) = (batch.width, batch.height);

        // `WaystoneEditScreen.java`
        if let Some((_id, buffer)) = &ui_state.renaming {
            let fallback_name = lang::get("container.waystones.waystone");
            let current_name = ui_state
                .from_name
                .as_deref()
                .filter(|s| !s.is_empty())
                .unwrap_or(fallback_name.as_str());
            let title =
                Self::tr_waystone_fmt("container.waystones.waystone_settings", &[current_name]);
            let edit_w = 176.0_f32;
            let edit_left = ((w - edit_w) / 2.0).floor();
            let edit_top = ((h - 140.0) / 2.0).max(16.0).floor();
            let tw = HudBatch::text_width(atlas, &title);
            batch.text(
                atlas,
                &title,
                (edit_left + (edit_w - tw) / 2.0).floor(),
                edit_top + 6.0,
                0xFFFFFFFF,
                true,
            );

            let field_y = edit_top + 32.0;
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

            let save_y = field_y + 32.0;
            let save_w = 100.0_f32;
            let save_x = ((w - save_w) / 2.0).floor();
            let save_label = Self::tr_waystone_fmt("gui.waystones.waystone_settings.save", &[]);
            let save_hover = ui::hovered(self.cursor, save_x, save_y, save_w, 20.0);
            ui::button(
                batch,
                atlas,
                save_x,
                save_y,
                save_w,
                20.0,
                &Text::literal(&save_label),
                true,
                save_hover,
            );

            batch.fill(
                atlas,
                self.cursor.0 - 1.0,
                self.cursor.1 - 4.0,
                3.0,
                9.0,
                0xFFFFFFFF,
            );
            batch.fill(
                atlas,
                self.cursor.0 - 4.0,
                self.cursor.1 - 1.0,
                9.0,
                3.0,
                0xFFFFFFFF,
            );
            batch.fill(atlas, self.cursor.0, self.cursor.1, 1.0, 1.0, 0xFF00FFAA);
            return;
        }

        // `WaystoneSelectionScreenBase.java`
        let list = self.filtered_sorted_waystones_for_ui(&ui_state);
        let total = list.len();
        let (left_pos, top_pos, image_h, per_page) = Self::waystone_layout(w, h, total);
        let entry_x = ((w - ENTRY_WIDTH) / 2.0).floor();

        // Title (`getTitle()`, centered at `top_pos` if fromWaystone != null else `top_pos + 20`)
        let title = match &ui_state.filter {
            WaystoneUiFilter::SharestoneColor(c) => {
                lang::get(&format!("block.waystones.{c}_sharestone"))
            }
            WaystoneUiFilter::Waystones => {
                Self::tr_waystone_fmt("container.waystones.waystone_selection", &[])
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
        let manage_sprite = if ui_state.manage_mode || manage_hover {
            "waystones:gui/sprites/widgets/edit_button_highlighted"
        } else {
            "waystones:gui/sprites/widgets/edit_button"
        };
        if let Some(sp) = atlas.sprites.get(manage_sprite).copied() {
            batch.rect_uv(manage_x, search_y, 20.0, 20.0, sp, u32::MAX);
        } else {
            ui::button(
                batch,
                atlas,
                manage_x,
                search_y,
                20.0,
                20.0,
                &Text::literal(if ui_state.manage_mode {
                    "\u{00a7}cX"
                } else {
                    "\u{00a7}e*"
                }),
                true,
                manage_hover,
            );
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
                let label = if shift_held {
                    format!("\u{00a7}c{}", entry.name)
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

        batch.fill(
            atlas,
            self.cursor.0 - 1.0,
            self.cursor.1 - 4.0,
            3.0,
            9.0,
            0xFFFFFFFF,
        );
        batch.fill(
            atlas,
            self.cursor.0 - 4.0,
            self.cursor.1 - 1.0,
            9.0,
            3.0,
            0xFFFFFFFF,
        );
        batch.fill(atlas, self.cursor.0, self.cursor.1, 1.0, 1.0, 0xFF00FFAA);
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

        if let Some((target_id, buffer)) = &ui_state.renaming {
            let edit_top = ((h - 140.0) / 2.0).max(16.0).floor();
            let save_y = edit_top + 64.0;
            let save_w = 100.0_f32;
            let save_x = ((w - save_w) / 2.0).floor();
            if inside(save_x, save_y, save_w, 20.0) {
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
            }
            return;
        }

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

        // Search box & Sort button & Manage button
        let search_y = top_pos + HEADER_HEIGHT - 24.0;
        let search_w = ENTRY_WIDTH - MARGIN - SORT_BUTTON_WIDTH;
        let sort_x = entry_x + search_w + MARGIN;
        let manage_x = (left_pos - 8.0).max(4.0);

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
            if let Some(ui) = self.waystone_ui.as_mut()
                && ui.renaming.is_some()
            {
                ui.renaming = None;
                return true;
            }
            self.close_waystone_ui();
            return true;
        }

        if let Some(ui) = self.waystone_ui.as_mut()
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

    /// Ticks cooldowns, Warp Plate attunement, and Warp Plate player teleportation.
    pub fn tick_waystones(&mut self) {
        self.waystone_state.warp_stone_cooldown =
            self.waystone_state.warp_stone_cooldown.saturating_sub(1);
        self.waystone_state.warp_plate_cooldown =
            self.waystone_state.warp_plate_cooldown.saturating_sub(1);

        let is_window = self.is_waystone_window();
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

        let Some(target_id) = plate.target_id else {
            if self.waystone_state.warp_plate_hint_pos != Some(plate_pos) {
                self.waystone_state.warp_plate_hint_pos = Some(plate_pos);
                let msg = Self::tr_waystone_fmt("chat.waystones.warp_plate_has_no_target", &[]);
                self.send_overlay_message(Text::literal(format!("\u{00a7}c{msg}")));
            }
            return;
        };

        let target_opt = self
            .waystone_state
            .waystones
            .iter()
            .find(|w| w.id == target_id)
            .cloned();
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

        if self.waystone_state.warp_plate_charge_ticks >= 20 {
            self.waystone_state.warp_plate_charge_ticks = 0;
            self.waystone_state.warp_plate_cooldown = 30;
            self.waystone_state.warp_plate_hint_pos = None;

            if !self.verify_waystone_exists(&dest) {
                self.waystone_state.waystones[plate_idx].target_id = None;
                self.save_waystones_to_disk();
                self.set_warp_plate_status(plate_pos, "empty");
                return;
            }

            if plate.target_crumbling {
                self.waystone_state.waystones[plate_idx].target_id = None;
                self.waystone_state.waystones[plate_idx].target_crumbling = false;
                self.save_waystones_to_disk();
                self.set_warp_plate_status(plate_pos, "empty");
            } else {
                self.set_warp_plate_status(plate_pos, "idle");
            }

            self.teleport_to_waystone_direct(dest);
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
}
