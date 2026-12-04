"""Layer D `.local/*-java/` parity comparator, `.png.mcmeta`/`.ogg` validators, and repo hygiene."""

from __future__ import annotations

import json
import os
import re
import struct
import subprocess
import sys
import tempfile
import tomllib
from pathlib import Path
from typing import Any

from tools import audit_mods_parity as amp
from tools.e2e_mods.common import (
    R3_WIP_PATTERNS,
    REPO_ROOT,
    mod_namespaces,
    resolve_mod_alias,
)

# Pre-existing baseline violations on HEAD that are outside the mod parity scope.
BASELINE_PUBLIC_TREE_ANDROID = (
    "packaging/android/java/io/github/juanluci/starling/"
)
BASELINE_LAYER_PREFIXES = (
    "horizon-android: no layer.",
    "starling-account: no layer.",
    "starling-catalog: no layer.",
    "horizon-client -> horizon-port-pack:",
    "horizon-client-input -> horizon-dualsense:",
    "horizon-client-lib -> horizon-theme:",
)


def resolve_local_java_dir(mod_id: str, local_dir: Path) -> Path | None:
    """Resolve the `.local/*-java/` directory for `mod_id` or namespace alias (`ramcompat`, `ec_ad`)."""
    canonical = resolve_mod_alias(mod_id)
    spec = amp.MOD_SPEC_MAP.get(canonical)
    if spec is None or not spec.java_dir:
        return None
    return local_dir / spec.java_dir


def resolve_horizon_mod_dir(mod_id: str, repo_root: Path) -> Path | None:
    """Resolve `horizon-mods/<dir>` from `mod_id` or namespace alias (`ramcompat` -> `reliquified_artifacts`, `ec_ad` -> `archies_dinosaurs`)."""
    canonical = resolve_mod_alias(mod_id)
    spec = amp.MOD_SPEC_MAP.get(canonical)
    if spec is None or not spec.horizon_mod_dir:
        return None
    return repo_root / spec.horizon_mod_dir


def parse_png_dimensions(png_path: Path) -> tuple[int, int]:
    """Read `(width, height)` from a PNG file's IHDR chunk without external dependencies."""
    data = png_path.read_bytes()
    if len(data) < 24:
        raise ValueError(f"{png_path.name}: truncated PNG ({len(data)} bytes)")
    if data[:8] != b"\x89PNG\r\n\x1a\n":
        raise ValueError(f"{png_path.name}: invalid PNG signature")
    if data[12:16] != b"IHDR":
        raise ValueError(f"{png_path.name}: missing IHDR chunk")
    width, height = struct.unpack(">II", data[16:24])
    if width <= 0 or height <= 0:
        raise ValueError(f"{png_path.name}: non-positive PNG dimensions {width}x{height}")
    return width, height


def validate_png_mcmeta_pair(
    png_path: Path, mcmeta_path: Path, display_label: str | None = None
) -> list[str]:
    """Validate a `.png.mcmeta` animation strip against its companion PNG dimensions."""
    label = display_label or mcmeta_path.as_posix()
    errors: list[str] = []
    if not png_path.is_file():
        return [f"{label}: missing companion PNG {png_path.name}"]

    try:
        doc = json.loads(mcmeta_path.read_text(encoding="utf-8"))
    except Exception as exc:  # noqa: BLE001
        return [f"{label}: invalid JSON ({exc})"]

    if not isinstance(doc, dict):
        return [f"{label}: root must be a JSON object"]

    try:
        width, height = parse_png_dimensions(png_path)
    except ValueError as exc:
        return [f"{label}: {exc}"]

    anim = doc.get("animation")
    if anim is None:
        return errors
    if not isinstance(anim, dict):
        return [f"{label}: 'animation' must be an object"]

    if "frametime" in anim:
        ft = anim["frametime"]
        if not isinstance(ft, int) or ft <= 0:
            errors.append(f"{label}: animation.frametime must be positive integer, got {ft!r}")

    frames = anim.get("frames")
    if "width" in anim or "height" in anim:
        frame_w = anim.get("width", width)
        frame_h = anim.get("height", frame_w)
        if not isinstance(frame_w, int) or not isinstance(frame_h, int) or frame_w <= 0 or frame_h <= 0:
            errors.append(f"{label}: invalid animation frame size {frame_w!r}x{frame_h!r}")
            return errors
        if width % frame_w != 0 or height % frame_h != 0:
            errors.append(
                f"{label}: PNG {width}x{height} is not divisible by frame size {frame_w}x{frame_h}"
            )
            return errors
        num_frames = (width // frame_w) * (height // frame_h)
        if num_frames < 2 and not (isinstance(frames, list) and len(frames) == 1):
            errors.append(
                f"{label}: static single-frame PNG {width}x{height} paired with animation metadata"
            )
    elif isinstance(frames, list) and frames:
        indices: list[int] = []
        for entry in frames:
            if isinstance(entry, int):
                indices.append(entry)
            elif isinstance(entry, dict) and isinstance(entry.get("index"), int):
                indices.append(entry["index"])
            else:
                errors.append(f"{label}: invalid frame entry {entry!r}")
                return errors
        if any(idx < 0 for idx in indices):
            errors.append(f"{label}: negative frame index in {indices}")
            return errors
        max_idx = max(indices)
        # Standard square frame strip (`height % width == 0`) OR non-square GUI strip
        # (e.g. relics tooltip 160x64 frames where height is an exact multiple of frame count).
        if height % width == 0 and (height // width) > max_idx:
            pass
        elif height % (max_idx + 1) == 0 and (height // (max_idx + 1)) > 0:
            pass
        else:
            errors.append(
                f"{label}: PNG {width}x{height} incompatible with animation frames (max_index={max_idx})"
            )
    else:
        # Default square animation strip: frame_w == width, must have >= 2 frames and height % width == 0.
        if height % width != 0:
            errors.append(
                f"{label}: animation strip height {height} is not divisible by frame_w {width}"
            )
        elif height // width < 2:
            errors.append(
                f"{label}: static {width}x{height} PNG paired with animation .mcmeta (expected height >= {width * 2})"
            )

    return errors


def validate_ogg_file(ogg_path: Path, display_label: str | None = None) -> list[str]:
    """Verify `.ogg` starts with `OggS` capture pattern and has non-trivial payload."""
    label = display_label or ogg_path.as_posix()
    try:
        data = ogg_path.read_bytes()
    except OSError as exc:
        return [f"{label}: unreadable ({exc})"]
    if len(data) < 28 or data[:4] != b"OggS":
        return [f"{label}: invalid Ogg Vorbis header (expected 'OggS')"]
    return []


def validate_horizon_mod_assets(
    repo_root: Path, mod_ids: list[str] | None = None
) -> dict[str, Any]:
    """Run in-tree structural checks across `horizon-mods/*/` (manifests, JSON, `.ogg`, PNG/`.png.mcmeta`)."""
    selected = (
        [resolve_mod_alias(m) for m in mod_ids]
        if mod_ids
        else [s.mod_id for s in amp.MOD_SPECS if s.horizon_mod_dir]
    )
    errors: list[str] = []
    counts = {"mods": 0, "json_files": 0, "mcmeta_files": 0, "ogg_files": 0, "png_files": 0}
    seen_namespaces: dict[str, str] = {}

    for mod_id in selected:
        spec = amp.MOD_SPEC_MAP.get(mod_id)
        if spec is None or not spec.horizon_mod_dir:
            continue
        mod_dir = repo_root / spec.horizon_mod_dir
        if not mod_dir.is_dir():
            errors.append(f"Missing mod directory: {spec.horizon_mod_dir}")
            continue
        counts["mods"] += 1

        toml_path = mod_dir / "horizon-mod.toml"
        if not toml_path.is_file():
            errors.append(f"Missing {spec.horizon_mod_dir}/horizon-mod.toml")
        else:
            try:
                manifest = tomllib.loads(toml_path.read_text(encoding="utf-8"))
                if manifest.get("id") != mod_id:
                    errors.append(
                        f"{spec.horizon_mod_dir}/horizon-mod.toml: id={manifest.get('id')!r} != {mod_id!r}"
                    )
                ns_list = manifest.get("namespaces") or [mod_id]
                for ns in ns_list:
                    owner = seen_namespaces.get(ns)
                    if owner and owner != mod_id:
                        errors.append(f"Namespace clash {ns!r} between {owner} and {mod_id}")
                    seen_namespaces[ns] = mod_id
            except Exception as exc:  # noqa: BLE001
                errors.append(f"{spec.horizon_mod_dir}/horizon-mod.toml: {exc}")

        for p in sorted(mod_dir.rglob("*")):
            if not p.is_file():
                continue
            rel = p.relative_to(repo_root).as_posix()
            suffix = p.suffix.lower()
            if suffix in (".json", ".astemirmodel", ".astemiranim", ".mcmeta"):
                counts["json_files"] += 1
                try:
                    json.loads(p.read_text(encoding="utf-8"))
                except Exception as exc:  # noqa: BLE001
                    errors.append(f"{rel}: invalid JSON ({exc})")

            if p.name.lower().endswith(".png.mcmeta"):
                counts["mcmeta_files"] += 1
                png_path = p.with_name(p.name[: -len(".mcmeta")])
                errors.extend(validate_png_mcmeta_pair(png_path, p, display_label=rel))
            elif suffix == ".mcmeta":
                counts["mcmeta_files"] += 1
                companion = p.with_name(p.name[: -len(".mcmeta")])
                if not companion.is_file():
                    errors.append(f"{rel}: orphan .mcmeta missing {companion.name}")
            elif suffix == ".png":
                counts["png_files"] += 1
                try:
                    parse_png_dimensions(p)
                except ValueError as exc:
                    errors.append(f"{rel}: {exc}")
            elif suffix == ".ogg":
                counts["ogg_files"] += 1
                errors.extend(validate_ogg_file(p, display_label=rel))

    return {
        "status": "pass" if not errors else "fail",
        "counts": counts,
        "errors": errors,
    }


def compare_probe_with_local(
    probe_data: dict[str, Any],
    repo_root: Path,
    local_dir: Path,
    mod_ids: list[str] | None = None,
) -> dict[str, Any]:
    """Cross-check Layer A `mod_e2e_probe` runtime JSON output against `.local/*-java/` extracted facts."""
    if not probe_data or probe_data.get("status") != "ok":
        return {"status": "skip", "detail": "Probe JSON unavailable or skipped", "gaps": []}

    gaps: list[dict[str, Any]] = []
    probe_reg = probe_data.get("registries", {})
    probe_items = set(probe_reg.get("items", []))
    probe_blocks = set(probe_reg.get("blocks", []))
    probe_entities = set(probe_reg.get("entities", []))
    probe_effects = set(probe_reg.get("effects", []))
    probe_sounds = set(probe_data.get("assets", {}).get("sounds_events", []))
    probe_missing_oggs = list(probe_data.get("assets", {}).get("missing_oggs", []))
    probe_mcmeta_entries = list(probe_data.get("assets", {}).get("mcmeta", []))
    probe_bad_mcmeta = [
        (
            f"{entry.get('path', '<unknown>')}: {entry.get('error')}"
            if entry.get("error")
            else str(entry.get("path", entry))
        )
        for entry in probe_mcmeta_entries
        if isinstance(entry, dict) and entry.get("valid_frame_divisibility") is False
    ]
    probe_missing_vi_mods = list(probe_data.get("lang", {}).get("missing_vi_vn_mods", []))

    if probe_missing_oggs:
        gaps.append({"category": "probe.missing_oggs", "items": probe_missing_oggs})
    if probe_bad_mcmeta:
        gaps.append({"category": "probe.invalid_mcmeta", "items": probe_bad_mcmeta})
    if probe_missing_vi_mods:
        gaps.append({"category": "probe.missing_vi_vn_mods", "items": probe_missing_vi_mods})

    if not local_dir.is_dir():
        return {
            "status": "fail" if gaps else "skip",
            "detail": "Local directory absent; checked probe structural invariants only.",
            "gaps": gaps,
        }

    selected = (
        [resolve_mod_alias(m) for m in mod_ids]
        if mod_ids
        else [s.mod_id for s in amp.MOD_SPECS if s.java_dir and s.horizon_mod_dir]
    )
    for mod_id in selected:
        spec = amp.MOD_SPEC_MAP.get(mod_id)
        if spec is None or not spec.java_dir or not spec.horizon_mod_dir:
            continue
        if not (local_dir / spec.java_dir).is_dir():
            continue
        java_facts = amp.extract_java_facts(spec, local_dir)
        ns_set = set(spec.namespaces)

        def _strip_ns(ids: set[str]) -> set[str]:
            out: set[str] = set()
            for eid in ids:
                if ":" in eid:
                    ns, name = eid.split(":", 1)
                    if ns in ns_set:
                        out.add(name)
            return out

        checks = (
            ("block", java_facts.registries["block"], _strip_ns(probe_blocks)),
            ("item", java_facts.registries["item"], _strip_ns(probe_items)),
            ("entity_type", java_facts.registries["entity_type"], _strip_ns(probe_entities)),
            ("mob_effect", java_facts.registries["mob_effect"], _strip_ns(probe_effects)),
            ("sound_event", java_facts.registries["sound_event"], _strip_ns(probe_sounds)),
        )
        for kind, expected, actual in checks:
            missing = sorted(expected - actual)
            if missing:
                gaps.append(
                    {
                        "mod_id": mod_id,
                        "category": f"probe.{kind}",
                        "missing_count": len(missing),
                        "sample": missing[:15],
                    }
                )

    return {
        "status": "pass" if not gaps else "fail",
        "gaps": gaps,
    }


def run_local_parity_audit(
    repo_root: Path,
    local_dir: Path,
    *,
    mod_ids: list[str] | None = None,
    require_local: bool = False,
    probe_data: dict[str, Any] | None = None,
) -> dict[str, Any]:
    """Run genuine `.local/*-java/` vs `horizon-mods/*/` + `builtin_*.rs` (+ probe) parity check."""
    canonical_mods = [resolve_mod_alias(m) for m in mod_ids] if mod_ids else None
    target_specs = (
        [amp.MOD_SPEC_MAP[m] for m in canonical_mods]
        if canonical_mods
        else list(amp.MOD_SPECS)
    )
    missing_java_dirs = [
        s.java_dir
        for s in target_specs
        if s.java_dir and not (local_dir / s.java_dir).is_dir()
    ]
    local_present = local_dir.is_dir() and len(missing_java_dirs) < sum(
        1 for s in target_specs if s.java_dir
    )

    if require_local and (not local_dir.is_dir() or missing_java_dirs):
        return {
            "status": "fail",
            "local_present": local_dir.is_dir(),
            "missing_java_dirs": missing_java_dirs,
            "detail": (
                f"--require-local set but missing .local or Java dirs: "
                f"{missing_java_dirs or [str(local_dir)]}"
            ),
        }

    structural = validate_horizon_mod_assets(repo_root, canonical_mods)
    report = amp.build_report(
        repo_root=repo_root,
        local_dir=local_dir,
        mod_ids=canonical_mods,
    )
    probe_cmp = (
        compare_probe_with_local(probe_data, repo_root, local_dir, canonical_mods)
        if probe_data is not None
        else {"status": "skip", "gaps": []}
    )

    if not local_dir.is_dir() or (
        missing_java_dirs and all(s.java_dir in missing_java_dirs for s in target_specs if s.java_dir)
    ):
        # Graceful CI skip for `.local/` comparisons while enforcing in-tree structural validity.
        status = "fail" if structural["status"] == "fail" else "skip"
        return {
            "status": status,
            "local_present": False,
            "missing_java_dirs": missing_java_dirs,
            "structural": structural,
            "probe_comparison": probe_cmp,
            "report": report,
            "detail": (
                "Structural validation failed"
                if status == "fail"
                else f"Local .local/*-java/ absent ({local_dir}); skipped Java parity comparison cleanly."
            ),
        }

    failing_cats = report["summary"]["failing_categories"]
    has_probe_gaps = probe_cmp.get("status") == "fail"
    has_struct_err = structural["status"] == "fail"
    overall = "pass" if (failing_cats == 0 and not has_probe_gaps and not has_struct_err) else "fail"
    return {
        "status": overall,
        "local_present": local_present,
        "missing_java_dirs": missing_java_dirs,
        "structural": structural,
        "probe_comparison": probe_cmp,
        "report": report,
        "detail": (
            f"100% parity verified across {report['summary']['mods_audited']} mods"
            if overall == "pass"
            else (
                f"Parity gaps detected: failing_categories={failing_cats}, "
                f"missing={report['summary']['total_missing']}, "
                f"mismatched={report['summary']['total_mismatched']}, "
                f"structural_errors={len(structural['errors'])}, "
                f"probe_gaps={len(probe_cmp.get('gaps', []))}"
            )
        ),
    }


def check_public_tree_delta(repo_root: Path) -> dict[str, Any]:
    """Run `tools/check_public_tree.py` via `sys.executable`, rejecting any leak outside known Android baseline."""
    script = repo_root / "tools" / "check_public_tree.py"
    if not script.is_file():
        return {"status": "fail", "detail": f"Missing {script}"}
    proc = subprocess.run(
        [sys.executable, str(script)],
        cwd=str(repo_root),
        capture_output=True,
        text=True,
        check=False,
    )
    if proc.returncode == 0:
        return {"status": "pass", "leaks": [], "detail": "Public tree check passed."}
    output = (proc.stderr or "") + "\n" + (proc.stdout or "")
    leaks: list[str] = []
    for raw in output.splitlines():
        line = raw.strip()
        if not line or line.startswith(
            ("Private game/profiling", "Vanilla's data fixer", "Public tree check")
        ):
            continue
        if line.startswith(BASELINE_PUBLIC_TREE_ANDROID):
            continue
        leaks.append(line)
    if leaks:
        return {
            "status": "fail",
            "leaks": leaks,
            "detail": f"Public tree leaks outside baseline: {leaks}",
        }
    return {
        "status": "pass",
        "leaks": [],
        "baseline_ignored": True,
        "detail": "Zero non-baseline public tree leaks.",
    }


def check_layers_delta(repo_root: Path) -> dict[str, Any]:
    """Run `tools/check_layers.py` via `sys.executable`, rejecting any new or `horizon-*` mod violation."""
    script = repo_root / "tools" / "check_layers.py"
    if not script.is_file():
        return {"status": "fail", "detail": f"Missing {script}"}
    proc = subprocess.run(
        [sys.executable, str(script)],
        cwd=str(repo_root),
        capture_output=True,
        text=True,
        check=False,
    )
    if proc.returncode == 0:
        return {"status": "pass", "violations": [], "detail": "Layer check passed."}
    output = (proc.stdout or "") + "\n" + (proc.stderr or "")
    violations: list[str] = []
    for raw in output.splitlines():
        line = raw.strip()
        if not line or line.startswith(("note:", "Layer check failed")):
            continue
        if any(line.startswith(prefix) for prefix in BASELINE_LAYER_PREFIXES):
            continue
        violations.append(line)
    if violations:
        return {
            "status": "fail",
            "violations": violations,
            "detail": f"New layer violations: {violations}",
        }
    return {
        "status": "pass",
        "violations": [],
        "baseline_ignored": True,
        "detail": "Zero new layer violations beyond baseline.",
    }


def check_wip_files_untouched(repo_root: Path) -> dict[str, Any]:
    """Verify R3 WIP files (`mob_islands.rs`, `pack1_*.rs`, `creatures/*_tests.rs`) are not modified or staged."""
    proc = subprocess.run(
        ["git", "status", "--porcelain", "--untracked-files=all"],
        cwd=str(repo_root),
        capture_output=True,
        text=True,
        check=False,
    )
    if proc.returncode != 0:
        return {
            "status": "skip",
            "detail": f"git status unavailable: {proc.stderr.strip()}",
            "touched": [],
        }
    touched: list[str] = []
    for line in proc.stdout.splitlines():
        if len(line) < 4:
            continue
        path = line[3:].strip().replace("\\", "/")
        if (
            path.endswith("mob_islands.rs")
            or "/pack1_" in path
            or path.startswith("pack1_")
            or ("/creatures/" in path and path.endswith("_tests.rs"))
        ):
            touched.append(line)
    return {
        "status": "pass" if not touched else "fail",
        "touched": touched,
        "detail": (
            "All R3 WIP files clean."
            if not touched
            else f"R3 WIP files modified/staged: {touched}"
        ),
    }


def _make_minimal_png(width: int, height: int) -> bytes:
    """Create a valid minimal PNG file header + IHDR chunk for synthetic tests."""
    import zlib

    ihdr = struct.pack(">IIBBBBB", width, height, 8, 6, 0, 0, 0)
    ihdr_crc = zlib.crc32(b"IHDR" + ihdr) & 0xFFFFFFFF
    raw_scanlines = b"\x00" + (b"\x00\x00\x00\x00" * width)
    idat = zlib.compress(raw_scanlines * height)
    idat_crc = zlib.crc32(b"IDAT" + idat) & 0xFFFFFFFF
    iend_crc = zlib.crc32(b"IEND") & 0xFFFFFFFF
    return (
        b"\x89PNG\r\n\x1a\n"
        + struct.pack(">I", len(ihdr))
        + b"IHDR"
        + ihdr
        + struct.pack(">I", ihdr_crc)
        + struct.pack(">I", len(idat))
        + b"IDAT"
        + idat
        + struct.pack(">I", idat_crc)
        + struct.pack(">I", 0)
        + b"IEND"
        + struct.pack(">I", iend_crc)
    )


def _seed_synthetic_mod_pair(
    root: Path,
    *,
    mod_id: str = "artifacts",
    namespace: str = "artifacts",
    java_dir_name: str = "artifacts-java",
    include_ogg: bool = True,
    include_mcmeta: bool = True,
    include_entity: bool = True,
) -> tuple[Path, Path]:
    """Seed a matching Horizon + Java synthetic mod pair for positive/negative comparator tests."""
    local_dir = root / ".local"
    java_res = local_dir / java_dir_name / "src/main/resources"
    h_mod = root / "horizon-mods" / mod_id

    (h_mod).mkdir(parents=True, exist_ok=True)
    (h_mod / "horizon-mod.toml").write_text(
        f'id = "{mod_id}"\nname = "{mod_id}"\nversion = "1.0.0"\napi = "0.2"\n'
        f'namespaces = ["{namespace}"]\n',
        encoding="utf-8",
    )

    for base in (java_res, h_mod):
        lang_dir = base / f"assets/{namespace}/lang"
        lang_dir.mkdir(parents=True, exist_ok=True)
        (lang_dir / "en_us.json").write_text('{"item.test": "Test"}', encoding="utf-8")
        if base is h_mod:
            (lang_dir / "vi_vn.json").write_text('{"item.test": "Thu"}', encoding="utf-8")

        tex_dir = base / f"assets/{namespace}/textures/item"
        tex_dir.mkdir(parents=True, exist_ok=True)
        (tex_dir / "orb.png").write_bytes(_make_minimal_png(16, 32))
        if base is java_res or include_mcmeta:
            (tex_dir / "orb.png.mcmeta").write_text('{"animation": {"frametime": 2}}', encoding="utf-8")

        snd_dir = base / f"assets/{namespace}/sounds/item"
        snd_dir.mkdir(parents=True, exist_ok=True)
        if base is java_res or include_ogg:
            (snd_dir / "ding.ogg").write_bytes(b"OggS" + b"\x00" * 32)
        (base / f"assets/{namespace}/sounds.json").write_text(
            json.dumps({"item.ding": {"sounds": [f"{namespace}:item/ding"]}}),
            encoding="utf-8",
        )

    # Entity registration on Java vs Horizon
    java_src = local_dir / java_dir_name / "src/main/java/test/ModEntityTypes.java"
    java_src.parent.mkdir(parents=True, exist_ok=True)
    java_src.write_text(
        'public class ModEntityTypes { public static final X M = ENTITIES.register("mimic", () -> B.sized(0.8F, 0.8F)); }',
        encoding="utf-8",
    )
    if include_entity:
        ent_dir = h_mod / f"data/{namespace}/horizon/entity_type"
        ent_dir.mkdir(parents=True, exist_ok=True)
        (ent_dir / "mimic.json").write_text('{"width": 0.8, "height": 0.8}', encoding="utf-8")

    return root, local_dir


def run_negative_missing_asset_fixtures() -> dict[str, Any]:
    """Prove parity comparator rejects missing `.ogg`, missing `.mcmeta`, and missing entity JSON."""
    failures: list[str] = []
    # Note: we use `artifacts` spec shape (using `common/src/main/resources` + `common/src/main/java`)
    for missing_kind in ("ogg", "mcmeta", "entity"):
        with tempfile.TemporaryDirectory(prefix=f"e2e-neg-{missing_kind}-") as tmp:
            root = Path(tmp)
            local_dir = root / ".local"
            java_res = local_dir / "artifacts-java/common/src/main/resources"
            java_src = local_dir / "artifacts-java/common/src/main/java/artifacts/registry/ModEntityTypes.java"
            h_mod = root / "horizon-mods/artifacts"

            h_mod.mkdir(parents=True, exist_ok=True)
            (h_mod / "horizon-mod.toml").write_text(
                'id = "artifacts"\nname = "Artifacts"\nversion = "1.0.0"\napi = "0.2"\nnamespaces = ["artifacts"]\n',
                encoding="utf-8",
            )
            for base in (java_res, h_mod):
                (base / "assets/artifacts/lang").mkdir(parents=True, exist_ok=True)
                (base / "assets/artifacts/lang/en_us.json").write_text('{"k":"v"}', encoding="utf-8")
                if base is h_mod:
                    (base / "assets/artifacts/lang/vi_vn.json").write_text('{"k":"v"}', encoding="utf-8")
                tex = base / "assets/artifacts/textures/item"
                tex.mkdir(parents=True, exist_ok=True)
                (tex / "orb.png").write_bytes(_make_minimal_png(16, 32))
                if base is java_res or missing_kind != "mcmeta":
                    (tex / "orb.png.mcmeta").write_text('{"animation": {}}', encoding="utf-8")
                snd = base / "assets/artifacts/sounds/item"
                snd.mkdir(parents=True, exist_ok=True)
                if base is java_res or missing_kind != "ogg":
                    (snd / "ding.ogg").write_bytes(b"OggS" + b"\x00" * 32)
                (base / "assets/artifacts/sounds.json").write_text(
                    '{"item.ding": {"sounds": ["artifacts:item/ding"]}}',
                    encoding="utf-8",
                )
            java_src.parent.mkdir(parents=True, exist_ok=True)
            java_src.write_text(
                'public class ModEntityTypes { public static final X M = ENTITIES.register("mimic", () -> B.sized(0.8F, 0.8F)); }',
                encoding="utf-8",
            )
            if missing_kind != "entity":
                ent = h_mod / "data/artifacts/horizon/entity_type"
                ent.mkdir(parents=True, exist_ok=True)
                (ent / "mimic.json").write_text("{}", encoding="utf-8")

            res = run_local_parity_audit(
                root, local_dir, mod_ids=["artifacts"], require_local=True
            )
            if res["status"] != "fail":
                failures.append(f"Expected fail for missing {missing_kind}, got {res['status']}")
                continue
            cats = res["report"]["mods"][0]["categories"]
            if missing_kind == "ogg" and not cats["sounds_ogg"]["missing"]:
                failures.append("Missing .ogg was not reported in sounds_ogg.missing")
            if missing_kind == "mcmeta" and not cats["textures_mcmeta"]["missing"]:
                failures.append("Missing .mcmeta was not reported in textures_mcmeta.missing")
            if missing_kind == "entity" and not cats["registries.entity_type"]["missing"]:
                failures.append("Missing entity was not reported in registries.entity_type.missing")

    return {
        "status": "pass" if not failures else "fail",
        "detail": (
            "Injected missing .ogg, .mcmeta, and entity fixtures all rejected accurately."
            if not failures
            else "; ".join(failures)
        ),
    }


def run_negative_mcmeta_ratio_fixtures() -> dict[str, Any]:
    """Prove `.png.mcmeta` validator catches static 16x16 + animation and 16x24 non-multiple strip."""
    failures: list[str] = []
    with tempfile.TemporaryDirectory(prefix="e2e-mcmeta-") as tmp:
        d = Path(tmp)
        # 1. Static 16x16 with animation -> must fail
        p1 = d / "static16.png"
        m1 = d / "static16.png.mcmeta"
        p1.write_bytes(_make_minimal_png(16, 16))
        m1.write_text('{"animation": {}}', encoding="utf-8")
        errs1 = validate_png_mcmeta_pair(p1, m1)
        if not errs1:
            failures.append("16x16 static PNG with animation .mcmeta was not flagged")

        # 2. Non-multiple 16x24 strip -> must fail
        p2 = d / "bad24.png"
        m2 = d / "bad24.png.mcmeta"
        p2.write_bytes(_make_minimal_png(16, 24))
        m2.write_text('{"animation": {"frametime": 2}}', encoding="utf-8")
        errs2 = validate_png_mcmeta_pair(p2, m2)
        if not errs2:
            failures.append("16x24 non-multiple animation strip was not flagged")

        # 3. Valid 16x32 strip -> must pass
        p3 = d / "ok32.png"
        m3 = d / "ok32.png.mcmeta"
        p3.write_bytes(_make_minimal_png(16, 32))
        m3.write_text('{"animation": {"frametime": 2}}', encoding="utf-8")
        errs3 = validate_png_mcmeta_pair(p3, m3)
        if errs3:
            failures.append(f"Valid 16x32 strip flagged unexpectedly: {errs3}")

    return {
        "status": "pass" if not failures else "fail",
        "detail": (
            "Corrupt 16x16 & 16x24 .png.mcmeta fixtures rejected; valid 16x32 accepted."
            if not failures
            else "; ".join(failures)
        ),
    }


def run_namespace_alias_fixture() -> dict[str, Any]:
    """Prove `reliquified_artifacts` <-> `ramcompat` and `archies_dinosaurs` <-> `ec_ad` resolve cleanly."""
    failures: list[str] = []
    if resolve_mod_alias("ramcompat") != "reliquified_artifacts":
        failures.append("ramcompat alias did not resolve to reliquified_artifacts")
    if resolve_mod_alias("ec_ad") != "archies_dinosaurs":
        failures.append("ec_ad alias did not resolve to archies_dinosaurs")
    if "ramcompat" not in mod_namespaces("reliquified_artifacts"):
        failures.append("ramcompat missing from reliquified_artifacts namespaces")
    if "ec_ad" not in mod_namespaces("archies_dinosaurs"):
        failures.append("ec_ad missing from archies_dinosaurs namespaces")

    with tempfile.TemporaryDirectory(prefix="e2e-alias-") as tmp:
        root, local_dir = _seed_synthetic_mod_pair(
            Path(tmp),
            mod_id="reliquified_artifacts",
            namespace="ramcompat",
            java_dir_name="ram-compat-java",
        )
        # Seed matching entity/item in ram-compat-java
        res = run_local_parity_audit(
            root, local_dir, mod_ids=["ramcompat"], require_local=True
        )
        # Note: ram-compat-java uses ItemRegistry.java rather than ModEntityTypes.java,
        # so assets/textures/sounds/lang should match 100%.
        cats = res["report"]["mods"][0]["categories"]
        for c in ("textures_mcmeta", "sounds_ogg", "localization_keys", "json_validity"):
            if cats[c]["status"] != "pass":
                failures.append(f"Alias audit category {c} failed: {cats[c]}")

    return {
        "status": "pass" if not failures else "fail",
        "detail": (
            "Namespace aliases ramcompat<->reliquified_artifacts and ec_ad<->archies_dinosaurs resolved cleanly."
            if not failures
            else "; ".join(failures)
        ),
    }
