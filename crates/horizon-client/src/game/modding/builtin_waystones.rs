//! Native in-engine implementation of Waystones mod for Absolute Minecraft.
//! Implements Waystones (all 10 stone variants), Sharestones (8 colors), Portstones,
//! Warp Plates + Dormant/Attuned/Crumbling Shards, Blank/Bound/Return/Warp Scrolls,
//! and Warp Stones with client/server synchronization.

use crate::game::{BlockStateId, Game, Hit};
use horizon_client::{
    actions::Action as Mapping,
    hud::{HudBatch, rgba},
    items::ItemStack,
    lang,
    text::Text,
    ui,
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
}

const ITEMS_PER_PAGE: usize = 5;
const DIALOG_W: f32 = 380.0;
const DIALOG_H: f32 = 278.0;
const ROW_H: f32 = 34.0;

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
const ROMAN_NUMERALS: &[&str] = &["", "I", "II", "III", "IV", "V", "VI", "VII", "VIII", "IX", "X"];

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
        let translated = lang::get(&key);
        if translated != key {
            translated
        } else {
            match kind {
                WaystoneKind::Waystone { variant } => variant.replace('_', " "),
                WaystoneKind::Sharestone { color } => format!("{color} sharestone"),
                WaystoneKind::Portstone { .. } => "Portstone".to_owned(),
                WaystoneKind::WarpPlate => "Warp Plate".to_owned(),
            }
        }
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
        h = h.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        let i1 = ((h >> 16) as usize) % MR_PORK_1.len();
        h = h.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        let i2 = ((h >> 16) as usize) % MR_PORK_2.len();
        h = h.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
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

    /// Translates a mod key from loaded language tables with optional `%s` / `%d` substitution,
    /// falling back to a clean default string if the key isn't in the active language file.
    pub(in crate::game) fn tr_waystone(key: &str, args: &[&str], fallback: &str) -> String {
        let raw = lang::get(key);
        let template = if raw == key { fallback.to_owned() } else { raw };
        let mut out = template;
        for arg in args {
            if let Some(at) = out.find("%s").or_else(|| out.find("%d")) {
                out.replace_range(at..at + 2, arg);
            }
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
        if !root.as_os_str().is_empty() && root.exists() {
            if let Ok(bytes) = serde_json::to_vec_pretty(&self.waystone_state.waystones) {
                let primary = self.waystones_save_path();
                if !primary.as_os_str().is_empty() {
                    let _ = std::fs::write(&primary, &bytes);
                }
                let dim_dir = root.join("dimensions");
                if dim_dir.exists() {
                    let _ = std::fs::write(dim_dir.join("waystones.json"), &bytes);
                }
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
            if let Some(Tag::Long(id)) = data.get(&JavaString::from("waystone_id")) {
                if let Some(found) = self
                    .waystone_state
                    .waystones
                    .iter()
                    .find(|w| w.id == (*id as u64))
                {
                    return Some(found.clone());
                }
            }
            if let (Some(Tag::Int(x)), Some(Tag::Int(y)), Some(Tag::Int(z))) = (
                data.get(&JavaString::from("waystone_x")),
                data.get(&JavaString::from("waystone_y")),
                data.get(&JavaString::from("waystone_z")),
            ) {
                if let Some(found) = self
                    .waystone_state
                    .waystones
                    .iter()
                    .find(|w| w.pos == [*x, *y, *z])
                {
                    return Some(found.clone());
                }
            }
        }
        // Fallback: check custom_name parentheses from earlier bindings.
        if let Some(custom) = stack.custom_name()
            && let Some(start) = custom.find('(')
            && let Some(end) = custom.rfind(')')
            && end > start
        {
            let name = &custom[start + 1..end];
            if let Some(found) = self.waystone_state.waystones.iter().find(|w| w.name == name) {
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
    pub fn ensure_special_waystone_registered(&mut self, pos: [i32; 3], kind: &WaystoneKind) -> usize {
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
                    let msg = Self::tr_waystone(
                        "chat.waystones.waystone_activated",
                        &[&generated_name],
                        &format!("Activated Waystone: {generated_name}"),
                    );
                    self.send_overlay_message(Text::literal(format!("§e{msg}")));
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

        let bound_label = lang::get("item.waystones.bound_scroll");
        let prefix = if bound_label == "item.waystones.bound_scroll" {
            "Cuộn giấy ràng buộc".to_owned()
        } else {
            bound_label
        };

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
            let msg = Self::tr_waystone(
                "chat.waystones.scroll_bound",
                &[&entry.name],
                &format!("Scroll bound: {}", entry.name),
            );
            self.send_overlay_message(Text::literal(format!("§a✨ {msg}")));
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
                    self.send_overlay_message(Text::literal(format!(
                        "§b✨ Đang biến tính Mảnh vỡ theo Đĩa [{}]...",
                        plate.name
                    )));
                }
                return Ok(true);
            }

            // 2. Attuned Shard or Crumbling Attuned Shard
            if item_id == "waystones:attuned_shard" || item_id == "waystones:crumbling_attuned_shard"
            {
                let bound_target = self.bound_waystone_from_stack(stack);
                match bound_target {
                    None => {
                        // Creative / fresh shard with no binding yet: attune it to THIS Warp Plate!
                        let shard_name = lang::get("item.waystones.attuned_shard");
                        let prefix = if shard_name == "item.waystones.attuned_shard" {
                            "Mảnh vỡ biến tính".to_owned()
                        } else {
                            shard_name
                        };
                        if let Some(s) = self.held_mut() {
                            Self::write_bound_custom_data(s, &plate, &prefix);
                        }
                        if is_window {
                            self.audio
                                .play("minecraft:block.amethyst_block.chime", None, 0.9, 1.2);
                            self.send_overlay_message(Text::literal(format!(
                                "§b✨ Đã biến tính mảnh theo Đĩa [{}]! Mang sang đặt vào Đĩa dịch chuyển khác.",
                                plate.name
                            )));
                        }
                        return Ok(true);
                    }
                    Some(target) if target.id == plate.id => {
                        if is_window {
                            self.send_overlay_message(Text::literal(
                                "§eMảnh vỡ này thuộc về chính Đĩa này! Hãy đặt vào một Đĩa dịch chuyển khác.",
                            ));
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
                            self.send_overlay_message(Text::literal(format!(
                                "§a✨ Đã liên kết Đĩa [{}] -> [{}]!",
                                plate.name, target.name
                            )));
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
                    self.audio.play("minecraft:entity.item.pickup", None, 0.7, 1.0);
                    self.send_overlay_message(Text::literal(
                        "§eĐã rút Mảnh vỡ biến tính khỏi Đĩa dịch chuyển.",
                    ));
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
                    self.send_overlay_message(Text::literal(format!(
                        "§b✨ Nhận được Mảnh vỡ của Đĩa [{}]! Mang đặt vào Đĩa khác để liên kết.",
                        plate.name
                    )));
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
                self.send_overlay_message(Text::literal(format!(
                    "§bĐĩa dịch chuyển [{}] §7-> §a[{}] §7(Đứng lên đĩa để dịch chuyển, Shift+Click để rút mảnh)",
                    plate.name, target_name
                )));
            } else {
                self.send_overlay_message(Text::literal(format!(
                    "§eĐĩa dịch chuyển [{}] §7(Shift+Click để lấy Mảnh biến tính, hoặc dùng Mảnh vỡ lên đĩa để liên kết)",
                    plate.name
                )));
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
                let tip = Self::tr_waystone(
                    "tooltip.waystones.blank_scroll",
                    &[],
                    "Use this scroll on a waystone to bind it.",
                );
                self.send_overlay_message(Text::literal(format!("§7{tip}")));
            }
            return Ok(true);
        }

        self.ensure_waystones_loaded();

        if item_id == "waystones:bound_scroll" {
            let Some(dest) = self.bound_waystone_from_stack(stack) else {
                if is_window {
                    let msg = Self::tr_waystone(
                        "chat.waystones.scroll_not_yet_bound",
                        &[],
                        "This scroll is not bound to a waystone.",
                    );
                    self.send_overlay_message(Text::literal(format!("§c{msg}")));
                }
                return Ok(true);
            };
            if is_window && !self.verify_waystone_exists(&dest) {
                return Ok(true);
            }
            if is_window {
                self.teleport_to_waystone_direct(dest.clone());
                let msg = Self::tr_waystone(
                    "chat.waystones.waystone_activated",
                    &[&dest.name],
                    &dest.name,
                );
                let _ = msg;
                self.send_overlay_message(Text::literal(format!(
                    "§a✨ Đã dịch chuyển đến: {}",
                    dest.name
                )));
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
                    let msg = Self::tr_waystone(
                        "gui.waystones.waystone_selection.no_waystones_activated",
                        &[],
                        "You have not activated any waystones yet.",
                    );
                    self.send_overlay_message(Text::literal(format!("§c{msg}")));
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
                self.send_overlay_message(Text::literal(format!(
                    "§a✨ Trở về {} ({:.0}m)",
                    dest.name, dist
                )));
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
                let seconds = ((self.waystone_state.warp_stone_cooldown + 19) / 20).to_string();
                let msg = Self::tr_waystone(
                    "tooltip.waystones.cooldown_left",
                    &[&seconds],
                    &format!("Cooldown: {seconds} seconds"),
                );
                self.send_overlay_message(Text::literal(format!("§c⏳ {msg}")));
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
                let msg = Self::tr_waystone(key, &[], "No destinations available.");
                self.send_overlay_message(Text::literal(format!("§c{msg}")));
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
        let msg = Self::tr_waystone(
            "chat.waystones.waystone_missing",
            &[],
            "The waystone you tried to teleport to has gone missing.",
        );
        self.send_overlay_message(Text::literal(format!("§c{msg}")));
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
            self.teleport_to_level(crate::game::commands::Target::Player, level, target_pos, None);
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

        let from_item = self.waystone_ui.as_ref().map_or(false, |u| u.from_item);
        let item_offhand = self.waystone_ui.as_ref().map_or(false, |u| u.item_offhand);

        self.teleport_to_waystone_direct(dest.clone());

        if from_item {
            let held_stack = if item_offhand {
                self.offhand.as_ref()
            } else {
                self.inventory[self.selected].as_ref()
            };
            let is_stone = held_stack
                .is_some_and(|s| &*s.item == "waystones:warp_stone" || s.item.ends_with("_warp_stone"));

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
            if is_window
                && self
                    .waystone_ui
                    .as_ref()
                    .and_then(|u| u.from_pos)
                    == Some(base_pos)
            {
                self.close_waystone_ui();
            }
            let _ = removed;
        }

        // Drop the exact block item on server side when broken in survival
        if !self.creative && (!is_window || self.remote.is_none()) {
            if let Some(item_id) = Self::waystone_block_item_id(&block_name) {
                self.drop_item_stack_containers(base_pos, ItemStack::new(&item_id, 1));
            }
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

    fn visible_waystones_for_ui(&self, ui_state: &WaystoneUi) -> Vec<WaystoneEntry> {
        self.waystone_state
            .waystones
            .iter()
            .filter(|w| Self::matches_ui_filter(w, &ui_state.filter))
            .filter(|w| ui_state.from_pos != Some(w.pos))
            .cloned()
            .collect()
    }

    /// Renders the Waystone selection / settings screen (matching `WaystoneSelectionScreenBase.java`).
    pub fn draw_waystone_screen(&mut self, batch: &mut HudBatch) {
        self.ensure_waystones_loaded();
        let Some(ui_state) = self.waystone_ui.clone() else {
            return;
        };

        self.render_transparent_background("waystone", batch);

        let atlas = &self.gui.atlas;
        let (w, h) = (batch.width, batch.height);
        let dialog_x = ((w - DIALOG_W) / 2.0).max(0.0).floor();
        let dialog_y = ((h - DIALOG_H) / 2.0).max(0.0).floor();

        // Background panel & border
        batch.fill(atlas, dialog_x, dialog_y, DIALOG_W, DIALOG_H, rgba(20, 24, 34, 238));
        batch.fill(atlas, dialog_x, dialog_y, DIALOG_W, 2.0, rgba(95, 130, 195, 255));
        batch.fill(atlas, dialog_x, dialog_y + DIALOG_H - 2.0, DIALOG_W, 2.0, rgba(95, 130, 195, 255));
        batch.fill(atlas, dialog_x, dialog_y, 2.0, DIALOG_H, rgba(95, 130, 195, 255));
        batch.fill(atlas, dialog_x + DIALOG_W - 2.0, dialog_y, 2.0, DIALOG_H, rgba(95, 130, 195, 255));

        // Title (`container.waystones.waystone_selection`)
        let title = match &ui_state.filter {
            WaystoneUiFilter::SharestoneColor(c) => {
                let block_lbl = lang::get(&format!("block.waystones.{c}_sharestone"));
                format!("§6{block_lbl}")
            }
            WaystoneUiFilter::Waystones => {
                let t = Self::tr_waystone(
                    "container.waystones.waystone_selection",
                    &[],
                    "Select your destination",
                );
                format!("§6{t}")
            }
        };
        let tw = HudBatch::text_width(atlas, &title);
        batch.text(
            atlas,
            &title,
            (dialog_x + (DIALOG_W - tw) / 2.0).floor(),
            dialog_y + 10.0,
            0xFFFFAA00,
            true,
        );

        // Current Location header inside UI (matching `gui.waystones.waystone_selection.current_location`)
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
                .or_else(|| ui_state.from_name.clone())
                .unwrap_or_else(|| format!("[{}; {}; {}]", fp[0], fp[1], fp[2]));

            let sub = Self::tr_waystone(
                "gui.waystones.waystone_selection.current_location",
                &[&loc_name],
                &format!("Current Location: {loc_name}"),
            );
            batch.text(
                atlas,
                &format!("§e{sub}"),
                dialog_x + 14.0,
                dialog_y + 27.0,
                0xFFFFFF55,
                true,
            );

            // Show inline Rename button when at an editable Waystone/Sharestone
            if current_entry.is_some() && ui_state.renaming.is_none() {
                let ren_x = dialog_x + DIALOG_W - 84.0;
                let ren_y = dialog_y + 23.0;
                let ren_hover = ui::hovered(self.cursor, ren_x, ren_y, 70.0, 16.0);
                ui::button(
                    batch,
                    atlas,
                    ren_x,
                    ren_y,
                    70.0,
                    16.0,
                    &Text::literal("§eĐổi tên"),
                    true,
                    ren_hover,
                );
            }
        } else {
            let sub = match &ui_state.filter {
                WaystoneUiFilter::SharestoneColor(c) => format!("§bĐá chia sẻ ({c}) - Chọn điểm đến:"),
                WaystoneUiFilter::Waystones => "§bVật phẩm dịch chuyển - Chọn điểm đến:".to_owned(),
            };
            batch.text(atlas, &sub, dialog_x + 14.0, dialog_y + 27.0, 0xFFAAAAAA, true);
        }

        batch.fill(
            atlas,
            dialog_x + 10.0,
            dialog_y + 42.0,
            DIALOG_W - 20.0,
            1.0,
            rgba(70, 85, 110, 200),
        );

        // Renaming dialog mode
        if let Some((_id, buffer)) = &ui_state.renaming {
            let box_y = dialog_y + 72.0;
            let prompt = Self::tr_waystone(
                "container.waystones.waystone_settings",
                &[],
                "Enter new Waystone name:",
            );
            batch.text(atlas, &format!("§6{prompt}"), dialog_x + 20.0, box_y, u32::MAX, true);

            let field_y = box_y + 18.0;
            batch.fill(atlas, dialog_x + 20.0, field_y, DIALOG_W - 40.0, 24.0, rgba(0, 0, 0, 210));
            batch.fill(atlas, dialog_x + 20.0, field_y + 23.0, DIALOG_W - 40.0, 1.0, 0xFF55FF55);
            batch.text(
                atlas,
                &format!("{buffer}_"),
                dialog_x + 26.0,
                field_y + 6.0,
                u32::MAX,
                true,
            );

            let btn_y = field_y + 36.0;
            let save_hover = ui::hovered(self.cursor, dialog_x + 40.0, btn_y, 120.0, 20.0);
            ui::button(
                batch,
                atlas,
                dialog_x + 40.0,
                btn_y,
                120.0,
                20.0,
                &Text::literal("§aLưu tên"),
                true,
                save_hover,
            );
            let cancel_hover =
                ui::hovered(self.cursor, dialog_x + DIALOG_W - 160.0, btn_y, 120.0, 20.0);
            ui::button(
                batch,
                atlas,
                dialog_x + DIALOG_W - 160.0,
                btn_y,
                120.0,
                20.0,
                &Text::literal("§cHủy"),
                true,
                cancel_hover,
            );

            // Cursor in rename mode too
            batch.fill(atlas, self.cursor.0 - 1.0, self.cursor.1 - 4.0, 3.0, 9.0, 0xFFFFFFFF);
            batch.fill(atlas, self.cursor.0 - 4.0, self.cursor.1 - 1.0, 9.0, 3.0, 0xFFFFFFFF);
            batch.fill(atlas, self.cursor.0, self.cursor.1, 1.0, 1.0, 0xFF00FFAA);
            return;
        }

        // Destination list mode
        let list = self.visible_waystones_for_ui(&ui_state);
        let total = list.len();
        let shift_held = self.keys.held(Mapping::Sneak);

        if total == 0 {
            let empty_key = match &ui_state.filter {
                WaystoneUiFilter::SharestoneColor(_) => {
                    "gui.waystones.waystone_selection.no_sharestones_available"
                }
                WaystoneUiFilter::Waystones => {
                    "gui.waystones.waystone_selection.no_waystones_activated"
                }
            };
            let tip = Self::tr_waystone(empty_key, &[], "No destinations available yet.");
            batch.text(atlas, &format!("§7{tip}"), dialog_x + 20.0, dialog_y + 72.0, u32::MAX, true);
        } else {
            let player_pos = self.player.as_ref().map(|p| p.position);
            let start = ui_state.page * ITEMS_PER_PAGE;
            let end = (start + ITEMS_PER_PAGE).min(total);

            for (i, entry) in list[start..end].iter().enumerate() {
                let row_y = dialog_y + 48.0 + i as f32 * ROW_H;
                let row_hover =
                    ui::hovered(self.cursor, dialog_x + 12.0, row_y, DIALOG_W - 24.0, ROW_H - 4.0);
                let row_bg = if row_hover {
                    rgba(50, 62, 85, 175)
                } else {
                    rgba(30, 36, 48, 130)
                };
                batch.fill(atlas, dialog_x + 12.0, row_y, DIALOG_W - 24.0, ROW_H - 4.0, row_bg);

                let dist_str = if entry.dimension != self.dim.id() {
                    match entry.dimension.as_str() {
                        "minecraft:the_nether" => "The Nether".to_owned(),
                        "minecraft:the_end" => "The End".to_owned(),
                        "minecraft:overworld" => "Overworld".to_owned(),
                        other => other.to_owned(),
                    }
                } else if let Some(p) = player_pos {
                    let dx = p.x - entry.pos[0] as f64;
                    let dz = p.z - entry.pos[2] as f64;
                    format!("{}m", (dx * dx + dz * dz).sqrt() as i32)
                } else {
                    "?m".to_owned()
                };

                let kind = WaystoneKind::from_entry(entry);
                let kind_lbl = Self::waystone_kind_display_name(&kind);

                batch.text(
                    atlas,
                    &format!("§6• §f{}", entry.name),
                    dialog_x + 18.0,
                    row_y + 3.0,
                    0xFFFFFF55,
                    true,
                );
                batch.text(
                    atlas,
                    &format!("§7{kind_lbl} • [{}; {}; {}] • {dist_str}", entry.pos[0], entry.pos[1], entry.pos[2]),
                    dialog_x + 18.0,
                    row_y + 16.0,
                    0xFFAAAAAA,
                    true,
                );

                // Action button: Teleport (or Delete when holding Shift)
                let btn_x = dialog_x + DIALOG_W - 104.0;
                let btn_y = row_y + 4.0;
                let btn_w = 88.0;
                let btn_h = 22.0;
                let btn_hover = ui::hovered(self.cursor, btn_x, btn_y, btn_w, btn_h);
                if shift_held {
                    ui::button(
                        batch,
                        atlas,
                        btn_x,
                        btn_y,
                        btn_w,
                        btn_h,
                        &Text::literal("§cXóa"),
                        true,
                        btn_hover,
                    );
                } else {
                    ui::button(
                        batch,
                        atlas,
                        btn_x,
                        btn_y,
                        btn_w,
                        btn_h,
                        &Text::literal("§aDịch chuyển"),
                        true,
                        btn_hover,
                    );
                }
            }
        }

        // Footer
        batch.fill(
            atlas,
            dialog_x + 10.0,
            dialog_y + DIALOG_H - 40.0,
            DIALOG_W - 20.0,
            1.0,
            rgba(70, 85, 110, 200),
        );
        let foot_y = dialog_y + DIALOG_H - 32.0;
        let pages = total.div_ceil(ITEMS_PER_PAGE).max(1);
        if pages > 1 {
            let prev_active = ui_state.page > 0;
            let prev_hover =
                prev_active && ui::hovered(self.cursor, dialog_x + 14.0, foot_y, 60.0, 20.0);
            ui::button(
                batch,
                atlas,
                dialog_x + 14.0,
                foot_y,
                60.0,
                20.0,
                &Text::literal("< Trước"),
                prev_active,
                prev_hover,
            );
            batch.text(
                atlas,
                &format!("{}/{}", ui_state.page + 1, pages),
                dialog_x + 84.0,
                foot_y + 5.0,
                0xFFAAAAAA,
                true,
            );
            let next_active = ui_state.page + 1 < pages;
            let next_hover =
                next_active && ui::hovered(self.cursor, dialog_x + 116.0, foot_y, 60.0, 20.0);
            ui::button(
                batch,
                atlas,
                dialog_x + 116.0,
                foot_y,
                60.0,
                20.0,
                &Text::literal("Sau >"),
                next_active,
                next_hover,
            );
        } else {
            let hint = Self::tr_waystone(
                "gui.waystones.waystone_selection.hold_shift_to_delete",
                &[],
                "Hold Shift to delete",
            );
            batch.text(atlas, &format!("§8{hint}"), dialog_x + 14.0, foot_y + 5.0, 0xFF888888, true);
        }

        let close_x = dialog_x + DIALOG_W - 100.0;
        let close_hover = ui::hovered(self.cursor, close_x, foot_y, 85.0, 20.0);
        ui::button(
            batch,
            atlas,
            close_x,
            foot_y,
            85.0,
            20.0,
            &Text::literal("§cĐóng (ESC)"),
            true,
            close_hover,
        );

        batch.fill(atlas, self.cursor.0 - 1.0, self.cursor.1 - 4.0, 3.0, 9.0, 0xFFFFFFFF);
        batch.fill(atlas, self.cursor.0 - 4.0, self.cursor.1 - 1.0, 9.0, 3.0, 0xFFFFFFFF);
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
        let dialog_x = ((w - DIALOG_W) / 2.0).max(0.0).floor();
        let dialog_y = ((h - DIALOG_H) / 2.0).max(0.0).floor();
        let (mx, my) = self.cursor;
        let inside =
            |x: f32, y: f32, bw: f32, bh: f32| mx >= x && my >= y && mx < x + bw && my < y + bh;

        if let Some((target_id, buffer)) = &ui_state.renaming {
            let field_y = dialog_y + 90.0;
            let btn_y = field_y + 36.0;
            if inside(dialog_x + 40.0, btn_y, 120.0, 20.0) {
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
                    ui.from_name = Some(new_name);
                    ui.renaming = None;
                }
                self.audio.play("minecraft:ui.button.click", None, 0.25, 1.0);
                return;
            }
            if inside(dialog_x + DIALOG_W - 160.0, btn_y, 120.0, 20.0) {
                if let Some(ui) = self.waystone_ui.as_mut() {
                    ui.renaming = None;
                }
                self.audio.play("minecraft:ui.button.click", None, 0.25, 1.0);
                return;
            }
            return;
        }

        // Inline Rename button in header
        if let Some(fp) = ui_state.from_pos
            && inside(dialog_x + DIALOG_W - 84.0, dialog_y + 23.0, 70.0, 16.0)
            && let Some(cur) = self
                .waystone_state
                .waystones
                .iter()
                .find(|w| w.pos == fp)
                .cloned()
        {
            self.audio.play("minecraft:ui.button.click", None, 0.25, 1.0);
            if let Some(ui) = self.waystone_ui.as_mut() {
                ui.renaming = Some((cur.id, cur.name));
            }
            return;
        }

        let foot_y = dialog_y + DIALOG_H - 32.0;
        let close_x = dialog_x + DIALOG_W - 100.0;
        if inside(close_x, foot_y, 85.0, 20.0) {
            self.audio.play("minecraft:ui.button.click", None, 0.25, 1.0);
            self.close_waystone_ui();
            return;
        }

        let list = self.visible_waystones_for_ui(&ui_state);
        let total = list.len();
        let pages = total.div_ceil(ITEMS_PER_PAGE).max(1);
        if pages > 1 {
            if ui_state.page > 0 && inside(dialog_x + 14.0, foot_y, 60.0, 20.0) {
                if let Some(ui) = self.waystone_ui.as_mut() {
                    ui.page -= 1;
                }
                self.audio.play("minecraft:ui.button.click", None, 0.25, 1.0);
                return;
            }
            if ui_state.page + 1 < pages && inside(dialog_x + 116.0, foot_y, 60.0, 20.0) {
                if let Some(ui) = self.waystone_ui.as_mut() {
                    ui.page += 1;
                }
                self.audio.play("minecraft:ui.button.click", None, 0.25, 1.0);
                return;
            }
        }

        let shift_held = self.keys.held(Mapping::Sneak);
        let start = ui_state.page * ITEMS_PER_PAGE;
        let end = (start + ITEMS_PER_PAGE).min(total);
        for (i, entry) in list[start..end].iter().enumerate() {
            let row_y = dialog_y + 48.0 + i as f32 * ROW_H;
            let btn_x = dialog_x + DIALOG_W - 104.0;
            let btn_y = row_y + 4.0;
            if inside(btn_x, btn_y, 88.0, 22.0) {
                self.audio.play("minecraft:ui.button.click", None, 0.25, 1.0);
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

        if key == Some(KeyCode::KeyE) {
            let is_renaming = self.waystone_ui.as_ref().is_some_and(|u| u.renaming.is_some());
            if !is_renaming {
                self.close_waystone_ui();
                return true;
            }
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
        }
        false
    }

    /// Handles mouse wheel scrolling for page navigation.
    pub fn waystone_scroll(&mut self, delta: winit::event::MouseScrollDelta) {
        let Some(ui) = self.waystone_ui.as_ref() else {
            return;
        };
        let list = self.visible_waystones_for_ui(ui);
        let pages = list.len().div_ceil(ITEMS_PER_PAGE).max(1);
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
        let Some(plate_idx) = self
            .waystone_state
            .waystones
            .iter()
            .position(|w| w.pos == plate_pos && matches!(WaystoneKind::from_entry(w), WaystoneKind::WarpPlate))
        else {
            return;
        };
        let plate = self.waystone_state.waystones[plate_idx].clone();

        let Some(target_id) = plate.target_id else {
            if self.waystone_state.warp_plate_hint_pos != Some(plate_pos) {
                self.waystone_state.warp_plate_hint_pos = Some(plate_pos);
                let msg = Self::tr_waystone(
                    "chat.waystones.warp_plate_has_no_target",
                    &[],
                    "This warp plate is not bound to another warp plate yet.",
                );
                self.send_overlay_message(Text::literal(format!("§c{msg}")));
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
                let msg = Self::tr_waystone(
                    "chat.waystones.warp_plate_has_invalid_target",
                    &[],
                    "The shard inside this warp plate has lost its attunement.",
                );
                self.send_overlay_message(Text::literal(format!("§c{msg}")));
            }
            return;
        };

        if self.waystone_state.warp_plate_charge_ticks == 0 {
            self.set_warp_plate_status(plate_pos, "warping");
            self.audio
                .play("minecraft:block.portal.trigger", None, 0.25, 1.8);
        }
        self.waystone_state.warp_plate_charge_ticks += 1;

        if self.waystone_state.warp_plate_charge_ticks % 4 == 0 {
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
}
