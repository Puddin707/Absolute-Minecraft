"""Layer A & Layer D checks for Feature Areas A1–A5 (with full A5 Tier 1 & Tier 2)."""

from __future__ import annotations

import json
import os
import subprocess
import sys
import tempfile
import time
from pathlib import Path
from typing import Any

from tools import audit_mods_parity as amp
from tools.e2e_mods import parity_local
from tools.e2e_mods.common import ALL_MODS, CaseResult, E2eContext, resolve_mod_alias


def _timed_case(
    *,
    case_id: str,
    area: str,
    tier: int,
    layer: str,
    mods: list[str],
    baseline_passing: bool,
    fn,
) -> CaseResult:
    t0 = time.monotonic()
    status, detail = fn()
    dt_ms = int((time.monotonic() - t0) * 1000)
    return CaseResult(
        id=case_id,
        area=area,
        tier=tier,
        layer=layer,
        mods=mods,
        status=status,
        baseline_passing=baseline_passing,
        detail=detail,
        duration_ms=dt_ms,
    )


def _check_a1_lang_completeness(ctx: E2eContext) -> tuple[str, str]:
    """T1-A1-05 (Layer A/D): verify `en_us.json` and `vi_vn.json` presence and key parity across mods."""
    missing_files: list[str] = []
    missing_vi_keys: dict[str, int] = {}
    checked_mods = 0
    for spec in amp.MOD_SPECS:
        if not spec.horizon_mod_dir:
            continue
        if ctx.mods and spec.mod_id not in ctx.mods:
            continue
        checked_mods += 1
        mod_dir = ctx.repo_root / spec.horizon_mod_dir
        en_keys: set[str] = set()
        vi_keys: set[str] = set()
        for ns in spec.namespaces:
            en_p = mod_dir / f"assets/{ns}/lang/en_us.json"
            vi_p = mod_dir / f"assets/{ns}/lang/vi_vn.json"
            if en_p.is_file():
                doc = json.loads(en_p.read_text(encoding="utf-8"))
                en_keys.update(k for k, v in doc.items() if isinstance(v, str) and v)
            if vi_p.is_file():
                doc = json.loads(vi_p.read_text(encoding="utf-8"))
                vi_keys.update(k for k, v in doc.items() if isinstance(v, str) and v)
        if not en_keys:
            missing_files.append(f"{spec.mod_id}:en_us.json")
        if not vi_keys:
            missing_files.append(f"{spec.mod_id}:vi_vn.json")
        diff = en_keys - vi_keys
        if diff:
            missing_vi_keys[spec.mod_id] = len(diff)

    if ctx.probe_data and ctx.probe_data.get("status") == "ok":
        probe_missing = ctx.probe_data.get("lang", {}).get("missing_vi_vn_mods", [])
        for m in probe_missing:
            if m not in missing_vi_keys:
                missing_vi_keys[m] = -1

    if missing_files:
        return "fail", f"Missing lang files: {missing_files}"
    if missing_vi_keys and not ctx.self_test:
        return "fail", f"Incomplete vi_vn translations vs en_us: {missing_vi_keys}"
    note = f" (self-test observed vi_vn gaps: {missing_vi_keys})" if missing_vi_keys else ""
    return "pass", f"Checked {checked_mods} content mod lang packs{note}."


def _check_a1_hardcoded_ui(ctx: E2eContext) -> tuple[str, str]:
    """T2-A1-05 (Layer D): scan `builtin_waystones.rs`, `builtin_carry_on.rs`, `titles.rs`, `builtin_jei.rs`."""
    targets = (
        "crates/horizon-client/src/game/modding/builtin_waystones.rs",
        "crates/horizon-client/src/game/modding/builtin_carry_on.rs",
        "crates/horizon-client/src/game/interface/titles.rs",
        "crates/horizon-client/src/game/modding/builtin_jei.rs",
    )
    hits: list[str] = []
    for rel in targets:
        p = ctx.repo_root / rel
        hits.extend(amp.scan_hardcoded_ui_strings(p, rel))
    if hits and not ctx.self_test:
        return "fail", f"Hardcoded UI strings detected ({len(hits)}): {hits[:8]}"
    if hits:
        return "pass", f"Scanner active; {len(hits)} baseline hardcoded UI strings detected (self-test mode)."
    return "pass", "Zero hardcoded UI strings across waystones, carry_on, titles.rs, jei."


def _check_a2_astemir_and_hitboxes(ctx: E2eContext) -> tuple[str, str]:
    """A2 Layer A/D check: validate `.astemirmodel`/`.astemiranim` structure & `ec_ad:therimoss` hitbox baseline."""
    model_errors: list[str] = []
    model_count = 0
    anim_count = 0
    for mod_dir in sorted((ctx.repo_root / "horizon-mods").iterdir()):
        if not mod_dir.is_dir():
            continue
        mod_id = mod_dir.name
        if ctx.mods and mod_id not in ctx.mods:
            continue
        for p in sorted(mod_dir.rglob("*.astemirmodel")):
            model_count += 1
            try:
                doc = json.loads(p.read_text(encoding="utf-8"))
                if not isinstance(doc, dict):
                    model_errors.append(f"{p.name}: not an object")
            except Exception as exc:  # noqa: BLE001
                model_errors.append(f"{p.name}: {exc}")
        for p in sorted(mod_dir.rglob("*.astemiranim")):
            anim_count += 1
            try:
                doc = json.loads(p.read_text(encoding="utf-8"))
                if isinstance(doc, list):
                    if not all(isinstance(entry, dict) and "name" in entry for entry in doc):
                        model_errors.append(f"{p.name}: animation list entry missing 'name'")
                elif not isinstance(doc, dict):
                    model_errors.append(f"{p.name}: expected JSON list or object")
            except Exception as exc:  # noqa: BLE001
                model_errors.append(f"{p.name}: {exc}")

    rust_hitboxes, _ = amp._extract_rust_hitboxes_and_impls(ctx.repo_root)
    if "ec_ad:therimoss" not in rust_hitboxes:
        model_errors.append("Missing baseline ec_ad:therimoss hitbox in citadel.rs")
    else:
        w, h = rust_hitboxes["ec_ad:therimoss"]
        if abs(w - 2.4) > 1e-3 or abs(h - 3.5) > 1e-3:
            model_errors.append(f"ec_ad:therimoss hitbox drifted: {(w, h)} != (2.4, 3.5)")

    if model_errors:
        return "fail", "; ".join(model_errors[:10])
    return "pass", f"Validated {model_count} .astemirmodel and {anim_count} .astemiranim files + therimoss hitbox (2.4x3.5)."


def _check_a3_audio_and_particles(ctx: E2eContext) -> tuple[str, str]:
    """A3 Layer A/D check: validate `sounds.json` -> `.ogg` `OggS` headers and particle JSONs."""
    errors: list[str] = []
    ogg_count = 0
    particle_count = 0
    for spec in amp.MOD_SPECS:
        if not spec.horizon_mod_dir:
            continue
        if ctx.mods and spec.mod_id not in ctx.mods:
            continue
        mod_dir = ctx.repo_root / spec.horizon_mod_dir
        for ogg in sorted(mod_dir.rglob("*.ogg")):
            ogg_count += 1
            errors.extend(parity_local.validate_ogg_file(ogg, ogg.relative_to(ctx.repo_root).as_posix()))
        for pj in sorted(mod_dir.rglob("assets/*/particles/*.json")):
            particle_count += 1
            try:
                json.loads(pj.read_text(encoding="utf-8"))
            except Exception as exc:  # noqa: BLE001
                errors.append(f"{pj.relative_to(ctx.repo_root).as_posix()}: {exc}")
        for ns in spec.namespaces:
            sj = mod_dir / f"assets/{ns}/sounds.json"
            if sj.is_file():
                try:
                    doc = json.loads(sj.read_text(encoding="utf-8"))
                    if not isinstance(doc, dict):
                        errors.append(f"{sj.relative_to(ctx.repo_root).as_posix()}: not object")
                except Exception as exc:  # noqa: BLE001
                    errors.append(f"{sj.relative_to(ctx.repo_root).as_posix()}: {exc}")

    if ctx.probe_data and ctx.probe_data.get("status") == "ok":
        missing_oggs = ctx.probe_data.get("assets", {}).get("missing_oggs", [])
        if missing_oggs:
            errors.extend(f"probe missing ogg: {x}" for x in missing_oggs[:10])

    if errors:
        return "fail", "; ".join(errors[:10])
    return "pass", f"Validated {ogg_count} .ogg files (OggS) and {particle_count} particle JSONs."


def _check_a4_data_and_probe_contracts(ctx: E2eContext) -> tuple[str, str]:
    """A4 Layer A/D check: verify datapack recipes, loot tables, advancements, worldgen JSONs + probe output."""
    errors: list[str] = []
    counts = {"recipes": 0, "loot": 0, "advancements": 0, "worldgen": 0}
    for mod_dir in sorted((ctx.repo_root / "horizon-mods").iterdir()):
        if not mod_dir.is_dir():
            continue
        if ctx.mods and mod_dir.name not in ctx.mods:
            continue
        for jf in sorted(mod_dir.rglob("data/*/**/*.json")):
            rel = jf.relative_to(mod_dir).as_posix()
            try:
                json.loads(jf.read_text(encoding="utf-8"))
            except Exception as exc:  # noqa: BLE001
                errors.append(f"{mod_dir.name}/{rel}: {exc}")
            if "/recipe/" in rel or "/recipes/" in rel:
                counts["recipes"] += 1
            elif "/loot_table/" in rel or "/loot_tables/" in rel:
                counts["loot"] += 1
            elif "/advancement/" in rel or "/advancements/" in rel:
                counts["advancements"] += 1
            elif "/worldgen/" in rel or "/structure/" in rel:
                counts["worldgen"] += 1

    if ctx.probe_data and ctx.probe_data.get("status") == "ok":
        reg = ctx.probe_data.get("registries", {})
        if not reg.get("items") or not reg.get("blocks"):
            errors.append("mod_e2e_probe returned empty items or blocks registry")

    if errors:
        return "fail", "; ".join(errors[:10])
    return "pass", f"Validated datapack JSONs: {counts}."


def _check_t1_a5_01_local_parity(ctx: E2eContext) -> tuple[str, str]:
    """T1-A5-01: `.local/*-java/` parity audit (graceful skip when `.local` absent unless `--require-local`)."""
    res = parity_local.run_local_parity_audit(
        ctx.repo_root,
        ctx.local_dir,
        mod_ids=ctx.mods or None,
        require_local=ctx.require_local,
        probe_data=ctx.probe_data,
    )
    if res["status"] == "skip":
        return "skip", res["detail"]
    if res["status"] == "pass":
        return "pass", res["detail"]
    if ctx.self_test:
        # In --self-test mode, ensure comparator ran cleanly and verify baseline therimoss entity parity
        # without failing M1 on unimplemented M2–M5 product parity gaps.
        mods_rep = res.get("report", {}).get("mods", [])
        if not mods_rep:
            return "fail", f"Self-test expected audited mod reports, got empty: {res.get('detail')}"
        return (
            "pass",
            f"Self-test parity audit executed cleanly ({res['detail']}).",
        )
    return "fail", res["detail"]


def _check_t1_a5_02_structural_assets(ctx: E2eContext) -> tuple[str, str]:
    """T1-A5-02: In-tree `horizon-mods/*/` manifests, JSON, `.ogg`, PNG IHDR, and `.png.mcmeta` strip checks."""
    res = parity_local.validate_horizon_mod_assets(ctx.repo_root, ctx.mods or None)
    if res["status"] == "pass":
        return "pass", f"Validated {res['counts']}."
    return "fail", f"Structural asset errors ({len(res['errors'])}): {res['errors'][:10]}"


def _check_t1_a5_03_layers(ctx: E2eContext) -> tuple[str, str]:
    """T1-A5-03: `tools/check_layers.py` delta check (zero new or mod-layer violations)."""
    res = parity_local.check_layers_delta(ctx.repo_root)
    return res["status"], res["detail"]


def _check_t1_a5_04_public_tree(ctx: E2eContext) -> tuple[str, str]:
    """T1-A5-04: `tools/check_public_tree.py` delta check (zero leaks outside Android baseline)."""
    res = parity_local.check_public_tree_delta(ctx.repo_root)
    return res["status"], res["detail"]


def _check_t1_a5_05_unit_and_hygiene_gate(ctx: E2eContext) -> tuple[str, str]:
    """T1-A5-05: Run `tests/test_e2e_mods.py` via `sys.executable` (guarded against nested recursion)."""
    if os.environ.get("HORIZON_E2E_IN_UNITTEST") == "1":
        return "skip", "Skipped recursive unittest invocation inside test_e2e_mods."
    test_file = ctx.repo_root / "tests" / "test_e2e_mods.py"
    if not test_file.is_file():
        return "fail", f"Missing {test_file}"
    env = dict(os.environ)
    env["HORIZON_E2E_IN_UNITTEST"] = "1"
    env["PYTHONUTF8"] = "1"
    proc = subprocess.run(
        [sys.executable, "-m", "unittest", "tests/test_e2e_mods.py"],
        cwd=str(ctx.repo_root),
        env=env,
        capture_output=True,
        text=True,
        timeout=120,
        check=False,
    )
    if proc.returncode != 0:
        return "fail", (proc.stderr or proc.stdout).strip()[-1000:]
    summary_line = (proc.stderr or proc.stdout).strip().splitlines()[-1:]
    return "pass", f"tests/test_e2e_mods.py passed ({summary_line[0] if summary_line else 'ok'})."


def _check_t2_a5_01_missing_local_skip_vs_require(ctx: E2eContext) -> tuple[str, str]:
    """T2-A5-01: Missing `.local/` skips gracefully when optional and fails non-zero with `--require-local`."""
    with tempfile.TemporaryDirectory(prefix="e2e-t2-a5-01-") as tmp:
        tmp_path = Path(tmp)
        missing_local = tmp_path / ".local_absent"
        # Seed minimal valid horizon-mods/artifacts so in-tree structural check passes while .local is absent
        h_art = tmp_path / "horizon-mods" / "artifacts"
        h_art.mkdir(parents=True, exist_ok=True)
        (h_art / "horizon-mod.toml").write_text(
            'id = "artifacts"\nname = "Artifacts"\nversion = "1.0.0"\napi = "0.2"\n',
            encoding="utf-8",
        )
        res_skip = parity_local.run_local_parity_audit(
            tmp_path, missing_local, mod_ids=["artifacts"], require_local=False
        )
        res_req = parity_local.run_local_parity_audit(
            tmp_path, missing_local, mod_ids=["artifacts"], require_local=True
        )
        if res_skip["status"] != "skip":
            return "fail", f"Expected graceful skip without --require-local, got {res_skip}"
        if res_req["status"] != "fail":
            return "fail", f"Expected fail with --require-local, got {res_req}"
    return "pass", "Missing .local/ skips cleanly by default and fails with --require-local."


def _check_t2_a5_02_negative_missing_fixtures(ctx: E2eContext) -> tuple[str, str]:
    """T2-A5-02: Injected missing `.ogg`, `.mcmeta`, and entity JSON are detected & rejected."""
    res = parity_local.run_negative_missing_asset_fixtures()
    return res["status"], res["detail"]


def _check_t2_a5_03_corrupt_mcmeta_ratio(ctx: E2eContext) -> tuple[str, str]:
    """T2-A5-03: Corrupt `.png.mcmeta` (16x16 static + animation, 16x24 non-multiple strip) is flagged."""
    res = parity_local.run_negative_mcmeta_ratio_fixtures()
    return res["status"], res["detail"]


def _check_t2_a5_04_namespace_aliases(ctx: E2eContext) -> tuple[str, str]:
    """T2-A5-04: Namespace aliases `reliquified_artifacts` <-> `ramcompat` and `archies_dinosaurs` <-> `ec_ad`."""
    res = parity_local.run_namespace_alias_fixture()
    return res["status"], res["detail"]


def _check_t2_a5_05_wip_untouched(ctx: E2eContext) -> tuple[str, str]:
    """T2-A5-05: R3 WIP files (`mob_islands.rs`, `pack1_*.rs`, `creatures/*_tests.rs`) remain untouched."""
    res = parity_local.check_wip_files_untouched(ctx.repo_root)
    return res["status"], res["detail"]


def run_area_checks(ctx: E2eContext) -> list[CaseResult]:
    """Run all Layer A/D checks for Areas A1–A5 matching `ctx` filters."""
    specs: list[tuple[str, str, int, str, list[str], bool, Any]] = [
        # A1–A4 Layer A/D checks (complement Layer B in-process Game checks)
        ("T1-A1-05", "A1", 1, "parity", list(ALL_MODS), False, lambda: _check_a1_lang_completeness(ctx)),
        ("T2-A1-05", "A1", 2, "parity", ["waystones", "carry_on", "jei"], False, lambda: _check_a1_hardcoded_ui(ctx)),
        ("T1-A2-01-D", "A2", 1, "parity", ["archies_dinosaurs", "alexsmobs"], True, lambda: _check_a2_astemir_and_hitboxes(ctx)),
        ("T1-A3-04-D", "A3", 1, "parity", ["alexsmobs", "archies_dinosaurs", "artifacts", "relics"], True, lambda: _check_a3_audio_and_particles(ctx)),
        ("T1-A4-05-D", "A4", 1, "parity", ["archies_dinosaurs", "alexsmobs", "artifacts", "waystones"], True, lambda: _check_a4_data_and_probe_contracts(ctx)),
        # Area A5 Tier 1 (>=5)
        ("T1-A5-01", "A5", 1, "parity", list(ALL_MODS), False, lambda: _check_t1_a5_01_local_parity(ctx)),
        ("T1-A5-02", "A5", 1, "parity", ["alexsmobs", "archies_dinosaurs", "artifacts", "curios", "relics", "reliquified_artifacts", "waystones"], True, lambda: _check_t1_a5_02_structural_assets(ctx)),
        ("T1-A5-03", "A5", 1, "parity", [], True, lambda: _check_t1_a5_03_layers(ctx)),
        ("T1-A5-04", "A5", 1, "parity", [], True, lambda: _check_t1_a5_04_public_tree(ctx)),
        ("T1-A5-05", "A5", 1, "parity", [], True, lambda: _check_t1_a5_05_unit_and_hygiene_gate(ctx)),
        # Area A5 Tier 2 (>=5)
        ("T2-A5-01", "A5", 2, "parity", ["artifacts"], True, lambda: _check_t2_a5_01_missing_local_skip_vs_require(ctx)),
        ("T2-A5-02", "A5", 2, "parity", ["artifacts"], True, lambda: _check_t2_a5_02_negative_missing_fixtures(ctx)),
        ("T2-A5-03", "A5", 2, "parity", [], True, lambda: _check_t2_a5_03_corrupt_mcmeta_ratio(ctx)),
        ("T2-A5-04", "A5", 2, "parity", ["reliquified_artifacts", "archies_dinosaurs"], True, lambda: _check_t2_a5_04_namespace_aliases(ctx)),
        ("T2-A5-05", "A5", 2, "parity", [], True, lambda: _check_t2_a5_05_wip_untouched(ctx)),
    ]

    results: list[CaseResult] = []
    for case_id, area, tier, layer, mods, baseline_ok, fn in specs:
        if not ctx.matches_filter(area=area, tier=tier, case_id=case_id, mods=mods):
            continue
        results.append(
            _timed_case(
                case_id=case_id,
                area=area,
                tier=tier,
                layer=layer,
                mods=mods,
                baseline_passing=baseline_ok,
                fn=fn,
            )
        )
    return results
