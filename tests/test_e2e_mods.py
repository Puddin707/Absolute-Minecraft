"""CI-safe unit tests for `tools/e2e_mods.py` and `tools/e2e_mods/*` (no `.local/` or Cargo builds)."""

from __future__ import annotations

import importlib.util
import json
import os
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path
from unittest import mock

REPO_ROOT = Path(__file__).resolve().parent.parent
if str(REPO_ROOT) not in sys.path:
    sys.path.insert(0, str(REPO_ROOT))

from tools.e2e_mods import (
    discover_area_plugins,
    discover_ctl_plugins,
)
from tools.e2e_mods import common, parity_local


def _load_cli_module():
    spec = importlib.util.spec_from_file_location(
        "e2e_mods_cli_test_target", REPO_ROOT / "tools" / "e2e_mods.py"
    )
    assert spec is not None and spec.loader is not None
    mod = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(mod)
    return mod


CLI = _load_cli_module()


class E2eModsTests(unittest.TestCase):
    def test_cli_flag_parsing_and_alias_normalization(self) -> None:
        args = CLI.parse_args(
            [
                "--design-tier",
                "2",
                "--layer",
                "parity",
                "--area",
                "a5",
                "--area",
                "A1",
                "--mod",
                "ramcompat",
                "--mod",
                "ec_ad",
                "--case",
                "T2-A5-01",
                "--require-local",
                "--render",
                "--no-build",
                "--self-test",
                "--json",
                "out/report.json",
            ]
        )
        self.assertEqual(args.design_tier, "2")
        self.assertEqual(args.layer, "parity")
        self.assertEqual(CLI._normalize_areas(args.area), ["A5", "A1"])
        self.assertEqual(
            CLI._normalize_mods(args.mod),
            ["reliquified_artifacts", "archies_dinosaurs"],
        )
        self.assertEqual(CLI._normalize_cases(args.case), ["T2-A5-01"])
        self.assertTrue(args.require_local)
        self.assertTrue(args.render)
        self.assertTrue(args.no_build)
        self.assertTrue(args.self_test)
        self.assertEqual(args.json, "out/report.json")

        with self.assertRaises(ValueError):
            CLI._normalize_areas(["A99"])
        with self.assertRaises(ValueError):
            CLI._normalize_mods(["nonexistent_mod"])

    def test_isolation_workspace_and_env_setup(self) -> None:
        with common.IsolatedWorkspace(prefix="e2e-test-ws-") as ws:
            ws_root = ws.root
            self.assertTrue(ws.horizon_home.is_dir())
            self.assertTrue(ws.launcher_home.is_dir())
            self.assertTrue(ws.xdg_data.is_dir())
            self.assertTrue(ws.xdg_config.is_dir())
            self.assertTrue(ws.game_dir.is_dir())
            self.assertTrue(ws.cwd.is_dir())
            self.assertTrue(ws.probe_work.is_dir())

            env = ws.env(base={"PATH": os.environ.get("PATH", "")})
            self.assertEqual(env["HORIZON_HOME"], str(ws.horizon_home))
            self.assertEqual(env["HORIZON_LAUNCHER_HOME"], str(ws.launcher_home))
            self.assertEqual(env["XDG_DATA_HOME"], str(ws.xdg_data))
            self.assertEqual(env["XDG_CONFIG_HOME"], str(ws.xdg_config))
            self.assertEqual(env["HORIZON_NO_AUDIO"], "1")
            self.assertEqual(env["HORIZON_LAUNCHER_NO_SELF_UPDATE"], "1")
            self.assertEqual(env["HORIZON_TELEMETRY_URL"], "off")
            # All isolation dirs must be distinct inside the scratch root
            dirs = {
                env["HORIZON_HOME"],
                env["HORIZON_LAUNCHER_HOME"],
                env["XDG_DATA_HOME"],
                env["XDG_CONFIG_HOME"],
                str(ws.game_dir),
                str(ws.cwd),
            }
            self.assertEqual(len(dirs), 6)
        self.assertFalse(ws_root.exists())

    def test_cargo_profile_fast_and_ctl_launch_commands(self) -> None:
        build_cmd = common.build_probe_cmd()
        self.assertIn("--profile", build_cmd)
        self.assertEqual(build_cmd[build_cmd.index("--profile") + 1], "fast")

        with tempfile.TemporaryDirectory() as tmp:
            t = Path(tmp)
            probe_cmd = common.run_probe_cmd(
                resources_dir=t / "res",
                mods_dir=t / "mods",
                out_json=t / "out.json",
                work_dir=t / "work",
                no_build=False,
            )
            self.assertEqual(probe_cmd[probe_cmd.index("--profile") + 1], "fast")
            self.assertIn("mod_e2e_probe", probe_cmd)

            nobuild_cmd = common.run_probe_cmd(
                resources_dir=t / "res",
                mods_dir=t / "mods",
                out_json=t / "out.json",
                work_dir=t / "work",
                no_build=True,
                repo_root=t,
            )
            self.assertTrue(
                nobuild_cmd[0].endswith(("mod_e2e_probe", "mod_e2e_probe.exe"))
            )
            self.assertIn(os.path.join("target", "fast", "examples"), nobuild_cmd[0])

            layer_b_cmd = common.run_layer_b_cmd()
            self.assertEqual(layer_b_cmd[layer_b_cmd.index("--profile") + 1], "fast")
            self.assertIn("game::e2e_mods_tests::e2e_suite_runner", layer_b_cmd)

            with self.assertRaises(ValueError):
                common.assert_profile_fast(["cargo", "test", "-p", "horizon-client"])
            with self.assertRaises(ValueError):
                common.assert_profile_fast(
                    ["cargo", "build", "--profile", "fast", "--all-targets"]
                )

            layer_b_build_cmd = common.build_layer_b_cmd()
            self.assertEqual(
                layer_b_build_cmd[layer_b_build_cmd.index("--profile") + 1], "fast"
            )
            self.assertIn("--no-run", layer_b_build_cmd)
            self.assertIn("--message-format=json", layer_b_build_cmd)

            ctl_headless = common.build_ctl_launch_cmd(
                repo_root=t,
                socket_path=t / "ctl.sock",
                resources_dir=t / "res",
                game_dir=t / "game",
                render=False,
            )
            self.assertIn("--headless", ctl_headless)
            self.assertNotIn("--offscreen", ctl_headless)
            self.assertTrue(
                any("absolute-minecraft" in tok for tok in ctl_headless)
            )

            ctl_render = common.build_ctl_launch_cmd(
                repo_root=t,
                socket_path=t / "ctl.sock",
                resources_dir=t / "res",
                game_dir=t / "game",
                render=True,
            )
            self.assertIn("--offscreen", ctl_render)
            self.assertNotIn("--headless", ctl_render)

    def test_plugin_discovery_hook_loads_dropin_modules_without_editing_runner(self) -> None:
        plugins = discover_area_plugins()
        self.assertTrue(any(p.__name__.endswith(".area_a1_a5") for p in plugins))
        _ = discover_ctl_plugins()

        with tempfile.TemporaryDirectory() as tmp:
            pkg_dir = Path(tmp) / "fake_e2e_pkg"
            pkg_dir.mkdir()
            (pkg_dir / "__init__.py").write_text("", encoding="utf-8")
            (pkg_dir / "area_a1_a5.py").write_text("NAME = 'a1_a5'\n", encoding="utf-8")
            (pkg_dir / "area_a7_a9.py").write_text("NAME = 'a7_a9'\n", encoding="utf-8")
            (pkg_dir / "ctl_scenarios.py").write_text("NAME = 'ctl'\n", encoding="utf-8")
            sys.path.insert(0, tmp)
            try:
                loaded_areas = discover_area_plugins(package="fake_e2e_pkg")
                names = [m.NAME for m in loaded_areas]
                self.assertEqual(names, ["a1_a5", "a7_a9"])
                loaded_ctl = discover_ctl_plugins(package="fake_e2e_pkg")
                self.assertEqual([m.NAME for m in loaded_ctl], ["ctl"])
            finally:
                sys.path.remove(tmp)

    def test_missing_local_graceful_skip_vs_require_local_failure(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            h_art = root / "horizon-mods" / "artifacts"
            h_art.mkdir(parents=True)
            (h_art / "horizon-mod.toml").write_text(
                'id = "artifacts"\nname = "Artifacts"\nversion = "1.0.0"\napi = "0.2"\n',
                encoding="utf-8",
            )
            missing_local = root / ".local_absent"
            json_out = root / "verdict.json"

            # Without --require-local: graceful skip -> exit 0
            rc_skip = CLI.main(
                [
                    "--repo-root",
                    str(root),
                    "--local-dir",
                    str(missing_local),
                    "--layer",
                    "parity",
                    "--area",
                    "A5",
                    "--mod",
                    "artifacts",
                    "--case",
                    "T1-A5-01",
                    "--json",
                    str(json_out),
                ]
            )
            self.assertEqual(rc_skip, 0)
            verdict = json.loads(json_out.read_text(encoding="utf-8"))
            self.assertFalse(verdict["local_present"])
            self.assertEqual(verdict["cases"][0]["status"], "skip")

            # With --require-local: fails non-zero (exit 2)
            rc_req = CLI.main(
                [
                    "--repo-root",
                    str(root),
                    "--local-dir",
                    str(missing_local),
                    "--layer",
                    "parity",
                    "--area",
                    "A5",
                    "--mod",
                    "artifacts",
                    "--require-local",
                    "--json",
                    str(json_out),
                ]
            )
            self.assertEqual(rc_req, 2)

    def test_png_mcmeta_frame_ratio_validator_positive_and_negative(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            d = Path(tmp)

            # Positive 1: 16x32 strip with default animation
            p_ok1 = d / "ok1.png"
            m_ok1 = d / "ok1.png.mcmeta"
            p_ok1.write_bytes(parity_local._make_minimal_png(16, 32))
            m_ok1.write_text('{"animation": {"frametime": 2}}', encoding="utf-8")
            self.assertEqual(parity_local.validate_png_mcmeta_pair(p_ok1, m_ok1), [])

            # Positive 2: 16x256 strip with explicit 16x32 frames (matches waystones warp_portal)
            p_ok2 = d / "ok2.png"
            m_ok2 = d / "ok2.png.mcmeta"
            p_ok2.write_bytes(parity_local._make_minimal_png(16, 256))
            m_ok2.write_text(
                '{"animation": {"frametime": 3, "width": 16, "height": 32}}',
                encoding="utf-8",
            )
            self.assertEqual(parity_local.validate_png_mcmeta_pair(p_ok2, m_ok2), [])

            # Positive 3: 160x2304 tooltip frame strip with 36 frames (160x64 each)
            p_ok3 = d / "ok3.png"
            m_ok3 = d / "ok3.png.mcmeta"
            p_ok3.write_bytes(parity_local._make_minimal_png(160, 2304))
            m_ok3.write_text(
                json.dumps({"animation": {"frames": list(range(36))}}),
                encoding="utf-8",
            )
            self.assertEqual(parity_local.validate_png_mcmeta_pair(p_ok3, m_ok3), [])

            # Negative 1: Static 16x16 PNG paired with animation .mcmeta
            p_bad1 = d / "bad1.png"
            m_bad1 = d / "bad1.png.mcmeta"
            p_bad1.write_bytes(parity_local._make_minimal_png(16, 16))
            m_bad1.write_text('{"animation": {}}', encoding="utf-8")
            self.assertTrue(parity_local.validate_png_mcmeta_pair(p_bad1, m_bad1))

            # Negative 2: Non-multiple 16x24 strip
            p_bad2 = d / "bad2.png"
            m_bad2 = d / "bad2.png.mcmeta"
            p_bad2.write_bytes(parity_local._make_minimal_png(16, 24))
            m_bad2.write_text('{"animation": {"frametime": 2}}', encoding="utf-8")
            self.assertTrue(parity_local.validate_png_mcmeta_pair(p_bad2, m_bad2))

            # Negative 3: Out-of-bounds frame index in frames list
            p_bad3 = d / "bad3.png"
            m_bad3 = d / "bad3.png.mcmeta"
            p_bad3.write_bytes(parity_local._make_minimal_png(16, 32))
            m_bad3.write_text('{"animation": {"frames": [0, 1, 5]}}', encoding="utf-8")
            self.assertTrue(parity_local.validate_png_mcmeta_pair(p_bad3, m_bad3))

            # Negative 4: Orphan .mcmeta missing companion PNG
            self.assertTrue(
                parity_local.validate_png_mcmeta_pair(d / "missing.png", m_ok1)
            )

    def test_namespace_alias_mapping(self) -> None:
        self.assertEqual(common.resolve_mod_alias("ramcompat"), "reliquified_artifacts")
        self.assertEqual(
            common.resolve_mod_alias("reliquified_artifacts"), "reliquified_artifacts"
        )
        self.assertEqual(common.resolve_mod_alias("ec_ad"), "archies_dinosaurs")
        self.assertEqual(
            common.resolve_mod_alias("archies_dinosaurs"), "archies_dinosaurs"
        )
        self.assertIn("ramcompat", common.mod_namespaces("reliquified_artifacts"))
        self.assertIn("ec_ad", common.mod_namespaces("archies_dinosaurs"))

        alias_res = parity_local.run_namespace_alias_fixture()
        self.assertEqual(alias_res["status"], "pass", alias_res["detail"])

    def test_parity_comparator_positive_and_negative_fixtures(self) -> None:
        neg_res = parity_local.run_negative_missing_asset_fixtures()
        self.assertEqual(neg_res["status"], "pass", neg_res["detail"])

        # Also verify positive complete synthetic match + corrupt OGG detection
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            local_dir = root / ".local"
            java_res = local_dir / "artifacts-java/common/src/main/resources"
            java_src = local_dir / "artifacts-java/common/src/main/java/artifacts/registry/ModEntityTypes.java"
            h_mod = root / "horizon-mods/artifacts"
            h_mod.mkdir(parents=True)
            (h_mod / "horizon-mod.toml").write_text(
                'id = "artifacts"\nname = "Artifacts"\nversion = "1.0.0"\napi = "0.2"\nnamespaces = ["artifacts"]\n',
                encoding="utf-8",
            )
            for base in (java_res, h_mod):
                (base / "assets/artifacts/lang").mkdir(parents=True, exist_ok=True)
                (base / "assets/artifacts/lang/en_us.json").write_text('{"k": "v"}', encoding="utf-8")
                if base is h_mod:
                    (base / "assets/artifacts/lang/vi_vn.json").write_text('{"k": "v"}', encoding="utf-8")
                tex = base / "assets/artifacts/textures/item"
                tex.mkdir(parents=True, exist_ok=True)
                (tex / "orb.png").write_bytes(parity_local._make_minimal_png(16, 32))
                (tex / "orb.png.mcmeta").write_text('{"animation": {"frametime": 2}}', encoding="utf-8")
                snd = base / "assets/artifacts/sounds/item"
                snd.mkdir(parents=True, exist_ok=True)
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
            ent = h_mod / "data/artifacts/horizon/entity_type"
            ent.mkdir(parents=True, exist_ok=True)
            (ent / "mimic.json").write_text('{"width": 0.8, "height": 0.8}', encoding="utf-8")
            citadel_rs = root / "crates/horizon-client/src/mobs/citadel.rs"
            citadel_rs.parent.mkdir(parents=True, exist_ok=True)
            citadel_rs.write_text(
                'pub fn dims(id: &str) -> (f32, f32, f32) { match id { "artifacts:mimic" => (0.8, 0.8, 0.8), _ => (0.6, 1.8, 1.6) } }\n',
                encoding="utf-8",
            )

            ok_res = parity_local.run_local_parity_audit(
                root, local_dir, mod_ids=["artifacts"], require_local=True
            )
            self.assertEqual(ok_res["status"], "pass", ok_res["detail"])

            # Corrupt Ogg header -> structural validator rejects it
            (h_mod / "assets/artifacts/sounds/item/ding.ogg").write_bytes(b"RIFF" + b"\x00" * 32)
            bad_ogg = parity_local.run_local_parity_audit(
                root, local_dir, mod_ids=["artifacts"], require_local=True
            )
            self.assertEqual(bad_ogg["status"], "fail")
            self.assertTrue(bad_ogg["structural"]["errors"])

    def test_cli_subprocess_help_and_self_test_verdict_json(self) -> None:
        help_proc = subprocess.run(
            [sys.executable, str(REPO_ROOT / "tools/e2e_mods.py"), "--help"],
            cwd=str(REPO_ROOT),
            capture_output=True,
            text=True,
            check=False,
        )
        self.assertEqual(help_proc.returncode, 0, help_proc.stderr)
        self.assertIn("--design-tier", help_proc.stdout)
        self.assertIn("--require-local", help_proc.stdout)

        with tempfile.TemporaryDirectory() as tmp:
            json_out = Path(tmp) / "self_test.json"
            env = {**os.environ, "HORIZON_E2E_IN_UNITTEST": "1"}
            proc = subprocess.run(
                [
                    sys.executable,
                    str(REPO_ROOT / "tools/e2e_mods.py"),
                    "--layer",
                    "parity",
                    "--area",
                    "A5",
                    "--design-tier",
                    "2",
                    "--self-test",
                    "--no-build",
                    "--json",
                    str(json_out),
                ],
                cwd=str(REPO_ROOT),
                env=env,
                capture_output=True,
                text=True,
                check=False,
            )
            self.assertEqual(proc.returncode, 0, proc.stdout + proc.stderr)
            report = json.loads(json_out.read_text(encoding="utf-8"))
            self.assertEqual(report["schema_version"], 1)
            self.assertEqual(report["summary"]["failed"], 0)
            ids = {c["id"] for c in report["cases"]}
            self.assertEqual(
                ids,
                {"T2-A5-01", "T2-A5-02", "T2-A5-03", "T2-A5-04", "T2-A5-05"},
            )

    def test_run_probe_and_run_layer_b_cwd_separation(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            repo_root = Path(tmp) / "repo"
            local_dir = repo_root / ".local"
            resources_dir = local_dir / "horizon-client" / "26.3"
            mods_dir = repo_root / "horizon-mods"
            resources_dir.mkdir(parents=True)
            mods_dir.mkdir(parents=True)

            probe_bin = common.binary_path(
                repo_root / "target" / "fast" / "examples", "mod_e2e_probe"
            )
            probe_bin.parent.mkdir(parents=True, exist_ok=True)
            probe_bin.write_bytes(b"stub")

            test_bin = common.binary_path(
                repo_root / "target" / "fast" / "build" / "horizon-client" / "abc123" / "out",
                "horizon_client-abc123",
            )
            test_bin.parent.mkdir(parents=True, exist_ok=True)
            test_bin.write_bytes(b"stub")
            if os.name != "nt":
                os.chmod(test_bin, 0o755)

            with common.IsolatedWorkspace(prefix="e2e-cwd-test-") as ws:
                # 1. run_probe(no_build=False): cargo build in repo_root, binary in ws.cwd
                ctx_build = common.E2eContext(
                    repo_root=repo_root,
                    local_dir=local_dir,
                    resources_dir=resources_dir,
                    mods_dir=mods_dir,
                    workspace=ws,
                    no_build=False,
                )
                calls: list[tuple[list[str], str]] = []

                def fake_probe_run(cmd, **kwargs):
                    calls.append((list(cmd), kwargs["cwd"]))
                    if Path(cmd[0]).name.startswith("mod_e2e_probe"):
                        ws.probe_out.write_text(
                            json.dumps({"status": "ok", "mods": [], "registries": {}}),
                            encoding="utf-8",
                        )
                    return subprocess.CompletedProcess(cmd, 0, stdout="", stderr="")

                with mock.patch("tools.e2e_mods.common.subprocess.run", side_effect=fake_probe_run):
                    res = common.run_probe(ctx_build)
                self.assertEqual(res["status"], "ok")
                self.assertEqual(len(calls), 2)
                self.assertEqual(Path(calls[0][0][0]).name.lower(), "cargo")
                self.assertEqual(calls[0][1], str(repo_root))
                self.assertEqual(calls[1][0][0], str(probe_bin))
                self.assertEqual(calls[1][1], str(ws.cwd))

                # 2. run_layer_b(no_build=False): cargo test --no-run in repo_root, test binary in ws.cwd
                calls.clear()
                cargo_artifact_line = json.dumps(
                    {
                        "reason": "compiler-artifact",
                        "target": {"kind": ["lib"], "name": "horizon-client"},
                        "profile": {"test": True},
                        "executable": str(test_bin),
                    }
                )

                def fake_layer_b_run(cmd, **kwargs):
                    calls.append((list(cmd), kwargs["cwd"]))
                    if Path(cmd[0]).name.lower() == "cargo":
                        return subprocess.CompletedProcess(
                            cmd, 0, stdout=cargo_artifact_line + "\n", stderr=""
                        )
                    ws.rust_e2e_json.write_text(
                        json.dumps({"status": "ok", "cases": [], "summary": {"total": 0}}),
                        encoding="utf-8",
                    )
                    return subprocess.CompletedProcess(cmd, 0, stdout="", stderr="")

                with mock.patch("tools.e2e_mods.common.subprocess.run", side_effect=fake_layer_b_run):
                    res_b = common.run_layer_b(ctx_build)
                self.assertEqual(res_b["status"], "ok")
                self.assertEqual(len(calls), 2)
                self.assertEqual(Path(calls[0][0][0]).name.lower(), "cargo")
                self.assertIn("--no-run", calls[0][0])
                self.assertEqual(calls[0][1], str(repo_root))
                self.assertEqual(calls[1][0][0], str(test_bin))
                self.assertEqual(calls[1][1], str(ws.cwd))

                # 3. run_layer_b(no_build=True) with prebuilt binary: runs binary directly in ws.cwd
                calls.clear()
                ctx_nobuild = common.E2eContext(
                    repo_root=repo_root,
                    local_dir=local_dir,
                    resources_dir=resources_dir,
                    mods_dir=mods_dir,
                    workspace=ws,
                    no_build=True,
                )
                with mock.patch("tools.e2e_mods.common.subprocess.run", side_effect=fake_layer_b_run):
                    res_b_nb = common.run_layer_b(ctx_nobuild)
                self.assertEqual(res_b_nb["status"], "ok")
                self.assertEqual(len(calls), 1)
                self.assertEqual(calls[0][0][0], str(test_bin))
                self.assertEqual(calls[0][1], str(ws.cwd))

                # 4. run_layer_b(no_build=True) when no prebuilt binary exists: falls back to cargo in repo_root
                calls.clear()
                test_bin.unlink()
                with mock.patch("tools.e2e_mods.common.subprocess.run", side_effect=fake_layer_b_run):
                    res_b_fb = common.run_layer_b(ctx_nobuild)
                self.assertEqual(res_b_fb["status"], "ok")
                self.assertEqual(len(calls), 1)
                self.assertEqual(Path(calls[0][0][0]).name.lower(), "cargo")
                self.assertEqual(calls[0][1], str(repo_root))

    def test_compare_probe_with_local_flags_invalid_mcmeta(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            missing_local = root / ".local_missing"
            probe_data = {
                "status": "ok",
                "registries": {},
                "assets": {
                    "sounds_events": [],
                    "missing_oggs": [],
                    "mcmeta": [
                        {
                            "path": "assets/artifacts/textures/item/s16.png.mcmeta",
                            "png_width": 16,
                            "png_height": 16,
                            "valid_frame_divisibility": False,
                            "error": "static 16x16 PNG paired with animation .mcmeta",
                        }
                    ],
                },
                "lang": {"missing_vi_vn_mods": []},
            }
            cmp_res = parity_local.compare_probe_with_local(
                probe_data, root, missing_local
            )
            self.assertEqual(cmp_res["status"], "fail")
            cats = {g["category"] for g in cmp_res["gaps"]}
            self.assertIn("probe.invalid_mcmeta", cats)


if __name__ == "__main__":
    unittest.main()
