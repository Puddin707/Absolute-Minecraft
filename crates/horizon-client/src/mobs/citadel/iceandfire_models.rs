//! 1:1 3D Models (Tabula `.tbl` + Uranus `AdvancedModelBox` + Fabric 3D Armors),
//! 17 RenderLayers & Timed Citadel Animations for **Ice and Fire** (`iceandfire`).
//! Generated directly from `.local/ice-and-fire-java/src_repo/IceAndFire-Fabric-master`.

use super::{Poses, State, add_box, bob, chain_flap, chain_swing, chain_wave, face_target, flap, rad, swing, walk};
use crate::mobs::{Mob, Part};
use std::collections::HashMap;
use std::sync::{Arc, OnceLock};

struct IafBox {
    u: f32,
    v: f32,
    pos: [f32; 3],
    size: [f32; 3],
    inflate: f32,
    mirror: bool,
}

struct IafPartSpec {
    name: &'static str,
    pivot: [f32; 3],
    rot: [f32; 3],
    boxes: &'static [IafBox],
    children: &'static [IafPartSpec],
}

fn build_iaf_part(spec: &IafPartSpec, tex_size: [f32; 2]) -> Part {
    let mut polys = Vec::new();
    for b in spec.boxes {
        add_box(&mut polys, tex_size, b.pos, b.size, [b.u, b.v], b.inflate, b.mirror);
    }
    let children = spec.children.iter().map(|c| build_iaf_part(c, tex_size)).collect();
    Part {
        name: spec.name.to_owned(),
        pose: [spec.pivot[0], spec.pivot[1], spec.pivot[2], spec.rot[0], spec.rot[1], spec.rot[2], 1.0, 1.0, 1.0],
        polygons: polys,
        children,
    }
}

/// Prepends `prefix` to every part name of a subtree so cloned heads keep
/// distinct `Poses` entries (`h1_Neck1`, `h2_Neck1`, ...).
fn prefix_part_names(part: &mut Part, prefix: &str) {
    part.name = format!("{prefix}{}", part.name);
    for child in &mut part.children {
        prefix_part_names(child, prefix);
    }
}

/// Attaches `child` under the first part named `parent`.
fn attach_part(root: &mut Part, parent: &str, child: &Part) -> bool {
    if root.name == parent {
        root.children.push(child.clone());
        return true;
    }
    for c in &mut root.children {
        if attach_part(c, parent, child) {
            return true;
        }
    }
    false
}

/// `ModelHydraBody` + the nine `ModelHydraHead` instances of `LayerHydraHead`:
/// the heads are children of `BodyUpper`, renamed per head, and positioned /
/// rotated at render time from the Java `TRANSLATE` / `ROTATE` tables.
fn build_hydra_model(tex_size: [f32; 2]) -> Part {
    let mut root = build_iaf_root(HYDRA_SPEC, tex_size);
    let head = build_iaf_part(&HYDRA_MULTIPART_SPEC[0], tex_size);
    for i in 1..=9 {
        let mut h = head.clone();
        prefix_part_names(&mut h, &format!("h{i}_"));
        attach_part(&mut root, "BodyUpper", &h);
    }
    root
}

fn build_iaf_root(roots: &[IafPartSpec], tex_size: [f32; 2]) -> Part {
    if roots.len() == 1 && roots[0].name == "root" {
        return build_iaf_part(&roots[0], tex_size);
    }
    Part {
        name: "root".to_owned(),
        pose: [0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 1.0, 1.0, 1.0],
        polygons: Vec::new(),
        children: roots.iter().map(|r| build_iaf_part(r, tex_size)).collect(),
    }
}

static AMPHITHERE_SPEC: &[IafPartSpec] = &[
    IafPartSpec { name: "BodyUpper", pivot: [0.0, 15.8, -10.0], rot: [0.0, 0.0, 0.0], boxes: &[IafBox { u: 67.0, v: 47.0, pos: [-3.5, -2.1, 0.0], size: [7.0, 8.0, 7.0], inflate: 0.0, mirror: false }], children: &[
        IafPartSpec { name: "BodyLower", pivot: [0.0, 0.3, 6.7], rot: [0.0456, 0.0, 0.0], boxes: &[IafBox { u: 95.0, v: 47.0, pos: [-3.0, -1.5, -1.6], size: [6.0, 6.0, 10.0], inflate: 0.0, mirror: false }], children: &[
            IafPartSpec { name: "Tail1", pivot: [0.0, 1.1, 7.0], rot: [-0.0456, 0.0, 0.0], boxes: &[IafBox { u: 69.0, v: 34.0, pos: [-2.0, -2.1, -0.4], size: [4.0, 5.0, 8.0], inflate: 0.0, mirror: false }], children: &[
                IafPartSpec { name: "Tail2", pivot: [0.0, -0.1, 6.6], rot: [-0.0911, 0.0, 0.0], boxes: &[IafBox { u: 95.0, v: 34.0, pos: [-1.51, -1.7, -0.1], size: [3.0, 4.0, 8.0], inflate: 0.0, mirror: false }], children: &[
                    IafPartSpec { name: "Tail3", pivot: [0.0, -0.1, 7.7], rot: [0.0911, 0.0, 0.0], boxes: &[IafBox { u: 70.0, v: 21.0, pos: [-1.0, -1.3, -0.2], size: [2.0, 3.0, 9.0], inflate: 0.0, mirror: false }], children: &[
                        IafPartSpec { name: "Tail4", pivot: [0.0, 0.3, 9.0], rot: [-0.0456, 0.0, 0.0], boxes: &[IafBox { u: 70.0, v: 22.0, pos: [-1.02, -1.3, -0.6], size: [2.0, 2.0, 9.0], inflate: 0.0, mirror: false }], children: &[
                            IafPartSpec { name: "Club", pivot: [0.0, -0.7, 7.5], rot: [0.0911, 0.0, 0.0], boxes: &[IafBox { u: 42.0, v: 17.0, pos: [-2.0, -0.4, 0.3], size: [4.0, 2.0, 8.0], inflate: 0.0, mirror: false }], children: &[
                                IafPartSpec { name: "TailR1", pivot: [0.0, 0.8, 8.0], rot: [1.3963, 0.0698, 0.0], boxes: &[IafBox { u: 120.0, v: 7.0, pos: [-0.5, 0.0, 0.0], size: [3.0, 13.0, 1.0], inflate: 0.0, mirror: true }], children: &[] },
                                IafPartSpec { name: "TailL2", pivot: [0.0, 0.7, 1.7], rot: [1.3963, 0.3187, 0.0], boxes: &[IafBox { u: 100.0, v: 8.0, pos: [-1.0, 0.0, 0.0], size: [4.0, 14.0, 1.0], inflate: 0.0, mirror: true }], children: &[] },
                                IafPartSpec { name: "TailL1", pivot: [0.0, 0.8, 8.0], rot: [1.3963, -0.0698, 0.0], boxes: &[IafBox { u: 120.0, v: 7.0, pos: [-2.5, 0.0, 0.0], size: [3.0, 13.0, 1.0], inflate: 0.0, mirror: false }], children: &[] },
                                IafPartSpec { name: "TailR2", pivot: [-2.0, 0.7, 1.7], rot: [1.3963, -0.3187, 0.0], boxes: &[IafBox { u: 100.0, v: 8.0, pos: [-1.0, 0.0, 0.0], size: [4.0, 14.0, 1.0], inflate: 0.0, mirror: false }], children: &[] }
                            ] }
                        ] }
                    ] }
                ] }
            ] }
        ] },
        IafPartSpec { name: "WingR", pivot: [-3.0, -0.5, 5.0], rot: [0.0873, 0.0, 1.3963], boxes: &[IafBox { u: 100.0, v: 107.0, pos: [-0.9, 0.0, -5.0], size: [1.0, 8.0, 12.0], inflate: 0.0, mirror: false }], children: &[
            IafPartSpec { name: "WingR2", pivot: [-0.4, 7.6, -2.8], rot: [-0.3491, 0.0, 0.0], boxes: &[IafBox { u: 80.0, v: 90.0, pos: [-0.4, -2.5, -2.1], size: [1.0, 11.0, 11.0], inflate: 0.0, mirror: false }], children: &[
                IafPartSpec { name: "WingR21", pivot: [0.5, 0.0, 0.0], rot: [0.0, 0.0, 0.0], boxes: &[IafBox { u: 80.0, v: 90.0, pos: [-0.78, -2.5, -2.1], size: [1.0, 11.0, 11.0], inflate: 0.0, mirror: false }], children: &[] },
                IafPartSpec { name: "WingR3", pivot: [0.0, 7.6, 0.0], rot: [0.5236, 0.0, 0.0], boxes: &[IafBox { u: 96.0, v: 67.0, pos: [-0.3, -0.1, -2.0], size: [1.0, 14.0, 10.0], inflate: 0.0, mirror: false }], children: &[
                    IafPartSpec { name: "FingerR3", pivot: [0.0, 11.0, 4.5], rot: [0.1396, 0.0, 0.0], boxes: &[IafBox { u: 40.0, v: 80.0, pos: [-0.2, -0.1, -2.0], size: [1.0, 16.0, 3.0], inflate: 0.0, mirror: true }], children: &[] },
                    IafPartSpec { name: "FingerR1", pivot: [0.0, 11.0, 0.1], rot: [0.0349, 0.0, 0.0], boxes: &[IafBox { u: 60.0, v: 80.0, pos: [-0.2, -0.1, -2.0], size: [1.0, 11.0, 3.0], inflate: 0.0, mirror: true }], children: &[] },
                    IafPartSpec { name: "FingerR4", pivot: [0.0, 11.6, 6.6], rot: [0.2618, 0.0, 0.0], boxes: &[IafBox { u: 30.0, v: 80.0, pos: [-0.1, -0.1, -2.0], size: [1.0, 11.0, 3.0], inflate: 0.0, mirror: true }], children: &[] },
                    IafPartSpec { name: "FingerR2", pivot: [0.1, 11.0, 2.0], rot: [0.0698, 0.0, 0.0], boxes: &[IafBox { u: 50.0, v: 80.0, pos: [-0.2, -0.1, -2.0], size: [1.0, 14.0, 3.0], inflate: 0.0, mirror: true }], children: &[] }
                ] }
            ] }
        ] },
        IafPartSpec { name: "WingL", pivot: [3.0, -0.5, 5.0], rot: [0.0873, 0.0, -1.3963], boxes: &[IafBox { u: 100.0, v: 107.0, pos: [-0.1, 0.0, -5.0], size: [1.0, 8.0, 12.0], inflate: 0.0, mirror: true }], children: &[
            IafPartSpec { name: "WingL2", pivot: [0.4, 7.6, -2.8], rot: [-0.3491, 0.0, 0.0], boxes: &[IafBox { u: 80.0, v: 90.0, pos: [-0.6, -2.5, -2.1], size: [1.0, 11.0, 11.0], inflate: 0.0, mirror: true }], children: &[
                IafPartSpec { name: "WingL3", pivot: [0.0, 7.6, 0.0], rot: [0.5236, 0.0, 0.0], boxes: &[IafBox { u: 96.0, v: 67.0, pos: [-0.7, -0.1, -2.0], size: [1.0, 14.0, 10.0], inflate: 0.0, mirror: true }], children: &[
                    IafPartSpec { name: "FingerL2", pivot: [-0.1, 11.0, 2.0], rot: [0.0698, 0.0, 0.0], boxes: &[IafBox { u: 50.0, v: 80.0, pos: [-0.8, -0.1, -2.0], size: [1.0, 14.0, 3.0], inflate: 0.0, mirror: false }], children: &[] },
                    IafPartSpec { name: "FingerL3", pivot: [0.0, 11.0, 4.4], rot: [0.1396, 0.0, 0.0], boxes: &[IafBox { u: 40.0, v: 80.0, pos: [-0.8, -0.1, -2.0], size: [1.0, 16.0, 3.0], inflate: 0.0, mirror: false }], children: &[] },
                    IafPartSpec { name: "FingerL1", pivot: [0.0, 11.0, 0.1], rot: [0.0349, 0.0, 0.0], boxes: &[IafBox { u: 60.0, v: 80.0, pos: [-0.8, -0.1, -2.0], size: [1.0, 11.0, 3.0], inflate: 0.0, mirror: false }], children: &[] },
                    IafPartSpec { name: "FingerL4", pivot: [0.0, 11.0, 6.6], rot: [0.2618, 0.0, 0.0], boxes: &[IafBox { u: 30.0, v: 80.0, pos: [-0.9, -0.1, -2.0], size: [1.0, 11.0, 3.0], inflate: 0.0, mirror: false }], children: &[] }
                ] },
                IafPartSpec { name: "WingL21", pivot: [-0.5, 0.0, 0.0], rot: [0.0, 0.0, 0.0], boxes: &[IafBox { u: 80.0, v: 90.0, pos: [-0.22, -2.5, -2.1], size: [1.0, 11.0, 11.0], inflate: 0.0, mirror: true }], children: &[] }
            ] }
        ] },
        IafPartSpec { name: "Neck1", pivot: [0.0, 0.6, 1.8], rot: [0.1367, 0.0, -0.0456], boxes: &[IafBox { u: 57.0, v: 64.0, pos: [-2.0, -2.3, -5.0], size: [4.0, 6.0, 6.0], inflate: 0.0, mirror: false }], children: &[
            IafPartSpec { name: "Neck2", pivot: [0.0, -0.1, -3.8], rot: [-0.0911, 0.0, 0.0], boxes: &[IafBox { u: 37.0, v: 44.0, pos: [-1.5, -1.7, -6.4], size: [3.0, 5.0, 7.0], inflate: 0.0, mirror: false }], children: &[
                IafPartSpec { name: "Neck3", pivot: [0.0, 0.0, -5.1], rot: [-0.182, 0.0, 0.0], boxes: &[IafBox { u: 25.0, v: 64.0, pos: [-1.5, -1.1, -7.0], size: [3.0, 4.0, 8.0], inflate: 0.0, mirror: false }], children: &[
                    IafPartSpec { name: "Head", pivot: [0.0, 1.7, -5.5], rot: [0.5463, 0.0, 0.0], boxes: &[IafBox { u: 6.0, v: 54.0, pos: [-2.0, -3.0, -4.0], size: [4.0, 4.0, 4.0], inflate: 0.0, mirror: false }], children: &[
                        IafPartSpec { name: "HeadFront", pivot: [0.0, 0.7, 0.0], rot: [-0.2276, 0.0, 0.0], boxes: &[IafBox { u: 8.0, v: 32.0, pos: [-1.5, -2.8, -8.8], size: [3.0, 3.0, 5.0], inflate: 0.0, mirror: false }], children: &[
                            IafPartSpec { name: "Teeth2", pivot: [0.0, -0.4, -3.5], rot: [0.0, 0.0, 0.0], boxes: &[IafBox { u: 6.0, v: 16.0, pos: [-0.6, 0.5, -4.62], size: [2.0, 1.0, 5.0], inflate: 0.0, mirror: true }], children: &[] },
                            IafPartSpec { name: "Teeth1", pivot: [0.0, -0.4, -3.5], rot: [0.0, 0.0, 0.0], boxes: &[IafBox { u: 6.0, v: 16.0, pos: [-1.2, 0.5, -4.62], size: [2.0, 1.0, 5.0], inflate: 0.0, mirror: false }], children: &[] },
                            IafPartSpec { name: "Beak", pivot: [0.0, -1.7, -7.7], rot: [0.6981, 0.0, 0.0], boxes: &[IafBox { u: 7.0, v: 45.0, pos: [-1.0, -1.4, -3.0], size: [2.0, 3.0, 3.0], inflate: 0.0, mirror: false }], children: &[] }
                        ] },
                        IafPartSpec { name: "CrestL3", pivot: [1.1, -1.3, -1.0], rot: [1.7453, 0.8727, 0.7854], boxes: &[IafBox { u: 134.0, v: 12.0, pos: [-1.0, -1.3, 0.0], size: [2.0, 5.0, 1.0], inflate: 0.0, mirror: true }], children: &[] },
                        IafPartSpec { name: "CrestLB", pivot: [1.1, -1.4, 1.2], rot: [1.7453, 0.2731, 0.0], boxes: &[IafBox { u: 134.0, v: 12.0, pos: [-1.0, 0.0, 0.0], size: [2.0, 5.0, 1.0], inflate: 0.0, mirror: true }], children: &[] },
                        IafPartSpec { name: "CrestR3", pivot: [-1.1, -1.3, -1.0], rot: [1.7453, -0.8727, -0.7285], boxes: &[IafBox { u: 134.0, v: 12.0, pos: [-1.0, -1.3, 0.0], size: [2.0, 5.0, 1.0], inflate: 0.0, mirror: false }], children: &[] },
                        IafPartSpec { name: "Jaw", pivot: [0.0, 0.7, -3.1], rot: [-0.3142, 0.0, 0.0], boxes: &[IafBox { u: 34.0, v: 56.0, pos: [-1.5, -0.5, -5.5], size: [3.0, 1.0, 5.0], inflate: 0.0, mirror: false }], children: &[] },
                        IafPartSpec { name: "CrestR2", pivot: [-1.1, -1.3, -1.0], rot: [1.7453, -0.6109, -0.3142], boxes: &[IafBox { u: 134.0, v: 12.0, pos: [-1.0, 0.0, 0.0], size: [2.0, 5.0, 1.0], inflate: 0.0, mirror: false }], children: &[] },
                        IafPartSpec { name: "CrestL2", pivot: [1.1, -1.3, -1.0], rot: [1.7453, 0.6109, 0.3142], boxes: &[IafBox { u: 134.0, v: 12.0, pos: [-1.0, 0.0, 0.0], size: [2.0, 5.0, 1.0], inflate: 0.0, mirror: true }], children: &[] },
                        IafPartSpec { name: "CrestL1", pivot: [0.9, -2.0, -1.0], rot: [1.7453, 0.0873, 0.0], boxes: &[IafBox { u: 134.0, v: 12.0, pos: [-1.0, 0.0, 0.0], size: [2.0, 5.0, 1.0], inflate: 0.0, mirror: false }], children: &[] },
                        IafPartSpec { name: "CrestR1", pivot: [-0.9, -2.0, -1.0], rot: [1.7453, -0.0873, 0.0], boxes: &[IafBox { u: 134.0, v: 12.0, pos: [-1.0, 0.0, 0.0], size: [2.0, 5.0, 1.0], inflate: 0.0, mirror: true }], children: &[] },
                        IafPartSpec { name: "CrestRB", pivot: [-1.1, -1.4, 1.2], rot: [1.7453, -0.2731, 0.0], boxes: &[IafBox { u: 134.0, v: 12.0, pos: [-1.0, 0.0, 0.0], size: [2.0, 5.0, 1.0], inflate: 0.0, mirror: false }], children: &[] }
                    ] }
                ] }
            ] }
        ] }
    ] },
];
const AMPHITHERE_TEX: [f32; 2] = [256.0, 128.0];

static ARMOR_COPPER_SPEC: &[IafPartSpec] = &[
    IafPartSpec { name: "head", pivot: [0.0, 0.0, 0.0], rot: [0.0, 0.0, 0.0], boxes: &[IafBox { u: 0.0, v: 0.0, pos: [-4.0, -8.0, -4.0], size: [8.0, 8.0, 8.0], inflate: 0.5, mirror: false }], children: &[
        IafPartSpec { name: "crest", pivot: [0.0, -7.6, 2.6], rot: [0.0, 0.0, 0.0], boxes: &[IafBox { u: 23.0, v: 31.0, pos: [0.0, -7.5, -9.0], size: [0.0, 16.0, 14.0], inflate: 0.0, mirror: false }], children: &[] },
        IafPartSpec { name: "facePlate", pivot: [0.0, 0.0, 0.0], rot: [0.0, 0.0, 0.0], boxes: &[IafBox { u: 34.0, v: 32.0, pos: [-4.5, -8.2, -4.01], size: [9.0, 10.0, 1.0], inflate: 0.0, mirror: false }], children: &[] }
    ] },
    IafPartSpec { name: "body", pivot: [0.0, 0.0, 0.0], rot: [0.0, 0.0, 0.0], boxes: &[IafBox { u: 16.0, v: 16.0, pos: [-4.0, 0.0, -2.0], size: [8.0, 12.0, 4.0], inflate: 0.5, mirror: false }], children: &[] },
    IafPartSpec { name: "right_arm", pivot: [-5.0, 2.0, 0.0], rot: [0.0, 0.0, 0.0], boxes: &[IafBox { u: 40.0, v: 16.0, pos: [-3.0, -2.0, -2.0], size: [4.0, 12.0, 4.0], inflate: 0.5, mirror: false }], children: &[] },
    IafPartSpec { name: "left_arm", pivot: [5.0, 2.0, 0.0], rot: [0.0, 0.0, 0.0], boxes: &[IafBox { u: 40.0, v: 16.0, pos: [-1.0, -2.0, -2.0], size: [4.0, 12.0, 4.0], inflate: 0.5, mirror: true }], children: &[] },
    IafPartSpec { name: "right_leg", pivot: [-1.9, 12.0, 0.0], rot: [0.0, 0.0, 0.0], boxes: &[IafBox { u: 0.0, v: 16.0, pos: [-2.0, 0.0, -2.0], size: [4.0, 12.0, 4.0], inflate: 0.5, mirror: false }], children: &[
        IafPartSpec { name: "robeLowerRight", pivot: [0.0, -0.2, 0.0], rot: [0.0, 0.0, 0.0], boxes: &[IafBox { u: 0.0, v: 51.0, pos: [-2.1, 0.0, -2.5], size: [4.0, 8.0, 5.0], inflate: 0.0, mirror: false }], children: &[] }
    ] },
    IafPartSpec { name: "left_leg", pivot: [1.9, 12.0, 0.0], rot: [0.0, 0.0, 0.0], boxes: &[IafBox { u: 0.0, v: 16.0, pos: [-2.0, 0.0, -2.0], size: [4.0, 12.0, 4.0], inflate: 0.5, mirror: true }], children: &[
        IafPartSpec { name: "robeLowerLeft", pivot: [0.0, -0.2, 0.0], rot: [0.0, 0.0, 0.0], boxes: &[IafBox { u: 0.0, v: 51.0, pos: [-1.9, 0.0, -2.5], size: [4.0, 8.0, 5.0], inflate: 0.0, mirror: false }], children: &[] }
    ] },
];
const ARMOR_COPPER_TEX: [f32; 2] = [64.0, 64.0];

static ARMOR_DEATHWORM_SPEC: &[IafPartSpec] = &[
    IafPartSpec { name: "head", pivot: [0.0, 0.0, 0.0], rot: [0.0, 0.0, 0.0], boxes: &[IafBox { u: 0.0, v: 0.0, pos: [-4.0, -8.0, -4.0], size: [8.0, 8.0, 8.0], inflate: 0.5, mirror: false }], children: &[] },
    IafPartSpec { name: "body", pivot: [0.0, 0.0, 0.0], rot: [0.0, 0.0, 0.0], boxes: &[IafBox { u: 16.0, v: 16.0, pos: [-4.0, 0.0, -2.0], size: [8.0, 12.0, 4.0], inflate: 0.5, mirror: false }], children: &[
        IafPartSpec { name: "spineH1", pivot: [0.0, -9.0, -3.0], rot: [-0.4915, 0.0, 0.0], boxes: &[IafBox { u: 32.0, v: 40.0, pos: [-0.5, -1.7, -0.5], size: [1.0, 3.0, 1.0], inflate: 0.0, mirror: false }], children: &[] },
        IafPartSpec { name: "spineH2", pivot: [0.0, -9.0, 0.0], rot: [-0.4915, 0.0, 0.0], boxes: &[IafBox { u: 32.0, v: 40.0, pos: [-0.5, -2.7, -0.5], size: [1.0, 4.0, 1.0], inflate: 0.0, mirror: false }], children: &[] },
        IafPartSpec { name: "spineH3", pivot: [0.0, -9.0, 3.0], rot: [-0.8652, 0.0, 0.0], boxes: &[IafBox { u: 32.0, v: 40.0, pos: [-0.5, -1.7, -0.5], size: [1.0, 3.0, 1.0], inflate: 0.0, mirror: false }], children: &[] },
        IafPartSpec { name: "spineH4", pivot: [0.0, -8.0, 5.0], rot: [-1.5481, 0.0, 0.0], boxes: &[IafBox { u: 32.0, v: 40.0, pos: [-0.5, -2.7, -0.5], size: [1.0, 4.0, 1.0], inflate: 0.0, mirror: false }], children: &[] },
        IafPartSpec { name: "spineH5", pivot: [0.0, -6.0, 5.0], rot: [-1.8213, 0.0, 0.0], boxes: &[IafBox { u: 32.0, v: 40.0, pos: [-0.5, -1.7, -0.5], size: [1.0, 3.0, 1.0], inflate: 0.0, mirror: false }], children: &[] },
        IafPartSpec { name: "spineH6", pivot: [0.0, -3.5, 5.0], rot: [-2.0033, 0.0, 0.0], boxes: &[IafBox { u: 32.0, v: 40.0, pos: [-0.5, -2.7, -0.5], size: [1.0, 5.0, 1.0], inflate: 0.0, mirror: false }], children: &[] },
        IafPartSpec { name: "spineH7", pivot: [0.0, -1.3, 4.5], rot: [-2.0033, 0.0, 0.0], boxes: &[IafBox { u: 32.0, v: 40.0, pos: [-0.5, -1.7, -0.5], size: [1.0, 3.0, 1.0], inflate: 0.0, mirror: false }], children: &[] }
    ] },
    IafPartSpec { name: "right_arm", pivot: [-5.0, 2.0, 0.0], rot: [0.0, 0.0, 0.0], boxes: &[IafBox { u: 40.0, v: 16.0, pos: [-3.0, -2.0, -2.0], size: [4.0, 12.0, 4.0], inflate: 0.5, mirror: false }], children: &[
        IafPartSpec { name: "spineR1", pivot: [-1.0, -2.7, 0.0], rot: [-0.4915, 0.0, 0.0], boxes: &[IafBox { u: 32.0, v: 40.0, pos: [-0.5, -1.7, -0.5], size: [1.0, 3.0, 1.0], inflate: 0.0, mirror: false }], children: &[] },
        IafPartSpec { name: "spineR2", pivot: [-2.5, -1.6, 0.0], rot: [-0.4915, 0.0, 0.0], boxes: &[IafBox { u: 32.0, v: 40.0, pos: [-0.6, -1.7, -0.5], size: [1.0, 2.0, 1.0], inflate: 0.0, mirror: false }], children: &[] }
    ] },
    IafPartSpec { name: "left_arm", pivot: [5.0, 2.0, 0.0], rot: [0.0, 0.0, 0.0], boxes: &[IafBox { u: 40.0, v: 16.0, pos: [-1.0, -2.0, -2.0], size: [4.0, 12.0, 4.0], inflate: 0.5, mirror: true }], children: &[
        IafPartSpec { name: "spineL1", pivot: [1.0, -2.7, 0.0], rot: [-0.4915, 0.0, 0.0], boxes: &[IafBox { u: 32.0, v: 40.0, pos: [-0.5, -1.7, -0.5], size: [1.0, 3.0, 1.0], inflate: 0.0, mirror: false }], children: &[] },
        IafPartSpec { name: "spineL2", pivot: [2.5, -1.6, 0.0], rot: [-0.4915, 0.0, 0.0], boxes: &[IafBox { u: 32.0, v: 40.0, pos: [-0.4, -1.7, -0.5], size: [1.0, 2.0, 1.0], inflate: 0.0, mirror: false }], children: &[] }
    ] },
    IafPartSpec { name: "right_leg", pivot: [-1.9, 12.0, 0.0], rot: [0.0, 0.0, 0.0], boxes: &[IafBox { u: 0.0, v: 16.0, pos: [-2.0, -2.0, -2.0], size: [4.0, 12.0, 4.0], inflate: 0.0, mirror: false }], children: &[] },
    IafPartSpec { name: "left_leg", pivot: [1.9, 12.0, 0.0], rot: [0.0, 0.0, 0.0], boxes: &[IafBox { u: 0.0, v: 16.0, pos: [-2.0, -2.0, -2.0], size: [4.0, 12.0, 4.0], inflate: 0.0, mirror: true }], children: &[] },
];
const ARMOR_DEATHWORM_TEX: [f32; 2] = [64.0, 64.0];

static ARMOR_DRAGONSTEEL_FIRE_SPEC: &[IafPartSpec] = &[
    IafPartSpec { name: "head", pivot: [0.0, 0.0, 0.0], rot: [0.0, 0.0, 0.0], boxes: &[IafBox { u: 0.0, v: 0.0, pos: [-4.0, -8.0, -4.0], size: [8.0, 8.0, 8.0], inflate: 0.5, mirror: false }], children: &[
        IafPartSpec { name: "HornR", pivot: [-2.5, -7.9, -4.2], rot: [0.4302, -0.1571, 0.0], boxes: &[IafBox { u: 9.0, v: 39.0, pos: [-1.0, -0.5, 0.0], size: [2.0, 2.0, 4.0], inflate: 0.0, mirror: false }], children: &[
            IafPartSpec { name: "HornR2", pivot: [0.0, 0.3, 3.6], rot: [-0.3391, 0.0, 0.0], boxes: &[IafBox { u: 9.0, v: 38.0, pos: [-1.0, -0.8, 0.0], size: [2.0, 2.0, 5.0], inflate: 0.0, mirror: false }], children: &[
                IafPartSpec { name: "HornR3", pivot: [0.0, -0.1, 4.3], rot: [0.5918, 0.0, 0.0], boxes: &[IafBox { u: 24.0, v: 44.0, pos: [-1.0, -0.8, 0.0], size: [2.0, 2.0, 4.0], inflate: 0.0, mirror: true }], children: &[] }
            ] }
        ] },
        IafPartSpec { name: "HornL", pivot: [2.5, -7.9, -4.2], rot: [0.4302, 0.1571, 0.0], boxes: &[IafBox { u: 9.0, v: 39.0, pos: [-1.0, -0.5, 0.0], size: [2.0, 2.0, 4.0], inflate: 0.0, mirror: false }], children: &[
            IafPartSpec { name: "HornL2", pivot: [0.0, 0.3, 3.6], rot: [-0.3391, 0.0, 0.0], boxes: &[IafBox { u: 9.0, v: 38.0, pos: [-1.0, -0.8, 0.0], size: [2.0, 2.0, 5.0], inflate: 0.0, mirror: false }], children: &[
                IafPartSpec { name: "HornL3", pivot: [0.0, -0.1, 4.3], rot: [0.5918, 0.0, 0.0], boxes: &[IafBox { u: 24.0, v: 44.0, pos: [-1.0, -0.8, 0.0], size: [2.0, 2.0, 4.0], inflate: 0.0, mirror: false }], children: &[] }
            ] }
        ] },
        IafPartSpec { name: "HornL4", pivot: [3.2, -7.4, -3.0], rot: [-0.1471, 0.2967, 0.0], boxes: &[IafBox { u: 9.0, v: 38.0, pos: [-1.0, -0.8, 0.0], size: [2.0, 2.0, 5.0], inflate: 0.0, mirror: false }], children: &[
            IafPartSpec { name: "HornL5", pivot: [0.0, -0.1, 4.3], rot: [0.3649, 0.0, 0.0], boxes: &[IafBox { u: 25.0, v: 45.0, pos: [-1.0, -0.8, 0.0], size: [2.0, 2.0, 3.0], inflate: 0.0, mirror: false }], children: &[] }
        ] },
        IafPartSpec { name: "HornR4", pivot: [-3.2, -7.4, -3.0], rot: [-0.1471, -0.2967, 0.0], boxes: &[IafBox { u: 9.0, v: 38.0, pos: [-1.0, -0.8, 0.0], size: [2.0, 2.0, 5.0], inflate: 0.0, mirror: false }], children: &[
            IafPartSpec { name: "HornR5", pivot: [0.0, -0.1, 4.3], rot: [0.3649, 0.0, 0.0], boxes: &[IafBox { u: 25.0, v: 45.0, pos: [-1.0, -0.8, 0.0], size: [2.0, 2.0, 3.0], inflate: 0.0, mirror: true }], children: &[] }
        ] },
        IafPartSpec { name: "visor1", pivot: [0.0, 9.0, 0.2], rot: [0.0, 0.0, 0.0], boxes: &[IafBox { u: 27.0, v: 50.0, pos: [-4.7, -13.3, -4.9], size: [4.0, 5.0, 8.0], inflate: 0.0, mirror: false }], children: &[] },
        IafPartSpec { name: "visor2", pivot: [-0.1, 9.0, 0.2], rot: [0.0, 0.0, 0.0], boxes: &[IafBox { u: 27.0, v: 50.0, pos: [0.8, -13.3, -4.9], size: [4.0, 5.0, 8.0], inflate: 0.0, mirror: true }], children: &[] }
    ] },
    IafPartSpec { name: "body", pivot: [0.0, 0.0, 0.0], rot: [0.0, 0.0, 0.0], boxes: &[IafBox { u: 16.0, v: 16.0, pos: [-4.0, 0.0, -2.0], size: [8.0, 12.0, 4.0], inflate: 0.5, mirror: false }], children: &[] },
    IafPartSpec { name: "right_arm", pivot: [-5.0, 2.0, 0.0], rot: [0.0, 0.0, 0.0], boxes: &[IafBox { u: 40.0, v: 16.0, pos: [-3.0, -2.0, -2.0], size: [4.0, 12.0, 4.0], inflate: 0.5, mirror: false }], children: &[
        IafPartSpec { name: "sleeveRight", pivot: [0.3, -0.3, 0.0], rot: [0.0, 0.0, -0.1222], boxes: &[IafBox { u: 36.0, v: 33.0, pos: [-4.5, -2.1, -2.4], size: [5.0, 6.0, 5.0], inflate: 0.0, mirror: false }], children: &[] }
    ] },
    IafPartSpec { name: "left_arm", pivot: [5.0, 2.0, 0.0], rot: [0.0, 0.0, 0.0], boxes: &[IafBox { u: 40.0, v: 16.0, pos: [-1.0, -2.0, -2.0], size: [4.0, 12.0, 4.0], inflate: 0.5, mirror: true }], children: &[
        IafPartSpec { name: "sleeveLeft", pivot: [-0.7, -0.3, 0.0], rot: [0.0, 0.0, 0.1222], boxes: &[IafBox { u: 36.0, v: 33.0, pos: [-0.5, -2.1, -2.4], size: [5.0, 6.0, 5.0], inflate: 0.0, mirror: true }], children: &[] }
    ] },
    IafPartSpec { name: "right_leg", pivot: [-1.9, 12.0, 0.0], rot: [0.0, 0.0, 0.0], boxes: &[IafBox { u: 0.0, v: 16.0, pos: [-2.0, -2.0, -2.0], size: [4.0, 12.0, 4.0], inflate: 0.0, mirror: false }], children: &[
        IafPartSpec { name: "robeLowerRight", pivot: [0.0, -0.2, 0.0], rot: [0.0, 0.0, 0.0], boxes: &[IafBox { u: 4.0, v: 51.0, pos: [-2.1, 0.0, -2.5], size: [4.0, 7.0, 5.0], inflate: 0.0, mirror: true }], children: &[] }
    ] },
    IafPartSpec { name: "left_leg", pivot: [1.9, 12.0, 0.0], rot: [0.0, 0.0, 0.0], boxes: &[IafBox { u: 0.0, v: 16.0, pos: [-2.0, -2.0, -2.0], size: [4.0, 12.0, 4.0], inflate: 0.0, mirror: true }], children: &[
        IafPartSpec { name: "robeLowerLeft", pivot: [0.0, -0.2, 0.0], rot: [0.0, 0.0, 0.0], boxes: &[IafBox { u: 4.0, v: 51.0, pos: [-1.9, 0.0, -2.5], size: [4.0, 7.0, 5.0], inflate: 0.0, mirror: false }], children: &[] }
    ] },
];
const ARMOR_DRAGONSTEEL_FIRE_TEX: [f32; 2] = [64.0, 64.0];

static ARMOR_DRAGONSTEEL_ICE_SPEC: &[IafPartSpec] = &[
    IafPartSpec { name: "head", pivot: [0.0, 0.0, 0.0], rot: [0.0, 0.0, 0.0], boxes: &[IafBox { u: 0.0, v: 0.0, pos: [-4.0, -8.0, -4.0], size: [8.0, 8.0, 8.0], inflate: 0.5, mirror: false }], children: &[
        IafPartSpec { name: "HornR", pivot: [-2.8, -7.9, -4.2], rot: [0.2731, -0.2443, 0.0], boxes: &[IafBox { u: 9.0, v: 39.0, pos: [-1.0, -0.5, 0.0], size: [2.0, 2.0, 4.0], inflate: 0.0, mirror: false }], children: &[
            IafPartSpec { name: "HornR2", pivot: [0.0, 0.3, 3.6], rot: [-0.0873, 0.0, 0.0], boxes: &[IafBox { u: 9.0, v: 38.0, pos: [-1.0, -0.8, 0.0], size: [2.0, 2.0, 5.0], inflate: 0.0, mirror: true }], children: &[
                IafPartSpec { name: "HornR3", pivot: [0.0, 0.0, 4.3], rot: [0.1745, 0.0, 0.0], boxes: &[IafBox { u: 24.0, v: 44.0, pos: [-1.0, -0.8, 0.0], size: [2.0, 2.0, 4.0], inflate: 0.0, mirror: true }], children: &[] }
            ] }
        ] },
        IafPartSpec { name: "HornL", pivot: [2.8, -7.9, -4.2], rot: [0.2731, 0.2443, 0.0], boxes: &[IafBox { u: 9.0, v: 39.0, pos: [-1.0, -0.5, 0.0], size: [2.0, 2.0, 4.0], inflate: 0.0, mirror: true }], children: &[
            IafPartSpec { name: "HornL2", pivot: [0.0, 0.3, 3.6], rot: [-0.0873, 0.0, 0.0], boxes: &[IafBox { u: 9.0, v: 38.0, pos: [-1.0, -0.8, 0.0], size: [2.0, 2.0, 5.0], inflate: 0.0, mirror: false }], children: &[
                IafPartSpec { name: "HornL3", pivot: [0.0, 0.0, 4.3], rot: [0.1745, 0.0, 0.0], boxes: &[IafBox { u: 24.0, v: 44.0, pos: [-1.0, -0.8, 0.0], size: [2.0, 2.0, 4.0], inflate: 0.0, mirror: false }], children: &[] }
            ] }
        ] },
        IafPartSpec { name: "HornR4", pivot: [-3.2, -6.4, -3.0], rot: [-0.1471, -0.2967, 0.0], boxes: &[IafBox { u: 9.0, v: 38.0, pos: [-1.0, -0.8, 0.0], size: [2.0, 2.0, 5.0], inflate: 0.0, mirror: false }], children: &[
            IafPartSpec { name: "HornR5", pivot: [0.0, 0.0, 4.3], rot: [0.1396, 0.0, 0.0], boxes: &[IafBox { u: 25.0, v: 45.0, pos: [-1.0, -0.8, 0.0], size: [2.0, 2.0, 3.0], inflate: 0.0, mirror: true }], children: &[] }
        ] },
        IafPartSpec { name: "HornL4", pivot: [3.2, -6.4, -3.0], rot: [-0.1471, 0.2967, 0.0], boxes: &[IafBox { u: 9.0, v: 38.0, pos: [-1.0, -0.8, 0.0], size: [2.0, 2.0, 5.0], inflate: 0.0, mirror: false }], children: &[
            IafPartSpec { name: "HornL5", pivot: [0.0, 0.0, 4.3], rot: [0.1396, 0.0, 0.0], boxes: &[IafBox { u: 25.0, v: 45.0, pos: [-1.0, -0.8, 0.0], size: [2.0, 2.0, 3.0], inflate: 0.0, mirror: false }], children: &[] }
        ] },
        IafPartSpec { name: "HornR6", pivot: [-1.1, -7.6, -4.0], rot: [0.5126, -0.1396, 0.0], boxes: &[IafBox { u: 9.0, v: 38.0, pos: [-1.0, -0.8, 0.0], size: [2.0, 2.0, 5.0], inflate: 0.0, mirror: true }], children: &[
            IafPartSpec { name: "HornR7", pivot: [0.0, 0.0, 4.3], rot: [0.1222, 0.0, 0.0], boxes: &[IafBox { u: 25.0, v: 45.0, pos: [-1.0, -0.8, 0.0], size: [2.0, 2.0, 3.0], inflate: 0.0, mirror: true }], children: &[] }
        ] },
        IafPartSpec { name: "HornL6", pivot: [1.1, -7.6, -4.0], rot: [0.5126, 0.1396, 0.0], boxes: &[IafBox { u: 9.0, v: 38.0, pos: [-1.0, -0.8, 0.0], size: [2.0, 2.0, 5.0], inflate: 0.0, mirror: false }], children: &[
            IafPartSpec { name: "HornL7", pivot: [0.0, 0.0, 4.3], rot: [0.1222, 0.0, 0.0], boxes: &[IafBox { u: 25.0, v: 45.0, pos: [-1.0, -0.8, 0.0], size: [2.0, 2.0, 3.0], inflate: 0.0, mirror: false }], children: &[] }
        ] },
        IafPartSpec { name: "visor1", pivot: [0.0, 9.0, 0.2], rot: [0.0, 0.0, 0.0], boxes: &[IafBox { u: 27.0, v: 50.0, pos: [-4.7, -13.3, -4.9], size: [4.0, 5.0, 8.0], inflate: 0.0, mirror: false }], children: &[] },
        IafPartSpec { name: "visor2", pivot: [-0.1, 9.0, 0.2], rot: [0.0, 0.0, 0.0], boxes: &[IafBox { u: 27.0, v: 50.0, pos: [0.8, -13.3, -4.9], size: [4.0, 5.0, 8.0], inflate: 0.0, mirror: true }], children: &[] }
    ] },
    IafPartSpec { name: "body", pivot: [0.0, 0.0, 0.0], rot: [0.0, 0.0, 0.0], boxes: &[IafBox { u: 16.0, v: 16.0, pos: [-4.0, 0.0, -2.0], size: [8.0, 12.0, 4.0], inflate: 0.5, mirror: false }], children: &[] },
    IafPartSpec { name: "right_arm", pivot: [-5.0, 2.0, 0.0], rot: [0.0, 0.0, 0.0], boxes: &[IafBox { u: 40.0, v: 16.0, pos: [-3.0, -2.0, -2.0], size: [4.0, 12.0, 4.0], inflate: 0.5, mirror: false }], children: &[
        IafPartSpec { name: "sleeveRight", pivot: [0.3, -0.3, 0.0], rot: [0.0, 0.0, -0.1222], boxes: &[IafBox { u: 36.0, v: 33.0, pos: [-4.5, -2.1, -2.4], size: [5.0, 4.0, 5.0], inflate: 0.0, mirror: false }], children: &[] }
    ] },
    IafPartSpec { name: "left_arm", pivot: [5.0, 2.0, 0.0], rot: [0.0, 0.0, 0.0], boxes: &[IafBox { u: 40.0, v: 16.0, pos: [-1.0, -2.0, -2.0], size: [4.0, 12.0, 4.0], inflate: 0.5, mirror: true }], children: &[
        IafPartSpec { name: "sleeveLeft", pivot: [-0.7, -0.3, 0.0], rot: [0.0, 0.0, 0.1222], boxes: &[IafBox { u: 36.0, v: 33.0, pos: [-0.5, -2.1, -2.4], size: [5.0, 4.0, 5.0], inflate: 0.0, mirror: true }], children: &[] }
    ] },
    IafPartSpec { name: "right_leg", pivot: [-1.9, 12.0, 0.0], rot: [0.0, 0.0, 0.0], boxes: &[IafBox { u: 0.0, v: 16.0, pos: [-2.0, -2.0, -2.0], size: [4.0, 12.0, 4.0], inflate: 0.0, mirror: false }], children: &[
        IafPartSpec { name: "robeLowerRight", pivot: [0.0, -0.2, 0.0], rot: [0.0, 0.0, 0.0], boxes: &[IafBox { u: 4.0, v: 51.0, pos: [-2.1, 0.0, -2.5], size: [4.0, 7.0, 5.0], inflate: 0.0, mirror: true }], children: &[] }
    ] },
    IafPartSpec { name: "left_leg", pivot: [1.9, 12.0, 0.0], rot: [0.0, 0.0, 0.0], boxes: &[IafBox { u: 0.0, v: 16.0, pos: [-2.0, -2.0, -2.0], size: [4.0, 12.0, 4.0], inflate: 0.0, mirror: true }], children: &[
        IafPartSpec { name: "robeLowerLeft", pivot: [0.0, -0.2, 0.0], rot: [0.0, 0.0, 0.0], boxes: &[IafBox { u: 4.0, v: 51.0, pos: [-1.9, 0.0, -2.5], size: [4.0, 7.0, 5.0], inflate: 0.0, mirror: false }], children: &[] }
    ] },
];
const ARMOR_DRAGONSTEEL_ICE_TEX: [f32; 2] = [64.0, 64.0];

static ARMOR_DRAGONSTEEL_LIGHTNING_SPEC: &[IafPartSpec] = &[
    IafPartSpec { name: "head", pivot: [0.0, 0.0, 0.0], rot: [0.0, 0.0, 0.0], boxes: &[IafBox { u: 0.0, v: 0.0, pos: [-4.0, -8.0, -4.0], size: [8.0, 8.0, 8.0], inflate: 0.5, mirror: false }], children: &[
        IafPartSpec { name: "HornR", pivot: [-2.8, -7.9, -4.2], rot: [0.2731, -0.2443, 0.0], boxes: &[IafBox { u: 9.0, v: 39.0, pos: [-1.0, -0.5, 0.0], size: [2.0, 2.0, 4.0], inflate: 0.0, mirror: false }], children: &[
            IafPartSpec { name: "HornR2_1", pivot: [0.0, 0.3, 3.6], rot: [-0.0873, 0.0, 0.0], boxes: &[IafBox { u: 9.0, v: 38.0, pos: [-1.0, -0.8, 0.0], size: [2.0, 2.0, 5.0], inflate: 0.0, mirror: true }], children: &[
                IafPartSpec { name: "HornR3", pivot: [0.0, 0.0, 4.3], rot: [0.1745, 0.0, 0.0], boxes: &[IafBox { u: 24.0, v: 44.0, pos: [-1.0, -0.8, 0.0], size: [2.0, 2.0, 4.0], inflate: 0.0, mirror: true }], children: &[] }
            ] }
        ] },
        IafPartSpec { name: "HornL", pivot: [2.8, -7.9, -4.2], rot: [0.2731, 0.2443, 0.0], boxes: &[IafBox { u: 9.0, v: 39.0, pos: [-1.0, -0.5, 0.0], size: [2.0, 2.0, 4.0], inflate: 0.0, mirror: true }], children: &[
            IafPartSpec { name: "HornL2_1", pivot: [0.0, 0.3, 3.6], rot: [-0.0873, 0.0, 0.0], boxes: &[IafBox { u: 9.0, v: 38.0, pos: [-1.0, -0.8, 0.0], size: [2.0, 2.0, 5.0], inflate: 0.0, mirror: false }], children: &[
                IafPartSpec { name: "HornL3", pivot: [0.0, 0.0, 4.3], rot: [0.1745, 0.0, 0.0], boxes: &[IafBox { u: 24.0, v: 44.0, pos: [-1.0, -0.8, 0.0], size: [2.0, 2.0, 4.0], inflate: 0.0, mirror: false }], children: &[] }
            ] }
        ] },
        IafPartSpec { name: "HornR2", pivot: [-3.2, -5.4, -4.0], rot: [-0.2519, -0.2967, 0.0], boxes: &[IafBox { u: 9.0, v: 38.0, pos: [-1.0, -0.8, 0.0], size: [2.0, 2.0, 5.0], inflate: 0.0, mirror: false }], children: &[
            IafPartSpec { name: "HornR3_1", pivot: [0.0, 0.0, 4.3], rot: [0.1396, 0.0, 0.0], boxes: &[IafBox { u: 25.0, v: 45.0, pos: [-1.0, -0.8, 0.0], size: [2.0, 2.0, 3.0], inflate: 0.0, mirror: true }], children: &[] }
        ] },
        IafPartSpec { name: "HornL2", pivot: [3.2, -5.4, -4.0], rot: [-0.2519, 0.2967, 0.0], boxes: &[IafBox { u: 9.0, v: 38.0, pos: [-1.0, -0.8, 0.0], size: [2.0, 2.0, 5.0], inflate: 0.0, mirror: false }], children: &[
            IafPartSpec { name: "HornL3_1", pivot: [0.0, 0.0, 4.3], rot: [0.1396, 0.0, 0.0], boxes: &[IafBox { u: 25.0, v: 45.0, pos: [-1.0, -0.8, 0.0], size: [2.0, 2.0, 3.0], inflate: 0.0, mirror: false }], children: &[] }
        ] },
        IafPartSpec { name: "HornR4", pivot: [-3.2, -6.4, -3.0], rot: [0.0, -0.2967, 0.0], boxes: &[IafBox { u: 9.0, v: 38.0, pos: [-1.0, -0.8, 0.0], size: [2.0, 2.0, 5.0], inflate: 0.0, mirror: false }], children: &[
            IafPartSpec { name: "HornR5", pivot: [0.0, 0.0, 4.3], rot: [0.1396, 0.0, 0.0], boxes: &[IafBox { u: 25.0, v: 45.0, pos: [-1.0, -0.8, 0.0], size: [2.0, 2.0, 3.0], inflate: 0.0, mirror: true }], children: &[] }
        ] },
        IafPartSpec { name: "HornL4", pivot: [3.2, -6.4, -3.0], rot: [0.0, 0.2967, 0.0], boxes: &[IafBox { u: 9.0, v: 38.0, pos: [-1.0, -0.8, 0.0], size: [2.0, 2.0, 5.0], inflate: 0.0, mirror: false }], children: &[
            IafPartSpec { name: "HornL5", pivot: [0.0, 0.0, 4.3], rot: [0.1396, 0.0, 0.0], boxes: &[IafBox { u: 25.0, v: 45.0, pos: [-1.0, -0.8, 0.0], size: [2.0, 2.0, 3.0], inflate: 0.0, mirror: false }], children: &[] }
        ] },
        IafPartSpec { name: "visor1", pivot: [0.0, 9.0, 0.2], rot: [0.0, 0.0, 0.0], boxes: &[IafBox { u: 27.0, v: 50.0, pos: [-4.7, -13.3, -4.9], size: [4.0, 5.0, 8.0], inflate: 0.0, mirror: false }], children: &[] },
        IafPartSpec { name: "visor2", pivot: [-0.1, 9.0, 0.2], rot: [0.0, 0.0, 0.0], boxes: &[IafBox { u: 27.0, v: 50.0, pos: [0.8, -13.3, -4.9], size: [4.0, 5.0, 8.0], inflate: 0.0, mirror: true }], children: &[] }
    ] },
    IafPartSpec { name: "body", pivot: [0.0, 0.0, 0.0], rot: [0.0, 0.0, 0.0], boxes: &[IafBox { u: 16.0, v: 16.0, pos: [-4.0, 0.0, -2.0], size: [8.0, 12.0, 4.0], inflate: 0.5, mirror: false }], children: &[] },
    IafPartSpec { name: "right_arm", pivot: [-5.0, 2.0, 0.0], rot: [0.0, 0.0, 0.0], boxes: &[IafBox { u: 40.0, v: 16.0, pos: [-3.0, -2.0, -2.0], size: [4.0, 12.0, 4.0], inflate: 0.5, mirror: false }], children: &[
        IafPartSpec { name: "sleeveRight", pivot: [0.3, -0.3, 0.0], rot: [0.0, 0.0, -0.1222], boxes: &[IafBox { u: 36.0, v: 33.0, pos: [-4.5, -2.1, -2.4], size: [5.0, 4.0, 5.0], inflate: 0.0, mirror: false }], children: &[] }
    ] },
    IafPartSpec { name: "left_arm", pivot: [5.0, 2.0, 0.0], rot: [0.0, 0.0, 0.0], boxes: &[IafBox { u: 40.0, v: 16.0, pos: [-1.0, -2.0, -2.0], size: [4.0, 12.0, 4.0], inflate: 0.5, mirror: true }], children: &[
        IafPartSpec { name: "sleeveLeft", pivot: [-0.7, -0.3, 0.0], rot: [0.0, 0.0, 0.1222], boxes: &[IafBox { u: 36.0, v: 33.0, pos: [-0.5, -2.1, -2.4], size: [5.0, 4.0, 5.0], inflate: 0.0, mirror: true }], children: &[] }
    ] },
    IafPartSpec { name: "right_leg", pivot: [-1.9, 12.0, 0.0], rot: [0.0, 0.0, 0.0], boxes: &[IafBox { u: 0.0, v: 16.0, pos: [-2.0, -2.0, -2.0], size: [4.0, 12.0, 4.0], inflate: 0.0, mirror: false }], children: &[
        IafPartSpec { name: "robeLowerRight", pivot: [0.0, -0.2, 0.0], rot: [0.0, 0.0, 0.0], boxes: &[IafBox { u: 4.0, v: 51.0, pos: [-2.1, 0.0, -2.5], size: [4.0, 7.0, 5.0], inflate: 0.0, mirror: true }], children: &[] }
    ] },
    IafPartSpec { name: "left_leg", pivot: [1.9, 12.0, 0.0], rot: [0.0, 0.0, 0.0], boxes: &[IafBox { u: 0.0, v: 16.0, pos: [-2.0, -2.0, -2.0], size: [4.0, 12.0, 4.0], inflate: 0.0, mirror: true }], children: &[
        IafPartSpec { name: "robeLowerLeft", pivot: [0.0, -0.2, 0.0], rot: [0.0, 0.0, 0.0], boxes: &[IafBox { u: 4.0, v: 51.0, pos: [-1.9, 0.0, -2.5], size: [4.0, 7.0, 5.0], inflate: 0.0, mirror: false }], children: &[] }
    ] },
];
const ARMOR_DRAGONSTEEL_LIGHTNING_TEX: [f32; 2] = [64.0, 64.0];

static ARMOR_FIRE_DRAGONSCALE_SPEC: &[IafPartSpec] = &[
    IafPartSpec { name: "head", pivot: [0.0, 0.0, 0.0], rot: [0.0, 0.0, 0.0], boxes: &[IafBox { u: 0.0, v: 0.0, pos: [-4.0, -8.0, -4.0], size: [8.0, 8.0, 8.0], inflate: 0.5, mirror: false }], children: &[
        IafPartSpec { name: "HornR", pivot: [-3.6, -8.0, 1.0], rot: [0.3142, -0.3316, -0.192], boxes: &[IafBox { u: 48.0, v: 44.0, pos: [-1.0, -0.5, 0.0], size: [2.0, 3.0, 5.0], inflate: 0.0, mirror: false }], children: &[
            IafPartSpec { name: "HornR2", pivot: [0.0, 0.3, 4.5], rot: [-0.075, 0.0, 0.0], boxes: &[IafBox { u: 46.0, v: 36.0, pos: [-0.5, -0.8, 0.0], size: [1.0, 2.0, 5.0], inflate: 0.0, mirror: true }], children: &[] }
        ] },
        IafPartSpec { name: "HornL", pivot: [3.6, -8.0, 1.0], rot: [0.3142, 0.3316, 0.192], boxes: &[IafBox { u: 48.0, v: 44.0, pos: [-1.0, -0.5, 0.0], size: [2.0, 3.0, 5.0], inflate: 0.0, mirror: true }], children: &[
            IafPartSpec { name: "HornL2", pivot: [0.0, 0.3, 4.5], rot: [-0.075, 0.0, 0.0], boxes: &[IafBox { u: 46.0, v: 36.0, pos: [-0.5, -0.8, 0.0], size: [1.0, 2.0, 5.0], inflate: 0.0, mirror: true }], children: &[] }
        ] },
        IafPartSpec { name: "HornR3", pivot: [-4.0, -4.0, 0.7], rot: [-0.0698, -0.4887, -0.0873], boxes: &[IafBox { u: 46.0, v: 36.0, pos: [-0.5, -0.8, 0.0], size: [1.0, 2.0, 5.0], inflate: 0.0, mirror: true }], children: &[] },
        IafPartSpec { name: "HornL3", pivot: [4.0, -4.0, 0.7], rot: [-0.0698, 0.4887, 0.0873], boxes: &[IafBox { u: 46.0, v: 36.0, pos: [-0.5, -0.8, 0.0], size: [1.0, 2.0, 5.0], inflate: 0.0, mirror: true }], children: &[] },
        IafPartSpec { name: "HeadFront", pivot: [0.0, -5.6, 0.0], rot: [0.0456, 0.0, 0.0], boxes: &[IafBox { u: 6.0, v: 44.0, pos: [-3.5, -2.8, -8.8], size: [7.0, 2.0, 5.0], inflate: 0.0, mirror: false }], children: &[
            IafPartSpec { name: "Teeth1", pivot: [0.0, -1.0, 0.0], rot: [0.0, 0.0, 0.0], boxes: &[IafBox { u: 6.0, v: 34.0, pos: [-3.6, 0.1, -8.9], size: [4.0, 1.0, 5.0], inflate: 0.0, mirror: false }], children: &[] },
            IafPartSpec { name: "Teeth2", pivot: [0.0, -1.0, 0.0], rot: [0.0, 0.0, 0.0], boxes: &[IafBox { u: 6.0, v: 34.0, pos: [-0.4, 0.1, -8.9], size: [4.0, 1.0, 5.0], inflate: 0.0, mirror: true }], children: &[] }
        ] },
        IafPartSpec { name: "Jaw", pivot: [0.0, -5.4, 0.0], rot: [-0.0911, 0.0, 0.0], boxes: &[IafBox { u: 6.0, v: 51.0, pos: [-3.5, 4.0, -7.4], size: [7.0, 2.0, 5.0], inflate: 0.0, mirror: false }], children: &[] }
    ] },
    IafPartSpec { name: "body", pivot: [0.0, 0.0, 0.0], rot: [0.0, 0.0, 0.0], boxes: &[IafBox { u: 16.0, v: 16.0, pos: [-4.0, 0.0, -2.0], size: [8.0, 12.0, 4.0], inflate: 0.5, mirror: false }], children: &[
        IafPartSpec { name: "BackSpike1", pivot: [0.0, 0.9, 0.2], rot: [1.1839, 0.0, 0.0], boxes: &[IafBox { u: 0.0, v: 34.0, pos: [-0.5, 0.0, -0.5], size: [1.0, 3.0, 1.0], inflate: 0.0, mirror: false }], children: &[] },
        IafPartSpec { name: "BackSpike2", pivot: [0.0, 3.5, 0.6], rot: [1.1839, 0.0, 0.0], boxes: &[IafBox { u: 0.0, v: 34.0, pos: [-0.5, 0.0, -0.5], size: [1.0, 3.0, 1.0], inflate: 0.0, mirror: false }], children: &[] },
        IafPartSpec { name: "BackSpike3", pivot: [0.0, 6.4, 0.0], rot: [1.1839, 0.0, 0.0], boxes: &[IafBox { u: 0.0, v: 34.0, pos: [-0.5, 0.0, -0.5], size: [1.0, 3.0, 1.0], inflate: 0.0, mirror: false }], children: &[] }
    ] },
    IafPartSpec { name: "right_arm", pivot: [-5.0, 2.0, 0.0], rot: [0.0, 0.0, 0.0], boxes: &[IafBox { u: 40.0, v: 16.0, pos: [-3.0, -2.0, -2.0], size: [4.0, 12.0, 4.0], inflate: 0.5, mirror: false }], children: &[
        IafPartSpec { name: "RightShoulderSpike1", pivot: [-0.5, -1.2, 0.0], rot: [-3.1416, 0.0, -0.1745], boxes: &[IafBox { u: 0.0, v: 34.0, pos: [-0.5, 0.0, -0.5], size: [1.0, 3.0, 1.0], inflate: 0.0, mirror: false }], children: &[] },
        IafPartSpec { name: "RightShoulderSpike2", pivot: [-1.8, -0.1, 0.0], rot: [-3.1416, 0.0, -0.2618], boxes: &[IafBox { u: 0.0, v: 34.0, pos: [-0.5, 0.0, -0.5], size: [1.0, 3.0, 1.0], inflate: 0.0, mirror: false }], children: &[] }
    ] },
    IafPartSpec { name: "left_arm", pivot: [5.0, 2.0, 0.0], rot: [0.0, 0.0, 0.0], boxes: &[IafBox { u: 40.0, v: 16.0, pos: [-1.0, -2.0, -2.0], size: [4.0, 12.0, 4.0], inflate: 0.5, mirror: true }], children: &[
        IafPartSpec { name: "LeftShoulderSpike1", pivot: [0.5, -1.2, 0.0], rot: [-3.1416, 0.0, 0.1745], boxes: &[IafBox { u: 0.0, v: 34.0, pos: [-0.5, 0.0, -0.5], size: [1.0, 3.0, 1.0], inflate: 0.0, mirror: false }], children: &[] },
        IafPartSpec { name: "LeftShoulderSpike2", pivot: [1.8, -0.1, 0.0], rot: [-3.1416, 0.0, 0.2618], boxes: &[IafBox { u: 0.0, v: 34.0, pos: [-0.5, 0.0, -0.5], size: [1.0, 3.0, 1.0], inflate: 0.0, mirror: false }], children: &[] }
    ] },
    IafPartSpec { name: "right_leg", pivot: [-1.9, 12.0, 0.0], rot: [0.0, 0.0, 0.0], boxes: &[IafBox { u: 0.0, v: 16.0, pos: [-2.0, -2.0, -2.0], size: [4.0, 12.0, 4.0], inflate: 0.0, mirror: false }], children: &[
        IafPartSpec { name: "RightLegSpike3", pivot: [-0.8, 0.0, -0.8], rot: [-1.2217, 1.2217, -0.1745], boxes: &[IafBox { u: 0.0, v: 34.0, pos: [-0.5, 0.0, 0.0], size: [1.0, 3.0, 1.0], inflate: 0.0, mirror: false }], children: &[] },
        IafPartSpec { name: "RightLegSpike2", pivot: [-0.7, 3.6, -0.4], rot: [-1.4114, 0.0, 0.0], boxes: &[IafBox { u: 0.0, v: 34.0, pos: [-0.5, 0.0, 0.0], size: [1.0, 3.0, 1.0], inflate: 0.0, mirror: false }], children: &[] },
        IafPartSpec { name: "RightLegSpike", pivot: [0.0, 5.0, 0.4], rot: [-1.4114, 0.0, 0.0], boxes: &[IafBox { u: 0.0, v: 34.0, pos: [-0.5, 0.0, 0.0], size: [1.0, 3.0, 1.0], inflate: 0.0, mirror: false }], children: &[] }
    ] },
    IafPartSpec { name: "left_leg", pivot: [1.9, 12.0, 0.0], rot: [0.0, 0.0, 0.0], boxes: &[IafBox { u: 0.0, v: 16.0, pos: [-2.0, -2.0, -2.0], size: [4.0, 12.0, 4.0], inflate: 0.0, mirror: true }], children: &[
        IafPartSpec { name: "LeftLegSpike3", pivot: [0.8, 0.0, -0.8], rot: [-1.2217, -1.2217, 0.1745], boxes: &[IafBox { u: 0.0, v: 34.0, pos: [-0.5, 0.0, 0.0], size: [1.0, 3.0, 1.0], inflate: 0.0, mirror: false }], children: &[] },
        IafPartSpec { name: "LeftLegSpike2", pivot: [0.7, 3.6, -0.4], rot: [-1.4114, 0.0, 0.0], boxes: &[IafBox { u: 0.0, v: 34.0, pos: [-0.5, 0.0, 0.0], size: [1.0, 3.0, 1.0], inflate: 0.0, mirror: false }], children: &[] },
        IafPartSpec { name: "LeftLegSpike", pivot: [0.0, 5.0, 0.4], rot: [-1.4114, 0.0, 0.0], boxes: &[IafBox { u: 0.0, v: 34.0, pos: [-0.5, 0.0, 0.0], size: [1.0, 3.0, 1.0], inflate: 0.0, mirror: false }], children: &[] }
    ] },
];
const ARMOR_FIRE_DRAGONSCALE_TEX: [f32; 2] = [64.0, 64.0];

static ARMOR_ICE_DRAGONSCALE_SPEC: &[IafPartSpec] = &[
    IafPartSpec { name: "head", pivot: [0.0, 0.0, 0.0], rot: [0.0, 0.0, 0.0], boxes: &[IafBox { u: 0.0, v: 0.0, pos: [-4.0, -8.0, -4.0], size: [8.0, 8.0, 8.0], inflate: 0.5, mirror: false }], children: &[
        IafPartSpec { name: "HornR", pivot: [-3.6, -8.0, 1.0], rot: [0.3142, -0.3316, -0.192], boxes: &[IafBox { u: 48.0, v: 44.0, pos: [-1.0, -0.5, 0.0], size: [2.0, 3.0, 5.0], inflate: 0.0, mirror: false }], children: &[
            IafPartSpec { name: "HornR2", pivot: [0.0, 0.3, 4.5], rot: [-0.075, 0.0, 0.0], boxes: &[IafBox { u: 46.0, v: 36.0, pos: [-0.5, -0.8, 0.0], size: [1.0, 2.0, 5.0], inflate: 0.0, mirror: true }], children: &[] }
        ] },
        IafPartSpec { name: "HornL", pivot: [3.6, -8.0, 1.0], rot: [0.3142, 0.3316, 0.192], boxes: &[IafBox { u: 48.0, v: 44.0, pos: [-1.0, -0.5, 0.0], size: [2.0, 3.0, 5.0], inflate: 0.0, mirror: true }], children: &[
            IafPartSpec { name: "HornL2", pivot: [0.0, 0.3, 4.5], rot: [-0.075, 0.0, 0.0], boxes: &[IafBox { u: 46.0, v: 36.0, pos: [-0.5, -0.8, 0.0], size: [1.0, 2.0, 5.0], inflate: 0.0, mirror: true }], children: &[] }
        ] },
        IafPartSpec { name: "HornR3", pivot: [-4.0, -4.0, 0.7], rot: [-0.0698, -0.4887, -0.0873], boxes: &[IafBox { u: 46.0, v: 36.0, pos: [-0.5, -0.8, 0.0], size: [1.0, 2.0, 5.0], inflate: 0.0, mirror: true }], children: &[] },
        IafPartSpec { name: "HornL3", pivot: [4.0, -4.0, 0.7], rot: [-0.0698, 0.4887, 0.0873], boxes: &[IafBox { u: 46.0, v: 36.0, pos: [-0.5, -0.8, 0.0], size: [1.0, 2.0, 5.0], inflate: 0.0, mirror: true }], children: &[] },
        IafPartSpec { name: "HornR4", pivot: [-1.0, -7.5, 1.9], rot: [0.4538, -0.3142, -0.0349], boxes: &[IafBox { u: 46.0, v: 36.0, pos: [-0.5, -0.8, 0.0], size: [1.0, 2.0, 5.0], inflate: 0.0, mirror: true }], children: &[] },
        IafPartSpec { name: "HornL4", pivot: [1.0, -7.5, 1.9], rot: [0.4538, 0.3142, 0.0349], boxes: &[IafBox { u: 46.0, v: 36.0, pos: [-0.5, -0.8, 0.0], size: [1.0, 2.0, 5.0], inflate: 0.0, mirror: true }], children: &[] },
        IafPartSpec { name: "HeadFront", pivot: [0.0, -5.6, 0.0], rot: [0.0456, 0.0, 0.0], boxes: &[IafBox { u: 6.0, v: 44.0, pos: [-3.5, -2.8, -8.8], size: [7.0, 2.0, 5.0], inflate: 0.0, mirror: false }], children: &[] },
        IafPartSpec { name: "Jaw", pivot: [0.0, -5.4, 0.0], rot: [-0.0911, 0.0, 0.0], boxes: &[IafBox { u: 6.0, v: 51.0, pos: [-3.5, 4.0, -7.4], size: [7.0, 2.0, 5.0], inflate: 0.0, mirror: false }], children: &[
            IafPartSpec { name: "Teeth1", pivot: [0.0, 3.0, 1.4], rot: [0.0, 0.0, 0.0], boxes: &[IafBox { u: 6.0, v: 34.0, pos: [-3.6, 0.1, -8.9], size: [4.0, 1.0, 5.0], inflate: 0.0, mirror: false }], children: &[] },
            IafPartSpec { name: "Teeth2", pivot: [0.0, 3.0, 1.4], rot: [0.0, 0.0, 0.0], boxes: &[IafBox { u: 6.0, v: 34.0, pos: [-0.4, 0.1, -8.9], size: [4.0, 1.0, 5.0], inflate: 0.0, mirror: true }], children: &[] }
        ] }
    ] },
    IafPartSpec { name: "body", pivot: [0.0, 0.0, 0.0], rot: [0.0, 0.0, 0.0], boxes: &[IafBox { u: 16.0, v: 16.0, pos: [-4.0, 0.0, -2.0], size: [8.0, 12.0, 4.0], inflate: 0.5, mirror: false }], children: &[
        IafPartSpec { name: "BackSpike1", pivot: [0.0, 0.9, 0.2], rot: [1.1839, 0.0, 0.0], boxes: &[IafBox { u: 0.0, v: 34.0, pos: [-0.5, 0.0, -0.5], size: [1.0, 3.0, 1.0], inflate: 0.0, mirror: false }], children: &[] },
        IafPartSpec { name: "BackSpike2", pivot: [0.0, 3.5, 0.6], rot: [1.1839, 0.0, 0.0], boxes: &[IafBox { u: 0.0, v: 34.0, pos: [-0.5, 0.0, -0.5], size: [1.0, 3.0, 1.0], inflate: 0.0, mirror: false }], children: &[] },
        IafPartSpec { name: "BackSpike3", pivot: [0.0, 6.4, 0.0], rot: [1.1839, 0.0, 0.0], boxes: &[IafBox { u: 0.0, v: 34.0, pos: [-0.5, 0.0, -0.5], size: [1.0, 3.0, 1.0], inflate: 0.0, mirror: false }], children: &[] }
    ] },
    IafPartSpec { name: "right_arm", pivot: [-5.0, 2.0, 0.0], rot: [0.0, 0.0, 0.0], boxes: &[IafBox { u: 40.0, v: 16.0, pos: [-3.0, -2.0, -2.0], size: [4.0, 12.0, 4.0], inflate: 0.5, mirror: false }], children: &[
        IafPartSpec { name: "RightShoulderSpike1", pivot: [-0.5, -1.2, 0.0], rot: [-3.1416, 0.0, -0.1745], boxes: &[IafBox { u: 0.0, v: 34.0, pos: [-0.5, 0.0, -0.5], size: [1.0, 3.0, 1.0], inflate: 0.0, mirror: false }], children: &[] },
        IafPartSpec { name: "RightShoulderSpike2", pivot: [-1.8, -0.1, 0.0], rot: [-3.1416, 0.0, -0.2618], boxes: &[IafBox { u: 0.0, v: 34.0, pos: [-0.5, 0.0, -0.5], size: [1.0, 3.0, 1.0], inflate: 0.0, mirror: false }], children: &[] }
    ] },
    IafPartSpec { name: "left_arm", pivot: [5.0, 2.0, 0.0], rot: [0.0, 0.0, 0.0], boxes: &[IafBox { u: 40.0, v: 16.0, pos: [-1.0, -2.0, -2.0], size: [4.0, 12.0, 4.0], inflate: 0.5, mirror: true }], children: &[
        IafPartSpec { name: "LeftShoulderSpike1", pivot: [0.5, -1.2, 0.0], rot: [-3.1416, 0.0, 0.1745], boxes: &[IafBox { u: 0.0, v: 34.0, pos: [-0.5, 0.0, -0.5], size: [1.0, 3.0, 1.0], inflate: 0.0, mirror: false }], children: &[] },
        IafPartSpec { name: "LeftShoulderSpike2", pivot: [1.8, -0.1, 0.0], rot: [-3.1416, 0.0, 0.2618], boxes: &[IafBox { u: 0.0, v: 34.0, pos: [-0.5, 0.0, -0.5], size: [1.0, 3.0, 1.0], inflate: 0.0, mirror: false }], children: &[] }
    ] },
    IafPartSpec { name: "right_leg", pivot: [-1.9, 12.0, 0.0], rot: [0.0, 0.0, 0.0], boxes: &[IafBox { u: 0.0, v: 16.0, pos: [-2.0, -2.0, -2.0], size: [4.0, 12.0, 4.0], inflate: 0.0, mirror: false }], children: &[
        IafPartSpec { name: "RightLegSpike3", pivot: [-0.8, 0.0, -0.8], rot: [-1.2217, 1.2217, -0.1745], boxes: &[IafBox { u: 0.0, v: 34.0, pos: [-0.5, 0.0, 0.0], size: [1.0, 3.0, 1.0], inflate: 0.0, mirror: false }], children: &[] },
        IafPartSpec { name: "RightLegSpike2", pivot: [-0.7, 3.6, -0.4], rot: [-1.4114, 0.0, 0.0], boxes: &[IafBox { u: 0.0, v: 34.0, pos: [-0.5, 0.0, 0.0], size: [1.0, 3.0, 1.0], inflate: 0.0, mirror: false }], children: &[] },
        IafPartSpec { name: "RightLegSpike", pivot: [0.0, 5.0, 0.4], rot: [-1.4114, 0.0, 0.0], boxes: &[IafBox { u: 0.0, v: 34.0, pos: [-0.5, 0.0, 0.0], size: [1.0, 3.0, 1.0], inflate: 0.0, mirror: false }], children: &[] }
    ] },
    IafPartSpec { name: "left_leg", pivot: [1.9, 12.0, 0.0], rot: [0.0, 0.0, 0.0], boxes: &[IafBox { u: 0.0, v: 16.0, pos: [-2.0, -2.0, -2.0], size: [4.0, 12.0, 4.0], inflate: 0.0, mirror: true }], children: &[
        IafPartSpec { name: "LeftLegSpike3", pivot: [0.8, 0.0, -0.8], rot: [-1.2217, -1.2217, 0.1745], boxes: &[IafBox { u: 0.0, v: 34.0, pos: [-0.5, 0.0, 0.0], size: [1.0, 3.0, 1.0], inflate: 0.0, mirror: false }], children: &[] },
        IafPartSpec { name: "LeftLegSpike2", pivot: [0.7, 3.6, -0.4], rot: [-1.4114, 0.0, 0.0], boxes: &[IafBox { u: 0.0, v: 34.0, pos: [-0.5, 0.0, 0.0], size: [1.0, 3.0, 1.0], inflate: 0.0, mirror: false }], children: &[] },
        IafPartSpec { name: "LeftLegSpike", pivot: [0.0, 5.0, 0.4], rot: [-1.4114, 0.0, 0.0], boxes: &[IafBox { u: 0.0, v: 34.0, pos: [-0.5, 0.0, 0.0], size: [1.0, 3.0, 1.0], inflate: 0.0, mirror: false }], children: &[] }
    ] },
];
const ARMOR_ICE_DRAGONSCALE_TEX: [f32; 2] = [64.0, 64.0];

static ARMOR_LIGHTNING_DRAGONSCALE_SPEC: &[IafPartSpec] = &[
    IafPartSpec { name: "head", pivot: [0.0, 0.0, 0.0], rot: [0.0, 0.0, 0.0], boxes: &[IafBox { u: 0.0, v: 0.0, pos: [-4.0, -8.0, -4.0], size: [8.0, 8.0, 8.0], inflate: 0.5, mirror: false }], children: &[
        IafPartSpec { name: "HornR", pivot: [-3.6, -8.0, 0.0], rot: [0.4363, -0.3316, -0.192], boxes: &[IafBox { u: 48.0, v: 44.0, pos: [-1.0, -0.5, 0.0], size: [2.0, 3.0, 5.0], inflate: 0.0, mirror: false }], children: &[
            IafPartSpec { name: "HornR2", pivot: [0.0, 0.3, 4.5], rot: [-0.075, 0.5009, 0.0], boxes: &[IafBox { u: 46.0, v: 36.0, pos: [-0.5, -0.8, 0.0], size: [1.0, 2.0, 5.0], inflate: 0.0, mirror: true }], children: &[] }
        ] },
        IafPartSpec { name: "HornL", pivot: [3.6, -8.0, 0.0], rot: [0.4363, 0.3316, 0.192], boxes: &[IafBox { u: 48.0, v: 44.0, pos: [-1.0, -0.5, 0.0], size: [2.0, 3.0, 5.0], inflate: 0.0, mirror: true }], children: &[
            IafPartSpec { name: "HornL2", pivot: [0.0, 0.3, 4.5], rot: [-0.075, -0.5009, 0.0], boxes: &[IafBox { u: 46.0, v: 36.0, pos: [-0.5, -0.8, 0.0], size: [1.0, 2.0, 5.0], inflate: 0.0, mirror: true }], children: &[] }
        ] },
        IafPartSpec { name: "HornR3", pivot: [-4.0, -3.0, 0.7], rot: [-0.0698, -0.4887, -0.0873], boxes: &[IafBox { u: 47.0, v: 37.0, pos: [-0.5, -0.8, 0.0], size: [1.0, 2.0, 4.0], inflate: 0.0, mirror: true }], children: &[] },
        IafPartSpec { name: "HornL3", pivot: [4.0, -3.0, 0.7], rot: [-0.0698, 0.4887, 0.0873], boxes: &[IafBox { u: 47.0, v: 37.0, pos: [-0.5, -0.8, 0.0], size: [1.0, 2.0, 4.0], inflate: 0.0, mirror: true }], children: &[] },
        IafPartSpec { name: "HeadFront", pivot: [0.0, -5.6, 0.0], rot: [0.0456, 0.0, 0.0], boxes: &[IafBox { u: 6.0, v: 44.0, pos: [-3.5, -2.8, -8.8], size: [7.0, 2.0, 5.0], inflate: 0.0, mirror: false }], children: &[
            IafPartSpec { name: "Teeth2", pivot: [0.0, -1.0, 0.0], rot: [0.0, 0.0, 0.0], boxes: &[IafBox { u: 6.0, v: 34.0, pos: [-0.4, 0.1, -8.9], size: [4.0, 1.0, 5.0], inflate: 0.0, mirror: true }], children: &[] }
        ] },
        IafPartSpec { name: "Jaw", pivot: [0.0, -5.4, 0.0], rot: [-0.0911, 0.0, 0.0], boxes: &[IafBox { u: 6.0, v: 51.0, pos: [-3.5, 4.0, -7.4], size: [7.0, 2.0, 5.0], inflate: 0.0, mirror: false }], children: &[
            IafPartSpec { name: "Teeth3", pivot: [0.0, 3.0, 1.4], rot: [0.0, 0.0, 0.0], boxes: &[IafBox { u: 6.0, v: 34.0, pos: [-3.6, 0.1, -8.9], size: [4.0, 1.0, 5.0], inflate: 0.0, mirror: false }], children: &[] },
            IafPartSpec { name: "Teeth4", pivot: [0.0, 3.0, 1.4], rot: [0.0, 0.0, 0.0], boxes: &[IafBox { u: 6.0, v: 34.0, pos: [-0.4, 0.1, -8.9], size: [4.0, 1.0, 5.0], inflate: 0.0, mirror: true }], children: &[] }
        ] },
        IafPartSpec { name: "HornR4", pivot: [-4.0, -5.1, 0.1], rot: [0.1222, -0.3142, -0.0349], boxes: &[IafBox { u: 46.0, v: 36.0, pos: [-0.5, -0.8, 0.0], size: [1.0, 2.0, 5.0], inflate: 0.0, mirror: true }], children: &[] },
        IafPartSpec { name: "HornL4", pivot: [4.0, -5.1, -0.1], rot: [0.1222, 0.3142, 0.0349], boxes: &[IafBox { u: 46.0, v: 36.0, pos: [-0.5, -0.8, 0.0], size: [1.0, 2.0, 5.0], inflate: 0.0, mirror: true }], children: &[] },
        IafPartSpec { name: "Teeth1", pivot: [0.0, -6.2, 0.0], rot: [0.0, 0.0, 0.0], boxes: &[IafBox { u: 6.0, v: 34.0, pos: [-3.6, 0.1, -8.9], size: [4.0, 1.0, 5.0], inflate: 0.0, mirror: false }], children: &[] }
    ] },
    IafPartSpec { name: "body", pivot: [0.0, 0.0, 0.0], rot: [0.0, 0.0, 0.0], boxes: &[IafBox { u: 16.0, v: 16.0, pos: [-4.0, 0.0, -2.0], size: [8.0, 12.0, 4.0], inflate: 0.5, mirror: false }], children: &[
        IafPartSpec { name: "BackSpike1", pivot: [0.0, 0.9, 0.2], rot: [1.1839, 0.0, 0.0], boxes: &[IafBox { u: 0.0, v: 34.0, pos: [-0.5, 0.0, -0.5], size: [1.0, 3.0, 1.0], inflate: 0.0, mirror: false }], children: &[] },
        IafPartSpec { name: "BackSpike2", pivot: [0.0, 3.5, 0.6], rot: [1.1839, 0.0, 0.0], boxes: &[IafBox { u: 0.0, v: 34.0, pos: [-0.5, 0.0, -0.5], size: [1.0, 3.0, 1.0], inflate: 0.0, mirror: false }], children: &[] },
        IafPartSpec { name: "BackSpike3", pivot: [0.0, 6.4, 0.0], rot: [1.1839, 0.0, 0.0], boxes: &[IafBox { u: 0.0, v: 34.0, pos: [-0.5, 0.0, -0.5], size: [1.0, 3.0, 1.0], inflate: 0.0, mirror: false }], children: &[] }
    ] },
    IafPartSpec { name: "right_arm", pivot: [-5.0, 2.0, 0.0], rot: [0.0, 0.0, 0.0], boxes: &[IafBox { u: 40.0, v: 16.0, pos: [-3.0, -2.0, -2.0], size: [4.0, 12.0, 4.0], inflate: 0.5, mirror: false }], children: &[
        IafPartSpec { name: "RightShoulderSpike1", pivot: [-0.5, -1.2, 0.0], rot: [-3.1416, 0.0, -0.1745], boxes: &[IafBox { u: 0.0, v: 34.0, pos: [-0.5, 0.0, -0.5], size: [1.0, 3.0, 1.0], inflate: 0.0, mirror: false }], children: &[] },
        IafPartSpec { name: "RightShoulderSpike2", pivot: [-1.8, -0.1, 0.0], rot: [-3.1416, 0.0, -0.2618], boxes: &[IafBox { u: 0.0, v: 34.0, pos: [-0.5, 0.0, -0.5], size: [1.0, 3.0, 1.0], inflate: 0.0, mirror: false }], children: &[] }
    ] },
    IafPartSpec { name: "left_arm", pivot: [5.0, 2.0, 0.0], rot: [0.0, 0.0, 0.0], boxes: &[IafBox { u: 40.0, v: 16.0, pos: [-1.0, -2.0, -2.0], size: [4.0, 12.0, 4.0], inflate: 0.5, mirror: true }], children: &[
        IafPartSpec { name: "LeftShoulderSpike1", pivot: [0.5, -1.2, 0.0], rot: [-3.1416, 0.0, 0.1745], boxes: &[IafBox { u: 0.0, v: 34.0, pos: [-0.5, 0.0, -0.5], size: [1.0, 3.0, 1.0], inflate: 0.0, mirror: false }], children: &[] },
        IafPartSpec { name: "LeftShoulderSpike2", pivot: [1.8, -0.1, 0.0], rot: [-3.1416, 0.0, 0.2618], boxes: &[IafBox { u: 0.0, v: 34.0, pos: [-0.5, 0.0, -0.5], size: [1.0, 3.0, 1.0], inflate: 0.0, mirror: false }], children: &[] }
    ] },
    IafPartSpec { name: "right_leg", pivot: [-1.9, 12.0, 0.0], rot: [0.0, 0.0, 0.0], boxes: &[IafBox { u: 0.0, v: 16.0, pos: [-2.0, -2.0, -2.0], size: [4.0, 12.0, 4.0], inflate: 0.0, mirror: false }], children: &[
        IafPartSpec { name: "RightLegSpike3", pivot: [-0.8, 0.0, -0.8], rot: [-1.2217, 1.2217, -0.1745], boxes: &[IafBox { u: 0.0, v: 34.0, pos: [-0.5, 0.0, 0.0], size: [1.0, 3.0, 1.0], inflate: 0.0, mirror: false }], children: &[] },
        IafPartSpec { name: "RightLegSpike2", pivot: [-0.7, 3.6, -0.4], rot: [-1.4114, 0.0, 0.0], boxes: &[IafBox { u: 0.0, v: 34.0, pos: [-0.5, 0.0, 0.0], size: [1.0, 3.0, 1.0], inflate: 0.0, mirror: false }], children: &[] },
        IafPartSpec { name: "RightLegSpike", pivot: [0.0, 5.0, 0.4], rot: [-1.4114, 0.0, 0.0], boxes: &[IafBox { u: 0.0, v: 34.0, pos: [-0.5, 0.0, 0.0], size: [1.0, 3.0, 1.0], inflate: 0.0, mirror: false }], children: &[] }
    ] },
    IafPartSpec { name: "left_leg", pivot: [1.9, 12.0, 0.0], rot: [0.0, 0.0, 0.0], boxes: &[IafBox { u: 0.0, v: 16.0, pos: [-2.0, -2.0, -2.0], size: [4.0, 12.0, 4.0], inflate: 0.0, mirror: true }], children: &[
        IafPartSpec { name: "LeftLegSpike3", pivot: [0.8, 0.0, -0.8], rot: [-1.2217, -1.2217, 0.1745], boxes: &[IafBox { u: 0.0, v: 34.0, pos: [-0.5, 0.0, 0.0], size: [1.0, 3.0, 1.0], inflate: 0.0, mirror: false }], children: &[] },
        IafPartSpec { name: "LeftLegSpike2", pivot: [0.7, 3.6, -0.4], rot: [-1.4114, 0.0, 0.0], boxes: &[IafBox { u: 0.0, v: 34.0, pos: [-0.5, 0.0, 0.0], size: [1.0, 3.0, 1.0], inflate: 0.0, mirror: false }], children: &[] },
        IafPartSpec { name: "LeftLegSpike", pivot: [0.0, 5.0, 0.4], rot: [-1.4114, 0.0, 0.0], boxes: &[IafBox { u: 0.0, v: 34.0, pos: [-0.5, 0.0, 0.0], size: [1.0, 3.0, 1.0], inflate: 0.0, mirror: false }], children: &[] }
    ] },
];
const ARMOR_LIGHTNING_DRAGONSCALE_TEX: [f32; 2] = [64.0, 64.0];

static ARMOR_SEA_SERPENT_SPEC: &[IafPartSpec] = &[
    IafPartSpec { name: "head", pivot: [0.0, 0.0, 0.0], rot: [0.0, 0.0, 0.0], boxes: &[IafBox { u: 32.0, v: 0.0, pos: [-4.0, -8.0, -4.0], size: [8.0, 8.0, 8.0], inflate: 0.0, mirror: false }], children: &[
        IafPartSpec { name: "headFin", pivot: [-3.5, -8.8, 3.5], rot: [3.1416, -0.5236, 0.0], boxes: &[IafBox { u: 0.0, v: 32.0, pos: [-0.5, -8.4, -7.9], size: [1.0, 16.0, 14.0], inflate: 0.0, mirror: false }], children: &[] },
        IafPartSpec { name: "headFin2", pivot: [3.5, -8.8, 3.5], rot: [3.1416, 0.5236, 0.0], boxes: &[IafBox { u: 0.0, v: 32.0, pos: [-0.5, -8.4, -7.9], size: [1.0, 16.0, 14.0], inflate: 0.0, mirror: true }], children: &[] }
    ] },
    IafPartSpec { name: "body", pivot: [0.0, 0.0, 0.0], rot: [0.0, 0.0, 0.0], boxes: &[IafBox { u: 16.0, v: 16.0, pos: [-4.0, 0.0, -2.0], size: [8.0, 12.0, 4.0], inflate: 0.5, mirror: false }], children: &[] },
    IafPartSpec { name: "right_arm", pivot: [-5.0, 2.0, 0.0], rot: [0.0, 0.0, 0.0], boxes: &[IafBox { u: 40.0, v: 16.0, pos: [-3.0, -2.0, -2.0], size: [4.0, 12.0, 4.0], inflate: 0.5, mirror: false }], children: &[
        IafPartSpec { name: "armFinR", pivot: [-1.5, 4.0, -0.4], rot: [3.1416, -1.309, -0.0035], boxes: &[IafBox { u: 30.0, v: 32.0, pos: [-0.5, -5.4, -6.0], size: [1.0, 7.0, 5.0], inflate: 0.0, mirror: false }], children: &[] },
        IafPartSpec { name: "shoulderR", pivot: [0.0, -0.5, 0.0], rot: [0.0, 0.0, 0.0], boxes: &[IafBox { u: 38.0, v: 46.0, pos: [-3.5, -2.0, -2.5], size: [5.0, 12.0, 5.0], inflate: 0.0, mirror: false }], children: &[] }
    ] },
    IafPartSpec { name: "left_arm", pivot: [5.0, 2.0, 0.0], rot: [0.0, 0.0, 0.0], boxes: &[IafBox { u: 40.0, v: 16.0, pos: [-1.0, -2.0, -2.0], size: [4.0, 12.0, 4.0], inflate: 0.5, mirror: true }], children: &[
        IafPartSpec { name: "armFinL", pivot: [1.5, 4.0, -0.4], rot: [3.1416, 1.309, 0.0], boxes: &[IafBox { u: 30.0, v: 32.0, pos: [-0.5, -5.4, -6.0], size: [1.0, 7.0, 5.0], inflate: 0.0, mirror: true }], children: &[] },
        IafPartSpec { name: "shoulderL", pivot: [0.0, -0.5, 0.0], rot: [0.0, 0.0, 0.0], boxes: &[IafBox { u: 38.0, v: 46.0, pos: [-1.5, -2.0, -2.5], size: [5.0, 12.0, 5.0], inflate: 0.0, mirror: true }], children: &[] }
    ] },
    IafPartSpec { name: "right_leg", pivot: [-1.9, 12.0, 0.0], rot: [0.0, 0.0, 0.0], boxes: &[IafBox { u: 0.0, v: 16.0, pos: [-2.0, -2.0, -2.0], size: [4.0, 12.0, 4.0], inflate: 0.0, mirror: false }], children: &[
        IafPartSpec { name: "legFinR", pivot: [-1.5, 5.2, 1.6], rot: [3.1416, -1.309, 0.0], boxes: &[IafBox { u: 45.0, v: 31.0, pos: [-0.5, -5.4, -6.0], size: [1.0, 7.0, 6.0], inflate: 0.0, mirror: false }], children: &[] }
    ] },
    IafPartSpec { name: "left_leg", pivot: [1.9, 12.0, 0.0], rot: [0.0, 0.0, 0.0], boxes: &[IafBox { u: 0.0, v: 16.0, pos: [-2.0, -2.0, -2.0], size: [4.0, 12.0, 4.0], inflate: 0.0, mirror: true }], children: &[
        IafPartSpec { name: "legFinL", pivot: [1.5, 5.2, 1.6], rot: [3.1416, 1.309, 0.0], boxes: &[IafBox { u: 45.0, v: 31.0, pos: [-0.5, -5.4, -6.0], size: [1.0, 7.0, 6.0], inflate: 0.0, mirror: true }], children: &[] }
    ] },
];
const ARMOR_SEA_SERPENT_TEX: [f32; 2] = [64.0, 64.0];

static ARMOR_SILVER_SPEC: &[IafPartSpec] = &[
    IafPartSpec { name: "head", pivot: [0.0, 0.0, 0.0], rot: [0.0, 0.0, 0.0], boxes: &[IafBox { u: 0.0, v: 0.0, pos: [-4.0, -8.0, -4.0], size: [8.0, 8.0, 8.0], inflate: 0.5, mirror: false }], children: &[
        IafPartSpec { name: "faceGuard", pivot: [0.0, -6.6, 1.9], rot: [-0.7285, 0.0, 0.0], boxes: &[IafBox { u: 30.0, v: 47.0, pos: [-4.5, -3.0, -6.1], size: [9.0, 9.0, 8.0], inflate: 0.0, mirror: false }], children: &[] },
        IafPartSpec { name: "helmWingR", pivot: [-3.0, -6.3, 1.3], rot: [0.5236, -0.4363, -0.0524], boxes: &[IafBox { u: 2.0, v: 37.0, pos: [-0.5, -1.0, 0.0], size: [1.0, 4.0, 6.0], inflate: 0.0, mirror: false }], children: &[] },
        IafPartSpec { name: "helmWingL", pivot: [3.0, -6.3, 1.3], rot: [0.5236, 0.4363, 0.0524], boxes: &[IafBox { u: 2.0, v: 37.0, pos: [-0.5, -1.0, 0.0], size: [1.0, 4.0, 6.0], inflate: 0.0, mirror: true }], children: &[] }
    ] },
    IafPartSpec { name: "body", pivot: [0.0, 0.0, 0.0], rot: [0.0, 0.0, 0.0], boxes: &[IafBox { u: 16.0, v: 16.0, pos: [-4.0, 0.0, -2.0], size: [8.0, 12.0, 4.0], inflate: 0.5, mirror: false }], children: &[
        IafPartSpec { name: "crest", pivot: [0.0, -7.9, -0.1], rot: [1.2292, 0.0, 0.0], boxes: &[IafBox { u: 18.0, v: 32.0, pos: [0.0, -0.5, 0.0], size: [1.0, 9.0, 9.0], inflate: 0.0, mirror: false }], children: &[] },
        IafPartSpec { name: "robeLowerBack", pivot: [0.0, 12.0, 0.0], rot: [0.0, 3.1416, 0.0], boxes: &[IafBox { u: 4.0, v: 55.0, pos: [-4.0, 0.0, -2.5], size: [8.0, 8.0, 1.0], inflate: 0.0, mirror: true }], children: &[] },
        IafPartSpec { name: "robeLower", pivot: [0.0, 12.0, 0.0], rot: [0.0, 0.0, 0.0], boxes: &[IafBox { u: 4.0, v: 55.0, pos: [-4.0, 0.0, -2.5], size: [8.0, 8.0, 1.0], inflate: 0.0, mirror: false }], children: &[] }
    ] },
    IafPartSpec { name: "right_arm", pivot: [-5.0, 2.0, 0.0], rot: [0.0, 0.0, 0.0], boxes: &[IafBox { u: 40.0, v: 16.0, pos: [-3.0, -2.0, -2.0], size: [4.0, 12.0, 4.0], inflate: 0.5, mirror: false }], children: &[] },
    IafPartSpec { name: "left_arm", pivot: [5.0, 2.0, 0.0], rot: [0.0, 0.0, 0.0], boxes: &[IafBox { u: 40.0, v: 16.0, pos: [-1.0, -2.0, -2.0], size: [4.0, 12.0, 4.0], inflate: 0.5, mirror: true }], children: &[] },
    IafPartSpec { name: "right_leg", pivot: [-1.9, 12.0, 0.0], rot: [0.0, 0.0, 0.0], boxes: &[IafBox { u: 0.0, v: 16.0, pos: [-2.0, 0.0, -2.0], size: [4.0, 12.0, 4.0], inflate: 0.5, mirror: false }], children: &[] },
    IafPartSpec { name: "left_leg", pivot: [1.9, 12.0, 0.0], rot: [0.0, 0.0, 0.0], boxes: &[IafBox { u: 0.0, v: 16.0, pos: [-2.0, 0.0, -2.0], size: [4.0, 12.0, 4.0], inflate: 0.5, mirror: true }], children: &[] },
];
const ARMOR_SILVER_TEX: [f32; 2] = [64.0, 64.0];

static ARMOR_TROLL_SPEC: &[IafPartSpec] = &[
    IafPartSpec { name: "head", pivot: [0.0, 0.0, 0.0], rot: [0.0, 0.0, 0.0], boxes: &[IafBox { u: 0.0, v: 0.0, pos: [-4.0, -8.0, -4.0], size: [8.0, 8.0, 8.0], inflate: 0.5, mirror: false }], children: &[
        IafPartSpec { name: "hornL", pivot: [3.0, -2.2, -3.0], rot: [-0.7741, 2.9596, -0.2731], boxes: &[IafBox { u: 3.0, v: 41.0, pos: [-1.0, -0.5, 0.0], size: [1.0, 2.0, 5.0], inflate: 0.0, mirror: true }], children: &[
            IafPartSpec { name: "hornL2", pivot: [-0.4, 1.3, 4.5], rot: [1.2748, 0.0, 0.0], boxes: &[IafBox { u: 15.0, v: 50.0, pos: [-0.51, -0.8, 0.0], size: [1.0, 2.0, 7.0], inflate: 0.0, mirror: true }], children: &[] }
        ] },
        IafPartSpec { name: "hornR", pivot: [-3.3, -2.2, -3.0], rot: [-0.7741, -2.9596, 0.2731], boxes: &[IafBox { u: 4.0, v: 41.0, pos: [-0.5, -0.5, 0.0], size: [1.0, 2.0, 5.0], inflate: 0.0, mirror: true }], children: &[
            IafPartSpec { name: "hornR2", pivot: [-0.6, 1.3, 4.5], rot: [1.2748, 0.0, 0.0], boxes: &[IafBox { u: 15.0, v: 50.0, pos: [-0.01, -0.8, 0.0], size: [1.0, 2.0, 7.0], inflate: 0.0, mirror: true }], children: &[] }
        ] }
    ] },
    IafPartSpec { name: "body", pivot: [0.0, 0.0, 0.0], rot: [0.0, 0.0, 0.0], boxes: &[IafBox { u: 16.0, v: 16.0, pos: [-4.0, 0.0, -2.0], size: [8.0, 12.0, 4.0], inflate: 0.5, mirror: false }], children: &[] },
    IafPartSpec { name: "right_arm", pivot: [-5.0, 2.0, 0.0], rot: [0.0, 0.0, 0.0], boxes: &[IafBox { u: 40.0, v: 16.0, pos: [-3.0, -2.0, -2.0], size: [4.0, 12.0, 4.0], inflate: 0.5, mirror: false }], children: &[] },
    IafPartSpec { name: "left_arm", pivot: [5.0, 2.0, 0.0], rot: [0.0, 0.0, 0.0], boxes: &[IafBox { u: 40.0, v: 16.0, pos: [-1.0, -2.0, -2.0], size: [4.0, 12.0, 4.0], inflate: 0.5, mirror: true }], children: &[] },
    IafPartSpec { name: "right_leg", pivot: [-1.9, 12.0, 0.0], rot: [0.0, 0.0, 0.0], boxes: &[IafBox { u: 0.0, v: 16.0, pos: [-2.0, 0.0, -2.0], size: [4.0, 12.0, 4.0], inflate: 0.5, mirror: false }], children: &[] },
    IafPartSpec { name: "left_leg", pivot: [1.9, 12.0, 0.0], rot: [0.0, 0.0, 0.0], boxes: &[IafBox { u: 0.0, v: 16.0, pos: [-2.0, 0.0, -2.0], size: [4.0, 12.0, 4.0], inflate: 0.5, mirror: true }], children: &[] },
];
const ARMOR_TROLL_TEX: [f32; 2] = [64.0, 64.0];

static ARROW_PROJ_SPEC: &[IafPartSpec] = &[
    IafPartSpec { name: "body", pivot: [0.0, 22.0, 0.0], rot: [0.0, 0.0, 0.0], boxes: &[IafBox { u: 0.0, v: 0.0, pos: [-0.5, -0.5, -8.0], size: [1.0, 1.0, 16.0], inflate: 0.0, mirror: false }, IafBox { u: 0.0, v: 4.0, pos: [-2.5, 0.0, 4.0], size: [5.0, 0.2, 4.0], inflate: 0.0, mirror: false }, IafBox { u: 0.0, v: 8.0, pos: [0.0, -2.5, 4.0], size: [0.2, 5.0, 4.0], inflate: 0.0, mirror: false }], children: &[] },
];
const ARROW_PROJ_TEX: [f32; 2] = [32.0, 32.0];

static CHAIN_TIE_SPEC: &[IafPartSpec] = &[
    IafPartSpec { name: "knotRenderer", pivot: [0.0, 0.0, 0.0], rot: [0.0, 0.0, 0.0], boxes: &[IafBox { u: 0.0, v: 0.0, pos: [-4.0, 2.0, -4.0], size: [8.0, 12.0, 8.0], inflate: 1.0, mirror: false }], children: &[] },
];
const CHAIN_TIE_TEX: [f32; 2] = [64.0, 64.0];

static CHARGE_ORB_SPEC: &[IafPartSpec] = &[
    IafPartSpec { name: "body", pivot: [0.0, 18.0, 0.0], rot: [0.0, 0.0, 0.0], boxes: &[IafBox { u: 0.0, v: 0.0, pos: [-4.0, -4.0, -4.0], size: [8.0, 8.0, 8.0], inflate: 0.0, mirror: false }], children: &[] },
];
const CHARGE_ORB_TEX: [f32; 2] = [16.0, 16.0];

static COCKATRICE_SPEC: &[IafPartSpec] = &[
    IafPartSpec { name: "lowerBody", pivot: [0.0, 7.9, -2.5], rot: [-0.1555, 0.0, 0.0], boxes: &[IafBox { u: 65.0, v: 32.0, pos: [-4.0, -1.0, 0.0], size: [8.0, 8.0, 9.0], inflate: 0.0, mirror: false }], children: &[
        IafPartSpec { name: "upperBody", pivot: [0.0, 1.1, -2.0], rot: [0.0911, 0.0, 0.0], boxes: &[IafBox { u: 67.0, v: 5.0, pos: [-3.0, -2.0, -5.0], size: [6.0, 7.0, 8.0], inflate: 0.0, mirror: false }], children: &[
            IafPartSpec { name: "leftUpperArm", pivot: [2.5, 1.3, -3.3], rot: [0.0, 0.2269, -0.8727], boxes: &[IafBox { u: 0.0, v: 20.0, pos: [0.0, -1.0, -1.0], size: [2.0, 5.0, 3.0], inflate: 0.0, mirror: true }], children: &[
                IafPartSpec { name: "leftLowerArm", pivot: [0.9, 3.0, 0.0], rot: [0.7042, 0.0, 0.0], boxes: &[IafBox { u: 0.0, v: 12.0, pos: [-1.0, 0.0, -6.0], size: [2.0, 2.0, 6.0], inflate: 0.0, mirror: true }], children: &[
                    IafPartSpec { name: "leftLowerArmWing", pivot: [0.4, 0.8, 2.4], rot: [0.0136, 0.0, 0.0], boxes: &[IafBox { u: 20.0, v: 9.0, pos: [-0.5, 0.0, -8.0], size: [1.0, 12.0, 8.0], inflate: 0.0, mirror: false }], children: &[] }
                ] },
                IafPartSpec { name: "leftUpperArmWing", pivot: [1.4, 2.7, 1.1], rot: [1.5184, 0.0, 0.0], boxes: &[IafBox { u: 22.0, v: 10.0, pos: [-0.5, 0.0, -3.5], size: [1.0, 4.0, 7.0], inflate: 0.0, mirror: false }], children: &[] }
            ] },
            IafPartSpec { name: "neck", pivot: [0.0, 0.8, -3.5], rot: [-0.4554, 0.0, 0.0], boxes: &[IafBox { u: 29.0, v: 51.0, pos: [-2.0, -2.0, -6.5], size: [4.0, 5.0, 7.0], inflate: 0.0, mirror: false }], children: &[
                IafPartSpec { name: "neck2", pivot: [0.0, 0.3, -5.6], rot: [-0.3187, 0.0, 0.0], boxes: &[IafBox { u: 0.0, v: 47.0, pos: [-2.02, -2.0, -8.0], size: [4.0, 4.0, 8.0], inflate: 0.0, mirror: false }], children: &[
                    IafPartSpec { name: "head", pivot: [0.0, 0.8, -6.03], rot: [1.1383, 0.0, 0.0], boxes: &[IafBox { u: 0.0, v: 0.0, pos: [-2.5, -4.0, -5.0], size: [5.0, 5.0, 6.0], inflate: 0.0, mirror: false }], children: &[
                        IafPartSpec { name: "Wattle", pivot: [0.0, -2.1, -2.03], rot: [-1.5935, 0.0, 0.0], boxes: &[IafBox { u: 47.0, v: 9.0, pos: [-0.5, -1.5, 0.6], size: [1.0, 4.0, 5.0], inflate: 0.0, mirror: true }], children: &[] },
                        IafPartSpec { name: "upperJaw", pivot: [0.0, -1.0, -4.93], rot: [-0.0017, 0.0, 0.0], boxes: &[IafBox { u: 28.0, v: 0.0, pos: [-1.5, -2.4, -4.0], size: [3.0, 3.0, 4.0], inflate: 0.0, mirror: false }], children: &[
                            IafPartSpec { name: "upperJaw_1", pivot: [0.0, -1.0, -3.83], rot: [1.3659, 0.0, 0.0], boxes: &[IafBox { u: 20.0, v: 0.0, pos: [-0.5, -0.5, -2.9], size: [1.0, 1.0, 3.0], inflate: 0.0, mirror: false }], children: &[] }
                        ] },
                        IafPartSpec { name: "Comb1", pivot: [0.0, -2.5, -2.03], rot: [1.2292, 0.0, 0.0], boxes: &[IafBox { u: 38.0, v: 15.0, pos: [-0.5, -1.5, 0.6], size: [1.0, 4.0, 5.0], inflate: 0.0, mirror: true }], children: &[] },
                        IafPartSpec { name: "Comb2", pivot: [0.0, -0.7, -1.03], rot: [1.1383, 0.0, 0.0], boxes: &[IafBox { u: 38.0, v: 15.0, pos: [-0.52, -1.5, 0.6], size: [1.0, 4.0, 5.0], inflate: 0.0, mirror: false }], children: &[] },
                        IafPartSpec { name: "lowerJaw", pivot: [0.0, 0.1, -4.53], rot: [-0.0911, 0.0, 0.0], boxes: &[IafBox { u: 49.0, v: 0.0, pos: [-1.5, -0.5, -4.3], size: [3.0, 1.0, 4.0], inflate: 0.0, mirror: false }], children: &[] }
                    ] }
                ] }
            ] },
            IafPartSpec { name: "RightUpperArm", pivot: [-2.5, 1.3, -3.3], rot: [0.0, -0.2269, 0.8727], boxes: &[IafBox { u: 0.0, v: 20.0, pos: [-2.0, -1.0, -1.0], size: [2.0, 5.0, 3.0], inflate: 0.0, mirror: true }], children: &[
                IafPartSpec { name: "RightLowerArm", pivot: [-0.9, 3.0, 0.0], rot: [0.7042, 0.0, 0.0], boxes: &[IafBox { u: 0.0, v: 12.0, pos: [-1.0, 0.0, -6.0], size: [2.0, 2.0, 6.0], inflate: 0.0, mirror: false }], children: &[
                    IafPartSpec { name: "RightLowerArmWing", pivot: [0.4, 0.8, 2.4], rot: [0.0136, 0.0, 0.0], boxes: &[IafBox { u: 20.0, v: 9.0, pos: [-0.5, 0.0, -8.0], size: [1.0, 12.0, 8.0], inflate: 0.0, mirror: true }], children: &[] }
                ] },
                IafPartSpec { name: "RightUpperArmWing", pivot: [-1.0, 2.7, 1.1], rot: [1.5184, 0.0, 0.0], boxes: &[IafBox { u: 22.0, v: 10.0, pos: [-0.5, 0.0, -3.5], size: [1.0, 4.0, 7.0], inflate: 0.0, mirror: true }], children: &[] }
            ] }
        ] },
        IafPartSpec { name: "tail1", pivot: [0.0, -1.0, 8.5], rot: [0.119, 0.0, 0.0], boxes: &[IafBox { u: 91.0, v: 0.0, pos: [-2.0, 0.0, 0.0], size: [4.0, 5.0, 7.0], inflate: 0.0, mirror: false }], children: &[
            IafPartSpec { name: "tail2", pivot: [0.0, 0.2, 6.7], rot: [0.0, 0.0, 0.0], boxes: &[IafBox { u: 90.0, v: 13.0, pos: [-1.5, 0.0, 0.0], size: [3.0, 4.0, 8.0], inflate: 0.0, mirror: false }], children: &[
                IafPartSpec { name: "rightToeClaw2", pivot: [0.0, 0.2, -2.5], rot: [-1.7628, 0.0, 0.0], boxes: &[IafBox { u: 0.0, v: 40.0, pos: [-0.5, -0.5, 0.0], size: [1.0, 1.0, 1.0], inflate: 0.0, mirror: false }], children: &[] },
                IafPartSpec { name: "tail3", pivot: [0.0, 0.3, 7.2], rot: [-0.0525, 0.0, 0.0], boxes: &[IafBox { u: 49.0, v: 16.0, pos: [-1.0, 0.0, 0.0], size: [2.0, 3.0, 12.0], inflate: 0.0, mirror: false }], children: &[
                    IafPartSpec { name: "tail4", pivot: [0.0, 0.6, 10.0], rot: [-0.0525, 0.0, 0.0], boxes: &[IafBox { u: 47.0, v: 40.0, pos: [-1.02, -0.2, 0.1], size: [2.0, 2.0, 12.0], inflate: 0.0, mirror: false }], children: &[
                        IafPartSpec { name: "TailPlume", pivot: [0.0, 0.9, 7.3], rot: [-0.7741, 0.0, 0.0], boxes: &[IafBox { u: 37.0, v: 31.0, pos: [-0.5, -9.1, -0.2], size: [1.0, 7.0, 5.0], inflate: 0.0, mirror: false }], children: &[] },
                        IafPartSpec { name: "TailPlume_1", pivot: [0.0, 1.2, 3.5], rot: [-0.5009, 0.0, 0.0], boxes: &[IafBox { u: 35.0, v: 29.0, pos: [-0.5, -11.5, -0.4], size: [1.0, 10.0, 6.0], inflate: 0.0, mirror: false }], children: &[] }
                    ] }
                ] }
            ] }
        ] }
    ] },
    IafPartSpec { name: "leftThigh", pivot: [3.0, 14.0, 3.0], rot: [0.0, 0.0, 0.0], boxes: &[IafBox { u: 14.0, v: 35.0, pos: [0.0, -2.5, -2.0], size: [3.0, 6.0, 5.0], inflate: 0.0, mirror: true }], children: &[
        IafPartSpec { name: "leftLeg", pivot: [1.2, 2.9, 1.1], rot: [1.309, 0.0, 0.0], boxes: &[IafBox { u: 2.0, v: 25.0, pos: [-1.0, 0.4, -6.7], size: [2.0, 2.0, 8.0], inflate: 0.0, mirror: true }], children: &[
            IafPartSpec { name: "leftFoot", pivot: [0.0, 0.9, -5.7], rot: [-1.309, 0.0, 0.0], boxes: &[IafBox { u: 0.0, v: 36.0, pos: [-1.5, 0.0, -3.1], size: [3.0, 2.0, 4.0], inflate: 0.0, mirror: false }], children: &[] }
        ] }
    ] },
    IafPartSpec { name: "rightThigh", pivot: [-3.0, 14.0, 3.0], rot: [0.0, 0.0, 0.0], boxes: &[IafBox { u: 14.0, v: 35.0, pos: [-3.0, -2.5, -2.0], size: [3.0, 6.0, 5.0], inflate: 0.0, mirror: false }], children: &[
        IafPartSpec { name: "rightLeg", pivot: [-1.2, 2.9, 1.1], rot: [1.309, 0.0, 0.0], boxes: &[IafBox { u: 2.0, v: 25.0, pos: [-1.0, 0.4, -6.7], size: [2.0, 2.0, 8.0], inflate: 0.0, mirror: false }], children: &[
            IafPartSpec { name: "rightFoot", pivot: [0.0, 0.9, -5.7], rot: [-1.309, 0.0, 0.0], boxes: &[IafBox { u: 0.0, v: 36.0, pos: [-1.5, 0.0, -3.0], size: [3.0, 2.0, 4.0], inflate: 0.0, mirror: false }], children: &[] }
        ] }
    ] },
];
const COCKATRICE_TEX: [f32; 2] = [128.0, 64.0];

static COCKATRICE_CHICK_SPEC: &[IafPartSpec] = &[
    IafPartSpec { name: "rightThigh", pivot: [-3.0, 15.2, 3.0], rot: [0.0, 0.0, 0.0], boxes: &[IafBox { u: 14.0, v: 35.0, pos: [-3.0, -2.5, -2.0], size: [3.0, 6.0, 5.0], inflate: 0.0, mirror: false }], children: &[
        IafPartSpec { name: "rightLeg", pivot: [-1.2, 0.9, 0.1], rot: [1.309, 0.0, 0.0], boxes: &[IafBox { u: 2.0, v: 25.0, pos: [-1.0, 0.4, -6.7], size: [2.0, 2.0, 8.0], inflate: 0.0, mirror: false }], children: &[
            IafPartSpec { name: "rightFoot", pivot: [0.0, 0.9, -5.7], rot: [-1.309, 0.0, 0.0], boxes: &[IafBox { u: 0.0, v: 36.0, pos: [-1.5, 0.0, -3.0], size: [3.0, 2.0, 4.0], inflate: 0.0, mirror: false }], children: &[] }
        ] }
    ] },
    IafPartSpec { name: "lowerBody", pivot: [0.0, 9.0, -0.5], rot: [-0.3187, 0.0, 0.0], boxes: &[IafBox { u: 65.0, v: 32.0, pos: [-4.5, -1.0, 0.0], size: [9.0, 9.0, 9.0], inflate: 0.0, mirror: false }], children: &[
        IafPartSpec { name: "tail1", pivot: [0.0, -0.3, 6.5], rot: [0.182, 0.0, 0.0], boxes: &[IafBox { u: 91.0, v: 0.0, pos: [-2.0, 0.0, 0.0], size: [4.0, 4.0, 7.0], inflate: 0.0, mirror: false }], children: &[
            IafPartSpec { name: "tail2", pivot: [0.0, 0.1, 4.7], rot: [0.182, 0.0, 0.0], boxes: &[IafBox { u: 90.0, v: 13.0, pos: [-1.5, 0.0, 0.0], size: [3.0, 3.0, 8.0], inflate: 0.0, mirror: false }], children: &[
                IafPartSpec { name: "tail3", pivot: [0.0, 0.3, 5.2], rot: [-0.0525, 0.0, 0.0], boxes: &[IafBox { u: 49.0, v: 16.0, pos: [-1.0, 0.0, 0.0], size: [2.0, 2.0, 12.0], inflate: 0.0, mirror: false }], children: &[] },
                IafPartSpec { name: "rightToeClaw2", pivot: [0.0, 0.2, -2.5], rot: [-1.7628, 0.0, 0.0], boxes: &[IafBox { u: 0.0, v: 40.0, pos: [-0.5, -0.5, 0.0], size: [1.0, 1.0, 1.0], inflate: 0.0, mirror: false }], children: &[] }
            ] }
        ] },
        IafPartSpec { name: "upperBody", pivot: [0.0, 1.1, -2.0], rot: [0.0911, 0.0, 0.0], boxes: &[IafBox { u: 67.0, v: 5.0, pos: [-3.5, -2.0, -5.0], size: [7.0, 8.0, 8.0], inflate: 0.0, mirror: false }], children: &[
            IafPartSpec { name: "RightUpperArm", pivot: [-2.5, 1.3, -3.3], rot: [0.0, -0.2269, 0.8727], boxes: &[IafBox { u: 0.0, v: 20.0, pos: [-2.0, 0.0, -1.0], size: [2.0, 5.0, 3.0], inflate: 0.0, mirror: true }], children: &[
                IafPartSpec { name: "RightUpperArmWing", pivot: [-1.0, 2.7, 1.1], rot: [1.5184, 0.0, 0.0], boxes: &[IafBox { u: 22.0, v: 10.0, pos: [-0.5, 0.0, -2.5], size: [1.0, 4.0, 7.0], inflate: 0.0, mirror: true }], children: &[] }
            ] },
            IafPartSpec { name: "leftUpperArm", pivot: [2.5, 1.3, -3.3], rot: [0.0, 0.2269, -0.8727], boxes: &[IafBox { u: 0.0, v: 20.0, pos: [0.0, 0.0, -1.0], size: [2.0, 5.0, 3.0], inflate: 0.0, mirror: true }], children: &[
                IafPartSpec { name: "leftUpperArmWing", pivot: [1.4, 2.7, 1.1], rot: [1.5184, 0.0, 0.0], boxes: &[IafBox { u: 22.0, v: 10.0, pos: [-0.5, 0.0, -2.5], size: [1.0, 4.0, 7.0], inflate: 0.0, mirror: false }], children: &[] }
            ] },
            IafPartSpec { name: "neck", pivot: [0.0, 1.8, -1.5], rot: [-0.4554, 0.0, 0.0], boxes: &[IafBox { u: 29.0, v: 51.0, pos: [-2.5, -2.0, -6.5], size: [5.0, 5.0, 7.0], inflate: 0.0, mirror: false }], children: &[
                IafPartSpec { name: "neck2", pivot: [0.0, 1.0, -2.6], rot: [-0.3187, 0.0, 0.0], boxes: &[IafBox { u: 0.0, v: 47.0, pos: [-2.02, -2.0, -8.0], size: [4.0, 4.0, 8.0], inflate: 0.0, mirror: false }], children: &[
                    IafPartSpec { name: "head", pivot: [0.0, 0.8, -6.03], rot: [1.1383, 0.0, 0.0], boxes: &[IafBox { u: 0.0, v: 0.0, pos: [-2.5, -4.0, -5.0], size: [5.0, 5.0, 6.0], inflate: 0.0, mirror: false }], children: &[
                        IafPartSpec { name: "upperJaw", pivot: [0.0, 0.0, -3.93], rot: [-0.0017, 0.0, 0.0], boxes: &[IafBox { u: 28.0, v: 1.0, pos: [-1.5, -2.4, -4.0], size: [3.0, 2.0, 4.0], inflate: 0.0, mirror: false }], children: &[] },
                        IafPartSpec { name: "lowerJaw", pivot: [0.0, -0.1, -3.53], rot: [-0.0911, 0.0, 0.0], boxes: &[IafBox { u: 50.0, v: 0.0, pos: [-1.0, -0.5, -4.3], size: [2.0, 1.0, 4.0], inflate: 0.0, mirror: false }], children: &[] }
                    ] }
                ] }
            ] }
        ] }
    ] },
    IafPartSpec { name: "leftThigh", pivot: [3.0, 15.2, 3.0], rot: [0.0, 0.0, 0.0], boxes: &[IafBox { u: 14.0, v: 35.0, pos: [0.0, -2.5, -2.0], size: [3.0, 6.0, 5.0], inflate: 0.0, mirror: true }], children: &[
        IafPartSpec { name: "leftLeg", pivot: [1.2, 0.9, 0.1], rot: [1.309, 0.0, 0.0], boxes: &[IafBox { u: 2.0, v: 25.0, pos: [-1.0, 0.4, -6.7], size: [2.0, 2.0, 8.0], inflate: 0.0, mirror: true }], children: &[
            IafPartSpec { name: "leftFoot", pivot: [0.0, 0.9, -5.7], rot: [-1.309, 0.0, 0.0], boxes: &[IafBox { u: 0.0, v: 36.0, pos: [-1.5, 0.0, -3.1], size: [3.0, 2.0, 4.0], inflate: 0.0, mirror: false }], children: &[] }
        ] }
    ] },
];
const COCKATRICE_CHICK_TEX: [f32; 2] = [128.0, 64.0];

static CYCLOPS_SPEC: &[IafPartSpec] = &[
    IafPartSpec { name: "body", pivot: [0.0, -3.5, 0.0], rot: [0.0, 0.0, 0.0], boxes: &[IafBox { u: 88.0, v: 46.0, pos: [-5.0, -7.0, -3.0], size: [10.0, 9.0, 8.0], inflate: 0.0, mirror: false }], children: &[
        IafPartSpec { name: "UpperBody", pivot: [0.0, -6.0, 0.5], rot: [0.0, 0.0, 0.0], boxes: &[IafBox { u: 85.0, v: 21.0, pos: [-6.0, -13.9, -4.1], size: [12.0, 14.0, 9.0], inflate: 0.0, mirror: false }], children: &[
            IafPartSpec { name: "Belly", pivot: [0.0, -2.3, -0.2], rot: [0.0456, 0.0, 0.0], boxes: &[IafBox { u: 35.0, v: 25.0, pos: [-4.5, -2.0, -4.8], size: [9.0, 13.0, 3.0], inflate: 0.0, mirror: true }], children: &[] },
            IafPartSpec { name: "Chest", pivot: [0.0, -9.7, -0.1], rot: [0.0, 0.0, 0.0], boxes: &[IafBox { u: 93.0, v: 30.0, pos: [-5.0, -2.0, -4.8], size: [10.0, 5.0, 2.0], inflate: 0.0, mirror: true }], children: &[] },
            IafPartSpec { name: "leftarm", pivot: [5.0, -11.2, -0.4], rot: [0.0456, 0.0, -0.1745], boxes: &[IafBox { u: 64.0, v: 0.0, pos: [0.0, -2.0, -2.0], size: [6.0, 13.0, 6.0], inflate: 0.0, mirror: true }], children: &[
                IafPartSpec { name: "leftarm2", pivot: [3.1, 10.0, -0.1], rot: [-0.0873, 0.0, 0.0], boxes: &[IafBox { u: 60.0, v: 22.0, pos: [-2.0, -2.0, -1.7], size: [5.0, 15.0, 5.0], inflate: 0.0, mirror: true }], children: &[] }
            ] },
            IafPartSpec { name: "Head", pivot: [0.0, -16.1, 0.6], rot: [0.0, 0.0, 0.0], boxes: &[IafBox { u: 90.0, v: 0.0, pos: [-4.5, -8.0, -6.0], size: [9.0, 10.0, 9.0], inflate: 0.0, mirror: false }], children: &[
                IafPartSpec { name: "rightear", pivot: [-4.5, -2.7, -1.1], rot: [-0.0698, -0.5236, 0.0], boxes: &[IafBox { u: 0.0, v: 7.0, pos: [-1.0, -2.7, -1.3], size: [1.0, 4.0, 2.0], inflate: 0.0, mirror: false }], children: &[] },
                IafPartSpec { name: "topTeethL", pivot: [0.0, 2.3, 0.3], rot: [0.0, 0.0, 0.0], boxes: &[IafBox { u: 90.0, v: 70.0, pos: [-0.6, -0.5, -6.2], size: [5.0, 1.0, 6.0], inflate: 0.0, mirror: true }], children: &[] },
                IafPartSpec { name: "Leftear", pivot: [4.5, -2.7, -1.1], rot: [-0.0698, 0.5236, 0.0], boxes: &[IafBox { u: 0.0, v: 7.0, pos: [0.0, -2.7, -1.3], size: [1.0, 4.0, 2.0], inflate: 0.0, mirror: true }], children: &[] },
                IafPartSpec { name: "Horn", pivot: [0.0, -5.7, -1.2], rot: [0.4554, 0.0, 0.0], boxes: &[IafBox { u: 29.0, v: 0.0, pos: [-1.5, -5.6, -2.8], size: [3.0, 3.0, 3.0], inflate: 0.0, mirror: false }], children: &[
                    IafPartSpec { name: "Horn2", pivot: [0.0, -5.0, 0.5], rot: [0.0, 0.0, 0.0], boxes: &[IafBox { u: 17.0, v: 0.0, pos: [-1.0, -2.9, -3.3], size: [2.0, 3.0, 2.0], inflate: 0.0, mirror: false }], children: &[] }
                ] },
                IafPartSpec { name: "Jaw", pivot: [0.0, 2.3, 0.3], rot: [0.0911, 0.0, 0.0], boxes: &[IafBox { u: 90.0, v: 80.0, pos: [-5.0, -0.5, -6.6], size: [10.0, 2.0, 9.0], inflate: 0.0, mirror: false }], children: &[
                    IafPartSpec { name: "bottomTeethL", pivot: [0.0, 2.3, 0.3], rot: [0.0, 0.0, 0.0], boxes: &[IafBox { u: 90.0, v: 70.0, pos: [-0.2, -3.7, -6.6], size: [5.0, 1.0, 6.0], inflate: 0.0, mirror: true }], children: &[] },
                    IafPartSpec { name: "bottomTeethR", pivot: [0.0, 2.3, 0.3], rot: [0.0, 0.0, 0.0], boxes: &[IafBox { u: 90.0, v: 70.0, pos: [-4.6, -3.7, -6.6], size: [5.0, 1.0, 6.0], inflate: 0.0, mirror: false }], children: &[] }
                ] },
                IafPartSpec { name: "Eye", pivot: [0.0, -5.1, -2.3], rot: [0.0911, 0.0, 0.0], boxes: &[IafBox { u: 0.0, v: 0.0, pos: [-2.5, -2.0, -4.4], size: [5.0, 4.0, 1.0], inflate: 0.0, mirror: false }], children: &[
                    IafPartSpec { name: "Eye_1", pivot: [0.0, 0.0, 0.0], rot: [0.0, 0.0, 0.0], boxes: &[IafBox { u: 8.0, v: 6.0, pos: [-1.5, -1.5, -4.6], size: [3.0, 3.0, 1.0], inflate: 0.0, mirror: false }], children: &[] }
                ] },
                IafPartSpec { name: "topTeethR", pivot: [0.0, 2.3, 0.3], rot: [0.0, 0.0, 0.0], boxes: &[IafBox { u: 90.0, v: 70.0, pos: [-4.3, -0.5, -6.2], size: [5.0, 1.0, 6.0], inflate: 0.0, mirror: false }], children: &[] }
            ] },
            IafPartSpec { name: "rightarm", pivot: [-5.0, -11.2, -0.4], rot: [0.0, 0.0, 0.1745], boxes: &[IafBox { u: 64.0, v: 0.0, pos: [-6.0, -2.0, -2.0], size: [6.0, 13.0, 6.0], inflate: 0.0, mirror: false }], children: &[
                IafPartSpec { name: "rightarm2", pivot: [-3.1, 10.0, 0.1], rot: [-0.0873, 0.0, 0.0], boxes: &[IafBox { u: 60.0, v: 22.0, pos: [-3.0, -2.0, -1.7], size: [5.0, 15.0, 5.0], inflate: 0.0, mirror: false }], children: &[] }
            ] }
        ] },
        IafPartSpec { name: "Loin", pivot: [0.0, 0.0, 0.0], rot: [0.0, 0.0, 0.0], boxes: &[IafBox { u: 52.0, v: 49.0, pos: [-5.5, 0.0, -4.1], size: [11.0, 16.0, 5.0], inflate: 0.0, mirror: false }], children: &[
            IafPartSpec { name: "LoinBack", pivot: [0.0, 0.0, 0.0], rot: [0.0, -3.1416, 0.0], boxes: &[IafBox { u: 49.0, v: 45.0, pos: [-5.5, 0.0, -5.6], size: [11.0, 16.0, 8.0], inflate: 0.0, mirror: false }], children: &[] }
        ] },
        IafPartSpec { name: "leftleg", pivot: [4.0, 1.2, 1.0], rot: [0.0, 0.0, -0.0175], boxes: &[IafBox { u: 0.0, v: 45.0, pos: [-3.0, 1.0, -3.0], size: [6.0, 13.0, 6.0], inflate: 0.0, mirror: true }], children: &[
            IafPartSpec { name: "leftleg2", pivot: [0.0, 10.0, 0.2], rot: [0.0, 0.0, 0.0175], boxes: &[IafBox { u: 0.0, v: 15.0, pos: [-3.0, 1.0, -3.0], size: [6.0, 15.0, 6.0], inflate: 0.0, mirror: true }], children: &[] }
        ] },
        IafPartSpec { name: "rightleg", pivot: [-4.0, 1.2, 1.0], rot: [0.0, 0.0, 0.0175], boxes: &[IafBox { u: 0.0, v: 45.0, pos: [-3.0, 1.0, -3.0], size: [6.0, 13.0, 6.0], inflate: 0.0, mirror: false }], children: &[
            IafPartSpec { name: "rightleg2", pivot: [0.0, 10.0, 0.2], rot: [0.0, 0.0, -0.0175], boxes: &[IafBox { u: 0.0, v: 15.0, pos: [-3.0, 1.0, -3.0], size: [6.0, 15.0, 6.0], inflate: 0.0, mirror: false }], children: &[] }
        ] }
    ] },
];
const CYCLOPS_TEX: [f32; 2] = [128.0, 128.0];

static DEATHWORM_SPEC: &[IafPartSpec] = &[
    IafPartSpec { name: "Body", pivot: [0.0, 18.0, -0.2], rot: [0.0, 0.0, 0.0], boxes: &[IafBox { u: 38.0, v: 45.0, pos: [-4.5, -4.5, -0.1], size: [9.0, 9.0, 10.0], inflate: 0.0, mirror: false }], children: &[
        IafPartSpec { name: "Head", pivot: [0.0, 0.0, 1.5], rot: [0.0, 0.0, 0.0], boxes: &[IafBox { u: 0.0, v: 29.0, pos: [-5.0, -5.0, -8.0], size: [10.0, 10.0, 8.0], inflate: 0.0, mirror: false }], children: &[
            IafPartSpec { name: "ToothL", pivot: [4.5, 0.0, -7.5], rot: [-3.1416, 0.3491, 0.0], boxes: &[IafBox { u: 52.0, v: 34.0, pos: [-0.5, -0.4, 0.0], size: [1.0, 1.0, 3.0], inflate: 0.0, mirror: false }], children: &[] },
            IafPartSpec { name: "ToothB", pivot: [0.0, 4.5, -7.5], rot: [2.7931, 0.0, 0.0], boxes: &[IafBox { u: 52.0, v: 34.0, pos: [-0.5, -0.4, 0.0], size: [1.0, 1.0, 3.0], inflate: 0.0, mirror: false }], children: &[] },
            IafPartSpec { name: "ToothT", pivot: [0.0, -4.5, -7.5], rot: [-2.7931, 0.0, 0.0], boxes: &[IafBox { u: 52.0, v: 34.0, pos: [-0.5, -0.4, 0.0], size: [1.0, 1.0, 3.0], inflate: 0.0, mirror: false }], children: &[] },
            IafPartSpec { name: "HeadInner", pivot: [0.0, 0.0, -0.3], rot: [0.0, 0.0, 0.0], boxes: &[IafBox { u: 0.0, v: 48.0, pos: [-4.0, -4.0, -8.0], size: [8.0, 8.0, 8.0], inflate: 0.0, mirror: false }], children: &[] },
            IafPartSpec { name: "ToothL_1", pivot: [-4.5, 0.0, -7.5], rot: [-3.1416, -0.3491, 0.0], boxes: &[IafBox { u: 52.0, v: 34.0, pos: [-0.5, -0.4, 0.0], size: [1.0, 1.0, 3.0], inflate: 0.0, mirror: false }], children: &[] }
        ] },
        IafPartSpec { name: "Body2", pivot: [0.0, 0.0, 9.2], rot: [0.0, 0.0, 0.0], boxes: &[IafBox { u: 78.0, v: 51.0, pos: [-4.0, -4.0, -0.1], size: [8.0, 8.0, 5.0], inflate: 0.0, mirror: false }], children: &[
            IafPartSpec { name: "Body3", pivot: [0.0, 0.0, 4.2], rot: [0.0, 0.0, 0.0], boxes: &[IafBox { u: 38.0, v: 45.0, pos: [-4.5, -4.5, -0.1], size: [9.0, 9.0, 10.0], inflate: 0.0, mirror: false }], children: &[
                IafPartSpec { name: "Spine3", pivot: [0.0, -4.5, 4.5], rot: [1.2748, 0.0, 0.0], boxes: &[IafBox { u: 34.0, v: 28.0, pos: [-0.5, -0.4, 0.0], size: [1.0, 1.0, 2.0], inflate: 0.0, mirror: false }], children: &[] },
                IafPartSpec { name: "Body4", pivot: [0.0, 0.0, 9.2], rot: [0.0, 0.0, 0.0], boxes: &[IafBox { u: 78.0, v: 51.0, pos: [-4.0, -4.0, -0.1], size: [8.0, 8.0, 5.0], inflate: 0.0, mirror: false }], children: &[
                    IafPartSpec { name: "Spine4", pivot: [0.0, -3.5, 2.0], rot: [1.2748, 0.0, 0.0], boxes: &[IafBox { u: 34.0, v: 32.0, pos: [-0.5, -0.4, 0.0], size: [1.0, 1.0, 3.0], inflate: 0.0, mirror: false }], children: &[] },
                    IafPartSpec { name: "Body5", pivot: [0.0, 0.0, 4.2], rot: [0.0, 0.0, 0.0], boxes: &[IafBox { u: 38.0, v: 45.0, pos: [-4.5, -4.5, -0.1], size: [9.0, 9.0, 10.0], inflate: 0.0, mirror: false }], children: &[
                        IafPartSpec { name: "Spine5", pivot: [0.0, -4.5, 4.5], rot: [1.2748, 0.0, 0.0], boxes: &[IafBox { u: 34.0, v: 28.0, pos: [-0.5, -0.4, 0.0], size: [1.0, 1.0, 2.0], inflate: 0.0, mirror: false }], children: &[] },
                        IafPartSpec { name: "Body6", pivot: [0.0, 0.0, 9.2], rot: [0.0, 0.0, 0.0], boxes: &[IafBox { u: 78.0, v: 51.0, pos: [-4.0, -4.0, -0.1], size: [8.0, 8.0, 5.0], inflate: 0.0, mirror: false }], children: &[
                            IafPartSpec { name: "Spine6", pivot: [0.0, -3.5, 2.0], rot: [1.2748, 0.0, 0.0], boxes: &[IafBox { u: 34.0, v: 32.0, pos: [-0.5, -0.4, 0.0], size: [1.0, 1.0, 3.0], inflate: 0.0, mirror: false }], children: &[] },
                            IafPartSpec { name: "Body7", pivot: [0.0, 0.0, 4.2], rot: [0.0, 0.0, 0.0], boxes: &[IafBox { u: 38.0, v: 45.0, pos: [-4.5, -4.5, -0.1], size: [9.0, 9.0, 10.0], inflate: 0.0, mirror: false }], children: &[
                                IafPartSpec { name: "Spine7", pivot: [0.0, -4.5, 4.5], rot: [1.2748, 0.0, 0.0], boxes: &[IafBox { u: 34.0, v: 28.0, pos: [-0.5, -0.4, 0.0], size: [1.0, 1.0, 2.0], inflate: 0.0, mirror: false }], children: &[] },
                                IafPartSpec { name: "Body8", pivot: [0.0, 0.0, 9.2], rot: [0.0, 0.0, 0.0], boxes: &[IafBox { u: 78.0, v: 51.0, pos: [-4.0, -4.0, -0.1], size: [8.0, 8.0, 5.0], inflate: 0.0, mirror: false }], children: &[
                                    IafPartSpec { name: "Body9", pivot: [0.0, 0.0, 4.2], rot: [0.0, 0.0, 0.0], boxes: &[IafBox { u: 38.0, v: 45.0, pos: [-4.5, -4.5, -0.1], size: [9.0, 9.0, 10.0], inflate: 0.0, mirror: false }], children: &[
                                        IafPartSpec { name: "Spine9", pivot: [0.0, -4.5, 4.5], rot: [1.2748, 0.0, 0.0], boxes: &[IafBox { u: 34.0, v: 28.0, pos: [-0.5, -0.4, 0.0], size: [1.0, 1.0, 2.0], inflate: 0.0, mirror: false }], children: &[] },
                                        IafPartSpec { name: "Tail1", pivot: [0.0, 0.0, 9.8], rot: [0.0, 0.0, 0.0], boxes: &[IafBox { u: 96.0, v: 33.0, pos: [-4.0, -4.0, -0.1], size: [8.0, 8.0, 8.0], inflate: 0.0, mirror: false }], children: &[
                                            IafPartSpec { name: "TailSpine1", pivot: [0.0, -3.5, 4.0], rot: [1.2748, 0.0, 0.0], boxes: &[IafBox { u: 34.0, v: 32.0, pos: [-0.5, -0.4, 0.0], size: [1.0, 1.0, 3.0], inflate: 0.0, mirror: false }], children: &[] },
                                            IafPartSpec { name: "Tail2", pivot: [0.0, 0.0, 7.2], rot: [0.0, 0.0, 0.0], boxes: &[IafBox { u: 66.0, v: 32.0, pos: [-3.5, -3.5, -0.1], size: [7.0, 7.0, 8.0], inflate: 0.0, mirror: false }], children: &[
                                                IafPartSpec { name: "Tail3", pivot: [0.0, 0.0, 7.2], rot: [0.0, 0.0, 0.0], boxes: &[IafBox { u: 94.0, v: 15.0, pos: [-3.0, -3.0, -0.1], size: [6.0, 6.0, 10.0], inflate: 0.0, mirror: false }], children: &[
                                                    IafPartSpec { name: "TailSpine3", pivot: [0.0, -3.0, 5.0], rot: [1.2748, 0.0, 0.0], boxes: &[IafBox { u: 34.0, v: 28.0, pos: [-0.5, -0.4, 0.0], size: [1.0, 1.0, 2.0], inflate: 0.0, mirror: false }], children: &[] },
                                                    IafPartSpec { name: "Tail4", pivot: [0.0, 0.0, 9.2], rot: [0.0, 0.0, 0.0], boxes: &[IafBox { u: 62.0, v: 15.0, pos: [-2.5, -2.5, -0.1], size: [5.0, 5.0, 10.0], inflate: 0.0, mirror: false }], children: &[
                                                        IafPartSpec { name: "TailSpine4", pivot: [0.0, -2.1, 2.7], rot: [1.2748, 0.0, 0.0], boxes: &[IafBox { u: 34.0, v: 32.0, pos: [-0.5, -0.4, 0.0], size: [1.0, 1.0, 3.0], inflate: 0.0, mirror: false }], children: &[] },
                                                        IafPartSpec { name: "TailSpine5", pivot: [0.0, -2.1, 8.0], rot: [1.2748, 0.0, 0.0], boxes: &[IafBox { u: 34.0, v: 28.0, pos: [-0.5, -0.4, 0.0], size: [1.0, 1.0, 2.0], inflate: 0.0, mirror: false }], children: &[] }
                                                    ] }
                                                ] },
                                                IafPartSpec { name: "TailSpine2", pivot: [0.0, -3.0, 4.0], rot: [1.2748, 0.0, 0.0], boxes: &[IafBox { u: 34.0, v: 32.0, pos: [-0.5, -0.4, 0.0], size: [1.0, 1.0, 3.0], inflate: 0.0, mirror: false }], children: &[] }
                                            ] }
                                        ] }
                                    ] },
                                    IafPartSpec { name: "Spine8", pivot: [0.0, -3.5, 2.0], rot: [1.2748, 0.0, 0.0], boxes: &[IafBox { u: 34.0, v: 32.0, pos: [-0.5, -0.4, 0.0], size: [1.0, 1.0, 3.0], inflate: 0.0, mirror: false }], children: &[] }
                                ] }
                            ] }
                        ] }
                    ] }
                ] }
            ] },
            IafPartSpec { name: "Spine2", pivot: [0.0, -3.5, 2.0], rot: [1.2748, 0.0, 0.0], boxes: &[IafBox { u: 34.0, v: 32.0, pos: [-0.5, -0.4, 0.0], size: [1.0, 1.0, 3.0], inflate: 0.0, mirror: false }], children: &[] }
        ] },
        IafPartSpec { name: "JawExtender", pivot: [0.0, 0.0, 10.0], rot: [0.0, 0.0, 0.0], boxes: &[IafBox { u: 0.0, v: 7.0, pos: [-1.5, -1.5, -13.0], size: [3.0, 3.0, 13.0], inflate: 0.0, mirror: false }], children: &[
            IafPartSpec { name: "JawExtender2", pivot: [0.0, 0.0, 0.0], rot: [0.0, 0.0, 0.0], boxes: &[IafBox { u: 0.0, v: 7.0, pos: [-1.5, -1.5, -13.0], size: [3.0, 3.0, 13.0], inflate: 0.0, mirror: false }], children: &[
                IafPartSpec { name: "TopJaw", pivot: [0.0, -0.2, -11.4], rot: [0.0911, 0.0, 0.0], boxes: &[IafBox { u: 19.0, v: 7.0, pos: [-2.0, -1.5, -6.4], size: [4.0, 2.0, 6.0], inflate: 0.0, mirror: false }], children: &[
                    IafPartSpec { name: "JawHook", pivot: [0.0, -0.3, -6.0], rot: [1.7301, 0.0, 0.0], boxes: &[IafBox { u: 0.0, v: 7.0, pos: [-0.5, -0.7, -2.0], size: [1.0, 1.0, 3.0], inflate: 0.0, mirror: false }], children: &[] }
                ] },
                IafPartSpec { name: "BottomJaw", pivot: [0.0, 0.8, -12.3], rot: [-0.0456, 0.0, 0.0], boxes: &[IafBox { u: 40.0, v: 7.0, pos: [-2.0, 0.2, -4.9], size: [4.0, 1.0, 5.0], inflate: 0.0, mirror: false }], children: &[] }
            ] }
        ] },
        IafPartSpec { name: "Spine1", pivot: [0.0, -4.5, 4.5], rot: [1.2748, 0.0, 0.0], boxes: &[IafBox { u: 34.0, v: 28.0, pos: [-0.5, -0.4, 0.0], size: [1.0, 1.0, 2.0], inflate: 0.0, mirror: false }], children: &[] }
    ] },
];
const DEATHWORM_TEX: [f32; 2] = [128.0, 64.0];

static DRAGON_EGG_SPEC: &[IafPartSpec] = &[
    IafPartSpec { name: "Egg1", pivot: [0.0, 19.6, 0.0], rot: [0.0, 0.0, 0.0], boxes: &[IafBox { u: 0.0, v: 12.0, pos: [-3.0, -2.8, -3.0], size: [6.0, 6.0, 6.0], inflate: 0.0, mirror: false }], children: &[
        IafPartSpec { name: "Egg3", pivot: [0.0, 0.0, 0.0], rot: [0.0, 0.0, 0.0], boxes: &[IafBox { u: 0.0, v: 0.0, pos: [-2.5, -4.6, -2.5], size: [5.0, 5.0, 5.0], inflate: 0.0, mirror: false }], children: &[
            IafPartSpec { name: "Egg4", pivot: [0.0, -0.9, 0.0], rot: [0.0, 0.0, 0.0], boxes: &[IafBox { u: 28.0, v: 16.0, pos: [-2.0, -4.8, -2.0], size: [4.0, 4.0, 4.0], inflate: 0.0, mirror: false }], children: &[] }
        ] },
        IafPartSpec { name: "Egg2", pivot: [0.0, 0.0, 0.0], rot: [0.0, 0.0, 0.0], boxes: &[IafBox { u: 22.0, v: 2.0, pos: [-2.5, -0.6, -2.5], size: [5.0, 5.0, 5.0], inflate: 0.0, mirror: false }], children: &[] }
    ] },
];
const DRAGON_EGG_TEX: [f32; 2] = [64.0, 32.0];

static DRAGON_SKULL_SPEC: &[IafPartSpec] = &[
    IafPartSpec { name: "Head", pivot: [0.0, 20.0, 0.0], rot: [0.0, 0.0, 0.0], boxes: &[IafBox { u: 6.0, v: 54.0, pos: [-2.0, -2.2, -4.0], size: [4.0, 4.0, 4.0], inflate: 0.0, mirror: false }], children: &[
        IafPartSpec { name: "HeadFront", pivot: [0.0, -0.63, -3.8], rot: [-0.0087, 0.0, 0.0], boxes: &[IafBox { u: 6.0, v: 44.0, pos: [-1.5, -1.5, -5.0], size: [3.0, 3.0, 5.0], inflate: 0.0, mirror: false }], children: &[
            IafPartSpec { name: "Teeth2", pivot: [0.0, -0.7, 0.1], rot: [0.0, 0.0, 0.0], boxes: &[IafBox { u: 6.0, v: 16.0, pos: [-0.48, 2.0, -5.11], size: [2.0, 1.0, 5.0], inflate: 0.0, mirror: true }], children: &[] },
            IafPartSpec { name: "Teeth1", pivot: [-0.01, -0.7, 0.1], rot: [0.0, 0.0, 0.0], boxes: &[IafBox { u: 6.0, v: 16.0, pos: [-1.52, 2.0, -5.11], size: [2.0, 1.0, 5.0], inflate: 0.0, mirror: false }], children: &[] }
        ] },
        IafPartSpec { name: "Jaw", pivot: [0.0, 1.3, -3.3], rot: [-0.0456, 0.0, 0.0], boxes: &[IafBox { u: 34.0, v: 56.0, pos: [-1.5, -0.4, -5.5], size: [3.0, 1.0, 5.0], inflate: 0.0, mirror: false }], children: &[
            IafPartSpec { name: "Teeth3", pivot: [0.0, 0.1, 0.0], rot: [0.0524, 0.0, -3.1416], boxes: &[IafBox { u: 8.0, v: 17.0, pos: [-0.6, 0.1, -5.3], size: [2.0, 1.0, 4.0], inflate: 0.0, mirror: true }], children: &[] },
            IafPartSpec { name: "Teeth4", pivot: [0.0, 0.1, 0.0], rot: [0.0524, 0.0, -3.1416], boxes: &[IafBox { u: 8.0, v: 17.0, pos: [-1.4, 0.1, -5.3], size: [2.0, 1.0, 4.0], inflate: 0.0, mirror: false }], children: &[] }
        ] },
        IafPartSpec { name: "HornR", pivot: [-1.3, -1.6, -1.6], rot: [0.3491, -0.3316, -0.192], boxes: &[IafBox { u: 59.0, v: 34.0, pos: [-0.5, -0.5, 0.0], size: [1.0, 2.0, 4.0], inflate: 0.0, mirror: false }], children: &[
            IafPartSpec { name: "HornR2", pivot: [-0.5, 0.3, 3.3], rot: [-0.0698, 0.0, 0.0], boxes: &[IafBox { u: 46.0, v: 36.0, pos: [0.01, -0.8, 0.0], size: [1.0, 1.0, 3.0], inflate: 0.0, mirror: false }], children: &[
                IafPartSpec { name: "HornR3", pivot: [0.5, 0.0, 2.6], rot: [0.082, 0.0, 0.0], boxes: &[IafBox { u: 55.0, v: 30.0, pos: [-0.51, -0.8, 0.0], size: [1.0, 1.0, 2.0], inflate: 0.0, mirror: true }], children: &[] }
            ] }
        ] },
        IafPartSpec { name: "HornL", pivot: [1.3, -1.6, -1.6], rot: [0.3491, 0.3316, 0.192], boxes: &[IafBox { u: 59.0, v: 34.0, pos: [-0.5, -0.5, 0.0], size: [1.0, 2.0, 4.0], inflate: 0.0, mirror: true }], children: &[
            IafPartSpec { name: "HornL2", pivot: [-0.5, 0.3, 3.3], rot: [-0.0698, 0.0, 0.0], boxes: &[IafBox { u: 46.0, v: 36.0, pos: [-0.01, -0.8, 0.0], size: [1.0, 1.0, 3.0], inflate: 0.0, mirror: true }], children: &[
                IafPartSpec { name: "HornL3", pivot: [0.5, 0.0, 2.6], rot: [0.082, 0.0, 0.0], boxes: &[IafBox { u: 55.0, v: 30.0, pos: [-0.51, -0.8, 0.0], size: [1.0, 1.0, 2.0], inflate: 0.0, mirror: true }], children: &[] }
            ] }
        ] },
        IafPartSpec { name: "HornR4", pivot: [-1.3, -0.1, -1.8], rot: [-0.0524, -0.3142, 0.0], boxes: &[IafBox { u: 36.0, v: 28.0, pos: [-0.5, 0.0, 0.0], size: [1.0, 1.0, 4.0], inflate: 0.0, mirror: false }], children: &[
            IafPartSpec { name: "HornR5", pivot: [0.0, 0.8, 3.6], rot: [0.1745, 0.0, 0.0], boxes: &[IafBox { u: 47.0, v: 30.0, pos: [-0.47, -0.8, 0.0], size: [1.0, 1.0, 2.0], inflate: 0.0, mirror: true }], children: &[] }
        ] },
        IafPartSpec { name: "HornL4", pivot: [1.3, -0.1, -1.8], rot: [-0.0524, 0.3142, 0.0], boxes: &[IafBox { u: 36.0, v: 28.0, pos: [-0.5, 0.0, 0.0], size: [1.0, 1.0, 4.0], inflate: 0.0, mirror: true }], children: &[
            IafPartSpec { name: "HornL5", pivot: [0.0, 0.8, 3.6], rot: [0.1745, 0.0, 0.0], boxes: &[IafBox { u: 47.0, v: 30.0, pos: [-0.53, -0.8, 0.0], size: [1.0, 1.0, 2.0], inflate: 0.0, mirror: true }], children: &[] }
        ] }
    ] },
];
const DRAGON_SKULL_TEX: [f32; 2] = [256.0, 128.0];

static DREAD_BEAST_SPEC: &[IafPartSpec] = &[
    IafPartSpec { name: "Body", pivot: [0.0, 9.3, -6.0], rot: [0.0911, 0.0, 0.0], boxes: &[IafBox { u: 38.0, v: 45.0, pos: [-4.0, -3.9, -6.5], size: [8.0, 10.0, 10.0], inflate: 0.0, mirror: false }], children: &[
        IafPartSpec { name: "LegL1", pivot: [3.3, 2.0, -3.5], rot: [-0.0911, 0.0, 0.0], boxes: &[IafBox { u: 0.0, v: 54.0, pos: [-1.0, 0.0, -1.5], size: [2.0, 7.0, 3.0], inflate: 0.0, mirror: true }], children: &[
            IafPartSpec { name: "LegL2", pivot: [0.0, 6.4, 0.1], rot: [0.0, 0.0, 0.0], boxes: &[IafBox { u: 11.0, v: 54.0, pos: [-1.01, 0.0, -1.6], size: [2.0, 6.0, 2.0], inflate: 0.0, mirror: true }], children: &[] }
        ] },
        IafPartSpec { name: "LegR1", pivot: [-3.3, 2.0, -3.5], rot: [-0.0911, 0.0, 0.0], boxes: &[IafBox { u: 0.0, v: 54.0, pos: [-1.0, 0.0, -1.5], size: [2.0, 7.0, 3.0], inflate: 0.0, mirror: false }], children: &[
            IafPartSpec { name: "LegR2", pivot: [0.0, 6.4, 0.1], rot: [0.0, 0.0, 0.0], boxes: &[IafBox { u: 11.0, v: 54.0, pos: [-1.01, 0.0, -1.6], size: [2.0, 6.0, 2.0], inflate: 0.0, mirror: false }], children: &[] }
        ] },
        IafPartSpec { name: "pelt_2", pivot: [0.0, -0.8, 3.6], rot: [0.0911, 0.0, 0.0], boxes: &[IafBox { u: 91.0, v: 49.0, pos: [-4.0, -3.4, 0.0], size: [8.0, 4.0, 9.0], inflate: 0.0, mirror: false }], children: &[] },
        IafPartSpec { name: "Neck1", pivot: [0.0, -0.8, -4.5], rot: [0.3643, 0.0, 0.0], boxes: &[IafBox { u: 0.0, v: 28.0, pos: [-2.5, -2.0, -8.2], size: [5.0, 6.0, 8.0], inflate: 0.0, mirror: false }], children: &[
            IafPartSpec { name: "HeadBase", pivot: [0.0, 1.4, -8.6], rot: [-0.1222, 0.0, 0.0], boxes: &[IafBox { u: 0.0, v: 15.0, pos: [-3.5, -3.51, -4.6], size: [7.0, 6.0, 6.0], inflate: 0.0, mirror: false }], children: &[
                IafPartSpec { name: "EarR", pivot: [-3.3, -1.5, 0.9], rot: [-2.6407, 0.5009, -1.5026], boxes: &[IafBox { u: 3.0, v: 0.0, pos: [-1.5, -1.1, -3.1], size: [3.0, 1.0, 4.0], inflate: 0.0, mirror: false }], children: &[
                    IafPartSpec { name: "EarR2", pivot: [-0.3, 0.1, -2.9], rot: [0.0911, 0.0, 0.0], boxes: &[IafBox { u: 5.0, v: 2.0, pos: [-1.0, -1.1, -1.5], size: [2.0, 1.0, 2.0], inflate: 0.0, mirror: true }], children: &[] }
                ] },
                IafPartSpec { name: "ChopsL", pivot: [2.2, 1.6, -1.0], rot: [-2.5953, -0.8196, 0.9561], boxes: &[IafBox { u: 37.0, v: 0.0, pos: [-1.0, -0.5, -3.6], size: [4.0, 2.0, 5.0], inflate: 0.0, mirror: true }], children: &[] },
                IafPartSpec { name: "EarL", pivot: [3.3, -1.5, 0.9], rot: [-2.5498, -0.3643, 1.5026], boxes: &[IafBox { u: 3.0, v: 0.0, pos: [-1.5, -1.1, -3.1], size: [3.0, 1.0, 4.0], inflate: 0.0, mirror: true }], children: &[
                    IafPartSpec { name: "EarL2", pivot: [0.3, 0.1, -2.9], rot: [0.0911, 0.0, 0.0], boxes: &[IafBox { u: 5.0, v: 2.0, pos: [-1.0, -1.1, -1.5], size: [2.0, 1.0, 2.0], inflate: 0.0, mirror: false }], children: &[] }
                ] },
                IafPartSpec { name: "HeadFront", pivot: [0.0, -1.2, -5.1], rot: [-0.2731, 0.0, 0.0], boxes: &[IafBox { u: 14.0, v: 2.0, pos: [-1.5, -2.2, -5.4], size: [3.0, 4.0, 8.0], inflate: 0.0, mirror: false }], children: &[] },
                IafPartSpec { name: "Jaw", pivot: [0.0, 1.5, -5.7], rot: [0.2731, 0.0, -3.1416], boxes: &[IafBox { u: 28.0, v: 9.0, pos: [-2.0, -0.7, -5.9], size: [4.0, 3.0, 7.0], inflate: 0.0, mirror: false }], children: &[] },
                IafPartSpec { name: "ChopsR", pivot: [-2.2, 1.6, -1.0], rot: [-2.5953, 0.8196, -0.9561], boxes: &[IafBox { u: 37.0, v: 0.0, pos: [-3.0, -0.5, -3.6], size: [4.0, 2.0, 5.0], inflate: 0.0, mirror: false }], children: &[] },
                IafPartSpec { name: "pelt_4", pivot: [0.0, 1.4, -3.4], rot: [0.3187, 0.0, 0.0], boxes: &[IafBox { u: 92.0, v: 49.0, pos: [-3.0, -3.4, 0.0], size: [6.0, 4.0, 9.0], inflate: 0.0, mirror: false }], children: &[] }
            ] }
        ] },
        IafPartSpec { name: "pelt", pivot: [0.0, 0.2, -5.4], rot: [0.4554, 0.0, 0.0], boxes: &[IafBox { u: 90.0, v: 49.0, pos: [-5.0, -3.4, 0.0], size: [10.0, 4.0, 9.0], inflate: 0.0, mirror: false }], children: &[] },
        IafPartSpec { name: "LowerBody", pivot: [0.0, -0.5, 3.0], rot: [-0.1367, 0.0, 0.0], boxes: &[IafBox { u: 4.0, v: 69.0, pos: [-3.0, -2.7, -0.1], size: [6.0, 8.0, 14.0], inflate: 0.0, mirror: false }], children: &[
            IafPartSpec { name: "BackLegR1", pivot: [2.5, -0.5, 9.3], rot: [0.0456, 0.0, 0.0], boxes: &[IafBox { u: 20.0, v: 52.0, pos: [-1.0, 0.0, -1.5], size: [2.0, 8.0, 5.0], inflate: 0.0, mirror: true }], children: &[
                IafPartSpec { name: "BackLegR2", pivot: [0.0, 7.5, 1.4], rot: [0.0, 0.0, 0.0], boxes: &[IafBox { u: 0.0, v: 44.0, pos: [-1.01, 0.0, -0.3], size: [2.0, 8.0, 2.0], inflate: 0.0, mirror: true }], children: &[] }
            ] },
            IafPartSpec { name: "Tail", pivot: [0.0, -1.6, 13.2], rot: [-0.9561, 0.0, 0.0], boxes: &[IafBox { u: 50.0, v: 14.0, pos: [-1.5, -1.0, 0.0], size: [3.0, 4.0, 7.0], inflate: 0.0, mirror: false }], children: &[
                IafPartSpec { name: "Tail2", pivot: [0.0, 0.4, 6.0], rot: [0.5463, 0.0, -0.0911], boxes: &[IafBox { u: 81.0, v: 22.0, pos: [-2.01, -1.7, -0.8], size: [4.0, 5.0, 8.0], inflate: 0.0, mirror: false }], children: &[
                    IafPartSpec { name: "Tail3", pivot: [0.0, 0.7, 5.7], rot: [-0.1367, 0.0, 0.0], boxes: &[IafBox { u: 69.0, v: 10.0, pos: [-1.01, -2.1, 0.0], size: [2.0, 4.0, 7.0], inflate: 0.0, mirror: false }], children: &[] }
                ] }
            ] },
            IafPartSpec { name: "pelt_3", pivot: [0.0, 0.4, 5.6], rot: [0.3187, 0.0, 0.0], boxes: &[IafBox { u: 91.0, v: 49.0, pos: [-4.0, -3.4, 0.0], size: [8.0, 4.0, 9.0], inflate: 0.0, mirror: false }], children: &[] },
            IafPartSpec { name: "BackLegL1", pivot: [-2.5, -0.5, 9.3], rot: [0.0456, 0.0, 0.0], boxes: &[IafBox { u: 20.0, v: 52.0, pos: [-1.0, 0.0, -1.5], size: [2.0, 8.0, 5.0], inflate: 0.0, mirror: false }], children: &[
                IafPartSpec { name: "BackLegL2", pivot: [0.0, 7.5, 1.4], rot: [0.0, 0.0, 0.0], boxes: &[IafBox { u: 0.0, v: 44.0, pos: [-1.01, 0.0, -0.3], size: [2.0, 8.0, 2.0], inflate: 0.0, mirror: false }], children: &[] }
            ] }
        ] },
        IafPartSpec { name: "pelt_1", pivot: [0.0, -0.8, 0.6], rot: [0.5463, 0.0, 0.0], boxes: &[IafBox { u: 90.0, v: 49.0, pos: [-5.0, -3.4, 0.0], size: [10.0, 4.0, 9.0], inflate: 0.0, mirror: false }], children: &[] }
    ] },
];
const DREAD_BEAST_TEX: [f32; 2] = [256.0, 128.0];

static DREAD_GHOUL_SPEC: &[IafPartSpec] = &[
    IafPartSpec { name: "body", pivot: [0.0, 0.0, 0.0], rot: [0.0456, 0.0, 0.0], boxes: &[IafBox { u: 16.0, v: 16.0, pos: [-4.0, 0.0, -2.0], size: [8.0, 12.0, 4.0], inflate: 0.0, mirror: false }], children: &[
        IafPartSpec { name: "head", pivot: [0.0, 0.0, 0.0], rot: [0.0456, 0.0, 0.0], boxes: &[IafBox { u: 0.0, v: 0.0, pos: [-4.0, -7.4, -4.0], size: [8.0, 8.0, 8.0], inflate: 0.0, mirror: false }], children: &[
            IafPartSpec { name: "head2", pivot: [0.0, 0.4, 0.0], rot: [0.0, 0.0, 0.0], boxes: &[IafBox { u: 32.0, v: 0.0, pos: [-4.5, -6.4, -4.1], size: [9.0, 8.0, 8.0], inflate: 0.0, mirror: false }], children: &[] }
        ] },
        IafPartSpec { name: "legRight", pivot: [-1.9, 12.0, 0.1], rot: [-0.0456, 0.0, 0.0], boxes: &[IafBox { u: 0.0, v: 16.0, pos: [-2.0, 0.0, -2.0], size: [4.0, 12.0, 4.0], inflate: 0.0, mirror: false }], children: &[] },
        IafPartSpec { name: "legLeft", pivot: [1.9, 12.0, 0.1], rot: [-0.0456, 0.0, 0.0], boxes: &[IafBox { u: 0.0, v: 16.0, pos: [-2.0, 0.0, -2.0], size: [4.0, 12.0, 4.0], inflate: 0.0, mirror: true }], children: &[] },
        IafPartSpec { name: "armRight", pivot: [-4.0, 2.0, 0.0], rot: [-0.1367, 0.0911, 0.2276], boxes: &[IafBox { u: 40.0, v: 16.0, pos: [-3.0, -2.0, -2.0], size: [3.0, 12.0, 4.0], inflate: 0.0, mirror: false }], children: &[
            IafPartSpec { name: "clawsRight", pivot: [0.5, 11.0, 0.0], rot: [0.0, 0.0, -0.2897], boxes: &[IafBox { u: 56.0, v: 25.0, pos: [-3.0, -2.0, -2.0], size: [4.0, 3.0, 4.0], inflate: 0.0, mirror: false }], children: &[] }
        ] },
        IafPartSpec { name: "armLeft", pivot: [4.0, 2.0, 0.0], rot: [-0.1367, 0.0911, -0.2276], boxes: &[IafBox { u: 40.0, v: 16.0, pos: [0.0, -2.0, -2.0], size: [3.0, 12.0, 4.0], inflate: 0.0, mirror: true }], children: &[
            IafPartSpec { name: "clawsLeft", pivot: [-0.5, 11.0, 0.0], rot: [0.0, 0.0, 0.2897], boxes: &[IafBox { u: 56.0, v: 25.0, pos: [-1.0, -2.0, -2.0], size: [4.0, 3.0, 4.0], inflate: 0.0, mirror: true }], children: &[] }
        ] }
    ] },
];
const DREAD_GHOUL_TEX: [f32; 2] = [128.0, 64.0];

static DREAD_HORSE_SPEC: &[IafPartSpec] = &[
    IafPartSpec { name: "body", pivot: [0.0, 11.0, 5.0], rot: [0.0, 0.0, 0.0], boxes: &[IafBox { u: 0.0, v: 32.0, pos: [-5.0, -8.0, -17.0], size: [10.0, 10.0, 22.0], inflate: 0.05, mirror: false }], children: &[
        IafPartSpec { name: "tail", pivot: [0.0, -5.0, 5.0], rot: [0.52, 0.0, 0.0], boxes: &[IafBox { u: 42.0, v: 36.0, pos: [-1.5, 0.0, 0.0], size: [3.0, 14.0, 4.0], inflate: 0.0, mirror: false }], children: &[] }
    ] },
    IafPartSpec { name: "head", pivot: [0.0, 4.0, -10.0], rot: [0.52, 0.0, 0.0], boxes: &[IafBox { u: 0.0, v: 35.0, pos: [-2.05, -6.0, -2.0], size: [4.0, 12.0, 7.0], inflate: 0.0, mirror: false }, IafBox { u: 0.0, v: 13.0, pos: [-3.0, -11.0, -2.0], size: [6.0, 5.0, 7.0], inflate: 0.0, mirror: false }, IafBox { u: 0.0, v: 25.0, pos: [-2.0, -11.0, -7.0], size: [4.0, 5.0, 5.0], inflate: 0.0, mirror: false }, IafBox { u: 56.0, v: 36.0, pos: [-1.0, -11.0, 5.01], size: [2.0, 16.0, 2.0], inflate: 0.0, mirror: false }], children: &[] },
    IafPartSpec { name: "leg_fl", pivot: [4.0, 10.0, -10.0], rot: [0.0, 0.0, 0.0], boxes: &[IafBox { u: 48.0, v: 21.0, pos: [-3.0, -1.0, -1.9], size: [4.0, 15.0, 4.0], inflate: 0.0, mirror: true }], children: &[] },
    IafPartSpec { name: "leg_fr", pivot: [-4.0, 10.0, -10.0], rot: [0.0, 0.0, 0.0], boxes: &[IafBox { u: 48.0, v: 21.0, pos: [-1.0, -1.0, -1.9], size: [4.0, 15.0, 4.0], inflate: 0.0, mirror: false }], children: &[] },
    IafPartSpec { name: "leg_bl", pivot: [4.0, 10.0, 7.0], rot: [0.0, 0.0, 0.0], boxes: &[IafBox { u: 48.0, v: 21.0, pos: [-3.0, -1.0, -1.0], size: [4.0, 15.0, 4.0], inflate: 0.0, mirror: true }], children: &[] },
    IafPartSpec { name: "leg_br", pivot: [-4.0, 10.0, 7.0], rot: [0.0, 0.0, 0.0], boxes: &[IafBox { u: 48.0, v: 21.0, pos: [-1.0, -1.0, -1.0], size: [4.0, 15.0, 4.0], inflate: 0.0, mirror: false }], children: &[] },
];
const DREAD_HORSE_TEX: [f32; 2] = [64.0, 64.0];

static DREAD_KNIGHT_SPEC: &[IafPartSpec] = &[
    IafPartSpec { name: "body", pivot: [0.0, 0.0, 0.0], rot: [0.0, 0.0, 0.0], boxes: &[IafBox { u: 16.0, v: 16.0, pos: [-4.0, 0.0, -2.0], size: [8.0, 12.0, 4.0], inflate: 0.0, mirror: false }], children: &[
        IafPartSpec { name: "chestplate", pivot: [0.0, 0.1, 0.0], rot: [0.0, 0.0, 0.0], boxes: &[IafBox { u: 1.0, v: 32.0, pos: [-4.5, 0.0, -2.5], size: [9.0, 11.0, 5.0], inflate: 0.0, mirror: false }], children: &[] },
        IafPartSpec { name: "legRight", pivot: [-1.9, 12.0, 0.1], rot: [0.0, 0.0, 0.0], boxes: &[IafBox { u: 0.0, v: 16.0, pos: [-2.0, 0.0, -2.0], size: [4.0, 12.0, 4.0], inflate: 0.0, mirror: false }], children: &[
            IafPartSpec { name: "robeLowerRight", pivot: [0.0, -0.2, 0.0], rot: [0.0, 0.0, 0.0], boxes: &[IafBox { u: 58.0, v: 33.0, pos: [-2.1, 0.0, -2.5], size: [4.0, 7.0, 5.0], inflate: 0.0, mirror: true }], children: &[] }
        ] },
        IafPartSpec { name: "armLeft", pivot: [5.0, 2.0, 0.0], rot: [0.0, 0.1, -0.1], boxes: &[IafBox { u: 40.0, v: 16.0, pos: [-1.0, -2.0, -2.0], size: [4.0, 12.0, 4.0], inflate: 0.0, mirror: true }], children: &[
            IafPartSpec { name: "sleeveLeft", pivot: [0.0, -0.1, 0.0], rot: [0.0, 0.0, 0.0], boxes: &[IafBox { u: 35.0, v: 33.0, pos: [-1.0, -2.1, -2.5], size: [5.0, 6.0, 5.0], inflate: 0.0, mirror: true }], children: &[] }
        ] },
        IafPartSpec { name: "legLeft", pivot: [1.9, 12.0, 0.1], rot: [0.0, 0.0, 0.0], boxes: &[IafBox { u: 0.0, v: 16.0, pos: [-2.0, 0.0, -2.0], size: [4.0, 12.0, 4.0], inflate: 0.0, mirror: true }], children: &[
            IafPartSpec { name: "robeLowerLeft", pivot: [0.0, -0.2, 0.0], rot: [0.0, 0.0, 0.0], boxes: &[IafBox { u: 58.0, v: 33.0, pos: [-1.9, 0.0, -2.5], size: [4.0, 7.0, 5.0], inflate: 0.0, mirror: false }], children: &[] }
        ] },
        IafPartSpec { name: "head", pivot: [0.0, 0.0, 0.0], rot: [0.0, 0.0, 0.0], boxes: &[IafBox { u: 0.0, v: 0.0, pos: [-4.0, -8.0, -4.0], size: [8.0, 8.0, 8.0], inflate: 0.0, mirror: false }], children: &[
            IafPartSpec { name: "crown", pivot: [0.0, 0.0, 0.0], rot: [0.0, 0.0, 0.0], boxes: &[IafBox { u: 58.0, v: -1.0, pos: [-4.5, -10.2, -4.5], size: [9.0, 11.0, 9.0], inflate: 0.0, mirror: false }], children: &[] }
        ] },
        IafPartSpec { name: "cloak", pivot: [0.0, 0.1, 0.0], rot: [0.0456, 0.0, 0.0], boxes: &[IafBox { u: 81.0, v: 37.0, pos: [-4.5, 0.0, 2.3], size: [9.0, 21.0, 1.0], inflate: 0.0, mirror: false }], children: &[] },
        IafPartSpec { name: "armRight", pivot: [-5.0, 2.0, 0.0], rot: [0.0, -0.1, 0.1], boxes: &[IafBox { u: 40.0, v: 16.0, pos: [-3.0, -2.0, -2.0], size: [4.0, 12.0, 4.0], inflate: 0.0, mirror: false }], children: &[
            IafPartSpec { name: "sleeveRight", pivot: [0.0, -0.1, 0.0], rot: [0.0, 0.0, 0.0], boxes: &[IafBox { u: 35.0, v: 33.0, pos: [-4.0, -2.1, -2.5], size: [5.0, 6.0, 5.0], inflate: 0.0, mirror: false }], children: &[] }
        ] }
    ] },
];
const DREAD_KNIGHT_TEX: [f32; 2] = [128.0, 64.0];

static DREAD_LICH_SPEC: &[IafPartSpec] = &[
    IafPartSpec { name: "body", pivot: [0.0, 0.0, 0.0], rot: [0.0, 0.0, 0.0], boxes: &[IafBox { u: 16.0, v: 16.0, pos: [-4.0, 0.0, -2.0], size: [8.0, 12.0, 4.0], inflate: 0.0, mirror: false }], children: &[
        IafPartSpec { name: "legLeft", pivot: [2.0, 12.0, 0.1], rot: [0.0, 0.0, 0.0], boxes: &[IafBox { u: 0.0, v: 16.0, pos: [-1.0, 0.0, -1.0], size: [2.0, 12.0, 2.0], inflate: 0.0, mirror: true }], children: &[
            IafPartSpec { name: "robeLowerLeft", pivot: [0.0, 0.0, 0.0], rot: [0.0, 0.0, 0.0], boxes: &[IafBox { u: 48.0, v: 35.0, pos: [-2.0, 0.0, -2.0], size: [4.0, 12.0, 4.0], inflate: 0.0, mirror: false }], children: &[] }
        ] },
        IafPartSpec { name: "robe", pivot: [0.0, 0.1, 0.0], rot: [0.0, 0.0, 0.0], boxes: &[IafBox { u: 4.0, v: 34.0, pos: [-4.5, 0.0, -2.5], size: [9.0, 12.0, 5.0], inflate: 0.0, mirror: false }], children: &[] },
        IafPartSpec { name: "legRight", pivot: [-2.0, 12.0, 0.1], rot: [0.0, 0.0, 0.0], boxes: &[IafBox { u: 0.0, v: 16.0, pos: [-1.0, 0.0, -1.0], size: [2.0, 12.0, 2.0], inflate: 0.0, mirror: false }], children: &[
            IafPartSpec { name: "robeLowerRight", pivot: [0.0, 0.0, 0.0], rot: [0.0, 0.0, 0.0], boxes: &[IafBox { u: 48.0, v: 35.0, pos: [-2.0, 0.0, -2.0], size: [4.0, 12.0, 4.0], inflate: 0.0, mirror: true }], children: &[] }
        ] },
        IafPartSpec { name: "armRight", pivot: [-5.0, 2.0, 0.0], rot: [0.0, -0.1, 0.1], boxes: &[IafBox { u: 40.0, v: 16.0, pos: [-1.0, -2.0, -1.0], size: [2.0, 12.0, 2.0], inflate: 0.0, mirror: false }], children: &[
            IafPartSpec { name: "sleeveRight", pivot: [0.0, -0.1, 0.0], rot: [0.0, 0.0, 0.0], boxes: &[IafBox { u: 33.0, v: 35.0, pos: [-2.2, -2.0, -2.0], size: [3.0, 12.0, 4.0], inflate: 0.0, mirror: false }], children: &[] }
        ] },
        IafPartSpec { name: "head", pivot: [0.0, 0.0, 0.0], rot: [0.0, 0.0, 0.0], boxes: &[IafBox { u: 0.0, v: 0.0, pos: [-4.0, -8.0, -4.0], size: [8.0, 8.0, 8.0], inflate: 0.0, mirror: false }], children: &[
            IafPartSpec { name: "mask", pivot: [0.0, 0.0, 0.0], rot: [0.0, 0.0, 0.0], boxes: &[IafBox { u: 40.0, v: 6.0, pos: [-3.5, -10.0, -4.1], size: [7.0, 8.0, 0.0], inflate: 0.0, mirror: false }], children: &[] },
            IafPartSpec { name: "hood", pivot: [0.0, 0.0, 0.0], rot: [0.0, 0.0, 0.0], boxes: &[IafBox { u: 60.0, v: 0.0, pos: [-4.5, -8.6, -4.5], size: [9.0, 9.0, 9.0], inflate: 0.0, mirror: false }], children: &[] }
        ] },
        IafPartSpec { name: "armLeft", pivot: [5.0, 2.0, 0.0], rot: [0.0, 0.1, -0.1], boxes: &[IafBox { u: 40.0, v: 16.0, pos: [-1.0, -2.0, -1.0], size: [2.0, 12.0, 2.0], inflate: 0.0, mirror: true }], children: &[
            IafPartSpec { name: "sleeveLeft", pivot: [0.0, -0.1, 0.0], rot: [0.0, 0.0, 0.0], boxes: &[IafBox { u: 33.0, v: 35.0, pos: [-1.0, -2.0, -2.0], size: [3.0, 12.0, 4.0], inflate: 0.0, mirror: true }], children: &[] }
        ] }
    ] },
];
const DREAD_LICH_TEX: [f32; 2] = [128.0, 64.0];

static DREAD_LICH_SKULL_SPEC: &[IafPartSpec] = &[
    IafPartSpec { name: "bipedHead", pivot: [0.0, 0.0, 0.0], rot: [0.0, 0.0, 0.0], boxes: &[IafBox { u: 0.0, v: 0.0, pos: [-4.0, -8.0, -4.0], size: [8.0, 8.0, 8.0], inflate: 0.0, mirror: false }], children: &[] },
    IafPartSpec { name: "bipedHeadwear", pivot: [0.0, 0.0, 0.0], rot: [0.0, 0.0, 0.0], boxes: &[IafBox { u: 32.0, v: 0.0, pos: [-4.0, -8.0, -4.0], size: [8.0, 8.0, 8.0], inflate: 0.0, mirror: false }], children: &[] },
];
const DREAD_LICH_SKULL_TEX: [f32; 2] = [64.0, 32.0];

static DREAD_SCUTTLER_SPEC: &[IafPartSpec] = &[
    IafPartSpec { name: "Body2", pivot: [0.0, 8.6, -6.0], rot: [-0.0456, 0.0, 0.0], boxes: &[IafBox { u: 70.0, v: 53.0, pos: [-3.0, -2.7, -0.1], size: [6.0, 7.0, 4.0], inflate: 0.0, mirror: false }], children: &[
        IafPartSpec { name: "Body1", pivot: [0.0, -1.2, 2.0], rot: [0.0456, 0.0, 0.0], boxes: &[IafBox { u: 34.0, v: 47.0, pos: [-3.5, -2.1, -6.3], size: [7.0, 8.0, 9.0], inflate: 0.0, mirror: false }], children: &[
            IafPartSpec { name: "legTopR1", pivot: [-3.3, 1.0, 1.6], rot: [-0.4538, -0.6981, 0.9948], boxes: &[IafBox { u: 0.0, v: 54.0, pos: [-1.0, 0.0, -1.5], size: [2.0, 7.0, 3.0], inflate: 0.0, mirror: true }], children: &[
                IafPartSpec { name: "legMidR1_1", pivot: [0.0, 6.4, 0.1], rot: [0.0, 0.0, 1.1383], boxes: &[IafBox { u: 11.0, v: 50.0, pos: [-1.5, 0.0, -1.0], size: [3.0, 12.0, 2.0], inflate: 0.0, mirror: false }], children: &[
                    IafPartSpec { name: "legBottomR1", pivot: [0.0, 10.4, 0.0], rot: [0.0, 0.0, -1.3203], boxes: &[IafBox { u: 22.0, v: 51.0, pos: [-1.01, 0.0, -0.9], size: [2.0, 18.0, 2.0], inflate: 0.0, mirror: false }], children: &[] }
                ] }
            ] },
            IafPartSpec { name: "Neck1", pivot: [0.0, 3.0, -6.0], rot: [-0.2731, 0.0, 0.0], boxes: &[IafBox { u: 33.0, v: 22.0, pos: [-2.5, -4.7, -2.5], size: [5.0, 6.0, 3.0], inflate: 0.0, mirror: false }], children: &[
                IafPartSpec { name: "HeadBase", pivot: [0.0, -4.1, 0.6], rot: [1.1383, 0.0, 0.0], boxes: &[IafBox { u: 0.0, v: 0.0, pos: [-4.5, -2.51, -10.1], size: [9.0, 8.0, 10.0], inflate: 0.0, mirror: false }], children: &[
                    IafPartSpec { name: "palpTopL1", pivot: [2.4, -2.1, -9.4], rot: [-0.5918, 0.0, 0.0], boxes: &[IafBox { u: 0.0, v: 73.0, pos: [-1.5, 0.0, -0.5], size: [3.0, 7.0, 3.0], inflate: 0.0, mirror: true }], children: &[
                        IafPartSpec { name: "palpMidL1", pivot: [0.0, 6.4, 0.1], rot: [1.2292, 0.0, 0.0], boxes: &[IafBox { u: 12.0, v: 74.0, pos: [-1.0, 0.0, -1.0], size: [2.0, 4.0, 3.0], inflate: 0.0, mirror: true }], children: &[
                            IafPartSpec { name: "palpBottomR1", pivot: [0.0, 3.4, 0.0], rot: [0.7285, 0.0, 0.0], boxes: &[IafBox { u: 22.0, v: 72.0, pos: [-1.01, 0.0, -0.9], size: [2.0, 5.0, 2.0], inflate: 0.0, mirror: true }], children: &[] }
                        ] }
                    ] },
                    IafPartSpec { name: "palpTopR1", pivot: [-2.4, -2.0, -9.4], rot: [-0.5918, 0.0, 0.0], boxes: &[IafBox { u: 0.0, v: 73.0, pos: [-1.5, 0.0, -0.5], size: [3.0, 7.0, 3.0], inflate: 0.0, mirror: false }], children: &[
                        IafPartSpec { name: "palpMidR1", pivot: [0.0, 6.4, 0.1], rot: [1.2292, 0.0, 0.0], boxes: &[IafBox { u: 12.0, v: 74.0, pos: [-1.0, 0.0, -1.0], size: [2.0, 4.0, 3.0], inflate: 0.0, mirror: true }], children: &[
                            IafPartSpec { name: "palpBottomR1_1", pivot: [0.0, 3.4, 0.0], rot: [0.7285, 0.0, 0.0], boxes: &[IafBox { u: 22.0, v: 72.0, pos: [-1.01, 0.0, -0.9], size: [2.0, 5.0, 2.0], inflate: 0.0, mirror: true }], children: &[] }
                        ] }
                    ] }
                ] }
            ] },
            IafPartSpec { name: "legTopR1_1", pivot: [3.3, 1.0, 1.6], rot: [-0.4538, 0.6981, -0.9948], boxes: &[IafBox { u: 0.0, v: 54.0, pos: [-1.0, 0.0, -1.5], size: [2.0, 7.0, 3.0], inflate: 0.0, mirror: false }], children: &[
                IafPartSpec { name: "legMidR1_2", pivot: [0.0, 6.4, 0.1], rot: [0.0, 0.0, -1.1383], boxes: &[IafBox { u: 11.0, v: 50.0, pos: [-1.5, 0.0, -1.0], size: [3.0, 12.0, 2.0], inflate: 0.0, mirror: true }], children: &[
                    IafPartSpec { name: "legBottomR1_1", pivot: [0.0, 10.4, 0.0], rot: [0.0, 0.0, 1.3203], boxes: &[IafBox { u: 22.0, v: 51.0, pos: [-1.01, 0.0, -0.9], size: [2.0, 18.0, 2.0], inflate: 0.0, mirror: true }], children: &[] }
                ] }
            ] }
        ] },
        IafPartSpec { name: "legTopR2", pivot: [3.3, -1.0, 7.6], rot: [0.0, 0.0, -0.6981], boxes: &[IafBox { u: 0.0, v: 54.0, pos: [-1.0, 0.0, -1.5], size: [2.0, 7.0, 3.0], inflate: 0.0, mirror: false }], children: &[
            IafPartSpec { name: "legMidR2", pivot: [0.0, 6.4, 0.1], rot: [0.0, 0.0, -1.1383], boxes: &[IafBox { u: 11.0, v: 50.0, pos: [-1.5, 0.0, -1.0], size: [3.0, 12.0, 2.0], inflate: 0.0, mirror: true }], children: &[
                IafPartSpec { name: "legBottomR2", pivot: [0.0, 10.4, 0.0], rot: [0.0, 0.0, 1.3203], boxes: &[IafBox { u: 22.0, v: 51.0, pos: [-1.01, 0.0, -0.9], size: [2.0, 18.0, 2.0], inflate: 0.0, mirror: true }], children: &[] }
            ] }
        ] },
        IafPartSpec { name: "Body3", pivot: [0.0, 0.2, 4.1], rot: [0.0, 0.0, 0.0], boxes: &[IafBox { u: 36.0, v: 73.0, pos: [-4.5, -3.4, -1.4], size: [9.0, 8.0, 10.0], inflate: 0.0, mirror: false }], children: &[
            IafPartSpec { name: "Body4", pivot: [0.0, -0.4, 7.3], rot: [0.4098, 0.0, 0.0], boxes: &[IafBox { u: 58.0, v: 35.0, pos: [-3.0, -2.7, -1.5], size: [6.0, 7.0, 4.0], inflate: 0.0, mirror: false }], children: &[
                IafPartSpec { name: "Body5", pivot: [0.0, -0.4, 4.2], rot: [0.5009, 0.0, 0.0], boxes: &[IafBox { u: 82.0, v: 35.0, pos: [-3.5, -3.7, -4.0], size: [7.0, 8.0, 9.0], inflate: 0.0, mirror: false }], children: &[
                    IafPartSpec { name: "Tail1", pivot: [0.0, -2.4, 2.2], rot: [0.2731, 0.0, 0.0], boxes: &[IafBox { u: 64.0, v: 80.0, pos: [-6.5, -4.2, -2.1], size: [13.0, 13.0, 17.0], inflate: 0.0, mirror: false }], children: &[
                        IafPartSpec { name: "Tail2", pivot: [0.0, 0.6, 12.0], rot: [0.1367, 0.0, 0.0], boxes: &[IafBox { u: 60.0, v: 17.0, pos: [-4.0, -2.7, -0.1], size: [8.0, 8.0, 8.0], inflate: 0.0, mirror: false }], children: &[] }
                    ] }
                ] }
            ] },
            IafPartSpec { name: "legTopR3_1", pivot: [3.3, -1.0, 6.6], rot: [0.5009, -0.2276, -0.7741], boxes: &[IafBox { u: 0.0, v: 54.0, pos: [-1.0, 0.0, -1.5], size: [2.0, 7.0, 3.0], inflate: 0.0, mirror: false }], children: &[
                IafPartSpec { name: "legMidR3_1", pivot: [0.0, 6.4, 0.1], rot: [0.0, 0.0, -1.1383], boxes: &[IafBox { u: 11.0, v: 50.0, pos: [-1.5, 0.0, -1.0], size: [3.0, 12.0, 2.0], inflate: 0.0, mirror: true }], children: &[
                    IafPartSpec { name: "legBottomR3_1", pivot: [0.0, 10.4, 0.0], rot: [0.0, 0.0, 1.3203], boxes: &[IafBox { u: 22.0, v: 51.0, pos: [-1.01, 0.0, -0.9], size: [2.0, 18.0, 2.0], inflate: 0.0, mirror: true }], children: &[] }
                ] }
            ] },
            IafPartSpec { name: "legTopR3", pivot: [-3.3, -1.0, 6.6], rot: [0.5009, 0.2276, 0.7741], boxes: &[IafBox { u: 0.0, v: 54.0, pos: [-1.0, 0.0, -1.5], size: [2.0, 7.0, 3.0], inflate: 0.0, mirror: true }], children: &[
                IafPartSpec { name: "legMidR3", pivot: [0.0, 6.4, 0.1], rot: [0.0, 0.0, 1.1383], boxes: &[IafBox { u: 11.0, v: 50.0, pos: [-1.5, 0.0, -1.0], size: [3.0, 12.0, 2.0], inflate: 0.0, mirror: false }], children: &[
                    IafPartSpec { name: "legBottomR3", pivot: [0.0, 10.4, 0.0], rot: [0.0, 0.0, -1.3203], boxes: &[IafBox { u: 22.0, v: 51.0, pos: [-1.01, 0.0, -0.9], size: [2.0, 18.0, 2.0], inflate: 0.0, mirror: false }], children: &[] }
                ] }
            ] }
        ] },
        IafPartSpec { name: "legTopR2_1", pivot: [-3.3, -1.0, 7.6], rot: [0.0, 0.0, 0.6981], boxes: &[IafBox { u: 0.0, v: 54.0, pos: [-1.0, 0.0, -1.5], size: [2.0, 7.0, 3.0], inflate: 0.0, mirror: true }], children: &[
            IafPartSpec { name: "legMidR2_1", pivot: [0.0, 6.4, 0.1], rot: [0.0, 0.0, 1.1383], boxes: &[IafBox { u: 11.0, v: 50.0, pos: [-1.5, 0.0, -1.0], size: [3.0, 12.0, 2.0], inflate: 0.0, mirror: false }], children: &[
                IafPartSpec { name: "legBottomR2_1", pivot: [0.0, 10.4, 0.0], rot: [0.0, 0.0, -1.3203], boxes: &[IafBox { u: 22.0, v: 51.0, pos: [-1.01, 0.0, -0.9], size: [2.0, 18.0, 2.0], inflate: 0.0, mirror: false }], children: &[] }
            ] }
        ] }
    ] },
];
const DREAD_SCUTTLER_TEX: [f32; 2] = [128.0, 128.0];

static DREAD_THRALL_SPEC: &[IafPartSpec] = &[
    IafPartSpec { name: "body", pivot: [0.0, 0.0, 0.0], rot: [0.0, 0.0, 0.0], boxes: &[IafBox { u: 16.0, v: 16.0, pos: [-4.0, 0.0, -2.0], size: [8.0, 12.0, 4.0], inflate: 0.0, mirror: false }], children: &[] },
    IafPartSpec { name: "armRight", pivot: [-5.0, 2.0, 0.0], rot: [0.0, 0.0, 0.0], boxes: &[IafBox { u: 40.0, v: 16.0, pos: [-1.0, -2.0, -1.0], size: [2.0, 12.0, 2.0], inflate: 0.0, mirror: false }], children: &[] },
    IafPartSpec { name: "armLeft", pivot: [5.0, 2.0, 0.0], rot: [0.0, 0.0, 0.0], boxes: &[IafBox { u: 40.0, v: 16.0, pos: [-1.0, -2.0, -1.0], size: [2.0, 12.0, 2.0], inflate: 0.0, mirror: true }], children: &[] },
    IafPartSpec { name: "legRight", pivot: [-2.0, 12.0, 0.0], rot: [0.0, 0.0, 0.0], boxes: &[IafBox { u: 0.0, v: 16.0, pos: [-1.0, 0.0, -1.0], size: [2.0, 12.0, 2.0], inflate: 0.0, mirror: false }], children: &[] },
    IafPartSpec { name: "legLeft", pivot: [2.0, 12.0, 0.0], rot: [0.0, 0.0, 0.0], boxes: &[IafBox { u: 0.0, v: 16.0, pos: [-1.0, 0.0, -1.0], size: [2.0, 12.0, 2.0], inflate: 0.0, mirror: true }], children: &[] },
    IafPartSpec { name: "head", pivot: [0.0, 0.0, 0.0], rot: [0.0, 0.0, 0.0], boxes: &[IafBox { u: 0.0, v: 0.0, pos: [-4.0, -8.0, -4.0], size: [8.0, 8.0, 8.0], inflate: -0.5, mirror: false }], children: &[] },
    IafPartSpec { name: "headware", pivot: [0.0, 0.0, 0.0], rot: [0.0, 0.0, 0.0], boxes: &[IafBox { u: 32.0, v: 0.0, pos: [-4.0, -8.0, -4.0], size: [8.0, 8.0, 8.0], inflate: 0.0, mirror: false }], children: &[] },
];
const DREAD_THRALL_TEX: [f32; 2] = [64.0, 32.0];

static FIRE_DRAGON_SPEC: &[IafPartSpec] = &[
    IafPartSpec { name: "BodyUpper", pivot: [0.0, 11.6, -10.0], rot: [0.0911, 0.0, 0.0], boxes: &[IafBox { u: 67.0, v: 47.0, pos: [-3.0, -1.8, 0.0], size: [6.0, 7.0, 7.0], inflate: 0.0, mirror: false }], children: &[
        IafPartSpec { name: "BodyLower", pivot: [0.0, 0.0, 6.7], rot: [-0.0911, 0.0, 0.0], boxes: &[IafBox { u: 93.0, v: 47.0, pos: [-3.5, -1.5, 0.0], size: [7.0, 6.0, 7.0], inflate: 0.0, mirror: false }], children: &[
            IafPartSpec { name: "Tail1", pivot: [0.0, 0.8, 5.5], rot: [-0.0911, 0.0, 0.0], boxes: &[IafBox { u: 75.0, v: 35.0, pos: [-2.0, -2.0, 1.0], size: [4.0, 5.0, 6.0], inflate: 0.0, mirror: false }], children: &[
                IafPartSpec { name: "Tail2", pivot: [0.0, -0.1, 5.8], rot: [-0.1367, 0.0, 0.0], boxes: &[IafBox { u: 95.0, v: 33.0, pos: [-1.51, -1.6, 0.9], size: [3.0, 4.0, 8.0], inflate: 0.0, mirror: false }], children: &[
                    IafPartSpec { name: "Tail3", pivot: [0.0, -0.1, 7.7], rot: [0.0911, 0.0, 0.0], boxes: &[IafBox { u: 72.0, v: 21.0, pos: [-1.5, -1.3, 0.9], size: [3.0, 3.0, 9.0], inflate: 0.0, mirror: false }], children: &[
                        IafPartSpec { name: "Tail4", pivot: [0.0, 0.0, 8.6], rot: [0.0, 0.0, 0.0], boxes: &[IafBox { u: 94.0, v: 20.0, pos: [-1.0, -0.9, 1.0], size: [2.0, 2.0, 8.0], inflate: 0.0, mirror: false }], children: &[
                            IafPartSpec { name: "spike16", pivot: [0.0, -0.3, 3.8], rot: [0.8179, 0.0, 0.0], boxes: &[IafBox { u: 34.0, v: 34.0, pos: [-0.5, -0.5, -0.2], size: [1.0, 1.0, 2.0], inflate: 0.0, mirror: false }], children: &[] },
                            IafPartSpec { name: "spike17", pivot: [0.0, -0.5, 7.3], rot: [0.8179, 0.0, 0.0], boxes: &[IafBox { u: 34.0, v: 34.0, pos: [-0.5, -0.5, 0.0], size: [1.0, 1.0, 2.0], inflate: 0.0, mirror: false }], children: &[] },
                            IafPartSpec { name: "Tail5", pivot: [0.0, 0.0, 7.6], rot: [0.182, 0.0, 0.0], boxes: &[IafBox { u: 94.0, v: 9.0, pos: [-0.99, -0.9, 1.0], size: [2.0, 2.0, 8.0], inflate: 0.0, mirror: false }], children: &[
                                IafPartSpec { name: "Club", pivot: [0.0, -0.4, 7.5], rot: [0.0, 0.0, 0.0], boxes: &[IafBox { u: 42.0, v: 17.0, pos: [-2.0, -0.4, 1.0], size: [4.0, 2.0, 8.0], inflate: 0.0, mirror: false }], children: &[
                                    IafPartSpec { name: "spike20", pivot: [0.0, 0.0, 3.0], rot: [0.6433, 0.0, 0.0], boxes: &[IafBox { u: 22.0, v: 34.0, pos: [-0.5, -0.5, 0.0], size: [1.0, 1.0, 3.0], inflate: 0.0, mirror: false }], children: &[] },
                                    IafPartSpec { name: "spike21", pivot: [0.0, 0.0, 6.1], rot: [0.6688, 0.0, 0.0], boxes: &[IafBox { u: 22.0, v: 34.0, pos: [-0.5, -0.5, 0.0], size: [1.0, 1.0, 3.0], inflate: 0.0, mirror: false }], children: &[] },
                                    IafPartSpec { name: "spike22", pivot: [0.0, 0.0, 8.6], rot: [0.3732, 0.0, 0.0], boxes: &[IafBox { u: 22.0, v: 34.0, pos: [-0.5, -0.5, 0.0], size: [1.0, 1.0, 3.0], inflate: 0.0, mirror: false }], children: &[] }
                                ] },
                                IafPartSpec { name: "spike18", pivot: [0.0, -0.3, 3.8], rot: [0.8179, 0.0, 0.0], boxes: &[IafBox { u: 34.0, v: 34.0, pos: [-0.5, -0.5, -0.2], size: [1.0, 1.0, 2.0], inflate: 0.0, mirror: false }], children: &[] },
                                IafPartSpec { name: "spike19", pivot: [0.0, -0.5, 7.3], rot: [0.8179, 0.0, 0.0], boxes: &[IafBox { u: 34.0, v: 34.0, pos: [-0.5, -0.5, 0.0], size: [1.0, 1.0, 2.0], inflate: 0.0, mirror: false }], children: &[] }
                            ] }
                        ] },
                        IafPartSpec { name: "spike13", pivot: [0.0, -0.9, 2.0], rot: [0.8179, 0.0, 0.0], boxes: &[IafBox { u: 34.0, v: 34.0, pos: [-0.5, -0.5, 0.0], size: [1.0, 1.0, 2.0], inflate: 0.0, mirror: false }], children: &[] },
                        IafPartSpec { name: "spike14", pivot: [0.0, -0.8, 5.5], rot: [0.8179, 0.0, 0.0], boxes: &[IafBox { u: 34.0, v: 34.0, pos: [-0.5, -0.5, 0.0], size: [1.0, 1.0, 2.0], inflate: 0.0, mirror: false }], children: &[] },
                        IafPartSpec { name: "spike15", pivot: [0.0, -0.6, 8.9], rot: [0.8179, 0.0, 0.0], boxes: &[IafBox { u: 34.0, v: 34.0, pos: [-0.5, -0.5, -0.2], size: [1.0, 1.0, 2.0], inflate: 0.0, mirror: false }], children: &[] }
                    ] },
                    IafPartSpec { name: "spike11", pivot: [0.0, -1.2, 2.3], rot: [0.8179, 0.0, 0.0], boxes: &[IafBox { u: 34.0, v: 34.0, pos: [-0.5, -0.5, 0.0], size: [1.0, 1.0, 2.0], inflate: 0.0, mirror: false }], children: &[] },
                    IafPartSpec { name: "spike12", pivot: [0.0, -1.1, 5.8], rot: [0.8179, 0.0, 0.0], boxes: &[IafBox { u: 34.0, v: 34.0, pos: [-0.5, -0.5, 0.0], size: [1.0, 1.0, 2.0], inflate: 0.0, mirror: false }], children: &[] }
                ] },
                IafPartSpec { name: "spike10", pivot: [0.0, -1.6, 4.6], rot: [0.8179, 0.0, 0.0], boxes: &[IafBox { u: 34.0, v: 34.0, pos: [-0.5, -0.5, 0.0], size: [1.0, 1.0, 2.0], inflate: 0.0, mirror: false }], children: &[] }
            ] },
            IafPartSpec { name: "spike8", pivot: [0.0, -0.8, 2.8], rot: [0.8179, 0.0, 0.0], boxes: &[IafBox { u: 22.0, v: 34.0, pos: [-0.5, -0.5, 0.0], size: [1.0, 1.0, 3.0], inflate: 0.0, mirror: false }], children: &[] },
            IafPartSpec { name: "spike9", pivot: [0.0, -0.9, 6.5], rot: [0.8179, 0.0, 0.0], boxes: &[IafBox { u: 34.0, v: 34.0, pos: [-0.5, -0.5, 0.0], size: [1.0, 1.0, 2.0], inflate: 0.0, mirror: false }], children: &[] },
            IafPartSpec { name: "ThighR", pivot: [-3.7, 1.6, 6.0], rot: [-0.192, 0.0, 0.0], boxes: &[IafBox { u: 0.0, v: 23.0, pos: [-1.43, -0.5, -2.0], size: [3.0, 7.0, 4.0], inflate: 0.0, mirror: false }], children: &[
                IafPartSpec { name: "LegR", pivot: [0.0, 4.3, 1.9], rot: [-0.3316, 0.0, 0.0], boxes: &[IafBox { u: 15.0, v: 23.0, pos: [-1.0, -0.5, 0.0], size: [2.0, 7.0, 2.0], inflate: 0.0, mirror: false }], children: &[
                    IafPartSpec { name: "ToeR1", pivot: [1.0, 6.1, 1.0], rot: [0.4363, -0.1745, 0.0], boxes: &[IafBox { u: 2.0, v: 64.0, pos: [-0.5, -0.8, -3.1], size: [1.0, 2.0, 4.0], inflate: 0.0, mirror: false }], children: &[
                        IafPartSpec { name: "ToeR1_1", pivot: [0.0, 0.0, -2.45], rot: [0.1745, 0.0, 0.0], boxes: &[IafBox { u: 3.0, v: 73.0, pos: [-0.5, -0.8, -2.5], size: [1.0, 2.0, 2.0], inflate: 0.0, mirror: true }], children: &[] }
                    ] },
                    IafPartSpec { name: "ToeR2", pivot: [0.0, 5.9, 0.4], rot: [0.5236, 0.0, 0.0], boxes: &[IafBox { u: 2.0, v: 64.0, pos: [-0.5, -0.8, -3.1], size: [1.0, 2.0, 4.0], inflate: 0.0, mirror: false }], children: &[
                        IafPartSpec { name: "ToeR2_1", pivot: [0.0, 0.0, -2.45], rot: [0.1745, 0.0, 0.0], boxes: &[IafBox { u: 3.0, v: 73.0, pos: [-0.5, -0.8, -2.5], size: [1.0, 2.0, 2.0], inflate: 0.0, mirror: true }], children: &[] }
                    ] },
                    IafPartSpec { name: "ToeR3", pivot: [-1.0, 6.1, 1.0], rot: [0.4363, 0.1745, 0.0], boxes: &[IafBox { u: 2.0, v: 64.0, pos: [-0.5, -0.8, -3.1], size: [1.0, 2.0, 4.0], inflate: 0.0, mirror: false }], children: &[
                        IafPartSpec { name: "ToeR3_1", pivot: [0.0, 0.0, -2.45], rot: [0.1745, 0.0, 0.0], boxes: &[IafBox { u: 3.0, v: 73.0, pos: [-0.5, -0.8, -2.5], size: [1.0, 2.0, 2.0], inflate: 0.0, mirror: true }], children: &[] }
                    ] }
                ] }
            ] },
            IafPartSpec { name: "ThighL", pivot: [3.7, 1.6, 6.0], rot: [-0.192, 0.0, 0.0], boxes: &[IafBox { u: 0.0, v: 23.0, pos: [-1.43, -0.5, -2.0], size: [3.0, 7.0, 4.0], inflate: 0.0, mirror: true }], children: &[
                IafPartSpec { name: "LegL", pivot: [0.0, 4.3, 1.9], rot: [-0.3316, 0.0, 0.0], boxes: &[IafBox { u: 15.0, v: 23.0, pos: [-1.0, -0.5, 0.0], size: [2.0, 7.0, 2.0], inflate: 0.0, mirror: true }], children: &[
                    IafPartSpec { name: "ToeL3", pivot: [1.0, 6.1, 1.0], rot: [0.4363, -0.1745, 0.0], boxes: &[IafBox { u: 2.0, v: 64.0, pos: [-0.5, -0.8, -3.1], size: [1.0, 2.0, 4.0], inflate: 0.0, mirror: false }], children: &[
                        IafPartSpec { name: "ToeL3_1", pivot: [0.0, 0.0, -2.45], rot: [0.1745, 0.0, 0.0], boxes: &[IafBox { u: 3.0, v: 73.0, pos: [-0.5, -0.8, -2.5], size: [1.0, 2.0, 2.0], inflate: 0.0, mirror: false }], children: &[] }
                    ] },
                    IafPartSpec { name: "ToeL2", pivot: [0.0, 5.9, 0.4], rot: [0.5236, 0.0, 0.0], boxes: &[IafBox { u: 2.0, v: 64.0, pos: [-0.5, -0.8, -3.1], size: [1.0, 2.0, 4.0], inflate: 0.0, mirror: false }], children: &[
                        IafPartSpec { name: "ToeL2_1", pivot: [0.0, 0.0, -2.45], rot: [0.1745, 0.0, 0.0], boxes: &[IafBox { u: 3.0, v: 73.0, pos: [-0.5, -0.8, -2.5], size: [1.0, 2.0, 2.0], inflate: 0.0, mirror: false }], children: &[] }
                    ] },
                    IafPartSpec { name: "ToeL1", pivot: [-1.0, 6.1, 1.0], rot: [0.4363, 0.1745, 0.0], boxes: &[IafBox { u: 2.0, v: 64.0, pos: [-0.5, -0.8, -3.1], size: [1.0, 2.0, 4.0], inflate: 0.0, mirror: false }], children: &[
                        IafPartSpec { name: "ToeL1_1", pivot: [0.0, 0.0, -2.45], rot: [0.1745, 0.0, 0.0], boxes: &[IafBox { u: 3.0, v: 73.0, pos: [-0.5, -0.8, -2.5], size: [1.0, 2.0, 2.0], inflate: 0.0, mirror: false }], children: &[] }
                    ] }
                ] }
            ] }
        ] },
        IafPartSpec { name: "Neck1", pivot: [0.0, 0.5, 1.8], rot: [-0.0349, 0.0, 0.0], boxes: &[IafBox { u: 55.0, v: 43.0, pos: [-2.5, -2.0, -5.0], size: [5.0, 6.0, 4.0], inflate: 0.0, mirror: false }], children: &[
            IafPartSpec { name: "Neck2", pivot: [0.0, 1.2, -4.7], rot: [-0.0524, 0.0, 0.0], boxes: &[IafBox { u: 23.0, v: 39.0, pos: [-2.0, -2.7, -5.1], size: [4.0, 5.0, 7.0], inflate: 0.0, mirror: false }], children: &[
                IafPartSpec { name: "Neck3", pivot: [0.0, -0.8, -4.4], rot: [-0.2269, 0.0, 0.0], boxes: &[IafBox { u: 24.0, v: 63.0, pos: [-1.5, -1.6, -7.1], size: [3.0, 4.0, 8.0], inflate: 0.0, mirror: false }], children: &[
                    IafPartSpec { name: "spike1", pivot: [0.0, -1.0, -4.4], rot: [0.8179, 0.0, 0.0], boxes: &[IafBox { u: 34.0, v: 34.0, pos: [-0.5, -0.5, 0.0], size: [1.0, 1.0, 2.0], inflate: 0.0, mirror: false }], children: &[] },
                    IafPartSpec { name: "Head", pivot: [0.0, 0.1, -5.5], rot: [0.6807, 0.0, 0.0], boxes: &[IafBox { u: 6.0, v: 54.0, pos: [-2.0, -2.2, -4.0], size: [4.0, 4.0, 4.0], inflate: 0.0, mirror: false }], children: &[
                        IafPartSpec { name: "HeadFront", pivot: [0.0, -0.63, -3.8], rot: [-0.0087, 0.0, 0.0], boxes: &[IafBox { u: 6.0, v: 44.0, pos: [-1.5, -1.5, -5.0], size: [3.0, 3.0, 5.0], inflate: 0.0, mirror: false }], children: &[
                            IafPartSpec { name: "Teeth2", pivot: [0.0, -0.7, 0.1], rot: [0.0, 0.0, 0.0], boxes: &[IafBox { u: 6.0, v: 16.0, pos: [-0.48, 2.0, -5.11], size: [2.0, 1.0, 5.0], inflate: 0.0, mirror: true }], children: &[] },
                            IafPartSpec { name: "Teeth1", pivot: [-0.01, -0.7, 0.1], rot: [0.0, 0.0, 0.0], boxes: &[IafBox { u: 6.0, v: 16.0, pos: [-1.52, 2.0, -5.11], size: [2.0, 1.0, 5.0], inflate: 0.0, mirror: false }], children: &[] }
                        ] },
                        IafPartSpec { name: "Jaw", pivot: [0.0, 1.3, -3.3], rot: [-0.0456, 0.0, 0.0], boxes: &[IafBox { u: 34.0, v: 56.0, pos: [-1.5, -0.4, -5.5], size: [3.0, 1.0, 5.0], inflate: 0.0, mirror: false }], children: &[
                            IafPartSpec { name: "Teeth3", pivot: [0.0, 0.1, 0.0], rot: [0.0524, 0.0, -3.1416], boxes: &[IafBox { u: 8.0, v: 17.0, pos: [-0.6, 0.1, -5.3], size: [2.0, 1.0, 4.0], inflate: 0.0, mirror: true }], children: &[] },
                            IafPartSpec { name: "Teeth4", pivot: [0.0, 0.1, 0.0], rot: [0.0524, 0.0, -3.1416], boxes: &[IafBox { u: 8.0, v: 17.0, pos: [-1.4, 0.1, -5.3], size: [2.0, 1.0, 4.0], inflate: 0.0, mirror: false }], children: &[] }
                        ] },
                        IafPartSpec { name: "HornR", pivot: [-1.3, -1.6, -1.6], rot: [0.3491, -0.3316, -0.192], boxes: &[IafBox { u: 59.0, v: 34.0, pos: [-0.5, -0.5, 0.0], size: [1.0, 2.0, 4.0], inflate: 0.0, mirror: false }], children: &[
                            IafPartSpec { name: "HornR2", pivot: [-0.5, 0.3, 3.3], rot: [-0.0698, 0.0, 0.0], boxes: &[IafBox { u: 46.0, v: 36.0, pos: [0.01, -0.8, 0.0], size: [1.0, 1.0, 3.0], inflate: 0.0, mirror: false }], children: &[
                                IafPartSpec { name: "HornR3", pivot: [0.5, 0.0, 2.6], rot: [0.082, 0.0, 0.0], boxes: &[IafBox { u: 55.0, v: 30.0, pos: [-0.51, -0.8, 0.0], size: [1.0, 1.0, 2.0], inflate: 0.0, mirror: true }], children: &[] }
                            ] }
                        ] },
                        IafPartSpec { name: "HornL", pivot: [1.3, -1.6, -1.6], rot: [0.3491, 0.3316, 0.192], boxes: &[IafBox { u: 59.0, v: 34.0, pos: [-0.5, -0.5, 0.0], size: [1.0, 2.0, 4.0], inflate: 0.0, mirror: true }], children: &[
                            IafPartSpec { name: "HornL2", pivot: [-0.5, 0.3, 3.3], rot: [-0.0698, 0.0, 0.0], boxes: &[IafBox { u: 46.0, v: 36.0, pos: [-0.01, -0.8, 0.0], size: [1.0, 1.0, 3.0], inflate: 0.0, mirror: true }], children: &[
                                IafPartSpec { name: "HornL3", pivot: [0.5, 0.0, 2.6], rot: [0.082, 0.0, 0.0], boxes: &[IafBox { u: 55.0, v: 30.0, pos: [-0.51, -0.8, 0.0], size: [1.0, 1.0, 2.0], inflate: 0.0, mirror: true }], children: &[] }
                            ] }
                        ] },
                        IafPartSpec { name: "HornR4", pivot: [-1.3, -0.1, -1.8], rot: [-0.0524, -0.3142, 0.0], boxes: &[IafBox { u: 36.0, v: 28.0, pos: [-0.5, 0.0, 0.0], size: [1.0, 1.0, 4.0], inflate: 0.0, mirror: false }], children: &[
                            IafPartSpec { name: "HornR5", pivot: [0.0, 0.8, 3.6], rot: [0.1745, 0.0, 0.0], boxes: &[IafBox { u: 47.0, v: 30.0, pos: [-0.47, -0.8, 0.0], size: [1.0, 1.0, 2.0], inflate: 0.0, mirror: true }], children: &[] }
                        ] },
                        IafPartSpec { name: "HornL4", pivot: [1.3, -0.1, -1.8], rot: [-0.0524, 0.3142, 0.0], boxes: &[IafBox { u: 36.0, v: 28.0, pos: [-0.5, 0.0, 0.0], size: [1.0, 1.0, 4.0], inflate: 0.0, mirror: true }], children: &[
                            IafPartSpec { name: "HornL5", pivot: [0.0, 0.8, 3.6], rot: [0.1745, 0.0, 0.0], boxes: &[IafBox { u: 47.0, v: 30.0, pos: [-0.53, -0.8, 0.0], size: [1.0, 1.0, 2.0], inflate: 0.0, mirror: true }], children: &[] }
                        ] }
                    ] },
                    IafPartSpec { name: "spike2", pivot: [0.0, -1.1, -1.2], rot: [0.8652, 0.0, 0.0], boxes: &[IafBox { u: 34.0, v: 34.0, pos: [-0.5, -0.5, 0.0], size: [1.0, 1.0, 2.0], inflate: 0.0, mirror: false }], children: &[] }
                ] },
                IafPartSpec { name: "spike3", pivot: [0.0, -2.3, -2.4], rot: [0.9032, 0.0, 0.0], boxes: &[IafBox { u: 34.0, v: 34.0, pos: [-0.5, -0.5, 0.0], size: [1.0, 1.0, 2.0], inflate: 0.0, mirror: false }], children: &[] }
            ] },
            IafPartSpec { name: "spike4", pivot: [0.0, -1.6, -4.0], rot: [0.8179, 0.0, 0.0], boxes: &[IafBox { u: 34.0, v: 34.0, pos: [-0.5, -0.5, 0.0], size: [1.0, 1.0, 2.0], inflate: 0.0, mirror: false }], children: &[] }
        ] },
        IafPartSpec { name: "spike5", pivot: [0.0, -1.5, 1.0], rot: [0.8179, 0.0, 0.0], boxes: &[IafBox { u: 34.0, v: 34.0, pos: [-0.5, -0.5, 0.0], size: [1.0, 1.0, 2.0], inflate: 0.0, mirror: false }], children: &[] },
        IafPartSpec { name: "spike6", pivot: [0.0, -1.1, 3.5], rot: [0.8179, 0.0, 0.0], boxes: &[IafBox { u: 22.0, v: 34.0, pos: [-0.5, -0.5, 0.0], size: [1.0, 1.0, 3.0], inflate: 0.0, mirror: false }], children: &[] },
        IafPartSpec { name: "spike7", pivot: [0.0, -1.0, 6.5], rot: [0.8179, 0.0, 0.0], boxes: &[IafBox { u: 22.0, v: 34.0, pos: [-0.5, -0.5, 0.0], size: [1.0, 1.0, 3.0], inflate: 0.0, mirror: true }], children: &[] },
        IafPartSpec { name: "armL1", pivot: [3.7, -0.7, 3.0], rot: [0.1745, -0.0456, -1.5359], boxes: &[IafBox { u: 170.0, v: 31.0, pos: [-1.0, -1.5, -2.0], size: [2.0, 13.0, 4.0], inflate: 0.0, mirror: true }], children: &[
            IafPartSpec { name: "armL2", pivot: [-0.1, 11.3, -0.1], rot: [-0.7741, 0.0, 0.0], boxes: &[IafBox { u: 189.0, v: 27.0, pos: [-1.0, -1.5, -1.4], size: [2.0, 21.0, 3.0], inflate: 0.0, mirror: true }], children: &[
                IafPartSpec { name: "fingerL1_1", pivot: [-0.5, 19.3, -0.1], rot: [0.576, 0.0, 0.0], boxes: &[IafBox { u: 145.0, v: 23.0, pos: [-0.5, -0.5, -1.0], size: [1.0, 18.0, 2.0], inflate: 0.0, mirror: true }], children: &[
                    IafPartSpec { name: "fingerL1_2", pivot: [0.0, 17.4, 0.1], rot: [0.1745, 0.0, 0.0], boxes: &[IafBox { u: 152.0, v: 23.0, pos: [-0.52, -0.5, -1.0], size: [1.0, 17.0, 2.0], inflate: 0.0, mirror: true }], children: &[] },
                    IafPartSpec { name: "membraneL1", pivot: [-0.5, 0.4, -0.5], rot: [0.0911, 0.0, 0.0], boxes: &[IafBox { u: 54.0, v: 73.0, pos: [0.5, -1.0, 0.0], size: [0.0, 33.0, 18.0], inflate: 0.0, mirror: true }], children: &[] }
                ] },
                IafPartSpec { name: "fingerL2_1", pivot: [-0.3, 18.6, -0.1], rot: [1.1383, 0.0, 0.0], boxes: &[IafBox { u: 145.0, v: 23.0, pos: [-0.5, -0.5, -1.0], size: [1.0, 17.0, 2.0], inflate: 0.0, mirror: true }], children: &[
                    IafPartSpec { name: "fingerL2_2", pivot: [0.0, 16.4, 0.1], rot: [0.1745, 0.0, 0.0], boxes: &[IafBox { u: 160.0, v: 23.0, pos: [-0.52, -0.5, -1.0], size: [1.0, 16.0, 2.0], inflate: 0.0, mirror: true }], children: &[] },
                    IafPartSpec { name: "membraneL2", pivot: [-0.5, 0.4, -0.9], rot: [0.0911, 0.0, 0.0], boxes: &[IafBox { u: 54.0, v: 75.0, pos: [0.5, -0.5, 0.0], size: [0.0, 32.0, 18.0], inflate: 0.0, mirror: true }], children: &[] }
                ] },
                IafPartSpec { name: "fingerL3_1", pivot: [-0.2, 18.3, -0.1], rot: [1.7301, 0.0, 0.0], boxes: &[IafBox { u: 145.0, v: 23.0, pos: [-0.5, -0.5, -1.0], size: [1.0, 16.0, 2.0], inflate: 0.0, mirror: true }], children: &[
                    IafPartSpec { name: "fingerL3_2", pivot: [0.0, 15.4, 0.1], rot: [0.1745, 0.0, 0.0], boxes: &[IafBox { u: 151.0, v: 52.0, pos: [-0.52, -0.5, -1.0], size: [1.0, 15.0, 2.0], inflate: 0.0, mirror: true }], children: &[] },
                    IafPartSpec { name: "membraneL3", pivot: [-0.5, 0.2, -1.1], rot: [0.0911, 0.0, 0.0], boxes: &[IafBox { u: 54.0, v: 77.0, pos: [0.5, -0.5, 0.0], size: [0.0, 30.0, 18.0], inflate: 0.0, mirror: true }], children: &[] }
                ] },
                IafPartSpec { name: "fingerL4_1", pivot: [-0.1, 18.3, -0.1], rot: [2.322, 0.0, 0.0], boxes: &[IafBox { u: 145.0, v: 23.0, pos: [-0.5, -0.5, -1.0], size: [1.0, 16.0, 2.0], inflate: 0.0, mirror: true }], children: &[
                    IafPartSpec { name: "fingerL4_2", pivot: [0.0, 15.4, 0.1], rot: [0.1745, 0.0, 0.0], boxes: &[IafBox { u: 151.0, v: 52.0, pos: [-0.52, -0.5, -1.0], size: [1.0, 15.0, 2.0], inflate: 0.0, mirror: true }], children: &[] },
                    IafPartSpec { name: "membraneL4", pivot: [-0.5, 0.2, -1.1], rot: [0.0873, 0.0, 0.0], boxes: &[IafBox { u: 54.0, v: 77.0, pos: [0.5, -0.5, 0.0], size: [0.0, 30.0, 18.0], inflate: 0.0, mirror: true }], children: &[] }
                ] },
                IafPartSpec { name: "membraneL5", pivot: [-0.5, 17.8, 2.0], rot: [2.5042, 0.0, 0.0], boxes: &[IafBox { u: 106.0, v: 73.0, pos: [0.5, -0.5, 0.0], size: [0.0, 27.0, 18.0], inflate: 0.0, mirror: true }], children: &[] },
                IafPartSpec { name: "ClawL", pivot: [0.1, 19.0, -0.1], rot: [0.0, 0.6981, 1.5708], boxes: &[IafBox { u: 128.0, v: 44.0, pos: [-0.3, -0.8, -0.5], size: [2.0, 2.0, 1.0], inflate: 0.0, mirror: true }], children: &[
                    IafPartSpec { name: "ClawL2", pivot: [2.0, 0.0, 0.0], rot: [0.0, 0.0, 0.0], boxes: &[IafBox { u: 128.0, v: 52.0, pos: [-0.3, -0.8, -0.5], size: [2.0, 2.0, 1.0], inflate: 0.0, mirror: true }], children: &[
                        IafPartSpec { name: "ClawL3", pivot: [0.0, 0.0, 0.0], rot: [0.0, 0.0, 0.0], boxes: &[IafBox { u: 128.0, v: 61.0, pos: [-0.8, 0.7, -0.5], size: [2.0, 1.0, 1.0], inflate: 0.0, mirror: true }], children: &[] }
                    ] }
                ] }
            ] },
            IafPartSpec { name: "membraneL6", pivot: [-0.57, -1.9, 2.5], rot: [-1.457, 0.0, 0.0], boxes: &[IafBox { u: 156.0, v: 82.0, pos: [0.5, -8.8, 0.8], size: [0.0, 11.0, 13.0], inflate: 0.0, mirror: true }], children: &[] }
        ] },
        IafPartSpec { name: "armR1", pivot: [-3.7, -0.7, 3.0], rot: [0.1745, 0.0456, 1.5359], boxes: &[IafBox { u: 170.0, v: 31.0, pos: [-1.0, -1.5, -2.0], size: [2.0, 13.0, 4.0], inflate: 0.0, mirror: false }], children: &[
            IafPartSpec { name: "armR2", pivot: [0.1, 11.3, -0.1], rot: [-0.7741, 0.0, 0.0], boxes: &[IafBox { u: 189.0, v: 27.0, pos: [-1.0, -1.5, -1.4], size: [2.0, 21.0, 3.0], inflate: 0.0, mirror: false }], children: &[
                IafPartSpec { name: "fingerR1_1", pivot: [0.5, 19.3, -0.1], rot: [0.576, 0.0, 0.0], boxes: &[IafBox { u: 145.0, v: 23.0, pos: [-0.5, -0.5, -1.0], size: [1.0, 18.0, 2.0], inflate: 0.0, mirror: false }], children: &[
                    IafPartSpec { name: "fingerR_2", pivot: [0.0, 17.4, 0.1], rot: [0.1745, 0.0, 0.0], boxes: &[IafBox { u: 152.0, v: 23.0, pos: [-0.5, -0.5, -1.0], size: [1.0, 17.0, 2.0], inflate: 0.0, mirror: false }], children: &[] },
                    IafPartSpec { name: "membraneR1", pivot: [0.5, 0.4, -0.5], rot: [0.0911, 0.0, 0.0], boxes: &[IafBox { u: 54.0, v: 73.0, pos: [-0.5, -1.0, 0.0], size: [0.0, 33.0, 18.0], inflate: 0.0, mirror: false }], children: &[] }
                ] },
                IafPartSpec { name: "fingerR2_1", pivot: [0.3, 18.6, -0.1], rot: [1.1383, 0.0, 0.0], boxes: &[IafBox { u: 145.0, v: 23.0, pos: [-0.5, -0.5, -1.0], size: [1.0, 17.0, 2.0], inflate: 0.0, mirror: false }], children: &[
                    IafPartSpec { name: "fingerR2_2", pivot: [0.0, 16.4, 0.1], rot: [0.1745, 0.0, 0.0], boxes: &[IafBox { u: 160.0, v: 23.0, pos: [-0.48, -0.5, -1.0], size: [1.0, 16.0, 2.0], inflate: 0.0, mirror: false }], children: &[] },
                    IafPartSpec { name: "membraneR2", pivot: [0.5, 0.4, -0.9], rot: [0.0911, 0.0, 0.0], boxes: &[IafBox { u: 54.0, v: 75.0, pos: [-0.5, -0.5, 0.0], size: [0.0, 32.0, 18.0], inflate: 0.0, mirror: false }], children: &[] }
                ] },
                IafPartSpec { name: "fingerR3_1", pivot: [0.2, 18.3, -0.1], rot: [1.7301, 0.0, 0.0], boxes: &[IafBox { u: 145.0, v: 23.0, pos: [-0.5, -0.5, -1.0], size: [1.0, 16.0, 2.0], inflate: 0.0, mirror: false }], children: &[
                    IafPartSpec { name: "fingerR3_2", pivot: [0.0, 15.4, 0.1], rot: [0.1745, 0.0, 0.0], boxes: &[IafBox { u: 151.0, v: 52.0, pos: [-0.48, -0.5, -1.0], size: [1.0, 15.0, 2.0], inflate: 0.0, mirror: false }], children: &[] },
                    IafPartSpec { name: "membraneR3", pivot: [0.5, 0.2, -1.1], rot: [0.0911, 0.0, 0.0], boxes: &[IafBox { u: 54.0, v: 77.0, pos: [-0.5, -0.5, 0.0], size: [0.0, 30.0, 18.0], inflate: 0.0, mirror: false }], children: &[] }
                ] },
                IafPartSpec { name: "fingerR4_1", pivot: [0.1, 18.3, -0.1], rot: [2.322, 0.0, 0.0], boxes: &[IafBox { u: 145.0, v: 23.0, pos: [-0.5, -0.5, -1.0], size: [1.0, 16.0, 2.0], inflate: 0.0, mirror: false }], children: &[
                    IafPartSpec { name: "fingerR4_2", pivot: [0.0, 15.4, 0.1], rot: [0.1745, 0.0, 0.0], boxes: &[IafBox { u: 151.0, v: 52.0, pos: [-0.48, -0.5, -1.0], size: [1.0, 15.0, 2.0], inflate: 0.0, mirror: false }], children: &[] },
                    IafPartSpec { name: "membraneR4", pivot: [0.5, 0.2, -1.1], rot: [0.0873, 0.0, 0.0], boxes: &[IafBox { u: 54.0, v: 77.0, pos: [-0.5, -0.5, 0.0], size: [0.0, 30.0, 18.0], inflate: 0.0, mirror: false }], children: &[] }
                ] },
                IafPartSpec { name: "membraneR5", pivot: [0.5, 17.8, 2.0], rot: [2.5042, 0.0, 0.0], boxes: &[IafBox { u: 106.0, v: 73.0, pos: [-0.5, -0.5, 0.0], size: [0.0, 27.0, 18.0], inflate: 0.0, mirror: false }], children: &[] },
                IafPartSpec { name: "ClawR", pivot: [-0.1, 19.0, -0.1], rot: [3.1416, 0.6981, 1.5708], boxes: &[IafBox { u: 128.0, v: 44.0, pos: [-0.3, -0.8, -0.5], size: [2.0, 2.0, 1.0], inflate: 0.0, mirror: true }], children: &[
                    IafPartSpec { name: "ClawR2", pivot: [2.0, 0.0, 0.0], rot: [0.0, 0.0, 0.0], boxes: &[IafBox { u: 128.0, v: 52.0, pos: [-0.3, -0.8, -0.5], size: [2.0, 2.0, 1.0], inflate: 0.0, mirror: true }], children: &[
                        IafPartSpec { name: "ClawR3", pivot: [0.0, 0.0, 0.0], rot: [0.0, 0.0, 0.0], boxes: &[IafBox { u: 128.0, v: 61.0, pos: [-0.8, 0.7, -0.5], size: [2.0, 1.0, 1.0], inflate: 0.0, mirror: true }], children: &[] }
                    ] }
                ] }
            ] },
            IafPartSpec { name: "membraneR6", pivot: [0.57, -1.9, 2.5], rot: [-1.457, 0.0, 0.0], boxes: &[IafBox { u: 156.0, v: 82.0, pos: [-0.5, -8.8, 0.8], size: [0.0, 11.0, 13.0], inflate: 0.0, mirror: false }], children: &[] }
        ] }
    ] },
];
const FIRE_DRAGON_TEX: [f32; 2] = [256.0, 128.0];

static GHOST_SPEC: &[IafPartSpec] = &[
    IafPartSpec { name: "body", pivot: [0.0, 0.0, 0.0], rot: [0.0, 0.0, 0.0], boxes: &[IafBox { u: 16.0, v: 16.0, pos: [-4.0, 0.0, -2.0], size: [8.0, 12.0, 4.0], inflate: 0.0, mirror: false }], children: &[
        IafPartSpec { name: "armLeft", pivot: [5.0, 2.0, 0.0], rot: [-1.457, 0.1, -0.1], boxes: &[IafBox { u: 40.0, v: 16.0, pos: [-1.0, -2.0, -1.0], size: [2.0, 12.0, 2.0], inflate: 0.0, mirror: true }], children: &[
            IafPartSpec { name: "sleeveLeft", pivot: [0.0, -0.1, 0.0], rot: [0.0, 0.0, 0.0], boxes: &[IafBox { u: 33.0, v: 35.0, pos: [-1.0, -2.0, -2.0], size: [3.0, 12.0, 4.0], inflate: 0.0, mirror: true }], children: &[] }
        ] },
        IafPartSpec { name: "legLeft", pivot: [2.2, 12.0, 0.1], rot: [0.0, 0.0, 0.0], boxes: &[IafBox { u: 0.0, v: 16.0, pos: [-1.0, 0.0, -1.0], size: [2.0, 12.0, 2.0], inflate: 0.0, mirror: true }], children: &[
            IafPartSpec { name: "robeLowerLeft", pivot: [0.0, 0.0, 0.0], rot: [0.0, 0.0, 0.0], boxes: &[IafBox { u: 48.0, v: 35.0, pos: [-2.0, 0.0, -2.0], size: [4.0, 12.0, 4.0], inflate: 0.0, mirror: false }], children: &[] }
        ] },
        IafPartSpec { name: "head", pivot: [0.0, 0.0, 0.0], rot: [0.0, 0.0, 0.0], boxes: &[IafBox { u: 0.0, v: 0.0, pos: [-4.0, -8.0, -4.0], size: [8.0, 8.0, 8.0], inflate: 0.0, mirror: false }], children: &[
            IafPartSpec { name: "hood", pivot: [0.0, 0.0, 0.0], rot: [0.0, 0.0, 0.0], boxes: &[IafBox { u: 60.0, v: 0.0, pos: [-4.5, -8.6, -4.5], size: [9.0, 9.0, 9.0], inflate: 0.0, mirror: false }], children: &[] },
            IafPartSpec { name: "mask", pivot: [0.0, 0.0, 0.0], rot: [0.0, 0.0, 0.0], boxes: &[IafBox { u: 40.0, v: 8.0, pos: [-4.0, -8.6, -4.4], size: [8.0, 8.0, 0.0], inflate: 0.0, mirror: false }], children: &[
                IafPartSpec { name: "jaw", pivot: [0.0, -1.4, 0.2], rot: [0.1367, 0.0, 0.0], boxes: &[IafBox { u: 98.0, v: 8.0, pos: [-2.0, 0.0, -4.5], size: [4.0, 2.0, 8.0], inflate: 0.0, mirror: false }], children: &[] }
            ] }
        ] },
        IafPartSpec { name: "armRight", pivot: [-5.0, 2.0, 0.0], rot: [-1.457, -0.1, 0.1], boxes: &[IafBox { u: 40.0, v: 16.0, pos: [-1.0, -2.0, -1.0], size: [2.0, 12.0, 2.0], inflate: 0.0, mirror: false }], children: &[
            IafPartSpec { name: "sleeveRight", pivot: [0.0, -0.1, 0.0], rot: [0.0, 0.0, 0.0], boxes: &[IafBox { u: 33.0, v: 35.0, pos: [-2.2, -2.0, -2.0], size: [3.0, 12.0, 4.0], inflate: 0.0, mirror: false }], children: &[] }
        ] },
        IafPartSpec { name: "robe", pivot: [0.0, 0.1, 0.0], rot: [0.0, 0.0, 0.0], boxes: &[IafBox { u: 4.0, v: 34.0, pos: [-4.5, 0.0, -2.5], size: [9.0, 12.0, 5.0], inflate: 0.0, mirror: false }], children: &[] },
        IafPartSpec { name: "legRight", pivot: [-2.3, 12.0, 0.1], rot: [0.0, 0.0, 0.0], boxes: &[IafBox { u: 0.0, v: 16.0, pos: [-1.0, 0.0, -1.0], size: [2.0, 12.0, 2.0], inflate: 0.0, mirror: false }], children: &[
            IafPartSpec { name: "robeLowerRight", pivot: [0.0, 0.0, 0.0], rot: [0.0, 0.0, 0.0], boxes: &[IafBox { u: 48.0, v: 35.0, pos: [-2.0, 0.0, -2.0], size: [4.0, 12.0, 4.0], inflate: 0.0, mirror: true }], children: &[] }
        ] }
    ] },
];
const GHOST_TEX: [f32; 2] = [128.0, 64.0];

static GHOST_SWORD_MESH_SPEC: &[IafPartSpec] = &[
    IafPartSpec { name: "blade", pivot: [0.0, 18.0, 0.0], rot: [0.0, 0.0, 0.0], boxes: &[IafBox { u: 0.0, v: 0.0, pos: [-1.0, -0.5, -9.0], size: [2.0, 1.0, 14.0], inflate: 0.0, mirror: false }, IafBox { u: 0.0, v: 0.0, pos: [-3.5, -0.5, 2.0], size: [7.0, 1.0, 1.5], inflate: 0.0, mirror: false }], children: &[] },
];
const GHOST_SWORD_MESH_TEX: [f32; 2] = [16.0, 16.0];

static GORGON_SPEC: &[IafPartSpec] = &[
    IafPartSpec { name: "Tail_1", pivot: [0.0, 6.2, -5.0], rot: [-0.0225, 0.0, 0.0], boxes: &[IafBox { u: 2.0, v: 72.0, pos: [-4.0, 0.0, -2.4], size: [8.0, 6.0, 5.0], inflate: 0.1, mirror: false }], children: &[
        IafPartSpec { name: "Tail_2", pivot: [0.0, 5.3, -0.5], rot: [0.1129, 0.0, 0.0], boxes: &[IafBox { u: 38.0, v: 78.0, pos: [-4.0, 0.0, -2.4], size: [8.0, 6.0, 7.0], inflate: 0.0, mirror: false }], children: &[
            IafPartSpec { name: "Tail_3", pivot: [0.0, 4.1, -0.9], rot: [0.7398, 0.0, 0.0], boxes: &[IafBox { u: 0.0, v: 91.0, pos: [-3.5, 0.0, -2.4], size: [7.0, 7.0, 7.0], inflate: 0.0, mirror: false }], children: &[
                IafPartSpec { name: "Tail_4", pivot: [0.0, 5.6, 0.1], rot: [0.4554, 0.0, 0.0], boxes: &[IafBox { u: 38.0, v: 94.0, pos: [-3.52, 0.0, -2.7], size: [7.0, 9.0, 7.0], inflate: 0.0, mirror: false }], children: &[
                    IafPartSpec { name: "Tail_5", pivot: [0.0, 7.7, -0.1], rot: [0.2731, 0.0, 0.0], boxes: &[IafBox { u: 79.0, v: 68.0, pos: [-3.52, 0.0, -2.7], size: [7.0, 14.0, 7.0], inflate: 0.0, mirror: false }], children: &[
                        IafPartSpec { name: "Tail_6", pivot: [0.0, 13.18, -0.09], rot: [0.0, 0.0, 0.0], boxes: &[IafBox { u: 80.0, v: 94.0, pos: [-3.0, -1.0, -2.4], size: [6.0, 13.0, 6.0], inflate: 0.0, mirror: false }], children: &[
                            IafPartSpec { name: "Tail_7", pivot: [0.0, 11.2, -0.1], rot: [0.0, 0.0, 0.0], boxes: &[IafBox { u: 88.0, v: 48.0, pos: [-2.5, -0.9, -1.9], size: [5.0, 11.0, 5.0], inflate: 0.0, mirror: false }], children: &[
                                IafPartSpec { name: "Tail_8", pivot: [0.0, 8.2, 0.4], rot: [0.0456, 0.0, 0.0], boxes: &[IafBox { u: 93.0, v: 27.0, pos: [-2.0, 0.1, -1.9], size: [4.0, 10.0, 4.0], inflate: 0.0, mirror: false }], children: &[
                                    IafPartSpec { name: "Tail_9", pivot: [0.0, 8.8, -0.1], rot: [0.0456, 0.0, 0.0], boxes: &[IafBox { u: 76.0, v: 33.0, pos: [-1.5, 0.1, -1.3], size: [3.0, 10.0, 3.0], inflate: 0.0, mirror: false }], children: &[] }
                                ] }
                            ] }
                        ] }
                    ] }
                ] }
            ] }
        ] },
        IafPartSpec { name: "Body", pivot: [0.0, 0.9, 0.1], rot: [0.0225, 0.0, 0.0], boxes: &[IafBox { u: 16.0, v: 16.0, pos: [-4.0, -12.0, -2.0], size: [8.0, 12.0, 4.0], inflate: 0.0, mirror: false }], children: &[
            IafPartSpec { name: "Head", pivot: [0.0, -12.0, 0.0], rot: [0.0677, 0.0, 0.0], boxes: &[IafBox { u: 0.0, v: 0.0, pos: [-4.0, -8.0, -4.0], size: [8.0, 8.0, 8.0], inflate: 0.0, mirror: false }], children: &[
                IafPartSpec { name: "Head_Details", pivot: [0.0, 0.0, 0.0], rot: [0.0, 0.0, 0.0], boxes: &[IafBox { u: 32.0, v: 0.0, pos: [-4.0, -8.0, -4.0], size: [8.0, 8.0, 8.0], inflate: 0.0, mirror: false }], children: &[
                    IafPartSpec { name: "SnakeBaseR6", pivot: [-3.0, -6.5, 2.3], rot: [-1.7977, 0.0, -1.9897], boxes: &[IafBox { u: 25.0, v: 50.0, pos: [-0.5, -1.0, -5.8], size: [1.0, 1.0, 6.0], inflate: 0.0, mirror: false }], children: &[
                        IafPartSpec { name: "SnakeBodyR6", pivot: [0.0, 0.4, -5.6], rot: [1.3786, -1.017, -0.6554], boxes: &[IafBox { u: 43.0, v: 52.0, pos: [-0.5, -1.0, -5.0], size: [1.0, 1.0, 6.0], inflate: 0.0, mirror: false }], children: &[
                            IafPartSpec { name: "SnakeHeadR6", pivot: [0.0, 0.1, -4.3], rot: [0.7679, -0.6109, 0.8727], boxes: &[IafBox { u: 6.0, v: 36.0, pos: [-1.0, -1.3, -2.5], size: [2.0, 1.0, 3.0], inflate: 0.0, mirror: false }], children: &[
                                IafPartSpec { name: "SnakeFang2R6", pivot: [1.75, -0.09, -0.2], rot: [0.0, 0.0, 0.0], boxes: &[IafBox { u: 31.0, v: 37.0, pos: [-1.0, -0.3, -2.2], size: [0.0, 1.0, 1.0], inflate: 0.0, mirror: false }], children: &[] },
                                IafPartSpec { name: "SnakeFang1R6", pivot: [0.25, -0.09, -0.2], rot: [0.0, 0.0, 0.0], boxes: &[IafBox { u: 31.0, v: 37.0, pos: [-1.0, -0.3, -2.2], size: [0.0, 1.0, 1.0], inflate: 0.0, mirror: false }], children: &[] },
                                IafPartSpec { name: "SnakeJawR6", pivot: [0.0, 0.11, -0.3], rot: [0.0, 0.0, 0.0], boxes: &[IafBox { u: 15.0, v: 37.0, pos: [-1.0, -0.3, -2.2], size: [2.0, 1.0, 3.0], inflate: 0.0, mirror: false }], children: &[] }
                            ] }
                        ] }
                    ] },
                    IafPartSpec { name: "SnakeBaseR1", pivot: [-3.0, -5.5, -2.7], rot: [-1.6047, 0.0, -0.2269], boxes: &[IafBox { u: 25.0, v: 50.0, pos: [-0.5, -1.0, -5.8], size: [1.0, 1.0, 6.0], inflate: 0.0, mirror: false }], children: &[
                        IafPartSpec { name: "SnakeBodyR1", pivot: [0.0, 0.4, -5.6], rot: [1.6499, 0.0, 0.0], boxes: &[IafBox { u: 43.0, v: 52.0, pos: [-0.5, -1.0, -5.0], size: [1.0, 1.0, 6.0], inflate: 0.0, mirror: false }], children: &[
                            IafPartSpec { name: "SnakeHeadR1", pivot: [0.0, 0.1, -4.3], rot: [-0.1129, -0.0677, 0.2033], boxes: &[IafBox { u: 6.0, v: 36.0, pos: [-1.0, -1.3, -2.5], size: [2.0, 1.0, 3.0], inflate: 0.0, mirror: false }], children: &[
                                IafPartSpec { name: "SnakeJawR1", pivot: [0.0, 0.11, -0.3], rot: [0.0, 0.0, 0.0], boxes: &[IafBox { u: 15.0, v: 37.0, pos: [-1.0, -0.3, -2.2], size: [2.0, 1.0, 3.0], inflate: 0.0, mirror: false }], children: &[] },
                                IafPartSpec { name: "SnakeFang2R1", pivot: [1.75, -0.09, -0.2], rot: [0.0, 0.0, 0.0], boxes: &[IafBox { u: 31.0, v: 37.0, pos: [-1.0, -0.3, -2.2], size: [0.0, 1.0, 1.0], inflate: 0.0, mirror: false }], children: &[] },
                                IafPartSpec { name: "SnakeFang1R1", pivot: [0.25, -0.09, -0.2], rot: [0.0, 0.0, 0.0], boxes: &[IafBox { u: 31.0, v: 37.0, pos: [-1.0, -0.3, -2.2], size: [0.0, 1.0, 1.0], inflate: 0.0, mirror: false }], children: &[] }
                            ] }
                        ] }
                    ] },
                    IafPartSpec { name: "SnakeBaseL6", pivot: [3.0, -6.5, 2.3], rot: [-1.7977, 0.0, 1.9897], boxes: &[IafBox { u: 25.0, v: 50.0, pos: [-0.5, -1.0, -5.8], size: [1.0, 1.0, 6.0], inflate: 0.0, mirror: false }], children: &[
                        IafPartSpec { name: "snakeBodyL6", pivot: [0.0, 0.4, -5.6], rot: [1.3786, 1.017, 0.6554], boxes: &[IafBox { u: 43.0, v: 52.0, pos: [-0.5, -1.0, -5.0], size: [1.0, 1.0, 6.0], inflate: 0.0, mirror: false }], children: &[
                            IafPartSpec { name: "SnakeHeadL6", pivot: [0.0, 0.1, -4.3], rot: [0.7679, 0.6109, -0.8727], boxes: &[IafBox { u: 6.0, v: 36.0, pos: [-1.0, -1.3, -2.5], size: [2.0, 1.0, 3.0], inflate: 0.0, mirror: false }], children: &[
                                IafPartSpec { name: "SnakeFang2L6", pivot: [1.75, -0.09, -0.2], rot: [0.0, 0.0, 0.0], boxes: &[IafBox { u: 31.0, v: 37.0, pos: [-1.0, -0.3, -2.2], size: [0.0, 1.0, 1.0], inflate: 0.0, mirror: false }], children: &[] },
                                IafPartSpec { name: "SnakeJawL6", pivot: [0.0, 0.31, -0.3], rot: [0.0, 0.0, 0.0], boxes: &[IafBox { u: 15.0, v: 37.0, pos: [-1.0, -0.3, -2.2], size: [2.0, 1.0, 3.0], inflate: 0.0, mirror: false }], children: &[] },
                                IafPartSpec { name: "SnakeFang1L6", pivot: [0.25, -0.09, -0.2], rot: [0.0, 0.0, 0.0], boxes: &[IafBox { u: 31.0, v: 37.0, pos: [-1.0, -0.3, -2.2], size: [0.0, 1.0, 1.0], inflate: 0.0, mirror: false }], children: &[] }
                            ] }
                        ] }
                    ] },
                    IafPartSpec { name: "SnakeBaseL1", pivot: [3.0, -5.5, -2.7], rot: [-1.6047, 0.0, 0.2269], boxes: &[IafBox { u: 25.0, v: 50.0, pos: [-0.5, -1.0, -5.8], size: [1.0, 1.0, 6.0], inflate: 0.0, mirror: false }], children: &[
                        IafPartSpec { name: "SnakeBodyL1", pivot: [0.0, 0.4, -5.6], rot: [1.6499, 0.0, 0.0], boxes: &[IafBox { u: 43.0, v: 52.0, pos: [-0.5, -1.0, -5.0], size: [1.0, 1.0, 6.0], inflate: 0.0, mirror: false }], children: &[
                            IafPartSpec { name: "SnakeHeadL1", pivot: [0.0, 0.1, -4.3], rot: [-0.1129, 0.0677, -0.2033], boxes: &[IafBox { u: 6.0, v: 36.0, pos: [-1.0, -1.3, -2.5], size: [2.0, 1.0, 3.0], inflate: 0.0, mirror: false }], children: &[
                                IafPartSpec { name: "SnakeJawL1", pivot: [0.0, 0.31, -0.3], rot: [0.0, 0.0, 0.0], boxes: &[IafBox { u: 15.0, v: 37.0, pos: [-1.0, -0.3, -2.2], size: [2.0, 1.0, 3.0], inflate: 0.0, mirror: false }], children: &[] },
                                IafPartSpec { name: "SnakeFang1L1", pivot: [0.25, -0.09, -0.2], rot: [0.0, 0.0, 0.0], boxes: &[IafBox { u: 31.0, v: 37.0, pos: [-1.0, -0.3, -2.2], size: [0.0, 1.0, 1.0], inflate: 0.0, mirror: false }], children: &[] },
                                IafPartSpec { name: "SnakeFang2L1", pivot: [1.75, -0.09, -0.2], rot: [0.0, 0.0, 0.0], boxes: &[IafBox { u: 31.0, v: 37.0, pos: [-1.0, -0.3, -2.2], size: [0.0, 1.0, 1.0], inflate: 0.0, mirror: false }], children: &[] }
                            ] }
                        ] }
                    ] },
                    IafPartSpec { name: "SnakeBaseR4", pivot: [-1.0, -6.5, 3.3], rot: [-2.1283, 0.0, -0.2618], boxes: &[IafBox { u: 25.0, v: 50.0, pos: [-0.5, -1.0, -5.8], size: [1.0, 1.0, 6.0], inflate: 0.0, mirror: false }], children: &[
                        IafPartSpec { name: "SnakeBodyR4", pivot: [0.0, 0.4, -5.6], rot: [1.516, 0.0, 0.0], boxes: &[IafBox { u: 43.0, v: 52.0, pos: [-0.5, -1.0, -5.0], size: [1.0, 1.0, 6.0], inflate: 0.0, mirror: false }], children: &[
                            IafPartSpec { name: "SnakeHeadR4", pivot: [0.0, 0.1, -4.3], rot: [0.5198, 0.0, 0.2793], boxes: &[IafBox { u: 6.0, v: 36.0, pos: [-1.0, -1.3, -2.5], size: [2.0, 1.0, 3.0], inflate: 0.0, mirror: false }], children: &[
                                IafPartSpec { name: "SnakeJawR4", pivot: [0.0, 0.11, -0.3], rot: [0.0, 0.0, 0.0], boxes: &[IafBox { u: 15.0, v: 37.0, pos: [-1.0, -0.3, -2.2], size: [2.0, 1.0, 3.0], inflate: 0.0, mirror: false }], children: &[] },
                                IafPartSpec { name: "SnakeFang2R4", pivot: [1.75, -0.09, -0.2], rot: [0.0, 0.0, 0.0], boxes: &[IafBox { u: 31.0, v: 37.0, pos: [-1.0, -0.3, -2.2], size: [0.0, 1.0, 1.0], inflate: 0.0, mirror: false }], children: &[] },
                                IafPartSpec { name: "SnakeFang1R4", pivot: [0.25, -0.09, -0.2], rot: [0.0, 0.0, 0.0], boxes: &[IafBox { u: 31.0, v: 37.0, pos: [-1.0, -0.3, -2.2], size: [0.0, 1.0, 1.0], inflate: 0.0, mirror: false }], children: &[] }
                            ] }
                        ] }
                    ] },
                    IafPartSpec { name: "SnakeBaseL2", pivot: [2.0, -7.5, -0.7], rot: [-1.5708, 0.0, 2.2689], boxes: &[IafBox { u: 25.0, v: 50.0, pos: [-0.5, -1.0, -5.8], size: [1.0, 1.0, 6.0], inflate: 0.0, mirror: false }], children: &[
                        IafPartSpec { name: "SnakeBodyL2", pivot: [0.0, 0.4, -5.6], rot: [0.8652, 2.4586, 0.0], boxes: &[IafBox { u: 43.0, v: 52.0, pos: [-0.5, -1.0, -5.0], size: [1.0, 1.0, 6.0], inflate: 0.0, mirror: false }], children: &[
                            IafPartSpec { name: "SnakeHeadL2", pivot: [0.0, 0.1, -4.3], rot: [0.7749, 0.0, 0.1745], boxes: &[IafBox { u: 6.0, v: 36.0, pos: [-1.0, -1.3, -2.5], size: [2.0, 1.0, 3.0], inflate: 0.0, mirror: false }], children: &[
                                IafPartSpec { name: "SnakeJawL2", pivot: [0.0, 0.31, -0.3], rot: [0.0, 0.0, 0.0], boxes: &[IafBox { u: 15.0, v: 37.0, pos: [-1.0, -0.3, -2.2], size: [2.0, 1.0, 3.0], inflate: 0.0, mirror: false }], children: &[] },
                                IafPartSpec { name: "SnakeFang2L2", pivot: [1.75, -0.09, -0.2], rot: [0.0, 0.0, 0.0], boxes: &[IafBox { u: 31.0, v: 37.0, pos: [-1.0, -0.3, -2.2], size: [0.0, 1.0, 1.0], inflate: 0.0, mirror: false }], children: &[] },
                                IafPartSpec { name: "SnakeFang1L2", pivot: [0.25, -0.09, -0.2], rot: [0.0, 0.0, 0.0], boxes: &[IafBox { u: 31.0, v: 37.0, pos: [-1.0, -0.3, -2.2], size: [0.0, 1.0, 1.0], inflate: 0.0, mirror: false }], children: &[] }
                            ] }
                        ] }
                    ] },
                    IafPartSpec { name: "SnakeBaseL5", pivot: [1.0, -4.5, 3.3], rot: [-2.1995, 0.1581, 2.2558], boxes: &[IafBox { u: 25.0, v: 50.0, pos: [-0.5, -1.0, -5.8], size: [1.0, 1.0, 6.0], inflate: 0.0, mirror: false }], children: &[
                        IafPartSpec { name: "SnakeBodyL5", pivot: [0.0, 0.4, -5.6], rot: [0.6981, 1.0472, 0.2793], boxes: &[IafBox { u: 43.0, v: 52.0, pos: [-0.5, -1.0, -5.0], size: [1.0, 1.0, 6.0], inflate: 0.0, mirror: false }], children: &[
                            IafPartSpec { name: "SnakeHeadL5", pivot: [0.0, 0.1, -4.3], rot: [0.7679, 1.017, -0.8727], boxes: &[IafBox { u: 6.0, v: 36.0, pos: [-1.0, -1.3, -2.5], size: [2.0, 1.0, 3.0], inflate: 0.0, mirror: false }], children: &[
                                IafPartSpec { name: "SnakeJawL5", pivot: [0.0, 0.31, -0.3], rot: [0.0, 0.0, 0.0], boxes: &[IafBox { u: 15.0, v: 37.0, pos: [-1.0, -0.3, -2.2], size: [2.0, 1.0, 3.0], inflate: 0.0, mirror: false }], children: &[] },
                                IafPartSpec { name: "SnakeFang2L5", pivot: [1.75, -0.09, -0.2], rot: [0.0, 0.0, 0.0], boxes: &[IafBox { u: 31.0, v: 37.0, pos: [-1.0, -0.3, -2.2], size: [0.0, 1.0, 1.0], inflate: 0.0, mirror: false }], children: &[] },
                                IafPartSpec { name: "SnakeFang1L5", pivot: [0.25, -0.09, -0.2], rot: [0.0, 0.0, 0.0], boxes: &[IafBox { u: 31.0, v: 37.0, pos: [-1.0, -0.3, -2.2], size: [0.0, 1.0, 1.0], inflate: 0.0, mirror: false }], children: &[] }
                            ] }
                        ] }
                    ] },
                    IafPartSpec { name: "SnakeBaseR7", pivot: [-4.0, -3.5, 1.3], rot: [-1.5708, 0.0, -2.2735], boxes: &[IafBox { u: 25.0, v: 50.0, pos: [-0.5, -1.0, -5.8], size: [1.0, 1.0, 6.0], inflate: 0.0, mirror: false }], children: &[
                        IafPartSpec { name: "SnakeBodyR7", pivot: [0.0, 0.4, -5.6], rot: [0.8727, -1.469, 0.0], boxes: &[IafBox { u: 43.0, v: 52.0, pos: [-0.5, -1.0, -5.0], size: [1.0, 1.0, 6.0], inflate: 0.0, mirror: false }], children: &[
                            IafPartSpec { name: "SnakeHeadR7", pivot: [0.0, 0.1, -4.3], rot: [0.8814, -0.4294, 0.8362], boxes: &[IafBox { u: 6.0, v: 36.0, pos: [-1.0, -1.3, -2.5], size: [2.0, 1.0, 3.0], inflate: 0.0, mirror: false }], children: &[
                                IafPartSpec { name: "SnakeFang2R7", pivot: [1.75, -0.09, -0.2], rot: [0.0, 0.0, 0.0], boxes: &[IafBox { u: 31.0, v: 37.0, pos: [-1.0, -0.3, -2.2], size: [0.0, 1.0, 1.0], inflate: 0.0, mirror: false }], children: &[] },
                                IafPartSpec { name: "SnakeJawR7", pivot: [0.0, 0.11, -0.3], rot: [0.0, 0.0, 0.0], boxes: &[IafBox { u: 15.0, v: 37.0, pos: [-1.0, -0.3, -2.2], size: [2.0, 1.0, 3.0], inflate: 0.0, mirror: false }], children: &[] },
                                IafPartSpec { name: "SnakeFang1R7", pivot: [0.25, -0.09, -0.2], rot: [0.0, 0.0, 0.0], boxes: &[IafBox { u: 31.0, v: 37.0, pos: [-1.0, -0.3, -2.2], size: [0.0, 1.0, 1.0], inflate: 0.0, mirror: false }], children: &[] }
                            ] }
                        ] }
                    ] },
                    IafPartSpec { name: "SnakeBaseL7", pivot: [4.0, -3.5, 1.3], rot: [-1.5708, 0.0, 2.2735], boxes: &[IafBox { u: 25.0, v: 50.0, pos: [-0.5, -1.0, -5.8], size: [1.0, 1.0, 6.0], inflate: 0.0, mirror: false }], children: &[
                        IafPartSpec { name: "SnakeBodyL7", pivot: [0.0, 0.4, -5.6], rot: [0.8727, 1.469, 0.0], boxes: &[IafBox { u: 43.0, v: 52.0, pos: [-0.5, -1.0, -5.0], size: [1.0, 1.0, 6.0], inflate: 0.0, mirror: false }], children: &[
                            IafPartSpec { name: "SnakeHeadL7", pivot: [0.0, 0.1, -4.3], rot: [0.8814, 0.4294, -0.8362], boxes: &[IafBox { u: 6.0, v: 36.0, pos: [-1.0, -1.3, -2.5], size: [2.0, 1.0, 3.0], inflate: 0.0, mirror: false }], children: &[
                                IafPartSpec { name: "SnakeFang2L7", pivot: [1.75, -0.09, -0.2], rot: [0.0, 0.0, 0.0], boxes: &[IafBox { u: 31.0, v: 37.0, pos: [-1.0, -0.3, -2.2], size: [0.0, 1.0, 1.0], inflate: 0.0, mirror: false }], children: &[] },
                                IafPartSpec { name: "SnakeFang1L7", pivot: [0.25, -0.09, -0.2], rot: [0.0, 0.0, 0.0], boxes: &[IafBox { u: 31.0, v: 37.0, pos: [-1.0, -0.3, -2.2], size: [0.0, 1.0, 1.0], inflate: 0.0, mirror: false }], children: &[] },
                                IafPartSpec { name: "SnakeJawL7", pivot: [0.0, 0.31, -0.3], rot: [0.0, 0.0, 0.0], boxes: &[IafBox { u: 15.0, v: 37.0, pos: [-1.0, -0.3, -2.2], size: [2.0, 1.0, 3.0], inflate: 0.0, mirror: false }], children: &[] }
                            ] }
                        ] }
                    ] },
                    IafPartSpec { name: "SnakeBaseR5", pivot: [-1.0, -4.5, 3.3], rot: [-2.1995, -0.1581, -2.2558], boxes: &[IafBox { u: 25.0, v: 50.0, pos: [-0.5, -1.0, -5.8], size: [1.0, 1.0, 6.0], inflate: 0.0, mirror: false }], children: &[
                        IafPartSpec { name: "SnakeBodyR5", pivot: [0.0, 0.4, -5.6], rot: [0.6981, -1.0472, -0.2793], boxes: &[IafBox { u: 43.0, v: 52.0, pos: [-0.5, -1.0, -5.0], size: [1.0, 1.0, 6.0], inflate: 0.0, mirror: false }], children: &[
                            IafPartSpec { name: "SnakeHeadR5", pivot: [0.0, 0.1, -4.3], rot: [0.7679, -1.017, 0.8727], boxes: &[IafBox { u: 6.0, v: 36.0, pos: [-1.0, -1.3, -2.5], size: [2.0, 1.0, 3.0], inflate: 0.0, mirror: false }], children: &[
                                IafPartSpec { name: "SnakeFang2R5", pivot: [1.75, -0.09, -0.2], rot: [0.0, 0.0, 0.0], boxes: &[IafBox { u: 31.0, v: 37.0, pos: [-1.0, -0.3, -2.2], size: [0.0, 1.0, 1.0], inflate: 0.0, mirror: false }], children: &[] },
                                IafPartSpec { name: "SnakeFang1R5", pivot: [0.25, -0.09, -0.2], rot: [0.0, 0.0, 0.0], boxes: &[IafBox { u: 31.0, v: 37.0, pos: [-1.0, -0.3, -2.2], size: [0.0, 1.0, 1.0], inflate: 0.0, mirror: false }], children: &[] },
                                IafPartSpec { name: "SnakeJawR5", pivot: [0.0, 0.11, -0.3], rot: [0.0, 0.0, 0.0], boxes: &[IafBox { u: 15.0, v: 37.0, pos: [-1.0, -0.3, -2.2], size: [2.0, 1.0, 3.0], inflate: 0.0, mirror: false }], children: &[] }
                            ] }
                        ] }
                    ] },
                    IafPartSpec { name: "SnakeBaseL4", pivot: [1.0, -6.5, 3.3], rot: [-2.1283, 0.0, 0.2618], boxes: &[IafBox { u: 25.0, v: 50.0, pos: [-0.5, -1.0, -5.8], size: [1.0, 1.0, 6.0], inflate: 0.0, mirror: false }], children: &[
                        IafPartSpec { name: "SnakeBodyL4", pivot: [0.0, 0.4, -5.6], rot: [1.516, 0.0, 0.0], boxes: &[IafBox { u: 43.0, v: 52.0, pos: [-0.5, -1.0, -5.0], size: [1.0, 1.0, 6.0], inflate: 0.0, mirror: false }], children: &[
                            IafPartSpec { name: "SnakeHeadR4_1", pivot: [0.0, 0.1, -4.3], rot: [0.5198, 0.0, -0.2793], boxes: &[IafBox { u: 6.0, v: 36.0, pos: [-1.0, -1.3, -2.5], size: [2.0, 1.0, 3.0], inflate: 0.0, mirror: false }], children: &[
                                IafPartSpec { name: "SnakeFang2R4_1", pivot: [1.75, -0.09, -0.2], rot: [0.0, 0.0, 0.0], boxes: &[IafBox { u: 31.0, v: 37.0, pos: [-1.0, -0.3, -2.2], size: [0.0, 1.0, 1.0], inflate: 0.0, mirror: false }], children: &[] },
                                IafPartSpec { name: "SnakeFang1R4_1", pivot: [0.25, -0.09, -0.2], rot: [0.0, 0.0, 0.0], boxes: &[IafBox { u: 31.0, v: 37.0, pos: [-1.0, -0.3, -2.2], size: [0.0, 1.0, 1.0], inflate: 0.0, mirror: false }], children: &[] },
                                IafPartSpec { name: "SnakeJawR4_1", pivot: [0.0, 0.31, -0.3], rot: [0.0, 0.0, 0.0], boxes: &[IafBox { u: 15.0, v: 37.0, pos: [-1.0, -0.3, -2.2], size: [2.0, 1.0, 3.0], inflate: 0.0, mirror: false }], children: &[] }
                            ] }
                        ] }
                    ] },
                    IafPartSpec { name: "SnakeBaseR2", pivot: [-2.0, -7.5, -0.7], rot: [-1.5708, 0.0, -2.2689], boxes: &[IafBox { u: 25.0, v: 50.0, pos: [-0.5, -1.0, -5.8], size: [1.0, 1.0, 6.0], inflate: 0.0, mirror: false }], children: &[
                        IafPartSpec { name: "SnakeBodyR2", pivot: [0.0, 0.4, -5.6], rot: [0.8652, -2.4586, 0.0], boxes: &[IafBox { u: 43.0, v: 52.0, pos: [-0.5, -1.0, -5.0], size: [1.0, 1.0, 6.0], inflate: 0.0, mirror: false }], children: &[
                            IafPartSpec { name: "SnakeHeadR2", pivot: [0.0, 0.1, -4.3], rot: [0.7749, 0.0, -0.1745], boxes: &[IafBox { u: 6.0, v: 36.0, pos: [-1.0, -1.3, -2.5], size: [2.0, 1.0, 3.0], inflate: 0.0, mirror: false }], children: &[
                                IafPartSpec { name: "SnakeFang1R2", pivot: [0.25, -0.09, -0.2], rot: [0.0, 0.0, 0.0], boxes: &[IafBox { u: 31.0, v: 37.0, pos: [-1.0, -0.3, -2.2], size: [0.0, 1.0, 1.0], inflate: 0.0, mirror: false }], children: &[] },
                                IafPartSpec { name: "SnakeFang2R2", pivot: [1.75, -0.09, -0.2], rot: [0.0, 0.0, 0.0], boxes: &[IafBox { u: 31.0, v: 37.0, pos: [-1.0, -0.3, -2.2], size: [0.0, 1.0, 1.0], inflate: 0.0, mirror: false }], children: &[] },
                                IafPartSpec { name: "SnakeJawR2", pivot: [0.0, 0.11, -0.3], rot: [0.0, 0.0, 0.0], boxes: &[IafBox { u: 15.0, v: 37.0, pos: [-1.0, -0.3, -2.2], size: [2.0, 1.0, 3.0], inflate: 0.0, mirror: false }], children: &[] }
                            ] }
                        ] }
                    ] },
                    IafPartSpec { name: "SnakeBaseR3", pivot: [-3.0, -6.5, 1.3], rot: [-1.7966, -0.0225, -0.9203], boxes: &[IafBox { u: 25.0, v: 50.0, pos: [-0.5, -1.0, -5.8], size: [1.0, 1.0, 6.0], inflate: 0.0, mirror: false }], children: &[
                        IafPartSpec { name: "SnakeBodyR3", pivot: [0.0, 0.4, -5.6], rot: [1.0622, -0.7458, 0.0], boxes: &[IafBox { u: 43.0, v: 52.0, pos: [-0.5, -1.0, -5.0], size: [1.0, 1.0, 6.0], inflate: 0.0, mirror: false }], children: &[
                            IafPartSpec { name: "SnakeHeadR3", pivot: [0.0, 0.1, -4.3], rot: [0.6943, -0.0698, 0.1571], boxes: &[IafBox { u: 6.0, v: 36.0, pos: [-1.0, -1.3, -2.5], size: [2.0, 1.0, 3.0], inflate: 0.0, mirror: false }], children: &[
                                IafPartSpec { name: "SnakeJawR3", pivot: [0.0, 0.11, -0.3], rot: [0.0, 0.0, 0.0], boxes: &[IafBox { u: 15.0, v: 37.0, pos: [-1.0, -0.3, -2.2], size: [2.0, 1.0, 3.0], inflate: 0.0, mirror: false }], children: &[] },
                                IafPartSpec { name: "SnakeFang2R3", pivot: [1.75, -0.09, -0.2], rot: [0.0, 0.0, 0.0], boxes: &[IafBox { u: 31.0, v: 37.0, pos: [-1.0, -0.3, -2.2], size: [0.0, 1.0, 1.0], inflate: 0.0, mirror: false }], children: &[] },
                                IafPartSpec { name: "SnakeFang1R3", pivot: [0.25, -0.09, -0.2], rot: [0.0, 0.0, 0.0], boxes: &[IafBox { u: 31.0, v: 37.0, pos: [-1.0, -0.3, -2.2], size: [0.0, 1.0, 1.0], inflate: 0.0, mirror: false }], children: &[] }
                            ] }
                        ] }
                    ] },
                    IafPartSpec { name: "SnakeBaseL3", pivot: [3.0, -6.5, 1.3], rot: [-1.7966, 0.0225, 0.9203], boxes: &[IafBox { u: 25.0, v: 50.0, pos: [-0.5, -1.0, -5.8], size: [1.0, 1.0, 6.0], inflate: 0.0, mirror: false }], children: &[
                        IafPartSpec { name: "SnakeBodyL3", pivot: [0.0, 0.4, -5.6], rot: [1.0622, 0.7458, 0.0], boxes: &[IafBox { u: 43.0, v: 52.0, pos: [-0.5, -1.0, -5.0], size: [1.0, 1.0, 6.0], inflate: 0.0, mirror: false }], children: &[
                            IafPartSpec { name: "SnakeHeadL3", pivot: [0.0, 0.1, -4.3], rot: [0.6943, 0.0698, 0.1571], boxes: &[IafBox { u: 6.0, v: 36.0, pos: [-1.0, -1.3, -2.5], size: [2.0, 1.0, 3.0], inflate: 0.0, mirror: false }], children: &[
                                IafPartSpec { name: "SnakeFang1L3", pivot: [0.25, -0.09, -0.2], rot: [0.0, 0.0, 0.0], boxes: &[IafBox { u: 31.0, v: 37.0, pos: [-1.0, -0.3, -2.2], size: [0.0, 1.0, 1.0], inflate: 0.0, mirror: false }], children: &[] },
                                IafPartSpec { name: "SnakeFang2L3", pivot: [1.75, -0.09, -0.2], rot: [0.0, 0.0, 0.0], boxes: &[IafBox { u: 31.0, v: 37.0, pos: [-1.0, -0.3, -2.2], size: [0.0, 1.0, 1.0], inflate: 0.0, mirror: false }], children: &[] },
                                IafPartSpec { name: "SnakeJawL3", pivot: [0.0, 0.31, -0.3], rot: [0.0, 0.0, 0.0], boxes: &[IafBox { u: 15.0, v: 37.0, pos: [-1.0, -0.3, -2.2], size: [2.0, 1.0, 3.0], inflate: 0.0, mirror: false }], children: &[] }
                            ] }
                        ] }
                    ] }
                ] }
            ] },
            IafPartSpec { name: "Right_Arm", pivot: [-5.0, -10.0, 0.0], rot: [0.0, 0.0, 0.0], boxes: &[IafBox { u: 40.0, v: 16.0, pos: [-2.0, -2.0, -2.0], size: [3.0, 12.0, 4.0], inflate: 0.0, mirror: false }], children: &[] },
            IafPartSpec { name: "Left_Arm", pivot: [5.0, -10.0, 0.0], rot: [0.0, 0.0, 0.0], boxes: &[IafBox { u: 40.0, v: 16.0, pos: [-1.0, -2.0, -2.0], size: [3.0, 12.0, 4.0], inflate: 0.0, mirror: true }], children: &[] },
            IafPartSpec { name: "Neck", pivot: [0.0, -12.0, 0.0], rot: [0.0, 0.0, 0.0], boxes: &[IafBox { u: 40.0, v: 25.0, pos: [-3.0, -3.7, -1.0], size: [6.0, 4.0, 1.0], inflate: 0.0, mirror: false }], children: &[] }
        ] }
    ] },
];
const GORGON_TEX: [f32; 2] = [128.0, 128.0];

static HIPPOCAMPUS_SPEC: &[IafPartSpec] = &[
    IafPartSpec { name: "Body", pivot: [0.0, 11.0, 9.0], rot: [0.0, 0.0, 0.0], boxes: &[IafBox { u: 0.0, v: 34.0, pos: [-5.0, -8.0, -19.0], size: [10.0, 10.0, 24.0], inflate: 0.0, mirror: false }], children: &[
        IafPartSpec { name: "Saddle", pivot: [0.0, -8.9, -7.0], rot: [0.0, 0.0, 0.0], boxes: &[IafBox { u: 80.0, v: 0.0, pos: [-5.0, 0.0, -3.0], size: [10.0, 1.0, 8.0], inflate: 0.0, mirror: false }], children: &[
            IafPartSpec { name: "Saddleback", pivot: [0.0, 0.0, 0.0], rot: [0.0, 0.0, 0.0], boxes: &[IafBox { u: 80.0, v: 9.0, pos: [-4.0, -1.0, 3.0], size: [8.0, 1.0, 2.0], inflate: 0.0, mirror: false }], children: &[] },
            IafPartSpec { name: "StirrupR", pivot: [-5.0, 1.0, 0.0], rot: [0.0, 0.0, 0.0], boxes: &[IafBox { u: 80.0, v: 0.0, pos: [-0.5, 0.0, -0.5], size: [1.0, 6.0, 1.0], inflate: 0.0, mirror: false }], children: &[
                IafPartSpec { name: "StirrupIronR", pivot: [0.0, 0.0, 0.0], rot: [0.0, 0.0, 0.0], boxes: &[IafBox { u: 74.0, v: 4.0, pos: [-0.5, 6.0, -1.0], size: [1.0, 2.0, 2.0], inflate: 0.0, mirror: false }], children: &[] }
            ] },
            IafPartSpec { name: "ChestL", pivot: [4.5, 1.0, 8.0], rot: [0.0, 1.5708, 0.0], boxes: &[IafBox { u: 0.0, v: 47.0, pos: [-3.0, 0.0, 0.0], size: [8.0, 8.0, 3.0], inflate: 0.0, mirror: false }], children: &[] },
            IafPartSpec { name: "StirrupL", pivot: [5.0, 1.0, 0.0], rot: [0.0, 0.0, 0.0], boxes: &[IafBox { u: 70.0, v: 0.0, pos: [-0.5, 0.0, -0.5], size: [1.0, 6.0, 1.0], inflate: 0.0, mirror: false }], children: &[
                IafPartSpec { name: "StirrupIronL", pivot: [0.0, 0.0, 0.0], rot: [0.0, 0.0, 0.0], boxes: &[IafBox { u: 74.0, v: 0.0, pos: [-0.5, 6.0, -1.0], size: [1.0, 2.0, 2.0], inflate: 0.0, mirror: false }], children: &[] }
            ] },
            IafPartSpec { name: "SaddleFront", pivot: [0.0, 0.0, 0.0], rot: [0.0, 0.0, 0.0], boxes: &[IafBox { u: 106.0, v: 9.0, pos: [-1.5, -1.0, -3.0], size: [3.0, 1.0, 2.0], inflate: 0.0, mirror: false }], children: &[] },
            IafPartSpec { name: "ChestR", pivot: [-4.5, 1.0, 8.0], rot: [0.0, 1.5708, 0.0], boxes: &[IafBox { u: 0.0, v: 34.0, pos: [-3.0, 0.0, -3.0], size: [8.0, 8.0, 3.0], inflate: 0.0, mirror: false }], children: &[] }
        ] },
        IafPartSpec { name: "FrontThighL", pivot: [4.0, -2.0, -16.7], rot: [0.0, 0.0, -0.2269], boxes: &[IafBox { u: 96.0, v: 29.0, pos: [-2.5, -2.0, -2.5], size: [4.0, 9.0, 5.0], inflate: 0.0, mirror: true }], children: &[
            IafPartSpec { name: "FrontLegL", pivot: [0.0, 7.0, 0.0], rot: [0.6283, 0.0, 0.0], boxes: &[IafBox { u: 96.0, v: 43.0, pos: [-2.0, 0.0, -1.5], size: [3.0, 5.0, 3.0], inflate: 0.0, mirror: true }], children: &[
                IafPartSpec { name: "FrontFootL", pivot: [0.0, 5.0, 0.0], rot: [0.0, 0.0, 0.0], boxes: &[IafBox { u: 96.0, v: 51.0, pos: [-2.5, 0.0, -2.0], size: [4.0, 3.0, 4.0], inflate: 0.0, mirror: true }], children: &[
                    IafPartSpec { name: "FinL", pivot: [-0.5, 1.0, -0.7], rot: [0.0, 0.0, 0.0], boxes: &[IafBox { u: 80.0, v: 43.0, pos: [-0.5, -7.6, 2.2], size: [1.0, 9.0, 5.0], inflate: 0.0, mirror: true }], children: &[] }
                ] }
            ] }
        ] },
        IafPartSpec { name: "FinRBack", pivot: [-3.1, 0.0, -0.7], rot: [-0.5236, -0.1745, 0.1745], boxes: &[IafBox { u: 80.0, v: 43.0, pos: [-2.0, -4.5, 0.4], size: [1.0, 6.0, 7.0], inflate: 0.0, mirror: false }], children: &[] },
        IafPartSpec { name: "Neck", pivot: [0.0, -4.4, -16.3], rot: [0.6829, 0.0, 0.0], boxes: &[IafBox { u: 0.0, v: 12.0, pos: [-2.05, -13.1, -4.0], size: [4.0, 14.0, 8.0], inflate: 0.0, mirror: false }], children: &[
            IafPartSpec { name: "Mane", pivot: [0.0, -5.6, -0.3], rot: [0.0, 0.0, 0.0], boxes: &[IafBox { u: 57.0, v: 33.0, pos: [0.0, -8.6, 3.5], size: [1.0, 18.0, 6.0], inflate: 0.0, mirror: false }], children: &[] },
            IafPartSpec { name: "Head", pivot: [0.0, -10.6, 2.7], rot: [-0.0911, 0.0, 0.0], boxes: &[IafBox { u: 0.0, v: 0.0, pos: [-2.5, -2.9, -7.0], size: [5.0, 5.0, 7.0], inflate: 0.0, mirror: false }], children: &[
                IafPartSpec { name: "BottomJaw", pivot: [0.0, 0.3, -5.5], rot: [0.0, 0.0, 0.0], boxes: &[IafBox { u: 24.0, v: 27.0, pos: [-2.0, 0.0, -6.5], size: [4.0, 2.0, 5.0], inflate: 0.0, mirror: false }], children: &[] },
                IafPartSpec { name: "NoseBand", pivot: [0.0, 7.9, -4.5], rot: [0.0, 0.0, 0.0], boxes: &[IafBox { u: 85.0, v: 60.0, pos: [-3.0, -11.1, -7.0], size: [6.0, 6.0, 12.0], inflate: 0.0, mirror: false }], children: &[
                    IafPartSpec { name: "ReinL", pivot: [0.0, 0.0, 0.0], rot: [-0.0436, 0.0, 0.0], boxes: &[IafBox { u: 46.0, v: 55.0, pos: [3.1, -6.3, -3.4], size: [0.0, 3.0, 19.0], inflate: 0.0, mirror: false }], children: &[] },
                    IafPartSpec { name: "ReinR", pivot: [0.0, 0.0, 0.0], rot: [-0.0436, 0.0, 0.0], boxes: &[IafBox { u: 46.0, v: 55.0, pos: [-3.1, -6.0, -3.4], size: [0.0, 3.0, 19.0], inflate: 0.0, mirror: true }], children: &[] }
                ] },
                IafPartSpec { name: "TopJaw", pivot: [0.0, -0.1, -5.6], rot: [0.0, 0.0, 0.0], boxes: &[IafBox { u: 24.0, v: 18.0, pos: [-2.0, -2.6, -7.0], size: [4.0, 3.0, 6.0], inflate: 0.0, mirror: false }], children: &[] }
            ] }
        ] },
        IafPartSpec { name: "FrontThighR", pivot: [-4.0, -2.0, -16.7], rot: [0.0, 0.0, 0.2269], boxes: &[IafBox { u: 96.0, v: 29.0, pos: [-1.5, -2.0, -2.5], size: [4.0, 9.0, 5.0], inflate: 0.0, mirror: false }], children: &[
            IafPartSpec { name: "FrontLegR", pivot: [0.0, 7.0, 0.0], rot: [0.6283, 0.0, 0.0], boxes: &[IafBox { u: 96.0, v: 43.0, pos: [-1.0, 0.0, -1.5], size: [3.0, 5.0, 3.0], inflate: 0.0, mirror: false }], children: &[
                IafPartSpec { name: "FrontFootR", pivot: [0.0, 5.0, 0.0], rot: [0.0, 0.0, 0.0], boxes: &[IafBox { u: 96.0, v: 51.0, pos: [-1.5, 0.0, -2.0], size: [4.0, 3.0, 4.0], inflate: 0.0, mirror: false }], children: &[
                    IafPartSpec { name: "FinR", pivot: [0.5, 1.0, -0.7], rot: [0.0, 0.0, 0.0], boxes: &[IafBox { u: 80.0, v: 43.0, pos: [-0.5, -7.6, 2.2], size: [1.0, 9.0, 5.0], inflate: 0.0, mirror: false }], children: &[] }
                ] }
            ] }
        ] },
        IafPartSpec { name: "FinLBack", pivot: [3.1, 0.0, -0.7], rot: [-0.5236, 0.1745, -0.1745], boxes: &[IafBox { u: 80.0, v: 43.0, pos: [1.0, -4.5, 0.4], size: [1.0, 6.0, 7.0], inflate: 0.0, mirror: true }], children: &[] },
        IafPartSpec { name: "Tail_1", pivot: [0.0, -3.3, 2.5], rot: [1.5026, 0.0, 0.0], boxes: &[IafBox { u: 0.0, v: 80.0, pos: [-4.0, 0.0, -4.0], size: [8.0, 13.0, 8.0], inflate: 0.0, mirror: false }], children: &[
            IafPartSpec { name: "Fin", pivot: [0.0, 8.2, -0.7], rot: [-0.0911, 0.0, 0.0], boxes: &[IafBox { u: 57.0, v: 33.0, pos: [0.0, -10.1, 3.7], size: [1.0, 18.0, 5.0], inflate: 0.0, mirror: false }], children: &[] },
            IafPartSpec { name: "Tail_2", pivot: [0.0, 11.8, 0.1], rot: [-0.0911, 0.0, 0.0], boxes: &[IafBox { u: 37.0, v: 80.0, pos: [-3.5, 0.0, -3.0], size: [7.0, 11.0, 6.0], inflate: 0.0, mirror: false }], children: &[
                IafPartSpec { name: "Tail_3", pivot: [0.0, 10.4, 0.1], rot: [0.2276, 0.0, 0.0], boxes: &[IafBox { u: 44.0, v: 102.0, pos: [-3.0, 0.0, -1.9], size: [6.0, 16.0, 4.0], inflate: 0.0, mirror: false }], children: &[
                    IafPartSpec { name: "FlukeL", pivot: [0.0, 16.2, 0.1], rot: [-0.0349, -0.0873, -0.5236], boxes: &[IafBox { u: 106.0, v: 90.0, pos: [-3.5, -0.1, -0.5], size: [7.0, 18.0, 1.0], inflate: 0.0, mirror: false }], children: &[] },
                    IafPartSpec { name: "FlukeR", pivot: [0.0, 16.2, 0.1], rot: [-0.0349, 0.0873, 0.5236], boxes: &[IafBox { u: 106.0, v: 90.0, pos: [-3.5, -0.1, -0.5], size: [7.0, 18.0, 1.0], inflate: 0.0, mirror: true }], children: &[] }
                ] }
            ] }
        ] }
    ] },
];
const HIPPOCAMPUS_TEX: [f32; 2] = [128.0, 128.0];

static HIPPOGRYPH_SPEC: &[IafPartSpec] = &[
    IafPartSpec { name: "Body", pivot: [0.0, 11.0, 9.0], rot: [0.0, 0.0, 0.0], boxes: &[IafBox { u: 0.0, v: 34.0, pos: [-5.0, -8.0, -19.0], size: [10.0, 10.0, 24.0], inflate: 0.0, mirror: false }], children: &[
        IafPartSpec { name: "HindThighL", pivot: [4.0, -1.0, 2.0], rot: [0.0, 0.0, 0.0], boxes: &[IafBox { u: 96.0, v: 29.0, pos: [-2.5, -2.0, -2.5], size: [4.0, 9.0, 5.0], inflate: 0.0, mirror: true }], children: &[
            IafPartSpec { name: "HindLegL", pivot: [0.0, 7.0, 0.0], rot: [0.0, 0.0, 0.0], boxes: &[IafBox { u: 96.0, v: 43.0, pos: [-2.0, 0.0, -1.5], size: [3.0, 5.0, 3.0], inflate: 0.0, mirror: true }], children: &[
                IafPartSpec { name: "HindFootL", pivot: [0.0, 5.0, 0.0], rot: [0.0, 0.0, 0.0], boxes: &[IafBox { u: 96.0, v: 51.0, pos: [-2.5, 0.0, -2.0], size: [4.0, 3.0, 4.0], inflate: 0.0, mirror: true }], children: &[] }
            ] }
        ] },
        IafPartSpec { name: "BackLegR1_1", pivot: [4.2, -3.9, -17.0], rot: [0.0, 0.0, 0.0], boxes: &[IafBox { u: 66.0, v: 40.0, pos: [-1.5, 0.0, -1.5], size: [3.0, 8.0, 4.0], inflate: 0.0, mirror: true }], children: &[
            IafPartSpec { name: "BackLegR2_1", pivot: [0.0, 6.9, 0.8], rot: [-0.3187, 0.0, 0.0], boxes: &[IafBox { u: 81.0, v: 42.0, pos: [-1.0, 0.0, -0.7], size: [2.0, 10.0, 3.0], inflate: 0.0, mirror: true }], children: &[
                IafPartSpec { name: "ToeL4_1", pivot: [-0.6, 9.8, 0.2], rot: [-1.2292, 0.6109, 0.0], boxes: &[IafBox { u: 51.0, v: 43.0, pos: [-0.5, -0.5, -0.7], size: [1.0, 5.0, 2.0], inflate: 0.0, mirror: true }], children: &[] },
                IafPartSpec { name: "ToeR3_1", pivot: [0.0, 9.8, -0.7], rot: [-1.0928, 0.0, 0.0], boxes: &[IafBox { u: 51.0, v: 43.0, pos: [-0.5, -0.5, -0.7], size: [1.0, 5.0, 2.0], inflate: 0.0, mirror: true }], children: &[] },
                IafPartSpec { name: "ToeR1_1", pivot: [0.0, 9.8, 0.9], rot: [-1.8213, 3.1416, 0.0], boxes: &[IafBox { u: 51.0, v: 43.0, pos: [-0.5, -0.5, -0.7], size: [1.0, 5.0, 2.0], inflate: 0.0, mirror: true }], children: &[] },
                IafPartSpec { name: "ToeR2_1", pivot: [0.6, 9.8, 0.2], rot: [-1.1839, -0.9561, 0.0], boxes: &[IafBox { u: 51.0, v: 43.0, pos: [-0.5, -0.5, -0.7], size: [1.0, 5.0, 2.0], inflate: 0.0, mirror: true }], children: &[] }
            ] }
        ] },
        IafPartSpec { name: "WingL", pivot: [4.2, -6.6, -13.2], rot: [0.1222, 0.384, -0.6981], boxes: &[IafBox { u: 100.0, v: 107.0, pos: [-0.1, 0.0, -5.0], size: [1.0, 8.0, 12.0], inflate: 0.0, mirror: true }], children: &[
            IafPartSpec { name: "WingL2", pivot: [0.4, 7.6, -2.8], rot: [1.5481, 0.0, -0.1745], boxes: &[IafBox { u: 80.0, v: 90.0, pos: [-0.6, -2.5, -2.1], size: [1.0, 11.0, 11.0], inflate: 0.0, mirror: true }], children: &[
                IafPartSpec { name: "WingL21", pivot: [-0.5, 0.0, 0.0], rot: [0.0, 0.0, 0.0], boxes: &[IafBox { u: 80.0, v: 90.0, pos: [-0.4, -2.5, -2.1], size: [1.0, 11.0, 11.0], inflate: 0.0, mirror: true }], children: &[] },
                IafPartSpec { name: "WingL3", pivot: [0.0, 7.6, 0.0], rot: [0.0, 0.0, 0.0], boxes: &[IafBox { u: 124.0, v: 86.0, pos: [-0.7, -0.1, -2.0], size: [1.0, 18.0, 10.0], inflate: 0.0, mirror: true }], children: &[
                    IafPartSpec { name: "FingerL2", pivot: [-0.1, 15.0, 2.0], rot: [0.1047, 0.0, 0.0], boxes: &[IafBox { u: 50.0, v: 80.0, pos: [-0.8, -0.1, -2.0], size: [1.0, 14.0, 3.0], inflate: 0.0, mirror: false }], children: &[] },
                    IafPartSpec { name: "FingerL3", pivot: [0.0, 15.0, 4.4], rot: [0.0873, 0.0, 0.0], boxes: &[IafBox { u: 40.0, v: 80.0, pos: [-0.8, -0.1, -2.0], size: [1.0, 16.0, 3.0], inflate: 0.0, mirror: false }], children: &[] },
                    IafPartSpec { name: "FingerL1", pivot: [0.0, 15.0, 0.1], rot: [0.1222, 0.0, 0.0], boxes: &[IafBox { u: 60.0, v: 80.0, pos: [-0.8, -0.1, -2.0], size: [1.0, 11.0, 3.0], inflate: 0.0, mirror: false }], children: &[] },
                    IafPartSpec { name: "FingerL4", pivot: [0.0, 15.0, 6.6], rot: [0.0, 0.0, 0.0], boxes: &[IafBox { u: 30.0, v: 80.0, pos: [-0.9, -0.1, -2.0], size: [1.0, 11.0, 3.0], inflate: 0.0, mirror: false }], children: &[] }
                ] }
            ] }
        ] },
        IafPartSpec { name: "Saddle", pivot: [0.0, -8.9, -7.0], rot: [0.0, 0.0, 0.0], boxes: &[IafBox { u: 80.0, v: 0.0, pos: [-5.0, 0.0, -3.0], size: [10.0, 1.0, 8.0], inflate: 0.0, mirror: false }], children: &[
            IafPartSpec { name: "StirrupL", pivot: [5.0, 1.0, 0.0], rot: [0.0, 0.0, 0.0], boxes: &[IafBox { u: 70.0, v: 0.0, pos: [-0.5, 0.0, -0.5], size: [1.0, 6.0, 1.0], inflate: 0.0, mirror: false }], children: &[
                IafPartSpec { name: "StirrupIronL", pivot: [0.0, 0.0, 0.0], rot: [0.0, 0.0, 0.0], boxes: &[IafBox { u: 74.0, v: 0.0, pos: [-0.5, 6.0, -1.0], size: [1.0, 2.0, 2.0], inflate: 0.0, mirror: false }], children: &[] }
            ] },
            IafPartSpec { name: "Saddleback", pivot: [0.0, 0.0, 0.0], rot: [0.0, 0.0, 0.0], boxes: &[IafBox { u: 80.0, v: 9.0, pos: [-4.0, -1.0, 3.0], size: [8.0, 1.0, 2.0], inflate: 0.0, mirror: false }], children: &[] },
            IafPartSpec { name: "SaddleFront", pivot: [0.0, 0.0, 0.0], rot: [0.0, 0.0, 0.0], boxes: &[IafBox { u: 106.0, v: 9.0, pos: [-1.5, -1.0, -3.0], size: [3.0, 1.0, 2.0], inflate: 0.0, mirror: false }], children: &[] },
            IafPartSpec { name: "StirrupR", pivot: [-5.0, 1.0, 0.0], rot: [0.0, 0.0, 0.0], boxes: &[IafBox { u: 80.0, v: 0.0, pos: [-0.5, 0.0, -0.5], size: [1.0, 6.0, 1.0], inflate: 0.0, mirror: false }], children: &[
                IafPartSpec { name: "StirrupIronR", pivot: [0.0, 0.0, 0.0], rot: [0.0, 0.0, 0.0], boxes: &[IafBox { u: 74.0, v: 4.0, pos: [-0.5, 6.0, -1.0], size: [1.0, 2.0, 2.0], inflate: 0.0, mirror: false }], children: &[] }
            ] },
            IafPartSpec { name: "ChestR", pivot: [-4.5, 1.0, 8.0], rot: [0.0, 1.5708, 0.0], boxes: &[IafBox { u: 0.0, v: 34.0, pos: [-3.0, 0.0, -3.0], size: [8.0, 8.0, 3.0], inflate: 0.0, mirror: false }], children: &[] },
            IafPartSpec { name: "ChestL", pivot: [4.5, 1.0, 8.0], rot: [0.0, 1.5708, 0.0], boxes: &[IafBox { u: 0.0, v: 47.0, pos: [-3.0, 0.0, 0.0], size: [8.0, 8.0, 3.0], inflate: 0.0, mirror: false }], children: &[] }
        ] },
        IafPartSpec { name: "Neck", pivot: [0.0, -1.1, -18.2], rot: [0.7741, 0.0, 0.0], boxes: &[IafBox { u: 1.0, v: 109.0, pos: [-3.0, -6.6, -2.2], size: [6.0, 9.0, 9.0], inflate: 0.0, mirror: false }], children: &[
            IafPartSpec { name: "Crest1", pivot: [0.0, -10.4, 6.1], rot: [-2.4586, 0.0, 0.0], boxes: &[IafBox { u: 30.0, v: 100.0, pos: [0.0, -8.0, 0.1], size: [1.0, 8.0, 6.0], inflate: 0.0, mirror: false }], children: &[] },
            IafPartSpec { name: "Neck2", pivot: [0.0, -6.8, 0.2], rot: [-0.6829, 0.0, 0.0], boxes: &[IafBox { u: 36.0, v: 108.0, pos: [-2.02, -8.5, -1.6], size: [4.0, 10.0, 7.0], inflate: 0.0, mirror: false }], children: &[
                IafPartSpec { name: "HeadPivot", pivot: [0.0, -7.8, 1.2], rot: [0.3643, 0.0, 0.0], boxes: &[], children: &[
                    IafPartSpec { name: "Head", pivot: [0.0, 0.0, 0.0], rot: [0.0, 0.0, 0.0], boxes: &[IafBox { u: 0.0, v: 68.0, pos: [-2.5, -4.7, -3.9], size: [5.0, 6.0, 8.0], inflate: 0.0, mirror: false }], children: &[
                        IafPartSpec { name: "NoseBand", pivot: [0.0, 6.5, -2.2], rot: [0.0911, 0.0, 0.0], boxes: &[IafBox { u: 85.0, v: 60.0, pos: [-3.0, -11.1, -7.0], size: [6.0, 6.0, 12.0], inflate: 0.0, mirror: false }], children: &[
                            IafPartSpec { name: "ReinR", pivot: [0.0, 0.0, 0.0], rot: [-0.0436, 0.0, 0.0], boxes: &[IafBox { u: 46.0, v: 55.0, pos: [-3.1, -6.0, -3.4], size: [0.0, 3.0, 19.0], inflate: 0.0, mirror: true }], children: &[] },
                            IafPartSpec { name: "ReinL", pivot: [0.0, 0.0, 0.0], rot: [-0.0436, 0.0, 0.0], boxes: &[IafBox { u: 46.0, v: 55.0, pos: [3.1, -6.3, -3.4], size: [0.0, 3.0, 19.0], inflate: 0.0, mirror: false }], children: &[] }
                        ] },
                        IafPartSpec { name: "Jaw", pivot: [0.0, 0.4, -3.0], rot: [-0.0456, 0.0, 0.0], boxes: &[IafBox { u: 24.0, v: 68.0, pos: [-2.0, -0.3, -5.4], size: [4.0, 1.0, 7.0], inflate: 0.0, mirror: false }], children: &[] },
                        IafPartSpec { name: "Quill_L", pivot: [2.0, -4.3, 1.9], rot: [-1.1839, 0.1745, 0.0], boxes: &[IafBox { u: 22.0, v: 99.0, pos: [-0.5, -4.5, -0.6], size: [1.0, 5.0, 2.0], inflate: 0.0, mirror: true }], children: &[] },
                        IafPartSpec { name: "Crest1_1", pivot: [0.0, -5.4, 3.1], rot: [-2.2311, 0.0, 0.0], boxes: &[IafBox { u: 30.0, v: 100.0, pos: [0.0, -8.0, 0.1], size: [1.0, 8.0, 6.0], inflate: 0.0, mirror: false }], children: &[] },
                        IafPartSpec { name: "Beak", pivot: [0.0, -0.6, -4.8], rot: [0.0, 0.0, 0.0], boxes: &[IafBox { u: 0.0, v: 84.0, pos: [-2.01, -3.2, -4.0], size: [4.0, 4.0, 5.0], inflate: 0.0, mirror: false }], children: &[
                            IafPartSpec { name: "BeakTip", pivot: [0.0, 0.6, -2.7], rot: [0.0, 0.0, 0.0], boxes: &[IafBox { u: 14.0, v: 99.0, pos: [-1.0, -2.8, -1.7], size: [2.0, 5.0, 1.0], inflate: 0.0, mirror: false }], children: &[] },
                            IafPartSpec { name: "Beak2", pivot: [0.0, 0.1, 0.0], rot: [0.0, 0.0, 0.0], boxes: &[IafBox { u: 0.0, v: 84.0, pos: [-1.99, -3.2, -4.0], size: [4.0, 4.0, 5.0], inflate: 0.0, mirror: false }], children: &[] }
                        ] },
                        IafPartSpec { name: "Quill_R", pivot: [-2.0, -4.2, 1.9], rot: [-1.1839, -0.1745, 0.0], boxes: &[IafBox { u: 22.0, v: 99.0, pos: [-0.5, -4.5, -0.6], size: [1.0, 5.0, 2.0], inflate: 0.0, mirror: false }], children: &[] }
                    ] }
                ] }
            ] }
        ] },
        IafPartSpec { name: "Tail1", pivot: [0.0, -8.1, 5.0], rot: [-1.1345, 0.0, 0.0], boxes: &[IafBox { u: 44.0, v: 0.0, pos: [-1.0, -1.0, 0.0], size: [2.0, 2.0, 3.0], inflate: 0.0, mirror: false }], children: &[
            IafPartSpec { name: "Tail2", pivot: [0.0, 0.0, 2.6], rot: [0.0, 0.0, 0.0], boxes: &[IafBox { u: 38.0, v: 7.0, pos: [-1.5, -2.0, 0.0], size: [3.0, 4.0, 7.0], inflate: 0.0, mirror: false }], children: &[
                IafPartSpec { name: "Tail3", pivot: [0.0, -0.2, 6.3], rot: [-0.3491, 0.0, 0.0], boxes: &[IafBox { u: 24.0, v: 3.0, pos: [-1.5, -2.0, 0.0], size: [3.0, 4.0, 7.0], inflate: 0.0, mirror: false }], children: &[] }
            ] }
        ] },
        IafPartSpec { name: "HindThighR", pivot: [-4.0, -1.0, 2.0], rot: [0.0, 0.0, 0.0], boxes: &[IafBox { u: 96.0, v: 29.0, pos: [-1.5, -2.0, -2.5], size: [4.0, 9.0, 5.0], inflate: 0.0, mirror: false }], children: &[
            IafPartSpec { name: "HindLegR", pivot: [0.0, 7.0, 0.0], rot: [0.0, 0.0, 0.0], boxes: &[IafBox { u: 96.0, v: 43.0, pos: [-1.0, 0.0, -1.5], size: [3.0, 5.0, 3.0], inflate: 0.0, mirror: false }], children: &[
                IafPartSpec { name: "HindFootR", pivot: [0.0, 5.0, 0.0], rot: [0.0, 0.0, 0.0], boxes: &[IafBox { u: 96.0, v: 51.0, pos: [-1.5, 0.0, -2.0], size: [4.0, 3.0, 4.0], inflate: 0.0, mirror: false }], children: &[] }
            ] }
        ] },
        IafPartSpec { name: "BackLegR1", pivot: [-4.2, -3.9, -17.0], rot: [0.0, 0.0, 0.0], boxes: &[IafBox { u: 66.0, v: 40.0, pos: [-1.5, 0.0, -1.5], size: [3.0, 8.0, 4.0], inflate: 0.0, mirror: false }], children: &[
            IafPartSpec { name: "BackLegR2", pivot: [0.0, 6.9, 0.8], rot: [-0.3187, 0.0, 0.0], boxes: &[IafBox { u: 81.0, v: 42.0, pos: [-1.0, 0.0, -0.7], size: [2.0, 10.0, 3.0], inflate: 0.0, mirror: false }], children: &[
                IafPartSpec { name: "ToeR1", pivot: [0.0, 9.8, 0.9], rot: [-1.8213, 3.1416, 0.0], boxes: &[IafBox { u: 51.0, v: 43.0, pos: [-0.5, -0.5, -0.7], size: [1.0, 5.0, 2.0], inflate: 0.0, mirror: true }], children: &[] },
                IafPartSpec { name: "ToeL4", pivot: [-0.6, 9.8, 0.2], rot: [-1.2292, 0.9561, 0.0], boxes: &[IafBox { u: 51.0, v: 43.0, pos: [-0.5, -0.5, -0.7], size: [1.0, 5.0, 2.0], inflate: 0.0, mirror: true }], children: &[] },
                IafPartSpec { name: "ToeR3", pivot: [0.0, 9.8, -0.7], rot: [-1.0928, 0.0, 0.0], boxes: &[IafBox { u: 51.0, v: 43.0, pos: [-0.5, -0.5, -0.7], size: [1.0, 5.0, 2.0], inflate: 0.0, mirror: true }], children: &[] },
                IafPartSpec { name: "ToeR2", pivot: [0.6, 9.8, 0.2], rot: [-1.1839, -0.6109, 0.0], boxes: &[IafBox { u: 51.0, v: 43.0, pos: [-0.5, -0.5, -0.7], size: [1.0, 5.0, 2.0], inflate: 0.0, mirror: true }], children: &[] }
            ] }
        ] },
        IafPartSpec { name: "WingR", pivot: [-4.2, -6.6, -13.2], rot: [0.1222, -0.384, 0.6981], boxes: &[IafBox { u: 100.0, v: 107.0, pos: [-0.9, 0.0, -5.0], size: [1.0, 8.0, 12.0], inflate: 0.0, mirror: false }], children: &[
            IafPartSpec { name: "WingR2", pivot: [-0.4, 7.6, -2.8], rot: [1.5481, 0.0, 0.1745], boxes: &[IafBox { u: 80.0, v: 90.0, pos: [-0.4, -2.5, -2.1], size: [1.0, 11.0, 11.0], inflate: 0.0, mirror: false }], children: &[
                IafPartSpec { name: "WingR21", pivot: [0.5, 0.0, 0.0], rot: [0.0, 0.0, 0.0], boxes: &[IafBox { u: 80.0, v: 90.0, pos: [-0.6, -2.5, -2.1], size: [1.0, 11.0, 11.0], inflate: 0.0, mirror: false }], children: &[] },
                IafPartSpec { name: "WingR3", pivot: [0.0, 7.6, 0.0], rot: [0.0, 0.0, 0.0], boxes: &[IafBox { u: 124.0, v: 86.0, pos: [-0.3, -0.1, -2.0], size: [1.0, 18.0, 10.0], inflate: 0.0, mirror: false }], children: &[
                    IafPartSpec { name: "FingerR3", pivot: [0.0, 15.0, 4.5], rot: [0.0873, 0.0, 0.0], boxes: &[IafBox { u: 40.0, v: 80.0, pos: [-0.2, -0.1, -2.0], size: [1.0, 16.0, 3.0], inflate: 0.0, mirror: true }], children: &[] },
                    IafPartSpec { name: "FingerR2", pivot: [0.1, 15.0, 2.0], rot: [0.1047, 0.0, 0.0], boxes: &[IafBox { u: 50.0, v: 80.0, pos: [-0.2, -0.1, -2.0], size: [1.0, 14.0, 3.0], inflate: 0.0, mirror: true }], children: &[] },
                    IafPartSpec { name: "FingerR4", pivot: [0.0, 15.6, 6.6], rot: [0.0, 0.0, 0.0], boxes: &[IafBox { u: 30.0, v: 80.0, pos: [-0.1, -0.1, -2.0], size: [1.0, 11.0, 3.0], inflate: 0.0, mirror: true }], children: &[] },
                    IafPartSpec { name: "FingerR1", pivot: [0.0, 15.0, 0.1], rot: [0.1222, 0.0, 0.0], boxes: &[IafBox { u: 60.0, v: 80.0, pos: [-0.2, -0.1, -2.0], size: [1.0, 11.0, 3.0], inflate: 0.0, mirror: true }], children: &[] }
                ] }
            ] }
        ] }
    ] },
];
const HIPPOGRYPH_TEX: [f32; 2] = [256.0, 128.0];

static HYDRA_SPEC: &[IafPartSpec] = &[
    IafPartSpec { name: "BodyUpper", pivot: [0.0, 19.1, -9.7], rot: [0.0, 0.0, 0.0], boxes: &[IafBox { u: 67.0, v: 47.0, pos: [-4.5, -1.8, 0.0], size: [9.0, 7.0, 9.0], inflate: 0.0, mirror: false }], children: &[
        IafPartSpec { name: "BodySpike1", pivot: [0.0, -1.2, 3.0], rot: [0.6433, 0.0, 0.0], boxes: &[IafBox { u: 0.0, v: 0.0, pos: [-0.5, -0.5, 0.0], size: [1.0, 1.0, 4.0], inflate: 0.0, mirror: false }], children: &[] },
        IafPartSpec { name: "BodySpike2", pivot: [0.0, -1.2, 7.0], rot: [0.6433, 0.0, 0.0], boxes: &[IafBox { u: 40.0, v: 0.0, pos: [-0.5, -0.5, 0.0], size: [1.0, 1.0, 3.0], inflate: 0.0, mirror: false }], children: &[] },
        IafPartSpec { name: "BodyLower", pivot: [0.0, 2.2, 8.1], rot: [-0.0911, 0.0, 0.0], boxes: &[IafBox { u: 103.0, v: 47.0, pos: [-3.5, -3.5, 0.0], size: [7.0, 6.0, 9.0], inflate: 0.0, mirror: false }], children: &[
            IafPartSpec { name: "Tail1", pivot: [0.0, -1.2, 7.3], rot: [0.0456, 0.0, 0.0], boxes: &[IafBox { u: 69.0, v: 34.0, pos: [-2.5, -2.0, 1.0], size: [5.0, 5.0, 8.0], inflate: 0.0, mirror: false }], children: &[
                IafPartSpec { name: "Tail2", pivot: [0.0, 0.5, 7.4], rot: [0.0, 0.0, 0.0], boxes: &[IafBox { u: 95.0, v: 34.0, pos: [-2.01, -1.6, 0.9], size: [4.0, 4.0, 8.0], inflate: 0.0, mirror: false }], children: &[
                    IafPartSpec { name: "Tail3", pivot: [0.0, -0.1, 7.7], rot: [0.0911, 0.0, 0.0], boxes: &[IafBox { u: 70.0, v: 15.0, pos: [-1.5, -1.3, 0.7], size: [3.0, 4.0, 9.0], inflate: 0.0, mirror: false }], children: &[
                        IafPartSpec { name: "Tail4", pivot: [0.0, 0.3, 8.0], rot: [0.0, 0.0, 0.0], boxes: &[IafBox { u: 97.0, v: 16.0, pos: [-1.52, -1.3, 0.8], size: [3.0, 3.0, 9.0], inflate: 0.0, mirror: false }], children: &[
                            IafPartSpec { name: "Tail5", pivot: [0.0, -0.4, 7.5], rot: [0.0911, 0.0, 0.0], boxes: &[IafBox { u: 42.0, v: 17.0, pos: [-1.0, -0.4, 1.0], size: [2.0, 2.0, 8.0], inflate: 0.0, mirror: false }], children: &[
                                IafPartSpec { name: "TailSpike2", pivot: [0.0, 0.0, 3.0], rot: [0.6433, 0.0, 0.0], boxes: &[IafBox { u: 0.0, v: 0.0, pos: [-0.5, -0.5, 0.0], size: [1.0, 1.0, 4.0], inflate: 0.0, mirror: false }], children: &[] },
                                IafPartSpec { name: "TailSpike3", pivot: [0.0, 0.0, 7.0], rot: [0.6433, 0.0, 0.0], boxes: &[IafBox { u: 40.0, v: 0.0, pos: [-0.5, -0.5, 0.0], size: [1.0, 1.0, 3.0], inflate: 0.0, mirror: false }], children: &[] }
                            ] },
                            IafPartSpec { name: "TailSpike1", pivot: [0.0, -0.6, 4.2], rot: [0.6433, 0.0, 0.0], boxes: &[IafBox { u: 40.0, v: 0.0, pos: [-0.5, -0.5, 0.0], size: [1.0, 1.0, 3.0], inflate: 0.0, mirror: false }], children: &[] }
                        ] }
                    ] }
                ] }
            ] },
            IafPartSpec { name: "BodySpike3", pivot: [0.0, -3.1, 2.5], rot: [0.6433, 0.0, 0.0], boxes: &[IafBox { u: 0.0, v: 0.0, pos: [-0.5, -0.5, 0.0], size: [1.0, 1.0, 4.0], inflate: 0.0, mirror: false }], children: &[] }
        ] }
    ] },
];
const HYDRA_TEX: [f32; 2] = [256.0, 128.0];

/// `LayerHydraHead.TRANSLATE` / `ROTATE`, indexed `[headCount - 1][head - 1]`.
const HYDRA_HEAD_TRANSLATE: [[f32; 9]; 9] = [
    [0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0],
    [-0.15, 0.15, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0],
    [-0.3, 0.0, 0.3, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0],
    [-0.4, -0.1, 0.1, 0.4, 0.0, 0.0, 0.0, 0.0, 0.0],
    [-0.5, -0.2, 0.0, 0.2, 0.5, 0.0, 0.0, 0.0, 0.0],
    [-0.7, -0.4, -0.2, 0.2, 0.4, 0.7, 0.0, 0.0, 0.0],
    [-0.7, -0.4, -0.2, 0.0, 0.2, 0.4, 0.7, 0.0, 0.0],
    [-0.6, -0.4, -0.2, -0.1, 0.1, 0.2, 0.4, 0.6, 0.0],
    [-0.6, -0.4, -0.2, -0.1, 0.0, 0.1, 0.2, 0.4, 0.6],
];
const HYDRA_HEAD_ROTATE: [[f32; 9]; 9] = [
    [0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0],
    [10.0, -10.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0],
    [10.0, 0.0, -10.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0],
    [25.0, 10.0, -10.0, -25.0, 0.0, 0.0, 0.0, 0.0, 0.0],
    [30.0, 15.0, 0.0, -15.0, -30.0, 0.0, 0.0, 0.0, 0.0],
    [40.0, 25.0, 5.0, -5.0, -25.0, -40.0, 0.0, 0.0, 0.0],
    [40.0, 30.0, 15.0, 0.0, -15.0, -30.0, -40.0, 0.0, 0.0],
    [45.0, 30.0, 20.0, 5.0, -5.0, -20.0, -30.0, -45.0, 0.0],
    [50.0, 37.0, 25.0, 15.0, 0.0, -15.0, -25.0, -37.0, -50.0],
];

static HYDRA_MULTIPART_SPEC: &[IafPartSpec] = &[
    IafPartSpec { name: "Neck1", pivot: [0.0, 1.5, -0.2], rot: [-0.3491, 0.0, 0.0], boxes: &[IafBox { u: 56.0, v: 80.0, pos: [-2.5, -3.0, -7.0], size: [5.0, 6.0, 9.0], inflate: 0.0, mirror: false }], children: &[
        IafPartSpec { name: "Neck2", pivot: [0.0, 0.2, -6.8], rot: [-0.5236, 0.0, 0.0], boxes: &[IafBox { u: 85.0, v: 72.0, pos: [-2.0, -2.8, -7.0], size: [4.0, 5.0, 8.0], inflate: 0.0, mirror: false }], children: &[
            IafPartSpec { name: "Neck3", pivot: [0.0, -0.5, -6.7], rot: [-0.1222, 0.0, 0.0], boxes: &[IafBox { u: 25.0, v: 90.0, pos: [-1.92, -2.0, -8.0], size: [4.0, 4.0, 9.0], inflate: 0.0, mirror: false }], children: &[
                IafPartSpec { name: "Neck4", pivot: [0.0, 0.0, -7.4], rot: [0.4712, 0.0, 0.0], boxes: &[IafBox { u: 35.0, v: 70.0, pos: [-2.0, -2.0, -8.2], size: [4.0, 4.0, 9.0], inflate: 0.0, mirror: true }], children: &[
                    IafPartSpec { name: "neckSpike2", pivot: [0.0, -0.9, -3.7], rot: [0.6829, 0.0, 0.0], boxes: &[IafBox { u: 0.0, v: 0.0, pos: [-0.5, -0.5, 0.0], size: [1.0, 1.0, 4.0], inflate: 0.0, mirror: false }], children: &[] },
                    IafPartSpec { name: "HeadPivot", pivot: [0.0, -0.2, -8.3], rot: [0.0, 0.0, 0.0], boxes: &[], children: &[
                        IafPartSpec { name: "Head1", pivot: [0.0, 0.0, 0.0], rot: [0.7854, 0.0, 0.0], boxes: &[IafBox { u: 6.0, v: 77.0, pos: [-3.0, -1.3, -2.5], size: [6.0, 3.0, 4.0], inflate: 0.0, mirror: false }], children: &[
                            IafPartSpec { name: "LowerJaw1", pivot: [0.0, 1.9, -0.8], rot: [0.0, 0.0, 0.0], boxes: &[IafBox { u: 6.0, v: 63.0, pos: [-2.0, -0.6, -7.0], size: [4.0, 1.0, 7.0], inflate: 0.0, mirror: false }], children: &[
                                IafPartSpec { name: "TeethL1", pivot: [0.0, 0.9, -2.8], rot: [0.0456, 0.0, -3.1416], boxes: &[IafBox { u: 6.0, v: 44.0, pos: [-1.9, 0.8, -4.1], size: [2.0, 2.0, 6.0], inflate: 0.0, mirror: false }], children: &[
                                    IafPartSpec { name: "TeethR1", pivot: [0.0, 0.0, 0.0], rot: [0.0, 0.0, 0.0], boxes: &[IafBox { u: 6.0, v: 44.0, pos: [-0.2, 0.8, -4.1], size: [2.0, 2.0, 6.0], inflate: 0.0, mirror: true }], children: &[] }
                                ] }
                            ] },
                            IafPartSpec { name: "TeethTR1", pivot: [0.0, -0.4, -3.6], rot: [-0.0911, 0.0, 0.0], boxes: &[IafBox { u: 6.0, v: 44.0, pos: [-1.9, 0.8, -4.1], size: [2.0, 2.0, 6.0], inflate: 0.0, mirror: false }], children: &[
                                IafPartSpec { name: "TeethTL1", pivot: [0.0, 0.0, 0.0], rot: [0.0, 0.0, 0.0], boxes: &[IafBox { u: 6.0, v: 44.0, pos: [-0.2, 0.8, -4.1], size: [2.0, 2.0, 6.0], inflate: 0.0, mirror: true }], children: &[] }
                            ] },
                            IafPartSpec { name: "UpperJaw1", pivot: [0.0, 0.0, -2.4], rot: [0.0911, 0.0, 0.0], boxes: &[IafBox { u: 6.0, v: 54.0, pos: [-2.5, -1.7, -5.8], size: [5.0, 3.0, 6.0], inflate: 0.0, mirror: false }], children: &[] }
                        ] }
                    ] },
                    IafPartSpec { name: "neckSpike1", pivot: [0.0, -1.2, -6.0], rot: [0.7741, 0.0, 0.0], boxes: &[IafBox { u: 40.0, v: 0.0, pos: [-0.5, -0.5, 0.0], size: [1.0, 1.0, 3.0], inflate: 0.0, mirror: false }], children: &[] }
                ] }
            ] }
        ] }
    ] },
];
const HYDRA_MULTIPART_TEX: [f32; 2] = [256.0, 128.0];

static ICE_DRAGON_SPEC: &[IafPartSpec] = &[
    IafPartSpec { name: "BodyUpper", pivot: [0.0, 11.6, -10.0], rot: [0.0911, 0.0, 0.0], boxes: &[IafBox { u: 67.0, v: 47.0, pos: [-3.0, -1.8, 0.0], size: [6.0, 7.0, 7.0], inflate: 0.0, mirror: false }], children: &[
        IafPartSpec { name: "BodyLower", pivot: [0.0, 0.0, 6.7], rot: [-0.0911, 0.0, 0.0], boxes: &[IafBox { u: 93.0, v: 47.0, pos: [-3.5, -1.5, 0.0], size: [7.0, 6.0, 7.0], inflate: 0.0, mirror: false }], children: &[
            IafPartSpec { name: "Tail1", pivot: [0.0, 0.8, 5.5], rot: [-0.0911, 0.0, 0.0], boxes: &[IafBox { u: 75.0, v: 35.0, pos: [-2.0, -2.0, 1.0], size: [4.0, 5.0, 6.0], inflate: 0.0, mirror: false }], children: &[
                IafPartSpec { name: "Tail2", pivot: [0.0, -0.1, 5.8], rot: [-0.1367, 0.0, 0.0], boxes: &[IafBox { u: 95.0, v: 33.0, pos: [-1.51, -1.6, 0.9], size: [3.0, 4.0, 8.0], inflate: 0.0, mirror: false }], children: &[
                    IafPartSpec { name: "Tail3", pivot: [0.0, -0.1, 7.7], rot: [0.0911, 0.0, 0.0], boxes: &[IafBox { u: 72.0, v: 21.0, pos: [-1.5, -1.3, 0.9], size: [3.0, 3.0, 9.0], inflate: 0.0, mirror: false }], children: &[
                        IafPartSpec { name: "Tail4", pivot: [0.0, 0.0, 8.6], rot: [0.0, 0.0, 0.0], boxes: &[IafBox { u: 94.0, v: 20.0, pos: [-1.0, -0.9, 1.0], size: [2.0, 2.0, 8.0], inflate: 0.0, mirror: false }], children: &[
                            IafPartSpec { name: "spike16", pivot: [0.0, -0.3, 3.8], rot: [0.6829, 0.0, 0.0], boxes: &[IafBox { u: 34.0, v: 34.0, pos: [-0.5, -0.5, -0.2], size: [1.0, 1.0, 2.0], inflate: 0.0, mirror: false }], children: &[] },
                            IafPartSpec { name: "spike17", pivot: [0.0, -0.5, 7.3], rot: [0.5918, 0.0, 0.0], boxes: &[IafBox { u: 34.0, v: 34.0, pos: [-0.5, -0.5, 0.0], size: [1.0, 1.0, 2.0], inflate: 0.0, mirror: false }], children: &[] },
                            IafPartSpec { name: "Tail5", pivot: [0.0, 0.0, 7.6], rot: [0.182, 0.0, 0.0], boxes: &[IafBox { u: 94.0, v: 9.0, pos: [-0.99, -0.9, 1.0], size: [2.0, 2.0, 8.0], inflate: 0.0, mirror: false }], children: &[
                                IafPartSpec { name: "Club", pivot: [0.0, -0.4, 7.5], rot: [0.0, 0.0, 0.0], boxes: &[IafBox { u: 42.0, v: 17.0, pos: [-2.0, -0.4, 1.0], size: [4.0, 2.0, 8.0], inflate: 0.0, mirror: false }], children: &[
                                    IafPartSpec { name: "TailFin2", pivot: [0.0, 0.0, 0.0], rot: [0.0, -0.7854, 0.0873], boxes: &[IafBox { u: 70.0, v: 70.0, pos: [0.0, 0.29, 1.31], size: [9.0, 0.0, 12.0], inflate: 0.0, mirror: false }], children: &[] },
                                    IafPartSpec { name: "TailFin1", pivot: [-0.1, 0.0, 0.0], rot: [0.0, 0.7854, -0.0873], boxes: &[IafBox { u: 70.0, v: 70.0, pos: [-9.0, 0.3, 1.31], size: [9.0, 0.0, 12.0], inflate: 0.0, mirror: true }], children: &[] },
                                    IafPartSpec { name: "spike20", pivot: [0.0, 0.0, 3.0], rot: [0.3643, 0.0, 0.0], boxes: &[IafBox { u: 22.0, v: 34.0, pos: [-0.5, -0.5, 0.0], size: [1.0, 1.0, 3.0], inflate: 0.0, mirror: false }], children: &[] }
                                ] },
                                IafPartSpec { name: "spike18", pivot: [0.0, -0.3, 3.8], rot: [0.6829, 0.0, 0.0], boxes: &[IafBox { u: 34.0, v: 34.0, pos: [-0.5, -0.5, -0.2], size: [1.0, 1.0, 2.0], inflate: 0.0, mirror: false }], children: &[] },
                                IafPartSpec { name: "spike19", pivot: [0.0, -0.5, 7.3], rot: [0.5009, 0.0, 0.0], boxes: &[IafBox { u: 34.0, v: 34.0, pos: [-0.5, -0.5, 0.0], size: [1.0, 1.0, 2.0], inflate: 0.0, mirror: false }], children: &[] }
                            ] }
                        ] },
                        IafPartSpec { name: "spike13", pivot: [0.0, -0.9, 2.0], rot: [0.4554, 0.0, 0.0], boxes: &[IafBox { u: 34.0, v: 34.0, pos: [-0.5, -0.5, 0.0], size: [1.0, 1.0, 2.0], inflate: 0.0, mirror: false }], children: &[] },
                        IafPartSpec { name: "spike14", pivot: [0.0, -0.8, 5.5], rot: [0.5009, 0.0, 0.0], boxes: &[IafBox { u: 34.0, v: 34.0, pos: [-0.5, -0.5, 0.0], size: [1.0, 1.0, 2.0], inflate: 0.0, mirror: false }], children: &[] },
                        IafPartSpec { name: "spike15", pivot: [0.0, -0.6, 8.9], rot: [0.6374, 0.0, 0.0], boxes: &[IafBox { u: 34.0, v: 34.0, pos: [-0.5, -0.5, -0.2], size: [1.0, 1.0, 2.0], inflate: 0.0, mirror: false }], children: &[] }
                    ] },
                    IafPartSpec { name: "spike11", pivot: [0.0, -1.2, 2.3], rot: [0.5009, 0.0, 0.0], boxes: &[IafBox { u: 34.0, v: 34.0, pos: [-0.5, -0.5, 0.0], size: [1.0, 1.0, 2.0], inflate: 0.0, mirror: false }], children: &[] },
                    IafPartSpec { name: "spike12", pivot: [0.0, -1.1, 5.8], rot: [0.5009, 0.0, 0.0], boxes: &[IafBox { u: 34.0, v: 34.0, pos: [-0.5, -0.5, 0.0], size: [1.0, 1.0, 2.0], inflate: 0.0, mirror: false }], children: &[] }
                ] },
                IafPartSpec { name: "spike10", pivot: [0.0, -1.6, 4.6], rot: [0.5918, 0.0, 0.0], boxes: &[IafBox { u: 34.0, v: 34.0, pos: [-0.5, -0.5, 0.0], size: [1.0, 1.0, 2.0], inflate: 0.0, mirror: false }], children: &[] }
            ] },
            IafPartSpec { name: "spike8", pivot: [0.0, -0.8, 2.8], rot: [0.5463, 0.0, 0.0], boxes: &[IafBox { u: 22.0, v: 34.0, pos: [-0.5, -0.5, 0.0], size: [1.0, 1.0, 3.0], inflate: 0.0, mirror: false }], children: &[] },
            IafPartSpec { name: "spike9", pivot: [0.0, -0.9, 6.5], rot: [0.5463, 0.0, 0.0], boxes: &[IafBox { u: 34.0, v: 34.0, pos: [-0.5, -0.5, 0.0], size: [1.0, 1.0, 2.0], inflate: 0.0, mirror: false }], children: &[] },
            IafPartSpec { name: "ThighR", pivot: [-3.7, 1.6, 6.0], rot: [-0.192, 0.0, 0.0], boxes: &[IafBox { u: 0.0, v: 23.0, pos: [-1.43, -0.5, -2.0], size: [3.0, 7.0, 4.0], inflate: 0.0, mirror: false }], children: &[
                IafPartSpec { name: "LegR", pivot: [0.0, 4.3, 1.9], rot: [-0.3316, 0.0, 0.0], boxes: &[IafBox { u: 15.0, v: 23.0, pos: [-1.0, -0.5, 0.0], size: [2.0, 7.0, 2.0], inflate: 0.0, mirror: false }], children: &[
                    IafPartSpec { name: "ToeR1", pivot: [1.0, 6.1, 1.0], rot: [0.4363, -0.1745, 0.0], boxes: &[IafBox { u: 2.0, v: 64.0, pos: [-0.5, -0.8, -3.1], size: [1.0, 2.0, 4.0], inflate: 0.0, mirror: false }], children: &[
                        IafPartSpec { name: "ToeR1_1", pivot: [0.0, 0.0, -2.45], rot: [0.1745, 0.0, 0.0], boxes: &[IafBox { u: 3.0, v: 73.0, pos: [-0.5, -0.8, -2.5], size: [1.0, 2.0, 2.0], inflate: 0.0, mirror: true }], children: &[] }
                    ] },
                    IafPartSpec { name: "ToeR2", pivot: [0.0, 5.9, 0.4], rot: [0.5236, 0.0, 0.0], boxes: &[IafBox { u: 2.0, v: 64.0, pos: [-0.5, -0.8, -3.1], size: [1.0, 2.0, 4.0], inflate: 0.0, mirror: false }], children: &[
                        IafPartSpec { name: "ToeR2_1", pivot: [0.0, 0.0, -2.45], rot: [0.1745, 0.0, 0.0], boxes: &[IafBox { u: 3.0, v: 73.0, pos: [-0.5, -0.8, -2.5], size: [1.0, 2.0, 2.0], inflate: 0.0, mirror: true }], children: &[] }
                    ] },
                    IafPartSpec { name: "ToeR3", pivot: [-1.0, 6.1, 1.0], rot: [0.4363, 0.1745, 0.0], boxes: &[IafBox { u: 2.0, v: 64.0, pos: [-0.5, -0.8, -3.1], size: [1.0, 2.0, 4.0], inflate: 0.0, mirror: false }], children: &[
                        IafPartSpec { name: "ToeR3_1", pivot: [0.0, 0.0, -2.45], rot: [0.1745, 0.0, 0.0], boxes: &[IafBox { u: 3.0, v: 73.0, pos: [-0.5, -0.8, -2.5], size: [1.0, 2.0, 2.0], inflate: 0.0, mirror: true }], children: &[] }
                    ] }
                ] }
            ] },
            IafPartSpec { name: "ThighL", pivot: [3.7, 1.6, 6.0], rot: [-0.192, 0.0, 0.0], boxes: &[IafBox { u: 0.0, v: 23.0, pos: [-1.43, -0.5, -2.0], size: [3.0, 7.0, 4.0], inflate: 0.0, mirror: true }], children: &[
                IafPartSpec { name: "LegL", pivot: [0.0, 4.3, 1.9], rot: [-0.3316, 0.0, 0.0], boxes: &[IafBox { u: 15.0, v: 23.0, pos: [-1.0, -0.5, 0.0], size: [2.0, 7.0, 2.0], inflate: 0.0, mirror: true }], children: &[
                    IafPartSpec { name: "ToeL3", pivot: [1.0, 6.1, 1.0], rot: [0.4363, -0.1745, 0.0], boxes: &[IafBox { u: 2.0, v: 64.0, pos: [-0.5, -0.8, -3.1], size: [1.0, 2.0, 4.0], inflate: 0.0, mirror: false }], children: &[
                        IafPartSpec { name: "ToeL3_1", pivot: [0.0, 0.0, -2.45], rot: [0.1745, 0.0, 0.0], boxes: &[IafBox { u: 3.0, v: 73.0, pos: [-0.5, -0.8, -2.5], size: [1.0, 2.0, 2.0], inflate: 0.0, mirror: false }], children: &[] }
                    ] },
                    IafPartSpec { name: "ToeL2", pivot: [0.0, 5.9, 0.4], rot: [0.5236, 0.0, 0.0], boxes: &[IafBox { u: 2.0, v: 64.0, pos: [-0.5, -0.8, -3.1], size: [1.0, 2.0, 4.0], inflate: 0.0, mirror: false }], children: &[
                        IafPartSpec { name: "ToeL2_1", pivot: [0.0, 0.0, -2.45], rot: [0.1745, 0.0, 0.0], boxes: &[IafBox { u: 3.0, v: 73.0, pos: [-0.5, -0.8, -2.5], size: [1.0, 2.0, 2.0], inflate: 0.0, mirror: false }], children: &[] }
                    ] },
                    IafPartSpec { name: "ToeL1", pivot: [-1.0, 6.1, 1.0], rot: [0.4363, 0.1745, 0.0], boxes: &[IafBox { u: 2.0, v: 64.0, pos: [-0.5, -0.8, -3.1], size: [1.0, 2.0, 4.0], inflate: 0.0, mirror: false }], children: &[
                        IafPartSpec { name: "ToeL1_1", pivot: [0.0, 0.0, -2.45], rot: [0.1745, 0.0, 0.0], boxes: &[IafBox { u: 3.0, v: 73.0, pos: [-0.5, -0.8, -2.5], size: [1.0, 2.0, 2.0], inflate: 0.0, mirror: false }], children: &[] }
                    ] }
                ] }
            ] }
        ] },
        IafPartSpec { name: "Neck1", pivot: [0.0, 0.5, 1.8], rot: [-0.1745, 0.0, 0.0], boxes: &[IafBox { u: 55.0, v: 43.0, pos: [-2.5, -2.0, -5.0], size: [5.0, 6.0, 4.0], inflate: 0.0, mirror: false }], children: &[
            IafPartSpec { name: "Neck2", pivot: [0.0, 1.2, -4.7], rot: [-0.0463, 0.0, 0.0], boxes: &[IafBox { u: 23.0, v: 39.0, pos: [-2.0, -2.7, -5.1], size: [4.0, 5.0, 7.0], inflate: 0.0, mirror: false }], children: &[
                IafPartSpec { name: "Neck3", pivot: [0.0, -0.8, -4.4], rot: [0.3217, 0.0, 0.0], boxes: &[IafBox { u: 24.0, v: 63.0, pos: [-1.5, -1.6, -7.1], size: [3.0, 4.0, 8.0], inflate: 0.0, mirror: false }], children: &[
                    IafPartSpec { name: "spike1", pivot: [0.0, -1.4, -4.4], rot: [0.5009, 0.0, 0.0], boxes: &[IafBox { u: 34.0, v: 34.0, pos: [-0.5, -0.5, 0.0], size: [1.0, 1.0, 2.0], inflate: 0.0, mirror: false }], children: &[] },
                    IafPartSpec { name: "Head", pivot: [0.0, 0.1, -5.5], rot: [0.3142, 0.0, 0.0], boxes: &[IafBox { u: 6.0, v: 54.0, pos: [-2.5, -2.2, -4.0], size: [5.0, 4.0, 4.0], inflate: 0.0, mirror: false }], children: &[
                        IafPartSpec { name: "HeadFront", pivot: [0.0, -0.63, -3.3], rot: [-0.0668, 0.0, 0.0], boxes: &[IafBox { u: 5.0, v: 43.0, pos: [-2.0, -1.5, -5.0], size: [4.0, 3.0, 6.0], inflate: 0.0, mirror: false }], children: &[
                            IafPartSpec { name: "Teeth2", pivot: [0.4, -0.7, 0.1], rot: [0.0, 0.0, 0.0], boxes: &[IafBox { u: 6.0, v: 16.0, pos: [-0.48, 2.0, -5.02], size: [2.0, 1.0, 5.0], inflate: 0.0, mirror: true }], children: &[] },
                            IafPartSpec { name: "Teeth1", pivot: [-0.4, -0.7, 0.1], rot: [0.0, 0.0, 0.0], boxes: &[IafBox { u: 6.0, v: 16.0, pos: [-1.52, 2.0, -5.02], size: [2.0, 1.0, 5.0], inflate: 0.0, mirror: false }], children: &[] },
                            IafPartSpec { name: "HornR4", pivot: [0.0, -0.87, -5.6], rot: [0.7285, 0.0, 0.0], boxes: &[IafBox { u: 71.0, v: 36.0, pos: [-0.5, 0.0, 1.0], size: [1.0, 2.0, 2.0], inflate: 0.0, mirror: false }], children: &[
                                IafPartSpec { name: "HornR5", pivot: [0.0, 0.77, 2.5], rot: [-0.3187, 0.0, 0.0], boxes: &[IafBox { u: 62.0, v: 30.0, pos: [-0.5, -0.83, 0.0], size: [1.0, 1.0, 2.0], inflate: 0.0, mirror: true }], children: &[] }
                            ] }
                        ] },
                        IafPartSpec { name: "Jaw", pivot: [0.0, 1.4, -3.2], rot: [-0.1244, 0.0, 0.0], boxes: &[IafBox { u: 33.0, v: 55.0, pos: [-2.0, -0.4, -5.5], size: [4.0, 1.0, 6.0], inflate: 0.0, mirror: false }], children: &[
                            IafPartSpec { name: "Teeth3", pivot: [-0.6, 0.1, -0.3], rot: [0.0524, 0.0, -3.1416], boxes: &[IafBox { u: 7.0, v: 17.0, pos: [-0.59, 0.1, -5.3], size: [2.0, 2.0, 4.0], inflate: 0.0, mirror: true }], children: &[] },
                            IafPartSpec { name: "Teeth4", pivot: [0.6, 0.1, -0.3], rot: [0.0524, 0.0, -3.1416], boxes: &[IafBox { u: 7.0, v: 17.0, pos: [-1.41, 0.1, -5.3], size: [2.0, 2.0, 4.0], inflate: 0.0, mirror: false }], children: &[] }
                        ] },
                        IafPartSpec { name: "HornR", pivot: [-1.8, -1.6, -1.6], rot: [0.1745, -0.3316, -0.192], boxes: &[IafBox { u: 59.0, v: 34.0, pos: [-0.5, -0.5, 0.0], size: [1.0, 2.0, 4.0], inflate: 0.0, mirror: false }], children: &[
                            IafPartSpec { name: "HornR2", pivot: [-0.5, 0.3, 3.3], rot: [-0.0698, 0.0, 0.0], boxes: &[IafBox { u: 46.0, v: 36.0, pos: [0.01, -0.8, 0.0], size: [1.0, 1.0, 3.0], inflate: 0.0, mirror: false }], children: &[
                                IafPartSpec { name: "HornR3", pivot: [0.5, 0.0, 2.6], rot: [0.0524, 0.0, 0.0], boxes: &[IafBox { u: 55.0, v: 30.0, pos: [-0.51, -0.8, 0.0], size: [1.0, 1.0, 2.0], inflate: 0.0, mirror: true }], children: &[] }
                            ] }
                        ] },
                        IafPartSpec { name: "HornL", pivot: [1.8, -1.6, -1.6], rot: [0.1745, 0.3316, 0.192], boxes: &[IafBox { u: 59.0, v: 34.0, pos: [-0.5, -0.5, 0.0], size: [1.0, 2.0, 4.0], inflate: 0.0, mirror: true }], children: &[
                            IafPartSpec { name: "HornL2", pivot: [-0.5, 0.3, 3.3], rot: [-0.0698, 0.0, 0.0], boxes: &[IafBox { u: 46.0, v: 36.0, pos: [-0.01, -0.8, 0.0], size: [1.0, 1.0, 3.0], inflate: 0.0, mirror: true }], children: &[
                                IafPartSpec { name: "HornL3", pivot: [0.5, 0.0, 2.6], rot: [0.0524, 0.0, 0.0], boxes: &[IafBox { u: 55.0, v: 30.0, pos: [-0.51, -0.8, 0.0], size: [1.0, 1.0, 2.0], inflate: 0.0, mirror: true }], children: &[] }
                            ] }
                        ] },
                        IafPartSpec { name: "HornR4_1", pivot: [-1.8, -0.1, -1.8], rot: [-0.1745, -0.3142, 0.0], boxes: &[IafBox { u: 36.0, v: 28.0, pos: [-0.5, 0.0, 0.0], size: [1.0, 1.0, 4.0], inflate: 0.0, mirror: false }], children: &[
                            IafPartSpec { name: "HornR5_1", pivot: [0.0, 0.8, 3.6], rot: [0.0873, 0.0, 0.0], boxes: &[IafBox { u: 47.0, v: 30.0, pos: [-0.47, -0.8, 0.0], size: [1.0, 1.0, 2.0], inflate: 0.0, mirror: true }], children: &[] }
                        ] },
                        IafPartSpec { name: "HornL4", pivot: [1.8, -0.1, -1.8], rot: [-0.1745, 0.3142, 0.0], boxes: &[IafBox { u: 36.0, v: 28.0, pos: [-0.5, 0.0, 0.0], size: [1.0, 1.0, 4.0], inflate: 0.0, mirror: true }], children: &[
                            IafPartSpec { name: "HornL5", pivot: [0.0, 0.8, 3.6], rot: [0.0873, 0.0, 0.0], boxes: &[IafBox { u: 47.0, v: 30.0, pos: [-0.53, -0.8, 0.0], size: [1.0, 1.0, 2.0], inflate: 0.0, mirror: true }], children: &[] }
                        ] },
                        IafPartSpec { name: "HornR4_2", pivot: [-0.8, -2.1, -1.8], rot: [0.3491, -0.3142, 0.0], boxes: &[IafBox { u: 59.0, v: 34.0, pos: [-0.5, 0.0, 0.0], size: [1.0, 1.0, 4.0], inflate: 0.0, mirror: false }], children: &[
                            IafPartSpec { name: "HornR5_2", pivot: [0.0, 0.8, 3.6], rot: [0.0524, 0.0, 0.0], boxes: &[IafBox { u: 47.0, v: 30.0, pos: [-0.47, -0.8, 0.0], size: [1.0, 1.0, 2.0], inflate: 0.0, mirror: true }], children: &[] }
                        ] },
                        IafPartSpec { name: "HornR4_3", pivot: [0.8, -2.1, -1.8], rot: [0.3491, 0.3142, 0.0], boxes: &[IafBox { u: 59.0, v: 34.0, pos: [-0.5, 0.0, 0.0], size: [1.0, 1.0, 4.0], inflate: 0.0, mirror: false }], children: &[
                            IafPartSpec { name: "HornR5_3", pivot: [0.0, 0.8, 3.6], rot: [0.0524, 0.0, 0.0], boxes: &[IafBox { u: 47.0, v: 30.0, pos: [-0.47, -0.8, 0.0], size: [1.0, 1.0, 2.0], inflate: 0.0, mirror: true }], children: &[] }
                        ] }
                    ] },
                    IafPartSpec { name: "spike2", pivot: [0.0, -1.1, -1.2], rot: [0.5918, 0.0, 0.0], boxes: &[IafBox { u: 34.0, v: 34.0, pos: [-0.5, -0.5, 0.0], size: [1.0, 1.0, 2.0], inflate: 0.0, mirror: false }], children: &[] }
                ] },
                IafPartSpec { name: "spike3", pivot: [0.0, -2.3, -2.4], rot: [0.9032, 0.0, 0.0], boxes: &[IafBox { u: 34.0, v: 34.0, pos: [-0.5, -0.5, 0.0], size: [1.0, 1.0, 2.0], inflate: 0.0, mirror: false }], children: &[] }
            ] },
            IafPartSpec { name: "spike4", pivot: [0.0, -1.6, -4.0], rot: [0.6829, 0.0, 0.0], boxes: &[IafBox { u: 34.0, v: 34.0, pos: [-0.5, -0.5, 0.0], size: [1.0, 1.0, 2.0], inflate: 0.0, mirror: false }], children: &[] }
        ] },
        IafPartSpec { name: "spike5", pivot: [0.0, -1.5, 1.0], rot: [0.5918, 0.0, 0.0], boxes: &[IafBox { u: 34.0, v: 34.0, pos: [-0.5, -0.5, 0.0], size: [1.0, 1.0, 2.0], inflate: 0.0, mirror: false }], children: &[] },
        IafPartSpec { name: "spike6", pivot: [0.0, -1.1, 3.5], rot: [0.6374, 0.0, 0.0], boxes: &[IafBox { u: 22.0, v: 34.0, pos: [-0.5, -0.5, 0.0], size: [1.0, 1.0, 3.0], inflate: 0.0, mirror: false }], children: &[] },
        IafPartSpec { name: "spike7", pivot: [0.0, -1.0, 6.5], rot: [0.5463, 0.0, 0.0], boxes: &[IafBox { u: 22.0, v: 34.0, pos: [-0.5, -0.5, 0.0], size: [1.0, 1.0, 3.0], inflate: 0.0, mirror: true }], children: &[] },
        IafPartSpec { name: "armL1", pivot: [3.7, -0.7, 3.0], rot: [0.1745, -0.0456, -1.5359], boxes: &[IafBox { u: 170.0, v: 31.0, pos: [-1.0, -1.5, -2.0], size: [2.0, 13.0, 4.0], inflate: 0.0, mirror: true }], children: &[
            IafPartSpec { name: "armL2", pivot: [-0.1, 11.3, -0.1], rot: [-0.7741, 0.0, 0.0], boxes: &[IafBox { u: 189.0, v: 27.0, pos: [-1.0, -1.5, -1.4], size: [2.0, 21.0, 3.0], inflate: 0.0, mirror: true }], children: &[
                IafPartSpec { name: "fingerL1_1", pivot: [-0.5, 19.3, -0.1], rot: [0.576, 0.0, 0.0], boxes: &[IafBox { u: 145.0, v: 23.0, pos: [-0.5, -0.5, -1.0], size: [1.0, 18.0, 2.0], inflate: 0.0, mirror: true }], children: &[
                    IafPartSpec { name: "fingerL1_2", pivot: [0.0, 17.4, 0.1], rot: [0.1745, 0.0, 0.0], boxes: &[IafBox { u: 152.0, v: 23.0, pos: [-0.52, -0.5, -1.0], size: [1.0, 17.0, 2.0], inflate: 0.0, mirror: true }], children: &[] },
                    IafPartSpec { name: "membraneL1", pivot: [-0.5, 0.4, -0.5], rot: [0.0911, 0.0, 0.0], boxes: &[IafBox { u: 54.0, v: 73.0, pos: [0.5, -1.0, 0.0], size: [0.0, 33.0, 18.0], inflate: 0.0, mirror: true }], children: &[] }
                ] },
                IafPartSpec { name: "fingerL2_1", pivot: [-0.3, 18.6, -0.1], rot: [1.1383, 0.0, 0.0], boxes: &[IafBox { u: 145.0, v: 23.0, pos: [-0.5, -0.5, -1.0], size: [1.0, 17.0, 2.0], inflate: 0.0, mirror: true }], children: &[
                    IafPartSpec { name: "fingerL2_2", pivot: [0.0, 16.4, 0.1], rot: [0.1745, 0.0, 0.0], boxes: &[IafBox { u: 160.0, v: 23.0, pos: [-0.52, -0.5, -1.0], size: [1.0, 16.0, 2.0], inflate: 0.0, mirror: true }], children: &[] },
                    IafPartSpec { name: "membraneL2", pivot: [-0.5, 0.4, -0.9], rot: [0.0911, 0.0, 0.0], boxes: &[IafBox { u: 54.0, v: 75.0, pos: [0.5, -0.5, 0.0], size: [0.0, 32.0, 18.0], inflate: 0.0, mirror: true }], children: &[] }
                ] },
                IafPartSpec { name: "fingerL3_1", pivot: [-0.2, 18.3, -0.1], rot: [1.7301, 0.0, 0.0], boxes: &[IafBox { u: 145.0, v: 23.0, pos: [-0.5, -0.5, -1.0], size: [1.0, 16.0, 2.0], inflate: 0.0, mirror: true }], children: &[
                    IafPartSpec { name: "fingerL3_2", pivot: [0.0, 15.4, 0.1], rot: [0.1745, 0.0, 0.0], boxes: &[IafBox { u: 151.0, v: 52.0, pos: [-0.52, -0.5, -1.0], size: [1.0, 15.0, 2.0], inflate: 0.0, mirror: true }], children: &[] },
                    IafPartSpec { name: "membraneL3", pivot: [-0.5, 0.2, -1.1], rot: [0.0911, 0.0, 0.0], boxes: &[IafBox { u: 54.0, v: 77.0, pos: [0.5, -0.5, 0.0], size: [0.0, 30.0, 18.0], inflate: 0.0, mirror: true }], children: &[] }
                ] },
                IafPartSpec { name: "fingerL4_1", pivot: [-0.1, 18.3, -0.1], rot: [2.322, 0.0, 0.0], boxes: &[IafBox { u: 145.0, v: 23.0, pos: [-0.5, -0.5, -1.0], size: [1.0, 16.0, 2.0], inflate: 0.0, mirror: true }], children: &[
                    IafPartSpec { name: "fingerL4_2", pivot: [0.0, 15.4, 0.1], rot: [0.1745, 0.0, 0.0], boxes: &[IafBox { u: 151.0, v: 52.0, pos: [-0.52, -0.5, -1.0], size: [1.0, 15.0, 2.0], inflate: 0.0, mirror: true }], children: &[] },
                    IafPartSpec { name: "membraneL4", pivot: [-0.5, 0.2, -1.1], rot: [0.0873, 0.0, 0.0], boxes: &[IafBox { u: 54.0, v: 77.0, pos: [0.5, -0.5, 0.0], size: [0.0, 30.0, 18.0], inflate: 0.0, mirror: true }], children: &[] }
                ] },
                IafPartSpec { name: "membraneL5", pivot: [-0.5, 17.8, 2.0], rot: [2.5042, 0.0, 0.0], boxes: &[IafBox { u: 106.0, v: 73.0, pos: [0.5, -0.5, 0.0], size: [0.0, 27.0, 18.0], inflate: 0.0, mirror: true }], children: &[] },
                IafPartSpec { name: "ClawL", pivot: [0.1, 19.0, -0.1], rot: [0.0, 0.6981, 1.5708], boxes: &[IafBox { u: 128.0, v: 44.0, pos: [-0.3, -0.8, -0.5], size: [2.0, 2.0, 1.0], inflate: 0.0, mirror: true }], children: &[
                    IafPartSpec { name: "ClawL2", pivot: [2.0, 0.0, 0.0], rot: [0.0, 0.0, 0.0], boxes: &[IafBox { u: 128.0, v: 52.0, pos: [-0.3, -0.8, -0.5], size: [2.0, 2.0, 1.0], inflate: 0.0, mirror: true }], children: &[
                        IafPartSpec { name: "ClawL3", pivot: [0.0, 0.0, 0.0], rot: [0.0, 0.0, 0.0], boxes: &[IafBox { u: 128.0, v: 61.0, pos: [-0.8, 0.7, -0.5], size: [2.0, 1.0, 1.0], inflate: 0.0, mirror: true }], children: &[] }
                    ] }
                ] }
            ] },
            IafPartSpec { name: "membraneL6", pivot: [-0.57, -1.9, 2.5], rot: [-1.457, 0.0, 0.0], boxes: &[IafBox { u: 156.0, v: 82.0, pos: [0.5, -8.8, 0.8], size: [0.0, 11.0, 13.0], inflate: 0.0, mirror: true }], children: &[] }
        ] },
        IafPartSpec { name: "armR1", pivot: [-3.7, -0.7, 3.0], rot: [0.1745, 0.0456, 1.5359], boxes: &[IafBox { u: 170.0, v: 31.0, pos: [-1.0, -1.5, -2.0], size: [2.0, 13.0, 4.0], inflate: 0.0, mirror: false }], children: &[
            IafPartSpec { name: "armR2", pivot: [0.1, 11.3, -0.1], rot: [-0.7741, 0.0, 0.0], boxes: &[IafBox { u: 189.0, v: 27.0, pos: [-1.0, -1.5, -1.4], size: [2.0, 21.0, 3.0], inflate: 0.0, mirror: false }], children: &[
                IafPartSpec { name: "fingerR1_1", pivot: [0.5, 19.3, -0.1], rot: [0.576, 0.0, 0.0], boxes: &[IafBox { u: 145.0, v: 23.0, pos: [-0.5, -0.5, -1.0], size: [1.0, 18.0, 2.0], inflate: 0.0, mirror: false }], children: &[
                    IafPartSpec { name: "fingerR_2", pivot: [0.0, 17.4, 0.1], rot: [0.1745, 0.0, 0.0], boxes: &[IafBox { u: 152.0, v: 23.0, pos: [-0.5, -0.5, -1.0], size: [1.0, 17.0, 2.0], inflate: 0.0, mirror: false }], children: &[] },
                    IafPartSpec { name: "membraneR1", pivot: [0.5, 0.4, -0.5], rot: [0.0911, 0.0, 0.0], boxes: &[IafBox { u: 54.0, v: 73.0, pos: [-0.5, -1.0, 0.0], size: [0.0, 33.0, 18.0], inflate: 0.0, mirror: false }], children: &[] }
                ] },
                IafPartSpec { name: "fingerR2_1", pivot: [0.3, 18.6, -0.1], rot: [1.1383, 0.0, 0.0], boxes: &[IafBox { u: 145.0, v: 23.0, pos: [-0.5, -0.5, -1.0], size: [1.0, 17.0, 2.0], inflate: 0.0, mirror: false }], children: &[
                    IafPartSpec { name: "fingerR2_2", pivot: [0.0, 16.4, 0.1], rot: [0.1745, 0.0, 0.0], boxes: &[IafBox { u: 160.0, v: 23.0, pos: [-0.48, -0.5, -1.0], size: [1.0, 16.0, 2.0], inflate: 0.0, mirror: false }], children: &[] },
                    IafPartSpec { name: "membraneR2", pivot: [0.5, 0.4, -0.9], rot: [0.0911, 0.0, 0.0], boxes: &[IafBox { u: 54.0, v: 75.0, pos: [-0.5, -0.5, 0.0], size: [0.0, 32.0, 18.0], inflate: 0.0, mirror: false }], children: &[] }
                ] },
                IafPartSpec { name: "fingerR3_1", pivot: [0.2, 18.3, -0.1], rot: [1.7301, 0.0, 0.0], boxes: &[IafBox { u: 145.0, v: 23.0, pos: [-0.5, -0.5, -1.0], size: [1.0, 16.0, 2.0], inflate: 0.0, mirror: false }], children: &[
                    IafPartSpec { name: "fingerR3_2", pivot: [0.0, 15.4, 0.1], rot: [0.1745, 0.0, 0.0], boxes: &[IafBox { u: 151.0, v: 52.0, pos: [-0.48, -0.5, -1.0], size: [1.0, 15.0, 2.0], inflate: 0.0, mirror: false }], children: &[] },
                    IafPartSpec { name: "membraneR3", pivot: [0.5, 0.2, -1.1], rot: [0.0911, 0.0, 0.0], boxes: &[IafBox { u: 54.0, v: 77.0, pos: [-0.5, -0.5, 0.0], size: [0.0, 30.0, 18.0], inflate: 0.0, mirror: false }], children: &[] }
                ] },
                IafPartSpec { name: "fingerR4_1", pivot: [0.1, 18.3, -0.1], rot: [2.322, 0.0, 0.0], boxes: &[IafBox { u: 145.0, v: 23.0, pos: [-0.5, -0.5, -1.0], size: [1.0, 16.0, 2.0], inflate: 0.0, mirror: false }], children: &[
                    IafPartSpec { name: "fingerR4_2", pivot: [0.0, 15.4, 0.1], rot: [0.1745, 0.0, 0.0], boxes: &[IafBox { u: 151.0, v: 52.0, pos: [-0.48, -0.5, -1.0], size: [1.0, 15.0, 2.0], inflate: 0.0, mirror: false }], children: &[] },
                    IafPartSpec { name: "membraneR4", pivot: [0.5, 0.2, -1.1], rot: [0.0873, 0.0, 0.0], boxes: &[IafBox { u: 54.0, v: 77.0, pos: [-0.5, -0.5, 0.0], size: [0.0, 30.0, 18.0], inflate: 0.0, mirror: false }], children: &[] }
                ] },
                IafPartSpec { name: "membraneR5", pivot: [0.5, 17.8, 2.0], rot: [2.5042, 0.0, 0.0], boxes: &[IafBox { u: 106.0, v: 73.0, pos: [-0.5, -0.5, 0.0], size: [0.0, 27.0, 18.0], inflate: 0.0, mirror: false }], children: &[] },
                IafPartSpec { name: "ClawR", pivot: [-0.1, 19.0, -0.1], rot: [3.1416, 0.6981, 1.5708], boxes: &[IafBox { u: 128.0, v: 44.0, pos: [-0.3, -0.8, -0.5], size: [2.0, 2.0, 1.0], inflate: 0.0, mirror: true }], children: &[
                    IafPartSpec { name: "ClawR2", pivot: [2.0, 0.0, 0.0], rot: [0.0, 0.0, 0.0], boxes: &[IafBox { u: 128.0, v: 52.0, pos: [-0.3, -0.8, -0.5], size: [2.0, 2.0, 1.0], inflate: 0.0, mirror: true }], children: &[
                        IafPartSpec { name: "ClawR3", pivot: [0.0, 0.0, 0.0], rot: [0.0, 0.0, 0.0], boxes: &[IafBox { u: 128.0, v: 61.0, pos: [-0.8, 0.7, -0.5], size: [2.0, 1.0, 1.0], inflate: 0.0, mirror: true }], children: &[] }
                    ] }
                ] }
            ] },
            IafPartSpec { name: "membraneR6", pivot: [0.57, -1.9, 2.5], rot: [-1.457, 0.0, 0.0], boxes: &[IafBox { u: 156.0, v: 82.0, pos: [-0.5, -8.8, 0.8], size: [0.0, 11.0, 13.0], inflate: 0.0, mirror: false }], children: &[] }
        ] }
    ] },
];
const ICE_DRAGON_TEX: [f32; 2] = [256.0, 128.0];

static LIGHTNING_DRAGON_SPEC: &[IafPartSpec] = &[
    IafPartSpec { name: "BodyUpper", pivot: [0.0, 11.6, -10.0], rot: [0.0911, 0.0, 0.0], boxes: &[IafBox { u: 67.0, v: 47.0, pos: [-3.0, -1.8, 0.0], size: [6.0, 7.0, 7.0], inflate: 0.0, mirror: false }], children: &[
        IafPartSpec { name: "BodyLower", pivot: [0.0, 0.0, 6.7], rot: [-0.0911, 0.0, 0.0], boxes: &[IafBox { u: 93.0, v: 47.0, pos: [-3.5, -1.5, 0.0], size: [7.0, 6.0, 7.0], inflate: 0.0, mirror: false }], children: &[
            IafPartSpec { name: "Tail1", pivot: [0.0, 0.8, 5.5], rot: [-0.0911, 0.0, 0.0], boxes: &[IafBox { u: 75.0, v: 35.0, pos: [-2.0, -2.0, 1.0], size: [4.0, 5.0, 6.0], inflate: 0.0, mirror: false }], children: &[
                IafPartSpec { name: "Tail2", pivot: [0.0, -0.1, 5.8], rot: [-0.1367, 0.0, 0.0], boxes: &[IafBox { u: 95.0, v: 33.0, pos: [-1.51, -1.6, 0.9], size: [3.0, 4.0, 8.0], inflate: 0.0, mirror: false }], children: &[
                    IafPartSpec { name: "Tail3", pivot: [0.0, -0.1, 7.7], rot: [0.0911, 0.0, 0.0], boxes: &[IafBox { u: 72.0, v: 21.0, pos: [-1.5, -1.3, 0.9], size: [3.0, 3.0, 9.0], inflate: 0.0, mirror: false }], children: &[
                        IafPartSpec { name: "Tail4", pivot: [0.0, 0.0, 8.6], rot: [0.0, 0.0, 0.0], boxes: &[IafBox { u: 94.0, v: 20.0, pos: [-1.0, -0.9, 1.0], size: [2.0, 2.0, 8.0], inflate: 0.0, mirror: false }], children: &[
                            IafPartSpec { name: "spike16", pivot: [0.0, -0.3, 3.8], rot: [1.1383, 0.0, 0.0], boxes: &[IafBox { u: 33.0, v: 33.0, pos: [-0.5, -0.5, -0.2], size: [1.0, 1.0, 3.0], inflate: 0.0, mirror: false }], children: &[] },
                            IafPartSpec { name: "spike17", pivot: [0.0, -0.5, 7.3], rot: [1.0928, 0.0, 0.0], boxes: &[IafBox { u: 33.0, v: 33.0, pos: [-0.5, -0.5, 0.0], size: [1.0, 1.0, 3.0], inflate: 0.0, mirror: false }], children: &[] },
                            IafPartSpec { name: "Tail5", pivot: [0.0, 0.0, 7.6], rot: [0.182, 0.0, 0.0], boxes: &[IafBox { u: 94.0, v: 9.0, pos: [-0.99, -0.9, 1.0], size: [2.0, 2.0, 8.0], inflate: 0.0, mirror: false }], children: &[
                                IafPartSpec { name: "Club", pivot: [0.0, -0.4, 7.5], rot: [0.0, 0.0, 0.0], boxes: &[IafBox { u: 42.0, v: 17.0, pos: [-2.0, -0.4, 1.0], size: [4.0, 2.0, 8.0], inflate: 0.0, mirror: false }], children: &[
                                    IafPartSpec { name: "spike19R", pivot: [-1.0, 0.0, 0.8], rot: [0.6433, -0.4887, 0.0], boxes: &[IafBox { u: 7.0, v: 34.0, pos: [-0.5, -0.5, 0.0], size: [1.0, 1.0, 7.0], inflate: 0.0, mirror: false }], children: &[] },
                                    IafPartSpec { name: "spike20R", pivot: [-1.3, 0.0, 5.0], rot: [0.6433, -0.4887, 0.0], boxes: &[IafBox { u: 7.0, v: 34.0, pos: [-0.5, -0.5, 0.0], size: [1.0, 1.0, 7.0], inflate: 0.0, mirror: false }], children: &[] },
                                    IafPartSpec { name: "spike21R", pivot: [-0.6, 0.4, 8.0], rot: [0.4164, -0.2618, 0.0], boxes: &[IafBox { u: 7.0, v: 34.0, pos: [-0.5, -0.5, 0.0], size: [1.0, 1.0, 7.0], inflate: 0.0, mirror: false }], children: &[] },
                                    IafPartSpec { name: "spike19L", pivot: [1.0, 0.0, 0.8], rot: [0.6433, 0.4887, 0.0], boxes: &[IafBox { u: 7.0, v: 34.0, pos: [-0.5, -0.5, 0.0], size: [1.0, 1.0, 7.0], inflate: 0.0, mirror: true }], children: &[] },
                                    IafPartSpec { name: "spike20L", pivot: [1.3, 0.0, 5.0], rot: [0.6433, 0.4887, 0.0], boxes: &[IafBox { u: 7.0, v: 34.0, pos: [-0.5, -0.5, 0.0], size: [1.0, 1.0, 7.0], inflate: 0.0, mirror: true }], children: &[] },
                                    IafPartSpec { name: "spike21L", pivot: [0.6, 0.4, 8.0], rot: [0.4164, 0.2618, 0.0], boxes: &[IafBox { u: 7.0, v: 34.0, pos: [-0.5, -0.5, 0.0], size: [1.0, 1.0, 7.0], inflate: 0.0, mirror: true }], children: &[] }
                                ] },
                                IafPartSpec { name: "spike18R", pivot: [-0.2, -0.2, 4.0], rot: [0.6374, -0.5411, 0.0], boxes: &[IafBox { u: 21.0, v: 33.0, pos: [-0.5, -0.5, -0.2], size: [1.0, 1.0, 4.0], inflate: 0.0, mirror: false }], children: &[] },
                                IafPartSpec { name: "spike18L", pivot: [0.2, -0.2, 4.0], rot: [0.6374, 0.5411, 0.0], boxes: &[IafBox { u: 21.0, v: 33.0, pos: [-0.5, -0.5, -0.2], size: [1.0, 1.0, 4.0], inflate: 0.0, mirror: true }], children: &[] }
                            ] }
                        ] },
                        IafPartSpec { name: "spike13", pivot: [0.0, -0.9, 2.0], rot: [1.0928, 0.0, 0.0], boxes: &[IafBox { u: 33.0, v: 33.0, pos: [-0.5, -0.5, 0.0], size: [1.0, 1.0, 3.0], inflate: 0.0, mirror: false }], children: &[] },
                        IafPartSpec { name: "spike14", pivot: [0.0, -0.8, 5.5], rot: [1.0928, 0.0, 0.0], boxes: &[IafBox { u: 33.0, v: 33.0, pos: [-0.5, -0.5, 0.0], size: [1.0, 1.0, 3.0], inflate: 0.0, mirror: false }], children: &[] },
                        IafPartSpec { name: "spike15", pivot: [0.0, -0.6, 8.9], rot: [1.2292, 0.0, 0.0], boxes: &[IafBox { u: 33.0, v: 33.0, pos: [-0.5, -0.5, -0.2], size: [1.0, 1.0, 3.0], inflate: 0.0, mirror: false }], children: &[] }
                    ] },
                    IafPartSpec { name: "spike11", pivot: [0.0, -1.2, 2.3], rot: [1.1839, 0.0, 0.0], boxes: &[IafBox { u: 33.0, v: 33.0, pos: [-0.5, -0.5, 0.0], size: [1.0, 1.0, 3.0], inflate: 0.0, mirror: false }], children: &[] },
                    IafPartSpec { name: "spike12", pivot: [0.0, -1.1, 5.8], rot: [1.1383, 0.0, 0.0], boxes: &[IafBox { u: 33.0, v: 33.0, pos: [-0.5, -0.5, 0.0], size: [1.0, 1.0, 3.0], inflate: 0.0, mirror: false }], children: &[] }
                ] },
                IafPartSpec { name: "spike10", pivot: [0.0, -1.6, 4.6], rot: [1.0472, 0.0, 0.0], boxes: &[IafBox { u: 33.0, v: 33.0, pos: [-0.5, -0.5, 0.0], size: [1.0, 1.0, 3.0], inflate: 0.0, mirror: false }], children: &[] }
            ] },
            IafPartSpec { name: "spike8", pivot: [0.0, -0.8, 2.8], rot: [1.0442, 0.0, 0.0], boxes: &[IafBox { u: 21.0, v: 33.0, pos: [-0.5, -0.5, 0.0], size: [1.0, 1.0, 4.0], inflate: 0.0, mirror: false }], children: &[] },
            IafPartSpec { name: "spike9", pivot: [0.0, -0.9, 6.5], rot: [1.0055, 0.0, 0.0], boxes: &[IafBox { u: 33.0, v: 33.0, pos: [-0.5, -0.5, 0.0], size: [1.0, 1.0, 3.0], inflate: 0.0, mirror: false }], children: &[] },
            IafPartSpec { name: "ThighR", pivot: [-3.7, 1.6, 6.0], rot: [-0.192, 0.0, 0.0], boxes: &[IafBox { u: 0.0, v: 23.0, pos: [-1.43, -0.5, -2.0], size: [3.0, 7.0, 4.0], inflate: 0.0, mirror: false }], children: &[
                IafPartSpec { name: "LegR", pivot: [0.0, 4.3, 1.9], rot: [-0.3316, 0.0, 0.0], boxes: &[IafBox { u: 15.0, v: 23.0, pos: [-1.0, -0.5, 0.0], size: [2.0, 7.0, 2.0], inflate: 0.0, mirror: false }], children: &[
                    IafPartSpec { name: "ToeR1", pivot: [1.0, 6.1, 1.0], rot: [0.4363, -0.1745, 0.0], boxes: &[IafBox { u: 2.0, v: 64.0, pos: [-0.5, -0.8, -3.1], size: [1.0, 2.0, 4.0], inflate: 0.0, mirror: false }], children: &[
                        IafPartSpec { name: "ToeR1_1", pivot: [0.0, 0.0, -2.45], rot: [0.1745, 0.0, 0.0], boxes: &[IafBox { u: 3.0, v: 73.0, pos: [-0.5, -0.8, -2.5], size: [1.0, 2.0, 2.0], inflate: 0.0, mirror: true }], children: &[] }
                    ] },
                    IafPartSpec { name: "ToeR2", pivot: [0.0, 5.9, 0.4], rot: [0.5236, 0.0, 0.0], boxes: &[IafBox { u: 2.0, v: 64.0, pos: [-0.5, -0.8, -3.1], size: [1.0, 2.0, 4.0], inflate: 0.0, mirror: false }], children: &[
                        IafPartSpec { name: "ToeR2_1", pivot: [0.0, 0.0, -2.45], rot: [0.1745, 0.0, 0.0], boxes: &[IafBox { u: 3.0, v: 73.0, pos: [-0.5, -0.8, -2.5], size: [1.0, 2.0, 2.0], inflate: 0.0, mirror: true }], children: &[] }
                    ] },
                    IafPartSpec { name: "ToeR3", pivot: [-1.0, 6.1, 1.0], rot: [0.4363, 0.1745, 0.0], boxes: &[IafBox { u: 2.0, v: 64.0, pos: [-0.5, -0.8, -3.1], size: [1.0, 2.0, 4.0], inflate: 0.0, mirror: false }], children: &[
                        IafPartSpec { name: "ToeR3_1", pivot: [0.0, 0.0, -2.45], rot: [0.1745, 0.0, 0.0], boxes: &[IafBox { u: 3.0, v: 73.0, pos: [-0.5, -0.8, -2.5], size: [1.0, 2.0, 2.0], inflate: 0.0, mirror: true }], children: &[] }
                    ] }
                ] }
            ] },
            IafPartSpec { name: "ThighL", pivot: [3.7, 1.6, 6.0], rot: [-0.192, 0.0, 0.0], boxes: &[IafBox { u: 0.0, v: 23.0, pos: [-1.43, -0.5, -2.0], size: [3.0, 7.0, 4.0], inflate: 0.0, mirror: true }], children: &[
                IafPartSpec { name: "LegL", pivot: [0.0, 4.3, 1.9], rot: [-0.3316, 0.0, 0.0], boxes: &[IafBox { u: 15.0, v: 23.0, pos: [-1.0, -0.5, 0.0], size: [2.0, 7.0, 2.0], inflate: 0.0, mirror: true }], children: &[
                    IafPartSpec { name: "ToeL3", pivot: [1.0, 6.1, 1.0], rot: [0.4363, -0.1745, 0.0], boxes: &[IafBox { u: 2.0, v: 64.0, pos: [-0.5, -0.8, -3.1], size: [1.0, 2.0, 4.0], inflate: 0.0, mirror: false }], children: &[
                        IafPartSpec { name: "ToeL3_1", pivot: [0.0, 0.0, -2.45], rot: [0.1745, 0.0, 0.0], boxes: &[IafBox { u: 3.0, v: 73.0, pos: [-0.5, -0.8, -2.5], size: [1.0, 2.0, 2.0], inflate: 0.0, mirror: false }], children: &[] }
                    ] },
                    IafPartSpec { name: "ToeL2", pivot: [0.0, 5.9, 0.4], rot: [0.5236, 0.0, 0.0], boxes: &[IafBox { u: 2.0, v: 64.0, pos: [-0.5, -0.8, -3.1], size: [1.0, 2.0, 4.0], inflate: 0.0, mirror: false }], children: &[
                        IafPartSpec { name: "ToeL2_1", pivot: [0.0, 0.0, -2.45], rot: [0.1745, 0.0, 0.0], boxes: &[IafBox { u: 3.0, v: 73.0, pos: [-0.5, -0.8, -2.5], size: [1.0, 2.0, 2.0], inflate: 0.0, mirror: false }], children: &[] }
                    ] },
                    IafPartSpec { name: "ToeL1", pivot: [-1.0, 6.1, 1.0], rot: [0.4363, 0.1745, 0.0], boxes: &[IafBox { u: 2.0, v: 64.0, pos: [-0.5, -0.8, -3.1], size: [1.0, 2.0, 4.0], inflate: 0.0, mirror: false }], children: &[
                        IafPartSpec { name: "ToeL1_1", pivot: [0.0, 0.0, -2.45], rot: [0.1745, 0.0, 0.0], boxes: &[IafBox { u: 3.0, v: 73.0, pos: [-0.5, -0.8, -2.5], size: [1.0, 2.0, 2.0], inflate: 0.0, mirror: false }], children: &[] }
                    ] }
                ] }
            ] }
        ] },
        IafPartSpec { name: "Neck1", pivot: [0.0, 0.5, 1.8], rot: [0.1396, 0.0, 0.0], boxes: &[IafBox { u: 55.0, v: 43.0, pos: [-2.5, -2.0, -5.0], size: [5.0, 6.0, 4.0], inflate: 0.0, mirror: false }], children: &[
            IafPartSpec { name: "Neck2", pivot: [0.0, 1.2, -4.7], rot: [-0.192, 0.0, 0.0], boxes: &[IafBox { u: 23.0, v: 39.0, pos: [-2.0, -2.7, -5.1], size: [4.0, 5.0, 7.0], inflate: 0.0, mirror: false }], children: &[
                IafPartSpec { name: "Neck3", pivot: [0.0, -0.8, -4.4], rot: [-0.384, 0.0, 0.0], boxes: &[IafBox { u: 24.0, v: 63.0, pos: [-1.5, -1.6, -7.1], size: [3.0, 4.0, 8.0], inflate: 0.0, mirror: false }], children: &[
                    IafPartSpec { name: "spike1", pivot: [0.0, -1.0, -4.4], rot: [1.1383, 0.0, 0.0], boxes: &[IafBox { u: 33.0, v: 33.0, pos: [-0.5, -0.5, 0.0], size: [1.0, 1.0, 3.0], inflate: 0.0, mirror: false }], children: &[] },
                    IafPartSpec { name: "spike2", pivot: [0.0, -1.1, -1.2], rot: [1.3659, 0.0, 0.0], boxes: &[IafBox { u: 33.0, v: 33.0, pos: [-0.5, -0.5, 0.0], size: [1.0, 1.0, 3.0], inflate: 0.0, mirror: false }], children: &[] },
                    IafPartSpec { name: "Head", pivot: [0.0, 0.1, -5.5], rot: [0.7285, 0.0, 0.0], boxes: &[IafBox { u: 5.0, v: 53.0, pos: [-2.0, -2.2, -5.0], size: [4.0, 4.0, 5.0], inflate: 0.0, mirror: false }], children: &[
                        IafPartSpec { name: "HeadFront", pivot: [0.0, -0.83, -4.4], rot: [0.0524, 0.0, 0.0], boxes: &[IafBox { u: 5.0, v: 43.0, pos: [-1.5, -1.5, -6.0], size: [3.0, 3.0, 6.0], inflate: 0.0, mirror: false }], children: &[
                            IafPartSpec { name: "Teeth1", pivot: [0.1, -0.8, -0.65], rot: [0.0, 0.0, 0.0785], boxes: &[IafBox { u: 6.0, v: 16.0, pos: [-1.52, 2.0, -5.02], size: [2.0, 1.0, 5.0], inflate: 0.0, mirror: false }], children: &[] },
                            IafPartSpec { name: "Teeth2", pivot: [-0.1, -0.8, -0.65], rot: [0.0, 0.0, -0.0785], boxes: &[IafBox { u: 6.0, v: 16.0, pos: [-0.48, 2.0, -5.02], size: [2.0, 1.0, 5.0], inflate: 0.0, mirror: true }], children: &[] }
                        ] },
                        IafPartSpec { name: "Jaw", pivot: [0.0, 1.1, -4.1], rot: [0.0456, 0.0, 0.0], boxes: &[IafBox { u: 33.0, v: 55.0, pos: [-1.5, -0.4, -6.1], size: [3.0, 1.0, 6.0], inflate: 0.0, mirror: false }], children: &[
                            IafPartSpec { name: "Teeth3", pivot: [-1.1, -0.1, -0.9], rot: [0.0, 0.0, -3.3161], boxes: &[IafBox { u: 7.0, v: 16.0, pos: [-0.5, 0.1, -5.3], size: [1.0, 1.0, 5.0], inflate: 0.0, mirror: true }], children: &[] },
                            IafPartSpec { name: "Teeth4", pivot: [1.1, -0.1, -0.9], rot: [0.0, 0.0, -2.9671], boxes: &[IafBox { u: 7.0, v: 16.0, pos: [-0.5, 0.0, -5.3], size: [1.0, 1.0, 5.0], inflate: 0.0, mirror: false }], children: &[] }
                        ] },
                        IafPartSpec { name: "HornR", pivot: [-1.1, -2.1, -4.6], rot: [0.3142, -0.2443, -0.3142], boxes: &[IafBox { u: 58.0, v: 33.0, pos: [-0.5, -0.5, 0.0], size: [1.0, 2.0, 5.0], inflate: 0.0, mirror: false }], children: &[
                            IafPartSpec { name: "HornR2", pivot: [-0.5, 0.6, 3.3], rot: [0.1396, -0.2793, 0.0], boxes: &[IafBox { u: 45.0, v: 35.0, pos: [0.01, -0.8, 0.0], size: [1.0, 1.0, 4.0], inflate: 0.0, mirror: false }], children: &[
                                IafPartSpec { name: "HornR3", pivot: [0.4, 0.01, 3.5], rot: [-0.1745, 0.4712, 0.0], boxes: &[IafBox { u: 54.0, v: 29.0, pos: [-0.51, -0.8, 0.0], size: [1.0, 1.0, 3.0], inflate: 0.0, mirror: false }], children: &[] }
                            ] }
                        ] },
                        IafPartSpec { name: "HornR7", pivot: [-1.3, -0.7, -2.8], rot: [-0.469, -0.3142, 0.0], boxes: &[IafBox { u: 36.0, v: 28.0, pos: [-0.5, 0.0, 0.0], size: [1.0, 1.0, 4.0], inflate: 0.0, mirror: false }], children: &[
                            IafPartSpec { name: "HornR8", pivot: [0.0, 0.8, 3.6], rot: [-0.1745, -0.3491, 0.0], boxes: &[IafBox { u: 47.0, v: 30.0, pos: [-0.47, -0.8, 0.0], size: [1.0, 1.0, 2.0], inflate: 0.0, mirror: true }], children: &[] }
                        ] },
                        IafPartSpec { name: "HornR4", pivot: [-1.4, -0.9, -3.6], rot: [-0.0873, -0.2382, -0.1367], boxes: &[IafBox { u: 59.0, v: 34.0, pos: [-0.5, -0.5, 0.0], size: [1.0, 1.0, 4.0], inflate: 0.0, mirror: false }], children: &[
                            IafPartSpec { name: "HornR5", pivot: [-0.5, 0.4, 2.3], rot: [0.1396, -0.1745, 0.0], boxes: &[IafBox { u: 46.0, v: 36.0, pos: [0.01, -0.8, 0.0], size: [1.0, 1.0, 3.0], inflate: 0.0, mirror: false }], children: &[
                                IafPartSpec { name: "HornR6", pivot: [0.5, 0.0, 2.5], rot: [-0.1745, -0.3491, 0.0], boxes: &[IafBox { u: 55.0, v: 30.0, pos: [-0.51, -0.8, 0.0], size: [1.0, 1.0, 2.0], inflate: 0.0, mirror: true }], children: &[] }
                            ] }
                        ] },
                        IafPartSpec { name: "HornL", pivot: [1.1, -2.0, -4.6], rot: [0.3142, 0.2443, 0.3142], boxes: &[IafBox { u: 58.0, v: 33.0, pos: [-0.5, -0.5, 0.0], size: [1.0, 2.0, 5.0], inflate: 0.0, mirror: true }], children: &[
                            IafPartSpec { name: "HornL2", pivot: [-0.5, 0.6, 3.3], rot: [0.1396, 0.2793, 0.0], boxes: &[IafBox { u: 45.0, v: 35.0, pos: [0.01, -0.8, 0.0], size: [1.0, 1.0, 4.0], inflate: 0.0, mirror: true }], children: &[
                                IafPartSpec { name: "HornL3", pivot: [0.6, -0.01, 3.5], rot: [-0.1745, -0.4712, 0.0], boxes: &[IafBox { u: 54.0, v: 29.0, pos: [-0.51, -0.8, 0.0], size: [1.0, 1.0, 3.0], inflate: 0.0, mirror: true }], children: &[] }
                            ] }
                        ] },
                        IafPartSpec { name: "HornL4", pivot: [1.4, -0.9, -3.6], rot: [-0.0873, 0.2382, 0.1367], boxes: &[IafBox { u: 59.0, v: 34.0, pos: [-0.5, -0.5, 0.0], size: [1.0, 1.0, 4.0], inflate: 0.0, mirror: false }], children: &[
                            IafPartSpec { name: "HornL5", pivot: [-0.5, 0.4, 2.3], rot: [0.1396, 0.1745, 0.0], boxes: &[IafBox { u: 46.0, v: 36.0, pos: [0.01, -0.8, 0.0], size: [1.0, 1.0, 3.0], inflate: 0.0, mirror: true }], children: &[
                                IafPartSpec { name: "HornL6", pivot: [0.5, 0.0, 2.5], rot: [-0.1745, 0.3491, 0.0], boxes: &[IafBox { u: 55.0, v: 30.0, pos: [-0.51, -0.8, 0.0], size: [1.0, 1.0, 2.0], inflate: 0.0, mirror: false }], children: &[] }
                            ] }
                        ] },
                        IafPartSpec { name: "HornL7", pivot: [1.3, -0.7, -2.8], rot: [-0.469, 0.3142, 0.0], boxes: &[IafBox { u: 36.0, v: 28.0, pos: [-0.5, 0.0, 0.0], size: [1.0, 1.0, 4.0], inflate: 0.0, mirror: true }], children: &[
                            IafPartSpec { name: "HornL8", pivot: [0.0, 0.8, 3.6], rot: [-0.1745, 0.3491, 0.0], boxes: &[IafBox { u: 47.0, v: 30.0, pos: [-0.47, -0.8, 0.0], size: [1.0, 1.0, 2.0], inflate: 0.0, mirror: false }], children: &[] }
                        ] }
                    ] }
                ] },
                IafPartSpec { name: "spike3", pivot: [0.0, -2.3, -2.4], rot: [1.1383, 0.0, 0.0], boxes: &[IafBox { u: 33.0, v: 33.0, pos: [-0.5, -0.5, 0.0], size: [1.0, 1.0, 3.0], inflate: 0.0, mirror: false }], children: &[] }
            ] },
            IafPartSpec { name: "spike4", pivot: [0.0, -1.6, -4.0], rot: [0.8378, 0.0, 0.0], boxes: &[IafBox { u: 33.0, v: 33.0, pos: [-0.5, -0.5, 0.0], size: [1.0, 1.0, 3.0], inflate: 0.0, mirror: false }], children: &[] }
        ] },
        IafPartSpec { name: "spike5", pivot: [0.0, -1.5, 1.0], rot: [1.0016, 0.0, 0.0], boxes: &[IafBox { u: 33.0, v: 33.0, pos: [-0.5, -0.5, 0.0], size: [1.0, 1.0, 3.0], inflate: 0.0, mirror: false }], children: &[] },
        IafPartSpec { name: "spike6", pivot: [0.0, -1.1, 3.5], rot: [1.0442, 0.0, 0.0], boxes: &[IafBox { u: 21.0, v: 33.0, pos: [-0.5, -0.5, 0.0], size: [1.0, 1.0, 4.0], inflate: 0.0, mirror: false }], children: &[] },
        IafPartSpec { name: "spike7", pivot: [0.0, -1.0, 6.5], rot: [1.0928, 0.0, 0.0], boxes: &[IafBox { u: 21.0, v: 33.0, pos: [-0.5, -0.5, 0.0], size: [1.0, 1.0, 4.0], inflate: 0.0, mirror: true }], children: &[] },
        IafPartSpec { name: "armL1", pivot: [3.7, -0.7, 3.0], rot: [0.1745, -0.0456, -1.5359], boxes: &[IafBox { u: 170.0, v: 31.0, pos: [-1.0, -1.5, -2.0], size: [2.0, 13.0, 4.0], inflate: 0.0, mirror: true }], children: &[
            IafPartSpec { name: "armL2", pivot: [-0.1, 11.3, -0.1], rot: [-0.7741, 0.0, 0.0], boxes: &[IafBox { u: 189.0, v: 27.0, pos: [-1.0, -1.5, -1.4], size: [2.0, 21.0, 3.0], inflate: 0.0, mirror: true }], children: &[
                IafPartSpec { name: "fingerL1_1", pivot: [-0.5, 19.3, -0.1], rot: [0.5918, 0.0, 0.0], boxes: &[IafBox { u: 145.0, v: 23.0, pos: [-0.5, -0.5, -1.0], size: [1.0, 18.0, 2.0], inflate: 0.0, mirror: true }], children: &[
                    IafPartSpec { name: "fingerL1_2", pivot: [0.0, 17.4, 0.1], rot: [0.1745, 0.0, 0.0], boxes: &[IafBox { u: 152.0, v: 23.0, pos: [-0.52, -0.5, -1.0], size: [1.0, 17.0, 2.0], inflate: 0.0, mirror: true }], children: &[] },
                    IafPartSpec { name: "membraneL1", pivot: [-0.5, 0.4, -0.5], rot: [0.0911, 0.0, 0.0], boxes: &[IafBox { u: 54.0, v: 73.0, pos: [-0.5, -1.0, 0.0], size: [1.0, 33.0, 18.0], inflate: 0.0, mirror: true }], children: &[] }
                ] },
                IafPartSpec { name: "fingerL2_1", pivot: [-0.3, 18.6, -0.1], rot: [1.1383, 0.0, 0.0], boxes: &[IafBox { u: 145.0, v: 23.0, pos: [-0.5, -0.5, -1.0], size: [1.0, 17.0, 2.0], inflate: 0.0, mirror: true }], children: &[
                    IafPartSpec { name: "fingerL2_2", pivot: [0.0, 16.4, 0.1], rot: [0.1745, 0.0, 0.0], boxes: &[IafBox { u: 160.0, v: 23.0, pos: [-0.52, -0.5, -1.0], size: [1.0, 16.0, 2.0], inflate: 0.0, mirror: true }], children: &[] },
                    IafPartSpec { name: "membraneL2", pivot: [-0.5, 0.4, -0.9], rot: [0.0911, 0.0, 0.0], boxes: &[IafBox { u: 54.0, v: 75.0, pos: [-0.5, -0.5, 0.0], size: [1.0, 32.0, 18.0], inflate: 0.0, mirror: true }], children: &[] }
                ] },
                IafPartSpec { name: "fingerL3_1", pivot: [-0.2, 18.3, -0.1], rot: [1.7301, 0.0, 0.0], boxes: &[IafBox { u: 145.0, v: 23.0, pos: [-0.5, -0.5, -1.0], size: [1.0, 16.0, 2.0], inflate: 0.0, mirror: true }], children: &[
                    IafPartSpec { name: "fingerL3_2", pivot: [0.0, 15.4, 0.1], rot: [0.1745, 0.0, 0.0], boxes: &[IafBox { u: 151.0, v: 52.0, pos: [-0.52, -0.5, -1.0], size: [1.0, 15.0, 2.0], inflate: 0.0, mirror: true }], children: &[] },
                    IafPartSpec { name: "membraneL3", pivot: [-0.5, 0.2, -1.1], rot: [0.0911, 0.0, 0.0], boxes: &[IafBox { u: 54.0, v: 77.0, pos: [-0.5, -0.5, 0.0], size: [1.0, 30.0, 18.0], inflate: 0.0, mirror: true }], children: &[] }
                ] },
                IafPartSpec { name: "fingerL4_1", pivot: [-0.1, 18.3, -0.1], rot: [2.322, 0.0, 0.0], boxes: &[IafBox { u: 145.0, v: 23.0, pos: [-0.5, -0.5, -1.0], size: [1.0, 16.0, 2.0], inflate: 0.0, mirror: true }], children: &[
                    IafPartSpec { name: "fingerL4_2", pivot: [0.0, 15.4, 0.1], rot: [0.1745, 0.0, 0.0], boxes: &[IafBox { u: 151.0, v: 52.0, pos: [-0.52, -0.5, -1.0], size: [1.0, 15.0, 2.0], inflate: 0.0, mirror: true }], children: &[] },
                    IafPartSpec { name: "membraneL4", pivot: [-0.5, 0.2, -1.1], rot: [0.0873, 0.0, 0.0], boxes: &[IafBox { u: 54.0, v: 77.0, pos: [-0.5, -0.5, 0.0], size: [1.0, 30.0, 18.0], inflate: 0.0, mirror: true }], children: &[] }
                ] },
                IafPartSpec { name: "membraneL5", pivot: [-0.5, 17.8, 2.0], rot: [2.5042, 0.0, 0.0], boxes: &[IafBox { u: 106.0, v: 73.0, pos: [-0.5, -0.5, 0.0], size: [1.0, 27.0, 18.0], inflate: 0.0, mirror: true }], children: &[] },
                IafPartSpec { name: "ClawL", pivot: [0.1, 19.0, -1.1], rot: [0.0, 0.6981, 1.5708], boxes: &[IafBox { u: 128.0, v: 44.0, pos: [-0.3, -0.8, -0.5], size: [2.0, 2.0, 1.0], inflate: 0.0, mirror: true }], children: &[
                    IafPartSpec { name: "ClawL2", pivot: [2.0, 0.0, 0.0], rot: [0.0, 0.0, 0.0], boxes: &[IafBox { u: 128.0, v: 52.0, pos: [-0.3, -0.8, -0.5], size: [2.0, 2.0, 1.0], inflate: 0.0, mirror: true }], children: &[
                        IafPartSpec { name: "ClawL3", pivot: [0.0, 0.0, 0.0], rot: [0.0, 0.0, 0.0], boxes: &[IafBox { u: 128.0, v: 61.0, pos: [-0.8, 0.7, -0.5], size: [2.0, 1.0, 1.0], inflate: 0.0, mirror: true }], children: &[] }
                    ] }
                ] }
            ] },
            IafPartSpec { name: "membraneL6", pivot: [-0.57, -1.9, 2.5], rot: [-1.457, 0.0, 0.0], boxes: &[IafBox { u: 153.0, v: 78.0, pos: [-0.5, -8.8, 0.8], size: [1.0, 13.0, 17.0], inflate: 0.0, mirror: true }], children: &[] }
        ] },
        IafPartSpec { name: "armL1_1", pivot: [-3.7, -0.7, 3.0], rot: [0.1745, 0.0456, 1.5359], boxes: &[IafBox { u: 170.0, v: 31.0, pos: [-1.0, -1.5, -2.0], size: [2.0, 13.0, 4.0], inflate: 0.0, mirror: false }], children: &[
            IafPartSpec { name: "armL2_1", pivot: [0.1, 11.3, -0.1], rot: [-0.7741, 0.0, 0.0], boxes: &[IafBox { u: 189.0, v: 27.0, pos: [-1.0, -1.5, -1.4], size: [2.0, 21.0, 3.0], inflate: 0.0, mirror: false }], children: &[
                IafPartSpec { name: "fingerL1_1_1", pivot: [0.5, 19.3, -0.1], rot: [0.5918, 0.0, 0.0], boxes: &[IafBox { u: 145.0, v: 23.0, pos: [-0.5, -0.5, -1.0], size: [1.0, 18.0, 2.0], inflate: 0.0, mirror: false }], children: &[
                    IafPartSpec { name: "fingerL1_2_1", pivot: [0.0, 17.4, 0.1], rot: [0.1745, 0.0, 0.0], boxes: &[IafBox { u: 152.0, v: 23.0, pos: [-0.5, -0.5, -1.0], size: [1.0, 17.0, 2.0], inflate: 0.0, mirror: false }], children: &[] },
                    IafPartSpec { name: "membraneL1_1", pivot: [0.5, 0.4, -0.5], rot: [0.0911, 0.0, 0.0], boxes: &[IafBox { u: 54.0, v: 73.0, pos: [-0.5, -1.0, 0.0], size: [1.0, 33.0, 18.0], inflate: 0.0, mirror: false }], children: &[] }
                ] },
                IafPartSpec { name: "fingerL2_1_1", pivot: [0.3, 18.6, -0.1], rot: [1.1383, 0.0, 0.0], boxes: &[IafBox { u: 145.0, v: 23.0, pos: [-0.5, -0.5, -1.0], size: [1.0, 17.0, 2.0], inflate: 0.0, mirror: false }], children: &[
                    IafPartSpec { name: "fingerL2_2_1", pivot: [0.0, 16.4, 0.1], rot: [0.1745, 0.0, 0.0], boxes: &[IafBox { u: 160.0, v: 23.0, pos: [-0.48, -0.5, -1.0], size: [1.0, 16.0, 2.0], inflate: 0.0, mirror: false }], children: &[] },
                    IafPartSpec { name: "membraneL2_1", pivot: [0.5, 0.4, -0.9], rot: [0.0911, 0.0, 0.0], boxes: &[IafBox { u: 54.0, v: 75.0, pos: [-0.5, -0.5, 0.0], size: [1.0, 32.0, 18.0], inflate: 0.0, mirror: false }], children: &[] }
                ] },
                IafPartSpec { name: "fingerL3_1_1", pivot: [0.2, 18.3, -0.1], rot: [1.7301, 0.0, 0.0], boxes: &[IafBox { u: 145.0, v: 23.0, pos: [-0.5, -0.5, -1.0], size: [1.0, 16.0, 2.0], inflate: 0.0, mirror: false }], children: &[
                    IafPartSpec { name: "fingerL3_2_1", pivot: [0.0, 15.4, 0.1], rot: [0.1745, 0.0, 0.0], boxes: &[IafBox { u: 151.0, v: 52.0, pos: [-0.48, -0.5, -1.0], size: [1.0, 15.0, 2.0], inflate: 0.0, mirror: false }], children: &[] },
                    IafPartSpec { name: "membraneL3_1", pivot: [0.5, 0.2, -1.1], rot: [0.0911, 0.0, 0.0], boxes: &[IafBox { u: 54.0, v: 77.0, pos: [-0.5, -0.5, 0.0], size: [1.0, 30.0, 18.0], inflate: 0.0, mirror: false }], children: &[] }
                ] },
                IafPartSpec { name: "fingerL4_1_1", pivot: [0.1, 18.3, -0.1], rot: [2.322, 0.0, 0.0], boxes: &[IafBox { u: 145.0, v: 23.0, pos: [-0.5, -0.5, -1.0], size: [1.0, 16.0, 2.0], inflate: 0.0, mirror: false }], children: &[
                    IafPartSpec { name: "fingerL4_2_1", pivot: [0.0, 15.4, 0.1], rot: [0.1745, 0.0, 0.0], boxes: &[IafBox { u: 151.0, v: 52.0, pos: [-0.48, -0.5, -1.0], size: [1.0, 15.0, 2.0], inflate: 0.0, mirror: false }], children: &[] },
                    IafPartSpec { name: "membraneL4_1", pivot: [0.5, 0.2, -1.1], rot: [0.0873, 0.0, 0.0], boxes: &[IafBox { u: 54.0, v: 77.0, pos: [-0.5, -0.5, 0.0], size: [1.0, 30.0, 18.0], inflate: 0.0, mirror: false }], children: &[] }
                ] },
                IafPartSpec { name: "membraneL5_1", pivot: [0.5, 17.8, 2.0], rot: [2.5042, 0.0, 0.0], boxes: &[IafBox { u: 106.0, v: 73.0, pos: [-0.5, -0.5, 0.0], size: [1.0, 27.0, 18.0], inflate: 0.0, mirror: false }], children: &[] },
                IafPartSpec { name: "ClawL_1", pivot: [-0.1, 19.0, -1.1], rot: [3.1416, 0.6981, 1.5708], boxes: &[IafBox { u: 128.0, v: 44.0, pos: [-0.3, -0.8, -0.5], size: [2.0, 2.0, 1.0], inflate: 0.0, mirror: true }], children: &[
                    IafPartSpec { name: "ClawL2_1", pivot: [2.0, 0.0, 0.0], rot: [0.0, 0.0, 0.0], boxes: &[IafBox { u: 128.0, v: 52.0, pos: [-0.3, -0.8, -0.5], size: [2.0, 2.0, 1.0], inflate: 0.0, mirror: true }], children: &[
                        IafPartSpec { name: "ClawL3_1", pivot: [0.0, 0.0, 0.0], rot: [0.0, 0.0, 0.0], boxes: &[IafBox { u: 128.0, v: 61.0, pos: [-0.8, 0.7, -0.5], size: [2.0, 1.0, 1.0], inflate: 0.0, mirror: true }], children: &[] }
                    ] }
                ] }
            ] },
            IafPartSpec { name: "membraneL6_1", pivot: [0.57, -1.9, 2.5], rot: [-1.457, 0.0, 0.0], boxes: &[IafBox { u: 153.0, v: 78.0, pos: [-0.5, -8.8, 0.8], size: [1.0, 13.0, 17.0], inflate: 0.0, mirror: false }], children: &[] }
        ] }
    ] },
];
const LIGHTNING_DRAGON_TEX: [f32; 2] = [256.0, 128.0];

static MOB_SKULL_MESH_SPEC: &[IafPartSpec] = &[
    IafPartSpec { name: "head", pivot: [0.0, 20.0, 0.0], rot: [0.0, 0.0, 0.0], boxes: &[IafBox { u: 0.0, v: 0.0, pos: [-4.0, -4.0, -5.0], size: [8.0, 7.0, 10.0], inflate: 0.0, mirror: false }], children: &[] },
];
const MOB_SKULL_MESH_TEX: [f32; 2] = [64.0, 64.0];

static MYRMEX_LARVA_SPEC: &[IafPartSpec] = &[
    IafPartSpec { name: "Body2", pivot: [0.0, 19.0, -6.0], rot: [-0.0456, 0.0, 0.0], boxes: &[IafBox { u: 70.0, v: 53.0, pos: [-3.0, -2.7, -0.1], size: [6.0, 7.0, 4.0], inflate: 0.0, mirror: false }], children: &[
        IafPartSpec { name: "Body3", pivot: [0.0, 0.2, 4.1], rot: [0.0, 0.0, 0.0], boxes: &[IafBox { u: 36.0, v: 73.0, pos: [-4.5, -3.4, -1.4], size: [9.0, 9.0, 9.0], inflate: 0.0, mirror: false }], children: &[
            IafPartSpec { name: "Body4", pivot: [0.0, -0.4, 7.3], rot: [0.0456, 0.0, 0.0], boxes: &[IafBox { u: 58.0, v: 35.0, pos: [-3.0, -2.7, -1.5], size: [6.0, 7.0, 4.0], inflate: 0.0, mirror: false }], children: &[
                IafPartSpec { name: "Body5", pivot: [0.0, -0.4, 4.2], rot: [-0.0456, 0.0, 0.0], boxes: &[IafBox { u: 82.0, v: 35.0, pos: [-3.5, -2.5, -2.1], size: [7.0, 8.0, 6.0], inflate: 0.0, mirror: false }], children: &[
                    IafPartSpec { name: "Body4_1", pivot: [0.0, 0.6, 3.3], rot: [0.0456, 0.0, 0.0], boxes: &[IafBox { u: 58.0, v: 35.0, pos: [-3.0, -2.7, -1.5], size: [6.0, 7.0, 4.0], inflate: 0.0, mirror: false }], children: &[
                        IafPartSpec { name: "Body5_1", pivot: [0.0, -0.4, 4.2], rot: [-0.0456, 0.0, 0.0], boxes: &[IafBox { u: 82.0, v: 35.0, pos: [-3.5, -2.5, -2.1], size: [7.0, 8.0, 6.0], inflate: 0.0, mirror: false }], children: &[
                            IafPartSpec { name: "Body4_2", pivot: [0.0, 0.8, 4.3], rot: [-0.4554, 0.0, 0.0], boxes: &[IafBox { u: 58.0, v: 35.0, pos: [-3.0, -2.7, -1.5], size: [6.0, 7.0, 4.0], inflate: 0.0, mirror: false }], children: &[] }
                        ] }
                    ] }
                ] }
            ] }
        ] },
        IafPartSpec { name: "Body1", pivot: [0.0, -0.7, -1.0], rot: [0.0456, 0.0, 0.0], boxes: &[IafBox { u: 34.0, v: 47.0, pos: [-3.5, -2.1, -6.3], size: [7.0, 8.0, 9.0], inflate: 0.0, mirror: false }], children: &[
            IafPartSpec { name: "Neck1", pivot: [0.0, 2.0, -5.0], rot: [-1.6846, 0.0, 0.0], boxes: &[IafBox { u: 32.0, v: 22.0, pos: [-2.5, -2.0, -3.5], size: [5.0, 5.0, 4.0], inflate: 0.0, mirror: false }], children: &[
                IafPartSpec { name: "HeadBase", pivot: [0.0, 1.2, -3.3], rot: [2.5953, 0.0, 0.0], boxes: &[IafBox { u: 2.0, v: 2.0, pos: [-4.0, -2.51, -8.1], size: [8.0, 6.0, 8.0], inflate: 0.0, mirror: false }], children: &[] }
            ] }
        ] }
    ] },
];
const MYRMEX_LARVA_TEX: [f32; 2] = [128.0, 128.0];

static MYRMEX_PUPA_SPEC: &[IafPartSpec] = &[
    IafPartSpec { name: "Body2", pivot: [0.0, 16.0, -6.0], rot: [-0.0456, 0.0, 0.0], boxes: &[IafBox { u: 70.0, v: 53.0, pos: [-3.0, -2.7, -0.1], size: [6.0, 7.0, 4.0], inflate: 0.0, mirror: false }], children: &[
        IafPartSpec { name: "Body3", pivot: [0.0, 0.2, 4.1], rot: [0.0, 0.0, 0.0], boxes: &[IafBox { u: 36.0, v: 73.0, pos: [-4.5, -3.4, -1.4], size: [9.0, 9.0, 9.0], inflate: 0.0, mirror: false }], children: &[
            IafPartSpec { name: "legTopR3_1", pivot: [3.3, 1.0, 1.6], rot: [0.0, -0.8727, -0.2618], boxes: &[IafBox { u: 0.0, v: 54.0, pos: [-1.0, 0.0, -1.5], size: [2.0, 7.0, 3.0], inflate: 0.0, mirror: false }], children: &[
                IafPartSpec { name: "legMidR3_1", pivot: [0.0, 6.4, 0.1], rot: [0.0, 0.0, -2.618], boxes: &[IafBox { u: 11.0, v: 50.0, pos: [-1.5, 0.0, -1.0], size: [3.0, 12.0, 2.0], inflate: 0.0, mirror: true }], children: &[
                    IafPartSpec { name: "legBottomR3_1", pivot: [0.0, 10.4, 0.0], rot: [0.0, 0.0, 2.618], boxes: &[IafBox { u: 22.0, v: 51.0, pos: [-1.01, 0.0, -0.9], size: [2.0, 13.0, 2.0], inflate: 0.0, mirror: true }], children: &[] }
                ] }
            ] },
            IafPartSpec { name: "legTopR3", pivot: [-3.3, 1.0, 1.6], rot: [0.0, 0.8727, 0.2618], boxes: &[IafBox { u: 0.0, v: 54.0, pos: [-1.0, 0.0, -1.5], size: [2.0, 7.0, 3.0], inflate: 0.0, mirror: true }], children: &[
                IafPartSpec { name: "legMidR3", pivot: [0.0, 6.4, 0.1], rot: [0.0, 0.0, 2.618], boxes: &[IafBox { u: 11.0, v: 50.0, pos: [-1.5, 0.0, -1.0], size: [3.0, 12.0, 2.0], inflate: 0.0, mirror: false }], children: &[
                    IafPartSpec { name: "legBottomR3", pivot: [0.0, 10.4, 0.0], rot: [0.0, 0.0, -2.618], boxes: &[IafBox { u: 22.0, v: 51.0, pos: [-1.01, 0.0, -0.9], size: [2.0, 13.0, 2.0], inflate: 0.0, mirror: false }], children: &[] }
                ] }
            ] },
            IafPartSpec { name: "Body4", pivot: [0.0, -0.4, 7.3], rot: [-0.0911, 0.0, 0.0], boxes: &[IafBox { u: 58.0, v: 35.0, pos: [-3.0, -2.7, -1.5], size: [6.0, 7.0, 4.0], inflate: 0.0, mirror: false }], children: &[
                IafPartSpec { name: "Body5", pivot: [0.0, -0.4, 4.2], rot: [-0.0456, 0.0, 0.0], boxes: &[IafBox { u: 82.0, v: 35.0, pos: [-3.5, -2.5, -2.1], size: [7.0, 8.0, 6.0], inflate: 0.0, mirror: false }], children: &[
                    IafPartSpec { name: "Tail1", pivot: [0.0, -0.4, 1.2], rot: [0.0456, 0.0, 0.0], boxes: &[IafBox { u: 80.0, v: 51.0, pos: [-5.5, -3.2, -0.1], size: [11.0, 11.0, 13.0], inflate: 0.0, mirror: false }], children: &[
                        IafPartSpec { name: "Tail2", pivot: [0.0, 0.6, 12.0], rot: [-0.4098, 0.0, 0.0], boxes: &[IafBox { u: 60.0, v: 17.0, pos: [-4.0, -2.7, -0.1], size: [8.0, 8.0, 6.0], inflate: 0.0, mirror: false }], children: &[
                            IafPartSpec { name: "Stinger", pivot: [0.0, 0.6, 6.0], rot: [0.6374, 0.0, 0.0], boxes: &[IafBox { u: 60.0, v: 0.0, pos: [-1.0, -2.7, -1.7], size: [2.0, 8.0, 2.0], inflate: 0.0, mirror: false }], children: &[] }
                        ] }
                    ] }
                ] }
            ] }
        ] },
        IafPartSpec { name: "legTopR2", pivot: [3.3, 1.0, 1.6], rot: [0.0, 0.0, -0.2618], boxes: &[IafBox { u: 0.0, v: 54.0, pos: [-1.0, 0.0, -1.5], size: [2.0, 7.0, 3.0], inflate: 0.0, mirror: false }], children: &[
            IafPartSpec { name: "legMidR2", pivot: [0.0, 6.4, 0.1], rot: [0.0, 0.0, -2.6215], boxes: &[IafBox { u: 11.0, v: 50.0, pos: [-1.5, 0.0, -1.0], size: [3.0, 12.0, 2.0], inflate: 0.0, mirror: true }], children: &[
                IafPartSpec { name: "legBottomR2", pivot: [0.0, 10.4, 0.0], rot: [0.0, 0.0, 2.618], boxes: &[IafBox { u: 22.0, v: 51.0, pos: [-1.01, 0.0, -0.9], size: [2.0, 13.0, 2.0], inflate: 0.0, mirror: true }], children: &[] }
            ] }
        ] },
        IafPartSpec { name: "Body1", pivot: [0.0, -0.7, -1.0], rot: [0.0456, 0.0, 0.0], boxes: &[IafBox { u: 34.0, v: 47.0, pos: [-3.5, -2.1, -6.3], size: [7.0, 8.0, 9.0], inflate: 0.0, mirror: false }], children: &[
            IafPartSpec { name: "Neck1", pivot: [0.0, 2.0, -5.0], rot: [-1.6846, 0.0, 0.0], boxes: &[IafBox { u: 32.0, v: 22.0, pos: [-2.5, -2.0, -3.5], size: [5.0, 5.0, 4.0], inflate: 0.0, mirror: false }], children: &[
                IafPartSpec { name: "HeadBase", pivot: [0.0, 1.9, -4.4], rot: [2.7773, 0.0, 0.0], boxes: &[IafBox { u: 0.0, v: 0.0, pos: [-4.0, -2.51, -10.1], size: [8.0, 6.0, 10.0], inflate: 0.0, mirror: false }], children: &[
                    IafPartSpec { name: "MandibleR", pivot: [-3.4, 3.7, -7.7], rot: [0.1367, -0.7285, 0.0], boxes: &[IafBox { u: 0.0, v: 25.0, pos: [-2.0, -2.51, -5.1], size: [4.0, 2.0, 6.0], inflate: 0.0, mirror: true }], children: &[] },
                    IafPartSpec { name: "EyeL", pivot: [4.0, -0.3, -3.5], rot: [0.2269, -0.0873, 1.5708], boxes: &[IafBox { u: 40.0, v: 0.0, pos: [-1.5, -1.0, -3.0], size: [3.0, 2.0, 6.0], inflate: 0.0, mirror: false }], children: &[] },
                    IafPartSpec { name: "EyeR", pivot: [-4.0, -0.3, -3.5], rot: [0.2269, 0.0873, -1.5708], boxes: &[IafBox { u: 40.0, v: 0.0, pos: [-1.5, -1.0, -3.0], size: [3.0, 2.0, 6.0], inflate: 0.0, mirror: true }], children: &[] },
                    IafPartSpec { name: "MandibleL", pivot: [3.4, 3.7, -7.7], rot: [0.1745, 0.7741, 0.0], boxes: &[IafBox { u: 0.0, v: 25.0, pos: [-2.0, -2.51, -5.1], size: [4.0, 2.0, 6.0], inflate: 0.0, mirror: false }], children: &[] }
                ] }
            ] },
            IafPartSpec { name: "legTopR1_1", pivot: [3.3, 1.0, -1.4], rot: [0.0, 0.8727, -0.2618], boxes: &[IafBox { u: 0.0, v: 54.0, pos: [-1.0, 0.0, -1.5], size: [2.0, 7.0, 3.0], inflate: 0.0, mirror: false }], children: &[
                IafPartSpec { name: "legMidR1_1", pivot: [0.0, 6.4, 0.1], rot: [0.0, 0.0, -2.618], boxes: &[IafBox { u: 11.0, v: 50.0, pos: [-1.5, 0.0, -1.0], size: [3.0, 12.0, 2.0], inflate: 0.0, mirror: true }], children: &[
                    IafPartSpec { name: "legBottomR1_1", pivot: [0.0, 10.4, 0.0], rot: [0.0, 0.0, 2.618], boxes: &[IafBox { u: 22.0, v: 51.0, pos: [-1.01, 0.0, -0.9], size: [2.0, 13.0, 2.0], inflate: 0.0, mirror: true }], children: &[] }
                ] }
            ] },
            IafPartSpec { name: "legTopR1", pivot: [-3.3, 1.0, -1.4], rot: [0.0, -0.8727, 0.2618], boxes: &[IafBox { u: 0.0, v: 54.0, pos: [-1.0, 0.0, -1.5], size: [2.0, 7.0, 3.0], inflate: 0.0, mirror: true }], children: &[
                IafPartSpec { name: "legMidR1", pivot: [0.0, 6.4, 0.1], rot: [0.0, 0.0, 2.618], boxes: &[IafBox { u: 11.0, v: 50.0, pos: [-1.5, 0.0, -1.0], size: [3.0, 12.0, 2.0], inflate: 0.0, mirror: false }], children: &[
                    IafPartSpec { name: "legBottomR1", pivot: [0.0, 10.4, 0.0], rot: [0.0, 0.0, -2.618], boxes: &[IafBox { u: 22.0, v: 51.0, pos: [-1.01, 0.0, -0.9], size: [2.0, 13.0, 2.0], inflate: 0.0, mirror: false }], children: &[] }
                ] }
            ] }
        ] },
        IafPartSpec { name: "legTopR2_1", pivot: [-3.3, 1.0, 1.6], rot: [0.0, 0.0, 0.2618], boxes: &[IafBox { u: 0.0, v: 54.0, pos: [-1.0, 0.0, -1.5], size: [2.0, 7.0, 3.0], inflate: 0.0, mirror: true }], children: &[
            IafPartSpec { name: "legMidR2_1", pivot: [0.0, 6.4, 0.1], rot: [0.0, 0.0, 2.618], boxes: &[IafBox { u: 11.0, v: 50.0, pos: [-1.5, 0.0, -1.0], size: [3.0, 12.0, 2.0], inflate: 0.0, mirror: false }], children: &[
                IafPartSpec { name: "legBottomR2_1", pivot: [0.0, 10.4, 0.0], rot: [0.0, 0.0, -2.618], boxes: &[IafBox { u: 22.0, v: 51.0, pos: [-1.01, 0.0, -0.9], size: [2.0, 13.0, 2.0], inflate: 0.0, mirror: false }], children: &[] }
            ] }
        ] }
    ] },
];
const MYRMEX_PUPA_TEX: [f32; 2] = [128.0, 128.0];

static MYRMEX_QUEEN_SPEC: &[IafPartSpec] = &[
    IafPartSpec { name: "Body2", pivot: [0.0, 10.0, -6.0], rot: [-0.0456, 0.0, 0.0], boxes: &[IafBox { u: 70.0, v: 53.0, pos: [-3.0, -2.7, -0.1], size: [6.0, 7.0, 4.0], inflate: 0.0, mirror: false }], children: &[
        IafPartSpec { name: "Body1", pivot: [0.0, -0.7, -1.0], rot: [0.0456, 0.0, 0.0], boxes: &[IafBox { u: 34.0, v: 47.0, pos: [-3.5, -2.1, -6.3], size: [7.0, 8.0, 9.0], inflate: 0.0, mirror: false }], children: &[
            IafPartSpec { name: "Neck1", pivot: [0.0, 0.0, -6.0], rot: [-0.2731, 0.0, 0.0], boxes: &[IafBox { u: 32.0, v: 22.0, pos: [-2.5, -2.0, -3.5], size: [5.0, 5.0, 4.0], inflate: 0.0, mirror: false }], children: &[
                IafPartSpec { name: "HeadBase", pivot: [0.0, -0.1, -2.4], rot: [0.6374, 0.0, 0.0], boxes: &[IafBox { u: 0.0, v: 0.0, pos: [-4.0, -2.51, -10.1], size: [8.0, 6.0, 10.0], inflate: 0.0, mirror: false }], children: &[
                    IafPartSpec { name: "MandibleL", pivot: [3.4, 3.7, -7.7], rot: [0.1745, 0.182, 0.0], boxes: &[IafBox { u: 0.0, v: 25.0, pos: [-2.0, -2.51, -5.1], size: [4.0, 2.0, 6.0], inflate: 0.0, mirror: false }], children: &[] },
                    IafPartSpec { name: "EyeL", pivot: [4.0, -0.3, -3.5], rot: [0.2269, -0.0873, 1.5708], boxes: &[IafBox { u: 40.0, v: 0.0, pos: [-1.5, -1.0, -3.0], size: [3.0, 2.0, 6.0], inflate: 0.0, mirror: false }], children: &[] },
                    IafPartSpec { name: "crestbase", pivot: [0.0, -2.9, 1.0], rot: [0.4554, 0.0, 0.0], boxes: &[IafBox { u: 0.0, v: 100.0, pos: [-3.5, -2.51, -6.1], size: [7.0, 2.0, 6.0], inflate: 0.0, mirror: false }], children: &[
                        IafPartSpec { name: "crest1", pivot: [-1.2, -0.1, -1.0], rot: [0.4098, -0.1745, -0.2793], boxes: &[IafBox { u: 0.0, v: 88.0, pos: [-1.5, -2.51, -0.1], size: [3.0, 1.0, 6.0], inflate: 0.0, mirror: true }], children: &[] },
                        IafPartSpec { name: "crest2", pivot: [1.2, -0.1, -1.0], rot: [0.4098, 0.1745, 0.2793], boxes: &[IafBox { u: 0.0, v: 88.0, pos: [-1.5, -2.51, -0.1], size: [3.0, 1.0, 6.0], inflate: 0.0, mirror: false }], children: &[] }
                    ] },
                    IafPartSpec { name: "EyeR", pivot: [-4.0, -0.3, -3.5], rot: [0.2269, 0.0873, -1.5708], boxes: &[IafBox { u: 40.0, v: 0.0, pos: [-1.5, -1.0, -3.0], size: [3.0, 2.0, 6.0], inflate: 0.0, mirror: true }], children: &[] },
                    IafPartSpec { name: "MandibleR", pivot: [-3.4, 3.7, -7.7], rot: [0.1745, -0.182, 0.0], boxes: &[IafBox { u: 0.0, v: 25.0, pos: [-2.0, -2.51, -5.1], size: [4.0, 2.0, 6.0], inflate: 0.0, mirror: true }], children: &[] }
                ] }
            ] },
            IafPartSpec { name: "legTopR1_1", pivot: [3.3, 1.0, -1.4], rot: [-0.5009, 0.2276, -0.6981], boxes: &[IafBox { u: 0.0, v: 54.0, pos: [-1.0, 0.0, -1.5], size: [2.0, 7.0, 3.0], inflate: 0.0, mirror: false }], children: &[
                IafPartSpec { name: "legMidR1_1", pivot: [0.0, 6.4, 0.1], rot: [0.0, 0.0, -1.1383], boxes: &[IafBox { u: 11.0, v: 50.0, pos: [-1.5, 0.0, -1.0], size: [3.0, 12.0, 2.0], inflate: 0.0, mirror: true }], children: &[
                    IafPartSpec { name: "legBottomR1_1", pivot: [0.0, 10.4, 0.0], rot: [0.0, 0.0, 1.3203], boxes: &[IafBox { u: 22.0, v: 51.0, pos: [-1.01, 0.0, -0.9], size: [2.0, 13.0, 2.0], inflate: 0.0, mirror: true }], children: &[] }
                ] }
            ] },
            IafPartSpec { name: "legTopR1", pivot: [-3.3, 1.0, -1.4], rot: [-0.5009, -0.2276, 0.6981], boxes: &[IafBox { u: 0.0, v: 54.0, pos: [-1.0, 0.0, -1.5], size: [2.0, 7.0, 3.0], inflate: 0.0, mirror: true }], children: &[
                IafPartSpec { name: "legMidR1", pivot: [0.0, 6.4, 0.1], rot: [0.0, 0.0, 1.1383], boxes: &[IafBox { u: 11.0, v: 50.0, pos: [-1.5, 0.0, -1.0], size: [3.0, 12.0, 2.0], inflate: 0.0, mirror: false }], children: &[
                    IafPartSpec { name: "legBottomR1", pivot: [0.0, 10.4, 0.0], rot: [0.0, 0.0, -1.3203], boxes: &[IafBox { u: 22.0, v: 51.0, pos: [-1.01, 0.0, -0.9], size: [2.0, 13.0, 2.0], inflate: 0.0, mirror: false }], children: &[] }
                ] }
            ] }
        ] },
        IafPartSpec { name: "legTopR2_1", pivot: [-3.3, 1.0, 1.6], rot: [0.0, 0.0, 0.6981], boxes: &[IafBox { u: 0.0, v: 54.0, pos: [-1.0, 0.0, -1.5], size: [2.0, 7.0, 3.0], inflate: 0.0, mirror: true }], children: &[
            IafPartSpec { name: "legMidR2_1", pivot: [0.0, 6.4, 0.1], rot: [0.0, 0.0, 1.1383], boxes: &[IafBox { u: 11.0, v: 50.0, pos: [-1.5, 0.0, -1.0], size: [3.0, 12.0, 2.0], inflate: 0.0, mirror: false }], children: &[
                IafPartSpec { name: "legBottomR2_1", pivot: [0.0, 10.4, 0.0], rot: [0.0, 0.0, -1.3203], boxes: &[IafBox { u: 22.0, v: 51.0, pos: [-1.01, 0.0, -0.9], size: [2.0, 13.0, 2.0], inflate: 0.0, mirror: false }], children: &[] }
            ] }
        ] },
        IafPartSpec { name: "legTopR2", pivot: [3.3, 1.0, 1.6], rot: [0.0, 0.0, -0.6981], boxes: &[IafBox { u: 0.0, v: 54.0, pos: [-1.0, 0.0, -1.5], size: [2.0, 7.0, 3.0], inflate: 0.0, mirror: false }], children: &[
            IafPartSpec { name: "legMidR2", pivot: [0.0, 6.4, 0.1], rot: [0.0, 0.0, -1.1383], boxes: &[IafBox { u: 11.0, v: 50.0, pos: [-1.5, 0.0, -1.0], size: [3.0, 12.0, 2.0], inflate: 0.0, mirror: true }], children: &[
                IafPartSpec { name: "legBottomR2", pivot: [0.0, 10.4, 0.0], rot: [0.0, 0.0, 1.3203], boxes: &[IafBox { u: 22.0, v: 51.0, pos: [-1.01, 0.0, -0.9], size: [2.0, 13.0, 2.0], inflate: 0.0, mirror: true }], children: &[] }
            ] }
        ] },
        IafPartSpec { name: "Body3", pivot: [0.0, 0.2, 4.1], rot: [0.0, 0.0, 0.0], boxes: &[IafBox { u: 0.0, v: 67.0, pos: [-4.5, -3.4, -1.4], size: [9.0, 9.0, 9.0], inflate: 0.0, mirror: false }], children: &[
            IafPartSpec { name: "Body4", pivot: [0.0, -0.4, 7.3], rot: [0.1367, 0.0, 0.0], boxes: &[IafBox { u: 58.0, v: 35.0, pos: [-3.0, -2.7, -1.5], size: [6.0, 7.0, 4.0], inflate: 0.0, mirror: false }], children: &[
                IafPartSpec { name: "Body5", pivot: [0.0, -0.4, 4.2], rot: [-0.0456, 0.0, 0.0], boxes: &[IafBox { u: 82.0, v: 35.0, pos: [-3.5, -2.5, -2.1], size: [7.0, 8.0, 6.0], inflate: 0.0, mirror: false }], children: &[
                    IafPartSpec { name: "Tail1", pivot: [0.0, -0.4, 1.2], rot: [-0.0911, 0.0, 0.0], boxes: &[IafBox { u: 80.0, v: 51.0, pos: [-5.5, -2.7, -0.1], size: [11.0, 11.0, 13.0], inflate: 0.0, mirror: false }], children: &[
                        IafPartSpec { name: "Tail2", pivot: [0.0, 0.3, 12.2], rot: [-0.0911, 0.0, 0.0], boxes: &[IafBox { u: 80.0, v: 76.0, pos: [-5.0, -2.7, -0.1], size: [10.0, 10.0, 13.0], inflate: 0.0, mirror: false }], children: &[
                            IafPartSpec { name: "Tail3", pivot: [0.0, 0.3, 11.0], rot: [-0.2276, 0.0, 0.0], boxes: &[IafBox { u: 55.0, v: 12.0, pos: [-4.0, -2.7, -0.1], size: [8.0, 8.0, 11.0], inflate: 0.0, mirror: false }], children: &[
                                IafPartSpec { name: "Stinger", pivot: [0.0, 1.6, 11.0], rot: [0.6374, 0.0, 0.0], boxes: &[IafBox { u: 60.0, v: 0.0, pos: [-1.0, -2.7, -1.7], size: [2.0, 8.0, 2.0], inflate: 0.0, mirror: false }], children: &[] }
                            ] }
                        ] }
                    ] }
                ] }
            ] },
            IafPartSpec { name: "legTopR3", pivot: [-3.3, 1.0, 1.6], rot: [0.5009, 0.2276, 0.7741], boxes: &[IafBox { u: 0.0, v: 54.0, pos: [-1.0, 0.0, -1.5], size: [2.0, 7.0, 3.0], inflate: 0.0, mirror: true }], children: &[
                IafPartSpec { name: "legMidR3", pivot: [0.0, 6.4, 0.1], rot: [0.0, 0.0, 1.1383], boxes: &[IafBox { u: 11.0, v: 50.0, pos: [-1.5, 0.0, -1.0], size: [3.0, 12.0, 2.0], inflate: 0.0, mirror: false }], children: &[
                    IafPartSpec { name: "legBottomR3", pivot: [0.0, 10.4, 0.0], rot: [0.0, 0.0, -1.3203], boxes: &[IafBox { u: 22.0, v: 51.0, pos: [-1.01, 0.0, -0.9], size: [2.0, 13.0, 2.0], inflate: 0.0, mirror: false }], children: &[] }
                ] }
            ] },
            IafPartSpec { name: "legTopR3_1", pivot: [3.3, 1.0, 1.6], rot: [0.5009, -0.2276, -0.7741], boxes: &[IafBox { u: 0.0, v: 54.0, pos: [-1.0, 0.0, -1.5], size: [2.0, 7.0, 3.0], inflate: 0.0, mirror: false }], children: &[
                IafPartSpec { name: "legMidR3_1", pivot: [0.0, 6.4, 0.1], rot: [0.0, 0.0, -1.1383], boxes: &[IafBox { u: 11.0, v: 50.0, pos: [-1.5, 0.0, -1.0], size: [3.0, 12.0, 2.0], inflate: 0.0, mirror: true }], children: &[
                    IafPartSpec { name: "legBottomR3_1", pivot: [0.0, 10.4, 0.0], rot: [0.0, 0.0, 1.3203], boxes: &[IafBox { u: 22.0, v: 51.0, pos: [-1.01, 0.0, -0.9], size: [2.0, 13.0, 2.0], inflate: 0.0, mirror: true }], children: &[] }
                ] }
            ] }
        ] }
    ] },
];
const MYRMEX_QUEEN_TEX: [f32; 2] = [128.0, 128.0];

static MYRMEX_ROYAL_SPEC: &[IafPartSpec] = &[
    IafPartSpec { name: "Body2", pivot: [0.0, 10.0, -6.0], rot: [-0.0456, 0.0, 0.0], boxes: &[IafBox { u: 70.0, v: 53.0, pos: [-3.0, -2.7, -0.1], size: [6.0, 7.0, 4.0], inflate: 0.0, mirror: false }], children: &[
        IafPartSpec { name: "Body3", pivot: [0.0, 0.2, 4.1], rot: [0.0, 0.0, 0.0], boxes: &[IafBox { u: 0.0, v: 67.0, pos: [-4.5, -3.4, -1.4], size: [9.0, 9.0, 9.0], inflate: 0.0, mirror: false }], children: &[
            IafPartSpec { name: "Body4", pivot: [0.0, -0.4, 7.3], rot: [0.1367, 0.0, 0.0], boxes: &[IafBox { u: 58.0, v: 35.0, pos: [-3.0, -2.7, -1.5], size: [6.0, 7.0, 4.0], inflate: 0.0, mirror: false }], children: &[
                IafPartSpec { name: "Body5", pivot: [0.0, -0.4, 4.2], rot: [-0.0456, 0.0, 0.0], boxes: &[IafBox { u: 82.0, v: 35.0, pos: [-3.5, -2.5, -2.1], size: [7.0, 8.0, 6.0], inflate: 0.0, mirror: false }], children: &[
                    IafPartSpec { name: "Tail1", pivot: [0.0, -0.4, 1.2], rot: [-0.0911, 0.0, 0.0], boxes: &[IafBox { u: 80.0, v: 51.0, pos: [-5.5, -2.7, -0.1], size: [11.0, 11.0, 13.0], inflate: 0.0, mirror: false }], children: &[
                        IafPartSpec { name: "Tail2", pivot: [0.0, 1.3, 11.0], rot: [-0.2276, 0.0, 0.0], boxes: &[IafBox { u: 55.0, v: 12.0, pos: [-4.0, -2.7, -0.1], size: [8.0, 8.0, 11.0], inflate: 0.0, mirror: false }], children: &[
                            IafPartSpec { name: "Stinger", pivot: [0.0, 1.6, 11.0], rot: [0.6374, 0.0, 0.0], boxes: &[IafBox { u: 60.0, v: 0.0, pos: [-1.0, -2.7, -1.7], size: [2.0, 8.0, 2.0], inflate: 0.0, mirror: false }], children: &[] }
                        ] }
                    ] }
                ] }
            ] },
            IafPartSpec { name: "legTopR3_1", pivot: [3.3, 1.0, 1.6], rot: [0.5009, -0.2276, -0.7741], boxes: &[IafBox { u: 0.0, v: 54.0, pos: [-1.0, 0.0, -1.5], size: [2.0, 7.0, 3.0], inflate: 0.0, mirror: false }], children: &[
                IafPartSpec { name: "legMidR3_1", pivot: [0.0, 6.4, 0.1], rot: [0.0, 0.0, -1.1383], boxes: &[IafBox { u: 11.0, v: 50.0, pos: [-1.5, 0.0, -1.0], size: [3.0, 12.0, 2.0], inflate: 0.0, mirror: true }], children: &[
                    IafPartSpec { name: "legBottomR3_1", pivot: [0.0, 10.4, 0.0], rot: [0.0, 0.0, 1.3203], boxes: &[IafBox { u: 22.0, v: 51.0, pos: [-1.01, 0.0, -0.9], size: [2.0, 13.0, 2.0], inflate: 0.0, mirror: true }], children: &[] }
                ] }
            ] },
            IafPartSpec { name: "legTopR3", pivot: [-3.3, 1.0, 1.6], rot: [0.5009, 0.2276, 0.7741], boxes: &[IafBox { u: 0.0, v: 54.0, pos: [-1.0, 0.0, -1.5], size: [2.0, 7.0, 3.0], inflate: 0.0, mirror: true }], children: &[
                IafPartSpec { name: "legMidR3", pivot: [0.0, 6.4, 0.1], rot: [0.0, 0.0, 1.1383], boxes: &[IafBox { u: 11.0, v: 50.0, pos: [-1.5, 0.0, -1.0], size: [3.0, 12.0, 2.0], inflate: 0.0, mirror: false }], children: &[
                    IafPartSpec { name: "legBottomR3", pivot: [0.0, 10.4, 0.0], rot: [0.0, 0.0, -1.3203], boxes: &[IafBox { u: 22.0, v: 51.0, pos: [-1.01, 0.0, -0.9], size: [2.0, 13.0, 2.0], inflate: 0.0, mirror: false }], children: &[] }
                ] }
            ] }
        ] },
        IafPartSpec { name: "legTopR2", pivot: [3.3, 1.0, 1.6], rot: [0.0, 0.0, -0.6981], boxes: &[IafBox { u: 0.0, v: 54.0, pos: [-1.0, 0.0, -1.5], size: [2.0, 7.0, 3.0], inflate: 0.0, mirror: false }], children: &[
            IafPartSpec { name: "legMidR2", pivot: [0.0, 6.4, 0.1], rot: [0.0, 0.0, -1.1383], boxes: &[IafBox { u: 11.0, v: 50.0, pos: [-1.5, 0.0, -1.0], size: [3.0, 12.0, 2.0], inflate: 0.0, mirror: true }], children: &[
                IafPartSpec { name: "legBottomR2", pivot: [0.0, 10.4, 0.0], rot: [0.0, 0.0, 1.3203], boxes: &[IafBox { u: 22.0, v: 51.0, pos: [-1.01, 0.0, -0.9], size: [2.0, 13.0, 2.0], inflate: 0.0, mirror: true }], children: &[] }
            ] }
        ] },
        IafPartSpec { name: "legTopR2_1", pivot: [-3.3, 1.0, 1.6], rot: [0.0, 0.0, 0.6981], boxes: &[IafBox { u: 0.0, v: 54.0, pos: [-1.0, 0.0, -1.5], size: [2.0, 7.0, 3.0], inflate: 0.0, mirror: true }], children: &[
            IafPartSpec { name: "legMidR2_1", pivot: [0.0, 6.4, 0.1], rot: [0.0, 0.0, 1.1383], boxes: &[IafBox { u: 11.0, v: 50.0, pos: [-1.5, 0.0, -1.0], size: [3.0, 12.0, 2.0], inflate: 0.0, mirror: false }], children: &[
                IafPartSpec { name: "legBottomR2_1", pivot: [0.0, 10.4, 0.0], rot: [0.0, 0.0, -1.3203], boxes: &[IafBox { u: 22.0, v: 51.0, pos: [-1.01, 0.0, -0.9], size: [2.0, 13.0, 2.0], inflate: 0.0, mirror: false }], children: &[] }
            ] }
        ] },
        IafPartSpec { name: "Body1", pivot: [0.0, -0.7, -1.0], rot: [0.0456, 0.0, 0.0], boxes: &[IafBox { u: 34.0, v: 47.0, pos: [-3.5, -2.1, -6.3], size: [7.0, 8.0, 9.0], inflate: 0.0, mirror: false }], children: &[
            IafPartSpec { name: "legTopR1", pivot: [-3.3, 1.0, -1.4], rot: [-0.5009, -0.2276, 0.6981], boxes: &[IafBox { u: 0.0, v: 54.0, pos: [-1.0, 0.0, -1.5], size: [2.0, 7.0, 3.0], inflate: 0.0, mirror: true }], children: &[
                IafPartSpec { name: "legMidR1", pivot: [0.0, 6.4, 0.1], rot: [0.0, 0.0, 1.1383], boxes: &[IafBox { u: 11.0, v: 50.0, pos: [-1.5, 0.0, -1.0], size: [3.0, 12.0, 2.0], inflate: 0.0, mirror: false }], children: &[
                    IafPartSpec { name: "legBottomR1", pivot: [0.0, 10.4, 0.0], rot: [0.0, 0.0, -1.3203], boxes: &[IafBox { u: 22.0, v: 51.0, pos: [-1.01, 0.0, -0.9], size: [2.0, 13.0, 2.0], inflate: 0.0, mirror: false }], children: &[] }
                ] }
            ] },
            IafPartSpec { name: "legTopR1_1", pivot: [3.3, 1.0, -1.4], rot: [-0.5009, 0.2276, -0.6981], boxes: &[IafBox { u: 0.0, v: 54.0, pos: [-1.0, 0.0, -1.5], size: [2.0, 7.0, 3.0], inflate: 0.0, mirror: false }], children: &[
                IafPartSpec { name: "legMidR1_1", pivot: [0.0, 6.4, 0.1], rot: [0.0, 0.0, -1.1383], boxes: &[IafBox { u: 11.0, v: 50.0, pos: [-1.5, 0.0, -1.0], size: [3.0, 12.0, 2.0], inflate: 0.0, mirror: true }], children: &[
                    IafPartSpec { name: "legBottomR1_1", pivot: [0.0, 10.4, 0.0], rot: [0.0, 0.0, 1.3203], boxes: &[IafBox { u: 22.0, v: 51.0, pos: [-1.01, 0.0, -0.9], size: [2.0, 13.0, 2.0], inflate: 0.0, mirror: true }], children: &[] }
                ] }
            ] },
            IafPartSpec { name: "Plate", pivot: [0.0, -2.1, 0.7], rot: [0.3187, 0.0, 0.0], boxes: &[IafBox { u: 2.0, v: 91.0, pos: [-4.0, -2.1, -6.3], size: [8.0, 2.0, 6.0], inflate: 0.0, mirror: false }], children: &[
                IafPartSpec { name: "wingL2", pivot: [1.0, 0.5, -4.3], rot: [-0.1745, -0.0873, -0.0873], boxes: &[IafBox { u: 29.0, v: 78.0, pos: [-5.0, -0.5, -0.3], size: [10.0, 0.0, 44.0], inflate: 0.0, mirror: false }], children: &[] },
                IafPartSpec { name: "wingL", pivot: [1.0, -0.5, -2.3], rot: [-0.1047, -0.2618, -0.2094], boxes: &[IafBox { u: 29.0, v: 78.0, pos: [-5.0, -0.5, -0.3], size: [10.0, 0.0, 44.0], inflate: 0.0, mirror: false }], children: &[] },
                IafPartSpec { name: "wingR", pivot: [-1.0, -0.5, -2.3], rot: [-0.1047, 0.2618, 0.2094], boxes: &[IafBox { u: 29.0, v: 78.0, pos: [-5.0, -0.5, -0.3], size: [10.0, 0.0, 44.0], inflate: 0.0, mirror: true }], children: &[] },
                IafPartSpec { name: "wingR2", pivot: [-1.0, 0.5, -4.3], rot: [-0.1745, 0.0873, 0.0873], boxes: &[IafBox { u: 29.0, v: 78.0, pos: [-5.0, -0.5, -0.3], size: [10.0, 0.0, 44.0], inflate: 0.0, mirror: true }], children: &[] }
            ] },
            IafPartSpec { name: "Neck1", pivot: [0.0, 0.0, -6.0], rot: [-0.2731, 0.0, 0.0], boxes: &[IafBox { u: 32.0, v: 22.0, pos: [-2.5, -2.0, -3.5], size: [5.0, 5.0, 4.0], inflate: 0.0, mirror: false }], children: &[
                IafPartSpec { name: "HeadBase", pivot: [0.0, -0.1, -2.4], rot: [0.6374, 0.0, 0.0], boxes: &[IafBox { u: 0.0, v: 0.0, pos: [-4.0, -2.51, -10.1], size: [8.0, 6.0, 10.0], inflate: 0.0, mirror: false }], children: &[
                    IafPartSpec { name: "MandibleR", pivot: [-3.4, 3.7, -7.7], rot: [0.1745, -0.182, 0.0], boxes: &[IafBox { u: 0.0, v: 25.0, pos: [-2.0, -2.51, -5.1], size: [4.0, 2.0, 6.0], inflate: 0.0, mirror: true }], children: &[] },
                    IafPartSpec { name: "EyeL", pivot: [4.0, -0.3, -3.5], rot: [0.2269, -0.0873, 1.5708], boxes: &[IafBox { u: 40.0, v: 0.0, pos: [-1.5, -1.0, -3.0], size: [3.0, 2.0, 6.0], inflate: 0.0, mirror: false }], children: &[] },
                    IafPartSpec { name: "MandibleL", pivot: [3.4, 3.7, -7.7], rot: [0.1745, 0.182, 0.0], boxes: &[IafBox { u: 0.0, v: 25.0, pos: [-2.0, -2.51, -5.1], size: [4.0, 2.0, 6.0], inflate: 0.0, mirror: false }], children: &[] },
                    IafPartSpec { name: "EyeR", pivot: [-4.0, -0.3, -3.5], rot: [0.2269, 0.0873, -1.5708], boxes: &[IafBox { u: 40.0, v: 0.0, pos: [-1.5, -1.0, -3.0], size: [3.0, 2.0, 6.0], inflate: 0.0, mirror: true }], children: &[] }
                ] }
            ] }
        ] }
    ] },
];
const MYRMEX_ROYAL_TEX: [f32; 2] = [128.0, 128.0];

static MYRMEX_SENTINEL_SPEC: &[IafPartSpec] = &[
    IafPartSpec { name: "Body2", pivot: [0.0, 4.0, -6.0], rot: [-0.0456, 0.0, 0.0], boxes: &[IafBox { u: 91.0, v: 57.0, pos: [-3.0, -2.7, -1.1], size: [6.0, 7.0, 4.0], inflate: 0.0, mirror: false }], children: &[
        IafPartSpec { name: "legTopR2_1", pivot: [-3.3, 1.0, 1.6], rot: [-0.5236, -0.5236, 0.6981], boxes: &[IafBox { u: 0.0, v: 54.0, pos: [-1.0, 0.0, -1.5], size: [2.0, 10.0, 3.0], inflate: 0.0, mirror: true }], children: &[
            IafPartSpec { name: "legMidR2_1", pivot: [0.0, 8.4, 0.1], rot: [0.0, 0.0, 1.1383], boxes: &[IafBox { u: 11.0, v: 50.0, pos: [-1.5, 0.0, -1.0], size: [3.0, 12.0, 2.0], inflate: 0.0, mirror: false }], children: &[
                IafPartSpec { name: "legBottomR2_1", pivot: [0.0, 10.4, 0.0], rot: [0.0, 0.0, -1.3203], boxes: &[IafBox { u: 22.0, v: 51.0, pos: [-1.01, 0.0, -0.9], size: [2.0, 16.0, 2.0], inflate: 0.0, mirror: false }], children: &[] }
            ] }
        ] },
        IafPartSpec { name: "Body1", pivot: [0.0, -3.7, -4.0], rot: [-0.8196, 0.0, 0.0], boxes: &[IafBox { u: 34.0, v: 47.0, pos: [-3.5, -4.1, -12.8], size: [7.0, 9.0, 20.0], inflate: 0.0, mirror: false }], children: &[
            IafPartSpec { name: "legTopR1", pivot: [-3.3, 0.0, -8.4], rot: [1.2217, 0.0, 0.182], boxes: &[IafBox { u: 0.0, v: 75.0, pos: [-1.5, 0.0, -1.5], size: [3.0, 17.0, 3.0], inflate: 0.0, mirror: false }], children: &[
                IafPartSpec { name: "legMidR1", pivot: [0.0, 15.4, 0.1], rot: [-2.7925, 0.0, 0.0], boxes: &[IafBox { u: 12.0, v: 75.0, pos: [-1.0, 0.0, -1.0], size: [2.0, 17.0, 4.0], inflate: 0.0, mirror: false }], children: &[
                    IafPartSpec { name: "legBottomR1", pivot: [0.0, 17.4, 0.0], rot: [2.9671, 0.0, 0.0], boxes: &[IafBox { u: 0.0, v: 98.0, pos: [-1.02, 0.0, -2.9], size: [3.0, 20.0, 6.0], inflate: 0.0, mirror: false }], children: &[] }
                ] }
            ] },
            IafPartSpec { name: "legTopR1_1", pivot: [3.3, 0.0, -8.4], rot: [1.2217, 0.0, -0.182], boxes: &[IafBox { u: 0.0, v: 75.0, pos: [-1.5, 0.0, -1.5], size: [3.0, 17.0, 3.0], inflate: 0.0, mirror: true }], children: &[
                IafPartSpec { name: "legMidR1_1", pivot: [0.0, 15.4, 0.1], rot: [-2.7925, 0.0, 0.0], boxes: &[IafBox { u: 12.0, v: 75.0, pos: [-1.0, 0.0, -1.0], size: [2.0, 17.0, 4.0], inflate: 0.0, mirror: false }], children: &[
                    IafPartSpec { name: "legBottomR1_1", pivot: [0.0, 17.4, 0.0], rot: [2.9671, 0.0, 0.0], boxes: &[IafBox { u: 0.0, v: 98.0, pos: [-1.5, 0.0, -2.9], size: [3.0, 20.0, 6.0], inflate: 0.0, mirror: false }], children: &[] }
                ] }
            ] },
            IafPartSpec { name: "Neck1", pivot: [0.0, -2.0, -13.0], rot: [0.3643, 0.0, 0.0], boxes: &[IafBox { u: 32.0, v: 22.0, pos: [-2.5, -2.0, -5.5], size: [5.0, 5.0, 7.0], inflate: 0.0, mirror: false }], children: &[
                IafPartSpec { name: "HeadBase", pivot: [0.0, -1.1, -4.4], rot: [1.0928, 0.0, 0.0], boxes: &[IafBox { u: 0.0, v: 0.0, pos: [-4.0, -2.51, -10.1], size: [8.0, 6.0, 10.0], inflate: 0.0, mirror: false }], children: &[
                    IafPartSpec { name: "MandibleR", pivot: [-3.4, 3.7, -7.7], rot: [0.1745, -0.182, 0.0], boxes: &[IafBox { u: 0.0, v: 25.0, pos: [-2.0, -2.51, -5.1], size: [4.0, 2.0, 6.0], inflate: 0.0, mirror: true }], children: &[] },
                    IafPartSpec { name: "MandibleL", pivot: [3.4, 3.7, -7.7], rot: [0.1745, 0.182, 0.0], boxes: &[IafBox { u: 0.0, v: 25.0, pos: [-2.0, -2.51, -5.1], size: [4.0, 2.0, 6.0], inflate: 0.0, mirror: false }], children: &[] },
                    IafPartSpec { name: "EyeL", pivot: [4.0, -0.3, -3.5], rot: [0.2269, -0.0873, 1.5708], boxes: &[IafBox { u: 39.0, v: 0.0, pos: [-1.5, -1.0, -3.5], size: [3.0, 2.0, 7.0], inflate: 0.0, mirror: false }], children: &[] },
                    IafPartSpec { name: "EyeR", pivot: [-4.0, -0.3, -3.5], rot: [0.2269, 0.0873, -1.5708], boxes: &[IafBox { u: 39.0, v: 0.0, pos: [-1.5, -1.0, -3.5], size: [3.0, 2.0, 7.0], inflate: 0.0, mirror: true }], children: &[] }
                ] }
            ] }
        ] },
        IafPartSpec { name: "legTopR2", pivot: [3.3, 1.0, 1.6], rot: [-0.5236, 0.5236, -0.6981], boxes: &[IafBox { u: 0.0, v: 54.0, pos: [-1.0, 0.0, -1.5], size: [2.0, 10.0, 3.0], inflate: 0.0, mirror: false }], children: &[
            IafPartSpec { name: "legMidR2", pivot: [0.0, 8.4, 0.1], rot: [0.0, 0.0, -1.1383], boxes: &[IafBox { u: 11.0, v: 50.0, pos: [-1.5, 0.0, -1.0], size: [3.0, 12.0, 2.0], inflate: 0.0, mirror: true }], children: &[
                IafPartSpec { name: "legBottomR2", pivot: [0.0, 10.4, 0.0], rot: [0.0, 0.0, 1.3203], boxes: &[IafBox { u: 22.0, v: 51.0, pos: [-1.01, 0.0, -0.9], size: [2.0, 16.0, 2.0], inflate: 0.0, mirror: true }], children: &[] }
            ] }
        ] },
        IafPartSpec { name: "Body3", pivot: [0.0, 0.2, 4.1], rot: [0.0, 0.0, 0.0], boxes: &[IafBox { u: 36.0, v: 76.0, pos: [-4.5, -3.4, -1.4], size: [9.0, 9.0, 9.0], inflate: 0.0, mirror: false }], children: &[
            IafPartSpec { name: "legTopR3_1", pivot: [3.3, 1.0, 1.6], rot: [0.5009, -0.2276, -0.6458], boxes: &[IafBox { u: 0.0, v: 54.0, pos: [-1.0, 0.0, -1.5], size: [2.0, 10.0, 3.0], inflate: 0.0, mirror: false }], children: &[
                IafPartSpec { name: "legMidR3_1", pivot: [0.0, 8.4, 0.1], rot: [0.0, 0.0, -1.1383], boxes: &[IafBox { u: 11.0, v: 50.0, pos: [-1.5, 0.0, -1.0], size: [3.0, 12.0, 2.0], inflate: 0.0, mirror: true }], children: &[
                    IafPartSpec { name: "legBottomR3_1", pivot: [0.0, 10.4, 0.0], rot: [0.0, 0.0, 1.3203], boxes: &[IafBox { u: 22.0, v: 51.0, pos: [-1.01, 0.0, -0.9], size: [2.0, 16.0, 2.0], inflate: 0.0, mirror: true }], children: &[] }
                ] }
            ] },
            IafPartSpec { name: "legTopR3", pivot: [-3.3, 1.0, 1.6], rot: [0.5009, 0.2276, 0.6458], boxes: &[IafBox { u: 0.0, v: 54.0, pos: [-1.0, 0.0, -1.5], size: [2.0, 10.0, 3.0], inflate: 0.0, mirror: true }], children: &[
                IafPartSpec { name: "legMidR3", pivot: [0.0, 8.4, 0.1], rot: [0.0, 0.0, 1.1383], boxes: &[IafBox { u: 11.0, v: 50.0, pos: [-1.5, 0.0, -1.0], size: [3.0, 12.0, 2.0], inflate: 0.0, mirror: false }], children: &[
                    IafPartSpec { name: "legBottomR3", pivot: [0.0, 10.4, 0.0], rot: [0.0, 0.0, -1.3203], boxes: &[IafBox { u: 22.0, v: 51.0, pos: [-1.01, 0.0, -0.9], size: [2.0, 16.0, 2.0], inflate: 0.0, mirror: false }], children: &[] }
                ] }
            ] },
            IafPartSpec { name: "Tail1", pivot: [0.0, -0.4, 6.4], rot: [-0.0456, 0.0, 0.0], boxes: &[IafBox { u: 65.0, v: 35.0, pos: [-2.0, -2.2, -0.1], size: [4.0, 5.0, 5.0], inflate: 0.0, mirror: false }], children: &[
                IafPartSpec { name: "Tail2", pivot: [0.0, 0.7, 3.2], rot: [0.4554, 0.0, 0.0], boxes: &[IafBox { u: 100.0, v: 20.0, pos: [-2.5, -3.5, -0.1], size: [5.0, 6.0, 7.0], inflate: 0.0, mirror: false }], children: &[
                    IafPartSpec { name: "Tail3", pivot: [0.0, -1.0, 6.4], rot: [0.6829, 0.0, 0.0], boxes: &[IafBox { u: 65.0, v: 35.0, pos: [-2.0, -2.2, -1.3], size: [4.0, 5.0, 5.0], inflate: 0.0, mirror: false }], children: &[
                        IafPartSpec { name: "Tail4", pivot: [0.0, 0.7, 3.2], rot: [0.2731, 0.0, 0.0], boxes: &[IafBox { u: 100.0, v: 20.0, pos: [-2.5, -3.5, -0.1], size: [5.0, 6.0, 7.0], inflate: 0.0, mirror: false }], children: &[
                            IafPartSpec { name: "Tail5", pivot: [0.0, -1.0, 6.4], rot: [0.4098, 0.0, 0.0], boxes: &[IafBox { u: 65.0, v: 35.0, pos: [-2.0, -2.2, -1.3], size: [4.0, 5.0, 5.0], inflate: 0.0, mirror: false }], children: &[
                                IafPartSpec { name: "Tail6", pivot: [0.0, 0.7, 3.2], rot: [0.182, 0.0, 0.0], boxes: &[IafBox { u: 100.0, v: 20.0, pos: [-2.5, -3.5, -0.1], size: [5.0, 6.0, 7.0], inflate: 0.0, mirror: false }], children: &[
                                    IafPartSpec { name: "Tail7", pivot: [0.0, -1.0, 6.4], rot: [0.4098, 0.0, 0.0], boxes: &[IafBox { u: 65.0, v: 35.0, pos: [-2.0, -2.2, -1.3], size: [4.0, 5.0, 5.0], inflate: 0.0, mirror: false }], children: &[
                                        IafPartSpec { name: "Tail8", pivot: [0.0, 0.6, 1.2], rot: [0.6829, 0.0, 0.0], boxes: &[IafBox { u: 80.0, v: 38.0, pos: [-5.5, -3.2, 0.9], size: [11.0, 7.0, 11.0], inflate: 0.0, mirror: false }], children: &[
                                            IafPartSpec { name: "Tail9", pivot: [0.0, -0.4, 9.0], rot: [0.182, 0.0, 0.0], boxes: &[IafBox { u: 60.0, v: 17.0, pos: [-4.0, -2.7, -0.1], size: [8.0, 6.0, 7.0], inflate: 0.0, mirror: false }], children: &[
                                                IafPartSpec { name: "Stinger", pivot: [0.0, -0.4, 6.0], rot: [2.8684, 0.0, 0.0], boxes: &[IafBox { u: 60.0, v: 0.0, pos: [-1.0, -2.7, -1.7], size: [2.0, 10.0, 2.0], inflate: 0.0, mirror: false }], children: &[] }
                                            ] }
                                        ] }
                                    ] }
                                ] }
                            ] }
                        ] }
                    ] }
                ] }
            ] }
        ] }
    ] },
];
const MYRMEX_SENTINEL_TEX: [f32; 2] = [128.0, 128.0];

static MYRMEX_SOLDIER_SPEC: &[IafPartSpec] = &[
    IafPartSpec { name: "Body2", pivot: [0.0, 10.0, -6.0], rot: [-0.0456, 0.0, 0.0], boxes: &[IafBox { u: 70.0, v: 53.0, pos: [-3.0, -2.7, -0.1], size: [6.0, 7.0, 4.0], inflate: 0.0, mirror: false }], children: &[
        IafPartSpec { name: "legTopR2", pivot: [3.3, 1.0, 1.6], rot: [0.0, 0.0, -0.6981], boxes: &[IafBox { u: 0.0, v: 54.0, pos: [-1.0, 0.0, -1.5], size: [2.0, 7.0, 3.0], inflate: 0.0, mirror: false }], children: &[
            IafPartSpec { name: "legMidR2", pivot: [0.0, 6.4, 0.1], rot: [0.0, 0.0, -1.1383], boxes: &[IafBox { u: 11.0, v: 50.0, pos: [-1.5, 0.0, -1.0], size: [3.0, 12.0, 2.0], inflate: 0.0, mirror: true }], children: &[
                IafPartSpec { name: "legBottomR2", pivot: [0.0, 10.4, 0.0], rot: [0.0, 0.0, 1.3203], boxes: &[IafBox { u: 22.0, v: 51.0, pos: [-1.01, 0.0, -0.9], size: [2.0, 13.0, 2.0], inflate: 0.0, mirror: true }], children: &[] }
            ] }
        ] },
        IafPartSpec { name: "Body3", pivot: [0.0, 0.2, 4.1], rot: [0.0, 0.0, 0.0], boxes: &[IafBox { u: 36.0, v: 73.0, pos: [-4.5, -3.4, -1.4], size: [9.0, 9.0, 9.0], inflate: 0.0, mirror: false }], children: &[
            IafPartSpec { name: "Body4", pivot: [0.0, -0.4, 7.3], rot: [0.4098, 0.0, 0.0], boxes: &[IafBox { u: 58.0, v: 35.0, pos: [-3.0, -2.7, -1.5], size: [6.0, 7.0, 4.0], inflate: 0.0, mirror: false }], children: &[
                IafPartSpec { name: "Body5", pivot: [0.0, -0.4, 4.2], rot: [-0.0456, 0.0, 0.0], boxes: &[IafBox { u: 82.0, v: 35.0, pos: [-3.5, -2.5, -2.1], size: [7.0, 8.0, 6.0], inflate: 0.0, mirror: false }], children: &[
                    IafPartSpec { name: "Tail1", pivot: [0.0, -0.4, 1.2], rot: [-0.4554, 0.0, 0.0], boxes: &[IafBox { u: 80.0, v: 51.0, pos: [-5.5, -3.2, -0.1], size: [11.0, 11.0, 13.0], inflate: 0.0, mirror: false }], children: &[
                        IafPartSpec { name: "Tail2", pivot: [0.0, 0.6, 12.0], rot: [-0.4098, 0.0, 0.0], boxes: &[IafBox { u: 60.0, v: 17.0, pos: [-4.0, -2.7, -0.1], size: [8.0, 8.0, 6.0], inflate: 0.0, mirror: false }], children: &[
                            IafPartSpec { name: "Stinger", pivot: [0.0, 0.6, 6.0], rot: [0.6374, 0.0, 0.0], boxes: &[IafBox { u: 60.0, v: 0.0, pos: [-1.0, -2.7, -1.7], size: [2.0, 10.0, 2.0], inflate: 0.0, mirror: false }], children: &[] }
                        ] }
                    ] }
                ] }
            ] },
            IafPartSpec { name: "legTopR3", pivot: [-3.3, 1.0, 1.6], rot: [0.5009, 0.2276, 0.7741], boxes: &[IafBox { u: 0.0, v: 54.0, pos: [-1.0, 0.0, -1.5], size: [2.0, 7.0, 3.0], inflate: 0.0, mirror: true }], children: &[
                IafPartSpec { name: "legMidR3", pivot: [0.0, 6.4, 0.1], rot: [0.0, 0.0, 1.1383], boxes: &[IafBox { u: 11.0, v: 50.0, pos: [-1.5, 0.0, -1.0], size: [3.0, 12.0, 2.0], inflate: 0.0, mirror: false }], children: &[
                    IafPartSpec { name: "legBottomR3", pivot: [0.0, 10.4, 0.0], rot: [0.0, 0.0, -1.3203], boxes: &[IafBox { u: 22.0, v: 51.0, pos: [-1.01, 0.0, -0.9], size: [2.0, 13.0, 2.0], inflate: 0.0, mirror: false }], children: &[] }
                ] }
            ] },
            IafPartSpec { name: "legTopR3_1", pivot: [3.3, 1.0, 1.6], rot: [0.5009, -0.2276, -0.7741], boxes: &[IafBox { u: 0.0, v: 54.0, pos: [-1.0, 0.0, -1.5], size: [2.0, 7.0, 3.0], inflate: 0.0, mirror: false }], children: &[
                IafPartSpec { name: "legMidR3_1", pivot: [0.0, 6.4, 0.1], rot: [0.0, 0.0, -1.1383], boxes: &[IafBox { u: 11.0, v: 50.0, pos: [-1.5, 0.0, -1.0], size: [3.0, 12.0, 2.0], inflate: 0.0, mirror: true }], children: &[
                    IafPartSpec { name: "legBottomR3_1", pivot: [0.0, 10.4, 0.0], rot: [0.0, 0.0, 1.3203], boxes: &[IafBox { u: 22.0, v: 51.0, pos: [-1.01, 0.0, -0.9], size: [2.0, 13.0, 2.0], inflate: 0.0, mirror: true }], children: &[] }
                ] }
            ] }
        ] },
        IafPartSpec { name: "legTopR2_1", pivot: [-3.3, 1.0, 1.6], rot: [0.0, 0.0, 0.6981], boxes: &[IafBox { u: 0.0, v: 54.0, pos: [-1.0, 0.0, -1.5], size: [2.0, 7.0, 3.0], inflate: 0.0, mirror: true }], children: &[
            IafPartSpec { name: "legMidR2_1", pivot: [0.0, 6.4, 0.1], rot: [0.0, 0.0, 1.1383], boxes: &[IafBox { u: 11.0, v: 50.0, pos: [-1.5, 0.0, -1.0], size: [3.0, 12.0, 2.0], inflate: 0.0, mirror: false }], children: &[
                IafPartSpec { name: "legBottomR2_1", pivot: [0.0, 10.4, 0.0], rot: [0.0, 0.0, -1.3203], boxes: &[IafBox { u: 22.0, v: 51.0, pos: [-1.01, 0.0, -0.9], size: [2.0, 13.0, 2.0], inflate: 0.0, mirror: false }], children: &[] }
            ] }
        ] },
        IafPartSpec { name: "Body1", pivot: [0.0, -0.7, -1.0], rot: [0.0456, 0.0, 0.0], boxes: &[IafBox { u: 34.0, v: 47.0, pos: [-3.5, -2.1, -6.3], size: [7.0, 8.0, 9.0], inflate: 0.0, mirror: false }], children: &[
            IafPartSpec { name: "legTopR1", pivot: [-3.3, 1.0, -1.4], rot: [-0.5009, -0.2276, 0.6981], boxes: &[IafBox { u: 0.0, v: 54.0, pos: [-1.0, 0.0, -1.5], size: [2.0, 7.0, 3.0], inflate: 0.0, mirror: true }], children: &[
                IafPartSpec { name: "legMidR1", pivot: [0.0, 6.4, 0.1], rot: [0.0, 0.0, 1.1383], boxes: &[IafBox { u: 11.0, v: 50.0, pos: [-1.5, 0.0, -1.0], size: [3.0, 12.0, 2.0], inflate: 0.0, mirror: false }], children: &[
                    IafPartSpec { name: "legBottomR1", pivot: [0.0, 10.4, 0.0], rot: [0.0, 0.0, -1.3203], boxes: &[IafBox { u: 22.0, v: 51.0, pos: [-1.01, 0.0, -0.9], size: [2.0, 13.0, 2.0], inflate: 0.0, mirror: false }], children: &[] }
                ] }
            ] },
            IafPartSpec { name: "legTopR1_1", pivot: [3.3, 1.0, -1.4], rot: [-0.5009, 0.2276, -0.6981], boxes: &[IafBox { u: 0.0, v: 54.0, pos: [-1.0, 0.0, -1.5], size: [2.0, 7.0, 3.0], inflate: 0.0, mirror: false }], children: &[
                IafPartSpec { name: "legMidR1_1", pivot: [0.0, 6.4, 0.1], rot: [0.0, 0.0, -1.1383], boxes: &[IafBox { u: 11.0, v: 50.0, pos: [-1.5, 0.0, -1.0], size: [3.0, 12.0, 2.0], inflate: 0.0, mirror: true }], children: &[
                    IafPartSpec { name: "legBottomR1_1", pivot: [0.0, 10.4, 0.0], rot: [0.0, 0.0, 1.3203], boxes: &[IafBox { u: 22.0, v: 51.0, pos: [-1.01, 0.0, -0.9], size: [2.0, 13.0, 2.0], inflate: 0.0, mirror: true }], children: &[] }
                ] }
            ] },
            IafPartSpec { name: "Neck1", pivot: [0.0, 0.0, -6.0], rot: [-0.2731, 0.0, 0.0], boxes: &[IafBox { u: 32.0, v: 22.0, pos: [-2.5, -2.0, -3.5], size: [5.0, 5.0, 4.0], inflate: 0.0, mirror: false }], children: &[
                IafPartSpec { name: "HeadBase", pivot: [0.0, -0.1, -2.4], rot: [0.6374, 0.0, 0.0], boxes: &[IafBox { u: 0.0, v: 0.0, pos: [-4.5, -2.51, -11.1], size: [9.0, 6.0, 11.0], inflate: 0.0, mirror: false }], children: &[
                    IafPartSpec { name: "EyeL", pivot: [4.0, -0.3, -3.5], rot: [0.2269, -0.0873, 1.5708], boxes: &[IafBox { u: 40.0, v: 0.0, pos: [-1.5, -1.0, -3.0], size: [3.0, 2.0, 6.0], inflate: 0.0, mirror: false }], children: &[] },
                    IafPartSpec { name: "MandibleL", pivot: [4.4, 3.7, -6.7], rot: [0.1745, 0.182, 0.0], boxes: &[IafBox { u: 0.0, v: 25.0, pos: [-2.0, -2.51, -10.1], size: [4.0, 2.0, 11.0], inflate: 0.0, mirror: false }], children: &[] },
                    IafPartSpec { name: "MandibleR", pivot: [-4.4, 3.7, -6.7], rot: [0.1745, -0.182, 0.0], boxes: &[IafBox { u: 0.0, v: 25.0, pos: [-2.0, -2.51, -10.1], size: [4.0, 2.0, 11.0], inflate: 0.0, mirror: true }], children: &[] },
                    IafPartSpec { name: "EyeR", pivot: [-4.0, -0.3, -3.5], rot: [0.2269, 0.0873, -1.5708], boxes: &[IafBox { u: 40.0, v: 0.0, pos: [-1.5, -1.0, -3.0], size: [3.0, 2.0, 6.0], inflate: 0.0, mirror: true }], children: &[] }
                ] }
            ] }
        ] }
    ] },
];
const MYRMEX_SOLDIER_TEX: [f32; 2] = [128.0, 128.0];

static MYRMEX_WORKER_SPEC: &[IafPartSpec] = &[
    IafPartSpec { name: "Body2", pivot: [0.0, 10.0, -6.0], rot: [-0.0456, 0.0, 0.0], boxes: &[IafBox { u: 70.0, v: 53.0, pos: [-3.0, -2.7, -0.1], size: [6.0, 7.0, 4.0], inflate: 0.0, mirror: false }], children: &[
        IafPartSpec { name: "legTopR2_1", pivot: [-3.3, 1.0, 1.6], rot: [0.0, 0.0, 0.6981], boxes: &[IafBox { u: 0.0, v: 54.0, pos: [-1.0, 0.0, -1.5], size: [2.0, 7.0, 3.0], inflate: 0.0, mirror: true }], children: &[
            IafPartSpec { name: "legMidR2_1", pivot: [0.0, 6.4, 0.1], rot: [0.0, 0.0, 1.1383], boxes: &[IafBox { u: 11.0, v: 50.0, pos: [-1.5, 0.0, -1.0], size: [3.0, 12.0, 2.0], inflate: 0.0, mirror: false }], children: &[
                IafPartSpec { name: "legBottomR2_1", pivot: [0.0, 10.4, 0.0], rot: [0.0, 0.0, -1.3203], boxes: &[IafBox { u: 22.0, v: 51.0, pos: [-1.01, 0.0, -0.9], size: [2.0, 13.0, 2.0], inflate: 0.0, mirror: false }], children: &[] }
            ] }
        ] },
        IafPartSpec { name: "Body3", pivot: [0.0, 0.2, 4.1], rot: [0.0, 0.0, 0.0], boxes: &[IafBox { u: 36.0, v: 73.0, pos: [-4.5, -3.4, -1.4], size: [9.0, 9.0, 9.0], inflate: 0.0, mirror: false }], children: &[
            IafPartSpec { name: "legTopR3", pivot: [-3.3, 1.0, 1.6], rot: [0.5009, 0.2276, 0.7741], boxes: &[IafBox { u: 0.0, v: 54.0, pos: [-1.0, 0.0, -1.5], size: [2.0, 7.0, 3.0], inflate: 0.0, mirror: true }], children: &[
                IafPartSpec { name: "legMidR3", pivot: [0.0, 6.4, 0.1], rot: [0.0, 0.0, 1.1383], boxes: &[IafBox { u: 11.0, v: 50.0, pos: [-1.5, 0.0, -1.0], size: [3.0, 12.0, 2.0], inflate: 0.0, mirror: false }], children: &[
                    IafPartSpec { name: "legBottomR3", pivot: [0.0, 10.4, 0.0], rot: [0.0, 0.0, -1.3203], boxes: &[IafBox { u: 22.0, v: 51.0, pos: [-1.01, 0.0, -0.9], size: [2.0, 13.0, 2.0], inflate: 0.0, mirror: false }], children: &[] }
                ] }
            ] },
            IafPartSpec { name: "Body4", pivot: [0.0, -0.4, 7.3], rot: [0.4098, 0.0, 0.0], boxes: &[IafBox { u: 58.0, v: 35.0, pos: [-3.0, -2.7, -1.5], size: [6.0, 7.0, 4.0], inflate: 0.0, mirror: false }], children: &[
                IafPartSpec { name: "Body5", pivot: [0.0, -0.4, 4.2], rot: [-0.0456, 0.0, 0.0], boxes: &[IafBox { u: 82.0, v: 35.0, pos: [-3.5, -2.5, -2.1], size: [7.0, 8.0, 6.0], inflate: 0.0, mirror: false }], children: &[
                    IafPartSpec { name: "Tail1", pivot: [0.0, -0.4, 1.2], rot: [-0.4554, 0.0, 0.0], boxes: &[IafBox { u: 80.0, v: 51.0, pos: [-5.5, -3.2, -0.1], size: [11.0, 11.0, 13.0], inflate: 0.0, mirror: false }], children: &[
                        IafPartSpec { name: "Tail2", pivot: [0.0, 0.6, 12.0], rot: [-0.4098, 0.0, 0.0], boxes: &[IafBox { u: 60.0, v: 17.0, pos: [-4.0, -2.7, -0.1], size: [8.0, 8.0, 6.0], inflate: 0.0, mirror: false }], children: &[
                            IafPartSpec { name: "Stinger", pivot: [0.0, 0.6, 6.0], rot: [0.6374, 0.0, 0.0], boxes: &[IafBox { u: 60.0, v: 0.0, pos: [-1.0, -2.7, -1.7], size: [2.0, 8.0, 2.0], inflate: 0.0, mirror: false }], children: &[] }
                        ] }
                    ] }
                ] }
            ] },
            IafPartSpec { name: "legTopR3_1", pivot: [3.3, 1.0, 1.6], rot: [0.5009, -0.2276, -0.7741], boxes: &[IafBox { u: 0.0, v: 54.0, pos: [-1.0, 0.0, -1.5], size: [2.0, 7.0, 3.0], inflate: 0.0, mirror: false }], children: &[
                IafPartSpec { name: "legMidR3_1", pivot: [0.0, 6.4, 0.1], rot: [0.0, 0.0, -1.1383], boxes: &[IafBox { u: 11.0, v: 50.0, pos: [-1.5, 0.0, -1.0], size: [3.0, 12.0, 2.0], inflate: 0.0, mirror: true }], children: &[
                    IafPartSpec { name: "legBottomR3_1", pivot: [0.0, 10.4, 0.0], rot: [0.0, 0.0, 1.3203], boxes: &[IafBox { u: 22.0, v: 51.0, pos: [-1.01, 0.0, -0.9], size: [2.0, 13.0, 2.0], inflate: 0.0, mirror: true }], children: &[] }
                ] }
            ] }
        ] },
        IafPartSpec { name: "legTopR2", pivot: [3.3, 1.0, 1.6], rot: [0.0, 0.0, -0.6981], boxes: &[IafBox { u: 0.0, v: 54.0, pos: [-1.0, 0.0, -1.5], size: [2.0, 7.0, 3.0], inflate: 0.0, mirror: false }], children: &[
            IafPartSpec { name: "legMidR2", pivot: [0.0, 6.4, 0.1], rot: [0.0, 0.0, -1.1383], boxes: &[IafBox { u: 11.0, v: 50.0, pos: [-1.5, 0.0, -1.0], size: [3.0, 12.0, 2.0], inflate: 0.0, mirror: true }], children: &[
                IafPartSpec { name: "legBottomR2", pivot: [0.0, 10.4, 0.0], rot: [0.0, 0.0, 1.3203], boxes: &[IafBox { u: 22.0, v: 51.0, pos: [-1.01, 0.0, -0.9], size: [2.0, 13.0, 2.0], inflate: 0.0, mirror: true }], children: &[] }
            ] }
        ] },
        IafPartSpec { name: "Body1", pivot: [0.0, -0.7, -1.0], rot: [0.0456, 0.0, 0.0], boxes: &[IafBox { u: 34.0, v: 47.0, pos: [-3.5, -2.1, -6.3], size: [7.0, 8.0, 9.0], inflate: 0.0, mirror: false }], children: &[
            IafPartSpec { name: "legTopR1", pivot: [-3.3, 1.0, -1.4], rot: [-0.5009, -0.2276, 0.6981], boxes: &[IafBox { u: 0.0, v: 54.0, pos: [-1.0, 0.0, -1.5], size: [2.0, 7.0, 3.0], inflate: 0.0, mirror: true }], children: &[
                IafPartSpec { name: "legMidR1", pivot: [0.0, 6.4, 0.1], rot: [0.0, 0.0, 1.1383], boxes: &[IafBox { u: 11.0, v: 50.0, pos: [-1.5, 0.0, -1.0], size: [3.0, 12.0, 2.0], inflate: 0.0, mirror: false }], children: &[
                    IafPartSpec { name: "legBottomR1", pivot: [0.0, 10.4, 0.0], rot: [0.0, 0.0, -1.3203], boxes: &[IafBox { u: 22.0, v: 51.0, pos: [-1.01, 0.0, -0.9], size: [2.0, 13.0, 2.0], inflate: 0.0, mirror: false }], children: &[] }
                ] }
            ] },
            IafPartSpec { name: "Neck1", pivot: [0.0, 0.0, -6.0], rot: [-0.2731, 0.0, 0.0], boxes: &[IafBox { u: 32.0, v: 22.0, pos: [-2.5, -2.0, -3.5], size: [5.0, 5.0, 4.0], inflate: 0.0, mirror: false }], children: &[
                IafPartSpec { name: "HeadBase", pivot: [0.0, -0.1, -2.4], rot: [0.6374, 0.0, 0.0], boxes: &[IafBox { u: 0.0, v: 0.0, pos: [-4.0, -2.51, -10.1], size: [8.0, 6.0, 10.0], inflate: 0.0, mirror: false }], children: &[
                    IafPartSpec { name: "EyeR", pivot: [-4.0, -0.3, -3.5], rot: [0.2269, 0.0873, -1.5708], boxes: &[IafBox { u: 40.0, v: 0.0, pos: [-1.5, -1.0, -3.0], size: [3.0, 2.0, 6.0], inflate: 0.0, mirror: true }], children: &[] },
                    IafPartSpec { name: "MandibleR", pivot: [-3.4, 3.7, -7.7], rot: [0.1745, -0.182, 0.0], boxes: &[IafBox { u: 0.0, v: 25.0, pos: [-2.0, -2.51, -5.1], size: [4.0, 2.0, 6.0], inflate: 0.0, mirror: true }], children: &[] },
                    IafPartSpec { name: "EyeL", pivot: [4.0, -0.3, -3.5], rot: [0.2269, -0.0873, 1.5708], boxes: &[IafBox { u: 40.0, v: 0.0, pos: [-1.5, -1.0, -3.0], size: [3.0, 2.0, 6.0], inflate: 0.0, mirror: false }], children: &[] },
                    IafPartSpec { name: "MandibleL", pivot: [3.4, 3.7, -7.7], rot: [0.1745, 0.182, 0.0], boxes: &[IafBox { u: 0.0, v: 25.0, pos: [-2.0, -2.51, -5.1], size: [4.0, 2.0, 6.0], inflate: 0.0, mirror: false }], children: &[] }
                ] }
            ] },
            IafPartSpec { name: "legTopR1_1", pivot: [3.3, 1.0, -1.4], rot: [-0.5009, 0.2276, -0.6981], boxes: &[IafBox { u: 0.0, v: 54.0, pos: [-1.0, 0.0, -1.5], size: [2.0, 7.0, 3.0], inflate: 0.0, mirror: false }], children: &[
                IafPartSpec { name: "legMidR1_1", pivot: [0.0, 6.4, 0.1], rot: [0.0, 0.0, -1.1383], boxes: &[IafBox { u: 11.0, v: 50.0, pos: [-1.5, 0.0, -1.0], size: [3.0, 12.0, 2.0], inflate: 0.0, mirror: true }], children: &[
                    IafPartSpec { name: "legBottomR1_1", pivot: [0.0, 10.4, 0.0], rot: [0.0, 0.0, 1.3203], boxes: &[IafBox { u: 22.0, v: 51.0, pos: [-1.01, 0.0, -0.9], size: [2.0, 13.0, 2.0], inflate: 0.0, mirror: true }], children: &[] }
                ] }
            ] }
        ] }
    ] },
];
const MYRMEX_WORKER_TEX: [f32; 2] = [128.0, 128.0];

static PART_INVISIBLE_SPEC: &[IafPartSpec] = &[
    IafPartSpec { name: "body", pivot: [0.0, 24.0, 0.0], rot: [0.0, 0.0, 0.0], boxes: &[], children: &[] },
];
const PART_INVISIBLE_TEX: [f32; 2] = [16.0, 16.0];

static PIXIE_SPEC: &[IafPartSpec] = &[
    IafPartSpec { name: "Body", pivot: [0.0, 16.9, 0.5], rot: [0.0, 0.0, 0.0], boxes: &[IafBox { u: 0.0, v: 8.0, pos: [-1.5, -7.9, -1.4], size: [3.0, 5.0, 2.0], inflate: 0.0, mirror: false }], children: &[
        IafPartSpec { name: "Neck", pivot: [0.0, -8.2, 0.0], rot: [0.0, 0.0, 0.0], boxes: &[IafBox { u: 40.0, v: 25.0, pos: [-1.5, -1.1, -1.0], size: [3.0, 1.0, 1.0], inflate: 0.0, mirror: false }], children: &[] },
        IafPartSpec { name: "Right_Arm", pivot: [-1.8, -7.0, 0.0], rot: [0.0, 0.0, 0.1745], boxes: &[IafBox { u: 0.0, v: 17.0, pos: [-0.6, -0.5, -1.0], size: [1.0, 6.0, 1.0], inflate: 0.0, mirror: false }], children: &[] },
        IafPartSpec { name: "Right_Wing2", pivot: [-1.4, -5.0, -0.1], rot: [0.5236, -0.0183, 1.0472], boxes: &[IafBox { u: 24.0, v: 10.0, pos: [-1.2, -0.5, 0.5], size: [3.0, 10.0, 1.0], inflate: 0.0, mirror: false }], children: &[] },
        IafPartSpec { name: "Right_Wing", pivot: [-1.2, -6.3, 0.4], rot: [0.5236, -0.2618, 1.7453], boxes: &[IafBox { u: 14.0, v: 10.0, pos: [-1.2, -0.5, 0.5], size: [3.0, 12.0, 1.0], inflate: 0.0, mirror: false }], children: &[] },
        IafPartSpec { name: "Right_Leg", pivot: [-0.8, -1.5, 0.0], rot: [0.0, 0.0, 0.0], boxes: &[IafBox { u: 5.0, v: 17.0, pos: [-0.6, -0.5, -0.9], size: [1.0, 6.0, 1.0], inflate: 0.0, mirror: true }], children: &[] },
        IafPartSpec { name: "Dress", pivot: [0.0, -2.5, 0.1], rot: [0.0, 0.0, 0.0], boxes: &[IafBox { u: 0.0, v: 24.0, pos: [-2.0, -0.4, -1.5], size: [4.0, 3.0, 2.0], inflate: 0.0, mirror: false }], children: &[] },
        IafPartSpec { name: "Head", pivot: [0.0, -8.0, -0.8], rot: [0.0, 0.0, 0.0], boxes: &[IafBox { u: 0.0, v: 0.0, pos: [-2.0, -3.8, -1.6], size: [4.0, 4.0, 4.0], inflate: 0.0, mirror: false }], children: &[] },
        IafPartSpec { name: "Left_Wing", pivot: [1.2, -6.3, 0.4], rot: [0.5236, 0.2618, -1.7453], boxes: &[IafBox { u: 14.0, v: 10.0, pos: [-1.8, -0.5, 0.5], size: [3.0, 12.0, 1.0], inflate: 0.0, mirror: true }], children: &[] },
        IafPartSpec { name: "Left_Leg", pivot: [0.8, -1.5, 0.0], rot: [0.0, 0.0, 0.0], boxes: &[IafBox { u: 5.0, v: 17.0, pos: [-0.6, -0.5, -0.9], size: [1.0, 6.0, 1.0], inflate: 0.0, mirror: false }], children: &[] },
        IafPartSpec { name: "Left_Wing2", pivot: [1.4, -5.0, -0.1], rot: [0.5236, 0.0183, -1.0472], boxes: &[IafBox { u: 24.0, v: 10.0, pos: [-1.8, -0.5, 0.5], size: [3.0, 10.0, 1.0], inflate: 0.0, mirror: true }], children: &[] },
        IafPartSpec { name: "Left_Arm", pivot: [1.8, -7.0, 0.0], rot: [0.0, 0.0, -0.1745], boxes: &[IafBox { u: 0.0, v: 17.0, pos: [-0.6, -0.5, -0.9], size: [1.0, 6.0, 1.0], inflate: 0.0, mirror: false }], children: &[] }
    ] },
];
const PIXIE_TEX: [f32; 2] = [32.0, 32.0];

static SEA_SERPENT_SPEC: &[IafPartSpec] = &[
    IafPartSpec { name: "BodyUpper", pivot: [0.0, 11.0, -10.0], rot: [0.0349, -0.182, 0.0], boxes: &[IafBox { u: 67.0, v: 63.0, pos: [-3.5, -1.8, 0.0], size: [7.0, 6.0, 7.0], inflate: 0.0, mirror: false }], children: &[
        IafPartSpec { name: "BodyLower", pivot: [0.0, -0.3, 6.7], rot: [-0.0367, 0.0, 0.0], boxes: &[IafBox { u: 93.0, v: 47.0, pos: [-3.52, -1.6, -0.5], size: [7.0, 6.0, 8.0], inflate: 0.0, mirror: false }], children: &[
            IafPartSpec { name: "Tail1", pivot: [0.0, 0.4, 5.5], rot: [-0.0349, 0.0, 0.0], boxes: &[IafBox { u: 77.0, v: 35.0, pos: [-2.5, -2.0, 1.0], size: [5.0, 6.0, 6.0], inflate: 0.0, mirror: false }], children: &[
                IafPartSpec { name: "Tail2", pivot: [0.0, -0.1, 5.8], rot: [-0.0175, 0.0, 0.0], boxes: &[IafBox { u: 102.0, v: 34.0, pos: [-2.0, -1.6, 0.9], size: [4.0, 5.0, 8.0], inflate: 0.0, mirror: false }], children: &[
                    IafPartSpec { name: "Tail3", pivot: [0.0, -0.1, 7.7], rot: [0.0175, 0.0, 0.0], boxes: &[IafBox { u: 72.0, v: 21.0, pos: [-2.02, -1.3, 0.9], size: [4.0, 4.0, 9.0], inflate: 0.0, mirror: false }], children: &[
                        IafPartSpec { name: "Tail4", pivot: [0.0, -0.1, 7.9], rot: [0.0175, 0.0, 0.0], boxes: &[IafBox { u: 72.0, v: 21.0, pos: [-2.0, -1.3, 0.9], size: [4.0, 4.0, 9.0], inflate: 0.0, mirror: false }], children: &[
                            IafPartSpec { name: "Tail5", pivot: [0.0, -0.2, 8.6], rot: [0.0175, 0.0, 0.0], boxes: &[IafBox { u: 128.0, v: 20.0, pos: [-1.5, -0.9, 1.0], size: [3.0, 4.0, 12.0], inflate: 0.0, mirror: false }], children: &[
                                IafPartSpec { name: "Tail6", pivot: [0.0, 0.7, 11.0], rot: [0.0037, 0.0, 0.0], boxes: &[IafBox { u: 98.0, v: 15.0, pos: [-1.02, -0.9, 1.0], size: [2.0, 3.0, 12.0], inflate: 0.0, mirror: false }], children: &[
                                    IafPartSpec { name: "TailFinT4", pivot: [0.0, -0.4, 14.9], rot: [3.1416, 0.0, 0.0], boxes: &[IafBox { u: 200.0, v: 49.0, pos: [0.0, -0.4, -2.0], size: [1.0, 6.0, 8.0], inflate: 0.0, mirror: false }], children: &[] },
                                    IafPartSpec { name: "TailFinT3", pivot: [0.0, -0.8, 7.0], rot: [3.1416, -3.1416, 0.0], boxes: &[IafBox { u: 170.0, v: 55.0, pos: [-0.98, -1.0, -2.2], size: [1.0, 5.0, 5.0], inflate: 0.0, mirror: true }], children: &[] },
                                    IafPartSpec { name: "TailFinT2", pivot: [0.0, -1.2, 2.0], rot: [3.1416, 0.0, 0.0], boxes: &[IafBox { u: 185.0, v: 42.0, pos: [0.02, -1.0, -2.9], size: [1.0, 5.0, 6.0], inflate: 0.0, mirror: false }], children: &[] },
                                    IafPartSpec { name: "TailFinB3", pivot: [0.0, 0.4, 14.9], rot: [3.1416, 0.0, -3.1416], boxes: &[IafBox { u: 170.0, v: 24.0, pos: [-1.02, -0.4, -2.0], size: [1.0, 5.0, 8.0], inflate: 0.0, mirror: true }], children: &[] },
                                    IafPartSpec { name: "TailFinB2", pivot: [0.0, 1.2, 6.1], rot: [3.1416, -3.1416, -3.1416], boxes: &[IafBox { u: 200.0, v: 15.0, pos: [0.0, -1.0, -2.0], size: [1.0, 5.0, 5.0], inflate: 0.0, mirror: false }], children: &[] },
                                    IafPartSpec { name: "TailFinB1", pivot: [0.0, 1.0, 2.3], rot: [3.1416, 0.0, -3.1416], boxes: &[IafBox { u: 200.0, v: 30.0, pos: [-1.02, -0.4, -2.0], size: [1.0, 5.0, 5.0], inflate: 0.0, mirror: true }], children: &[] }
                                ] },
                                IafPartSpec { name: "TailFinT1", pivot: [0.0, -0.8, 8.3], rot: [3.1416, 0.0, 0.0], boxes: &[IafBox { u: 19.0, v: 2.0, pos: [0.0, -1.1, -1.7], size: [1.0, 5.0, 9.0], inflate: 0.0, mirror: false }], children: &[] }
                            ] },
                            IafPartSpec { name: "TailFin4", pivot: [0.0, -0.8, 3.2], rot: [3.1416, 0.0, 0.0], boxes: &[IafBox { u: 173.0, v: 0.0, pos: [0.0, -0.4, -6.2], size: [1.0, 5.0, 9.0], inflate: 0.0, mirror: false }], children: &[] }
                        ] },
                        IafPartSpec { name: "TailFin3", pivot: [0.0, -0.8, 4.5], rot: [3.1416, 0.0, 0.0], boxes: &[IafBox { u: 173.0, v: 0.0, pos: [0.0, -0.4, -5.2], size: [1.0, 5.0, 9.0], inflate: 0.0, mirror: false }], children: &[] }
                    ] },
                    IafPartSpec { name: "TailFin2", pivot: [0.0, -0.8, 4.5], rot: [3.1416, 0.0, 0.0], boxes: &[IafBox { u: 154.0, v: 0.0, pos: [0.0, -0.4, -4.0], size: [1.0, 5.0, 7.0], inflate: 0.0, mirror: false }], children: &[] }
                ] },
                IafPartSpec { name: "TailFin1", pivot: [0.0, -0.8, 3.9], rot: [3.1416, 0.0, 0.0], boxes: &[IafBox { u: 139.0, v: 0.0, pos: [0.0, -0.4, -3.8], size: [1.0, 6.0, 6.0], inflate: 0.0, mirror: false }], children: &[] }
            ] },
            IafPartSpec { name: "BodyFinLower", pivot: [0.0, -0.8, 3.8], rot: [3.1416, 0.0, 0.0], boxes: &[IafBox { u: 120.0, v: 0.0, pos: [0.0, -0.4, -3.5], size: [1.0, 5.0, 7.0], inflate: 0.0, mirror: false }], children: &[] }
        ] },
        IafPartSpec { name: "Neck1", pivot: [0.0, 0.6, 1.1], rot: [0.0, 0.0, 0.0], boxes: &[IafBox { u: 57.0, v: 44.0, pos: [-2.5, -2.0, -8.0], size: [5.0, 5.0, 10.0], inflate: 0.0, mirror: false }], children: &[
            IafPartSpec { name: "Neck2", pivot: [0.0, -0.7, -7.3], rot: [0.0, 0.0, 0.0], boxes: &[IafBox { u: 42.0, v: 77.0, pos: [-2.0, -0.8, -7.0], size: [4.0, 4.0, 8.0], inflate: 0.0, mirror: false }], children: &[
                IafPartSpec { name: "Neck3", pivot: [0.0, 0.3, -7.5], rot: [0.0, 0.0, 0.0], boxes: &[IafBox { u: 25.0, v: 64.0, pos: [-2.0, -1.1, -4.91], size: [4.0, 4.0, 6.0], inflate: 0.0, mirror: false }], children: &[
                    IafPartSpec { name: "NeckFin3", pivot: [0.0, -0.8, -4.9], rot: [3.1416, 0.0, 0.0], boxes: &[IafBox { u: 42.0, v: 2.0, pos: [0.0, -0.4, -5.0], size: [1.0, 6.0, 5.0], inflate: 0.0, mirror: false }], children: &[] },
                    IafPartSpec { name: "Head", pivot: [0.0, 2.4, -2.7], rot: [0.0, 0.0, 0.0], boxes: &[IafBox { u: 6.0, v: 54.0, pos: [-2.5, -3.5, -4.1], size: [5.0, 4.0, 4.0], inflate: 0.0, mirror: false }], children: &[
                        IafPartSpec { name: "HeadFront", pivot: [0.0, -0.7, -3.9], rot: [0.014, 0.0, 0.0], boxes: &[IafBox { u: 6.0, v: 44.0, pos: [-1.5, -2.8, -7.0], size: [3.0, 3.0, 7.0], inflate: 0.0, mirror: false }], children: &[
                            IafPartSpec { name: "Teeth1", pivot: [-0.1, 0.0, -1.02], rot: [0.0, 0.0, 0.0], boxes: &[IafBox { u: 6.0, v: 16.0, pos: [-1.6, 0.1, -6.0], size: [2.0, 1.0, 6.0], inflate: 0.0, mirror: false }], children: &[] },
                            IafPartSpec { name: "Teeth2", pivot: [0.0, 0.0, -1.02], rot: [0.0, 0.0, 0.0], boxes: &[IafBox { u: 6.0, v: 16.0, pos: [-0.4, 0.1, -6.0], size: [2.0, 1.0, 6.0], inflate: 0.0, mirror: true }], children: &[] }
                        ] },
                        IafPartSpec { name: "Jaw", pivot: [0.0, -0.6, -3.8], rot: [0.0, 0.0, 0.0], boxes: &[IafBox { u: 34.0, v: 55.0, pos: [-1.5, 0.1, -6.6], size: [3.0, 1.0, 7.0], inflate: 0.0, mirror: false }], children: &[
                            IafPartSpec { name: "Teeth2Bottom", pivot: [0.0, 0.3, -1.1], rot: [0.0, 0.0, -3.1416], boxes: &[IafBox { u: 5.0, v: 16.0, pos: [-1.52, 0.1, -5.5], size: [1.0, 1.0, 6.0], inflate: 0.0, mirror: false }], children: &[] },
                            IafPartSpec { name: "Teeth1Bottom", pivot: [0.0, 0.3, -1.1], rot: [0.0, 0.0, -3.1416], boxes: &[IafBox { u: 5.0, v: 16.0, pos: [0.52, 0.1, -5.5], size: [1.0, 1.0, 6.0], inflate: 0.0, mirror: true }], children: &[] }
                        ] },
                        IafPartSpec { name: "HeadFinL", pivot: [-1.5, -2.0, -2.2], rot: [1.5708, 0.4189, -3.1416], boxes: &[IafBox { u: 200.0, v: 0.0, pos: [-0.5, 1.0, -3.0], size: [1.0, 6.0, 6.0], inflate: 0.0, mirror: true }], children: &[] },
                        IafPartSpec { name: "HeadFinR", pivot: [1.5, -2.0, -2.2], rot: [1.5708, -0.4189, 3.1416], boxes: &[IafBox { u: 200.0, v: 0.0, pos: [-0.5, 1.0, -3.0], size: [1.0, 6.0, 6.0], inflate: 0.0, mirror: false }], children: &[] }
                    ] }
                ] },
                IafPartSpec { name: "NeckFin2", pivot: [0.0, -0.8, -1.0], rot: [3.1416, 0.0, 0.0], boxes: &[IafBox { u: 62.0, v: 1.0, pos: [0.02, -0.4, -2.0], size: [1.0, 5.0, 9.0], inflate: 0.0, mirror: false }], children: &[] }
            ] },
            IafPartSpec { name: "NeckFin1", pivot: [0.0, -0.8, -2.4], rot: [3.1416, 0.0, 0.0], boxes: &[IafBox { u: 80.0, v: 0.0, pos: [0.0, 0.0, -2.0], size: [1.0, 5.0, 8.0], inflate: 0.0, mirror: false }], children: &[] }
        ] },
        IafPartSpec { name: "BodyFinUpper", pivot: [0.0, -0.8, 4.4], rot: [3.1416, 0.0, 0.0], boxes: &[IafBox { u: 100.0, v: 0.0, pos: [0.0, -0.4, -3.2], size: [1.0, 6.0, 7.0], inflate: 0.0, mirror: false }], children: &[] }
    ] },
];
const SEA_SERPENT_TEX: [f32; 2] = [256.0, 128.0];

static SIREN_SPEC: &[IafPartSpec] = &[
    IafPartSpec { name: "Tail_1", pivot: [0.0, 22.2, -0.2], rot: [1.5708, 0.0, 0.0], boxes: &[IafBox { u: 0.0, v: 35.0, pos: [-4.0, -0.1, -1.8], size: [8.0, 11.0, 5.0], inflate: 0.1, mirror: false }], children: &[
        IafPartSpec { name: "Fin1", pivot: [0.0, 6.1, 1.9], rot: [0.0, 0.0, 0.0], boxes: &[IafBox { u: 84.0, v: 34.0, pos: [-1.0, -5.4, 0.8], size: [1.0, 11.0, 3.0], inflate: 0.0, mirror: false }], children: &[] },
        IafPartSpec { name: "Tail_2", pivot: [0.0, 10.4, 0.1], rot: [0.0, 0.0, 0.0], boxes: &[IafBox { u: 27.0, v: 34.0, pos: [-3.5, 0.0, -1.9], size: [7.0, 11.0, 5.0], inflate: 0.0, mirror: false }], children: &[
            IafPartSpec { name: "Fin2", pivot: [0.0, 5.8, 1.9], rot: [0.0, 0.0, 0.0], boxes: &[IafBox { u: 72.0, v: 34.0, pos: [-1.0, -5.5, 0.8], size: [1.0, 11.0, 4.0], inflate: 0.0, mirror: false }], children: &[] },
            IafPartSpec { name: "Tail_3", pivot: [0.0, 10.4, 0.1], rot: [0.0, 0.0, 0.0], boxes: &[IafBox { u: 52.0, v: 34.0, pos: [-3.0, 0.0, -1.9], size: [6.0, 13.0, 4.0], inflate: 0.0, mirror: false }], children: &[
                IafPartSpec { name: "Fin3", pivot: [0.0, 6.1, 1.9], rot: [0.0, 0.0, 0.0], boxes: &[IafBox { u: 72.0, v: 15.0, pos: [-0.9, -5.5, 0.3], size: [1.0, 13.0, 3.0], inflate: 0.0, mirror: false }], children: &[] },
                IafPartSpec { name: "FlukeL", pivot: [0.0, 12.3, 0.1], rot: [-0.0349, -0.0873, -0.5236], boxes: &[IafBox { u: 106.0, v: 34.0, pos: [-3.5, -0.1, -0.5], size: [7.0, 11.0, 1.0], inflate: 0.0, mirror: false }], children: &[] },
                IafPartSpec { name: "FlukeR", pivot: [0.0, 12.3, 0.1], rot: [-0.0349, 0.0873, 0.5236], boxes: &[IafBox { u: 106.0, v: 34.0, pos: [-3.5, -0.1, -0.5], size: [7.0, 11.0, 1.0], inflate: 0.0, mirror: true }], children: &[] }
            ] }
        ] },
        IafPartSpec { name: "Body", pivot: [0.0, 0.9, 1.0], rot: [-0.8196, 0.0, 0.0], boxes: &[IafBox { u: 16.0, v: 16.0, pos: [-4.0, -12.0, -2.0], size: [8.0, 12.0, 4.0], inflate: 0.0, mirror: false }], children: &[
            IafPartSpec { name: "Left_Arm", pivot: [5.0, -10.0, 0.0], rot: [-0.6981, 0.0, 0.0], boxes: &[IafBox { u: 40.0, v: 16.0, pos: [-1.0, -2.0, -2.0], size: [3.0, 12.0, 4.0], inflate: 0.0, mirror: true }], children: &[] },
            IafPartSpec { name: "Neck", pivot: [0.0, -12.0, 0.0], rot: [0.0, 0.0, 0.0], boxes: &[IafBox { u: 40.0, v: 8.0, pos: [-3.0, -3.7, -1.0], size: [6.0, 4.0, 1.0], inflate: 0.0, mirror: false }], children: &[] },
            IafPartSpec { name: "Head", pivot: [0.0, -12.0, 0.0], rot: [-0.4554, 0.0, 0.0], boxes: &[IafBox { u: 0.0, v: 0.0, pos: [-4.0, -8.0, -4.0], size: [8.0, 8.0, 8.0], inflate: 0.0, mirror: false }], children: &[
                IafPartSpec { name: "HairR", pivot: [-1.8, -7.8, 3.2], rot: [-2.5831, 0.0, 0.0873], boxes: &[IafBox { u: 80.0, v: 16.0, pos: [-1.9, -10.7, -0.3], size: [2.0, 11.0, 4.0], inflate: 0.0, mirror: false }], children: &[] },
                IafPartSpec { name: "Mouth", pivot: [0.5, -1.3, 0.0], rot: [-0.3643, 0.0, 0.0], boxes: &[IafBox { u: 38.0, v: 0.0, pos: [-2.5, -0.6, -4.6], size: [4.0, 3.0, 2.0], inflate: 0.0, mirror: false }], children: &[] },
                IafPartSpec { name: "Hair1", pivot: [0.0, -7.8, 3.2], rot: [-2.1855, 0.0, 0.0], boxes: &[IafBox { u: 80.0, v: 16.0, pos: [-3.5, -10.7, -0.3], size: [7.0, 11.0, 4.0], inflate: 0.0, mirror: false }], children: &[
                    IafPartSpec { name: "Hair2", pivot: [0.0, -1.5, 2.9], rot: [-0.2276, 0.0, 0.0], boxes: &[IafBox { u: 81.0, v: 16.0, pos: [-3.5, -11.9, 0.2], size: [7.0, 11.0, 3.0], inflate: 0.0, mirror: false }], children: &[] }
                ] },
                IafPartSpec { name: "Jaw", pivot: [0.0, 0.0, 0.0], rot: [0.0456, 0.0, 0.0], boxes: &[IafBox { u: 24.0, v: 0.0, pos: [-2.0, -0.6, -4.6], size: [4.0, 1.0, 3.0], inflate: 0.0, mirror: false }], children: &[] },
                IafPartSpec { name: "HairL", pivot: [1.8, -7.3, 3.2], rot: [-2.5831, 0.0, -0.0873], boxes: &[IafBox { u: 80.0, v: 16.0, pos: [0.1, -10.7, -0.3], size: [2.0, 11.0, 4.0], inflate: 0.0, mirror: true }], children: &[] }
            ] },
            IafPartSpec { name: "Right_Arm", pivot: [-5.0, -10.0, 0.0], rot: [-0.6981, 0.0456, 0.0], boxes: &[IafBox { u: 40.0, v: 16.0, pos: [-2.0, -2.0, -2.0], size: [3.0, 12.0, 4.0], inflate: 0.0, mirror: false }], children: &[] }
        ] }
    ] },
];
const SIREN_TEX: [f32; 2] = [128.0, 64.0];

static STONE_STATUE_SPEC: &[IafPartSpec] = &[
    IafPartSpec { name: "head", pivot: [0.0, 0.0, 0.0], rot: [0.0, 0.0, 0.0], boxes: &[IafBox { u: 0.0, v: 0.0, pos: [-4.0, -8.0, -4.0], size: [8.0, 8.0, 8.0], inflate: 0.0, mirror: false }], children: &[] },
    IafPartSpec { name: "body", pivot: [0.0, 0.0, 0.0], rot: [0.0, 0.0, 0.0], boxes: &[IafBox { u: 16.0, v: 16.0, pos: [-4.0, 0.0, -2.0], size: [8.0, 12.0, 4.0], inflate: 0.0, mirror: false }], children: &[] },
    IafPartSpec { name: "right_arm", pivot: [-5.0, 2.0, 0.0], rot: [0.0, 0.0, 0.0], boxes: &[IafBox { u: 40.0, v: 16.0, pos: [-3.0, -2.0, -2.0], size: [4.0, 12.0, 4.0], inflate: 0.0, mirror: false }], children: &[] },
    IafPartSpec { name: "left_arm", pivot: [5.0, 2.0, 0.0], rot: [0.0, 0.0, 0.0], boxes: &[IafBox { u: 32.0, v: 48.0, pos: [-1.0, -2.0, -2.0], size: [4.0, 12.0, 4.0], inflate: 0.0, mirror: false }], children: &[] },
    IafPartSpec { name: "right_leg", pivot: [-1.9, 12.0, 0.0], rot: [0.0, 0.0, 0.0], boxes: &[IafBox { u: 0.0, v: 16.0, pos: [-2.0, 0.0, -2.0], size: [4.0, 12.0, 4.0], inflate: 0.0, mirror: false }], children: &[] },
    IafPartSpec { name: "left_leg", pivot: [1.9, 12.0, 0.0], rot: [0.0, 0.0, 0.0], boxes: &[IafBox { u: 16.0, v: 48.0, pos: [-2.0, 0.0, -2.0], size: [4.0, 12.0, 4.0], inflate: 0.0, mirror: false }], children: &[] },
];
const STONE_STATUE_TEX: [f32; 2] = [64.0, 64.0];

static STYMPHALIAN_BIRD_SPEC: &[IafPartSpec] = &[
    IafPartSpec { name: "Body", pivot: [0.0, 7.0, -4.0], rot: [-0.182, 0.0, 0.0], boxes: &[IafBox { u: 34.0, v: 47.0, pos: [-4.0, -3.0, -6.0], size: [8.0, 7.0, 7.0], inflate: 0.0, mirror: false }], children: &[
        IafPartSpec { name: "WingR", pivot: [-3.0, -1.6, -1.2], rot: [0.0873, 0.0, 0.1745], boxes: &[IafBox { u: 100.0, v: 107.0, pos: [-0.9, 0.0, -5.0], size: [1.0, 8.0, 12.0], inflate: 0.0, mirror: false }], children: &[
            IafPartSpec { name: "WingR2", pivot: [-0.4, 7.6, -2.8], rot: [1.4835, 0.0, 0.1745], boxes: &[IafBox { u: 80.0, v: 90.0, pos: [-0.4, -2.5, -2.1], size: [1.0, 11.0, 11.0], inflate: 0.0, mirror: false }], children: &[
                IafPartSpec { name: "WingR21", pivot: [0.5, 0.0, 0.0], rot: [0.0, 0.0, 0.0], boxes: &[IafBox { u: 80.0, v: 90.0, pos: [-0.4, -2.5, -2.1], size: [1.0, 11.0, 11.0], inflate: 0.0, mirror: false }], children: &[] },
                IafPartSpec { name: "WingR3", pivot: [0.0, 7.6, 0.0], rot: [0.1222, -0.1745, -0.0873], boxes: &[IafBox { u: 96.0, v: 60.0, pos: [-0.3, -0.1, -2.0], size: [1.0, 14.0, 10.0], inflate: 0.0, mirror: false }], children: &[
                    IafPartSpec { name: "FingerR2", pivot: [0.1, 11.0, 2.0], rot: [0.2443, 0.0, 0.0], boxes: &[IafBox { u: 50.0, v: 80.0, pos: [-0.2, -0.1, -2.0], size: [1.0, 14.0, 3.0], inflate: 0.0, mirror: true }], children: &[] },
                    IafPartSpec { name: "FingerR1", pivot: [0.0, 11.0, 0.1], rot: [0.2793, 0.0, 0.0], boxes: &[IafBox { u: 60.0, v: 80.0, pos: [-0.2, -0.1, -2.0], size: [1.0, 11.0, 3.0], inflate: 0.0, mirror: true }], children: &[] },
                    IafPartSpec { name: "FingerR4", pivot: [0.0, 11.6, 6.6], rot: [0.0, 0.0, 0.0], boxes: &[IafBox { u: 30.0, v: 80.0, pos: [-0.1, -0.1, -2.0], size: [1.0, 11.0, 3.0], inflate: 0.0, mirror: true }], children: &[] },
                    IafPartSpec { name: "FingerR3", pivot: [0.0, 11.0, 4.5], rot: [0.1396, 0.0, 0.0], boxes: &[IafBox { u: 40.0, v: 80.0, pos: [-0.2, -0.1, -2.0], size: [1.0, 16.0, 3.0], inflate: 0.0, mirror: true }], children: &[] }
                ] }
            ] }
        ] },
        IafPartSpec { name: "Neck1", pivot: [0.0, -0.5, -5.0], rot: [-0.4554, 0.0, 0.0], boxes: &[IafBox { u: 0.0, v: 27.0, pos: [-2.5, -1.8, -3.9], size: [5.0, 5.0, 5.0], inflate: 0.0, mirror: false }], children: &[
            IafPartSpec { name: "NeckPivot", pivot: [0.0, 1.4, -2.0], rot: [-0.6829, 0.0, 0.0], boxes: &[], children: &[
                IafPartSpec { name: "Neck2", pivot: [0.0, 0.0, 0.0], rot: [0.0, 0.0, 0.0], boxes: &[IafBox { u: 21.0, v: 25.0, pos: [-1.5, -2.21, -9.61], size: [3.0, 4.0, 10.0], inflate: 0.0, mirror: false }], children: &[
                    IafPartSpec { name: "HeadPivot", pivot: [0.0, 0.2, -8.2], rot: [1.5026, 0.0, 0.0], boxes: &[], children: &[
                        IafPartSpec { name: "HeadBase", pivot: [0.0, 0.0, 0.0], rot: [0.0, 0.0, 0.0], boxes: &[IafBox { u: 0.0, v: 16.0, pos: [-2.0, -2.91, -2.8], size: [4.0, 4.0, 5.0], inflate: 0.0, mirror: false }], children: &[
                            IafPartSpec { name: "Jaw", pivot: [0.0, 0.0, -2.6], rot: [-0.182, 0.0, 0.0], boxes: &[IafBox { u: 14.0, v: 11.0, pos: [-1.0, -0.7, -4.5], size: [2.0, 1.0, 6.0], inflate: 0.0, mirror: false }], children: &[] },
                            IafPartSpec { name: "HeadFront", pivot: [0.0, -0.4, -2.5], rot: [0.0456, 0.0, 0.0], boxes: &[IafBox { u: 0.0, v: 9.0, pos: [-1.0, -2.4, -4.6], size: [2.0, 2.0, 5.0], inflate: 0.0, mirror: false }], children: &[
                                IafPartSpec { name: "uppernail", pivot: [0.0, -0.8, -4.8], rot: [1.6846, 0.0, 0.0], boxes: &[IafBox { u: 11.0, v: 4.0, pos: [-0.5, -0.4, -2.0], size: [1.0, 1.0, 3.0], inflate: 0.0, mirror: false }], children: &[] }
                            ] },
                            IafPartSpec { name: "Crest1", pivot: [0.0, -1.6, -2.0], rot: [0.5918, 0.0, 0.0], boxes: &[IafBox { u: 68.0, v: 20.0, pos: [-0.5, -1.21, 1.39], size: [1.0, 3.0, 8.0], inflate: 0.0, mirror: false }], children: &[
                                IafPartSpec { name: "Crest2", pivot: [0.0, 0.4, 0.2], rot: [-0.3187, 0.0, 0.0], boxes: &[IafBox { u: 68.0, v: 20.0, pos: [-0.5, -1.21, 0.39], size: [1.0, 3.0, 8.0], inflate: 0.0, mirror: false }], children: &[
                                    IafPartSpec { name: "Crest3", pivot: [0.0, 0.4, 0.2], rot: [-0.3187, 0.0, 0.0], boxes: &[IafBox { u: 68.0, v: 20.0, pos: [-0.5, -1.21, 0.39], size: [1.0, 3.0, 8.0], inflate: 0.0, mirror: false }], children: &[] }
                                ] }
                            ] }
                        ] }
                    ] }
                ] }
            ] }
        ] },
        IafPartSpec { name: "LowerBody", pivot: [0.0, 0.0, 0.7], rot: [-0.0911, 0.0, 0.0], boxes: &[IafBox { u: 23.0, v: 12.0, pos: [-3.5, -2.7, -0.1], size: [7.0, 4.0, 7.0], inflate: 0.0, mirror: false }], children: &[
            IafPartSpec { name: "TailR1", pivot: [0.0, -0.2, 6.1], rot: [1.5708, 0.0349, 0.0], boxes: &[IafBox { u: 54.0, v: 5.0, pos: [-0.5, 0.0, 0.0], size: [3.0, 16.0, 1.0], inflate: 0.0, mirror: true }], children: &[] },
            IafPartSpec { name: "BackLegR1", pivot: [-2.5, 1.1, 1.6], rot: [0.5463, 0.0, 0.0873], boxes: &[IafBox { u: 20.0, v: 52.0, pos: [-1.0, 0.0, -1.5], size: [2.0, 5.0, 3.0], inflate: 0.0, mirror: false }], children: &[
                IafPartSpec { name: "BackLegR2", pivot: [0.0, 4.4, 0.2], rot: [-0.4363, 0.0, 0.0], boxes: &[IafBox { u: 17.0, v: 42.0, pos: [-0.5, 0.0, -0.7], size: [1.0, 11.0, 2.0], inflate: 0.0, mirror: false }], children: &[
                    IafPartSpec { name: "ToeL4_1", pivot: [0.0, 10.8, 0.2], rot: [-1.5935, 0.6109, 0.0], boxes: &[IafBox { u: 0.0, v: 43.0, pos: [-0.5, -0.5, -0.7], size: [1.0, 4.0, 2.0], inflate: 0.0, mirror: true }], children: &[] },
                    IafPartSpec { name: "ToeR2", pivot: [0.0, 10.8, 0.2], rot: [-1.5935, -0.6109, 0.0], boxes: &[IafBox { u: 0.0, v: 43.0, pos: [-0.5, -0.5, -0.7], size: [1.0, 4.0, 2.0], inflate: 0.0, mirror: true }], children: &[] },
                    IafPartSpec { name: "ToeR3", pivot: [0.0, 10.8, -0.7], rot: [-1.5481, 0.0, 0.0], boxes: &[IafBox { u: 0.0, v: 43.0, pos: [-0.5, -0.5, -0.7], size: [1.0, 4.0, 2.0], inflate: 0.0, mirror: true }], children: &[] },
                    IafPartSpec { name: "ToeR1", pivot: [0.0, 11.1, 0.2], rot: [-2.0033, 3.1416, 0.0], boxes: &[IafBox { u: 0.0, v: 43.0, pos: [-0.5, -0.5, -0.7], size: [1.0, 4.0, 2.0], inflate: 0.0, mirror: true }], children: &[] }
                ] }
            ] },
            IafPartSpec { name: "TailL2", pivot: [0.0, 0.1, 7.0], rot: [1.5708, 0.0873, -0.1222], boxes: &[IafBox { u: 52.0, v: 25.0, pos: [-3.5, 0.0, 0.0], size: [5.0, 12.0, 1.0], inflate: 0.0, mirror: false }], children: &[] },
            IafPartSpec { name: "BackLegL1", pivot: [2.5, 1.1, 1.6], rot: [0.5463, 0.0, -0.0873], boxes: &[IafBox { u: 20.0, v: 52.0, pos: [-1.0, 0.0, -1.5], size: [2.0, 5.0, 3.0], inflate: 0.0, mirror: true }], children: &[
                IafPartSpec { name: "BackLegL2", pivot: [0.0, 4.4, 0.2], rot: [-0.4363, 0.0, 0.0], boxes: &[IafBox { u: 17.0, v: 42.0, pos: [-0.5, 0.0, -0.7], size: [1.0, 11.0, 2.0], inflate: 0.0, mirror: true }], children: &[
                    IafPartSpec { name: "ToeL1", pivot: [0.0, 11.1, 0.2], rot: [-2.0033, 3.1416, 0.0], boxes: &[IafBox { u: 0.0, v: 43.0, pos: [-0.5, -0.5, -0.7], size: [1.0, 4.0, 2.0], inflate: 0.0, mirror: true }], children: &[] },
                    IafPartSpec { name: "ToeL2", pivot: [0.0, 10.8, 0.2], rot: [-1.5935, 0.6109, 0.0], boxes: &[IafBox { u: 0.0, v: 43.0, pos: [-0.5, -0.5, -0.7], size: [1.0, 4.0, 2.0], inflate: 0.0, mirror: true }], children: &[] },
                    IafPartSpec { name: "ToeL3", pivot: [0.0, 10.8, -0.7], rot: [-1.5935, 0.0, 0.0], boxes: &[IafBox { u: 0.0, v: 43.0, pos: [-0.5, -0.5, -0.7], size: [1.0, 4.0, 2.0], inflate: 0.0, mirror: true }], children: &[] },
                    IafPartSpec { name: "ToeL4", pivot: [0.0, 10.8, 0.2], rot: [-1.5935, -0.6109, 0.0], boxes: &[IafBox { u: 0.0, v: 43.0, pos: [-0.5, -0.5, -0.7], size: [1.0, 4.0, 2.0], inflate: 0.0, mirror: true }], children: &[] }
                ] }
            ] },
            IafPartSpec { name: "TailL1", pivot: [0.0, -0.2, 6.1], rot: [1.5708, -0.0349, 0.0], boxes: &[IafBox { u: 54.0, v: 5.0, pos: [-2.5, 0.0, 0.0], size: [3.0, 16.0, 1.0], inflate: 0.0, mirror: false }], children: &[] },
            IafPartSpec { name: "Lowerbodytilt", pivot: [0.0, 3.2, -3.5], rot: [1.7301, 0.0, 0.0], boxes: &[IafBox { u: 0.0, v: 54.0, pos: [-3.0, 2.4, -0.9], size: [6.0, 8.0, 4.0], inflate: 0.0, mirror: false }], children: &[] },
            IafPartSpec { name: "TailR2", pivot: [0.0, 0.1, 7.0], rot: [1.5708, -0.0873, 0.1222], boxes: &[IafBox { u: 52.0, v: 25.0, pos: [-1.5, 0.0, 0.0], size: [5.0, 12.0, 1.0], inflate: 0.0, mirror: true }], children: &[] }
        ] },
        IafPartSpec { name: "WingL", pivot: [3.0, -1.6, -1.2], rot: [0.0873, 0.0, -0.1745], boxes: &[IafBox { u: 100.0, v: 107.0, pos: [-0.1, 0.0, -5.0], size: [1.0, 8.0, 12.0], inflate: 0.0, mirror: true }], children: &[
            IafPartSpec { name: "WingL2", pivot: [0.4, 7.6, -2.8], rot: [1.4835, 0.0, -0.1745], boxes: &[IafBox { u: 80.0, v: 90.0, pos: [-0.6, -2.5, -2.1], size: [1.0, 11.0, 11.0], inflate: 0.0, mirror: true }], children: &[
                IafPartSpec { name: "WingL3", pivot: [0.0, 7.6, 0.0], rot: [0.1222, 0.1745, 0.0911], boxes: &[IafBox { u: 96.0, v: 60.0, pos: [-0.7, -0.1, -2.0], size: [1.0, 14.0, 10.0], inflate: 0.0, mirror: true }], children: &[
                    IafPartSpec { name: "FingerL2", pivot: [-0.1, 11.0, 2.0], rot: [0.2443, 0.0, 0.0], boxes: &[IafBox { u: 50.0, v: 80.0, pos: [-0.8, -0.1, -2.0], size: [1.0, 14.0, 3.0], inflate: 0.0, mirror: false }], children: &[] },
                    IafPartSpec { name: "FingerL1", pivot: [0.0, 11.0, 0.1], rot: [0.2793, 0.0, 0.0], boxes: &[IafBox { u: 60.0, v: 80.0, pos: [-0.8, -0.1, -2.0], size: [1.0, 11.0, 3.0], inflate: 0.0, mirror: false }], children: &[] },
                    IafPartSpec { name: "FingerL4", pivot: [0.0, 11.0, 6.6], rot: [0.0, 0.0, 0.0], boxes: &[IafBox { u: 30.0, v: 80.0, pos: [-0.9, -0.1, -2.0], size: [1.0, 11.0, 3.0], inflate: 0.0, mirror: false }], children: &[] },
                    IafPartSpec { name: "FingerL3", pivot: [0.0, 11.0, 4.4], rot: [0.1396, 0.0, 0.0], boxes: &[IafBox { u: 40.0, v: 80.0, pos: [-0.8, -0.1, -2.0], size: [1.0, 16.0, 3.0], inflate: 0.0, mirror: false }], children: &[] }
                ] },
                IafPartSpec { name: "WingL21", pivot: [-0.5, 0.0, 0.0], rot: [0.0, 0.0, 0.0], boxes: &[IafBox { u: 80.0, v: 90.0, pos: [-0.4, -2.5, -2.1], size: [1.0, 11.0, 11.0], inflate: 0.0, mirror: true }], children: &[] }
            ] }
        ] }
    ] },
];
const STYMPHALIAN_BIRD_TEX: [f32; 2] = [128.0, 128.0];

static TIDE_TRIDENT_SPEC: &[IafPartSpec] = &[
    IafPartSpec { name: "shaft", pivot: [0.0, 14.0, 0.0], rot: [0.0, 0.0, 0.0], boxes: &[IafBox { u: 0.0, v: 0.0, pos: [-0.5, -11.0, -0.5], size: [1.0, 24.0, 1.0], inflate: 0.0, mirror: false }], children: &[
        IafPartSpec { name: "base", pivot: [0.0, -12.0, 0.0], rot: [0.0, 1.5708, 0.0], boxes: &[IafBox { u: 5.0, v: 5.0, pos: [-1.5, -2.0, -0.5], size: [3.0, 3.0, 1.0], inflate: 0.0, mirror: false }], children: &[
            IafPartSpec { name: "fins", pivot: [0.0, 0.0, 0.0], rot: [0.0, 0.0, 0.0], boxes: &[IafBox { u: 5.0, v: 12.0, pos: [-5.5, -1.0, 0.0], size: [11.0, 7.0, 0.0], inflate: 0.0, mirror: false }], children: &[] },
            IafPartSpec { name: "blade_A", pivot: [-1.4, 0.0, 0.0], rot: [0.0, 0.0, -0.384], boxes: &[IafBox { u: 17.0, v: 0.0, pos: [-0.5, -5.0, -0.5], size: [1.0, 4.0, 1.0], inflate: 0.0, mirror: false }], children: &[
                IafPartSpec { name: "blade_A_2", pivot: [0.0, -4.0, 0.0], rot: [0.0, 0.0, 0.0349], boxes: &[IafBox { u: 28.0, v: 0.0, pos: [0.5, -2.0, -0.5], size: [1.0, 1.0, 1.0], inflate: 0.0, mirror: true }], children: &[] }
            ] },
            IafPartSpec { name: "blade_B", pivot: [0.0, -2.0, 0.0], rot: [0.0, 0.0, 0.0], boxes: &[IafBox { u: 23.0, v: 0.0, pos: [-0.5, -5.0, -0.5], size: [1.0, 5.0, 1.0], inflate: 0.0, mirror: false }], children: &[] },
            IafPartSpec { name: "blade_C", pivot: [1.4, 0.0, 0.0], rot: [0.0, 0.0, 0.384], boxes: &[IafBox { u: 17.0, v: 0.0, pos: [-0.5, -5.0, -0.5], size: [1.0, 4.0, 1.0], inflate: 0.0, mirror: true }], children: &[
                IafPartSpec { name: "blade_C_2", pivot: [0.0, -4.0, 0.0], rot: [0.0, 0.0, 0.0349], boxes: &[IafBox { u: 28.0, v: 0.0, pos: [-1.5, -2.0, -0.5], size: [1.0, 1.0, 1.0], inflate: 0.0, mirror: true }], children: &[] }
            ] }
        ] }
    ] },
];
const TIDE_TRIDENT_TEX: [f32; 2] = [64.0, 32.0];

static TROLL_SPEC: &[IafPartSpec] = &[
    IafPartSpec { name: "body", pivot: [0.0, -2.4, 0.0], rot: [0.0, 0.0, 0.0], boxes: &[IafBox { u: 88.0, v: 46.0, pos: [-5.0, -7.0, -3.0], size: [10.0, 9.0, 8.0], inflate: 0.0, mirror: false }], children: &[
        IafPartSpec { name: "leftleg", pivot: [4.0, 1.2, 1.0], rot: [-0.2618, 0.0, -0.0873], boxes: &[IafBox { u: 0.0, v: 45.0, pos: [-3.0, 1.0, -2.0], size: [6.0, 13.0, 6.0], inflate: 0.0, mirror: true }], children: &[
            IafPartSpec { name: "leftleg2", pivot: [0.0, 9.6, -0.2], rot: [0.3491, 0.0, 0.0873], boxes: &[IafBox { u: 0.0, v: 15.0, pos: [-3.0, 1.0, -2.0], size: [6.0, 15.0, 6.0], inflate: 0.0, mirror: true }], children: &[] }
        ] },
        IafPartSpec { name: "upperBody", pivot: [0.0, -6.0, 1.3], rot: [0.3187, 0.0, 0.0], boxes: &[IafBox { u: 85.0, v: 21.0, pos: [-6.0, -13.9, -4.1], size: [12.0, 14.0, 9.0], inflate: 0.0, mirror: false }], children: &[
            IafPartSpec { name: "head", pivot: [0.0, -15.8, -1.0], rot: [-0.182, 0.0, 0.0], boxes: &[IafBox { u: 90.0, v: 0.0, pos: [-4.0, -8.0, -4.0], size: [8.0, 10.0, 8.0], inflate: 0.0, mirror: false }], children: &[
                IafPartSpec { name: "mouth", pivot: [0.0, 0.3, -1.0], rot: [-0.182, 0.0, 0.0], boxes: &[IafBox { u: 114.0, v: 0.0, pos: [-2.5, -0.6, -4.6], size: [5.0, 3.0, 2.0], inflate: 0.0, mirror: false }], children: &[] },
                IafPartSpec { name: "jaw", pivot: [0.0, 2.3, -2.0], rot: [-0.0911, 0.0, 0.0], boxes: &[IafBox { u: 40.0, v: 11.0, pos: [-2.0, -0.6, -4.6], size: [4.0, 2.0, 6.0], inflate: 0.0, mirror: false }], children: &[
                    IafPartSpec { name: "hornL", pivot: [1.3, -1.5, -1.0], rot: [-0.5918, 2.6407, -0.1745], boxes: &[IafBox { u: 60.0, v: 101.0, pos: [-1.5, -0.5, 0.0], size: [2.0, 2.0, 7.0], inflate: 0.0, mirror: true }], children: &[
                        IafPartSpec { name: "hornL2", pivot: [-0.5, 1.3, 6.6], rot: [1.4114, 0.0, 0.0], boxes: &[IafBox { u: 46.0, v: 90.0, pos: [-1.01, -0.8, 0.0], size: [2.0, 2.0, 7.0], inflate: 0.0, mirror: true }], children: &[] }
                    ] },
                    IafPartSpec { name: "hornR", pivot: [-1.3, -1.5, -1.0], rot: [-0.7741, -2.9596, 0.2731], boxes: &[IafBox { u: 60.0, v: 101.0, pos: [-0.5, -0.5, 0.0], size: [2.0, 2.0, 7.0], inflate: 0.0, mirror: true }], children: &[
                        IafPartSpec { name: "hornR2", pivot: [-0.5, 1.3, 6.6], rot: [1.2748, 0.0, 0.0], boxes: &[IafBox { u: 46.0, v: 90.0, pos: [-0.01, -0.8, 0.0], size: [2.0, 2.0, 7.0], inflate: 0.0, mirror: true }], children: &[] }
                    ] },
                    IafPartSpec { name: "teeth", pivot: [0.0, 2.0, -1.0], rot: [0.0, 0.0, 0.0], boxes: &[IafBox { u: 39.0, v: 0.0, pos: [-2.1, -3.6, -3.6], size: [4.0, 2.0, 6.0], inflate: 0.0, mirror: false }], children: &[] }
                ] },
                IafPartSpec { name: "nose", pivot: [0.0, -4.5, -0.2], rot: [-0.5463, 0.0, 0.0], boxes: &[IafBox { u: 114.0, v: 100.0, pos: [-1.0, -0.6, -4.6], size: [2.0, 5.0, 2.0], inflate: 0.0, mirror: false }], children: &[
                    IafPartSpec { name: "nose2", pivot: [0.0, 5.1, -3.0], rot: [-1.2748, 0.0, 0.0], boxes: &[IafBox { u: 114.0, v: 120.0, pos: [-1.5, -1.8, -1.6], size: [3.0, 4.0, 2.0], inflate: 0.0, mirror: false }], children: &[] }
                ] }
            ] },
            IafPartSpec { name: "leftarm", pivot: [5.0, -11.2, -0.4], rot: [-0.1367, 0.0, -0.1745], boxes: &[IafBox { u: 64.0, v: 0.0, pos: [0.0, -2.0, -2.0], size: [6.0, 13.0, 7.0], inflate: 0.0, mirror: true }], children: &[
                IafPartSpec { name: "leftarm2", pivot: [2.1, 10.0, -0.1], rot: [-0.3187, 0.0, 0.0], boxes: &[IafBox { u: 60.0, v: 24.0, pos: [-2.0, -5.0, -1.7], size: [5.0, 16.0, 7.0], inflate: 0.0, mirror: true }], children: &[] }
            ] },
            IafPartSpec { name: "rightarm", pivot: [-5.0, -11.2, -0.4], rot: [-0.0456, 0.2731, 0.0], boxes: &[IafBox { u: 64.0, v: 0.0, pos: [-6.0, -2.0, -2.0], size: [6.0, 13.0, 7.0], inflate: 0.0, mirror: false }], children: &[
                IafPartSpec { name: "rightarm2", pivot: [-2.1, 10.0, 0.1], rot: [-2.1399, 0.2276, -0.1367], boxes: &[IafBox { u: 60.0, v: 24.0, pos: [-3.0, -5.0, -1.7], size: [5.0, 16.0, 7.0], inflate: 0.0, mirror: false }], children: &[
                    IafPartSpec { name: "log1", pivot: [-0.5, 8.0, -0.4], rot: [-1.5935, 0.0, 0.0], boxes: &[IafBox { u: 10.0, v: 100.0, pos: [-1.5, -17.9, -3.5], size: [6.0, 20.0, 6.0], inflate: 0.0, mirror: false }], children: &[
                        IafPartSpec { name: "log2", pivot: [0.0, 9.0, -1.0], rot: [-0.0456, 0.0, 0.0], boxes: &[IafBox { u: 10.0, v: 70.0, pos: [-2.0, -6.9, -3.0], size: [7.0, 24.0, 6.0], inflate: 0.0, mirror: false }], children: &[] },
                        IafPartSpec { name: "column", pivot: [0.0, 0.0, -3.0], rot: [-0.0456, 0.0, 0.0], boxes: &[IafBox { u: 220.0, v: 28.0, pos: [-1.5, -20.0, -2.5], size: [8.0, 42.0, 8.0], inflate: 0.0, mirror: false }], children: &[
                            IafPartSpec { name: "top", pivot: [-1.0, 0.0, 0.0], rot: [0.0, 0.0, 0.0], boxes: &[IafBox { u: 177.0, v: 0.0, pos: [-1.5, 20.0, -3.5], size: [10.0, 4.0, 10.0], inflate: 0.0, mirror: false }], children: &[] },
                            IafPartSpec { name: "bottom", pivot: [-1.0, 0.0, 0.0], rot: [0.0, 0.0, 0.0], boxes: &[IafBox { u: 177.0, v: 0.0, pos: [-1.5, -21.0, -3.5], size: [10.0, 4.0, 10.0], inflate: 0.0, mirror: false }], children: &[] }
                        ] },
                        IafPartSpec { name: "handle", pivot: [0.3, 0.0, 1.0], rot: [-0.0456, 0.0, 0.0], boxes: &[IafBox { u: 232.0, v: 80.0, pos: [-1.5, -20.0, -1.5], size: [3.0, 42.0, 3.0], inflate: 0.0, mirror: false }], children: &[
                            IafPartSpec { name: "blade1", pivot: [0.0, 0.0, -2.0], rot: [0.0, 0.0, 0.0], boxes: &[IafBox { u: 186.0, v: 84.0, pos: [-1.0, 12.0, 0.0], size: [2.0, 10.0, 10.0], inflate: 0.0, mirror: false }], children: &[
                                IafPartSpec { name: "blade2_2", pivot: [0.0, 17.0, 9.0], rot: [3.1416, 0.0, 0.0], boxes: &[IafBox { u: 161.0, v: 99.0, pos: [-1.0, -5.0, -6.0], size: [2.0, 5.0, 5.0], inflate: 0.0, mirror: false }], children: &[] }
                            ] },
                            IafPartSpec { name: "blade2_1", pivot: [0.0, 2.0, -1.0], rot: [0.0, 0.0, 0.0], boxes: &[IafBox { u: 189.0, v: 69.0, pos: [-1.0, 2.0, -1.0], size: [2.0, 2.0, 6.0], inflate: 0.0, mirror: false }], children: &[] },
                            IafPartSpec { name: "block", pivot: [0.0, 0.0, 0.0], rot: [0.0, 0.0, 0.0], boxes: &[IafBox { u: 182.0, v: 19.0, pos: [-2.0, 11.0, -8.0], size: [4.0, 10.0, 15.0], inflate: 0.0, mirror: false }], children: &[] },
                            IafPartSpec { name: "blade2", pivot: [0.0, 7.0, -1.0], rot: [0.0, 0.0, 0.0], boxes: &[IafBox { u: 186.0, v: 66.0, pos: [-1.0, 1.0, -1.0], size: [2.0, 2.0, 9.0], inflate: 0.0, mirror: false }], children: &[] }
                        ] }
                    ] }
                ] }
            ] },
            IafPartSpec { name: "chest", pivot: [0.0, -8.9, 0.5], rot: [-0.2276, 0.0, 0.0], boxes: &[IafBox { u: 93.0, v: 29.0, pos: [-5.0, -2.0, -4.8], size: [10.0, 6.0, 2.0], inflate: 0.0, mirror: false }], children: &[] }
        ] },
        IafPartSpec { name: "rightleg", pivot: [-4.0, 1.2, 1.0], rot: [-0.2618, 0.0, 0.0873], boxes: &[IafBox { u: 0.0, v: 45.0, pos: [-3.0, 1.0, -2.0], size: [6.0, 13.0, 6.0], inflate: 0.0, mirror: false }], children: &[
            IafPartSpec { name: "rightleg2", pivot: [0.0, 9.6, -0.2], rot: [0.3491, 0.0, -0.0873], boxes: &[IafBox { u: 0.0, v: 15.0, pos: [-3.0, 1.0, -2.0], size: [6.0, 15.0, 6.0], inflate: 0.0, mirror: false }], children: &[] }
        ] },
        IafPartSpec { name: "loin", pivot: [0.0, 0.0, 0.0], rot: [0.0, 0.0, 0.0], boxes: &[IafBox { u: 50.0, v: 56.0, pos: [-5.5, 0.0, -3.5], size: [11.0, 13.0, 9.0], inflate: 0.0, mirror: false }], children: &[] }
    ] },
];
const TROLL_TEX: [f32; 2] = [256.0, 128.0];

fn model_cache() -> &'static HashMap<&'static str, Arc<Part>> {
    static CACHE: OnceLock<HashMap<&'static str, Arc<Part>>> = OnceLock::new();
    CACHE.get_or_init(|| {
        let mut map = HashMap::new();
        map.insert("iceandfire:amphithere", Arc::new(build_iaf_root(AMPHITHERE_SPEC, AMPHITHERE_TEX)));
        map.insert("iceandfire:armor_copper", Arc::new(build_iaf_root(ARMOR_COPPER_SPEC, ARMOR_COPPER_TEX)));
        map.insert("iceandfire:armor_deathworm", Arc::new(build_iaf_root(ARMOR_DEATHWORM_SPEC, ARMOR_DEATHWORM_TEX)));
        map.insert("iceandfire:armor_dragonsteel_fire", Arc::new(build_iaf_root(ARMOR_DRAGONSTEEL_FIRE_SPEC, ARMOR_DRAGONSTEEL_FIRE_TEX)));
        map.insert("iceandfire:armor_dragonsteel_ice", Arc::new(build_iaf_root(ARMOR_DRAGONSTEEL_ICE_SPEC, ARMOR_DRAGONSTEEL_ICE_TEX)));
        map.insert("iceandfire:armor_dragonsteel_lightning", Arc::new(build_iaf_root(ARMOR_DRAGONSTEEL_LIGHTNING_SPEC, ARMOR_DRAGONSTEEL_LIGHTNING_TEX)));
        map.insert("iceandfire:armor_fire_dragonscale", Arc::new(build_iaf_root(ARMOR_FIRE_DRAGONSCALE_SPEC, ARMOR_FIRE_DRAGONSCALE_TEX)));
        map.insert("iceandfire:armor_ice_dragonscale", Arc::new(build_iaf_root(ARMOR_ICE_DRAGONSCALE_SPEC, ARMOR_ICE_DRAGONSCALE_TEX)));
        map.insert("iceandfire:armor_lightning_dragonscale", Arc::new(build_iaf_root(ARMOR_LIGHTNING_DRAGONSCALE_SPEC, ARMOR_LIGHTNING_DRAGONSCALE_TEX)));
        map.insert("iceandfire:armor_sea_serpent", Arc::new(build_iaf_root(ARMOR_SEA_SERPENT_SPEC, ARMOR_SEA_SERPENT_TEX)));
        map.insert("iceandfire:armor_silver", Arc::new(build_iaf_root(ARMOR_SILVER_SPEC, ARMOR_SILVER_TEX)));
        map.insert("iceandfire:armor_troll", Arc::new(build_iaf_root(ARMOR_TROLL_SPEC, ARMOR_TROLL_TEX)));
        map.insert("iceandfire:arrow_proj", Arc::new(build_iaf_root(ARROW_PROJ_SPEC, ARROW_PROJ_TEX)));
        map.insert("iceandfire:chain_tie", Arc::new(build_iaf_root(CHAIN_TIE_SPEC, CHAIN_TIE_TEX)));
        map.insert("iceandfire:charge_orb", Arc::new(build_iaf_root(CHARGE_ORB_SPEC, CHARGE_ORB_TEX)));
        map.insert("iceandfire:cockatrice", Arc::new(build_iaf_root(COCKATRICE_SPEC, COCKATRICE_TEX)));
        map.insert("iceandfire:cockatrice_chick", Arc::new(build_iaf_root(COCKATRICE_CHICK_SPEC, COCKATRICE_CHICK_TEX)));
        map.insert("iceandfire:cyclops", Arc::new(build_iaf_root(CYCLOPS_SPEC, CYCLOPS_TEX)));
        map.insert("iceandfire:deathworm", Arc::new(build_iaf_root(DEATHWORM_SPEC, DEATHWORM_TEX)));
        map.insert("iceandfire:dragon_egg", Arc::new(build_iaf_root(DRAGON_EGG_SPEC, DRAGON_EGG_TEX)));
        map.insert("iceandfire:dragon_skull", Arc::new(build_iaf_root(DRAGON_SKULL_SPEC, DRAGON_SKULL_TEX)));
        map.insert("iceandfire:dread_beast", Arc::new(build_iaf_root(DREAD_BEAST_SPEC, DREAD_BEAST_TEX)));
        map.insert("iceandfire:dread_ghoul", Arc::new(build_iaf_root(DREAD_GHOUL_SPEC, DREAD_GHOUL_TEX)));
        map.insert("iceandfire:dread_horse", Arc::new(build_iaf_root(DREAD_HORSE_SPEC, DREAD_HORSE_TEX)));
        map.insert("iceandfire:dread_knight", Arc::new(build_iaf_root(DREAD_KNIGHT_SPEC, DREAD_KNIGHT_TEX)));
        map.insert("iceandfire:dread_lich", Arc::new(build_iaf_root(DREAD_LICH_SPEC, DREAD_LICH_TEX)));
        map.insert("iceandfire:dread_lich_skull", Arc::new(build_iaf_root(DREAD_LICH_SKULL_SPEC, DREAD_LICH_SKULL_TEX)));
        map.insert("iceandfire:dread_scuttler", Arc::new(build_iaf_root(DREAD_SCUTTLER_SPEC, DREAD_SCUTTLER_TEX)));
        map.insert("iceandfire:dread_thrall", Arc::new(build_iaf_root(DREAD_THRALL_SPEC, DREAD_THRALL_TEX)));
        map.insert("iceandfire:fire_dragon", Arc::new(build_iaf_root(FIRE_DRAGON_SPEC, FIRE_DRAGON_TEX)));
        map.insert("iceandfire:ghost", Arc::new(build_iaf_root(GHOST_SPEC, GHOST_TEX)));
        map.insert("iceandfire:ghost_sword_mesh", Arc::new(build_iaf_root(GHOST_SWORD_MESH_SPEC, GHOST_SWORD_MESH_TEX)));
        map.insert("iceandfire:gorgon", Arc::new(build_iaf_root(GORGON_SPEC, GORGON_TEX)));
        map.insert("iceandfire:hippocampus", Arc::new(build_iaf_root(HIPPOCAMPUS_SPEC, HIPPOCAMPUS_TEX)));
        map.insert("iceandfire:hippogryph", Arc::new(build_iaf_root(HIPPOGRYPH_SPEC, HIPPOGRYPH_TEX)));
        map.insert("iceandfire:hydra", Arc::new(build_hydra_model(HYDRA_TEX)));
        map.insert("iceandfire:hydra_multipart", Arc::new(build_iaf_root(HYDRA_MULTIPART_SPEC, HYDRA_MULTIPART_TEX)));
        map.insert("iceandfire:ice_dragon", Arc::new(build_iaf_root(ICE_DRAGON_SPEC, ICE_DRAGON_TEX)));
        map.insert("iceandfire:lightning_dragon", Arc::new(build_iaf_root(LIGHTNING_DRAGON_SPEC, LIGHTNING_DRAGON_TEX)));
        map.insert("iceandfire:mob_skull_mesh", Arc::new(build_iaf_root(MOB_SKULL_MESH_SPEC, MOB_SKULL_MESH_TEX)));
        map.insert("iceandfire:myrmex_larva", Arc::new(build_iaf_root(MYRMEX_LARVA_SPEC, MYRMEX_LARVA_TEX)));
        map.insert("iceandfire:myrmex_pupa", Arc::new(build_iaf_root(MYRMEX_PUPA_SPEC, MYRMEX_PUPA_TEX)));
        map.insert("iceandfire:myrmex_queen", Arc::new(build_iaf_root(MYRMEX_QUEEN_SPEC, MYRMEX_QUEEN_TEX)));
        map.insert("iceandfire:myrmex_royal", Arc::new(build_iaf_root(MYRMEX_ROYAL_SPEC, MYRMEX_ROYAL_TEX)));
        map.insert("iceandfire:myrmex_sentinel", Arc::new(build_iaf_root(MYRMEX_SENTINEL_SPEC, MYRMEX_SENTINEL_TEX)));
        map.insert("iceandfire:myrmex_soldier", Arc::new(build_iaf_root(MYRMEX_SOLDIER_SPEC, MYRMEX_SOLDIER_TEX)));
        map.insert("iceandfire:myrmex_worker", Arc::new(build_iaf_root(MYRMEX_WORKER_SPEC, MYRMEX_WORKER_TEX)));
        map.insert("iceandfire:part_invisible", Arc::new(build_iaf_root(PART_INVISIBLE_SPEC, PART_INVISIBLE_TEX)));
        map.insert("iceandfire:pixie", Arc::new(build_iaf_root(PIXIE_SPEC, PIXIE_TEX)));
        map.insert("iceandfire:sea_serpent", Arc::new(build_iaf_root(SEA_SERPENT_SPEC, SEA_SERPENT_TEX)));
        map.insert("iceandfire:siren", Arc::new(build_iaf_root(SIREN_SPEC, SIREN_TEX)));
        map.insert("iceandfire:stone_statue", Arc::new(build_iaf_root(STONE_STATUE_SPEC, STONE_STATUE_TEX)));
        map.insert("iceandfire:stymphalian_bird", Arc::new(build_iaf_root(STYMPHALIAN_BIRD_SPEC, STYMPHALIAN_BIRD_TEX)));
        map.insert("iceandfire:tide_trident", Arc::new(build_iaf_root(TIDE_TRIDENT_SPEC, TIDE_TRIDENT_TEX)));
        map.insert("iceandfire:troll", Arc::new(build_iaf_root(TROLL_SPEC, TROLL_TEX)));
        map
    })
}

pub fn is_iceandfire_citadel_type(id: &str) -> bool {
    id.starts_with("iceandfire:")
}

pub fn override_dimensions_iceandfire(id: &str) -> Option<(f64, f64, f64)> {
    match id {
        "iceandfire:amphithere" => Some((2.5, 1.25, 1.062)),
        "iceandfire:amphithere_arrow" => Some((0.5, 0.5, 0.425)),
        "iceandfire:chain_tie" => Some((0.8, 0.9, 0.765)),
        "iceandfire:cockatrice" => Some((1.1, 1.0, 0.85)),
        "iceandfire:cockatrice_egg" => Some((0.5, 0.5, 0.425)),
        "iceandfire:cyclops" => Some((1.95, 7.4, 6.29)),
        "iceandfire:cylcops_multipart" => Some((0.5, 0.5, 0.425)),
        "iceandfire:deathworm" => Some((0.8, 0.8, 0.68)),
        "iceandfire:deathworm_egg" => Some((0.5, 0.5, 0.425)),
        "iceandfire:dragon_arrow" => Some((0.5, 0.5, 0.425)),
        "iceandfire:dragon_egg" => Some((0.45, 0.55, 0.468)),
        "iceandfire:dragon_multipart" => Some((0.5, 0.5, 0.425)),
        "iceandfire:dragon_skull" => Some((0.9, 0.65, 0.552)),
        "iceandfire:dread_beast" => Some((1.2, 0.9, 0.765)),
        "iceandfire:dread_ghoul" => Some((0.6, 1.8, 1.53)),
        "iceandfire:dread_horse" => Some((1.3965, 1.6, 1.36)),
        "iceandfire:dread_knight" => Some((0.6, 1.8, 1.53)),
        "iceandfire:dread_lich" => Some((0.6, 1.8, 1.53)),
        "iceandfire:dread_lich_skull" => Some((0.5, 0.5, 0.425)),
        "iceandfire:dread_scuttler" => Some((1.5, 1.3, 1.105)),
        "iceandfire:dread_thrall" => Some((0.6, 1.8, 1.53)),
        "iceandfire:fire_dragon" => Some((0.78, 1.2, 1.02)),
        "iceandfire:fire_dragon_charge" => Some((0.9, 0.9, 0.765)),
        "iceandfire:ghost" => Some((0.8, 1.9, 1.615)),
        "iceandfire:ghost_sword" => Some((0.5, 0.5, 0.425)),
        "iceandfire:gorgon" => Some((0.8, 1.99, 1.692)),
        "iceandfire:hippocampus" => Some((1.95, 0.95, 0.807)),
        "iceandfire:hippogryph" => Some((1.7, 1.6, 1.36)),
        "iceandfire:hippogryph_egg" => Some((0.5, 0.5, 0.425)),
        "iceandfire:hydra" => Some((2.8, 1.39, 1.181)),
        "iceandfire:hydra_arrow" => Some((0.5, 0.5, 0.425)),
        "iceandfire:hydra_breath" => Some((0.9, 0.9, 0.765)),
        "iceandfire:hydra_multipart" => Some((0.5, 0.5, 0.425)),
        "iceandfire:ice_dragon" => Some((0.78, 1.2, 1.02)),
        "iceandfire:ice_dragon_charge" => Some((0.9, 0.9, 0.765)),
        "iceandfire:lightning_dragon" => Some((0.78, 1.2, 1.02)),
        "iceandfire:lightning_dragon_charge" => Some((0.9, 0.9, 0.765)),
        "iceandfire:mob_skull" => Some((0.85, 0.85, 0.722)),
        "iceandfire:multipart" => Some((0.5, 0.5, 0.425)),
        "iceandfire:myrmex_egg" => Some((0.45, 0.55, 0.468)),
        "iceandfire:myrmex_queen" => Some((2.9, 1.86, 1.581)),
        "iceandfire:myrmex_royal" => Some((1.9, 1.86, 1.581)),
        "iceandfire:myrmex_sentinel" => Some((1.3, 1.95, 1.657)),
        "iceandfire:myrmex_soldier" => Some((1.2, 0.95, 0.807)),
        "iceandfire:myrmex_swarmer" => Some((0.5, 0.5, 0.425)),
        "iceandfire:myrmex_worker" => Some((0.9, 0.9, 0.765)),
        "iceandfire:pixie" => Some((0.4, 0.8, 0.68)),
        "iceandfire:pixie_charge" => Some((0.5, 0.5, 0.425)),
        "iceandfire:sea_serpent" => Some((0.5, 0.5, 0.425)),
        "iceandfire:sea_serpent_arrow" => Some((0.5, 0.5, 0.425)),
        "iceandfire:sea_serpent_bubbles" => Some((0.9, 0.9, 0.765)),
        "iceandfire:siren" => Some((1.6, 0.9, 0.765)),
        "iceandfire:stone_statue" => Some((0.5, 0.5, 0.425)),
        "iceandfire:stymphalian_arrow" => Some((0.5, 0.5, 0.425)),
        "iceandfire:stymphalian_bird" => Some((1.3, 1.2, 1.02)),
        "iceandfire:stymphalian_feather" => Some((0.5, 0.5, 0.425)),
        "iceandfire:tide_trident" => Some((0.85, 0.5, 0.425)),
        "iceandfire:troll" => Some((1.2, 3.5, 2.975)),
        _ => None,
    }
}

pub fn model(id: &str) -> Option<Arc<Part>> {
    let key = match id {
        "iceandfire:dragon_arrow" | "iceandfire:amphithere_arrow" | "iceandfire:sea_serpent_arrow" | "iceandfire:stymphalian_arrow" | "iceandfire:hydra_arrow" | "iceandfire:stymphalian_feather" => "iceandfire:arrow_proj",
        "iceandfire:fire_dragon_charge" | "iceandfire:ice_dragon_charge" | "iceandfire:lightning_dragon_charge" | "iceandfire:sea_serpent_bubbles" | "iceandfire:hydra_breath" | "iceandfire:pixie_charge" => "iceandfire:charge_orb",
        "iceandfire:hippogryph_egg" | "iceandfire:deathworm_egg" | "iceandfire:cockatrice_egg" | "iceandfire:myrmex_egg" => "iceandfire:dragon_egg",
        "iceandfire:myrmex_swarmer" => "iceandfire:myrmex_soldier",
        "iceandfire:mob_skull" => "iceandfire:mob_skull_mesh",
        "iceandfire:ghost_sword" => "iceandfire:ghost_sword_mesh",
        "iceandfire:dragon_multipart" | "iceandfire:multipart" | "iceandfire:cylcops_multipart" => "iceandfire:part_invisible",
        other => other,
    };
    model_cache().get(key).cloned()
}

/// All 11 custom 3D Ice and Fire armor meshes (`ModelCopperArmor`, `ModelSilverArmor`,
/// `ModelDeathWormArmor`, `ModelTrollArmor`, `ModelSeaSerpentArmor`,
/// `ModelFireDragonScaleArmor`, `ModelIceDragonScaleArmor`, `ModelLightningDragonScaleArmor`,
/// `ModelDragonSteelFireArmor`, `ModelDragonSteelIceArmor`, `ModelDragonSteelLightningArmor`).
pub fn build_iceandfire_armor(armor_id: &str) -> Option<Arc<Part>> {
    let key = match armor_id {
        "copper" | "ModelCopperArmor" => "iceandfire:armor_copper",
        "silver" | "ModelSilverArmor" => "iceandfire:armor_silver",
        "deathworm" | "ModelDeathWormArmor" => "iceandfire:armor_deathworm",
        "troll" | "ModelTrollArmor" => "iceandfire:armor_troll",
        "sea_serpent" | "tide" | "ModelSeaSerpentArmor" => "iceandfire:armor_sea_serpent",
        "fire_dragonscale" | "ModelFireDragonScaleArmor" => "iceandfire:armor_fire_dragonscale",
        "ice_dragonscale" | "ModelIceDragonScaleArmor" => "iceandfire:armor_ice_dragonscale",
        "lightning_dragonscale" | "ModelLightningDragonScaleArmor" => "iceandfire:armor_lightning_dragonscale",
        "dragonsteel_fire" | "ModelDragonSteelFireArmor" => "iceandfire:armor_dragonsteel_fire",
        "dragonsteel_ice" | "ModelDragonSteelIceArmor" => "iceandfire:armor_dragonsteel_ice",
        "dragonsteel_lightning" | "ModelDragonSteelLightningArmor" => "iceandfire:armor_dragonsteel_lightning",
        _ => return None,
    };
    model_cache().get(key).cloned()
}

/// Slot-filtered 3D Ice and Fire armor `Part` matching `HumanoidArmorLayer.setPartVisibility`.
pub fn build_iceandfire_armor_slot(armor_id: &str, slot: &str) -> Option<Part> {
    let full = build_iceandfire_armor(armor_id)?;
    let keep: &[&str] = match slot {
        "helmet" => &["head", "hat"],
        "chestplate" => &["body", "right_arm", "left_arm"],
        "leggings" => &["body", "right_leg", "left_leg"],
        "boots" => &["right_leg", "left_leg"],
        _ => &[],
    };
    let children = full
        .children
        .iter()
        .filter(|c| keep.contains(&c.name.as_str()))
        .cloned()
        .collect();
    Some(Part {
        name: full.name.clone(),
        pose: full.pose,
        polygons: Vec::new(),
        children,
    })
}

#[inline]
fn dragon_stage(m: &Mob) -> i32 {
    let st = m.extra.ints[0];
    if (1..=5).contains(&st) { st } else { 3 }
}

fn fire_dragon_tex(variant: i32, stage: i32, sleeping: bool) -> &'static str {
    match (variant.rem_euclid(4), stage.clamp(1, 5), sleeping) {
        (0, 1, false) => "iceandfire:models/firedragon/red_1",
        (0, 2, false) => "iceandfire:models/firedragon/red_2",
        (0, 3, false) => "iceandfire:models/firedragon/red_3",
        (0, 4, false) => "iceandfire:models/firedragon/red_4",
        (0, 5, false) => "iceandfire:models/firedragon/red_5",
        (0, 1, true) => "iceandfire:models/firedragon/red_1_sleeping",
        (0, 2, true) => "iceandfire:models/firedragon/red_2_sleeping",
        (0, 3, true) => "iceandfire:models/firedragon/red_3_sleeping",
        (0, 4, true) => "iceandfire:models/firedragon/red_4_sleeping",
        (0, 5, true) => "iceandfire:models/firedragon/red_5_sleeping",
        (1, 1, false) => "iceandfire:models/firedragon/green_1",
        (1, 2, false) => "iceandfire:models/firedragon/green_2",
        (1, 3, false) => "iceandfire:models/firedragon/green_3",
        (1, 4, false) => "iceandfire:models/firedragon/green_4",
        (1, 5, false) => "iceandfire:models/firedragon/green_5",
        (1, 1, true) => "iceandfire:models/firedragon/green_1_sleeping",
        (1, 2, true) => "iceandfire:models/firedragon/green_2_sleeping",
        (1, 3, true) => "iceandfire:models/firedragon/green_3_sleeping",
        (1, 4, true) => "iceandfire:models/firedragon/green_4_sleeping",
        (1, 5, true) => "iceandfire:models/firedragon/green_5_sleeping",
        (2, 1, false) => "iceandfire:models/firedragon/bronze_1",
        (2, 2, false) => "iceandfire:models/firedragon/bronze_2",
        (2, 3, false) => "iceandfire:models/firedragon/bronze_3",
        (2, 4, false) => "iceandfire:models/firedragon/bronze_4",
        (2, 5, false) => "iceandfire:models/firedragon/bronze_5",
        (2, 1, true) => "iceandfire:models/firedragon/bronze_1_sleeping",
        (2, 2, true) => "iceandfire:models/firedragon/bronze_2_sleeping",
        (2, 3, true) => "iceandfire:models/firedragon/bronze_3_sleeping",
        (2, 4, true) => "iceandfire:models/firedragon/bronze_4_sleeping",
        (2, 5, true) => "iceandfire:models/firedragon/bronze_5_sleeping",
        (_, 1, false) => "iceandfire:models/firedragon/gray_1",
        (_, 2, false) => "iceandfire:models/firedragon/gray_2",
        (_, 3, false) => "iceandfire:models/firedragon/gray_3",
        (_, 4, false) => "iceandfire:models/firedragon/gray_4",
        (_, 5, false) => "iceandfire:models/firedragon/gray_5",
        (_, 1, true) => "iceandfire:models/firedragon/gray_1_sleeping",
        (_, 2, true) => "iceandfire:models/firedragon/gray_2_sleeping",
        (_, 3, true) => "iceandfire:models/firedragon/gray_3_sleeping",
        (_, 4, true) => "iceandfire:models/firedragon/gray_4_sleeping",
        _ => "iceandfire:models/firedragon/gray_5_sleeping",
    }
}

fn ice_dragon_tex(variant: i32, stage: i32, sleeping: bool) -> &'static str {
    match (variant.rem_euclid(4), stage.clamp(1, 5), sleeping) {
        (0, 1, false) => "iceandfire:models/icedragon/blue_1",
        (0, 2, false) => "iceandfire:models/icedragon/blue_2",
        (0, 3, false) => "iceandfire:models/icedragon/blue_3",
        (0, 4, false) => "iceandfire:models/icedragon/blue_4",
        (0, 5, false) => "iceandfire:models/icedragon/blue_5",
        (0, 1, true) => "iceandfire:models/icedragon/blue_1_sleeping",
        (0, 2, true) => "iceandfire:models/icedragon/blue_2_sleeping",
        (0, 3, true) => "iceandfire:models/icedragon/blue_3_sleeping",
        (0, 4, true) => "iceandfire:models/icedragon/blue_4_sleeping",
        (0, 5, true) => "iceandfire:models/icedragon/blue_5_sleeping",
        (1, 1, false) => "iceandfire:models/icedragon/white_1",
        (1, 2, false) => "iceandfire:models/icedragon/white_2",
        (1, 3, false) => "iceandfire:models/icedragon/white_3",
        (1, 4, false) => "iceandfire:models/icedragon/white_4",
        (1, 5, false) => "iceandfire:models/icedragon/white_5",
        (1, 1, true) => "iceandfire:models/icedragon/white_1_sleeping",
        (1, 2, true) => "iceandfire:models/icedragon/white_2_sleeping",
        (1, 3, true) => "iceandfire:models/icedragon/white_3_sleeping",
        (1, 4, true) => "iceandfire:models/icedragon/white_4_sleeping",
        (1, 5, true) => "iceandfire:models/icedragon/white_5_sleeping",
        (2, 1, false) => "iceandfire:models/icedragon/sapphire_1",
        (2, 2, false) => "iceandfire:models/icedragon/sapphire_2",
        (2, 3, false) => "iceandfire:models/icedragon/sapphire_3",
        (2, 4, false) => "iceandfire:models/icedragon/sapphire_4",
        (2, 5, false) => "iceandfire:models/icedragon/sapphire_5",
        (2, 1, true) => "iceandfire:models/icedragon/sapphire_1_sleeping",
        (2, 2, true) => "iceandfire:models/icedragon/sapphire_2_sleeping",
        (2, 3, true) => "iceandfire:models/icedragon/sapphire_3_sleeping",
        (2, 4, true) => "iceandfire:models/icedragon/sapphire_4_sleeping",
        (2, 5, true) => "iceandfire:models/icedragon/sapphire_5_sleeping",
        (_, 1, false) => "iceandfire:models/icedragon/silver_1",
        (_, 2, false) => "iceandfire:models/icedragon/silver_2",
        (_, 3, false) => "iceandfire:models/icedragon/silver_3",
        (_, 4, false) => "iceandfire:models/icedragon/silver_4",
        (_, 5, false) => "iceandfire:models/icedragon/silver_5",
        (_, 1, true) => "iceandfire:models/icedragon/silver_1_sleeping",
        (_, 2, true) => "iceandfire:models/icedragon/silver_2_sleeping",
        (_, 3, true) => "iceandfire:models/icedragon/silver_3_sleeping",
        (_, 4, true) => "iceandfire:models/icedragon/silver_4_sleeping",
        _ => "iceandfire:models/icedragon/silver_5_sleeping",
    }
}

fn lightning_dragon_tex(variant: i32, stage: i32, sleeping: bool) -> &'static str {
    match (variant.rem_euclid(4), stage.clamp(1, 5), sleeping) {
        (0, 1, false) => "iceandfire:models/lightningdragon/electric_1",
        (0, 2, false) => "iceandfire:models/lightningdragon/electric_2",
        (0, 3, false) => "iceandfire:models/lightningdragon/electric_3",
        (0, 4, false) => "iceandfire:models/lightningdragon/electric_4",
        (0, 5, false) => "iceandfire:models/lightningdragon/electric_5",
        (0, 1, true) => "iceandfire:models/lightningdragon/electric_1_sleeping",
        (0, 2, true) => "iceandfire:models/lightningdragon/electric_2_sleeping",
        (0, 3, true) => "iceandfire:models/lightningdragon/electric_3_sleeping",
        (0, 4, true) => "iceandfire:models/lightningdragon/electric_4_sleeping",
        (0, 5, true) => "iceandfire:models/lightningdragon/electric_5_sleeping",
        (1, 1, false) => "iceandfire:models/lightningdragon/amethyst_1",
        (1, 2, false) => "iceandfire:models/lightningdragon/amethyst_2",
        (1, 3, false) => "iceandfire:models/lightningdragon/amethyst_3",
        (1, 4, false) => "iceandfire:models/lightningdragon/amethyst_4",
        (1, 5, false) => "iceandfire:models/lightningdragon/amethyst_5",
        (1, 1, true) => "iceandfire:models/lightningdragon/amethyst_1_sleeping",
        (1, 2, true) => "iceandfire:models/lightningdragon/amethyst_2_sleeping",
        (1, 3, true) => "iceandfire:models/lightningdragon/amethyst_3_sleeping",
        (1, 4, true) => "iceandfire:models/lightningdragon/amethyst_4_sleeping",
        (1, 5, true) => "iceandfire:models/lightningdragon/amethyst_5_sleeping",
        (2, 1, false) => "iceandfire:models/lightningdragon/copper_1",
        (2, 2, false) => "iceandfire:models/lightningdragon/copper_2",
        (2, 3, false) => "iceandfire:models/lightningdragon/copper_3",
        (2, 4, false) => "iceandfire:models/lightningdragon/copper_4",
        (2, 5, false) => "iceandfire:models/lightningdragon/copper_5",
        (2, 1, true) => "iceandfire:models/lightningdragon/copper_1_sleeping",
        (2, 2, true) => "iceandfire:models/lightningdragon/copper_2_sleeping",
        (2, 3, true) => "iceandfire:models/lightningdragon/copper_3_sleeping",
        (2, 4, true) => "iceandfire:models/lightningdragon/copper_4_sleeping",
        (2, 5, true) => "iceandfire:models/lightningdragon/copper_5_sleeping",
        (_, 1, false) => "iceandfire:models/lightningdragon/black_1",
        (_, 2, false) => "iceandfire:models/lightningdragon/black_2",
        (_, 3, false) => "iceandfire:models/lightningdragon/black_3",
        (_, 4, false) => "iceandfire:models/lightningdragon/black_4",
        (_, 5, false) => "iceandfire:models/lightningdragon/black_5",
        (_, 1, true) => "iceandfire:models/lightningdragon/black_1_sleeping",
        (_, 2, true) => "iceandfire:models/lightningdragon/black_2_sleeping",
        (_, 3, true) => "iceandfire:models/lightningdragon/black_3_sleeping",
        (_, 4, true) => "iceandfire:models/lightningdragon/black_4_sleeping",
        _ => "iceandfire:models/lightningdragon/black_5_sleeping",
    }
}

pub fn body(m: &Mob) -> Option<(&'static str, &'static str)> {
    let v = m.extra.variant;
    match m.kind.id.as_str() {
        "iceandfire:fire_dragon" => Some(("iceandfire:fire_dragon#main", fire_dragon_tex(v.into(), dragon_stage(m), m.extra.sitting && m.extra.flag))),
        "iceandfire:ice_dragon" => Some(("iceandfire:ice_dragon#main", ice_dragon_tex(v.into(), dragon_stage(m), m.extra.sitting && m.extra.flag))),
        "iceandfire:lightning_dragon" => Some(("iceandfire:lightning_dragon#main", lightning_dragon_tex(v.into(), dragon_stage(m), m.extra.sitting && m.extra.flag))),
        "iceandfire:dragon_skull" => {
            let tex = match v.rem_euclid(3) {
                1 => "iceandfire:models/icedragon/ice_skeleton_3",
                2 => "iceandfire:models/lightningdragon/lightning_skeleton_3",
                _ => "iceandfire:models/firedragon/fire_skeleton_3",
            };
            Some(("iceandfire:dragon_skull#main", tex))
        }
        "iceandfire:dragon_egg" => {
            let tex = match v.rem_euclid(12) {
                1 => "iceandfire:models/firedragon/egg_green",
                2 => "iceandfire:models/firedragon/egg_bronze",
                3 => "iceandfire:models/firedragon/egg_gray",
                4 => "iceandfire:models/icedragon/egg_blue",
                5 => "iceandfire:models/icedragon/egg_white",
                6 => "iceandfire:models/icedragon/egg_sapphire",
                7 => "iceandfire:models/icedragon/egg_silver",
                8 => "iceandfire:models/lightningdragon/egg_electric",
                9 => "iceandfire:models/lightningdragon/egg_amethyst",
                10 => "iceandfire:models/lightningdragon/egg_copper",
                11 => "iceandfire:models/lightningdragon/egg_black",
                _ => "iceandfire:models/firedragon/egg_red",
            };
            Some(("iceandfire:dragon_egg#main", tex))
        }
        "iceandfire:sea_serpent" => {
            let tex = match v.rem_euclid(7) {
                1 => "iceandfire:models/seaserpent/seaserpent_bronze",
                2 => "iceandfire:models/seaserpent/seaserpent_deepblue",
                3 => "iceandfire:models/seaserpent/seaserpent_green",
                4 => "iceandfire:models/seaserpent/seaserpent_purple",
                5 => "iceandfire:models/seaserpent/seaserpent_red",
                6 => "iceandfire:models/seaserpent/seaserpent_teal",
                _ => "iceandfire:models/seaserpent/seaserpent_blue",
            };
            Some(("iceandfire:sea_serpent#main", tex))
        }
        "iceandfire:amphithere" => {
            let tex = match v.rem_euclid(5) {
                1 => "iceandfire:models/amphithere/amphithere_blue",
                2 => "iceandfire:models/amphithere/amphithere_olive",
                3 => "iceandfire:models/amphithere/amphithere_red",
                4 => "iceandfire:models/amphithere/amphithere_yellow",
                _ => "iceandfire:models/amphithere/amphithere_green",
            };
            Some(("iceandfire:amphithere#main", tex))
        }
        "iceandfire:cockatrice" => {
            let (mdl, tex) = match (m.is_baby(), v & 1 == 1) {
                (true, true) => ("iceandfire:cockatrice_chick#main", "iceandfire:models/cockatrice/cockatrice_1_chick"),
                (true, false) => ("iceandfire:cockatrice_chick#main", "iceandfire:models/cockatrice/cockatrice_0_chick"),
                (false, true) => ("iceandfire:cockatrice#main", "iceandfire:models/cockatrice/cockatrice_1"),
                (false, false) => ("iceandfire:cockatrice#main", "iceandfire:models/cockatrice/cockatrice_0"),
            };
            Some((mdl, tex))
        }
        "iceandfire:cyclops" => {
            let tex = match v.rem_euclid(4) {
                1 => "iceandfire:models/cyclops/cyclops_1",
                2 => "iceandfire:models/cyclops/cyclops_2",
                3 => "iceandfire:models/cyclops/cyclops_3",
                _ => "iceandfire:models/cyclops/cyclops_0",
            };
            Some(("iceandfire:cyclops#main", tex))
        }
        "iceandfire:deathworm" => {
            let tex = match v.rem_euclid(3) {
                1 => "iceandfire:models/deathworm/deathworm_white",
                2 => "iceandfire:models/deathworm/deathworm_red",
                _ => "iceandfire:models/deathworm/deathworm_yellow",
            };
            Some(("iceandfire:deathworm#main", tex))
        }
        "iceandfire:dread_beast" => Some(("iceandfire:dread_beast#main", if v & 1 == 0 { "iceandfire:models/dread/dread_beast_1" } else { "iceandfire:models/dread/dread_beast_2" })),
        "iceandfire:dread_ghoul" => Some(("iceandfire:dread_ghoul#main", if m.anim.attack_anim > 0.0 { "iceandfire:models/dread/dread_ghoul_open_1" } else { "iceandfire:models/dread/dread_ghoul_closed_1" })),
        "iceandfire:dread_knight" => Some(("iceandfire:dread_knight#main", "iceandfire:models/dread/dread_knight_1")),
        "iceandfire:dread_horse" => Some(("iceandfire:dread_horse#main", "iceandfire:models/dread/dread_knight_horse")),
        "iceandfire:dread_lich" => Some(("iceandfire:dread_lich#main", if v & 1 == 0 { "iceandfire:models/dread/dread_lich_0" } else { "iceandfire:models/dread/dread_lich_1" })),
        "iceandfire:dread_lich_skull" => Some(("iceandfire:dread_lich_skull#main", "iceandfire:models/dread/dread_lich_skull")),
        "iceandfire:dread_scuttler" => Some(("iceandfire:dread_scuttler#main", "iceandfire:models/dread/dread_scuttler")),
        "iceandfire:dread_thrall" => Some(("iceandfire:dread_thrall#main", "iceandfire:models/dread/dread_thrall")),
        "iceandfire:ghost" => {
            let tex = match v.rem_euclid(3) {
                1 => "iceandfire:models/ghost/ghost_blue",
                2 => "iceandfire:models/ghost/ghost_green",
                _ => "iceandfire:models/ghost/ghost_white",
            };
            Some(("iceandfire:ghost#main", tex))
        }
        "iceandfire:gorgon" => Some(("iceandfire:gorgon#main", if m.ai.target.is_some() { "iceandfire:models/gorgon/gorgon_active" } else { "iceandfire:models/gorgon/gorgon_passive" })),
        "iceandfire:hippocampus" => {
            let tex = match v.rem_euclid(6) {
                1 => "iceandfire:models/hippocampus/hippocampus_1",
                2 => "iceandfire:models/hippocampus/hippocampus_2",
                3 => "iceandfire:models/hippocampus/hippocampus_3",
                4 => "iceandfire:models/hippocampus/hippocampus_4",
                5 => "iceandfire:models/hippocampus/hippocampus_5",
                _ => "iceandfire:models/hippocampus/hippocampus_0",
            };
            Some(("iceandfire:hippocampus#main", tex))
        }
        "iceandfire:hippogryph" => {
            let tex = match v.rem_euclid(10) {
                1 => "iceandfire:models/hippogryph/brown",
                2 => "iceandfire:models/hippogryph/chestnut",
                3 => "iceandfire:models/hippogryph/creamy",
                4 => "iceandfire:models/hippogryph/dark_brown",
                5 => "iceandfire:models/hippogryph/gray",
                6 => "iceandfire:models/hippogryph/white",
                7 => "iceandfire:models/hippogryph/raptor",
                8 => "iceandfire:models/hippogryph/alex",
                9 => "iceandfire:models/hippogryph/dodo",
                _ => "iceandfire:models/hippogryph/black",
            };
            Some(("iceandfire:hippogryph#main", tex))
        }
        "iceandfire:hydra" => {
            let tex = match v.rem_euclid(3) {
                1 => "iceandfire:models/hydra/hydra_1",
                2 => "iceandfire:models/hydra/hydra_2",
                _ => "iceandfire:models/hydra/hydra_0",
            };
            Some(("iceandfire:hydra#main", tex))
        }
        "iceandfire:hydra_multipart" => Some(("iceandfire:hydra_multipart#main", "iceandfire:models/hydra/hydra_0")),
        "iceandfire:myrmex_worker" => Some(("iceandfire:myrmex_worker#main", if v & 1 == 1 { "iceandfire:models/myrmex/myrmex_jungle_worker" } else { "iceandfire:models/myrmex/myrmex_desert_worker" })),
        "iceandfire:myrmex_soldier" | "iceandfire:myrmex_swarmer" => Some(("iceandfire:myrmex_soldier#main", if v & 1 == 1 { "iceandfire:models/myrmex/myrmex_jungle_soldier" } else { "iceandfire:models/myrmex/myrmex_desert_soldier" })),
        "iceandfire:myrmex_sentinel" => Some(("iceandfire:myrmex_sentinel#main", if v & 1 == 1 { "iceandfire:models/myrmex/myrmex_jungle_sentinel" } else { "iceandfire:models/myrmex/myrmex_desert_sentinel" })),
        "iceandfire:myrmex_royal" => Some(("iceandfire:myrmex_royal#main", if v & 1 == 1 { "iceandfire:models/myrmex/myrmex_jungle_royal" } else { "iceandfire:models/myrmex/myrmex_desert_royal" })),
        "iceandfire:myrmex_queen" => Some(("iceandfire:myrmex_queen#main", if v & 1 == 1 { "iceandfire:models/myrmex/myrmex_jungle_queen" } else { "iceandfire:models/myrmex/myrmex_desert_queen" })),
        "iceandfire:myrmex_egg" => Some(("iceandfire:dragon_egg#main", if v & 1 == 1 { "iceandfire:models/myrmex/myrmex_jungle_egg" } else { "iceandfire:models/myrmex/myrmex_desert_egg" })),
        "iceandfire:pixie" => {
            let tex = match v.rem_euclid(5) {
                1 => "iceandfire:models/pixie/pixie_1",
                2 => "iceandfire:models/pixie/pixie_2",
                3 => "iceandfire:models/pixie/pixie_3",
                4 => "iceandfire:models/pixie/pixie_4",
                _ => "iceandfire:models/pixie/pixie_0",
            };
            Some(("iceandfire:pixie#main", tex))
        }
        "iceandfire:siren" => {
            let agg = m.ai.target.is_some();
            let tex = match (v.rem_euclid(3), agg) {
                (1, true) => "iceandfire:models/siren/siren_1_aggressive",
                (1, false) => "iceandfire:models/siren/siren_1",
                (2, true) => "iceandfire:models/siren/siren_2_aggressive",
                (2, false) => "iceandfire:models/siren/siren_2",
                (_, true) => "iceandfire:models/siren/siren_0_aggressive",
                _ => "iceandfire:models/siren/siren_0",
            };
            Some(("iceandfire:siren#main", tex))
        }
        "iceandfire:stone_statue" => Some(("iceandfire:stone_statue#main", "iceandfire:block/dread_stone")),
        "iceandfire:stymphalian_bird" => Some(("iceandfire:stymphalian_bird#main", "iceandfire:models/stymphalianbird/stymphalian_bird")),
        "iceandfire:troll" => {
            let tex = match v.rem_euclid(3) {
                1 => "iceandfire:models/troll/troll_frost",
                2 => "iceandfire:models/troll/troll_mountain",
                _ => "iceandfire:models/troll/troll_forest",
            };
            Some(("iceandfire:troll#main", tex))
        }
        "iceandfire:chain_tie" => Some(("iceandfire:chain_tie#main", "iceandfire:models/misc/chain_tie")),
        "iceandfire:tide_trident" => Some(("iceandfire:tide_trident#main", "iceandfire:models/misc/tide_trident")),
        "iceandfire:dragon_arrow" => Some(("iceandfire:arrow_proj#main", "iceandfire:models/misc/dragonbone_arrow")),
        "iceandfire:amphithere_arrow" => Some(("iceandfire:arrow_proj#main", "iceandfire:models/misc/amphithere_arrow")),
        "iceandfire:sea_serpent_arrow" => Some(("iceandfire:arrow_proj#main", "iceandfire:models/misc/sea_serpent_arrow")),
        "iceandfire:stymphalian_arrow" => Some(("iceandfire:arrow_proj#main", "iceandfire:models/misc/stymphalian_arrow")),
        "iceandfire:hydra_arrow" => Some(("iceandfire:arrow_proj#main", "iceandfire:models/misc/hydra_arrow")),
        "iceandfire:stymphalian_feather" => Some(("iceandfire:arrow_proj#main", "iceandfire:models/stymphalianbird/feather")),
        "iceandfire:fire_dragon_charge" => Some(("iceandfire:charge_orb#main", "iceandfire:models/firedragon/egg_red")),
        "iceandfire:ice_dragon_charge" => Some(("iceandfire:charge_orb#main", "iceandfire:block/dragon_ice")),
        "iceandfire:lightning_dragon_charge" => Some(("iceandfire:charge_orb#main", "iceandfire:models/lightningdragon/egg_electric")),
        "iceandfire:sea_serpent_bubbles" => Some(("iceandfire:charge_orb#main", "iceandfire:models/seaserpent/seaserpent_blue")),
        "iceandfire:hydra_breath" => Some(("iceandfire:charge_orb#main", "iceandfire:models/hydra/hydra_0")),
        "iceandfire:pixie_charge" => Some(("iceandfire:charge_orb#main", "iceandfire:item/pixie_dust")),
        "iceandfire:hippogryph_egg" => Some(("iceandfire:dragon_egg#main", "iceandfire:item/hippogryph_egg")),
        "iceandfire:deathworm_egg" => Some(("iceandfire:dragon_egg#main", "iceandfire:item/deathworm_egg")),
        "iceandfire:cockatrice_egg" => Some(("iceandfire:dragon_egg#main", "iceandfire:item/rotten_egg")),
        "iceandfire:ghost_sword" => Some(("iceandfire:ghost_sword_mesh#main", "iceandfire:item/ghost_sword")),
        "iceandfire:mob_skull" => {
            let tex = match v.rem_euclid(8) {
                1 => "iceandfire:models/skulls/skull_cyclops",
                2 => "iceandfire:models/skulls/skull_cockatrice",
                3 => "iceandfire:models/skulls/skull_stymphalian",
                4 => "iceandfire:models/skulls/skull_troll",
                5 => "iceandfire:models/skulls/skull_amphithere",
                6 => "iceandfire:models/skulls/skull_seaserpent",
                7 => "iceandfire:models/skulls/skull_hydra",
                _ => "iceandfire:models/skulls/skull_hippogryph",
            };
            Some(("iceandfire:mob_skull_mesh#main", tex))
        }
        "iceandfire:dragon_multipart" | "iceandfire:multipart" | "iceandfire:cylcops_multipart" => {
            Some(("iceandfire:part_invisible#main", "iceandfire:models/misc/chain_tie"))
        }
        _ => None,
    }
}

/// All 17 Ice and Fire entity `RenderLayer`s (`IafRenderLayers`, `LayerBipedArmor`,
/// `LayerBipedArmorMultiple`, `LayerDragonArmor`, `LayerDragonBanner`, `LayerDragonEyes`,
/// `LayerDragonMaleOverlay`, `LayerDragonRider`, `LayerGenericGlowing`, `LayerGorgonEyes`,
/// `LayerHydraHead`, `LayerMyrmexItem`, `LayerPixieGlow`, `LayerPixieItem`, `LayerTrollEyes`, `LayerTrollWeapon`,
/// `LayerSeaSerpentAncient`, `LayerHippogryphArmor`).
pub fn layers(m: &Mob) -> Vec<crate::mobs::render::Layer> {
    let mut out = Vec::new();
    let push_layer = |out: &mut Vec<crate::mobs::render::Layer>, model: &'static str, tex: &'static str, full_bright: bool, color: u32| {
        out.push(crate::mobs::render::Layer {
            model: model.into(),
            texture: tex.into(),
            color,
            full_bright,
            scroll: 0.0,
            bloom_pass: false,
            translucent_eyes: full_bright,
        });
    };
    let v = m.extra.variant;
    let st = dragon_stage(m);
    match m.kind.id.as_str() {
        "iceandfire:fire_dragon" => {
            // LayerDragonEyes + LayerDragonMaleOverlay + LayerDragonArmor + LayerDragonRider + LayerDragonBanner
            if !(m.extra.sitting && m.extra.flag) {
                let eyes = match v.rem_euclid(4) {
                    1 => "iceandfire:models/firedragon/green_3_eyes",
                    2 => "iceandfire:models/firedragon/bronze_3_eyes",
                    3 => "iceandfire:models/firedragon/gray_3_eyes",
                    _ => "iceandfire:models/firedragon/red_3_eyes",
                };
                push_layer(&mut out, "iceandfire:fire_dragon#main", eyes, true, 0xFFFF_FFFF);
            }
            if m.extra.ints[1] == 1 {
                let male = match v.rem_euclid(4) {
                    1 => "iceandfire:models/firedragon/male_green",
                    2 => "iceandfire:models/firedragon/male_bronze",
                    3 => "iceandfire:models/firedragon/male_gray",
                    _ => "iceandfire:models/firedragon/male_red",
                };
                push_layer(&mut out, "iceandfire:fire_dragon#main", male, false, 0xFFFF_FFFF);
            }
            if m.extra.ints[2] > 0 {
                push_layer(&mut out, "iceandfire:fire_dragon#main", "iceandfire:models/dragon_armor/armor_body_iron", false, 0xFFFF_FFFF);
            }
            let _ = st;
        }
        "iceandfire:ice_dragon" => {
            if !(m.extra.sitting && m.extra.flag) {
                let eyes = match v.rem_euclid(4) {
                    1 => "iceandfire:models/icedragon/white_3_eyes",
                    2 => "iceandfire:models/icedragon/sapphire_3_eyes",
                    3 => "iceandfire:models/icedragon/silver_3_eyes",
                    _ => "iceandfire:models/icedragon/blue_3_eyes",
                };
                push_layer(&mut out, "iceandfire:ice_dragon#main", eyes, true, 0xFFFF_FFFF);
            }
            if m.extra.ints[1] == 1 {
                let male = match v.rem_euclid(4) {
                    1 => "iceandfire:models/icedragon/male_white",
                    2 => "iceandfire:models/icedragon/male_sapphire",
                    3 => "iceandfire:models/icedragon/male_silver",
                    _ => "iceandfire:models/icedragon/male_blue",
                };
                push_layer(&mut out, "iceandfire:ice_dragon#main", male, false, 0xFFFF_FFFF);
            }
        }
        "iceandfire:lightning_dragon" => {
            if !(m.extra.sitting && m.extra.flag) {
                let eyes = match v.rem_euclid(4) {
                    1 => "iceandfire:models/lightningdragon/amethyst_3_eyes",
                    2 => "iceandfire:models/lightningdragon/copper_3_eyes",
                    3 => "iceandfire:models/lightningdragon/black_3_eyes",
                    _ => "iceandfire:models/lightningdragon/electric_3_eyes",
                };
                push_layer(&mut out, "iceandfire:lightning_dragon#main", eyes, true, 0xFFFF_FFFF);
            }
            if m.extra.ints[1] == 1 {
                let male = match v.rem_euclid(4) {
                    1 => "iceandfire:models/lightningdragon/male_amethyst",
                    2 => "iceandfire:models/lightningdragon/male_copper",
                    3 => "iceandfire:models/lightningdragon/male_black",
                    _ => "iceandfire:models/lightningdragon/male_electric",
                };
                push_layer(&mut out, "iceandfire:lightning_dragon#main", male, false, 0xFFFF_FFFF);
            }
        }
        "iceandfire:gorgon" => push_layer(&mut out, "iceandfire:gorgon#main", "iceandfire:models/gorgon/gorgon_eyes", true, 0xFFFF_FFFF),
        "iceandfire:hydra" => push_layer(&mut out, "iceandfire:hydra#main", "iceandfire:models/hydra/hydra_eyes", true, 0xFFFF_FFFF),
        "iceandfire:troll" => {
            let eyes = match v.rem_euclid(3) {
                1 => "iceandfire:models/troll/troll_frost_eyes",
                2 => "iceandfire:models/troll/troll_mountain_eyes",
                _ => "iceandfire:models/troll/troll_forest_eyes",
            };
            push_layer(&mut out, "iceandfire:troll#main", eyes, true, 0xFFFF_FFFF);
        }
        "iceandfire:dread_beast" => push_layer(&mut out, "iceandfire:dread_beast#main", "iceandfire:models/dread/dread_beast_eyes", true, 0xFFFF_FFFF),
        "iceandfire:dread_ghoul" => push_layer(&mut out, "iceandfire:dread_ghoul#main", "iceandfire:models/dread/dread_ghoul_eyes", true, 0xFFFF_FFFF),
        "iceandfire:dread_knight" => push_layer(&mut out, "iceandfire:dread_knight#main", "iceandfire:models/dread/dread_knight_eyes", true, 0xFFFF_FFFF),
        "iceandfire:dread_horse" => push_layer(&mut out, "iceandfire:dread_horse#main", "iceandfire:models/dread/dread_knight_horse_eyes", true, 0xFFFF_FFFF),
        "iceandfire:dread_lich" => push_layer(&mut out, "iceandfire:dread_lich#main", "iceandfire:models/dread/dread_lich_eyes", true, 0xFFFF_FFFF),
        "iceandfire:dread_scuttler" => push_layer(&mut out, "iceandfire:dread_scuttler#main", "iceandfire:models/dread/dread_scuttler_eyes", true, 0xFFFF_FFFF),
        "iceandfire:dread_thrall" => push_layer(&mut out, "iceandfire:dread_thrall#main", "iceandfire:models/dread/dread_thrall_eyes", true, 0xFFFF_FFFF),
        "iceandfire:pixie" => {
            let tex = match v.rem_euclid(5) {
                1 => "iceandfire:models/pixie/pixie_1",
                2 => "iceandfire:models/pixie/pixie_2",
                3 => "iceandfire:models/pixie/pixie_3",
                4 => "iceandfire:models/pixie/pixie_4",
                _ => "iceandfire:models/pixie/pixie_0",
            };
            push_layer(&mut out, "iceandfire:pixie#main", tex, true, 0xAAFF_FFFF);
        }
        "iceandfire:sea_serpent" if m.extra.charged => {
            push_layer(&mut out, "iceandfire:sea_serpent#main", "iceandfire:models/seaserpent/ancient_overlay", false, 0xFFFF_FFFF);
        }
        _ => {}
    }
    out
}

#[inline]
fn iaf_atk(m: &Mob, s: &State) -> f32 {
    if m.anim.attack_anim > 0.0 || s.swing > 0.0 {
        (s.swing * std::f32::consts::PI).sin().abs().max(m.anim.attack_anim)
    } else {
        0.0
    }
}

/// Hides the tack bones baked into a model until the mob is actually saddled
/// (`LivingEntity.saddled()`), so an untacked hippocampus/hippogryph has no
/// floating saddle, stirrups or reins.
fn hide_untacked(m: &Mob, p: &mut Poses, bones: &[&str]) {
    let show = m.extra.saddled();
    for bone in bones {
        p.visible(bone, show);
    }
}

/// Exact 1:1 Ice and Fire procedural & timed `Animation.create` animations for all 58 entities.
pub fn setup_anim(m: &Mob, s: &State, p: &mut Poses) {
    let walk_sp = s.speed;
    let walk_pos = s.pos;
    let age = s.age;
    let a = iaf_atk(m, s);

    face_target(p, s.y_rot, s.x_rot, 2.0, &["head", "Head", "Neck1", "Neck2", "Neck", "neck"]);

    match m.kind.id.as_str() {
        "iceandfire:fire_dragon" | "iceandfire:ice_dragon" | "iceandfire:lightning_dragon" => {
            let flying = super::smooth_fly_progress(m, s) > 0.5 && !m.extra.sitting;
            let sleeping = m.extra.sitting && m.extra.flag;
            if sleeping {
                p.get("BodyUpper")[1] += 8.0;
                p.get("Head")[3] += rad(24.0);
                p.get("armL1")[5] -= rad(38.0);
                p.get("armR1")[5] += rad(38.0);
            } else if flying {
                flap(p, "armL1", 0.35, 0.82, false, 0.0, 0.0, age, 1.0);
                flap(p, "armR1", 0.35, 0.82, true, 0.0, 0.0, age, 1.0);
                flap(p, "armL2", 0.35, 0.45, false, -0.6, 0.0, age, 1.0);
                flap(p, "armR2", 0.35, 0.45, true, -0.6, 0.0, age, 1.0);
                bob(p, "BodyUpper", 0.35, 1.2, false, age, 1.0);
            } else {
                for (l, r) in [("ThighL", "ThighR"), ("LegL", "LegR"), ("armL1", "armR1"), ("armL2", "armR2")] {
                    walk(p, l, 0.45, 0.55, false, 0.0, 0.0, walk_pos, walk_sp);
                    walk(p, r, 0.45, 0.55, true, 0.0, 0.0, walk_pos, walk_sp);
                }
                flap(p, "armL1", 0.08, 0.08, false, 0.0, 0.0, age, 1.0);
                flap(p, "armR1", 0.08, 0.08, true, 0.0, 0.0, age, 1.0);
            }
            for (i, t) in ["Tail1", "Tail2", "Tail3", "Tail4"].iter().enumerate() {
                swing(p, t, 0.16, 0.18 + 0.04 * i as f32, false, -(i as f32) * 0.7, 0.0, age, 0.5 + walk_sp);
            }
            // Dragon attacks: ANIMATION_BITE(15t), ANIMATION_SHAKEPREY(65t), ANIMATION_TAILWHACK(40t),
            // ANIMATION_FIRECHARGE(25t), ANIMATION_WINGBLAST(50t), ANIMATION_ROAR(40t), ANIMATION_EPIC_ROAR(60t)
            if a > 0.0 {
                p.get("Jaw")[3] += rad(a * 48.0);
                p.get("Head")[3] -= rad(a * 16.0);
                p.get("Tail1")[4] += rad(a * 32.0);
            }
        }
        "iceandfire:sea_serpent" => {
            // ANIMATION_BITE=15t, ANIMATION_ROAR=40t, ANIMATION_SPEAK=15t
            let swim = 0.65 + walk_sp;
            for (i, seg) in ["BodyUpper", "BodyLower", "Tail1", "Tail2", "Tail3", "Tail4"].iter().enumerate() {
                swing(p, seg, 0.32, 0.22, false, -(i as f32) * 0.8, 0.0, age, swim);
            }
            if a > 0.0 {
                p.get("Jaw")[3] += rad(a * 50.0);
                p.get("Head")[3] -= rad(a * 18.0);
            }
        }
        "iceandfire:amphithere" => {
            // ANIMATION_BITE=15t, ANIMATION_BITE_RIDER=15t, ANIMATION_SPEAK=10t, ANIMATION_TAIL_WHIP=30t, ANIMATION_WING_BLAST=30t
            let fly_p = super::smooth_fly_progress(m, s);
            let fl_amp = (0.15 + walk_sp * 0.4) * (1.0 - fly_p) + 0.85 * fly_p;
            flap(p, "WingL", 0.45, fl_amp, false, 0.0, 0.0, age, 1.0);
            flap(p, "WingR", 0.45, fl_amp, true, 0.0, 0.0, age, 1.0);
            flap(p, "WingL2", 0.45, fl_amp * 0.6, false, -0.5, 0.0, age, 1.0);
            flap(p, "WingR2", 0.45, fl_amp * 0.6, true, -0.5, 0.0, age, 1.0);
            for (i, t) in ["TailL1", "Tail1", "Tail2", "Tail3", "Tail4"].iter().enumerate() {
                swing(p, t, 0.28, 0.18, false, -(i as f32) * 0.65, 0.0, age, 0.6 + walk_sp);
            }
            if a > 0.0 {
                p.get("Jaw")[3] += rad(a * 42.0);
                p.get("Tail1")[4] += rad(a * 38.0);
            }
        }
        "iceandfire:cockatrice" => {
            // ANIMATION_BITE=15t, ANIMATION_EAT=20t, ANIMATION_JUMPAT=30t, ANIMATION_SPEAK=10t, ANIMATION_WATTLESHAKE=20t
            walk(p, "leftThigh", 0.5, 0.7, false, 0.0, 0.0, walk_pos, walk_sp);
            walk(p, "rightThigh", 0.5, 0.7, true, 0.0, 0.0, walk_pos, walk_sp);
            swing(p, "tail1", 0.25, 0.18, false, 0.0, 0.0, age, 0.5 + walk_sp);
            swing(p, "Wattle", 0.6, 0.3, false, 0.0, 0.0, age, 0.4 + a);
            if a > 0.0 {
                p.get("lowerJaw")[3] += rad(a * 38.0);
                p.get("neck")[3] += rad(a * 22.0);
            }
        }
        "iceandfire:dread_beast" => {
            // ANIMATION_BITE=15t, ANIMATION_SPAWN=40t
            walk(p, "LegL1", 0.55, 0.75, false, 0.0, 0.0, walk_pos, walk_sp);
            walk(p, "LegR1", 0.55, 0.75, true, 0.0, 0.0, walk_pos, walk_sp);
            walk(p, "LegL2", 0.55, 0.75, true, 0.0, 0.0, walk_pos, walk_sp);
            walk(p, "LegR2", 0.55, 0.75, false, 0.0, 0.0, walk_pos, walk_sp);
            if a > 0.0 {
                p.get("Jaw")[3] += rad(a * 45.0);
            }
        }
        "iceandfire:dread_ghoul" => {
            // ANIMATION_SLASH=25t, ANIMATION_SPAWN=40t
            walk(p, "legLeft", 0.5, 0.7, false, 0.0, 0.0, walk_pos, walk_sp);
            walk(p, "legRight", 0.5, 0.7, true, 0.0, 0.0, walk_pos, walk_sp);
            walk(p, "armLeft", 0.5, 0.6, true, 0.0, 0.0, walk_pos, walk_sp);
            walk(p, "armRight", 0.5, 0.6, false, 0.0, 0.0, walk_pos, walk_sp);
            if a > 0.0 {
                p.get("armLeft")[3] -= rad(a * 95.0);
                p.get("armRight")[3] -= rad(a * 95.0);
            }
        }
        "iceandfire:dread_knight" | "iceandfire:dread_thrall" => {
            // ANIMATION_SPAWN=40t
            walk(p, "legLeft", 0.5, 0.65, false, 0.0, 0.0, walk_pos, walk_sp);
            walk(p, "legRight", 0.5, 0.65, true, 0.0, 0.0, walk_pos, walk_sp);
            walk(p, "armLeft", 0.5, 0.55, true, 0.0, 0.0, walk_pos, walk_sp);
            walk(p, "armRight", 0.5, 0.55, false, 0.0, 0.0, walk_pos, walk_sp);
            if a > 0.0 {
                p.get("armRight")[3] -= rad(a * 95.0);
            }
        }
        "iceandfire:dread_lich" => {
            // ANIMATION_SPAWN=40t, ANIMATION_SUMMON=15t
            walk(p, "legLeft", 0.45, 0.5, false, 0.0, 0.0, walk_pos, walk_sp);
            walk(p, "legRight", 0.45, 0.5, true, 0.0, 0.0, walk_pos, walk_sp);
            if a > 0.0 {
                p.get("armLeft")[3] -= rad(a * 115.0);
                p.get("armRight")[3] -= rad(a * 115.0);
            }
        }
        "iceandfire:dread_scuttler" => {
            // ANIMATION_BITE=15t, ANIMATION_SPAWN=40t
            for i in 1..=4 {
                let inv = i % 2 == 0;
                walk(p, &format!("LegL{i}"), 0.65, 0.6, inv, 0.0, 0.0, walk_pos, walk_sp);
                walk(p, &format!("LegR{i}"), 0.65, 0.6, !inv, 0.0, 0.0, walk_pos, walk_sp);
            }
            if a > 0.0 {
                p.get("HeadBase")[3] += rad(a * 28.0);
            }
        }
        "iceandfire:dread_horse" => {
            walk(p, "leg_fl", 0.55, 0.7, false, 0.0, 0.0, walk_pos, walk_sp);
            walk(p, "leg_fr", 0.55, 0.7, true, 0.0, 0.0, walk_pos, walk_sp);
            walk(p, "leg_bl", 0.55, 0.7, true, 0.0, 0.0, walk_pos, walk_sp);
            walk(p, "leg_br", 0.55, 0.7, false, 0.0, 0.0, walk_pos, walk_sp);
        }
        "iceandfire:myrmex_queen" => {
            // ANIMATION_BITE=15t, ANIMATION_DIGNEST=45t, ANIMATION_EGG=20t, ANIMATION_STING=15t
            for (l, r) in [("legTopR2", "legTopR2_1"), ("legTopR3", "legTopR3_1"), ("legTopR1", "legTopR1_1")] {
                walk(p, l, 0.6, 0.5, false, 0.0, 0.0, walk_pos, walk_sp);
                walk(p, r, 0.6, 0.5, true, 0.0, 0.0, walk_pos, walk_sp);
            }
            if a > 0.0 {
                p.get("Stinger")[3] += rad(a * 48.0);
                p.get("MandibleL")[4] -= rad(a * 32.0);
                p.get("MandibleR")[4] += rad(a * 32.0);
            }
        }
        "iceandfire:myrmex_royal" => {
            // ANIMATION_BITE=15t, ANIMATION_STING=15t
            flap(p, "wingL", 0.85, 0.55, false, 0.0, 0.0, age, 0.4 + walk_sp);
            flap(p, "wingR", 0.85, 0.55, true, 0.0, 0.0, age, 0.4 + walk_sp);
            if a > 0.0 {
                p.get("Stinger")[3] += rad(a * 42.0);
            }
        }
        "iceandfire:myrmex_sentinel" => {
            // ANIMATION_GRAB=15t, ANIMATION_NIBBLE=10t, ANIMATION_SLASH=25t, ANIMATION_STING=25t
            walk(p, "legTopR2", 0.6, 0.55, false, 0.0, 0.0, walk_pos, walk_sp);
            walk(p, "legTopR2_1", 0.6, 0.55, true, 0.0, 0.0, walk_pos, walk_sp);
            if a > 0.0 {
                p.get("MandibleL")[3] -= rad(a * 75.0);
                p.get("MandibleR")[3] -= rad(a * 75.0);
                p.get("Stinger")[3] += rad(a * 45.0);
            }
        }
        "iceandfire:myrmex_soldier" | "iceandfire:myrmex_worker" | "iceandfire:myrmex_swarmer" => {
            // ANIMATION_BITE=15t, ANIMATION_STING=15t
            walk(p, "legTopR2", 0.65, 0.55, false, 0.0, 0.0, walk_pos, walk_sp);
            walk(p, "legTopR2_1", 0.65, 0.55, true, 0.0, 0.0, walk_pos, walk_sp);
            if a > 0.0 {
                p.get("MandibleL")[4] -= rad(a * 36.0);
                p.get("MandibleR")[4] += rad(a * 36.0);
                p.get("Stinger")[3] += rad(a * 38.0);
            }
        }
        "iceandfire:siren" => {
            // ANIMATION_BITE=20t, ANIMATION_PULL=20t
            swing(p, "Tail_1", 0.35, 0.25, false, 0.0, 0.0, age, 0.7 + walk_sp);
            swing(p, "Tail_2", 0.35, 0.32, false, -0.7, 0.0, age, 0.7 + walk_sp);
            swing(p, "Tail_3", 0.35, 0.38, false, -1.4, 0.0, age, 0.7 + walk_sp);
            if a > 0.0 {
                p.get("Left_Arm")[3] -= rad(a * 80.0);
                p.get("Right_Arm")[3] -= rad(a * 80.0);
                p.get("Jaw")[3] += rad(a * 38.0);
            }
        }
        "iceandfire:stymphalian_bird" => {
            // ANIMATION_PECK=20t, ANIMATION_SHOOT_ARROWS=30t, ANIMATION_SPEAK=10t
            let fly_p = super::smooth_fly_progress(m, s);
            let fly_a = 0.15 + (0.9 - 0.15) * fly_p;
            flap(p, "WingL", 0.55, fly_a, false, 0.0, 0.0, age, 1.0);
            flap(p, "WingR", 0.55, fly_a, true, 0.0, 0.0, age, 1.0);
            walk(p, "BackLegL1", 0.5, 0.65, false, 0.0, 0.0, walk_pos, walk_sp);
            walk(p, "BackLegR1", 0.5, 0.65, true, 0.0, 0.0, walk_pos, walk_sp);
            if a > 0.0 {
                p.get("Neck1")[3] += rad(a * 36.0);
                p.get("Jaw")[3] += rad(a * 30.0);
            }
        }
        "iceandfire:troll" => {
            // ANIMATION_ROAR=25t, ANIMATION_SPEAK=10t, ANIMATION_STRIKE_HORIZONTAL=20t, ANIMATION_STRIKE_VERTICAL=20t
            walk(p, "leftleg", 0.4, 0.65, false, 0.0, 0.0, walk_pos, walk_sp);
            walk(p, "rightleg", 0.4, 0.65, true, 0.0, 0.0, walk_pos, walk_sp);
            walk(p, "leftarm", 0.4, 0.55, true, 0.0, 0.0, walk_pos, walk_sp);
            walk(p, "rightarm", 0.4, 0.55, false, 0.0, 0.0, walk_pos, walk_sp);
            if a > 0.0 {
                p.get("rightarm")[3] -= rad(a * 115.0);
                p.get("jaw")[3] += rad(a * 38.0);
            }
        }
        "iceandfire:hippogryph" => {
            hide_untacked(m, p, &["Saddle", "SaddleFront", "Saddleback", "ChestL", "ChestR", "ReinL", "ReinR", "StirrupL", "StirrupR", "StirrupIronL", "StirrupIronR", "NoseBand"]);
            let fly_p = super::smooth_fly_progress(m, s);
            let fly_a = 0.12 + (0.85 - 0.12) * fly_p;
            flap(p, "WingL", 0.42, fly_a, false, 0.0, 0.0, age, 1.0);
            flap(p, "WingR", 0.42, fly_a, true, 0.0, 0.0, age, 1.0);
            walk(p, "HindThighL", 0.5, 0.65, false, 0.0, 0.0, walk_pos, walk_sp);
            walk(p, "HindThighR", 0.5, 0.65, true, 0.0, 0.0, walk_pos, walk_sp);
            walk(p, "BackLegR1", 0.5, 0.65, true, 0.0, 0.0, walk_pos, walk_sp);
            walk(p, "BackLegR1_1", 0.5, 0.65, false, 0.0, 0.0, walk_pos, walk_sp);
        }
        "iceandfire:pixie" => {
            flap(p, "Left_Wing", 1.1, 0.8, false, 0.0, 0.0, age, 1.0);
            flap(p, "Right_Wing", 1.1, 0.8, true, 0.0, 0.0, age, 1.0);
            bob(p, "Body", 0.35, 1.0, false, age, 1.0);
        }
        "iceandfire:cyclops" => {
            walk(p, "rightleg", 0.35, 0.6, false, 0.0, 0.0, walk_pos, walk_sp);
            walk(p, "leftleg", 0.35, 0.6, true, 0.0, 0.0, walk_pos, walk_sp);
            walk(p, "rightarm", 0.35, 0.5, true, 0.0, 0.0, walk_pos, walk_sp);
            walk(p, "leftarm", 0.35, 0.5, false, 0.0, 0.0, walk_pos, walk_sp);
            if a > 0.0 {
                p.get("rightarm")[3] -= rad(a * 90.0);
                p.get("Jaw")[3] += rad(a * 35.0);
            }
        }
        "iceandfire:gorgon" => {
            // `ModelGorgon.setAngles`: the neck is withdrawn once the death
            // animation starts (`deathProg = min(40, deathTime) / 2 > 0`).
            p.visible("Neck", m.death_time == 0);
            swing(p, "Tail_1", 0.3, 0.22, false, 0.0, 0.0, age, 0.6 + walk_sp);
            swing(p, "Tail_2", 0.3, 0.28, false, -0.7, 0.0, age, 0.6 + walk_sp);
            swing(p, "Tail_3", 0.3, 0.32, false, -1.4, 0.0, age, 0.6 + walk_sp);
            if a > 0.0 {
                p.get("Left_Arm")[3] -= rad(a * 75.0);
                p.get("Right_Arm")[3] -= rad(a * 75.0);
            }
        }
        "iceandfire:ghost" => {
            bob(p, "body", 0.2, 1.2, false, age, 1.0);
            p.get("armLeft")[3] -= rad(75.0 + (age * 0.15).sin() * 12.0);
            p.get("armRight")[3] -= rad(75.0 + (age * 0.15).cos() * 12.0);
        }
        "iceandfire:deathworm" => {
            for (i, seg) in ["Body", "Body2", "Body3", "Tail1", "Tail2"].iter().enumerate() {
                swing(p, seg, 0.4, 0.22, false, -(i as f32) * 0.75, 0.0, age, 0.6 + walk_sp);
            }
        }
        "iceandfire:hippocampus" => {
            hide_untacked(m, p, &["Saddle", "SaddleFront", "Saddleback", "ChestL", "ChestR", "ReinL", "ReinR", "StirrupL", "StirrupR", "StirrupIronL", "StirrupIronR", "NoseBand"]);
            swing(p, "Tail_1", 0.35, 0.25, false, 0.0, 0.0, age, 0.7 + walk_sp);
            swing(p, "Tail_2", 0.35, 0.3, false, -0.7, 0.0, age, 0.7 + walk_sp);
            walk(p, "FrontThighL", 0.5, 0.6, false, 0.0, 0.0, walk_pos, walk_sp);
            walk(p, "FrontThighR", 0.5, 0.6, true, 0.0, 0.0, walk_pos, walk_sp);
        }
        "iceandfire:hydra" => {
            swing(p, "Tail1", 0.22, 0.2, false, 0.0, 0.0, age, 0.6 + walk_sp);
            swing(p, "Tail2", 0.22, 0.26, false, -0.6, 0.0, age, 0.6 + walk_sp);
            // `LayerHydraHead`: up to nine `ModelHydraHead`s drawn from BodyUpper,
            // placed by the Java TRANSLATE/ROTATE tables of the current head count.
            let heads = match m.extra.ints[6] {
                0 => 3,
                n => n.clamp(1, 9),
            } as usize;
            let speed_walk = 0.6;
            let speed_idle = 0.05;
            let degree_walk = 0.2;
            let degree_idle = 0.5;
            for i in 0..9 {
                let prefix = format!("h{}_", i + 1);
                let neck1 = format!("{prefix}Neck1");
                p.visible(&neck1, i < heads);
                if i >= heads {
                    continue;
                }
                p.get(&neck1)[0] += HYDRA_HEAD_TRANSLATE[heads - 1][i] * 8.0;
                p.get(&neck1)[4] += HYDRA_HEAD_ROTATE[heads - 1][i].to_radians();
                let names = [
                    format!("{prefix}Neck1"),
                    format!("{prefix}Neck2"),
                    format!("{prefix}Neck3"),
                    format!("{prefix}Neck4"),
                ];
                let chain: Vec<&str> = names.iter().map(String::as_str).collect();
                chain_flap(
                    p,
                    &chain,
                    speed_idle,
                    degree_idle * 0.15,
                    f64::from(-3.0 + (i % 4) as f32),
                    age,
                    1.0,
                );
                chain_swing(
                    p,
                    &chain,
                    speed_idle,
                    degree_idle * 0.05,
                    f64::from(-3.0 + (i % 3) as f32),
                    age,
                    1.0,
                );
                chain_wave(
                    p,
                    &chain,
                    speed_idle * 1.5,
                    degree_idle * 0.05,
                    f64::from(-2.0 + (i % 3) as f32),
                    age,
                    1.0,
                );
                let head1 = format!("{prefix}Head1");
                face_target(p, s.y_rot, s.x_rot, 1.0, &[&head1]);
                let spike1 = format!("{prefix}neckSpike1");
                let spike2 = format!("{prefix}neckSpike2");
                walk(p, &spike1, speed_idle * 1.5, degree_idle * 0.4, false, 2.0, -0.1, age, 1.0);
                walk(p, &spike2, speed_idle * 1.5, degree_idle * 0.4, false, 3.0, -0.1, age, 1.0);
                chain_swing(p, &chain, speed_walk, degree_walk * 0.75, -3.0, walk_pos, walk_sp);
                if a > 0.0 {
                    let jaw = format!("{prefix}LowerJaw1");
                    p.get(&jaw)[3] += rad(a * 42.0);
                }
            }
        }
        "iceandfire:hydra_multipart" => {
            swing(p, "Neck1", 0.18, 0.18, false, 0.0, 0.0, age, 0.7 + a);
            if a > 0.0 {
                p.get("LowerJaw1")[3] += rad(a * 42.0);
            }
        }
        "iceandfire:ghost_sword" => {
            p.get("blade")[4] += age * 0.85;
        }
        _ => {}
    }
}
