#!/usr/bin/env python3
"""
Horizon Mod Port Studio v9.0 — Live In-Game Capture Bridge (`horizon-ctl`)
and Progress Snapshot / Before-After Diff Tracker.

Safety guarantees (per AGENTS.md):
- Every game launch uses a brand-new temporary directory for `HORIZON_HOME`,
  `HORIZON_LAUNCHER_HOME`, `XDG_DATA_HOME`, `XDG_CONFIG_HOME`, and `--game-dir`.
- Always passes `HORIZON_NO_AUDIO=1` and `HORIZON_LAUNCHER_NO_SELF_UPDATE=1`.
- NEVER reads from or writes to real player `saves/`, `options.txt`, or user home.
- Captured PNGs are saved exclusively under `.local/studio-captures/<mod_id>/`.
- Progress snapshots are stored under `.local/studio-snapshots/<mod_id>.json`.
"""

from __future__ import annotations

import json
import os
import re
import shutil
import subprocess
import tempfile
import threading
import time
import urllib.parse
from datetime import datetime
from pathlib import Path
from typing import Any


_CAPTURE_LOCK = threading.Lock()
_SAFE_SLUG_RE = re.compile(r"[^a-zA-Z0-9._-]+")


def _safe_slug(val: str) -> str:
    s = _SAFE_SLUG_RE.sub("_", str(val or "").strip()).strip("._")
    return s or "unknown"


# ---------------------------------------------------------------------------
# 1. Live In-Game Visual Verification Bridge (`horizon-ctl`)
# ---------------------------------------------------------------------------

def find_game_binaries(repo_root: Path) -> dict[str, Any]:
    """Locate `horizon-ctl`, game client binary, and prepared 26.3 resources."""
    exe_ext = ".exe" if os.name == "nt" else ""
    ctl_bin: Path | None = None
    game_bin: Path | None = None

    search_dirs = [
        repo_root / "target" / "fast",
        repo_root / "target" / "release",
        repo_root / "target" / "debug",
    ]
    for d in search_dirs:
        if ctl_bin is None:
            cand = d / f"horizon-ctl{exe_ext}"
            if cand.is_file():
                ctl_bin = cand
        if game_bin is None:
            for gname in (f"absolute-minecraft{exe_ext}", f"horizon-client{exe_ext}", f"horizon-game{exe_ext}"):
                cand = d / gname
                if cand.is_file():
                    game_bin = cand
                    break

    res_dir: Path | None = None
    local_hc = repo_root / ".local" / "horizon-client"
    if local_hc.is_dir():
        for ver_dir in sorted(local_hc.iterdir(), reverse=True):
            if (ver_dir / "horizon-resources.json").is_file():
                res_dir = ver_dir
                break

    ready = bool(ctl_bin and game_bin and res_dir)
    missing: list[str] = []
    if not ctl_bin:
        missing.append("horizon-ctl (chạy `cargo build --profile fast --bin horizon-ctl`)")
    if not game_bin:
        missing.append("absolute-minecraft / horizon-client (chạy `cargo build --profile fast -p horizon-game`)")
    if not res_dir:
        missing.append(".local/horizon-client/26.3/horizon-resources.json (chưa chuẩn bị vanilla assets)")

    return {
        "ready": ready,
        "ctl_bin": str(ctl_bin) if ctl_bin else "",
        "game_bin": str(game_bin) if game_bin else "",
        "resources_dir": str(res_dir) if res_dir else "",
        "missing": missing,
    }


def build_isolated_launch_spec(
    repo_root: Path,
    mod_cfg: dict[str, Any],
    scratch_dir: Path,
    ctl_bin: Path,
    game_bin: Path,
    resources_dir: Path,
    width: int = 960,
    height: int = 540,
    timeout_sec: int = 90,
) -> dict[str, Any]:
    """Build 100% isolated environment + CLI args for `horizon-ctl launch`."""
    scratch = scratch_dir.resolve()
    home_dir = scratch / "horizon_home"
    launcher_home = scratch / "launcher_home"
    xdg_data = scratch / "xdg_data"
    xdg_cfg = scratch / "xdg_config"
    game_dir = scratch / "game_dir"
    socket_path = scratch / ("ctl.json" if os.name == "nt" else "ctl.sock")

    env = dict(os.environ)
    env["HORIZON_HOME"] = str(home_dir)
    env["HORIZON_LAUNCHER_HOME"] = str(launcher_home)
    env["XDG_DATA_HOME"] = str(xdg_data)
    env["XDG_CONFIG_HOME"] = str(xdg_cfg)
    env["HORIZON_NO_AUDIO"] = "1"
    env["HORIZON_LAUNCHER_NO_SELF_UPDATE"] = "1"
    env.pop("HORIZON_CONTROL", None)

    cmd = [
        str(ctl_bin),
        "--socket", str(socket_path),
        "--timeout", str(max(30, timeout_sec)),
        "launch",
        "--game", str(game_bin),
        "--world", "StudioCapture",
        "--seed", "42",
        "--creative",
        "--wait",
        "--offscreen",
        "--test-terrain",
        "--no-pause",
        "--time", "6000",
        "--weather", "clear",
        "--render-distance", "4",
        "--width", str(width),
        "--height", str(height),
        "--timeout-seconds", str(timeout_sec),
        "--resources", str(resources_dir),
        "--game-dir", str(game_dir),
        "--home", str(home_dir),
    ]

    hmod_rel = mod_cfg.get("horizon_mod_dir")
    dev_mods: list[str] = []
    if hmod_rel:
        hmod_abs = (repo_root / hmod_rel).resolve()
        if hmod_abs.is_dir():
            cmd.extend(["--dev-mod", str(hmod_abs)])
            dev_mods.append(str(hmod_abs))

    return {
        "cmd": cmd,
        "env": env,
        "socket_path": socket_path,
        "game_dir": game_dir,
        "home_dir": home_dir,
        "dev_mods": dev_mods,
    }


def _run_ctl(ctl_bin: Path, socket_path: Path, args: list[str], env: dict[str, str], cwd: Path, timeout: int = 35) -> tuple[int, Any, str]:
    proc = subprocess.run(
        [str(ctl_bin), "--socket", str(socket_path), "--timeout", str(timeout), *args],
        cwd=str(cwd),
        env=env,
        capture_output=True,
        text=True,
        encoding="utf-8",
        errors="replace",
        timeout=timeout + 10,
    )
    raw = (proc.stdout or "").strip()
    err = (proc.stderr or "").strip()
    parsed: Any = None
    if raw:
        for line in reversed(raw.splitlines()):
            line_s = line.strip()
            if line_s.startswith("{") or line_s.startswith("["):
                try:
                    parsed = json.loads(line_s)
                    break
                except Exception:
                    pass
    return proc.returncode, parsed, (err or raw)


def capture_filename(kind: str, target_id: str, baby: bool = False) -> str:
    suffix = "_baby" if baby and kind == "entity" else ""
    return f"{_safe_slug(kind)}_{_safe_slug(target_id)}{suffix}.png"


def get_cached_capture_info(
    repo_root: Path,
    mod_id: str,
    kind: str,
    target_id: str,
    baby: bool = False,
) -> dict[str, Any]:
    fname = capture_filename(kind, target_id, baby=baby)
    fp = repo_root / ".local" / "studio-captures" / _safe_slug(mod_id) / fname
    if not fp.is_file():
        return {"exists": False, "url": "", "file": fname}
    st = fp.stat()
    url = f"/api/capture?mod={urllib.parse.quote(_safe_slug(mod_id))}&file={urllib.parse.quote(fname)}&t={int(st.st_mtime)}"
    return {
        "exists": True,
        "url": url,
        "file": fname,
        "size_bytes": st.st_size,
        "updated_at": datetime.fromtimestamp(st.st_mtime).strftime("%Y-%m-%d %H:%M:%S"),
    }


def read_capture_png(repo_root: Path, mod_id: str, filename: str) -> bytes | None:
    """Safely serve a PNG strictly inside `.local/studio-captures/<mod_id>/`."""
    safe_mod = _safe_slug(mod_id)
    safe_file = Path(filename).name
    if not safe_file.lower().endswith(".png") or safe_file != filename or ".." in filename:
        return None
    base = (repo_root / ".local" / "studio-captures" / safe_mod).resolve()
    cand = (base / safe_file).resolve()
    if not str(cand).startswith(str(base)) or not cand.is_file():
        return None
    return cand.read_bytes()


def capture_live_preview(
    mod_cfg: dict[str, Any],
    repo_root: Path,
    kind: str,
    target_id: str,
    baby: bool = False,
) -> dict[str, Any]:
    """Launch an isolated offscreen Horizon instance, spawn/place/hold the target, and screenshot it."""
    if kind not in ("entity", "block", "item"):
        return {"ok": False, "error": f"Loại mục không hỗ trợ chụp in-game: {kind}"}
    tid = str(target_id or "").strip()
    if not tid:
        return {"ok": False, "error": "Thiếu ID mục cần chụp"}

    bins = find_game_binaries(repo_root)
    if not bins["ready"]:
        return {
            "ok": False,
            "error": "Chưa đủ binary/assets để chạy game thật: " + "; ".join(bins["missing"]),
            "binaries": bins,
        }

    ns = (mod_cfg.get("namespaces") or [mod_cfg["id"]])[0]
    full_id = tid if ":" in tid else f"{ns}:{tid}"
    ctl_bin = Path(bins["ctl_bin"])
    game_bin = Path(bins["game_bin"])
    res_dir = Path(bins["resources_dir"])

    t0 = time.perf_counter()
    with _CAPTURE_LOCK:
        scratch = Path(tempfile.mkdtemp(prefix="horizon_studio_live_"))
        launched = False
        log_tail = ""
        try:
            spec = build_isolated_launch_spec(
                repo_root, mod_cfg, scratch, ctl_bin, game_bin, res_dir,
                width=960, height=540, timeout_sec=120,
            )
            env = spec["env"]
            sock = spec["socket_path"]
            for d in (spec["home_dir"], spec["game_dir"], scratch / "launcher_home", scratch / "xdg_data", scratch / "xdg_config"):
                d.mkdir(parents=True, exist_ok=True)

            # 1. Launch isolated offscreen game and wait until world is ready
            proc = subprocess.run(
                spec["cmd"],
                cwd=str(spec["game_dir"]),
                env=env,
                capture_output=True,
                text=True,
                encoding="utf-8",
                errors="replace",
                timeout=135,
            )
            if proc.returncode != 0:
                log_file = sock.with_suffix(".log")
                if log_file.is_file():
                    log_tail = "\n".join(log_file.read_text("utf-8", errors="replace").splitlines()[-25:])
                err_txt = (proc.stdout or proc.stderr or "").strip()
                err_msg = f"Không khởi động được Horizon offscreen (exit {proc.returncode}): {err_txt}"
                try:
                    jerr = json.loads(err_txt)
                    if isinstance(jerr, dict):
                        base_e = str(jerr.get("error") or err_txt)
                        lt_arr = jerr.get("log_tail")
                        if isinstance(lt_arr, list) and lt_arr:
                            log_tail = "\n".join(str(x) for x in lt_arr[-20:])
                        err_msg = f"Horizon đóng sớm khi nạp game: {base_e}"
                except Exception:
                    pass
                return {
                    "ok": False,
                    "error": err_msg,
                    "log_tail": log_tail,
                    "elapsed_sec": round(time.perf_counter() - t0, 2),
                }
            launched = True

            # 2. Prepare clean daylight open-air flat photo stage at y=140 (zero hills/trees blocking!)
            _run_ctl(ctl_bin, sock, ["time", "6000"], env, spec["game_dir"])
            _run_ctl(ctl_bin, sock, ["tp", "0", "140", "-6"], env, spec["game_dir"])
            _run_ctl(ctl_bin, sock, ["wait", "4"], env, spec["game_dir"])
            _run_ctl(ctl_bin, sock, ["fill", "-9", "139", "-9", "9", "139", "9", "smooth_stone"], env, spec["game_dir"])
            _run_ctl(ctl_bin, sock, ["fill", "-9", "140", "-9", "9", "150", "9", "air"], env, spec["game_dir"])
            _run_ctl(ctl_bin, sock, ["tp", "0", "140", "-5.5"], env, spec["game_dir"])
            _run_ctl(ctl_bin, sock, ["look", "0", "4"], env, spec["game_dir"])
            _run_ctl(ctl_bin, sock, ["wait", "4"], env, spec["game_dir"])

            notes: list[str] = []
            if kind == "entity":
                rc, sres, serr = _run_ctl(
                    ctl_bin, sock,
                    ["summon", full_id, "0", "140", "0", *(["baby"] if baby else [])],
                    env, spec["game_dir"],
                )
                if rc != 0:
                    return {
                        "ok": False,
                        "error": f"Lệnh `/summon {full_id}` báo lỗi (mob chưa đăng ký hoặc sai ID trong game): {serr}",
                        "elapsed_sec": round(time.perf_counter() - t0, 2),
                    }
                _run_ctl(ctl_bin, sock, ["wait", "3"], env, spec["game_dir"])
                # Center camera directly on the spawned entity right before capture
                rc_e, ents_obj, _ = _run_ctl(ctl_bin, sock, ["entities", "24"], env, spec["game_dir"])
                ent_list = ents_obj if isinstance(ents_obj, list) else (ents_obj.get("entities") if isinstance(ents_obj, dict) else [])
                target_eid = None
                if isinstance(ent_list, list):
                    for e in ent_list:
                        if isinstance(e, dict) and (tid in str(e.get("type", "")).lower() or full_id in str(e.get("type", "")).lower()):
                            target_eid = e.get("id")
                            break
                    if target_eid is None and ent_list and isinstance(ent_list[0], dict):
                        target_eid = ent_list[0].get("id")
                if target_eid is not None:
                    _run_ctl(ctl_bin, sock, ["look-at-entity", str(target_eid)], env, spec["game_dir"])
                    notes.append(f"sân chụp phẳng y=140 · khóa entity #{target_eid}")
                _run_ctl(ctl_bin, sock, ["wait", "2"], env, spec["game_dir"])

            elif kind == "block":
                rc_b, _, berr = _run_ctl(ctl_bin, sock, ["setblock", "0", "140", "0", full_id], env, spec["game_dir"])
                if rc_b != 0:
                    return {
                        "ok": False,
                        "error": f"Lệnh `/setblock {full_id}` báo lỗi: {berr}",
                        "elapsed_sec": round(time.perf_counter() - t0, 2),
                    }
                _run_ctl(ctl_bin, sock, ["tp", "2.4", "141.0", "-2.4"], env, spec["game_dir"])
                _run_ctl(ctl_bin, sock, ["look-at-block", "0", "140", "0"], env, spec["game_dir"])
                _run_ctl(ctl_bin, sock, ["wait", "4"], env, spec["game_dir"])
                notes.append("đặt block trên sân phẳng (0, 140, 0)")

            elif kind == "item":
                rc_g, _, gerr = _run_ctl(ctl_bin, sock, ["give", full_id, "1"], env, spec["game_dir"])
                if rc_g != 0:
                    return {
                        "ok": False,
                        "error": f"Lệnh `/give {full_id}` báo lỗi: {gerr}",
                        "elapsed_sec": round(time.perf_counter() - t0, 2),
                    }
                _run_ctl(ctl_bin, sock, ["select", full_id], env, spec["game_dir"])
                _run_ctl(ctl_bin, sock, ["look", "0", "6"], env, spec["game_dir"])
                _run_ctl(ctl_bin, sock, ["wait", "4"], env, spec["game_dir"])
                notes.append("cầm item trên tay góc nhìn thứ nhất")

            # 3. Capture PNG screenshot
            tmp_png = scratch / "capture.png"
            rc_ss, _, sserr = _run_ctl(ctl_bin, sock, ["screenshot", str(tmp_png)], env, spec["game_dir"], timeout=35)
            if rc_ss != 0 or not tmp_png.is_file() or tmp_png.stat().st_size < 100:
                return {
                    "ok": False,
                    "error": f"Không chụp được screenshot PNG (exit {rc_ss}): {sserr}",
                    "elapsed_sec": round(time.perf_counter() - t0, 2),
                }

            # 4. Persist copy under `.local/studio-captures/<mod_id>/`
            out_dir = repo_root / ".local" / "studio-captures" / _safe_slug(mod_cfg["id"])
            out_dir.mkdir(parents=True, exist_ok=True)
            fname = capture_filename(kind, tid, baby=baby)
            out_png = out_dir / fname
            shutil.copy2(tmp_png, out_png)
            info = get_cached_capture_info(repo_root, mod_cfg["id"], kind, tid, baby=baby)
            stale_warning = ""
            try:
                bin_mtime = game_bin.stat().st_mtime
                newer_rs = [
                    rf for rf in (mod_cfg.get("rust_files") or [])
                    if (repo_root / rf).is_file() and (repo_root / rf).stat().st_mtime > bin_mtime + 2
                ]
                if newer_rs:
                    bt = datetime.fromtimestamp(bin_mtime).strftime("%Y-%m-%d %H:%M")
                    stale_warning = (
                        f"⚠️ Lưu ý: {game_bin.name} được build từ {bt} — cũ hơn {len(newer_rs)} file Rust "
                        f"({Path(newer_rs[0]).name}...). Chạy `cargo build --profile fast -p horizon-game` để thấy model/logic mới nhất!"
                    )
            except Exception:
                pass
            return {
                "ok": True,
                "full_id": full_id,
                "url": info["url"],
                "file": fname,
                "size_bytes": info.get("size_bytes", 0),
                "updated_at": info.get("updated_at", ""),
                "notes": ", ".join(notes),
                "stale_warning": stale_warning,
                "elapsed_sec": round(time.perf_counter() - t0, 2),
            }
        except subprocess.TimeoutExpired:
            return {
                "ok": False,
                "error": "Hết thời gian chờ Horizon phản hồi (>95s). Thử kiểm tra GPU/driver hoặc chạy ngoài sandbox.",
                "elapsed_sec": round(time.perf_counter() - t0, 2),
            }
        except Exception as exc:
            return {
                "ok": False,
                "error": f"Lỗi cầu nối horizon-ctl: {exc}",
                "elapsed_sec": round(time.perf_counter() - t0, 2),
            }
        finally:
            if launched:
                try:
                    _run_ctl(ctl_bin, spec["socket_path"], ["quit"], spec["env"], spec["game_dir"], timeout=12)
                except Exception:
                    pass
                time.sleep(0.3)
            shutil.rmtree(scratch, ignore_errors=True)


# ---------------------------------------------------------------------------
# 2. Progress Snapshot & Before/After Diff Tracker
# ---------------------------------------------------------------------------

def _snapshot_file(repo_root: Path, mod_id: str) -> Path:
    return repo_root / ".local" / "studio-snapshots" / f"{_safe_slug(mod_id)}.json"


def extract_snapshot_from_report(report: dict[str, Any], note: str = "") -> dict[str, Any]:
    counts = report.get("counts") or {}
    vi = report.get("vi_vn") or {}
    breakdown = {
        str(b.get("label", "")): {
            "have": int(b.get("have", 0)),
            "total": int(b.get("total", 0)),
            "pct": float(b.get("pct", 0.0)),
        }
        for b in (report.get("coverage_breakdown") or [])
        if b.get("label")
    }
    pillars = {
        str(p.get("id", "")): {
            "title": str(p.get("title", p.get("id", ""))),
            "have": int(p.get("have", 0)),
            "total": int(p.get("total", 0)),
            "pct": float(p.get("pct", 0.0)),
        }
        for p in (report.get("pillars") or [])
        if p.get("id")
    }
    return {
        "ts": datetime.now().strftime("%Y-%m-%d %H:%M:%S"),
        "note": str(note or "").strip()[:120],
        "score_pct": float(report.get("score_pct", 0.0)),
        "coverage_pct": float(report.get("coverage_pct", 100.0)),
        "quality_pct": float(report.get("quality_pct", report.get("score_pct", 0.0))),
        "counts": {
            "pass": int(counts.get("pass", 0)),
            "fail": int(counts.get("fail", 0)),
            "warn": int(counts.get("warn", 0)),
            "info": int(counts.get("info", 0)),
        },
        "behavior_matched": int(report.get("behavior_matched", 0)),
        "behavior_total": int(report.get("behavior_total", 0)),
        "vi_vn": {
            "have": int(vi.get("have", 0)),
            "total": int(vi.get("total", 0)),
            "pct": float(vi.get("pct", 0.0)),
        },
        "breakdown": breakdown,
        "pillars": pillars,
    }


def load_snapshots(repo_root: Path, mod_id: str) -> list[dict[str, Any]]:
    fp = _snapshot_file(repo_root, mod_id)
    if not fp.is_file():
        return []
    try:
        data = json.loads(fp.read_text("utf-8"))
        if isinstance(data, list):
            return [x for x in data if isinstance(x, dict)]
    except Exception:
        pass
    return []


def save_snapshot(repo_root: Path, mod_id: str, report: dict[str, Any], note: str = "") -> dict[str, Any]:
    snaps = load_snapshots(repo_root, mod_id)
    entry = extract_snapshot_from_report(report, note=note)
    snaps.append(entry)
    snaps = snaps[-30:]  # Keep last 30 milestones compact
    fp = _snapshot_file(repo_root, mod_id)
    fp.parent.mkdir(parents=True, exist_ok=True)
    fp.write_text(json.dumps(snaps, indent=2, ensure_ascii=False) + "\n", encoding="utf-8")
    return {
        "ok": True,
        "snapshot": entry,
        "count": len(snaps),
        "file": fp.relative_to(repo_root).as_posix() if str(fp).startswith(str(repo_root)) else str(fp),
    }


def compute_snapshot_diff(
    snapshots: list[dict[str, Any]],
    current_report: dict[str, Any],
) -> dict[str, Any]:
    """Compare the latest saved snapshot against the current live scan report."""
    if not snapshots:
        return {"has_snapshot": False, "snapshot_count": 0}

    prev = snapshots[-1]
    cur = extract_snapshot_from_report(current_report)

    prev_c = prev.get("counts") or {}
    cur_c = cur["counts"]
    prev_vi = prev.get("vi_vn") or {}
    cur_vi = cur["vi_vn"]

    breakdown_diffs: list[dict[str, Any]] = []
    all_bl = sorted(set((prev.get("breakdown") or {}).keys()) | set(cur["breakdown"].keys()))
    for lbl in all_bl:
        pb = (prev.get("breakdown") or {}).get(lbl) or {"have": 0, "total": 0, "pct": 0.0}
        cb = cur["breakdown"].get(lbl) or {"have": 0, "total": 0, "pct": 0.0}
        dh = int(cb["have"]) - int(pb["have"])
        dp = round(float(cb["pct"]) - float(pb["pct"]), 1)
        if dh != 0 or dp != 0.0:
            breakdown_diffs.append({
                "label": lbl,
                "prev_have": int(pb["have"]),
                "cur_have": int(cb["have"]),
                "total": int(cb["total"]),
                "delta_have": dh,
                "delta_pct": dp,
            })

    pillar_diffs: list[dict[str, Any]] = []
    all_pl = sorted(set((prev.get("pillars") or {}).keys()) | set(cur["pillars"].keys()))
    for pid in all_pl:
        pp = (prev.get("pillars") or {}).get(pid) or {"title": pid, "have": 0, "total": 0, "pct": 0.0}
        cp = cur["pillars"].get(pid) or {"title": pp.get("title", pid), "have": 0, "total": 0, "pct": 0.0}
        dh = int(cp["have"]) - int(pp["have"])
        dp = round(float(cp["pct"]) - float(pp["pct"]), 1)
        if dh != 0 or dp != 0.0:
            pillar_diffs.append({
                "id": pid,
                "title": cp.get("title") or pp.get("title") or pid,
                "prev_have": int(pp["have"]),
                "cur_have": int(cp["have"]),
                "total": int(cp["total"]),
                "delta_have": dh,
                "delta_pct": dp,
            })
    pillar_diffs.sort(key=lambda x: (-abs(x["delta_have"]), x["id"]))

    return {
        "has_snapshot": True,
        "snapshot_count": len(snapshots),
        "snapshot_ts": prev.get("ts", ""),
        "snapshot_note": prev.get("note", ""),
        "prev_score_pct": float(prev.get("score_pct", 0.0)),
        "cur_score_pct": cur["score_pct"],
        "delta_score": round(cur["score_pct"] - float(prev.get("score_pct", 0.0)), 1),
        "delta_coverage": round(cur["coverage_pct"] - float(prev.get("coverage_pct", 100.0)), 1),
        "delta_quality": round(cur["quality_pct"] - float(prev.get("quality_pct", 0.0)), 1),
        "delta_fail": int(cur_c["fail"]) - int(prev_c.get("fail", 0)),
        "delta_warn": int(cur_c["warn"]) - int(prev_c.get("warn", 0)),
        "delta_pass": int(cur_c["pass"]) - int(prev_c.get("pass", 0)),
        "delta_behavior": int(cur["behavior_matched"]) - int(prev.get("behavior_matched", 0)),
        "delta_vi_have": int(cur_vi["have"]) - int(prev_vi.get("have", 0)),
        "delta_vi_pct": round(float(cur_vi["pct"]) - float(prev_vi.get("pct", 0.0)), 1),
        "breakdown_diffs": breakdown_diffs,
        "pillar_diffs": pillar_diffs,
        "history": [
            {
                "ts": s.get("ts", ""),
                "note": s.get("note", ""),
                "score_pct": float(s.get("score_pct", 0.0)),
                "fail": int((s.get("counts") or {}).get("fail", 0)),
                "warn": int((s.get("counts") or {}).get("warn", 0)),
            }
            for s in snapshots[-10:]
        ],
    }
