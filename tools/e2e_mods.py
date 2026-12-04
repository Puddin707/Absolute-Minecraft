#!/usr/bin/env python3
"""Unified 4-tier, 4-layer E2E orchestrator for Horizon's 11 built-in mods.

Usage:
    C:\\Users\\DDC\\AppData\\Local\\Programs\\Python\\Python313\\python.exe tools/e2e_mods.py --require-local
    python3 tools/e2e_mods.py --layer parity --area A5 --self-test --no-build
"""

from __future__ import annotations

import argparse
import json
import os
import sys
from pathlib import Path
from typing import Any

if os.name == "nt":
    if hasattr(sys.stdout, "reconfigure"):
        sys.stdout.reconfigure(encoding="utf-8", errors="replace")
    if hasattr(sys.stderr, "reconfigure"):
        sys.stderr.reconfigure(encoding="utf-8", errors="replace")

REPO_ROOT = Path(__file__).resolve().parents[1]
if str(REPO_ROOT) not in sys.path:
    sys.path.insert(0, str(REPO_ROOT))

from tools.e2e_mods import (  # noqa: E402
    discover_area_plugins,
    discover_ctl_plugins,
)
from tools.e2e_mods.common import (  # noqa: E402
    ALL_AREAS,
    CaseResult,
    E2eContext,
    IsolatedWorkspace,
    MODS_DIR_REL,
    PREPARED_RESOURCES_REL,
    resolve_mod_alias,
    run_layer_b,
    run_probe,
)


def _normalize_areas(raw_areas: list[str]) -> list[str]:
    out: list[str] = []
    for entry in raw_areas:
        for part in entry.split(","):
            token = part.strip().upper()
            if not token:
                continue
            if token not in ALL_AREAS:
                raise ValueError(
                    f"Unknown area {token!r}; valid areas: {', '.join(ALL_AREAS)}"
                )
            if token not in out:
                out.append(token)
    return out


def _normalize_mods(raw_mods: list[str]) -> list[str]:
    out: list[str] = []
    for entry in raw_mods:
        for part in entry.split(","):
            token = part.strip()
            if not token:
                continue
            canonical = resolve_mod_alias(token)
            if canonical not in out:
                out.append(canonical)
    return out


def _normalize_cases(raw_cases: list[str]) -> list[str]:
    out: list[str] = []
    for entry in raw_cases:
        for part in entry.split(","):
            token = part.strip()
            if token and token not in out:
                out.append(token)
    return out


def parse_args(argv: list[str] | None = None) -> argparse.Namespace:
    parser = argparse.ArgumentParser(
        description="Unified 4-tier E2E test runner for Horizon built-in mods."
    )
    parser.add_argument(
        "--design-tier",
        choices=("1", "2", "3", "4", "all"),
        default="all",
        help="Filter by E2E design tier (1=Feature, 2=Boundary, 3=Pairwise, 4=Scenario, all).",
    )
    parser.add_argument(
        "--layer",
        choices=("probe", "game", "ctl", "parity", "all"),
        default="all",
        help="Filter by execution layer.",
    )
    parser.add_argument(
        "--area",
        action="append",
        default=[],
        help="Filter by requirement area A1..A14 (repeatable).",
    )
    parser.add_argument(
        "--mod",
        action="append",
        default=[],
        help="Filter by mod ID or namespace alias (repeatable).",
    )
    parser.add_argument(
        "--case",
        action="append",
        default=[],
        help="Filter by specific case ID (repeatable).",
    )
    parser.add_argument(
        "--require-local",
        action="store_true",
        help="Fail instead of skipping when .local/ or .local/horizon-client/26.3 is absent.",
    )
    parser.add_argument(
        "--render",
        action="store_true",
        help="Launch Layer C live game with --offscreen instead of --headless.",
    )
    parser.add_argument(
        "--no-build",
        action="store_true",
        help="Reuse existing target/fast/ binaries instead of invoking cargo run/build.",
    )
    parser.add_argument(
        "--self-test",
        action="store_true",
        help="Validate runner infrastructure, baseline invariants, and negative comparator fixtures.",
    )
    parser.add_argument(
        "--json",
        default=None,
        metavar="PATH",
        help="Write structured JSON verdict report to PATH (or '-' for stdout).",
    )
    parser.add_argument(
        "--repo-root",
        type=Path,
        default=REPO_ROOT,
        help="Override repository root (used by unit tests).",
    )
    parser.add_argument(
        "--local-dir",
        type=Path,
        default=None,
        help="Override .local directory (default: <repo-root>/.local).",
    )
    return parser.parse_args(argv)


def _summarize_cases(cases: list[dict[str, Any]]) -> dict[str, Any]:
    by_tier: dict[str, dict[str, int]] = {}
    by_area: dict[str, dict[str, int]] = {}
    counts = {"total": len(cases), "passed": 0, "failed": 0, "skipped": 0}
    for c in cases:
        st = c.get("status", "fail")
        key = "passed" if st == "pass" else "skipped" if st == "skip" else "failed"
        counts[key] += 1
        t_key = str(c.get("tier", "0"))
        a_key = str(c.get("area", "unknown"))
        by_tier.setdefault(t_key, {"total": 0, "passed": 0, "failed": 0, "skipped": 0})
        by_area.setdefault(a_key, {"total": 0, "passed": 0, "failed": 0, "skipped": 0})
        by_tier[t_key]["total"] += 1
        by_tier[t_key][key] += 1
        by_area[a_key]["total"] += 1
        by_area[a_key][key] += 1
    return {
        **counts,
        "by_tier": by_tier,
        "by_area": by_area,
    }


def _evaluate_exit_code(
    *,
    cases: list[dict[str, Any]],
    infra_errors: list[str],
    self_test: bool,
    require_local: bool,
    local_missing: bool,
) -> int:
    if require_local and local_missing:
        return 2
    if infra_errors:
        return 1
    if self_test:
        # In --self-test mode: every infrastructure/negative check AND every case marked
        # `baseline_passing=True` must not fail.
        for c in cases:
            if c.get("status") == "fail" and c.get("baseline_passing", True):
                return 1
        return 0
    return 1 if any(c.get("status") == "fail" for c in cases) else 0


def run_suite(args: argparse.Namespace) -> tuple[dict[str, Any], int]:
    repo_root = args.repo_root.resolve()
    local_dir = (
        args.local_dir if args.local_dir is not None else repo_root / ".local"
    )
    if not local_dir.is_absolute():
        local_dir = (repo_root / local_dir).resolve()
    resources_dir = local_dir / "horizon-client" / "26.3"
    if args.local_dir is None:
        resources_dir = repo_root / PREPARED_RESOURCES_REL
    mods_dir = repo_root / MODS_DIR_REL

    areas = _normalize_areas(args.area)
    mods = _normalize_mods(args.mod)
    cases_filter = _normalize_cases(args.case)

    local_present = local_dir.is_dir()
    resources_present = resources_dir.is_dir()
    local_missing = not local_present or not resources_present

    if args.require_local and local_missing:
        report = {
            "schema_version": 1,
            "local_present": local_present,
            "resources_present": resources_present,
            "layers_executed": [],
            "infra_errors": [
                f"--require-local set but missing .local or prepared resources ({resources_dir})"
            ],
            "cases": [],
            "summary": _summarize_cases([]),
        }
        return report, 2

    all_cases: list[dict[str, Any]] = []
    infra_errors: list[str] = []
    layers_executed: list[str] = []
    probe_summary: dict[str, Any] = {"status": "not_run"}

    with IsolatedWorkspace() as ws:
        ctx = E2eContext(
            repo_root=repo_root,
            local_dir=local_dir,
            resources_dir=resources_dir,
            mods_dir=mods_dir,
            workspace=ws,
            design_tier=args.design_tier,
            areas=areas,
            mods=mods,
            cases=cases_filter,
            require_local=args.require_local,
            render=args.render,
            no_build=args.no_build,
            self_test=args.self_test,
        )

        # Layer A — Content & Asset Probe
        if args.layer in ("probe", "all"):
            layers_executed.append("probe")
            probe_res = run_probe(ctx)
            probe_mod_ids = [
                m["id"] if isinstance(m, dict) else str(m)
                for m in probe_res.get("mods", [])
            ]
            probe_summary = {
                "status": probe_res.get("status", "error"),
                "mods": probe_mod_ids,
                "detail": probe_res.get("detail", ""),
            }
            if probe_res.get("status") == "error":
                infra_errors.append(
                    f"Layer A probe failed: {probe_res.get('detail', 'unknown error')}"
                )
                all_cases.append(
                    CaseResult(
                        id="E2E-LAYER-A-PROBE",
                        area="A5",
                        tier=1,
                        layer="probe",
                        mods=[],
                        status="fail",
                        baseline_passing=True,
                        detail=probe_res.get("detail", "probe error"),
                    ).to_dict()
                )
            elif probe_res.get("status") == "skipped":
                all_cases.append(
                    CaseResult(
                        id="E2E-LAYER-A-PROBE",
                        area="A5",
                        tier=1,
                        layer="probe",
                        mods=[],
                        status="skip",
                        baseline_passing=True,
                        detail=probe_res.get("detail", "skipped"),
                    ).to_dict()
                )
            else:
                reg = probe_res.get("registries", {})
                all_cases.append(
                    CaseResult(
                        id="E2E-LAYER-A-PROBE",
                        area="A5",
                        tier=1,
                        layer="probe",
                        mods=probe_mod_ids,
                        status="pass",
                        baseline_passing=True,
                        detail=(
                            f"blocks={len(reg.get('blocks', []))}, "
                            f"items={len(reg.get('items', []))}, "
                            f"entities={len(reg.get('entities', []))}"
                        ),
                    ).to_dict()
                )

        # Layer B — In-Process Headless Game E2E Dispatcher
        if args.layer in ("game", "all"):
            layers_executed.append("game")
            layer_b = run_layer_b(ctx)
            if layer_b.get("status") == "error":
                infra_errors.append(
                    f"Layer B runner error: {layer_b.get('detail', 'unknown error')}"
                )
            elif layer_b.get("status") == "skipped":
                all_cases.append(
                    CaseResult(
                        id="E2E-LAYER-B-GAME",
                        area="A4",
                        tier=1,
                        layer="game",
                        mods=[],
                        status="skip",
                        baseline_passing=True,
                        detail=layer_b.get("detail", "skipped"),
                    ).to_dict()
                )
            else:
                rust_cases = layer_b.get("cases", [])
                for rc in rust_cases:
                    rc.setdefault("layer", "game")
                    all_cases.append(rc)
                if layer_b.get("returncode", 0) != 0 and not any(
                    c.get("status") == "fail" for c in rust_cases
                ):
                    infra_errors.append(
                        f"Layer B cargo test exited {layer_b.get('returncode')}: {layer_b.get('detail', '')}"
                    )

        # Layer C — Live Headless/Offscreen Game + horizon-ctl (via optional plugins)
        if args.layer in ("ctl", "all"):
            layers_executed.append("ctl")
            ctl_plugins = discover_ctl_plugins()
            if not ctl_plugins:
                all_cases.append(
                    CaseResult(
                        id="E2E-LAYER-C-CTL",
                        area="A5",
                        tier=4,
                        layer="ctl",
                        mods=[],
                        status="skip",
                        baseline_passing=True,
                        detail="No ctl_scenarios / tier4_scenarios plugin installed yet (M5).",
                    ).to_dict()
                )
            else:
                for mod in ctl_plugins:
                    runner = getattr(mod, "run_ctl_checks", None) or getattr(
                        mod, "run_ctl_scenarios", None
                    )
                    if callable(runner):
                        for res in runner(ctx):
                            all_cases.append(
                                res.to_dict() if hasattr(res, "to_dict") else dict(res)
                            )

        # Layer D — .local/*-java/ Parity & Area Python Specs (plugin-discovered)
        if args.layer in ("parity", "all"):
            layers_executed.append("parity")
            for plugin in discover_area_plugins():
                runner = getattr(plugin, "run_area_checks", None)
                if callable(runner):
                    for res in runner(ctx):
                        all_cases.append(
                            res.to_dict() if hasattr(res, "to_dict") else dict(res)
                        )

    summary = _summarize_cases(all_cases)
    rc = _evaluate_exit_code(
        cases=all_cases,
        infra_errors=infra_errors,
        self_test=args.self_test,
        require_local=args.require_local,
        local_missing=local_missing,
    )
    report = {
        "schema_version": 1,
        "design_tier": args.design_tier,
        "layer": args.layer,
        "self_test": args.self_test,
        "require_local": args.require_local,
        "render": args.render,
        "no_build": args.no_build,
        "local_present": local_present,
        "resources_present": resources_present,
        "layers_executed": layers_executed,
        "probe": probe_summary,
        "infra_errors": infra_errors,
        "summary": summary,
        "cases": all_cases,
    }
    return report, rc


def _format_summary(report: dict[str, Any]) -> str:
    lines: list[str] = []
    for err in report.get("infra_errors", []):
        lines.append(f"[ERROR] {err}")
    for c in report.get("cases", []):
        st = c.get("status", "fail").upper()
        lines.append(
            f"[{st}] {c.get('id')} (area={c.get('area')}, tier={c.get('tier')}, layer={c.get('layer')}): {c.get('detail', '')}"
        )
    s = report["summary"]
    lines.append(
        f"Summary: total={s['total']}, passed={s['passed']}, failed={s['failed']}, skipped={s['skipped']}"
    )
    return "\n".join(lines)


def main(argv: list[str] | None = None) -> int:
    try:
        args = parse_args(argv)
        report, rc = run_suite(args)
    except ValueError as exc:
        print(f"error: {exc}", file=sys.stderr)
        return 2

    wrote_stdout = False
    if args.json is not None:
        payload = json.dumps(report, indent=2, ensure_ascii=False) + "\n"
        if args.json == "-":
            sys.stdout.write(payload)
            wrote_stdout = True
        else:
            out_path = Path(args.json)
            out_path.parent.mkdir(parents=True, exist_ok=True)
            out_path.write_text(payload, encoding="utf-8")

    if not wrote_stdout:
        print(_format_summary(report))
    return rc


if __name__ == "__main__":
    raise SystemExit(main())
