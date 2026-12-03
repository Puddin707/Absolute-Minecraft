//! Generic AstemirLib (`.astemirmodel` JSON) model & keyframe animation loader
//! for Archie's Dinosaurs (`ec_ad`).

use super::{CORNER, FACES, Mob, Part, Polygon, Poses, State, anim_progress};
use serde::Deserialize;
use std::collections::HashMap;
use std::sync::{Arc, OnceLock};

#[derive(Deserialize)]
#[serde(untagged)]
enum AstemirAnims {
    Map(HashMap<String, AstemirAnim>),
    List(Vec<AstemirNamedAnim>),
}

impl Default for AstemirAnims {
    fn default() -> Self {
        Self::Map(HashMap::new())
    }
}

#[derive(Deserialize)]
struct AstemirNamedAnim {
    name: String,
    #[serde(default)]
    length: f32,
    #[serde(default)]
    r#loop: Option<serde_json::Value>,
    #[serde(default)]
    bones: HashMap<String, AstemirBoneAnim>,
}

#[derive(Deserialize)]
struct AstemirFile {
    texture_width: f32,
    texture_height: f32,
    #[serde(default)]
    bones: Vec<AstemirBone>,
    #[serde(default)]
    animations: AstemirAnims,
}

#[derive(Deserialize)]
struct AstemirBone {
    name: String,
    #[serde(default)]
    parent: Option<String>,
    #[serde(default)]
    pivot: [f32; 3],
    #[serde(default)]
    rotation: [f32; 3],
    #[serde(default)]
    cubes: Vec<AstemirCube>,
}

#[derive(Deserialize)]
struct AstemirCube {
    origin: [f32; 3],
    size: [f32; 3],
    #[serde(default)]
    pivot: Option<[f32; 3]>,
    #[serde(default)]
    rotation: Option<[f32; 3]>,
    #[serde(default)]
    inflate: f32,
    #[serde(default)]
    faces: AstemirFaces,
}

#[derive(Default, Deserialize)]
struct AstemirFaces {
    north: Option<AstemirFace>,
    south: Option<AstemirFace>,
    east: Option<AstemirFace>,
    west: Option<AstemirFace>,
    up: Option<AstemirFace>,
    down: Option<AstemirFace>,
}

#[derive(Deserialize)]
struct AstemirFace {
    uv: [f32; 4],
}

#[derive(Deserialize)]
struct AstemirAnim {
    #[serde(default)]
    length: f32,
    #[serde(default)]
    r#loop: Option<String>,
    #[serde(default)]
    bones: HashMap<String, AstemirBoneAnim>,
}

#[derive(Deserialize)]
struct AstemirBoneAnim {
    #[serde(default)]
    rotation: Vec<AstemirKeyframe>,
    #[serde(default)]
    position: Vec<AstemirKeyframe>,
    #[serde(default)]
    scale: Vec<AstemirKeyframe>,
}

#[derive(Deserialize)]
struct AstemirKeyframe {
    #[serde(default)]
    time: f32,
    #[serde(default, deserialize_with = "de_vec3")]
    value: [f32; 3],
}

fn de_vec3<'de, D>(deserializer: D) -> Result<[f32; 3], D::Error>
where
    D: serde::Deserializer<'de>,
{
    let v = serde_json::Value::deserialize(deserializer)?;
    if let Some(arr) = v.as_array() {
        let x = arr.first().and_then(|x| x.as_f64()).unwrap_or(0.0) as f32;
        let y = arr.get(1).and_then(|x| x.as_f64()).unwrap_or(0.0) as f32;
        let z = arr.get(2).and_then(|x| x.as_f64()).unwrap_or(0.0) as f32;
        return Ok([x, y, z]);
    }
    Ok([0.0, 0.0, 0.0])
}

struct CompiledAstemir {
    part: Arc<Part>,
    anims: HashMap<String, AstemirAnim>,
}

fn add_per_face_box(out: &mut Vec<Polygon>, tex: [f32; 2], pivot: [f32; 3], cube: &AstemirCube) {
    let inf = cube.inflate;
    let [ox, oy, oz] = cube.origin;
    let [sx, sy, sz] = cube.size;
    let [px, py, pz] = pivot;
    let lo = [ox - px - inf, py - (oy + sy) - inf, oz - pz - inf];
    let hi = [ox + sx - px + inf, py - oy + inf, oz + sz - pz + inf];
    let corner = |i: usize| -> [f32; 3] {
        std::array::from_fn(|a| if CORNER[i][a] { hi[a] } else { lo[a] })
    };
    let face_uvs = [
        cube.faces.up.as_ref().map(|f| f.uv),
        cube.faces.down.as_ref().map(|f| f.uv),
        cube.faces.west.as_ref().map(|f| f.uv),
        cube.faces.north.as_ref().map(|f| f.uv),
        cube.faces.east.as_ref().map(|f| f.uv),
        cube.faces.south.as_ref().map(|f| f.uv),
    ];
    for ((corners, base_normal), maybe_uv) in FACES.iter().zip(face_uvs) {
        let Some([u1, v1, u2, v2]) = maybe_uv else {
            continue;
        };
        let uvs = [(u2, v1), (u1, v1), (u1, v2), (u2, v2)];
        let vertices: [[f32; 5]; 4] = std::array::from_fn(|k| {
            let [x, y, z] = corner(corners[k]);
            [x, y, z, uvs[k].0 / tex[0], uvs[k].1 / tex[1]]
        });
        out.push(Polygon {
            normal: *base_normal,
            vertices,
            cull_back: false,
        });
    }
}

fn build_part_tree(
    bone_idx: usize,
    bones: &[AstemirBone],
    children_map: &HashMap<String, Vec<usize>>,
    parent_pivot: [f32; 3],
    tex: [f32; 2],
    is_root: bool,
) -> Part {
    let bone = &bones[bone_idx];
    let pos = if is_root {
        [bone.pivot[0], 24.0 - bone.pivot[1], bone.pivot[2]]
    } else {
        [
            bone.pivot[0] - parent_pivot[0],
            -(bone.pivot[1] - parent_pivot[1]),
            bone.pivot[2] - parent_pivot[2],
        ]
    };
    let rot = [
        bone.rotation[0].to_radians(),
        -bone.rotation[1].to_radians(),
        -bone.rotation[2].to_radians(),
    ];
    let mut polygons = Vec::new();
    let mut children = Vec::new();
    for (ci, cube) in bone.cubes.iter().enumerate() {
        if let Some(c_rot) = cube.rotation {
            let cp = cube.pivot.unwrap_or(bone.pivot);
            let mut c_polys = Vec::new();
            add_per_face_box(&mut c_polys, tex, cp, cube);
            children.push(Part {
                name: format!("{}_c{ci}", bone.name),
                pose: [
                    cp[0] - bone.pivot[0],
                    -(cp[1] - bone.pivot[1]),
                    cp[2] - bone.pivot[2],
                    c_rot[0].to_radians(),
                    -c_rot[1].to_radians(),
                    -c_rot[2].to_radians(),
                    1.0,
                    1.0,
                    1.0,
                ],
                polygons: c_polys,
                children: Vec::new(),
            });
        } else {
            add_per_face_box(&mut polygons, tex, bone.pivot, cube);
        }
    }
    if let Some(kids) = children_map.get(&bone.name) {
        for &ki in kids {
            children.push(build_part_tree(
                ki,
                bones,
                children_map,
                bone.pivot,
                tex,
                false,
            ));
        }
    }
    Part {
        name: bone.name.clone(),
        pose: [
            pos[0], pos[1], pos[2], rot[0], rot[1], rot[2], 1.0, 1.0, 1.0,
        ],
        polygons,
        children,
    }
}

fn compile_player_anims(json_src: &str) -> HashMap<String, AstemirAnim> {
    let list: Vec<AstemirNamedAnim> =
        serde_json::from_str(json_src).expect("valid player astemiranim json");
    list.into_iter()
        .map(|na| {
            let r#loop = match na.r#loop {
                Some(serde_json::Value::Bool(true)) => Some("loop".to_string()),
                Some(serde_json::Value::String(s)) => Some(s),
                _ => None,
            };
            (
                na.name,
                AstemirAnim {
                    length: na.length,
                    r#loop,
                    bones: na.bones,
                },
            )
        })
        .collect()
}

fn map_player_bone(bone: &str) -> Option<&'static str> {
    match bone {
        "waist" => Some("body"),
        "head" => Some("head"),
        "rightArm" => Some("right_arm"),
        "leftArm" => Some("left_arm"),
        "rightLeg" => Some("right_leg"),
        "leftLeg" => Some("left_leg"),
        _ => None,
    }
}

fn apply_player_astemir_anim(anim: &AstemirAnim, age_sec: f32, weight: f32, p: &mut Poses) {
    if weight <= 0.0 || anim.length <= 0.0 {
        return;
    }
    let t = if anim.r#loop.as_deref() == Some("loop") {
        age_sec.rem_euclid(anim.length)
    } else {
        age_sec.min(anim.length)
    };
    for (bone, ba) in &anim.bones {
        let Some(target) = map_player_bone(bone) else {
            continue;
        };
        if !ba.rotation.is_empty() {
            let r = sample_keyframes(&ba.rotation, t);
            let pose = p.get(target);
            pose[3] += r[0].to_radians() * weight;
            pose[4] -= r[1].to_radians() * weight;
            pose[5] -= r[2].to_radians() * weight;
        }
        if !ba.position.is_empty() {
            let pos = sample_keyframes(&ba.position, t);
            let pose = p.get(target);
            pose[0] += pos[0] * weight;
            pose[1] -= pos[1] * weight;
            pose[2] += pos[2] * weight;
        }
    }
}

/// Applies Archie's Dinosaurs `player/riding/therimoss.astemiranim` onto a riding player's `Poses`.
pub fn anim_player_therimoss(m: &Mob, s: &State, p: &mut Poses) {
    static ANIMS: OnceLock<HashMap<String, AstemirAnim>> = OnceLock::new();
    let anims = ANIMS.get_or_init(|| {
        compile_player_anims(include_str!(
            "../../../../../horizon-mods/archies_dinosaurs/assets/ec_ad/animations/player/riding/therimoss.astemiranim"
        ))
    });
    let anim_name = match m.extra.ints[6] {
        2 => "therimoss.walk",
        3 => "therimoss.run",
        4 => "therimoss.climb_up",
        5 => "therimoss.jump",
        6 => "therimoss.fall_idle",
        7 => "therimoss.player_melee_auto",
        8 => "therimoss.death",
        _ => "therimoss.idle",
    };
    // Clear vanilla humanoid riding offsets so Astemir's riding pose drives torso/limbs cleanly.
    for part in ["body", "right_arm", "left_arm", "right_leg", "left_leg"] {
        let pose = p.get(part);
        pose[3] = 0.0;
        pose[4] = 0.0;
        pose[5] = 0.0;
    }
    if let Some(anim) = anims.get(anim_name).or_else(|| anims.get("therimoss.idle")) {
        apply_player_astemir_anim(anim, s.age / 20.0, 1.0, p);
    }
}

/// Applies Archie's Dinosaurs `player/attachable/therimoss_claws.astemiranim` onto a player's `Poses`.
pub fn anim_player_theri_claws(m: &Mob, s: &State, p: &mut Poses) {
    static ANIMS: OnceLock<HashMap<String, AstemirAnim>> = OnceLock::new();
    let anims = ANIMS.get_or_init(|| {
        compile_player_anims(include_str!(
            "../../../../../horizon-mods/archies_dinosaurs/assets/ec_ad/animations/player/attachable/therimoss_claws.astemiranim"
        ))
    });
    match m.extra.ints[7] {
        1 => {
            if let Some(anim) = anims.get("theri_claws.attack_third_person") {
                let time = if s.swing > 0.0 {
                    s.swing * anim.length
                } else {
                    s.age / 20.0
                };
                apply_player_astemir_anim(anim, time, 1.0, p);
            }
        }
        2 => {
            if let Some(anim) = anims.get("theri_claws.slide_third_person") {
                apply_player_astemir_anim(anim, s.age / 20.0, 1.0, p);
            }
        }
        _ => {}
    }
}

fn compile_astemir(json_src: &str) -> CompiledAstemir {
    let file: AstemirFile = serde_json::from_str(json_src).expect("valid astemir model json");
    let tex = [file.texture_width.max(1.0), file.texture_height.max(1.0)];
    let mut children_map: HashMap<String, Vec<usize>> = HashMap::new();
    let mut root_idx = 0usize;
    for (i, b) in file.bones.iter().enumerate() {
        if let Some(parent) = &b.parent {
            children_map.entry(parent.clone()).or_default().push(i);
        } else {
            root_idx = i;
        }
    }
    let part = Arc::new(build_part_tree(
        root_idx,
        &file.bones,
        &children_map,
        [0.0, 0.0, 0.0],
        tex,
        true,
    ));
    let anims = match file.animations {
        AstemirAnims::Map(m) => m,
        AstemirAnims::List(list) => list
            .into_iter()
            .map(|a| {
                (
                    a.name,
                    AstemirAnim {
                        length: a.length,
                        r#loop: a.r#loop.and_then(|v| match v {
                            serde_json::Value::String(s) => Some(s),
                            serde_json::Value::Bool(true) => Some("loop".to_owned()),
                            _ => None,
                        }),
                        bones: a.bones,
                    },
                )
            })
            .collect(),
    };
    CompiledAstemir { part, anims }
}

fn sample_keyframes(kfs: &[AstemirKeyframe], t: f32) -> [f32; 3] {
    if kfs.is_empty() {
        return [0.0; 3];
    }
    if t <= kfs[0].time || kfs.len() == 1 {
        return kfs[0].value;
    }
    for w in kfs.windows(2) {
        if t <= w[1].time {
            let dt = (w[1].time - w[0].time).max(1e-5);
            let a = ((t - w[0].time) / dt).clamp(0.0, 1.0);
            return [
                w[0].value[0] + (w[1].value[0] - w[0].value[0]) * a,
                w[0].value[1] + (w[1].value[1] - w[0].value[1]) * a,
                w[0].value[2] + (w[1].value[2] - w[0].value[2]) * a,
            ];
        }
    }
    kfs[kfs.len() - 1].value
}

fn apply_astemir_anim(anim: &AstemirAnim, age_sec: f32, weight: f32, p: &mut Poses) {
    if weight <= 0.001 || anim.length <= 0.0 {
        return;
    }
    let t = if anim.r#loop.as_deref() == Some("loop") {
        age_sec.rem_euclid(anim.length)
    } else {
        age_sec.min(anim.length)
    };
    for (bone, ba) in &anim.bones {
        if !ba.rotation.is_empty() {
            let r = sample_keyframes(&ba.rotation, t);
            let pose = p.get(bone);
            pose[3] += r[0].to_radians() * weight;
            pose[4] -= r[1].to_radians() * weight;
            pose[5] -= r[2].to_radians() * weight;
        }
        if !ba.position.is_empty() {
            let pos = sample_keyframes(&ba.position, t);
            let pose = p.get(bone);
            pose[0] += pos[0] * weight;
            pose[1] -= pos[1] * weight;
            pose[2] += pos[2] * weight;
        }
        if !ba.scale.is_empty() {
            let sc = sample_keyframes(&ba.scale, t);
            let pose = p.get(bone);
            pose[6] *= 1.0 + (sc[0] - 1.0) * weight;
            pose[7] *= 1.0 + (sc[1] - 1.0) * weight;
            pose[8] *= 1.0 + (sc[2] - 1.0) * weight;
        }
    }
}

fn hide_state_bones(m: &Mob, p: &mut Poses) {
    p.visible("vfx", false);
    if !m.extra.saddled() {
        for bone in [
            "saddle",
            "saddle_seat",
            "saddle_head",
            "saddle_body",
            "saddle_neck1",
            "saddle_neck2",
        ] {
            p.visible(bone, false);
        }
    }
}

fn lushsaur_compiled(baby: bool) -> &'static CompiledAstemir {
    static ADULT: OnceLock<CompiledAstemir> = OnceLock::new();
    static BABY: OnceLock<CompiledAstemir> = OnceLock::new();
    if baby {
        BABY.get_or_init(|| {
            compile_astemir(include_str!(
                "../../../../../horizon-mods/archies_dinosaurs/assets/ec_ad/models/entity/lushsaur_baby.json"
            ))
        })
    } else {
        ADULT.get_or_init(|| {
            compile_astemir(include_str!(
                "../../../../../horizon-mods/archies_dinosaurs/assets/ec_ad/models/entity/lushsaur.json"
            ))
        })
    }
}

pub fn lushsaur_model(baby: bool) -> Arc<Part> {
    lushsaur_compiled(baby).part.clone()
}

pub fn anim_lushsaur(m: &Mob, s: &State, p: &mut Poses) {
    let compiled = lushsaur_compiled(m.is_baby());
    let st = anim_progress(m);
    let age_sec = s.age / 20.0;
    hide_state_bones(m, p);

    if m.death_time > 0
        && let Some(anim) = compiled.anims.get("death")
    {
        apply_astemir_anim(anim, m.death_time as f32 / 20.0, 1.0, p);
        return;
    }

    if m.extra.sitting {
        if let Some(anim) = compiled
            .anims
            .get("rest")
            .or_else(|| compiled.anims.get("idle"))
        {
            apply_astemir_anim(anim, age_sec, 1.0, p);
        }
    } else if s.speed > 0.08 {
        let run_name = if s.speed > 0.45 && compiled.anims.contains_key("run") {
            "run"
        } else {
            "walk"
        };
        if let Some(anim) = compiled.anims.get(run_name) {
            let w = (s.speed * 3.0).clamp(0.45, 1.0);
            apply_astemir_anim(anim, s.pos * 0.25, w, p);
        }
    } else if let Some(anim) = compiled.anims.get("idle") {
        apply_astemir_anim(anim, age_sec, 1.0, p);
    }

    if st.attack > 0.0
        && let Some(anim) = compiled
            .anims
            .get("attack1")
            .or_else(|| compiled.anims.get("roar"))
    {
        apply_astemir_anim(
            anim,
            (5.0 - st.attack) * 0.12,
            (st.attack / 5.0).min(1.0),
            p,
        );
    }

    super::face_target(p, s.y_rot, s.x_rot, 0.85, &["head", "neck"]);
}

fn therimoss_compiled(baby: bool) -> &'static CompiledAstemir {
    static ADULT: OnceLock<CompiledAstemir> = OnceLock::new();
    static BABY: OnceLock<CompiledAstemir> = OnceLock::new();
    if baby {
        BABY.get_or_init(|| {
            compile_astemir(include_str!(
                "../../../../../horizon-mods/archies_dinosaurs/assets/ec_ad/models/entity/therimoss_baby.json"
            ))
        })
    } else {
        ADULT.get_or_init(|| {
            compile_astemir(include_str!(
                "../../../../../horizon-mods/archies_dinosaurs/assets/ec_ad/models/entity/therimoss.json"
            ))
        })
    }
}

pub fn therimoss_model(baby: bool) -> Arc<Part> {
    therimoss_compiled(baby).part.clone()
}

fn therimoss_projectile_compiled() -> &'static CompiledAstemir {
    static MODEL: OnceLock<CompiledAstemir> = OnceLock::new();
    MODEL.get_or_init(|| {
        compile_astemir(include_str!(
            "../../../../../horizon-mods/archies_dinosaurs/assets/ec_ad/models/entity/therimoss_projectile.json"
        ))
    })
}

/// 3D model for `ec_ad:therimoss_projectile`.
pub fn therimoss_projectile_model() -> Arc<Part> {
    therimoss_projectile_compiled().part.clone()
}

/// Applies the spinning `"thrown"` animation of `therimoss_projectile.json`.
pub fn anim_therimoss_projectile(age_sec: f32, p: &mut Poses) {
    if let Some(anim) = therimoss_projectile_compiled().anims.get("thrown") {
        apply_astemir_anim(anim, age_sec, 1.0, p);
    }
}

/// 3D attachable model for player-held `ec_ad:theri_claw_*` (`therimoss_claws.json`).
pub fn therimoss_claws_model() -> Arc<Part> {
    static MODEL: OnceLock<CompiledAstemir> = OnceLock::new();
    MODEL
        .get_or_init(|| {
            compile_astemir(include_str!(
                "../../../../../horizon-mods/archies_dinosaurs/assets/ec_ad/models/attachable/therimoss_claws.json"
            ))
        })
        .part
        .clone()
}

pub fn anim_therimoss(m: &Mob, s: &State, p: &mut Poses) {
    let compiled = therimoss_compiled(m.is_baby());
    let st = anim_progress(m);
    let age_sec = s.age / 20.0;
    hide_state_bones(m, p);

    if m.death_time > 0
        && let Some(anim) = compiled.anims.get("death")
    {
        apply_astemir_anim(anim, m.death_time as f32 / 20.0, 1.0, p);
        return;
    }

    if m.extra.sitting {
        if let Some(anim) = compiled
            .anims
            .get("resting")
            .or_else(|| compiled.anims.get("idle"))
        {
            apply_astemir_anim(anim, age_sec, 1.0, p);
        }
    } else if m.extra.flag2 {
        let climb_name = if m.velocity.y > 0.02 {
            "climb_up"
        } else if m.velocity.y < -0.02 {
            "climb_down"
        } else {
            "climb_idle"
        };
        if let Some(anim) = compiled
            .anims
            .get(climb_name)
            .or_else(|| compiled.anims.get("climb_idle"))
        {
            apply_astemir_anim(anim, age_sec, 1.0, p);
        }
    } else if !m.on_ground && m.velocity.y < -0.15 {
        if let Some(anim) = compiled
            .anims
            .get("fall_idle")
            .or_else(|| compiled.anims.get("idle"))
        {
            apply_astemir_anim(anim, age_sec, 1.0, p);
        }
    } else if s.speed > 0.08 {
        let run_name = if s.speed > 0.45 && compiled.anims.contains_key("run") {
            "run"
        } else {
            "walk"
        };
        if let Some(anim) = compiled.anims.get(run_name) {
            apply_astemir_anim(anim, s.pos * 0.25, (s.speed * 3.0).clamp(0.45, 1.0), p);
        }
    } else if let Some(anim) = compiled.anims.get("idle") {
        apply_astemir_anim(anim, age_sec, 1.0, p);
    }

    if st.attack > 0.0
        && let Some(anim) = compiled
            .anims
            .get("attack1")
            .or_else(|| compiled.anims.get("attack2"))
            .or_else(|| compiled.anims.get("attack3"))
    {
        apply_astemir_anim(
            anim,
            (5.0 - st.attack) * 0.12,
            (st.attack / 5.0).min(1.0),
            p,
        );
    }

    super::face_target(p, s.y_rot, s.x_rot, 0.85, &["head", "neck"]);
}

fn obsidiceratops_compiled(baby: bool) -> &'static CompiledAstemir {
    static ADULT: OnceLock<CompiledAstemir> = OnceLock::new();
    static BABY: OnceLock<CompiledAstemir> = OnceLock::new();
    if baby {
        BABY.get_or_init(|| {
            compile_astemir(include_str!(
                "../../../../../horizon-mods/archies_dinosaurs/assets/ec_ad/models/entity/obsidiceratops_baby.json"
            ))
        })
    } else {
        ADULT.get_or_init(|| {
            compile_astemir(include_str!(
                "../../../../../horizon-mods/archies_dinosaurs/assets/ec_ad/models/entity/obsidiceratops.json"
            ))
        })
    }
}

pub fn obsidiceratops_model(baby: bool) -> Arc<Part> {
    obsidiceratops_compiled(baby).part.clone()
}

pub fn anim_obsidiceratops(m: &Mob, s: &State, p: &mut Poses) {
    let compiled = obsidiceratops_compiled(m.is_baby());
    let st = anim_progress(m);
    let age_sec = s.age / 20.0;
    hide_state_bones(m, p);

    if m.death_time > 0
        && let Some(anim) = compiled.anims.get("death")
    {
        apply_astemir_anim(anim, m.death_time as f32 / 20.0, 1.0, p);
        return;
    }

    if m.extra.sitting {
        if let Some(anim) = compiled
            .anims
            .get("eat")
            .or_else(|| compiled.anims.get("idle"))
        {
            apply_astemir_anim(anim, age_sec, 1.0, p);
        }
    } else if s.speed > 0.08 {
        let run_name = if st.attack > 5.0 && compiled.anims.contains_key("charge") {
            "charge"
        } else if s.speed > 0.45 && compiled.anims.contains_key("run") {
            "run"
        } else {
            "walk"
        };
        if let Some(anim) = compiled.anims.get(run_name) {
            apply_astemir_anim(anim, s.pos * 0.25, (s.speed * 3.0).clamp(0.45, 1.0), p);
        }
    } else if let Some(anim) = compiled.anims.get("idle") {
        apply_astemir_anim(anim, age_sec, 1.0, p);
    }

    if st.attack > 0.0
        && let Some(anim) = compiled
            .anims
            .get("attack1")
            .or_else(|| compiled.anims.get("attack2"))
            .or_else(|| compiled.anims.get("agro"))
    {
        apply_astemir_anim(
            anim,
            (5.0 - st.attack) * 0.12,
            (st.attack / 5.0).min(1.0),
            p,
        );
    }

    super::face_target(p, s.y_rot, s.x_rot, 0.85, &["head", "neck"]);
}

fn sculkraptor_compiled(baby: bool) -> &'static CompiledAstemir {
    static ADULT: OnceLock<CompiledAstemir> = OnceLock::new();
    static BABY: OnceLock<CompiledAstemir> = OnceLock::new();
    if baby {
        BABY.get_or_init(|| {
            compile_astemir(include_str!(
                "../../../../../horizon-mods/archies_dinosaurs/assets/ec_ad/models/entity/sculkraptor_baby.json"
            ))
        })
    } else {
        ADULT.get_or_init(|| {
            compile_astemir(include_str!(
                "../../../../../horizon-mods/archies_dinosaurs/assets/ec_ad/models/entity/sculkraptor.json"
            ))
        })
    }
}

pub fn sculkraptor_model(baby: bool) -> Arc<Part> {
    sculkraptor_compiled(baby).part.clone()
}

pub fn anim_sculkraptor(m: &Mob, s: &State, p: &mut Poses) {
    let compiled = sculkraptor_compiled(m.is_baby());
    let st = anim_progress(m);
    let age_sec = s.age / 20.0;
    hide_state_bones(m, p);

    if m.death_time > 0
        && let Some(anim) = compiled.anims.get("animation.ec_ad.sculkraptor.death")
    {
        apply_astemir_anim(anim, m.death_time as f32 / 20.0, 1.0, p);
        return;
    }

    if m.extra.sitting {
        if let Some(anim) = compiled
            .anims
            .get("animation.ec_ad.sculkraptor.sniff")
            .or_else(|| compiled.anims.get("animation.ec_ad.sculkraptor.idle"))
        {
            apply_astemir_anim(anim, age_sec, 1.0, p);
        }
    } else if s.speed > 0.08 {
        let run_name = if s.speed > 0.45
            && compiled
                .anims
                .contains_key("animation.ec_ad.sculkraptor.run")
        {
            "animation.ec_ad.sculkraptor.run"
        } else {
            "animation.ec_ad.sculkraptor.walk"
        };
        if let Some(anim) = compiled.anims.get(run_name) {
            apply_astemir_anim(anim, s.pos * 0.25, (s.speed * 3.0).clamp(0.45, 1.0), p);
        }
    } else if let Some(anim) = compiled.anims.get("animation.ec_ad.sculkraptor.idle") {
        apply_astemir_anim(anim, age_sec, 1.0, p);
    }

    if st.attack > 0.0 {
        let atk_name = if st.attack > 6.0 {
            "animation.ec_ad.sculkraptor.scream"
        } else if st.attack > 3.0 {
            "animation.ec_ad.sculkraptor.ranged"
        } else {
            "animation.ec_ad.sculkraptor.bite"
        };
        if let Some(anim) = compiled
            .anims
            .get(atk_name)
            .or_else(|| compiled.anims.get("animation.ec_ad.sculkraptor.bite"))
        {
            apply_astemir_anim(
                anim,
                (5.0 - st.attack.min(5.0)) * 0.12,
                (st.attack / 5.0).min(1.0),
                p,
            );
        }
    }

    super::face_target(p, s.y_rot, s.x_rot, 0.85, &["head", "neck"]);
}

fn sculksaur_compiled() -> &'static CompiledAstemir {
    static ADULT: OnceLock<CompiledAstemir> = OnceLock::new();
    ADULT.get_or_init(|| {
        compile_astemir(include_str!(
            "../../../../../horizon-mods/archies_dinosaurs/assets/ec_ad/models/entity/sculksaur.json"
        ))
    })
}

pub fn sculksaur_model() -> Arc<Part> {
    sculksaur_compiled().part.clone()
}

pub fn anim_sculksaur(m: &Mob, s: &State, p: &mut Poses) {
    let compiled = sculksaur_compiled();
    let st = anim_progress(m);
    let age_sec = s.age / 20.0;
    hide_state_bones(m, p);

    if m.death_time > 0
        && let Some(anim) = compiled.anims.get("animation.ec_ad.sculksaur.death")
    {
        apply_astemir_anim(anim, m.death_time as f32 / 20.0, 1.0, p);
        return;
    }

    if s.speed > 0.08 {
        let run_name = if s.speed > 0.45
            && compiled
                .anims
                .contains_key("animation.ec_ad.sculksaur.run1")
        {
            "animation.ec_ad.sculksaur.run1"
        } else {
            "animation.ec_ad.sculksaur.walk"
        };
        if let Some(anim) = compiled.anims.get(run_name) {
            apply_astemir_anim(anim, s.pos * 0.25, (s.speed * 3.0).clamp(0.45, 1.0), p);
        }
    } else if let Some(anim) = compiled.anims.get("animation.ec_ad.sculksaur.idle") {
        apply_astemir_anim(anim, age_sec, 1.0, p);
    }

    if st.attack > 0.0 {
        let atk_name = if st.attack > 7.0 {
            "animation.ec_ad.sculksaur.explosion"
        } else if st.attack > 4.0 {
            "animation.ec_ad.sculksaur.roar"
        } else {
            "animation.ec_ad.sculksaur.attack"
        };
        if let Some(anim) = compiled
            .anims
            .get(atk_name)
            .or_else(|| compiled.anims.get("animation.ec_ad.sculksaur.attack"))
        {
            apply_astemir_anim(
                anim,
                (5.0 - st.attack.min(5.0)) * 0.12,
                (st.attack / 5.0).min(1.0),
                p,
            );
        }
    }

    super::face_target(p, s.y_rot, s.x_rot, 0.85, &["head", "neck"]);
}

fn coralosaur_compiled(baby: bool) -> &'static CompiledAstemir {
    static ADULT: OnceLock<CompiledAstemir> = OnceLock::new();
    static BABY: OnceLock<CompiledAstemir> = OnceLock::new();
    if baby {
        BABY.get_or_init(|| {
            compile_astemir(include_str!(
                "../../../../../horizon-mods/archies_dinosaurs/assets/ec_ad/models/entity/coralosaur_baby.json"
            ))
        })
    } else {
        ADULT.get_or_init(|| {
            compile_astemir(include_str!(
                "../../../../../horizon-mods/archies_dinosaurs/assets/ec_ad/models/entity/coralosaur.json"
            ))
        })
    }
}

pub fn coralosaur_model(baby: bool) -> Arc<Part> {
    coralosaur_compiled(baby).part.clone()
}

pub fn anim_coralosaur(m: &Mob, s: &State, p: &mut Poses) {
    let compiled = coralosaur_compiled(m.is_baby());
    let st = anim_progress(m);
    let age_sec = s.age / 20.0;
    hide_state_bones(m, p);

    if m.death_time > 0
        && let Some(anim) = compiled.anims.get("death")
    {
        apply_astemir_anim(anim, m.death_time as f32 / 20.0, 1.0, p);
        return;
    }

    if m.extra.sitting {
        if let Some(anim) = compiled
            .anims
            .get("sleep")
            .or_else(|| compiled.anims.get("idle"))
        {
            apply_astemir_anim(anim, age_sec, 1.0, p);
        }
    } else if s.speed > 0.08 {
        if let Some(anim) = compiled
            .anims
            .get("swim")
            .or_else(|| compiled.anims.get("idle"))
        {
            apply_astemir_anim(anim, s.pos * 0.25, (s.speed * 3.0).clamp(0.45, 1.0), p);
        }
    } else if let Some(anim) = compiled.anims.get("idle") {
        apply_astemir_anim(anim, age_sec, 1.0, p);
    }

    if st.attack > 0.0
        && let Some(anim) = compiled
            .anims
            .get("bite")
            .or_else(|| compiled.anims.get("grab"))
    {
        apply_astemir_anim(
            anim,
            (5.0 - st.attack.min(5.0)) * 0.12,
            (st.attack / 5.0).min(1.0),
            p,
        );
    }

    super::face_target(p, s.y_rot, s.x_rot, 0.85, &["head", "neck"]);
}

fn chorusoatl_compiled(baby: bool) -> &'static CompiledAstemir {
    static ADULT: OnceLock<CompiledAstemir> = OnceLock::new();
    static BABY: OnceLock<CompiledAstemir> = OnceLock::new();
    if baby {
        BABY.get_or_init(|| {
            compile_astemir(include_str!(
                "../../../../../horizon-mods/archies_dinosaurs/assets/ec_ad/models/entity/chorusoatl_baby.json"
            ))
        })
    } else {
        ADULT.get_or_init(|| {
            compile_astemir(include_str!(
                "../../../../../horizon-mods/archies_dinosaurs/assets/ec_ad/models/entity/chorusoatl.json"
            ))
        })
    }
}

pub fn chorusoatl_model(baby: bool) -> Arc<Part> {
    chorusoatl_compiled(baby).part.clone()
}

pub fn anim_chorusoatl(m: &Mob, s: &State, p: &mut Poses) {
    let compiled = chorusoatl_compiled(m.is_baby());
    let st = anim_progress(m);
    let age_sec = s.age / 20.0;
    hide_state_bones(m, p);

    if m.death_time > 0
        && let Some(anim) = compiled.anims.get("death_ground")
    {
        apply_astemir_anim(anim, m.death_time as f32 / 20.0, 1.0, p);
        return;
    }

    if !m.on_ground && !m.extra.sitting {
        let fly_name = if s.speed > 0.15 && compiled.anims.contains_key("fly1") {
            "fly1"
        } else {
            "fly_idle"
        };
        if let Some(anim) = compiled
            .anims
            .get(fly_name)
            .or_else(|| compiled.anims.get("idle"))
        {
            apply_astemir_anim(anim, age_sec, 1.0, p);
        }
    } else if s.speed > 0.08 {
        if let Some(anim) = compiled
            .anims
            .get("walk")
            .or_else(|| compiled.anims.get("idle"))
        {
            apply_astemir_anim(anim, s.pos * 0.25, (s.speed * 3.0).clamp(0.45, 1.0), p);
        }
    } else if let Some(anim) = compiled.anims.get("idle") {
        apply_astemir_anim(anim, age_sec, 1.0, p);
    }

    if st.attack > 0.0 {
        let atk_name = if !m.on_ground && compiled.anims.contains_key("fly_attack") {
            "fly_attack"
        } else if st.attack > 6.0 && compiled.anims.contains_key("scream") {
            "scream"
        } else {
            "attack1"
        };
        if let Some(anim) = compiled
            .anims
            .get(atk_name)
            .or_else(|| compiled.anims.get("attack1"))
        {
            apply_astemir_anim(
                anim,
                (5.0 - st.attack.min(5.0)) * 0.12,
                (st.attack / 5.0).min(1.0),
                p,
            );
        }
    }

    super::face_target(p, s.y_rot, s.x_rot, 0.85, &["head", "neck"]);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_ec_ad_astemir_models_compile() {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../horizon-mods/archies_dinosaurs/assets/ec_ad/models/entity");
        for entry in std::fs::read_dir(&dir).unwrap() {
            let path = entry.unwrap().path();
            if path.extension().and_then(|s| s.to_str()) == Some("json") {
                let src = std::fs::read_to_string(&path).unwrap();
                let res: Result<AstemirFile, _> = serde_json::from_str(&src);
                if let Err(e) = res {
                    panic!("{}: {e}", path.display());
                }
                let _ = compile_astemir(&src);
            }
        }
    }
}
