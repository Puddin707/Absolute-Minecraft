//! LevelChunk.postProcessGeneration: positions that worldgen marked for
//! postprocessing (aquifer fluids next to open air, features' shape-dependent
//! blocks) are updated once the chunk is live, which starts cave waterfalls
//! and lava falls, raises bubble columns over magma and soul sand and fixes
//! block shapes against their neighbours.
use super::Game;
use horizon_client::{Result, blocks::Fluid};
use horizon_core::position::BlockPos;
use std::sync::{Arc, OnceLock, RwLock};

/// Block.UPDATE_INVISIBLE | UPDATE_KNOWN_SHAPE | UPDATE_SKIP_BLOCK_ENTITY_SIDEEFFECTS.
const POSTPROCESS_FLAGS: i32 = 276;

pub(in crate::game) type ChunkPostprocessHook =
    Arc<dyn Fn(&mut Game<'_>, (i32, i32)) + Send + Sync>;

#[derive(Clone)]
struct HookEntry {
    id: String,
    hook: ChunkPostprocessHook,
}

static CHUNK_POSTPROCESS_HOOKS: OnceLock<RwLock<Vec<HookEntry>>> = OnceLock::new();

#[cfg(test)]
thread_local! {
    static TEST_HOOKS: std::cell::RefCell<Option<Vec<HookEntry>>> =
        const { std::cell::RefCell::new(None) };
}

fn default_hooks() -> Vec<HookEntry> {
    vec![
        HookEntry {
            id: "ec_ad:amber_ore".to_owned(),
            hook: Arc::new(|game, key| game.generate_amber_ore_in_chunk(key)),
        },
        HookEntry {
            id: "waystones:wild_waystone".to_owned(),
            hook: Arc::new(|game, key| game.generate_waystone_in_chunk(key)),
        },
        HookEntry {
            id: "artifacts:campsite".to_owned(),
            hook: Arc::new(|game, key| game.generate_campsite_in_chunk(key)),
        },
        HookEntry {
            id: "alexscaves:cave_biomes".to_owned(),
            hook: Arc::new(|game, key| game.generate_alexscaves_biome_in_chunk(key)),
        },
        HookEntry {
            id: "alexsmobs:leafcutter_anthill".to_owned(),
            hook: Arc::new(|game, key| game.generate_leafcutter_anthill_in_chunk(key)),
        },
        HookEntry {
            id: "dawnera:prehistoric_nests".to_owned(),
            hook: Arc::new(|game, key| game.generate_dawnera_nest_in_chunk(key)),
        },
        HookEntry {
            id: "iceandfire:worldgen".to_owned(),
            hook: Arc::new(|game, key| game.generate_iceandfire_in_chunk(key)),
        },
    ]
}

fn hooks_store() -> &'static RwLock<Vec<HookEntry>> {
    CHUNK_POSTPROCESS_HOOKS.get_or_init(|| RwLock::new(default_hooks()))
}

/// Register (or replace in-place by `id`) a chunk post-processing hook.
#[allow(dead_code)]
pub(in crate::game) fn register_chunk_postprocess_hook(
    id: impl Into<String>,
    hook: impl Fn(&mut Game<'_>, (i32, i32)) + Send + Sync + 'static,
) {
    let id = id.into();
    let hook: ChunkPostprocessHook = Arc::new(hook);
    #[cfg(test)]
    if TEST_HOOKS.with(|cell| {
        if let Some(entries) = cell.borrow_mut().as_mut() {
            if let Some(existing) = entries.iter_mut().find(|e| e.id == id) {
                existing.hook = hook.clone();
            } else {
                entries.push(HookEntry {
                    id: id.clone(),
                    hook: hook.clone(),
                });
            }
            true
        } else {
            false
        }
    }) {
        return;
    }
    if let Ok(mut entries) = hooks_store().write() {
        if let Some(existing) = entries.iter_mut().find(|e| e.id == id) {
            existing.hook = hook;
        } else {
            entries.push(HookEntry { id, hook });
        }
    }
}

/// Unregister a chunk post-processing hook by `id`, returning `true` if removed.
#[allow(dead_code)]
pub(in crate::game) fn unregister_chunk_postprocess_hook(id: &str) -> bool {
    #[cfg(test)]
    if let Some(removed) = TEST_HOOKS.with(|cell| {
        cell.borrow_mut().as_mut().map(|entries| {
            let before = entries.len();
            entries.retain(|e| e.id != id);
            entries.len() != before
        })
    }) {
        return removed;
    }
    if let Ok(mut entries) = hooks_store().write() {
        let before = entries.len();
        entries.retain(|e| e.id != id);
        return entries.len() != before;
    }
    false
}

/// Registered chunk post-processing hook IDs in execution order.
#[allow(dead_code)]
pub(in crate::game) fn chunk_postprocess_hook_ids() -> Vec<String> {
    #[cfg(test)]
    if let Some(ids) = TEST_HOOKS.with(|cell| {
        cell.borrow()
            .as_ref()
            .map(|entries| entries.iter().map(|e| e.id.clone()).collect())
    }) {
        return ids;
    }
    hooks_store()
        .read()
        .map(|entries| entries.iter().map(|e| e.id.clone()).collect())
        .unwrap_or_default()
}

fn snapshot_chunk_postprocess_hooks() -> Vec<ChunkPostprocessHook> {
    #[cfg(test)]
    if let Some(hooks) = TEST_HOOKS.with(|cell| {
        cell.borrow()
            .as_ref()
            .map(|entries| entries.iter().map(|e| e.hook.clone()).collect())
    }) {
        return hooks;
    }
    hooks_store()
        .read()
        .map(|entries| entries.iter().map(|e| e.hook.clone()).collect())
        .unwrap_or_default()
}

/// Run `with` under a thread-local copy of the default chunk postprocess hooks.
#[cfg(test)]
pub(in crate::game) fn with_test_chunk_postprocess_hooks<T>(with: impl FnOnce() -> T) -> T {
    struct Guard(Option<Vec<HookEntry>>);
    impl Drop for Guard {
        fn drop(&mut self) {
            TEST_HOOKS.with(|cell| {
                *cell.borrow_mut() = self.0.take();
            });
        }
    }
    let prev = TEST_HOOKS.with(|cell| cell.borrow_mut().replace(default_hooks()));
    let _guard = Guard(prev);
    with()
}

impl Game<'_> {
    pub(super) fn postprocess_chunks(&mut self) -> Result<()> {
        let mut ready: Vec<(i32, i32)> = self
            .world
            .chunks
            .iter()
            .filter(|(_, c)| c.lit && !c.postprocess.is_empty())
            .map(|(k, _)| *k)
            .filter(|&(x, z)| {
                (-1..=1)
                    .all(|dz| (-1..=1).all(|dx| self.world.chunks.contains_key(&(x + dx, z + dz))))
            })
            .collect();
        if ready.is_empty() {
            return Ok(());
        }
        ready.sort_unstable();
        // The ticks the marks schedule go to the chunks' containers, which a
        // chunk that arrived since the last tick doesn't have yet
        // (`LevelChunk.registerTickContainerInLevel` comes before
        // `postProcessGeneration`).
        self.sync_tick_chunks();
        let hooks = snapshot_chunk_postprocess_hooks();
        for key in ready {
            let Some(chunk) = self.world.chunks.get_mut(&key) else {
                continue;
            };
            let marks = std::mem::take(&mut Arc::make_mut(chunk).postprocess);
            self.with_level(|b, level, ticks| {
                for [x, y, z] in marks {
                    let pos = BlockPos::new(x, y, z);
                    let state = level.world.block(x, y, z);
                    let facts = level.facts.get(state);
                    let (fluid, liquid_block) = (
                        facts.fluid != Fluid::None,
                        matches!(&*facts.name, "minecraft:water" | "minecraft:lava"),
                    );
                    if fluid {
                        b.scheduled_fluid_tick(level, ticks, pos);
                    }
                    if liquid_block {
                        // LiquidBlock.tick: bubble columns over soul sand and magma.
                        b.scheduled_block_tick(level, ticks, pos);
                    } else {
                        let updated = b.update_from_neighbour_shapes(level, ticks, pos, state);
                        if updated != state {
                            b.set_block(level, ticks, pos, updated, POSTPROCESS_FLAGS);
                        }
                    }
                }
            });
            for hook in &hooks {
                hook(self, key);
            }
        }
        self.process_level_events()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_legacy_hooks_present_in_order() {
        assert_eq!(
            chunk_postprocess_hook_ids(),
            vec![
                "ec_ad:amber_ore".to_owned(),
                "waystones:wild_waystone".to_owned(),
                "artifacts:campsite".to_owned(),
                "alexscaves:cave_biomes".to_owned(),
                "alexsmobs:leafcutter_anthill".to_owned(),
                "dawnera:prehistoric_nests".to_owned(),
                "iceandfire:worldgen".to_owned(),
            ]
        );
    }

    #[test]
    fn register_replace_unregister_and_test_isolation() {
        with_test_chunk_postprocess_hooks(|| {
            register_chunk_postprocess_hook("waystones:wild_waystone", |_, _| {});
            register_chunk_postprocess_hook("test:custom_feature", |_, _| {});
            assert_eq!(
                chunk_postprocess_hook_ids(),
                vec![
                    "ec_ad:amber_ore".to_owned(),
                    "waystones:wild_waystone".to_owned(),
                    "artifacts:campsite".to_owned(),
                    "alexscaves:cave_biomes".to_owned(),
                    "alexsmobs:leafcutter_anthill".to_owned(),
                    "dawnera:prehistoric_nests".to_owned(),
                    "iceandfire:worldgen".to_owned(),
                    "test:custom_feature".to_owned(),
                ]
            );
            assert!(unregister_chunk_postprocess_hook("artifacts:campsite"));
            assert!(!unregister_chunk_postprocess_hook("artifacts:campsite"));
            assert_eq!(
                chunk_postprocess_hook_ids(),
                vec![
                    "ec_ad:amber_ore".to_owned(),
                    "waystones:wild_waystone".to_owned(),
                    "alexscaves:cave_biomes".to_owned(),
                    "alexsmobs:leafcutter_anthill".to_owned(),
                    "dawnera:prehistoric_nests".to_owned(),
                    "iceandfire:worldgen".to_owned(),
                    "test:custom_feature".to_owned(),
                ]
            );
        });
        assert_eq!(
            chunk_postprocess_hook_ids(),
            vec![
                "ec_ad:amber_ore".to_owned(),
                "waystones:wild_waystone".to_owned(),
                "artifacts:campsite".to_owned(),
                "alexscaves:cave_biomes".to_owned(),
                "alexsmobs:leafcutter_anthill".to_owned(),
                "dawnera:prehistoric_nests".to_owned(),
                "iceandfire:worldgen".to_owned(),
            ]
        );
    }
}
