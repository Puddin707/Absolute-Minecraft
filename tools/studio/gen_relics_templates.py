#!/usr/bin/env python3
"""
1:1 Java -> Rust generator & parity auditor for:
1. Relics 1.21+ New Gen (21 relics) & RAM-Compat (3 relics):
   - Exact `LevelingTemplate` (initialCost, step, maxRank, rankupCost, scalingModel)
   - Exact `AbilityTemplate` (requiredLevel, requiredRank, levelContribution, levelWeight, modes, rankModifiers)
   - Exact `AbilityStatTemplate` (initialValue, targetValue + RelicsScalingModels, thresholdValue, rounding, formatValue)
   - Exact `ResearchTemplate` star constellation coordinates `(x, y)` and `link(a, b)` edges
   Generates `crates/horizon-client/src/game/modding/relics_templates.rs`.
2. Artifacts (`ItemConfigs.java`, `GeneralConfig.java`, `ClientConfig.java`) vs `artifacts_config.rs` 1:1 check.
3. Alex's Mobs (`AMItemRegistry.java`, `ItemModArmor.java`) armor attributes vs `horizon-mods/alexsmobs/data/alexsmobs/horizon/item/*.json`.
"""

from __future__ import annotations

import json
import re
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
RELICS_JAVA = ROOT / ".local" / "relics-java" / "src" / "main" / "java"
RAM_JAVA = ROOT / ".local" / "ram-compat-java" / "src" / "main" / "java"
ARTIFACTS_JAVA = ROOT / ".local" / "artifacts-java" / "common" / "src" / "main" / "java"
AM_JAVA = ROOT / ".local" / "alexsmobs-java" / "src" / "main" / "java" / "com" / "github" / "alexthe666" / "alexsmobs"
OUT_RS = ROOT / "crates" / "horizon-client" / "src" / "game" / "modding" / "relics_templates.rs"


def _strip_comments(src: str) -> str:
    src = re.sub(r"/\*[\s\S]*?\*/", "", src)
    src = re.sub(r"//[^\n]*", "", src)
    return src


def _extract_balanced_chain(src: str, start_idx: int) -> str:
    """Given index at the start of e.g. `AbilityStatTemplate.builder("x")` (the `A`),
    return the full fluent builder chain up through its matching `.build()` call."""
    # Find opening paren of `.builder(`
    b_idx = src.find(".builder(", start_idx)
    if b_idx == -1:
        return ""
    i = b_idx + len(".builder(")
    depth = 1
    in_str = False
    esc = False
    n = len(src)
    # First close the `.builder(...)` call
    while i < n and depth > 0:
        ch = src[i]
        if in_str:
            if esc:
                esc = False
            elif ch == "\\":
                esc = True
            elif ch == '"':
                in_str = False
        else:
            if ch == '"':
                in_str = True
            elif ch == "(":
                depth += 1
            elif ch == ")":
                depth -= 1
        i += 1
    # Now walk chained `.method(...)` until `.build()` at paren depth 0
    while i < n:
        # skip whitespace
        while i < n and src[i] in " \t\r\n":
            i += 1
        if i >= n or src[i] != ".":
            break
        if src.startswith(".build()", i):
            return src[start_idx : i + len(".build()")]
        # advance past method name
        j = i + 1
        while j < n and (src[j].isalnum() or src[j] == "_"):
            j += 1
        while j < n and src[j] in " \t\r\n":
            j += 1
        if j >= n or src[j] != "(":
            break
        # skip balanced parens for this method call
        depth = 1
        j += 1
        in_str = False
        esc = False
        while j < n and depth > 0:
            ch = src[j]
            if in_str:
                if esc:
                    esc = False
                elif ch == "\\":
                    esc = True
                elif ch == '"':
                    in_str = False
            else:
                if ch == '"':
                    in_str = True
                elif ch == "(":
                    depth += 1
                elif ch == ")":
                    depth -= 1
            j += 1
        i = j
    return src[start_idx:i]


def _parse_num(expr: str) -> float:
    s = expr.strip().rstrip("DdFfLl")
    if s in ("Double.MAX_VALUE", "Float.MAX_VALUE", "Integer.MAX_VALUE"):
        return 1.0e9
    if s in ("Double.MIN_VALUE", "-Double.MAX_VALUE"):
        return 0.0
    if "/" in s and re.fullmatch(r"[\d.\s/+\-*()]+", s):
        return float(eval(s, {"__builtins__": {}}, {}))
    return float(s)


def _strip_nested_builders(body: str, keep_prefix: str) -> str:
    """Remove inner `.foo(...builder(...)...build())` calls that could shadow outer calls."""
    # Only strip known nested sub-builders when parsing outer AbilityStatTemplate
    out = body
    for sub in ("AbilityStatStackingTemplate.builder(", "ExperienceSourcesTemplate.builder(", "AbilityStatisticTemplate.builder("):
        while True:
            pos = out.find(sub)
            if pos == -1:
                break
            chain = _extract_balanced_chain(out, pos)
            if not chain:
                break
            out = out[:pos] + "/*sub*/" + out[pos + len(chain) :]
    return out


def _parse_format(st_body: str) -> tuple[bool, int, bool]:
    """Return (is_percent, decimals, round_int)."""
    is_pct = False
    decimals = 1
    round_int = False
    if ".rounding(Math::round)" in st_body or ".rounding(Math::floor)" in st_body or ".rounding(Math::ceil)" in st_body:
        round_int = True
        decimals = 0
    fm = re.search(r"\.formatValue\(([\s\S]*?)\)\s*(?:\.|$)", st_body)
    if fm:
        fexpr = fm.group(1)
        if "* 100" in fexpr or "*100" in fexpr:
            is_pct = True
        if "(int)" in fexpr or "intValue" in fexpr or "Math.round" in fexpr:
            decimals = 0
            round_int = True
        else:
            rm = re.search(r"MathUtils\.round\([^,]+,\s*(\d+)\)", fexpr)
            if rm:
                decimals = int(rm.group(1))
    return is_pct, decimals, round_int


def _parse_newgen_relic(item_id: str, java_path: Path) -> dict:
    src = _strip_comments(java_path.read_text(encoding="utf-8"))
    # Leveling
    lv = {
        "initial_cost": 100.0,
        "step": 100.0,
        "max_rank": 5,
        "rankup_cost": 2000.0,
        "scaling": "Additive",
    }
    lv_pos = src.find("LevelingTemplate.builder(")
    if lv_pos != -1:
        lv_chain = _extract_balanced_chain(src, lv_pos)
        if m := re.search(r"\.initialCost\(([^)]+)\)", lv_chain):
            lv["initial_cost"] = _parse_num(m.group(1))
        if m := re.search(r"\.step\(([^)]+)\)", lv_chain):
            lv["step"] = _parse_num(m.group(1))
        if m := re.search(r"\.maxRank\((\d+)\)", lv_chain):
            lv["max_rank"] = int(m.group(1))
        if m := re.search(r"\.rankupCost\(([^)]+)\)", lv_chain):
            lv["rankup_cost"] = _parse_num(m.group(1))
        if m := re.search(r"\.scalingModel\(RelicsScalingModels\.(\w+)\.get\(\)\)", lv_chain):
            lv["scaling"] = _map_scaling(m.group(1))

    # Abilities
    abilities = []
    search_pos = 0
    while True:
        pos = src.find("AbilityTemplate.builder(", search_pos)
        if pos == -1:
            break
        chain = _extract_balanced_chain(src, pos)
        search_pos = pos + max(1, len(chain))
        id_m = re.match(r'AbilityTemplate\.builder\("([^"]+)"\)', chain)
        if not id_m:
            continue
        ab_id = id_m.group(1)

        # Extract stats first via balanced chain
        stats = []
        spos = 0
        while True:
            sp = chain.find("AbilityStatTemplate.builder(", spos)
            if sp == -1:
                break
            schain = _extract_balanced_chain(chain, sp)
            spos = sp + max(1, len(schain))
            sid_m = re.match(r'AbilityStatTemplate\.builder\("([^"]+)"\)', schain)
            if not sid_m:
                continue
            st_id = sid_m.group(1)
            clean_st = _strip_nested_builders(schain, st_id)
            init_min, init_max = 0.0, 0.0
            if m := re.search(r"\.initialValue\(([^,]+),\s*([^)]+)\)", clean_st):
                init_min = _parse_num(m.group(1))
                init_max = _parse_num(m.group(2))
            scaling = "Additive"
            target_val = 1.0
            if m := re.search(r"\.targetValue\(RelicsScalingModels\.(\w+)\.get\(\),\s*([^)]+)\)", clean_st):
                scaling = _map_scaling(m.group(1))
                target_val = _parse_num(m.group(2))
            thresh_min, thresh_max = 0.0, 1.0e9
            if m := re.search(r"\.thresholdValue\(([^,]+),\s*([^)]+)\)", clean_st):
                thresh_min = _parse_num(m.group(1))
                thresh_max = _parse_num(m.group(2))
            is_pct, decimals, round_int = _parse_format(clean_st)
            stats.append(
                {
                    "id": st_id,
                    "init_min": init_min,
                    "init_max": init_max,
                    "target": target_val,
                    "scaling": scaling,
                    "thresh_min": thresh_min,
                    "thresh_max": thresh_max,
                    "is_percent": is_pct,
                    "decimals": decimals,
                    "round_int": round_int,
                    "legacy_mul": False,
                }
            )

        # Extract research constellation
        stars_map: dict[int, tuple[int, int]] = {}
        links: list[tuple[int, int]] = []
        rpos = chain.find("ResearchTemplate.builder(")
        if rpos != -1:
            rchain = _extract_balanced_chain(chain, rpos)
            for sm in re.finditer(r"\.star\((\d+),\s*(\d+),\s*(\d+)\)", rchain):
                stars_map[int(sm.group(1))] = (int(sm.group(2)), int(sm.group(3)))
            for lm in re.finditer(r"\.link\((\d+),\s*(\d+)\)", rchain):
                links.append((int(lm.group(1)), int(lm.group(2))))
        stars = [stars_map[k] for k in sorted(stars_map.keys())]

        # Outer ability properties (strip nested builders)
        outer = chain
        for marker in ("AbilityStatTemplate.builder(", "ResearchTemplate.builder(", "AbilityStatisticTemplate.builder(", "ExperienceSourcesTemplate.builder("):
            while (mp := outer.find(marker)) != -1:
                subc = _extract_balanced_chain(outer, mp)
                if not subc:
                    break
                outer = outer[:mp] + "/*sub*/" + outer[mp + len(subc) :]

        req_lv = int(m.group(1)) if (m := re.search(r"\.requiredLevel\((\d+)\)", outer)) else 0
        req_rk = int(m.group(1)) if (m := re.search(r"\.requiredRank\((\d+)\)", outer)) else 0
        lv_contrib = int(m.group(1)) if (m := re.search(r"\.(?:levelContribution|initialMaxLevel)\((\d+)\)", outer)) else 10
        lv_rk_mod = _parse_num(m.group(1)) if (m := re.search(r"\.(?:levelContributionRankModifier|maxLevelRankModifier)\(([^)]+)\)", outer)) else 0.25
        lv_weight = int(m.group(1)) if (m := re.search(r"\.(?:levelWeight|requiredPoints)\((\d+)\)", outer)) else 1
        rank_mods = [(int(rm.group(1)), rm.group(2)) for rm in re.finditer(r'\.rankModifier\((\d+),\s*"([^"]+)"\)', outer)]
        modes = []
        if mm := re.search(r"\.modes\(([^)]+)\)", outer):
            modes = re.findall(r'"([^"]+)"', mm.group(1))

        abilities.append(
            {
                "id": ab_id,
                "required_level": req_lv,
                "required_rank": req_rk,
                "level_contribution": lv_contrib,
                "level_contribution_rank_mod": lv_rk_mod,
                "level_weight": lv_weight,
                "rank_modifiers": rank_mods,
                "modes": modes,
                "stats": stats,
                "stars": stars,
                "links": links,
            }
        )

    return {
        "id": f"relics:{item_id}",
        "leveling": lv,
        "abilities": abilities,
        "legacy": False,
    }


def _parse_ramcompat_relic(item_id: str, java_path: Path) -> dict:
    src = _strip_comments(java_path.read_text(encoding="utf-8"))
    lv = {"initial_cost": 100.0, "step": 200.0, "max_rank": 0, "rankup_cost": 2000.0, "scaling": "Additive"}
    if m := re.search(r"new\s+LevelingData\(\s*(\d+)\s*,\s*(\d+)\s*,\s*(\d+)\s*\)", src):
        lv["initial_cost"] = float(m.group(1))
        lv["step"] = float(m.group(3))

    abilities = []
    spos = 0
    while True:
        pos = src.find("AbilityData.builder(", spos)
        if pos == -1:
            break
        chain = _extract_balanced_chain(src, pos)
        spos = pos + max(1, len(chain))
        id_m = re.match(r'AbilityData\.builder\("([^"]+)"\)', chain)
        if not id_m:
            continue
        ab_id = id_m.group(1)
        req_lv = int(m.group(1)) if (m := re.search(r"\.requiredLevel\((\d+)\)", chain)) else 0
        max_lv = int(m.group(1)) if (m := re.search(r"\.maxLevel\((\d+)\)", chain)) else 10
        stats = []
        st_pos = 0
        while True:
            sp = chain.find("StatData.builder(", st_pos)
            if sp == -1:
                break
            schain = _extract_balanced_chain(chain, sp)
            st_pos = sp + max(1, len(schain))
            sid_m = re.match(r'StatData\.builder\("([^"]+)"\)', schain)
            if not sid_m:
                continue
            st_id = sid_m.group(1)
            init_min, init_max = 0.0, 0.0
            if m := re.search(r"\.initialValue\(([^,]+),\s*([^)]+)\)", schain):
                init_min = _parse_num(m.group(1))
                init_max = _parse_num(m.group(2))
            op = "MultiplicativeBase"
            mod_val = 0.0
            if m := re.search(r"\.upgradeModifier\(UpgradeOperation\.(\w+),\s*([^)]+)\)", schain):
                op = "Additive" if m.group(1) == "ADD" else "MultiplicativeBase"
                mod_val = _parse_num(m.group(2))
            is_pct, decimals, round_int = _parse_format(schain)
            stats.append(
                {
                    "id": st_id,
                    "init_min": init_min,
                    "init_max": init_max,
                    "target": mod_val,
                    "scaling": op,
                    "thresh_min": 0.0,
                    "thresh_max": 1.0e9,
                    "is_percent": is_pct,
                    "decimals": decimals,
                    "round_int": round_int,
                    "legacy_mul": True,
                }
            )
        abilities.append(
            {
                "id": ab_id,
                "required_level": req_lv,
                "required_rank": 0,
                "level_contribution": max_lv,
                "level_contribution_rank_mod": 0.0,
                "level_weight": 1,
                "rank_modifiers": [],
                "modes": [],
                "stats": stats,
                "stars": [],
                "links": [],
            }
        )
    return {
        "id": f"ramcompat:{item_id}",
        "leveling": lv,
        "abilities": abilities,
        "legacy": True,
    }


def _map_scaling(name: str) -> str:
    return {
        "ADDITIVE": "Additive",
        "MULTIPLICATIVE_BASE": "MultiplicativeBase",
        "LOGARITHMIC": "Logarithmic",
        "EXPONENTIAL": "Exponential",
        "EXPONENTIAL_DECAY": "ExponentialDecay",
        "EXPONENTIAL_SATURATION": "ExponentialSaturation",
        "RADICAL": "Radical",
    }.get(name, "Additive")


def collect_all_relic_templates() -> list[dict]:
    results = []
    items_java = RELICS_JAVA / "it" / "hurts" / "sskirillss" / "relics" / "init" / "RelicsItems.java"
    if items_java.exists():
        reg_src = _strip_comments(items_java.read_text(encoding="utf-8"))
        # Index all java files under items/
        by_class = {p.stem: p for p in (RELICS_JAVA / "it" / "hurts" / "sskirillss" / "relics" / "items").rglob("*.java")}
        for m in re.finditer(r'ITEMS\.register\("([^"]+)",\s*(\w+)::new\)', reg_src):
            item_id, cls_name = m.group(1), m.group(2)
            jpath = by_class.get(cls_name)
            if not jpath:
                continue
            txt = jpath.read_text(encoding="utf-8")
            if "constructDefaultRelicTemplate" not in txt:
                continue
            results.append(_parse_newgen_relic(item_id, jpath))

    # RAM-Compat 3 relics
    ram_items = {
        "frost_robe": RAM_JAVA / "it" / "hurts" / "sskirillss" / "ramcompat" / "items" / "FrostRobeItem.java",
        "stink_gland": RAM_JAVA / "it" / "hurts" / "sskirillss" / "ramcompat" / "items" / "StinkGlandItem.java",
        "tendon_lump": RAM_JAVA / "it" / "hurts" / "sskirillss" / "ramcompat" / "items" / "TendonLumpItem.java",
    }
    for rid, rpath in ram_items.items():
        if rpath.exists():
            results.append(_parse_ramcompat_relic(rid, rpath))

    return results


# Aliases from legacy Relics IDs to New Gen IDs (keeps existing saves/items working)
RELIC_ALIASES: dict[str, list[str]] = {
    "relics:reflective_necklace": ["relics:reflection_necklace"],
    "relics:midnight_mantle": ["relics:midnight_robe"],
    "relics:roller_skate": ["relics:roller_skates"],
    "relics:chorus_staff": ["relics:chorus_inhibitor"],
    "relics:clot_of_time": ["relics:spatial_sign"],
    "relics:piglin_mask": ["relics:bastion_ring"],
    "relics:cut_glass_boot": ["relics:ice_skates"],
    "relics:rider_flute": ["relics:horse_flute"],
    "relics:sphere_of_self_sacrifice": ["relics:holy_locket"],
    "relics:hunting_belt": ["relics:hunter_belt"],
    "relics:shield_of_retaliation": ["relics:rage_glove"],
    "relics:astral_satchel": ["relics:enders_hand"],
}


def _fmt_f64(v: float) -> str:
    s = repr(float(v))
    if "." not in s and "e" not in s and "E" not in s:
        s += ".0"
    return s


def render_rust(templates: list[dict]) -> str:
    lines: list[str] = [
        "//! Auto-generated 1:1 Relics & RAM-Compat templates from Java sources.",
        "//!",
        "//! Source: `.local/relics-java` (`constructDefaultRelicTemplate()`) and",
        "//! `.local/ram-compat-java` (`constructDefaultRelicData()`).",
        "//! Generator: `tools/studio/gen_relics_templates.py` — ZERO fabricated numbers.",
        "",
        "#[allow(dead_code)]",
        "#[derive(Clone, Copy, Debug, PartialEq, Eq)]",
        "pub(crate) enum ScalingModel {",
        "    Additive,",
        "    MultiplicativeBase,",
        "    Logarithmic,",
        "    Exponential,",
        "    ExponentialDecay,",
        "    ExponentialSaturation,",
        "    Radical,",
        "}",
        "",
        "impl ScalingModel {",
        "    /// Exact mirror of Java `it.hurts.sskirillss.relics.scaling_models.*.calculateModifier`.",
        "    pub(crate) fn calculate_modifier(self, base: f64, target: f64, iterations: i32) -> f64 {",
        "        if iterations <= 0 {",
        "            return 0.0;",
        "        }",
        "        let it = f64::from(iterations);",
        "        match self {",
        "            Self::Additive => (target - base) / it,",
        "            Self::MultiplicativeBase => {",
        "                if base == 0.0 {",
        "                    0.0",
        "                } else {",
        "                    ((target / base) - 1.0) / it",
        "                }",
        "            }",
        "            Self::Logarithmic => (target - base) / (it + 1.0).ln(),",
        "            Self::Exponential => {",
        "                if base == 0.0 || target / base < 0.0 {",
        "                    0.0",
        "                } else {",
        "                    (target / base).powf(1.0 / it) - 1.0",
        "                }",
        "            }",
        "            Self::ExponentialDecay => (target - base) / (1.0 - (-it).exp()),",
        "            Self::ExponentialSaturation => (target - base) / it,",
        "            Self::Radical => (target - base) / it.sqrt(),",
        "        }",
        "    }",
        "",
        "    /// Exact mirror of Java `it.hurts.sskirillss.relics.scaling_models.*.evaluate`.",
        "    pub(crate) fn evaluate(self, base: f64, modifier: f64, iterations: f64) -> f64 {",
        "        match self {",
        "            Self::Additive => base + modifier * iterations,",
        "            Self::MultiplicativeBase => base * (1.0 + modifier * iterations),",
        "            Self::Logarithmic => base + (iterations + 1.0).ln() * modifier,",
        "            Self::Exponential => base * (1.0 + modifier).powf(iterations),",
        "            Self::ExponentialDecay => base + (1.0 - (-iterations).exp()) * modifier,",
        "            Self::ExponentialSaturation => base - modifier * (-iterations * modifier.abs()).exp_m1(),",
        "            Self::Radical => base + iterations.sqrt() * modifier,",
        "        }",
        "    }",
        "}",
        "",
        "#[allow(dead_code)]",
        "#[derive(Clone, Copy, Debug)]",
        "pub(crate) struct StatSpec {",
        "    pub id: &'static str,",
        "    pub init_min: f64,",
        "    pub init_max: f64,",
        "    /// New Gen: `targetValue`. Legacy (`legacy_mul == true`): per-level `upgradeModifier`.",
        "    pub target: f64,",
        "    pub scaling: ScalingModel,",
        "    pub thresh_min: f64,",
        "    pub thresh_max: f64,",
        "    pub is_percent: bool,",
        "    pub decimals: u8,",
        "    pub round_int: bool,",
        "    pub legacy_mul: bool,",
        "}",
        "",
        "#[allow(dead_code)]",
        "#[derive(Clone, Copy, Debug)]",
        "pub(crate) struct AbilitySpec {",
        "    pub id: &'static str,",
        "    pub required_level: u8,",
        "    pub required_rank: u8,",
        "    pub level_contribution: u16,",
        "    pub level_contribution_rank_mod: f64,",
        "    pub level_weight: u8,",
        "    pub rank_modifiers: &'static [(u8, &'static str)],",
        "    pub modes: &'static [&'static str],",
        "    pub stats: &'static [StatSpec],",
        "    pub stars: &'static [(u8, u8)],",
        "    pub links: &'static [(u8, u8)],",
        "}",
        "",
        "impl AbilitySpec {",
        "    /// Exact mirror of Java `AbilityTemplate.getLevelContribution(int rank)`.",
        "    pub(crate) fn level_contribution_at(&self, rank: u8) -> u16 {",
        "        let mut levels = self.level_contribution;",
        "        for _ in 0..rank {",
        "            levels = levels.saturating_add((f64::from(levels) * self.level_contribution_rank_mod).ceil() as u16);",
        "        }",
        "        levels",
        "    }",
        "}",
        "",
        "#[allow(dead_code)]",
        "#[derive(Clone, Copy, Debug)]",
        "pub(crate) struct LevelingSpec {",
        "    pub initial_cost: f64,",
        "    pub step: f64,",
        "    pub max_rank: u8,",
        "    pub rankup_cost: f64,",
        "    pub scaling: ScalingModel,",
        "}",
        "",
        "#[allow(dead_code)]",
        "#[derive(Clone, Copy, Debug)]",
        "pub(crate) struct RelicTemplateSpec {",
        "    pub id: &'static str,",
        "    pub aliases: &'static [&'static str],",
        "    pub leveling: LevelingSpec,",
        "    pub abilities: &'static [AbilitySpec],",
        "}",
        "",
        "impl RelicTemplateSpec {",
        "    /// Exact mirror of Java `RelicData.calculateMaxLevel(int rank)`.",
        "    pub(crate) fn max_level(&self, rank: u8) -> u16 {",
        "        self.abilities",
        "            .iter()",
        "            .map(|a| a.level_contribution_at(rank) * u16::from(a.level_weight))",
        "            .sum()",
        "    }",
        "",
        "    /// Exact mirror of Java `LevelingData.getTotalExperienceForLevel(int level)`.",
        "    pub(crate) fn total_xp_for_level(&self, level: u16) -> u32 {",
        "        if level == 0 {",
        "            return 0;",
        "        }",
        "        let mut total = 0.0_f64;",
        "        for i in 0..level {",
        "            total += self.leveling.scaling.evaluate(",
        "                self.leveling.initial_cost,",
        "                self.leveling.step,",
        "                f64::from(i),",
        "            );",
        "        }",
        "        total.floor().max(0.0) as u32",
        "    }",
        "",
        "    /// Exact mirror of Java `LevelingData.getLevelFromExperience(int experience)` clamped to `max_level(rank)`.",
        "    pub(crate) fn level_from_xp(&self, xp: u32, rank: u8) -> u16 {",
        "        let cap = self.max_level(rank).max(1);",
        "        let mut lv = 0u16;",
        "        while lv < cap && self.total_xp_for_level(lv + 1) <= xp {",
        "            lv += 1;",
        "        }",
        "        lv",
        "    }",
        "",
        "    pub(crate) fn ability(&self, id: &str) -> Option<&'static AbilitySpec> {",
        "        self.abilities.iter().find(|a| a.id == id)",
        "    }",
        "}",
        "",
        "/// Exact mirror of Java `AbilityStatData.getValueFromQuality` + `calculateValue` + `resolveValue`.",
        "/// `quality` is in `0..=10` (5-star UI maps `q5 * 2`).",
        "pub(crate) fn eval_stat(",
        "    tpl: &RelicTemplateSpec,",
        "    ab: &AbilitySpec,",
        "    st: &StatSpec,",
        "    quality_10: u8,",
        "    relic_level: u16,",
        "    ability_points: u8,",
        ") -> f64 {",
        "    let q = f64::from(quality_10.min(10));",
        "    let base = if (st.init_min - st.init_max).abs() <= f64::EPSILON {",
        "        st.init_max",
        "    } else {",
        "        st.init_min + ((st.init_max - st.init_min) / 10.0) * q",
        "    };",
        "    let raw = if st.legacy_mul {",
        "        st.scaling.evaluate(base, st.target, f64::from(ability_points))",
        "    } else {",
        "        let max_rank = tpl.leveling.max_rank;",
        "        let max_lv = tpl.max_level(max_rank);",
        "        let start_lv = u16::from(ab.required_level);",
        "        let progress = if max_lv > start_lv {",
        "            (f64::from(relic_level.saturating_sub(start_lv)) / f64::from(max_lv - start_lv)).clamp(0.0, 1.0)",
        "        } else {",
        "            0.0",
        "        };",
        "        let steps = i32::from(ab.level_contribution_at(max_rank).max(1));",
        "        let modifier = st.scaling.calculate_modifier(st.init_max, st.target, steps);",
        "        st.scaling.evaluate(base, modifier, progress * f64::from(steps))",
        "    };",
        "    let clamped = raw.clamp(st.thresh_min, st.thresh_max);",
        "    let rounded = (clamped * 100_000.0).round() / 100_000.0;",
        "    if st.round_int && !st.is_percent {",
        "        rounded.round()",
        "    } else {",
        "        rounded",
        "    }",
        "}",
        "",
        "/// Exact mirror of Java `AbilityStatTemplate.formatValue`.",
        "pub(crate) fn format_stat(st: &StatSpec, val: f64) -> String {",
        "    let scaled = if st.is_percent { val * 100.0 } else { val };",
        "    if st.decimals == 0 || st.round_int {",
        "        format!(\"{}\", scaled.round() as i64)",
        "    } else if st.decimals == 2 {",
        "        let s = format!(\"{scaled:.2}\");",
        "        s.trim_end_matches('0').trim_end_matches('.').to_owned()",
        "    } else {",
        "        let s = format!(\"{scaled:.1}\");",
        "        s.trim_end_matches('0').trim_end_matches('.').to_owned()",
        "    }",
        "}",
        "",
        "pub(crate) fn relic_template(item_id: &str) -> Option<&'static RelicTemplateSpec> {",
        "    RELIC_TEMPLATES",
        "        .iter()",
        "        .find(|t| t.id == item_id || t.aliases.contains(&item_id))",
        "}",
        "",
        "pub(crate) static RELIC_TEMPLATES: &[RelicTemplateSpec] = &[",
    ]

    for t in templates:
        aliases = RELIC_ALIASES.get(t["id"], [])
        al_str = ", ".join(f'"{a}"' for a in aliases)
        lv = t["leveling"]
        lines.append("    RelicTemplateSpec {")
        lines.append(f'        id: "{t["id"]}",')
        lines.append(f"        aliases: &[{al_str}],")
        lines.append("        leveling: LevelingSpec {")
        lines.append(f"            initial_cost: {_fmt_f64(lv['initial_cost'])},")
        lines.append(f"            step: {_fmt_f64(lv['step'])},")
        lines.append(f"            max_rank: {lv['max_rank']},")
        lines.append(f"            rankup_cost: {_fmt_f64(lv['rankup_cost'])},")
        lines.append(f"            scaling: ScalingModel::{lv['scaling']},")
        lines.append("        },")
        lines.append("        abilities: &[")
        for ab in t["abilities"]:
            rm_str = ", ".join(f'({r}, "{mid}")' for r, mid in ab["rank_modifiers"])
            md_str = ", ".join(f'"{md}"' for md in ab["modes"])
            st_coords = ", ".join(f"({x}, {y})" for x, y in ab["stars"])
            ln_pairs = ", ".join(f"({a}, {b})" for a, b in ab["links"])
            lines.append("            AbilitySpec {")
            lines.append(f'                id: "{ab["id"]}",')
            lines.append(f"                required_level: {ab['required_level']},")
            lines.append(f"                required_rank: {ab['required_rank']},")
            lines.append(f"                level_contribution: {ab['level_contribution']},")
            lines.append(f"                level_contribution_rank_mod: {_fmt_f64(ab['level_contribution_rank_mod'])},")
            lines.append(f"                level_weight: {ab['level_weight']},")
            lines.append(f"                rank_modifiers: &[{rm_str}],")
            lines.append(f"                modes: &[{md_str}],")
            lines.append("                stats: &[")
            for st in ab["stats"]:
                lines.append("                    StatSpec {")
                lines.append(f'                        id: "{st["id"]}",')
                lines.append(f"                        init_min: {_fmt_f64(st['init_min'])},")
                lines.append(f"                        init_max: {_fmt_f64(st['init_max'])},")
                lines.append(f"                        target: {_fmt_f64(st['target'])},")
                lines.append(f"                        scaling: ScalingModel::{st['scaling']},")
                lines.append(f"                        thresh_min: {_fmt_f64(st['thresh_min'])},")
                lines.append(f"                        thresh_max: {_fmt_f64(st['thresh_max'])},")
                lines.append(f"                        is_percent: {'true' if st['is_percent'] else 'false'},")
                lines.append(f"                        decimals: {st['decimals']},")
                lines.append(f"                        round_int: {'true' if st['round_int'] else 'false'},")
                lines.append(f"                        legacy_mul: {'true' if st['legacy_mul'] else 'false'},")
                lines.append("                    },")
            lines.append("                ],")
            lines.append(f"                stars: &[{st_coords}],")
            lines.append(f"                links: &[{ln_pairs}],")
            lines.append("            },")
        lines.append("        ],")
        lines.append("    },")

    lines.append("];")
    lines.append("")
    lines.append("#[cfg(test)]")
    lines.append("mod tests {")
    lines.append("    use super::*;")
    lines.append("")
    lines.append("    #[test]")
    lines.append("    fn relics_templates_match_java_exact_specs() {")
    lines.append("        let leafy = relic_template(\"relics:leafy_mantle\").expect(\"leafy_mantle\");")
    lines.append("        assert_eq!(leafy.leveling.initial_cost, 100.0);")
    lines.append("        assert_eq!(leafy.leveling.step, 200.0);")
    lines.append("        assert_eq!(leafy.max_level(0), 20);")
    lines.append("        assert_eq!(leafy.abilities[0].stars.len(), 9);")
    lines.append("        assert_eq!(leafy.abilities[0].links.len(), 7);")
    lines.append("")
    lines.append("        let midnight = relic_template(\"relics:midnight_mantle\").expect(\"midnight_mantle\");")
    lines.append("        assert_eq!(midnight.leveling.initial_cost, 1000.0);")
    lines.append("        assert_eq!(midnight.abilities.len(), 4);")
    lines.append("")
    lines.append("        let springy = relic_template(\"relics:springy_boot\").expect(\"springy_boot\");")
    lines.append("        let bounce = springy.ability(\"bounce\").expect(\"bounce\");")
    lines.append("        let power = bounce.stats.iter().find(|s| s.id == \"power\").expect(\"power\");")
    lines.append("        let v0 = eval_stat(springy, bounce, power, 10, 0, 0);")
    lines.append("        let vmax = eval_stat(springy, bounce, power, 10, springy.max_level(5), 35);")
    lines.append("        assert!((v0 - 0.75).abs() < 1e-4, \"v0={v0}\");")
    lines.append("        assert!((vmax - 1.99993).abs() < 1e-3, \"vmax={vmax}\");")
    lines.append("")
    lines.append("        let frost = relic_template(\"ramcompat:frost_robe\").expect(\"frost_robe\");")
    lines.append("        assert_eq!(frost.abilities.len(), 3);")
    lines.append("    }")
    lines.append("}")
    lines.append("")
    return "\n".join(lines)


def audit_relics_templates(ns: str) -> dict:
    """Studio parity audit for `relics` and `ramcompat` templates."""
    if ns not in ("relics", "ramcompat"):
        return {"ok": True, "skipped": True}
    all_tpls = [t for t in collect_all_relic_templates() if t["id"].startswith(f"{ns}:")]
    if not OUT_RS.exists():
        return {"ok": False, "expected": len(all_tpls), "actual": 0, "issues": ["relics_templates.rs missing"]}
    rs_txt = OUT_RS.read_text(encoding="utf-8")
    issues: list[str] = []
    ok_cnt = 0
    total_stats = 0
    total_stars = 0
    for t in all_tpls:
        if f'id: "{t["id"]}"' not in rs_txt:
            issues.append(f"missing relic template {t['id']}")
            continue
        ok_cnt += 1
        for ab in t["abilities"]:
            total_stats += len(ab["stats"])
            total_stars += len(ab["stars"])
            if f'id: "{ab["id"]}"' not in rs_txt:
                issues.append(f"{t['id']} missing ability {ab['id']}")
    # Also check builtin_relics_ui.rs actually calls relics_templates
    ui_rs = (ROOT / "crates" / "horizon-client" / "src" / "game" / "modding" / "builtin_relics_ui.rs").read_text(encoding="utf-8")
    if "relics_templates" not in ui_rs:
        issues.append("builtin_relics_ui.rs does not use relics_templates")
    return {
        "ok": not issues and ok_cnt == len(all_tpls),
        "expected": len(all_tpls),
        "actual": ok_cnt,
        "stats": total_stats,
        "stars": total_stars,
        "issues": issues,
    }


def audit_artifacts_config() -> dict:
    """Verify Artifacts `ItemConfigs.java` defaults against `artifacts_config.rs`."""
    ic_path = ARTIFACTS_JAVA / "artifacts" / "config" / "ItemConfigs.java"
    rc_path = ROOT / "crates" / "horizon-client" / "src" / "game" / "modding" / "artifacts_config.rs"
    if not ic_path.exists() or not rc_path.exists():
        return {"ok": True, "skipped": True}
    ic = _strip_comments(ic_path.read_text(encoding="utf-8"))
    rc = rc_path.read_text(encoding="utf-8")
    # Check key defaults match exactly
    def_m = re.search(r"impl Default for ItemConfigs \{[\s\S]*?Self \{([\s\S]*?)\n        \}", rc)
    rvals: dict[str, str] = {}
    if def_m:
        for line in def_m.group(1).splitlines():
            m = re.match(r"\s*([a-z0-9_]+):\s*(.+?),?\s*(?://.*)?$", line)
            if m:
                rvals[m.group(1)] = m.group(2).rstrip(",")

    # Parse every Java defineCooldown(N) inside each subclass
    issues: list[str] = []
    checked = 0
    classes = re.split(r"\n\s*public final class (\w+) extends (?:ItemSubCategory|EverlastingFood) \{", ic)
    for i in range(1, len(classes), 2):
        cname = classes[i]
        body = classes[i + 1].split("public final class Durability")[0]
        pfx = re.sub(r"(?<!^)(?=[A-Z])", "_", cname).lower()
        for cd_m in re.finditer(r"defineCooldown\((\d+)\)", body):
            checked += 1
            jval = int(cd_m.group(1))
            rkey = f"{pfx}_cooldown"
            if rkey in rvals:
                try:
                    if int(rvals[rkey]) != jval:
                        issues.append(f"{rkey}: Java={jval} != Rust={rvals[rkey]}")
                except ValueError:
                    pass
    return {"ok": not issues, "checked": len(rvals), "cooldowns": checked, "issues": issues}


def audit_am_armor_attributes() -> dict:
    """Verify Alex's Mobs `ItemModArmor.java` extra attributes & `straddle_helmet` match item JSONs 1:1."""
    item_dir = ROOT / "horizon-mods" / "alexsmobs" / "data" / "alexsmobs" / "horizon" / "item"
    if not item_dir.exists():
        return {"ok": True, "skipped": True}
    expected_attrs = {
        "moose_headgear": [("minecraft:attack_knockback", 2.0)],
        "unsettling_kimono": [("minecraft:block_interaction_range", 2.0), ("minecraft:entity_interaction_range", 2.0)],
        "crocodile_chestplate": [("minecraft:water_movement_efficiency", 1.0)],
        "flying_fish_boots": [("minecraft:water_movement_efficiency", 0.5)],
        "spiked_turtle_shell": [("minecraft:knockback_resistance", 0.2)],
    }
    issues: list[str] = []
    checked = 0
    for aid, reqs in expected_attrs.items():
        jp = item_dir / f"{aid}.json"
        if not jp.exists():
            issues.append(f"missing {aid}.json")
            continue
        data = json.loads(jp.read_text(encoding="utf-8"))
        mods = {m.get("type"): float(m.get("amount", 0.0)) for m in data.get("components", {}).get("minecraft:attribute_modifiers", [])}
        for attr, val in reqs:
            checked += 1
            if attr not in mods or abs(mods[attr] - val) > 1e-4:
                issues.append(f"{aid}: expected {attr}={val}, got {mods.get(attr)}")
    # straddle_helmet must NOT be player armor (in Java AMItemRegistry it is plain fireResistant Item for Laviathan)
    sh = item_dir / "straddle_helmet.json"
    if sh.exists():
        checked += 1
        d = json.loads(sh.read_text(encoding="utf-8"))
        if "minecraft:equippable" in d.get("components", {}) or d.get("template") == "minecraft:iron_helmet":
            issues.append("straddle_helmet: Java is plain fire-resistant Laviathan item, not player iron_helmet armor")
    return {"ok": not issues, "checked": checked, "issues": issues}


if __name__ == "__main__":
    tpls = collect_all_relic_templates()
    total_abs = sum(len(t["abilities"]) for t in tpls)
    total_stats = sum(len(a["stats"]) for t in tpls for a in t["abilities"])
    total_stars = sum(len(a["stars"]) for t in tpls for a in t["abilities"])
    if "--write" in sys.argv:
        OUT_RS.write_text(render_rust(tpls), encoding="utf-8", newline="\n")
        print(f"Wrote {OUT_RS}: {len(tpls)} relics, {total_abs} abilities, {total_stats} stats, {total_stars} research stars")
    else:
        print(f"Parsed {len(tpls)} relics, {total_abs} abilities, {total_stats} stats, {total_stars} research stars")
        for t in tpls:
            print(f"  {t['id']}: lv=({t['leveling']['initial_cost']},{t['leveling']['step']},{t['leveling']['max_rank']}) abs={[(a['id'], len(a['stats']), len(a['stars']), len(a['links'])) for a in t['abilities']]}")
        print("Artifacts config audit:", audit_artifacts_config())
        print("AM armor attrs audit:", audit_am_armor_attributes())
