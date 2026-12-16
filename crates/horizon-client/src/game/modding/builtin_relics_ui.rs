//! Relics 1.21+ Description, Leveling, Rank, Mode, Quality Reroll, Shatter,
//! Star Research UI, and `/relics` command.
//! Matches `Octo-Studios/relics` (`RelicDescriptionScreen`, `AbilityResearchScreen`,
//! `LevelingTemplate`, `ResearchTemplate`, `RelicsCommand`).

use super::relics_templates::{eval_stat, format_stat, relic_template};
use crate::game::Game;
use horizon_client::{hud::HudBatch, items::ItemStack, lang, text::Text, ui};
use horizon_core::random::RandomSource;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

const ABILITIES_PER_PAGE: usize = 4;

#[derive(Clone, Debug, Serialize, Deserialize)]
pub(crate) struct AbilityProgress {
    pub researched: bool,
    pub level: u8,
    pub enabled: bool,
    #[serde(default)]
    pub mode: u8,
}

impl Default for AbilityProgress {
    fn default() -> Self {
        Self {
            researched: false,
            level: 0,
            enabled: true,
            mode: 0,
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub(crate) struct RelicProgress {
    pub xp: u32,
    pub points: u32,
    pub quality: u8,
    #[serde(default)]
    pub rank: u8,
    #[serde(default)]
    pub rank_points: u32,
    pub abilities: HashMap<String, AbilityProgress>,
}

impl Default for RelicProgress {
    fn default() -> Self {
        Self {
            xp: 0,
            points: 1,
            quality: 3,
            rank: 0,
            rank_points: 0,
            abilities: HashMap::new(),
        }
    }
}

#[derive(Clone, Debug, Default)]
pub(crate) struct StarResearchState {
    pub item_id: String,
    pub ability_id: String,
    pub stars: Vec<[f32; 2]>,
    pub links: Vec<(usize, usize)>,
    pub next_idx: usize,
}

#[derive(Default)]
pub(crate) struct RelicUiState {
    pub open_item: Option<String>,
    pub research: Option<StarResearchState>,
    pub ability_page: usize,
    pub selected_ability: Option<String>,
}

pub(crate) fn is_relic_item(item_id: &str) -> bool {
    (item_id.starts_with("relics:")
        || item_id.starts_with("artifacts:")
        || item_id.starts_with("ramcompat:"))
        && !matches!(
            item_id,
            "relics:relic_experience_bottle"
                | "relics:golden_tooth"
                | "relics:pet_bone"
                | "relics:raw_meatball"
                | "relics:cooked_meatball"
                | "artifacts:mimic_spawn_egg"
        )
}

pub(crate) fn relic_short_id(item_id: &str) -> &str {
    item_id
        .strip_prefix("relics:")
        .or_else(|| item_id.strip_prefix("artifacts:"))
        .or_else(|| item_id.strip_prefix("ramcompat:"))
        .unwrap_or(item_id)
}

/// Canonical Relics 1.21+ New Gen ability IDs (matching `assets/relics/lang/en_us.json`
/// and `assets/relics/textures/gui/sprites/abilities/*`) plus legacy & compat relics.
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
        "relics:clot_of_time" | "relics:spatial_sign" => &["rewind"],
        "relics:piglin_mask" | "relics:bastion_ring" => &["neutrality", "barter", "looting"],
        "relics:chef_hat" => &["satiety"],
        "relics:cut_glass_boot" | "relics:ice_skates" => &["glass"],
        "relics:rider_flute" | "relics:horse_flute" => &["stable"],
        "relics:ring_of_the_seven_deadly_sins" => &[
            "pride", "envy", "wrath", "sloth", "greed", "gluttony", "lust",
        ],
        "relics:sphere_of_self_sacrifice" | "relics:holy_locket" => &["sacrifice"],
        "relics:hunting_belt" | "relics:hunter_belt" => &["slots", "pack"],
        "relics:experience_disperser" => &["dispersion"],
        "relics:glitchy_mantle" => &["distortion", "illusion", "glitch"],
        "relics:ghostly_mantle" => &["fog", "gaze", "spectral_escape"],
        "relics:shield_of_retaliation" | "relics:rage_glove" => &["retaliation"],
        "relics:astral_satchel" | "relics:enders_hand" => &["subspace"],
        "relics:shadow_glaive" => &["glaive", "saw"],
        "relics:spore_sack" => &["spore", "multiplying"],
        "relics:arrow_quiver" => &["receptacle", "leap"],
        "relics:infinity_ham" => &["autophagy", "infusion"],
        "relics:elytra_booster" => &["boost"],
        "relics:aqua_walker" => &["walking"],
        "relics:magma_walker" => &["pace"],
        "relics:amphibian_boot" => &["swimming", "slipping", "gills"],
        "relics:drowned_belt" => &["anchor", "pressure", "riptide"],
        "relics:blazing_flask" => &["bonfire"],
        "relics:ice_breaker" => &["sustainability", "impact"],
        "relics:wool_mitten" => &["mold"],
        "relics:leather_belt" => &["slots"],
        "ramcompat:frost_robe" => &["freeze", "icicle", "warming"],
        "ramcompat:stink_gland" => &["dash", "defense"],
        "ramcompat:tendon_lump" => &["tendon"],
        _ => &["passive"],
    }
}

pub(crate) fn max_rank_for_item(item_id: &str) -> u8 {
    relic_template(item_id).map_or(5, |t| t.leveling.max_rank)
}

pub(crate) fn max_level_for_rank(rank: u8) -> u8 {
    10 + rank.min(5) * 2
}

pub(crate) fn max_level_for_item(item_id: &str, rank: u8) -> u16 {
    if let Some(tpl) = relic_template(item_id) {
        tpl.max_level(rank.min(tpl.leveling.max_rank)).max(1)
    } else {
        u16::from(max_level_for_rank(rank))
    }
}

pub(crate) fn max_ability_level_for_rank(rank: u8) -> u8 {
    5 + rank.min(5)
}

pub(crate) fn max_ability_level_for_item(item_id: &str, ability: &str, rank: u8) -> u8 {
    if let Some(tpl) = relic_template(item_id)
        && let Some(ab) = tpl.ability(ability)
    {
        return ab
            .level_contribution_at(rank.min(tpl.leveling.max_rank))
            .clamp(1, u16::from(u8::MAX)) as u8;
    }
    max_ability_level_for_rank(rank)
}

pub(crate) fn xp_to_level_for_item(item_id: &str, xp: u32, rank: u8) -> u16 {
    if let Some(tpl) = relic_template(item_id) {
        tpl.level_from_xp(xp, rank.min(tpl.leveling.max_rank))
    } else {
        u16::from(xp_to_level_with_rank(xp, rank))
    }
}

pub(crate) fn xp_for_level_of_item(item_id: &str, level: u16) -> u32 {
    if let Some(tpl) = relic_template(item_id) {
        tpl.total_xp_for_level(level)
    } else {
        xp_for_level(level.min(u16::from(u8::MAX)) as u8)
    }
}

pub(crate) fn xp_to_level_with_rank(xp: u32, rank: u8) -> u8 {
    let cap = max_level_for_rank(rank);
    let mut lv = 1u8;
    let mut req = 100u32;
    let mut acc = 0u32;
    while lv < cap && xp >= acc + req {
        acc += req;
        lv += 1;
        req += 100;
    }
    lv
}

pub(crate) fn xp_for_level(level: u8) -> u32 {
    let mut acc = 0u32;
    let mut req = 100u32;
    for _ in 1..level.max(1) {
        acc = acc.saturating_add(req);
        req = req.saturating_add(100);
    }
    acc
}

/// Scales Java `ResearchTemplate` star grid coordinates `(x, y)` onto the research UI canvas.
fn build_constellation_for(item_id: &str, ab: &str) -> (Vec<[f32; 2]>, Vec<(usize, usize)>) {
    if let Some(tpl) = relic_template(item_id)
        && let Some(spec) = tpl.ability(ab)
        && !spec.stars.is_empty()
    {
        let mut min_x = f32::MAX;
        let mut max_x = f32::MIN;
        let mut min_y = f32::MAX;
        let mut max_y = f32::MIN;
        for &(x, y) in spec.stars {
            let fx = f32::from(x);
            let fy = f32::from(y);
            min_x = min_x.min(fx);
            max_x = max_x.max(fx);
            min_y = min_y.min(fy);
            max_y = max_y.max(fy);
        }
        let span_x = (max_x - min_x).max(1.0);
        let span_y = (max_y - min_y).max(1.0);
        let canvas_w = 196.0_f32;
        let canvas_h = 130.0_f32;
        let scale = (canvas_w / span_x).min(canvas_h / span_y).min(7.5);
        let off_x = 36.0 + (canvas_w - span_x * scale) * 0.5;
        let off_y = 48.0 + (canvas_h - span_y * scale) * 0.5;
        let stars = spec
            .stars
            .iter()
            .map(|&(x, y)| {
                [
                    off_x + (f32::from(x) - min_x) * scale,
                    off_y + (f32::from(y) - min_y) * scale,
                ]
            })
            .collect();
        let links = spec
            .links
            .iter()
            .map(|&(a, b)| (usize::from(a), usize::from(b)))
            .collect();
        return (stars, links);
    }
    let stars = vec![
        [42.0, 76.0],
        [102.0, 56.0],
        [182.0, 82.0],
        [146.0, 146.0],
        [68.0, 138.0],
    ];
    let links = vec![(0, 1), (1, 2), (2, 3), (3, 4)];
    (stars, links)
}

fn rgba(r: u8, g: u8, b: u8, a: u8) -> u32 {
    u32::from_be_bytes([a, b, g, r])
}

/// Formats a localized Relics lang key supporting positional `%1$s`..`%7$s`,
/// sequential `%s` / `%d`, and escaped `%%`.
pub(crate) fn tr_relics_fmt(key: &str, args: &[&str]) -> String {
    let mut out = lang::get(key);
    for (idx, arg) in args.iter().enumerate() {
        let token = format!("%{}$s", idx + 1);
        if out.contains(&token) {
            out = out.replace(&token, arg);
            continue;
        }
        let next = match (out.find("%s"), out.find("%d")) {
            (Some(a), Some(b)) => Some(a.min(b)),
            (a, b) => a.or(b),
        };
        if let Some(at) = next {
            out.replace_range(at..at + 2, arg);
        }
    }
    out.replace("%%", "%")
}

/// Resolves localized ability title, preferring New Gen `relics.description.*` keys.
fn ability_title(short: &str, ab: &str) -> String {
    let new_key = format!("relics.description.{short}.ability.{ab}");
    let new_val = lang::get(&new_key);
    if new_val != new_key {
        return new_val;
    }
    let old_key = format!("tooltip.relics.{short}.ability.{ab}");
    let old_val = lang::get(&old_key);
    if old_val != old_key {
        return old_val;
    }
    ab.replace('_', " ")
}

/// Resolves localized ability or relic description with exact Java stat values substituted.
fn ability_or_relic_description(
    item_id: &str,
    short: &str,
    ab: Option<&str>,
    mode: u8,
    prog: &RelicProgress,
) -> String {
    let format_with_stats = |raw: &str, ab_name: &str| -> String {
        let mut s = raw.replace("%%", "%");
        if let Some(tpl) = relic_template(item_id)
            && let Some(spec) = tpl.ability(ab_name)
        {
            let lv = xp_to_level_for_item(item_id, prog.xp, prog.rank);
            let ab_pts = prog.abilities.get(ab_name).map_or(1, |a| a.level);
            let q10 = (prog.quality.min(5)) * 2;
            for (idx, st) in spec.stats.iter().enumerate() {
                let val = eval_stat(tpl, spec, st, q10, lv, ab_pts);
                let txt = format_stat(st, val);
                s = s.replace(&format!("%{}$s", idx + 1), &txt);
            }
        }
        clean_template_placeholders(&s)
    };
    if let Some(ab) = ab {
        if short == "midnight_mantle" && ab == "phase" {
            let mode_name = if mode == 0 { "full_moon" } else { "new_moon" };
            let mkey = format!("relics.description.{short}.ability.{ab}.{mode_name}.description");
            let mval = lang::get(&mkey);
            if mval != mkey {
                return format_with_stats(&mval, ab);
            }
        }
        let akey = format!("relics.description.{short}.ability.{ab}.description");
        let aval = lang::get(&akey);
        if aval != akey {
            return format_with_stats(&aval, ab);
        }
    }
    let rkey = format!("relics.description.{short}.description");
    let rval = lang::get(&rkey);
    if rval != rkey {
        return clean_template_placeholders(&rval);
    }
    String::new()
}

fn clean_template_placeholders(raw: &str) -> String {
    let mut s = raw.replace("%%", "%");
    for i in 1..=9 {
        s = s.replace(&format!("%{i}$s"), "#");
    }
    s
}

/// Resolves the `HudAtlas` sprite key for a relic ability icon.
fn ability_sprite_key(
    atlas: &horizon_client::hud::HudAtlas,
    short: &str,
    ab: &str,
    enabled: bool,
    mode: u8,
) -> Option<String> {
    let mut candidates: Vec<String> = Vec::with_capacity(4);
    if short == "midnight_mantle" && ab == "phase" {
        let suffix = if mode == 0 { "full_moon" } else { "new_moon" };
        candidates.push(format!(
            "relics:gui/sprites/abilities/{short}/phase_{suffix}"
        ));
    }
    let state_suffix = if enabled { "enabled" } else { "disabled" };
    candidates.push(format!(
        "relics:gui/sprites/abilities/{short}/{ab}_{state_suffix}"
    ));
    candidates.push(format!("relics:gui/sprites/abilities/{short}/{ab}"));
    candidates.push("relics:gui/sprites/abilities/missing".to_owned());
    candidates
        .into_iter()
        .find(|k| atlas.sprites.contains_key(k))
}

fn wrap_lines(text: &str, max_chars: usize, max_lines: usize) -> Vec<String> {
    let mut lines = Vec::new();
    let mut current = String::new();
    for word in text.split_whitespace() {
        let add_len = if current.is_empty() {
            word.len()
        } else {
            word.len() + 1
        };
        if !current.is_empty() && current.len() + add_len > max_chars {
            lines.push(std::mem::take(&mut current));
            if lines.len() >= max_lines {
                break;
            }
        }
        if !current.is_empty() {
            current.push(' ');
        }
        current.push_str(word);
    }
    if lines.len() < max_lines && !current.is_empty() {
        lines.push(current);
    }
    if lines.len() == max_lines
        && text.len() > max_chars * max_lines
        && let Some(last) = lines.last_mut()
    {
        if last.len() > max_chars.saturating_sub(3) {
            last.truncate(max_chars.saturating_sub(3));
        }
        last.push_str("...");
    }
    lines
}

fn is_mode_ability(item_id: &str, ab: &str) -> bool {
    matches!(item_id, "relics:midnight_mantle" | "relics:midnight_robe") && ab == "phase"
}

fn phase_mode_label(mode: u8) -> String {
    let key = if mode == 0 {
        "relics.description.midnight_mantle.ability.phase.mode.full_moon"
    } else {
        "relics.description.midnight_mantle.ability.phase.mode.new_moon"
    };
    lang::get(key)
}

fn hit(cx: f32, cy: f32, x: f32, y: f32, w: f32, h: f32) -> bool {
    cx >= x && cx < x + w && cy >= y && cy < y + h
}

impl Game<'_> {
    pub(crate) fn ensure_relic_progress(&mut self, item_id: &str) -> &mut RelicProgress {
        let list = relic_abilities(item_id);
        let entry = self
            .relics
            .progress
            .entry(item_id.to_owned())
            .or_insert_with(|| {
                let mut abilities = HashMap::new();
                for (i, &ab) in list.iter().enumerate() {
                    abilities.insert(
                        ab.to_owned(),
                        AbilityProgress {
                            researched: i == 0,
                            level: if i == 0 { 1 } else { 0 },
                            enabled: true,
                            mode: 0,
                        },
                    );
                }
                RelicProgress {
                    xp: 0,
                    points: 1,
                    quality: 3,
                    rank: 0,
                    rank_points: 0,
                    abilities,
                }
            });
        // Migrate old ability keys seamlessly from pre-1.21 saves
        for (old, new) in [
            ("storage", "subspace"),
            ("anchor", "rewind"),
            ("summon", "stable"),
        ] {
            if list.contains(&new)
                && !entry.abilities.contains_key(new)
                && let Some(prev) = entry.abilities.remove(old)
            {
                entry.abilities.insert(new.to_owned(), prev);
            }
        }
        for (i, &ab) in list.iter().enumerate() {
            entry
                .abilities
                .entry(ab.to_owned())
                .or_insert_with(|| AbilityProgress {
                    researched: i == 0,
                    level: if i == 0 { 1 } else { 0 },
                    enabled: true,
                    mode: 0,
                });
        }
        entry
    }

    pub(crate) fn grant_relic_xp_full(&mut self, item_id: &str, amount: u32) {
        self.grant_relic_xp_inner(item_id, amount, true);
    }

    fn grant_relic_xp_inner(&mut self, item_id: &str, amount: u32, disperse: bool) {
        if amount == 0 {
            return;
        }
        let (prev_lv, new_lv) = {
            let entry = self.ensure_relic_progress(item_id);
            let rank = entry.rank;
            let prev = xp_to_level_for_item(item_id, entry.xp, rank);
            entry.xp = entry.xp.saturating_add(amount);
            let next = xp_to_level_for_item(item_id, entry.xp, rank);
            if next > prev {
                entry.points = entry.points.saturating_add(u32::from(next - prev));
            }
            (prev, next)
        };
        if new_lv > prev_lv
            && let Some(p) = self.player.as_ref()
        {
            self.emit_sound(
                "relics:table_upgrade",
                [p.position.x, p.position.y + 1.0, p.position.z],
                0.55,
                1.15,
            );
        }

        // Experience Disperser: share `distribution_ratio` of earned XP with all other equipped relics (1:1 Java `ExperienceDisperserItem`).
        if disperse
            && item_id != "relics:experience_disperser"
            && self.has_curio("relics:experience_disperser")
            && let Some(ratio) =
                self.relic_stat("relics:experience_disperser", "dispersion", "distribution_ratio")
            && ratio > 0.0
        {
            let shared = (f64::from(amount) * ratio).round().max(1.0) as u32;
            let others: Vec<String> = self
                .curios
                .slots
                .iter()
                .filter_map(|s| s.as_ref().map(|st| st.item.to_string()))
                .filter(|id| {
                    id != item_id && id != "relics:experience_disperser" && is_relic_item(id)
                })
                .collect();
            for other in others {
                self.grant_relic_xp_inner(&other, shared, false);
            }
            self.grant_relic_xp_inner("relics:experience_disperser", 1, false);
        }
    }

    pub(crate) fn relic_rank(&self, item_id: &str) -> u8 {
        let cap = max_rank_for_item(item_id);
        self.relics
            .progress
            .get(item_id)
            .map_or(0, |p| p.rank.min(cap))
    }

    /// Evaluates a Relic ability stat using the exact 1:1 Java `RelicsScalingModels` &
    /// `AbilityStatData` formula from `relics_templates.rs`. Returns `None` if the ability
    /// is unresearched/disabled or the stat does not exist.
    #[allow(dead_code)]
    pub(crate) fn relic_stat(&self, item_id: &str, ability: &str, stat: &str) -> Option<f64> {
        let tpl = relic_template(item_id)?;
        let ab = tpl.ability(ability)?;
        let st = ab.stats.iter().find(|s| s.id == stat)?;
        let (q10, lv, ab_pts) = if let Some(prog) = self.relics.progress.get(item_id) {
            if let Some(ap) = prog.abilities.get(ability)
                && (!ap.researched || !ap.enabled || ap.level == 0)
            {
                return None;
            }
            let lv = xp_to_level_for_item(item_id, prog.xp, prog.rank);
            let pts = prog.abilities.get(ability).map_or(1, |a| a.level);
            (prog.quality.min(5) * 2, lv, pts)
        } else {
            if tpl.abilities.first().map(|a| a.id) != Some(ability) && ab.required_level > 0 {
                return None;
            }
            (6, 0, 1)
        };
        Some(eval_stat(tpl, ab, st, q10, lv, ab_pts))
    }

    /// Returns true if the relic's current rank meets the Java `rankModifier(rank, id)` threshold.
    #[allow(dead_code)]
    pub(crate) fn relic_has_rank_mod(&self, item_id: &str, ability: &str, mod_id: &str) -> bool {
        let Some(tpl) = relic_template(item_id) else {
            return false;
        };
        let Some(ab) = tpl.ability(ability) else {
            return false;
        };
        let Some(&(req_rank, _)) = ab.rank_modifiers.iter().find(|&&(_, id)| id == mod_id) else {
            return false;
        };
        self.relic_rank(item_id) >= req_rank
    }

    pub(crate) fn relic_ability_level(&self, item_id: &str, ability: &str) -> u8 {
        self.relics
            .progress
            .get(item_id)
            .and_then(|p| p.abilities.get(ability))
            .filter(|a| a.researched && a.enabled)
            .map_or(0, |a| a.level)
    }

    pub(crate) fn relic_ability_mode(&self, item_id: &str, ability: &str) -> u8 {
        self.relics
            .progress
            .get(item_id)
            .and_then(|p| p.abilities.get(ability))
            .map_or(0, |a| a.mode)
    }

    pub(crate) fn relic_ability_multiplier(&self, item_id: &str, ability: &str) -> f32 {
        let Some(prog) = self.relics.progress.get(item_id) else {
            return if relic_abilities(item_id).first().copied() == Some(ability) {
                1.0
            } else {
                0.0
            };
        };
        let q_mult = 0.75 + 0.05 * prog.quality as f32 + 0.06 * prog.rank.min(5) as f32;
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
        self.relics.ui.ability_page = 0;
        self.relics.ui.selected_ability = relic_abilities(item_id).first().map(|s| (*s).to_owned());
    }

    fn relic_ui_rect(&self, batch: &HudBatch) -> Option<[f32; 4]> {
        self.relics.ui.open_item.as_ref()?;
        let w = 268.0f32.min(batch.width - 16.0);
        let h = 208.0f32.min(batch.height - 16.0);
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
        let (cx, cy) = self.cursor;

        // Backdrop & golden frame
        batch.fill(
            &self.gui.atlas,
            rect[0],
            rect[1],
            rect[2],
            rect[3],
            rgba(16, 14, 24, 246),
        );
        let gold = rgba(212, 175, 55, 255);
        batch.fill(&self.gui.atlas, rect[0], rect[1], rect[2], 1.5, gold);
        batch.fill(
            &self.gui.atlas,
            rect[0],
            rect[1] + rect[3] - 1.5,
            rect[2],
            1.5,
            gold,
        );
        batch.fill(&self.gui.atlas, rect[0], rect[1], 1.5, rect[3], gold);
        batch.fill(
            &self.gui.atlas,
            rect[0] + rect[2] - 1.5,
            rect[1],
            1.5,
            rect[3],
            gold,
        );

        // Close button (registered via ui::button for controller navigation)
        let close_x = rect[0] + rect[2] - 20.0;
        let close_y = rect[1] + 5.0;
        let close_lbl = lang::get("tooltip.relics.close");
        ui::button(
            batch,
            &self.gui.atlas,
            close_x,
            close_y,
            15.0,
            15.0,
            &Text::literal(close_lbl),
            true,
            hit(cx, cy, close_x, close_y, 15.0, 15.0),
        );

        let short = relic_short_id(&item_id);

        // Star Constellation Research mini-game
        if let Some(res) = self.relics.ui.research.clone() {
            let header = ability_title(relic_short_id(&res.item_id), &res.ability_id);
            batch.text(
                &self.gui.atlas,
                &header,
                rect[0] + 10.0,
                rect[1] + 8.0,
                rgba(255, 215, 90, 255),
                false,
            );

            let hint = lang::get("tooltip.relics.research.hint");
            batch.text(
                &self.gui.atlas,
                &hint,
                rect[0] + 10.0,
                rect[1] + 22.0,
                rgba(185, 205, 230, 255),
                false,
            );

            for &(ia, ib) in &res.links {
                let (Some(&a), Some(&b)) = (res.stars.get(ia), res.stars.get(ib)) else {
                    continue;
                };
                let lit = ia < res.next_idx && ib < res.next_idx;
                let col = if lit {
                    rgba(255, 218, 80, 255)
                } else {
                    rgba(90, 100, 130, 160)
                };
                let steps = 14;
                for s in 0..=steps {
                    let t = s as f32 / steps as f32;
                    let px = rect[0] + a[0] + (b[0] - a[0]) * t;
                    let py = rect[1] + a[1] + (b[1] - a[1]) * t;
                    batch.fill(&self.gui.atlas, px - 1.0, py - 1.0, 2.0, 2.0, col);
                }
            }
            for (idx, pos) in res.stars.iter().enumerate() {
                let sx = rect[0] + pos[0] - 10.0;
                let sy = rect[1] + pos[1] - 10.0;
                let active = idx == res.next_idx;
                let num = format!("{}", idx + 1);
                ui::button(
                    batch,
                    &self.gui.atlas,
                    sx,
                    sy,
                    20.0,
                    20.0,
                    &Text::literal(num),
                    active || idx < res.next_idx,
                    hit(cx, cy, sx, sy, 20.0, 20.0),
                );
                if idx < res.next_idx {
                    batch.fill(&self.gui.atlas, sx, sy, 20.0, 2.0, rgba(80, 235, 130, 255));
                } else if active {
                    batch.fill(&self.gui.atlas, sx, sy, 20.0, 2.0, rgba(255, 220, 70, 255));
                }
            }
            return;
        }

        // Item icon + localized name
        let stack = ItemStack::new(&item_id, 1);
        self.draw_item(batch, &stack, rect[0] + 8.0, rect[1] + 6.0);

        let ns = if item_id.starts_with("artifacts:") {
            "artifacts"
        } else if item_id.starts_with("ramcompat:") {
            "ramcompat"
        } else {
            "relics"
        };
        let title_key = format!("item.{ns}.{short}");
        let title = lang::get(&title_key);
        let title_str = if title == title_key { short } else { &title };
        batch.text(
            &self.gui.atlas,
            title_str,
            rect[0] + 28.0,
            rect[1] + 9.0,
            rgba(255, 224, 120, 255),
            false,
        );

        let prog = self
            .relics
            .progress
            .get(&item_id)
            .cloned()
            .unwrap_or_default();
        let max_lv = max_level_for_item(&item_id, prog.rank);
        let lv = xp_to_level_for_item(&item_id, prog.xp, prog.rank);
        let stars: String = (0..5)
            .map(|i| if i < prog.quality { '*' } else { '.' })
            .collect();
        let lv_s = lv.to_string();
        let max_lv_s = max_lv.to_string();
        let rank_s = prog.rank.to_string();
        let xp_s = prog.xp.to_string();
        let pts_s = prog.points.to_string();
        let rp_s = prog.rank_points.to_string();
        let info_line = tr_relics_fmt(
            "tooltip.relics.stats_line",
            &[&lv_s, &max_lv_s, &rank_s, &xp_s, &pts_s, &rp_s, &stars],
        );
        batch.text(
            &self.gui.atlas,
            &info_line,
            rect[0] + 10.0,
            rect[1] + 25.0,
            rgba(200, 220, 245, 255),
            false,
        );

        // Action bar: Reroll, Rank Up, Shatter (all ui::button)
        let btn_y = rect[1] + 38.0;
        let btn_w = (rect[2] - 28.0) / 3.0;
        let reroll_x = rect[0] + 10.0;
        ui::button(
            batch,
            &self.gui.atlas,
            reroll_x,
            btn_y,
            btn_w,
            16.0,
            &Text::literal(lang::get("tooltip.relics.reroll")),
            prog.points > 0,
            hit(cx, cy, reroll_x, btn_y, btn_w, 16.0),
        );

        let rank_x = reroll_x + btn_w + 4.0;
        let can_rank = prog.rank < max_rank_for_item(&item_id) && prog.rank_points > 0;
        ui::button(
            batch,
            &self.gui.atlas,
            rank_x,
            btn_y,
            btn_w,
            16.0,
            &Text::literal(lang::get("tooltip.relics.rank_up")),
            can_rank,
            hit(cx, cy, rank_x, btn_y, btn_w, 16.0),
        );

        let shatter_x = rank_x + btn_w + 4.0;
        ui::button(
            batch,
            &self.gui.atlas,
            shatter_x,
            btn_y,
            btn_w,
            16.0,
            &Text::literal(lang::get("tooltip.relics.shatter")),
            true,
            hit(cx, cy, shatter_x, btn_y, btn_w, 16.0),
        );

        // Paged Ability Rows
        let abilities = relic_abilities(&item_id);
        let page_count = abilities.len().div_ceil(ABILITIES_PER_PAGE).max(1);
        let page = self.relics.ui.ability_page.min(page_count - 1);
        self.relics.ui.ability_page = page;
        let start = page * ABILITIES_PER_PAGE;
        let end = (start + ABILITIES_PER_PAGE).min(abilities.len());
        let mut y = rect[1] + 58.0;
        for &ab in &abilities[start..end] {
            let max_ab_lv = max_ability_level_for_item(&item_id, ab, prog.rank);
            let st = prog.abilities.get(ab).cloned().unwrap_or_default();
            let selected = self.relics.ui.selected_ability.as_deref() == Some(ab);
            let row_bg = if selected {
                rgba(48, 44, 72, 240)
            } else {
                rgba(30, 28, 44, 232)
            };
            batch.fill(
                &self.gui.atlas,
                rect[0] + 8.0,
                y,
                rect[2] - 16.0,
                22.0,
                row_bg,
            );

            // Real 16x16 ability icon sprite
            if let Some(sprite) = ability_sprite_key(
                &self.gui.atlas,
                short,
                ab,
                st.enabled && st.researched,
                st.mode,
            ) {
                batch.sprite_scaled(
                    &self.gui.atlas,
                    &sprite,
                    rect[0] + 11.0,
                    y + 3.0,
                    16.0,
                    16.0,
                    u32::MAX,
                );
            }

            let ab_txt = ability_title(short, ab);
            let lv_str = st.level.to_string();
            let max_ab_s = max_ab_lv.to_string();
            let row_txt = tr_relics_fmt(
                "tooltip.relics.ability_level",
                &[&ab_txt, &lv_str, &max_ab_s],
            );
            batch.text(
                &self.gui.atlas,
                &row_txt,
                rect[0] + 31.0,
                y + 7.0,
                rgba(235, 235, 245, 255),
                false,
            );

            if !st.researched {
                let rx = rect[0] + rect[2] - 72.0;
                ui::button(
                    batch,
                    &self.gui.atlas,
                    rx,
                    y + 3.0,
                    60.0,
                    16.0,
                    &Text::literal(lang::get("tooltip.relics.research")),
                    true,
                    hit(cx, cy, rx, y + 3.0, 60.0, 16.0),
                );
            } else {
                let can_up = prog.points > 0 && st.level < max_ab_lv;
                let ux = rect[0] + rect[2] - 88.0;
                ui::button(
                    batch,
                    &self.gui.atlas,
                    ux,
                    y + 3.0,
                    24.0,
                    16.0,
                    &Text::literal(lang::get("tooltip.relics.upgrade")),
                    can_up,
                    hit(cx, cy, ux, y + 3.0, 24.0, 16.0),
                );

                let tx = rect[0] + rect[2] - 60.0;
                let toggle_lbl = if is_mode_ability(&item_id, ab) {
                    phase_mode_label(st.mode)
                } else if st.enabled {
                    lang::get("tooltip.relics.on")
                } else {
                    lang::get("tooltip.relics.off")
                };
                ui::button(
                    batch,
                    &self.gui.atlas,
                    tx,
                    y + 3.0,
                    48.0,
                    16.0,
                    &Text::literal(toggle_lbl),
                    true,
                    hit(cx, cy, tx, y + 3.0, 48.0, 16.0),
                );
            }
            y += 24.0;
        }

        // Pager controls if > 4 abilities (e.g., Ring of the Seven Deadly Sins)
        let foot_y = rect[1] + rect[3] - 46.0;
        if page_count > 1 {
            let px = rect[0] + 10.0;
            ui::button(
                batch,
                &self.gui.atlas,
                px,
                foot_y - 16.0,
                22.0,
                14.0,
                &Text::literal(lang::get("tooltip.relics.prev_page")),
                page > 0,
                hit(cx, cy, px, foot_y - 16.0, 22.0, 14.0),
            );
            let page_txt = format!("{}/{}", page + 1, page_count);
            batch.text(
                &self.gui.atlas,
                &page_txt,
                px + 28.0,
                foot_y - 13.0,
                rgba(210, 210, 230, 255),
                false,
            );
            let nx = px + 56.0;
            ui::button(
                batch,
                &self.gui.atlas,
                nx,
                foot_y - 16.0,
                22.0,
                14.0,
                &Text::literal(lang::get("tooltip.relics.next_page")),
                page + 1 < page_count,
                hit(cx, cy, nx, foot_y - 16.0, 22.0, 14.0),
            );
        }

        // Description box at bottom
        batch.fill(
            &self.gui.atlas,
            rect[0] + 8.0,
            foot_y,
            rect[2] - 16.0,
            38.0,
            rgba(22, 20, 34, 240),
        );
        let sel_ab = self.relics.ui.selected_ability.as_deref();
        let sel_mode = sel_ab
            .and_then(|ab| prog.abilities.get(ab))
            .map_or(0, |a| a.mode);
        let desc = ability_or_relic_description(&item_id, short, sel_ab, sel_mode, &prog);
        let max_chars = ((rect[2] - 24.0) / 5.4).floor().max(24.0) as usize;
        for (idx, line) in wrap_lines(&desc, max_chars, 3).iter().enumerate() {
            batch.text(
                &self.gui.atlas,
                line,
                rect[0] + 12.0,
                foot_y + 4.0 + idx as f32 * 11.0,
                rgba(195, 205, 225, 255),
                false,
            );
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
        if !hit(cx, cy, rect[0], rect[1], rect[2], rect[3]) {
            return false;
        }

        // Close [X]
        let close_x = rect[0] + rect[2] - 20.0;
        let close_y = rect[1] + 5.0;
        if hit(cx, cy, close_x, close_y, 15.0, 15.0) {
            if self.relics.ui.research.is_some() {
                self.relics.ui.research = None;
            } else {
                self.relics.ui.open_item = None;
            }
            self.emit_sound("minecraft:ui.button.click", [0.0, 0.0, 0.0], 0.5, 1.0);
            return true;
        }

        // Star Constellation mini-game click
        if let Some(mut res) = self.relics.ui.research.take() {
            if let Some(pos) = res.stars.get(res.next_idx).copied() {
                let sx = rect[0] + pos[0] - 10.0;
                let sy = rect[1] + pos[1] - 10.0;
                if hit(cx, cy, sx, sy, 20.0, 20.0) {
                    res.next_idx += 1;
                    self.emit_sound(
                        "relics:connect_stars",
                        [0.0, 0.0, 0.0],
                        0.85,
                        0.95 + 0.08 * res.next_idx as f32,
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
                        self.emit_sound("relics:finish_research", [0.0, 0.0, 0.0], 0.9, 1.0);
                        return true;
                    }
                }
            }
            self.relics.ui.research = Some(res);
            return true;
        }

        // Action bar buttons
        let btn_y = rect[1] + 38.0;
        let btn_w = (rect[2] - 28.0) / 3.0;
        let reroll_x = rect[0] + 10.0;
        let rank_x = reroll_x + btn_w + 4.0;
        let shatter_x = rank_x + btn_w + 4.0;

        // Reroll Quality (costs 1 ability point)
        if hit(cx, cy, reroll_x, btn_y, btn_w, 16.0) {
            let roll = (self.world.random.next_int_bound(6).unwrap_or(3) as u8).min(5);
            let prog = self.ensure_relic_progress(&item_id);
            if prog.points > 0 {
                prog.points -= 1;
                prog.quality = roll;
                self.save_curios_to_disk();
                self.emit_sound("relics:table_reroll", [0.0, 0.0, 0.0], 0.85, 1.0);
            }
            return true;
        }

        // Rank Up (consumes 1 rank point, scales max level & ability caps per Java `AbilityTemplate`)
        if hit(cx, cy, rank_x, btn_y, btn_w, 16.0) {
            let rank_cap = max_rank_for_item(&item_id);
            let upgraded = {
                let prog = self.ensure_relic_progress(&item_id);
                if prog.rank < rank_cap && prog.rank_points > 0 {
                    prog.rank_points -= 1;
                    prog.rank += 1;
                    prog.points = prog.points.saturating_add(1);
                    true
                } else {
                    false
                }
            };
            if upgraded {
                self.save_curios_to_disk();
                self.emit_sound("relics:table_upgrade", [0.0, 0.0, 0.0], 0.9, 1.1);
            }
            return true;
        }

        // Shatter / Dismantle: removes 1 relic from Curios or inventory -> awards +1 rank_point + 2 XP bottles
        if hit(cx, cy, shatter_x, btn_y, btn_w, 16.0) {
            let mut removed = false;
            if let Some(slot) = self
                .curios
                .slots
                .iter_mut()
                .find(|s| s.as_ref().is_some_and(|st| *st.item == item_id))
            {
                *slot = None;
                removed = true;
            } else if let Some(slot) = self.inventory.iter_mut().find(|s| {
                s.as_ref()
                    .is_some_and(|st| *st.item == item_id && st.count > 0)
            }) {
                if let Some(st) = slot.as_mut() {
                    if st.count <= 1 {
                        *slot = None;
                    } else {
                        st.count -= 1;
                    }
                    removed = true;
                }
            }
            if removed {
                let prog = self.ensure_relic_progress(&item_id);
                let refunded = 1 + u32::from(prog.rank);
                prog.rank_points = prog.rank_points.saturating_add(refunded);
                self.save_curios_to_disk();
                let bottles = ItemStack::new("relics:relic_experience_bottle", 2);
                let _ = self.add_stack_to_inventory(bottles);
                self.relics.ui.open_item = None;
                self.emit_sound("relics:table_reset", [0.0, 0.0, 0.0], 0.9, 1.0);
            }
            return true;
        }

        // Pager clicks
        let abilities = relic_abilities(&item_id);
        let page_count = abilities.len().div_ceil(ABILITIES_PER_PAGE).max(1);
        let page = self.relics.ui.ability_page.min(page_count - 1);
        let foot_y = rect[1] + rect[3] - 46.0;
        if page_count > 1 {
            let px = rect[0] + 10.0;
            let nx = px + 56.0;
            if page > 0 && hit(cx, cy, px, foot_y - 16.0, 22.0, 14.0) {
                self.relics.ui.ability_page = page - 1;
                self.emit_sound("minecraft:ui.button.click", [0.0, 0.0, 0.0], 0.5, 1.0);
                return true;
            }
            if page + 1 < page_count && hit(cx, cy, nx, foot_y - 16.0, 22.0, 14.0) {
                self.relics.ui.ability_page = page + 1;
                self.emit_sound("minecraft:ui.button.click", [0.0, 0.0, 0.0], 0.5, 1.0);
                return true;
            }
        }

        // Ability rows
        let start = page * ABILITIES_PER_PAGE;
        let end = (start + ABILITIES_PER_PAGE).min(abilities.len());
        let mut y = rect[1] + 58.0;
        for &ab in &abilities[start..end] {
            if cy >= y && cy < y + 22.0 {
                self.relics.ui.selected_ability = Some(ab.to_owned());
                let researched = self
                    .relics
                    .progress
                    .get(&item_id)
                    .and_then(|p| p.abilities.get(ab))
                    .is_some_and(|a| a.researched);
                if !researched && hit(cx, cy, rect[0] + rect[2] - 72.0, y + 3.0, 60.0, 16.0) {
                    let (stars, links) = build_constellation_for(&item_id, ab);
                    self.relics.ui.research = Some(StarResearchState {
                        item_id: item_id.clone(),
                        ability_id: ab.to_owned(),
                        stars,
                        links,
                        next_idx: 0,
                    });
                    self.emit_sound("relics:connect_stars", [0.0, 0.0, 0.0], 0.6, 1.0);
                    return true;
                }
                if researched && hit(cx, cy, rect[0] + rect[2] - 88.0, y + 3.0, 24.0, 16.0) {
                    let upgraded = {
                        let prog = self.ensure_relic_progress(&item_id);
                        let max_ab_lv = max_ability_level_for_item(&item_id, ab, prog.rank);
                        let can_up = prog.points > 0
                            && prog.abilities.get(ab).is_some_and(|a| a.level < max_ab_lv);
                        if can_up {
                            prog.points -= 1;
                            if let Some(a) = prog.abilities.get_mut(ab) {
                                a.level += 1;
                            }
                            true
                        } else {
                            false
                        }
                    };
                    if upgraded {
                        self.save_curios_to_disk();
                        self.emit_sound("relics:table_upgrade", [0.0, 0.0, 0.0], 0.8, 1.2);
                    }
                    return true;
                }
                if researched && hit(cx, cy, rect[0] + rect[2] - 60.0, y + 3.0, 48.0, 16.0) {
                    let is_mode = is_mode_ability(&item_id, ab);
                    {
                        let prog = self.ensure_relic_progress(&item_id);
                        if let Some(a) = prog.abilities.get_mut(ab) {
                            if is_mode {
                                a.mode = (a.mode + 1) % 2;
                                a.enabled = true;
                            } else {
                                a.enabled = !a.enabled;
                            }
                        }
                    }
                    if is_mode {
                        self.relics.midnight_phase_switch_ticks = 200;
                        self.emit_sound("relics:table_reroll", [0.0, 0.0, 0.0], 0.75, 1.1);
                    } else {
                        self.emit_sound("minecraft:ui.button.click", [0.0, 0.0, 0.0], 0.5, 1.0);
                    }
                    self.save_curios_to_disk();
                    return true;
                }
                return true;
            }
            y += 24.0;
        }
        true
    }

    /// `/relics` admin & debug command matching `RelicsCommand.java`:
    /// - `/relics ui`
    /// - `/relics relic maximize | minimize`
    /// - `/relics relic level <set|add|take> <n>`
    /// - `/relics relic experience <set|add|take> <n>`
    /// - `/relics relic rank <set|add|take> <n>`
    /// - `/relics research <unlock|reset>`
    pub(crate) fn cmd_relics(&mut self, line: &str) -> bool {
        self.ensure_curios_loaded();
        let parts: Vec<&str> = line.split_whitespace().collect();
        let sub = parts.get(1).copied().unwrap_or("");
        let held = self.held().map(|s| s.item.to_string());

        let Some(item_id) = held.filter(|id| is_relic_item(id)) else {
            self.feedback_unbroadcast(Text::literal(lang::get("command.relics.base.not_relic")));
            return true;
        };

        match sub {
            "ui" => {
                self.curios.open = true;
                self.open_relic_ui(&item_id);
                self.screen = crate::game::Screen::Inventory;
                true
            }
            "research" => {
                let action = parts.get(2).copied().unwrap_or("");
                let list = relic_abilities(&item_id);
                match action {
                    "unlock" => {
                        let prog = self.ensure_relic_progress(&item_id);
                        for &ab in list {
                            let st = prog.abilities.entry(ab.to_owned()).or_default();
                            st.researched = true;
                            st.level = st.level.max(1);
                            st.enabled = true;
                        }
                        self.save_curios_to_disk();
                        self.emit_sound("relics:finish_research", [0.0, 0.0, 0.0], 0.85, 1.0);
                        let msg = tr_relics_fmt("command.relics.research_unlocked", &[&item_id]);
                        self.feedback_unbroadcast(Text::literal(msg));
                    }
                    "reset" => {
                        let prog = self.ensure_relic_progress(&item_id);
                        for (i, &ab) in list.iter().enumerate() {
                            prog.abilities.insert(
                                ab.to_owned(),
                                AbilityProgress {
                                    researched: i == 0,
                                    level: if i == 0 { 1 } else { 0 },
                                    enabled: true,
                                    mode: 0,
                                },
                            );
                        }
                        self.save_curios_to_disk();
                        self.emit_sound("relics:table_reset", [0.0, 0.0, 0.0], 0.85, 1.0);
                        let msg = tr_relics_fmt("command.relics.research_reset", &[&item_id]);
                        self.feedback_unbroadcast(Text::literal(msg));
                    }
                    _ => {
                        self.feedback_unbroadcast(Text::literal(lang::get("command.relics.usage")));
                    }
                }
                true
            }
            "relic" => {
                let action = parts.get(2).copied().unwrap_or("");
                let list = relic_abilities(&item_id);
                match action {
                    "maximize" => {
                        let rank_cap = max_rank_for_item(&item_id);
                        let prog = self.ensure_relic_progress(&item_id);
                        prog.rank = rank_cap;
                        prog.quality = 5;
                        let cap = max_level_for_item(&item_id, prog.rank);
                        prog.xp = xp_for_level_of_item(&item_id, cap);
                        prog.points = 0;
                        for &ab in list {
                            let max_ab = max_ability_level_for_item(&item_id, ab, prog.rank);
                            prog.abilities.insert(
                                ab.to_owned(),
                                AbilityProgress {
                                    researched: true,
                                    level: max_ab,
                                    enabled: true,
                                    mode: 0,
                                },
                            );
                        }
                        self.save_curios_to_disk();
                        self.emit_sound("relics:finish_research", [0.0, 0.0, 0.0], 0.9, 1.1);
                        let msg = tr_relics_fmt("command.relics.maximized", &[&item_id]);
                        self.feedback_unbroadcast(Text::literal(msg));
                    }
                    "minimize" => {
                        let prog = self.ensure_relic_progress(&item_id);
                        prog.rank = 0;
                        prog.xp = 0;
                        prog.points = 1;
                        prog.quality = 1;
                        prog.abilities.clear();
                        for (i, &ab) in list.iter().enumerate() {
                            prog.abilities.insert(
                                ab.to_owned(),
                                AbilityProgress {
                                    researched: i == 0,
                                    level: if i == 0 { 1 } else { 0 },
                                    enabled: true,
                                    mode: 0,
                                },
                            );
                        }
                        self.save_curios_to_disk();
                        self.emit_sound("relics:table_reset", [0.0, 0.0, 0.0], 0.85, 1.0);
                        let msg = tr_relics_fmt("command.relics.minimized", &[&item_id]);
                        self.feedback_unbroadcast(Text::literal(msg));
                    }
                    "level" | "experience" | "rank" => {
                        let op = parts.get(3).copied().unwrap_or("");
                        let Some(val) = parts.get(4).and_then(|s| s.parse::<u32>().ok()) else {
                            self.feedback_unbroadcast(Text::literal(lang::get(
                                "command.relics.usage",
                            )));
                            return true;
                        };
                        let rank_cap = max_rank_for_item(&item_id);
                        let (lv, max_lv, rank, xp) = {
                            let prog = self.ensure_relic_progress(&item_id);
                            match action {
                                "rank" => {
                                    prog.rank = match op {
                                        "set" => (val as u8).min(rank_cap),
                                        "add" => prog.rank.saturating_add(val as u8).min(rank_cap),
                                        "take" => prog.rank.saturating_sub(val as u8),
                                        _ => prog.rank,
                                    };
                                }
                                "level" => {
                                    let cap = max_level_for_item(&item_id, prog.rank);
                                    let cur = xp_to_level_for_item(&item_id, prog.xp, prog.rank);
                                    let target = match op {
                                        "set" => (val as u16).clamp(1, cap),
                                        "add" => cur.saturating_add(val as u16).min(cap),
                                        "take" => cur.saturating_sub(val as u16).max(1),
                                        _ => cur,
                                    };
                                    if target > cur {
                                        prog.points =
                                            prog.points.saturating_add(u32::from(target - cur));
                                    }
                                    prog.xp = xp_for_level_of_item(&item_id, target);
                                }
                                "experience" => {
                                    let prev = xp_to_level_for_item(&item_id, prog.xp, prog.rank);
                                    prog.xp = match op {
                                        "set" => val,
                                        "add" => prog.xp.saturating_add(val),
                                        "take" => prog.xp.saturating_sub(val),
                                        _ => prog.xp,
                                    };
                                    let next = xp_to_level_for_item(&item_id, prog.xp, prog.rank);
                                    if next > prev {
                                        prog.points =
                                            prog.points.saturating_add(u32::from(next - prev));
                                    }
                                }
                                _ => {}
                            }
                            let ml = max_level_for_item(&item_id, prog.rank);
                            (
                                xp_to_level_for_item(&item_id, prog.xp, prog.rank),
                                ml,
                                prog.rank,
                                prog.xp,
                            )
                        };
                        self.save_curios_to_disk();
                        self.emit_sound("relics:table_upgrade", [0.0, 0.0, 0.0], 0.75, 1.1);
                        let lv_s = lv.to_string();
                        let ml_s = max_lv.to_string();
                        let rk_s = rank.to_string();
                        let xp_s = xp.to_string();
                        let msg = tr_relics_fmt(
                            "command.relics.updated",
                            &[&item_id, &lv_s, &ml_s, &rk_s, &xp_s],
                        );
                        self.feedback_unbroadcast(Text::literal(msg));
                    }
                    _ => {
                        self.feedback_unbroadcast(Text::literal(lang::get("command.relics.usage")));
                    }
                }
                true
            }
            _ => {
                self.feedback_unbroadcast(Text::literal(lang::get("command.relics.usage")));
                true
            }
        }
    }
}
