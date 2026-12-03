//! Native in-engine Curios API (30 accessory slots) for Absolute Minecraft.
//! Provides a 6x5 (30-slot) Curios panel toggled from the player's Inventory
//! or Creative screen, persistent per-world storage, and helper queries for
//! accessory mods like Artifacts.

use crate::game::{Game, Screen};
use horizon_client::{hud::HudBatch, items::ItemStack, lang, text::Text};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::PathBuf;

pub const CURIOS_SLOT_COUNT: usize = 30;
const CURIOS_COLS: usize = 6;
const CURIOS_ROWS: usize = 5;
const SLOT_SIZE: f32 = 18.0;
const PAD: f32 = 7.0;
const HEADER_H: f32 = 16.0;

#[derive(Clone, Serialize, Deserialize)]
struct SavedCurioEntry {
    slot: usize,
    item: String,
    count: u32,
    #[serde(default)]
    damage: u32,
}

pub(crate) struct CuriosState {
    pub slots: Vec<Option<ItemStack>>,
    pub open: bool,
    pub relic_xp: HashMap<String, u32>,
    loaded_dir: Option<PathBuf>,
}

impl Default for CuriosState {
    fn default() -> Self {
        Self {
            slots: vec![None; CURIOS_SLOT_COUNT],
            open: false,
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

fn is_curio_item(item: &str) -> bool {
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

    fn curios_save_path(&self) -> Option<PathBuf> {
        let root = self.world_save_root();
        (!root.as_os_str().is_empty()).then(|| root.join("curios_slots.json"))
    }

    pub(crate) fn ensure_curios_loaded(&mut self) {
        let dir = self.world_save_root();
        if dir.as_os_str().is_empty() || self.curios.loaded_dir.as_ref() == Some(&dir) {
            return;
        }
        self.curios.loaded_dir = Some(dir.clone());
        self.curios.slots = vec![None; CURIOS_SLOT_COUNT];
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
        let Some(path) = self.curios_save_path() else {
            return;
        };
        let Ok(raw) = std::fs::read_to_string(path) else {
            return;
        };
        let Ok(entries) = serde_json::from_str::<Vec<SavedCurioEntry>>(&raw) else {
            return;
        };
        for e in entries {
            if e.slot < CURIOS_SLOT_COUNT && e.count > 0 {
                let mut st = ItemStack::new(&e.item, e.count);
                st.damage = e.damage;
                self.curios.slots[e.slot] = Some(st);
            }
        }
    }

    pub(crate) fn save_curios_to_disk(&self) {
        let Some(path) = self.curios_save_path() else {
            return;
        };
        let entries: Vec<SavedCurioEntry> = self
            .curios
            .slots
            .iter()
            .enumerate()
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
        let xp_path = self.world_save_root().join("reliquified_xp.json");
        if !self.world_save_root().as_os_str().is_empty()
            && let Ok(json) = serde_json::to_string_pretty(&self.curios.relic_xp)
        {
            let _ = std::fs::write(xp_path, json);
        }
        let prog_path = self.world_save_root().join("relics_progress.json");
        if !self.world_save_root().as_os_str().is_empty()
            && let Ok(json) = serde_json::to_string_pretty(&self.relics.progress)
        {
            let _ = std::fs::write(prog_path, json);
        }
    }

    fn curios_screen_open(&self) -> bool {
        self.creative_inventory_open()
            || (self.screen == Screen::Inventory
                && self.container.is_none()
                && self.station.is_none()
                && self.craft_size != 3
                && !self.mount_active())
    }

    pub(crate) fn curios_wants_touch_at(&self, batch: &HudBatch, x: f32, y: f32) -> bool {
        if self.relics.ui.open_item.is_some() {
            return true;
        }
        if let Some(btn) = self.curios_button_rect(batch)
            && x >= btn[0]
            && x < btn[0] + btn[2]
            && y >= btn[1]
            && y < btn[1] + btn[3]
        {
            return true;
        }
        if let Some(panel) = self.curios_panel_rect(batch)
            && x >= panel[0]
            && x < panel[0] + panel[2]
            && y >= panel[1]
            && y < panel[1] + panel[3]
        {
            return true;
        }
        false
    }

    fn curios_button_rect(&self, batch: &HudBatch) -> Option<[f32; 4]> {
        if !self.curios_screen_open() {
            return None;
        }
        let img = self.container_image(batch);
        let (bx, by) = if self.screen == Screen::Creative {
            (img.left as f32 + 73.0, img.top as f32 + 6.0)
        } else {
            (img.left as f32 + 26.0, img.top as f32 + 8.0)
        };
        Some([bx, by, 14.0, 14.0])
    }

    fn curios_panel_rect(&self, batch: &HudBatch) -> Option<[f32; 4]> {
        if !self.curios.open || !self.curios_screen_open() {
            return None;
        }
        let img = self.container_image(batch);
        let panel_w = PAD * 2.0 + CURIOS_COLS as f32 * SLOT_SIZE;
        let panel_h = PAD * 2.0 + HEADER_H + CURIOS_ROWS as f32 * SLOT_SIZE;
        let x = (img.left as f32 - panel_w - 4.0).max(4.0);
        let y = (img.top as f32).max(4.0);
        Some([x, y, panel_w, panel_h])
    }

    pub(crate) fn draw_curios_ui(&mut self, batch: &mut HudBatch) {
        self.ensure_curios_loaded();
        let Some(btn) = self.curios_button_rect(batch) else {
            return;
        };

        let hovered_btn = self.cursor.0 >= btn[0]
            && self.cursor.0 < btn[0] + btn[2]
            && self.cursor.1 >= btn[1]
            && self.cursor.1 < btn[1] + btn[3];

        // Draw Curios toggle button (golden ring/gem badge)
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
        let atlas = &self.gui.atlas;
        batch.fill(atlas, btn[0], btn[1], btn[2], btn[3], border_col);
        batch.fill(
            atlas,
            btn[0] + 1.0,
            btn[1] + 1.0,
            btn[2] - 2.0,
            btn[3] - 2.0,
            bg_col,
        );
        // Inner ring motif
        batch.fill(
            atlas,
            btn[0] + 4.0,
            btn[1] + 4.0,
            6.0,
            6.0,
            rgba(255, 212, 72, 255),
        );
        batch.fill(atlas, btn[0] + 5.0, btn[1] + 5.0, 4.0, 4.0, bg_col);

        let Some(panel) = self.curios_panel_rect(batch) else {
            if hovered_btn {
                let title = lang::get("curios.name");
                let label = if title == "curios.name" {
                    "Curios (30 Slots)"
                } else {
                    &title
                };
                self.draw_tooltip_lines(
                    batch,
                    &[(Text::literal(label), 0xFFFF_FFFF)],
                    self.cursor.0,
                    self.cursor.1,
                );
            }
            return;
        };

        // Panel background & authentic vanilla Minecraft #C6C6C6 beveled frame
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
        // Top/left white highlight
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
        // Bottom/right dark gray shadow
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

        let title = lang::get("curios.name");
        let title_str = if title == "curios.name" {
            "Curios"
        } else {
            &title
        };
        batch.text(
            atlas,
            title_str,
            panel[0] + PAD,
            panel[1] + PAD,
            rgba(64, 64, 64, 255),
            false,
        );
        // Relic Research/Abilities [*] button in Curios header
        let star_x = panel[0] + panel[2] - PAD - 12.0;
        let star_y = panel[1] + PAD - 1.0;
        batch.fill(atlas, star_x, star_y, 12.0, 12.0, rgba(55, 55, 55, 255));
        batch.fill(atlas, star_x, star_y, 11.0, 11.0, rgba(255, 255, 255, 255));
        batch.fill(
            atlas,
            star_x + 1.0,
            star_y + 1.0,
            10.0,
            10.0,
            rgba(198, 198, 198, 255),
        );
        batch.text(
            atlas,
            "*",
            star_x + 3.0,
            star_y + 2.0,
            rgba(180, 120, 15, 255),
            false,
        );

        let grid_x = panel[0] + PAD;
        let grid_y = panel[1] + PAD + HEADER_H;
        let mut hovered_slot: Option<usize> = None;
        const SLOT_GLYPHS: [&str; 5] = ["H", "N", "B", "R", "C"];

        for idx in 0..CURIOS_SLOT_COUNT {
            let col = idx % CURIOS_COLS;
            let row = idx / CURIOS_COLS;
            let sx = grid_x + col as f32 * SLOT_SIZE;
            let sy = grid_y + row as f32 * SLOT_SIZE;
            let hovered = self.cursor.0 >= sx
                && self.cursor.0 < sx + SLOT_SIZE
                && self.cursor.1 >= sy
                && self.cursor.1 < sy + SLOT_SIZE;
            if hovered {
                hovered_slot = Some(idx);
            }

            let atlas = &self.gui.atlas;
            // Vanilla recessed slot (#373737 top/left, #FFFFFF bottom/right, #8B8B8B center)
            batch.fill(atlas, sx, sy, 18.0, 18.0, rgba(255, 255, 255, 255));
            batch.fill(atlas, sx, sy, 17.0, 17.0, rgba(55, 55, 55, 255));
            batch.fill(
                atlas,
                sx + 1.0,
                sy + 1.0,
                16.0,
                16.0,
                rgba(139, 139, 139, 255),
            );
            if self.curios.slots[idx].is_none() {
                batch.text(
                    atlas,
                    SLOT_GLYPHS[row.min(SLOT_GLYPHS.len() - 1)],
                    sx + 6.0,
                    sy + 5.0,
                    rgba(105, 105, 105, 180),
                    false,
                );
            }
            if hovered {
                batch.fill(
                    atlas,
                    sx + 1.0,
                    sy + 1.0,
                    15.0,
                    15.0,
                    rgba(255, 255, 255, 80),
                );
            }

            if let Some(stack) = self.curios.slots[idx].clone() {
                self.draw_item(batch, &stack, sx + 1.0, sy + 1.0);
                self.draw_item_decorations(batch, &stack, sx + 1.0, sy + 1.0, None);
            }
        }

        if let Some(idx) = hovered_slot
            && let Some(stack) = self.curios.slots[idx].clone()
        {
            let mut lines = self.stack_tooltip_lines(&stack, false, false);
            if stack.item.starts_with("artifacts:") || stack.item.starts_with("relics:") {
                let xp = self.curios.relic_xp.get(&*stack.item).copied().unwrap_or(0);
                let (lvl, rem, req) = level_from_xp(xp);
                lines.push((
                    Text::literal(format!("Relic Lv. {lvl} ({rem}/{req} XP)")),
                    0xFFFF_D455,
                ));
            }
            if !lines.is_empty() {
                self.draw_tooltip_lines(batch, &lines, self.cursor.0, self.cursor.1);
            }
        } else if hovered_btn {
            let title = lang::get("curios.name");
            let label = if title == "curios.name" {
                "Curios (30 Slots)"
            } else {
                &title
            };
            self.draw_tooltip_lines(
                batch,
                &[(Text::literal(label), 0xFFFF_FFFF)],
                self.cursor.0,
                self.cursor.1,
            );
        }
        self.draw_relic_ui(batch);
    }

    pub(crate) fn try_click_curios(&mut self, batch: &HudBatch, right_click: bool) -> bool {
        if self.try_click_relic_ui(batch) {
            return true;
        }
        self.ensure_curios_loaded();
        if let Some(btn) = self.curios_button_rect(batch)
            && self.cursor.0 >= btn[0]
            && self.cursor.0 < btn[0] + btn[2]
            && self.cursor.1 >= btn[1]
            && self.cursor.1 < btn[1] + btn[3]
        {
            self.curios.open = !self.curios.open;
            self.emit_sound("minecraft:ui.button.click", [0.0, 0.0, 0.0], 0.5, 1.0);
            return true;
        }

        let Some(panel) = self.curios_panel_rect(batch) else {
            return false;
        };
        if self.cursor.0 < panel[0]
            || self.cursor.0 >= panel[0] + panel[2]
            || self.cursor.1 < panel[1]
            || self.cursor.1 >= panel[1] + panel[3]
        {
            return false;
        }

        let star_x = panel[0] + panel[2] - PAD - 12.0;
        let star_y = panel[1] + PAD - 1.0;
        if self.cursor.0 >= star_x
            && self.cursor.0 < star_x + 12.0
            && self.cursor.1 >= star_y
            && self.cursor.1 < star_y + 12.0
        {
            if let Some(id) = self
                .curios
                .slots
                .iter()
                .flatten()
                .find(|s| s.item.starts_with("relics:") || s.item.starts_with("artifacts:"))
                .map(|s| s.item.to_string())
            {
                self.open_relic_ui(&id);
                self.emit_sound("minecraft:ui.button.click", [0.0, 0.0, 0.0], 0.5, 1.1);
            }
            return true;
        }

        let grid_x = panel[0] + PAD;
        let grid_y = panel[1] + PAD + HEADER_H;
        for idx in 0..CURIOS_SLOT_COUNT {
            let col = idx % CURIOS_COLS;
            let row = idx / CURIOS_COLS;
            let sx = grid_x + col as f32 * SLOT_SIZE;
            let sy = grid_y + row as f32 * SLOT_SIZE;
            if self.cursor.0 >= sx
                && self.cursor.0 < sx + SLOT_SIZE
                && self.cursor.1 >= sy
                && self.cursor.1 < sy + SLOT_SIZE
            {
                let shift = self.has_shift_down() || (self.has_touch() && self.carried.is_none());
                if shift {
                    if let Some(st) = self.curios.slots[idx].take() {
                        let leftover = self.add_stack_to_inventory(st);
                        self.curios.slots[idx] = leftover;
                        self.save_curios_to_disk();
                    }
                    return true;
                }

                let cur = self.carried.take();
                let slot_item = self.curios.slots[idx].take();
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
                        if is_curio_item(&c.item) {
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
                        if is_curio_item(&c.item) {
                            self.curios.slots[idx] = Some(c);
                            self.carried = Some(s);
                        } else {
                            self.curios.slots[idx] = Some(s);
                            self.carried = Some(c);
                        }
                    }
                }
                self.save_curios_to_disk();
                return true;
            }
        }
        true
    }

    #[allow(dead_code)]
    pub(crate) fn try_shift_move_to_curios(&mut self, stack: &mut Option<ItemStack>) -> bool {
        if !self.curios.open {
            return false;
        }
        let Some(st) = stack.as_ref() else {
            return false;
        };
        if !is_curio_item(&st.item) {
            return false;
        }
        for idx in 0..CURIOS_SLOT_COUNT {
            if self.curios.slots[idx].is_none() {
                self.curios.slots[idx] = stack.take();
                self.save_curios_to_disk();
                return true;
            }
        }
        false
    }
}

fn rgba(r: u8, g: u8, b: u8, a: u8) -> u32 {
    u32::from_be_bytes([a, b, g, r])
}
