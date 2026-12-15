//! 3D models, textures, dimensions & animations for all 20 Relics (`relics:*`) entities
//! (projectiles, orbs, shockwaves, essences, and thrown bottles).

use super::{Poses, State, add_box};
use crate::mobs::{Mob, Part};
use std::collections::HashMap;
use std::sync::{Arc, OnceLock};

struct RelBox {
    pos: [f32; 3],
    size: [f32; 3],
}

fn build_relics_part(boxes: &[RelBox], pivot_y: f32) -> Part {
    let mut polys = Vec::new();
    for b in boxes {
        add_box(
            &mut polys,
            [16.0, 16.0],
            b.pos,
            b.size,
            [0.0, 0.0],
            0.0,
            false,
        );
    }
    Part {
        name: "root".to_owned(),
        pose: [0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 1.0, 1.0, 1.0],
        polygons: Vec::new(),
        children: vec![Part {
            name: "body".to_owned(),
            pose: [0.0, pivot_y, 0.0, 0.0, 0.0, 0.0, 1.0, 1.0, 1.0],
            polygons: polys,
            children: Vec::new(),
        }],
    }
}

pub fn is_relics_citadel_type(id: &str) -> bool {
    matches!(
        id,
        "relics:constellation_star"
            | "relics:death_essence"
            | "relics:electric_spark"
            | "relics:falling_star"
            | "relics:falling_star_shockwave"
            | "relics:ghostly_fog"
            | "relics:glitchy_illusion"
            | "relics:golden_tooth"
            | "relics:kinetic_electricity"
            | "relics:leaves_block"
            | "relics:life_essence"
            | "relics:reflective_orb"
            | "relics:relic_experience_orb"
            | "relics:roller_spark"
            | "relics:self_sacrifice_projectile"
            | "relics:shadow_glaive"
            | "relics:shockwave_block"
            | "relics:spore"
            | "relics:springy_boot_shockwave"
            | "relics:thrown_relic_experience_bottle"
    )
}

pub fn override_dimensions_relics(id: &str) -> Option<(f64, f64, f64)> {
    match id {
        "relics:falling_star_shockwave"
        | "relics:springy_boot_shockwave"
        | "relics:ghostly_fog" => Some((1.0, 0.25, 0.12)),
        "relics:leaves_block" | "relics:shockwave_block" => Some((0.98, 0.98, 0.5)),
        id if is_relics_citadel_type(id) => Some((0.45, 0.45, 0.22)),
        _ => None,
    }
}

pub fn model(id: &str) -> Option<Arc<Part>> {
    static CACHE: OnceLock<HashMap<&'static str, Arc<Part>>> = OnceLock::new();
    let map = CACHE.get_or_init(|| {
        let mut m: HashMap<&'static str, Arc<Part>> = HashMap::new();
        let orb = Arc::new(build_relics_part(
            &[RelBox {
                pos: [-3.0, -3.0, -3.0],
                size: [6.0, 6.0, 6.0],
            }],
            21.0,
        ));
        let star = Arc::new(build_relics_part(
            &[
                RelBox {
                    pos: [-4.0, -1.0, -1.0],
                    size: [8.0, 2.0, 2.0],
                },
                RelBox {
                    pos: [-1.0, -4.0, -1.0],
                    size: [2.0, 8.0, 2.0],
                },
                RelBox {
                    pos: [-1.0, -1.0, -4.0],
                    size: [2.0, 2.0, 8.0],
                },
            ],
            20.0,
        ));
        let disc = Arc::new(build_relics_part(
            &[RelBox {
                pos: [-5.0, -0.5, -5.0],
                size: [10.0, 1.0, 10.0],
            }],
            21.0,
        ));
        let ring = Arc::new(build_relics_part(
            &[RelBox {
                pos: [-8.0, 0.0, -8.0],
                size: [16.0, 2.0, 16.0],
            }],
            22.0,
        ));
        let block = Arc::new(build_relics_part(
            &[RelBox {
                pos: [-8.0, -8.0, -8.0],
                size: [16.0, 16.0, 16.0],
            }],
            16.0,
        ));
        let illusion = Arc::new(build_relics_part(
            &[
                RelBox {
                    pos: [-4.0, -12.0, -2.0],
                    size: [8.0, 12.0, 4.0],
                },
                RelBox {
                    pos: [-4.0, -20.0, -4.0],
                    size: [8.0, 8.0, 8.0],
                },
            ],
            24.0,
        ));
        m.insert("relics:constellation_star", star.clone());
        m.insert("relics:death_essence", orb.clone());
        m.insert("relics:electric_spark", star.clone());
        m.insert("relics:falling_star", star);
        m.insert("relics:falling_star_shockwave", ring.clone());
        m.insert("relics:ghostly_fog", ring.clone());
        m.insert("relics:glitchy_illusion", illusion);
        m.insert("relics:golden_tooth", orb.clone());
        m.insert("relics:kinetic_electricity", orb.clone());
        m.insert("relics:leaves_block", block.clone());
        m.insert("relics:life_essence", orb.clone());
        m.insert("relics:reflective_orb", orb.clone());
        m.insert("relics:relic_experience_orb", orb.clone());
        m.insert("relics:roller_spark", orb.clone());
        m.insert("relics:self_sacrifice_projectile", orb.clone());
        m.insert("relics:shadow_glaive", disc);
        m.insert("relics:shockwave_block", block);
        m.insert("relics:spore", orb.clone());
        m.insert("relics:springy_boot_shockwave", ring);
        m.insert("relics:thrown_relic_experience_bottle", orb);
        m
    });
    map.get(id).cloned()
}

pub fn body(m: &Mob) -> Option<(&'static str, &'static str)> {
    match m.kind.id.as_str() {
        "relics:constellation_star" => Some((
            "relics:constellation_star",
            "relics:abilities/midnight_mantle/constellation",
        )),
        "relics:death_essence" => Some(("relics:death_essence", "relics:item/midnight_robe")),
        "relics:electric_spark" => Some((
            "relics:electric_spark",
            "relics:abilities/jellyfish_necklace/shock_enabled",
        )),
        "relics:falling_star" => Some((
            "relics:falling_star",
            "relics:abilities/midnight_mantle/constellation",
        )),
        "relics:falling_star_shockwave" => Some((
            "relics:falling_star_shockwave",
            "relics:abilities/midnight_mantle/starfall",
        )),
        "relics:ghostly_fog" => Some((
            "relics:ghostly_fog",
            "relics:abilities/ghostly_mantle/fog_enabled",
        )),
        "relics:glitchy_illusion" => Some((
            "relics:glitchy_illusion",
            "relics:abilities/glitchy_mantle/illusion_enabled",
        )),
        "relics:golden_tooth" => Some(("relics:golden_tooth", "relics:item/golden_tooth")),
        "relics:kinetic_electricity" => Some((
            "relics:kinetic_electricity",
            "relics:abilities/jellyfish_necklace/shock_enabled",
        )),
        "relics:leaves_block" => Some(("relics:leaves_block", "relics:item/leafy_mantle")),
        "relics:life_essence" => Some((
            "relics:life_essence",
            "relics:abilities/jellyfish_necklace/regeneration",
        )),
        "relics:reflective_orb" => Some((
            "relics:reflective_orb",
            "relics:abilities/experience_disperser/dispersion",
        )),
        "relics:relic_experience_orb" => Some((
            "relics:relic_experience_orb",
            "relics:item/experience_disperser",
        )),
        "relics:roller_spark" => Some(("relics:roller_spark", "relics:item/roller_skates")),
        "relics:self_sacrifice_projectile" => Some((
            "relics:self_sacrifice_projectile",
            "relics:item/midnight_robe",
        )),
        "relics:shadow_glaive" => Some(("relics:shadow_glaive", "relics:item/shadow_glaive")),
        "relics:shockwave_block" => Some(("relics:shockwave_block", "relics:item/springy_boot")),
        "relics:spore" => Some(("relics:spore", "relics:item/spore_sack")),
        "relics:springy_boot_shockwave" => {
            Some(("relics:springy_boot_shockwave", "relics:item/springy_boot"))
        }
        "relics:thrown_relic_experience_bottle" => Some((
            "relics:thrown_relic_experience_bottle",
            "relics:item/relic_experience_bottle",
        )),
        _ => None,
    }
}

pub fn setup_anim(m: &Mob, s: &State, p: &mut Poses) -> bool {
    if !is_relics_citadel_type(&m.kind.id) {
        return false;
    }
    let body = p.get("body");
    body[4] = s.age * 0.18;
    body[1] += (s.age * 0.15).sin() * 1.2;
    true
}
