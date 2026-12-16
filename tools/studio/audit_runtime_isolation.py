#!/usr/bin/env python3
"""1:1 Runtime Isolation & Mob RenderLayer auditor for Mod Port Studio.

Prevents regressions of two critical engine-level bugs across all ported mods:
  1. `audit_mob_layers(ns)`:
     - Verifies `crates/horizon-client/src/mobs/render.rs` dispatches ALL non-minecraft
       `layer.model` namespaces via `citadel::model` (no hardcoded namespace allowlist).
     - Verifies every `<ns>:entity/...` texture referenced in `layers()` exists on disk.
     - Verifies every real entity glow/eyes/saddle/innards/overlay texture on disk is wired.
  2. `audit_template_isolation()`:
     - Verifies `crates/horizon-client/src/mobs/ai.rs` guards vanilla template species
       (`Parrot`, `Cat`, `Wolf`, `Zombie`, `Villager`, `WanderingTrader`) so modded entities
       never inherit vanilla parrot squawks, cat meows, wolf 0.4 volume, zombie sunburn /
       reinforcements, or villager brain/tick loops.
"""
from __future__ import annotations

import re
import sys
from pathlib import Path
from typing import Any

ROOT = Path(__file__).resolve().parents[2]
RENDER_RS = ROOT / "crates/horizon-client/src/mobs/render.rs"
AI_RS = ROOT / "crates/horizon-client/src/mobs/ai.rs"

MOD_TEX_ROOTS = {
    "alexscaves": ROOT / "horizon-mods/alexscaves/assets/alexscaves/textures",
    "alexsmobs": ROOT / "horizon-mods/alexsmobs/assets/alexsmobs/textures",
    "dawnera": ROOT / "horizon-mods/dawnera/assets/dawnera/textures",
    "ec_ad": ROOT / "horizon-mods/archies_dinosaurs/assets/ec_ad/textures",
}

LAYER_FILES = {
    "alexscaves": [ROOT / "crates/horizon-client/src/mobs/citadel/alexscaves_models.rs"],
    "alexsmobs": [
        ROOT / "crates/horizon-client/src/mobs/citadel.rs",
        ROOT / "crates/horizon-client/src/mobs/citadel/pack1_models.rs",
        ROOT / "crates/horizon-client/src/mobs/citadel/pack3_models.rs",
    ],
    "dawnera": [ROOT / "crates/horizon-client/src/mobs/citadel.rs"],
    "ec_ad": [ROOT / "crates/horizon-client/src/mobs/citadel.rs"],
}

# Non-mob textures (block entities, held items, base variants, rainbow shader tints, preview sheets)
NON_MOB_LAYER_EXCLUDES = {
    # Alex's Caves block entities & items stored under textures/entity/
    "alexscaves:entity/beholder_eye",
    "alexscaves:entity/dreadbow_eye",
    "alexscaves:entity/dreadbow_eye_perfect",
    "alexscaves:entity/nuclear_furnace/nuclear_furnace_critical_glow",
    "alexscaves:entity/nuclear_furnace/nuclear_furnace_off_glow",
    "alexscaves:entity/nuclear_furnace/nuclear_furnace_on_glow",
    "alexscaves:entity/nuclear_furnace/nuclear_furnace_subcritical_glow",
    "alexscaves:entity/nuclear_furnace/nuclear_furnace_supercritical_glow",
    # Alex's Mobs block entities, alternate full-body base skins & rainbow glint swatches
    "alexsmobs:entity/end_pirate/anchor_glow",
    "alexsmobs:entity/end_pirate/ship_wheel_glow",
    "alexsmobs:entity/farseer/transmutation_table_glow",
    "alexsmobs:entity/farseer/transmutation_table_overlay",
    "alexsmobs:entity/grizzly_bear_honey_snowed",
    "alexsmobs:entity/grizzly_bear_honeyed",
    "alexsmobs:entity/grizzly_bear_snowed",
    "alexsmobs:entity/snow_leopard",
    "alexsmobs:entity/snow_leopard_sleeping",
    "alexsmobs:entity/terrapin/overlay/terrapin_with_overlays",
}


def audit_mob_layers(ns: str) -> dict[str, Any]:
    if ns not in MOD_TEX_ROOTS:
        return {"ok": True, "checked": 0, "issues": []}
    issues: list[str] = []

    # 1. Verify render.rs resolves all non-minecraft layer.model namespaces via citadel::model
    if RENDER_RS.exists():
        rtxt = RENDER_RS.read_text("utf-8", errors="ignore")
        if 'layer.model.contains(\':\') && !layer.model.starts_with("minecraft:")' not in rtxt:
            issues.append(
                'render.rs hardcodes mod namespaces for `layer.model` instead of `!starts_with("minecraft:")` -> mod glow/eye/saddle layers silently dropped!'
            )

    # 2. Extract pub fn layers() bodies & verify every texture exists on disk
    tex_root = MOD_TEX_ROOTS[ns]
    combined_layers = ""
    for f in LAYER_FILES[ns]:
        if not f.exists():
            continue
        ftxt = f.read_text("utf-8", errors="ignore")
        m = re.search(r"pub fn layers\(.*?\n\}\n", ftxt, re.S)
        if m:
            combined_layers += "\n" + m.group(0)

    # Dynamic format! templates like `dawnera:entity/{mob}/saddle_0` are expanded explicitly
    lit_texs = sorted(set(re.findall(rf'"({re.escape(ns)}:entity/[^"]+)"', combined_layers)))
    checked = 0
    for t in lit_texs:
        if "{" in t:
            continue
        checked += 1
        rel = t.split(":", 1)[1]
        if not (tex_root / (rel + ".png")).exists():
            issues.append(f"layer texture missing PNG on disk: `{t}`")

    # 3. Verify every real entity glow/eye/saddle/innards/overlay/teeth/flames/moss PNG is wired
    ent_dir = tex_root / "entity"
    if ent_dir.exists() and ns in ("alexscaves", "alexsmobs"):
        kw_pats = ("glow", "eye", "saddle", "innards", "overlay", "teeth", "flames", "hooves", "moss")
        for png in sorted(ent_dir.rglob("*.png")):
            rel = png.relative_to(ent_dir).with_suffix("").as_posix()
            if "rainbow_jelly_overlays/" in rel:
                continue
            key = f"{ns}:entity/{rel}"
            if key in NON_MOB_LAYER_EXCLUDES:
                continue
            if any(k in rel for k in kw_pats):
                checked += 1
                if key not in combined_layers:
                    issues.append(f"unwired entity layer texture `{key}` (missing in `layers()`)")

    return {"ok": len(issues) == 0, "checked": checked, "issues": issues}


def audit_template_isolation() -> dict[str, Any]:
    """Check `crates/horizon-client/src/mobs/ai.rs` for unguarded vanilla template species leaks."""
    if not AI_RS.exists():
        return {"ok": True, "checked": 0, "issues": []}
    txt = AI_RS.read_text("utf-8", errors="ignore")
    issues: list[str] = []

    checks = [
        (
            "play_ambient",
            r"fn play_ambient\(.*?\n\}",
            lambda b: '!m.kind.id.starts_with("minecraft:")' in b,
            "play_ambient leaks vanilla Parrot/Cat/Villager sounds onto modded mobs",
        ),
        (
            "ai_step_parrot",
            r"fn ai_step\(.*?\n\}",
            lambda b: 'Species::Parrot && m.kind.id == "minecraft:parrot"' in b,
            "ai_step leaks vanilla Parrot::ai_step onto modded flying mobs",
        ),
        (
            "finish_tick_villager",
            r"pub fn finish_tick\(.*?\n\}",
            lambda b: 'Species::Villager if m.kind.id == "minecraft:villager"' in b,
            "finish_tick leaks vanilla Villager::tick onto modded villager-template mobs",
        ),
        (
            "server_ai_step_villager",
            r"pub\(super\) fn server_ai_step\(.*?\n\}",
            lambda b: 'Species::Villager && m.kind.id == "minecraft:villager"' in b,
            "server_ai_step leaks vanilla Villager brain onto modded villager-template mobs",
        ),
        (
            "custom_server_ai_step_undead_cat",
            r"fn custom_server_ai_step\(.*?\n\}",
            lambda b: 'Species::Zombie if !m.kind.id.starts_with("minecraft:")' in b
            and 'Species::Cat | Species::Ocelot if m.kind.id.starts_with("minecraft:")' in b,
            "custom_server_ai_step leaks vanilla Zombie/Cat ticks onto modded mobs",
        ),
        (
            "sound_volume_wolf",
            r"pub fn sound_volume\(.*?\n\}",
            lambda b: 'Species::Wolf if m.kind.id == "minecraft:wolf"' in b,
            "sound_volume caps modded wolf-template mobs to 0.4 puppy volume",
        ),
        (
            "after_hurt_undead",
            r"pub fn after_hurt\(.*?\n\}",
            lambda b: '!m.kind.id.starts_with("minecraft:")' in b,
            "after_hurt leaks vanilla Zombie reinforcements/undead hooks onto modded mobs",
        ),
        (
            "check_despawn_template",
            r"fn check_despawn\(.*?\n\}",
            lambda b: 'm.kind.id.starts_with("minecraft:")' in b,
            "check_despawn leaks vanilla Cat/Villager despawn rules onto modded mobs",
        ),
    ]
    for _name, pat, pred, msg in checks:
        m = re.search(pat, txt, re.S)
        if not m or not pred(m.group(0)):
            issues.append(msg)

    return {"ok": len(issues) == 0, "checked": len(checks), "issues": issues}


def main() -> None:
    ti = audit_template_isolation()
    print(f"template_isolation: ok={ti['ok']} checked={ti['checked']} issues={ti['issues']}")
    for ns in ("alexscaves", "alexsmobs", "dawnera", "ec_ad"):
        ml = audit_mob_layers(ns)
        print(f"mob_layers[{ns}]: ok={ml['ok']} checked={ml['checked']} issues={ml['issues']}")


if __name__ == "__main__":
    main()
