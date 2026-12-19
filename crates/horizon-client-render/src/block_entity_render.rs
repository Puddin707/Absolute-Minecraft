//! Block-entity renderers (`BlockEntityRenderers`): chests (single, double,
//! trapped, ender, copper), shulker boxes, banners, skulls and heads, bells,
//! decorated pots, conduits, enchanting-table and lectern books and copper
//! golem statues, End portals and End gateways. Models are vanilla's baked `LayerDefinitions` layers
//! (`entity-models.json`); transforms, animation and textures follow each
//! vanilla renderer. Faces carry their tint and world normal: the entity
//! shader (and a shader pack) applies `minecraft_mix_light` from the normal, as
//! vanilla's does.
use crate::{
    Result,
    bidi::visual,
    block_entity_anim::{self, EnchantingBook},
    breaking::entity_geometry,
    chunk::block_entity::{BlockEntity, ModBlockEntity},
    fast_hash::FxHashMap,
    font::{Font, Glyph},
    gfx::mark_oit,
    hud::Rect,
    mesher::{CULL_BACK, Vertex, cull_back},
    models::load_visibility,
    signs::{self, SignData, SignText},
    text::{Style, Text},
    world::World,
};
use glam::{DVec3, Mat4, Quat, Vec3};
use horizon_assets::resource_source::{ResourceRoot, ResourceSource};
use horizon_core::geometry::{
    Direction,
    trig::{self, Mth},
};
use horizon_world::{
    block_render::FaceVisibility,
    registry::{BlockRegistry, BlockStateId},
};
use serde::Deserialize;
use serde_json::Value;
use std::{
    collections::{HashMap, HashSet},
    f32::consts::PI,
    sync::{
        Arc, Mutex, OnceLock, PoisonError, RwLock,
        atomic::{AtomicBool, Ordering},
    },
};

/// One baked `ModelPart`: initial pose, textured polygons (pixel units,
/// normalized UVs) and named children.
#[derive(Clone, Debug, Default)]
pub struct ModelPart {
    /// x, y, z, xRot, yRot, zRot, xScale, yScale, zScale.
    pub pose: [f32; 9],
    pub polygons: Vec<[[f32; 5]; 4]>,
    pub children: Vec<(String, ModelPart)>,
}
impl ModelPart {
    pub fn parse(v: &Value) -> Self {
        let mut pose = [0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 1.0, 1.0, 1.0];
        if let Some(a) = v["pose"].as_array() {
            for (p, x) in pose.iter_mut().zip(a) {
                *p = x.as_f64().unwrap_or(0.0) as f32;
            }
        }
        let polygons = v["polygons"]
            .as_array()
            .map(|polys| {
                polys
                    .iter()
                    .filter_map(|poly| {
                        let verts = poly.as_array()?;
                        if verts.len() != 4 {
                            return None;
                        }
                        let mut out = [[0f32; 5]; 4];
                        for (o, vert) in out.iter_mut().zip(verts) {
                            for (c, x) in o.iter_mut().zip(vert.as_array()?) {
                                *c = x.as_f64().unwrap_or(0.0) as f32;
                            }
                        }
                        Some(out)
                    })
                    .collect()
            })
            .unwrap_or_default();
        let children = v["children"]
            .as_object()
            .map(|m| m.iter().map(|(k, c)| (k.clone(), Self::parse(c))).collect())
            .unwrap_or_default();
        Self {
            pose,
            polygons,
            children,
        }
    }
    pub fn child(&self, name: &str) -> Option<&ModelPart> {
        self.children
            .iter()
            .find(|(n, _)| n == name)
            .map(|(_, c)| c)
    }

    /// Parses an `.astemirmodel` JSON (bones, parent hierarchy, pivots, ZYX rotations,
    /// per-face UV cubes with inflate) directly into a `ModelPart` tree.
    pub fn from_astemir_json(bytes: &[u8]) -> Result<Self> {
        let model = AstemirBlockModel::from_json(bytes)?;
        if model.root_name == "root" {
            Ok(model.root)
        } else {
            Ok(ModelPart {
                pose: [0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 1.0, 1.0, 1.0],
                polygons: Vec::new(),
                children: vec![(model.root_name, model.root)],
            })
        }
    }
}

/// Compiled `.astemirmodel` JSON tree ready for `draw_part` / `emit_astemir_model`.
#[derive(Clone, Debug)]
pub struct AstemirBlockModel {
    pub texture_width: f32,
    pub texture_height: f32,
    pub root_name: String,
    pub root: ModelPart,
}

#[derive(Deserialize)]
struct AstemirBlockFile {
    #[serde(default = "default_astemir_tex")]
    texture_width: f32,
    #[serde(default = "default_astemir_tex")]
    texture_height: f32,
    #[serde(default)]
    bones: Vec<AstemirBlockBone>,
}

fn default_astemir_tex() -> f32 {
    16.0
}

fn default_true() -> bool {
    true
}

const MAX_ASTEMIR_BONE_DEPTH: usize = 256;

#[derive(Deserialize)]
struct AstemirBlockBone {
    name: String,
    #[serde(default)]
    parent: Option<String>,
    #[serde(default)]
    pivot: [f32; 3],
    #[serde(default)]
    rotation: [f32; 3],
    #[serde(default)]
    cubes: Vec<AstemirBlockCube>,
    #[serde(default = "default_true")]
    visible: bool,
}

#[derive(Deserialize)]
struct AstemirBlockCube {
    origin: [f32; 3],
    size: [f32; 3],
    #[serde(default)]
    pivot: Option<[f32; 3]>,
    #[serde(default)]
    rotation: Option<[f32; 3]>,
    #[serde(default)]
    inflate: f32,
    #[serde(default)]
    faces: AstemirBlockFaces,
    #[serde(default = "default_true")]
    visible: bool,
}

#[derive(Default, Deserialize)]
struct AstemirBlockFaces {
    north: Option<AstemirBlockFace>,
    south: Option<AstemirBlockFace>,
    east: Option<AstemirBlockFace>,
    west: Option<AstemirBlockFace>,
    up: Option<AstemirBlockFace>,
    down: Option<AstemirBlockFace>,
}

#[derive(Deserialize)]
struct AstemirBlockFace {
    uv: [f32; 4],
    #[serde(default)]
    rotation: f32,
    #[serde(default)]
    #[allow(dead_code)]
    texture: Option<String>,
}

const ASTEMIR_FACES: [[usize; 4]; 6] = [
    [5, 4, 0, 1], // up (-Y)
    [2, 3, 7, 6], // down (+Y)
    [0, 4, 7, 3], // west (-X)
    [1, 0, 3, 2], // north (-Z)
    [5, 1, 2, 6], // east (+X)
    [4, 5, 6, 7], // south (+Z)
];

const ASTEMIR_CORNER: [[bool; 3]; 8] = [
    [false, false, false],
    [true, false, false],
    [true, true, false],
    [false, true, false],
    [false, false, true],
    [true, false, true],
    [true, true, true],
    [false, true, true],
];

fn add_astemir_cube(
    out: &mut Vec<[[f32; 5]; 4]>,
    tex: [f32; 2],
    pivot: [f32; 3],
    cube: &AstemirBlockCube,
) {
    if !cube.visible {
        return;
    }
    let inf = cube.inflate;
    let [ox, oy, oz] = cube.origin;
    let [sx, sy, sz] = cube.size;
    let [px, py, pz] = pivot;
    let lo = [ox - px - inf, py - (oy + sy) - inf, oz - pz - inf];
    let hi = [ox + sx - px + inf, py - oy + inf, oz + sz - pz + inf];
    let corner = |i: usize| -> [f32; 3] {
        std::array::from_fn(|a| if ASTEMIR_CORNER[i][a] { hi[a] } else { lo[a] })
    };
    let face_uvs = [
        cube.faces.up.as_ref().map(|f| (f.uv, f.rotation)),
        cube.faces.down.as_ref().map(|f| (f.uv, f.rotation)),
        cube.faces.west.as_ref().map(|f| (f.uv, f.rotation)),
        cube.faces.north.as_ref().map(|f| (f.uv, f.rotation)),
        cube.faces.east.as_ref().map(|f| (f.uv, f.rotation)),
        cube.faces.south.as_ref().map(|f| (f.uv, f.rotation)),
    ];
    for (corners, maybe_uv) in ASTEMIR_FACES.iter().zip(face_uvs) {
        let Some(([u1, v1, u2, v2], rot_deg)) = maybe_uv else {
            continue;
        };
        let mut uvs = [(u2, v1), (u1, v1), (u1, v2), (u2, v2)];
        let steps = ((rot_deg / 90.0).round() as i32).rem_euclid(4) as usize;
        uvs.rotate_right(steps);
        let poly: [[f32; 5]; 4] = std::array::from_fn(|k| {
            let [x, y, z] = corner(corners[k]);
            [x, y, z, uvs[k].0 / tex[0], uvs[k].1 / tex[1]]
        });
        out.push(poly);
    }
}

#[allow(clippy::too_many_arguments)]
fn build_astemir_part_tree(
    bone_idx: usize,
    bones: &[AstemirBlockBone],
    children_map: &HashMap<usize, Vec<usize>>,
    parent_pivot: [f32; 3],
    tex: [f32; 2],
    is_root: bool,
    active: &mut HashSet<usize>,
    depth: usize,
) -> Result<ModelPart> {
    if depth >= MAX_ASTEMIR_BONE_DEPTH {
        return Err(format!(
            "astemir bone hierarchy exceeds max depth {MAX_ASTEMIR_BONE_DEPTH} at '{}'",
            bones[bone_idx].name
        )
        .into());
    }
    if !active.insert(bone_idx) {
        return Err(format!(
            "cyclic astemir bone parent chain involving '{}'",
            bones[bone_idx].name
        )
        .into());
    }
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
    if bone.visible {
        for (ci, cube) in bone.cubes.iter().enumerate() {
            if !cube.visible {
                continue;
            }
            if let Some(c_rot) = cube.rotation {
                let cp = cube.pivot.unwrap_or(bone.pivot);
                let mut c_polys = Vec::new();
                add_astemir_cube(&mut c_polys, tex, cp, cube);
                children.push((
                    format!("{}_c{ci}", bone.name),
                    ModelPart {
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
                    },
                ));
            } else {
                add_astemir_cube(&mut polygons, tex, bone.pivot, cube);
            }
        }
        if let Some(kids) = children_map.get(&bone_idx) {
            for &ki in kids {
                if !bones[ki].visible {
                    continue;
                }
                let child_name = bones[ki].name.clone();
                let child = build_astemir_part_tree(
                    ki,
                    bones,
                    children_map,
                    bone.pivot,
                    tex,
                    false,
                    active,
                    depth + 1,
                )?;
                children.push((child_name, child));
            }
        }
    }
    active.remove(&bone_idx);
    Ok(ModelPart {
        pose: [
            pos[0], pos[1], pos[2], rot[0], rot[1], rot[2], 1.0, 1.0, 1.0,
        ],
        polygons,
        children,
    })
}

impl AstemirBlockModel {
    pub fn from_json(bytes: &[u8]) -> Result<Self> {
        let file: AstemirBlockFile = serde_json::from_slice(bytes)?;
        let tex_w = if file.texture_width == 0.0 {
            16.0
        } else {
            file.texture_width
        };
        let tex_h = if file.texture_height == 0.0 {
            16.0
        } else {
            file.texture_height
        };
        let tex = [tex_w, tex_h];
        let mut by_name: HashMap<&str, usize> = HashMap::with_capacity(file.bones.len());
        for (i, bone) in file.bones.iter().enumerate() {
            if by_name.insert(bone.name.as_str(), i).is_some() {
                return Err(format!("duplicate astemir bone name '{}'", bone.name).into());
            }
        }
        let mut parent_idx: Vec<Option<usize>> = Vec::with_capacity(file.bones.len());
        let mut children_map: HashMap<usize, Vec<usize>> = HashMap::new();
        let mut roots = Vec::new();
        for (i, bone) in file.bones.iter().enumerate() {
            match bone.parent.as_deref() {
                Some(parent) => {
                    if let Some(&pi) = by_name.get(parent) {
                        parent_idx.push(Some(pi));
                        children_map.entry(pi).or_default().push(i);
                    } else {
                        parent_idx.push(None);
                        roots.push(i);
                    }
                }
                None => {
                    parent_idx.push(None);
                    roots.push(i);
                }
            }
        }
        let mut visit_state = vec![0u8; file.bones.len()];
        for start in 0..file.bones.len() {
            if visit_state[start] != 0 {
                continue;
            }
            let mut chain = Vec::new();
            let mut cur = Some(start);
            while let Some(idx) = cur {
                match visit_state[idx] {
                    1 => {
                        return Err(format!(
                            "cyclic astemir bone parent chain involving '{}'",
                            file.bones[idx].name
                        )
                        .into());
                    }
                    2 => break,
                    _ => {
                        visit_state[idx] = 1;
                        chain.push(idx);
                        if chain.len() > MAX_ASTEMIR_BONE_DEPTH {
                            return Err(format!(
                                "astemir bone hierarchy exceeds max depth {MAX_ASTEMIR_BONE_DEPTH}"
                            )
                            .into());
                        }
                        cur = parent_idx[idx];
                    }
                }
            }
            for idx in chain {
                visit_state[idx] = 2;
            }
        }
        let mut active = HashSet::new();
        let (root_name, root) = if roots.len() == 1 {
            let ri = roots[0];
            (
                file.bones[ri].name.clone(),
                build_astemir_part_tree(
                    ri,
                    &file.bones,
                    &children_map,
                    [0.0; 3],
                    tex,
                    true,
                    &mut active,
                    0,
                )?,
            )
        } else {
            let mut children = Vec::new();
            for ri in roots {
                if !file.bones[ri].visible {
                    continue;
                }
                let name = file.bones[ri].name.clone();
                let part = build_astemir_part_tree(
                    ri,
                    &file.bones,
                    &children_map,
                    [0.0; 3],
                    tex,
                    true,
                    &mut active,
                    0,
                )?;
                children.push((name, part));
            }
            (
                "root".to_owned(),
                ModelPart {
                    pose: [0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 1.0, 1.0, 1.0],
                    polygons: Vec::new(),
                    children,
                },
            )
        };
        Ok(Self {
            texture_width: tex_w,
            texture_height: tex_h,
            root_name,
            root,
        })
    }
}

/// `Lighting` level light directions (overworld/end and nether).
pub fn diffuse_lights(nether: bool) -> (Vec3, Vec3) {
    let l0 = Vec3::new(0.2, 1.0, -0.7).normalize();
    let l1 = if nether {
        Vec3::new(-0.2, -1.0, 0.7)
    } else {
        Vec3::new(-0.2, 1.0, 0.7)
    }
    .normalize();
    (l0, l1)
}
/// `minecraft_mix_light`: 0.6 power, 0.4 ambient.
pub fn diffuse(normal: Vec3, lights: (Vec3, Vec3)) -> f32 {
    ((lights.0.dot(normal).max(0.0) + lights.1.dot(normal).max(0.0)) * 0.6 + 0.4).min(1.0)
}
/// Packed vertex light from the level's packed `sky << 4 | block` byte.
pub fn vertex_light(packed: u8) -> u32 {
    (u32::from(packed >> 4) * 16) | ((u32::from(packed & 15) * 16) << 8)
}
/// `ChestRenderer.xmasTextures`: `SpecialDates.isExtendedChristmas` (24 to 26
/// December in the local time zone), read once when the renderer is created.
fn extended_christmas() -> bool {
    use chrono::Datelike;
    static XMAS: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *XMAS.get_or_init(|| {
        let now = chrono::Local::now();
        now.month() == 12 && (24..=26).contains(&now.day())
    })
}
fn pack_color(rgb: u32, alpha: u32, brightness: f32) -> u32 {
    let c = |shift: u32| (((rgb >> shift) & 255) as f32 * brightness) as u32;
    alpha << 24 | c(0) << 16 | c(8) << 8 | c(16)
}
/// A world normal as `Vertex::normal` holds it: RGBA8_SNORM, `w` positive so
/// the entity shader and a shader pack both shade by it. Block-entity models
/// carry no normals of their own (vanilla computes each face's from its
/// polygon, then `minecraft_mix_light` uses it in the shader).
fn pack_normal(normal: Vec3) -> [i8; 4] {
    let c = |v: f32| (v.clamp(-1.0, 1.0) * 127.0).round() as i8;
    [c(normal.x), c(normal.y), c(normal.z), 127]
}

/// Everything a draw call needs besides the geometry.
#[derive(Clone, Copy)]
pub struct Paint {
    pub sprite: Rect,
    /// 0xRRGGBB multiplied with the texture (`-1` = white in vanilla).
    pub tint: u32,
    pub light: u32,
    pub lights: (Vec3, Vec3),
    /// The texture's OptiFine emissive overlay (`_e`): drawn again over it at full
    /// brightness, with the same shading.
    pub glow: Option<Rect>,
}
/// Full sky and block light, in [`vertex_light`]'s form.
const FULL_BRIGHT: u32 = 240 | (240 << 8);
/// `ModelPart.render`: translate by pose/16, rotate ZYX, scale; children inherit.
/// `adjust` may change a part's pose by name (`setupAnim`); `skip` hides parts.
pub fn draw_part(
    part: &ModelPart,
    name: &str,
    parent: Mat4,
    adjust: &dyn Fn(&str, &mut [f32; 9]),
    paint: Paint,
    out: &mut Vec<Vertex>,
) {
    draw_part_with_glow_layer(part, name, parent, adjust, paint, 0, out);
}

fn draw_part_with_glow_layer(
    part: &ModelPart,
    name: &str,
    parent: Mat4,
    adjust: &dyn Fn(&str, &mut [f32; 9]),
    paint: Paint,
    glow_layer: u32,
    out: &mut Vec<Vertex>,
) {
    let mut p = part.pose;
    adjust(name, &mut p);
    let m = parent
        * Mat4::from_translation(Vec3::new(p[0], p[1], p[2]) / 16.0)
        * Mat4::from_quat(Quat::from_euler(glam::EulerRot::ZYX, p[5], p[4], p[3]))
        * Mat4::from_scale(Vec3::new(p[6], p[7], p[8]));
    let Paint {
        sprite: r,
        tint,
        light,
        lights,
        glow,
        ..
    } = paint;
    for poly in &part.polygons {
        let pos = poly.map(|v| m.transform_point3(Vec3::new(v[0], v[1], v[2]) / 16.0));
        let normal = (pos[1] - pos[0]).cross(pos[2] - pos[0]).normalize_or_zero();
        let normal = if normal == Vec3::ZERO {
            // Degenerate polygon: use the other diagonal.
            (pos[2] - pos[1])
                .cross(pos[3] - pos[1])
                .normalize_or(Vec3::Y)
        } else {
            normal
        };
        // The colour is the tint alone when the caller shades by the level's
        // lights: the entity shader applies `minecraft_mix_light` from the
        // normal, as vanilla does, so a shader pack receives the unshaded
        // colour Iris gives it (a baked shade would be applied a second time
        // by the pack's lighting). Other lights (an item preview's
        // `Lighting.Entry`) are not the shader's to know, so those stay baked
        // into the colour, as before.
        let baked = !(lights == diffuse_lights(false) || lights == diffuse_lights(true));
        let brightness = if baked { diffuse(normal, lights) } else { 1.0 };
        let color = pack_color(tint, 255, brightness);
        let base_normal = if baked { [0; 4] } else { pack_normal(normal) };
        for (pass_idx, (r, light)) in std::iter::once((r, light))
            .chain(glow.map(|g| (g, FULL_BRIGHT)))
            .enumerate()
        {
            let is_glow = pass_idx > 0;
            let v_normal = if is_glow && glow_layer != 0 {
                [0; 4]
            } else {
                base_normal
            };
            let v_layer = if is_glow { glow_layer } else { 0 };
            for (v, position) in poly.iter().zip(pos) {
                out.push(Vertex {
                    normal: v_normal,
                    pos: position.to_array(),
                    uv: [r.u0 + (r.u1 - r.u0) * v[3], r.v0 + (r.v1 - r.v0) * v[4]],
                    layer: v_layer,
                    color,
                    light,

                    glint_uv: [0.0, 0.0],
                });
            }
        }
    }
    for (child_name, child) in &part.children {
        draw_part_with_glow_layer(child, child_name, m, adjust, paint, glow_layer, out);
    }
}

/// `Direction.toYRot` for horizontal facings (south 0, west 90, north 180, east 270).
fn y_rot(facing: &str) -> f32 {
    match facing {
        "west" => 90.0,
        "north" => 180.0,
        "east" => 270.0,
        _ => 0.0,
    }
}
fn opposite(facing: &str) -> &'static str {
    match facing {
        "north" => "south",
        "south" => "north",
        "west" => "east",
        "east" => "west",
        "up" => "down",
        _ => "up",
    }
}
fn clockwise(facing: &str) -> &'static str {
    match facing {
        "north" => "east",
        "east" => "south",
        "south" => "west",
        _ => "north",
    }
}
fn step(facing: &str) -> [i32; 3] {
    match facing {
        "north" => [0, 0, -1],
        "south" => [0, 0, 1],
        "west" => [-1, 0, 0],
        "east" => [1, 0, 0],
        "up" => [0, 1, 0],
        _ => [0, -1, 0],
    }
}
/// `Direction.getRotation`.
fn direction_rotation(facing: &str) -> Quat {
    let xyz = |x: f32, y: f32, z: f32| Quat::from_euler(glam::EulerRot::XYZ, x, y, z);
    match facing {
        "down" => Quat::from_rotation_x(PI),
        "north" => xyz(PI / 2.0, 0.0, PI),
        "south" => Quat::from_rotation_x(PI / 2.0),
        "west" => xyz(PI / 2.0, 0.0, PI / 2.0),
        "east" => xyz(PI / 2.0, 0.0, -PI / 2.0),
        _ => Quat::IDENTITY,
    }
}
fn around(rotation: Mat4, pivot: Vec3) -> Mat4 {
    Mat4::from_translation(pivot) * rotation * Mat4::from_translation(-pivot)
}

/// `DyeColor` names and texture diffuse colours, by id.
pub const DYES: [(&str, u32); 16] = [
    ("white", 0xF9FFFE),
    ("orange", 0xF9801D),
    ("magenta", 0xC74EBD),
    ("light_blue", 0x3AB3DA),
    ("yellow", 0xFED83D),
    ("lime", 0x80C71F),
    ("pink", 0xF38BAA),
    ("gray", 0x474F52),
    ("light_gray", 0x9D9D97),
    ("cyan", 0x169C9C),
    ("purple", 0x8932B8),
    ("blue", 0x3C44AA),
    ("brown", 0x835432),
    ("green", 0x5E7C16),
    ("red", 0xB02E26),
    ("black", 0x1D1D21),
];
fn dye_prefix(name: &str) -> Option<(usize, &str)> {
    // Longest names first; this is the same stable order as sorting DYES by
    // descending prefix length, without a Vec allocation or comparison sort.
    const ORDER: [usize; 16] = [3, 8, 2, 1, 4, 10, 0, 12, 13, 15, 5, 6, 7, 9, 11, 14];
    ORDER.into_iter().find_map(|i| {
        name.strip_prefix(DYES[i].0)
            .and_then(|rest| rest.strip_prefix('_'))
            .map(|rest| (i, rest))
    })
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum ChestPart {
    Single,
    Left,
    Right,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum SkullType {
    Skeleton,
    WitherSkeleton,
    Zombie,
    Creeper,
    Dragon,
    Piglin,
    Player,
}
#[derive(Clone, Debug)]
enum Kind {
    None,
    Chest {
        /// The block (`neighbourState.is(state.getBlock())`).
        block: String,
        texture: &'static str,
        part: ChestPart,
        y_rot: f32,
        double_with: Option<[i32; 3]>,
    },
    Shulker {
        texture: String,
        facing: &'static str,
    },
    Banner {
        color: u32,
        wall: bool,
        angle: f32,
    },
    Skull {
        kind: SkullType,
        wall: Option<&'static str>,
        segment: u8,
    },
    Bell,
    DecoratedPot {
        y_rot: f32,
    },
    Conduit,
    EnchantingTable,
    Lectern {
        y_rot: f32,
    },
    CopperGolem {
        texture: &'static str,
        pose: &'static str,
        facing: &'static str,
    },
    /// `TheEndPortalRenderer`: the top and bottom faces of a 6/16-tall slab.
    EndPortal,
    /// `TheEndGatewayRenderer`: the visible faces of the cube and the beam.
    EndGateway {
        state: u32,
    },
    /// Sign text (`StandingSignRenderer` / `HangingSignRenderer`); the boards are block models.
    Sign {
        hanging: bool,
        wall: bool,
        angle: f32,
    },
    /// Extensible mod block-entity renderer registered via [`ModBerMatcher`].
    Mod {
        block: Arc<str>,
        properties: Arc<[(String, String)]>,
        renderer_index: usize,
    },
}
fn intern(facing: &str) -> &'static str {
    match facing {
        "north" => "north",
        "south" => "south",
        "west" => "west",
        "east" => "east",
        "up" => "up",
        _ => "down",
    }
}
/// A sign's way of standing: a wall sign faces away from its wall, another
/// turns by its rotation segment.
fn sign(hanging: bool, wall: bool, prop: &dyn Fn(&str) -> Option<String>) -> Kind {
    let angle = if wall {
        y_rot(intern(&prop("facing").unwrap_or_default()))
    } else {
        prop("rotation")
            .and_then(|r| r.parse::<f32>().ok())
            .unwrap_or(0.0)
            * 22.5
    };
    Kind::Sign {
        hanging,
        wall,
        angle,
    }
}
fn classify(name: &str, prop: &dyn Fn(&str) -> Option<String>) -> Kind {
    let name = name.strip_prefix("minecraft:").unwrap_or(name);
    let facing = || intern(&prop("facing").unwrap_or_default());
    let chest = |texture: &'static str, left: &'static str, right: &'static str| {
        let facing = facing();
        let part = match prop("type").as_deref() {
            Some("left") => ChestPart::Left,
            Some("right") => ChestPart::Right,
            _ => ChestPart::Single,
        };
        // ChestBlock.getConnectedDirection: left connects clockwise, right counter-clockwise.
        let other = match part {
            ChestPart::Single => None,
            ChestPart::Left => Some(step(clockwise(facing))),
            ChestPart::Right => Some(step(opposite(clockwise(facing)))),
        };
        Kind::Chest {
            block: name.to_owned(),
            texture: match part {
                ChestPart::Single => texture,
                ChestPart::Left => left,
                ChestPart::Right => right,
            },
            part,
            y_rot: y_rot(facing),
            double_with: other,
        }
    };
    if let Some(hanging) = signs::sign_kind(name) {
        return sign(hanging, name.contains("_wall_"), prop);
    }
    let unwaxed = name.strip_prefix("waxed_").unwrap_or(name);
    match unwaxed {
        "chest" => {
            return chest(
                "entity/chest/normal",
                "entity/chest/normal_left",
                "entity/chest/normal_right",
            );
        }
        "trapped_chest" => {
            return chest(
                "entity/chest/trapped",
                "entity/chest/trapped_left",
                "entity/chest/trapped_right",
            );
        }
        "ender_chest" => {
            return chest(
                "entity/chest/ender",
                "entity/chest/ender",
                "entity/chest/ender",
            );
        }
        "copper_chest" => {
            return chest(
                "entity/chest/copper",
                "entity/chest/copper_left",
                "entity/chest/copper_right",
            );
        }
        "exposed_copper_chest" => {
            return chest(
                "entity/chest/copper_exposed",
                "entity/chest/copper_exposed_left",
                "entity/chest/copper_exposed_right",
            );
        }
        "weathered_copper_chest" => {
            return chest(
                "entity/chest/copper_weathered",
                "entity/chest/copper_weathered_left",
                "entity/chest/copper_weathered_right",
            );
        }
        "oxidized_copper_chest" => {
            return chest(
                "entity/chest/copper_oxidized",
                "entity/chest/copper_oxidized_left",
                "entity/chest/copper_oxidized_right",
            );
        }
        "shulker_box" => {
            return Kind::Shulker {
                texture: "entity/shulker/shulker".into(),
                facing: facing(),
            };
        }
        "bell" => return Kind::Bell,
        "decorated_pot" => {
            return Kind::DecoratedPot {
                y_rot: y_rot(facing()),
            };
        }
        "conduit" => return Kind::Conduit,
        "end_portal" => return Kind::EndPortal,
        "end_gateway" => return Kind::EndGateway { state: 0 },
        "enchanting_table" => return Kind::EnchantingTable,
        "lectern" => {
            return if prop("has_book").as_deref() == Some("true") {
                Kind::Lectern {
                    y_rot: y_rot(clockwise(facing())),
                }
            } else {
                Kind::None
            };
        }
        _ => {}
    }
    for (prefix, texture) in [
        ("copper_golem_statue", "entity/copper_golem/copper_golem"),
        (
            "exposed_copper_golem_statue",
            "entity/copper_golem/copper_golem_exposed",
        ),
        (
            "weathered_copper_golem_statue",
            "entity/copper_golem/copper_golem_weathered",
        ),
        (
            "oxidized_copper_golem_statue",
            "entity/copper_golem/copper_golem_oxidized",
        ),
    ] {
        if unwaxed == prefix {
            let pose = match prop("copper_golem_pose").as_deref() {
                Some("running") => "running",
                Some("sitting") => "sitting",
                Some("star") => "star",
                _ => "standing",
            };
            return Kind::CopperGolem {
                texture,
                pose,
                facing: facing(),
            };
        }
    }
    let skull = |base: &str| -> Option<SkullType> {
        Some(match base {
            "skeleton_skull" => SkullType::Skeleton,
            "wither_skeleton_skull" => SkullType::WitherSkeleton,
            "zombie_head" => SkullType::Zombie,
            "creeper_head" => SkullType::Creeper,
            "dragon_head" => SkullType::Dragon,
            "piglin_head" => SkullType::Piglin,
            "player_head" => SkullType::Player,
            _ => return None,
        })
    };
    if let Some(kind) = skull(name) {
        let segment = prop("rotation").and_then(|r| r.parse().ok()).unwrap_or(0);
        return Kind::Skull {
            kind,
            wall: None,
            segment,
        };
    }
    if name.contains("_wall_")
        && let Some(kind) = skull(&name.replace("_wall_", "_"))
    {
        return Kind::Skull {
            kind,
            wall: Some(facing()),
            segment: 0,
        };
    }
    if let Some((dye, rest)) = dye_prefix(name) {
        match rest {
            "shulker_box" => {
                return Kind::Shulker {
                    texture: format!("entity/shulker/shulker_{}", DYES[dye].0),
                    facing: facing(),
                };
            }
            "banner" => {
                let segment: f32 = prop("rotation").and_then(|r| r.parse().ok()).unwrap_or(0.0);
                return Kind::Banner {
                    color: crate::pack_palette::diffuse(dye),
                    wall: false,
                    angle: segment * 22.5,
                };
            }
            "wall_banner" => {
                return Kind::Banner {
                    color: crate::pack_palette::diffuse(dye),
                    wall: true,
                    angle: y_rot(facing()),
                };
            }
            _ => {}
        }
    }
    Kind::None
}

/// `BookModel.setupAnim` for `BookModel.State(openness, pageFlip1, pageFlip2)`.
fn book_pose(openness: f32, flip1: f32, flip2: f32) -> impl Fn(&str, &mut [f32; 9]) {
    move |name, p| match name {
        "left_lid" => p[4] = PI + openness,
        "right_lid" => p[4] = -openness,
        "left_pages" => {
            p[4] = openness;
            p[0] = openness.msin();
        }
        "right_pages" => {
            p[4] = -openness;
            p[0] = openness.msin();
        }
        "flip_page1" => {
            p[4] = openness - openness * 2.0 * flip1;
            p[0] = openness.msin();
        }
        "flip_page2" => {
            p[4] = openness - openness * 2.0 * flip2;
            p[0] = openness.msin();
        }
        _ => {}
    }
}
fn frac(x: f32) -> f32 {
    x - x.floor()
}

/// `StringSplitter.findLineBreak`: first line, with styled advances.
fn first_line(line: &Text, max_width: f32, advance: &dyn Fn(char, &Style) -> f32) -> Text {
    let mut width = 0.0;
    let mut visible = false;
    let mut last_space = None;
    for (i, (c, style)) in line.chars().enumerate() {
        if c == '\n' {
            return line.slice(0, i);
        }
        if c == ' ' {
            last_space = Some(i);
        }
        let step = advance(c, style);
        width += step;
        if visible && width > max_width.max(1.0) {
            return line.slice(0, last_space.unwrap_or(i));
        }
        visible |= step != 0.0;
    }
    line.clone()
}

/// `AbstractSignRenderer.isOutlineVisible`: a first-person camera looking through a
/// spyglass outlines the text, else the camera is within 16 blocks of its centre.
fn sign_text_near(scene: &Scene, pos: [i32; 3]) -> bool {
    let centre = DVec3::new(f64::from(pos[0]), f64::from(pos[1]), f64::from(pos[2])) + 0.5;
    scene.spyglass_outline || centre.distance_squared(scene.camera) < 256.0
}

/// `AbstractSignRenderer.submitSignText`: four centred lines, glowing text
/// full-bright with an 8x outline in the dark colour. The font colours each
/// glyph by its style (`Font.StringRenderOutput`): a line's own colour wins,
/// else the sign's. Keep style boundaries for glyphs and decoration effects.
fn sign_text_calls(
    scene: &Scene,
    data: &SignData,
    text: &SignText,
    m: Mat4,
    packed: u8,
    near: bool,
) -> Vec<TextCall> {
    let line_height = data.line_height();
    let midpoint = (4.0 * line_height / 2.0).floor();
    let dark = 0xFF00_0000 | text.dark_color();
    let (color, outline, light, tier) = if text.glowing {
        let c = text.text_color();
        (
            0xFF00_0000 | c,
            if c == 0 || near { dark } else { 0 },
            240 | 240 << 8,
            crate::mesher::LOW,
        )
    } else {
        (dark, 0, vertex_light(packed), 0)
    };
    let advance = |c: char, style: &Style| {
        let g = scene
            .font
            .map_or_else(|| (scene.glyph)(c), |f| f.glyph_styled(c, style));
        g.advance + if style.is_bold() { g.offset } else { 0.0 }
    };
    let mut calls: Vec<TextCall> = Vec::with_capacity(text.lines.len());
    for i in 0..text.lines.len() {
        // The line that fits, in the order it is drawn (getVisualOrder).
        let line = text.line_text(i);
        let shown = if let Some(font) = scene.font {
            font.split_formatted(&line, data.max_line_width())
                .into_iter()
                .next()
                .unwrap_or_default()
                .resolved()
                .into_owned()
        } else {
            first_line(&line.resolved(), data.max_line_width(), &advance)
        };
        let shown = visual(&shown);
        let width = shown
            .chars()
            .map(|(c, s)| advance(c, s))
            .sum::<f32>()
            .ceil();
        let x = -((width as i32) / 2) as f32;
        let y = i as f32 * line_height - midpoint;
        let first = calls.len();
        let mut pen = 0.0;
        for span in shown.spans.iter().filter(|s| !s.text.is_empty()) {
            let run = span
                .style
                .color
                .map_or(color, |rgb| 0xFF00_0000 | (rgb & 0xFF_FFFF));
            calls.push(TextCall {
                matrix: m,
                x: x + pen,
                y,
                text: span.text.clone(),
                style: span.style.clone(),
                color: run,
                outline,
                light,
                tier,
            });
            pen += span
                .text
                .chars()
                .map(|c| advance(c, &span.style))
                .sum::<f32>();
        }
        if calls.len() == first {
            // A line with no text is still a call, of no glyphs.
            calls.push(TextCall {
                matrix: m,
                x,
                y,
                text: String::new(),
                style: Style::default(),
                color,
                outline,
                light,
                tier,
            });
        }
    }
    calls
}

fn sign_text_animated(data: &SignData) -> bool {
    [&data.front, &data.back].into_iter().any(|side| {
        (0..side.lines.len()).any(|i| {
            side.line_text(i)
                .resolved()
                .chars()
                .any(|(c, s)| c != ' ' && s.obfuscated == Some(true))
        })
    })
}

/// How far the text of an outlined call sits in front of its outline, in
/// text units (`Font.DisplayMode.POLYGON_OFFSET`, see `draw_text`).
pub const TEXT_OVER_OUTLINE: f32 = 0.05;

/// Draws a text call with the font atlas: 8x8 glyph cells, the outline as
/// eight one-pixel offsets under the text.
///
/// `TextFeatureRenderer.renderText` draws the outline glyphs NORMAL and the
/// text over them POLYGON_OFFSET, so the coplanar text always wins the depth
/// test. Here both share one mesh, so the text is lifted a hair towards the
/// reader instead (a twentieth of a font pixel, invisible) rather than
/// z-fighting with the outline under it.
fn draw_text(scene: &Scene, call: &TextCall, out: &mut Vec<Vertex>) {
    let glyph = |c| {
        let Some(font) = scene.font else {
            return (scene.glyph)(c);
        };
        let g = font.glyph_styled(c, &call.style);
        if call.style.obfuscated == Some(true) && c != ' ' {
            font.random_glyph(&call.style, g.advance)
        } else {
            g
        }
    };
    push_text(&glyph, scene.font.map(Font::white), &call.run(), out);
}

/// `BakedSheetGlyph.renderChar` / `Font.PreparedTextBuilder.accept`: the
/// text of `call` as glyph quads in its matrix's plane, 1 unit a font pixel,
/// y down as the font's, with its outline when it has one. A native mod's
/// block entity draws its text this way (`native_draw_text`).
pub fn push_text(
    glyph: &dyn Fn(char) -> Glyph,
    white: Option<Rect>,
    call: &TextRun<'_>,
    out: &mut Vec<Vertex>,
) {
    let bold = call.style.is_bold();
    let mut quad = |corners: [(f32, f32); 4], cell: Rect, z: f32, argb: u32| {
        let uvs = [
            [cell.u0, cell.v1],
            [cell.u1, cell.v1],
            [cell.u1, cell.v0],
            [cell.u0, cell.v0],
        ];
        let color = 0xFF00_0000 | (argb & 255) << 16 | (argb >> 8 & 255) << 8 | (argb >> 16 & 255);
        for ((x, y), uv) in corners.into_iter().zip(uvs) {
            out.push(Vertex {
                normal: [0; 4],
                pos: call.matrix.transform_point3(Vec3::new(x, y, z)).to_array(),
                uv,
                layer: u32::from(call.tier) << 16,
                color,
                light: call.light,
                glint_uv: [0.0; 2],
            });
        }
    };
    let mut emit = |dx: f32, dy: f32, z: f32, argb: u32, outline: bool| {
        let mut pen = call.x;
        for (i, ch) in call.text.chars().enumerate() {
            let g = glyph(ch);
            let x = pen + dx * g.offset;
            let y = call.y + dy * g.offset;
            let advance = g.advance + if bold { g.offset } else { 0.0 };
            if let Some(cell) = g.rect {
                let thick = if bold { 0.1 } else { 0.0 };
                let shear = |v| {
                    if call.style.is_italic() {
                        1.0 - 0.25 * v
                    } else {
                        0.0
                    }
                };
                for copy in 0..=usize::from(bold) {
                    let x0 = x + copy as f32 * g.offset + g.left - thick;
                    let x1 = x + copy as f32 * g.offset + g.right + thick;
                    let top = y + g.top - thick;
                    let bottom = y + g.bottom + thick;
                    quad(
                        [
                            (x0 + shear(g.bottom), bottom),
                            (x1 + shear(g.bottom), bottom),
                            (x1 + shear(g.top), top),
                            (x0 + shear(g.top), top),
                        ],
                        cell,
                        z + copy as f32 * 0.001,
                        argb,
                    );
                }
            }
            // `Font.prepare8xTextOutline` discards effects: only the front
            // text gets underline/strikethrough, including over spaces.
            if !outline && let Some(white) = white {
                let x0 = if i == 0 { x - 1.0 } else { x };
                for (enabled, top) in [
                    (call.style.strikethrough, 3.5),
                    (call.style.underlined, 8.0),
                ] {
                    if enabled == Some(true) {
                        quad(
                            [
                                (x0, y + top + 1.0),
                                (x + advance, y + top + 1.0),
                                (x + advance, y + top),
                                (x0, y + top),
                            ],
                            white,
                            z + 0.01,
                            argb,
                        );
                    }
                }
            }
            pen += advance;
        }
    };
    if call.outline != 0 {
        for dx in -1..=1 {
            for dy in -1..=1 {
                if dx != 0 || dy != 0 {
                    emit(dx as f32, dy as f32, 0.0, call.outline, true);
                }
            }
        }
    }
    emit(
        0.0,
        0.0,
        if call.outline != 0 {
            TEXT_OVER_OUTLINE
        } else {
            0.0
        },
        call.color,
        false,
    );
}

/// Block-entity fields the level ticks, at one position (vanilla's own field
/// values; extraction to render state happens here as in each renderer).
#[derive(Clone, Debug, Default)]
pub struct BlockAnim {
    /// `ShulkerBoxBlockEntity` progress and progressOld.
    pub shulker: (f32, f32),
    /// `BellBlockEntity.ticks` and the click direction while `shaking`.
    pub bell_ticks: i32,
    pub bell_shake: Option<&'static str>,
    /// `ConduitBlockEntity` tickCount, isActive, isHunting and activeRotation.
    pub conduit: (i32, bool, bool, f32),
    /// `SkullBlockEntity` isAnimating and animationTickCount.
    pub skull: (bool, i32),
    /// `DecoratedPotBlockEntity` decorations as item ids: back, left, right, front.
    pub sherds: [Option<String>; 4],
    /// `DecoratedPotRenderState` wobble style (positive) and progress.
    pub wobble: Option<(bool, f32)>,
    /// `EnchantingTableBlockEntity` book fields.
    pub book: EnchantingBook,
    /// `TheEndGatewayBlockEntity` age and teleportCooldown.
    pub gateway: (i64, i32),
}

/// One `submitText` call (`AbstractSignRenderer.submitSignText`).
#[derive(Clone, Debug, PartialEq)]
pub struct TextCall {
    pub matrix: Mat4,
    pub x: f32,
    pub y: f32,
    pub text: String,
    pub style: Style,
    /// ARGB.
    pub color: u32,
    /// ARGB outline colour, 0 for none.
    pub outline: u32,
    /// Horizon packed light (sky*16 | block*16 << 8).
    pub light: u32,
    /// HDR emission tier of its glyphs (`mesher::hdr_tier`), 0 for none: glowing sign text
    /// shines in HDR output and in shader packs (`horizonTier`), as full-bright text does in SDR.
    pub tier: u8,
}
impl TextCall {
    /// The call as [`push_text`] reads it.
    pub fn run(&self) -> TextRun<'_> {
        TextRun {
            matrix: self.matrix,
            x: self.x,
            y: self.y,
            text: &self.text,
            style: &self.style,
            color: self.color,
            outline: self.outline,
            light: self.light,
            tier: self.tier,
        }
    }
}

/// A line of text [`push_text`] lays out, borrowing its text: a [`TextCall`]'s, or one a mod
/// draws each frame, which then allocates nothing.
#[derive(Clone, Copy, Debug)]
pub struct TextRun<'a> {
    pub matrix: Mat4,
    pub x: f32,
    pub y: f32,
    pub text: &'a str,
    pub style: &'a Style,
    /// ARGB.
    pub color: u32,
    /// ARGB outline colour, 0 for none.
    pub outline: u32,
    /// Horizon packed light (sky*16 | block*16 << 8).
    pub light: u32,
    /// HDR glyph emission tier, 0 for none.
    pub tier: u8,
}

/// Inputs from the game for one frame of block-entity rendering.
pub struct Scene<'a> {
    pub camera: DVec3,
    /// `isScoping` in first person: glowing sign text is outlined at any distance.
    pub spyglass_outline: bool,
    /// `Camera.rotation` (conduit eyes face the camera).
    pub orientation: Quat,
    /// Ticked block-entity state at a position.
    pub anim: &'a dyn Fn([i32; 3]) -> BlockAnim,
    /// When set, sign text is recorded here as text calls instead of drawn.
    pub texts: Option<&'a std::cell::RefCell<Vec<TextCall>>>,
    pub partial: f32,
    pub game_time: i64,
    /// `Level.getMaxY` (End gateway beams while spawning).
    pub max_y: i32,
    pub world: &'a World,
    pub sprites: &'a HashMap<String, Rect>,
    /// The packs' OptiFine emissive overlays of the sprites.
    pub emissive: &'a horizon_optifine::emissive::Emissive,
    /// Atlas sprites that contain a texel with fractional alpha. Static
    /// geometry stays on the cutout pipeline; these models keep the blended
    /// entity path so resource packs retain their alpha behavior.
    pub translucent_sprites: &'a HashSet<String>,
    /// Changes on every atlas/resource reload, even if sprite rectangles do not.
    pub atlas_revision: u64,
    pub nether: bool,
    /// Chest lid openness (`ChestLidController.getOpenNess`) at a position.
    pub lid: &'a dyn Fn([i32; 3]) -> f32,
    /// Sign block-entity data at a position.
    pub sign: &'a dyn Fn([i32; 3]) -> Option<&'a SignData>,
    /// Banner layers at a position: pattern texture and RGB tint, bottom first.
    pub banner: &'a dyn Fn([i32; 3]) -> Vec<(String, u32)>,
    /// The skin sprite a `player_head` shows at a position (`SkullBlockRenderer`
    /// profile → skin): a downloaded `skins/<sha1>` slot or the profile's
    /// `DefaultPlayerSkin` fallback; None keeps `SKIN_BY_TYPE` (`DefaultPlayerSkin.getDefaultTexture`, slim steve).
    pub skull: &'a dyn Fn([i32; 3]) -> Option<String>,
    /// Font glyph: atlas cell (none for blank glyphs such as the space), box and advance.
    pub glyph: &'a dyn Fn(char) -> Glyph,
    /// Font providers, effects and random glyphs for styled sign text.
    pub font: Option<&'a Font>,
    /// Changes whenever `glyph` may answer differently (`Font::epoch`): sign
    /// text laid out under another value is laid out again.
    pub glyphs: u64,
    /// Per-block visibility for dynamic, animated, or uncached models. Bounds
    /// are world-space and conservatively include model animation extents.
    pub dynamic_visible: Option<&'a dyn Fn([i32; 3], u32, DVec3, DVec3) -> bool>,
}

/// How a mod block-entity renderer matches blocks / block entities.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum ModBerMatcher {
    /// Exact block registry id, e.g. `"waystones:fleeting_memorial"`.
    BlockId(String),
    /// Block id prefix, e.g. `"waystones:"`.
    BlockPrefix(String),
    /// Block id suffix, e.g. `"_waystone"`, `"_sharestone"`, `"_portstone"`.
    BlockSuffix(String),
    /// Exact `BlockEntity::Mod` id (`entity.id()`), e.g. `"ec_ad:therimoss_egg"`.
    BlockEntityId(String),
}

impl ModBerMatcher {
    pub fn matches(&self, block_id: &str, block_entity_id: Option<&str>) -> bool {
        match self {
            Self::BlockId(id) => block_id == id,
            Self::BlockPrefix(prefix) => block_id.starts_with(prefix),
            Self::BlockSuffix(suffix) => block_id.ends_with(suffix),
            Self::BlockEntityId(id) => block_entity_id == Some(id.as_str()),
        }
    }
}

/// Optional enchantment glint configuration for [`ModBerContext::emit_item`].
#[derive(Clone, Copy, Debug)]
pub struct ModGlintOptions {
    pub millis: f32,
    /// Vanilla default `0.5`.
    pub speed: f32,
    /// Vanilla default `0.75`.
    pub alpha: f32,
    /// World items use `0.5` (`ENTITY_GLINT_TEXTURING`).
    pub scale: f32,
    /// `true` -> layer `33`, `false` -> layer `7` (`entity.wgsl`).
    pub translucent: bool,
}

impl Default for ModGlintOptions {
    fn default() -> Self {
        Self {
            millis: 0.0,
            speed: 0.5,
            alpha: 0.75,
            scale: 0.5,
            translucent: false,
        }
    }
}

/// Parameters for [`ModBerContext::emit_item`].
#[derive(Clone, Copy, Debug)]
pub struct ModItemOptions<'a> {
    pub sprite: &'a str,
    pub stack: Option<&'a horizon_items::items::ItemStack>,
    pub offset: Vec3,
    pub rotation_deg: Vec3,
    pub bob_amplitude: f32,
    pub bob_speed: f32,
    pub spin_deg_per_tick: f32,
    pub scale: Vec3,
    pub tint: u32,
    pub full_bright: bool,
    pub glint: Option<ModGlintOptions>,
}

/// Optional item-stack bridge registered by `horizon-client` so mod BERs can
/// invoke full 3D `ItemModelResolver` + `WorldSink` item rendering without
/// violating `horizon-client-render`'s `engine` layer constraint.
#[allow(clippy::type_complexity)]
pub type ModItemSubmitter = Arc<
    dyn Fn(
            &Scene<'_>,
            &horizon_items::items::ItemStack,
            Mat4,
            u32,
            Option<ModGlintOptions>,
            &mut Vec<Vertex>,
        ) + Send
        + Sync,
>;

/// A face UV slice for [`ModBerContext::emit_texel_box`].
#[derive(Clone, Copy, Debug)]
pub struct ModCubeFace<'a> {
    pub sprite: &'a str,
    /// `[u0, v0, u1, v1]` in texel coordinates over `tex_size`.
    pub uv: [f32; 4],
}

/// How [`ModBerContext::emit_world_text`] orients its text quad plane.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum ModTextOrientation {
    /// Fixed horizontal block facing (`y_rot(facing)` degrees), e.g. FleetingMemorial.
    FixedYaw(f32),
    /// Full 3D camera billboard (`scene.orientation`).
    BillboardCamera,
    /// Y-axis-only billboard facing the camera horizontally.
    BillboardYawOnly,
}

/// Parameters for [`ModBerContext::emit_world_text`].
#[derive(Clone, Copy, Debug)]
pub struct ModTextOptions {
    pub offset: Vec3,
    pub orientation: ModTextOrientation,
    pub forward_offset: f32,
    pub scale: f32,
    pub max_width: f32,
    pub line_height: f32,
    /// ARGB color.
    pub color: u32,
    /// ARGB outline color, `0` = none.
    pub outline: u32,
    pub full_bright: bool,
    /// HDR emission tier (`0` = none, `crate::mesher::LOW` / `BRIGHT`).
    pub tier: u8,
    pub background: Option<u32>,
}

impl Default for ModTextOptions {
    fn default() -> Self {
        Self {
            offset: Vec3::ZERO,
            orientation: ModTextOrientation::BillboardCamera,
            forward_offset: 0.0,
            scale: 0.025,
            max_width: 0.0,
            line_height: 9.0,
            color: 0xFFFF_FFFF,
            outline: 0,
            full_bright: true,
            tier: 0,
            background: None,
        }
    }
}

/// A custom quad emitted by [`ModBerContext::emit_mesh_quads`].
#[derive(Clone, Copy, Debug)]
pub struct ModMeshQuad {
    pub pos: [[f32; 3]; 4],
    /// Sprite-local `0..=1` UVs.
    pub uv: [[f32; 2]; 4],
    /// `0xRRGGBB` tint.
    pub color: u32,
    pub alpha: u8,
    pub full_bright: bool,
    pub cull_back: bool,
}

/// Trait implemented by mod block-entity renderers (built-in or native).
pub trait ModBlockEntityRenderer: Send + Sync {
    /// Primary world-space render pass at block `ctx.pos` / `ctx.base`.
    fn render(&self, ctx: &mut ModBerContext<'_, '_, '_>);

    /// Optional item-state / minecart / display render pass (`BlockEntityRenderer::render_state`).
    fn render_item_state(&self, _ctx: &mut ModBerContext<'_, '_, '_>) {}

    /// Optional breaking overlay pass (`BlockEntityRenderer::render_breaking`).
    /// Return `true` if geometry was emitted for cracking.
    fn render_breaking(&self, _ctx: &mut ModBerContext<'_, '_, '_>) -> bool {
        false
    }

    /// View distance in blocks (default `VIEW_DISTANCE = 64.0`).
    fn view_distance(&self) -> f64 {
        VIEW_DISTANCE
    }

    /// Conservative world-space AABB `[lo, hi]` for frustum & occlusion culling.
    fn bounds(&self, pos: [i32; 3], _state: u32) -> (DVec3, DVec3) {
        let [x, y, z] = pos.map(f64::from);
        (DVec3::new(x, y, z), DVec3::new(x + 1.0, y + 1.0, z + 1.0))
    }
}

/// Render context passed into [`ModBlockEntityRenderer`] callbacks.
pub struct ModBerContext<'s, 'a, 'b> {
    pub scene: &'s Scene<'a>,
    pub pos: [i32; 3],
    pub state: u32,
    pub block_id: &'s str,
    pub properties: &'s [(String, String)],
    pub block_entity: Option<&'s BlockEntity>,
    pub mod_entity: Option<&'s ModBlockEntity>,
    pub nbt: Option<&'s horizon_core::nbt::Compound>,
    pub base: Mat4,
    pub packed_light: u8,
    pub light: u32,
    pub lights: (Vec3, Vec3),
    pub crumbling: bool,
    pub out: &'b mut Vec<Vertex>,
    poses: Vec<Mat4>,
    item_submitter: Option<ModItemSubmitter>,
}

impl<'s, 'a, 'b> ModBerContext<'s, 'a, 'b> {
    pub fn push(&mut self) {
        self.poses.push(self.base);
    }

    pub fn pop(&mut self) {
        if let Some(prev) = self.poses.pop() {
            self.base = prev;
        }
    }

    pub fn pose(&self) -> Mat4 {
        self.base
    }

    pub fn translate(&mut self, v: Vec3) {
        self.base *= Mat4::from_translation(v);
    }

    pub fn rotate_x_deg(&mut self, deg: f32) {
        self.base *= Mat4::from_rotation_x(deg.to_radians());
    }

    pub fn rotate_y_deg(&mut self, deg: f32) {
        self.base *= Mat4::from_rotation_y(deg.to_radians());
    }

    pub fn rotate_z_deg(&mut self, deg: f32) {
        self.base *= Mat4::from_rotation_z(deg.to_radians());
    }

    pub fn rotate_quat(&mut self, q: Quat) {
        self.base *= Mat4::from_quat(q);
    }

    pub fn scale(&mut self, s: Vec3) {
        self.base *= Mat4::from_scale(s);
    }

    pub fn property(&self, key: &str) -> Option<&str> {
        self.properties
            .iter()
            .find(|(k, _)| k == key)
            .map(|(_, v)| v.as_str())
    }

    fn sprite_or_crumbling(&self, sprite: &str) -> Option<Rect> {
        if self.crumbling {
            Some(Rect {
                u0: 0.0,
                v0: 0.0,
                u1: 1.0,
                v1: 1.0,
                w: 16,
                h: 16,
            })
        } else {
            self.scene.sprites.get(sprite).copied()
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn emit_quad_rgba(
        &mut self,
        sprite: &str,
        corners: [[f32; 3]; 4],
        uv: [[f32; 2]; 4],
        rgb: u32,
        alpha: u32,
        full_bright: bool,
        hdr_tier: u8,
        cull_back: bool,
    ) -> bool {
        let Some(r) = self.sprite_or_crumbling(sprite) else {
            return false;
        };
        let pos = corners.map(|c| self.base.transform_point3(Vec3::from_array(c)));
        let normal = (pos[1] - pos[0]).cross(pos[2] - pos[0]).normalize_or_zero();
        let normal = if normal == Vec3::ZERO {
            (pos[2] - pos[1])
                .cross(pos[3] - pos[1])
                .normalize_or(Vec3::Y)
        } else {
            normal
        };
        let (color, light, packed_normal) = if full_bright {
            (
                pack_color(rgb, alpha, 1.0),
                FULL_BRIGHT,
                if cull_back { CULL_BACK } else { [0; 4] },
            )
        } else {
            let baked =
                !(self.lights == diffuse_lights(false) || self.lights == diffuse_lights(true));
            let brightness = if baked {
                diffuse(normal, self.lights)
            } else {
                1.0
            };
            let n = if baked {
                if cull_back { CULL_BACK } else { [0; 4] }
            } else {
                let mut pn = pack_normal(normal);
                if cull_back {
                    pn[3] = crate::mesher::SHADED_CULL_W;
                }
                pn
            };
            (pack_color(rgb, alpha, brightness), self.light, n)
        };
        let layer = u32::from(hdr_tier) << 16;
        for (p, t) in pos.into_iter().zip(uv) {
            self.out.push(Vertex {
                normal: packed_normal,
                pos: p.to_array(),
                uv: [r.u0 + (r.u1 - r.u0) * t[0], r.v0 + (r.v1 - r.v0) * t[1]],
                layer,
                color,
                light,
                glint_uv: [0.0, 0.0],
            });
        }
        true
    }

    /// Draws a quad under the current pose. `full_bright` forces `FULL_BRIGHT` (`240 | (240 << 8)`);
    /// `hdr_tier` (`0` = none, `crate::mesher::LOW`/`BRIGHT`) drives HDR bloom/emission.
    #[allow(clippy::too_many_arguments)]
    pub fn emit_quad(
        &mut self,
        sprite: &str,
        corners: [[f32; 3]; 4],
        uv: [[f32; 2]; 4],
        tint: u32,
        full_bright: bool,
        hdr_tier: u8,
        cull_back: bool,
    ) -> bool {
        let alpha = if (tint >> 24) != 0 {
            (tint >> 24) & 255
        } else {
            255
        };
        self.emit_quad_rgba(
            sprite,
            corners,
            uv,
            tint,
            alpha,
            full_bright,
            hdr_tier,
            cull_back,
        )
    }

    /// Draws an axis-aligned texel box (`from..to` in 1/16th block units) for rune overlays
    /// (e.g., `waystone_runes.json`, `portstone_runes.json`, `sharestone_runes.json`).
    #[allow(clippy::too_many_arguments)]
    pub fn emit_texel_box(
        &mut self,
        from: [f32; 3],
        to: [f32; 3],
        tex_size: [f32; 2],
        faces: [Option<ModCubeFace<'_>>; 6],
        tint: u32,
        full_bright: bool,
        hdr_tier: u8,
        cull_back: bool,
    ) -> bool {
        let [x0, y0, z0] = from.map(|v| v / 16.0);
        let [x1, y1, z1] = to.map(|v| v / 16.0);
        let tw = if tex_size[0] == 0.0 { 1.0 } else { tex_size[0] };
        let th = if tex_size[1] == 0.0 { 1.0 } else { tex_size[1] };
        // [Down, Up, North, South, West, East] wound outward (matching PORTAL_FACES).
        let face_corners: [[[f32; 3]; 4]; 6] = [
            [[x0, y0, z1], [x0, y0, z0], [x1, y0, z0], [x1, y0, z1]], // Down
            [[x0, y1, z0], [x0, y1, z1], [x1, y1, z1], [x1, y1, z0]], // Up
            [[x1, y1, z0], [x1, y0, z0], [x0, y0, z0], [x0, y1, z0]], // North
            [[x0, y1, z1], [x0, y0, z1], [x1, y0, z1], [x1, y1, z1]], // South
            [[x0, y1, z0], [x0, y0, z0], [x0, y0, z1], [x0, y1, z1]], // West
            [[x1, y1, z1], [x1, y0, z1], [x1, y0, z0], [x1, y1, z0]], // East
        ];
        let mut emitted = false;
        for (corners, face) in face_corners.into_iter().zip(faces) {
            let Some(face) = face else {
                continue;
            };
            let [u0, v0, u1, v1] = [
                face.uv[0] / tw,
                face.uv[1] / th,
                face.uv[2] / tw,
                face.uv[3] / th,
            ];
            let uvs = [[u0, v0], [u0, v1], [u1, v1], [u1, v0]];
            emitted |= self.emit_quad(
                face.sprite,
                corners,
                uvs,
                tint,
                full_bright,
                hdr_tier,
                cull_back,
            );
        }
        emitted
    }

    /// Draws a vanilla block-model JSON through [`Self::emit_texel_box`]: each
    /// element's `from`/`to` (texel units), per-face `uv` and `#texture` refs
    /// resolved against the model's own `textures` map, over its
    /// `texture_size` (16×16 when absent). Elements with a non-zero
    /// `rotation` angle are skipped (the waystone rune models are unrotated).
    /// Returns whether any face was emitted.
    pub fn emit_block_model(
        &mut self,
        json: &str,
        tint: u32,
        full_bright: bool,
        hdr_tier: u8,
        cull_back: bool,
    ) -> bool {
        let Ok(model) = serde_json::from_str::<Value>(json) else {
            return false;
        };
        let textures = model["textures"].as_object();
        let size = model["texture_size"].as_array();
        let texel = |i: usize| {
            size.and_then(|a| a.get(i))
                .and_then(Value::as_f64)
                .unwrap_or(16.0) as f32
        };
        let tex_size = [texel(0), texel(1)];
        let point = |el: &Value, key: &str| {
            let a = el[key].as_array()?;
            Some([0, 1, 2].map(|i| a.get(i).and_then(Value::as_f64).unwrap_or(0.0) as f32))
        };
        let mut emitted = false;
        for el in model["elements"].as_array().into_iter().flatten() {
            let (Some(from), Some(to)) = (point(el, "from"), point(el, "to")) else {
                continue;
            };
            if el["rotation"]["angle"].as_f64().is_some_and(|a| a != 0.0) {
                continue;
            }
            let mut faces: [Option<ModCubeFace<'_>>; 6] = [None; 6];
            for (i, name) in ["down", "up", "north", "south", "west", "east"]
                .into_iter()
                .enumerate()
            {
                let Some(face) = el["faces"].get(name) else {
                    continue;
                };
                let Some(sprite) = face["texture"]
                    .as_str()
                    .and_then(|t| t.strip_prefix('#'))
                    .and_then(|t| textures?.get(t))
                    .and_then(Value::as_str)
                else {
                    continue;
                };
                let uv = face["uv"].as_array().map_or_else(
                    || default_face_uv(name, from, to),
                    |a| {
                        let v = |i: usize| a.get(i).and_then(Value::as_f64).unwrap_or(0.0) as f32;
                        [v(0), v(1), v(2), v(3)]
                    },
                );
                faces[i] = Some(ModCubeFace { sprite, uv });
            }
            emitted |= self.emit_texel_box(
                from,
                to,
                tex_size,
                faces,
                tint,
                full_bright,
                hdr_tier,
                cull_back,
            );
        }
        emitted
    }

    /// Renders an embedded or floating/bobbing/spinning item under the current pose.
    /// Uses `item_submitter` if registered and `opts.stack.is_some()`, else renders a
    /// double-sided item quad from `scene.sprites[opts.sprite]` with optional `glint_uv`
    /// (`layer = 7` or `33`).
    pub fn emit_item(&mut self, opts: &ModItemOptions<'_>) -> bool {
        let t = (self.scene.game_time.rem_euclid(720_000) as f32) + self.scene.partial;
        let bob_y = if opts.bob_amplitude != 0.0 && opts.bob_speed != 0.0 {
            (t * opts.bob_speed).msin() * opts.bob_amplitude
        } else {
            0.0
        };
        let spin_deg = if opts.spin_deg_per_tick != 0.0 {
            ((self.scene.game_time as f64 + f64::from(self.scene.partial))
                * f64::from(opts.spin_deg_per_tick))
            .rem_euclid(360.0) as f32
        } else {
            0.0
        };
        let m = self.base
            * Mat4::from_translation(opts.offset + Vec3::new(0.0, bob_y, 0.0))
            * Mat4::from_rotation_y((-spin_deg + opts.rotation_deg.y).to_radians())
            * Mat4::from_rotation_x(opts.rotation_deg.x.to_radians())
            * Mat4::from_rotation_z(opts.rotation_deg.z.to_radians())
            * Mat4::from_scale(opts.scale);
        let item_light = if opts.full_bright {
            FULL_BRIGHT
        } else {
            self.light
        };
        if let (Some(submitter), Some(stack)) = (self.item_submitter.as_ref(), opts.stack) {
            submitter(self.scene, stack, m, item_light, opts.glint, self.out);
            return true;
        }
        let Some(r) = self.sprite_or_crumbling(opts.sprite) else {
            return false;
        };
        let alpha = if (opts.tint >> 24) != 0 {
            (opts.tint >> 24) & 255
        } else {
            255
        };
        let color = pack_color(opts.tint, alpha, 1.0);
        let (layer, glint_fn): (u32, Option<[f32; 4]>) = if let Some(g) = opts.glint {
            let ticks = (f64::from(g.millis) * f64::from(g.speed) * 8.0) as i64;
            let o0 = (ticks.rem_euclid(110_000) as f32) / 110_000.0;
            let o1 = (ticks.rem_euclid(30_000) as f32) / 30_000.0;
            let (sin_a, cos_a) = (PI / 18.0).sin_cos();
            let layer = if g.translucent { 33 } else { 7 };
            (layer, Some([o0, o1, sin_a * g.scale, cos_a * g.scale]))
        } else {
            (0, None)
        };
        let front = [
            [-0.5, 0.5, 0.0],
            [-0.5, -0.5, 0.0],
            [0.5, -0.5, 0.0],
            [0.5, 0.5, 0.0],
        ];
        let back = [
            [0.5, 0.5, 0.0],
            [0.5, -0.5, 0.0],
            [-0.5, -0.5, 0.0],
            [-0.5, 0.5, 0.0],
        ];
        let front_uv = [[0.0, 0.0], [0.0, 1.0], [1.0, 1.0], [1.0, 0.0]];
        let back_uv = [[1.0, 0.0], [1.0, 1.0], [0.0, 1.0], [0.0, 0.0]];
        for (corners, uvs, normal_dir) in [(front, front_uv, Vec3::Z), (back, back_uv, -Vec3::Z)] {
            let world_n = m.transform_vector3(normal_dir).normalize_or(normal_dir);
            let packed_n = if opts.full_bright {
                CULL_BACK
            } else {
                cull_back(pack_normal(world_n))
            };
            for (c, [lu, lv]) in corners.into_iter().zip(uvs) {
                let p = m.transform_point3(Vec3::from_array(c));
                let glint_uv = if let Some([o0, o1, ss, cs]) = glint_fn {
                    [lu * cs - lv * ss - o0, lu * ss + lv * cs + o1]
                } else {
                    [0.0, 0.0]
                };
                self.out.push(Vertex {
                    normal: packed_n,
                    pos: p.to_array(),
                    uv: [r.u0 + (r.u1 - r.u0) * lu, r.v0 + (r.v1 - r.v0) * lv],
                    layer,
                    color,
                    light: item_light,
                    glint_uv,
                });
            }
        }
        true
    }

    /// Wraps, centers, and emits world-space or billboarded nameplate text using
    /// `scene.font` / `scene.glyph`, `bidi::visual`, and `push_text`.
    pub fn emit_world_text(&mut self, text: &Text, opts: &ModTextOptions) {
        let rot = match opts.orientation {
            ModTextOrientation::FixedYaw(deg) => Mat4::from_rotation_y((-deg).to_radians()),
            ModTextOrientation::BillboardCamera => Mat4::from_quat(self.scene.orientation),
            ModTextOrientation::BillboardYawOnly => {
                let fwd = self.scene.orientation * Vec3::Z;
                Mat4::from_rotation_y(fwd.x.atan2(fwd.z))
            }
        };
        let m = self.base
            * Mat4::from_translation(opts.offset)
            * rot
            * Mat4::from_translation(Vec3::new(0.0, 0.0, opts.forward_offset))
            * Mat4::from_scale(Vec3::new(opts.scale, -opts.scale, opts.scale));
        let advance = |c: char, style: &Style| {
            let g = self
                .scene
                .font
                .map_or_else(|| (self.scene.glyph)(c), |f| f.glyph_styled(c, style));
            g.advance + if style.is_bold() { g.offset } else { 0.0 }
        };
        let resolved = text.resolved();
        let lines: Vec<Text> = if opts.max_width > 0.0 {
            if let Some(font) = self.scene.font {
                font.split_formatted(&resolved, opts.max_width)
            } else {
                wrap_mod_text_lines(&resolved, opts.max_width, &advance)
            }
        } else {
            wrap_mod_text_lines(&resolved, f32::MAX, &advance)
        };
        if lines.is_empty() {
            return;
        }
        let line_height = if opts.line_height > 0.0 {
            opts.line_height
        } else {
            9.0
        };
        let light = if opts.full_bright {
            FULL_BRIGHT
        } else {
            self.light
        };
        let midpoint = (lines.len() as f32 * line_height * 0.5).floor();
        if let (Some(bg_argb), Some(white)) = (opts.background, self.scene.font.map(Font::white)) {
            let max_w = lines
                .iter()
                .map(|line| {
                    visual(line)
                        .chars()
                        .map(|(c, s)| advance(c, s))
                        .sum::<f32>()
                })
                .fold(0.0f32, f32::max);
            if max_w > 0.0 {
                let x0 = -(max_w * 0.5) - 1.0;
                let x1 = (max_w * 0.5) + 1.0;
                let y0 = -midpoint - 1.0;
                let y1 = -midpoint + lines.len() as f32 * line_height;
                let bg_color = (bg_argb & 0xFF00_0000)
                    | ((bg_argb & 255) << 16)
                    | (((bg_argb >> 8) & 255) << 8)
                    | ((bg_argb >> 16) & 255);
                let u = (white.u0 + white.u1) * 0.5;
                let v = (white.v0 + white.v1) * 0.5;
                for (bx, by) in [(x0, y1), (x1, y1), (x1, y0), (x0, y0)] {
                    self.out.push(Vertex {
                        normal: [0; 4],
                        pos: m.transform_point3(Vec3::new(bx, by, -0.02)).to_array(),
                        uv: [u, v],
                        layer: 0,
                        color: bg_color,
                        light,
                        glint_uv: [0.0; 2],
                    });
                }
            }
        }
        for (i, line) in lines.iter().enumerate() {
            let vis = visual(line);
            let width = vis.chars().map(|(c, s)| advance(c, s)).sum::<f32>().ceil();
            let x = -((width as i32) / 2) as f32;
            let y = i as f32 * line_height - midpoint;
            let mut pen = 0.0;
            for span in vis.spans.iter().filter(|s| !s.text.is_empty()) {
                let color = span
                    .style
                    .color
                    .map_or(opts.color, |rgb| 0xFF00_0000 | (rgb & 0x00FF_FFFF));
                let call = TextCall {
                    matrix: m,
                    x: x + pen,
                    y,
                    text: span.text.clone(),
                    style: span.style.clone(),
                    color,
                    outline: opts.outline,
                    light,
                    tier: opts.tier,
                };
                draw_text(self.scene, &call, self.out);
                pen += span
                    .text
                    .chars()
                    .map(|c| advance(c, &span.style))
                    .sum::<f32>();
            }
        }
    }

    /// Draws a `ModelPart` tree (vanilla, CEM, or `.astemirmodel`) with optional
    /// per-bone pose callback, tint, `full_bright`, and explicit or OptiFine `_e` glow sprite.
    pub fn emit_model_part(
        &mut self,
        part: &ModelPart,
        sprite: &str,
        adjust: &dyn Fn(&str, &mut [f32; 9]),
        tint: u32,
        full_bright: bool,
        glow_sprite: Option<&str>,
    ) -> bool {
        self.emit_model_part_named("root", part, sprite, adjust, tint, full_bright, glow_sprite)
    }

    /// Draws an [`AstemirBlockModel`] preserving its root bone name for `adjust`.
    pub fn emit_astemir_model(
        &mut self,
        model: &AstemirBlockModel,
        sprite: &str,
        adjust: &dyn Fn(&str, &mut [f32; 9]),
        tint: u32,
        full_bright: bool,
        glow_sprite: Option<&str>,
    ) -> bool {
        self.emit_model_part_named(
            &model.root_name,
            &model.root,
            sprite,
            adjust,
            tint,
            full_bright,
            glow_sprite,
        )
    }

    /// Draws an [`AstemirBlockModel`] whose emissive glow pass is routed through `BloomPass`
    /// (`PostRenderType.MODEL_UNLIT` + `BloomPass`, e.g. `DinoEggClient.setupObsidiceratops`).
    #[allow(clippy::too_many_arguments)]
    pub fn emit_astemir_model_bloom(
        &mut self,
        model: &AstemirBlockModel,
        sprite: &str,
        adjust: &dyn Fn(&str, &mut [f32; 9]),
        tint: u32,
        full_bright: bool,
        glow_sprite: Option<&str>,
    ) -> bool {
        let Some(r) = self.sprite_or_crumbling(sprite) else {
            return false;
        };
        let glow = (!self.crumbling)
            .then(|| {
                glow_sprite
                    .and_then(|g| self.scene.sprites.get(g).copied())
                    .or_else(|| {
                        self.scene
                            .emissive
                            .overlay(sprite)
                            .and_then(|g| self.scene.sprites.get(g).copied())
                    })
            })
            .flatten();
        let bloom_layer = crate::gfx::BLOOM_ENTITY | (u32::from(crate::mesher::BRIGHT) << 16);
        draw_part_with_glow_layer(
            &model.root,
            &model.root_name,
            self.base,
            adjust,
            Paint {
                sprite: r,
                tint,
                light: if full_bright { FULL_BRIGHT } else { self.light },
                lights: self.lights,
                glow,
            },
            bloom_layer,
            self.out,
        );
        true
    }

    /// Draws a `ModelPart` tree using `root_name` as the root part name passed to `adjust`.
    #[allow(clippy::too_many_arguments)]
    pub fn emit_model_part_named(
        &mut self,
        root_name: &str,
        part: &ModelPart,
        sprite: &str,
        adjust: &dyn Fn(&str, &mut [f32; 9]),
        tint: u32,
        full_bright: bool,
        glow_sprite: Option<&str>,
    ) -> bool {
        let Some(r) = self.sprite_or_crumbling(sprite) else {
            return false;
        };
        let glow = (!self.crumbling)
            .then(|| {
                glow_sprite
                    .and_then(|g| self.scene.sprites.get(g).copied())
                    .or_else(|| {
                        self.scene
                            .emissive
                            .overlay(sprite)
                            .and_then(|g| self.scene.sprites.get(g).copied())
                    })
            })
            .flatten();
        draw_part(
            part,
            root_name,
            self.base,
            adjust,
            Paint {
                sprite: r,
                tint,
                light: if full_bright { FULL_BRIGHT } else { self.light },
                lights: self.lights,
                glow,
            },
            self.out,
        );
        true
    }

    /// Emits arbitrary custom quads mapped onto `sprite`.
    pub fn emit_mesh_quads(&mut self, sprite: &str, quads: &[ModMeshQuad]) -> bool {
        let mut emitted = false;
        for q in quads {
            emitted |= self.emit_quad_rgba(
                sprite,
                q.pos,
                q.uv,
                q.color,
                u32::from(q.alpha),
                q.full_bright,
                0,
                q.cull_back,
            );
        }
        emitted
    }
}

/// Vanilla's UV of a face that has none (`FaceBakery`), in texel units.
fn default_face_uv(face: &str, from: [f32; 3], to: [f32; 3]) -> [f32; 4] {
    let [x0, y0, z0] = from;
    let [x1, y1, z1] = to;
    match face {
        "down" => [x0, 16.0 - z1, x1, 16.0 - z0],
        "up" => [x0, z0, x1, z1],
        "north" => [16.0 - x1, 16.0 - y1, 16.0 - x0, 16.0 - y0],
        "south" => [x0, 16.0 - y1, x1, 16.0 - y0],
        "west" => [z0, 16.0 - y1, z1, 16.0 - y0],
        "east" => [16.0 - z1, 16.0 - y1, 16.0 - z0, 16.0 - y0],
        _ => [0.0; 4],
    }
}

fn wrap_mod_text_lines(
    text: &Text,
    max_width: f32,
    advance: &dyn Fn(char, &Style) -> f32,
) -> Vec<Text> {
    let chars: Vec<char> = text.chars().map(|(c, _)| c).collect();
    let total = chars.len();
    if total == 0 {
        return Vec::new();
    }
    let mut lines = Vec::new();
    let mut pos = 0usize;
    while pos < total {
        let remaining = text.slice(pos, total);
        let line = first_line(&remaining, max_width, advance);
        let taken = line.chars().count();
        if taken == 0 {
            // Leading newline or delimiter.
            pos += 1;
            continue;
        }
        lines.push(line);
        pos += taken;
        if pos < total && (chars[pos] == '\n' || chars[pos] == ' ') {
            pos += 1;
        }
    }
    lines
}

#[derive(Default)]
struct ModBerRegistry {
    entries: Vec<(ModBerMatcher, Arc<dyn ModBlockEntityRenderer>)>,
    dynamic_states: FxHashMap<u32, Kind>,
    by_entity_id: HashMap<String, usize>,
    item_submitter: Option<ModItemSubmitter>,
    global_synced_len: usize,
}

static GLOBAL_MOD_BERS: OnceLock<RwLock<Vec<(ModBerMatcher, Arc<dyn ModBlockEntityRenderer>)>>> =
    OnceLock::new();
static GLOBAL_ITEM_SUBMITTER: OnceLock<RwLock<Option<ModItemSubmitter>>> = OnceLock::new();

fn global_mod_bers() -> &'static RwLock<Vec<(ModBerMatcher, Arc<dyn ModBlockEntityRenderer>)>> {
    GLOBAL_MOD_BERS.get_or_init(|| RwLock::new(Vec::new()))
}

fn global_item_submitter() -> &'static RwLock<Option<ModItemSubmitter>> {
    GLOBAL_ITEM_SUBMITTER.get_or_init(|| RwLock::new(None))
}

/// Registers a global mod block-entity renderer (useful at mod init before `WorldRest` builds
/// `BlockEntityRenderer`).
pub fn register_global_mod_renderer(
    matcher: ModBerMatcher,
    renderer: Arc<dyn ModBlockEntityRenderer>,
) {
    let mut list = global_mod_bers()
        .write()
        .unwrap_or_else(PoisonError::into_inner);
    list.push((matcher, renderer));
}

/// Installs the global 3D `ItemStack` submitter bridge from `horizon-client`.
pub fn register_global_item_submitter(submitter: ModItemSubmitter) {
    let mut slot = global_item_submitter()
        .write()
        .unwrap_or_else(PoisonError::into_inner);
    *slot = Some(submitter);
}

enum ResolvedKind<'a> {
    Static(&'a Kind),
    Dynamic(Kind),
}

impl std::ops::Deref for ResolvedKind<'_> {
    type Target = Kind;
    fn deref(&self) -> &Self::Target {
        match self {
            Self::Static(k) => k,
            Self::Dynamic(k) => k,
        }
    }
}

/// Empty by default (a dedicated server): no state has a block entity model.
#[derive(Default)]
pub struct BlockEntityRenderer {
    vanilla: Arc<BlockEntityShapes>,
    /// What draws: `vanilla`, or the packs' custom entity models over it.
    shapes: RwLock<Arc<BlockEntityShapes>>,
    kinds: Vec<Kind>,
    /// Item id to its `PROVIDES_POTTERY_PATTERN` side texture (`Sheets.DECORATED_POT_MAPPER`).
    pot_patterns: HashMap<String, String>,
    /// `Block.shouldRenderFace` for End gateway faces (its occlusion pair cache needs a lock).
    visibility: Option<Mutex<FaceVisibility>>,
    sign_texts: Mutex<SignTexts>,
    /// Stable model geometry, relative to its block, for cacheable entities.
    static_geometry: Mutex<StaticGeometry>,
    sign_cache_enabled: AtomicBool,
    mod_registry: RwLock<ModBerRegistry>,
    has_dynamic_mods: AtomicBool,
}
/// Individually enabled caches for block entities with static or separable
/// geometry. Sign boards and beds are block models in the terrain mesh; only
/// sign text has a renderer-side cache.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct CacheOptions {
    pub shulker_boxes: bool,
    pub signs: bool,
    pub decorated_pots: bool,
    pub bells: bool,
    pub chests: bool,
    pub banners: bool,
    pub copper_golem_statues: bool,
}
/// Independent section inputs to cached block-entity geometry. `mesh` changes
/// on every upload (including light updates); `block_entities` changes only
/// when that section's block-entity membership or states change.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct StaticSectionRevision {
    pub mesh: u64,
    pub block_entities: u64,
}
impl CacheOptions {
    /// Whether any per-section model cache is on (the sign-text cache is not one).
    pub fn any_model_cache(self) -> bool {
        self.shulker_boxes
            || self.decorated_pots
            || self.bells
            || self.chests
            || self.banners
            || self.copper_golem_statues
    }
}
/// The block-entity models and what is baked from them: vanilla's, or the packs' custom entity
/// models over them ([`crate::block_entity_cem`]).
#[derive(Default)]
pub struct BlockEntityShapes {
    models: HashMap<&'static str, ModelPart>,
    /// Closed chest geometry by chest model: dimension lighting, horizontal facing.
    closed_chests: HashMap<&'static str, [[Vec<Vertex>; 4]; 2]>,
    /// A `.jem`'s texture (atlas name) by model, drawn instead of vanilla's.
    textures: HashMap<&'static str, String>,
}
/// The chest models, each baked with its lid closed.
const CHEST_MODELS: [&str; 7] = [
    "chest",
    "double_chest_left",
    "double_chest_right",
    "trapped_chest",
    "trapped_chest_left",
    "trapped_chest_right",
    "ender_chest",
];
impl BlockEntityShapes {
    fn new(
        models: HashMap<&'static str, ModelPart>,
        textures: HashMap<&'static str, String>,
    ) -> Self {
        let closed_chests = CHEST_MODELS
            .iter()
            .filter_map(|key| Some((*key, closed_chest(models.get(key)?))))
            .collect();
        Self {
            models,
            closed_chests,
            textures,
        }
    }
    /// The texture model `key` draws with: its `.jem`'s when the atlas has it, else `vanilla`.
    fn texture<'a>(
        &'a self,
        key: &str,
        vanilla: &'a str,
        sprites: &HashMap<String, Rect>,
    ) -> &'a str {
        match self.textures.get(key) {
            Some(texture) if sprites.contains_key(texture) => texture,
            _ => vanilla,
        }
    }
}
/// A chest model with its lid closed, for each dimension lighting and horizontal facing, its UVs
/// over the whole texture.
fn closed_chest(model: &ModelPart) -> [[Vec<Vertex>; 4]; 2] {
    [false, true].map(|nether| {
        [0.0f32, 90.0, 180.0, 270.0].map(|y_rot| {
            let mut vertices = Vec::new();
            draw_part(
                model,
                "root",
                around(
                    Mat4::from_rotation_y((-y_rot).to_radians()),
                    Vec3::new(0.5, 0.0, 0.5),
                ),
                &|name, p| {
                    if name == "lid" || name == "lock" {
                        p[3] = crate::block_entity_anim::chest_lid_x_rot(0.0);
                    }
                },
                Paint {
                    sprite: Rect {
                        u0: 0.0,
                        v0: 0.0,
                        u1: 1.0,
                        v1: 1.0,
                        w: 16,
                        h: 16,
                    },
                    tint: 0xFFFFFF,
                    light: 0,
                    lights: diffuse_lights(nether),
                    glow: None,
                },
                &mut vertices,
            );
            vertices
        })
    })
}
/// Laid-out sign text by position. `AbstractSignRenderer` lays the text out
/// again each frame, glyph by glyph; its vertices only change with what is
/// in the key, so they are kept relative to the block and moved to the camera.
#[derive(Default)]
struct SignTexts {
    signs: FxHashMap<[i32; 3], SignTextEntry>,
    /// Game time of the last sweep of signs out of view.
    swept: i64,
}
struct SignTextEntry {
    state: u32,
    data: SignData,
    packed: u8,
    /// Within the glowing text outline's distance (only kept for glowing text).
    near: bool,
    glyphs: u64,
    /// Game time it was last drawn.
    used: i64,
    vertices: Vec<Vertex>,
    animated: bool,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct StaticKey {
    state: u32,
    light: u8,
    nether: bool,
    /// Stable model pose inputs, used by opened but settled shulker boxes.
    pose: [u32; 2],
    /// Atlas coordinates detect UV changes. The enclosing StaticEntry also
    /// carries an atlas identity for reloads that preserve these coordinates.
    /// Static candidates use at most five sprites (a decorated pot's sides).
    sprite_rects: [Option<[u32; 6]>; 5],
    sprite_count: u8,
}
struct StaticEntry {
    key: StaticKey,
    pot_sherds: Option<[Option<String>; 4]>,
    section_revision: StaticSectionRevision,
    atlas_revision: u64,
    used: i64,
    vertices: Vec<Vertex>,
}
/// One section of cached block-entity geometry, stored in section-local space.
/// The render thread uploads each section independently and only draws the
/// sections intersecting its coarse frustum set.
#[derive(Clone)]
pub struct StaticSectionSnapshot {
    pub section: [i32; 3],
    pub origin: [i32; 3],
    pub revision: u64,
    pub entities: u32,
    pub vertices: Arc<[Vertex]>,
}
#[derive(Clone, Copy, Debug, Default)]
pub struct StaticCacheFrameStats {
    /// Number of per-section CPU snapshots rebuilt this frame.
    pub snapshot_rebuilds: u64,
    /// Vertex bytes generated by those CPU rebuilds.
    pub snapshot_bytes_built: u64,
    /// Identity of the published section list; changes only when cached
    /// geometry changes so the GPU cache can skip per-frame scans.
    pub snapshot_revision: u64,
    /// Vertex bytes actually written to static GPU buffers this frame.
    pub static_bytes_uploaded: u64,
    pub static_entities_drawn: u64,
    pub dynamic_entities_drawn: u64,
}
#[derive(Default)]
struct StaticSectionGeometry {
    revision: u64,
    entities: u32,
    vertices: Arc<[Vertex]>,
    dirty: bool,
}
#[derive(Default)]
struct RenderCacheResult {
    visible_sections: Vec<[i32; 3]>,
    stats: StaticCacheFrameStats,
}
fn static_candidate(kind: &Kind, options: CacheOptions) -> bool {
    matches!(kind, Kind::Chest { .. } if options.chests)
        || matches!(kind, Kind::Shulker { .. } if options.shulker_boxes)
        || matches!(kind, Kind::Bell if options.bells)
        || matches!(kind, Kind::Banner { .. } if options.banners)
        || matches!(kind, Kind::DecoratedPot { .. } if options.decorated_pots)
        || matches!(kind, Kind::CopperGolem { .. } if options.copper_golem_statues)
}
fn static_pot_sherds(scene: &Scene, pos: [i32; 3], kind: &Kind) -> Option<[Option<String>; 4]> {
    matches!(kind, Kind::DecoratedPot { .. }).then(|| (scene.anim)(pos).sherds)
}
#[derive(Default)]
struct StaticGeometry {
    /// Small sorted lists by section. Block entities arrive section by
    /// section, so the map is touched only at section boundaries and a local
    /// 12-bit position index replaces a hash lookup for each model.
    sections: FxHashMap<[i32; 3], Vec<(u16, StaticEntry)>>,
    section_geometry: FxHashMap<[i32; 3], StaticSectionGeometry>,
    dirty_sections: Vec<[i32; 3]>,
    len: usize,
    swept: i64,
    options: Option<CacheOptions>,
    published: Arc<[StaticSectionSnapshot]>,
    published_dirty: bool,
    published_revision: u64,
    visible_sections: Vec<[i32; 3]>,
    reconciled_membership_revision: Option<u64>,
    next_section_revision: u64,
    snapshot_rebuilds: u64,
    snapshot_bytes_built: u64,
}
impl StaticGeometry {
    fn mark_section_dirty(&mut self, section: [i32; 3]) {
        let geometry = self.section_geometry.entry(section).or_default();
        if !geometry.dirty {
            geometry.dirty = true;
            self.dirty_sections.push(section);
        }
        self.published_dirty = true;
    }

    fn reconcile_sections(&mut self, revision: &dyn Fn([i32; 3]) -> Option<StaticSectionRevision>) {
        let cached = self.sections.keys().copied().collect::<Vec<_>>();
        for section in cached {
            let current = revision(section);
            let membership_changed = self
                .sections
                .get(&section)
                .and_then(|entries| entries.first())
                .is_some_and(|(_, entry)| {
                    current.is_none_or(|current| {
                        current.block_entities != entry.section_revision.block_entities
                    })
                });
            if membership_changed {
                if let Some(entries) = self.sections.remove(&section) {
                    self.len = self.len.saturating_sub(entries.len());
                }
                self.section_geometry.remove(&section);
                self.published_dirty = true;
            }
        }
    }

    fn sweep(&mut self, now: i64) {
        if (now - self.swept).abs() >= SIGN_TEXT_KEEP {
            self.swept = now;
            let before = self.len;
            let mut emptied = Vec::new();
            let mut changed = Vec::new();
            self.sections.retain(|section, entries| {
                let old_len = entries.len();
                entries.retain(|(_, entry)| (now - SIGN_TEXT_KEEP..=now).contains(&entry.used));
                if entries.len() != old_len {
                    changed.push(*section);
                }
                if entries.is_empty() {
                    emptied.push(*section);
                }
                !entries.is_empty()
            });
            for section in changed {
                self.mark_section_dirty(section);
            }
            for section in emptied {
                self.section_geometry.remove(&section);
            }
            self.len = self.sections.values().map(Vec::len).sum();
            self.published_dirty |= self.len != before;
        }
    }

    fn snapshot(
        &mut self,
        min_y: i32,
        mut visible_sections: Vec<[i32; 3]>,
    ) -> (
        Arc<[StaticSectionSnapshot]>,
        Vec<[i32; 3]>,
        StaticCacheFrameStats,
    ) {
        visible_sections.sort_unstable();
        visible_sections.dedup();
        self.visible_sections = visible_sections;

        let mut rebuilt = 0;
        let mut bytes_built = 0;
        for section in std::mem::take(&mut self.dirty_sections) {
            let Some(entries) = self.sections.get(&section) else {
                continue;
            };
            let Some(geometry) = self.section_geometry.get_mut(&section) else {
                continue;
            };
            if !geometry.dirty {
                continue;
            }
            let mut vertices = Vec::new();
            for &(local, ref entry) in entries {
                let block_offset = Vec3::new(
                    f32::from(local & 15),
                    f32::from((local >> 8) & 15),
                    f32::from((local >> 4) & 15),
                );
                vertices.extend(entry.vertices.iter().map(|vertex| Vertex {
                    pos: (Vec3::from_array(vertex.pos) + block_offset).to_array(),
                    ..*vertex
                }));
            }
            bytes_built += (vertices.len() * std::mem::size_of::<Vertex>()) as u64;
            rebuilt += 1;
            geometry.vertices = vertices.into();
            geometry.entities = entries
                .iter()
                .filter(|(_, entry)| !entry.vertices.is_empty())
                .count() as u32;
            self.next_section_revision = next_static_snapshot_revision();
            geometry.revision = self.next_section_revision;
            geometry.dirty = false;
            self.published_dirty = true;
        }
        if self.published_dirty {
            let mut published = self
                .section_geometry
                .iter()
                .filter(|(_, geometry)| !geometry.vertices.is_empty())
                .map(|(&section, geometry)| StaticSectionSnapshot {
                    section,
                    origin: [section[0] * 16, min_y + section[1] * 16, section[2] * 16],
                    revision: geometry.revision,
                    entities: geometry.entities,
                    vertices: geometry.vertices.clone(),
                })
                .collect::<Vec<_>>();
            published.sort_unstable_by_key(|snapshot| snapshot.section);
            self.published = published.into();
            self.published_revision = next_static_snapshot_revision();
            self.published_dirty = false;
        }
        self.snapshot_rebuilds += rebuilt;
        self.snapshot_bytes_built += bytes_built;
        let stats = StaticCacheFrameStats {
            snapshot_rebuilds: rebuilt,
            snapshot_bytes_built: bytes_built,
            snapshot_revision: self.published_revision,
            ..Default::default()
        };
        (
            self.published.clone(),
            std::mem::take(&mut self.visible_sections),
            stats,
        )
    }
}
fn sprite_rect_key(scene: &Scene, texture: &str) -> Option<[u32; 6]> {
    scene.sprites.get(texture).copied().map(|sprite| {
        [
            sprite.u0.to_bits(),
            sprite.v0.to_bits(),
            sprite.u1.to_bits(),
            sprite.v1.to_bits(),
            sprite.w,
            sprite.h,
        ]
    })
}
#[inline]
fn static_section(pos: [i32; 3], min_y: i32) -> [i32; 3] {
    [pos[0] >> 4, (pos[1] - min_y) >> 4, pos[2] >> 4]
}
#[inline]
fn static_local_index(pos: [i32; 3], min_y: i32) -> u16 {
    ((((pos[1] - min_y) & 15) << 8) | ((pos[2] & 15) << 4) | (pos[0] & 15)) as u16
}
/// Game ticks a sign's text is kept after it was last drawn.
const SIGN_TEXT_KEEP: i64 = 100;
/// Bound retained static model geometry when a player has visited many
/// block-entity positions in the last few seconds.
const STATIC_GEOMETRY_MAX_ENTRIES: usize = 4096;
fn next_static_snapshot_revision() -> u64 {
    static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);
    NEXT.fetch_add(1, Ordering::Relaxed)
}
const MODELS: [(&str, &str); 27] = [
    ("chest", "minecraft:chest#main"),
    ("double_chest_left", "minecraft:double_chest_left#main"),
    ("double_chest_right", "minecraft:double_chest_right#main"),
    ("shulker_box", "minecraft:shulker_box#main"),
    ("standing_banner", "minecraft:standing_banner#main"),
    ("standing_banner_flag", "minecraft:standing_banner#flag"),
    ("wall_banner", "minecraft:wall_banner#main"),
    ("wall_banner_flag", "minecraft:wall_banner#flag"),
    ("skeleton_skull", "minecraft:skeleton_skull#main"),
    (
        "wither_skeleton_skull",
        "minecraft:wither_skeleton_skull#main",
    ),
    ("zombie_head", "minecraft:zombie_head#main"),
    ("creeper_head", "minecraft:creeper_head#main"),
    ("dragon_skull", "minecraft:dragon_skull#main"),
    ("piglin_head", "minecraft:piglin_head#main"),
    ("player_head", "minecraft:player_head#main"),
    ("bell", "minecraft:bell#main"),
    ("book", "minecraft:book#main"),
    ("conduit_shell", "minecraft:conduit#shell"),
    ("conduit_cage", "minecraft:conduit#cage"),
    ("conduit_wind", "minecraft:conduit#wind"),
    ("conduit_eye", "minecraft:conduit#eye"),
    ("decorated_pot_base", "minecraft:decorated_pot_base#main"),
    ("decorated_pot_sides", "minecraft:decorated_pot_sides#main"),
    ("copper_golem", "minecraft:copper_golem#main"),
    (
        "copper_golem_running",
        "minecraft:copper_golem_running#main",
    ),
    (
        "copper_golem_sitting",
        "minecraft:copper_golem_sitting#main",
    ),
    ("copper_golem_star", "minecraft:copper_golem_star#main"),
];
/// `BlockEntityRenderer.getViewDistance` default.
const VIEW_DISTANCE: f64 = 64.0;

impl BlockEntityRenderer {
    pub fn load(
        root: &ResourceRoot,
        registry: &BlockRegistry,
        defaults: &horizon_world::item_defaults::ItemDefaults,
    ) -> Result<Self> {
        let visibility = load_visibility(root.prepared(), registry)?;
        Self::load_with_visibility(root, registry, visibility, defaults)
    }
    /// [`BlockEntityRenderer::load`] over the face visibility the meshes use
    /// (`MeshTables::visibility`): a clone shares its shapes and their faces.
    pub fn load_with_visibility(
        root: &ResourceRoot,
        registry: &BlockRegistry,
        visibility: FaceVisibility,
        defaults: &horizon_world::item_defaults::ItemDefaults,
    ) -> Result<Self> {
        Self::load_with_visibility_models_and_defaults(root, registry, visibility, None, defaults)
    }

    /// Reuse the startup batch's decoded entity models and shared item defaults.
    pub fn load_with_visibility_models_and_defaults(
        root: &ResourceRoot,
        registry: &BlockRegistry,
        visibility: FaceVisibility,
        models: Option<&Value>,
        defaults: &horizon_world::item_defaults::ItemDefaults,
    ) -> Result<Self> {
        let owned_models = if models.is_none() {
            Some(serde_json::from_slice::<Value>(&std::fs::read(
                root.prepared().join("entity-models.json"),
            )?)?)
        } else {
            None
        };
        let all = models.or(owned_models.as_ref()).expect("entity models");
        let models = MODELS
            .iter()
            .filter_map(|(key, layer)| all.get(*layer).map(|v| (*key, ModelPart::parse(v))))
            .collect();
        let mut renderer = Self::new(models, registry);
        renderer.visibility = Some(Mutex::new(visibility));
        // The packs' custom entity models (`.jem` files), before anything draws.
        renderer.set_shapes(renderer.shapes_for(root.source()));
        // Sherd items: provides_pottery_pattern -> decorated_pot_pattern asset id.
        for (item, components) in defaults.entries() {
            let Some(pattern) = components["minecraft:provides_pottery_pattern"].as_str() else {
                continue;
            };
            let name = pattern.strip_prefix("minecraft:").unwrap_or(pattern);
            let file = format!("data/minecraft/decorated_pot_pattern/{name}.json");
            let Ok(def) = root.source().read(&file) else {
                continue;
            };
            let def: Value = serde_json::from_slice(&def)?;
            if let Some(asset) = def["asset_id"].as_str() {
                let asset = asset.strip_prefix("minecraft:").unwrap_or(asset);
                renderer
                    .pot_patterns
                    .insert(item.clone(), format!("entity/decorated_pot/{asset}"));
            }
        }
        Ok(renderer)
    }
    fn new(models: HashMap<&'static str, ModelPart>, registry: &BlockRegistry) -> Self {
        let vanilla = Arc::new(BlockEntityShapes::new(models, HashMap::new()));
        let kinds = (0..registry.len() as u32)
            .map(|id| {
                registry.state(BlockStateId(id)).map_or(Kind::None, |s| {
                    let prop = |k: &str| s.properties.get(k).cloned();
                    match classify(&s.name, &prop) {
                        Kind::EndGateway { .. } => Kind::EndGateway { state: id },
                        kind => kind,
                    }
                })
            })
            .collect();
        let mut renderer = Self {
            shapes: RwLock::new(vanilla.clone()),
            vanilla,
            kinds,
            pot_patterns: HashMap::new(),
            visibility: None,
            sign_texts: Mutex::default(),
            static_geometry: Mutex::default(),
            sign_cache_enabled: AtomicBool::new(false),
            mod_registry: RwLock::default(),
            has_dynamic_mods: AtomicBool::new(false),
        };
        renderer.bind_mod_renderers(registry);
        renderer
    }

    fn sync_globals_into(reg: &mut ModBerRegistry) {
        if let Some(lock) = GLOBAL_MOD_BERS.get() {
            let globals = lock.read().unwrap_or_else(PoisonError::into_inner);
            if reg.global_synced_len < globals.len() {
                for (matcher, r) in &globals[reg.global_synced_len..] {
                    let idx = reg.entries.len();
                    if let ModBerMatcher::BlockEntityId(id) = matcher {
                        reg.by_entity_id.insert(id.clone(), idx);
                    }
                    reg.entries.push((matcher.clone(), r.clone()));
                }
                reg.global_synced_len = globals.len();
            }
        }
    }

    /// Binds all global and instance-registered mod renderers into `self.kinds` for O(1) dispatch
    /// at runtime. Call right after `add_mod_signs` at startup.
    pub fn bind_mod_renderers(&mut self, registry: &BlockRegistry) {
        let mut reg = self
            .mod_registry
            .write()
            .unwrap_or_else(PoisonError::into_inner);
        Self::sync_globals_into(&mut reg);
        if reg.entries.is_empty() {
            return;
        }
        for (id, kind) in self.kinds.iter_mut().enumerate() {
            if !matches!(kind, Kind::None) {
                continue;
            }
            let Some(s) = registry.state(BlockStateId(id as u32)) else {
                continue;
            };
            if let Some((idx, _)) = reg
                .entries
                .iter()
                .enumerate()
                .find(|(_, (m, _))| m.matches(&s.name, None))
            {
                let props: Vec<(String, String)> = s
                    .properties
                    .iter()
                    .map(|(k, v)| (k.clone(), v.clone()))
                    .collect();
                *kind = Kind::Mod {
                    block: Arc::from(s.name.as_str()),
                    properties: Arc::from(props),
                    renderer_index: idx,
                };
            }
        }
        if !reg.by_entity_id.is_empty() {
            self.has_dynamic_mods.store(true, Ordering::Release);
        }
    }

    /// Registers a mod block-entity renderer through `&self` (thread-safe after `OnceLock` freeze).
    /// When `registry` is provided, matching `BlockStateId`s are bound immediately into `dynamic_states`.
    pub fn register_mod_renderer(
        &self,
        matcher: ModBerMatcher,
        renderer: Arc<dyn ModBlockEntityRenderer>,
        registry: Option<&BlockRegistry>,
    ) {
        let mut reg = self
            .mod_registry
            .write()
            .unwrap_or_else(PoisonError::into_inner);
        Self::sync_globals_into(&mut reg);
        let idx = reg.entries.len();
        match &matcher {
            ModBerMatcher::BlockEntityId(id) => {
                reg.by_entity_id.insert(id.clone(), idx);
            }
            _ => {
                if let Some(block_reg) = registry {
                    for id in 0..block_reg.len() as u32 {
                        let Some(s) = block_reg.state(BlockStateId(id)) else {
                            continue;
                        };
                        if matcher.matches(&s.name, None) {
                            let props: Vec<(String, String)> = s
                                .properties
                                .iter()
                                .map(|(k, v)| (k.clone(), v.clone()))
                                .collect();
                            reg.dynamic_states.insert(
                                id,
                                Kind::Mod {
                                    block: Arc::from(s.name.as_str()),
                                    properties: Arc::from(props),
                                    renderer_index: idx,
                                },
                            );
                        }
                    }
                }
            }
        }
        reg.entries.push((matcher, renderer));
        self.has_dynamic_mods.store(true, Ordering::Release);
    }

    /// Installs or overrides the `ItemStack` submitter bridge on this `BlockEntityRenderer` instance.
    pub fn set_mod_item_submitter(&self, submitter: ModItemSubmitter) {
        let mut reg = self
            .mod_registry
            .write()
            .unwrap_or_else(PoisonError::into_inner);
        reg.item_submitter = Some(submitter);
    }

    fn mod_renderer_by_index(&self, idx: usize) -> Option<Arc<dyn ModBlockEntityRenderer>> {
        let reg = self
            .mod_registry
            .read()
            .unwrap_or_else(PoisonError::into_inner);
        reg.entries.get(idx).map(|(_, r)| r.clone())
    }

    fn mod_item_submitter(&self) -> Option<ModItemSubmitter> {
        let reg = self
            .mod_registry
            .read()
            .unwrap_or_else(PoisonError::into_inner);
        reg.item_submitter.clone().or_else(|| {
            GLOBAL_ITEM_SUBMITTER
                .get()
                .and_then(|lock| lock.read().unwrap_or_else(PoisonError::into_inner).clone())
        })
    }

    fn mod_entity_renderer_at(
        &self,
        scene: &Scene,
        pos: [i32; 3],
    ) -> Option<(String, Arc<dyn ModBlockEntityRenderer>)> {
        if pos == [i32::MAX; 3] {
            return None;
        }
        let Some(BlockEntity::Mod(me)) = scene.world.block_entities.get(&(pos[0], pos[1], pos[2]))
        else {
            return None;
        };
        let be_id = me.id();
        {
            let reg = self
                .mod_registry
                .read()
                .unwrap_or_else(PoisonError::into_inner);
            if let Some(&idx) = reg.by_entity_id.get(be_id)
                && let Some((_, r)) = reg.entries.get(idx)
            {
                return Some((be_id.to_owned(), r.clone()));
            }
        }
        if let Some(lock) = GLOBAL_MOD_BERS.get() {
            let globals = lock.read().unwrap_or_else(PoisonError::into_inner);
            if let Some((_, r)) = globals.iter().find(|(m, _)| m.matches("", Some(be_id))) {
                return Some((be_id.to_owned(), r.clone()));
            }
        }
        None
    }

    #[allow(clippy::too_many_arguments)]
    fn make_mod_context<'s, 'a, 'b>(
        &self,
        scene: &'s Scene<'a>,
        pos: [i32; 3],
        state: u32,
        block_id: &'s str,
        properties: &'s [(String, String)],
        base: Mat4,
        packed_light: u8,
        lights: (Vec3, Vec3),
        crumbling: bool,
        out: &'b mut Vec<Vertex>,
    ) -> ModBerContext<'s, 'a, 'b> {
        let block_entity = if pos == [i32::MAX; 3] {
            None
        } else {
            scene.world.block_entities.get(&(pos[0], pos[1], pos[2]))
        };
        let mod_entity = match block_entity {
            Some(BlockEntity::Mod(me)) => Some(me.as_ref()),
            _ => None,
        };
        let nbt = mod_entity.map(|me| &me.nbt);
        ModBerContext {
            scene,
            pos,
            state,
            block_id,
            properties,
            block_entity,
            mod_entity,
            nbt,
            base,
            packed_light,
            light: vertex_light(packed_light),
            lights,
            crumbling,
            out,
            poses: Vec::new(),
            item_submitter: self.mod_item_submitter(),
        }
    }

    fn resolved_kind(&self, state: u32) -> ResolvedKind<'_> {
        let static_kind = self.kinds.get(state as usize).unwrap_or(&Kind::None);
        if !matches!(static_kind, Kind::None) || !self.has_dynamic_mods.load(Ordering::Acquire) {
            return ResolvedKind::Static(static_kind);
        }
        let reg = self
            .mod_registry
            .read()
            .unwrap_or_else(PoisonError::into_inner);
        if let Some(kind) = reg.dynamic_states.get(&state) {
            ResolvedKind::Dynamic(kind.clone())
        } else {
            ResolvedKind::Static(&Kind::None)
        }
    }
    /// The models the packs under `root` give, their `.jem` files over vanilla's, for
    /// [`Self::set_shapes`] (a pack reload): vanilla's own, shared, without any.
    pub fn shapes_for(&self, root: &ResourceSource) -> Arc<BlockEntityShapes> {
        match crate::block_entity_cem::reshape(root, &self.vanilla.models) {
            Some((models, textures)) => Arc::new(BlockEntityShapes::new(models, textures)),
            None => self.vanilla.clone(),
        }
    }
    pub fn set_shapes(&self, shapes: Arc<BlockEntityShapes>) {
        let changed = {
            let mut current = self.shapes.write().unwrap_or_else(PoisonError::into_inner);
            if Arc::ptr_eq(&current, &shapes) {
                false
            } else {
                *current = shapes;
                true
            }
        };
        if changed && let Ok(mut cache) = self.static_geometry.lock() {
            *cache = StaticGeometry::default();
        }
    }
    fn shapes(&self) -> Arc<BlockEntityShapes> {
        self.shapes
            .read()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }
    /// A mod's signs, known by class where vanilla's go by name (`classify`).
    pub fn add_mod_signs(&mut self, facts: &crate::blocks::BlockFacts, registry: &BlockRegistry) {
        for (id, kind) in self.kinds.iter_mut().enumerate() {
            let state = BlockStateId(id as u32);
            if let (Some(form), Some(s)) = (facts.get(state).sign_form(), registry.state(state)) {
                let prop = |k: &str| s.properties.get(k).cloned();
                *kind = sign(form.hanging, form.wall, &prop);
            }
        }
    }
    fn kind(&self, state: u32) -> &Kind {
        self.kinds.get(state as usize).unwrap_or(&Kind::None)
    }
    fn dynamic_bounds(
        &self,
        scene: &Scene,
        pos: [i32; 3],
        state: u32,
        kind: &Kind,
        chest_openness: Option<(f32, Option<[i32; 3]>)>,
    ) -> (DVec3, DVec3) {
        let [x, y, z] = pos.map(f64::from);
        let mut lo = DVec3::new(x, y, z);
        let mut hi = DVec3::new(x + 1.0, y + 1.0, z + 1.0);
        match kind {
            Kind::Chest { double_with, .. } => {
                if let Some(offset) = double_with {
                    lo.x += f64::from(offset[0].min(0));
                    lo.z += f64::from(offset[2].min(0));
                    hi.x += f64::from(offset[0].max(0));
                    hi.z += f64::from(offset[2].max(0));
                }
                let is_open = chest_openness.map_or_else(
                    || {
                        (scene.lid)(pos) != 0.0
                            || double_with.is_some_and(|offset| {
                                let other = [
                                    pos[0].saturating_add(offset[0]),
                                    pos[1].saturating_add(offset[1]),
                                    pos[2].saturating_add(offset[2]),
                                ];
                                (scene.lid)(other) != 0.0
                            })
                    },
                    |(open, _)| open != 0.0,
                );
                if is_open {
                    // The lid pivots up from the rear edge. Its longest corner
                    // rises by less than one block in the fully open pose.
                    hi.y += 0.8;
                }
            }
            Kind::Shulker { facing, .. } => {
                let offset = step(facing);
                lo.x += f64::from(offset[0].min(0)) * 0.52;
                lo.y += f64::from(offset[1].min(0)) * 0.52;
                lo.z += f64::from(offset[2].min(0)) * 0.52;
                hi.x += f64::from(offset[0].max(0)) * 0.52;
                hi.y += f64::from(offset[1].max(0)) * 0.52;
                hi.z += f64::from(offset[2].max(0)) * 0.52;
            }
            Kind::Banner { wall: false, .. } => {
                hi.y += 1.0;
                lo.x -= 0.05;
                lo.z -= 0.05;
                hi.x += 0.05;
                hi.z += 0.05;
            }
            Kind::Banner { wall: true, .. } => {
                lo.y -= 1.0;
                lo.x -= 0.05;
                lo.z -= 0.05;
                hi.x += 0.05;
                hi.z += 0.05;
            }
            Kind::Sign { hanging: true, .. } => {
                lo.y -= 1.0;
                lo.x -= 0.15;
                lo.z -= 0.15;
                hi.x += 0.15;
                hi.z += 0.15;
            }
            Kind::Sign { hanging: false, .. } => {
                hi.y += 0.3;
                lo.x -= 0.02;
                lo.z -= 0.02;
                hi.x += 0.02;
                hi.z += 0.02;
            }
            Kind::EnchantingTable | Kind::Lectern { .. } => {
                // The book and statue models rise above the block's collision
                // cube; include their full rendered height and rotated corners.
                hi.y += 1.0;
                lo.x -= 0.25;
                lo.z -= 0.25;
                hi.x += 0.25;
                hi.z += 0.25;
            }
            Kind::CopperGolem { .. } => {
                // The statue pose rotates around the root, so some variants
                // extend below the block as well as above it.
                lo.y -= 1.0;
                hi.y += 1.0;
                lo.x -= 0.25;
                lo.z -= 0.25;
                hi.x += 0.25;
                hi.z += 0.25;
            }
            Kind::Conduit => {
                // Its animated cage is centered above the conduit block and
                // the wind model spans multiple cells. The caller bypasses
                // voxel occlusion for envelopes this tall, but retains frustum
                // culling with this conservative volume.
                lo.x -= 1.0;
                lo.y -= 1.0;
                lo.z -= 1.0;
                hi.x += 1.0;
                hi.y += 1.0;
                hi.z += 1.0;
            }
            Kind::Bell => {
                // The bell's pivoted swing moves its corners slightly outside
                // the block even though the model starts centered in it.
                lo.x -= 0.1;
                lo.y -= 0.1;
                lo.z -= 0.1;
                hi.x += 0.1;
                hi.y += 0.1;
                hi.z += 0.1;
            }
            Kind::Skull { .. } => {
                // Wall-mounted and dragon heads can protrude from their block.
                lo.x -= 0.25;
                lo.y -= 0.25;
                lo.z -= 0.25;
                hi.x += 0.25;
                hi.y += 0.25;
                hi.z += 0.25;
            }
            Kind::EndGateway { .. } => {
                let anim = (scene.anim)(pos);
                let beam = gateway_beam(anim.gateway, scene.partial, scene.max_y, scene.game_time);
                let height = f64::from(beam.height.max(0));
                lo.y -= height;
                hi.y += height;
            }
            Kind::Mod { renderer_index, .. } => {
                if let Some(renderer) = self.mod_renderer_by_index(*renderer_index) {
                    return renderer.bounds(pos, state);
                }
            }
            Kind::None => {
                if (self.has_dynamic_mods.load(Ordering::Acquire)
                    || GLOBAL_MOD_BERS.get().is_some())
                    && let Some((_, renderer)) = self.mod_entity_renderer_at(scene, pos)
                {
                    return renderer.bounds(pos, state);
                }
            }
            _ => {}
        }
        (lo, hi)
    }

    fn is_dynamic_visible(
        &self,
        scene: &Scene,
        shapes: &Arc<BlockEntityShapes>,
        pos: [i32; 3],
        state: u32,
        kind: &Kind,
        chest_openness: Option<(f32, Option<[i32; 3]>)>,
    ) -> bool {
        let Some(visible) = scene.dynamic_visible else {
            return true;
        };
        if matches!(kind, Kind::EndGateway { .. }) {
            return true;
        }
        // A pack model may extend outside the vanilla envelope. Keep that
        // geometry on the uncullable path unless its model bounds are known.
        if !matches!(kind, Kind::Mod { .. }) && !Arc::ptr_eq(shapes, &self.vanilla) {
            return true;
        }
        let (lo, hi) = self.dynamic_bounds(scene, pos, state, kind, chest_openness);
        visible(pos, state, lo, hi)
    }

    fn cached_entry_is_current(
        &self,
        scene: &Scene,
        pos: [i32; 3],
        state: u32,
        kind: &Kind,
        options: CacheOptions,
        entry: &StaticEntry,
        section_revision: StaticSectionRevision,
        chest_openness: Option<(f32, Option<[i32; 3]>)>,
    ) -> bool {
        if entry.key.state != state
            || entry.key.nether != scene.nether
            || entry.section_revision != section_revision
            || entry.atlas_revision != scene.atlas_revision
            || !static_candidate(kind, options)
        {
            return false;
        }
        match kind {
            Kind::Chest { .. } => {
                let (open, other) = chest_openness.unwrap_or_else(|| {
                    self.chest_openness(
                        pos,
                        kind,
                        &|p| scene.world.block(p[0], p[1], p[2]).0,
                        scene.lid,
                    )
                });
                if open != 0.0 {
                    return false;
                }
                let mut light = scene.world.light(pos[0], pos[1], pos[2]);
                if let Some(other) = other {
                    let other_light = scene.world.light(other[0], other[1], other[2]);
                    light = (light >> 4).max(other_light >> 4) << 4
                        | (light & 15).max(other_light & 15);
                }
                entry.key.light == light
            }
            Kind::Shulker { .. } => {
                let (progress, old) = (scene.anim)(pos).shulker;
                progress == old && progress.to_bits() == entry.key.pose[0]
            }
            Kind::Bell => (scene.anim)(pos).bell_shake.is_none(),
            Kind::Banner { .. } | Kind::CopperGolem { .. } => true,
            // Sherd textures come from block-entity NBT. Re-resolve these few
            // item ids without repeating five atlas lookups on every frame.
            Kind::DecoratedPot { .. } => {
                let anim = (scene.anim)(pos);
                !anim
                    .wobble
                    .is_some_and(|(_, progress)| (0.0..=1.0).contains(&progress))
                    && entry.pot_sherds.as_ref() == Some(&anim.sherds)
            }
            _ => false,
        }
    }
    pub fn render<'a>(
        &self,
        scene: &Scene,
        blocks: impl Iterator<Item = &'a ([i32; 3], u32)>,
        out: &mut Vec<Vertex>,
    ) {
        let _ = self.render_inner(
            scene,
            blocks,
            CacheOptions {
                // Sign geometry has been cached by the renderer for years;
                // keep that behavior for callers that do not provide settings.
                signs: true,
                ..CacheOptions::default()
            },
            out,
            |_, _, _| {},
            |_, _, _, _| {},
            false,
            None,
            false,
            None,
        );
    }
    /// Draws block entities with only the requested renderer caches enabled.
    /// Dynamic portions continue to use their ordinary animation path.
    pub fn render_with_cache_options<'a>(
        &self,
        scene: &Scene,
        blocks: impl Iterator<Item = &'a ([i32; 3], u32)>,
        options: CacheOptions,
        out: &mut Vec<Vertex>,
    ) {
        let _ = self.render_inner(
            scene,
            blocks,
            options,
            out,
            |_, _, _| {},
            |_, _, _, _| {},
            false,
            None,
            false,
            None,
        );
    }
    /// Renders cacheable block-entity models into per-section snapshots. The
    /// frustum-visible set controls only which section buffers draw; it does
    /// not change their geometry or force an upload.
    pub fn render_with_gpu_cache_options<'a>(
        &self,
        scene: &Scene,
        blocks: impl Iterator<Item = &'a ([i32; 3], u32)>,
        cache_candidates: impl Iterator<Item = &'a ([i32; 3], u32)>,
        options: CacheOptions,
        membership_revision: u64,
        section_revision: impl Fn([i32; 3]) -> Option<StaticSectionRevision>,
        out: &mut Vec<Vertex>,
    ) -> (
        Arc<[StaticSectionSnapshot]>,
        Vec<[i32; 3]>,
        StaticCacheFrameStats,
    ) {
        // Warm every static model in the nearby loaded sections. This is
        // deliberately independent of the camera frustum, so a turn only
        // changes the section draw list below.
        if options.any_model_cache() {
            let _ = self.render_inner(
                scene,
                cache_candidates,
                options,
                &mut Vec::new(),
                |_, _, _| {},
                |_, _, _, _| {},
                true,
                Some(&section_revision),
                true,
                Some(membership_revision),
            );
        }
        let visible = self.render_inner(
            scene,
            blocks,
            options,
            out,
            |_, _, _| {},
            |_, _, _, _| {},
            true,
            Some(&section_revision),
            false,
            None,
        );
        self.static_geometry
            .lock()
            .map(|mut cache| {
                let (sections, visible_sections, mut stats) =
                    cache.snapshot(scene.world.layout().min_y(), visible.visible_sections);
                stats.static_entities_drawn = visible_sections
                    .iter()
                    .filter_map(|section| {
                        sections
                            .binary_search_by_key(section, |snapshot| snapshot.section)
                            .ok()
                            .map(|index| u64::from(sections[index].entities))
                    })
                    .sum();
                stats.dynamic_entities_drawn = visible.stats.dynamic_entities_drawn;
                (sections, visible_sections, stats)
            })
            .unwrap_or_default()
    }
    /// Draws block entities in one section-grouped pass while preserving a
    /// callback boundary around each entity for shader-pack spans.
    pub fn render_with_cache_options_and_callbacks<'a>(
        &self,
        scene: &Scene,
        blocks: impl Iterator<Item = &'a ([i32; 3], u32)>,
        options: CacheOptions,
        membership_revision: u64,
        section_revision: Option<&dyn Fn([i32; 3]) -> Option<StaticSectionRevision>>,
        out: &mut Vec<Vertex>,
        before: impl FnMut([i32; 3], u32, usize),
        after: impl FnMut([i32; 3], u32, usize, &mut Vec<Vertex>),
    ) -> StaticCacheFrameStats {
        self.render_inner(
            scene,
            blocks,
            options,
            out,
            before,
            after,
            false,
            section_revision,
            false,
            Some(membership_revision),
        )
        .stats
    }
    fn render_inner<'a>(
        &self,
        scene: &Scene,
        blocks: impl Iterator<Item = &'a ([i32; 3], u32)>,
        options: CacheOptions,
        out: &mut Vec<Vertex>,
        mut before: impl FnMut([i32; 3], u32, usize),
        mut after: impl FnMut([i32; 3], u32, usize, &mut Vec<Vertex>),
        gpu_static: bool,
        section_revision: Option<&dyn Fn([i32; 3]) -> Option<StaticSectionRevision>>,
        cache_only: bool,
        membership_revision: Option<u64>,
    ) -> RenderCacheResult {
        let lights = diffuse_lights(scene.nether);
        let shapes = self.shapes();
        let clear_sign_texts = self
            .sign_cache_enabled
            .swap(options.signs, Ordering::Relaxed)
            && !options.signs;
        if clear_sign_texts && let Ok(mut cache) = self.sign_texts.lock() {
            cache.signs.clear();
        }
        let mut cache = if options.any_model_cache() || gpu_static {
            self.static_geometry.lock().ok()
        } else {
            None
        };
        if let Some(cache) = &mut cache {
            if cache.options != Some(options) {
                cache.sections.clear();
                cache.section_geometry.clear();
                cache.dirty_sections.clear();
                cache.len = 0;
                cache.published = Arc::from([]);
                cache.options = Some(options);
                cache.published_dirty = true;
            }
            cache.sweep(scene.game_time);
            if let (Some(revision), Some(membership_revision)) =
                (section_revision, membership_revision)
                && cache.reconciled_membership_revision != Some(membership_revision)
            {
                cache.reconcile_sections(revision);
                cache.reconciled_membership_revision = Some(membership_revision);
            }
        }
        // The renderer supplies block entities grouped by section. Keep that
        // section's small local cache list out of the map while walking its
        // blocks, then return it when the input advances to another section.
        let mut active_section = None;
        let mut active_section_revision = None;
        let mut active_section_has_geometry = false;
        let mut active_entries = Vec::new();
        let mut result = RenderCacheResult::default();
        let section_min_y = scene.world.layout().min_y();
        for block in blocks {
            let (pos, state) = *block;
            let start = out.len();
            before(pos, state, start);
            let section = static_section(pos, section_min_y);
            'draw: {
                if let Some(cache) = &mut cache
                    && active_section != Some(section)
                {
                    if let Some(previous) = active_section {
                        if active_entries.is_empty() {
                            cache.sections.remove(&previous);
                            if cache.section_geometry.remove(&previous).is_some() {
                                cache.published_dirty = true;
                            }
                        } else {
                            cache
                                .sections
                                .insert(previous, std::mem::take(&mut active_entries));
                        }
                    }
                    active_entries = cache.sections.remove(&section).unwrap_or_default();
                    active_section = Some(section);
                    active_section_revision =
                        section_revision.and_then(|revision| revision(section));
                    active_section_has_geometry = cache.section_geometry.contains_key(&section);
                }
                let kind = self.resolved_kind(state);
                if matches!(&*kind, Kind::None) {
                    if !cache_only
                        && (self.has_dynamic_mods.load(Ordering::Acquire)
                            || GLOBAL_MOD_BERS.get().is_some())
                        && let Some((be_id, renderer)) = self.mod_entity_renderer_at(scene, pos)
                    {
                        let center = DVec3::new(
                            f64::from(pos[0]) + 0.5,
                            f64::from(pos[1]) + 0.5,
                            f64::from(pos[2]) + 0.5,
                        );
                        let distance = renderer.view_distance();
                        if center.distance_squared(scene.camera) <= distance * distance {
                            let visible = scene.dynamic_visible.is_none_or(|vis| {
                                let (lo, hi) = renderer.bounds(pos, state);
                                vis(pos, state, lo, hi)
                            });
                            if visible {
                                let origin = (DVec3::new(
                                    f64::from(pos[0]),
                                    f64::from(pos[1]),
                                    f64::from(pos[2]),
                                ) - scene.camera)
                                    .as_vec3();
                                let packed = scene.world.light(pos[0], pos[1], pos[2]);
                                let mut ctx = self.make_mod_context(
                                    scene,
                                    pos,
                                    state,
                                    &be_id,
                                    &[],
                                    Mat4::from_translation(origin),
                                    packed,
                                    lights,
                                    false,
                                    out,
                                );
                                renderer.render(&mut ctx);
                            }
                        }
                    }
                    break 'draw;
                }
                if cache_only && !static_candidate(&kind, options) {
                    break 'draw;
                }
                let center = DVec3::new(
                    f64::from(pos[0]) + 0.5,
                    f64::from(pos[1]) + 0.5,
                    f64::from(pos[2]) + 0.5,
                );
                // BlockEntityRenderer.getViewDistance: 256 for End gateways; dynamic for mods.
                let distance = match &*kind {
                    Kind::EndGateway { .. } => 256.0,
                    Kind::Mod { renderer_index, .. } => self
                        .mod_renderer_by_index(*renderer_index)
                        .map_or(VIEW_DISTANCE, |r| r.view_distance()),
                    _ => VIEW_DISTANCE,
                };
                if center.distance_squared(scene.camera) > distance * distance {
                    break 'draw;
                }
                let local = static_local_index(pos, section_min_y);
                let current_section_revision = active_section_revision.unwrap_or_default();
                let chest_openness =
                    (cache.is_some() && options.chests && matches!(&*kind, Kind::Chest { .. }))
                        .then(|| {
                            self.chest_openness(
                                pos,
                                &kind,
                                &|p| scene.world.block(p[0], p[1], p[2]).0,
                                scene.lid,
                            )
                        });
                if cache_only && section_revision.is_some() && active_section_revision.is_none() {
                    break 'draw;
                }
                if cache.is_some()
                    && section_revision.is_some()
                    && active_section_has_geometry
                    && let Ok(index) = active_entries.binary_search_by_key(&local, |(i, _)| *i)
                    && self.cached_entry_is_current(
                        scene,
                        pos,
                        state,
                        &kind,
                        options,
                        &active_entries[index].1,
                        current_section_revision,
                        chest_openness,
                    )
                {
                    let entry = &mut active_entries[index].1;
                    entry.used = scene.game_time;
                    if cache_only {
                        break 'draw;
                    }
                    result.visible_sections.push(section);
                    if !gpu_static {
                        result.stats.static_entities_drawn += 1;
                        let origin =
                            (DVec3::new(f64::from(pos[0]), f64::from(pos[1]), f64::from(pos[2]))
                                - scene.camera)
                                .as_vec3();
                        out.extend(entry.vertices.iter().map(|vertex| Vertex {
                            pos: (Vec3::from_array(vertex.pos) + origin).to_array(),
                            ..*vertex
                        }));
                    }
                    if matches!(&*kind, Kind::Banner { .. })
                        && self.is_dynamic_visible(scene, &shapes, pos, state, &kind, None)
                    {
                        let packed = scene.world.light(pos[0], pos[1], pos[2]);
                        let origin =
                            (DVec3::new(f64::from(pos[0]), f64::from(pos[1]), f64::from(pos[2]))
                                - scene.camera)
                                .as_vec3();
                        self.render_banner(
                            &shapes,
                            scene,
                            pos,
                            &kind,
                            Mat4::from_translation(origin),
                            packed,
                            lights,
                            false,
                            true,
                            out,
                        );
                    }
                    break 'draw;
                }
                if cache_only && chest_openness.is_some_and(|(open, _)| open != 0.0) {
                    if let Some(cache) = &mut cache
                        && let Ok(index) =
                            active_entries.binary_search_by_key(&local, |(index, _)| *index)
                    {
                        active_entries.remove(index);
                        cache.len -= 1;
                        cache.mark_section_dirty(section);
                    }
                    break 'draw;
                }
                let origin = (DVec3::new(f64::from(pos[0]), f64::from(pos[1]), f64::from(pos[2]))
                    - scene.camera)
                    .as_vec3();
                let mut packed = scene.world.light(pos[0], pos[1], pos[2]);
                if matches!(&*kind, Kind::Sign { .. }) && scene.texts.is_none() {
                    if !self.is_dynamic_visible(scene, &shapes, pos, state, &kind, None) {
                        break 'draw;
                    }
                    if options.signs {
                        self.sign_text(scene, pos, state, origin, packed, out);
                    } else {
                        self.render_one(
                            scene,
                            pos,
                            &kind,
                            Mat4::from_translation(origin),
                            packed,
                            lights,
                            false,
                            true,
                            out,
                        );
                    }
                    break 'draw;
                }
                if let Some(cache) = &mut cache
                    && let Some(key) = self.static_key(
                        scene,
                        pos,
                        state,
                        &kind,
                        options,
                        &mut packed,
                        chest_openness,
                    )
                {
                    let slot = active_entries.binary_search_by_key(&local, |(index, _)| *index);
                    let entry = match slot {
                        Ok(index) => {
                            let snapshot_missing =
                                cache.section_geometry.get(&section).is_none_or(|geometry| {
                                    geometry.vertices.is_empty()
                                        && !active_entries[index].1.vertices.is_empty()
                                });
                            let cached = &mut active_entries[index].1;
                            let key_changed =
                                cached.key != key || cached.atlas_revision != scene.atlas_revision;
                            if key_changed {
                                self.render_static_vertices(
                                    scene,
                                    pos,
                                    &kind,
                                    packed,
                                    lights,
                                    &mut cached.vertices,
                                );
                                cached.key = key;
                                cached.atlas_revision = scene.atlas_revision;
                            }
                            cached.pot_sherds = static_pot_sherds(scene, pos, &kind);
                            if key_changed || snapshot_missing {
                                cache.mark_section_dirty(section);
                            }
                            cached.section_revision = current_section_revision;
                            cached.used = scene.game_time;
                            cached
                        }
                        Err(_) if cache.len >= STATIC_GEOMETRY_MAX_ENTRIES => {
                            if cache_only {
                                break 'draw;
                            }
                            let base = Mat4::from_translation(origin);
                            self.render_one(
                                scene, pos, &kind, base, packed, lights, false, true, out,
                            );
                            break 'draw;
                        }
                        Err(index) => {
                            let mut vertices = Vec::new();
                            self.render_static_vertices(
                                scene,
                                pos,
                                &kind,
                                packed,
                                lights,
                                &mut vertices,
                            );
                            active_entries.insert(
                                index,
                                (
                                    local,
                                    StaticEntry {
                                        key,
                                        pot_sherds: static_pot_sherds(scene, pos, &kind),
                                        section_revision: current_section_revision,
                                        atlas_revision: scene.atlas_revision,
                                        used: scene.game_time,
                                        vertices,
                                    },
                                ),
                            );
                            cache.len += 1;
                            cache.mark_section_dirty(section);
                            &mut active_entries[index].1
                        }
                    };
                    if cache_only {
                        break 'draw;
                    }
                    if gpu_static {
                        result.visible_sections.push(section);
                    }
                    if !gpu_static {
                        result.stats.static_entities_drawn += 1;
                        out.extend(entry.vertices.iter().map(|vertex| Vertex {
                            pos: (Vec3::from_array(vertex.pos) + origin).to_array(),
                            ..*vertex
                        }));
                    }
                    if matches!(&*kind, Kind::Banner { .. })
                        && self.is_dynamic_visible(scene, &shapes, pos, state, &kind, None)
                    {
                        self.render_banner(
                            &shapes,
                            scene,
                            pos,
                            &kind,
                            Mat4::from_translation(origin),
                            packed,
                            lights,
                            false,
                            true,
                            out,
                        );
                    }
                    break 'draw;
                }
                if let Some(cache) = &mut cache
                    && let Ok(index) =
                        active_entries.binary_search_by_key(&local, |(index, _)| *index)
                {
                    active_entries.remove(index);
                    cache.len -= 1;
                    cache.mark_section_dirty(section);
                }
                if cache_only {
                    break 'draw;
                }
                if !self.is_dynamic_visible(scene, &shapes, pos, state, &kind, chest_openness) {
                    break 'draw;
                }
                let base = Mat4::from_translation(origin);
                if let Kind::Mod {
                    block,
                    properties,
                    renderer_index,
                } = &*kind
                {
                    if let Some(renderer) = self.mod_renderer_by_index(*renderer_index) {
                        let mut ctx = self.make_mod_context(
                            scene, pos, state, block, properties, base, packed, lights, false, out,
                        );
                        renderer.render(&mut ctx);
                    }
                } else {
                    self.render_one(scene, pos, &kind, base, packed, lights, false, true, out);
                }
            }
            after(pos, state, start, out);
            if out.len() > start && !cache_only {
                result.stats.dynamic_entities_drawn += 1;
            }
        }
        if let (Some(cache), Some(section)) = (&mut cache, active_section) {
            if active_entries.is_empty() {
                cache.sections.remove(&section);
                if cache.section_geometry.remove(&section).is_some() {
                    cache.published_dirty = true;
                }
            } else {
                cache.sections.insert(section, active_entries);
            }
        }
        result
    }
    fn render_static_vertices(
        &self,
        scene: &Scene,
        pos: [i32; 3],
        kind: &Kind,
        packed: u8,
        lights: (Vec3, Vec3),
        vertices: &mut Vec<Vertex>,
    ) {
        vertices.clear();
        let shapes = self.shapes();
        if matches!(kind, Kind::Banner { .. }) {
            self.render_banner_pole(
                &shapes,
                scene,
                kind,
                Mat4::IDENTITY,
                packed,
                lights,
                vertices,
            );
        } else {
            self.render_one(
                scene,
                pos,
                kind,
                Mat4::IDENTITY,
                packed,
                lights,
                false,
                true,
                vertices,
            );
        }
    }
    /// The atlas coordinates and non-animated inputs that determine a static model.
    /// `packed` is raised to the brighter half for a closed double chest, just
    /// as `ChestRenderer` does before drawing either half.
    fn static_key(
        &self,
        scene: &Scene,
        pos: [i32; 3],
        state: u32,
        kind: &Kind,
        options: CacheOptions,
        packed: &mut u8,
        chest_openness: Option<(f32, Option<[i32; 3]>)>,
    ) -> Option<StaticKey> {
        let mut sprite_rects = [None; 5];
        let mut sprite_count = 0;
        let mut pose = [0; 2];
        let mut has_fractional_alpha = false;
        let mut add_sprite = |texture: &str| {
            sprite_rects[usize::from(sprite_count)] = sprite_rect_key(scene, texture);
            has_fractional_alpha |= scene.translucent_sprites.contains(texture);
            sprite_count += 1;
        };
        match kind {
            Kind::Chest {
                block,
                texture,
                part,
                ..
            } if options.chests => {
                let (open, other) = chest_openness.unwrap_or_else(|| {
                    self.chest_openness(
                        pos,
                        kind,
                        &|p| scene.world.block(p[0], p[1], p[2]).0,
                        scene.lid,
                    )
                });
                if open != 0.0 {
                    return None;
                }
                if let Some(other) = other {
                    let light = scene.world.light(other[0], other[1], other[2]);
                    *packed = (*packed >> 4).max(light >> 4) << 4 | (*packed & 15).max(light & 15);
                }
                let texture = if matches!(block.as_str(), "chest" | "trapped_chest")
                    && extended_christmas()
                {
                    match part {
                        ChestPart::Single => "entity/chest/christmas",
                        ChestPart::Left => "entity/chest/christmas_left",
                        ChestPart::Right => "entity/chest/christmas_right",
                    }
                } else {
                    *texture
                };
                add_sprite(texture);
            }
            Kind::Shulker { texture, .. } if options.shulker_boxes => {
                let (progress, old) = (scene.anim)(pos).shulker;
                if progress != old {
                    return None;
                }
                pose[0] = progress.to_bits();
                add_sprite(texture);
            }
            Kind::Bell if options.bells => {
                if (scene.anim)(pos).bell_shake.is_some() {
                    return None;
                }
                add_sprite("entity/bell/bell_body");
            }
            Kind::Banner { .. } if options.banners => {
                // Only the stationary pole is cached; the flag below keeps its
                // normal frame-by-frame wave and pattern draws.
                add_sprite("entity/banner/banner_base");
            }
            Kind::DecoratedPot { .. } if options.decorated_pots => {
                let anim = (scene.anim)(pos);
                if anim
                    .wobble
                    .is_some_and(|(_, progress)| (0.0..=1.0).contains(&progress))
                {
                    return None;
                }
                add_sprite("entity/decorated_pot/decorated_pot_base");
                for item in &anim.sherds {
                    let texture = item
                        .as_ref()
                        .and_then(|item| self.pot_patterns.get(item))
                        .map(String::as_str)
                        .unwrap_or("entity/decorated_pot/decorated_pot_side");
                    add_sprite(texture);
                }
            }
            Kind::CopperGolem { texture, .. } if options.copper_golem_statues => {
                add_sprite(texture);
            }
            _ => return None,
        }
        // Binary alpha is handled by fs_entity's discard. Fractional alpha
        // needs the ordinary blended entity pipeline, so leave that model
        // dynamic instead of paying for blending on every cached cutout.
        if has_fractional_alpha {
            return None;
        }
        Some(StaticKey {
            state,
            light: *packed,
            nether: scene.nether,
            pose,
            sprite_rects,
            sprite_count,
        })
    }
    /// A sign's text from the cache, laid out again when its data, light,
    /// state, outline or font changed.
    fn sign_text(
        &self,
        scene: &Scene,
        pos: [i32; 3],
        state: u32,
        origin: Vec3,
        packed: u8,
        out: &mut Vec<Vertex>,
    ) {
        let Some(data) = (scene.sign)(pos) else {
            return;
        };
        let near = (data.front.glowing || data.back.glowing) && sign_text_near(scene, pos);
        let Ok(mut cache) = self.sign_texts.lock() else {
            return;
        };
        let now = scene.game_time;
        if (now - cache.swept).abs() >= SIGN_TEXT_KEEP {
            cache.swept = now;
            cache
                .signs
                .retain(|_, e| (now - SIGN_TEXT_KEEP..=now).contains(&e.used));
        }
        let glyphs = scene.glyphs;
        let signs = &mut cache.signs;
        let entry = match signs.entry(pos) {
            std::collections::hash_map::Entry::Occupied(mut occupied) => {
                let entry = occupied.get_mut();
                let changed = entry.data != *data;
                if (entry.state, entry.packed, entry.near, entry.glyphs)
                    != (state, packed, near, glyphs)
                    || changed
                    || entry.animated
                {
                    entry.vertices.clear();
                    self.render_one(
                        scene,
                        pos,
                        self.kind(state),
                        Mat4::IDENTITY,
                        packed,
                        diffuse_lights(scene.nether),
                        false,
                        true,
                        &mut entry.vertices,
                    );
                    entry.state = state;
                    if changed {
                        entry.animated = sign_text_animated(data);
                        entry.data.clone_from(data);
                    }
                    entry.packed = packed;
                    entry.near = near;
                    entry.glyphs = glyphs;
                }
                occupied.into_mut()
            }
            std::collections::hash_map::Entry::Vacant(vacant) => {
                let mut vertices = Vec::new();
                self.render_one(
                    scene,
                    pos,
                    self.kind(state),
                    Mat4::IDENTITY,
                    packed,
                    diffuse_lights(scene.nether),
                    false,
                    true,
                    &mut vertices,
                );
                vacant.insert(SignTextEntry {
                    animated: sign_text_animated(data),
                    state,
                    data: data.clone(),
                    packed,
                    near,
                    glyphs,
                    used: now,
                    vertices,
                })
            }
        };
        entry.used = now;
        out.extend(entry.vertices.iter().map(|v| Vertex {
            pos: (Vec3::from_array(v.pos) + origin).to_array(),
            ..*v
        }));
    }
    /// One block entity at `pos` drawn under `base` with the given packed light
    /// (the parity fixture's entry point).
    pub fn render_block(
        &self,
        scene: &Scene,
        pos: [i32; 3],
        state: u32,
        base: Mat4,
        packed: u8,
        out: &mut Vec<Vertex>,
    ) {
        let kind = self.resolved_kind(state);
        let lights = diffuse_lights(scene.nether);
        match &*kind {
            Kind::Mod {
                block,
                properties,
                renderer_index,
            } => {
                if let Some(renderer) = self.mod_renderer_by_index(*renderer_index) {
                    let mut ctx = self.make_mod_context(
                        scene, pos, state, block, properties, base, packed, lights, false, out,
                    );
                    renderer.render(&mut ctx);
                }
            }
            Kind::None => {
                if (self.has_dynamic_mods.load(Ordering::Acquire)
                    || GLOBAL_MOD_BERS.get().is_some())
                    && let Some((be_id, renderer)) = self.mod_entity_renderer_at(scene, pos)
                {
                    let mut ctx = self.make_mod_context(
                        scene,
                        pos,
                        state,
                        &be_id,
                        &[],
                        base,
                        packed,
                        lights,
                        false,
                        out,
                    );
                    renderer.render(&mut ctx);
                }
            }
            _ => {
                self.render_one(scene, pos, &kind, base, packed, lights, false, false, out);
            }
        }
    }

    /// Renders mod block entities passed explicitly (for mod blocks tracked outside
    /// `SectionMesh::block_entities`, such as `waystones` or `BlockEntity::Mod` entries).
    pub fn render_mod_blocks<'a>(
        &self,
        scene: &Scene,
        blocks: impl Iterator<Item = &'a ([i32; 3], u32)>,
        out: &mut Vec<Vertex>,
    ) {
        let lights = diffuse_lights(scene.nether);
        for &(pos, state) in blocks {
            let kind = self.resolved_kind(state);
            let center = DVec3::new(
                f64::from(pos[0]) + 0.5,
                f64::from(pos[1]) + 0.5,
                f64::from(pos[2]) + 0.5,
            );
            let origin = (DVec3::new(f64::from(pos[0]), f64::from(pos[1]), f64::from(pos[2]))
                - scene.camera)
                .as_vec3();
            let packed = scene.world.light(pos[0], pos[1], pos[2]);
            let base = Mat4::from_translation(origin);
            match &*kind {
                Kind::Mod {
                    block,
                    properties,
                    renderer_index,
                } => {
                    if let Some(renderer) = self.mod_renderer_by_index(*renderer_index) {
                        let distance = renderer.view_distance();
                        if center.distance_squared(scene.camera) > distance * distance {
                            continue;
                        }
                        if let Some(visible) = scene.dynamic_visible {
                            let (lo, hi) = renderer.bounds(pos, state);
                            if !visible(pos, state, lo, hi) {
                                continue;
                            }
                        }
                        let mut ctx = self.make_mod_context(
                            scene, pos, state, block, properties, base, packed, lights, false, out,
                        );
                        renderer.render(&mut ctx);
                    }
                }
                Kind::None => {
                    if (self.has_dynamic_mods.load(Ordering::Acquire)
                        || GLOBAL_MOD_BERS.get().is_some())
                        && let Some((be_id, renderer)) = self.mod_entity_renderer_at(scene, pos)
                    {
                        let distance = renderer.view_distance();
                        if center.distance_squared(scene.camera) > distance * distance {
                            continue;
                        }
                        if let Some(visible) = scene.dynamic_visible {
                            let (lo, hi) = renderer.bounds(pos, state);
                            if !visible(pos, state, lo, hi) {
                                continue;
                            }
                        }
                        let mut ctx = self.make_mod_context(
                            scene,
                            pos,
                            state,
                            &be_id,
                            &[],
                            base,
                            packed,
                            lights,
                            false,
                            out,
                        );
                        renderer.render(&mut ctx);
                    }
                }
                _ => {
                    if center.distance_squared(scene.camera) <= VIEW_DISTANCE * VIEW_DISTANCE {
                        self.render_one(scene, pos, &kind, base, packed, lights, false, true, out);
                    }
                }
            }
        }
    }
    /// `TheEndGatewayBlockEntity.shouldRenderFace` for each face of the gateway
    /// at `pos`: the faces its portal is drawn on.
    pub fn gateway_faces(
        &self,
        world: &World,
        state: BlockStateId,
        pos: [i32; 3],
    ) -> Vec<Direction> {
        Direction::ALL
            .into_iter()
            .filter(|&d| {
                let [dx, dy, dz] = d.normal();
                let neighbor = world.block(pos[0] + dx, pos[1] + dy, pos[2] + dz);
                self.visibility.as_ref().is_none_or(|v| {
                    v.lock()
                        .map(|mut v| {
                            v.should_render_face(state, neighbor, d, true)
                                .unwrap_or(true)
                        })
                        .unwrap_or(true)
                })
            })
            .collect()
    }
    /// Whether this block state has a block-entity renderer here.
    pub fn renders(&self, state: u32) -> bool {
        !matches!(&*self.resolved_kind(state), Kind::None)
    }
    /// `submitCrumblingOverlay` of ChestRenderer.submit, BannerRenderer.submit,
    /// SkullBlockRenderer.submitSkull, ShulkerBoxRenderer.submit,
    /// BellRenderer.submit, LecternRenderer.submit (the book),
    /// CopperGolemStatueBlockRenderer.submit, ConduitRenderer.submit (the shell
    /// or cage) and EnchantTableRenderer.submit (the book): the model drawn
    /// again under the destroy stage.
    pub fn render_breaking(
        &self,
        scene: &Scene,
        pos: [i32; 3],
        state: u32,
        stage: crate::breaking::CrackSprite,
        out: &mut Vec<Vertex>,
    ) {
        let kind = self.resolved_kind(state);
        match &*kind {
            Kind::Banner { .. }
            | Kind::Chest { .. }
            | Kind::Skull { .. }
            | Kind::Shulker { .. }
            | Kind::Bell
            | Kind::Lectern { .. }
            | Kind::CopperGolem { .. }
            | Kind::Conduit
            | Kind::EnchantingTable => {
                let origin = (DVec3::new(f64::from(pos[0]), f64::from(pos[1]), f64::from(pos[2]))
                    - scene.camera)
                    .as_vec3();
                let start = out.len();
                self.render_one(
                    scene,
                    pos,
                    &kind,
                    Mat4::from_translation(origin),
                    0xff,
                    diffuse_lights(scene.nether),
                    true,
                    false,
                    out,
                );
                entity_geometry(&mut out[start..], origin, stage);
            }
            Kind::Mod {
                block,
                properties,
                renderer_index,
            } => {
                if let Some(renderer) = self.mod_renderer_by_index(*renderer_index) {
                    let origin =
                        (DVec3::new(f64::from(pos[0]), f64::from(pos[1]), f64::from(pos[2]))
                            - scene.camera)
                            .as_vec3();
                    let start = out.len();
                    let mut ctx = self.make_mod_context(
                        scene,
                        pos,
                        state,
                        block,
                        properties,
                        Mat4::from_translation(origin),
                        0xff,
                        diffuse_lights(scene.nether),
                        true,
                        out,
                    );
                    if renderer.render_breaking(&mut ctx) && out.len() > start {
                        entity_geometry(&mut out[start..], origin, stage);
                    }
                }
            }
            Kind::None => {
                if (self.has_dynamic_mods.load(Ordering::Acquire)
                    || GLOBAL_MOD_BERS.get().is_some())
                    && let Some((be_id, renderer)) = self.mod_entity_renderer_at(scene, pos)
                {
                    let origin =
                        (DVec3::new(f64::from(pos[0]), f64::from(pos[1]), f64::from(pos[2]))
                            - scene.camera)
                            .as_vec3();
                    let start = out.len();
                    let mut ctx = self.make_mod_context(
                        scene,
                        pos,
                        state,
                        &be_id,
                        &[],
                        Mat4::from_translation(origin),
                        0xff,
                        diffuse_lights(scene.nether),
                        true,
                        out,
                    );
                    if renderer.render_breaking(&mut ctx) && out.len() > start {
                        entity_geometry(&mut out[start..], origin, stage);
                    }
                }
            }
            _ => {}
        }
    }
    /// `ChestRenderer.extractRenderState`'s openness for the chest of `state`
    /// at `pos`: `ChestBlock.combine` (`DoubleBlockCombiner.combineWithNeigbour`)
    /// pairs a double half with its neighbour only when that is the same
    /// block, the other half and faces the same way; `opennessCombiner` then
    /// takes the more open of both. Also returns the paired half's position.
    /// `lid` is `getOpenNess(partial)` at a position; non-chests give 0.
    pub fn chest_openness_of(
        &self,
        pos: [i32; 3],
        state: u32,
        block_at: &dyn Fn([i32; 3]) -> u32,
        lid: &dyn Fn([i32; 3]) -> f32,
    ) -> (f32, Option<[i32; 3]>) {
        self.chest_openness(pos, self.kind(state), block_at, lid)
    }
    fn chest_openness(
        &self,
        pos: [i32; 3],
        kind: &Kind,
        block_at: &dyn Fn([i32; 3]) -> u32,
        lid: &dyn Fn([i32; 3]) -> f32,
    ) -> (f32, Option<[i32; 3]>) {
        let Kind::Chest {
            block,
            part,
            y_rot,
            double_with,
            ..
        } = kind
        else {
            return (0.0, None);
        };
        let open = lid(pos);
        let Some(d) = double_with else {
            return (open, None);
        };
        let other = [pos[0] + d[0], pos[1] + d[1], pos[2] + d[2]];
        match self.kind(block_at(other)) {
            Kind::Chest {
                block: other_block,
                part: other_part,
                y_rot: other_y_rot,
                ..
            } if other_block == block
                && *other_part != ChestPart::Single
                && other_part != part
                && other_y_rot == y_rot =>
            {
                let other_open = lid(other);
                // The right half is the first.
                let open = if *part == ChestPart::Right {
                    block_entity_anim::combined_openness(open, Some(other_open))
                } else {
                    block_entity_anim::combined_openness(other_open, Some(open))
                };
                (open, Some(other))
            }
            _ => (open, None),
        }
    }
    /// The special model of `state` under `base` for a display or minecart.
    pub fn render_state(
        &self,
        scene: &Scene,
        state: u32,
        base: Mat4,
        packed: u8,
        out: &mut Vec<Vertex>,
    ) {
        let kind = self.resolved_kind(state);
        // EndCubeSpecialRenderer submits all six faces for the model and its outline.
        let portal = match &*kind {
            Kind::EndPortal => Some((end_portal_transform(base), END_PORTAL_LAYER)),
            Kind::EndGateway { .. } => Some((base, END_GATEWAY_LAYER)),
            _ => None,
        };
        if let Some((matrix, layer)) = portal {
            let first = out.len();
            portal_cube(matrix, &Direction::ALL, layer, out);
            if let Some(font) = scene.font {
                // The portal shader projects its textures, but the outline samples atlas alpha.
                let white = font.white();
                let uv = [(white.u0 + white.u1) * 0.5, (white.v0 + white.v1) * 0.5];
                for v in &mut out[first..] {
                    v.uv = uv;
                }
            }
            return;
        }
        if let Kind::Mod {
            block,
            properties,
            renderer_index,
        } = &*kind
        {
            if let Some(renderer) = self.mod_renderer_by_index(*renderer_index) {
                let lights = diffuse_lights(scene.nether);
                let mut ctx = self.make_mod_context(
                    scene,
                    [i32::MAX; 3],
                    state,
                    block,
                    properties,
                    base,
                    packed,
                    lights,
                    false,
                    out,
                );
                renderer.render_item_state(&mut ctx);
            }
            return;
        }
        if !matches!(&*kind, Kind::None) {
            let lights = diffuse_lights(scene.nether);
            self.render_one(
                scene,
                [i32::MAX; 3],
                &kind,
                base,
                packed,
                lights,
                false,
                false,
                out,
            );
        }
    }
    #[allow(clippy::too_many_arguments)]
    fn render_one(
        &self,
        scene: &Scene,
        pos: [i32; 3],
        kind: &Kind,
        base: Mat4,
        packed: u8,
        lights: (Vec3, Vec3),
        crumbling: bool,
        world_chests: bool,
        out: &mut Vec<Vertex>,
    ) {
        let shapes = self.shapes();
        let sprite = |name: &str| scene.sprites.get(name).copied();
        let paint = |name: &str, tint: u32, packed: u8| {
            let rect = if crumbling {
                Some(Rect {
                    u0: 0.0,
                    v0: 0.0,
                    u1: 1.0,
                    v1: 1.0,
                    w: 16,
                    h: 16,
                })
            } else {
                sprite(name)
            };
            rect.map(|s| Paint {
                sprite: s,
                tint,
                light: vertex_light(packed),
                lights,
                glow: (!crumbling)
                    .then(|| scene.emissive.overlay(name).and_then(sprite))
                    .flatten(),
            })
        };
        let none = |_: &str, _: &mut [f32; 9]| {};
        match kind {
            Kind::None => {}
            Kind::Mod {
                block,
                properties,
                renderer_index,
            } => {
                if let Some(renderer) = self.mod_renderer_by_index(*renderer_index) {
                    let state = if pos == [i32::MAX; 3] {
                        0
                    } else {
                        scene.world.block(pos[0], pos[1], pos[2]).0
                    };
                    let mut ctx = self.make_mod_context(
                        scene, pos, state, block, properties, base, packed, lights, crumbling, out,
                    );
                    renderer.render(&mut ctx);
                }
            }
            Kind::Sign {
                hanging,
                wall,
                angle,
            } => {
                let Some(data) = (scene.sign)(pos) else {
                    return;
                };
                let s = Vec3::new(1.0, -1.0, 1.0);
                for (front, text) in [(true, &data.front), (false, &data.back)] {
                    if text.is_empty() {
                        continue;
                    }
                    let mut m = base;
                    if *hanging {
                        // HangingSignRenderer.textTransformation.
                        m *= Mat4::from_translation(Vec3::new(0.5, 0.9375, 0.5))
                            * Mat4::from_rotation_y((-angle).to_radians())
                            * Mat4::from_translation(Vec3::new(0.0, -0.3125, 0.0));
                        if !front {
                            m *= Mat4::from_rotation_y(PI);
                        }
                        m *= Mat4::from_translation(Vec3::new(0.0, -0.32, 0.073))
                            * Mat4::from_scale(s * 0.014_062_5);
                    } else {
                        // StandingSignRenderer.textTransformation.
                        m *= Mat4::from_translation(Vec3::splat(0.5))
                            * Mat4::from_rotation_y((-angle).to_radians());
                        if *wall {
                            m *= Mat4::from_translation(Vec3::new(0.0, -0.3125, -0.4375));
                        }
                        if !front {
                            m *= Mat4::from_rotation_y(PI);
                        }
                        m *= Mat4::from_translation(Vec3::new(0.0, 1.0 / 3.0, 0.046_666_667))
                            * Mat4::from_scale(s * 0.010_416_667);
                    }
                    let near = sign_text_near(scene, pos);
                    let calls = sign_text_calls(scene, data, text, m, packed, near);
                    match scene.texts {
                        Some(sink) => sink.borrow_mut().extend(calls),
                        None => calls.iter().for_each(|c| draw_text(scene, c, out)),
                    }
                }
            }
            Kind::Chest {
                block,
                texture,
                part,
                y_rot,
                ..
            } => {
                // ChestRenderer.getChestMaterial: normal and trapped chests use the christmas
                // sprites on 24-26 December. Copper and ender chests keep theirs.
                let texture = if matches!(block.as_str(), "chest" | "trapped_chest")
                    && extended_christmas()
                {
                    match part {
                        ChestPart::Single => "entity/chest/christmas",
                        ChestPart::Left => "entity/chest/christmas_left",
                        ChestPart::Right => "entity/chest/christmas_right",
                    }
                } else {
                    *texture
                };
                // Trapped and ender chests have models of their own when a `.jem` reshapes
                // them; copper chests have no CEM name and draw vanilla's chest.
                let shapes: &BlockEntityShapes =
                    if matches!(block.as_str(), "chest" | "trapped_chest" | "ender_chest") {
                        &shapes
                    } else {
                        &self.vanilla
                    };
                let (own, chest) = match (block.as_str(), part) {
                    ("trapped_chest", ChestPart::Single) => ("trapped_chest", "chest"),
                    ("trapped_chest", ChestPart::Left) => {
                        ("trapped_chest_left", "double_chest_left")
                    }
                    ("trapped_chest", ChestPart::Right) => {
                        ("trapped_chest_right", "double_chest_right")
                    }
                    ("ender_chest", _) => ("ender_chest", "chest"),
                    (_, ChestPart::Single) => ("chest", "chest"),
                    (_, ChestPart::Left) => ("double_chest_left", "double_chest_left"),
                    (_, ChestPart::Right) => ("double_chest_right", "double_chest_right"),
                };
                let key = if shapes.models.contains_key(own) {
                    own
                } else {
                    chest
                };
                let texture = shapes.texture(key, texture, scene.sprites);
                let Some(model) = shapes.models.get(key) else {
                    return;
                };
                let (open, other) = self.chest_openness(
                    pos,
                    kind,
                    &|p| scene.world.block(p[0], p[1], p[2]).0,
                    scene.lid,
                );
                // BrightnessCombiner: the brighter of both halves, per channel.
                let mut packed = packed;
                if let Some(other) = other {
                    let l = scene.world.light(other[0], other[1], other[2]);
                    packed = (packed >> 4).max(l >> 4) << 4 | (packed & 15).max(l & 15);
                }
                if world_chests && open == 0.0 {
                    if let (Some(paint), Some(closed)) = (
                        paint(texture, 0xFFFFFF, packed),
                        shapes.closed_chests.get(key),
                    ) {
                        let vertices = &closed[usize::from(scene.nether)][*y_rot as usize / 90];
                        let origin = base.w_axis.truncate();
                        let passes = std::iter::once((paint.sprite, paint.light))
                            .chain(paint.glow.map(|g| (g, FULL_BRIGHT)));
                        for (r, light) in passes {
                            out.extend(vertices.iter().map(|v| Vertex {
                                pos: (Vec3::from_array(v.pos) + origin).to_array(),
                                uv: [
                                    r.u0 + (r.u1 - r.u0) * v.uv[0],
                                    r.v0 + (r.v1 - r.v0) * v.uv[1],
                                ],
                                light,
                                ..*v
                            }));
                        }
                    }
                    return;
                }
                let m = base
                    * around(
                        Mat4::from_rotation_y((-y_rot).to_radians()),
                        Vec3::new(0.5, 0.0, 0.5),
                    );
                let lid = block_entity_anim::chest_lid_x_rot(open);
                let adjust = move |name: &str, p: &mut [f32; 9]| {
                    if name == "lid" || name == "lock" {
                        p[3] = lid;
                    }
                };
                if let Some(paint) = paint(texture, 0xFFFFFF, packed) {
                    draw_part(model, "root", m, &adjust, paint, out);
                }
            }
            Kind::Shulker { texture, facing } => {
                let (Some(model), Some(paint)) = (
                    shapes.models.get("shulker_box"),
                    paint(
                        shapes.texture("shulker_box", texture, scene.sprites),
                        0xFFFFFF,
                        packed,
                    ),
                ) else {
                    return;
                };
                let m = base
                    * Mat4::from_translation(Vec3::splat(0.5))
                    * Mat4::from_scale(Vec3::splat(0.9995))
                    * Mat4::from_quat(direction_rotation(facing))
                    * Mat4::from_scale(Vec3::new(1.0, -1.0, -1.0))
                    * Mat4::from_translation(Vec3::new(0.0, -1.0, 0.0));
                // ShulkerBoxModel.setupAnim(getProgress(partial)): the lid rises and turns.
                let (progress, old) = (scene.anim)(pos).shulker;
                let progress = old + scene.partial * (progress - old);
                let lid = move |name: &str, p: &mut [f32; 9]| {
                    if name == "lid" {
                        p[0] = 0.0;
                        p[1] = 24.0 - progress * 0.5 * 16.0;
                        p[2] = 0.0;
                        p[4] = 270.0 * progress * (PI / 180.0);
                    }
                };
                draw_part(model, "root", m, &lid, paint, out);
            }
            Kind::Banner { .. } => {
                self.render_banner(
                    &shapes, scene, pos, kind, base, packed, lights, crumbling, false, out,
                );
            }
            Kind::Skull {
                kind,
                wall,
                segment,
            } => {
                let (model, texture) = match kind {
                    SkullType::Skeleton => ("skeleton_skull", "entity/skeleton/skeleton"),
                    SkullType::WitherSkeleton => {
                        ("wither_skeleton_skull", "entity/skeleton/wither_skeleton")
                    }
                    SkullType::Zombie => ("zombie_head", "entity/zombie/zombie"),
                    SkullType::Creeper => ("creeper_head", "entity/creeper/creeper"),
                    SkullType::Dragon => ("dragon_skull", "entity/enderdragon/dragon"),
                    SkullType::Piglin => ("piglin_head", "entity/piglin/piglin"),
                    SkullType::Player => ("player_head", "entity/player/slim/steve"),
                };
                // SkullBlockRenderer.getRenderType: the profile's skin when it
                // resolves, `SKIN_BY_TYPE` (steve) otherwise.
                let skin = if *kind == SkullType::Player {
                    (scene.skull)(pos)
                } else {
                    None
                };
                let has_profile = skin.is_some();
                // A `.jem` texture stands in for the default skin, not a profile's.
                let texture = skin
                    .as_deref()
                    .unwrap_or_else(|| shapes.texture(model, texture, scene.sprites));
                let (Some(model), Some(paint)) =
                    (shapes.models.get(model), paint(texture, 0xFFFFFF, packed))
                else {
                    return;
                };
                let m = match wall {
                    Some(facing) => {
                        let s = step(facing);
                        base * Mat4::from_translation(Vec3::new(
                            0.5 - s[0] as f32 * 0.25,
                            0.25,
                            0.5 - s[2] as f32 * 0.25,
                        )) * Mat4::from_rotation_y((-y_rot(opposite(facing))).to_radians())
                            * Mat4::from_scale(Vec3::new(-1.0, -1.0, 1.0))
                    }
                    None => {
                        base * Mat4::from_translation(Vec3::new(0.5, 0.0, 0.5))
                            * Mat4::from_rotation_y((-(f32::from(*segment) * 22.5)).to_radians())
                            * Mat4::from_scale(Vec3::new(-1.0, -1.0, 1.0))
                    }
                };
                // SkullBlockEntity.getAnimation: the dragon jaw and piglin ears
                // (DragonHeadModel / PiglinHeadModel use double-precision Math).
                let (animating, count) = (scene.anim)(pos).skull;
                let t = count as f32 + if animating { scene.partial } else { 0.0 };
                let anim = move |name: &str, p: &mut [f32; 9]| match name {
                    "jaw" => p[3] = (f64::from(t * PI * 0.2).sin() + 1.0) as f32 * 0.2,
                    "left_ear" => {
                        p[5] = -((f64::from(t * PI * 0.2 * 1.2).cos() + 2.5) as f32) * 0.2;
                    }
                    "right_ear" => p[5] = (f64::from(t * PI * 0.2).cos() + 2.5) as f32 * 0.2,
                    _ => {}
                };
                let start = out.len();
                draw_part(model, "root", m, &anim, paint, out);
                // `SkullBlockRenderer.resolveSkullRenderType`: a head with a profile takes
                // the player skin's `entityTranslucent` render type.
                if has_profile {
                    mark_oit(&mut out[start..]);
                }
            }
            Kind::Bell => {
                let (Some(model), Some(paint)) = (
                    shapes.models.get("bell"),
                    paint(
                        shapes.texture("bell", "entity/bell/bell_body", scene.sprites),
                        0xFFFFFF,
                        packed,
                    ),
                ) else {
                    return;
                };
                // BellModel.setupAnim(State(ticks + partial, shakeDirection)).
                let a = (scene.anim)(pos);
                let ticks = a.bell_ticks as f32 + scene.partial;
                let (mut x_rot, mut z_rot) = (0.0, 0.0);
                if let Some(dir) = a.bell_shake {
                    let base_rot = (ticks / PI).msin() / (4.0 + ticks / 3.0);
                    match dir {
                        "north" => x_rot = -base_rot,
                        "south" => x_rot = base_rot,
                        "east" => z_rot = -base_rot,
                        "west" => z_rot = base_rot,
                        _ => {}
                    }
                }
                let shake = move |name: &str, p: &mut [f32; 9]| {
                    if name == "bell_body" {
                        p[3] = x_rot;
                        p[5] = z_rot;
                    }
                };
                draw_part(model, "root", base, &shake, paint, out);
            }
            Kind::DecoratedPot { y_rot } => {
                let (Some(base_model), Some(sides)) = (
                    shapes.models.get("decorated_pot_base"),
                    shapes.models.get("decorated_pot_sides"),
                ) else {
                    return;
                };
                let a = (scene.anim)(pos);
                let mut m = base
                    * around(
                        Mat4::from_rotation_y((180.0 - y_rot).to_radians()),
                        Vec3::splat(0.5),
                    );
                // DecoratedPotRenderer.submit: the wobble tilts around the base centre.
                let pivot = Vec3::new(0.5, 0.0, 0.5);
                if let Some((positive, progress)) = a.wobble
                    && (0.0..=1.0).contains(&progress)
                {
                    if positive {
                        let delta = progress * (PI * 2.0);
                        let tilt_x = -1.5 * (delta.mcos() + 0.5) * (delta / 2.0).msin();
                        m *= around(Mat4::from_rotation_x(tilt_x * 0.015_625), pivot);
                        let tilt_z = delta.msin();
                        m *= around(Mat4::from_rotation_z(tilt_z * 0.015_625), pivot);
                    } else {
                        let turn = (-progress * 3.0 * PI).msin() * 0.125;
                        let decay = 1.0 - progress;
                        m *= around(Mat4::from_rotation_y(turn * decay), pivot);
                    }
                }
                let first = out.len();
                let pot_base = "entity/decorated_pot/decorated_pot_base";
                let pot_base = shapes.texture("decorated_pot_base", pot_base, scene.sprites);
                if let Some(paint) = paint(pot_base, 0xFFFFFF, packed) {
                    draw_part(base_model, "root", m, &none, paint, out);
                }
                // PotDecorations (back, left, right, front); items without a pattern use the blank
                // side (a `.jem`'s texture, if any).
                let blank = "entity/decorated_pot/decorated_pot_side";
                let blank = shapes.texture("decorated_pot_sides", blank, scene.sprites);
                for (side, item) in ["back", "left", "right", "front"].iter().zip(&a.sherds) {
                    let texture = item
                        .as_ref()
                        .and_then(|i| self.pot_patterns.get(i))
                        .map_or(blank, String::as_str);
                    if let (Some(part), Some(paint)) =
                        (sides.child(side), paint(texture, 0xFFFFFF, packed))
                    {
                        draw_part(part, side, m, &none, paint, out);
                    }
                }
                // `DecoratedPotRenderer` submits every part with `entitySolid`, which culls
                // back faces: the flat `top` and `bottom` planes show one side each (#15322).
                for vertex in &mut out[first..] {
                    vertex.normal = cull_back(vertex.normal);
                }
            }
            Kind::EndPortal => {
                // TheEndPortalBlockEntity.shouldRenderFace keeps the two Y faces.
                portal_cube(
                    end_portal_transform(base),
                    &[Direction::Down, Direction::Up],
                    END_PORTAL_LAYER,
                    out,
                );
            }
            Kind::EndGateway { state } => {
                let anim = (scene.anim)(pos);
                let b = gateway_beam(anim.gateway, scene.partial, scene.max_y, scene.game_time);
                if b.height > 0
                    && let Some(s) = sprite("entity/end_portal/end_gateway_beam")
                {
                    beam(
                        base,
                        BeamShape {
                            scale: b.scale,
                            time: b.animation_time,
                            start: -b.height,
                            height: b.height * 2,
                            color: b.color,
                            solid_radius: 0.15,
                            glow_radius: 0.175,
                        },
                        s,
                        out,
                    );
                }
                // AbstractEndPortalRenderer.extractRenderState.
                let faces = self.gateway_faces(scene.world, BlockStateId(*state), pos);
                portal_cube(base, &faces, END_GATEWAY_LAYER, out);
            }
            Kind::Conduit => {
                // HDR output: the conduit shines, not its crumbling overlay.
                let start = out.len();
                let shine = |out: &mut Vec<Vertex>| {
                    if !crumbling {
                        for v in &mut out[start..] {
                            v.layer |= u32::from(crate::mesher::BRIGHT) << 16;
                        }
                    }
                };
                let (ticks, active, hunting, raw_rotation) = (scene.anim)(pos).conduit;
                // ConduitRenderer.extractRenderState.
                let rotation = (raw_rotation + if active { scene.partial } else { 0.0 }) * -0.0375;
                let tex = |key: &str, name: &str| {
                    paint(shapes.texture(key, name, scene.sprites), 0xFFFFFF, packed)
                };
                if !active {
                    let (Some(model), Some(paint)) = (
                        shapes.models.get("conduit_shell"),
                        tex("conduit_shell", "entity/conduit/base"),
                    ) else {
                        return;
                    };
                    let m = base
                        * Mat4::from_translation(Vec3::splat(0.5))
                        * Mat4::from_rotation_y(rotation.to_radians());
                    draw_part(model, "root", m, &none, paint, out);
                    shine(out);
                    return;
                }
                let anim_time = ticks as f32 + scene.partial;
                let phase = ticks / 66 % 3;
                let degrees = rotation * (180.0 / PI);
                let hh = (anim_time * 0.1).msin() / 2.0 + 0.5;
                let hh = hh * hh + hh;
                let lift = Vec3::new(0.5, 0.3 + hh * 0.2, 0.5);
                if let (Some(model), Some(paint)) = (
                    shapes.models.get("conduit_cage"),
                    tex("conduit_cage", "entity/conduit/cage"),
                ) {
                    let axis = Vec3::new(0.5, 1.0, 0.5).normalize();
                    let m = base
                        * Mat4::from_translation(lift)
                        * Mat4::from_quat(Quat::from_axis_angle(axis, degrees * (PI / 180.0)));
                    draw_part(model, "root", m, &none, paint, out);
                }
                // The crumbling overlay covers the shell and the cage only.
                if crumbling {
                    return;
                }
                let wind = if phase == 1 {
                    "entity/conduit/wind_vertical"
                } else {
                    "entity/conduit/wind"
                };
                if let (Some(model), Some(paint)) =
                    (shapes.models.get("conduit_wind"), tex("conduit_wind", wind))
                {
                    let turn = match phase {
                        1 => Mat4::from_rotation_x(PI / 2.0),
                        2 => Mat4::from_rotation_z(PI / 2.0),
                        _ => Mat4::IDENTITY,
                    };
                    let center = base * Mat4::from_translation(Vec3::splat(0.5));
                    draw_part(model, "root", center * turn, &none, paint, out);
                    let inner = center
                        * Mat4::from_scale(Vec3::splat(0.875))
                        * Mat4::from_quat(Quat::from_euler(glam::EulerRot::XYZ, PI, 0.0, PI));
                    draw_part(model, "root", inner, &none, paint, out);
                }
                let eye = if hunting {
                    "entity/conduit/open_eye"
                } else {
                    "entity/conduit/closed_eye"
                };
                if let (Some(model), Some(paint)) =
                    (shapes.models.get("conduit_eye"), tex("conduit_eye", eye))
                {
                    let m = base
                        * Mat4::from_translation(lift)
                        * Mat4::from_scale(Vec3::splat(0.5))
                        * Mat4::from_quat(scene.orientation)
                        * Mat4::from_quat(Quat::from_rotation_z(PI) * Quat::from_rotation_y(PI))
                        * Mat4::from_scale(Vec3::splat(1.333_333_4));
                    draw_part(model, "root", m, &none, paint, out);
                }
                shine(out);
            }
            Kind::EnchantingTable => {
                let book = "entity/enchantment/enchanting_table_book";
                let (Some(model), Some(paint)) = (
                    shapes.models.get("book"),
                    paint(
                        shapes.texture("book", book, scene.sprites),
                        0xFFFFFF,
                        packed,
                    ),
                ) else {
                    return;
                };
                // EnchantTableRenderer.extractRenderState and submit.
                let b = (scene.anim)(pos).book.render(scene.partial);
                let m = base
                    * Mat4::from_translation(Vec3::new(0.5, 0.75, 0.5))
                    * Mat4::from_translation(Vec3::new(
                        0.0,
                        0.1 + (b.time * 0.1).msin() * 0.01,
                        0.0,
                    ))
                    * Mat4::from_rotation_y(-b.y_rot)
                    * Mat4::from_rotation_z(80f32.to_radians());
                let (openness, ff1, ff2) = (b.openness, b.page_flip1, b.page_flip2);
                draw_part(model, "root", m, &book_pose(openness, ff1, ff2), paint, out);
            }
            Kind::Lectern { y_rot } => {
                // Its own `.jem`'s book, else the enchanting table's.
                let key = if shapes.models.contains_key("lectern_book") {
                    "lectern_book"
                } else {
                    "book"
                };
                let book = "entity/enchantment/enchanting_table_book";
                let (Some(model), Some(paint)) = (
                    shapes.models.get(key),
                    paint(shapes.texture(key, book, scene.sprites), 0xFFFFFF, packed),
                ) else {
                    return;
                };
                let m = base
                    * Mat4::from_translation(Vec3::new(0.5, 1.0625, 0.5))
                    * Mat4::from_rotation_y((-y_rot).to_radians())
                    * Mat4::from_rotation_z(67.5f32.to_radians())
                    * Mat4::from_translation(Vec3::new(0.0, -0.125, 0.0));
                // LecternRenderer.BOOK_STATE = forAnimation(0, 0.1, 0.9, 1.2).
                draw_part(
                    model,
                    "root",
                    m,
                    &book_pose(1.25 * 1.2, 0.1, 0.9),
                    paint,
                    out,
                );
            }
            Kind::CopperGolem {
                texture,
                pose,
                facing,
            } => {
                let key = match *pose {
                    "running" => "copper_golem_running",
                    "sitting" => "copper_golem_sitting",
                    "star" => "copper_golem_star",
                    _ => "copper_golem",
                };
                let (Some(model), Some(paint)) =
                    (shapes.models.get(key), paint(texture, 0xFFFFFF, packed))
                else {
                    return;
                };
                let m = base
                    * Mat4::from_translation(Vec3::new(0.5, 0.0, 0.5))
                    * Mat4::from_rotation_y((-y_rot(opposite(facing))).to_radians());
                // CopperGolemStatueModel.setupAnim: root.y = 0, root.zRot = PI.
                let statue = |name: &str, p: &mut [f32; 9]| {
                    if name == "root" {
                        p[1] = 0.0;
                        p[5] = PI;
                    }
                };
                draw_part(model, "root", m, &statue, paint, out);
            }
        }
    }
    fn banner_parts<'a>(
        shapes: &'a BlockEntityShapes,
        kind: &Kind,
        base: Mat4,
    ) -> Option<(
        &'a ModelPart,
        &'a ModelPart,
        Mat4,
        &'static str,
        &'static str,
    )> {
        let Kind::Banner { wall, angle, .. } = kind else {
            return None;
        };
        let (main_key, flag_key) = if *wall {
            ("wall_banner", "wall_banner_flag")
        } else {
            ("standing_banner", "standing_banner_flag")
        };
        let (main, flag) = (shapes.models.get(main_key)?, shapes.models.get(flag_key)?);
        let transform = base
            * Mat4::from_translation(Vec3::new(0.5, 0.0, 0.5))
            * Mat4::from_rotation_y((-angle).to_radians())
            * Mat4::from_scale(Vec3::new(2.0 / 3.0, -2.0 / 3.0, -2.0 / 3.0));
        Some((main, flag, transform, main_key, flag_key))
    }
    fn render_banner_pole(
        &self,
        shapes: &BlockEntityShapes,
        scene: &Scene,
        kind: &Kind,
        base: Mat4,
        packed: u8,
        lights: (Vec3, Vec3),
        out: &mut Vec<Vertex>,
    ) {
        let Some((main, _, transform, main_key, _)) = Self::banner_parts(shapes, kind, base) else {
            return;
        };
        let texture = shapes.texture(main_key, "entity/banner/banner_base", scene.sprites);
        let Some(sprite) = scene.sprites.get(texture).copied() else {
            return;
        };
        let paint = Paint {
            sprite,
            tint: 0xFFFFFF,
            light: vertex_light(packed),
            lights,
            glow: scene
                .emissive
                .overlay(texture)
                .and_then(|name| scene.sprites.get(name).copied()),
        };
        let none = |_: &str, _: &mut [f32; 9]| {};
        draw_part(main, "root", transform, &none, paint, out);
    }
    fn render_banner(
        &self,
        shapes: &BlockEntityShapes,
        scene: &Scene,
        pos: [i32; 3],
        kind: &Kind,
        base: Mat4,
        packed: u8,
        lights: (Vec3, Vec3),
        crumbling: bool,
        skip_pole: bool,
        out: &mut Vec<Vertex>,
    ) {
        let Kind::Banner { color, .. } = kind else {
            return;
        };
        let Some((main, flag, transform, main_key, flag_key)) =
            Self::banner_parts(shapes, kind, base)
        else {
            return;
        };
        let phase = ((i64::from(pos[0]) * 7
            + i64::from(pos[1]) * 9
            + i64::from(pos[2]) * 13
            + scene.game_time)
            .rem_euclid(100) as f32
            + scene.partial)
            / 100.0;
        let wave = move |name: &str, p: &mut [f32; 9]| {
            if name == "flag" {
                p[3] = (-0.0125 + 0.01 * (2.0 * PI * phase).mcos()) * PI;
            }
        };
        let paint = |texture: &str, tint: u32| {
            let sprite = if crumbling {
                Some(Rect {
                    u0: 0.0,
                    v0: 0.0,
                    u1: 1.0,
                    v1: 1.0,
                    w: 16,
                    h: 16,
                })
            } else {
                scene.sprites.get(texture).copied()
            };
            sprite.map(|sprite| Paint {
                sprite,
                tint,
                light: vertex_light(packed),
                lights,
                glow: (!crumbling)
                    .then(|| {
                        scene
                            .emissive
                            .overlay(texture)
                            .and_then(|name| scene.sprites.get(name).copied())
                    })
                    .flatten(),
            })
        };
        let banner_base = "entity/banner/banner_base";
        let main_texture = shapes.texture(main_key, banner_base, scene.sprites);
        let flag_texture = shapes.texture(flag_key, banner_base, scene.sprites);
        if !skip_pole && let Some(paint) = paint(main_texture, 0xFFFFFF) {
            let none = |_: &str, _: &mut [f32; 9]| {};
            draw_part(main, "root", transform, &none, paint, out);
        }
        if let Some(paint) = paint(flag_texture, 0xFFFFFF) {
            draw_part(flag, "root", transform, &wave, paint, out);
        }
        if crumbling {
            return;
        }
        if let Some(paint) = paint("entity/banner/base", *color) {
            draw_part(flag, "root", transform, &wave, paint, out);
        }
        for (texture, tint) in (scene.banner)(pos).iter().take(16) {
            if let Some(paint) = paint(texture, *tint) {
                draw_part(flag, "root", transform, &wave, paint, out);
            }
        }
    }
}

/// `BeaconRenderer.submit`: for each beam section (ARGB colour, height) the
/// rotating solid beam and its translucent glow, the last section 2048
/// blocks tall. `origin` is the beacon block's corner relative to the camera,
/// `time` the animation time (game time mod 40 plus partial tick) and `scale`
/// the radius scale.
pub fn beacon_beam(
    origin: Vec3,
    sections: &[(u32, i32)],
    time: f32,
    scale: f32,
    s: Rect,
    out: &mut Vec<Vertex>,
) {
    let base = Mat4::from_translation(origin);
    let mut start = 0i32;
    for (i, &(color, height)) in sections.iter().enumerate() {
        let height = if i == sections.len() - 1 {
            2048
        } else {
            height
        };
        let shape = BeamShape {
            scale: 1.0,
            time,
            start,
            height,
            color,
            solid_radius: 0.2 * scale,
            glow_radius: 0.25 * scale,
        };
        beam(base, shape, s, out);
        start += height;
    }
}
/// The arguments of `BeaconRenderer.submitBeaconBeam`.
pub struct BeamShape {
    /// Scales the v range (End gateways shrink and grow their beam with it).
    pub scale: f32,
    /// Animation time: game time mod 40 plus the partial tick.
    pub time: f32,
    pub start: i32,
    pub height: i32,
    /// RGB.
    pub color: u32,
    pub solid_radius: f32,
    pub glow_radius: f32,
}
/// `BeaconRenderer.submitBeaconBeam` under `base` (the block's corner): the
/// rotating solid beam and its translucent glow. The sprite's v range rides
/// in the light bytes (the entity shader wraps v for layer 6).
pub fn beam(base: Mat4, b: BeamShape, s: Rect, out: &mut Vec<Vertex>) {
    let q = |v: f32| (v * 65535.0).round().clamp(0.0, 65535.0) as u32;
    let wrap = q(s.v0) | q(s.v1 - s.v0) << 16;
    let color = b.color;
    let end = b.start + b.height;
    let scroll = if b.height < 0 { b.time } else { -b.time };
    let v_off = frac(scroll * 0.2 - (scroll * 0.1).floor());
    let abgr =
        |a: u32| a << 24 | (color & 255) << 16 | (color >> 8 & 255) << 8 | (color >> 16 & 255);
    // Solid beam, rotated with time.
    let r = b.solid_radius;
    let rot = glam::Mat3::from_rotation_y((b.time * 2.25 - 45.0).to_radians());
    let corners = [
        rot * Vec3::new(0.0, 0.0, r),
        rot * Vec3::new(r, 0.0, 0.0),
        rot * Vec3::new(-r, 0.0, 0.0),
        rot * Vec3::new(0.0, 0.0, -r),
    ];
    let v2 = -1.0 + v_off;
    let v1 = b.height as f32 * b.scale * (0.5 / r) + v2;
    let part = BeamPart {
        base,
        start: b.start,
        end,
        s,
        wrap,
    };
    part.emit(out, corners, [v1, v2], abgr(255));
    // Glow, translucent.
    let g = b.glow_radius;
    let corners = [
        Vec3::new(-g, 0.0, -g),
        Vec3::new(g, 0.0, -g),
        Vec3::new(-g, 0.0, g),
        Vec3::new(g, 0.0, g),
    ];
    let v1 = b.height as f32 * b.scale + v2;
    part.emit(out, corners, [v1, v2], abgr(32));
}
struct BeamPart {
    base: Mat4,
    start: i32,
    end: i32,
    s: Rect,
    wrap: u32,
}
impl BeamPart {
    /// `BeaconRenderer.renderPart`: four quads between the corners (wn, en, ws, es).
    fn emit(
        &self,
        out: &mut Vec<Vertex>,
        [wn, en, ws, es]: [Vec3; 4],
        [v1, v2]: [f32; 2],
        color: u32,
    ) {
        let s = self.s;
        for (a, b) in [(wn, en), (es, ws), (en, es), (ws, wn)] {
            let at = |c: Vec3, y: i32| {
                self.base
                    .transform_point3(Vec3::new(0.5, 0.0, 0.5) + c + Vec3::new(0.0, y as f32, 0.0))
            };
            for (p, uv) in [
                (at(a, self.end), [s.u1, v1]),
                (at(a, self.start), [s.u1, v2]),
                (at(b, self.start), [s.u0, v2]),
                (at(b, self.end), [s.u0, v1]),
            ] {
                out.push(Vertex {
                    // The beacon beam render types keep the default back-face culling: seen
                    // from inside a beam, its walls must not show.
                    normal: CULL_BACK,
                    pos: p.to_array(),
                    uv,
                    layer: 6,
                    color,
                    light: self.wrap,

                    glint_uv: [0.0, 0.0],
                });
            }
        }
    }
}

/// `EndGatewayRenderState`'s beam fields (zero when there is no beam).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct GatewayBeam {
    pub height: i32,
    pub scale: f32,
    pub color: u32,
    pub animation_time: f32,
}

/// `TheEndGatewayRenderer.extractRenderState` from the block entity's age and
/// teleport cooldown, at `partial`, for a level whose top is `max_y`.
pub fn gateway_beam(
    (age, cooldown): (i64, i32),
    partial: f32,
    max_y: i32,
    game_time: i64,
) -> GatewayBeam {
    let spawning = age < 200;
    if !spawning && cooldown <= 0 {
        return GatewayBeam::default();
    }
    let percent = if spawning {
        ((age as f32 + partial) / 200.0).clamp(0.0, 1.0)
    } else {
        1.0 - ((cooldown as f32 - partial) / 40.0).clamp(0.0, 1.0)
    };
    let distance = if spawning { f64::from(max_y) } else { 50.0 };
    let scale = trig::sin(f64::from(percent * PI));
    GatewayBeam {
        height: (f64::from(scale) * distance).floor() as i32,
        scale,
        // DyeColor.MAGENTA / PURPLE getTextureDiffuseColor.
        color: if spawning { 0xFFC7_4EBD } else { 0xFF89_32B8 },
        animation_time: game_time.rem_euclid(40) as f32 + partial,
    }
}

/// Entity-shader layers for `rendertype_end_portal`: end portals draw 15
/// layers of `end_portal.png` over `end_sky.png`, End gateways 16.
pub const END_PORTAL_LAYER: u32 = 9;
pub const END_GATEWAY_LAYER: u32 = 10;
/// `TheEndPortalRenderer.TRANSFORMATION`: the slab from y=6/16 to y=12/16.
fn end_portal_transform(base: Mat4) -> Mat4 {
    base * Mat4::from_translation(Vec3::new(0.0, 0.375, 0.0))
        * Mat4::from_scale(Vec3::new(1.0, 0.375, 1.0))
}

/// `AbstractEndPortalRenderer.FACES`: the unit cube's corners for each face
/// (`Direction` order) in `FaceInfo` vertex order.
#[rustfmt::skip]
const PORTAL_FACES: [[[f32; 3]; 4]; 6] = [
    [[0.0, 0.0, 1.0], [0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [1.0, 0.0, 1.0]],
    [[0.0, 1.0, 0.0], [0.0, 1.0, 1.0], [1.0, 1.0, 1.0], [1.0, 1.0, 0.0]],
    [[1.0, 1.0, 0.0], [1.0, 0.0, 0.0], [0.0, 0.0, 0.0], [0.0, 1.0, 0.0]],
    [[0.0, 1.0, 1.0], [0.0, 0.0, 1.0], [1.0, 0.0, 1.0], [1.0, 1.0, 1.0]],
    [[0.0, 1.0, 0.0], [0.0, 0.0, 0.0], [0.0, 0.0, 1.0], [0.0, 1.0, 1.0]],
    [[1.0, 1.0, 1.0], [1.0, 0.0, 1.0], [1.0, 0.0, 0.0], [1.0, 1.0, 0.0]],
];
/// `AbstractEndPortalRenderer.submitCube`: outward-facing quads with projected
/// textures. `rendertype_end_portal` culls back faces.
fn portal_cube(m: Mat4, faces: &[Direction], layer: u32, out: &mut Vec<Vertex>) {
    for &d in faces {
        for c in PORTAL_FACES[d as usize] {
            out.push(Vertex {
                normal: CULL_BACK,
                pos: m.transform_point3(Vec3::from(c)).to_array(),
                uv: [0.0; 2],
                layer,
                color: 0,
                light: 0,
                glint_uv: [0.0, 0.0],
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::assets::Assets;
    use horizon_core::nbt::Tag;

    /// The scene a sign-text test renders with: no camera rotation, no ticked
    /// state, one frame, a flat world and the test's glyph atlas.
    macro_rules! sign_scene {
        ($world:expr, $sprites:expr, $glyph:expr) => {
            Scene {
                camera: DVec3::ZERO,
                spyglass_outline: false,
                orientation: Quat::IDENTITY,
                anim: &|_| BlockAnim::default(),
                texts: None,
                partial: 0.0,
                game_time: 0,
                max_y: 320,
                world: $world,
                sprites: $sprites,
                emissive: &Default::default(),
                translucent_sprites: &HashSet::new(),
                atlas_revision: 1,
                nether: false,
                lid: &|_| 0.0,
                sign: &|_| None,
                banner: &|_| Vec::new(),
                skull: &|_| None,
                glyph: $glyph,
                glyphs: 0,
                font: None,
                dynamic_visible: None,
            }
        };
    }
    #[test]
    #[ignore = "daily"]
    fn entity_block_particles_and_breaking_use_exported_models() -> Result<()> {
        use crate::{models::catalog::StateModels, sprites::Sprites};
        use {
            horizon_core::nbt::Tag,
            horizon_world::{DATA_VERSION, chunk::BlockState},
        };
        let root = std::path::PathBuf::from(
            std::env::var_os("HORIZON_TEST_RESOURCES").expect("HORIZON_TEST_RESOURCES"),
        );
        let names = [
            "white_banner",
            "white_wall_banner",
            "chest",
            "trapped_chest",
            "ender_chest",
            "copper_chest",
        ];
        let mut facts: std::collections::BTreeMap<String, Value> =
            serde_json::from_slice(&std::fs::read(root.join("model-states.json"))?)?;
        let states = names.map(|name| {
            let name = format!("minecraft:{name}");
            let mut first = facts[&name]["states"][0].clone();
            if first.get("type").is_some() {
                first["type"] = serde_json::json!("single");
            }
            facts.get_mut(&name).unwrap()["states"] = serde_json::json!([first.clone()]);
            BlockState {
                name,
                properties: serde_json::from_value(first).unwrap(),
            }
            .to_nbt()
        });
        let registry = BlockRegistry::from_nbt(&Tag::compound([
            ("DataVersion", Tag::Int(DATA_VERSION)),
            ("states", Tag::List(states.into())),
            (
                "defaults",
                Tag::compound(names.iter().enumerate().map(|(id, name)| {
                    (
                        horizon_core::nbt::JavaString::from(format!("minecraft:{name}").as_str()),
                        Tag::Int(id as i32),
                    )
                })),
            ),
        ]))?;
        let mut sprites = Sprites::default();
        let catalog = StateModels::from_facts(
            &horizon_assets::resource_source::ResourceSource::directory(root.to_path_buf()),
            &registry,
            &names,
            &mut sprites,
            &facts,
        )?;
        for (id, name) in names.iter().enumerate() {
            let models = catalog.collect(
                BlockStateId(id as u32),
                horizon_core::position::BlockPos::default(),
            )?;
            assert!(models.iter().all(|(_, model)| model.faces.is_empty()));
            let particle = match *name {
                "ender_chest" => "minecraft:block/obsidian",
                "copper_chest" => "minecraft:block/copper_block",
                _ => "minecraft:block/oak_planks",
            };
            assert_eq!(models[0].1.particle, Some(sprites.layers[particle]));
        }
        let all: Value = serde_json::from_slice(&std::fs::read(root.join("entity-models.json"))?)?;
        let renderer = BlockEntityRenderer::new(
            MODELS
                .iter()
                .filter_map(|(key, layer)| all.get(*layer).map(|v| (*key, ModelPart::parse(v))))
                .collect(),
            &registry,
        );
        let world = World::new(BlockStateId(0), 1);
        let base_sprites = [
            "entity/banner/banner_base",
            "entity/chest/normal",
            "entity/chest/trapped",
            "entity/chest/ender",
            "entity/chest/copper",
        ]
        .into_iter()
        .map(|name| {
            (
                name.to_owned(),
                Rect {
                    u0: 0.25,
                    v0: 0.125,
                    u1: 0.375,
                    v1: 0.25,
                    w: 16,
                    h: 16,
                },
            )
        })
        .collect();
        let cache_open = std::cell::Cell::new(0.0);
        let cache_lid = |_| cache_open.get();
        let mut scene = Scene {
            camera: DVec3::ZERO,
            spyglass_outline: false,
            orientation: Quat::IDENTITY,
            anim: &|_| BlockAnim::default(),
            texts: None,
            partial: 0.5,
            game_time: 0,
            max_y: 320,
            world: &world,
            sprites: &base_sprites,
            emissive: &Default::default(),
            translucent_sprites: &HashSet::new(),
            atlas_revision: 1,
            nether: false,
            lid: &|_| 0.0,
            sign: &|_| None,
            banner: &|_| Vec::new(),
            skull: &|_| None,
            glyph: &|_| Glyph::default(),
            glyphs: 0,
            font: None,
            dynamic_visible: None,
        };
        // Compare the cached world path with the original model renderer,
        // including atlas replacement, current light and animated fallback.
        scene.lid = &cache_lid;
        for nether in [false, true] {
            scene.nether = nether;
            for part in [ChestPart::Single, ChestPart::Left, ChestPart::Right] {
                for y_rot in [0.0, 90.0, 180.0, 270.0] {
                    let kind = Kind::Chest {
                        block: "chest".into(),
                        texture: "entity/chest/normal",
                        part,
                        y_rot,
                        double_with: None,
                    };
                    for (open, packed) in [(0.0, 0xF0), (0.0, 0x7F), (0.5, 0x7F)] {
                        cache_open.set(open);
                        let base = Mat4::from_translation(Vec3::new(3.25, -8.5, 12.75));
                        let mut cached = Vec::new();
                        let mut original = Vec::new();
                        for (use_cache, out) in [(true, &mut cached), (false, &mut original)] {
                            renderer.render_one(
                                &scene,
                                [0; 3],
                                &kind,
                                base,
                                packed,
                                diffuse_lights(nether),
                                false,
                                use_cache,
                                out,
                            );
                        }
                        assert!(!cached.is_empty());
                        assert_eq!(cached.len(), original.len());
                        for (a, b) in cached.iter().zip(&original) {
                            assert!(
                                (Vec3::from_array(a.pos) - Vec3::from_array(b.pos)).length() < 3e-6
                            );
                            assert_eq!(a.uv, b.uv);
                            assert_eq!(a.color, b.color);
                            assert_eq!(a.light, b.light);
                            assert_eq!(a.normal, b.normal);
                            assert_eq!(a.layer, b.layer);
                        }
                    }
                }
            }
        }
        scene.nether = false;
        scene.lid = &|_| 0.0;
        for state in 0..names.len() as u32 {
            let mut base = Vec::new();
            renderer.render_block(&scene, [0; 3], state, Mat4::IDENTITY, 0xff, &mut base);
            let mut cracks = Vec::new();
            renderer.render_breaking(&scene, [0; 3], state, Default::default(), &mut cracks);
            assert!(!cracks.is_empty());
            assert_eq!(
                base.iter().map(|v| v.pos).collect::<Vec<_>>(),
                cracks.iter().map(|v| v.pos).collect::<Vec<_>>()
            );
            assert!(cracks.iter().all(|v| v.layer == 11
                && v.color == u32::MAX
                && v.uv.iter().all(|u| u.is_finite())));
            scene.game_time = 20;
            if state >= 2 {
                scene.lid = &|_| 1.0;
            }
            let mut animated = Vec::new();
            renderer.render_breaking(&scene, [0; 3], state, Default::default(), &mut animated);
            assert!(cracks.iter().zip(&animated).any(|(a, b)| a.pos != b.pos));
            scene.game_time = 0;
            scene.lid = &|_| 0.0;
        }
        Ok(())
    }

    #[test]
    fn classifies_vanilla_block_names() {
        let props = |pairs: &'static [(&'static str, &'static str)]| {
            move |k: &str| {
                pairs
                    .iter()
                    .find(|(a, _)| *a == k)
                    .map(|(_, v)| (*v).to_owned())
            }
        };
        let k = classify(
            "minecraft:light_gray_shulker_box",
            &props(&[("facing", "up")]),
        );
        assert!(
            matches!(k, Kind::Shulker { ref texture, .. } if texture == "entity/shulker/shulker_light_gray")
        );
        let k = classify("minecraft:gray_wall_banner", &props(&[("facing", "west")]));
        assert!(matches!(k, Kind::Banner { color: 0x474F52, wall: true, angle } if angle == 90.0));
        let k = classify(
            "minecraft:wither_skeleton_wall_skull",
            &props(&[("facing", "north")]),
        );
        assert!(matches!(
            k,
            Kind::Skull {
                kind: SkullType::WitherSkeleton,
                wall: Some("north"),
                ..
            }
        ));
        let k = classify("minecraft:piglin_head", &props(&[("rotation", "4")]));
        assert!(matches!(
            k,
            Kind::Skull {
                kind: SkullType::Piglin,
                wall: None,
                segment: 4
            }
        ));
        let k = classify(
            "minecraft:chest",
            &props(&[("facing", "north"), ("type", "left")]),
        );
        // A north-facing left half connects to the east (clockwise).
        assert!(matches!(
            k,
            Kind::Chest {
                part: ChestPart::Left,
                double_with: Some([1, 0, 0]),
                texture: "entity/chest/normal_left",
                ..
            }
        ));
        let k = classify(
            "minecraft:waxed_oxidized_copper_chest",
            &props(&[("facing", "south"), ("type", "single")]),
        );
        assert!(matches!(
            k,
            Kind::Chest {
                texture: "entity/chest/copper_oxidized",
                ..
            }
        ));
        assert!(matches!(
            classify("minecraft:lectern", &props(&[("has_book", "false")])),
            Kind::None
        ));
        assert!(matches!(
            classify("minecraft:furnace", &props(&[])),
            Kind::None
        ));
    }
    #[test]
    fn mix_light_matches_shader() {
        let lights = diffuse_lights(false);
        // Straight up: both lights contribute.
        let up = diffuse(Vec3::Y, lights);
        let expected = ((lights.0.y + lights.1.y) * 0.6 + 0.4).min(1.0);
        assert!((up - expected).abs() < 1e-6);
        // Straight down: ambient only.
        assert!((diffuse(-Vec3::Y, lights) - 0.4).abs() < 1e-6);
    }
    /// A face's colour carries its tint alone and its normal carries the
    /// shading: the entity shader applies `minecraft_mix_light` from it, as a
    /// shader pack's lighting does, so a baked shade would be applied twice.
    #[test]
    fn a_face_keeps_its_tint_and_normal_for_the_shader_to_shade() {
        let quad = |y: f32, z0: f32, z1: f32| {
            [
                [0.0, y, z0, 0.0, 0.0],
                [0.0, y, z1, 0.0, 1.0],
                [16.0, y, z1, 1.0, 1.0],
                [16.0, y, z0, 1.0, 0.0],
            ]
        };
        // Opposite windings: the first faces up, the second down.
        let part = ModelPart {
            pose: [0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 1.0, 1.0, 1.0],
            polygons: vec![quad(0.0, 0.0, 16.0), quad(16.0, 16.0, 0.0)],
            children: vec![],
        };
        let mut out = Vec::new();
        draw_part(
            &part,
            "root",
            Mat4::IDENTITY,
            &|_, _| {},
            Paint {
                sprite: Rect {
                    u0: 0.0,
                    v0: 0.0,
                    u1: 1.0,
                    v1: 1.0,
                    w: 16,
                    h: 16,
                },
                tint: 0x123456,
                light: 0,
                lights: diffuse_lights(false),
                glow: None,
            },
            &mut out,
        );
        assert_eq!(out.len(), 8);
        // The same tint on both faces: no directional shade baked in (`pack_color`
        // stores the tint in the vertex colour's BGR byte order).
        let tint = pack_color(0x12_3456, 255, 1.0);
        assert!(out.iter().all(|v| v.color == tint));
        let (up, down) = (&out[0], &out[4]);
        assert_eq!(up.normal, [0, 127, 0, 127]);
        assert_eq!(down.normal, [0, -127, 0, 127]);
        // The shader still gets the difference the old baked colours held.
        let lights = diffuse_lights(false);
        let up_normal = Vec3::new(0.0, f32::from(up.normal[1]) / 127.0, 0.0);
        let down_normal = Vec3::new(0.0, f32::from(down.normal[1]) / 127.0, 0.0);
        assert!(diffuse(up_normal, lights) > diffuse(down_normal, lights));
    }
    /// Lights the entity shader does not know (an item preview's
    /// `Lighting.Entry`) stay baked into the colour, and `normal.w` 0 tells
    /// the shader to keep it: `game/item_draw` passes those for block-entity
    /// items in inventories and hands.
    #[test]
    fn lights_other_than_the_levels_stay_baked() {
        let part = ModelPart {
            pose: [0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 1.0, 1.0, 1.0],
            polygons: vec![[
                [0.0, 0.0, 0.0, 0.0, 0.0],
                [0.0, 0.0, 16.0, 0.0, 1.0],
                [16.0, 0.0, 16.0, 1.0, 1.0],
                [16.0, 0.0, 0.0, 1.0, 0.0],
            ]],
            children: vec![],
        };
        let lights = (Vec3::X, Vec3::Z);
        let mut out = Vec::new();
        draw_part(
            &part,
            "root",
            Mat4::IDENTITY,
            &|_, _| {},
            Paint {
                sprite: Rect {
                    u0: 0.0,
                    v0: 0.0,
                    u1: 1.0,
                    v1: 1.0,
                    w: 16,
                    h: 16,
                },
                tint: 0x12_3456,
                light: 0,
                lights,
                glow: None,
            },
            &mut out,
        );
        let baked = pack_color(0x12_3456, 255, diffuse(Vec3::Y, lights));
        assert!(out.iter().all(|v| v.color == baked));
        assert!(out.iter().all(|v| v.normal == [0; 4]));
        assert_ne!(baked, pack_color(0x12_3456, 255, 1.0));
    }
    #[test]
    fn part_poses_compose_like_model_part() {
        let part = ModelPart {
            pose: [16.0, 0.0, 0.0, 0.0, 0.0, 0.0, 1.0, 1.0, 1.0],
            polygons: vec![[
                [0.0, 0.0, 0.0, 0.0, 0.0],
                [16.0, 0.0, 0.0, 1.0, 0.0],
                [16.0, 0.0, 16.0, 1.0, 1.0],
                [0.0, 0.0, 16.0, 0.0, 1.0],
            ]],
            children: vec![],
        };
        let mut out = Vec::new();
        let rect = Rect {
            u0: 0.0,
            v0: 0.0,
            u1: 0.5,
            v1: 0.5,
            w: 1,
            h: 1,
        };
        draw_part(
            &part,
            "root",
            Mat4::IDENTITY,
            &|_, _| {},
            Paint {
                sprite: rect,
                tint: 0xFFFFFF,
                light: 0,
                lights: diffuse_lights(false),
                glow: None,
            },
            &mut out,
        );
        assert_eq!(out.len(), 4);
        assert_eq!(out[1].pos, [2.0, 0.0, 0.0]);
        assert_eq!(out[2].uv, [0.5, 0.5]);
    }

    /// An OptiFine emissive overlay draws each polygon again with its own sprite at full
    /// brightness, shaded alike.
    #[test]
    fn a_glow_draws_the_part_again_at_full_brightness() {
        let part = ModelPart {
            pose: [0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 1.0, 1.0, 1.0],
            polygons: vec![[
                [0.0, 0.0, 0.0, 0.0, 0.0],
                [16.0, 0.0, 0.0, 1.0, 0.0],
                [16.0, 0.0, 16.0, 1.0, 1.0],
                [0.0, 0.0, 16.0, 0.0, 1.0],
            ]],
            children: vec![],
        };
        let rect = |u0, v0| Rect {
            u0,
            v0,
            u1: u0 + 0.5,
            v1: v0 + 0.5,
            w: 1,
            h: 1,
        };
        let mut out = Vec::new();
        let light = vertex_light(0x52);
        draw_part(
            &part,
            "root",
            Mat4::IDENTITY,
            &|_, _| {},
            Paint {
                sprite: rect(0.0, 0.0),
                tint: 0xFFFFFF,
                light,
                lights: diffuse_lights(false),
                glow: Some(rect(0.5, 0.5)),
            },
            &mut out,
        );
        assert_eq!(out.len(), 8);
        let (base, glow) = out.split_at(4);
        assert!(base.iter().all(|v| v.light == light));
        assert!(glow.iter().all(|v| v.light == 240 | (240 << 8)));
        assert_eq!(glow[2].uv, [1.0, 1.0]);
        assert_eq!(base[2].uv, [0.5, 0.5]);
        for (b, g) in base.iter().zip(glow) {
            assert_eq!((b.pos, b.color), (g.pos, g.color));
        }
    }

    /// TextFeatureRenderer.renderText: an outlined call's text is drawn over
    /// its outline (Font.DisplayMode.POLYGON_OFFSET), never level with it,
    /// and plain text stays on the sign's plane.
    #[test]
    fn outlined_sign_text_sits_in_front_of_its_outline() {
        let world = World::new(BlockStateId(0), 1);
        let sprites = HashMap::new();
        let glyph = |_: char| {
            let rect = Rect {
                u0: 0.0,
                v0: 0.0,
                u1: 0.0625,
                v1: 0.0625,
                w: 8,
                h: 8,
            };
            Glyph {
                rect: Some(rect),
                right: 8.0,
                bottom: 8.0,
                advance: 6.0,
                ..Glyph::default()
            }
        };
        let scene = sign_scene!(&world, &sprites, &glyph);
        let mut call = TextCall {
            matrix: Mat4::IDENTITY,
            x: 0.0,
            y: 0.0,
            text: "Hi".into(),
            style: Style::default(),
            color: 0xFFFF_FF00,
            outline: 0xFF33_3300,
            light: 240 | 240 << 8,
            tier: 0,
        };
        let mut out = Vec::new();
        draw_text(&scene, &call, &mut out);
        // Eight outline copies, then the text, four corners a glyph.
        assert_eq!(out.len(), 9 * 2 * 4);
        let (outline, text) = out.split_at(8 * 2 * 4);
        let front = outline.iter().map(|v| v.pos[2]).fold(f32::MIN, f32::max);
        assert!(
            text.iter().all(|v| v.pos[2] > front),
            "text z {:?} not in front of the outline at {front}",
            text.iter().map(|v| v.pos[2]).collect::<Vec<_>>()
        );
        call.outline = 0;
        out.clear();
        draw_text(&scene, &call, &mut out);
        assert_eq!(out.len(), 2 * 4);
        assert!(out.iter().all(|v| v.pos[2] == 0.0));
    }

    /// BakedSheetGlyph draws a glyph over its own box from the pen
    /// (x + left .. x + right, y + up .. y + down), not a fixed 8x8 cell. With
    /// Force Unicode Font a Latin letter is an 8x16 Unifont glyph at half
    /// scale: 4 units wide and 8 tall, advancing 5 (#8699).
    #[test]
    fn sign_text_draws_each_glyph_over_its_own_box() {
        let world = World::new(BlockStateId(0), 1);
        let sprites = HashMap::new();
        let glyph = |_: char| Glyph {
            rect: Some(Rect {
                u0: 0.0,
                v0: 0.0,
                u1: 0.0625,
                v1: 0.125,
                w: 8,
                h: 16,
            }),
            left: 0.0,
            top: 0.0,
            right: 4.0,
            bottom: 8.0,
            advance: 5.0,
            offset: 0.5,
        };
        let scene = sign_scene!(&world, &sprites, &glyph);
        let call = TextCall {
            matrix: Mat4::IDENTITY,
            x: 10.0,
            y: 2.0,
            text: "ab".into(),
            style: Style::default(),
            color: 0xFF00_0000,
            outline: 0,
            light: 240 | 240 << 8,
            tier: 0,
        };
        let mut out = Vec::new();
        draw_text(&scene, &call, &mut out);
        let boxes: Vec<_> = out
            .chunks(4)
            .map(|q| {
                let xs = q.iter().map(|v| v.pos[0]);
                let ys = q.iter().map(|v| v.pos[1]);
                [
                    xs.clone().fold(f32::MAX, f32::min),
                    xs.fold(f32::MIN, f32::max),
                    ys.clone().fold(f32::MAX, f32::min),
                    ys.fold(f32::MIN, f32::max),
                ]
            })
            .collect();
        assert_eq!(boxes, [[10.0, 14.0, 2.0, 10.0], [15.0, 19.0, 2.0, 10.0]]);
    }

    #[test]
    fn styled_sign_quads_follow_vanilla_glyph_and_effect_bounds() {
        let white = Rect {
            u0: 0.0,
            v0: 0.0,
            u1: 0.1,
            v1: 0.1,
            w: 1,
            h: 1,
        };
        let glyph = |c| Glyph {
            rect: (c != ' ').then_some(white),
            left: 0.0,
            right: 4.0,
            top: 0.0,
            bottom: 8.0,
            advance: 5.0,
            offset: 0.5,
        };
        let mut call = TextCall {
            matrix: Mat4::IDENTITY,
            x: 0.0,
            y: 0.0,
            text: "A ".into(),
            color: 0xff123456,
            outline: 0,
            light: 240,
            tier: crate::mesher::LOW,
            style: Style {
                bold: Some(true),
                italic: Some(true),
                underlined: Some(true),
                strikethrough: Some(true),
                ..Default::default()
            },
        };
        let mut out = Vec::new();
        push_text(&glyph, Some(white), &call.run(), &mut out);
        // BakedSheetGlyph: bold expands by 0.1, italic shears by 1 - y/4,
        // the second bold glyph is 0.5 along and 0.001 in front (Unihex).
        assert_eq!(out.len(), 24);
        for (got, expected) in out[0].pos.iter().zip([-1.1, 8.1, 0.0]) {
            assert!((got - expected).abs() < 1e-6);
        }
        assert!((out[4].pos[0] - out[0].pos[0] - 0.5).abs() < 1e-6);
        assert_eq!(out[4].pos[2], 0.001);
        assert_eq!(out[8].pos, [-1.0, 4.5, 0.01]);
        assert_eq!(out[12].pos, [-1.0, 9.0, 0.01]);
        assert_eq!(out[21].pos, [11.0, 9.0, 0.01]); // underline crosses the space
        assert!(out.iter().all(|v| v.color == 0xff563412 && v.light == 240));
        call.outline = 0xff010203;
        out.clear();
        push_text(&glyph, Some(white), &call.run(), &mut out);
        // Eight outlines contain glyphs only; effects appear once, in front.
        assert_eq!(out.len(), 8 * 8 + 24);
        assert!((out[0].pos[0] - -1.6).abs() < 1e-6);
        assert!(out[64..].iter().all(|v| v.pos[2] >= TEXT_OVER_OUTLINE));
        // The glow tier reaches bold copies, outlines and decoration quads.
        assert!(out.iter().all(|v| v.layer >> 16 == 1));
        call.tier = 0;
        out.clear();
        push_text(&glyph, Some(white), &call.run(), &mut out);
        assert!(out.iter().all(|v| v.layer >> 16 == 0));
    }

    #[test]
    fn styled_sign_clipping_counts_bold_width_and_preserves_resets() {
        let line = Text::legacy("§lAB§r東Z");
        let advance = |_: char, s: &Style| 5.0 + if s.is_bold() { 0.5 } else { 0.0 };
        let shown = first_line(&line, 16.0, &advance);
        assert_eq!(shown.plain(), "AB東");
        assert_eq!(
            shown.chars().map(|(_, s)| s.is_bold()).collect::<Vec<_>>(),
            [true, true, false]
        );
    }

    /// The front text calls of a sign whose every glyph advances 6.
    fn front_calls(data: &SignData, near: bool) -> Vec<(String, f32, f32, u32, u32)> {
        let world = World::new(BlockStateId(0), 1);
        let sprites = HashMap::new();
        let glyph = |_: char| Glyph {
            advance: 6.0,
            ..Glyph::default()
        };
        let scene = sign_scene!(&world, &sprites, &glyph);
        sign_text_calls(&scene, data, &data.front, Mat4::IDENTITY, 0, near)
            .into_iter()
            .map(|c| (c.text, c.x, c.y, c.color, c.outline))
            .collect()
    }
    fn sign_with(lines: [Tag; 4]) -> SignData {
        let mut data = SignData::default();
        data.decode(&Tag::compound([(
            "front_text",
            Tag::compound([("messages", Tag::List(lines.to_vec()))]),
        )]));
        data
    }
    fn colored(text: &str, color: &str) -> Tag {
        Tag::compound([
            ("text", Tag::String(text.into())),
            ("color", Tag::String(color.into())),
        ])
    }

    /// `Font.StringRenderOutput`: a glyph takes its style's colour and the
    /// sign's dark text colour only when the style has none (#9783). A line
    /// of two colours is two calls, the second where the first ends, the
    /// whole line centred.
    #[test]
    fn sign_text_takes_each_lines_own_colors() {
        let mut two = colored("ab", "red");
        let Tag::Compound(parts) = &mut two else {
            unreachable!()
        };
        parts.insert("extra".into(), Tag::List(vec![colored("cd", "blue")]));
        let data = sign_with([
            Tag::String("plain".into()),
            colored("Online", "green"),
            two,
            Tag::String("".into()),
        ]);
        // Black dye: the dark text colour is black. Sign lines are 10 apart
        // from 20 above the middle.
        assert_eq!(
            front_calls(&data, false),
            [
                ("plain".to_owned(), -15.0, -20.0, 0xFF00_0000, 0),
                ("Online".to_owned(), -18.0, -10.0, 0xFF55_FF55, 0),
                ("ab".to_owned(), -12.0, 0.0, 0xFFFF_5555, 0),
                ("cd".to_owned(), 0.0, 0.0, 0xFF55_55FF, 0),
                (String::new(), 0.0, 10.0, 0xFF00_0000, 0),
            ]
        );
    }

    /// A glowing sign's own colour still wins over its dye, and the outline
    /// stays the dye's dark colour. `§` codes in a line colour it too, and
    /// `§r` goes back to the sign's colour.
    #[test]
    fn glowing_sign_text_keeps_its_outline_under_a_lines_own_colors() {
        let mut data = sign_with([
            Tag::String("plain".into()),
            colored("Online", "green"),
            Tag::String("§cRed§rX".into()),
            Tag::String("".into()),
        ]);
        data.front.color = 14;
        data.front.glowing = true;
        let (red, outline) = (0xFFFF_0000, 0xFF66_0000);
        assert_eq!(
            front_calls(&data, true),
            [
                ("plain".to_owned(), -15.0, -20.0, red, outline),
                ("Online".to_owned(), -18.0, -10.0, 0xFF55_FF55, outline),
                ("Red".to_owned(), -12.0, 0.0, 0xFFFF_5555, outline),
                ("X".to_owned(), 6.0, 0.0, red, outline),
                (String::new(), 0.0, 10.0, red, outline),
            ]
        );
    }

    /// The text that fits the sign is drawn, in the colour it had.
    #[test]
    fn a_long_colored_line_is_cut_where_it_stops_fitting() {
        // 90 wide: fifteen glyphs of 6.
        let data = sign_with([
            colored("abcdefghijklmnopqrst", "gold"),
            Tag::String("".into()),
            Tag::String("".into()),
            Tag::String("".into()),
        ]);
        assert_eq!(
            front_calls(&data, false)[0],
            ("abcdefghijklmno".to_owned(), -45.0, -20.0, 0xFFFF_AA00, 0)
        );
    }

    #[test]
    fn cached_sign_text_matches_and_follows_changes() {
        let renderer = BlockEntityRenderer {
            vanilla: Default::default(),
            shapes: Default::default(),
            kinds: vec![
                Kind::Sign {
                    hanging: false,
                    wall: false,
                    angle: 180.0,
                },
                Kind::Sign {
                    hanging: true,
                    wall: true,
                    angle: 90.0,
                },
            ],
            pot_patterns: HashMap::new(),
            visibility: None,
            sign_texts: Mutex::default(),
            static_geometry: Mutex::default(),
            sign_cache_enabled: AtomicBool::new(false),
            mod_registry: RwLock::default(),
            has_dynamic_mods: AtomicBool::new(false),
        };
        let world = World::new(BlockStateId(0), 1);
        let sprites = HashMap::new();
        let text = |line: &str, glowing| SignText {
            lines: [line.into(), "two".into(), String::new(), "four".into()],
            color: 3,
            glowing,
            ..Default::default()
        };
        let first_text = SignData {
            front: text("one", false),
            ..Default::default()
        };
        let changed = SignData {
            front: text("changed", false),
            ..Default::default()
        };
        let glowing = SignData {
            back: text("glow", true),
            ..changed.clone()
        };
        let wide = std::cell::Cell::new(6.0);
        let glyph_reads = std::cell::Cell::new(0);
        let glyph = |c: char| {
            glyph_reads.set(glyph_reads.get() + 1);
            let u = f32::from(c as u8 % 16) / 16.0;
            let rect = Rect {
                u0: u,
                v0: 0.0,
                u1: u + 0.0625,
                v1: 0.0625,
                w: 8,
                h: 8,
            };
            Glyph {
                rect: (c != ' ').then_some(rect),
                right: 8.0,
                bottom: 8.0,
                advance: wide.get(),
                ..Glyph::default()
            }
        };
        let (first_sign, changed_sign, glowing_sign) = (
            |_| Some(&first_text),
            |_| Some(&changed),
            |_| Some(&glowing),
        );
        let mut scene = Scene {
            camera: DVec3::new(3.25, 70.5, -4.75),
            spyglass_outline: false,
            orientation: Quat::IDENTITY,
            anim: &|_| BlockAnim::default(),
            texts: None,
            partial: 0.0,
            game_time: 0,
            max_y: 320,
            world: &world,
            sprites: &sprites,
            emissive: &Default::default(),
            translucent_sprites: &HashSet::new(),
            atlas_revision: 1,
            nether: false,
            lid: &|_| 0.0,
            sign: &first_sign,
            banner: &|_| Vec::new(),
            skull: &|_| None,
            glyph: &glyph,
            glyphs: 0,
            font: None,
            dynamic_visible: None,
        };
        let check = |scene: &Scene, pos: [i32; 3], state: u32| {
            let mut cached = Vec::new();
            renderer.render(scene, [(pos, state)].iter(), &mut cached);
            let corner = DVec3::new(f64::from(pos[0]), f64::from(pos[1]), f64::from(pos[2]));
            let mut original = Vec::new();
            renderer.render_one(
                scene,
                pos,
                renderer.kind(state),
                Mat4::from_translation((corner - scene.camera).as_vec3()),
                world.light(pos[0], pos[1], pos[2]),
                diffuse_lights(false),
                false,
                true,
                &mut original,
            );
            assert!(!cached.is_empty());
            assert_eq!(cached.len(), original.len());
            for (a, b) in cached.iter().zip(&original) {
                assert!((Vec3::from_array(a.pos) - Vec3::from_array(b.pos)).length() < 1e-5);
                assert_eq!((a.uv, a.color, a.light), (b.uv, b.color, b.light));
            }
            cached.len()
        };
        let (pos, other) = ([1, 70, 2], [-3, 64, 9]);
        let first = check(&scene, pos, 0);
        // The camera moves: the same text, moved.
        scene.camera.x += 0.5;
        check(&scene, pos, 0);
        // New text, glowing text near and far, another state, other glyphs.
        scene.sign = &changed_sign;
        assert_ne!(check(&scene, pos, 0), first);
        scene.sign = &glowing_sign;
        check(&scene, pos, 0);
        scene.camera.z -= 20.0;
        check(&scene, pos, 0);
        check(&scene, pos, 1);
        check(&scene, other, 1);
        wide.set(5.0);
        scene.glyphs = 1;
        check(&scene, pos, 1);
        // With the same game time and data, plain text reuses its vertices,
        // but obfuscated text must ask the font for fresh glyphs each frame.
        let mut vertices = Vec::new();
        let reads = glyph_reads.get();
        renderer.render(&scene, [(pos, 1)].iter(), &mut vertices);
        assert_eq!(glyph_reads.get(), reads);
        let animated = SignData {
            front: text("§kSecret", false),
            ..Default::default()
        };
        let animated_sign = |_| Some(&animated);
        scene.sign = &animated_sign;
        renderer.render(&scene, [(pos, 0)].iter(), &mut vertices);
        let reads = glyph_reads.get();
        renderer.render(&scene, [(pos, 0)].iter(), &mut vertices);
        assert!(glyph_reads.get() > reads);
        scene.sign = &first_sign;
        // Signs out of view for a while are dropped.
        scene.game_time = 2 * SIGN_TEXT_KEEP;
        check(&scene, pos, 0);
        assert_eq!(renderer.sign_texts.lock().unwrap().signs.len(), 1);
    }
    #[test]
    fn first_line_wraps_on_bytes_without_splitting_a_char() {
        let advance = |c: char, _: &Style| if c == ' ' { 4.0 } else { 6.0 };
        assert_eq!(
            first_line(&Text::literal("ab cd ef"), 13.0, &advance).plain(),
            "ab"
        );
        assert_eq!(
            first_line(&Text::literal("abcdef"), 13.0, &advance).plain(),
            "ab"
        );
        assert_eq!(
            first_line(&Text::literal("\u{6771}"), 3.0, &advance).plain(),
            "\u{6771}"
        );
        assert_eq!(
            first_line(&Text::literal("ab\ncd"), 100.0, &advance).plain(),
            "ab"
        );
    }
    /// `rendertype_end_portal` culls back faces, and `AbstractEndPortalRenderer`
    /// submits the unit cube's two Y faces. Both are wound outward, so of each
    /// face only the side looking at the camera draws: the portal shows one
    /// surface from above and one from below, never both at once.
    /// `RenderPipelines.BEACON_BEAM_OPAQUE` / `_TRANSLUCENT` keep the default
    /// back-face culling, so a camera inside a beam sees no wall of it.
    #[test]
    fn beacon_beam_faces_cull_their_backs() {
        let rect = Rect {
            u0: 0.0,
            v0: 0.0,
            u1: 1.0,
            v1: 1.0,
            w: 16,
            h: 16,
        };
        let mut out = Vec::new();
        beacon_beam(Vec3::ZERO, &[(0xFFFFFF, 4)], 0.0, 1.0, rect, &mut out);
        assert_eq!(out.len(), 32, "solid and glow, four quads each");
        assert!(out.iter().all(|v| v.normal == CULL_BACK));
    }
    #[test]
    fn the_end_portal_cube_is_one_sided() {
        let mut out = Vec::new();
        portal_cube(
            Mat4::IDENTITY,
            &[Direction::Down, Direction::Up],
            END_PORTAL_LAYER,
            &mut out,
        );
        // `TheEndPortalBlockEntity.shouldRenderFace` keeps the Y faces only.
        assert_eq!(out.len(), 8, "the cube submits both Y faces");
        assert!(
            out.iter().all(|v| v.normal == CULL_BACK),
            "rendertype_end_portal culls back faces"
        );
        // Each face is wound outward, so the shader's `!front` discard keeps the
        // camera-facing side of it and drops the other.
        let facing = |quad: &[Vertex]| {
            let p = |i: usize| Vec3::from(quad[i].pos);
            (p(1) - p(0)).cross(p(2) - p(0))
        };
        assert!(facing(&out[..4]).y < 0.0, "the Down face looks down");
        assert!(facing(&out[4..]).y > 0.0, "the Up face looks up");
    }

    /// `DecoratedPotRenderer` submits every part with `RenderTypes.entitySolid`,
    /// whose pipeline culls back faces. The pot's `top` and `bottom` are flat
    /// boxes, so without that cull both sides of each plane are drawn and they
    /// z-fight: the pot renders wrong.
    #[test]
    fn the_decorated_pot_culls_its_back_faces() {
        let root = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../.local/horizon-client")
            .join(horizon_core::VANILLA_VERSION);
        if !root.join("entity-models.json").exists() {
            return;
        }
        let assets = Assets::load(&root).unwrap();
        let registry = assets.registry;
        let defaults = horizon_world::item_defaults::read(&root).unwrap();
        let renderer = BlockEntityRenderer::load(
            &horizon_assets::resource_source::ResourceRoot::directory(root.to_path_buf()),
            registry,
            &defaults,
        )
        .unwrap();
        let state = registry.default_state("minecraft:decorated_pot").unwrap();
        let sprites: HashMap<String, Rect> = [
            "entity/decorated_pot/decorated_pot_base",
            "entity/decorated_pot/decorated_pot_side",
        ]
        .into_iter()
        .map(|name| {
            (
                name.to_owned(),
                Rect {
                    u0: 0.25,
                    v0: 0.125,
                    u1: 0.375,
                    v1: 0.25,
                    w: 16,
                    h: 16,
                },
            )
        })
        .collect();
        let world = World::new(BlockStateId(0), 1);
        let scene = Scene {
            camera: DVec3::ZERO,
            spyglass_outline: false,
            orientation: Quat::IDENTITY,
            anim: &|_| BlockAnim::default(),
            texts: None,
            partial: 0.5,
            game_time: 0,
            max_y: 320,
            world: &world,
            sprites: &sprites,
            emissive: &Default::default(),
            translucent_sprites: &HashSet::new(),
            atlas_revision: 1,
            nether: false,
            lid: &|_| 0.0,
            sign: &|_| None,
            banner: &|_| Vec::new(),
            skull: &|_| None,
            glyph: &|_| Glyph::default(),
            glyphs: 0,
            font: None,
            dynamic_visible: None,
        };
        let mut verts = Vec::new();
        renderer.render_block(&scene, [0; 3], state.0, Mat4::IDENTITY, 0xff, &mut verts);
        // Vanilla submits 28 quads for a plain pot, and the cull keeps them all.
        assert_eq!(
            verts.len() / 4,
            28,
            "the pot submits all of vanilla's quads"
        );
        // A part the shader shades keeps its normal (#15322): `w` alone says cull.
        assert!(
            verts
                .iter()
                .all(|v| v.normal[3] == crate::mesher::SHADED_CULL_W && v.normal[..3] != [0; 3]),
            "entitySolid culls the pot's back faces and shades it by its normals"
        );
    }

    #[test]
    fn a_chest_jem_reshapes_the_closed_chest_and_paints_its_texture() {
        use crate::block_entity_cem::tests::{BOX, chest, pack};
        let vanilla = Arc::new(BlockEntityShapes::new(
            HashMap::from([("chest", chest())]),
            HashMap::new(),
        ));
        let renderer = BlockEntityRenderer {
            shapes: RwLock::new(vanilla.clone()),
            vanilla,
            kinds: Vec::new(),
            pot_patterns: HashMap::new(),
            visibility: None,
            sign_texts: Mutex::default(),
            static_geometry: Mutex::default(),
            sign_cache_enabled: AtomicBool::new(false),
            mod_registry: RwLock::default(),
            has_dynamic_mods: AtomicBool::new(false),
        };
        // No block entity's `.jem` (a mob's only): vanilla's shapes, not a copy.
        let empty = pack("render-none", &[("optifine/cem/zombie.jem", "{}".into())]);
        assert!(Arc::ptr_eq(
            &renderer.shapes_for(&horizon_assets::resource_source::ResourceSource::directory(
                empty.to_path_buf()
            )),
            &renderer.vanilla
        ));
        let root = pack(
            "render-chest",
            &[(
                "optifine/cem/chest.jem",
                format!(
                    r#"{{"texture": "textures/entity/chest/fancy.png",
                        "models": [{{"part": "lid", {BOX}}}]}}"#
                ),
            )],
        );
        renderer.set_shapes(renderer.shapes_for(
            &horizon_assets::resource_source::ResourceSource::directory(root.to_path_buf()),
        ));
        let _ = std::fs::remove_dir_all(&root);
        let _ = std::fs::remove_dir_all(&empty);
        let rect = |u0: f32| Rect {
            u0,
            v0: 0.0,
            u1: u0 + 0.2,
            v1: 0.2,
            w: 16,
            h: 16,
        };
        let sprites: HashMap<String, Rect> = [
            ("entity/chest/normal", rect(0.0)),
            ("entity/chest/ender", rect(0.2)),
            ("entity/chest/fancy", rect(0.4)),
            ("entity/chest/copper", rect(0.6)),
        ]
        .map(|(name, r)| (name.to_owned(), r))
        .into();
        let world = World::new(BlockStateId(0), 1);
        let scene = Scene {
            camera: DVec3::ZERO,
            spyglass_outline: false,
            orientation: Quat::IDENTITY,
            anim: &|_| BlockAnim::default(),
            texts: None,
            partial: 0.0,
            game_time: 0,
            max_y: 320,
            world: &world,
            sprites: &sprites,
            emissive: &Default::default(),
            translucent_sprites: &HashSet::new(),
            atlas_revision: 1,
            nether: false,
            lid: &|_| 0.0,
            sign: &|_| None,
            banner: &|_| Vec::new(),
            skull: &|_| None,
            glyph: &|_| Glyph::default(),
            glyphs: 0,
            font: None,
            dynamic_visible: None,
        };
        // A closed single chest of `block` drawn by `renderer`: positions and UVs.
        let draw = |renderer: &BlockEntityRenderer, block: &str, texture: &'static str| {
            let kind = Kind::Chest {
                block: block.into(),
                texture,
                part: ChestPart::Single,
                y_rot: 0.0,
                double_with: None,
            };
            let mut out = Vec::new();
            renderer.render_one(
                &scene,
                [0; 3],
                &kind,
                Mat4::IDENTITY,
                0xF0,
                diffuse_lights(false),
                false,
                true,
                &mut out,
            );
            out.iter().map(|v| (v.pos, v.uv)).collect::<Vec<_>>()
        };
        // The chest's three faces become the bottom's, the lock's and the custom lid's six, in
        // the `.jem`'s texture. Ender and copper chests have no file of their own: vanilla's
        // three faces in their own textures. (Trapped chests: `block_entity_cem`'s tests; their
        // texture turns festive in late December.)
        for (block, texture, u0, faces) in [
            ("chest", "entity/chest/normal", 0.4, 8),
            ("ender_chest", "entity/chest/ender", 0.2, 3),
            ("copper_chest", "entity/chest/copper", 0.6, 3),
        ] {
            let out = draw(&renderer, block, texture);
            assert_eq!(out.len(), faces * 4, "{block}");
            assert!(
                out.iter().all(|(_, uv)| (u0..=u0 + 0.2).contains(&uv[0])),
                "{block}"
            );
        }
        // A copper chest draws exactly what it draws without any pack.
        let plain = BlockEntityRenderer {
            shapes: RwLock::new(renderer.vanilla.clone()),
            vanilla: renderer.vanilla.clone(),
            kinds: Vec::new(),
            pot_patterns: HashMap::new(),
            visibility: None,
            sign_texts: Mutex::default(),
            static_geometry: Mutex::default(),
            sign_cache_enabled: AtomicBool::new(false),
            mod_registry: RwLock::default(),
            has_dynamic_mods: AtomicBool::new(false),
        };
        assert_eq!(
            draw(&renderer, "copper_chest", "entity/chest/copper"),
            draw(&plain, "copper_chest", "entity/chest/copper")
        );
        // The atlas has no such texture: vanilla's.
        let shapes = renderer.shapes();
        assert_eq!(
            shapes.texture("chest", "entity/chest/normal", &HashMap::new()),
            "entity/chest/normal"
        );
    }

    fn test_mod_registry() -> (BlockRegistry, [BlockStateId; 4]) {
        use horizon_core::nbt::{Compound, JavaString, Tag};
        let state = |name: &str, props: &[(&str, &str)]| {
            let mut map = Compound::new();
            map.insert(JavaString::from("id"), Tag::String(name.into()));
            if !props.is_empty() {
                let mut p = Compound::new();
                for (k, v) in props {
                    p.insert(JavaString::from(*k), Tag::String((*v).into()));
                }
                map.insert(JavaString::from("properties"), Tag::Compound(p));
            }
            Tag::Compound(map)
        };
        let states = [
            state("minecraft:air", &[]),
            state("waystones:andesite_waystone", &[("facing", "west")]),
            state("waystones:diamond_sharestone", &[("facing", "north")]),
            state("ec_ad:lushsaur_egg", &[("hatch", "2")]),
        ];
        let defaults = [
            ("minecraft:air", 0),
            ("waystones:andesite_waystone", 1),
            ("waystones:diamond_sharestone", 2),
            ("ec_ad:lushsaur_egg", 3),
        ];
        let reg = BlockRegistry::from_nbt(&Tag::compound([
            ("DataVersion", Tag::Int(horizon_world::DATA_VERSION)),
            ("states", Tag::List(states.into())),
            (
                "defaults",
                Tag::compound(defaults.into_iter().map(|(n, id)| (n, Tag::Int(id)))),
            ),
        ]))
        .unwrap();
        (
            reg,
            [
                BlockStateId(0),
                BlockStateId(1),
                BlockStateId(2),
                BlockStateId(3),
            ],
        )
    }

    fn test_glyph(c: char) -> Glyph {
        let u = f32::from(c as u8 % 16) / 16.0;
        let rect = Rect {
            u0: u,
            v0: 0.0,
            u1: u + 0.0625,
            v1: 0.0625,
            w: 8,
            h: 8,
        };
        Glyph {
            rect: (c != ' ').then_some(rect),
            right: 6.0,
            bottom: 8.0,
            advance: if c == ' ' { 4.0 } else { 6.0 },
            ..Glyph::default()
        }
    }

    #[test]
    fn mod_ber_registry_dispatches_by_block_id_suffix_and_entity_id() {
        use crate::chunk::block_entity::ModBlockEntityFields;
        use horizon_core::nbt::Tag;
        use std::sync::atomic::AtomicUsize;

        struct RecordingBer {
            tag: &'static str,
            hits: Arc<AtomicUsize>,
            seen_prop: Arc<Mutex<Option<String>>>,
            seen_nbt: Arc<Mutex<Option<i32>>>,
        }
        impl ModBlockEntityRenderer for RecordingBer {
            fn render(&self, ctx: &mut ModBerContext<'_, '_, '_>) {
                self.hits.fetch_add(1, Ordering::Relaxed);
                *self.seen_prop.lock().unwrap() = ctx
                    .property("facing")
                    .or_else(|| ctx.property("hatch"))
                    .map(str::to_owned);
                *self.seen_nbt.lock().unwrap() = ctx
                    .nbt
                    .and_then(|n| n.get(&horizon_core::nbt::JavaString::from("charge")))
                    .and_then(|t| match t {
                        Tag::Int(v) => Some(*v),
                        _ => None,
                    });
                let _ = self.tag;
                ctx.emit_quad(
                    "mod:rune",
                    [
                        [0.0, 0.0, 0.0],
                        [0.0, 1.0, 0.0],
                        [1.0, 1.0, 0.0],
                        [1.0, 0.0, 0.0],
                    ],
                    [[0.0, 0.0], [0.0, 1.0], [1.0, 1.0], [1.0, 0.0]],
                    0xFFFF_FFFF,
                    true,
                    0,
                    false,
                );
            }
        }

        let (reg, [air, waystone, sharestone, egg]) = test_mod_registry();
        let renderer = BlockEntityRenderer::default();
        assert!(!renderer.renders(air.0));
        assert!(!renderer.renders(waystone.0));

        let ws_hits = Arc::new(AtomicUsize::new(0));
        let ws_prop = Arc::new(Mutex::new(None));
        let ss_hits = Arc::new(AtomicUsize::new(0));
        let egg_hits = Arc::new(AtomicUsize::new(0));
        let egg_nbt = Arc::new(Mutex::new(None));

        renderer.register_mod_renderer(
            ModBerMatcher::BlockSuffix("_waystone".into()),
            Arc::new(RecordingBer {
                tag: "waystone",
                hits: ws_hits.clone(),
                seen_prop: ws_prop.clone(),
                seen_nbt: Arc::new(Mutex::new(None)),
            }),
            Some(&reg),
        );
        renderer.register_mod_renderer(
            ModBerMatcher::BlockId("waystones:diamond_sharestone".into()),
            Arc::new(RecordingBer {
                tag: "sharestone",
                hits: ss_hits.clone(),
                seen_prop: Arc::new(Mutex::new(None)),
                seen_nbt: Arc::new(Mutex::new(None)),
            }),
            Some(&reg),
        );
        renderer.register_mod_renderer(
            ModBerMatcher::BlockEntityId("ec_ad:lushsaur_egg".into()),
            Arc::new(RecordingBer {
                tag: "egg",
                hits: egg_hits.clone(),
                seen_prop: Arc::new(Mutex::new(None)),
                seen_nbt: egg_nbt.clone(),
            }),
            Some(&reg),
        );

        assert!(!renderer.renders(air.0));
        assert!(renderer.renders(waystone.0));
        assert!(renderer.renders(sharestone.0));
        // BlockEntityId matcher does not match by block state alone.
        assert!(!renderer.renders(egg.0));

        let mut world = World::new(air, 1);
        let mut fields = ModBlockEntityFields::default();
        fields.nbt.insert("charge".into(), Tag::Int(42));
        world.block_entities.insert(
            (1, 64, 1),
            BlockEntity::Mod(Box::new(ModBlockEntity::new(
                "ec_ad:lushsaur_egg".into(),
                fields,
            ))),
        );
        let sprites = HashMap::from([(
            "mod:rune".to_owned(),
            Rect {
                u0: 0.0,
                v0: 0.0,
                u1: 1.0,
                v1: 1.0,
                w: 16,
                h: 16,
            },
        )]);
        let mut scene = sign_scene!(&world, &sprites, &test_glyph);
        scene.camera = DVec3::new(1.0, 64.0, 1.0);

        let mut out = Vec::new();
        renderer.render_block(
            &scene,
            [0, 64, 0],
            waystone.0,
            Mat4::IDENTITY,
            0xFF,
            &mut out,
        );
        assert_eq!(ws_hits.load(Ordering::Relaxed), 1);
        assert_eq!(ws_prop.lock().unwrap().as_deref(), Some("west"));
        assert_eq!(out.len(), 4);

        let mut out2 = Vec::new();
        renderer.render(
            &scene,
            [([2, 64, 2], sharestone.0), ([1, 64, 1], egg.0)].iter(),
            &mut out2,
        );
        assert_eq!(ss_hits.load(Ordering::Relaxed), 1);
        assert_eq!(egg_hits.load(Ordering::Relaxed), 1);
        assert_eq!(*egg_nbt.lock().unwrap(), Some(42));
        assert_eq!(out2.len(), 8);
    }

    #[test]
    fn mod_ber_emits_full_bright_and_hdr_rune_box() {
        let world = World::new(BlockStateId(0), 1);
        let sprite = Rect {
            u0: 0.25,
            v0: 0.5,
            u1: 0.75,
            v1: 1.0,
            w: 128,
            h: 32,
        };
        let sprites = HashMap::from([("waystones:block/waystone_runes".to_owned(), sprite)]);
        let mut scene = sign_scene!(&world, &sprites, &test_glyph);
        scene.camera = DVec3::new(1.0, 64.0, 1.0);
        let renderer = BlockEntityRenderer::default();
        let mut out = Vec::new();
        let mut ctx = renderer.make_mod_context(
            &scene,
            [0, 64, 0],
            0,
            "waystones:andesite_waystone",
            &[],
            Mat4::IDENTITY,
            0x42,
            diffuse_lights(false),
            false,
            &mut out,
        );
        let face = Some(ModCubeFace {
            sprite: "waystones:block/waystone_runes",
            uv: [0.0, 0.0, 64.0, 16.0],
        });
        assert!(ctx.emit_texel_box(
            [1.0, 0.0, 1.0],
            [15.0, 16.0, 15.0],
            [128.0, 32.0],
            [None, None, face, face, None, None],
            0x169C9C,
            true,
            crate::mesher::LOW,
            true,
        ));
        assert_eq!(out.len(), 8);
        let expected_bgr = pack_color(0x169C9C, 255, 1.0);
        for v in &out {
            assert_eq!(v.light, FULL_BRIGHT);
            assert_eq!((v.layer >> 16) as u8, crate::mesher::LOW);
            assert_eq!(v.color, expected_bgr);
            assert!((sprite.u0..=sprite.u1).contains(&v.uv[0]));
            assert!((sprite.v0..=sprite.v1).contains(&v.uv[1]));
        }

        let mut dim_out = Vec::new();
        let mut dim_ctx = renderer.make_mod_context(
            &scene,
            [0, 64, 0],
            0,
            "waystones:andesite_waystone",
            &[],
            Mat4::IDENTITY,
            0x42,
            diffuse_lights(false),
            false,
            &mut dim_out,
        );
        assert!(dim_ctx.emit_texel_box(
            [1.0, 0.0, 1.0],
            [15.0, 16.0, 15.0],
            [128.0, 32.0],
            [None, None, face, None, None, None],
            0x444444,
            false,
            0,
            false,
        ));
        assert_eq!(dim_out.len(), 4);
        assert!(dim_out.iter().all(|v| v.light == vertex_light(0x42)));
        assert!(dim_out.iter().all(|v| v.layer == 0));
    }

    #[test]
    fn mod_ber_emits_block_model_json_through_texel_boxes() {
        let world = World::new(BlockStateId(0), 1);
        let sprites = HashMap::from([(
            "waystones:block/waystone_runes".to_owned(),
            Rect {
                u0: 0.0,
                v0: 0.0,
                u1: 1.0,
                v1: 1.0,
                w: 128,
                h: 32,
            },
        )]);
        let scene = sign_scene!(&world, &sprites, &test_glyph);
        let renderer = BlockEntityRenderer::default();
        let mut out = Vec::new();
        let mut emit = |json: &str, out: &mut Vec<Vertex>| {
            let mut ctx = renderer.make_mod_context(
                &scene,
                [0, 64, 0],
                0,
                "waystones:andesite_waystone",
                &[],
                Mat4::IDENTITY,
                0x42,
                diffuse_lights(false),
                false,
                out,
            );
            ctx.emit_block_model(json, 0xFFFFFF, true, 0, true)
        };
        let json = r##"{
            "texture_size": [128, 32],
            "textures": {"runes": "waystones:block/waystone_runes"},
            "elements": [{
                "from": [2.75, 12, 2.75], "to": [13.25, 21.5, 13.25],
                "faces": {"north": {"uv": [2.5, 3.5, 5, 13], "texture": "#runes"}}
            }]
        }"##;
        assert!(emit(json, &mut out));
        assert_eq!(out.len(), 4);
        assert!((out[0].uv[0] - 2.5 / 128.0).abs() < 1e-6);
        assert!((out[0].uv[1] - 3.5 / 32.0).abs() < 1e-6);
        // An element turned by a rotation is not drawn flat.
        out.clear();
        let rotated = json.replace(
            "\"from\"",
            "\"rotation\": {\"angle\": 45, \"axis\": \"y\"}, \"from\"",
        );
        assert!(!emit(&rotated, &mut out));
        // A face naming a texture the model does not define is skipped.
        assert!(!emit(&json.replace("#runes", "#missing"), &mut out));
    }

    #[test]
    fn mod_ber_emits_floating_bobbing_item_with_glint_and_submitter() {
        let world = World::new(BlockStateId(0), 1);
        let sprites = HashMap::from([(
            "waystones:item/warp_stone".to_owned(),
            Rect {
                u0: 0.0,
                v0: 0.0,
                u1: 0.5,
                v1: 0.5,
                w: 16,
                h: 16,
            },
        )]);
        let renderer = BlockEntityRenderer::default();
        let opts = ModItemOptions {
            sprite: "waystones:item/warp_stone",
            stack: None,
            offset: Vec3::new(0.5, 1.0, 0.5),
            rotation_deg: Vec3::ZERO,
            bob_amplitude: 0.025,
            bob_speed: 1.0 / 8.0,
            spin_deg_per_tick: 0.5,
            scale: Vec3::splat(0.5),
            tint: 0xFFFF_FFFF,
            full_bright: true,
            glint: Some(ModGlintOptions {
                millis: 1234.0,
                speed: 0.5,
                alpha: 0.75,
                scale: 0.5,
                translucent: false,
            }),
        };

        let mut scene0 = sign_scene!(&world, &sprites, &test_glyph);
        scene0.game_time = 0;
        let mut out0 = Vec::new();
        {
            let mut ctx0 = renderer.make_mod_context(
                &scene0,
                [0; 3],
                0,
                "waystones:sharestone",
                &[],
                Mat4::IDENTITY,
                0xF0,
                diffuse_lights(false),
                false,
                &mut out0,
            );
            assert!(ctx0.emit_item(&opts));
        }
        assert_eq!(out0.len(), 8);
        assert!(out0.iter().all(|v| v.layer == 7));
        assert!(out0.iter().any(|v| v.glint_uv != [0.0, 0.0]));

        let mut scene1 = sign_scene!(&world, &sprites, &test_glyph);
        scene1.game_time = 12;
        scene1.partial = 0.5;
        let mut out1 = Vec::new();
        {
            let mut ctx1 = renderer.make_mod_context(
                &scene1,
                [0; 3],
                0,
                "waystones:sharestone",
                &[],
                Mat4::IDENTITY,
                0xF0,
                diffuse_lights(false),
                false,
                &mut out1,
            );
            assert!(ctx1.emit_item(&opts));
        }
        assert_ne!(out0[0].pos, out1[0].pos);
        let avg_y0 = out0.iter().map(|v| v.pos[1]).sum::<f32>() / out0.len() as f32;
        let avg_y1 = out1.iter().map(|v| v.pos[1]).sum::<f32>() / out1.len() as f32;
        let expected_bob = ((12.5f32 / 8.0).sin()) * 0.025;
        assert!(((avg_y1 - avg_y0) - expected_bob).abs() < 1.0e-5);

        // Verify ModItemSubmitter bridge receives composed matrix and ItemStack.
        let captured = Arc::new(Mutex::new(None));
        let captured_clone = captured.clone();
        renderer.set_mod_item_submitter(Arc::new(move |_scene, stack, mat, light, glint, out| {
            *captured_clone.lock().unwrap() =
                Some((stack.item.clone(), mat, light, glint.is_some()));
            out.push(Vertex {
                pos: mat.w_axis.truncate().to_array(),
                uv: [0.0, 0.0],
                layer: 7,
                color: 0xFFFF_FFFF,
                light,
                normal: [0; 4],
                glint_uv: [0.0, 0.0],
            });
        }));
        let stack = horizon_items::items::ItemStack::new("waystones:warp_stone", 1);
        let mut sub_out = Vec::new();
        let mut sub_ctx = renderer.make_mod_context(
            &scene1,
            [0; 3],
            0,
            "waystones:sharestone",
            &[],
            Mat4::IDENTITY,
            0xF0,
            diffuse_lights(false),
            false,
            &mut sub_out,
        );
        let sub_opts = ModItemOptions {
            stack: Some(&stack),
            ..opts
        };
        assert!(sub_ctx.emit_item(&sub_opts));
        assert_eq!(sub_out.len(), 1);
        let (id, mat, light, has_glint) = captured.lock().unwrap().clone().unwrap();
        assert_eq!(&*id, "waystones:warp_stone");
        assert_eq!(light, FULL_BRIGHT);
        assert!(has_glint);
        assert!((mat.w_axis.y - (1.0 + expected_bob)).abs() < 1.0e-5);
    }

    #[test]
    fn mod_ber_emits_wrapped_fixed_and_billboarded_nameplates() {
        let world = World::new(BlockStateId(0), 1);
        let sprites = HashMap::new();
        let mut scene = sign_scene!(&world, &sprites, &test_glyph);
        let renderer = BlockEntityRenderer::default();

        let mut fixed_out = Vec::new();
        {
            let mut ctx = renderer.make_mod_context(
                &scene,
                [0; 3],
                0,
                "waystones:fleeting_memorial",
                &[],
                Mat4::IDENTITY,
                0x20,
                diffuse_lights(false),
                false,
                &mut fixed_out,
            );
            ctx.emit_world_text(
                &Text::literal("LongPlayerNameHere"),
                &ModTextOptions {
                    offset: Vec3::new(0.5, 0.55, 0.5),
                    orientation: ModTextOrientation::FixedYaw(90.0),
                    forward_offset: 1.0 / 16.0,
                    scale: 0.01,
                    max_width: 52.0,
                    line_height: 9.0,
                    color: 0xFF81_3C9E,
                    outline: 0,
                    full_bright: true,
                    tier: crate::mesher::LOW,
                    background: None,
                },
            );
        }
        assert!(!fixed_out.is_empty());
        assert!(fixed_out.iter().all(|v| v.light == FULL_BRIGHT));
        assert!(
            fixed_out
                .iter()
                .all(|v| (v.layer >> 16) as u8 == crate::mesher::LOW)
        );
        let distinct_y: std::collections::HashSet<i32> = fixed_out
            .iter()
            .map(|v| (v.pos[1] * 1000.0).round() as i32)
            .collect();
        assert!(
            distinct_y.len() > 2,
            "expected wrapped multi-line Y coordinates"
        );

        let mut bb_id_out = Vec::new();
        {
            let mut ctx = renderer.make_mod_context(
                &scene,
                [0; 3],
                0,
                "waystones:sharestone",
                &[],
                Mat4::IDENTITY,
                0x20,
                diffuse_lights(false),
                false,
                &mut bb_id_out,
            );
            ctx.emit_world_text(
                &Text::literal("Name"),
                &ModTextOptions {
                    orientation: ModTextOrientation::BillboardCamera,
                    max_width: 0.0,
                    ..Default::default()
                },
            );
        }
        scene.orientation = Quat::from_rotation_y(PI * 0.25);
        let mut bb_rot_out = Vec::new();
        {
            let mut ctx = renderer.make_mod_context(
                &scene,
                [0; 3],
                0,
                "waystones:sharestone",
                &[],
                Mat4::IDENTITY,
                0x20,
                diffuse_lights(false),
                false,
                &mut bb_rot_out,
            );
            ctx.emit_world_text(
                &Text::literal("Name"),
                &ModTextOptions {
                    orientation: ModTextOrientation::BillboardCamera,
                    max_width: 0.0,
                    ..Default::default()
                },
            );
        }
        assert_eq!(bb_id_out.len(), bb_rot_out.len());
        assert_ne!(bb_id_out[0].pos, bb_rot_out[0].pos);
    }

    #[test]
    fn mod_ber_parses_astemir_json_to_model_part_and_renders() {
        let json = br#"{
            "texture_width": 64,
            "texture_height": 64,
            "bones": [
                {
                    "name": "root",
                    "pivot": [0, 0, 0],
                    "rotation": [0, 0, 0],
                    "cubes": [
                        {
                            "origin": [-4, 0, -4],
                            "size": [8, 10, 8],
                            "inflate": 0.5,
                            "faces": {
                                "north": {"uv": [8, 8, 16, 18]},
                                "south": {"uv": [24, 8, 32, 18]},
                                "east": {"uv": [0, 8, 8, 18]},
                                "west": {"uv": [16, 8, 24, 18]},
                                "up": {"uv": [8, 0, 16, 8]},
                                "down": {"uv": [16, 0, 24, 8]}
                            }
                        }
                    ]
                },
                {
                    "name": "cap",
                    "parent": "root",
                    "pivot": [0, 10, 0],
                    "rotation": [15, 0, 0],
                    "cubes": [
                        {
                            "origin": [-2, 10, -2],
                            "size": [4, 4, 4],
                            "faces": {
                                "north": {"uv": [0, 0, 4, 4]}
                            }
                        }
                    ]
                }
            ]
        }"#;
        let part = ModelPart::from_astemir_json(json).expect("valid astemirmodel json");
        assert_eq!(part.polygons.len(), 6);
        assert_eq!(part.children.len(), 1);
        assert_eq!(part.children[0].0, "cap");
        assert!((part.children[0].1.pose[3] - 15.0f32.to_radians()).abs() < 1.0e-5);
        for poly in &part.polygons {
            for v in poly {
                assert!((0.0..=1.0).contains(&v[3]));
                assert!((0.0..=1.0).contains(&v[4]));
            }
        }

        let world = World::new(BlockStateId(0), 1);
        let sprites = HashMap::from([
            (
                "ec_ad:block/lushsaur_egg".to_owned(),
                Rect {
                    u0: 0.0,
                    v0: 0.0,
                    u1: 0.5,
                    v1: 0.5,
                    w: 64,
                    h: 64,
                },
            ),
            (
                "ec_ad:block/lushsaur_egg_e".to_owned(),
                Rect {
                    u0: 0.5,
                    v0: 0.5,
                    u1: 1.0,
                    v1: 1.0,
                    w: 64,
                    h: 64,
                },
            ),
        ]);
        let mut scene = sign_scene!(&world, &sprites, &test_glyph);
        scene.camera = DVec3::new(1.0, 64.0, 1.0);
        let renderer = BlockEntityRenderer::default();
        let mut out_a = Vec::new();
        {
            let mut ctx = renderer.make_mod_context(
                &scene,
                [0; 3],
                0,
                "ec_ad:lushsaur_egg",
                &[],
                Mat4::IDENTITY,
                0xF0,
                diffuse_lights(false),
                false,
                &mut out_a,
            );
            assert!(ctx.emit_model_part(
                &part,
                "ec_ad:block/lushsaur_egg",
                &|_, _| {},
                0xFFFFFF,
                false,
                Some("ec_ad:block/lushsaur_egg_e"),
            ));
        }
        // 7 faces * 2 passes (base + glow) * 4 verts = 56.
        assert_eq!(out_a.len(), 56);
        assert!(out_a.iter().any(|v| v.light == FULL_BRIGHT));

        let mut out_b = Vec::new();
        {
            let mut ctx = renderer.make_mod_context(
                &scene,
                [0; 3],
                0,
                "ec_ad:lushsaur_egg",
                &[],
                Mat4::IDENTITY,
                0xF0,
                diffuse_lights(false),
                false,
                &mut out_b,
            );
            assert!(ctx.emit_model_part(
                &part,
                "ec_ad:block/lushsaur_egg",
                &|name, pose| {
                    if name == "cap" {
                        pose[1] -= 4.0;
                    }
                },
                0xFFFFFF,
                false,
                None,
            ));
        }
        assert_eq!(out_b.len(), 28);
        assert_ne!(out_a[48].pos, out_b[24].pos);
    }

    #[test]
    fn mod_ber_breaking_and_item_state_hooks_integrate() {
        struct BreakingAndStateBer;
        impl ModBlockEntityRenderer for BreakingAndStateBer {
            fn render(&self, _ctx: &mut ModBerContext<'_, '_, '_>) {}
            fn render_item_state(&self, ctx: &mut ModBerContext<'_, '_, '_>) {
                ctx.emit_quad(
                    "mod:state",
                    [
                        [0.0, 0.0, 0.0],
                        [0.0, 1.0, 0.0],
                        [1.0, 1.0, 0.0],
                        [1.0, 0.0, 0.0],
                    ],
                    [[0.0, 0.0], [0.0, 1.0], [1.0, 1.0], [1.0, 0.0]],
                    0xFFFF_FFFF,
                    false,
                    0,
                    false,
                );
            }
            fn render_breaking(&self, ctx: &mut ModBerContext<'_, '_, '_>) -> bool {
                ctx.emit_quad(
                    "mod:state",
                    [
                        [0.0, 0.0, 0.0],
                        [0.0, 1.0, 0.0],
                        [1.0, 1.0, 0.0],
                        [1.0, 0.0, 0.0],
                    ],
                    [[0.0, 0.0], [0.0, 1.0], [1.0, 1.0], [1.0, 0.0]],
                    0xFFFF_FFFF,
                    false,
                    0,
                    false,
                )
            }
        }

        let (reg, [air, waystone, _, _]) = test_mod_registry();
        let renderer = BlockEntityRenderer::default();
        renderer.register_mod_renderer(
            ModBerMatcher::BlockId("waystones:andesite_waystone".into()),
            Arc::new(BreakingAndStateBer),
            Some(&reg),
        );
        let world = World::new(air, 1);
        let sprites = HashMap::from([(
            "mod:state".to_owned(),
            Rect {
                u0: 0.0,
                v0: 0.0,
                u1: 1.0,
                v1: 1.0,
                w: 16,
                h: 16,
            },
        )]);
        let mut scene = sign_scene!(&world, &sprites, &test_glyph);
        scene.camera = DVec3::new(1.0, 64.0, 1.0);

        let mut state_out = Vec::new();
        renderer.render_state(&scene, waystone.0, Mat4::IDENTITY, 0xFF, &mut state_out);
        assert_eq!(state_out.len(), 4);

        let mut break_out = Vec::new();
        let stage = crate::breaking::CrackSprite {
            solid: [0.1, 0.2, 0.2, 0.2],
            translucent: [0.1, 0.2, 0.2, 0.2],
        };
        renderer.render_breaking(&scene, [1, 64, 1], waystone.0, stage, &mut break_out);
        assert_eq!(break_out.len(), 4);
        assert!(break_out.iter().all(|v| v.layer == 11));
    }

    #[test]
    fn mod_ber_render_breaking_falls_back_to_block_entity_id() {
        use crate::chunk::block_entity::ModBlockEntityFields;

        struct EntityBreakingBer {
            should_crack: bool,
            seen_block_id: Arc<Mutex<Option<String>>>,
            seen_crumbling: Arc<Mutex<Option<bool>>>,
        }
        impl ModBlockEntityRenderer for EntityBreakingBer {
            fn render(&self, _ctx: &mut ModBerContext<'_, '_, '_>) {}
            fn render_breaking(&self, ctx: &mut ModBerContext<'_, '_, '_>) -> bool {
                *self.seen_block_id.lock().unwrap() = Some(ctx.block_id.to_owned());
                *self.seen_crumbling.lock().unwrap() = Some(ctx.crumbling);
                if !self.should_crack {
                    return false;
                }
                ctx.emit_quad(
                    "mod:egg",
                    [
                        [0.0, 0.0, 0.0],
                        [0.0, 1.0, 0.0],
                        [1.0, 1.0, 0.0],
                        [1.0, 0.0, 0.0],
                    ],
                    [[0.0, 0.0], [0.0, 1.0], [1.0, 1.0], [1.0, 0.0]],
                    0xFFFF_FFFF,
                    false,
                    0,
                    false,
                )
            }
        }

        let (reg, [air, _, _, egg]) = test_mod_registry();
        let renderer = BlockEntityRenderer::default();
        let seen_id = Arc::new(Mutex::new(None));
        let seen_crumbling = Arc::new(Mutex::new(None));
        renderer.register_mod_renderer(
            ModBerMatcher::BlockEntityId("ec_ad:lushsaur_egg".into()),
            Arc::new(EntityBreakingBer {
                should_crack: true,
                seen_block_id: seen_id.clone(),
                seen_crumbling: seen_crumbling.clone(),
            }),
            Some(&reg),
        );
        renderer.register_mod_renderer(
            ModBerMatcher::BlockEntityId("ec_ad:no_crack_egg".into()),
            Arc::new(EntityBreakingBer {
                should_crack: false,
                seen_block_id: Arc::new(Mutex::new(None)),
                seen_crumbling: Arc::new(Mutex::new(None)),
            }),
            Some(&reg),
        );
        assert!(!renderer.renders(egg.0));

        let mut world = World::new(air, 1);
        world.block_entities.insert(
            (1, 64, 1),
            BlockEntity::Mod(Box::new(ModBlockEntity::new(
                "ec_ad:lushsaur_egg".into(),
                ModBlockEntityFields::default(),
            ))),
        );
        world.block_entities.insert(
            (2, 64, 2),
            BlockEntity::Mod(Box::new(ModBlockEntity::new(
                "ec_ad:no_crack_egg".into(),
                ModBlockEntityFields::default(),
            ))),
        );
        let sprites = HashMap::from([(
            "mod:egg".to_owned(),
            Rect {
                u0: 0.0,
                v0: 0.0,
                u1: 1.0,
                v1: 1.0,
                w: 16,
                h: 16,
            },
        )]);
        let mut scene = sign_scene!(&world, &sprites, &test_glyph);
        scene.camera = DVec3::new(1.0, 64.0, 1.0);
        let stage = crate::breaking::CrackSprite {
            solid: [0.1, 0.2, 0.2, 0.2],
            translucent: [0.1, 0.2, 0.2, 0.2],
        };

        let mut break_out = Vec::new();
        renderer.render_breaking(&scene, [1, 64, 1], egg.0, stage, &mut break_out);
        assert_eq!(
            seen_id.lock().unwrap().as_deref(),
            Some("ec_ad:lushsaur_egg")
        );
        assert_eq!(*seen_crumbling.lock().unwrap(), Some(true));
        assert_eq!(break_out.len(), 4);
        assert!(break_out.iter().all(|v| v.layer == 11));

        let mut no_crack_out = Vec::new();
        renderer.render_breaking(&scene, [2, 64, 2], egg.0, stage, &mut no_crack_out);
        assert!(no_crack_out.is_empty());
    }

    #[test]
    fn mod_ber_emit_world_text_preserves_background_alpha() {
        let world = World::new(BlockStateId(0), 1);
        let sprites = HashMap::new();
        let font = Font::metrics(&ResourceSource::default());
        let mut scene = sign_scene!(&world, &sprites, &test_glyph);
        scene.font = Some(&font);
        let renderer = BlockEntityRenderer::default();

        let mut out = Vec::new();
        {
            let mut ctx = renderer.make_mod_context(
                &scene,
                [0; 3],
                0,
                "waystones:sharestone",
                &[],
                Mat4::IDENTITY,
                0x20,
                diffuse_lights(false),
                false,
                &mut out,
            );
            ctx.emit_world_text(
                &Text::literal("Hi"),
                &ModTextOptions {
                    background: Some(0x4012_3456),
                    ..Default::default()
                },
            );
        }
        assert_eq!(out.len(), 4);
        assert_eq!(out[0].color, pack_color(0x12_3456, 0x40, 1.0));
        assert!(out.iter().all(|v| v.color == 0x4056_3412));
    }

    #[test]
    fn mod_ber_emit_item_spin_wraps_smoothly_and_culls_back_faces() {
        let world = World::new(BlockStateId(0), 1);
        let sprites = HashMap::from([(
            "waystones:item/warp_stone".to_owned(),
            Rect {
                u0: 0.0,
                v0: 0.0,
                u1: 1.0,
                v1: 1.0,
                w: 16,
                h: 16,
            },
        )]);
        let renderer = BlockEntityRenderer::default();
        let mut opts = ModItemOptions {
            sprite: "waystones:item/warp_stone",
            stack: None,
            offset: Vec3::ZERO,
            rotation_deg: Vec3::ZERO,
            bob_amplitude: 0.0,
            bob_speed: 0.0,
            spin_deg_per_tick: 0.25,
            scale: Vec3::ONE,
            tint: 0xFFFF_FFFF,
            full_bright: true,
            glint: None,
        };

        let mut scene719 = sign_scene!(&world, &sprites, &test_glyph);
        scene719.game_time = 719;
        let mut out719 = Vec::new();
        {
            let mut ctx = renderer.make_mod_context(
                &scene719,
                [0; 3],
                0,
                "waystones:sharestone",
                &[],
                Mat4::IDENTITY,
                0xF0,
                diffuse_lights(false),
                false,
                &mut out719,
            );
            assert!(ctx.emit_item(&opts));
        }

        let mut scene720 = sign_scene!(&world, &sprites, &test_glyph);
        scene720.game_time = 720;
        let mut out720 = Vec::new();
        {
            let mut ctx = renderer.make_mod_context(
                &scene720,
                [0; 3],
                0,
                "waystones:sharestone",
                &[],
                Mat4::IDENTITY,
                0xF0,
                diffuse_lights(false),
                false,
                &mut out720,
            );
            assert!(ctx.emit_item(&opts));
        }
        assert_eq!(out719.len(), 8);
        assert_eq!(out720.len(), 8);

        let expected719 = Mat4::from_rotation_y((-179.75_f32).to_radians())
            .transform_point3(Vec3::new(-0.5, 0.5, 0.0));
        let expected720 = Mat4::from_rotation_y((-180.0_f32).to_radians())
            .transform_point3(Vec3::new(-0.5, 0.5, 0.0));
        assert!((Vec3::from_array(out719[0].pos) - expected719).length() < 1.0e-5);
        assert!((Vec3::from_array(out720[0].pos) - expected720).length() < 1.0e-5);

        assert!(out720.iter().all(|v| crate::mesher::culls_back(v.normal)));
        assert!(out720.iter().all(|v| v.normal == CULL_BACK));
        let face_normal = |quad: &[Vertex]| {
            let p = |i: usize| Vec3::from_array(quad[i].pos);
            (p(1) - p(0)).cross(p(2) - p(0)).normalize()
        };
        let n_front = face_normal(&out720[..4]);
        let n_back = face_normal(&out720[4..]);
        assert!(n_front.dot(n_back) < -0.99);

        opts.full_bright = false;
        let mut shaded_out = Vec::new();
        {
            let mut ctx = renderer.make_mod_context(
                &scene720,
                [0; 3],
                0,
                "waystones:sharestone",
                &[],
                Mat4::IDENTITY,
                0xF0,
                diffuse_lights(false),
                false,
                &mut shaded_out,
            );
            assert!(ctx.emit_item(&opts));
        }
        assert!(
            shaded_out
                .iter()
                .all(|v| crate::mesher::culls_back(v.normal)
                    && v.normal[3] == crate::mesher::SHADED_CULL_W)
        );
    }

    #[test]
    fn mod_ber_astemir_json_rejects_cycles_and_respects_visibility_and_face_rotation() {
        let self_cycle = br#"{"bones":[{"name":"a","parent":"a"}]}"#;
        assert!(AstemirBlockModel::from_json(self_cycle).is_err());

        let two_cycle = br#"{"bones":[{"name":"a","parent":"b"},{"name":"b","parent":"a"}]}"#;
        assert!(AstemirBlockModel::from_json(two_cycle).is_err());

        let detached_cycle =
            br#"{"bones":[{"name":"root"},{"name":"a","parent":"b"},{"name":"b","parent":"a"}]}"#;
        assert!(AstemirBlockModel::from_json(detached_cycle).is_err());

        let dup_bones = br#"{"bones":[{"name":"a"},{"name":"a","parent":"a"}]}"#;
        assert!(AstemirBlockModel::from_json(dup_bones).is_err());

        let json = br#"{
            "texture_width": 16,
            "texture_height": 16,
            "bones": [
                {
                    "name": "egg_root",
                    "pivot": [0, 0, 0],
                    "cubes": [
                        {
                            "origin": [-2, 0, -2],
                            "size": [4, 4, 4],
                            "faces": {
                                "north": {"uv": [0, 0, 8, 8], "rotation": 90}
                            }
                        },
                        {
                            "origin": [-1, 0, -1],
                            "size": [2, 2, 2],
                            "visible": false,
                            "faces": {
                                "north": {"uv": [0, 0, 4, 4]},
                                "south": {"uv": [0, 0, 4, 4]}
                            }
                        }
                    ]
                },
                {
                    "name": "hidden_bone",
                    "parent": "egg_root",
                    "visible": false,
                    "cubes": [
                        {
                            "origin": [-1, 0, -1],
                            "size": [2, 2, 2],
                            "faces": {
                                "up": {"uv": [0, 0, 4, 4]}
                            }
                        }
                    ]
                },
                {
                    "name": "child_under_hidden",
                    "parent": "hidden_bone",
                    "cubes": [
                        {
                            "origin": [-1, 0, -1],
                            "size": [2, 2, 2],
                            "faces": {
                                "down": {"uv": [0, 0, 4, 4]}
                            }
                        }
                    ]
                }
            ]
        }"#;
        let model = AstemirBlockModel::from_json(json).expect("valid astemirmodel");
        assert_eq!(model.root_name, "egg_root");
        assert_eq!(model.root.polygons.len(), 1);
        assert!(model.root.children.is_empty());
        let uv_quad: [[f32; 2]; 4] = model.root.polygons[0].map(|v| [v[3], v[4]]);
        assert_eq!(uv_quad, [[0.5, 0.5], [0.5, 0.0], [0.0, 0.0], [0.0, 0.5]]);

        let world = World::new(BlockStateId(0), 1);
        let sprites = HashMap::from([(
            "ec_ad:block/test_egg".to_owned(),
            Rect {
                u0: 0.0,
                v0: 0.0,
                u1: 1.0,
                v1: 1.0,
                w: 16,
                h: 16,
            },
        )]);
        let scene = sign_scene!(&world, &sprites, &test_glyph);
        let renderer = BlockEntityRenderer::default();
        let seen_names = Arc::new(Mutex::new(Vec::new()));
        let seen_clone = seen_names.clone();
        let mut out = Vec::new();
        {
            let mut ctx = renderer.make_mod_context(
                &scene,
                [0; 3],
                0,
                "ec_ad:test_egg",
                &[],
                Mat4::IDENTITY,
                0xF0,
                diffuse_lights(false),
                false,
                &mut out,
            );
            assert!(ctx.emit_astemir_model(
                &model,
                "ec_ad:block/test_egg",
                &|name, _| seen_clone.lock().unwrap().push(name.to_owned()),
                0xFFFF_FFFF,
                false,
                None,
            ));
        }
        assert_eq!(out.len(), 4);
        assert_eq!(seen_names.lock().unwrap().as_slice(), ["egg_root"]);

        let wrapped = ModelPart::from_astemir_json(json).expect("wrapped part");
        let seen_wrapped = Arc::new(Mutex::new(Vec::new()));
        let seen_wrapped_clone = seen_wrapped.clone();
        let mut out_wrapped = Vec::new();
        {
            let mut ctx = renderer.make_mod_context(
                &scene,
                [0; 3],
                0,
                "ec_ad:test_egg",
                &[],
                Mat4::IDENTITY,
                0xF0,
                diffuse_lights(false),
                false,
                &mut out_wrapped,
            );
            assert!(ctx.emit_model_part(
                &wrapped,
                "ec_ad:block/test_egg",
                &|name, _| seen_wrapped_clone.lock().unwrap().push(name.to_owned()),
                0xFFFF_FFFF,
                false,
                None,
            ));
        }
        assert_eq!(out_wrapped.len(), 4);
        assert!(seen_wrapped.lock().unwrap().iter().any(|n| n == "egg_root"));
    }

    #[test]
    fn mod_ber_dynamic_bounds_uses_passed_state_and_entity_fallback() {
        use crate::chunk::block_entity::ModBlockEntityFields;

        struct StateAwareBoundsBer;
        impl ModBlockEntityRenderer for StateAwareBoundsBer {
            fn render(&self, ctx: &mut ModBerContext<'_, '_, '_>) {
                ctx.emit_quad(
                    "mod:state",
                    [
                        [0.0, 0.0, 0.0],
                        [0.0, 1.0, 0.0],
                        [1.0, 1.0, 0.0],
                        [1.0, 0.0, 0.0],
                    ],
                    [[0.0, 0.0], [0.0, 1.0], [1.0, 1.0], [1.0, 0.0]],
                    0xFFFF_FFFF,
                    false,
                    0,
                    false,
                );
            }

            fn bounds(&self, pos: [i32; 3], state: u32) -> (DVec3, DVec3) {
                let [x, y, z] = pos.map(f64::from);
                (
                    DVec3::new(x, y, z),
                    DVec3::new(x + 1.0, y + 1.0 + f64::from(state) * 2.0, z + 1.0),
                )
            }
        }

        let (reg, [air, waystone, _, egg]) = test_mod_registry();
        let renderer = BlockEntityRenderer::default();
        renderer.register_mod_renderer(
            ModBerMatcher::BlockId("waystones:andesite_waystone".into()),
            Arc::new(StateAwareBoundsBer),
            Some(&reg),
        );
        renderer.register_mod_renderer(
            ModBerMatcher::BlockEntityId("ec_ad:lushsaur_egg".into()),
            Arc::new(StateAwareBoundsBer),
            Some(&reg),
        );

        let mut world = World::new(air, 1);
        world.block_entities.insert(
            (1, 64, 1),
            BlockEntity::Mod(Box::new(ModBlockEntity::new(
                "ec_ad:lushsaur_egg".into(),
                ModBlockEntityFields::default(),
            ))),
        );
        let sprites = HashMap::from([(
            "mod:state".to_owned(),
            Rect {
                u0: 0.0,
                v0: 0.0,
                u1: 1.0,
                v1: 1.0,
                w: 16,
                h: 16,
            },
        )]);
        let seen_bounds = Arc::new(Mutex::new(None));
        let seen_bounds_clone = seen_bounds.clone();
        let vis = |pos: [i32; 3], state: u32, lo: DVec3, hi: DVec3| {
            *seen_bounds_clone.lock().unwrap() = Some((pos, state, lo, hi));
            true
        };
        let mut scene = sign_scene!(&world, &sprites, &test_glyph);
        scene.camera = DVec3::new(1.0, 64.0, 1.0);
        scene.dynamic_visible = Some(&vis);

        let mut out = Vec::new();
        renderer.render(&scene, [([0, 64, 0], waystone.0)].iter(), &mut out);
        assert_eq!(out.len(), 4);
        let (pos, state, lo, hi) = seen_bounds.lock().unwrap().unwrap();
        assert_eq!(pos, [0, 64, 0]);
        assert_eq!(state, waystone.0);
        assert_eq!(lo, DVec3::new(0.0, 64.0, 0.0));
        assert_eq!(hi, DVec3::new(1.0, 65.0 + f64::from(waystone.0) * 2.0, 1.0));

        let (be_lo, be_hi) = renderer.dynamic_bounds(&scene, [1, 64, 1], egg.0, &Kind::None, None);
        assert_eq!(be_lo, DVec3::new(1.0, 64.0, 1.0));
        assert_eq!(be_hi, DVec3::new(2.0, 65.0 + f64::from(egg.0) * 2.0, 2.0));
    }
}

#[cfg(test)]
#[path = "block_entity_render_tests.rs"]
mod cache_behavior_tests;
