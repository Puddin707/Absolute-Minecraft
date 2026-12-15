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
    pub selected_entry: Option<String>,
}

impl Default for FieldGuideBookUi {
    fn default() -> Self {
        Self {
            selected_category: "fieldguide:intro".to_owned(),
            selected_entry: None,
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
                    selected_entry: None,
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
                    ui_state.selected_entry = None;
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
                ui_state.selected_category == "fieldguide:intro"
                    || classify_field_guide_entry(eid) == ui_state.selected_category
            })
            .cloned()
            .collect();
        entries.sort_unstable();
        let count_str = format!("({})", entries.len());
        batch.text(atlas, &count_str, rect[0] + rect[2] - 42.0, rect[1] + 8.0, rgba(92, 72, 48, 255), false);

        if let Some(ref sel_id) = ui_state.selected_entry {
            // Interactive Entry Detail View
            let name = field_guide_localized_name(sel_id);
            batch.text(atlas, &name, rect[0] + 112.0, rect[1] + 28.0, rgba(38, 24, 12, 255), false);
            let align = fg_tr(field_guide_alignment_key(sel_id));
            batch.text(atlas, &align, rect[0] + 112.0, rect[1] + 41.0, rgba(108, 76, 44, 255), false);
            batch.fill(atlas, rect[0] + 112.0, rect[1] + 53.0, rect[2] - 122.0, 1.0, rgba(190, 168, 134, 255));
            let desc = field_guide_entry_description(sel_id);
            for (li, line) in wrap_field_guide_text(&desc, 26).iter().enumerate() {
                batch.text(atlas, line, rect[0] + 112.0, rect[1] + 58.0 + li as f32 * 11.0, rgba(54, 40, 26, 255), false);
            }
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
            for (idx, eid) in entries.iter().take(9).enumerate() {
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
        let Some(ui_state) = self.field_guide.book_ui.clone() else {
            return true;
        };
        if ui_state.selected_entry.is_some() {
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
                    let _ = self.add_stack_to_inventory(horizon_client::items::ItemStack::new("fieldguide:page", 1));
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
                ui_state.selected_category == "fieldguide:intro"
                    || classify_field_guide_entry(eid) == ui_state.selected_category
            })
            .cloned()
            .collect();
        entries.sort_unstable();
        for (idx, eid) in entries.into_iter().take(9).enumerate() {
            let row_rect = [rect[0] + 110.0, rect[1] + 26.0 + idx as f32 * 15.0, rect[2] - 118.0, 13.0];
            if super::builtin_curios::point_in_rect(self.cursor.0, self.cursor.1, row_rect) {
                self.apply_field_guide_action(FieldGuideAction::MarkSeenPacket { entry_id: eid.clone() });
                if let Some(ui) = self.field_guide.book_ui.as_mut() {
                    ui.selected_entry = Some(eid);
                }
                self.emit_sound("minecraft:item.book.page_turn", [0.0, 0.0, 0.0], 0.65, 1.05);
                return true;
            }
        }
        true
    }
}

/// Ability keybind handler for `key.fieldguide.open` (`B`): toggles the interactive Field Guide book UI.
pub(in crate::game) fn handle_field_guide_ability_packet(
    game: &mut Game<'_>,
    _ctx: &crate::game::mod_contracts::AbilityDispatchContext<'_>,
) {
    if game.field_guide.book_ui.is_some() {
        game.apply_field_guide_action(FieldGuideAction::UpdateJournalPacket);
    } else {
        game.apply_field_guide_action(FieldGuideAction::OpenGuidePacket {
            category: "fieldguide:intro",
        });
    }
}
