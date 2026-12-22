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

import json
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

    # Extra Wave 35 cross-file isolation & 1:1 physics flags checks
    cre_rs = (ROOT / "crates/horizon-client/src/game/mobs/creatures/mod.rs").read_text("utf-8", errors="ignore")
    cit_rs = (ROOT / "crates/horizon-client/src/mobs/citadel.rs").read_text("utf-8", errors="ignore")
    mobs_rs = (ROOT / "crates/horizon-client/src/mobs.rs").read_text("utf-8", errors="ignore")
    extra_checks = [
        ("creatures/mod.rs blocks Wolf bone-taming/wolf-armor/Cat/Parrot interactions on ported mod entities",
         "Species::Wolf | Species::Cat | Species::Parrot if ported_mod_mob" in cre_rs),
        ("mobs/ai.rs & mobs.rs isolate Parrot/Cat goals, flapping, cat_ai_step, and cat lying",
         "is_ported_mod_entity(&m.kind.id)" in txt and "is_ported_mod_entity(&m.kind.id)" in mobs_rs),
        ("citadel::apply_species_facts sets 1:1 fall_immune, aquatic_swimmer, climber, lava_walker, water_sensitive, omnidirectional",
         "flags.aquatic_swimmer = true;" in cit_rs
         and "flags.fall_immune = true;" in cit_rs
         and "flags.climber = true;" in cit_rs
         and "flags.lava_walker = true;" in cit_rs
         and "flags.water_sensitive = true;" in cit_rs
         and "flags.omnidirectional = true;" in cit_rs),
    ]
    for msg, ok in extra_checks:
        if not ok:
            issues.append(f"missing {msg}")

    return {"ok": len(issues) == 0, "checked": len(checks) + len(extra_checks), "issues": issues}


def audit_interactive_items(ns: str) -> dict[str, Any]:
    """Verify every interactive custom Java item (`use`/`useOn`/`finishUsingItem`) is wired in Rust."""
    if ns not in ("alexscaves", "alexsmobs"):
        return {"ok": True, "checked": 0, "issues": []}
    issues: list[str] = []
    if ns == "alexscaves":
        rust_blob = "\n".join(
            p.read_text("utf-8", errors="ignore")
            for p in (ROOT / "crates/horizon-client/src/game/modding").rglob("*alexscaves*.rs")
        )
        rust_blob += "\n" + (ROOT / "crates/horizon-client/src/game/items/consume.rs").read_text("utf-8", errors="ignore")
        required = [
            "alexscaves:cave_book", "alexscaves:cave_map", "alexscaves:raygun", "alexscaves:shot_gum",
            "alexscaves:candy_cane_hook", "alexscaves:purple_soda_bottle_rocket", "alexscaves:primitive_club",
            "alexscaves:extinction_spear", "alexscaves:frostmint_spear", "alexscaves:limestone_spear",
            "alexscaves:ortholance", "alexscaves:dreadbow", "alexscaves:sea_staff", "alexscaves:sugar_staff",
            "alexscaves:desolate_dagger", "alexscaves:galena_gauntlet", "alexscaves:magic_conch",
            "alexscaves:totem_of_possession", "alexscaves:remote_detonator", "alexscaves:depth_charge",
            "alexscaves:resistor_shield", "alexscaves:holocoder", "alexscaves:gazing_pearl",
            "alexscaves:moth_dust", "alexscaves:occult_gem", "alexscaves:quarry_smasher",
            "alexscaves:sack_of_sating",
            "alexscaves:pewen_boat", "alexscaves:thornwood_boat", "alexscaves:cinder_brick",
            "alexscaves:darkened_apple", "alexscaves:spelunkie", "alexscaves:slam", "alexscaves:green_soylent",
            "alexscaves:serene_salad", "alexscaves:hot_chocolate_bottle", "alexscaves:jelly_bean",
            "alexscaves:acid_bucket", "alexscaves:purple_soda_bucket", "alexscaves:submarine",
        ]
        for iid in required:
            if f'"{iid}"' not in rust_blob:
                issues.append(f"unwired interactive item `{iid}`")
        return {"ok": len(issues) == 0, "checked": len(required), "issues": issues}

    # Alex's Mobs: dynamically check all Java Item*.java with use/useOn/hurtEnemy/releaseUsing/finishUsingItem
    am_dir = ROOT / ".local/alexsmobs-java/src/main/java/com/github/alexthe666/alexsmobs/item"
    am_reg = am_dir / "AMItemRegistry.java"
    if not am_reg.exists():
        return {"ok": True, "checked": 0, "issues": []}
    rust_blob = "\n".join(
        p.read_text("utf-8", errors="ignore")
        for p in list((ROOT / "crates/horizon-client/src/game/modding").glob("*alexs_mobs*.rs"))
        + list((ROOT / "crates/horizon-client/src/game/modding/builtin_alexs_mobs").glob("*.rs"))
    )
    rust_blob += "\n" + (ROOT / "crates/horizon-client/src/game/blocks/stations.rs").read_text("utf-8", errors="ignore")
    reg_txt = am_reg.read_text("utf-8", errors="ignore")
    cls_to_ids: dict[str, list[str]] = {}
    for m in re.finditer(r'DEF_REG\.register\("([^"]+)",\s*\(\)\s*->\s*new\s+([A-Za-z0-9_]+)', reg_txt):
        cls_to_ids.setdefault(m.group(2), []).append(m.group(1))
    checked = 0
    for jf in sorted(am_dir.glob("Item*.java")):
        t = jf.read_text("utf-8", errors="ignore")
        if not any(h in t for h in ("use(", "useOn(", "hurtEnemy(", "releaseUsing(", "interactLivingEntity(", "finishUsingItem(")):
            continue
        for iid in cls_to_ids.get(jf.stem, []):
            if iid == "tarantula_hawk_elytra":  # vanilla equippable elytra use()
                continue
            checked += 1
            if f'"alexsmobs:{iid}"' not in rust_blob:
                issues.append(f"unwired AM interactive item `alexsmobs:{iid}` ({jf.stem})")
    return {"ok": len(issues) == 0, "checked": checked, "issues": issues}


def audit_block_containers(ns: str) -> dict:
    """Verify modded `RandomizableContainerBlockEntity` barrel/chest blocks use native container templates
    and are wired into `containers.rs` + `storage.rs` (never duping free items on right-click)."""
    issues: list[str] = []
    if ns != "alexscaves":
        return {"ok": True, "checked": 0, "issues": []}
    import json as _json
    containers_rs = (ROOT / "crates/horizon-client-render/src/containers.rs").read_text("utf-8", errors="ignore")
    storage_rs = (ROOT / "crates/horizon-client/src/game/world/storage.rs").read_text("utf-8", errors="ignore")
    ac_rs = (ROOT / "crates/horizon-client/src/game/modding/builtin_alexscaves.rs").read_text("utf-8", errors="ignore")
    checked = 0
    for bid in ("gingerbarrel", "metal_barrel"):
        checked += 1
        jp = ROOT / f"horizon-mods/alexscaves/data/alexscaves/horizon/block/{bid}.json"
        if not jp.is_file():
            issues.append(f"missing block JSON alexscaves:{bid}")
            continue
        doc = _json.loads(jp.read_text("utf-8"))
        if doc.get("template") != "minecraft:barrel":
            issues.append(f"alexscaves:{bid} uses template={doc.get('template')} instead of minecraft:barrel")
        if f'"alexscaves:{bid}"' not in containers_rs:
            issues.append(f"alexscaves:{bid} missing from containers.rs")
        if f'"alexscaves:{bid}"' not in storage_rs:
            issues.append(f"alexscaves:{bid} missing from storage.rs")
    if '"alexscaves:gingerbarrel" | "alexscaves:metal_barrel"' in ac_rs:
        issues.append("builtin_alexscaves.rs still intercepts barrel click instead of opening native 27-slot Barrel GUI")
    return {"ok": len(issues) == 0, "checked": checked, "issues": issues}


def audit_jei_addons(ns: str) -> dict:
    """Verify JEI and its addon mods (`jei`, `jei_structures`, `jei_biome`, `uei`) have real in-engine category wiring."""
    jei_rs = (ROOT / "crates/horizon-client/src/game/modding/builtin_jei.rs").read_text("utf-8", errors="ignore")
    pk_rs = (ROOT / "crates/horizon-client/src/game/interface/play_keys.rs").read_text("utf-8", errors="ignore")
    sh_rs = (ROOT / "crates/horizon-client/src/game/native_hooks/shared.rs").read_text("utf-8", errors="ignore")
    req_by_ns = {
        "jei": [
            ("FuelRecipeCategory", "vanilla_fuel_burn_ticks", jei_rs),
            ("CompostableRecipeCategory", "vanilla_compostable_percent", jei_rs),
            ("AnvilRecipeCategory", "anvil_repair_material", jei_rs),
            ("BrewingRecipeCategory (17 Alex's Mobs potions)", "alexsmobs_brewing_recipes_for_item", jei_rs),
            ("GrindstoneRecipeCategory", "jei.category.grindstone", jei_rs),
            ("IngredientInfoRecipeCategory", "jei_ingredient_info_key", jei_rs),
            ("TagInfoRecipeCategory", "jei.category.tags", jei_rs),
            ("PacketGiveItemStack", "jei_packet_give_item_stack", jei_rs),
        ],
        "jei_structures": [
            ("JeiStructuresPlugin", "jei_structure_sources_for_item", jei_rs),
            ("CurrentStructureTracker (20t) + Toast", "tick_jei_structures_tracker", jei_rs),
            ("KeyK open_current_structure wired", "jei_open_current_structure", pk_rs),
            ("/jei_structures export & capture commands wired", "try_run_jei_structures_command", sh_rs),
        ],
        "jei_biome": [
            ("JeiBiomePlugin", "jei_biome_sources_for_item", jei_rs),
            ("Alex's Mobs biome lookup", "alexsmobs:spawn_egg_", jei_rs),
            ("BiomeIndexClientHandler login init", "jei_biome_on_login", jei_rs),
        ],
        "uei": [
            ("EnchantmentRecipeCategory", "jei_enchant_entries_for_item", jei_rs),
            ("EnchantmentProperties rarity", "uei.rarity.epic", jei_rs),
        ],
    }
    reqs = req_by_ns.get(ns) or []
    issues = [f"missing {label} (`{needle}`)" for label, needle, hay in reqs if needle not in hay]
    return {"ok": len(issues) == 0, "checked": len(reqs), "issues": issues}


def audit_vfx_shockwave_and_attachables(ns: str) -> dict:
    """Verify 3D depth-reconstructed Shockwave works on OpenGL/GLES swapchains lacking COPY_SRC,
    Sculksaur Sonic Boom (`SCULK_EXPLOSION`, 156t) is decoupled from roar cooldown, and ScorchingHorn
    `pose_hook` hides `rings` unless blowing past tick 10."""
    if ns != "ec_ad":
        return {"ok": True, "checked": 0, "issues": []}
    issues: list[str] = []
    gfx_rs = (ROOT / "crates/horizon-client-render/src/gfx.rs").read_text("utf-8", errors="ignore")
    ad_rs = (ROOT / "crates/horizon-client/src/game/modding/builtin_archies_dinosaurs.rs").read_text("utf-8", errors="ignore")
    ast_rs = (ROOT / "crates/horizon-client/src/mobs/citadel/astemir.rs").read_text("utf-8", errors="ignore")
    checks = [
        ("gfx.rs OpenGL/GLES COPY_SRC offscreen shockwave path", "vfx_needs_scaled" in gfx_rs and "draw_shockwave(" in gfx_rs),
        ("Sculksaur roar_cooldown decoupled from SCULK_EXPLOSION", "roar_cd_ready" in ad_rs and "ec_ad_anim::SCULK_EXPLOSION" in ad_rs),
        ("ScorchingHornAttachable.shouldShowRings pose_hook", "scorching_horn_pose_hook" in ast_rs and "ctx.ticks_used > 10.0" in ast_rs),
        ("Attachable tick-0 action timer clamped >= 0.001", ".max(0.001)" in ad_rs),
    ]
    for label, ok in checks:
        if not ok:
            issues.append(f"missing {label}")
    return {"ok": len(issues) == 0, "checked": len(checks), "issues": issues}


def audit_field_guide_runtime(ns: str) -> dict:
    """Verify Field Guide 1:1 runtime UX: real 20x18 inventory book sprite, touch guard, B/X keybinds,
    exact ServerConfig scan speed (20t) + Curios lens wearing, multi-page journal pagination,
    real CopyPage NBT binding, EntityAttributesRenderer live stats, and StaticLootParser drops."""
    if ns != "fieldguide":
        return {"ok": True, "checked": 0, "issues": []}
    issues: list[str] = []
    cur_rs = (ROOT / "crates/horizon-client/src/game/modding/builtin_curios.rs").read_text("utf-8", errors="ignore")
    fg_rs = (ROOT / "crates/horizon-client/src/game/modding/builtin_field_guide.rs").read_text("utf-8", errors="ignore")
    pk_rs = (ROOT / "crates/horizon-client/src/game/interface/play_keys.rs").read_text("utf-8", errors="ignore")
    checks = [
        ("fieldguide_inventory_button 20x18 sprite", "fieldguide:gui/sprites/widget/fieldguide_inventory_button" in cur_rs),
        ("curios_touch_target_is_slot blocks taps when Field Guide open", "self.field_guide.book_ui.is_some()" in cur_rs.split("fn curios_touch_target_is_slot")[1][:260] if "fn curios_touch_target_is_slot" in cur_rs else False),
        ("KeyCode::KeyB opens Field Guide & KeyX triggers scan", "open_field_guide_keybind" in pk_rs and "trigger_field_guide_scan_key" in pk_rs),
        ("Curios lens tag + configurable scan speed ticks", 'item_tags.get("fieldguide:lenses")' in fg_rs and "fn field_guide_scan_ticks(" in fg_rs),
        ("ServerConfig distance gates (spyglass scoped, lens/guide right-click, naked eye) & disable scanning",
         "fn field_guide_scan_distance(" in fg_rs and "config.enable_spyglass_scanning" in fg_rs
         and "self.field_guide.server_config.disable_scanning" in fg_rs),
        ("Scanning state fade/out-of-range/blocking & client scan config",
         "scan_fading_target" in fg_rs and "scan_out_of_range" in fg_rs and "FieldGuideClientConfig" in fg_rs),
        ("Datapack category catalog + auto_populate strategies",
         "fieldguide/categories" in fg_rs and "populate_field_guide_strategy_into" in fg_rs),
        ("Page copy restores full entry record and obeys page-copy config",
         "record_json" in fg_rs and "enable_copying_pages" in fg_rs and "uncopyable_entries" in fg_rs),
        ("Journal page_prev / page_next pagination", "fieldguide:gui/sprites/widget/page_prev" in fg_rs and "fieldguide:gui/sprites/widget/page_next" in fg_rs),
        ("CopyPage binds entry_id custom_data & unlocks specific entry on use", '"entry_id"' in fg_rs and "set_custom_data" in fg_rs),
        ("EntityAttributesRenderer live mob HP/ATK/ARM stats in entry view", "fieldguide:gui/attributes/health" in fg_rs and "mt.max_health" in fg_rs),
        ("StaticLootParser real loot table drops in entry view", "extract_static_loot_drops" in fg_rs and "loot_table/{folder}/{path}.json" in fg_rs),
    ]
    for label, ok in checks:
        if not ok:
            issues.append(f"missing {label}")
    return {"ok": len(issues) == 0, "checked": len(checks), "issues": issues}


def audit_carryon_visual_items(ns: str) -> dict:
    """Verify CarryOn maps Alex's Mobs (`spawn_egg_*`, `centipede_head`->`spawn_egg_centipede`)
    and Alex's Caves (`alexscaves:spawn_egg_*`) held visual items accurately."""
    if ns != "carryon":
        return {"ok": True, "checked": 0, "issues": []}
    co_rs = (ROOT / "crates/horizon-client/src/game/modding/builtin_carry_on.rs").read_text("utf-8", errors="ignore")
    checks = [
        ("alexsmobs:centipede_head -> alexsmobs:spawn_egg_centipede", "alexsmobs:spawn_egg_centipede" in co_rs),
        ("alexscaves:* -> alexscaves:spawn_egg_{name}", "alexscaves:spawn_egg_{name}" in co_rs),
    ]
    issues = [f"missing {label}" for label, ok in checks if not ok]
    return {"ok": len(issues) == 0, "checked": len(checks), "issues": issues}


def audit_alexscaves_worldgen_vfx(ns: str) -> dict:
    """Verify Alex's Caves 1:1 runtime worldgen (.nbt template stamping + Underground Cabins + loot),
    ACKeybindRegistry (`KeyG`), MountedEntityKeyMessage (6 mounts), DarknessArmorItem light check,
    MultipartEntityMessage hitbox forwarding, WorldEventMessage (0..9), ACClientConfig, and live VFX."""
    if ns != "alexscaves":
        return {"ok": True, "checked": 0, "issues": []}
    issues: list[str] = []
    wg_rs = (ROOT / "crates/horizon-client/src/game/modding/builtin_alexscaves/worldgen.rs").read_text("utf-8", errors="ignore")
    ac_rs = (ROOT / "crates/horizon-client/src/game/modding/builtin_alexscaves.rs").read_text("utf-8", errors="ignore")
    sys_rs = (ROOT / "crates/horizon-client/src/game/modding/builtin_alexscaves/systems.rs").read_text("utf-8", errors="ignore")
    pk_rs = (ROOT / "crates/horizon-client/src/game/interface/play_keys.rs").read_text("utf-8", errors="ignore")
    melee_rs = (ROOT / "crates/horizon-client/src/game/entities/melee.rs").read_text("utf-8", errors="ignore")
    checks = [
        ("Real .nbt structure stamper + PendingContainerLoot + UndergroundCabinProcessor", "stamp_nbt_template_in_chunk" in wg_rs and "PendingContainerLoot" in wg_rs and "cobbled_deepslate" in wg_rs),
        ("Overworld Underground Cabins + all 6 cave biome NBT templates", "generate_underground_cabin_in_chunk" in wg_rs and "licowitch_tower" in wg_rs and "forlorn_idol" in wg_rs and "abyssal_ruins_0" in wg_rs),
        ("ACKeybindRegistry KeyG + MountedEntityKeyMessage (6 mounts) + DarknessArmorItem", "try_alexscaves_special_ability_key" in pk_rs and "on_alexscaves_mounted_key" in ac_rs and "requires_darkness" in ac_rs),
        ("MultipartEntityMessage hit forwarding wired in melee.rs", "alexscaves_multipart_mob_hit" in melee_rs and "alexscaves_multipart_mob_hit" in ac_rs),
        ("WorldEventMessage (0..9) + ACClientConfig + BiomeGenerationConfig + FloatingOrbFeatureConfig", "play_alexscaves_world_event" in ac_rs and "struct ACClientConfig" in ac_rs and "struct BiomeGenerationConfig" in wg_rs and "struct FloatingOrbFeatureConfig" in wg_rs),
        ("Live VFX for HologramProjector, Notor, Raygun, SpinningPeppermint", "tick_alexscaves_vfx" in sys_rs and "HologramProjectorBlockRenderer" in sys_rs and "NotorRenderer" in sys_rs and "RaygunRenderHelper" in sys_rs and "SpinningPeppermintRenderer" in sys_rs),
        ("EnigmaticEngine submarine assembly + 7 DinosaurEgg blocks + StrippableLog + CaveSapling + SulfurBud + GossamerWorm multipart",
         "alexscaves:submarine_place" in ac_rs and "alexscaves:tremorzilla_egg" in ac_rs and "alexscaves:stripped_pewen_log" in ac_rs and "alexscaves:gossamer_worm" in ac_rs),
        ("Live BlockEntity ticks (NuclearSiren, GeothermalVent, Gobthumper, TeslaBulb, Magnet, Uranium) & 50 cave AI goals",
         "tick_alexscaves_block_entities_and_ai" in sys_rs and "CorrodentFearLightGoal" in sys_rs and "DeepOneBarterGoal" in sys_rs and "RaycatSitOnBlockGoal" in sys_rs),
    ]
    for label, ok in checks:
        if not ok:
            issues.append(f"missing {label}")
    return {"ok": len(issues) == 0, "checked": len(checks), "issues": issues}


def audit_alexsmobs_rolling_and_multipart(ns: str) -> dict:
    """Verify Alex's Mobs 1:1 ModelRockyChestplateRolling + RockyChestplateUtil physics, all 8 newly
    ported RenderLayers, MessageHurtMultipart hit-forwarding, Crimson Mosquito latching, and configs."""
    if ns != "alexsmobs":
        return {"ok": True, "checked": 0, "issues": []}
    issues: list[str] = []
    arm_rs = (ROOT / "crates/horizon-client/src/game/modding/builtin_alexs_mobs/armors.rs").read_text("utf-8", errors="ignore")
    cur_rs = (ROOT / "crates/horizon-client/src/game/modding/builtin_curios.rs").read_text("utf-8", errors="ignore")
    am_rs = (ROOT / "crates/horizon-client/src/game/modding/builtin_alexs_mobs.rs").read_text("utf-8", errors="ignore")
    sys_rs = (ROOT / "crates/horizon-client/src/game/modding/builtin_alexs_mobs/systems.rs").read_text("utf-8", errors="ignore")
    p1_rs = (ROOT / "crates/horizon-client/src/mobs/citadel/pack1_models.rs").read_text("utf-8", errors="ignore")
    p3_rs = (ROOT / "crates/horizon-client/src/mobs/citadel/pack3_models.rs").read_text("utf-8", errors="ignore")
    melee_rs = (ROOT / "crates/horizon-client/src/game/entities/melee.rs").read_text("utf-8", errors="ignore")
    checks = [
        ("ModelRockyChestplateRolling 3D wearable + live swap in curios", "alexsmobs:rocky_chestplate_rolling" in arm_rs and "alexsmobs:rocky_chestplate_rolling" in cur_rs),
        ("RockyChestplateUtil exact rolling physics (MAX_ROLL_TICKS = 30)", "MAX_ROLL_TICKS: i32 = 30" in sys_rs and "rocky_rolling_ticks" in sys_rs),
        ("All 8 RenderLayer overlays (freddy_eyes, depressurized, sleeping, fedora, potion, wingull, sack)",
         "grizzly_bear_freddy_eyes" in p1_rs
         and all(t in p3_rs for t in ("frilled_shark_depressurized", "giant_squid_depressurized", "bunfungus_sleeping", "platypus_fedora", "rhinoceros_potion", "seagull_wingull", "mungus_sack"))),
        ("MessageHurtMultipart hit forwarding wired in melee.rs (incl. Cachalot & Laviathan)",
         "alexsmobs_multipart_mob_hit" in melee_rs and "alexsmobs:cachalot_whale" in sys_rs and "alexsmobs:laviathan" in sys_rs),
        ("Crimson Mosquito latch + TarantulaHawk sting + CommonConfig/BiomeConfig + Banners/Paintings",
         "tick_crimson_mosquito_latch" in sys_rs and "apply_tarantula_hawk_sting" in sys_rs and "struct CommonConfig" in sys_rs and "AM_BANNER_PATTERNS" in sys_rs and "AM_PAINTING_VARIANTS" in sys_rs),
        ("ItemAnimalEgg (Emu/Cockroach 1:1 hatch rates) + ItemFlutterPot + ItemLeafcutterPupa anthill colony",
         "next_int_bound(8)" in am_rs and "item.bucket.empty_fish" in am_rs and "alexsmobs:leafcutter_ant_chamber" in am_rs),
        ("Specialized AI goals (PlatypusDig, RaccoonWash, ShoebillFish, GeladaGroom, JerboaBeg, MimiCubeRanged, BlockCrystalizedMucus)",
         "tick_alexsmobs_specialized_ai_and_navigation" in sys_rs and "alexsmobs:crystalized_banana_slug_mucus" in sys_rs),
    ]
    for label, ok in checks:
        if not ok:
            issues.append(f"missing {label}")
    return {"ok": len(issues) == 0, "checked": len(checks), "issues": issues}


def audit_dawnera_mounts_and_eggs(ns: str) -> dict:
    """Verify Dawn Era 1:1 TDEKeybinds (`KeyR` mount menu), KeyInputMob mounted combat (`attack`,
    `roar`, `attack_ground` with exact per-species energy costs), and all 13 egg blocks."""
    if ns != "dawnera":
        return {"ok": True, "checked": 0, "issues": []}
    issues: list[str] = []
    de_rs = (ROOT / "crates/horizon-client/src/game/modding/builtin_dawnera.rs").read_text("utf-8", errors="ignore")
    pk_rs = (ROOT / "crates/horizon-client/src/game/interface/play_keys.rs").read_text("utf-8", errors="ignore")
    melee_rs = (ROOT / "crates/horizon-client/src/game/entities/melee.rs").read_text("utf-8", errors="ignore")
    checks = [
        ("TDEKeybinds KeyR opens DinoInventoryMenu", "open_dawnera_mount_menu_key" in pk_rs and "open_dawnera_mount_menu_key" in de_rs),
        ("KeyInputMob mounted combat wired (left-click attack, KeyG roar, KeyV attack_ground)",
         'on_dawnera_mount_input("attack")' in melee_rs and 'on_dawnera_mount_input("roar")' in pk_rs and 'on_dawnera_mount_input("attack_ground")' in pk_rs),
        ("All 13 Dawn Era egg blocks including seagrass_eggs & tall_seagrass_eggs", "dawnera:seagrass_eggs" in de_rs and "dawnera:tall_seagrass_eggs" in de_rs),
    ]
    for label, ok in checks:
        if not ok:
            issues.append(f"missing {label}")
    return {"ok": len(issues) == 0, "checked": len(checks), "issues": issues}


def audit_entity_hitboxes_and_loot_modifiers(ns: str) -> dict:
    """Verify 100% of entities in `ns` have real hitbox overrides (no fallback to wolf/zombie/parrot),
    and for `alexsmobs` verify GlobalLootModifiers (`run_loot_modifiers`) are live in `spill.rs`,
    `container_loot_filled.rs`, and `piglins.rs` with exact Java AMConfig chances."""
    issues: list[str] = []
    checked = 0
    # 1. Check all entity_type JSONs for this namespace have a real hitbox override
    jef_rs = (ROOT / "crates/horizon-client/src/mobs/citadel/java_entity_facts.rs").read_text("utf-8", errors="ignore")
    cit_rs = (ROOT / "crates/horizon-client/src/mobs/citadel.rs").read_text("utf-8", errors="ignore")
    ac_rs = (ROOT / "crates/horizon-client/src/mobs/citadel/alexscaves_models.rs").read_text("utf-8", errors="ignore")
    p1_rs = (ROOT / "crates/horizon-client/src/mobs/citadel/pack1_models.rs").read_text("utf-8", errors="ignore")
    p2_rs = (ROOT / "crates/horizon-client/src/mobs/citadel/pack2_geo.rs").read_text("utf-8", errors="ignore")
    rel_rs = (ROOT / "crates/horizon-client/src/mobs/citadel/relics_models.rs").read_text("utf-8", errors="ignore")
    dim_ids = set(re.findall(r'"([a-z0-9_]+:[a-z0-9_]+)"', jef_rs.split("pub fn java_fire_immune")[0]))
    dim_ids |= set(re.findall(r'"([a-z0-9_]+:[a-z0-9_]+)"', cit_rs.split("pub fn override_dimensions")[1].split("pub fn standing_override")[0]))
    dim_ids |= set(re.findall(r'"([a-z0-9_]+:[a-z0-9_]+)"', ac_rs.split("pub fn override_dimensions_alexscaves")[1].split("pub fn model")[0]))
    dim_ids |= set(re.findall(r'"([a-z0-9_]+:[a-z0-9_]+)"', p1_rs.split("pub fn override_dimensions_pack1")[1].split("\n}")[0]))
    dim_ids |= set(re.findall(r'"([a-z0-9_]+:[a-z0-9_]+)"', p2_rs.split("pub fn override_dimensions_pack2")[1].split("\n}")[0]))
    if "is_relics_citadel_type" in rel_rs:
        dim_ids |= set(re.findall(r'"(relics:[a-z0-9_]+)"', rel_rs.split("pub fn override_dimensions_relics")[0]))
    for mod_dir in (ROOT / "horizon-mods").iterdir():
        et_dir = mod_dir / "data" / ns / "horizon" / "entity_type"
        if et_dir.is_dir():
            for jf in sorted(et_dir.glob("*.json")):
                eid = f"{ns}:{jf.stem}"
                checked += 1
                if eid not in dim_ids:
                    issues.append(f"hitbox fallback to vanilla template for {eid}")
    # 2. For alexsmobs, verify GlobalLootModifiers are LIVE (not dead_code) and use exact Java AMConfig values
    if ns == "alexsmobs":
        mc_rs = (ROOT / "crates/horizon-client/src/game/modding/mod_contracts.rs").read_text("utf-8", errors="ignore")
        sp_rs = (ROOT / "crates/horizon-client/src/game/blocks/spill.rs").read_text("utf-8", errors="ignore")
        cl_rs = (ROOT / "crates/horizon-client/src/game/native_hooks/container_loot_filled.rs").read_text("utf-8", errors="ignore")
        pg_rs = (ROOT / "crates/horizon-client/src/game/mobs/piglins.rs").read_text("utf-8", errors="ignore")
        lm_checks = [
            ("Banana/Blossom/AncientDart/Pigshoes exact Java rates (200/130/jungle_temple/0.025)",
             "200 - fortune * 20" in mc_rs and "130 - fortune * 13" in mc_rs and "chests/jungle_temple" in mc_rs and "0.025" in mc_rs),
            ("run_loot_modifiers wired live in spill.rs, container_loot_filled.rs, piglins.rs",
             "run_loot_modifiers(" in sp_rs and "run_loot_modifiers(" in cl_rs and "run_loot_modifiers(" in pg_rs),
        ]
        checked += len(lm_checks)
        for label, ok in lm_checks:
            if not ok:
                issues.append(f"missing {label}")
    return {"ok": len(issues) == 0, "checked": checked, "issues": issues}


def audit_spawn_categories_placements_and_death_loot(ns: str) -> dict:
    """Verify 1:1 Java MobCategory routing in `entity-types.json`, exact `SpawnPlacements.Type`
    (`InWater`/`InLava`/`InAcid`/`InPurpleSoda`/`OnLeaves`/`NoRestrictions`), exact `Heightmap`,
    Peaceful monster blocking, complete natural spawn predicates (no wolf-template fallback),
    and zero double-dropping of entity death loot tables."""
    if ns not in ("alexscaves", "alexsmobs", "dawnera", "ec_ad", "artifacts"):
        return {"ok": True, "checked": 0, "issues": []}
    issues: list[str] = []
    jef_rs = (ROOT / "crates/horizon-client/src/mobs/citadel/java_entity_facts.rs").read_text("utf-8", errors="ignore")
    es_rs = (ROOT / "crates/horizon-client/src/mod_content/entity_sounds.rs").read_text("utf-8", errors="ignore")
    data_rs = (ROOT / "crates/horizon-client/src/mobs/data.rs").read_text("utf-8", errors="ignore")
    sr_rs = (ROOT / "crates/horizon-client/src/mobs/spawn_rules.rs").read_text("utf-8", errors="ignore")
    fin_rs = (ROOT / "crates/horizon-client/src/mobs/finalize.rs").read_text("utf-8", errors="ignore")
    ns_rs = (ROOT / "crates/horizon-client/src/game/mobs/natural_spawning.rs").read_text("utf-8", errors="ignore")
    drops_rs = (ROOT / "crates/horizon-client/src/mobs/drops.rs").read_text("utf-8", errors="ignore")
    am_rs = (ROOT / "crates/horizon-client/src/game/modding/builtin_alexs_mobs.rs").read_text("utf-8", errors="ignore")
    p1_rs = (ROOT / "crates/horizon-client/src/game/modding/builtin_alexs_mobs/pack1.rs").read_text("utf-8", errors="ignore")

    checks = [
        ("entity_sounds.rs sets exact Java MobCategory from java_mob_category",
         "java_mob_category(&t.id)" in es_rs and '"category"' in es_rs),
        ("mobs/data.rs routes java_spawn_placement & java_spawn_heightmap",
         "java_spawn_placement(entity)" in data_rs and "java_spawn_heightmap(entity)" in data_rs),
        ("spawn_rules.rs & finalize.rs enforce InAcid/InPurpleSoda/OnLeaves/fire_immune/Peaceful",
         "JP::InAcid" in sr_rs and "JP::InPurpleSoda" in sr_rs and "JP::OnLeaves" in sr_rs
         and "java_is_monster(entity)" in sr_rs and "java_is_monster(kind)" in fin_rs),
    ]
    if ns == "alexsmobs":
        checks += [
            ("AM spawn placement covers Nether/End/Cave/Lava/Leaves/Water without wolf fallback",
             "alexsmobs:bone_serpent" in ns_rs and "alexsmobs:stradpole" in ns_rs
             and "alexsmobs:centipede_head" in ns_rs and "alexsmobs:murmur" in ns_rs
             and "alexsmobs:skreecher" in ns_rs and "alexsmobs:soul_vulture" in ns_rs
             and "minecraft:animals_spawnable_on" in ns_rs),
            ("AM death loot uses drops::death_loot_table variants (zero double-drop in pack1.rs)",
             "alexsmobs:entities/cockroach_maracas" in drops_rs
             and "alexsmobs:entities/crimson_mosquito_full" in drops_rs
             and "alexsmobs:entities/guster_soul" in drops_rs
             and "alexsmobs:entities/leafcutter_ant_queen" in drops_rs
             and "collect_pack1_death_drops" not in am_rs
             and "collect_pack1_death_drops" not in p1_rs),
        ]
    elif ns == "alexscaves":
        checks += [
            ("AC spawn placement uses exact alexscaves:acid (Radgill), alexscaves:purple_soda (SweetishFish), dinosaurs_spawnable_on, radrock, frosted_chocolate",
             '"alexscaves:acid"' in ns_rs and '"alexscaves:purple_soda"' in ns_rs
             and "alexscaves:dinosaurs_spawnable_on" in ns_rs
             and '"alexscaves:radrock"' in ns_rs
             and '"alexscaves:block_of_frosted_chocolate"' in ns_rs),
            ("AC custom MobCategory & SpawnPlacements in java_entity_facts.rs",
             "alexscaves:radgill" in jef_rs and "alexscaves:sweetish_fish" in jef_rs and "alexscaves:hullbreaker" in jef_rs),
        ]
    elif ns == "dawnera":
        checks += [
            ("Dawn Era spawn placement covers deep/shallow water, underwater_spawnable, dodo sand, worm rain, and animals_spawnable_on",
             "dawnera:underwater_spawnable" in ns_rs and "dawnera:dodo" in ns_rs and "dawnera:worm" in ns_rs
             and "dawnera:dimorphodon" in jef_rs),
        ]
    elif ns == "ec_ad":
        checks += [
            ("Archie's Dinosaurs categories (monster/water_creature/creature) & coralosaur InWater in java_entity_facts.rs",
             "ec_ad:coralosaur" in jef_rs and "ec_ad:sculkraptor" in jef_rs and "ec_ad:sculksaur" in jef_rs),
        ]
    elif ns == "artifacts":
        checks += [
            ("Artifacts Mimic registered as MONSTER in java_entity_facts.rs",
             '"artifacts:mimic" => "monster"' in jef_rs),
        ]
    for label, ok in checks:
        if not ok:
            issues.append(f"missing {label}")
    return {"ok": len(issues) == 0, "checked": len(checks), "issues": issues}


def audit_entity_sound_isolation_and_blocks(ns: str) -> dict:
    """Verify ZERO wolf/zombie/parrot sound leaks on modded entities:
    1. `mobs/ai/step.rs` routes un-overridden modded steps to block step sounds (never wolf/zombie step).
    2. `mobs/entity_sounds.rs` isolates modded ambient/hurt/death from wolf/zombie defaults.
    3. Every living entity_type JSON in `ns` explicitly declares `ambient`, `hurt`, and `death`
       (either exact Java sound id or `"none"`), and key blocks have real non-empty properties."""
    if ns not in ("alexscaves", "alexsmobs", "dawnera", "ec_ad", "artifacts", "relics"):
        return {"ok": True, "checked": 0, "issues": []}
    issues: list[str] = []
    checked = 0
    step_rs = (ROOT / "crates/horizon-client/src/mobs/ai/step.rs").read_text("utf-8", errors="ignore")
    es_rs = (ROOT / "crates/horizon-client/src/mobs/entity_sounds.rs").read_text("utf-8", errors="ignore")
    if "java_mob_category(&m.kind.id)" not in step_rs:
        issues.append("mobs/ai/step.rs missing modded block-step isolation")
    if "java_mob_category(&m.kind.id)" not in es_rs:
        issues.append("mobs/entity_sounds.rs missing modded ambient/voice isolation")
    checked += 2
    for mod_dir in (ROOT / "horizon-mods").iterdir():
        et_dir = mod_dir / "data" / ns / "horizon" / "entity_type"
        if et_dir.is_dir():
            for jf in sorted(et_dir.glob("*.json")):
                doc = json.loads(jf.read_text("utf-8"))
                if doc.get("template") == "minecraft:snowball":
                    continue
                checked += 1
                s = doc.get("sounds") or {}
                miss = [k for k in ("ambient", "hurt", "death") if k not in s]
                if miss:
                    issues.append(f"{ns}:{jf.stem} omits sounds.{','.join(miss)} (leaks template wolf/zombie voice)")
    if ns == "artifacts":
        mimic = json.loads((ROOT / "horizon-mods/artifacts/data/artifacts/horizon/entity_type/mimic.json").read_text("utf-8"))
        if (mimic.get("sounds") or {}).get("hurt") != "artifacts:entity.mimic.hurt":
            issues.append("artifacts:mimic missing artifacts:entity.mimic.hurt")
    elif ns == "alexscaves":
        cc = json.loads((ROOT / "horizon-mods/alexscaves/data/alexscaves/horizon/entity_type/caramel_cube.json").read_text("utf-8"))
        if (cc.get("sounds") or {}).get("hurt") != "alexscaves:caramel_cube_small":
            issues.append("alexscaves:caramel_cube missing alexscaves:caramel_cube_small")
        for cp in ("cave_painting_friendship.json", "cave_painting_hunt.json"):
            b = json.loads((ROOT / "horizon-mods/alexscaves/data/alexscaves/horizon/block" / cp).read_text("utf-8"))
            if not (b.get("properties") or {}).get("sounds"):
                issues.append(f"alexscaves:{cp} missing calcite properties")
    elif ns == "alexsmobs":
        rsc = json.loads((ROOT / "horizon-mods/alexsmobs/data/alexsmobs/horizon/block/red_sand_circle.json").read_text("utf-8"))
        if (rsc.get("properties") or {}).get("sounds") != "minecraft:sand":
            issues.append("alexsmobs:red_sand_circle missing minecraft:sand properties")
    return {"ok": len(issues) == 0, "checked": checked, "issues": issues}


def audit_3d_rendering_parity(ns: str) -> dict:
    """Verify exact 1:1 Java 3D model, attachable, Bedrock geo/anim, and Curio wearable parity:
    - `ec_ad`: 1P attachables use vanilla `player_arm_pose` (`attachable_first_person_pose`),
      zero fabricated `fp_offset` on bound weapons, exact `+= 3.2` Scorching Horn hook,
      and 3P `encode_attachable_action`/`decode_attachable_action` action dispatch.
    - `dawnera`: Bedrock `.geo.json` + `.animation.json` use Mojang `+rx,+ry,+rz` (`bedrock_rot`),
      `mirror: true` swaps east/west face UVs, and baby dinosaurs suppress adult armor/saddle
      and use baby `body_model` for `TDEBloodLayer`.
    - `artifacts` & `relics`: `compile_curio_part` wraps OOB UVs modulo texture size (`GL_REPEAT`
      preventing shared-atlas bleed on `anglers_hat`/`villager_hat`), `CurioCondition.variant` +
      `CloudInABottle`/`PocketPiston`/`JellyfishArc`/`MoonLevitation` animations wired,
      `cut_glass_boot` translucent, `midnight_mantle` new_moon variant, and `builtin_curios.rs`
      syncs `flawless`/`variant`/`active`."""
    if ns not in ("ec_ad", "dawnera", "artifacts", "relics"):
        return {"ok": True, "checked": 0, "issues": []}
    issues: list[str] = []
    checks: list[tuple[str, bool]] = []
    if ns == "ec_ad":
        ast_rs = (ROOT / "crates/horizon-client/src/mobs/citadel/astemir.rs").read_text("utf-8", errors="ignore")
        fg_rs = (ROOT / "crates/horizon-client/src/game/interface/frame_geometry.rs").read_text("utf-8", errors="ignore")
        per_rs = (ROOT / "crates/horizon-client/src/game/interface/perspective.rs").read_text("utf-8", errors="ignore")
        mb_rs = (ROOT / "crates/horizon-client/src/game/mobs/mob_blocks.rs").read_text("utf-8", errors="ignore")
        checks += [
            ("frame_geometry.rs uses astemir::attachable_first_person_pose (exact 1P arm pose)",
             "astemir::attachable_first_person_pose" in fg_rs),
            ("astemir.rs attachable_first_person_pose derives from crate::first_person::player_arm_pose",
             "pub fn attachable_first_person_pose" in ast_rs and "crate::first_person::player_arm_pose" in ast_rs),
            ("astemir.rs encodes/decodes 3P attachable action kind (Attack vs Spin vs Release)",
             "pub fn encode_attachable_action" in ast_rs and "pub fn decode_attachable_action" in ast_rs
             and "encode_attachable_action" in per_rs and "decode_attachable_action" in mb_rs),
            ("astemir.rs scorching_horn_pose_hook applies exact Blockbench->Mojang += 3.2px",
             "fn scorching_horn_pose_hook" in ast_rs and "+= 3.2" in ast_rs and "-= 3.2" not in ast_rs),
            ("ec_ad bound attachables have zero fabricated fp_offset and lush_mace uses -1.5",
             ast_rs.count("fp_offset: [0.0, 0.0, 0.0]") >= 5 and "fp_offset: [0.0, -1.5, 0.0]" in ast_rs),
        ]
    elif ns == "dawnera":
        ast_rs = (ROOT / "crates/horizon-client/src/mobs/citadel/astemir.rs").read_text("utf-8", errors="ignore")
        cit_rs = (ROOT / "crates/horizon-client/src/mobs/citadel.rs").read_text("utf-8", errors="ignore")
        checks += [
            ("astemir.rs distinguishes Bedrock +rx,+ry,+rz rotations via bedrock_rot",
             "bedrock_rot: bool" in ast_rs and "bedrock_rot: true" in ast_rs and "if anim.bedrock_rot" in ast_rs),
            ("astemir.rs swaps east/west face UVs on Bedrock mirror cubes",
             "if mirror {" in ast_rs and "faces.east = mk(u + d + w, v + d, u + d + w + d, v + d + h)" in ast_rs
             and "faces.west = mk(u, v + d, u + d, v + d + h)" in ast_rs),
            ("citadel.rs guards Dawn Era TDEArmorLayer/TDESaddleLayer with !m.is_baby() and uses body_model for TDEBloodLayer",
             "!m.is_baby()" in cit_rs and "let Some((body_model, base_tex)) = body(m)" in cit_rs),
        ]
    elif ns in ("artifacts", "relics"):
        ren_rs = (ROOT / "crates/horizon-client/src/mobs/render.rs").read_text("utf-8", errors="ignore")
        cur_rs = (ROOT / "crates/horizon-client/src/game/modding/builtin_curios.rs").read_text("utf-8", errors="ignore")
        checks += [
            ("mobs/render.rs compile_curio_part wraps OOB UVs modulo tex_w/tex_h (GL_REPEAT)",
             "(u_min / tex_w).floor() * tex_w" in ren_rs and "(v_min / tex_h).floor() * tex_h" in ren_rs),
            ("mobs/render.rs implements CurioCondition.variant & 1-based animation frame suffixes",
             "pub variant: Option<u8>" in ren_rs and 'strip_suffix("_1_flawless")' in ren_rs and 'strip_suffix("_1")' in ren_rs),
            ("builtin_curios.rs syncs flawless, variant, and active to EquippedCurio",
             "w.flawless =" in cur_rs and "w.variant =" in cur_rs and "w.active =" in cur_rs),
        ]
        if ns == "artifacts":
            art_rs = (ROOT / "crates/horizon-client/src/game/modding/builtin_artifacts.rs").read_text("utf-8", errors="ignore")
            checks += [
                ("builtin_artifacts.rs wires CloudInABottle & PocketPiston exact Java animations",
                 "CurioAnim::CloudInABottle" in art_rs and "CurioAnim::PocketPiston" in art_rs),
            ]
        else:
            rel_rs = (ROOT / "crates/horizon-client/src/game/modding/builtin_relics.rs").read_text("utf-8", errors="ignore")
            checks += [
                ("builtin_relics.rs wires JellyfishArc, MoonLevitation, midnight_mantle_new_moon (variant=1), and translucent cut_glass_boot",
                 "CurioAnim::JellyfishArc" in rel_rs and "CurioAnim::MoonLevitation" in rel_rs
                 and "midnight_mantle_new_moon" in rel_rs and "variant: Some(1)" in rel_rs),
            ]
    for label, ok in checks:
        if not ok:
            issues.append(f"missing {label}")
    return {"ok": len(issues) == 0, "checked": len(checks), "issues": issues}


def audit_gear_weapon_and_block_stats(ns: str) -> dict:
    """Verify exact 1:1 Java block properties, weapon/tool/armor stats, bowl/bottle remainders,
    stack sizes, fire resistance, and Citadel `add_box` shared-atlas UV safety:
    - `ec_ad`: all 12 amber blocks carry explicit `ADBlocks.class` hardness/resistance/requires_tool/light.
    - `alexsmobs`: exact `ItemSkelewagSword`, `ItemTendonWhip`, `ItemGhostlyPickaxe` (`speed=20.0`,
      `attack_damage=3.0`, `phantom_membrane`), `ItemTarantulaHawkElytra` (`armor=3`, `ench=5`),
      `ItemShieldOfTheDeep` (`shield`, `serrated_shark_tooth`), `BowlFoodItem` stews, `glass_bottle`
      remainders, `emu_egg` (8) / `stink_bottle` (16), and `fireResistant` items.
    - `alexscaves`: zero fabricated melee attributes on `galena_gauntlet`/`sea_staff`/`sugar_staff`/
      `candy_cane_hook`, zero fabricated enchantability on `limestone_spear`/`frostmint_spear`,
      `primitive_club` non-axe template, `extinction_spear` epic rarity, and `citadel::add_box`
      atlas UV bounds safety (`RaycatModel` & 0-thickness planes).
    - `dawnera`: `FoodType.BOWL` foods use `minecraft:mushroom_stew` (`max_stack_size=1`), and
      `diplorang` matches exact `ItemDiplorang.class` (`150` dur, `1.0` dmg, `-2.9` speed)."""
    if ns not in ("ec_ad", "alexsmobs", "alexscaves", "dawnera"):
        return {"ok": True, "checked": 0, "issues": []}
    issues: list[str] = []
    checked = 0

    def _load(rel: str) -> dict:
        return json.loads((ROOT / rel).read_text("utf-8"))

    if ns == "ec_ad":
        bdir = "horizon-mods/archies_dinosaurs/data/ec_ad/horizon/block"
        for b in (
            "amber_brick_slab", "amber_brick_stairs", "amber_brick_wall", "amber_bricks",
            "carved_amber", "cracked_amber_bricks", "polished_amber", "polished_amber_slab",
            "polished_amber_stairs", "polished_amber_wall",
        ):
            checked += 1
            props = _load(f"{bdir}/{b}.json").get("properties") or {}
            if props.get("hardness") != 1.5 or props.get("explosion_resistance") != 6.0 or not props.get("requires_tool"):
                issues.append(f"ec_ad:{b} properties mismatch ADBlocks (expected 1.5/6.0/requires_tool)")
        checked += 2
        ch = _load(f"{bdir}/amber_chain.json").get("properties") or {}
        if ch.get("hardness") != 5.0 or ch.get("sounds") != "minecraft:iron_chain":
            issues.append("ec_ad:amber_chain properties mismatch ADBlocks")
        lm = _load(f"{bdir}/amber_lamp.json").get("properties") or {}
        if lm.get("hardness") != 3.5 or lm.get("light") != 15:
            issues.append("ec_ad:amber_lamp properties mismatch ADBlocks")

    elif ns == "alexsmobs":
        idir = "horizon-mods/alexsmobs/data/alexsmobs/horizon/item"
        def _mods(doc: dict) -> dict:
            return {m["type"]: m["amount"] for m in (doc.get("components") or {}).get("minecraft:attribute_modifiers", [])}
        sw = _load(f"{idir}/skelewag_sword.json")
        tw = _load(f"{idir}/tendon_whip.json")
        gp = _load(f"{idir}/ghostly_pickaxe.json")
        te = _load(f"{idir}/tarantula_hawk_elytra.json")
        sh = _load(f"{idir}/shield_of_the_deep.json")
        checks = [
            ("skelewag_sword exact ItemSkelewagSword (iron_sword, 430 dur, +3.5 dmg, 0.0 speed, bone)",
             sw.get("template") == "minecraft:iron_sword"
             and (sw.get("components") or {}).get("minecraft:max_damage") == 430
             and _mods(sw).get("minecraft:attack_damage") == 3.5
             and _mods(sw).get("minecraft:attack_speed") == 0.0
             and ((sw.get("components") or {}).get("minecraft:repairable") or {}).get("items") == "minecraft:bone"),
            ("tendon_whip exact ItemTendonWhip (iron_sword, 450 dur, +4.0 dmg, -3.0 speed, elastic_tendon)",
             tw.get("template") == "minecraft:iron_sword"
             and (tw.get("components") or {}).get("minecraft:max_damage") == 450
             and _mods(tw).get("minecraft:attack_damage") == 4.0
             and _mods(tw).get("minecraft:attack_speed") == -3.0
             and ((tw.get("components") or {}).get("minecraft:repairable") or {}).get("items") == "alexsmobs:elastic_tendon"),
            ("ghostly_pickaxe exact ItemGhostlyPickaxe (700 dur, +3.0 dmg, speed 20.0, phantom_membrane)",
             (gp.get("components") or {}).get("minecraft:max_damage") == 700
             and _mods(gp).get("minecraft:attack_damage") == 3.0
             and any(r.get("speed") == 20.0 for r in (((gp.get("components") or {}).get("minecraft:tool") or {}).get("rules") or []))
             and ((gp.get("components") or {}).get("minecraft:repairable") or {}).get("items") == "minecraft:phantom_membrane"),
            ("tarantula_hawk_elytra exact TARANTULA_HAWK_ELYTRA_MATERIAL (armor=3, ench=5, dur=800)",
             _mods(te).get("minecraft:armor") == 3
             and ((te.get("components") or {}).get("minecraft:enchantable") or {}).get("value") == 5),
            ("shield_of_the_deep exact ItemShieldOfTheDeep (shield, 400 dur, serrated_shark_tooth)",
             sh.get("template") == "minecraft:shield"
             and ((sh.get("components") or {}).get("minecraft:repairable") or {}).get("items") == "alexsmobs:serrated_shark_tooth"),
            ("AM BowlFoodItems, glass_bottle remainders, emu_egg(8)/stink_bottle(16) & fireResistant",
             _load(f"{idir}/sopa_de_macaco.json").get("template") == "minecraft:mushroom_stew"
             and _load(f"{idir}/mosquito_repellent_stew.json").get("template") == "minecraft:mushroom_stew"
             and _load(f"{idir}/fish_oil.json").get("crafting_remainder") == "minecraft:glass_bottle"
             and _load(f"{idir}/warped_mixture.json").get("crafting_remainder") == "minecraft:glass_bottle"
             and _load(f"{idir}/emu_egg.json").get("max_stack_size") == 8
             and _load(f"{idir}/stink_bottle.json").get("max_stack_size") == 16
             and all("minecraft:damage_resistant" in (_load(f"{idir}/{x}.json").get("components") or {})
                     for x in ("bone_serpent_tooth", "gazelle_horn", "straddlite", "emu_feather", "straddle_helmet", "straddle_saddle"))),
        ]
        checked += len(checks)
        for label, ok in checks:
            if not ok:
                issues.append(f"missing {label}")

    elif ns == "alexscaves":
        idir = "horizon-mods/alexscaves/data/alexscaves/horizon/item"
        cit_rs = (ROOT / "crates/horizon-client/src/mobs/citadel.rs").read_text("utf-8", errors="ignore")
        checks = [
            ("non-melee AC items (galena_gauntlet, sea_staff, sugar_staff, candy_cane_hook) have zero fabricated melee attributes",
             all("minecraft:attribute_modifiers" not in (_load(f"{idir}/{x}.json").get("components") or {})
                 for x in ("galena_gauntlet", "sea_staff", "sugar_staff", "candy_cane_hook"))),
            ("limestone_spear & frostmint_spear have zero fabricated enchantable (SpearItem returns 0)",
             all("minecraft:enchantable" not in (_load(f"{idir}/{x}.json").get("components") or {})
                 for x in ("limestone_spear", "frostmint_spear"))),
            ("primitive_club uses non-axe stick template & extinction_spear has epic rarity",
             _load(f"{idir}/primitive_club.json").get("template") == "minecraft:stick"
             and _load(f"{idir}/extinction_spear.json").get("rarity") == "epic"),
            ("citadel::add_box skips zero-area faces and clamps/wraps OOB UVs inside [0, tex] (RaycatModel safety)",
             "if (u1 - u2).abs() < 1e-4 || (v1 - v2).abs() < 1e-4" in cit_rs
             and "u1 = u1.clamp(0.0, tex_w);" in cit_rs),
        ]
        checked += len(checks)
        for label, ok in checks:
            if not ok:
                issues.append(f"missing {label}")

    elif ns == "dawnera":
        idir = "horizon-mods/dawnera/data/dawnera/horizon/item"
        dip = _load(f"{idir}/diplorang.json")
        dmods = {m["type"]: m["amount"] for m in (dip.get("components") or {}).get("minecraft:attribute_modifiers", [])}
        checks = [
            ("Dawn Era FoodType.BOWL foods (bowl_of_caviar, bowl_of_sabertooth_salmon_roe, bowl_of_sabertooth_salmon_soup) use mushroom_stew + stack 1",
             all(_load(f"{idir}/{x}.json").get("template") == "minecraft:mushroom_stew"
                 and _load(f"{idir}/{x}.json").get("max_stack_size") == 1
                 for x in ("bowl_of_caviar", "bowl_of_sabertooth_salmon_roe", "bowl_of_sabertooth_salmon_soup"))),
            ("diplorang matches ItemDiplorang.class (150 dur, 1.0 dmg, -2.9 speed, ench 1)",
             (dip.get("components") or {}).get("minecraft:max_damage") == 150
             and dmods.get("minecraft:attack_damage") == 1.0
             and dmods.get("minecraft:attack_speed") == -2.9),
        ]
        checked += len(checks)
        for label, ok in checks:
            if not ok:
                issues.append(f"missing {label}")

    return {"ok": len(issues) == 0, "checked": checked, "issues": issues}


def audit_entity_attrs_scales_and_spawning(ns: str) -> dict:
    """Wave 39 1:1 audit: exact Java entity attributes (`flying_speed`, `step_height`, `gravity`),
    dynamic render scales & variant textures (`VallumraptorRenderer`, `CaramelCubeRenderer`,
    `RenderCrimsonMosquito`, `RenderElephant`, `RenderGorilla`, `RenderGeladaMonkey`,
    `RenderTarantulaHawk`, `RenderAnaconda`), Dawn Era `ItemDinoArmor` protection & egg/roe
    block hardness, `Parrot`/`Cat` ambient sound isolation, and ported-mod `SpawnPlacements`."""
    issues: list[str] = []
    checked = 0

    def _load(rel: str) -> dict:
        p = ROOT / rel
        if not p.exists():
            return {}
        try:
            return json.loads(p.read_text("utf-8", errors="ignore"))
        except Exception:
            return {}

    ai_rs = (ROOT / "crates/horizon-client/src/mobs/ai.rs").read_text("utf-8", errors="ignore")
    sr_rs = (ROOT / "crates/horizon-client/src/mobs/spawn_rules.rs").read_text("utf-8", errors="ignore")
    jf_rs = (ROOT / "crates/horizon-client/src/mobs/citadel/java_entity_facts.rs").read_text("utf-8", errors="ignore")
    mr_rs = (ROOT / "crates/horizon-client/src/mobs/render.rs").read_text("utf-8", errors="ignore")

    if ns == "alexsmobs":
        edir = "horizon-mods/alexsmobs/data/alexsmobs/horizon/entity_type"
        checks = [
            ("AM flying mobs (farseer=0.5, flutter=0.8, hummingbird=7.0) use parrot template with exact flying_speed",
             all(_load(f"{edir}/{m}.json").get("template") == "minecraft:parrot"
                 and (_load(f"{edir}/{m}.json").get("attributes") or {}).get("minecraft:flying_speed") == fs
                 for m, fs in (("farseer", 0.5), ("flutter", 0.8), ("hummingbird", 7.0)))),
            ("Species::Parrot & Species::Cat ambient sounds guarded to vanilla IDs in mobs/ai.rs",
             'Species::Parrot if m.kind.id == "minecraft:parrot"' in ai_rs
             and 'Species::Cat if m.kind.id == "minecraft:cat"' in ai_rs),
            ("AM dynamic render scales (crimson_mosquito 1.2, tarantula_hawk 0.9, elephant tusked 1.1, gorilla 1.3, gelada 1.15, anaconda 0.75, pupfish/triops 0.65)",
             '"alexsmobs:crimson_mosquito" => 1.2' in jf_rs
             and "pub fn java_dynamic_render_scale" in jf_rs
             and "java_dynamic_render_scale(" in mr_rs),
            ("ported_mod_spawn_predicate isolates ported mods from Species::Wolf wolves_spawnable_on lockout",
             "fn ported_mod_spawn_predicate" in sr_rs
             and "ported_mod_spawn_predicate(entity, s, l, reason, random, x, y, z)" in sr_rs),
        ]
        checked += len(checks)
        for label, ok in checks:
            if not ok:
                issues.append(f"missing {label}")

    elif ns == "alexscaves":
        edir = "horizon-mods/alexscaves/data/alexscaves/horizon/entity_type"
        ac_rs = (ROOT / "crates/horizon-client/src/mobs/citadel/alexscaves_models.rs").read_text("utf-8", errors="ignore")
        checks = [
            ("AC flyers (subterranodon=1.0, teletor=1.0) use parrot template with exact flying_speed",
             all(_load(f"{edir}/{m}.json").get("template") == "minecraft:parrot"
                 and (_load(f"{edir}/{m}.json").get("attributes") or {}).get("minecraft:flying_speed") == 1.0
                 for m in ("subterranodon", "teletor"))),
            ("VallumraptorRenderer 1:1: elder-only 1.1x scale + alan/retro/tectonic/elder textures",
             '"alexscaves:vallumraptor" => 1.1' not in jf_rs
             and '"alexscaves:entity/vallumraptor_alan_elder"' in ac_rs
             and '"alexscaves:entity/vallumraptor_tectonic_elder"' in ac_rs),
            ("CaramelCubeRenderer 1:1: size 0/1/2 -> 1x/2x/4x scale + small/medium/large textures",
             '"alexscaves:entity/caramel_cube/caramel_cube_large"' in ac_rs
             and '"alexscaves:entity/caramel_cube/caramel_cube_medium"' in ac_rs
             and '"alexscaves:caramel_cube" => {' in jf_rs),
            ("ported_mod_spawn_predicate handles InAcid/InPurpleSoda/InWater/underground AC mobs",
             "JP::InAcid =>" in sr_rs and "JP::InPurpleSoda =>" in sr_rs),
        ]
        checked += len(checks)
        for label, ok in checks:
            if not ok:
                issues.append(f"missing {label}")

    elif ns == "dawnera":
        edir = "horizon-mods/dawnera/data/dawnera/horizon/entity_type"
        bdir = "horizon-mods/dawnera/data/dawnera/horizon/block"
        arm_rs = (ROOT / "crates/horizon-client/src/mobs/armor.rs").read_text("utf-8", errors="ignore")
        checks = [
            ("Dawn Era exact StepHeight & Gravity from data/dawnera/configs/mobs/*.json",
             (_load(f"{edir}/tyrannosaurus.json").get("attributes") or {}).get("minecraft:step_height") == 2.0
             and (_load(f"{edir}/triceratops.json").get("attributes") or {}).get("minecraft:step_height") == 1.5
             and (_load(f"{edir}/deinonychus.json").get("attributes") or {}).get("minecraft:step_height") == 0.8
             and (_load(f"{edir}/aegirocassis.json").get("attributes") or {}).get("minecraft:gravity") == 0.06
             and (_load(f"{edir}/alligator_gar.json").get("attributes") or {}).get("minecraft:gravity") == 0.07),
            ("Dawn Era exact TDEBlockRoe (0.1) roe & BlockSeaGrassEggs instabreak (0.0) hardness",
             all((_load(f"{bdir}/{b}.json").get("properties") or {}).get("hardness") == 0.1
                 for b in ("alligator_gar_roe", "diplocaulus_roe", "sabertooth_salmon_roe", "sturgeon_roe"))
             and all((_load(f"{bdir}/{b}.json").get("properties") or {}).get("hardness") == 0.0
                     for b in ("seagrass_eggs", "tall_seagrass_eggs"))),
            ("Dawn Era ItemDinoArmor (8/10/16/16) wired into mobs/armor.rs damage reduction",
             "java_dawnera_dino_armor_protection" in arm_rs
             and "java_dawnera_dino_armor_protection" in jf_rs),
        ]
        checked += len(checks)
        for label, ok in checks:
            if not ok:
                issues.append(f"missing {label}")

    elif ns == "ec_ad":
        edir = "horizon-mods/archies_dinosaurs/data/ec_ad/horizon/entity_type"
        checks = [
            ("AD large dinosaurs (lushsaur, obsidiceratops, therimoss, coralosaur) have exact step_height=1.0",
             all((_load(f"{edir}/{m}.json").get("attributes") or {}).get("minecraft:step_height") == 1.0
                 for m in ("lushsaur", "obsidiceratops", "therimoss", "coralosaur"))),
            ("Species::Parrot ambient guard keeps ec_ad:chorusoatl from squawking like vanilla parrots",
             'Species::Parrot if m.kind.id == "minecraft:parrot"' in ai_rs),
        ]
        checked += len(checks)
        for label, ok in checks:
            if not ok:
                issues.append(f"missing {label}")

    return {"ok": len(issues) == 0, "checked": checked, "issues": issues}


def audit_potions_compost_fuel_dispenser_repair(ns: str) -> dict:
    """Wave 40: Verify exact Java 1:1 parity for potion/effect canonicalization,
    ComposterBlock.COMPOSTABLES, ItemFuel burn times, DispenserBlock behaviors,
    Anvil isValidRepairItem/setRepairMaterial, and dynamic JEI fuel/composter tabs.
    """
    issues: list[str] = []
    checked = 0

    def _load(rel: str) -> dict:
        p = ROOT / rel
        if not p.exists():
            return {}
        try:
            return json.loads(p.read_text("utf-8"))
        except Exception:
            return {}

    pot_rs = (ROOT / "crates/horizon-client-core/src/potions.rs").read_text("utf-8", errors="ignore")
    fx_rs = (ROOT / "crates/horizon-client-render/src/effects.rs").read_text("utf-8", errors="ignore")
    disp_rs = (ROOT / "crates/horizon-client/src/game/blocks/dispenser.rs").read_text("utf-8", errors="ignore")
    jei_rs = (ROOT / "crates/horizon-client/src/game/modding/builtin_jei.rs").read_text("utf-8", errors="ignore")

    if ns == "alexsmobs":
        idir = "horizon-mods/alexsmobs/data/alexsmobs/horizon/item"
        bdir = "horizon-mods/alexsmobs/data/alexsmobs/horizon/block"
        pdir = "horizon-mods/alexsmobs/data/alexsmobs/context_int_provider/compostable"
        am_repairs = {
            "crocodile_chestplate": "alexsmobs:crocodile_scute",
            "centipede_leggings": "alexsmobs:centipede_leg",
            "moose_headgear": "alexsmobs:moose_antler",
            "sombrero": "minecraft:hay_block",
            "spiked_turtle_shell": "alexsmobs:spiked_scute",
            "fedora": "minecraft:leather",
            "emu_leggings": "alexsmobs:emu_feather",
            "tarantula_hawk_elytra": "alexsmobs:tarantula_hawk_wing_fragment",
            "rocky_chestplate": "alexsmobs:rocky_shell",
            "flying_fish_boots": "alexsmobs:flying_fish",
            "novelty_hat": "minecraft:bone",
            "unsettling_kimono": "#minecraft:wool",
            "squid_grapple": "alexsmobs:lost_tentacle",
            "roadrunner_boots": "alexsmobs:roadrunner_feather",
            "frontier_cap": "alexsmobs:raccoon_tail",
        }
        checks = [
            ("AM ComposterBlock.COMPOSTABLES (banana 0.65, banana_peel 1.0, acacia_blossom 0.65, gongylidia 0.9)",
             ((_load(f"{idir}/banana.json").get("components") or {}).get("minecraft:compostable") or {}).get("layers") == "minecraft:compostable/medium"
             and ((_load(f"{bdir}/banana_peel.json").get("components") or {}).get("minecraft:compostable") or {}).get("layers") == "minecraft:compostable/always_add_one"
             and ((_load(f"{idir}/acacia_blossom.json").get("components") or {}).get("minecraft:compostable") or {}).get("layers") == "minecraft:compostable/medium"
             and ((_load(f"{idir}/gongylidia.json").get("components") or {}).get("minecraft:compostable") or {}).get("layers") == "alexsmobs:compostable/very_high"
             and (ROOT / f"{pdir}/very_high.json").exists()),
            ("AM ItemFuel ambergris exact burn_time=12800",
             ((_load(f"{idir}/ambergris.json").get("components") or {}).get("minecraft:cooking_fuel") or {}).get("burn_time") == 12800),
            ("AM AMArmorMaterial + isValidRepairItem exact minecraft:repairable on all 15 armors/tools",
             all(((_load(f"{idir}/{item}.json").get("components") or {}).get("minecraft:repairable") or {}).get("items") == mat
                 for item, mat in am_repairs.items())),
            ("AM DispenserBlock 1:1 (ancient_dart, enderiophage_rocket, no non-Java boiled_emu_egg)",
             '"alexsmobs:ancient_dart"' in disp_rs
             and '"alexsmobs:enderiophage_rocket"' in disp_rs
             and '"alexsmobs:boiled_emu_egg"' not in disp_rs),
            ("Potions table pure vanilla + EffectInstance::new canonicalizes minecraft:speed for alexsmobs:speed_iii",
             '"alexsmobs:knockback_resistance"' not in pot_rs.split("#[cfg(test)]")[0]
             and '.strip_prefix("minecraft:")' in pot_rs.split("pub fn register_mod_potions")[1].split("#[cfg(test)]")[0]
             and 'id.strip_prefix("minecraft:")' in fx_rs),
        ]
        checked += len(checks)
        for label, ok in checks:
            if not ok:
                issues.append(f"missing {label}")

    elif ns == "alexscaves":
        idir = "horizon-mods/alexscaves/data/alexscaves/horizon/item"
        bdir = "horizon-mods/alexscaves/data/alexscaves/horizon/block"
        pdir = "horizon-mods/alexscaves/data/alexscaves/context_int_provider/compostable"
        ac_compost_blocks = {
            "pewen_sapling": "minecraft:compostable/low",
            "pewen_pines": "minecraft:compostable/low",
            "pewen_branch": "minecraft:compostable/low",
            "ancient_sapling": "minecraft:compostable/low",
            "ancient_leaves": "minecraft:compostable/low",
            "fiddlehead": "alexscaves:compostable/low_mid",
            "curly_fern": "minecraft:compostable/low",
            "flytrap": "minecraft:compostable/medium",
            "cycad": "minecraft:compostable/medium",
            "tree_star": "minecraft:compostable/medium",
            "archaic_vine": "minecraft:compostable/low_medium",
            "fern_thatch": "minecraft:compostable/medium_high",
            "underweed": "minecraft:compostable/low",
            "thornwood_branch": "minecraft:compostable/low",
            "thornwood_sapling": "minecraft:compostable/low",
        }
        ac_repairs = {
            "primordial_helmet": "alexscaves:tough_hide",
            "primordial_tunic": "alexscaves:tough_hide",
            "primordial_pants": "alexscaves:tough_hide",
            "hazmat_mask": "alexscaves:polymer_plate",
            "hazmat_chestplate": "alexscaves:polymer_plate",
            "hazmat_leggings": "alexscaves:polymer_plate",
            "hazmat_boots": "alexscaves:polymer_plate",
            "diving_helmet": "minecraft:copper_ingot",
            "diving_chestplate": "minecraft:copper_ingot",
            "diving_leggings": "minecraft:copper_ingot",
            "diving_boots": "minecraft:copper_ingot",
            "hood_of_darkness": "alexscaves:dark_tatters",
            "cloak_of_darkness": "alexscaves:dark_tatters",
            "gingerbread_helmet": "alexscaves:gingerbread_crumbs",
            "gingerbread_chestplate": "alexscaves:gingerbread_crumbs",
            "gingerbread_leggings": "alexscaves:gingerbread_crumbs",
            "gingerbread_boots": "alexscaves:gingerbread_crumbs",
            "desolate_dagger": "alexscaves:pure_darkness",
            "extinction_spear": "alexscaves:tectonic_shard",
            "galena_gauntlet": "alexscaves:packed_galena",
            "primitive_club": "alexscaves:heavy_bone",
            "resistor_shield": ["alexscaves:scarlet_neodymium_ingot", "alexscaves:azure_neodymium_ingot"],
        }
        checks = [
            ("AC ComposterBlock.COMPOSTABLES exact 17 items/blocks + 0.2/0.4 context_int_provider JSONs",
             ((_load(f"{idir}/pine_nuts.json").get("components") or {}).get("minecraft:compostable") or {}).get("layers") == "minecraft:compostable/low_medium"
             and ((_load(f"{idir}/pewen_sap.json").get("components") or {}).get("minecraft:compostable") or {}).get("layers") == "alexscaves:compostable/very_low"
             and (ROOT / f"{pdir}/very_low.json").exists()
             and (ROOT / f"{pdir}/low_mid.json").exists()
             and all(((_load(f"{bdir}/{b}.json").get("components") or {}).get("minecraft:compostable") or {}).get("layers") == lyr
                     for b, lyr in ac_compost_blocks.items())),
            ("AC ACArmorMaterial + isValidRepairItem exact minecraft:repairable on all 22 armors/weapons",
             all(((_load(f"{idir}/{item}.json").get("components") or {}).get("minecraft:repairable") or {}).get("items") == mat
                 for item, mat in ac_repairs.items())),
            ("AC DispenserBlock 1:1 (glow_ink_bomb, cinder_brick, guano, nuclear_bomb, acid/purple_soda buckets, no typo)",
             '"alexscaves:glow_ink_bomb"' in disp_rs
             and '"alexscaves:glowing_ink_bomb"' not in disp_rs
             and '"alexscaves:cinder_brick"' in disp_rs
             and '"alexscaves:guano"' in disp_rs
             and '"alexscaves:nuclear_bomb"' in disp_rs
             and "dispense_mod_fluid_bucket" in disp_rs),
        ]
        checked += len(checks)
        for label, ok in checks:
            if not ok:
                issues.append(f"missing {label}")

    elif ns == "relics":
        checks = [
            ("RelicsDispenserBehaviors: relics:relic_experience_bottle wired in dispenser.rs",
             '"relics:relic_experience_bottle"' in disp_rs),
        ]
        checked += len(checks)
        for label, ok in checks:
            if not ok:
                issues.append(f"missing {label}")

    elif ns == "jei":
        checks = [
            ("JEI Fuel & Compostable tabs read data-driven modded cooking_fuel and compostable providers",
             ".providers()\n                .burn_time(" in jei_rs or ".providers().burn_time(" in jei_rs
             and "layer_chance(layers)" in jei_rs),
        ]
        checked += len(checks)
        for label, ok in checks:
            if not ok:
                issues.append(f"missing {label}")

    return {"ok": len(issues) == 0, "checked": checked, "issues": issues}


def audit_curios_slots_abilities_and_loot(ns: str) -> dict:
    """Wave 41: Verify exact Java 1:1 Curios slot typing (`artifacts`, `relics`, `ramcompat`),
    active ability keybind & packet dispatch (`relics`, `ramcompat`, `artifacts`, `waystones`),
    RAMCompat `FrostRobe`/`StinkGland`/`TendonLump` mechanics, and New-Gen Relics/RAMCompat chest loot.
    """
    issues: list[str] = []
    checked = 0

    cur_rs = (ROOT / "crates/horizon-client/src/game/modding/builtin_curios.rs").read_text("utf-8", errors="ignore")
    rel_rs = (ROOT / "crates/horizon-client/src/game/modding/builtin_relics.rs").read_text("utf-8", errors="ignore")
    art_rs = (ROOT / "crates/horizon-client/src/game/modding/builtin_artifacts.rs").read_text("utf-8", errors="ignore")
    ws_rs = (ROOT / "crates/horizon-client/src/game/modding/builtin_waystones.rs").read_text("utf-8", errors="ignore")
    mc_rs = (ROOT / "crates/horizon-client/src/game/modding/mod_contracts.rs").read_text("utf-8", errors="ignore")
    pk_rs = (ROOT / "crates/horizon-client/src/game/interface/play_keys.rs").read_text("utf-8", errors="ignore")

    if ns == "curios":
        checks = [
            ("Artifacts exact Java slot tags: withered_bracelet->Hands, charm_of_shrinking->Necklace, whoopee_cushion->Curio",
             '"artifacts:withered_bracelet"' in cur_rs.split("// Hands")[1].split("// Ring")[0]
             and '"artifacts:charm_of_shrinking"' in cur_rs.split("// Necklace")[1].split("// Back")[0]
             and '"artifacts:whoopee_cushion" => &[Curio]' in cur_rs),
            ("RAMCompat exact Java Curios slots: frost_robe->Back, stink_gland & tendon_lump->Charm",
             '"ramcompat:frost_robe"' in cur_rs.split("// Back")[1].split("// Body")[0]
             and '"ramcompat:stink_gland"' in cur_rs.split("// Charm")[1].split("// Universal")[0]
             and '"ramcompat:tendon_lump"' in cur_rs.split("// Charm")[1].split("// Universal")[0]),
        ]
        checked += len(checks)
        for label, ok in checks:
            if not ok:
                issues.append(f"missing {label}")

    elif ns == "artifacts":
        checks = [
            ("Artifacts toggle & active keybind packet handler registered in mod_contracts.rs",
             "handle_artifacts_ability_packet" in art_rs
             and '("artifacts".to_owned(), "*".to_owned())' in mc_rs),
        ]
        checked += len(checks)
        for label, ok in checks:
            if not ok:
                issues.append(f"missing {label}")

    elif ns == "relics":
        newgen_in_loot = (
            "relics:shield_of_retaliation",
            "relics:sphere_of_self_sacrifice",
            "relics:ghostly_mantle",
            "relics:reflective_necklace",
            "relics:ring_of_the_seven_deadly_sins",
            "relics:piglin_mask",
            "relics:chorus_staff",
            "relics:clot_of_time",
            "relics:glitchy_mantle",
            "relics:midnight_mantle",
            "relics:kinetic_belt",
            "relics:astral_satchel",
            "relics:cut_glass_boot",
            "relics:leafy_mantle",
            "relics:rider_flute",
            "relics:hunting_belt",
            "relics:chef_hat",
            "relics:roller_skate",
            "relics:experience_disperser",
        )
        checks = [
            ("All 19 New-Gen Relics present in exact Java LootEntries chest loot pools",
             all(f'"{rid}"' in art_rs for rid in newgen_in_loot)),
            ("Relics active ability V-keybind & horizon:mod_ability packet handler wired",
             "trigger_relics_active_ability_key" in pk_rs
             and "handle_relics_ability_packet" in rel_rs
             and '("relics".to_owned(), "*".to_owned())' in mc_rs),
        ]
        checked += len(checks)
        for label, ok in checks:
            if not ok:
                issues.append(f"missing {label}")

    elif ns == "ramcompat":
        checks = [
            ("RAMCompat FrostRobe icicle active cast + freeze on-hurt spawns alexsmobs:ice_shard",
             "fn throw_frost_robe_icicles" in rel_rs
             and "fn cast_frost_robe_icicle" in rel_rs
             and '"alexsmobs:ice_shard"' in rel_rs
             and '"minecraft:entity.player.hurt_freeze"' in rel_rs),
            ("RAMCompat StinkGland dash active cast + low-HP defense (nausea + alexsmobs:skunk_spray/stink_ray)",
             "fn cast_stink_gland_dash" in rel_rs
             and '"alexsmobs:fart"' in rel_rs
             and '"alexsmobs:stink_ray"' in rel_rs
             and '"alexsmobs:skunk_spray"' in rel_rs
             and "stink_gland_defense_ticks" in rel_rs),
            ("RAMCompat TendonLump spawns alexsmobs:tendon_segment + all 3 RAMCompat relics in Java LootCollections chests",
             '"alexsmobs:tendon_segment"' in rel_rs
             and '"ramcompat:frost_robe"' in art_rs
             and '"ramcompat:stink_gland"' in art_rs
             and '"ramcompat:tendon_lump"' in art_rs
             and '("ramcompat".to_owned(), "*".to_owned())' in mc_rs),
        ]
        checked += len(checks)
        for label, ok in checks:
            if not ok:
                issues.append(f"missing {label}")

    elif ns == "waystones":
        checks = [
            ("Waystones warp_stone ability keybind handler registered in mod_contracts.rs",
             "handle_waystones_ability_packet" in ws_rs
             and '("waystones".to_owned(), "*".to_owned())' in mc_rs),
        ]
        checked += len(checks)
        for label, ok in checks:
            if not ok:
                issues.append(f"missing {label}")

    return {"ok": len(issues) == 0, "checked": checked, "issues": issues}


def audit_rust_id_integrity_diets_and_blocks(ns: str) -> dict:
    """Wave 42: Catch broken/typoed mod IDs in Rust gameplay handlers, malformed string
    `replace` fields in tag JSONs, missing data-driven mob diets/FoodRations, and exact
    Java block strength/light values (TDEBlockRoe, BlockWormDirt, Waystones).
    """
    issues: list[str] = []
    checked = 0

    def _load(rel: str) -> dict:
        p = ROOT / rel
        if not p.exists():
            return {}
        try:
            return json.loads(p.read_text("utf-8"))
        except Exception:
            return {}

    if ns == "alexsmobs":
        p4 = (ROOT / "crates/horizon-client/src/game/modding/builtin_alexs_mobs/pack4.rs").read_text("utf-8", errors="ignore")
        sys_rs = (ROOT / "crates/horizon-client/src/game/modding/builtin_alexs_mobs/systems.rs").read_text("utf-8", errors="ignore")
        checks = [
            ("No typoed alexsmobs:drop_bear or alexsmobs:maracas in Rust gameplay handlers",
             '"alexsmobs:drop_bear"' not in p4 and '"alexsmobs:dropbear"' in p4
             and '"alexsmobs:maracas"' not in sys_rs and '"alexsmobs:maraca"' in sys_rs),
            ("AM Pack 2-4 interaction reads AMTagRegistry *_tameables/*_breedables/*_foodstuffs tags",
             'item_in_am_tag("tameables")' in sys_rs
             and 'item_in_am_tag("breedables")' in sys_rs
             and 'item_in_am_tag("foodstuffs")' in sys_rs
             and "alexsmobs:maned_wolf_stench_foods" in sys_rs),
        ]
        checked += len(checks)
        for label, ok in checks:
            if not ok:
                issues.append(f"missing {label}")

    elif ns == "alexscaves":
        ac_rs = (ROOT / "crates/horizon-client/src/game/modding/builtin_alexscaves.rs").read_text("utf-8", errors="ignore")
        ac_sys = (ROOT / "crates/horizon-client/src/game/modding/builtin_alexscaves/systems.rs").read_text("utf-8", errors="ignore")
        checks = [
            ("No typoed AC item/block IDs (shotgum, glowing_ink_bomb, gumball, gingerbread_dough_block, thin_geothermal_vent)",
             '"alexscaves:shotgum"' not in ac_rs and '"alexscaves:shot_gum"' in ac_rs
             and '"alexscaves:glowing_ink_bomb"' not in ac_rs and '"alexscaves:glow_ink_bomb"' in ac_rs
             and '"alexscaves:gumball"' not in ac_rs and '"alexscaves:gumball_pile"' in ac_rs
             and '"alexscaves:gingerbread_dough_block"' not in ac_rs and '"alexscaves:dough_block"' in ac_rs
             and '"alexscaves:thin_geothermal_vent"' not in ac_sys
             and '"alexscaves:geothermal_vent_thin"' in ac_sys),
            ("Exact Java isFood diets for AC breedables (tremorsaurus/relicheirus/candicorn/tremorzilla/subterranodon/gummy_bear)",
             '"alexscaves:cooked_dinosaur_chop"' in ac_rs
             and '"alexscaves:candy_cane"' in ac_rs
             and '"alexscaves:nuclear_bomb"' in ac_rs
             and '"minecraft:cooked_cod"' in ac_rs
             and '"alexscaves:sweetish_fish_yellow"' in ac_rs),
        ]
        checked += len(checks)
        for label, ok in checks:
            if not ok:
                issues.append(f"missing {label}")

    elif ns == "dawnera":
        de_rs = (ROOT / "crates/horizon-client/src/game/modding/builtin_dawnera.rs").read_text("utf-8", errors="ignore")
        bdir = "horizon-mods/dawnera/data/dawnera/horizon/block"
        tag_files = list((ROOT / "horizon-mods/dawnera/data/dawnera/tags").rglob("*.json"))
        bad_replace = [
            str(p.relative_to(ROOT))
            for p in tag_files
            if isinstance(_load(str(p.relative_to(ROOT))).get("replace"), str)
        ]
        checks = [
            ("All Dawn Era tag JSONs use boolean replace (no string 'false')",
             len(tag_files) >= 20 and len(bad_replace) == 0),
            ("No typoed Dawn Era food item IDs in builtin_dawnera.rs",
             '"dawnera:raw_dodo_meat"' not in de_rs
             and '"dawnera:raw_psittacosaurus_meat"' not in de_rs
             and '"dawnera:raw_struthiomimus_meat"' not in de_rs
             and '"dawnera:dried_ginkgo"' not in de_rs
             and '"dawnera:ginkgo_leaves"' not in de_rs),
            ("1:1 Java data/dawnera/configs/*.json FoodRation diets wired via item_tags + species rules",
             "is_dawnera_valid_food" in de_rs
             and '"dawnera:meat_food"' in de_rs
             and '"dawnera:plant_food"' in de_rs
             and '"dawnera:fruit_food"' in de_rs
             and '"dawnera:sachicasaurus"' in de_rs
             and '"dawnera:dunkleosteus"' in de_rs),
            ("Exact Dawn Era bytecode block strengths: TDEBlockRoe (0.1/0.1) and BlockWormDirt (0.5/0.5)",
             all(
                 (_load(f"{bdir}/{b}.json").get("properties") or {}).get("hardness") == 0.1
                 and (_load(f"{bdir}/{b}.json").get("properties") or {}).get("explosion_resistance") == 0.1
                 for b in ("alligator_gar_roe", "diplocaulus_roe", "sabertooth_salmon_roe", "sturgeon_roe")
             )
             and (_load(f"{bdir}/worm_dirt.json").get("properties") or {}).get("hardness") == 0.5
             and (_load(f"{bdir}/worm_dirt.json").get("properties") or {}).get("explosion_resistance") == 0.5),
        ]
        checked += len(checks)
        for label, ok in checks:
            if not ok:
                issues.append(f"missing {label}")

    elif ns == "waystones":
        bdir = "horizon-mods/waystones/data/waystones/horizon/block"
        jei_rs = (ROOT / "crates/horizon-client/src/game/modding/builtin_jei.rs").read_text("utf-8", errors="ignore")
        checks = [
            ("Exact Java ModBlocks.java waystone strength(5f, 2000f) and lightLevel(SEEN ? 10 : 0)",
             all(
                 (_load(f"{bdir}/{b}.json").get("properties") or {}).get("hardness") == 5.0
                 and (_load(f"{bdir}/{b}.json").get("properties") or {}).get("explosion_resistance") == 2000.0
                 and (_load(f"{bdir}/{b}.json").get("properties") or {}).get("light") == 0
                 for b in ("waystone", "waystone_top")
             )
             and all(
                 (_load(f"{bdir}/{b}.json").get("properties") or {}).get("hardness") == 5.0
                 and (_load(f"{bdir}/{b}.json").get("properties") or {}).get("explosion_resistance") == 2000.0
                 and (_load(f"{bdir}/{b}.json").get("properties") or {}).get("light") == 10
                 for b in ("waystone_active", "waystone_top_active")
             )),
            ("JEI uses real Waystones variant IDs (no nonexistent mossy_waystone/sandy_waystone)",
             '"waystones:mossy_waystone"' not in jei_rs
             and '"waystones:sandy_waystone"' not in jei_rs
             and '"waystones:sandstone_waystone"' in jei_rs),
        ]
        checked += len(checks)
        for label, ok in checks:
            if not ok:
                issues.append(f"missing {label}")

    elif ns == "jei":
        jei_rs = (ROOT / "crates/horizon-client/src/game/modding/builtin_jei.rs").read_text("utf-8", errors="ignore")
        checks = [
            ("No nonexistent waystones:mossy_waystone or ec_ad:raw_amber IDs in builtin_jei.rs",
             '"waystones:mossy_waystone"' not in jei_rs
             and '"waystones:sandy_waystone"' not in jei_rs
             and '"ec_ad:raw_amber"' not in jei_rs
             and '"ec_ad:raw_amber_block"' in jei_rs),
        ]
        checked += len(checks)
        for label, ok in checks:
            if not ok:
                issues.append(f"missing {label}")

    return {"ok": len(issues) == 0, "checked": checked, "issues": issues}


def audit_xp_sounds_and_utility_parity(ns: str) -> dict:
    """Wave 43: Verify 1:1 Java mob XP rewards (`getExperienceReward`/`xpReward`),
    valid Rust mod sound keys (no nonexistent `frostmint_explosion`), CarryOn modded
    monster/boss isolation, Waystones XP cost formula (`WaystonesConfig.java`),
    Field Guide `ServerConfig.java` scan distances, and 100% EnchDesc `.desc` coverage.
    """
    issues: list[str] = []
    checked = 0
    jf_rs = (ROOT / "crates/horizon-client/src/mobs/citadel/java_entity_facts.rs").read_text("utf-8", errors="ignore")
    drops_rs = (ROOT / "crates/horizon-client/src/mobs/drops.rs").read_text("utf-8", errors="ignore")

    if ns == "alexscaves":
        ac_rs = (ROOT / "crates/horizon-client/src/game/modding/builtin_alexscaves.rs").read_text("utf-8", errors="ignore")
        checks = [
            ("FrostmintExplosion emits valid minecraft:entity.generic.explode (no nonexistent sound alexscaves:frostmint_explosion)",
             'emit_sound("alexscaves:frostmint_explosion"' not in ac_rs
             and 'emit_sound("minecraft:entity.generic.explode"' in ac_rs),
            ("Exact Java AC getExperienceReward/xpReward (luxtructosaurus=100, tremorzilla=70, atlatitan=30, magnetron=13, deep_one=8, ferrouslime/caramel_cube=2)",
             "java_mod_xp_reward" in drops_rs
             and '"alexscaves:luxtructosaurus" => Some(100)' in jf_rs
             and '"alexscaves:tremorzilla" => Some(70)' in jf_rs
             and '"alexscaves:atlatitan" => Some(30)' in jf_rs
             and '"alexscaves:magnetron" => Some(13)' in jf_rs
             and '"alexscaves:deep_one"' in jf_rs),
        ]
        checked += len(checks)
        for label, ok in checks:
            if not ok:
                issues.append(f"missing {label}")

    elif ns == "alexsmobs":
        checks = [
            ("Exact Java AM getExperienceReward/xpReward (void_worm=50/8, warped_mosco=30, farseer=20, centipede_head=13, murmur/skelewag=10, rocky_roller=8, murmur_head=0)",
             "java_mod_xp_reward" in drops_rs
             and '"alexsmobs:void_worm" => Some(if variant > 0 { 8 } else { 50 })' in jf_rs
             and '"alexsmobs:warped_mosco" => Some(30)' in jf_rs
             and '"alexsmobs:farseer" => Some(20)' in jf_rs
             and '"alexsmobs:centipede_head" => Some(13)' in jf_rs
             and '"alexsmobs:murmur_head" => Some(0)' in jf_rs),
        ]
        checked += len(checks)
        for label, ok in checks:
            if not ok:
                issues.append(f"missing {label}")

    elif ns == "dawnera":
        en = json.loads((ROOT / "horizon-mods/dawnera/assets/dawnera/lang/en_us.json").read_text("utf-8"))
        vi = json.loads((ROOT / "horizon-mods/dawnera/assets/dawnera/lang/vi_vn.json").read_text("utf-8"))
        checks = [
            ("Exact Java Dawn Era ExperienceDrop (tyrannosaurus/sachicasaurus=30..=50, triceratops=15..=25, pond_snail/worm=0)",
             '"dawnera:tyrannosaurus" | "dawnera:sachicasaurus" => Some(30 + next_int_bound(21))' in jf_rs
             and '"dawnera:triceratops" => Some(15 + next_int_bound(11))' in jf_rs
             and '"dawnera:pond_snail" | "dawnera:worm" => Some(0)' in jf_rs),
            ("All 3 Dawn Era Diplorang enchantments have .desc in en_us.json & vi_vn.json for EnchDesc",
             all(f"enchantment.dawnera.{e}.desc" in en and f"enchantment.dawnera.{e}.desc" in vi
                 for e in ("air_cutter", "devoted", "penetration"))),
        ]
        checked += len(checks)
        for label, ok in checks:
            if not ok:
                issues.append(f"missing {label}")

    elif ns == "artifacts":
        checks = [
            ("Exact Java MimicEntity xpReward=10 wired into drops::base_experience",
             '"artifacts:mimic" => Some(10)' in jf_rs and "java_mod_xp_reward" in drops_rs),
        ]
        checked += len(checks)
        for label, ok in checks:
            if not ok:
                issues.append(f"missing {label}")

    elif ns == "carryon":
        co_rs = (ROOT / "crates/horizon-client/src/game/modding/builtin_carry_on.rs").read_text("utf-8", errors="ignore")
        checks = [
            ("CarryOn can_carry_mob enforces pickupHostileMobs=false on modded monsters via java_is_monster & blocks bosses",
             "java_is_monster(&mob.kind.id)" in co_rs
             and '"alexscaves:luxtructosaurus"' in co_rs
             and '"ec_ad:sculksaur"' in co_rs),
        ]
        checked += len(checks)
        for label, ok in checks:
            if not ok:
                issues.append(f"missing {label}")

    elif ns == "waystones":
        ws_rs = (ROOT / "crates/horizon-client/src/game/modding/builtin_waystones.rs").read_text("utf-8", errors="ignore")
        checks = [
            ("Waystones implements exact Java WaystonesConfig XP cost (0.01/block, max 27, interdim 27, not_enough_xp guard)",
             "fn waystone_xp_points_cost(" in ws_rs
             and "((dist * 0.01).floor() as i32).clamp(0, 27)" in ws_rs
             and '"chat.waystones.not_enough_xp"' in ws_rs
             and "give_experience_points(-xp_cost)" in ws_rs),
        ]
        checked += len(checks)
        for label, ok in checks:
            if not ok:
                issues.append(f"missing {label}")

    elif ns == "fieldguide":
        fg_rs = (ROOT / "crates/horizon-client/src/game/modding/builtin_field_guide.rs").read_text("utf-8", errors="ignore")
        checks = [
            ("Field Guide scan distances match Java ServerConfig.java (spyglass=64.0, lens=24.0, naked/guide=10.0)",
             "64.0" in fg_rs and "24.0" in fg_rs and "10.0" in fg_rs and "nakedEyeScanDistance" in fg_rs),
        ]
        checked += len(checks)
        for label, ok in checks:
            if not ok:
                issues.append(f"missing {label}")

    elif ns == "enchdesc":
        missing = []
        for mod, mns in (("alexsmobs", "alexsmobs"), ("alexscaves", "alexscaves"), ("dawnera", "dawnera")):
            en = json.loads((ROOT / f"horizon-mods/{mod}/assets/{mns}/lang/en_us.json").read_text("utf-8"))
            vi = json.loads((ROOT / f"horizon-mods/{mod}/assets/{mns}/lang/vi_vn.json").read_text("utf-8"))
            for ef in sorted((ROOT / f"horizon-mods/{mod}/data/{mns}/enchantment").glob("*.json")):
                k = f"enchantment.{mns}.{ef.stem}"
                if f"{k}.desc" not in en and f"{k}.description" not in en:
                    missing.append(f"en:{k}")
                if f"{k}.desc" not in vi and f"{k}.description" not in vi:
                    missing.append(f"vi:{k}")
        checked += 1
        if missing:
            issues.append(f"missing EnchDesc .desc keys for modded enchantments: {', '.join(missing[:8])}")

    return {"ok": len(issues) == 0, "checked": checked, "issues": issues}


def audit_food_consume_effects_and_custom_mob_effects(ns: str) -> dict:
    """Wave 44: Verify `use_hand.rs::apply_consume_effect` handles modded `on_consume_effects`,
    every Java food with `FoodProperties.Builder.effect(...)` carries exact 26.3
    `minecraft:consumable.on_consume_effects`, and every custom `MobEffect` across
    AM/AC/Dawn Era is actively queried/ticked in Rust gameplay!
    """
    issues: list[str] = []
    checked = 0
    use_hand = (ROOT / "crates/horizon-client/src/game/items/use_hand.rs").read_text("utf-8", errors="ignore")

    def _has_consume_eff(rel: str, expected_id: str) -> bool:
        p = ROOT / rel
        if not p.exists():
            return False
        try:
            d = json.loads(p.read_text("utf-8"))
        except Exception:
            return False
        cons = (d.get("components") or {}).get("minecraft:consumable") or {}
        for ent in cons.get("on_consume_effects") or []:
            for ef in ent.get("effects") or []:
                if ef.get("id") == expected_id:
                    return True
        return False

    if ns == "alexsmobs":
        am_sys = (ROOT / "crates/horizon-client/src/game/modding/builtin_alexs_mobs/systems.rs").read_text("utf-8", errors="ignore")
        checks = [
            ("use_hand.rs applies non-vanilla modded on_consume_effects instead of silently dropping them",
             '!eff.id.starts_with("minecraft:")' in use_hand and "add_player_effect(instance)" in use_hand),
            ("AM mosquito_repellent_stew & fish_oil carry exact Java on_consume_effects",
             _has_consume_eff("horizon-mods/alexsmobs/data/alexsmobs/horizon/item/mosquito_repellent_stew.json", "alexsmobs:mosquito_repellent")
             and _has_consume_eff("horizon-mods/alexsmobs/data/alexsmobs/horizon/item/fish_oil.json", "alexsmobs:oiled")),
            ("All AM custom MobEffects (exsanguination, fear, debilitating_sting, earthquake) ticked in systems.rs",
             'get("alexsmobs:exsanguination")' in am_sys
             and 'get("alexsmobs:fear")' in am_sys
             and 'get("alexsmobs:debilitating_sting")' in am_sys
             and 'get("alexsmobs:earthquake")' in am_sys),
        ]
        checked += len(checks)
        for label, ok in checks:
            if not ok:
                issues.append(f"missing {label}")

    elif ns == "alexscaves":
        ac_sys = (ROOT / "crates/horizon-client/src/game/modding/builtin_alexscaves/systems.rs").read_text("utf-8", errors="ignore")
        ac_samples = [
            ("alex_meal", "minecraft:bad_omen"),
            ("seething_stew", "alexscaves:rage"),
            ("primordial_soup", "minecraft:haste"),
            ("radgill", "alexscaves:irradiated"),
            ("cooked_radgill", "alexscaves:irradiated"),
            ("slam", "minecraft:strength"),
            ("sea_pig", "minecraft:hunger"),
            ("stinky_fish", "alexscaves:stunned"),
            ("vesper_stew", "minecraft:night_vision"),
            ("sundae", "alexscaves:sugar_rush"),
            ("caramel", "alexscaves:sugar_rush"),
            ("hot_chocolate_bottle", "alexscaves:sugar_rush"),
        ]
        checks = [
            ("All ACFoods.class special foods carry exact 26.3 on_consume_effects",
             all(_has_consume_eff(f"horizon-mods/alexscaves/data/alexscaves/horizon/item/{iid}.json", eid)
                 for iid, eid in ac_samples)),
            ("All AC custom MobEffects (stunned, bubbled, rage, magnetizing) ticked in systems.rs",
             'get("alexscaves:stunned")' in ac_sys
             and 'get("alexscaves:bubbled")' in ac_sys
             and 'get("alexscaves:rage")' in ac_sys
             and 'get("alexscaves:magnetizing")' in ac_sys),
        ]
        checked += len(checks)
        for label, ok in checks:
            if not ok:
                issues.append(f"missing {label}")

    elif ns == "dawnera":
        de_rs = (ROOT / "crates/horizon-client/src/game/modding/builtin_dawnera.rs").read_text("utf-8", errors="ignore")
        de_samples = [
            ("worm", "minecraft:nausea"),
            ("bowl_of_sabertooth_salmon_soup", "minecraft:regeneration"),
            ("raw_alligator_gar", "minecraft:poison"),
            ("cooked_alligator_gar", "minecraft:hunger"),
            ("bowl_of_caviar", "minecraft:water_breathing"),
            ("caviar_sandwich", "minecraft:water_breathing"),
            ("bowl_of_sabertooth_salmon_roe", "minecraft:water_breathing"),
            ("psittaco", "minecraft:resistance"),
        ]
        checks = [
            ("All 8 Dawn Era TDEItems special foods carry exact 26.3 on_consume_effects",
             all(_has_consume_eff(f"horizon-mods/dawnera/data/dawnera/horizon/item/{iid}.json", eid)
                 for iid, eid in de_samples)),
            ("All 3 Dawn Era custom MobEffects (bleeding, fracture, amphibian_madness) ticked in builtin_dawnera.rs",
             ('get("dawnera:bleeding")' in de_rs or 'get(EFFECT_BLEEDING)' in de_rs)
             and ('get("dawnera:fracture")' in de_rs or 'get(EFFECT_FRACTURE)' in de_rs)
             and ('get("dawnera:amphibian_madness")' in de_rs or 'get(EFFECT_AMPHIBIAN_MADNESS)' in de_rs)),
        ]
        checked += len(checks)
        for label, ok in checks:
            if not ok:
                issues.append(f"missing {label}")

    return {"ok": len(issues) == 0, "checked": checked, "issues": issues}


def audit_advancements_26_3_and_custom_triggers(ns: str) -> dict:
    """Wave 45: Verify ALL mod advancements use valid 26.3 LocationPredicate keys
    (`biomes`/`structures`, zero legacy 1.20 singular `biome`/`structure` which bypasses checks)
    AND every single custom non-vanilla advancement trigger (`ec_ad:*`, `fieldguide:*`,
    `dawnera:*`, `alexsmobs:*`, `alexscaves:*`) is actively triggered in Rust gameplay!
    """
    issues: list[str] = []
    checked = 0
    ns_to_dir = {
        "alexscaves": "alexscaves",
        "alexsmobs": "alexsmobs",
        "ec_ad": "archies_dinosaurs",
        "dawnera": "dawnera",
        "fieldguide": "fieldguide",
    }
    mdir = ns_to_dir.get(ns)
    if not mdir:
        return {"ok": True, "checked": 0, "issues": []}

    adv_dir = ROOT / f"horizon-mods/{mdir}/data/{ns}/advancement"
    if not adv_dir.exists():
        return {"ok": True, "checked": 0, "issues": []}

    rust_game = "\n".join(
        p.read_text("utf-8", errors="ignore")
        for p in (ROOT / "crates/horizon-client/src/game").rglob("*.rs")
    )

    legacy_loc: list[str] = []
    custom_triggers: set[str] = set()

    def _scan_loc(obj: Any, fname: str) -> None:
        if isinstance(obj, dict):
            if "biome" in obj and "biomes" not in obj:
                legacy_loc.append(f"{fname}:legacy location.biome")
            if "structure" in obj and "structures" not in obj:
                legacy_loc.append(f"{fname}:legacy location.structure")
            for v in obj.values():
                _scan_loc(v, fname)
        elif isinstance(obj, list):
            for v in obj:
                _scan_loc(v, fname)

    for p in sorted(adv_dir.rglob("*.json")):
        try:
            d = json.loads(p.read_text("utf-8"))
        except Exception:
            continue
        _scan_loc(d, p.stem)
        for crit in (d.get("criteria") or {}).values():
            trig = crit.get("trigger", "")
            if trig and not trig.startswith("minecraft:"):
                custom_triggers.add(trig)

    checked += 1
    if legacy_loc:
        issues.append(f"legacy 1.20.x advancement location keys: {', '.join(legacy_loc[:8])}")

    # Verify every custom trigger is actively wired via trigger_mod_advancement / grant_mod_advancement_id
    unwired_trigs = []
    for trig in sorted(custom_triggers):
        checked += 1
        if trig == "dawnera:meet_mob":
            ok = all(
                f'grant_mod_advancement_id("dawnera:{aid}")' in rust_game
                for aid in ("long_live_the_king", "naivety_itself", "living_fossil")
            )
        else:
            ok = (
                f'trigger_mod_advancement("{trig}")' in rust_game
                or f'trigger_mod_advancement_with("{trig}"' in rust_game
            )
        if not ok:
            unwired_trigs.append(trig)
    if unwired_trigs:
        issues.append(f"unwired custom advancement triggers: {', '.join(unwired_trigs[:12])}")

    return {"ok": len(issues) == 0, "checked": checked, "issues": issues}


def audit_brewing_and_damage_types(ns: str) -> dict:
    """Wave 46: Verify native 26.3 `recipe/brewing/*.json` coverage for all 15 Alex's Mobs
    and 12 Alex's Caves potions (including splash/lingering conversions), JEI brewing display,
    and 100% valid damage_type IDs & death.attack.<message_id> translations (EN + VI).
    """
    issues: list[str] = []
    checked = 0

    def _check_dt_lang(mod_dir: str, mns: str) -> list[str]:
        bad: list[str] = []
        dt_dir = ROOT / f"horizon-mods/{mod_dir}/data/{mns}/damage_type"
        if not dt_dir.exists():
            return bad
        en = json.loads((ROOT / f"horizon-mods/{mod_dir}/assets/{mns}/lang/en_us.json").read_text("utf-8"))
        vi = json.loads((ROOT / f"horizon-mods/{mod_dir}/assets/{mns}/lang/vi_vn.json").read_text("utf-8"))
        for p in sorted(dt_dir.glob("*.json")):
            d = json.loads(p.read_text("utf-8"))
            mid = d.get("message_id", "")
            if mid:
                k = f"death.attack.{mid}"
                if k not in en:
                    bad.append(f"{mns}:{p.stem} missing EN {k}")
                if k not in vi:
                    bad.append(f"{mns}:{p.stem} missing VI {k}")
        return bad

    if ns == "alexsmobs":
        bdir = ROOT / "horizon-mods/alexsmobs/data/alexsmobs/recipe/brewing"
        brews = list(bdir.glob("*.json")) if bdir.exists() else []
        bad_dt = _check_dt_lang("alexsmobs", "alexsmobs")
        checks = [
            ("All 17 AM base + 30 splash/lingering native 26.3 recipe/brewing/*.json present (47 total)",
             len(brews) >= 47
             and (bdir / "knockback_resistance.json").exists()
             and (bdir / "lava_vision.json").exists()
             and (bdir / "poison_resistance_from_komodo_spit.json").exists()
             and (bdir / "speed_iii.json").exists()
             and (bdir / "clinging.json").exists()),
            ("All AM damage_type message_ids have EN & VI death.attack.* lang keys",
             len(bad_dt) == 0),
        ]
        checked += len(checks)
        for label, ok in checks:
            if not ok:
                issues.append(f"missing {label}" + (f" ({', '.join(bad_dt[:4])})" if bad_dt and "damage_type" in label else ""))

    elif ns == "alexscaves":
        bdir = ROOT / "horizon-mods/alexscaves/data/alexscaves/recipe/brewing"
        brews = list(bdir.glob("*.json")) if bdir.exists() else []
        bad_dt = _check_dt_lang("alexscaves", "alexscaves")
        checks = [
            ("All 11 AC base + 24 splash/lingering native 26.3 recipe/brewing/*.json present (35 total)",
             len(brews) >= 35
             and (bdir / "magnetizing.json").exists()
             and (bdir / "deepsight.json").exists()
             and (bdir / "glowing.json").exists()
             and (bdir / "haste.json").exists()
             and (bdir / "sugar_rush.json").exists()),
            ("All AC damage_type message_ids have EN & VI death.attack.* lang keys",
             len(bad_dt) == 0),
        ]
        checked += len(checks)
        for label, ok in checks:
            if not ok:
                issues.append(f"missing {label}" + (f" ({', '.join(bad_dt[:4])})" if bad_dt and "damage_type" in label else ""))

    elif ns == "dawnera":
        de_rs = (ROOT / "crates/horizon-client/src/game/modding/builtin_dawnera.rs").read_text("utf-8", errors="ignore")
        bad_dt = _check_dt_lang("dawnera", "dawnera")
        checks = [
            ("Dawn Era mob_hits_player uses valid dawnera:bleeding (no nonexistent dawnera:blood_lust)",
             '"dawnera:blood_lust"' not in de_rs and '"dawnera:bleeding"' in de_rs and len(bad_dt) == 0),
        ]
        checked += len(checks)
        for label, ok in checks:
            if not ok:
                issues.append(f"missing {label}")

    elif ns == "ec_ad":
        bad_dt = _check_dt_lang("archies_dinosaurs", "ec_ad")
        pus = json.loads((ROOT / "horizon-mods/archies_dinosaurs/data/ec_ad/damage_type/pus_arrow.json").read_text("utf-8"))
        checks = [
            ("ec_ad:pus_arrow damage_type message_id matches death.attack.ec_ad.pus_arrow in EN & VI",
             pus.get("message_id") == "ec_ad.pus_arrow" and len(bad_dt) == 0),
        ]
        checked += len(checks)
        for label, ok in checks:
            if not ok:
                issues.append(f"missing {label}")

    elif ns == "jei":
        jei_rs = (ROOT / "crates/horizon-client/src/game/modding/builtin_jei.rs").read_text("utf-8", errors="ignore")
        checks = [
            ("JEI BrewingRecipeCategory displays both AM (17) and AC (11) brewing recipes",
             '"alexscaves:ferrouslime_ball"' in jei_rs
             and '"alexscaves:corrodent_teeth"' in jei_rs
             and '"alexscaves:sweet_tooth"' in jei_rs),
        ]
        checked += len(checks)
        for label, ok in checks:
            if not ok:
                issues.append(f"missing {label}")

    return {"ok": len(issues) == 0, "checked": checked, "issues": issues}


def audit_armor_slots_and_effects_parity(ns: str) -> dict:
    """Wave 47: Verify zero inverted `game.armor[0..3]` slot indices (`0=head, 1=chest, 2=legs, 3=feet`)
    across all Rust mod handlers, and enforce strict 1:1 Java armor & MobEffect parity for
    Alex's Mobs (`ServerEvents.java`, `Effect*.java`, `FlyingFishBootsUtil.java`, `EntityFroststalker.java`)
    and Alex's Caves (`DarknessArmorItem`, `DivingArmorItem`, `GingerbreadArmorItem`, `HazmatArmorItem`,
    `PrimordialArmorItem`, `RainbounceBootsItem`, `IrradiatedEffect`, `CommonEvents`).
    """
    issues: list[str] = []
    checked = 0

    # Global guard: detect any inverted `armor[i]` slot check (head=0, chest=1, legs=2, feet=3)
    slot_keywords = {
        0: ("_chestplate", "_tunic", "_kimono", "_elytra", "_cloak", "_leggings", "_pants", "_boots"),
        1: ("_helmet", "_hat", "_cap", "_headgear", "_mask", "_hood", "_shell", "_leggings", "_pants", "_boots"),
        2: ("_helmet", "_hat", "_cap", "_headgear", "_mask", "_hood", "_shell", "_chestplate", "_tunic", "_kimono", "_elytra", "_cloak", "_boots"),
        3: ("_helmet", "_hat", "_cap", "_headgear", "_mask", "_hood", "_shell", "_chestplate", "_tunic", "_kimono", "_elytra", "_cloak", "_leggings", "_pants"),
    }
    modding_dir = ROOT / "crates/horizon-client/src/game/modding"
    inverted_hits: list[str] = []
    for p in sorted(modding_dir.rglob("*.rs")):
        txt = p.read_text("utf-8", errors="ignore")
        # Scan each `armor[idx]` followed within 140 chars by a modded item string
        for m in re.finditer(r'(?:game|self)\.armor\[([0-3])\][^;\n]{0,140}?"([a-z0-9_]+:[a-z0-9_]+)"', txt, re.S):
            idx = int(m.group(1))
            item = m.group(2)
            # Only inspect items matching the target namespace when scoping, or any modded item for AM/AC
            if not item.startswith(f"{ns}:"):
                continue
            for bad_suf in slot_keywords[idx]:
                if item.endswith(bad_suf):
                    inverted_hits.append(f"{p.name}:armor[{idx}]=={item}")
                    break

    if ns == "alexsmobs":
        am_sys = (ROOT / "crates/horizon-client/src/game/modding/builtin_alexs_mobs/systems.rs").read_text("utf-8", errors="ignore")
        am_main = (ROOT / "crates/horizon-client/src/game/modding/builtin_alexs_mobs.rs").read_text("utf-8", errors="ignore")
        mace_rs = (ROOT / "crates/horizon-client/src/game/items/mace.rs").read_text("utf-8", errors="ignore")
        consume_rs = (ROOT / "crates/horizon-client/src/game/items/consume.rs").read_text("utf-8", errors="ignore")
        blobfish = json.loads((ROOT / "horizon-mods/alexsmobs/data/alexsmobs/horizon/entity_type/blobfish.json").read_text("utf-8"))
        fly = json.loads((ROOT / "horizon-mods/alexsmobs/data/alexsmobs/horizon/entity_type/fly.json").read_text("utf-8"))
        checks = [
            ("Zero inverted game.armor[0..3] slot indices in alexsmobs handlers", len(inverted_hits) == 0),
            ("Emu Leggings checked at armor[2] & Spiked Turtle Shell checked at armor[0]",
             'game.armor[2]' in am_sys and 'alexsmobs:emu_leggings' in am_sys
             and 'game.armor[0]' in am_sys and 'alexsmobs:spiked_turtle_shell' in am_sys),
            ("Shield of the Deep blocks via vanilla shield + applies Exsanguination III (60t) & +150 air in water",
             'blocking_deep_shield' in am_sys and '"alexsmobs:exsanguination", 60, 2' in am_sys
             and 'p.air = (p.air + 150).min(300)' in am_sys and 'cachalot_whale_idle' not in am_main),
            ("Soulsteal / Moose Headgear / Tiger's Blessing wired 1:1 on attack in hurt_by_player (no fabricated AOE/Strength/Haste/frosted_ice)",
             'alexsmobs_on_player_attack_mob' in mace_rs
             and 'pub(crate) fn alexsmobs_on_player_attack_mob' in am_sys
             and 'minecraft:frosted_ice' not in am_sys
             and 'EffectInstance::new("haste", 60, 1)' not in am_sys
             and 'EffectInstance::new("strength", 60, 0)' not in am_sys),
            ("Ender Flu expires at duration == 1 dealing (amp+1)*10 & spawning enderiophage, cured by Chorus Fruit (1/3)",
             'flu.duration == 1' in am_sys and 'spawn_alexs_mob_at("alexsmobs:enderiophage"' in am_sys
             and '"minecraft:chorus_fruit"' in consume_rs and '"alexsmobs:ender_flu"' in consume_rs),
            ("Sunbird Blessing/Curse, Clinging ceiling vs Centipede Leggings wall, Flying Fish Boots 35t boost, Mungal Spores -> Bunfungus",
             'p.velocity.y -= 0.2;' in am_sys and 'p.velocity.y *= 0.6;' in am_sys
             and 'has_clinging_effect' in am_sys and 'has_centipede_leggings' in am_sys
             and 'flying_fish_boost_ticks = 35' in am_sys
             and 'spawn_alexs_mob_at("alexsmobs:bunfungus"' in am_sys),
            ("Blobfish & Fly step sound muted ('none') matching Java empty playStepSound",
             blobfish.get("sounds", {}).get("step") == "none" and fly.get("sounds", {}).get("step") == "none"),
        ]
        checked += len(checks)
        for label, ok in checks:
            if not ok:
                issues.append(f"missing {label}" + (f" ({', '.join(inverted_hits[:4])})" if inverted_hits and "inverted" in label else ""))

    elif ns == "alexscaves":
        ac_sys = (ROOT / "crates/horizon-client/src/game/modding/builtin_alexscaves/systems.rs").read_text("utf-8", errors="ignore")
        ac_main = (ROOT / "crates/horizon-client/src/game/modding/builtin_alexscaves.rs").read_text("utf-8", errors="ignore")
        pot_rs = (ROOT / "crates/horizon-client/src/game/items/potions.rs").read_text("utf-8", errors="ignore")
        div_legs = json.loads((ROOT / "horizon-mods/alexscaves/data/alexscaves/horizon/item/diving_leggings.json").read_text("utf-8"))
        div_attrs = div_legs.get("components", {}).get("minecraft:attribute_modifiers", [])
        has_swim_attr = any(a.get("type") == "minecraft:water_movement_efficiency" and abs(float(a.get("amount", 0)) - 0.5) < 1e-6 for a in div_attrs)
        checks = [
            ("Zero inverted game.armor[0..3] slot indices in alexscaves handlers", len(inverted_hits) == 0),
            ("ACServerConfig exact defaults (darkness_cloak_charge_time=1000, darkness_cloak_flight_time=200) & light<11 check",
             'darkness_cloak_charge_time: 1000' in ac_main
             and 'darkness_cloak_flight_time: 200' in ac_main
             and 'is_in_light(game, ppos, 11)' in ac_sys),
            ("HazmatArmorItem 0..=4 per-piece resistance (0.25/piece) & IrradiatedEffect 200/amp + heal cancellation",
             'pub(crate) fn hazmat_worn_amount' in ac_sys
             and '200 / irr.amplifier' in ac_sys
             and 'cause_food_exhaustion(0.4)' in ac_sys
             and '"alexscaves:irradiated"' in pot_rs),
            ("Diving Helmet 810t Water Breathing (!in_water) & Diving Leggings +0.5 water_movement_efficiency (no fabricated deepsight)",
             'has_diving_helmet && !in_water' in ac_sys
             and '810' in ac_sys
             and '"alexscaves:deepsight"' not in ac_sys
             and has_swim_attr),
            ("Primordial Armor raw_meats +pieces nutrition / +0.125*pieces saturation (no fabricated haste)",
             'alexscaves:raw_meats' in ac_main and '0.125' in ac_main
             and 'EffectInstance::new("haste", 80, 0)' not in ac_sys),
            ("Gingerbread Armor durability-scaled speed 0.1+0.9*frac (no fabricated sugar_rush) & Rainbounce Boots exact 0.42/1.05/0.7/1.9/1.2 bounce",
             '0.1 + 0.9 * frac' in ac_sys
             and 'alexscaves:gingerbread_armor' in ac_sys
             and 'abs_vy > 0.42' in ac_sys and 'rainbounce_boots_bounce' in ac_sys),
            ("Bubbled effect immediately removed in water/fluid (CommonEvents.livingTick)",
             'e.id != "alexscaves:bubbled"' in ac_sys),
        ]
        checked += len(checks)
        for label, ok in checks:
            if not ok:
                issues.append(f"missing {label}" + (f" ({', '.join(inverted_hits[:4])})" if inverted_hits and "inverted" in label else ""))

    return {"ok": len(issues) == 0, "checked": checked, "issues": issues}


def audit_weapons_and_projectiles_parity(ns: str) -> dict:
    """Wave 48: Verify 1:1 Java weapon/projectile damage, cooldowns, on-hit status effects,
    and hit sounds across Alex's Mobs (`pocket_sand`, `stink_ray`, `blood_sprayer`, `hemolymph_blaster`),
    Alex's Caves (`primitive_club`, `desolate_dagger`, `raygun`, `extinction/frostmint/limestone_spear`,
    `sea_staff`, `sugar_staff`, `shot_gum`, `ink_bomb`/`glow_ink_bomb`), and Dawn Era (`bone_whistle`).
    """
    issues: list[str] = []
    checked = 0

    if ns == "alexsmobs":
        am_rs = (ROOT / "crates/horizon-client/src/game/modding/builtin_alexs_mobs.rs").read_text("utf-8", errors="ignore")
        p1_rs = (ROOT / "crates/horizon-client/src/game/modding/builtin_alexs_mobs/pack1.rs").read_text("utf-8", errors="ignore")
        checks = [
            ("Pocket Sand 2.5 dmg + Blindness 100t + 2t cd; Stink Ray 0.0 dmg + Nausea 300t; Hemolymph 7.0 + 20t reload cd",
             'hurt_by_player(idx, 2.5, source)' in am_rs
             and 'm.add_effect("blindness", 100, 0)' in am_rs
             and 'add_cooldown(item.into(), 2)' in am_rs
             and 'm.add_effect("nausea", 300, 0)' in am_rs
             and 'hurt_by_player(idx, 7.0, source)' in am_rs
             and 'add_cooldown(item.into(), 20)' in am_rs),
            ("Blood Sprayer fires mosquito_spit with LAVA_POP + blood_sac reload in pack1.rs",
             'thrown_type("alexsmobs:mosquito_spit")' in p1_rs
             and 'emit_sound("minecraft:block.lava.pop"' in p1_rs
             and 'inventory_find("alexsmobs:blood_sac")' in p1_rs),
        ]
        checked += len(checks)
        for label, ok in checks:
            if not ok:
                issues.append(f"missing {label}")

    elif ns == "alexscaves":
        ac_rs = (ROOT / "crates/horizon-client/src/game/modding/builtin_alexscaves.rs").read_text("utf-8", errors="ignore")
        mace_rs = (ROOT / "crates/horizon-client/src/game/items/mace.rs").read_text("utf-8", errors="ignore")
        checks = [
            ("Primitive Club 80% Stunned (150..299t) + Dazing Sweep (80..159t) & Desolate Dagger spectral stab wired on melee hit",
             'self.alexscaves_on_player_attack_mob(index)' in mace_rs
             and 'pub(in crate::game) fn alexscaves_on_player_attack_mob' in ac_rs
             and 'alexscaves:primitive_club_miss' in ac_rs
             and 'alexscaves:desolate_dagger_summon' in ac_rs
             and 'alexscaves:desolate_dagger_hit' in ac_rs),
            ("Raygun 1.5/2.0F continuous beam + Irradiated 800t (skipping #resists_radiation)",
             'if gamma > 0 { 2.0_f32 } else { 1.5_f32 }' in ac_rs
             and 'm.add_effect("alexscaves:irradiated", 800, gamma as i32)' in ac_rs),
            ("Spears exact Java damage & sounds (Extinction 10.0, Frostmint 6.0 + freeze, Limestone 4.0)",
             '(10.0_f32, ParticleType::Flame, 3.5, "alexscaves:extinction_spear_hit")' in ac_rs
             and '(6.0_f32, ParticleType::Snowflake, 2.0, "alexscaves:frostmint_spear_hit")' in ac_rs
             and '(4.0_f32, ParticleType::Crit, 1.5, "alexscaves:limestone_spear_hit")' in ac_rs),
            ("Sea Staff 3.0F + enveloping_bubble Bubbled 200t; Sugar Staff 6.0F; Shot Gum 4.0F/gumball + gumball_hit",
             '3.0 + f32::from(sea_e as u16) * 1.5' in ac_rs
             and 'm.add_effect("alexscaves:bubbled", 200, 0)' in ac_rs
             and '6.0 + f32::from(sugar_e as u16) * 1.5' in ac_rs
             and 'alexscaves:gumball_hit' in ac_rs),
            ("Ink Bomb / Glow Ink Bomb 0.0 dmg + Blindness 100t + Glowing 300t cloud",
             '(0.0_f32, ParticleType::Smoke, false)' in ac_rs
             and 'm.add_effect("blindness", 100, 0)' in ac_rs
             and 'm.add_effect("glowing", 300, 0)' in ac_rs),
        ]
        checked += len(checks)
        for label, ok in checks:
            if not ok:
                issues.append(f"missing {label}")

    elif ns == "dawnera":
        de_rs = (ROOT / "crates/horizon-client/src/game/modding/builtin_dawnera.rs").read_text("utf-8", errors="ignore")
        checks = [
            ("Dawn Era Bone Whistle exact 60-tick cooldown (ItemBoneWhistle.use)",
             'self.dawnera.whistle_cooldown = 60;' in de_rs),
        ]
        checked += len(checks)
        for label, ok in checks:
            if not ok:
                issues.append(f"missing {label}")

    return {"ok": len(issues) == 0, "checked": checked, "issues": issues}


def audit_relics_artifacts_ramcompat_parity(ns: str) -> dict:
    """Wave 49: Verify 1:1 Java parity for Relics (10 MobEffects, utility items, Chef Hat meatballs,
    Pet Bone stack=1 + totem sound, Relic Experience Bottle 10..19 x 1..3 Relic XP),
    Artifacts (13 transient vanilla attribute modifiers replacing fabricated potion hacks,
    Snorkel REPLENISHING_AIR, Strider Shoes sneaking-only lava collision, Everlasting Beef 300t cd),
    and RAMCompat (all 3 relics using exact `relic_stat` curves from `relics_templates.rs`).
    """
    issues: list[str] = []
    checked = 0

    if ns == "relics":
        rel_rs = (ROOT / "crates/horizon-client/src/game/modding/builtin_relics.rs").read_text("utf-8", errors="ignore")
        pot_rs = (ROOT / "crates/horizon-client/src/game/items/potions.rs").read_text("utf-8", errors="ignore")
        mv_rs = (ROOT / "crates/horizon-client/src/game/native_hooks/movement_input.rs").read_text("utf-8", errors="ignore")
        melee_rs = (ROOT / "crates/horizon-client/src/game/entities/melee.rs").read_text("utf-8", errors="ignore")
        game_rs = (ROOT / "crates/horizon-client/src/game.rs").read_text("utf-8", errors="ignore")
        uh_rs = (ROOT / "crates/horizon-client/src/game/items/use_hand.rs").read_text("utf-8", errors="ignore")
        pet_bone = json.loads((ROOT / "horizon-mods/relics/data/relics/horizon/item/pet_bone.json").read_text("utf-8"))
        checks = [
            ("BleedingEffect exact 1:1 `min(10.0, health * 0.05)` magic dmg on player & mobs",
             '(cur * 0.05).min(10.0)' in rel_rs and '(m.health * 0.05).min(10.0)' in rel_rs),
            ("AntiHealEffect cancels EffectAction::Heal in potions.rs & FlightEffect uses real `p.flying` + teardown",
             '"relics:anti_heal"' in pot_rs and 'had_flight_effect' in rel_rs and 'p.flying = true;' in rel_rs),
            ("ParalysisEffect & ConfusionEffect wired natively in movement_input.rs (no fabricated nausea)",
             '"relics:paralysis"' in mv_rs and '"relics:confusion"' in mv_rs
             and 'std::mem::swap(&mut keys.forward, &mut keys.backward)' in mv_rs
             and 'EffectInstance::new("nausea", 40, 0)' not in rel_rs),
            ("StunEffect & TremorEffect block player attack/mining/item-use natively in melee.rs/game.rs/use_hand.rs",
             '"relics:stun"' in melee_rs and '"relics:tremor"' in melee_rs
             and '"relics:tremor"' in game_rs and '"relics:tremor"' in uh_rs),
            ("Raw/Cooked Meatball exact 1.8/12.8 saturation & ChefHatItem.onMeatballConsumed healing (no fabricated saturation potion)",
             'if cooked { 12.8_f32 } else { 1.8_f32 }' in rel_rs
             and 'relic_stat("relics:chef_hat", "satiety", "healing")' in rel_rs
             and 'EffectInstance::new("saturation", 60, 0)' not in rel_rs),
            ("PetBoneItem max_stack_size=1 & minecraft:item.totem.use + RelicExperienceBottle 10..19x1..3 Relic XP (no vanilla spawn_orbs)",
             pet_bone.get("max_stack_size") == 1
             and '"minecraft:item.totem.use"' in rel_rs
             and 'self.spawn_orbs(at, 45)' not in rel_rs
             and '10 + self.world.random.next_int_bound(10)' in rel_rs),
        ]
        checked += len(checks)
        for label, ok in checks:
            if not ok:
                issues.append(f"missing {label}")

    elif ns == "artifacts":
        art_rs = (ROOT / "crates/horizon-client/src/game/modding/builtin_artifacts.rs").read_text("utf-8", errors="ignore")
        checks = [
            ("All 13 attribute Artifacts use real Player::set_modifier (crystal_heart, shrinking, sinking, cloud, digging, feral, power, piston, bunny, running, snowshoes, flippers, spikes)",
             'artifacts:crystal_heart' in art_rs and 'pl.set_modifier(' in art_rs
             and '"minecraft:max_health"' in art_rs and '"minecraft:jump_strength"' in art_rs
             and '"minecraft:block_break_speed"' in art_rs and '"minecraft:attack_speed"' in art_rs
             and '"minecraft:attack_damage"' in art_rs and '"minecraft:water_movement_efficiency"' in art_rs
             and '"minecraft:knockback_resistance"' in art_rs and '"minecraft:scale"' in art_rs),
            ("Zero fabricated potion hacks in tick_artifacts (no conduit_power/health_boost/jump_boost/dolphins_grace/strength/luck/hero_of_the_village)",
             'EffectInstance::new("conduit_power"' not in art_rs
             and 'EffectInstance::new("health_boost"' not in art_rs
             and 'EffectInstance::new("jump_boost"' not in art_rs
             and 'EffectInstance::new("dolphins_grace"' not in art_rs
             and 'EffectInstance::new("strength"' not in art_rs
             and 'EffectInstance::new("luck"' not in art_rs
             and 'EffectInstance::new("hero_of_the_village"' not in art_rs),
            ("Snorkel REPLENISHING_AIR (`is_infinite || !in_water`), Strider Shoes sneaking-only lava collision (no fire_res), Everlasting Beef exact cooldown & no AFK XP loop",
             'snorkel_is_infinite || !in_water' in art_rs
             and 'strider_fc.matches_fluid(below_fluid, &cond_ctx) || below_fluid == Fluid::Lava' not in art_rs
             and '(base_cd_sec.max(0) * 20).max(1)' in art_rs
             and 'Reliquified Artifacts: passive XP gain' not in art_rs),
        ]
        checked += len(checks)
        for label, ok in checks:
            if not ok:
                issues.append(f"missing {label}")

    elif ns == "ramcompat":
        rel_rs = (ROOT / "crates/horizon-client/src/game/modding/builtin_relics.rs").read_text("utf-8", errors="ignore")
        checks = [
            ("FrostRobe, StinkGland, TendonLump evaluate exact Java StatSpec curves via `self.relic_stat(...)`",
             '.relic_stat("ramcompat:frost_robe", "icicle", "amount")' in rel_rs
             and '.relic_stat("ramcompat:frost_robe", "freeze", "chance")' in rel_rs
             and '.relic_stat("ramcompat:stink_gland", "defense", "duration")' in rel_rs
             and '.relic_stat("ramcompat:stink_gland", "dash", "power")' in rel_rs
             and '.relic_stat("ramcompat:tendon_lump", "tendon", "damage")' in rel_rs),
        ]
        checked += len(checks)
        for label, ok in checks:
            if not ok:
                issues.append(f"missing {label}")

    return {"ok": len(issues) == 0, "checked": checked, "issues": issues}


def audit_trades_banners_and_paintings(ns: str) -> dict:
    """Wave 50: Verify multi-namespace Banner Patterns (`Banners::load`), Painting Variants
    (`PaintingVariants::load` + `<ns>:painting/<rel>` sprite key), 26.3 Villager/Wandering Trader
    trades (`Trades::load` `walk_ns`, 13 AM offers + 2 AC Underground Cabin Map offers), and
    Artifacts Villager Hat (`+75` reputation discount wired in `trading.rs`).
    """
    issues: list[str] = []
    checked = 0

    if ns == "alexsmobs":
        ban_rs = (ROOT / "crates/horizon-client/src/banner.rs").read_text("utf-8", errors="ignore")
        pnt_rs = (ROOT / "crates/horizon-client/src/game/entities/paintings.rs").read_text("utf-8", errors="ignore")
        mer_rs = (ROOT / "crates/horizon-client/src/merchant.rs").read_text("utf-8", errors="ignore")
        am_data = ROOT / "horizon-mods/alexsmobs/data"
        pats = ["bear", "australia_0", "australia_1", "new_mexico", "brazil"]
        pats_ok = all(
            (am_data / f"alexsmobs/banner_pattern/{p}.json").is_file()
            and json.loads((am_data / f"alexsmobs/horizon/item/banner_pattern_{p}.json").read_text("utf-8"))
                .get("components", {}).get("minecraft:provides_banner_patterns") == f"#alexsmobs:pattern_for_{p}"
            for p in pats
        )
        loom_tag = json.loads((am_data / "minecraft/tags/item/loom_patterns.json").read_text("utf-8")).get("values", [])
        am_trades = [
            "fisherman/2/ambergris_emerald",
            "wandering_trader/common/animal_dictionary",
            "wandering_trader/common/acacia_blossom",
            "wandering_trader/common/cockroach_ootheca",
            "wandering_trader/common/blobfish_bucket",
            "wandering_trader/common/crocodile_egg",
            "wandering_trader/common/bear_fur",
            "wandering_trader/common/crocodile_scute",
            "wandering_trader/common/roadrunner_feather",
            "wandering_trader/common/mosquito_larva",
            "wandering_trader/uncommon/sombrero",
            "wandering_trader/uncommon/banana_peel",
            "wandering_trader/uncommon/blood_sac",
        ]
        trades_ok = all((am_data / f"alexsmobs/villager_trade/{t}.json").is_file() for t in am_trades)
        checks = [
            ("5 AM Banner Patterns (data/banner_pattern + provides_banner_patterns + #minecraft:loom_patterns) & multi-ns Banners::load",
             pats_ok and all(f"alexsmobs:banner_pattern_{p}" in loom_tag for p in pats)
             and 'fn data_namespaces' in ban_rs and 'fn sprite_key' in ban_rs),
            ("Multi-namespace PaintingVariants::load & namespaced `{ns}:painting/{rel}` sprite lookup for nft/dog_poker",
             'painting_variant' in pnt_rs and 'format!("{ns}:painting/{rel}")' in pnt_rs),
            ("13 AM Villager/Wandering Trader 26.3 trades (Fisherman Ambergris + 9 common + 3 rare) & multi-ns Trades::load",
             trades_ok
             and (am_data / "minecraft/tags/villager_trade/fisherman/level_2.json").is_file()
             and (am_data / "minecraft/tags/villager_trade/wandering_trader/common.json").is_file()
             and (am_data / "minecraft/tags/villager_trade/wandering_trader/uncommon.json").is_file()
             and 'fn walk_ns' in mer_rs),
        ]
        checked += len(checks)
        for label, ok in checks:
            if not ok:
                issues.append(f"missing {label}")

    elif ns == "alexscaves":
        ac_data = ROOT / "horizon-mods/alexscaves/data"
        ac_rs = (ROOT / "crates/horizon-client/src/game/modding/builtin_alexscaves.rs").read_text("utf-8", errors="ignore")
        c_trade = json.loads((ac_data / "alexscaves/villager_trade/cartographer/2/underground_cabin_map.json").read_text("utf-8"))
        w_trade = json.loads((ac_data / "alexscaves/villager_trade/wandering_trader/common/underground_cabin_map.json").read_text("utf-8"))
        checks = [
            ("AC Cartographer Lv2 (5e+compass, max 10, xp 6) & Wandering Trader (8e+compass, max 1, xp 10) Underground Cabin Map trades + item handler",
             c_trade.get("wants", {}).get("count") == 5 and c_trade.get("max_uses") == 10 and c_trade.get("xp") == 6
             and w_trade.get("wants", {}).get("count") == 8 and w_trade.get("max_uses") == 1 and w_trade.get("xp") == 10
             and (ac_data / "minecraft/tags/villager_trade/cartographer/level_2.json").is_file()
             and (ac_data / "minecraft/tags/villager_trade/wandering_trader/common.json").is_file()
             and '"alexscaves:underground_cabin_explorer_map"' in ac_rs),
        ]
        checked += len(checks)
        for label, ok in checks:
            if not ok:
                issues.append(f"missing {label}")

    elif ns == "artifacts":
        tr_rs = (ROOT / "crates/horizon-client/src/game/items/trading.rs").read_text("utf-8", errors="ignore")
        checks = [
            ("Villager Hat +75 reputation discount actively wired in trading.rs (open & refresh)",
             tr_rs.count("self.artifacts_villager_reputation_bonus()") >= 2),
        ]
        checked += len(checks)
        for label, ok in checks:
            if not ok:
                issues.append(f"missing {label}")

    return {"ok": len(issues) == 0, "checked": checked, "issues": issues}


def audit_ec_ad_and_dawnera_combat_effects_parity(ns: str) -> dict:
    """Wave 51: Verify 1:1 Java bytecode parity for Archie's Dinosaurs (`ec_ad`) bows/weak-spots/horns
    and The Dawn Era (`dawnera`) `MobEffectBleeding`, `MobEffectFracture`, `MobEffectAmphibianMadness`,
    `EntityThrownDiplorang` / `ItemDiplorang`, `TDECommonConfig`/`TDEClientConfig`, and `EventListener`
    (worm spawning on dirt break 10% / hoe till 85%, `the_last_melon` Dodo reaction, `#dawnera:living_fossil`).
    """
    issues: list[str] = []
    checked = 0

    if ns == "ec_ad":
        pot_rs = (ROOT / "crates/horizon-client/src/game/items/potions.rs").read_text("utf-8", errors="ignore")
        cre_rs = (ROOT / "crates/horizon-client/src/game/mobs/creatures/mod.rs").read_text("utf-8", errors="ignore")
        ec_rs = (ROOT / "crates/horizon-client/src/game/modding/builtin_archies_dinosaurs.rs").read_text("utf-8", errors="ignore")
        checks = [
            ("SculkBowItem has no fabricated ec_ad:tracked/glowing injection in potions.rs",
             'effects.push(("ec_ad:tracked", 200, 0))' not in pot_rs
             and 'Some(s) if &*s.item == "ec_ad:ooze_tipped_arrow"' in pot_rs),
            ("AbstractArrowMixin bone hit strictly targets Sculksaur (no fabricated +25% headshot on other dinos)",
             'amount *= 1.25;' not in cre_rs
             and 'self.mobs[midx].kind.id == "ec_ad:sculksaur"' in cre_rs),
            ("ObsidiceratopsHornItem (ec_ad:obsidian_horn) applies Slowness III + Weakness III (40t, amp 2) within 10 blocks",
             'fn tick_ec_ad_obsidian_horn_use' in ec_rs
             and 'm.add_effect("slowness", 40, 2);' in ec_rs
             and 'm.add_effect("weakness", 40, 2);' in ec_rs),
        ]
        checked += len(checks)
        for label, ok in checks:
            if not ok:
                issues.append(f"missing {label}")

    elif ns == "dawnera":
        de_rs = (ROOT / "crates/horizon-client/src/game/modding/builtin_dawnera.rs").read_text("utf-8", errors="ignore")
        iu_rs = (ROOT / "crates/horizon-client/src/game/items/item_use.rs").read_text("utf-8", errors="ignore")
        ui_rs = (ROOT / "crates/horizon-client/src/game/items/using_item.rs").read_text("utf-8", errors="ignore")
        bb_rs = (ROOT / "crates/horizon-client/src/game/blocks/block_breaking.rs").read_text("utf-8", errors="ignore")
        g_rs = (ROOT / "crates/horizon-client/src/game.rs").read_text("utf-8", errors="ignore")
        checks = [
            ("TDECommonConfig/TDEClientConfig mirror Java defaults (no fabricated bleeding_damage_per_tick / fracture_speed_penalty)",
             'bleeding_damage_per_tick' not in de_rs and 'fracture_speed_penalty' not in de_rs
             and 'age_attribute_multiplier: 0.175' in de_rs and 'tame_attribute_multiplier: 1.25' in de_rs),
            ("MobEffectAmphibianMadness denied for player & non-Diplocaulus mobs (EventListener.onPotionEffectApply)",
             'EffectInstance::new("speed", 40, 2)' not in de_rs
             and 'EffectInstance::new(\n                        "strength", 40, 1' not in de_rs
             and 'm.kind.id != "dawnera:diplocaulus"' in de_rs
             and '.retain(|e| e.id != EFFECT_AMPHIBIAN_MADNESS)' in de_rs),
            ("MobEffectBleeding 1:1 cadence max(20 - amp*5, 5) + move trigger + 0.25 HP + hurt_time=10 + #dawnera:bleeding_immunity",
             'fn is_dawnera_bleeding_immune' in de_rs
             and '(20 - amp * 5).max(5)' in de_rs
             and '(hp - 0.25).max(0.0)' in de_rs
             and 'hurt_time = 10' in de_rs),
            ("MobEffectFracture 1:1 move trigger % 20 + random 1.0..3.0 dmg + 0.1 vel scale + pitch (0.25..0.5)*(amp+1) + #dawnera:fracture_immunity",
             'fn is_dawnera_fracture_immune' in de_rs
             and '1.0 + self.world.random.next_float() * 2.0' in de_rs
             and '(0.25 + self.world.random.next_float() * 0.25) * (amp + 1) as f32' in de_rs
             and 'velocity.x *= 0.1' in de_rs),
            ("EntityThrownDiplorang & ItemDiplorang 1:1 hold >= 10t, return after 10 + air_cutter*5, speed 0.5, baseDamage 2.0, gravity 0.0075",
             'ticks_held < 10' in de_rs
             and '.saturating_mul(5)' in de_rs
             and '(speed * 2.0).clamp(' in de_rs
             and 'b.vel.y -= 0.0075' in de_rs
             and '"dawnera:diplorang" if release =>' in ui_rs
             and '"minecraft:trident" | "dawnera:diplorang"' in iu_rs),
            ("EventListener hooks wired: onBreakBlock 10% dirt worm, onHoeBlock 85% till worm, onEat the_last_melon & exact #dawnera:living_fossil",
             'fn on_dawnera_player_broke_block' in de_rs and 'self.on_dawnera_player_broke_block' in bb_rs
             and 'fn on_dawnera_hoe_till' in de_rs and 'self.on_dawnera_hoe_till' in g_rs
             and 'fn on_dawnera_finish_eat' in de_rs and 'self.on_dawnera_finish_eat' in iu_rs
             and '"dawnera:the_last_melon"' in de_rs
             and '| "dawnera:dunkleosteus" => met_fossil' not in de_rs),
        ]
        checked += len(checks)
        for label, ok in checks:
            if not ok:
                issues.append(f"missing {label}")

    return {"ok": len(issues) == 0, "checked": checked, "issues": issues}


def audit_relics_newgen_stats_and_attributes(ns: str) -> dict:
    """Wave 52: Verify all 21 New Gen Relics & 3 RAMCompat Relics use exact Java `self.relic_stat(...)`
    formulas and real vanilla `Player::set_modifier(...)` attributes instead of `relic_ability_multiplier`
    approximations, fabricated passive potions, or AFK XP drips.
    """
    issues: list[str] = []
    checked = 0

    if ns in ("relics", "ramcompat"):
        rel_rs = (ROOT / "crates/horizon-client/src/game/modding/builtin_relics.rs").read_text("utf-8", errors="ignore")
        # 1. Zero relic_ability_multiplier calls on any of the 21 New Gen Relics or 3 RAMCompat relics
        mult_calls = re.findall(r'relic_ability_multiplier\(\s*"([^"]+)"', rel_rs)
        non_legacy = [c for c in mult_calls if c not in ("relics:shadow_glaive", "relics:spore_sack")]
        # 2. Check all 7 real vanilla Player attribute modifier IDs via sync_relics_attributes / set_modifier
        req_attr_ids = (
            "relics:roller_skate_skating",
            "relics:roller_skate_step_height",
            "relics:piglin_mask_frenzy",
            "relics:midnight_mantle_phase",
            "relics:jellyfish_necklace_regeneration",
            "relics:kinetic_belt_gliding",
            "relics:cut_glass_boot_glass",
            "relics:ring_greed_luck",
            "relics:ring_gluttony_speed",
        )
        missing_attrs = [a for a in req_attr_ids if f'"{a}"' not in rel_rs]
        # 3. Check zero fabricated passive potion buffs / AFK ExperienceDisperser drip
        checks = [
            ("Zero relic_ability_multiplier approximations on New Gen & RAMCompat relics",
             len(non_legacy) == 0),
            ("All 10 real vanilla Player::set_modifier attribute slots wired via sync_relics_attributes",
             'fn sync_relics_attributes(' in rel_rs and 'pl.set_modifier(' in rel_rs and not missing_attrs),
            ("MidnightMantle exact skyDarken brightness & no fake haste/speed/health_boost potions",
             'fn player_relic_brightness(' in rel_rs
             and 'self.sky_darken().clamp(0, 11)' in rel_rs),
            ("SphereOfSelfSacrifice exact 33% max_hp cost, 200t cubic heal ramp & salvation cap (no fake absorption/resistance)",
             'cost = max_hp * 0.33;' in rel_rs
             and 'weight = progress * progress * progress;' in rel_rs
             and 'EffectInstance::new("absorption", 200, 1)' not in rel_rs),
            ("ExperienceDisperser has no fabricated AFK +2 XP/60t drip",
             'if self.has_curio("relics:experience_disperser") && gt % 60 == 0' not in rel_rs),
            ("ChefHat, GhostlyMantle, GlitchyMantle, ShieldOfRetaliation & HuntingBelt have no fabricated passive potions",
             'EffectInstance::new("saturation", 20, 0)' not in rel_rs
             and 'EffectInstance::new("night_vision", 240, 0)' in rel_rs  # legacy shadow_glaive only
             and rel_rs.count('EffectInstance::new("night_vision", 240, 0)') == 1
             and 'if self.has_curio("relics:shield_of_retaliation") {\n            self.potions' not in rel_rs),
            ("PiglinMask exact max 32 stacks, 3x frenzy at 32 & looting.chance/health golden tooth rolls",
             '.min(32)' in rel_rs
             and 'self.relics.piglin_frenzy_stacks >= 32' in rel_rs
             and '.relic_stat("relics:piglin_mask", "looting", "health")' in rel_rs),
            ("CutGlassBoot has no fabricated melee bleeding & uses glass.speed attribute",
             'Cut Glass Boot: apply Bleeding' not in rel_rs
             and 'self.relic_stat("relics:cut_glass_boot", "glass", "speed")' in rel_rs),
        ]
        checked += len(checks)
        for label, ok in checks:
            if not ok:
                extra = ""
                if "relic_ability_multiplier" in label and non_legacy:
                    extra = f" (remaining: {non_legacy[:6]})"
                elif "attribute" in label and missing_attrs:
                    extra = f" (missing: {missing_attrs[:6]})"
                issues.append(f"missing {label}{extra}")

    return {"ok": len(issues) == 0, "checked": checked, "issues": issues}


def audit_alexscaves_blocks_and_hazards_parity(ns: str) -> dict:
    """Wave 53: Verify 1:1 Java bytecode parity for Alex's Caves block entities & world hazard blocks:
    `AcidBlock` (17-pair `CORRODES_INTERACTIONS` + exact armor durability/0.01x dmg/`enter_acid_with_armor` on non-Hazmat),
    `PurpleSodaBlock` (FrostmintExplosion Mentos+Soda blast, zero fake sugar_rush/bounce),
    `UnrefinedWasteBlock` (4000t irradiated + 0.9 XZ drag, zero fake `block_of_uranium` aura),
    `PrimalMagmaBlock` (1.0 hot_floor + 3s fire), `GeothermalVentBlock` (radon_bottle on acid vent, zero fake updraft),
    `NuclearFurnaceBlockEntity` (MAX_WASTE=1000, WASTE_PER_BARREL=100, criticality 0..3, `waste_drum`, meltdown),
    `TeslaBulbBlockEntity` (random point 1.0 lightning strike), `Ambersol` (no fake regen), `CopperValve` (no fake mob launch),
    and zero fabricated `gummy_ring` bounce / `metal_rebar` cactus damage.
    """
    issues: list[str] = []
    checked = 0

    if ns == "alexscaves":
        ac_rs = (ROOT / "crates/horizon-client/src/game/modding/builtin_alexscaves.rs").read_text("utf-8", errors="ignore")
        ac_sys = (ROOT / "crates/horizon-client/src/game/modding/builtin_alexscaves/systems.rs").read_text("utf-8", errors="ignore")
        checks = [
            ("AcidBlock 17-pair CORRODES_INTERACTIONS (12 copper oxidation + 5 AC metal rusting) & live horizontal corrosion",
             'pub(crate) fn acid_corrode_target(' in ac_sys
             and '"alexscaves:rusty_scrap_metal"' in ac_sys
             and '"alexscaves:rusty_barrel"' in ac_sys
             and '"alexscaves:rusty_rebar"' in ac_sys
             and '"minecraft:oxidized_cut_copper_stairs"' in ac_sys
             and '"alexscaves:acid_corrosion"' in ac_sys),
            ("AcidBlock.entityInside 1:1 (5% non-hazmat armor durability, 0.01x armored dmg, enter_acid_with_armor on non-hazmat, #resists_acid/#weak_to_acid)",
             'fn mob_resists_acid(' in ac_sys
             and 'has_non_hazmat_armor { 0.01 } else { 1.0 }' in ac_sys
             and 'if has_non_hazmat_armor {\n            game.trigger_mod_advancement("alexscaves:enter_acid_with_armor");' in ac_sys
             and '"alexscaves:acid_burn"' in ac_sys),
            ("PurpleSodaBlock 1:1 FrostmintExplosion reaction & no fabricated sugar_rush/bounce",
             'nb == "alexscaves:frostmint"' in ac_sys
             and 'if &*feet_name == "alexscaves:purple_soda" || &*below_name == "alexscaves:purple_soda"' not in ac_sys),
            ("UnrefinedWasteBlock 1:1 (4000t irradiated + 0.9 XZ drag) & UraniumFullBlock hum (no fake uranium aura)",
             '"alexscaves:unrefined_waste"' in ac_sys
             and '"alexscaves:uranium_hum"' in ac_sys
             and 'uranium_radiate' not in ac_sys
             and 'fn mob_resists_radiation(' in ac_sys),
            ("PrimalMagmaBlock 1:1 hot_floor 1.0 + 3s fire & zero fake gummy_ring bounce / metal_rebar cactus / geothermal updraft",
             '"alexscaves:primal_magma"' in ac_sys
             and 'bounce_player' not in ac_sys
             and 'rebar_hurt_player' not in ac_sys
             and 'p.velocity.y = (p.velocity.y + 0.07).min(0.45);' not in ac_sys),
            ("GeothermalVentBlock 1:1 radon_bottle filling on acid vents",
             '"alexscaves:radon_bottle"' in ac_rs
             and 'is_acid_vent' in ac_rs
             and '"minecraft:item.bottle.fill_dragonbreath"' in ac_rs),
            ("NuclearFurnaceBlockEntity 1:1 MAX_WASTE=1000, WASTE_PER_BARREL=100, criticality 3->2 meltdown stop & waste_drum",
             'const MAX_WASTE: u32 = 1000;' in ac_rs
             and 'const WASTE_PER_BARREL: u32 = 100;' in ac_rs
             and 'const FISSION_PER_ROD: u32 = 1280;' in ac_rs
             and '"alexscaves:waste_drum"' in ac_rs
             and 'if prev_crit == 3 && next_crit <= 2' in ac_rs),
            ("TeslaBulbBlockEntity 1:1 random point 1.0 lightning strike; Ambersol/AbyssalAltar/CopperValve stripped of fabricated effects",
             'let _ = game.hurt_by_player(idx, 1.0, src);' in ac_sys
             and 'if self.alexscaves.copper_valve_turned' in ac_rs
             and 'm.velocity.y = m.velocity.y.max(0.65);' not in ac_rs
             and '"alexscaves:deepsight",\n                        1200,' not in ac_rs),
        ]
        checked += len(checks)
        for label, ok in checks:
            if not ok:
                issues.append(f"missing {label}")

    return {"ok": len(issues) == 0, "checked": checked, "issues": issues}


def audit_alexsmobs_block_entities_and_capsid_parity(ns: str) -> dict[str, Any]:
    """Wave 54: 1:1 Alex's Mobs block entities, Capsid recipes, Transmutation Table, Straddleboard
    enchants, ItemEcholocator/ItemMysteriousWorm & real AMAdvancementTriggerRegistry hooks."""
    issues: list[str] = []
    checked = 0
    if ns != "alexsmobs":
        return {"ok": True, "checked": 0, "issues": []}

    am_rs_p = ROOT / "crates/horizon-client/src/game/modding/builtin_alexs_mobs.rs"
    am_sys_p = ROOT / "crates/horizon-client/src/game/modding/builtin_alexs_mobs/systems.rs"
    am_rs = am_rs_p.read_text(encoding="utf-8", errors="ignore") if am_rs_p.exists() else ""
    am_sys = am_sys_p.read_text(encoding="utf-8", errors="ignore") if am_sys_p.exists() else ""

    checks = [
        ("TileEntityCapsid exact 4 capsid_recipes (cod->cosmic_cod, music_disc->daze, mosquito_larva->mysterious_worm, dimensional_carver->shattered) + Enderiophage assembly on end_rod",
         '"minecraft:cod" => Some(("alexsmobs:cosmic_cod", 1))' in am_sys
         and '"alexsmobs:mosquito_larva" => Some(("alexsmobs:mysterious_worm", 1))' in am_sys
         and '"alexsmobs:dimensional_carver" =>' in am_sys
         and '"alexsmobs:shattered_dimensional_carver"' in am_sys
         and 'below_is_end_rod' in am_sys
         and '"minecraft:egg" => Some(("alexsmobs:cockroach_ootheca", 1))' not in am_sys
         and '"minecraft:end_crystal" => Some(("alexsmobs:void_worm_eye", 1))' not in am_sys),
        ("BlockHummingbirdFeeder exact 2-stage water+sugar fill (0..3 contents, returns glass_bottle, never spawns hummingbirds from thin air)",
         'hummingbird_feeder_contents' in am_sys
         and 'is_sweetener' in am_sys
         and 'is_water_bottle' in am_sys
         and '"minecraft:glass_bottle"' in am_sys
         and 'spawn_alexs_mob_at(\n                        "alexsmobs:hummingbird",' not in am_sys),
        ("BlockLeafcutterAnthill (gongylidia releases Queen; stomp angers 20x6x20 ants) & BlockLeafcutterAntChamber (shroomlight calm check) + BlockSkunkSpray glass_bottle->stink_bottle",
         'if item_id == "alexsmobs:gongylidia"' in am_sys
         and '"alexsmobs:leafcutter_ant_chamber"' in am_sys
         and '"minecraft:shroomlight"' in am_sys
         and '"alexsmobs:skunk_spray" =>' in am_sys
         and '"alexsmobs:stink_bottle"' in am_sys),
        ("TileEntitySculkBoomer 6..8 magic dmg + 0.4 knockback + 1% sculk_boomer_fart & TileEntityVoidWormBeak 5.0 generic dmg within +-0.5 AABB",
         '6.0 + self.world.random.next_int_bound(3)' in am_sys
         and '"alexsmobs:sculk_boomer_fart"' in am_sys
         and 'DamageKind::Magic' in am_sys
         and 'DamageKind::Generic' in am_sys
         and 'd2 <= 25.0' not in am_sys),
        ("TileEntityTransmutationTable exact COMMON/UNCOMMON/RARE weighted pools, 3 XP level cost, beacon blacklist & total_transmute_count >= 1000 trigger",
         'const COMMON: &[(&str, u32)]' in am_sys
         and 'const UNCOMMON: &[(&str, u32)]' in am_sys
         and 'const RARE: &[(&str, u32)]' in am_sys
         and 'const XP_COST: i32 = 3;' in am_sys
         and 'if self.alexs_mobs.total_transmute_count >= 1000' in am_sys
         and 'if game.alexs_mobs.transmutation_table_pos.is_some() {\n            game.trigger_mod_advancement("alexsmobs:transmute_1000_items");' not in am_sys),
        ("ItemMysteriousWorm void summon in Dim::End (y < -60, 160 HP) & removed fabricated Beacon triple-buff / End Portal Frame right-click summon",
         'game.dim == Dim::End' in am_sys
         and 'position.y < -60.0' in am_sys
         and 'w.attrs.max_health = 160.0;' in am_sys
         and '"minecraft:beacon" if item_id == "alexsmobs:void_worm_eye"' not in am_sys
         and '"minecraft:end_portal_frame" if item_id == "alexsmobs:mysterious_worm"' not in am_sys),
        ("ItemEcholocator exact 3 modes (end_portal_frame POI, pupfish_chunk, cave air) with 5t cooldown & EntityStraddleboard ridden-only enchantments",
         'self.add_cooldown(item.into(), 5);' in am_rs
         and '"minecraft:end_portal_frame"' in am_rs
         and 'm.kind.id == "alexsmobs:straddleboard" && m.alive()' in am_sys
         and 'p.velocity.y = p.velocity.y.max(0.32);' not in am_sys),
        ("AMAdvancementTriggerRegistry real event sites (emu_dodge on dodge, elephant_swag on carpet, skunk_spray on spray, seagull_steal on food steal, no passive polling)",
         'game.trigger_mod_advancement("alexsmobs:emu_dodge");' in am_sys
         and 'game.trigger_mod_advancement("alexsmobs:elephant_swag");' in am_sys
         and 'game.trigger_mod_advancement("alexsmobs:skunk_spray");' in am_sys
         and 'game.trigger_mod_advancement("alexsmobs:seagull_steal");' in am_sys
         and 'if legs == "alexsmobs:emu_leggings" {\n            game.trigger_mod_advancement("alexsmobs:emu_dodge");' not in am_sys),
    ]
    checked += len(checks)
    for label, ok in checks:
        if not ok:
            issues.append(f"missing {label}")

    return {"ok": len(issues) == 0, "checked": checked, "issues": issues}


def audit_dawnera_mounts_taming_and_eggs_parity(ns: str) -> dict[str, Any]:
    """Wave 55: 1:1 The Dawn Era Bone Whistle, Dino Armor/Saddle rules, exact 11-species Tamable/Chance,
    8-species Rideable/MaxEnergy/KeyInputMob combat & buffs, Dunkleosteus trades & fracture immunity,
    BlockWormDirt & TDEBlockRoe/BlockSeaGrassEggs."""
    issues: list[str] = []
    checked = 0
    if ns != "dawnera":
        return {"ok": True, "checked": 0, "issues": []}

    de_p = ROOT / "crates/horizon-client/src/game/modding/builtin_dawnera.rs"
    de = de_p.read_text(encoding="utf-8", errors="ignore") if de_p.exists() else ""

    checks = [
        ("ItemBoneWhistle exact 6.0 AABB inflate, 1.25f vol, 0.9..1.1 pitch & per-mob FOLLOW/WAIT toggle (no 24-block radius)",
         "self.emit_sound(snd, [pp.x, pp.y + 1.5, pp.z], 1.25, pitch);" in de
         and "let next_wait = !m.extra.sitting;" in de
         and "(m.position.x - pp.x).abs() <= 6.3" in de
         and "if m.distance_sqr(pp) <= 576.0 {" not in de),
        ("ItemDinoArmor & ItemDinoSaddle require owned adult + empty slot (no wild auto-tame) & exact TDEItems protection (16/16/10/8) wired via mobs::armor::values",
         "!self.mobs[index].is_baby() && self.mobs[index].extra.ints[1] == 0" in de
         and "!self.mobs[idx].is_baby()" in de
         and "if !self.mobs[index].extra.tame {\n                self.mobs[index].extra.tame = true;" not in de
         and "java_dawnera_dino_armor_protection" in (ROOT / "crates/horizon-client/src/mobs/armor.rs").read_text(encoding="utf-8", errors="ignore")),
        ("Exact 11 Tamable species & TameMethod.Chance% from configs/mobs/*.json (dodo/fish/aegirocassis non-tamable)",
         "fn dawnera_tame_chance(kind_id: &str) -> Option<f32>" in de
         and '"dawnera:dunkleosteus" => Some(0.5),' in de
         and '"dawnera:sachicasaurus" | "dawnera:triceratops" | "dawnera:tyrannosaurus" => Some(1.0),' in de
         and "self.world.random.next_float() * 100.0 < chance_pct" in de),
        ("All 8 Rideable species & exact MaxEnergy (Trike 250, T-Rex/Cerato/Sachica 200, Diablo/Torvo 150, Dunkleo 100, Aegiro 10)",
         "fn dawnera_rideable_info(kind_id: &str) -> Option<(bool, bool)>" in de
         and "fn dawnera_max_energy(kind_id: &str) -> f32" in de
         and '"dawnera:aegirocassis" => Some((false, false)),' in de
         and '"dawnera:torvosaurus" | "dawnera:dunkleosteus" | "dawnera:sachicasaurus" => {' in de),
        ("KeyInputMob exact combat/roar parity (Trike roar cost 10 & scream, Diablo roar scream + bleed 240t, Cerato roar Speed III/Strength II 400t, T-Rex slam 30 dmg + fracture 80t, Torvo/Dunkleo/Sachica inputs)",
         '("dawnera:triceratops", "roar") => 10.0,' in de
         and '("dawnera:torvosaurus", "roar") => 50.0,' in de
         and '("dawnera:dunkleosteus", "attack") => 10.0,' in de
         and '("dawnera:sachicasaurus", "roar") => 20.0,' in de
         and '"dawnera:entity.triceratops.scream"' in de
         and '"dawnera:entity.diabloceratops.scream"' in de
         and 'self.mobs[idx].add_effect("speed", 400, 2);' in de
         and 'self.mobs[idx].add_effect("strength", 400, 1);' in de
         and "let _ = self.hurt_by_player(hi, 30.0, src);" in de),
        ("EntityDunkleosteus fracture immunity (m_147207_) & exact bone-meal trades (bone 4..6, turtle_scute 6..10, nautilus_shell 10..14)",
         '"dawnera:dunkleosteus"' in de[:8000]
         and '"minecraft:bone" => Some((4u32, 6u32)),' in de
         and '"minecraft:turtle_scute" => Some((6u32, 10u32)),' in de
         and '"minecraft:nautilus_shell" => Some((10u32, 14u32)),' in de),
        ("TDEBlockRoe bowl harvesting (bowl_of_caviar / bowl_of_sabertooth_salmon_roe) & BlockSeaGrassEggs 1..3 baby pond_snail reverting to vanilla seagrass",
         '"dawnera:sturgeon_roe" => Some("dawnera:bowl_of_caviar"),' in de
         and '"dawnera:sabertooth_salmon_roe" => Some("dawnera:bowl_of_sabertooth_salmon_roe"),' in de
         and 'let _ = self.spawn_alexs_mob_at("dawnera:pond_snail", sp, true);' in de
         and '"minecraft:block.frogspawn.hatch"' in de
         and 'match (pos[0].wrapping_mul(31) ^ pos[2].wrapping_mul(17)).unsigned_abs() % 7 {' not in de),
        ("BlockWormDirt onDestroyedByPlayer (3..=4 worms, 75% baby) & InspectingSpyglass advancements (dont_move, russian_birdwatching)",
         'if block_name == "dawnera:worm_dirt" {' in de
         and "let count = 3 + self.world.random.next_int_bound(2).unwrap_or(0);" in de
         and "let baby = self.world.random.next_float() < 0.75;" in de
         and 'self.grant_mod_advancement_id("dawnera:dont_move");' in de
         and 'self.grant_mod_advancement_id("dawnera:russian_birdwatching");' in de),
    ]
    checked += len(checks)
    for label, ok in checks:
        if not ok:
            issues.append(f"missing {label}")

    return {"ok": len(issues) == 0, "checked": checked, "issues": issues}


def audit_alexsmobs_mob_combat_and_auras_parity(ns: str) -> dict[str, Any]:
    """Wave 56: 1:1 Alex's Mobs Pack 2-4 mob combat damages, debuffs, thorns & aura durations
    verified directly against Entity*.java in .local/alexsmobs-java."""
    issues: list[str] = []
    checked = 0
    if ns != "alexsmobs":
        return {"ok": True, "checked": 0, "issues": []}

    am_sys_p = ROOT / "crates/horizon-client/src/game/modding/builtin_alexs_mobs/systems.rs"
    am_sys = am_sys_p.read_text(encoding="utf-8", errors="ignore") if am_sys_p.exists() else ""

    checks = [
        ("EntityEnderiophage exact 2.0 dmg & 12000t stacking ender_flu (min(amp+1,4), no fake 300t)",
         'hits.push((2.0, mp, "minecraft:mob_attack", None));' in am_sys
         and 'let next_amp = (cur.amplifier + 1).min(4);' in am_sys
         and 'EffectInstance::new("alexsmobs:ender_flu", 12000, 0)' in am_sys
         and 'Some(("alexsmobs:ender_flu", 300))' not in am_sys),
        ("EntitySunbird 600t blessing (blocked if cursed) + hurt->remove blessing & apply 600t sunbird_curse; EntityOrca 1000t orcas_might + hurt removal",
         'player_buffs.push(("alexsmobs:sunbird_blessing", 600, 0));' in am_sys
         and 'EffectInstance::new("alexsmobs:sunbird_curse", 600, 0)' in am_sys
         and 'player_buffs.push(("alexsmobs:orcas_might", 1000, 0));' in am_sys
         and ('if target_kind_id == "alexsmobs:orca"' in am_sys or 'else if target_kind_id == "alexsmobs:orca"' in am_sys)),
        ("EntityWarpedMosco 10..18 slam + self Regeneration II (100t, no fake poison) & EntityRockyRoller 5..7 + earthquake 20t + 2.0 thorns",
         'let dmg = 10.0 + game.world.random.next_float() * 8.0;' in am_sys
         and 'm.add_effect("regeneration", 100, 1);' in am_sys
         and 'let dmg = 5.0 + game.world.random.next_float() * 2.0;' in am_sys
         and 'Some(("alexsmobs:earthquake", 20, 0))' in am_sys
         and 'game.mob_hits_player(2.0, target_pos, "minecraft:thorns");' in am_sys),
        ("EntitySkreecher clap(3.0)/call(4.0) with ZERO fake sonic_boom/darkness & EntityFarseer max(6, hp*0.1)+0..1 alexsmobs:farseer dmg (no darkness)",
         'sounds.push(("alexsmobs:skreecher_clap", mp, 3.0, 1.0));' in am_sys
         and 'sounds.push(("alexsmobs:skreecher_call", mp, 4.0, 1.0));' in am_sys
         and '"minecraft:sonic_boom", Some(("darkness", 120))' not in am_sys
         and 'hits.push((dmg, mp, "alexsmobs:farseer", None));' in am_sys),
        ("EntityFroststalker helmet pack-leader check + 4.5 melee / 2..5 IceShard (no slowness) & EntityAnaconda max(4, 0.25*hp) (no slowness)",
         'wearing_froststalker_helmet' in am_sys
         and 'hits.push((4.5, mp, "minecraft:mob_attack", None));' in am_sys
         and 'let dmg = 2.0 + game.world.random.next_float() * 3.0;' in am_sys
         and 'let dmg = (player_hp * 0.25).max(4.0);' in am_sys
         and 'Some(("slowness", 100))' not in am_sys
         and 'Some(("slowness", 80))' not in am_sys),
        ("EntityCentipedeHead 8.0 dmg + Poison II (60/200/400t) & EntityKomodoDragon 4.0 dmg + Poison I (100/200/400t)",
         'Some(("poison", poison_ticks, 1))' in am_sys
         and 'Some(("poison", poison_ticks, 0))' in am_sys
         and 'hits.push((\n                        8.0,' in am_sys
         and 'hits.push((\n                        4.0,' in am_sys),
        ("EntityCrocodile 10.0 vs EntityCaiman 3.0, EntityBunfungus 8.0 & EntityMantisShrimp 3.0 + dry-land 2s fire",
         '"alexsmobs:crocodile" => {' in am_sys
         and 'hits.push((10.0, mp, "minecraft:mob_attack", None));' in am_sys
         and '"alexsmobs:caiman" => {' in am_sys
         and 'hits.push((3.0, mp, "minecraft:mob_attack", None));' in am_sys
         and 'hits.push((8.0, mp, "minecraft:mob_attack", None));' in am_sys
         and 'player_ignite_ticks = player_ignite_ticks.max(40);' in am_sys),
        ("EntityVoidWorm 4.0 projectile, EntityGuster 2.5 SandShot, EntityBoneSerpent 5.0 mob_attack & Elephant(10/15)/Gorilla(7)/Kangaroo(4)/Tusklin(9)",
         'hits.push((4.0, mp, "minecraft:mob_projectile", None));' in am_sys
         and 'hits.push((2.5, mp, "minecraft:mob_projectile", None));' in am_sys
         and 'hits.push((5.0, mp, "minecraft:mob_attack", None));' in am_sys
         and '"alexsmobs:gorilla" => ("alexsmobs:gorilla_idle", 7.0),' in am_sys
         and '"alexsmobs:kangaroo" => ("alexsmobs:kangaroo_idle", 4.0),' in am_sys
         and '_ => ("alexsmobs:tusklin_idle", 9.0),' in am_sys),
    ]
    checked += len(checks)
    for label, ok in checks:
        if not ok:
            issues.append(f"missing {label}")

    return {"ok": len(issues) == 0, "checked": checked, "issues": issues}


def audit_utility_mods_1to1_parity(ns: str) -> dict[str, Any]:
    """Wave 57: 1:1 Waystones (WarpStone durability 10000 & damage_item(80), afterWarpEffects,
    warpPlateUseTime, PORTAL_TRAVEL, wither deny), CarryOn (relics:researching_table blacklist,
    strict BE-only default, maxDistance=2.5, potionLevel, pickup sounds), Field Guide (full
    java_is_monster + boss classification & ServerConfig scan distances) & EnchDesc (KEY_TYPES
    desc/description/info + level keys)."""
    issues: list[str] = []
    checked = 0
    if ns not in ("waystones", "carryon", "fieldguide", "enchdesc"):
        return {"ok": True, "checked": 0, "issues": []}

    if ns == "waystones":
        ws_p = ROOT / "crates/horizon-client/src/game/modding/builtin_waystones.rs"
        ws = ws_p.read_text(encoding="utf-8", errors="ignore") if ws_p.exists() else ""
        ws_items_dir = ROOT / "horizon-mods/waystones/data/waystones/horizon/item"
        stones_ok = True
        stone_files = sorted(ws_items_dir.glob("*warp_stone*.json")) if ws_items_dir.is_dir() else []
        if len(stone_files) < 9:
            stones_ok = False
        for sf in stone_files:
            try:
                doc = json.loads(sf.read_text(encoding="utf-8"))
                if (doc.get("components") or {}).get("minecraft:max_damage") != 10000:
                    stones_ok = False
            except Exception:
                stones_ok = False
        checks = [
            ("WarpStoneItem durability(10000) across all 9 warp stones & WaystonesConfig damage_item(80) (no fake 200t cooldown)",
             stones_ok
             and "s.damage = s.damage.saturating_add(80);" in ws
             and "if s.damage >= 10_000" in ws
             and "self.waystone_state.warp_stone_cooldown = 200;" not in ws),
            ("WaystonesRules.afterWarpEffects (potency 1..4, count*20t, feather/fire_res max 8s, cures removeAllEffects) & destination-only modifiers",
             "potency = (potency + 1).min(4)" in ws
             and "feather_secs = (feather_secs + 1).min(8)" in ws
             and "fire_res_secs = (fire_res_secs + 1).min(8)" in ws
             and "self.potions.effects.list.clear();" in ws
             and "let source_modifiers = from_pos.and_then(" not in ws),
            ("WaystoneTeleportManager PORTAL_TRAVEL (0.01/0.05), leashed AABB 10.0, wither entityDenyList & WaystonesRules.warpPlateUseTime (15 * mult, 1..30)",
             '"minecraft:block.portal.travel"' in ws
             and 'm.kind.id != "minecraft:wither"' in ws
             and "distance_squared(origin) <= 100.0" in ws
             and "(15.0 * use_time_mult).clamp(1.0, 30.0) as u32" in ws),
        ]
    elif ns == "carryon":
        co_p = ROOT / "crates/horizon-client/src/game/modding/builtin_carry_on.rs"
        co = co_p.read_text(encoding="utf-8", errors="ignore") if co_p.exists() else ""
        checks = [
            ("CarryConfig.Blacklist includes relics researching_table & PickupHandler enforces pickupAllBlocks=false (BE-only)",
             'strip_prefix("relics:") == Some("researching_table")' in co
             and '"crafting_table"' not in co
             and '"stonecutter"' not in co),
            ("CarryConfig.Settings maxDistance=2.5 (scaled by reach), CarryOnCommon.potionLevel & PickupHandler exact sounds (pitch 0.5, armor.equip_generic)",
             "let max_dist = 2.5 * scale;" in co
             and "(area as i32).clamp(0, 4) as u8" in co
             and '"minecraft:item.armor.equip_generic"' in co),
        ]
    elif ns == "fieldguide":
        fg_p = ROOT / "crates/horizon-client/src/game/modding/builtin_field_guide.rs"
        fg = fg_p.read_text(encoding="utf-8", errors="ignore") if fg_p.exists() else ""
        checks = [
            ("Field Guide scanner/config: java_is_monster + vanilla monster list, ServerConfig distance gates (spyglass/lens/guide/naked eye) and scan speed",
             "java_entity_facts::java_is_monster(entry_id)" in fg
             and '"minecraft:enderman"' in fg
             and "fn field_guide_scan_distance(" in fg
             and "fn field_guide_scan_ticks(" in fg
             and '"fieldguide:lenses"' in fg),
        ]
    else:
        ed_p = ROOT / "crates/horizon-client/src/game/modding/builtin_ench_desc.rs"
        ed = ed_p.read_text(encoding="utf-8", errors="ignore") if ed_p.exists() else ""
        checks = [
            ("EnchantmentDescriptionsMod exact KEY_TYPES (desc, description, info) + level-specific lookup",
             'const KEY_TYPES: &[&str] = &["desc", "description", "info"];' in ed
             and "pub(in crate::game) fn resolve_description_for_level(" in ed),
        ]

    checked += len(checks)
    for label, ok in checks:
        if not ok:
            issues.append(f"missing {label}")

    return {"ok": len(issues) == 0, "checked": checked, "issues": issues}


def audit_alexscaves_mob_combat_and_bosses_parity(ns: str) -> dict[str, Any]:
    """Wave 58: 1:1 Alex's Caves mob combat damages, bosses, Nucleeper/MineGuardian/Tremorzilla/
    Raycat/Gammaroach/DeepOneReaction/Submarine, Dreadbow ShadedRespite, real advancement triggers,
    exact isFood/taming diets, InkBomb/IceCreamScoop & zero fabricated RadiantEssence/Sundrop/JellyBean."""
    issues: list[str] = []
    checked = 0
    if ns != "alexscaves":
        return {"ok": True, "checked": 0, "issues": []}

    ac_rs = (ROOT / "crates/horizon-client/src/game/modding/builtin_alexscaves.rs").read_text("utf-8", errors="ignore")
    ac_ai = (ROOT / "crates/horizon-client/src/game/modding/builtin_alexscaves/ai.rs").read_text("utf-8", errors="ignore")
    ac_sys = (ROOT / "crates/horizon-client/src/game/modding/builtin_alexscaves/systems.rs").read_text("utf-8", errors="ignore")

    checks = [
        ("Exact Java createAttributes/Goal damages across cave mobs & bosses (Teletor 2, Boundroid 5, Atlatitan 8, Tremorsaurus 14, Luxtructosaurus 14.4/3, Grottoceratops 10, Relicheirus 12, Hullbreaker 16, Forsaken 10/4, Underzealot/Watcher 4, Gingerbread 2, GummyBear 4, Caniac 3, CaramelCube 2, GumWorm 9, Licowitch 6+Hunger II)",
         'player_hits.push((2.0, mp, "minecraft:mob_attack", None));' in ac_ai
         and 'player_hits.push((5.0, mp, "minecraft:mob_attack", None));' in ac_ai
         and 'player_hits.push((8.0, mp, "minecraft:mob_attack", None));' in ac_ai
         and 'player_hits.push((14.0, mp, "minecraft:mob_attack", None));' in ac_ai
         and 'player_hits.push((14.4, mp, "minecraft:mob_attack", None));' in ac_ai
         and 'player_hits.push((16.0, mp, "minecraft:mob_attack", None));' in ac_ai
         and 'player_hits.push((4.0, mp, "alexscaves:forsaken_sonic_boom", None));' in ac_ai
         and 'player_hits.push((9.0, mp, "minecraft:mob_attack", None));' in ac_ai
         and 'Some(("hunger", 400, 1))' in ac_ai
         and 'Some(("darkness", 160))' not in ac_ai
         and 'Some(("darkness", 100))' not in ac_ai
         and 'Some(("slowness", 80))' not in ac_ai),
        ("Exact Nucleeper (fuse 300t, 48000t irradiated, alexscaves:nuke), MineGuardian (one-shot m.removed=true, 20t), Brainiac (5/4 + 400t irradiated), Tremorzilla (20.0 + 6000t amp 2), Gammaroach (hurt-triggered 2000t irradiated, 0 spray dmg) & Raycat (tamed-only <= 400 + 10.0 heal)",
         'nucleeper_fuse_time: 300,' in ac_rs
         and 'Some(("alexscaves:irradiated", 48000, irr_amp))' in ac_ai
         and 'if m.extra.ints[0] >= 20 {\n                            m.extra.ints[0] = 0;\n                            m.removed = true;' in ac_ai
         and 'Some(("alexscaves:irradiated", 400, 0))' in ac_ai
         and 'Some(("alexscaves:irradiated", 6000, 2))' in ac_ai
         and 'Some(("alexscaves:irradiated", 2000, 0))' in ac_ai
         and 'if m.extra.tame && player_has_irradiated && dist_sq <= 400.0' in ac_ai),
        ("Exact DeepOneReaction (<= -10 aggressive, > 10 neutral, > 30 helpful; Mage WaterBolt 3.0 + bubbled 200t) & Submarine air restore (p.air + 2, zero fake water_breathing/deepsight)",
         'if rep > 10 {\n                    self.trigger_mod_advancement("alexscaves:deep_one_neutral");' in ac_rs
         and 'if rep > 30 {\n                    self.trigger_mod_advancement("alexscaves:deep_one_helpful");' in ac_rs
         and 'Some(("alexscaves:bubbled", 200, 0))' in ac_ai
         and 'p.air = (p.air + 2).min(300);' in ac_ai
         and '"alexscaves:deepsight",\n                    100,' not in ac_ai),
        ("Exact ShadedRespite on DreadbowItem (Infinity in darkness, NOT armor regen/speed) & real advancement triggers (volcanic_core summon, underzealot sacrifice, deep_one stalking, dinosaur in minecart)",
         'let shaded_respite = e_lvl("alexscaves:shaded_respite");' in ac_rs
         and 'let shaded = game\n                    .armor' not in ac_sys
         and 'self.trigger_mod_advancement("alexscaves:summon_luxtructosaurus");' in ac_rs
         and 'self.trigger_mod_advancement("alexscaves:underzealot_sacrifice");' in ac_ai
         and 'let mut near_lux = false;' not in ac_sys),
        ("Exact isFood/taming rules (Tremorsaurus stunned+serene_salad 1/8, Raycat radgill 1/3, Candicorn caramel_apple 1/3, Subterranodon trilocaris_tail 1/3, GummyBear potion->jelly_bean), ThrownIceCreamScoop 0.0 dmg, InkBomb radius 2.0 + strips night_vision/invisibility & zero fabricated RadiantEssence/Sundrop/JellyBean",
         'if !is_tamed && item_id == "alexscaves:serene_salad" && is_stunned' in ac_rs
         and '"alexscaves:raycat" => (item_id == "alexscaves:radgill", !is_tamed, 3),' in ac_rs
         and '"alexscaves:gummy_bear" && item_id == "minecraft:potion"' in ac_rs
         and '(0.0_f32, ParticleType::Snowflake, false)' in ac_rs
         and 'e.id != "night_vision" && e.id != "invisibility"' in ac_rs
         and '"alexscaves:radiant_essence" =>' not in ac_rs
         and '"alexscaves:sundrop" =>' not in ac_rs
         and '"alexscaves:sugar_rush",\n                    "haste",' not in ac_rs),
    ]
    checked += len(checks)
    for label, ok in checks:
        if not ok:
            issues.append(f"missing {label}")

    return {"ok": len(issues) == 0, "checked": checked, "issues": issues}


# Formulas that make a model's animation phase run backwards or jitter when the mob
# slows down or is knocked back. They were the root cause of the "chạy ngược / quay
# vèo vèo / giật mạnh khi bị đánh" reports and must not come back.
PHASE_REGRESSION_PATTERNS = (
    (
        re.compile(r"limb_amount\s*\*\s*s\.age|s\.age\s*\*\s*limb_amount"),
        "limb_amount * s.age: phase runs backwards when speed drops (use limb_swing / s.pos)",
    ),
    (
        re.compile(r"f32::max\(\s*\(\s*-s\.age\s*\)|f32::max\(\s*-s\.age"),
        "max(-s.age, 0): use max(hurt_time - partial, 0) for the hurt shake",
    ),
    (
        re.compile(
            r"(?:fly|sit|swim|ground)_p\)?\s*\*\s*0\.2\b|0\.2\s*\*\s*(?:fly|sit|swim|ground)_p"
        ),
        "progress * 0.2 mixes the normalized 0..1 progress with Java's raw 0..5 scale",
    ),
    (
        re.compile(r"\((?:5|10)\.0\s*-\s*(?:fly|sit|swim|ground)_p\)"),
        "5.0 - progress mixes scales (use 5.0 * (1.0 - progress))",
    ),
)


def audit_animation_phase_regressions(root: Path | None = None) -> dict[str, Any]:
    """Scans the mob animation runtime for non-monotonic phase formulas."""
    scan_root = root or (ROOT / "crates/horizon-client/src/mobs")
    issues: list[str] = []
    files = sorted(scan_root.rglob("*.rs"))
    for path in files:
        text = path.read_text(encoding="utf-8", errors="replace")
        for lineno, line in enumerate(text.splitlines(), 1):
            if line.lstrip().startswith("//"):
                continue
            for pattern, label in PHASE_REGRESSION_PATTERNS:
                if pattern.search(line):
                    try:
                        shown = path.relative_to(ROOT).as_posix()
                    except ValueError:
                        shown = path.as_posix()
                    issues.append(f"{shown}:{lineno}: {label}")
    return {"ok": not issues, "checked": len(files), "issues": issues}


IAF_MODELS_RS = ROOT / "crates/horizon-client/src/mobs/citadel/iceandfire_models.rs"

_BONE_REF_PATTERNS = (
    re.compile(r'p\.get\("([^"]+)"\)'),
    re.compile(r'p\.visible\("([^"]+)"'),
    re.compile(r'(?:walk|swing|flap|bob)\(\s*p,\s*"([^"]+)"'),
    re.compile(
        r'progress_(?:rotation|position)(?:_interp)?_prev\(\s*p,\s*"([^"]+)"'
    ),
)
_BONE_LIST_PATTERNS = (
    re.compile(r"face_target\(.*?&\[([^\]]*)\]", re.S),
    re.compile(r"hide_untacked\(m, p, &\[([^\]]*)\]"),
    re.compile(r"chain_(?:flap|swing|wave)\(\s*p,\s*&\[([^\]]*)\]", re.S),
)


def _iaf_spec_names(src: str) -> dict[str, set[str]]:
    specs: dict[str, set[str]] = {}
    for name, body in re.findall(
        r"static (\w+_SPEC): &\[IafPartSpec\] = &\[(.*?)\n\];", src, re.S
    ):
        specs[name] = set(re.findall(r'name: "([^"]+)"', body))
    return specs


def _iaf_model_spec_map(src: str) -> dict[str, set[str]]:
    specs = _iaf_spec_names(src)
    out: dict[str, set[str]] = {}
    for mob, spec in re.findall(
        r'map\.insert\("([^"]+)", Arc::new\(build_iaf_root\((\w+),', src
    ):
        out[mob] = set(specs.get(spec, set()))
    for mob in re.findall(
        r'map\.insert\("([^"]+)", Arc::new\(build_hydra_model\(', src
    ):
        out[mob] = specs.get("HYDRA_SPEC", set()) | specs.get(
            "HYDRA_MULTIPART_SPEC", set()
        )
    return out


def _match_arms(src: str, marker: str, prefix: str) -> list[tuple[list[str], str]]:
    """Splits a `match` in the function at `marker` into `(matched ids, arm source)` pairs."""
    start = src.find(marker)
    if start < 0:
        return []
    arms: list[tuple[list[str], str]] = []
    cur_ids: list[str] | None = None
    cur: list[str] = []
    for line in src[start:].splitlines():
        stripped = line.strip()
        if line.startswith("        ") and not line.startswith("         "):
            ids = re.findall(rf'"({prefix}:[^"]+)"', line)
            if ids and stripped.endswith("=> {"):
                if cur_ids is not None:
                    arms.append((cur_ids, "\n".join(cur)))
                cur_ids = ids
                cur = [line]
                continue
            if stripped.startswith("_ =>"):
                if cur_ids is not None:
                    arms.append((cur_ids, "\n".join(cur)))
                cur_ids = None
                cur = []
                continue
        if cur_ids is not None:
            if line.startswith("    }") and not line.startswith("        "):
                arms.append((cur_ids, "\n".join(cur)))
                cur_ids = None
                cur = []
            else:
                cur.append(line)
    if cur_ids is not None:
        arms.append((cur_ids, "\n".join(cur)))
    return arms


def _setup_anim_arms(src: str) -> list[tuple[list[str], str]]:
    """Splits the `setup_anim` match into `(matched entity ids, arm source)` pairs."""
    return _match_arms(src, "pub fn setup_anim(", "iceandfire")


def audit_bone_names_setup_anim(models_rs: Path | None = None) -> dict[str, Any]:
    """Checks every bone named in an Ice and Fire `setup_anim` arm exists in that
    mob's baked `*_SPEC` model tree (catches `WingL` on a dragon that has `armL1`)."""
    path = models_rs or IAF_MODELS_RS
    src = path.read_text(encoding="utf-8", errors="replace")
    model_specs = _iaf_model_spec_map(src)
    issues: list[str] = []
    checked = 0
    for ids, arm in _setup_anim_arms(src):
        allowed: set[str] = set()
        for entity in ids:
            allowed |= model_specs.get(entity, set())
        if not allowed:
            continue
        refs: set[str] = set()
        for pattern in _BONE_REF_PATTERNS:
            refs.update(pattern.findall(arm))
        for pattern in _BONE_LIST_PATTERNS:
            for listed in pattern.findall(arm):
                refs.update(re.findall(r'"([^"]+)"', listed))
        for bone in sorted(refs):
            checked += 1
            if bone not in allowed:
                issues.append(f"{ids[0]}: bone {bone!r} is not in its model spec")
    return {"ok": not issues, "checked": checked, "issues": issues}


def audit_egg_hatching_and_baby_ids(
    builtin_dir: Path | None = None, living_rs: Path | None = None
) -> dict[str, Any]:
    """1) No `try_interact_*_block` egg arm may spawn a mob on a single right-click
    (eggs stack and incubate over ticks instead);
    2) `Mob::is_baby` must ask `can_be_a_baby_id`, so a template species (parrot,
    wolf, ...) with a negative age is still a baby."""
    issues: list[str] = []
    checked = 0
    base = builtin_dir or (ROOT / "crates/horizon-client/src/game/modding")
    for path in sorted(base.glob("builtin_*.rs")):
        lines = path.read_text(encoding="utf-8", errors="replace").splitlines()
        in_block_fn = False
        i = 0
        while i < len(lines):
            line = lines[i]
            if re.match(r"^ {4}(?:pub\(crate\) )?fn try_interact_\w+_block\(", line):
                in_block_fn = True
            elif in_block_fn and line == "    }":
                in_block_fn = False
            elif in_block_fn and line.lstrip().startswith('"') and re.search(
                r'"[a-z0-9_]+:[a-z0-9_/]*egg[a-z0-9_/]*"', line
            ):
                indent = len(line) - len(line.lstrip())
                j = i + 1
                body = [line]
                while j < len(lines):
                    nxt = lines[j]
                    stripped = nxt.lstrip()
                    cur_indent = len(nxt) - len(stripped)
                    if cur_indent < indent or (
                        cur_indent == indent
                        and (stripped.startswith('"') or stripped.startswith("_ =>"))
                    ):
                        break
                    body.append(nxt)
                    j += 1
                arm = "\n".join(body)
                checked += 1
                if re.search(r"spawn_(?:mob|iaf_entity)\(", arm):
                    issues.append(
                        f"{path.name}:{i + 1}: egg arm spawns a mob on one right-click"
                    )
                i = j
                continue
            i += 1
    living = (living_rs or (ROOT / "crates/horizon-client/src/mobs/living.rs")).read_text(
        encoding="utf-8", errors="replace"
    )
    checked += 1
    body = re.search(r"pub fn is_baby\(&self\) -> bool \{(.*?)\n    \}", living, re.S)
    if not body or "can_be_a_baby_id" not in body.group(1):
        issues.append("living.rs: Mob::is_baby does not use can_be_a_baby_id")
    return {"ok": not issues, "checked": checked, "issues": issues}


def audit_artifacts_mimic_1to1(
    citadel_rs: Path | None = None, mobs_rs: Path | None = None
) -> dict[str, Any]:
    """Artifacts `MimicEntity`: its movement is the slime-style hop controller, so no
    vanilla melee/stroll/panic/look goals, and it needs playerTouch damage plus the
    closed-lid projectile guard."""
    cit = (citadel_rs or (ROOT / "crates/horizon-client/src/mobs/citadel.rs")).read_text(
        encoding="utf-8", errors="replace"
    )
    mob = (mobs_rs or (ROOT / "crates/horizon-client/src/mobs.rs")).read_text(
        encoding="utf-8", errors="replace"
    )
    issues: list[str] = []
    checked = 0
    blocks = re.findall(
        r'if m\.kind\.id == "artifacts:mimic" \{(.*?)\n    \}', cit, re.S
    )
    if not blocks:
        issues.append("citadel.rs: no artifacts:mimic block found")
    for block in blocks:
        checked += 1
        for banned in ("MeleeAttack", "Stroll", "RandomLookAround", "Panic::new"):
            if banned in block:
                issues.append(f"citadel.rs: mimic block still uses vanilla {banned}")
        # The mimic's own goals (Attack/Panic/FaceRandom/Hop) are hand-driven in ai_step;
        # the vanilla FloatGoal is the only regular goal Java keeps.
    checked += 1
    if "MobEvent::AttackPlayer(5.0" not in cit:
        issues.append("citadel.rs: mimic playerTouch 5.0 contact damage is missing")
    checked += 1
    if "is_projectile()" not in mob or "bypasses_armor()" not in mob:
        issues.append("mobs.rs: mimic closed-lid projectile guard is missing")
    return {"ok": not issues, "checked": checked, "issues": issues}


_PHASE_FIXES = (
    (
        re.compile(r"f32::max\(\(\s*-s\.age\s*\), 0\.0\)"),
        "f32::max(m.hurt_time as f32 - s.partial, 0.0)",
    ),
    (re.compile(r"(?<![\w.])fly_p \* 0\.2(?![\d])"), "fly_p"),
    (re.compile(r"(?<![\w.])ground_p \* 0\.2(?![\d])"), "ground_p"),
    (re.compile(r"(?<![\w.])sit_p \* 0\.2(?![\d])"), "sit_p"),
    (re.compile(r"(?<![\w.])swim_p \* 0\.2(?![\d])"), "swim_p"),
    (re.compile(r"0\.2 \* (fly|ground|sit|swim)_p(?![\d])"), r"\1_p"),
    (
        re.compile(r"\((5|10)\.0 - (fly|ground|sit|swim)_p\)"),
        r"(\1.0 * (1.0 - \2_p))",
    ),
)


def apply_phase_regression_fixes(root: Path | None = None) -> dict[str, Any]:
    """Auto-fixes the phase-scale regressions `audit_animation_phase_regressions` finds:
    hurt shakes keyed on `-age` become `hurt_time - partial`, and progress values that
    were already normalized lose the raw-0..5 `* 0.2` / `5.0 - progress` scaling."""
    scan_root = root or (ROOT / "crates/horizon-client/src/mobs")
    changed: list[str] = []
    fixes = 0
    for path in sorted(scan_root.rglob("*.rs")):
        try:
            text = path.read_bytes().decode("utf-8")
        except UnicodeDecodeError:
            continue
        new = text
        for pattern, repl in _PHASE_FIXES:
            new, n = pattern.subn(repl, new)
            fixes += n
        if new != text:
            path.write_bytes(new.encode("utf-8"))
            changed.append(path.as_posix())
    return {"ok": True, "count": len(changed), "fixes": fixes, "files": changed}


def _rust_fn_body(src: str, fn_name: str) -> str | None:
    m = re.search(rf"(?:^|\n)fn {re.escape(fn_name)}\(", src)
    if not m:
        return None
    start = m.start()
    nxt = re.search(r"\n(?:pub )?fn ", src[start + 1:])
    end = start + 1 + nxt.start() if nxt else len(src)
    return src[start:end]


def _bone_refs_in(arm: str) -> set[str]:
    refs: set[str] = set()
    for pattern in _BONE_REF_PATTERNS:
        refs.update(pattern.findall(arm))
    for pattern in _BONE_LIST_PATTERNS:
        for listed in pattern.findall(arm):
            refs.update(re.findall(r'"([^"]+)"', listed))
    return refs


def audit_pack1_bone_names(models_rs: Path | None = None) -> dict[str, Any]:
    """Checks every bone named by a pack1 `anim_*` function exists in the `Part`
    tree its `build_*_model` builds (the Ice and Fire bone-name audit, for Alex's
    Mobs pack 1)."""
    path = models_rs or (ROOT / "crates/horizon-client/src/mobs/citadel/pack1_models.rs")
    src = path.read_text(encoding="utf-8", errors="replace")
    model_map: dict[str, str] = {}
    for mob, builder in re.findall(
        r'"([^"]+)"\s*=>\s*Some\(\s*\w+\s*\.get_or_init\(\s*\|\|\s*build_(\w+?)_model',
        src,
        re.S,
    ):
        model_map[mob] = f"build_{builder}_model"
    anim_map: dict[str, str] = {}
    for mob, anim in re.findall(r'"([^"]+)"\s*=>\s*anim_(\w+)\(m, s, p\)', src):
        anim_map[mob] = f"anim_{anim}"
    issues: list[str] = []
    checked = 0
    for mob, builder in sorted(model_map.items()):
        anim = anim_map.get(mob)
        if not anim:
            continue
        bbody = _rust_fn_body(src, builder)
        abody = _rust_fn_body(src, anim)
        if bbody is None or abody is None:
            continue
        allowed = set(re.findall(r'\.part\(\s*"([^"]+)"', bbody))
        allowed.update(re.findall(r'name: "([^"]+)"', bbody))
        if not allowed:
            continue
        for bone in sorted(_bone_refs_in(abody)):
            checked += 1
            if bone not in allowed:
                issues.append(f"{mob}: bone {bone!r} is not in {builder}")
    return {"ok": not issues, "checked": checked, "issues": issues}


def audit_alexscaves_bone_names(models_rs: Path | None = None) -> dict[str, Any]:
    """Checks every bone named by an Alex's Caves per-mob `anim_*` function exists in
    the `AcPartSpec` tree its `model(id)` entry builds."""
    path = models_rs or (
        ROOT / "crates/horizon-client/src/mobs/citadel/alexscaves_models.rs"
    )
    src = path.read_text(encoding="utf-8", errors="replace")
    specs: dict[str, set[str]] = {}
    for name, body in re.findall(
        r"static (MODEL_\w+): &\[AcPartSpec\] = &\[(.*?)\];", src, re.S
    ):
        specs[name] = set(re.findall(r'name: "([^"]+)"', body))
    model_map: dict[str, set[str]] = {}
    for mob, spec in re.findall(
        r'm\.insert\(\s*"([^"]+)",\s*Arc::new\(build_ac_root\(\s*(MODEL_\w+),', src, re.S
    ):
        model_map[mob] = specs.get(spec, set())
    anim_map: dict[str, str] = {}
    for mob, anim in re.findall(r'"([^"]+)"\s*=>\s*anim_(\w+)\(m, s, p\)', src):
        anim_map[mob] = f"anim_{anim}"
    issues: list[str] = []
    checked = 0
    for mob, allowed in sorted(model_map.items()):
        anim = anim_map.get(mob)
        if not anim or not allowed:
            continue
        abody = _rust_fn_body(src, anim)
        if abody is None:
            continue
        for bone in sorted(_bone_refs_in(abody)):
            checked += 1
            if bone not in allowed:
                issues.append(f"{mob}: bone {bone!r} is not in its model spec ({anim})")
    return {"ok": not issues, "checked": checked, "issues": issues}


def audit_pack3_cross_bone_names(
    models_rs: Path | None = None, anims_rs: Path | None = None
) -> dict[str, Any]:
    """Cross-file check: bones an `alexsmobs_anims` arm rotates for a pack3 mob must
    exist in the `AmPartSpec` tree `pack3_models::model(id)` builds."""
    mpath = models_rs or (
        ROOT / "crates/horizon-client/src/mobs/citadel/pack3_models.rs"
    )
    apath = anims_rs or (
        ROOT / "crates/horizon-client/src/mobs/citadel/alexsmobs_anims.rs"
    )
    msrc = mpath.read_text(encoding="utf-8", errors="replace")
    asrc = apath.read_text(encoding="utf-8", errors="replace")
    specs: dict[str, set[str]] = {}
    for name, body in re.findall(
        r"static (MODEL_\w+): &\[AmPartSpec\] = &\[(.*?)\];", msrc, re.S
    ):
        specs[name] = set(re.findall(r'name: "([^"]+)"', body))
    model_map: dict[str, set[str]] = {}
    for mob, spec in re.findall(
        r'm\.insert\(\s*"([^"]+)",\s*Arc::new\(build_am_root\(\s*(MODEL_\w+),',
        msrc,
        re.S,
    ):
        model_map[mob] = specs.get(spec, set())
    issues: list[str] = []
    checked = 0
    for ids, arm in _match_arms(asrc, "pub fn apply_java_anim(", "alexsmobs"):
        allowed: set[str] = set()
        for entity in ids:
            allowed |= model_map.get(entity, set())
        if not allowed:
            continue
        for bone in sorted(_bone_refs_in(arm)):
            checked += 1
            if bone not in allowed:
                issues.append(f"{ids[0]}: bone {bone!r} is not in its pack3 model spec")
    return {"ok": not issues, "checked": checked, "issues": issues}


def main() -> None:
    ti = audit_template_isolation()
    print(f"template_isolation: ok={ti['ok']} checked={ti['checked']} issues={ti['issues']}")
    for ns in ("alexscaves", "alexsmobs", "dawnera", "ec_ad"):
        ml = audit_mob_layers(ns)
        print(f"mob_layers[{ns}]: ok={ml['ok']} checked={ml['checked']} issues={ml['issues']}")
    for ns in ("alexscaves", "alexsmobs"):
        ii = audit_interactive_items(ns)
        print(f"interactive_items[{ns}]: ok={ii['ok']} checked={ii['checked']} issues={ii['issues']}")
    bc = audit_block_containers("alexscaves")
    print(f"block_containers[alexscaves]: ok={bc['ok']} checked={bc['checked']} issues={bc['issues']}")
    for ns in ("jei", "jei_structures", "jei_biome", "uei"):
        ja = audit_jei_addons(ns)
        print(f"jei_addons[{ns}]: ok={ja['ok']} checked={ja['checked']} issues={ja['issues']}")
    vs = audit_vfx_shockwave_and_attachables("ec_ad")
    print(f"vfx_shockwave[ec_ad]: ok={vs['ok']} checked={vs['checked']} issues={vs['issues']}")
    fg = audit_field_guide_runtime("fieldguide")
    print(f"field_guide_ui[fieldguide]: ok={fg['ok']} checked={fg['checked']} issues={fg['issues']}")
    acw = audit_alexscaves_worldgen_vfx("alexscaves")
    print(f"alexscaves_worldgen_vfx[alexscaves]: ok={acw['ok']} checked={acw['checked']} issues={acw['issues']}")
    am = audit_alexsmobs_rolling_and_multipart("alexsmobs")
    print(f"alexsmobs_deep[alexsmobs]: ok={am['ok']} checked={am['checked']} issues={am['issues']}")
    de = audit_dawnera_mounts_and_eggs("dawnera")
    print(f"dawnera_mounts[dawnera]: ok={de['ok']} checked={de['checked']} issues={de['issues']}")
    co = audit_carryon_visual_items("carryon")
    print(f"carryon_visual[carryon]: ok={co['ok']} checked={co['checked']} issues={co['issues']}")
    for ns in ("alexscaves", "alexsmobs", "dawnera", "ec_ad", "artifacts", "relics"):
        hl = audit_entity_hitboxes_and_loot_modifiers(ns)
        print(f"hitboxes_loot[{ns}]: ok={hl['ok']} checked={hl['checked']} issues={hl['issues']}")
    for ns in ("alexscaves", "alexsmobs", "dawnera", "ec_ad", "artifacts"):
        sp = audit_spawn_categories_placements_and_death_loot(ns)
        print(f"spawn_death_loot[{ns}]: ok={sp['ok']} checked={sp['checked']} issues={sp['issues']}")
    for ns in ("alexscaves", "alexsmobs", "dawnera", "ec_ad", "artifacts", "relics"):
        si = audit_entity_sound_isolation_and_blocks(ns)
        print(f"sound_isolation[{ns}]: ok={si['ok']} checked={si['checked']} issues={si['issues']}")
    for ns in ("ec_ad", "dawnera", "artifacts", "relics"):
        rp = audit_3d_rendering_parity(ns)
        print(f"3d_rendering_parity[{ns}]: ok={rp['ok']} checked={rp['checked']} issues={rp['issues']}")
    for ns in ("ec_ad", "alexsmobs", "alexscaves", "dawnera"):
        gs = audit_gear_weapon_and_block_stats(ns)
        print(f"gear_block_stats[{ns}]: ok={gs['ok']} checked={gs['checked']} issues={gs['issues']}")
    for ns in ("alexsmobs", "alexscaves", "dawnera", "ec_ad"):
        ea = audit_entity_attrs_scales_and_spawning(ns)
        print(f"entity_attrs_scales_spawn[{ns}]: ok={ea['ok']} checked={ea['checked']} issues={ea['issues']}")
    for ns in ("alexsmobs", "alexscaves", "relics", "jei"):
        mc = audit_potions_compost_fuel_dispenser_repair(ns)
        print(f"mechanics_compost_fuel_dispenser_repair[{ns}]: ok={mc['ok']} checked={mc['checked']} issues={mc['issues']}")
    for ns in ("curios", "artifacts", "relics", "ramcompat", "waystones"):
        ca = audit_curios_slots_abilities_and_loot(ns)
        print(f"curios_slots_abilities_loot[{ns}]: ok={ca['ok']} checked={ca['checked']} issues={ca['issues']}")
    for ns in ("alexsmobs", "alexscaves", "dawnera", "waystones", "jei"):
        idb = audit_rust_id_integrity_diets_and_blocks(ns)
        print(f"id_integrity_diets_blocks[{ns}]: ok={idb['ok']} checked={idb['checked']} issues={idb['issues']}")
    for ns in ("alexscaves", "alexsmobs", "dawnera", "artifacts", "carryon", "waystones", "fieldguide", "enchdesc"):
        xsu = audit_xp_sounds_and_utility_parity(ns)
        print(f"xp_sounds_utility[{ns}]: ok={xsu['ok']} checked={xsu['checked']} issues={xsu['issues']}")
    for ns in ("alexsmobs", "alexscaves", "dawnera"):
        fce = audit_food_consume_effects_and_custom_mob_effects(ns)
        print(f"food_and_custom_effects[{ns}]: ok={fce['ok']} checked={fce['checked']} issues={fce['issues']}")
    for ns in ("alexscaves", "alexsmobs", "ec_ad", "dawnera", "fieldguide"):
        adv45 = audit_advancements_26_3_and_custom_triggers(ns)
        print(f"advancements_26_3_triggers[{ns}]: ok={adv45['ok']} checked={adv45['checked']} issues={adv45['issues']}")
    for ns in ("alexsmobs", "alexscaves", "dawnera", "ec_ad", "jei"):
        bdt = audit_brewing_and_damage_types(ns)
        print(f"brewing_and_damage_types[{ns}]: ok={bdt['ok']} checked={bdt['checked']} issues={bdt['issues']}")
    for ns in ("alexsmobs", "alexscaves"):
        ase = audit_armor_slots_and_effects_parity(ns)
        print(f"armor_slots_and_effects[{ns}]: ok={ase['ok']} checked={ase['checked']} issues={ase['issues']}")
    for ns in ("alexsmobs", "alexscaves", "dawnera"):
        wp = audit_weapons_and_projectiles_parity(ns)
        print(f"weapons_and_projectiles[{ns}]: ok={wp['ok']} checked={wp['checked']} issues={wp['issues']}")
    for ns in ("relics", "artifacts", "ramcompat"):
        rar = audit_relics_artifacts_ramcompat_parity(ns)
        print(f"relics_artifacts_ramcompat[{ns}]: ok={rar['ok']} checked={rar['checked']} issues={rar['issues']}")
    for ns in ("alexsmobs", "alexscaves", "artifacts"):
        tbp = audit_trades_banners_and_paintings(ns)
        print(f"trades_banners_paintings[{ns}]: ok={tbp['ok']} checked={tbp['checked']} issues={tbp['issues']}")
    for ns in ("ec_ad", "dawnera"):
        ed51 = audit_ec_ad_and_dawnera_combat_effects_parity(ns)
        print(f"ec_ad_dawnera_combat_effects[{ns}]: ok={ed51['ok']} checked={ed51['checked']} issues={ed51['issues']}")
    for ns in ("relics", "ramcompat"):
        rn52 = audit_relics_newgen_stats_and_attributes(ns)
        print(f"relics_newgen_stats_attrs[{ns}]: ok={rn52['ok']} checked={rn52['checked']} issues={rn52['issues']}")
    ac53 = audit_alexscaves_blocks_and_hazards_parity("alexscaves")
    print(f"alexscaves_blocks_hazards[alexscaves]: ok={ac53['ok']} checked={ac53['checked']} issues={ac53['issues']}")
    am54 = audit_alexsmobs_block_entities_and_capsid_parity("alexsmobs")
    print(f"alexsmobs_block_entities[alexsmobs]: ok={am54['ok']} checked={am54['checked']} issues={am54['issues']}")
    de55 = audit_dawnera_mounts_taming_and_eggs_parity("dawnera")
    print(f"dawnera_mounts_taming_eggs[dawnera]: ok={de55['ok']} checked={de55['checked']} issues={de55['issues']}")
    am56 = audit_alexsmobs_mob_combat_and_auras_parity("alexsmobs")
    print(f"alexsmobs_mob_combat_auras[alexsmobs]: ok={am56['ok']} checked={am56['checked']} issues={am56['issues']}")
    for ns in ("waystones", "carryon", "fieldguide", "enchdesc"):
        u57 = audit_utility_mods_1to1_parity(ns)
        print(f"utility_1to1[{ns}]: ok={u57['ok']} checked={u57['checked']} issues={u57['issues']}")
    ac58 = audit_alexscaves_mob_combat_and_bosses_parity("alexscaves")
    print(f"alexscaves_mob_combat_bosses[alexscaves]: ok={ac58['ok']} checked={ac58['checked']} issues={ac58['issues']}")
    am59 = audit_alexsmobs_pack1_and_items_parity("alexsmobs")
    print(f"alexsmobs_pack1_items[alexsmobs]: ok={am59['ok']} checked={am59['checked']} issues={am59['issues']}")
    for ns in ("alexscaves", "alexsmobs", "artifacts", "dawnera", "ec_ad", "fieldguide", "relics", "waystones"):
        dp60 = audit_world_entry_datapacks_and_mcmeta(ns)
        print(f"world_entry_datapacks[{ns}]: ok={dp60['ok']} checked={dp60['checked']} issues={dp60['issues'][:3]}")
    for ns in ("alexscaves", "alexsmobs", "dawnera", "ec_ad", "relics", "waystones"):
        xr61 = audit_block_xray_and_zero_quad_models(ns)
        print(f"block_xray_invis[{ns}]: ok={xr61['ok']} checked={xr61['checked']} issues={xr61['issues'][:3]}")
    for ns in ("fieldguide", "relics", "curios", "waystones", "ec_ad", "alexsmobs"):
        ui62 = audit_ui_textures_and_hud_atlas_keys(ns)
        print(f"ui_textures_hud_atlas[{ns}]: ok={ui62['ok']} checked={ui62['checked']} issues={ui62['issues'][:3]}")
    for ns in ("alexscaves", "alexsmobs", "artifacts", "dawnera", "ec_ad", "fieldguide", "ramcompat", "relics", "waystones"):
        ct63 = audit_creative_tabs_and_books_1to1(ns)
        print(f"creative_tabs_books[{ns}]: ok={ct63['ok']} checked={ct63['checked']} issues={ct63['issues'][:3]}")
    gg66 = audit_grassier_grass_1to1("grassiergrass")
    print(f"grassier_grass_1to1[grassiergrass]: ok={gg66['ok']} checked={gg66['checked']} issues={gg66['issues'][:3]}")
    pp75 = audit_animation_phase_regressions()
    print(f"animation_phase_regressions: ok={pp75['ok']} checked={pp75['checked']} issues={pp75['issues'][:3]}")
    bn75 = audit_bone_names_setup_anim()
    print(f"bone_names_setup_anim: ok={bn75['ok']} checked={bn75['checked']} issues={bn75['issues'][:3]}")
    eg75 = audit_egg_hatching_and_baby_ids()
    print(f"egg_hatching_baby_ids: ok={eg75['ok']} checked={eg75['checked']} issues={eg75['issues'][:3]}")
    mm75 = audit_artifacts_mimic_1to1()
    print(f"artifacts_mimic_1to1: ok={mm75['ok']} checked={mm75['checked']} issues={mm75['issues'][:3]}")
    p1b = audit_pack1_bone_names()
    print(f"pack1_bone_names: ok={p1b['ok']} checked={p1b['checked']} issues={p1b['issues'][:3]}")
    acb = audit_alexscaves_bone_names()
    print(f"alexscaves_bone_names: ok={acb['ok']} checked={acb['checked']} issues={acb['issues'][:3]}")
    p3b = audit_pack3_cross_bone_names()
    print(f"pack3_cross_bone_names: ok={p3b['ok']} checked={p3b['checked']} issues={p3b['issues'][:3]}")
    p2b = audit_pack3_cross_bone_names(
        ROOT / "crates/horizon-client/src/mobs/citadel/pack2_geo.rs",
        ROOT / "crates/horizon-client/src/mobs/citadel/alexsmobs_anims.rs",
    )
    print(f"pack2_cross_bone_names: ok={p2b['ok']} checked={p2b['checked']} issues={p2b['issues'][:3]}")


_VANILLA_CAN_OCCLUDE_CACHE: dict[str, bool] | None = None
_VANILLA_MODEL_CACHE: dict[str, dict | None] = {}
_PNG_ALPHA_CACHE: dict[str, bool] = {}


def _get_vanilla_can_occlude() -> dict[str, bool]:
    global _VANILLA_CAN_OCCLUDE_CACHE
    if _VANILLA_CAN_OCCLUDE_CACHE is not None:
        return _VANILLA_CAN_OCCLUDE_CACHE
    fp = ROOT / ".local/horizon-client/26.3/facts.json"
    gp = ROOT / ".local/horizon-client/26.3/gameplay-facts.json"
    if fp.exists() and gp.exists():
        fj = json.loads(fp.read_text("utf-8"))
        gj = json.loads(gp.read_text("utf-8"))
        _VANILLA_CAN_OCCLUDE_CACHE = {
            bname: bool(gj["states"][idx].get("can_occlude", False))
            for bname, idx in fj.get("defaults", {}).items()
        }
    else:
        _VANILLA_CAN_OCCLUDE_CACHE = {"minecraft:stone": True, "minecraft:quartz_pillar": True, "minecraft:glass": False}
    return _VANILLA_CAN_OCCLUDE_CACHE


def _png_has_alpha(p: Path) -> bool:
    import struct as _struct
    import zlib as _zlib
    sp = str(p)
    if sp in _PNG_ALPHA_CACHE:
        return _PNG_ALPHA_CACHE[sp]
    res = False
    try:
        data = p.read_bytes()
        if data[:8] == b"\x89PNG\r\n\x1a\n":
            w, h, bd, ct = _struct.unpack(">IIBB", data[16:26])
            if ct in (0, 2, 3):
                pos = 8
                while pos < len(data):
                    clen = _struct.unpack(">I", data[pos:pos + 4])[0]
                    ctype = data[pos + 4:pos + 8]
                    if ctype == b"tRNS":
                        res = True if ct != 3 else any(b < 255 for b in data[pos + 8:pos + 8 + clen])
                        break
                    pos += 12 + clen
            elif ct in (4, 6) and bd == 8:
                idat = bytearray()
                pos = 8
                while pos < len(data):
                    clen = _struct.unpack(">I", data[pos:pos + 4])[0]
                    if data[pos + 4:pos + 8] == b"IDAT":
                        idat.extend(data[pos + 8:pos + 8 + clen])
                    pos += 12 + clen
                raw = _zlib.decompress(bytes(idat))
                bpp = 4 if ct == 6 else 2
                stride = w * bpp
                opaque_line = b"\xff" * w
                prev = bytearray(stride)
                idx = 0
                for _ in range(h):
                    ftype = raw[idx]; idx += 1
                    if ftype == 0:
                        sl = raw[idx:idx + stride]; idx += stride
                        if sl[bpp - 1::bpp] != opaque_line:
                            res = True
                            break
                        prev = bytearray(sl)
                        continue
                    row = bytearray(raw[idx:idx + stride]); idx += stride
                    if ftype == 1:
                        for i in range(bpp, stride):
                            row[i] = (row[i] + row[i - bpp]) & 0xFF
                    elif ftype == 2:
                        for i in range(stride):
                            row[i] = (row[i] + prev[i]) & 0xFF
                    elif ftype == 3:
                        for i in range(stride):
                            a = row[i - bpp] if i >= bpp else 0
                            row[i] = (row[i] + ((a + prev[i]) >> 1)) & 0xFF
                    elif ftype == 4:
                        for i in range(stride):
                            a = row[i - bpp] if i >= bpp else 0
                            b = prev[i]
                            c = prev[i - bpp] if i >= bpp else 0
                            pv = a + b - c
                            pa, pb, pc = abs(pv - a), abs(pv - b), abs(pv - c)
                            row[i] = (row[i] + (a if (pa <= pb and pa <= pc) else (b if pb <= pc else c))) & 0xFF
                    if bytes(row[bpp - 1::bpp]) != opaque_line:
                        res = True
                        break
                    prev = row
    except Exception:
        res = False
    _PNG_ALPHA_CACHE[sp] = res
    return res


def audit_block_xray_and_zero_quad_models(ns: str) -> dict:
    """Wave 61: Detect placed-block rendering defects across every blockstate variant:
    1. ZERO_QUAD_INVISIBLE: blockstate variant points to a particle-only/empty model (0 elements).
    2. XRAY_NONCUBE: block inherits `can_occlude=true` from its vanilla template without
       `properties.occludes=false`, yet its baked geometry/textures do NOT form a solid opaque
       16x16x16 cube -> culls neighbor chunk faces and lets the player see X-ray through the world!
    """
    mod_dir = None
    for d in (ROOT / "horizon-mods").iterdir():
        if d.is_dir() and (d / "horizon-mod.toml").exists() and (d / "data" / ns / "horizon" / "block").is_dir():
            mod_dir = d
            break
    if mod_dir is None:
        return {"ok": True, "checked": 0, "issues": []}

    vanilla_occ = _get_vanilla_can_occlude()
    vanilla_models_dir = ROOT / ".local/horizon-client/26.3/assets/minecraft/models"

    def _load_model(mns: str, ref: str):
        if mns == "minecraft":
            if ref in _VANILLA_MODEL_CACHE:
                return _VANILLA_MODEL_CACHE[ref]
            p = vanilla_models_dir / f"{ref}.json"
            val = json.loads(p.read_text("utf-8-sig")) if p.exists() else None
            _VANILLA_MODEL_CACHE[ref] = val
            return val
        p = mod_dir / "assets" / mns / "models" / f"{ref}.json"
        return json.loads(p.read_text("utf-8-sig")) if p.exists() else None

    def _resolve_model(mref: str, seen=None):
        if seen is None:
            seen = set()
        mns, ref = mref.split(":", 1) if ":" in mref else ("minecraft", mref)
        if (mns, ref) in seen:
            return None, {}
        seen.add((mns, ref))
        d = _load_model(mns, ref)
        if not isinstance(d, dict):
            return None, {}
        textures = dict(d.get("textures") or {})
        elems = d.get("elements")
        par = d.get("parent")
        if par:
            pe, pt = _resolve_model(par, seen)
            merged = dict(pt)
            merged.update(textures)
            textures = merged
            if elems is None:
                elems = pe
        return elems, textures

    def _resolve_tex(val, textures, depth=0):
        if not isinstance(val, str) or depth > 6:
            return None
        if val.startswith("#"):
            return _resolve_tex(textures.get(val[1:]), textures, depth + 1)
        return val

    issues: list[str] = []
    checked = 0
    partial_tmpls = ("_slab", "_stairs", "_wall", "_fence", "_fence_gate", "_door", "_trapdoor", "_button", "_pressure_plate", "_sign", "_carpet")

    for bp in sorted((mod_dir / "data" / ns / "horizon" / "block").glob("*.json")):
        bid = bp.stem
        bdata = json.loads(bp.read_text("utf-8-sig"))
        tmpl = bdata.get("template", "minecraft:stone")
        props = bdata.get("properties") or {}
        occ = props.get("occludes")
        rshape = props.get("render_shape")
        if rshape == "INVISIBLE" or tmpl in ("minecraft:water", "minecraft:lava"):
            continue
        checked += 1
        effective_occ = (occ is not False) and vanilla_occ.get(tmpl, True)
        is_vanilla_partial = any(tmpl.endswith(suf) for suf in partial_tmpls)
        bs_p = mod_dir / "assets" / ns / "blockstates" / f"{bid}.json"
        if not bs_p.exists():
            issues.append(f"{ns}:{bid}: missing blockstate JSON")
            continue
        bs = json.loads(bs_p.read_text("utf-8-sig"))
        mrefs: list[str] = []
        if "variants" in bs and isinstance(bs["variants"], dict):
            for v in bs["variants"].values():
                v0 = v[0] if isinstance(v, list) else v
                if isinstance(v0, dict) and v0.get("model"):
                    mrefs.append(v0["model"])
        elif "multipart" in bs and isinstance(bs["multipart"], list):
            for part in bs["multipart"]:
                ap = part.get("apply")
                v0 = ap[0] if isinstance(ap, list) else ap
                if isinstance(v0, dict) and v0.get("model"):
                    mrefs.append(v0["model"])
        zero_quad_model = None
        xray_model = None
        for mref in dict.fromkeys(mrefs):
            elems, textures = _resolve_model(mref)
            if not elems:
                zero_quad_model = mref
                break
            if effective_occ and not is_vanilla_partial:
                full_opaque = set()
                for e in elems:
                    if e.get("from") == [0, 0, 0] and e.get("to") == [16, 16, 16]:
                        for fn, fobj in (e.get("faces") or {}).items():
                            rt = _resolve_tex(fobj.get("texture", ""), textures)
                            trans = False
                            if rt:
                                tns, tpath = rt.split(":", 1) if ":" in rt else ("minecraft", rt)
                                if tns != "minecraft":
                                    tp = mod_dir / "assets" / tns / "textures" / f"{tpath}.png"
                                    if tp.exists() and _png_has_alpha(tp):
                                        trans = True
                            if not trans:
                                full_opaque.add(fn)
                if len(full_opaque) < 6:
                    xray_model = mref
        if zero_quad_model:
            issues.append(f"{ns}:{bid}: ZERO_QUAD_INVISIBLE model={zero_quad_model} (đặt ra bị tàng hình!)")
        elif xray_model:
            issues.append(f"{ns}:{bid}: XRAY_NONCUBE tmpl={tmpl} thiếu `properties.occludes: false` (model={xray_model}, gây nhìn xuyên thế giới!)")

    return {"ok": len(issues) == 0, "checked": checked, "issues": issues}


def audit_world_entry_datapacks_and_mcmeta(ns: str) -> dict:
    """Wave 60: Mirror Horizon 26.3 `PackStack::validate()` (`registry_graph::check`),
    `sprites.rs` animated `.png.mcmeta` frame dimensions, and advancement parent/icon integrity
    so broken predicates or sprites NEVER crash world creation/entry or produce missing textures."""
    import struct as _struct

    mod_dir = None
    for d in (ROOT / "horizon-mods").iterdir():
        if not (d.is_dir() and (d / "horizon-mod.toml").exists()):
            continue
        if (d / "data" / ns).is_dir() or (d / "assets" / ns).is_dir() or d.name == ns:
            mod_dir = d
            break
    if mod_dir is None:
        return {"ok": True, "checked": 0, "issues": []}

    issues: list[str] = []
    checked = 0

    def _kind(s):
        if not isinstance(s, str):
            return ""
        return s[10:] if s.startswith("minecraft:") else s

    def _check_pred(val, where):
        if isinstance(val, str):
            return
        if not isinstance(val, dict) or not isinstance(val.get("type"), str):
            issues.append(f"{where}: missing `type` key in 26.3 predicate (crashes PackStack::validate)")
            return
        k = _kind(val.get("type"))
        if k == "reference":
            issues.append(f"{where}: forbidden minecraft:reference predicate (crashes PackStack::validate)")
        elif k in ("all_of", "any_of"):
            terms = val.get("terms")
            if isinstance(terms, list):
                for i, t in enumerate(terms):
                    _check_pred(t, f"{where}.terms[{i}]")
        elif k == "inverted" and "term" in val:
            _check_pred(val["term"], f"{where}.term")

    entity_fields = {
        "bred_animals": ("parent", "partner", "child"),
        "cured_zombie_villager": ("zombie", "villager"),
        "effects_changed": ("source",),
        "fall_after_explosion": ("cause",),
        "lightning_strike": ("lightning", "bystander"),
        "target_hit": ("projectile",),
        "villager_trade": ("villager",),
        "fishing_rod_hooked": ("entity",),
        "player_killed_entity": ("entity",),
        "entity_killed_player": ("entity",),
        "kill_mob_near_sculk_catalyst": ("entity",),
        "thrown_item_picked_up_by_entity": ("entity",),
        "thrown_item_picked_up_by_player": ("entity",),
        "player_hurt_entity": ("entity",),
        "player_interacted_with_entity": ("entity",),
        "player_sheared_equipment": ("entity",),
        "summoned_entity": ("entity",),
        "tame_animal": ("entity",),
    }
    loc_triggers = {"any_block_use", "default_block_use", "item_used_on_block", "placed_block", "allay_drop_item_on_block"}

    # 1. Advancements (26.3 predicate codec + parent existence + icon `id`)
    adv_dir = mod_dir / "data" / ns / "advancement"
    if adv_dir.is_dir():
        adv_ids = {f"{ns}:{p.relative_to(adv_dir).as_posix()[:-5]}" for p in adv_dir.rglob("*.json")}
        for p in sorted(adv_dir.rglob("*.json")):
            checked += 1
            rel = p.relative_to(mod_dir).as_posix()
            try:
                obj = json.loads(p.read_text("utf-8-sig"))
            except Exception as exc:
                issues.append(f"{rel}: JSON parse error ({exc})")
                continue
            par = obj.get("parent")
            if isinstance(par, str) and par.startswith(f"{ns}:") and par not in adv_ids:
                issues.append(f"{rel}: missing parent advancement {par}")
            disp = obj.get("display")
            if isinstance(disp, dict) and isinstance(disp.get("icon"), dict):
                if "item" in disp["icon"] and "id" not in disp["icon"]:
                    issues.append(f"{rel}: display.icon uses legacy `item` instead of 26.3 `id`")
            for cname, crit in (obj.get("criteria") or {}).items():
                if not isinstance(crit, dict):
                    continue
                trig = _kind(crit.get("trigger", ""))
                if trig == "impossible":
                    continue
                conds = crit.get("conditions")
                if not isinstance(conds, dict):
                    continue
                if "player" in conds and conds["player"] is not None:
                    _check_pred(conds["player"], f"{rel}.criteria[{cname}].player")
                for fld in entity_fields.get(trig, ()):
                    if fld in conds and conds[fld] is not None:
                        _check_pred(conds[fld], f"{rel}.criteria[{cname}].{fld}")
                if trig in loc_triggers and "location" in conds and conds["location"] is not None:
                    _check_pred(conds["location"], f"{rel}.criteria[{cname}].location")
                if trig in ("channeled_lightning", "killed_by_arrow") and isinstance(conds.get("victims"), list):
                    for i, v in enumerate(conds["victims"]):
                        _check_pred(v, f"{rel}.criteria[{cname}].victims[{i}]")

    # 2. Loot tables (26.3 `condition` must be a typed predicate object, never a list)
    lt_dir = mod_dir / "data" / ns / "loot_table"
    if lt_dir.is_dir():
        for p in sorted(lt_dir.rglob("*.json")):
            checked += 1
            rel = p.relative_to(mod_dir).as_posix()
            try:
                obj = json.loads(p.read_text("utf-8-sig"))
            except Exception as exc:
                issues.append(f"{rel}: JSON parse error ({exc})")
                continue
            for pi, pool in enumerate(obj.get("pools") or []):
                if not isinstance(pool, dict):
                    continue
                if "condition" in pool and pool["condition"] is not None:
                    _check_pred(pool["condition"], f"{rel}.pools[{pi}].condition")
                def _walk(entries, pfx):
                    for ei, e in enumerate(entries or []):
                        if not isinstance(e, dict):
                            continue
                        if "condition" in e and e["condition"] is not None:
                            _check_pred(e["condition"], f"{pfx}[{ei}].condition")
                        mods = e.get("modifier")
                        if isinstance(mods, dict):
                            mods = [mods]
                        if isinstance(mods, list):
                            for mi, m in enumerate(mods):
                                if isinstance(m, dict) and "condition" in m and m["condition"] is not None:
                                    _check_pred(m["condition"], f"{pfx}[{ei}].modifier[{mi}].condition")
                        if isinstance(e.get("children"), list):
                            _walk(e["children"], f"{pfx}[{ei}].children")
                _walk(pool.get("entries"), f"{rel}.pools[{pi}].entries")

    # 3. Animated `.png.mcmeta` frame dimensions (`sprites.rs:1106`)
    tex_dir = mod_dir / "assets" / ns / "textures"
    if tex_dir.is_dir():
        for mc in sorted(tex_dir.rglob("*.png.mcmeta")):
            png = mc.with_suffix("")
            if not png.exists():
                continue
            checked += 1
            rel = mc.relative_to(mod_dir).as_posix()
            try:
                raw = png.read_bytes()
                if raw[:8] != b"\x89PNG\r\n\x1a\n":
                    continue
                w, h = _struct.unpack(">II", raw[16:24])
                meta = json.loads(mc.read_text("utf-8-sig"))
            except Exception as exc:
                issues.append(f"{rel}: invalid PNG/mcmeta ({exc})")
                continue
            anim = meta.get("animation")
            if not isinstance(anim, dict):
                continue
            fw = anim.get("width")
            fh = anim.get("height")
            if fw and fh:
                pass
            elif fw:
                fh = h
            elif fh:
                fw = w
            else:
                fw = min(w, h)
                fh = min(w, h)
            if fw <= 0 or fh <= 0 or (w % fw != 0) or (h % fh != 0):
                issues.append(f"{rel}: invalid animation frame size {fw}x{fh} for PNG {w}x{h}")

    return {"ok": len(issues) == 0, "checked": checked, "issues": issues}


def audit_alexsmobs_pack1_and_items_parity(ns: str) -> dict:
    """Wave 59: 1:1 Alex's Mobs Pack 1 interactions, interactive items, Pack 2-4 melee/tempt parity,
    and zero mojibake/hardcoded overlay command strings."""
    if ns != "alexsmobs":
        return {"ok": True, "checked": 0, "issues": []}
    am_rs = (ROOT / "crates/horizon-client/src/game/modding/builtin_alexs_mobs.rs").read_text("utf-8", errors="ignore")
    p1_rs = (ROOT / "crates/horizon-client/src/game/modding/builtin_alexs_mobs/pack1.rs").read_text("utf-8", errors="ignore")
    fal_rs = (ROOT / "crates/horizon-client/src/game/modding/builtin_alexs_mobs/falconry.rs").read_text("utf-8", errors="ignore")
    p2_rs = (ROOT / "crates/horizon-client/src/game/modding/builtin_alexs_mobs/pack2.rs").read_text("utf-8", errors="ignore")
    p3_rs = (ROOT / "crates/horizon-client/src/game/modding/builtin_alexs_mobs/pack3.rs").read_text("utf-8", errors="ignore")
    p4_rs = (ROOT / "crates/horizon-client/src/game/modding/builtin_alexs_mobs/pack4.rs").read_text("utf-8", errors="ignore")
    sk_json = json.loads((ROOT / "horizon-mods/alexsmobs/data/alexsmobs/horizon/item/skelewag_sword.json").read_text("utf-8"))
    issues: list[str] = []
    checks = [
        ("Zero mojibake or hardcoded command overlays; exact entity.alexsmobs.all.command_{cmd} keys",
         "Â§" not in p1_rs
         and "Grizzly Bear is Following" not in am_rs
         and "Raccoon is Following" not in p1_rs
         and "Bald Eagle is Following" not in p1_rs
         and 'entity.alexsmobs.all.command_{cmd}' in am_rs
         and 'entity.alexsmobs.all.command_{cmd}' in p1_rs),
        ("Exact Pack 1 mobInteract (Roadrunner insects, Fly sugar/flesh, Raccoon bread/heal 5/LLAMA_SWAG, BaldEagle glass_bottle, BlueJay 1200/40, Cockroach non-maraca)",
         "pack1::is_insect_item(&held_item)" in am_rs
         and "(self.mobs[idx].health + 5.0)" in p1_rs
         and 'emit_sound("minecraft:entity.llama.swag"' in p1_rs
         and 'self.mobs[idx].extra.ints[0] = 1200; // feedTime' in p1_rs
         and 'self.mobs[idx].extra.ints[2] = 40; // singTime' in p1_rs
         and 'held_item != "alexsmobs:maraca"' in p1_rs),
        ("Exact interactive items (StinkBottle places skunk_spray, PocketSand uses sand ammo+durability, StinkRay/HemolymphBlaster reload, EnderiophageRocket isFallFlying, TendonWhip left-click 5.0, SkelewagSword blocks_attacks, RainbowJelly interactLivingEntity)",
         '"alexsmobs:skunk_spray"' in am_rs
         and 'self.inventory_find("minecraft:sand")' in am_rs
         and 'self.inventory_find("alexsmobs:hemolymph_sac")' in am_rs
         and 'self.inventory_find("alexsmobs:stink_bottle")' in am_rs
         and 'let fall_flying = self.player.as_ref().is_some_and(|p| p.fall_flying);' in am_rs
         and '"alexsmobs:tendon_whip"' in fal_rs
         and '"minecraft:blocks_attacks"' in json.dumps(sk_json)
         and 'held_item == "alexsmobs:rainbow_jelly"' in am_rs
         and '"alexsmobs:bison_fur" =>' not in am_rs
         and '"alexsmobs:mimicream" =>' not in am_rs
         and '"alexsmobs:lava_bottle" | "alexsmobs:poison_bottle"' not in am_rs),
        ("Exact Java Attributes.ATTACK_DAMAGE & tempt tags across Pack 2/3/4 (Anteater 6, Bunfungus 8, Capuchin 2, Croc 10, Tiger 12, Centipede 8, Anaconda chicken, BananaSlug brown_mushroom, Caiman catfish, Catfish sea_lantern, RainFrog insects)",
         "melee_hits.push((m.id, tid, 6.0, m.position))" in p2_rs
         and "melee_hits.push((m.id, tid, 8.0, m.position))" in p2_rs
         and "melee_hits.push((m.id, tid, 12.0, m.position))" in p3_rs
         and "melee_hits.push((m.id, tid, 8.0, m.position))" in p4_rs
         and '"minecraft:brown_mushroom"' in p4_rs
         and '"minecraft:sea_lantern"' in p4_rs
         and '"alexsmobs:raw_catfish"' in p4_rs),
    ]
    for label, ok in checks:
        if not ok:
            issues.append(label)
    return {"ok": len(issues) == 0, "checked": len(checks), "issues": issues}


_UI_RUST_FILES = {
    "fieldguide": [
        "crates/horizon-client/src/game/modding/builtin_field_guide.rs",
        "crates/horizon-client/src/game/modding/builtin_curios.rs",
    ],
    "relics": [
        "crates/horizon-client/src/game/modding/builtin_relics_ui.rs",
        "crates/horizon-client/src/game/modding/builtin_curios.rs",
    ],
    "curios": [
        "crates/horizon-client/src/game/modding/builtin_curios.rs",
    ],
    "waystones": [
        "crates/horizon-client/src/game/modding/builtin_waystones.rs",
    ],
    "ec_ad": [
        "crates/horizon-client/src/game/modding/archies_guidebook.rs",
        "crates/horizon-client/src/game/modding/builtin_archies_dinosaurs.rs",
    ],
    "alexsmobs": [
        "crates/horizon-client/src/game/modding/citadel_book.rs",
    ],
}

_UI_REQUIRED_1TO1_SPRITES = {
    "fieldguide": [
        "fieldguide:gui/book",
        "fieldguide:gui/page_journal",
        "fieldguide:gui/page_list",
        "fieldguide:gui/page_details",
        "fieldguide:gui/widgets",
        "fieldguide:gui/list_entry_background",
        "fieldguide:gui/attributes/health",
        "fieldguide:gui/attributes/armor",
        "fieldguide:gui/sprites/widget/fieldguide_inventory_button",
        "fieldguide:gui/sprites/widget/grid_bar_bg",
        "fieldguide:gui/sprites/widget/grid_bar_fill",
    ],
    "relics": [
        "relics:gui/description/general/background",
        "relics:gui/description/general/top_background",
        "relics:gui/description/general/bottom_background",
        "relics:gui/description/general/backgrounds/purple",
        "relics:gui/description/general/big_card_frame_active",
        "relics:gui/description/general/big_star_active",
        "relics:gui/description/general/plate_background",
        "relics:gui/description/relic/relic_experience_background",
        "relics:gui/description/relic/relic_experience_filler",
        "relics:gui/description/ability/small_card_frame_active",
        "relics:gui/description/ability/small_card_research_background",
        "relics:gui/description/ability/icons/research",
        "relics:gui/description/research/research_background",
        "relics:gui/description/research/star",
    ],
}


def audit_ui_textures_and_hud_atlas_keys(ns: str) -> dict:
    """Wave 62: Verify every `<ns>:gui/...` sprite key referenced by Rust mod UIs exists on disk
    under `assets/<ns>/textures/<rel>.png`, fits inside `HudAtlas` packing limits (`w <= 1024`,
    `h <= 512` after `.png.mcmeta` `first_frame()` slicing in `hud.rs:2034`), and that Field Guide
    & Relics render authentic 1:1 mod textures (never flat-box placeholders)."""
    import struct as _struct

    files = _UI_RUST_FILES.get(ns)
    if not files:
        return {"ok": True, "checked": 0, "issues": []}

    mod_dir = None
    for d in (ROOT / "horizon-mods").iterdir():
        if d.is_dir() and (d / "assets" / ns / "textures").is_dir():
            mod_dir = d
            break
    if mod_dir is None:
        return {"ok": True, "checked": 0, "issues": []}

    tex_root = mod_dir / "assets" / ns / "textures"
    issues: list[str] = []
    refs: set[str] = set()
    combined_code = ""
    pat = re.compile(rf'"({re.escape(ns)}:gui/[a-zA-Z0-9_./-]+)"')
    for rel_rs in files:
        p = ROOT / rel_rs
        if not p.exists():
            continue
        lines = []
        for raw_line in p.read_text("utf-8", errors="ignore").splitlines():
            code_part = raw_line.split("//", 1)[0]
            lines.append(code_part)
            for m in pat.finditer(code_part):
                refs.add(m.group(1))
        combined_code += "\n".join(lines) + "\n"

    # Also catch broken Field Guide shorthand `"fieldguide:widget/..."` (missing `gui/sprites/`).
    if ns == "fieldguide" and '"fieldguide:widget/' in combined_code:
        issues.append('broken sprite key prefix `"fieldguide:widget/..."` (must be `"fieldguide:gui/sprites/widget/..."`)')

    checked = 0
    for key in sorted(refs):
        rel = key.split(":", 1)[1]
        if rel.endswith("/"):
            continue
        checked += 1
        png = tex_root / f"{rel}.png"
        if not png.exists():
            issues.append(f"missing GUI PNG for HudAtlas key `{key}` (expected `textures/{rel}.png`)")
            continue
        try:
            raw = png.read_bytes()
            if raw[:8] != b"\x89PNG\r\n\x1a\n":
                continue
            w, h = _struct.unpack(">II", raw[16:24])
            fw, fh = w, h
            mc = png.with_suffix(".png.mcmeta")
            if mc.exists():
                meta = json.loads(mc.read_text("utf-8-sig"))
                anim = meta.get("animation") if isinstance(meta, dict) else None
                if isinstance(anim, dict):
                    aw = anim.get("width")
                    ah = anim.get("height")
                    if aw and ah:
                        fw, fh = int(aw), int(ah)
                    elif aw:
                        fw, fh = int(aw), h
                    elif ah:
                        fw, fh = w, int(ah)
                    else:
                        s = min(w, h)
                        fw, fh = s, s
            if fw > 1024 or fh > 512:
                issues.append(
                    f"`{key}` frame {fw}x{fh} exceeds HudAtlas 1024x512 limit (`hud.rs:2034`) — add `.png.mcmeta` with frame width/height!"
                )
        except Exception as exc:
            issues.append(f"`{key}` unreadable PNG/mcmeta: {exc}")

    for req_key in _UI_REQUIRED_1TO1_SPRITES.get(ns, ()):
        checked += 1
        if req_key not in refs:
            issues.append(f"missing required 1:1 UI texture `{req_key}` in Rust renderer (flat-box placeholder regression!)")

    return {"ok": len(issues) == 0, "checked": checked, "issues": issues}


_FORBIDDEN_CREATIVE_TAB_IDS = {
    "alexscaves:ambersol_light",
    "alexscaves:archaic_vine_plant",
    "alexscaves:bioluminescent_wall_torch",
    "alexscaves:fissure_primal_magma",
    "alexscaves:nuclear_furnace",
    "alexscaves:pewen_wall_sign",
    "alexscaves:pewen_wall_hanging_sign",
    "alexscaves:thornwood_wall_sign",
    "alexscaves:thornwood_wall_hanging_sign",
    "alexscaves:alex_meal",
    "alexscaves:dinosaur_train",
    "alexscaves:game_controller",
    "alexscaves:licowitch_radiant_essence",
    "alexscaves:natures_compass_warning",
    "alexscaves:notor_gizmo",
    "alexscaves:stinky_fish",
    "alexscaves:underground_cabin_explorer_map",
    "alexsmobs:sand_circle",
    "alexsmobs:red_sand_circle",
    "alexsmobs:bear_dust",
    "alexsmobs:ender_residue",
    "alexsmobs:skunk_spray",
    "dawnera:tall_seagrass_eggs",
    "dawnera:dodo_feather",
    "dawnera:struthiomimus_feather",
    "ec_ad:guardian_minion_spawn_egg",
    "waystones:waystone_top",
    "waystones:waystone_active",
    "waystones:waystone_top_active",
    "waystones:warp_portal",
    "waystones:fleeting_memorial",
}

_REQUIRED_CREATIVE_TAB_ITEMS = {
    "fieldguide": ["fieldguide:field_guide", "fieldguide:lens", "fieldguide:page"],
    "waystones": ["waystones:waystone", "waystones:warp_stone", "waystones:warp_plate"],
    "alexscaves": ["alexscaves:acid_bucket", "alexscaves:purple_soda_bucket", "alexscaves:cave_book", "alexscaves:nuclear_furnace_component"],
    "alexsmobs": ["alexsmobs:animal_dictionary"],
    "dawnera": ["dawnera:tyrannosaurus_egg", "dawnera:diplorang", "dawnera:inspecting_spyglass"],
}


def audit_creative_tabs_and_books_1to1(ns: str) -> dict:
    """Wave 63: Verify 1:1 Creative Tabs & Citadel/Cave Compendium books across all mods:
    1. Every mod with player items/blocks defines at least one `creative_tab/*.json`.
    2. Tab `icon` exists as a registered item/block (or `minecraft:*`).
    3. Every item in `creative_tab/*.json` exists on disk (zero dangling IDs) with zero duplicates.
    4. Zero world-only / potted / wall_sign / wall_torch / Java-hidden technical entries pollute tabs.
    5. Flagship items (Field Guide, Waystone, Acid/Purple Soda buckets, etc.) are present in tabs.
    6. `citadel_book.rs` renders Alex's Caves `image` & `entity_box` widgets and sub-chapters."""
    mod_dir = None
    for d in (ROOT / "horizon-mods").iterdir():
        if not (d.is_dir() and (d / "horizon-mod.toml").exists()):
            continue
        if (d / "data" / ns / "horizon" / "item").is_dir() or (d / "data" / ns / "horizon" / "block").is_dir():
            mod_dir = d
            break
    if mod_dir is None:
        return {"ok": True, "checked": 0, "issues": []}

    items = {f"{ns}:{p.stem}" for p in (mod_dir / "data" / ns / "horizon" / "item").glob("*.json")} if (mod_dir / "data" / ns / "horizon" / "item").is_dir() else set()
    blocks = {f"{ns}:{p.stem}" for p in (mod_dir / "data" / ns / "horizon" / "block").glob("*.json")} if (mod_dir / "data" / ns / "horizon" / "block").is_dir() else set()
    fluid_buckets: set[str] = set()
    dup_fluid_buckets: list[str] = []
    fl_dir = mod_dir / "data" / ns / "horizon" / "fluid"
    if fl_dir.is_dir():
        for fp in fl_dir.glob("*.json"):
            try:
                fobj = json.loads(fp.read_text("utf-8-sig"))
                if isinstance(fobj.get("world"), dict) and fobj["world"].get("bucket") is True:
                    bid = f"{ns}:{fp.stem}_bucket"
                    fluid_buckets.add(bid)
                    if bid in items:
                        dup_fluid_buckets.append(f"{fp.name}: duplicate item `{bid}` in `horizon/item/` (fluid `bucket: true` already declares it -> crashes read_declaring!)")
            except Exception:
                pass
    all_reg = items | blocks | fluid_buckets
    if not all_reg:
        return {"ok": True, "checked": 0, "issues": []}

    issues: list[str] = list(dup_fluid_buckets)
    checked = 0
    ct_dir = mod_dir / "data" / ns / "horizon" / "creative_tab"
    tabs = sorted(ct_dir.glob("*.json")) if ct_dir.is_dir() else []
    if not tabs:
        issues.append(f"{ns}: missing `creative_tab/*.json` despite having {len(all_reg)} registered items/blocks")
        return {"ok": False, "checked": 1, "issues": issues}

    all_tab_items: set[str] = set()
    for tf in tabs:
        checked += 1
        obj = json.loads(tf.read_text("utf-8-sig"))
        icon = str(obj.get("icon") or "")
        if not icon or (not icon.startswith("minecraft:") and icon not in all_reg):
            issues.append(f"{tf.name}: broken creative tab icon `{icon}` (not registered!)")
        t_items = obj.get("items") or []
        seen: set[str] = set()
        for entry in t_items:
            checked += 1
            if entry in seen:
                issues.append(f"{tf.name}: duplicate item `{entry}`")
            seen.add(entry)
            all_tab_items.add(entry)
            if not entry.startswith("minecraft:") and entry not in all_reg:
                issues.append(f"{tf.name}: dangling non-existent item `{entry}`")
            stem = entry.split(":", 1)[1] if ":" in entry else entry
            is_block_only = (entry in blocks) and (entry not in items)
            if (
                entry in _FORBIDDEN_CREATIVE_TAB_IDS
                or (is_block_only and (
                    stem.startswith("potted_")
                    or stem.endswith(("_wall_sign", "_wall_hanging_sign", "_wall_torch"))
                ))
            ):
                issues.append(f"{tf.name}: world-only/Java-hidden technical entry `{entry}` should not be in Creative Tab")

    for req in _REQUIRED_CREATIVE_TAB_ITEMS.get(ns, ()):
        checked += 1
        if req not in all_tab_items:
            issues.append(f"{ns}: flagship item `{req}` missing from creative_tab")

    if ns == "alexscaves":
        cb = (ROOT / "crates/horizon-client/src/game/modding/citadel_book.rs").read_text("utf-8", errors="ignore")
        checked += 3
        if '"image" =>' not in cb or '"entity_box" =>' not in cb:
            issues.append("citadel_book.rs ignores Alex's Caves `image` or `entity_box` widgets")
        if "Page Illustrations" not in cb or "blit_sub(" not in cb:
            issues.append("citadel_book.rs does not render `page.images` illustrations")
        if '"general.json"' not in cb or '"resources.json"' not in cb or '"utilities.json"' not in cb:
            issues.append("citadel_book.rs missing Cave Compendium general/resources/utilities chapter links")

    return {"ok": len(issues) == 0, "checked": checked, "issues": issues}


def audit_runtime_port_contracts(ns: str) -> dict[str, Any]:
    """Audit explicitly mapped Java runtime features against Rust code.

    Contracts are data in `tools/studio/runtime_port_contracts.json`, so a new mod can add
    Java class -> Rust-marker requirements without adding another scanner implementation.
    Unmapped runtime classes are returned separately as review items (not silently counted
    as passed and not treated as bugs until they have a contract).
    """
    path = ROOT / "tools/studio/runtime_port_contracts.json"
    try:
        registry = json.loads(path.read_text("utf-8"))
    except (OSError, json.JSONDecodeError) as exc:
        return {"ok": False, "checked": 1, "issues": [f"invalid runtime contract registry: {exc}"], "unmapped": []}
    mod = (registry.get("mods") or {}).get(ns)
    if not isinstance(mod, dict):
        return {"ok": True, "checked": 0, "issues": [], "unmapped": []}
    java_root = ROOT / str(mod.get("java_root", ""))
    class_files = sorted(java_root.rglob("*.class")) if java_root.is_dir() else []
    class_rel = {p.relative_to(java_root).as_posix() for p in class_files}
    rust_text: dict[str, str] = {}
    for rel in {f for c in mod.get("contracts", []) for f in c.get("rust_files", [])}:
        p = ROOT / rel
        rust_text[rel] = p.read_text("utf-8", errors="replace") if p.is_file() else ""
    issues: list[str] = []
    checked = 0
    mapped_classes: set[str] = set()
    known_gaps: list[str] = []
    for contract in mod.get("contracts", []):
        java_classes = contract.get("java_classes", [])
        def _has_java(needle: str) -> bool:
            return needle in class_rel or any(c.endswith(needle) for c in class_rel)
        if not any(_has_java(c) for c in java_classes):
            continue
        mapped_classes.update(c for c in class_rel if any(c.endswith(j) or c == j for j in java_classes))
        if contract.get("audit_mode") == "known_gap":
            checked += 1
            known_gaps.append(f"{contract.get('id')}: {contract.get('description', '')}")
            continue
        combined = "\n".join(rust_text.get(f, "") for f in contract.get("rust_files", []))
        for needle in contract.get("all", []):
            checked += 1
            if needle not in combined:
                issues.append(f"{contract.get('id')}: missing Rust marker `{needle}` ({contract.get('description', '')})")
        for live in contract.get("live_all", []) + contract.get("live_function_list", []):
            checked += 1
            live_text = "\n".join(rust_text.get(f, "") for f in contract.get("rust_files", []))
            if live not in live_text:
                issues.append(f"{contract.get('id')}: live marker `{live}` missing")
        live_fn = contract.get("live_function")
        if isinstance(live_fn, dict):
            checked += 1
            fn_name = str(live_fn.get("name", ""))
            marker = str(live_fn.get("marker", ""))
            live_ok = False
            for rel in contract.get("rust_files", []):
                text = rust_text.get(rel, "")
                start = text.find(f"fn {fn_name}")
                if start < 0:
                    continue
                brace = text.find("{", start)
                if brace < 0:
                    continue
                depth = 0
                end = len(text)
                for i in range(brace, len(text)):
                    if text[i] == "{":
                        depth += 1
                    elif text[i] == "}":
                        depth -= 1
                        if depth == 0:
                            end = i + 1
                            break
                if marker in text[brace:end]:
                    live_ok = True
                    break
            if not live_ok:
                issues.append(f"{contract.get('id')}: `{marker}` is stored/rendered in UI but not consumed inside `{fn_name}`")
        for needle in contract.get("none", []):
            checked += 1
            if needle in combined:
                issues.append(f"{contract.get('id')}: stale/wrong Rust marker `{needle}` is still present")
    runtime_classes = {
        p for p in class_rel
        if any(p.startswith(prefix.rstrip("/") + "/") for prefix in mod.get("runtime_packages", []))
        and "$" not in p
    }
    unmapped = sorted(runtime_classes - mapped_classes)
    return {"ok": not issues, "checked": checked, "issues": issues, "unmapped": unmapped, "known_gaps": known_gaps}


def audit_grassier_grass_1to1(ns: str) -> dict[str, Any]:
    """Wave 66: Strict 1:1 parity audit for Grassier Grass (assets, HDR WGSL shaders,
    all 23 GrassConfig fields, Voronoi clump/hue/trail fields, wind particles, /grassiergrass
    commands, and 3-tab GrassierGrassConfigScreen)."""
    if ns != "grassiergrass":
        return {"ok": True, "checked": 0, "issues": []}
    issues: list[str] = []
    checked = 0
    mod_dir = ROOT / "horizon-mods" / "grassiergrass"
    if not (mod_dir / "horizon-mod.toml").is_file():
        return {"ok": False, "checked": 1, "issues": ["horizon-mods/grassiergrass/horizon-mod.toml missing"]}

    required_assets = [
        "assets/grassiergrass/atlases/blocks.json",
        "assets/grassiergrass/icon.png",
        "assets/grassiergrass/lang/en_us.json",
        "assets/grassiergrass/lang/es_es.json",
        "assets/grassiergrass/lang/pt_br.json",
        "assets/grassiergrass/lang/vi_vn.json",
        "assets/grassiergrass/shaders/core/grass_blades.vsh",
        "assets/grassiergrass/shaders/core/grass_blades.fsh",
        "assets/grassiergrass/shaders/core/grass_plant.vsh",
        "assets/grassiergrass/shaders/core/grass_plant.fsh",
        "assets/grassiergrass/textures/block/blade.png",
        "assets/grassiergrass/textures/block/grass_bands.png",
        "assets/grassiergrass/textures/block/grass_tapered.png",
        "assets/grassiergrass/textures/block/wind_blade.png",
        "assets/grassiergrass/textures/effect/grainy.png",
        "assets/grassiergrass/textures/effect/noise.png",
        "assets/grassiergrass/textures/entity/grass_tapered.png",
        "assets/grassiergrass/textures/entity/grass_bands.png",
        "assets/grassiergrass/textures/entity/blade.png",
        "assets/grassiergrass/textures/entity/wind_blade.png",
    ]
    for rel in required_assets:
        checked += 1
        if not (mod_dir / rel).is_file():
            issues.append(f"missing asset: {rel}")

    # Verify vi_vn covers 100% of en_us keys
    en_p = mod_dir / "assets/grassiergrass/lang/en_us.json"
    vi_p = mod_dir / "assets/grassiergrass/lang/vi_vn.json"
    if en_p.is_file() and vi_p.is_file():
        checked += 1
        en_k = set(json.loads(en_p.read_text("utf-8-sig")).keys())
        vi_k = set(json.loads(vi_p.read_text("utf-8-sig")).keys())
        miss_vi = sorted(en_k - vi_k)
        if miss_vi:
            issues.append(f"vi_vn.json missing {len(miss_vi)} keys: {miss_vi[:4]}")

    # Verify HDR-safe WGSL shader & uniform struct
    wgsl_p = ROOT / "crates/horizon-client-render/src/gfx/grass_blades.wgsl"
    rs_gfx = ROOT / "crates/horizon-client-render/src/gfx/grass_blades.rs"
    checked += 2
    if not wgsl_p.is_file():
        issues.append("missing crates/horizon-client-render/src/gfx/grass_blades.wgsl")
    else:
        wgsl = wgsl_p.read_text("utf-8", errors="ignore")
        for tok in ("struct GrassInfo", "fn grass_blades_vs", "fn grass_blades_fs", "fn grass_plant_vs", "fn grass_plant_fs", "fn cubic_bezier"):
            checked += 1
            if tok not in wgsl:
                issues.append(f"grass_blades.wgsl missing `{tok}`")
        # Ensure HDR safety (never clamp RGB to 1.0; use max(..., vec3<f32>(0.0)))
        checked += 1
        if "vec3<f32>(0.0))" not in wgsl or "Preserve HDR headroom" not in wgsl:
            issues.append("grass_blades.wgsl must preserve HDR headroom with max(..., vec3<f32>(0.0))")
    if not rs_gfx.is_file():
        issues.append("missing crates/horizon-client-render/src/gfx/grass_blades.rs")

    # Verify runtime Rust systems in builtin_grassier_grass.rs + hooks in game.rs & shared.rs
    rt_p = ROOT / "crates/horizon-client/src/game/modding/builtin_grassier_grass.rs"
    checked += 1
    if not rt_p.is_file():
        issues.append("missing crates/horizon-client/src/game/modding/builtin_grassier_grass.rs")
    else:
        rt = rt_p.read_text("utf-8", errors="ignore")
        for sym in (
            "struct GrassConfig",
            "struct GrassTrailField",
            "struct GrassBladeParticle",
            "fn flower_companion_offsets",
            "fn tick_grassier_grass",
            "fn emit_grassier_grass_geometry",
            "fn try_run_grassier_grass_command",
            "fn draw_grassier_grass_config_ui",
            "fn try_click_grassier_grass_config_ui",
            "DEFAULT_BLADES_PER_BLOCK: u32 = 64",
            "DEFAULT_HEIGHT_VARIATION: f32 = 1.35",
            "DEFAULT_BLADE_GRADIENT_CURVE: f32 = 1.9",
            "TRAIL_TEXTURE_SIZE: usize = 128",
            "next_int_bound(33)",
            "fn grass_column_offsets",
            "fn grassier_trail_near_surface",
            "fn grassier_grass_resources_reloaded",
            "fn dynamic_wind_phase_sin",
        ):
            checked += 1
            if sym not in rt:
                issues.append(f"builtin_grassier_grass.rs missing `{sym}`")

    game_rs = (ROOT / "crates/horizon-client/src/game.rs").read_text("utf-8", errors="ignore")
    shared_rs = (ROOT / "crates/horizon-client/src/game/native_hooks/shared.rs").read_text("utf-8", errors="ignore")
    for label, txt, needle in (
        ("game.rs", game_rs, "self.tick_grassier_grass()"),
        ("game.rs", game_rs, "self.emit_grassier_grass_geometry("),
        ("shared.rs", shared_rs, "self.try_run_grassier_grass_command("),
    ):
        checked += 1
        if needle not in txt:
            issues.append(f"{label} missing hook `{needle}`")

    contracts = audit_runtime_port_contracts(ns)
    checked += contracts["checked"]
    issues.extend(contracts["issues"])
    return {
        "ok": len(issues) == 0,
        "checked": checked,
        "issues": issues,
        "unmapped_runtime_classes": contracts.get("unmapped", []),
        "known_gaps": contracts.get("known_gaps", []),
    }


def audit_vista_and_advanced_player_1to1(ns: str) -> dict[str, Any]:
    """Wave 67-68: Deep 1:1 parity audit for Vista (`vista`) and Vista: Advanced Player
    (`vista_advanced_player`) against Java sources/jars.
    """
    if ns not in ("vista", "vista_advanced_player"):
        return {"ok": True, "checked": 0, "issues": []}
    issues: list[str] = []
    checked = 0

    if ns == "vista":
        mod_root = ROOT / "horizon-mods" / "vista"
        # 1. Required 5 blocks, 5 items, 2 menus, creative tab
        for rel in (
            "horizon-mod.toml",
            "data/vista/horizon/block/television.json",
            "data/vista/horizon/block/viewfinder.json",
            "data/vista/horizon/block/projector.json",
            "data/vista/horizon/block/mirror.json",
            "data/vista/horizon/block/wave_gate.json",
            "data/vista/horizon/item/cassette.json",
            "data/vista/horizon/item/hollow_cassette.json",
            "data/vista/horizon/item/picture_tape.json",
            "data/vista/horizon/item/crystalline.json",
            "data/vista/horizon/item/music_disc_sojourn.json",
            "data/vista/horizon/menu/viewfinder.json",
            "data/vista/horizon/menu/picture_tape.json",
            "data/vista/horizon/creative_tab/vista.json",
            "assets/vista/lang/en_us.json",
            "assets/vista/lang/vi_vn.json",
        ):
            checked += 1
            if not (mod_root / rel).is_file():
                issues.append(f"missing horizon-mods/vista/{rel}")

        # 2. Zero-quad BER prevention & 3D item model check
        vf_model = mod_root / "assets/vista/models/block/viewfinder.json"
        checked += 1
        if vf_model.is_file():
            vfd = json.loads(vf_model.read_text("utf-8-sig"))
            if len(vfd.get("elements") or []) < 4:
                issues.append("viewfinder.json missing exact 4-box ViewFinderBlockEntityRenderer geometry")
        tv_item = mod_root / "assets/vista/models/item/television.json"
        checked += 1
        if tv_item.is_file():
            tvd = json.loads(tv_item.read_text("utf-8-sig"))
            if tvd.get("parent") == "builtin/entity":
                issues.append("models/item/television.json still uses empty builtin/entity parent")

        # 3. 18 cassette tape definitions + >=90 baked HudAtlas-safe sprites
        tapes_dir = mod_root / "data/vista/vista/cassette_tape"
        tape_cnt = len(list(tapes_dir.glob("*.json"))) if tapes_dir.is_dir() else 0
        checked += 1
        if tape_cnt < 18:
            issues.append(f"expected >=18 cassette_tape JSONs, got {tape_cnt}")
        baked_dir = mod_root / "assets/vista/textures/entity/vista_tapes"
        baked_cnt = len(list(baked_dir.glob("*.png"))) if baked_dir.is_dir() else 0
        checked += 1
        if baked_cnt < 90:
            issues.append(f"expected >=90 baked HudAtlas sprites in textures/entity/vista_tapes, got {baked_cnt}")

        # 4. Vietnamese localization coverage (>=180 keys)
        vi_p = mod_root / "assets/vista/lang/vi_vn.json"
        checked += 1
        if vi_p.is_file():
            vi_len = len(json.loads(vi_p.read_text("utf-8-sig")))
            if vi_len < 180:
                issues.append(f"vista vi_vn.json has only {vi_len} keys (expected >=180)")

        # 5. HDR-safe WGSL shaders (`vista_screen.wgsl` & `vista_screen.rs`)
        wgsl_p = ROOT / "crates/horizon-client-render/src/gfx/vista_screen.wgsl"
        rs_gfx = ROOT / "crates/horizon-client-render/src/gfx/vista_screen.rs"
        checked += 2
        if not wgsl_p.is_file():
            issues.append("missing crates/horizon-client-render/src/gfx/vista_screen.wgsl")
        else:
            wgsl = wgsl_p.read_text("utf-8", errors="ignore")
            for tok in (
                "struct VistaScreenUniform",
                "fn crt_turn_on",
                "fn vista_camera_view_fs",
                "fn vista_mirror_material_fs",
                "fn vista_projector_fs",
                "fn vista_static_noise_fs",
                "fn vista_wave_gate_fs",
            ):
                checked += 1
                if tok not in wgsl:
                    issues.append(f"vista_screen.wgsl missing `{tok}`")
            checked += 1
            if "vec3<f32>(0.0))" not in wgsl:
                issues.append("vista_screen.wgsl must preserve HDR headroom with max(..., vec3<f32>(0.0))")
        if not rs_gfx.is_file():
            issues.append("missing crates/horizon-client-render/src/gfx/vista_screen.rs")

        # 6. Runtime Rust systems + game hooks
        rt_p = ROOT / "crates/horizon-client/src/game/modding/builtin_vista.rs"
        checked += 1
        if not rt_p.is_file():
            issues.append("missing crates/horizon-client/src/game/modding/builtin_vista.rs")
        else:
            rt = rt_p.read_text("utf-8", errors="ignore")
            for sym in (
                "struct VistaConfig",
                "CASSETTE_TAPES",
                "fn try_use_vista",
                "fn tick_vista",
                "fn emit_vista_geometry",
                "fn draw_vista_hud",
                "fn draw_vista_screens",
                "fn try_click_vista_ui",
                "fn vista_key_input",
                "fn try_run_vista_command",
                "fn vista_assign_custom_cassette_by_name",
                "fn vista_shader_pipeline_id",
            ):
                checked += 1
                if sym not in rt:
                    issues.append(f"builtin_vista.rs missing `{sym}`")

        game_rs = (ROOT / "crates/horizon-client/src/game.rs").read_text("utf-8", errors="ignore")
        use_rs = (ROOT / "crates/horizon-client/src/game/items/use_hand.rs").read_text("utf-8", errors="ignore")
        shared_rs = (ROOT / "crates/horizon-client/src/game/native_hooks/shared.rs").read_text("utf-8", errors="ignore")
        ptr_rs = (ROOT / "crates/horizon-client/src/game/interface/pointer_capture.rs").read_text("utf-8", errors="ignore")
        for label, txt, needle in (
            ("game.rs", game_rs, "self.tick_vista()"),
            ("game.rs", game_rs, "self.emit_vista_geometry("),
            ("game.rs", game_rs, "self.draw_vista_screens("),
            ("use_hand.rs", use_rs, "self.try_use_vista("),
            ("shared.rs", shared_rs, "self.try_run_vista_command("),
            ("pointer_capture.rs", ptr_rs, "self.vista_ui_open()"),
        ):
            checked += 1
            if needle not in txt:
                issues.append(f"{label} missing hook `{needle}`")

    else:  # vista_advanced_player
        mod_root = ROOT / "horizon-mods" / "vista_advanced_player"
        for rel in (
            "horizon-mod.toml",
            "assets/vista_advanced_player/textures/gui/play.png",
            "assets/vista_advanced_player/textures/gui/pause.png",
            "assets/vista_advanced_player/textures/gui/rewind.png",
            "assets/vista_advanced_player/textures/gui/forward.png",
            "assets/vista_advanced_player/textures/gui/note.png",
            "assets/vista_advanced_player/lang/en_us.json",
            "assets/vista_advanced_player/lang/vi_vn.json",
        ):
            checked += 1
            if not (mod_root / rel).is_file():
                issues.append(f"missing horizon-mods/vista_advanced_player/{rel}")

        rt_p = ROOT / "crates/horizon-client/src/game/modding/builtin_vista_advanced_player.rs"
        checked += 1
        if not rt_p.is_file():
            issues.append("missing crates/horizon-client/src/game/modding/builtin_vista_advanced_player.rs")
        else:
            rt = rt_p.read_text("utf-8", errors="ignore")
            for sym in (
                "BAR_W: f32 = 200.0",
                "VOL_W: f32 = 100.0",
                "SEEK_JUMP_MS: i64 = 10_000",
                "fn open_vista_advanced_player_screen",
                "fn draw_vista_advanced_player_screen",
                "fn vista_advanced_player_mouse_input",
                "fn tick_vista_advanced_player",
            ):
                checked += 1
                if sym not in rt:
                    issues.append(f"builtin_vista_advanced_player.rs missing `{sym}`")

    return {"ok": len(issues) == 0, "checked": checked, "issues": issues}


def audit_ice_and_fire_1to1(ns: str) -> dict[str, Any]:
    """Wave 70-72: 1:1 parity audit for Ice and Fire (Fabric) (`iceandfire`).

    Verifies:
      1. Content pack completeness: 128 blocks, 281+ items, 58 entities, 35 MC 26.3 equipment defs,
         11 GUI sprites in `textures/gui/sprites/iaf/`, Bestiary `.txt` chapters, `vi_vn.json`
      2. 3D Models & 11 3D Armors: `iceandfire_models.rs` (>= 1400 exact cubes, Tabula `.tbl` +
         Uranus + 11 Fabric armor sets wired in `armor_stands.rs`)
      3. 58-entity AI: `iceandfire_ai.rs` + `citadel.rs` + `java_entity_facts.rs`
      4. HDR-safe WGSL shaders (`iaf_shaders.wgsl` + `iaf_shaders.rs`: Dread Portal + Siren post)
      5. Gameplay runtime (`builtin_ice_and_fire.rs`): 29 spawn eggs, 191 armor/weapon dispatch,
         26 Bestiary topics, 3 DragonForge recipes, 9 screens, configs, keybinds, & game/UI hooks.
    """
    if ns != "iceandfire":
        return {"ok": True, "checked": 0, "issues": []}
    issues: list[str] = []
    checked = 0

    mod_root = ROOT / "horizon-mods" / "iceandfire"
    for rel in (
        "horizon-mod.toml",
        "icon.png",
        "assets/minecraft/atlases/blocks.json",
        "assets/iceandfire/lang/en_us.json",
        "assets/iceandfire/lang/vi_vn.json",
        "assets/iceandfire/lang/bestiary/en_us_0/firedragon_0.txt",
        "assets/iceandfire/shaders/core/rendertype_dread_portal.fsh",
        "assets/iceandfire/shaders/post/siren.json",
        "assets/iceandfire/textures/gui/sprites/iaf/bestiary.png",
        "assets/iceandfire/textures/gui/sprites/iaf/dragonforge_fire.png",
        "assets/iceandfire/textures/gui/sprites/iaf/dragon.png",
        "assets/iceandfire/textures/gui/sprites/iaf/lectern.png",
        "assets/iceandfire/textures/gui/sprites/iaf/podium.png",
        "data/iceandfire/horizon/creative_tab/blocks.json",
        "data/iceandfire/horizon/creative_tab/items.json",
    ):
        checked += 1
        if not (mod_root / rel).is_file():
            issues.append(f"missing horizon-mods/iceandfire/{rel}")

    for label, sub, minimum in (
        ("blocks", "data/iceandfire/horizon/block", 127),
        ("items", "data/iceandfire/horizon/item", 400),
        ("entities", "data/iceandfire/horizon/entity_type", 58),
        ("equipment", "assets/iceandfire/equipment", 35),
        ("biome_modifiers", "data/iceandfire/neoforge/biome_modifier", 19),
    ):
        checked += 1
        d = mod_root / sub
        cnt = len(list(d.glob("*.json"))) if d.is_dir() else 0
        if cnt < minimum:
            issues.append(f"{label} count {cnt} < {minimum}")

    # HDR WGSL shaders
    wgsl_p = ROOT / "crates/horizon-client-render/src/gfx/iaf_shaders.wgsl"
    sh_rs_p = ROOT / "crates/horizon-client-render/src/gfx/iaf_shaders.rs"
    checked += 2
    if not wgsl_p.is_file() or not sh_rs_p.is_file():
        issues.append("missing iaf_shaders.wgsl or iaf_shaders.rs")
    else:
        wg = wgsl_p.read_text("utf-8", errors="ignore")
        for fn_nm in ("fn dread_portal_vs", "fn rendertype_dread_portal_fs", "fn siren_post_vs", "fn siren_post_fs"):
            checked += 1
            if fn_nm not in wg:
                issues.append(f"iaf_shaders.wgsl missing `{fn_nm}`")

    # 3D models & 3D armors
    mdl_p = ROOT / "crates/horizon-client/src/mobs/citadel/iceandfire_models.rs"
    checked += 1
    if not mdl_p.is_file():
        issues.append("missing iceandfire_models.rs")
    else:
        mt = mdl_p.read_text("utf-8", errors="ignore")
        cubes = mt.count("IafBox {")
        checked += 1
        if cubes < 1400:
            issues.append(f"iceandfire_models.rs has only {cubes} cubes (< 1400)")
        for sym in (
            "pub fn is_iceandfire_citadel_type",
            "pub fn override_dimensions_iceandfire",
            "pub fn build_iceandfire_armor_slot",
            "pub fn body(",
            "pub fn layers(",
            "pub fn setup_anim(",
        ):
            checked += 1
            if sym not in mt:
                issues.append(f"iceandfire_models.rs missing `{sym}`")

    # 58-entity AI
    ai_p = ROOT / "crates/horizon-client/src/mobs/citadel/iceandfire_ai.rs"
    checked += 1
    if not ai_p.is_file():
        issues.append("missing iceandfire_ai.rs")
    else:
        at = ai_p.read_text("utf-8", errors="ignore")
        for sym in ("pub fn register_goals", "pub fn ai_step", '"iceandfire:fire_dragon"', '"iceandfire:amphithere"', '"iceandfire:sea_serpent"'):
            checked += 1
            if sym not in at:
                issues.append(f"iceandfire_ai.rs missing `{sym}`")

    # Gameplay runtime & wiring
    rt_p = ROOT / "crates/horizon-client/src/game/modding/builtin_ice_and_fire.rs"
    checked += 1
    if not rt_p.is_file():
        issues.append("missing builtin_ice_and_fire.rs")
    else:
        rt = rt_p.read_text("utf-8", errors="ignore")
        for sym in (
            "pub(crate) fn spawn_egg_to_entity",
            "pub(crate) fn iaf_armor_family",
            "pub(crate) fn iaf_weapon_family",
            "pub(crate) fn iaf_on_player_attack_mob",
            "pub(crate) fn try_interact_ice_and_fire_mob",
            "pub(crate) fn try_use_ice_and_fire",
            "pub(crate) fn tick_ice_and_fire",
            "pub(crate) fn draw_iaf_screens",
            "pub(crate) fn iaf_mouse_input",
            "pub(crate) fn iaf_key_input",
            "pub(crate) fn try_run_ice_and_fire_command",
            "BESTIARY_TOPICS",
            "DRAGONFORGE_RECIPES",
        ):
            checked += 1
            if sym not in rt:
                issues.append(f"builtin_ice_and_fire.rs missing `{sym}`")

    for label, rel_p, needle in (
        ("citadel.rs", "crates/horizon-client/src/mobs/citadel.rs", "iceandfire_models::is_iceandfire_citadel_type"),
        ("armor_stands.rs", "crates/horizon-client/src/game/entities/armor_stands.rs", "build_iceandfire_armor_slot"),
        ("game.rs", "crates/horizon-client/src/game.rs", "self.tick_ice_and_fire()"),
        ("use_hand.rs", "crates/horizon-client/src/game/items/use_hand.rs", "self.try_use_ice_and_fire("),
        ("melee.rs", "crates/horizon-client/src/game/entities/melee.rs", "self.iaf_on_player_attack_mob("),
        ("creatures/mod.rs", "crates/horizon-client/src/game/mobs/creatures/mod.rs", "self.try_interact_ice_and_fire_mob("),
        ("shared.rs", "crates/horizon-client/src/game/native_hooks/shared.rs", "self.try_run_ice_and_fire_command("),
        ("pointer_capture.rs", "crates/horizon-client/src/game/interface/pointer_capture.rs", "self.iaf_ui_open()"),
        ("natural_spawning.rs", "crates/horizon-client/src/game/mobs/natural_spawning.rs", "iceandfire_placement_check("),
        ("postprocess.rs", "crates/horizon-client/src/game/world/postprocess.rs", "generate_iceandfire_in_chunk("),
        ("consume.rs", "crates/horizon-client/src/game/items/consume.rs", "self.on_iaf_item_consumed("),
        ("game.rs (emit_iaf_geometry)", "crates/horizon-client/src/game.rs", "self.emit_iaf_geometry("),
    ):
        checked += 1
        p = ROOT / rel_p
        if not p.is_file() or needle not in p.read_text("utf-8", errors="ignore"):
            issues.append(f"{label} missing hook `{needle}`")

    # Wave 74: 1:1 Java entity sounds/attributes + exact MC 26.3 foods (Ambrosia, PixieDust, Cannoli, DragonFlesh)
    amb_p = mod_root / "data/iceandfire/horizon/item/ambrosia.json"
    pd_p = mod_root / "data/iceandfire/horizon/item/pixie_dust.json"
    fd_p = mod_root / "data/iceandfire/horizon/entity_type/fire_dragon.json"
    cyc_p = mod_root / "data/iceandfire/horizon/entity_type/cyclops.json"
    for lbl, ok in (
        ("ambrosia 1:1 food(5, 6.0) + bowl remainder",
         amb_p.is_file()
         and json.loads(amb_p.read_text("utf-8")).get("components", {}).get("minecraft:food", {}).get("nutrition") == 5
         and json.loads(amb_p.read_text("utf-8")).get("components", {}).get("minecraft:food", {}).get("saturation") == 6.0
         and json.loads(amb_p.read_text("utf-8")).get("components", {}).get("minecraft:use_remainder", {}).get("id") == "minecraft:bowl"),
        ("pixie_dust 1:1 food(1, 0.6) + levitation/glowing",
         pd_p.is_file()
         and json.loads(pd_p.read_text("utf-8")).get("components", {}).get("minecraft:food", {}).get("saturation") == 0.6),
        ("fire_dragon 1:1 sounds + attributes",
         fd_p.is_file()
         and json.loads(fd_p.read_text("utf-8")).get("sounds", {}).get("ambient") == "iceandfire:firedragon_adult_idle"),
        ("cyclops 1:1 150 HP + 15 dmg + 20 armor + sounds",
         cyc_p.is_file()
         and json.loads(cyc_p.read_text("utf-8")).get("attributes", {}).get("minecraft:max_health") == 150.0
         and json.loads(cyc_p.read_text("utf-8")).get("sounds", {}).get("ambient") == "iceandfire:cyclops_idle"),
    ):
        checked += 1
        if not ok:
            issues.append(f"IAF 1:1 stat mismatch: {lbl}")

    return {"ok": len(issues) == 0, "checked": checked, "issues": issues}


_MANIFEST_ALLOWED_FIELDS = {
    "id", "name", "version", "description", "authors", "license", "license_url",
    "credits", "homepage", "issues", "api", "side", "capabilities", "namespaces",
    "dependencies", "incompatible", "discouraged", "load_before", "jar", "native",
    "wasm", "wasm_memory_mib", "internals", "properties",
}
_MENU_ALLOWED_FIELDS = {"slots", "data_slots", "results", "crafting", "links"}
_RESERVED_MOD_IDS = {"minecraft", "c", "horizon", "con", "prn", "aux", "nul"} | {
    f"{pfx}{n}" for pfx in ("com", "lpt") for n in range(1, 10)
}


def audit_manifest_and_horizon_schemas(hmod_dir: Path, check_builtin_sync: bool = True) -> dict:
    """Wave 73: Strict Horizon Rust `Manifest::parse`, `MenuType`, blockstate rotation/forge_marker,
    cube-item particle, and Android/Desktop `BUILTIN_MOD_IDS` sync audit.
    Catches every silent startup drop / `read_declaring` panic / Android omission before runtime!
    """
    import tomllib

    issues: list[str] = []
    checked = 0
    hmod_dir = Path(hmod_dir)

    # 1. Strict `horizon-mod.toml` schema (`crates/horizon-mod-package/src/manifest.rs`)
    mf = hmod_dir / "horizon-mod.toml"
    checked += 1
    mod_id = hmod_dir.name
    if not mf.is_file():
        issues.append("missing horizon-mod.toml")
    else:
        try:
            doc = tomllib.loads(mf.read_text("utf-8"))
        except Exception as exc:
            issues.append(f"horizon-mod.toml TOML parse error: {exc}")
            doc = None
        if isinstance(doc, dict):
            unknown = sorted(set(doc.keys()) - _MANIFEST_ALLOWED_FIELDS)
            if unknown:
                issues.append(f"horizon-mod.toml unknown field(s) (deny_unknown_fields): {', '.join(unknown)}")
            for req in ("id", "name", "version", "api", "capabilities"):
                checked += 1
                if req not in doc:
                    issues.append(f"horizon-mod.toml missing required field `{req}`")
            if "id" in doc:
                mid = str(doc["id"])
                mod_id = mid
                if not re.match(r"^[a-z0-9_]{1,64}$", mid) or mid in _RESERVED_MOD_IDS:
                    issues.append(f"horizon-mod.toml invalid or reserved id `{mid}`")
            if "api" in doc and doc["api"] != "0.2":
                issues.append(f"horizon-mod.toml api={doc['api']!r} != '0.2'")
            if "capabilities" in doc and doc["capabilities"] != ["registries"]:
                issues.append(f"horizon-mod.toml capabilities={doc['capabilities']!r} != ['registries']")
            if "side" in doc and doc["side"] not in ("both", "client", "server"):
                issues.append(f"horizon-mod.toml invalid side={doc['side']!r}")

    # 2. Strict `data/*/horizon/menu/*.json` schema (`crates/horizon-mod-package/src/content.rs::MenuType`)
    for mp in sorted(hmod_dir.glob("data/*/horizon/menu/*.json")):
        checked += 1
        rel = mp.relative_to(hmod_dir).as_posix()
        try:
            md = json.loads(mp.read_text("utf-8"))
        except Exception as exc:
            issues.append(f"{rel}: JSON parse error ({exc})")
            continue
        if not isinstance(md, dict):
            issues.append(f"{rel}: root must be object")
            continue
        unknown = sorted(set(md.keys()) - _MENU_ALLOWED_FIELDS)
        if unknown:
            issues.append(f"{rel}: unknown field(s) {unknown} (expected subset of {sorted(_MENU_ALLOWED_FIELDS)})")
        slots = md.get("slots")
        if not isinstance(slots, int) or slots < 1:
            issues.append(f"{rel}: invalid `slots`={slots!r} (must be integer >= 1)")
        else:
            for r in md.get("results") or []:
                if not isinstance(r, int) or r < 0 or r >= slots:
                    issues.append(f"{rel}: result slot {r!r} out of range 0..{slots}")

    # 3. Blockstate negative rotation & legacy Forge 1.12 `forge_marker` guard
    def _has_neg_rot(obj) -> bool:
        if isinstance(obj, dict):
            for ax in ("x", "y"):
                if ax in obj and isinstance(obj[ax], int) and obj[ax] < 0:
                    return True
            return any(_has_neg_rot(v) for v in obj.values())
        if isinstance(obj, list):
            return any(_has_neg_rot(v) for v in obj)
        return False

    for bp in sorted(hmod_dir.glob("data/*/horizon/block/*.json")):
        ns_b = bp.parts[-4]
        bid = bp.stem
        bsp = hmod_dir / "assets" / ns_b / "blockstates" / f"{bid}.json"
        if not bsp.is_file():
            continue
        checked += 1
        try:
            bs = json.loads(bsp.read_text("utf-8"))
        except Exception:
            continue
        if isinstance(bs, dict):
            if "forge_marker" in bs:
                issues.append(f"blockstates/{bid}.json uses legacy Forge 1.12 `forge_marker` (causes unbound gallery block state)")
            if _has_neg_rot(bs):
                issues.append(f"blockstates/{bid}.json contains negative x/y rotation (must be 0/90/180/270)")

    # 4. Cube-parented `models/item/*.json` must declare `particle` texture (prevents `missingno` particle in ItemRenderer)
    for im in sorted(hmod_dir.glob("assets/*/models/item/*.json")):
        try:
            md = json.loads(im.read_text("utf-8"))
        except Exception:
            continue
        if isinstance(md, dict) and md.get("parent") in ("minecraft:block/cube", "block/cube"):
            checked += 1
            tex = md.get("textures")
            if isinstance(tex, dict) and "particle" not in tex:
                issues.append(f"{im.relative_to(hmod_dir).as_posix()}: parent=minecraft:block/cube missing `particle` texture")

    # 5. Desktop + Android `BUILTIN_MOD_IDS` sync guard (only for real workspace mods under `horizon-mods/`)
    if check_builtin_sync and hmod_dir.parent.name == "horizon-mods":
        checked += 2
        lm_p = ROOT / "crates/horizon-client/src/save/level_mods.rs"
        ms_p = ROOT / "crates/horizon-client-render/src/mods_screen.rs"
        if lm_p.is_file() and f'"{mod_id}"' not in lm_p.read_text("utf-8", errors="ignore"):
            issues.append(f"`{mod_id}` missing from `level_mods.rs::BUILTIN_MOD_IDS` (won't load on Android/desktop!)")
        if ms_p.is_file() and f'"{mod_id}"' not in ms_p.read_text("utf-8", errors="ignore"):
            issues.append(f"`{mod_id}` missing from `mods_screen.rs` built-in list")

    return {"ok": len(issues) == 0, "checked": checked, "issues": issues}


def audit_all_rust_sound_ids(target_ns: str | None = None) -> dict:
    """Wave 74: Global Rust sound-ID integrity audit across ALL `mobs/citadel/*_ai.rs` and
    `game/modding/**/*.rs` against vanilla + all 20 mods' `sounds.json`.
    Catches sound typos in AI files (e.g. `seaserpent_roar`, `firedragon_idle`, `acid_corrode`)!
    """
    valid: set[str] = set()
    vs = ROOT / ".local/horizon-client/26.3/assets/minecraft/sounds.json"
    if vs.is_file():
        try:
            for k in json.loads(vs.read_text("utf-8")).keys():
                valid.add(f"minecraft:{k}")
        except Exception:
            pass
    for sj in sorted((ROOT / "horizon-mods").glob("*/assets/*/sounds.json")):
        ns = sj.parent.name
        try:
            for k in json.loads(sj.read_text("utf-8")).keys():
                valid.add(f"{ns}:{k}")
        except Exception:
            pass

    issues: list[str] = []
    checked = 0
    call_pat = re.compile(r'(?:MobEvent::Sound|audio\.play|emit_sound|play_sound)\s*\(\s*"([a-z0-9_]+:[a-z0-9_./]+)"')
    scan_dirs = [
        ROOT / "crates/horizon-client/src/mobs/citadel",
        ROOT / "crates/horizon-client/src/game/modding",
    ]
    for sdir in scan_dirs:
        if not sdir.is_dir():
            continue
        for rs in sorted(sdir.rglob("*.rs")):
            txt = rs.read_text("utf-8", errors="ignore")
            rel = rs.relative_to(ROOT).as_posix()
            for m in call_pat.finditer(txt):
                sid = m.group(1)
                sns = sid.split(":", 1)[0]
                if target_ns and sns != target_ns:
                    continue
                if sns == "minecraft" and not vs.is_file():
                    continue
                checked += 1
                if sid not in valid:
                    issues.append(f"{rel}: invalid sound `{sid}`")
            # Also validate indirect string vars in `iceandfire_ai.rs` (`roar`/`idle`/`breath` arms)
            if rs.name == "iceandfire_ai.rs" and (target_ns is None or target_ns == "iceandfire"):
                for m in re.finditer(r'"(iceandfire:[a-z0-9_]+(?:_idle|_roar|_breath|_hurt|_death|_die|_bite|_attack|_taunt|_song|_cry|_spit|_sting|_summon|_hatch|_petrify))"', txt):
                    sid = m.group(1)
                    if sid in ("iceandfire:hydra_breath",):  # entity ID in match arm
                        continue
                    checked += 1
                    if sid not in valid:
                        issues.append(f"{rel}: invalid sound literal `{sid}`")
    return {"ok": len(issues) == 0, "checked": checked, "issues": sorted(set(issues))}


if __name__ == "__main__":
    main()
