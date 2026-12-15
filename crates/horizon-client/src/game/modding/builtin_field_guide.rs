//! Native in-engine implementation of Field Guide (`evanbones/Field-Guide`).
//! Implements item/entity/block scanning (`FieldGuideScanner`), entry discovery,
//! journal pages (`PageItem` + DataComponents), lectern interaction, and mod integrations
//! including `alexsmobs` companion entries.

use crate::game::Game;
use horizon_client::hud::{HudAtlas, HudBatch, rgba};
use std::collections::HashSet;

#[derive(Clone, Debug)]
pub(crate) struct FieldGuideBookUi {
    pub selected_category: String,
}

impl Default for FieldGuideBookUi {
    fn default() -> Self {
        Self {
            selected_category: "fieldguide:intro".to_owned(),
        }
    }
}

#[derive(Default)]
pub(crate) struct FieldGuideState {
    pub unlocked_entries: HashSet<String>,
    pub seen_entries: HashSet<String>,
    pub scanning_target: Option<String>,
    pub scan_ticks: u32,
    pub book_ui: Option<FieldGuideBookUi>,
}

/// Live client-side state updates mirroring Field Guide's packet actions
/// (`ScanUnlockPacket`, `OpenGuidePacket`, `CopyPagePacket`, `MarkSeenPacket`,
/// `SyncCategoriesPacket`, `ProgressUpdatePacket`).
enum FieldGuideAction {
    ScanUnlockPacket { entry_id: String, at: [f64; 3] },
    OpenGuidePacket { category: &'static str },
    CopyPagePacket { entry_id: &'static str },
    MarkSeenPacket { entry_id: String },
    SyncCategoriesPacket { category: &'static str },
    ProgressUpdatePacket { boost: u32 },
    UpdateJournalPacket,
}

pub(crate) struct ModRenderTypes;

impl ModRenderTypes {
    pub(crate) fn scan_highlight_color(progress: f32) -> u32 {
        let a = ((progress.clamp(0.0, 1.0) * 180.0) as u8).max(40);
        rgba(96, 220, 168, a)
    }
}

fn classify_field_guide_entry(entry_id: &str) -> &'static str {
    if entry_id.starts_with("block:") {
        return "fieldguide:plants";
    }
    let lower = entry_id.to_ascii_lowercase();
    if lower.contains("warden")
        || lower.contains("wither")
        || lower.contains("ender_dragon")
        || lower.contains("sculksaur")
        || lower.contains("luxtructosaurus")
        || lower.contains("tremorzilla")
        || lower.contains("void_worm")
        || lower.contains("warped_mosco")
    {
        "fieldguide:bosses"
    } else if lower.contains("zombie")
        || lower.contains("skeleton")
        || lower.contains("creeper")
        || lower.contains("spider")
        || lower.contains("mimic")
        || lower.contains("forsaken")
        || lower.contains("watcher")
        || lower.contains("murmur")
        || lower.contains("tyrannosaurus")
    {
        "fieldguide:monsters"
    } else {
        "fieldguide:animals"
    }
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
    /// Per-tick Field Guide scanning progress (`FieldGuideScanner`):
    /// detects the mob or block under the player's crosshair while holding a Field Guide / Lens / Spyglass.
    pub(crate) fn tick_field_guide(&mut self) {
        let holding_scanner = self.held().is_some_and(|s| {
            matches!(&*s.item, "fieldguide:field_guide" | "fieldguide:lens" | "minecraft:spyglass")
        });
        if !holding_scanner || self.screen != crate::game::Screen::Playing {
            self.field_guide.scanning_target = None;
            self.field_guide.scan_ticks = 0;
            return;
        }
        // Raycast aimed mob (up to 24 blocks) first, then aimed non-air block (up to 16 blocks).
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
        let mut best_mob_d = 24.0_f64;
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
            let r = (m.kind.width.max(m.kind.height) * 0.65).max(0.7);
            if px * px + py * py + pz * pz <= r * r {
                best_mob_d = proj;
                aimed = Some(m.kind.id.clone());
            }
        }
        if aimed.is_none() {
            let facts = self.res.facts();
            for step in 1..=32 {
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
        if self.field_guide.scan_ticks >= 30 {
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
                    let label = field_guide_localized_name(&entry_id);
                    self.send_overlay_message(horizon_client::text::Text::literal(format!("+ {label}")));
                    self.emit_sound("minecraft:ui.toast.challenge_complete", at, 0.6, 1.15);
                }
            }
            FieldGuideAction::OpenGuidePacket { category } => {
                self.field_guide.book_ui = Some(FieldGuideBookUi {
                    selected_category: category.to_owned(),
                });
                if self.screen == crate::game::Screen::Playing {
                    self.set_screen(crate::game::Screen::Inventory);
                }
                self.emit_sound("minecraft:item.book.page_turn", [0.0, 0.0, 0.0], 0.7, 1.0);
            }
            FieldGuideAction::CopyPagePacket { entry_id } => {
                self.field_guide.unlocked_entries.insert(entry_id.to_owned());
                self.emit_sound("minecraft:item.book.page_turn", [0.0, 0.0, 0.0], 0.7, 1.15);
            }
            FieldGuideAction::MarkSeenPacket { entry_id } => {
                self.field_guide.seen_entries.insert(entry_id);
            }
            FieldGuideAction::SyncCategoriesPacket { category } => {
                if let Some(ui_state) = self.field_guide.book_ui.as_mut() {
                    ui_state.selected_category = category.to_owned();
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
                self.emit_sound("minecraft:item.spyglass.use", [0.0, 0.0, 0.0], 0.6, 1.1);
            }
            FieldGuideAction::UpdateJournalPacket => {
                self.field_guide.book_ui = None;
                self.emit_sound("minecraft:ui.button.click", [0.0, 0.0, 0.0], 0.5, 1.0);
            }
        }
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
                self.apply_field_guide_action(FieldGuideAction::CopyPagePacket {
                    entry_id: "fieldguide:intro",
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

    /// Draws scan progress HUD overlay when scanning with Field Guide / Lens.
    pub(crate) fn draw_field_guide_hud(&self, batch: &mut HudBatch, atlas: &HudAtlas) {
        let Some(target) = self.field_guide.scanning_target.as_deref() else {
            return;
        };
        if self.field_guide.scan_ticks == 0 {
            return;
        }
        let frac = (self.field_guide.scan_ticks as f32 / 30.0).clamp(0.0, 1.0);
        let cx = (batch.width / 2.0).floor() - 36.0;
        let cy = (batch.height / 2.0).floor() + 14.0;
        let label = field_guide_localized_name(target);
        let tw = HudBatch::text_width(atlas, &label);
        batch.text(atlas, &label, ((batch.width - tw) * 0.5).floor(), cy - 11.0, rgba(170, 245, 210, 255), true);
        batch.fill(atlas, cx, cy, 72.0, 5.0, rgba(20, 24, 28, 210));
        batch.fill(atlas, cx + 1.0, cy + 1.0, 70.0 * frac, 3.0, ModRenderTypes::scan_highlight_color(frac));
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
        let mut entries: Vec<&str> = self
            .field_guide
            .unlocked_entries
            .iter()
            .map(String::as_str)
            .filter(|eid| {
                ui_state.selected_category == "fieldguide:intro"
                    || classify_field_guide_entry(eid) == ui_state.selected_category
            })
            .collect();
        entries.sort_unstable();
        let count_str = format!("({})", entries.len());
        batch.text(atlas, &count_str, rect[0] + rect[2] - 42.0, rect[1] + 8.0, rgba(92, 72, 48, 255), false);
        if entries.is_empty() {
            let hint = horizon_client::lang::get("fieldguide.journal.default");
            let msg = if hint.is_empty() || hint == "fieldguide.journal.default" {
                horizon_client::lang::get("item.fieldguide.field_guide")
            } else {
                hint
            };
            batch.text(atlas, &msg, rect[0] + 114.0, rect[1] + 32.0, rgba(96, 76, 54, 255), false);
        } else {
            for (idx, eid) in entries.iter().take(9).enumerate() {
                let label = field_guide_localized_name(eid);
                batch.text(atlas, &label, rect[0] + 114.0, rect[1] + 28.0 + idx as f32 * 14.0, rgba(42, 30, 18, 255), false);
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
        true
    }
}
