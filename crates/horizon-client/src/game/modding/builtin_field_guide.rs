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

    pub(crate) fn ensure_field_guide_loaded(&mut self) {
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
                self.relics.ui.open_item = None;
                self.relics.ui.research = None;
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
}

fn fg_sub_uv(
    r: horizon_client::hud::Rect,
    u: f32,
    v: f32,
    w: f32,
    h: f32,
    tw: f32,
    th: f32,
) -> horizon_client::hud::Rect {
    let du = r.u1 - r.u0;
    let dv = r.v1 - r.v0;
    horizon_client::hud::Rect {
        u0: r.u0 + du * (u / tw),
        v0: r.v0 + dv * (v / th),
        u1: r.u0 + du * ((u + w) / tw),
        v1: r.v0 + dv * ((v + h) / th),
        w: w.max(1.0) as u32,
        h: h.max(1.0) as u32,
    }
}

const FG_CATS: [(&str, &str, &str); 5] = [
    ("fieldguide:intro", "gui.fieldguide.main.default", "fieldguide:gui/icons/info"),
    ("fieldguide:animals", "category.fieldguide.fieldguide.animals", "fieldguide:gui/icons/cow"),
    ("fieldguide:monsters", "category.fieldguide.fieldguide.monsters", "fieldguide:gui/icons/creeper"),
    ("fieldguide:plants", "category.fieldguide.fieldguide.plants", "fieldguide:gui/icons/azalea"),
    ("fieldguide:bosses", "category.fieldguide.fieldguide.bosses", "fieldguide:gui/icons/wither"),
];

const FG_GRID_PER_PAGE: usize = 9;
const FG_GRID_PER_SPREAD: usize = 18;

const FG_DEFAULT_PLANTS: &[&str] = &[
    "block:minecraft:oak_sapling",
    "block:minecraft:birch_sapling",
    "block:minecraft:spruce_sapling",
    "block:minecraft:jungle_sapling",
    "block:minecraft:acacia_sapling",
    "block:minecraft:dark_oak_sapling",
    "block:minecraft:cherry_sapling",
    "block:minecraft:azalea",
    "block:minecraft:flowering_azalea",
    "block:minecraft:dandelion",
    "block:minecraft:poppy",
    "block:minecraft:blue_orchid",
    "block:minecraft:allium",
    "block:minecraft:cornflower",
    "block:minecraft:lily_of_the_valley",
    "block:minecraft:sunflower",
    "block:minecraft:rose_bush",
    "block:minecraft:peony",
    "block:minecraft:red_mushroom",
    "block:minecraft:brown_mushroom",
    "block:minecraft:sweet_berry_bush",
    "block:minecraft:cactus",
    "block:minecraft:sugar_cane",
    "block:minecraft:bamboo",
    "block:minecraft:pumpkin",
    "block:minecraft:melon",
    "block:alexscaves:ancient_sapling",
    "block:alexscaves:pewen_sapling",
    "block:alexscaves:thornwood_sapling",
    "block:alexscaves:cycad",
    "block:alexscaves:flytrap",
    "block:alexscaves:fiddlehead",
    "block:alexscaves:curly_fern",
];

impl Game<'_> {
    fn field_guide_ui_layout(&self, batch: &HudBatch) -> Option<([f32; 4], f32)> {
        self.field_guide.book_ui.as_ref()?;
        let s = ((batch.width - 48.0) / 300.0)
            .min((batch.height - 24.0) / 200.0)
            .clamp(0.65, 1.0);
        let w = (300.0 * s).floor();
        let h = (200.0 * s).floor();
        let x = ((batch.width - w) * 0.5 + 8.0 * s).floor();
        let y = ((batch.height - h) * 0.5).floor();
        Some(([x, y, w, h], s))
    }

    fn field_guide_entry_icon_item(&self, entry_id: &str) -> String {
        if let Some(bid) = entry_id.strip_prefix("block:") {
            if self.res.items().get(bid).is_some() {
                return bid.to_owned();
            }
            return "minecraft:oak_sapling".to_owned();
        }
        if let Some((ns, mob)) = entry_id.split_once(':') {
            let c1 = format!("{ns}:{mob}_spawn_egg");
            if self.res.items().get(&c1).is_some() {
                return c1;
            }
            let c2 = format!("{ns}:spawn_egg_{mob}");
            if self.res.items().get(&c2).is_some() {
                return c2;
            }
        }
        "fieldguide:field_guide".to_owned()
    }

    /// Collects all catalog entries for a Field Guide category (unlocked entries first, then locked),
    /// matching Java `FieldGuideCategoryScreen` so categories always display a rich encyclopedia grid.
    fn collect_field_guide_catalog(&self, category: &str, filter_mod_only: bool) -> Vec<(String, bool)> {
        let mut seen = HashSet::new();
        let mut unlocked_list = Vec::new();
        let mut locked_list = Vec::new();

        for eid in &self.field_guide.unlocked_entries {
            if (category == "fieldguide:intro" || classify_field_guide_entry(eid) == category)
                && (!filter_mod_only || !eid.trim_start_matches("block:").starts_with("minecraft:"))
                && seen.insert(eid.clone())
            {
                unlocked_list.push(eid.clone());
            }
        }
        if category == "fieldguide:plants" {
            for &pid in FG_DEFAULT_PLANTS {
                if (!filter_mod_only || !pid.starts_with("block:minecraft:"))
                    && seen.insert(pid.to_owned())
                {
                    locked_list.push(pid.to_owned());
                }
            }
        } else if category != "fieldguide:intro" {
            for mid in self.res.mob_types().keys() {
                let id: &str = mid.as_ref();
                if id == "minecraft:player"
                    || id == "minecraft:armor_stand"
                    || (filter_mod_only && id.starts_with("minecraft:"))
                {
                    continue;
                }
                if classify_field_guide_entry(id) == category && seen.insert(id.to_owned()) {
                    locked_list.push(id.to_owned());
                }
            }
        }
        unlocked_list.sort_unstable();
        locked_list.sort_unstable();
        let mut out = Vec::with_capacity(unlocked_list.len() + locked_list.len());
        for id in unlocked_list {
            out.push((id, true));
        }
        for id in locked_list {
            out.push((id, false));
        }
        out
    }

    pub(crate) fn draw_field_guide_ui(&mut self, batch: &mut HudBatch) {
        let Some((rect, s)) = self.field_guide_ui_layout(batch) else {
            return;
        };
        let Some(ui_state) = self.field_guide.book_ui.clone() else {
            return;
        };
        let (cx, cy) = self.cursor;
        let mut hover_tip: Option<(String, u32)> = None;

        // Dim background behind the open Field Guide book
        batch.fill(&self.gui.atlas, 0.0, 0.0, batch.width, batch.height, rgba(0, 0, 0, 130));

        // 1. Left-edge Category Tabs (`BookScreen.java`: x = bounds.left - 8, 24x24, y_offset = 32)
        let tab_x = rect[0] - 12.0 * s;
        let tab_w = 24.0 * s;
        let tab_h = 24.0 * s;
        for (i, &(cid, ckey, icon_sp)) in FG_CATS.iter().enumerate() {
            let ty = rect[1] + (32.0 + i as f32 * 23.0) * s;
            let trect = [tab_x, ty, tab_w, tab_h];
            let active = ui_state.selected_category == cid;
            let hov = super::builtin_curios::point_in_rect(cx, cy, trect);
            if let Some(wr) = self.gui.atlas.sprites.get("fieldguide:gui/widgets").copied() {
                let v = if active { 168.0 } else { 144.0 };
                let sub = fg_sub_uv(wr, 0.0, v, 24.0, 24.0, 256.0, 256.0);
                let tint = if hov && !active { rgba(255, 250, 232, 255) } else { u32::MAX };
                batch.rect_uv(trect[0], trect[1], trect[2], trect[3], sub, tint);
            } else {
                batch.fill(
                    &self.gui.atlas,
                    trect[0],
                    trect[1],
                    trect[2],
                    trect[3],
                    if active { rgba(176, 136, 86, 255) } else { rgba(132, 100, 62, 255) },
                );
            }
            if let Some(ir) = self.gui.atlas.sprites.get(icon_sp).copied() {
                let ix = trect[0] + (if active { 4.0 } else { 3.0 }) * s;
                let iy = trect[1] + 4.0 * s;
                batch.rect_uv(ix, iy, 16.0 * s, 16.0 * s, ir, u32::MAX);
            }
            if hov {
                hover_tip = Some((fg_tr(ckey), 0xFFFF_F2D0));
            }
        }

        // 2. Authentic 300x200 Leather-Bound Open Book + Page Overlay Sprite (`BookScreen.java`)
        if let Some(book_r) = self.gui.atlas.sprites.get("fieldguide:gui/book").copied() {
            batch.rect_uv(rect[0], rect[1], rect[2], rect[3], book_r, u32::MAX);
        } else {
            batch.fill(&self.gui.atlas, rect[0] - 2.0, rect[1] - 2.0, rect[2] + 4.0, rect[3] + 4.0, rgba(92, 68, 42, 255));
            batch.fill(&self.gui.atlas, rect[0], rect[1], rect[2], rect[3], rgba(242, 228, 198, 255));
        }
        let page_overlay = if ui_state.selected_entry.is_some() {
            "fieldguide:gui/page_details"
        } else if ui_state.selected_category == "fieldguide:intro" {
            "fieldguide:gui/page_journal"
        } else {
            "fieldguide:gui/page_list"
        };
        if let Some(pr) = self.gui.atlas.sprites.get(page_overlay).copied() {
            batch.rect_uv(rect[0], rect[1], rect[2], rect[3], pr, u32::MAX);
        }

        let left_x = rect[0] + 16.0 * s;
        let right_x = rect[0] + 151.0 * s;
        let page_y = rect[1] + 19.0 * s;
        let page_w = 134.0 * s;
        let page_h = 164.0 * s;
        let ink = rgba(58, 40, 24, 255);
        let ink_muted = rgba(108, 82, 54, 255);

        // Top-right subtle Mod-Only filter toggle + Close [X]
        let close_rect = [rect[0] + rect[2] - 18.0 * s, rect[1] + 6.0 * s, 12.0 * s, 12.0 * s];
        let close_hov = super::builtin_curios::point_in_rect(cx, cy, close_rect);
        batch.fill(
            &self.gui.atlas,
            close_rect[0],
            close_rect[1],
            close_rect[2],
            close_rect[3],
            if close_hov { rgba(176, 56, 48, 235) } else { rgba(118, 68, 44, 210) },
        );
        batch.text(&self.gui.atlas, "X", close_rect[0] + 3.0 * s, close_rect[1] + 2.0 * s, rgba(255, 248, 236, 255), false);

        if ui_state.selected_entry.is_none() && ui_state.selected_category != "fieldguide:intro" {
            let filter_rect = [rect[0] + rect[2] - 78.0 * s, rect[1] + 6.0 * s, 56.0 * s, 12.0 * s];
            let f_hov = super::builtin_curios::point_in_rect(cx, cy, filter_rect);
            batch.fill(
                &self.gui.atlas,
                filter_rect[0],
                filter_rect[1],
                filter_rect[2],
                filter_rect[3],
                if ui_state.filter_mod_only {
                    rgba(96, 146, 84, 235)
                } else if f_hov {
                    rgba(176, 146, 104, 225)
                } else {
                    rgba(148, 118, 82, 200)
                },
            );
            let mod_lbl = fg_tr("gui.fieldguide.searching_mod");
            let short_lbl: String = mod_lbl.chars().take(8).collect();
            batch.text(&self.gui.atlas, &short_lbl, filter_rect[0] + 3.0 * s, filter_rect[1] + 2.0 * s, rgba(255, 248, 232, 255), false);
            if f_hov {
                hover_tip = Some((mod_lbl, 0xFFE8_F5C8));
            }
        }

        // 3A. ENTRY DETAILS TWO-PAGE SPREAD (`FieldGuideEntryScreen.java`)
        if let Some(ref sel_id) = ui_state.selected_entry {
            let rec = self.field_guide.records.get(sel_id).cloned();
            let name = rec
                .as_ref()
                .and_then(|r| r.custom_name.clone())
                .unwrap_or_else(|| field_guide_localized_name(sel_id));
            let name_trim: String = name.chars().take(20).collect();
            let nw = HudBatch::text_width(&self.gui.atlas, &name_trim);
            batch.text(
                &self.gui.atlas,
                &name_trim,
                left_x + ((page_w - nw) * 0.5).max(2.0),
                page_y + 6.0 * s,
                ink,
                false,
            );

            // Large centered creature/block preview box on Left Page
            let preview_x = left_x + 42.0 * s;
            let preview_y = page_y + 24.0 * s;
            let icon_item = self.field_guide_entry_icon_item(sel_id);
            let stack = horizon_client::items::ItemStack::new(&icon_item, 1);
            self.draw_item(batch, &stack, preview_x + 17.0 * s, preview_y + 18.0 * s);

            // Real Attribute Icons Row (`attributes/{health,armor,passive/neutral/hostile}.png`)
            let attr_y = page_y + 92.0 * s;
            let align_key = field_guide_alignment_key(sel_id);
            let align_icon = match align_key {
                "fieldguide.alignment.hostile" => "fieldguide:gui/attributes/hostile",
                "fieldguide.alignment.neutral" => "fieldguide:gui/attributes/neutral",
                _ => "fieldguide:gui/attributes/passive",
            };
            let mut ax = left_x + 10.0 * s;
            if let Some(ar) = self.gui.atlas.sprites.get(align_icon).copied() {
                batch.rect_uv(ax, attr_y, 9.0 * s, 9.0 * s, ar, u32::MAX);
                ax += 12.0 * s;
            }
            let align_lbl = fg_tr(align_key);
            batch.text(&self.gui.atlas, &align_lbl, ax, attr_y + 1.0 * s, ink_muted, false);

            if !sel_id.starts_with("block:")
                && let Some(mt) = self.res.mob_types().get(sel_id.as_str())
            {
                let stat_y = attr_y + 15.0 * s;
                let mut sx = left_x + 10.0 * s;
                if let Some(hr) = self.gui.atlas.sprites.get("fieldguide:gui/attributes/health").copied() {
                    batch.rect_uv(sx, stat_y, 9.0 * s, 9.0 * s, hr, u32::MAX);
                    sx += 11.0 * s;
                }
                let hp_txt = format!("{:.0}", mt.max_health);
                batch.text(&self.gui.atlas, &hp_txt, sx, stat_y + 1.0 * s, ink, false);
                sx += HudBatch::text_width(&self.gui.atlas, &hp_txt) + 10.0 * s;

                if let Some(amr) = self.gui.atlas.sprites.get("fieldguide:gui/attributes/armor").copied() {
                    batch.rect_uv(sx, stat_y, 9.0 * s, 9.0 * s, amr, u32::MAX);
                    sx += 11.0 * s;
                }
                let arm_txt = format!("{:.0}", mt.armor);
                batch.text(&self.gui.atlas, &arm_txt, sx, stat_y + 1.0 * s, ink, false);
                if mt.attack_damage > 0.0 {
                    let atk_txt = format!("ATK {:.0}", mt.attack_damage);
                    batch.text(&self.gui.atlas, &atk_txt, left_x + 10.0 * s, stat_y + 13.0 * s, rgba(132, 46, 32, 255), false);
                }
            }

            // Discovery Day + Variant Switcher on bottom of Left Page
            if let Some(ref r) = rec {
                let day = (r.discovery_game_time / 24_000).max(0) + 1;
                let day_txt = format!("Day {day}");
                batch.text(&self.gui.atlas, &day_txt, left_x + 10.0 * s, page_y + 132.0 * s, ink_muted, false);
            }
            let var_rect = [left_x + 8.0 * s, page_y + 144.0 * s, page_w - 16.0 * s, 14.0 * s];
            let var_hov = super::builtin_curios::point_in_rect(cx, cy, var_rect);
            batch.fill(
                &self.gui.atlas,
                var_rect[0],
                var_rect[1],
                var_rect[2],
                var_rect[3],
                if var_hov { rgba(206, 186, 146, 210) } else { rgba(224, 208, 174, 180) },
            );
            let var_list = rec.as_ref().map(|r| r.variants.as_slice()).unwrap_or(&[]);
            let cur_var = var_list
                .get(ui_state.variant_idx % var_list.len().max(1))
                .map(String::as_str)
                .unwrap_or("default");
            let var_lbl = format!("{}: {cur_var}", fg_tr("gui.fieldguide.variants"));
            batch.text(&self.gui.atlas, &var_lbl.chars().take(20).collect::<String>(), var_rect[0] + 4.0 * s, var_rect[1] + 3.0 * s, ink, false);

            // Right Page: Full wrapped Description + Real Loot Drop Icons
            let desc = rec
                .as_ref()
                .and_then(|r| r.custom_description.clone())
                .unwrap_or_else(|| field_guide_entry_description(sel_id));
            let desc_lines = wrap_field_guide_text(&desc, 22);
            for (li, line) in desc_lines.iter().take(9).enumerate() {
                batch.text(
                    &self.gui.atlas,
                    line,
                    right_x + 6.0 * s,
                    page_y + 10.0 * s + li as f32 * 10.5 * s,
                    ink,
                    false,
                );
            }
            if let Some(drops) = rec.as_ref().map(|r| r.drops.as_slice()).filter(|d| !d.is_empty()) {
                let drop_y = page_y + 114.0 * s;
                batch.fill(&self.gui.atlas, right_x + 6.0 * s, drop_y - 4.0 * s, page_w - 14.0 * s, 1.0, rgba(180, 156, 122, 200));
                for (di, did) in drops.iter().take(5).enumerate() {
                    let dx = right_x + 8.0 * s + di as f32 * 22.0 * s;
                    let drect = [dx, drop_y, 18.0 * s, 18.0 * s];
                    batch.fill(&self.gui.atlas, drect[0], drect[1], drect[2], drect[3], rgba(212, 194, 158, 200));
                    let dstack = horizon_client::items::ItemStack::new(did, 1);
                    self.draw_item(batch, &dstack, dx + 1.0 * s, drop_y + 1.0 * s);
                    if super::builtin_curios::point_in_rect(cx, cy, drect) {
                        let k = format!("item.{}", did.replace(':', "."));
                        let tr = horizon_client::lang::get(&k);
                        let lbl = if !tr.is_empty() && tr != k { tr } else { did.split(':').next_back().unwrap_or(did).replace('_', " ") };
                        hover_tip = Some((lbl, 0xFFFF_FFFF));
                    }
                }
            }

            // Real Sprite Back Button & Copy Page Button (`FieldGuideEntryScreen.java`: right edge bookmarks)
            let back_rect = [rect[0] + rect[2] - 13.0 * s, rect[1] + 26.0 * s, 24.0 * s, 24.0 * s];
            let back_hov = super::builtin_curios::point_in_rect(cx, cy, back_rect);
            let back_sp = if back_hov {
                "fieldguide:gui/sprites/widget/back_button_highlighted"
            } else {
                "fieldguide:gui/sprites/widget/back_button"
            };
            if let Some(br) = self.gui.atlas.sprites.get(back_sp).copied() {
                batch.rect_uv(back_rect[0], back_rect[1], back_rect[2], back_rect[3], br, u32::MAX);
            } else {
                batch.fill(&self.gui.atlas, back_rect[0], back_rect[1], back_rect[2], back_rect[3], rgba(176, 144, 98, 255));
                batch.text(&self.gui.atlas, "<", back_rect[0] + 8.0 * s, back_rect[1] + 7.0 * s, ink, false);
            }
            if back_hov {
                hover_tip = Some((fg_tr("gui.fieldguide.back"), 0xFFFF_F2D0));
            }

            let copy_rect = [rect[0] + rect[2] - 13.0 * s, rect[1] + 54.0 * s, 24.0 * s, 24.0 * s];
            let copy_hov = super::builtin_curios::point_in_rect(cx, cy, copy_rect);
            let copy_sp = if copy_hov {
                "fieldguide:gui/sprites/widget/copy_button_highlighted"
            } else {
                "fieldguide:gui/sprites/widget/copy_button"
            };
            if let Some(cr) = self.gui.atlas.sprites.get(copy_sp).copied() {
                batch.rect_uv(copy_rect[0], copy_rect[1], copy_rect[2], copy_rect[3], cr, u32::MAX);
            } else {
                batch.fill(&self.gui.atlas, copy_rect[0], copy_rect[1], copy_rect[2], copy_rect[3], rgba(146, 178, 134, 255));
                batch.text(&self.gui.atlas, "+", copy_rect[0] + 8.0 * s, copy_rect[1] + 7.0 * s, ink, false);
            }
            if copy_hov {
                hover_tip = Some((fg_tr("gui.fieldguide.copy.tooltip"), 0xFFC8_F5C8));
            }
        }
        // 3B. JOURNAL INTRO SPREAD (`FieldGuideJournalScreen.java`)
        else if ui_state.selected_category == "fieldguide:intro" {
            let title = fg_tr("title.fieldguide.field_guide");
            let tw = HudBatch::text_width(&self.gui.atlas, &title);
            batch.text(&self.gui.atlas, &title, left_x + ((page_w - tw) * 0.5).max(4.0), page_y + 10.0 * s, ink, false);

            // Real Discovery Progress Bar across all categories
            let total_known = self.res.mob_types().len().saturating_sub(2) + FG_DEFAULT_PLANTS.len();
            let unlocked_n = self.field_guide.unlocked_entries.len();
            let frac = if total_known > 0 {
                (unlocked_n as f32 / total_known as f32).clamp(0.0, 1.0)
            } else {
                0.0
            };
            let bar_x = left_x + 18.0 * s;
            let bar_y = page_y + 34.0 * s;
            let bar_w = 96.0 * s;
            let bar_h = 8.0 * s;
            if let Some(bg_r) = self.gui.atlas.sprites.get("fieldguide:gui/sprites/widget/grid_bar_bg").copied() {
                batch.rect_uv(bar_x, bar_y, bar_w, bar_h, bg_r, u32::MAX);
            } else {
                batch.fill(&self.gui.atlas, bar_x, bar_y, bar_w, bar_h, rgba(160, 136, 104, 255));
            }
            if frac > 0.0 {
                if let Some(fl_r) = self.gui.atlas.sprites.get("fieldguide:gui/sprites/widget/grid_bar_fill").copied() {
                    let sub = fg_sub_uv(fl_r, 0.0, 0.0, 32.0 * frac, 5.0, 32.0, 5.0);
                    batch.rect_uv(bar_x, bar_y, bar_w * frac, bar_h, sub, u32::MAX);
                } else {
                    batch.fill(&self.gui.atlas, bar_x, bar_y, bar_w * frac, bar_h, rgba(82, 168, 92, 255));
                }
            }
            let prog_txt = format!("{unlocked_n} / {total_known}");
            let pw = HudBatch::text_width(&self.gui.atlas, &prog_txt);
            batch.text(&self.gui.atlas, &prog_txt, left_x + ((page_w - pw) * 0.5).max(4.0), bar_y + 12.0 * s, ink_muted, false);

            // Category summary rows on Left Page
            for (ci, &(cid, ckey, icon_sp)) in FG_CATS.iter().skip(1).enumerate() {
                let ry = page_y + 66.0 * s + ci as f32 * 22.0 * s;
                let cat_all = self.collect_field_guide_catalog(cid, false);
                let cat_un = cat_all.iter().filter(|(_, u)| *u).count();
                if let Some(ir) = self.gui.atlas.sprites.get(icon_sp).copied() {
                    batch.rect_uv(left_x + 10.0 * s, ry, 14.0 * s, 14.0 * s, ir, u32::MAX);
                }
                let clbl = fg_tr(ckey);
                batch.text(&self.gui.atlas, &clbl, left_x + 28.0 * s, ry + 3.0 * s, ink, false);
                let cnt = format!("{cat_un}/{}", cat_all.len());
                let cw = HudBatch::text_width(&self.gui.atlas, &cnt);
                batch.text(&self.gui.atlas, &cnt, left_x + page_w - cw - 8.0 * s, ry + 3.0 * s, ink_muted, false);
            }

            // Right Page: Recent Discoveries or Scan Hint
            let rec_hdr = fg_tr("gui.fieldguide.journal.title");
            let rhw = HudBatch::text_width(&self.gui.atlas, &rec_hdr);
            batch.text(&self.gui.atlas, &rec_hdr, right_x + ((page_w - rhw) * 0.5).max(4.0), page_y + 10.0 * s, ink, false);

            let mut recent: Vec<String> = self.field_guide.unlocked_entries.iter().cloned().collect();
            recent.sort_unstable();
            if recent.is_empty() {
                let hint = fg_tr("gui.fieldguide.no_results");
                for (li, line) in wrap_field_guide_text(&hint, 21).iter().take(6).enumerate() {
                    batch.text(&self.gui.atlas, line, right_x + 8.0 * s, page_y + 34.0 * s + li as f32 * 11.0 * s, ink_muted, false);
                }
            } else {
                let cell = 40.0 * s;
                let gap = 1.0 * s;
                let gx0 = right_x + 5.0 * s;
                let gy0 = page_y + 26.0 * s;
                for (idx, eid) in recent.iter().take(FG_GRID_PER_PAGE).enumerate() {
                    let col = idx % 3;
                    let row = idx / 3;
                    let cx0 = gx0 + col as f32 * (cell + gap);
                    let cy0 = gy0 + row as f32 * (cell + gap);
                    let crect = [cx0, cy0, cell, cell];
                    let hov = super::builtin_curios::point_in_rect(cx, cy, crect);
                    if let Some(bg) = self.gui.atlas.sprites.get("fieldguide:gui/list_entry_background").copied() {
                        let sub = fg_sub_uv(bg, 0.0, if hov { 40.0 } else { 0.0 }, 40.0, 40.0, 40.0, 80.0);
                        batch.rect_uv(cx0, cy0, cell, cell, sub, u32::MAX);
                    }
                    let icon_item = self.field_guide_entry_icon_item(eid);
                    let st = horizon_client::items::ItemStack::new(&icon_item, 1);
                    self.draw_item(batch, &st, cx0 + (cell - 16.0) * 0.5, cy0 + (cell - 16.0) * 0.5);
                    if !self.field_guide.seen_entries.contains(eid)
                        && let Some(nr) = self.gui.atlas.sprites.get("fieldguide:gui/list_entry_new").copied()
                    {
                        batch.rect_uv(cx0, cy0, cell, cell, nr, u32::MAX);
                    }
                    if hov {
                        hover_tip = Some((field_guide_localized_name(eid), 0xFFFF_F2D0));
                    }
                }
            }
        }
        // 3C. TWO-PAGE 3x3 CATEGORY GRID (`FieldGuideCategoryScreen.java`: 9 left + 9 right = 18/spread)
        else {
            let entries = self.collect_field_guide_catalog(&ui_state.selected_category, ui_state.filter_mod_only);
            let total_spreads = entries.len().div_ceil(FG_GRID_PER_SPREAD).max(1);
            let spread = ui_state.page.min(total_spreads - 1);
            let start = spread * FG_GRID_PER_SPREAD;

            let cat_key = FG_CATS
                .iter()
                .find(|(id, _, _)| *id == ui_state.selected_category)
                .map(|(_, k, _)| *k)
                .unwrap_or("title.fieldguide.field_guide");
            let cat_title = fg_tr(cat_key);
            let ctw = HudBatch::text_width(&self.gui.atlas, &cat_title);
            batch.text(&self.gui.atlas, &cat_title, left_x + ((page_w - ctw) * 0.5).max(4.0), page_y + 4.0 * s, ink, false);

            let cell = 40.0 * s;
            let gap = 1.0 * s;
            for (slot_i, (eid, unlocked)) in entries
                .iter()
                .skip(start)
                .take(FG_GRID_PER_SPREAD)
                .enumerate()
            {
                let on_right = slot_i >= FG_GRID_PER_PAGE;
                let local_i = slot_i % FG_GRID_PER_PAGE;
                let col = local_i % 3;
                let row = local_i / 3;
                let base_x = if on_right { right_x + 5.0 * s } else { left_x + 5.0 * s };
                let base_y = page_y + 18.0 * s;
                let cx0 = base_x + col as f32 * (cell + gap);
                let cy0 = base_y + row as f32 * (cell + gap);
                let crect = [cx0, cy0, cell, cell];
                let hov = super::builtin_curios::point_in_rect(cx, cy, crect);

                if let Some(bg) = self.gui.atlas.sprites.get("fieldguide:gui/list_entry_background").copied() {
                    let sub = fg_sub_uv(bg, 0.0, if hov { 40.0 } else { 0.0 }, 40.0, 40.0, 40.0, 80.0);
                    let tint = if *unlocked { u32::MAX } else { rgba(176, 166, 148, 220) };
                    batch.rect_uv(cx0, cy0, cell, cell, sub, tint);
                } else {
                    batch.fill(&self.gui.atlas, cx0, cy0, cell, cell, if hov { rgba(212, 192, 156, 230) } else { rgba(226, 210, 178, 210) });
                }

                if *unlocked {
                    let icon_item = self.field_guide_entry_icon_item(eid);
                    let st = horizon_client::items::ItemStack::new(&icon_item, 1);
                    self.draw_item(batch, &st, cx0 + (cell - 16.0) * 0.5, cy0 + (cell - 16.0) * 0.5);
                    if !self.field_guide.seen_entries.contains(eid)
                        && let Some(nr) = self.gui.atlas.sprites.get("fieldguide:gui/list_entry_new").copied()
                    {
                        batch.rect_uv(cx0, cy0, cell, cell, nr, u32::MAX);
                    }
                    if hov {
                        hover_tip = Some((field_guide_localized_name(eid), 0xFFFF_F2D0));
                    }
                } else {
                    let q = "???";
                    let qw = HudBatch::text_width(&self.gui.atlas, q);
                    batch.text(&self.gui.atlas, q, cx0 + (cell - qw) * 0.5, cy0 + (cell - 8.0) * 0.5, rgba(118, 96, 70, 210), false);
                    if hov {
                        hover_tip = Some((fg_tr("fieldguide.undiscovered"), 0xFFCC_BBAA));
                    }
                }
            }

            // Authentic Page Turn Sprite Buttons (`FieldGuideCategoryScreen.java:184-200`)
            if total_spreads > 1 {
                let prev_rect = [rect[0] + 15.0 * s, page_y + page_h - 15.0 * s, 16.0 * s, 16.0 * s];
                let next_rect = [rect[0] + rect[2] - 30.0 * s, page_y + page_h - 15.0 * s, 16.0 * s, 16.0 * s];
                let prev_hov = super::builtin_curios::point_in_rect(cx, cy, prev_rect);
                let next_hov = super::builtin_curios::point_in_rect(cx, cy, next_rect);
                if spread > 0 {
                    let sp = if prev_hov {
                        "fieldguide:gui/sprites/widget/page_prev_highlighted"
                    } else {
                        "fieldguide:gui/sprites/widget/page_prev"
                    };
                    if let Some(r) = self.gui.atlas.sprites.get(sp).copied() {
                        batch.rect_uv(prev_rect[0], prev_rect[1], prev_rect[2], prev_rect[3], r, u32::MAX);
                    } else {
                        batch.text(&self.gui.atlas, "<", prev_rect[0] + 4.0 * s, prev_rect[1] + 4.0 * s, ink, false);
                    }
                }
                if spread + 1 < total_spreads {
                    let sp = if next_hov {
                        "fieldguide:gui/sprites/widget/page_next_highlighted"
                    } else {
                        "fieldguide:gui/sprites/widget/page_next"
                    };
                    if let Some(r) = self.gui.atlas.sprites.get(sp).copied() {
                        batch.rect_uv(next_rect[0], next_rect[1], next_rect[2], next_rect[3], r, u32::MAX);
                    } else {
                        batch.text(&self.gui.atlas, ">", next_rect[0] + 4.0 * s, next_rect[1] + 4.0 * s, ink, false);
                    }
                }
                let pg_txt = format!("{}/{total_spreads}", spread + 1);
                let pw = HudBatch::text_width(&self.gui.atlas, &pg_txt);
                batch.text(&self.gui.atlas, &pg_txt, right_x + ((page_w - pw) * 0.5), page_y + page_h - 11.0 * s, ink_muted, false);
            }
        }

        if let Some((tip, col)) = hover_tip {
            self.draw_tooltip_lines(batch, &[(horizon_client::text::Text::literal(tip), col)], cx, cy);
        }
    }

    pub(crate) fn try_click_field_guide(&mut self, batch: &HudBatch) -> bool {
        let Some((rect, s)) = self.field_guide_ui_layout(batch) else {
            return false;
        };
        let (cx, cy) = self.cursor;

        // 1. Left-edge Category Tabs
        let tab_x = rect[0] - 12.0 * s;
        let tab_w = 24.0 * s;
        let tab_h = 24.0 * s;
        for (i, &(cid, _, _)) in FG_CATS.iter().enumerate() {
            let trect = [tab_x, rect[1] + (32.0 + i as f32 * 23.0) * s, tab_w, tab_h];
            if super::builtin_curios::point_in_rect(cx, cy, trect) {
                self.apply_field_guide_action(FieldGuideAction::SyncCategoriesPacket { category: cid });
                return true;
            }
        }

        let Some(ui_state) = self.field_guide.book_ui.clone() else {
            return true;
        };

        // Right-edge Back & Copy buttons when in Entry Detail View
        if ui_state.selected_entry.is_some() {
            let back_rect = [rect[0] + rect[2] - 13.0 * s, rect[1] + 26.0 * s, 24.0 * s, 24.0 * s];
            if super::builtin_curios::point_in_rect(cx, cy, back_rect) {
                if let Some(ui) = self.field_guide.book_ui.as_mut() {
                    ui.selected_entry = None;
                }
                self.emit_sound("minecraft:item.book.page_turn", [0.0, 0.0, 0.0], 0.6, 0.95);
                return true;
            }
            let copy_rect = [rect[0] + rect[2] - 13.0 * s, rect[1] + 54.0 * s, 24.0 * s, 24.0 * s];
            if super::builtin_curios::point_in_rect(cx, cy, copy_rect) {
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
        }

        // Close button or click outside book bounds
        let close_rect = [rect[0] + rect[2] - 18.0 * s, rect[1] + 6.0 * s, 12.0 * s, 12.0 * s];
        if super::builtin_curios::point_in_rect(cx, cy, close_rect)
            || !super::builtin_curios::point_in_rect(cx, cy, rect)
        {
            self.apply_field_guide_action(FieldGuideAction::UpdateJournalPacket);
            return true;
        }

        let left_x = rect[0] + 16.0 * s;
        let right_x = rect[0] + 151.0 * s;
        let page_y = rect[1] + 19.0 * s;
        let page_w = 134.0 * s;
        let page_h = 164.0 * s;

        if ui_state.selected_entry.is_some() {
            let var_rect = [left_x + 8.0 * s, page_y + 144.0 * s, page_w - 16.0 * s, 14.0 * s];
            if super::builtin_curios::point_in_rect(cx, cy, var_rect) {
                if let Some(ui) = self.field_guide.book_ui.as_mut() {
                    ui.variant_idx = ui.variant_idx.wrapping_add(1);
                }
                self.emit_sound("minecraft:item.book.page_turn", [0.0, 0.0, 0.0], 0.6, 1.2);
                return true;
            }
            return true;
        }

        if ui_state.selected_category == "fieldguide:intro" {
            // Clicking category rows on Left Page opens that category
            for (ci, &(cid, _, _)) in FG_CATS.iter().skip(1).enumerate() {
                let ry = page_y + 66.0 * s + ci as f32 * 22.0 * s;
                if super::builtin_curios::point_in_rect(cx, cy, [left_x + 8.0 * s, ry, page_w - 16.0 * s, 18.0 * s]) {
                    self.apply_field_guide_action(FieldGuideAction::SyncCategoriesPacket { category: cid });
                    return true;
                }
            }
            // Clicking recent discovery cards on Right Page opens details
            let mut recent: Vec<String> = self.field_guide.unlocked_entries.iter().cloned().collect();
            recent.sort_unstable();
            let cell = 40.0 * s;
            let gap = 1.0 * s;
            let gx0 = right_x + 5.0 * s;
            let gy0 = page_y + 26.0 * s;
            for (idx, eid) in recent.into_iter().take(FG_GRID_PER_PAGE).enumerate() {
                let cx0 = gx0 + (idx % 3) as f32 * (cell + gap);
                let cy0 = gy0 + (idx / 3) as f32 * (cell + gap);
                if super::builtin_curios::point_in_rect(cx, cy, [cx0, cy0, cell, cell]) {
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
            return true;
        }

        // Mod-only filter button
        let filter_rect = [rect[0] + rect[2] - 78.0 * s, rect[1] + 6.0 * s, 56.0 * s, 12.0 * s];
        if super::builtin_curios::point_in_rect(cx, cy, filter_rect) {
            if let Some(ui) = self.field_guide.book_ui.as_mut() {
                ui.filter_mod_only = !ui.filter_mod_only;
                ui.selected_entry = None;
                ui.page = 0;
            }
            self.emit_sound("minecraft:ui.button.click", [0.0, 0.0, 0.0], 0.55, 1.1);
            return true;
        }

        let entries = self.collect_field_guide_catalog(&ui_state.selected_category, ui_state.filter_mod_only);
        let total_spreads = entries.len().div_ceil(FG_GRID_PER_SPREAD).max(1);
        let spread = ui_state.page.min(total_spreads - 1);
        if total_spreads > 1 {
            let prev_rect = [rect[0] + 15.0 * s, page_y + page_h - 15.0 * s, 16.0 * s, 16.0 * s];
            let next_rect = [rect[0] + rect[2] - 30.0 * s, page_y + page_h - 15.0 * s, 16.0 * s, 16.0 * s];
            if spread > 0 && super::builtin_curios::point_in_rect(cx, cy, prev_rect) {
                if let Some(ui) = self.field_guide.book_ui.as_mut() {
                    ui.page = spread.saturating_sub(1);
                }
                self.emit_sound("minecraft:item.book.page_turn", [0.0, 0.0, 0.0], 0.65, 0.95);
                return true;
            }
            if spread + 1 < total_spreads && super::builtin_curios::point_in_rect(cx, cy, next_rect) {
                if let Some(ui) = self.field_guide.book_ui.as_mut() {
                    ui.page = (spread + 1).min(total_spreads - 1);
                }
                self.emit_sound("minecraft:item.book.page_turn", [0.0, 0.0, 0.0], 0.65, 1.05);
                return true;
            }
        }

        let start = spread * FG_GRID_PER_SPREAD;
        let cell = 40.0 * s;
        let gap = 1.0 * s;
        for (slot_i, (eid, unlocked)) in entries
            .into_iter()
            .skip(start)
            .take(FG_GRID_PER_SPREAD)
            .enumerate()
        {
            if !unlocked {
                continue;
            }
            let on_right = slot_i >= FG_GRID_PER_PAGE;
            let local_i = slot_i % FG_GRID_PER_PAGE;
            let base_x = if on_right { right_x + 5.0 * s } else { left_x + 5.0 * s };
            let base_y = page_y + 18.0 * s;
            let cx0 = base_x + (local_i % 3) as f32 * (cell + gap);
            let cy0 = base_y + (local_i / 3) as f32 * (cell + gap);
            if super::builtin_curios::point_in_rect(cx, cy, [cx0, cy0, cell, cell]) {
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

#[cfg(test)]
mod tests {
    use crate::game::{
        Audio, Game, Options, Progress, Screen, Settings, execution_role, load_resources,
    };
    use horizon_client::items::ItemStack;
    use horizon_client::mobs::Mob;
    use horizon_client::motion::PlayerMotion;
    use horizon_core::geometry::Vec3;

    fn game() -> Game<'static> {
        let root = std::path::PathBuf::from(
            std::env::var_os("HORIZON_TEST_RESOURCES")
                .expect("set HORIZON_TEST_RESOURCES to prepared resources"),
        );
        let settings = Settings::default();
        let loaded = load_resources(
            horizon_assets::resource_source::ResourceRoot::directory(root.clone()),
            Vec::new(),
            None,
            &root,
            &settings,
            std::time::Instant::now(),
            false,
            execution_role::ExecutionRole::IntegratedServer,
            &Progress::new(),
            &mut |_, _| unreachable!(),
        )
        .unwrap();
        let mut options = Options::parse(std::iter::empty()).unwrap().unwrap();
        options.resources = root.clone();
        options.execution_role = execution_role::ExecutionRole::IntegratedServer;
        let res: &'static _ = Box::leak(Box::new(loaded.resources));
        let mut game = Game::new(
            res,
            loaded.pack,
            loaded.gui.unwrap(),
            options,
            settings,
            Audio::silent(&horizon_assets::resource_source::ResourceSource::directory(
                root.to_path_buf(),
            )),
            None,
        )
        .unwrap();
        game.build_registries();
        game.screen = Screen::Playing;
        game.selected = 0;
        game
    }

    /// Held lens, a mob in the crosshair: 20 ticks of scanning unlock its entry
    /// (Java `FieldGuideScanner` with `lensScanDistance = 6.0` / discovery 24).
    #[test]
    #[ignore = "daily"]
    fn a_held_lens_scans_the_mob_in_the_crosshair() {
        let mut game = game();
        game.player = Some(
            PlayerMotion::new(game.motion, Vec3::new(0.5, 64.0, 0.5))
                .expect("player motion"),
        );
        game.inventory[0] = Some(ItemStack::new("fieldguide:lens", 1));
        let kind = game.res.mob_types().get("minecraft:cow").unwrap().clone();
        game.mobs.push(Mob::new(7, kind, Vec3::new(0.5, 64.0, 3.5), 0.0));
        game.field_guide.unlocked_entries.clear();
        for _ in 0..25 {
            game.tick_field_guide();
        }
        assert!(
            game.field_guide.unlocked_entries.contains("minecraft:cow"),
            "unlocked={:?} target={:?} ticks={}",
            game.field_guide.unlocked_entries,
            game.field_guide.scanning_target,
            game.field_guide.scan_ticks
        );
    }
}
