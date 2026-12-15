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
use horizon_core::position::BlockPos;

/// Size of one cave-biome region in chunks (`16×16` chunks = `256×256` blocks).
const REGION_CHUNKS: i32 = 16;
/// Half-span of each multi-chunk cave biome cavern in chunks (`-1..=1` -> `3×3` chunks = `48×48` blocks).
const CAVERN_CHUNK_RADIUS: i32 = 1;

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

/// Carves this chunk's slice of a seamless multi-chunk (`3×3` chunks = `48×48` blocks) Alex's Caves
/// subterranean biome cavern complete with stalactites/stalagmites, biome trees, fluid lakes,
/// ore veins, landmark structures, and diverse resident packs.
pub(crate) fn generate_cave_biome_in_chunk(game: &mut Game<'_>, key: (i32, i32)) {
    if game.dim != Dim::Overworld || game.remote.is_some() {
        return;
    }
    let Some((kind, center, (dcx, dcz))) = overlapping_cave_biome(game.level.seed, key) else {
        return;
    };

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
