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
const FIELD_GUIDE_DEFAULT_SCAN_SPEED: f64 = 1.0;

fn field_guide_scan_distance(
    spyglass_scoped: bool,
    held_lens: bool,
    worn_lens: bool,
    held_guide: bool,
    using_item: bool,
    scan_key_active: bool,
    config: &FieldGuideServerConfig,
) -> f64 {
    if spyglass_scoped && config.enable_spyglass_scanning {
        return config.spyglass_scan_distance;
    }
    if config.enable_lens_scanning && (worn_lens || (held_lens && using_item)) {
        return config.lens_scan_distance;
    }
    if config.enable_field_guide_scanning && held_guide && using_item {
        return config.field_guide_scan_distance;
    }
    if scan_key_active {
        return 10.0;
    }
    if config.enable_naked_eye_scanning {
        return config.naked_eye_scan_distance;
    }
    0.0
}

fn now_millis() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_millis() as u64)
}

fn field_guide_ray_aabb_distance(
    origin: [f64; 3],
    direction: [f64; 3],
    min: [f64; 3],
    max: [f64; 3],
    max_distance: f64,
) -> Option<f64> {
    let mut near = 0.0_f64;
    let mut far = max_distance;
    for axis in 0..3 {
        if direction[axis].abs() < 1.0e-12 {
            if origin[axis] < min[axis] || origin[axis] > max[axis] {
                return None;
            }
            continue;
        }
        let a = (min[axis] - origin[axis]) / direction[axis];
        let b = (max[axis] - origin[axis]) / direction[axis];
        near = near.max(a.min(b));
        far = far.min(a.max(b));
        if near > far {
            return None;
        }
    }
    (far >= 0.0 && near <= max_distance).then_some(near.max(0.0))
}

fn field_guide_category_xp(category: &str, config: &FieldGuideServerConfig) -> i32 {
    config
        .category_xp_amounts
        .get(category)
        .copied()
        .unwrap_or(config.xp_amount_on_scan)
}

fn field_guide_scan_ticks(config: &FieldGuideServerConfig) -> u32 {
    let speed = if config.scan_speed.is_finite() && config.scan_speed > 0.0 {
        config.scan_speed
    } else {
        FIELD_GUIDE_DEFAULT_SCAN_SPEED
    };
    (speed * 20.0).floor().max(1.0) as u32
}

/// Java `config/fieldguide-server.json` defaults (`ServerConfig.java`). Only the
/// keys that drive live gameplay are modelled; unknown keys are ignored on load.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub(crate) struct FieldGuideServerConfig {
    pub disable_scanning: bool,
    pub disable_obtain_unlocks: bool,
    pub disable_loot_display: bool,
    pub disable_biome_display: bool,
    pub disable_editing_descriptions: bool,
    pub disable_editing_names: bool,
    pub disable_variants: bool,
    pub keep_silhouette_when_unlocked: bool,
    pub unlock_all_variants: bool,
    pub enable_field_guide_item: bool,
    pub enable_lens_item: bool,
    pub require_item_to_open: bool,
    pub enable_copying_pages: bool,
    #[serde(default)]
    pub uncopyable_entries: Vec<String>,
    #[serde(default)]
    pub uncopyable_categories: Vec<String>,
    pub hide_tabs_until_unlocked: bool,
    pub enable_spyglass_scanning: bool,
    pub spyglass_scan_distance: f64,
    pub enable_spyglass_discovery: bool,
    pub enable_naked_eye_scanning: bool,
    pub naked_eye_scan_distance: f64,
    pub enable_naked_eye_discovery: bool,
    pub naked_eye_discovery_distance: f64,
    pub enable_field_guide_scanning: bool,
    pub field_guide_scan_distance: f64,
    pub enable_lens_scanning: bool,
    pub lens_scan_distance: f64,
    pub enable_lens_discovery: bool,
    pub lens_discovery_distance: f64,
    pub show_undiscovered_names: bool,
    pub hide_undiscovered_from_search: bool,
    pub scan_speed: f64,
    pub min_scan_hitbox_size: f64,
    pub grant_xp_on_scan: bool,
    pub xp_amount_on_scan: i32,
    #[serde(default)]
    pub category_xp_amounts: HashMap<String, i32>,
    #[serde(default)]
    pub global_scan_commands: Vec<String>,
    #[serde(default)]
    pub category_scan_commands: HashMap<String, Vec<String>>,
    #[serde(default)]
    pub entry_scan_commands: HashMap<String, Vec<String>>,
}

impl Default for FieldGuideServerConfig {
    fn default() -> Self {
        let mut category_xp_amounts = HashMap::new();
        category_xp_amounts.insert("fieldguide:bosses".to_owned(), 50);
        category_xp_amounts.insert("fieldguide:monsters".to_owned(), 7);
        category_xp_amounts.insert("fieldguide:animals".to_owned(), 5);
        category_xp_amounts.insert("fieldguide:plants".to_owned(), 2);
        Self {
            disable_scanning: false,
            disable_obtain_unlocks: false,
            disable_loot_display: false,
            disable_biome_display: false,
            disable_editing_descriptions: false,
            disable_editing_names: false,
            disable_variants: false,
            keep_silhouette_when_unlocked: false,
            unlock_all_variants: false,
            enable_field_guide_item: false,
            enable_lens_item: false,
            require_item_to_open: false,
            enable_copying_pages: true,
            uncopyable_entries: Vec::new(),
            uncopyable_categories: Vec::new(),
            hide_tabs_until_unlocked: false,
            enable_spyglass_scanning: true,
            spyglass_scan_distance: 64.0,
            enable_spyglass_discovery: false,
            enable_naked_eye_scanning: false,
            naked_eye_scan_distance: 10.0,
            enable_naked_eye_discovery: false,
            naked_eye_discovery_distance: 8.0,
            enable_field_guide_scanning: false,
            field_guide_scan_distance: 4.0,
            enable_lens_scanning: true,
            lens_scan_distance: 6.0,
            enable_lens_discovery: true,
            lens_discovery_distance: 24.0,
            show_undiscovered_names: false,
            hide_undiscovered_from_search: false,
            scan_speed: 1.0,
            min_scan_hitbox_size: 1.0,
            grant_xp_on_scan: true,
            xp_amount_on_scan: 5,
            category_xp_amounts,
            global_scan_commands: Vec::new(),
            category_scan_commands: HashMap::new(),
            entry_scan_commands: HashMap::new(),
        }
    }
}

/// Java `config/fieldguide-client.json` defaults (`ClientConfig.java`) for the
/// behaviors shared with Horizon's HUD: scan icon/sway sounds and overlay alpha.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub(crate) struct FieldGuideClientConfig {
    pub show_inventory_button: bool,
    pub inventory_button_x_offset: i32,
    pub inventory_button_y_offset: i32,
    pub show_pause_menu_button: bool,
    pub pause_button_x_offset: i32,
    pub pause_button_y_offset: i32,
    pub show_scan_icon: bool,
    pub scan_icon_y_offset: i32,
    pub scan_icon_x_offset: i32,
    pub play_scanning_sound: bool,
    pub play_unlock_sound: bool,
    pub show_out_of_range_overlay: bool,
    pub scan_overlay_alpha: f64,
    pub show_toasts: bool,
    pub show_unlock_date: bool,
    pub default_screen: String,
}

impl Default for FieldGuideClientConfig {
    fn default() -> Self {
        Self {
            show_inventory_button: true,
            inventory_button_x_offset: 126,
            inventory_button_y_offset: 61,
            show_pause_menu_button: true,
            pause_button_x_offset: 0,
            pause_button_y_offset: 0,
            show_scan_icon: true,
            scan_icon_y_offset: 2,
            scan_icon_x_offset: 30,
            play_scanning_sound: true,
            play_unlock_sound: true,
            show_out_of_range_overlay: true,
            scan_overlay_alpha: 0.5,
            show_toasts: true,
            show_unlock_date: true,
            default_screen: "last_opened_screen".to_owned(),
        }
    }
}

#[derive(Default)]
pub(crate) struct FieldGuideState {
    pub unlocked_entries: HashSet<String>,
    pub seen_entries: HashSet<String>,
    pub records: HashMap<String, FieldGuideEntryRecord>,
    pub scanning_target: Option<String>,
    pub scan_ticks: u32,
    pub scan_prev_ticks: u32,
    pub scan_fading_target: Option<String>,
    pub scan_fade_ticks: u32,
    pub scan_out_of_range: Option<String>,
    pub scan_key_ticks: u32,
    pub loaded: bool,
    pub config_loaded: bool,
    pub server_config: FieldGuideServerConfig,
    pub client_config: FieldGuideClientConfig,
    pub book_ui: Option<FieldGuideBookUi>,
    pub category_entries: HashMap<String, Vec<String>>,
    pub category_labels: HashMap<String, String>,
    pub category_icons: HashMap<String, String>,
    pub entry_redirects: HashMap<String, String>,
    pub entry_variants: HashMap<String, Vec<String>>,
    pub composite_entries: HashMap<String, String>,
    pub catalog_loaded: bool,
    pub last_unlock_time_ms: u64,
    pub last_unlocked_entry: Option<String>,
    pub last_opened_category: String,
}

/// Live client-side state updates mirroring Field Guide's `CustomPacketPayload` actions
/// (`ScanUnlockPacket`, `OpenGuidePacket`, `CopyPagePacket`, `MarkSeenPacket`,
/// `SyncCategoriesPacket`, `ProgressUpdatePacket`, `UpdateEntryDataPacket`,
/// `SyncConfigPacket`, `RequestLootPacket`, `SyncLootPacket`, `ExportContentPacket`).
enum FieldGuideAction {
    ScanUnlockPacket {
        entry_id: String,
        at: [f64; 3],
    },
    OpenGuidePacket {
        category: &'static str,
    },
    CopyPagePacket {
        entry_id: String,
        record: Option<FieldGuideEntryRecord>,
    },
    MarkSeenPacket {
        entry_id: String,
    },
    SyncCategoriesPacket {
        category: String,
    },
    ProgressUpdatePacket {
        boost: u32,
    },
    UpdateEntryDataPacket {
        entry_id: String,
    },
    SyncLootPacket {
        entry_id: String,
    },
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
    let is_block_type = if is_block { "block" } else { "entity" };
    let candidates = [
        format!("fieldguide.{is_block_type}.{dot_id}.description"),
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
    let (kind, raw) = if let Some(raw) = entry_id.strip_prefix("block:") {
        ("block", raw)
    } else if let Some(raw) = entry_id.strip_prefix("item:") {
        ("item", raw)
    } else if let Some(raw) = entry_id.strip_prefix("entity:") {
        ("entity", raw)
    } else {
        ("entity", entry_id)
    };
    let (ns, path) = raw.split_once(':').unwrap_or(("minecraft", raw));
    let dotted = path.replace('/', ".");
    let keys = [
        format!("fieldguide.name.{kind}.{ns}.{dotted}"),
        format!("fieldguide.name.{ns}.{dotted}"),
        format!("fieldguide.name.{entry_id}"),
        format!("{kind}.{ns}.{dotted}"),
    ];
    for key in keys {
        let translated = horizon_client::lang::get(&key);
        if !translated.is_empty() && translated != key {
            return translated;
        }
    }
    raw.rsplit(':').next().unwrap_or(raw).replace('_', " ")
}

// ---------------------------------------------------------------------------
// Live Game Hooks
// ---------------------------------------------------------------------------

impl Game<'_> {
    fn field_guide_journal_path(&self) -> Option<PathBuf> {
        let root = self.world_save_root();
        (!root.as_os_str().is_empty()).then(|| root.join("fieldguide_journal.json"))
    }

    /// Loads Field Guide's datapack categories once (Java `FieldGuideDatapackLoader.loadCategories`)
    /// from the merged data source: each `fieldguide/categories/*.json` gives its icon and
    /// content list; `auto_populate` strategies (`plants`, `trees`, `animals`, `monsters`,
    /// `tag:...`) are resolved against Horizon's live block/entity registries.
    fn load_field_guide_catalog(&mut self) {
        if self.field_guide.catalog_loaded {
            return;
        }
        self.field_guide.catalog_loaded = true;
        // Alex's Mobs compatibility: its Field Guide pack supplies multipart redirects
        // and variants; resolve these before catalogue lookup and journal persistence.
        for pack in self.pack.additional_data.iter() {
            for folder in [
                "fieldguide/redirects",
                "fieldguide/compat/alexsmobs/redirects",
                "fieldguide/variants",
                "fieldguide/compat/alexsmobs/variants",
            ] {
                for path in pack.list_folder(folder) {
                    let Some(raw) = pack.read(&path) else {
                        continue;
                    };
                    let Ok(json) = serde_json::from_slice::<serde_json::Value>(&raw) else {
                        continue;
                    };
                    if folder.ends_with("redirects") {
                        if let Some(entries) =
                            json.get("entries").and_then(|value| value.as_array())
                        {
                            for redirect in entries {
                                if let (Some(source), Some(target)) = (
                                    redirect.get("source").and_then(|value| value.as_str()),
                                    redirect.get("target").and_then(|value| value.as_str()),
                                ) {
                                    self.field_guide
                                        .entry_redirects
                                        .insert(source.to_owned(), target.to_owned());
                                }
                            }
                        }
                    } else if let Some(entries) =
                        json.get("entries").and_then(|value| value.as_array())
                    {
                        for entry in entries {
                            let Some(id) = entry.get("id").and_then(|value| value.as_str()) else {
                                continue;
                            };
                            let variants: Vec<String> = entry
                                .get("variants")
                                .and_then(|value| value.as_array())
                                .into_iter()
                                .flatten()
                                .filter_map(|variant| {
                                    variant
                                        .get("id")
                                        .and_then(|value| value.as_str())
                                        .map(str::to_owned)
                                })
                                .collect();
                            if !variants.is_empty() {
                                self.field_guide
                                    .entry_variants
                                    .insert(id.to_owned(), variants);
                            }
                        }
                    }
                }
            }
        }
        let data = self.pack.data_source.clone();
        let mut composite_files: Vec<(String, Vec<u8>)> = Vec::new();
        for pack in self.pack.additional_data.iter() {
            for path in pack.list_folder("fieldguide/composites") {
                if let Some(bytes) = pack.read(&path) {
                    composite_files.push((path, bytes));
                }
            }
        }
        for path in data.list("data/") {
            if path.contains("/fieldguide/composites/")
                && path.ends_with(".json")
                && let Ok(bytes) = data.read(&path)
            {
                composite_files.push((path, bytes));
            }
        }
        composite_files.sort_by(|a, b| a.0.cmp(&b.0));
        for (_path, raw) in composite_files {
            let Ok(json) = serde_json::from_slice::<serde_json::Value>(&raw) else {
                continue;
            };
            for composite in json
                .get("values")
                .and_then(|value| value.as_array())
                .into_iter()
                .flatten()
            {
                let Some(id) = composite.get("id").and_then(|value| value.as_str()) else {
                    continue;
                };
                let composite_id = format!("block:{id}");
                for component in composite
                    .get("components")
                    .and_then(|value| value.as_array())
                    .into_iter()
                    .flatten()
                    .filter_map(|value| value.as_str())
                {
                    // CompositeDefinition components point at member blocks; remember
                    // the composite entry whose display should answer that block.
                    self.field_guide
                        .composite_entries
                        .entry(component.to_owned())
                        .or_insert_with(|| composite_id.clone());
                }
                if let Some(display) = composite.get("display").and_then(|value| value.as_str()) {
                    self.field_guide
                        .composite_entries
                        .entry(display.to_owned())
                        .or_insert(composite_id);
                }
            }
        }
        let mut files: Vec<(String, Vec<u8>)> = Vec::new();
        for pack in self.pack.additional_data.iter() {
            for path in pack.list_folder("fieldguide/categories") {
                if let Some(bytes) = pack.read(&path) {
                    files.push((path, bytes));
                }
            }
        }
        for path in data.list("data/") {
            if path.contains("/fieldguide/categories/")
                && path.ends_with(".json")
                && let Ok(bytes) = data.read(&path)
            {
                files.push((path, bytes));
            }
        }
        files.sort_by(|a, b| a.0.cmp(&b.0));
        for (path, raw) in files {
            let Ok(json) = serde_json::from_slice::<serde_json::Value>(&raw) else {
                continue;
            };
            let file_name = path.rsplit('/').next().unwrap_or("");
            let ns = path.split('/').nth(1).unwrap_or("fieldguide");
            let category_id = json
                .get("target_category")
                .and_then(|v| v.as_str())
                .map(str::to_owned)
                .unwrap_or_else(|| {
                    let id_path = path
                        .rsplit_once("/fieldguide/categories/")
                        .map(|(_, tail)| tail.trim_end_matches(".json"))
                        .unwrap_or(file_name);
                    format!("{ns}:{id_path}")
                });
            if json
                .get("hidden")
                .and_then(|v| v.as_bool())
                .unwrap_or(false)
            {
                self.field_guide.category_entries.remove(&category_id);
                continue;
            }
            if json
                .get("replace")
                .and_then(|v| v.as_bool())
                .unwrap_or(false)
            {
                self.field_guide.category_entries.remove(&category_id);
            }
            if json
                .get("icon")
                .and_then(|v| v.as_str())
                .is_some_and(|s| !s.is_empty())
            {
                self.field_guide.category_icons.insert(
                    category_id.clone(),
                    json.get("icon")
                        .and_then(|v| v.as_str())
                        .unwrap_or("")
                        .to_owned(),
                );
            }
            let label_key = format!("category.{ns}.{}", category_id.replace(':', "."));
            let label = horizon_client::lang::get(&label_key);
            if !label.is_empty() && label != label_key {
                self.field_guide
                    .category_labels
                    .insert(category_id.clone(), label);
            }
            let mut entries = Vec::new();
            if let Some(contents) = json.get("contents").and_then(|v| v.as_array()) {
                for item in contents {
                    match item.get("type").and_then(|v| v.as_str()).unwrap_or("") {
                        "entry" | "virtual_entry" | "nbt_entry" => {
                            if let Some(raw_id) = item.get("id").and_then(|v| v.as_str()) {
                                let id = self.field_guide_id_for_raw(raw_id, &category_id);
                                if !entries.contains(&id) {
                                    entries.push(id);
                                }
                            }
                        }
                        "auto_populate" => {
                            let strategy =
                                item.get("strategy").and_then(|v| v.as_str()).unwrap_or("");
                            self.populate_field_guide_strategy_into(&mut entries, strategy);
                        }
                        _ => {}
                    }
                }
            }
            let dest = self
                .field_guide
                .category_entries
                .entry(category_id.clone())
                .or_default();
            for id in entries {
                if !dest.contains(&id) {
                    dest.push(id);
                }
            }
        }
        // CompositeDefinition members and display targets resolve to the composite's
        // own Field Guide entry, not to the raw log/leaf/huge-mushroom member.
        let category_ids: Vec<String> = self.field_guide.category_entries.keys().cloned().collect();
        for category in category_ids {
            let existing = self
                .field_guide
                .category_entries
                .get(&category)
                .cloned()
                .unwrap_or_default();
            let mut composites = Vec::new();
            for entry in &existing {
                let raw = entry
                    .strip_prefix("block:")
                    .or_else(|| entry.strip_prefix("item:"))
                    .or_else(|| entry.strip_prefix("entity:"))
                    .unwrap_or(entry);
                if let Some(composite) = self.field_guide.composite_entries.get(raw) {
                    composites.push(composite.clone());
                }
            }
            if let Some(entries) = self.field_guide.category_entries.get_mut(&category) {
                for composite in composites {
                    if !entries.contains(&composite) {
                        entries.push(composite);
                    }
                }
            }
        }
        // Keep the deterministic built-in order for the vanilla categories when data
        // packs are absent (tests and minimal packs): intro, animals, monsters, plants, bosses.
        let order = [
            "fieldguide:intro",
            "fieldguide:animals",
            "fieldguide:monsters",
            "fieldguide:plants",
            "fieldguide:bosses",
        ];
        for &id in &order {
            self.field_guide
                .category_entries
                .entry(id.to_owned())
                .or_default();
        }
    }

    fn field_guide_datapack_tag_members(&self, registry: &str, tag_id: &str) -> Vec<String> {
        let (namespace, tag_path) = tag_id.split_once(':').unwrap_or(("minecraft", tag_id));
        let mut members = Vec::new();
        match registry {
            "block" => {
                members.extend(
                    self.res
                        .items()
                        .block_tags
                        .get(tag_id)
                        .into_iter()
                        .flatten()
                        .cloned(),
                );
            }
            "item" => {
                members.extend(
                    self.res
                        .items()
                        .item_tags
                        .get(tag_id)
                        .into_iter()
                        .flatten()
                        .cloned(),
                );
            }
            "entity_type" => {
                members.extend(
                    self.res
                        .mob_data()
                        .entity_tags
                        .get(tag_id)
                        .into_iter()
                        .flatten()
                        .cloned(),
                );
            }
            _ => return members,
        }
        let expected_suffix = format!("/tags/{registry}/{tag_path}.json");
        for pack in self.pack.additional_data.iter() {
            for path in pack.list_folder(&format!("tags/{registry}")) {
                let Some(ns) = path.split('/').nth(1) else {
                    continue;
                };
                if ns != namespace || !path.ends_with(&expected_suffix) {
                    continue;
                }
                let Some(raw) = pack.read(&path) else {
                    continue;
                };
                let Ok(json) = serde_json::from_slice::<serde_json::Value>(&raw) else {
                    continue;
                };
                if json["replace"].as_bool().unwrap_or(false) {
                    members.clear();
                }
                let Some(values) = json["values"].as_array() else {
                    continue;
                };
                for value in values {
                    let value = value
                        .as_str()
                        .or_else(|| value.get("id").and_then(|id| id.as_str()))
                        .unwrap_or("");
                    if let Some(nested) = value.strip_prefix('#') {
                        let nested_members = match registry {
                            "block" => self.res.items().block_tags.get(nested),
                            "item" => self.res.items().item_tags.get(nested),
                            "entity_type" => self.res.mob_data().entity_tags.get(nested),
                            _ => None,
                        };
                        if let Some(nested_members) = nested_members {
                            members.extend(nested_members.iter().cloned());
                        }
                    } else if !value.is_empty() {
                        members.push(value.to_owned());
                    }
                }
            }
        }
        members.sort();
        members.dedup();
        members
    }

    fn populate_field_guide_strategy_into(&self, entries: &mut Vec<String>, strategy: &str) {
        let push = |entries: &mut Vec<String>, id: String| {
            if !entries.contains(&id) {
                entries.push(id);
            }
        };
        if let Some(tag) = strategy.strip_prefix("tag:") {
            let tag = if tag.contains(':') {
                tag.to_owned()
            } else {
                format!("fieldguide:{tag}")
            };
            for id in self.field_guide_datapack_tag_members("block", &tag) {
                push(entries, format!("block:{id}"));
            }
            for id in self.field_guide_datapack_tag_members("item", &tag) {
                push(entries, format!("item:{id}"));
            }
            for id in self.field_guide_datapack_tag_members("entity_type", &tag) {
                push(entries, id);
            }
            return;
        }
        match strategy {
            "plants" | "mod_plants" => {
                let mut names: Vec<String> = self
                    .res
                    .items()
                    .block_tags
                    .get("minecraft:flowers")
                    .into_iter()
                    .flatten()
                    .chain(
                        self.res
                            .items()
                            .block_tags
                            .get("minecraft:crops")
                            .into_iter()
                            .flatten(),
                    )
                    .chain(
                        self.res
                            .items()
                            .block_tags
                            .get("minecraft:corals")
                            .into_iter()
                            .flatten(),
                    )
                    .cloned()
                    .collect();
                names.extend(self.field_guide_datapack_tag_members("block", "fieldguide:plants"));
                names.sort();
                names.dedup();
                for name in names {
                    push(entries, format!("block:{name}"));
                }
            }
            "trees" | "mod_trees" => {
                let mut saplings: Vec<String> = self
                    .res
                    .items()
                    .block_tags
                    .get("minecraft:saplings")
                    .into_iter()
                    .flatten()
                    .cloned()
                    .collect();
                saplings.sort();
                saplings.dedup();
                for name in saplings {
                    push(entries, format!("block:{name}"));
                }
            }
            "animals" | "monsters" | "mod_entities" => {
                let bosses = self
                    .res
                    .mob_data()
                    .entity_tags
                    .get("fieldguide:bosses")
                    .cloned()
                    .unwrap_or_default();
                let blacklisted = self
                    .res
                    .mob_data()
                    .entity_tags
                    .get("fieldguide:blacklisted")
                    .cloned()
                    .unwrap_or_default();
                let mut ids: Vec<String> = self
                    .res
                    .mob_types()
                    .keys()
                    .map(|k| k.to_string())
                    .filter(|id| !bosses.contains(id) && !blacklisted.contains(id))
                    .filter(|id| {
                        let category = self
                            .res
                            .mob_types()
                            .get(id)
                            .map(|kind| kind.category.as_str())
                            .unwrap_or("");
                        match strategy {
                            "monsters" => {
                                category == "monster"
                                    || (category != "creature"
                                        && horizon_client::mobs::citadel::java_entity_facts::java_is_monster(id))
                            }
                            "animals" => category != "monster" && category != "misc",
                            _ => true,
                        }
                    })
                    .collect();
                ids.sort();
                for id in ids {
                    push(entries, id);
                }
            }
            _ => {}
        }
    }

    pub(crate) fn ensure_field_guide_loaded(&mut self) {
        if !self.field_guide.config_loaded {
            self.field_guide.config_loaded = true;
            let dir = Self::game_dir().join("config");
            for (file_name, defaults) in [
                (
                    "fieldguide-server.json",
                    serde_json::to_value(FieldGuideServerConfig::default()).ok(),
                ),
                (
                    "fieldguide-client.json",
                    serde_json::to_value(FieldGuideClientConfig::default()).ok(),
                ),
            ] {
                let path = dir.join(file_name);
                let parsed = std::fs::read_to_string(&path)
                    .ok()
                    .and_then(|raw| serde_json::from_str::<serde_json::Value>(&raw).ok());
                let value = parsed.or(defaults);
                if !cfg!(test)
                    && !path.exists()
                    && let Some(value) = &value
                {
                    let _ = std::fs::create_dir_all(&dir);
                    if let Ok(json) = serde_json::to_string_pretty(value) {
                        let _ = std::fs::write(&path, json);
                    }
                }
                if file_name == "fieldguide-server.json" {
                    if let Some(cfg) = value.as_ref().and_then(|value| {
                        serde_json::from_value::<FieldGuideServerConfig>(value.clone()).ok()
                    }) {
                        self.field_guide.server_config = cfg;
                    }
                } else if let Some(cfg) = value.as_ref().and_then(|value| {
                    serde_json::from_value::<FieldGuideClientConfig>(value.clone()).ok()
                }) {
                    self.field_guide.client_config = cfg;
                }
            }
        }
        if !self.field_guide.catalog_loaded {
            self.load_field_guide_catalog();
        }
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
            self.field_guide
                .unlocked_entries
                .extend(saved.unlocked_entries);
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
        let mut unlocked_entries: Vec<String> =
            self.field_guide.unlocked_entries.iter().cloned().collect();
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
        // `InventoryMixin#add`/`setItem` (`EntryUnlockData.UnlockTrigger.OBTAIN`): item
        // entries unlock when the player holds them; spawn eggs also unlock their mob's
        // entity entry, and `disableObtainUnlocks` suppresses the whole trigger.
        if self.world.game_time % 30 == 0
            && self.remote.is_none()
            && !self.field_guide.server_config.disable_obtain_unlocks
        {
            let mut newly_obtained: Vec<String> = Vec::new();
            for stack in self.inventory.iter().flatten().chain(self.offhand.iter()) {
                let id = &*stack.item;
                let eid = format!("item:{id}");
                if self.field_guide_catalog_contains(&eid)
                    && self.res.items().items.contains_key(id)
                    && !self.field_guide.unlocked_entries.contains(&eid)
                    && !newly_obtained.contains(&eid)
                {
                    newly_obtained.push(eid);
                }
                if let Some((ns, rest)) = id.split_once(':') {
                    let mob_id = if let Some(m) = rest.strip_prefix("spawn_egg_") {
                        Some(format!("{ns}:{m}"))
                    } else if let Some(m) = rest.strip_suffix("_spawn_egg") {
                        Some(format!("{ns}:{m}"))
                    } else {
                        None
                    };
                    if let Some(eid) = mob_id
                        && self.field_guide_catalog_contains(&eid)
                        && self.res.mob_types().contains_key(&eid)
                        && !self.field_guide.unlocked_entries.contains(&eid)
                        && !newly_obtained.contains(&eid)
                    {
                        newly_obtained.push(eid);
                    }
                }
            }
            if !newly_obtained.is_empty() {
                let at = self.eye_position().unwrap_or([0.0, 0.0, 0.0]);
                for eid in newly_obtained.into_iter().take(4) {
                    self.apply_field_guide_action(FieldGuideAction::ScanUnlockPacket {
                        entry_id: eid,
                        at,
                    });
                }
            }
        }
        if self.field_guide.scan_key_ticks > 0 {
            self.field_guide.scan_key_ticks -= 1;
        }
        if self.field_guide.scan_fade_ticks > 0 {
            self.field_guide.scan_fade_ticks -= 1;
            if self.field_guide.scan_fade_ticks == 0 {
                self.field_guide.scan_fading_target = None;
            }
        }
        // Exact Java `ServerConfig.java` / `FieldGuideScanManager.getScanDistance`:
        // `spyglassScanDistance = 64.0`, `lensDiscoveryDistance = 24.0` (`lensScanDistance = 6.0`),
        // `nakedEyeScanDistance = 10.0` (`fieldGuideScanDistance = 4.0`).
        let main_item = self.held().map(|s| &*s.item).unwrap_or("");
        let off_item = self.offhand.as_ref().map(|s| &*s.item).unwrap_or("");
        let lens_tag = self.res.items().item_tags.get("fieldguide:lenses");
        let is_lens = |item: &str| {
            item == "fieldguide:lens" || lens_tag.is_some_and(|set| set.contains(item))
        };
        let held_lens = is_lens(main_item) || is_lens(off_item);
        let worn_lens = self
            .curios
            .slots
            .iter()
            .flatten()
            .chain(self.armor.iter().flatten())
            .any(|s| is_lens(&s.item));
        let held_guide =
            main_item == "fieldguide:field_guide" || off_item == "fieldguide:field_guide";
        let scan_dist = field_guide_scan_distance(
            self.scoping(),
            held_lens,
            worn_lens,
            held_guide,
            self.right,
            self.field_guide.scan_key_ticks > 0,
            &self.field_guide.server_config,
        );
        if self.field_guide.server_config.disable_scanning
            || scan_dist <= 0.0
            || self.screen != crate::game::Screen::Playing
        {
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
        let mut aimed: Option<(String, f64)> = None;
        let mut best_target_distance = 256.0_f64;
        for m in &self.mobs {
            if !m.alive() || m.removed {
                continue;
            }
            let width = m.kind.width.max(0.0);
            let height = m.kind.height.max(0.0);
            let min_hitbox = self.field_guide.server_config.min_scan_hitbox_size.max(0.0);
            let pad_x = (min_hitbox - width).max(0.0) * 0.5;
            let pad_y = (min_hitbox - height).max(0.0) * 0.5;
            let distance = field_guide_ray_aabb_distance(
                eye,
                dir,
                [
                    m.position.x - width * 0.5 - pad_x,
                    m.position.y - pad_y,
                    m.position.z - width * 0.5 - pad_x,
                ],
                [
                    m.position.x + width * 0.5 + pad_x,
                    m.position.y + height + pad_y,
                    m.position.z + width * 0.5 + pad_x,
                ],
                best_target_distance,
            );
            if let Some(distance) = distance {
                best_target_distance = distance;
                aimed = Some((m.kind.id.clone(), distance));
            }
        }
        // Java raytraces the nearest entity and block together, so a block in front
        // occludes the mob. Horizon's block scan only sees non-air blocks; keep the
        // visible block over a farther entity when the ray meets it first.
        let facts = self.res.facts();
        for step in 1..=48 {
            let d = f64::from(step) * 0.5;
            if aimed.is_some() && d >= best_target_distance {
                break;
            }
            let bx = (eye[0] + dir[0] * d).floor() as i32;
            let by = (eye[1] + dir[1] * d).floor() as i32;
            let bz = (eye[2] + dir[2] * d).floor() as i32;
            let st = self.world.block(bx, by, bz);
            if !facts.is_air(st) {
                let bname: &str = &facts.get(st).name;
                if !bname.is_empty() && bname != "minecraft:air" {
                    aimed = Some((format!("block:{bname}"), d));
                }
                break;
            }
        }

        let Some((raw_target, hit_distance)) = aimed else {
            self.field_guide.scan_out_of_range = None;
            if self.field_guide.scan_ticks > 0 {
                self.field_guide.scan_prev_ticks = self.field_guide.scan_ticks;
                self.field_guide.scan_ticks = self.field_guide.scan_ticks.saturating_sub(2);
                if self.field_guide.scan_ticks == 0 {
                    if let Some(prev) = self.field_guide.scanning_target.take() {
                        self.field_guide.scan_fading_target = Some(prev);
                        self.field_guide.scan_fade_ticks = 10;
                    }
                }
            } else {
                self.field_guide.scanning_target = None;
            }
            return;
        };
        let target =
            self.field_guide_resolve_composite(&self.field_guide_resolve_redirect(&raw_target));
        if self.field_guide.scanning_target.as_deref() != Some(target.as_str()) {
            self.field_guide.scan_prev_ticks = self.field_guide.scan_ticks;
            self.field_guide.scan_ticks = self.field_guide.scan_ticks.saturating_sub(2);
        }
        if !self.field_guide_catalog_contains(&target) {
            self.field_guide.scan_out_of_range = None;
            self.field_guide.scanning_target = None;
            self.field_guide.scan_ticks = 0;
            return;
        }
        if hit_distance > scan_dist {
            self.field_guide.scan_out_of_range = Some(target);
            self.field_guide.scanning_target = None;
            self.field_guide.scan_ticks = 0;
            return;
        }
        self.field_guide.scan_out_of_range = None;
        if self.field_guide.unlocked_entries.contains(&target)
            || self.field_guide.server_config.disable_scanning
        {
            self.field_guide.scanning_target = None;
            self.field_guide.scan_ticks = 0;
            return;
        }
        let scan_speed_ticks = field_guide_scan_ticks(&self.field_guide.server_config);
        if self.field_guide.scanning_target.as_deref() != Some(target.as_str()) {
            self.field_guide.scanning_target = Some(target);
            self.field_guide.scan_prev_ticks = 0;
            self.field_guide.scan_ticks = 1;
            if self.field_guide.client_config.play_scanning_sound {
                self.emit_sound("minecraft:entity.villager.work_cartographer", eye, 0.4, 1.0);
            }
            return;
        }
        self.field_guide.scan_prev_ticks = self.field_guide.scan_ticks;
        self.field_guide.scan_ticks = self.field_guide.scan_ticks.saturating_add(1);
        if self.field_guide.scan_ticks >= scan_speed_ticks {
            if let Some(done) = self.field_guide.scanning_target.take() {
                self.field_guide.scan_fading_target = Some(done.clone());
                self.field_guide.scan_fade_ticks = 10;
                self.apply_field_guide_action(FieldGuideAction::ScanUnlockPacket {
                    entry_id: done,
                    at: eye,
                });
            }
            self.field_guide.scan_ticks = 0;
        }
    }

    fn run_field_guide_scan_commands(&mut self, entry_id: &str, category: &str) {
        let cfg = self.field_guide.server_config.clone();
        let mut commands = cfg.global_scan_commands.clone();
        let raw = entry_id
            .strip_prefix("block:")
            .or_else(|| entry_id.strip_prefix("entity:"))
            .unwrap_or(entry_id);
        for key in [
            entry_id.to_owned(),
            raw.to_owned(),
            format!("block:{}", raw.replace(':', "/")),
            format!("entity:{}", raw.replace(':', "/")),
        ] {
            if let Some(extra) = cfg.entry_scan_commands.get(&key) {
                commands.extend(extra.iter().cloned());
            }
        }
        if let Some(extra) = cfg.category_scan_commands.get(category) {
            commands.extend(extra.iter().cloned());
        }
        for line in commands {
            self.run_command_quietly(line.trim_start_matches('/'));
        }
    }

    fn apply_field_guide_action(&mut self, action: FieldGuideAction) {
        match action {
            FieldGuideAction::ScanUnlockPacket { entry_id, at } => {
                if self.field_guide.unlocked_entries.insert(entry_id.clone()) {
                    let now_secs = std::time::SystemTime::now()
                        .duration_since(std::time::UNIX_EPOCH)
                        .map_or(0, |d| d.as_secs());
                    let cat = self.field_guide_category_for_entry(&entry_id);
                    let is_boss = cat == "fieldguide:bosses";
                    let raw_id = entry_id
                        .strip_prefix("block:")
                        .or_else(|| entry_id.strip_prefix("item:"))
                        .or_else(|| entry_id.strip_prefix("entity:"))
                        .unwrap_or(&entry_id);
                    let variants = self
                        .field_guide
                        .entry_variants
                        .get(&entry_id)
                        .or_else(|| self.field_guide.entry_variants.get(raw_id))
                        .cloned()
                        .unwrap_or_else(|| vec!["default".to_owned()]);
                    self.field_guide
                        .records
                        .entry(entry_id.clone())
                        .or_insert_with(|| FieldGuideEntryRecord {
                            entry_name: field_guide_localized_name(&entry_id),
                            discovery_time: now_secs,
                            discovery_game_time: self.world.day_time,
                            author: self.options.player_name().to_owned(),
                            custom_name: None,
                            custom_description: None,
                            photograph: None,
                            variants,
                            custom_variant_names: HashMap::new(),
                            custom_variant_descriptions: HashMap::new(),
                            drop_chance: if is_boss { 1.0 } else { 0.5 },
                            min_drop: 1,
                            max_drop: if is_boss { 3 } else { 2 },
                            drops: Vec::new(),
                        });
                    self.save_field_guide_journal();
                    if self.field_guide.server_config.grant_xp_on_scan {
                        self.give_experience_points(field_guide_category_xp(
                            &cat,
                            &self.field_guide.server_config,
                        ));
                    }
                    self.run_field_guide_scan_commands(&entry_id, &cat);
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
                        c["entry"].as_str().is_none_or(|want| want == fg_adv_entry)
                    });
                    let cat_unlocked = self
                        .field_guide
                        .unlocked_entries
                        .iter()
                        .filter(|id| self.field_guide_category_for_entry(id) == cat)
                        .count();
                    if cat_unlocked >= 10 {
                        self.trigger_mod_advancement_with("fieldguide:category_completed", |c| {
                            c["category"].as_str() == Some(cat.as_str())
                        });
                    }
                    let label = field_guide_localized_name(&entry_id);
                    self.send_overlay_message(horizon_client::text::Text::literal(format!(
                        "+ {label}"
                    )));
                    if self.field_guide.client_config.play_unlock_sound {
                        self.emit_sound("minecraft:ui.toast.challenge_complete", at, 0.6, 1.15);
                    }
                    self.field_guide.last_unlock_time_ms = now_millis();
                    self.field_guide.last_unlocked_entry = Some(entry_id);
                }
            }
            FieldGuideAction::OpenGuidePacket { category } => {
                self.ensure_field_guide_loaded();
                let has_book = self
                    .inventory
                    .iter()
                    .flatten()
                    .chain(self.offhand.iter())
                    .any(|stack| &*stack.item == "fieldguide:field_guide");
                if self.field_guide.server_config.require_item_to_open && !has_book {
                    return;
                }
                self.relics.ui.open_item = None;
                self.relics.ui.research = None;
                let recent = self.field_guide.last_unlocked_entry.clone().filter(|_| {
                    now_millis().saturating_sub(self.field_guide.last_unlock_time_ms) < 5_000
                });
                let requested_category = if category == "fieldguide:intro"
                    && self.field_guide.client_config.default_screen == "last_opened_category"
                    && !self.field_guide.last_opened_category.is_empty()
                {
                    self.field_guide.last_opened_category.as_str()
                } else {
                    category
                };
                let selected_category = recent
                    .as_deref()
                    .map(|entry| self.field_guide_category_for_entry(entry))
                    .unwrap_or_else(|| requested_category.to_owned());
                self.field_guide.book_ui = Some(FieldGuideBookUi {
                    selected_category,
                    selected_entry: recent,
                    filter_mod_only: false,
                    variant_idx: 0,
                    page: 0,
                });
                if matches!(
                    self.screen,
                    crate::game::Screen::Playing | crate::game::Screen::Paused
                ) {
                    self.set_screen(crate::game::Screen::Inventory);
                }
                self.emit_sound("minecraft:item.book.page_turn", [0.0, 0.0, 0.0], 0.7, 1.0);
            }
            FieldGuideAction::CopyPagePacket { entry_id, record } => {
                let at = self.eye_position().unwrap_or([0.0, 0.0, 0.0]);
                if entry_id != "fieldguide:intro" && !entry_id.is_empty() {
                    self.apply_field_guide_action(FieldGuideAction::ScanUnlockPacket {
                        entry_id: entry_id.clone(),
                        at,
                    });
                    if let Some(record) = record {
                        self.field_guide.records.insert(entry_id.clone(), record);
                        self.save_field_guide_journal();
                    }
                    self.apply_field_guide_action(FieldGuideAction::SyncLootPacket {
                        entry_id: entry_id.clone(),
                    });
                    self.field_guide.book_ui = Some(FieldGuideBookUi {
                        selected_category: self.field_guide_category_for_entry(&entry_id),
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
                self.field_guide.last_opened_category = category.clone();
                if let Some(ui_state) = self.field_guide.book_ui.as_mut() {
                    ui_state.selected_category = category.to_owned();
                    ui_state.selected_entry = None;
                    ui_state.page = 0;
                }
                let to_mark: Vec<String> = self
                    .field_guide
                    .unlocked_entries
                    .iter()
                    .filter(|e| {
                        category == "fieldguide:intro"
                            || self.field_guide_category_for_entry(e) == category
                    })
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
                    let mut list: Vec<String> =
                        self.field_guide.unlocked_entries.iter().cloned().collect();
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
        self.ensure_field_guide_loaded();
        let is_food = self
            .res
            .items()
            .items
            .get(item_id)
            .is_some_and(|info| info.food.is_some());
        let in_eat_tag = self
            .res
            .items()
            .item_tags
            .get("fieldguide:eat_to_unlock")
            .is_some_and(|items| items.contains(item_id));
        if !is_food && !in_eat_tag {
            return;
        }
        let entry_id = format!("item:{item_id}");
        if !self.field_guide_catalog_contains(&entry_id) {
            return;
        }
        if !self.field_guide.unlocked_entries.contains(&entry_id) {
            let at = self.eye_position().unwrap_or([0.0, 0.0, 0.0]);
            self.apply_field_guide_action(FieldGuideAction::ScanUnlockPacket { entry_id, at });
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
                self.ensure_field_guide_loaded();
                if !self.field_guide.server_config.enable_field_guide_item {
                    return false;
                }
                self.apply_field_guide_action(FieldGuideAction::OpenGuidePacket {
                    category: "fieldguide:intro",
                });
                true
            }
            "fieldguide:page" => {
                let stack_data = self.held().and_then(|s| s.custom_data());
                let bound_entry = stack_data
                    .and_then(|c| c.get(&horizon_core::nbt::JavaString::from("entry_id")))
                    .and_then(|t| match t {
                        horizon_core::nbt::Tag::String(s) => Some(s.to_string_lossy()),
                        _ => None,
                    })
                    .unwrap_or_else(|| "fieldguide:intro".to_owned());
                let record = stack_data
                    .and_then(|c| c.get(&horizon_core::nbt::JavaString::from("record_json")))
                    .and_then(|t| match t {
                        horizon_core::nbt::Tag::String(s) => {
                            serde_json::from_str::<FieldGuideEntryRecord>(&s.to_string_lossy()).ok()
                        }
                        _ => None,
                    });
                if bound_entry != "fieldguide:intro" && !self.creative {
                    self.consume_held();
                }
                self.apply_field_guide_action(FieldGuideAction::CopyPagePacket {
                    entry_id: bound_entry,
                    record,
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
                    let all_mobs: Vec<String> =
                        self.res.mob_types().keys().map(|k| k.to_string()).collect();
                    let count = all_mobs.len();
                    for id in all_mobs {
                        self.field_guide.unlocked_entries.insert(id.clone());
                        self.apply_field_guide_action(FieldGuideAction::UpdateEntryDataPacket {
                            entry_id: id,
                        });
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
        let scanning = self.field_guide.scanning_target.as_deref();
        let out_of_range = scanning
            .is_none()
            .then_some(self.field_guide.scan_out_of_range.as_deref())
            .flatten();
        let fading = scanning
            .is_none()
            .then_some(self.field_guide.scan_fading_target.as_deref())
            .flatten();
        let Some(target) = scanning.or(fading).or(out_of_range) else {
            return;
        };
        let is_out = scanning.is_none() && fading.is_none();
        let frac = if is_out {
            1.0
        } else if scanning.is_some() {
            let scan_speed =
                (self.field_guide.server_config.scan_speed.max(0.01) * 20.0).max(1.0) as f32;
            (self.field_guide.scan_ticks as f32 / scan_speed).clamp(0.0, 1.0)
        } else {
            (self.field_guide.scan_fade_ticks as f32 / 10.0).clamp(0.0, 1.0)
        };
        if frac <= 0.0 {
            return;
        }
        let icon_size = 32.0_f32;
        let x_off = self.field_guide.client_config.scan_icon_x_offset as f32;
        let y_off = self.field_guide.client_config.scan_icon_y_offset as f32;
        let icon_x = ((batch.width - icon_size) * 0.5 + x_off).floor();
        let icon_y = ((batch.height - icon_size) * 0.5 - y_off).floor();
        let frame = if is_out {
            5
        } else if fading.is_some() {
            4
        } else {
            ((frac * 4.0).floor() as i32).clamp(0, 3)
        };
        if self.field_guide.client_config.show_scan_icon
            && let Some(scan_sprite) = self
                .gui
                .atlas
                .sprites
                .get("fieldguide:gui/scanning")
                .copied()
        {
            let sub = fg_sub_uv(
                scan_sprite,
                0.0,
                frame as f32 * 32.0,
                icon_size,
                icon_size,
                32.0,
                192.0,
            );
            batch.rect_uv(icon_x, icon_y, icon_size, icon_size, sub, u32::MAX);
        }
        let base_color = if is_out {
            rgba(255, 40, 32, ((frac * 0.8).max(0.4) * 255.0) as u8)
        } else {
            let alpha = (self
                .field_guide
                .client_config
                .scan_overlay_alpha
                .clamp(0.0, 1.0) as f32
                * frac
                * 255.0) as u8;
            rgba(249, 238, 208, alpha)
        };
        let cx = (batch.width / 2.0).floor() - 36.0;
        let cy = (batch.height / 2.0).floor() + 14.0;
        let label = field_guide_localized_name(target);
        let tw = HudBatch::text_width(atlas, &label);
        batch.text(
            atlas,
            &label,
            ((batch.width - tw) * 0.5).floor(),
            cy - 11.0,
            base_color,
            true,
        );
        if scanning.is_some() {
            batch.fill(atlas, cx, cy, 72.0, 5.0, rgba(20, 24, 28, 210));
            batch.fill(
                atlas,
                cx + 1.0,
                cy + 1.0,
                70.0 * frac,
                3.0,
                ModRenderTypes::scan_highlight_color(frac, target.starts_with("block:")),
            );
        }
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
    (
        "fieldguide:intro",
        "gui.fieldguide.main.default",
        "fieldguide:gui/icons/info",
    ),
    (
        "fieldguide:animals",
        "category.fieldguide.fieldguide.animals",
        "fieldguide:gui/icons/cow",
    ),
    (
        "fieldguide:monsters",
        "category.fieldguide.fieldguide.monsters",
        "fieldguide:gui/icons/creeper",
    ),
    (
        "fieldguide:plants",
        "category.fieldguide.fieldguide.plants",
        "fieldguide:gui/icons/azalea",
    ),
    (
        "fieldguide:bosses",
        "category.fieldguide.fieldguide.bosses",
        "fieldguide:gui/icons/wither",
    ),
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
    fn field_guide_id_for_raw(&self, raw: &str, category: &str) -> String {
        if raw.starts_with("entity:") || raw.starts_with("block:") || raw.starts_with("item:") {
            return raw.to_owned();
        }
        if category == "fieldguide:plants"
            || self
                .res
                .facts()
                .states
                .iter()
                .any(|state| state.name.as_ref() == raw)
        {
            return format!("block:{raw}");
        }
        if self.res.mob_types().contains_key(raw) {
            return raw.to_owned();
        }
        if self.res.items().items.contains_key(raw) {
            return format!("item:{raw}");
        }
        raw.to_owned()
    }

    fn field_guide_resolve_composite(&self, raw: &str) -> String {
        if raw.starts_with("fieldguide:") {
            return raw.to_owned();
        }
        let block = raw
            .strip_prefix("block:")
            .or_else(|| raw.strip_prefix("entity:"))
            .or_else(|| raw.strip_prefix("item:"))
            .unwrap_or(raw);
        if let Some(composite) = self
            .field_guide
            .composite_entries
            .get(raw)
            .or_else(|| self.field_guide.composite_entries.get(block))
        {
            if composite.starts_with("fieldguide:") {
                return composite.clone();
            }
            return format!("block:{composite}");
        }
        raw.to_owned()
    }

    fn field_guide_resolve_redirect(&self, entry_id: &str) -> String {
        // Field Guide ships an Alex's Mobs compatibility redirect/variant pack. Resolve
        // its multipart sub-entities before catalogue lookup and journal persistence.
        let alexsmobs_compat = entry_id.starts_with("alexsmobs:");
        let direct_redirect = self.field_guide.entry_redirects.get(entry_id);
        let raw_redirect = entry_id
            .strip_prefix("block:")
            .or_else(|| entry_id.strip_prefix("item:"))
            .or_else(|| entry_id.strip_prefix("entity:"))
            .and_then(|raw| self.field_guide.entry_redirects.get(raw));
        if alexsmobs_compat {
            return direct_redirect
                .or(raw_redirect)
                .cloned()
                .unwrap_or_else(|| entry_id.to_owned());
        }
        direct_redirect
            .or(raw_redirect)
            .cloned()
            .unwrap_or_else(|| entry_id.to_owned())
    }

    fn field_guide_catalog_contains(&self, entry_id: &str) -> bool {
        let redirected = self.field_guide_resolve_redirect(entry_id);
        self.field_guide.category_entries.values().any(|entries| {
            entries.iter().any(|entry| {
                entry == &redirected
                    || entry == entry_id
                    || entry.strip_prefix("entity:") == Some(entry_id)
                    || entry.strip_prefix("block:") == Some(entry_id)
                    || entry.strip_prefix("item:") == Some(entry_id)
                    || entry.strip_prefix("block:") == Some(redirected.as_str())
                    || entry.strip_prefix("item:") == Some(redirected.as_str())
            })
        })
    }

    fn field_guide_category_for_entry(&self, entry_id: &str) -> String {
        let redirected = self.field_guide_resolve_redirect(entry_id);
        for (category, entries) in &self.field_guide.category_entries {
            if entries.iter().any(|entry| {
                entry == entry_id
                    || entry == &redirected
                    || entry.strip_prefix("block:") == Some(entry_id)
                    || entry.strip_prefix("item:") == Some(entry_id)
                    || entry.strip_prefix("block:") == Some(redirected.as_str())
                    || entry.strip_prefix("item:") == Some(redirected.as_str())
            }) {
                return category.clone();
            }
        }
        classify_field_guide_entry(entry_id).to_owned()
    }

    fn field_guide_category_tabs(&self) -> Vec<(String, String, String)> {
        let mut tabs: Vec<_> = FG_CATS
            .iter()
            .map(|(id, label, icon)| ((*id).to_owned(), (*label).to_owned(), (*icon).to_owned()))
            .collect();
        let mut ids: Vec<_> = self.field_guide.category_entries.keys().cloned().collect();
        ids.sort();
        for id in ids {
            if tabs.iter().any(|(known, _, _)| known == &id) {
                continue;
            }
            let label = self
                .field_guide
                .category_labels
                .get(&id)
                .cloned()
                .unwrap_or_else(|| format!("category.{}", id.replace(':', ".")));
            let icon = self
                .field_guide
                .category_icons
                .get(&id)
                .map(|icon| {
                    let (ns, path) = icon
                        .split_once(':')
                        .unwrap_or(("fieldguide", icon.as_str()));
                    let path = path
                        .strip_prefix("textures/")
                        .unwrap_or(path)
                        .trim_end_matches(".png");
                    format!("{ns}:{path}")
                })
                .unwrap_or_else(|| "fieldguide:gui/icons/info".to_owned());
            tabs.push((id, label, icon));
        }
        if self.field_guide.server_config.hide_tabs_until_unlocked {
            tabs.retain(|(id, _, _)| {
                id == "fieldguide:intro"
                    || self
                        .field_guide
                        .category_entries
                        .get(id)
                        .is_some_and(|entries| {
                            entries
                                .iter()
                                .any(|entry| self.field_guide.unlocked_entries.contains(entry))
                        })
            });
        }
        tabs
    }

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
        let trimmed = entry_id.strip_prefix("block:").unwrap_or(entry_id);
        if let Some(raw) = trimmed.strip_prefix("fieldguide:") {
            if self.res.items().get(&format!("fieldguide:{raw}")).is_some() {
                return format!("fieldguide:{raw}");
            }
            let composite = format!("fieldguide:{raw}");
            if self.res.items().get(&composite).is_some() {
                return composite;
            }
        }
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
    fn collect_field_guide_catalog(
        &self,
        category: &str,
        filter_mod_only: bool,
    ) -> Vec<(String, bool)> {
        let mut seen = HashSet::new();
        let mut unlocked_list = Vec::new();
        let mut locked_list = Vec::new();

        for eid in &self.field_guide.unlocked_entries {
            if (category == "fieldguide:intro"
                || self.field_guide_category_for_entry(eid) == category)
                && (!filter_mod_only || !eid.trim_start_matches("block:").starts_with("minecraft:"))
                && seen.insert(eid.clone())
            {
                unlocked_list.push(eid.clone());
            }
        }
        // Java `FieldGuideDatapackLoader`: display the category's resolved contents
        // (the datapack category files, then the auto-populated strategy entries).
        if category != "fieldguide:intro"
            && let Some(data_entries) = self.field_guide.category_entries.get(category)
        {
            for eid in data_entries {
                if (filter_mod_only && eid.trim_start_matches("block:").starts_with("minecraft:"))
                    || !seen.insert(eid.clone())
                {
                    continue;
                }
                if self.field_guide.unlocked_entries.contains(eid) {
                    unlocked_list.push(eid.clone());
                } else {
                    locked_list.push(eid.clone());
                }
            }
        }
        let has_datapack_catalog = self
            .field_guide
            .category_entries
            .get(category)
            .is_some_and(|entries| !entries.is_empty());
        if category == "fieldguide:plants" && !has_datapack_catalog {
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

    fn field_guide_can_copy_entry(&self, entry_id: &str, category: &str) -> bool {
        let cfg = &self.field_guide.server_config;
        if !cfg.enable_copying_pages || cfg.uncopyable_categories.iter().any(|id| id == category) {
            return false;
        }
        let raw = entry_id
            .strip_prefix("block:")
            .or_else(|| entry_id.strip_prefix("item:"))
            .or_else(|| entry_id.strip_prefix("entity:"))
            .unwrap_or(entry_id);
        !cfg.uncopyable_entries
            .iter()
            .any(|id| id == entry_id || id == raw)
    }

    fn field_guide_catalog_progress(&self) -> (usize, usize) {
        let known: HashSet<&str> = self
            .field_guide
            .category_entries
            .iter()
            .filter(|(category, _)| category.as_str() != "fieldguide:intro")
            .flat_map(|(_, entries)| entries.iter().map(String::as_str))
            .collect();
        if known.is_empty() {
            let fallback = self.res.mob_types().len().saturating_sub(2) + FG_DEFAULT_PLANTS.len();
            return (
                fallback,
                self.field_guide
                    .unlocked_entries
                    .iter()
                    .filter(|entry| {
                        self.res.mob_types().contains_key(entry.as_str())
                            || FG_DEFAULT_PLANTS.contains(&entry.as_str())
                    })
                    .count(),
            );
        }
        let unlocked = known
            .iter()
            .filter(|entry| self.field_guide.unlocked_entries.contains(**entry))
            .count();
        (known.len(), unlocked)
    }

    fn field_guide_recent_entries(&self) -> Vec<String> {
        let mut recent: Vec<String> = self.field_guide.unlocked_entries.iter().cloned().collect();
        recent.sort_by(|a, b| {
            let time = |id: &str| {
                self.field_guide
                    .records
                    .get(id)
                    .map_or(0, |record| record.discovery_time)
            };
            time(b).cmp(&time(a)).then_with(|| a.cmp(b))
        });
        recent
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
        batch.fill(
            &self.gui.atlas,
            0.0,
            0.0,
            batch.width,
            batch.height,
            rgba(0, 0, 0, 130),
        );

        // 1. Left-edge Category Tabs (`BookScreen.java`: x = bounds.left - 8, 24x24, y_offset = 32)
        let tab_x = rect[0] - 12.0 * s;
        let tab_w = 24.0 * s;
        let tab_h = 24.0 * s;
        let category_tabs = self.field_guide_category_tabs();
        for (i, (cid, ckey, icon_sp)) in category_tabs.iter().enumerate() {
            let ty = rect[1] + (32.0 + i as f32 * 23.0) * s;
            let trect = [tab_x, ty, tab_w, tab_h];
            let active = ui_state.selected_category == *cid;
            let hov = super::builtin_curios::point_in_rect(cx, cy, trect);
            if let Some(wr) = self
                .gui
                .atlas
                .sprites
                .get("fieldguide:gui/widgets")
                .copied()
            {
                let v = if active { 168.0 } else { 144.0 };
                let sub = fg_sub_uv(wr, 0.0, v, 24.0, 24.0, 256.0, 256.0);
                let tint = if hov && !active {
                    rgba(255, 250, 232, 255)
                } else {
                    u32::MAX
                };
                batch.rect_uv(trect[0], trect[1], trect[2], trect[3], sub, tint);
            } else {
                batch.fill(
                    &self.gui.atlas,
                    trect[0],
                    trect[1],
                    trect[2],
                    trect[3],
                    if active {
                        rgba(176, 136, 86, 255)
                    } else {
                        rgba(132, 100, 62, 255)
                    },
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
            batch.fill(
                &self.gui.atlas,
                rect[0] - 2.0,
                rect[1] - 2.0,
                rect[2] + 4.0,
                rect[3] + 4.0,
                rgba(92, 68, 42, 255),
            );
            batch.fill(
                &self.gui.atlas,
                rect[0],
                rect[1],
                rect[2],
                rect[3],
                rgba(242, 228, 198, 255),
            );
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
        let close_rect = [
            rect[0] + rect[2] - 18.0 * s,
            rect[1] + 6.0 * s,
            12.0 * s,
            12.0 * s,
        ];
        let close_hov = super::builtin_curios::point_in_rect(cx, cy, close_rect);
        batch.fill(
            &self.gui.atlas,
            close_rect[0],
            close_rect[1],
            close_rect[2],
            close_rect[3],
            if close_hov {
                rgba(176, 56, 48, 235)
            } else {
                rgba(118, 68, 44, 210)
            },
        );
        batch.text(
            &self.gui.atlas,
            "X",
            close_rect[0] + 3.0 * s,
            close_rect[1] + 2.0 * s,
            rgba(255, 248, 236, 255),
            false,
        );

        if ui_state.selected_entry.is_none() && ui_state.selected_category != "fieldguide:intro" {
            let filter_rect = [
                rect[0] + rect[2] - 78.0 * s,
                rect[1] + 6.0 * s,
                56.0 * s,
                12.0 * s,
            ];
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
            batch.text(
                &self.gui.atlas,
                &short_lbl,
                filter_rect[0] + 3.0 * s,
                filter_rect[1] + 2.0 * s,
                rgba(255, 248, 232, 255),
                false,
            );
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
            batch.text(
                &self.gui.atlas,
                &align_lbl,
                ax,
                attr_y + 1.0 * s,
                ink_muted,
                false,
            );

            if !sel_id.starts_with("block:")
                && let Some(mt) = self.res.mob_types().get(sel_id.as_str())
            {
                let stat_y = attr_y + 15.0 * s;
                let mut sx = left_x + 10.0 * s;
                if let Some(hr) = self
                    .gui
                    .atlas
                    .sprites
                    .get("fieldguide:gui/attributes/health")
                    .copied()
                {
                    batch.rect_uv(sx, stat_y, 9.0 * s, 9.0 * s, hr, u32::MAX);
                    sx += 11.0 * s;
                }
                let hp_txt = format!("{:.0}", mt.max_health);
                batch.text(&self.gui.atlas, &hp_txt, sx, stat_y + 1.0 * s, ink, false);
                sx += HudBatch::text_width(&self.gui.atlas, &hp_txt) + 10.0 * s;

                if let Some(amr) = self
                    .gui
                    .atlas
                    .sprites
                    .get("fieldguide:gui/attributes/armor")
                    .copied()
                {
                    batch.rect_uv(sx, stat_y, 9.0 * s, 9.0 * s, amr, u32::MAX);
                    sx += 11.0 * s;
                }
                let arm_txt = format!("{:.0}", mt.armor);
                batch.text(&self.gui.atlas, &arm_txt, sx, stat_y + 1.0 * s, ink, false);
                if mt.attack_damage > 0.0 {
                    let atk_txt = format!("ATK {:.0}", mt.attack_damage);
                    batch.text(
                        &self.gui.atlas,
                        &atk_txt,
                        left_x + 10.0 * s,
                        stat_y + 13.0 * s,
                        rgba(132, 46, 32, 255),
                        false,
                    );
                }
            }

            // Discovery Day + Variant Switcher on bottom of Left Page
            if let Some(ref r) = rec {
                let day = (r.discovery_game_time / 24_000).max(0) + 1;
                let day_txt = format!("Day {day}");
                batch.text(
                    &self.gui.atlas,
                    &day_txt,
                    left_x + 10.0 * s,
                    page_y + 132.0 * s,
                    ink_muted,
                    false,
                );
            }
            let var_rect = [
                left_x + 8.0 * s,
                page_y + 144.0 * s,
                page_w - 16.0 * s,
                14.0 * s,
            ];
            let var_hov = super::builtin_curios::point_in_rect(cx, cy, var_rect);
            batch.fill(
                &self.gui.atlas,
                var_rect[0],
                var_rect[1],
                var_rect[2],
                var_rect[3],
                if var_hov {
                    rgba(206, 186, 146, 210)
                } else {
                    rgba(224, 208, 174, 180)
                },
            );
            let var_list = rec.as_ref().map(|r| r.variants.as_slice()).unwrap_or(&[]);
            let cur_var = var_list
                .get(ui_state.variant_idx % var_list.len().max(1))
                .map(String::as_str)
                .unwrap_or("default");
            let var_lbl = format!("{}: {cur_var}", fg_tr("gui.fieldguide.variants"));
            batch.text(
                &self.gui.atlas,
                &var_lbl.chars().take(20).collect::<String>(),
                var_rect[0] + 4.0 * s,
                var_rect[1] + 3.0 * s,
                ink,
                false,
            );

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
            if let Some(drops) = rec
                .as_ref()
                .map(|r| r.drops.as_slice())
                .filter(|d| !d.is_empty())
            {
                let drop_y = page_y + 114.0 * s;
                batch.fill(
                    &self.gui.atlas,
                    right_x + 6.0 * s,
                    drop_y - 4.0 * s,
                    page_w - 14.0 * s,
                    1.0,
                    rgba(180, 156, 122, 200),
                );
                for (di, did) in drops.iter().take(5).enumerate() {
                    let dx = right_x + 8.0 * s + di as f32 * 22.0 * s;
                    let drect = [dx, drop_y, 18.0 * s, 18.0 * s];
                    batch.fill(
                        &self.gui.atlas,
                        drect[0],
                        drect[1],
                        drect[2],
                        drect[3],
                        rgba(212, 194, 158, 200),
                    );
                    let dstack = horizon_client::items::ItemStack::new(did, 1);
                    self.draw_item(batch, &dstack, dx + 1.0 * s, drop_y + 1.0 * s);
                    if super::builtin_curios::point_in_rect(cx, cy, drect) {
                        let k = format!("item.{}", did.replace(':', "."));
                        let tr = horizon_client::lang::get(&k);
                        let lbl = if !tr.is_empty() && tr != k {
                            tr
                        } else {
                            did.split(':').next_back().unwrap_or(did).replace('_', " ")
                        };
                        hover_tip = Some((lbl, 0xFFFF_FFFF));
                    }
                }
            }

            // Real Sprite Back Button & Copy Page Button (`FieldGuideEntryScreen.java`: right edge bookmarks)
            let back_rect = [
                rect[0] + rect[2] - 13.0 * s,
                rect[1] + 26.0 * s,
                24.0 * s,
                24.0 * s,
            ];
            let back_hov = super::builtin_curios::point_in_rect(cx, cy, back_rect);
            let back_sp = if back_hov {
                "fieldguide:gui/sprites/widget/back_button_highlighted"
            } else {
                "fieldguide:gui/sprites/widget/back_button"
            };
            if let Some(br) = self.gui.atlas.sprites.get(back_sp).copied() {
                batch.rect_uv(
                    back_rect[0],
                    back_rect[1],
                    back_rect[2],
                    back_rect[3],
                    br,
                    u32::MAX,
                );
            } else {
                batch.fill(
                    &self.gui.atlas,
                    back_rect[0],
                    back_rect[1],
                    back_rect[2],
                    back_rect[3],
                    rgba(176, 144, 98, 255),
                );
                batch.text(
                    &self.gui.atlas,
                    "<",
                    back_rect[0] + 8.0 * s,
                    back_rect[1] + 7.0 * s,
                    ink,
                    false,
                );
            }
            if back_hov {
                hover_tip = Some((fg_tr("gui.fieldguide.back"), 0xFFFF_F2D0));
            }

            let copy_rect = [
                rect[0] + rect[2] - 13.0 * s,
                rect[1] + 54.0 * s,
                24.0 * s,
                24.0 * s,
            ];
            let copy_hov = super::builtin_curios::point_in_rect(cx, cy, copy_rect);
            let copy_allowed = ui_state.selected_entry.as_deref().is_some_and(|entry| {
                self.field_guide_can_copy_entry(entry, &ui_state.selected_category)
            });
            let copy_sp = if !copy_allowed {
                "fieldguide:gui/sprites/widget/copy_button_disabled"
            } else if copy_hov {
                "fieldguide:gui/sprites/widget/copy_button_highlighted"
            } else {
                "fieldguide:gui/sprites/widget/copy_button"
            };
            if let Some(cr) = self.gui.atlas.sprites.get(copy_sp).copied() {
                batch.rect_uv(
                    copy_rect[0],
                    copy_rect[1],
                    copy_rect[2],
                    copy_rect[3],
                    cr,
                    u32::MAX,
                );
            } else {
                batch.fill(
                    &self.gui.atlas,
                    copy_rect[0],
                    copy_rect[1],
                    copy_rect[2],
                    copy_rect[3],
                    rgba(146, 178, 134, 255),
                );
                batch.text(
                    &self.gui.atlas,
                    "+",
                    copy_rect[0] + 8.0 * s,
                    copy_rect[1] + 7.0 * s,
                    ink,
                    false,
                );
            }
            if copy_hov {
                hover_tip = Some((fg_tr("gui.fieldguide.copy.tooltip"), 0xFFC8_F5C8));
            }
        }
        // 3B. JOURNAL INTRO SPREAD (`FieldGuideJournalScreen.java`)
        else if ui_state.selected_category == "fieldguide:intro" {
            let title = fg_tr("title.fieldguide.field_guide");
            let tw = HudBatch::text_width(&self.gui.atlas, &title);
            batch.text(
                &self.gui.atlas,
                &title,
                left_x + ((page_w - tw) * 0.5).max(4.0),
                page_y + 10.0 * s,
                ink,
                false,
            );

            // Real Discovery Progress Bar across the datapack catalog.
            let (total_known, unlocked_n) = self.field_guide_catalog_progress();
            let frac = if total_known > 0 {
                (unlocked_n as f32 / total_known as f32).clamp(0.0, 1.0)
            } else {
                0.0
            };
            let bar_x = left_x + 18.0 * s;
            let bar_y = page_y + 34.0 * s;
            let bar_w = 96.0 * s;
            let bar_h = 8.0 * s;
            if let Some(bg_r) = self
                .gui
                .atlas
                .sprites
                .get("fieldguide:gui/sprites/widget/grid_bar_bg")
                .copied()
            {
                batch.rect_uv(bar_x, bar_y, bar_w, bar_h, bg_r, u32::MAX);
            } else {
                batch.fill(
                    &self.gui.atlas,
                    bar_x,
                    bar_y,
                    bar_w,
                    bar_h,
                    rgba(160, 136, 104, 255),
                );
            }
            if frac > 0.0 {
                if let Some(fl_r) = self
                    .gui
                    .atlas
                    .sprites
                    .get("fieldguide:gui/sprites/widget/grid_bar_fill")
                    .copied()
                {
                    let sub = fg_sub_uv(fl_r, 0.0, 0.0, 32.0 * frac, 5.0, 32.0, 5.0);
                    batch.rect_uv(bar_x, bar_y, bar_w * frac, bar_h, sub, u32::MAX);
                } else {
                    batch.fill(
                        &self.gui.atlas,
                        bar_x,
                        bar_y,
                        bar_w * frac,
                        bar_h,
                        rgba(82, 168, 92, 255),
                    );
                }
            }
            let prog_txt = format!("{unlocked_n} / {total_known}");
            let pw = HudBatch::text_width(&self.gui.atlas, &prog_txt);
            batch.text(
                &self.gui.atlas,
                &prog_txt,
                left_x + ((page_w - pw) * 0.5).max(4.0),
                bar_y + 12.0 * s,
                ink_muted,
                false,
            );

            // Category summary rows on Left Page
            let category_tabs = self.field_guide_category_tabs();
            for (ci, (cid, ckey, icon_sp)) in category_tabs.iter().skip(1).enumerate() {
                let ry = page_y + 66.0 * s + ci as f32 * 22.0 * s;
                let cat_all = self.collect_field_guide_catalog(cid, false);
                let cat_un = cat_all.iter().filter(|(_, u)| *u).count();
                if let Some(ir) = self.gui.atlas.sprites.get(icon_sp).copied() {
                    batch.rect_uv(left_x + 10.0 * s, ry, 14.0 * s, 14.0 * s, ir, u32::MAX);
                }
                let label = self
                    .field_guide
                    .category_labels
                    .get(cid)
                    .cloned()
                    .unwrap_or_else(|| fg_tr(ckey));
                let clbl = label;
                batch.text(
                    &self.gui.atlas,
                    &clbl,
                    left_x + 28.0 * s,
                    ry + 3.0 * s,
                    ink,
                    false,
                );
                let cnt = format!("{cat_un}/{}", cat_all.len());
                let cw = HudBatch::text_width(&self.gui.atlas, &cnt);
                batch.text(
                    &self.gui.atlas,
                    &cnt,
                    left_x + page_w - cw - 8.0 * s,
                    ry + 3.0 * s,
                    ink_muted,
                    false,
                );
            }

            // Right Page: Recent Discoveries or Scan Hint
            let rec_hdr = fg_tr("gui.fieldguide.journal.title");
            let rhw = HudBatch::text_width(&self.gui.atlas, &rec_hdr);
            batch.text(
                &self.gui.atlas,
                &rec_hdr,
                right_x + ((page_w - rhw) * 0.5).max(4.0),
                page_y + 10.0 * s,
                ink,
                false,
            );

            let recent = self.field_guide_recent_entries();
            if recent.is_empty() {
                let hint = fg_tr("gui.fieldguide.no_results");
                for (li, line) in wrap_field_guide_text(&hint, 21).iter().take(6).enumerate() {
                    batch.text(
                        &self.gui.atlas,
                        line,
                        right_x + 8.0 * s,
                        page_y + 34.0 * s + li as f32 * 11.0 * s,
                        ink_muted,
                        false,
                    );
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
                    if let Some(bg) = self
                        .gui
                        .atlas
                        .sprites
                        .get("fieldguide:gui/list_entry_background")
                        .copied()
                    {
                        let sub = fg_sub_uv(
                            bg,
                            0.0,
                            if hov { 40.0 } else { 0.0 },
                            40.0,
                            40.0,
                            40.0,
                            80.0,
                        );
                        batch.rect_uv(cx0, cy0, cell, cell, sub, u32::MAX);
                    }
                    let icon_item = self.field_guide_entry_icon_item(eid);
                    let st = horizon_client::items::ItemStack::new(&icon_item, 1);
                    self.draw_item(
                        batch,
                        &st,
                        cx0 + (cell - 16.0) * 0.5,
                        cy0 + (cell - 16.0) * 0.5,
                    );
                    if !self.field_guide.seen_entries.contains(eid)
                        && let Some(nr) = self
                            .gui
                            .atlas
                            .sprites
                            .get("fieldguide:gui/list_entry_new")
                            .copied()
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
            let entries = self
                .collect_field_guide_catalog(&ui_state.selected_category, ui_state.filter_mod_only);
            let total_spreads = entries.len().div_ceil(FG_GRID_PER_SPREAD).max(1);
            let spread = ui_state.page.min(total_spreads - 1);
            let start = spread * FG_GRID_PER_SPREAD;

            let cat_key = FG_CATS
                .iter()
                .find(|(id, _, _)| *id == ui_state.selected_category)
                .map(|(_, k, _)| *k)
                .unwrap_or("title.fieldguide.field_guide");
            let cat_title = if cat_key == "title.fieldguide.field_guide" {
                self.field_guide
                    .category_labels
                    .get(&ui_state.selected_category)
                    .cloned()
                    .unwrap_or_else(|| {
                        let raw = ui_state
                            .selected_category
                            .split(':')
                            .next_back()
                            .unwrap_or("field_guide");
                        raw.replace('_', " ")
                    })
            } else {
                fg_tr(cat_key)
            };
            let ctw = HudBatch::text_width(&self.gui.atlas, &cat_title);
            batch.text(
                &self.gui.atlas,
                &cat_title,
                left_x + ((page_w - ctw) * 0.5).max(4.0),
                page_y + 4.0 * s,
                ink,
                false,
            );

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
                let base_x = if on_right {
                    right_x + 5.0 * s
                } else {
                    left_x + 5.0 * s
                };
                let base_y = page_y + 18.0 * s;
                let cx0 = base_x + col as f32 * (cell + gap);
                let cy0 = base_y + row as f32 * (cell + gap);
                let crect = [cx0, cy0, cell, cell];
                let hov = super::builtin_curios::point_in_rect(cx, cy, crect);

                if let Some(bg) = self
                    .gui
                    .atlas
                    .sprites
                    .get("fieldguide:gui/list_entry_background")
                    .copied()
                {
                    let sub = fg_sub_uv(
                        bg,
                        0.0,
                        if hov { 40.0 } else { 0.0 },
                        40.0,
                        40.0,
                        40.0,
                        80.0,
                    );
                    let tint = if *unlocked {
                        u32::MAX
                    } else {
                        rgba(176, 166, 148, 220)
                    };
                    batch.rect_uv(cx0, cy0, cell, cell, sub, tint);
                } else {
                    batch.fill(
                        &self.gui.atlas,
                        cx0,
                        cy0,
                        cell,
                        cell,
                        if hov {
                            rgba(212, 192, 156, 230)
                        } else {
                            rgba(226, 210, 178, 210)
                        },
                    );
                }

                if *unlocked {
                    let icon_item = self.field_guide_entry_icon_item(eid);
                    let st = horizon_client::items::ItemStack::new(&icon_item, 1);
                    self.draw_item(
                        batch,
                        &st,
                        cx0 + (cell - 16.0) * 0.5,
                        cy0 + (cell - 16.0) * 0.5,
                    );
                    if !self.field_guide.seen_entries.contains(eid)
                        && let Some(nr) = self
                            .gui
                            .atlas
                            .sprites
                            .get("fieldguide:gui/list_entry_new")
                            .copied()
                    {
                        batch.rect_uv(cx0, cy0, cell, cell, nr, u32::MAX);
                    }
                    if hov {
                        hover_tip = Some((field_guide_localized_name(eid), 0xFFFF_F2D0));
                    }
                } else {
                    let locked_name = if self.field_guide.server_config.show_undiscovered_names {
                        field_guide_localized_name(eid)
                    } else {
                        "???".to_owned()
                    };
                    let text_width = HudBatch::text_width(&self.gui.atlas, &locked_name);
                    batch.text(
                        &self.gui.atlas,
                        &locked_name,
                        cx0 + (cell - text_width) * 0.5,
                        cy0 + (cell - 8.0) * 0.5,
                        rgba(118, 96, 70, 210),
                        false,
                    );
                    if hov {
                        hover_tip = Some((locked_name, 0xFFCC_BBAA));
                    }
                }
            }

            // Authentic Page Turn Sprite Buttons (`FieldGuideCategoryScreen.java:184-200`)
            if total_spreads > 1 {
                let prev_rect = [
                    rect[0] + 15.0 * s,
                    page_y + page_h - 15.0 * s,
                    16.0 * s,
                    16.0 * s,
                ];
                let next_rect = [
                    rect[0] + rect[2] - 30.0 * s,
                    page_y + page_h - 15.0 * s,
                    16.0 * s,
                    16.0 * s,
                ];
                let prev_hov = super::builtin_curios::point_in_rect(cx, cy, prev_rect);
                let next_hov = super::builtin_curios::point_in_rect(cx, cy, next_rect);
                if spread > 0 {
                    let sp = if prev_hov {
                        "fieldguide:gui/sprites/widget/page_prev_highlighted"
                    } else {
                        "fieldguide:gui/sprites/widget/page_prev"
                    };
                    if let Some(r) = self.gui.atlas.sprites.get(sp).copied() {
                        batch.rect_uv(
                            prev_rect[0],
                            prev_rect[1],
                            prev_rect[2],
                            prev_rect[3],
                            r,
                            u32::MAX,
                        );
                    } else {
                        batch.text(
                            &self.gui.atlas,
                            "<",
                            prev_rect[0] + 4.0 * s,
                            prev_rect[1] + 4.0 * s,
                            ink,
                            false,
                        );
                    }
                }
                if spread + 1 < total_spreads {
                    let sp = if next_hov {
                        "fieldguide:gui/sprites/widget/page_next_highlighted"
                    } else {
                        "fieldguide:gui/sprites/widget/page_next"
                    };
                    if let Some(r) = self.gui.atlas.sprites.get(sp).copied() {
                        batch.rect_uv(
                            next_rect[0],
                            next_rect[1],
                            next_rect[2],
                            next_rect[3],
                            r,
                            u32::MAX,
                        );
                    } else {
                        batch.text(
                            &self.gui.atlas,
                            ">",
                            next_rect[0] + 4.0 * s,
                            next_rect[1] + 4.0 * s,
                            ink,
                            false,
                        );
                    }
                }
                let pg_txt = format!("{}/{total_spreads}", spread + 1);
                let pw = HudBatch::text_width(&self.gui.atlas, &pg_txt);
                batch.text(
                    &self.gui.atlas,
                    &pg_txt,
                    right_x + ((page_w - pw) * 0.5),
                    page_y + page_h - 11.0 * s,
                    ink_muted,
                    false,
                );
            }
        }

        if let Some((tip, col)) = hover_tip {
            self.draw_tooltip_lines(
                batch,
                &[(horizon_client::text::Text::literal(tip), col)],
                cx,
                cy,
            );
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
        let category_tabs = self.field_guide_category_tabs();
        for (i, (cid, _, _)) in category_tabs.iter().enumerate() {
            let trect = [tab_x, rect[1] + (32.0 + i as f32 * 23.0) * s, tab_w, tab_h];
            if super::builtin_curios::point_in_rect(cx, cy, trect) {
                self.apply_field_guide_action(FieldGuideAction::SyncCategoriesPacket {
                    category: cid.to_string(),
                });
                return true;
            }
        }

        let Some(ui_state) = self.field_guide.book_ui.clone() else {
            return true;
        };

        // Right-edge Back & Copy buttons when in Entry Detail View
        if ui_state.selected_entry.is_some() {
            let back_rect = [
                rect[0] + rect[2] - 13.0 * s,
                rect[1] + 26.0 * s,
                24.0 * s,
                24.0 * s,
            ];
            if super::builtin_curios::point_in_rect(cx, cy, back_rect) {
                if let Some(ui) = self.field_guide.book_ui.as_mut() {
                    ui.selected_entry = None;
                }
                self.emit_sound("minecraft:item.book.page_turn", [0.0, 0.0, 0.0], 0.6, 0.95);
                return true;
            }
            let copy_rect = [
                rect[0] + rect[2] - 13.0 * s,
                rect[1] + 54.0 * s,
                24.0 * s,
                24.0 * s,
            ];
            if super::builtin_curios::point_in_rect(cx, cy, copy_rect) {
                let has_paper = self.creative
                    || self
                        .inventory
                        .iter()
                        .any(|s| s.as_ref().is_some_and(|st| &*st.item == "minecraft:paper"));
                let page_allowed = ui_state.selected_entry.as_deref().is_some_and(|entry| {
                    self.field_guide_can_copy_entry(entry, &ui_state.selected_category)
                });
                if has_paper && page_allowed {
                    if !self.creative
                        && let Some(pi) = self.inventory.iter().position(|s| {
                            s.as_ref().is_some_and(|st| &*st.item == "minecraft:paper")
                        })
                        && let Some(st) = self.inventory[pi].as_mut()
                    {
                        if st.count > 1 {
                            st.count -= 1;
                        } else {
                            self.inventory[pi] = None;
                        }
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
                        let author = self.options.player_name().to_owned();
                        c.insert(
                            horizon_core::nbt::JavaString::from("author"),
                            horizon_core::nbt::Tag::String(horizon_core::nbt::JavaString::from(
                                author.as_str(),
                            )),
                        );
                        if let Some(record) = self.field_guide.records.get(sel_id)
                            && let Ok(json) = serde_json::to_string(record)
                        {
                            c.insert(
                                horizon_core::nbt::JavaString::from("record_json"),
                                horizon_core::nbt::Tag::String(
                                    horizon_core::nbt::JavaString::from(json.as_str()),
                                ),
                            );
                        }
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
                    self.send_overlay_message(horizon_client::text::Text::literal(fg_tr(
                        "gui.fieldguide.copy.requires_paper",
                    )));
                }
                return true;
            }
        }

        // Close button or click outside book bounds
        let close_rect = [
            rect[0] + rect[2] - 18.0 * s,
            rect[1] + 6.0 * s,
            12.0 * s,
            12.0 * s,
        ];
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
            let var_rect = [
                left_x + 8.0 * s,
                page_y + 144.0 * s,
                page_w - 16.0 * s,
                14.0 * s,
            ];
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
            let category_tabs = self.field_guide_category_tabs();
            for (ci, (cid, _, _)) in category_tabs.iter().skip(1).enumerate() {
                let ry = page_y + 66.0 * s + ci as f32 * 22.0 * s;
                if super::builtin_curios::point_in_rect(
                    cx,
                    cy,
                    [left_x + 8.0 * s, ry, page_w - 16.0 * s, 18.0 * s],
                ) {
                    self.apply_field_guide_action(FieldGuideAction::SyncCategoriesPacket {
                        category: cid.to_string(),
                    });
                    return true;
                }
            }
            // Clicking recent discovery cards on Right Page opens details
            let recent = self.field_guide_recent_entries();
            let cell = 40.0 * s;
            let gap = 1.0 * s;
            let gx0 = right_x + 5.0 * s;
            let gy0 = page_y + 26.0 * s;
            for (idx, eid) in recent.into_iter().take(FG_GRID_PER_PAGE).enumerate() {
                let cx0 = gx0 + (idx % 3) as f32 * (cell + gap);
                let cy0 = gy0 + (idx / 3) as f32 * (cell + gap);
                if super::builtin_curios::point_in_rect(cx, cy, [cx0, cy0, cell, cell]) {
                    self.apply_field_guide_action(FieldGuideAction::MarkSeenPacket {
                        entry_id: eid.clone(),
                    });
                    self.apply_field_guide_action(FieldGuideAction::SyncLootPacket {
                        entry_id: eid.clone(),
                    });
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
        let filter_rect = [
            rect[0] + rect[2] - 78.0 * s,
            rect[1] + 6.0 * s,
            56.0 * s,
            12.0 * s,
        ];
        if super::builtin_curios::point_in_rect(cx, cy, filter_rect) {
            if let Some(ui) = self.field_guide.book_ui.as_mut() {
                ui.filter_mod_only = !ui.filter_mod_only;
                ui.selected_entry = None;
                ui.page = 0;
            }
            self.emit_sound("minecraft:ui.button.click", [0.0, 0.0, 0.0], 0.55, 1.1);
            return true;
        }

        let entries =
            self.collect_field_guide_catalog(&ui_state.selected_category, ui_state.filter_mod_only);
        let total_spreads = entries.len().div_ceil(FG_GRID_PER_SPREAD).max(1);
        let spread = ui_state.page.min(total_spreads - 1);
        if total_spreads > 1 {
            let prev_rect = [
                rect[0] + 15.0 * s,
                page_y + page_h - 15.0 * s,
                16.0 * s,
                16.0 * s,
            ];
            let next_rect = [
                rect[0] + rect[2] - 30.0 * s,
                page_y + page_h - 15.0 * s,
                16.0 * s,
                16.0 * s,
            ];
            if spread > 0 && super::builtin_curios::point_in_rect(cx, cy, prev_rect) {
                if let Some(ui) = self.field_guide.book_ui.as_mut() {
                    ui.page = spread.saturating_sub(1);
                }
                self.emit_sound("minecraft:item.book.page_turn", [0.0, 0.0, 0.0], 0.65, 0.95);
                return true;
            }
            if spread + 1 < total_spreads && super::builtin_curios::point_in_rect(cx, cy, next_rect)
            {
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
            let base_x = if on_right {
                right_x + 5.0 * s
            } else {
                left_x + 5.0 * s
            };
            let base_y = page_y + 18.0 * s;
            let cx0 = base_x + (local_i % 3) as f32 * (cell + gap);
            let cy0 = base_y + (local_i / 3) as f32 * (cell + gap);
            if super::builtin_curios::point_in_rect(cx, cy, [cx0, cy0, cell, cell]) {
                self.apply_field_guide_action(FieldGuideAction::MarkSeenPacket {
                    entry_id: eid.clone(),
                });
                self.apply_field_guide_action(FieldGuideAction::SyncLootPacket {
                    entry_id: eid.clone(),
                });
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
    use super::*;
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
        options.game_dir = Some(std::env::temp_dir().join(format!(
            "horizon-fieldguide-test-{}-{}",
            std::process::id(),
            std::thread::current().name().unwrap_or("test")
        )));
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

    #[test]
    fn scan_ray_hits_padded_entity_box_and_ignores_misses() {
        let hit = field_guide_ray_aabb_distance(
            [0.5, 65.0, 0.5],
            [0.0, 0.0, 1.0],
            [0.0, 64.0, 3.0],
            [1.0, 66.0, 4.0],
            64.0,
        );
        assert_eq!(hit, Some(2.5));
        assert_eq!(
            field_guide_ray_aabb_distance(
                [2.0, 65.0, 0.5],
                [0.0, 0.0, 1.0],
                [0.0, 64.0, 3.0],
                [1.0, 66.0, 4.0],
                64.0,
            ),
            None,
        );
        assert_eq!(
            field_guide_ray_aabb_distance(
                [0.5, 65.0, 0.5],
                [0.0, 0.0, 1.0],
                [0.0, 64.0, 3.0],
                [1.0, 66.0, 4.0],
                2.0,
            ),
            None,
        );
    }

    #[test]
    fn field_guide_scan_distance_requires_scope_and_right_click() {
        let mut cfg = FieldGuideServerConfig::default();
        // Spyglass only scans while scoped (Java `isUsingSpyglass`), at 64 blocks.
        assert_eq!(
            field_guide_scan_distance(false, false, false, false, false, false, &cfg),
            0.0
        );
        assert_eq!(
            field_guide_scan_distance(true, false, false, false, false, false, &cfg),
            64.0
        );
        // A held lens needs right-click; a worn lens scans passively (Java `holdsLens`/`wearsLens`).
        assert_eq!(
            field_guide_scan_distance(false, true, false, false, false, false, &cfg),
            0.0
        );
        assert_eq!(
            field_guide_scan_distance(false, true, false, false, true, false, &cfg),
            6.0
        );
        assert_eq!(
            field_guide_scan_distance(false, false, true, false, false, false, &cfg),
            6.0
        );
        // Field guide item scanning is opt-in in Java (`enableFieldGuideScanning = false`).
        assert_eq!(
            field_guide_scan_distance(false, false, false, true, true, false, &cfg),
            0.0
        );
        cfg.enable_field_guide_scanning = true;
        assert_eq!(
            field_guide_scan_distance(false, false, false, true, true, false, &cfg),
            4.0
        );
        // The scan key pulse keeps its 10-block reach, and naked-eye is opt-in.
        assert_eq!(
            field_guide_scan_distance(false, false, false, false, false, true, &cfg),
            10.0
        );
        cfg.enable_naked_eye_scanning = true;
        assert_eq!(
            field_guide_scan_distance(false, false, false, false, false, false, &cfg),
            10.0
        );
        // Config distances and scan speed are honored (`scanSpeed * 20` ticks).
        cfg.spyglass_scan_distance = 32.0;
        assert_eq!(
            field_guide_scan_distance(true, false, false, false, false, false, &cfg),
            32.0
        );
        cfg.scan_speed = 0.5;
        assert_eq!(field_guide_scan_ticks(&cfg), 10);
    }

    #[test]
    #[ignore = "daily"]
    fn field_guide_catalog_loads_data_pack_and_alexsmobs_compat() {
        let mut game = game();
        let root = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("..")
            .join("..")
            .join("horizon-mods")
            .join("fieldguide");
        let pack = horizon_client::datapack::DataPack::from_source(
            "fieldguide".to_owned(),
            horizon_assets::resource_source::ResourceSource::directory(root),
        );
        game.pack.additional_data = vec![std::sync::Arc::new(pack)].into();
        game.field_guide.catalog_loaded = false;
        game.load_field_guide_catalog();
        assert!(
            game.field_guide
                .category_entries
                .get("fieldguide:animals")
                .is_some_and(|entries| entries.contains(&"minecraft:cow".to_owned()))
        );
        assert_eq!(
            game.field_guide
                .entry_redirects
                .get("alexsmobs:void_worm_part"),
            Some(&"alexsmobs:void_worm".to_owned())
        );
        assert!(
            game.field_guide
                .entry_variants
                .get("alexsmobs:lobster")
                .is_some_and(|variants| variants.iter().any(|id| id == "blue"))
        );
        assert_eq!(
            game.field_guide
                .composite_entries
                .get("minecraft:red_mushroom_block"),
            Some(&"block:fieldguide:huge_red_mushroom".to_owned()),
        );
    }

    #[test]
    #[ignore = "daily"]
    fn a_copied_page_restores_its_entry_record() {
        let mut game = game();
        let record = FieldGuideEntryRecord {
            entry_name: "Cow".to_owned(),
            discovery_time: 123,
            discovery_game_time: 456,
            author: "Tester".to_owned(),
            custom_name: Some("Bessie".to_owned()),
            custom_description: Some("A friendly cow".to_owned()),
            variants: vec!["default".to_owned()],
            ..Default::default()
        };
        let mut stack = ItemStack::new("fieldguide:page", 1);
        let mut data = horizon_core::nbt::Compound::new();
        data.insert(
            horizon_core::nbt::JavaString::from("entry_id"),
            horizon_core::nbt::Tag::String(horizon_core::nbt::JavaString::from("minecraft:cow")),
        );
        data.insert(
            horizon_core::nbt::JavaString::from("record_json"),
            horizon_core::nbt::Tag::String(horizon_core::nbt::JavaString::from(
                serde_json::to_string(&record)
                    .expect("record serializes")
                    .as_str(),
            )),
        );
        let _ = stack.set_custom_data(data);
        game.inventory[0] = Some(stack);
        game.field_guide.category_entries.insert(
            "fieldguide:animals".to_owned(),
            vec!["minecraft:cow".to_owned()],
        );
        game.field_guide.unlocked_entries.clear();
        assert!(game.try_use_field_guide_item("fieldguide:page"));
        let restored = game
            .field_guide
            .records
            .get("minecraft:cow")
            .expect("page restores the entry record");
        assert_eq!(restored.custom_name.as_deref(), Some("Bessie"));
        assert_eq!(
            restored.custom_description.as_deref(),
            Some("A friendly cow")
        );
        assert_eq!(restored.discovery_time, 123);
        assert_eq!(restored.discovery_game_time, 456);
    }

    #[test]
    fn field_guide_server_config_reads_java_camel_case_keys() {
        let config: FieldGuideServerConfig = serde_json::from_str(
            r#"{"scanSpeed":0.5,"enableFieldGuideScanning":true,"fieldGuideScanDistance":9.0,"grantXpOnScan":false}"#,
        )
        .expect("Java config keys deserialize");
        assert_eq!(field_guide_scan_ticks(&config), 10);
        assert!(config.enable_field_guide_scanning);
        assert_eq!(config.field_guide_scan_distance, 9.0);
        assert!(!config.grant_xp_on_scan);
        assert_eq!(
            config.lens_scan_distance, 6.0,
            "missing keys keep Java defaults"
        );
    }

    /// Held lens, a mob in the crosshair: configured scan ticks unlock its entry.
    /// (Java `FieldGuideScanner` with `lensScanDistance = 6.0` / discovery 24).
    #[test]
    #[ignore = "daily"]
    fn a_held_lens_scans_the_mob_in_the_crosshair() {
        let mut game = game();
        game.player =
            Some(PlayerMotion::new(game.motion, Vec3::new(0.5, 64.0, 0.5)).expect("player motion"));
        game.inventory[0] = Some(ItemStack::new("fieldguide:lens", 1));
        game.right = true;
        let kind = game.res.mob_types().get("minecraft:cow").unwrap().clone();
        game.mobs
            .push(Mob::new(7, kind, Vec3::new(0.5, 64.0, 3.5), 0.0));
        game.field_guide.unlocked_entries.clear();
        game.field_guide.category_entries.insert(
            "fieldguide:animals".to_owned(),
            vec!["minecraft:cow".to_owned()],
        );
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
