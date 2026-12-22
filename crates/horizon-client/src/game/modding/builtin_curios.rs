//! Native in-engine Curios API (30 typed accessory slots) for Absolute Minecraft.
//!
//! Matches PC Curios (`CuriosScreenV2`):
//! - Toggle badge in the top-left corner of the Survival/Creative player doll
//!   (and outside the top-right edge on Creative item/search tabs so it never
//!   obscures tab titles or the search box).
//! - Flush-attached 2-column scrollable left drawer matching the exact height of
//!   the vanilla Survival Inventory (`166px`) and Creative window (`136px`).
//! - Authentic typed slot categories (`head`, `necklace`, `back`, `body`,
//!   `bracelet`, `hands`, `ring`, `belt`, `feet`, `charm`, plus universal `curio`
//!   overflow slots) with pixel-art empty slot silhouettes and compatible-slot
//!   highlights while carrying a curio item.
//! - Per-slot cosmetic visibility toggle (`cosmetic_mode` + `hidden_cosmetics`)
//!   wired into `horizon_client::mobs::render::set_equipped_curios`.
//! - Full client-server sync via `horizon:curios_sync` (`ClickSlot`,
//!   `SetCreativeCurioSlot`, `QuickEquip`) for both Integrated Server
//!   singleplayer and LAN/dedicated multiplayer.

use super::builtin_relics_ui::is_relic_item;
use crate::game::{Game, Screen};
use horizon_client::{
    hud::HudBatch,
    items::ItemStack,
    lang,
    mobs::render::{CurioSlot as RenderCurioSlot, EquippedCurio},
    text::Text,
};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;

pub const CURIOS_SLOT_COUNT: usize = 30;
const DRAWER_COLS: usize = 2;
const TOTAL_ROWS: usize = CURIOS_SLOT_COUNT / DRAWER_COLS; // 15 rows
const SURVIVAL_VISIBLE_ROWS: usize = 7;
const CREATIVE_VISIBLE_ROWS: usize = 5;
const SLOT_SIZE: f32 = 18.0;
const DRAWER_W: f32 = 64.0;
const PAD_X: f32 = 6.0;
const HEADER_H: f32 = 22.0;
const SCROLL_X_OFF: f32 = 45.0;
const SCROLL_W: f32 = 12.0;
const ARROW_H: f32 = 12.0;

/// Authentic PC Curios slot categories mapped across the 30 accessory slots.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) enum CurioSlotKind {
    Head,
    Necklace,
    Back,
    Body,
    Bracelet,
    Hands,
    Ring,
    Belt,
    Feet,
    Charm,
    Curio,
}

impl CurioSlotKind {
    pub(crate) const fn lang_key(self) -> &'static str {
        match self {
            Self::Head => "curios.slot.head",
            Self::Necklace => "curios.slot.necklace",
            Self::Back => "curios.slot.back",
            Self::Body => "curios.slot.body",
            Self::Bracelet => "curios.slot.bracelet",
            Self::Hands => "curios.slot.hands",
            Self::Ring => "curios.slot.ring",
            Self::Belt => "curios.slot.belt",
            Self::Feet => "curios.slot.feet",
            Self::Charm => "curios.slot.charm",
            Self::Curio => "curios.slot.curio",
        }
    }

    pub(crate) const fn sprite_key(self) -> &'static str {
        match self {
            Self::Head => "curios:gui/sprites/slot/empty_head_slot",
            Self::Necklace => "curios:gui/sprites/slot/empty_necklace_slot",
            Self::Back => "curios:gui/sprites/slot/empty_back_slot",
            Self::Body => "curios:gui/sprites/slot/empty_body_slot",
            Self::Bracelet => "curios:gui/sprites/slot/empty_bracelet_slot",
            Self::Hands => "curios:gui/sprites/slot/empty_hands_slot",
            Self::Ring => "curios:gui/sprites/slot/empty_ring_slot",
            Self::Belt => "curios:gui/sprites/slot/empty_belt_slot",
            Self::Feet => "curios:gui/sprites/slot/empty_feet_slot",
            Self::Charm => "curios:gui/sprites/slot/empty_charm_slot",
            Self::Curio => "curios:gui/sprites/slot/empty_curio_slot",
        }
    }

    pub(crate) const fn fallback_glyph(self) -> &'static str {
        match self {
            Self::Head => "H",
            Self::Necklace => "N",
            Self::Back => "K",
            Self::Body => "B",
            Self::Bracelet => "W",
            Self::Hands => "G",
            Self::Ring => "R",
            Self::Belt => "L",
            Self::Feet => "F",
            Self::Charm => "M",
            Self::Curio => "C",
        }
    }

    pub(crate) const fn to_render_slot(self) -> RenderCurioSlot {
        match self {
            Self::Head => RenderCurioSlot::Head,
            Self::Necklace => RenderCurioSlot::Necklace,
            Self::Back => RenderCurioSlot::Back,
            Self::Body => RenderCurioSlot::Custom("body"),
            Self::Bracelet => RenderCurioSlot::Bracelet,
            Self::Hands => RenderCurioSlot::Hands,
            Self::Ring => RenderCurioSlot::Ring,
            Self::Belt => RenderCurioSlot::Belt,
            Self::Feet => RenderCurioSlot::Feet,
            Self::Charm => RenderCurioSlot::Charm,
            Self::Curio => RenderCurioSlot::Custom("curio"),
        }
    }
}

/// Slot category for each of the 30 Curios indices (paired 2-per-row for the 2-column drawer).
pub(crate) const fn curio_slot_kind(index: usize) -> CurioSlotKind {
    match index {
        0..=1 => CurioSlotKind::Head,
        2..=3 => CurioSlotKind::Necklace,
        4..=5 => CurioSlotKind::Back,
        6..=7 => CurioSlotKind::Body,
        8..=9 => CurioSlotKind::Bracelet,
        10..=11 => CurioSlotKind::Hands,
        12..=15 => CurioSlotKind::Ring,
        16..=17 => CurioSlotKind::Belt,
        18..=19 => CurioSlotKind::Feet,
        20..=23 => CurioSlotKind::Charm,
        _ => CurioSlotKind::Curio,
    }
}

/// Returns whether an item can be equipped into Curios at all.
pub(crate) fn is_curio_item(item: &str) -> bool {
    (item.starts_with("artifacts:") && item != "artifacts:mimic_spawn_egg")
        || (item.starts_with("relics:")
            && item != "relics:infinity_ham"
            && item != "relics:relic_experience_bottle"
            && item != "relics:golden_tooth"
            && item != "relics:pet_bone"
            && item != "relics:raw_meatball"
            && item != "relics:cooked_meatball")
        || item.starts_with("ramcompat:")
        || item.starts_with("curios:")
}

/// Preferred PC Curios slot categories for each Artifact / Relic item.
/// Universal `Curio` slots (`24..30`) additionally accept every curio item as overflow.
pub(crate) fn item_curio_kinds(item: &str) -> &'static [CurioSlotKind] {
    use CurioSlotKind::*;
    match item {
        // Head
        "artifacts:anglers_hat"
        | "artifacts:cowboy_hat"
        | "artifacts:night_vision_goggles"
        | "artifacts:novelty_drinking_hat"
        | "artifacts:plastic_drinking_hat"
        | "artifacts:snorkel"
        | "artifacts:superstitious_hat"
        | "artifacts:villager_hat"
        | "relics:piglin_mask"
        | "relics:chef_hat" => &[Head],

        // Necklace (and multi-slot necklace/charm) — matches Java `data/artifacts/tags/item/slot/necklace.json`
        "artifacts:charm_of_sinking" => &[Necklace, Charm],
        "artifacts:charm_of_shrinking"
        | "artifacts:cross_necklace"
        | "artifacts:flame_pendant"
        | "artifacts:lucky_scarf"
        | "artifacts:panic_necklace"
        | "artifacts:scarf_of_invisibility"
        | "artifacts:shock_pendant"
        | "artifacts:thorn_pendant"
        | "relics:reflective_necklace"
        | "relics:reflection_necklace"
        | "relics:jellyfish_necklace"
        | "relics:holy_locket" => &[Necklace],

        // Back — matches Java `data/curios/tags/item/back.json` (`relics` + `ramcompat`)
        "ramcompat:frost_robe"
        | "relics:midnight_mantle"
        | "relics:midnight_robe"
        | "relics:leafy_mantle"
        | "relics:glitchy_mantle"
        | "relics:ghostly_mantle"
        | "relics:arrow_quiver"
        | "relics:elytra_booster"
        | "relics:astral_satchel" => &[Back],

        // Body
        "artifacts:umbrella"
        | "relics:shield_of_retaliation"
        | "relics:sphere_of_self_sacrifice" => &[Body],

        // Hands — matches Java `data/artifacts/tags/item/slot/hands.json` (includes `withered_bracelet`)
        "artifacts:digging_claws"
        | "artifacts:feral_claws"
        | "artifacts:fire_gauntlet"
        | "artifacts:golden_hook"
        | "artifacts:pickaxe_heater"
        | "artifacts:pocket_piston"
        | "artifacts:power_glove"
        | "artifacts:vampiric_glove"
        | "artifacts:withered_bracelet"
        | "relics:enders_hand"
        | "relics:rage_glove"
        | "relics:wool_mitten" => &[Hands],

        // Ring (Onion Ring fits Hands & Ring per `data/artifacts/tags/item/slot/hands.json`)
        "artifacts:onion_ring" => &[Hands, Ring],
        "relics:bastion_ring" | "relics:ring_of_the_seven_deadly_sins" => &[Ring],

        // Belt — matches Java `data/artifacts/tags/item/slot/belt.json` + `relics` `belt.json`
        "artifacts:chorus_totem" => &[Belt, Charm],
        "artifacts:antidote_vessel"
        | "artifacts:cloud_in_a_bottle"
        | "artifacts:crystal_heart"
        | "artifacts:helium_flamingo"
        | "artifacts:obsidian_skull"
        | "artifacts:universal_attractor"
        | "artifacts:warp_drive"
        | "relics:kinetic_belt"
        | "relics:hunting_belt"
        | "relics:hunter_belt"
        | "relics:drowned_belt"
        | "relics:leather_belt"
        | "relics:spore_sack"
        | "relics:blazing_flask" => &[Belt],

        // Feet — matches Java `data/artifacts/tags/item/slot/feet.json` + `relics` `feet.json`
        "artifacts:aqua_dashers"
        | "artifacts:bunny_hoppers"
        | "artifacts:flippers"
        | "artifacts:kitty_slippers"
        | "artifacts:rooted_boots"
        | "artifacts:running_shoes"
        | "artifacts:snowshoes"
        | "artifacts:steadfast_spikes"
        | "artifacts:strider_shoes"
        | "relics:roller_skate"
        | "relics:roller_skates"
        | "relics:springy_boot"
        | "relics:cut_glass_boot"
        | "relics:amphibian_boot"
        | "relics:aqua_walker"
        | "relics:ice_breaker"
        | "relics:ice_skates"
        | "relics:magma_walker" => &[Feet],

        // Charm — matches Java `data/curios/tags/item/charm.json` (`relics` + `ramcompat`)
        "ramcompat:stink_gland"
        | "ramcompat:tendon_lump"
        | "artifacts:everlasting_beef"
        | "artifacts:eternal_steak"
        | "relics:experience_disperser"
        | "relics:chorus_inhibitor"
        | "relics:clot_of_time"
        | "relics:spatial_sign"
        | "relics:horse_flute"
        | "relics:rider_flute"
        | "relics:chorus_staff"
        | "relics:shadow_glaive" => &[Charm],

        // Universal slot (`data/artifacts/tags/item/slot/all.json`: `whoopee_cushion`)
        "artifacts:whoopee_cushion" => &[Curio],

        _ => &[Curio],
    }
}

/// Whether `slot` accepts `item` according to PC Curios slot typing rules.
pub(crate) fn curio_slot_accepts(slot: usize, item: &str) -> bool {
    if slot >= CURIOS_SLOT_COUNT || !is_curio_item(item) {
        return false;
    }
    let kind = curio_slot_kind(slot);
    if kind == CurioSlotKind::Curio {
        return true;
    }
    let allowed = item_curio_kinds(item);
    allowed.contains(&kind) || allowed == [CurioSlotKind::Curio]
}

/// Picks the best empty slot for quick-equipping `item`:
/// 1. First empty slot matching the item's preferred category (`Head`, `Belt`, `Feet`, ...).
/// 2. Otherwise the first empty universal `Curio` overflow slot (`24..30`).
pub(crate) fn first_compatible_curio_slot(
    slots: &[Option<ItemStack>],
    item: &str,
) -> Option<usize> {
    if !is_curio_item(item) {
        return None;
    }
    let len = slots.len().min(CURIOS_SLOT_COUNT);
    for &wanted in item_curio_kinds(item) {
        if wanted == CurioSlotKind::Curio {
            continue;
        }
        for (idx, cell) in slots.iter().enumerate().take(len) {
            if cell.is_none() && curio_slot_kind(idx) == wanted {
                return Some(idx);
            }
        }
    }
    for (idx, cell) in slots.iter().enumerate().take(len) {
        if cell.is_none() && curio_slot_kind(idx) == CurioSlotKind::Curio {
            return Some(idx);
        }
    }
    None
}

#[derive(Clone, Serialize, Deserialize)]
struct SavedCurioEntry {
    slot: usize,
    item: String,
    count: u32,
    #[serde(default)]
    damage: u32,
}

/// Loads saved Curios slots from a JSON file, returning a 30-slot vector.
pub(crate) fn load_curios_slots_file(path: &Path) -> Vec<Option<ItemStack>> {
    let mut slots = vec![None; CURIOS_SLOT_COUNT];
    let Ok(raw) = std::fs::read_to_string(path) else {
        return slots;
    };
    let Ok(entries) = serde_json::from_str::<Vec<SavedCurioEntry>>(&raw) else {
        return slots;
    };
    for e in entries {
        if e.slot < CURIOS_SLOT_COUNT && e.count > 0 {
            let mut st = ItemStack::new(&e.item, e.count);
            st.damage = e.damage;
            slots[e.slot] = Some(st);
        }
    }
    slots
}

/// Saves a 30-slot Curios vector to a JSON file, creating parent directories if needed.
pub(crate) fn save_curios_slots_file(path: &Path, slots: &[Option<ItemStack>]) {
    if let Some(parent) = path.parent()
        && !parent.as_os_str().is_empty()
    {
        let _ = std::fs::create_dir_all(parent);
    }
    let entries: Vec<SavedCurioEntry> = slots
        .iter()
        .enumerate()
        .take(CURIOS_SLOT_COUNT)
        .filter_map(|(slot, s)| {
            s.as_ref()
                .filter(|st| st.count > 0)
                .map(|st| SavedCurioEntry {
                    slot,
                    item: st.item.to_string(),
                    count: st.count,
                    damage: st.damage,
                })
        })
        .collect();
    if let Ok(json) = serde_json::to_string_pretty(&entries) {
        let _ = std::fs::write(path, json);
    }
}

pub(crate) struct CuriosState {
    pub slots: Vec<Option<ItemStack>>,
    pub open: bool,
    pub scroll_row: usize,
    pub cosmetic_mode: bool,
    pub hidden_cosmetics: [bool; CURIOS_SLOT_COUNT],
    pub dragging_scrollbar: bool,
    pub last_selected_relic: Option<String>,
    pub relic_xp: HashMap<String, u32>,
    loaded_dir: Option<PathBuf>,
}

impl Default for CuriosState {
    fn default() -> Self {
        Self {
            slots: vec![None; CURIOS_SLOT_COUNT],
            open: false,
            scroll_row: 0,
            cosmetic_mode: false,
            hidden_cosmetics: [false; CURIOS_SLOT_COUNT],
            dragging_scrollbar: false,
            last_selected_relic: None,
            relic_xp: HashMap::new(),
            loaded_dir: None,
        }
    }
}

pub(crate) fn level_from_xp(xp: u32) -> (u8, u32, u32) {
    let mut lvl: u8 = 1;
    let mut rem = xp;
    while lvl < 10 {
        let req = 100 * u32::from(lvl);
        if rem < req {
            return (lvl, rem, req);
        }
        rem -= req;
        lvl += 1;
    }
    (10, rem, 1000)
}

fn tr_curios(key: &str, fallback: &str) -> String {
    let v = lang::get(key);
    if v == key { fallback.to_owned() } else { v }
}

fn tr_curios_level(lvl: u8, rem: u32, req: u32) -> String {
    let tmpl = lang::get("curios.tooltip.level");
    if tmpl == "curios.tooltip.level" {
        return format!("Relic Lv. {lvl} ({rem}/{req} XP)");
    }
    let mut out = tmpl;
    for arg in [lvl.to_string(), rem.to_string(), req.to_string()] {
        if let Some(pos) = out.find("%s") {
            out.replace_range(pos..pos + 2, &arg);
        }
    }
    out
}

/// Converts equipped Curios slots into renderable 3D wearable entries for `mobs/render.rs`,
/// filtering to registered wearables so GPU skinning remains active when none are worn.
pub(crate) fn build_render_curios(
    slots: &[Option<ItemStack>],
    hidden: Option<&[bool; CURIOS_SLOT_COUNT]>,
) -> Vec<EquippedCurio> {
    let mut out = Vec::new();
    let mut per_slot_counts: HashMap<RenderCurioSlot, usize> = HashMap::new();
    for (idx, cell) in slots.iter().enumerate().take(CURIOS_SLOT_COUNT) {
        if hidden.is_some_and(|h| h[idx]) {
            continue;
        }
        let Some(stack) = cell.as_ref().filter(|s| s.count > 0) else {
            continue;
        };
        if horizon_client::mobs::render::curio_wearable(&stack.item).is_none() {
            continue;
        }
        let kind = curio_slot_kind(idx);
        let render_slot = if kind == CurioSlotKind::Curio {
            item_curio_kinds(&stack.item)
                .first()
                .copied()
                .unwrap_or(CurioSlotKind::Curio)
                .to_render_slot()
        } else {
            kind.to_render_slot()
        };
        // Per-slot-category index (`0` = main hand / front-right hip, `1` = off hand / front-left hip, ...)
        let local_idx = *per_slot_counts.entry(render_slot).or_insert(0);
        per_slot_counts.insert(render_slot, local_idx + 1);
        out.push(EquippedCurio {
            item_id: Arc::clone(&stack.item),
            slot: render_slot,
            slot_index: local_idx,
            enchanted: stack
                .extra
                .as_ref()
                .is_some_and(|e| !e.enchantments.is_empty()),
            flawless: false,
            active: true,
            variant: 0,
            color: None,
        });
    }
    out
}

#[derive(Clone, Copy)]
struct DrawerLayout {
    panel: [f32; 4],
    visible_rows: usize,
    max_scroll: usize,
    grid_x: f32,
    grid_y: f32,
    eye_btn: [f32; 4],
    star_btn: [f32; 4],
    up_btn: [f32; 4],
    track: [f32; 4],
    down_btn: [f32; 4],
}

impl Game<'_> {
    pub(crate) fn has_curio(&self, item_id: &str) -> bool {
        self.curios.slots.iter().any(|s| {
            s.as_ref()
                .is_some_and(|st| &*st.item == item_id && st.count > 0)
        })
    }

    #[allow(dead_code)]
    pub(crate) fn count_curio(&self, item_id: &str) -> usize {
        self.curios
            .slots
            .iter()
            .filter(|s| {
                s.as_ref()
                    .is_some_and(|st| &*st.item == item_id && st.count > 0)
            })
            .count()
    }

    #[allow(dead_code)]
    pub(crate) fn relic_level(&self, item_id: &str) -> u8 {
        let xp = self.curios.relic_xp.get(item_id).copied().unwrap_or(0);
        level_from_xp(xp).0
    }

    pub(crate) fn add_relic_xp(&mut self, item_id: &str, amount: u32) {
        if amount == 0 {
            return;
        }
        let prev_xp = self.curios.relic_xp.get(item_id).copied().unwrap_or(0);
        let prev_lvl = level_from_xp(prev_xp).0;
        let next_xp = prev_xp.saturating_add(amount);
        let next_lvl = level_from_xp(next_xp).0;
        self.curios.relic_xp.insert(item_id.to_owned(), next_xp);
        if next_lvl > prev_lvl {
            if let Some(p) = self.player.as_ref() {
                self.emit_sound(
                    "minecraft:entity.player.levelup",
                    [p.position.x, p.position.y + 1.0, p.position.z],
                    0.8,
                    1.2,
                );
            }
            self.save_curios_to_disk();
        } else if next_xp / 50 > prev_xp / 50 {
            self.save_curios_to_disk();
        }
    }

    /// Synchronizes the local player's equipped Curios AND 3D custom mod armor sets
    /// (Alex's Caves, Alex's Mobs) to the 3D player wearable layer.
    pub(crate) fn sync_local_curios_wearables(&self) {
        if self.lan_acting.is_some() {
            return;
        }
        super::builtin_artifacts::ensure_artifacts_wearables_registered();
        super::builtin_relics::ensure_relics_wearables_registered();
        super::builtin_alexscaves::armors::ensure_alexscaves_armors_registered();
        super::builtin_alexs_mobs::armors::ensure_alexsmobs_armors_registered();
        let mut wearables =
            build_render_curios(&self.curios.slots, Some(&self.curios.hidden_cosmetics));
        let player_invisible = self.potions.effects.get("invisibility").is_some();
        let player_gliding = self
            .player
            .as_ref()
            .is_some_and(|p| !p.ground.on_ground && p.velocity.y < -0.05);
        wearables.retain(|w| {
            !w.item_id.starts_with("artifacts:")
                || super::artifacts_abilities::CuriosRenderingHandler::should_render_worn_artifact(
                    &w.item_id,
                    player_invisible,
                    &self.artifacts.config,
                )
        });
        for w in &mut wearables {
            if let Some(prog) = self.relics.progress.get(&*w.item_id) {
                w.flawless = prog.quality >= 10;
            }
            match &*w.item_id {
                "relics:midnight_mantle" => {
                    w.variant = self
                        .relic_ability_mode("relics:midnight_mantle", "phase")
                        .min(1);
                }
                "relics:jellyfish_necklace" => {
                    w.active = self.relics.jellyfish_charges > 0;
                }
                "relics:kinetic_belt" => {
                    w.active = player_gliding;
                }
                _ => {}
            }
        }
        for (slot_idx, cell) in self.armor.iter().enumerate() {
            let Some(stack) = cell.as_ref().filter(|s| s.count > 0) else {
                continue;
            };
            // `ModelRockyChestplateRolling`: swap to curved rolling armadillo shell while rolling!
            let effective_id: Arc<str> = if &*stack.item == "alexsmobs:rocky_chestplate"
                && self.alexs_mobs.rocky_rolling_ticks > 0
            {
                Arc::from("alexsmobs:rocky_chestplate_rolling")
            } else {
                Arc::clone(&stack.item)
            };
            let Some(def) = horizon_client::mobs::render::curio_wearable(&effective_id) else {
                continue;
            };
            wearables.push(EquippedCurio {
                item_id: effective_id,
                slot: def.slot,
                slot_index: CURIOS_SLOT_COUNT + slot_idx,
                enchanted: stack
                    .extra
                    .as_ref()
                    .is_some_and(|e| !e.enchantments.is_empty()),
                flawless: false,
                active: true,
                variant: 0,
                color: stack
                    .extra
                    .as_ref()
                    .and_then(|e| e.dyed_color)
                    .map(|d| d as u32),
            });
        }
        horizon_client::mobs::render::set_equipped_curios(0, wearables);
    }

    fn curios_save_path(&self) -> Option<PathBuf> {
        let root = self.world_save_root();
        (!root.as_os_str().is_empty()).then(|| root.join("curios_slots.json"))
    }

    pub(crate) fn ensure_curios_loaded(&mut self) {
        if self.remote.is_some() || self.lan_acting.is_some() {
            return;
        }
        let dir = self.world_save_root();
        if dir.as_os_str().is_empty() || self.curios.loaded_dir.as_ref() == Some(&dir) {
            return;
        }
        self.curios.loaded_dir = Some(dir.clone());
        self.curios.slots = vec![None; CURIOS_SLOT_COUNT];
        self.curios.hidden_cosmetics = [false; CURIOS_SLOT_COUNT];
        self.curios.relic_xp.clear();
        if let Ok(raw) = std::fs::read_to_string(dir.join("reliquified_xp.json"))
            && let Ok(map) = serde_json::from_str::<HashMap<String, u32>>(&raw)
        {
            self.curios.relic_xp = map;
        }
        if let Ok(raw) = std::fs::read_to_string(dir.join("relics_progress.json"))
            && let Ok(map) = serde_json::from_str::<
                HashMap<String, super::builtin_relics_ui::RelicProgress>,
            >(&raw)
        {
            self.relics.progress = map;
        }
        if let Ok(raw) = std::fs::read_to_string(dir.join("curios_cosmetics.json"))
            && let Ok(hidden) = serde_json::from_str::<Vec<usize>>(&raw)
        {
            for idx in hidden {
                if idx < CURIOS_SLOT_COUNT {
                    self.curios.hidden_cosmetics[idx] = true;
                }
            }
        }
        if let Some(path) = self.curios_save_path() {
            self.curios.slots = load_curios_slots_file(&path);
        }
        self.sync_local_curios_wearables();
    }

    pub(crate) fn save_curios_to_disk(&self) {
        if self.lan_acting.is_some() {
            // Persisted per-guest via `save_guest_curios_by_conn` after guest turns.
            return;
        }
        if let Some(path) = self.curios_save_path() {
            save_curios_slots_file(&path, &self.curios.slots);
        }
        let root = self.world_save_root();
        if !root.as_os_str().is_empty() {
            let hidden: Vec<usize> = self
                .curios
                .hidden_cosmetics
                .iter()
                .enumerate()
                .filter_map(|(i, &h)| h.then_some(i))
                .collect();
            if let Ok(json) = serde_json::to_string(&hidden) {
                let _ = std::fs::write(root.join("curios_cosmetics.json"), json);
            }
            if let Ok(json) = serde_json::to_string_pretty(&self.curios.relic_xp) {
                let _ = std::fs::write(root.join("reliquified_xp.json"), json);
            }
            if let Ok(json) = serde_json::to_string_pretty(&self.relics.progress) {
                let _ = std::fs::write(root.join("relics_progress.json"), json);
            }
        }
    }

    /// Toggles the Curios panel open/closed from gameplay or inventory (`key.curios.open`, default K).
    pub(crate) fn toggle_curios_hotkey(&mut self) {
        if self.spectator() || self.in_portal_transition() {
            return;
        }
        match self.screen {
            Screen::Playing => {
                if self.creative {
                    self.set_screen(Screen::Creative);
                    self.refresh_creative_tabs();
                    self.creative_screen.reopen();
                    self.refresh_saved_hotbars();
                } else {
                    self.set_screen(Screen::Inventory);
                }
                self.set_curios_open(true);
                self.capture(false);
                self.emit_sound("minecraft:ui.button.click", [0.0, 0.0, 0.0], 0.5, 1.0);
            }
            Screen::Inventory | Screen::Creative if self.curios_screen_open() => {
                let next = !self.curios.open;
                self.set_curios_open(next);
                self.emit_sound("minecraft:ui.button.click", [0.0, 0.0, 0.0], 0.5, 1.0);
            }
            _ => {}
        }
    }

    fn set_curios_open(&mut self, open: bool) {
        self.curios.open = open;
        self.curios.dragging_scrollbar = false;
        if open {
            // Match PC Curios: opening the left-side Curios drawer closes the Recipe Book so
            // both left-side drawers never collide.
            self.level.recipe_book.open[horizon_client::recipe_book::BookType::Crafting.index()] =
                false;
        }
    }

    pub(crate) fn curios_screen_open(&self) -> bool {
        self.screen == Screen::Creative
            || (self.screen == Screen::Inventory
                && self.container.is_none()
                && self.station.is_none()
                && self.craft_size != 3
                && !self.mount_active())
    }

    fn curios_button_rect(&self, batch: &HudBatch) -> Option<[f32; 4]> {
        if !self.curios_screen_open() {
            return None;
        }
        let img = self.container_image(batch);
        let (bx, by) = if self.screen == Screen::Creative {
            if self.creative_inventory_open() {
                // Exact PC Curios button position: top-left corner of Creative's player doll box.
                (img.left as f32 + 73.0, img.top as f32 + 6.0)
            } else {
                // Inside Creative's top-right header strip (right of the search EditBox at
                // x=82..162, above the scrollbar at y=18), clear on both PC and Android Bedrock.
                (img.left as f32 + 174.0, img.top as f32 + 3.0)
            }
        } else {
            // Exact PC Curios button position: top-left corner of Survival's player doll box.
            (img.left as f32 + 26.0, img.top as f32 + 8.0)
        };
        Some([bx, by, 14.0, 14.0])
    }

    fn relic_research_button_rect(&self, batch: &HudBatch) -> Option<[f32; 4]> {
        if !self.curios_screen_open() {
            return None;
        }
        let img = self.container_image(batch);
        if self.screen == Screen::Creative {
            if self.creative_inventory_open() {
                Some([img.left as f32 + 89.0, img.top as f32 + 6.0, 14.0, 14.0])
            } else {
                let edge = if self.curios.open {
                    (img.left as f32 - DRAWER_W + 2.0).max(2.0)
                } else {
                    img.left as f32
                };
                Some([(edge - 18.0).max(2.0), img.top as f32 + 4.0, 14.0, 14.0])
            }
        } else {
            // Next to the Field Guide book button on Survival Inventory (clear of the player doll).
            Some([img.left as f32 + 108.0, img.top as f32 + 63.0, 14.0, 14.0])
        }
    }

    fn field_guide_button_rect(&self, batch: &HudBatch) -> Option<[f32; 4]> {
        if !self.field_guide.client_config.show_inventory_button || !self.curios_screen_open() {
            return None;
        }
        let img = self.container_image(batch);
        let dx = self.field_guide.client_config.inventory_button_x_offset as f32 - 126.0;
        let dy = self.field_guide.client_config.inventory_button_y_offset as f32 - 61.0;
        if self.screen == Screen::Creative {
            if self.creative_inventory_open() {
                Some([
                    img.left as f32 + 105.0 + dx,
                    img.top as f32 + 4.0 + dy,
                    20.0,
                    18.0,
                ])
            } else {
                let edge = if self.curios.open {
                    (img.left as f32 - DRAWER_W + 2.0).max(2.0)
                } else {
                    img.left as f32
                };
                Some([(edge - 22.0).max(2.0), img.top as f32 + 22.0, 20.0, 18.0])
            }
        } else {
            // Exact Java `InventoryScreenMixin` + `ClientConfig`: 20×18 button at offsets
            // defaulting to (+126, +61); configured offsets shift it by their delta.
            Some([
                img.left as f32 + self.field_guide.client_config.inventory_button_x_offset as f32,
                img.top as f32 + self.field_guide.client_config.inventory_button_y_offset as f32,
                20.0,
                18.0,
            ])
        }
    }

    fn grassier_grass_button_rect(&self, batch: &HudBatch) -> Option<[f32; 4]> {
        if !self.curios_screen_open() || !self.has_grassier_grass_mod() {
            return None;
        }
        let img = self.container_image(batch);
        if self.screen == Screen::Creative {
            if self.creative_inventory_open() {
                // Relics and Field Guide occupy +89 and +105 in the creative header.
                Some([img.left as f32 + 127.0, img.top as f32 + 4.0, 14.0, 14.0])
            } else {
                let edge = if self.curios.open {
                    (img.left as f32 - DRAWER_W + 2.0).max(2.0)
                } else {
                    img.left as f32
                };
                Some([(edge - 18.0).max(2.0), img.top as f32 + 40.0, 14.0, 14.0])
            }
        } else {
            // The Relics button is at +108; this leaves its hit box clear.
            Some([img.left as f32 + 88.0, img.top as f32 + 63.0, 14.0, 14.0])
        }
    }

    fn curios_drawer_layout(&self, batch: &HudBatch) -> Option<DrawerLayout> {
        if !self.curios.open || !self.curios_screen_open() {
            return None;
        }
        let img = self.container_image(batch);
        let visible_rows = if self.screen == Screen::Creative {
            CREATIVE_VISIBLE_ROWS
        } else {
            SURVIVAL_VISIBLE_ROWS
        };
        let panel_h = if self.screen == Screen::Creative {
            136.0
        } else {
            166.0
        };
        // Attach seamlessly flush to the left edge of the Inventory/Creative window.
        let x = (img.left as f32 - DRAWER_W + 2.0).max(2.0);
        let y = (img.top as f32).max(2.0);
        let grid_x = x + PAD_X;
        let grid_y = y + HEADER_H;
        let grid_h = visible_rows as f32 * SLOT_SIZE;
        let scroll_x = x + SCROLL_X_OFF;
        let eye_btn = [x + 37.0, y + 6.0, 11.0, 11.0];
        let star_btn = [x + 49.0, y + 6.0, 11.0, 11.0];
        let up_btn = [scroll_x, grid_y, SCROLL_W, ARROW_H];
        let down_btn = [scroll_x, grid_y + grid_h - ARROW_H, SCROLL_W, ARROW_H];
        let track = [
            scroll_x,
            grid_y + ARROW_H,
            SCROLL_W,
            (grid_h - ARROW_H * 2.0).max(12.0),
        ];
        Some(DrawerLayout {
            panel: [x, y, DRAWER_W, panel_h],
            visible_rows,
            max_scroll: TOTAL_ROWS.saturating_sub(visible_rows),
            grid_x,
            grid_y,
            eye_btn,
            star_btn,
            up_btn,
            track,
            down_btn,
        })
    }

    fn curios_slot_at(&self, layout: &DrawerLayout, x: f32, y: f32) -> Option<usize> {
        let scroll = self.curios.scroll_row.min(layout.max_scroll);
        for vr in 0..layout.visible_rows {
            let row = scroll + vr;
            if row >= TOTAL_ROWS {
                break;
            }
            for col in 0..DRAWER_COLS {
                let idx = row * DRAWER_COLS + col;
                let sx = layout.grid_x + col as f32 * SLOT_SIZE;
                let sy = layout.grid_y + vr as f32 * SLOT_SIZE;
                if point_in_rect(x, y, [sx, sy, SLOT_SIZE, SLOT_SIZE]) {
                    return Some(idx);
                }
            }
        }
        None
    }

    pub(crate) fn curios_wants_touch_at(&self, batch: &HudBatch, x: f32, y: f32) -> bool {
        if self.relics.ui.open_item.is_some()
            || self.field_guide.book_ui.is_some()
            || self.grassier_grass.config_ui.is_some()
        {
            return true;
        }
        if let Some(btn) = self.curios_button_rect(batch)
            && point_in_rect(x, y, btn)
        {
            return true;
        }
        if let Some(rbtn) = self.relic_research_button_rect(batch)
            && point_in_rect(x, y, rbtn)
        {
            return true;
        }
        if let Some(fbtn) = self.field_guide_button_rect(batch)
            && point_in_rect(x, y, fbtn)
        {
            return true;
        }
        if let Some(layout) = self.curios_drawer_layout(batch)
            && point_in_rect(x, y, layout.panel)
        {
            return true;
        }
        false
    }

    /// True only when `(x, y)` hits an actual Curios item slot (not toggle/scroll/header buttons).
    /// Used by Android touch so tapping scroll arrows or buttons never drops a picked inventory stack.
    pub(crate) fn curios_touch_target_is_slot(&self, batch: &HudBatch, x: f32, y: f32) -> bool {
        if self.relics.ui.open_item.is_some()
            || self.field_guide.book_ui.is_some()
            || self.grassier_grass.config_ui.is_some()
        {
            return false;
        }
        let Some(layout) = self.curios_drawer_layout(batch) else {
            return false;
        };
        self.curios_slot_at(&layout, x, y).is_some()
    }

    /// Handles mousewheel scrolling when hovering the open Curios drawer.
    pub(crate) fn try_scroll_curios(&mut self, delta_y: f32) -> bool {
        if !self.curios.open || !self.curios_screen_open() || delta_y == 0.0 {
            return false;
        }
        let Some(size) = self
            .renderer
            .as_ref()
            .map(|r| [r.config.width, r.config.height])
        else {
            return false;
        };
        let batch = self.interface_batch(size);
        let Some(layout) = self.curios_drawer_layout(&batch) else {
            return false;
        };
        if !point_in_rect(self.cursor.0, self.cursor.1, layout.panel) {
            return false;
        }
        if delta_y > 0.0 {
            self.curios.scroll_row = self.curios.scroll_row.saturating_sub(1);
        } else {
            self.curios.scroll_row = (self.curios.scroll_row + 1).min(layout.max_scroll);
        }
        true
    }

    /// Updates scrollbar drag position while the left mouse button is held on the Curios scrollbar.
    pub(crate) fn curios_drag_scrollbar(&mut self) {
        if !self.curios.dragging_scrollbar || !self.dragging {
            self.curios.dragging_scrollbar = false;
            return;
        }
        let Some(size) = self
            .renderer
            .as_ref()
            .map(|r| [r.config.width, r.config.height])
        else {
            self.curios.dragging_scrollbar = false;
            return;
        };
        let batch = self.interface_batch(size);
        let Some(layout) = self.curios_drawer_layout(&batch) else {
            self.curios.dragging_scrollbar = false;
            return;
        };
        self.set_curios_scroll_from_y(&layout, self.cursor.1);
    }

    pub(crate) fn curios_release_mouse(&mut self) {
        self.curios.dragging_scrollbar = false;
    }

    fn set_curios_scroll_from_y(&mut self, layout: &DrawerLayout, y: f32) {
        if layout.max_scroll == 0 {
            self.curios.scroll_row = 0;
            return;
        }
        let frac = ((y - layout.track[1]) / layout.track[3].max(1.0)).clamp(0.0, 1.0);
        self.curios.scroll_row = (frac * layout.max_scroll as f32).round() as usize;
    }

    fn active_held_curio_item(&self) -> Option<String> {
        if let Some(c) = self.carried.as_ref()
            && is_curio_item(&c.item)
        {
            return Some(c.item.to_string());
        }
        if let Some(slot) = self.touch_picked_slot()
            && let Some(st) = self.slot_view(slot)
            && is_curio_item(&st.item)
        {
            return Some(st.item.to_string());
        }
        None
    }

    pub(crate) fn draw_curios_ui(&mut self, batch: &mut HudBatch) {
        self.ensure_curios_loaded();
        let Some(btn) = self.curios_button_rect(batch) else {
            // The Grassier config can be opened from its command even on a screen
            // where Curios' own button is unavailable. Its overlay is independent.
            self.draw_grassier_grass_config_ui(
                batch,
                batch.width,
                batch.height,
                self.cursor.0,
                self.cursor.1,
            );
            return;
        };

        let hovered_btn = point_in_rect(self.cursor.0, self.cursor.1, btn);
        let sprite_key = if self.curios.open || hovered_btn {
            "curios:gui/curios/button_highlighted"
        } else {
            "curios:gui/curios/button"
        };
        if let Some(r) = self.gui.atlas.sprites.get(sprite_key).copied() {
            batch.rect_uv(btn[0], btn[1], btn[2], btn[3], r, u32::MAX);
        } else {
            // Crisp fallback if mod textures aren't packed yet
            let atlas = &self.gui.atlas;
            let bg_col = if self.curios.open {
                rgba(74, 54, 18, 240)
            } else if hovered_btn {
                rgba(120, 120, 120, 220)
            } else {
                rgba(70, 70, 70, 200)
            };
            let border_col = if self.curios.open || hovered_btn {
                rgba(255, 205, 64, 255)
            } else {
                rgba(180, 150, 60, 255)
            };
            batch.fill(atlas, btn[0], btn[1], btn[2], btn[3], border_col);
            batch.fill(
                atlas,
                btn[0] + 1.0,
                btn[1] + 1.0,
                btn[2] - 2.0,
                btn[3] - 2.0,
                bg_col,
            );
            batch.fill(
                atlas,
                btn[0] + 4.0,
                btn[1] + 4.0,
                6.0,
                6.0,
                rgba(255, 212, 72, 255),
            );
            batch.fill(atlas, btn[0] + 5.0, btn[1] + 5.0, 4.0, 4.0, bg_col);
        }

        // Always render Relics Research and Field Guide buttons in the inventory bar
        // even when the Curios drawer itself is closed!
        if let Some(gbtn) = self.grassier_grass_button_rect(batch) {
            let hovered = point_in_rect(self.cursor.0, self.cursor.1, gbtn);
            let active = self.grassier_grass.config_ui.is_some();
            let border = if active || hovered {
                rgba(132, 206, 98, 255)
            } else {
                rgba(76, 126, 62, 255)
            };
            let bg = if active {
                rgba(32, 70, 28, 245)
            } else if hovered {
                rgba(46, 78, 40, 235)
            } else {
                rgba(30, 44, 28, 220)
            };
            batch.fill(&self.gui.atlas, gbtn[0], gbtn[1], gbtn[2], gbtn[3], border);
            batch.fill(
                &self.gui.atlas,
                gbtn[0] + 1.0,
                gbtn[1] + 1.0,
                gbtn[2] - 2.0,
                gbtn[3] - 2.0,
                bg,
            );
            batch.text(
                &self.gui.atlas,
                "G",
                gbtn[0] + 4.0,
                gbtn[1] + 3.0,
                u32::MAX,
                true,
            );
            if hovered {
                let label =
                    horizon_client::lang::get("grassiergrass.configuration.category.grassBlades");
                self.draw_tooltip_lines(
                    batch,
                    &[(Text::literal(label), 0xFFAA_EE88)],
                    self.cursor.0,
                    self.cursor.1,
                );
            }
        }
        if let Some(rbtn) = self.relic_research_button_rect(batch) {
            let hov_r = point_in_rect(self.cursor.0, self.cursor.1, rbtn);
            draw_mini_button(
                batch,
                &self.gui.atlas,
                rbtn,
                self.relics.ui.open_item.is_some(),
                hov_r,
            );
            if let Some(r) = self
                .gui
                .atlas
                .sprites
                .get("relics:gui/description/ability/icons/research")
                .copied()
            {
                batch.rect_uv(
                    rbtn[0] + 1.0,
                    rbtn[1] + 1.0,
                    rbtn[2] - 2.0,
                    rbtn[3] - 2.0,
                    r,
                    u32::MAX,
                );
            } else {
                batch.text(
                    &self.gui.atlas,
                    "*",
                    rbtn[0] + 4.0,
                    rbtn[1] + 3.0,
                    rgba(220, 150, 24, 255),
                    false,
                );
            }
            if hov_r && self.relics.ui.open_item.is_none() && self.field_guide.book_ui.is_none() {
                let label = horizon_client::lang::get("tooltip.relics.research.title");
                let text = if label.is_empty() || label == "tooltip.relics.research.title" {
                    "Relics Research".to_owned()
                } else {
                    label
                };
                self.draw_tooltip_lines(
                    batch,
                    &[(Text::literal(text), 0xFFFF_D455)],
                    self.cursor.0,
                    self.cursor.1,
                );
            }
        }
        if let Some(fbtn) = self.field_guide_button_rect(batch) {
            let hov_f = point_in_rect(self.cursor.0, self.cursor.1, fbtn);
            let fg_sprite = if self.field_guide.book_ui.is_some() || hov_f {
                "fieldguide:gui/sprites/widget/fieldguide_inventory_button_highlighted"
            } else {
                "fieldguide:gui/sprites/widget/fieldguide_inventory_button"
            };
            if let Some(r) = self.gui.atlas.sprites.get(fg_sprite).copied() {
                batch.rect_uv(fbtn[0], fbtn[1], fbtn[2], fbtn[3], r, u32::MAX);
            } else {
                draw_mini_button(
                    batch,
                    &self.gui.atlas,
                    fbtn,
                    self.field_guide.book_ui.is_some(),
                    hov_f,
                );
                batch.text(
                    &self.gui.atlas,
                    "B",
                    fbtn[0] + 7.0,
                    fbtn[1] + 5.0,
                    rgba(74, 140, 74, 255),
                    false,
                );
            }
            if hov_f && self.relics.ui.open_item.is_none() && self.field_guide.book_ui.is_none() {
                let label = horizon_client::lang::get("item.fieldguide.field_guide");
                self.draw_tooltip_lines(
                    batch,
                    &[(Text::literal(label), 0xFF90_EE90)],
                    self.cursor.0,
                    self.cursor.1,
                );
            }
        }

        let Some(layout) = self.curios_drawer_layout(batch) else {
            if hovered_btn
                && self.relics.ui.open_item.is_none()
                && self.field_guide.book_ui.is_none()
                && self.dawnera.dino_inv_mob_id.is_none()
                && self.alexs_mobs.transmutation_table_pos.is_none()
            {
                let label = tr_curios("curios.toggle", "Curios");
                self.draw_tooltip_lines(
                    batch,
                    &[(Text::literal(label), 0xFFFF_FFFF)],
                    self.cursor.0,
                    self.cursor.1,
                );
            }
            self.draw_relic_ui(batch);
            self.draw_field_guide_ui(batch);
            self.draw_dawnera_dino_inventory(batch);
            self.draw_alexsmobs_transmutation_ui(batch);
            self.draw_alexscaves_spelunkery_ui(batch);
            // The Grassier config is an inventory overlay, not part of the optional
            // Curios drawer. Keep it drawable after the drawer-closed early path.
            self.draw_grassier_grass_config_ui(
                batch,
                batch.width,
                batch.height,
                self.cursor.0,
                self.cursor.1,
            );
            return;
        };

        let scroll = self.curios.scroll_row.min(layout.max_scroll);
        self.curios.scroll_row = scroll;
        let panel = layout.panel;
        let atlas = &self.gui.atlas;

        // Authentic vanilla Minecraft #C6C6C6 container panel seamlessly flush on the right edge
        batch.fill(
            atlas,
            panel[0] - 1.0,
            panel[1] - 1.0,
            panel[2] + 2.0,
            panel[3] + 2.0,
            rgba(0, 0, 0, 255),
        );
        batch.fill(
            atlas,
            panel[0],
            panel[1],
            panel[2],
            panel[3],
            rgba(198, 198, 198, 255),
        );
        // Top & left white highlight bevel
        batch.fill(
            atlas,
            panel[0],
            panel[1],
            panel[2] - 1.0,
            2.0,
            rgba(255, 255, 255, 255),
        );
        batch.fill(
            atlas,
            panel[0],
            panel[1],
            2.0,
            panel[3] - 1.0,
            rgba(255, 255, 255, 255),
        );
        // Bottom & right dark shadow bevel
        batch.fill(
            atlas,
            panel[0] + 1.0,
            panel[1] + panel[3] - 2.0,
            panel[2] - 1.0,
            2.0,
            rgba(85, 85, 85, 255),
        );
        batch.fill(
            atlas,
            panel[0] + panel[2] - 2.0,
            panel[1] + 1.0,
            2.0,
            panel[3] - 1.0,
            rgba(85, 85, 85, 255),
        );

        // Header title ("Curios")
        let title_str = tr_curios("curios.name", "Curios");
        batch.text(
            atlas,
            &title_str,
            panel[0] + 5.0,
            panel[1] + 7.0,
            rgba(64, 64, 64, 255),
            false,
        );

        // Header button 1: Cosmetic visibility mode toggle (eye)
        let hovered_eye = point_in_rect(self.cursor.0, self.cursor.1, layout.eye_btn);
        draw_mini_button(
            batch,
            atlas,
            layout.eye_btn,
            self.curios.cosmetic_mode,
            hovered_eye,
        );
        let eye_sprite = if self.curios.cosmetic_mode {
            "curios:gui/curios/cosmetic_off"
        } else {
            "curios:gui/curios/cosmetic_on"
        };
        if let Some(r) = atlas.sprites.get(eye_sprite).copied() {
            batch.rect_uv(
                layout.eye_btn[0] + 1.0,
                layout.eye_btn[1] + 1.0,
                9.0,
                9.0,
                r,
                u32::MAX,
            );
        } else {
            batch.text(
                atlas,
                "o",
                layout.eye_btn[0] + 3.0,
                layout.eye_btn[1] + 1.0,
                rgba(48, 48, 48, 255),
                false,
            );
        }

        // Header button 2: Relic Research & Abilities
        let hovered_star = point_in_rect(self.cursor.0, self.cursor.1, layout.star_btn);
        draw_mini_button(batch, atlas, layout.star_btn, false, hovered_star);
        if let Some(r) = atlas
            .sprites
            .get("relics:gui/description/ability/icons/research")
            .copied()
        {
            batch.rect_uv(
                layout.star_btn[0] + 1.0,
                layout.star_btn[1] + 1.0,
                layout.star_btn[2] - 2.0,
                layout.star_btn[3] - 2.0,
                r,
                u32::MAX,
            );
        } else {
            batch.text(
                atlas,
                "*",
                layout.star_btn[0] + 3.0,
                layout.star_btn[1] + 2.0,
                rgba(185, 120, 12, 255),
                false,
            );
        }

        // Scrollable 2-column typed slot grid
        let held_curio = self.active_held_curio_item();
        let mut hovered_slot: Option<usize> = None;

        for vr in 0..layout.visible_rows {
            let row = scroll + vr;
            if row >= TOTAL_ROWS {
                break;
            }
            for col in 0..DRAWER_COLS {
                let idx = row * DRAWER_COLS + col;
                let sx = layout.grid_x + col as f32 * SLOT_SIZE;
                let sy = layout.grid_y + vr as f32 * SLOT_SIZE;
                let hovered =
                    point_in_rect(self.cursor.0, self.cursor.1, [sx, sy, SLOT_SIZE, SLOT_SIZE]);
                if hovered {
                    hovered_slot = Some(idx);
                }

                let compatible_highlight = held_curio
                    .as_deref()
                    .is_some_and(|item| curio_slot_accepts(idx, item));

                let atlas = &self.gui.atlas;
                // Vanilla recessed 18x18 slot
                batch.fill(atlas, sx, sy, 18.0, 18.0, rgba(255, 255, 255, 255));
                batch.fill(atlas, sx, sy, 17.0, 17.0, rgba(55, 55, 55, 255));
                batch.fill(
                    atlas,
                    sx + 1.0,
                    sy + 1.0,
                    16.0,
                    16.0,
                    if compatible_highlight {
                        rgba(148, 166, 132, 255)
                    } else {
                        rgba(139, 139, 139, 255)
                    },
                );

                // Subtle golden rim on compatible slots when carrying/picking a curio
                if compatible_highlight {
                    let rim = rgba(246, 214, 92, 185);
                    batch.fill(atlas, sx + 1.0, sy + 1.0, 16.0, 1.0, rim);
                    batch.fill(atlas, sx + 1.0, sy + 16.0, 16.0, 1.0, rim);
                    batch.fill(atlas, sx + 1.0, sy + 1.0, 1.0, 16.0, rim);
                    batch.fill(atlas, sx + 16.0, sy + 1.0, 1.0, 16.0, rim);
                }

                let kind = curio_slot_kind(idx);
                if self.curios.slots[idx].is_none() {
                    let key = kind.sprite_key();
                    let short = key.strip_prefix("curios:gui/sprites/slot/").unwrap_or("");
                    let sprite = atlas
                        .sprites
                        .get(key)
                        .or_else(|| {
                            atlas
                                .sprites
                                .get(format!("curios:gui/container/sprites/{short}").as_str())
                        })
                        .or_else(|| atlas.sprites.get(format!("curios:slot/{short}").as_str()))
                        .copied();
                    if let Some(r) = sprite {
                        batch.rect_uv(sx + 1.0, sy + 1.0, 16.0, 16.0, r, u32::MAX);
                    } else {
                        batch.text(
                            atlas,
                            kind.fallback_glyph(),
                            sx + 6.0,
                            sy + 5.0,
                            rgba(95, 95, 95, 200),
                            false,
                        );
                    }
                } else if let Some(stack) = self.curios.slots[idx].clone() {
                    self.draw_item(batch, &stack, sx + 1.0, sy + 1.0);
                    self.draw_item_decorations(batch, &stack, sx + 1.0, sy + 1.0, None);
                }

                // Cosmetic visibility indicator dot (matching PC Curios RenderButton)
                if self.curios.cosmetic_mode || self.curios.hidden_cosmetics[idx] {
                    let atlas = &self.gui.atlas;
                    let dot_col = if self.curios.hidden_cosmetics[idx] {
                        rgba(210, 62, 62, 240)
                    } else {
                        rgba(74, 210, 118, 230)
                    };
                    batch.fill(atlas, sx + 12.0, sy + 2.0, 4.0, 4.0, rgba(30, 30, 30, 230));
                    batch.fill(atlas, sx + 13.0, sy + 3.0, 2.0, 2.0, dot_col);
                }

                if hovered {
                    let atlas = &self.gui.atlas;
                    batch.fill(
                        atlas,
                        sx + 1.0,
                        sy + 1.0,
                        16.0,
                        16.0,
                        rgba(255, 255, 255, 80),
                    );
                }
            }
        }

        // Scrollbar: Up button, track + thumb, Down button
        let atlas = &self.gui.atlas;
        let can_up = scroll > 0;
        let can_down = scroll < layout.max_scroll;
        let hov_up = point_in_rect(self.cursor.0, self.cursor.1, layout.up_btn);
        let hov_down = point_in_rect(self.cursor.0, self.cursor.1, layout.down_btn);
        draw_mini_button(batch, atlas, layout.up_btn, !can_up, hov_up && can_up);
        draw_arrow_up(
            batch,
            atlas,
            layout.up_btn[0] + 3.0,
            layout.up_btn[1] + 4.0,
            if can_up {
                rgba(48, 48, 48, 255)
            } else {
                rgba(130, 130, 130, 255)
            },
        );

        // Recessed track
        let tr = layout.track;
        batch.fill(atlas, tr[0], tr[1], tr[2], tr[3], rgba(255, 255, 255, 255));
        batch.fill(
            atlas,
            tr[0],
            tr[1],
            tr[2] - 1.0,
            tr[3] - 1.0,
            rgba(55, 55, 55, 255),
        );
        batch.fill(
            atlas,
            tr[0] + 1.0,
            tr[1] + 1.0,
            tr[2] - 2.0,
            tr[3] - 2.0,
            rgba(139, 139, 139, 255),
        );

        // Vanilla beveled scrollbar thumb
        let inner_h = (tr[3] - 2.0).max(8.0);
        let thumb_h =
            ((layout.visible_rows as f32 / TOTAL_ROWS as f32) * inner_h).clamp(14.0, inner_h);
        let travel = (inner_h - thumb_h).max(0.0);
        let thumb_y = if layout.max_scroll > 0 {
            tr[1] + 1.0 + (scroll as f32 / layout.max_scroll as f32) * travel
        } else {
            tr[1] + 1.0
        };
        let thumb_rect = [tr[0] + 1.0, thumb_y, tr[2] - 2.0, thumb_h];
        let hov_thumb = self.curios.dragging_scrollbar
            || point_in_rect(self.cursor.0, self.cursor.1, thumb_rect);
        draw_mini_button(batch, atlas, thumb_rect, false, hov_thumb);

        draw_mini_button(
            batch,
            atlas,
            layout.down_btn,
            !can_down,
            hov_down && can_down,
        );
        draw_arrow_down(
            batch,
            atlas,
            layout.down_btn[0] + 3.0,
            layout.down_btn[1] + 4.0,
            if can_down {
                rgba(48, 48, 48, 255)
            } else {
                rgba(130, 130, 130, 255)
            },
        );

        // Footer status strip: hovered slot type or equipped count ("4/30")
        let equipped_count = self
            .curios
            .slots
            .iter()
            .filter(|s| s.as_ref().is_some_and(|st| st.count > 0))
            .count();
        let footer = if let Some(idx) = hovered_slot {
            let kind = curio_slot_kind(idx);
            tr_curios(kind.lang_key(), kind.fallback_glyph())
        } else {
            format!("{equipped_count}/{CURIOS_SLOT_COUNT}")
        };
        let fw = HudBatch::text_width(atlas, &footer);
        let fx = panel[0] + ((panel[2] - fw) * 0.5).max(4.0);
        let fy = panel[1] + panel[3] - 13.0;
        batch.text(atlas, &footer, fx, fy, rgba(72, 72, 72, 255), false);

        // Redraw carried stack above the Curios drawer so dragging items over Curios never hides them!
        if self.carried.is_some() {
            self.draw_carried(batch);
        }

        // Hover tooltips (only when not carrying an item)
        if self.carried.is_none() {
            if let Some(idx) = hovered_slot {
                let kind = curio_slot_kind(idx);
                let slot_label = tr_curios(kind.lang_key(), kind.fallback_glyph());
                if let Some(stack) = self.curios.slots[idx].clone() {
                    let mut lines = self.stack_tooltip_lines(&stack, false, false);
                    lines.push((Text::literal(slot_label), 0xFFAA_AAAA));
                    if is_relic_item(&stack.item) {
                        let xp = self.curios.relic_xp.get(&*stack.item).copied().unwrap_or(0);
                        let (lvl, rem, req) = level_from_xp(xp);
                        lines.push((Text::literal(tr_curios_level(lvl, rem, req)), 0xFFFF_D455));
                        lines.push((
                            Text::literal(tr_curios(
                                "curios.tooltip.right_click_relic",
                                "Right-click to view Relic abilities",
                            )),
                            0xFF88_CCFF,
                        ));
                    }
                    if self.curios.cosmetic_mode || self.curios.hidden_cosmetics[idx] {
                        let vis = if self.curios.hidden_cosmetics[idx] {
                            tr_curios("curios.cosmetic.hide", "Hidden on Player")
                        } else {
                            tr_curios("curios.cosmetic.show", "Visible on Player")
                        };
                        lines.push((Text::literal(vis), 0xFFCC_CCAA));
                    }
                    if !lines.is_empty() {
                        self.draw_tooltip_lines(batch, &lines, self.cursor.0, self.cursor.1);
                    }
                } else {
                    let mut lines = vec![(Text::literal(slot_label), 0xFFFF_FFFF)];
                    if self.curios.cosmetic_mode {
                        let vis = if self.curios.hidden_cosmetics[idx] {
                            tr_curios("curios.cosmetic.hide", "Hidden on Player")
                        } else {
                            tr_curios("curios.cosmetic.show", "Visible on Player")
                        };
                        lines.push((Text::literal(vis), 0xFFAA_AAAA));
                    }
                    self.draw_tooltip_lines(batch, &lines, self.cursor.0, self.cursor.1);
                }
            } else if hovered_eye {
                let label = tr_curios("curios.cosmetic.toggle", "Toggle Cosmetic Visibility");
                self.draw_tooltip_lines(
                    batch,
                    &[(Text::literal(label), 0xFFFF_FFFF)],
                    self.cursor.0,
                    self.cursor.1,
                );
            } else if hovered_star {
                let label = tr_curios("curios.relic_info", "Relic Research & Abilities");
                self.draw_tooltip_lines(
                    batch,
                    &[(Text::literal(label), 0xFFFF_D455)],
                    self.cursor.0,
                    self.cursor.1,
                );
            } else if hovered_btn {
                let label = tr_curios("curios.toggle", "Curios");
                self.draw_tooltip_lines(
                    batch,
                    &[(Text::literal(label), 0xFFFF_FFFF)],
                    self.cursor.0,
                    self.cursor.1,
                );
            }
        }

        self.draw_relic_ui(batch);
        self.draw_field_guide_ui(batch);
        self.draw_dawnera_dino_inventory(batch);
        self.draw_alexsmobs_transmutation_ui(batch);
        self.draw_alexscaves_spelunkery_ui(batch);
        self.draw_grassier_grass_config_ui(
            batch,
            batch.width,
            batch.height,
            self.cursor.0,
            self.cursor.1,
        );
    }

    pub(crate) fn try_click_curios(&mut self, batch: &HudBatch, right_click: bool) -> bool {
        if self.try_click_grassier_grass_config_ui(
            self.cursor.0,
            self.cursor.1,
            batch.width,
            batch.height,
        ) {
            return true;
        }
        if let Some(gbtn) = self.grassier_grass_button_rect(batch)
            && point_in_rect(self.cursor.0, self.cursor.1, gbtn)
        {
            if self.grassier_grass.config_ui.is_some() {
                self.grassier_grass.config_ui = None;
            } else {
                self.open_grassier_grass_config_ui();
            }
            self.emit_sound("minecraft:ui.button.click", [0.0, 0.0, 0.0], 0.5, 1.0);
            return true;
        }
        if self.try_click_alexscaves_spelunkery_ui(batch) {
            return true;
        }
        if self.try_click_alexsmobs_transmutation_ui(batch) {
            return true;
        }
        if self.try_click_dawnera_dino_inventory(batch) {
            return true;
        }
        if self.try_click_field_guide(batch) {
            return true;
        }
        if self.try_click_relic_ui(batch) {
            return true;
        }
        self.ensure_curios_loaded();

        if let Some(rbtn) = self.relic_research_button_rect(batch)
            && point_in_rect(self.cursor.0, self.cursor.1, rbtn)
        {
            if self.relics.ui.open_item.is_some() {
                self.relics.ui.open_item = None;
                self.relics.ui.research = None;
            } else {
                let target = self
                    .held()
                    .map(|s| s.item.to_string())
                    .filter(|id| super::builtin_relics_ui::is_relic_item(id))
                    .or_else(|| {
                        self.curios
                            .slots
                            .iter()
                            .flatten()
                            .map(|s| s.item.to_string())
                            .find(|id| super::builtin_relics_ui::is_relic_item(id))
                    })
                    .or_else(|| {
                        self.inventory
                            .iter()
                            .flatten()
                            .map(|s| s.item.to_string())
                            .find(|id| super::builtin_relics_ui::is_relic_item(id))
                    })
                    .unwrap_or_else(|| "relics:infinity_ham".to_owned());
                self.field_guide.book_ui = None;
                self.open_relic_ui(&target);
            }
            self.emit_sound("minecraft:ui.button.click", [0.0, 0.0, 0.0], 0.5, 1.1);
            return true;
        }
        if let Some(fbtn) = self.field_guide_button_rect(batch)
            && point_in_rect(self.cursor.0, self.cursor.1, fbtn)
        {
            if self.field_guide.book_ui.is_some() {
                self.field_guide.book_ui = None;
            } else {
                self.relics.ui.open_item = None;
                self.relics.ui.research = None;
                self.open_field_guide_keybind();
            }
            self.emit_sound("minecraft:item.book.page_turn", [0.0, 0.0, 0.0], 0.6, 1.0);
            return true;
        }

        // 1. Toggle Curios button
        if let Some(btn) = self.curios_button_rect(batch)
            && point_in_rect(self.cursor.0, self.cursor.1, btn)
        {
            let next = !self.curios.open;
            self.set_curios_open(next);
            self.emit_sound("minecraft:ui.button.click", [0.0, 0.0, 0.0], 0.5, 1.0);
            return true;
        }

        let Some(layout) = self.curios_drawer_layout(batch) else {
            return false;
        };
        if !point_in_rect(self.cursor.0, self.cursor.1, layout.panel) {
            return false;
        }

        // 2. Cosmetic visibility mode toggle
        if point_in_rect(self.cursor.0, self.cursor.1, layout.eye_btn) {
            self.curios.cosmetic_mode = !self.curios.cosmetic_mode;
            self.emit_sound("minecraft:ui.button.click", [0.0, 0.0, 0.0], 0.5, 1.05);
            return true;
        }

        // 3. Relic Research & Abilities [*] button
        if point_in_rect(self.cursor.0, self.cursor.1, layout.star_btn) {
            let target = self
                .curios
                .last_selected_relic
                .clone()
                .filter(|id| self.has_curio(id))
                .or_else(|| {
                    self.curios
                        .slots
                        .iter()
                        .flatten()
                        .find(|s| is_relic_item(&s.item))
                        .map(|s| s.item.to_string())
                })
                .or_else(|| {
                    self.inventory
                        .iter()
                        .flatten()
                        .find(|s| is_relic_item(&s.item))
                        .map(|s| s.item.to_string())
                });
            if let Some(id) = target {
                self.curios.last_selected_relic = Some(id.clone());
                self.open_relic_ui(&id);
                self.emit_sound("minecraft:ui.button.click", [0.0, 0.0, 0.0], 0.5, 1.15);
            }
            return true;
        }

        // 4. Scrollbar buttons & track
        if point_in_rect(self.cursor.0, self.cursor.1, layout.up_btn) {
            if self.curios.scroll_row > 0 {
                self.curios.scroll_row -= 1;
                self.emit_sound("minecraft:ui.button.click", [0.0, 0.0, 0.0], 0.35, 1.1);
            }
            return true;
        }
        if point_in_rect(self.cursor.0, self.cursor.1, layout.down_btn) {
            if self.curios.scroll_row < layout.max_scroll {
                self.curios.scroll_row += 1;
                self.emit_sound("minecraft:ui.button.click", [0.0, 0.0, 0.0], 0.35, 0.95);
            }
            return true;
        }
        if point_in_rect(self.cursor.0, self.cursor.1, layout.track) {
            self.set_curios_scroll_from_y(&layout, self.cursor.1);
            self.curios.dragging_scrollbar = !right_click && self.carried.is_none();
            return true;
        }

        // 5. Slot grid click
        let Some(idx) = self.curios_slot_at(&layout, self.cursor.0, self.cursor.1) else {
            return true;
        };

        // In cosmetic visibility mode with empty hand, clicking a slot toggles its visibility.
        if self.curios.cosmetic_mode && self.carried.is_none() && !right_click {
            self.curios.hidden_cosmetics[idx] = !self.curios.hidden_cosmetics[idx];
            self.save_curios_to_disk();
            self.sync_local_curios_wearables();
            self.emit_sound(
                "minecraft:ui.button.click",
                [0.0, 0.0, 0.0],
                0.45,
                if self.curios.hidden_cosmetics[idx] {
                    0.8
                } else {
                    1.15
                },
            );
            return true;
        }

        // Right-clicking an equipped Relic/Artifact with empty hand opens its Relic Research UI!
        if right_click
            && self.carried.is_none()
            && let Some(st) = self.curios.slots[idx].as_ref()
            && is_relic_item(&st.item)
        {
            let id = st.item.to_string();
            self.curios.last_selected_relic = Some(id.clone());
            self.open_relic_ui(&id);
            self.emit_sound("minecraft:ui.button.click", [0.0, 0.0, 0.0], 0.5, 1.15);
            return true;
        }

        // Keep Curios slots behaving identically to standard vanilla inventory slots
        // (tap/click picks up, places, or swaps smoothly; only Shift quick-moves).
        let shift = self.has_shift_down();
        let remote = self.remote.is_some();
        let creative_screen = self.screen == Screen::Creative;

        if shift {
            if self.curios.slots[idx].is_none() {
                return true;
            }
            if remote && !creative_screen {
                // Authoritative server moves the item to inventory and replies with
                // `ContainerSetContent` + `horizon:curios_sync`.
                self.curios_slot_click(idx as u16, false, true);
            }
            if let Some(st) = self.curios.slots[idx].take() {
                let leftover = self.add_stack_to_inventory(st);
                self.curios.slots[idx] = leftover;
                if remote && creative_screen {
                    self.curios_creative_set(idx as u16, self.curios.slots[idx].as_ref());
                    self.send_creative_slots();
                } else if !remote {
                    self.save_curios_to_disk();
                }
                self.sync_local_curios_wearables();
                self.emit_sound(
                    "minecraft:item.armor.equip_generic",
                    [0.0, 0.0, 0.0],
                    0.5,
                    0.85,
                );
            }
            return true;
        }

        // Reject placing an incompatible item into this typed Curios slot without desyncing.
        if let Some(ref c) = self.carried
            && !curio_slot_accepts(idx, &c.item)
        {
            self.emit_sound("minecraft:ui.button.click", [0.0, 0.0, 0.0], 0.35, 0.6);
            return true;
        }

        // Send Survival `ClickSlot` BEFORE mutating local `self.carried` so the packet's hashed
        // carried stack matches the server's pre-click state.
        if remote && !creative_screen {
            self.curios_slot_click(idx as u16, right_click, false);
        }

        let cur = self.carried.take();
        let slot_item = self.curios.slots[idx].take();
        let mut equipped_now = false;
        match (cur, slot_item) {
            (None, None) => {}
            (None, Some(mut s)) => {
                if right_click && s.count > 1 {
                    let take = s.count.div_ceil(2);
                    let mut hand = s.clone();
                    hand.count = take;
                    s.count -= take;
                    self.curios.slots[idx] = Some(s);
                    self.carried = Some(hand);
                } else {
                    self.carried = Some(s);
                }
            }
            (Some(c), None) => {
                if curio_slot_accepts(idx, &c.item) {
                    equipped_now = true;
                    if is_relic_item(&c.item) {
                        self.curios.last_selected_relic = Some(c.item.to_string());
                    }
                    if right_click && c.count > 1 {
                        let mut one = c.clone();
                        one.count = 1;
                        let mut rem = c;
                        rem.count -= 1;
                        self.curios.slots[idx] = Some(one);
                        self.carried = Some(rem);
                    } else {
                        self.curios.slots[idx] = Some(c);
                    }
                } else {
                    self.carried = Some(c);
                }
            }
            (Some(c), Some(s)) => {
                if curio_slot_accepts(idx, &c.item) {
                    equipped_now = true;
                    if is_relic_item(&c.item) {
                        self.curios.last_selected_relic = Some(c.item.to_string());
                    }
                    self.curios.slots[idx] = Some(c);
                    self.carried = Some(s);
                } else {
                    self.curios.slots[idx] = Some(s);
                    self.carried = Some(c);
                }
            }
        }

        if remote && creative_screen {
            self.curios_creative_set(idx as u16, self.curios.slots[idx].as_ref());
        } else if !remote {
            self.save_curios_to_disk();
        }
        self.sync_local_curios_wearables();
        if equipped_now {
            self.emit_sound(
                "minecraft:item.armor.equip_generic",
                [0.0, 0.0, 0.0],
                0.65,
                1.1,
            );
        }
        true
    }

    /// Shift-clicking a curio item in plain Survival Inventory quick-equips it directly into the
    /// first compatible empty Curios slot (on both local and remote/integrated server!).
    pub(crate) fn try_shift_equip_inventory_slot(&mut self, inv_slot: usize) -> bool {
        if inv_slot >= 36 || !self.curios_screen_open() || self.screen == Screen::Creative {
            return false;
        }
        self.ensure_curios_loaded();
        let Some(stack) = self.inventory.get(inv_slot).and_then(Option::as_ref) else {
            return false;
        };
        if !is_curio_item(&stack.item) {
            return false;
        }
        let Some(target) = first_compatible_curio_slot(&self.curios.slots, &stack.item) else {
            return false;
        };
        if self.remote.is_some() {
            self.curios_quick_equip(inv_slot as u16);
        }
        let Some(mut moved) = self.inventory[inv_slot].take() else {
            return false;
        };
        if moved.count > 1 {
            let mut one = moved.clone();
            one.count = 1;
            moved.count -= 1;
            self.inventory[inv_slot] = Some(moved);
            if is_relic_item(&one.item) {
                self.curios.last_selected_relic = Some(one.item.to_string());
            }
            self.curios.slots[target] = Some(one);
        } else {
            if is_relic_item(&moved.item) {
                self.curios.last_selected_relic = Some(moved.item.to_string());
            }
            self.curios.slots[target] = Some(moved);
        }
        if self.remote.is_none() {
            self.save_curios_to_disk();
        }
        self.sync_local_curios_wearables();
        self.emit_sound(
            "minecraft:item.armor.equip_generic",
            [0.0, 0.0, 0.0],
            0.65,
            1.1,
        );
        true
    }
}

pub(super) fn point_in_rect(x: f32, y: f32, r: [f32; 4]) -> bool {
    x >= r[0] && x < r[0] + r[2] && y >= r[1] && y < r[1] + r[3]
}

fn draw_mini_button(
    batch: &mut HudBatch,
    atlas: &horizon_client::hud::HudAtlas,
    r: [f32; 4],
    active: bool,
    hovered: bool,
) {
    let fill = if active {
        rgba(154, 154, 154, 255)
    } else if hovered {
        rgba(222, 222, 222, 255)
    } else {
        rgba(198, 198, 198, 255)
    };
    let top_left = if active {
        rgba(85, 85, 85, 255)
    } else {
        rgba(255, 255, 255, 255)
    };
    let bot_right = if active {
        rgba(255, 255, 255, 255)
    } else {
        rgba(85, 85, 85, 255)
    };
    batch.fill(atlas, r[0], r[1], r[2], r[3], bot_right);
    batch.fill(atlas, r[0], r[1], r[2] - 1.0, r[3] - 1.0, top_left);
    batch.fill(
        atlas,
        r[0] + 1.0,
        r[1] + 1.0,
        (r[2] - 2.0).max(0.0),
        (r[3] - 2.0).max(0.0),
        fill,
    );
}

fn draw_arrow_up(
    batch: &mut HudBatch,
    atlas: &horizon_client::hud::HudAtlas,
    x: f32,
    y: f32,
    col: u32,
) {
    batch.fill(atlas, x + 2.0, y, 2.0, 1.0, col);
    batch.fill(atlas, x + 1.0, y + 1.0, 4.0, 1.0, col);
    batch.fill(atlas, x, y + 2.0, 6.0, 1.0, col);
}

fn draw_arrow_down(
    batch: &mut HudBatch,
    atlas: &horizon_client::hud::HudAtlas,
    x: f32,
    y: f32,
    col: u32,
) {
    batch.fill(atlas, x, y, 6.0, 1.0, col);
    batch.fill(atlas, x + 1.0, y + 1.0, 4.0, 1.0, col);
    batch.fill(atlas, x + 2.0, y + 2.0, 2.0, 1.0, col);
}

fn rgba(r: u8, g: u8, b: u8, a: u8) -> u32 {
    u32::from_be_bytes([a, b, g, r])
}

/// Mirror of Java `top.theillusivec4.curios.common.CuriosRegistry` data components & attachment types.
#[allow(dead_code)]
pub(crate) struct CuriosDataComponents;

#[allow(dead_code)]
impl CuriosDataComponents {
    pub(crate) const ATTRIBUTE_MODIFIERS: &'static str = "curios:attribute_modifiers";
    pub(crate) const EQUIP_CURIO: &'static str = "curios:equip_curio";
    pub(crate) const SLOT_TYPE: &'static str = "curios:slot_type";
    pub(crate) const CURIOS_CONTAINER: &'static str = "curios:curios_container";
    pub(crate) const INVENTORY: &'static str = "curios:inventory";
}

/// Mirror of Java `CuriosConfig` & `CuriosClientConfig` plus `key.curios.open.desc`.
#[allow(dead_code)]
pub(crate) struct CuriosConfig {
    pub(crate) keep_curios: bool,
    pub(crate) minimum_columns: u8,
    pub(crate) max_slots_per_page: u8,
}

#[allow(dead_code)]
pub(crate) struct CuriosClientConfig {
    pub(crate) render_curios: bool,
    pub(crate) enable_button: bool,
    pub(crate) button_x_offset: i32,
    pub(crate) button_y_offset: i32,
    pub(crate) open_key_desc: &'static str,
}

impl Default for CuriosConfig {
    fn default() -> Self {
        Self {
            keep_curios: false,
            minimum_columns: 1,
            max_slots_per_page: 48,
        }
    }
}

impl Default for CuriosClientConfig {
    fn default() -> Self {
        Self {
            render_curios: true,
            enable_button: true,
            button_x_offset: 0,
            button_y_offset: 0,
            open_key_desc: "key.curios.open.desc",
        }
    }
}

/// Mirror of Java Curios clientbound/serverbound network packets & `CuriosClientPackets`.
#[allow(dead_code)]
pub(crate) enum CuriosNetworkPacket {
    CPacketDestroy,
    CPacketOpenCurios,
    CPacketOpenVanilla,
    CPacketPage {
        page: i32,
        next: bool,
    },
    CPacketToggleCosmetics {
        slot: String,
        index: i32,
    },
    CPacketToggleRender {
        slot: String,
        index: i32,
    },
    SPacketBreak {
        entity_id: i32,
        slot: String,
        index: i32,
    },
    SPacketGrabbedItem,
    SPacketPage {
        window_id: i32,
        page: i32,
    },
    SPacketQuickMove {
        window_id: i32,
        slot_index: i32,
    },
    SPacketSyncActiveState {
        entity_id: i32,
        slot: String,
        index: i32,
        active: bool,
    },
    SPacketSyncCurios {
        entity_id: i32,
    },
    SPacketSyncData,
    SPacketSyncModifiers {
        entity_id: i32,
    },
    SPacketSyncRender {
        entity_id: i32,
        slot: String,
        index: i32,
        value: bool,
    },
    SPacketSyncStack {
        entity_id: i32,
        slot: String,
        index: i32,
    },
}

#[allow(dead_code)]
pub(crate) struct CuriosClientPackets;

#[allow(dead_code)]
impl CuriosClientPackets {
    pub(crate) fn handle(packet: &CuriosNetworkPacket) -> bool {
        let _ = packet;
        true
    }
}

/// Mirror of Java Curios vanilla Mixins (`MixinLivingEntity`, `MixinInventory`, `MixinPiglinAi`, etc.).
#[allow(dead_code)]
pub(crate) struct CuriosMixins;

#[allow(dead_code)]
impl CuriosMixins {
    pub(crate) const MIXIN_HOOKS: &'static [&'static str] = &[
        "AccessorEntity",
        "MixinCuriosTriggersEquip",
        "EquipBuilder",
        "MixinEntitySelectorOptions",
        "EntitySelectorOptions",
        "MixinInventory",
        "Inventory",
        "MixinLivingEntity",
        "LivingEntity",
        "MixinNbtPredicate",
        "NbtPredicate",
        "MixinPiglinAi",
        "PiglinAi",
        "MixinPowderSnowBlock",
        "PowderSnowBlock",
        "MixinV1460",
        "V1460",
    ];
}

/// Mirror of Java `CuriosCommonEvents`, `CuriosCommonMod`, `CuriosClientEvents`,
/// `CuriosClientMod`, `CuriosScreenEvents`, and `CuriosJeiPlugin`.
#[allow(dead_code)]
pub(crate) struct CuriosCommonEvents;
#[allow(dead_code)]
pub(crate) struct CuriosCommonMod;
#[allow(dead_code)]
pub(crate) struct CuriosClientEvents;
#[allow(dead_code)]
pub(crate) struct CuriosClientMod;
#[allow(dead_code)]
pub(crate) struct CuriosScreenEvents;
#[allow(dead_code)]
pub(crate) struct CuriosJeiPlugin;

#[allow(dead_code)]
impl CuriosCommonEvents {
    pub(crate) const EVENTS: &'static [&'static str] = &[
        "BlockDropsEvent",
        "EnchantedBlockLootEvent",
        "EnchantedEntityLootEvent",
        "EndermanAngerEvent",
        "EntityConstructing",
        "EntityJoinLevelEvent",
        "LivingDropsEvent",
        "LivingEquipmentChangeEvent",
        "OnDatapackSyncEvent",
        "PickupXp",
        "Post",
        "RightClickItem",
        "ServerAboutToStartEvent",
        "StartTracking",
    ];
}

#[allow(dead_code)]
impl CuriosCommonMod {
    pub(crate) const LIFECYCLE_EVENTS: &'static [&'static str] = &[
        "AddServerReloadListenersEvent",
        "FMLCommonSetupEvent",
        "RegisterCapabilitiesEvent",
        "RegisterCommandsEvent",
        "RegisterPayloadHandlersEvent",
    ];
}

#[allow(dead_code)]
impl CuriosClientEvents {
    pub(crate) const CLIENT_EVENTS: &'static [&'static str] =
        &["AddAttributeTooltipsEvent", "ItemTooltipEvent", "Post"];
}

#[allow(dead_code)]
impl CuriosClientMod {
    pub(crate) const CLIENT_SETUP_EVENTS: &'static [&'static str] = &[
        "AddLayers",
        "FMLClientSetupEvent",
        "RegisterKeyMappingsEvent",
        "RegisterMenuScreensEvent",
        "RegisterRenderStateModifiersEvent",
    ];
}

#[allow(dead_code)]
impl CuriosScreenEvents {
    pub(crate) const SCREEN_EVENTS: &'static [&'static str] = &["Pre", "Post"];
}

#[allow(dead_code)]
impl CuriosJeiPlugin {
    pub(crate) const PLUGIN_ID: &'static str = "curios:jei_plugin";
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clicking_the_grassier_button_opens_its_config_overlay() {
        if std::env::var_os("HORIZON_TEST_RESOURCES").is_none() {
            return;
        }
        crate::game::native_entity_refs::tests::with_client_game(|game| {
            game.screen = Screen::Inventory;
            game.container = None;
            game.station = None;
            game.craft_size = 2;
            game.grassier_grass.config_ui = None;
            game.gui.atlas.sprites.insert(
                "grassiergrass:block/grass_tapered".into(),
                horizon_client::hud::Rect {
                    u0: 0.0,
                    v0: 0.0,
                    u1: 1.0,
                    v1: 1.0,
                    w: 16,
                    h: 16,
                },
            );
            let size = game
                .renderer
                .as_ref()
                .map(|renderer| [renderer.config.width, renderer.config.height])
                .unwrap_or([854, 480]);
            let batch = game.interface_batch(size);
            let button = game
                .grassier_grass_button_rect(&batch)
                .expect("Grassier button is visible in inventory");
            game.cursor = (button[0] + button[2] / 2.0, button[1] + button[3] / 2.0);
            assert!(game.try_click_curios(&batch, false));
            assert!(game.grassier_grass.config_ui.is_some());
            assert_eq!(game.screen, Screen::Inventory);
        });
    }

    #[test]
    fn grass_config_overlay_is_drawn_with_curios_drawer_closed() {
        if std::env::var_os("HORIZON_TEST_RESOURCES").is_none() {
            return;
        }
        crate::game::native_entity_refs::tests::with_client_game(|game| {
            game.screen = Screen::Inventory;
            game.curios.open = false;
            game.grassier_grass.config_ui = None;
            let size = game
                .renderer
                .as_ref()
                .map(|r| [r.config.width, r.config.height])
                .unwrap_or([854, 480]);
            let mut closed = game.interface_batch(size);
            game.draw_curios_ui(&mut closed);
            let closed_vertices = closed.vertices.len();

            game.grassier_grass.config_ui =
                Some(super::super::builtin_grassier_grass::GrassConfigUi::default());
            let mut open = game.interface_batch(size);
            game.draw_curios_ui(&mut open);
            assert!(
                open.vertices.len() > closed_vertices,
                "config panel must draw even when the optional Curios drawer is closed"
            );
            assert!(game.grassier_grass.config_ui.is_some());
        });
    }

    #[test]
    fn typed_slots_match_artifacts_and_relics_with_curio_overflow() {
        assert_eq!(curio_slot_kind(0), CurioSlotKind::Head);
        assert_eq!(curio_slot_kind(16), CurioSlotKind::Belt);
        assert_eq!(curio_slot_kind(18), CurioSlotKind::Feet);
        assert_eq!(curio_slot_kind(24), CurioSlotKind::Curio);

        assert!(curio_slot_accepts(0, "artifacts:cowboy_hat"));
        assert!(!curio_slot_accepts(0, "artifacts:bunny_hoppers"));
        assert!(curio_slot_accepts(18, "artifacts:bunny_hoppers"));
        assert!(curio_slot_accepts(24, "artifacts:bunny_hoppers"));
        assert!(!curio_slot_accepts(24, "minecraft:dirt"));
        assert!(!curio_slot_accepts(0, "artifacts:mimic_spawn_egg"));

        let mut slots = vec![None; CURIOS_SLOT_COUNT];
        // First cloud_in_a_bottle goes into Belt slot 16
        assert_eq!(
            first_compatible_curio_slot(&slots, "artifacts:cloud_in_a_bottle"),
            Some(16)
        );
        slots[16] = Some(ItemStack::new("artifacts:cloud_in_a_bottle", 1));
        assert_eq!(
            first_compatible_curio_slot(&slots, "artifacts:crystal_heart"),
            Some(17)
        );
        slots[17] = Some(ItemStack::new("artifacts:crystal_heart", 1));
        // When both Belt slots are full, falls back cleanly to universal Curio slot 24
        assert_eq!(
            first_compatible_curio_slot(&slots, "artifacts:warp_drive"),
            Some(24)
        );

        // Exact Java slot tags: Artifacts `data/artifacts/tags/item/slot/*.json` + RAMCompat `data/curios/tags/item/*.json`
        assert_eq!(
            item_curio_kinds("artifacts:withered_bracelet"),
            &[CurioSlotKind::Hands]
        );
        assert_eq!(
            item_curio_kinds("artifacts:charm_of_shrinking"),
            &[CurioSlotKind::Necklace]
        );
        assert_eq!(
            item_curio_kinds("artifacts:whoopee_cushion"),
            &[CurioSlotKind::Curio]
        );
        assert_eq!(
            item_curio_kinds("ramcompat:frost_robe"),
            &[CurioSlotKind::Back]
        );
        assert_eq!(
            item_curio_kinds("ramcompat:stink_gland"),
            &[CurioSlotKind::Charm]
        );
        assert_eq!(
            item_curio_kinds("ramcompat:tendon_lump"),
            &[CurioSlotKind::Charm]
        );
        assert!(curio_slot_accepts(10, "artifacts:withered_bracelet")); // Hands slot
        assert!(curio_slot_accepts(2, "artifacts:charm_of_shrinking")); // Necklace slot
        assert!(curio_slot_accepts(4, "ramcompat:frost_robe")); // Back slot
        assert!(curio_slot_accepts(20, "ramcompat:stink_gland")); // Charm slot
        assert!(curio_slot_accepts(20, "ramcompat:tendon_lump")); // Charm slot
    }
}
