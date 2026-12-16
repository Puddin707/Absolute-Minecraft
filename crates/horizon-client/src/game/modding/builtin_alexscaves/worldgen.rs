//! Multi-chunk (`3×3` chunks = `48×48` blocks wide × `22` blocks tall) subterranean cave biome
//! worldgen, deterministic biome locator (for `alexscaves:cave_map`), and smooth subterranean fog
//! sampling for all 6 Alex's Caves biomes:
//! - Magnetic Caves (`alexscaves:magnetic_caves`)
//! - Primordial Caves (`alexscaves:primordial_caves`)
//! - Toxic Caves (`alexscaves:toxic_caves`)
//! - Abyssal Chasm (`alexscaves:abyssal_chasm`)
//! - Forlorn Hollows (`alexscaves:forlorn_hollows`)
//! - Candy Cavity (`alexscaves:candy_cavity`)

use super::*;
use horizon_core::nbt::Tag;
use horizon_core::position::BlockPos;
use horizon_core::random::{LegacyRandom, RandomSource, position_seed};
use horizon_world::worldgen::structure::{Mirror, Rotation, StructureTemplate};

/// Size of one cave-biome region in chunks (`16×16` chunks = `256×256` blocks).
const REGION_CHUNKS: i32 = 16;
/// Half-span of each multi-chunk cave biome cavern in chunks (`-1..=1` -> `3×3` chunks = `48×48` blocks).
const CAVERN_CHUNK_RADIUS: i32 = 1;

/// Mirror of Java `BiomeGenerationConfig`: per-biome enable flags & generation counts
/// for all 6 Alex's Caves subterranean Overworld biomes.
#[derive(Clone, Debug)]
pub(crate) struct BiomeGenerationConfig {
    pub magnetic_caves: bool,
    pub primordial_caves: bool,
    pub toxic_caves: bool,
    pub abyssal_chasm: bool,
    pub forlorn_hollows: bool,
    pub candy_cavity: bool,
}

impl Default for BiomeGenerationConfig {
    fn default() -> Self {
        Self {
            magnetic_caves: true,
            primordial_caves: true,
            toxic_caves: true,
            abyssal_chasm: true,
            forlorn_hollows: true,
            candy_cavity: true,
        }
    }
}

impl BiomeGenerationConfig {
    pub(crate) fn biome_count(&self) -> usize {
        [
            self.magnetic_caves,
            self.primordial_caves,
            self.toxic_caves,
            self.abyssal_chasm,
            self.forlorn_hollows,
            self.candy_cavity,
        ]
        .into_iter()
        .filter(|&enabled| enabled)
        .count()
    }

    pub(crate) fn is_biome_disabled_completely(&self, kind: CaveBiomeKind) -> bool {
        !match kind {
            CaveBiomeKind::MagneticCaves => self.magnetic_caves,
            CaveBiomeKind::PrimordialCaves => self.primordial_caves,
            CaveBiomeKind::ToxicCaves => self.toxic_caves,
            CaveBiomeKind::AbyssalChasm => self.abyssal_chasm,
            CaveBiomeKind::ForlornHollows => self.forlorn_hollows,
            CaveBiomeKind::CandyCavity => self.candy_cavity,
        }
    }
}

/// Mirror of Java `FloatingOrbFeatureConfig` (`orbBlock`, `minRadius`, `maxRadius`):
/// places magnetized floating Galena / Neodymium spheres inside Magnetic Caves caverns.
#[derive(Clone, Copy, Debug)]
pub(crate) struct FloatingOrbFeatureConfig {
    pub orb_block: &'static str,
    pub min_radius: i32,
    pub max_radius: i32,
}

const MAGNETIC_FLOATING_ORB: FloatingOrbFeatureConfig = FloatingOrbFeatureConfig {
    orb_block: "alexscaves:galena",
    min_radius: 2,
    max_radius: 4,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum CaveBiomeKind {
    MagneticCaves,
    PrimordialCaves,
    ToxicCaves,
    AbyssalChasm,
    ForlornHollows,
    CandyCavity,
}

impl CaveBiomeKind {
    pub(crate) const ALL: [Self; 6] = [
        Self::MagneticCaves,
        Self::PrimordialCaves,
        Self::ToxicCaves,
        Self::AbyssalChasm,
        Self::ForlornHollows,
        Self::CandyCavity,
    ];

    pub(crate) fn lang_key(self) -> &'static str {
        match self {
            Self::MagneticCaves => "biome.alexscaves.magnetic_caves",
            Self::PrimordialCaves => "biome.alexscaves.primordial_caves",
            Self::ToxicCaves => "biome.alexscaves.toxic_caves",
            Self::AbyssalChasm => "biome.alexscaves.abyssal_chasm",
            Self::ForlornHollows => "biome.alexscaves.forlorn_hollows",
            Self::CandyCavity => "biome.alexscaves.candy_cavity",
        }
    }

    /// Authentic linear-ish RGB fog tint and fog-distance scale matching Alex's Caves `ClientEvents`.
    pub(crate) fn fog_palette(self) -> ([f32; 3], f32) {
        match self {
            Self::MagneticCaves => ([0.14, 0.13, 0.24], 0.72),
            Self::PrimordialCaves => ([0.62, 0.48, 0.26], 0.85),
            Self::ToxicCaves => ([0.18, 0.34, 0.12], 0.62),
            Self::AbyssalChasm => ([0.03, 0.08, 0.22], 0.55),
            Self::ForlornHollows => ([0.14, 0.04, 0.08], 0.52),
            Self::CandyCavity => ([0.68, 0.34, 0.56], 0.82),
        }
    }
}

#[inline]
fn splitmix64(mut x: u64) -> u64 {
    x ^= x >> 30;
    x = x.wrapping_mul(0xBF58_476D_1CE4_E5B9);
    x ^= x >> 27;
    x = x.wrapping_mul(0x94D0_49BB_1331_11EB);
    x ^ (x >> 31)
}

/// Deterministic center `(kind, (chunk_x, chunk_z), center_y)` for region `(rx, rz)`.
pub(crate) fn region_cave_pocket(seed: i64, rx: i32, rz: i32) -> (CaveBiomeKind, (i32, i32), i32) {
    let h = splitmix64(
        (rx as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15)
            ^ (rz as u64).wrapping_mul(0xD1B5_4A32_D192_ED03)
            ^ (seed as u64 ^ 0xA1E5_CA7E_5001),
    );
    let kind = CaveBiomeKind::ALL[(h % 6) as usize];
    let ox = 2 + (((h >> 8) % (REGION_CHUNKS as u64 - 4)) as i32);
    let oz = 2 + (((h >> 16) % (REGION_CHUNKS as u64 - 4)) as i32);
    let cx = rx * REGION_CHUNKS + ox;
    let cz = rz * REGION_CHUNKS + oz;
    let cy = match kind {
        CaveBiomeKind::MagneticCaves => -26 + (((h >> 24) % 16) as i32),
        CaveBiomeKind::PrimordialCaves => -20 + (((h >> 24) % 18) as i32),
        CaveBiomeKind::ToxicCaves => -34 + (((h >> 24) % 16) as i32),
        CaveBiomeKind::AbyssalChasm => -32 + (((h >> 24) % 16) as i32),
        CaveBiomeKind::ForlornHollows => -32 + (((h >> 24) % 16) as i32),
        CaveBiomeKind::CandyCavity => -18 + (((h >> 24) % 18) as i32),
    };
    (kind, (cx, cz), cy)
}

/// Finds the nearest deterministic Alex's Caves cave biome center to `(x, z)`.
pub(crate) fn nearest_cave_biome(
    seed: i64,
    x: f64,
    z: f64,
    preferred: Option<CaveBiomeKind>,
) -> (CaveBiomeKind, [i32; 3]) {
    let chunk_x = (x.floor() as i32).div_euclid(16);
    let chunk_z = (z.floor() as i32).div_euclid(16);
    let base_rx = chunk_x.div_euclid(REGION_CHUNKS);
    let base_rz = chunk_z.div_euclid(REGION_CHUNKS);

    let mut best: Option<(f64, CaveBiomeKind, [i32; 3])> = None;
    let search_r = if preferred.is_some() { 3 } else { 1 };
    for drx in -search_r..=search_r {
        for drz in -search_r..=search_r {
            let (kind, (pcx, pcz), cy) = region_cave_pocket(seed, base_rx + drx, base_rz + drz);
            if preferred.is_some_and(|want| want != kind) {
                continue;
            }
            let bx = pcx * 16 + 8;
            let bz = pcz * 16 + 8;
            let dx = bx as f64 - x;
            let dz = bz as f64 - z;
            let d2 = dx * dx + dz * dz;
            if best.is_none_or(|(bd2, _, _)| d2 < bd2) {
                best = Some((d2, kind, [bx, cy, bz]));
            }
        }
    }
    best.map(|(_, k, pos)| (k, pos)).unwrap_or_else(|| {
        let (k, (pcx, pcz), cy) = region_cave_pocket(seed, base_rx, base_rz);
        (k, [pcx * 16 + 8, cy, pcz * 16 + 8])
    })
}

/// Samples subterranean cave biome fog influence (`(kind, blend_0_to_1)`) at `pos`.
pub(crate) fn cave_biome_at_pos(seed: i64, pos: [f64; 3]) -> Option<(CaveBiomeKind, f32)> {
    if pos[1] > 32.0 {
        return None;
    }
    let (kind, center) = nearest_cave_biome(seed, pos[0], pos[2], None);
    let dx = pos[0] - center[0] as f64;
    let dy = (pos[1] - center[1] as f64) * 1.45;
    let dz = pos[2] - center[2] as f64;
    let dist = (dx * dx + dy * dy + dz * dz).sqrt();
    if dist >= 46.0 {
        return None;
    }
    let blend = ((46.0 - dist) / 26.0).clamp(0.0, 1.0) as f32;
    Some((kind, blend))
}

/// Returns the active multi-chunk cave biome overlapping chunk `key`, if within `3×3` chunks of a
/// region pocket center (`48×48` blocks horizontal span, `22` blocks vertical span).
fn overlapping_cave_biome(
    seed: i64,
    key: (i32, i32),
) -> Option<(CaveBiomeKind, [i32; 3], (i32, i32))> {
    let (cx, cz) = key;
    let base_rx = cx.div_euclid(REGION_CHUNKS);
    let base_rz = cz.div_euclid(REGION_CHUNKS);
    for drx in -1..=1 {
        for drz in -1..=1 {
            let (kind, (pcx, pcz), cy) = region_cave_pocket(seed, base_rx + drx, base_rz + drz);
            let dcx = cx - pcx;
            let dcz = cz - pcz;
            if dcx.abs() <= CAVERN_CHUNK_RADIUS && dcz.abs() <= CAVERN_CHUNK_RADIUS {
                return Some((kind, [pcx * 16 + 8, cy, pcz * 16 + 8], (dcx, dcz)));
            }
        }
    }
    None
}

/// Stamps a real Alex's Caves `.nbt` structure template (`data/alexscaves/structure/*.nbt`)
/// strictly clipped to chunk `key`, applying `UndergroundCabinProcessor` (deepslate swap below
/// `y = 0`) and handling all 4 Java `minecraft:structure_block` data markers (`loot_chest`,
/// `secret_loot_chest`, `submarine`, `submarine_damaged`).
#[allow(clippy::too_many_arguments)]
fn stamp_nbt_template_in_chunk(
    game: &mut Game<'_>,
    key: (i32, i32),
    template_id: &str,
    origin: [i32; 3],
    rotation: Rotation,
    loot_table: Option<&str>,
    secret_loot_table: Option<&str>,
    is_underground_cabin: bool,
    underwater: bool,
) -> bool {
    let Some(entry) = game.template_entry(template_id) else {
        return false;
    };
    let Some(transforms) = game.state_transforms() else {
        return false;
    };
    let registry = game.pack.assets.registry;
    let template = StructureTemplate::from_nbt(&entry.tag, registry, transforms);
    let palettes = template.palettes();
    if palettes.is_empty() || template.size.iter().any(|&s| s < 1) {
        return false;
    }

    let base_x = key.0 * 16;
    let base_z = key.1 * 16;
    let max_x = base_x + 15;
    let max_z = base_z + 15;
    let bb = template.bounding_box(origin, rotation, [0; 3], Mirror::None);
    if bb.max[0] < base_x || bb.min[0] > max_x || bb.max[2] < base_z || bb.min[2] > max_z {
        return false;
    }

    let min_y = game.level_min_y() + 2;
    let pal_idx = LegacyRandom::new(position_seed(BlockPos::new(
        origin[0], origin[1], origin[2],
    )))
    .next_int_bound(palettes.len() as i32)
    .unwrap_or(0) as usize;
    let air = registry.default_state("minecraft:air");
    let water = registry.default_state("minecraft:water");
    let marker_fill = if underwater { water.or(air) } else { air };

    // Pre-lookup UndergroundCabinProcessor deepslate substitutes for y < 0 (`UndergroundCabinProcessor.java`)
    let cobbled_deepslate = registry.default_state("minecraft:cobbled_deepslate");
    let deepslate_bricks = registry.default_state("minecraft:deepslate_bricks");
    let deepslate_brick_stairs = registry.default_state("minecraft:deepslate_brick_stairs");
    let deepslate_brick_slab = registry.default_state("minecraft:deepslate_brick_slab");
    let deepslate_brick_wall = registry.default_state("minecraft:deepslate_brick_wall");

    let mut placements: Vec<(BlockPos, horizon_world::registry::BlockStateId)> = Vec::new();
    let mut loot_chests: Vec<([i32; 3], String)> = Vec::new();
    let mut submarines: Vec<([f64; 3], bool)> = Vec::new();

    for blk in palettes[pal_idx].blocks() {
        let rel = StructureTemplate::transform(blk.pos, Mirror::None, rotation, [0; 3]);
        let wx = origin[0] + rel[0];
        let wy = origin[1] + rel[1];
        let wz = origin[2] + rel[2];
        if wx < base_x || wx > max_x || wz < base_z || wz > max_z || wy < min_y {
            continue;
        }
        let mut st = transforms.rotate_at(blk.state, [wx, wy, wz], rotation);
        let bname = &*game.res.facts().get(st).name;
        if bname == "minecraft:structure_void" {
            continue;
        }
        if bname == "minecraft:structure_block" {
            let meta = blk
                .nbt
                .as_deref()
                .and_then(|c| c.get(&horizon_core::nbt::JavaString::from("metadata")))
                .and_then(|t| match t {
                    Tag::String(s) => Some(s.to_string_lossy()),
                    _ => None,
                })
                .unwrap_or_default();
            match meta.as_str() {
                "loot_chest" => {
                    if let Some(lt) = loot_table {
                        loot_chests.push(([wx, wy - 1, wz], lt.to_owned()));
                    }
                }
                "secret_loot_chest" => {
                    if let Some(lt) = secret_loot_table.or(loot_table) {
                        loot_chests.push(([wx, wy - 1, wz], lt.to_owned()));
                    }
                }
                "submarine" => {
                    submarines.push(([wx as f64 + 0.5, wy as f64, wz as f64 + 0.5], false));
                }
                "submarine_damaged" => {
                    submarines.push(([wx as f64 + 0.5, wy as f64, wz as f64 + 0.5], true));
                }
                _ => {}
            }
            if let Some(fill) = marker_fill {
                placements.push((BlockPos::new(wx, wy, wz), fill));
            }
            continue;
        }
        if is_underground_cabin && origin[1] < 0 {
            if matches!(bname, "minecraft:stone" | "minecraft:cobblestone") {
                if let Some(ds) = cobbled_deepslate {
                    st = ds;
                }
            } else if matches!(
                bname,
                "minecraft:stone_bricks" | "minecraft:mossy_stone_bricks"
            ) {
                if let Some(ds) = deepslate_bricks {
                    st = ds;
                }
            } else if matches!(
                bname,
                "minecraft:stone_brick_stairs" | "minecraft:mossy_stone_brick_stairs"
            ) {
                if let Some(ds) = deepslate_brick_stairs {
                    st = ds;
                }
            } else if matches!(
                bname,
                "minecraft:stone_brick_slab" | "minecraft:mossy_stone_brick_slab"
            ) {
                if let Some(ds) = deepslate_brick_slab {
                    st = ds;
                }
            } else if matches!(
                bname,
                "minecraft:stone_brick_wall" | "minecraft:mossy_stone_brick_wall"
            ) && let Some(ds) = deepslate_brick_wall
            {
                st = ds;
            }
        }
        placements.push((BlockPos::new(wx, wy, wz), st));
    }

    if placements.is_empty() && loot_chests.is_empty() && submarines.is_empty() {
        return false;
    }

    game.with_level(|b, level, ticks| {
        for (bp, st) in placements {
            b.set_block(level, ticks, bp, st, 2);
        }
    });

    for (cpos, lt) in loot_chests {
        let ckey = (cpos[0], cpos[1], cpos[2]);
        let st = game.world.block(cpos[0], cpos[1], cpos[2]);
        let cname = game.res.facts().get(st).name.clone();
        if !game.world.block_entities.contains_key(&ckey) {
            if let Some(be) = horizon_client::containers::BlockEntity::for_block(&cname) {
                game.world.block_entities.insert(ckey, be);
            } else if cname.contains("chest") {
                game.world.block_entities.insert(
                    ckey,
                    horizon_client::containers::BlockEntity::Chest(Default::default()),
                );
            }
        }
        let lseed = splitmix64(
            (game.level.seed as u64)
                ^ (cpos[0] as u64).wrapping_mul(0x9E37_79B9)
                ^ (cpos[1] as u64).wrapping_mul(0xBF58_476D)
                ^ (cpos[2] as u64).wrapping_mul(0x94D0_49BB),
        ) as i64;
        game.world.with_chunk_extras(ckey, |extras| {
            extras.pending_loot.insert(
                ckey,
                horizon_client::save::PendingContainerLoot {
                    table: Tag::String(lt.as_str().into()),
                    seed: Some(Tag::Long(lseed)),
                },
            );
        });
    }

    for (spos, damaged) in submarines {
        if game.spawn_alexs_mob_at(
            "alexscaves:submarine",
            Vec3::new(spos[0], spos[1], spos[2]),
            false,
        ) && damaged
            && let Some(m) = game.mobs.last_mut()
        {
            m.extra.variant = 2;
        }
    }

    true
}

fn cabin_loot_table_for_biome(kind: CaveBiomeKind) -> &'static str {
    match kind {
        CaveBiomeKind::MagneticCaves => "alexscaves:chests/underground_cabin_magnetic_caves",
        CaveBiomeKind::PrimordialCaves => "alexscaves:chests/underground_cabin_primordial_caves",
        CaveBiomeKind::ToxicCaves => "alexscaves:chests/underground_cabin_toxic_caves",
        CaveBiomeKind::AbyssalChasm => "alexscaves:chests/underground_cabin_abyssal_chasm",
        CaveBiomeKind::ForlornHollows => "alexscaves:chests/underground_cabin_forlorn_hollows",
        CaveBiomeKind::CandyCavity => "alexscaves:chests/underground_cabin_candy_cavity",
    }
}

/// Generates Overworld `alexscaves:underground_cabin` (`underground_cabin_0..6.nbt`) matching
/// Java `structure_set/underground_cabin.json` (`spacing = 10`, `separation = 2`, `salt = 99`).
fn generate_underground_cabin_in_chunk(game: &mut Game<'_>, key: (i32, i32)) {
    const SPACING: i32 = 10;
    const SEPARATION: i32 = 2;
    const CABIN_NBTS: [&str; 7] = [
        "alexscaves:underground_cabin_0",
        "alexscaves:underground_cabin_1",
        "alexscaves:underground_cabin_2",
        "alexscaves:underground_cabin_3",
        "alexscaves:underground_cabin_4",
        "alexscaves:underground_cabin_5",
        "alexscaves:underground_cabin_6",
    ];
    let cell_x = key.0.div_euclid(SPACING);
    let cell_z = key.1.div_euclid(SPACING);
    for dcx in -1..=1 {
        for dcz in -1..=1 {
            let gx = cell_x + dcx;
            let gz = cell_z + dcz;
            let h = splitmix64(
                (game.level.seed as u64)
                    ^ (gx as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15)
                    ^ (gz as u64).wrapping_mul(0xBF58_476D_1CE4_E5B9)
                    ^ 99,
            );
            let span = (SPACING - SEPARATION) as u64;
            let scx = gx * SPACING + (h % span) as i32;
            let scz = gz * SPACING + ((h >> 8) % span) as i32;
            if (key.0 - scx).abs() > 1 || (key.1 - scz).abs() > 1 {
                continue;
            }
            let template = CABIN_NBTS[((h >> 16) % CABIN_NBTS.len() as u64) as usize];
            let rot = Rotation::ALL[((h >> 24) % 4) as usize];
            let picked_biome = CaveBiomeKind::ALL[((h >> 28) % 6) as usize];
            let origin_y = (-24 + ((h >> 32) % 42) as i32).max(game.level_min_y() + 8);
            let origin = [scx * 16 + 3, origin_y, scz * 16 + 3];
            let _ = stamp_nbt_template_in_chunk(
                game,
                key,
                template,
                origin,
                rot,
                Some(cabin_loot_table_for_biome(picked_biome)),
                None,
                true,
                false,
            );
        }
    }
}

/// Stamps authentic Alex's Caves `.nbt` structures from `data/alexscaves/structure/*.nbt`
/// inside each multi-chunk cave biome cavern, strictly clipped to chunk `key`.
fn stamp_cave_biome_nbt_structures(
    game: &mut Game<'_>,
    key: (i32, i32),
    kind: CaveBiomeKind,
    center: [i32; 3],
    center_y: i32,
    dcx: i32,
    dcz: i32,
) {
    let base_h = splitmix64(
        (game.level.seed as u64)
            ^ (center[0] as u64).wrapping_mul(0x9E37_79B9)
            ^ (center[2] as u64).wrapping_mul(0xBF58_476D),
    );
    let chunk_h = splitmix64(
        base_h
            ^ (key.0 as u64).wrapping_mul(0x85EB_CA6B)
            ^ (key.1 as u64).wrapping_mul(0xC2B2_AE35),
    );
    let floor_y = center_y - 6;
    let rot_center = Rotation::ALL[((base_h >> 4) % 4) as usize];
    let rot_chunk = Rotation::ALL[((chunk_h >> 4) % 4) as usize];
    let base_x = key.0 * 16;
    let base_z = key.1 * 16;

    match kind {
        CaveBiomeKind::MagneticCaves => {
            // `magnetic_ruins_0..3, 5..9` (9 NBT templates) + `FloatingOrbFeatureConfig` orbs
            const MAG_RUINS: [&str; 9] = [
                "alexscaves:magnetic_ruins_0",
                "alexscaves:magnetic_ruins_1",
                "alexscaves:magnetic_ruins_2",
                "alexscaves:magnetic_ruins_3",
                "alexscaves:magnetic_ruins_5",
                "alexscaves:magnetic_ruins_6",
                "alexscaves:magnetic_ruins_7",
                "alexscaves:magnetic_ruins_8",
                "alexscaves:magnetic_ruins_9",
            ];
            let idx = ((chunk_h >> 8) % MAG_RUINS.len() as u64) as usize;
            if (dcx == 0 && dcz == 0) || (dcx.abs() + dcz.abs() == 1 && chunk_h.is_multiple_of(2)) {
                let _ = stamp_nbt_template_in_chunk(
                    game,
                    key,
                    MAG_RUINS[idx],
                    [base_x + 4, floor_y, base_z + 4],
                    rot_chunk,
                    Some("alexscaves:chests/magnetic_ruins"),
                    None,
                    false,
                    false,
                );
            }
            // Place a magnetized `FloatingOrbFeatureConfig` sphere high in the cavern
            if dcx.abs() + dcz.abs() == 1
                && let Some(orb_st) = game
                    .pack
                    .assets
                    .registry
                    .default_state(MAGNETIC_FLOATING_ORB.orb_block)
            {
                let span = (MAGNETIC_FLOATING_ORB.max_radius - MAGNETIC_FLOATING_ORB.min_radius + 1)
                    .max(1) as u64;
                let r = MAGNETIC_FLOATING_ORB.min_radius + ((chunk_h >> 16) % span) as i32;
                let ox = base_x + 8;
                let oy = center_y + 3;
                let oz = base_z + 8;
                game.with_level(|b, level, ticks| {
                    for dx in -r..=r {
                        for dy in -r..=r {
                            for dz in -r..=r {
                                if dx * dx + dy * dy + dz * dz <= r * r {
                                    b.set_block(
                                        level,
                                        ticks,
                                        BlockPos::new(ox + dx, oy + dy, oz + dz),
                                        orb_st,
                                        2,
                                    );
                                }
                            }
                        }
                    }
                });
            }
        }
        CaveBiomeKind::PrimordialCaves => {
            const CAVEMAN_HOUSES: [&str; 7] = [
                "alexscaves:caveman_house_0",
                "alexscaves:caveman_house_1",
                "alexscaves:caveman_house_2",
                "alexscaves:caveman_house_3",
                "alexscaves:caveman_house_4",
                "alexscaves:caveman_house_5",
                "alexscaves:caveman_house_6",
            ];
            if (dcx == 0 && dcz == 0) || (dcx == 1 && dcz == 0) || (dcx == -1 && dcz == 0) {
                let idx = ((chunk_h >> 8) % CAVEMAN_HOUSES.len() as u64) as usize;
                let _ = stamp_nbt_template_in_chunk(
                    game,
                    key,
                    CAVEMAN_HOUSES[idx],
                    [base_x + 3, floor_y, base_z + 3],
                    rot_chunk,
                    Some("alexscaves:chests/caveman_house"),
                    None,
                    false,
                    false,
                );
            }
        }
        CaveBiomeKind::ToxicCaves => {
            const TOXIC_RUINS: [&str; 12] = [
                "alexscaves:toxic_ruins_0",
                "alexscaves:toxic_ruins_1",
                "alexscaves:toxic_ruins_2",
                "alexscaves:toxic_ruins_3",
                "alexscaves:toxic_ruins_4",
                "alexscaves:toxic_ruins_5",
                "alexscaves:toxic_ruins_6",
                "alexscaves:toxic_ruins_7",
                "alexscaves:toxic_ruins_8",
                "alexscaves:toxic_ruins_9",
                "alexscaves:toxic_ruins_10",
                "alexscaves:toxic_ruins_11",
            ];
            let center_idx = ((base_h >> 12) % TOXIC_RUINS.len() as u64) as usize;
            let _ = stamp_nbt_template_in_chunk(
                game,
                key,
                TOXIC_RUINS[center_idx],
                [center[0] - 6, floor_y, center[2] - 6],
                rot_center,
                Some("alexscaves:chests/toxic_ruins"),
                None,
                false,
                false,
            );
            if dcx.abs() + dcz.abs() == 1 && chunk_h.is_multiple_of(2) {
                let idx = ((chunk_h >> 8) % TOXIC_RUINS.len() as u64) as usize;
                let _ = stamp_nbt_template_in_chunk(
                    game,
                    key,
                    TOXIC_RUINS[idx],
                    [base_x + 3, floor_y, base_z + 3],
                    rot_chunk,
                    Some("alexscaves:chests/toxic_ruins"),
                    None,
                    false,
                    false,
                );
            }
        }
        CaveBiomeKind::AbyssalChasm => {
            const ABYSSAL_RUINS: [&str; 4] = [
                "alexscaves:abyssal_ruins_0",
                "alexscaves:abyssal_ruins_1",
                "alexscaves:abyssal_ruins_2",
                "alexscaves:abyssal_ruins_3",
            ];
            const DEEP_ONE_RUINS: [&str; 4] = [
                "alexscaves:deep_one_ruins_0",
                "alexscaves:deep_one_ruins_1",
                "alexscaves:deep_one_ruins_2",
                "alexscaves:deep_one_ruins_3",
            ];
            const WHALEFALL_SKULL: [&str; 3] = [
                "alexscaves:whalefall_skull_0",
                "alexscaves:whalefall_skull_1",
                "alexscaves:whalefall_skull_2",
            ];
            const WHALEFALL_BODY: [&str; 4] = [
                "alexscaves:whalefall_body_0",
                "alexscaves:whalefall_body_1",
                "alexscaves:whalefall_body_2",
                "alexscaves:whalefall_body_3",
            ];
            const WHALEFALL_TAIL: [&str; 4] = [
                "alexscaves:whalefall_tail_0",
                "alexscaves:whalefall_tail_1",
                "alexscaves:whalefall_tail_2",
                "alexscaves:whalefall_tail_3",
            ];
            // Centerpiece Abyssal Ruins (with loot_chest + submarine / submarine_damaged markers!)
            let r_idx = ((base_h >> 8) % ABYSSAL_RUINS.len() as u64) as usize;
            let _ = stamp_nbt_template_in_chunk(
                game,
                key,
                ABYSSAL_RUINS[r_idx],
                [center[0] - 6, floor_y, center[2] - 6],
                rot_center,
                Some("alexscaves:chests/abyssal_ruins"),
                None,
                false,
                true,
            );
            // Deep One Ruins in north/south chunks, assembled Whalefall skeleton in east/west chunks
            if dcx == 0 && dcz != 0 {
                let d_idx = ((chunk_h >> 8) % DEEP_ONE_RUINS.len() as u64) as usize;
                let _ = stamp_nbt_template_in_chunk(
                    game,
                    key,
                    DEEP_ONE_RUINS[d_idx],
                    [base_x + 2, floor_y, base_z + 2],
                    rot_chunk,
                    Some("alexscaves:chests/abyssal_ruins"),
                    None,
                    false,
                    true,
                );
            } else if dcz == 0 && dcx != 0 {
                let sk = WHALEFALL_SKULL[((base_h >> 12) % 3) as usize];
                let bd = WHALEFALL_BODY[((base_h >> 16) % 4) as usize];
                let tl = WHALEFALL_TAIL[((base_h >> 20) % 4) as usize];
                let _ = stamp_nbt_template_in_chunk(
                    game,
                    key,
                    sk,
                    [base_x + 2, floor_y, base_z + 1],
                    Rotation::None,
                    None,
                    None,
                    false,
                    true,
                );
                let _ = stamp_nbt_template_in_chunk(
                    game,
                    key,
                    bd,
                    [base_x + 2, floor_y, base_z + 7],
                    Rotation::None,
                    None,
                    None,
                    false,
                    true,
                );
                let _ = stamp_nbt_template_in_chunk(
                    game,
                    key,
                    tl,
                    [base_x + 2, floor_y, base_z + 12],
                    Rotation::None,
                    None,
                    None,
                    false,
                    true,
                );
            }
        }
        CaveBiomeKind::ForlornHollows => {
            const FORLORN_HUTS: [&str; 7] = [
                "alexscaves:forlorn_hut_0",
                "alexscaves:forlorn_hut_1",
                "alexscaves:forlorn_hut_2",
                "alexscaves:forlorn_hut_3",
                "alexscaves:forlorn_hut_4",
                "alexscaves:forlorn_hut_5",
                "alexscaves:forlorn_hut_6",
            ];
            const FORLORN_POSTS: [&str; 4] = [
                "alexscaves:forlorn_post_0",
                "alexscaves:forlorn_post_1",
                "alexscaves:forlorn_post_2",
                "alexscaves:forlorn_post_3",
            ];
            // Centerpiece Forlorn Idol (16x22x16)
            let _ = stamp_nbt_template_in_chunk(
                game,
                key,
                "alexscaves:forlorn_idol",
                [center[0] - 8, floor_y, center[2] - 8],
                rot_center,
                Some("alexscaves:chests/forlorn_ruins"),
                None,
                false,
                false,
            );
            if dcx.abs() + dcz.abs() == 1 {
                let h_idx = ((chunk_h >> 8) % FORLORN_HUTS.len() as u64) as usize;
                let _ = stamp_nbt_template_in_chunk(
                    game,
                    key,
                    FORLORN_HUTS[h_idx],
                    [base_x + 3, floor_y, base_z + 3],
                    rot_chunk,
                    Some("alexscaves:chests/forlorn_ruins"),
                    None,
                    false,
                    false,
                );
            } else if dcx.abs() == 1 && dcz.abs() == 1 {
                let p_idx = ((chunk_h >> 8) % FORLORN_POSTS.len() as u64) as usize;
                let _ = stamp_nbt_template_in_chunk(
                    game,
                    key,
                    FORLORN_POSTS[p_idx],
                    [base_x + 6, floor_y, base_z + 6],
                    rot_chunk,
                    Some("alexscaves:chests/forlorn_ruins"),
                    None,
                    false,
                    false,
                );
            }
        }
        CaveBiomeKind::CandyCavity => {
            const GINGERBREAD_HOUSES: [&str; 10] = [
                "alexscaves:gingerbread_house_0",
                "alexscaves:gingerbread_house_1",
                "alexscaves:gingerbread_house_2",
                "alexscaves:gingerbread_house_3",
                "alexscaves:gingerbread_house_4",
                "alexscaves:gingerbread_house_5",
                "alexscaves:gingerbread_house_6",
                "alexscaves:gingerbread_house_7",
                "alexscaves:gingerbread_house_8",
                "alexscaves:gingerbread_house_9",
            ];
            const BIG_LOLLIPOPS: [&str; 5] = [
                "alexscaves:big_lollipop_top_0",
                "alexscaves:big_lollipop_top_1",
                "alexscaves:big_lollipop_top_2",
                "alexscaves:big_lollipop_top_3",
                "alexscaves:big_lollipop_top_4",
            ];
            const SMALL_LOLLIPOPS: [&str; 4] = [
                "alexscaves:small_lollipop_top_0",
                "alexscaves:small_lollipop_top_1",
                "alexscaves:small_lollipop_top_2",
                "alexscaves:small_lollipop_top_3",
            ];
            const CHOC_BARS: [&str; 2] = ["alexscaves:chocolate_bar_0", "alexscaves:chocolate_bar_1"];
            let is_town = base_h.is_multiple_of(2);
            if is_town {
                let _ = stamp_nbt_template_in_chunk(
                    game,
                    key,
                    "alexscaves:gingerbread_town_center",
                    [center[0] - 7, floor_y, center[2] - 7],
                    rot_center,
                    Some("alexscaves:chests/gingerbread_town"),
                    None,
                    false,
                    false,
                );
                if dcx.abs() + dcz.abs() == 1 {
                    let h_idx = ((chunk_h >> 8) % GINGERBREAD_HOUSES.len() as u64) as usize;
                    let _ = stamp_nbt_template_in_chunk(
                        game,
                        key,
                        GINGERBREAD_HOUSES[h_idx],
                        [base_x + 4, floor_y, base_z + 4],
                        rot_chunk,
                        Some("alexscaves:chests/gingerbread_town"),
                        None,
                        false,
                        false,
                    );
                }
            } else {
                // Full 28x31x23 Licowitch Tower stamped seamlessly across the 3×3 cavern chunks!
                let _ = stamp_nbt_template_in_chunk(
                    game,
                    key,
                    "alexscaves:licowitch_tower",
                    [center[0] - 14, floor_y, center[2] - 11],
                    rot_center,
                    Some("alexscaves:chests/licowitch_tower"),
                    Some("alexscaves:chests/licowitch_tower_secret"),
                    false,
                    false,
                );
            }
            if dcx == 1 && dcz == 1 {
                let soda = if base_h.is_multiple_of(3) {
                    "alexscaves:soda_bottle_side"
                } else {
                    "alexscaves:soda_bottle"
                };
                let _ = stamp_nbt_template_in_chunk(
                    game,
                    key,
                    soda,
                    [base_x + 2, floor_y, base_z + 2],
                    rot_chunk,
                    None,
                    None,
                    false,
                    false,
                );
            } else if dcx == -1 && dcz == -1 {
                let lp = BIG_LOLLIPOPS[((chunk_h >> 8) % BIG_LOLLIPOPS.len() as u64) as usize];
                let _ = stamp_nbt_template_in_chunk(
                    game,
                    key,
                    lp,
                    [base_x + 2, floor_y + 2, base_z + 2],
                    rot_chunk,
                    None,
                    None,
                    false,
                    false,
                );
            } else if dcx == -1 && dcz == 1 {
                let lp = SMALL_LOLLIPOPS[((chunk_h >> 8) % SMALL_LOLLIPOPS.len() as u64) as usize];
                let _ = stamp_nbt_template_in_chunk(
                    game,
                    key,
                    lp,
                    [base_x + 4, floor_y + 2, base_z + 4],
                    rot_chunk,
                    None,
                    None,
                    false,
                    false,
                );
            } else if dcx == 1 && dcz == -1 {
                let cb = CHOC_BARS[((chunk_h >> 8) % CHOC_BARS.len() as u64) as usize];
                let _ = stamp_nbt_template_in_chunk(
                    game,
                    key,
                    cb,
                    [base_x + 3, floor_y, base_z + 3],
                    rot_chunk,
                    Some("alexscaves:chests/gingerbread_town"),
                    None,
                    false,
                    false,
                );
            }
        }
    }
}

/// Carves this chunk's slice of a seamless multi-chunk (`3×3` chunks = `48×48` blocks) Alex's Caves
/// subterranean biome cavern complete with stalactites/stalagmites, biome trees, fluid lakes,
/// ore veins, real `.nbt` structures, Underground Cabins, and diverse resident packs.
pub(crate) fn generate_cave_biome_in_chunk(game: &mut Game<'_>, key: (i32, i32)) {
    if game.dim != Dim::Overworld || game.remote.is_some() {
        return;
    }
    let Some((kind, center, (dcx, dcz))) = overlapping_cave_biome(game.level.seed, key) else {
        // Outside Alex's Caves biome caverns: spawn Overworld `alexscaves:underground_cabin`
        // (`underground_cabin_0..6.nbt`) with Spelunkery Table + biome Cave Tablet loot.
        generate_underground_cabin_in_chunk(game, key);
        return;
    };
    if game.alexscaves.biome_gen_config.biome_count() == 0
        || game
            .alexscaves
            .biome_gen_config
            .is_biome_disabled_completely(kind)
    {
        return;
    }

    let Some(air) = game.pack.assets.registry.default_state("minecraft:air") else {
        return;
    };
    let water = game.pack.assets.registry.default_state("minecraft:water");
    let block_of = |name: &str| game.pack.assets.registry.default_state(name);

    let (wall_id, floor_id, accent_id, ore_id, pool_id, prop_id, light_id, pillar_id): (
        &str,
        &str,
        &str,
        &str,
        Option<&str>,
        Option<&str>,
        Option<&str>,
        Option<&str>,
    ) = match kind {
        CaveBiomeKind::MagneticCaves => (
            "alexscaves:galena",
            "alexscaves:energized_galena_neutral",
            "alexscaves:azure_neodymium_node",
            "alexscaves:galena_iron_ore",
            None,
            Some("alexscaves:scarlet_neodymium_node"),
            Some("alexscaves:tesla_bulb"),
            Some("alexscaves:azure_neodymium_pillar"),
        ),
        CaveBiomeKind::PrimordialCaves => (
            "alexscaves:limestone",
            "alexscaves:smooth_limestone",
            "alexscaves:amber_monolith",
            "alexscaves:amber",
            None,
            Some("alexscaves:curly_fern"),
            Some("alexscaves:ambersol"),
            Some("alexscaves:limestone_pillar"),
        ),
        CaveBiomeKind::ToxicCaves => (
            "alexscaves:radrock",
            "alexscaves:acidic_radrock",
            "alexscaves:sulfur",
            "alexscaves:radrock_uranium_ore",
            Some("alexscaves:acid"),
            Some("alexscaves:waste_drum"),
            Some("alexscaves:sulfur_cluster"),
            Some("alexscaves:cinder_block"),
        ),
        CaveBiomeKind::AbyssalChasm => (
            "alexscaves:abyssmarine",
            "alexscaves:muck",
            "alexscaves:abyssmarine_bricks",
            "alexscaves:abyssmarine_tiles",
            Some("minecraft:water"),
            Some("alexscaves:tube_worm"),
            Some("alexscaves:ping_pong_sponge"),
            Some("alexscaves:abyssmarine_pillar"),
        ),
        CaveBiomeKind::ForlornHollows => (
            "alexscaves:guanostone",
            "alexscaves:coprolith",
            "alexscaves:peering_coprolith",
            "alexscaves:guanostone_redstone_ore",
            None,
            Some("alexscaves:thornwood_branch"),
            Some("alexscaves:thornwood_log"),
            Some("alexscaves:smooth_coprolith"),
        ),
        CaveBiomeKind::CandyCavity => (
            "alexscaves:block_of_chocolate",
            "alexscaves:block_of_frosted_chocolate",
            "alexscaves:gingerbread_bricks",
            "alexscaves:rock_candy_pink",
            Some("alexscaves:purple_soda"),
            Some("alexscaves:candy_cane_block"),
            Some("alexscaves:large_peppermint"),
            Some("alexscaves:candy_cane_pole"),
        ),
    };

    let Some(wall_st) = block_of(wall_id) else {
        return;
    };
    let floor_st = block_of(floor_id).unwrap_or(wall_st);
    let accent_st = block_of(accent_id).unwrap_or(wall_st);
    let ore_st = block_of(ore_id).unwrap_or(accent_st);
    let pool_st = pool_id.and_then(&block_of);
    let prop_st = prop_id.and_then(&block_of);
    let light_st = light_id.and_then(&block_of);
    let pillar_st = pillar_id.and_then(&block_of).unwrap_or(accent_st);
    let pewen_log = block_of("alexscaves:pewen_log");
    let pewen_pines = block_of("alexscaves:pewen_pines");
    let thorn_log = block_of("alexscaves:thornwood_log");
    let thorn_branch = block_of("alexscaves:thornwood_branch");
    let scarlet_pillar = block_of("alexscaves:scarlet_neodymium_pillar");
    let wafer_st = block_of("alexscaves:wafer_cookie_block");
    let altar_st = block_of("alexscaves:abyssal_altar");
    let vent_st = block_of("alexscaves:geothermal_vent");
    let egg_st = block_of("alexscaves:vallumraptor_egg");
    let t_egg_st = block_of("alexscaves:tremorsaurus_egg");
    let oven_st = block_of("alexscaves:confection_oven");
    let interior_st = if kind == CaveBiomeKind::AbyssalChasm {
        water.unwrap_or(air)
    } else {
        air
    };

    let (cx, cz) = key;
    let base_x = cx * 16;
    let base_z = cz * 16;
    let min_y = game.level_min_y() + 4;
    let center_y = center[1].max(min_y + 11);
    let is_center_chunk = dcx == 0 && dcz == 0;
    let mut floor_spots: Vec<[i32; 3]> = Vec::new();

    game.with_level(|b, level, ticks| {
        for lx in 0..16i32 {
            for lz in 0..16i32 {
                let wx = base_x + lx;
                let wz = base_z + lz;
                let dx = (wx - center[0]) as f32;
                let dz = (wz - center[2]) as f32;
                // Multi-lobe organic cavern radius modulation (~21-24 blocks horizontally across 3×3 chunks)
                let angle = dz.atan2(dx);
                let lobe = 1.0 + 0.14 * (angle * 3.0).sin() + 0.08 * (angle * 5.0).cos();
                let rad_xz = 21.5 * lobe;
                let h_r2 = (dx * dx + dz * dz) / (rad_xz * rad_xz);
                if h_r2 > 1.18 {
                    continue;
                }
                let col_hash = splitmix64(
                    (wx as u64).wrapping_mul(0x9E37_79B9) ^ (wz as u64).wrapping_mul(0xBF58_476D),
                );
                let floor_undul = ((wx as f32 * 0.18).sin() + (wz as f32 * 0.18).cos()) * 1.4;
                let mut carved_floor_y: Option<i32> = None;

                for dy in -10i32..=11 {
                    let wy = center_y + dy;
                    if wy < min_y {
                        continue;
                    }
                    let ny = (dy as f32 - floor_undul * 0.35) / 10.2;
                    let r2 = h_r2 + ny * ny;
                    if r2 > 1.12 {
                        continue;
                    }
                    let bp = BlockPos::new(wx, wy, wz);
                    let bh = splitmix64(
                        (wx as u64).wrapping_mul(31) ^ (wy as u64).wrapping_mul(131) ^ (wz as u64),
                    );
                    if r2 > 0.78 {
                        let st = if dy <= -5 {
                            floor_st
                        } else if bh.is_multiple_of(11) {
                            ore_st
                        } else if bh.is_multiple_of(6) {
                            accent_st
                        } else {
                            wall_st
                        };
                        b.set_block(level, ticks, bp, st, 2);
                    } else if dy <= -7 {
                        // Expansive floor / biome acid or purple soda lakes
                        let st = if let Some(pool) = pool_st
                            && h_r2 < 0.42
                            && dy <= -8
                        {
                            pool
                        } else if bh.is_multiple_of(9) {
                            accent_st
                        } else {
                            floor_st
                        };
                        b.set_block(level, ticks, bp, st, 2);
                        if carved_floor_y.is_none() && dy == -7 {
                            carved_floor_y = Some(wy);
                        }
                    } else {
                        b.set_block(level, ticks, bp, interior_st, 2);
                        if carved_floor_y.is_none() {
                            carved_floor_y = Some(wy - 1);
                        }
                    }
                }

                // Biome-specific stalagmites, pillars, Pewen/Thornwood trees, Candy arches, vents & lights
                if let Some(fy) = carved_floor_y
                    && h_r2 < 0.58
                {
                    if lx == 8 && lz == 8 {
                        floor_spots.push([wx, fy + 1, wz]);
                    }
                    if col_hash.is_multiple_of(23) && lx >= 2 && lx <= 13 && lz >= 2 && lz <= 13 {
                        match kind {
                            CaveBiomeKind::PrimordialCaves => {
                                // Pewen tree trunk + leafy canopy
                                if let (Some(log), Some(leaves)) = (pewen_log, pewen_pines) {
                                    let h_tree = 5 + ((col_hash >> 8) % 3) as i32;
                                    for ty in 1..=h_tree {
                                        b.set_block(
                                            level,
                                            ticks,
                                            BlockPos::new(wx, fy + ty, wz),
                                            log,
                                            2,
                                        );
                                    }
                                    for ox in -2i32..=2 {
                                        for oz in -2i32..=2 {
                                            if ox.abs() + oz.abs() <= 3 {
                                                b.set_block(
                                                    level,
                                                    ticks,
                                                    BlockPos::new(wx + ox, fy + h_tree, wz + oz),
                                                    leaves,
                                                    2,
                                                );
                                            }
                                            if ox.abs() <= 1 && oz.abs() <= 1 {
                                                b.set_block(
                                                    level,
                                                    ticks,
                                                    BlockPos::new(
                                                        wx + ox,
                                                        fy + h_tree + 1,
                                                        wz + oz,
                                                    ),
                                                    leaves,
                                                    2,
                                                );
                                            }
                                        }
                                    }
                                }
                            }
                            CaveBiomeKind::MagneticCaves => {
                                // Tall Azure or Scarlet Neodymium magnetic pillar
                                let p_st = if (col_hash >> 5).is_multiple_of(2) {
                                    scarlet_pillar.unwrap_or(pillar_st)
                                } else {
                                    pillar_st
                                };
                                for ty in 1..=5 {
                                    b.set_block(
                                        level,
                                        ticks,
                                        BlockPos::new(wx, fy + ty, wz),
                                        p_st,
                                        2,
                                    );
                                }
                                if let Some(lt) = light_st {
                                    b.set_block(level, ticks, BlockPos::new(wx, fy + 6, wz), lt, 2);
                                }
                            }
                            CaveBiomeKind::ForlornHollows => {
                                // Twisted Thornwood trunk + branches
                                if let Some(log) = thorn_log {
                                    for ty in 1..=5 {
                                        b.set_block(
                                            level,
                                            ticks,
                                            BlockPos::new(wx, fy + ty, wz),
                                            log,
                                            2,
                                        );
                                    }
                                    if let Some(br) = thorn_branch {
                                        b.set_block(
                                            level,
                                            ticks,
                                            BlockPos::new(wx + 1, fy + 4, wz),
                                            br,
                                            2,
                                        );
                                        b.set_block(
                                            level,
                                            ticks,
                                            BlockPos::new(wx - 1, fy + 5, wz),
                                            br,
                                            2,
                                        );
                                    }
                                }
                            }
                            CaveBiomeKind::CandyCavity => {
                                // Candy cane spire / wafer platform
                                for ty in 1..=4 {
                                    b.set_block(
                                        level,
                                        ticks,
                                        BlockPos::new(wx, fy + ty, wz),
                                        pillar_st,
                                        2,
                                    );
                                }
                                if let Some(wf) = wafer_st {
                                    b.set_block(
                                        level,
                                        ticks,
                                        BlockPos::new(wx + 1, fy + 4, wz),
                                        wf,
                                        2,
                                    );
                                }
                            }
                            _ => {
                                // Toxic bunker / Abyssal cathedral pillar
                                for ty in 1..=4 {
                                    b.set_block(
                                        level,
                                        ticks,
                                        BlockPos::new(wx, fy + ty, wz),
                                        pillar_st,
                                        2,
                                    );
                                }
                            }
                        }
                    } else if col_hash.is_multiple_of(13) {
                        if let Some(pr) = prop_st {
                            b.set_block(level, ticks, BlockPos::new(wx, fy + 1, wz), pr, 2);
                        }
                    } else if col_hash.is_multiple_of(19) {
                        if let Some(lt) = light_st {
                            b.set_block(level, ticks, BlockPos::new(wx, center_y + 7, wz), lt, 2);
                        }
                    }
                }
            }
        }

        // Signature centerpiece landmarks inside the center chunk of each 3×3 biome
        if is_center_chunk {
            let ox = center[0];
            let oz = center[2];
            match kind {
                CaveBiomeKind::AbyssalChasm => {
                    if let Some(altar) = altar_st {
                        b.set_block(level, ticks, BlockPos::new(ox, center_y - 6, oz), altar, 2);
                    }
                    if let Some(vent) = vent_st {
                        b.set_block(
                            level,
                            ticks,
                            BlockPos::new(ox - 3, center_y - 6, oz + 3),
                            vent,
                            2,
                        );
                        b.set_block(
                            level,
                            ticks,
                            BlockPos::new(ox + 3, center_y - 6, oz - 3),
                            vent,
                            2,
                        );
                    }
                }
                CaveBiomeKind::ToxicCaves => {
                    if let Some(vent) = vent_st {
                        b.set_block(
                            level,
                            ticks,
                            BlockPos::new(ox + 3, center_y - 6, oz - 2),
                            vent,
                            2,
                        );
                    }
                }
                CaveBiomeKind::PrimordialCaves => {
                    if let Some(egg) = egg_st {
                        b.set_block(
                            level,
                            ticks,
                            BlockPos::new(ox - 2, center_y - 6, oz + 2),
                            egg,
                            2,
                        );
                    }
                    if let Some(tegg) = t_egg_st {
                        b.set_block(
                            level,
                            ticks,
                            BlockPos::new(ox + 2, center_y - 6, oz - 2),
                            tegg,
                            2,
                        );
                    }
                }
                _ => {}
            }
        }
    });

    // Stamp authentic `.nbt` structures from `data/alexscaves/structure/*.nbt` inside the carved cavern.
    stamp_cave_biome_nbt_structures(game, key, kind, center, center_y, dcx, dcz);

    // Chunk-generation residents drawn 1:1 from the Java biome `spawners` (weight, min/max count).
    // Only the Abyssal Chasm cavern is flooded, so water spawners are drawn there alone.
    let flooded = kind == CaveBiomeKind::AbyssalChasm;
    let table: Vec<(&str, u32, u32, u32, bool)> = super::java_spawners::java_biome_spawners(kind)
        .iter()
        .copied()
        .filter(|e| flooded || !e.4)
        .collect();
    let total: u32 = table.iter().map(|e| e.1).sum();
    if total == 0 {
        return;
    }
    let chunk_idx = ((dcx + 1) * 3 + (dcz + 1)) as u64;
    let mut roll = splitmix64(
        game.level.seed as u64
            ^ (key.0 as u64).wrapping_mul(0x9E37_79B9)
            ^ (key.1 as u64).wrapping_mul(0x85EB_CA6B)
            ^ chunk_idx,
    );
    let mut pick = (roll % u64::from(total)) as u32;
    let mut chosen = table[0];
    for e in &table {
        if pick < e.1 {
            chosen = *e;
            break;
        }
        pick -= e.1;
    }
    roll = splitmix64(roll);
    let span = chosen.3.saturating_sub(chosen.2) + 1;
    let count = chosen.2 + (roll % u64::from(span)) as u32;
    let spawn_base = floor_spots
        .first()
        .copied()
        .unwrap_or([base_x + 8, center_y - 5, base_z + 8]);
    for i in 0..count {
        let a = i as f64 * 2.399;
        let sx = spawn_base[0] as f64 + 0.5 + a.cos() * (1.0 + i as f64 * 0.6);
        let sy = (spawn_base[1] + 1) as f64;
        let sz = spawn_base[2] as f64 + 0.5 + a.sin() * (1.0 + i as f64 * 0.6);
        let _ = game.spawn_alexs_mob_at(chosen.0, Vec3::new(sx, sy, sz), false);
    }

    // Centerpiece structure `spawn_overrides` read 1:1 from `data/alexscaves/worldgen/structure/*.json`:
    // `abyssal_ruins` (mine_guardian 1..=2), `gingerbread_town` (gingerbread_man 4..=4),
    // `licowitch_tower` (licowitch weight 70 / witch weight 30, 1..=1).
    if is_center_chunk {
        let sroll = splitmix64(roll ^ 0x517C_C1B7_2722_0A95);
        match kind {
            CaveBiomeKind::AbyssalChasm => {
                let n = 1 + (sroll % 2) as u32;
                for i in 0..n {
                    let _ = game.spawn_alexs_mob_at(
                        "alexscaves:mine_guardian",
                        Vec3::new(
                            center[0] as f64 + 0.5 + (i as f64) * 3.0,
                            (center_y - 4) as f64,
                            center[2] as f64 + 0.5,
                        ),
                        false,
                    );
                }
            }
            CaveBiomeKind::CandyCavity => {
                if sroll.is_multiple_of(2) {
                    // Gingerbread Town (`gingerbread_town.json`): Confection Oven + 4 Gingerbread Men.
                    if let Some(oven) = oven_st {
                        game.with_level(|b, level, ticks| {
                            b.set_block(
                                level,
                                ticks,
                                BlockPos::new(center[0], center_y - 6, center[2]),
                                oven,
                                2,
                            );
                        });
                    }
                    for i in 0..4 {
                        let a = i as f64 * std::f64::consts::FRAC_PI_2;
                        let _ = game.spawn_alexs_mob_at(
                            "alexscaves:gingerbread_man",
                            Vec3::new(
                                center[0] as f64 + 0.5 + a.cos() * 2.5,
                                (center_y - 5) as f64,
                                center[2] as f64 + 0.5 + a.sin() * 2.5,
                            ),
                            false,
                        );
                    }
                } else if (sroll % 100) < 70 {
                    // Licowitch Tower (`licowitch_tower.json`): 70% Licowitch.
                    let _ = game.spawn_alexs_mob_at(
                        "alexscaves:licowitch",
                        Vec3::new(
                            center[0] as f64 + 0.5,
                            (center_y - 5) as f64,
                            center[2] as f64 + 0.5,
                        ),
                        false,
                    );
                }
            }
            _ => {}
        }
    }
}
