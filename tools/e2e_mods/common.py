"""Shared isolation, Cargo --profile fast, and 4-layer runner primitives for tools/e2e_mods.py."""

from __future__ import annotations

import contextlib
import dataclasses
import json
import os
import shutil
import subprocess
import sys
import tempfile
import time
from dataclasses import dataclass, field
from pathlib import Path
from typing import Any

REPO_ROOT = Path(__file__).resolve().parents[2]
LOCAL_DIR = REPO_ROOT / ".local"
PREPARED_RESOURCES_REL = Path(".local") / "horizon-client" / "26.3"
MODS_DIR_REL = Path("horizon-mods")
CARGO_PROFILE = "fast"

ALL_AREAS: tuple[str, ...] = tuple(f"A{i}" for i in range(1, 15))
ALL_MODS: tuple[str, ...] = (
    "alexsmobs",
    "archies_dinosaurs",
    "artifacts",
    "carry_on",
    "curios",
    "relics",
    "reliquified_artifacts",
    "waystones",
    "apple_skin",
    "ench_desc",
    "jei",
)

# Canonical mod_id <-> namespace / folder aliases.
MOD_ALIASES: dict[str, str] = {
    "alexsmobs": "alexsmobs",
    "archies_dinosaurs": "archies_dinosaurs",
    "ec_ad": "archies_dinosaurs",
    "archies-dinosaurs-java": "archies_dinosaurs",
    "artifacts": "artifacts",
    "carry_on": "carry_on",
    "carryon": "carry_on",
    "curios": "curios",
    "relics": "relics",
    "reliquified_artifacts": "reliquified_artifacts",
    "ramcompat": "reliquified_artifacts",
    "ram-compat-java": "reliquified_artifacts",
    "waystones": "waystones",
    "apple_skin": "apple_skin",
    "appleskin": "apple_skin",
    "ench_desc": "ench_desc",
    "enchdesc": "ench_desc",
    "jei": "jei",
}

MOD_NAMESPACES: dict[str, tuple[str, ...]] = {
    "alexsmobs": ("alexsmobs",),
    "archies_dinosaurs": ("ec_ad",),
    "artifacts": ("artifacts",),
    "carry_on": ("carryon",),
    "curios": ("curios",),
    "relics": ("relics",),
    "reliquified_artifacts": ("ramcompat", "reliquified_artifacts"),
    "waystones": ("waystones",),
    "apple_skin": ("appleskin",),
    "ench_desc": ("enchdesc",),
    "jei": ("jei",),
}

R3_WIP_PATTERNS: tuple[str, ...] = (
    "mob_islands.rs",
    "pack1_",
    "creatures/",
)


def resolve_mod_alias(name: str) -> str:
    """Normalize a mod ID or namespace alias (e.g. `ramcompat` -> `reliquified_artifacts`, `ec_ad` -> `archies_dinosaurs`)."""
    key = name.strip().lower()
    if key in MOD_ALIASES:
        return MOD_ALIASES[key]
    raise ValueError(f"Unknown mod or namespace alias: {name!r}")


def mod_namespaces(mod_id: str) -> tuple[str, ...]:
    canonical = resolve_mod_alias(mod_id)
    return MOD_NAMESPACES[canonical]


def cargo_target_root(repo_root: Path = REPO_ROOT) -> Path:
    """Base Cargo target directory (respects CARGO_TARGET_DIR)."""
    raw = os.environ.get("CARGO_TARGET_DIR", "target")
    p = Path(raw)
    return p if p.is_absolute() else (repo_root / p)


def cargo_fast_dir(repo_root: Path = REPO_ROOT) -> Path:
    """Output directory for `--profile fast` binaries (`target/fast`)."""
    return cargo_target_root(repo_root) / CARGO_PROFILE


def binary_path(folder: Path, name: str) -> Path:
    """Executable path inside `folder` (adds `.exe` on Windows)."""
    candidate = folder / name
    if os.name == "nt":
        exe = candidate.with_name(f"{name}.exe")
        if exe.exists() or not candidate.exists():
            return exe
    return candidate


def assert_profile_fast(cmd: list[str]) -> None:
    """Fail closed if any `cargo` command omits `--profile fast` or passes `--all-targets` (guards against 20 GB `target/debug`)."""
    if not cmd:
        raise ValueError("Empty command")
    exe_name = Path(cmd[0]).name.lower()
    if exe_name in ("cargo", "cargo.exe"):
        if "--all-targets" in cmd:
            raise ValueError(f"Refusing cargo command with `--all-targets`: {cmd!r}")
        for i, tok in enumerate(cmd[:-1]):
            if tok == "--profile" and cmd[i + 1] == CARGO_PROFILE:
                return
        raise ValueError(
            f"Refusing cargo command without `--profile {CARGO_PROFILE}`: {cmd!r}"
        )


@dataclass
class CaseResult:
    id: str
    area: str
    tier: int
    layer: str
    mods: list[str]
    status: str  # "pass" | "fail" | "skip"
    baseline_passing: bool = True
    detail: str = ""
    duration_ms: int = 0

    def to_dict(self) -> dict[str, Any]:
        return dataclasses.asdict(self)


@dataclass
class E2eContext:
    repo_root: Path
    local_dir: Path
    resources_dir: Path
    mods_dir: Path
    workspace: "IsolatedWorkspace"
    design_tier: str = "all"
    areas: list[str] = field(default_factory=list)
    mods: list[str] = field(default_factory=list)
    cases: list[str] = field(default_factory=list)
    require_local: bool = False
    render: bool = False
    no_build: bool = False
    self_test: bool = False
    probe_data: dict[str, Any] | None = None

    def matches_filter(
        self,
        *,
        area: str,
        tier: int,
        case_id: str,
        mods: list[str] | tuple[str, ...] = (),
    ) -> bool:
        if self.design_tier != "all" and str(tier) != str(self.design_tier):
            return False
        if self.areas and area not in self.areas:
            return False
        if self.cases and case_id not in self.cases:
            return False
        if self.mods:
            normalized = {resolve_mod_alias(m) for m in mods}
            # Cross-mod / engine cases with empty `mods` still run when filtering by area,
            # unless user specifically requested only unrelated mods.
            if normalized and not (normalized & set(self.mods)):
                return False
        return True


class IsolatedWorkspace:
    """Per-run isolated scratch folders for HORIZON_HOME, XDG, game-dir, cwd, probe, and socket."""

    def __init__(self, prefix: str = "horizon-e2e-") -> None:
        self.root = Path(tempfile.mkdtemp(prefix=prefix))
        self.horizon_home = self.root / "horizon_home"
        self.launcher_home = self.root / "launcher_home"
        self.xdg_data = self.root / "xdg_data"
        self.xdg_config = self.root / "xdg_config"
        self.game_dir = self.root / "game_dir"
        self.cwd = self.root / "cwd"
        self.probe_out = self.root / "probe.json"
        self.probe_work = self.root / "probe_work"
        self.rust_e2e_json = self.root / "rust_e2e.json"
        self.ctl_socket = self.root / "ctl.sock"
        for d in (
            self.horizon_home,
            self.launcher_home,
            self.xdg_data,
            self.xdg_config,
            self.game_dir,
            self.cwd,
            self.probe_work,
        ):
            d.mkdir(parents=True, exist_ok=True)

    def env(self, base: dict[str, str] | None = None, **extra: str) -> dict[str, str]:
        env = dict(os.environ if base is None else base)
        env.update(
            {
                "HORIZON_HOME": str(self.horizon_home),
                "HORIZON_LAUNCHER_HOME": str(self.launcher_home),
                "XDG_DATA_HOME": str(self.xdg_data),
                "XDG_CONFIG_HOME": str(self.xdg_config),
                "HORIZON_NO_AUDIO": "1",
                "HORIZON_LAUNCHER_NO_SELF_UPDATE": "1",
                "HORIZON_TELEMETRY_URL": "off",
                "HORIZON_TEST_LOOPBACK": "1",
                "PYTHONUTF8": "1",
            }
        )
        for k, v in extra.items():
            env[k] = str(v)
        return env

    def cleanup(self) -> None:
        for attempt in range(10):
            try:
                shutil.rmtree(self.root)
                return
            except FileNotFoundError:
                return
            except OSError:
                if attempt < 9:
                    time.sleep(0.25)

    def __enter__(self) -> "IsolatedWorkspace":
        return self

    def __exit__(self, *_: object) -> None:
        self.cleanup()


def build_probe_cmd(*, offline: bool = True) -> list[str]:
    cmd = ["cargo", "build", "--locked"]
    if offline:
        cmd.append("--offline")
    cmd.extend(
        [
            "--profile",
            CARGO_PROFILE,
            "-p",
            "horizon-client-lib",
            "--example",
            "mod_e2e_probe",
        ]
    )
    assert_profile_fast(cmd)
    return cmd


def run_probe_cmd(
    *,
    resources_dir: Path,
    mods_dir: Path,
    out_json: Path,
    work_dir: Path,
    only_mods: list[str] | tuple[str, ...] = (),
    require_local: bool = False,
    no_build: bool = False,
    repo_root: Path = REPO_ROOT,
    offline: bool = True,
) -> list[str]:
    probe_args = [
        "--resources",
        str(resources_dir),
        "--mods-dir",
        str(mods_dir),
        "--out",
        str(out_json),
        "--work",
        str(work_dir),
    ]
    for m in only_mods:
        probe_args.extend(["--mod", m])
    if require_local:
        probe_args.append("--require-local")
    if no_build:
        exe = binary_path(cargo_fast_dir(repo_root) / "examples", "mod_e2e_probe")
        return [str(exe), *probe_args]
    cmd = ["cargo", "run"]
    if offline:
        cmd.append("--offline")
    cmd.extend(
        [
            "--profile",
            CARGO_PROFILE,
            "-p",
            "horizon-client-lib",
            "--example",
            "mod_e2e_probe",
            "--",
            *probe_args,
        ]
    )
    assert_profile_fast(cmd)
    return cmd


def build_layer_b_cmd(*, offline: bool = True) -> list[str]:
    cmd = ["cargo", "test"]
    if offline:
        cmd.append("--offline")
    cmd.extend(
        [
            "--profile",
            CARGO_PROFILE,
            "-p",
            "horizon-client",
            "--lib",
            "--no-run",
            "--message-format=json",
        ]
    )
    assert_profile_fast(cmd)
    return cmd


def _extract_test_executable_from_cargo_json(stdout: str) -> Path | None:
    for raw_line in stdout.splitlines():
        line = raw_line.strip()
        if not line.startswith("{"):
            continue
        try:
            msg = json.loads(line)
        except json.JSONDecodeError:
            continue
        if msg.get("reason") != "compiler-artifact":
            continue
        profile = msg.get("profile") or {}
        if not profile.get("test"):
            continue
        target = msg.get("target") or {}
        if target.get("name") in ("horizon-client", "horizon_client") and "lib" in (
            target.get("kind") or []
        ):
            exe = msg.get("executable")
            if isinstance(exe, str) and exe:
                exe_path = Path(exe)
                if exe_path.is_file():
                    return exe_path
    return None


def find_prebuilt_layer_b_binary(repo_root: Path) -> Path | None:
    """Locate the newest compiled `horizon_client-*` lib test executable under `target/fast`."""
    fast_dir = cargo_fast_dir(repo_root)
    candidates: list[Path] = []
    patterns = [
        fast_dir / "build" / "horizon-client",
        fast_dir / "deps",
    ]
    for idx, base in enumerate(patterns):
        if not base.is_dir():
            continue
        glob_pat = "*/out/horizon_client-*" if idx == 0 else "horizon_client-*"
        for path in base.glob(glob_pat):
            if not path.is_file():
                continue
            if os.name == "nt":
                if path.suffix.lower() != ".exe":
                    continue
            else:
                if path.suffix in (".d", ".pdb", ".rlib", ".rmeta", ".so"):
                    continue
                if not os.access(path, os.X_OK):
                    continue
            candidates.append(path)
    if not candidates:
        return None
    return max(candidates, key=lambda p: p.stat().st_mtime)


def run_layer_b_cmd(*, offline: bool = True) -> list[str]:
    cmd = ["cargo", "test"]
    if offline:
        cmd.append("--offline")
    cmd.extend(
        [
            "--profile",
            CARGO_PROFILE,
            "-p",
            "horizon-client",
            "--lib",
            "--",
            "game::e2e_mods_tests::e2e_suite_runner",
            "--ignored",
            "--exact",
            "--nocapture",
        ]
    )
    assert_profile_fast(cmd)
    return cmd


def run_probe(ctx: E2eContext, *, timeout: int = 600) -> dict[str, Any]:
    """Execute Layer A `mod_e2e_probe` in isolated workspace and return parsed JSON."""
    if not ctx.resources_dir.is_dir():
        if ctx.require_local:
            return {
                "status": "error",
                "detail": f"Missing prepared resources directory: {ctx.resources_dir}",
            }
        return {
            "status": "skipped",
            "detail": f"Prepared resources absent ({ctx.resources_dir}); skipping Layer A probe.",
        }

    env = ctx.workspace.env()
    if not ctx.no_build:
        build_cmd = build_probe_cmd()
        assert_profile_fast(build_cmd)
        build_proc = subprocess.run(
            build_cmd,
            cwd=str(ctx.repo_root),
            env=env,
            capture_output=True,
            text=True,
            timeout=timeout,
            check=False,
        )
        if build_proc.returncode != 0:
            return {
                "status": "error",
                "returncode": build_proc.returncode,
                "detail": (build_proc.stderr or build_proc.stdout).strip()[-2000:],
                "command": build_cmd,
            }

    cmd = run_probe_cmd(
        resources_dir=ctx.resources_dir,
        mods_dir=ctx.mods_dir,
        out_json=ctx.workspace.probe_out,
        work_dir=ctx.workspace.probe_work,
        only_mods=ctx.mods,
        require_local=ctx.require_local,
        no_build=True,
        repo_root=ctx.repo_root,
    )
    if not Path(cmd[0]).is_file():
        return {
            "status": "error",
            "detail": (
                f"--no-build specified but probe binary not found: {cmd[0]}"
                if ctx.no_build
                else f"probe build succeeded but binary not found: {cmd[0]}"
            ),
        }
    proc = subprocess.run(
        cmd,
        cwd=str(ctx.workspace.cwd),
        env=env,
        capture_output=True,
        text=True,
        timeout=timeout,
        check=False,
    )
    if proc.returncode != 0:
        return {
            "status": "error",
            "returncode": proc.returncode,
            "detail": (proc.stderr or proc.stdout).strip()[-2000:],
            "command": cmd,
        }
    if not ctx.workspace.probe_out.is_file():
        return {
            "status": "error",
            "detail": f"mod_e2e_probe succeeded but did not write {ctx.workspace.probe_out}",
        }
    data = json.loads(ctx.workspace.probe_out.read_text(encoding="utf-8"))
    ctx.probe_data = data
    return data


def run_layer_b(ctx: E2eContext, *, timeout: int = 1200) -> dict[str, Any]:
    """Execute Layer B `game::e2e_mods_tests::e2e_suite_runner` in isolated workspace."""
    if not ctx.resources_dir.is_dir():
        if ctx.require_local:
            return {
                "status": "error",
                "cases": [],
                "detail": f"Missing prepared resources directory: {ctx.resources_dir}",
            }
        return {
            "status": "skipped",
            "cases": [],
            "detail": f"Prepared resources absent ({ctx.resources_dir}); skipping Layer B game runner.",
        }

    extra_env = {
        "HORIZON_TEST_RESOURCES": str(ctx.resources_dir),
        "HORIZON_E2E_TIER": ctx.design_tier,
        "HORIZON_E2E_AREA": ",".join(ctx.areas),
        "HORIZON_E2E_MOD": ",".join(ctx.mods),
        "HORIZON_E2E_SELF_TEST": "1" if ctx.self_test else "0",
        "HORIZON_E2E_REQUIRE_LOCAL": "1" if ctx.require_local else "0",
        "HORIZON_E2E_JSON": str(ctx.workspace.rust_e2e_json),
    }
    if ctx.cases:
        extra_env["HORIZON_E2E_CASE"] = ",".join(ctx.cases)

    env = ctx.workspace.env(**extra_env)

    test_exe: Path | None = None
    if ctx.no_build:
        test_exe = find_prebuilt_layer_b_binary(ctx.repo_root)
    else:
        build_cmd = build_layer_b_cmd()
        assert_profile_fast(build_cmd)
        build_proc = subprocess.run(
            build_cmd,
            cwd=str(ctx.repo_root),
            env=env,
            capture_output=True,
            text=True,
            timeout=timeout,
            check=False,
        )
        if build_proc.returncode != 0:
            return {
                "status": "error",
                "returncode": build_proc.returncode,
                "cases": [],
                "summary": {},
                "detail": (build_proc.stderr or build_proc.stdout).strip()[-2000:],
                "command": build_cmd,
            }
        test_exe = _extract_test_executable_from_cargo_json(
            build_proc.stdout
        ) or find_prebuilt_layer_b_binary(ctx.repo_root)

    if test_exe is not None:
        cmd = [
            str(test_exe),
            "game::e2e_mods_tests::e2e_suite_runner",
            "--ignored",
            "--exact",
            "--nocapture",
        ]
        run_cwd = str(ctx.workspace.cwd)
    else:
        cmd = run_layer_b_cmd()
        assert_profile_fast(cmd)
        run_cwd = str(ctx.repo_root)

    proc = subprocess.run(
        cmd,
        cwd=run_cwd,
        env=env,
        capture_output=True,
        text=True,
        timeout=timeout,
        check=False,
    )
    payload: dict[str, Any] = {
        "status": "ok" if proc.returncode == 0 else "fail",
        "returncode": proc.returncode,
        "cases": [],
        "summary": {},
    }
    if ctx.workspace.rust_e2e_json.is_file():
        rust_data = json.loads(
            ctx.workspace.rust_e2e_json.read_text(encoding="utf-8")
        )
        payload["cases"] = rust_data.get("cases", [])
        payload["summary"] = rust_data.get("summary", {})
    elif proc.returncode != 0:
        payload["detail"] = (proc.stderr or proc.stdout).strip()[-2000:]
    return payload


def build_ctl_launch_cmd(
    *,
    repo_root: Path,
    socket_path: Path,
    resources_dir: Path,
    game_dir: Path,
    render: bool = False,
    world: str | None = None,
    seed: int | None = None,
    creative: bool = False,
    wait: bool = True,
    extra_args: list[str] | None = None,
) -> list[str]:
    """Build `horizon-ctl launch` command targeting `target/fast/absolute-minecraft(.exe)`."""
    fast_dir = cargo_fast_dir(repo_root)
    ctl_bin = binary_path(fast_dir, "horizon-ctl")
    game_bin = binary_path(fast_dir, "absolute-minecraft")
    cmd = [
        str(ctl_bin),
        "--socket",
        str(socket_path),
        "launch",
        "--game",
        str(game_bin),
    ]
    if world:
        cmd.extend(["--world", world])
    if seed is not None:
        cmd.extend(["--seed", str(seed)])
    if creative:
        cmd.append("--creative")
    if wait:
        cmd.append("--wait")
    cmd.append("--offscreen" if render else "--headless")
    cmd.extend(
        [
            "--resources",
            str(resources_dir),
            "--game-dir",
            str(game_dir),
        ]
    )
    if extra_args:
        cmd.extend(extra_args)
    return cmd


class CtlSession:
    """Managed Layer C `horizon-ctl` + `absolute-minecraft` session inside an `IsolatedWorkspace`."""

    def __init__(
        self,
        ctx: E2eContext,
        *,
        world: str = "E2EWorld",
        seed: int = 42,
        creative: bool = True,
    ) -> None:
        self.ctx = ctx
        self.world = world
        self.seed = seed
        self.creative = creative
        self.fast_dir = cargo_fast_dir(ctx.repo_root)
        self.ctl_bin = binary_path(self.fast_dir, "horizon-ctl")
        self.game_bin = binary_path(self.fast_dir, "absolute-minecraft")
        self.env = ctx.workspace.env()
        self.launched = False

    def binaries_present(self) -> bool:
        return self.ctl_bin.is_file() and self.game_bin.is_file()

    def launch(self, extra_args: list[str] | None = None, timeout: int = 180) -> dict[str, Any]:
        cmd = build_ctl_launch_cmd(
            repo_root=self.ctx.repo_root,
            socket_path=self.ctx.workspace.ctl_socket,
            resources_dir=self.ctx.resources_dir,
            game_dir=self.ctx.workspace.game_dir,
            render=self.ctx.render,
            world=self.world,
            seed=self.seed,
            creative=self.creative,
            wait=True,
            extra_args=extra_args,
        )
        res = subprocess.run(
            cmd,
            cwd=str(self.ctx.workspace.cwd),
            env=self.env,
            capture_output=True,
            text=True,
            timeout=timeout,
            check=False,
        )
        lines = [ln for ln in res.stdout.strip().splitlines() if ln.strip()]
        reply = json.loads(lines[-1]) if lines else {"error": res.stderr.strip()}
        if res.returncode != 0 or "error" in reply:
            raise RuntimeError(f"horizon-ctl launch failed ({res.returncode}): {reply}")
        self.launched = True
        return reply

    def call(self, *args: str, timeout: int = 120) -> dict[str, Any]:
        cmd = [
            str(self.ctl_bin),
            "--socket",
            str(self.ctx.workspace.ctl_socket),
            *args,
        ]
        res = subprocess.run(
            cmd,
            cwd=str(self.ctx.workspace.cwd),
            env=self.env,
            capture_output=True,
            text=True,
            timeout=timeout,
            check=False,
        )
        lines = [ln for ln in res.stdout.strip().splitlines() if ln.strip()]
        reply = json.loads(lines[-1]) if lines else {"error": res.stderr.strip()}
        if res.returncode != 0 or "error" in reply:
            raise RuntimeError(f"horizon-ctl {' '.join(args)} failed ({res.returncode}): {reply}")
        return reply

    def check_logs_no_panics(self) -> list[str]:
        """Inspect scratch game logs for Rust panics or fatal errors."""
        hits: list[str] = []
        for base in (self.ctx.workspace.game_dir, self.ctx.workspace.horizon_home):
            log_file = base / "logs" / "latest.log"
            if log_file.is_file():
                for idx, line in enumerate(
                    log_file.read_text(encoding="utf-8", errors="replace").splitlines(), 1
                ):
                    if "panicked at" in line or "RUST_BACKTRACE" in line:
                        hits.append(f"{log_file.name}:{idx}: {line}")
        return hits

    def close(self) -> None:
        if self.launched:
            with contextlib.suppress(Exception):
                self.call("quit", timeout=30)
            self.launched = False

    def __enter__(self) -> "CtlSession":
        self.launch()
        return self

    def __exit__(self, *_: object) -> None:
        self.close()
