#!/usr/bin/env python3
"""
Safe 1-Click Auto-Fix Engine, Single-Content Port Workbench (Mob / Block / Item / Effect),
and Context-Aware Smart AI Fix/Port Brief Generator for Horizon Mod Port Studio v5.

All disk-writing operations support `dry_run=True` preview first and ONLY write when
explicitly invoked with `dry_run=False`.
"""

from __future__ import annotations

import json
import re
import shutil
import zipfile
from pathlib import Path
from typing import Any

from .visuals import find_java_resource_roots, find_omelet_spawn_egg, get_omelet_status, load_unified_model3d


_DATA_PLURAL_RENAMES = (
    ("recipes/", "recipe/"),
    ("loot_tables/", "loot_table/"),
    ("advancements/", "advancement/"),
    ("structures/", "structure/"),
    ("tags/items/", "tags/item/"),
    ("tags/blocks/", "tags/block/"),
    ("tags/entity_types/", "tags/entity_type/"),
)


def _migrate_rel_data(rel: str) -> str:
    out = rel
    for old, new in _DATA_PLURAL_RENAMES:
        if out.startswith(old):
            out = new + out[len(old):]
        out = out.replace(f"/{old}", f"/{new}")
    return out


def _read_json(path: Path) -> Any | None:
    try:
        return json.loads(path.read_text("utf-8-sig"))
    except Exception:
        return None


def _write_json(path: Path, data: Any, dry_run: bool) -> None:
    if dry_run:
        return
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(json.dumps(data, indent=2, ensure_ascii=False) + "\n", encoding="utf-8")


def _iter_java_files(jpath: Path, prefix: str) -> list[tuple[str, bytes]]:
    """Return list of (relative_path_under_prefix, bytes) from Java dir or .jar."""
    out: list[tuple[str, bytes]] = []
    if not jpath.exists():
        return out
    if jpath.is_file() and jpath.suffix.lower() in (".jar", ".zip"):
        try:
            with zipfile.ZipFile(jpath, "r") as zf:
                for zn in zf.namelist():
                    if zn.startswith(prefix) and not zn.endswith("/"):
                        out.append((zn[len(prefix):], zf.read(zn)))
        except Exception:
            pass
        return out
    seen: set[str] = set()
    for rr in find_java_resource_roots(jpath):
        base = rr / prefix.rstrip("/")
        if not base.is_dir():
            continue
        for f in sorted(base.rglob("*")):
            if f.is_file():
                rel = f.relative_to(base).as_posix()
                if rel not in seen:
                    seen.add(rel)
                    out.append((rel, f.read_bytes()))
    return out


def _read_java_resource(jpath: Path, rel_from_res_root: str) -> bytes | None:
    if not jpath.exists():
        return None
    clean = rel_from_res_root.replace("\\", "/").lstrip("/")
    if jpath.is_file() and jpath.suffix.lower() in (".jar", ".zip"):
        try:
            with zipfile.ZipFile(jpath, "r") as zf:
                if clean in zf.namelist():
                    return zf.read(clean)
        except Exception:
            return None
        return None
    for rr in find_java_resource_roots(jpath):
        cand = rr / clean
        if cand.is_file():
            return cand.read_bytes()
    return None


def _write_bytes(path: Path, data: bytes, dry_run: bool) -> None:
    if dry_run:
        return
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_bytes(data)


# ---------------------------------------------------------------------------
# 1. Safe 1-Click Auto-Fix Engine (with Dry-Run preview!)
# ---------------------------------------------------------------------------

AUTOFIX_ACTIONS: dict[str, dict[str, str]] = {
    "fix_effect_colors": {
        "title": "Sửa toàn bộ màu & category MobEffect lệch chuẩn Java",
        "desc": "Cập nhật `color` (RGB 24-bit) & `category` trong `horizon/mob_effect/*.json` khớp chính xác bản Java.",
    },
    "fix_missing_effects": {
        "title": "Tạo toàn bộ MobEffect bị thiếu (+ copy icon PNG)",
        "desc": "Sinh `horizon/mob_effect/<id>.json` và copy `textures/mob_effect/<id>.png` từ bản Java.",
    },
    "fix_item_textures": {
        "title": "Sửa Item dùng sai PNG / placeholder so với Java",
        "desc": "Copy đúng file PNG chuẩn từ bản Java và cập nhật `layer0` trong `models/item/*.json`.",
    },
    "fix_entity_stats": {
        "title": "Đồng bộ chỉ số Entity (`attributes`) khớp bản Java",
        "desc": "Cập nhật `max_health`, `attack_damage`, `movement_speed`, `follow_range`, `knockback_resistance`, `armor` trong `horizon/entity_type/*.json`.",
    },
    "fix_missing_lang": {
        "title": "Bổ sung key ngôn ngữ `en_us.json` còn thiếu từ Java",
        "desc": "Gộp tự động các key tên Item / Block / Effect còn thiếu từ `en_us.json` bản Java (giữ nguyên toàn bộ key hiện có).",
    },
    "fix_26_3_structure": {
        "title": "Chuẩn hóa cấu trúc 26.3 (`items/*.json` + thư mục data số ít)",
        "desc": "Sinh tự động các file `assets/<ns>/items/<id>.json` bị thiếu và đổi tên thư mục data số nhiều cũ sang số ít 26.3.",
    },
    "sync_missing_assets": {
        "title": "Đồng bộ file assets/ & data/ còn thiếu từ Java (không ghi đè file cũ)",
        "desc": "Copy các file textures, models, particles, sounds (.ogg + gộp sounds.json), recipes, loot tables còn thiếu từ Java sang chuẩn 26.3.",
    },
    "fill_omelet_spawn_eggs": {
        "title": "Gắn icon trứng từ Modded Omelet (.local/) cho Mob/Trứng chưa có PNG",
        "desc": "Tự tìm ảnh trứng tương ứng trong file .zip/thư mục Modded Omelet tại `.local/` rồi copy vào `textures/item/` + tạo model 26.3.",
    },
    "sync_java_vi_vn": {
        "title": "Đồng bộ bản dịch tiếng Việt `vi_vn.json` sẵn có từ mod Java",
        "desc": "Copy các key tiếng Việt sẵn có từ `assets/<ns>/lang/vi_vn.json` bản Java sang Horizon (không ghi đè bản dịch hiện có).",
    },
    "fix_anim_phase_scales": {
        "title": "Sửa công thức animation lệch pha/thang (chạy ngược, giật khi bị đánh)",
        "desc": "Chuẩn hóa `crates/horizon-client/src/mobs/**/*.rs`: bỏ hệ số 0.2 thừa trên progress đã chuẩn hóa, `5.0 - progress` → `5.0 * (1.0 - progress)` và `max(-s.age, 0)` → hurt shake.",
    },
}


def _apply_omelet_spawn_egg(
    hdir: Path,
    repo_root: Path,
    ns: str,
    entity_id: str,
    egg_id: str,
    dry_run: bool,
    changes: list[dict[str, str]],
) -> bool:
    """If `<egg_id>.png` does not exist yet in Horizon, copy matching egg PNG from local Modded Omelet pack + write 26.3 model."""
    tex_dst = hdir / "assets" / ns / "textures" / "item" / f"{egg_id}.png"
    if tex_dst.is_file():
        return False
    om = find_omelet_spawn_egg(repo_root, ns, entity_id, with_bytes=True)
    if not om or not om.get("bytes"):
        return False
    raw = om["bytes"]
    _write_bytes(tex_dst, raw, dry_run)
    changes.append({
        "file": tex_dst.relative_to(repo_root).as_posix(),
        "change": f"Copy icon trứng từ Modded Omelet ({om['pack']}) ({len(raw)}B)",
    })
    # Write/upgrade `models/item/<egg_id>.json` if missing or using vanilla flat template_spawn_egg
    mdl_dst = hdir / "assets" / ns / "models" / "item" / f"{egg_id}.json"
    cur_mdl = _read_json(mdl_dst) if mdl_dst.is_file() else None
    needs_mdl = (not isinstance(cur_mdl, dict)) or (cur_mdl.get("parent") in ("minecraft:item/template_spawn_egg", "item/template_spawn_egg"))
    if needs_mdl:
        _write_json(
            mdl_dst,
            {"parent": "minecraft:item/generated", "textures": {"layer0": f"{ns}:item/{egg_id}"}},
            dry_run,
        )
        changes.append({
            "file": mdl_dst.relative_to(repo_root).as_posix(),
            "change": "Tạo item model (generated + layer0) cho trứng Modded Omelet",
        })
    # Ensure 26.3 `assets/<ns>/items/<egg_id>.json` points cleanly to the custom model (not tint-only template)
    idef_dst = hdir / "assets" / ns / "items" / f"{egg_id}.json"
    cur_idef = _read_json(idef_dst) if idef_dst.is_file() else None
    needs_idef = (not isinstance(cur_idef, dict)) or bool((cur_idef.get("model") or {}).get("tints"))
    if needs_idef:
        _write_json(
            idef_dst,
            {"model": {"type": "minecraft:model", "model": f"{ns}:item/{egg_id}"}},
            dry_run,
        )
        changes.append({
            "file": idef_dst.relative_to(repo_root).as_posix(),
            "change": "Cập nhật 26.3 item def trỏ tới trứng Modded Omelet",
        })
    return True


def run_autofix(
    mod_cfg: dict[str, Any],
    repo_root: Path,
    blueprint: dict[str, Any] | None,
    action: str,
    dry_run: bool = True,
) -> dict[str, Any]:
    if action not in AUTOFIX_ACTIONS:
        return {"ok": False, "error": f"Unknown autofix action '{action}'"}
    hdir_s = mod_cfg.get("horizon_mod_dir")
    if not hdir_s:
        return {"ok": False, "error": "Mod chưa có thư mục horizon_mod_dir"}
    hdir = repo_root / hdir_s
    if not hdir.is_dir():
        return {"ok": False, "error": f"Không thấy thư mục {hdir_s}"}
    namespaces = mod_cfg.get("namespaces") or (blueprint.get("namespaces") if blueprint else []) or []
    primary_ns = namespaces[0] if namespaces else mod_cfg["id"]
    jpath_s = mod_cfg.get("java_path")
    jpath = (Path(jpath_s) if Path(jpath_s).is_absolute() else (repo_root / jpath_s)) if jpath_s else None

    changes: list[dict[str, str]] = []

    # --- 1. fix_effect_colors ---
    if action == "fix_effect_colors":
        if not blueprint:
            return {"ok": False, "error": "Cần đường dẫn Java để đối chiếu màu MobEffect"}
        for eff_id, je in sorted((blueprint.get("mob_effects") or {}).items()):
            j_col = je.get("color")
            j_cat = je.get("category")
            if j_col is None and j_cat in (None, "unknown"):
                continue
            ef_path = hdir / "data" / primary_ns / "horizon" / "mob_effect" / f"{eff_id}.json"
            if not ef_path.is_file():
                continue
            doc = _read_json(ef_path)
            if not isinstance(doc, dict):
                continue
            changed = False
            notes: list[str] = []
            if isinstance(j_col, int):
                rgb = j_col & 0xFFFFFF
                if doc.get("color") != rgb:
                    notes.append(f"color {doc.get('color')} -> {rgb}")
                    doc["color"] = rgb
                    changed = True
            if j_cat not in (None, "unknown") and doc.get("category") != j_cat:
                notes.append(f"category {doc.get('category')} -> {j_cat}")
                doc["category"] = j_cat
                changed = True
            if changed:
                _write_json(ef_path, doc, dry_run)
                changes.append({"file": ef_path.relative_to(repo_root).as_posix(), "change": ", ".join(notes)})

    # --- 2. fix_missing_effects ---
    elif action == "fix_missing_effects":
        if not blueprint:
            return {"ok": False, "error": "Cần đường dẫn Java để tạo MobEffect thiếu"}
        for eff_id, je in sorted((blueprint.get("mob_effects") or {}).items()):
            ef_path = hdir / "data" / primary_ns / "horizon" / "mob_effect" / f"{eff_id}.json"
            if not ef_path.is_file():
                col = (je["color"] & 0xFFFFFF) if isinstance(je.get("color"), int) else 0x808080
                cat = je.get("category") if je.get("category") not in (None, "unknown") else "neutral"
                _write_json(ef_path, {"category": cat, "color": col}, dry_run)
                changes.append({"file": ef_path.relative_to(repo_root).as_posix(), "change": f"Tạo mới ({cat}, color={col})"})
            # Copy icon PNG if missing
            if jpath:
                png_dst = hdir / "assets" / primary_ns / "textures" / "mob_effect" / f"{eff_id}.png"
                if not png_dst.is_file():
                    raw = _read_java_resource(jpath, f"assets/{primary_ns}/textures/mob_effect/{eff_id}.png")
                    if raw:
                        _write_bytes(png_dst, raw, dry_run)
                        changes.append({"file": png_dst.relative_to(repo_root).as_posix(), "change": f"Copy icon PNG ({len(raw)}B)"})

    # --- 3. fix_item_textures ---
    elif action == "fix_item_textures":
        if not blueprint or not jpath:
            return {"ok": False, "error": "Cần đường dẫn Java để sửa texture item"}
        aliases = {"dinosaur_guidebook": "guidebook"}
        j_itex = blueprint.get("item_model_textures") or {}
        for ns in namespaces:
            imdir = hdir / "assets" / ns / "models" / "item"
            if not imdir.is_dir():
                continue
            for imf in sorted(imdir.glob("*.json")):
                hdoc = _read_json(imf)
                if not isinstance(hdoc, dict):
                    continue
                htex = (hdoc.get("textures") or {}).get("layer0") if isinstance(hdoc.get("textures"), dict) else None
                if not isinstance(htex, str) or ":" not in htex:
                    continue
                j_key = f"{ns}:{imf.stem}"
                if j_key not in j_itex and imf.stem in aliases:
                    j_key = f"{ns}:{aliases[imf.stem]}"
                ji = j_itex.get(j_key)
                if not ji or not ji.get("sha256") or ji.get("has_layer1"):
                    continue
                hns, hpath = htex.split(":", 1)
                hclean = hpath[:-4] if hpath.endswith(".png") else hpath
                hpng = hdir / "assets" / hns / "textures" / f"{hclean}.png"
                if not hpng.is_file():
                    continue
                import hashlib
                hsha = hashlib.sha256(hpng.read_bytes()).hexdigest()[:16]
                if hsha == ji["sha256"] or hsha in set(ji.get("alt_hashes") or ()):
                    continue
                # Fix: ensure Java's exact PNG exists in Horizon and point layer0 to it
                jref = ji["texture_ref"]
                jns, jtp = jref.split(":", 1)
                jclean = jtp[:-4] if jtp.endswith(".png") else jtp
                jraw = _read_java_resource(jpath, f"assets/{jns}/textures/{jclean}.png")
                if jraw:
                    dst_png = hdir / "assets" / jns / "textures" / f"{jclean}.png"
                    if not dst_png.is_file() or hashlib.sha256(dst_png.read_bytes()).hexdigest()[:16] != ji["sha256"]:
                        _write_bytes(dst_png, jraw, dry_run)
                        changes.append({"file": dst_png.relative_to(repo_root).as_posix(), "change": f"Copy PNG chuẩn Java ({len(jraw)}B)"})
                    hdoc["textures"]["layer0"] = jref
                    _write_json(imf, hdoc, dry_run)
                    changes.append({"file": imf.relative_to(repo_root).as_posix(), "change": f"Đổi layer0: {htex} -> {jref}"})

    # --- 4. fix_entity_stats ---
    elif action == "fix_entity_stats":
        if not blueprint:
            return {"ok": False, "error": "Cần đường dẫn Java để đồng bộ chỉ số Entity"}
        attr_pairs = [
            ("minecraft:max_health", "max_health"),
            ("minecraft:movement_speed", "movement_speed"),
            ("minecraft:attack_damage", "attack_damage"),
            ("minecraft:follow_range", "follow_range"),
            ("minecraft:knockback_resistance", "knockback_resistance"),
            ("minecraft:armor", "armor"),
            ("minecraft:attack_knockback", "attack_knockback"),
        ]
        for eid, jent in sorted((blueprint.get("entities") or {}).items()):
            jstats = jent.get("stats")
            if not jstats:
                continue
            epath = hdir / "data" / primary_ns / "horizon" / "entity_type" / f"{eid}.json"
            if not epath.is_file():
                continue
            doc = _read_json(epath)
            if not isinstance(doc, dict):
                continue
            rattr = dict(doc.get("attributes") or {})
            notes: list[str] = []
            for mc_k, j_k in attr_pairs:
                if j_k not in jstats:
                    continue
                jv = float(jstats[j_k])
                rv = rattr.get(mc_k)
                if rv is None:
                    if jv > 0.0:
                        rattr[mc_k] = jv
                        notes.append(f"+{mc_k}={jv:g}")
                elif abs(float(rv) - jv) > 1e-4:
                    notes.append(f"{mc_k}: {rv}->{jv:g}")
                    rattr[mc_k] = jv
            if notes:
                doc["attributes"] = rattr
                _write_json(epath, doc, dry_run)
                changes.append({"file": epath.relative_to(repo_root).as_posix(), "change": ", ".join(notes)})

    # --- 5. fix_missing_lang ---
    elif action == "fix_missing_lang":
        jlang = (blueprint.get("java_lang_en") or {}) if blueprint else {}
        if not jlang:
            return {"ok": False, "error": "Không tìm thấy en_us.json trong bản Java"}
        lang_path = hdir / "assets" / primary_ns / "lang" / "en_us.json"
        hlang = _read_json(lang_path) if lang_path.is_file() else {}
        if not isinstance(hlang, dict):
            hlang = {}
        # Find registered Horizon items/blocks/effects/entities missing in en_us.json
        needed_keys: list[str] = []
        for sub, prefix in (("item", "item"), ("block", "block"), ("mob_effect", "effect"), ("entity_type", "entity")):
            kd = hdir / "data" / primary_ns / "horizon" / sub
            if kd.is_dir():
                for f in sorted(kd.glob("*.json")):
                    k = f"{prefix}.{primary_ns}.{f.stem}"
                    if k not in hlang:
                        if k in jlang:
                            needed_keys.append((k, jlang[k]))
                        elif prefix == "effect" and f"{primary_ns}.potion.{f.stem}" in jlang:
                            needed_keys.append((k, jlang[f"{primary_ns}.potion.{f.stem}"]))
        added: list[str] = []
        for k, val in needed_keys:
            hlang[k] = val
            added.append(k)
        if added:
            _write_json(lang_path, dict(sorted(hlang.items())), dry_run)
            changes.append({
                "file": lang_path.relative_to(repo_root).as_posix(),
                "change": f"Bổ sung {len(added)} key: {', '.join(added[:10])}" + (" ..." if len(added) > 10 else ""),
            })

    # --- 6. fix_26_3_structure ---
    elif action == "fix_26_3_structure":
        for ns in namespaces:
            # 6a. Missing assets/<ns>/items/<id>.json
            h_items_dir = hdir / "data" / ns / "horizon" / "item"
            if h_items_dir.is_dir():
                for itf in sorted(h_items_dir.glob("*.json")):
                    idef = hdir / "assets" / ns / "items" / f"{itf.stem}.json"
                    if not idef.is_file():
                        doc = {"model": {"type": "minecraft:model", "model": f"{ns}:item/{itf.stem}"}}
                        _write_json(idef, doc, dry_run)
                        changes.append({"file": idef.relative_to(repo_root).as_posix(), "change": "Tạo 26.3 item definition"})
            # 6b. Migrate stale plural data dirs
            dd = hdir / "data" / ns
            if dd.is_dir():
                for old_rel, new_rel in _DATA_PLURAL_RENAMES:
                    old_d = dd / old_rel.rstrip("/")
                    new_d = dd / new_rel.rstrip("/")
                    if old_d.is_dir():
                        for f in sorted(old_d.rglob("*")):
                            if f.is_file():
                                dst = new_d / f.relative_to(old_d)
                                if not dry_run:
                                    dst.parent.mkdir(parents=True, exist_ok=True)
                                    shutil.move(str(f), str(dst))
                                changes.append({
                                    "file": dst.relative_to(repo_root).as_posix(),
                                    "change": f"Di chuyển từ {old_rel} -> {new_rel}",
                                })
                        if not dry_run:
                            shutil.rmtree(old_d, ignore_errors=True)

    # --- 7. sync_missing_assets ---
    elif action == "sync_missing_assets":
        if not jpath:
            return {"ok": False, "error": "Cần đường dẫn Java để đồng bộ file assets/data"}
        for ns in namespaces:
            # Copy missing assets (textures, models, particles, sounds)
            plain_re = re.compile(r"^[a-z0-9_./-]+$")
            for rel, raw in _iter_java_files(jpath, f"assets/{ns}/"):
                if rel.endswith(".astemirmodel") or rel.startswith("lang/"):
                    continue
                if not plain_re.match(rel):
                    continue
                if rel == "sounds.json":
                    # Merge missing sound keys instead of clobbering
                    sj_dst = hdir / "assets" / ns / "sounds.json"
                    h_sj = _read_json(sj_dst) if sj_dst.is_file() else {}
                    j_sj = json.loads(raw.decode("utf-8-sig")) if raw else {}
                    if isinstance(h_sj, dict) and isinstance(j_sj, dict):
                        new_k = [k for k in j_sj if k not in h_sj]
                        if new_k:
                            for k in new_k:
                                h_sj[k] = j_sj[k]
                            _write_json(sj_dst, dict(sorted(h_sj.items())), dry_run)
                            changes.append({"file": sj_dst.relative_to(repo_root).as_posix(), "change": f"Gộp thêm {len(new_k)} sound events"})
                    continue
                dst = hdir / "assets" / ns / rel
                if not dst.is_file():
                    _write_bytes(dst, raw, dry_run)
                    changes.append({"file": dst.relative_to(repo_root).as_posix(), "change": f"Copy asset ({len(raw)}B)"})
            # Copy missing data (recipes, loot_tables, tags -> 26.3 singular!)
            for rel, raw in _iter_java_files(jpath, f"data/{ns}/"):
                if not rel.endswith(".json"):
                    continue
                if not any(rel.startswith(p) for p in ("recipes/", "recipe/", "loot_tables/", "loot_table/", "tags/")):
                    continue
                mig_rel = _migrate_rel_data(rel)
                dst = hdir / "data" / ns / mig_rel
                if not dst.is_file():
                    _write_bytes(dst, raw, dry_run)
                    changes.append({"file": dst.relative_to(repo_root).as_posix(), "change": f"Copy & migrate 26.3 ({len(raw)}B)"})

    # --- 8. fill_omelet_spawn_eggs ---
    elif action == "fill_omelet_spawn_eggs":
        st = get_omelet_status(repo_root)
        if not st["found"]:
            return {
                "ok": False,
                "error": "Chưa tìm thấy gói Modded Omelet! Hãy tải file .zip Modded Omelet từ CurseForge và thả vào `.local/modded-omelet.zip` (hoặc `.local/resourcepacks/`).",
            }
        for ns in namespaces:
            seen_eggs: set[str] = set()
            # 8a. Existing ported spawn egg items (`data/<ns>/horizon/item/*spawn_egg*.json`)
            idir = hdir / "data" / ns / "horizon" / "item"
            if idir.is_dir():
                for itf in sorted(idir.glob("*.json")):
                    stem = itf.stem
                    if stem.endswith("_spawn_egg") or stem.startswith("spawn_egg_"):
                        seen_eggs.add(stem)
                        mob_k = re.sub(r"^spawn_egg_|_spawn_egg$", "", stem)
                        _apply_omelet_spawn_egg(hdir, repo_root, ns, mob_k, stem, dry_run, changes)
            # 8b. Ported entities that might not have their egg PNG yet
            edir = hdir / "data" / ns / "horizon" / "entity_type"
            if edir.is_dir():
                j_items = (blueprint.get("items") or {}) if blueprint else {}
                for ef in sorted(edir.glob("*.json")):
                    eid = ef.stem
                    egg_id = f"spawn_egg_{eid}" if f"spawn_egg_{eid}" in j_items else f"{eid}_spawn_egg"
                    if egg_id in seen_eggs:
                        continue
                    seen_eggs.add(egg_id)
                    _apply_omelet_spawn_egg(hdir, repo_root, ns, eid, egg_id, dry_run, changes)

    # --- 9. sync_java_vi_vn ---
    elif action == "sync_java_vi_vn":
        if not jpath:
            return {"ok": False, "error": "Cần đường dẫn Java để đọc `vi_vn.json` bản gốc"}
        for ns in namespaces:
            raw_jvi = _read_java_resource(jpath, f"assets/{ns}/lang/vi_vn.json")
            if not raw_jvi:
                continue
            try:
                jvi = json.loads(raw_jvi.decode("utf-8-sig"))
            except Exception:
                continue
            if not isinstance(jvi, dict) or not jvi:
                continue
            en_path = hdir / "assets" / ns / "lang" / "en_us.json"
            en_doc = _read_json(en_path) if en_path.is_file() else {}
            en_keys = set(en_doc.keys()) if isinstance(en_doc, dict) else set()
            vi_path = hdir / "assets" / ns / "lang" / "vi_vn.json"
            hvi = _read_json(vi_path) if vi_path.is_file() else {}
            if not isinstance(hvi, dict):
                hvi = {}
            added: list[str] = []
            for k, v in sorted(jvi.items()):
                if not isinstance(v, str) or not v.strip():
                    continue
                if en_keys and k not in en_keys:
                    continue
                if k not in hvi or not str(hvi.get(k, "")).strip():
                    hvi[k] = v
                    added.append(k)
            if added:
                _write_json(vi_path, dict(sorted(hvi.items())), dry_run)
                changes.append({
                    "file": vi_path.relative_to(repo_root).as_posix(),
                    "change": f"Đồng bộ +{len(added)} key tiếng Việt từ Java vi_vn.json ({', '.join(added[:4])}{'...' if len(added) > 4 else ''})",
                })

    # --- 10. fix_anim_phase_scales ---
    elif action == "fix_anim_phase_scales":
        from .audit_runtime_isolation import apply_phase_regression_fixes

        res = apply_phase_regression_fixes(repo_root / "crates/horizon-client/src/mobs")
        for f in res["files"]:
            changes.append({"file": f, "change": "Chuẩn hóa công thức pha/thang animation"})

    return {
        "ok": True,
        "action": action,
        "dry_run": dry_run,
        "count": len(changes),
        "changes": changes[:150],
        "truncated": len(changes) > 150,
    }


# ---------------------------------------------------------------------------
# 2. 1-Click Single Content Port Workbench (Entity / Block / Item / Effect)
# ---------------------------------------------------------------------------

def port_single_content(
    mod_cfg: dict[str, Any],
    repo_root: Path,
    blueprint: dict[str, Any] | None,
    kind: str,
    target_id: str,
    dry_run: bool = True,
) -> dict[str, Any]:
    """Port a single entity, block, item, or effect (JSON + all related assets + Rust starter code)."""
    if kind not in ("entity", "block", "item", "effect"):
        return {"ok": False, "error": f"Invalid kind '{kind}'"}
    if not re.match(r"^[a-z0-9_]+$", target_id):
        return {"ok": False, "error": f"Invalid id '{target_id}'"}
    hdir_s = mod_cfg.get("horizon_mod_dir")
    if not hdir_s:
        return {"ok": False, "error": "Mod chưa có horizon_mod_dir"}
    hdir = repo_root / hdir_s
    namespaces = mod_cfg.get("namespaces") or (blueprint.get("namespaces") if blueprint else []) or [mod_cfg["id"]]
    ns = namespaces[0]
    jpath_s = mod_cfg.get("java_path")
    jpath = (Path(jpath_s) if Path(jpath_s).is_absolute() else (repo_root / jpath_s)) if jpath_s else None

    changes: list[dict[str, str]] = []
    rust_snippet = ""

    def _copy_if_exists(src_rel: str, dst_path: Path, label: str) -> bool:
        if not jpath or dst_path.is_file():
            return False
        raw = _read_java_resource(jpath, src_rel)
        if raw is None:
            return False
        _write_bytes(dst_path, raw, dry_run)
        changes.append({"file": dst_path.relative_to(repo_root).as_posix(), "change": f"{label} ({len(raw)}B)"})
        return True

    def _add_lang_keys(keys: list[str]) -> None:
        jlang = (blueprint.get("java_lang_en") or {}) if blueprint else {}
        lang_path = hdir / "assets" / ns / "lang" / "en_us.json"
        hlang = _read_json(lang_path) if lang_path.is_file() else {}
        if not isinstance(hlang, dict):
            hlang = {}
        added: list[str] = []
        for k in keys:
            if k not in hlang:
                hlang[k] = jlang.get(k) or target_id.replace("_", " ").title()
                added.append(k)
        if added:
            _write_json(lang_path, dict(sorted(hlang.items())), dry_run)
            changes.append({"file": lang_path.relative_to(repo_root).as_posix(), "change": f"+lang: {', '.join(added)}"})

    # --- ENTITY ---
    if kind == "entity":
        jent = (blueprint.get("entities") or {}).get(target_id, {}) if blueprint else {}
        jstats = jent.get("stats") or {}
        attrs: dict[str, float] = {
            "minecraft:max_health": float(jstats.get("max_health", 20.0)),
            "minecraft:movement_speed": float(jstats.get("movement_speed", 0.25)),
        }
        for jk, mk in (
            ("attack_damage", "minecraft:attack_damage"),
            ("follow_range", "minecraft:follow_range"),
            ("knockback_resistance", "minecraft:knockback_resistance"),
            ("armor", "minecraft:armor"),
        ):
            if jk in jstats:
                attrs[mk] = float(jstats[jk])

        # Find matching sounds in Java sounds.json
        j_sounds = (blueprint.get("sounds_json") or {}) if blueprint else {}
        matched_snds = {k: v for k, v in j_sounds.items() if target_id in k}
        snd_map: dict[str, str] = {}
        for sk in sorted(matched_snds):
            if ("idle" in sk or "ambient" in sk) and "ambient" not in snd_map:
                snd_map["ambient"] = sk
            elif "hurt" in sk and "hurt" not in snd_map:
                snd_map["hurt"] = sk
            elif "death" in sk and "death" not in snd_map:
                snd_map["death"] = sk

        hb = (blueprint.get("entity_hitboxes") or {}).get(target_id) if blueprint else None
        ent_doc: dict[str, Any] = {
            "template": "minecraft:parrot" if "minecraft:flying_speed" in attrs else "minecraft:wolf",
            "shadow_radius": round(max(0.3, (hb[0] * 0.5) if hb else 0.5), 2),
            "attributes": attrs,
        }
        if snd_map:
            ent_doc["sounds"] = snd_map

        epath = hdir / "data" / ns / "horizon" / "entity_type" / f"{target_id}.json"
        if not epath.is_file():
            _write_json(epath, ent_doc, dry_run)
            changes.append({"file": epath.relative_to(repo_root).as_posix(), "change": "Tạo entity_type JSON từ chỉ số Java"})

        # Copy all entity textures matching this mob
        if jpath:
            for rel, raw in _iter_java_files(jpath, f"assets/{ns}/textures/entity/"):
                if rel.endswith(".png") and re.search(rf"(?:^|[/._]){re.escape(target_id)}(?:$|[/._0-9])", rel.lower()):
                    dst = hdir / "assets" / ns / "textures" / "entity" / rel
                    if not dst.is_file():
                        _write_bytes(dst, raw, dry_run)
                        changes.append({"file": dst.relative_to(repo_root).as_posix(), "change": f"Copy entity texture ({len(raw)}B)"})

        # Copy entity loot table
        for lt_pref in (f"data/{ns}/loot_tables/entities/{target_id}.json", f"data/{ns}/loot_table/entities/{target_id}.json"):
            if _copy_if_exists(lt_pref, hdir / "data" / ns / "loot_table" / "entities" / f"{target_id}.json", "Copy entity loot_table"):
                break

        # Merge matching mob sounds into sounds.json + copy .ogg files
        if matched_snds and jpath:
            sj_dst = hdir / "assets" / ns / "sounds.json"
            h_sj = _read_json(sj_dst) if sj_dst.is_file() else {}
            if not isinstance(h_sj, dict):
                h_sj = {}
            added_s: list[str] = []
            for full_sk, sbody in sorted(matched_snds.items()):
                sk = full_sk.split(":", 1)[1]
                if sk not in h_sj:
                    h_sj[sk] = sbody
                    added_s.append(sk)
                for entry in (sbody.get("sounds") or []) if isinstance(sbody, dict) else []:
                    sn = entry if isinstance(entry, str) else (entry.get("name", "") if isinstance(entry, dict) else "")
                    if sn and not (isinstance(entry, dict) and entry.get("type") == "event"):
                        ens, ep = sn.split(":", 1) if ":" in sn else (ns, sn)
                        _copy_if_exists(f"assets/{ens}/sounds/{ep}.ogg", hdir / "assets" / ens / "sounds" / f"{ep}.ogg", "Copy sound .ogg")
            if added_s:
                _write_json(sj_dst, dict(sorted(h_sj.items())), dry_run)
                changes.append({"file": sj_dst.relative_to(repo_root).as_posix(), "change": f"+{len(added_s)} sound events"})

        # Spawn egg item + texture (Java -> fallback Modded Omelet pack in `.local/`) + 26.3 item def
        j_items_bp = (blueprint.get("items") or {}) if blueprint else {}
        egg_id = f"spawn_egg_{target_id}" if f"spawn_egg_{target_id}" in j_items_bp else f"{target_id}_spawn_egg"
        egg_json = hdir / "data" / ns / "horizon" / "item" / f"{egg_id}.json"
        if not egg_json.is_file():
            _write_json(egg_json, {"template": "minecraft:wolf_spawn_egg"}, dry_run)
            changes.append({"file": egg_json.relative_to(repo_root).as_posix(), "change": "Tạo Spawn Egg item JSON"})
        egg_tex_dst = hdir / "assets" / ns / "textures" / "item" / f"{egg_id}.png"
        has_egg_png = egg_tex_dst.is_file() or _copy_if_exists(
            f"assets/{ns}/textures/item/{egg_id}.png", egg_tex_dst, "Copy Spawn Egg PNG từ Java"
        )
        if not has_egg_png:
            # Try alternate egg filename in Java (`<id>_spawn_egg` vs `spawn_egg_<id>`)
            alt_egg = f"{target_id}_spawn_egg" if egg_id.startswith("spawn_egg_") else f"spawn_egg_{target_id}"
            has_egg_png = _copy_if_exists(
                f"assets/{ns}/textures/item/{alt_egg}.png", egg_tex_dst, "Copy Spawn Egg PNG từ Java"
            )
        omelet_applied = False
        if has_egg_png:
            _copy_if_exists(f"assets/{ns}/models/item/{egg_id}.json", hdir / "assets" / ns / "models" / "item" / f"{egg_id}.json", "Copy Spawn Egg model")
        else:
            # Fallback to user's local Modded Omelet pack in `.local/`!
            omelet_applied = _apply_omelet_spawn_egg(hdir, repo_root, ns, target_id, egg_id, dry_run, changes)
        egg_def = hdir / "assets" / ns / "items" / f"{egg_id}.json"
        if not egg_def.is_file() and not omelet_applied:
            _write_json(egg_def, {"model": {"type": "minecraft:model", "model": f"{ns}:item/{egg_id}"}}, dry_run)
            changes.append({"file": egg_def.relative_to(repo_root).as_posix(), "change": "Tạo 26.3 item def cho Spawn Egg"})

        _add_lang_keys([f"entity.{ns}.{target_id}", f"item.{ns}.{egg_id}"])

        # Generate ready-to-paste Rust starter code (species + auto-mapped AI Goals + Model + Animation!)
        rust_snippet = generate_rust_pack_blueprint(mod_cfg, repo_root, blueprint, [target_id])

    # --- BLOCK ---
    elif kind == "block":
        jblk = (blueprint.get("blocks") or {}).get(target_id, {}) if blueprint else {}
        bpath = hdir / "data" / ns / "horizon" / "block" / f"{target_id}.json"
        if not bpath.is_file():
            doc = {"template": "minecraft:stone", "properties": {k: v for k, v in jblk.items() if v is not None}}
            _write_json(bpath, doc, dry_run)
            changes.append({"file": bpath.relative_to(repo_root).as_posix(), "change": "Tạo block JSON từ Java properties"})
        _copy_if_exists(f"assets/{ns}/blockstates/{target_id}.json", hdir / "assets" / ns / "blockstates" / f"{target_id}.json", "Copy blockstate")
        _copy_if_exists(f"assets/{ns}/models/block/{target_id}.json", hdir / "assets" / ns / "models" / "block" / f"{target_id}.json", "Copy block model")
        _copy_if_exists(f"assets/{ns}/models/item/{target_id}.json", hdir / "assets" / ns / "models" / "item" / f"{target_id}.json", "Copy block item model")
        _copy_if_exists(f"assets/{ns}/textures/block/{target_id}.png", hdir / "assets" / ns / "textures" / "block" / f"{target_id}.png", "Copy block PNG")
        idef = hdir / "assets" / ns / "items" / f"{target_id}.json"
        if not idef.is_file():
            _write_json(idef, {"model": {"type": "minecraft:model", "model": f"{ns}:item/{target_id}"}}, dry_run)
            changes.append({"file": idef.relative_to(repo_root).as_posix(), "change": "Tạo 26.3 item def"})
        for lt in (f"data/{ns}/loot_tables/blocks/{target_id}.json", f"data/{ns}/loot_table/blocks/{target_id}.json"):
            if _copy_if_exists(lt, hdir / "data" / ns / "loot_table" / "blocks" / f"{target_id}.json", "Copy block loot_table"):
                break
        for rec in (f"data/{ns}/recipes/{target_id}.json", f"data/{ns}/recipe/{target_id}.json"):
            if _copy_if_exists(rec, hdir / "data" / ns / "recipe" / f"{target_id}.json", "Copy recipe"):
                break
        _add_lang_keys([f"block.{ns}.{target_id}"])

    # --- ITEM ---
    elif kind == "item":
        ji = (blueprint.get("items") or {}).get(target_id, {}) if blueprint else {}
        jf = (blueprint.get("food_items") or {}).get(target_id) if blueprint else None
        ipath = hdir / "data" / ns / "horizon" / "item" / f"{target_id}.json"
        if not ipath.is_file():
            doc: dict[str, Any] = {"template": "minecraft:stick"}
            if ji.get("rarity") and ji["rarity"] != "common":
                doc["rarity"] = ji["rarity"]
            comps: dict[str, Any] = {}
            if ji.get("durability"):
                comps["minecraft:max_damage"] = ji["durability"]
            if ji.get("max_stack_size"):
                comps["minecraft:max_stack_size"] = ji["max_stack_size"]
            if jf:
                comps["minecraft:food"] = {"nutrition": jf["nutrition"], "saturation": jf["saturation"]}
            if comps:
                doc["components"] = comps
            _write_json(ipath, doc, dry_run)
            changes.append({"file": ipath.relative_to(repo_root).as_posix(), "change": "Tạo item JSON từ Java properties"})
        _copy_if_exists(f"assets/{ns}/models/item/{target_id}.json", hdir / "assets" / ns / "models" / "item" / f"{target_id}.json", "Copy item model")
        got_item_png = _copy_if_exists(f"assets/{ns}/textures/item/{target_id}.png", hdir / "assets" / ns / "textures" / "item" / f"{target_id}.png", "Copy item PNG")
        omelet_item_applied = False
        if not got_item_png and (target_id.endswith("_spawn_egg") or target_id.startswith("spawn_egg_")):
            mob_k = re.sub(r"^spawn_egg_|_spawn_egg$", "", target_id)
            omelet_item_applied = _apply_omelet_spawn_egg(hdir, repo_root, ns, mob_k, target_id, dry_run, changes)
        idef = hdir / "assets" / ns / "items" / f"{target_id}.json"
        if not idef.is_file() and not omelet_item_applied:
            _write_json(idef, {"model": {"type": "minecraft:model", "model": f"{ns}:item/{target_id}"}}, dry_run)
            changes.append({"file": idef.relative_to(repo_root).as_posix(), "change": "Tạo 26.3 item def"})
        for rec in (f"data/{ns}/recipes/{target_id}.json", f"data/{ns}/recipe/{target_id}.json"):
            if _copy_if_exists(rec, hdir / "data" / ns / "recipe" / f"{target_id}.json", "Copy recipe"):
                break
        _add_lang_keys([f"item.{ns}.{target_id}"])

    # --- EFFECT ---
    elif kind == "effect":
        je = (blueprint.get("mob_effects") or {}).get(target_id, {}) if blueprint else {}
        epath = hdir / "data" / ns / "horizon" / "mob_effect" / f"{target_id}.json"
        if not epath.is_file():
            col = (je["color"] & 0xFFFFFF) if isinstance(je.get("color"), int) else 0x808080
            cat = je.get("category") if je.get("category") not in (None, "unknown") else "neutral"
            _write_json(epath, {"category": cat, "color": col}, dry_run)
            changes.append({"file": epath.relative_to(repo_root).as_posix(), "change": f"Tạo mob_effect JSON ({cat}, color={col})"})
        _copy_if_exists(f"assets/{ns}/textures/mob_effect/{target_id}.png", hdir / "assets" / ns / "textures" / "mob_effect" / f"{target_id}.png", "Copy effect PNG")
        _add_lang_keys([f"effect.{ns}.{target_id}"])

    return {
        "ok": True,
        "kind": kind,
        "target_id": target_id,
        "dry_run": dry_run,
        "count": len(changes),
        "changes": changes,
        "rust_snippet": rust_snippet,
    }


# ---------------------------------------------------------------------------
# 3. Context-Aware Smart AI Fix / Port Brief Generator
# ---------------------------------------------------------------------------

def _read_snippet(repo_root: Path, location: str, radius: int = 14) -> str:
    if not location:
        return ""
    if ":" in location and location.rsplit(":", 1)[1].isdigit():
        rel, ln_s = location.rsplit(":", 1)
        lineno = int(ln_s)
    else:
        rel, lineno = location, 0
    fp = repo_root / rel
    if not fp.is_file():
        return ""
    try:
        lines = fp.read_text("utf-8", errors="replace").splitlines()
    except Exception:
        return ""
    if lineno > 0:
        lo = max(1, lineno - radius)
        hi = min(len(lines), lineno + radius)
        body = "\n".join(f"{i:5d}: {lines[i-1]}" for i in range(lo, hi + 1))
        return f"```rust\n// {rel}:{lo}-{hi}\n{body}\n```"
    return ""


def build_smart_ai_brief(
    mod_cfg: dict[str, Any],
    repo_root: Path,
    blueprint: dict[str, Any] | None,
    scan_report: dict[str, Any] | None,
    target_type: str,
    target_id: str,
) -> str:
    """Build a razor-focused AI prompt with exact Rust code context + Java source reference."""
    mod_name = mod_cfg.get("display_name", mod_cfg["id"])
    ns = (mod_cfg.get("namespaces") or [mod_cfg["id"]])[0]
    out: list[str] = []

    if target_type in ("check", "category") and scan_report:
        checks = scan_report.get("checks") or []
        if target_type == "check":
            selected = [c for c in checks if c["id"] == target_id]
        else:
            selected = [c for c in checks if c["status"] in ("fail", "warn") and (target_id == "all" or c["category"] == target_id)]
        out.append(f"# AI Fix Brief — {mod_name} (`{target_type}:{target_id}`)")
        out.append(f"Mục tiêu: Sửa dứt điểm {len(selected)} lỗi sau theo đúng chuẩn bản Java 1:1 (không sửa lan sang phần khác).\n")
        for idx, c in enumerate(selected[:15], 1):
            out.append(f"## {idx}. [{c['status'].upper()}] {c['title']}")
            if c.get("location"):
                out.append(f"- **File**: `{c['location']}`")
            if c.get("java_val"):
                out.append(f"- **Java chuẩn**: `{c['java_val']}`")
            if c.get("rust_val"):
                out.append(f"- **Rust hiện tại**: `{c['rust_val']}`")
            if c.get("detail"):
                out.append(f"- **Chi tiết**: {c['detail']}")
            if c.get("suggestion"):
                out.append(f"- **Hướng sửa**: {c['suggestion']}")
            snip = _read_snippet(repo_root, c.get("location", ""))
            if snip:
                out.append(snip)
            out.append("")
        return "\n".join(out)

    bp_pil = (blueprint.get("pillars") or {}) if blueprint else {}

    # Pillar Brief (deep backend brief for any of the 12 Universal Pillars!)
    if target_type == "pillar":
        rows = (scan_report.get("pillars") or []) if scan_report else []
        prow = next((r for r in rows if r.get("id") == target_id), None)
        out.append(f"# AI Port Brief (Pillar `{target_id}`) — {mod_name} (`{ns}`)")
        if prow:
            out.append(f"- **Nhóm**: {prow.get('icon', '')} {prow.get('title', target_id)}")
            out.append(f"- **Tiến độ**: {prow.get('have')}/{prow.get('total')} ({prow.get('pct')}%)")
            out.append(f"- **Quy mô Java**: {prow.get('detail', '')}")
            if prow.get("missing"):
                out.append(f"- **Các mục còn thiếu**: `{', '.join(prow['missing'][:20])}`")
        out.append(f"- **Target Horizon dir**: `{mod_cfg.get('horizon_mod_dir') or '(native Rust)'}`")
        out.append(f"- **Target Rust files**: `{', '.join(mod_cfg.get('rust_files') or [])}`\n")
        if target_id == "hooks_mixins":
            mm = bp_pil.get("mixin_map") or []
            if mm:
                out.append("## Bản đồ Mixin móc vào Vanilla Java")
                for mx in mm[:25]:
                    tgts = ", ".join(mx.get("targets") or []) or "?"
                    hks = ", ".join(mx.get("hooks") or []) or "(accessor/shadow)"
                    out.append(f"- `{mx['mixin']}` → **`{tgts}`** · hooks: `{hks}` (`{mx.get('file', '')}`)")
                out.append("")
            evs = bp_pil.get("event_handlers") or []
            if evs:
                out.append("## Event Handlers (`@SubscribeEvent` / Callbacks)")
                for ev in evs[:25]:
                    out.append(f"- `{ev['event']}` ← `{ev['class']}#{ev['method']}` (`{ev.get('file', '')}`)")
                out.append("")
            vhs = bp_pil.get("vanilla_hooks") or []
            if vhs:
                out.append(f"## Vanilla Hooks (Brewing / Dispenser / Trades / Tabs)\n- `{', '.join(vhs[:20])}`\n")
        elif target_id == "plugins_tooltips":
            if bp_pil.get("jei_categories"):
                out.append(f"- **JEI Recipe Categories**: `{', '.join(bp_pil['jei_categories'][:20])}`")
            if bp_pil.get("mod_plugins"):
                out.append(f"- **Mod Plugins (JEI/EMI/REI)**: `{', '.join(bp_pil['mod_plugins'][:20])}`")
            if bp_pil.get("tooltip_hooks"):
                out.append(f"- **Tooltip Hooks**: `{', '.join(bp_pil['tooltip_hooks'][:20])}`")
        elif target_id == "systems_io":
            if bp_pil.get("network_packets"):
                out.append(f"- **Network Packets**: `{', '.join(bp_pil['network_packets'][:25])}`")
            if bp_pil.get("keybinds"):
                out.append(f"- **Keybinds**: `{', '.join(bp_pil['keybinds'][:15])}`")
            if bp_pil.get("commands"):
                out.append(f"- **Commands**: `{', '.join(bp_pil['commands'][:15])}`")
            cfgs = bp_pil.get("config_entries") or []
            if cfgs:
                out.append("## Config Keys & Giá trị mặc định")
                for ce in cfgs[:25]:
                    out.append(f"- `{ce['class']}.{ce['key']}` = `{ce['default']}`")
        elif target_id == "tags_datamaps":
            if bp_pil.get("data_tags"):
                out.append(f"- **Data Tags ({len(bp_pil['data_tags'])})**: `{', '.join(bp_pil['data_tags'][:20])}`")
            if bp_pil.get("data_maps"):
                out.append(f"- **Data Maps**: `{', '.join(bp_pil['data_maps'][:15])}`")
            if bp_pil.get("curios_entities"):
                out.append(f"- **Curios Entities**: `{', '.join(bp_pil['curios_entities'][:15])}`")
            if bp_pil.get("special_data"):
                out.append(f"- **Special Data**: `{', '.join(bp_pil['special_data'][:15])}`")
        elif target_id == "mob_ai_parity":
            mprofs = bp_pil.get("mob_profiles") or {}
            out.append("## Danh sách Mob đã port còn thiếu AI Goals (Java ↔ Rust)")
            for meid, mp in sorted(mprofs.items()):
                if mp.get("has_rust_ai") and mp.get("ai_total_count", 0) > mp.get("ai_ported_count", 0):
                    miss_g = [x["goal"] for x in (mp.get("ai_parity") or []) if not x["ported"]]
                    out.append(f"- `{meid}` ({mp['ai_ported_count']}/{mp['ai_total_count']}): thiếu `{', '.join(miss_g)}`")
        elif target_id == "shader_vfx":
            vfx_list = bp_pil.get("shader_vfx") or []
            out.append("## Danh sách Shader, Post-Process, Ánh sáng động & VFX (Java ↔ Horizon)")
            for vx in vfx_list:
                st = vx.get("rust_status") or "missing"
                badge = {"pass": "✅ ĐÃ CÓ", "partial": "🟡 MỚI MỘT PHẦN", "missing": "❌ CHƯA CÓ"}.get(st, st)
                out.append(f"- [{badge}] {vx.get('icon', '✨')} **{vx.get('kind_label')}** — `{vx.get('class')}` (target: `{vx.get('target')}`)")
                out.append(f"  - Java API: `{vx.get('api')}`" + (f" · params: `{vx.get('params')}`" if vx.get("params") else ""))
                if vx.get("rust_note"):
                    out.append(f"  - Hiện trạng Horizon: {vx['rust_note']}")
                if st != "pass" and vx.get("horizon_hint"):
                    out.append(f"  - Gợi ý kỹ thuật Horizon: {vx['horizon_hint']}")
            out.append("")
            out.append("### Tài liệu & Đường ống sẵn có trong Horizon")
            out.append("- Dynamic Colored Lights (GPU ready): `crates/horizon-client-render/src/dynamic_light.rs`, `crates/horizon-client/src/game/modding/native_visuals.rs`")
            out.append("- Post-Process Chains & HDR rules: `crates/horizon-client-render/src/post_chain.rs`, `docs/hdr-passes.md`")
            out.append("- Model Emissive / Dynamic Glow Alpha: `crates/horizon-client/src/mobs/citadel.rs`")
        out.append("\nHãy đối chiếu mã nguồn Java tương ứng trong `.local/` và port chuẩn 1:1 sang Horizon Rust / JSON 26.3.")
        return "\n".join(out)

    # Focused Single Shader/VFX Item Brief (`type=vfx`)
    if target_type == "vfx":
        vfx_list = bp_pil.get("shader_vfx") or []
        vx = next((x for x in vfx_list if x.get("id") == target_id or x.get("class") == target_id), None)
        out.append(f"# AI Shader & VFX Port Brief — `{target_id}` ({mod_name})")
        out.append(f"- **Target Rust files**: `{', '.join(mod_cfg.get('rust_files') or [])}`")
        if vx:
            out.append(f"- **Loại hiệu ứng**: {vx.get('icon', '✨')} {vx.get('kind_label')}")
            out.append(f"- **Java Class / File**: `{vx.get('class')}` (`{vx.get('file')}`)")
            out.append(f"- **Target**: `{vx.get('target')}`")
            out.append(f"- **Java API**: `{vx.get('api')}`" + (f" · params: `{vx.get('params')}`" if vx.get("params") else ""))
            out.append(f"- **Hiện trạng Horizon**: `{vx.get('rust_status')}` — {vx.get('rust_note')}")
            out.append(f"- **Gợi ý kỹ thuật Horizon**: {vx.get('horizon_hint')}")
        out.append("\nHãy bung đúng mã Java/bytecode của class trên trong `.local/` và port chuẩn 1:1 sang Horizon Rust / WGSL (tuân thủ `docs/hdr-passes.md` nếu là pass hậu kỳ).")
        return "\n".join(out)

    # Focused Missing-AI-Goals Brief for a single Mob (`type=mob_ai`)
    if target_type == "mob_ai":
        mprofs = bp_pil.get("mob_profiles") or {}
        prof = mprofs.get(target_id) or next((v for k, v in mprofs.items() if k.replace("_", "") == target_id.replace("_", "")), None)
        out.append(f"# AI Parity Brief — Port đủ AI Goals cho `{ns}:{target_id}` ({mod_name})")
        out.append(f"- **Target Rust files**: `{', '.join(mod_cfg.get('rust_files') or [])}`")
        if prof:
            out.append(f"- **Java Class**: `{prof.get('class', '')}`")
            out.append(f"- **Tiến độ AI hiện tại**: `{prof.get('ai_ported_count', 0)}/{prof.get('ai_total_count', 0)}` ({prof.get('ai_pct', 0)}%)")
            if prof.get("rust_ai_goals"):
                out.append(f"- **Rust Goals đã đăng ký**: `{', '.join(prof['rust_ai_goals'])}`")
            ok_g = [f"{x['goal']} (-> {x['match']})" for x in (prof.get("ai_parity") or []) if x["ported"]]
            miss_g = [x["goal"] for x in (prof.get("ai_parity") or []) if not x["ported"]]
            if ok_g:
                out.append(f"- **✅ Đã khớp**: {', '.join(ok_g)}")
            if miss_g:
                out.append(f"- **⬜ CÒN THIẾU (cần bổ sung vào Rust)**: `{', '.join(miss_g)}`")
            if prof.get("food_items"):
                out.append(f"- **Food / Tame (`isFood`)**: `{', '.join(prof['food_items'])}`")
            if prof.get("sounds"):
                out.append(f"- **Sounds**: `{prof['sounds']}`")
        jpath_s = mod_cfg.get("java_path")
        jpath = (Path(jpath_s) if Path(jpath_s).is_absolute() else (repo_root / jpath_s)) if jpath_s else None
        if jpath and jpath.is_dir() and prof and prof.get("class"):
            hits = list(jpath.rglob(f"{prof['class']}.java"))
            if hits:
                src = hits[0].read_text("utf-8", errors="replace")
                m_rg = re.search(r"void\s+registerGoals\s*\([^)]*\)\s*\{[\s\S]{1,3500}?\n    \}", src)
                if m_rg:
                    out.append(f"\n## Java `registerGoals()` (`{hits[0].name}`)")
                    out.append("```java\n" + m_rg.group(0) + "\n```")
        out.append("\nHãy bổ sung đúng các AI Goal còn thiếu ở trên vào `register_goals*` / `ai_step*` (giữ chuẩn 1:1 với bản Java, không phá các Goal đã có).")
        return "\n".join(out)

    # Single Mixin Brief
    if target_type == "mixin":
        mm = bp_pil.get("mixin_map") or []
        mx = next((m for m in mm if m.get("mixin") == target_id), None)
        out.append(f"# AI Mixin Port Brief — `{target_id}` ({mod_name})")
        if mx:
            out.append(f"- **Vanilla Target**: `{', '.join(mx.get('targets') or [])}`")
            out.append(f"- **Hook Methods**: `{', '.join(mx.get('hooks') or [])}`")
            out.append(f"- **Java File**: `{mx.get('file', '')}`")
        out.append(f"- **Target Rust files**: `{', '.join(mod_cfg.get('rust_files') or [])}`\n")
        jpath_s = mod_cfg.get("java_path")
        jpath = (Path(jpath_s) if Path(jpath_s).is_absolute() else (repo_root / jpath_s)) if jpath_s else None
        if jpath and mx and mx.get("file"):
            fp = jpath / mx["file"]
            if fp.is_file():
                out.append("```java\n" + "\n".join(fp.read_text("utf-8", errors="replace").splitlines()[:110]) + "\n```")
        return "\n".join(out)

    # Content Port Brief (entity / block / item / effect)
    out.append(f"# AI Port Brief — Port `{target_type}:{ns}:{target_id}` cho {mod_name}")
    out.append(f"Hãy port đầy đủ `{ns}:{target_id}` sang Horizon 26.3 (1:1 với Java).\n")
    jpath_s = mod_cfg.get("java_path")
    jpath = (Path(jpath_s) if Path(jpath_s).is_absolute() else (repo_root / jpath_s)) if jpath_s else None

    if target_type == "entity":
        jent = (blueprint.get("entities") or {}).get(target_id, {}) if blueprint else {}
        hb = (blueprint.get("entity_hitboxes") or {}).get(target_id) if blueprint else None
        canims = (blueprint.get("citadel_animations") or {}).get(target_id, {}) if blueprint else {}
        ctimings = (blueprint.get("citadel_timings") or {}).get(target_id, {}) if blueprint else {}
        eb = (blueprint.get("entity_behaviors") or {}).get(target_id, {}) if blueprint else {}
        mprofs = bp_pil.get("mob_profiles") or {}
        prof = mprofs.get(target_id) or next((v for k, v in mprofs.items() if k.replace("_", "") == target_id.replace("_", "")), None)
        out.append("## Thông số Java đã trích xuất")
        if jent.get("stats"):
            out.append(f"- **Attributes**: `{jent['stats']}`")
        if hb:
            out.append(f"- **Hitbox**: `width={hb[0]}, height={hb[1]}`")
        if eb:
            out.append(f"- **Capabilities**: `{eb}`")
        if prof:
            if prof.get("class"):
                out.append(f"- **Java Class**: `{prof['class']}`")
            if prof.get("ai_goals"):
                out.append(f"- **AI Goals ({prof.get('ai_goal_count', len(prof['ai_goals']))})**: `{', '.join(prof['ai_goals'])}`")
            if prof.get("food_items"):
                out.append(f"- **Food / Tame (`isFood`)**: `{', '.join(prof['food_items'])}`")
            if prof.get("sounds"):
                out.append(f"- **Sounds**: `{prof['sounds']}`")
            if prof.get("render_layers"):
                out.append(f"- **Render Layers**: `{', '.join(prof['render_layers'])}`")
            if prof.get("spawns"):
                out.append(f"- **Natural Spawns**: `{prof['spawns']}`")
        if canims:
            out.append(f"- **Citadel Animations**: `{canims}`")
        if ctimings:
            out.append(f"- **Animation Fire Ticks**: `{ctimings}`")
        out.append(f"- **Target Rust files**: `{', '.join(mod_cfg.get('rust_files') or [])}`\n")

        # Include auto-transpiled Citadel model if available
        mdl = load_unified_model3d(mod_cfg, repo_root, target_id, blueprint)
        if mdl and mdl.get("rust_code"):
            out.append("## Model 3D Rust đã dịch tự động từ Java")
            out.append(f"```rust\n{mdl['rust_code']}\n```\n")

        # Attach concise Java Entity class excerpt if source exists
        if jpath and jpath.is_dir():
            pascal = "".join(w.capitalize() for w in target_id.split("_"))
            for pat in (f"Entity{pascal}.java", f"{pascal}Entity.java"):
                hits = list(jpath.rglob(pat))
                if hits:
                    src = hits[0].read_text("utf-8", errors="replace")
                    out.append(f"## Java Reference (`{hits[0].name}` — 120 dòng đầu)")
                    out.append("```java\n" + "\n".join(src.splitlines()[:120]) + "\n```\n")
                    break
    else:
        out.append(f"- Target Horizon dir: `{mod_cfg.get('horizon_mod_dir', '')}`")
        out.append(f"- Target Rust files: `{', '.join(mod_cfg.get('rust_files') or [])}`")
    return "\n".join(out)


# ---------------------------------------------------------------------------
# 4. Rust Pack Blueprint Generator + Batch Port + Unified Batch AI Brief (v9.0)
# ---------------------------------------------------------------------------

_JAVA_TO_RUST_GOAL: tuple[tuple[str, str, bool, int], ...] = (
    ("float", "Float", False, 0),
    ("swim", "Float", False, 0),
    ("sitwhenorderedto", "CitadelSit", False, 1),
    ("sit", "CitadelSit", False, 1),
    ("panic", "Panic::new(1.4)", False, 1),
    ("leapattarget", "LeapAtTarget::new(0.4)", False, 2),
    ("meleeattack", "MeleeAttack::new(1.2, true)", False, 2),
    ("avoidentity", "AvoidEntity::new(8.0, 1.3)", False, 3),
    ("breed", "Breed::new(1.0)", False, 3),
    ("tempt", "Tempt::new(1.1)", False, 4),
    ("followowner", "FollowOwner::new(1.1, 10.0, 2.0)", False, 4),
    ("followparent", "FollowParent::new(1.1)", False, 5),
    ("randomswimming", "RandomSwim::new(1.0)", False, 6),
    ("stroll", "Stroll::new(1.0)", False, 6),
    ("wander", "Stroll::new(1.0)", False, 6),
    ("lookatplayer", "LookAtPlayer::new(8.0)", False, 7),
    ("randomlookaround", "RandomLookAround", False, 8),
    ("ownerhurtbytarget", "OwnerHurtByTarget", True, 1),
    ("ownerhurttarget", "OwnerHurtTarget", True, 2),
    ("hurtbytarget", "HurtByTarget", True, 3),
    ("nearestattackabletarget", "NearestPlayerTarget", True, 4),
    ("nonetametarget", "NearestPlayerTarget", True, 4),
)


def _map_java_goal_to_rust(goal_name: str, fallback_prio: int) -> tuple[int, str]:
    low = re.sub(r"[^a-z0-9]", "", goal_name.lower())
    for key, rust_expr, is_target, canon_prio in _JAVA_TO_RUST_GOAL:
        if key in low:
            fn = "g.add_target" if is_target else "g.add"
            sort_k = (100 if is_target else 0) + canon_prio
            return sort_k, f"            {fn}({canon_prio}, {rust_expr}); // Java: {goal_name}"
    return 50 + fallback_prio, f"            // TODO(custom Java goal): {goal_name}"


def generate_rust_pack_blueprint(
    mod_cfg: dict[str, Any],
    repo_root: Path,
    blueprint: dict[str, Any] | None,
    entity_ids: list[str],
) -> str:
    """Generate a ready-to-drop Rust Pack bundle (species + register_goals + models + anims)."""
    eids = [e for e in dict.fromkeys(entity_ids) if e][:15]
    if not eids:
        return ""
    ns = (mod_cfg.get("namespaces") or [mod_cfg["id"]])[0]
    bp_pil = (blueprint.get("pillars") or {}) if blueprint else {}
    mprofs = bp_pil.get("mob_profiles") or {}
    hitboxes = (blueprint.get("entity_hitboxes") or {}) if blueprint else {}
    canims_all = (blueprint.get("citadel_animations") or {}) if blueprint else {}
    j_ents = (blueprint.get("entities") or {}) if blueprint else {}

    lines: list[str] = [
        f"// ==========================================================================",
        f"// Horizon Mod Port Studio v9.0 — Rust Pack Blueprint ({len(eids)} mob, ns=`{ns}`)",
        f"// ==========================================================================",
        "",
        "// === 1. Đăng ký vào `species.rs` ===",
    ]
    for eid in eids:
        pascal = "".join(w.capitalize() for w in eid.split("_"))
        hb = hitboxes.get(eid)
        hb_str = f"width: {hb[0]}, height: {hb[1]}" if hb else "width: 0.9, height: 0.9"
        stats = (j_ents.get(eid) or {}).get("stats") or {}
        hp = stats.get("max_health", 20.0)
        lines.append(
            f'// Species::{pascal} => ("{ns}:{eid}", "{ns}:textures/entity/{eid}.png", {hb_str}, hp: {hp}),'
        )

    lines.extend([
        "",
        f"// === 2. Đăng ký AI Goals tự map 1:1 từ Java (`register_goals_{ns}`) ===",
        f"pub fn register_goals_{ns}_pack(species: Species, g: &mut GoalSet) {{",
        "    match species {",
    ])
    for eid in eids:
        pascal = "".join(w.capitalize() for w in eid.split("_"))
        prof = mprofs.get(eid) or next((v for k, v in mprofs.items() if k.replace("_", "") == eid.replace("_", "")), None)
        goals = (prof.get("ai_goals") or []) if prof else []
        lines.append(f"        Species::{pascal} => {{")
        if goals:
            mapped = [_map_java_goal_to_rust(gn, idx) for idx, gn in enumerate(goals)]
            mapped.sort(key=lambda x: x[0])
            for _, code_ln in mapped:
                lines.append(code_ln)
        else:
            lines.append("            g.add(0, Float);")
            lines.append("            g.add(1, Stroll::new(1.0));")
            lines.append("            g.add(2, LookAtPlayer::new(8.0));")
        lines.append("        }")
    lines.extend(["        _ => {}", "    }", "}"])

    # Section 3: Auto-transpiled Citadel 3D Model Builders
    model_blocks: list[str] = []
    anim_blocks: list[str] = []
    for eid in eids:
        mdl = load_unified_model3d(mod_cfg, repo_root, eid, blueprint)
        if mdl and mdl.get("rust_code"):
            model_blocks.append(mdl["rust_code"])
        canims = canims_all.get(eid) or {}
        vis_b = (mdl.get("visibility_bones") or []) if mdl else []
        ap = [f"fn anim_{eid}(m: &Mob, s: &State, p: &mut Poses) {{"]
        for vb in vis_b:
            ap.append(f'    p.visible("{vb}", true); // TODO: điều kiện showModel chuẩn Java')
        if canims:
            ap.append("    // Java Citadel Animation.create durations:")
            for aname, ainfo in sorted(canims.items()):
                ap.append(f"    // - {aname}: {ainfo['duration_ticks']} ticks")
        ap.append('    face_target(p, s.y_rot, s.x_rot, 1.0, &["head"]);')
        ap.append("}")
        anim_blocks.append("\n".join(ap))

    if model_blocks:
        lines.extend(["", f"// === 3. Model 3D Rust dịch tự động từ Java ({len(model_blocks)}/{len(eids)} mob) ==="])
        lines.append("\n\n".join(model_blocks))

    lines.extend(["", f"// === 4. Khung hàm Animation (`anim_*`) ({len(anim_blocks)} mob) ==="])
    lines.append("\n\n".join(anim_blocks))
    return "\n".join(lines)


def build_batch_ai_brief(
    mod_cfg: dict[str, Any],
    repo_root: Path,
    blueprint: dict[str, Any] | None,
    items: list[dict[str, str]],
) -> str:
    """Generate a single unified AI Port Brief for a batch of selected entities/blocks/items/effects."""
    mod_name = mod_cfg.get("display_name", mod_cfg["id"])
    ns = (mod_cfg.get("namespaces") or [mod_cfg["id"]])[0]
    bp_pil = (blueprint.get("pillars") or {}) if blueprint else {}
    mprofs = bp_pil.get("mob_profiles") or {}
    j_ents = (blueprint.get("entities") or {}) if blueprint else {}
    hitboxes = (blueprint.get("entity_hitboxes") or {}) if blueprint else {}
    canims_all = (blueprint.get("citadel_animations") or {}) if blueprint else {}
    j_blocks = (blueprint.get("blocks") or {}) if blueprint else {}
    j_items = (blueprint.get("items") or {}) if blueprint else {}
    j_effs = (blueprint.get("mob_effects") or {}) if blueprint else {}

    clean_items = [
        (str(it.get("kind", "")), str(it.get("id", "")))
        for it in (items or [])[:40]
        if str(it.get("kind", "")) in ("entity", "block", "item", "effect") and str(it.get("id", ""))
    ]
    out: list[str] = [
        f"# Batch AI Port Brief — {mod_name} (`{ns}`, {len(clean_items)} mục)",
        f"- **Target Horizon dir**: `{mod_cfg.get('horizon_mod_dir') or '(native Rust)'}`",
        f"- **Target Rust files**: `{', '.join(mod_cfg.get('rust_files') or [])}`",
        "Mục tiêu: Port trọn gói tất cả các mục bên dưới sang Horizon 26.3 chuẩn 1:1 với bản Java (không bỏ sót AI Goal, hitbox, animation hay texture).\n",
    ]
    for idx, (kind, tid) in enumerate(clean_items, 1):
        out.append(f"## {idx}. `{kind}:{ns}:{tid}`")
        if kind == "entity":
            st = (j_ents.get(tid) or {}).get("stats") or {}
            hb = hitboxes.get(tid)
            prof = mprofs.get(tid) or next((v for k, v in mprofs.items() if k.replace("_", "") == tid.replace("_", "")), None)
            if st:
                out.append(f"- **Attributes**: `{st}`")
            if hb:
                out.append(f"- **Hitbox**: `width={hb[0]}, height={hb[1]}`")
            if prof:
                if prof.get("class"):
                    out.append(f"- **Java Class**: `{prof['class']}`")
                if prof.get("ai_goals"):
                    out.append(f"- **AI Goals ({len(prof['ai_goals'])})**: `{', '.join(prof['ai_goals'])}`")
                if prof.get("food_items"):
                    out.append(f"- **Food / Tame**: `{', '.join(prof['food_items'])}`")
                if prof.get("sounds"):
                    out.append(f"- **Sounds**: `{prof['sounds']}`")
                if prof.get("render_layers"):
                    out.append(f"- **Render Layers**: `{', '.join(prof['render_layers'])}`")
            canims = canims_all.get(tid) or {}
            if canims:
                out.append(f"- **Citadel Animations**: `{canims}`")
        elif kind == "block":
            jb = j_blocks.get(tid) or {}
            if jb:
                out.append(f"- **Java Block Properties**: `{jb}`")
        elif kind == "item":
            ji = j_items.get(tid) or {}
            if ji:
                out.append(f"- **Java Item Properties**: `{ji}`")
        elif kind == "effect":
            je = j_effs.get(tid) or {}
            if je:
                out.append(f"- **Java MobEffect**: `{je}`")
        out.append("")
    out.append("Sau khi port xong, chạy `cargo check -p horizon-client` và quét lại trong Horizon Mod Port Studio để xác nhận 0 lỗi Đỏ.")
    return "\n".join(out)


def port_batch_content(
    mod_cfg: dict[str, Any],
    repo_root: Path,
    blueprint: dict[str, Any] | None,
    items: list[dict[str, str]],
    dry_run: bool = True,
) -> dict[str, Any]:
    """Port a batch of items/blocks/effects/entities cleanly with Dry-Run preview & unified Rust Pack Blueprint."""
    if not items:
        return {"ok": False, "error": "Chưa chọn mục nào để port!"}
    all_changes: list[dict[str, str]] = []
    entity_ids: list[str] = []
    ported_count = 0
    for it in items[:80]:
        kind = str(it.get("kind", ""))
        tid = str(it.get("id", ""))
        if kind not in ("entity", "block", "item", "effect") or not tid:
            continue
        res = port_single_content(mod_cfg, repo_root, blueprint, kind, tid, dry_run=dry_run)
        if res.get("ok"):
            ported_count += 1
            if kind == "entity":
                entity_ids.append(tid)
            for ch in res.get("changes") or []:
                all_changes.append({"file": ch["file"], "change": f"[{kind}:{tid}] {ch['change']}"})
    rust_pack = generate_rust_pack_blueprint(mod_cfg, repo_root, blueprint, entity_ids) if entity_ids else ""
    return {
        "ok": True,
        "dry_run": dry_run,
        "items_processed": ported_count,
        "entity_count": len(entity_ids),
        "count": len(all_changes),
        "changes": all_changes[:250],
        "truncated": len(all_changes) > 250,
        "rust_snippet": rust_pack,
    }


# ---------------------------------------------------------------------------
# 4b. 1-Click `vi_vn.json` Localization Workbench (v9.0)
# ---------------------------------------------------------------------------

def inspect_vi_vn_gaps(
    mod_cfg: dict[str, Any],
    repo_root: Path,
    blueprint: dict[str, Any] | None,
) -> dict[str, Any]:
    """Inspect `en_us.json` vs `vi_vn.json` in Horizon AND check if the Java mod already ships `vi_vn.json`."""
    hdir_s = mod_cfg.get("horizon_mod_dir")
    namespaces = mod_cfg.get("namespaces") or (blueprint.get("namespaces") if blueprint else []) or [mod_cfg["id"]]
    primary_ns = namespaces[0]
    jpath_s = mod_cfg.get("java_path")
    jpath = (Path(jpath_s) if Path(jpath_s).is_absolute() else (repo_root / jpath_s)) if jpath_s else None

    en_map: dict[str, str] = {}
    vi_map: dict[str, str] = {}
    java_vi_map: dict[str, str] = {}

    if hdir_s:
        hdir = repo_root / hdir_s
        for ns in namespaces:
            en_f = hdir / "assets" / ns / "lang" / "en_us.json"
            vi_f = hdir / "assets" / ns / "lang" / "vi_vn.json"
            d_en = _read_json(en_f) if en_f.is_file() else None
            d_vi = _read_json(vi_f) if vi_f.is_file() else None
            if isinstance(d_en, dict):
                for k, v in d_en.items():
                    if isinstance(v, str):
                        en_map[k] = v
            if isinstance(d_vi, dict):
                for k, v in d_vi.items():
                    if isinstance(v, str) and v.strip():
                        vi_map[k] = v
    if not en_map and blueprint and isinstance(blueprint.get("java_lang_en"), dict):
        en_map = {k: v for k, v in blueprint["java_lang_en"].items() if isinstance(v, str)}

    if jpath and jpath.exists():
        for ns in namespaces:
            raw_jvi = _read_java_resource(jpath, f"assets/{ns}/lang/vi_vn.json")
            if raw_jvi:
                try:
                    d_jvi = json.loads(raw_jvi.decode("utf-8-sig"))
                    if isinstance(d_jvi, dict):
                        for k, v in d_jvi.items():
                            if isinstance(v, str) and v.strip():
                                java_vi_map[k] = v
                except Exception:
                    pass

    missing: list[dict[str, str]] = []
    java_vi_avail = 0
    for k, en_val in sorted(en_map.items()):
        if k not in vi_map or not vi_map[k].strip():
            jvi_val = java_vi_map.get(k, "")
            if jvi_val:
                java_vi_avail += 1
            missing.append({"key": k, "en": en_val, "java_vi": jvi_val})

    total = len(en_map)
    have = total - len(missing)
    pct = round(100.0 * have / total, 1) if total else 100.0
    vi_rel = f"{hdir_s}/assets/{primary_ns}/lang/vi_vn.json" if hdir_s else f"assets/{primary_ns}/lang/vi_vn.json"
    return {
        "ok": True,
        "mod_id": mod_cfg["id"],
        "ns": primary_ns,
        "vi_file": vi_rel,
        "en_count": total,
        "vi_count": have,
        "missing_count": len(missing),
        "pct": pct,
        "java_vi_available": java_vi_avail,
        "missing_preview": missing[:100],
        "truncated": len(missing) > 100,
    }


def build_vi_vn_brief(
    mod_cfg: dict[str, Any],
    repo_root: Path,
    blueprint: dict[str, Any] | None,
    limit: int = 120,
) -> str:
    """Build a compact copy-paste AI translation brief for untranslated `en_us.json` keys."""
    info = inspect_vi_vn_gaps(mod_cfg, repo_root, blueprint)
    mod_name = mod_cfg.get("display_name", mod_cfg["id"])
    missing = info.get("missing_preview") or []
    # Re-read full missing list up to `limit` if truncated
    if limit > 100 and info.get("truncated"):
        hdir_s = mod_cfg.get("horizon_mod_dir")
        namespaces = mod_cfg.get("namespaces") or [info["ns"]]
        en_map: dict[str, str] = {}
        vi_map: dict[str, str] = {}
        if hdir_s:
            hdir = repo_root / hdir_s
            for ns in namespaces:
                d_en = _read_json(hdir / "assets" / ns / "lang" / "en_us.json")
                d_vi = _read_json(hdir / "assets" / ns / "lang" / "vi_vn.json")
                if isinstance(d_en, dict):
                    en_map.update({k: v for k, v in d_en.items() if isinstance(v, str)})
                if isinstance(d_vi, dict):
                    vi_map.update({k: v for k, v in d_vi.items() if isinstance(v, str) and v.strip()})
        missing = [{"key": k, "en": v} for k, v in sorted(en_map.items()) if k not in vi_map][:limit]
    else:
        missing = missing[:limit]

    if not missing:
        return f"# Việt hóa {mod_name}\n✅ Đã dịch đủ 100% ({info['vi_count']}/{info['en_count']} keys) trong `{info['vi_file']}`!"

    batch_obj = {m["key"]: m["en"] for m in missing}
    lines = [
        f"# AI Localization Brief — Việt hóa `{mod_name}` (`{info['vi_file']}`)",
        f"- **Hiện tại**: {info['vi_count']}/{info['en_count']} keys ({info['pct']}%), còn thiếu **{info['missing_count']}** keys.",
        f"- **Yêu cầu**: Dịch tự nhiên sang tiếng Việt phong cách Minecraft chuẩn, giữ nguyên format placeholder (`%s`, `%1$s`, `§a`...), chỉ gộp thêm vào `{info['vi_file']}` (không xóa key cũ, không chạy `lang_coverage.py --mark-reviewed`).",
        "",
        f"## Danh sách {len(batch_obj)} key chưa có trong `vi_vn.json`:",
        "```json",
        json.dumps(batch_obj, indent=2, ensure_ascii=False),
        "```",
    ]
    return "\n".join(lines)


# ---------------------------------------------------------------------------
# 5. Inline Rust / Java Source Inspector (click `file:line` or `Xem Java`)
# ---------------------------------------------------------------------------

def inspect_source_code(
    mod_cfg: dict[str, Any],
    repo_root: Path,
    mode: str,
    target: str,
) -> dict[str, Any]:
    """Safely read Rust code around `file:line` OR locate and return Java source class for an entity/block/item/effect."""
    root_res = repo_root.resolve()

    if mode == "rust":
        loc = target.strip()
        lineno = 0
        if ":" in loc and loc.rsplit(":", 1)[1].isdigit():
            rel, ln_s = loc.rsplit(":", 1)
            lineno = int(ln_s)
        else:
            rel = loc
        clean = rel.replace("\\", "/").lstrip("/")
        if ".." in clean.split("/"):
            return {"ok": False, "error": "Invalid path"}
        fp = (root_res / clean).resolve()
        if not str(fp).startswith(str(root_res)) or not fp.is_file():
            return {"ok": False, "error": f"Không thấy file: {clean}"}
        lines = fp.read_text("utf-8", errors="replace").splitlines()
        if lineno > 0:
            lo = max(1, lineno - 35)
            hi = min(len(lines), lineno + 45)
        else:
            lo, hi = 1, min(len(lines), 160)
        numbered = [
            {"no": i, "text": lines[i - 1], "hl": (i == lineno)}
            for i in range(lo, hi + 1)
        ]
        return {
            "ok": True,
            "mode": "rust",
            "title": f"{clean}" + (f":{lineno}" if lineno else ""),
            "file": clean,
            "highlight_line": lineno,
            "lines": numbered,
            "total_lines": len(lines),
        }

    if mode == "java":
        jpath_s = mod_cfg.get("java_path")
        if not jpath_s:
            return {"ok": False, "error": "Mod chưa cấu hình đường dẫn Java"}
        jpath = Path(jpath_s) if Path(jpath_s).is_absolute() else (repo_root / jpath_s)
        if not jpath.exists():
            return {"ok": False, "error": f"Không thấy đường dẫn Java: {jpath_s}"}
        kind, tid = target.split(":", 1) if ":" in target else ("class", target)
        pascal = "".join(w.capitalize() for w in tid.split("_"))
        comp = tid.replace("_", "").lower()

        if jpath.is_dir():
            # Search for matching .java source files
            cands: list[tuple[int, Path]] = []
            for jf in jpath.rglob("*.java"):
                st = jf.stem
                stl = st.lower()
                if kind == "class" and (st == tid or stl == tid.lower()):
                    cands.append((100, jf))
                elif kind == "entity" and stl in (f"entity{comp}", f"{comp}entity", comp):
                    cands.append((100, jf))
                elif kind == "block" and stl in (f"block{comp}", f"{comp}block", comp):
                    cands.append((100, jf))
                elif kind == "item" and stl in (f"item{comp}", f"{comp}item", comp):
                    cands.append((100, jf))
                elif kind == "effect" and stl in (f"effect{comp}", f"{comp}effect", f"{comp}mobeffect", comp):
                    cands.append((100, jf))
                elif comp and len(comp) >= 4 and comp in stl:
                    cands.append((50, jf))
            cands.sort(key=lambda x: (-x[0], len(x[1].stem)))
            if cands:
                best = cands[0][1]
                lines = best.read_text("utf-8", errors="replace").splitlines()
                cap = min(len(lines), 260)
                return {
                    "ok": True,
                    "mode": "java",
                    "title": f"{best.name} ({best.relative_to(jpath).as_posix()})",
                    "file": best.relative_to(jpath).as_posix(),
                    "highlight_line": 0,
                    "lines": [{"no": i, "text": lines[i - 1], "hl": False} for i in range(1, cap + 1)],
                    "total_lines": len(lines),
                    "truncated": len(lines) > cap,
                }
        return {"ok": False, "error": f"Không tìm thấy file .java cho `{target}` (mod dùng bytecode .jar hoặc tên class khác)"}

    return {"ok": False, "error": f"Unknown mode '{mode}'"}
