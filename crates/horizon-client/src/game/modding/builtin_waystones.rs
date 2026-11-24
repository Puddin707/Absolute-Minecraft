//! Native in-engine implementation of Waystones mod for Absolute Minecraft.
//! Allows players to discover, activate, rename, and teleport between Waystone pillars,
//! and use Warp Scrolls / Warp Stones from inventory.

use crate::game::{Game, Hit};
use horizon_client::{
    actions::Action as Mapping,
    hud::{HudBatch, rgba},
    items::ItemStack,
    text::Text,
    ui,
};
use horizon_core::geometry::Vec3;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use winit::event::{ElementState, KeyEvent, MouseButton};
use winit::keyboard::{KeyCode, PhysicalKey};

/// Represents an activated Waystone in the world.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct WaystoneEntry {
    pub id: u64,
    pub name: String,
    pub pos: [i32; 3],
    pub dimension: String,
}

/// Global Waystones state per world.
#[derive(Clone, Debug, Default)]
pub struct WaystoneState {
    pub waystones: Vec<WaystoneEntry>,
    pub loaded: bool,
    pub warp_stone_cooldown: u32,
}

/// State for the currently open Waystone travel UI.
#[derive(Clone, Debug)]
pub struct WaystoneUi {
    pub from_pos: Option<[i32; 3]>,
    pub from_item: bool,
    pub page: usize,
    pub renaming: Option<(u64, String)>,
}

const ITEMS_PER_PAGE: usize = 4;
const DIALOG_W: f32 = 360.0;
const DIALOG_H: f32 = 250.0;
const ROW_H: f32 = 36.0;

impl Game<'_> {
    /// Gets the path to `waystones.json` in the world save root.
    fn waystones_save_path(&self) -> PathBuf {
        let root = &self.save.root;
        // If inside dimensions/<dim>, go up to world root if possible, or use root directly
        if root.ends_with("overworld") || root.ends_with("the_nether") || root.ends_with("the_end") {
            if let Some(parent) = root.parent().and_then(|p| p.parent()) {
                return parent.join("waystones.json");
            }
        }
        root.join("waystones.json")
    }

    /// Loads waystones from the world directory if not yet loaded.
    pub fn ensure_waystones_loaded(&mut self) {
        if self.waystone_state.loaded {
            return;
        }
        self.waystone_state.loaded = true;
        let path = self.waystones_save_path();
        if path.exists() {
            if let Ok(bytes) = std::fs::read(&path) {
                if let Ok(list) = serde_json::from_slice::<Vec<WaystoneEntry>>(&bytes) {
                    self.waystone_state.waystones = list;
                    return;
                }
            }
        }
        self.waystone_state.waystones = Vec::new();
    }

    /// Saves the current waystones list to `waystones.json`.
    pub fn save_waystones_to_disk(&self) {
        let path = self.waystones_save_path();
        if let Ok(bytes) = serde_json::to_vec_pretty(&self.waystone_state.waystones) {
            let _ = std::fs::write(path, bytes);
        }
    }

    /// Checks if a block is a Waystone / Lodestone.
    pub fn is_waystone_block(&self, pos: [i32; 3]) -> bool {
        let state = self.world.block(pos[0], pos[1], pos[2]);
        let name = self.res.facts().get(state).name.to_string();
        name.contains("lodestone") || name.contains("waystone")
    }

    /// Resolves the waystone base block position (handles clicking the upper or lower part).
    pub fn resolve_waystone_pos(&self, pos: [i32; 3]) -> Option<[i32; 3]> {
        if self.is_waystone_block(pos) {
            return Some(pos);
        }
        let below = [pos[0], pos[1] - 1, pos[2]];
        if self.is_waystone_block(below) {
            return Some(below);
        }
        None
    }

    /// Handles right-clicking a block in the world. Returns true if handled as a Waystone interaction.
    pub fn try_interact_waystone(&mut self, hit: &Hit) -> horizon_client::Result<bool> {
        let Some(pos) = self.resolve_waystone_pos(hit.pos) else {
            return Ok(false);
        };

        self.ensure_waystones_loaded();
        let existing_idx = self
            .waystone_state
            .waystones
            .iter()
            .position(|w| w.pos == pos);

        match existing_idx {
            None => {
                // Activate a new Waystone!
                let count = self.waystone_state.waystones.len() + 1;
                let default_name = format!("Trụ Đá #{count} [{}; {}]", pos[0], pos[2]);
                let now_id = std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .map(|d| d.as_millis() as u64)
                    .unwrap_or(count as u64);

                let entry = WaystoneEntry {
                    id: now_id,
                    name: default_name.clone(),
                    pos,
                    dimension: self.dim.id().to_string(),
                };

                self.waystone_state.waystones.push(entry);
                self.save_waystones_to_disk();

                // Sound & particle effects
                self.audio.play(
                    "minecraft:block.beacon.activate",
                    Some([pos[0] as f64, pos[1] as f64, pos[2] as f64]),
                    1.0,
                    1.0,
                );
                self.enderman_teleport_particles(pos, 0);

                let msg = format!("§a✨ Đã kích hoạt {default_name}!");
                self.send_overlay_message(Text::literal(msg));
                self.open_waystone_ui(Some(pos), false);
                self.swing_arm();
                Ok(true)
            }
            Some(idx) => {
                // Already activated!
                let is_sneaking = self.keys.held(Mapping::Sneak);
                let hands_empty = self.held().is_none();

                if is_sneaking && hands_empty {
                    // Shift + Right-Click with empty hands: open Rename mode directly
                    let entry = self.waystone_state.waystones[idx].clone();
                    self.open_waystone_ui(Some(pos), false);
                    if let Some(ui) = self.waystone_ui.as_mut() {
                        ui.renaming = Some((entry.id, entry.name));
                    }
                } else {
                    // Normal Right-Click: open Waystone travel UI
                    self.open_waystone_ui(Some(pos), false);
                }
                self.swing_arm();
                Ok(true)
            }
        }
    }

    /// Handles right-clicking an item in hand. Returns true if used as a Warp Scroll or Warp Stone.
    pub fn try_use_waystone_item(&mut self, stack: &ItemStack) -> horizon_client::Result<bool> {
        let custom = stack.custom_name().unwrap_or_default();
        let item_id = &*stack.item;

        let is_scroll = custom.contains("Warp Scroll")
            || custom.contains("Cuộn Giấy Dịch Chuyển")
            || item_id.contains("warp_scroll");
        let is_stone = custom.contains("Warp Stone")
            || custom.contains("Đá Dịch Chuyển")
            || item_id.contains("warp_stone");

        if !is_scroll && !is_stone {
            return Ok(false);
        }

        self.ensure_waystones_loaded();
        if self.waystone_state.waystones.is_empty() {
            self.send_overlay_message(Text::literal(
                "§cChưa có Waystone nào được kích hoạt trong thế giới!",
            ));
            return Ok(true);
        }

        if is_stone && self.waystone_state.warp_stone_cooldown > 0 {
            let seconds = (self.waystone_state.warp_stone_cooldown + 19) / 20;
            self.send_overlay_message(Text::literal(format!(
                "§c⏳ Đá Dịch Chuyển đang hồi chiêu ({seconds}s)!"
            )));
            return Ok(true);
        }

        self.open_waystone_ui(None, true);
        Ok(true)
    }

    /// Opens the Waystone travel UI.
    pub fn open_waystone_ui(&mut self, from_pos: Option<[i32; 3]>, from_item: bool) {
        self.ensure_waystones_loaded();
        self.keys.clear();
        self.right = false;
        self.left = false;
        self.capture(false);
        self.waystone_ui = Some(WaystoneUi {
            from_pos,
            from_item,
            page: 0,
            renaming: None,
        });
    }

    /// Closes the Waystone travel UI.
    pub fn close_waystone_ui(&mut self) {
        self.waystone_ui = None;
        self.capture(true);
    }

    /// Teleports the player safely to a target Waystone.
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

        let curr_pos = self.player.as_ref().map(|p| p.position);
        if let Some(cp) = curr_pos {
            let dx = cp.x - (dest.pos[0] as f64 + 0.5);
            let dy = cp.y - (dest.pos[1] as f64 + 1.0);
            let dz = cp.z - (dest.pos[2] as f64 + 0.5);
            if (dx * dx + dy * dy + dz * dz) < 4.0 {
                self.send_overlay_message(Text::literal("§eBạn đã ở ngay cạnh Waystone này rồi!"));
                return;
            }
        }

        // Play origin departure sound and particles
        if let Some(cp) = curr_pos {
            self.audio.play(
                "minecraft:entity.enderman.teleport",
                Some([cp.x, cp.y, cp.z]),
                1.0,
                1.0,
            );
            self.enderman_teleport_particles([cp.x as i32, cp.y as i32, cp.z as i32], 0);
        }

        // Determine safe landing spot:
        // Try on top of the Waystone block (x + 0.5, y + 1.0, z + 0.5)
        let top_y = dest.pos[1] + 1;
        let mut spawn_x = dest.pos[0] as f64 + 0.5;
        let mut spawn_y = top_y as f64;
        let mut spawn_z = dest.pos[2] as f64 + 0.5;

        // If block above is solid, check horizontal sides
        let above_state = self.world.block(dest.pos[0], top_y, dest.pos[2]);
        let above_facts = self.res.facts().get(above_state);
        if above_facts.full_collision {
            for [ox, oz] in [[1, 0], [-1, 0], [0, 1], [0, -1]] {
                let side_state = self.world.block(dest.pos[0] + ox, dest.pos[1], dest.pos[2] + oz);
                let side_facts = self.res.facts().get(side_state);
                if !side_facts.full_collision {
                    spawn_x = (dest.pos[0] + ox) as f64 + 0.5;
                    spawn_y = dest.pos[1] as f64;
                    spawn_z = (dest.pos[2] + oz) as f64 + 0.5;
                    break;
                }
            }
        }

        let target_vec = Vec3::new(spawn_x, spawn_y, spawn_z);

        // Move player
        if let Some(p) = self.player.as_mut() {
            p.position = target_vec;
            p.velocity = Vec3::ZERO;
            p.ground.on_ground = true;
            p.teleported = true;
        }
        self.previous_position = target_vec;

        // Play destination arrival sound and particles
        self.audio.play(
            "minecraft:entity.enderman.teleport",
            Some([spawn_x, spawn_y, spawn_z]),
            1.0,
            1.0,
        );
        self.enderman_teleport_particles([dest.pos[0], dest.pos[1], dest.pos[2]], 0);

        // Check if opened from scroll -> consume 1 scroll
        let from_item = self.waystone_ui.as_ref().map_or(false, |u| u.from_item);
        if from_item {
            let is_stone = self
                .held()
                .and_then(|s| s.custom_name())
                .map_or(false, |c| c.contains("Warp Stone") || c.contains("Đá Dịch Chuyển"));

            if is_stone {
                // Apply 5-second cooldown
                self.waystone_state.warp_stone_cooldown = 100;
            } else if !self.creative {
                // Consume 1 scroll
                if let Some(stack) = self.held_mut() {
                    if stack.count > 1 {
                        stack.count -= 1;
                    } else {
                        *self.held_mut() = None;
                    }
                }
            }
        }

        self.close_waystone_ui();
        self.send_overlay_message(Text::literal(format!(
            "§a✨ Đã dịch chuyển thành công đến: {}!",
            dest.name
        )));
    }

    /// Called when a block is broken in world. If it's a Waystone, unregisters it.
    pub fn on_waystone_destroyed(&mut self, pos: [i32; 3]) {
        self.ensure_waystones_loaded();
        if let Some(idx) = self
            .waystone_state
            .waystones
            .iter()
            .position(|w| w.pos == pos)
        {
            let removed = self.waystone_state.waystones.remove(idx);
            self.save_waystones_to_disk();
            self.send_overlay_message(Text::literal(format!(
                "§cTrụ Dịch Chuyển '{}' đã bị phá vỡ!",
                removed.name
            )));
        }
    }

    /// Renders the Waystone travel screen.
    pub fn draw_waystone_screen(&mut self, batch: &mut HudBatch) {
        let Some(ui_state) = self.waystone_ui.as_ref() else {
            return;
        };
        let atlas = &self.gui.atlas;
        let (w, h) = (batch.width, batch.height);

        // Draw dark menu background
        ui::menu_background(batch, atlas, 0.0, 0.0, w, h, true);

        let dialog_x = ((w - DIALOG_W) / 2.0).floor();
        let dialog_y = ((h - DIALOG_H) / 2.0).floor();

        // Background panel
        batch.fill(
            atlas,
            dialog_x,
            dialog_y,
            DIALOG_W,
            DIALOG_H,
            rgba(20, 24, 32, 235),
        );
        // Outer border
        batch.fill(atlas, dialog_x, dialog_y, DIALOG_W, 2.0, rgba(90, 120, 180, 255));
        batch.fill(
            atlas,
            dialog_x,
            dialog_y + DIALOG_H - 2.0,
            DIALOG_W,
            2.0,
            rgba(90, 120, 180, 255),
        );
        batch.fill(atlas, dialog_x, dialog_y, 2.0, DIALOG_H, rgba(90, 120, 180, 255));
        batch.fill(
            atlas,
            dialog_x + DIALOG_W - 2.0,
            dialog_y,
            2.0,
            DIALOG_H,
            rgba(90, 120, 180, 255),
        );

        // Header Title
        let title = "🔮 MẠNG LƯỚI WAYSTONES (TRỤ DỊCH CHUYỂN) 🔮";
        let tw = HudBatch::text_width(atlas, title);
        batch.text(
            atlas,
            title,
            (dialog_x + (DIALOG_W - tw) / 2.0).floor(),
            dialog_y + 10.0,
            0xFFFFAA00,
            true,
        );

        // Subtitle / context
        let sub = if ui_state.from_item {
            "Sử dụng Cuộn Dịch Chuyển - Chọn điểm đến:"
        } else if let Some(_fp) = ui_state.from_pos {
            "Đang ở Waystone hiện tại:"
        } else {
            "Danh sách các điểm dịch chuyển đã kích hoạt:"
        };
        batch.text(
            atlas,
            sub,
            dialog_x + 16.0,
            dialog_y + 26.0,
            0xFFAAAAAA,
            true,
        );

        // Horizontal separator under header
        batch.fill(
            atlas,
            dialog_x + 10.0,
            dialog_y + 38.0,
            DIALOG_W - 20.0,
            1.0,
            rgba(70, 80, 100, 200),
        );

        // Check if renaming dialog is open
        if let Some((_id, buffer)) = &ui_state.renaming {
            let box_y = dialog_y + 70.0;
            let prompt = "§6Nhập tên mới cho Trụ Dịch Chuyển:";
            batch.text(atlas, prompt, dialog_x + 20.0, box_y, u32::MAX, true);

            // Input field background
            let field_y = box_y + 18.0;
            batch.fill(
                atlas,
                dialog_x + 20.0,
                field_y,
                DIALOG_W - 40.0,
                24.0,
                rgba(0, 0, 0, 200),
            );
            batch.fill(
                atlas,
                dialog_x + 20.0,
                field_y + 23.0,
                DIALOG_W - 40.0,
                1.0,
                0xFF55FF55,
            );

            // Text inside input
            let display_txt = format!("{buffer}_");
            batch.text(
                atlas,
                &display_txt,
                dialog_x + 26.0,
                field_y + 6.0,
                u32::MAX,
                true,
            );

            // Buttons: Save & Cancel
            let btn_y = field_y + 35.0;
            let save_hover = ui::hovered(self.cursor, dialog_x + 40.0, btn_y, 120.0, 20.0);
            ui::button(
                batch,
                atlas,
                dialog_x + 40.0,
                btn_y,
                120.0,
                20.0,
                &Text::literal("✔ Lưu Tên"),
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
                &Text::literal("✖ Hủy"),
                true,
                cancel_hover,
            );
            return;
        }

        // Normal List Mode
        let total = self.waystone_state.waystones.len();
        if total == 0 {
            let tip1 = "§7Chưa có Waystone nào được kích hoạt.";
            let tip2 = "§eHãy đặt một Lodestone/Waystone trong thế giới và chuột phải để kích hoạt!";
            batch.text(atlas, tip1, dialog_x + 20.0, dialog_y + 60.0, u32::MAX, true);
            batch.text(atlas, tip2, dialog_x + 20.0, dialog_y + 80.0, u32::MAX, true);
        } else {
            let player_pos = self.player.as_ref().map(|p| p.position);
            let start = ui_state.page * ITEMS_PER_PAGE;
            let end = (start + ITEMS_PER_PAGE).min(total);

            for (i, entry) in self.waystone_state.waystones[start..end]
                .iter()
                .enumerate()
            {
                let row_y = dialog_y + 44.0 + i as f32 * ROW_H;
                let is_current = ui_state.from_pos == Some(entry.pos);

                // Row hover & background
                let row_hover =
                    ui::hovered(self.cursor, dialog_x + 12.0, row_y, DIALOG_W - 24.0, ROW_H - 4.0);
                let row_bg = if is_current {
                    rgba(40, 60, 40, 180)
                } else if row_hover {
                    rgba(50, 60, 80, 160)
                } else {
                    rgba(30, 35, 45, 120)
                };
                batch.fill(
                    atlas,
                    dialog_x + 12.0,
                    row_y,
                    DIALOG_W - 24.0,
                    ROW_H - 4.0,
                    row_bg,
                );

                // Distance calculation
                let dist_str = if let Some(p) = player_pos {
                    let dx = p.x - entry.pos[0] as f64;
                    let dz = p.z - entry.pos[2] as f64;
                    let dist = (dx * dx + dz * dz).sqrt() as i32;
                    format!("{dist}m")
                } else {
                    "?m".to_string()
                };

                // Entry Text: Name & coords
                let name_color = if is_current { 0xFF55FF55 } else { 0xFFFFFF55 };
                batch.text(
                    atlas,
                    &format!("🏛️ {}", entry.name),
                    dialog_x + 18.0,
                    row_y + 4.0,
                    name_color,
                    true,
                );

                let info = format!(
                    "[{}; {}; {}]  •  Cách {}",
                    entry.pos[0], entry.pos[1], entry.pos[2], dist_str
                );
                batch.text(atlas, &info, dialog_x + 18.0, row_y + 17.0, 0xFFAAAAAA, true);

                // Action button: Rename or Teleport
                let btn_x = dialog_x + DIALOG_W - 105.0;
                let btn_y = row_y + 4.0;
                let btn_w = 88.0;
                let btn_h = 22.0;
                let btn_hover = ui::hovered(self.cursor, btn_x, btn_y, btn_w, btn_h);

                if is_current {
                    ui::button(
                        batch,
                        atlas,
                        btn_x,
                        btn_y,
                        btn_w,
                        btn_h,
                        &Text::literal("✏ Đổi Tên"),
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
                        &Text::literal("🚀 Dịch Chuyển"),
                        true,
                        btn_hover,
                    );
                }
            }
        }

        // Separator above footer
        batch.fill(
            atlas,
            dialog_x + 10.0,
            dialog_y + DIALOG_H - 40.0,
            DIALOG_W - 20.0,
            1.0,
            rgba(70, 80, 100, 200),
        );

        // Footer buttons: Prev / Next page & Close
        let foot_y = dialog_y + DIALOG_H - 32.0;
        let pages = (total + ITEMS_PER_PAGE - 1) / ITEMS_PER_PAGE;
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

            let page_text = format!("{}/{}", ui_state.page + 1, pages.max(1));
            batch.text(
                atlas,
                &page_text,
                dialog_x + 85.0,
                foot_y + 5.0,
                0xFFAAAAAA,
                true,
            );

            let next_active = ui_state.page + 1 < pages;
            let next_hover =
                next_active && ui::hovered(self.cursor, dialog_x + 120.0, foot_y, 60.0, 20.0);
            ui::button(
                batch,
                atlas,
                dialog_x + 120.0,
                foot_y,
                60.0,
                20.0,
                &Text::literal("Sau >"),
                next_active,
                next_hover,
            );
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
            &Text::literal("✖ Đóng (ESC)"),
            true,
            close_hover,
        );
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
        let dialog_x = ((w - DIALOG_W) / 2.0).floor();
        let dialog_y = ((h - DIALOG_H) / 2.0).floor();
        let (mx, my) = self.cursor;

        let inside =
            |x: f32, y: f32, bw: f32, bh: f32| mx >= x && my >= y && mx < x + bw && my < y + bh;

        // If in renaming mode
        if let Some((target_id, buffer)) = &ui_state.renaming {
            let field_y = dialog_y + 88.0;
            let btn_y = field_y + 35.0;

            // Save button
            if inside(dialog_x + 40.0, btn_y, 120.0, 20.0) {
                let new_name = buffer.trim().to_string();
                if !new_name.is_empty() {
                    if let Some(w) = self
                        .waystone_state
                        .waystones
                        .iter_mut()
                        .find(|e| e.id == *target_id)
                    {
                        w.name = new_name.clone();
                        self.save_waystones_to_disk();
                        self.send_overlay_message(Text::literal(format!(
                            "§a✔ Đã đổi tên thành: {new_name}!"
                        )));
                    }
                }
                if let Some(ui) = self.waystone_ui.as_mut() {
                    ui.renaming = None;
                }
                self.audio
                    .play("minecraft:ui.button.click", None, 0.25, 1.0);
                return;
            }

            // Cancel button
            if inside(dialog_x + DIALOG_W - 160.0, btn_y, 120.0, 20.0) {
                if let Some(ui) = self.waystone_ui.as_mut() {
                    ui.renaming = None;
                }
                self.audio
                    .play("minecraft:ui.button.click", None, 0.25, 1.0);
                return;
            }
            return;
        }

        // Close button
        let foot_y = dialog_y + DIALOG_H - 32.0;
        let close_x = dialog_x + DIALOG_W - 100.0;
        if inside(close_x, foot_y, 85.0, 20.0) {
            self.audio
                .play("minecraft:ui.button.click", None, 0.25, 1.0);
            self.close_waystone_ui();
            return;
        }

        // Pagination buttons
        let total = self.waystone_state.waystones.len();
        let pages = (total + ITEMS_PER_PAGE - 1) / ITEMS_PER_PAGE;
        if pages > 1 {
            // Prev button
            if ui_state.page > 0 && inside(dialog_x + 14.0, foot_y, 60.0, 20.0) {
                if let Some(ui) = self.waystone_ui.as_mut() {
                    ui.page -= 1;
                }
                self.audio
                    .play("minecraft:ui.button.click", None, 0.25, 1.0);
                return;
            }
            // Next button
            if ui_state.page + 1 < pages && inside(dialog_x + 120.0, foot_y, 60.0, 20.0) {
                if let Some(ui) = self.waystone_ui.as_mut() {
                    ui.page += 1;
                }
                self.audio
                    .play("minecraft:ui.button.click", None, 0.25, 1.0);
                return;
            }
        }

        // Row Action Buttons
        let start = ui_state.page * ITEMS_PER_PAGE;
        let end = (start + ITEMS_PER_PAGE).min(total);

        for (i, entry) in self.waystone_state.waystones[start..end]
            .iter()
            .enumerate()
        {
            let row_y = dialog_y + 44.0 + i as f32 * ROW_H;
            let btn_x = dialog_x + DIALOG_W - 105.0;
            let btn_y = row_y + 4.0;
            let btn_w = 88.0;
            let btn_h = 22.0;

            if inside(btn_x, btn_y, btn_w, btn_h) {
                let is_current = ui_state.from_pos == Some(entry.pos);
                let entry_id = entry.id;
                let entry_name = entry.name.clone();

                self.audio
                    .play("minecraft:ui.button.click", None, 0.25, 1.0);

                if is_current {
                    // Open renaming mode
                    if let Some(ui) = self.waystone_ui.as_mut() {
                        ui.renaming = Some((entry_id, entry_name));
                    }
                } else {
                    // Teleport!
                    self.teleport_to_waystone(entry_id);
                }
                return;
            }
        }
    }

    /// Handles keyboard input while Waystone UI is open. Returns true if consumed.
    pub fn waystone_key(&mut self, event: &KeyEvent) -> bool {
        if event.state != ElementState::Pressed {
            return false;
        }

        let key = match event.physical_key {
            PhysicalKey::Code(k) => Some(k),
            _ => None,
        };

        // ESC always closes UI (or exits renaming mode)
        if key == Some(KeyCode::Escape) {
            if let Some(ui) = self.waystone_ui.as_mut() {
                if ui.renaming.is_some() {
                    ui.renaming = None;
                    return true;
                }
            }
            self.close_waystone_ui();
            return true;
        }

        // 'E' key closes UI when not in renaming mode
        if key == Some(KeyCode::KeyE) {
            let is_renaming = self.waystone_ui.as_ref().map_or(false, |u| u.renaming.is_some());
            if !is_renaming {
                self.close_waystone_ui();
                return true;
            }
        }

        // If in renaming mode, handle typing into buffer
        if let Some(ui) = self.waystone_ui.as_mut() {
            if let Some((target_id, buffer)) = &mut ui.renaming {
                match key {
                    Some(KeyCode::Backspace) => {
                        buffer.pop();
                        return true;
                    }
                    Some(KeyCode::Enter) => {
                        let new_name = buffer.trim().to_string();
                        let target_id = *target_id;
                        if !new_name.is_empty() {
                            if let Some(w) = self
                                .waystone_state
                                .waystones
                                .iter_mut()
                                .find(|e| e.id == target_id)
                            {
                                w.name = new_name.clone();
                                self.save_waystones_to_disk();
                                self.send_overlay_message(Text::literal(format!(
                                    "§a✔ Đã đổi tên thành: {new_name}!"
                                )));
                            }
                        }
                        if let Some(ui) = self.waystone_ui.as_mut() {
                            ui.renaming = None;
                        }
                        return true;
                    }
                    _ => {
                        if let Some(text) = event.text.as_deref() {
                            for c in text.chars() {
                                if !c.is_control() && buffer.chars().count() < 30 {
                                    buffer.push(c);
                                }
                            }
                            return true;
                        }
                    }
                }
            }
        }

        false
    }

    /// Handles mouse wheel scrolling for page navigation.
    pub fn waystone_scroll(&mut self, delta: winit::event::MouseScrollDelta) {
        let Some(ui) = self.waystone_ui.as_mut() else {
            return;
        };
        let total = self.waystone_state.waystones.len();
        let pages = (total + ITEMS_PER_PAGE - 1) / ITEMS_PER_PAGE;
        if pages <= 1 {
            return;
        }

        let dy = match delta {
            winit::event::MouseScrollDelta::LineDelta(_, y) => y,
            winit::event::MouseScrollDelta::PixelDelta(p) => p.y as f32,
        };

        if dy < 0.0 && ui.page + 1 < pages {
            ui.page += 1;
        } else if dy > 0.0 && ui.page > 0 {
            ui.page -= 1;
        }
    }

    /// Ticks cooldowns for Waystone items (called every game tick).
    pub fn tick_waystones(&mut self) {
        if self.waystone_state.warp_stone_cooldown > 0 {
            self.waystone_state.warp_stone_cooldown -= 1;
        }
    }
}
