#!/usr/bin/env python3
"""Horizon Mod Port Studio — Fast Java-vs-Rust Mod Parity Scanner, Scaffolder & Local Web UI.

One zero-dependency Python tool shared by both the human developer (Local Web Dashboard)
and AI agents (fast CLI / JSON mode):

  python tools/mod_port_studio.py serve [--port 8765] [--no-open]
  python tools/mod_port_studio.py scan <mod_id> [--java <jar_or_dir>] [--json [out.json]]
  python tools/mod_port_studio.py xray <jar_or_dir> [--out <report.json>]
  python tools/mod_port_studio.py scaffold <jar_or_dir> --mod-id <id> --out <dir>
"""

from __future__ import annotations

import argparse
import difflib
import http.server
import json
import os
import re
import shutil
import socketserver
import subprocess
import sys
import tempfile
import threading
import time
import urllib.parse
import webbrowser
import zipfile
from dataclasses import asdict, dataclass, field
from pathlib import Path
from typing import Any

if os.name == "nt":
    if hasattr(sys.stdout, "reconfigure"):
        sys.stdout.reconfigure(encoding="utf-8", errors="replace")
    if hasattr(sys.stderr, "reconfigure"):
        sys.stderr.reconfigure(encoding="utf-8", errors="replace")

REPO_ROOT = Path(__file__).resolve().parent.parent

# Known mod configurations in this repo (new mods in horizon-mods/* are also auto-discovered).
KNOWN_MODS: dict[str, dict[str, Any]] = {
    "archies_dinosaurs": {
        "display_name": "Archie's Dinosaurs",
        "namespaces": ["ec_ad"],
        "horizon_mod_dir": "horizon-mods/archies_dinosaurs",
        "java_path": ".local/archies-dinosaurs-java/extracted",
        "rust_files": [
            "crates/horizon-client/src/game/modding/builtin_archies_dinosaurs.rs",
            "crates/horizon-client/src/game/modding/archies_config.rs",
            "crates/horizon-client/src/game/modding/archies_guidebook.rs",
            "crates/horizon-client/src/game/mobs/creatures/mod.rs",
            "crates/horizon-client/src/game/items/hand.rs",
            "crates/horizon-client/src/game/items/item_use.rs",
            "crates/horizon-client/src/game/items/using_item.rs",
            "crates/horizon-client/src/game/items/potions.rs",
            "crates/horizon-client/src/game/entities/player_equip.rs",
            "crates/horizon-client/src/mobs/species.rs",
            "crates/horizon-client/src/mobs/citadel.rs",
            "crates/horizon-client/src/mobs/citadel/astemir.rs",
            "crates/horizon-client/src/mobs/ai.rs",
            "crates/horizon-client/src/game.rs",
        ],
        "config_file": "crates/horizon-client/src/game/modding/archies_config.rs",
    },
    "alexsmobs": {
        "display_name": "Alex's Mobs",
        "namespaces": ["alexsmobs"],
        "horizon_mod_dir": "horizon-mods/alexsmobs",
        "java_path": ".local/alexsmobs-java",
        "rust_files": [
            "crates/horizon-client/src/game/modding/builtin_alexs_mobs.rs",
            "crates/horizon-client/src/game/modding/builtin_alexs_mobs/falconry.rs",
            "crates/horizon-client/src/game/modding/builtin_alexs_mobs/pack1.rs",
            "crates/horizon-client/src/mobs/species.rs",
            "crates/horizon-client/src/mobs/citadel.rs",
        ],
    },
    "artifacts": {
        "display_name": "Artifacts",
        "namespaces": ["artifacts"],
        "horizon_mod_dir": "horizon-mods/artifacts",
        "java_path": ".local/artifacts-java",
        "rust_files": [
            "crates/horizon-client/src/game/modding/builtin_artifacts.rs",
        ],
    },
    "relics": {
        "display_name": "Relics",
        "namespaces": ["relics"],
        "horizon_mod_dir": "horizon-mods/relics",
        "java_path": ".local/relics-java",
        "rust_files": [
            "crates/horizon-client/src/game/modding/builtin_relics.rs",
            "crates/horizon-client/src/game/modding/builtin_relics_ui.rs",
        ],
    },
    "reliquified_artifacts": {
        "display_name": "Reliquified Artifacts",
        "namespaces": ["ramcompat", "reliquified_artifacts"],
        "horizon_mod_dir": "horizon-mods/reliquified_artifacts",
        "java_path": ".local/ram-compat-java",
        "rust_files": [
            "crates/horizon-client/src/game/modding/builtin_relics.rs",
            "crates/horizon-client/src/game/modding/builtin_relics_ui.rs",
        ],
    },
    "waystones": {
        "display_name": "Waystones",
        "namespaces": ["waystones"],
        "horizon_mod_dir": "horizon-mods/waystones",
        "java_path": ".local/waystones-java/Waystones",
        "rust_files": [
            "crates/horizon-client/src/game/modding/builtin_waystones.rs",
        ],
    },
    "curios": {
        "display_name": "Curios",
        "namespaces": ["curios"],
        "horizon_mod_dir": "horizon-mods/curios",
        "java_path": None,
        "rust_files": [
            "crates/horizon-client/src/game/modding/builtin_curios.rs",
        ],
    },
}

# Vanilla block template defaults (hardness, explosion_resistance, light, requires_tool)
# used when a Horizon block JSON omits explicit property overrides.
VANILLA_BLOCK_DEFAULTS: dict[str, dict[str, Any]] = {
    "minecraft:stone": {"hardness": 1.5, "explosion_resistance": 6.0, "light": 0, "requires_tool": True},
    "minecraft:stone_bricks": {"hardness": 1.5, "explosion_resistance": 6.0, "light": 0, "requires_tool": True},
    "minecraft:stone_brick_stairs": {"hardness": 1.5, "explosion_resistance": 6.0, "light": 0, "requires_tool": True},
    "minecraft:stone_brick_slab": {"hardness": 1.5, "explosion_resistance": 6.0, "light": 0, "requires_tool": True},
    "minecraft:stone_brick_wall": {"hardness": 1.5, "explosion_resistance": 6.0, "light": 0, "requires_tool": True},
    "minecraft:cracked_stone_bricks": {"hardness": 1.5, "explosion_resistance": 6.0, "light": 0, "requires_tool": True},
    "minecraft:polished_andesite": {"hardness": 1.5, "explosion_resistance": 6.0, "light": 0, "requires_tool": True},
    "minecraft:polished_andesite_stairs": {"hardness": 1.5, "explosion_resistance": 6.0, "light": 0, "requires_tool": True},
    "minecraft:polished_andesite_slab": {"hardness": 1.5, "explosion_resistance": 6.0, "light": 0, "requires_tool": True},
    "minecraft:andesite_wall": {"hardness": 1.5, "explosion_resistance": 6.0, "light": 0, "requires_tool": True},
    "minecraft:raw_gold_block": {"hardness": 5.0, "explosion_resistance": 6.0, "light": 0, "requires_tool": True},
    "minecraft:raw_iron_block": {"hardness": 5.0, "explosion_resistance": 6.0, "light": 0, "requires_tool": True},
    "minecraft:iron_block": {"hardness": 5.0, "explosion_resistance": 6.0, "light": 0, "requires_tool": True},
    "minecraft:iron_chain": {"hardness": 5.0, "explosion_resistance": 6.0, "light": 0, "requires_tool": True},
    "minecraft:chain": {"hardness": 5.0, "explosion_resistance": 6.0, "light": 0, "requires_tool": True},
    "minecraft:lantern": {"hardness": 3.5, "explosion_resistance": 3.5, "light": 15, "requires_tool": True},
    "minecraft:glass": {"hardness": 0.3, "explosion_resistance": 0.3, "light": 0, "requires_tool": False},
    "minecraft:white_glazed_terracotta": {"hardness": 1.4, "explosion_resistance": 1.4, "light": 0, "requires_tool": True},
    "minecraft:diamond_ore": {"hardness": 3.0, "explosion_resistance": 3.0, "light": 0, "requires_tool": True},
    "minecraft:deepslate_diamond_ore": {"hardness": 4.5, "explosion_resistance": 3.0, "light": 0, "requires_tool": True},
}

# Vanilla item template defaults (rarity, max_stack_size)
VANILLA_ITEM_DEFAULTS: dict[str, dict[str, Any]] = {
    "minecraft:book": {"rarity": "common", "max_stack_size": 64},
    "minecraft:goat_horn": {"rarity": "common", "max_stack_size": 1},
    "minecraft:bow": {"rarity": "common", "max_stack_size": 1},
    "minecraft:apple": {"rarity": "common", "max_stack_size": 64},
    "minecraft:emerald": {"rarity": "common", "max_stack_size": 64},
    "minecraft:prismarine_shard": {"rarity": "common", "max_stack_size": 64},
    "minecraft:arrow": {"rarity": "common", "max_stack_size": 64},
    "minecraft:iron_sword": {"rarity": "common", "max_stack_size": 1},
    "minecraft:golden_sword": {"rarity": "common", "max_stack_size": 1},
    "minecraft:diamond_sword": {"rarity": "common", "max_stack_size": 1},
    "minecraft:netherite_sword": {"rarity": "common", "max_stack_size": 1},
    "minecraft:mace": {"rarity": "epic", "max_stack_size": 1},
}

# Fabric Intermediary field -> Minecraft Rarity enum
INTERMEDIARY_RARITY = {
    "field_8906": "common",
    "field_8907": "uncommon",
    "field_8903": "rare",
    "field_8904": "epic",
    "COMMON": "common",
    "UNCOMMON": "uncommon",
    "RARE": "rare",
    "EPIC": "epic",
}

INTERMEDIARY_EFFECT_CATEGORY = {
    "field_18271": "beneficial",
    "field_18274": "beneficial",
    "field_18272": "harmful",
    "field_18273": "neutral",
    "BENEFICIAL": "beneficial",
    "HARMFUL": "harmful",
    "NEUTRAL": "neutral",
}


@dataclass
class CheckItem:
    id: str
    category: str  # sounds | particles | blocks | items | entities | effects | files | mixins | code
    status: str    # pass | fail | warn | info
    title: str
    java_val: str = ""
    rust_val: str = ""
    location: str = ""
    detail: str = ""
    suggestion: str = ""


def find_javap() -> str | None:
    found = shutil.which("javap")
    if found:
        return found
    java_home = os.environ.get("JAVA_HOME")
    if java_home:
        cand = Path(java_home) / "bin" / ("javap.exe" if os.name == "nt" else "javap")
        if cand.is_file():
            return str(cand)
    if os.name == "nt":
        java_dir = Path("C:/Program Files/Java")
        if java_dir.is_dir():
            for jdk in sorted(java_dir.iterdir(), reverse=True):
                cand = jdk / "bin" / "javap.exe"
                if cand.is_file():
                    return str(cand)
    return None


def discover_mods() -> list[dict[str, Any]]:
    mods: dict[str, dict[str, Any]] = {}
    for mid, cfg in KNOWN_MODS.items():
        hdir = REPO_ROOT / cfg["horizon_mod_dir"] if cfg.get("horizon_mod_dir") else None
        jpath = REPO_ROOT / cfg["java_path"] if cfg.get("java_path") else None
        mods[mid] = {
            "id": mid,
            "display_name": cfg["display_name"],
            "namespaces": cfg["namespaces"],
            "horizon_mod_dir": cfg.get("horizon_mod_dir") or "",
            "horizon_exists": bool(hdir and hdir.is_dir()),
            "java_path": cfg.get("java_path") or "",
            "java_exists": bool(jpath and jpath.exists()),
            "rust_files": cfg.get("rust_files", []),
            "config_file": cfg.get("config_file", ""),
        }
    hmods_root = REPO_ROOT / "horizon-mods"
    if hmods_root.is_dir():
        for d in sorted(hmods_root.iterdir()):
            if not d.is_dir() or d.name in mods:
                continue
            ns = [p.name for p in (d / "assets").iterdir() if p.is_dir()] if (d / "assets").is_dir() else [d.name]
            mods[d.name] = {
                "id": d.name,
                "display_name": d.name.replace("_", " ").title(),
                "namespaces": ns or [d.name],
                "horizon_mod_dir": f"horizon-mods/{d.name}",
                "horizon_exists": True,
                "java_path": "",
                "java_exists": False,
                "rust_files": [],
                "config_file": "",
            }
    return list(mods.values())


def run_javap_batch(javap_bin: str, class_files: list[Path]) -> dict[Path, str]:
    """Disassemble a list of .class files in batched JVM invocations (10-30x faster)."""
    if not class_files:
        return {}
    results: dict[Path, str] = {}
    batch_size = 60
    for i in range(0, len(class_files), batch_size):
        batch = class_files[i : i + batch_size]
        try:
            proc = subprocess.run(
                [javap_bin, "-c", "-p", *[str(p) for p in batch]],
                capture_output=True,
                text=True,
                encoding="utf-8",
                errors="replace",
                timeout=60,
            )
            output = proc.stdout
        except Exception:
            continue
        # Split output by `Compiled from "` or `public/final/abstract class ` headers.
        chunks = re.split(r'(?m)^(?=Compiled from "|(?:public |private |protected |abstract |final )*(?:class|interface|enum) )', output)
        by_class_name: dict[str, str] = {}
        cur_name: str | None = None
        cur_buf: list[str] = []
        for ch in chunks:
            m = re.search(r'(?m)^(?:public |private |protected |abstract |final )*(?:class|interface|enum)\s+([A-Za-z0-9_.$]+)', ch)
            if m:
                if cur_name and cur_buf:
                    by_class_name[cur_name] = "".join(cur_buf)
                cur_name = m.group(1)
                cur_buf = [ch]
            elif cur_name:
                cur_buf.append(ch)
        if cur_name and cur_buf:
            by_class_name[cur_name] = "".join(cur_buf)

        # Match back to class_files by suffix path
        for cf in batch:
            norm = str(cf).replace("\\", "/")
            stem_dot = norm[:-6].replace("/", ".")
            matched = None
            for cname, body in by_class_name.items():
                if stem_dot.endswith(cname):
                    matched = body
                    break
            if matched:
                results[cf] = matched
    return results


def parse_const_number(line: str) -> float | None:
    """Extract numeric constant from a single javap bytecode instruction line."""
    s = line.strip()
    m = re.search(r"//\s*(?:float|double)\s+(-?[0-9.]+)[fd]?", s)
    if m:
        return float(m.group(1))
    m = re.search(r"//\s*int\s+(-?[0-9]+)", s)
    if m:
        return float(int(m.group(1)))
    m = re.search(r"\b(?:bipush|sipush)\s+(-?[0-9]+)\b", s)
    if m:
        return float(int(m.group(1)))
    const_map = {
        "iconst_m1": -1.0, "iconst_0": 0.0, "iconst_1": 1.0, "iconst_2": 2.0,
        "iconst_3": 3.0, "iconst_4": 4.0, "iconst_5": 5.0,
        "fconst_0": 0.0, "fconst_1": 1.0, "fconst_2": 2.0,
        "dconst_0": 0.0, "dconst_1": 1.0,
    }
    for tok, val in const_map.items():
        if re.search(rf"\b{tok}\b", s):
            return val
    return None


def extract_java_blueprint(java_root: Path, namespaces: list[str], javap_bin: str | None) -> dict[str, Any]:
    """Extract structured facts (files, mixins, blocks, items, effects, entities, sounds, particles)
    from either an extracted mod directory or a .jar archive."""
    tmp_dir: tempfile.TemporaryDirectory[str] | None = None
    work_root = java_root
    if java_root.is_file() and java_root.suffix.lower() in (".jar", ".zip"):
        tmp_dir = tempfile.TemporaryDirectory(prefix="horizon_mod_xray_")
        work_root = Path(tmp_dir.name)
        with zipfile.ZipFile(java_root, "r") as zf:
            zf.extractall(work_root)

    try:
        blueprint: dict[str, Any] = {
            "source_path": str(java_root),
            "namespaces": list(namespaces),
            "data_files": {},
            "asset_files": {},
            "sounds_json": {},
            "particles": {},
            "mixins": [],
            "class_count": 0,
            "class_groups": {},
            "mob_effects": {},
            "blocks": {},
            "items": {},
            "weapons": {},
            "armors": {},
            "entities": {},
        }

        # 1. Find resource roots (works for both extracted jar and Gradle repo)
        res_roots: list[Path] = []
        if (work_root / "assets").is_dir() or (work_root / "data").is_dir():
            res_roots.append(work_root)
        for sub in (
            "src/main/resources",
            "common/src/main/resources",
            "common/src/generated/resources",
            "Common/src/main/resources",
            "fabric/src/main/resources",
            "neoforge/src/main/resources",
        ):
            cand = work_root / sub
            if cand.is_dir():
                res_roots.append(cand)

        # Auto-detect namespaces if none specified (prefer primary mod id & assets weight over compat data dirs)
        if not blueprint["namespaces"]:
            primary_ids: set[str] = set()
            for rr in res_roots:
                fmj = rr / "fabric.mod.json"
                if fmj.is_file():
                    try:
                        fid = json.loads(fmj.read_text("utf-8-sig")).get("id")
                        if isinstance(fid, str) and fid:
                            primary_ids.add(fid)
                    except Exception:
                        pass
                for mt in (rr / "META-INF" / "mods.toml", rr / "META-INF" / "neoforge.mods.toml"):
                    if mt.is_file():
                        for m in re.finditer(r'modId\s*=\s*"([^"]+)"', mt.read_text("utf-8", errors="replace")):
                            primary_ids.add(m.group(1))
            ns_scores: dict[str, int] = {}
            for rr in res_roots:
                for kind, weight in (("assets", 5), ("data", 1)):
                    kd = rr / kind
                    if kd.is_dir():
                        for child in kd.iterdir():
                            if child.is_dir() and child.name not in ("minecraft", "c", "forge", "neoforge", "fabric"):
                                cnt = sum(1 for p in child.rglob("*") if p.is_file())
                                bonus = 1_000_000 if child.name in primary_ids else 0
                                ns_scores[child.name] = ns_scores.get(child.name, 0) + cnt * weight + bonus
            blueprint["namespaces"] = [k for k, _ in sorted(ns_scores.items(), key=lambda kv: (-kv[1], kv[0]))]

        ns_list = blueprint["namespaces"]

        # 2. Collect data/assets files, sounds.json, Bedrock particles, and mixins.json
        for rr in res_roots:
            for ns in ns_list:
                dd = rr / "data" / ns
                if dd.is_dir():
                    for p in dd.rglob("*"):
                        if p.is_file():
                            rel = p.relative_to(dd).as_posix()
                            blueprint["data_files"][f"{ns}/{rel}"] = True
                ad = rr / "assets" / ns
                if ad.is_dir():
                    for p in ad.rglob("*"):
                        if p.is_file():
                            rel = p.relative_to(ad).as_posix()
                            blueprint["asset_files"][f"{ns}/{rel}"] = True
                    sj = ad / "sounds.json"
                    if sj.is_file():
                        try:
                            data = json.loads(sj.read_text("utf-8-sig"))
                            for k, v in data.items():
                                blueprint["sounds_json"][f"{ns}:{k}"] = v
                        except Exception:
                            pass
                    pdir = ad / "particles"
                    if pdir.is_dir():
                        for pf in pdir.rglob("*.json"):
                            try:
                                pdata = json.loads(pf.read_text("utf-8-sig"))
                                ident = (
                                    pdata.get("particle_effect", {})
                                    .get("description", {})
                                    .get("identifier")
                                )
                                if ident:
                                    blueprint["particles"][ident] = pf.relative_to(ad).as_posix()
                            except Exception:
                                pass
            # Mixin configs
            for mf in rr.glob("*mixin*.json"):
                try:
                    mdata = json.loads(mf.read_text("utf-8-sig"))
                    pkg = mdata.get("package", "")
                    for side_key in ("mixins", "client", "server"):
                        for cls in mdata.get(side_key, []):
                            blueprint["mixins"].append({
                                "name": cls,
                                "package": pkg,
                                "side": side_key,
                                "config": mf.name,
                            })
                except Exception:
                    pass

        # 3. Class / source census + targeted bytecode extraction
        class_files = sorted(work_root.rglob("*.class"))
        # Filter out third-party shaded libs if mod's own package is detectable
        mod_classes = [c for c in class_files if "META-INF" not in c.parts]
        blueprint["class_count"] = len(mod_classes)

        groups: dict[str, int] = {}
        interesting: list[Path] = []
        for cf in mod_classes:
            name = cf.stem
            parts_lower = [p.lower() for p in cf.parts]
            if any("mixin" in p for p in parts_lower):
                grp = "mixin"
            elif any(p in ("entity", "mob", "projectile") for p in parts_lower):
                grp = "entity"
            elif any(p in ("block", "blocks") for p in parts_lower):
                grp = "block"
            elif any(p in ("item", "items", "weapon", "armor") for p in parts_lower):
                grp = "item"
            elif any(p in ("effect", "effects") for p in parts_lower):
                grp = "effect"
            elif any(p in ("network", "networking", "packet", "message") for p in parts_lower):
                grp = "networking"
            elif any(p in ("client", "render", "renderer", "model", "screen", "gui") for p in parts_lower):
                grp = "client"
            elif any(p in ("worldgen", "structure", "feature") for p in parts_lower):
                grp = "worldgen"
            else:
                grp = "other"
            groups[grp] = groups.get(grp, 0) + 1

            # Pick key registry & stat classes for fast bytecode inspection (~30-50 classes -> <2s!)
            if "$" not in name and (
                re.search(r"(Blocks|Items|EntityTypes|MobEffects|SoundEvents|Particles|ArmorMaterials)$", name)
                or re.search(r"(MobEffect|Effect)[A-Z]", name)
                or name.endswith(("ArmorItem", "WeaponItem", "MaceItem", "ScytheItem", "ClawsItem", "BowItem", "HornItem", "BookItem", "EggItem", "Entity"))
                or name in ("ADWeaponItem", "ADArmorItem", "AmberOre", "AmberLampBlock", "TotemBlock")
            ):
                interesting.append(cf)
        blueprint["class_groups"] = groups

        if javap_bin and interesting:
            dis = run_javap_batch(javap_bin, interesting)
            _parse_java_bytecode_facts(dis, blueprint)

        return blueprint
    finally:
        if tmp_dir is not None:
            tmp_dir.cleanup()


def _parse_java_bytecode_facts(dis: dict[Path, str], bp: dict[str, Any]) -> None:
    """Parse exact constants (mob effect colors, entity fireImmune/sizes/DEFAULT_STATS,
    weapon DEFAULT_STATS, item rarity, block strength/light) from javap output.
    Runs in two passes so individual subclasses are parsed before registry classes map their IDs."""
    items_list = list(dis.items())
    registry_suffixes = ("MobEffects", "Items", "EntityTypes", "Blocks")
    pass1 = [(cf, code) for cf, code in items_list if not cf.stem.endswith(registry_suffixes)]
    pass2 = [(cf, code) for cf, code in items_list if cf.stem.endswith(registry_suffixes)]

    for cf, code in pass1 + pass2:
        cls = cf.stem

        # --- A. MobEffect subclasses: super(MobEffectCategory, int color) ---
        if "extends net.minecraft.class_1291" in code or "extends net.minecraft.world.effect.MobEffect" in code:
            ctor = re.search(r"(?:protected|public).*?" + re.escape(cls) + r"\([^)]*\);\s*Code:(.*?)(?=\n\s*\n|\n\})", code, re.S)
            if ctor:
                body = ctor.group(1)
                cat = None
                color = None
                for line in body.splitlines():
                    for k, v in INTERMEDIARY_EFFECT_CATEGORY.items():
                        if k in line:
                            cat = v
                    if "invokespecial" in line and "<init>" in line:
                        break
                    num = parse_const_number(line)
                    if num is not None:
                        color = int(num)
                if cat or color is not None:
                    # Convert MobEffectFallNegation -> fall_negation, MobEffectTracker -> tracked
                    key = re.sub(r"^MobEffect", "", cls)
                    key = re.sub(r"(?<!^)(?=[A-Z])", "_", key).lower()
                    bp["mob_effects"][key] = {
                        "class": cls,
                        "category": cat or "unknown",
                        "color": color,
                    }

        # Map ADMobEffects static names -> class names (handles Tracker -> tracked!)
        if cls.endswith("MobEffects"):
            # Look for String "tracked" followed closely by class name in static{}
            static_m = re.search(r"static \{\};(.*)", code, re.S)
            if static_m:
                sbody = static_m.group(1)
                # Map Field NAME -> string literal
                str_to_cls: dict[str, str] = {}
                for m in re.finditer(r"public static final .*?<([A-Za-z0-9_.$]+),.*?>\s+([A-Z0-9_]+);", code):
                    c_short = m.group(1).rsplit(".", 1)[-1]
                    str_to_cls[m.group(2)] = c_short
                last_str = None
                for line in sbody.splitlines():
                    sm = re.search(r"//\s*String\s+([a-z0-9_]+)", line)
                    if sm:
                        last_str = sm.group(1)
                    pm = re.search(r"putstatic.*//\s*Field\s+([A-Z0-9_]+):", line)
                    if pm and last_str and pm.group(1) in str_to_cls:
                        target_cls = str_to_cls[pm.group(1)]
                        # Re-key mob_effects entry to exact registry id
                        for ek, ev in list(bp["mob_effects"].items()):
                            if ev.get("class") == target_cls and ek != last_str:
                                bp["mob_effects"][last_str] = bp["mob_effects"].pop(ek)
                                break
                        last_str = None

        # --- B. Item rarity in Item subclasses (GuideBookItem, ScorchingHornItem, etc.) ---
        if cls.endswith("Item") and "class_1814" in code:
            ctor = re.search(r"public\s+[A-Za-z0-9_.$]+\." + re.escape(cls) + r"\([^)]*\);\s*Code:(.*?)(?=\n\s*\n)", code, re.S)
            if ctor:
                body = ctor.group(1)
                rarity = None
                durability = None
                stack_size = None
                lines = body.splitlines()
                for idx, line in enumerate(lines):
                    for rk, rv in INTERMEDIARY_RARITY.items():
                        if rk in line:
                            rarity = rv
                    if "method_7895" in line or "durability" in line:
                        if idx > 0:
                            n = parse_const_number(lines[idx - 1])
                            if n is not None:
                                durability = int(n)
                    if "method_7889" in line or "stacksTo" in line:
                        if idx > 0:
                            n = parse_const_number(lines[idx - 1])
                            if n is not None:
                                stack_size = int(n)
                bp["items"][cls] = {
                    "class": cls,
                    "rarity": rarity,
                    "durability": durability,
                    "max_stack_size": stack_size,
                }

        # --- C. ADItems: map registry item_id -> item class ---
        if cls.endswith("Items"):
            # Map field -> class short name
            field_cls: dict[str, str] = {}
            for m in re.finditer(r"public static final .*?<([A-Za-z0-9_.$]+),\s*net\.minecraft\.(?:class_1792|world\.item\.Item)>\s+([A-Z0-9_]+);", code):
                field_cls[m.group(2)] = m.group(1).rsplit(".", 1)[-1]
            static_m = re.search(r"static \{\};(.*)", code, re.S)
            if static_m:
                last_str = None
                for line in static_m.group(1).splitlines():
                    sm = re.search(r"//\s*String\s+([a-z0-9_]+)", line)
                    if sm:
                        last_str = sm.group(1)
                    pm = re.search(r"putstatic.*//\s*Field\s+([A-Z0-9_]+):", line)
                    if pm and last_str:
                        cname = field_cls.get(pm.group(1), "")
                        if cname and cname in bp["items"]:
                            bp["items"][last_str] = dict(bp["items"][cname], item_id=last_str)
                        else:
                            bp["items"].setdefault(last_str, {"item_id": last_str, "class": cname})
                        last_str = None

        # --- D. Weapon DEFAULT_STATS (ADWeaponItem$WeaponStats(damage, attackSpeed, durability, disableFancy)) ---
        if "ADWeaponItem$WeaponStats" in code and "DEFAULT_STATS" in code:
            static_m = re.search(r"static \{\};(.*)", code, re.S)
            if static_m:
                lines = static_m.group(1).splitlines()
                for idx, line in enumerate(lines):
                    if 'ADWeaponItem$WeaponStats."<init>"' in line:
                        # Scan backwards up to 8 lines for (damage, speed, durability, bool)
                        nums: list[float] = []
                        for j in range(max(0, idx - 8), idx):
                            n = parse_const_number(lines[j])
                            if n is not None:
                                nums.append(n)
                        if len(nums) >= 3:
                            # Usually [damage, attackSpeed, durability, disableFancy]
                            dmg, spd, dur = int(nums[0]), float(nums[1]), int(nums[2])
                            bp["weapons"][cls] = {
                                "class": cls,
                                "damage": dmg,
                                "base_attack_damage_modifier": max(1, dmg - 1),
                                "attack_speed": spd,
                                "durability": dur,
                                "creative_no_break": True,
                            }

        # --- E. ADEntityTypes: sized(w, h), fireImmune() ---
        if cls.endswith("EntityTypes"):
            lambdas: dict[str, dict[str, Any]] = {}
            for m in re.finditer(r"private static .*?(lambda\$static\$\d+)\([^)]*\);\s*Code:(.*?)(?=\n\s*\n)", code, re.S):
                lname, lbody = m.group(1), m.group(2)
                w = h = None
                fire_immune = ("method_19947" in lbody) or ("fireImmune" in lbody)
                llines = lbody.splitlines()
                for idx, line in enumerate(llines):
                    if "method_17687" in line or "sized:(FF)" in line:
                        vals = []
                        for j in range(max(0, idx - 4), idx):
                            n = parse_const_number(llines[j])
                            if n is not None:
                                vals.append(n)
                        if len(vals) >= 2:
                            w, h = vals[-2], vals[-1]
                if w is not None:
                    lambdas[lname] = {"width": w, "height": h, "fire_immune": fire_immune}

            # Map entities in declaration order to sized lambdas (descending lambda index matches static order!)
            static_m = re.search(r"static \{\};(.*)", code, re.S)
            if static_m:
                entity_ids: list[str] = []
                for line in static_m.group(1).splitlines():
                    sm = re.search(r"//\s*String\s+([a-z0-9_]+)", line)
                    if sm:
                        entity_ids.append(sm.group(1))
                # Sort sized lambdas ascending by index (lambda$static$0 = first entity in static{})
                sorted_lambdas = sorted(lambdas.items(), key=lambda kv: int(kv[0].rsplit("$", 1)[-1]))
                for eid, (_, info) in zip(entity_ids, sorted_lambdas):
                    bp["entities"].setdefault(eid, {}).update(info)

        # --- F. Entity DEFAULT_STATS (EntityStats: speed, [flyingSpeed], maxHealth, kbRes, armor, followRange, attackDmg, attackKb) ---
        if "ServerConfig$EntityStats" in code and "DEFAULT_STATS" in code:
            static_m = re.search(r"static \{\};(.*)", code, re.S)
            if static_m:
                lines = static_m.group(1).splitlines()
                for idx, line in enumerate(lines):
                    m = re.search(r'ServerConfig\$EntityStats\."<init>":\((D+)\)V', line)
                    if m:
                        arity = len(m.group(1))
                        nums = []
                        for j in range(max(0, idx - 14), idx):
                            n = parse_const_number(lines[j])
                            if n is not None:
                                nums.append(n)
                        if len(nums) >= arity:
                            vals = nums[-arity:]
                            eid = re.sub(r"Entity$", "", cls).lower()
                            if arity == 8:
                                stats = {
                                    "movement_speed": vals[0],
                                    "flying_speed": vals[1],
                                    "max_health": vals[2],
                                    "knockback_resistance": vals[3],
                                    "armor": vals[4],
                                    "follow_range": vals[5],
                                    "attack_damage": vals[6],
                                    "attack_knockback": vals[7],
                                }
                            else:
                                stats = {
                                    "movement_speed": vals[0],
                                    "max_health": vals[1],
                                    "knockback_resistance": vals[2],
                                    "armor": vals[3],
                                    "follow_range": vals[4],
                                    "attack_damage": vals[5],
                                    "attack_knockback": vals[6],
                                }
                            bp["entities"].setdefault(eid, {}).update({"stats": stats, "class": cls})

        # --- G. ADBlocks: strength(hardness, resistance), lightLevel, requiresCorrectToolForDrops ---
        if cls.endswith("Blocks"):
            block_lambdas: list[tuple[int, dict[str, Any]]] = []
            light_lambdas: dict[int, int] = {}
            for m in re.finditer(r"private static .*?lambda\$static\$(\d+)\([^)]*\);\s*Code:(.*?)(?=\n\s*\n)", code, re.S):
                lidx = int(m.group(1))
                lbody = m.group(2)
                if "class_2680" in m.group(0) and "int lambda$static$" in m.group(0):
                    for line in lbody.splitlines():
                        n = parse_const_number(line)
                        if n is not None:
                            light_lambdas[lidx] = int(n)
                            break
                    continue
                if "TotemBlock" in lbody or "class_6880" in m.group(0):
                    continue
                hard = res = None
                req_tool = ("method_29292" in lbody) or ("requiresCorrectToolForDrops" in lbody)
                llines = lbody.splitlines()
                for idx, line in enumerate(llines):
                    if "method_9629:(FF)" in line or "strength:(FF)" in line:
                        vals = [parse_const_number(llines[j]) for j in range(max(0, idx - 4), idx)]
                        vals = [v for v in vals if v is not None]
                        if len(vals) >= 2:
                            hard, res = vals[-2], vals[-1]
                    elif "method_9632:(F)" in line or "strength:(F)" in line:
                        n = parse_const_number(llines[idx - 1]) if idx > 0 else None
                        if n is not None:
                            hard = res = n
                if hard is not None:
                    binfo: dict[str, Any] = {
                        "hardness": hard,
                        "explosion_resistance": res,
                        "requires_tool": req_tool,
                    }
                    if (lidx - 1) in light_lambdas:
                        binfo["light"] = light_lambdas[lidx - 1]
                    block_lambdas.append((lidx, binfo))

            # Map non-egg, non-totem blocks in static{} order to sorted block_lambdas
            static_m = re.search(r"static \{\};(.*)", code, re.S)
            if static_m:
                amber_ids: list[str] = []
                for line in static_m.group(1).splitlines():
                    sm = re.search(r"//\s*String\s+([a-z0-9_]+)", line)
                    if sm:
                        bid = sm.group(1)
                        if not bid.endswith(("_egg", "_totem")):
                            amber_ids.append(bid)
                block_lambdas.sort(key=lambda kv: kv[0])
                if len(amber_ids) == len(block_lambdas):
                    for bid, (_, binfo) in zip(amber_ids, block_lambdas):
                        bp["blocks"][bid] = binfo


def _read_json_safe(path: Path) -> tuple[Any | None, str | None]:
    try:
        return json.loads(path.read_text("utf-8-sig")), None
    except Exception as exc:
        return None, str(exc)


def scan_mod(mod_id: str, java_override: str | None = None) -> dict[str, Any]:
    t0 = time.perf_counter()
    mods_by_id = {m["id"]: m for m in discover_mods()}
    if mod_id not in mods_by_id:
        raise ValueError(f"Unknown mod '{mod_id}'. Available: {', '.join(sorted(mods_by_id))}")

    mod = mods_by_id[mod_id]
    namespaces: list[str] = mod["namespaces"]
    hmod_dir = REPO_ROOT / mod["horizon_mod_dir"] if mod["horizon_mod_dir"] else None
    java_path_str = java_override if java_override else mod["java_path"]
    java_path = Path(java_path_str) if java_path_str else None
    if java_path and not java_path.is_absolute():
        java_path = REPO_ROOT / java_path

    javap_bin = find_javap()
    checks: list[CheckItem] = []

    blueprint: dict[str, Any] | None = None
    if java_path and java_path.exists():
        blueprint = extract_java_blueprint(java_path, namespaces, javap_bin)

    # Collect Rust files to scan for this mod
    rust_paths: list[Path] = []
    for rf in mod["rust_files"]:
        p = REPO_ROOT / rf
        if p.is_file():
            rust_paths.append(p)
    # Also scan crates/horizon-client/src for any string mentioning `<ns>:`
    src_root = REPO_ROOT / "crates/horizon-client/src"
    ns_regex = re.compile(r'"((' + "|".join(re.escape(n) for n in namespaces) + r'):[a-z0-9_./-]+)"')

    rust_refs_all: list[tuple[str, str, int, str]] = []  # (full_id, rel_file, lineno, line_text)
    if src_root.is_dir():
        for rp in src_root.rglob("*.rs"):
            try:
                text = rp.read_text("utf-8", errors="replace")
            except Exception:
                continue
            if not any(f"{n}:" in text for n in namespaces):
                continue
            rel = rp.relative_to(REPO_ROOT).as_posix()
            for lineno, line in enumerate(text.splitlines(), 1):
                for m in ns_regex.finditer(line):
                    rust_refs_all.append((m.group(1), rel, lineno, line.strip()))

    # ------------------------------------------------------------------
    # 1. JSON validity & Horizon mod asset/data inventory
    # ------------------------------------------------------------------
    valid_sounds: dict[str, Any] = {}
    valid_particles: dict[str, str] = {}
    valid_lang_keys: set[str] = set()
    horizon_blocks: dict[str, tuple[dict[str, Any], Path]] = {}
    horizon_items: dict[str, tuple[dict[str, Any], Path]] = {}
    horizon_entities: dict[str, tuple[dict[str, Any], Path]] = {}
    horizon_effects: dict[str, tuple[dict[str, Any], Path]] = {}
    horizon_data_files: set[str] = set()
    horizon_asset_files: set[str] = set()

    if hmod_dir and hmod_dir.is_dir():
        json_bad = 0
        json_total = 0
        for jf in hmod_dir.rglob("*.json"):
            json_total += 1
            _, err = _read_json_safe(jf)
            if err:
                json_bad += 1
                checks.append(CheckItem(
                    id=f"json:{jf.relative_to(hmod_dir).as_posix()}",
                    category="files",
                    status="fail",
                    title=f"JSON lỗi cú pháp: {jf.name}",
                    rust_val=err,
                    location=jf.relative_to(REPO_ROOT).as_posix(),
                ))
        if json_bad == 0:
            checks.append(CheckItem(
                id="files:json_valid",
                category="files",
                status="pass",
                title=f"Tất cả {json_total} file JSON hợp lệ",
                rust_val=f"{json_total}/{json_total} valid",
            ))

        for ns in namespaces:
            ad = hmod_dir / "assets" / ns
            dd = hmod_dir / "data" / ns
            if ad.is_dir():
                for p in ad.rglob("*"):
                    if p.is_file():
                        horizon_asset_files.add(f"{ns}/{p.relative_to(ad).as_posix()}")
                sj = ad / "sounds.json"
                if sj.is_file():
                    sdata, _ = _read_json_safe(sj)
                    if isinstance(sdata, dict):
                        for k, v in sdata.items():
                            valid_sounds[f"{ns}:{k}"] = v
                pdir = ad / "particles"
                if pdir.is_dir():
                    for pf in pdir.rglob("*.json"):
                        pdata, _ = _read_json_safe(pf)
                        if isinstance(pdata, dict):
                            ident = (
                                pdata.get("particle_effect", {})
                                .get("description", {})
                                .get("identifier")
                            )
                            if ident:
                                valid_particles[ident] = pf.relative_to(REPO_ROOT).as_posix()
                lang_en = ad / "lang" / "en_us.json"
                if lang_en.is_file():
                    ldata, _ = _read_json_safe(lang_en)
                    if isinstance(ldata, dict):
                        valid_lang_keys.update(ldata.keys())

            if dd.is_dir():
                for p in dd.rglob("*"):
                    if p.is_file():
                        horizon_data_files.add(f"{ns}/{p.relative_to(dd).as_posix()}")
                for kind, target in (
                    ("block", horizon_blocks),
                    ("item", horizon_items),
                    ("entity_type", horizon_entities),
                    ("mob_effect", horizon_effects),
                ):
                    kdir = dd / "horizon" / kind
                    if kdir.is_dir():
                        for f in sorted(kdir.glob("*.json")):
                            j, err = _read_json_safe(f)
                            if isinstance(j, dict):
                                target[f.stem] = (j, f)

    # Compare Java asset/data files vs Horizon
    if blueprint:
        missing_assets = [f for f in sorted(blueprint["asset_files"]) if f not in horizon_asset_files]
        missing_data = []
        for f in sorted(blueprint["data_files"]):
            if f in horizon_data_files:
                continue
            # Allow 1.21 -> 26.3 plural/singular renames
            alt = (
                f.replace("/recipes/", "/recipe/")
                .replace("/loot_tables/", "/loot_table/")
                .replace("/advancements/", "/advancement/")
                .replace("/structures/", "/structure/")
                .replace("/tags/blocks/", "/tags/block/")
                .replace("/tags/items/", "/tags/item/")
                .replace("/tags/entity_types/", "/tags/entity_type/")
            )
            if alt not in horizon_data_files:
                missing_data.append(f)

        checks.append(CheckItem(
            id="files:assets_coverage",
            category="files",
            status="pass" if not missing_assets else "fail",
            title="Độ phủ file assets/ (textures, models, sounds, particles)",
            java_val=f"{len(blueprint['asset_files'])} files",
            rust_val=f"{len(horizon_asset_files)} files (thiếu {len(missing_assets)})",
            detail=", ".join(missing_assets[:15]) + (" ..." if len(missing_assets) > 15 else ""),
        ))
        checks.append(CheckItem(
            id="files:data_coverage",
            category="files",
            status="pass" if not missing_data else "fail",
            title="Độ phủ file data/ (recipes, loot, tags, structures, advancements)",
            java_val=f"{len(blueprint['data_files'])} files",
            rust_val=f"{len(horizon_data_files)} files (thiếu {len(missing_data)})",
            detail=", ".join(missing_data[:15]) + (" ..." if len(missing_data) > 15 else ""),
        ))

    # ------------------------------------------------------------------
    # 2. Sound ID Audit (Rust + JSON refs vs sounds.json + .ogg existence)
    # ------------------------------------------------------------------
    sound_refs_used: set[str] = set()
    invalid_sound_count = 0

    # Check every sound entry in sounds.json points to an existing .ogg
    if hmod_dir:
        missing_oggs: list[str] = []
        for skey, sbody in valid_sounds.items():
            ns_s = skey.split(":", 1)[0]
            for entry in sbody.get("sounds", []) if isinstance(sbody, dict) else []:
                if isinstance(entry, dict) and entry.get("type") == "event":
                    continue  # References another SoundEvent (e.g. vanilla), not an .ogg file
                sname = entry if isinstance(entry, str) else entry.get("name", "")
                if not sname:
                    continue
                if ":" in sname:
                    ens, epath = sname.split(":", 1)
                else:
                    ens, epath = ns_s, sname
                if ens in namespaces:
                    ogg = hmod_dir / "assets" / ens / "sounds" / f"{epath}.ogg"
                    if not ogg.is_file():
                        missing_oggs.append(f"{skey} -> {epath}.ogg")
        checks.append(CheckItem(
            id="sounds:ogg_files",
            category="sounds",
            status="pass" if not missing_oggs else "fail",
            title="Kiểm tra file .ogg cho mọi key trong sounds.json",
            java_val=f"{len(valid_sounds)} sound events",
            rust_val=f"Thiếu {len(missing_oggs)} file .ogg",
            detail=", ".join(missing_oggs[:10]),
        ))

    # Detect sound IDs in Rust code
    sound_context_re = re.compile(r"emit_sound|play_sound|audio\.play|sound|Sound|archie_speech|broadcast_ec_ad_archie_speech|equip_sound", re.I)
    sound_id_shape_re = re.compile(r":(?:mob|item|block|entity|ambient|music|ui|record|weather)\.")

    seen_sound_errors: set[tuple[str, str, int]] = set()
    for full_id, rel_file, lineno, line_text in rust_refs_all:
        # Ignore comments
        stripped_code = line_text.split("//", 1)[0]
        if f'"{full_id}"' not in stripped_code:
            continue
        is_sound_like = bool(sound_id_shape_re.search(full_id)) or (
            "." in full_id.split(":", 1)[1] and bool(sound_context_re.search(line_text))
        )
        # Exclude translation keys (gui., item.ec_ad.desc., message., etc.)
        tail = full_id.split(":", 1)[1]
        if tail.startswith(("gui.", "message.", "advancement.", "subtitles.", "entity.", "block.", "item.")) and ".desc." in tail:
            is_sound_like = False
        if not is_sound_like:
            continue
        if full_id in valid_sounds:
            sound_refs_used.add(full_id)
        else:
            key = (full_id, rel_file, lineno)
            if key in seen_sound_errors:
                continue
            seen_sound_errors.add(key)
            invalid_sound_count += 1
            close = difflib.get_close_matches(full_id, list(valid_sounds.keys()), n=2, cutoff=0.55)
            sug = f"Đổi thành `{close[0]}`" if close else "Kiểm tra lại sounds.json hoặc dùng sound vanilla (vd `minecraft:entity.villager.hurt`)"
            checks.append(CheckItem(
                id=f"sound:invalid:{rel_file}:{lineno}:{full_id}",
                category="sounds",
                status="fail",
                title=f"Sound ID không tồn tại: {full_id}",
                java_val=close[0] if close else "(không có trong sounds.json)",
                rust_val=full_id,
                location=f"{rel_file}:{lineno}",
                detail=line_text[:140],
                suggestion=sug,
            ))

    # Also check sound references inside entity_type/*.json & item/*.json
    for ename, (edata, epath) in horizon_entities.items():
        for sk, sval in (edata.get("sounds") or {}).items():
            if isinstance(sval, str) and any(sval.startswith(f"{n}:") for n in namespaces):
                if sval in valid_sounds:
                    sound_refs_used.add(sval)
                else:
                    invalid_sound_count += 1
                    close = difflib.get_close_matches(sval, list(valid_sounds.keys()), n=1, cutoff=0.55)
                    checks.append(CheckItem(
                        id=f"sound:entity:{ename}:{sk}",
                        category="sounds",
                        status="fail",
                        title=f"Entity `{ename}` sound `{sk}` không tồn tại: {sval}",
                        java_val=close[0] if close else "(không có trong sounds.json)",
                        rust_val=sval,
                        location=epath.relative_to(REPO_ROOT).as_posix(),
                    ))

    if invalid_sound_count == 0 and valid_sounds:
        checks.append(CheckItem(
            id="sounds:all_valid",
            category="sounds",
            status="pass",
            title="100% Sound ID trong Rust & JSON đều hợp lệ",
            java_val=f"{len(valid_sounds)} keys trong sounds.json",
            rust_val=f"{len(sound_refs_used)} keys đang được gọi, 0 key lỗi",
        ))

    # ------------------------------------------------------------------
    # 3. Bedrock Particle Audit (Rust refs vs assets/<ns>/particles/**)
    # ------------------------------------------------------------------
    if valid_particles:
        particle_refs_used: set[str] = set()
        invalid_particles = 0
        particle_ctx_re = re.compile(r"bedrock|particle|emitter", re.I)
        for full_id, rel_file, lineno, line_text in rust_refs_all:
            code_part = line_text.split("//", 1)[0]
            if f'"{full_id}"' not in code_part:
                continue
            if full_id in valid_particles:
                particle_refs_used.add(full_id)
            elif particle_ctx_re.search(line_text) and full_id not in valid_sounds:
                # Only flag if explicitly inside spawn_*bedrock* / emitters.push
                if re.search(r"spawn_ec_ad_bedrock|spawn_bedrock|emitters\.push", line_text):
                    invalid_particles += 1
                    close = difflib.get_close_matches(full_id, list(valid_particles.keys()), n=1, cutoff=0.55)
                    checks.append(CheckItem(
                        id=f"particle:invalid:{rel_file}:{lineno}:{full_id}",
                        category="particles",
                        status="fail",
                        title=f"Bedrock Particle ID không tồn tại: {full_id}",
                        java_val=close[0] if close else "(không có trong particles/)",
                        rust_val=full_id,
                        location=f"{rel_file}:{lineno}",
                        detail=line_text[:140],
                    ))
        unused_particles = sorted(set(valid_particles) - particle_refs_used)
        checks.append(CheckItem(
            id="particles:coverage",
            category="particles",
            status="pass" if invalid_particles == 0 else "fail",
            title=f"Bedrock Particles ({len(particle_refs_used)}/{len(valid_particles)} đang dùng, {invalid_particles} lỗi)",
            java_val=f"{len(valid_particles)} .particle.json",
            rust_val=f"{len(particle_refs_used)} used, {invalid_particles} invalid",
            detail=("Chưa gọi: " + ", ".join(unused_particles[:12])) if unused_particles else "Tất cả đều hợp lệ và đang sử dụng",
        ))

    # ------------------------------------------------------------------
    # 4. Dead / Invalid block & item ID references in Rust
    # ------------------------------------------------------------------
    if horizon_blocks:
        valid_block_ids = {f"{ns}:{b}" for ns in namespaces for b in horizon_blocks}
        for full_id, rel_file, lineno, line_text in rust_refs_all:
            code_part = line_text.split("//", 1)[0]
            if f'"{full_id}"' not in code_part:
                continue
            if re.search(r'\bbname\b|block_name|default_state\(', line_text) and full_id not in valid_block_ids:
                # Filter out vanilla/non-block keys
                if "." not in full_id.split(":", 1)[1] and "/" not in full_id:
                    close = difflib.get_close_matches(full_id, list(valid_block_ids), n=1, cutoff=0.55)
                    checks.append(CheckItem(
                        id=f"code:dead_block:{rel_file}:{lineno}:{full_id}",
                        category="code",
                        status="warn",
                        title=f"Tên block không tồn tại trong Rust: {full_id}",
                        java_val=close[0] if close else "(không có block này)",
                        rust_val=full_id,
                        location=f"{rel_file}:{lineno}",
                        detail=line_text[:140],
                    ))

    # ------------------------------------------------------------------
    # 5. Deep Java Bytecode vs Rust/JSON Comparisons
    # ------------------------------------------------------------------
    if blueprint:
        # 5a. Mob Effects (category + RGB color)
        for eff_id, j_eff in sorted(blueprint["mob_effects"].items()):
            if eff_id not in horizon_effects:
                checks.append(CheckItem(
                    id=f"effect:missing:{eff_id}",
                    category="effects",
                    status="fail",
                    title=f"Thiếu mob_effect/{eff_id}.json",
                    java_val=f"category={j_eff['category']}, color={j_eff['color']}",
                    rust_val="(thiếu)",
                ))
                continue
            r_eff, r_path = horizon_effects[eff_id]
            rel_loc = r_path.relative_to(REPO_ROOT).as_posix()
            j_cat = j_eff.get("category")
            r_cat = r_eff.get("category")
            j_col = j_eff.get("color")
            r_col = r_eff.get("color")
            # Java sometimes passes 0xFF000000 (-16777216) for black; treat (j_col & 0xFFFFFF) == (r_col & 0xFFFFFF) as match!
            col_ok = (j_col is None) or (r_col == j_col) or (
                isinstance(j_col, int) and isinstance(r_col, int) and (j_col & 0xFFFFFF) == (r_col & 0xFFFFFF)
            )
            cat_ok = (j_cat in (None, "unknown")) or (r_cat == j_cat)
            if col_ok and cat_ok:
                checks.append(CheckItem(
                    id=f"effect:{eff_id}",
                    category="effects",
                    status="pass",
                    title=f"MobEffect `{eff_id}` khớp Java",
                    java_val=f"{j_cat}, color={j_col}",
                    rust_val=f"{r_cat}, color={r_col}",
                    location=rel_loc,
                ))
            else:
                expected_rgb = (j_col & 0xFFFFFF) if isinstance(j_col, int) else j_col
                checks.append(CheckItem(
                    id=f"effect:{eff_id}",
                    category="effects",
                    status="fail",
                    title=f"MobEffect `{eff_id}` lệch màu / loại",
                    java_val=f"category={j_cat}, color={j_col} (RGB={expected_rgb})",
                    rust_val=f"category={r_cat}, color={r_col}",
                    location=rel_loc,
                    suggestion=f"Đổi `color` trong {r_path.name} thành {expected_rgb}",
                ))

        # 5b. Blocks (hardness, explosion_resistance, light, requires_tool)
        for bid, j_blk in sorted(blueprint["blocks"].items()):
            if bid not in horizon_blocks:
                checks.append(CheckItem(
                    id=f"block:missing:{bid}",
                    category="blocks",
                    status="fail",
                    title=f"Thiếu block/{bid}.json",
                    java_val=str(j_blk),
                    rust_val="(thiếu)",
                ))
                continue
            r_blk, r_path = horizon_blocks[bid]
            rel_loc = r_path.relative_to(REPO_ROOT).as_posix()
            tpl = r_blk.get("template", "")
            base = dict(VANILLA_BLOCK_DEFAULTS.get(tpl, {}))
            props = r_blk.get("properties") or {}
            eff = {**base, **props}
            diffs = []
            for field_name in ("hardness", "explosion_resistance", "light"):
                if field_name in j_blk and field_name in eff:
                    if abs(float(eff[field_name]) - float(j_blk[field_name])) > 1e-4:
                        diffs.append(f"{field_name}: Java={j_blk[field_name]} vs Rust={eff[field_name]}")
            if "requires_tool" in j_blk and "requires_tool" in eff and bool(eff["requires_tool"]) != bool(j_blk["requires_tool"]):
                diffs.append(f"requires_tool: Java={j_blk['requires_tool']} vs Rust={eff['requires_tool']}")
            if diffs:
                checks.append(CheckItem(
                    id=f"block:props:{bid}",
                    category="blocks",
                    status="fail",
                    title=f"Block `{bid}` lệch thuộc tính",
                    java_val=", ".join(f"{k}={v}" for k, v in j_blk.items()),
                    rust_val=f"template={tpl}, eff={eff}",
                    location=rel_loc,
                    detail="; ".join(diffs),
                    suggestion=f"Thêm/sửa `properties` trong {r_path.name} theo giá trị Java",
                ))
            else:
                checks.append(CheckItem(
                    id=f"block:props:{bid}",
                    category="blocks",
                    status="pass",
                    title=f"Block `{bid}` khớp Java",
                    java_val=f"hard={j_blk.get('hardness')}, res={j_blk.get('explosion_resistance')}, light={j_blk.get('light', 0)}",
                    rust_val=f"hard={eff.get('hardness')}, res={eff.get('explosion_resistance')}, light={eff.get('light', 0)}",
                    location=rel_loc,
                ))

        # 5c. Items: rarity & durability checks (with known item_id aliases like guidebook -> dinosaur_guidebook)
        item_aliases = {"guidebook": "dinosaur_guidebook"}
        for iid, j_item in sorted(blueprint["items"].items()):
            r_id = iid if iid in horizon_items else item_aliases.get(iid)
            if not r_id or r_id not in horizon_items:
                continue
            r_item, r_path = horizon_items[r_id]
            rel_loc = r_path.relative_to(REPO_ROOT).as_posix()
            tpl = r_item.get("template", "")
            tpl_def = VANILLA_ITEM_DEFAULTS.get(tpl, {"rarity": "common", "max_stack_size": 64})
            r_rarity = r_item.get("rarity") or (r_item.get("components") or {}).get("minecraft:rarity") or tpl_def.get("rarity", "common")
            j_rarity = j_item.get("rarity")
            if j_rarity and r_rarity != j_rarity:
                checks.append(CheckItem(
                    id=f"item:rarity:{r_id}",
                    category="items",
                    status="fail",
                    title=f"Item `{r_id}` sai rarity",
                    java_val=j_rarity,
                    rust_val=r_rarity,
                    location=rel_loc,
                    suggestion=f'Đặt `"rarity": "{j_rarity}"` (hoặc bỏ nếu là common) trong {r_path.name}',
                ))
            elif j_rarity:
                checks.append(CheckItem(
                    id=f"item:rarity:{r_id}",
                    category="items",
                    status="pass",
                    title=f"Item `{r_id}` rarity khớp ({j_rarity})",
                    java_val=j_rarity,
                    rust_val=r_rarity,
                    location=rel_loc,
                ))
            j_dur = j_item.get("durability")
            r_dur = (r_item.get("components") or {}).get("minecraft:max_damage")
            if j_dur and r_dur != j_dur:
                checks.append(CheckItem(
                    id=f"item:durability:{r_id}",
                    category="items",
                    status="fail",
                    title=f"Item `{r_id}` sai độ bền (max_damage)",
                    java_val=str(j_dur),
                    rust_val=str(r_dur),
                    location=rel_loc,
                ))

        # 5d. Weapons: base_attack_damage (damage - 1), attack_speed, max_damage, creative guard
        weapon_class_to_item = {
            "LushsaurMaceItem": "lush_mace",
            "ChorusScytheItem": "chorus_scythe",
        }
        for wcls, j_w in sorted(blueprint["weapons"].items()):
            iid = weapon_class_to_item.get(wcls)
            if not iid or iid not in horizon_items:
                continue
            r_item, r_path = horizon_items[iid]
            rel_loc = r_path.relative_to(REPO_ROOT).as_posix()
            mods_attr = (r_item.get("components") or {}).get("minecraft:attribute_modifiers") or []
            r_dmg = next((m.get("amount") for m in mods_attr if m.get("type") == "minecraft:attack_damage"), None)
            r_spd = next((m.get("amount") for m in mods_attr if m.get("type") == "minecraft:attack_speed"), None)
            r_dur = (r_item.get("components") or {}).get("minecraft:max_damage")
            diffs = []
            if r_dmg is not None and abs(float(r_dmg) - float(j_w["base_attack_damage_modifier"])) > 1e-4:
                diffs.append(f"attack_damage modifier: Java={j_w['base_attack_damage_modifier']} (total {j_w['damage']}) vs Rust={r_dmg} (total {float(r_dmg)+1:g})")
            if r_spd is not None and abs(float(r_spd) - float(j_w["attack_speed"])) > 1e-4:
                diffs.append(f"attack_speed: Java={j_w['attack_speed']} vs Rust={r_spd}")
            if r_dur is not None and int(r_dur) != int(j_w["durability"]):
                diffs.append(f"max_damage: Java={j_w['durability']} vs Rust={r_dur}")
            checks.append(CheckItem(
                id=f"weapon:{iid}",
                category="items",
                status="fail" if diffs else "pass",
                title=f"Vũ khí `{iid}` " + ("lệch chỉ số" if diffs else "khớp Java"),
                java_val=f"mod_dmg={j_w['base_attack_damage_modifier']}, spd={j_w['attack_speed']}, dur={j_w['durability']}",
                rust_val=f"mod_dmg={r_dmg}, spd={r_spd}, dur={r_dur}",
                location=rel_loc,
                detail="; ".join(diffs),
            ))

        # Check Creative block-breaking guard in hand.rs for ADWeaponItem weapons
        if blueprint["weapons"]:
            hand_rs = REPO_ROOT / "crates/horizon-client/src/game/items/hand.rs"
            if hand_rs.is_file():
                htext = hand_rs.read_text("utf-8", errors="replace")
                m_dest = re.search(r"fn destroy_block\([^)]*\)[^{]*\{(.*?)(?=\n    fn )", htext, re.S)
                if m_dest:
                    dbody = m_dest.group(1)
                    has_guard = all(
                        tok in dbody for tok in ("ec_ad:chorus_scythe", "ec_ad:lush_mace", "ec_ad:theri_claw_")
                    ) if mod_id == "archies_dinosaurs" else True
                    if mod_id == "archies_dinosaurs":
                        checks.append(CheckItem(
                            id="code:creative_weapon_break_guard",
                            category="code",
                            status="pass" if has_guard else "fail",
                            title="Chặn vũ khí `ec_ad` phá block trong Creative (ADWeaponItem.canAttackBlock)",
                            java_val="!player.isCreative() cho chorus_scythe, lush_mace, theri_claw_*",
                            rust_val="Đã chặn" if has_guard else "Chỉ chặn *_sword, trident, mace",
                            location="crates/horizon-client/src/game/items/hand.rs:1158",
                            suggestion="Thêm ec_ad:chorus_scythe, ec_ad:lush_mace và ec_ad:theri_claw_* vào điều kiện chặn trong destroy_block()",
                        ))

        # 5e. Entities: fire_immune (species.rs), attributes (entity_type/*.json & apply_to_mob), hitbox
        species_rs = REPO_ROOT / "crates/horizon-client/src/mobs/species.rs"
        species_text = species_rs.read_text("utf-8", errors="replace") if species_rs.is_file() else ""
        fire_immune_block = ""
        m_fi = re.search(r"fire_immune:\s*fire_immune(.*?)burns_in_day:", species_text, re.S)
        if m_fi:
            fire_immune_block = m_fi.group(1)

        cfg_file = REPO_ROOT / mod["config_file"] if mod.get("config_file") else None
        cfg_text = cfg_file.read_text("utf-8", errors="replace") if (cfg_file and cfg_file.is_file()) else ""
        if cfg_text and "fn apply_to_mob" in cfg_text:
            m_apply = re.search(r"fn apply_to_mob\(.*?\n    \}", cfg_text, re.S)
            if m_apply:
                apply_body = m_apply.group(0)
                has_armor_apply = "Attr::Armor" in apply_body and "stats.armor" in apply_body
                checks.append(CheckItem(
                    id="entity:apply_to_mob_armor",
                    category="entities",
                    status="pass" if has_armor_apply else "fail",
                    title="apply_to_mob() gán chỉ số `armor` cho mob khi spawn",
                    java_val="EntityStats.build() gán GENERIC_ARMOR (Obsidiceratops=16, Lushsaur=8, Sculksaur=8, Archie=4, Coralosaur=2)",
                    rust_val="Đã gán qua finalize::set_base(mob, Attr::Armor, stats.armor)" if has_armor_apply else "Bỏ quên gán Attr::Armor!",
                    location=mod["config_file"],
                    suggestion="Thêm `horizon_client::mobs::finalize::set_base(mob, horizon_client::mobs::finalize::Attr::Armor, stats.armor.max(0.0));` vào `apply_to_mob()`",
                ))

        for eid, j_ent in sorted(blueprint["entities"].items()):
            # Check fire_immune in species.rs
            if j_ent.get("fire_immune"):
                pascal = "".join(w.capitalize() for w in eid.split("_"))
                has_fi = f"S::{pascal}" in fire_immune_block
                checks.append(CheckItem(
                    id=f"entity:fire_immune:{eid}",
                    category="entities",
                    status="pass" if has_fi else "fail",
                    title=f"Entity `{eid}` miễn nhiễm lửa/lava (fireImmune)",
                    java_val="fireImmune() = true",
                    rust_val=f"S::{pascal} có trong fire_immune" if has_fi else f"Thiếu S::{pascal} trong fire_immune!",
                    location="crates/horizon-client/src/mobs/species.rs:1872",
                    suggestion=f"Thêm `| S::{pascal}` vào `fire_immune` trong species.rs",
                ))

            # Check entity_type/*.json attributes vs Java DEFAULT_STATS
            j_stats = j_ent.get("stats")
            if j_stats and eid in horizon_entities:
                r_ent, r_path = horizon_entities[eid]
                rel_loc = r_path.relative_to(REPO_ROOT).as_posix()
                rattr = r_ent.get("attributes") or {}
                diffs = []
                attr_pairs = [
                    ("minecraft:max_health", "max_health"),
                    ("minecraft:movement_speed", "movement_speed"),
                    ("minecraft:attack_damage", "attack_damage"),
                    ("minecraft:follow_range", "follow_range"),
                    ("minecraft:knockback_resistance", "knockback_resistance"),
                    ("minecraft:armor", "armor"),
                    ("minecraft:attack_knockback", "attack_knockback"),
                ]
                for mc_k, j_k in attr_pairs:
                    jv = float(j_stats.get(j_k, 0.0))
                    rv = rattr.get(mc_k)
                    if rv is None:
                        if jv > 0.0:
                            diffs.append(f"thiếu {mc_k}={jv:g}")
                    elif abs(float(rv) - jv) > 1e-4:
                        diffs.append(f"{mc_k}: Java={jv:g} vs Rust={rv}")
                checks.append(CheckItem(
                    id=f"entity:json_attrs:{eid}",
                    category="entities",
                    status="warn" if diffs else "pass",
                    title=f"entity_type/{eid}.json attributes " + ("lệch với DEFAULT_STATS" if diffs else "khớp Java 100%"),
                    java_val=f"HP={j_stats['max_health']:g}, spd={j_stats['movement_speed']:g}, armor={j_stats['armor']:g}, dmg={j_stats['attack_damage']:g}, kb_res={j_stats['knockback_resistance']:g}, follow={j_stats['follow_range']:g}",
                    rust_val=json.dumps(rattr, ensure_ascii=False),
                    location=rel_loc,
                    detail="; ".join(diffs),
                ))

        # 5f. Mixins census & Rust mention coverage
        all_rust_text = ""
        for rp in rust_paths:
            all_rust_text += "\n" + rp.read_text("utf-8", errors="replace")
        for mx in blueprint["mixins"]:
            mname = mx["name"]
            short = mname.rsplit(".", 1)[-1]
            mentioned = (short in all_rust_text)
            checks.append(CheckItem(
                id=f"mixin:{short}",
                category="mixins",
                status="pass" if mentioned else "info",
                title=f"Mixin `{short}` ({mx['side']})",
                java_val=f"{mx['package']}.{mname}",
                rust_val="Đã có chú thích/code trong Rust" if mentioned else "Chưa thấy tên Mixin trong comment Rust (cần đối chiếu thủ công nếu có logic riêng)",
            ))

    # ------------------------------------------------------------------
    # Summary stats
    # ------------------------------------------------------------------
    elapsed = round(time.perf_counter() - t0, 2)
    counts = {"pass": 0, "fail": 0, "warn": 0, "info": 0}
    for c in checks:
        counts[c.status] = counts.get(c.status, 0) + 1
    scored = counts["pass"] + counts["fail"]
    score_pct = round(100.0 * counts["pass"] / scored, 1) if scored else 100.0

    return {
        "mod": mod,
        "elapsed_sec": elapsed,
        "javap_found": bool(javap_bin),
        "java_found": blueprint is not None,
        "counts": counts,
        "score_pct": score_pct,
        "class_count": blueprint["class_count"] if blueprint else 0,
        "class_groups": blueprint["class_groups"] if blueprint else {},
        "mixin_count": len(blueprint["mixins"]) if blueprint else 0,
        "checks": [asdict(c) for c in checks],
    }


def scaffold_mod(java_source: Path, mod_id: str, out_dir: Path) -> dict[str, Any]:
    """Generate starter 26.3 Horizon content-mod JSON files from any Java mod .jar or extracted dir."""
    javap_bin = find_javap()
    bp = extract_java_blueprint(java_source, [], javap_bin)
    ns = bp["namespaces"][0] if bp["namespaces"] else mod_id
    out_dir.mkdir(parents=True, exist_ok=True)
    created: list[str] = []

    # 1. horizon-mod.toml
    manifest = out_dir / "horizon-mod.toml"
    if not manifest.exists():
        manifest.write_text(
            f'id = "{mod_id}"\nname = "{mod_id.replace("_", " ").title()}"\nversion = "1.0.0"\napi = "0.2"\nside = "both"\ncapabilities = ["registries"]\n',
            encoding="utf-8",
        )
        created.append(manifest.relative_to(out_dir).as_posix())

    # 2. Mob effects
    for eid, info in bp["mob_effects"].items():
        p = out_dir / "data" / ns / "horizon" / "mob_effect" / f"{eid}.json"
        p.parent.mkdir(parents=True, exist_ok=True)
        col = info["color"]
        if isinstance(col, int):
            col = col & 0xFFFFFF
        p.write_text(json.dumps({"category": info["category"], "color": col or 0}, indent=2) + "\n", encoding="utf-8")
        created.append(p.relative_to(out_dir).as_posix())

    # 3. Blocks
    for bid, info in bp["blocks"].items():
        p = out_dir / "data" / ns / "horizon" / "block" / f"{bid}.json"
        p.parent.mkdir(parents=True, exist_ok=True)
        doc = {
            "template": "minecraft:stone",
            "properties": {k: v for k, v in info.items() if v is not None},
        }
        p.write_text(json.dumps(doc, indent=2) + "\n", encoding="utf-8")
        created.append(p.relative_to(out_dir).as_posix())

    # 4. Entities
    for eid, info in bp["entities"].items():
        p = out_dir / "data" / ns / "horizon" / "entity_type" / f"{eid}.json"
        p.parent.mkdir(parents=True, exist_ok=True)
        attrs = {}
        if "stats" in info:
            st = info["stats"]
            for mc_k, j_k in (
                ("minecraft:max_health", "max_health"),
                ("minecraft:movement_speed", "movement_speed"),
                ("minecraft:attack_damage", "attack_damage"),
                ("minecraft:follow_range", "follow_range"),
                ("minecraft:knockback_resistance", "knockback_resistance"),
                ("minecraft:armor", "armor"),
                ("minecraft:attack_knockback", "attack_knockback"),
            ):
                if st.get(j_k, 0.0) > 0:
                    attrs[mc_k] = st[j_k]
        doc = {"template": "minecraft:wolf", "attributes": attrs}
        p.write_text(json.dumps(doc, indent=2) + "\n", encoding="utf-8")
        created.append(p.relative_to(out_dir).as_posix())

    # 5. Blueprint JSON for reference
    bp_path = out_dir / "port_blueprint.json"
    bp_path.write_text(json.dumps(bp, indent=2, ensure_ascii=False) + "\n", encoding="utf-8")
    created.append(bp_path.name)

    return {"namespace": ns, "created_count": len(created), "created": created[:50]}


def build_ai_prompt(report: dict[str, Any]) -> str:
    fails = [c for c in report["checks"] if c["status"] == "fail"]
    warns = [c for c in report["checks"] if c["status"] == "warn"]
    lines = [
        f"Mod `{report['mod']['id']}` — Kết quả quét Mod Port Studio ({report['score_pct']}% pass, {len(fails)} lỗi Đỏ, {len(warns)} cảnh báo Vàng):",
        "",
    ]
    if fails:
        lines.append("### Lỗi Đỏ (bắt buộc sửa):")
        for i, c in enumerate(fails, 1):
            loc = f" [{c['location']}]" if c.get("location") else ""
            lines.append(f"{i}. **{c['title']}**{loc}")
            if c.get("java_val") or c.get("rust_val"):
                lines.append(f"   - Java: `{c.get('java_val')}` | Rust: `{c.get('rust_val')}`")
            if c.get("detail"):
                lines.append(f"   - Chi tiết: {c['detail']}")
            if c.get("suggestion"):
                lines.append(f"   - Gợi ý: {c['suggestion']}")
    if warns:
        lines.append("")
        lines.append("### Cảnh báo Vàng (nên đồng bộ):")
        for i, c in enumerate(warns, 1):
            loc = f" [{c['location']}]" if c.get("location") else ""
            lines.append(f"{i}. **{c['title']}**{loc} — {c.get('detail') or c.get('rust_val')}")
    lines.append("")
    lines.append("Hãy sửa hết các mục trên và chạy lại `tools/mod_port_studio.py scan` để xác nhận 0 lỗi Đỏ.")
    return "\n".join(lines)


# ==============================================================================
# Local Web Dashboard (Single-file self-contained dark UI, zero external CDN)
# ==============================================================================

DASHBOARD_HTML = r"""<!doctype html>
<html lang="vi">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width,initial-scale=1">
<title>Horizon Mod Port Studio</title>
<style>
  :root {
    --bg: #0b1020; --panel: #131b31; --panel2: #1a2442; --border: #26345d;
    --text: #e6edf8; --muted: #93a4c7; --accent: #58a6ff;
    --pass: #22c55e; --pass-bg: rgba(34,197,94,.14);
    --fail: #ef4444; --fail-bg: rgba(239,68,68,.15);
    --warn: #f59e0b; --warn-bg: rgba(245,158,11,.15);
    --info: #64748b; --info-bg: rgba(100,116,139,.18);
  }
  * { box-sizing: border-box; }
  body { margin: 0; font-family: system-ui, -apple-system, Segoe UI, Roboto, sans-serif; background: var(--bg); color: var(--text); }
  header { position: sticky; top: 0; z-index: 10; background: rgba(11,16,32,.92); backdrop-filter: blur(10px); border-bottom: 1px solid var(--border); padding: 14px 22px; display: flex; flex-wrap: wrap; gap: 12px; align-items: center; justify-content: space-between; }
  .brand { display: flex; align-items: center; gap: 10px; font-weight: 700; font-size: 18px; }
  .brand span.tag { font-size: 11px; background: var(--panel2); border: 1px solid var(--border); color: var(--accent); padding: 2px 8px; border-radius: 999px; font-weight: 600; }
  .controls { display: flex; flex-wrap: wrap; gap: 8px; align-items: center; }
  select, input[type=text] { background: var(--panel); color: var(--text); border: 1px solid var(--border); border-radius: 8px; padding: 8px 12px; font-size: 13px; outline: none; }
  select:focus, input:focus { border-color: var(--accent); }
  button { border: 1px solid var(--border); background: var(--panel2); color: var(--text); padding: 8px 14px; border-radius: 8px; font-size: 13px; font-weight: 600; cursor: pointer; transition: .15s; }
  button:hover { border-color: var(--accent); transform: translateY(-1px); }
  button.primary { background: #2563eb; border-color: #3b82f6; color: #fff; }
  button.primary:hover { background: #1d4ed8; }
  button.good { background: #15803d; border-color: #22c55e; color: #fff; }
  button:disabled { opacity: .5; cursor: wait; transform: none; }
  main { max-width: 1400px; margin: 0 auto; padding: 20px 22px 60px; }
  .kpis { display: grid; grid-template-columns: repeat(auto-fit, minmax(175px, 1fr)); gap: 12px; margin-bottom: 18px; }
  .kpi { background: var(--panel); border: 1px solid var(--border); border-radius: 12px; padding: 14px 16px; }
  .kpi .label { font-size: 12px; color: var(--muted); margin-bottom: 6px; }
  .kpi .val { font-size: 26px; font-weight: 800; }
  .kpi .sub { font-size: 11px; color: var(--muted); margin-top: 4px; }
  .bar-wrap { background: var(--panel); border: 1px solid var(--border); border-radius: 12px; padding: 14px 16px; margin-bottom: 18px; }
  .bar-head { display: flex; justify-content: space-between; font-size: 13px; margin-bottom: 8px; }
  .bar { height: 12px; background: #1e293b; border-radius: 999px; overflow: hidden; display: flex; }
  .bar-pass { background: var(--pass); height: 100%; transition: width .3s; }
  .bar-fail { background: var(--fail); height: 100%; transition: width .3s; }
  .bar-warn { background: var(--warn); height: 100%; transition: width .3s; }
  .tabs { display: flex; flex-wrap: wrap; gap: 6px; margin-bottom: 14px; }
  .tab { padding: 7px 13px; border-radius: 8px; background: var(--panel); border: 1px solid var(--border); font-size: 13px; cursor: pointer; color: var(--muted); display: flex; align-items: center; gap: 6px; }
  .tab.active { background: var(--panel2); border-color: var(--accent); color: var(--text); font-weight: 700; }
  .badge { font-size: 11px; padding: 1px 7px; border-radius: 999px; font-weight: 700; }
  .b-fail { background: var(--fail-bg); color: var(--fail); }
  .b-warn { background: var(--warn-bg); color: var(--warn); }
  .b-pass { background: var(--pass-bg); color: var(--pass); }
  .b-info { background: var(--info-bg); color: var(--muted); }
  .toolbar { display: flex; flex-wrap: wrap; gap: 10px; align-items: center; justify-content: space-between; margin-bottom: 12px; }
  .toolbar input { min-width: 260px; flex: 1; max-width: 420px; }
  .table-wrap { background: var(--panel); border: 1px solid var(--border); border-radius: 12px; overflow: hidden; }
  table { width: 100%; border-collapse: collapse; font-size: 13px; }
  th { text-align: left; padding: 11px 14px; background: var(--panel2); color: var(--muted); font-weight: 600; border-bottom: 1px solid var(--border); }
  td { padding: 11px 14px; border-bottom: 1px solid rgba(38,52,93,.55); vertical-align: top; }
  tr:last-child td { border-bottom: none; }
  tr.row-fail { background: rgba(239,68,68,.06); }
  tr.row-warn { background: rgba(245,158,11,.05); }
  .pill { display: inline-block; padding: 2px 9px; border-radius: 999px; font-size: 11px; font-weight: 800; text-transform: uppercase; letter-spacing: .4px; }
  .p-pass { background: var(--pass-bg); color: var(--pass); }
  .p-fail { background: var(--fail-bg); color: var(--fail); }
  .p-warn { background: var(--warn-bg); color: var(--warn); }
  .p-info { background: var(--info-bg); color: var(--muted); }
  code { font-family: ui-monospace, Consolas, monospace; font-size: 12px; background: rgba(15,23,42,.8); padding: 2px 6px; border-radius: 5px; color: #cbd5e1; word-break: break-word; }
  .loc { color: var(--accent); font-size: 12px; margin-top: 4px; display: block; }
  .sug { color: #86efac; font-size: 12px; margin-top: 4px; display: block; }
  .det { color: var(--muted); font-size: 12px; margin-top: 4px; display: block; }
  .empty { padding: 36px; text-align: center; color: var(--muted); }
  .toast { position: fixed; bottom: 20px; right: 20px; background: #1e293b; border: 1px solid var(--accent); color: #fff; padding: 10px 16px; border-radius: 10px; font-size: 13px; display: none; z-index: 100; }
  dialog { background: var(--panel); color: var(--text); border: 1px solid var(--border); border-radius: 14px; padding: 20px; max-width: 560px; width: 92%; }
  dialog::backdrop { background: rgba(0,0,0,.65); }
  .form-row { margin-bottom: 12px; }
  .form-row label { display: block; font-size: 12px; color: var(--muted); margin-bottom: 4px; }
  .form-row input { width: 100%; }
</style>
</head>
<body>
<header>
  <div class="brand">
    <span>🦖 Horizon Mod Port Studio</span>
    <span class="tag">LOCAL PARITY RADAR</span>
  </div>
  <div class="controls">
    <select id="modSelect"></select>
    <input id="javaOverride" type="text" placeholder="Đường dẫn .jar / folder Java (để trống = mặc định)" style="width:270px">
    <button id="btnScan" class="primary" onclick="runScan()">🔄 Quét lại (Re-scan)</button>
    <button id="btnCopy" onclick="copyPrompt()">📋 Copy lỗi gửi AI</button>
    <button onclick="document.getElementById('scaffoldDlg').showModal()">⚡ Tạo khung Mod mới</button>
  </div>
</header>

<main>
  <div class="kpis">
    <div class="kpi"><div class="label">Độ khớp tổng (Pass / Scored)</div><div class="val" id="kpiScore" style="color:var(--pass)">—</div><div class="sub" id="kpiTime">Chưa quét</div></div>
    <div class="kpi"><div class="label">Lỗi Đỏ (Cần sửa)</div><div class="val" id="kpiFail" style="color:var(--fail)">—</div><div class="sub">Sai ID / sai số / thiếu cơ chế</div></div>
    <div class="kpi"><div class="label">Cảnh báo Vàng</div><div class="val" id="kpiWarn" style="color:var(--warn)">—</div><div class="sub">Đồng bộ phụ / dead ref</div></div>
    <div class="kpi"><div class="label">Đạt Xanh</div><div class="val" id="kpiPass" style="color:var(--pass)">—</div><div class="sub">Đã xác minh khớp Java</div></div>
    <div class="kpi"><div class="label">Quy mô Java (.class / Mixin)</div><div class="val" id="kpiJava">—</div><div class="sub" id="kpiGroups"></div></div>
  </div>

  <div class="bar-wrap">
    <div class="bar-head">
      <strong id="barTitle">Chọn mod và bấm Quét lại</strong>
      <span id="barPct" style="color:var(--muted)"></span>
    </div>
    <div class="bar">
      <div class="bar-pass" id="barPass" style="width:0%"></div>
      <div class="bar-warn" id="barWarn" style="width:0%"></div>
      <div class="bar-fail" id="barFail" style="width:0%"></div>
    </div>
  </div>

  <div class="tabs" id="tabs"></div>

  <div class="toolbar">
    <input id="searchBox" type="text" placeholder="Tìm tên item, sound, mob, file..." oninput="renderTable()">
    <label style="font-size:13px;color:var(--muted);display:flex;align-items:center;gap:6px;cursor:pointer">
      <input type="checkbox" id="onlyIssues" onchange="renderTable()"> Chỉ hiện Đỏ &amp; Vàng
    </label>
  </div>

  <div class="table-wrap">
    <table>
      <thead>
        <tr>
          <th style="width:88px">Trạng thái</th>
          <th style="width:92px">Nhóm</th>
          <th style="width:30%">Mục kiểm tra</th>
          <th style="width:26%">Bản Java (Chuẩn)</th>
          <th style="width:26%">Bản Rust / JSON hiện tại</th>
        </tr>
      </thead>
      <tbody id="tbody">
        <tr><td colspan="5" class="empty">Đang tải danh sách mod...</td></tr>
      </tbody>
    </table>
  </div>
</main>

<dialog id="scaffoldDlg">
  <h3 style="margin-top:0">⚡ Tạo khung Mod 26.3 từ file .jar Java</h3>
  <p style="font-size:13px;color:var(--muted)">Quét bytecode `.jar` và tự tạo `horizon-mod.toml`, `block/*.json`, `entity_type/*.json`, `mob_effect/*.json` cùng `port_blueprint.json`.</p>
  <div class="form-row"><label>Đường dẫn file .jar hoặc thư mục giải nén Java:</label><input id="scJava" type="text" placeholder="C:\path\to\mod.jar"></div>
  <div class="form-row"><label>Mod ID (vd: ice_and_fire):</label><input id="scId" type="text" placeholder="my_new_mod"></div>
  <div class="form-row"><label>Thư mục xuất (mặc định: horizon-mods/&lt;mod_id&gt;):</label><input id="scOut" type="text" placeholder="horizon-mods/my_new_mod"></div>
  <div id="scResult" style="font-size:12px;color:#86efac;margin-bottom:12px;white-space:pre-wrap"></div>
  <div style="display:flex;gap:8px;justify-content:flex-end">
    <button onclick="document.getElementById('scaffoldDlg').close()">Đóng</button>
    <button class="good" onclick="runScaffold()">Tạo khung ngay</button>
  </div>
</dialog>

<div id="toast" class="toast"></div>

<script>
let REPORT = null;
let ACTIVE_TAB = 'issues';

const TAB_DEFS = [
  ['issues', '🚨 Lỗi cần sửa'],
  ['all', '📋 Tất cả'],
  ['sounds', '🔊 Sounds'],
  ['particles', '✨ Particles'],
  ['blocks', '🧱 Blocks'],
  ['items', '⚔️ Items & Weapons'],
  ['entities', '🦕 Entities'],
  ['effects', '🧪 Mob Effects'],
  ['files', '📁 Files & JSON'],
  ['code', '🦀 Rust Code'],
  ['mixins', '🧩 Mixins'],
];

function toast(msg) {
  const el = document.getElementById('toast');
  el.textContent = msg;
  el.style.display = 'block';
  setTimeout(() => { el.style.display = 'none'; }, 2800);
}

function esc(s) {
  return String(s ?? '').replace(/[&<>"']/g, m => ({'&':'&amp;','<':'&lt;','>':'&gt;','"':'&quot;',"'":'&#39;'}[m]));
}

async function init() {
  const res = await fetch('/api/mods');
  const mods = await res.json();
  const sel = document.getElementById('modSelect');
  sel.innerHTML = mods.map(m => `<option value="${esc(m.id)}">${esc(m.display_name)} (${esc(m.id)})${m.java_exists ? ' ✓Java' : ''}</option>`).join('');
  sel.addEventListener('change', () => {
    document.getElementById('javaOverride').value = '';
    runScan();
  });
  runScan();
}

async function runScan() {
  const modId = document.getElementById('modSelect').value;
  const javaOv = document.getElementById('javaOverride').value.trim();
  const btn = document.getElementById('btnScan');
  btn.disabled = true;
  btn.textContent = '⏳ Đang quét...';
  try {
    const q = new URLSearchParams({ mod: modId });
    if (javaOv) q.set('java', javaOv);
    const res = await fetch('/api/scan?' + q.toString());
    const data = await res.json();
    if (data.error) { toast('Lỗi: ' + data.error); return; }
    REPORT = data;
    renderSummary();
    renderTabs();
    renderTable();
    toast(`Quét xong ${data.mod.display_name} trong ${data.elapsed_sec}s!`);
  } finally {
    btn.disabled = false;
    btn.textContent = '🔄 Quét lại (Re-scan)';
  }
}

function renderSummary() {
  const r = REPORT;
  const c = r.counts;
  document.getElementById('kpiScore').textContent = r.score_pct + '%';
  document.getElementById('kpiScore').style.color = c.fail === 0 ? 'var(--pass)' : (r.score_pct >= 80 ? 'var(--warn)' : 'var(--fail)');
  document.getElementById('kpiTime').textContent = `Quét xong trong ${r.elapsed_sec}s • javap ${r.javap_found ? 'OK' : 'N/A'}`;
  document.getElementById('kpiFail').textContent = c.fail;
  document.getElementById('kpiWarn').textContent = c.warn;
  document.getElementById('kpiPass').textContent = c.pass;
  document.getElementById('kpiJava').textContent = r.java_found ? `${r.class_count} / ${r.mixin_count}` : 'No Java ref';
  const grpText = Object.entries(r.class_groups || {}).slice(0, 5).map(([k,v]) => `${k}:${v}`).join(' · ');
  document.getElementById('kpiGroups').textContent = grpText || 'Chỉ kiểm tra nội bộ Rust/JSON';

  const total = Math.max(1, c.pass + c.warn + c.fail);
  document.getElementById('barTitle').textContent = `${r.mod.display_name} (${r.mod.namespaces.join(', ')}) — ${c.fail === 0 ? '✅ SẠCH LỖI ĐỎ!' : '⚠️ Còn ' + c.fail + ' lỗi Đỏ cần sửa'}`;
  document.getElementById('barPct').textContent = `${c.pass} Pass · ${c.warn} Warn · ${c.fail} Fail · ${c.info} Info`;
  document.getElementById('barPass').style.width = (100 * c.pass / total) + '%';
  document.getElementById('barWarn').style.width = (100 * c.warn / total) + '%';
  document.getElementById('barFail').style.width = (100 * c.fail / total) + '%';
}

function renderTabs() {
  const checks = REPORT ? REPORT.checks : [];
  const el = document.getElementById('tabs');
  el.innerHTML = TAB_DEFS.map(([id, label]) => {
    let subset = checks;
    if (id === 'issues') subset = checks.filter(x => x.status === 'fail' || x.status === 'warn');
    else if (id !== 'all') subset = checks.filter(x => x.category === id);
    const fails = subset.filter(x => x.status === 'fail').length;
    const warns = subset.filter(x => x.status === 'warn').length;
    let badge = '';
    if (fails > 0) badge = `<span class="badge b-fail">${fails}</span>`;
    else if (warns > 0) badge = `<span class="badge b-warn">${warns}</span>`;
    else if (subset.length > 0) badge = `<span class="badge b-pass">${subset.length}</span>`;
    return `<div class="tab ${ACTIVE_TAB===id?'active':''}" onclick="setTab('${id}')">${label} ${badge}</div>`;
  }).join('');
}

function setTab(id) {
  ACTIVE_TAB = id;
  renderTabs();
  renderTable();
}

function renderTable() {
  const tb = document.getElementById('tbody');
  if (!REPORT) return;
  const q = document.getElementById('searchBox').value.trim().toLowerCase();
  const onlyIss = document.getElementById('onlyIssues').checked;
  let items = REPORT.checks;
  if (ACTIVE_TAB === 'issues') items = items.filter(x => x.status === 'fail' || x.status === 'warn');
  else if (ACTIVE_TAB !== 'all') items = items.filter(x => x.category === ACTIVE_TAB);
  if (onlyIss) items = items.filter(x => x.status === 'fail' || x.status === 'warn');
  if (q) items = items.filter(x => JSON.stringify(x).toLowerCase().includes(q));

  // Sort fail -> warn -> pass -> info
  const rank = { fail: 0, warn: 1, pass: 2, info: 3 };
  items = [...items].sort((a, b) => (rank[a.status] ?? 9) - (rank[b.status] ?? 9));

  if (!items.length) {
    tb.innerHTML = `<tr><td colspan="5" class="empty">${ACTIVE_TAB === 'issues' ? '🎉 Tuyệt vời! Không có lỗi Đỏ hay cảnh báo Vàng nào!' : 'Không có mục nào khớp bộ lọc.'}</td></tr>`;
    return;
  }

  tb.innerHTML = items.map(c => `
    <tr class="row-${esc(c.status)}">
      <td><span class="pill p-${esc(c.status)}">${esc(c.status)}</span></td>
      <td><code>${esc(c.category)}</code></td>
      <td>
        <strong>${esc(c.title)}</strong>
        ${c.location ? `<span class="loc">📄 ${esc(c.location)}</span>` : ''}
        ${c.detail ? `<span class="det">${esc(c.detail)}</span>` : ''}
        ${c.suggestion ? `<span class="sug">💡 ${esc(c.suggestion)}</span>` : ''}
      </td>
      <td>${c.java_val ? `<code>${esc(c.java_val)}</code>` : '<span style="color:var(--muted)">—</span>'}</td>
      <td>${c.rust_val ? `<code>${esc(c.rust_val)}</code>` : '<span style="color:var(--muted)">—</span>'}</td>
    </tr>
  `).join('');
}

async function copyPrompt() {
  if (!REPORT) return;
  const modId = document.getElementById('modSelect').value;
  const javaOv = document.getElementById('javaOverride').value.trim();
  const q = new URLSearchParams({ mod: modId });
  if (javaOv) q.set('java', javaOv);
  const res = await fetch('/api/prompt?' + q.toString());
  const text = await res.text();
  try {
    await navigator.clipboard.writeText(text);
    toast('Đã copy danh sách lỗi gửi AI vào clipboard!');
  } catch {
    prompt('Copy prompt bên dưới:', text);
  }
}

async function runScaffold() {
  const javaPath = document.getElementById('scJava').value.trim();
  const modId = document.getElementById('scId').value.trim();
  const outDir = document.getElementById('scOut').value.trim() || ('horizon-mods/' + modId);
  if (!javaPath || !modId) { toast('Hãy nhập đường dẫn .jar và Mod ID!'); return; }
  const res = await fetch('/api/scaffold', {
    method: 'POST',
    headers: { 'Content-Type': 'application/json' },
    body: JSON.stringify({ java_path: javaPath, mod_id: modId, out_dir: outDir }),
  });
  const data = await res.json();
  if (data.error) {
    document.getElementById('scResult').textContent = 'Lỗi: ' + data.error;
  } else {
    document.getElementById('scResult').textContent = `✅ Đã tạo ${data.created_count} file cho namespace "${data.namespace}" tại ${outDir}!`;
  }
}

init();
</script>
</body>
</html>
"""


class StudioHandler(http.server.BaseHTTPRequestHandler):
    def log_message(self, format: str, *args: Any) -> None:
        pass  # Keep console clean

    def _send(self, code: int, content_type: str, body: bytes) -> None:
        self.send_response(code)
        self.send_header("Content-Type", content_type)
        self.send_header("Content-Length", str(len(body)))
        self.send_header("Cache-Control", "no-store")
        self.end_headers()
        self.wfile.write(body)

    def do_GET(self) -> None:
        parsed = urllib.parse.urlparse(self.path)
        qs = urllib.parse.parse_qs(parsed.query)
        if parsed.path in ("/", "/index.html"):
            self._send(200, "text/html; charset=utf-8", DASHBOARD_HTML.encode("utf-8"))
        elif parsed.path == "/api/mods":
            self._send(200, "application/json; charset=utf-8", json.dumps(discover_mods(), ensure_ascii=False).encode("utf-8"))
        elif parsed.path == "/api/scan":
            mod_id = (qs.get("mod") or ["archies_dinosaurs"])[0]
            java_ov = (qs.get("java") or [None])[0]
            try:
                rep = scan_mod(mod_id, java_ov)
                self._send(200, "application/json; charset=utf-8", json.dumps(rep, ensure_ascii=False).encode("utf-8"))
            except Exception as exc:
                self._send(400, "application/json; charset=utf-8", json.dumps({"error": str(exc)}).encode("utf-8"))
        elif parsed.path == "/api/prompt":
            mod_id = (qs.get("mod") or ["archies_dinosaurs"])[0]
            java_ov = (qs.get("java") or [None])[0]
            try:
                rep = scan_mod(mod_id, java_ov)
                self._send(200, "text/plain; charset=utf-8", build_ai_prompt(rep).encode("utf-8"))
            except Exception as exc:
                self._send(400, "text/plain; charset=utf-8", str(exc).encode("utf-8"))
        else:
            self._send(404, "text/plain; charset=utf-8", b"Not Found")

    def do_POST(self) -> None:
        parsed = urllib.parse.urlparse(self.path)
        if parsed.path == "/api/scaffold":
            length = int(self.headers.get("Content-Length", "0"))
            raw = self.rfile.read(length)
            try:
                req = json.loads(raw.decode("utf-8"))
                jpath = Path(req["java_path"])
                if not jpath.is_absolute():
                    jpath = REPO_ROOT / jpath
                out_dir = Path(req["out_dir"])
                if not out_dir.is_absolute():
                    out_dir = REPO_ROOT / out_dir
                res = scaffold_mod(jpath, req["mod_id"], out_dir)
                self._send(200, "application/json; charset=utf-8", json.dumps(res, ensure_ascii=False).encode("utf-8"))
            except Exception as exc:
                self._send(400, "application/json; charset=utf-8", json.dumps({"error": str(exc)}).encode("utf-8"))
        else:
            self._send(404, "text/plain; charset=utf-8", b"Not Found")


class ReusableTCPServer(socketserver.ThreadingMixIn, socketserver.TCPServer):
    allow_reuse_address = True
    daemon_threads = True


def main() -> int:
    parser = argparse.ArgumentParser(description="Horizon Mod Port Studio (CLI + Local Web Dashboard)")
    sub = parser.add_subparsers(dest="cmd", required=True)

    p_serve = sub.add_parser("serve", help="Start local web dashboard")
    p_serve.add_argument("--port", type=int, default=8765)
    p_serve.add_argument("--no-open", action="store_true")

    p_scan = sub.add_parser("scan", help="Scan a mod and compare Rust/JSON against Java")
    p_scan.add_argument("mod_id")
    p_scan.add_argument("--java", default=None, help="Override path to Java .jar or extracted dir")
    p_scan.add_argument("--json", nargs="?", const="-", default=None, help="Output JSON (stdout or file)")
    p_scan.add_argument("--prompt", action="store_true", help="Output compact AI fix prompt")

    p_xray = sub.add_parser("xray", help="Dump structured Java mod blueprint JSON from a .jar or dir")
    p_xray.add_argument("java_path")
    p_xray.add_argument("--out", default=None)

    p_scaf = sub.add_parser("scaffold", help="Generate starter 26.3 Horizon mod JSONs from a Java .jar")
    p_scaf.add_argument("java_path")
    p_scaf.add_argument("--mod-id", required=True)
    p_scaf.add_argument("--out", required=True)

    args = parser.parse_args()

    if args.cmd == "serve":
        url = f"http://127.0.0.1:{args.port}"
        with ReusableTCPServer(("127.0.0.1", args.port), StudioHandler) as httpd:
            print(f"Horizon Mod Port Studio running at {url}  (Ctrl+C to stop)", flush=True)
            if not args.no_open:
                threading.Timer(0.4, lambda: webbrowser.open(url)).start()
            try:
                httpd.serve_forever()
            except KeyboardInterrupt:
                print("\nStopped.")
        return 0

    if args.cmd == "scan":
        rep = scan_mod(args.mod_id, args.java)
        if args.prompt:
            print(build_ai_prompt(rep))
        elif args.json is not None:
            payload = json.dumps(rep, indent=2, ensure_ascii=False)
            if args.json == "-":
                print(payload)
            else:
                Path(args.json).write_text(payload + "\n", encoding="utf-8")
                print(f"Wrote {args.json}")
        else:
            c = rep["counts"]
            print(f"=== {rep['mod']['display_name']} ({rep['mod']['id']}) — {rep['score_pct']}% pass in {rep['elapsed_sec']}s ===")
            print(f"PASS: {c['pass']} | FAIL: {c['fail']} | WARN: {c['warn']} | INFO: {c['info']} | Classes: {rep['class_count']} | Mixins: {rep['mixin_count']}")
            for item in rep["checks"]:
                if item["status"] in ("fail", "warn"):
                    tag = "FAIL" if item["status"] == "fail" else "WARN"
                    loc = f" ({item['location']})" if item["location"] else ""
                    print(f"  [{tag}] [{item['category']}] {item['title']}{loc}")
                    if item["java_val"] or item["rust_val"]:
                        print(f"         Java: {item['java_val']}  |  Rust: {item['rust_val']}")
                    if item["detail"]:
                        print(f"         Detail: {item['detail']}")
        return 1 if rep["counts"]["fail"] > 0 else 0

    if args.cmd == "xray":
        jp = Path(args.java_path)
        if not jp.is_absolute():
            jp = REPO_ROOT / jp
        bp = extract_java_blueprint(jp, [], find_javap())
        out_str = json.dumps(bp, indent=2, ensure_ascii=False)
        if args.out:
            Path(args.out).write_text(out_str + "\n", encoding="utf-8")
            print(f"Wrote {args.out}")
        else:
            print(out_str)
        return 0

    if args.cmd == "scaffold":
        jp = Path(args.java_path)
        if not jp.is_absolute():
            jp = REPO_ROOT / jp
        od = Path(args.out)
        if not od.is_absolute():
            od = REPO_ROOT / od
        res = scaffold_mod(jp, args.mod_id, od)
        print(json.dumps(res, indent=2, ensure_ascii=False))
        return 0

    return 0


if __name__ == "__main__":
    raise SystemExit(main())
