//! Native in-engine implementation of AppleSkin (`squeek502/AppleSkin`) for Absolute Minecraft.
//! Mirrors `HUDOverlayHandler`, `TooltipOverlayHandler`, and `FoodHelper`:
//! - Exhaustion bar underlay behind the hunger bar
//! - Saturation level overlay over the hunger bar
//! - Held-food hunger, saturation, and estimated health regeneration preview (flashing)
//! - Food hunger & saturation icon rows in item tooltips

use crate::game::Game;
use horizon_client::brewing::{self, Category};
use horizon_client::hud::{HudAtlas, HudBatch};
use horizon_client::hud_layout::{self, Blend, GuiDraw, PoseOp, WHITE, color_from_float, white};
use horizon_client::items::{ConsumeEffect, ItemStack};
use horizon_client::text::Text;
use horizon_world::food::Difficulty;
use std::borrow::Cow;

const MAX_EXHAUSTION: f32 = 4.0;
const REGEN_EXHAUSTION_INCREMENT: f32 = 6.0;
const MAX_HUD_FLASH_ALPHA: f32 = 0.65;
const APPLESKIN_ICONS_TEXTURE: &str = "appleskin/icons";

#[derive(Clone, Debug)]
pub(crate) struct AppleSkinState {
    unclamped_flash_alpha: f32,
    alpha_dir: i8,
    pub(crate) flash_alpha: f32,
    last_tick: Option<i32>,
}

impl Default for AppleSkinState {
    fn default() -> Self {
        Self {
            unclamped_flash_alpha: 0.0,
            alpha_dir: 1,
            flash_alpha: 0.0,
            last_tick: None,
        }
    }
}

impl AppleSkinState {
    pub(crate) fn step_flash(&mut self, visual_tick: i32) {
        if self.last_tick != Some(visual_tick) {
            self.last_tick = Some(visual_tick);
            self.unclamped_flash_alpha += f32::from(self.alpha_dir) * 0.125;
            if self.unclamped_flash_alpha >= 1.5 {
                self.alpha_dir = -1;
            } else if self.unclamped_flash_alpha <= -0.5 {
                self.alpha_dir = 1;
            }
            self.flash_alpha =
                self.unclamped_flash_alpha.clamp(0.0, 1.0) * MAX_HUD_FLASH_ALPHA.clamp(0.0, 1.0);
        }
    }

    pub(crate) fn reset_flash(&mut self, visual_tick: i32) {
        self.unclamped_flash_alpha = 0.0;
        self.flash_alpha = 0.0;
        self.alpha_dir = 1;
        self.last_tick = Some(visual_tick);
    }
}

#[derive(Clone, Debug)]
pub(crate) struct FoodInfo {
    pub(crate) hunger: i32,
    pub(crate) saturation: f32,
    pub(crate) can_always_eat: bool,
    pub(crate) is_rotten: bool,
    pub(crate) regen_health: f32,
}

fn is_harmful_effect(id: &str) -> bool {
    let short = id.trim_start_matches("minecraft:");
    brewing::effect(id)
        .or_else(|| brewing::effect(short))
        .is_some_and(|e| e.category == Category::Harmful)
}

fn is_regeneration_effect(id: &str) -> bool {
    id == "minecraft:regeneration" || id == "regeneration"
}

pub(crate) fn food_info(game: &Game<'_>, stack: &ItemStack) -> Option<FoodInfo> {
    if stack.item.is_empty() || stack.count == 0 {
        return None;
    }
    let item_info = game.items().get(&stack.item)?;
    let (nutrition, saturation) = horizon_client::item_sync::food(stack, item_info.food)?;
    let can_always_eat =
        horizon_client::item_sync::can_always_eat(stack, item_info.can_always_eat);

    let mut is_rotten = false;
    let mut regen_health = 0.0_f32;
    if let Some(consumable) = horizon_client::item_sync::consumable(stack, game.items()) {
        for eff in &consumable.effects {
            if let ConsumeEffect::ApplyEffects { effects, .. } = eff {
                for spec in effects {
                    if is_harmful_effect(&spec.id) {
                        is_rotten = true;
                    }
                    if is_regeneration_effect(&spec.id) && regen_health == 0.0 {
                        let interval = (50 >> spec.amplifier.clamp(0, 30)).max(1);
                        regen_health = (spec.duration.max(0) / interval) as f32;
                    }
                }
            }
        }
    }

    Some(FoodInfo {
        hunger: nutrition as i32,
        saturation,
        can_always_eat,
        is_rotten,
        regen_health,
    })
}

fn can_consume(food_level: i32, info: &FoodInfo) -> bool {
    food_level < 20 || info.can_always_eat
}

/// Mirror of AppleSkin `FoodHelper.getEstimatedHealthIncrement(int, float, float)`.
fn simulated_natural_regen(mut food_level: i32, mut saturation_level: f32, mut exhaustion_level: f32) -> f32 {
    if !exhaustion_level.is_finite() || !saturation_level.is_finite() {
        return 0.0;
    }
    let mut health = 0.0_f32;
    while food_level >= 18 {
        while exhaustion_level > MAX_EXHAUSTION {
            exhaustion_level -= MAX_EXHAUSTION;
            if saturation_level > 0.0 {
                saturation_level = (saturation_level - 1.0).max(0.0);
            } else {
                food_level -= 1;
            }
        }
        if food_level >= 20 && saturation_level > f32::MIN_POSITIVE {
            let limited = saturation_level.min(REGEN_EXHAUSTION_INCREMENT);
            let until_above_max = MAX_EXHAUSTION.next_up() - exhaustion_level;
            let iterations = ((until_above_max / limited).ceil() as i32).max(1);
            health += (limited / REGEN_EXHAUSTION_INCREMENT) * iterations as f32;
            exhaustion_level += limited * iterations as f32;
        } else if food_level >= 18 {
            health += 1.0;
            exhaustion_level += REGEN_EXHAUSTION_INCREMENT;
        }
    }
    health
}

fn estimated_health_increment(
    game: &Game<'_>,
    food_info: &FoodInfo,
    inputs: &hud_layout::HealthInputs,
    exhaustion: f32,
) -> f32 {
    if inputs.health <= 0.0 || inputs.health >= inputs.max_health {
        return 0.0;
    }
    let new_food = (inputs.food + food_info.hunger).min(20);
    let mut health_increment = 0.0_f32;
    if new_food >= 18 && game.world.health_rules.natural_regeneration {
        let new_sat = (inputs.saturation + food_info.saturation).min(new_food as f32);
        health_increment = simulated_natural_regen(new_food, new_sat, exhaustion);
    }
    health_increment += food_info.regen_health;
    health_increment
}

fn blit_icons(x: i32, y: i32, u: f32, v: f32, w: i32, h: i32, alpha: f32) -> GuiDraw {
    GuiDraw::Blit {
        texture: Cow::Borrowed(APPLESKIN_ICONS_TEXTURE),
        blend: Blend::Textured,
        x,
        y,
        w,
        h,
        uv: [u, v],
        src: [w, h],
        tex: [256, 256],
        color: white(alpha),
    }
}

fn sprite_alpha(sprite: &'static str, x: i32, y: i32, alpha: f32) -> GuiDraw {
    GuiDraw::Sprite {
        sprite: Cow::Borrowed(sprite),
        x,
        y,
        w: 9,
        h: 9,
        region: None,
        color: white(alpha),
        blend: Blend::Textured,
    }
}

fn draw_saturation_overlay(
    saturation_gained: f32,
    saturation_level: f32,
    food_slots: &[[i32; 2]],
    alpha: f32,
    out: &mut Vec<GuiDraw>,
) {
    if saturation_level + saturation_gained < 0.0 {
        return;
    }
    let modified = (saturation_level + saturation_gained).clamp(0.0, 20.0);
    let start_bar = if saturation_gained != 0.0 {
        (saturation_level / 2.0).max(0.0) as usize
    } else {
        0
    };
    let end_bar = ((modified / 2.0).ceil() as usize).min(food_slots.len());

    for (i, &[x, y]) in food_slots
        .iter()
        .enumerate()
        .skip(start_bar)
        .take(end_bar.saturating_sub(start_bar))
    {
        let effective = (modified / 2.0) - i as f32;
        if effective <= 0.0 {
            continue;
        }
        let u = if effective >= 1.0 {
            27.0
        } else if effective > 0.5 {
            18.0
        } else if effective > 0.25 {
            9.0
        } else {
            0.0
        };
        out.push(blit_icons(x, y, u, 0.0, 9, 9, alpha));
    }
}

fn draw_hunger_overlay(
    hunger_restored: i32,
    food_level: i32,
    food_slots: &[[i32; 2]],
    alpha: f32,
    rotten: bool,
    out: &mut Vec<GuiDraw>,
) {
    if hunger_restored <= 0 || alpha <= 0.0 {
        return;
    }
    let modified_food = (food_level + hunger_restored).clamp(0, 20);
    let start_bar = (food_level.max(0) / 2) as usize;
    let end_bar = (((modified_food as f32) / 2.0).ceil() as usize).min(food_slots.len());

    let (empty, half, full) = if rotten {
        (
            "hud/food_empty_hunger",
            "hud/food_half_hunger",
            "hud/food_full_hunger",
        )
    } else {
        ("hud/food_empty", "hud/food_half", "hud/food_full")
    };

    for (i, &[x, y]) in food_slots
        .iter()
        .enumerate()
        .skip(start_bar)
        .take(end_bar.saturating_sub(start_bar))
    {
        let icon = if (i as i32) * 2 + 1 == modified_food {
            half
        } else {
            full
        };
        out.push(sprite_alpha(empty, x, y, alpha * 0.25));
        out.push(sprite_alpha(icon, x, y, alpha));
    }
}

fn draw_health_overlay(
    health: f32,
    modified_health: f32,
    hardcore: bool,
    heart_slots: &[[i32; 2]],
    alpha: f32,
    out: &mut Vec<GuiDraw>,
) {
    if modified_health <= health || alpha <= 0.0 {
        return;
    }
    let fixed_modified = modified_health.ceil() as i32;
    let start_bar = ((health.ceil() / 2.0).max(0.0) as usize).min(heart_slots.len());
    let end_bar = ((modified_health / 2.0).ceil().max(0.0) as usize).min(heart_slots.len());

    let (container, half, full) = if hardcore {
        (
            "hud/heart/container_hardcore",
            "hud/heart/hardcore_half",
            "hud/heart/hardcore_full",
        )
    } else {
        (
            "hud/heart/container",
            "hud/heart/half",
            "hud/heart/full",
        )
    };

    for (i, &[x, y]) in heart_slots
        .iter()
        .enumerate()
        .skip(start_bar)
        .take(end_bar.saturating_sub(start_bar))
    {
        let icon = if (i as i32) * 2 + 1 == fixed_modified {
            half
        } else {
            full
        };
        out.push(sprite_alpha(container, x, y, alpha * 0.25));
        out.push(sprite_alpha(icon, x, y, alpha));
    }
}

/// Apply AppleSkin's exhaustion underlay, saturation overlay, and held-food
/// hunger / saturation / estimated health previews to the player health HUD draws.
pub(in crate::game) fn apply_hud_overlays(
    game: &mut Game<'_>,
    inputs: &hud_layout::HealthInputs,
    wi: i32,
    draws: &mut Vec<GuiDraw>,
) {
    let mut first_food_draw_idx: Option<usize> = None;
    let mut food_slots: Vec<[i32; 2]> = Vec::with_capacity(10);
    let mut heart_slots: Vec<[i32; 2]> = Vec::with_capacity(10);

    for (idx, d) in draws.iter().enumerate() {
        if let GuiDraw::Sprite { sprite, x, y, .. } = d {
            if sprite == "hud/food_empty" || sprite == "hud/food_empty_hunger" {
                if first_food_draw_idx.is_none() {
                    first_food_draw_idx = Some(idx);
                }
                food_slots.push([*x, *y]);
            } else if sprite.starts_with("hud/heart/container") && !sprite.contains("vehicle") {
                heart_slots.push([*x, *y]);
            }
        }
    }

    let exhaustion = game
        .player
        .as_ref()
        .map_or(0.0, |p| p.health.food.exhaustion);

    // 1. Exhaustion underlay right behind the food bar (before first food sprite).
    if let (Some(insert_idx), Some(&[_x0, y0])) = (first_food_draw_idx, food_slots.first()) {
        let ratio = (exhaustion / MAX_EXHAUSTION).clamp(0.0, 1.0);
        let fill_w = (ratio * 81.0) as i32;
        if fill_w > 0 {
            let right = wi / 2 + 91;
            draws.insert(
                insert_idx,
                blit_icons(right - fill_w, y0, (81 - fill_w) as f32, 18.0, fill_w, 9, 0.75),
            );
        }
    }

    // 2. Current saturation overlay over the food bar.
    if !food_slots.is_empty() {
        draw_saturation_overlay(0.0, inputs.saturation, &food_slots, 1.0, draws);
    }

    // 3. Held food preview (main hand, falling back to offhand).
    let main_info = game
        .inventory
        .get(game.selected)
        .and_then(|s| s.as_ref())
        .and_then(|s| food_info(game, s))
        .filter(|info| can_consume(inputs.food, info));
    let held_info = main_info.or_else(|| {
        game.offhand
            .as_ref()
            .and_then(|s| food_info(game, s))
            .filter(|info| can_consume(inputs.food, info))
    });

    let Some(held) = held_info else {
        game.apple_skin.reset_flash(inputs.tick);
        return;
    };

    game.apple_skin.step_flash(inputs.tick);
    let flash = game.apple_skin.flash_alpha;

    if !food_slots.is_empty() {
        draw_hunger_overlay(
            held.hunger,
            inputs.food,
            &food_slots,
            flash,
            held.is_rotten,
            draws,
        );
        let new_food = inputs.food + held.hunger;
        let new_sat = inputs.saturation + held.saturation;
        let saturation_gained = if new_sat > new_food as f32 {
            new_food as f32 - inputs.saturation
        } else {
            held.saturation
        };
        draw_saturation_overlay(saturation_gained, inputs.saturation, &food_slots, flash, draws);
    }

    // Estimated health preview on the health bar.
    let should_show_health = !heart_slots.is_empty()
        && game.world.health_rules.difficulty != Difficulty::Peaceful
        && inputs.food < 18
        && game.potions.effects.get("poison").is_none()
        && game.potions.effects.get("wither").is_none()
        && !inputs.hunger;
    if should_show_health {
        let est = estimated_health_increment(game, &held, inputs, exhaustion);
        let modified_health = (inputs.health + est).min(inputs.max_health);
        draw_health_overlay(
            inputs.health,
            modified_health,
            inputs.hardcore,
            &heart_slots,
            flash,
            draws,
        );
    }
}

/// Tooltip food values layout mirroring AppleSkin's `TooltipOverlayHandler.FoodOverlay`.
#[derive(Clone, Debug)]
pub(crate) struct FoodTooltip {
    pub(crate) hunger: i32,
    pub(crate) saturation: f32,
    pub(crate) is_rotten: bool,
    pub(crate) hunger_bars: i32,
    pub(crate) hunger_bars_text: Option<String>,
    pub(crate) saturation_bars: i32,
    pub(crate) saturation_bars_text: Option<String>,
    pub(crate) size: [f32; 2],
}

pub(crate) fn food_tooltip(game: &Game<'_>, stack: &ItemStack) -> Option<FoodTooltip> {
    let info = food_info(game, stack)?;
    let abs_hunger = info.hunger.abs();
    let mut hunger_bars = ((abs_hunger as f32) / 2.0).ceil() as i32;
    let mut hunger_bars_text = None;
    if hunger_bars > 10 {
        let sign = if info.hunger < 0 { -1 } else { 1 };
        hunger_bars_text = Some(format!("x{}", sign * hunger_bars));
        hunger_bars = 1;
    }
    if hunger_bars <= 0 {
        return None;
    }

    let abs_sat = info.saturation.abs();
    let mut saturation_bars = (abs_sat / 2.0).ceil() as i32;
    let mut saturation_bars_text = None;
    if saturation_bars > 10 || saturation_bars == 0 {
        let sign = if info.saturation < 0.0 { -1 } else { 1 };
        saturation_bars_text = Some(format!("x{}", sign * saturation_bars));
        saturation_bars = 1;
    }

    let font = &game.gui.atlas.font;
    let hunger_text_w = hunger_bars_text
        .as_deref()
        .map_or(0.0, |t| font.width_text(&Text::literal(t)) * 0.75 + 4.0);
    let sat_text_w = saturation_bars_text
        .as_deref()
        .map_or(0.0, |t| font.width_text(&Text::literal(t)) * 0.75 + 4.0);

    let w1 = hunger_bars as f32 * 9.0 + hunger_text_w;
    let w2 = saturation_bars as f32 * 7.0 + sat_text_w;
    Some(FoodTooltip {
        hunger: info.hunger,
        saturation: info.saturation,
        is_rotten: info.is_rotten,
        hunger_bars,
        hunger_bars_text,
        saturation_bars,
        saturation_bars_text,
        size: [w1.max(w2).ceil(), 20.0],
    })
}

pub(crate) fn draw_food_tooltip(
    batch: &mut HudBatch,
    atlas: &HudAtlas,
    food: &FoodTooltip,
    origin: [f32; 2],
) {
    let mut draws = Vec::new();
    let base_x = origin[0].round() as i32;
    let base_y = origin[1].round() as i32 + 1;

    let (empty_sprite, half_sprite, full_sprite) = if food.is_rotten {
        (
            "hud/food_empty_hunger",
            "hud/food_half_hunger",
            "hud/food_full_hunger",
        )
    } else {
        ("hud/food_empty", "hud/food_half", "hud/food_full")
    };

    // Row 1: Hunger shanks right-to-left (just like HUD and AppleSkin tooltip).
    let mut x = base_x + (food.hunger_bars - 1) * 9;
    let y = base_y;
    for slot in 0..food.hunger_bars {
        let i = slot * 2;
        draws.push(sprite_alpha(empty_sprite, x, y, 1.0));
        if food.hunger > i {
            let icon = if food.hunger - 1 == i {
                half_sprite
            } else {
                full_sprite
            };
            draws.push(sprite_alpha(icon, x, y, 1.0));
        }
        x -= 9;
    }
    if let Some(text) = &food.hunger_bars_text {
        let tx = base_x + food.hunger_bars * 9 + 2;
        draws.push(GuiDraw::Push(vec![
            PoseOp::Translate(tx as f32, (y + 2) as f32),
            PoseOp::Scale(0.75, 0.75),
        ]));
        draws.push(GuiDraw::Text {
            text: Text::literal(text.clone()),
            x: 0,
            y: 0,
            color: color_from_float(1.0, 0.67, 0.67, 0.67),
            shadow: false,
        });
        draws.push(GuiDraw::Pop);
    }

    // Row 2: Saturation droplets from icons.png (7x7 each).
    let abs_sat = food.saturation.abs();
    let v = if food.saturation >= 0.0 { 27.0 } else { 34.0 };
    let mut sx = base_x + (food.saturation_bars - 1) * 7;
    let sy = base_y + 10;
    for slot in 0..food.saturation_bars {
        let i = (slot * 2) as f32;
        let effective = (abs_sat - i) / 2.0;
        let faded = abs_sat <= i;
        let u = if effective >= 1.0 {
            21.0
        } else if effective > 0.5 {
            14.0
        } else if effective > 0.25 {
            7.0
        } else if effective > 0.0 {
            0.0
        } else {
            28.0
        };
        draws.push(GuiDraw::Blit {
            texture: Cow::Borrowed(APPLESKIN_ICONS_TEXTURE),
            blend: Blend::Textured,
            x: sx,
            y: sy,
            w: 7,
            h: 7,
            uv: [u, v],
            src: [7, 7],
            tex: [256, 256],
            color: if faded { white(0.5) } else { WHITE },
        });
        sx -= 7;
    }
    if let Some(text) = &food.saturation_bars_text {
        let tx = base_x + food.saturation_bars * 7 + 2;
        draws.push(GuiDraw::Push(vec![
            PoseOp::Translate(tx as f32, (sy + 1) as f32),
            PoseOp::Scale(0.75, 0.75),
        ]));
        draws.push(GuiDraw::Text {
            text: Text::literal(text.clone()),
            x: 0,
            y: 0,
            color: color_from_float(1.0, 0.67, 0.67, 0.67),
            shadow: false,
        });
        draws.push(GuiDraw::Pop);
    }

    hud_layout::paint(batch, atlas, &draws);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn simulated_regen_matches_vanilla_exhaustion_budget() {
        // Full 20 hunger, 5.0 saturation, 0 exhaustion: fast regen heals multiple half-hearts
        // until exhaustion drains saturation below 0 and food drops below 18.
        let regen = simulated_natural_regen(20, 5.0, 0.0);
        assert!(regen > 4.0 && regen < 10.0, "expected realistic fast+slow regen, got {regen}");
        assert_eq!(simulated_natural_regen(17, 10.0, 0.0), 0.0);
    }

    #[test]
    fn saturation_and_hunger_overlays_emit_expected_icons() {
        let food_slots: Vec<[i32; 2]> = (0..10).map(|i| [100 - i * 8, 200]).collect();
        let mut draws = Vec::new();
        draw_saturation_overlay(0.0, 3.0, &food_slots, 1.0, &mut draws);
        assert_eq!(draws.len(), 2, "3.0 saturation spans 2 icons (1 full + 1 half)");

        draws.clear();
        draw_hunger_overlay(6, 10, &food_slots, 0.5, false, &mut draws);
        // Food 10..16 covers bars 5, 6, 7 -> 3 bars * 2 draws (faint container + filled icon)
        assert_eq!(draws.len(), 6);
    }
}

