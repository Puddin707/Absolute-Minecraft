//! Subterranean cave biome worldgen, deterministic biome locator (for `alexscaves:cave_map`),
//! and subterranean biome fog/atmosphere sampling for all 6 Alex's Caves biomes:
//! - Magnetic Caves (`alexscaves:magnetic_caves`)
//! - Primordial Caves (`alexscaves:primordial_caves`)
//! - Toxic Caves (`alexscaves:toxic_caves`)
//! - Abyssal Chasm (`alexscaves:abyssal_chasm`)
//! - Forlorn Hollows (`alexscaves:forlorn_hollows`)
//! - Candy Cavity (`alexscaves:candy_cavity`)

use super::*;
use horizon_core::position::BlockPos;

/// Size of one cave-biome region in chunks (`16x16` chunks = `256x256` blocks).
const REGION_CHUNKS: i32 = 16;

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

/// Deterministic pocket `(kind, (chunk_x, chunk_z), center_y)` for region `(rx, rz)`.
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
        CaveBiomeKind::MagneticCaves => -28 + (((h >> 24) % 18) as i32),
        CaveBiomeKind::PrimordialCaves => -22 + (((h >> 24) % 22) as i32),
        CaveBiomeKind::ToxicCaves => -38 + (((h >> 24) % 20) as i32),
        CaveBiomeKind::AbyssalChasm => -34 + (((h >> 24) % 18) as i32),
        CaveBiomeKind::ForlornHollows => -36 + (((h >> 24) % 20) as i32),
        CaveBiomeKind::CandyCavity => -20 + (((h >> 24) % 22) as i32),
    };
    (kind, (cx, cz), cy)
}

/// Finds the nearest deterministic Alex's Caves cave pocket to world coordinates `(x, z)`.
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
    best.map(|(_, k, pos)| (k, pos))
        .unwrap_or_else(|| {
            let (k, (pcx, pcz), cy) = region_cave_pocket(seed, base_rx, base_rz);
            (k, [pcx * 16 + 8, cy, pcz * 16 + 8])
        })
}

/// Samples subterranean cave biome fog influence (`(kind, blend_0_to_1)`) at `pos`.
pub(crate) fn cave_biome_at_pos(seed: i64, pos: [f64; 3]) -> Option<(CaveBiomeKind, f32)> {
    if pos[1] > 28.0 {
        return None;
    }
    let (kind, center) = nearest_cave_biome(seed, pos[0], pos[2], None);
    let dx = pos[0] - center[0] as f64;
    let dy = (pos[1] - center[1] as f64) * 1.4;
    let dz = pos[2] - center[2] as f64;
    let dist = (dx * dx + dy * dy + dz * dz).sqrt();
    if dist >= 34.0 {
        return None;
    }
    let blend = ((34.0 - dist) / 22.0).clamp(0.0, 1.0) as f32;
    Some((kind, blend))
}

/// Generates a rich subterranean Alex's Caves cavern pocket when `key` matches its region's pocket chunk.
pub(crate) fn generate_cave_biome_in_chunk(game: &mut Game<'_>, key: (i32, i32)) {
    if game.dim != Dim::Overworld || game.remote.is_some() {
        return;
    }
    let (cx, cz) = key;
    let rx = cx.div_euclid(REGION_CHUNKS);
    let rz = cz.div_euclid(REGION_CHUNKS);
    let (kind, pocket_chunk, cy) = region_cave_pocket(game.level.seed, rx, rz);
    if pocket_chunk != key {
        return;
    }

    let Some(air) = game.pack.assets.registry.default_state("minecraft:air") else {
        return;
    };
    let water = game.pack.assets.registry.default_state("minecraft:water");
    let block_of = |name: &str| game.pack.assets.registry.default_state(name);

    let (wall_id, floor_id, accent_id, pool_id, prop_id, light_id, mobs): (
        &str,
        &str,
        &str,
        Option<&str>,
        Option<&str>,
        Option<&str>,
        &[&str],
    ) = match kind {
        CaveBiomeKind::MagneticCaves => (
            "alexscaves:galena",
            "alexscaves:energized_galena_neutral",
            "alexscaves:azure_neodymium_node",
            None,
            Some("alexscaves:scarlet_neodymium_node"),
            Some("alexscaves:tesla_bulb"),
            &["alexscaves:teletor", "alexscaves:ferrouslime", "alexscaves:notor"],
        ),
        CaveBiomeKind::PrimordialCaves => (
            "alexscaves:limestone",
            "alexscaves:smooth_limestone",
            "alexscaves:amber_monolith",
            None,
            Some("alexscaves:curly_fern"),
            Some("alexscaves:ambersol"),
            &[
                "alexscaves:vallumraptor",
                "alexscaves:grottoceratops",
                "alexscaves:subterranodon",
            ],
        ),
        CaveBiomeKind::ToxicCaves => (
            "alexscaves:radrock",
            "alexscaves:acidic_radrock",
            "alexscaves:radrock_uranium_ore",
            Some("alexscaves:acid"),
            Some("alexscaves:waste_drum"),
            Some("alexscaves:sulfur_cluster"),
            &["alexscaves:gammaroach", "alexscaves:nucleeper", "alexscaves:raycat"],
        ),
        CaveBiomeKind::AbyssalChasm => (
            "alexscaves:abyssmarine",
            "alexscaves:muck",
            "alexscaves:abyssmarine_bricks",
            Some("minecraft:water"),
            Some("alexscaves:tube_worm"),
            Some("alexscaves:ping_pong_sponge"),
            &["alexscaves:deep_one", "alexscaves:lanternfish", "alexscaves:sea_pig"],
        ),
        CaveBiomeKind::ForlornHollows => (
            "alexscaves:guanostone",
            "alexscaves:coprolith",
            "alexscaves:peering_coprolith",
            None,
            Some("alexscaves:thornwood_log"),
            Some("alexscaves:thornwood_branch"),
            &[
                "alexscaves:underzealot",
                "alexscaves:corrodent",
                "alexscaves:gloomoth",
                "alexscaves:vesper",
            ],
        ),
        CaveBiomeKind::CandyCavity => (
            "alexscaves:block_of_chocolate",
            "alexscaves:block_of_frosted_chocolate",
            "alexscaves:gingerbread_bricks",
            Some("alexscaves:purple_soda"),
            Some("alexscaves:candy_cane_block"),
            Some("alexscaves:large_peppermint"),
            &[
                "alexscaves:gingerbread_man",
                "alexscaves:caramel_cube",
                "alexscaves:gummy_bear",
            ],
        ),
    };

    let Some(wall_st) = block_of(wall_id) else {
        return;
    };
    let floor_st = block_of(floor_id).unwrap_or(wall_st);
    let accent_st = block_of(accent_id).unwrap_or(wall_st);
    let pool_st = pool_id.and_then(&block_of);
    let prop_st = prop_id.and_then(&block_of);
    let light_st = light_id.and_then(&block_of);
    let altar_st = block_of("alexscaves:abyssal_altar");
    let vent_st = block_of("alexscaves:geothermal_vent");
    let egg_st = block_of("alexscaves:vallumraptor_egg");
    let interior_st = if kind == CaveBiomeKind::AbyssalChasm {
        water.unwrap_or(air)
    } else {
        air
    };

    let ox = cx * 16 + 8;
    let oz = cz * 16 + 8;
    let min_y = game.level_min_y() + 4;
    let center_y = cy.max(min_y + 6);

    game.with_level(|b, level, ticks| {
        for dx in -6i32..=6 {
            for dz in -6i32..=6 {
                for dy in -4i32..=6 {
                    let nx = dx as f32 / 6.2;
                    let ny = dy as f32 / 5.2;
                    let nz = dz as f32 / 6.2;
                    let r2 = nx * nx + ny * ny + nz * nz;
                    if r2 > 1.08 {
                        continue;
                    }
                    let bp = BlockPos::new(ox + dx, center_y + dy, oz + dz);
                    let hash = splitmix64(
                        ((ox + dx) as u64).wrapping_mul(31)
                            ^ ((center_y + dy) as u64).wrapping_mul(131)
                            ^ ((oz + dz) as u64),
                    );
                    if r2 > 0.72 {
                        let st = if dy <= -2 {
                            floor_st
                        } else if hash.is_multiple_of(5) {
                            accent_st
                        } else {
                            wall_st
                        };
                        b.set_block(level, ticks, bp, st, 2);
                    } else if dy == -3 {
                        let st = if let Some(pool) = pool_st
                            && dx.abs() <= 2
                            && dz.abs() <= 2
                        {
                            pool
                        } else if hash.is_multiple_of(7) {
                            accent_st
                        } else {
                            floor_st
                        };
                        b.set_block(level, ticks, bp, st, 2);
                    } else {
                        b.set_block(level, ticks, bp, interior_st, 2);
                    }
                }
            }
        }

        // Signature props, ceiling light & centerpiece inside the cavern
        if let Some(lt) = light_st {
            b.set_block(level, ticks, BlockPos::new(ox, center_y + 3, oz), lt, 2);
            b.set_block(level, ticks, BlockPos::new(ox + 2, center_y + 2, oz - 2), lt, 2);
        }
        if let Some(pr) = prop_st {
            b.set_block(level, ticks, BlockPos::new(ox + 3, center_y - 2, oz + 2), pr, 2);
            b.set_block(level, ticks, BlockPos::new(ox - 3, center_y - 2, oz - 2), pr, 2);
        }
        match kind {
            CaveBiomeKind::AbyssalChasm => {
                if let Some(altar) = altar_st {
                    b.set_block(level, ticks, BlockPos::new(ox, center_y - 2, oz), altar, 2);
                }
                if let Some(vent) = vent_st {
                    b.set_block(level, ticks, BlockPos::new(ox - 2, center_y - 2, oz + 3), vent, 2);
                }
            }
            CaveBiomeKind::ToxicCaves => {
                if let Some(vent) = vent_st {
                    b.set_block(level, ticks, BlockPos::new(ox + 3, center_y - 2, oz - 1), vent, 2);
                }
            }
            CaveBiomeKind::PrimordialCaves => {
                if let Some(egg) = egg_st {
                    b.set_block(level, ticks, BlockPos::new(ox - 2, center_y - 2, oz + 2), egg, 2);
                }
            }
            _ => {}
        }
    });

    // Spawn 2-3 signature biome residents inside the newly carved cavern
    for (idx, mob_id) in mobs.iter().take(3).enumerate() {
        let sx = ox as f64 + (idx as f64 - 1.0) * 2.2;
        let sy = (center_y - 1) as f64;
        let sz = oz as f64 + if idx % 2 == 0 { 1.5 } else { -1.5 };
        let _ = game.spawn_alexs_mob_at(mob_id, Vec3::new(sx, sy, sz), false);
    }
}
