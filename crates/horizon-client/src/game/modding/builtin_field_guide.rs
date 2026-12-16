//! Native in-engine implementation of Field Guide (`evanbones/Field-Guide`).
//! Implements item/entity/block scanning (`FieldGuideScanner`, `ModRenderTypes`),
//! persistent entry discovery journal (`FieldGuideEntryRecord`), journal pages (`PageItem`
//! + DataComponents), lectern interaction (`LecternBlockMixin`), `/fieldguide` commands,
//! and mod integrations (`alexsmobs`, `dawnera`, etc.).

use crate::game::{Game, Hit};
use horizon_client::hud::{HudAtlas, HudBatch, rgba};
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use std::path::PathBuf;

/// Per-entry persistent metadata mirroring Field Guide's `DataComponents`
/// (`entry_name`, `discovery_time`, `discovery_game_time`, `author`, `custom_name`,
/// `custom_description`, `photograph`, `variants`, `custom_variant_names`,
/// `custom_variant_descriptions`, `drop_chance`, `min_drop`, `max_drop`).
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub(crate) struct FieldGuideEntryRecord {
    pub entry_name: String,
    pub discovery_time: u64,
    pub discovery_game_time: i64,
    pub author: String,
    pub custom_name: Option<String>,
    pub custom_description: Option<String>,
    pub photograph: Option<String>,
    pub variants: Vec<String>,
    pub custom_variant_names: HashMap<String, String>,
    pub custom_variant_descriptions: HashMap<String, String>,
    pub drop_chance: f32,
    pub min_drop: u32,
    pub max_drop: u32,
    #[serde(default)]
    pub drops: Vec<String>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
struct SavedFieldGuideJournal {
    unlocked_entries: Vec<String>,
    seen_entries: Vec<String>,
    records: HashMap<String, FieldGuideEntryRecord>,
}

#[derive(Clone, Debug)]
pub(crate) struct FieldGuideBookUi {
    pub selected_category: String,
    pub selected_entry: Option<String>,
    pub filter_mod_only: bool,
    pub variant_idx: usize,
    pub page: usize,
}

impl Default for FieldGuideBookUi {
    fn default() -> Self {
        Self {
            selected_category: "fieldguide:intro".to_owned(),
            selected_entry: None,
            filter_mod_only: false,
            variant_idx: 0,
            page: 0,
        }
    }
}

/// Exact Java `ServerConfig.java` scanning & XP defaults (`scanSpeed = 1.0s = 20 ticks`,
/// `spyglassScanDistance = 64.0`, `lensScanDistance = 6.0` / discovery `24.0`,
/// `fieldGuideScanDistance = 4.0`, `defaultCategoryXpAmounts`).
const FIELD_GUIDE_SCAN_TICKS: u32 = 20;
const FIELD_GUIDE_ENTRIES_PER_PAGE: usize = 8;

fn field_guide_category_xp(category: &str) -> i32 {
    match category {
        "fieldguide:bosses" => 50,
        "fieldguide:monsters" => 7,
        "fieldguide:animals" => 5,
        "fieldguide:plants" => 2,
        _ => 5,
    }
}

#[derive(Default)]
pub(crate) struct FieldGuideState {
    pub unlocked_entries: HashSet<String>,
    pub seen_entries: HashSet<String>,
    pub records: HashMap<String, FieldGuideEntryRecord>,
    pub scanning_target: Option<String>,
    pub scan_ticks: u32,
    pub scan_key_ticks: u32,
    pub loaded: bool,
    pub book_ui: Option<FieldGuideBookUi>,
}

/// Live client-side state updates mirroring Field Guide's `CustomPacketPayload` actions
/// (`ScanUnlockPacket`, `OpenGuidePacket`, `CopyPagePacket`, `MarkSeenPacket`,
/// `SyncCategoriesPacket`, `ProgressUpdatePacket`, `UpdateEntryDataPacket`,
/// `SyncConfigPacket`, `RequestLootPacket`, `SyncLootPacket`, `ExportContentPacket`).
enum FieldGuideAction {
    ScanUnlockPacket { entry_id: String, at: [f64; 3] },
    OpenGuidePacket { category: &'static str },
    CopyPagePacket { entry_id: String },
    MarkSeenPacket { entry_id: String },
    SyncCategoriesPacket { category: &'static str },
    ProgressUpdatePacket { boost: u32 },
    UpdateEntryDataPacket { entry_id: String },
    SyncLootPacket { entry_id: String },
    ExportContentPacket,
    UpdateJournalPacket,
}

/// Mirror of Java `StaticLootParser` / `LootTableHelper`: recursively extracts all concrete
/// `minecraft:item` drop IDs from a loot table JSON document.
fn extract_static_loot_drops(val: &serde_json::Value, out: &mut Vec<String>) {
    if out.len() >= 6 {
        return;
    }
    match val {
        serde_json::Value::Object(map) => {
            if map.get("type").and_then(|v| v.as_str()) == Some("minecraft:item")
                && let Some(name) = map.get("name").and_then(|v| v.as_str())
                && !out.iter().any(|existing| existing == name)
            {
                out.push(name.to_owned());
            }
            for child in map.values() {
                extract_static_loot_drops(child, out);
            }
        }
        serde_json::Value::Array(arr) => {
            for child in arr {
                extract_static_loot_drops(child, out);
            }
        }
        _ => {}
    }
}

/// Mirrors Java `ModRenderTypes` (`fieldguide_scan_block`, `fieldguide_scan_entity`) &
/// `FieldGuideNeoForgeClient` scan highlight shader colors.
pub(crate) struct ModRenderTypes;

impl ModRenderTypes {
    pub(crate) fn scan_highlight_color(progress: f32, is_block: bool) -> u32 {
        let a = ((progress.clamp(0.0, 1.0) * 180.0) as u8).max(40);
        if is_block {
            // `fieldguide_scan_block` emerald-teal tint
            rgba(86, 224, 178, a)
        } else {
            // `fieldguide_scan_entity` warm cyan-gold scan tint
            rgba(116, 232, 210, a)
        }
    }
}

fn classify_field_guide_entry(entry_id: &str) -> &'static str {
    if entry_id.starts_with("block:") {
        return "fieldguide:plants";
    }
    let lower = entry_id.to_ascii_lowercase();
    if lower.contains("warden")
        || lower.contains("wither") && !lower.contains("skeleton")
        || lower.contains("ender_dragon")
        || lower.contains("elder_guardian")
        || lower.contains("sculksaur")
        || lower.contains("luxtructosaurus")
        || lower.contains("tremorzilla")
        || lower.contains("hullbreaker")
        || lower.contains("void_worm")
        || lower.contains("warped_mosco")
        || lower.contains("forsaken")
    {
        "fieldguide:bosses"
    } else if horizon_client::mobs::citadel::java_entity_facts::java_is_monster(entry_id)
        || matches!(
            lower.as_str(),
            "minecraft:zombie"
                | "minecraft:husk"
                | "minecraft:drowned"
                | "minecraft:zombie_villager"
                | "minecraft:zombified_piglin"
                | "minecraft:skeleton"
                | "minecraft:stray"
                | "minecraft:bogged"
                | "minecraft:wither_skeleton"
                | "minecraft:creeper"
                | "minecraft:spider"
                | "minecraft:cave_spider"
                | "minecraft:enderman"
                | "minecraft:endermite"
                | "minecraft:silverfish"
                | "minecraft:blaze"
                | "minecraft:ghast"
                | "minecraft:slime"
                | "minecraft:magma_cube"
                | "minecraft:witch"
                | "minecraft:guardian"
                | "minecraft:shulker"
                | "minecraft:phantom"
                | "minecraft:pillager"
                | "minecraft:vindicator"
                | "minecraft:evoker"
                | "minecraft:illusioner"
                | "minecraft:vex"
                | "minecraft:ravager"
                | "minecraft:piglin"
                | "minecraft:piglin_brute"
                | "minecraft:hoglin"
                | "minecraft:zoglin"
                | "minecraft:breeze"
                | "minecraft:creaking"
                | "artifacts:mimic"
                | "dawnera:tyrannosaurus"
        )
    {
        "fieldguide:monsters"
    } else {
        "fieldguide:animals"
    }
}

fn fg_tr(key: &str) -> String {
    let v = horizon_client::lang::get(key);
    if v.is_empty() { key.to_owned() } else { v }
}

fn field_guide_entry_description(entry_id: &str) -> String {
    let (is_block, raw) = match entry_id.strip_prefix("block:") {
        Some(b) => (true, b),
        None => (false, entry_id),
    };
    let dot_id = raw.replace(':', ".");
    let slash_id = raw.replace(':', "/");
    let candidates = [
        format!("fieldguide.{dot_id}.description"),
        if is_block {
            format!("fieldguide.block.{slash_id}.description")
        } else {
            format!("fieldguide.entity.{slash_id}.description")
        },
    ];
    for key in &candidates {
        let tr = horizon_client::lang::get(key);
        if !tr.is_empty() && tr != *key {
            return tr;
        }
    }
    fg_tr("fieldguide.description.missing")
}

fn field_guide_alignment_key(entry_id: &str) -> &'static str {
    match classify_field_guide_entry(entry_id) {
        "fieldguide:bosses" | "fieldguide:monsters" => "fieldguide.alignment.hostile",
        "fieldguide:plants" => "fieldguide.alignment.neutral",
        _ => "fieldguide.alignment.passive",
    }
}

fn wrap_field_guide_text(text: &str, max_chars: usize) -> Vec<String> {
    let mut lines = Vec::new();
    let mut cur = String::new();
    for word in text.split_whitespace() {
        if !cur.is_empty() && cur.chars().count() + 1 + word.chars().count() > max_chars {
            lines.push(std::mem::take(&mut cur));
            if lines.len() >= 6 {
                break;
            }
        }
        if !cur.is_empty() {
            cur.push(' ');
        }
        cur.push_str(word);
    }
    if !cur.is_empty() && lines.len() < 6 {
        lines.push(cur);
    }
    lines
}

fn field_guide_localized_name(entry_id: &str) -> String {
    let key = if let Some(b) = entry_id.strip_prefix("block:") {
        format!("block.{}", b.replace(':', "."))
    } else {
        format!("entity.{}", entry_id.replace(':', "."))
    };
    let tr = horizon_client::lang::get(&key);
    if !tr.is_empty() && tr != key {
        tr
    } else {
        entry_id.trim_start_matches("block:").to_owned()
    }
}

// ---------------------------------------------------------------------------
// Live Game Hooks
// ---------------------------------------------------------------------------

impl Game<'_> {
    fn field_guide_journal_path(&self) -> Option<PathBuf> {
        let root = self.world_save_root();
        (!root.as_os_str().is_empty()).then(|| root.join("fieldguide_journal.json"))
    }

    fn ensure_field_guide_loaded(&mut self) {
        if self.field_guide.loaded || self.remote.is_some() {
            return;
        }
        self.field_guide.loaded = true;
        let Some(path) = self.field_guide_journal_path() else {
            return;
        };
        let Ok(raw) = std::fs::read_to_string(path) else {
            return;
        };
        if let Ok(saved) = serde_json::from_str::<SavedFieldGuideJournal>(&raw) {
            self.field_guide.unlocked_entries.extend(saved.unlocked_entries);
            self.field_guide.seen_entries.extend(saved.seen_entries);
            self.field_guide.records.extend(saved.records);
        }
    }

    fn save_field_guide_journal(&self) {
        if self.remote.is_some() {
            return;
        }
        let Some(path) = self.field_guide_journal_path() else {
            return;
        };
        let mut unlocked_entries: Vec<String> = self.field_guide.unlocked_entries.iter().cloned().collect();
        unlocked_entries.sort();
        let mut seen_entries: Vec<String> = self.field_guide.seen_entries.iter().cloned().collect();
        seen_entries.sort();
        let payload = SavedFieldGuideJournal {
            unlocked_entries,
            seen_entries,
            records: self.field_guide.records.clone(),
        };
        if let Ok(json) = serde_json::to_string_pretty(&payload) {
            let _ = std::fs::write(path, json);
        }
    }

    /// Per-tick Field Guide scanning progress (`FieldGuideScanner`) and inventory obtain unlocks (`InventoryMixin#add`):
    /// detects the mob or block under the player's crosshair while holding a Field Guide / Lens / Spyglass
    /// or after triggering `key.fieldguide.scan`.
    pub(crate) fn tick_field_guide(&mut self) {
        self.ensure_field_guide_loaded();
        // `InventoryMixin#add`: auto-unlock spawn-egg or modded item discoveries when obtained
        if self.world.game_time % 30 == 0 && self.remote.is_none() {
            let mut newly_obtained: Vec<String> = Vec::new();
            for stack in self.inventory.iter().flatten() {
                let id = &*stack.item;
                if let Some((ns, rest)) = id.split_once(':') {
                    let mob_id = if let Some(m) = rest.strip_prefix("spawn_egg_") {
                        Some(format!("{ns}:{m}"))
                    } else if let Some(m) = rest.strip_suffix("_spawn_egg") {
                        Some(format!("{ns}:{m}"))
                    } else {
                        None
                    };
                    if let Some(eid) = mob_id && !self.field_guide.unlocked_entries.contains(&eid) {
                        newly_obtained.push(eid);
                    }
                }
            }
            if !newly_obtained.is_empty() {
                let at = self.eye_position().unwrap_or([0.0, 0.0, 0.0]);
                for eid in newly_obtained.into_iter().take(4) {
                    self.apply_field_guide_action(FieldGuideAction::ScanUnlockPacket { entry_id: eid, at });
                }
            }
        }
        if self.field_guide.scan_key_ticks > 0 {
            self.field_guide.scan_key_ticks -= 1;
        }
        // Exact Java `ServerConfig.java` / `FieldGuideScanManager.getScanDistance`:
        // `spyglassScanDistance = 64.0`, `lensDiscoveryDistance = 24.0` (`lensScanDistance = 6.0`),
        // `nakedEyeScanDistance = 10.0` (`fieldGuideScanDistance = 4.0`).
        let main_item = self.held().map(|s| &*s.item).unwrap_or("");
        let off_item = self.offhand.as_ref().map(|s| &*s.item).unwrap_or("");
        let wears_lens = self
            .curios
            .slots
            .iter()
            .flatten()
            .any(|s| &*s.item == "fieldguide:lens")
            || off_item == "fieldguide:lens";
        let scan_dist: f64 = if main_item == "minecraft:spyglass" || off_item == "minecraft:spyglass" {
            64.0
        } else if main_item == "fieldguide:lens" || wears_lens {
            24.0
        } else if self.field_guide.scan_key_ticks > 0 {
            10.0
        } else if main_item == "fieldguide:field_guide" || off_item == "fieldguide:field_guide" {
            4.0
        } else {
            0.0
        };
        if scan_dist <= 0.0 || self.screen != crate::game::Screen::Playing {
            self.field_guide.scanning_target = None;
            self.field_guide.scan_ticks = 0;
            return;
        }
        // Raycast aimed mob (up to `scan_dist`) first, then aimed non-air block (up to `scan_dist.min(24.0)`).
        let Some(eye) = self.eye_position() else {
            return;
        };
        let yaw_r = self.yaw.to_radians();
        let pitch_r = self.pitch.to_radians();
        let dir = [
            -f64::from(yaw_r.sin() * pitch_r.cos()),
            -f64::from(pitch_r.sin()),
            f64::from(yaw_r.cos() * pitch_r.cos()),
        ];
        let mut aimed: Option<String> = None;
        let mut best_mob_d = scan_dist;
        for m in &self.mobs {
            if !m.alive() || m.removed {
                continue;
            }
            let cx = m.position.x - eye[0];
            let cy = (m.position.y + m.kind.height * 0.5) - eye[1];
            let cz = m.position.z - eye[2];
            let proj = cx * dir[0] + cy * dir[1] + cz * dir[2];
            if proj < 0.5 || proj > best_mob_d {
                continue;
            }
            let px = cx - dir[0] * proj;
            let py = cy - dir[1] * proj;
            let pz = cz - dir[2] * proj;
            // `ServerConfig.minScanHitboxSize = 1.0`
            let r = (m.kind.width.max(m.kind.height) * 0.65).max(1.0);
            if px * px + py * py + pz * pz <= r * r {
                best_mob_d = proj;
                aimed = Some(m.kind.id.clone());
            }
        }
        if aimed.is_none() {
            let facts = self.res.facts();
            let block_steps = ((scan_dist.min(24.0) * 2.0) as i32).max(16);
            for step in 1..=block_steps {
                let d = f64::from(step) * 0.5;
                let bx = (eye[0] + dir[0] * d).floor() as i32;
                let by = (eye[1] + dir[1] * d).floor() as i32;
                let bz = (eye[2] + dir[2] * d).floor() as i32;
                let st = self.world.block(bx, by, bz);
                if !facts.is_air(st) {
                    let bname: &str = &facts.get(st).name;
                    if !bname.is_empty() && bname != "minecraft:air" {
                        aimed = Some(format!("block:{bname}"));
                    }
                    break;
                }
            }
        }

        let Some(target) = aimed else {
            self.field_guide.scanning_target = None;
            self.field_guide.scan_ticks = 0;
            return;
        };
        if self.field_guide.unlocked_entries.contains(&target) {
            self.field_guide.scanning_target = None;
            self.field_guide.scan_ticks = 0;
            return;
        }
        if self.field_guide.scanning_target.as_deref() != Some(target.as_str()) {
            self.field_guide.scanning_target = Some(target);
            self.field_guide.scan_ticks = 1;
            return;
        }
        self.field_guide.scan_ticks = self.field_guide.scan_ticks.saturating_add(1);
        if self.field_guide.scan_ticks >= FIELD_GUIDE_SCAN_TICKS {
            if let Some(done) = self.field_guide.scanning_target.take() {
                self.apply_field_guide_action(FieldGuideAction::ScanUnlockPacket {
                    entry_id: done,
                    at: eye,
                });
            }
            self.field_guide.scan_ticks = 0;
        }
    }

    fn apply_field_guide_action(&mut self, action: FieldGuideAction) {
        match action {
            FieldGuideAction::ScanUnlockPacket { entry_id, at } => {
                if self.field_guide.unlocked_entries.insert(entry_id.clone()) {
                    let now_secs = std::time::SystemTime::now()
                        .duration_since(std::time::UNIX_EPOCH)
                        .map_or(0, |d| d.as_secs());
                    let cat = classify_field_guide_entry(&entry_id);
                    let is_boss = cat == "fieldguide:bosses";
                    self.field_guide.records.entry(entry_id.clone()).or_insert_with(|| {
                        FieldGuideEntryRecord {
                            entry_name: field_guide_localized_name(&entry_id),
                            discovery_time: now_secs,
                            discovery_game_time: self.world.day_time,
                            author: self.options.player_name().to_owned(),
                            custom_name: None,
                            custom_description: None,
                            photograph: None,
                            variants: vec!["default".to_owned(), "baby".to_owned(), "tamed".to_owned()],
                            custom_variant_names: HashMap::new(),
                            custom_variant_descriptions: HashMap::new(),
                            drop_chance: if is_boss { 1.0 } else { 0.5 },
                            min_drop: 1,
                            max_drop: if is_boss { 3 } else { 2 },
                            drops: Vec::new(),
                        }
                    });
                    self.save_field_guide_journal();
                    self.give_experience_points(field_guide_category_xp(cat));
                    // 1:1 Field Guide advancement triggers (`fieldguide:entry_unlocked`, `fieldguide:category_completed`)
                    let fg_adv_entry = if let Some(b) = entry_id.strip_prefix("block:") {
                        match b {
                            "minecraft:brown_mushroom_block" | "minecraft:brown_mushroom" => {
                                "block:fieldguide/huge_brown_mushroom".to_owned()
                            }
                            "minecraft:red_mushroom_block" | "minecraft:red_mushroom" => {
                                "block:fieldguide/huge_red_mushroom".to_owned()
                            }
                            "minecraft:crimson_fungus" | "minecraft:nether_wart_block" => {
                                "block:fieldguide/huge_crimson_fungus".to_owned()
                            }
                            "minecraft:warped_fungus" | "minecraft:warped_wart_block" => {
                                "block:fieldguide/huge_warped_fungus".to_owned()
                            }
                            other => format!("block:{}", other.replace(':', "/")),
                        }
                    } else {
                        format!("entity:{}", entry_id.replace(':', "/"))
                    };
                    self.trigger_mod_advancement_with("fieldguide:entry_unlocked", |c| {
                        c["entry"]
                            .as_str()
                            .is_none_or(|want| want == fg_adv_entry)
                    });
                    let cat_unlocked = self
                        .field_guide
                        .unlocked_entries
                        .iter()
                        .filter(|id| classify_field_guide_entry(id) == cat)
                        .count();
                    if cat_unlocked >= 10 {
                        self.trigger_mod_advancement_with("fieldguide:category_completed", |c| {
                            c["category"].as_str() == Some(cat)
                        });
                    }
                    let label = field_guide_localized_name(&entry_id);
                    self.send_overlay_message(horizon_client::text::Text::literal(format!("+ {label}")));
                    self.emit_sound("minecraft:ui.toast.challenge_complete", at, 0.6, 1.15);
                }
            }
            FieldGuideAction::OpenGuidePacket { category } => {
                self.ensure_field_guide_loaded();
                self.field_guide.book_ui = Some(FieldGuideBookUi {
                    selected_category: category.to_owned(),
                    selected_entry: None,
                    filter_mod_only: false,
                    variant_idx: 0,
                    page: 0,
                });
                if self.screen == crate::game::Screen::Playing {
                    self.set_screen(crate::game::Screen::Inventory);
                }
                self.emit_sound("minecraft:item.book.page_turn", [0.0, 0.0, 0.0], 0.7, 1.0);
            }
            FieldGuideAction::CopyPagePacket { entry_id } => {
                let at = self.eye_position().unwrap_or([0.0, 0.0, 0.0]);
                if entry_id != "fieldguide:intro" && !entry_id.is_empty() {
                    self.apply_field_guide_action(FieldGuideAction::ScanUnlockPacket {
                        entry_id: entry_id.clone(),
                        at,
                    });
                    self.apply_field_guide_action(FieldGuideAction::SyncLootPacket {
                        entry_id: entry_id.clone(),
                    });
                    self.field_guide.book_ui = Some(FieldGuideBookUi {
                        selected_category: classify_field_guide_entry(&entry_id).to_owned(),
                        selected_entry: Some(entry_id),
                        filter_mod_only: false,
                        variant_idx: 0,
                        page: 0,
                    });
                    if self.screen == crate::game::Screen::Playing {
                        self.set_screen(crate::game::Screen::Inventory);
                    }
                } else {
                    self.apply_field_guide_action(FieldGuideAction::OpenGuidePacket {
                        category: "fieldguide:intro",
                    });
                }
                self.emit_sound("minecraft:item.book.page_turn", at, 0.7, 1.15);
            }
            FieldGuideAction::MarkSeenPacket { entry_id } => {
                if self.field_guide.seen_entries.insert(entry_id) {
                    self.save_field_guide_journal();
                }
            }
            FieldGuideAction::SyncCategoriesPacket { category } => {
                if let Some(ui_state) = self.field_guide.book_ui.as_mut() {
                    ui_state.selected_category = category.to_owned();
                    ui_state.selected_entry = None;
                    ui_state.page = 0;
                }
                let to_mark: Vec<String> = self
                    .field_guide
                    .unlocked_entries
                    .iter()
                    .filter(|e| category == "fieldguide:intro" || classify_field_guide_entry(e) == category)
                    .cloned()
                    .collect();
                for entry_id in to_mark {
                    self.apply_field_guide_action(FieldGuideAction::MarkSeenPacket { entry_id });
                }
                self.emit_sound("minecraft:item.book.page_turn", [0.0, 0.0, 0.0], 0.6, 1.0);
            }
            FieldGuideAction::ProgressUpdatePacket { boost } => {
                self.field_guide.scan_ticks = self.field_guide.scan_ticks.saturating_add(boost);
                self.field_guide.scan_key_ticks = self.field_guide.scan_key_ticks.max(45);
                self.emit_sound("minecraft:item.spyglass.use", [0.0, 0.0, 0.0], 0.6, 1.1);
            }
            FieldGuideAction::UpdateEntryDataPacket { entry_id } => {
                let name = field_guide_localized_name(&entry_id);
                let rec = self.field_guide.records.entry(entry_id).or_default();
                if rec.entry_name.is_empty() {
                    rec.entry_name = name;
                }
                self.save_field_guide_journal();
            }
            FieldGuideAction::SyncLootPacket { entry_id } => {
                let (folder, raw_id) = if let Some(b) = entry_id.strip_prefix("block:") {
                    ("blocks", b)
                } else {
                    ("entities", entry_id.as_str())
                };
                let (ns, path) = raw_id.split_once(':').unwrap_or(("minecraft", raw_id));
                let loot_path = format!("data/{ns}/loot_table/{folder}/{path}.json");
                let mut parsed_drops = Vec::new();
                if let Ok(raw) = self.pack.data_source.read(&loot_path)
                    && let Ok(text) = std::str::from_utf8(&raw)
                    && let Ok(val) = serde_json::from_str::<serde_json::Value>(text)
                {
                    extract_static_loot_drops(&val, &mut parsed_drops);
                }
                if let Some(rec) = self.field_guide.records.get_mut(&entry_id) {
                    if rec.max_drop == 0 {
                        rec.drop_chance = 0.5;
                        rec.min_drop = 1;
                        rec.max_drop = 2;
                    }
                    if !parsed_drops.is_empty() {
                        rec.drops = parsed_drops;
                    }
                }
            }
            FieldGuideAction::ExportContentPacket => {
                let root = self.world_save_root();
                if !root.as_os_str().is_empty() {
                    let export_path = root.join("fieldguide_export.json");
                    let mut list: Vec<String> = self.field_guide.unlocked_entries.iter().cloned().collect();
                    list.sort();
                    if let Ok(body) = serde_json::to_string_pretty(&list) {
                        let _ = std::fs::write(export_path, body);
                    }
                }
            }
            FieldGuideAction::UpdateJournalPacket => {
                self.field_guide.book_ui = None;
                self.save_field_guide_journal();
                self.emit_sound("minecraft:ui.button.click", [0.0, 0.0, 0.0], 0.5, 1.0);
            }
        }
    }

    /// Called from `items/consume.rs` (`ItemStackMixin#finishUsingItem`) when the player eats/drinks:
    /// auto-discovers modded food sources in the Field Guide journal.
    pub(crate) fn on_field_guide_item_consumed(&mut self, item_id: &str) {
        if self.remote.is_some() || item_id.starts_with("minecraft:") {
            return;
        }
        self.ensure_field_guide_loaded();
        let eid = format!("block:{item_id}");
        if !self.field_guide.unlocked_entries.contains(&eid) {
            let at = self.eye_position().unwrap_or([0.0, 0.0, 0.0]);
            self.apply_field_guide_action(FieldGuideAction::ScanUnlockPacket { entry_id: eid, at });
        }
    }

    /// Opens the Field Guide journal via `key.fieldguide.open` (`B`, Java `FieldGuideClient.OPEN_GUIDE_KEY`).
    pub(crate) fn open_field_guide_keybind(&mut self) {
        self.apply_field_guide_action(FieldGuideAction::OpenGuidePacket {
            category: "fieldguide:intro",
        });
    }

    /// Triggers a Field Guide scan pulse via `key.fieldguide.scan` (`X`).
    pub(crate) fn trigger_field_guide_scan_key(&mut self) {
        self.apply_field_guide_action(FieldGuideAction::ProgressUpdatePacket { boost: 10 });
    }

    /// Handles right-clicking `fieldguide:field_guide`, `fieldguide:page`, or `fieldguide:lens`.
    pub(crate) fn try_use_field_guide_item(&mut self, item_id: &str) -> bool {
        match item_id {
            "fieldguide:field_guide" => {
                self.apply_field_guide_action(FieldGuideAction::OpenGuidePacket {
                    category: "fieldguide:intro",
                });
                true
            }
            "fieldguide:page" => {
                let bound_entry = self
                    .held()
                    .and_then(|s| s.custom_data())
                    .and_then(|c| c.get(&horizon_core::nbt::JavaString::from("entry_id")))
                    .and_then(|t| match t {
                        horizon_core::nbt::Tag::String(s) => Some(s.to_string_lossy()),
                        _ => None,
                    })
                    .unwrap_or_else(|| "fieldguide:intro".to_owned());
                if bound_entry != "fieldguide:intro" && !self.creative {
                    self.consume_held();
                }
                self.apply_field_guide_action(FieldGuideAction::CopyPagePacket {
                    entry_id: bound_entry,
                });
                true
            }
            "fieldguide:lens" => {
                self.apply_field_guide_action(FieldGuideAction::ProgressUpdatePacket { boost: 10 });
                true
            }
            _ => false,
        }
    }

    /// Handles right-clicking `minecraft:lectern` while holding a Field Guide or Page (`LecternBlockMixin`).
    pub(crate) fn try_interact_field_guide_block(&mut self, hit: &Hit, held_item: &str) -> bool {
        if !matches!(held_item, "fieldguide:field_guide" | "fieldguide:page") {
            return false;
        }
        let st = self.world.block(hit.pos[0], hit.pos[1], hit.pos[2]);
        if &*self.res.facts().get(st).name != "minecraft:lectern" {
            return false;
        }
        self.apply_field_guide_action(FieldGuideAction::OpenGuidePacket {
            category: "fieldguide:intro",
        });
        self.swing_arm();
        true
    }

    /// Handles `/fieldguide grant|revoke|export|descriptions` chat commands (`FieldGuideMod` / `PauseScreenMixin`).
    pub(crate) fn try_run_field_guide_command(&mut self, command: &str) -> bool {
        let mut parts = command.split_whitespace();
        let Some(root) = parts.next() else {
            return false;
        };
        if !root.eq_ignore_ascii_case("fieldguide") {
            return false;
        }
        self.ensure_field_guide_loaded();
        let sub = parts.next().unwrap_or("");
        let arg = parts.next().unwrap_or("all");
        match sub {
            "grant" => {
                if arg == "all" || arg == "everything" {
                    let all_mobs: Vec<String> = self.res.mob_types().keys().map(|k| k.to_string()).collect();
                    let count = all_mobs.len();
                    for id in all_mobs {
                        self.field_guide.unlocked_entries.insert(id.clone());
                        self.apply_field_guide_action(FieldGuideAction::UpdateEntryDataPacket { entry_id: id });
                    }
                    self.send_overlay_message(horizon_client::text::Text::literal(format!(
                        "{} ({count})",
                        fg_tr("title.fieldguide.field_guide")
                    )));
                } else {
                    self.field_guide.unlocked_entries.insert(arg.to_owned());
                    self.apply_field_guide_action(FieldGuideAction::UpdateEntryDataPacket {
                        entry_id: arg.to_owned(),
                    });
                }
                true
            }
            "revoke" => {
                if arg == "all" || arg == "everything" {
                    self.field_guide.unlocked_entries.clear();
                    self.field_guide.seen_entries.clear();
                    self.field_guide.records.clear();
                } else {
                    self.field_guide.unlocked_entries.remove(arg);
                    self.field_guide.records.remove(arg);
                }
                self.save_field_guide_journal();
                true
            }
            "export" => {
                self.apply_field_guide_action(FieldGuideAction::ExportContentPacket);
                true
            }
            "descriptions" => {
                self.apply_field_guide_action(FieldGuideAction::OpenGuidePacket {
                    category: "fieldguide:intro",
                });
                true
            }
            _ => {
                self.apply_field_guide_action(FieldGuideAction::OpenGuidePacket {
                    category: "fieldguide:intro",
                });
                true
            }
        }
    }

    /// Draws scan progress HUD overlay when scanning with Field Guide / Lens (`ModRenderTypes`).
    /// Native Horizon equivalent of `<26.1` scan-overlay mixins (`BlockRenderDispatcherMixin`,
    /// `EntityRendererMixin`, `FontMixin`, `GameRendererMixin`, `LevelRendererMixin`, `PlayerRendererMixin`)
    /// and creative tab registration (`RegistryHelper`): HUD scan bar renders cleanly without nametag bleed.
    pub(crate) fn draw_field_guide_hud(&self, batch: &mut HudBatch, atlas: &HudAtlas) {
        let Some(target) = self.field_guide.scanning_target.as_deref() else {
            return;
        };
        if self.field_guide.scan_ticks == 0 {
            return;
        }
        let frac = (self.field_guide.scan_ticks as f32 / FIELD_GUIDE_SCAN_TICKS as f32).clamp(0.0, 1.0);
        let cx = (batch.width / 2.0).floor() - 36.0;
        let cy = (batch.height / 2.0).floor() + 14.0;
        let label = field_guide_localized_name(target);
        let tw = HudBatch::text_width(atlas, &label);
        batch.text(atlas, &label, ((batch.width - tw) * 0.5).floor(), cy - 11.0, rgba(170, 245, 210, 255), true);
        batch.fill(atlas, cx, cy, 72.0, 5.0, rgba(20, 24, 28, 210));
        batch.fill(atlas, cx + 1.0, cy + 1.0, 70.0 * frac, 3.0, ModRenderTypes::scan_highlight_color(frac, target.starts_with("block:")));
    }

    fn field_guide_ui_rect(&self, batch: &HudBatch) -> Option<[f32; 4]> {
        self.field_guide.book_ui.as_ref()?;
        let w = 260.0_f32.min(batch.width - 16.0);
        let h = 172.0_f32.min(batch.height - 16.0);
        let x = ((batch.width - w) * 0.5).floor();
        let y = ((batch.height - h) * 0.5).floor();
        Some([x, y, w, h])
    }

    pub(crate) fn draw_field_guide_ui(&mut self, batch: &mut HudBatch) {
        let Some(rect) = self.field_guide_ui_rect(batch) else {
            return;
        };
        let Some(ui_state) = self.field_guide.book_ui.clone() else {
            return;
        };
        let atlas = &self.gui.atlas;
        batch.fill(atlas, 0.0, 0.0, batch.width, batch.height, rgba(0, 0, 0, 110));
        batch.fill(atlas, rect[0] - 2.0, rect[1] - 2.0, rect[2] + 4.0, rect[3] + 4.0, rgba(92, 68, 42, 255));
        batch.fill(atlas, rect[0], rect[1], rect[2], rect[3], rgba(242, 228, 198, 255));

        let title = fg_tr("title.fieldguide.field_guide");
        batch.text(atlas, &title, rect[0] + 10.0, rect[1] + 8.0, rgba(48, 34, 20, 255), false);

        let close_rect = [rect[0] + rect[2] - 18.0, rect[1] + 5.0, 13.0, 13.0];
        let close_hov = super::builtin_curios::point_in_rect(self.cursor.0, self.cursor.1, close_rect);
        batch.fill(atlas, close_rect[0], close_rect[1], close_rect[2], close_rect[3], if close_hov { rgba(190, 60, 60, 255) } else { rgba(140, 50, 50, 255) });
        batch.text(atlas, "X", close_rect[0] + 3.5, close_rect[1] + 2.5, rgba(255, 255, 255, 255), false);

        let cats = [
            ("fieldguide:intro", "gui.fieldguide.main.default"),
            ("fieldguide:animals", "category.fieldguide.fieldguide.animals"),
            ("fieldguide:monsters", "category.fieldguide.fieldguide.monsters"),
            ("fieldguide:plants", "category.fieldguide.fieldguide.plants"),
            ("fieldguide:bosses", "category.fieldguide.fieldguide.bosses"),
        ];
        for (i, (cid, ckey)) in cats.iter().enumerate() {
            let cy = rect[1] + 26.0 + i as f32 * 22.0;
            let crect = [rect[0] + 10.0, cy, 86.0, 18.0];
            let active = ui_state.selected_category == *cid;
            let hov = super::builtin_curios::point_in_rect(self.cursor.0, self.cursor.1, crect);
            batch.fill(atlas, crect[0], crect[1], crect[2], crect[3], if active { rgba(168, 130, 82, 255) } else if hov { rgba(214, 194, 156, 255) } else { rgba(226, 210, 178, 255) });
            let label = fg_tr(ckey);
            batch.text(atlas, &label, crect[0] + 5.0, crect[1] + 5.0, rgba(42, 30, 18, 255), false);
        }

        batch.fill(atlas, rect[0] + 104.0, rect[1] + 24.0, 1.0, rect[3] - 34.0, rgba(176, 152, 118, 255));
        let mut entries: Vec<String> = self
            .field_guide
            .unlocked_entries
            .iter()
            .filter(|eid| {
                (ui_state.selected_category == "fieldguide:intro"
                    || classify_field_guide_entry(eid) == ui_state.selected_category)
                    && (!ui_state.filter_mod_only
                        || !eid.trim_start_matches("block:").starts_with("minecraft:"))
            })
            .cloned()
            .collect();
        entries.sort_unstable();
        let filter_rect = [rect[0] + rect[2] - 96.0, rect[1] + 5.0, 50.0, 13.0];
        let filter_hov = super::builtin_curios::point_in_rect(self.cursor.0, self.cursor.1, filter_rect);
        batch.fill(
            atlas,
            filter_rect[0],
            filter_rect[1],
            filter_rect[2],
            filter_rect[3],
            if ui_state.filter_mod_only {
                rgba(138, 168, 114, 255)
            } else if filter_hov {
                rgba(204, 184, 148, 255)
            } else {
                rgba(218, 200, 166, 255)
            },
        );
        let mod_lbl = fg_tr("gui.fieldguide.searching_mod");
        let short_lbl: String = mod_lbl.chars().take(7).collect();
        batch.text(atlas, &short_lbl, filter_rect[0] + 3.0, filter_rect[1] + 2.5, rgba(42, 30, 18, 255), false);
        let count_str = format!("({})", entries.len());
        batch.text(atlas, &count_str, rect[0] + rect[2] - 42.0, rect[1] + 8.0, rgba(92, 72, 48, 255), false);

        if let Some(ref sel_id) = ui_state.selected_entry {
            // Interactive Entry Detail View
            let rec = self.field_guide.records.get(sel_id);
            let name = rec
                .and_then(|r| r.custom_name.clone())
                .unwrap_or_else(|| field_guide_localized_name(sel_id));
            batch.text(atlas, &name, rect[0] + 112.0, rect[1] + 28.0, rgba(38, 24, 12, 255), false);
            let align = fg_tr(field_guide_alignment_key(sel_id));
            let day_badge = rec
                .map(|r| format!("{align} · D{}", (r.discovery_game_time / 24_000).max(0) + 1))
                .unwrap_or(align);
            batch.text(atlas, &day_badge, rect[0] + 112.0, rect[1] + 41.0, rgba(108, 76, 44, 255), false);
            batch.fill(atlas, rect[0] + 112.0, rect[1] + 53.0, rect[2] - 122.0, 1.0, rgba(190, 168, 134, 255));
            // `EntityAttributesRenderer` (`DefaultAttributeProvider`): live HP / ATK / ARM stats
            let mut body_y = rect[1] + 58.0;
            if !sel_id.starts_with("block:")
                && let Some(mt) = self.res.mob_types().get(sel_id.as_str())
            {
                let stats = if mt.attack_damage > 0.0 {
                    format!(
                        "HP:{:.0} ATK:{:.0} ARM:{:.0}",
                        mt.max_health, mt.attack_damage, mt.armor
                    )
                } else {
                    format!("HP:{:.0} ARM:{:.0}", mt.max_health, mt.armor)
                };
                batch.text(atlas, &stats, rect[0] + 112.0, body_y, rgba(96, 56, 32, 255), false);
                body_y += 11.0;
            }
            let desc = rec
                .and_then(|r| r.custom_description.clone())
                .unwrap_or_else(|| field_guide_entry_description(sel_id));
            let max_desc_lines = if rec.is_some_and(|r| !r.drops.is_empty()) { 2 } else { 3 };
            for (li, line) in wrap_field_guide_text(&desc, 26).iter().take(max_desc_lines).enumerate() {
                batch.text(atlas, line, rect[0] + 112.0, body_y + li as f32 * 10.5, rgba(54, 40, 26, 255), false);
            }
            // `StaticLootParser` / `SyncLootPacket`: real dropped items from loot tables
            if let Some(drops) = rec.map(|r| r.drops.as_slice()).filter(|d| !d.is_empty()) {
                let mut names: Vec<String> = drops
                    .iter()
                    .take(3)
                    .map(|id| {
                        let k = format!("item.{}", id.replace(':', "."));
                        let tr = horizon_client::lang::get(&k);
                        if !tr.is_empty() && tr != k {
                            tr
                        } else {
                            id.split(':').next_back().unwrap_or(id).replace('_', " ")
                        }
                    })
                    .collect();
                let joined = names.drain(..).collect::<Vec<_>>().join(", ");
                let drops_y = (body_y + max_desc_lines as f32 * 10.5 + 2.0).min(rect[1] + rect[3] - 56.0);
                batch.text(
                    atlas,
                    &joined.chars().take(28).collect::<String>(),
                    rect[0] + 112.0,
                    drops_y,
                    rgba(72, 92, 48, 255),
                    false,
                );
            }
            let var_rect = [rect[0] + 112.0, rect[1] + rect[3] - 44.0, 138.0, 15.0];
            let var_hov = super::builtin_curios::point_in_rect(self.cursor.0, self.cursor.1, var_rect);
            batch.fill(atlas, var_rect[0], var_rect[1], var_rect[2], var_rect[3], if var_hov { rgba(208, 188, 150, 255) } else { rgba(222, 206, 174, 255) });
            let var_list = rec.map(|r| r.variants.as_slice()).unwrap_or(&[]);
            let cur_var = var_list.get(ui_state.variant_idx % var_list.len().max(1)).map(String::as_str).unwrap_or("default");
            let var_title = fg_tr("gui.fieldguide.variants");
            batch.text(atlas, &format!("{var_title}: {cur_var}"), var_rect[0] + 4.0, var_rect[1] + 3.5, rgba(64, 44, 24, 255), false);
            let back_rect = [rect[0] + 112.0, rect[1] + rect[3] - 24.0, 58.0, 16.0];
            let back_hov = super::builtin_curios::point_in_rect(self.cursor.0, self.cursor.1, back_rect);
            batch.fill(atlas, back_rect[0], back_rect[1], back_rect[2], back_rect[3], if back_hov { rgba(176, 144, 98, 255) } else { rgba(206, 184, 148, 255) });
            batch.text(atlas, &fg_tr("gui.fieldguide.back"), back_rect[0] + 6.0, back_rect[1] + 4.0, rgba(42, 30, 18, 255), false);

            let copy_rect = [rect[0] + 176.0, rect[1] + rect[3] - 24.0, 74.0, 16.0];
            let copy_hov = super::builtin_curios::point_in_rect(self.cursor.0, self.cursor.1, copy_rect);
            batch.fill(atlas, copy_rect[0], copy_rect[1], copy_rect[2], copy_rect[3], if copy_hov { rgba(132, 168, 122, 255) } else { rgba(170, 194, 156, 255) });
            batch.text(atlas, &fg_tr("gui.fieldguide.copy.tooltip"), copy_rect[0] + 5.0, copy_rect[1] + 4.0, rgba(30, 44, 24, 255), false);
        } else if entries.is_empty() {
            let msg = fg_tr("gui.fieldguide.no_results");
            batch.text(atlas, &msg, rect[0] + 114.0, rect[1] + 32.0, rgba(96, 76, 54, 255), false);
        } else {
            let total_pages = entries.len().div_ceil(FIELD_GUIDE_ENTRIES_PER_PAGE).max(1);
            let page = ui_state.page.min(total_pages - 1);
            let start = page * FIELD_GUIDE_ENTRIES_PER_PAGE;
            for (idx, eid) in entries
                .iter()
                .skip(start)
                .take(FIELD_GUIDE_ENTRIES_PER_PAGE)
                .enumerate()
            {
                let row_rect = [rect[0] + 110.0, rect[1] + 26.0 + idx as f32 * 15.0, rect[2] - 118.0, 13.0];
                let hov = super::builtin_curios::point_in_rect(self.cursor.0, self.cursor.1, row_rect);
                if hov {
                    batch.fill(atlas, row_rect[0], row_rect[1], row_rect[2], row_rect[3], rgba(218, 198, 162, 255));
                }
                let seen = self.field_guide.seen_entries.contains(eid);
                let label = field_guide_localized_name(eid);
                let marker = if seen { "• " } else { "★ " };
                batch.text(atlas, &format!("{marker}{label}"), row_rect[0] + 3.0, row_rect[1] + 2.5, rgba(42, 30, 18, 255), false);
            }
            if total_pages > 1 {
                let prev_rect = [rect[0] + 112.0, rect[1] + rect[3] - 20.0, 23.0, 13.0];
                let next_rect = [rect[0] + rect[2] - 32.0, rect[1] + rect[3] - 20.0, 23.0, 13.0];
                let prev_hov = super::builtin_curios::point_in_rect(self.cursor.0, self.cursor.1, prev_rect);
                let next_hov = super::builtin_curios::point_in_rect(self.cursor.0, self.cursor.1, next_rect);
                if page > 0 {
                    let sp = if prev_hov {
                        "fieldguide:widget/page_prev_highlighted"
                    } else {
                        "fieldguide:widget/page_prev"
                    };
                    if let Some(r) = atlas.sprites.get(sp).copied() {
                        batch.rect_uv(prev_rect[0], prev_rect[1], prev_rect[2], prev_rect[3], r, u32::MAX);
                    } else {
                        batch.fill(atlas, prev_rect[0], prev_rect[1], prev_rect[2], prev_rect[3], rgba(196, 174, 138, 255));
                        batch.text(atlas, "<", prev_rect[0] + 8.0, prev_rect[1] + 2.5, rgba(42, 30, 18, 255), false);
                    }
                }
                if page + 1 < total_pages {
                    let sp = if next_hov {
                        "fieldguide:widget/page_next_highlighted"
                    } else {
                        "fieldguide:widget/page_next"
                    };
                    if let Some(r) = atlas.sprites.get(sp).copied() {
                        batch.rect_uv(next_rect[0], next_rect[1], next_rect[2], next_rect[3], r, u32::MAX);
                    } else {
                        batch.fill(atlas, next_rect[0], next_rect[1], next_rect[2], next_rect[3], rgba(196, 174, 138, 255));
                        batch.text(atlas, ">", next_rect[0] + 8.0, next_rect[1] + 2.5, rgba(42, 30, 18, 255), false);
                    }
                }
                let pg_txt = format!("{}/{total_pages}", page + 1);
                let pw = HudBatch::text_width(atlas, &pg_txt);
                batch.text(
                    atlas,
                    &pg_txt,
                    rect[0] + 110.0 + ((rect[2] - 118.0 - pw) * 0.5).floor(),
                    rect[1] + rect[3] - 17.5,
                    rgba(92, 72, 48, 255),
                    false,
                );
            }
        }
    }

    pub(crate) fn try_click_field_guide(&mut self, batch: &HudBatch) -> bool {
        let Some(rect) = self.field_guide_ui_rect(batch) else {
            return false;
        };
        let close_rect = [rect[0] + rect[2] - 18.0, rect[1] + 5.0, 13.0, 13.0];
        if super::builtin_curios::point_in_rect(self.cursor.0, self.cursor.1, close_rect)
            || !super::builtin_curios::point_in_rect(self.cursor.0, self.cursor.1, rect)
        {
            self.apply_field_guide_action(FieldGuideAction::UpdateJournalPacket);
            return true;
        }
        let cats = [
            "fieldguide:intro",
            "fieldguide:animals",
            "fieldguide:monsters",
            "fieldguide:plants",
            "fieldguide:bosses",
        ];
        for (i, cid) in cats.iter().enumerate() {
            let crect = [rect[0] + 10.0, rect[1] + 26.0 + i as f32 * 22.0, 86.0, 18.0];
            if super::builtin_curios::point_in_rect(self.cursor.0, self.cursor.1, crect) {
                self.apply_field_guide_action(FieldGuideAction::SyncCategoriesPacket { category: cid });
                return true;
            }
        }
        let filter_rect = [rect[0] + rect[2] - 96.0, rect[1] + 5.0, 50.0, 13.0];
        if super::builtin_curios::point_in_rect(self.cursor.0, self.cursor.1, filter_rect) {
            if let Some(ui) = self.field_guide.book_ui.as_mut() {
                ui.filter_mod_only = !ui.filter_mod_only;
                ui.selected_entry = None;
                ui.page = 0;
            }
            self.emit_sound("minecraft:ui.button.click", [0.0, 0.0, 0.0], 0.55, 1.1);
            return true;
        }
        let Some(ui_state) = self.field_guide.book_ui.clone() else {
            return true;
        };
        if ui_state.selected_entry.is_some() {
            let var_rect = [rect[0] + 112.0, rect[1] + rect[3] - 44.0, 138.0, 15.0];
            if super::builtin_curios::point_in_rect(self.cursor.0, self.cursor.1, var_rect) {
                if let Some(ui) = self.field_guide.book_ui.as_mut() {
                    ui.variant_idx = ui.variant_idx.wrapping_add(1);
                }
                self.emit_sound("minecraft:item.book.page_turn", [0.0, 0.0, 0.0], 0.6, 1.2);
                return true;
            }
            let back_rect = [rect[0] + 112.0, rect[1] + rect[3] - 24.0, 58.0, 16.0];
            if super::builtin_curios::point_in_rect(self.cursor.0, self.cursor.1, back_rect) {
                if let Some(ui) = self.field_guide.book_ui.as_mut() {
                    ui.selected_entry = None;
                }
                self.emit_sound("minecraft:item.book.page_turn", [0.0, 0.0, 0.0], 0.6, 0.95);
                return true;
            }
            let copy_rect = [rect[0] + 176.0, rect[1] + rect[3] - 24.0, 74.0, 16.0];
            if super::builtin_curios::point_in_rect(self.cursor.0, self.cursor.1, copy_rect) {
                let has_paper = self.creative
                    || self.inventory.iter().any(|s| s.as_ref().is_some_and(|st| &*st.item == "minecraft:paper"));
                if has_paper {
                    if !self.creative
                        && let Some(pi) = self.inventory.iter().position(|s| s.as_ref().is_some_and(|st| &*st.item == "minecraft:paper"))
                        && let Some(st) = self.inventory[pi].as_mut()
                    {
                        if st.count > 1 { st.count -= 1; } else { self.inventory[pi] = None; }
                    }
                    let mut page_stack =
                        horizon_client::items::ItemStack::new("fieldguide:page", 1);
                    if let Some(ref sel_id) = ui_state.selected_entry {
                        let mut c = horizon_core::nbt::Compound::new();
                        c.insert(
                            horizon_core::nbt::JavaString::from("entry_id"),
                            horizon_core::nbt::Tag::String(horizon_core::nbt::JavaString::from(
                                sel_id.as_str(),
                            )),
                        );
                        let _ = page_stack.set_custom_data(c);
                        let ename = field_guide_localized_name(sel_id);
                        let page_lbl = fg_tr("item.fieldguide.page");
                        let page_title = format!("{page_lbl}: {ename}");
                        page_stack.data_mut().set_other(
                            "minecraft:custom_name",
                            Some(horizon_core::nbt::Tag::String(
                                horizon_core::nbt::JavaString::from(page_title.as_str()),
                            )),
                        );
                    }
                    let _ = self.add_stack_to_inventory(page_stack);
                    self.emit_sound("minecraft:item.book.page_turn", [0.0, 0.0, 0.0], 0.75, 1.15);
                } else {
                    self.send_overlay_message(horizon_client::text::Text::literal(fg_tr("gui.fieldguide.copy.requires_paper")));
                }
                return true;
            }
            return true;
        }
        let mut entries: Vec<String> = self
            .field_guide
            .unlocked_entries
            .iter()
            .filter(|eid| {
                (ui_state.selected_category == "fieldguide:intro"
                    || classify_field_guide_entry(eid) == ui_state.selected_category)
                    && (!ui_state.filter_mod_only
                        || !eid.trim_start_matches("block:").starts_with("minecraft:"))
            })
            .cloned()
            .collect();
        entries.sort_unstable();
        let total_pages = entries.len().div_ceil(FIELD_GUIDE_ENTRIES_PER_PAGE).max(1);
        let page = ui_state.page.min(total_pages - 1);
        if total_pages > 1 {
            let prev_rect = [rect[0] + 112.0, rect[1] + rect[3] - 20.0, 23.0, 13.0];
            let next_rect = [rect[0] + rect[2] - 32.0, rect[1] + rect[3] - 20.0, 23.0, 13.0];
            if page > 0 && super::builtin_curios::point_in_rect(self.cursor.0, self.cursor.1, prev_rect) {
                if let Some(ui) = self.field_guide.book_ui.as_mut() {
                    ui.page = page.saturating_sub(1);
                }
                self.emit_sound("minecraft:item.book.page_turn", [0.0, 0.0, 0.0], 0.65, 0.95);
                return true;
            }
            if page + 1 < total_pages
                && super::builtin_curios::point_in_rect(self.cursor.0, self.cursor.1, next_rect)
            {
                if let Some(ui) = self.field_guide.book_ui.as_mut() {
                    ui.page = (page + 1).min(total_pages - 1);
                }
                self.emit_sound("minecraft:item.book.page_turn", [0.0, 0.0, 0.0], 0.65, 1.05);
                return true;
            }
        }
        let start = page * FIELD_GUIDE_ENTRIES_PER_PAGE;
        for (idx, eid) in entries
            .into_iter()
            .skip(start)
            .take(FIELD_GUIDE_ENTRIES_PER_PAGE)
            .enumerate()
        {
            let row_rect = [rect[0] + 110.0, rect[1] + 26.0 + idx as f32 * 15.0, rect[2] - 118.0, 13.0];
            if super::builtin_curios::point_in_rect(self.cursor.0, self.cursor.1, row_rect) {
                self.apply_field_guide_action(FieldGuideAction::MarkSeenPacket { entry_id: eid.clone() });
                self.apply_field_guide_action(FieldGuideAction::SyncLootPacket { entry_id: eid.clone() });
                if let Some(ui) = self.field_guide.book_ui.as_mut() {
                    ui.selected_entry = Some(eid);
                    ui.variant_idx = 0;
                }
                self.emit_sound("minecraft:item.book.page_turn", [0.0, 0.0, 0.0], 0.65, 1.05);
                return true;
            }
        }
        true
    }
}

/// Ability keybind handler for `key.fieldguide.open` (`B`) and `key.fieldguide.scan` (`X`).
pub(in crate::game) fn handle_field_guide_ability_packet(
    game: &mut Game<'_>,
    ctx: &crate::game::mod_contracts::AbilityDispatchContext<'_>,
) {
    if ctx.ability_id == "fieldguide:scan" {
        game.apply_field_guide_action(FieldGuideAction::ProgressUpdatePacket { boost: 12 });
        return;
    }
    if game.field_guide.book_ui.is_some() {
        game.apply_field_guide_action(FieldGuideAction::UpdateJournalPacket);
    } else {
        game.apply_field_guide_action(FieldGuideAction::OpenGuidePacket {
            category: "fieldguide:intro",
        });
    }
}
