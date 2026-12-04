//! Layer B in-process Headless `Game` E2E dispatcher for all 11 Horizon mods.
//!
//! Registered as a single `#[ignore = "e2e"]` test in:
//! - `tools/ci/ignored-test-exceptions.json`
//! - `tools/ci/ignored-tests/manual-horizon-client-e2e.txt`
//!
//! Driven by `tools/e2e_mods.py` via `HORIZON_TEST_RESOURCES` and `HORIZON_E2E_*` env filters.

#[path = "e2e_mods_suite/suite.rs"]
mod e2e_mods_suite;

use crate::game::{Audio, Game, Options, Progress, Settings, execution_role, load_resources};
use horizon_assets::resource_source::ResourceRoot;
use horizon_client::mod_content::{self, ContentMod};
use mod_api::Authority;
use serde_json::json;
use std::collections::{BTreeSet, HashSet};
use std::fs;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Instant;

struct ModdedRootCache {
    _temp: tempfile::TempDir,
    scratch_root: PathBuf,
    resolved: ResourceRoot,
}

pub(crate) struct E2eContext {
    pub resources: PathBuf,
    pub repo_root: PathBuf,
    modded_cache: Option<ModdedRootCache>,
}

impl E2eContext {
    pub(crate) fn with_vanilla_game<R>(&self, test: impl FnOnce(&mut Game<'_>) -> R) -> R {
        let mut out = None;
        crate::game::native_entity_refs::tests::with_game_at(self.resources.clone(), |game| {
            out = Some(test(game));
        });
        out.expect("with_game_at must invoke closure")
    }

    pub(crate) fn with_vanilla_client_game<R>(&self, test: impl FnOnce(&mut Game<'_>) -> R) -> R {
        let mut out = None;
        crate::game::native_entity_refs::tests::with_game_role(
            self.resources.clone(),
            execution_role::ExecutionRole::Client,
            |game| {
                out = Some(test(game));
            },
        );
        out.expect("with_game_role must invoke closure")
    }

    pub(crate) fn modded_resource_root(&mut self) -> Result<(PathBuf, ResourceRoot), String> {
        if self.modded_cache.is_none() {
            let temp = tempfile::tempdir().map_err(|e| format!("tempdir failed: {e}"))?;
            let scratch_root = temp.path().join("horizon-root");
            let jar_store = temp.path().join("jars");
            let cache_dir = temp.path().join("cache");
            fs::create_dir_all(&scratch_root).map_err(|e| e.to_string())?;
            fs::create_dir_all(&jar_store).map_err(|e| e.to_string())?;
            fs::create_dir_all(&cache_dir).map_err(|e| e.to_string())?;

            let mods_dir = self.repo_root.join("horizon-mods");
            let mut mods = Vec::new();
            let mut inventory = Vec::new();
            for id in [
                "waystones",
                "alexsmobs",
                "archies_dinosaurs",
                "curios",
                "artifacts",
                "relics",
                "reliquified_artifacts",
            ] {
                let dir = mods_dir.join(id);
                if !dir.join("horizon-mod.toml").is_file() {
                    continue;
                }
                let pkg = horizon_mod_package::Package::read(&dir)
                    .map_err(|e| format!("read package {id}: {e}"))?;
                let content =
                    horizon_mod_package::Content::read_declaring(&dir, &pkg.manifest, &[])
                        .map_err(|e| format!("read content {id}: {e}"))?;
                inventory.push((pkg.manifest.id.clone(), pkg.manifest.side));
                mods.push(ContentMod {
                    id: pkg.manifest.id.clone(),
                    content,
                    jars: pkg.manifest.jar,
                });
            }
            mods.sort_by(|a, b| a.id.cmp(&b.id));
            let _ = mod_content::drop_dangling_remainders(&mut mods);
            let enabled = horizon_mod_package::enabled::EnabledMods::new(inventory);
            mod_content::build(&self.resources, &jar_store, &mods, &scratch_root, &enabled)
                .map_err(|e| format!("mod_content::build failed: {e}"))?;
            let resolved = mod_content::resolved_resources(
                &self.resources,
                scratch_root.clone(),
                &jar_store,
                &mods,
                cache_dir,
            )
            .map_err(|e| format!("mod_content::resolved_resources failed: {e}"))?;
            self.modded_cache = Some(ModdedRootCache {
                _temp: temp,
                scratch_root,
                resolved,
            });
        }
        let cached = self.modded_cache.as_ref().expect("cached");
        Ok((cached.scratch_root.clone(), cached.resolved.clone()))
    }

    pub(crate) fn with_modded_game<R>(
        &mut self,
        role: execution_role::ExecutionRole,
        test: impl FnOnce(&mut Game<'_>) -> R,
    ) -> Result<R, String> {
        let (scratch_root, resolved) = self.modded_resource_root()?;
        let (registry, _) = horizon_world::level::data::load_registry_with_flags(&scratch_root)
            .map_err(|e| format!("load_registry_with_flags: {e}"))?;
        let ids: HashSet<_> = (0..registry.len())
            .filter_map(|i| {
                registry
                    .state(horizon_world::registry::BlockStateId(i as u32))
                    .map(|s| s.name.clone())
            })
            .collect();
        crate::game::api_values::register_game_keys(ids);
        crate::game::mods::register_iterated_registries(&scratch_root)
            .map_err(|e| format!("register_iterated_registries: {e}"))?;
        crate::game::mods::resolve_particle_providers(resolved.source())
            .map_err(|e| format!("resolve_particle_providers: {e}"))?;

        let saves = tempfile::tempdir().map_err(|e| format!("save tempdir: {e}"))?;
        let settings = Settings::default();
        let loaded = load_resources(
            resolved.clone(),
            Vec::new(),
            None,
            &self.resources,
            &settings,
            Instant::now(),
            false,
            role,
            &Progress::new(),
            &mut |_, _| unreachable!(),
        )
        .map_err(|e| format!("load_resources: {e}"))?;

        let mut options = Options::parse(std::iter::empty())
            .map_err(|e| format!("Options::parse: {e}"))?
            .ok_or_else(|| "Options::parse returned None".to_owned())?;
        options.resources = scratch_root;
        options.execution_role = role;
        options.game_dir = Some(saves.path().to_path_buf());

        let mut game = Game::new(
            &loaded.resources,
            loaded.pack,
            loaded.gui.ok_or_else(|| "missing loaded gui".to_owned())?,
            options,
            settings,
            Audio::silent(resolved.source()),
            None,
        )
        .map_err(|e| format!("Game::new: {e}"))?;
        game.reset_entity_residency();
        game.native_lifecycle
            .begin_open(Authority::IntegratedServer);
        crate::game::native_entity_refs::tests::resolve_parts(&game)?;
        game.save = Arc::new(horizon_client::save::SaveDir::new(
            saves.path().to_path_buf(),
            horizon_client::save::LevelShape::OVERWORLD,
        ));
        Ok(test(&mut game))
    }
}

pub(crate) struct E2eCase {
    pub id: &'static str,
    pub area: &'static str,
    pub tier: u8,
    pub mods: &'static [&'static str],
    pub baseline_passing: bool,
    pub run: fn(&mut E2eContext) -> Result<(), String>,
}

fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .and_then(Path::parent)
        .map(Path::to_path_buf)
        .unwrap_or_else(|| PathBuf::from("."))
}

fn normalize_mod_id(raw: &str) -> String {
    match raw.trim().to_ascii_lowercase().as_str() {
        "ec_ad" | "archies-dinosaurs-java" => "archies_dinosaurs".to_owned(),
        "ramcompat" | "ram-compat-java" => "reliquified_artifacts".to_owned(),
        "carryon" => "carry_on".to_owned(),
        "appleskin" => "apple_skin".to_owned(),
        "enchdesc" => "ench_desc".to_owned(),
        other => other.to_owned(),
    }
}

fn parse_csv_filter(var: &str, normalize_mods: bool) -> Option<BTreeSet<String>> {
    let raw = std::env::var(var).ok()?;
    let trimmed = raw.trim();
    if trimmed.is_empty() || trimmed.eq_ignore_ascii_case("all") {
        return None;
    }
    let set: BTreeSet<String> = trimmed
        .split(',')
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(|s| {
            if normalize_mods {
                normalize_mod_id(s)
            } else {
                s.to_ascii_lowercase()
            }
        })
        .collect();
    if set.is_empty() { None } else { Some(set) }
}

fn case_matches(
    case: &E2eCase,
    tiers: Option<&BTreeSet<String>>,
    areas: Option<&BTreeSet<String>>,
    mods: Option<&BTreeSet<String>>,
    ids: Option<&BTreeSet<String>>,
) -> bool {
    if let Some(t) = tiers
        && !t.contains(&case.tier.to_string())
    {
        return false;
    }
    if let Some(a) = areas
        && !a.contains(&case.area.to_ascii_lowercase())
    {
        return false;
    }
    if let Some(m) = mods {
        let matches_mod = case.mods.iter().any(|cm| {
            let norm = normalize_mod_id(cm);
            norm == "all" || m.contains(&norm)
        });
        if !matches_mod {
            return false;
        }
    }
    if let Some(c) = ids
        && !c.contains(&case.id.to_ascii_lowercase())
    {
        return false;
    }
    true
}

fn write_json_report(path: &Path, report: &serde_json::Value) -> Result<(), String> {
    if let Some(parent) = path.parent().filter(|p| !p.as_os_str().is_empty()) {
        fs::create_dir_all(parent)
            .map_err(|e| format!("create report directory {}: {e}", parent.display()))?;
    }
    let bytes =
        serde_json::to_vec_pretty(report).map_err(|e| format!("serialize E2E JSON report: {e}"))?;
    fs::write(path, bytes).map_err(|e| format!("write E2E JSON report {}: {e}", path.display()))
}

fn panic_message(payload: Box<dyn std::any::Any + Send>) -> String {
    if let Some(s) = payload.downcast_ref::<&str>() {
        (*s).to_owned()
    } else if let Some(s) = payload.downcast_ref::<String>() {
        s.clone()
    } else {
        "panicked with non-string payload".to_owned()
    }
}

#[test]
#[ignore = "e2e"]
fn e2e_suite_runner() {
    let require_local = std::env::var("HORIZON_E2E_REQUIRE_LOCAL").as_deref() == Ok("1");
    let self_test = std::env::var("HORIZON_E2E_SELF_TEST").as_deref() == Ok("1");
    let json_out = std::env::var_os("HORIZON_E2E_JSON")
        .filter(|v| !v.is_empty())
        .map(PathBuf::from);

    let resources = std::env::var_os("HORIZON_TEST_RESOURCES")
        .filter(|v| !v.is_empty())
        .map(PathBuf::from);
    let Some(resources) = resources.filter(|p| p.is_dir()) else {
        if require_local {
            panic!(
                "HORIZON_TEST_RESOURCES must point to prepared resources when HORIZON_E2E_REQUIRE_LOCAL=1"
            );
        }
        if let Some(out) = json_out.as_deref() {
            write_json_report(
                out,
                &json!({
                    "status": "skipped",
                    "reason": "missing_resources",
                    "self_test": self_test,
                    "summary": {
                        "total": 0,
                        "passed": 0,
                        "failed": 0,
                        "skipped": 0,
                    },
                    "cases": [],
                }),
            )
            .expect("write E2E skip JSON report");
        }
        println!("E2E_SUITE_SKIPPED:missing_resources");
        return;
    };

    let tiers = parse_csv_filter("HORIZON_E2E_TIER", false);
    let areas = parse_csv_filter("HORIZON_E2E_AREA", false);
    let mods = parse_csv_filter("HORIZON_E2E_MOD", true);
    let ids = parse_csv_filter("HORIZON_E2E_CASE", false);

    let mut all_cases = Vec::new();
    all_cases.extend(e2e_mods_suite::a1_a5::cases());
    all_cases.extend(e2e_mods_suite::a7_a9::cases());
    all_cases.extend(e2e_mods_suite::a6_a10_a12::cases());
    all_cases.extend(e2e_mods_suite::a13_a14::cases());
    all_cases.extend(e2e_mods_suite::tier3_tier4::cases());

    let selected: Vec<E2eCase> = all_cases
        .into_iter()
        .filter(|c| {
            case_matches(
                c,
                tiers.as_ref(),
                areas.as_ref(),
                mods.as_ref(),
                ids.as_ref(),
            )
        })
        .collect();

    let mut ctx = E2eContext {
        resources,
        repo_root: repo_root(),
        modded_cache: None,
    };

    let mut passed = 0usize;
    let mut failed = 0usize;
    let mut skipped = 0usize;
    let mut results = Vec::new();
    let mut failures = Vec::new();

    for case in &selected {
        if self_test && !case.baseline_passing {
            skipped += 1;
            let row = json!({
                "id": case.id,
                "area": case.area,
                "tier": case.tier,
                "layer": "game",
                "mods": case.mods,
                "baseline_passing": case.baseline_passing,
                "status": "skip",
                "duration_ms": 0,
                "detail": "deferred parity gap under HORIZON_E2E_SELF_TEST=1",
            });
            println!("E2E_CASE_JSON:{}", row);
            results.push(row);
            continue;
        }

        let started = Instant::now();
        let outcome = catch_unwind(AssertUnwindSafe(|| (case.run)(&mut ctx)));
        let duration_ms = started.elapsed().as_millis() as u64;

        let (status, detail) = match outcome {
            Ok(Ok(())) => {
                passed += 1;
                ("pass", "ok".to_owned())
            }
            Ok(Err(msg)) => {
                failed += 1;
                failures.push(format!("{} ({}): {}", case.id, case.area, msg));
                ("fail", msg)
            }
            Err(payload) => {
                let msg = format!("panic: {}", panic_message(payload));
                failed += 1;
                failures.push(format!("{} ({}): {}", case.id, case.area, msg));
                ("fail", msg)
            }
        };

        let row = json!({
            "id": case.id,
            "area": case.area,
            "tier": case.tier,
            "layer": "game",
            "mods": case.mods,
            "baseline_passing": case.baseline_passing,
            "status": status,
            "duration_ms": duration_ms,
            "detail": detail,
        });
        println!("E2E_CASE_JSON:{}", row);
        results.push(row);
    }

    let summary = json!({
        "status": if failed == 0 { "ok" } else { "failed" },
        "self_test": self_test,
        "summary": {
            "total": selected.len(),
            "passed": passed,
            "failed": failed,
            "skipped": skipped,
        },
        "cases": results,
    });
    if let Some(out) = json_out.as_deref() {
        write_json_report(out, &summary).expect("write E2E summary JSON report");
    }

    assert!(
        failures.is_empty(),
        "E2E suite failed ({failed} of {} executed):\n{}",
        passed + failed,
        failures.join("\n")
    );
}
