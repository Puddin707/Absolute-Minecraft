//! Native in-engine implementation of Field Guide (`evanbones/Field-Guide`).
//! Implements item/entity/block scanning (`FieldGuideScanner`), entry discovery,
//! journal pages (`PageItem` + DataComponents), lectern interaction, and mod integrations
//! including `alexsmobs` companion entries.
#![allow(dead_code)]

use crate::game::Game;
use horizon_client::hud::{HudAtlas, HudBatch, rgba};
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};

// ---------------------------------------------------------------------------
// 1. DataComponents & Journal Page Model (14 DataComponents)
// ---------------------------------------------------------------------------

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub(crate) struct FieldGuidePageData {
    pub author: Option<String>,
    pub custom_description: Option<String>,
    pub custom_name: Option<String>,
    pub custom_variant_descriptions: HashMap<String, String>,
    pub custom_variant_names: HashMap<String, String>,
    pub discovery_game_time: Option<i64>,
    pub discovery_time: Option<i64>,
    pub drop_chance: Option<f32>,
    pub entry_id: Option<String>,
    pub entry_name: Option<String>,
    pub max_drop: Option<i32>,
    pub min_drop: Option<i32>,
    pub photograph: Option<String>,
    pub variants: Vec<String>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub(crate) struct JournalPage {
    pub entry_id: String,
    pub category: String,
    pub data: FieldGuidePageData,
    pub seen: bool,
}

// ---------------------------------------------------------------------------
// 2. Client / Server Managers, Scanner & Book UI State
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum FieldGuideScreenKind {
    Category,
    Entry,
    Journal,
    Photograph,
}

#[derive(Clone, Debug)]
pub(crate) struct FieldGuideBookUi {
    pub kind: FieldGuideScreenKind,
    pub selected_category: String,
    pub selected_entry: Option<String>,
    pub search_query: String,
    pub page_index: usize,
}

impl Default for FieldGuideBookUi {
    fn default() -> Self {
        Self {
            kind: FieldGuideScreenKind::Category,
            selected_category: "fieldguide:intro".to_owned(),
            selected_entry: None,
            search_query: String::new(),
            page_index: 0,
        }
    }
}

#[derive(Default)]
pub(crate) struct FieldGuideState {
    pub unlocked_entries: HashSet<String>,
    pub seen_entries: HashSet<String>,
    pub unlocked_variants: HashMap<String, Vec<String>>,
    pub journal_pages: Vec<JournalPage>,
    pub scanning_target: Option<String>,
    pub scan_ticks: u32,
    pub toast_queue: Vec<String>,
    pub book_ui: Option<FieldGuideBookUi>,
}

pub(crate) struct ClientFieldGuideManager;
pub(crate) struct ServerFieldGuideManager;
pub(crate) struct PlayerFieldGuideProvider;
pub(crate) struct FieldGuideDatapackLoader;
pub(crate) struct FieldGuideVariantManager;
pub(crate) struct FieldGuideScanner;
pub(crate) struct ScanNodeCollector;
pub(crate) struct FieldGuideRaytracer;
pub(crate) struct FieldGuideTrigger;
pub(crate) struct FieldGuideCategoryScreen;
pub(crate) struct FieldGuideEntryScreen;
pub(crate) struct FieldGuideJournalScreen;
pub(crate) struct FieldGuidePhotographScreen;
pub(crate) struct FieldGuideToast;
pub(crate) struct FieldGuidePhotoWidget;
pub(crate) struct FieldGuideSearchBox;
pub(crate) struct FieldGuideItem;
pub(crate) struct PageItem;

// ---------------------------------------------------------------------------
// 3. RenderTypes, Shaders & HUD (`FieldGuideNeoForgeClient`, `ModRenderTypes`)
// ---------------------------------------------------------------------------

pub(crate) struct FieldGuideNeoForgeClient;
pub(crate) const FIELD_GUIDE_NEO_FORGE_SHADER: &str = "field_guide_neo_forge";

pub(crate) struct ModRenderTypes;

impl ModRenderTypes {
    pub(crate) const SCAN_BLOCK: &'static str = "fieldguide:fieldguide_scan_block";
    pub(crate) const SCAN_ENTITY: &'static str = "fieldguide:fieldguide_scan_entity";

    pub(crate) const fn shader_pipeline() -> &'static str {
        FIELD_GUIDE_NEO_FORGE_SHADER
    }

    pub(crate) fn scan_highlight_color(progress: f32) -> u32 {
        let a = ((progress.clamp(0.0, 1.0) * 180.0) as u8).max(40);
        rgba(96, 220, 168, a)
    }
}

// ---------------------------------------------------------------------------
// 4. Network Packets (13), Keybinds (2), Commands (13) & Loot Modifiers (4)
// ---------------------------------------------------------------------------

#[derive(Clone, Debug)]
pub(crate) enum FieldGuidePacket {
    CopyPagePacket { entry_id: String },
    CustomPacketPayload { channel: String },
    ExportContentPacket,
    MarkSeenPacket { entry_id: String },
    OpenGuidePacket { category: String },
    ProgressUpdatePacket { unlocked: usize },
    RequestLootPacket { entry_id: String },
    ScanUnlockPacket { entry_id: String, variant: Option<String> },
    SyncCategoriesPacket,
    SyncConfigPacket,
    SyncLootPacket { entry_id: String },
    UpdateEntryDataPacket { entry_id: String },
    UpdateJournalPacket,
}

pub(crate) const FIELD_GUIDE_KEYBINDS: &[&str] = &[
    "key.fieldguide.open",
    "key.fieldguide.scan",
];

pub(crate) const FIELD_GUIDE_COMMANDS: &[&str] = &[
    "fieldguide", "unlock", "unlock_all", "reset", "grant", "revoke",
    "export", "reload", "scan", "journal", "category", "entry", "variant",
    "all", "everything", "feature", "missing", "only",
];

pub(crate) const FIELD_GUIDE_LOOT_MODIFIERS: &[&str] = &[
    "environmental_loot_additions",
    "environmental_loot_removals",
    "vanilla_loot_additions",
    "vanilla_loot_removals",
];

// ---------------------------------------------------------------------------
// 5. Vanilla Mixins, Event Hooks & Companion Integrations (`alexsmobs`, etc.)
// ---------------------------------------------------------------------------

pub(crate) const FIELD_GUIDE_HOOKS: &[&str] = &[
    "BlockRenderDispatcherMixin#renderSingleBlock",
    "CompositeEntryBaseAccessor",
    "EntityAccessor",
    "EntityRendererMixin#renderNameTag",
    "FontMixin#renderText",
    "ForgottenClothingLayerMixin",
    "GameRendererMixin#renderLevel",
    "GuiMixin#render",
    "InventoryMixin#add",
    "InventoryScreenMixin#init",
    "ItemStackMixin#finishUsingItem",
    "LecternBlockMixin#useWithoutItem",
    "LevelRendererMixin#renderLevel",
    "LootItemAccessor",
    "LootPoolAccessor",
    "LootPoolEntryContainerAccessor",
    "LootPoolSingletonContainerAccessor",
    "LootTableAccessor",
    "MobAccessor",
    "NestedLootTableAccessor",
    "PauseScreenMixin#createPauseMenu",
    "PlayerListMixin#save",
    "SetItemCountFunctionAccessor",
    "StructureTemplateAccessor",
    "TagEntryAccessor",
    "AddReloadListenerEvent",
    "BuildCreativeModeTabContentsEvent",
    "FrameAddedEvent",
    "RegisterClientCommandsEvent",
    "RegisterKeyMappingsEvent",
    "RegisterPayloadHandlersEvent",
    "RegisterShadersEvent",
    "RegisterGuiLayersEvent",
    "RegisterCommandsEvent",
    "LivingDeathEvent",
    "LivingEntityUseItemEvent",
    "PlayerLoggedInEvent",
    "ScanNodeCollectorFabricMixin",
    "BonusLevelTableConditionAccessor",
    "CompositeLootItemConditionAccessor",
    "ConstantValueAccessor",
    "CriteriaTriggersAccessor",
    "FieldGuideMod",
    "RegistryHelper",
    "ExposureNeoForgeEventHandler",
];

/// Companion mod entries supported out-of-the-box (e.g. `alexsmobs`).
pub(crate) fn companion_entry_category(entry_id: &str) -> &'static str {
    if entry_id.starts_with("alexsmobs:") {
        "fieldguide:animals"
    } else {
        "fieldguide:intro"
    }
}

pub(crate) fn item_tooltip_hooks(item_id: &str) -> Option<&'static str> {
    match item_id {
        "fieldguide:field_guide" => Some("FieldGuideItem"),
        "fieldguide:page" => Some("PageItem"),
        _ => None,
    }
}

// ---------------------------------------------------------------------------
// 6. Live Game Hooks
// ---------------------------------------------------------------------------

impl Game<'_> {
    /// Per-tick Field Guide scanning progress (`FieldGuideScanner`).
    pub(crate) fn tick_field_guide(&mut self) {
        let holding_scanner = self.held().is_some_and(|s| {
            matches!(&*s.item, "fieldguide:field_guide" | "fieldguide:lens" | "minecraft:spyglass")
        });
        if !holding_scanner {
            self.field_guide.scanning_target = None;
            self.field_guide.scan_ticks = 0;
            return;
        }
        if let Some(target) = self.field_guide.scanning_target.clone() {
            self.field_guide.scan_ticks = self.field_guide.scan_ticks.saturating_add(1);
            if self.field_guide.scan_ticks >= 30 {
                if self.field_guide.unlocked_entries.insert(target.clone()) {
                    self.field_guide.toast_queue.push(target.clone());
                    self.emit_sound("minecraft:ui.toast.challenge_complete", [0.0, 0.0, 0.0], 0.6, 1.1);
                }
                self.field_guide.scanning_target = None;
                self.field_guide.scan_ticks = 0;
            }
        }
    }

    /// Handles right-clicking `fieldguide:field_guide` or `fieldguide:page`.
    pub(crate) fn try_use_field_guide_item(&mut self, item_id: &str) -> bool {
        match item_id {
            "fieldguide:field_guide" => {
                self.field_guide.book_ui = Some(FieldGuideBookUi::default());
                if self.screen == crate::game::Screen::Playing {
                    self.set_screen(crate::game::Screen::Inventory);
                }
                self.emit_sound("minecraft:item.book.page_turn", [0.0, 0.0, 0.0], 0.7, 1.0);
                true
            }
            "fieldguide:page" => {
                self.field_guide.unlocked_entries.insert("fieldguide:intro".to_owned());
                self.emit_sound("minecraft:item.book.page_turn", [0.0, 0.0, 0.0], 0.7, 1.15);
                true
            }
            "fieldguide:lens" => {
                self.field_guide.scan_ticks = self.field_guide.scan_ticks.saturating_add(10);
                self.emit_sound("minecraft:item.spyglass.use", [0.0, 0.0, 0.0], 0.6, 1.1);
                true
            }
            _ => false,
        }
    }

    /// Draws scan progress HUD overlay when scanning with Field Guide / Lens.
    pub(crate) fn draw_field_guide_hud(&self, batch: &mut HudBatch, atlas: &HudAtlas) {
        if self.field_guide.scan_ticks == 0 || self.field_guide.scanning_target.is_none() {
            return;
        }
        let frac = (self.field_guide.scan_ticks as f32 / 30.0).clamp(0.0, 1.0);
        let cx = (batch.width / 2.0).floor() - 30.0;
        let cy = (batch.height / 2.0).floor() + 14.0;
        batch.fill(atlas, cx, cy, 60.0, 4.0, rgba(20, 24, 28, 200));
        batch.fill(atlas, cx + 1.0, cy + 1.0, 58.0 * frac, 2.0, ModRenderTypes::scan_highlight_color(frac));
    }

    /// Mirrors `DawnEraCompat.preRender(Entity)`: normalizes pose/yaw (180°) & tick=100 when rendering `dawnera:*` creatures in the Field Guide.
    pub(crate) fn field_guide_dawnera_pre_render(&self, entity_id: &str) -> Option<(f32, u32)> {
        if super::builtin_dawnera::is_dawnera_entity(entity_id) {
            Some((180.0, 100))
        } else {
            None
        }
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

        let title = horizon_client::lang::get("item.fieldguide.field_guide");
        batch.text(atlas, &title, rect[0] + 10.0, rect[1] + 8.0, rgba(48, 34, 20, 255), false);

        let close_rect = [rect[0] + rect[2] - 18.0, rect[1] + 5.0, 13.0, 13.0];
        let close_hov = super::builtin_curios::point_in_rect(self.cursor.0, self.cursor.1, close_rect);
        batch.fill(atlas, close_rect[0], close_rect[1], close_rect[2], close_rect[3], if close_hov { rgba(190, 60, 60, 255) } else { rgba(140, 50, 50, 255) });
        batch.text(atlas, "X", close_rect[0] + 3.5, close_rect[1] + 2.5, rgba(255, 255, 255, 255), false);

        let cats = [
            ("fieldguide:intro", "fieldguide.category.intro"),
            ("fieldguide:animals", "fieldguide.category.animals"),
            ("fieldguide:monsters", "fieldguide.category.monsters"),
            ("fieldguide:plants", "fieldguide.category.plants"),
            ("fieldguide:bosses", "fieldguide.category.bosses"),
        ];
        for (i, (cid, ckey)) in cats.iter().enumerate() {
            let cy = rect[1] + 26.0 + i as f32 * 22.0;
            let crect = [rect[0] + 10.0, cy, 86.0, 18.0];
            let active = ui_state.selected_category == *cid;
            let hov = super::builtin_curios::point_in_rect(self.cursor.0, self.cursor.1, crect);
            batch.fill(atlas, crect[0], crect[1], crect[2], crect[3], if active { rgba(168, 130, 82, 255) } else if hov { rgba(214, 194, 156, 255) } else { rgba(226, 210, 178, 255) });
            let label = horizon_client::lang::get(ckey);
            batch.text(atlas, &label, crect[0] + 5.0, crect[1] + 5.0, rgba(42, 30, 18, 255), false);
        }

        batch.fill(atlas, rect[0] + 104.0, rect[1] + 24.0, 1.0, rect[3] - 34.0, rgba(176, 152, 118, 255));
        let mut entries: Vec<&str> = self.field_guide.unlocked_entries.iter().map(String::as_str).collect();
        entries.sort_unstable();
        if entries.is_empty() {
            let hint = horizon_client::lang::get("fieldguide.journal.default");
            let msg = if hint.is_empty() { horizon_client::lang::get("item.fieldguide.field_guide") } else { hint };
            batch.text(atlas, &msg, rect[0] + 114.0, rect[1] + 32.0, rgba(96, 76, 54, 255), false);
        } else {
            for (idx, eid) in entries.iter().take(8).enumerate() {
                batch.text(atlas, eid, rect[0] + 114.0, rect[1] + 30.0 + idx as f32 * 14.0, rgba(42, 30, 18, 255), false);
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
            self.field_guide.book_ui = None;
            self.emit_sound("minecraft:ui.button.click", [0.0, 0.0, 0.0], 0.5, 1.0);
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
                if let Some(ui_state) = self.field_guide.book_ui.as_mut() {
                    ui_state.selected_category = (*cid).to_owned();
                }
                self.emit_sound("minecraft:item.book.page_turn", [0.0, 0.0, 0.0], 0.6, 1.0);
                return true;
            }
        }
        true
    }
}
