//! Extension hooks for mod-defined `StructureProcessor`s (`Processor::Custom`),
//! supporting both per-block `process_block` and piece-wide `finalize_processing`
//! passes (e.g. `ec_ad:bone_processor`, `coral_processor`, `crater_processor`,
//! `liquid_submerged_logger`) without modifying core `horizon-world` enums per mod.

use super::{BlockInfo, StructureResources, processor::ProcessorRandom};
use crate::{
    fluid::{FluidKind, FluidState},
    heightmap::HeightmapType,
    registry::BlockStateId,
    worldgen::{
        DecodeError,
        block_feature::FeatureBlockBindings,
        placement::{PlacementContext, PlacementQueryError},
    },
};
use horizon_core::bounding_box::BoundingBox;
use std::collections::BTreeMap;
use std::sync::{Arc, OnceLock, RwLock};

/// Object-safe subset of [`PlacementContext`] exposed to [`CustomStructureProcessor`].
pub trait ProcessorWorld {
    fn block_state(&mut self, pos: [i32; 3]) -> Result<BlockStateId, PlacementQueryError>;
    fn fluid_state(&mut self, pos: [i32; 3]) -> Result<FluidState, PlacementQueryError>;
    fn water_at(&mut self, pos: [i32; 3]) -> Result<bool, PlacementQueryError>;
    fn height(&mut self, kind: HeightmapType, x: i32, z: i32) -> Result<i32, PlacementQueryError>;
    fn min_y(&mut self) -> Result<i32, PlacementQueryError>;
    fn max_y(&mut self) -> Result<i32, PlacementQueryError>;
    fn sea_level(&mut self) -> Result<i32, PlacementQueryError>;
    fn world_seed(&mut self) -> Result<i64, PlacementQueryError>;
    fn can_occlude(&mut self, state: BlockStateId) -> Result<bool, PlacementQueryError>;
    fn block_matches_tag(&mut self, pos: [i32; 3], tag: &str) -> Result<bool, PlacementQueryError>;
    fn set_chunk_block(
        &mut self,
        pos: [i32; 3],
        state: BlockStateId,
    ) -> Result<(), PlacementQueryError>;
    fn set_section_block(
        &mut self,
        pos: [i32; 3],
        state: BlockStateId,
    ) -> Result<(), PlacementQueryError>;
    fn schedule_block_tick(
        &mut self,
        pos: [i32; 3],
        block: BlockStateId,
        delay: i32,
    ) -> Result<(), PlacementQueryError>;
    fn schedule_fluid_tick(
        &mut self,
        pos: [i32; 3],
        fluid: FluidKind,
        delay: i32,
    ) -> Result<(), PlacementQueryError>;
    fn mark_postprocessing(&mut self, pos: [i32; 3]) -> Result<(), PlacementQueryError>;
}

impl<W: PlacementContext> ProcessorWorld for W {
    fn block_state(&mut self, pos: [i32; 3]) -> Result<BlockStateId, PlacementQueryError> {
        PlacementContext::block_state(self, pos)
    }

    fn fluid_state(&mut self, pos: [i32; 3]) -> Result<FluidState, PlacementQueryError> {
        PlacementContext::fluid_state(self, pos)
    }

    fn water_at(&mut self, pos: [i32; 3]) -> Result<bool, PlacementQueryError> {
        PlacementContext::water_at(self, pos)
    }

    fn height(&mut self, kind: HeightmapType, x: i32, z: i32) -> Result<i32, PlacementQueryError> {
        PlacementContext::height(self, kind, x, z)
    }

    fn min_y(&mut self) -> Result<i32, PlacementQueryError> {
        PlacementContext::min_y(self)
    }

    fn max_y(&mut self) -> Result<i32, PlacementQueryError> {
        PlacementContext::max_y(self)
    }

    fn sea_level(&mut self) -> Result<i32, PlacementQueryError> {
        PlacementContext::sea_level(self)
    }

    fn world_seed(&mut self) -> Result<i64, PlacementQueryError> {
        PlacementContext::world_seed(self)
    }

    fn can_occlude(&mut self, state: BlockStateId) -> Result<bool, PlacementQueryError> {
        PlacementContext::can_occlude(self, state)
    }

    fn block_matches_tag(&mut self, pos: [i32; 3], tag: &str) -> Result<bool, PlacementQueryError> {
        PlacementContext::block_matches_tag(self, pos, tag)
    }

    fn set_chunk_block(
        &mut self,
        pos: [i32; 3],
        state: BlockStateId,
    ) -> Result<(), PlacementQueryError> {
        PlacementContext::set_chunk_block(self, pos, state)
    }

    fn set_section_block(
        &mut self,
        pos: [i32; 3],
        state: BlockStateId,
    ) -> Result<(), PlacementQueryError> {
        PlacementContext::set_section_block(self, pos, state)
    }

    fn schedule_block_tick(
        &mut self,
        pos: [i32; 3],
        block: BlockStateId,
        delay: i32,
    ) -> Result<(), PlacementQueryError> {
        PlacementContext::schedule_block_tick(self, pos, block, delay)
    }

    fn schedule_fluid_tick(
        &mut self,
        pos: [i32; 3],
        fluid: FluidKind,
        delay: i32,
    ) -> Result<(), PlacementQueryError> {
        PlacementContext::schedule_fluid_tick(self, pos, fluid, delay)
    }

    fn mark_postprocessing(&mut self, pos: [i32; 3]) -> Result<(), PlacementQueryError> {
        PlacementContext::mark_postprocessing(self, pos)
    }
}

/// Execution context passed to [`CustomStructureProcessor`] callbacks.
pub struct ProcessorContext<'a> {
    pub world: &'a mut dyn ProcessorWorld,
    pub resources: &'a StructureResources,
    pub random: &'a mut dyn ProcessorRandom,
    pub bounding_box: Option<BoundingBox>,
}

/// A custom structure processor plugged into `Processor::Custom`.
pub trait CustomStructureProcessor: std::fmt::Debug + Send + Sync {
    /// Registry ID of this processor (e.g. `"ec_ad:bone_processor"`).
    fn type_id(&self) -> &str;

    /// Return `true` when [`Self::finalize_processing`] needs all blocks across
    /// the entire piece before chunk-box clipping (like vanilla's `CappedProcessor`).
    fn evaluates_entire_piece(&self) -> bool {
        false
    }

    /// `StructureProcessor.processBlock`: transform or drop (`Ok(None)`) a block.
    fn process_block(
        &self,
        _ctx: &mut ProcessorContext<'_>,
        _position: [i32; 3],
        _reference: [i32; 3],
        _relative: [i32; 3],
        _original: &BlockInfo,
        current: BlockInfo,
    ) -> Result<Option<BlockInfo>, PlacementQueryError> {
        Ok(Some(current))
    }

    /// `StructureProcessor.finalizeProcessing`: piece-wide pass after all blocks
    /// have passed `process_block`.
    fn finalize_processing(
        &self,
        _ctx: &mut ProcessorContext<'_>,
        _position: [i32; 3],
        _reference: [i32; 3],
        _originals: &[BlockInfo],
        _processed: &mut Vec<BlockInfo>,
    ) -> Result<(), PlacementQueryError> {
        Ok(())
    }
}

/// JSON decoder factory for a custom `"processor_type"`.
pub trait CustomProcessorFactory: Send + Sync {
    fn decode(
        &self,
        value: &serde_json::Value,
        resources: &StructureResources,
        bindings: &FeatureBlockBindings<'_>,
    ) -> Result<Arc<dyn CustomStructureProcessor>, DecodeError>;
}

type ProcessorMap = BTreeMap<String, Arc<dyn CustomProcessorFactory>>;

static CUSTOM_PROCESSORS: OnceLock<RwLock<ProcessorMap>> = OnceLock::new();

#[cfg(test)]
thread_local! {
    static TEST_PROCESSORS: std::cell::RefCell<Option<ProcessorMap>> =
        const { std::cell::RefCell::new(None) };
}

fn store() -> &'static RwLock<ProcessorMap> {
    CUSTOM_PROCESSORS.get_or_init(|| RwLock::new(BTreeMap::new()))
}

/// Register (or replace) a JSON factory for a custom `"processor_type"`.
pub fn register_custom_processor(id: impl Into<String>, factory: Arc<dyn CustomProcessorFactory>) {
    let id = id.into();
    #[cfg(test)]
    if TEST_PROCESSORS.with(|cell| {
        if let Some(map) = cell.borrow_mut().as_mut() {
            map.insert(id.clone(), factory.clone());
            true
        } else {
            false
        }
    }) {
        return;
    }
    if let Ok(mut guard) = store().write() {
        guard.insert(id, factory);
    }
}

/// Look up the factory registered for `id`.
pub fn custom_processor_factory(id: &str) -> Option<Arc<dyn CustomProcessorFactory>> {
    #[cfg(test)]
    if let Some(found) =
        TEST_PROCESSORS.with(|cell| cell.borrow().as_ref().and_then(|map| map.get(id).cloned()))
    {
        return Some(found);
    }
    store().read().ok()?.get(id).cloned()
}

/// Run `with` under a thread-local processor registry for test isolation.
#[cfg(test)]
pub fn with_test_processors<T>(processors: &ProcessorMap, with: impl FnOnce() -> T) -> T {
    struct Guard(Option<ProcessorMap>);
    impl Drop for Guard {
        fn drop(&mut self) {
            TEST_PROCESSORS.with(|cell| {
                *cell.borrow_mut() = self.0.take();
            });
        }
    }
    let prev = TEST_PROCESSORS.with(|cell| cell.borrow_mut().replace(processors.clone()));
    let _guard = Guard(prev);
    with()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        registry::BlockRegistry,
        worldgen::{
            anchor::WorldGenerationContext,
            feature::FeatureWorld,
            structure::{
                Mirror, Rotation, StateTransforms, StructureTemplate,
                processor::{PlaceSettings, Processor, ProcessorList, place_in_world},
                save_nbt,
            },
        },
    };
    use horizon_core::nbt::Tag;
    use horizon_core::random::{LegacyRandom, PositionalRandom, RandomSource};
    use std::collections::{BTreeSet, HashMap};

    fn make_template(
        registry: &BlockRegistry,
        transforms: &StateTransforms,
        size: [i32; 3],
        blocks: Vec<BlockInfo>,
    ) -> StructureTemplate {
        let tag = save_nbt(registry, transforms, size, blocks, &[], crate::DATA_VERSION);
        StructureTemplate::from_nbt(&tag, registry, transforms)
    }

    fn test_registry() -> &'static BlockRegistry {
        let (mut tag, _) = horizon_core::nbt::parse_snbt(
            r#"{DataVersion:0,states:[
            {id:"minecraft:air"},
            {id:"minecraft:cave_air"},
            {id:"minecraft:void_air"},
            {id:"minecraft:barrier"},
            {id:"minecraft:stone"},
            {id:"minecraft:bone_block"},
            {id:"minecraft:amber_block"},
            {id:"minecraft:gold_block"}],
            defaults:{"minecraft:air":0,"minecraft:cave_air":1,"minecraft:void_air":2,"minecraft:barrier":3,"minecraft:stone":4,"minecraft:bone_block":5,"minecraft:amber_block":6,"minecraft:gold_block":7}}"#,
        )
        .unwrap();
        *tag.get_mut("DataVersion").unwrap() = Tag::Int(crate::DATA_VERSION);
        Box::leak(Box::new(BlockRegistry::from_nbt(&tag).unwrap()))
    }

    struct MockWorld {
        seed: i64,
        blocks: HashMap<[i32; 3], BlockStateId>,
    }

    impl PlacementContext for MockWorld {
        fn generation(&self) -> WorldGenerationContext {
            WorldGenerationContext::new(-64, 384, 63)
        }

        fn min_y(&mut self) -> Result<i32, PlacementQueryError> {
            Ok(-64)
        }

        fn max_y(&mut self) -> Result<i32, PlacementQueryError> {
            Ok(319)
        }

        fn world_seed(&mut self) -> Result<i64, PlacementQueryError> {
            Ok(self.seed)
        }

        fn height(&mut self, _: HeightmapType, _: i32, _: i32) -> Result<i32, PlacementQueryError> {
            Ok(64)
        }

        fn block_state(&mut self, pos: [i32; 3]) -> Result<BlockStateId, PlacementQueryError> {
            Ok(self.blocks.get(&pos).copied().unwrap_or(BlockStateId(0)))
        }

        fn fluid_state(&mut self, _: [i32; 3]) -> Result<FluidState, PlacementQueryError> {
            Ok(FluidState::EMPTY)
        }
    }

    impl FeatureWorld for MockWorld {
        type Error = std::convert::Infallible;

        fn block(&mut self, position: [i32; 3]) -> Result<BlockStateId, Self::Error> {
            Ok(self
                .blocks
                .get(&position)
                .copied()
                .unwrap_or(BlockStateId(0)))
        }

        fn set_block(
            &mut self,
            position: [i32; 3],
            state: BlockStateId,
            _flags: i32,
        ) -> Result<bool, Self::Error> {
            self.blocks.insert(position, state);
            Ok(true)
        }
    }

    #[derive(Debug)]
    struct SwapStoneToGold(BlockStateId, BlockStateId);

    impl CustomStructureProcessor for SwapStoneToGold {
        fn type_id(&self) -> &str {
            "test:swap_stone"
        }

        fn process_block(
            &self,
            _ctx: &mut ProcessorContext<'_>,
            _position: [i32; 3],
            _reference: [i32; 3],
            _relative: [i32; 3],
            _original: &BlockInfo,
            mut current: BlockInfo,
        ) -> Result<Option<BlockInfo>, PlacementQueryError> {
            if current.state == self.0 {
                current.state = self.1;
            }
            Ok(Some(current))
        }
    }

    struct SwapFactory;
    impl CustomProcessorFactory for SwapFactory {
        fn decode(
            &self,
            _value: &serde_json::Value,
            resources: &StructureResources,
            _bindings: &FeatureBlockBindings<'_>,
        ) -> Result<Arc<dyn CustomStructureProcessor>, DecodeError> {
            let stone = resources.registry.default_state("minecraft:stone").unwrap();
            let gold = resources
                .registry
                .default_state("minecraft:gold_block")
                .unwrap();
            Ok(Arc::new(SwapStoneToGold(stone, gold)))
        }
    }

    /// Piece-wide processor modeled on `ec_ad:bone_processor`: turns exactly one
    /// `bone_block` across the entire piece into `amber_block`.
    #[derive(Debug)]
    struct BoneLikeProcessor {
        bone: BlockStateId,
        amber: BlockStateId,
    }

    impl CustomStructureProcessor for BoneLikeProcessor {
        fn type_id(&self) -> &str {
            "test:bone_like"
        }

        fn evaluates_entire_piece(&self) -> bool {
            true
        }

        fn finalize_processing(
            &self,
            ctx: &mut ProcessorContext<'_>,
            position: [i32; 3],
            _reference: [i32; 3],
            _originals: &[BlockInfo],
            processed: &mut Vec<BlockInfo>,
        ) -> Result<(), PlacementQueryError> {
            let bone_indices: Vec<usize> = processed
                .iter()
                .enumerate()
                .filter_map(|(i, info)| (info.state == self.bone).then_some(i))
                .collect();
            if bone_indices.is_empty() {
                return Ok(());
            }
            let seed = ctx.world.world_seed()?;
            let mut rng = LegacyRandom::new(seed).fork_positional().at(
                horizon_core::position::BlockPos::new(position[0], position[1], position[2]),
            );
            let pick = rng.next_int_bound(bone_indices.len() as i32).unwrap_or(0) as usize;
            processed[bone_indices[pick]].state = self.amber;
            Ok(())
        }
    }

    #[test]
    fn custom_processor_decodes_from_json_and_transforms_blocks() {
        let registry = test_registry();
        let resources = StructureResources::new(
            registry,
            StateTransforms::default(),
            std::path::Path::new("unused"),
            BTreeMap::new(),
            &BTreeMap::new(),
        );
        let bindings = FeatureBlockBindings::new(registry, BTreeSet::new()).unwrap();
        let mut map = ProcessorMap::new();
        map.insert("test:swap_stone".into(), Arc::new(SwapFactory));

        with_test_processors(&map, || {
            let list = ProcessorList::decode(
                r#"{"processors":[{"processor_type":"test:swap_stone"}]}"#,
                &resources,
                &bindings,
            )
            .unwrap();
            assert_eq!(list.0.len(), 1);
            assert!(matches!(list.0[0], Processor::Custom(_)));

            let stone = registry.default_state("minecraft:stone").unwrap();
            let gold = registry.default_state("minecraft:gold_block").unwrap();
            let template = make_template(
                registry,
                &resources.transforms,
                [2, 1, 1],
                vec![BlockInfo {
                    pos: [0, 0, 0],
                    state: stone,
                    nbt: None,
                }],
            );

            let mut world = MockWorld {
                seed: 42,
                blocks: HashMap::new(),
            };
            let mut settings = PlaceSettings::new(Rotation::None).with_processors(&list);
            settings.mirror = Mirror::None;
            settings.waterlogging = false;
            assert!(
                place_in_world(
                    &mut world,
                    &resources,
                    &template,
                    [10, 64, 20],
                    [10, 64, 20],
                    &mut settings,
                    None,
                    2,
                )
                .unwrap()
            );
            assert_eq!(world.blocks.get(&[10, 64, 20]), Some(&gold));
        });
    }

    #[test]
    fn finalize_processing_evaluates_entire_piece_across_chunk_boxes() {
        let registry = test_registry();
        let resources = StructureResources::new(
            registry,
            StateTransforms::default(),
            std::path::Path::new("unused"),
            BTreeMap::new(),
            &BTreeMap::new(),
        );
        let bone = registry.default_state("minecraft:bone_block").unwrap();
        let amber = registry.default_state("minecraft:amber_block").unwrap();

        let template = make_template(
            registry,
            &resources.transforms,
            [4, 1, 1],
            vec![
                BlockInfo {
                    pos: [0, 0, 0],
                    state: bone,
                    nbt: None,
                },
                BlockInfo {
                    pos: [1, 0, 0],
                    state: bone,
                    nbt: None,
                },
                BlockInfo {
                    pos: [2, 0, 0],
                    state: bone,
                    nbt: None,
                },
                BlockInfo {
                    pos: [3, 0, 0],
                    state: bone,
                    nbt: None,
                },
            ],
        );

        let list = ProcessorList(vec![Processor::Custom(Arc::new(BoneLikeProcessor {
            bone,
            amber,
        }))]);

        let mut world = MockWorld {
            seed: 98765,
            blocks: HashMap::new(),
        };
        // Place across two adjacent chunk bounding boxes; `evaluates_entire_piece`
        // guarantees the same deterministic 1-of-4 bone is converted to amber.
        for chunk_x_range in [[0, 1], [2, 3]] {
            let mut settings = PlaceSettings::new(Rotation::None).with_processors(&list);
            settings.waterlogging = false;
            settings.bounding_box = Some(BoundingBox::new(
                [chunk_x_range[0], 64, 0],
                [chunk_x_range[1], 64, 0],
            ));
            place_in_world(
                &mut world,
                &resources,
                &template,
                [0, 64, 0],
                [0, 64, 0],
                &mut settings,
                None,
                2,
            )
            .unwrap();
        }
        let amber_count = (0..4)
            .filter(|&x| world.blocks.get(&[x, 64, 0]) == Some(&amber))
            .count();
        let bone_count = (0..4)
            .filter(|&x| world.blocks.get(&[x, 64, 0]) == Some(&bone))
            .count();
        assert_eq!(amber_count, 1);
        assert_eq!(bone_count, 3);
    }

    #[test]
    fn with_test_processors_isolates_registry() {
        let empty = ProcessorMap::new();
        assert!(with_test_processors(&empty, || {
            register_custom_processor("test:isolated_only", Arc::new(SwapFactory));
            custom_processor_factory("test:isolated_only").is_some()
        }));
        assert!(custom_processor_factory("test:isolated_only").is_none());
    }
}
