//! Reusable `CustomTemplateStructure` engine helpers (`VerticalPlacement`,
//! `find_suitable_y`, and `CustomTemplatePiece`) matching Archie's Dinosaurs'
//! `GenericTemplateStructure` / `CustomStructurePiece` and similar mod template
//! structures without coupling `horizon-world` to mod-specific crates.

use super::{
    Mirror, Rotation, StructureResources, StructureTemplate,
    legacy::{LegacyPiece, PieceContext, Result, piece_tag},
    processor::{PlaceSettings, Processor, ProcessorList},
    start::StartContext,
};
use crate::heightmap::HeightmapType;
use horizon_core::{
    bounding_box::BoundingBox,
    density::{RigidPiece, StructureBounds, TerrainAdjustment},
    nbt::{Compound, JavaString, Tag},
    random::RandomSource,
};
use std::sync::Arc;

/// `CustomStructurePiece.VerticalPlacement` from `ec_ad`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum VerticalPlacement {
    OnLandSurface,
    OnOceanFloor,
    InTheSky,
    InNether,
    Buried,
    Sunken,
    PartlyBuried,
    InMountain,
    Underground,
}

impl VerticalPlacement {
    pub fn from_name(name: &str) -> Option<Self> {
        Some(match name {
            "on_land_surface" => Self::OnLandSurface,
            "on_ocean_floor" => Self::OnOceanFloor,
            "in_the_sky" => Self::InTheSky,
            "in_nether" => Self::InNether,
            "buried" => Self::Buried,
            "sunken" => Self::Sunken,
            "partly_buried" => Self::PartlyBuried,
            "in_mountain" => Self::InMountain,
            "underground" => Self::Underground,
            _ => return None,
        })
    }

    pub fn serialized_name(self) -> &'static str {
        match self {
            Self::OnLandSurface => "on_land_surface",
            Self::OnOceanFloor => "on_ocean_floor",
            Self::InTheSky => "in_the_sky",
            Self::InNether => "in_nether",
            Self::Buried => "buried",
            Self::Sunken => "sunken",
            Self::PartlyBuried => "partly_buried",
            Self::InMountain => "in_mountain",
            Self::Underground => "underground",
        }
    }

    pub fn heightmap(self) -> HeightmapType {
        match self {
            Self::OnOceanFloor | Self::Sunken | Self::PartlyBuried => HeightmapType::OceanFloorWg,
            Self::OnLandSurface
            | Self::InTheSky
            | Self::InNether
            | Self::Buried
            | Self::InMountain
            | Self::Underground => HeightmapType::WorldSurfaceWg,
        }
    }

    /// `GenericTemplateStructure.findSuitableY`: computes a candidate Y using the
    /// placement mode and scans downward until at least 3 of the 4 bounding-box
    /// corners' noise-column blocks pass `heightmap.isOpaque()` (`base_column`).
    pub fn find_suitable_y(
        self,
        context: &mut dyn StartContext,
        air_pocket: bool,
        depth: Option<i32>,
        bb: BoundingBox,
        random: &mut impl RandomSource,
    ) -> i32 {
        let min_y = context.min_y();
        let min_y_limit = min_y + 15;
        let gen_max_y = context.generation().min_y + context.generation().height;
        let sea_level = context.sea_level();
        let hm = self.heightmap();
        let center = bb.center();
        let height = context.base_height(center[0], center[2], hm);
        let bb_height = bb.span()[1];

        let start_y = match self {
            Self::Sunken => (sea_level - bb_height - 1).min(height + depth.unwrap_or(0)),
            Self::Buried => (sea_level + 1).max(height) + depth.unwrap_or(0),
            Self::InTheSky => {
                let span = gen_max_y - height;
                let lo = span / 5;
                let hi = span / 4;
                return height + random_between_inclusive(random, lo, hi);
            }
            Self::InNether => {
                if air_pocket {
                    random_between_inclusive(random, 32, 100)
                } else if random.next_float() < 0.5 {
                    random_between_inclusive(random, 27, 29)
                } else {
                    random_between_inclusive(random, 29, 100)
                }
            }
            Self::InMountain => get_random_within_interval(random, 70, height - bb_height),
            Self::Underground => {
                get_random_within_interval(random, min_y_limit, height - bb_height)
            }
            Self::PartlyBuried => {
                height
                    - random_between_inclusive(random, bb_height, (bb_height as f32 * 1.5) as i32)
            }
            Self::OnLandSurface | Self::OnOceanFloor => height + depth.unwrap_or(0),
        };

        let cols = [
            context.base_column(bb.min[0], bb.min[2], hm),
            context.base_column(bb.max[0], bb.min[2], hm),
            context.base_column(bb.min[0], bb.max[2], hm),
            context.base_column(bb.max[0], bb.max[2], hm),
        ];

        let mut y = start_y;
        while y > min_y_limit {
            let mut solid_corners = 0;
            if let Ok(idx) = usize::try_from(y - min_y) {
                for col in &cols {
                    if col.get(idx).copied().unwrap_or(false) {
                        solid_corners += 1;
                        if solid_corners == 3 {
                            return y;
                        }
                    }
                }
            }
            y -= 1;
        }
        y
    }
}

fn random_between_inclusive(random: &mut impl RandomSource, lo: i32, hi: i32) -> i32 {
    if lo >= hi {
        lo
    } else {
        lo + random.next_int_bound(hi - lo + 1).unwrap_or(0)
    }
}

fn get_random_within_interval(random: &mut impl RandomSource, lo: i32, hi: i32) -> i32 {
    if lo < hi {
        random_between_inclusive(random, lo, hi)
    } else {
        hi
    }
}

/// A reusable template-backed [`LegacyPiece`] that preserves its original
/// placement/box on `post_process` and supports custom processors, beardifier,
/// and arbitrary extra NBT fields for `ModStructureType::load_piece`.
#[derive(Debug)]
pub struct CustomTemplatePiece {
    pub type_name: &'static str,
    pub gen_depth: i32,
    pub template_name: String,
    pub template: Arc<StructureTemplate>,
    pub position: [i32; 3],
    pub rotation: Rotation,
    pub mirror: Mirror,
    pub pivot: [i32; 3],
    pub processors: Arc<ProcessorList>,
    pub waterlogging: bool,
    pub ignore: Vec<String>,
    pub bounding_box: BoundingBox,
    pub beardifier: Option<RigidPiece>,
    pub extra_save: Compound,
}

impl CustomTemplatePiece {
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        type_name: &'static str,
        template_name: impl Into<String>,
        template: Arc<StructureTemplate>,
        position: [i32; 3],
        rotation: Rotation,
        mirror: Mirror,
        pivot: [i32; 3],
        processors: Arc<ProcessorList>,
        waterlogging: bool,
        ignore: Vec<String>,
    ) -> Self {
        let bounding_box = template.bounding_box(position, rotation, pivot, mirror);
        Self {
            type_name,
            gen_depth: 0,
            template_name: template_name.into(),
            template,
            position,
            rotation,
            mirror,
            pivot,
            processors,
            waterlogging,
            ignore,
            bounding_box,
            beardifier: None,
            extra_save: Compound::new(),
        }
    }

    pub fn with_beardifier(
        mut self,
        adjustment: TerrainAdjustment,
        ground_level_delta: i32,
    ) -> Self {
        if let Some(bounds) = StructureBounds::new(self.bounding_box.min, self.bounding_box.max) {
            self.beardifier = Some(RigidPiece {
                bounds,
                adjustment,
                ground_level_delta,
            });
        }
        self
    }

    pub fn with_extra_save(mut self, extra: Compound) -> Self {
        self.extra_save = extra;
        self
    }

    /// Reconstruct a [`CustomTemplatePiece`] from saved piece NBT and a caller-supplied
    /// processor list (since custom processors may depend on mod configuration).
    pub fn load(
        type_name: &'static str,
        resources: &StructureResources,
        tag: &Compound,
        processors: Arc<ProcessorList>,
    ) -> Option<Self> {
        let text = |key: &str| -> Option<String> {
            match tag.get(&JavaString::from(key))? {
                Tag::String(s) => Some(s.to_string_lossy()),
                _ => None,
            }
        };
        let int = |key: &str| -> Option<i32> {
            match tag.get(&JavaString::from(key))? {
                Tag::Int(v) => Some(*v),
                _ => None,
            }
        };
        let template_name = text("Template")?;
        let template = resources.template(&template_name)?;
        let position = [int("TPX")?, int("TPY")?, int("TPZ")?];
        let rot_name = text("Rot").or_else(|| text("Rotation"))?;
        let rotation = Rotation::ALL
            .into_iter()
            .find(|r| r.saved_name() == rot_name)?;
        let mirror_name = text("Mirror").unwrap_or_else(|| "NONE".to_owned());
        let mirror = [Mirror::None, Mirror::LeftRight, Mirror::FrontBack]
            .into_iter()
            .find(|m| m.saved_name() == mirror_name)
            .unwrap_or(Mirror::None);
        let pivot = match tag.get(&JavaString::from("Pivot")) {
            Some(Tag::IntArray(a)) if a.len() >= 3 => [a[0], a[1], a[2]],
            _ => [0, 0, 0],
        };
        let waterlogging = match tag.get(&JavaString::from("Waterlogging")) {
            Some(Tag::Byte(b)) => *b != 0,
            _ => true,
        };
        let ignore = match tag.get(&JavaString::from("Ignore")) {
            Some(Tag::List(items)) => items
                .iter()
                .filter_map(|t| match t {
                    Tag::String(s) => Some(s.to_string_lossy()),
                    _ => None,
                })
                .collect(),
            _ => vec!["minecraft:structure_block".to_owned()],
        };
        let mut piece = Self::new(
            type_name,
            template_name,
            template,
            position,
            rotation,
            mirror,
            pivot,
            processors,
            waterlogging,
            ignore,
        );
        if let Some(gd) = int("GD") {
            piece.gen_depth = gd;
        }
        if let Some(Tag::Compound(b)) = tag.get(&JavaString::from("Beardifier"))
            && let Some(Tag::IntArray(arr)) = b.get(&JavaString::from("Bounds"))
            && arr.len() >= 6
            && let Some(bounds) =
                StructureBounds::new([arr[0], arr[1], arr[2]], [arr[3], arr[4], arr[5]])
        {
            let adj_name = match b.get(&JavaString::from("Adjustment")) {
                Some(Tag::String(s)) => s.to_string_lossy(),
                _ => String::new(),
            };
            let adjustment = match adj_name.as_str() {
                "bury" => TerrainAdjustment::Bury,
                "beard_thin" => TerrainAdjustment::BeardThin,
                "beard_box" => TerrainAdjustment::BeardBox,
                "encapsulate" => TerrainAdjustment::Encapsulate,
                _ => TerrainAdjustment::None,
            };
            let ground_level_delta = match b.get(&JavaString::from("Delta")) {
                Some(Tag::Int(d)) => *d,
                _ => 0,
            };
            piece.beardifier = Some(RigidPiece {
                bounds,
                adjustment,
                ground_level_delta,
            });
        }
        let reserved = [
            "id",
            "BB",
            "O",
            "GD",
            "Template",
            "TPX",
            "TPY",
            "TPZ",
            "Rot",
            "Rotation",
            "Mirror",
            "Pivot",
            "Waterlogging",
            "Ignore",
            "Beardifier",
        ];
        for (k, v) in tag {
            if !reserved.contains(&k.to_string_lossy().as_str()) {
                piece.extra_save.insert(k.clone(), v.clone());
            }
        }
        Some(piece)
    }
}

fn terrain_adjustment_name(adjustment: TerrainAdjustment) -> &'static str {
    match adjustment {
        TerrainAdjustment::None => "none",
        TerrainAdjustment::Bury => "bury",
        TerrainAdjustment::BeardThin => "beard_thin",
        TerrainAdjustment::BeardBox => "beard_box",
        TerrainAdjustment::Encapsulate => "encapsulate",
    }
}

impl LegacyPiece for CustomTemplatePiece {
    fn bounding_box(&self) -> BoundingBox {
        self.bounding_box
    }

    fn placed_bounding_box(&self) -> BoundingBox {
        self.bounding_box
    }

    fn beardifier(&self) -> Option<RigidPiece> {
        self.beardifier
    }

    fn type_name(&self) -> &'static str {
        self.type_name
    }

    fn save(&self) -> Option<Compound> {
        let mut tag = piece_tag(self.type_name, self.bounding_box, None, self.gen_depth);
        tag.insert(
            "Template".into(),
            Tag::String(self.template_name.as_str().into()),
        );
        tag.insert("TPX".into(), Tag::Int(self.position[0]));
        tag.insert("TPY".into(), Tag::Int(self.position[1]));
        tag.insert("TPZ".into(), Tag::Int(self.position[2]));
        tag.insert("Rot".into(), Tag::String(self.rotation.saved_name().into()));
        tag.insert(
            "Mirror".into(),
            Tag::String(self.mirror.saved_name().into()),
        );
        tag.insert("Pivot".into(), Tag::IntArray(self.pivot.to_vec()));
        tag.insert(
            "Waterlogging".into(),
            Tag::Byte(i8::from(self.waterlogging)),
        );
        tag.insert(
            "Ignore".into(),
            Tag::List(
                self.ignore
                    .iter()
                    .map(|s| Tag::String(s.as_str().into()))
                    .collect(),
            ),
        );
        if let Some(rigid) = self.beardifier {
            let mut b = Compound::new();
            b.insert(
                "Bounds".into(),
                Tag::IntArray(vec![
                    rigid.bounds.minimum()[0],
                    rigid.bounds.minimum()[1],
                    rigid.bounds.minimum()[2],
                    rigid.bounds.maximum()[0],
                    rigid.bounds.maximum()[1],
                    rigid.bounds.maximum()[2],
                ]),
            );
            b.insert(
                "Adjustment".into(),
                Tag::String(terrain_adjustment_name(rigid.adjustment).into()),
            );
            b.insert("Delta".into(), Tag::Int(rigid.ground_level_delta));
            tag.insert("Beardifier".into(), Tag::Compound(b));
        }
        for (k, v) in &self.extra_save {
            tag.insert(k.clone(), v.clone());
        }
        Some(tag)
    }

    fn post_process(&self, c: &mut PieceContext<'_>) -> Result<()> {
        let ignore = Processor::BlockIgnore(self.ignore.iter().cloned().collect());
        let mut settings = PlaceSettings::new(self.rotation);
        settings.mirror = self.mirror;
        settings.pivot = self.pivot;
        settings.waterlogging = self.waterlogging;
        settings.bounding_box = Some(c.chunk_box);
        if !self.ignore.is_empty() {
            settings.processors.push(&ignore);
        }
        settings.processors.extend(self.processors.0.iter());
        let resources = c.resources;
        let reference = c.reference;
        // Original placement/box stays preserved on `&self` across chunks.
        c.world.place_template(
            resources,
            &self.template,
            self.position,
            reference,
            &mut settings,
            &mut *c.random,
            2,
        )?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        registry::BlockRegistry,
        worldgen::{
            anchor::WorldGenerationContext,
            biome::BiomeId,
            structure::{
                StateTransforms,
                jigsaw::JigsawContext,
                start::{NoiseColumnTarget, StartContext},
            },
        },
    };
    use horizon_core::random::LegacyRandom;
    use std::collections::{BTreeMap, BTreeSet};

    struct MockStartContext {
        min_y: i32,
        generator_min_y: Option<i32>,
        height: i32,
        sea_level: i32,
        corner_columns: BTreeMap<(i32, i32), Vec<bool>>,
    }

    impl JigsawContext for MockStartContext {
        fn min_y(&self) -> i32 {
            self.min_y
        }
        fn max_y(&self) -> i32 {
            self.min_y + self.height - 1
        }
        fn column_has_valid_biome(&mut self, _x: i32, _z: i32, _min_y: i32, _max_y: i32) -> bool {
            true
        }
        fn base_height(&mut self, x: i32, z: i32, _kind: HeightmapType) -> i32 {
            let Some(col) = self.corner_columns.get(&(x, z)) else {
                return self.sea_level;
            };
            for (idx, &solid) in col.iter().enumerate().rev() {
                if solid {
                    return self.min_y + idx as i32 + 1;
                }
            }
            self.min_y
        }
    }

    impl StartContext for MockStartContext {
        fn seed(&self) -> i64 {
            1
        }
        fn sea_level(&self) -> i32 {
            self.sea_level
        }
        fn generator_min_y(&self) -> i32 {
            self.generator_min_y.unwrap_or(self.min_y)
        }
        fn base_column(&mut self, x: i32, z: i32, _kind: HeightmapType) -> Vec<bool> {
            self.corner_columns
                .get(&(x, z))
                .cloned()
                .unwrap_or_else(|| vec![false; self.height as usize])
        }
        fn base_columns_by(
            &mut self,
            x: i32,
            z: i32,
            count: usize,
            kind: &dyn Fn(usize) -> HeightmapType,
        ) -> Vec<Vec<bool>> {
            (0..count)
                .map(|i| self.base_column(x, z, kind(i)))
                .collect()
        }
        fn noise_column_into(&mut self, _x: i32, _z: i32, _column: &mut dyn NoiseColumnTarget) {}
        fn cold_enough_to_snow(&mut self, _biome: BiomeId, _pos: [i32; 3]) -> bool {
            false
        }
        fn generation(&self) -> WorldGenerationContext {
            WorldGenerationContext::new(self.min_y, self.height, self.sea_level)
        }
        fn noise_biome(&mut self, _quart: [i32; 3]) -> BiomeId {
            BiomeId(0)
        }
        fn noise_biomes(&mut self, quarts: &[[i32; 3]]) -> Vec<BiomeId> {
            vec![BiomeId(0); quarts.len()]
        }
        fn set_valid_biomes(&mut self, _biomes: Option<&BTreeSet<BiomeId>>) {}
    }

    #[test]
    fn find_suitable_y_requires_three_solid_corners() {
        // Generator min_y = 0, height = 128, sea_level = 63.
        // Corner (0, 0) solid up to y=70; corners (4, 0) & (0, 4) solid up to y=66;
        // corner (4, 4) solid up to y=62. 3 corners are solid starting at y=66!
        let make_col = |top: usize| {
            let mut v = vec![false; 128];
            for item in v.iter_mut().take(top + 1) {
                *item = true;
            }
            v
        };
        let mut corner_columns = BTreeMap::new();
        corner_columns.insert((0, 0), make_col(70));
        corner_columns.insert((4, 0), make_col(66));
        corner_columns.insert((0, 4), make_col(66));
        corner_columns.insert((4, 4), make_col(62));

        let mut ctx = MockStartContext {
            min_y: 0,
            generator_min_y: None,
            height: 128,
            sea_level: 63,
            corner_columns,
        };
        let bb = BoundingBox::new([0, 0, 0], [4, 5, 4]);
        let mut rng = LegacyRandom::new(123);
        let y =
            VerticalPlacement::OnLandSurface.find_suitable_y(&mut ctx, false, None, bb, &mut rng);
        assert_eq!(y, 66);

        let sky_y =
            VerticalPlacement::InTheSky.find_suitable_y(&mut ctx, false, None, bb, &mut rng);
        assert!(sky_y > 71);
    }

    #[test]
    fn find_suitable_y_samples_center_and_uses_min_y_over_generator_min_y() {
        let make_col = |height: usize, top_idx: usize| {
            let mut v = vec![false; height];
            for item in v.iter_mut().take(top_idx + 1) {
                *item = true;
            }
            v
        };

        // Sloped terrain: corners are high (y=80), while bb.center() = (2, 2) is at y=67 (height=68).
        let mut sloped_cols = BTreeMap::new();
        for corner in [(0, 0), (4, 0), (0, 4), (4, 4)] {
            sloped_cols.insert(corner, make_col(128, 80));
        }
        sloped_cols.insert((2, 2), make_col(128, 67));
        let mut sloped_ctx = MockStartContext {
            min_y: 0,
            generator_min_y: None,
            height: 128,
            sea_level: 63,
            corner_columns: sloped_cols,
        };
        let bb = BoundingBox::new([0, 0, 0], [4, 5, 4]);
        let mut rng = LegacyRandom::new(456);
        let y_sloped = VerticalPlacement::OnLandSurface.find_suitable_y(
            &mut sloped_ctx,
            false,
            None,
            bb,
            &mut rng,
        );
        assert_eq!(y_sloped, 68);

        // Superflat mismatch: world min_y = -64, generator_min_y = 0, base_column indexed from -64.
        // 3 corners solid up to y=-20 (idx 44), 4th corner up to y=-34 (idx 30), center up to y=-19 (idx 45 -> height=-18).
        let mut neg_cols = BTreeMap::new();
        for corner in [(0, 0), (4, 0), (0, 4)] {
            neg_cols.insert(corner, make_col(384, 44));
        }
        neg_cols.insert((4, 4), make_col(384, 30));
        neg_cols.insert((2, 2), make_col(384, 45));
        let mut neg_ctx = MockStartContext {
            min_y: -64,
            generator_min_y: Some(0),
            height: 384,
            sea_level: -60,
            corner_columns: neg_cols,
        };
        let y_neg = VerticalPlacement::OnLandSurface.find_suitable_y(
            &mut neg_ctx,
            false,
            None,
            bb,
            &mut rng,
        );
        assert_eq!(y_neg, -20);
    }

    #[test]
    fn custom_template_piece_round_trips_save_and_load() {
        let (mut tag, _) = horizon_core::nbt::parse_snbt(
            r#"{DataVersion:0,states:[{id:"minecraft:air"}],defaults:{"minecraft:air":0}}"#,
        )
        .unwrap();
        *tag.get_mut("DataVersion").unwrap() = Tag::Int(crate::DATA_VERSION);
        let registry = Box::leak(Box::new(BlockRegistry::from_nbt(&tag).unwrap()));

        let transforms = StateTransforms::default();
        let tag = super::super::save_nbt(
            &registry,
            &transforms,
            [5, 4, 7],
            vec![],
            &[],
            crate::DATA_VERSION,
        );
        let template = Arc::new(StructureTemplate::from_nbt(&tag, registry, &transforms));
        let named = horizon_core::nbt::NamedTag {
            name: "".into(),
            tag,
        };
        let raw =
            horizon_core::nbt::write_named(&named, horizon_core::nbt::Limits::templates()).unwrap();
        let mut encoder = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::fast());
        use std::io::Write;
        encoder.write_all(&raw).unwrap();
        let gz = encoder.finish().unwrap();
        let resources = StructureResources::new(
            registry,
            transforms,
            std::path::Path::new("unused"),
            BTreeMap::new(),
            &BTreeMap::new(),
        )
        .with_pack_templates(BTreeMap::from([(
            "testmod:fossil".to_owned(),
            Arc::from(gz),
        )]));

        let mut extra = Compound::new();
        extra.insert(
            "VerticalPlacement".into(),
            Tag::String("on_land_surface".into()),
        );
        let piece = CustomTemplatePiece::new(
            "testmod:custom_piece",
            "testmod:fossil",
            template,
            [10, 64, -20],
            Rotation::Clockwise90,
            Mirror::LeftRight,
            [2, 0, 3],
            Arc::new(ProcessorList::default()),
            false,
            vec!["minecraft:structure_block".into()],
        )
        .with_beardifier(TerrainAdjustment::BeardThin, -1)
        .with_extra_save(extra);

        let saved = piece.save().unwrap();
        let loaded = CustomTemplatePiece::load(
            "testmod:custom_piece",
            &resources,
            &saved,
            Arc::new(ProcessorList::default()),
        )
        .unwrap();
        assert_eq!(loaded.type_name(), "testmod:custom_piece");
        assert_eq!(loaded.position, [10, 64, -20]);
        assert_eq!(loaded.rotation, Rotation::Clockwise90);
        assert_eq!(loaded.mirror, Mirror::LeftRight);
        assert_eq!(loaded.pivot, [2, 0, 3]);
        assert!(!loaded.waterlogging);
        assert_eq!(loaded.bounding_box(), piece.bounding_box());
        assert_eq!(
            loaded
                .beardifier()
                .map(|b| (b.adjustment, b.ground_level_delta)),
            Some((TerrainAdjustment::BeardThin, -1))
        );
        assert_eq!(
            loaded
                .extra_save
                .get(&JavaString::from("VerticalPlacement")),
            Some(&Tag::String("on_land_surface".into()))
        );
        assert_eq!(loaded.ignore, vec!["minecraft:structure_block".to_owned()]);

        // Empty ignore list must round-trip as empty rather than reverting to default.
        let empty_ignore = CustomTemplatePiece::new(
            "testmod:custom_piece",
            "testmod:fossil",
            Arc::clone(&piece.template),
            [10, 64, -20],
            Rotation::None,
            Mirror::None,
            [0, 0, 0],
            Arc::new(ProcessorList::default()),
            true,
            vec![],
        );
        let saved_empty = empty_ignore.save().unwrap();
        let loaded_empty = CustomTemplatePiece::load(
            "testmod:custom_piece",
            &resources,
            &saved_empty,
            Arc::new(ProcessorList::default()),
        )
        .unwrap();
        assert!(loaded_empty.ignore.is_empty());

        // "Rotation" key in NBT must load rotation without leaking into extra_save.
        let mut with_rotation_key = saved_empty;
        with_rotation_key.remove(&JavaString::from("Rot"));
        with_rotation_key.insert("Rotation".into(), Tag::String("CLOCKWISE_180".into()));
        let loaded_rot = CustomTemplatePiece::load(
            "testmod:custom_piece",
            &resources,
            &with_rotation_key,
            Arc::new(ProcessorList::default()),
        )
        .unwrap();
        assert_eq!(loaded_rot.rotation, Rotation::Clockwise180);
        assert!(
            !loaded_rot
                .extra_save
                .contains_key(&JavaString::from("Rotation"))
        );
    }
}
