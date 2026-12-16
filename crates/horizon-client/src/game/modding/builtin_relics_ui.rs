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
        self.field_guide.book_ui = None;
        self.relics.ui.open_item = Some(item_id.to_owned());
        self.relics.ui.research = None;
        self.relics.ui.ability_page = 0;
        self.relics.ui.selected_ability = relic_abilities(item_id).first().map(|s| (*s).to_owned());
    }

    fn relic_ui_layout(&self, batch: &HudBatch) -> Option<([f32; 4], f32)> {
        self.relics.ui.open_item.as_ref()?;
        let s = ((batch.width - 16.0) / 418.0)
            .min((batch.height - 16.0) / 256.0)
            .clamp(0.55, 1.0);
        let w = (418.0 * s).floor();
        let h = (256.0 * s).floor();
        let x = ((batch.width - w) * 0.5).floor();
        let y = ((batch.height - h) * 0.5).floor();
        Some(([x, y, w, h], s))
    }

    fn collect_owned_relics(&self, active_id: &str) -> Vec<String> {
        let mut out = Vec::new();
        let mut push_unique = |id: &str| {
            if is_relic_item(id) && !out.iter().any(|x: &String| x == id) {
                out.push(id.to_owned());
            }
        };
        push_unique(active_id);
        for st in self.curios.slots.iter().flatten() {
            push_unique(&st.item);
        }
        for st in self.inventory.iter().flatten() {
            push_unique(&st.item);
        }
        out.truncate(10);
        out
    }

    pub(crate) fn draw_relic_ui(&mut self, batch: &mut HudBatch) {
        let Some((rect, s)) = self.relic_ui_layout(batch) else {
            return;
        };
        let Some(item_id) = self.relics.ui.open_item.clone() else {
            return;
        };
        self.ensure_relic_progress(&item_id);
        let (cx, cy) = self.cursor;
        let x = rect[0];
        let y = rect[1];
        let mut hover_tip: Option<(String, u32)> = None;

        // Dim overlay + Authentic Relics Cosmic Space Backdrop (`DescriptionTextures.SPACE_BACKGROUND`)
        batch.fill(&self.gui.atlas, 0.0, 0.0, batch.width, batch.height, rgba(0, 0, 0, 145));
        if let Some(bg) = self
            .gui
            .atlas
            .sprites
            .get("relics:gui/description/general/background")
            .copied()
        {
            batch.rect_uv(x, y, rect[2], rect[3], bg, u32::MAX);
        } else {
            batch.fill(&self.gui.atlas, x, y, rect[2], rect[3], rgba(16, 12, 28, 248));
            let gold = rgba(212, 175, 55, 255);
            batch.fill(&self.gui.atlas, x, y, rect[2], 1.5, gold);
            batch.fill(&self.gui.atlas, x, y + rect[3] - 1.5, rect[2], 1.5, gold);
            batch.fill(&self.gui.atlas, x, y, 1.5, rect[3], gold);
            batch.fill(&self.gui.atlas, x + rect[2] - 1.5, y, 1.5, rect[3], gold);
        }

        // Close [X] button (registered via ui::button for controller navigation)
        let close_x = x + rect[2] - 24.0 * s;
        let close_y = y + 10.0 * s;
        let close_sz = 15.0 * s;
        let close_lbl = lang::get("tooltip.relics.close");
        let close_txt = if close_lbl == "tooltip.relics.close" || close_lbl.is_empty() {
            "X".to_owned()
        } else {
            close_lbl
        };
        ui::button(
            batch,
            &self.gui.atlas,
            close_x,
            close_y,
            close_sz,
            close_sz,
            &Text::literal(close_txt),
            true,
            hit(cx, cy, close_x, close_y, close_sz, close_sz),
        );

        let short = relic_short_id(&item_id);
        let parchment_ink = rgba(68, 46, 26, 255);
        let parchment_muted = rgba(108, 76, 44, 255);

        // === CONSTELLATION RESEARCH SCREEN (`AbilityResearchScreen.java`) ===
        if let Some(res) = self.relics.ui.research.clone() {
            let board_x = x + 86.0 * s;
            let board_y = y + 26.0 * s;
            let board_w = 246.0 * s;
            let board_h = 176.0 * s;
            if let Some(rb) = self
                .gui
                .atlas
                .sprites
                .get("relics:gui/description/research/research_background")
                .copied()
            {
                batch.rect_uv(board_x, board_y, board_w, board_h, rb, u32::MAX);
            } else {
                batch.fill(&self.gui.atlas, board_x, board_y, board_w, board_h, rgba(24, 20, 40, 245));
            }

            let header = ability_title(relic_short_id(&res.item_id), &res.ability_id);
            let hw = HudBatch::text_width(&self.gui.atlas, &header);
            batch.text(
                &self.gui.atlas,
                &header,
                board_x + ((board_w - hw) * 0.5).max(8.0),
                y + 12.0 * s,
                rgba(255, 224, 118, 255),
                true,
            );

            // Map constellation coordinates cleanly inside `research_background` (`246x176`)
            let map_star = |p: [f32; 2]| -> [f32; 2] {
                let nx = ((p[0] - 20.0) / 228.0).clamp(0.08, 0.92);
                let ny = ((p[1] - 34.0) / 154.0).clamp(0.12, 0.88);
                [board_x + nx * board_w, board_y + ny * board_h]
            };

            // Constellation links
            for &(ia, ib) in &res.links {
                let (Some(&a_raw), Some(&b_raw)) = (res.stars.get(ia), res.stars.get(ib)) else {
                    continue;
                };
                let a = map_star(a_raw);
                let b = map_star(b_raw);
                let lit = ia < res.next_idx && ib < res.next_idx;
                let col = if lit {
                    rgba(255, 222, 92, 255)
                } else {
                    rgba(128, 140, 176, 155)
                };
                let steps = 18;
                for st_i in 0..=steps {
                    let t = st_i as f32 / steps as f32;
                    let px = a[0] + (b[0] - a[0]) * t;
                    let py = a[1] + (b[1] - a[1]) * t;
                    let sz = if lit { 2.5 * s } else { 1.6 * s };
                    batch.fill(&self.gui.atlas, px - sz * 0.5, py - sz * 0.5, sz, sz, col);
                }
            }

            // Real Star Sprites (`relics:gui/description/research/star`)
            let star_sz = 19.0 * s;
            let star_sp = self
                .gui
                .atlas
                .sprites
                .get("relics:gui/description/research/star")
                .copied();
            for (idx, &raw_pos) in res.stars.iter().enumerate() {
                let pos = map_star(raw_pos);
                let sx = pos[0] - star_sz * 0.5;
                let sy = pos[1] - star_sz * 0.5;
                let done = idx < res.next_idx;
                let active = idx == res.next_idx;
                let hov = hit(cx, cy, sx, sy, star_sz, star_sz);
                let tint = if done {
                    rgba(110, 255, 165, 255)
                } else if active {
                    if hov { rgba(255, 248, 170, 255) } else { rgba(255, 220, 90, 255) }
                } else {
                    rgba(155, 165, 195, 200)
                };
                if let Some(sr) = star_sp {
                    let draw_sz = if active && hov { star_sz * 1.15 } else { star_sz };
                    let off = (draw_sz - star_sz) * 0.5;
                    batch.rect_uv(sx - off, sy - off, draw_sz, draw_sz, sr, tint);
                } else {
                    batch.fill(&self.gui.atlas, sx, sy, star_sz, star_sz, tint);
                }
                let num = format!("{}", idx + 1);
                let nw = HudBatch::text_width(&self.gui.atlas, &num);
                batch.text(
                    &self.gui.atlas,
                    &num,
                    pos[0] - nw * 0.5,
                    pos[1] - 4.0,
                    if active || done { rgba(32, 24, 12, 255) } else { rgba(235, 240, 255, 255) },
                    false,
                );
            }

            // Real Hint Widget (`HintWidget.java`: `hint_background` + `bulb_glowing`)
            let hint_w = 180.0 * s;
            let hint_h = 30.0 * s;
            let hint_x = x + (rect[2] - hint_w) * 0.5;
            let hint_y = y + 206.0 * s;
            if let Some(hb) = self
                .gui
                .atlas
                .sprites
                .get("relics:gui/description/research/hint_background")
                .copied()
            {
                batch.rect_uv(hint_x, hint_y, hint_w, hint_h, hb, u32::MAX);
            }
            if let Some(bulb) = self
                .gui
                .atlas
                .sprites
                .get("relics:gui/description/research/bulb_glowing")
                .copied()
            {
                batch.rect_uv(hint_x + 8.0 * s, hint_y + 4.0 * s, 18.0 * s, 22.0 * s, bulb, u32::MAX);
            }
            let hint = lang::get("tooltip.relics.research.hint");
            let prog_lbl = format!("{}/{} - {}", res.next_idx, res.stars.len(), hint);
            batch.text(
                &self.gui.atlas,
                &prog_lbl.chars().take(34).collect::<String>(),
                hint_x + 30.0 * s,
                hint_y + 11.0 * s,
                rgba(248, 232, 176, 255),
                true,
            );
            return;
        }

        // === OWNED RELIC SWITCHER STRIP (top edge when player owns multiple relics) ===
        let owned = self.collect_owned_relics(&item_id);
        if owned.len() > 1 {
            let sw_x0 = x + 59.0 * s;
            let sw_y = y + 14.0 * s;
            for (oi, oid) in owned.iter().enumerate() {
                let ox = sw_x0 + oi as f32 * 22.0 * s;
                let orect = [ox, sw_y, 20.0 * s, 20.0 * s];
                let sel = oid == &item_id;
                let hov = hit(cx, cy, orect[0], orect[1], orect[2], orect[3]);
                batch.fill(
                    &self.gui.atlas,
                    orect[0],
                    orect[1],
                    orect[2],
                    orect[3],
                    if sel {
                        rgba(218, 178, 66, 230)
                    } else if hov {
                        rgba(110, 96, 148, 210)
                    } else {
                        rgba(36, 30, 56, 200)
                    },
                );
                let ost = ItemStack::new(oid, 1);
                self.draw_item(batch, &ost, ox + 2.0 * s, sw_y + 2.0 * s);
                if hov {
                    let os = relic_short_id(oid);
                    let ons = if oid.starts_with("artifacts:") {
                        "artifacts"
                    } else if oid.starts_with("ramcompat:") {
                        "ramcompat"
                    } else {
                        "relics"
                    };
                    let ok = format!("item.{ons}.{os}");
                    let oname = lang::get(&ok);
                    hover_tip = Some((if oname == ok { os.to_owned() } else { oname }, 0xFFFF_E080));
                }
            }
        }

        // === 1. TOP PARCHMENT SCROLL (`DescriptionScreen.java:133`: x+105, y+45, 201x92) ===
        let top_x = x + 105.0 * s;
        let top_y = y + 45.0 * s;
        let top_w = 201.0 * s;
        let top_h = 92.0 * s;
        if let Some(tb) = self
            .gui
            .atlas
            .sprites
            .get("relics:gui/description/general/top_background")
            .copied()
        {
            batch.rect_uv(top_x, top_y, top_w, top_h, tb, u32::MAX);
        } else {
            batch.fill(&self.gui.atlas, top_x, top_y, top_w, top_h, rgba(226, 206, 170, 250));
        }

        // === 2. BOTTOM PARCHMENT SCROLL (`DescriptionScreen.java:142`: x+59, y+144, 247x86) ===
        let bot_x = x + 59.0 * s;
        let bot_y = y + 144.0 * s;
        let bot_w = 247.0 * s;
        let bot_h = 86.0 * s;
        if let Some(bb) = self
            .gui
            .atlas
            .sprites
            .get("relics:gui/description/general/bottom_background")
            .copied()
        {
            batch.rect_uv(bot_x, bot_y, bot_w, bot_h, bb, u32::MAX);
        } else {
            batch.fill(&self.gui.atlas, bot_x, bot_y, bot_w, bot_h, rgba(222, 200, 162, 250));
        }

        let prog = self
            .relics
            .progress
            .get(&item_id)
            .cloned()
            .unwrap_or_default();
        let max_lv = max_level_for_item(&item_id, prog.rank);
        let lv = xp_to_level_for_item(&item_id, prog.xp, prog.rank);

        // === 3. BIG RELIC CARD (`RelicDescriptionScreen.java:88`: x+59, y+43) ===
        let card_x = x + 59.0 * s;
        let card_y = y + 43.0 * s;
        let card_w = 48.0 * s;
        let card_h = 74.0 * s;
        if let Some(cb) = self
            .gui
            .atlas
            .sprites
            .get("relics:gui/description/general/backgrounds/purple")
            .copied()
        {
            batch.rect_uv(card_x + 3.0 * s, card_y + 3.0 * s, card_w - 6.0 * s, card_h - 14.0 * s, cb, u32::MAX);
        }
        let stack = ItemStack::new(&item_id, 1);
        self.draw_item(batch, &stack, card_x + (card_w - 16.0) * 0.5, card_y + 20.0 * s);
        if let Some(cf) = self
            .gui
            .atlas
            .sprites
            .get("relics:gui/description/general/big_card_frame_active")
            .copied()
        {
            batch.rect_uv(card_x, card_y, card_w, card_h, cf, u32::MAX);
        }
        // 5 Real Quality Stars (`big_star_active` / `big_star_inactive`)
        let star_on = self
            .gui
            .atlas
            .sprites
            .get("relics:gui/description/general/big_star_active")
            .copied();
        let star_off = self
            .gui
            .atlas
            .sprites
            .get("relics:gui/description/general/big_star_inactive")
            .copied();
        let st_sz = 7.0 * s;
        let st_y = card_y + card_h - 12.0 * s;
        let st_x0 = card_x + (card_w - 5.0 * (st_sz + 1.0 * s)) * 0.5;
        for i in 0..5u8 {
            let sx = st_x0 + i as f32 * (st_sz + 1.0 * s);
            if let Some(sr) = if i < prog.quality { star_on } else { star_off } {
                batch.rect_uv(sx, st_y, st_sz, st_sz, sr, u32::MAX);
            } else {
                batch.fill(
                    &self.gui.atlas,
                    sx,
                    st_y,
                    st_sz,
                    st_sz,
                    if i < prog.quality { rgba(246, 206, 62, 255) } else { rgba(92, 82, 74, 180) },
                );
            }
        }

        // === 4. RELIC EXPERIENCE BAR (`DescriptionScreen.java:96`: x+142, y+133, 141x26) ===
        let exp_x = x + 142.0 * s;
        let exp_y = y + 131.0 * s;
        let exp_w = 141.0 * s;
        let exp_h = 22.0 * s;
        if let Some(eb) = self
            .gui
            .atlas
            .sprites
            .get("relics:gui/description/relic/relic_experience_background")
            .copied()
        {
            batch.rect_uv(exp_x, exp_y, exp_w, exp_h, eb, u32::MAX);
        }
        let cur_floor = xp_for_level_of_item(&item_id, lv);
        let next_cap = xp_for_level_of_item(&item_id, (lv + 1).min(max_lv)).max(cur_floor + 1);
        let exp_frac = if lv >= max_lv {
            1.0
        } else {
            ((prog.xp.saturating_sub(cur_floor)) as f32 / (next_cap - cur_floor) as f32).clamp(0.0, 1.0)
        };
        if exp_frac > 0.0
            && let Some(ef) = self
                .gui
                .atlas
                .sprites
                .get("relics:gui/description/relic/relic_experience_filler")
                .copied()
        {
            let du = ef.u1 - ef.u0;
            let cropped = horizon_client::hud::Rect {
                u0: ef.u0,
                v0: ef.v0,
                u1: ef.u0 + du * exp_frac,
                v1: ef.v1,
                w: (ef.w as f32 * exp_frac).max(1.0) as u32,
                h: ef.h,
            };
            batch.rect_uv(exp_x + 8.0 * s, exp_y + 6.0 * s, 125.0 * s * exp_frac, 9.0 * s, cropped, u32::MAX);
        }
        let lv_badge = format!("Lv.{lv}/{max_lv} ({} XP)", prog.xp);
        let lbw = HudBatch::text_width(&self.gui.atlas, &lv_badge);
        batch.text(
            &self.gui.atlas,
            &lv_badge,
            exp_x + (exp_w - lbw) * 0.5,
            exp_y + 6.5 * s,
            rgba(255, 248, 210, 255),
            true,
        );

        // === 5. TOP SCROLL CONTENT: RELIC NAME + SELECTED ABILITY DETAILS + TOGGLE ===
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
        let sel_ab = self.relics.ui.selected_ability.clone();
        let header_line = if let Some(ref ab) = sel_ab {
            let ab_name = ability_title(short, ab);
            let ab_lv = prog.abilities.get(ab).map_or(0, |a| a.level);
            let max_ab = max_ability_level_for_item(&item_id, ab, prog.rank);
            format!("{title_str} · {ab_name} ({ab_lv}/{max_ab})")
        } else {
            title_str.to_owned()
        };
        batch.text(
            &self.gui.atlas,
            &header_line.chars().take(31).collect::<String>(),
            top_x + 10.0 * s,
            top_y + 12.0 * s,
            parchment_ink,
            false,
        );
        if let Some(dl) = self
            .gui
            .atlas
            .sprites
            .get("relics:gui/description/general/top_background_delimiter")
            .copied()
        {
            batch.rect_uv(top_x + 6.0 * s, top_y + 23.0 * s, 143.0 * s, 4.0 * s, dl, u32::MAX);
        }

        // Toggle ON/OFF or Phase Mode button for selected researched ability
        if let Some(ref ab) = sel_ab
            && let Some(st) = prog.abilities.get(ab)
            && st.researched
        {
            let tx = top_x + top_w - 56.0 * s;
            let ty = top_y + 8.0 * s;
            let tw = 44.0 * s;
            let th = 14.0 * s;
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
                ty,
                tw,
                th,
                &Text::literal(toggle_lbl),
                true,
                hit(cx, cy, tx, ty, tw, th),
            );
        }

        let sel_mode = sel_ab
            .as_deref()
            .and_then(|ab| prog.abilities.get(ab))
            .map_or(0, |a| a.mode);
        let desc = ability_or_relic_description(&item_id, short, sel_ab.as_deref(), sel_mode, &prog);
        let max_chars = ((172.0 * s) / 5.4).floor().max(22.0) as usize;
        for (li, line) in wrap_lines(&desc, max_chars, 5).iter().enumerate() {
            batch.text(
                &self.gui.atlas,
                line,
                top_x + 10.0 * s,
                top_y + 30.0 * s + li as f32 * 10.5 * s,
                parchment_muted,
                false,
            );
        }

        // === 6. REAL ACTION SPRITE BUTTONS (`RelicDescriptionScreen.java:100-101` + `AbilityDescriptionScreen.java:186`) ===
        let act_x = x + 289.0 * s;
        let act_sz = 14.0 * s;
        let sel_ab_can_up = sel_ab.as_deref().is_some_and(|ab| {
            let max_ab = max_ability_level_for_item(&item_id, ab, prog.rank);
            prog.points > 0
                && prog
                    .abilities
                    .get(ab)
                    .is_some_and(|a| a.researched && a.level < max_ab)
        });
        let can_rank = prog.rank < max_rank_for_item(&item_id) && prog.rank_points > 0;
        let can_reroll = prog.points > 0;
        let action_defs = [
            (
                y + 52.0 * s,
                sel_ab_can_up,
                "relics:gui/description/ability/upgrade_button_active",
                "relics:gui/description/ability/upgrade_button_inactive",
                lang::get("tooltip.relics.upgrade"),
            ),
            (
                y + 70.0 * s,
                can_rank,
                "relics:gui/description/relic/rankup_button_active",
                "relics:gui/description/relic/rankup_button_inactive",
                lang::get("tooltip.relics.rank_up"),
            ),
            (
                y + 88.0 * s,
                can_reroll,
                "relics:gui/description/ability/reroll_button_active",
                "relics:gui/description/ability/reroll_button_inactive",
                lang::get("tooltip.relics.reroll"),
            ),
            (
                y + 106.0 * s,
                true,
                "relics:gui/description/relic/dismantle_button_active",
                "relics:gui/description/relic/dismantle_button_inactive",
                lang::get("tooltip.relics.shatter"),
            ),
        ];
        for (ay, enabled, sp_on, sp_off, tip_lbl) in action_defs {
            let hov = hit(cx, cy, act_x, ay, act_sz, act_sz);
            if hov
                && let Some(ol) = self
                    .gui
                    .atlas
                    .sprites
                    .get("relics:gui/description/ability/action_button_outline")
                    .copied()
            {
                batch.rect_uv(act_x - 1.0 * s, ay - 1.0 * s, act_sz + 2.0 * s, act_sz + 2.0 * s, ol, u32::MAX);
            }
            let sp = if enabled { sp_on } else { sp_off };
            if let Some(r) = self.gui.atlas.sprites.get(sp).copied() {
                batch.rect_uv(act_x, ay, act_sz, act_sz, r, u32::MAX);
            } else {
                batch.fill(&self.gui.atlas, act_x, ay, act_sz, act_sz, if enabled { rgba(180, 148, 68, 255) } else { rgba(92, 86, 98, 210) });
            }
            if hov {
                hover_tip = Some((tip_lbl, 0xFFFF_E288));
            }
        }

        // === 7. RIGHT SIDEBAR STAT PLATES (`DescriptionScreen.java:65-68`: x+313, y+77/102/127/152) ===
        let plates = [
            (y + 77.0 * s, "relics:gui/description/general/icons/progress", format!("{lv}/{max_lv}"), "Level"),
            (y + 102.0 * s, "relics:gui/description/general/icons/rank", format!("R{}", prog.rank), "Rank"),
            (y + 127.0 * s, "relics:gui/description/general/icons/rank_point", format!("{}", prog.rank_points), "Rank Points"),
            (y + 152.0 * s, "relics:gui/description/general/icons/player_experience", format!("{}", prog.points), "Ability Points"),
        ];
        let pl_x = x + 313.0 * s;
        let pl_w = 55.0 * s;
        let pl_h = 20.0 * s;
        for (py, ic_sp, val_txt, tip_name) in plates {
            if let Some(pb) = self
                .gui
                .atlas
                .sprites
                .get("relics:gui/description/general/plate_background")
                .copied()
            {
                batch.rect_uv(pl_x, py, pl_w, pl_h, pb, u32::MAX);
            } else {
                batch.fill(&self.gui.atlas, pl_x, py, pl_w, pl_h, rgba(44, 36, 62, 230));
            }
            if let Some(ir) = self.gui.atlas.sprites.get(ic_sp).copied() {
                batch.rect_uv(pl_x + 3.0 * s, py + 2.0 * s, 16.0 * s, 16.0 * s, ir, u32::MAX);
            }
            batch.text(&self.gui.atlas, &val_txt, pl_x + 21.0 * s, py + 6.0 * s, rgba(255, 240, 192, 255), true);
            if hit(cx, cy, pl_x, py, pl_w, pl_h) {
                hover_tip = Some((format!("{tip_name}: {val_txt}"), 0xFFD8_E8FF));
            }
        }

        // === 8. BOTTOM SCROLL ABILITY CARDS (`AbilityDescriptionScreen.java:167-184`: 4 cards of 38x51) ===
        let abilities = relic_abilities(&item_id);
        let page_count = abilities.len().div_ceil(ABILITIES_PER_PAGE).max(1);
        let page = self.relics.ui.ability_page.min(page_count - 1);
        self.relics.ui.ability_page = page;
        let start = page * ABILITIES_PER_PAGE;
        let end = (start + ABILITIES_PER_PAGE).min(abilities.len());
        let slice = &abilities[start..end];
        let count = slice.len();
        if count > 0 {
            let cw = 38.0 * s;
            let ch = 51.0 * s;
            let container_w = 209.0 * s;
            let spacing = (38.0 + 8.0 + 3.0 * (ABILITIES_PER_PAGE.saturating_sub(count)) as f32) * s;
            let total_w = cw * count as f32 + (spacing - cw) * (count.saturating_sub(1)) as f32;
            let mut card_x0 = x + 77.0 * s + (container_w - total_w) * 0.5;
            let card_y0 = y + 160.0 * s;

            for &ab in slice {
                let st = prog.abilities.get(ab).cloned().unwrap_or_default();
                let max_ab_lv = max_ability_level_for_item(&item_id, ab, prog.rank);
                let selected = self.relics.ui.selected_ability.as_deref() == Some(ab);
                let hov = hit(cx, cy, card_x0, card_y0, cw, ch);

                if !st.researched {
                    if let Some(lb) = self
                        .gui
                        .atlas
                        .sprites
                        .get("relics:gui/description/ability/small_card_research_background")
                        .copied()
                    {
                        batch.rect_uv(card_x0, card_y0, cw, ch, lb, u32::MAX);
                    }
                    if let Some(ic) = self
                        .gui
                        .atlas
                        .sprites
                        .get("relics:gui/description/ability/icons/research")
                        .copied()
                    {
                        batch.rect_uv(card_x0 + 11.0 * s, card_y0 + 15.0 * s, 16.0 * s, 16.0 * s, ic, u32::MAX);
                    }
                    if let Some(fr) = self
                        .gui
                        .atlas
                        .sprites
                        .get("relics:gui/description/ability/small_card_frame_inactive")
                        .copied()
                    {
                        batch.rect_uv(card_x0, card_y0, cw, ch, fr, u32::MAX);
                    }
                } else {
                    if let Some(fl) = self
                        .gui
                        .atlas
                        .sprites
                        .get("relics:gui/description/ability/small_card_filler")
                        .copied()
                    {
                        batch.rect_uv(card_x0, card_y0, cw, ch, fl, u32::MAX);
                    }
                    if let Some(sp) = ability_sprite_key(&self.gui.atlas, short, ab, st.enabled, st.mode) {
                        batch.sprite_scaled(
                            &self.gui.atlas,
                            &sp,
                            card_x0 + 7.0 * s,
                            card_y0 + 10.0 * s,
                            24.0 * s,
                            24.0 * s,
                            u32::MAX,
                        );
                    }
                    let fr_key = if st.enabled {
                        "relics:gui/description/ability/small_card_frame_active"
                    } else {
                        "relics:gui/description/ability/small_card_frame_inactive"
                    };
                    if let Some(fr) = self.gui.atlas.sprites.get(fr_key).copied() {
                        batch.rect_uv(card_x0, card_y0, cw, ch, fr, u32::MAX);
                    }
                    let lv_t = format!("{}", st.level);
                    let lw = HudBatch::text_width(&self.gui.atlas, &lv_t);
                    batch.text(
                        &self.gui.atlas,
                        &lv_t,
                        card_x0 + (cw - lw) * 0.5,
                        card_y0 + ch - 11.0 * s,
                        rgba(255, 240, 178, 255),
                        true,
                    );
                }

                if (selected || hov)
                    && let Some(sel_fr) = self
                        .gui
                        .atlas
                        .sprites
                        .get("relics:gui/description/ability/small_card_frame_selection")
                        .copied()
                {
                    batch.rect_uv(card_x0 - 1.0 * s, card_y0 - 1.0 * s, cw + 2.0 * s, ch + 2.0 * s, sel_fr, u32::MAX);
                }

                if hov {
                    let ab_t = ability_title(short, ab);
                    let tip = if !st.researched {
                        format!("{ab_t} — {}", lang::get("tooltip.relics.research"))
                    } else {
                        format!("{ab_t} ({}/{})", st.level, max_ab_lv)
                    };
                    hover_tip = Some((tip, 0xFFFF_E48C));
                }

                card_x0 += spacing;
            }
        }

        // Pager arrows if > 4 abilities (`AbilityPageScrollbarWidget`: x+282, y+164/198)
        if page_count > 1 {
            let px = x + 282.0 * s;
            let up_y = y + 164.0 * s;
            let dn_y = y + 196.0 * s;
            let arr_sz = 14.0 * s;
            if page > 0 {
                if let Some(ar) = self
                    .gui
                    .atlas
                    .sprites
                    .get("relics:gui/description/ability/page_arrow_up")
                    .copied()
                {
                    batch.rect_uv(px, up_y, arr_sz, arr_sz, ar, u32::MAX);
                }
            }
            let pg_t = format!("{}/{}", page + 1, page_count);
            batch.text(&self.gui.atlas, &pg_t, px, y + 181.0 * s, parchment_ink, false);
            if page + 1 < page_count {
                if let Some(ar) = self
                    .gui
                    .atlas
                    .sprites
                    .get("relics:gui/description/ability/page_arrow_down")
                    .copied()
                {
                    batch.rect_uv(px, dn_y, arr_sz, arr_sz, ar, u32::MAX);
                }
            }
        }

        if let Some((tip, col)) = hover_tip {
            self.draw_tooltip_lines(batch, &[(Text::literal(tip), col)], cx, cy);
        }
    }

    pub(crate) fn try_click_relic_ui(&mut self, batch: &HudBatch) -> bool {
        let Some((rect, s)) = self.relic_ui_layout(batch) else {
            return false;
        };
        let Some(item_id) = self.relics.ui.open_item.clone() else {
            return false;
        };
        let (cx, cy) = self.cursor;
        let x = rect[0];
        let y = rect[1];
        if !hit(cx, cy, x, y, rect[2], rect[3]) {
            self.relics.ui.open_item = None;
            self.relics.ui.research = None;
            self.emit_sound("minecraft:ui.button.click", [0.0, 0.0, 0.0], 0.45, 0.95);
            return true;
        }

        // Close [X]
        let close_x = x + rect[2] - 24.0 * s;
        let close_y = y + 10.0 * s;
        let close_sz = 15.0 * s;
        if hit(cx, cy, close_x, close_y, close_sz, close_sz) {
            if self.relics.ui.research.is_some() {
                self.relics.ui.research = None;
            } else {
                self.relics.ui.open_item = None;
            }
            self.emit_sound("minecraft:ui.button.click", [0.0, 0.0, 0.0], 0.5, 1.0);
            return true;
        }

        // Star Constellation mini-game click (`AbilityResearchScreen`)
        if let Some(mut res) = self.relics.ui.research.take() {
            let board_x = x + 86.0 * s;
            let board_y = y + 26.0 * s;
            let board_w = 246.0 * s;
            let board_h = 176.0 * s;
            let star_sz = 22.0 * s;
            if let Some(raw_pos) = res.stars.get(res.next_idx).copied() {
                let nx = ((raw_pos[0] - 20.0) / 228.0).clamp(0.08, 0.92);
                let ny = ((raw_pos[1] - 34.0) / 154.0).clamp(0.12, 0.88);
                let px = board_x + nx * board_w;
                let py = board_y + ny * board_h;
                if hit(cx, cy, px - star_sz * 0.5, py - star_sz * 0.5, star_sz, star_sz) {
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

        // Owned Relic Switcher clicks
        let owned = self.collect_owned_relics(&item_id);
        if owned.len() > 1 {
            let sw_x0 = x + 59.0 * s;
            let sw_y = y + 14.0 * s;
            for (oi, oid) in owned.iter().enumerate() {
                let ox = sw_x0 + oi as f32 * 22.0 * s;
                if hit(cx, cy, ox, sw_y, 20.0 * s, 20.0 * s) {
                    self.open_relic_ui(oid);
                    self.emit_sound("minecraft:ui.button.click", [0.0, 0.0, 0.0], 0.5, 1.1);
                    return true;
                }
            }
        }

        // Toggle / Mode button on top scroll for selected researched ability
        let top_x = x + 105.0 * s;
        let top_y = y + 45.0 * s;
        let top_w = 201.0 * s;
        if let Some(ab) = self.relics.ui.selected_ability.clone() {
            let tx = top_x + top_w - 56.0 * s;
            let ty = top_y + 8.0 * s;
            if hit(cx, cy, tx, ty, 44.0 * s, 14.0 * s) {
                let researched = self
                    .relics
                    .progress
                    .get(&item_id)
                    .and_then(|p| p.abilities.get(&ab))
                    .is_some_and(|a| a.researched);
                if researched {
                    let is_mode = is_mode_ability(&item_id, &ab);
                    {
                        let prog = self.ensure_relic_progress(&item_id);
                        if let Some(a) = prog.abilities.get_mut(&ab) {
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
            }
        }

        // 4 Action Sprite Buttons (x+289, y+52/70/88/106)
        let act_x = x + 289.0 * s;
        let act_sz = 14.0 * s;
        // 1) Upgrade selected ability
        if hit(cx, cy, act_x, y + 52.0 * s, act_sz, act_sz) {
            if let Some(ab) = self.relics.ui.selected_ability.clone() {
                let upgraded = {
                    let prog = self.ensure_relic_progress(&item_id);
                    let max_ab_lv = max_ability_level_for_item(&item_id, &ab, prog.rank);
                    let can_up = prog.points > 0
                        && prog
                            .abilities
                            .get(&ab)
                            .is_some_and(|a| a.researched && a.level < max_ab_lv);
                    if can_up {
                        prog.points -= 1;
                        if let Some(a) = prog.abilities.get_mut(&ab) {
                            a.level += 1;
                        }
                        true
                    } else {
                        false
                    }
                };
                if upgraded {
                    self.save_curios_to_disk();
                    self.emit_sound("relics:table_upgrade", [0.0, 0.0, 0.0], 0.85, 1.2);
                }
            }
            return true;
        }
        // 2) Rank Up
        if hit(cx, cy, act_x, y + 70.0 * s, act_sz, act_sz) {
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
        // 3) Reroll Quality
        if hit(cx, cy, act_x, y + 88.0 * s, act_sz, act_sz) {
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
        // 4) Dismantle / Shatter
        if hit(cx, cy, act_x, y + 106.0 * s, act_sz, act_sz) {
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

        // Pager arrows
        let abilities = relic_abilities(&item_id);
        let page_count = abilities.len().div_ceil(ABILITIES_PER_PAGE).max(1);
        let page = self.relics.ui.ability_page.min(page_count - 1);
        if page_count > 1 {
            let px = x + 282.0 * s;
            if page > 0 && hit(cx, cy, px, y + 164.0 * s, 14.0 * s, 14.0 * s) {
                self.relics.ui.ability_page = page - 1;
                self.emit_sound("minecraft:ui.button.click", [0.0, 0.0, 0.0], 0.5, 1.0);
                return true;
            }
            if page + 1 < page_count && hit(cx, cy, px, y + 196.0 * s, 14.0 * s, 14.0 * s) {
                self.relics.ui.ability_page = page + 1;
                self.emit_sound("minecraft:ui.button.click", [0.0, 0.0, 0.0], 0.5, 1.0);
                return true;
            }
        }

        // Bottom Scroll Ability Card clicks (`38x51` cards)
        let start = page * ABILITIES_PER_PAGE;
        let end = (start + ABILITIES_PER_PAGE).min(abilities.len());
        let slice = &abilities[start..end];
        let count = slice.len();
        if count > 0 {
            let cw = 38.0 * s;
            let ch = 51.0 * s;
            let container_w = 209.0 * s;
            let spacing = (38.0 + 8.0 + 3.0 * (ABILITIES_PER_PAGE.saturating_sub(count)) as f32) * s;
            let total_w = cw * count as f32 + (spacing - cw) * (count.saturating_sub(1)) as f32;
            let mut card_x0 = x + 77.0 * s + (container_w - total_w) * 0.5;
            let card_y0 = y + 160.0 * s;

            for &ab in slice {
                if hit(cx, cy, card_x0, card_y0, cw, ch) {
                    self.relics.ui.selected_ability = Some(ab.to_owned());
                    let researched = self
                        .relics
                        .progress
                        .get(&item_id)
                        .and_then(|p| p.abilities.get(ab))
                        .is_some_and(|a| a.researched);
                    if !researched {
                        let (stars, links) = build_constellation_for(&item_id, ab);
                        self.relics.ui.research = Some(StarResearchState {
                            item_id: item_id.clone(),
                            ability_id: ab.to_owned(),
                            stars,
                            links,
                            next_idx: 0,
                        });
                        self.emit_sound("relics:connect_stars", [0.0, 0.0, 0.0], 0.65, 1.0);
                    } else {
                        self.emit_sound("minecraft:ui.button.click", [0.0, 0.0, 0.0], 0.45, 1.05);
                    }
                    return true;
                }
                card_x0 += spacing;
            }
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
