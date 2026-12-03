//! Relics 1.21+ Description, Leveling, Quality Reroll, Dismantle & Star Research UI.
//! Matches `Octo-Studios/relics` (`RelicDescriptionScreen`, `AbilityResearchScreen`,
//! `LevelingTemplate`, `ResearchTemplate`).

use crate::game::Game;
use horizon_client::{hud::HudBatch, items::ItemStack, lang};
use horizon_core::random::RandomSource;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

#[derive(Clone, Debug, Serialize, Deserialize)]
pub(crate) struct AbilityProgress {
    pub researched: bool,
    pub level: u8,
    pub enabled: bool,
}

impl Default for AbilityProgress {
    fn default() -> Self {
        Self {
            researched: false,
            level: 0,
            enabled: true,
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub(crate) struct RelicProgress {
    pub xp: u32,
    pub points: u32,
    pub quality: u8,
    pub abilities: HashMap<String, AbilityProgress>,
}

impl Default for RelicProgress {
    fn default() -> Self {
        Self {
            xp: 0,
            points: 1,
            quality: 3,
            abilities: HashMap::new(),
        }
    }
}

#[derive(Clone, Debug, Default)]
pub(crate) struct StarResearchState {
    pub item_id: String,
    pub ability_id: String,
    pub stars: Vec<[f32; 2]>,
    pub next_idx: usize,
}

#[derive(Default)]
pub(crate) struct RelicUiState {
    pub open_item: Option<String>,
    pub research: Option<StarResearchState>,
}

pub(crate) fn relic_abilities(item_id: &str) -> &'static [&'static str] {
    match item_id {
        "relics:leafy_mantle" => &["camouflage", "revival"],
        "relics:springy_boot" => &["bounce"],
        "relics:kinetic_belt" => &["slots", "gliding"],
        "relics:reflective_necklace" | "relics:reflection_necklace" => &["reflection"],
        "relics:jellyfish_necklace" => &["regeneration", "shock"],
        "relics:midnight_mantle" | "relics:midnight_robe" => {
            &["phase", "invisibility", "constellation", "starfall"]
        }
        "relics:roller_skate" | "relics:roller_skates" => &["skating"],
        "relics:chorus_staff" | "relics:chorus_inhibitor" => &["blink"],
        "relics:clot_of_time" | "relics:spatial_sign" => &["anchor"],
        "relics:piglin_mask" | "relics:bastion_ring" => &["neutrality", "barter", "looting"],
        "relics:chef_hat" => &["satiety"],
        "relics:cut_glass_boot" | "relics:ice_skates" => &["glass"],
        "relics:rider_flute" | "relics:horse_flute" => &["summon"],
        "relics:ring_of_the_seven_deadly_sins" => &[
            "pride", "envy", "wrath", "sloth", "greed", "gluttony", "lust",
        ],
        "relics:sphere_of_self_sacrifice" | "relics:holy_locket" => &["sacrifice"],
        "relics:hunting_belt" | "relics:hunter_belt" => &["slots", "pack"],
        "relics:experience_disperser" => &["dispersion"],
        "relics:glitchy_mantle" => &["distortion", "illusion", "glitch"],
        "relics:ghostly_mantle" => &["fog", "gaze", "spectral_escape"],
        "relics:shield_of_retaliation" | "relics:rage_glove" => &["retaliation"],
        "relics:astral_satchel" | "relics:enders_hand" => &["storage"],
        "ramcompat:frost_robe" => &["freeze", "icicle", "warming"],
        "ramcompat:stink_gland" => &["dash", "defense"],
        "ramcompat:tendon_lump" => &["tendon"],
        _ => &["passive"],
    }
}

pub(crate) fn xp_to_level(xp: u32) -> u8 {
    let mut lv = 1u8;
    let mut req = 100u32;
    let mut acc = 0u32;
    while lv < 10 && xp >= acc + req {
        acc += req;
        lv += 1;
        req += 100;
    }
    lv
}

fn rgba(r: u8, g: u8, b: u8, a: u8) -> u32 {
    u32::from_be_bytes([a, b, g, r])
}

impl Game<'_> {
    pub(crate) fn ensure_relic_progress(&mut self, item_id: &str) -> &mut RelicProgress {
        let map = &mut self.relics.progress;
        map.entry(item_id.to_owned()).or_insert_with(|| {
            let mut abilities = HashMap::new();
            let list = relic_abilities(item_id);
            for (i, &ab) in list.iter().enumerate() {
                abilities.insert(
                    ab.to_owned(),
                    AbilityProgress {
                        researched: i == 0,
                        level: if i == 0 { 1 } else { 0 },
                        enabled: true,
                    },
                );
            }
            RelicProgress {
                xp: 0,
                points: 1,
                quality: 3,
                abilities,
            }
        })
    }

    pub(crate) fn grant_relic_xp_full(&mut self, item_id: &str, amount: u32) {
        let prev_lv = self
            .relics
            .progress
            .get(item_id)
            .map(|p| xp_to_level(p.xp))
            .unwrap_or(1);
        let entry = self.ensure_relic_progress(item_id);
        entry.xp = entry.xp.saturating_add(amount);
        let new_lv = xp_to_level(entry.xp);
        if new_lv > prev_lv {
            entry.points = entry.points.saturating_add((new_lv - prev_lv) as u32);
        }
    }

    pub(crate) fn relic_ability_multiplier(&self, item_id: &str, ability: &str) -> f32 {
        let Some(prog) = self.relics.progress.get(item_id) else {
            return 1.0;
        };
        let q_mult = 0.75 + 0.05 * prog.quality as f32;
        let Some(ab) = prog.abilities.get(ability) else {
            return q_mult;
        };
        if !ab.researched || !ab.enabled || ab.level == 0 {
            return 0.0;
        }
        q_mult * (1.0 + 0.2 * (ab.level.saturating_sub(1)) as f32)
    }

    pub(crate) fn open_relic_ui(&mut self, item_id: &str) {
        self.ensure_relic_progress(item_id);
        self.relics.ui.open_item = Some(item_id.to_owned());
        self.relics.ui.research = None;
    }

    fn relic_ui_rect(&self, batch: &HudBatch) -> Option<[f32; 4]> {
        self.relics.ui.open_item.as_ref()?;
        let w = 216.0f32.min(batch.width - 16.0);
        let h = 176.0f32.min(batch.height - 16.0);
        let x = ((batch.width - w) * 0.5).max(8.0);
        let y = ((batch.height - h) * 0.5).max(8.0);
        Some([x, y, w, h])
    }

    pub(crate) fn draw_relic_ui(&mut self, batch: &mut HudBatch) {
        let Some(rect) = self.relic_ui_rect(batch) else {
            return;
        };
        let Some(item_id) = self.relics.ui.open_item.clone() else {
            return;
        };
        self.ensure_relic_progress(&item_id);

        // Backdrop & frame
        batch.fill(
            &self.gui.atlas,
            rect[0],
            rect[1],
            rect[2],
            rect[3],
            rgba(18, 16, 26, 245),
        );
        batch.fill(
            &self.gui.atlas,
            rect[0],
            rect[1],
            rect[2],
            1.5,
            rgba(212, 175, 55, 255),
        );
        batch.fill(
            &self.gui.atlas,
            rect[0],
            rect[1] + rect[3] - 1.5,
            rect[2],
            1.5,
            rgba(212, 175, 55, 255),
        );
        batch.fill(
            &self.gui.atlas,
            rect[0],
            rect[1],
            1.5,
            rect[3],
            rgba(212, 175, 55, 255),
        );
        batch.fill(
            &self.gui.atlas,
            rect[0] + rect[2] - 1.5,
            rect[1],
            1.5,
            rect[3],
            rgba(212, 175, 55, 255),
        );

        // Close [X]
        let close_x = rect[0] + rect[2] - 16.0;
        let close_y = rect[1] + 4.0;
        batch.fill(
            &self.gui.atlas,
            close_x,
            close_y,
            12.0,
            12.0,
            rgba(160, 48, 48, 230),
        );
        batch.text(
            &self.gui.atlas,
            "X",
            close_x + 3.0,
            close_y + 2.0,
            rgba(255, 255, 255, 255),
            false,
        );

        // If Star Constellation Research puzzle is active
        if let Some(res) = self.relics.ui.research.clone() {
            let ab_title = lang::get(&format!(
                "tooltip.relics.{}.ability.{}",
                res.item_id.strip_prefix("relics:").unwrap_or(&res.item_id),
                res.ability_id
            ));
            let header = if ab_title.starts_with("tooltip.") {
                res.ability_id.clone()
            } else {
                ab_title
            };
            batch.text(
                &self.gui.atlas,
                &header,
                rect[0] + 10.0,
                rect[1] + 8.0,
                rgba(255, 215, 90, 255),
                false,
            );

            let hint = lang::get("tooltip.relics.research.hint");
            let hint_txt = if hint.starts_with("tooltip.") {
                "1 -> 5"
            } else {
                &hint
            };
            batch.text(
                &self.gui.atlas,
                hint_txt,
                rect[0] + 10.0,
                rect[1] + 22.0,
                rgba(185, 205, 230, 255),
                false,
            );

            // Draw constellation lines & star buttons
            for i in 0..res.stars.len().saturating_sub(1) {
                let a = res.stars[i];
                let b = res.stars[i + 1];
                let col = if i + 1 < res.next_idx {
                    rgba(255, 218, 80, 255)
                } else {
                    rgba(90, 100, 130, 160)
                };
                let steps = 12;
                for s in 0..=steps {
                    let t = s as f32 / steps as f32;
                    let px = rect[0] + a[0] + (b[0] - a[0]) * t;
                    let py = rect[1] + a[1] + (b[1] - a[1]) * t;
                    batch.fill(&self.gui.atlas, px - 1.0, py - 1.0, 2.0, 2.0, col);
                }
            }
            for (idx, pos) in res.stars.iter().enumerate() {
                let sx = rect[0] + pos[0] - 8.0;
                let sy = rect[1] + pos[1] - 8.0;
                let col = if idx < res.next_idx {
                    rgba(80, 230, 130, 255)
                } else if idx == res.next_idx {
                    rgba(255, 220, 70, 255)
                } else {
                    rgba(120, 135, 175, 220)
                };
                batch.fill(&self.gui.atlas, sx, sy, 16.0, 16.0, col);
                let num = format!("{}", idx + 1);
                batch.text(
                    &self.gui.atlas,
                    &num,
                    sx + 5.0,
                    sy + 4.0,
                    rgba(20, 20, 30, 255),
                    false,
                );
            }
            return;
        }

        // Item icon + localized name
        let stack = ItemStack::new(&item_id, 1);
        self.draw_item(batch, &stack, rect[0] + 8.0, rect[1] + 8.0);

        let short = item_id
            .strip_prefix("relics:")
            .or_else(|| item_id.strip_prefix("artifacts:"))
            .or_else(|| item_id.strip_prefix("ramcompat:"))
            .unwrap_or(&item_id);
        let ns = if item_id.starts_with("artifacts:") {
            "artifacts"
        } else if item_id.starts_with("ramcompat:") {
            "ramcompat"
        } else {
            "relics"
        };
        let title_key = format!("item.{ns}.{short}");
        let title = lang::get(&title_key);
        let title_str = if title.starts_with("item.") {
            short
        } else {
            &title
        };
        batch.text(
            &self.gui.atlas,
            title_str,
            rect[0] + 28.0,
            rect[1] + 10.0,
            rgba(255, 224, 120, 255),
            false,
        );

        let prog = self
            .relics
            .progress
            .get(&item_id)
            .cloned()
            .unwrap_or_default();
        let lv = xp_to_level(prog.xp);
        let stars: String = (0..5)
            .map(|i| if i < prog.quality { '*' } else { '.' })
            .collect();
        let info_line = format!(
            "Lv.{lv}/10  XP:{}  Pts:{}  [{}]",
            prog.xp, prog.points, stars
        );
        batch.text(
            &self.gui.atlas,
            &info_line,
            rect[0] + 10.0,
            rect[1] + 28.0,
            rgba(200, 220, 245, 255),
            false,
        );

        // Reroll & Dismantle buttons
        let reroll_x = rect[0] + 10.0;
        let btn_y = rect[1] + 42.0;
        batch.fill(
            &self.gui.atlas,
            reroll_x,
            btn_y,
            76.0,
            14.0,
            rgba(60, 85, 130, 235),
        );
        let reroll_lbl = lang::get("tooltip.relics.reroll");
        let r_txt = if reroll_lbl.starts_with("tooltip.") {
            "Reroll"
        } else {
            &reroll_lbl
        };
        batch.text(
            &self.gui.atlas,
            r_txt,
            reroll_x + 4.0,
            btn_y + 3.0,
            rgba(255, 255, 255, 255),
            false,
        );

        let dis_x = rect[0] + 94.0;
        batch.fill(
            &self.gui.atlas,
            dis_x,
            btn_y,
            82.0,
            14.0,
            rgba(130, 55, 55, 235),
        );
        let dis_lbl = lang::get("tooltip.relics.dismantle");
        let d_txt = if dis_lbl.starts_with("tooltip.") {
            "Dismantle"
        } else {
            &dis_lbl
        };
        batch.text(
            &self.gui.atlas,
            d_txt,
            dis_x + 4.0,
            btn_y + 3.0,
            rgba(255, 255, 255, 255),
            false,
        );

        // Ability rows
        let abilities = relic_abilities(&item_id);
        let mut y = rect[1] + 64.0;
        for &ab in abilities.iter().take(5) {
            let st = prog.abilities.get(ab).cloned().unwrap_or_default();
            batch.fill(
                &self.gui.atlas,
                rect[0] + 8.0,
                y,
                rect[2] - 16.0,
                18.0,
                rgba(34, 32, 48, 230),
            );
            let ab_key = format!("tooltip.relics.{short}.ability.{ab}");
            let ab_name = lang::get(&ab_key);
            let ab_txt = if ab_name.starts_with("tooltip.") {
                ab
            } else {
                &ab_name
            };
            let row_txt = format!("{ab_txt} (Lv.{}/5)", st.level);
            batch.text(
                &self.gui.atlas,
                &row_txt,
                rect[0] + 12.0,
                y + 5.0,
                rgba(235, 235, 245, 255),
                false,
            );

            if !st.researched {
                batch.fill(
                    &self.gui.atlas,
                    rect[0] + rect[2] - 64.0,
                    y + 2.0,
                    52.0,
                    14.0,
                    rgba(175, 130, 35, 245),
                );
                let res_lbl = lang::get("tooltip.relics.research");
                let rl = if res_lbl.starts_with("tooltip.") {
                    "Research"
                } else {
                    &res_lbl
                };
                batch.text(
                    &self.gui.atlas,
                    rl,
                    rect[0] + rect[2] - 60.0,
                    y + 5.0,
                    rgba(20, 20, 25, 255),
                    false,
                );
            } else {
                // +1 Upgrade
                let can_up = prog.points > 0 && st.level < 5;
                let up_col = if can_up {
                    rgba(60, 145, 80, 245)
                } else {
                    rgba(60, 60, 70, 200)
                };
                batch.fill(
                    &self.gui.atlas,
                    rect[0] + rect[2] - 62.0,
                    y + 2.0,
                    22.0,
                    14.0,
                    up_col,
                );
                batch.text(
                    &self.gui.atlas,
                    "+1",
                    rect[0] + rect[2] - 58.0,
                    y + 5.0,
                    rgba(255, 255, 255, 255),
                    false,
                );

                // ON/OFF toggle
                let tg_col = if st.enabled {
                    rgba(55, 120, 175, 245)
                } else {
                    rgba(95, 55, 55, 235)
                };
                batch.fill(
                    &self.gui.atlas,
                    rect[0] + rect[2] - 36.0,
                    y + 2.0,
                    24.0,
                    14.0,
                    tg_col,
                );
                batch.text(
                    &self.gui.atlas,
                    if st.enabled { "ON" } else { "OFF" },
                    rect[0] + rect[2] - 33.0,
                    y + 5.0,
                    rgba(255, 255, 255, 255),
                    false,
                );
            }
            y += 20.0;
        }
    }

    pub(crate) fn try_click_relic_ui(&mut self, batch: &HudBatch) -> bool {
        let Some(rect) = self.relic_ui_rect(batch) else {
            return false;
        };
        let Some(item_id) = self.relics.ui.open_item.clone() else {
            return false;
        };
        let (cx, cy) = self.cursor;
        if cx < rect[0] || cx >= rect[0] + rect[2] || cy < rect[1] || cy >= rect[1] + rect[3] {
            return false;
        }

        // Close [X]
        let close_x = rect[0] + rect[2] - 16.0;
        let close_y = rect[1] + 4.0;
        if cx >= close_x && cx < close_x + 12.0 && cy >= close_y && cy < close_y + 12.0 {
            if self.relics.ui.research.is_some() {
                self.relics.ui.research = None;
            } else {
                self.relics.ui.open_item = None;
            }
            self.emit_sound("minecraft:ui.button.click", [0.0, 0.0, 0.0], 0.5, 1.0);
            return true;
        }

        // Handle Star Constellation click
        if let Some(mut res) = self.relics.ui.research.take() {
            if let Some(pos) = res.stars.get(res.next_idx).copied() {
                let sx = rect[0] + pos[0] - 8.0;
                let sy = rect[1] + pos[1] - 8.0;
                if cx >= sx && cx < sx + 16.0 && cy >= sy && cy < sy + 16.0 {
                    res.next_idx += 1;
                    self.emit_sound(
                        "minecraft:block.amethyst_block.chime",
                        [0.0, 0.0, 0.0],
                        0.8,
                        1.0 + 0.1 * res.next_idx as f32,
                    );
                    if res.next_idx >= res.stars.len() {
                        let ab_id = res.ability_id.clone();
                        let prog = self.ensure_relic_progress(&item_id);
                        let ab = prog.abilities.entry(ab_id).or_default();
                        ab.researched = true;
                        ab.level = ab.level.max(1);
                        ab.enabled = true;
                        self.grant_relic_xp_full(&item_id, 50);
                        self.save_curios_to_disk();
                        self.emit_sound(
                            "minecraft:entity.player.levelup",
                            [0.0, 0.0, 0.0],
                            0.8,
                            1.2,
                        );
                        return true;
                    }
                }
            }
            self.relics.ui.research = Some(res);
            return true;
        }

        // Reroll Quality button (costs 1 ability point)
        let reroll_x = rect[0] + 10.0;
        let btn_y = rect[1] + 42.0;
        if cx >= reroll_x && cx < reroll_x + 76.0 && cy >= btn_y && cy < btn_y + 14.0 {
            let roll = (self.world.random.next_int_bound(6).unwrap_or(3) as u8).min(5);
            let prog = self.ensure_relic_progress(&item_id);
            if prog.points > 0 {
                prog.points -= 1;
                prog.quality = roll;
                self.save_curios_to_disk();
                self.emit_sound(
                    "minecraft:block.enchantment_table.use",
                    [0.0, 0.0, 0.0],
                    0.8,
                    1.1,
                );
            }
            return true;
        }

        // Dismantle button (removes 1 from Curios/inventory -> gives relic_experience_bottle)
        let dis_x = rect[0] + 94.0;
        if cx >= dis_x && cx < dis_x + 82.0 && cy >= btn_y && cy < btn_y + 14.0 {
            if let Some(slot) = self
                .curios
                .slots
                .iter_mut()
                .find(|s| s.as_ref().is_some_and(|st| &*st.item == item_id))
            {
                *slot = None;
                self.save_curios_to_disk();
                let bottles = ItemStack::new("relics:relic_experience_bottle", 2);
                let _ = self.add_stack_to_inventory(bottles);
                self.relics.ui.open_item = None;
                self.emit_sound("minecraft:entity.item.break", [0.0, 0.0, 0.0], 0.9, 1.0);
            }
            return true;
        }

        // Ability rows
        let abilities = relic_abilities(&item_id);
        let mut y = rect[1] + 64.0;
        for &ab in abilities.iter().take(5) {
            if cy >= y && cy < y + 18.0 {
                let researched = self
                    .relics
                    .progress
                    .get(&item_id)
                    .and_then(|p| p.abilities.get(ab))
                    .is_some_and(|a| a.researched);
                if !researched && cx >= rect[0] + rect[2] - 64.0 && cx < rect[0] + rect[2] - 12.0 {
                    self.relics.ui.research = Some(StarResearchState {
                        item_id: item_id.clone(),
                        ability_id: ab.to_owned(),
                        stars: vec![
                            [38.0, 72.0],
                            [88.0, 56.0],
                            [142.0, 80.0],
                            [116.0, 128.0],
                            [56.0, 122.0],
                        ],
                        next_idx: 0,
                    });
                    self.emit_sound("minecraft:ui.button.click", [0.0, 0.0, 0.0], 0.5, 1.2);
                    return true;
                }
                if researched && cx >= rect[0] + rect[2] - 62.0 && cx < rect[0] + rect[2] - 40.0 {
                    let prog = self.ensure_relic_progress(&item_id);
                    let can_up =
                        prog.points > 0 && prog.abilities.get(ab).is_some_and(|a| a.level < 5);
                    if can_up {
                        prog.points -= 1;
                        if let Some(a) = prog.abilities.get_mut(ab) {
                            a.level += 1;
                        }
                        self.save_curios_to_disk();
                        self.emit_sound(
                            "minecraft:entity.player.levelup",
                            [0.0, 0.0, 0.0],
                            0.7,
                            1.3,
                        );
                    }
                    return true;
                }
                if researched && cx >= rect[0] + rect[2] - 36.0 && cx < rect[0] + rect[2] - 12.0 {
                    let prog = self.ensure_relic_progress(&item_id);
                    if let Some(a) = prog.abilities.get_mut(ab) {
                        a.enabled = !a.enabled;
                    }
                    self.save_curios_to_disk();
                    self.emit_sound("minecraft:ui.button.click", [0.0, 0.0, 0.0], 0.5, 1.0);
                    return true;
                }
                return true;
            }
            y += 20.0;
        }
        true
    }
}
