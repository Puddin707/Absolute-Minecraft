#!/usr/bin/env python3
"""
Visual asset proxy, Spawn Egg SVG generator, Unified 3D Model + Animation Parser
(AstemirLib, Citadel Model*.java, GeckoLib .geo.json), and Visual Catalog builder
for Horizon Mod Port Studio v5.
"""

from __future__ import annotations

import base64
import hashlib
import json
import re
import struct
import urllib.parse
import zipfile
from pathlib import Path
from typing import Any


_MIME_MAP = {
    ".png": "image/png",
    ".jpg": "image/jpeg",
    ".jpeg": "image/jpeg",
    ".webp": "image/webp",
    ".svg": "image/svg+xml",
    ".ogg": "audio/ogg",
    ".wav": "audio/wav",
    ".json": "application/json; charset=utf-8",
}

_JAVA_RES_SUBDIRS = (
    "",
    "src/main/resources",
    "common/src/main/resources",
    "common/src/generated/resources",
    "Common/src/main/resources",
    "fabric/src/main/resources",
    "neoforge/src/main/resources",
)


def _safe_rel(rel_path: str) -> str | None:
    clean = rel_path.replace("\\", "/").lstrip("/")
    if not clean or ".." in clean.split("/"):
        return None
    return clean


def find_java_resource_roots(java_path: Path) -> list[Path]:
    if not java_path.exists() or java_path.is_file():
        return []
    roots: list[Path] = []
    for sub in _JAVA_RES_SUBDIRS:
        cand = (java_path / sub) if sub else java_path
        if (cand / "assets").is_dir() or (cand / "data").is_dir():
            if cand not in roots:
                roots.append(cand)
    # Handle nested single-folder Gradle wrappers (e.g. waystones-java/Waystones/...)
    if not roots:
        for child in java_path.iterdir():
            if child.is_dir():
                for sub in _JAVA_RES_SUBDIRS:
                    cand = (child / sub) if sub else child
                    if (cand / "assets").is_dir() or (cand / "data").is_dir():
                        if cand not in roots:
                            roots.append(cand)
    return roots


def read_mod_asset(
    mod_cfg: dict[str, Any],
    repo_root: Path,
    source: str,
    rel_asset_path: str,
) -> tuple[bytes, str] | None:
    """Safely read an asset under `assets/<rel_asset_path>` from Horizon, Java, Vanilla, or Modded Omelet pack."""
    clean = _safe_rel(rel_asset_path)
    if not clean:
        return None
    ext = Path(clean).suffix.lower()
    mime = _MIME_MAP.get(ext, "application/octet-stream")

    if source == "omelet":
        raw = read_omelet_asset(repo_root, clean)
        return (raw, mime) if raw is not None else None

    if source == "horizon":
        hdir = mod_cfg.get("horizon_mod_dir")
        if not hdir:
            return None
        base = (repo_root / hdir / "assets").resolve()
        target = (base / clean).resolve()
        if not str(target).startswith(str(base)) or not target.is_file():
            return None
        return target.read_bytes(), mime

    if source == "vanilla":
        vbase = (repo_root / ".local" / "horizon-client" / "26.3" / "assets").resolve()
        if not vbase.is_dir():
            return None
        target = (vbase / clean).resolve()
        if not str(target).startswith(str(vbase)) or not target.is_file():
            return None
        return target.read_bytes(), mime

    if source == "java":
        jpath_s = mod_cfg.get("java_path")
        if not jpath_s:
            return None
        jpath = Path(jpath_s)
        if not jpath.is_absolute():
            jpath = repo_root / jpath
        if not jpath.exists():
            return None
        if jpath.is_file() and jpath.suffix.lower() in (".jar", ".zip"):
            zkey = f"assets/{clean}"
            try:
                with zipfile.ZipFile(jpath, "r") as zf:
                    if zkey in zf.namelist():
                        return zf.read(zkey), mime
            except Exception:
                return None
            return None
        for rr in find_java_resource_roots(jpath):
            base = (rr / "assets").resolve()
            target = (base / clean).resolve()
            if str(target).startswith(str(base)) and target.is_file():
                return target.read_bytes(), mime
    return None


_OMELET_CACHE: dict[str, tuple[tuple[tuple[str, float, int], ...], dict[str, Any]]] = {}


def _discover_omelet_sources(repo_root: Path) -> list[Path]:
    """Find user-dropped Modded Omelet / spawn-egg resource packs inside `.local/` (zips or folders)."""
    local_dir = repo_root / ".local"
    if not local_dir.is_dir():
        return []
    found: list[tuple[int, Path]] = []
    seen: set[Path] = set()

    def _add(prio: int, p: Path) -> None:
        rp = p.resolve()
        if rp not in seen and p.exists():
            seen.add(rp)
            found.append((prio, p))

    # 1. Direct `.local/*omelet*` (.zip or extracted dir)
    for child in sorted(local_dir.iterdir()):
        low = child.name.lower()
        if "omelet" in low and (child.is_dir() or child.suffix.lower() == ".zip"):
            _add(0, child)

    # 2. `.local/resourcepacks/*` (any .zip or dir; omelet prioritized)
    rp_dir = local_dir / "resourcepacks"
    if rp_dir.is_dir():
        for child in sorted(rp_dir.iterdir()):
            if child.is_dir() or child.suffix.lower() == ".zip":
                _add(1 if "omelet" in child.name.lower() else 2, child)

    # 3. `.local/spawn_eggs/` loose directory
    se_dir = local_dir / "spawn_eggs"
    if se_dir.is_dir():
        _add(3, se_dir)

    found.sort(key=lambda x: (x[0], x[1].name.lower()))
    return [p for _, p in found]


def _parse_omelet_png_path(raw_rel: str) -> tuple[str, str, str] | None:
    """Parse a PNG path inside a resource pack into `(namespace, mob_id, clean_rel)` if it looks like a spawn egg."""
    norm = raw_rel.replace("\\", "/").lstrip("/")
    if not norm.lower().endswith(".png"):
        return None
    # Strip optional outer wrapper folder before `assets/`
    idx = norm.lower().find("assets/")
    if idx >= 0:
        under_assets = norm[idx + len("assets/"):]
        parts = under_assets.split("/")
        if len(parts) < 3:
            return None
        ns = parts[0].lower()
        tail = "/".join(parts[1:]).lower()
        stem = Path(parts[-1]).stem.lower()
        # Skip OptiFine/ETF emissive overlay masks (`*_e.png`, `*_emissive.png`, `*_glow.png`)
        if stem.endswith(("_e", "_emissive", "_glow", "_overlay")):
            return None
        # Handle centralized omelet layouts: `assets/modded_omelet/textures/item/<mod_ns>/<mob>.png`
        if ns in ("modded_omelet", "omelet", "minecraft") and len(parts) >= 5 and parts[1].lower() == "textures":
            sub_ns = parts[3].lower()
            if sub_ns not in ("item", "items", "spawn_eggs", "spawn_egg", "egg", "eggs"):
                ns = sub_ns
        is_egg_path = (
            "spawn_egg" in stem
            or stem.startswith("spawn_")
            or stem.endswith("_egg")
            or "/spawn_egg" in tail
            or "/egg/" in tail
            or ns in ("modded_omelet", "omelet")
        )
        if not is_egg_path:
            return None
        mob_id = re.sub(r"^spawn_egg_|_spawn_egg$|^spawn_|^egg_|_egg$", "", stem).strip("_")
        if not mob_id:
            return None
        return ns, mob_id, under_assets

    # Loose `.local/spawn_eggs/[<ns>/]<mob>_spawn_egg.png`
    parts = norm.split("/")
    stem = Path(parts[-1]).stem.lower()
    mob_id = re.sub(r"^spawn_egg_|_spawn_egg$|^egg_|_egg$", "", stem).strip("_")
    if not mob_id:
        return None
    ns = parts[0].lower() if len(parts) >= 2 else ""
    return ns, mob_id, norm


def _get_omelet_index(repo_root: Path) -> dict[str, Any]:
    """Return cached spawn-egg index across all Modded Omelet packs in `.local/` (auto-refreshes on file change)."""
    sources = _discover_omelet_sources(repo_root)
    fp_list: list[tuple[str, float, int]] = []
    for src in sources:
        try:
            st = src.stat()
            fp_list.append((str(src), st.st_mtime, st.st_size))
        except OSError:
            continue
    fp = tuple(fp_list)
    ck = str(repo_root.resolve())
    cached = _OMELET_CACHE.get(ck)
    if cached and cached[0] == fp:
        return cached[1]

    by_ns_mob: dict[tuple[str, str], tuple[Path, str, str]] = {}
    by_mob: dict[str, tuple[Path, str, str]] = {}
    by_rel: dict[str, tuple[Path, str]] = {}
    packs: list[str] = []

    def _register(pack: Path, inner: str, ns: str, mob_id: str, clean_rel: str) -> None:
        # Stable asset key prefixed with pack index so multiple packs never collide
        akey = f"{pack.name}/{clean_rel}"
        by_rel.setdefault(akey, (pack, inner))
        if ns:
            by_ns_mob.setdefault((ns, mob_id), (pack, inner, akey))
            by_ns_mob.setdefault((ns, mob_id.replace("_", "")), (pack, inner, akey))
        by_mob.setdefault(mob_id, (pack, inner, akey))

    for src in sources:
        before = len(by_rel)
        if src.is_file() and src.suffix.lower() == ".zip":
            try:
                with zipfile.ZipFile(src, "r") as zf:
                    for zn in sorted(zf.namelist()):
                        if zn.endswith("/"):
                            continue
                        parsed = _parse_omelet_png_path(zn)
                        if parsed:
                            ns, mob_id, clean_rel = parsed
                            _register(src, zn, ns, mob_id, clean_rel)
            except Exception:
                continue
        elif src.is_dir():
            for pf in sorted(src.rglob("*.png")):
                rel_s = pf.relative_to(src).as_posix()
                parsed = _parse_omelet_png_path(rel_s)
                if parsed:
                    ns, mob_id, clean_rel = parsed
                    _register(src, rel_s, ns, mob_id, clean_rel)
        if len(by_rel) > before:
            packs.append(src.name)

    idx_obj = {
        "packs": packs,
        "egg_count": len(by_rel),
        "by_ns_mob": by_ns_mob,
        "by_mob": by_mob,
        "by_rel": by_rel,
    }
    _OMELET_CACHE[ck] = (fp, idx_obj)
    return idx_obj


def get_omelet_status(repo_root: Path) -> dict[str, Any]:
    idx = _get_omelet_index(repo_root)
    return {
        "found": idx["egg_count"] > 0,
        "packs": idx["packs"],
        "egg_count": idx["egg_count"],
    }


def _read_from_omelet_entry(pack: Path, inner: str) -> bytes | None:
    try:
        if pack.is_file() and pack.suffix.lower() == ".zip":
            with zipfile.ZipFile(pack, "r") as zf:
                return zf.read(inner)
        if pack.is_dir():
            fp = (pack / inner).resolve()
            if str(fp).startswith(str(pack.resolve())) and fp.is_file():
                return fp.read_bytes()
    except Exception:
        return None
    return None


def read_omelet_asset(repo_root: Path, akey: str) -> bytes | None:
    idx = _get_omelet_index(repo_root)
    ent = idx["by_rel"].get(akey)
    if not ent:
        return None
    return _read_from_omelet_entry(ent[0], ent[1])


def find_omelet_spawn_egg(
    repo_root: Path,
    namespace: str,
    entity_id: str,
    with_bytes: bool = True,
) -> dict[str, Any] | None:
    """Locate a matching spawn egg PNG from a local Modded Omelet / resource pack in `.local/`."""
    idx = _get_omelet_index(repo_root)
    if not idx["egg_count"]:
        return None
    ns_l = (namespace or "").lower()
    eid_l = (entity_id or "").lower()
    ent = (
        idx["by_ns_mob"].get((ns_l, eid_l))
        or idx["by_ns_mob"].get((ns_l, eid_l.replace("_", "")))
        or idx["by_mob"].get(eid_l)
    )
    if not ent:
        return None
    pack, inner, akey = ent
    raw = _read_from_omelet_entry(pack, inner) if with_bytes else b""
    if with_bytes and not raw:
        return None
    return {
        "pack": pack.name,
        "inner": inner,
        "asset_key": akey,
        "bytes": raw,
    }


def _darken_hex(hex_col: str, factor: float = 0.72) -> str:
    h = hex_col.lstrip("#")
    if len(h) != 6:
        return "#334155"
    r = max(0, min(255, int(int(h[0:2], 16) * factor)))
    g = max(0, min(255, int(int(h[2:4], 16) * factor)))
    b = max(0, min(255, int(int(h[4:6], 16) * factor)))
    return f"#{r:02x}{g:02x}{b:02x}"


def _lighten_hex(hex_col: str, factor: float = 1.25) -> str:
    h = hex_col.lstrip("#")
    if len(h) != 6:
        return "#e2e8f0"
    r = max(0, min(255, int(int(h[0:2], 16) * factor + 18)))
    g = max(0, min(255, int(int(h[2:4], 16) * factor + 18)))
    b = max(0, min(255, int(int(h[4:6], 16) * factor + 18)))
    return f"#{r:02x}{g:02x}{b:02x}"


def render_spawn_egg_svg(primary: str = "#64748b", secondary: str = "#cbd5e1") -> bytes:
    """Crisp 16x16 pixelated Minecraft-style Spawn Egg SVG tinted with Java primary/secondary colors."""
    c1 = primary if re.match(r"^#[0-9a-fA-F]{6}$", primary or "") else "#64748b"
    c2 = secondary if re.match(r"^#[0-9a-fA-F]{6}$", secondary or "") else "#cbd5e1"
    outline = _darken_hex(c1, 0.38)
    shade = _darken_hex(c1, 0.78)
    hi = _lighten_hex(c1, 1.18)
    spot_hi = _lighten_hex(c2, 1.12)
    # 16x16 pixel grid for iconic Minecraft spawn egg silhouette
    rows = [
        "................",
        "......OOOO......",
        ".....O1HH1O.....",
        "....O1H1121O....",
        "....O111221O....",
        "...O1221111SO...",
        "...O1221111SO...",
        "..O11112211SSO..",
        "..O11112211SSO..",
        "..O11211112SSO..",
        "..O12211122SSO..",
        "..O1111111SSSO..",
        "...O11221SSSO...",
        "...OSS11SSSSO...",
        "....OSSSSSSO....",
        ".....OOOOOO.....",
    ]
    pal = {"O": outline, "1": c1, "S": shade, "H": hi, "2": c2, "3": spot_hi}
    rects: list[str] = []
    for y, row in enumerate(rows):
        for x, ch in enumerate(row):
            col = pal.get(ch)
            if col:
                rects.append(f'<rect x="{x}" y="{y}" width="1" height="1" fill="{col}"/>')
    svg = (
        '<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 16 16" '
        'width="32" height="32" shape-rendering="crispEdges">'
        + "".join(rects)
        + "</svg>"
    )
    return svg.encode("utf-8")


# ---------------------------------------------------------------------------
# Unified 3D Model & Animation Parsers (AstemirLib / GeckoLib / Citadel)
# ---------------------------------------------------------------------------

# Known conditional equipment/VFX bones that are hidden by default on wild/unsaddled mobs
# (mirrors Horizon's `astemir.rs::hide_state_bones` and Citadel `showModel = false` defaults).
_DEFAULT_HIDDEN_EQUIP_RE = re.compile(
    r"^(?:vfx|bone3|saddle(?:_.*)?|harness(?:_.*)?|storages?|storage\d+|gold_spear\d+|"
    r"bandage(?:_.*)?|snaffle(?:_.*)?|bridle(?:_.*)?|reins?(?:_.*)?|halter(?:_.*)?|"
    r"chest_(?:left|right)|chest[lr]|stirrup[a-z0-9_]*|noseband|helmet|"
    r"[a-z0-9_]*armor[a-z0-9_]*|hood(?:_tie)?|maracas?(?:_.*)?|fedora|sombrero|"
    r"frontier_cap|collar(?:_.*)?|leash(?:_.*)?|rope(?:_.*)?)$",
    re.I,
)


def _infer_default_hidden_bones(
    bones: list[dict[str, Any]],
    vis_bones: list[str] | None = None,
) -> list[str]:
    """Compute bones that should start hidden in the 3D viewer (visible=false or conditional equipment)."""
    vis_set = set(vis_bones or [])
    hidden: list[str] = []
    seen: set[str] = set()
    for b in bones:
        name = str(b.get("name") or "")
        if not name or name in seen:
            continue
        is_explicit_hidden = b.get("visible") is False
        is_equip = bool(_DEFAULT_HIDDEN_EQUIP_RE.match(name))
        # Also hide Java-conditional bones whose name clearly denotes optional equipment/gear
        is_vis_equip = (name in vis_set) and bool(
            re.search(r"(?:saddle|spear|harness|storage|bandage|snaffle|bridle|rein|halter|hood|chest|hat|cap|maraca|collar|armor|vfx|leash|rope)", name, re.I)
        )
        if is_explicit_hidden or is_equip or is_vis_equip:
            seen.add(name)
            hidden.append(name)
    return hidden


def _astemir_json_to_unified(jdoc: dict[str, Any]) -> dict[str, Any]:
    """Normalize AstemirLib entity model JSON into our WebGL1 viewer schema (Y-up Blockbench pixels)."""
    tex_w = int(jdoc.get("texture_width") or 64)
    tex_h = int(jdoc.get("texture_height") or 64)
    bones_out: list[dict[str, Any]] = []
    for b in jdoc.get("bones") or []:
        if not isinstance(b, dict) or not b.get("name"):
            continue
        piv = b.get("pivot") or [0.0, 0.0, 0.0]
        rot = b.get("rotation") or [0.0, 0.0, 0.0]
        cubes_out: list[dict[str, Any]] = []
        for c in b.get("cubes") or []:
            if not isinstance(c, dict):
                continue
            orig = c.get("origin") or [0.0, 0.0, 0.0]
            size = c.get("size") or [0.0, 0.0, 0.0]
            inflate = float(c.get("inflate") or 0.0)
            c_rot = c.get("rotation")
            c_piv = c.get("pivot")
            faces_raw = c.get("faces") if isinstance(c.get("faces"), dict) else None
            uv_box = c.get("uv") if isinstance(c.get("uv"), list) else None
            faces_out: dict[str, Any] = {}
            if faces_raw:
                for fn in ("north", "south", "east", "west", "up", "down"):
                    fobj = faces_raw.get(fn)
                    if isinstance(fobj, dict) and isinstance(fobj.get("uv"), list) and len(fobj["uv"]) == 4:
                        if fobj.get("texture") is None and "texture" in fobj:
                            continue
                        if fobj["uv"] == [0, 0, 0, 0]:
                            continue
                        faces_out[fn] = {
                            "uv": [float(v) for v in fobj["uv"]],
                            "rot": float(fobj.get("rotation") or 0.0),
                        }
            cubes_out.append({
                "origin": [float(v) for v in orig],
                "size": [float(v) for v in size],
                "inflate": inflate,
                "mirror": bool(c.get("mirror", False)),
                "rotation": [float(v) for v in c_rot] if isinstance(c_rot, list) and len(c_rot) == 3 else None,
                "pivot": [float(v) for v in c_piv] if isinstance(c_piv, list) and len(c_piv) == 3 else None,
                "faces": faces_out if faces_out else None,
                "uv": [float(uv_box[0]), float(uv_box[1])] if uv_box and len(uv_box) >= 2 else None,
                "visible": c.get("visible", True) is not False,
            })
        bones_out.append({
            "name": str(b["name"]),
            "parent": b.get("parent"),
            "pivot": [float(v) for v in piv],
            "rotation": [float(v) for v in rot],
            "scale": [1.0, 1.0, 1.0],
            "visible": b.get("visible", True) is not False,
            "cubes": cubes_out,
        })

    def _extract_vec3(raw: Any) -> list[Any] | None:
        if isinstance(raw, dict):
            raw = raw.get("vector") or raw.get("post") or raw.get("pre")
        if isinstance(raw, list) and len(raw) >= 3:
            return raw[:3]
        return None

    def _clean_anim_bones(raw_bones: Any) -> dict[str, Any]:
        out_b: dict[str, Any] = {}
        if not isinstance(raw_bones, dict):
            return out_b
        for bn, tr in raw_bones.items():
            if not isinstance(tr, dict):
                continue
            nt: dict[str, list[dict[str, Any]]] = {}
            for chan in ("rotation", "position", "scale"):
                kfs_raw = tr.get(chan)
                if not isinstance(kfs_raw, list):
                    continue
                clean_kfs: list[dict[str, Any]] = []
                for kf in kfs_raw:
                    if not isinstance(kf, dict):
                        continue
                    t = float(kf.get("time") or 0.0)
                    v_val = _extract_vec3(kf.get("value"))
                    v_pre = _extract_vec3(kf.get("pre"))
                    v_post = _extract_vec3(kf.get("post"))
                    post_v = v_post or v_val or v_pre
                    pre_v = v_pre or v_val or v_post
                    if post_v is not None:
                        entry: dict[str, Any] = {"time": t, "value": post_v}
                        if pre_v is not None and pre_v != post_v:
                            entry["pre"] = pre_v
                        interp = str(kf.get("interpolation") or "").lower()
                        if interp in ("catmullrom", "catmull_rom"):
                            entry["interp"] = "catmullrom"
                        elif interp == "step":
                            entry["interp"] = "step"
                        clean_kfs.append(entry)
                if clean_kfs:
                    clean_kfs.sort(key=lambda x: x["time"])
                    nt[chan] = clean_kfs
            # Preserve AstemirLib `showing` visibility keyframes if present
            show_raw = tr.get("showing")
            if isinstance(show_raw, list) and show_raw:
                show_kfs: list[dict[str, Any]] = []
                for kf in show_raw:
                    if isinstance(kf, dict) and "value" in kf:
                        show_kfs.append({"time": float(kf.get("time") or 0.0), "value": kf.get("value")})
                if show_kfs:
                    show_kfs.sort(key=lambda x: x["time"])
                    nt["showing"] = show_kfs
            if nt:
                out_b[str(bn)] = nt
        return out_b

    anims_out: dict[str, Any] = {}
    anims_raw = jdoc.get("animations")
    if isinstance(anims_raw, list):
        for a in anims_raw:
            if isinstance(a, dict) and isinstance(a.get("name"), str):
                anims_out[a["name"]] = {
                    "length": float(a.get("length") or 0.0),
                    "loop": str(a.get("loop") or "once"),
                    "bones": _clean_anim_bones(a.get("bones")),
                }
    elif isinstance(anims_raw, dict):
        for aname, ad in anims_raw.items():
            if isinstance(ad, dict):
                anims_out[aname] = {
                    "length": float(ad.get("length") or ad.get("animation_length") or 0.0),
                    "loop": str(ad.get("loop") or "once"),
                    "bones": _clean_anim_bones(ad.get("bones")),
                }
    return {
        "coord_mode": "blockbench",
        "tex_w": tex_w,
        "tex_h": tex_h,
        "bones": bones_out,
        "animations": anims_out,
    }


def _geckolib_to_unified(gdoc: dict[str, Any], adoc: dict[str, Any] | None = None) -> dict[str, Any]:
    """Convert Bedrock/GeckoLib .geo.json (+ optional .animation.json) into unified format."""
    geoms = gdoc.get("minecraft:geometry") if isinstance(gdoc.get("minecraft:geometry"), list) else []
    g0 = geoms[0] if geoms and isinstance(geoms[0], dict) else {}
    desc = g0.get("description") if isinstance(g0.get("description"), dict) else {}
    tex_w = int(desc.get("texture_width") or 64)
    tex_h = int(desc.get("texture_height") or 64)
    bones_out: list[dict[str, Any]] = []
    for b in g0.get("bones") or []:
        if not isinstance(b, dict) or not b.get("name"):
            continue
        piv = b.get("pivot") or [0.0, 0.0, 0.0]
        rot = b.get("rotation") or [0.0, 0.0, 0.0]
        cubes_out: list[dict[str, Any]] = []
        for c in b.get("cubes") or []:
            if not isinstance(c, dict):
                continue
            orig = c.get("origin") or [0.0, 0.0, 0.0]
            size = c.get("size") or [0.0, 0.0, 0.0]
            uv_raw = c.get("uv")
            uv_box = uv_raw if isinstance(uv_raw, list) and len(uv_raw) >= 2 else None
            faces_out = None
            if isinstance(uv_raw, dict):
                faces_out = {}
                for fn, fd in uv_raw.items():
                    if isinstance(fd, dict) and isinstance(fd.get("uv"), list) and isinstance(fd.get("uv_size"), list):
                        u, v = float(fd["uv"][0]), float(fd["uv"][1])
                        us, vs = float(fd["uv_size"][0]), float(fd["uv_size"][1])
                        faces_out[fn] = {"uv": [u, v, u + us, v + vs], "rot": 0.0}
            cubes_out.append({
                "origin": [float(v) for v in orig],
                "size": [float(v) for v in size],
                "inflate": float(c.get("inflate") or 0.0),
                "mirror": bool(c.get("mirror", b.get("mirror", False))),
                "rotation": [-float(c["rotation"][0]), -float(c["rotation"][1]), float(c["rotation"][2])] if isinstance(c.get("rotation"), list) and len(c["rotation"]) >= 3 else None,
                "pivot": [float(v) for v in c["pivot"]] if isinstance(c.get("pivot"), list) else None,
                "faces": faces_out,
                "uv": [float(uv_box[0]), float(uv_box[1])] if uv_box else None,
                "visible": True,
            })
        bones_out.append({
            "name": str(b["name"]),
            "parent": b.get("parent"),
            "pivot": [float(v) for v in piv],
            "rotation": [-float(rot[0]), -float(rot[1]), float(rot[2])] if len(rot) >= 3 else [0.0, 0.0, 0.0],
            "scale": [1.0, 1.0, 1.0],
            "visible": True,
            "cubes": cubes_out,
        })

    anims_out: dict[str, Any] = {}
    if isinstance(adoc, dict) and isinstance(adoc.get("animations"), dict):
        for aname, ad in adoc["animations"].items():
            if not isinstance(ad, dict):
                continue
            norm_bones: dict[str, Any] = {}
            for bname, btrack in (ad.get("bones") or {}).items():
                if not isinstance(btrack, dict):
                    continue
                nb: dict[str, list[dict[str, Any]]] = {}
                for chan in ("rotation", "position", "scale"):
                    raw_ch = btrack.get(chan)
                    kfs: list[dict[str, Any]] = []
                    def _geo_vec(v_raw: list[Any]) -> list[Any]:
                        if chan == "rotation" and len(v_raw) >= 3:
                            # Bedrock/GeckoLib animations negate X and Y relative to right-handed Blockbench Y-up
                            return [
                                -float(v_raw[0]) if isinstance(v_raw[0], (int, float)) else f"-({v_raw[0]})",
                                -float(v_raw[1]) if isinstance(v_raw[1], (int, float)) else f"-({v_raw[1]})",
                                v_raw[2],
                            ]
                        return v_raw[:3]
                    if isinstance(raw_ch, dict):
                        for t_str, val in sorted(raw_ch.items(), key=lambda kv: float(kv[0]) if re.match(r"^-?[0-9.]+$", str(kv[0])) else 0.0):
                            try:
                                t = float(t_str)
                            except ValueError:
                                continue
                            if isinstance(val, dict):
                                post_v = val.get("post") if "post" in val else val.get("vector")
                                pre_v = val.get("pre")
                                vec = post_v if isinstance(post_v, list) else pre_v
                                if isinstance(vec, list) and len(vec) >= 3:
                                    entry: dict[str, Any] = {"time": t, "value": _geo_vec(vec[:3])}
                                    if isinstance(pre_v, list) and len(pre_v) >= 3:
                                        entry["pre"] = _geo_vec(pre_v[:3])
                                    if isinstance(post_v, list) and len(post_v) >= 3:
                                        entry["post"] = _geo_vec(post_v[:3])
                                    if str(val.get("lerp_mode") or "").lower() == "catmullrom":
                                        entry["interp"] = "catmullrom"
                                    kfs.append(entry)
                            elif isinstance(val, list) and len(val) >= 3:
                                kfs.append({"time": t, "value": _geo_vec(val[:3])})
                    elif isinstance(raw_ch, list) and len(raw_ch) >= 3:
                        kfs.append({"time": 0.0, "value": _geo_vec(raw_ch[:3])})
                    if kfs:
                        nb[chan] = kfs
                if nb:
                    norm_bones[bname] = nb
            anims_out[aname] = {
                "length": float(ad.get("animation_length") or 0.0),
                "loop": "loop" if ad.get("loop") is True or ad.get("loop") == "loop" else "once",
                "bones": norm_bones,
            }

    return {
        "coord_mode": "blockbench",
        "tex_w": tex_w,
        "tex_h": tex_h,
        "bones": bones_out,
        "animations": anims_out,
    }


def _strip_comments_fast(src: str) -> str:
    return re.sub(r'"(?:\\.|[^"\\])*"|//[^\n]*|/\*.*?\*/', lambda m: m.group(0) if m.group(0).startswith('"') else " ", src, flags=re.S)


def parse_citadel_java_model(java_src: str) -> dict[str, Any] | None:
    """Parse Citadel AdvancedEntityModel / AdvancedModelBox Java class into unified 3D model JSON.

    Converts Mojang Y-down bone hierarchy into Y-up Blockbench coordinates so the same
    WebGL1 renderer draws AstemirLib, GeckoLib, and ALL Citadel Alex's Mobs models!
    """
    code = _strip_comments_fast(java_src)
    # Split off constructor / static setup before setupAnim/renderToBuffer/animate so
    # dynamic per-tick assignments (e.g. ModelKangaroo neck.setPos / ModelUnderminerDwarf rotateAngle)
    # never clobber the model's true rest pose!
    ctor_code = re.split(r"\bpublic\s+void\s+(?:setupAnim|renderToBuffer|animate)\b", code, maxsplit=1)[0]

    m_tw = re.search(r"\btexWidth\s*=\s*(\d+)", ctor_code) or re.search(r"\btexWidth\s*=\s*(\d+)", code)
    m_th = re.search(r"\btexHeight\s*=\s*(\d+)", ctor_code) or re.search(r"\btexHeight\s*=\s*(\d+)", code)
    tex_w = int(m_tw.group(1)) if m_tw else 64
    tex_h = int(m_th.group(1)) if m_th else 64

    # 1. Discover declared AdvancedModelBox bones (preserving declaration order, disambiguating duplicate names)
    bone_order: list[str] = []
    bones_raw: dict[str, dict[str, Any]] = {}
    used_names: set[str] = set()
    for m in re.finditer(r"(\w+)\s*=\s*new\s+AdvancedModelBox\s*\(\s*this(?:\s*,\s*\"([^\"]+)\")?\s*\)", ctor_code):
        var_name = m.group(1)
        if var_name not in bones_raw:
            raw_name = m.group(2) or var_name
            uniq_name = raw_name if raw_name not in used_names else (var_name if var_name not in used_names else f"{raw_name}_{len(bone_order)}")
            used_names.add(uniq_name)
            bone_order.append(var_name)
            bones_raw[var_name] = {
                "name": uniq_name,
                "var": var_name,
                "parent": None,
                "pos": [0.0, 0.0, 0.0],
                "rot_rad": [0.0, 0.0, 0.0],
                "scale": [1.0, 1.0, 1.0],
                "boxes": [],
            }
    if not bones_raw:
        return None

    # 2. Rotation points (Mojang Y-down relative to parent; Citadel uses both setRotationPoint and setPos)
    fnum = r"(-?(?:\d+\.?\d*|\.\d+))[fFdD]?"
    for m in re.finditer(rf"\b(\w+)\.(?:setRotationPoint|setPos)\s*\(\s*{fnum}\s*,\s*{fnum}\s*,\s*{fnum}\s*\)", ctor_code):
        bn = m.group(1)
        if bn in bones_raw:
            bones_raw[bn]["pos"] = [float(m.group(2)), float(m.group(3)), float(m.group(4))]

    # 3. Parent-child hierarchy (`parent.addChild(child)`)
    for m in re.finditer(r"\b(\w+)\.addChild\s*\(\s*(\w+)\s*\)", ctor_code):
        p_var, c_var = m.group(1), m.group(2)
        if p_var in bones_raw and c_var in bones_raw and p_var != c_var:
            bones_raw[c_var]["parent"] = p_var

    # 4. Initial static rotations & scales (strictly from constructor!)
    for m in re.finditer(rf"setRotationAngle\s*\(\s*(\w+)\s*,\s*{fnum}\s*,\s*{fnum}\s*,\s*{fnum}\s*\)", ctor_code):
        bn = m.group(1)
        if bn in bones_raw:
            bones_raw[bn]["rot_rad"] = [float(m.group(2)), float(m.group(3)), float(m.group(4))]
    for axis_idx, prop in enumerate(("rotateAngleX", "rotateAngleY", "rotateAngleZ")):
        for m in re.finditer(rf"\b(\w+)\.{prop}\s*=\s*{fnum}", ctor_code):
            bn = m.group(1)
            if bn in bones_raw:
                bones_raw[bn]["rot_rad"][axis_idx] = float(m.group(2))
    for m in re.finditer(rf"\b(\w+)\.setScale\s*\(\s*{fnum}\s*,\s*{fnum}\s*,\s*{fnum}\s*\)", ctor_code):
        bn = m.group(1)
        if bn in bones_raw:
            bones_raw[bn]["scale"] = [float(m.group(2)), float(m.group(3)), float(m.group(4))]

    # 5. Cuboids: `bone.setTextureOffset(u, v).addBox(x, y, z, w, h, d[, inflate_or_var[, mirror]])`
    # Supports negative UV offsets (e.g. ModelBaldEagle hood_tie.setTextureOffset(40, -4))!
    inflate_arg = rf"(?:{fnum}|[a-zA-Z_]\w*(?:\s*[+\-]\s*{fnum})?)"
    box_re = re.compile(
        rf"\b(\w+)\.setTextureOffset\s*\(\s*(-?\d+)\s*,\s*(-?\d+)\s*\)"
        rf"(?:\.(?:setRotationPoint|setPos)\([^)]*\))?"
        rf"\.(?:addBox|setBox)\s*\(\s*{fnum}\s*,\s*{fnum}\s*,\s*{fnum}\s*,\s*{fnum}\s*,\s*{fnum}\s*,\s*{fnum}"
        rf"(?:\s*,\s*{inflate_arg})?(?:\s*,\s*(true|false))?\s*\)"
    )
    for m in box_re.finditer(ctor_code):
        bn = m.group(1)
        if bn not in bones_raw:
            continue
        inf_val = 0.0
        if m.group(10):
            try:
                inf_val = float(m.group(10))
            except ValueError:
                inf_val = 0.0
        bones_raw[bn]["boxes"].append({
            "u": int(m.group(2)),
            "v": int(m.group(3)),
            "x": float(m.group(4)),
            "y": float(m.group(5)),
            "z": float(m.group(6)),
            "w": float(m.group(7)),
            "h": float(m.group(8)),
            "d": float(m.group(9)),
            "inflate": inf_val,
            "mirror": m.group(12) == "true",
        })

    # Visibility bones (`bone.showModel = ...`, mapped to unique bone name)
    raw_vis = set(re.findall(r"\b(?:this\.)?([a-zA-Z][a-zA-Z0-9_]*)\.showModel\s*=", code))
    vis_bones = sorted(bones_raw[v]["name"] if v in bones_raw else v for v in raw_vis)

    # 6. Compute absolute pivots in Mojang Y-down space, then convert cleanly to Y-up Blockbench pixels!
    # In Mojang space, Y=24 is ground and -Y is up -> Y_up = 24 - Y_mojang, X_up = -X_mojang, Z_up = Z_mojang.
    abs_mojang: dict[str, list[float]] = {}

    def _get_abs_pos(vn: str, depth: int = 0) -> list[float]:
        if vn in abs_mojang:
            return abs_mojang[vn]
        if depth > 30:
            return [0.0, 0.0, 0.0]
        b = bones_raw[vn]
        px, py, pz = b["pos"]
        if b["parent"] and b["parent"] in bones_raw:
            pp = _get_abs_pos(b["parent"], depth + 1)
            res = [pp[0] + px, pp[1] + py, pp[2] + pz]
        else:
            res = [px, py, pz]
        abs_mojang[vn] = res
        return res

    rad2deg = 180.0 / 3.141592653589793
    bones_out: list[dict[str, Any]] = []
    for vn in bone_order:
        b = bones_raw[vn]
        ap = _get_abs_pos(vn)
        # Convert Mojang pivot to Y-up world pivot
        piv_up = [-ap[0], 24.0 - ap[1], ap[2]]
        rx, ry, rz = b["rot_rad"]
        rot_deg = [-rx * rad2deg, -ry * rad2deg, rz * rad2deg]
        cubes_out: list[dict[str, Any]] = []
        for bx in b["boxes"]:
            # Box in Mojang relative to bone pivot: [x .. x+w], [y .. y+h], [z .. z+d]
            # Under X_up = -X_m, Y_up = 24 - Y_m, Z_up = Z_m:
            ox = -(ap[0] + bx["x"] + bx["w"])
            oy = 24.0 - (ap[1] + bx["y"] + bx["h"])
            oz = ap[2] + bx["z"]
            cubes_out.append({
                "origin": [round(ox, 4), round(oy, 4), round(oz, 4)],
                "size": [bx["w"], bx["h"], bx["d"]],
                "inflate": bx["inflate"],
                "mirror": bx["mirror"],
                "rotation": None,
                "pivot": None,
                "faces": None,
                "uv": [bx["u"], bx["v"]],
                "visible": True,
            })
        bones_out.append({
            "name": b["name"],
            "var": vn,
            "parent": bones_raw[b["parent"]]["name"] if (b["parent"] and b["parent"] in bones_raw) else None,
            "pivot": [round(v, 4) for v in piv_up],
            "rotation": [round(v, 3) for v in rot_deg],
            "scale": b["scale"],
            "visible": True,
            "cubes": cubes_out,
            # Keep raw Mojang values for Rust code generation!
            "_mojang_pos": b["pos"],
            "_mojang_rot": b["rot_rad"],
            "_mojang_boxes": b["boxes"],
        })

    return {
        "coord_mode": "citadel",
        "tex_w": tex_w,
        "tex_h": tex_h,
        "bones": bones_out,
        "animations": {},
        "visibility_bones": vis_bones,
    }


def parse_mojang_layer_java_model(java_src: str) -> dict[str, Any] | None:
    """Parse Vanilla/NeoForge/Forge `LayerDefinition` + `CubeListBuilder.texOffs().addBox()` Java models.

    Unlocks ALL 3D Armor models (Alex's Mobs `ModelFrontierCap`, `ModelFedora`, `ModelSombrero`,
    `ModelRockyChestplate`, ...), Artifacts Curio & Mimic models, and Relics 3D item models!
    """
    code = _strip_comments_fast(java_src)
    if "CubeListBuilder" not in code or "addBox" not in code:
        return None
    m_ld = re.search(r"LayerDefinition\.create\s*\([^,]+,\s*(\d+)\s*,\s*(\d+)\s*\)", code)
    tex_w = int(m_ld.group(1)) if m_ld else 64
    tex_h = int(m_ld.group(2)) if m_ld else 64

    # Track PartDefinition variable -> bone name (standard HumanoidModel roots have known Mojang Y pivots)
    humanoid_roots: dict[str, list[float]] = {
        "root": [0.0, 0.0, 0.0],
        "head": [0.0, 0.0, 0.0],
        "hat": [0.0, 0.0, 0.0],
        "body": [0.0, 0.0, 0.0],
        "right_arm": [-5.0, 2.0, 0.0],
        "left_arm": [5.0, 2.0, 0.0],
        "right_leg": [-1.9, 12.0, 0.0],
        "left_leg": [1.9, 12.0, 0.0],
    }
    var_to_bone: dict[str, str] = {}
    bones_raw: dict[str, dict[str, Any]] = {}
    bone_order: list[str] = []

    def _ensure_bone(bname: str, parent: str | None = None) -> dict[str, Any]:
        if bname not in bones_raw:
            bone_order.append(bname)
            bones_raw[bname] = {
                "name": bname,
                "parent": parent,
                "pos": list(humanoid_roots.get(bname, [0.0, 0.0, 0.0])),
                "rot_rad": [0.0, 0.0, 0.0],
                "scale": [1.0, 1.0, 1.0],
                "boxes": [],
            }
        return bones_raw[bname]

    # Discover root/getChild variable aliases: `PartDefinition head = partdefinition.getChild("head");`
    for m in re.finditer(r"PartDefinition\s+(\w+)\s*=\s*\w+\.getRoot\s*\(\s*\)", code):
        var_to_bone[m.group(1)] = "root"
        _ensure_bone("root", None)
    for m in re.finditer(r"PartDefinition\s+(\w+)\s*=\s*(\w+)\.getChild\s*\(\s*\"([^\"]+)\"\s*\)", code):
        v, pvar, cname = m.group(1), m.group(2), m.group(3)
        var_to_bone[v] = cname
        _ensure_bone(cname, var_to_bone.get(pvar))

    # Parse every `addOrReplaceChild("name", CubeListBuilder.create()..., PartPose...)` statement!
    fnum = r"(-?(?:\d+\.?\d*|\.\d+))[fFdD]?"
    stmt_re = re.compile(
        r"(?:PartDefinition\s+(\w+)\s*=\s*)?(\w+(?:\.getRoot\s*\(\s*\))?)\.addOrReplaceChild\s*\(\s*\"([^\"]+)\"\s*,([^;]+)\)\s*;",
        re.S,
    )
    for m in stmt_re.finditer(code):
        lhs_var, pvar, bname, body = m.group(1), m.group(2), m.group(3), m.group(4)
        if ".getRoot" in pvar:
            _ensure_bone("root", None)
            parent_name = "root"
        else:
            parent_name = var_to_bone.get(pvar)
        if parent_name == bname:
            parent_name = None
        if lhs_var:
            var_to_bone[lhs_var] = bname
        b = _ensure_bone(bname, parent_name)
        if parent_name and b["parent"] is None:
            b["parent"] = parent_name

        # Pose: PartPose.offsetAndRotation(x,y,z,rx,ry,rz) or PartPose.offset(x,y,z) or PartPose.rotation(rx,ry,rz)
        m_or = re.search(rf"PartPose\.offsetAndRotation\s*\(\s*{fnum}\s*,\s*{fnum}\s*,\s*{fnum}\s*,\s*{fnum}\s*,\s*{fnum}\s*,\s*{fnum}\s*\)", body)
        if m_or:
            b["pos"] = [float(m_or.group(1)), float(m_or.group(2)), float(m_or.group(3))]
            b["rot_rad"] = [float(m_or.group(4)), float(m_or.group(5)), float(m_or.group(6))]
        else:
            m_off = re.search(rf"PartPose\.offset\s*\(\s*{fnum}\s*,\s*{fnum}\s*,\s*{fnum}\s*\)", body)
            if m_off:
                b["pos"] = [float(m_off.group(1)), float(m_off.group(2)), float(m_off.group(3))]
            m_rot = re.search(rf"PartPose\.rotation\s*\(\s*{fnum}\s*,\s*{fnum}\s*,\s*{fnum}\s*\)", body)
            if m_rot:
                b["rot_rad"] = [float(m_rot.group(1)), float(m_rot.group(2)), float(m_rot.group(3))]

        # Walk CubeListBuilder chain sequentially to track texOffs(u, v) and mirror(bool)!
        cur_u, cur_v, cur_mir = 0, 0, False
        tok_re = re.compile(
            rf"\.(texOffs)\s*\(\s*(-?\d+)\s*,\s*(-?\d+)\s*\)"
            rf"|\.(mirror)\s*\(\s*(true|false)?\s*\)"
            rf"|\.(addBox)\s*\(\s*(?:\"[^\"]*\"\s*,\s*)?{fnum}\s*,\s*{fnum}\s*,\s*{fnum}\s*,\s*{fnum}\s*,\s*{fnum}\s*,\s*{fnum}([^)]*)\)"
        )
        for tm in tok_re.finditer(body):
            if tm.group(1) == "texOffs":
                cur_u, cur_v = int(tm.group(2)), int(tm.group(3))
            elif tm.group(4) == "mirror":
                cur_mir = (tm.group(5) != "false")
            elif tm.group(6) == "addBox":
                extra = tm.group(13) or ""
                inf = 0.0
                m_inf = re.search(rf"CubeDeformation\s*\(\s*{fnum}", extra)
                if m_inf:
                    inf = float(m_inf.group(1))
                b["boxes"].append({
                    "u": cur_u, "v": cur_v,
                    "x": float(tm.group(7)), "y": float(tm.group(8)), "z": float(tm.group(9)),
                    "w": float(tm.group(10)), "h": float(tm.group(11)), "d": float(tm.group(12)),
                    "inflate": inf, "mirror": cur_mir,
                })

    total_boxes = sum(len(b["boxes"]) for b in bones_raw.values())
    if total_boxes == 0:
        return None

    abs_mojang: dict[str, list[float]] = {}

    def _get_abs(bn: str, depth: int = 0) -> list[float]:
        if bn in abs_mojang:
            return abs_mojang[bn]
        if depth > 30:
            return [0.0, 0.0, 0.0]
        b = bones_raw[bn]
        px, py, pz = b["pos"]
        if b["parent"] and b["parent"] in bones_raw:
            pp = _get_abs(b["parent"], depth + 1)
            res = [pp[0] + px, pp[1] + py, pp[2] + pz]
        else:
            res = [px, py, pz]
        abs_mojang[bn] = res
        return res

    rad2deg = 180.0 / 3.141592653589793
    bones_out: list[dict[str, Any]] = []
    for bn in bone_order:
        b = bones_raw[bn]
        ap = _get_abs(bn)
        piv_up = [-ap[0], 24.0 - ap[1], ap[2]]
        rx, ry, rz = b["rot_rad"]
        rot_deg = [-rx * rad2deg, -ry * rad2deg, rz * rad2deg]
        cubes_out = []
        for bx in b["boxes"]:
            ox = -(ap[0] + bx["x"] + bx["w"])
            oy = 24.0 - (ap[1] + bx["y"] + bx["h"])
            oz = ap[2] + bx["z"]
            cubes_out.append({
                "origin": [round(ox, 4), round(oy, 4), round(oz, 4)],
                "size": [bx["w"], bx["h"], bx["d"]],
                "inflate": bx["inflate"],
                "mirror": bx["mirror"],
                "rotation": None, "pivot": None, "faces": None,
                "uv": [bx["u"], bx["v"]],
                "visible": True,
            })
        bones_out.append({
            "name": b["name"],
            "parent": b["parent"] if (b["parent"] and b["parent"] in bones_raw) else None,
            "pivot": [round(v, 4) for v in piv_up],
            "rotation": [round(v, 3) for v in rot_deg],
            "scale": b["scale"],
            "visible": True,
            "cubes": cubes_out,
            "_mojang_pos": b["pos"],
            "_mojang_rot": b["rot_rad"],
            "_mojang_boxes": b["boxes"],
        })

    return {
        "coord_mode": "citadel",
        "tex_w": tex_w,
        "tex_h": tex_h,
        "bones": bones_out,
        "animations": {},
        "visibility_bones": [],
    }


def generate_rust_citadel_model_code(parsed_model: dict[str, Any], mob_id: str) -> str:
    """Auto-transpile a parsed Citadel Model*.java into ready-to-paste Rust `build_<mob>_model()` code!"""
    if not parsed_model or parsed_model.get("coord_mode") != "citadel":
        return ""
    tw = parsed_model.get("tex_w", 64)
    th = parsed_model.get("tex_h", 64)
    bones = parsed_model.get("bones") or []
    by_name = {b["name"]: b for b in bones}
    children_map: dict[str | None, list[dict[str, Any]]] = {}
    for b in bones:
        children_map.setdefault(b.get("parent"), []).append(b)

    lines: list[str] = [
        f"// Auto-generated from Java Model class by Horizon Mod Port Studio v5 ({tw}x{th})",
        f"fn build_{mob_id}_model() -> Part {{",
        f"    let (tw, th) = ({tw}.0_f32, {th}.0_f32);",
    ]

    def _emit_bone(b: dict[str, Any], indent: str) -> None:
        vname = re.sub(r"[^a-z0-9_]", "_", b["name"].lower())
        px, py, pz = b.get("_mojang_pos") or [0.0, 0.0, 0.0]
        rx, ry, rz = b.get("_mojang_rot") or [0.0, 0.0, 0.0]
        lines.append(f'{indent}let mut {vname} = Part::new("{b["name"]}", [{px:.3f}, {py:.3f}, {pz:.3f}]);')
        if abs(rx) > 1e-4 or abs(ry) > 1e-4 or abs(rz) > 1e-4:
            lines.append(f"{indent}{vname}.rot = [{rx:.4f}, {ry:.4f}, {rz:.4f}];")
        for bx in b.get("_mojang_boxes") or []:
            lines.append(
                f"{indent}add_box(&mut {vname}, tw, th, ({bx['u']}, {bx['v']}), "
                f"[{bx['x']:.2f}, {bx['y']:.2f}, {bx['z']:.2f}], "
                f"[{bx['w']:.2f}, {bx['h']:.2f}, {bx['d']:.2f}], "
                f"{bx['inflate']:.2f}, {'true' if bx['mirror'] else 'false'});"
            )
        for ch in children_map.get(b["name"], []):
            _emit_bone(ch, indent)
            ch_v = re.sub(r"[^a-z0-9_]", "_", ch["name"].lower())
            lines.append(f"{indent}{vname}.children.push({ch_v});")

    roots = children_map.get(None, [])
    if len(roots) == 1:
        _emit_bone(roots[0], "    ")
        rv = re.sub(r"[^a-z0-9_]", "_", roots[0]["name"].lower())
        lines.append(f"    {rv}")
    else:
        lines.append('    let mut root_wrap = Part::new("root_wrap", [0.0, 0.0, 0.0]);')
        for r in roots:
            _emit_bone(r, "    ")
            rv = re.sub(r"[^a-z0-9_]", "_", r["name"].lower())
            lines.append(f"    root_wrap.children.push({rv});")
        lines.append("    root_wrap")
    lines.append("}")
    return "\n".join(lines)


def _extract_astemirmodel_full(data: bytes) -> tuple[dict[str, Any] | None, dict[str, bytes]]:
    """Decode full JSON + embedded PNG bytes from binary ASTEMIR-MODEL-1 file."""
    if not data.startswith(b"ASTEMIR-MODEL-1"):
        return None, {}
    try:
        off = 15
        ntex = struct.unpack_from("<I", data, off)[0]
        off += 4
        emb_pngs: dict[str, bytes] = {}
        for _ in range(ntex):
            nlen = struct.unpack_from("<I", data, off)[0]
            off += 4
            name = data[off:off + nlen].decode("utf-8", errors="replace")
            off += nlen
            dlen = struct.unpack_from("<I", data, off)[0]
            off += 4
            emb_pngs[name] = data[off:off + dlen]
            off += dlen
        jlen = struct.unpack_from("<I", data, off)[0]
        off += 4
        jdoc = json.loads(data[off:off + jlen].decode("utf-8"))
        return jdoc, emb_pngs
    except Exception:
        return None, {}


_NON_ENTITY_TEX_RE = re.compile(
    r"/(?:equipment|humanoid|humanoid_leggings|armor|item|block|gui|particle|particles|"
    r"portal|painting|colormap|effect|mob_effect|misc|attachable|bucket_content)/",
    re.I,
)
_ENTITY_OVERLAY_SUFFIX_RE = re.compile(
    r"(?:_glow|_eyes|_layer|_overlay|_baby|_saddle|_armor|_sleeping|_angry|_anger|"
    r"_hurt|_dead|_projectile|_nest|_egg|_honey|_snowy|_maraca|_hat|_collar|_spots|"
    r"_stripes|_emissive|_mask|_portal)(?:_\d+)?$",
    re.I,
)


def _read_png_dims_bytes(header: bytes) -> tuple[int, int] | None:
    if len(header) >= 24 and header[:8] == b"\x89PNG\r\n\x1a\n":
        return struct.unpack(">II", header[16:24])
    return None


def _read_png_dims_file(p: Path) -> tuple[int, int] | None:
    try:
        with p.open("rb") as fh:
            return _read_png_dims_bytes(fh.read(24))
    except Exception:
        return None


def _decode_png_rgba(data: bytes) -> tuple[int, int, list[bytearray]] | None:
    """Decode an 8-bit PNG (RGBA/RGB/Gray/Indexed) into RGBA scanlines."""
    import zlib
    if len(data) < 24 or data[:8] != b"\x89PNG\r\n\x1a\n":
        return None
    pos = 8
    w = h = bit_depth = color_type = 0
    plte = b""
    trns = b""
    idat = bytearray()
    while pos + 8 <= len(data):
        clen, ctype = struct.unpack(">I4s", data[pos:pos + 8])
        chunk = data[pos + 8:pos + 8 + clen]
        pos += 12 + clen
        if ctype == b"IHDR":
            w, h, bit_depth, color_type, _, _, interlace = struct.unpack(">IIBBBBB", chunk)
            if bit_depth != 8 or interlace != 0:
                return None
        elif ctype == b"PLTE":
            plte = chunk
        elif ctype == b"tRNS":
            trns = chunk
        elif ctype == b"IDAT":
            idat.extend(chunk)
        elif ctype == b"IEND":
            break
    if not w or not h or not idat:
        return None
    bpp_map = {0: 1, 2: 3, 3: 1, 4: 2, 6: 4}
    bpp = bpp_map.get(color_type)
    if not bpp:
        return None
    raw = zlib.decompress(bytes(idat))
    stride = w * bpp
    prev = bytearray(stride)
    rows: list[bytearray] = []
    idx = 0
    for _ in range(h):
        ftype = raw[idx]
        idx += 1
        cur = bytearray(raw[idx:idx + stride])
        idx += stride
        if ftype == 1:
            for i in range(bpp, stride):
                cur[i] = (cur[i] + cur[i - bpp]) & 0xFF
        elif ftype == 2:
            for i in range(stride):
                cur[i] = (cur[i] + prev[i]) & 0xFF
        elif ftype == 3:
            for i in range(stride):
                a = cur[i - bpp] if i >= bpp else 0
                cur[i] = (cur[i] + ((a + prev[i]) >> 1)) & 0xFF
        elif ftype == 4:
            for i in range(stride):
                a = cur[i - bpp] if i >= bpp else 0
                b = prev[i]
                c = prev[i - bpp] if i >= bpp else 0
                p = a + b - c
                pa, pb, pc = abs(p - a), abs(p - b), abs(p - c)
                pr = a if (pa <= pb and pa <= pc) else (b if pb <= pc else c)
                cur[i] = (cur[i] + pr) & 0xFF
        prev = cur
        rgba = bytearray(w * 4)
        if color_type == 6:
            rgba[:] = cur
        elif color_type == 2:
            for x in range(w):
                rgba[x * 4:x * 4 + 3] = cur[x * 3:x * 3 + 3]
                rgba[x * 4 + 3] = 255
        elif color_type == 4:
            for x in range(w):
                g, a = cur[x * 2], cur[x * 2 + 1]
                rgba[x * 4:x * 4 + 4] = bytes((g, g, g, a))
        elif color_type == 0:
            for x in range(w):
                g = cur[x]
                rgba[x * 4:x * 4 + 4] = bytes((g, g, g, 255))
        elif color_type == 3:
            for x in range(w):
                ci = cur[x]
                r, g, b = plte[ci * 3:ci * 3 + 3] if ci * 3 + 3 <= len(plte) else (0, 0, 0)
                a = trns[ci] if ci < len(trns) else 255
                rgba[x * 4:x * 4 + 4] = bytes((r, g, b, a))
        rows.append(rgba)
    return w, h, rows


def _stack_rgba_pngs_vertical(top_png: bytes, bottom_png: bytes) -> tuple[bytes, int, int] | None:
    """Stack two RGBA PNGs vertically (same width or padded to max width)."""
    import zlib
    t_dec = _decode_png_rgba(top_png)
    b_dec = _decode_png_rgba(bottom_png)
    if not t_dec or not b_dec:
        return None
    tw, th, t_rows = t_dec
    bw, bh, b_rows = b_dec
    w = max(tw, bw)
    h = th + bh
    scan = bytearray()
    for row in t_rows:
        scan.append(0)
        scan.extend(row)
        if tw < w:
            scan.extend(b"\x00" * ((w - tw) * 4))
    for row in b_rows:
        scan.append(0)
        scan.extend(row)
        if bw < w:
            scan.extend(b"\x00" * ((w - bw) * 4))

    def _chunk(ctype: bytes, payload: bytes) -> bytes:
        crc = zlib.crc32(ctype + payload) & 0xFFFFFFFF
        return struct.pack(">I", len(payload)) + ctype + payload + struct.pack(">I", crc)

    ihdr = struct.pack(">IIBBBBB", w, h, 8, 6, 0, 0, 0)
    idat = zlib.compress(bytes(scan), 6)
    out = b"\x89PNG\r\n\x1a\n" + _chunk(b"IHDR", ihdr) + _chunk(b"IDAT", idat) + _chunk(b"IEND", b"")
    return out, w, h


def _find_entity_textures(
    mod_cfg: dict[str, Any],
    repo_root: Path,
    entity_id: str,
    mod_id_enc: str,
    expected_size: tuple[int, int] | None = None,
    is_baby_form: bool = False,
    form_hint: str = "",
) -> list[dict[str, str]]:
    """Find best candidate entity textures (.png) across Horizon first, then Java.

    Excludes player armor (`textures/entity/equipment/humanoid/`), item icons, bucket sprites,
    and portals, separates adult vs baby forms cleanly, and filters out mismatched-dimension
    textures whenever exact-dimension textures exist for the active 3D model!
    """
    namespaces = mod_cfg.get("namespaces") or []
    hits: list[dict[str, str]] = []
    seen_rel: set[str] = set()

    id_low = entity_id.lower()
    base_no_baby = re.sub(r"_baby$", "", id_low)
    hint_low = form_hint.lower().strip()

    # Build match aliases (e.g. `murmur_head` -> `murmur`, `squid_grapple` -> `giant_squid`/`squid`, `centipede_head` -> `centipede`)
    aliases: list[tuple[str, int]] = [(id_low, 0)]
    if base_no_baby != id_low:
        aliases.append((base_no_baby, -8))
    if id_low.endswith(("_head", "_body", "_part", "_adult", "_segment", "_tail", "_neck", "_nest", "_projectile")):
        base = re.sub(r"_(?:head|body|part|adult|segment|tail|neck|nest|projectile)$", "", id_low)
        if base and base not in {a[0] for a in aliases}:
            aliases.append((base, -12))
    if id_low == "squid_grapple":
        aliases.append(("giant_squid", -15))
        aliases.append(("squid", -18))
    elif id_low == "tendon_segment":
        aliases.append(("giant_squid", -15))
    elif id_low == "gust":
        aliases.append(("guster", -5))

    def _score_candidate(rel: str, dims: tuple[int, int] | None, is_horizon: bool) -> int:
        low = "/" + rel.lower()
        if _NON_ENTITY_TEX_RE.search(low):
            return -1000
        if "/textures/entity/" not in low:
            return -1000
        sub_after_entity = low.split("/textures/entity/", 1)[1]
        stem = Path(sub_after_entity).stem
        depth = sub_after_entity.count("/")

        # Strict adult vs baby isolation so baby textures NEVER scramble an adult model!
        tex_is_baby = bool(re.search(r"(?:^|_)baby(?:$|_)", stem))
        if is_baby_form and not tex_is_baby:
            # Allow fallback only with heavy penalty if no dedicated baby PNG exists
            pass
        elif (not is_baby_form) and tex_is_baby and not re.search(r"(?:^|_)baby(?:$|_)", id_low):
            return -1000
        # Exclude nest/projectile textures when viewing the main mob
        if ("_nest" in stem and "nest" not in id_low and hint_low != "nest") or (
            "_projectile" in stem and "projectile" not in id_low and hint_low != "projectile"
        ):
            return -1000

        best_base = 0
        for eid, alias_pen in aliases:
            e_compact = eid.replace("_", "")
            sc = 0
            if sub_after_entity in (f"{eid}.png", f"{e_compact}.png"):
                sc = 125
            elif sub_after_entity in (f"{eid}/{eid}.png", f"{e_compact}/{e_compact}.png"):
                sc = 120
            elif stem == eid or stem == e_compact:
                sc = 105 - depth * 6
            elif f"/{eid}/" in low or f"/{e_compact}/" in low:
                sc = 88 if (eid in stem or "normal" in stem or stem.endswith("_0") or stem.endswith("0")) else 74
            elif stem.startswith(eid + "_") or stem.startswith(e_compact + "_"):
                sc = 82 - depth * 4
            elif re.search(rf"(?:^|[/._]){re.escape(eid)}(?:$|[/._])", sub_after_entity):
                sc = 62 - depth * 4
            if sc > 0:
                best_base = max(best_base, sc + alias_pen)
        if best_base <= 0:
            return 0

        total = best_base + (5 if is_horizon else 0)
        if is_baby_form:
            total += 45 if tex_is_baby else -35
        if hint_low and hint_low in stem:
            total += 32
        # Prefer base living skin over overlay/glow/eyes/sleeping/angry/armor/saddle variants
        if _ENTITY_OVERLAY_SUFFIX_RE.search(stem) and not _ENTITY_OVERLAY_SUFFIX_RE.search(id_low):
            if not (is_baby_form and tex_is_baby and not re.search(r"(?:_glow|_eyes|_overlay)$", stem)):
                total -= 28
        if re.match(r"^(?:armor|saddle)(?:_|\d|$)", stem) and not any(k in id_low for k in ("armor", "saddle")):
            total -= 32
        if stem in ("male", "female", "adult", "default"):
            total += 16
        if "/projectiles/" in low and "projectile" not in id_low:
            total -= 35
        if stem.endswith("_default") or stem.endswith("_wide"):
            total += 15
        elif stem.endswith("_slim"):
            total -= 15

        # Huge accuracy boost when PNG dimensions match model `(tex_w, tex_h)`!
        if expected_size and dims:
            tw, th = expected_size
            pw, ph = dims
            if (pw, ph) == (tw, th):
                total += 50
            elif tw > 0 and th > 0 and pw * th == ph * tw and pw >= tw:
                total += 25  # HD scaled exact aspect ratio
            elif max(tw, th) >= 64 and max(pw, ph) <= 32:
                total -= 80
            elif (pw, ph) != (tw, th):
                total -= 35
        return total

    scored: list[tuple[int, str, str, tuple[int, int] | None]] = []

    # 1. Horizon dir (strictly under textures/entity/)
    hdir_s = mod_cfg.get("horizon_mod_dir")
    if hdir_s:
        hdir = repo_root / hdir_s
        for ns in namespaces:
            edir = hdir / "assets" / ns / "textures" / "entity"
            if edir.is_dir():
                for pf in edir.rglob("*.png"):
                    rel = f"{ns}/textures/entity/{pf.relative_to(edir).as_posix()}"
                    if _NON_ENTITY_TEX_RE.search("/" + rel.lower()):
                        continue
                    dims = _read_png_dims_file(pf)
                    sc = _score_candidate(rel, dims, True)
                    if sc > 0:
                        scored.append((sc, "horizon", rel, dims))

    # 2. Java dir or .jar (strictly under textures/entity/)
    jpath_s = mod_cfg.get("java_path")
    if jpath_s:
        jp = Path(jpath_s) if Path(jpath_s).is_absolute() else (repo_root / jpath_s)
        if jp.is_file() and jp.suffix.lower() in (".jar", ".zip"):
            try:
                with zipfile.ZipFile(jp, "r") as zf:
                    for zn in zf.namelist():
                        if zn.startswith("assets/") and zn.endswith(".png") and "/textures/entity/" in zn:
                            rel = zn[len("assets/"):]
                            if _NON_ENTITY_TEX_RE.search("/" + rel.lower()):
                                continue
                            if _score_candidate(rel, None, False) <= 0:
                                continue
                            try:
                                with zf.open(zn, "r") as zfh:
                                    dims = _read_png_dims_bytes(zfh.read(24))
                            except Exception:
                                dims = None
                            sc = _score_candidate(rel, dims, False)
                            if sc > 0:
                                scored.append((sc, "java", rel, dims))
            except Exception:
                pass
        elif jp.is_dir():
            for rr in find_java_resource_roots(jp):
                for ns in namespaces:
                    edir = rr / "assets" / ns / "textures" / "entity"
                    if edir.is_dir():
                        for pf in edir.rglob("*.png"):
                            rel = f"{ns}/textures/entity/{pf.relative_to(edir).as_posix()}"
                            if _NON_ENTITY_TEX_RE.search("/" + rel.lower()):
                                continue
                            dims = _read_png_dims_file(pf)
                            sc = _score_candidate(rel, dims, False)
                            if sc > 0:
                                scored.append((sc, "java", rel, dims))

    # Strict baby + exact-dimension filter: if exact-dim PNGs exist, NEVER expose mismatched-dim PNGs in dropdown!
    if is_baby_form and scored:
        baby_only = [row for row in scored if re.search(r"(?:^|_)baby(?:$|_)", Path(row[2]).stem.lower())]
        if baby_only:
            scored = baby_only
    if expected_size and scored:
        tw, th = expected_size
        exact = [row for row in scored if row[3] == (tw, th)]
        if exact:
            scored = exact
        else:
            compat = [
                row for row in scored
                if row[3] is None or (tw > 0 and th > 0 and row[3][0] * th == row[3][1] * tw and row[3][0] >= tw)
            ]
            if compat:
                scored = compat

    scored.sort(key=lambda x: (-x[0], x[2]))
    for _, src, rel, dims in scored:
        if rel in seen_rel:
            continue
        seen_rel.add(rel)
        sub_lbl = rel.split("/textures/entity/", 1)[-1]
        dim_lbl = f" ({dims[0]}×{dims[1]})" if dims else ""
        hits.append({
            "label": f"[{src}] {sub_lbl}{dim_lbl}",
            "url": f"/api/asset?mod={mod_id_enc}&src={src}&path={urllib.parse.quote(rel, safe='/')}",
            "w": dims[0] if dims else 0,
            "h": dims[1] if dims else 0,
        })
        if len(hits) >= 12:
            break
    return hits


_CITADEL_FORM_LABELS = {
    "": "Trưởng thành (Mặc định)",
    "adult": "Trưởng thành (Adult)",
    "baby": "Con non (Baby)",
    "depressurized": "Biến thể Giải áp (Depressurized)",
    "small": "Cỡ Nhỏ (Small)",
    "medium": "Cỡ Vừa (Medium)",
    "large": "Cỡ Lớn (Large)",
    "head": "Phần Đầu (Head)",
    "body": "Phần Thân (Body)",
    "neck": "Phần Cổ (Neck)",
    "tail": "Phần Đuôi (Tail)",
    "nest": "Tổ (Nest)",
    "projectile": "Đạn (Projectile)",
}


def _find_gear_textures(
    mod_cfg: dict[str, Any],
    repo_root: Path,
    target_id: str,
    mod_id_enc: str,
    expected_size: tuple[int, int] | None = None,
) -> list[dict[str, str]]:
    """Find 3D armor, attachable, and wearable curio textures under `textures/(armor|attachable|item/model|entity)/`."""
    namespaces = mod_cfg.get("namespaces") or []
    tid = target_id.lower()
    tcomp = tid.replace("_", "")
    scored: list[tuple[int, str, str, tuple[int, int] | None]] = []

    def _scan_dir(base: Path, src: str) -> None:
        for ns in namespaces:
            tdir = base / "assets" / ns / "textures"
            if not tdir.is_dir():
                continue
            for sub in ("armor", "attachable", "item/model", "models/armor", "entity/wearable", "entity"):
                sd = tdir / sub
                if not sd.is_dir():
                    continue
                for pf in sd.rglob("*.png"):
                    rel = f"{ns}/textures/{pf.relative_to(tdir).as_posix()}"
                    stem = pf.stem.lower()
                    scomp = stem.replace("_", "")
                    tid_toks = [t for t in tid.split("_") if len(t) >= 3]
                    stem_toks = [t for t in stem.split("_") if len(t) >= 3]
                    sc = 0
                    if stem == tid or scomp == tcomp:
                        sc = 125
                    elif tid in stem or tcomp in scomp:
                        sc = 98
                    elif len(tid_toks) >= 2 and len(stem_toks) >= 2 and all(
                        any(st.startswith(tt[:4]) or tt.startswith(st[:4]) for st in stem_toks)
                        for tt in tid_toks
                    ):
                        sc = 95
                    elif len(tcomp) >= 5 and len(scomp) >= 5 and scomp in tcomp:
                        sc = 72
                    if sc <= 0:
                        continue
                    dims = _read_png_dims_file(pf)
                    if expected_size and dims:
                        if dims == expected_size:
                            sc += 45
                        elif max(expected_size) >= 32 and max(dims) <= 16:
                            sc -= 60
                    if src == "horizon":
                        sc += 5
                    if sub in ("armor", "attachable", "item/model", "models/armor"):
                        sc += 25
                    if "/equipment/" in rel.lower() and stem != tid:
                        sc -= 30
                    if stem.endswith("_default") or stem.endswith("_wide"):
                        sc += 15
                    elif stem.endswith("_slim"):
                        sc -= 15
                    scored.append((sc, src, rel, dims))

    if mod_cfg.get("horizon_mod_dir"):
        _scan_dir(repo_root / mod_cfg["horizon_mod_dir"], "horizon")
    if mod_cfg.get("java_path"):
        jp = Path(mod_cfg["java_path"]) if Path(mod_cfg["java_path"]).is_absolute() else (repo_root / mod_cfg["java_path"])
        if jp.is_dir():
            for rr in find_java_resource_roots(jp):
                _scan_dir(rr, "java")

    if expected_size and scored:
        exact_g = [row for row in scored if row[3] == expected_size]
        if exact_g:
            scored = exact_g

    scored.sort(key=lambda x: (-x[0], x[2]))
    hits: list[dict[str, str]] = []
    seen: set[str] = set()
    for _, src, rel, dims in scored:
        if rel in seen:
            continue
        seen.add(rel)
        lbl_tail = rel.split("/textures/", 1)[-1]
        dim_lbl = f" ({dims[0]}×{dims[1]})" if dims else ""
        hits.append({
            "label": f"[{src}] {lbl_tail}{dim_lbl}",
            "url": f"/api/asset?mod={mod_id_enc}&src={src}&path={urllib.parse.quote(rel, safe='/')}",
            "w": dims[0] if dims else 0,
            "h": dims[1] if dims else 0,
        })
        if len(hits) >= 8:
            break
    return hits


def _find_citadel_model_files(jpath: Path, entity_id: str) -> list[dict[str, Any]]:
    """Discover ALL Citadel / Mojang LayerDefinition Model*.java files (adult + baby + armor + wearable + variants)."""
    if not jpath or not jpath.is_dir():
        return []
    e_compact = entity_id.replace("_", "").lower()
    special_aliases: dict[str, list[str]] = {
        "centipede_head": ["cavecentipede"],
        "centipede_body": ["cavecentipede"],
        "centipede_tail": ["cavecentipede"],
        "tendon_segment": ["tendonclaw"],
        "gust": ["guster"],
        "tarantula_hawk_elytra": ["amelytra"],
        "lush_mace": ["lushsaurmace"],
        "underminer": ["underminerdwarf"],
    }
    prefixes = [e_compact] + special_aliases.get(entity_id.lower(), [])
    if e_compact.endswith("s") and len(e_compact) > 3:
        prefixes.append(e_compact[:-1])
    found: list[tuple[int, str, str, Path]] = []
    seen_paths: set[Path] = set()

    for jf in sorted(jpath.rglob("*.java")):
        if any(part in ("build", "test", "generated") for part in jf.parts):
            continue
        stem = jf.stem
        if not (stem.startswith("Model") or stem.endswith("Model")):
            continue
        tail = stem[5:].lower() if stem.startswith("Model") else re.sub(r"(?:item)?model$", "", stem.lower())
        for p_idx, pref in enumerate(prefixes):
            if tail == pref:
                if jf not in seen_paths:
                    seen_paths.add(jf)
                    found.append((p_idx * 10 + 0, "default", f"Trưởng thành / Mặc định ({stem})", jf))
            elif tail.startswith(pref):
                suf = tail[len(pref):]
                if suf in ("baby", "adult", "depressurized", "small", "medium", "large", "head", "body", "neck", "tail", "rolling"):
                    if jf not in seen_paths:
                        seen_paths.add(jf)
                        ord_map = {"adult": 1, "head": 1, "body": 2, "neck": 3, "tail": 4, "small": 1, "medium": 2, "large": 3, "baby": 5, "depressurized": 6, "rolling": 7}
                        lbl = _CITADEL_FORM_LABELS.get(suf, suf.title())
                        found.append((p_idx * 10 + ord_map.get(suf, 8), suf, f"{lbl} ({stem})", jf))
    found.sort(key=lambda x: (x[0], x[1]))
    return [{"key": k, "label": lbl, "path": p} for _, k, lbl, p in found]


_MESH_ITEM_ALIASES: dict[str, str] = {
    "plastic_drinking_hat": "drinking_hat",
    "novelty_drinking_hat": "drinking_hat",
    "villager_hat": "brimmed_hat",
    "flame_pendant": "pendant",
    "shock_pendant": "pendant",
    "thorn_pendant": "pendant",
    "scarf_of_invisibility": "scarf",
    "lucky_scarf": "scarf",
    "digging_claws": "claws",
    "feral_claws": "claws",
    "power_glove": "glove",
    "fire_gauntlet": "glove",
    "vampiric_glove": "glove",
    "running_shoes": "boots",
    "rooted_boots": "boots",
    "strider_shoes": "boots",
    "onion_ring": "bracelet",
    "withered_bracelet": "bracelet",
}


def _eval_simple_float(expr: str, env: dict[str, float] | None = None) -> float | None:
    s = expr.strip()
    if "?" in s and ":" in s:
        s = s.split(":", 1)[1].strip()
    s = re.sub(r"\((?:float|double|int)\)", "", s)
    s = s.replace("Math.PI", "3.141592653589793").replace("PI", "3.141592653589793")
    s = re.sub(r"(?<=\d)[fFdD]\b", "", s)
    if env:
        for k in sorted(env.keys(), key=len, reverse=True):
            s = re.sub(rf"\b{re.escape(k)}\b", str(env[k]), s)
    if not s or not re.match(r"^[0-9eE.+\-*/() \t]+$", s):
        return None
    try:
        return float(eval(s, {"__builtins__": {}}, {}))
    except Exception:
        return None


def discover_mesh_definition_items(jpath: Path | None) -> dict[str, tuple[Path, str, int, int]]:
    """Index static `MeshDefinition create<Item>(...)` methods across `*MeshDefinitions.java` + `*Layers.java`."""
    if not jpath or not jpath.is_dir():
        return {}
    method_dims: dict[str, tuple[int, int]] = {}
    for lf in jpath.rglob("*Layers*.java"):
        if any(part in ("build", "test", "generated") for part in lf.parts):
            continue
        ltxt = lf.read_text("utf-8", errors="replace")
        for m in re.finditer(r"(\w+MeshDefinitions)::(create\w+)[^;]*?,\s*(\d+)\s*,\s*(\d+)\s*\)", ltxt):
            method_dims[m.group(2).lower()] = (int(m.group(3)), int(m.group(4)))
        for m in re.finditer(r"(\w+MeshDefinitions)\.(create\w+)\([^)]*\)[^;]*?,\s*(\d+)\s*,\s*(\d+)\s*\)", ltxt):
            method_dims[m.group(2).lower()] = (int(m.group(3)), int(m.group(4)))

    index: dict[str, tuple[Path, str, int, int]] = {}
    for mf in sorted(jpath.rglob("*MeshDefinitions.java")):
        if any(part in ("build", "test", "generated") for part in mf.parts):
            continue
        mtxt = mf.read_text("utf-8", errors="replace")
        for m in re.finditer(r"public\s+static\s+MeshDefinition\s+(create([A-Z]\w*))\s*\(", mtxt):
            mname, raw_tail = m.group(1), m.group(2)
            snake = re.sub(r"(?<!^)(?=[A-Z])", "_", raw_tail).lower()
            tw, th = method_dims.get(mname.lower(), (64, 32))
            index.setdefault(snake, (mf, mname, tw, th))
    return index


def parse_mesh_definitions_item(jpath: Path | None, target_id: str) -> dict[str, Any] | None:
    """Parse a static `create<Item>()` wearable `MeshDefinition` method (e.g. Artifacts wearables) into unified 3D JSON."""
    idx = discover_mesh_definition_items(jpath)
    if not idx:
        return None
    key = target_id.lower()
    lookup = idx.get(key) or idx.get(_MESH_ITEM_ALIASES.get(key, ""))
    if not lookup:
        return None
    mf, mname, tw, th = lookup
    code = _strip_comments_fast(mf.read_text("utf-8", errors="replace"))
    m_sig = re.search(rf"public\s+static\s+MeshDefinition\s+{re.escape(mname)}\s*\([^)]*\)\s*\{{", code)
    if not m_sig:
        return None
    # Extract balanced method body
    start = m_sig.end()
    depth = 1
    pos = start
    while pos < len(code) and depth > 0:
        ch = code[pos]
        if ch == "{":
            depth += 1
        elif ch == "}":
            depth -= 1
        pos += 1
    body = code[start:pos - 1]

    # Build simple scalar environment for parameterized helpers (e.g. createBracelet, createPocketPiston)
    env: dict[str, float] = {
        "hasSlimArms": 0.0,
        "armWidth": 4.0,
        "armDepth": 4.0,
        "d": 0.135,
        "size": 4.0,
        "h": -3.0,
    }
    for vm in re.finditer(r"\b(?:int|float|double)\s+(\w+)\s*=\s*([^;]+);", body):
        vval = _eval_simple_float(vm.group(2), env)
        if vval is not None:
            env[vm.group(1)] = vval

    # Track per-bone boxes, UV state, and PartPose overrides
    builders: dict[str, list[dict[str, Any]]] = {}
    uv_state: dict[str, tuple[int, int, bool]] = {}
    bone_pose: dict[str, tuple[float, float, float, float]] = {}

    def _add_box(bvar: str, u: int, v: int, x: float, y: float, z: float, w: float, h: float, d: float, inf: float = 0.0, mir: bool = False) -> None:
        builders.setdefault(bvar, []).append({
            "u": u, "v": v, "x": x, "y": y, "z": z, "w": w, "h": h, "d": d, "inflate": inf, "mirror": mir,
        })

    def _extract_parens(text: str, open_idx: int) -> tuple[str, int]:
        d = 1
        i = open_idx + 1
        while i < len(text) and d > 0:
            if text[i] == "(":
                d += 1
            elif text[i] == ")":
                d -= 1
            i += 1
        return text[open_idx + 1:i - 1], i

    def _split_top_args(arg_str: str) -> list[str]:
        out: list[str] = []
        cur: list[str] = []
        dep = 0
        in_str = False
        for ch in arg_str:
            if ch == '"':
                in_str = not in_str
            elif not in_str:
                if ch == "(":
                    dep += 1
                elif ch == ")":
                    dep = max(0, dep - 1)
                elif ch == "," and dep == 0:
                    out.append("".join(cur).strip())
                    cur = []
                    continue
            cur.append(ch)
        if cur:
            out.append("".join(cur).strip())
        return out

    def _parse_chain_into(bname: str, expr: str) -> None:
        i = 0
        while i < len(expr):
            m_call = re.search(r"\.(texOffs|mirror|addBox)\s*\(", expr[i:])
            if not m_call:
                break
            op = m_call.group(1)
            open_pos = i + m_call.end() - 1
            inner, next_i = _extract_parens(expr, open_pos)
            i = next_i
            if op == "texOffs":
                parts_uv = _split_top_args(inner)
                if len(parts_uv) >= 2:
                    u0 = _eval_simple_float(parts_uv[0], env)
                    v0 = _eval_simple_float(parts_uv[1], env)
                    if u0 is not None and v0 is not None:
                        cur = uv_state.get(bname, (0, 0, False))
                        uv_state[bname] = (int(u0), int(v0), cur[2])
            elif op == "mirror":
                cur = uv_state.get(bname, (0, 0, False))
                uv_state[bname] = (cur[0], cur[1], inner.strip() != "false")
            elif op == "addBox":
                parts_a = _split_top_args(inner)
                if parts_a and parts_a[0].startswith('"'):
                    parts_a = parts_a[1:]
                if len(parts_a) >= 6:
                    nums = [_eval_simple_float(a, env) for a in parts_a[:6]]
                    if all(n is not None for n in nums):
                        u, v, mir = uv_state.get(bname, (0, 0, False))
                        inf = 0.0
                        if len(parts_a) >= 7:
                            m_i = re.search(r"CubeDeformation\(\s*([^)]+)\)", parts_a[6])
                            if m_i:
                                iv = _eval_simple_float(m_i.group(1), env)
                                if iv is not None:
                                    inf = iv
                        _add_box(bname, u, v, nums[0], nums[1], nums[2], nums[3], nums[4], nums[5], inf, mir)

    # Seed standard base shell if method delegates to createHat / createBelt / createNecklace / createBoots / createArms
    if "createHat(" in body or "createDiagonalHat(" in body:
        _add_box("base_head", 0, 0, -4.0, -8.0, -4.0, 8.0, 8.0, 8.0, 0.51, False)
    if "createBrimmedHat(" in body:
        _add_box("base_head", 0, 0, -4.0, -8.0, -4.0, 8.0, 8.0, 8.0, 0.51, False)
        _add_box("base_head", 0, 16, -8.0, -5.0, -8.0, 16.0, 0.0, 16.0, 0.0, False)
    if "createBelt(" in body:
        _add_box("base_body", 0, 0, -4.0, 0.0, -2.0, 8.0, 12.0, 4.0, 0.5, False)
    if "createNecklace(" in body or "createCenteredNecklace(" in body:
        _add_box("base_body", 0, 0, -4.0, 0.0, -2.0, 8.0, 12.0, 4.0, 0.5, False)
        bone_pose["base_body"] = (0.0, 0.0, 0.0, 0.51, 0.0, 0.0, 0.0)
        bone_pose["body"] = (0.0, 0.0, 0.0, 0.51, 0.0, 0.0, 0.0)
    if "createBoots(" in body or "createSlippers(" in body or "createSleevedLegs(" in body:
        _add_box("leftLeg", 0, 16, -2.0, 0.0, -2.0, 4.0, 12.0, 4.0, 0.5, False)
        _add_box("rightLeg", 0, 0, -2.0, 0.0, -2.0, 4.0, 12.0, 4.0, 0.5, False)
    if "createArms(" in body or "createSleevedArms(" in body:
        _add_box("base_leftArm", 0, 16, -1.0, -2.0, -2.0, 4.0, 12.0, 4.0, 0.5, False)
        _add_box("base_rightArm", 0, 0, -3.0, -2.0, -2.0, 4.0, 12.0, 4.0, 0.5, False)

    # 1. Scan `addOrReplaceChild("bone", builderExpr, PartPose...)` for inline CubeListBuilders + PartPoses
    bone_parent_hint: dict[str, str] = {}
    rad2deg = 180.0 / 3.141592653589793
    for cm in re.finditer(r"(?:getChild\(\s*\"([^\"]+)\"\s*\)\s*\.\s*)?addOrReplaceChild\s*\(", body):
        parent_hint = cm.group(1) or ""
        inner, _ = _extract_parens(body, cm.end() - 1)
        cargs = _split_top_args(inner)
        if len(cargs) >= 2 and cargs[0].startswith('"'):
            raw_bname = cargs[0].strip('"')
            bname = f"{parent_hint}__{raw_bname}" if (parent_hint in ("left_leg", "right_leg", "left_arm", "right_arm")) else raw_bname
            if parent_hint:
                bone_parent_hint[bname] = parent_hint
                if not cargs[1].strip().startswith("CubeListBuilder"):
                    var_ref = cargs[1].strip()
                    bone_parent_hint[var_ref] = parent_hint
            if "CubeListBuilder.create()" in cargs[1]:
                _parse_chain_into(bname, cargs[1])
            if len(cargs) >= 3:
                pose_s = cargs[2]
                ox = oy = oz = rx = ry = rz = 0.0
                sc = 1.0
                m_off = re.search(r"PartPose\.offset(?:AndRotation)?\s*\(", pose_s)
                if m_off:
                    o_in, _ = _extract_parens(pose_s, m_off.end() - 1)
                    oargs = _split_top_args(o_in)
                    if len(oargs) >= 3:
                        ox = _eval_simple_float(oargs[0], env) or 0.0
                        oy = _eval_simple_float(oargs[1], env) or 0.0
                        oz = _eval_simple_float(oargs[2], env) or 0.0
                    if len(oargs) >= 6:
                        rx = (_eval_simple_float(oargs[3], env) or 0.0) * rad2deg
                        ry = (_eval_simple_float(oargs[4], env) or 0.0) * rad2deg
                        rz = (_eval_simple_float(oargs[5], env) or 0.0) * rad2deg
                m_rot = re.search(r"PartPose\.rotation\s*\(", pose_s)
                if m_rot:
                    r_in, _ = _extract_parens(pose_s, m_rot.end() - 1)
                    rargs = _split_top_args(r_in)
                    if len(rargs) >= 3:
                        rx = (_eval_simple_float(rargs[0], env) or 0.0) * rad2deg
                        ry = (_eval_simple_float(rargs[1], env) or 0.0) * rad2deg
                        rz = (_eval_simple_float(rargs[2], env) or 0.0) * rad2deg
                m_sc = re.search(r"\.withScale\(\s*([^)]+)\)", pose_s)
                if m_sc:
                    sv = _eval_simple_float(m_sc.group(1), env)
                    if sv is not None:
                        sc = sv
                if ox or oy or oz or rx or ry or rz or sc != 1.0:
                    pose_val = (ox, oy, oz, sc, rx, ry, rz)
                    bone_pose[bname] = pose_val
                    if not cargs[1].strip().startswith("CubeListBuilder"):
                        bone_pose[cargs[1].strip()] = pose_val
                    camel = re.sub(r"_([a-z])", lambda m: m.group(1).upper(), raw_bname)
                    if camel != bname and not parent_hint.endswith("_leg"):
                        bone_pose.setdefault(camel, pose_val)

    # 2. Scan variable-based CubeListBuilder calls (`head.texOffs(...).addBox(...)` or `leftArtifact.addBox(...)`)
    pos_v = 0
    while pos_v < len(body):
        m_var = re.search(r"\b(\w+)\s*\.\s*(texOffs|mirror|addBox)\s*\(", body[pos_v:])
        if not m_var:
            break
        vname = m_var.group(1)
        if vname in ("CubeListBuilder", "create"):
            pos_v += m_var.end()
            continue
        # Scan the statement from this variable call up to `;`
        stmt_end = body.find(";", pos_v + m_var.start())
        if stmt_end < 0:
            stmt_end = len(body)
        _parse_chain_into(vname, body[pos_v + m_var.start():stmt_end])
        pos_v = stmt_end + 1

    # Apply BeltModel CharmPose offsets so belt charms sit on the waist belt instead of inside Steve's torso
    _CHARM_POSES: dict[str, tuple[float, float, float, float]] = {
        "obsidian_skull": (4.5, 9.0, -4.0, -0.5),
        "antidote_vessel": (4.0, 9.0, -3.0, -0.5),
        "universal_attractor": (2.5, 9.0, -3.0, 0.0),
        "cloud_in_a_bottle": (3.0, 9.0, -3.0, -0.5),
        "crystal_heart": (2.5, 9.0, -3.01, 0.0),
        "chorus_totem": (4.0, 9.0, -3.0, -0.5),
        "warp_drive": (3.5, 9.0, -3.0, -0.3),
    }
    if key in _CHARM_POSES:
        cx, cy, cz, cry = _CHARM_POSES[key]
        c_pose = (cx, cy, cz, 1.0, 0.0, cry * rad2deg, 0.0)
        bone_pose["charm"] = c_pose
        if key == "cloud_in_a_bottle":
            bone_pose["cloud"] = c_pose

    if not builders:
        return None

    # Anchor each bone to its exact Mojang HumanoidModel pivot in Blockbench Y-up space (feet=0, waist=12, top=32).
    uses_empty_arms = (
        "createEmptyArms(" in body
        or "createSleevedArms(" in body
        or mname in ("createBracelet", "createPocketPiston", "createClaws", "createGoldenHook", "createPickaxeHeater")
    )

    def _humanoid_anchor(bn: str) -> tuple[float, float, float]:
        if bn == "base_leftArm":
            return (5.0, 22.0, 0.0)
        if bn == "base_rightArm":
            return (-5.0, 22.0, 0.0)
        ph = (bone_parent_hint.get(bn) or "").lower()
        low = ph if any(k in ph for k in ("leg", "arm")) else bn.lower()
        if "rightleg" in low or "right_leg" in low:
            return (-2.0, 12.0, 0.0)
        if "leftleg" in low or "left_leg" in low:
            return (2.0, 12.0, 0.0)
        if "rightartifact" in low or "right_artifact" in low or "rightpiston" in low or (uses_empty_arms and ("rightarm" in low or "right_arm" in low)):
            return (-6.0, 12.0, 0.0)
        if "leftartifact" in low or "left_artifact" in low or "leftpiston" in low or "piston_head" in low or (uses_empty_arms and ("leftarm" in low or "left_arm" in low)):
            return (6.0, 12.0, 0.0)
        if "rightarm" in low or "right_arm" in low:
            return (-5.0, 22.0, 0.0)
        if "leftarm" in low or "left_arm" in low:
            return (5.0, 22.0, 0.0)
        return (0.0, 24.0, 0.0)

    bones_out: list[dict[str, Any]] = []
    for bname, blist in builders.items():
        ax, ay, az = _humanoid_anchor(bname)
        ox, oy, oz, sc, rx, ry, rz = bone_pose.get(bname, (0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0))
        ax, ay, az = ax + ox, ay - oy, az + oz
        cubes_out: list[dict[str, Any]] = []
        rot = [-rx, -ry, rz] if (rx or ry or rz) else [0.0, 0.0, 0.0]
        if "createDiagonalHat(" in body and bname not in ("head", "base_head") and not (rx or ry or rz):
            rot = [-45.0, 0.0, 0.0]
        for bx in blist:
            x, y, z, w, h, d = bx["x"], bx["y"], bx["z"], bx["w"], bx["h"], bx["d"]
            cubes_out.append({
                "origin": [ax + x, ay - (y + h), az + z],
                "size": [w, h, d],
                "uv": [bx["u"], bx["v"]],
                "inflate": bx["inflate"],
                "mirror": bx["mirror"],
                "rotation": [0.0, 0.0, 0.0],
                "pivot": [ax, ay, az],
                "visible": True,
            })
        bones_out.append({
            "name": bname,
            "parent": None,
            "pivot": [ax, ay, az],
            "rotation": rot,
            "scale": [sc, sc, sc],
            "visible": True,
            "cubes": cubes_out,
        })

    return {
        "coord_mode": "citadel",
        "tex_w": tw,
        "tex_h": th,
        "bones": bones_out,
        "animations": {},
        "visibility_bones": [],
    }


def load_unified_model3d(
    mod_cfg: dict[str, Any],
    repo_root: Path,
    entity_id: str,
    blueprint: dict[str, Any] | None = None,
    form: str | None = None,
) -> dict[str, Any] | None:
    """Load unified 3D model + animations + compatible textures for ANY entity/baby/variant across all 3 engines."""
    mod_id_enc = urllib.parse.quote(mod_cfg["id"], safe="")
    namespaces = mod_cfg.get("namespaces") or []
    hdir = (repo_root / mod_cfg["horizon_mod_dir"]) if mod_cfg.get("horizon_mod_dir") else None
    jpath_s = mod_cfg.get("java_path")
    jpath = (Path(jpath_s) if Path(jpath_s).is_absolute() else (repo_root / jpath_s)) if jpath_s else None

    vis_bones: list[str] = []
    hitbox: list[float] | None = None
    if blueprint:
        rule = (blueprint.get("client_render_rules") or {}).get(entity_id)
        if isinstance(rule, dict):
            vis_bones = list(rule.get("visibility_bones") or [])
        hb = (blueprint.get("entity_hitboxes") or {}).get(entity_id)
        if isinstance(hb, list) and len(hb) == 2:
            hitbox = [float(hb[0]), float(hb[1])]

    def _finalize(
        uni: dict[str, Any],
        fmt: str,
        tex_lookup_id: str = "",
        is_baby_form: bool = False,
        form_hint: str = "",
        variants: list[dict[str, str]] | None = None,
        active_variant: str = "",
        extra_vis: list[str] | None = None,
        rust_code: str = "",
        emb_pngs: dict[str, bytes] | None = None,
    ) -> dict[str, Any]:
        exp_sz = (int(uni.get("tex_w") or 64), int(uni.get("tex_h") or 64))
        tex_cands = _find_entity_textures(
            mod_cfg, repo_root, tex_lookup_id or entity_id, mod_id_enc,
            expected_size=exp_sz, is_baby_form=is_baby_form, form_hint=form_hint,
        )
        if not tex_cands:
            tex_cands = _find_gear_textures(mod_cfg, repo_root, tex_lookup_id or entity_id, mod_id_enc, expected_size=exp_sz)
        if emb_pngs:
            for ename, ebytes in emb_pngs.items():
                edims = _read_png_dims_bytes(ebytes)
                b64 = base64.b64encode(ebytes).decode("ascii")
                elbl = f"[embedded] {ename}" + (f" ({edims[0]}×{edims[1]})" if edims else "")
                entry = {
                    "label": elbl,
                    "url": f"data:image/png;base64,{b64}",
                    "w": edims[0] if edims else 0,
                    "h": edims[1] if edims else 0,
                }
                if not tex_cands:
                    tex_cands.append(entry)
                elif len(tex_cands) < 12 and (edims is None or edims == exp_sz):
                    tex_cands.append(entry)
        merged_vis = sorted(set(vis_bones) | set(extra_vis or []))
        def_hidden = _infer_default_hidden_bones(uni.get("bones") or [], merged_vis)
        uni["entity"] = entity_id
        uni["format"] = fmt
        uni["texture_url"] = tex_cands[0]["url"] if tex_cands else ""
        uni["texture_candidates"] = tex_cands
        uni["visibility_bones"] = sorted(set(merged_vis) | set(def_hidden))
        uni["default_hidden_bones"] = def_hidden
        uni["variants"] = variants or []
        uni["active_variant"] = active_variant
        uni["hitbox"] = hitbox
        uni["rust_code"] = rust_code
        return uni

    # 1. Try AstemirLib JSON in Horizon (`assets/<ns>/models/entity/<entity>[_baby|_nest|_projectile].json`)
    if hdir and hdir.is_dir():
        ast_forms: list[tuple[str, str, str, Path]] = []
        for ns in namespaces:
            edir = hdir / "assets" / ns / "models" / "entity"
            if not edir.is_dir():
                continue
            cand_specs = [
                ("adult", "Trưởng thành (Adult)", entity_id),
                ("adult", "Trưởng thành (Adult)", f"{entity_id}_adult"),
                ("baby", "Con non (Baby)", f"{entity_id}_baby"),
                ("nest", "Tổ (Nest)", f"{entity_id}_nest"),
                ("projectile", "Đạn (Projectile)", f"{entity_id}_projectile"),
            ]
            seen_keys: set[str] = set()
            for fkey, flbl, stem in cand_specs:
                if fkey in seen_keys:
                    continue
                mj = edir / f"{stem}.json"
                if mj.is_file():
                    seen_keys.add(fkey)
                    ast_forms.append((fkey, flbl, stem, mj))
        if ast_forms:
            sel = next((f for f in ast_forms if f[0] == form), ast_forms[0])
            fkey, flbl, stem, mj = sel
            try:
                jdoc = json.loads(mj.read_text("utf-8-sig"))
                if isinstance(jdoc, dict) and "bones" in jdoc:
                    vlist = [{"key": k, "label": l} for k, l, _, _ in ast_forms]
                    return _finalize(
                        _astemir_json_to_unified(jdoc),
                        f"astemirlib ({stem})",
                        tex_lookup_id=stem,
                        is_baby_form=(fkey == "baby" or stem.endswith("_baby")),
                        form_hint="" if fkey == "adult" else fkey,
                        variants=vlist if len(vlist) > 1 else [],
                        active_variant=fkey,
                    )
            except Exception:
                pass

    # 1b. Try AstemirLib Attachable JSON in Horizon (`assets/<ns>/models/attachable/<id>.json`)
    if hdir and hdir.is_dir():
        att_aliases = [entity_id]
        if entity_id == "lush_mace":
            att_aliases.append("lushsaur_mace")
        for ns in namespaces:
            adir = hdir / "assets" / ns / "models" / "attachable"
            if not adir.is_dir():
                continue
            for stem in att_aliases:
                aj = adir / f"{stem}.json"
                if aj.is_file():
                    try:
                        jdoc = json.loads(aj.read_text("utf-8-sig"))
                        if isinstance(jdoc, dict) and "bones" in jdoc:
                            uni = _astemir_json_to_unified(jdoc)
                            for p_ext in (".astemiranim", ".json"):
                                pa = hdir / "assets" / ns / "animations" / "player" / "attachable" / f"{stem}{p_ext}"
                                if not pa.is_file() and jpath and jpath.is_dir():
                                    for c_pa in jpath.rglob(f"{stem}{p_ext}"):
                                        if "player" in c_pa.as_posix().lower():
                                            pa = c_pa
                                            break
                                if pa.is_file():
                                    try:
                                        pdoc = json.loads(pa.read_text("utf-8-sig"))
                                        plist = pdoc if isinstance(pdoc, list) else (
                                            [{"name": k, **v} for k, v in pdoc.get("animations", {}).items()]
                                            if isinstance(pdoc, dict) and isinstance(pdoc.get("animations"), dict)
                                            else []
                                        )
                                        if plist:
                                            p_uni = _astemir_json_to_unified({"bones": [], "animations": plist})
                                            for pk, pv in (p_uni.get("animations") or {}).items():
                                                uni.setdefault("animations", {})[f"[Player] {pk}"] = pv
                                    except Exception:
                                        pass
                                    break
                            return _finalize(uni, f"attachable ({stem})", tex_lookup_id=stem)
                    except Exception:
                        pass

    # 2. Try binary `.astemirmodel` in Java dir or .jar (including `_baby` forms!)
    if jpath and jpath.exists():
        am_forms: list[tuple[str, str, str, bytes]] = []
        cand_specs = [
            ("adult", "Trưởng thành (Adult)", entity_id),
            ("baby", "Con non (Baby)", f"{entity_id}_baby"),
            ("nest", "Tổ (Nest)", f"{entity_id}_nest"),
        ]
        if jpath.is_file() and jpath.suffix.lower() in (".jar", ".zip"):
            try:
                with zipfile.ZipFile(jpath, "r") as zf:
                    zset = set(zf.namelist())
                    for fkey, flbl, stem in cand_specs:
                        for ns in namespaces:
                            zk = f"assets/{ns}/models/entity/{stem}.astemirmodel"
                            if zk in zset:
                                am_forms.append((fkey, flbl, stem, zf.read(zk)))
                                break
            except Exception:
                pass
        else:
            rroots = find_java_resource_roots(jpath)
            for fkey, flbl, stem in cand_specs:
                found_b = None
                for rr in rroots:
                    for ns in namespaces:
                        af = rr / "assets" / ns / "models" / "entity" / f"{stem}.astemirmodel"
                        if af.is_file():
                            found_b = af.read_bytes()
                            break
                    if found_b:
                        break
                if found_b:
                    am_forms.append((fkey, flbl, stem, found_b))
        if am_forms:
            sel = next((f for f in am_forms if f[0] == form), am_forms[0])
            fkey, flbl, stem, am_bytes = sel
            jdoc, emb_pngs = _extract_astemirmodel_full(am_bytes)
            if jdoc and "bones" in jdoc:
                vlist = [{"key": k, "label": l} for k, l, _, _ in am_forms]
                return _finalize(
                    _astemir_json_to_unified(jdoc),
                    f"astemirlib ({stem})",
                    tex_lookup_id=stem,
                    is_baby_form=(fkey == "baby" or stem.endswith("_baby")),
                    form_hint="" if fkey == "adult" else fkey,
                    variants=vlist if len(vlist) > 1 else [],
                    active_variant=fkey,
                    emb_pngs=emb_pngs,
                )

    # 3. Try GeckoLib `.geo.json` (+ `.animation.json`) in Horizon or Java
    search_roots: list[Path] = []
    if hdir and hdir.is_dir():
        search_roots.append(hdir)
    if jpath and jpath.is_dir():
        search_roots.extend(find_java_resource_roots(jpath))
    for sr in search_roots:
        for ns in namespaces:
            gdir = sr / "assets" / ns / "geo"
            if not gdir.is_dir():
                continue
            for gf in sorted(gdir.rglob("*.json")):
                gstem = gf.name.replace(".geo.json", "").replace(".json", "").lower()
                parent_id = gf.parent.name.lower()
                is_baby_form = (form == "baby")
                nested_match = (
                    (parent_id == entity_id or parent_id == entity_id.replace("_", ""))
                    and (
                        (is_baby_form and gstem in ("geo_baby", "baby"))
                        or (not is_baby_form and gstem in ("geo", "model", entity_id))
                    )
                )
                if gstem == entity_id or gstem == entity_id.replace("_", "") or nested_match:
                    try:
                        gdoc = json.loads(gf.read_text("utf-8-sig"))
                        adoc = None
                        adir = sr / "assets" / ns / "animations"
                        if adir.is_dir():
                            for af in sorted(adir.rglob("*.json")):
                                astem = af.name.replace(".animation.json", "").replace(".json", "").lower()
                                ap_id = af.parent.name.lower()
                                anim_nested = (
                                    (ap_id == entity_id or ap_id == entity_id.replace("_", ""))
                                    and (
                                        (is_baby_form and astem in ("animation_baby", "baby"))
                                        or (not is_baby_form and astem in ("animation", "animations", entity_id))
                                    )
                                )
                                if astem == entity_id or astem == gstem or anim_nested:
                                    adoc = json.loads(af.read_text("utf-8-sig"))
                                    break
                        g_variants = [{"key": "adult", "label": "Trưởng thành (Adult)"}]
                        if (gf.parent / "geo_baby.json").is_file() or (gf.parent / f"{entity_id}_baby.geo.json").is_file():
                            g_variants.append({"key": "baby", "label": "Con non (Baby)"})
                        return _finalize(
                            _geckolib_to_unified(gdoc, adoc),
                            "geckolib",
                            is_baby_form=is_baby_form,
                            variants=g_variants if len(g_variants) > 1 else [],
                            active_variant="baby" if is_baby_form else "adult",
                        )
                    except Exception:
                        pass

    # 4. Try Citadel OR Vanilla Mojang LayerDefinition `Model*.java` (mobs, babies, 3D armors, curio wearables!)
    if jpath and jpath.is_dir():
        c_forms = _find_citadel_model_files(jpath, entity_id)
        if c_forms:
            sel = next((f for f in c_forms if f["key"] == form), c_forms[0])
            model_file = sel["path"]
            fkey = sel["key"]
            src_text = model_file.read_text("utf-8", errors="replace")
            is_mimic = (entity_id == "mimic" and model_file.name == "MimicModel.java")
            if is_mimic and "createChestLayer" in src_text:
                src_text = src_text.split("createChestLayer", 1)[0]
            parsed = parse_citadel_java_model(src_text)
            engine_lbl = "citadel"
            if not parsed:
                parsed = parse_mojang_layer_java_model(src_text)
                engine_lbl = "mojang-layer"
            if parsed:
                mimic_comp: tuple[bytes, int, int] | None = None
                if is_mimic:
                    # Combine Mimic teeth/tongue (top 64x32) + Vanilla Chest (bottom 64x64)
                    mimic_png = None
                    for cand_m in (
                        (hdir / "assets" / "artifacts" / "textures" / "entity" / "mimic.png") if hdir else None,
                        *(
                            [rr / "assets" / "artifacts" / "textures" / "entity" / "mimic.png" for rr in find_java_resource_roots(jpath)]
                            if jpath and jpath.is_dir() else []
                        ),
                    ):
                        if cand_m and cand_m.is_file():
                            mimic_png = cand_m.read_bytes()
                            break
                    chest_png_p = repo_root / ".local" / "horizon-client" / "26.3" / "assets" / "minecraft" / "textures" / "entity" / "chest" / "normal.png"
                    if mimic_png and chest_png_p.is_file():
                        mimic_comp = _stack_rgba_pngs_vertical(mimic_png, chest_png_p.read_bytes())
                    if mimic_comp:
                        _, cw, ch = mimic_comp
                        parsed["tex_w"] = cw
                        parsed["tex_h"] = ch
                        parsed["bones"].extend([
                            {
                                "name": "chest_bottom",
                                "parent": "root",
                                "pivot": [0.0, 9.0, 7.0],
                                "rotation": [0.0, 0.0, 0.0],
                                "scale": [1.0, 1.0, 1.0],
                                "visible": True,
                                "cubes": [{"origin": [-7.0, 0.0, -7.0], "size": [14.0, 10.0, 14.0], "inflate": 0.0, "mirror": False, "rotation": None, "pivot": None, "faces": None, "uv": [0, 51], "visible": True}],
                            },
                            {
                                "name": "chest_lid",
                                "parent": "root",
                                "pivot": [0.0, 9.0, 7.0],
                                "rotation": [0.0, 0.0, 0.0],
                                "scale": [1.0, 1.0, 1.0],
                                "visible": True,
                                "cubes": [
                                    {"origin": [-7.0, 9.0, -7.0], "size": [14.0, 5.0, 14.0], "inflate": 0.0, "mirror": False, "rotation": None, "pivot": None, "faces": None, "uv": [0, 32], "visible": True},
                                    {"origin": [-1.0, 7.0, -8.0], "size": [2.0, 4.0, 1.0], "inflate": 0.0, "mirror": False, "rotation": None, "pivot": None, "faces": None, "uv": [0, 32], "visible": True},
                                ],
                            },
                        ])
                # Relics FeetLayer single-foot models (springy_boot, roller_skate, ice_skates...) render on both feet in Java
                if (
                    engine_lbl == "mojang-layer"
                    and any(w in entity_id.lower() for w in ("boot", "skate", "walker", "breaker", "shoe", "slipper", "hopper", "flipper"))
                    and not any("right" in b["name"].lower() for b in parsed["bones"])
                ):
                    extra_feet: list[dict[str, Any]] = []
                    for fb in parsed["bones"]:
                        if "feet" in fb["name"].lower() or "foot" in fb["name"].lower() or "boot" in fb["name"].lower():
                            piv = fb.get("pivot") or [0.0, 12.0, 0.0]
                            if piv[0] >= 1.0 and fb.get("cubes"):
                                m_cubes = []
                                for cb in fb["cubes"]:
                                    nc = dict(cb)
                                    ox, oy, oz = cb["origin"]
                                    sw, sh, sd = cb["size"]
                                    nc["origin"] = [-(ox + sw), oy, oz]
                                    if cb.get("pivot"):
                                        cp = cb["pivot"]
                                        nc["pivot"] = [-cp[0], cp[1], cp[2]]
                                    if cb.get("rotation"):
                                        cr = cb["rotation"]
                                        nc["rotation"] = [cr[0], -cr[1], -cr[2]]
                                    nc["mirror"] = not bool(cb.get("mirror"))
                                    m_cubes.append(nc)
                                extra_feet.append({
                                    "name": f"{fb['name']}_right",
                                    "parent": fb.get("parent"),
                                    "pivot": [-piv[0], piv[1], piv[2]],
                                    "rotation": [fb["rotation"][0], -fb["rotation"][1], -fb["rotation"][2]] if fb.get("rotation") else [0.0, 0.0, 0.0],
                                    "scale": list(fb.get("scale") or [1.0, 1.0, 1.0]),
                                    "visible": fb.get("visible", True),
                                    "cubes": m_cubes,
                                })
                    if extra_feet:
                        parsed["bones"].extend(extra_feet)

                # Relics Head/Belt/Necklace models rendered via custom RenderLayers (shifted by Layer poseStack in Java)
                if engine_lbl == "mojang-layer" and entity_id.lower() in ("chef_hat", "reflective_necklace", "kinetic_belt"):
                    dy = 0.0
                    if entity_id.lower() == "chef_hat":
                        h_ys = [c["origin"][1] for b in parsed["bones"] if b["name"] == "head" for c in (b.get("cubes") or [])]
                        if h_ys and max(h_ys) < 15.0:
                            dy = 24.0
                    elif entity_id.lower() == "reflective_necklace":
                        n_ys = [c["origin"][1] for b in parsed["bones"] if b["name"] in ("neck", "pendant") for c in (b.get("cubes") or [])]
                        if n_ys and min(n_ys) > 25.0:
                            dy = -14.0
                    elif entity_id.lower() == "kinetic_belt":
                        b_ys = [c["origin"][1] for b in parsed["bones"] if b["name"] == "body" for c in (b.get("cubes") or [])]
                        if b_ys and max(b_ys) < 6.0:
                            dy = 12.0
                    if dy:
                        for b in parsed["bones"]:
                            if b["name"] == "root":
                                continue
                            b["pivot"][1] = round(b["pivot"][1] + dy, 4)
                            for c in b.get("cubes") or []:
                                c["origin"][1] = round(c["origin"][1] + dy, 4)
                                if c.get("pivot"):
                                    c["pivot"][1] = round(c["pivot"][1] + dy, 4)

                rust_code = generate_rust_citadel_model_code(parsed, entity_id)
                for b in parsed["bones"]:
                    b.pop("_mojang_pos", None)
                    b.pop("_mojang_rot", None)
                    b.pop("_mojang_boxes", None)
                vlist = [{"key": f["key"], "label": f["label"]} for f in c_forms]
                tex_id = f"{entity_id}_baby" if fkey == "baby" else entity_id
                res = _finalize(
                    parsed,
                    f"{engine_lbl} ({model_file.name})",
                    tex_lookup_id=tex_id,
                    is_baby_form=(fkey == "baby"),
                    form_hint="" if fkey in ("default", "adult") else fkey,
                    variants=vlist if len(vlist) > 1 else [],
                    active_variant=fkey,
                    extra_vis=parsed.get("visibility_bones"),
                    rust_code=rust_code,
                )
                if mimic_comp:
                    comp_bytes, cw, ch = mimic_comp
                    comp_url = f"data:image/png;base64,{base64.b64encode(comp_bytes).decode('ascii')}"
                    comp_entry = {"label": f"[composite] mimic + chest ({cw}×{ch})", "url": comp_url, "w": cw, "h": ch}
                    res["texture_candidates"] = [comp_entry] + (res.get("texture_candidates") or [])
                    res["texture_url"] = comp_url
                return res

        # 5. Try static `*MeshDefinitions.java` wearable methods (e.g. Artifacts 30+ 3D Curio wearables!)
        mdef = parse_mesh_definitions_item(jpath, entity_id)
        if mdef:
            return _finalize(
                mdef,
                f"wearable-mesh ({entity_id})",
                tex_lookup_id=entity_id,
            )

    return None


# ---------------------------------------------------------------------------
# 3D Block & Custom 3D Item Model Loader (Multi-Texture JSON `elements` + Standard Parents!)
# ---------------------------------------------------------------------------

def _read_model_json_any(
    mod_cfg: dict[str, Any],
    repo_root: Path,
    model_ref: str,
    default_ns: str,
) -> tuple[dict[str, Any] | None, str]:
    """Read `assets/<ns>/models/<path>.json` from Horizon first, then Java."""
    if ":" in model_ref:
        mns, mpath = model_ref.split(":", 1)
    else:
        mns, mpath = default_ns, model_ref
    if mns == "minecraft":
        return None, mns
    rel = f"{mns}/models/{mpath}.json"
    for src in ("horizon", "java"):
        res = read_mod_asset(mod_cfg, repo_root, src, rel)
        if res:
            try:
                doc = json.loads(res[0].decode("utf-8-sig"))
                if isinstance(doc, dict):
                    return doc, src
            except Exception:
                pass
    return None, ""


def _resolve_tex_url(
    mod_cfg: dict[str, Any],
    repo_root: Path,
    tex_ref: str,
    tex_map: dict[str, str],
    default_ns: str,
    mod_id_enc: str,
) -> str:
    cur = tex_ref
    for _ in range(8):
        if isinstance(cur, str) and cur.startswith("#"):
            nxt = tex_map.get(cur[1:])
            if not nxt or nxt == cur:
                break
            cur = nxt
        else:
            break
    if not isinstance(cur, str) or cur.startswith("#"):
        return ""
    if ":" in cur:
        tns, tpath = cur.split(":", 1)
    else:
        # Unprefixed refs like `block/obsidian` are vanilla minecraft textures unless present in mod
        tns = "minecraft" if cur.startswith(("block/", "item/", "entity/")) else default_ns
        tpath = cur
    tclean = tpath[:-4] if tpath.endswith(".png") else tpath
    rel = f"{tns}/textures/{tclean}.png"
    if tns == "minecraft":
        if read_mod_asset(mod_cfg, repo_root, "vanilla", rel):
            return f"/api/asset?mod={mod_id_enc}&src=vanilla&path={urllib.parse.quote(rel, safe='/')}"
        return ""
    for src in ("horizon", "java"):
        if read_mod_asset(mod_cfg, repo_root, src, rel):
            return f"/api/asset?mod={mod_id_enc}&src={src}&path={urllib.parse.quote(rel, safe='/')}"
    return ""


def _builtin_parent_elements(parent_tail: str, tex_map: dict[str, str]) -> list[dict[str, Any]]:
    """Generate exact Minecraft 0..16 elements for standard vanilla block parent templates."""
    p = parent_tail.replace("minecraft:", "").replace("block/", "")
    full_faces = {d: {"uv": [0, 0, 16, 16], "texture": "#all"} for d in ("north", "south", "east", "west", "up", "down")}

    if p in ("cube_all", "cube_mirrored_all", "leaves"):
        return [{"from": [0, 0, 0], "to": [16, 16, 16], "faces": full_faces}]
    if p in ("cube", "block"):
        f = {}
        for d in ("north", "south", "east", "west", "up", "down"):
            tk = f"#{d}" if d in tex_map else ("#all" if "all" in tex_map else ("#side" if "side" in tex_map else "#particle"))
            f[d] = {"uv": [0, 0, 16, 16], "texture": tk}
        return [{"from": [0, 0, 0], "to": [16, 16, 16], "faces": f}]
    if p in ("cube_column", "cube_column_horizontal", "cube_column_uv_locked_x", "cube_column_uv_locked_y"):
        f = {
            "up": {"uv": [0, 0, 16, 16], "texture": "#end"},
            "down": {"uv": [0, 0, 16, 16], "texture": "#end"},
            "north": {"uv": [0, 0, 16, 16], "texture": "#side"},
            "south": {"uv": [0, 0, 16, 16], "texture": "#side"},
            "east": {"uv": [0, 0, 16, 16], "texture": "#side"},
            "west": {"uv": [0, 0, 16, 16], "texture": "#side"},
        }
        return [{"from": [0, 0, 0], "to": [16, 16, 16], "faces": f}]
    if p in ("cube_bottom_top", "cube_top"):
        bot_k = "#bottom" if "bottom" in tex_map else "#side"
        top_k = "#top" if "top" in tex_map else "#side"
        f = {
            "up": {"uv": [0, 0, 16, 16], "texture": top_k},
            "down": {"uv": [0, 0, 16, 16], "texture": bot_k},
            "north": {"uv": [0, 0, 16, 16], "texture": "#side"},
            "south": {"uv": [0, 0, 16, 16], "texture": "#side"},
            "east": {"uv": [0, 0, 16, 16], "texture": "#side"},
            "west": {"uv": [0, 0, 16, 16], "texture": "#side"},
        }
        return [{"from": [0, 0, 0], "to": [16, 16, 16], "faces": f}]
    if p in ("orientable", "orientable_with_bottom", "orientable_vertical"):
        bot_k = "#bottom" if "bottom" in tex_map else "#top"
        f = {
            "up": {"uv": [0, 0, 16, 16], "texture": "#top"},
            "down": {"uv": [0, 0, 16, 16], "texture": bot_k},
            "north": {"uv": [0, 0, 16, 16], "texture": "#front"},
            "south": {"uv": [0, 0, 16, 16], "texture": "#side"},
            "east": {"uv": [0, 0, 16, 16], "texture": "#side"},
            "west": {"uv": [0, 0, 16, 16], "texture": "#side"},
        }
        return [{"from": [0, 0, 0], "to": [16, 16, 16], "faces": f}]
    if p in ("cross", "tinted_cross", "flower_pot_cross"):
        tk = "#cross" if "cross" in tex_map else ("#plant" if "plant" in tex_map else "#all")
        return [
            {"from": [0.8, 0, 8], "to": [15.2, 16, 8.05], "rotation": {"origin": [8, 8, 8], "axis": "y", "angle": 45},
             "faces": {"north": {"uv": [0, 0, 16, 16], "texture": tk}, "south": {"uv": [0, 0, 16, 16], "texture": tk}}},
            {"from": [0.8, 0, 8], "to": [15.2, 16, 8.05], "rotation": {"origin": [8, 8, 8], "axis": "y", "angle": -45},
             "faces": {"north": {"uv": [0, 0, 16, 16], "texture": tk}, "south": {"uv": [0, 0, 16, 16], "texture": tk}}},
        ]
    if p in ("carpet",):
        tk = "#wool" if "wool" in tex_map else ("#carpet" if "carpet" in tex_map else "#all")
        f = {d: {"uv": [0, 0, 16, 16 if d in ("up", "down") else 1], "texture": tk} for d in ("north", "south", "east", "west", "up", "down")}
        return [{"from": [0, 0, 0], "to": [16, 1, 16], "faces": f}]
    if p in ("slab", "slab_top"):
        y0, y1 = (8, 16) if p == "slab_top" else (0, 8)
        f = {
            "up": {"uv": [0, 0, 16, 16], "texture": "#top"},
            "down": {"uv": [0, 0, 16, 16], "texture": "#bottom"},
            "north": {"uv": [0, 0, 16, 8], "texture": "#side"},
            "south": {"uv": [0, 0, 16, 8], "texture": "#side"},
            "east": {"uv": [0, 0, 16, 8], "texture": "#side"},
            "west": {"uv": [0, 0, 16, 8], "texture": "#side"},
        }
        return [{"from": [0, y0, 0], "to": [16, y1, 16], "faces": f}]
    if p in ("pressure_plate_up", "pressure_plate_down"):
        tk = "#texture" if "texture" in tex_map else "#all"
        f = {d: {"uv": [0, 0, 16, 16 if d in ("up", "down") else 1], "texture": tk} for d in ("north", "south", "east", "west", "up", "down")}
        return [{"from": [1, 0, 1], "to": [15, 1, 15], "faces": f}]
    # Generic fallback cube if any texture key exists
    if tex_map:
        first_k = "#" + next(iter(tex_map.keys()))
        f = {d: {"uv": [0, 0, 16, 16], "texture": first_k} for d in ("north", "south", "east", "west", "up", "down")}
        return [{"from": [0, 0, 0], "to": [16, 16, 16], "faces": f}]
    return []


def _default_face_uv(face_name: str, fr: list[float], to: list[float]) -> list[float]:
    x0, y0, z0 = fr
    x1, y1, z1 = to
    if face_name in ("north", "south"):
        return [x0, 16.0 - y1, x1, 16.0 - y0]
    if face_name in ("east", "west"):
        return [z0, 16.0 - y1, z1, 16.0 - y0]
    return [x0, z0, x1, z1]


def _decode_armor_class_layer(class_path: Path, method_target: str = "setupOuter") -> tuple[list[dict[str, Any]], int, int] | None:
    """Decode compiled *ArmorModel.class (`setupOuter` / `setupInner`) bytecode into Blockbench Y-up bones."""
    try:
        data = class_path.read_bytes()
    except Exception:
        return None
    if len(data) < 12 or data[:4] != b"\xCA\xFE\xBA\xBE":
        return None
    pos = 8
    cp_count = struct.unpack_from(">H", data, pos)[0]
    pos += 2
    cp: list[Any] = [None] * cp_count
    i = 1
    while i < cp_count:
        tag = data[pos]
        pos += 1
        if tag == 1:
            ln = struct.unpack_from(">H", data, pos)[0]
            pos += 2
            cp[i] = ("Utf8", data[pos:pos + ln].decode("utf-8", "replace"))
            pos += ln
        elif tag in (3, 4):
            val = struct.unpack_from(">i" if tag == 3 else ">f", data, pos)[0]
            pos += 4
            cp[i] = ("Int" if tag == 3 else "Float", val)
        elif tag in (5, 6):
            val = struct.unpack_from(">q" if tag == 5 else ">d", data, pos)[0]
            pos += 8
            cp[i] = ("Long" if tag == 5 else "Double", val)
            i += 1
        elif tag in (7, 8, 16, 19, 20):
            idx = struct.unpack_from(">H", data, pos)[0]
            pos += 2
            cp[i] = (tag, idx)
        elif tag in (9, 10, 11, 12, 18):
            a, b = struct.unpack_from(">HH", data, pos)
            pos += 4
            cp[i] = (tag, a, b)
        elif tag == 15:
            pos += 3
        i += 1

    def cp_str(idx: int) -> Any:
        v = cp[idx] if 0 < idx < len(cp) else None
        if not v:
            return ""
        if v[0] == "Utf8":
            return v[1]
        if v[0] in ("Int", "Float", "Long", "Double"):
            return v[1]
        if v[0] in (7, 8):
            return cp_str(v[1])
        return ""

    def cp_ref(idx: int) -> tuple[str, str, str]:
        _, cls_i, nt_i = cp[idx]
        _, name_i, desc_i = cp[nt_i]
        return str(cp_str(cls_i)), str(cp_str(name_i)), str(cp_str(desc_i))

    pos += 6
    if_cnt = struct.unpack_from(">H", data, pos)[0]
    pos += 2 + 2 * if_cnt
    f_cnt = struct.unpack_from(">H", data, pos)[0]
    pos += 2
    for _ in range(f_cnt):
        pos += 6
        ac = struct.unpack_from(">H", data, pos)[0]
        pos += 2
        for _ in range(ac):
            aln = struct.unpack_from(">HI", data, pos)[1]
            pos += 6 + aln
    m_cnt = struct.unpack_from(">H", data, pos)[0]
    pos += 2
    code: bytes | None = None
    for _ in range(m_cnt):
        _, name_i, _, ac = struct.unpack_from(">HHHH", data, pos)
        pos += 8
        for _ in range(ac):
            aname_i, aln = struct.unpack_from(">HI", data, pos)
            pos += 6
            if cp_str(aname_i) == "Code" and cp_str(name_i) == method_target:
                clen = struct.unpack_from(">I", data, pos + 4)[0]
                code = data[pos + 8:pos + 8 + clen]
            pos += aln
    if not code:
        return None

    stack: list[Any] = []
    locs: dict[int, Any] = {}
    parts: dict[str, dict[str, Any]] = {}
    part_seq = 0
    tex_w, tex_h = 128, 128
    pc = 0
    while pc < len(code):
        op = code[pc]
        pc += 1
        if op == 0x01:
            stack.append(None)
        elif 0x02 <= op <= 0x08:
            stack.append(op - 0x03)
        elif op in (0x0B, 0x0C, 0x0D):
            stack.append(float(op - 0x0B))
        elif op == 0x10:
            stack.append(struct.unpack_from(">b", code, pc)[0])
            pc += 1
        elif op == 0x11:
            stack.append(struct.unpack_from(">h", code, pc)[0])
            pc += 2
        elif op == 0x12:
            stack.append(cp_str(code[pc]))
            pc += 1
        elif op in (0x13, 0x14):
            stack.append(cp_str(struct.unpack_from(">H", code, pc)[0]))
            pc += 2
        elif 0x1A <= op <= 0x1D:
            stack.append(locs.get(op - 0x1A))
        elif 0x2A <= op <= 0x2D:
            stack.append(locs.get(op - 0x2A))
        elif op in (0x15, 0x17, 0x19):
            stack.append(locs.get(code[pc]))
            pc += 1
        elif 0x3B <= op <= 0x3E:
            locs[op - 0x3B] = stack.pop()
        elif 0x4B <= op <= 0x4E:
            locs[op - 0x4B] = stack.pop()
        elif op in (0x36, 0x38, 0x3A):
            locs[code[pc]] = stack.pop()
            pc += 1
        elif op == 0x57:
            stack.pop()
        elif op == 0x59:
            stack.append(stack[-1])
        elif op == 0xBB:
            cname = str(cp_str(struct.unpack_from(">H", code, pc)[0]))
            pc += 2
            if "5605" in cname or "CubeDeformation" in cname:
                stack.append(("deform", 0.0))
            else:
                stack.append(("obj", cname))
        elif op in (0xB6, 0xB7, 0xB8, 0xB9):
            idx = struct.unpack_from(">H", code, pc)[0]
            pc += 2 + (2 if op == 0xB9 else 0)
            cls_n, m_n, desc = cp_ref(idx)
            arg_str = desc[1:desc.index(")")]
            nargs, ai = 0, 0
            while ai < len(arg_str):
                if arg_str[ai] == "L":
                    ai = arg_str.index(";", ai) + 1
                elif arg_str[ai] == "[":
                    ai += 1
                    continue
                else:
                    ai += 1
                nargs += 1
            args = [stack.pop() for _ in range(nargs)][::-1]
            obj = None if op == 0xB8 else stack.pop()
            if ("5605" in cls_n or "CubeDeformation" in cls_n) and m_n == "<init>" and args:
                for si in range(len(stack) - 1, -1, -1):
                    if isinstance(stack[si], tuple) and stack[si][0] == "deform":
                        stack[si] = ("deform", float(args[0]))
                        break
            elif ("5606" in cls_n or "CubeListBuilder" in cls_n) and desc.startswith("()") and op == 0xB8:
                stack.append({"u": 0, "v": 0, "mir": False, "boxes": []})
            elif ("5606" in cls_n or "CubeListBuilder" in cls_n) and desc.startswith("(II)"):
                obj["u"], obj["v"] = int(args[0]), int(args[1])
                stack.append(obj)
            elif ("5606" in cls_n or "CubeListBuilder" in cls_n) and (desc.startswith("(Z)") or (desc.startswith("()") and op == 0xB6)):
                obj["mir"] = bool(args[0]) if args else True
                stack.append(obj)
            elif ("5606" in cls_n or "CubeListBuilder" in cls_n) and "FFFFFF" in desc:
                nums = [float(a) for a in args if isinstance(a, (int, float))]
                inf = 0.0
                for a in args:
                    if isinstance(a, tuple) and a[0] == "deform":
                        inf = float(a[1])
                if len(nums) >= 6:
                    x, y, z, w, h, d = nums[:6]
                    if len(nums) >= 7:
                        inf = nums[6]
                    obj["boxes"].append({"u": obj["u"], "v": obj["v"], "mir": obj["mir"], "x": x, "y": y, "z": z, "w": w, "h": h, "d": d, "inflate": inf})
                stack.append(obj)
            elif ("5603" in cls_n or "PartPose" in cls_n) and op == 0xB8 and ("FFF)" in desc or "FFFFFF)" in desc):
                nums = [float(a) for a in args]
                stack.append(("pose", nums[:3], nums[3:6] if len(nums) >= 6 else [0.0, 0.0, 0.0]))
            elif ("5610" in cls_n or "PartDefinition" in cls_n) and desc.startswith("()"):
                parts["__root__"] = {"name": "root", "parent": None, "pos": [0.0, 0.0, 0.0], "rot": [0.0, 0.0, 0.0], "boxes": []}
                stack.append(("part", "__root__"))
            elif ("5610" in cls_n or "PartDefinition" in cls_n) and "String" in desc and len(args) >= 3:
                bname, bld, pose = str(args[0]), args[1], args[2]
                pid = f"{part_seq}:{bname}"
                part_seq += 1
                parent_id = obj[1] if isinstance(obj, tuple) and obj[0] == "part" else None
                parts[pid] = {
                    "name": bname,
                    "parent": parent_id,
                    "pos": pose[1] if (isinstance(pose, tuple) and pose[0] == "pose") else [0.0, 0.0, 0.0],
                    "rot": pose[2] if (isinstance(pose, tuple) and pose[0] == "pose") else [0.0, 0.0, 0.0],
                    "boxes": bld["boxes"] if isinstance(bld, dict) else [],
                }
                stack.append(("part", pid))
            elif ("5609" in cls_n or "LayerDefinition" in cls_n) and "II)" in desc and len(args) >= 3:
                tex_w, tex_h = int(args[1]), int(args[2])
                stack.append(("layer",))
            elif not desc.endswith(")V"):
                stack.append(("ret", m_n))
        elif op == 0xB2:
            cls_n, f_n, _ = cp_ref(struct.unpack_from(">H", code, pc)[0])
            pc += 2
            if f_n in ("field_32559", "NONE") and ("5603" in cls_n or "PartPose" in cls_n):
                stack.append(("pose", [0.0, 0.0, 0.0], [0.0, 0.0, 0.0]))
            elif f_n in ("field_27715", "NONE"):
                stack.append(("deform", 0.0))
            else:
                stack.append(("static", f_n))
        elif op == 0xB1:
            break
        else:
            break
    if len(parts) <= 1:
        return None

    abs_pos: dict[str, list[float]] = {}

    def _get_abs(pid: str) -> list[float]:
        if pid in abs_pos:
            return abs_pos[pid]
        p = parts[pid]
        px, py, pz = p["pos"]
        if p["parent"] and p["parent"] in parts:
            pp = _get_abs(p["parent"])
            res = [pp[0] + px, pp[1] + py, pp[2] + pz]
        else:
            res = [px, py, pz]
        abs_pos[pid] = res
        return res

    rad2deg = 180.0 / 3.141592653589793
    bones_out: list[dict[str, Any]] = []
    for pid, p in parts.items():
        if pid == "__root__":
            continue
        ap = _get_abs(pid)
        piv_up = [-ap[0], 24.0 - ap[1], ap[2]]
        rx, ry, rz = p["rot"]
        rot_deg = [round(-rx * rad2deg, 3), round(-ry * rad2deg, 3), round(rz * rad2deg, 3)]
        parent_name = parts[p["parent"]]["name"] if (p["parent"] and p["parent"] in parts and p["parent"] != "__root__") else None
        cubes_out = [
            {
                "origin": [round(-(ap[0] + bx["x"] + bx["w"]), 4), round(24.0 - (ap[1] + bx["y"] + bx["h"]), 4), round(ap[2] + bx["z"], 4)],
                "size": [bx["w"], bx["h"], bx["d"]],
                "uv": [bx["u"], bx["v"]],
                "inflate": bx["inflate"],
                "mirror": bx["mir"],
                "rotation": [0.0, 0.0, 0.0],
                "pivot": [round(v, 4) for v in piv_up],
                "visible": True,
            }
            for bx in p["boxes"]
        ]
        bones_out.append({
            "name": p["name"],
            "parent": parent_name,
            "pivot": [round(v, 4) for v in piv_up],
            "rotation": rot_deg,
            "scale": [1.0, 1.0, 1.0],
            "visible": True,
            "cubes": cubes_out,
        })
    return bones_out, tex_w, tex_h


def _load_humanoid_armor_model3d(
    mod_cfg: dict[str, Any],
    repo_root: Path,
    ns: str,
    target_id: str,
) -> dict[str, Any] | None:
    """Synthesize Mojang HumanoidArmorLayer 3D boxes for standard armor items (26.3 equipment or legacy layer_1/2)."""
    slot = ""
    asset_stem = ""
    hdir_s = mod_cfg.get("horizon_mod_dir")
    if hdir_s:
        ij = repo_root / hdir_s / "data" / ns / "horizon" / "item" / f"{target_id}.json"
        if ij.is_file():
            try:
                idoc = json.loads(ij.read_text("utf-8-sig"))
                eq = (idoc.get("components") or {}).get("minecraft:equippable")
                if isinstance(eq, dict):
                    slot = str(eq.get("slot") or "").lower()
                    aid = str(eq.get("asset_id") or "")
                    asset_stem = aid.split(":", 1)[-1] if aid else ""
            except Exception:
                pass
    if not slot:
        for suf, sl in (("_helmet", "head"), ("_chestplate", "chest"), ("_leggings", "legs"), ("_boots", "feet")):
            if target_id.endswith(suf):
                slot = sl
                asset_stem = target_id[:-len(suf)]
                break
    if slot not in ("head", "chest", "legs", "feet") or not asset_stem:
        return None

    mod_id_enc = urllib.parse.quote(mod_cfg["id"], safe="")
    cands = (
        [
            f"{ns}/textures/entity/equipment/humanoid_leggings/{asset_stem}.png",
            f"{ns}/textures/models/armor/{asset_stem}_armor_layer_2.png",
            f"{ns}/textures/models/armor/{asset_stem}_layer_2.png",
        ]
        if slot == "legs"
        else [
            f"{ns}/textures/entity/equipment/humanoid/{asset_stem}.png",
            f"{ns}/textures/models/armor/{asset_stem}_armor_layer_1.png",
            f"{ns}/textures/models/armor/{asset_stem}_layer_1.png",
        ]
    )
    tex_url = ""
    tex_cands: list[dict[str, Any]] = []
    first_dims: tuple[int, int] | None = None
    for src in ("horizon", "java"):
        for rel in cands:
            res = read_mod_asset(mod_cfg, repo_root, src, rel)
            if res:
                dims = _read_png_dims_bytes(res[0])
                u = f"/api/asset?mod={mod_id_enc}&src={src}&path={urllib.parse.quote(rel, safe='/')}"
                if not tex_url:
                    tex_url = u
                    first_dims = dims
                tex_cands.append({"label": f"[{src}] {rel.split('/')[-1]}", "url": u, "w": dims[0] if dims else 64, "h": dims[1] if dims else 32})
    if not tex_url:
        return None

    # If the armor uses a 1:1 custom sheet (e.g. 128x128 Archie's ADArmorModel), decode its compiled *ArmorModel.class!
    if first_dims and first_dims[0] != first_dims[1] * 2:
        jpath_s = mod_cfg.get("java_path")
        jpath = (repo_root / jpath_s) if jpath_s else None
        if jpath and jpath.is_dir():
            compact = asset_stem.replace("_", "").lower()
            c_match = next(
                (cf for cf in sorted(jpath.rglob("*ArmorModel.class")) if compact in cf.stem.lower() and "$" not in cf.stem),
                None,
            )
            if c_match:
                decoded = _decode_armor_class_layer(c_match, "setupInner" if slot == "legs" else "setupOuter")
                if decoded:
                    all_bones, tw, th = decoded
                    by_name = {b["name"]: b for b in all_bones}
                    slot_roots = {
                        "head": ("head", "hat"),
                        "chest": ("body", "left_arm", "right_arm"),
                        "legs": ("body", "left_leg", "right_leg"),
                        "feet": ("left_leg", "right_leg", "left_boot", "right_boot"),
                    }[slot]
                    keep: set[str] = set()
                    for b in all_bones:
                        cur: str | None = b["name"]
                        seen_c: set[str] = set()
                        while cur and cur not in seen_c:
                            seen_c.add(cur)
                            if cur in slot_roots:
                                keep.add(b["name"])
                                break
                            cur = by_name.get(cur, {}).get("parent")
                    slot_bones = [b for b in all_bones if b["name"] in keep]
                    # ADArmorModel.class exports `body` at y=36 (should be 24) and `left_leg`/`right_leg` at y=36 (should be 12).
                    # Shift each root subtree independently so chest, leggings, and boots all align to Steve (feet=0, waist=12, shoulders=24).
                    def _root_of(bname: str) -> str:
                        cur_n = bname
                        seen_r: set[str] = set()
                        while cur_n not in seen_r:
                            seen_r.add(cur_n)
                            par = by_name.get(cur_n, {}).get("parent")
                            if not par or par not in by_name:
                                return cur_n
                            cur_n = par
                        return bname

                    subtree_shifts: dict[str, float] = {}
                    for b in slot_bones:
                        if b.get("parent") not in by_name:
                            bn_l = b["name"].lower()
                            py = b["pivot"][1]
                            if ("leg" in bn_l or "boot" in bn_l) and py > 20.0:
                                subtree_shifts[b["name"]] = py - 12.0
                            elif bn_l == "body" and py > 28.0:
                                subtree_shifts[b["name"]] = py - 24.0
                    if subtree_shifts:
                        for b in slot_bones:
                            sy = subtree_shifts.get(_root_of(b["name"]), 0.0)
                            if sy:
                                b["pivot"][1] = round(b["pivot"][1] - sy, 4)
                                for c in b.get("cubes") or []:
                                    c["origin"][1] = round(c["origin"][1] - sy, 4)
                                    c["pivot"][1] = round(c["pivot"][1] - sy, 4)
                    if slot_bones:
                        return {
                            "entity": target_id,
                            "format": f"armor ({slot} · {c_match.stem})",
                            "coord_mode": "blockbench",
                            "tex_w": tw,
                            "tex_h": th,
                            "texture_url": tex_url,
                            "texture_candidates": tex_cands,
                            "bones": slot_bones,
                            "animations": {},
                            "visibility_bones": [],
                            "default_hidden_bones": [],
                            "variants": [],
                            "active_variant": "",
                        }
        return None

    def _mk_bone(name: str, piv: list[float], orig: list[float], size: list[float], uv: list[int], inf: float, mir: bool = False) -> dict[str, Any]:
        return {
            "name": name, "parent": None, "pivot": piv, "rotation": [0.0, 0.0, 0.0], "scale": [1.0, 1.0, 1.0], "visible": True,
            "cubes": [{"origin": orig, "size": size, "uv": uv, "inflate": inf, "mirror": mir, "rotation": [0.0, 0.0, 0.0], "pivot": piv, "visible": True}],
        }

    bones: list[dict[str, Any]] = []
    if slot == "head":
        bones.append(_mk_bone("head", [0.0, 24.0, 0.0], [-4.0, 24.0, -4.0], [8.0, 8.0, 8.0], [0, 0], 1.0))
    elif slot == "chest":
        bones.append(_mk_bone("body", [0.0, 24.0, 0.0], [-4.0, 12.0, -2.0], [8.0, 12.0, 4.0], [16, 16], 1.01))
        bones.append(_mk_bone("right_arm", [-5.0, 22.0, 0.0], [-8.0, 12.0, -2.0], [4.0, 12.0, 4.0], [40, 16], 1.0))
        bones.append(_mk_bone("left_arm", [5.0, 22.0, 0.0], [4.0, 12.0, -2.0], [4.0, 12.0, 4.0], [40, 16], 1.0, True))
    elif slot == "legs":
        bones.append(_mk_bone("body", [0.0, 24.0, 0.0], [-4.0, 12.0, -2.0], [8.0, 12.0, 4.0], [16, 16], 0.5))
        bones.append(_mk_bone("right_leg", [-2.0, 12.0, 0.0], [-4.0, 0.0, -2.0], [4.0, 12.0, 4.0], [0, 16], 0.5))
        bones.append(_mk_bone("left_leg", [2.0, 12.0, 0.0], [0.0, 0.0, -2.0], [4.0, 12.0, 4.0], [0, 16], 0.5, True))
    elif slot == "feet":
        bones.append(_mk_bone("right_leg", [-2.0, 12.0, 0.0], [-4.0, 0.0, -2.0], [4.0, 12.0, 4.0], [0, 16], 1.0))
        bones.append(_mk_bone("left_leg", [2.0, 12.0, 0.0], [0.0, 0.0, -2.0], [4.0, 12.0, 4.0], [0, 16], 1.0, True))

    return {
        "entity": target_id,
        "format": f"armor ({slot} · {asset_stem})",
        "coord_mode": "blockbench",
        "tex_w": 64,
        "tex_h": 32,
        "texture_url": tex_url,
        "texture_candidates": tex_cands,
        "bones": bones,
        "animations": {},
        "visibility_bones": [],
        "default_hidden_bones": [],
        "variants": [],
        "active_variant": "",
    }


def load_block_or_item_model3d(
    mod_cfg: dict[str, Any],
    repo_root: Path,
    kind: str,
    target_id: str,
    variant_key: str | None = None,
) -> dict[str, Any] | None:
    """Load any Minecraft Block (via blockstate + models/block/*.json) or 3D Item model into unified WebGL1 JSON."""
    mod_id_enc = urllib.parse.quote(mod_cfg["id"], safe="")
    namespaces = mod_cfg.get("namespaces") or [mod_cfg["id"]]
    ns = namespaces[0]

    variants_list: list[dict[str, Any]] = []
    chosen_model_ref = ""
    bs_rot_x = 0.0
    bs_rot_y = 0.0

    # 1. If block, inspect blockstates/<id>.json for variants
    if kind == "block":
        bs_doc = None
        for src in ("horizon", "java"):
            res = read_mod_asset(mod_cfg, repo_root, src, f"{ns}/blockstates/{target_id}.json")
            if res:
                try:
                    bs_doc = json.loads(res[0].decode("utf-8-sig"))
                    break
                except Exception:
                    pass
        if isinstance(bs_doc, dict):
            if isinstance(bs_doc.get("variants"), dict):
                for vk, vv in bs_doc["variants"].items():
                    v0 = vv[0] if isinstance(vv, list) and vv else vv
                    if isinstance(v0, dict) and isinstance(v0.get("model"), str):
                        variants_list.append({
                            "key": vk or "default",
                            "model": v0["model"],
                            "x": float(v0.get("x") or 0),
                            "y": float(v0.get("y") or 0),
                        })
            elif isinstance(bs_doc.get("multipart"), list):
                for idx, part in enumerate(bs_doc["multipart"]):
                    app = part.get("apply") if isinstance(part, dict) else None
                    a0 = app[0] if isinstance(app, list) and app else app
                    if isinstance(a0, dict) and isinstance(a0.get("model"), str):
                        variants_list.append({
                            "key": f"part_{idx}:{Path(a0['model']).name}",
                            "model": a0["model"],
                            "x": float(a0.get("x") or 0),
                            "y": float(a0.get("y") or 0),
                        })
        if variants_list:
            # Prefer a non-particle model if the first variant is a particle-only placeholder (e.g. BlockEntity egg)
            if not variant_key and variants_list[0]["model"].endswith("_particle"):
                direct_doc, _ = _read_model_json_any(mod_cfg, repo_root, f"{ns}:block/{target_id}", ns)
                if direct_doc:
                    variants_list.insert(0, {"key": "model_direct", "model": f"{ns}:block/{target_id}", "x": 0.0, "y": 0.0})
            sel = next((v for v in variants_list if v["key"] == variant_key), variants_list[0])
            chosen_model_ref = sel["model"]
            bs_rot_x = sel["x"]
            bs_rot_y = sel["y"]
        else:
            chosen_model_ref = f"{ns}:block/{target_id}"
    else:
        u_gear = load_unified_model3d(mod_cfg, repo_root, target_id, None, form=variant_key)
        if u_gear:
            return u_gear
        armor_mdl = _load_humanoid_armor_model3d(mod_cfg, repo_root, ns, target_id)
        if armor_mdl:
            return armor_mdl
        chosen_model_ref = f"{ns}:item/{target_id}"

    # 2. Walk parent chain to collect textures & elements
    tex_map: dict[str, str] = {}
    elements: list[dict[str, Any]] | None = None
    leaf_parent = ""
    cur_ref = chosen_model_ref
    src_used = ""
    for _ in range(8):
        doc, src = _read_model_json_any(mod_cfg, repo_root, cur_ref, ns)
        if not doc:
            leaf_parent = cur_ref
            break
        if not src_used:
            src_used = src
        if isinstance(doc.get("textures"), dict):
            for k, v in doc["textures"].items():
                if k not in tex_map and isinstance(v, str):
                    tex_map[k] = v
        if elements is None and isinstance(doc.get("elements"), list) and doc["elements"]:
            elements = doc["elements"]
        parent = doc.get("parent")
        if not isinstance(parent, str) or not parent:
            break
        leaf_parent = parent
        if parent.startswith("minecraft:") or parent.startswith(("block/", "item/", "builtin/")):
            break
        cur_ref = parent

    # If no model JSON existed for block, fall back to direct block PNG cube!
    if elements is None and not tex_map and kind == "block":
        for cand in (f"{ns}/textures/block/{target_id}.png", f"{ns}/textures/block/{target_id}_side.png"):
            for src in ("horizon", "java"):
                if read_mod_asset(mod_cfg, repo_root, src, cand):
                    tex_map["all"] = f"{ns}:block/{Path(cand).stem}"
                    leaf_parent = "minecraft:block/cube_all"
                    src_used = src
                    break
            if tex_map:
                break

    if not elements:
        # For items with 3D Attachable / 3D Armor / Curio wearable Java models, delegate to unified 3D loader!
        if kind == "item":
            u_item = load_unified_model3d(mod_cfg, repo_root, target_id, None, form=variant_key)
            if u_item:
                return u_item
            if leaf_parent.replace("minecraft:", "") in ("item/generated", "item/handheld", "item/handheld_rod", "builtin/generated"):
                return None
        elements = _builtin_parent_elements(leaf_parent or "cube_all", tex_map)

    if not elements:
        return None

    # 3. Convert elements -> unified bones (centered X/Z in [-8..8], Y in [0..16])
    bones_out: list[dict[str, Any]] = []
    if bs_rot_x or bs_rot_y:
        # Minecraft blockstates apply clockwise rotations around +X / +Y (negative in right-handed WebGL)
        bones_out.append({
            "name": "blockstate_root",
            "parent": None,
            "pivot": [0.0, 8.0, 0.0],
            "rotation": [-bs_rot_x, -bs_rot_y, 0.0],
            "scale": [1.0, 1.0, 1.0],
            "visible": True,
            "cubes": [],
        })
    root_parent = "blockstate_root" if (bs_rot_x or bs_rot_y) else None
    all_tex_urls: list[str] = []

    for idx, el in enumerate(elements):
        if not isinstance(el, dict):
            continue
        fr = [float(v) for v in (el.get("from") or [0, 0, 0])]
        to = [float(v) for v in (el.get("to") or [16, 16, 16])]
        size = [max(0.01, to[0] - fr[0]), max(0.01, to[1] - fr[1]), max(0.01, to[2] - fr[2])]
        # Center block X and Z around 0 (`-8..+8`), keep Y `0..16` above ground grid
        orig = [fr[0] - 8.0, fr[1], fr[2] - 8.0]

        el_rot = el.get("rotation") if isinstance(el.get("rotation"), dict) else None
        piv = [0.0, 0.0, 0.0]
        rot = [0.0, 0.0, 0.0]
        if el_rot:
            ro = el_rot.get("origin") or [8, 8, 8]
            piv = [float(ro[0]) - 8.0, float(ro[1]), float(ro[2]) - 8.0]
            ang = float(el_rot.get("angle") or 0.0)
            ax = str(el_rot.get("axis") or "y").lower()
            if ax == "x":
                rot = [ang, 0.0, 0.0]
            elif ax == "y":
                rot = [0.0, ang, 0.0]
            elif ax == "z":
                rot = [0.0, 0.0, ang]

        faces_raw = el.get("faces") if isinstance(el.get("faces"), dict) else {}
        faces_out: dict[str, Any] = {}
        for fn in ("north", "south", "east", "west", "up", "down"):
            fobj = faces_raw.get(fn)
            if not isinstance(fobj, dict):
                continue
            tref = str(fobj.get("texture") or "")
            turl = _resolve_tex_url(mod_cfg, repo_root, tref, tex_map, ns, mod_id_enc)
            if turl and turl not in all_tex_urls:
                all_tex_urls.append(turl)
            uv = fobj.get("uv")
            if isinstance(uv, list) and len(uv) == 4:
                fuv = [float(v) for v in uv]
            else:
                fuv = _default_face_uv(fn, fr, to)
            faces_out[fn] = {
                "uv": fuv,
                "rot": float(fobj.get("rotation") or 0.0),
                "tex_url": turl,
            }
        bones_out.append({
            "name": str(el.get("name") or f"element_{idx}"),
            "parent": root_parent,
            "pivot": piv,
            "rotation": rot,
            "visible": True,
            "cubes": [{
                "origin": orig,
                "size": size,
                "inflate": 0.0,
                "mirror": False,
                "rotation": None,
                "pivot": None,
                "faces": faces_out,
                "uv": None,
                "visible": True,
            }],
        })

    return {
        "entity": target_id,
        "kind": kind,
        "coord_mode": "block",
        "format": f"minecraft {kind} ({src_used or 'json'} · {len(elements)} elements)",
        "tex_w": 16,
        "tex_h": 16,
        "texture_url": all_tex_urls[0] if all_tex_urls else "",
        "texture_candidates": [{"label": Path(urllib.parse.unquote(u)).name, "url": u} for u in all_tex_urls[:8]],
        "variants": [{"key": v["key"], "label": v["key"]} for v in variants_list[:24]],
        "active_variant": variant_key or (variants_list[0]["key"] if variants_list else ""),
        "bones": bones_out,
        "animations": {},
        "visibility_bones": [],
        "hitbox": [1.0, 1.0] if kind == "block" else None,
        "rust_code": "",
    }


# ---------------------------------------------------------------------------
# Visual Catalog Builder (Entities, Items, Blocks, Effects, Particles, Sounds)
# ---------------------------------------------------------------------------

def build_visual_catalog(
    mod_cfg: dict[str, Any],
    repo_root: Path,
    blueprint: dict[str, Any] | None,
    pillars: dict[str, Any] | None = None,
) -> dict[str, Any]:
    """Build lightweight visual catalog for the Visual Gallery & Port Workbench tab."""
    mod_id = mod_cfg["id"]
    mod_id_enc = urllib.parse.quote(mod_id, safe="")
    namespaces = mod_cfg.get("namespaces") or (blueprint.get("namespaces") if blueprint else []) or []
    primary_ns = namespaces[0] if namespaces else mod_id
    hdir = (repo_root / mod_cfg["horizon_mod_dir"]) if mod_cfg.get("horizon_mod_dir") else None
    jpath_s = mod_cfg.get("java_path")
    jpath = (Path(jpath_s) if Path(jpath_s).is_absolute() else (repo_root / jpath_s)) if jpath_s else None

    def _aurl(src: str, rel: str) -> str:
        return f"/api/asset?mod={mod_id_enc}&src={src}&path={urllib.parse.quote(rel, safe='/')}"

    # Horizon ported sets
    h_ents: set[str] = set()
    h_items: set[str] = set()
    h_blocks: set[str] = set()
    h_effects: dict[str, dict[str, Any]] = {}
    h_sounds: dict[str, Any] = {}
    h_lang: dict[str, str] = {}
    h_astemir_stems: set[str] = set()
    h_attach_stems: set[str] = set()
    h_pngs: set[str] = set()
    h_particles: dict[str, dict[str, Any]] = {}

    if hdir and hdir.is_dir():
        for ns in namespaces:
            dd = hdir / "data" / ns / "horizon"
            for sub, dest in (("entity_type", h_ents), ("item", h_items), ("block", h_blocks)):
                kd = dd / sub
                if kd.is_dir():
                    dest.update(p.stem for p in kd.glob("*.json"))
            ed = dd / "mob_effect"
            if ed.is_dir():
                for ef in ed.glob("*.json"):
                    try:
                        h_effects[ef.stem] = json.loads(ef.read_text("utf-8-sig"))
                    except Exception:
                        h_effects[ef.stem] = {}
            ad = hdir / "assets" / ns
            if ad.is_dir():
                am_att = ad / "models" / "attachable"
                if am_att.is_dir():
                    h_attach_stems.update(p.stem for p in am_att.glob("*.json"))
                sj = ad / "sounds.json"
                if sj.is_file():
                    try:
                        h_sounds.update({f"{ns}:{k}": v for k, v in json.loads(sj.read_text("utf-8-sig")).items()})
                    except Exception:
                        pass
                lf = ad / "lang" / "en_us.json"
                if lf.is_file():
                    try:
                        h_lang.update(json.loads(lf.read_text("utf-8-sig")))
                    except Exception:
                        pass
                em = ad / "models" / "entity"
                if em.is_dir():
                    h_astemir_stems.update(p.stem for p in em.glob("*.json"))
                td = ad / "textures"
                if td.is_dir():
                    for pf in td.rglob("*.png"):
                        h_pngs.add(f"{ns}/{pf.relative_to(td).as_posix()}")
                pd = ad / "particles"
                if pd.is_dir():
                    for pf in pd.rglob("*.json"):
                        try:
                            pdoc = json.loads(pf.read_text("utf-8-sig"))
                            if isinstance(pdoc, dict) and "particle_effect" in pdoc:
                                desc = pdoc["particle_effect"].get("description", {})
                                ident = desc.get("identifier", f"{ns}:{pf.stem}")
                                tex = desc.get("basic_render_parameters", {}).get("texture", "")
                                h_particles[ident] = {"kind": "bedrock", "texture": tex}
                            elif isinstance(pdoc, dict) and isinstance(pdoc.get("textures"), list):
                                h_particles[f"{ns}:{pf.stem}"] = {"kind": "vanilla", "textures": pdoc["textures"]}
                        except Exception:
                            pass

    # Pre-index Citadel Model*.java stems once (fast!)
    citadel_model_stems: set[str] = set()
    if jpath and jpath.is_dir():
        for mf in jpath.rglob("Model*.java"):
            citadel_model_stems.add(mf.stem[5:].lower())
        for mf in jpath.rglob("*Model.java"):
            citadel_model_stems.add(mf.stem[:-5].lower())

    j_pngs = set((blueprint.get("png_hashes") or {}).keys()) if blueprint else set()
    j_lang = (blueprint.get("java_lang_en") or {}) if blueprint else {}
    j_spawn_eggs = (blueprint.get("spawn_eggs") or {}) if blueprint else {}
    j_astemir = (blueprint.get("astemir_models") or {}) if blueprint else {}
    j_gecko = (blueprint.get("geckolib_models") or {}) if blueprint else {}
    j_gecko_anims = (blueprint.get("geckolib_animations") or {}) if blueprint else {}
    j_hitboxes = (blueprint.get("entity_hitboxes") or {}) if blueprint else {}
    j_citadel_anims = (blueprint.get("citadel_animations") or {}) if blueprint else {}

    def _label(key: str, fallback: str) -> str:
        return h_lang.get(key) or j_lang.get(key) or fallback.replace("_", " ").title()

    def _egg_icon(eid: str) -> str:
        # 1. Prefer Modded Omelet spawn egg resource pack when available (fixes flat/placeholder mod eggs like artifacts:mimic)
        om = find_omelet_spawn_egg(repo_root, primary_ns, eid, with_bytes=False)
        if om:
            return _aurl("omelet", om["asset_key"])
        # 2. Fallback to real mod spawn egg texture PNG if it exists (Horizon or Java)
        for cand in (f"{primary_ns}/item/{eid}_spawn_egg.png", f"{primary_ns}/item/spawn_egg_{eid}.png"):
            if cand in h_pngs:
                return _aurl("horizon", f"{primary_ns}/textures/{cand.split('/', 1)[1]}")
            if cand in j_pngs:
                return _aurl("java", f"{primary_ns}/textures/{cand.split('/', 1)[1]}")
        # 3. Otherwise crisp Minecraft spawn egg SVG tinted with Java exact colors (or deterministic hash)
        cols = j_spawn_eggs.get(eid)
        if cols and len(cols) >= 2:
            return f"/api/egg_svg?c1={urllib.parse.quote(cols[0])}&c2={urllib.parse.quote(cols[1])}"
        h_hex = hashlib.md5(eid.encode("utf-8")).hexdigest()
        return f"/api/egg_svg?c1=%23{h_hex[:6]}&c2=%23{h_hex[6:12]}"

    def _resolve_model_icon(kind_dir: str, obj_id: str) -> str:
        """Follow models/<kind>/<id>.json -> parent -> blockstate to pull the REAL pixel-art icon for slabs, stairs, walls, sharestones & custom items!"""
        refs_to_try = [f"{primary_ns}:{kind_dir}/{obj_id}"]
        if kind_dir == "item" and obj_id.endswith(("_hand", "_gui", "_icon", "_2d", "_3d", "_empty")):
            base_id = re.sub(r"_(?:hand|gui|icon|2d|3d|empty)$", "", obj_id)
            if base_id:
                refs_to_try.append(f"{primary_ns}:item/{base_id}")
        if kind_dir == "block":
            # Also peek at blockstates/<id>.json first variant model!
            for src in ("horizon", "java"):
                bs_raw = read_mod_asset(mod_cfg, repo_root, src, f"{primary_ns}/blockstates/{obj_id}.json")
                if bs_raw:
                    try:
                        bs_doc = json.loads(bs_raw[0].decode("utf-8-sig"))
                        if isinstance(bs_doc, dict) and isinstance(bs_doc.get("variants"), dict):
                            v0 = next(iter(bs_doc["variants"].values()), None)
                            if isinstance(v0, list) and v0:
                                v0 = v0[0]
                            if isinstance(v0, dict) and isinstance(v0.get("model"), str):
                                refs_to_try.append(v0["model"])
                    except Exception:
                        pass
                    break
            refs_to_try.append(f"{primary_ns}:item/{obj_id}")

        for start_ref in refs_to_try:
            tex_map: dict[str, str] = {}
            cur = start_ref
            for _ in range(5):
                doc, _ = _read_model_json_any(mod_cfg, repo_root, cur, primary_ns)
                if not doc:
                    break
                if isinstance(doc.get("textures"), dict):
                    for k, v in doc["textures"].items():
                        if k not in tex_map and isinstance(v, str):
                            tex_map[k] = v
                par = doc.get("parent")
                if not isinstance(par, str) or par.startswith(("minecraft:", "block/", "item/", "builtin/")):
                    break
                cur = par
            if tex_map:
                for pref_k in ("layer0", "all", "side", "front", "top", "end", "wool", "cross", "plant", "texture", "0", "particle"):
                    if pref_k in tex_map:
                        u = _resolve_tex_url(mod_cfg, repo_root, tex_map[pref_k], tex_map, primary_ns, mod_id_enc)
                        if u:
                            return u
                for tv in tex_map.values():
                    u = _resolve_tex_url(mod_cfg, repo_root, tv, tex_map, primary_ns, mod_id_enc)
                    if u:
                        return u
        return ""

    # --- 1. Entities & Projectiles ---
    all_ent_ids = sorted(set(h_ents) | set((blueprint.get("registered_entities") or []) if blueprint else []))
    # Also include non-baby orphan entity models (e.g. sculkraptor_nest, sculkraptor_projectile, therimoss_projectile)
    for stem in sorted(h_astemir_stems):
        if not stem.endswith(("_baby", "_adult")) and stem not in all_ent_ids:
            all_ent_ids.append(stem)
    all_ent_ids = sorted(set(all_ent_ids))
    entities_out: list[dict[str, Any]] = []
    projectiles_out: list[dict[str, Any]] = []
    proj_suffixes = ("_projectile", "_spit", "_arrow", "_orb", "_star", "_spark", "_glaive", "_beam", "_shot", "_bolt", "_egg", "_hook", "_dart", "_ball")
    citadel_special = {"centipede_head", "centipede_body", "centipede_tail", "tendon_segment", "gust", "underminer"}
    mob_profs = (pillars.get("mob_profiles") or {}) if pillars else {}
    mob_profs_compact = {k.replace("_", "").lower(): v for k, v in mob_profs.items()}
    mesh_def_items = discover_mesh_definition_items(jpath) if jpath and jpath.is_dir() else {}
    for eid in all_ent_ids:
        if eid.endswith("_part"):
            continue
        eb = (blueprint.get("entity_behaviors") or {}).get(eid, {}) if blueprint else {}
        is_proj = bool(eb.get("projectile")) or eid.endswith(proj_suffixes)
        e_comp = eid.replace("_", "")
        am_info = j_astemir.get(f"{primary_ns}:{eid}")
        gk_anim_info = j_gecko_anims.get(f"{primary_ns}:{eid}") or {}
        anim_cnt = len((am_info or {}).get("animations") or {}) + len(gk_anim_info.get("animations") or {}) + len(j_citadel_anims.get(eid) or {})
        has_citadel_any = (
            e_comp in citadel_model_stems
            or eid in citadel_special
            or any(s.startswith(e_comp) and s[len(e_comp):] in ("head", "body", "small", "medium", "large", "baby", "depressurized") for s in citadel_model_stems)
        )
        has_baby = (
            f"{eid}_baby" in h_astemir_stems
            or f"{primary_ns}:{eid}_baby" in j_astemir
            or f"{primary_ns}:{eid}_baby" in j_gecko
            or f"{e_comp}baby" in citadel_model_stems
        )
        has_3d = (
            eid in h_astemir_stems
            or f"{primary_ns}:{eid}" in j_astemir
            or f"{primary_ns}:{eid}" in j_gecko
            or has_citadel_any
        )
        ent_info = (blueprint.get("entities") or {}).get(eid, {}) if blueprint else {}
        stats = ent_info.get("stats") or {}
        hb = j_hitboxes.get(eid)
        meta_bits: list[str] = []
        if has_baby:
            meta_bits.append("Lớn + Baby")
        if stats.get("max_health"):
            meta_bits.append(f"HP {stats['max_health']:g}")
        if stats.get("attack_damage"):
            meta_bits.append(f"ATK {stats['attack_damage']:g}")
        if hb:
            meta_bits.append(f"Box {hb[0]:g}×{hb[1]:g}")
        if anim_cnt:
            meta_bits.append(f"{anim_cnt} anims")
        prof = mob_profs.get(eid) or mob_profs_compact.get(e_comp)
        if prof:
            if prof.get("ai_total_count"):
                meta_bits.append(f"AI {prof.get('ai_ported_count', 0)}/{prof['ai_total_count']}")
            elif prof.get("ai_goal_count"):
                meta_bits.append(f"{prof['ai_goal_count']} AI")
            if prof.get("render_layers"):
                meta_bits.append(f"{len(prof['render_layers'])} layers")
        entry = {
            "id": eid,
            "name": _label(f"entity.{primary_ns}.{eid}", eid),
            "ported": (eid in h_ents) or (eid in h_astemir_stems),
            "icon": _egg_icon(eid),
            "has_3d": has_3d,
            "has_baby": has_baby,
            "anim_count": anim_cnt,
            "meta": " · ".join(meta_bits),
            "profile": prof,
            "kind": "projectile" if is_proj else "entity",
        }
        if is_proj:
            projectiles_out.append(entry)
        else:
            entities_out.append(entry)

    # --- 2. Items (including 3D Armor / Attachable / Curio wearable flags!) ---
    armor_stems = {
        re.sub(r"^(?:model)|(?:itemmodel|model)$", "", am.lower())
        for am in ((pillars.get("armor_models") or []) if pillars else [])
    }
    attach_all = set(h_attach_stems) | set((pillars.get("attachables") or []) if pillars else [])
    all_item_ids = sorted((set(h_items) | set((blueprint.get("items") or {}).keys() if blueprint else [])) - {"tab_icon"})
    j_item_tex = (blueprint.get("item_model_textures") or {}) if blueprint else {}
    items_out: list[dict[str, Any]] = []
    for iid in all_item_ids:
        if not re.match(r"^[a-z0-9_]+$", iid):
            continue
        icon_url = ""
        if f"{primary_ns}/item/{iid}.png" in h_pngs:
            icon_url = _aurl("horizon", f"{primary_ns}/textures/item/{iid}.png")
        elif f"{primary_ns}:{iid}" in j_item_tex:
            tref = j_item_tex[f"{primary_ns}:{iid}"].get("texture_ref", "")
            if ":" in tref:
                tns, tp = tref.split(":", 1)
                icon_url = _aurl("java", f"{tns}/textures/{tp}.png")
        elif f"{primary_ns}/item/{iid}.png" in j_pngs:
            icon_url = _aurl("java", f"{primary_ns}/textures/item/{iid}.png")
        elif f"{primary_ns}/block/{iid}.png" in h_pngs:
            icon_url = _aurl("horizon", f"{primary_ns}/textures/block/{iid}.png")
        elif f"{primary_ns}/block/{iid}.png" in j_pngs:
            icon_url = _aurl("java", f"{primary_ns}/textures/block/{iid}.png")
        elif iid.endswith("_spawn_egg") or iid.startswith("spawn_egg_"):
            mob_k = iid.replace("spawn_egg_", "").replace("_spawn_egg", "")
            icon_url = _egg_icon(mob_k)
        if not icon_url:
            icon_url = _resolve_model_icon("item", iid)
        icomp = iid.replace("_", "")
        in_mesh_defs = (iid in mesh_def_items) or (_MESH_ITEM_ALIASES.get(iid, "") in mesh_def_items)
        is_std_armor = iid.endswith(("_helmet", "_chestplate", "_leggings", "_boots"))
        item_has_3d = (
            iid in attach_all
            or (iid == "lush_mace" and "lushsaur_mace" in attach_all)
            or (iid == "tarantula_hawk_elytra" and "amelytra" in armor_stems)
            or icomp in armor_stems
            or in_mesh_defs
            or is_std_armor
        )
        items_out.append({
            "id": iid,
            "name": _label(f"item.{primary_ns}.{iid}", iid),
            "ported": (iid in h_items) or (iid in h_blocks) or (iid == "guidebook" and "dinosaur_guidebook" in h_items),
            "icon": icon_url,
            "has_3d": item_has_3d,
            "meta": ("Phụ kiện 3D" if in_mesh_defs else ("Giáp 3D" if is_std_armor else ("Giáp / 3D" if item_has_3d else ""))),
            "kind": "item",
        })

    # --- 3. Blocks ---
    all_block_ids = sorted(set(h_blocks) | set((blueprint.get("blocks") or {}).keys() if blueprint else []))
    blocks_out: list[dict[str, Any]] = []
    for bid in all_block_ids:
        icon_url = ""
        for cand in (
            f"{primary_ns}/block/{bid}.png",
            f"{primary_ns}/block/{bid}_top.png",
            f"{primary_ns}/block/{bid}_side.png",
            f"{primary_ns}/item/{bid}.png",
            f"{primary_ns}/entity/{bid}.png",
        ):
            if cand in h_pngs:
                icon_url = _aurl("horizon", f"{primary_ns}/textures/{cand.split('/', 1)[1]}")
                break
            if cand in j_pngs:
                icon_url = _aurl("java", f"{primary_ns}/textures/{cand.split('/', 1)[1]}")
                break
        if not icon_url:
            icon_url = _resolve_model_icon("block", bid)
        if not icon_url:
            # Handle BlockEntity-rendered blocks whose textures live in subfolders (e.g. `entity/end_pirate/anchor.png`)
            b_parts = bid.split("_")
            sub_tails = [f"/{bid}.png"]
            if len(b_parts) >= 3:
                sub_tails.append(f"/{'_'.join(b_parts[:2])}/{'_'.join(b_parts[2:])}.png")
            for png_src, png_set in (("horizon", h_pngs), ("java", j_pngs)):
                hit_p = next((p for p in png_set if any(p.endswith(st) for st in sub_tails)), None)
                if hit_p:
                    icon_url = _aurl(png_src, f"{primary_ns}/textures/{hit_p.split('/', 1)[1]}")
                    break
        jb = (blueprint.get("blocks") or {}).get(bid, {}) if blueprint else {}
        meta = f"hard={jb['hardness']:g}" if "hardness" in jb else ""
        blocks_out.append({
            "id": bid,
            "name": _label(f"block.{primary_ns}.{bid}", bid),
            "ported": bid in h_blocks,
            "icon": icon_url,
            "has_3d": True,
            "meta": meta,
            "kind": "block",
        })

    # --- 4. Mob Effects ---
    all_eff_ids = sorted(set(h_effects.keys()) | set((blueprint.get("mob_effects") or {}).keys() if blueprint else []))
    effects_out: list[dict[str, Any]] = []
    for eid in all_eff_ids:
        icon_url = ""
        if f"{primary_ns}/mob_effect/{eid}.png" in h_pngs:
            icon_url = _aurl("horizon", f"{primary_ns}/textures/mob_effect/{eid}.png")
        elif f"{primary_ns}/mob_effect/{eid}.png" in j_pngs:
            icon_url = _aurl("java", f"{primary_ns}/textures/mob_effect/{eid}.png")
        je = (blueprint.get("mob_effects") or {}).get(eid, {}) if blueprint else {}
        col = je.get("color") if je.get("color") is not None else (h_effects.get(eid) or {}).get("color")
        col_hex = f"#{int(col) & 0xFFFFFF:06x}" if isinstance(col, int) else "#64748b"
        effects_out.append({
            "id": eid,
            "name": _label(f"effect.{primary_ns}.{eid}", eid),
            "ported": eid in h_effects,
            "icon": icon_url,
            "color": col_hex,
            "meta": str(je.get("category") or (h_effects.get(eid) or {}).get("category") or ""),
            "kind": "effect",
        })

    # --- 5. Particles (both Bedrock & Vanilla!) ---
    particles_out: list[dict[str, Any]] = []
    j_vparts = (blueprint.get("vanilla_particles") or {}) if blueprint else {}
    j_bparts = (blueprint.get("particles") or {}) if blueprint else {}
    all_p_ids = sorted(set(h_particles.keys()) | set(j_vparts.keys()) | set(j_bparts.keys()))
    for pid in all_p_ids[:120]:
        pns, pstem = pid.split(":", 1) if ":" in pid else (primary_ns, pid)
        ported = pid in h_particles
        icon_url = ""
        frames: list[str] = []
        vp = j_vparts.get(pid)
        hp = h_particles.get(pid)
        if hp and hp.get("kind") == "bedrock" and hp.get("texture"):
            tpath = str(hp["texture"]).replace("textures/", "")
            if not tpath.endswith(".png"):
                tpath += ".png"
            icon_url = _aurl("horizon", f"{pns}/textures/{tpath}")
        elif vp and vp.get("textures"):
            for tf in vp["textures"][:8]:
                tns, tp = tf.split(":", 1) if ":" in tf else (pns, tf)
                src = "horizon" if f"{tns}/particle/{tp}.png" in h_pngs else "java"
                frames.append(_aurl(src, f"{tns}/textures/particle/{tp}.png"))
            icon_url = frames[0] if frames else ""
        elif f"{pns}/particle/{pstem}.png" in h_pngs:
            icon_url = _aurl("horizon", f"{pns}/textures/particle/{pstem}.png")
        elif f"{pns}/particle/{pstem}.png" in j_pngs:
            icon_url = _aurl("java", f"{pns}/textures/particle/{pstem}.png")
        particles_out.append({
            "id": pid,
            "name": pstem.replace("_", " ").title(),
            "ported": ported,
            "icon": icon_url,
            "frames": frames,
            "meta": "bedrock" if (pid in j_bparts or (hp and hp.get("kind") == "bedrock")) else f"vanilla ({len(frames)} frames)",
            "kind": "particle",
        })

    # --- 6. Sounds (with playable .ogg URL!) ---
    j_sounds = (blueprint.get("sounds_json") or {}) if blueprint else {}
    all_s_ids = sorted(set(h_sounds.keys()) | set(j_sounds.keys()))
    sounds_out: list[dict[str, Any]] = []
    for sid in all_s_ids[:180]:
        sns = sid.split(":", 1)[0]
        ported = sid in h_sounds
        body = h_sounds.get(sid) if ported else j_sounds.get(sid)
        audio_url = ""
        if isinstance(body, dict) and isinstance(body.get("sounds"), list) and body["sounds"]:
            s0 = body["sounds"][0]
            sname = s0 if isinstance(s0, str) else (s0.get("name", "") if isinstance(s0, dict) else "")
            if sname and not (isinstance(s0, dict) and s0.get("type") == "event"):
                ens, epath = sname.split(":", 1) if ":" in sname else (sns, sname)
                audio_url = _aurl("horizon" if ported else "java", f"{ens}/sounds/{epath}.ogg")
        sounds_out.append({
            "id": sid,
            "name": sid.split(":", 1)[-1],
            "ported": ported,
            "audio": audio_url,
            "kind": "sound",
        })

    # --- 7. Abilities, Enchantments, Potions & Curios Slots (from Universal Pillars) ---
    extras_out: list[dict[str, Any]] = []
    if pillars:
        rust_low_cat = ""
        for rf in mod_cfg.get("rust_files") or []:
            rp = repo_root / rf
            if rp.is_file():
                try:
                    rust_low_cat += "\n" + rp.read_text("utf-8", errors="replace").lower()
                except Exception:
                    pass
        for sid, sinfo in sorted((pillars.get("curios_slots") or {}).items()):
            s_ico = ""
            for cand in (f"{primary_ns}/slot/empty_{sid}_slot.png", f"curios/gui/curios/slot_{sid}.png", f"curios/slot/empty_{sid}_slot.png"):
                if cand in h_pngs:
                    s_ico = _aurl("horizon", f"{cand.split('/', 1)[0]}/textures/{cand.split('/', 1)[1]}")
                    break
                if cand in j_pngs:
                    s_ico = _aurl("java", f"{cand.split('/', 1)[0]}/textures/{cand.split('/', 1)[1]}")
                    break
            slot_json_ported = bool(
                hdir
                and any((hdir / "data" / ns / "curios" / "slots" / f"{sid}.json").is_file() for ns in namespaces)
            )
            extras_out.append({
                "id": f"slot:{sid}",
                "name": f"Curio Slot: {sid.title()}",
                "ported": (sid.lower() in rust_low_cat) or slot_json_ported,
                "icon": s_ico,
                "meta": f"size={sinfo.get('size', 1)} · cosmetic={'yes' if sinfo.get('add_cosmetic') else 'no'}",
                "kind": "extra",
            })
        for ab in (pillars.get("abilities") or [])[:80]:
            ab_ico = ""
            if f"{primary_ns}/abilities/{ab}.png" in h_pngs:
                ab_ico = _aurl("horizon", f"{primary_ns}/textures/abilities/{ab}.png")
            elif f"{primary_ns}/abilities/{ab}.png" in j_pngs:
                ab_ico = _aurl("java", f"{primary_ns}/textures/abilities/{ab}.png")
            ab_low = ab.lower()
            extras_out.append({
                "id": f"ability:{ab}",
                "name": ab.replace("_", " ").title(),
                "ported": (ab_low in rust_low_cat) or (ab_low.replace("_", "") in rust_low_cat),
                "icon": ab_ico,
                "meta": "Kỹ năng / Ability",
                "kind": "extra",
            })
        for enc in (pillars.get("enchantments") or []):
            extras_out.append({
                "id": f"enchant:{enc}",
                "name": _label(f"enchantment.{primary_ns}.{enc}", enc),
                "ported": (enc.lower() in rust_low_cat),
                "icon": "",
                "meta": "Phù phép (Enchantment)",
                "kind": "extra",
            })
        for pot in (pillars.get("potions") or []):
            extras_out.append({
                "id": f"potion:{pot}",
                "name": pot.replace("_", " ").title(),
                "ported": (pot.lower() in rust_low_cat),
                "icon": "",
                "meta": "Thuốc pha (Potion)",
                "kind": "extra",
            })

    return {
        "mod_id": mod_id,
        "namespace": primary_ns,
        "omelet_pack": get_omelet_status(repo_root),
        "entities": entities_out,
        "projectiles": projectiles_out,
        "items": items_out,
        "blocks": blocks_out,
        "effects": effects_out,
        "particles": particles_out,
        "sounds": sounds_out,
        "extras": extras_out,
    }


# ---------------------------------------------------------------------------
# UI & Screens Catalog + Interactive GUI Texture / Slot / Guidebook Inspector
# ---------------------------------------------------------------------------

def _png_dimensions(raw: bytes) -> tuple[int, int]:
    """Read PNG (width, height) directly from IHDR header (zero external deps)."""
    if len(raw) >= 24 and raw[:8] == b"\x89PNG\r\n\x1a\n":
        w, h = struct.unpack_from(">II", raw, 16)
        return int(w), int(h)
    return 0, 0


def build_ui_screens_catalog(
    mod_cfg: dict[str, Any],
    repo_root: Path,
    blueprint: dict[str, Any] | None = None,
) -> dict[str, Any]:
    """Discover every GUI Screen / Menu class and every `textures/gui/**/*.png` across Horizon & Java."""
    mod_id = mod_cfg["id"]
    mod_id_enc = urllib.parse.quote(mod_id, safe="")
    namespaces = mod_cfg.get("namespaces") or (blueprint.get("namespaces") if blueprint else []) or [mod_id]
    primary_ns = namespaces[0]
    hdir = (repo_root / mod_cfg["horizon_mod_dir"]) if mod_cfg.get("horizon_mod_dir") else None
    jpath_s = mod_cfg.get("java_path")
    jpath = (Path(jpath_s) if Path(jpath_s).is_absolute() else (repo_root / jpath_s)) if jpath_s else None

    def _aurl(src: str, rel: str) -> str:
        return f"/api/asset?mod={mod_id_enc}&src={src}&path={urllib.parse.quote(rel, safe='/')}"

    # 1. Read combined Rust text for ported-screen detection
    rust_lower = ""
    for rf in mod_cfg.get("rust_files") or []:
        rp = repo_root / rf
        if rp.is_file():
            try:
                rust_lower += "\n" + rp.read_text("utf-8", errors="replace").lower()
            except Exception:
                pass

    # 2. Collect ALL GUI, HUD, Abilities, Synergies, Slot & Rune textures (including cross-namespace assets like ramcompat->relics!)
    gui_map: dict[str, dict[str, Any]] = {}
    ui_subfolders = (
        ("textures/gui", ""),
        ("textures/hud", "hud"),
        ("textures/abilities", "abilities"),
        ("textures/synergies", "synergies"),
        ("textures/slot", "slot"),
        ("waystone_runes", "waystone_runes"),
    )

    def _add_ui_tex(src: str, ns: str, sub_root: str, grp_pref: str, rel_sub: str, raw: bytes) -> None:
        w, h = _png_dimensions(raw)
        disp_id = f"{grp_pref}/{rel_sub}" if grp_pref else rel_sub
        if ns not in namespaces:
            disp_id = f"{ns}:{disp_id}"
        key = f"{ns}/{sub_root}/{rel_sub}"
        url = _aurl(src, f"{ns}/{sub_root}/{rel_sub}")
        grp = grp_pref if grp_pref else (rel_sub.split("/")[0] if "/" in rel_sub else "root")
        if ns not in namespaces:
            grp = f"{ns}:{grp}"
        if key in gui_map:
            if src == "java":
                gui_map[key]["in_java"] = True
                gui_map[key]["java_url"] = url
            else:
                gui_map[key]["ported"] = True
                gui_map[key]["url"] = url
        else:
            gui_map[key] = {
                "id": disp_id,
                "ns": ns,
                "group": grp,
                "ported": (src == "horizon"),
                "in_java": (src == "java"),
                "width": w,
                "height": h,
                "size": len(raw),
                "url": url,
                "java_url": url if src == "java" else "",
            }

    if hdir and hdir.is_dir():
        ad_root = hdir / "assets"
        if ad_root.is_dir():
            for ns_dir in sorted(ad_root.iterdir()):
                if not ns_dir.is_dir() or ns_dir.name == "minecraft":
                    continue
                for sub_root, grp_pref in ui_subfolders:
                    gd = ns_dir / sub_root
                    if gd.is_dir():
                        for pf in sorted(gd.rglob("*.png")):
                            _add_ui_tex("horizon", ns_dir.name, sub_root, grp_pref, pf.relative_to(gd).as_posix(), pf.read_bytes())

    if jpath and jpath.exists():
        if jpath.is_file() and jpath.suffix.lower() in (".jar", ".zip"):
            try:
                with zipfile.ZipFile(jpath, "r") as zf:
                    for zn in sorted(zf.namelist()):
                        if not (zn.startswith("assets/") and zn.endswith(".png")):
                            continue
                        parts_z = zn.split("/", 2)
                        if len(parts_z) < 3 or parts_z[1] == "minecraft":
                            continue
                        zns, ztail = parts_z[1], parts_z[2]
                        for sub_root, grp_pref in ui_subfolders:
                            pref = sub_root + "/"
                            if ztail.startswith(pref):
                                _add_ui_tex("java", zns, sub_root, grp_pref, ztail[len(pref):], zf.read(zn))
                                break
            except Exception:
                pass
        elif jpath.is_dir():
            for rr in find_java_resource_roots(jpath):
                ad_root = rr / "assets"
                if not ad_root.is_dir():
                    continue
                for ns_dir in sorted(ad_root.iterdir()):
                    if not ns_dir.is_dir() or ns_dir.name == "minecraft":
                        continue
                    for sub_root, grp_pref in ui_subfolders:
                        gd = ns_dir / sub_root
                        if gd.is_dir():
                            for pf in sorted(gd.rglob("*.png")):
                                _add_ui_tex("java", ns_dir.name, sub_root, grp_pref, pf.relative_to(gd).as_posix(), pf.read_bytes())

    gui_textures = sorted(gui_map.values(), key=lambda x: (x["group"], x["id"]))

    # 3. Discover Java Screens & Menus + extract imageWidth/Height, linked textures, slots & widgets
    screens_out: list[dict[str, Any]] = []
    menu_slots: dict[str, list[dict[str, int]]] = {}
    ignore_names = {"ModScreens", "ModMenus", "AMMenuRegistry", "ModMenuIntegration", "ScreenMixin", "AbstractContainerScreenMixin", "AbstractContainerMenuMixin"}

    def _find_matching_guis(cls_name: str, extra_refs: list[str]) -> list[dict[str, Any]]:
        matched: list[dict[str, Any]] = []
        seen_ids: set[str] = set()
        for ref in extra_refs:
            rlow = ref.lower()
            for g in gui_textures:
                if g["id"].lower() == rlow or rlow.endswith("/" + g["id"].lower()):
                    if g["id"] not in seen_ids:
                        seen_ids.add(g["id"])
                        matched.append(g)
        stem = re.sub(r"^(?:GUI|Gui|Menu|Container)|(?:Screen|Menu|Container|Gui|GUI)$", "", cls_name)
        snake = re.sub(r"(?<!^)(?=[A-Z])", "_", stem).lower().strip("_")
        toks = [t for t in snake.split("_") if len(t) >= 4]
        for g in gui_textures:
            if g["id"] in seen_ids:
                continue
            gl = g["id"].lower()
            if (snake and len(snake) >= 4 and snake in gl) or (snake and snake[:5] in Path(gl).stem):
                seen_ids.add(g["id"])
                matched.append(g)
            elif ("dictionary" in snake or "book" in snake) and ("book" in gl or "guidebook" in gl):
                seen_ids.add(g["id"])
                matched.append(g)
            elif toks and any(t in Path(gl).stem for t in toks):
                seen_ids.add(g["id"])
                matched.append(g)
        # Put exact stem / root container / background PNG first!
        def _gui_rank(g: dict[str, Any]) -> tuple[int, int, str]:
            gid = g["id"].lower()
            gst = Path(gid).stem
            if snake and (gst == snake or (len(snake) >= 5 and gst == snake[:6])):
                return (0, -(g["width"] * g["height"]), gid)
            if gid == f"{snake}/background.png" or gid.endswith("/background.png") or gst == "background":
                return (1, -(g["width"] * g["height"]), gid)
            if "/" not in gid and g["width"] >= 120:
                return (2, -(g["width"] * g["height"]), gid)
            return (3, -(g["width"] * g["height"]), gid)
        matched.sort(key=_gui_rank)
        return matched[:20]

    if jpath and jpath.is_dir():
        java_files = [
            p for p in jpath.rglob("*.java")
            if not any(part in ("build", "test", "generated", ".gradle", "out") for part in p.parts)
        ]
        class_files = list(jpath.rglob("*.class")) if not java_files else []
        # First pass: extract addSlot(x, y) from Menu/Container classes
        for jf in java_files:
            if not any(k in jf.stem for k in ("Menu", "Container")):
                continue
            code = _strip_comments_fast(jf.read_text("utf-8", errors="replace"))
            slots: list[dict[str, int]] = []
            for sm in re.finditer(r"addSlot\s*\([^;]+?,\s*(\d+)\s*,\s*(\d+)\s*\)\s*\)", code):
                sx, sy = int(sm.group(1)), int(sm.group(2))
                if 0 <= sx <= 400 and 0 <= sy <= 400:
                    slots.append({"x": sx, "y": sy})
            if slots:
                key_m = re.sub(r"^(?:Menu|Container)|(?:Menu|Container)$", "", jf.stem).lower()
                menu_slots[key_m] = slots

        # Second pass: Screen / GUI classes from .java source
        for jf in java_files:
            cls = jf.stem
            if "$" in cls or cls in ignore_names or cls.endswith(("Message", "Packet", "Event", "Mixin", "Widget")):
                continue
            if not (cls.endswith(("Screen", "Gui", "GUI")) or re.match(r"^(?:GUI|Gui)[A-Z]", cls)):
                continue
            code = _strip_comments_fast(jf.read_text("utf-8", errors="replace"))
            if "interface " in code[:400]:
                continue
            m_iw = re.search(r"\b(?:imageWidth|xSize)\s*=\s*(\d+)", code)
            m_ih = re.search(r"\b(?:imageHeight|ySize)\s*=\s*(\d+)", code)
            iw = int(m_iw.group(1)) if m_iw else 176
            ih = int(m_ih.group(1)) if m_ih else 166
            tex_refs = re.findall(r'textures/gui/([a-zA-Z0-9_./-]+\.png)', code)
            widgets = re.findall(r'addRenderableWidget\s*\(\s*new\s+([A-Z][A-Za-z0-9_]*)', code)
            # Match menu slots if any
            key_s = re.sub(r"^(?:GUI|Gui)|(?:Screen|Gui|GUI)$", "", cls).lower()
            slots = menu_slots.get(key_s, [])
            linked_guis = _find_matching_guis(cls, tex_refs)
            snake = re.sub(r"(?<!^)(?=[A-Z])", "_", re.sub(r"^(?:GUI|Gui)|(?:Screen|Gui|GUI)$", "", cls)).lower().strip("_")
            ported = bool(
                cls.lower() in rust_lower
                or (len(snake) >= 5 and snake in rust_lower)
                or (linked_guis and linked_guis[0]["ported"] and len(snake) >= 4 and any(t in rust_lower for t in snake.split("_") if len(t) >= 5))
            )
            screens_out.append({
                "id": cls,
                "name": re.sub(r"(?<!^)(?=[A-Z])", " ", cls),
                "ported": ported,
                "width": iw,
                "height": ih,
                "slots": slots[:45],
                "widgets": sorted(set(widgets))[:10],
                "primary_tex": linked_guis[0]["url"] if linked_guis else "",
                "primary_w": linked_guis[0]["width"] if linked_guis else 0,
                "primary_h": linked_guis[0]["height"] if linked_guis else 0,
                "textures": linked_guis,
                "has_java_src": True,
            })

        # Fallback for bytecode-only mods (like archies_dinosaurs extracted .class dir!)
        for cf in class_files:
            cls = cf.stem
            if "$" in cls or cls in ignore_names or cls.endswith(("Message", "Packet", "Event", "Mixin", "Widget")):
                continue
            if not (cls.endswith(("Screen", "Gui", "GUI")) or re.match(r"^(?:GUI|Gui)[A-Z]", cls)):
                continue
            linked_guis = _find_matching_guis(cls, [])
            snake = re.sub(r"(?<!^)(?=[A-Z])", "_", re.sub(r"^(?:GUI|Gui)|(?:Screen|Gui|GUI)$", "", cls)).lower().strip("_")
            ported = bool(
                cls.lower() in rust_lower
                or (len(snake) >= 4 and snake in rust_lower)
                or (linked_guis and linked_guis[0]["ported"])
            )
            screens_out.append({
                "id": cls,
                "name": re.sub(r"(?<!^)(?=[A-Z])", " ", cls),
                "ported": ported,
                "width": linked_guis[0]["width"] if linked_guis else 176,
                "height": linked_guis[0]["height"] if linked_guis else 166,
                "slots": [],
                "widgets": [],
                "primary_tex": linked_guis[0]["url"] if linked_guis else "",
                "primary_w": linked_guis[0]["width"] if linked_guis else 0,
                "primary_h": linked_guis[0]["height"] if linked_guis else 0,
                "textures": linked_guis,
                "has_java_src": False,
            })

    # Deduplicate & sort screens cleanly
    seen_s: set[str] = set()
    unique_screens: list[dict[str, Any]] = []
    for s in sorted(screens_out, key=lambda x: (0 if x["primary_tex"] else 1, x["id"])):
        if s["id"] not in seen_s:
            seen_s.add(s["id"])
            unique_screens.append(s)

    # 4. Detect Image Guidebooks AND Citadel/JSON+TXT Books (e.g. Alex's Mobs Animal Dictionary!)
    book_pages = [g for g in gui_textures if ("guidebook/" in g["id"] or "book/" in g["id"]) and g["width"] >= 80]

    text_books: list[dict[str, Any]] = []
    seen_tb: set[str] = set()
    book_roots: list[Path] = []
    if hdir and hdir.is_dir():
        book_roots.append(hdir)
    if jpath and jpath.is_dir():
        book_roots.extend(find_java_resource_roots(jpath))
    j_lang_en = (blueprint.get("java_lang_en") or {}) if blueprint else {}
    for br in book_roots:
        for ns in namespaces:
            bdir = br / "assets" / ns / "book"
            if not bdir.is_dir():
                continue
            for jf in sorted(bdir.rglob("*.json")):
                if jf.stem in ("root", "index"):
                    continue
                bk_key = jf.relative_to(bdir).as_posix()
                if bk_key in seen_tb:
                    continue
                try:
                    bdoc = json.loads(jf.read_text("utf-8-sig"))
                except Exception:
                    continue
                if not isinstance(bdoc, dict):
                    continue
                txt_ref = bdoc.get("text")
                body_txt = ""
                if isinstance(txt_ref, str):
                    for cand_txt in (jf.parent / "en_us" / txt_ref, jf.parent / txt_ref):
                        if cand_txt.is_file():
                            body_txt = cand_txt.read_text("utf-8", errors="replace").strip()
                            break
                title_raw = str(bdoc.get("title") or jf.stem)
                title_disp = j_lang_en.get(title_raw) or title_raw.split(".")[-1].replace("_", " ").title()
                ent_id = ""
                er = bdoc.get("entity_renders")
                if isinstance(er, list) and er and isinstance(er[0], dict) and isinstance(er[0].get("entity"), str):
                    ent_id = er[0]["entity"].split(":")[-1]
                seen_tb.add(bk_key)
                text_books.append({
                    "id": jf.stem,
                    "title": title_disp,
                    "text": body_txt[:3000],
                    "entity": ent_id,
                    "recipes": [r.get("recipe", "") for r in (bdoc.get("recipes") or []) if isinstance(r, dict) and r.get("recipe")][:6],
                })
                if len(text_books) >= 120:
                    break

    return {
        "mod_id": mod_id,
        "namespace": primary_ns,
        "screens": unique_screens,
        "textures": gui_textures,
        "book_pages": book_pages,
        "text_books": text_books,
        "ported_tex_count": sum(1 for g in gui_textures if g["ported"]),
        "total_tex_count": len(gui_textures),
    }
