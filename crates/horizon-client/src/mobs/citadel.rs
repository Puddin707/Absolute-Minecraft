//! Citadel-compatible custom entity model & animation runtime for Alex's Mobs
//! (`AdvancedEntityModel` / `AdvancedModelBox`), baking Mojang-format `Part` trees
//! directly into Horizon's mob renderer without Java/Citadel dependencies.

use super::{
    Mob, Part, Polygon,
    anim::{Poses, State},
};
use horizon_core::geometry::{Aabb, Vec3};
use std::collections::HashMap;
use std::f32::consts::{FRAC_PI_6, PI};
use std::sync::{Arc, Mutex, OnceLock, RwLock};

#[path = "citadel/alexscaves_ai.rs"]
pub mod alexscaves_ai;
#[path = "citadel/alexscaves_anims.rs"]
pub mod alexscaves_anims;
#[path = "citadel/alexscaves_models.rs"]
pub mod alexscaves_models;
#[path = "citadel/alexsmobs_ai.rs"]
pub mod alexsmobs_ai;
#[path = "citadel/alexsmobs_anims.rs"]
pub mod alexsmobs_anims;
#[path = "citadel/astemir.rs"]
pub mod astemir;
#[path = "citadel/dawnera_ai.rs"]
pub mod dawnera_ai;
#[path = "citadel/iceandfire_ai.rs"]
pub mod iceandfire_ai;
#[path = "citadel/iceandfire_models.rs"]
pub mod iceandfire_models;
#[path = "citadel/java_entity_facts.rs"]
pub mod java_entity_facts;
#[path = "citadel/pack1_ai.rs"]
pub mod pack1_ai;
#[path = "citadel/pack1_models.rs"]
pub mod pack1_models;
#[path = "citadel/pack2_geo.rs"]
pub mod pack2_geo;
#[path = "citadel/pack2_models.rs"]
pub mod pack2_models;
#[path = "citadel/pack3_models.rs"]
pub mod pack3_models;
#[path = "citadel/relics_models.rs"]
pub mod relics_models;
pub use pack1_models::{build_frontier_cap, pose_extra_armor_parts, setup_hand_bald_eagle};

/// Keyframe animation active on a Grizzly Bear (`EntityGrizzlyBear.ANIMATION_*`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum BearAnim {
    #[default]
    None,
    Maul,
    SwipeR,
    SwipeL,
    Sniff,
}

impl BearAnim {
    pub const fn as_i32(self) -> i32 {
        match self {
            Self::None => 0,
            Self::Maul => 1,
            Self::SwipeR => 2,
            Self::SwipeL => 3,
            Self::Sniff => 4,
        }
    }

    pub const fn from_i32(v: i32) -> Self {
        match v {
            1 => Self::Maul,
            2 => Self::SwipeR,
            3 => Self::SwipeL,
            4 => Self::Sniff,
            _ => Self::None,
        }
    }
}

/// Shared per-mob animation progress synced from gameplay ticks (`0.0..=10.0` / `0.0..=5.0`).
/// Keeps `prev_*` snapshots so render frames interpolate smoothly with `partialTick` (`s.partial`).
#[derive(Clone, Copy, Debug, Default)]
pub struct AnimProgress {
    pub prev_sit: f32,
    pub sit: f32,
    pub prev_stand: f32,
    pub stand: f32,
    pub prev_fly: f32,
    pub fly: f32,
    pub prev_attack: f32,
    pub attack: f32,
    pub eating: bool,
    pub honey: bool,
    pub snowy: bool,
    pub freddy: bool,
    pub meep: bool,
    pub bear_anim: BearAnim,
    /// Integer tick of the active Citadel `IAnimatedEntity` animation (`getAnimationTick`).
    pub bear_anim_tick: i32,
    // Pack 1 animation & render states:
    pub prev_curl: f32,
    pub curl: f32,
    pub rattling: bool,
    pub tongue_ticks: i32,
    pub bite_tick: i32,
    pub in_nether: bool,
    pub prev_beg: f32,
    pub beg: f32,
    pub prev_wash: f32,
    pub wash: f32,
    pub carpet_color: i32,
    pub dark_eyes: bool,
    pub is_rigby: bool,
    pub prev_tackle: f32,
    pub tackle: f32,
    pub prev_swoop: f32,
    pub swoop: f32,
    pub prev_flap: f32,
    pub flap: f32,
    pub prev_bird_pitch: f32,
    pub bird_pitch: f32,
    pub has_cap: bool,
    pub is_launched: bool,
    pub prev_sleep: f32,
    pub sleep: f32,
    pub prev_jump: f32,
    pub jump: f32,
    pub prev_rebound: f32,
    pub rebound: f32,
    pub prev_dance: f32,
    pub dance: f32,
    pub has_maracas: bool,
    pub headless: bool,
    pub wing_flap: i32,
    pub prev_crest: f32,
    pub crest: f32,
    pub feed_time: i32,
    pub sing_time: i32,
    pub is_shiny: bool,
    pub prev_squish: f32,
    pub squish: f32,
    pub depressurized: bool,
    pub blobfish_scale: f32,
    pub prev_shoot: f32,
    pub shoot: f32,
    pub blood_level: i32,
    pub sick: bool,
    pub from_fly: bool,
    pub buried: bool,
    pub prev_swim: f32,
    pub swim: f32,
}

impl AnimProgress {
    /// Snapshots current values into `prev_*` at the start of every 20Hz gameplay tick
    /// (mirrors Citadel/Alex's Mobs `prevSitProgress = sitProgress`, etc.).
    #[inline]
    pub fn begin_tick(&mut self) {
        self.prev_sit = self.sit;
        self.prev_stand = self.stand;
        self.prev_fly = self.fly;
        self.prev_swim = self.swim;
        self.prev_attack = self.attack;
        self.prev_curl = self.curl;
        self.prev_beg = self.beg;
        self.prev_wash = self.wash;
        self.prev_tackle = self.tackle;
        self.prev_swoop = self.swoop;
        self.prev_flap = self.flap;
        self.prev_bird_pitch = self.bird_pitch;
        self.prev_sleep = self.sleep;
        self.prev_jump = self.jump;
        self.prev_rebound = self.rebound;
        self.prev_dance = self.dance;
        self.prev_crest = self.crest;
        self.prev_squish = self.squish;
        self.prev_shoot = self.shoot;
    }
}

static ANIM_STATE: OnceLock<Mutex<HashMap<u32, AnimProgress>>> = OnceLock::new();

/// How a single virtual sub-hitbox transforms relative to its parent `Mob`
/// (matching `ec_ad` `SimplePart` / `alexsmobs` `PartEntity`).
#[derive(Clone, Copy, Debug)]
pub struct PartBoxSpec {
    pub name: &'static str,
    /// Base `(width, height)` before `model_scale` (`EntityDimensions.scalable(w, h)`).
    pub base_size: [f32; 2],
    /// Local `(offset_x, offset_y, offset_z)` relative to parent feet in blocks.
    /// Positive `z` is forward along parent facing (`body_yaw` or `yaw`).
    pub offset: [f64; 3],
    /// True when parent pitch (`m.head_pitch`) tilts the offset (`shouldSyncPartsWithXRot`).
    pub use_x_rot: bool,
    /// True = rotate by `m.body_yaw` (`SimplePart`), false = rotate by `m.yaw`.
    pub use_body_yaw: bool,
    /// Damage multiplier forwarded to parent (`1.0` default).
    pub damage_multiplier: f32,
    /// Whether crosshair raycasts & projectiles can strike this part (`false` for collision-only).
    pub pickable: bool,
    /// Whether entity pushing / collision considers this part.
    pub collidable: bool,
    /// Optional per-mob dynamic local offset `(dx, dy, dz)` (e.g. `isBuried()` -> `[0.0, -1.0, 0.0]`).
    pub dynamic_offset: Option<fn(&Mob) -> [f64; 3]>,
    /// Optional per-mob scale override (`None` = `m.model_scale()`).
    pub scale_override: Option<fn(&Mob) -> f32>,
}

/// Complete multipart hitbox definition for an entity ID.
#[derive(Clone, Debug)]
pub enum MultipartHitboxSpec {
    /// Declarative list of rigid/dynamic `SimplePart`-style boxes.
    Parts(Vec<PartBoxSpec>),
    /// Custom evaluator for ring-buffer / parametric multi-part mobs.
    Custom(fn(&Mob, &mut Vec<ResolvedPartHitbox>)),
}

#[derive(Clone, Debug)]
pub struct ResolvedPartHitbox {
    pub index: usize,
    pub name: &'static str,
    pub bounds: Aabb,
    pub damage_multiplier: f32,
    pub pickable: bool,
    pub collidable: bool,
}

/// Exact Java `SimplePart.tick(dx, dy, dz)` transform into a world-space [`Aabb`].
pub fn resolve_part_box(m: &Mob, index: usize, spec: &PartBoxSpec) -> ResolvedPartHitbox {
    let scale = spec
        .scale_override
        .map_or_else(|| m.model_scale(), |f| f(m));
    let [dx, dy, dz] = spec.dynamic_offset.map_or([0.0; 3], |f| f(m));
    let ox = (spec.offset[0] + dx) * f64::from(scale);
    let oy = (spec.offset[1] + dy) * f64::from(scale);
    let oz = (spec.offset[2] + dz) * f64::from(scale);
    let x_rot = if spec.use_x_rot {
        f64::from(m.head_pitch.to_radians())
    } else {
        0.0
    };
    let y_deg = if spec.use_body_yaw { m.body_yaw } else { m.yaw };
    let y_rot = f64::from((-y_deg).to_radians());
    let (sx, cx) = x_rot.sin_cos();
    let (x1, y1, z1) = (ox, oy * cx - oz * sx, oz * cx + oy * sx);
    let (sy, cy) = y_rot.sin_cos();
    let (rx, ry, rz) = (x1 * cy + z1 * sy, y1, z1 * cy - x1 * sy);
    let px = m.position.x + rx;
    let py = m.position.y + ry;
    let pz = m.position.z + rz;
    let half_w = f64::from(spec.base_size[0] * scale) * 0.5;
    let h = f64::from(spec.base_size[1] * scale);
    let bounds = Aabb::new(
        Vec3::new(px - half_w, py, pz - half_w),
        Vec3::new(px + half_w, py + h, pz + half_w),
    );
    ResolvedPartHitbox {
        index,
        name: spec.name,
        bounds,
        damage_multiplier: spec.damage_multiplier,
        pickable: spec.pickable,
        collidable: spec.collidable,
    }
}

/// Per-mod Citadel entity hooks registered at startup without modifying `citadel.rs`.
#[derive(Clone, Default)]
pub struct CitadelEntityEntry {
    pub dimensions: Option<(f64, f64, f64)>,
    pub standing_override: Option<fn(&Mob) -> Option<(f32, f32, f32)>>,
    pub anim_progress_fallback: Option<fn(&Mob) -> AnimProgress>,
    pub body: Option<fn(&Mob) -> Option<(&'static str, &'static str)>>,
    pub layers: Option<fn(&Mob) -> Vec<super::render::Layer>>,
    pub setup_anim: Option<fn(&Mob, &State, &mut Poses)>,
    pub register_goals: Option<fn(&mut Mob)>,
    pub ai_step: Option<fn(&mut Mob, &super::MobWorld, &mut Vec<super::MobEvent>)>,
    pub multipart: Option<MultipartHitboxSpec>,
}

#[derive(Clone)]
struct CitadelModelSlot {
    builder: fn() -> Arc<Part>,
    cached: Option<Arc<Part>>,
}

#[derive(Clone)]
struct CitadelRegistry {
    entities: HashMap<String, CitadelEntityEntry>,
    models: HashMap<String, CitadelModelSlot>,
    multipart: HashMap<String, MultipartHitboxSpec>,
}

fn simple_part(name: &'static str, base_size: [f32; 2], offset: [f64; 3]) -> PartBoxSpec {
    PartBoxSpec {
        name,
        base_size,
        offset,
        use_x_rot: false,
        use_body_yaw: true,
        damage_multiplier: 1.0,
        pickable: true,
        collidable: true,
        dynamic_offset: None,
        scale_override: None,
    }
}

fn lushsaur_buried_offset(m: &Mob) -> [f64; 3] {
    if anim_progress(m).buried {
        [0.0, -1.0, 0.0]
    } else {
        [0.0; 3]
    }
}

fn coralosaur_buried_offset(m: &Mob) -> [f64; 3] {
    if anim_progress(m).buried {
        [0.0, -2.0, 0.0]
    } else {
        [0.0; 3]
    }
}

fn builtin_multipart_hitboxes() -> HashMap<String, MultipartHitboxSpec> {
    let mut map = HashMap::new();
    map.insert(
        "ec_ad:lushsaur".to_owned(),
        MultipartHitboxSpec::Parts(vec![
            PartBoxSpec {
                dynamic_offset: Some(lushsaur_buried_offset),
                ..simple_part("head", [1.5, 1.2], [0.0, 1.0, 2.5])
            },
            PartBoxSpec {
                dynamic_offset: Some(lushsaur_buried_offset),
                ..simple_part("tail", [1.5, 1.2], [0.0, 1.0, -2.5])
            },
        ]),
    );
    map.insert(
        "ec_ad:therimoss".to_owned(),
        MultipartHitboxSpec::Parts(vec![
            simple_part("neck1", [1.0, 2.0], [0.0, 2.5, f64::from(1.8_f32)]),
            simple_part("neck2", [1.0, 1.0], [0.0, 4.5, 2.5]),
        ]),
    );
    map.insert(
        "ec_ad:obsidiceratops".to_owned(),
        MultipartHitboxSpec::Parts(vec![
            simple_part("head", [1.5, 1.2], [0.0, 1.5, 2.5]),
            simple_part("tail", [1.5, 1.2], [0.0, 1.0, -2.5]),
        ]),
    );
    map.insert(
        "ec_ad:sculksaur".to_owned(),
        MultipartHitboxSpec::Parts(vec![
            simple_part(
                "neck1",
                [2.0, 2.5],
                [0.0, f64::from(2.1_f32), f64::from(2.2_f32)],
            ),
            simple_part("neck2", [2.0, 2.0], [0.0, 3.5, f64::from(4.1_f32)]),
            simple_part("tail1", [1.5, 2.0], [0.0, 2.0, f64::from(-2.2_f32)]),
            simple_part("tail2", [1.0, 1.0], [0.0, 2.5, f64::from(-3.9_f32)]),
        ]),
    );
    let coralosaur_part = |name: &'static str, z: f64| PartBoxSpec {
        use_x_rot: true,
        dynamic_offset: Some(coralosaur_buried_offset),
        ..simple_part(name, [2.0, 2.0], [0.0, 0.0, z])
    };
    map.insert(
        "ec_ad:coralosaur".to_owned(),
        MultipartHitboxSpec::Parts(vec![
            coralosaur_part("head0", 2.0),
            coralosaur_part("head1", 4.0),
            coralosaur_part("head2", 6.0),
            coralosaur_part("tail0", -2.0),
            coralosaur_part("tail1", -4.0),
            coralosaur_part("tail2", -6.0),
            coralosaur_part("tail3", -8.0),
        ]),
    );
    map
}

impl CitadelRegistry {
    fn seeded() -> Self {
        Self {
            entities: HashMap::new(),
            models: HashMap::new(),
            multipart: builtin_multipart_hitboxes(),
        }
    }
}

static CITADEL_REGISTRY: OnceLock<RwLock<CitadelRegistry>> = OnceLock::new();

#[cfg(test)]
thread_local! {
    static TEST_CITADEL: std::cell::RefCell<Option<CitadelRegistry>> =
        const { std::cell::RefCell::new(None) };
}

fn registry_store() -> &'static RwLock<CitadelRegistry> {
    CITADEL_REGISTRY.get_or_init(|| RwLock::new(CitadelRegistry::seeded()))
}

fn read_registry<R>(f: impl FnOnce(&CitadelRegistry) -> R) -> R {
    #[cfg(test)]
    {
        let mut f = Some(f);
        if let Some(out) =
            TEST_CITADEL.with(|cell| cell.borrow().as_ref().map(|reg| (f.take().unwrap())(reg)))
        {
            return out;
        }
        let guard = registry_store().read().unwrap();
        (f.unwrap())(&guard)
    }
    #[cfg(not(test))]
    {
        let guard = registry_store().read().unwrap();
        f(&guard)
    }
}

fn write_registry<R>(f: impl FnOnce(&mut CitadelRegistry) -> R) -> R {
    #[cfg(test)]
    {
        let mut f = Some(f);
        if let Some(out) = TEST_CITADEL.with(|cell| {
            cell.borrow_mut()
                .as_mut()
                .map(|reg| (f.take().unwrap())(reg))
        }) {
            return out;
        }
        let mut guard = registry_store().write().unwrap();
        (f.unwrap())(&mut guard)
    }
    #[cfg(not(test))]
    {
        let mut guard = registry_store().write().unwrap();
        f(&mut guard)
    }
}

/// Register a multipart hitbox spec for an entity ID (e.g. `"alexsmobs:cachalot_whale"`).
pub fn register_multipart_hitbox(id: &'static str, spec: MultipartHitboxSpec) {
    write_registry(|reg| {
        reg.multipart.insert(id.to_owned(), spec);
    });
}

/// Whether `id` has a registered [`MultipartHitboxSpec`].
pub fn has_multipart_hitbox(id: &str) -> bool {
    read_registry(|reg| reg.multipart.contains_key(id))
}

/// Resolve all virtual sub-hitboxes of `m` into `out` (reusing `out`'s buffer).
pub fn multipart_hitboxes_into(m: &Mob, out: &mut Vec<ResolvedPartHitbox>) {
    out.clear();
    let spec = read_registry(|reg| reg.multipart.get(&m.kind.id).cloned());
    if let Some(spec) = spec {
        match spec {
            MultipartHitboxSpec::Parts(parts) => {
                out.reserve(parts.len());
                for (index, part) in parts.iter().enumerate() {
                    out.push(resolve_part_box(m, index, part));
                }
            }
            MultipartHitboxSpec::Custom(eval) => eval(m, out),
        }
    }
}

/// Resolve all virtual sub-hitboxes of `m`.
pub fn multipart_hitboxes(m: &Mob) -> Vec<ResolvedPartHitbox> {
    let mut out = Vec::new();
    multipart_hitboxes_into(m, &mut out);
    out
}

/// Raycast against `m.bounds()` and all `pickable` multipart sub-hitboxes of `m`,
/// returning `(hit_t, Option<part_index>)` for the closest intersection.
pub fn raycast_mob_with_parts(
    m: &Mob,
    eye: [f64; 3],
    dir: [f64; 3],
    reach: f64,
    ray_box_fn: fn([f64; 3], [f64; 3], f64, Aabb) -> Option<f64>,
) -> Option<(f64, Option<usize>)> {
    let mut best = ray_box_fn(eye, dir, reach, m.bounds()).map(|t| (t, None));
    let mut parts = Vec::new();
    multipart_hitboxes_into(m, &mut parts);
    for part in parts {
        if !part.pickable {
            continue;
        }
        if let Some(t) = ray_box_fn(eye, dir, reach, part.bounds)
            && best.is_none_or(|(cur, _)| t < cur)
        {
            best = Some((t, Some(part.index)));
        }
    }
    best
}

/// Damage multiplier for a multipart hit (`1.0` when `part_index` is `None` or out of range).
pub fn part_damage_multiplier(m: &Mob, part_index: Option<usize>) -> f32 {
    let Some(idx) = part_index else {
        return 1.0;
    };
    multipart_hitboxes(m)
        .into_iter()
        .find(|p| p.index == idx)
        .map_or(1.0, |p| p.damage_multiplier)
}

/// Register per-mod Citadel entity behavior, dimensions, animations, AI, and optional multipart boxes.
pub fn register_citadel_entity(id: &'static str, entry: CitadelEntityEntry) {
    write_registry(|reg| {
        if let Some(multipart) = &entry.multipart {
            reg.multipart.insert(id.to_owned(), multipart.clone());
        }
        reg.entities.insert(id.to_owned(), entry);
    });
}

/// Register a lazy Citadel model builder under `key` (e.g. `"ec_ad:archie"`).
pub fn register_citadel_model(key: &'static str, builder: fn() -> Arc<Part>) {
    write_registry(|reg| {
        reg.models.insert(
            key.to_owned(),
            CitadelModelSlot {
                builder,
                cached: None,
            },
        );
    });
}

/// Run `with` under an isolated thread-local Citadel/multipart registry seeded with built-in dinos.
#[cfg(test)]
pub fn with_test_citadel<T>(with: impl FnOnce() -> T) -> T {
    struct Guard(Option<CitadelRegistry>);
    impl Drop for Guard {
        fn drop(&mut self) {
            TEST_CITADEL.with(|cell| {
                *cell.borrow_mut() = self.0.take();
            });
        }
    }
    let prev = TEST_CITADEL.with(|cell| cell.borrow_mut().replace(CitadelRegistry::seeded()));
    let _guard = Guard(prev);
    with()
}

/// Run `with` under an isolated thread-local multipart hitbox registry seeded with built-in dinos.
#[cfg(test)]
pub fn with_test_multipart_hitboxes<T>(with: impl FnOnce() -> T) -> T {
    with_test_citadel(with)
}

/// Built-in Citadel/Alex's Mobs entity types natively supported as first-class Horizon species.
pub fn is_citadel_type(id: &str) -> bool {
    if read_registry(|reg| reg.entities.contains_key(id)) {
        return true;
    }
    if id.starts_with("dawnera:") {
        return true;
    }
    matches!(
        id,
        "alexsmobs:grizzly_bear"
            | "alexsmobs:roadrunner"
            | "alexsmobs:crow"
            | "ec_ad:lushsaur"
            | "ec_ad:therimoss"
            | "ec_ad:obsidiceratops"
            | "ec_ad:sculkraptor"
            | "ec_ad:sculksaur"
            | "ec_ad:coralosaur"
            | "ec_ad:chorusoatl"
            | "ec_ad:archie"
            | "ec_ad:sculkraptor_nest"
            | "ec_ad:guardian_minion"
            | "ec_ad:chorusoatl_spit"
            | "ec_ad:pus_tipped_arrow"
            | "ec_ad:sculkraptor_spit"
            | "artifacts:mimic"
    ) || pack1_models::is_pack1_citadel_type(id)
        || pack2_geo::is_pack2_citadel_type(id)
        || pack3_models::is_pack3_citadel_type(id)
        || alexscaves_models::is_alexscaves_citadel_type(id)
        || relics_models::is_relics_citadel_type(id)
        || iceandfire_models::is_iceandfire_citadel_type(id)
}

/// Applies per-entity physics flags & sounds for `Species::Modded` entities so they never
/// inherit vanilla template traits (no wolf barking/taming, no zombie sunburn/groaning).
pub fn apply_species_facts(
    id: &str,
    flags: &mut super::Flags,
    sounds: &mut [&'static str; 3],
    water_slowdown: &mut f32,
) {
    if id.starts_with("iceandfire:") {
        flags.burns_in_day = false;
        flags.animal = false;
        flags.undead = matches!(
            id,
            "iceandfire:dread_beast"
                | "iceandfire:dread_ghoul"
                | "iceandfire:dread_horse"
                | "iceandfire:dread_knight"
                | "iceandfire:dread_lich"
                | "iceandfire:dread_scuttler"
                | "iceandfire:dread_thrall"
                | "iceandfire:ghost"
        );
        if matches!(
            id,
            "iceandfire:sea_serpent" | "iceandfire:hippocampus" | "iceandfire:siren"
        ) {
            flags.breathes_water = true;
            *water_slowdown = 0.9;
        }
        if matches!(id, "iceandfire:sea_serpent" | "iceandfire:hippocampus") {
            flags.aquatic_swimmer = true;
        }
        if matches!(
            id,
            "iceandfire:fire_dragon"
                | "iceandfire:ice_dragon"
                | "iceandfire:lightning_dragon"
                | "iceandfire:amphithere"
                | "iceandfire:hippogryph"
                | "iceandfire:pixie"
                | "iceandfire:stymphalian_bird"
                | "iceandfire:ghost"
                | "iceandfire:myrmex_royal"
                | "iceandfire:myrmex_swarmer"
        ) {
            flags.fall_immune = true;
            flags.omnidirectional = true;
        }
        if matches!(
            id,
            "iceandfire:fire_dragon"
                | "iceandfire:ice_dragon"
                | "iceandfire:lightning_dragon"
                | "iceandfire:hydra"
                | "iceandfire:dread_lich"
                | "iceandfire:dread_knight"
                | "iceandfire:fire_dragon_charge"
                | "iceandfire:ice_dragon_charge"
                | "iceandfire:lightning_dragon_charge"
                | "iceandfire:hydra_breath"
                | "iceandfire:dragon_egg"
        ) {
            flags.fire_immune = true;
        }
        if flags.undead {
            flags.breathes_water = true;
        }
        *sounds = match id {
            "iceandfire:fire_dragon" => ["iceandfire:firedragon_idle", "iceandfire:firedragon_hurt", "iceandfire:firedragon_death"],
            "iceandfire:ice_dragon" => ["iceandfire:icedragon_idle", "iceandfire:icedragon_hurt", "iceandfire:icedragon_death"],
            "iceandfire:lightning_dragon" => ["iceandfire:lightningdragon_idle", "iceandfire:lightningdragon_hurt", "iceandfire:lightningdragon_death"],
            "iceandfire:amphithere" => ["iceandfire:amphithere_idle", "iceandfire:amphithere_hurt", "iceandfire:amphithere_die"],
            "iceandfire:cockatrice" => ["iceandfire:cockatrice_idle", "iceandfire:cockatrice_hurt", "iceandfire:cockatrice_die"],
            "iceandfire:cyclops" => ["iceandfire:cyclops_idle", "iceandfire:cyclops_hurt", "iceandfire:cyclops_die"],
            "iceandfire:deathworm" => ["iceandfire:deathworm_idle", "iceandfire:deathworm_hurt", "iceandfire:deathworm_die"],
            "iceandfire:dread_ghoul" => ["iceandfire:dread_ghoul_idle", "iceandfire:dread_ghoul_hurt", "iceandfire:dread_ghoul_die"],
            "iceandfire:dread_lich" => ["iceandfire:dread_lich_idle", "iceandfire:dread_lich_hurt", "iceandfire:dread_lich_die"],
            "iceandfire:ghost" => ["iceandfire:ghost_idle", "iceandfire:ghost_hurt", "iceandfire:ghost_die"],
            "iceandfire:gorgon" => ["iceandfire:gorgon_idle", "iceandfire:gorgon_hurt", "iceandfire:gorgon_die"],
            "iceandfire:hippocampus" => ["iceandfire:hippocampus_idle", "iceandfire:hippocampus_hurt", "iceandfire:hippocampus_die"],
            "iceandfire:hippogryph" => ["iceandfire:hippogryph_idle", "iceandfire:hippogryph_hurt", "iceandfire:hippogryph_die"],
            "iceandfire:hydra" => ["iceandfire:hydra_idle", "iceandfire:hydra_hurt", "iceandfire:hydra_die"],
            "iceandfire:myrmex_worker" | "iceandfire:myrmex_soldier" | "iceandfire:myrmex_sentinel" | "iceandfire:myrmex_royal" | "iceandfire:myrmex_queen" | "iceandfire:myrmex_swarmer" => ["iceandfire:myrmex_idle", "iceandfire:myrmex_hurt", "iceandfire:myrmex_die"],
            "iceandfire:pixie" => ["iceandfire:pixie_idle", "iceandfire:pixie_hurt", "iceandfire:pixie_die"],
            "iceandfire:sea_serpent" => ["iceandfire:seaserpent_idle", "iceandfire:seaserpent_hurt", "iceandfire:seaserpent_die"],
            "iceandfire:siren" => ["iceandfire:siren_idle", "iceandfire:siren_hurt", "iceandfire:siren_die"],
            "iceandfire:stymphalian_bird" => ["iceandfire:stymphalian_bird_idle", "iceandfire:stymphalian_bird_hurt", "iceandfire:stymphalian_bird_die"],
            "iceandfire:troll" => ["iceandfire:troll_idle", "iceandfire:troll_hurt", "iceandfire:troll_die"],
            _ => ["", "", ""],
        };
        return;
    }
    if id == "artifacts:mimic" {
        flags.undead = false;
        flags.burns_in_day = false;
        flags.animal = false;
        *sounds = [
            "",
            "artifacts:entity.mimic.hurt",
            "artifacts:entity.mimic.death",
        ];
        return;
    }
    if id == "ec_ad:guardian_minion" {
        flags.breathes_water = true;
        *water_slowdown = 0.9;
        *sounds = [
            "entity.guardian.ambient",
            "entity.guardian.hurt",
            "entity.guardian.death",
        ];
        return;
    }
    let aquatic = matches!(
        id,
        "alexsmobs:cachalot_whale"
            | "alexsmobs:orca"
            | "alexsmobs:frilled_shark"
            | "alexsmobs:hammerhead_shark"
            | "alexsmobs:skelewag"
            | "alexsmobs:catfish"
            | "alexsmobs:comb_jelly"
            | "alexsmobs:cosmic_cod"
            | "alexsmobs:devils_hole_pupfish"
            | "alexsmobs:flying_fish"
            | "alexsmobs:giant_squid"
            | "alexsmobs:lobster"
            | "alexsmobs:mantis_shrimp"
            | "alexsmobs:mimic_octopus"
            | "alexsmobs:stradpole"
            | "alexsmobs:triops"
            | "alexsmobs:sea_bear"
            | "alexsmobs:crocodile"
            | "alexsmobs:caiman"
            | "alexsmobs:alligator_snapping_turtle"
            | "alexsmobs:anaconda"
            | "alexsmobs:platypus"
            | "alexsmobs:seal"
            | "alexsmobs:terrapin"
            | "alexsmobs:mudskipper"
            | "alexsmobs:banana_slug"
            | "alexsmobs:laviathan"
            | "alexsmobs:warped_toad"
            | "alexscaves:lanternfish"
            | "alexscaves:radgill"
            | "alexscaves:sweetish_fish"
            | "alexscaves:tripodfish"
            | "alexscaves:sea_pig"
            | "alexscaves:gossamer_worm"
            | "alexscaves:hullbreaker"
            | "alexscaves:deep_one"
            | "alexscaves:deep_one_knight"
            | "alexscaves:deep_one_mage"
            | "alexscaves:mine_guardian"
            | "alexscaves:trilocaris"
            | "alexscaves:tremorzilla"
            | "dawnera:aegirocassis"
            | "dawnera:alligator_gar"
            | "dawnera:coelacanth"
            | "dawnera:dunkleosteus"
            | "dawnera:mixosaurus"
            | "dawnera:sabertooth_salmon"
            | "dawnera:sachicasaurus"
            | "dawnera:sturgeon"
            | "dawnera:diplocaulus"
            | "dawnera:pond_snail"
            | "dawnera:snail"
            | "alexsmobs:bone_serpent"
            | "alexsmobs:anaconda_part"
            | "alexsmobs:centipede_body"
    );
    if aquatic {
        flags.breathes_water = true;
        *water_slowdown = 0.9;
    }
    // Pure `WaterAnimal` / swimming entities: skip land fluid drag and swim with aquatic control.
    let aquatic_swimmer = matches!(
        id,
        "alexsmobs:blobfish"
            | "alexsmobs:cachalot_whale"
            | "alexsmobs:orca"
            | "alexsmobs:frilled_shark"
            | "alexsmobs:hammerhead_shark"
            | "alexsmobs:skelewag"
            | "alexsmobs:catfish"
            | "alexsmobs:comb_jelly"
            | "alexsmobs:devils_hole_pupfish"
            | "alexsmobs:flying_fish"
            | "alexsmobs:giant_squid"
            | "alexsmobs:lobster"
            | "alexsmobs:mantis_shrimp"
            | "alexsmobs:mimic_octopus"
            | "alexsmobs:stradpole"
            | "alexsmobs:triops"
            | "alexsmobs:sea_bear"
            | "alexscaves:lanternfish"
            | "alexscaves:radgill"
            | "alexscaves:sweetish_fish"
            | "alexscaves:tripodfish"
            | "alexscaves:sea_pig"
            | "alexscaves:gossamer_worm"
            | "alexscaves:hullbreaker"
            | "alexscaves:deep_one"
            | "alexscaves:deep_one_knight"
            | "alexscaves:deep_one_mage"
            | "alexscaves:mine_guardian"
            | "alexscaves:trilocaris"
            | "dawnera:aegirocassis"
            | "dawnera:alligator_gar"
            | "dawnera:coelacanth"
            | "dawnera:dunkleosteus"
            | "dawnera:mixosaurus"
            | "dawnera:sabertooth_salmon"
            | "dawnera:sachicasaurus"
            | "dawnera:sturgeon"
    );
    if aquatic_swimmer {
        flags.aquatic_swimmer = true;
    }
    // 1:1 Java `causeFallDamage(...) { return false; }` / empty `checkFallDamage`:
    let fall_immune = matches!(
        id,
        "alexsmobs:banana_slug"
            | "alexsmobs:bunfungus"
            | "alexsmobs:capuchin_monkey"
            | "alexsmobs:cosmaw"
            | "alexsmobs:cosmic_cod"
            | "alexsmobs:endergrade"
            | "alexsmobs:enderiophage"
            | "alexsmobs:farseer"
            | "alexsmobs:flutter"
            | "alexsmobs:flying_fish"
            | "alexsmobs:froststalker"
            | "alexsmobs:guster"
            | "alexsmobs:hummingbird"
            | "alexsmobs:jerboa"
            | "alexsmobs:kangaroo"
            | "alexsmobs:laviathan"
            | "alexsmobs:leafcutter_ant"
            | "alexsmobs:murmur_head"
            | "alexsmobs:potoo"
            | "alexsmobs:rocky_roller"
            | "alexsmobs:seagull"
            | "alexsmobs:shoebill"
            | "alexsmobs:skreecher"
            | "alexsmobs:snow_leopard"
            | "alexsmobs:soul_vulture"
            | "alexsmobs:spectre"
            | "alexsmobs:sugar_glider"
            | "alexsmobs:sunbird"
            | "alexsmobs:tarantula_hawk"
            | "alexsmobs:tiger"
            | "alexsmobs:toucan"
            | "alexsmobs:underminer"
            | "alexsmobs:void_worm"
            | "alexsmobs:warped_mosco"
            | "alexsmobs:warped_toad"
            | "alexscaves:boundroid"
            | "alexscaves:boundroid_winch"
            | "alexscaves:candicorn"
            | "alexscaves:corrodent"
            | "alexscaves:deep_one_mage"
            | "alexscaves:ferrouslime"
            | "alexscaves:forsaken"
            | "alexscaves:gloomoth"
            | "alexscaves:gum_worm"
            | "alexscaves:luxtructosaurus"
            | "alexscaves:magnetron"
            | "alexscaves:notor"
            | "alexscaves:subterranodon"
            | "alexscaves:teletor"
            | "alexscaves:vesper"
            | "alexscaves:watcher"
            | "dawnera:dimorphodon"
            | "dawnera:pond_snail"
            | "dawnera:snail"
    );
    if fall_immune {
        flags.fall_immune = true;
    }
    // 1:1 Java `onClimbable() { return isBesideClimbableBlock(); }` wall climbers:
    let climber = matches!(
        id,
        "alexsmobs:alligator_snapping_turtle"
            | "alexsmobs:banana_slug"
            | "alexsmobs:leafcutter_ant"
            | "alexsmobs:sugar_glider"
            | "alexscaves:boundroid"
            | "dawnera:pond_snail"
            | "dawnera:snail"
    );
    if climber {
        flags.climber = true;
    }
    // 1:1 Java `canStandOnFluid(FluidTags.LAVA)`:
    if matches!(id, "alexsmobs:straddler" | "alexsmobs:stradpole") {
        flags.lava_walker = true;
    }
    // 1:1 Java `isSensitiveToWater() { return true; }`:
    if matches!(id, "alexsmobs:cosmic_cod" | "alexsmobs:guster") {
        flags.water_sensitive = true;
    }
    // 1:1 Java flying / hovering 3D movers (`FlyingMoveControl` / flight steering):
    let omnidirectional = matches!(
        id,
        "alexsmobs:hummingbird"
            | "alexsmobs:toucan"
            | "alexsmobs:potoo"
            | "alexsmobs:seagull"
            | "alexsmobs:sunbird"
            | "alexsmobs:soul_vulture"
            | "alexsmobs:spectre"
            | "alexsmobs:tarantula_hawk"
            | "alexsmobs:sugar_glider"
            | "alexsmobs:cosmaw"
            | "alexsmobs:cosmic_cod"
            | "alexsmobs:endergrade"
            | "alexsmobs:enderiophage"
            | "alexsmobs:void_worm"
            | "alexsmobs:warped_mosco"
            | "alexsmobs:farseer"
            | "alexsmobs:flutter"
            | "alexsmobs:guster"
            | "alexscaves:subterranodon"
            | "alexscaves:gloomoth"
            | "alexscaves:notor"
            | "alexscaves:vesper"
            | "alexscaves:teletor"
            | "dawnera:dimorphodon"
    );
    if omnidirectional {
        flags.omnidirectional = true;
    }
    // `WaterAnimal` subclasses that lose air out of water (orcas, cachalot whales and mimic
    // octopuses extend `Animal`/`TamableAnimal` in Java and breathe air).
    let needs_water = matches!(
        id,
        "alexsmobs:blobfish"
            | "alexsmobs:frilled_shark"
            | "alexsmobs:hammerhead_shark"
            | "alexsmobs:catfish"
            | "alexsmobs:comb_jelly"
            | "alexsmobs:devils_hole_pupfish"
            | "alexsmobs:flying_fish"
            | "alexsmobs:giant_squid"
            | "alexsmobs:sea_bear"
            | "alexsmobs:stradpole"
            | "alexsmobs:triops"
            | "alexscaves:lanternfish"
            | "alexscaves:radgill"
            | "alexscaves:sweetish_fish"
            | "alexscaves:tripodfish"
            | "alexscaves:sea_pig"
            | "alexscaves:gossamer_worm"
            | "alexscaves:hullbreaker"
            | "alexscaves:trilocaris"
            | "dawnera:aegirocassis"
            | "dawnera:alligator_gar"
            | "dawnera:coelacanth"
            | "dawnera:dunkleosteus"
            | "dawnera:mixosaurus"
            | "dawnera:sabertooth_salmon"
            | "dawnera:sachicasaurus"
            | "dawnera:sturgeon"
    );
    if needs_water {
        flags.needs_water = true;
    }
    // 1:1 `getMobType() == MobType.UNDEAD` read from Java source / jar bytecode.
    let undead = matches!(
        id,
        "alexsmobs:skelewag"
            | "alexsmobs:bone_serpent"
            | "alexsmobs:bone_serpent_part"
            | "alexsmobs:soul_vulture"
            | "alexsmobs:murmur"
            | "alexsmobs:murmur_head"
            | "alexscaves:brainiac"
            | "alexscaves:luxtructosaurus"
            | "alexscaves:raycat"
    );
    if undead {
        flags.undead = true;
        flags.breathes_water = true;
    }
    let fire_immune = if id.starts_with("alexsmobs:")
        || id.starts_with("alexscaves:")
        || id.starts_with("dawnera:")
    {
        // 1:1 `EntityType.Builder.fireImmune()` read from the original jars/sources.
        java_entity_facts::java_fire_immune(id)
    } else {
        false
    };
    if fire_immune {
        flags.fire_immune = true;
    }
}

fn anim_map() -> &'static Mutex<HashMap<u32, AnimProgress>> {
    ANIM_STATE.get_or_init(|| Mutex::new(HashMap::new()))
}

fn walk_command_map() -> &'static Mutex<HashMap<u32, ([f64; 3], u16)>> {
    static MAP: OnceLock<Mutex<HashMap<u32, ([f64; 3], u16)>>> = OnceLock::new();
    MAP.get_or_init(|| Mutex::new(HashMap::new()))
}

/// Sets a persistent `WALK_COMMAND` destination (`RaptorTalonItem.useOn`) for a tamed Sculkraptor.
pub fn set_ec_ad_walk_command(mob_id: u32, pos: [f64; 3], ticks: u16) {
    if let Ok(mut map) = walk_command_map().lock() {
        map.insert(mob_id, (pos, ticks));
    }
}

pub fn clear_ec_ad_walk_command(mob_id: u32) {
    if let Ok(mut map) = walk_command_map().lock() {
        map.remove(&mob_id);
    }
}

pub fn set_anim_progress(mob_id: u32, state: AnimProgress) {
    if let Ok(mut map) = anim_map().lock() {
        map.insert(mob_id, state);
    }
}

pub fn remove_anim_progress(mob_id: u32) {
    if let Ok(mut map) = anim_map().lock() {
        map.remove(&mob_id);
    }
    clear_ec_ad_walk_command(mob_id);
}

pub fn get_anim_progress(m: &Mob) -> AnimProgress {
    anim_progress(m)
}

pub fn pack1_models_sombrero_dance(m: &Mob, partial: f32) -> f32 {
    let st = anim_progress(m);
    st.prev_dance + (st.dance - st.prev_dance) * partial
}

fn anim_progress(m: &Mob) -> AnimProgress {
    let stored = anim_map()
        .lock()
        .ok()
        .and_then(|map| map.get(&m.id).copied());
    if let Some(s) = stored {
        return s;
    }
    if let Some(fallback) = read_registry(|reg| {
        reg.entities
            .get(&m.kind.id)
            .and_then(|e| e.anim_progress_fallback)
    }) {
        return fallback(m);
    }
    let angry = m.extra.anger > 0 || m.extra.angry_at.is_some();
    let sit = if m.extra.sitting { 10.0 } else { 0.0 };
    let stand = if angry && m.kind.id == "alexsmobs:grizzly_bear" {
        10.0
    } else {
        0.0
    };
    let fly = if !m.on_ground
        && !m.is_baby()
        && m.extra.flag
        && matches!(
            m.kind.id.as_str(),
            "alexsmobs:crow"
                | "alexsmobs:fly"
                | "alexsmobs:bald_eagle"
                | "alexsmobs:blue_jay"
                | "alexsmobs:crimson_mosquito"
        ) {
        5.0
    } else {
        0.0
    };
    let carpet_color = if m.kind.id == "alexsmobs:raccoon" && m.extra.variant > 0 {
        i32::from(m.extra.variant - 1)
    } else {
        -1
    };
    AnimProgress {
        prev_sit: sit,
        sit,
        prev_stand: stand,
        stand,
        prev_fly: fly,
        fly,
        prev_attack: 0.0,
        attack: 0.0,
        eating: false,
        honey: m.extra.flag && m.kind.id == "alexsmobs:grizzly_bear",
        snowy: m.extra.flag2 && m.kind.id == "alexsmobs:grizzly_bear",
        freddy: m.extra.variant == 3,
        meep: m.extra.flag && m.kind.id == "alexsmobs:roadrunner",
        carpet_color,
        is_rigby: m.kind.id == "alexsmobs:raccoon"
            && m.custom_name
                .as_deref()
                .is_some_and(|n| n.eq_ignore_ascii_case("rigby")),
        has_cap: m.kind.id == "alexsmobs:bald_eagle" && m.extra.flag2,
        depressurized: m.kind.id == "alexsmobs:blobfish" && m.extra.flag,
        blobfish_scale: if m.kind.id == "alexsmobs:blobfish" {
            m.model_scale().max(0.5)
        } else {
            1.0
        },
        blood_level: if m.kind.id == "alexsmobs:crimson_mosquito" {
            i32::from(m.extra.variant.min(4))
        } else {
            0
        },
        from_fly: m.kind.id == "alexsmobs:crimson_mosquito" && m.extra.flag2,
        sick: m.kind.id == "alexsmobs:crimson_mosquito" && (m.extra.ints[1] & 2) != 0,
        is_shiny: m.kind.id == "alexsmobs:blue_jay" && m.extra.variant == 1,
        has_maracas: m.kind.id == "alexsmobs:cockroach" && (m.extra.variant & 1) != 0,
        headless: m.kind.id == "alexsmobs:cockroach" && m.extra.flag2,
        rattling: m.kind.id == "alexsmobs:rattlesnake" && m.extra.flag2,
        dark_eyes: m.kind.id == "alexsmobs:raccoon",
        ..Default::default()
    }
}

// ---------------------------------------------------------------------------
// Citadel cuboid geometry builder (Mojang ModelPart.Cube UV & winding order)
// ---------------------------------------------------------------------------

const FACES: [([usize; 4], [f32; 3]); 6] = [
    ([5, 4, 0, 1], [0.0, -1.0, 0.0]), // Up (-Y)
    ([2, 3, 7, 6], [0.0, 1.0, 0.0]),  // Down (+Y)
    ([0, 4, 7, 3], [-1.0, 0.0, 0.0]), // West (-X)
    ([1, 0, 3, 2], [0.0, 0.0, -1.0]), // North (-Z)
    ([5, 1, 2, 6], [1.0, 0.0, 0.0]),  // East (+X)
    ([4, 5, 6, 7], [0.0, 0.0, 1.0]),  // South (+Z)
];

const CORNER: [[bool; 3]; 8] = [
    [false, false, false],
    [true, false, false],
    [true, true, false],
    [false, true, false],
    [false, false, true],
    [true, false, true],
    [true, true, true],
    [false, true, true],
];

fn box_rects([u, v]: [f32; 2], [w, h, d]: [f32; 3]) -> [[f32; 4]; 6] {
    let (u1, u2, u3, u4, u5) = (
        u + d,
        u + d + w,
        u + d + w + w,
        u + d + w + d,
        u + 2.0 * (d + w),
    );
    let (v1, v2) = (v + d, v + d + h);
    [
        [u1, v, u2, v1],
        [u2, v1, u3, v],
        [u, v1, u1, v2],
        [u1, v1, u2, v2],
        [u2, v1, u4, v2],
        [u4, v1, u5, v2],
    ]
}

fn add_box(
    out: &mut Vec<Polygon>,
    tex: [f32; 2],
    origin: [f32; 3],
    dims: [f32; 3],
    uv: [f32; 2],
    inflate: f32,
    mirror: bool,
) {
    let mut lo = [
        origin[0] - inflate,
        origin[1] - inflate,
        origin[2] - inflate,
    ];
    let mut hi = [
        origin[0] + dims[0] + inflate,
        origin[1] + dims[1] + inflate,
        origin[2] + dims[2] + inflate,
    ];
    if mirror {
        std::mem::swap(&mut lo[0], &mut hi[0]);
    }
    let corner = |i: usize| -> [f32; 3] {
        std::array::from_fn(|a| if CORNER[i][a] { hi[a] } else { lo[a] })
    };
    let rects = box_rects(uv, dims);
    let tex_w = tex[0].max(1.0);
    let tex_h = tex[1].max(1.0);
    for ((corners, base_normal), [mut u1, mut v1, mut u2, mut v2]) in FACES.iter().zip(rects) {
        if (u1 - u2).abs() < 1e-4 || (v1 - v2).abs() < 1e-4 {
            continue;
        }
        // Keep every emitted UV inside `[0, tex_w] x [0, tex_h]` so shared entity-atlas packing
        // never bleeds neighboring mob sprites (e.g. `RaycatModel` tail/paw UVs `[63..68]` on `64x64`).
        let u_min = u1.min(u2);
        let u_max = u1.max(u2);
        if u_min >= tex_w || u_max <= 0.0 {
            let shift = (u_min / tex_w).floor() * tex_w;
            u1 -= shift;
            u2 -= shift;
        }
        let v_min = v1.min(v2);
        let v_max = v1.max(v2);
        if v_min >= tex_h || v_max <= 0.0 {
            let shift = (v_min / tex_h).floor() * tex_h;
            v1 -= shift;
            v2 -= shift;
        }
        u1 = u1.clamp(0.0, tex_w);
        u2 = u2.clamp(0.0, tex_w);
        v1 = v1.clamp(0.0, tex_h);
        v2 = v2.clamp(0.0, tex_h);
        let uvs = [(u2, v1), (u1, v1), (u1, v2), (u2, v2)];
        let mut vertices: [[f32; 5]; 4] = std::array::from_fn(|k| {
            let [x, y, z] = corner(corners[k]);
            [x, y, z, uvs[k].0 / tex_w, uvs[k].1 / tex_h]
        });
        let mut normal = *base_normal;
        if mirror {
            vertices.reverse();
            normal[0] = -normal[0];
        }
        out.push(Polygon {
            normal,
            vertices,
            cull_back: false,
        });
    }
}

struct BoxBuilder {
    tex: [f32; 2],
}

impl BoxBuilder {
    fn new(w: f32, h: f32) -> Self {
        Self { tex: [w, h] }
    }

    fn part(
        &self,
        name: &str,
        pos: [f32; 3],
        rot: [f32; 3],
        boxes: &[([f32; 3], [f32; 3], [f32; 2], f32, bool)],
        children: Vec<Part>,
    ) -> Part {
        let mut polygons = Vec::with_capacity(boxes.len() * 6);
        for &(origin, dims, uv, inflate, mirror) in boxes {
            add_box(&mut polygons, self.tex, origin, dims, uv, inflate, mirror);
        }
        Part {
            name: name.to_owned(),
            pose: [
                pos[0], pos[1], pos[2], rot[0], rot[1], rot[2], 1.0, 1.0, 1.0,
            ],
            polygons,
            children,
        }
    }
}

// ---------------------------------------------------------------------------
// Citadel Models (??t 0: Grizzly Bear, Roadrunner, Crow)
// ---------------------------------------------------------------------------

fn build_grizzly_bear_model() -> Part {
    let b = BoxBuilder::new(128.0, 128.0);
    let snout = b.part(
        "snout",
        [0.0, 0.0, -6.0],
        [0.0, 0.0, 0.0],
        &[([-2.0, 0.0, -5.0], [4.0, 5.0, 5.0], [0.0, 17.0], 0.0, false)],
        vec![],
    );
    let left_ear = b.part(
        "left_ear",
        [3.5, -5.0, -3.0],
        [0.0, 0.0, 0.0],
        &[(
            [-1.5, -2.0, -1.0],
            [3.0, 2.0, 2.0],
            [14.0, 17.0],
            0.0,
            false,
        )],
        vec![],
    );
    let right_ear = b.part(
        "right_ear",
        [-3.5, -5.0, -3.0],
        [0.0, 0.0, 0.0],
        &[([-1.5, -2.0, -1.0], [3.0, 2.0, 2.0], [14.0, 17.0], 0.0, true)],
        vec![],
    );
    let hat = b.part(
        "hat",
        [0.0, -5.0, -4.0],
        [0.0, 0.0, 0.0],
        &[
            ([-3.0, -1.0, -1.0], [6.0, 1.0, 6.0], [0.0, 57.0], 0.0, false),
            ([-2.0, -5.0, 0.0], [4.0, 4.0, 4.0], [0.0, 48.0], 0.0, false),
        ],
        vec![],
    );
    let head = b.part(
        "head",
        [0.0, -0.8, -21.0],
        [0.0, 0.0, 0.0],
        &[(
            [-5.0, -5.0, -6.0],
            [10.0, 10.0, 8.0],
            [57.0, 0.0],
            0.0,
            false,
        )],
        vec![snout, left_ear, right_ear, hat],
    );
    let midbody = b.part(
        "midbody",
        [0.0, 0.5, -4.0],
        [0.0, 0.0, 0.0],
        &[(
            [-8.0, -8.5, -6.0],
            [16.0, 17.0, 12.0],
            [27.0, 99.0],
            0.1,
            false,
        )],
        vec![],
    );
    let left_leg = b.part(
        "left_leg",
        [3.8, 8.0, 4.0],
        [0.0, 0.0, 0.0],
        &[([-3.0, 0.0, -3.0], [6.0, 11.0, 8.0], [0.0, 76.0], 0.0, false)],
        vec![],
    );
    let right_leg = b.part(
        "right_leg",
        [-3.8, 8.0, 4.0],
        [0.0, 0.0, 0.0],
        &[([-3.0, 0.0, -3.0], [6.0, 11.0, 8.0], [0.0, 76.0], 0.0, true)],
        vec![],
    );
    let left_arm = b.part(
        "left_arm",
        [4.5, 4.0, -13.0],
        [0.0, 0.0, 0.0],
        &[(
            [-3.0, -3.0, -3.0],
            [6.0, 18.0, 7.0],
            [74.0, 78.0],
            0.0,
            false,
        )],
        vec![],
    );
    let microphone = b.part(
        "microphone",
        [0.0, 13.0, -3.0],
        [0.0, 0.0, 0.0],
        &[
            ([-1.0, -1.0, -4.0], [2.0, 2.0, 5.0], [0.0, 0.0], 0.0, false),
            ([-1.5, -1.5, -6.0], [3.0, 3.0, 3.0], [15.0, 0.0], 0.0, false),
        ],
        vec![],
    );
    let right_arm = b.part(
        "right_arm",
        [-4.5, 4.0, -13.0],
        [0.0, 0.0, 0.0],
        &[(
            [-3.0, -3.0, -3.0],
            [6.0, 18.0, 7.0],
            [74.0, 78.0],
            0.0,
            true,
        )],
        vec![microphone],
    );
    let body = b.part(
        "body",
        [0.0, -19.0, 6.0],
        [0.0, 0.0, 0.0],
        &[
            (
                [-7.0, -7.0, -19.0],
                [14.0, 15.0, 28.0],
                [0.0, 0.0],
                0.0,
                false,
            ),
            (
                [-6.0, 8.0, -19.0],
                [12.0, 3.0, 28.0],
                [0.0, 44.0],
                0.0,
                false,
            ),
        ],
        vec![midbody, head, left_leg, right_leg, left_arm, right_arm],
    );
    b.part("root", [0.0, 24.0, 0.0], [0.0, 0.0, 0.0], &[], vec![body])
}

fn build_roadrunner_model() -> Part {
    let b = BoxBuilder::new(64.0, 64.0);
    let left_wing = b.part(
        "left_wing",
        [2.0, -1.0, -3.0],
        [-0.0873, 0.1309, -0.1745],
        &[([0.0, 0.0, 0.0], [0.0, 4.0, 11.0], [0.0, 14.0], 0.0, false)],
        vec![],
    );
    let right_wing = b.part(
        "right_wing",
        [-2.0, -1.0, -3.0],
        [-0.0873, -0.1309, 0.1745],
        &[([0.0, 0.0, 0.0], [0.0, 4.0, 11.0], [0.0, 14.0], 0.0, true)],
        vec![],
    );
    let tail = b.part(
        "tail",
        [0.0, -1.6, 4.0],
        [0.6545, 0.0, 0.0],
        &[([-4.0, 0.0, 0.0], [8.0, 0.0, 13.0], [0.0, 0.0], 0.0, false)],
        vec![],
    );
    let beak = b.part(
        "beak",
        [0.0, -4.5, -0.8],
        [-0.3491, 0.0, 0.0],
        &[
            (
                [-0.5, -0.5, -4.2],
                [1.0, 1.0, 4.0],
                [12.0, 14.0],
                0.0,
                false,
            ),
            (
                [-1.0, -0.1, -2.1],
                [2.0, 1.0, 2.0],
                [47.0, 22.0],
                0.0,
                false,
            ),
        ],
        vec![],
    );
    let neck = b.part(
        "neck",
        [0.0, -0.7, -2.9],
        [0.6545, 0.0, 0.0],
        &[
            ([-1.5, -6.0, -1.3], [3.0, 8.0, 3.0], [0.0, 0.0], 0.0, false),
            ([0.0, -8.0, -1.3], [0.0, 4.0, 5.0], [0.0, 14.0], 0.0, false),
        ],
        vec![beak],
    );
    let right_spin = b.part(
        "right_spin",
        [-1.5, 4.5, 1.5],
        [FRAC_PI_6, 0.0, 0.0],
        &[([-1.0, -2.5, -2.5], [2.0, 5.0, 5.0], [42.0, 9.0], 0.0, true)],
        vec![],
    );
    let left_spin = b.part(
        "left_spin",
        [1.5, 4.5, 1.5],
        [FRAC_PI_6, 0.0, 0.0],
        &[([-1.0, -2.5, -2.5], [2.0, 5.0, 5.0], [42.0, 9.0], 0.0, false)],
        vec![],
    );
    let left_foot = b.part(
        "left_foot",
        [0.0, 4.0, 0.0],
        [-0.9599, 0.0, 0.0],
        &[([-1.5, -2.5, 0.0], [3.0, 5.0, 0.0], [23.0, 14.0], 0.0, false)],
        vec![],
    );
    let left_knee = b.part(
        "left_knee",
        [0.0, 2.0, 0.0],
        [-1.1781, 0.0, 0.0],
        &[([-0.5, 0.0, 0.0], [1.0, 4.0, 0.0], [0.0, 14.0], 0.0, false)],
        vec![left_foot],
    );
    let left_leg = b.part(
        "left_leg",
        [1.5, 2.0, 3.0],
        [0.5672, 0.0, 0.0],
        &[([-0.5, 0.0, 0.0], [1.0, 2.0, 0.0], [0.0, 0.0], 0.0, false)],
        vec![left_knee],
    );
    let right_foot = b.part(
        "right_foot",
        [0.0, 4.0, 0.0],
        [-0.9599, 0.0, 0.0],
        &[([-1.5, -2.5, 0.0], [3.0, 5.0, 0.0], [23.0, 14.0], 0.0, true)],
        vec![],
    );
    let right_knee = b.part(
        "right_knee",
        [0.0, 2.0, 0.0],
        [-1.1781, 0.0, 0.0],
        &[([-0.5, 0.0, 0.0], [1.0, 4.0, 0.0], [0.0, 14.0], 0.0, true)],
        vec![right_foot],
    );
    let right_leg = b.part(
        "right_leg",
        [-1.5, 2.0, 3.0],
        [0.5672, 0.0, 0.0],
        &[([-0.5, 0.0, 0.0], [1.0, 2.0, 0.0], [0.0, 0.0], 0.0, true)],
        vec![right_knee],
    );
    let body = b.part(
        "body",
        [0.0, -7.0, 0.0],
        [0.0, 0.0, 0.0],
        &[(
            [-2.0, -2.0, -3.0],
            [4.0, 4.0, 7.0],
            [23.0, 14.0],
            0.0,
            false,
        )],
        vec![
            left_wing, right_wing, tail, neck, right_spin, left_spin, left_leg, right_leg,
        ],
    );
    b.part("root", [0.0, 24.0, 0.0], [0.0, 0.0, 0.0], &[], vec![body])
}

fn build_crow_model() -> Part {
    let b = BoxBuilder::new(32.0, 32.0);
    let leg_left = b.part(
        "leg_left",
        [0.9, 0.0, 0.0],
        [0.5672, 0.0, 0.0],
        &[([-0.5, -2.0, -2.0], [1.0, 2.0, 3.0], [0.0, 17.0], 0.0, false)],
        vec![],
    );
    let leg_right = b.part(
        "leg_right",
        [-0.9, 0.0, 0.0],
        [0.5672, 0.0, 0.0],
        &[([-0.5, -2.0, -2.0], [1.0, 2.0, 3.0], [0.0, 17.0], 0.0, true)],
        vec![],
    );
    let wing_left = b.part(
        "wing_left",
        [1.5, -4.9, 1.7],
        [0.0436, 0.0, 0.0],
        &[([-0.5, 0.0, -1.7], [1.0, 6.0, 3.0], [13.0, 13.0], 0.0, false)],
        vec![],
    );
    let wing_right = b.part(
        "wing_right",
        [-1.5, -4.9, 1.7],
        [0.0436, 0.0, 0.0],
        &[([-0.5, 0.0, -1.7], [1.0, 6.0, 3.0], [13.0, 13.0], 0.0, true)],
        vec![],
    );
    let tail = b.part(
        "tail",
        [0.0, -0.1, 3.0],
        [-0.1309, 0.0, 0.0],
        &[([-1.5, 0.0, -2.0], [3.0, 4.0, 2.0], [13.0, 0.0], -0.1, false)],
        vec![],
    );
    let beak = b.part(
        "beak",
        [0.0, -1.4, -1.9],
        [0.0, 0.0, 0.0],
        &[([-0.5, -1.0, -1.8], [1.0, 2.0, 3.0], [13.0, 7.0], 0.0, false)],
        vec![],
    );
    let head = b.part(
        "head",
        [0.0, -4.8, 1.7],
        [-0.7418, 0.0, 0.0],
        &[([-1.5, -2.8, -1.5], [3.0, 4.0, 3.0], [0.0, 9.0], -0.2, false)],
        vec![beak],
    );
    let body = b.part(
        "body",
        [0.0, -2.1, 0.0],
        [1.0036, 0.0, 0.0],
        &[([-1.5, -5.0, 0.0], [3.0, 5.0, 3.0], [0.0, 0.0], 0.0, false)],
        vec![leg_left, leg_right, wing_left, wing_right, tail, head],
    );
    b.part("root", [0.0, 24.0, 0.0], [0.0, 0.0, 0.0], &[], vec![body])
}

pub fn override_dimensions(id: &str, w: f64, h: f64, eye: f64) -> (f64, f64, f64) {
    if let Some(dims) = read_registry(|reg| reg.entities.get(id).and_then(|e| e.dimensions)) {
        return dims;
    }
    // 1:1 `EntityType.Builder.sized(w, h)` from the original Alex's Mobs / Alex's Caves / Dawn Era jars.
    if let Some(dims) = java_entity_facts::java_dimensions(id) {
        return dims;
    }
    match id {
        "alexsmobs:grizzly_bear" => (1.7, 1.9, 1.4),
        "alexsmobs:roadrunner" => (0.65, 0.9, 0.75),
        "alexsmobs:crow" => (0.45, 0.55, 0.45),
        "artifacts:mimic" => (1.0, 1.0, 0.85),
        "ec_ad:lushsaur" => (3.2, 3.0, 2.2),
        "ec_ad:obsidiceratops" => (3.2, 3.0, 2.2),
        "ec_ad:therimoss" => (2.4, 3.5, 2.8),
        "ec_ad:chorusoatl" => (3.6, 5.2, 3.8),
        "ec_ad:sculkraptor" => (0.8, 1.2, 1.0),
        "ec_ad:sculksaur" => (2.8, 4.8, 3.6),
        "ec_ad:coralosaur" => (3.6, 3.6, 2.4),
        "ec_ad:archie" => (0.6, 1.8, 1.62),
        "ec_ad:sculkraptor_nest" => (1.5, 1.0, 0.5),
        "ec_ad:guardian_minion" => (0.85, 0.85, 0.425),
        "ec_ad:chorusoatl_spit" | "ec_ad:pus_tipped_arrow" | "ec_ad:sculkraptor_spit" => {
            (0.5, 0.5, 0.25)
        }
        "ec_ad:therimoss_projectile" => (0.85, 0.85, 0.425),
        _ => alexscaves_models::override_dimensions_alexscaves(id)
            .or_else(|| pack1_models::override_dimensions_pack1(id))
            .or_else(|| pack2_geo::override_dimensions_pack2(id))
            .or_else(|| pack3_models::override_dimensions_pack3(id))
            .or_else(|| relics_models::override_dimensions_relics(id))
            .or_else(|| iceandfire_models::override_dimensions_iceandfire(id))
            .unwrap_or((w, h, eye)),
    }
}

/// Dynamic hitbox override (`EntityGrizzlyBear.STANDING_SIZE` = `1.7 x 2.75` when rear-up).
pub fn standing_override(m: &Mob) -> Option<(f32, f32, f32)> {
    if let Some(f) = read_registry(|reg| {
        reg.entities
            .get(&m.kind.id)
            .and_then(|e| e.standing_override)
    }) {
        return f(m);
    }
    if m.kind.id == "alexsmobs:grizzly_bear"
        && (m.extra.ints[0] != 0 || anim_progress(m).stand > 5.0)
    {
        return Some((1.7, 2.75, 2.35));
    }
    None
}

/// Builds Citadel/Alex's Mobs `ModelRoadrunnerBoots` (`64x32` with `featherr` and `featherl` wing boxes).
pub fn build_roadrunner_boots(base: &Part) -> Part {
    fn attach_wing(part: &mut Part) {
        if part.name == "right_leg" {
            let mut polygons = Vec::new();
            add_box(
                &mut polygons,
                [64.0, 32.0],
                [-3.0, -7.5, 0.0],
                [3.0, 8.0, 0.0],
                [20.0, 22.0],
                0.0,
                false,
            );
            part.children.push(Part {
                name: "featherr".to_owned(),
                pose: [-1.5, 9.5, 0.4, 0.0, 0.977_384_4, -0.312_763, 1.0, 1.0, 1.0],
                polygons,
                children: Vec::new(),
            });
        } else if part.name == "left_leg" {
            let mut polygons = Vec::new();
            add_box(
                &mut polygons,
                [64.0, 32.0],
                [0.0, -7.4, 0.0],
                [3.0, 8.0, 0.0],
                [20.0, 22.0],
                0.0,
                true,
            );
            part.children.push(Part {
                name: "featherl".to_owned(),
                pose: [1.5, 9.5, -0.4, 0.0, -0.977_384_4, 0.312_763, 1.0, 1.0, 1.0],
                polygons,
                children: Vec::new(),
            });
        }
        for child in &mut part.children {
            attach_wing(child);
        }
    }
    let mut cloned = base.clone();
    attach_wing(&mut cloned);
    cloned
}

/// Builds 128x128 3D custom armor geometry for Archie's Dinosaurs (`TherimossArmorModel`,
/// `LushsaurArmorModel`, `ObsidiceratopsArmorModel`, `CoralosaurArmorModel`, `ChorusoatlArmorModel`,
/// `SculksaurArmorModel`), matching each Java `*ArmorModel.setupOuter` / `setupInner` box,
/// child part hierarchy, UV offset, deformation, and mirror flag 1:1.
pub fn build_ec_ad_dino_armor(base: &Part, dino: &str, slot: &str) -> Part {
    type ArmorBox = ([f32; 3], [f32; 3], [f32; 2], f32, bool);

    fn add_boxes(out: &mut Vec<Polygon>, boxes: &[ArmorBox]) {
        let tex = [128.0, 128.0];
        for &(origin, dims, uv, inflate, mirror) in boxes {
            add_box(out, tex, origin, dims, uv, inflate, mirror);
        }
    }

    fn rebuild_part(part: &mut Part, dino: &str, slot: &str) {
        let b = BoxBuilder::new(128.0, 128.0);
        part.polygons.clear();
        for child in &mut part.children {
            rebuild_part(child, dino, slot);
        }
        match (dino, slot, part.name.as_str()) {
            // ---------------- ChorusoatlArmorModel ----------------
            ("chorusoatl", "helmet", "head") => {
                add_boxes(
                    &mut part.polygons,
                    &[
                        ([-4.5, -8.5, -4.5], [9.0, 9.0, 9.0], [0.0, 0.0], 0.0, false),
                        ([0.0, -8.5, 4.5], [0.0, 9.0, 3.0], [52.0, 66.0], 0.0, false),
                        ([-4.5, -8.5, -4.5], [9.0, 9.0, 9.0], [0.0, 18.0], 0.2, false),
                        (
                            [-4.5, -11.5, -4.5],
                            [9.0, 3.0, 4.0],
                            [44.0, 59.0],
                            0.0,
                            false,
                        ),
                    ],
                );
                part.children.push(b.part(
                    "crest",
                    [0.0, -8.5, -1.5],
                    [0.0, 0.0, 0.0],
                    &[
                        (
                            [-1.0, -4.0, -3.0],
                            [2.0, 4.0, 9.0],
                            [56.0, 36.0],
                            0.0,
                            false,
                        ),
                        ([-1.0, -4.0, 6.0], [2.0, 2.0, 2.0], [66.0, 66.0], 0.0, false),
                        ([-1.0, -2.0, 0.0], [2.0, 2.0, 3.0], [20.0, 53.0], 0.0, false),
                    ],
                    Vec::new(),
                ));
                part.children.push(b.part(
                    "beak",
                    [0.0, -6.6, -5.5],
                    [0.0, 0.0, 0.0],
                    &[
                        (
                            [-2.0, -1.9, -7.0],
                            [4.0, 2.0, 8.0],
                            [56.0, 49.0],
                            0.0,
                            false,
                        ),
                        ([-2.0, 0.1, -7.0], [4.0, 2.0, 8.0], [20.0, 59.0], 0.0, false),
                    ],
                    Vec::new(),
                ));
            }
            ("chorusoatl", "chestplate", "body") => {
                add_boxes(
                    &mut part.polygons,
                    &[
                        ([0.0, 0.0, 3.5], [0.0, 6.0, 4.0], [44.0, 66.0], 0.0, false),
                        ([-5.0, 0.1, -3.0], [10.0, 8.0, 6.0], [36.0, 0.0], 0.0, false),
                        (
                            [-5.5, -0.5, -3.5],
                            [11.0, 7.0, 7.0],
                            [0.0, 36.0],
                            0.0,
                            false,
                        ),
                    ],
                );
            }
            ("chorusoatl", "chestplate", "left_arm") => {
                add_boxes(
                    &mut part.polygons,
                    &[
                        (
                            [-1.5, -2.5, -2.5],
                            [5.0, 13.0, 5.0],
                            [36.0, 24.0],
                            0.01,
                            false,
                        ),
                        ([3.5, 3.0, -1.0], [2.0, 5.0, 2.0], [58.0, 66.0], 0.0, false),
                        ([3.5, 4.0, -1.0], [1.0, 3.0, 2.0], [30.0, 53.0], 0.0, false),
                    ],
                );
            }
            ("chorusoatl", "chestplate", "right_arm") => {
                add_boxes(
                    &mut part.polygons,
                    &[
                        (
                            [-3.5, -2.5, -2.5],
                            [5.0, 13.0, 5.0],
                            [36.0, 24.0],
                            0.01,
                            true,
                        ),
                        ([-5.5, 3.0, -1.0], [2.0, 5.0, 2.0], [58.0, 66.0], 0.0, true),
                        ([-4.5, 4.0, -1.0], [1.0, 3.0, 2.0], [30.0, 53.0], 0.0, true),
                    ],
                );
            }
            ("chorusoatl", "boots", "left_leg") => {
                add_boxes(
                    &mut part.polygons,
                    &[
                        (
                            [-3.0, 6.35, -3.0],
                            [6.0, 6.0, 6.0],
                            [56.0, 24.0],
                            0.0,
                            false,
                        ),
                        (
                            [-3.0, 10.35, -4.0],
                            [6.0, 2.0, 1.0],
                            [20.0, 50.0],
                            0.0,
                            false,
                        ),
                    ],
                );
            }
            ("chorusoatl", "boots", "right_leg") => {
                add_boxes(
                    &mut part.polygons,
                    &[
                        (
                            [-3.0, 10.35, -4.0],
                            [6.0, 2.0, 1.0],
                            [20.0, 50.0],
                            0.0,
                            true,
                        ),
                        ([-3.0, 6.35, -3.0], [6.0, 6.0, 6.0], [56.0, 24.0], 0.0, true),
                    ],
                );
            }
            ("chorusoatl", "leggings", "body") => {
                add_boxes(
                    &mut part.polygons,
                    &[(
                        [-5.0, 8.1, -3.0],
                        [10.0, 4.0, 6.0],
                        [36.0, 14.0],
                        0.0,
                        false,
                    )],
                );
            }
            ("chorusoatl", "leggings", "left_leg") => {
                add_boxes(
                    &mut part.polygons,
                    &[(
                        [-2.5, -0.1, -2.5],
                        [5.0, 12.0, 5.0],
                        [36.0, 42.0],
                        0.0,
                        false,
                    )],
                );
            }
            ("chorusoatl", "leggings", "right_leg") => {
                add_boxes(
                    &mut part.polygons,
                    &[(
                        [-2.5, -0.1, -2.5],
                        [5.0, 12.0, 5.0],
                        [0.0, 50.0],
                        0.0,
                        false,
                    )],
                );
            }

            // ---------------- CoralosaurArmorModel ----------------
            ("coralosaur", "helmet", "head") => {
                add_boxes(
                    &mut part.polygons,
                    &[
                        ([-4.5, -8.5, -4.5], [9.0, 9.0, 9.0], [0.0, 0.0], 0.0, false),
                        (
                            [-4.5, -7.5, -10.5],
                            [9.0, 4.0, 6.0],
                            [56.0, 43.0],
                            0.0,
                            false,
                        ),
                        (
                            [-1.5, -8.5, -6.5],
                            [3.0, 1.0, 2.0],
                            [68.0, 39.0],
                            0.0,
                            false,
                        ),
                    ],
                );
                part.children.push(b.part(
                    "head_coral1",
                    [-2.5, -8.5, 3.5],
                    [0.0, 0.0, 0.0],
                    &[([-2.0, -4.0, 0.0], [4.0, 4.0, 0.0], [60.0, 26.0], 0.0, false)],
                    Vec::new(),
                ));
                part.children.push(b.part(
                    "head_coral2",
                    [4.5, -8.5, 0.5],
                    [0.0, -1.5708, 0.0],
                    &[([-2.0, -4.0, 0.0], [4.0, 4.0, 0.0], [64.0, 71.0], 0.0, false)],
                    Vec::new(),
                ));
            }
            ("coralosaur", "chestplate", "body") => {
                add_boxes(
                    &mut part.polygons,
                    &[
                        (
                            [-5.0, 0.0, -3.0],
                            [10.0, 12.0, 6.0],
                            [0.0, 33.0],
                            -0.1,
                            false,
                        ),
                        (
                            [-5.5, -0.5, -3.5],
                            [11.0, 8.0, 7.0],
                            [0.0, 18.0],
                            0.0,
                            false,
                        ),
                    ],
                );
                part.children.push(b.part(
                    "shell",
                    [-2.5, 4.5, 7.5],
                    [0.0, 0.0, 0.0],
                    &[(
                        [-3.0, -5.0, -4.0],
                        [11.0, 11.0, 4.0],
                        [36.0, 0.0],
                        0.0,
                        false,
                    )],
                    vec![
                        b.part(
                            "shell_coral1",
                            [0.0, 0.0, 0.0],
                            [0.0, 0.0, 0.0],
                            &[([0.0, -3.0, 0.0], [0.0, 6.0, 4.0], [24.0, 51.0], 0.0, false)],
                            Vec::new(),
                        ),
                        b.part(
                            "shell_coral2",
                            [6.0, 2.0, 0.0],
                            [0.0, 0.0, 0.0],
                            &[([0.0, -3.0, 0.0], [0.0, 6.0, 4.0], [56.0, 71.0], 0.0, false)],
                            Vec::new(),
                        ),
                    ],
                ));
            }
            ("coralosaur", "chestplate", "left_arm") => {
                add_boxes(
                    &mut part.polygons,
                    &[
                        (
                            [-1.5, -2.5, -2.5],
                            [5.0, 13.0, 5.0],
                            [56.0, 53.0],
                            0.0,
                            true,
                        ),
                        (
                            [-1.75, -2.75, -3.0],
                            [6.0, 12.0, 6.0],
                            [32.0, 43.0],
                            0.0,
                            false,
                        ),
                    ],
                );
            }
            ("coralosaur", "chestplate", "right_arm") => {
                add_boxes(
                    &mut part.polygons,
                    &[
                        (
                            [-4.25, -2.75, -3.0],
                            [6.0, 12.0, 6.0],
                            [0.0, 51.0],
                            0.0,
                            false,
                        ),
                        (
                            [-3.5, -2.5, -2.5],
                            [5.0, 13.0, 5.0],
                            [56.0, 53.0],
                            0.0,
                            false,
                        ),
                    ],
                );
                part.children.push(b.part(
                    "arm_coral",
                    [-4.25, -2.75, 0.0],
                    [0.0, 0.0, 0.0],
                    &[([0.0, -7.0, -3.0], [0.0, 7.0, 6.0], [44.0, 61.0], 0.0, false)],
                    Vec::new(),
                ));
            }
            ("coralosaur", "boots", "left_leg") => {
                add_boxes(
                    &mut part.polygons,
                    &[
                        ([-3.0, 5.35, -3.0], [6.0, 7.0, 6.0], [66.0, 0.0], 0.0, false),
                        ([-2.5, 5.1, -2.5], [5.0, 7.0, 5.0], [0.0, 69.0], 0.0, false),
                        (
                            [-3.0, 12.35, -5.0],
                            [8.0, 0.0, 10.0],
                            [32.0, 33.0],
                            0.0,
                            false,
                        ),
                    ],
                );
            }
            ("coralosaur", "boots", "right_leg") => {
                add_boxes(
                    &mut part.polygons,
                    &[
                        ([-2.5, 5.1, -2.5], [5.0, 7.0, 5.0], [0.0, 69.0], 0.0, true),
                        (
                            [-3.0, 5.35, -3.0],
                            [6.0, 7.0, 6.0],
                            [68.0, 26.0],
                            0.0,
                            false,
                        ),
                        (
                            [-5.0, 12.35, -5.0],
                            [8.0, 0.0, 10.0],
                            [32.0, 33.0],
                            0.0,
                            true,
                        ),
                    ],
                );
            }
            ("coralosaur", "leggings", "body") => {
                let tail3 = b.part(
                    "tail3",
                    [0.0, 2.0, 0.0],
                    [0.0, 0.0, 0.0],
                    &[([-3.5, -2.0, 0.0], [7.0, 7.0, 0.0], [36.0, 26.0], 0.0, false)],
                    Vec::new(),
                );
                let tail2 = b.part(
                    "tail2",
                    [0.0, 7.0, 1.0],
                    [0.0, 0.0, 0.0],
                    &[([-1.5, 0.0, -1.0], [3.0, 4.0, 2.0], [50.0, 26.0], 0.0, false)],
                    vec![tail3],
                );
                let tail = b.part(
                    "tail",
                    [0.0, -25.0, -3.5],
                    [0.0, 0.0, 0.0],
                    &[([-2.5, -1.0, 0.0], [5.0, 8.0, 3.0], [70.0, 13.0], 0.0, false)],
                    vec![tail2],
                );
                part.children.push(b.part(
                    "lower_back",
                    [0.0, 34.5, 7.0],
                    [0.0, 0.0, 0.0],
                    &[(
                        [-5.0, -26.0, -10.51],
                        [10.0, 4.0, 7.0],
                        [36.0, 15.0],
                        0.0,
                        false,
                    )],
                    vec![tail],
                ));
            }
            ("coralosaur", "leggings", "left_leg") => {
                add_boxes(
                    &mut part.polygons,
                    &[(
                        [-2.5, -0.1, -2.5],
                        [5.0, 12.0, 5.0],
                        [24.0, 61.0],
                        0.0,
                        false,
                    )],
                );
            }
            ("coralosaur", "leggings", "right_leg") => {
                add_boxes(
                    &mut part.polygons,
                    &[(
                        [-2.5, -0.1, -2.5],
                        [5.0, 12.0, 5.0],
                        [24.0, 61.0],
                        0.0,
                        true,
                    )],
                );
            }

            // ---------------- LushsaurArmorModel ----------------
            ("lushsaur", "helmet", "head") => {
                add_boxes(
                    &mut part.polygons,
                    &[
                        ([-4.5, -8.5, -4.5], [9.0, 9.0, 9.0], [0.0, 0.0], 0.1, false),
                        ([-4.5, -8.5, -4.5], [9.0, 9.0, 9.0], [0.0, 18.0], 0.5, false),
                        (
                            [-1.5, -7.5, -5.5],
                            [3.0, 4.0, 2.0],
                            [72.0, 73.0],
                            0.0,
                            false,
                        ),
                        (
                            [-2.0, -11.0, -2.0],
                            [4.0, 3.0, 4.0],
                            [72.0, 49.0],
                            0.0,
                            false,
                        ),
                        ([4.5, -5.5, -0.5], [2.0, 3.0, 3.0], [0.0, 79.0], 0.0, false),
                        ([-6.5, -5.5, -0.5], [2.0, 3.0, 3.0], [0.0, 79.0], 0.0, true),
                        (
                            [-2.5, -8.5, -5.5],
                            [5.0, 2.0, 0.0],
                            [10.0, 79.0],
                            0.0,
                            false,
                        ),
                    ],
                );
            }
            ("lushsaur", "chestplate", "body") => {
                add_boxes(
                    &mut part.polygons,
                    &[([-5.0, 0.0, -3.0], [10.0, 7.0, 6.0], [36.0, 0.0], 0.1, false)],
                );
                part.children.push(b.part(
                    "shell",
                    [0.0, 24.0, 0.0],
                    [0.0, 0.0, 0.0],
                    &[
                        (
                            [-6.0, -23.0, 2.0],
                            [12.0, 14.0, 2.0],
                            [36.0, 13.0],
                            0.0,
                            false,
                        ),
                        (
                            [-6.0, -25.0, 4.0],
                            [12.0, 16.0, 4.0],
                            [0.0, 36.0],
                            0.0,
                            false,
                        ),
                    ],
                    vec![
                        b.part(
                            "spike",
                            [3.0, -11.0, 9.0],
                            [0.0, 0.0, 0.0],
                            &[([-2.0, -3.0, -1.0], [4.0, 4.0, 2.0], [0.0, 73.0], 0.0, false)],
                            Vec::new(),
                        ),
                        b.part(
                            "spike2",
                            [-3.0, -21.0, 8.0],
                            [0.0, 0.0, 0.0],
                            &[([-2.0, 7.0, 0.0], [4.0, 4.0, 2.0], [12.0, 73.0], 0.0, false)],
                            Vec::new(),
                        ),
                        b.part(
                            "spike3",
                            [3.0, -16.0, 9.0],
                            [0.0, 0.0, 0.0],
                            &[(
                                [-2.0, -3.0, -1.0],
                                [4.0, 4.0, 2.0],
                                [24.0, 73.0],
                                0.0,
                                false,
                            )],
                            Vec::new(),
                        ),
                        b.part(
                            "spike4",
                            [-3.0, -21.0, 8.0],
                            [0.0, 0.0, 0.0],
                            &[([-2.0, 2.0, 0.0], [4.0, 4.0, 2.0], [36.0, 73.0], 0.0, false)],
                            Vec::new(),
                        ),
                        b.part(
                            "spike5",
                            [3.0, -21.0, 9.0],
                            [0.0, 0.0, 0.0],
                            &[(
                                [-2.0, -3.0, -1.0],
                                [4.0, 4.0, 2.0],
                                [48.0, 73.0],
                                0.0,
                                false,
                            )],
                            Vec::new(),
                        ),
                        b.part(
                            "spike6",
                            [-3.0, -21.0, 8.0],
                            [0.0, 0.0, 0.0],
                            &[([-2.0, -3.0, 0.0], [4.0, 4.0, 2.0], [60.0, 73.0], 0.0, false)],
                            Vec::new(),
                        ),
                    ],
                ));
            }
            ("lushsaur", "chestplate", "left_arm") => {
                add_boxes(
                    &mut part.polygons,
                    &[
                        (
                            [-1.5, -2.0, -2.5],
                            [5.0, 12.0, 5.0],
                            [32.0, 39.0],
                            0.0,
                            false,
                        ),
                        (
                            [-2.0, -2.5, -3.0],
                            [6.0, 6.0, 6.0],
                            [64.0, 13.0],
                            0.0,
                            false,
                        ),
                        ([-2.0, -2.5, -3.0], [6.0, 6.0, 6.0], [68.0, 0.0], 0.5, false),
                    ],
                );
            }
            ("lushsaur", "chestplate", "right_arm") => {
                add_boxes(
                    &mut part.polygons,
                    &[
                        (
                            [-4.0, -2.5, -3.0],
                            [6.0, 6.0, 6.0],
                            [68.0, 25.0],
                            0.0,
                            false,
                        ),
                        (
                            [-3.5, -2.0, -2.5],
                            [5.0, 12.0, 5.0],
                            [52.0, 39.0],
                            0.0,
                            false,
                        ),
                    ],
                );
            }
            ("lushsaur", "boots", "left_leg") => {
                add_boxes(
                    &mut part.polygons,
                    &[
                        (
                            [-3.0, 6.35, -3.0],
                            [6.0, 6.0, 6.0],
                            [72.0, 37.0],
                            0.0,
                            false,
                        ),
                        (
                            [-1.0, 10.4, -3.75],
                            [2.0, 2.0, 2.0],
                            [20.0, 79.0],
                            0.0,
                            false,
                        ),
                        (
                            [-1.0, 10.4, 1.75],
                            [2.0, 2.0, 2.0],
                            [28.0, 79.0],
                            0.0,
                            false,
                        ),
                        (
                            [1.75, 10.4, -1.0],
                            [2.0, 2.0, 2.0],
                            [36.0, 79.0],
                            0.0,
                            false,
                        ),
                        (
                            [-3.75, 10.4, -1.0],
                            [2.0, 2.0, 2.0],
                            [44.0, 79.0],
                            0.0,
                            false,
                        ),
                    ],
                );
            }
            ("lushsaur", "boots", "right_leg") => {
                add_boxes(
                    &mut part.polygons,
                    &[
                        ([-3.0, 6.35, -3.0], [6.0, 6.0, 6.0], [72.0, 37.0], 0.0, true),
                        (
                            [-1.0, 10.4, -3.75],
                            [2.0, 2.0, 2.0],
                            [20.0, 79.0],
                            0.0,
                            true,
                        ),
                        ([-1.0, 10.4, 1.75], [2.0, 2.0, 2.0], [28.0, 79.0], 0.0, true),
                        (
                            [-3.75, 10.4, -1.0],
                            [2.0, 2.0, 2.0],
                            [36.0, 79.0],
                            0.0,
                            true,
                        ),
                        ([1.75, 10.4, -1.0], [2.0, 2.0, 2.0], [44.0, 79.0], 0.0, true),
                    ],
                );
            }
            ("lushsaur", "leggings", "body") => {
                add_boxes(
                    &mut part.polygons,
                    &[(
                        [-5.0, 8.0, -3.0],
                        [10.0, 4.0, 6.0],
                        [36.0, 29.0],
                        0.1,
                        false,
                    )],
                );
            }
            ("lushsaur", "leggings", "left_leg") => {
                add_boxes(
                    &mut part.polygons,
                    &[
                        (
                            [-2.5, -0.1, -2.5],
                            [5.0, 12.0, 5.0],
                            [0.0, 56.0],
                            0.0,
                            false,
                        ),
                        (
                            [-2.5, 0.0, -2.5],
                            [5.0, 12.0, 5.0],
                            [20.0, 56.0],
                            0.25,
                            false,
                        ),
                    ],
                );
            }
            ("lushsaur", "leggings", "right_leg") => {
                add_boxes(
                    &mut part.polygons,
                    &[
                        (
                            [-2.5, 0.0, -2.5],
                            [5.0, 12.0, 5.0],
                            [40.0, 56.0],
                            0.25,
                            false,
                        ),
                        (
                            [-2.5, -0.1, -2.5],
                            [5.0, 12.0, 5.0],
                            [60.0, 56.0],
                            0.0,
                            false,
                        ),
                    ],
                );
            }

            // ---------------- ObsidiceratopsArmorModel ----------------
            ("obsidiceratops", "helmet", "head") => {
                add_boxes(
                    &mut part.polygons,
                    &[
                        ([-4.5, -8.5, -4.5], [9.0, 9.0, 9.0], [0.0, 0.0], 0.0, false),
                        (
                            [-1.5, -12.5, -9.5],
                            [3.0, 3.0, 3.0],
                            [36.0, 27.0],
                            0.0,
                            false,
                        ),
                        (
                            [-1.5, -9.5, -9.5],
                            [3.0, 3.0, 9.0],
                            [44.0, 65.0],
                            0.0,
                            false,
                        ),
                    ],
                );
                let frill_body = b.part(
                    "frill_body",
                    [2.5, -9.5, 0.0],
                    [0.0, 0.0, 0.0],
                    &[
                        (
                            [-1.0, -2.0, -1.0],
                            [2.0, 2.0, 2.0],
                            [20.0, 60.0],
                            0.0,
                            false,
                        ),
                        (
                            [-6.0, -2.0, -1.0],
                            [2.0, 2.0, 2.0],
                            [62.0, 40.0],
                            0.0,
                            false,
                        ),
                        (
                            [-9.0, -4.0, -1.0],
                            [13.0, 11.0, 2.0],
                            [32.0, 34.0],
                            0.0,
                            false,
                        ),
                    ],
                    Vec::new(),
                );
                part.children.push(b.part(
                    "frill",
                    [0.0, 0.0, 0.5],
                    [0.0, 0.0, 0.0],
                    &[
                        ([6.5, -5.5, -1.0], [2.0, 2.0, 2.0], [68.0, 0.0], 0.0, false),
                        ([6.5, -9.5, -1.0], [2.0, 2.0, 2.0], [68.0, 0.0], 0.0, false),
                        (
                            [6.5, -13.5, -1.0],
                            [3.0, 2.0, 2.0],
                            [20.0, 52.0],
                            0.0,
                            false,
                        ),
                        ([7.5, -15.5, -1.0], [2.0, 2.0, 2.0], [68.0, 4.0], 0.0, false),
                        (
                            [1.5, -15.5, -1.0],
                            [3.0, 2.0, 2.0],
                            [20.0, 56.0],
                            0.0,
                            false,
                        ),
                        (
                            [-4.5, -15.5, -1.0],
                            [3.0, 2.0, 2.0],
                            [20.0, 56.0],
                            0.0,
                            true,
                        ),
                        ([-9.5, -15.5, -1.0], [2.0, 2.0, 2.0], [68.0, 4.0], 0.0, true),
                        (
                            [-9.5, -13.5, -1.0],
                            [3.0, 2.0, 2.0],
                            [20.0, 52.0],
                            0.0,
                            true,
                        ),
                        ([-8.5, -9.5, -1.0], [2.0, 2.0, 2.0], [68.0, 0.0], 0.0, true),
                        ([-8.5, -5.5, -1.0], [2.0, 2.0, 2.0], [68.0, 0.0], 0.0, true),
                    ],
                    vec![frill_body],
                ));
            }
            ("obsidiceratops", "chestplate", "body") => {
                add_boxes(
                    &mut part.polygons,
                    &[
                        (
                            [-5.0, 0.0, -3.0],
                            [10.0, 12.0, 6.0],
                            [0.0, 34.0],
                            -0.1,
                            false,
                        ),
                        (
                            [-5.5, -0.5, -3.5],
                            [11.0, 9.0, 7.0],
                            [0.0, 18.0],
                            0.0,
                            false,
                        ),
                    ],
                );
            }
            ("obsidiceratops", "chestplate", "left_arm") => {
                add_boxes(
                    &mut part.polygons,
                    &[
                        (
                            [-1.5, -2.5, -2.5],
                            [5.0, 13.0, 5.0],
                            [0.0, 52.0],
                            0.0,
                            false,
                        ),
                        (
                            [-1.75, -2.75, -3.1],
                            [6.1, 11.0, 6.2],
                            [36.0, 10.0],
                            0.0,
                            false,
                        ),
                    ],
                );
            }
            ("obsidiceratops", "chestplate", "right_arm") => {
                add_boxes(
                    &mut part.polygons,
                    &[
                        (
                            [-4.35, -2.75, -3.1],
                            [6.1, 11.0, 6.2],
                            [32.0, 47.0],
                            0.0,
                            false,
                        ),
                        (
                            [-3.5, -2.5, -2.5],
                            [5.0, 13.0, 5.0],
                            [56.0, 47.0],
                            0.0,
                            false,
                        ),
                    ],
                );
                part.children.push(b.part(
                    "group3",
                    [-4.25, -0.75, 0.0],
                    [0.0, 0.0, 0.0],
                    &[(
                        [-2.0, -5.0, -1.0],
                        [2.0, 5.0, 2.0],
                        [48.0, 27.0],
                        0.0,
                        false,
                    )],
                    Vec::new(),
                ));
            }
            ("obsidiceratops", "boots", "left_leg") => {
                add_boxes(
                    &mut part.polygons,
                    &[
                        (
                            [-3.1, 5.15, -3.0],
                            [6.0, 7.0, 6.0],
                            [62.0, 27.0],
                            0.0,
                            false,
                        ),
                        (
                            [-1.1, 0.15, -4.0],
                            [2.0, 2.0, 1.0],
                            [56.0, 27.0],
                            0.0,
                            false,
                        ),
                    ],
                );
            }
            ("obsidiceratops", "boots", "right_leg") => {
                add_boxes(
                    &mut part.polygons,
                    &[
                        (
                            [-2.9, 5.15, -3.0],
                            [6.0, 7.0, 6.0],
                            [20.0, 64.0],
                            0.0,
                            false,
                        ),
                        (
                            [-0.9, 0.15, -4.0],
                            [2.0, 2.0, 1.0],
                            [56.0, 30.0],
                            0.0,
                            false,
                        ),
                    ],
                );
            }
            ("obsidiceratops", "leggings", "body") => {
                add_boxes(
                    &mut part.polygons,
                    &[([-5.0, 8.1, -3.0], [10.0, 4.0, 6.0], [36.0, 0.0], 0.0, false)],
                );
            }
            ("obsidiceratops", "leggings", "left_leg") => {
                add_boxes(
                    &mut part.polygons,
                    &[(
                        [-2.6, 0.1, -2.5],
                        [5.0, 12.0, 5.0],
                        [60.0, 10.0],
                        0.0,
                        false,
                    )],
                );
            }
            ("obsidiceratops", "leggings", "right_leg") => {
                add_boxes(
                    &mut part.polygons,
                    &[([-2.4, 0.1, -2.5], [5.0, 12.0, 5.0], [60.0, 10.0], 0.0, true)],
                );
            }

            // ---------------- SculksaurArmorModel ----------------
            ("sculksaur", "helmet", "head") => {
                add_boxes(
                    &mut part.polygons,
                    &[
                        (
                            [-4.5, -8.45, -4.5],
                            [9.0, 9.0, 9.0],
                            [0.0, 24.0],
                            0.0,
                            false,
                        ),
                        (
                            [-4.5, -14.425, -4.5],
                            [9.0, 15.0, 9.0],
                            [0.0, 0.0],
                            0.25,
                            false,
                        ),
                    ],
                );
                part.children.push(b.part(
                    "jaws",
                    [3.85, -1.65, -6.05],
                    [0.0, 0.0, 0.0],
                    &[
                        (
                            [-7.35, -6.8, -2.45],
                            [7.0, 9.0, 4.0],
                            [68.0, 16.0],
                            0.0,
                            false,
                        ),
                        (
                            [-7.35, -6.81, -2.45],
                            [7.0, 9.0, 5.0],
                            [72.0, 2.0],
                            -0.1,
                            false,
                        ),
                    ],
                    vec![
                        b.part(
                            "lower_teeth_left",
                            [0.0, 0.0, 0.0],
                            [0.0, 0.0, 0.1309],
                            &[(
                                [-0.25, -3.75, -1.1],
                                [0.0, 4.0, 2.0],
                                [40.0, 58.0],
                                0.0,
                                false,
                            )],
                            Vec::new(),
                        ),
                        b.part(
                            "lower_teeth_right",
                            [-7.7, 0.0, 0.0],
                            [0.0, 0.0, -0.1309],
                            &[(
                                [0.25, -3.75, -1.1],
                                [0.0, 4.0, 2.0],
                                [40.0, 58.0],
                                0.0,
                                true,
                            )],
                            Vec::new(),
                        ),
                    ],
                ));
                part.children.push(b.part(
                    "tendrils",
                    [0.0, -2.75, 4.95],
                    [0.0, 0.0, 0.0],
                    &[],
                    vec![
                        b.part(
                            "tendril1",
                            [0.0, 1.65, 0.0],
                            [0.0, 0.0, 0.0],
                            &[(
                                [0.0, -1.35, -0.5],
                                [0.0, 3.0, 3.0],
                                [68.0, 29.0],
                                0.0,
                                false,
                            )],
                            Vec::new(),
                        ),
                        b.part(
                            "tendril2",
                            [0.0, -1.65, 0.0],
                            [0.0, 0.0, 0.0],
                            &[(
                                [0.0, -1.35, -0.5],
                                [0.0, 3.0, 3.0],
                                [68.0, 35.0],
                                0.0,
                                false,
                            )],
                            Vec::new(),
                        ),
                        b.part(
                            "tendril3",
                            [0.0, -4.95, 0.0],
                            [0.0, 0.0, 0.0],
                            &[(
                                [0.0, -1.35, -0.5],
                                [0.0, 3.0, 3.0],
                                [68.0, 41.0],
                                0.0,
                                false,
                            )],
                            Vec::new(),
                        ),
                    ],
                ));
            }
            ("sculksaur", "chestplate", "body") => {
                add_boxes(
                    &mut part.polygons,
                    &[
                        (
                            [-5.0, 9.2, -3.0],
                            [10.0, 4.0, 6.0],
                            [36.0, 34.0],
                            0.1,
                            false,
                        ),
                        (
                            [-5.0, 1.19, -3.0],
                            [10.0, 12.0, 6.0],
                            [36.0, 16.0],
                            0.0,
                            false,
                        ),
                        (
                            [-5.5, 0.35, -3.5],
                            [11.0, 9.0, 7.0],
                            [36.0, 0.0],
                            0.0,
                            false,
                        ),
                    ],
                );
            }
            ("sculksaur", "chestplate", "left_arm") => {
                add_boxes(
                    &mut part.polygons,
                    &[
                        (
                            [-1.5, -1.45, -2.5],
                            [5.0, 13.0, 5.0],
                            [0.0, 42.0],
                            0.2,
                            false,
                        ),
                        (
                            [-1.5, -2.325, -3.0],
                            [6.0, 7.0, 6.0],
                            [44.0, 44.0],
                            0.2,
                            false,
                        ),
                    ],
                );
            }
            ("sculksaur", "chestplate", "right_arm") => {
                add_boxes(
                    &mut part.polygons,
                    &[
                        (
                            [-4.5, -2.325, -3.0],
                            [6.0, 7.0, 6.0],
                            [44.0, 57.0],
                            0.2,
                            false,
                        ),
                        (
                            [-3.5, -1.45, -2.5],
                            [5.0, 13.0, 5.0],
                            [0.0, 42.0],
                            0.2,
                            true,
                        ),
                    ],
                );
            }
            ("sculksaur", "boots", "left_leg") => {
                add_boxes(
                    &mut part.polygons,
                    &[(
                        [-3.0, 4.35, -3.0],
                        [6.0, 8.0, 6.0],
                        [20.0, 44.0],
                        0.1,
                        false,
                    )],
                );
            }
            ("sculksaur", "boots", "right_leg") => {
                add_boxes(
                    &mut part.polygons,
                    &[([-3.0, 4.35, -3.0], [6.0, 8.0, 6.0], [20.0, 44.0], 0.1, true)],
                );
            }
            ("sculksaur", "leggings", "body") => {
                add_boxes(
                    &mut part.polygons,
                    &[(
                        [-5.0, 9.2, -3.0],
                        [10.0, 4.0, 6.0],
                        [36.0, 34.0],
                        0.1,
                        false,
                    )],
                );
            }
            ("sculksaur", "leggings", "left_leg") => {
                add_boxes(
                    &mut part.polygons,
                    &[(
                        [-2.25, 0.09, -2.75],
                        [5.0, 13.0, 5.0],
                        [20.0, 58.0],
                        0.1,
                        false,
                    )],
                );
            }
            ("sculksaur", "leggings", "right_leg") => {
                add_boxes(
                    &mut part.polygons,
                    &[(
                        [-2.25, 0.09, -2.75],
                        [5.0, 13.0, 5.0],
                        [0.0, 60.0],
                        0.1,
                        false,
                    )],
                );
            }

            // ---------------- TherimossArmorModel (and default fallback) ----------------
            (_, "helmet", "head") => {
                add_boxes(
                    &mut part.polygons,
                    &[
                        ([-4.5, -8.5, -4.5], [9.0, 9.0, 9.0], [0.0, 0.0], 0.0, false),
                        (
                            [-4.5, -12.5, -4.5],
                            [9.0, 4.0, 2.0],
                            [60.0, 64.0],
                            0.0,
                            false,
                        ),
                        (
                            [-3.5, -8.5, -11.5],
                            [7.0, 9.0, 7.0],
                            [36.0, 0.0],
                            0.0,
                            false,
                        ),
                    ],
                );
            }
            (_, "chestplate", "body") => {
                add_boxes(
                    &mut part.polygons,
                    &[
                        (
                            [-5.0, -0.2, -3.0],
                            [10.0, 12.0, 6.0],
                            [0.0, 33.0],
                            -0.1,
                            false,
                        ),
                        (
                            [-5.5, -0.5, -3.5],
                            [11.0, 8.0, 7.0],
                            [0.0, 18.0],
                            0.0,
                            false,
                        ),
                    ],
                );
            }
            (_, "chestplate", "left_arm") => {
                add_boxes(
                    &mut part.polygons,
                    &[
                        (
                            [-1.5, -2.5, -2.5],
                            [5.0, 13.0, 5.0],
                            [56.0, 46.0],
                            0.0,
                            true,
                        ),
                        (
                            [-1.75, -2.75, -3.0],
                            [6.0, 12.0, 6.0],
                            [32.0, 46.0],
                            0.0,
                            false,
                        ),
                    ],
                );
            }
            (_, "chestplate", "right_arm") => {
                add_boxes(
                    &mut part.polygons,
                    &[
                        (
                            [-4.25, -2.75, -3.0],
                            [6.0, 12.0, 6.0],
                            [0.0, 51.0],
                            0.0,
                            false,
                        ),
                        (
                            [-3.5, -2.5, -2.5],
                            [5.0, 13.0, 5.0],
                            [56.0, 46.0],
                            0.0,
                            false,
                        ),
                    ],
                );
            }
            (_, "boots", "left_leg") => {
                add_boxes(
                    &mut part.polygons,
                    &[
                        (
                            [-3.0, 5.35, -3.0],
                            [6.0, 7.0, 6.0],
                            [36.0, 16.0],
                            0.0,
                            false,
                        ),
                        ([-2.5, 5.1, -2.5], [5.0, 7.0, 5.0], [64.0, 0.0], 0.0, false),
                    ],
                );
            }
            (_, "boots", "right_leg") => {
                add_boxes(
                    &mut part.polygons,
                    &[
                        ([-2.5, 5.1, -2.5], [5.0, 7.0, 5.0], [64.0, 0.0], 0.0, true),
                        (
                            [-3.0, 5.35, -3.0],
                            [6.0, 7.0, 6.0],
                            [60.0, 16.0],
                            0.0,
                            false,
                        ),
                    ],
                );
            }
            (_, "leggings", "body") => {
                add_boxes(
                    &mut part.polygons,
                    &[(
                        [-5.0, 8.5, -3.51],
                        [10.0, 6.0, 7.0],
                        [32.0, 33.0],
                        0.0,
                        false,
                    )],
                );
            }
            (_, "leggings", "left_leg") => {
                add_boxes(
                    &mut part.polygons,
                    &[(
                        [-2.5, -0.25, -2.5],
                        [5.0, 5.0, 5.0],
                        [40.0, 64.0],
                        0.0,
                        false,
                    )],
                );
            }
            (_, "leggings", "right_leg") => {
                add_boxes(
                    &mut part.polygons,
                    &[(
                        [-2.5, -0.25, -2.5],
                        [5.0, 5.0, 5.0],
                        [40.0, 64.0],
                        0.0,
                        true,
                    )],
                );
            }
            _ => {}
        }
    }
    let mut cloned = base.clone();
    rebuild_part(&mut cloned, dino, slot);
    cloned
}

fn build_mimic_model() -> Part {
    // 1:1 port of Java `artifacts.client.mimic.MimicModel.createLayer()` (64x32):
    // Rendered directly in entity model space (+Y down, y=24 is feet, NO X-180 flip!).
    let mut bottom_polys = Vec::new();
    add_box(
        &mut bottom_polys,
        [64.0, 32.0],
        [-6.0, -4.0, -13.0],
        [12.0, 3.0, 12.0],
        [0.0, 15.0],
        0.0,
        false,
    );
    add_box(
        &mut bottom_polys,
        [64.0, 32.0],
        [-6.0, -1.0, -13.0],
        [12.0, 0.0, 12.0],
        [36.0, 15.0],
        0.02,
        false,
    );
    let mut lid_polys = Vec::new();
    add_box(
        &mut lid_polys,
        [64.0, 32.0],
        [-6.0, 0.0, -13.0],
        [12.0, 3.0, 12.0],
        [0.0, 0.0],
        0.0,
        false,
    );
    add_box(
        &mut lid_polys,
        [64.0, 32.0],
        [-6.0, 0.0, -13.0],
        [12.0, 0.0, 12.0],
        [24.0, 0.0],
        0.02,
        false,
    );
    Part {
        name: "root".to_owned(),
        pose: [0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 1.0, 1.0, 1.0],
        polygons: Vec::new(),
        children: vec![
            Part {
                name: "bottom".to_owned(),
                pose: [0.0, 15.0, 7.0, 0.0, 0.0, 0.0, 1.0, 1.0, 1.0],
                polygons: bottom_polys,
                children: Vec::new(),
            },
            Part {
                name: "lid".to_owned(),
                pose: [0.0, 15.0, 7.0, 0.0, 0.0, 0.0, 1.0, 1.0, 1.0],
                polygons: lid_polys,
                children: Vec::new(),
            },
        ],
    }
}

fn build_mimic_chest_model() -> Part {
    // 1:1 port of Java `MimicChestLayer` + `MimicModel.createChestLayer()` (64x64):
    // `poseStack.mulPose(Axis.XP.rotationDegrees(180)); poseStack.translate(-0.5, -1.5, -0.5);`
    // In pixels: `R_x(PI) * T(-8, -24, -8) == T(-8, 24, 8) * R_x(PI)`.
    // Transforms chest-space `bottom` (y=0..10) to entity-space y=14..24 (on ground) and
    // `lid` (y=9..14) to entity-space y=10..15 (on top), latch at front (-Z), hinge at back (+Z).
    let mut bottom_polys = Vec::new();
    add_box(
        &mut bottom_polys,
        [64.0, 64.0],
        [1.0, -9.0, 0.0],
        [14.0, 10.0, 14.0],
        [0.0, 19.0],
        0.0,
        false,
    );
    let mut lid_polys = Vec::new();
    add_box(
        &mut lid_polys,
        [64.0, 64.0],
        [1.0, 0.0, 0.0],
        [14.0, 5.0, 14.0],
        [0.0, 0.0],
        0.0,
        false,
    );
    add_box(
        &mut lid_polys,
        [64.0, 64.0],
        [7.0, -2.0, 14.0],
        [2.0, 4.0, 1.0],
        [0.0, 0.0],
        0.0,
        false,
    );
    Part {
        name: "root".to_owned(),
        pose: [
            -8.0,
            24.0,
            8.0,
            std::f32::consts::PI,
            0.0,
            0.0,
            1.0,
            1.0,
            1.0,
        ],
        polygons: Vec::new(),
        children: vec![
            Part {
                name: "bottom".to_owned(),
                pose: [0.0, 9.0, 1.0, 0.0, 0.0, 0.0, 1.0, 1.0, 1.0],
                polygons: bottom_polys,
                children: Vec::new(),
            },
            Part {
                name: "lid".to_owned(),
                pose: [0.0, 9.0, 1.0, 0.0, 0.0, 0.0, 1.0, 1.0, 1.0],
                polygons: lid_polys,
                children: Vec::new(),
            },
        ],
    }
}

pub fn model(id: &str) -> Option<std::sync::Arc<Part>> {
    if let Some(cached) = read_registry(|reg| reg.models.get(id).and_then(|s| s.cached.clone())) {
        return Some(cached);
    }
    if let Some(builder) = read_registry(|reg| reg.models.get(id).map(|s| s.builder)) {
        let built = builder();
        return Some(write_registry(|reg| {
            if let Some(slot) = reg.models.get_mut(id) {
                return slot.cached.get_or_insert_with(|| built.clone()).clone();
            }
            built
        }));
    }
    static GRIZZLY: OnceLock<std::sync::Arc<Part>> = OnceLock::new();
    static ROADRUNNER: OnceLock<std::sync::Arc<Part>> = OnceLock::new();
    static CROW: OnceLock<std::sync::Arc<Part>> = OnceLock::new();
    static MIMIC: OnceLock<std::sync::Arc<Part>> = OnceLock::new();
    static MIMIC_CHEST: OnceLock<std::sync::Arc<Part>> = OnceLock::new();
    static GUARDIAN_MINION: OnceLock<std::sync::Arc<Part>> = OnceLock::new();
    static SPIT_PROJ: OnceLock<std::sync::Arc<Part>> = OnceLock::new();

    fn build_spit_proj_model() -> Part {
        let mut polys = Vec::new();
        add_box(
            &mut polys,
            [32.0, 32.0],
            [-2.0, -2.0, -2.0],
            [4.0, 4.0, 4.0],
            [0.0, 0.0],
            0.0,
            false,
        );
        Part {
            name: "root".to_owned(),
            pose: [0.0, 20.0, 0.0, 0.0, 0.0, 0.0, 1.0, 1.0, 1.0],
            polygons: polys,
            children: Vec::new(),
        }
    }

    fn build_guardian_minion_model() -> Part {
        let mut head_polys = Vec::new();
        add_box(
            &mut head_polys,
            [64.0, 64.0],
            [-6.0, -6.0, -8.0],
            [12.0, 12.0, 16.0],
            [0.0, 0.0],
            0.0,
            false,
        );
        add_box(
            &mut head_polys,
            [64.0, 64.0],
            [-8.0, -6.0, -6.0],
            [2.0, 12.0, 12.0],
            [0.0, 28.0],
            0.0,
            false,
        );
        add_box(
            &mut head_polys,
            [64.0, 64.0],
            [6.0, -6.0, -6.0],
            [2.0, 12.0, 12.0],
            [0.0, 28.0],
            0.0,
            true,
        );
        add_box(
            &mut head_polys,
            [64.0, 64.0],
            [-6.0, -8.0, -6.0],
            [12.0, 2.0, 12.0],
            [16.0, 40.0],
            0.0,
            false,
        );
        add_box(
            &mut head_polys,
            [64.0, 64.0],
            [-6.0, 6.0, -6.0],
            [12.0, 2.0, 12.0],
            [16.0, 40.0],
            0.0,
            false,
        );
        let mut eye_polys = Vec::new();
        add_box(
            &mut eye_polys,
            [64.0, 64.0],
            [-1.0, 15.0, -8.25],
            [2.0, 2.0, 1.0],
            [8.0, 0.0],
            0.0,
            false,
        );
        let mut tail_polys = Vec::new();
        add_box(
            &mut tail_polys,
            [64.0, 64.0],
            [-2.0, 14.0, 7.0],
            [4.0, 4.0, 8.0],
            [40.0, 0.0],
            0.0,
            false,
        );
        Part {
            name: "root".to_owned(),
            pose: [0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 1.0, 1.0, 1.0],
            polygons: Vec::new(),
            children: vec![
                Part {
                    name: "head".to_owned(),
                    pose: [0.0, 16.0, 0.0, 0.0, 0.0, 0.0, 1.0, 1.0, 1.0],
                    polygons: head_polys,
                    children: vec![],
                },
                Part {
                    name: "eye".to_owned(),
                    pose: [0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 1.0, 1.0, 1.0],
                    polygons: eye_polys,
                    children: vec![],
                },
                Part {
                    name: "tail".to_owned(),
                    pose: [0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 1.0, 1.0, 1.0],
                    polygons: tail_polys,
                    children: vec![],
                },
            ],
        }
    }

    match id {
        "alexsmobs:grizzly_bear" => Some(
            GRIZZLY
                .get_or_init(|| build_grizzly_bear_model().into())
                .clone(),
        ),
        "alexsmobs:roadrunner" => Some(
            ROADRUNNER
                .get_or_init(|| build_roadrunner_model().into())
                .clone(),
        ),
        "alexsmobs:crow" => Some(CROW.get_or_init(|| build_crow_model().into()).clone()),
        "ec_ad:lushsaur" => Some(astemir::lushsaur_model(false)),
        "ec_ad:lushsaur_baby" => Some(astemir::lushsaur_model(true)),
        "ec_ad:therimoss" => Some(astemir::therimoss_model(false)),
        "ec_ad:therimoss_baby" => Some(astemir::therimoss_model(true)),
        "ec_ad:obsidiceratops" => Some(astemir::obsidiceratops_model(false)),
        "ec_ad:obsidiceratops_baby" => Some(astemir::obsidiceratops_model(true)),
        "ec_ad:sculkraptor" => Some(astemir::sculkraptor_model(false)),
        "ec_ad:sculkraptor_baby" => Some(astemir::sculkraptor_model(true)),
        "ec_ad:sculksaur" => Some(astemir::sculksaur_model()),
        "ec_ad:coralosaur" => Some(astemir::coralosaur_model(false)),
        "ec_ad:coralosaur_baby" => Some(astemir::coralosaur_model(true)),
        "ec_ad:chorusoatl" => Some(astemir::chorusoatl_model(false)),
        "ec_ad:chorusoatl_baby" => Some(astemir::chorusoatl_model(true)),
        "ec_ad:archie" => Some(astemir::archie_model()),
        "ec_ad:sculkraptor_nest" => Some(astemir::sculkraptor_nest_model()),
        "ec_ad:guardian_minion" => Some(
            GUARDIAN_MINION
                .get_or_init(|| build_guardian_minion_model().into())
                .clone(),
        ),
        "ec_ad:chorusoatl_spit" | "ec_ad:sculkraptor_spit" | "ec_ad:pus_tipped_arrow" => Some(
            SPIT_PROJ
                .get_or_init(|| build_spit_proj_model().into())
                .clone(),
        ),
        "artifacts:mimic" => Some(MIMIC.get_or_init(|| build_mimic_model().into()).clone()),
        "artifacts:mimic_chest" => Some(
            MIMIC_CHEST
                .get_or_init(|| build_mimic_chest_model().into())
                .clone(),
        ),
        _ if id.starts_with("dawnera:") => dawnera_geo_model(id),
        _ if id.starts_with("alexscaves:") => alexscaves_models::model(id),
        _ if id.starts_with("relics:") => relics_models::model(id),
        _ if id.starts_with("iceandfire:") => iceandfire_models::model(id),
        _ => pack1_models::model(id)
            .or_else(|| pack2_geo::model(id))
            .or_else(|| pack3_models::model(id)),
    }
}

fn dawnera_geo_model(id: &str) -> Option<std::sync::Arc<Part>> {
    static FALLING_TREE: std::sync::OnceLock<std::sync::Arc<Part>> = std::sync::OnceLock::new();
    let mob = id.strip_prefix("dawnera:")?;
    if let Some(base) = mob.strip_suffix("_baby") {
        let rel = format!("entity/{base}/geo_baby");
        return astemir::model_by_key("dawnera", &rel)
            .or_else(|| astemir::model_by_key("dawnera", &format!("entity/{base}/geo")));
    }
    let key = match mob {
        "pond_snail" => "entity/snail/geo",
        "falling_tree" => {
            return Some(
                FALLING_TREE
                    .get_or_init(|| {
                        Part {
                            name: "root".into(),
                            pose: [0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 1.0, 1.0, 1.0],
                            polygons: Vec::new(),
                            children: Vec::new(),
                        }
                        .into()
                    })
                    .clone(),
            );
        }
        other => {
            let rel = format!("entity/{other}/geo");
            return astemir::model_by_key("dawnera", &rel);
        }
    };
    astemir::model_by_key("dawnera", key)
}

pub fn body(m: &Mob) -> Option<(&'static str, &'static str)> {
    if let Some(f) = read_registry(|reg| reg.entities.get(&m.kind.id).and_then(|e| e.body)) {
        return f(m);
    }
    match m.kind.id.as_str() {
        "alexsmobs:grizzly_bear" => {
            let st = anim_progress(m);
            let tex = if st.freddy {
                "alexsmobs:entity/grizzly_bear_freddy"
            } else {
                "alexsmobs:entity/grizzly_bear"
            };
            Some(("alexsmobs:grizzly_bear#main", tex))
        }
        "alexsmobs:roadrunner" => {
            let st = anim_progress(m);
            let tex = if st.meep {
                "alexsmobs:entity/roadrunner_meep"
            } else {
                "alexsmobs:entity/roadrunner"
            };
            Some(("alexsmobs:roadrunner#main", tex))
        }
        "alexsmobs:crow" => Some(("alexsmobs:crow#main", "alexsmobs:entity/crow")),
        "ec_ad:lushsaur" => Some(if m.is_baby() {
            ("ec_ad:lushsaur_baby#main", "ec_ad:entity/lushsaur_baby")
        } else {
            ("ec_ad:lushsaur#main", "ec_ad:entity/lushsaur")
        }),
        "ec_ad:therimoss" => Some(if m.is_baby() {
            ("ec_ad:therimoss_baby#main", "ec_ad:entity/therimoss_baby")
        } else {
            ("ec_ad:therimoss#main", "ec_ad:entity/therimoss")
        }),
        "ec_ad:obsidiceratops" => Some(if m.is_baby() {
            (
                "ec_ad:obsidiceratops_baby#main",
                "ec_ad:entity/obsidiceratops_baby",
            )
        } else {
            ("ec_ad:obsidiceratops#main", "ec_ad:entity/obsidiceratops")
        }),
        "ec_ad:sculkraptor" => Some(if m.is_baby() {
            (
                "ec_ad:sculkraptor_baby#main",
                "ec_ad:entity/sculkraptor_baby",
            )
        } else {
            ("ec_ad:sculkraptor#main", "ec_ad:entity/sculkraptor")
        }),
        "ec_ad:sculksaur" => Some(("ec_ad:sculksaur#main", "ec_ad:entity/sculksaur")),
        "ec_ad:coralosaur" => Some(if m.is_baby() {
            ("ec_ad:coralosaur_baby#main", "ec_ad:entity/coralosaur_baby")
        } else {
            ("ec_ad:coralosaur#main", "ec_ad:entity/coralosaur")
        }),
        "ec_ad:chorusoatl" => Some(if m.is_baby() {
            ("ec_ad:chorusoatl_baby#main", "ec_ad:entity/chorusoatl_baby")
        } else {
            ("ec_ad:chorusoatl#main", "ec_ad:entity/chorusoatl")
        }),
        "ec_ad:archie" => Some(("ec_ad:archie#main", "ec_ad:entity/archie")),
        "ec_ad:sculkraptor_nest" => Some((
            "ec_ad:sculkraptor_nest#main",
            "ec_ad:entity/sculkraptor_nest",
        )),
        "ec_ad:guardian_minion" => Some(("ec_ad:guardian_minion#main", "entity/guardian/guardian")),
        "ec_ad:chorusoatl_spit" => Some(("ec_ad:chorusoatl_spit#main", "ec_ad:entity/chorusoatl")),
        "ec_ad:sculkraptor_spit" => {
            Some(("ec_ad:sculkraptor_spit#main", "ec_ad:entity/sculkraptor"))
        }
        "ec_ad:pus_tipped_arrow" => {
            Some(("ec_ad:pus_tipped_arrow#main", "entity/projectiles/arrow"))
        }
        "artifacts:mimic" => Some(("artifacts:mimic#main", "artifacts:entity/mimic")),
        "dawnera:aegirocassis" => {
            let tex = match m.id % 3 {
                1 => "dawnera:entity/aegirocassis/red",
                2 => "dawnera:entity/aegirocassis/spotted",
                _ => "dawnera:entity/aegirocassis/green",
            };
            Some(("dawnera:aegirocassis#main", tex))
        }
        "dawnera:alligator_gar" => Some(if m.is_baby() {
            (
                "dawnera:alligator_gar_baby#main",
                "dawnera:entity/alligator_gar/baby",
            )
        } else if m.id & 1 == 1 {
            (
                "dawnera:alligator_gar#main",
                "dawnera:entity/alligator_gar/female",
            )
        } else {
            (
                "dawnera:alligator_gar#main",
                "dawnera:entity/alligator_gar/male",
            )
        }),
        "dawnera:ceratosaurus" => Some(if m.is_baby() {
            (
                "dawnera:ceratosaurus_baby#main",
                "dawnera:entity/ceratosaurus/baby",
            )
        } else if m.id & 1 == 1 {
            (
                "dawnera:ceratosaurus#main",
                "dawnera:entity/ceratosaurus/female",
            )
        } else {
            (
                "dawnera:ceratosaurus#main",
                "dawnera:entity/ceratosaurus/male",
            )
        }),
        "dawnera:coelacanth" => Some(if m.is_baby() {
            (
                "dawnera:coelacanth_baby#main",
                "dawnera:entity/coelacanth/baby",
            )
        } else if m.id & 1 == 1 {
            (
                "dawnera:coelacanth#main",
                "dawnera:entity/coelacanth/female",
            )
        } else {
            ("dawnera:coelacanth#main", "dawnera:entity/coelacanth/male")
        }),
        "dawnera:deinonychus" => Some(if m.is_baby() {
            (
                "dawnera:deinonychus_baby#main",
                "dawnera:entity/deinonychus/baby",
            )
        } else if m.id & 1 == 1 {
            (
                "dawnera:deinonychus#main",
                "dawnera:entity/deinonychus/female",
            )
        } else {
            (
                "dawnera:deinonychus#main",
                "dawnera:entity/deinonychus/male",
            )
        }),
        "dawnera:diabloceratops" => Some(if m.is_baby() {
            (
                "dawnera:diabloceratops_baby#main",
                "dawnera:entity/diabloceratops/baby",
            )
        } else if m.id & 1 == 1 {
            (
                "dawnera:diabloceratops#main",
                "dawnera:entity/diabloceratops/female",
            )
        } else {
            (
                "dawnera:diabloceratops#main",
                "dawnera:entity/diabloceratops/male",
            )
        }),
        "dawnera:dimorphodon" => Some(if m.is_baby() {
            (
                "dawnera:dimorphodon_baby#main",
                if m.id & 1 == 1 {
                    "dawnera:entity/dimorphodon/baby_1"
                } else {
                    "dawnera:entity/dimorphodon/baby_0"
                },
            )
        } else {
            let tex = match m.id & 3 {
                1 => "dawnera:entity/dimorphodon/male_1",
                2 => "dawnera:entity/dimorphodon/female_0",
                3 => "dawnera:entity/dimorphodon/female_1",
                _ => "dawnera:entity/dimorphodon/male_0",
            };
            ("dawnera:dimorphodon#main", tex)
        }),
        "dawnera:diplocaulus" => Some(if m.is_baby() {
            (
                "dawnera:diplocaulus_baby#main",
                "dawnera:entity/diplocaulus/baby",
            )
        } else if m.id & 1 == 1 {
            (
                "dawnera:diplocaulus#main",
                "dawnera:entity/diplocaulus/female",
            )
        } else {
            (
                "dawnera:diplocaulus#main",
                "dawnera:entity/diplocaulus/male",
            )
        }),
        "dawnera:diplorang" => Some((
            "dawnera:diplorang#main",
            "dawnera:entity/diplorang/diplorang",
        )),
        "dawnera:dodo" => Some(if m.is_baby() {
            ("dawnera:dodo_baby#main", "dawnera:entity/dodo/baby")
        } else if m.id & 1 == 1 {
            ("dawnera:dodo#main", "dawnera:entity/dodo/female")
        } else {
            ("dawnera:dodo#main", "dawnera:entity/dodo/male")
        }),
        "dawnera:dunkleosteus" => Some(if m.is_baby() {
            (
                "dawnera:dunkleosteus_baby#main",
                "dawnera:entity/dunkleosteus/baby",
            )
        } else if m.id & 1 == 1 {
            (
                "dawnera:dunkleosteus#main",
                "dawnera:entity/dunkleosteus/female",
            )
        } else {
            (
                "dawnera:dunkleosteus#main",
                "dawnera:entity/dunkleosteus/male",
            )
        }),
        "dawnera:falling_tree" => Some(("dawnera:falling_tree#main", "block/oak_log")),
        "dawnera:mixosaurus" => Some(if m.is_baby() {
            (
                "dawnera:mixosaurus_baby#main",
                "dawnera:entity/mixosaurus/baby",
            )
        } else if m.id & 1 == 1 {
            (
                "dawnera:mixosaurus#main",
                "dawnera:entity/mixosaurus/female",
            )
        } else {
            ("dawnera:mixosaurus#main", "dawnera:entity/mixosaurus/male")
        }),
        "dawnera:pond_snail" | "dawnera:snail" => {
            Some(("dawnera:snail#main", "dawnera:entity/snail/snail"))
        }
        "dawnera:psittacosaurus" => Some(if m.is_baby() {
            (
                "dawnera:psittacosaurus_baby#main",
                "dawnera:entity/psittacosaurus/baby",
            )
        } else if m.id & 1 == 1 {
            (
                "dawnera:psittacosaurus#main",
                "dawnera:entity/psittacosaurus/female",
            )
        } else {
            (
                "dawnera:psittacosaurus#main",
                "dawnera:entity/psittacosaurus/male",
            )
        }),
        "dawnera:sabertooth_salmon" => Some(if m.is_baby() {
            (
                "dawnera:sabertooth_salmon_baby#main",
                "dawnera:entity/sabertooth_salmon/baby",
            )
        } else if m.id & 1 == 1 {
            (
                "dawnera:sabertooth_salmon#main",
                "dawnera:entity/sabertooth_salmon/female",
            )
        } else {
            (
                "dawnera:sabertooth_salmon#main",
                "dawnera:entity/sabertooth_salmon/male",
            )
        }),
        "dawnera:sachicasaurus" => Some(if m.is_baby() {
            (
                "dawnera:sachicasaurus_baby#main",
                "dawnera:entity/sachicasaurus/baby",
            )
        } else if m.id & 1 == 1 {
            (
                "dawnera:sachicasaurus#main",
                "dawnera:entity/sachicasaurus/female",
            )
        } else {
            (
                "dawnera:sachicasaurus#main",
                "dawnera:entity/sachicasaurus/male",
            )
        }),
        "dawnera:struthiomimus" => Some(if m.is_baby() {
            (
                "dawnera:struthiomimus_baby#main",
                "dawnera:entity/struthiomimus/baby",
            )
        } else if m.id & 1 == 1 {
            (
                "dawnera:struthiomimus#main",
                "dawnera:entity/struthiomimus/female",
            )
        } else {
            (
                "dawnera:struthiomimus#main",
                "dawnera:entity/struthiomimus/male",
            )
        }),
        "dawnera:sturgeon" => Some(if m.is_baby() {
            ("dawnera:sturgeon_baby#main", "dawnera:entity/sturgeon/baby")
        } else if m.id & 1 == 1 {
            ("dawnera:sturgeon#main", "dawnera:entity/sturgeon/female")
        } else {
            ("dawnera:sturgeon#main", "dawnera:entity/sturgeon/male")
        }),
        "dawnera:torvosaurus" => Some(if m.is_baby() {
            (
                "dawnera:torvosaurus_baby#main",
                "dawnera:entity/torvosaurus/baby",
            )
        } else if m.id & 1 == 1 {
            (
                "dawnera:torvosaurus#main",
                "dawnera:entity/torvosaurus/female",
            )
        } else {
            (
                "dawnera:torvosaurus#main",
                "dawnera:entity/torvosaurus/male",
            )
        }),
        "dawnera:triceratops" => Some(if m.is_baby() {
            (
                "dawnera:triceratops_baby#main",
                "dawnera:entity/triceratops/baby",
            )
        } else if m.id & 1 == 1 {
            (
                "dawnera:triceratops#main",
                "dawnera:entity/triceratops/female",
            )
        } else {
            (
                "dawnera:triceratops#main",
                "dawnera:entity/triceratops/male",
            )
        }),
        "dawnera:tyrannosaurus" => Some(if m.is_baby() {
            (
                "dawnera:tyrannosaurus_baby#main",
                "dawnera:entity/tyrannosaurus/baby",
            )
        } else if m.id & 1 == 1 {
            (
                "dawnera:tyrannosaurus#main",
                "dawnera:entity/tyrannosaurus/female",
            )
        } else {
            (
                "dawnera:tyrannosaurus#main",
                "dawnera:entity/tyrannosaurus/male",
            )
        }),
        "dawnera:worm" => Some(("dawnera:worm#main", "dawnera:entity/worm/worm")),
        _ if m.kind.id.starts_with("alexscaves:") => alexscaves_models::body(m),
        _ if m.kind.id.starts_with("relics:") => relics_models::body(m),
        _ if m.kind.id.starts_with("iceandfire:") => iceandfire_models::body(m),
        _ => pack1_models::body(m)
            .or_else(|| pack2_geo::body(m))
            .or_else(|| pack3_models::body(m)),
    }
}

/// `AMRenderTypes` rainbow & pride glint tint helpers (`cj_rainbow_glint`, `rainbow_glint`, `trans_glint`, `nonbi_glint`, `bi_glint`).
#[inline]
pub fn am_rainbow_glint_rgb(kind: &str, age: f32) -> [f32; 3] {
    let t = (age * 0.08).sin() * 0.5 + 0.5;
    match kind {
        "cj_rainbow_glint" | "rainbow_glint" => [
            (age * 0.1).sin() * 0.5 + 0.5,
            (age * 0.1 + 2.094).sin() * 0.5 + 0.5,
            (age * 0.1 + 4.188).sin() * 0.5 + 0.5,
        ],
        "trans_glint" => [0.36 + 0.6 * t, 0.81 + 0.15 * t, 0.98],
        "nonbi_glint" => [
            0.99 * (1.0 - t) + 0.61 * t,
            0.96 * (1.0 - t) + 0.35 * t,
            0.2 * (1.0 - t) + 0.82 * t,
        ],
        "bi_glint" => [0.84, 0.02 + 0.4 * t, 0.44 + 0.5 * t],
        _ => [1.0, 1.0, 1.0],
    }
}

/// Exact 1:1 port of `SculksaurClient.lambda$setupModel$2` (`ColorComponent$Dynamic.alpha`):
/// gentle idle breathing (`cos(age * 0.06) * 0.35 + 0.45`), roaring surge (`0.7s..=4.7s` with
/// cubic-out ramp, sine-in fade, and `0.85 + 0.15 * sin(age * 1.2)` vibration), and intense
/// glow pulse during `SCULK_EXPLOSION`.
pub fn sculksaur_glow_alpha(m: &Mob) -> f32 {
    let age = m.age as f32;
    let (act_id, act_tick, _, _) = astemir::ec_ad_anim::unpack_action(m.extra.ints[3]);
    if act_id == astemir::ec_ad_anim::SCULK_ROAR {
        let t_sec = act_tick as f32 / 20.0;
        if (0.7..=4.7).contains(&t_sec) {
            let u = (t_sec - 0.7) / 4.0;
            let env = if u < 0.15 {
                let x = (u / 0.15).clamp(0.0, 1.0);
                1.0 - (1.0 - x).powi(3)
            } else if u > 0.8 {
                let x = ((1.0 - u) / 0.2).clamp(0.0, 1.0);
                1.0 - (x * std::f32::consts::FRAC_PI_2).cos()
            } else {
                1.0
            };
            let pulse = 0.85 + 0.15 * (age * 1.2).sin();
            return (env * pulse).clamp(0.0, 1.0);
        }
    } else if act_id == astemir::ec_ad_anim::SCULK_EXPLOSION {
        return (0.88 + 0.12 * (age * 1.6).sin()).clamp(0.0, 1.0);
    }
    ((age * 0.06).cos() * 0.35 + 0.45).clamp(0.0, 1.0)
}

/// Exact 1:1 port of `ObsidiceratopsClient` dynamic lava/ember glow alpha (`ColorComponent$Dynamic.alpha`).
pub fn obsidiceratops_glow_alpha(m: &Mob) -> f32 {
    let age = m.age as f32;
    if m.is_baby() {
        return (0.84 + 0.16 * (age * 0.08).sin()).clamp(0.0, 1.0);
    }
    match m.extra.ints[2] {
        1 => (0.55 + 0.25 * (age * 0.11).cos()).clamp(0.0, 1.0),
        2 => 0.0,
        _ => (0.86 + 0.14 * (age * 0.07).sin()).clamp(0.0, 1.0),
    }
}

#[inline]
fn alpha_white_abgr(alpha: f32) -> u32 {
    (((alpha.clamp(0.0, 1.0) * 255.0).round() as u32).clamp(1, 255) << 24) | 0x00FF_FFFF
}

/// Citadel/Alex's Mobs & AstemirLib overlay render layers (`LayerGrizzlyHoney`, `RenderGrizzlyBear.LayerSnow`,
/// `ADRenderTypes` `translucent_eyes` / `eyes_no_cull` / `eyes_alpha_transparency`, and `BloomPass` glow layers).
pub fn layers(m: &Mob) -> Vec<super::render::Layer> {
    if let Some(f) = read_registry(|reg| reg.entities.get(&m.kind.id).and_then(|e| e.layers)) {
        return f(m);
    }
    let mut out = Vec::new();
    if m.kind.id == "ec_ad:therimoss" && !m.is_baby() && m.extra.ints[2] > 0 {
        let claw_tex = match m.extra.ints[2] {
            1 => Some("ec_ad:entity/claw_copper"),
            2 => Some("ec_ad:entity/claw_iron"),
            3 => Some("ec_ad:entity/claw_gold"),
            4 => Some("ec_ad:entity/claw_diamond"),
            5 => Some("ec_ad:entity/claw_netherite"),
            _ => None,
        };
        if let Some(tex) = claw_tex {
            out.push(super::render::Layer {
                model: "ec_ad:therimoss#main".into(),
                texture: tex.into(),
                color: 0xFFFF_FFFF,
                full_bright: false,
                scroll: 0.0,
                bloom_pass: false,
                translucent_eyes: false,
            });
        }
        return out;
    }
    if m.kind.id == "ec_ad:obsidiceratops" {
        let glow_alpha = obsidiceratops_glow_alpha(m);
        if m.is_baby() {
            out.push(super::render::Layer {
                model: "ec_ad:obsidiceratops_baby#main".into(),
                texture: "ec_ad:entity/obsidiceratops_baby_glow".into(),
                color: alpha_white_abgr(glow_alpha),
                full_bright: true,
                scroll: 0.0,
                bloom_pass: true,
                translucent_eyes: true,
            });
        } else {
            match m.extra.ints[2] {
                1 => out.push(super::render::Layer {
                    model: "ec_ad:obsidiceratops#main".into(),
                    texture: "ec_ad:entity/lava_low".into(),
                    color: alpha_white_abgr(glow_alpha),
                    full_bright: true,
                    scroll: 0.0,
                    bloom_pass: true,
                    translucent_eyes: true,
                }),
                2 => out.push(super::render::Layer {
                    model: "ec_ad:obsidiceratops#main".into(),
                    texture: "ec_ad:entity/lava_empty".into(),
                    color: 0xFFFF_FFFF,
                    full_bright: false,
                    scroll: 0.0,
                    bloom_pass: false,
                    translucent_eyes: false,
                }),
                _ => out.push(super::render::Layer {
                    model: "ec_ad:obsidiceratops#main".into(),
                    texture: "ec_ad:entity/obsidiceratops_glow".into(),
                    color: alpha_white_abgr(glow_alpha),
                    full_bright: true,
                    scroll: 0.0,
                    bloom_pass: true,
                    translucent_eyes: true,
                }),
            }
        }
        return out;
    }
    if m.kind.id == "ec_ad:sculksaur" {
        let glow_alpha = sculksaur_glow_alpha(m);
        out.push(super::render::Layer {
            model: "ec_ad:sculksaur#main".into(),
            texture: "ec_ad:entity/sculksaur_glow".into(),
            color: alpha_white_abgr(glow_alpha),
            full_bright: true,
            scroll: 0.0,
            bloom_pass: true,
            translucent_eyes: true,
        });
        return out;
    }
    if m.kind.id.starts_with("dawnera:") {
        // Real `TDESaddleLayer`, `TDEArmorLayer`, `TDENightEyesLayer`, `TDEBloodLayer`, `TDEPassengerLayer`
        if let Some(mob) = m.kind.id.strip_prefix("dawnera:") {
            let model_key = format!("dawnera:{mob}#main");
            if !m.is_baby()
                && matches!(
                    mob,
                    "ceratosaurus" | "diabloceratops" | "triceratops" | "tyrannosaurus"
                )
            {
                if m.extra.saddled() {
                    out.push(super::render::Layer {
                        model: model_key.clone().into(),
                        texture: format!("dawnera:entity/{mob}/saddle_0").into(),
                        color: 0xFFFF_FFFF,
                        full_bright: false,
                        scroll: 0.0,
                        bloom_pass: false,
                        translucent_eyes: false,
                    });
                }
                if m.extra.ints[1] > 0 {
                    out.push(super::render::Layer {
                        model: model_key.clone().into(),
                        texture: format!("dawnera:entity/{mob}/armor_0").into(),
                        color: 0xFFFF_FFFF,
                        full_bright: false,
                        scroll: 0.0,
                        bloom_pass: false,
                        translucent_eyes: false,
                    });
                }
            }
            // `TDENightEyesLayer` + `TDERenderTypes` (`eyes_transparent`, `eyes_transparent_no_cull`)
            // + `TDERenderUtils` / `TDEShaders` emissive glow for Dimorphodon nocturnal eyes.
            if mob == "dimorphodon" {
                let eyes_transparent = super::render::Layer {
                    model: if m.is_baby() {
                        "dawnera:dimorphodon_baby#main".into()
                    } else {
                        model_key.clone().into()
                    },
                    texture: if m.is_baby() {
                        "dawnera:entity/dimorphodon/eyes_baby"
                    } else {
                        "dawnera:entity/dimorphodon/eyes"
                    }
                    .into(),
                    color: 0xFFFF_FFFF,
                    full_bright: true,
                    scroll: 0.0,
                    bloom_pass: true,
                    translucent_eyes: true,
                };
                out.push(eyes_transparent);
            }
            // `TDEBloodLayer` (`bright_translucent_transparency`): wounded dinos render pulsing crimson blood tint
            if (m.hurt_time > 0 || (m.health > 0.0 && m.health < m.attrs.max_health * 0.45))
                && let Some((body_model, base_tex)) = body(m)
            {
                let wound_ratio =
                    (1.0 - (m.health / m.attrs.max_health.max(1.0))).clamp(0.25, 0.85);
                let alpha = (wound_ratio * 130.0) as u32;
                let bright_translucent_transparency = (alpha << 24) | 0x001A_1AA8;
                out.push(super::render::Layer {
                    model: body_model.into(),
                    texture: base_tex.into(),
                    color: bright_translucent_transparency,
                    full_bright: false,
                    scroll: 0.0,
                    bloom_pass: false,
                    translucent_eyes: true,
                });
            }
        }
        return out;
    }
    // Artifacts `MimicChestLayer`: renders the outer chest shell over the Mimic jaw model.
    if m.kind.id == "artifacts:mimic" {
        out.push(super::render::Layer {
            model: "artifacts:mimic_chest#main".into(),
            texture: "entity/chest/normal".into(),
            color: 0xFFFF_FFFF,
            full_bright: false,
            scroll: 0.0,
            bloom_pass: false,
            translucent_eyes: false,
        });
        return out;
    }
    if m.kind.id == "alexsmobs:grizzly_bear" {
        let st = anim_progress(m);
        if st.honey {
            out.push(super::render::Layer {
                model: "alexsmobs:grizzly_bear#main".into(),
                texture: "alexsmobs:entity/grizzly_bear_honey".into(),
                color: 0xFFFF_FFFF,
                full_bright: false,
                scroll: 0.0,
                bloom_pass: false,
                translucent_eyes: false,
            });
        }
        if st.snowy {
            out.push(super::render::Layer {
                model: "alexsmobs:grizzly_bear#main".into(),
                texture: "alexsmobs:entity/grizzly_bear_snowy".into(),
                color: 0xFFFF_FFFF,
                full_bright: false,
                scroll: 0.0,
                bloom_pass: false,
                translucent_eyes: false,
            });
        }
        if m.extra.variant == 4 && m.age % 6 <= 2 {
            out.push(super::render::Layer {
                model: "alexsmobs:grizzly_bear#main".into(),
                texture: "alexsmobs:entity/grizzly_bear_freddy_eyes".into(),
                color: 0x1AFF_FFFF,
                full_bright: true,
                scroll: 0.0,
                bloom_pass: false,
                translucent_eyes: false,
            });
        }
        return out;
    }
    if m.kind.id == "alexsmobs:warped_toad" && !m.extra.flag {
        let alpha = (0.75 + ((m.age as f32 * 0.2).cos() + 1.0) * 0.125).clamp(0.0, 1.0);
        let a_u32 = ((alpha * 255.0).round() as u32) << 24;
        let dyn_color = a_u32 | 0x00FF_FFFF;
        return vec![if m.extra.flag2 {
            crate::mobs::render::Layer {
                model: "alexsmobs:warped_toad#main".into(),
                texture: "alexsmobs:entity/warped_toad_glow_blink".into(),
                color: dyn_color,
                full_bright: true,
                scroll: 0.0,
                bloom_pass: false,
                translucent_eyes: true,
            }
        } else {
            crate::mobs::render::Layer {
                model: "alexsmobs:warped_toad#main".into(),
                texture: "alexsmobs:entity/warped_toad_glow".into(),
                color: dyn_color,
                full_bright: true,
                scroll: 0.0,
                bloom_pass: false,
                translucent_eyes: true,
            }
        }];
    }
    if m.kind.id.starts_with("alexscaves:") {
        return alexscaves_models::layers(m);
    }
    if m.kind.id.starts_with("iceandfire:") {
        return iceandfire_models::layers(m);
    }
    let mut layers = pack1_models::layers(m);
    if layers.is_empty() && m.kind.id.starts_with("alexsmobs:") {
        layers = pack3_models::layers(m);
    }
    layers
}

// ---------------------------------------------------------------------------
// Citadel Animation Engine (exact 1:1 port of AdvancedModelBox,
// AdvancedEntityModel, and ModelAnimator from AlexModGuy/Citadel)
// ---------------------------------------------------------------------------

#[inline]
pub fn rad(deg: f32) -> f32 {
    deg * (PI / 180.0)
}

#[inline]
fn lerp(prev: f32, curr: f32, partial: f32) -> f32 {
    prev + (curr - prev) * partial
}

/// Exact port of `AdvancedModelBox.calculateRotation`:
/// `float rotation = (Mth.cos(f * speed + offset) * degree * f1) + (weight * f1);`
/// `return invert ? -rotation : rotation;`
#[inline]
pub fn calculate_rotation(
    speed: f32,
    degree: f32,
    invert: bool,
    offset: f32,
    weight: f32,
    f: f32,
    f1: f32,
) -> f32 {
    let rotation = (f * speed + offset).cos() * degree * f1 + weight * f1;
    if invert { -rotation } else { rotation }
}

/// Exact port of Alex's Caves `ACMath.walkValue(limbSwing, limbSwingAmount, speed, offset, degree, invert)`.
#[inline]
pub fn walk_value(
    limb_swing: f32,
    limb_swing_amount: f32,
    speed: f32,
    offset: f32,
    degree: f32,
    invert: bool,
) -> f32 {
    let v = (f64::from(limb_swing * speed + offset).cos()
        * f64::from(degree)
        * f64::from(limb_swing_amount)) as f32;
    if invert { -v } else { v }
}

/// `AdvancedEntityModel.walk`: rotates `part` along the X axis (`rotateAngleX`).
#[inline]
#[allow(clippy::too_many_arguments)]
pub fn walk(
    p: &mut Poses,
    part: &str,
    speed: f32,
    degree: f32,
    invert: bool,
    offset: f32,
    weight: f32,
    f: f32,
    f1: f32,
) {
    p.get(part)[3] += calculate_rotation(speed, degree, invert, offset, weight, f, f1);
}

/// `AdvancedEntityModel.swing`: rotates `part` along the Y axis (`rotateAngleY`).
#[inline]
#[allow(clippy::too_many_arguments)]
pub fn swing(
    p: &mut Poses,
    part: &str,
    speed: f32,
    degree: f32,
    invert: bool,
    offset: f32,
    weight: f32,
    f: f32,
    f1: f32,
) {
    p.get(part)[4] += calculate_rotation(speed, degree, invert, offset, weight, f, f1);
}

/// `AdvancedEntityModel.flap`: rotates `part` along the Z axis (`rotateAngleZ`).
#[inline]
#[allow(clippy::too_many_arguments)]
pub fn flap(
    p: &mut Poses,
    part: &str,
    speed: f32,
    degree: f32,
    invert: bool,
    offset: f32,
    weight: f32,
    f: f32,
    f1: f32,
) {
    p.get(part)[5] += calculate_rotation(speed, degree, invert, offset, weight, f, f1);
}

/// `AdvancedEntityModel.bob`: translates `part` along Y (`rotationPointY`).
#[inline]
pub fn bob(p: &mut Poses, part: &str, speed: f32, degree: f32, bounce: bool, f: f32, f1: f32) {
    let val = if bounce {
        -(f * speed).sin().abs() * f1 * degree
    } else {
        (f * speed).sin() * f1 * degree - f1 * degree
    };
    p.get(part)[1] += val;
}

/// `AdvancedEntityModel.chainWave`: wave motion along X across chained body/tail segments.
#[inline]
#[allow(clippy::too_many_arguments)]
pub fn chain_wave(
    p: &mut Poses,
    parts: &[&str],
    speed: f32,
    degree: f32,
    root_offset: f64,
    f: f32,
    f1: f32,
) {
    let number_of_segments = parts.len() as f32;
    let offset =
        ((root_offset * std::f64::consts::PI) / f64::from(2.0 * number_of_segments)) as f32;
    for (i, part) in parts.iter().enumerate() {
        p.get(part)[3] += calculate_rotation(speed, degree, false, offset * i as f32, 0.0, f, f1);
    }
}

/// `AdvancedEntityModel.chainSwing`: swing motion along Y across chained body/tail segments.
#[inline]
#[allow(clippy::too_many_arguments)]
pub fn chain_swing(
    p: &mut Poses,
    parts: &[&str],
    speed: f32,
    degree: f32,
    root_offset: f64,
    f: f32,
    f1: f32,
) {
    let number_of_segments = parts.len() as f32;
    let offset =
        ((root_offset * std::f64::consts::PI) / f64::from(2.0 * number_of_segments)) as f32;
    for (i, part) in parts.iter().enumerate() {
        p.get(part)[4] += calculate_rotation(speed, degree, false, offset * i as f32, 0.0, f, f1);
    }
}

/// `AdvancedEntityModel.chainFlap`: flap motion along Z across chained segments.
#[inline]
#[allow(clippy::too_many_arguments)]
pub fn chain_flap(
    p: &mut Poses,
    parts: &[&str],
    speed: f32,
    degree: f32,
    root_offset: f64,
    f: f32,
    f1: f32,
) {
    let number_of_segments = parts.len() as f32;
    let offset =
        ((root_offset * std::f64::consts::PI) / f64::from(2.0 * number_of_segments)) as f32;
    for (i, part) in parts.iter().enumerate() {
        p.get(part)[5] += calculate_rotation(speed, degree, false, offset * i as f32, 0.0, f, f1);
    }
}

/// `AdvancedEntityModel.faceTarget`: distributes look yaw/pitch evenly across `parts`
/// (`actualRotationDivisor = rotationDivisor * boxes.length`, exactly like Java).
#[inline]
pub fn face_target(p: &mut Poses, yaw: f32, pitch: f32, divisor: f32, parts: &[&str]) {
    let actual = divisor * parts.len() as f32;
    if actual == 0.0 {
        return;
    }
    let f = rad(yaw) / actual;
    let f1 = rad(pitch) / actual;
    for part in parts {
        let pose = p.get(part);
        pose[4] += f;
        pose[3] += f1;
    }
}

/// `AdvancedEntityModel.progressRotationPrev`.
#[inline]
pub fn progress_rotation_prev(
    p: &mut Poses,
    part: &str,
    progress: f32,
    rx: f32,
    ry: f32,
    rz: f32,
    max_progress: f32,
) {
    if progress == 0.0 || max_progress == 0.0 {
        return;
    }
    let ratio = progress / max_progress;
    let pose = p.get(part);
    pose[3] += ratio * rx;
    pose[4] += ratio * ry;
    pose[5] += ratio * rz;
}

/// `AdvancedEntityModel.progressPositionPrev`.
#[inline]
pub fn progress_position_prev(
    p: &mut Poses,
    part: &str,
    progress: f32,
    x: f32,
    y: f32,
    z: f32,
    max_progress: f32,
) {
    if progress == 0.0 || max_progress == 0.0 {
        return;
    }
    let ratio = progress / max_progress;
    let pose = p.get(part);
    pose[0] += ratio * x;
    pose[1] += ratio * y;
    pose[2] += ratio * z;
}

/// Interpolated Citadel `flyProgress` (`prevFlyProgress -> flyProgress` at `partialTick`),
/// normalized to `0.0..=1.0` (`5.0` is fully airborne in Citadel).
pub(super) fn smooth_fly_progress(m: &Mob, s: &State) -> f32 {
    let st = anim_progress(m);
    (lerp(st.prev_fly, st.fly, s.partial) / 5.0).clamp(0.0, 1.0)
}

/// Interpolated Citadel `sitProgress`, normalized to `0.0..=1.0`.
pub(super) fn smooth_sit_progress(m: &Mob, s: &State) -> f32 {
    let st = anim_progress(m);
    (lerp(st.prev_sit, st.sit, s.partial) / 5.0).clamp(0.0, 1.0)
}

/// Interpolated Citadel `swimProgress`, normalized to `0.0..=1.0`.
pub(super) fn smooth_swim_progress(m: &Mob, s: &State) -> f32 {
    let st = anim_progress(m);
    (lerp(st.prev_swim, st.swim, s.partial) / 5.0).clamp(0.0, 1.0)
}

/// `groundProgress = 5.0 - flyProgress` (how Alex's Mobs models derive it), normalized.
pub(super) fn smooth_ground_progress(m: &Mob, s: &State) -> f32 {
    1.0 - smooth_fly_progress(m, s)
}

#[inline]
fn step_progress(value: f32, up: bool) -> f32 {
    if up {
        (value + 1.0).min(5.0)
    } else {
        (value - 1.0).max(0.0)
    }
}

/// Steps the shared Citadel `flyProgress` / `sitProgress` / `swimProgress` counters by at most
/// one unit per gameplay tick (`0.0..=5.0`), mirroring `EntityAnimatable.tick()` in Citadel.
/// `alexsmobs:` mobs tick their own progress in `builtin_alexs_mobs`, so they are left alone.
pub fn tick_smooth_citadel_progress(m: &mut Mob, is_flyer: bool) {
    if m.kind.id.starts_with("alexsmobs:") {
        return;
    }
    let mut st = anim_progress(m);
    st.prev_fly = st.fly;
    st.prev_sit = st.sit;
    st.prev_swim = st.swim;
    // A knockback hop (`hurt_time > 0` with a short fall) is not flight: Java keeps the
    // ground progress there, so the wings must not snap up when the mob is hit.
    let knocked_up = m.hurt_time > 0 && m.fall_distance < 0.75;
    let flying = is_flyer && !m.on_ground && !m.fluids.in_water && !knocked_up;
    st.fly = step_progress(st.fly, flying);
    st.sit = step_progress(st.sit, m.extra.sitting);
    st.swim = step_progress(st.swim, m.fluids.in_water);
    set_anim_progress(m.id, st);
}

/// Exact port of Citadel's `ModelAnimator` (`com.github.alexthe666.citadel.client.model.ModelAnimator`),
/// including `sin(tick * PI / 2)` easing, `partialTick` interpolation, `rotate`, `move_part`,
/// `start_keyframe`, `set_static_keyframe`, and `reset_keyframe`.
pub struct ModelAnimator<'a> {
    poses: &'a mut Poses,
    anim_tick: i32,
    partial_tick: f32,
    temp_tick: i32,
    prev_temp_tick: i32,
    transform: HashMap<&'static str, [f32; 6]>,
    prev_transform: HashMap<&'static str, [f32; 6]>,
}

impl<'a> ModelAnimator<'a> {
    pub fn new(poses: &'a mut Poses, anim_tick: i32, partial_tick: f32) -> Self {
        Self {
            poses,
            anim_tick,
            partial_tick,
            temp_tick: 0,
            prev_temp_tick: 0,
            transform: HashMap::new(),
            prev_transform: HashMap::new(),
        }
    }

    pub fn start_keyframe(&mut self, duration: i32) {
        self.prev_temp_tick = self.temp_tick;
        self.temp_tick += duration;
    }

    pub fn set_static_keyframe(&mut self, duration: i32) {
        self.start_keyframe(duration);
        self.end_keyframe_inner(true);
    }

    pub fn reset_keyframe(&mut self, duration: i32) {
        self.start_keyframe(duration);
        self.end_keyframe_inner(false);
    }

    pub fn rotate(&mut self, part: &'static str, x: f32, y: f32, z: f32) {
        let entry = self.transform.entry(part).or_insert([0.0; 6]);
        entry[3] += x;
        entry[4] += y;
        entry[5] += z;
    }

    pub fn move_part(&mut self, part: &'static str, x: f32, y: f32, z: f32) {
        let entry = self.transform.entry(part).or_insert([0.0; 6]);
        entry[0] += x;
        entry[1] += y;
        entry[2] += z;
    }

    pub fn end_keyframe(&mut self) {
        self.end_keyframe_inner(false);
    }

    fn end_keyframe_inner(&mut self, stationary: bool) {
        let duration = self.temp_tick - self.prev_temp_tick;
        if duration > 0 && self.anim_tick >= self.prev_temp_tick && self.anim_tick < self.temp_tick
        {
            if stationary {
                for (&part, tr) in &self.prev_transform {
                    let pose = self.poses.get(part);
                    for i in 0..6 {
                        pose[i] += tr[i];
                    }
                }
            } else {
                let tick = (self.anim_tick - self.prev_temp_tick) as f32 + self.partial_tick;
                let norm = (tick / duration as f32).clamp(0.0, 1.0);
                let inc = (norm * std::f32::consts::FRAC_PI_2).sin();
                let dec = 1.0 - inc;
                for (&part, tr) in &self.prev_transform {
                    let pose = self.poses.get(part);
                    for i in 0..6 {
                        pose[i] += tr[i] * dec;
                    }
                }
                for (&part, tr) in &self.transform {
                    let pose = self.poses.get(part);
                    for i in 0..6 {
                        pose[i] += tr[i] * inc;
                    }
                }
            }
        }
        if !stationary {
            self.prev_transform.clear();
            std::mem::swap(&mut self.prev_transform, &mut self.transform);
        }
    }
}

pub fn setup_anim(m: &Mob, s: &State, p: &mut Poses) {
    if let Some(f) = read_registry(|reg| reg.entities.get(&m.kind.id).and_then(|e| e.setup_anim)) {
        f(m, s, p);
        return;
    }
    match m.kind.id.as_str() {
        "alexsmobs:grizzly_bear" => anim_grizzly_bear(m, s, p),
        "alexsmobs:roadrunner" => anim_roadrunner(m, s, p),
        "alexsmobs:crow" => anim_crow(m, s, p),
        "ec_ad:lushsaur" => astemir::anim_lushsaur(m, s, p),
        "ec_ad:therimoss" => astemir::anim_therimoss(m, s, p),
        "ec_ad:obsidiceratops" => astemir::anim_obsidiceratops(m, s, p),
        "ec_ad:sculkraptor" => astemir::anim_sculkraptor(m, s, p),
        "ec_ad:sculksaur" => astemir::anim_sculksaur(m, s, p),
        "ec_ad:coralosaur" => astemir::anim_coralosaur(m, s, p),
        "ec_ad:chorusoatl" => astemir::anim_chorusoatl(m, s, p),
        "ec_ad:archie" => astemir::anim_archie(m, s, p),
        "ec_ad:sculkraptor_nest" => astemir::anim_sculkraptor_nest(m, s, p),
        "artifacts:mimic" => {
            let ticks_in_air = if m.extra.ints[0] > 0 && !m.extra.flag {
                (m.extra.ints[0] as f32 - 1.0 + s.partial).max(0.0)
            } else {
                0.0
            };
            if ticks_in_air > 0.0 {
                p.get("lid")[3] = (-60.0_f32).max(ticks_in_air * -6.0).to_radians();
                p.get("bottom")[3] = (30.0_f32).min(ticks_in_air * 3.0).to_radians();
            } else {
                p.get("lid")[3] = 0.0;
                p.get("bottom")[3] = 0.0;
            }
        }
        _ => {
            if m.kind.id.starts_with("alexscaves:") {
                alexscaves_models::setup_anim(m, s, p);
            } else if m.kind.id.starts_with("dawnera:") {
                astemir::anim_dawnera(m, s, p);
            } else if m.kind.id.starts_with("relics:") {
                relics_models::setup_anim(m, s, p);
            } else if m.kind.id.starts_with("iceandfire:") {
                iceandfire_models::setup_anim(m, s, p);
            } else if !pack1_models::setup_anim(m, s, p) && !pack3_models::setup_anim(m, s, p) {
                pack2_models::setup_anim(m, s, p);
            }
        }
    }
}

/// Poses a perched shoulder Crow cleanly without mutating the player's `MobType`.
pub fn setup_shoulder_crow(avatar: &Mob, s: &State, p: &mut Poses) {
    set_anim_progress(
        avatar.id,
        AnimProgress {
            prev_sit: 5.0,
            sit: 5.0,
            ..Default::default()
        },
    );
    anim_crow(avatar, s, p);
    remove_anim_progress(avatar.id);
}

fn anim_grizzly_bear(m: &Mob, s: &State, p: &mut Poses) {
    let st = anim_progress(m);
    let (walk_speed, walk_degree) = (0.7, 0.7);
    let (eat_speed, eat_degree) = (0.8, 0.3);
    let limb_swing = s.pos;
    let limb_amount = s.speed;
    let sit_progress = lerp(st.prev_sit, st.sit, s.partial);
    let stand_progress = lerp(st.prev_stand, st.stand, s.partial);

    p.visible("hat", st.freddy);
    p.visible("microphone", st.freddy);

    // Exact port of `ModelGrizzlyBear.animate(...)` using Citadel `ModelAnimator`.
    match st.bear_anim {
        BearAnim::Maul => {
            let mut a = ModelAnimator::new(p, st.bear_anim_tick, s.partial);
            for _ in 0..2 {
                a.start_keyframe(4);
                a.rotate("body", rad(6.0), 0.0, 0.0);
                a.rotate("left_arm", rad(70.0), 0.0, 0.0);
                a.rotate("right_arm", rad(-25.0), 0.0, 0.0);
                a.end_keyframe();
                a.start_keyframe(4);
                a.rotate("body", rad(2.0), 0.0, 0.0);
                a.rotate("left_arm", rad(-25.0), 0.0, 0.0);
                a.rotate("right_arm", rad(70.0), 0.0, 0.0);
                a.end_keyframe();
            }
            a.reset_keyframe(4);
        }
        BearAnim::SwipeR => {
            let mut a = ModelAnimator::new(p, st.bear_anim_tick, s.partial);
            a.start_keyframe(7);
            a.rotate("body", 0.0, rad(20.0), 0.0);
            a.rotate("midbody", 0.0, rad(10.0), 0.0);
            a.rotate("head", 0.0, 0.0, rad(10.0));
            a.rotate("left_arm", rad(65.0), 0.0, rad(-100.0));
            a.rotate("right_arm", rad(-15.0), 0.0, rad(10.0));
            a.end_keyframe();
            a.start_keyframe(5);
            a.rotate("body", 0.0, rad(-30.0), 0.0);
            a.rotate("midbody", 0.0, rad(-15.0), 0.0);
            a.rotate("left_arm", rad(20.0), 0.0, rad(80.0));
            a.rotate("right_arm", rad(-15.0), 0.0, rad(20.0));
            a.end_keyframe();
            a.reset_keyframe(3);
        }
        BearAnim::SwipeL => {
            let mut a = ModelAnimator::new(p, st.bear_anim_tick, s.partial);
            a.start_keyframe(7);
            a.rotate("body", 0.0, rad(-20.0), 0.0);
            a.rotate("midbody", 0.0, rad(-10.0), 0.0);
            a.rotate("head", 0.0, 0.0, rad(-10.0));
            a.rotate("right_arm", rad(65.0), 0.0, rad(100.0));
            a.rotate("left_arm", rad(-15.0), 0.0, rad(-10.0));
            a.end_keyframe();
            a.start_keyframe(5);
            a.rotate("body", 0.0, rad(30.0), 0.0);
            a.rotate("midbody", 0.0, rad(15.0), 0.0);
            a.rotate("right_arm", rad(-20.0), 0.0, rad(-80.0));
            a.rotate("left_arm", rad(15.0), 0.0, rad(-20.0));
            a.end_keyframe();
            a.reset_keyframe(3);
        }
        BearAnim::Sniff => {
            let mut a = ModelAnimator::new(p, st.bear_anim_tick, s.partial);
            a.start_keyframe(3);
            a.rotate("head", rad(20.0), rad(3.0), 0.0);
            a.end_keyframe();
            a.start_keyframe(3);
            a.rotate("head", rad(-10.0), 0.0, 0.0);
            a.end_keyframe();
            a.start_keyframe(3);
            a.rotate("head", rad(20.0), rad(-3.0), 0.0);
            a.end_keyframe();
            a.reset_keyframe(3);
        }
        BearAnim::None => {}
    }

    progress_rotation_prev(p, "body", sit_progress, rad(-80.0), 0.0, 0.0, 10.0);
    progress_rotation_prev(p, "head", sit_progress, rad(80.0), 0.0, 0.0, 10.0);
    progress_position_prev(p, "body", sit_progress, 0.0, 10.0, 0.0, 10.0);
    progress_rotation_prev(
        p,
        "left_leg",
        sit_progress,
        0.0,
        rad(10.0),
        rad(-30.0),
        10.0,
    );
    progress_rotation_prev(
        p,
        "right_leg",
        sit_progress,
        0.0,
        rad(-10.0),
        rad(30.0),
        10.0,
    );
    progress_rotation_prev(p, "left_arm", sit_progress, rad(25.0), rad(10.0), 0.0, 10.0);
    progress_rotation_prev(
        p,
        "right_arm",
        sit_progress,
        rad(25.0),
        rad(-10.0),
        0.0,
        10.0,
    );
    progress_position_prev(p, "head", sit_progress, 0.0, 4.0, -1.0, 10.0);

    if stand_progress.max(sit_progress) > 5.0 {
        p.get("head")[5] += rad(s.y_rot);
    } else {
        p.get("head")[4] += rad(s.y_rot);
    }
    p.get("head")[3] += rad(s.x_rot);

    if st.freddy {
        if stand_progress > 0.0 {
            walk(
                p,
                "right_arm",
                walk_speed,
                walk_degree,
                false,
                0.0,
                0.0,
                limb_swing,
                limb_amount,
            );
            walk(
                p,
                "left_arm",
                walk_speed,
                walk_degree,
                true,
                0.0,
                0.0,
                limb_swing,
                limb_amount,
            );
        }
        p.get("head")[6..9].copy_from_slice(&[1.2, 1.2, 1.2]);
        p.get("snout")[6..9].copy_from_slice(&[1.4, 1.0, 1.0]);
        progress_position_prev(p, "snout", 10.0, 0.0, 0.0, 2.0, 10.0);
        progress_position_prev(p, "head", stand_progress, 0.0, -0.5, -3.0, 10.0);
        progress_position_prev(p, "body", stand_progress, 0.0, 0.0, -5.0, 10.0);
        progress_rotation_prev(p, "body", stand_progress, rad(-90.0), 0.0, 0.0, 10.0);
        progress_rotation_prev(p, "head", stand_progress, rad(90.0), 0.0, 0.0, 10.0);
        progress_rotation_prev(
            p,
            "left_arm",
            stand_progress,
            rad(80.0),
            rad(15.0),
            0.0,
            10.0,
        );
        progress_rotation_prev(
            p,
            "right_arm",
            stand_progress,
            rad(80.0),
            rad(-15.0),
            0.0,
            10.0,
        );
        progress_position_prev(p, "left_arm", stand_progress, 2.0, 0.0, 0.0, 10.0);
        progress_position_prev(p, "right_arm", stand_progress, -2.0, 0.0, 0.0, 10.0);
        progress_rotation_prev(p, "left_leg", stand_progress, rad(90.0), 0.0, 0.0, 10.0);
        progress_rotation_prev(p, "right_leg", stand_progress, rad(90.0), 0.0, 0.0, 10.0);
        progress_position_prev(p, "left_leg", stand_progress, 0.0, -4.0, 4.0, 10.0);
        progress_position_prev(p, "right_leg", stand_progress, 0.0, -4.0, 4.0, 10.0);
    } else {
        progress_rotation_prev(p, "left_leg", stand_progress, rad(80.0), 0.0, 0.0, 10.0);
        progress_rotation_prev(p, "right_leg", stand_progress, rad(80.0), 0.0, 0.0, 10.0);
        progress_position_prev(p, "left_leg", stand_progress, 0.0, -4.0, 4.0, 10.0);
        progress_position_prev(p, "right_leg", stand_progress, 0.0, -4.0, 4.0, 10.0);
        progress_position_prev(p, "head", stand_progress, 0.0, 0.0, 2.0, 10.0);
        progress_position_prev(p, "body", stand_progress, 0.0, -1.0, -5.0, 10.0);
        progress_position_prev(p, "head", stand_progress, 0.0, 1.0, -3.0, 10.0);
        progress_rotation_prev(p, "body", stand_progress, rad(-80.0), 0.0, 0.0, 10.0);
        progress_rotation_prev(p, "head", stand_progress, rad(80.0), 0.0, 0.0, 10.0);
        progress_rotation_prev(
            p,
            "left_arm",
            stand_progress,
            rad(35.0),
            rad(-10.0),
            0.0,
            10.0,
        );
        progress_rotation_prev(
            p,
            "right_arm",
            stand_progress,
            rad(35.0),
            rad(10.0),
            0.0,
            10.0,
        );
    }

    walk(
        p,
        "left_leg",
        walk_speed,
        walk_degree,
        false,
        0.0,
        0.0,
        limb_swing,
        limb_amount,
    );
    bob(
        p,
        "left_leg",
        walk_speed,
        walk_degree,
        false,
        limb_swing,
        limb_amount,
    );
    walk(
        p,
        "right_leg",
        walk_speed,
        walk_degree,
        true,
        0.0,
        0.0,
        limb_swing,
        limb_amount,
    );
    bob(
        p,
        "left_leg",
        walk_speed,
        walk_degree,
        false,
        limb_swing,
        limb_amount,
    );

    if stand_progress == 0.0 && sit_progress == 0.0 {
        walk(
            p,
            "right_arm",
            walk_speed,
            walk_degree,
            false,
            0.0,
            0.0,
            limb_swing,
            limb_amount,
        );
        walk(
            p,
            "left_arm",
            walk_speed,
            walk_degree,
            true,
            0.0,
            0.0,
            limb_swing,
            limb_amount,
        );
        flap(
            p,
            "midbody",
            walk_speed,
            walk_degree * 0.2,
            false,
            1.0,
            0.0,
            limb_swing,
            limb_amount,
        );
        flap(
            p,
            "body",
            walk_speed,
            walk_degree * 0.2,
            false,
            2.0,
            0.0,
            limb_swing,
            limb_amount,
        );
    } else {
        walk(
            p,
            "right_arm",
            walk_speed,
            walk_degree * 0.1,
            false,
            0.0,
            0.0,
            limb_swing,
            limb_amount,
        );
        walk(
            p,
            "left_arm",
            walk_speed,
            walk_degree * 0.1,
            true,
            0.0,
            0.0,
            limb_swing,
            limb_amount,
        );
        if st.eating {
            walk(
                p,
                "right_arm",
                eat_speed,
                eat_degree,
                true,
                1.0,
                0.6,
                s.age,
                1.0,
            );
            walk(
                p, "left_arm", eat_speed, eat_degree, true, 1.0, 0.6, s.age, 1.0,
            );
            walk(
                p,
                "body",
                eat_speed,
                eat_degree * 0.1,
                true,
                2.0,
                0.1,
                s.age,
                1.0,
            );
            walk(
                p,
                "head",
                eat_speed,
                eat_degree * 0.3,
                false,
                1.0,
                0.3,
                s.age,
                1.0,
            );
        }
    }
    flap(
        p,
        "head",
        walk_speed,
        walk_degree * -0.1,
        false,
        2.0,
        0.0,
        limb_swing,
        limb_amount,
    );
    bob(
        p,
        "body",
        walk_speed,
        walk_degree,
        true,
        limb_swing,
        limb_amount,
    );

    if m.is_baby() {
        p.get("head")[6..9].copy_from_slice(&[1.75, 1.75, 1.75]);
        let root = p.get("root");
        root[6..9].copy_from_slice(&[0.35, 0.35, 0.35]);
        // Exact Java `renderToBuffer`: scale(0.35) * translate(0, 2.75, 0.125) * root(0, 1.5, 0)
        root[1] = 23.8;
        root[2] = 0.7;
    }
}

fn anim_roadrunner(m: &Mob, s: &State, p: &mut Poses) {
    let st = anim_progress(m);
    let (walk_speed, walk_degree) = (0.9, 0.4);
    let (idle_speed, idle_degree) = (0.1, 0.4);
    let limb_swing = s.pos;
    let limb_amount = s.speed;
    let run_progress = 5.0 * limb_amount;
    let spinny_legs = limb_amount > 0.5 && st.meep;
    let bite_progress = lerp(st.prev_attack, st.attack, s.partial).max(s.swing * 5.0);

    progress_rotation_prev(p, "neck", bite_progress, rad(55.0), 0.0, 0.0, 5.0);
    progress_rotation_prev(p, "body", run_progress, rad(-5.0), 0.0, 0.0, 5.0);
    progress_rotation_prev(p, "neck", run_progress, rad(25.0), 0.0, 0.0, 5.0);
    progress_rotation_prev(p, "right_leg", run_progress, rad(-15.0), 0.0, 0.0, 5.0);
    progress_rotation_prev(p, "left_leg", run_progress, rad(-15.0), 0.0, 0.0, 5.0);
    progress_rotation_prev(p, "tail", run_progress, rad(-10.0), 0.0, 0.0, 5.0);
    progress_rotation_prev(
        p,
        "right_wing",
        run_progress,
        rad(-10.0),
        rad(-30.0),
        rad(40.0),
        5.0,
    );
    progress_rotation_prev(
        p,
        "left_wing",
        run_progress,
        rad(-10.0),
        rad(30.0),
        rad(-40.0),
        5.0,
    );

    swing(
        p,
        "tail",
        idle_speed,
        idle_degree,
        false,
        0.0,
        0.0,
        s.age,
        1.0,
    );
    walk(
        p,
        "neck",
        idle_speed,
        idle_degree * 0.2,
        false,
        0.0,
        -0.1,
        s.age,
        1.0,
    );
    walk(
        p,
        "right_leg",
        walk_speed,
        walk_degree * 1.2,
        false,
        0.0,
        0.0,
        limb_swing,
        limb_amount,
    );
    walk(
        p,
        "left_leg",
        walk_speed,
        walk_degree * 1.2,
        true,
        0.0,
        0.0,
        limb_swing,
        limb_amount,
    );
    walk(
        p,
        "right_knee",
        walk_speed,
        walk_degree * 0.5,
        false,
        0.0,
        0.0,
        limb_swing,
        limb_amount,
    );
    walk(
        p,
        "left_knee",
        walk_speed,
        walk_degree * 0.5,
        true,
        0.0,
        0.0,
        limb_swing,
        limb_amount,
    );
    flap(
        p,
        "left_wing",
        walk_speed,
        walk_degree,
        true,
        2.0,
        0.1,
        limb_swing,
        limb_amount,
    );
    flap(
        p,
        "right_wing",
        walk_speed,
        walk_degree,
        false,
        2.0,
        0.1,
        limb_swing,
        limb_amount,
    );

    let body_rx = p.get("body")[3];
    let ll_rx = p.get("left_leg")[3];
    let lk_rx = p.get("left_knee")[3];
    p.get("left_foot")[3] = -(ll_rx + lk_rx + body_rx) - PI * 0.5;
    let rl_rx = p.get("right_leg")[3];
    let rk_rx = p.get("right_knee")[3];
    p.get("right_foot")[3] = -(rl_rx + rk_rx + body_rx) - PI * 0.5;

    p.get("left_leg")[1] += 1.5
        * (((limb_swing * walk_speed) + 2.0).sin() * limb_amount * walk_degree
            - (limb_amount * walk_degree));
    p.get("right_leg")[1] += 1.5
        * (((-(limb_swing * walk_speed)) - 2.0).sin() * limb_amount * walk_degree
            - (limb_amount * walk_degree));

    // Exact `ModelRoadrunner.java:156-162`: airborne wing flutter (`oFlap`/`wingRotation`).
    let f = lerp(m.anim.flap_o, m.anim.flap, s.partial);
    let f1 = lerp(m.anim.flap_speed_o, m.anim.flap_speed, s.partial);
    let wing_swing = (f.sin() + 1.0) * f1;
    let wing_amt = if wing_swing > 0.0 { 1.0 } else { 0.0 };
    flap(
        p,
        "left_wing",
        0.95,
        0.9,
        true,
        0.0,
        0.2,
        wing_swing,
        wing_amt,
    );
    flap(
        p,
        "right_wing",
        0.95,
        0.9,
        false,
        0.0,
        0.2,
        wing_swing,
        wing_amt,
    );
    face_target(p, s.y_rot, s.x_rot, 1.0, &["neck"]);

    if spinny_legs {
        p.visible("right_spin", true);
        p.visible("left_spin", true);
        p.visible("right_leg", false);
        p.visible("left_leg", false);
        let wobble_xz = 1.0 + (1.0 + (s.age * 0.6 - 3.0).sin()) * 0.6;
        let wobble_y = 1.0 + (1.0 + (s.age * 0.6 - 2.0).sin()) * 0.6;
        p.get("right_spin")[6..9].copy_from_slice(&[1.0, wobble_y, wobble_xz]);
        p.get("left_spin")[6..9].copy_from_slice(&[1.0, wobble_y, wobble_xz]);
        p.get("right_spin")[3] += limb_swing * 2.0;
        p.get("left_spin")[3] += limb_swing * 2.0;
        bob(
            p,
            "body",
            walk_speed,
            walk_degree * 5.0,
            true,
            limb_swing,
            limb_amount,
        );
    } else {
        p.visible("right_spin", false);
        p.visible("left_spin", false);
        p.visible("right_leg", true);
        p.visible("left_leg", true);
        walk(
            p,
            "tail",
            walk_speed,
            walk_degree,
            false,
            2.0,
            0.0,
            limb_swing,
            limb_amount,
        );
        walk(
            p,
            "neck",
            walk_speed,
            walk_degree * 0.7,
            false,
            1.0,
            -0.2,
            limb_swing,
            limb_amount,
        );
        bob(
            p,
            "body",
            walk_speed * 2.0,
            walk_degree * 2.0,
            false,
            limb_swing,
            limb_amount,
        );
    }

    if m.is_baby() {
        p.get("neck")[6..9].copy_from_slice(&[1.75, 1.75, 1.75]);
        let root = p.get("root");
        root[6..9].copy_from_slice(&[0.5, 0.5, 0.5]);
        root[1] = 24.0;
        root[2] = 1.0;
    }
}

fn anim_crow(m: &Mob, s: &State, p: &mut Poses) {
    let st = anim_progress(m);
    let (flap_speed, flap_degree) = (0.8, 0.2);
    let (walk_speed, walk_degree) = (1.2, 0.78);
    let (idle_speed, idle_degree) = (0.1, 0.1);
    let limb_swing = s.pos;
    let limb_amount = s.speed;
    let fly_progress = lerp(st.prev_fly, st.fly, s.partial);
    let sit_progress = lerp(st.prev_sit, st.sit, s.partial);
    let run_progress = if m.on_ground {
        (limb_amount * 5.0 - fly_progress).max(0.0)
    } else {
        0.0
    };
    let bite_progress = lerp(st.prev_attack, st.attack, s.partial).max(s.swing * 5.0);

    progress_rotation_prev(p, "head", bite_progress, rad(60.0), 0.0, 0.0, 5.0);
    progress_rotation_prev(p, "body", bite_progress, rad(25.0), 0.0, 0.0, 5.0);
    progress_rotation_prev(p, "leg_left", bite_progress, rad(-25.0), 0.0, 0.0, 5.0);
    progress_rotation_prev(p, "leg_right", bite_progress, rad(-25.0), 0.0, 0.0, 5.0);

    walk(
        p,
        "head",
        idle_speed * 0.7,
        idle_degree,
        false,
        -1.0,
        0.05,
        s.age,
        1.0,
    );
    walk(
        p,
        "tail",
        idle_speed * 0.7,
        idle_degree,
        false,
        1.0,
        0.05,
        s.age,
        1.0,
    );

    progress_rotation_prev(p, "body", fly_progress, rad(20.0), 0.0, 0.0, 5.0);
    progress_rotation_prev(p, "head", fly_progress, rad(-15.0), 0.0, 0.0, 5.0);
    progress_rotation_prev(p, "leg_left", fly_progress, rad(55.0), 0.0, 0.0, 5.0);
    progress_rotation_prev(p, "leg_right", fly_progress, rad(55.0), 0.0, 0.0, 5.0);
    progress_rotation_prev(
        p,
        "wing_right",
        fly_progress,
        rad(-90.0),
        rad(90.0),
        0.0,
        5.0,
    );
    progress_rotation_prev(
        p,
        "wing_left",
        fly_progress,
        rad(-90.0),
        rad(-90.0),
        0.0,
        5.0,
    );
    progress_position_prev(p, "wing_right", fly_progress, 0.0, 2.0, 1.0, 5.0);
    progress_position_prev(p, "wing_left", fly_progress, 0.0, 2.0, 1.0, 5.0);

    progress_rotation_prev(p, "body", run_progress, rad(15.0), 0.0, 0.0, 5.0);
    progress_rotation_prev(p, "head", run_progress, rad(-20.0), 0.0, 0.0, 5.0);
    progress_rotation_prev(p, "leg_left", run_progress, rad(-15.0), 0.0, 0.0, 5.0);
    progress_rotation_prev(p, "leg_right", run_progress, rad(-15.0), 0.0, 0.0, 5.0);

    if fly_progress > 0.0 {
        swing(
            p,
            "wing_right",
            flap_speed,
            flap_degree * 5.0,
            true,
            0.0,
            0.0,
            s.age,
            1.0,
        );
        swing(
            p,
            "wing_left",
            flap_speed,
            flap_degree * 5.0,
            false,
            0.0,
            0.0,
            s.age,
            1.0,
        );
        bob(
            p,
            "body",
            flap_speed * 0.5,
            flap_degree * 4.0,
            true,
            s.age,
            1.0,
        );
        walk(
            p,
            "head",
            flap_speed,
            flap_degree * 0.2,
            true,
            2.0,
            -0.1,
            s.age,
            1.0,
        );
    } else {
        bob(
            p,
            "body",
            walk_speed,
            walk_degree * 1.3,
            true,
            limb_swing,
            limb_amount,
        );
        walk(
            p,
            "leg_right",
            walk_speed,
            walk_degree * 1.85,
            false,
            0.0,
            0.2,
            limb_swing,
            limb_amount,
        );
        walk(
            p,
            "leg_left",
            walk_speed,
            walk_degree * 1.85,
            true,
            0.0,
            0.2,
            limb_swing,
            limb_amount,
        );
        walk(
            p,
            "head",
            walk_speed,
            walk_degree * 0.4,
            false,
            2.0,
            -0.01,
            limb_swing,
            limb_amount,
        );
        flap(
            p,
            "tail",
            walk_speed,
            walk_degree * 0.2,
            false,
            1.0,
            0.0,
            limb_swing,
            limb_amount,
        );
    }

    progress_rotation_prev(p, "body", sit_progress, rad(-25.0), 0.0, 0.0, 5.0);
    progress_rotation_prev(p, "leg_left", sit_progress, rad(25.0), 0.0, 0.0, 5.0);
    progress_rotation_prev(p, "leg_right", sit_progress, rad(25.0), 0.0, 0.0, 5.0);
    progress_rotation_prev(p, "head", sit_progress, rad(25.0), 0.0, 0.0, 5.0);

    p.get("head")[4] += rad(s.y_rot);
    p.get("head")[5] += rad(s.x_rot);

    if m.is_baby() {
        p.get("head")[6..9].copy_from_slice(&[1.45, 1.45, 1.45]);
        let root = p.get("root");
        root[6..9].copy_from_slice(&[0.5, 0.5, 0.5]);
        root[1] = 24.0;
    } else {
        p.get("head")[6..9].copy_from_slice(&[0.9, 0.9, 0.9]);
    }
}

/// Wraps `Tempt` so it runs only while `!m.extra.tame` (`TameableAITempt`).
#[derive(Clone, Debug)]
struct WildTempt(super::goals::Tempt);

impl super::goals::Goal for WildTempt {
    super::goals::goal_clone!();
    fn flags(&self) -> u8 {
        self.0.flags()
    }
    fn can_use(&mut self, m: &mut Mob, cx: &mut super::goals::Cx) -> bool {
        !m.extra.tame && !m.extra.sitting && self.0.can_use(m, cx)
    }
    fn can_continue(&mut self, m: &mut Mob, cx: &mut super::goals::Cx) -> bool {
        !m.extra.tame && !m.extra.sitting && self.0.can_continue(m, cx)
    }
    fn start(&mut self, m: &mut Mob, cx: &mut super::goals::Cx) {
        self.0.start(m, cx);
    }
    fn stop(&mut self, m: &mut Mob, cx: &mut super::goals::Cx) {
        self.0.stop(m, cx);
    }
    fn every_tick(&self) -> bool {
        self.0.every_tick()
    }
    fn tick(&mut self, m: &mut Mob, cx: &mut super::goals::Cx) {
        self.0.tick(m, cx);
    }
}

/// Blocks all `MOVE`/`JUMP` goals while sitting (`SitWhenOrderedToGoal` + `!shouldMove()`).
#[derive(Clone, Debug)]
struct CitadelSit;

impl super::goals::Goal for CitadelSit {
    super::goals::goal_clone!();
    fn flags(&self) -> u8 {
        super::goals::JUMP | super::goals::MOVE
    }
    fn can_use(&mut self, m: &mut Mob, _: &mut super::goals::Cx) -> bool {
        m.extra.sitting && !m.fluids.in_water && !m.extra.passenger
    }
    fn can_continue(&mut self, m: &mut Mob, _: &mut super::goals::Cx) -> bool {
        m.extra.sitting && !m.fluids.in_water && !m.extra.passenger
    }
    fn start(&mut self, m: &mut Mob, _: &mut super::goals::Cx) {
        m.nav_stop();
    }
    fn tick(&mut self, m: &mut Mob, _: &mut super::goals::Cx) {
        m.nav_stop();
    }
}

/// Holds `MOVE | JUMP` for `ec_ad:*` mobs while sitting, buried/sleeping, emerging,
/// talking/trading, or performing a stationary full-body one-shot action.
#[derive(Clone, Debug)]
struct EcAdHold;

fn ec_ad_is_held(m: &Mob) -> bool {
    use astemir::ec_ad_anim;
    if m.rider.is_some() {
        return false;
    }
    if m.extra.sitting {
        return true;
    }
    let state = m.extra.ints[0];
    let act = ec_ad_anim::active_action_id(m.extra.ints[3]);
    match m.kind.id.as_str() {
        "ec_ad:lushsaur" => {
            state == ec_ad_anim::LUSH_BURIED
                || state == ec_ad_anim::LUSH_SITTING
                || matches!(
                    act,
                    ec_ad_anim::LUSH_DOWN
                        | ec_ad_anim::LUSH_UP
                        | ec_ad_anim::LUSH_BURY
                        | ec_ad_anim::LUSH_EMERGE
                        | ec_ad_anim::LUSH_EAT
                        | ec_ad_anim::LUSH_ROAR
                )
        }
        "ec_ad:therimoss" => {
            state == ec_ad_anim::THERI_SITTING
                || matches!(
                    act,
                    ec_ad_anim::THERI_DOWN | ec_ad_anim::THERI_UP | ec_ad_anim::THERI_EAT
                )
        }
        "ec_ad:obsidiceratops" => {
            state == ec_ad_anim::OBSIDI_SITTING
                || matches!(
                    act,
                    ec_ad_anim::OBSIDI_EAT
                        | ec_ad_anim::OBSIDI_AGRO
                        | ec_ad_anim::OBSIDI_DRINK1
                        | ec_ad_anim::OBSIDI_DRINK2
                )
        }
        "ec_ad:coralosaur" => {
            state == ec_ad_anim::CORAL_BURIED
                || state == ec_ad_anim::CORAL_SITTING
                || matches!(
                    act,
                    ec_ad_anim::CORAL_WAKE | ec_ad_anim::CORAL_CAMO | ec_ad_anim::CORAL_SPECIAL
                )
        }
        "ec_ad:chorusoatl" => {
            state == ec_ad_anim::CHORUS_SITTING
                || matches!(
                    act,
                    ec_ad_anim::CHORUS_SHAKE | ec_ad_anim::CHORUS_SCREAM | ec_ad_anim::CHORUS_LAND
                )
        }
        "ec_ad:sculkraptor" => {
            matches!(act, ec_ad_anim::RAPTOR_SNIFF | ec_ad_anim::RAPTOR_SCREAM)
        }
        "ec_ad:sculksaur" => {
            state == ec_ad_anim::SCULK_EMERGING
                || matches!(
                    act,
                    ec_ad_anim::SCULK_SPAWN
                        | ec_ad_anim::SCULK_LISTEN
                        | ec_ad_anim::SCULK_ROAR
                        | ec_ad_anim::SCULK_EXPLOSION
                )
        }
        "ec_ad:archie" => m.extra.flag2 || state == ec_ad_anim::ARCHIE_LISTENING,
        _ => false,
    }
}

impl super::goals::Goal for EcAdHold {
    super::goals::goal_clone!();
    fn flags(&self) -> u8 {
        super::goals::JUMP | super::goals::MOVE
    }
    fn can_use(&mut self, m: &mut Mob, _: &mut super::goals::Cx) -> bool {
        ec_ad_is_held(m)
    }
    fn can_continue(&mut self, m: &mut Mob, _: &mut super::goals::Cx) -> bool {
        ec_ad_is_held(m)
    }
    fn start(&mut self, m: &mut Mob, _: &mut super::goals::Cx) {
        m.nav_stop();
    }
    fn tick(&mut self, m: &mut Mob, _: &mut super::goals::Cx) {
        m.nav_stop();
    }
}

/// Persistent A* walk-command goal for tamed Sculkraptors (`RaptorTalonItem.useOn` / `WALK_COMMAND`).
#[derive(Clone, Debug, Default)]
struct RaptorWalkCommand {
    recalc: i32,
}

impl super::goals::Goal for RaptorWalkCommand {
    super::goals::goal_clone!();
    fn flags(&self) -> u8 {
        super::goals::MOVE | super::goals::LOOK
    }
    fn can_use(&mut self, m: &mut Mob, _: &mut super::goals::Cx) -> bool {
        if m.extra.sitting || !m.extra.tame {
            return false;
        }
        walk_command_map()
            .lock()
            .ok()
            .and_then(|map| map.get(&m.id).copied())
            .is_some_and(|(dest, rem)| {
                rem > 0 && m.distance_sqr(Vec3::new(dest[0], dest[1], dest[2])) > 2.25
            })
    }
    fn can_continue(&mut self, m: &mut Mob, cx: &mut super::goals::Cx) -> bool {
        self.can_use(m, cx)
    }
    fn start(&mut self, _: &mut Mob, _: &mut super::goals::Cx) {
        self.recalc = 0;
    }
    fn stop(&mut self, m: &mut Mob, _: &mut super::goals::Cx) {
        m.nav_stop();
    }
    fn tick(&mut self, m: &mut Mob, cx: &mut super::goals::Cx) {
        let next = walk_command_map().lock().ok().and_then(|mut map| {
            let entry = map.get_mut(&m.id)?;
            let dest = entry.0;
            if entry.1 <= 1 || m.distance_sqr(Vec3::new(dest[0], dest[1], dest[2])) <= 2.25 {
                map.remove(&m.id);
                None
            } else {
                entry.1 -= 1;
                Some(dest)
            }
        });
        let Some(dest) = next else {
            m.nav_stop();
            return;
        };
        let max_x = m.max_head_x_rot();
        m.look_at_speed(dest, 10.0, max_x);
        self.recalc -= 1;
        if self.recalc <= 0 || m.ai.nav.is_done() {
            self.recalc = 8;
            m.nav_move_to_entity(cx.w, dest, 1, 1.35);
        }
    }
}

/// Registers dedicated Alex's Mobs & Archie's Dinosaurs AI goals & target selectors so template
/// quirks never leak and every mob matches its Java `registerGoals()`.
pub fn register_goals(m: &mut Mob) {
    if let Some(f) =
        read_registry(|reg| reg.entities.get(&m.kind.id).and_then(|e| e.register_goals))
    {
        f(m);
        return;
    }
    use super::Species;
    use super::goals::{
        Avoid, AvoidEntity, Float, FollowParent, HurtByTarget, LookAtPlayer, MeleeAttack,
        NearestTarget, Panic, RandomLookAround, Stroll, Tempt, TryFindWater,
    };
    if m.kind.id == "artifacts:mimic" {
        // Faithful Java `MimicEntity.registerGoals()`: only `FloatGoal` is a regular
        // goal; the mimic's own Attack/Panic/FaceRandom/Hop goals are driven by
        // `ai_step` (hop movement), never by the vanilla walk/melee goals.
        let g = &mut m.ai.goals;
        let t = &mut m.ai.targets;
        m.ai.nav.can_float = true;
        g.add(1, Float);
        t.add(1, HurtByTarget::new().alert());
        t.add(2, NearestTarget::player(true).interval(1));
        return;
    }
    if m.kind.id.starts_with("ec_ad:") {
        if m.kind.id == "ec_ad:obsidiceratops" {
            m.set_malus(super::path::PathType::Lava, 0.0);
            m.set_malus(super::path::PathType::Fire, 0.0);
            m.set_malus(super::path::PathType::FireInNeighbor, 0.0);
        }
        let tempt_list = |items: &[&str]| -> std::sync::Arc<[String]> {
            items.iter().map(|s| (*s).to_owned()).collect()
        };
        let g = &mut m.ai.goals;
        let t = &mut m.ai.targets;
        match m.kind.id.as_str() {
            "ec_ad:sculkraptor_nest" => {
                // Stationary nest entity: no movement or targeting goals.
                m.ai.nav.can_float = false;
            }
            "ec_ad:lushsaur" => {
                m.ai.nav.can_float = true;
                g.add(0, Float);
                g.add(1, EcAdHold);
                g.add(
                    2,
                    AvoidEntity::new(Avoid::Player, 11.0, 1.0, 1.45).player_when(|m, p| {
                        !m.extra.tame
                            && m.ai.target.is_none()
                            && !p.sneaking
                            && p.main_hand.as_deref() != Some("minecraft:glow_berries")
                            && p.off_hand.as_deref() != Some("minecraft:glow_berries")
                    }),
                );
                g.add(3, MeleeAttack::new(1.35, true).no_hit());
                g.add(4, super::tame::FollowOwner::new(1.15, 10.0, 3.0));
                g.add(
                    5,
                    Tempt::new(
                        1.0,
                        tempt_list(&["minecraft:glow_berries", "minecraft:moss_block"]),
                        false,
                    ),
                );
                g.add(5, FollowParent::new(1.1));
                g.add(6, Stroll::avoiding_water(0.85));
                g.add(7, LookAtPlayer::new(8.0));
                g.add(8, RandomLookAround::default());
                t.add(1, super::tame::OwnerHurtBy::default());
                t.add(2, super::tame::OwnerHurt::default());
                t.add(3, HurtByTarget::new().alert());
            }
            "ec_ad:therimoss" => {
                m.ai.nav.can_float = true;
                g.add(0, Float);
                g.add(1, EcAdHold);
                g.add(2, MeleeAttack::new(1.35, true).no_hit());
                g.add(3, super::tame::FollowOwner::new(1.2, 10.0, 3.0));
                g.add(
                    4,
                    Tempt::new(
                        1.0,
                        tempt_list(&[
                            "minecraft:melon",
                            "minecraft:melon_slice",
                            "minecraft:pumpkin",
                            "minecraft:bamboo",
                        ]),
                        false,
                    ),
                );
                g.add(4, FollowParent::new(1.1));
                g.add(5, Stroll::avoiding_water(0.85));
                g.add(6, LookAtPlayer::new(8.0));
                g.add(7, RandomLookAround::default());
                t.add(1, super::tame::OwnerHurtBy::default());
                t.add(2, super::tame::OwnerHurt::default());
                t.add(3, HurtByTarget::new().alert());
            }
            "ec_ad:obsidiceratops" => {
                m.ai.nav.can_float = false;
                g.add(0, EcAdHold);
                g.add(2, MeleeAttack::new(1.35, true).no_hit());
                g.add(3, super::tame::FollowOwner::new(1.15, 10.0, 3.0));
                g.add(
                    4,
                    Tempt::new(
                        0.9,
                        tempt_list(&[
                            "ec_ad:amber",
                            "minecraft:magma_cream",
                            "minecraft:magma_block",
                        ]),
                        false,
                    ),
                );
                g.add(4, FollowParent::new(1.0));
                g.add(5, Stroll::new(0.75));
                g.add(6, LookAtPlayer::new(8.0));
                g.add(7, RandomLookAround::default());
                t.add(1, super::tame::OwnerHurtBy::default());
                t.add(2, super::tame::OwnerHurt::default());
                t.add(3, HurtByTarget::new().alert());
            }
            "ec_ad:coralosaur" => {
                m.ai.mov.kind = super::control::MoveKind::SmoothSwimming {
                    max_turn_x: 85.0,
                    max_turn_y: 10.0,
                    in_water: 0.04,
                    outside: 0.1,
                    gravity: false,
                };
                m.ai.nav.kind = super::nav::NavKind::Water { breach: false };
                m.no_gravity = true;
                g.add(0, EcAdHold);
                g.add(1, TryFindWater::default());
                g.add(2, MeleeAttack::new(1.5, true).no_hit());
                g.add(3, super::tame::FollowOwner::new(1.35, 10.0, 4.0));
                g.add(4, Stroll::swimming(1.0, 25));
                g.add(5, LookAtPlayer::new(8.0));
                g.add(6, RandomLookAround::default());
                t.add(1, super::tame::OwnerHurtBy::default());
                t.add(2, super::tame::OwnerHurt::default());
                t.add(3, HurtByTarget::new().alert());
                t.add(
                    4,
                    NearestTarget::species(
                        &[
                            Species::Cod,
                            Species::Salmon,
                            Species::TropicalFish,
                            Species::Pufferfish,
                            Species::Squid,
                        ],
                        true,
                    )
                    .interval(50)
                    .when(|m, _| {
                        !m.extra.tame
                            && !m.extra.sitting
                            && m.extra.ints[0] != astemir::ec_ad_anim::CORAL_BURIED
                    }),
                );
            }
            "ec_ad:chorusoatl" => {
                m.ai.mov.kind = super::control::MoveKind::Ground;
                m.ai.nav.kind = super::nav::NavKind::Ground;
                m.ai.nav.can_float = true;
                m.no_gravity = false;
                g.add(0, Float);
                g.add(1, EcAdHold);
                g.add(2, MeleeAttack::new(1.3, true).no_hit());
                g.add(3, super::tame::FollowOwner::new(1.25, 10.0, 3.0));
                g.add(
                    4,
                    Tempt::new(
                        1.0,
                        tempt_list(&["minecraft:chorus_fruit", "minecraft:popped_chorus_fruit"]),
                        false,
                    ),
                );
                g.add(4, FollowParent::new(1.1));
                g.add(5, Stroll::avoiding_water(0.85).gate(|m, _| !m.extra.flag));
                g.add(6, LookAtPlayer::new(8.0));
                g.add(7, RandomLookAround::default());
                t.add(1, super::tame::OwnerHurtBy::default());
                t.add(2, super::tame::OwnerHurt::default());
                t.add(3, HurtByTarget::new().alert());
            }
            "ec_ad:sculkraptor" => {
                m.ai.nav.can_float = true;
                g.add(0, Float);
                g.add(1, EcAdHold);
                g.add(2, RaptorWalkCommand::default());
                g.add(3, MeleeAttack::new(1.35, true).no_hit());
                g.add(4, super::tame::FollowOwner::new(1.25, 8.0, 2.5));
                g.add(
                    4,
                    Tempt::new(
                        1.0,
                        tempt_list(&["minecraft:sculk", "minecraft:echo_shard"]),
                        false,
                    ),
                );
                g.add(4, FollowParent::new(1.1));
                g.add(5, Stroll::avoiding_water(0.95));
                g.add(6, LookAtPlayer::new(8.0));
                g.add(7, RandomLookAround::default());
                t.add(1, super::tame::OwnerHurtBy::default());
                t.add(2, super::tame::OwnerHurt::default());
                t.add(3, HurtByTarget::new().alert());
                t.add(
                    4,
                    NearestTarget::player(true)
                        .interval(10)
                        .when(|m, _| !m.extra.tame),
                );
            }
            "ec_ad:sculksaur" => {
                m.ai.nav.can_float = true;
                g.add(0, Float);
                g.add(1, EcAdHold);
                g.add(2, MeleeAttack::new(1.35, true).no_hit());
                g.add(5, Stroll::avoiding_water(0.8));
                g.add(6, LookAtPlayer::new(10.0));
                g.add(7, RandomLookAround::default());
                t.add(1, HurtByTarget::new().alert());
                t.add(
                    2,
                    NearestTarget::player(true)
                        .interval(10)
                        .when(|m, _| m.extra.ints[0] != astemir::ec_ad_anim::SCULK_EMERGING),
                );
                t.add(
                    3,
                    NearestTarget::species(&[Species::Warden, Species::IronGolem], true)
                        .interval(20)
                        .when(|m, _| m.extra.ints[0] != astemir::ec_ad_anim::SCULK_EMERGING),
                );
            }
            "ec_ad:archie" => {
                // Mirrors Java `FollowFriendGoal`, `FriendHurtByTargetGoal`, `FriendHurtTargetGoal`, `ArchieHurtByTargetGoal`.
                m.ai.nav.can_float = true;
                g.add(0, Float);
                g.add(1, EcAdHold);
                g.add(2, MeleeAttack::new(1.2, true).no_hit());
                g.add(3, super::tame::FollowOwner::new(1.15, 7.0, 2.5));
                g.add(5, Stroll::avoiding_water(0.85));
                g.add(6, LookAtPlayer::new(8.0));
                g.add(7, RandomLookAround::default());
                t.add(1, super::tame::OwnerHurtBy::default());
                t.add(2, super::tame::OwnerHurt::default());
                t.add(3, HurtByTarget::new());
            }
            _ => {
                m.ai.nav.can_float = true;
                g.add(0, Float);
                g.add(1, EcAdHold);
                g.add(2, MeleeAttack::new(1.2, true));
                g.add(5, Stroll::avoiding_water(1.0));
                g.add(6, LookAtPlayer::new(8.0));
                g.add(7, RandomLookAround::default());
                t.add(1, HurtByTarget::new().alert());
            }
        }
        return;
    }
    if m.species() == Species::Crow {
        m.ai.mov.kind = super::control::MoveKind::Ground;
        m.ai.nav.kind = super::nav::NavKind::Ground;
        m.ai.nav.can_open_doors = false;
        m.ai.nav.can_float = true;
        m.no_gravity = false;
        m.set_malus(super::path::PathType::FireInNeighbor, -1.0);
        m.set_malus(super::path::PathType::Fire, -1.0);
        m.set_malus(super::path::PathType::Cocoa, -1.0);
        m.set_malus(super::path::PathType::Water, -1.0);
        m.set_malus(super::path::PathType::Fence, -1.0);
    }
    let species = m.species();
    let g = &mut m.ai.goals;
    let t = &mut m.ai.targets;
    match species {
        Species::GrizzlyBear => {
            let tempt_items: std::sync::Arc<[String]> = [
                "minecraft:salmon",
                "minecraft:cooked_salmon",
                "minecraft:honeycomb",
                "minecraft:honey_bottle",
                "minecraft:honey_block",
                "minecraft:honeycomb_block",
                "minecraft:bee_nest",
                "minecraft:beetroot",
                "minecraft:sweet_berries",
                "minecraft:apple",
                "minecraft:sugar_cane",
                "minecraft:bamboo",
            ]
            .into_iter()
            .map(str::to_owned)
            .collect();
            g.add(0, Float);
            g.add(1, CitadelSit);
            g.add(4, MeleeAttack::new(1.25, true).no_hit());
            g.add(5, WildTempt(Tempt::new(1.1, tempt_items, false)));
            g.add(5, FollowParent::new(1.25));
            g.add(7, Stroll::new(0.75));
            g.add(8, LookAtPlayer::new(6.0));
            g.add(8, RandomLookAround::default());
            t.add(1, super::tame::OwnerHurtBy::default());
            t.add(2, super::tame::OwnerHurt::default());
            t.add(3, HurtByTarget::new().polar_bear());
            t.add(
                7,
                NearestTarget::species(&[Species::Fox], false)
                    .interval(10)
                    .when(|m, _| !m.extra.tame && !m.is_baby()),
            );
            t.add(
                8,
                NearestTarget::species(&[Species::Wolf], false)
                    .interval(10)
                    .when(|m, _| !m.extra.tame && !m.is_baby()),
            );
        }
        Species::Roadrunner => {
            let tempt_items: std::sync::Arc<[String]> = [
                "minecraft:spider_eye",
                "minecraft:fermented_spider_eye",
                "minecraft:melon_seeds",
                "minecraft:wheat_seeds",
                "minecraft:pumpkin_seeds",
                "minecraft:beetroot_seeds",
                "minecraft:magma_cream",
                "alexsmobs:maggot",
            ]
            .into_iter()
            .map(str::to_owned)
            .collect();
            g.add(0, Float);
            g.add(1, Panic::new(1.1));
            g.add(1, MeleeAttack::new(1.0, false).no_hit());
            g.add(2, FollowParent::new(1.1));
            g.add(3, Tempt::new(1.1, tempt_items, false));
            g.add(5, Stroll::avoiding_water(1.0));
            g.add(6, LookAtPlayer::new(6.0));
            g.add(7, RandomLookAround::default());
            t.add(
                1,
                NearestTarget::species(
                    &[
                        Species::Spider,
                        Species::CaveSpider,
                        Species::Silverfish,
                        Species::Endermite,
                        Species::Rattlesnake,
                    ],
                    true,
                )
                .interval(55),
            );
            t.add(2, HurtByTarget::new().alert());
        }
        Species::Crow => {
            g.add(0, Float);
            g.add(1, CitadelSit);
            g.add(1, Panic::new(1.25));
            g.add(2, MeleeAttack::new(1.2, false).no_hit());
            g.add(7, Stroll::avoiding_water(1.0));
            g.add(8, LookAtPlayer::new(6.0));
            g.add(10, RandomLookAround::default());
            t.add(1, super::tame::OwnerHurtBy::default());
            t.add(2, super::tame::OwnerHurt::default());
            t.add(3, HurtByTarget::new().alert());
        }
        _ if m.kind.id.starts_with("alexscaves:") => {
            let full_id = m.kind.id.clone();
            if !alexscaves_ai::register_from_java(&full_id, m) {
                m.ai.nav.can_float = false;
            }
        }
        _ if m.kind.id.starts_with("dawnera:") => register_goals_dawnera(m),
        _ if m.kind.id.starts_with("relics:") => {
            m.ai.nav.can_float = false;
        }
        _ if m.kind.id.starts_with("iceandfire:") => {
            iceandfire_ai::register_goals(m);
        }
        _ if pack2_geo::is_pack2_citadel_type(&m.kind.id)
            || pack3_models::is_pack3_citadel_type(&m.kind.id) =>
        {
            let full_id = m.kind.id.clone();
            if !alexsmobs_ai::register_from_java(&full_id, m) {
                m.ai.nav.can_float = false;
            }
        }
        _ => pack1_ai::register_goals_pack1(m),
    }
}

fn register_goals_dawnera(m: &mut Mob) {
    let full_id = m.kind.id.clone();
    let id = full_id.strip_prefix("dawnera:").unwrap_or("");
    if matches!(id, "falling_tree" | "diplorang") {
        m.ai.nav.can_float = false;
        return;
    }
    let is_aquatic = matches!(
        id,
        "aegirocassis"
            | "alligator_gar"
            | "coelacanth"
            | "dunkleosteus"
            | "mixosaurus"
            | "sabertooth_salmon"
            | "sachicasaurus"
            | "sturgeon"
    );
    if is_aquatic {
        m.ai.nav.can_float = false;
        m.ai.nav.kind = super::nav::NavKind::Water { breach: false };
        m.ai.mov.kind = super::control::MoveKind::SmoothSwimming {
            max_turn_x: 85.0,
            max_turn_y: 10.0,
            in_water: 0.02,
            outside: 0.1,
            gravity: true,
        };
    } else {
        m.ai.nav.can_float = true;
    }
    // 1:1 goal list from the jar's `data/dawnera/configs/mobs/<id>.json` (`AI.Goals` / `AI.TargetGoals`).
    if !is_aquatic {
        m.ai.goals.add(1, CitadelSit);
    }
    dawnera_ai::register_from_config(&full_id, m);
}

/// Per-tick physics/AI hook for Alex's Mobs creatures (skips vanilla template ai_step).
pub fn ai_step(m: &mut Mob, w: &super::MobWorld, events: &mut Vec<super::MobEvent>) {
    if let Some(f) = read_registry(|reg| reg.entities.get(&m.kind.id).and_then(|e| e.ai_step)) {
        f(m, w, events);
        return;
    }
    if m.kind.id == "artifacts:mimic" {
        // Faithful Java `MimicEntity.tick()` + `MimicMovementController` +
        // `FloatGoal` / `AttackGoal` / `PanicGoal` / `FaceRandomGoal` / `HopGoal` / `NearestPlayerTargetGoal`.
        let pos = [m.position.x, m.position.y, m.position.z];
        if m.extra.flag {
            // Dormant Mimic (`NearestPlayerTargetGoal`: FOLLOW_RANGE / 2.5 = 6.4 blocks => 40.96 sq)
            let near_player = w.nearest_player.is_some_and(|p| m.distance_sqr(p) <= 40.96);
            let provoked = m.ai.last_hurt_by_player > 0 || m.invulnerable > 0;
            if near_player || provoked {
                m.extra.flag = false;
                m.ai.jump = true;
                m.extra.ints[1] = 10;
                events.push(super::MobEvent::Sound(
                    "artifacts:entity.mimic.open",
                    pos,
                    0.9,
                    0.9,
                ));
            } else {
                m.ai.target = None;
                m.velocity.x = 0.0;
                m.velocity.z = 0.0;
                m.ai.nav.path = None;
                m.body_yaw = m.yaw;
                m.head_yaw = m.yaw;
                return;
            }
        }
        // `FloatGoal`: float in water/lava
        if (m.fluids.in_water || m.fluids.in_lava) && (m.age % 5 != 0) {
            m.ai.jump = true;
        }
        // `MimicEntity.tick()`: track `ticksInAir` (ints[0]) & play open/close chest sounds
        if m.fluids.in_water {
            m.extra.ints[0] = 0;
        } else if !m.on_ground {
            if m.extra.ints[0] == 0 {
                events.push(super::MobEvent::Sound(
                    "artifacts:entity.mimic.open",
                    pos,
                    0.8,
                    1.0,
                ));
            }
            m.extra.ints[0] = m.extra.ints[0].saturating_add(1);
        } else if m.extra.ints[0] > 0 {
            m.extra.ints[0] = 0;
            events.push(super::MobEvent::Sound(
                "artifacts:entity.mimic.close",
                pos,
                0.8,
                1.0,
            ));
        }
        // `FaceRandomGoal`: idle cardinal 90Â° turns every 480..800 ticks
        if m.ai.target.is_none() && m.on_ground {
            if m.extra.ints[2] <= 0 {
                m.extra.ints[2] = 480 + ((m.age as i32).wrapping_mul(31) & 0x13F);
                let cardinal = (((m.age as u32).wrapping_mul(17) % 4) as f32) * 90.0;
                m.yaw = cardinal;
                m.body_yaw = cardinal;
                m.head_yaw = cardinal;
            } else {
                m.extra.ints[2] -= 1;
            }
        }
        // `HopGoal` + `AttackGoal` + `PanicGoal` (`MimicMovementController` jumpDelay):
        // Mimics hop like slimes instead of sliding smoothly on the ground.
        if m.on_ground {
            m.velocity.x *= 0.2;
            m.velocity.z *= 0.2;
            if m.ai.target.is_some() || m.ai.nav.path.is_some() || m.extra.ints[1] <= 0 {
                if m.extra.ints[1] <= 0 {
                    if let Some(t) = m.target_info(w) {
                        let dx = t.position.x - m.position.x;
                        let dz = t.position.z - m.position.z;
                        let yaw = (-dx.atan2(dz)).to_degrees() as f32;
                        m.yaw = yaw;
                        m.body_yaw = yaw;
                        m.head_yaw = yaw;
                    }
                    let rad = m.yaw.to_radians();
                    let hop_speed = if m.ai.target.is_some() { 0.36 } else { 0.24 };
                    m.velocity.x = f64::from(-rad.sin() * hop_speed);
                    m.velocity.z = f64::from(rad.cos() * hop_speed);
                    m.ai.jump = true;
                    m.extra.ints[1] = if m.ai.target.is_some() {
                        10
                    } else {
                        640 + ((m.age as i32).wrapping_mul(29) & 0x13F)
                    };
                } else {
                    m.extra.ints[1] -= 1;
                }
            }
        } else if m.ai.target.is_some() && m.extra.ints[1] > 10 {
            m.extra.ints[1] = 10;
        }
        // `MimicEntity.playerTouch`: 5.0 melee damage on contact, 20-tick cooldown.
        if m.extra.ints[3] > 0 {
            m.extra.ints[3] -= 1;
        }
        if m.extra.ints[3] <= 0
            && let Some(p) = w.nearest_player
            && m.distance_sqr(p) <= 4.0
        {
            m.extra.ints[3] = 20;
            events.push(super::MobEvent::AttackPlayer(5.0, pos));
        }
        return;
    }
    if m.kind.id.starts_with("iceandfire:") {
        iceandfire_ai::ai_step(m, w, events);
        return;
    }
    if m.kind.id.starts_with("alexscaves:")
        || m.kind.id.starts_with("dawnera:")
        || m.kind.id.starts_with("relics:")
        || pack2_geo::is_pack2_citadel_type(&m.kind.id)
        || pack3_models::is_pack3_citadel_type(&m.kind.id)
    {
        let is_flyer = matches!(
            m.kind.id.as_str(),
            "alexscaves:subterranodon"
                | "alexscaves:gloomoth"
                | "alexscaves:vesper"
                | "alexscaves:notor"
                | "alexscaves:teletor"
                | "dawnera:dimorphodon"
                | "alexsmobs:hummingbird"
                | "alexsmobs:seagull"
                | "alexsmobs:toucan"
                | "alexsmobs:sunbird"
                | "alexsmobs:sugar_glider"
                | "alexsmobs:spectre"
                | "alexsmobs:potoo"
                | "alexsmobs:shoebill"
                | "alexsmobs:enderiophage"
                | "alexsmobs:farseer"
                | "alexsmobs:guster"
                | "alexsmobs:warped_mosco"
                | "alexsmobs:soul_vulture"
                | "alexsmobs:tarantula_hawk"
                | "alexsmobs:cosmaw"
        );
        tick_smooth_citadel_progress(m, is_flyer);
        if is_flyer && !m.on_ground && m.velocity.y < 0.0 {
            m.velocity.y *= 0.65;
        }
        return;
    }
    if m.kind.id.starts_with("ec_ad:") {
        use astemir::ec_ad_anim;
        match m.kind.id.as_str() {
            "ec_ad:sculkraptor_nest" => {
                m.velocity.x = 0.0;
                m.velocity.z = 0.0;
                m.nav_stop();
            }
            "ec_ad:coralosaur" => {
                let sleeping = m.extra.sitting
                    || m.extra.ints[0] == ec_ad_anim::CORAL_BURIED
                    || m.extra.ints[0] == ec_ad_anim::CORAL_SITTING;
                if m.fluids.in_water {
                    m.no_gravity = !sleeping;
                    if sleeping && m.rider.is_none() {
                        m.nav_stop();
                        m.velocity.x *= 0.6;
                        m.velocity.z *= 0.6;
                        if !m.on_ground {
                            m.velocity.y = (m.velocity.y - 0.025).max(-0.12);
                        }
                    } else if m.rider.is_none() && m.ai.mov.has_wanted() {
                        let dx = m.ai.mov.wanted[0] - m.position.x;
                        let dy = m.ai.mov.wanted[1] - m.position.y;
                        let dz = m.ai.mov.wanted[2] - m.position.z;
                        let dist = (dx * dx + dy * dy + dz * dz).sqrt();
                        if dist < 1.2 {
                            m.ai.mov.operation = super::control::Operation::Wait;
                            m.velocity.x *= 0.7;
                            m.velocity.y *= 0.7;
                            m.velocity.z *= 0.7;
                        } else {
                            let speed = (m.ai.mov.speed_modifier * 0.065).clamp(0.03, 0.14);
                            m.velocity.x = m.velocity.x * 0.78 + (dx / dist) * speed;
                            m.velocity.y = m.velocity.y * 0.78 + (dy / dist) * speed;
                            m.velocity.z = m.velocity.z * 0.78 + (dz / dist) * speed;
                            let yaw = (-dx.atan2(dz)).to_degrees() as f32;
                            m.yaw = yaw;
                            m.body_yaw = yaw;
                        }
                    }
                } else {
                    m.no_gravity = false;
                }
            }
            "ec_ad:chorusoatl" => {
                if m.extra.sitting {
                    m.extra.flag = false;
                }
                let flying = m.extra.flag && m.rider.is_none();
                if flying {
                    m.ai.mov.kind = super::control::MoveKind::Custom;
                    m.ai.nav.kind = super::nav::NavKind::Flying;
                    m.no_gravity = true;
                    m.fall_distance = 0.0;
                    if m.ai.mov.has_wanted() {
                        let dx = m.ai.mov.wanted[0] - m.position.x;
                        let dy = m.ai.mov.wanted[1] - m.position.y;
                        let dz = m.ai.mov.wanted[2] - m.position.z;
                        let dist = (dx * dx + dy * dy + dz * dz).sqrt();
                        if dist < 1.5 {
                            m.ai.mov.operation = super::control::Operation::Wait;
                            m.velocity.x *= 0.75;
                            m.velocity.y *= 0.75;
                            m.velocity.z *= 0.75;
                        } else {
                            let thrust = (m.ai.mov.speed_modifier * 0.065).clamp(0.04, 0.16);
                            m.velocity.x =
                                (m.velocity.x * 0.85 + (dx / dist) * thrust).clamp(-0.65, 0.65);
                            m.velocity.y =
                                (m.velocity.y * 0.85 + (dy / dist) * thrust).clamp(-0.45, 0.45);
                            m.velocity.z =
                                (m.velocity.z * 0.85 + (dz / dist) * thrust).clamp(-0.65, 0.65);
                            let yaw = (-dx.atan2(dz)).to_degrees() as f32;
                            m.yaw = yaw;
                            m.body_yaw = yaw;
                        }
                    } else {
                        m.velocity.x *= 0.92;
                        m.velocity.y *= 0.85;
                        m.velocity.z *= 0.92;
                    }
                } else {
                    m.ai.mov.kind = super::control::MoveKind::Ground;
                    m.ai.nav.kind = super::nav::NavKind::Ground;
                    if m.rider.is_some() {
                        m.no_gravity = m.extra.flag;
                        if m.extra.flag || !m.on_ground {
                            m.fall_distance = 0.0;
                        }
                    } else {
                        m.no_gravity = false;
                        if !m.on_ground && m.velocity.y < -0.15 {
                            // Wing-braked slow descent when landing.
                            m.velocity.y *= 0.78;
                            m.fall_distance = 0.0;
                        }
                    }
                }
            }
            _ => {
                if ec_ad_is_held(m) {
                    m.nav_stop();
                    m.velocity.x *= 0.35;
                    m.velocity.z *= 0.35;
                }
            }
        }
        return;
    }
    match m.species() {
        super::Species::GrizzlyBear => {
            if m.ai.target.is_none() && m.extra.anger > 0 {
                m.extra.anger -= 1;
            }
            if m.extra.sitting && !m.extra.passenger {
                m.nav_stop();
                m.velocity.x *= 0.2;
                m.velocity.z *= 0.2;
                if m.velocity.x.abs() < 0.003 {
                    m.velocity.x = 0.0;
                }
                if m.velocity.z.abs() < 0.003 {
                    m.velocity.z = 0.0;
                }
            }
        }
        super::Species::Roadrunner => {
            super::farm::chicken_flap(m);
            if !m.on_ground && m.velocity.y < 0.0 {
                m.velocity.y *= 0.8;
            }
        }
        super::Species::Crow => {
            super::parrot::calculate_flapping(m);
            if m.extra.sitting || m.extra.passenger || m.extra.in_love > 0 {
                m.extra.flag = false;
            } else if !m.on_ground && !m.fluids.in_water && !m.is_baby() && m.velocity.y < -0.05 {
                // EntityCrow: spread wings when airborne/falling instead of dropping stiffly.
                m.extra.flag = true;
            }
            let is_flying = m.extra.flag;
            if is_flying {
                m.ai.mov.kind = super::control::MoveKind::Custom;
                m.ai.nav.kind = super::nav::NavKind::Flying;
                m.no_gravity = true;
                m.extra.counter2 += 1;
                // Citadel / Alex's Mobs `FlightMoveController`: exact vector3d.scale(speed * 0.7 * 0.05 / d0).
                if !m.extra.sitting && m.ai.mov.has_wanted() {
                    let dx = m.ai.mov.wanted[0] - m.position.x;
                    let dy = m.ai.mov.wanted[1] - m.position.y;
                    let dz = m.ai.mov.wanted[2] - m.position.z;
                    let dist = (dx * dx + dy * dy + dz * dz).sqrt();
                    let bb_size = ((m.kind.width * 2.0 + m.kind.height) / 3.0).max(0.25);
                    if dist < bb_size {
                        m.ai.mov.operation = super::control::Operation::Wait;
                        m.velocity.x *= 0.5;
                        m.velocity.y *= 0.5;
                        m.velocity.z *= 0.5;
                    } else {
                        let scale = m.ai.mov.speed_modifier * 0.7 * 0.05 / dist;
                        m.velocity.x += dx * scale;
                        m.velocity.y += dy * scale;
                        m.velocity.z += dz * scale;
                        let yaw = if let Some(t) = m.target_info(w) {
                            let tx = t.position.x - m.position.x;
                            let tz = t.position.z - m.position.z;
                            (-tx.atan2(tz)).to_degrees() as f32
                        } else {
                            (-m.velocity.x.atan2(m.velocity.z)).to_degrees() as f32
                        };
                        m.yaw = yaw;
                        m.body_yaw = yaw;
                    }
                }
            } else {
                m.ai.mov.kind = super::control::MoveKind::Ground;
                m.ai.nav.kind = super::nav::NavKind::Ground;
                m.no_gravity = false;
                m.extra.counter2 = 0;
                if !m.on_ground && m.velocity.y < 0.0 {
                    m.velocity.y *= 0.65;
                }
            }
        }
        _ => {
            pack1_ai::ai_step_pack1(m, w, events);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mobs::Species;

    fn test_mob(id: &str, species: Species, pos: [f64; 3], body_yaw: f32) -> Mob {
        let mut kind = (*super::super::sensor_scan_tests::kind()).clone();
        kind.id = id.into();
        kind.species = species;
        kind.width = 2.0;
        kind.height = 2.0;
        let mut m = Mob::new(
            9001,
            Arc::new(kind),
            Vec3::new(pos[0], pos[1], pos[2]),
            body_yaw,
        );
        m.body_yaw = body_yaw;
        m
    }

    fn test_ray_box(eye: [f64; 3], dir: [f64; 3], reach: f64, box_: Aabb) -> Option<f64> {
        let lo = box_.min_position();
        let hi = box_.max_position();
        let mins = [lo.x, lo.y, lo.z];
        let maxs = [hi.x, hi.y, hi.z];
        let mut tmin = 0.0_f64;
        let mut tmax = reach;
        for i in 0..3 {
            if dir[i].abs() < 1e-12 {
                if eye[i] < mins[i] || eye[i] > maxs[i] {
                    return None;
                }
            } else {
                let inv = 1.0 / dir[i];
                let mut t1 = (mins[i] - eye[i]) * inv;
                let mut t2 = (maxs[i] - eye[i]) * inv;
                if t1 > t2 {
                    std::mem::swap(&mut t1, &mut t2);
                }
                tmin = tmin.max(t1);
                tmax = tmax.min(t2);
                if tmin > tmax {
                    return None;
                }
            }
        }
        Some(tmin)
    }

    #[test]
    fn therimoss_parts_match_java_simple_part_math() {
        // Yaw = 0 -> forward is +Z.
        let m0 = test_mob(
            "ec_ad:therimoss",
            Species::Therimoss,
            [10.0, 64.0, 20.0],
            0.0,
        );
        let parts = multipart_hitboxes(&m0);
        assert_eq!(parts.len(), 2);
        assert_eq!(parts[0].name, "neck1");
        assert!((parts[0].bounds.min_position().x - 9.5).abs() < 1e-6);
        assert!((parts[0].bounds.max_position().x - 10.5).abs() < 1e-6);
        assert!((parts[0].bounds.min_position().y - 66.5).abs() < 1e-6);
        assert!((parts[0].bounds.max_position().y - 68.5).abs() < 1e-6);
        assert!(
            (parts[0].bounds.min_position().z - (20.0 + f64::from(1.8_f32) - 0.5)).abs() < 1e-6
        );
        assert_eq!(parts[1].name, "neck2");
        assert!((parts[1].bounds.min_position().y - 68.5).abs() < 1e-6);
        assert!((parts[1].bounds.max_position().y - 69.5).abs() < 1e-6);
        assert!((parts[1].bounds.min_position().z - 22.0).abs() < 1e-6);

        // Yaw = 90 -> forward is -X (`(-sin(90), cos(90)) = (-1, 0)`).
        let m90 = test_mob(
            "ec_ad:therimoss",
            Species::Therimoss,
            [10.0, 64.0, 20.0],
            90.0,
        );
        let parts90 = multipart_hitboxes(&m90);
        let center_x =
            (parts90[1].bounds.min_position().x + parts90[1].bounds.max_position().x) * 0.5;
        let center_z =
            (parts90[1].bounds.min_position().z + parts90[1].bounds.max_position().z) * 0.5;
        assert!((center_x - (10.0 - 2.5)).abs() < 1e-5);
        assert!((center_z - 20.0).abs() < 1e-5);
    }

    #[test]
    fn lushsaur_buried_offset_shifts_parts_down_by_one_block() {
        let mut m = test_mob("ec_ad:lushsaur", Species::Lushsaur, [0.0, 64.0, 0.0], 0.0);
        m.id = 9101;
        remove_anim_progress(m.id);
        let normal = multipart_hitboxes(&m);
        assert_eq!(normal.len(), 2);
        assert!((normal[0].bounds.min_position().y - 65.0).abs() < 1e-6);
        assert!((normal[1].bounds.min_position().z - (-2.5 - 0.75)).abs() < 1e-6);

        set_anim_progress(
            m.id,
            AnimProgress {
                buried: true,
                ..Default::default()
            },
        );
        let buried = multipart_hitboxes(&m);
        remove_anim_progress(m.id);
        assert!((buried[0].bounds.min_position().y - 64.0).abs() < 1e-6);
        assert!((buried[1].bounds.min_position().y - 64.0).abs() < 1e-6);
    }

    #[test]
    fn coralosaur_applies_x_rot_yaw_scale_and_buried_offset() {
        let mut m = test_mob(
            "ec_ad:coralosaur",
            Species::Coralosaur,
            [0.0, 64.0, 0.0],
            90.0,
        );
        m.id = 9102;
        m.head_pitch = 30.0;
        m.extra.model_scale = 1.5;
        set_anim_progress(
            m.id,
            AnimProgress {
                buried: true,
                ..Default::default()
            },
        );
        let parts = multipart_hitboxes(&m);
        remove_anim_progress(m.id);
        assert_eq!(parts.len(), 7);
        // head0: offset=(0, 0, 2.0) + buried dy=-2.0 -> (0, -3.0, 3.0) after * 1.5 scale.
        // x_rot = 30 deg -> y1 = -3*cos(30) - 3*sin(30), z1 = 3*cos(30) - 3*sin(30).
        // y_rot = -90 deg -> rx = -z1, ry = y1, rz = 0.
        let x_rad = f64::from(30.0_f32.to_radians());
        let y_rad = f64::from((-90.0_f32).to_radians());
        let oy = -3.0_f64;
        let oz = 3.0_f64;
        let y1 = oy * x_rad.cos() - oz * x_rad.sin();
        let z1 = oz * x_rad.cos() + oy * x_rad.sin();
        let expected_rx = z1 * y_rad.sin();
        let expected_rz = z1 * y_rad.cos();
        let b0 = parts[0].bounds;
        let cx = (b0.min_position().x + b0.max_position().x) * 0.5;
        let cz = (b0.min_position().z + b0.max_position().z) * 0.5;
        assert!((cx - expected_rx).abs() < 1e-5);
        assert!((b0.min_position().y - (64.0 + y1)).abs() < 1e-5);
        assert!((cz - expected_rz).abs() < 1e-5);
        // Scaled width/height: 2.0 * 1.5 = 3.0.
        assert!((b0.max_position().y - b0.min_position().y - 3.0).abs() < 1e-5);
        assert!((b0.max_position().x - b0.min_position().x - 3.0).abs() < 1e-5);
    }

    #[test]
    fn smooth_progress_normalizes_interpolated_citadel_counters() {
        let mut m = test_mob(
            "alexscaves:subterranodon",
            Species::Coralosaur,
            [0.0, 64.0, 0.0],
            0.0,
        );
        m.id = 9201;
        remove_anim_progress(m.id);
        set_anim_progress(
            m.id,
            AnimProgress {
                prev_fly: 0.0,
                fly: 5.0,
                ..Default::default()
            },
        );
        let s = State {
            pos: 0.0,
            speed: 0.0,
            age: 0.0,
            y_rot: 0.0,
            x_rot: 0.0,
            swing: 0.0,
            baby: false,
            partial: 0.5,
        };
        // prevFlyProgress 0 -> flyProgress 5 at half a tick = half of the 0..1 range.
        assert!((smooth_fly_progress(&m, &s) - 0.5).abs() < 1e-6);
        // groundProgress = 5 - flyProgress.
        assert!((smooth_ground_progress(&m, &s) - 0.5).abs() < 1e-6);
        remove_anim_progress(m.id);
    }

    #[test]
    fn raycast_skips_unpickable_parts_and_returns_damage_multiplier() {
        with_test_multipart_hitboxes(|| {
            register_multipart_hitbox(
                "testmod:squid_like",
                MultipartHitboxSpec::Parts(vec![
                    PartBoxSpec {
                        name: "collision_only",
                        base_size: [4.0, 4.0],
                        offset: [0.0, 0.0, 3.0],
                        use_x_rot: false,
                        use_body_yaw: true,
                        damage_multiplier: 2.0,
                        pickable: false,
                        collidable: true,
                        dynamic_offset: None,
                        scale_override: None,
                    },
                    PartBoxSpec {
                        name: "weak_tentacle",
                        base_size: [1.0, 1.0],
                        offset: [0.0, 0.0, 6.0],
                        use_x_rot: false,
                        use_body_yaw: true,
                        damage_multiplier: 0.5,
                        pickable: true,
                        collidable: true,
                        dynamic_offset: None,
                        scale_override: None,
                    },
                ]),
            );
            let m = test_mob("testmod:squid_like", Species::Squid, [0.0, 64.0, 0.0], 0.0);
            // Shoot ray from z=2.0 toward +Z at y=64.5 (misses root box at z=-1..1,
            // passes straight through unpickable collision_only at z=1..5, hits weak_tentacle at z=5.5..6.5).
            let hit =
                raycast_mob_with_parts(&m, [0.0, 64.5, 2.0], [0.0, 0.0, 1.0], 10.0, test_ray_box);
            assert_eq!(hit.map(|(_, idx)| idx), Some(Some(1)));
            assert!((hit.unwrap().0 - 3.5).abs() < 1e-6);
            assert!((part_damage_multiplier(&m, Some(1)) - 0.5).abs() < 1e-6);
            assert!((part_damage_multiplier(&m, None) - 1.0).abs() < 1e-6);

            fn custom_non_contiguous(m: &Mob, out: &mut Vec<ResolvedPartHitbox>) {
                out.push(ResolvedPartHitbox {
                    index: 5,
                    name: "custom_part",
                    bounds: m.bounds(),
                    damage_multiplier: 0.25,
                    pickable: true,
                    collidable: true,
                });
            }
            register_multipart_hitbox(
                "testmod:custom_multipart",
                MultipartHitboxSpec::Custom(custom_non_contiguous),
            );
            let custom_mob = test_mob(
                "testmod:custom_multipart",
                Species::Cow,
                [0.0, 64.0, 0.0],
                0.0,
            );
            assert!((part_damage_multiplier(&custom_mob, Some(5)) - 0.25).abs() < 1e-6);
            assert!((part_damage_multiplier(&custom_mob, Some(0)) - 1.0).abs() < 1e-6);
        });
        assert!(!has_multipart_hitbox("testmod:squid_like"));
    }

    #[test]
    fn per_mod_citadel_entity_registration_and_pack1_layers_delegation() {
        fn test_body(_: &Mob) -> Option<(&'static str, &'static str)> {
            Some(("testmod:custom#main", "testmod:entity/custom"))
        }
        fn test_model() -> Arc<Part> {
            Arc::new(Part::parse("root", &serde_json::Value::Null))
        }
        with_test_citadel(|| {
            register_citadel_model("testmod:custom_model", test_model);
            register_citadel_entity(
                "testmod:custom_dino",
                CitadelEntityEntry {
                    dimensions: Some((1.25, 2.5, 1.9)),
                    body: Some(test_body),
                    ..Default::default()
                },
            );
            assert!(is_citadel_type("testmod:custom_dino"));
            assert_eq!(
                override_dimensions("testmod:custom_dino", 0.6, 1.8, 1.6),
                (1.25, 2.5, 1.9)
            );
            assert!(model("testmod:custom_model").is_some());
            let m = test_mob("testmod:custom_dino", Species::Cow, [0.0, 64.0, 0.0], 0.0);
            assert_eq!(
                body(&m),
                Some(("testmod:custom#main", "testmod:entity/custom"))
            );
        });
        assert!(!is_citadel_type("testmod:custom_dino"));
        assert!(model("testmod:custom_model").is_none());

        // Verify citadel::layers now delegates to pack1_models::layers (e.g. bald_eagle hood).
        let mut eagle = test_mob(
            "alexsmobs:bald_eagle",
            Species::BaldEagle,
            [0.0, 64.0, 0.0],
            0.0,
        );
        eagle.id = 9103;
        eagle.extra.flag2 = true;
        let eagle_layers = layers(&eagle);
        assert_eq!(eagle_layers.len(), 1);
        assert_eq!(eagle_layers[0].texture, "alexsmobs:entity/bald_eagle_hood");
    }

    #[test]
    fn archies_dynamic_glow_and_bloom_layers_match_java() {
        let mut sculk = test_mob("ec_ad:sculksaur", Species::Warden, [0.0, 64.0, 0.0], 0.0);
        sculk.age = 52; // cos(52 * 0.06) ~= -1.0 -> dim idle breathing (~0.10)
        let idle_alpha = sculksaur_glow_alpha(&sculk);
        assert!(idle_alpha < 0.25, "idle breath trough: {idle_alpha}");
        // During SCULK_ROAR at 2.5s (tick 50 inside 0.7s..=4.7s), glow surges bright!
        sculk.extra.ints[3] =
            astemir::ec_ad_anim::pack_action(astemir::ec_ad_anim::SCULK_ROAR, 50, 100, 1);
        let roar_alpha = sculksaur_glow_alpha(&sculk);
        assert!(roar_alpha >= 0.70, "roar glow surge: {roar_alpha}");
        let sculk_layers = layers(&sculk);
        assert_eq!(sculk_layers.len(), 1);
        assert!(sculk_layers[0].bloom_pass);
        assert!(sculk_layers[0].translucent_eyes);

        let mut obsidi = test_mob(
            "ec_ad:obsidiceratops",
            Species::Ravager,
            [0.0, 64.0, 0.0],
            0.0,
        );
        obsidi.age = 10;
        obsidi.extra.ints[2] = 0; // NORMAL lava
        let normal_layers = layers(&obsidi);
        assert!(normal_layers[0].bloom_pass && normal_layers[0].translucent_eyes);
        obsidi.extra.ints[2] = 2; // EMPTY lava -> no bloom, non-emissive
        let empty_layers = layers(&obsidi);
        assert!(!empty_layers[0].bloom_pass && !empty_layers[0].full_bright);
    }

    #[test]
    fn citadel_add_box_skips_degenerate_faces_and_keeps_uvs_inside_atlas() {
        // 1. Zero-thickness plane with negative UV origin (`alexscaves_models.rs`: `[0, 5, 7], uv [0, -2]`):
        // only the 2 non-degenerate east/west faces emit, and every UV stays inside [0.0, 1.0].
        let mut flat = Vec::new();
        add_box(
            &mut flat,
            [64.0, 64.0],
            [0.0, -2.5, -3.5],
            [0.0, 5.0, 7.0],
            [0.0, -2.0],
            0.0,
            false,
        );
        assert_eq!(flat.len(), 2);
        for poly in &flat {
            for v in &poly.vertices {
                assert!(
                    (0.0..=1.0).contains(&v[3]) && (0.0..=1.0).contains(&v[4]),
                    "flat-plane UV leaked outside [0, 1]: {:?}",
                    v
                );
            }
        }
        // 2. `RaycatModel` tail/paw box `(48, 55, 2, 2, 8)` on `64x64` (`u_max=68, v_max=65`):
        // must never emit UVs > 1.0 that bleed neighboring sprites in the shared entity atlas.
        let mut raycat_box = Vec::new();
        add_box(
            &mut raycat_box,
            [64.0, 64.0],
            [-1.0, -1.0, 0.0],
            [2.0, 2.0, 8.0],
            [48.0, 55.0],
            0.0,
            false,
        );
        assert_eq!(raycat_box.len(), 6);
        for poly in &raycat_box {
            for v in &poly.vertices {
                assert!(
                    (0.0..=1.0).contains(&v[3]) && (0.0..=1.0).contains(&v[4]),
                    "raycat box UV leaked outside [0, 1]: {:?}",
                    v
                );
            }
        }
    }
}
