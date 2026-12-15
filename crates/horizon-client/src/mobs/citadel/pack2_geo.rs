//! 1:1 Citadel 3D geometry, textures & dimensions for all 31 Pack-2 Alex's Mobs creatures.
//! Extracted directly from `.local/alexsmobs-java` (`AdvancedEntityModel` Java sources).

use super::add_box;
use crate::mobs::{Mob, Part};
use std::collections::HashMap;
use std::sync::{Arc, OnceLock};

struct AmBox {
    u: f32,
    v: f32,
    pos: [f32; 3],
    size: [f32; 3],
    inflate: f32,
    mirror: bool,
}

struct AmPartSpec {
    name: &'static str,
    pivot: [f32; 3],
    rot: [f32; 3],
    boxes: &'static [AmBox],
    children: &'static [AmPartSpec],
}

fn build_am_part(spec: &AmPartSpec, tex_size: [f32; 2]) -> Part {
    let mut polys = Vec::new();
    for b in spec.boxes {
        add_box(&mut polys, tex_size, b.pos, b.size, [b.u, b.v], b.inflate, b.mirror);
    }
    let children = spec.children.iter().map(|c| build_am_part(c, tex_size)).collect();
    Part {
        name: spec.name.to_owned(),
        pose: [
            spec.pivot[0], spec.pivot[1], spec.pivot[2],
            spec.rot[0], spec.rot[1], spec.rot[2],
            1.0, 1.0, 1.0,
        ],
        polygons: polys,
        children,
    }
}

fn build_am_root(roots: &[AmPartSpec], tex_size: [f32; 2]) -> Part {
    if roots.len() == 1 && roots[0].name == "root" {
        return build_am_part(&roots[0], tex_size);
    }
    Part {
        name: "root".to_owned(),
        pose: [0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 1.0, 1.0, 1.0],
        polygons: Vec::new(),
        children: roots.iter().map(|r| build_am_part(r, tex_size)).collect(),
    }
}

static MODEL_ANTEATER_TEX: [f32; 2] = [64.0, 64.0];
static MODEL_ANTEATER: &[AmPartSpec] = &[
    AmPartSpec {
        name: "root",
        pivot: [0.0, 24.0, 0.0],
        rot: [0.0, 0.0, 0.0],
        boxes: &[],
        children: &[
            AmPartSpec {
                name: "body",
                pivot: [0.0, -13.0, 4.0],
                rot: [0.0, 0.0, 0.0],
                boxes: &[
                    AmBox { u: 0.0, v: 0.0, pos: [-4.0, -5.0, -14.0], size: [8.0, 10.0, 21.0], inflate: 0.0, mirror: false },
                ],
                children: &[
                    AmPartSpec {
                        name: "head",
                        pivot: [0.0, -4.0, -15.0],
                        rot: [0.0, 0.0, 0.0],
                        boxes: &[
                            AmBox { u: 38.0, v: 0.0, pos: [-2.0, -1.0, -7.0], size: [4.0, 5.0, 8.0], inflate: 0.0, mirror: false },
                        ],
                        children: &[
                            AmPartSpec {
                                name: "left_ear",
                                pivot: [2.0, 0.0, -4.0],
                                rot: [0.0, 0.0, 0.0],
                                boxes: &[
                                    AmBox { u: 11.0, v: 0.0, pos: [-1.0, -2.0, 0.0], size: [2.0, 2.0, 0.0], inflate: 0.0, mirror: false },
                                ],
                                children: &[],
                            },
                            AmPartSpec {
                                name: "right_ear",
                                pivot: [-2.0, 0.0, -4.0],
                                rot: [0.0, 0.0, 0.0],
                                boxes: &[
                                    AmBox { u: 11.0, v: 0.0, pos: [-1.0, -2.0, 0.0], size: [2.0, 2.0, 0.0], inflate: 0.0, mirror: true },
                                ],
                                children: &[],
                            },
                            AmPartSpec {
                                name: "snout",
                                pivot: [0.0, 1.5, -6.5],
                                rot: [0.2618, 0.0, 0.0],
                                boxes: &[
                                    AmBox { u: 28.0, v: 32.0, pos: [-1.0, -1.0, -10.0], size: [2.0, 3.0, 10.0], inflate: 0.0, mirror: false },
                                ],
                                children: &[
                                    AmPartSpec {
                                        name: "tongue1",
                                        pivot: [0.0, 1.0, -10.0],
                                        rot: [0.0, 0.0, 0.0],
                                        boxes: &[
                                            AmBox { u: 43.0, v: 32.0, pos: [-0.5, 0.0, -6.0], size: [1.0, 0.0, 6.0], inflate: 0.0, mirror: false },
                                        ],
                                        children: &[
                                            AmPartSpec {
                                                name: "tongue2",
                                                pivot: [0.0, 0.0, -6.0],
                                                rot: [0.0, 0.0, 0.0],
                                                boxes: &[
                                                    AmBox { u: 38.0, v: 14.0, pos: [-0.5, 0.0, -6.0], size: [1.0, 0.0, 6.0], inflate: 0.0, mirror: false },
                                                ],
                                                children: &[],
                                            },
                                        ],
                                    },
                                ],
                            },
                        ],
                    },
                    AmPartSpec {
                        name: "left_leg",
                        pivot: [2.5, 4.0, 5.0],
                        rot: [0.0, 0.0, 0.0],
                        boxes: &[
                            AmBox { u: 0.0, v: 32.0, pos: [-1.5, 1.0, -2.0], size: [3.0, 8.0, 4.0], inflate: 0.0, mirror: false },
                        ],
                        children: &[],
                    },
                    AmPartSpec {
                        name: "right_leg",
                        pivot: [-2.5, 4.0, 5.0],
                        rot: [0.0, 0.0, 0.0],
                        boxes: &[
                            AmBox { u: 0.0, v: 32.0, pos: [-1.5, 1.0, -2.0], size: [3.0, 8.0, 4.0], inflate: 0.0, mirror: true },
                        ],
                        children: &[],
                    },
                    AmPartSpec {
                        name: "left_arm",
                        pivot: [3.1, 4.0, -11.9],
                        rot: [0.0, 0.0, 0.0],
                        boxes: &[
                            AmBox { u: 0.0, v: 0.0, pos: [-2.0, -1.0, -2.0], size: [3.0, 10.0, 4.0], inflate: 0.0, mirror: false },
                        ],
                        children: &[
                            AmPartSpec {
                                name: "left_claws",
                                pivot: [-1.0, 9.0, 2.0],
                                rot: [0.0, 0.0, 0.0],
                                boxes: &[
                                    AmBox { u: 13.0, v: 13.0, pos: [0.0, -2.0, 0.0], size: [1.0, 2.0, 2.0], inflate: 0.0, mirror: false },
                                    AmBox { u: 0.0, v: 15.0, pos: [-1.0, -2.0, 0.0], size: [0.0, 2.0, 2.0], inflate: 0.0, mirror: false },
                                ],
                                children: &[],
                            },
                        ],
                    },
                    AmPartSpec {
                        name: "right_arm",
                        pivot: [-3.1, 4.0, -11.9],
                        rot: [0.0, 0.0, 0.0],
                        boxes: &[
                            AmBox { u: 0.0, v: 0.0, pos: [-1.0, -1.0, -2.0], size: [3.0, 10.0, 4.0], inflate: 0.0, mirror: true },
                        ],
                        children: &[
                            AmPartSpec {
                                name: "right_claws",
                                pivot: [1.0, 9.0, 2.0],
                                rot: [0.0, 0.0, 0.0],
                                boxes: &[
                                    AmBox { u: 13.0, v: 13.0, pos: [-1.0, -2.0, 0.0], size: [1.0, 2.0, 2.0], inflate: 0.0, mirror: true },
                                    AmBox { u: 0.0, v: 15.0, pos: [1.0, -2.0, 0.0], size: [0.0, 2.0, 2.0], inflate: 0.0, mirror: true },
                                ],
                                children: &[],
                            },
                        ],
                    },
                    AmPartSpec {
                        name: "tail",
                        pivot: [0.0, -5.0, 7.0],
                        rot: [0.0, 0.0, 0.0],
                        boxes: &[
                            AmBox { u: 0.0, v: 32.0, pos: [-2.0, 0.0, 0.0], size: [4.0, 11.0, 19.0], inflate: 0.0, mirror: false },
                        ],
                        children: &[],
                    },
                ],
            },
        ],
    },
];

static MODEL_BISON_TEX: [f32; 2] = [128.0, 128.0];
static MODEL_BISON: &[AmPartSpec] = &[
    AmPartSpec {
        name: "root",
        pivot: [0.0, 24.0, 0.0],
        rot: [0.0, 0.0, 0.0],
        boxes: &[],
        children: &[
            AmPartSpec {
                name: "body",
                pivot: [0.0, -23.0, 4.0],
                rot: [0.0, 0.0, 0.0],
                boxes: &[
                    AmBox { u: 0.0, v: 54.0, pos: [-9.0, -11.0, -1.0], size: [18.0, 20.0, 19.0], inflate: 0.0, mirror: false },
                ],
                children: &[
                    AmPartSpec {
                        name: "left_leg",
                        pivot: [5.8, 5.0, 14.0],
                        rot: [0.0, 0.0, 0.0],
                        boxes: &[
                            AmBox { u: 75.0, v: 80.0, pos: [-3.0, 4.0, -3.0], size: [6.0, 14.0, 7.0], inflate: 0.0, mirror: false },
                        ],
                        children: &[],
                    },
                    AmPartSpec {
                        name: "right_leg",
                        pivot: [-5.8, 5.0, 14.0],
                        rot: [0.0, 0.0, 0.0],
                        boxes: &[
                            AmBox { u: 75.0, v: 80.0, pos: [-3.0, 4.0, -3.0], size: [6.0, 14.0, 7.0], inflate: 0.0, mirror: true },
                        ],
                        children: &[],
                    },
                    AmPartSpec {
                        name: "tail",
                        pivot: [0.0, -6.0, 18.0],
                        rot: [0.0, 0.0, 0.0],
                        boxes: &[],
                        children: &[
                            AmPartSpec {
                                name: "tail_r1",
                                pivot: [0.0, 0.0, 0.0],
                                rot: [0.0436, 0.0, 0.0],
                                boxes: &[
                                    AmBox { u: 0.0, v: 54.0, pos: [-1.5, 0.0, 0.0], size: [3.0, 14.0, 0.0], inflate: 0.0, mirror: false },
                                ],
                                children: &[],
                            },
                        ],
                    },
                    AmPartSpec {
                        name: "torso",
                        pivot: [0.0, -3.0, 1.0],
                        rot: [0.0, 0.0, 0.0],
                        boxes: &[
                            AmBox { u: 0.0, v: 0.0, pos: [-10.0, -14.0, -28.0], size: [20.0, 27.0, 26.0], inflate: 0.0, mirror: false },
                        ],
                        children: &[
                            AmPartSpec {
                                name: "head",
                                pivot: [0.0, 0.0, -27.0],
                                rot: [-0.2618, 0.0, 0.0],
                                boxes: &[
                                    AmBox { u: 76.0, v: 54.0, pos: [-4.0, 0.0, -8.0], size: [8.0, 15.0, 10.0], inflate: 0.0, mirror: false },
                                    AmBox { u: 67.0, v: 0.0, pos: [-6.0, -6.0, -9.9], size: [12.0, 10.0, 12.0], inflate: 0.0, mirror: false },
                                ],
                                children: &[
                                    AmPartSpec {
                                        name: "horn_r1",
                                        pivot: [-7.0, 0.5, -5.0],
                                        rot: [0.3927, 0.0, 0.0],
                                        boxes: &[
                                            AmBox { u: 0.0, v: 0.0, pos: [-1.0, -4.5, -1.0], size: [2.0, 7.0, 2.0], inflate: 0.0, mirror: true },
                                            AmBox { u: 11.0, v: 1.0, pos: [1.0, -0.5, -1.0], size: [3.0, 3.0, 2.0], inflate: 0.0, mirror: true },
                                            AmBox { u: 11.0, v: 1.0, pos: [10.0, -0.5, -1.0], size: [3.0, 3.0, 2.0], inflate: 0.0, mirror: false },
                                            AmBox { u: 0.0, v: 0.0, pos: [13.0, -4.5, -1.0], size: [2.0, 7.0, 2.0], inflate: 0.0, mirror: false },
                                        ],
                                        children: &[],
                                    },
                                    AmPartSpec {
                                        name: "left_ear",
                                        pivot: [4.0, 3.0, -3.0],
                                        rot: [0.0, -0.6981, 0.4363],
                                        boxes: &[
                                            AmBox { u: 0.0, v: 23.0, pos: [0.0, -1.0, 0.0], size: [5.0, 2.0, 1.0], inflate: 0.0, mirror: false },
                                        ],
                                        children: &[],
                                    },
                                    AmPartSpec {
                                        name: "right_ear",
                                        pivot: [-4.0, 3.0, -3.0],
                                        rot: [0.0, 0.6981, -0.4363],
                                        boxes: &[
                                            AmBox { u: 0.0, v: 23.0, pos: [-5.0, -1.0, 0.0], size: [5.0, 2.0, 1.0], inflate: 0.0, mirror: true },
                                        ],
                                        children: &[],
                                    },
                                    AmPartSpec {
                                        name: "beard",
                                        pivot: [0.0, 15.0, 1.0],
                                        rot: [0.2182, 0.0, 0.0],
                                        boxes: &[
                                            AmBox { u: 0.0, v: 0.0, pos: [0.0, -5.0, -5.0], size: [0.0, 13.0, 10.0], inflate: 0.0, mirror: false },
                                        ],
                                        children: &[],
                                    },
                                ],
                            },
                            AmPartSpec {
                                name: "left_arm",
                                pivot: [7.8, 10.0, -15.0],
                                rot: [0.0, 0.0, 0.0],
                                boxes: &[
                                    AmBox { u: 93.0, v: 23.0, pos: [-3.0, 3.0, -3.0], size: [5.0, 13.0, 5.0], inflate: 0.0, mirror: false },
                                ],
                                children: &[],
                            },
                            AmPartSpec {
                                name: "right_arm",
                                pivot: [-7.8, 10.0, -15.0],
                                rot: [0.0, 0.0, 0.0],
                                boxes: &[
                                    AmBox { u: 93.0, v: 23.0, pos: [-2.0, 3.0, -3.0], size: [5.0, 13.0, 5.0], inflate: 0.0, mirror: true },
                                ],
                                children: &[],
                            },
                        ],
                    },
                ],
            },
        ],
    },
];

static MODEL_BUNFUNGUS_TEX: [f32; 2] = [256.0, 256.0];
static MODEL_BUNFUNGUS: &[AmPartSpec] = &[
    AmPartSpec {
        name: "root",
        pivot: [0.0, 24.0, 0.0],
        rot: [0.0, 0.0, 0.0],
        boxes: &[],
        children: &[
            AmPartSpec {
                name: "body",
                pivot: [0.0, -13.0, 0.0],
                rot: [0.0, 0.0, 0.0],
                boxes: &[
                    AmBox { u: 0.0, v: 0.0, pos: [-10.0, -10.0, -10.0], size: [20.0, 20.0, 19.0], inflate: 0.0, mirror: false },
                ],
                children: &[
                    AmPartSpec {
                        name: "belly",
                        pivot: [0.0, 4.0, -4.3],
                        rot: [0.0, 0.0, 0.0],
                        boxes: &[
                            AmBox { u: 64.0, v: 25.0, pos: [-11.0, -7.0, -7.5], size: [22.0, 14.0, 15.0], inflate: -2.0, mirror: false },
                        ],
                        children: &[],
                    },
                    AmPartSpec {
                        name: "tail",
                        pivot: [0.0, 10.0, 9.0],
                        rot: [0.0, 0.0, 0.0],
                        boxes: &[
                            AmBox { u: 60.0, v: 0.0, pos: [-3.0, -5.0, -1.0], size: [6.0, 6.0, 6.0], inflate: 0.0, mirror: false },
                        ],
                        children: &[],
                    },
                    AmPartSpec {
                        name: "head",
                        pivot: [0.0, -10.0, -6.0],
                        rot: [0.0, 0.0, 0.0],
                        boxes: &[
                            AmBox { u: 0.0, v: 66.0, pos: [-6.0, -5.0, -9.0], size: [12.0, 8.0, 13.0], inflate: 0.0, mirror: false },
                        ],
                        children: &[
                            AmPartSpec {
                                name: "left_brow",
                                pivot: [3.5, -3.5, -9.1],
                                rot: [0.0, 0.0, 0.0],
                                boxes: &[
                                    AmBox { u: 90.0, v: 2.0, pos: [-2.5, -0.5, 0.0], size: [5.0, 1.0, 0.0], inflate: 0.0, mirror: false },
                                ],
                                children: &[],
                            },
                            AmPartSpec {
                                name: "right_brow",
                                pivot: [-3.5, -3.5, -9.1],
                                rot: [0.0, 0.0, 0.0],
                                boxes: &[
                                    AmBox { u: 90.0, v: 2.0, pos: [-2.5, -0.5, 0.0], size: [5.0, 1.0, 0.0], inflate: 0.0, mirror: true },
                                ],
                                children: &[],
                            },
                            AmPartSpec {
                                name: "shroom_cap",
                                pivot: [0.0, -5.0, -4.0],
                                rot: [0.0, 0.0, 0.0],
                                boxes: &[
                                    AmBox { u: 0.0, v: 40.0, pos: [-10.0, -5.0, -8.0], size: [20.0, 5.0, 20.0], inflate: 0.0, mirror: false },
                                ],
                                children: &[
                                    AmPartSpec {
                                        name: "left_ear",
                                        pivot: [3.0, -4.0, 1.0],
                                        rot: [0.0, -0.6981, 0.2182],
                                        boxes: &[
                                            AmBox { u: 0.0, v: 0.0, pos: [-2.0, -12.0, -1.0], size: [4.0, 12.0, 2.0], inflate: 0.0, mirror: false },
                                        ],
                                        children: &[],
                                    },
                                    AmPartSpec {
                                        name: "right_ear",
                                        pivot: [-3.0, -4.0, 1.0],
                                        rot: [0.0, 0.6981, -0.2182],
                                        boxes: &[
                                            AmBox { u: 0.0, v: 0.0, pos: [-2.0, -12.0, -1.0], size: [4.0, 12.0, 2.0], inflate: 0.0, mirror: true },
                                        ],
                                        children: &[],
                                    },
                                ],
                            },
                            AmPartSpec {
                                name: "snout",
                                pivot: [0.0, 0.0, -10.0],
                                rot: [0.0, 0.0, 0.0],
                                boxes: &[
                                    AmBox { u: 0.0, v: 40.0, pos: [-3.0, -1.0, -1.0], size: [6.0, 4.0, 2.0], inflate: 0.0, mirror: false },
                                ],
                                children: &[
                                    AmPartSpec {
                                        name: "snout_r1",
                                        pivot: [0.0, 0.0, -1.0],
                                        rot: [-0.1309, 0.0, 0.0],
                                        boxes: &[
                                            AmBox { u: 0.0, v: 48.0, pos: [-4.0, 0.0, 0.0], size: [8.0, 2.0, 0.0], inflate: 0.0, mirror: false },
                                        ],
                                        children: &[],
                                    },
                                ],
                            },
                        ],
                    },
                    AmPartSpec {
                        name: "left_arm",
                        pivot: [9.5, -4.0, -9.5],
                        rot: [0.0, 0.0, 0.1745],
                        boxes: &[
                            AmBox { u: 51.0, v: 77.0, pos: [-2.5, -1.0, -2.5], size: [5.0, 8.0, 5.0], inflate: 0.0, mirror: false },
                        ],
                        children: &[],
                    },
                    AmPartSpec {
                        name: "right_arm",
                        pivot: [-9.5, -4.0, -9.5],
                        rot: [0.0, 0.0, -0.1745],
                        boxes: &[
                            AmBox { u: 51.0, v: 77.0, pos: [-2.5, -1.0, -2.5], size: [5.0, 8.0, 5.0], inflate: 0.0, mirror: true },
                        ],
                        children: &[],
                    },
                    AmPartSpec {
                        name: "left_leg",
                        pivot: [6.0, 2.0, 0.0],
                        rot: [0.0, 0.0, 0.0],
                        boxes: &[],
                        children: &[
                            AmPartSpec {
                                name: "left_foot",
                                pivot: [0.0, 8.0, 0.0],
                                rot: [0.0, -1.1345, 0.0],
                                boxes: &[
                                    AmBox { u: 64.0, v: 55.0, pos: [-3.0, -1.0, -15.0], size: [6.0, 4.0, 17.0], inflate: 0.0, mirror: false },
                                ],
                                children: &[],
                            },
                        ],
                    },
                    AmPartSpec {
                        name: "right_leg",
                        pivot: [-6.0, 2.0, 0.0],
                        rot: [0.0, 0.0, 0.0],
                        boxes: &[],
                        children: &[
                            AmPartSpec {
                                name: "right_foot",
                                pivot: [0.0, 8.0, 0.0],
                                rot: [0.0, 1.1345, 0.0],
                                boxes: &[
                                    AmBox { u: 64.0, v: 55.0, pos: [-3.0, -1.0, -15.0], size: [6.0, 4.0, 17.0], inflate: 0.0, mirror: true },
                                ],
                                children: &[],
                            },
                        ],
                    },
                ],
            },
        ],
    },
];

static MODEL_CACHALOT_WHALE_TEX: [f32; 2] = [512.0, 512.0];
static MODEL_CACHALOT_WHALE: &[AmPartSpec] = &[
    AmPartSpec {
        name: "root",
        pivot: [0.0, 24.0, 0.0],
        rot: [0.0, 0.0, 0.0],
        boxes: &[],
        children: &[
            AmPartSpec {
                name: "body",
                pivot: [0.0, -30.0, 0.0],
                rot: [0.0, 0.0, 0.0],
                boxes: &[
                    AmBox { u: 0.0, v: 0.0, pos: [-21.0, -30.0, -60.0], size: [42.0, 60.0, 112.0], inflate: 0.0, mirror: false },
                ],
                children: &[
                    AmPartSpec {
                        name: "top_fin",
                        pivot: [0.0, -34.0, 42.0],
                        rot: [0.0, 0.0, 0.0],
                        boxes: &[
                            AmBox { u: 0.0, v: 0.0, pos: [-3.0, -4.0, -10.0], size: [6.0, 8.0, 20.0], inflate: 0.0, mirror: false },
                        ],
                        children: &[],
                    },
                    AmPartSpec {
                        name: "arm_left",
                        pivot: [21.0, 26.0, -38.0],
                        rot: [0.0, 0.0, 0.0],
                        boxes: &[
                            AmBox { u: 304.0, v: 220.0, pos: [0.0, -2.0, -3.0], size: [36.0, 4.0, 21.0], inflate: 0.0, mirror: false },
                        ],
                        children: &[],
                    },
                    AmPartSpec {
                        name: "arm_right",
                        pivot: [-21.0, 26.0, -38.0],
                        rot: [0.0, 0.0, 0.0],
                        boxes: &[
                            AmBox { u: 304.0, v: 220.0, pos: [-36.0, -2.0, -3.0], size: [36.0, 4.0, 21.0], inflate: 0.0, mirror: true },
                        ],
                        children: &[],
                    },
                    AmPartSpec {
                        name: "tail1",
                        pivot: [0.0, -1.0, 52.0],
                        rot: [0.0, 0.0, 0.0],
                        boxes: &[
                            AmBox { u: 163.0, v: 227.0, pos: [-15.0, -22.0, 0.0], size: [30.0, 45.0, 80.0], inflate: 0.0, mirror: false },
                        ],
                        children: &[
                            AmPartSpec {
                                name: "tail2",
                                pivot: [0.0, -1.0, 80.0],
                                rot: [0.0, 0.0, 0.0],
                                boxes: &[
                                    AmBox { u: 197.0, v: 0.0, pos: [-9.0, -14.0, 0.0], size: [18.0, 28.0, 65.0], inflate: 0.0, mirror: false },
                                ],
                                children: &[
                                    AmPartSpec {
                                        name: "tail3",
                                        pivot: [0.0, 2.0, 56.0],
                                        rot: [0.0, 0.0, 0.0],
                                        boxes: &[
                                            AmBox { u: 158.0, v: 173.0, pos: [-33.0, -5.0, -5.0], size: [66.0, 9.0, 37.0], inflate: 0.0, mirror: false },
                                        ],
                                        children: &[],
                                    },
                                ],
                            },
                        ],
                    },
                    AmPartSpec {
                        name: "head",
                        pivot: [0.0, -2.0, -60.0],
                        rot: [0.0, 0.0, 0.0],
                        boxes: &[
                            AmBox { u: 0.0, v: 173.0, pos: [-18.0, -28.0, -85.0], size: [36.0, 48.0, 85.0], inflate: 0.0, mirror: false },
                        ],
                        children: &[
                            AmPartSpec {
                                name: "jaw",
                                pivot: [0.0, 20.0, 0.0],
                                rot: [0.0, 0.0, 0.0],
                                boxes: &[
                                    AmBox { u: 293.0, v: 23.0, pos: [-7.0, 0.0, -71.0], size: [14.0, 9.0, 71.0], inflate: 0.0, mirror: false },
                                ],
                                children: &[
                                    AmPartSpec {
                                        name: "teeth",
                                        pivot: [0.0, 0.0, -7.0],
                                        rot: [0.0, 0.0, 0.0],
                                        boxes: &[
                                            AmBox { u: 32.0, v: 370.0, pos: [-4.0, -4.0, -59.0], size: [8.0, 4.0, 60.0], inflate: 0.0, mirror: false },
                                        ],
                                        children: &[],
                                    },
                                ],
                            },
                        ],
                    },
                ],
            },
        ],
    },
];

static MODEL_CAPUCHIN_MONKEY_TEX: [f32; 2] = [64.0, 64.0];
static MODEL_CAPUCHIN_MONKEY: &[AmPartSpec] = &[
    AmPartSpec {
        name: "root",
        pivot: [0.0, 24.0, 0.0],
        rot: [0.0, 0.0, 0.0],
        boxes: &[],
        children: &[
            AmPartSpec {
                name: "body",
                pivot: [0.0, -9.9, 3.9],
                rot: [0.0, 0.0, 0.0],
                boxes: &[
                    AmBox { u: 0.0, v: 0.0, pos: [-3.0, -2.1, -9.9], size: [6.0, 5.0, 11.0], inflate: 0.0, mirror: false },
                ],
                children: &[
                    AmPartSpec {
                        name: "arm_left",
                        pivot: [2.1, 2.4, -8.8],
                        rot: [0.0, 0.0, 0.0],
                        boxes: &[
                            AmBox { u: 28.0, v: 17.0, pos: [-1.0, -1.5, -1.0], size: [2.0, 9.0, 2.0], inflate: 0.0, mirror: false },
                        ],
                        children: &[],
                    },
                    AmPartSpec {
                        name: "arm_right",
                        pivot: [-2.1, 2.4, -8.8],
                        rot: [0.0, 0.0, 0.0],
                        boxes: &[
                            AmBox { u: 28.0, v: 17.0, pos: [-1.0, -1.5, -1.0], size: [2.0, 9.0, 2.0], inflate: 0.0, mirror: true },
                        ],
                        children: &[],
                    },
                    AmPartSpec {
                        name: "leg_left",
                        pivot: [2.0, 2.9, 0.1],
                        rot: [0.0, 0.0, 0.0],
                        boxes: &[
                            AmBox { u: 0.0, v: 0.0, pos: [-1.0, 0.0, -1.0], size: [2.0, 7.0, 2.0], inflate: 0.0, mirror: false },
                        ],
                        children: &[],
                    },
                    AmPartSpec {
                        name: "leg_right",
                        pivot: [-2.0, 2.9, 0.1],
                        rot: [0.0, 0.0, 0.0],
                        boxes: &[
                            AmBox { u: 0.0, v: 0.0, pos: [-1.0, 0.0, -1.0], size: [2.0, 7.0, 2.0], inflate: 0.0, mirror: true },
                        ],
                        children: &[],
                    },
                    AmPartSpec {
                        name: "tail1",
                        pivot: [0.0, -1.1, 0.5],
                        rot: [0.6981, 0.0, 0.0],
                        boxes: &[
                            AmBox { u: 15.0, v: 22.0, pos: [-1.0, -1.0, 0.0], size: [2.0, 2.0, 8.0], inflate: 0.0, mirror: false },
                        ],
                        children: &[
                            AmPartSpec {
                                name: "tail2",
                                pivot: [0.0, -0.2, 7.7],
                                rot: [0.6981, 0.0, 0.0],
                                boxes: &[],
                                children: &[
                                    AmPartSpec {
                                        name: "tail2_r1",
                                        pivot: [0.0, -0.1875, -0.0791],
                                        rot: [-1.4399, 0.0, 0.0],
                                        boxes: &[
                                            AmBox { u: 0.0, v: 17.0, pos: [-1.0, -0.8125, -0.2209], size: [2.0, 3.0, 9.0], inflate: -0.1, mirror: false },
                                        ],
                                        children: &[],
                                    },
                                ],
                            },
                        ],
                    },
                    AmPartSpec {
                        name: "head",
                        pivot: [0.0, -1.1, -9.9],
                        rot: [0.0, 0.0, 0.0],
                        boxes: &[
                            AmBox { u: 24.0, v: 0.0, pos: [-2.0, -3.0, -3.0], size: [4.0, 4.0, 3.0], inflate: 0.0, mirror: false },
                        ],
                        children: &[
                            AmPartSpec {
                                name: "hair",
                                pivot: [0.0, -1.0, -2.0],
                                rot: [0.0, 0.0, 0.0],
                                boxes: &[
                                    AmBox { u: 6.0, v: 38.0, pos: [-3.0, -2.0, 0.0], size: [6.0, 4.0, 0.0], inflate: 0.0, mirror: false },
                                ],
                                children: &[],
                            },
                            AmPartSpec {
                                name: "snout",
                                pivot: [0.0, 1.0, -3.0],
                                rot: [0.0, 0.0, 0.0],
                                boxes: &[
                                    AmBox { u: 0.0, v: 17.0, pos: [-1.0, -2.0, -1.0], size: [2.0, 2.0, 1.0], inflate: 0.0, mirror: false },
                                ],
                                children: &[],
                            },
                        ],
                    },
                ],
            },
        ],
    },
];

static MODEL_CROCODILE_TEX: [f32; 2] = [256.0, 256.0];
static MODEL_CROCODILE: &[AmPartSpec] = &[
    AmPartSpec {
        name: "root",
        pivot: [0.0, 24.0, 0.0],
        rot: [0.0, 0.0, 0.0],
        boxes: &[],
        children: &[
            AmPartSpec {
                name: "body",
                pivot: [0.0, -9.0, 0.0],
                rot: [0.0, 0.0, 0.0],
                boxes: &[
                    AmBox { u: 0.0, v: 0.0, pos: [-8.0, -7.0, -13.0], size: [16.0, 12.0, 27.0], inflate: 0.0, mirror: false },
                ],
                children: &[
                    AmPartSpec {
                        name: "left_leg",
                        pivot: [8.0, 3.0, 10.0],
                        rot: [0.0, 0.0, 0.0],
                        boxes: &[
                            AmBox { u: 0.0, v: 0.0, pos: [-2.0, -2.0, -5.0], size: [5.0, 8.0, 8.0], inflate: 0.0, mirror: false },
                        ],
                        children: &[
                            AmPartSpec {
                                name: "left_foot",
                                pivot: [2.0, 6.0, -3.0],
                                rot: [0.0, 0.0, 0.0],
                                boxes: &[
                                    AmBox { u: 45.0, v: 42.0, pos: [-2.0, -0.01, -5.0], size: [5.0, 0.0, 6.0], inflate: 0.0, mirror: false },
                                ],
                                children: &[],
                            },
                        ],
                    },
                    AmPartSpec {
                        name: "right_leg",
                        pivot: [-8.0, 3.0, 10.0],
                        rot: [0.0, 0.0, 0.0],
                        boxes: &[
                            AmBox { u: 0.0, v: 0.0, pos: [-3.0, -2.0, -5.0], size: [5.0, 8.0, 8.0], inflate: 0.0, mirror: true },
                        ],
                        children: &[
                            AmPartSpec {
                                name: "right_foot",
                                pivot: [-2.0, 6.0, -3.0],
                                rot: [0.0, 0.0, 0.0],
                                boxes: &[
                                    AmBox { u: 45.0, v: 42.0, pos: [-3.0, -0.01, -5.0], size: [5.0, 0.0, 6.0], inflate: 0.0, mirror: true },
                                ],
                                children: &[],
                            },
                        ],
                    },
                    AmPartSpec {
                        name: "left_arm",
                        pivot: [9.0, 1.0, -9.0],
                        rot: [0.0, 0.0, 0.0],
                        boxes: &[
                            AmBox { u: 0.0, v: 40.0, pos: [-2.0, -2.0, -2.0], size: [4.0, 10.0, 4.0], inflate: 0.0, mirror: false },
                        ],
                        children: &[
                            AmPartSpec {
                                name: "left_hand",
                                pivot: [0.0, 8.0, 1.0],
                                rot: [0.0, 0.0, 0.0],
                                boxes: &[
                                    AmBox { u: 0.0, v: 17.0, pos: [-2.0, -0.01, -7.0], size: [6.0, 0.0, 7.0], inflate: 0.0, mirror: false },
                                ],
                                children: &[],
                            },
                        ],
                    },
                    AmPartSpec {
                        name: "right_arm",
                        pivot: [-9.0, 1.0, -9.0],
                        rot: [0.0, 0.0, 0.0],
                        boxes: &[
                            AmBox { u: 0.0, v: 40.0, pos: [-2.0, -2.0, -2.0], size: [4.0, 10.0, 4.0], inflate: 0.0, mirror: true },
                        ],
                        children: &[
                            AmPartSpec {
                                name: "right_hand",
                                pivot: [0.0, 8.0, 1.0],
                                rot: [0.0, 0.0, 0.0],
                                boxes: &[
                                    AmBox { u: 0.0, v: 17.0, pos: [-4.0, -0.01, -7.0], size: [6.0, 0.0, 7.0], inflate: 0.0, mirror: true },
                                ],
                                children: &[],
                            },
                        ],
                    },
                    AmPartSpec {
                        name: "tail1",
                        pivot: [0.0, 0.0, 16.0],
                        rot: [0.0, 0.0, 0.0],
                        boxes: &[
                            AmBox { u: 0.0, v: 40.0, pos: [-5.0, -5.0, -2.0], size: [10.0, 10.0, 24.0], inflate: 0.0, mirror: false },
                            AmBox { u: 45.0, v: 51.0, pos: [-5.0, -7.0, -2.0], size: [10.0, 2.0, 24.0], inflate: 0.0, mirror: false },
                        ],
                        children: &[
                            AmPartSpec {
                                name: "tail2",
                                pivot: [0.0, 1.0, 24.0],
                                rot: [0.0, 0.0, 0.0],
                                boxes: &[
                                    AmBox { u: 62.0, v: 15.0, pos: [-3.0, -3.0, -2.0], size: [6.0, 7.0, 25.0], inflate: 0.0, mirror: false },
                                    AmBox { u: 43.0, v: 78.0, pos: [-2.0, -5.0, -2.0], size: [4.0, 2.0, 20.0], inflate: 0.0, mirror: false },
                                ],
                                children: &[
                                    AmPartSpec {
                                        name: "tail3",
                                        pivot: [0.0, 0.0, 18.0],
                                        rot: [0.0, 0.0, 0.0],
                                        boxes: &[
                                            AmBox { u: 0.0, v: 75.0, pos: [0.0, -6.0, 0.0], size: [0.0, 10.0, 21.0], inflate: 0.0, mirror: false },
                                        ],
                                        children: &[],
                                    },
                                ],
                            },
                        ],
                    },
                    AmPartSpec {
                        name: "neck",
                        pivot: [0.0, 0.0, -15.0],
                        rot: [0.0, 0.0, 0.0],
                        boxes: &[
                            AmBox { u: 80.0, v: 89.0, pos: [-6.0, -5.0, -10.0], size: [12.0, 10.0, 12.0], inflate: 0.0, mirror: false },
                            AmBox { u: 60.0, v: 0.0, pos: [-4.0, -6.0, -10.0], size: [8.0, 1.0, 12.0], inflate: 0.0, mirror: false },
                        ],
                        children: &[
                            AmPartSpec {
                                name: "head",
                                pivot: [0.0, 1.0, -11.0],
                                rot: [0.0, 0.0, 0.0],
                                boxes: &[
                                    AmBox { u: 72.0, v: 78.0, pos: [-5.0, -4.0, -5.0], size: [10.0, 4.0, 6.0], inflate: 0.0, mirror: false },
                                    AmBox { u: 60.0, v: 14.0, pos: [-4.0, -5.0, -5.0], size: [8.0, 1.0, 5.0], inflate: 0.0, mirror: false },
                                    AmBox { u: 22.0, v: 78.0, pos: [-3.0, -4.0, -17.0], size: [6.0, 4.0, 12.0], inflate: 0.0, mirror: false },
                                ],
                                children: &[
                                    AmPartSpec {
                                        name: "crown",
                                        pivot: [0.0, -5.0, -2.0],
                                        rot: [0.0, 0.0, 0.0],
                                        boxes: &[
                                            AmBox { u: 49.0, v: 54.0, pos: [-1.5, -5.0, -2.0], size: [3.0, 5.0, 3.0], inflate: 0.0, mirror: false },
                                        ],
                                        children: &[],
                                    },
                                    AmPartSpec {
                                        name: "left_upperteeth",
                                        pivot: [0.0, 0.0, -17.0],
                                        rot: [0.0, 0.0, -0.0873],
                                        boxes: &[
                                            AmBox { u: 104.0, v: 23.0, pos: [0.0, 0.0, -0.025], size: [3.0, 2.0, 11.0], inflate: 0.0, mirror: false },
                                        ],
                                        children: &[],
                                    },
                                    AmPartSpec {
                                        name: "right_upperteeth",
                                        pivot: [0.0, 0.0, -17.0],
                                        rot: [0.0, 0.0, 0.0873],
                                        boxes: &[
                                            AmBox { u: 104.0, v: 23.0, pos: [-3.0, 0.0, -0.025], size: [3.0, 2.0, 11.0], inflate: 0.0, mirror: true },
                                        ],
                                        children: &[],
                                    },
                                    AmPartSpec {
                                        name: "jaw",
                                        pivot: [0.0, 0.0, 0.0],
                                        rot: [0.0, 0.0, 0.0],
                                        boxes: &[
                                            AmBox { u: 100.0, v: 7.0, pos: [-5.5, -2.0, -6.0], size: [11.0, 5.0, 7.0], inflate: 0.001, mirror: false },
                                            AmBox { u: 90.0, v: 48.0, pos: [-3.0, 0.0, -17.0], size: [6.0, 3.0, 11.0], inflate: 0.0, mirror: false },
                                        ],
                                        children: &[
                                            AmPartSpec {
                                                name: "left_lowerteeth",
                                                pivot: [0.0, 0.0, -17.0],
                                                rot: [0.0, 0.0, 0.0873],
                                                boxes: &[
                                                    AmBox { u: 105.0, v: 67.0, pos: [0.0, -2.0, -0.025], size: [3.0, 2.0, 11.0], inflate: 0.0, mirror: false },
                                                ],
                                                children: &[],
                                            },
                                            AmPartSpec {
                                                name: "right_lowerteeth",
                                                pivot: [0.0, 0.0, -17.0],
                                                rot: [0.0, 0.0, -0.0873],
                                                boxes: &[
                                                    AmBox { u: 105.0, v: 67.0, pos: [-3.0, -2.0, -0.025], size: [3.0, 2.0, 11.0], inflate: 0.0, mirror: true },
                                                ],
                                                children: &[],
                                            },
                                        ],
                                    },
                                ],
                            },
                        ],
                    },
                ],
            },
        ],
    },
];

static MODEL_ELEPHANT_TEX: [f32; 2] = [256.0, 256.0];
static MODEL_ELEPHANT: &[AmPartSpec] = &[
    AmPartSpec {
        name: "root",
        pivot: [0.0, 24.0, 0.0],
        rot: [0.0, 0.0, 0.0],
        boxes: &[],
        children: &[
            AmPartSpec {
                name: "body",
                pivot: [0.0, -41.0, 1.0],
                rot: [0.0, 0.0, 0.0],
                boxes: &[
                    AmBox { u: 0.0, v: 0.0, pos: [-14.0, -15.0, -24.0], size: [28.0, 29.0, 47.0], inflate: 0.0, mirror: false },
                ],
                children: &[
                    AmPartSpec {
                        name: "cabin",
                        pivot: [0.0, -14.0, -11.5],
                        rot: [0.0, 0.0, 0.0],
                        boxes: &[
                            AmBox { u: 0.0, v: 165.0, pos: [-13.0, -29.0, -11.5], size: [26.0, 28.0, 23.0], inflate: 0.0, mirror: false },
                            AmBox { u: 109.0, v: 176.0, pos: [-16.0, -29.1, -13.5], size: [32.0, 7.0, 27.0], inflate: 0.0, mirror: false },
                        ],
                        children: &[],
                    },
                    AmPartSpec {
                        name: "left_chest",
                        pivot: [14.0, -8.0, 10.0],
                        rot: [0.0, 0.0, 0.0],
                        boxes: &[
                            AmBox { u: 57.0, v: 125.0, pos: [0.0, -2.0, -10.0], size: [9.0, 13.0, 19.0], inflate: 0.0, mirror: false },
                        ],
                        children: &[],
                    },
                    AmPartSpec {
                        name: "right_chest",
                        pivot: [-14.0, -8.0, 10.0],
                        rot: [0.0, 0.0, 0.0],
                        boxes: &[
                            AmBox { u: 57.0, v: 125.0, pos: [-9.0, -2.0, -10.0], size: [9.0, 13.0, 19.0], inflate: 0.0, mirror: true },
                        ],
                        children: &[],
                    },
                    AmPartSpec {
                        name: "tail",
                        pivot: [0.0, -5.0, 23.0],
                        rot: [0.1745, 0.0, 0.0],
                        boxes: &[
                            AmBox { u: 42.0, v: 114.0, pos: [-4.0, 0.0, 0.0], size: [8.0, 20.0, 0.0], inflate: 0.0, mirror: false },
                        ],
                        children: &[],
                    },
                    AmPartSpec {
                        name: "left_arm",
                        pivot: [8.1, 9.5, -18.2],
                        rot: [0.0, 0.0, 0.0],
                        boxes: &[
                            AmBox { u: 0.0, v: 0.0, pos: [-5.5, 4.5, -5.5], size: [11.0, 27.0, 11.0], inflate: 0.0, mirror: false },
                        ],
                        children: &[],
                    },
                    AmPartSpec {
                        name: "right_arm",
                        pivot: [-8.1, 9.5, -18.2],
                        rot: [0.0, 0.0, 0.0],
                        boxes: &[
                            AmBox { u: 0.0, v: 0.0, pos: [-5.5, 4.5, -5.5], size: [11.0, 27.0, 11.0], inflate: 0.0, mirror: true },
                        ],
                        children: &[],
                    },
                    AmPartSpec {
                        name: "left_leg",
                        pivot: [8.2, 11.5, 17.2],
                        rot: [0.0, 0.0, 0.0],
                        boxes: &[
                            AmBox { u: 71.0, v: 77.0, pos: [-5.5, 2.5, -5.5], size: [11.0, 27.0, 11.0], inflate: 0.0, mirror: false },
                        ],
                        children: &[],
                    },
                    AmPartSpec {
                        name: "right_leg",
                        pivot: [-8.2, 11.5, 17.2],
                        rot: [0.0, 0.0, 0.0],
                        boxes: &[
                            AmBox { u: 71.0, v: 77.0, pos: [-5.5, 2.5, -5.5], size: [11.0, 27.0, 11.0], inflate: 0.0, mirror: true },
                        ],
                        children: &[],
                    },
                    AmPartSpec {
                        name: "head",
                        pivot: [0.0, -2.0, -25.0],
                        rot: [0.0, 0.0, 0.0],
                        boxes: &[
                            AmBox { u: 0.0, v: 77.0, pos: [-10.0, -12.0, -14.0], size: [20.0, 21.0, 15.0], inflate: 0.0, mirror: false },
                        ],
                        children: &[
                            AmPartSpec {
                                name: "left_tusk",
                                pivot: [6.5, 8.0, -11.5],
                                rot: [-0.4887, -0.1571, -0.2967],
                                boxes: &[
                                    AmBox { u: 104.0, v: 25.0, pos: [-1.5, 0.0, -1.5], size: [3.0, 12.0, 3.0], inflate: 0.0, mirror: false },
                                ],
                                children: &[],
                            },
                            AmPartSpec {
                                name: "right_tusk",
                                pivot: [-6.5, 8.0, -11.5],
                                rot: [-0.4887, 0.1571, 0.2967],
                                boxes: &[
                                    AmBox { u: 104.0, v: 25.0, pos: [-1.5, 0.0, -1.5], size: [3.0, 12.0, 3.0], inflate: 0.0, mirror: true },
                                ],
                                children: &[],
                            },
                            AmPartSpec {
                                name: "left_megatusk",
                                pivot: [6.5, 8.0, -11.5],
                                rot: [-0.2618, 0.0524, -0.2269],
                                boxes: &[
                                    AmBox { u: 0.0, v: 114.0, pos: [-1.5, 0.0, -2.5], size: [4.0, 28.0, 4.0], inflate: 0.0, mirror: false },
                                    AmBox { u: 104.0, v: 25.0, pos: [-1.5, 24.0, -19.5], size: [4.0, 4.0, 17.0], inflate: 0.0, mirror: false },
                                ],
                                children: &[],
                            },
                            AmPartSpec {
                                name: "right_megatusk",
                                pivot: [-6.5, 8.0, -11.5],
                                rot: [-0.2618, -0.0524, 0.2269],
                                boxes: &[
                                    AmBox { u: 0.0, v: 114.0, pos: [-2.5, 0.0, -2.5], size: [4.0, 28.0, 4.0], inflate: 0.0, mirror: true },
                                    AmBox { u: 104.0, v: 25.0, pos: [-2.5, 24.0, -19.5], size: [4.0, 4.0, 17.0], inflate: 0.0, mirror: true },
                                ],
                                children: &[],
                            },
                            AmPartSpec {
                                name: "left_ear",
                                pivot: [9.0, -3.0, -3.0],
                                rot: [0.0, -0.6981, 0.0],
                                boxes: &[
                                    AmBox { u: 104.0, v: 0.0, pos: [0.0, -4.0, -1.0], size: [20.0, 22.0, 2.0], inflate: 0.0, mirror: false },
                                ],
                                children: &[],
                            },
                            AmPartSpec {
                                name: "right_ear",
                                pivot: [-9.0, -3.0, -3.0],
                                rot: [0.0, 0.6981, 0.0],
                                boxes: &[
                                    AmBox { u: 104.0, v: 0.0, pos: [-20.0, -4.0, -1.0], size: [20.0, 22.0, 2.0], inflate: 0.0, mirror: true },
                                ],
                                children: &[],
                            },
                            AmPartSpec {
                                name: "trunk1",
                                pivot: [0.0, 3.0, -16.0],
                                rot: [0.0, 0.0, 0.0],
                                boxes: &[
                                    AmBox { u: 108.0, v: 108.0, pos: [-4.0, -4.0, -5.0], size: [8.0, 24.0, 8.0], inflate: 0.0, mirror: false },
                                ],
                                children: &[
                                    AmPartSpec {
                                        name: "trunk2",
                                        pivot: [0.0, 20.0, 0.0],
                                        rot: [0.0, 0.0, 0.0],
                                        boxes: &[
                                            AmBox { u: 17.0, v: 114.0, pos: [-3.0, 0.0, -3.0], size: [6.0, 18.0, 6.0], inflate: 0.0, mirror: false },
                                        ],
                                        children: &[],
                                    },
                                ],
                            },
                        ],
                    },
                ],
            },
        ],
    },
];

static MODEL_EMU_TEX: [f32; 2] = [128.0, 128.0];
static MODEL_EMU: &[AmPartSpec] = &[
    AmPartSpec {
        name: "root",
        pivot: [0.0, 24.0, 0.0],
        rot: [0.0, 0.0, 0.0],
        boxes: &[],
        children: &[
            AmPartSpec {
                name: "body",
                pivot: [0.0, -19.625, -0.125],
                rot: [0.0, 0.0, 0.0],
                boxes: &[
                    AmBox { u: 0.0, v: 0.0, pos: [-6.0, -4.375, -10.875], size: [12.0, 11.0, 21.0], inflate: 0.0, mirror: false },
                ],
                children: &[
                    AmPartSpec {
                        name: "leg_left",
                        pivot: [3.0, 6.625, 0.125],
                        rot: [0.0, 0.0, 0.0],
                        boxes: &[
                            AmBox { u: 0.0, v: 55.0, pos: [-1.0, 0.0, -1.0], size: [2.0, 11.0, 2.0], inflate: 0.0, mirror: false },
                        ],
                        children: &[
                            AmPartSpec {
                                name: "legfur_left",
                                pivot: [0.0, 0.0, 0.0],
                                rot: [0.0, 0.0, 0.0],
                                boxes: &[
                                    AmBox { u: 31.0, v: 33.0, pos: [-2.0, 0.0, -2.0], size: [4.0, 3.0, 4.0], inflate: 0.0, mirror: false },
                                ],
                                children: &[],
                            },
                            AmPartSpec {
                                name: "foot_left",
                                pivot: [0.0, 11.0, -1.0],
                                rot: [0.0, 0.0, 0.0],
                                boxes: &[
                                    AmBox { u: 0.0, v: 10.0, pos: [-1.5, 0.0, -4.0], size: [3.0, 2.0, 6.0], inflate: 0.0, mirror: false },
                                ],
                                children: &[],
                            },
                        ],
                    },
                    AmPartSpec {
                        name: "leg_right",
                        pivot: [-3.0, 6.625, 0.125],
                        rot: [0.0, 0.0, 0.0],
                        boxes: &[
                            AmBox { u: 0.0, v: 55.0, pos: [-1.0, 0.0, -1.0], size: [2.0, 11.0, 2.0], inflate: 0.0, mirror: true },
                        ],
                        children: &[
                            AmPartSpec {
                                name: "legfur_right",
                                pivot: [0.0, 0.0, 0.0],
                                rot: [0.0, 0.0, 0.0],
                                boxes: &[
                                    AmBox { u: 31.0, v: 33.0, pos: [-2.0, 0.0, -2.0], size: [4.0, 3.0, 4.0], inflate: 0.0, mirror: true },
                                ],
                                children: &[],
                            },
                            AmPartSpec {
                                name: "foot_right",
                                pivot: [0.0, 11.0, -1.0],
                                rot: [0.0, 0.0, 0.0],
                                boxes: &[
                                    AmBox { u: 0.0, v: 10.0, pos: [-1.5, 0.0, -4.0], size: [3.0, 2.0, 6.0], inflate: 0.0, mirror: true },
                                ],
                                children: &[],
                            },
                        ],
                    },
                    AmPartSpec {
                        name: "neck1",
                        pivot: [0.0, 0.625, -9.5],
                        rot: [0.0, 0.0, 0.0],
                        boxes: &[
                            AmBox { u: 41.0, v: 41.0, pos: [-3.0, -9.0, -6.0], size: [6.0, 12.0, 6.0], inflate: 0.0, mirror: false },
                        ],
                        children: &[
                            AmPartSpec {
                                name: "neck2",
                                pivot: [0.0, -8.5, -2.0],
                                rot: [0.0, 0.0, 0.0],
                                boxes: &[
                                    AmBox { u: 46.0, v: 0.0, pos: [-2.0, -7.0, -2.0], size: [4.0, 7.0, 4.0], inflate: 0.0, mirror: false },
                                ],
                                children: &[
                                    AmPartSpec {
                                        name: "headPivot",
                                        pivot: [-0.5, -6.5, 0.0],
                                        rot: [0.0, 0.0, 0.0],
                                        boxes: &[],
                                        children: &[
                                            AmPartSpec {
                                                name: "head",
                                                pivot: [0.0, 0.0, 0.0],
                                                rot: [0.0, 0.0, 0.0],
                                                boxes: &[
                                                    AmBox { u: 0.0, v: 0.0, pos: [-2.0, -4.0, -3.0], size: [5.0, 4.0, 5.0], inflate: 0.0, mirror: false },
                                                    AmBox { u: 71.0, v: 54.0, pos: [0.5, -6.0, -3.0], size: [0.0, 6.0, 7.0], inflate: 0.0, mirror: false },
                                                ],
                                                children: &[
                                                    AmPartSpec {
                                                        name: "beak",
                                                        pivot: [0.5, -1.0, -3.0],
                                                        rot: [0.0, 0.0, 0.0],
                                                        boxes: &[
                                                            AmBox { u: 46.0, v: 12.0, pos: [-2.0, -1.0, -3.0], size: [4.0, 2.0, 3.0], inflate: 0.0, mirror: false },
                                                        ],
                                                        children: &[],
                                                    },
                                                ],
                                            },
                                        ],
                                    },
                                ],
                            },
                        ],
                    },
                    AmPartSpec {
                        name: "tail",
                        pivot: [0.0, -0.875, 9.125],
                        rot: [0.0, 0.0, 0.0],
                        boxes: &[
                            AmBox { u: 0.0, v: 33.0, pos: [-5.0, -0.5, -5.0], size: [10.0, 11.0, 10.0], inflate: 0.0, mirror: false },
                        ],
                        children: &[],
                    },
                ],
            },
        ],
    },
];

static MODEL_ENDERIOPHAGE_TEX: [f32; 2] = [128.0, 128.0];
static MODEL_ENDERIOPHAGE: &[AmPartSpec] = &[
    AmPartSpec {
        name: "root",
        pivot: [0.0, 24.0, 0.0],
        rot: [0.0, 0.0, 0.0],
        boxes: &[],
        children: &[
            AmPartSpec {
                name: "body",
                pivot: [0.0, -11.0, 0.0],
                rot: [0.0, 0.0, 0.0],
                boxes: &[
                    AmBox { u: 0.0, v: 30.0, pos: [-4.0, -2.0, -4.0], size: [8.0, 3.0, 8.0], inflate: 0.0, mirror: false },
                ],
                children: &[
                    AmPartSpec {
                        name: "mouth",
                        pivot: [0.0, 1.0, 0.0],
                        rot: [0.0, 0.0, 0.0],
                        boxes: &[
                            AmBox { u: 0.0, v: 0.0, pos: [-1.0, -5.0, -1.0], size: [2.0, 7.0, 2.0], inflate: 0.0, mirror: false },
                        ],
                        children: &[],
                    },
                    AmPartSpec {
                        name: "sheath",
                        pivot: [0.0, -2.0, 0.0],
                        rot: [0.0, 0.0, 0.0],
                        boxes: &[
                            AmBox { u: 50.0, v: 43.0, pos: [-2.0, -14.0, -2.0], size: [4.0, 14.0, 4.0], inflate: 0.0, mirror: false },
                        ],
                        children: &[
                            AmPartSpec {
                                name: "collar",
                                pivot: [0.0, -14.0, 0.0],
                                rot: [0.0, 0.0, 0.0],
                                boxes: &[
                                    AmBox { u: 0.0, v: 55.0, pos: [-3.0, -1.0, -3.0], size: [6.0, 1.0, 6.0], inflate: 0.0, mirror: false },
                                ],
                                children: &[
                                    AmPartSpec {
                                        name: "capsid",
                                        pivot: [0.0, -1.0, 0.0],
                                        rot: [0.0, 0.0, 0.0],
                                        boxes: &[
                                            AmBox { u: 0.0, v: 0.0, pos: [-7.0, -15.0, -7.0], size: [14.0, 15.0, 14.0], inflate: 0.0, mirror: false },
                                        ],
                                        children: &[
                                            AmPartSpec {
                                                name: "eye",
                                                pivot: [0.0, -8.0, 0.0],
                                                rot: [0.0, 0.0, 0.0],
                                                boxes: &[
                                                    AmBox { u: 43.0, v: 0.0, pos: [-3.0, -3.0, -3.0], size: [6.0, 6.0, 6.0], inflate: 0.0, mirror: false },
                                                ],
                                                children: &[],
                                            },
                                        ],
                                    },
                                ],
                            },
                        ],
                    },
                    AmPartSpec {
                        name: "tailmid_leftPivot",
                        pivot: [4.0, -1.0, 0.0],
                        rot: [0.0, 0.0, 0.0],
                        boxes: &[],
                        children: &[
                            AmPartSpec {
                                name: "tailmid_left",
                                pivot: [0.0, 0.0, 0.0],
                                rot: [0.0, 0.0, 0.0],
                                boxes: &[
                                    AmBox { u: 25.0, v: 43.0, pos: [0.0, 0.0, 0.0], size: [12.0, 12.0, 0.0], inflate: 0.0, mirror: false },
                                ],
                                children: &[],
                            },
                        ],
                    },
                    AmPartSpec {
                        name: "tailmid_rightPivot",
                        pivot: [-4.0, -1.0, 0.0],
                        rot: [0.0, 0.0, 0.0],
                        boxes: &[],
                        children: &[
                            AmPartSpec {
                                name: "tailmid_right",
                                pivot: [0.0, 0.0, 0.0],
                                rot: [0.0, 0.0, 0.0],
                                boxes: &[
                                    AmBox { u: 25.0, v: 43.0, pos: [-12.0, 0.0, 0.0], size: [12.0, 12.0, 0.0], inflate: 0.0, mirror: true },
                                ],
                                children: &[],
                            },
                        ],
                    },
                    AmPartSpec {
                        name: "tailback_leftPivot",
                        pivot: [4.0, -1.0, 4.0],
                        rot: [0.0, -0.7854, 0.0],
                        boxes: &[],
                        children: &[
                            AmPartSpec {
                                name: "tailback_left",
                                pivot: [0.0, 0.0, 0.0],
                                rot: [0.0, 0.0, 0.0],
                                boxes: &[
                                    AmBox { u: 33.0, v: 30.0, pos: [0.0, 0.0, 0.0], size: [12.0, 12.0, 0.0], inflate: 0.0, mirror: false },
                                ],
                                children: &[],
                            },
                        ],
                    },
                    AmPartSpec {
                        name: "tailback_rightPivot",
                        pivot: [-4.0, -1.0, 4.0],
                        rot: [0.0, 0.7854, 0.0],
                        boxes: &[],
                        children: &[
                            AmPartSpec {
                                name: "tailback_right",
                                pivot: [0.0, 0.0, 0.0],
                                rot: [0.0, 0.0, 0.0],
                                boxes: &[
                                    AmBox { u: 33.0, v: 30.0, pos: [-12.0, 0.0, 0.0], size: [12.0, 12.0, 0.0], inflate: 0.0, mirror: true },
                                ],
                                children: &[],
                            },
                        ],
                    },
                    AmPartSpec {
                        name: "tailfront_leftPivot",
                        pivot: [4.0, -1.0, -4.0],
                        rot: [0.0, 0.6981, 0.0],
                        boxes: &[],
                        children: &[
                            AmPartSpec {
                                name: "tailfront_left",
                                pivot: [0.0, 0.0, 0.0],
                                rot: [0.0, 0.0, 0.0],
                                boxes: &[
                                    AmBox { u: 0.0, v: 42.0, pos: [0.0, 0.0, 0.0], size: [12.0, 12.0, 0.0], inflate: 0.0, mirror: false },
                                ],
                                children: &[],
                            },
                        ],
                    },
                    AmPartSpec {
                        name: "tailfront_rightPivot",
                        pivot: [-4.0, -1.0, -4.0],
                        rot: [0.0, -0.6981, 0.0],
                        boxes: &[],
                        children: &[
                            AmPartSpec {
                                name: "tailfront_right",
                                pivot: [0.0, 0.0, 0.0],
                                rot: [0.0, 0.0, 0.0],
                                boxes: &[
                                    AmBox { u: 0.0, v: 42.0, pos: [-12.0, 0.0, 0.0], size: [12.0, 12.0, 0.0], inflate: 0.0, mirror: true },
                                ],
                                children: &[],
                            },
                        ],
                    },
                ],
            },
        ],
    },
];

static MODEL_FARSEER_TEX: [f32; 2] = [128.0, 128.0];
static MODEL_FARSEER: &[AmPartSpec] = &[
    AmPartSpec {
        name: "root",
        pivot: [0.0, 24.0, 0.0],
        rot: [0.0, 0.0, 0.0],
        boxes: &[],
        children: &[
            AmPartSpec {
                name: "bodyCube1",
                pivot: [2.0, -8.0, 0.0],
                rot: [0.0, 0.0, 0.0],
                boxes: &[
                    AmBox { u: 0.0, v: 56.0, pos: [-5.0, -2.0, -3.0], size: [10.0, 4.0, 5.0], inflate: 0.0, mirror: false },
                ],
                children: &[],
            },
            AmPartSpec {
                name: "head",
                pivot: [0.0, -15.0, 0.0],
                rot: [0.0, 0.0, 0.0],
                boxes: &[
                    AmBox { u: 0.0, v: 0.0, pos: [-10.5, -5.0, -6.0], size: [21.0, 9.0, 13.0], inflate: 0.0, mirror: false },
                ],
                children: &[
                    AmPartSpec {
                        name: "leftUpperMask",
                        pivot: [0.0, -5.0, 1.0],
                        rot: [0.0, 0.0, 0.0],
                        boxes: &[
                            AmBox { u: 0.0, v: 23.0, pos: [0.0, -0.5, -7.9], size: [11.0, 7.0, 8.0], inflate: 0.0, mirror: false },
                        ],
                        children: &[],
                    },
                    AmPartSpec {
                        name: "rightUpperMask",
                        pivot: [0.0, -5.0, 1.0],
                        rot: [0.0, 0.0, 0.0],
                        boxes: &[
                            AmBox { u: 0.0, v: 23.0, pos: [-11.0, -0.5, -7.9], size: [11.0, 7.0, 8.0], inflate: 0.0, mirror: true },
                        ],
                        children: &[],
                    },
                    AmPartSpec {
                        name: "leftLowerMask",
                        pivot: [0.0, 3.0, 1.0],
                        rot: [0.0, 0.0, 0.0],
                        boxes: &[
                            AmBox { u: 31.0, v: 31.0, pos: [0.0, -2.5, -7.9], size: [11.0, 4.0, 8.0], inflate: 0.0, mirror: false },
                        ],
                        children: &[],
                    },
                    AmPartSpec {
                        name: "rightLowerMask",
                        pivot: [0.0, 3.0, 1.0],
                        rot: [0.0, 0.0, 0.0],
                        boxes: &[
                            AmBox { u: 31.0, v: 31.0, pos: [-11.0, -2.5, -7.9], size: [11.0, 4.0, 8.0], inflate: 0.0, mirror: true },
                        ],
                        children: &[],
                    },
                    AmPartSpec {
                        name: "eye",
                        pivot: [0.0, 4.0, -1.0],
                        rot: [0.0, 0.0, 0.0],
                        boxes: &[
                            AmBox { u: 56.0, v: 0.0, pos: [-4.5, -8.0, -6.0], size: [9.0, 4.0, 2.0], inflate: 0.0, mirror: false },
                        ],
                        children: &[],
                    },
                ],
            },
            AmPartSpec {
                name: "bodyCube2",
                pivot: [1.0, -2.0, 1.0],
                rot: [0.0, 0.0, 0.0],
                boxes: &[
                    AmBox { u: 33.0, v: 44.0, pos: [-6.0, -3.0, -3.0], size: [10.0, 5.0, 6.0], inflate: 0.0, mirror: false },
                ],
                children: &[],
            },
            AmPartSpec {
                name: "leftArm",
                pivot: [9.0, -16.5, 9.0],
                rot: [0.0, 0.0, -0.7854],
                boxes: &[
                    AmBox { u: 31.0, v: 23.0, pos: [-1.0, -1.5, -2.0], size: [16.0, 3.0, 4.0], inflate: 0.0, mirror: false },
                ],
                children: &[
                    AmPartSpec {
                        name: "leftElbow",
                        pivot: [15.0, 0.0, 0.0],
                        rot: [0.0, 0.0, 0.0],
                        boxes: &[
                            AmBox { u: 0.0, v: 39.0, pos: [-1.0, -1.0, -13.0], size: [2.0, 2.0, 14.0], inflate: 0.0, mirror: false },
                        ],
                        children: &[
                            AmPartSpec {
                                name: "leftHand",
                                pivot: [0.0, 0.0, -12.0],
                                rot: [0.0, 0.0, 0.0],
                                boxes: &[],
                                children: &[
                                    AmPartSpec {
                                        name: "leftUpperRFinger",
                                        pivot: [-1.4, -1.4, 0.0],
                                        rot: [0.0, 0.0, -0.7854],
                                        boxes: &[
                                            AmBox { u: 0.0, v: 0.0, pos: [-1.0, -6.0, -3.0], size: [2.0, 7.0, 4.0], inflate: 0.0, mirror: false },
                                        ],
                                        children: &[],
                                    },
                                    AmPartSpec {
                                        name: "leftLowerRFinger",
                                        pivot: [-1.4, 1.4, 0.0],
                                        rot: [0.0, 0.0, -2.3562],
                                        boxes: &[
                                            AmBox { u: 0.0, v: 0.0, pos: [-1.0, -6.0, -3.0], size: [2.0, 7.0, 4.0], inflate: 0.0, mirror: false },
                                        ],
                                        children: &[],
                                    },
                                    AmPartSpec {
                                        name: "leftLowerLFinger",
                                        pivot: [1.4, 1.4, 0.0],
                                        rot: [0.0, 0.0, 2.3562],
                                        boxes: &[
                                            AmBox { u: 0.0, v: 0.0, pos: [-1.0, -6.0, -3.0], size: [2.0, 7.0, 4.0], inflate: 0.0, mirror: false },
                                        ],
                                        children: &[],
                                    },
                                    AmPartSpec {
                                        name: "leftUpperLFinger",
                                        pivot: [1.4, -1.4, 0.0],
                                        rot: [0.0, 0.0, 0.7854],
                                        boxes: &[
                                            AmBox { u: 0.0, v: 0.0, pos: [-1.0, -6.0, -3.0], size: [2.0, 7.0, 4.0], inflate: 0.0, mirror: false },
                                        ],
                                        children: &[],
                                    },
                                ],
                            },
                        ],
                    },
                ],
            },
            AmPartSpec {
                name: "leftArm2",
                pivot: [6.0, -13.5, 9.0],
                rot: [0.0, 0.0, 0.6545],
                boxes: &[
                    AmBox { u: 31.0, v: 23.0, pos: [-1.0, -1.5, -2.0], size: [16.0, 3.0, 4.0], inflate: 0.0, mirror: false },
                ],
                children: &[
                    AmPartSpec {
                        name: "leftElbow2",
                        pivot: [15.0, 0.0, 0.0],
                        rot: [0.0, 0.0, 0.0],
                        boxes: &[
                            AmBox { u: 0.0, v: 39.0, pos: [-1.0, -1.0, -13.0], size: [2.0, 2.0, 14.0], inflate: 0.0, mirror: false },
                        ],
                        children: &[
                            AmPartSpec {
                                name: "leftHand2",
                                pivot: [0.0, 0.0, -12.0],
                                rot: [0.0, 0.0, 0.0],
                                boxes: &[],
                                children: &[
                                    AmPartSpec {
                                        name: "leftUpperRFinger2",
                                        pivot: [-1.4, -1.4, 0.0],
                                        rot: [0.0, 0.0, -0.7854],
                                        boxes: &[
                                            AmBox { u: 0.0, v: 0.0, pos: [-1.0, -6.0, -3.0], size: [2.0, 7.0, 4.0], inflate: 0.0, mirror: false },
                                        ],
                                        children: &[],
                                    },
                                    AmPartSpec {
                                        name: "leftLowerRFinger2",
                                        pivot: [-1.4, 1.4, 0.0],
                                        rot: [0.0, 0.0, -2.3562],
                                        boxes: &[
                                            AmBox { u: 0.0, v: 0.0, pos: [-1.0, -6.0, -3.0], size: [2.0, 7.0, 4.0], inflate: 0.0, mirror: false },
                                        ],
                                        children: &[],
                                    },
                                    AmPartSpec {
                                        name: "leftLowerLFinger2",
                                        pivot: [1.4, 1.4, 0.0],
                                        rot: [0.0, 0.0, 2.3562],
                                        boxes: &[
                                            AmBox { u: 0.0, v: 0.0, pos: [-1.0, -6.0, -3.0], size: [2.0, 7.0, 4.0], inflate: 0.0, mirror: false },
                                        ],
                                        children: &[],
                                    },
                                    AmPartSpec {
                                        name: "leftUpperLFinger2",
                                        pivot: [1.4, -1.4, 0.0],
                                        rot: [0.0, 0.0, 0.7854],
                                        boxes: &[
                                            AmBox { u: 0.0, v: 0.0, pos: [-1.0, -6.0, -3.0], size: [2.0, 7.0, 4.0], inflate: 0.0, mirror: false },
                                        ],
                                        children: &[],
                                    },
                                ],
                            },
                        ],
                    },
                ],
            },
            AmPartSpec {
                name: "rightArm",
                pivot: [-9.0, -16.5, 9.0],
                rot: [0.0, 0.0, 0.7854],
                boxes: &[
                    AmBox { u: 31.0, v: 23.0, pos: [-15.0, -1.5, -2.0], size: [16.0, 3.0, 4.0], inflate: 0.0, mirror: true },
                ],
                children: &[
                    AmPartSpec {
                        name: "rightElbow",
                        pivot: [-15.0, 0.0, 0.0],
                        rot: [0.0, 0.0, 0.0],
                        boxes: &[
                            AmBox { u: 0.0, v: 39.0, pos: [-1.0, -1.0, -13.0], size: [2.0, 2.0, 14.0], inflate: 0.0, mirror: true },
                        ],
                        children: &[
                            AmPartSpec {
                                name: "rightHand",
                                pivot: [0.0, 0.0, -12.0],
                                rot: [0.0, 0.0, 0.0],
                                boxes: &[],
                                children: &[
                                    AmPartSpec {
                                        name: "rightUpperRFinger",
                                        pivot: [1.4, -1.4, 0.0],
                                        rot: [0.0, 0.0, 0.7854],
                                        boxes: &[
                                            AmBox { u: 0.0, v: 0.0, pos: [-1.0, -6.0, -3.0], size: [2.0, 7.0, 4.0], inflate: 0.0, mirror: true },
                                        ],
                                        children: &[],
                                    },
                                    AmPartSpec {
                                        name: "rightLowerRFinger2",
                                        pivot: [1.4, 1.4, 0.0],
                                        rot: [0.0, 0.0, 2.3562],
                                        boxes: &[
                                            AmBox { u: 0.0, v: 0.0, pos: [-1.0, -6.0, -3.0], size: [2.0, 7.0, 4.0], inflate: 0.0, mirror: true },
                                        ],
                                        children: &[],
                                    },
                                    AmPartSpec {
                                        name: "rightLowerLFinger",
                                        pivot: [-1.4, 1.4, 0.0],
                                        rot: [0.0, 0.0, -2.3562],
                                        boxes: &[
                                            AmBox { u: 0.0, v: 0.0, pos: [-1.0, -6.0, -3.0], size: [2.0, 7.0, 4.0], inflate: 0.0, mirror: true },
                                        ],
                                        children: &[],
                                    },
                                    AmPartSpec {
                                        name: "rightUpperLFinger",
                                        pivot: [-1.4, -1.4, 0.0],
                                        rot: [0.0, 0.0, -0.7854],
                                        boxes: &[
                                            AmBox { u: 0.0, v: 0.0, pos: [-1.0, -6.0, -3.0], size: [2.0, 7.0, 4.0], inflate: 0.0, mirror: true },
                                        ],
                                        children: &[],
                                    },
                                ],
                            },
                        ],
                    },
                ],
            },
            AmPartSpec {
                name: "rightArm2",
                pivot: [-6.0, -13.5, 9.0],
                rot: [0.0, 0.0, -0.6545],
                boxes: &[
                    AmBox { u: 31.0, v: 23.0, pos: [-15.0, -1.5, -2.0], size: [16.0, 3.0, 4.0], inflate: 0.0, mirror: true },
                ],
                children: &[
                    AmPartSpec {
                        name: "rightElbow2",
                        pivot: [-15.0, 0.0, 0.0],
                        rot: [0.0, 0.0, 0.0],
                        boxes: &[
                            AmBox { u: 0.0, v: 39.0, pos: [-1.0, -1.0, -13.0], size: [2.0, 2.0, 14.0], inflate: 0.0, mirror: true },
                        ],
                        children: &[
                            AmPartSpec {
                                name: "rightHand2",
                                pivot: [0.0, 0.0, -12.0],
                                rot: [0.0, 0.0, 0.0],
                                boxes: &[],
                                children: &[
                                    AmPartSpec {
                                        name: "rightUpperRFinger2",
                                        pivot: [1.4, -1.4, 0.0],
                                        rot: [0.0, 0.0, 0.7854],
                                        boxes: &[
                                            AmBox { u: 0.0, v: 0.0, pos: [-1.0, -6.0, -3.0], size: [2.0, 7.0, 4.0], inflate: 0.0, mirror: true },
                                        ],
                                        children: &[],
                                    },
                                    AmPartSpec {
                                        name: "rightLowerRFinger3",
                                        pivot: [1.4, 1.4, 0.0],
                                        rot: [0.0, 0.0, 2.3562],
                                        boxes: &[
                                            AmBox { u: 0.0, v: 0.0, pos: [-1.0, -6.0, -3.0], size: [2.0, 7.0, 4.0], inflate: 0.0, mirror: true },
                                        ],
                                        children: &[],
                                    },
                                    AmPartSpec {
                                        name: "rightLowerLFinger2",
                                        pivot: [-1.4, 1.4, 0.0],
                                        rot: [0.0, 0.0, -2.3562],
                                        boxes: &[
                                            AmBox { u: 0.0, v: 0.0, pos: [-1.0, -6.0, -3.0], size: [2.0, 7.0, 4.0], inflate: 0.0, mirror: true },
                                        ],
                                        children: &[],
                                    },
                                    AmPartSpec {
                                        name: "rightUpperLFinger2",
                                        pivot: [-1.4, -1.4, 0.0],
                                        rot: [0.0, 0.0, -0.7854],
                                        boxes: &[
                                            AmBox { u: 0.0, v: 0.0, pos: [-1.0, -6.0, -3.0], size: [2.0, 7.0, 4.0], inflate: 0.0, mirror: true },
                                        ],
                                        children: &[],
                                    },
                                ],
                            },
                        ],
                    },
                ],
            },
        ],
    },
];

static MODEL_FRILLED_SHARK_TEX: [f32; 2] = [128.0, 128.0];
static MODEL_FRILLED_SHARK: &[AmPartSpec] = &[
    AmPartSpec {
        name: "root",
        pivot: [0.0, 24.0, 0.0],
        rot: [0.0, 0.0, 0.0],
        boxes: &[],
        children: &[
            AmPartSpec {
                name: "body",
                pivot: [0.0, -3.0, 0.0],
                rot: [0.0, 0.0, 0.0],
                boxes: &[
                    AmBox { u: 0.0, v: 0.0, pos: [-3.0, -3.0, -15.0], size: [6.0, 6.0, 18.0], inflate: 0.0, mirror: false },
                    AmBox { u: 66.0, v: 59.0, pos: [0.0, -9.0, -14.0], size: [0.0, 6.0, 17.0], inflate: 0.0, mirror: false },
                ],
                children: &[
                    AmPartSpec {
                        name: "head",
                        pivot: [0.0, -2.0, -15.0],
                        rot: [0.0, 0.0, 0.0],
                        boxes: &[
                            AmBox { u: 31.0, v: 0.0, pos: [-3.0, -1.0, -7.0], size: [6.0, 3.0, 7.0], inflate: 0.0, mirror: false },
                        ],
                        children: &[
                            AmPartSpec {
                                name: "jaw",
                                pivot: [0.0, 2.4, 0.4],
                                rot: [0.2618, 0.0, 0.0],
                                boxes: &[
                                    AmBox { u: 41.0, v: 25.0, pos: [-2.5, 0.0, -7.0], size: [5.0, 2.0, 7.0], inflate: 0.0, mirror: false },
                                ],
                                children: &[],
                            },
                        ],
                    },
                    AmPartSpec {
                        name: "pectoralfin_left",
                        pivot: [3.0, 2.4, -10.0],
                        rot: [0.0, 0.0, 0.48],
                        boxes: &[
                            AmBox { u: 41.0, v: 42.0, pos: [0.0, 0.0, 0.0], size: [5.0, 0.0, 7.0], inflate: 0.0, mirror: false },
                        ],
                        children: &[],
                    },
                    AmPartSpec {
                        name: "pectoralfin_right",
                        pivot: [-3.0, 2.4, -10.0],
                        rot: [0.0, 0.0, -0.48],
                        boxes: &[
                            AmBox { u: 41.0, v: 42.0, pos: [-5.0, 0.0, 0.0], size: [5.0, 0.0, 7.0], inflate: 0.0, mirror: true },
                        ],
                        children: &[],
                    },
                    AmPartSpec {
                        name: "tail1",
                        pivot: [0.0, -0.9, 3.0],
                        rot: [0.0, 0.0, 0.0],
                        boxes: &[
                            AmBox { u: 21.0, v: 25.0, pos: [-2.0, -2.0, 0.0], size: [4.0, 5.0, 11.0], inflate: 0.0, mirror: false },
                            AmBox { u: 0.0, v: 25.0, pos: [0.0, -5.0, 5.0], size: [0.0, 3.0, 6.0], inflate: 0.0, mirror: false },
                        ],
                        children: &[
                            AmPartSpec {
                                name: "pelvicfin_left",
                                pivot: [2.0, 3.0, 5.0],
                                rot: [0.0, 0.0, -0.9599],
                                boxes: &[
                                    AmBox { u: 21.0, v: 25.0, pos: [0.0, 0.0, -1.0], size: [0.0, 3.0, 5.0], inflate: 0.0, mirror: false },
                                ],
                                children: &[],
                            },
                            AmPartSpec {
                                name: "pelvicfin_right",
                                pivot: [-2.0, 3.0, 5.0],
                                rot: [0.0, 0.0, 0.9599],
                                boxes: &[
                                    AmBox { u: 21.0, v: 25.0, pos: [0.0, 0.0, -1.0], size: [0.0, 3.0, 5.0], inflate: 0.0, mirror: true },
                                ],
                                children: &[],
                            },
                            AmPartSpec {
                                name: "tail2",
                                pivot: [0.0, 0.1, 11.0],
                                rot: [0.0, 0.0, 0.0],
                                boxes: &[
                                    AmBox { u: 0.0, v: 25.0, pos: [0.0, -6.0, 0.0], size: [0.0, 11.0, 20.0], inflate: 0.0, mirror: false },
                                ],
                                children: &[],
                            },
                        ],
                    },
                ],
            },
        ],
    },
];

static MODEL_FROSTSTALKER_TEX: [f32; 2] = [128.0, 128.0];
static MODEL_FROSTSTALKER: &[AmPartSpec] = &[
    AmPartSpec {
        name: "root",
        pivot: [0.0, 24.0, 0.0],
        rot: [0.0, 0.0, 0.0],
        boxes: &[],
        children: &[
            AmPartSpec {
                name: "body",
                pivot: [0.0, -11.0, 2.0],
                rot: [0.0, 0.0, 0.0],
                boxes: &[
                    AmBox { u: 0.0, v: 0.0, pos: [-3.0, -4.0, -10.0], size: [6.0, 7.0, 16.0], inflate: 0.0, mirror: false },
                ],
                children: &[
                    AmPartSpec {
                        name: "tail1",
                        pivot: [0.0, -1.0, 5.0],
                        rot: [0.0, 0.0, 0.0],
                        boxes: &[
                            AmBox { u: 34.0, v: 24.0, pos: [-2.0, -3.0, 1.0], size: [4.0, 5.0, 9.0], inflate: 0.0, mirror: false },
                            AmBox { u: 0.0, v: 41.0, pos: [-1.0, -5.0, 1.0], size: [2.0, 2.0, 9.0], inflate: 0.0, mirror: false },
                        ],
                        children: &[
                            AmPartSpec {
                                name: "tail2",
                                pivot: [0.0, -2.0, 9.0],
                                rot: [0.0, 0.0, 0.0],
                                boxes: &[
                                    AmBox { u: 29.0, v: 0.0, pos: [-1.0, -1.0, 1.0], size: [2.0, 3.0, 11.0], inflate: 0.0, mirror: false },
                                    AmBox { u: 21.0, v: 29.0, pos: [0.0, -7.0, 1.0], size: [0.0, 8.0, 12.0], inflate: 0.0, mirror: false },
                                ],
                                children: &[],
                            },
                        ],
                    },
                    AmPartSpec {
                        name: "icespikesleft",
                        pivot: [0.0, -4.0, 0.5],
                        rot: [0.0, -0.3927, 0.0],
                        boxes: &[
                            AmBox { u: 35.0, v: 39.0, pos: [0.0, -6.0, -5.5], size: [0.0, 6.0, 11.0], inflate: 0.0, mirror: false },
                        ],
                        children: &[],
                    },
                    AmPartSpec {
                        name: "icespikesright",
                        pivot: [0.0, -4.0, 0.5],
                        rot: [0.0, 0.3927, 0.0],
                        boxes: &[
                            AmBox { u: 35.0, v: 39.0, pos: [0.0, -6.0, -5.5], size: [0.0, 6.0, 11.0], inflate: 0.0, mirror: true },
                        ],
                        children: &[],
                    },
                    AmPartSpec {
                        name: "neck",
                        pivot: [0.0, -2.0, -8.0],
                        rot: [0.0, 0.0, 0.0],
                        boxes: &[
                            AmBox { u: 52.0, v: 18.0, pos: [-1.5, -4.0, -3.0], size: [3.0, 6.0, 5.0], inflate: 0.0, mirror: false },
                        ],
                        children: &[
                            AmPartSpec {
                                name: "head",
                                pivot: [0.0, -4.0, -1.0],
                                rot: [0.0, 0.0, 0.0],
                                boxes: &[
                                    AmBox { u: 44.0, v: 62.0, pos: [-2.0, -4.0, -2.0], size: [4.0, 4.0, 5.0], inflate: 0.0, mirror: false },
                                    AmBox { u: 5.0, v: 29.0, pos: [-2.0, -4.0, -9.0], size: [4.0, 3.0, 7.0], inflate: 0.0, mirror: false },
                                    AmBox { u: 17.0, v: 50.0, pos: [-1.0, -6.0, 0.0], size: [2.0, 6.0, 6.0], inflate: 0.0, mirror: false },
                                    AmBox { u: 47.0, v: 39.0, pos: [-2.0, -1.0, -9.0], size: [4.0, 2.0, 7.0], inflate: 0.0, mirror: false },
                                ],
                                children: &[
                                    AmPartSpec {
                                        name: "horn",
                                        pivot: [0.0, -3.0, -3.0],
                                        rot: [-0.3927, 0.0, 0.0],
                                        boxes: &[
                                            AmBox { u: 47.0, v: 6.0, pos: [-1.0, -2.0, -8.0], size: [2.0, 2.0, 9.0], inflate: 0.0, mirror: false },
                                        ],
                                        children: &[],
                                    },
                                    AmPartSpec {
                                        name: "jaw",
                                        pivot: [0.0, -1.0, -2.0],
                                        rot: [0.0, 0.0, 0.0],
                                        boxes: &[
                                            AmBox { u: 40.0, v: 79.0, pos: [-1.5, 0.0, -7.0], size: [3.0, 1.0, 7.0], inflate: 0.0, mirror: false },
                                        ],
                                        children: &[],
                                    },
                                ],
                            },
                        ],
                    },
                    AmPartSpec {
                        name: "armleft",
                        pivot: [3.0, 2.0, -7.5],
                        rot: [0.0, 0.0, 0.0],
                        boxes: &[
                            AmBox { u: 0.0, v: 53.0, pos: [-1.0, -1.0, -1.5], size: [2.0, 10.0, 3.0], inflate: 0.0, mirror: false },
                            AmBox { u: 0.0, v: 24.0, pos: [-3.0, 7.0, -1.5], size: [2.0, 2.0, 2.0], inflate: 0.0, mirror: false },
                        ],
                        children: &[],
                    },
                    AmPartSpec {
                        name: "armright",
                        pivot: [-3.0, 2.0, -7.5],
                        rot: [0.0, 0.0, 0.0],
                        boxes: &[
                            AmBox { u: 0.0, v: 53.0, pos: [-1.0, -1.0, -1.5], size: [2.0, 10.0, 3.0], inflate: 0.0, mirror: true },
                            AmBox { u: 0.0, v: 24.0, pos: [1.0, 7.0, -1.5], size: [2.0, 2.0, 2.0], inflate: 0.0, mirror: true },
                        ],
                        children: &[],
                    },
                    AmPartSpec {
                        name: "legleft",
                        pivot: [1.5, 2.0, 3.9],
                        rot: [0.0, 0.0, 0.0],
                        boxes: &[
                            AmBox { u: 0.0, v: 0.0, pos: [-1.0, -2.0, -2.0], size: [3.0, 11.0, 4.0], inflate: 0.0, mirror: false },
                        ],
                        children: &[],
                    },
                    AmPartSpec {
                        name: "legright",
                        pivot: [-1.5, 2.0, 3.9],
                        rot: [0.0, 0.0, 0.0],
                        boxes: &[
                            AmBox { u: 0.0, v: 0.0, pos: [-2.0, -2.0, -2.0], size: [3.0, 11.0, 4.0], inflate: 0.0, mirror: true },
                        ],
                        children: &[],
                    },
                ],
            },
        ],
    },
];

static MODEL_GAZELLE_TEX: [f32; 2] = [64.0, 64.0];
static MODEL_GAZELLE: &[AmPartSpec] = &[
    AmPartSpec {
        name: "body",
        pivot: [0.0, 20.8, 0.0],
        rot: [0.0, 0.0, 0.0],
        boxes: &[
            AmBox { u: 0.0, v: 0.0, pos: [-4.0, -16.8, -9.0], size: [8.0, 8.0, 18.0], inflate: 0.0, mirror: false },
        ],
        children: &[
            AmPartSpec {
                name: "neck",
                pivot: [0.0, -14.8, -8.0],
                rot: [0.2618, 0.0, 0.0],
                boxes: &[
                    AmBox { u: 0.0, v: 0.0, pos: [-2.0, -7.0, -2.0], size: [4.0, 9.0, 4.0], inflate: 0.0, mirror: false },
                ],
                children: &[
                    AmPartSpec {
                        name: "head",
                        pivot: [0.0, -7.0, 0.0],
                        rot: [-0.2618, 0.0, 0.0],
                        boxes: &[
                            AmBox { u: 0.0, v: 27.0, pos: [-2.5, -4.0, -3.0], size: [5.0, 5.0, 5.0], inflate: 0.0, mirror: false },
                        ],
                        children: &[
                            AmPartSpec {
                                name: "earL",
                                pivot: [1.5, -3.3, 0.5],
                                rot: [-0.2618, -0.5236, 0.6109],
                                boxes: &[
                                    AmBox { u: 0.0, v: 38.0, pos: [-0.5, -3.7, -0.5], size: [2.0, 4.0, 1.0], inflate: 0.0, mirror: false },
                                ],
                                children: &[],
                            },
                            AmPartSpec {
                                name: "earR",
                                pivot: [-1.5, -3.3, 0.5],
                                rot: [-0.2618, 0.5236, -0.6109],
                                boxes: &[
                                    AmBox { u: 0.0, v: 38.0, pos: [-1.5, -3.7, -0.5], size: [2.0, 4.0, 1.0], inflate: 0.0, mirror: true },
                                ],
                                children: &[],
                            },
                            AmPartSpec {
                                name: "snout",
                                pivot: [0.0, -0.5, -2.9],
                                rot: [0.0, 0.0, 0.0],
                                boxes: &[
                                    AmBox { u: 34.0, v: 27.0, pos: [-1.5, -1.5, -3.1], size: [3.0, 3.0, 3.0], inflate: 0.0, mirror: false },
                                ],
                                children: &[],
                            },
                            AmPartSpec {
                                name: "hornL",
                                pivot: [1.3, -3.4, -1.9],
                                rot: [-0.2618, 0.0, 0.2618],
                                boxes: &[
                                    AmBox { u: 35.0, v: 0.0, pos: [-1.0, -9.0, -1.0], size: [2.0, 9.0, 2.0], inflate: 0.0, mirror: false },
                                ],
                                children: &[],
                            },
                            AmPartSpec {
                                name: "hornR",
                                pivot: [-1.3, -3.4, -1.9],
                                rot: [-0.2618, 0.0, -0.2618],
                                boxes: &[
                                    AmBox { u: 35.0, v: 0.0, pos: [-1.0, -9.0, -1.0], size: [2.0, 9.0, 2.0], inflate: 0.0, mirror: true },
                                ],
                                children: &[],
                            },
                        ],
                    },
                ],
            },
            AmPartSpec {
                name: "tail",
                pivot: [0.0, -13.8, 9.0],
                rot: [0.3491, 0.0, 0.0],
                boxes: &[
                    AmBox { u: 35.0, v: 12.0, pos: [-2.0, 0.0, 0.0], size: [4.0, 5.0, 0.0], inflate: 0.0, mirror: false },
                ],
                children: &[],
            },
            AmPartSpec {
                name: "frontlegR",
                pivot: [2.5, -6.8, -6.5],
                rot: [0.0, 0.0, 0.0],
                boxes: &[
                    AmBox { u: 34.0, v: 34.0, pos: [-6.5, -2.0, -1.5], size: [3.0, 12.0, 3.0], inflate: 0.0, mirror: true },
                ],
                children: &[],
            },
            AmPartSpec {
                name: "frontlegL",
                pivot: [2.5, -6.8, -6.5],
                rot: [0.0, 0.0, 0.0],
                boxes: &[
                    AmBox { u: 34.0, v: 34.0, pos: [-1.5, -2.0, -1.5], size: [3.0, 12.0, 3.0], inflate: 0.0, mirror: false },
                ],
                children: &[],
            },
            AmPartSpec {
                name: "backlegL",
                pivot: [2.5, -7.8, 7.5],
                rot: [0.0, 0.0, 0.0],
                boxes: &[
                    AmBox { u: 21.0, v: 27.0, pos: [-1.5, -1.0, -1.5], size: [3.0, 12.0, 3.0], inflate: 0.0, mirror: false },
                ],
                children: &[],
            },
            AmPartSpec {
                name: "backlegR",
                pivot: [-2.5, -7.8, 7.5],
                rot: [0.0, 0.0, 0.0],
                boxes: &[
                    AmBox { u: 21.0, v: 27.0, pos: [-1.5, -1.0, -1.5], size: [3.0, 12.0, 3.0], inflate: 0.0, mirror: true },
                ],
                children: &[],
            },
        ],
    },
];

static MODEL_GELADA_MONKEY_TEX: [f32; 2] = [128.0, 128.0];
static MODEL_GELADA_MONKEY: &[AmPartSpec] = &[
    AmPartSpec {
        name: "root",
        pivot: [0.0, 24.0, 0.0],
        rot: [0.0, 0.0, 0.0],
        boxes: &[],
        children: &[
            AmPartSpec {
                name: "body",
                pivot: [0.0, -11.0, 4.0],
                rot: [0.0, 0.0, 0.0],
                boxes: &[
                    AmBox { u: 30.0, v: 36.0, pos: [-3.5, -3.0, -5.0], size: [7.0, 7.0, 9.0], inflate: 0.0, mirror: false },
                ],
                children: &[
                    AmPartSpec {
                        name: "tail",
                        pivot: [0.0, -1.5, 3.0],
                        rot: [0.5672, 0.0, 0.0],
                        boxes: &[
                            AmBox { u: 0.0, v: 0.0, pos: [-1.5, -1.5, 0.0], size: [3.0, 3.0, 20.0], inflate: 0.0, mirror: false },
                        ],
                        children: &[],
                    },
                    AmPartSpec {
                        name: "torso",
                        pivot: [0.0, 0.0, -4.0],
                        rot: [0.0, 0.0, 0.0],
                        boxes: &[
                            AmBox { u: 0.0, v: 24.0, pos: [-4.5, -5.0, -9.0], size: [9.0, 10.0, 10.0], inflate: 0.0, mirror: false },
                            AmBox { u: 27.0, v: 0.0, pos: [-4.5, 5.0, -9.0], size: [9.0, 3.0, 10.0], inflate: 0.0, mirror: false },
                        ],
                        children: &[
                            AmPartSpec {
                                name: "neck",
                                pivot: [0.0, -0.9, -8.6],
                                rot: [0.0, 0.0, 0.0],
                                boxes: &[
                                    AmBox { u: 39.0, v: 24.0, pos: [-5.0, -5.0, -3.0], size: [10.0, 7.0, 4.0], inflate: 0.0, mirror: false },
                                    AmBox { u: 50.0, v: 67.0, pos: [-8.0, -5.0, -2.0], size: [16.0, 11.0, 0.0], inflate: 0.0, mirror: false },
                                    AmBox { u: 25.0, v: 60.0, pos: [-4.0, -5.0, -2.4], size: [8.0, 7.0, 3.0], inflate: 0.0, mirror: false },
                                ],
                                children: &[
                                    AmPartSpec {
                                        name: "head",
                                        pivot: [0.0, -1.0, -2.0],
                                        rot: [0.0, 0.0, 0.0],
                                        boxes: &[
                                            AmBox { u: 0.0, v: 0.0, pos: [-2.5, -2.0, -2.0], size: [5.0, 4.0, 3.0], inflate: 0.0, mirror: false },
                                        ],
                                        children: &[
                                            AmPartSpec {
                                                name: "mouth",
                                                pivot: [0.0, 1.0, -1.0],
                                                rot: [-1.0908, 0.0, 0.0],
                                                boxes: &[
                                                    AmBox { u: 0.0, v: 8.0, pos: [-1.5, -1.5, -1.2], size: [3.0, 6.0, 4.0], inflate: 0.0, mirror: false },
                                                ],
                                                children: &[],
                                            },
                                        ],
                                    },
                                ],
                            },
                            AmPartSpec {
                                name: "left_arm",
                                pivot: [2.0, 3.0, -7.0],
                                rot: [0.0, 0.0, 0.0],
                                boxes: &[
                                    AmBox { u: 11.0, v: 45.0, pos: [-1.0, 0.0, -1.0], size: [2.0, 8.0, 2.0], inflate: 0.0, mirror: false },
                                ],
                                children: &[],
                            },
                            AmPartSpec {
                                name: "right_arm",
                                pivot: [-2.0, 3.0, -7.0],
                                rot: [0.0, 0.0, 0.0],
                                boxes: &[
                                    AmBox { u: 11.0, v: 45.0, pos: [-1.0, 0.0, -1.0], size: [2.0, 8.0, 2.0], inflate: 0.0, mirror: true },
                                ],
                                children: &[],
                            },
                        ],
                    },
                    AmPartSpec {
                        name: "left_leg",
                        pivot: [2.3, 5.0, 2.0],
                        rot: [0.0, 0.0, 0.0],
                        boxes: &[
                            AmBox { u: 0.0, v: 45.0, pos: [-1.0, -1.0, -1.0], size: [2.0, 7.0, 3.0], inflate: 0.0, mirror: false },
                        ],
                        children: &[],
                    },
                    AmPartSpec {
                        name: "right_leg",
                        pivot: [-2.3, 5.0, 2.0],
                        rot: [0.0, 0.0, 0.0],
                        boxes: &[
                            AmBox { u: 0.0, v: 45.0, pos: [-1.0, -1.0, -1.0], size: [2.0, 7.0, 3.0], inflate: 0.0, mirror: true },
                        ],
                        children: &[],
                    },
                ],
            },
        ],
    },
];

static MODEL_GORILLA_TEX: [f32; 2] = [128.0, 128.0];
static MODEL_GORILLA: &[AmPartSpec] = &[
    AmPartSpec {
        name: "root",
        pivot: [0.0, 24.0, 0.0],
        rot: [0.0, 0.0, 0.0],
        boxes: &[],
        children: &[
            AmPartSpec {
                name: "body",
                pivot: [0.0, -14.0, 3.0],
                rot: [0.0, 0.0, 0.0],
                boxes: &[
                    AmBox { u: 0.0, v: 23.0, pos: [-4.5, -4.0, -3.0], size: [9.0, 9.0, 7.0], inflate: 0.0, mirror: false },
                ],
                children: &[
                    AmPartSpec {
                        name: "chest",
                        pivot: [0.0, 4.0, -3.0],
                        rot: [0.0, 0.0, 0.0],
                        boxes: &[
                            AmBox { u: 0.0, v: 0.0, pos: [-6.5, -8.0, -11.0], size: [13.0, 11.0, 11.0], inflate: 0.0, mirror: false },
                        ],
                        children: &[
                            AmPartSpec {
                                name: "head",
                                pivot: [0.0, -8.0, -11.0],
                                rot: [0.0, 0.0, 0.0],
                                boxes: &[
                                    AmBox { u: 22.0, v: 48.0, pos: [-3.0, -5.0, -4.0], size: [6.0, 7.0, 7.0], inflate: 0.0, mirror: false },
                                    AmBox { u: 38.0, v: 0.0, pos: [-3.0, -6.0, -4.0], size: [6.0, 1.0, 7.0], inflate: 0.0, mirror: false },
                                    AmBox { u: 0.0, v: 40.0, pos: [-3.0, -8.0, -5.0], size: [6.0, 4.0, 8.0], inflate: 0.0, mirror: false },
                                ],
                                children: &[
                                    AmPartSpec {
                                        name: "foreheadDK_r1",
                                        pivot: [0.0, -6.0, -2.0],
                                        rot: [0.0, 0.2182, 0.0],
                                        boxes: &[
                                            AmBox { u: 0.0, v: 56.0, pos: [0.0, -6.0, -4.0], size: [0.0, 6.0, 10.0], inflate: 0.0, mirror: false },
                                        ],
                                        children: &[],
                                    },
                                    AmPartSpec {
                                        name: "mouth",
                                        pivot: [0.0, 0.0, -1.0],
                                        rot: [0.0, 0.0, 0.0],
                                        boxes: &[
                                            AmBox { u: 49.0, v: 9.0, pos: [-2.0, -2.0, -5.0], size: [4.0, 5.0, 4.0], inflate: 0.0, mirror: false },
                                        ],
                                        children: &[],
                                    },
                                ],
                            },
                            AmPartSpec {
                                name: "leftArm",
                                pivot: [6.0, -6.5, -9.5],
                                rot: [0.0, 0.0, 0.0],
                                boxes: &[
                                    AmBox { u: 33.0, v: 23.0, pos: [-3.0, -2.5, -2.5], size: [6.0, 19.0, 5.0], inflate: 0.0, mirror: false },
                                ],
                                children: &[],
                            },
                            AmPartSpec {
                                name: "rightArm",
                                pivot: [-6.0, -6.5, -9.5],
                                rot: [0.0, 0.0, 0.0],
                                boxes: &[
                                    AmBox { u: 33.0, v: 23.0, pos: [-3.0, -2.5, -2.5], size: [6.0, 19.0, 5.0], inflate: 0.0, mirror: true },
                                ],
                                children: &[],
                            },
                        ],
                    },
                    AmPartSpec {
                        name: "leftLeg",
                        pivot: [3.0, 4.5, 2.5],
                        rot: [0.0, 0.0, 0.0],
                        boxes: &[
                            AmBox { u: 49.0, v: 48.0, pos: [-2.5, 0.5, -2.5], size: [5.0, 9.0, 5.0], inflate: 0.0, mirror: false },
                        ],
                        children: &[],
                    },
                    AmPartSpec {
                        name: "rightLeg",
                        pivot: [-3.0, 4.5, 2.5],
                        rot: [0.0, 0.0, 0.0],
                        boxes: &[
                            AmBox { u: 49.0, v: 48.0, pos: [-2.5, 0.5, -2.5], size: [5.0, 9.0, 5.0], inflate: 0.0, mirror: true },
                        ],
                        children: &[],
                    },
                ],
            },
        ],
    },
];

static MODEL_GUSTER_TEX: [f32; 2] = [128.0, 128.0];
static MODEL_GUSTER: &[AmPartSpec] = &[
    AmPartSpec {
        name: "root",
        pivot: [0.0, 24.0, 0.0],
        rot: [0.0, 0.0, 0.0],
        boxes: &[],
        children: &[
            AmPartSpec {
                name: "tornado",
                pivot: [0.0, -4.0, 0.0],
                rot: [0.0, 0.0, 0.0],
                boxes: &[
                    AmBox { u: 65.0, v: 72.0, pos: [-4.0, -4.0, -4.0], size: [8.0, 8.0, 8.0], inflate: 0.0, mirror: false },
                ],
                children: &[
                    AmPartSpec {
                        name: "tornado2",
                        pivot: [0.0, -8.0, 0.0],
                        rot: [0.0, 0.0, 0.0],
                        boxes: &[
                            AmBox { u: 0.0, v: 72.0, pos: [-8.0, -4.0, -8.0], size: [16.0, 8.0, 16.0], inflate: 0.0, mirror: false },
                        ],
                        children: &[
                            AmPartSpec {
                                name: "tornadomid",
                                pivot: [0.0, 6.0, 0.0],
                                rot: [0.0, 0.0, 0.0],
                                boxes: &[
                                    AmBox { u: 16.0, v: 96.0, pos: [-14.0, -4.0, -14.0], size: [28.0, 4.0, 28.0], inflate: 0.0, mirror: false },
                                ],
                                children: &[],
                            },
                            AmPartSpec {
                                name: "tornado3",
                                pivot: [0.0, -8.0, 0.0],
                                rot: [0.0, 0.0, 0.0],
                                boxes: &[
                                    AmBox { u: 0.0, v: 39.0, pos: [-12.0, -4.0, -12.0], size: [24.0, 8.0, 24.0], inflate: 0.0, mirror: false },
                                ],
                                children: &[
                                    AmPartSpec {
                                        name: "tornado4",
                                        pivot: [0.0, -8.0, 0.0],
                                        rot: [0.0, 0.0, 0.0],
                                        boxes: &[
                                            AmBox { u: 0.0, v: 0.0, pos: [-15.0, -4.0, -15.0], size: [30.0, 8.0, 30.0], inflate: 0.0, mirror: false },
                                        ],
                                        children: &[],
                                    },
                                ],
                            },
                        ],
                    },
                ],
            },
            AmPartSpec {
                name: "eyes",
                pivot: [0.0, -18.0, -15.0],
                rot: [0.0, 0.0, 0.0],
                boxes: &[],
                children: &[
                    AmPartSpec {
                        name: "eye_left",
                        pivot: [4.0, 0.0, 0.0],
                        rot: [0.0, 0.0, 0.0],
                        boxes: &[
                            AmBox { u: 8.0, v: 13.0, pos: [-3.0, -4.0, 0.0], size: [6.0, 8.0, 0.0], inflate: 0.0, mirror: false },
                        ],
                        children: &[],
                    },
                    AmPartSpec {
                        name: "eye_right",
                        pivot: [-4.0, 0.0, 0.0],
                        rot: [0.0, 0.0, 0.0],
                        boxes: &[
                            AmBox { u: 8.0, v: 13.0, pos: [-3.0, -4.0, 0.0], size: [6.0, 8.0, 0.0], inflate: 0.0, mirror: true },
                        ],
                        children: &[],
                    },
                ],
            },
        ],
    },
];

static MODEL_KANGAROO_TEX: [f32; 2] = [128.0, 128.0];
static MODEL_KANGAROO: &[AmPartSpec] = &[
    AmPartSpec {
        name: "root",
        pivot: [0.0, 24.0, 0.0],
        rot: [0.0, 0.0, 0.0],
        boxes: &[],
        children: &[
            AmPartSpec {
                name: "body",
                pivot: [0.0, -15.0, 4.0],
                rot: [0.0, 0.0, 0.0],
                boxes: &[
                    AmBox { u: 0.0, v: 0.0, pos: [-5.0, -6.0, -6.0], size: [10.0, 11.0, 13.0], inflate: 0.0, mirror: false },
                ],
                children: &[
                    AmPartSpec {
                        name: "pouch",
                        pivot: [0.0, 2.7, -2.2],
                        rot: [0.0, 0.0, 0.0],
                        boxes: &[
                            AmBox { u: 64.0, v: 6.0, pos: [-3.5, -2.5, -4.0], size: [7.0, 5.0, 8.0], inflate: -0.1, mirror: false },
                        ],
                        children: &[],
                    },
                    AmPartSpec {
                        name: "tail1",
                        pivot: [0.0, -5.0, 7.0],
                        rot: [-0.1745, 0.0, 0.0],
                        boxes: &[
                            AmBox { u: 0.0, v: 25.0, pos: [-2.5, 0.0, 0.0], size: [5.0, 6.0, 15.0], inflate: 0.0, mirror: false },
                        ],
                        children: &[
                            AmPartSpec {
                                name: "tail2",
                                pivot: [0.0, 4.0, 15.0],
                                rot: [0.0, 0.0, 0.0],
                                boxes: &[
                                    AmBox { u: 26.0, v: 32.0, pos: [-1.5, -3.0, 0.0], size: [3.0, 4.0, 15.0], inflate: 0.0, mirror: false },
                                ],
                                children: &[],
                            },
                        ],
                    },
                    AmPartSpec {
                        name: "leg_left",
                        pivot: [4.25, 0.75, -0.5],
                        rot: [0.0, 0.0, 0.0],
                        boxes: &[
                            AmBox { u: 48.0, v: 28.0, pos: [-1.25, -3.75, -3.5], size: [3.0, 7.0, 8.0], inflate: 0.0, mirror: false },
                        ],
                        children: &[
                            AmPartSpec {
                                name: "knee_left",
                                pivot: [0.25, 3.25, -3.5],
                                rot: [0.0, 0.0, 0.0],
                                boxes: &[
                                    AmBox { u: 0.0, v: 0.0, pos: [-1.0, 0.0, 0.0], size: [2.0, 9.0, 3.0], inflate: 0.0, mirror: false },
                                ],
                                children: &[
                                    AmPartSpec {
                                        name: "foot_left",
                                        pivot: [0.0, 9.0, 1.0],
                                        rot: [0.0, 0.0, 0.0],
                                        boxes: &[
                                            AmBox { u: 35.0, v: 13.0, pos: [-1.5, 0.0, -10.0], size: [3.0, 2.0, 12.0], inflate: 0.0, mirror: false },
                                        ],
                                        children: &[],
                                    },
                                ],
                            },
                        ],
                    },
                    AmPartSpec {
                        name: "leg_right",
                        pivot: [-4.25, 0.75, -0.5],
                        rot: [0.0, 0.0, 0.0],
                        boxes: &[
                            AmBox { u: 48.0, v: 28.0, pos: [-1.75, -3.75, -3.5], size: [3.0, 7.0, 8.0], inflate: 0.0, mirror: true },
                        ],
                        children: &[
                            AmPartSpec {
                                name: "knee_right",
                                pivot: [-0.25, 3.25, -3.5],
                                rot: [0.0, 0.0, 0.0],
                                boxes: &[
                                    AmBox { u: 0.0, v: 0.0, pos: [-1.0, 0.0, 0.0], size: [2.0, 9.0, 3.0], inflate: 0.0, mirror: true },
                                ],
                                children: &[
                                    AmPartSpec {
                                        name: "foot_right",
                                        pivot: [0.0, 9.0, 1.0],
                                        rot: [0.0, 0.0, 0.0],
                                        boxes: &[
                                            AmBox { u: 35.0, v: 13.0, pos: [-1.5, 0.0, -10.0], size: [3.0, 2.0, 12.0], inflate: 0.0, mirror: true },
                                        ],
                                        children: &[],
                                    },
                                ],
                            },
                        ],
                    },
                    AmPartSpec {
                        name: "chest",
                        pivot: [0.0, -6.0, -6.0],
                        rot: [0.1745, 0.0, 0.0],
                        boxes: &[
                            AmBox { u: 0.0, v: 47.0, pos: [-4.0, 0.0, -9.0], size: [8.0, 9.0, 9.0], inflate: 0.0, mirror: false },
                        ],
                        children: &[
                            AmPartSpec {
                                name: "arm_left",
                                pivot: [4.0, 6.0, -6.0],
                                rot: [0.0, 0.0, 0.0],
                                boxes: &[
                                    AmBox { u: 71.0, v: 49.0, pos: [-1.0, -1.0, -2.0], size: [2.0, 12.0, 3.0], inflate: 0.0, mirror: false },
                                ],
                                children: &[],
                            },
                            AmPartSpec {
                                name: "arm_right",
                                pivot: [-4.0, 6.0, -6.0],
                                rot: [0.0, 0.0, 0.0],
                                boxes: &[
                                    AmBox { u: 71.0, v: 49.0, pos: [-1.0, -1.0, -2.0], size: [2.0, 12.0, 3.0], inflate: 0.0, mirror: true },
                                ],
                                children: &[],
                            },
                            AmPartSpec {
                                name: "neck",
                                pivot: [0.0, 2.0, -8.0],
                                rot: [0.0, 0.0, 0.0],
                                boxes: &[
                                    AmBox { u: 35.0, v: 52.0, pos: [-2.0, -6.0, -3.0], size: [4.0, 11.0, 5.0], inflate: 0.0, mirror: false },
                                ],
                                children: &[
                                    AmPartSpec {
                                        name: "head",
                                        pivot: [0.0, -6.0, -0.5],
                                        rot: [0.0, 0.0, 0.0],
                                        boxes: &[
                                            AmBox { u: 34.0, v: 0.0, pos: [-2.5, -4.0, -3.5], size: [5.0, 4.0, 6.0], inflate: 0.0, mirror: false },
                                        ],
                                        children: &[
                                            AmPartSpec {
                                                name: "ear_left",
                                                pivot: [0.4, -4.0, 1.5],
                                                rot: [-0.1745, -0.3491, 0.4363],
                                                boxes: &[
                                                    AmBox { u: 0.0, v: 47.0, pos: [0.0, -6.0, -1.0], size: [3.0, 6.0, 1.0], inflate: 0.0, mirror: false },
                                                ],
                                                children: &[],
                                            },
                                            AmPartSpec {
                                                name: "ear_right",
                                                pivot: [-0.4, -4.0, 1.5],
                                                rot: [-0.1745, 0.3491, -0.4363],
                                                boxes: &[
                                                    AmBox { u: 0.0, v: 47.0, pos: [-3.0, -6.0, -1.0], size: [3.0, 6.0, 1.0], inflate: 0.0, mirror: true },
                                                ],
                                                children: &[],
                                            },
                                            AmPartSpec {
                                                name: "snout",
                                                pivot: [0.0, -1.5, -3.5],
                                                rot: [0.0, 0.0, 0.0],
                                                boxes: &[
                                                    AmBox { u: 0.0, v: 25.0, pos: [-1.5, -1.5, -4.0], size: [3.0, 3.0, 4.0], inflate: 0.0, mirror: false },
                                                ],
                                                children: &[],
                                            },
                                        ],
                                    },
                                ],
                            },
                        ],
                    },
                ],
            },
        ],
    },
];

static MODEL_MOOSE_TEX: [f32; 2] = [128.0, 128.0];
static MODEL_MOOSE: &[AmPartSpec] = &[
    AmPartSpec {
        name: "root",
        pivot: [0.0, 24.0, 0.0],
        rot: [0.0, 0.0, 0.0],
        boxes: &[],
        children: &[
            AmPartSpec {
                name: "body",
                pivot: [0.0, -28.0, 0.0],
                rot: [0.0, 0.0, 0.0],
                boxes: &[
                    AmBox { u: 37.0, v: 80.0, pos: [-6.0, -8.0, -4.0], size: [12.0, 15.0, 20.0], inflate: 0.0, mirror: false },
                ],
                children: &[
                    AmPartSpec {
                        name: "left_arm",
                        pivot: [4.7, 6.0, -13.0],
                        rot: [0.0, 0.0, 0.0],
                        boxes: &[
                            AmBox { u: 19.0, v: 58.0, pos: [-2.0, 1.0, -2.0], size: [4.0, 21.0, 4.0], inflate: 0.0, mirror: false },
                        ],
                        children: &[],
                    },
                    AmPartSpec {
                        name: "right_arm",
                        pivot: [-4.7, 6.0, -13.0],
                        rot: [0.0, 0.0, 0.0],
                        boxes: &[
                            AmBox { u: 19.0, v: 58.0, pos: [-2.0, 1.0, -2.0], size: [4.0, 21.0, 4.0], inflate: 0.0, mirror: true },
                        ],
                        children: &[],
                    },
                    AmPartSpec {
                        name: "left_leg",
                        pivot: [3.7, 6.0, 14.0],
                        rot: [0.0, 0.0, 0.0],
                        boxes: &[
                            AmBox { u: 0.0, v: 58.0, pos: [-2.0, 1.0, -3.0], size: [4.0, 21.0, 5.0], inflate: 0.0, mirror: false },
                        ],
                        children: &[],
                    },
                    AmPartSpec {
                        name: "right_leg",
                        pivot: [-3.7, 6.0, 14.0],
                        rot: [0.0, 0.0, 0.0],
                        boxes: &[
                            AmBox { u: 0.0, v: 58.0, pos: [-2.0, 1.0, -3.0], size: [4.0, 21.0, 5.0], inflate: 0.0, mirror: true },
                        ],
                        children: &[],
                    },
                    AmPartSpec {
                        name: "upper_body",
                        pivot: [0.0, -1.0, -4.0],
                        rot: [0.0, 0.0, 0.0],
                        boxes: &[
                            AmBox { u: 52.0, v: 45.0, pos: [-7.0, -10.0, -13.0], size: [14.0, 18.0, 13.0], inflate: 0.0, mirror: false },
                        ],
                        children: &[
                            AmPartSpec {
                                name: "neck",
                                pivot: [0.0, -6.0, -14.0],
                                rot: [0.0, 0.0, 0.0],
                                boxes: &[
                                    AmBox { u: 45.0, v: 0.0, pos: [-4.0, -3.0, -6.0], size: [8.0, 9.0, 7.0], inflate: 0.0, mirror: false },
                                ],
                                children: &[
                                    AmPartSpec {
                                        name: "head",
                                        pivot: [0.0, 0.0, -7.0],
                                        rot: [0.0, 0.0, 0.0],
                                        boxes: &[
                                            AmBox { u: 51.0, v: 18.0, pos: [-3.0, -3.0, -15.0], size: [6.0, 7.0, 16.0], inflate: 0.0, mirror: false },
                                            AmBox { u: 0.0, v: 34.0, pos: [3.0, -12.0, -7.0], size: [18.0, 9.0, 14.0], inflate: 0.0, mirror: false },
                                            AmBox { u: 0.0, v: 34.0, pos: [-21.0, -12.0, -7.0], size: [18.0, 9.0, 14.0], inflate: 0.0, mirror: true },
                                        ],
                                        children: &[
                                            AmPartSpec {
                                                name: "left_ear",
                                                pivot: [1.3, -3.0, 0.5],
                                                rot: [-0.3054, -0.2618, 0.3927],
                                                boxes: &[
                                                    AmBox { u: 11.0, v: 0.0, pos: [-0.3, -4.0, -0.5], size: [2.0, 4.0, 1.0], inflate: 0.0, mirror: false },
                                                ],
                                                children: &[],
                                            },
                                            AmPartSpec {
                                                name: "right_ear",
                                                pivot: [-1.3, -3.0, 0.5],
                                                rot: [-0.3054, 0.2618, -0.3927],
                                                boxes: &[
                                                    AmBox { u: 11.0, v: 0.0, pos: [-1.7, -4.0, -0.5], size: [2.0, 4.0, 1.0], inflate: 0.0, mirror: true },
                                                ],
                                                children: &[],
                                            },
                                            AmPartSpec {
                                                name: "beard",
                                                pivot: [0.0, 4.0, 0.0],
                                                rot: [0.0, 0.0, 0.0],
                                                boxes: &[
                                                    AmBox { u: 0.0, v: 0.0, pos: [0.0, 0.0, -4.0], size: [0.0, 6.0, 5.0], inflate: 0.0, mirror: false },
                                                ],
                                                children: &[],
                                            },
                                        ],
                                    },
                                ],
                            },
                        ],
                    },
                ],
            },
        ],
    },
];

static MODEL_ORCA_TEX: [f32; 2] = [256.0, 256.0];
static MODEL_ORCA: &[AmPartSpec] = &[
    AmPartSpec {
        name: "root",
        pivot: [0.0, 24.0, 0.0],
        rot: [0.0, 0.0, 0.0],
        boxes: &[],
        children: &[
            AmPartSpec {
                name: "body",
                pivot: [0.0, -1.3333, -0.0833],
                rot: [0.0, 0.0, 0.0],
                boxes: &[
                    AmBox { u: 0.0, v: 0.0, pos: [-9.0, -14.6667, -16.9167], size: [18.0, 16.0, 33.0], inflate: 0.0, mirror: false },
                ],
                children: &[
                    AmPartSpec {
                        name: "fintop",
                        pivot: [0.0, -14.6667, -2.4167],
                        rot: [-0.2182, 0.0, 0.0],
                        boxes: &[
                            AmBox { u: 0.0, v: 0.0, pos: [-1.0, -16.0, -1.5], size: [2.0, 18.0, 8.0], inflate: 0.0, mirror: false },
                        ],
                        children: &[],
                    },
                    AmPartSpec {
                        name: "fin_left",
                        pivot: [8.5, -0.1667, -8.9167],
                        rot: [-0.6109, 1.2217, 0.0],
                        boxes: &[
                            AmBox { u: 0.0, v: 92.0, pos: [-7.5, -1.5, -3.0], size: [12.0, 2.0, 17.0], inflate: 0.0, mirror: false },
                        ],
                        children: &[],
                    },
                    AmPartSpec {
                        name: "fin_right",
                        pivot: [-8.5, -0.1667, -8.9167],
                        rot: [-0.6109, -1.2217, 0.0],
                        boxes: &[
                            AmBox { u: 0.0, v: 92.0, pos: [-4.5, -1.5, -3.0], size: [12.0, 2.0, 17.0], inflate: 0.0, mirror: true },
                        ],
                        children: &[],
                    },
                    AmPartSpec {
                        name: "tail1",
                        pivot: [0.0, -5.9167, 15.5833],
                        rot: [0.0, 0.0, 0.0],
                        boxes: &[
                            AmBox { u: 70.0, v: 0.0, pos: [-7.0, -6.75, 0.5], size: [14.0, 13.0, 18.0], inflate: 0.0, mirror: false },
                        ],
                        children: &[
                            AmPartSpec {
                                name: "tail2",
                                pivot: [0.0, 0.25, 16.5],
                                rot: [0.0, 0.0, 0.0],
                                boxes: &[
                                    AmBox { u: 43.0, v: 97.0, pos: [-5.0, -4.0, 2.0], size: [10.0, 9.0, 16.0], inflate: 0.0, mirror: false },
                                ],
                                children: &[
                                    AmPartSpec {
                                        name: "tailend",
                                        pivot: [0.0, 0.5, 16.5],
                                        rot: [0.0, 0.0, 0.0],
                                        boxes: &[
                                            AmBox { u: 0.0, v: 50.0, pos: [-16.0, -1.0, -2.5], size: [32.0, 2.0, 13.0], inflate: 0.0, mirror: false },
                                        ],
                                        children: &[],
                                    },
                                ],
                            },
                        ],
                    },
                    AmPartSpec {
                        name: "head",
                        pivot: [0.0, -5.6667, -16.9167],
                        rot: [0.0, 0.0, 0.0],
                        boxes: &[
                            AmBox { u: 71.0, v: 71.0, pos: [-8.0, -8.0, -17.0], size: [16.0, 8.0, 17.0], inflate: 0.0, mirror: false },
                            AmBox { u: 96.0, v: 97.0, pos: [-7.0, 0.0, -15.0], size: [14.0, 1.0, 15.0], inflate: 0.0, mirror: false },
                        ],
                        children: &[
                            AmPartSpec {
                                name: "jaw",
                                pivot: [0.0, 1.0, 0.0],
                                rot: [0.0, 0.0, 0.0],
                                boxes: &[
                                    AmBox { u: 73.0, v: 50.0, pos: [-7.0, -2.0, -15.0], size: [14.0, 1.0, 18.0], inflate: 0.0, mirror: false },
                                    AmBox { u: 0.0, v: 66.0, pos: [-8.0, -1.0, -16.0], size: [16.0, 6.0, 19.0], inflate: 0.0, mirror: false },
                                ],
                                children: &[],
                            },
                        ],
                    },
                ],
            },
        ],
    },
];

static MODEL_POTOO_TEX: [f32; 2] = [64.0, 64.0];
static MODEL_POTOO: &[AmPartSpec] = &[
    AmPartSpec {
        name: "root",
        pivot: [0.0, 24.0, 0.0],
        rot: [0.0, 0.0, 0.0],
        boxes: &[],
        children: &[
            AmPartSpec {
                name: "body",
                pivot: [0.0, -5.0, 0.0],
                rot: [0.0, 0.0, 0.0],
                boxes: &[
                    AmBox { u: 0.0, v: 0.0, pos: [-3.5, -4.0, -3.0], size: [7.0, 8.0, 6.0], inflate: 0.0, mirror: false },
                ],
                children: &[
                    AmPartSpec {
                        name: "tail",
                        pivot: [0.0, 4.0, 2.0],
                        rot: [0.0, 0.0, 0.0],
                        boxes: &[
                            AmBox { u: 0.0, v: 26.0, pos: [-2.5, 0.0, -1.0], size: [5.0, 8.0, 2.0], inflate: 0.0, mirror: false },
                        ],
                        children: &[],
                    },
                    AmPartSpec {
                        name: "left_wing",
                        pivot: [3.5, -2.0, 0.0],
                        rot: [0.0, 0.0, 0.0],
                        boxes: &[
                            AmBox { u: 22.0, v: 21.0, pos: [0.0, -1.0, -2.0], size: [1.0, 8.0, 5.0], inflate: 0.0, mirror: false },
                        ],
                        children: &[],
                    },
                    AmPartSpec {
                        name: "right_wing",
                        pivot: [-3.5, -2.0, 0.0],
                        rot: [0.0, 0.0, 0.0],
                        boxes: &[
                            AmBox { u: 22.0, v: 21.0, pos: [-1.0, -1.0, -2.0], size: [1.0, 8.0, 5.0], inflate: 0.0, mirror: true },
                        ],
                        children: &[],
                    },
                    AmPartSpec {
                        name: "left_foot",
                        pivot: [2.5, 3.9, -2.0],
                        rot: [0.0, 0.0, 0.0],
                        boxes: &[
                            AmBox { u: 21.0, v: 0.0, pos: [-1.5, 0.0, -2.0], size: [3.0, 2.0, 3.0], inflate: 0.0, mirror: false },
                        ],
                        children: &[],
                    },
                    AmPartSpec {
                        name: "right_foot",
                        pivot: [-2.5, 3.9, -2.0],
                        rot: [0.0, 0.0, 0.0],
                        boxes: &[
                            AmBox { u: 21.0, v: 0.0, pos: [-1.5, 0.0, -2.0], size: [3.0, 2.0, 3.0], inflate: 0.0, mirror: true },
                        ],
                        children: &[],
                    },
                    AmPartSpec {
                        name: "head",
                        pivot: [0.0, -4.0, 3.0],
                        rot: [0.0, 0.0, 0.0],
                        boxes: &[
                            AmBox { u: 0.0, v: 15.0, pos: [-3.5, -4.0, -6.0], size: [7.0, 4.0, 6.0], inflate: 0.0, mirror: false },
                            AmBox { u: 21.0, v: 9.0, pos: [-3.5, -0.7, -6.0], size: [7.0, 0.0, 6.0], inflate: 0.0, mirror: false },
                            AmBox { u: 0.0, v: 0.0, pos: [-0.5, -1.0, -7.0], size: [1.0, 2.0, 1.0], inflate: 0.0, mirror: false },
                        ],
                        children: &[
                            AmPartSpec {
                                name: "left_eye",
                                pivot: [4.0, -2.4, -4.4],
                                rot: [0.0, 0.0, 0.0],
                                boxes: &[
                                    AmBox { u: 30.0, v: 16.0, pos: [-1.0, -1.5, -1.5], size: [2.0, 3.0, 3.0], inflate: 0.0, mirror: false },
                                ],
                                children: &[
                                    AmPartSpec {
                                        name: "left_pupil",
                                        pivot: [0.1, 0.0, 0.0],
                                        rot: [0.0, 0.0, 0.0],
                                        boxes: &[
                                            AmBox { u: 21.0, v: 16.0, pos: [-1.08, -0.5, -0.5], size: [2.0, 1.0, 1.0], inflate: 0.0, mirror: false },
                                        ],
                                        children: &[],
                                    },
                                ],
                            },
                            AmPartSpec {
                                name: "right_eye",
                                pivot: [-4.0, -2.4, -4.4],
                                rot: [0.0, 0.0, 0.0],
                                boxes: &[
                                    AmBox { u: 30.0, v: 16.0, pos: [-1.0, -1.5, -1.5], size: [2.0, 3.0, 3.0], inflate: 0.0, mirror: true },
                                ],
                                children: &[
                                    AmPartSpec {
                                        name: "right_pupil",
                                        pivot: [-0.1, 0.0, 0.0],
                                        rot: [0.0, 0.0, 0.0],
                                        boxes: &[
                                            AmBox { u: 21.0, v: 16.0, pos: [-0.92, -0.5, -0.5], size: [2.0, 1.0, 1.0], inflate: 0.0, mirror: true },
                                        ],
                                        children: &[],
                                    },
                                ],
                            },
                        ],
                    },
                ],
            },
        ],
    },
];

static MODEL_RHINOCEROS_TEX: [f32; 2] = [128.0, 128.0];
static MODEL_RHINOCEROS: &[AmPartSpec] = &[
    AmPartSpec {
        name: "root",
        pivot: [0.0, 24.0, 0.0],
        rot: [0.0, 0.0, 0.0],
        boxes: &[],
        children: &[
            AmPartSpec {
                name: "body",
                pivot: [0.0, -19.0, 4.0],
                rot: [0.0, 0.0, 0.0],
                boxes: &[
                    AmBox { u: 0.0, v: 44.0, pos: [-9.0, -10.0, -6.0], size: [18.0, 20.0, 21.0], inflate: 0.0, mirror: false },
                ],
                children: &[
                    AmPartSpec {
                        name: "leftLeg",
                        pivot: [6.0, 9.0, 12.0],
                        rot: [0.0, 0.0, 0.0],
                        boxes: &[
                            AmBox { u: 70.0, v: 77.0, pos: [-4.0, -1.0, -4.0], size: [8.0, 11.0, 9.0], inflate: 0.0, mirror: false },
                        ],
                        children: &[],
                    },
                    AmPartSpec {
                        name: "rightLeg",
                        pivot: [-6.0, 9.0, 12.0],
                        rot: [0.0, 0.0, 0.0],
                        boxes: &[
                            AmBox { u: 70.0, v: 77.0, pos: [-4.0, -1.0, -4.0], size: [8.0, 11.0, 9.0], inflate: 0.0, mirror: true },
                        ],
                        children: &[],
                    },
                    AmPartSpec {
                        name: "chest",
                        pivot: [0.0, -4.0, -10.0],
                        rot: [0.0, 0.0, 0.0],
                        boxes: &[
                            AmBox { u: 0.0, v: 0.0, pos: [-11.0, -10.0, -14.0], size: [22.0, 23.0, 20.0], inflate: 0.0, mirror: false },
                        ],
                        children: &[
                            AmPartSpec {
                                name: "head",
                                pivot: [0.0, 3.0, -14.0],
                                rot: [0.3927, 0.0, 0.0],
                                boxes: &[
                                    AmBox { u: 76.0, v: 35.0, pos: [-6.0, -6.0, -8.0], size: [12.0, 14.0, 9.0], inflate: 0.0, mirror: false },
                                    AmBox { u: 65.0, v: 0.0, pos: [-4.0, 0.0, -18.0], size: [8.0, 8.0, 10.0], inflate: 0.0, mirror: false },
                                ],
                                children: &[
                                    AmPartSpec {
                                        name: "horns",
                                        pivot: [0.0, 0.0, 0.0],
                                        rot: [0.0, 0.0, 0.0],
                                        boxes: &[
                                            AmBox { u: 0.0, v: 0.0, pos: [-2.0, -12.0, -18.0], size: [4.0, 12.0, 5.0], inflate: 0.0, mirror: false },
                                            AmBox { u: 0.0, v: 44.0, pos: [-2.0, -4.0, -13.0], size: [4.0, 4.0, 4.0], inflate: 0.0, mirror: false },
                                        ],
                                        children: &[],
                                    },
                                    AmPartSpec {
                                        name: "leftEar",
                                        pivot: [6.0, -5.0, -4.0],
                                        rot: [-0.2443, -0.2443, 0.7679],
                                        boxes: &[
                                            AmBox { u: 0.0, v: 53.0, pos: [-1.0, -5.0, 0.0], size: [3.0, 6.0, 1.0], inflate: 0.0, mirror: false },
                                        ],
                                        children: &[],
                                    },
                                    AmPartSpec {
                                        name: "rightEar",
                                        pivot: [-6.0, -5.0, -4.0],
                                        rot: [-0.2443, 0.2443, -0.7679],
                                        boxes: &[
                                            AmBox { u: 0.0, v: 53.0, pos: [-2.0, -5.0, 0.0], size: [3.0, 6.0, 1.0], inflate: 0.0, mirror: true },
                                        ],
                                        children: &[],
                                    },
                                ],
                            },
                            AmPartSpec {
                                name: "leftArm",
                                pivot: [7.3, 11.0, -8.0],
                                rot: [0.0, 0.0, 0.0],
                                boxes: &[
                                    AmBox { u: 79.0, v: 59.0, pos: [-4.0, 2.0, -4.0], size: [7.0, 10.0, 7.0], inflate: 0.0, mirror: false },
                                ],
                                children: &[],
                            },
                            AmPartSpec {
                                name: "rightArm",
                                pivot: [-7.3, 11.0, -8.0],
                                rot: [0.0, 0.0, 0.0],
                                boxes: &[
                                    AmBox { u: 79.0, v: 59.0, pos: [-3.0, 2.0, -4.0], size: [7.0, 10.0, 7.0], inflate: 0.0, mirror: true },
                                ],
                                children: &[],
                            },
                        ],
                    },
                ],
            },
        ],
    },
];

static MODEL_SEA_BEAR_TEX: [f32; 2] = [128.0, 128.0];
static MODEL_SEA_BEAR: &[AmPartSpec] = &[
    AmPartSpec {
        name: "root",
        pivot: [0.0, 24.0, 0.0],
        rot: [0.0, 0.0, 0.0],
        boxes: &[],
        children: &[
            AmPartSpec {
                name: "body",
                pivot: [0.0, -15.0, 0.0],
                rot: [0.0, 0.0, 0.0],
                boxes: &[
                    AmBox { u: 0.0, v: 0.0, pos: [-8.0, -13.0, -20.0], size: [16.0, 28.0, 41.0], inflate: 0.0, mirror: false },
                    AmBox { u: 0.0, v: 70.0, pos: [0.0, -22.0, -19.0], size: [0.0, 9.0, 39.0], inflate: 0.0, mirror: false },
                ],
                children: &[
                    AmPartSpec {
                        name: "head",
                        pivot: [0.0, 6.2, -22.0],
                        rot: [0.0, 0.0, 0.0],
                        boxes: &[
                            AmBox { u: 0.0, v: 0.0, pos: [-5.0, -5.0, -6.0], size: [10.0, 10.0, 8.0], inflate: 0.0, mirror: false },
                        ],
                        children: &[
                            AmPartSpec {
                                name: "snout",
                                pivot: [0.0, 0.0, -6.0],
                                rot: [0.0, 0.0, 0.0],
                                boxes: &[
                                    AmBox { u: 21.0, v: 19.0, pos: [-2.0, 0.0, -5.0], size: [4.0, 5.0, 5.0], inflate: 0.0, mirror: false },
                                ],
                                children: &[],
                            },
                            AmPartSpec {
                                name: "right_ear",
                                pivot: [-3.5, -5.0, -3.0],
                                rot: [0.0, 0.0, 0.0],
                                boxes: &[
                                    AmBox { u: 11.0, v: 19.0, pos: [-1.5, -2.0, -1.0], size: [3.0, 2.0, 2.0], inflate: 0.0, mirror: false },
                                ],
                                children: &[],
                            },
                            AmPartSpec {
                                name: "left_ear",
                                pivot: [3.5, -5.0, -3.0],
                                rot: [0.0, 0.0, 0.0],
                                boxes: &[
                                    AmBox { u: 11.0, v: 19.0, pos: [-1.5, -2.0, -1.0], size: [3.0, 2.0, 2.0], inflate: 0.0, mirror: true },
                                ],
                                children: &[],
                            },
                        ],
                    },
                    AmPartSpec {
                        name: "tail",
                        pivot: [0.0, 1.0, 21.0],
                        rot: [0.0, 0.0, 0.0],
                        boxes: &[
                            AmBox { u: 79.0, v: 70.0, pos: [0.0, -13.0, 0.0], size: [0.0, 25.0, 17.0], inflate: 0.0, mirror: false },
                        ],
                        children: &[],
                    },
                    AmPartSpec {
                        name: "left_arm",
                        pivot: [6.6, 15.0, -10.0],
                        rot: [0.0, 0.0, 0.0],
                        boxes: &[
                            AmBox { u: 0.0, v: 70.0, pos: [-1.0, 0.0, -5.0], size: [2.0, 13.0, 9.0], inflate: 0.0, mirror: false },
                            AmBox { u: 0.0, v: 19.0, pos: [0.0, 13.0, -5.0], size: [0.0, 1.0, 9.0], inflate: 0.0, mirror: false },
                        ],
                        children: &[],
                    },
                    AmPartSpec {
                        name: "right_arm",
                        pivot: [-6.6, 15.0, -10.0],
                        rot: [0.0, 0.0, 0.0],
                        boxes: &[
                            AmBox { u: 0.0, v: 70.0, pos: [-1.0, 0.0, -5.0], size: [2.0, 13.0, 9.0], inflate: 0.0, mirror: true },
                            AmBox { u: 0.0, v: 19.0, pos: [0.0, 13.0, -5.0], size: [0.0, 1.0, 9.0], inflate: 0.0, mirror: true },
                        ],
                        children: &[],
                    },
                    AmPartSpec {
                        name: "left_leg",
                        pivot: [7.7, 15.0, 16.0],
                        rot: [0.0, 0.0, 0.0],
                        boxes: &[
                            AmBox { u: 40.0, v: 70.0, pos: [-1.0, 0.0, -3.0], size: [1.0, 8.0, 6.0], inflate: 0.0, mirror: false },
                            AmBox { u: 15.0, v: 30.0, pos: [0.0, 8.0, -3.0], size: [0.0, 1.0, 6.0], inflate: 0.0, mirror: false },
                        ],
                        children: &[],
                    },
                    AmPartSpec {
                        name: "right_leg",
                        pivot: [-7.7, 15.0, 16.0],
                        rot: [0.0, 0.0, 0.0],
                        boxes: &[
                            AmBox { u: 40.0, v: 70.0, pos: [0.0, 0.0, -3.0], size: [1.0, 8.0, 6.0], inflate: 0.0, mirror: true },
                            AmBox { u: 15.0, v: 30.0, pos: [0.0, 8.0, -3.0], size: [0.0, 1.0, 6.0], inflate: 0.0, mirror: true },
                        ],
                        children: &[],
                    },
                ],
            },
        ],
    },
];

static MODEL_SHOEBILL_TEX: [f32; 2] = [128.0, 128.0];
static MODEL_SHOEBILL: &[AmPartSpec] = &[
    AmPartSpec {
        name: "root",
        pivot: [0.0, 24.0, 0.0],
        rot: [0.0, 0.0, 0.0],
        boxes: &[],
        children: &[
            AmPartSpec {
                name: "body",
                pivot: [0.0, -17.0, 2.0],
                rot: [-0.9599, 0.0, 0.0],
                boxes: &[
                    AmBox { u: 0.0, v: 0.0, pos: [-4.0, -3.0, -7.0], size: [8.0, 6.0, 13.0], inflate: 0.0, mirror: false },
                ],
                children: &[
                    AmPartSpec {
                        name: "tail",
                        pivot: [0.0, -2.0, 6.0],
                        rot: [0.0, 0.0, 0.0],
                        boxes: &[
                            AmBox { u: 42.0, v: 27.0, pos: [-3.0, -1.0, 0.0], size: [6.0, 2.0, 9.0], inflate: 0.0, mirror: false },
                        ],
                        children: &[],
                    },
                    AmPartSpec {
                        name: "leftWing",
                        pivot: [4.0, 0.3, -3.4],
                        rot: [0.0, 0.0, 0.0],
                        boxes: &[
                            AmBox { u: 0.0, v: 20.0, pos: [-1.0, -3.0, -2.0], size: [2.0, 6.0, 13.0], inflate: 0.0, mirror: false },
                        ],
                        children: &[
                            AmPartSpec {
                                name: "leftWingFeathers",
                                pivot: [0.0, 0.0, 9.0],
                                rot: [0.0, 0.0, 0.0],
                                boxes: &[
                                    AmBox { u: 31.0, v: 8.0, pos: [0.2, -4.0, -3.0], size: [0.0, 6.0, 12.0], inflate: 0.0, mirror: false },
                                ],
                                children: &[],
                            },
                        ],
                    },
                    AmPartSpec {
                        name: "rightWing",
                        pivot: [-4.0, 0.3, -3.4],
                        rot: [0.0, 0.0, 0.0],
                        boxes: &[
                            AmBox { u: 0.0, v: 20.0, pos: [-1.0, -3.0, -2.0], size: [2.0, 6.0, 13.0], inflate: 0.0, mirror: true },
                        ],
                        children: &[
                            AmPartSpec {
                                name: "rightWingFeathers",
                                pivot: [0.0, 0.0, 9.0],
                                rot: [0.0, 0.0, 0.0],
                                boxes: &[
                                    AmBox { u: 31.0, v: 8.0, pos: [-0.2, -4.0, -3.0], size: [0.0, 6.0, 12.0], inflate: 0.0, mirror: true },
                                ],
                                children: &[],
                            },
                        ],
                    },
                    AmPartSpec {
                        name: "leftLeg",
                        pivot: [2.5, 3.0, 4.0],
                        rot: [0.9599, 0.0, 0.0],
                        boxes: &[
                            AmBox { u: 18.0, v: 20.0, pos: [-1.5, 0.0, 0.0], size: [3.0, 12.0, 0.0], inflate: 0.0, mirror: false },
                        ],
                        children: &[
                            AmPartSpec {
                                name: "leftFoot",
                                pivot: [0.0, 12.0, 0.0],
                                rot: [0.0, 0.0, 0.0],
                                boxes: &[
                                    AmBox { u: 30.0, v: 0.0, pos: [-2.5, 0.0, -3.0], size: [5.0, 0.0, 5.0], inflate: 0.0, mirror: false },
                                ],
                                children: &[],
                            },
                        ],
                    },
                    AmPartSpec {
                        name: "rightLeg",
                        pivot: [-2.5, 3.0, 4.0],
                        rot: [0.9599, 0.0, 0.0],
                        boxes: &[
                            AmBox { u: 18.0, v: 20.0, pos: [-1.5, 0.0, 0.0], size: [3.0, 12.0, 0.0], inflate: 0.0, mirror: true },
                        ],
                        children: &[
                            AmPartSpec {
                                name: "rightFoot",
                                pivot: [0.0, 12.0, 0.0],
                                rot: [0.0, 0.0, 0.0],
                                boxes: &[
                                    AmBox { u: 30.0, v: 0.0, pos: [-2.5, 0.0, -3.0], size: [5.0, 0.0, 5.0], inflate: 0.0, mirror: true },
                                ],
                                children: &[],
                            },
                        ],
                    },
                    AmPartSpec {
                        name: "headPivot",
                        pivot: [0.0, 1.0, -4.0],
                        rot: [-0.6109, 0.0, 0.0],
                        boxes: &[],
                        children: &[
                            AmPartSpec {
                                name: "head",
                                pivot: [0.0, 0.0, 0.0],
                                rot: [0.0, 0.0, 0.0],
                                boxes: &[
                                    AmBox { u: 20.0, v: 29.0, pos: [-2.5, -3.0, -11.0], size: [5.0, 5.0, 11.0], inflate: 0.0, mirror: false },
                                    AmBox { u: 34.0, v: 47.0, pos: [-2.5, 2.0, -11.0], size: [5.0, 1.0, 1.0], inflate: 0.0, mirror: false },
                                    AmBox { u: 0.0, v: 0.0, pos: [0.0, -6.0, -12.0], size: [0.0, 6.0, 5.0], inflate: 0.0, mirror: false },
                                ],
                                children: &[
                                    AmPartSpec {
                                        name: "backHair",
                                        pivot: [0.0, -3.0, -10.0],
                                        rot: [0.0, 0.0, 0.0],
                                        boxes: &[],
                                        children: &[
                                            AmPartSpec {
                                                name: "hair_r1",
                                                pivot: [0.0, 0.0, -1.0],
                                                rot: [-0.5236, 0.0, 0.0],
                                                boxes: &[
                                                    AmBox { u: 30.0, v: 6.0, pos: [-2.5, -5.0, 0.0], size: [5.0, 5.0, 0.0], inflate: 0.0, mirror: false },
                                                ],
                                                children: &[],
                                            },
                                        ],
                                    },
                                    AmPartSpec {
                                        name: "beak",
                                        pivot: [0.0, 2.0, -9.0],
                                        rot: [0.3927, 0.0, 0.0],
                                        boxes: &[
                                            AmBox { u: 0.0, v: 40.0, pos: [-3.0, -1.0, 0.0], size: [6.0, 8.0, 3.0], inflate: 0.0, mirror: false },
                                            AmBox { u: 6.0, v: 0.0, pos: [-1.0, 7.0, 3.0], size: [2.0, 0.0, 1.0], inflate: 0.0, mirror: false },
                                        ],
                                        children: &[
                                            AmPartSpec {
                                                name: "jaw",
                                                pivot: [0.0, 1.0, 3.0],
                                                rot: [0.0, 0.0, 0.0],
                                                boxes: &[],
                                                children: &[
                                                    AmPartSpec {
                                                        name: "jaw_r1",
                                                        pivot: [0.0, 0.0, 0.3],
                                                        rot: [-0.1745, 0.0, 0.0],
                                                        boxes: &[
                                                            AmBox { u: 0.0, v: 20.0, pos: [-2.5, -1.4, -0.3], size: [5.0, 7.0, 1.0], inflate: -0.03, mirror: false },
                                                        ],
                                                        children: &[],
                                                    },
                                                ],
                                            },
                                        ],
                                    },
                                ],
                            },
                        ],
                    },
                ],
            },
        ],
    },
    AmPartSpec {
        name: "AdvancedModelBox AdvancedModelBox",
        pivot: [0.0, 0.0, 0.0],
        rot: [0.0, 0.0, 0.0],
        boxes: &[],
        children: &[],
    },
    AmPartSpec {
        name: "AdvancedModelBox",
        pivot: [0.0, 0.0, 0.0],
        rot: [0.0, 0.0, 0.0],
        boxes: &[],
        children: &[],
    },
];

static MODEL_SKELEWAG_TEX: [f32; 2] = [128.0, 128.0];
static MODEL_SKELEWAG: &[AmPartSpec] = &[
    AmPartSpec {
        name: "root",
        pivot: [0.0, 24.0, 0.0],
        rot: [0.0, 0.0, 0.0],
        boxes: &[],
        children: &[
            AmPartSpec {
                name: "body",
                pivot: [0.0, -9.0, -3.0],
                rot: [0.0, 0.0, 0.0],
                boxes: &[
                    AmBox { u: 17.0, v: 11.0, pos: [-1.0, -1.0, -16.0], size: [2.0, 2.0, 20.0], inflate: 0.0, mirror: false },
                    AmBox { u: 50.0, v: 66.0, pos: [-0.5, -16.0, -15.0], size: [1.0, 15.0, 2.0], inflate: 0.0, mirror: false },
                    AmBox { u: 23.0, v: 34.0, pos: [-0.5, -12.0, -11.0], size: [1.0, 11.0, 2.0], inflate: 0.0, mirror: false },
                    AmBox { u: 19.0, v: 6.0, pos: [-0.5, -9.0, -7.0], size: [1.0, 8.0, 2.0], inflate: 0.0, mirror: false },
                    AmBox { u: 26.0, v: 6.0, pos: [-0.5, -7.0, -3.0], size: [1.0, 6.0, 2.0], inflate: 0.0, mirror: false },
                    AmBox { u: 0.0, v: 0.0, pos: [0.0, -4.0, 1.0], size: [0.0, 3.0, 2.0], inflate: 0.0, mirror: false },
                    AmBox { u: 45.0, v: 34.0, pos: [-2.0, 1.0, -12.0], size: [4.0, 6.0, 10.0], inflate: 0.0, mirror: false },
                ],
                children: &[
                    AmPartSpec {
                        name: "head",
                        pivot: [-0.5, 0.0, -17.0],
                        rot: [0.0, 0.0, 0.0],
                        boxes: &[
                            AmBox { u: 23.0, v: 54.0, pos: [-2.0, -1.0, -7.0], size: [5.0, 7.0, 8.0], inflate: 0.0, mirror: false },
                            AmBox { u: 50.0, v: 51.0, pos: [-0.5, -1.0, -19.0], size: [2.0, 2.0, 12.0], inflate: 0.0, mirror: false },
                            AmBox { u: 42.0, v: 17.0, pos: [0.0, -1.0, -31.0], size: [1.0, 1.0, 12.0], inflate: 0.0, mirror: false },
                        ],
                        children: &[],
                    },
                    AmPartSpec {
                        name: "flag",
                        pivot: [0.5, -10.0, -15.0],
                        rot: [0.0, 0.1309, 0.0],
                        boxes: &[
                            AmBox { u: 0.0, v: 0.0, pos: [0.0, -5.0, 0.0], size: [0.0, 12.0, 18.0], inflate: 0.0, mirror: false },
                        ],
                        children: &[],
                    },
                    AmPartSpec {
                        name: "left_fin",
                        pivot: [2.0, 7.0, -10.0],
                        rot: [0.0, 0.0, 0.7854],
                        boxes: &[
                            AmBox { u: 19.0, v: 0.0, pos: [0.0, 0.0, -2.0], size: [10.0, 1.0, 4.0], inflate: 0.0, mirror: false },
                        ],
                        children: &[],
                    },
                    AmPartSpec {
                        name: "right_fin",
                        pivot: [-2.0, 7.0, -10.0],
                        rot: [0.0, 0.0, -0.7854],
                        boxes: &[
                            AmBox { u: 19.0, v: 0.0, pos: [-10.0, 0.0, -2.0], size: [10.0, 1.0, 4.0], inflate: 0.0, mirror: true },
                        ],
                        children: &[],
                    },
                    AmPartSpec {
                        name: "tail",
                        pivot: [0.0, 0.0, 5.0],
                        rot: [0.0, 0.0, 0.0],
                        boxes: &[
                            AmBox { u: 23.0, v: 34.0, pos: [-1.0, -1.0, -1.0], size: [2.0, 2.0, 17.0], inflate: 0.0, mirror: false },
                            AmBox { u: 9.0, v: 0.0, pos: [0.0, -3.0, 0.0], size: [0.0, 2.0, 2.0], inflate: 0.0, mirror: false },
                            AmBox { u: 57.0, v: 17.0, pos: [0.0, -2.0, 4.0], size: [0.0, 1.0, 10.0], inflate: 0.0, mirror: false },
                            AmBox { u: 42.0, v: 0.0, pos: [-2.0, 1.0, 2.0], size: [4.0, 5.0, 11.0], inflate: 0.0, mirror: false },
                            AmBox { u: 0.0, v: 0.0, pos: [0.0, 4.0, 5.0], size: [0.0, 6.0, 8.0], inflate: 0.0, mirror: false },
                        ],
                        children: &[
                            AmPartSpec {
                                name: "tail_fin",
                                pivot: [0.0, 0.0, 15.0],
                                rot: [0.0, 0.0, 0.0],
                                boxes: &[
                                    AmBox { u: 0.0, v: 31.0, pos: [0.0, -12.0, 0.0], size: [0.0, 25.0, 11.0], inflate: 0.0, mirror: false },
                                ],
                                children: &[],
                            },
                        ],
                    },
                ],
            },
        ],
    },
];

static MODEL_SNOW_LEOPARD_TEX: [f32; 2] = [64.0, 64.0];
static MODEL_SNOW_LEOPARD: &[AmPartSpec] = &[
    AmPartSpec {
        name: "root",
        pivot: [0.0, 24.0, 0.0],
        rot: [0.0, 0.0, 0.0],
        boxes: &[],
        children: &[
            AmPartSpec {
                name: "body",
                pivot: [0.0, -11.0, 0.0],
                rot: [0.0, 0.0, 0.0],
                boxes: &[
                    AmBox { u: 0.0, v: 0.0, pos: [-4.0, -4.0, -9.0], size: [8.0, 9.0, 18.0], inflate: 0.0, mirror: false },
                ],
                children: &[
                    AmPartSpec {
                        name: "tail1",
                        pivot: [0.0, -1.0, 9.0],
                        rot: [-0.7418, 0.0, 0.0],
                        boxes: &[
                            AmBox { u: 0.0, v: 28.0, pos: [-1.5, -2.0, -2.0], size: [3.0, 3.0, 13.0], inflate: 0.0, mirror: false },
                        ],
                        children: &[
                            AmPartSpec {
                                name: "tail2",
                                pivot: [0.0, -0.2, 11.0],
                                rot: [-1.0472, 0.0, 0.0],
                                boxes: &[
                                    AmBox { u: 0.0, v: 28.0, pos: [-1.5, -8.0, -2.0], size: [3.0, 9.0, 3.0], inflate: 0.1, mirror: false },
                                ],
                                children: &[
                                    AmPartSpec {
                                        name: "tail3",
                                        pivot: [0.0, -7.3, -1.3],
                                        rot: [-0.9599, 0.0, 0.0],
                                        boxes: &[
                                            AmBox { u: 20.0, v: 28.0, pos: [-1.5, -2.0, -8.0], size: [3.0, 3.0, 9.0], inflate: 0.2, mirror: false },
                                        ],
                                        children: &[],
                                    },
                                ],
                            },
                        ],
                    },
                    AmPartSpec {
                        name: "head",
                        pivot: [0.0, -1.0, -9.0],
                        rot: [0.0, 0.0, 0.0],
                        boxes: &[
                            AmBox { u: 35.0, v: 0.0, pos: [-3.5, -4.0, -4.0], size: [7.0, 5.0, 5.0], inflate: 0.0, mirror: false },
                            AmBox { u: 35.0, v: 11.0, pos: [-2.5, -2.0, -6.0], size: [5.0, 3.0, 2.0], inflate: 0.0, mirror: false },
                            AmBox { u: 36.0, v: 28.0, pos: [1.5, -6.0, -3.0], size: [2.0, 2.0, 3.0], inflate: 0.0, mirror: false },
                            AmBox { u: 36.0, v: 28.0, pos: [-3.5, -6.0, -3.0], size: [2.0, 2.0, 3.0], inflate: 0.0, mirror: true },
                        ],
                        children: &[
                            AmPartSpec {
                                name: "bubble",
                                pivot: [0.0, -2.0, -6.0],
                                rot: [0.0, 0.0, 0.0],
                                boxes: &[
                                    AmBox { u: 7.0, v: 13.0, pos: [-2.0, -2.0, -2.0], size: [2.0, 2.0, 2.0], inflate: 0.0, mirror: false },
                                ],
                                children: &[],
                            },
                            AmPartSpec {
                                name: "whiskersLeft",
                                pivot: [2.5, -0.5, -5.0],
                                rot: [0.0, -0.5236, 0.0],
                                boxes: &[
                                    AmBox { u: 11.0, v: 0.0, pos: [0.0, -1.5, 0.0], size: [3.0, 3.0, 0.0], inflate: 0.0, mirror: false },
                                ],
                                children: &[],
                            },
                            AmPartSpec {
                                name: "whiskersRight",
                                pivot: [-2.5, -0.5, -5.0],
                                rot: [0.0, 0.5236, 0.0],
                                boxes: &[
                                    AmBox { u: 11.0, v: 0.0, pos: [-3.0, -1.5, 0.0], size: [3.0, 3.0, 0.0], inflate: 0.0, mirror: true },
                                ],
                                children: &[],
                            },
                        ],
                    },
                    AmPartSpec {
                        name: "armLeft",
                        pivot: [2.9, 4.0, -6.0],
                        rot: [0.0, 0.0, 0.0],
                        boxes: &[
                            AmBox { u: 0.0, v: 0.0, pos: [-1.4, -2.0, -2.0], size: [3.0, 9.0, 4.0], inflate: 0.0, mirror: false },
                        ],
                        children: &[],
                    },
                    AmPartSpec {
                        name: "armRight",
                        pivot: [-2.9, 4.0, -6.0],
                        rot: [0.0, 0.0, 0.0],
                        boxes: &[
                            AmBox { u: 0.0, v: 0.0, pos: [-1.6, -2.0, -2.0], size: [3.0, 9.0, 4.0], inflate: 0.0, mirror: true },
                        ],
                        children: &[],
                    },
                    AmPartSpec {
                        name: "legLeft",
                        pivot: [2.9, 4.0, 8.0],
                        rot: [0.0, 0.0, 0.0],
                        boxes: &[
                            AmBox { u: 29.0, v: 41.0, pos: [-1.4, -1.0, -2.0], size: [3.0, 8.0, 4.0], inflate: 0.0, mirror: false },
                        ],
                        children: &[],
                    },
                    AmPartSpec {
                        name: "legRight",
                        pivot: [-2.9, 4.0, 8.0],
                        rot: [0.0, 0.0, 0.0],
                        boxes: &[
                            AmBox { u: 29.0, v: 41.0, pos: [-1.6, -1.0, -2.0], size: [3.0, 8.0, 4.0], inflate: 0.0, mirror: true },
                        ],
                        children: &[],
                    },
                ],
            },
        ],
    },
];

static MODEL_STRADDLER_TEX: [f32; 2] = [128.0, 128.0];
static MODEL_STRADDLER: &[AmPartSpec] = &[
    AmPartSpec {
        name: "root",
        pivot: [0.0, 24.0, 0.0],
        rot: [0.0, 0.0, 0.0],
        boxes: &[],
        children: &[
            AmPartSpec {
                name: "body",
                pivot: [0.0, -14.0, 0.0],
                rot: [0.0, 0.0, 0.0],
                boxes: &[
                    AmBox { u: 0.0, v: 0.0, pos: [-14.0, -12.0, -7.0], size: [28.0, 11.0, 14.0], inflate: 0.0, mirror: false },
                ],
                children: &[
                    AmPartSpec {
                        name: "hair",
                        pivot: [0.0, -13.0, 0.0],
                        rot: [0.0, 0.0, 0.0],
                        boxes: &[
                            AmBox { u: 23.0, v: 26.0, pos: [-6.0, -4.0, 0.0], size: [12.0, 5.0, 0.0], inflate: 0.0, mirror: false },
                        ],
                        children: &[],
                    },
                    AmPartSpec {
                        name: "horn_left",
                        pivot: [9.5, -12.0, -4.0],
                        rot: [0.0, 0.0, 0.0],
                        boxes: &[
                            AmBox { u: 0.0, v: 26.0, pos: [-2.5, -18.0, 0.0], size: [6.0, 18.0, 10.0], inflate: 0.0, mirror: false },
                        ],
                        children: &[
                            AmPartSpec {
                                name: "hair_left",
                                pivot: [-2.5, -17.0, 10.0],
                                rot: [-0.5672, -0.2618, 0.0],
                                boxes: &[
                                    AmBox { u: 33.0, v: 33.0, pos: [0.0, 0.0, 0.0], size: [0.0, 6.0, 16.0], inflate: 0.0, mirror: false },
                                ],
                                children: &[],
                            },
                        ],
                    },
                    AmPartSpec {
                        name: "horn_right",
                        pivot: [-9.5, -12.0, -4.0],
                        rot: [0.0, 0.0, 0.0],
                        boxes: &[
                            AmBox { u: 0.0, v: 26.0, pos: [-3.5, -18.0, 0.0], size: [6.0, 18.0, 10.0], inflate: 0.0, mirror: true },
                        ],
                        children: &[
                            AmPartSpec {
                                name: "hair_right",
                                pivot: [2.5, -17.0, 10.0],
                                rot: [-0.5672, 0.2618, 0.0],
                                boxes: &[
                                    AmBox { u: 33.0, v: 33.0, pos: [0.0, 0.0, 0.0], size: [0.0, 6.0, 16.0], inflate: 0.0, mirror: true },
                                ],
                                children: &[],
                            },
                        ],
                    },
                    AmPartSpec {
                        name: "leg_left",
                        pivot: [7.0, -0.5, 0.0],
                        rot: [0.0, 0.0, 0.0],
                        boxes: &[
                            AmBox { u: 50.0, v: 26.0, pos: [-3.0, -0.5, -3.0], size: [6.0, 15.0, 6.0], inflate: 0.0, mirror: false },
                        ],
                        children: &[],
                    },
                    AmPartSpec {
                        name: "leg_right",
                        pivot: [-7.0, -0.5, 0.0],
                        rot: [0.0, 0.0, 0.0],
                        boxes: &[
                            AmBox { u: 50.0, v: 26.0, pos: [-3.0, -0.5, -3.0], size: [6.0, 15.0, 6.0], inflate: 0.0, mirror: true },
                        ],
                        children: &[],
                    },
                ],
            },
        ],
    },
];

static MODEL_TASMANIAN_DEVIL_TEX: [f32; 2] = [64.0, 64.0];
static MODEL_TASMANIAN_DEVIL: &[AmPartSpec] = &[
    AmPartSpec {
        name: "root",
        pivot: [0.0, 24.0, 0.0],
        rot: [0.0, 0.0, 0.0],
        boxes: &[],
        children: &[
            AmPartSpec {
                name: "body",
                pivot: [0.0, -6.0, 0.0],
                rot: [0.0, 0.0, 0.0],
                boxes: &[
                    AmBox { u: 0.0, v: 0.0, pos: [-3.5, -3.0, -5.0], size: [7.0, 6.0, 11.0], inflate: 0.0, mirror: false },
                ],
                children: &[
                    AmPartSpec {
                        name: "armLeft",
                        pivot: [2.6, 3.0, -3.0],
                        rot: [0.0, 0.0, 0.0],
                        boxes: &[
                            AmBox { u: 26.0, v: 18.0, pos: [-1.0, -1.0, -1.0], size: [2.0, 4.0, 2.0], inflate: 0.0, mirror: false },
                        ],
                        children: &[],
                    },
                    AmPartSpec {
                        name: "armRight",
                        pivot: [-2.6, 3.0, -3.0],
                        rot: [0.0, 0.0, 0.0],
                        boxes: &[
                            AmBox { u: 26.0, v: 18.0, pos: [-1.0, -1.0, -1.0], size: [2.0, 4.0, 2.0], inflate: 0.0, mirror: true },
                        ],
                        children: &[],
                    },
                    AmPartSpec {
                        name: "legLeft",
                        pivot: [2.6, 3.0, 4.0],
                        rot: [0.0, 0.0, 0.0],
                        boxes: &[
                            AmBox { u: 0.0, v: 0.0, pos: [-1.0, -1.0, -1.0], size: [2.0, 4.0, 2.0], inflate: 0.0, mirror: false },
                        ],
                        children: &[],
                    },
                    AmPartSpec {
                        name: "legRight",
                        pivot: [-2.6, 3.0, 4.0],
                        rot: [0.0, 0.0, 0.0],
                        boxes: &[
                            AmBox { u: 0.0, v: 0.0, pos: [-1.0, -1.0, -1.0], size: [2.0, 4.0, 2.0], inflate: 0.0, mirror: true },
                        ],
                        children: &[],
                    },
                    AmPartSpec {
                        name: "head",
                        pivot: [0.0, -2.0, -6.0],
                        rot: [0.0, 0.0, 0.0],
                        boxes: &[
                            AmBox { u: 0.0, v: 18.0, pos: [-3.0, -2.0, -3.0], size: [6.0, 4.0, 4.0], inflate: 0.0, mirror: false },
                            AmBox { u: 26.0, v: 0.0, pos: [-2.0, -2.0, -6.0], size: [4.0, 4.0, 3.0], inflate: 0.0, mirror: false },
                        ],
                        children: &[
                            AmPartSpec {
                                name: "earLeft",
                                pivot: [2.0, -1.0, 0.0],
                                rot: [0.2182, 0.0, 0.3054],
                                boxes: &[
                                    AmBox { u: 0.0, v: 27.0, pos: [-1.0, -3.0, -1.0], size: [3.0, 3.0, 1.0], inflate: 0.0, mirror: false },
                                ],
                                children: &[],
                            },
                            AmPartSpec {
                                name: "earRight",
                                pivot: [-2.0, -1.0, 0.0],
                                rot: [0.2182, 0.0, -0.3054],
                                boxes: &[
                                    AmBox { u: 0.0, v: 27.0, pos: [-2.0, -3.0, -1.0], size: [3.0, 3.0, 1.0], inflate: 0.0, mirror: true },
                                ],
                                children: &[],
                            },
                        ],
                    },
                    AmPartSpec {
                        name: "tail",
                        pivot: [0.0, -2.0, 6.0],
                        rot: [-0.5236, 0.0, 0.0],
                        boxes: &[
                            AmBox { u: 15.0, v: 21.0, pos: [-1.0, 0.0, 0.0], size: [2.0, 2.0, 6.0], inflate: 0.0, mirror: false },
                        ],
                        children: &[],
                    },
                ],
            },
        ],
    },
];

static MODEL_TIGER_TEX: [f32; 2] = [64.0, 64.0];
static MODEL_TIGER: &[AmPartSpec] = &[
    AmPartSpec {
        name: "root",
        pivot: [0.0, 24.0, 0.0],
        rot: [0.0, 0.0, 0.0],
        boxes: &[],
        children: &[
            AmPartSpec {
                name: "body",
                pivot: [0.0, -14.0, 0.0],
                rot: [0.0, 0.0, 0.0],
                boxes: &[
                    AmBox { u: 0.0, v: 0.0, pos: [-5.0, -6.0, -12.0], size: [10.0, 11.0, 22.0], inflate: 0.0, mirror: false },
                ],
                children: &[
                    AmPartSpec {
                        name: "tail",
                        pivot: [0.0, -4.0, 8.6],
                        rot: [0.0873, 0.0, 0.0],
                        boxes: &[
                            AmBox { u: 46.0, v: 34.0, pos: [-1.5, -1.0, 0.0], size: [3.0, 9.0, 3.0], inflate: 0.0, mirror: false },
                        ],
                        children: &[
                            AmPartSpec {
                                name: "tail2",
                                pivot: [0.0, 7.9, 0.0],
                                rot: [0.2182, 0.0, 0.0],
                                boxes: &[
                                    AmBox { u: 43.0, v: 0.0, pos: [-1.5, 0.0, 0.0], size: [3.0, 9.0, 3.0], inflate: -0.1, mirror: false },
                                ],
                                children: &[],
                            },
                        ],
                    },
                    AmPartSpec {
                        name: "head",
                        pivot: [0.0, -4.0, -12.0],
                        rot: [0.0, 0.0, 0.0],
                        boxes: &[
                            AmBox { u: 0.0, v: 34.0, pos: [-4.0, -4.0, -6.0], size: [8.0, 7.0, 6.0], inflate: 0.0, mirror: false },
                            AmBox { u: 9.0, v: 15.0, pos: [4.0, -1.0, -5.0], size: [1.0, 4.0, 2.0], inflate: 0.0, mirror: false },
                            AmBox { u: 9.0, v: 15.0, pos: [-5.0, -1.0, -5.0], size: [1.0, 4.0, 2.0], inflate: 0.0, mirror: true },
                        ],
                        children: &[
                            AmPartSpec {
                                name: "earleft",
                                pivot: [3.0, -4.0, -2.0],
                                rot: [0.0, 0.0, 0.0],
                                boxes: &[
                                    AmBox { u: 0.0, v: 15.0, pos: [0.0, -2.0, -2.0], size: [1.0, 2.0, 3.0], inflate: 0.0, mirror: false },
                                ],
                                children: &[],
                            },
                            AmPartSpec {
                                name: "earright",
                                pivot: [-3.0, -4.0, -2.0],
                                rot: [0.0, 0.0, 0.0],
                                boxes: &[
                                    AmBox { u: 0.0, v: 15.0, pos: [-1.0, -2.0, -2.0], size: [1.0, 2.0, 3.0], inflate: 0.0, mirror: true },
                                ],
                                children: &[],
                            },
                            AmPartSpec {
                                name: "snout",
                                pivot: [0.0, -1.0, -6.0],
                                rot: [0.1745, 0.0, 0.0],
                                boxes: &[
                                    AmBox { u: 43.0, v: 13.0, pos: [-2.0, 0.0, -3.0], size: [4.0, 4.0, 3.0], inflate: 0.0, mirror: false },
                                ],
                                children: &[],
                            },
                        ],
                    },
                    AmPartSpec {
                        name: "legleft",
                        pivot: [2.9, 5.0, 7.9],
                        rot: [0.0, 0.0, 0.0],
                        boxes: &[
                            AmBox { u: 0.0, v: 48.0, pos: [-2.0, -2.0, -3.0], size: [4.0, 11.0, 5.0], inflate: 0.0, mirror: false },
                        ],
                        children: &[],
                    },
                    AmPartSpec {
                        name: "legright",
                        pivot: [-2.9, 5.0, 7.9],
                        rot: [0.0, 0.0, 0.0],
                        boxes: &[
                            AmBox { u: 0.0, v: 48.0, pos: [-2.0, -2.0, -3.0], size: [4.0, 11.0, 5.0], inflate: 0.0, mirror: true },
                        ],
                        children: &[],
                    },
                    AmPartSpec {
                        name: "armleft",
                        pivot: [3.5, -1.5, -9.0],
                        rot: [0.0, 0.0, 0.0],
                        boxes: &[
                            AmBox { u: 29.0, v: 34.0, pos: [-2.0, -5.5, -2.0], size: [4.0, 21.0, 4.0], inflate: 0.0, mirror: false },
                        ],
                        children: &[],
                    },
                    AmPartSpec {
                        name: "armright",
                        pivot: [-3.5, -1.5, -9.0],
                        rot: [0.0, 0.0, 0.0],
                        boxes: &[
                            AmBox { u: 29.0, v: 34.0, pos: [-2.0, -5.5, -2.0], size: [4.0, 21.0, 4.0], inflate: 0.0, mirror: true },
                        ],
                        children: &[],
                    },
                ],
            },
        ],
    },
];

static MODEL_TUSKLIN_TEX: [f32; 2] = [128.0, 128.0];
static MODEL_TUSKLIN: &[AmPartSpec] = &[
    AmPartSpec {
        name: "root",
        pivot: [0.0, 24.0, 0.0],
        rot: [0.0, 0.0, 0.0],
        boxes: &[],
        children: &[
            AmPartSpec {
                name: "body",
                pivot: [0.0, -18.0, 1.0],
                rot: [0.0, 0.0, 0.0],
                boxes: &[
                    AmBox { u: 52.0, v: 56.0, pos: [-8.0, -7.0, 0.0], size: [16.0, 15.0, 15.0], inflate: 0.0, mirror: false },
                ],
                children: &[
                    AmPartSpec {
                        name: "leg_left",
                        pivot: [6.0, 8.0, 13.0],
                        rot: [0.0, 0.0, 0.0],
                        boxes: &[
                            AmBox { u: 58.0, v: 0.0, pos: [-3.0, -1.0, -3.0], size: [6.0, 11.0, 7.0], inflate: 0.0, mirror: false },
                        ],
                        children: &[],
                    },
                    AmPartSpec {
                        name: "leg_right",
                        pivot: [-6.0, 8.0, 13.0],
                        rot: [0.0, 0.0, 0.0],
                        boxes: &[
                            AmBox { u: 58.0, v: 0.0, pos: [-3.0, -1.0, -3.0], size: [6.0, 11.0, 7.0], inflate: 0.0, mirror: true },
                        ],
                        children: &[],
                    },
                    AmPartSpec {
                        name: "torso",
                        pivot: [0.0, 0.0, -1.0],
                        rot: [0.0, 0.0, 0.0],
                        boxes: &[
                            AmBox { u: 0.0, v: 0.0, pos: [-9.0, -11.0, -20.0], size: [18.0, 20.0, 21.0], inflate: 0.0, mirror: false },
                            AmBox { u: 0.0, v: 0.0, pos: [0.0, -16.0, -20.0], size: [0.0, 5.0, 10.0], inflate: 0.0, mirror: false },
                        ],
                        children: &[
                            AmPartSpec {
                                name: "arm_left",
                                pivot: [5.5, 10.0, -14.0],
                                rot: [0.0, 0.0, 0.0],
                                boxes: &[
                                    AmBox { u: 0.0, v: 71.0, pos: [-3.0, -1.0, -3.0], size: [6.0, 9.0, 6.0], inflate: 0.0, mirror: false },
                                ],
                                children: &[],
                            },
                            AmPartSpec {
                                name: "arm_right",
                                pivot: [-5.5, 10.0, -14.0],
                                rot: [0.0, 0.0, 0.0],
                                boxes: &[
                                    AmBox { u: 0.0, v: 71.0, pos: [-3.0, -1.0, -3.0], size: [6.0, 9.0, 6.0], inflate: 0.0, mirror: true },
                                ],
                                children: &[],
                            },
                            AmPartSpec {
                                name: "head",
                                pivot: [0.0, -5.0, -22.0],
                                rot: [0.5236, 0.0, 0.0],
                                boxes: &[
                                    AmBox { u: 0.0, v: 42.0, pos: [-7.0, -3.0, -17.0], size: [14.0, 9.0, 19.0], inflate: 0.0, mirror: false },
                                    AmBox { u: 52.0, v: 50.0, pos: [0.0, 6.0, -16.0], size: [0.0, 3.0, 7.0], inflate: 0.0, mirror: false },
                                    AmBox { u: 0.0, v: 42.0, pos: [0.0, -10.0, -5.0], size: [0.0, 7.0, 7.0], inflate: 0.0, mirror: false },
                                ],
                                children: &[
                                    AmPartSpec {
                                        name: "tusk_left",
                                        pivot: [8.0, 2.0, -13.5],
                                        rot: [0.0, 0.0, 0.0],
                                        boxes: &[
                                            AmBox { u: 48.0, v: 42.0, pos: [-1.0, -11.0, -1.5], size: [2.0, 11.0, 3.0], inflate: 0.0, mirror: false },
                                            AmBox { u: 59.0, v: 42.0, pos: [-1.0, -11.0, 1.5], size: [2.0, 3.0, 4.0], inflate: 0.0, mirror: false },
                                        ],
                                        children: &[],
                                    },
                                    AmPartSpec {
                                        name: "tusk_right",
                                        pivot: [-8.0, 2.0, -13.5],
                                        rot: [0.0, 0.0, 0.0],
                                        boxes: &[
                                            AmBox { u: 48.0, v: 42.0, pos: [-1.0, -11.0, -1.5], size: [2.0, 11.0, 3.0], inflate: 0.0, mirror: true },
                                            AmBox { u: 59.0, v: 42.0, pos: [-1.0, -11.0, 1.5], size: [2.0, 3.0, 4.0], inflate: 0.0, mirror: true },
                                        ],
                                        children: &[],
                                    },
                                    AmPartSpec {
                                        name: "ear_left",
                                        pivot: [7.0, 0.0, -1.0],
                                        rot: [0.0, 0.0, -0.48],
                                        boxes: &[],
                                        children: &[
                                            AmPartSpec {
                                                name: "earLeft_r1",
                                                pivot: [1.0, 0.0, 2.0],
                                                rot: [-0.3927, 0.0, 0.0],
                                                boxes: &[
                                                    AmBox { u: 68.0, v: 46.0, pos: [-1.0, -1.0, -3.0], size: [1.0, 5.0, 4.0], inflate: 0.0, mirror: false },
                                                ],
                                                children: &[],
                                            },
                                        ],
                                    },
                                    AmPartSpec {
                                        name: "ear_right",
                                        pivot: [-7.0, 0.0, -1.0],
                                        rot: [0.0, 0.0, 0.48],
                                        boxes: &[],
                                        children: &[
                                            AmPartSpec {
                                                name: "earLeft_r2",
                                                pivot: [-1.0, 0.0, 2.0],
                                                rot: [-0.3927, 0.0, 0.0],
                                                boxes: &[
                                                    AmBox { u: 68.0, v: 46.0, pos: [0.0, -1.0, -3.0], size: [1.0, 5.0, 4.0], inflate: 0.0, mirror: true },
                                                ],
                                                children: &[],
                                            },
                                        ],
                                    },
                                ],
                            },
                        ],
                    },
                ],
            },
        ],
    },
];

static MODEL_WARPED_MOSCO_TEX: [f32; 2] = [128.0, 128.0];
static MODEL_WARPED_MOSCO: &[AmPartSpec] = &[
    AmPartSpec {
        name: "root",
        pivot: [0.0, 24.0, 0.0],
        rot: [0.0, 0.0, 0.0],
        boxes: &[],
        children: &[
            AmPartSpec {
                name: "body",
                pivot: [0.0, -24.0, 0.0],
                rot: [0.0, 0.0, 0.0],
                boxes: &[
                    AmBox { u: 0.0, v: 31.0, pos: [-8.0, -10.0, -7.0], size: [16.0, 14.0, 14.0], inflate: 0.0, mirror: false },
                ],
                children: &[
                    AmPartSpec {
                        name: "back",
                        pivot: [0.0, -4.0, 7.0],
                        rot: [-0.4363, 0.0, 0.0],
                        boxes: &[
                            AmBox { u: 44.0, v: 44.0, pos: [-5.0, -1.0, 0.0], size: [10.0, 10.0, 17.0], inflate: 0.0, mirror: false },
                        ],
                        children: &[],
                    },
                    AmPartSpec {
                        name: "legfront_left",
                        pivot: [5.5, 2.0, -4.5],
                        rot: [0.0, -0.5236, 0.0],
                        boxes: &[
                            AmBox { u: 72.0, v: 86.0, pos: [-3.5, -2.0, -3.5], size: [7.0, 12.0, 7.0], inflate: 0.0, mirror: false },
                        ],
                        children: &[
                            AmPartSpec {
                                name: "kneefront_left",
                                pivot: [0.0, 10.0, 0.0],
                                rot: [0.0, 0.0, 0.0],
                                boxes: &[
                                    AmBox { u: 101.0, v: 81.0, pos: [-2.5, 0.0, -2.5], size: [5.0, 12.0, 5.0], inflate: 0.0, mirror: false },
                                ],
                                children: &[],
                            },
                        ],
                    },
                    AmPartSpec {
                        name: "legfront_right",
                        pivot: [-5.5, 2.0, -4.5],
                        rot: [0.0, 0.5236, 0.0],
                        boxes: &[
                            AmBox { u: 72.0, v: 86.0, pos: [-3.5, -2.0, -3.5], size: [7.0, 12.0, 7.0], inflate: 0.0, mirror: true },
                        ],
                        children: &[
                            AmPartSpec {
                                name: "kneefront_right",
                                pivot: [0.0, 10.0, 0.0],
                                rot: [0.0, 0.0, 0.0],
                                boxes: &[
                                    AmBox { u: 101.0, v: 81.0, pos: [-2.5, 0.0, -2.5], size: [5.0, 12.0, 5.0], inflate: 0.0, mirror: true },
                                ],
                                children: &[],
                            },
                        ],
                    },
                    AmPartSpec {
                        name: "legback_left",
                        pivot: [5.5, 2.0, 5.5],
                        rot: [0.0, 0.6981, 0.0],
                        boxes: &[
                            AmBox { u: 72.0, v: 86.0, pos: [-3.5, -2.0, -3.5], size: [7.0, 12.0, 7.0], inflate: 0.0, mirror: false },
                        ],
                        children: &[
                            AmPartSpec {
                                name: "kneeback_left",
                                pivot: [0.0, 10.0, 0.0],
                                rot: [0.0, 0.0, 0.0],
                                boxes: &[
                                    AmBox { u: 101.0, v: 81.0, pos: [-2.5, 0.0, -2.5], size: [5.0, 12.0, 5.0], inflate: 0.0, mirror: false },
                                ],
                                children: &[],
                            },
                        ],
                    },
                    AmPartSpec {
                        name: "legback_right",
                        pivot: [-5.5, 2.0, 5.5],
                        rot: [0.0, -0.6981, 0.0],
                        boxes: &[
                            AmBox { u: 72.0, v: 86.0, pos: [-3.5, -2.0, -3.5], size: [7.0, 12.0, 7.0], inflate: 0.0, mirror: true },
                        ],
                        children: &[
                            AmPartSpec {
                                name: "kneeback_right",
                                pivot: [0.0, 10.0, 0.0],
                                rot: [0.0, 0.0, 0.0],
                                boxes: &[
                                    AmBox { u: 101.0, v: 81.0, pos: [-2.5, 0.0, -2.5], size: [5.0, 12.0, 5.0], inflate: 0.0, mirror: true },
                                ],
                                children: &[],
                            },
                        ],
                    },
                    AmPartSpec {
                        name: "chest",
                        pivot: [0.0, -10.0, 0.0],
                        rot: [0.0, 0.0, 0.0],
                        boxes: &[
                            AmBox { u: 0.0, v: 0.0, pos: [-12.0, -14.0, -8.0], size: [24.0, 14.0, 16.0], inflate: 0.0, mirror: false },
                        ],
                        children: &[
                            AmPartSpec {
                                name: "wingtop_left",
                                pivot: [0.5, -7.0, 8.0],
                                rot: [0.0, -0.0873, -0.2182],
                                boxes: &[
                                    AmBox { u: 24.0, v: 109.0, pos: [0.0, -11.0, 0.0], size: [33.0, 19.0, 0.0], inflate: 0.0, mirror: false },
                                ],
                                children: &[],
                            },
                            AmPartSpec {
                                name: "wingtop_right",
                                pivot: [-0.5, -7.0, 8.0],
                                rot: [0.0, 0.0873, 0.2182],
                                boxes: &[
                                    AmBox { u: 24.0, v: 109.0, pos: [-33.0, -11.0, 0.0], size: [33.0, 19.0, 0.0], inflate: 0.0, mirror: true },
                                ],
                                children: &[],
                            },
                            AmPartSpec {
                                name: "wingbottom_left",
                                pivot: [0.5, -6.0, 8.0],
                                rot: [0.0, -0.0873, -0.2182],
                                boxes: &[],
                                children: &[
                                    AmPartSpec {
                                        name: "wingbottom_left_r1",
                                        pivot: [0.0, 0.0, 0.0],
                                        rot: [0.0436, 0.0, 0.829],
                                        boxes: &[
                                            AmBox { u: 24.0, v: 109.0, pos: [0.0, -11.0, 0.0], size: [33.0, 19.0, 0.0], inflate: 0.0, mirror: false },
                                        ],
                                        children: &[],
                                    },
                                ],
                            },
                            AmPartSpec {
                                name: "wingbottom_right",
                                pivot: [-0.5, -6.0, 8.0],
                                rot: [0.0, 0.0873, 0.2182],
                                boxes: &[],
                                children: &[
                                    AmPartSpec {
                                        name: "wingbottom_right_r1",
                                        pivot: [0.0, 0.0, 0.0],
                                        rot: [0.0436, 0.0, -0.829],
                                        boxes: &[
                                            AmBox { u: 24.0, v: 109.0, pos: [-33.0, -11.0, 0.0], size: [33.0, 19.0, 0.0], inflate: 0.0, mirror: true },
                                        ],
                                        children: &[],
                                    },
                                ],
                            },
                            AmPartSpec {
                                name: "shoulder_left",
                                pivot: [16.0, -11.0, 0.0],
                                rot: [0.0, 0.0, 0.0],
                                boxes: &[
                                    AmBox { u: 0.0, v: 60.0, pos: [-4.0, -6.0, -6.0], size: [12.0, 12.0, 12.0], inflate: 0.0, mirror: false },
                                ],
                                children: &[
                                    AmPartSpec {
                                        name: "shoulderspikes_left",
                                        pivot: [6.5, -4.0, 0.0],
                                        rot: [0.0, 0.0, 0.0],
                                        boxes: &[
                                            AmBox { u: 101.0, v: 101.0, pos: [-6.5, -8.0, 0.0], size: [13.0, 16.0, 0.0], inflate: 0.0, mirror: false },
                                        ],
                                        children: &[],
                                    },
                                    AmPartSpec {
                                        name: "arm_left",
                                        pivot: [1.1, 6.0, 2.0],
                                        rot: [0.0, 0.0, 0.0],
                                        boxes: &[
                                            AmBox { u: 71.0, v: 21.0, pos: [-5.0, 0.0, -7.0], size: [10.0, 11.0, 10.0], inflate: 0.0, mirror: false },
                                        ],
                                        children: &[
                                            AmPartSpec {
                                                name: "hand_left",
                                                pivot: [0.0, 11.0, 0.0],
                                                rot: [0.0, 0.0, 0.0],
                                                boxes: &[
                                                    AmBox { u: 0.0, v: 85.0, pos: [-4.0, 0.0, -7.0], size: [8.0, 12.0, 10.0], inflate: 0.0, mirror: false },
                                                ],
                                                children: &[],
                                            },
                                        ],
                                    },
                                ],
                            },
                            AmPartSpec {
                                name: "shoulder_right",
                                pivot: [-16.0, -11.0, 0.0],
                                rot: [0.0, 0.0, 0.0],
                                boxes: &[
                                    AmBox { u: 0.0, v: 60.0, pos: [-8.0, -6.0, -6.0], size: [12.0, 12.0, 12.0], inflate: 0.0, mirror: true },
                                ],
                                children: &[
                                    AmPartSpec {
                                        name: "shoulderspikes_right",
                                        pivot: [-6.5, -4.0, 0.0],
                                        rot: [0.0, 0.0, 0.0],
                                        boxes: &[
                                            AmBox { u: 101.0, v: 101.0, pos: [-6.5, -8.0, 0.0], size: [13.0, 16.0, 0.0], inflate: 0.0, mirror: true },
                                        ],
                                        children: &[],
                                    },
                                    AmPartSpec {
                                        name: "arm_right",
                                        pivot: [-1.2, 6.0, 2.0],
                                        rot: [0.0, 0.0, 0.0],
                                        boxes: &[
                                            AmBox { u: 71.0, v: 21.0, pos: [-5.0, 0.0, -7.0], size: [10.0, 11.0, 10.0], inflate: 0.0, mirror: true },
                                        ],
                                        children: &[
                                            AmPartSpec {
                                                name: "hand_right",
                                                pivot: [0.0, 11.0, 0.0],
                                                rot: [0.0, 0.0, 0.0],
                                                boxes: &[
                                                    AmBox { u: 0.0, v: 85.0, pos: [-4.0, 0.0, -7.0], size: [8.0, 12.0, 10.0], inflate: 0.0, mirror: true },
                                                ],
                                                children: &[],
                                            },
                                        ],
                                    },
                                ],
                            },
                            AmPartSpec {
                                name: "head",
                                pivot: [0.0, -14.0, -1.0],
                                rot: [0.0, 0.0, 0.0],
                                boxes: &[
                                    AmBox { u: 82.0, v: 43.0, pos: [-5.0, -5.0, -5.0], size: [10.0, 5.0, 10.0], inflate: 0.0, mirror: false },
                                ],
                                children: &[
                                    AmPartSpec {
                                        name: "antenna_left",
                                        pivot: [2.0, -5.0, -5.0],
                                        rot: [-0.829, 0.0, 0.0],
                                        boxes: &[
                                            AmBox { u: 102.0, v: 59.0, pos: [-1.0, -20.0, 0.0], size: [6.0, 20.0, 0.0], inflate: 0.0, mirror: false },
                                        ],
                                        children: &[],
                                    },
                                    AmPartSpec {
                                        name: "antenna_right",
                                        pivot: [-2.0, -5.0, -5.0],
                                        rot: [-0.829, 0.0, 0.0],
                                        boxes: &[
                                            AmBox { u: 102.0, v: 59.0, pos: [-5.0, -20.0, 0.0], size: [6.0, 20.0, 0.0], inflate: 0.0, mirror: true },
                                        ],
                                        children: &[],
                                    },
                                    AmPartSpec {
                                        name: "proboscis",
                                        pivot: [0.0, -1.0, -6.0],
                                        rot: [0.0, 0.0, 0.0],
                                        boxes: &[],
                                        children: &[
                                            AmPartSpec {
                                                name: "proboscis_r1",
                                                pivot: [0.0, -1.0, 1.0],
                                                rot: [0.3054, 0.0, 0.0],
                                                boxes: &[
                                                    AmBox { u: 37.0, v: 86.0, pos: [-1.0, 0.0, -15.0], size: [2.0, 1.0, 15.0], inflate: 0.0, mirror: false },
                                                ],
                                                children: &[],
                                            },
                                        ],
                                    },
                                ],
                            },
                        ],
                    },
                ],
            },
        ],
    },
];

static MODEL_WARPED_TOAD_TEX: [f32; 2] = [128.0, 128.0];
static MODEL_WARPED_TOAD: &[AmPartSpec] = &[
    AmPartSpec {
        name: "root",
        pivot: [0.0, 24.0, 0.0],
        rot: [0.0, 0.0, 0.0],
        boxes: &[],
        children: &[
            AmPartSpec {
                name: "body",
                pivot: [0.0, -8.0, 1.0],
                rot: [0.0, 0.0, 0.0],
                boxes: &[
                    AmBox { u: 0.0, v: 24.0, pos: [-7.0, -2.0, -12.0], size: [14.0, 7.0, 11.0], inflate: -0.001, mirror: false },
                    AmBox { u: 0.0, v: 43.0, pos: [-7.0, 0.0, -12.0], size: [14.0, 0.0, 11.0], inflate: 0.0, mirror: false },
                    AmBox { u: 0.0, v: 0.0, pos: [-7.0, -6.0, -1.0], size: [14.0, 11.0, 12.0], inflate: -0.001, mirror: false },
                ],
                children: &[
                    AmPartSpec {
                        name: "tongue",
                        pivot: [0.0, -1.0, -1.0],
                        rot: [0.0, 0.0, 0.0],
                        boxes: &[
                            AmBox { u: 0.0, v: 55.0, pos: [-4.0, 0.0, -10.0], size: [8.0, 0.0, 10.0], inflate: 0.0, mirror: false },
                        ],
                        children: &[],
                    },
                    AmPartSpec {
                        name: "left_arm",
                        pivot: [6.4, 2.0, -4.0],
                        rot: [0.0, 0.0, 0.0],
                        boxes: &[
                            AmBox { u: 50.0, v: 69.0, pos: [-1.0, -1.01, -2.0], size: [3.0, 7.0, 4.0], inflate: 0.0, mirror: false },
                            AmBox { u: 27.0, v: 55.0, pos: [-4.0, 6.0, -3.0], size: [6.0, 0.0, 5.0], inflate: 0.0, mirror: false },
                        ],
                        children: &[],
                    },
                    AmPartSpec {
                        name: "right_arm",
                        pivot: [-6.4, 2.0, -4.0],
                        rot: [0.0, 0.0, 0.0],
                        boxes: &[
                            AmBox { u: 50.0, v: 69.0, pos: [-2.0, -1.01, -2.0], size: [3.0, 7.0, 4.0], inflate: 0.0, mirror: true },
                            AmBox { u: 27.0, v: 55.0, pos: [-2.0, 6.0, -3.0], size: [6.0, 0.0, 5.0], inflate: 0.0, mirror: true },
                        ],
                        children: &[],
                    },
                    AmPartSpec {
                        name: "sac",
                        pivot: [0.0, 5.0, -1.0],
                        rot: [0.0, 0.0, 0.0],
                        boxes: &[
                            AmBox { u: 42.0, v: 13.0, pos: [-7.0, -5.0, -11.0], size: [14.0, 5.0, 11.0], inflate: -0.1, mirror: false },
                        ],
                        children: &[],
                    },
                    AmPartSpec {
                        name: "left_gland",
                        pivot: [5.0, -5.0, 3.1],
                        rot: [0.0, 0.0, 0.0],
                        boxes: &[
                            AmBox { u: 0.0, v: 66.0, pos: [-2.0, -2.0, -4.0], size: [5.0, 4.0, 8.0], inflate: 0.0, mirror: false },
                        ],
                        children: &[],
                    },
                    AmPartSpec {
                        name: "right_gland",
                        pivot: [-5.0, -5.0, 3.1],
                        rot: [0.0, 0.0, 0.0],
                        boxes: &[
                            AmBox { u: 0.0, v: 66.0, pos: [-3.0, -2.0, -4.0], size: [5.0, 4.0, 8.0], inflate: 0.0, mirror: true },
                        ],
                        children: &[],
                    },
                    AmPartSpec {
                        name: "left_leg",
                        pivot: [6.0, 1.5, 8.0],
                        rot: [0.0, 0.0, 0.0],
                        boxes: &[
                            AmBox { u: 40.0, v: 50.0, pos: [-4.0, -1.0, -6.0], size: [6.0, 7.0, 11.0], inflate: 0.0, mirror: false },
                        ],
                        children: &[
                            AmPartSpec {
                                name: "left_foot_pivot",
                                pivot: [0.0, 5.5, -3.0],
                                rot: [0.0, 0.0, 0.0],
                                boxes: &[],
                                children: &[
                                    AmPartSpec {
                                        name: "left_foot",
                                        pivot: [0.0, 0.0, 0.0],
                                        rot: [0.0, 0.0, 0.0],
                                        boxes: &[
                                            AmBox { u: 64.0, v: 50.0, pos: [-2.0, 0.0, -2.0], size: [10.0, 1.0, 4.0], inflate: 0.0, mirror: false },
                                        ],
                                        children: &[],
                                    },
                                ],
                            },
                        ],
                    },
                    AmPartSpec {
                        name: "right_leg",
                        pivot: [-6.0, 1.5, 8.0],
                        rot: [0.0, 0.0, 0.0],
                        boxes: &[
                            AmBox { u: 40.0, v: 50.0, pos: [-2.0, -1.0, -6.0], size: [6.0, 7.0, 11.0], inflate: 0.0, mirror: true },
                        ],
                        children: &[
                            AmPartSpec {
                                name: "right_foot_pivot",
                                pivot: [0.0, 5.5, -3.0],
                                rot: [0.0, 0.0, 0.0],
                                boxes: &[],
                                children: &[
                                    AmPartSpec {
                                        name: "right_foot",
                                        pivot: [0.0, 0.0, 0.0],
                                        rot: [0.0, 0.0, 0.0],
                                        boxes: &[
                                            AmBox { u: 64.0, v: 50.0, pos: [-8.0, 0.0, -2.0], size: [10.0, 1.0, 4.0], inflate: 0.0, mirror: true },
                                        ],
                                        children: &[],
                                    },
                                ],
                            },
                        ],
                    },
                    AmPartSpec {
                        name: "head",
                        pivot: [0.0, -2.0, -3.0],
                        rot: [0.0, 0.0, 0.0],
                        boxes: &[
                            AmBox { u: 40.0, v: 32.0, pos: [-7.0, -4.0, -9.0], size: [14.0, 6.0, 11.0], inflate: 0.0, mirror: false },
                            AmBox { u: 41.0, v: 0.0, pos: [-7.0, -1.0, -9.0], size: [14.0, 0.0, 11.0], inflate: 0.0, mirror: false },
                        ],
                        children: &[
                            AmPartSpec {
                                name: "left_eye",
                                pivot: [7.0, -4.0, -6.0],
                                rot: [0.0, 0.0, 0.0],
                                boxes: &[
                                    AmBox { u: 27.0, v: 69.0, pos: [-5.0, -2.0, 0.0], size: [5.0, 2.0, 6.0], inflate: 0.0, mirror: false },
                                    AmBox { u: 19.0, v: 66.0, pos: [-2.0, -4.0, 0.0], size: [2.0, 2.0, 4.0], inflate: 0.0, mirror: false },
                                ],
                                children: &[],
                            },
                            AmPartSpec {
                                name: "right_eye",
                                pivot: [-7.0, -4.0, -6.0],
                                rot: [0.0, 0.0, 0.0],
                                boxes: &[
                                    AmBox { u: 27.0, v: 69.0, pos: [0.0, -2.0, 0.0], size: [5.0, 2.0, 6.0], inflate: 0.0, mirror: true },
                                    AmBox { u: 19.0, v: 66.0, pos: [0.0, -4.0, 0.0], size: [2.0, 2.0, 4.0], inflate: 0.0, mirror: true },
                                ],
                                children: &[],
                            },
                        ],
                    },
                ],
            },
        ],
    },
];

pub fn is_pack2_citadel_type(id: &str) -> bool {
    matches!(id,
        "alexsmobs:anteater"
        | "alexsmobs:bison"
        | "alexsmobs:bunfungus"
        | "alexsmobs:cachalot_whale"
        | "alexsmobs:capuchin_monkey"
        | "alexsmobs:crocodile"
        | "alexsmobs:elephant"
        | "alexsmobs:emu"
        | "alexsmobs:enderiophage"
        | "alexsmobs:farseer"
        | "alexsmobs:frilled_shark"
        | "alexsmobs:froststalker"
        | "alexsmobs:gazelle"
        | "alexsmobs:gelada_monkey"
        | "alexsmobs:gorilla"
        | "alexsmobs:guster"
        | "alexsmobs:kangaroo"
        | "alexsmobs:moose"
        | "alexsmobs:orca"
        | "alexsmobs:potoo"
        | "alexsmobs:rhinoceros"
        | "alexsmobs:sea_bear"
        | "alexsmobs:shoebill"
        | "alexsmobs:skelewag"
        | "alexsmobs:snow_leopard"
        | "alexsmobs:straddler"
        | "alexsmobs:tasmanian_devil"
        | "alexsmobs:tiger"
        | "alexsmobs:tusklin"
        | "alexsmobs:warped_mosco"
        | "alexsmobs:warped_toad"
    )
}

pub fn override_dimensions_pack2(id: &str) -> Option<(f64, f64, f64)> {
    match id {
        "alexsmobs:anteater" => Some((0.9, 0.9, 0.7)),
        "alexsmobs:bison" => Some((1.6, 1.5, 1.2)),
        "alexsmobs:bunfungus" => Some((1.1, 2.0, 1.7)),
        "alexsmobs:cachalot_whale" => Some((4.0, 4.0, 2.2)),
        "alexsmobs:capuchin_monkey" => Some((0.65, 0.8, 0.65)),
        "alexsmobs:crocodile" => Some((1.7, 0.85, 0.65)),
        "alexsmobs:elephant" => Some((2.6, 3.2, 2.4)),
        "alexsmobs:emu" => Some((0.85, 1.8, 1.5)),
        "alexsmobs:enderiophage" => Some((0.9, 1.4, 1.1)),
        "alexsmobs:farseer" => Some((0.95, 2.5, 2.1)),
        "alexsmobs:frilled_shark" => Some((1.2, 0.55, 0.3)),
        "alexsmobs:froststalker" => Some((0.85, 1.35, 1.1)),
        "alexsmobs:gazelle" => Some((0.7, 1.35, 1.1)),
        "alexsmobs:gelada_monkey" => Some((0.85, 1.1, 0.9)),
        "alexsmobs:gorilla" => Some((1.25, 1.5, 1.2)),
        "alexsmobs:guster" => Some((1.0, 2.2, 1.6)),
        "alexsmobs:kangaroo" => Some((0.85, 1.65, 1.4)),
        "alexsmobs:moose" => Some((1.6, 2.4, 2.0)),
        "alexsmobs:orca" => Some((3.2, 2.2, 1.4)),
        "alexsmobs:potoo" => Some((0.55, 0.6, 0.45)),
        "alexsmobs:rhinoceros" => Some((1.8, 1.7, 1.3)),
        "alexsmobs:sea_bear" => Some((1.8, 1.5, 1.0)),
        "alexsmobs:shoebill" => Some((0.65, 1.35, 1.15)),
        "alexsmobs:skelewag" => Some((1.4, 0.9, 0.5)),
        "alexsmobs:snow_leopard" => Some((0.95, 0.85, 0.65)),
        "alexsmobs:straddler" => Some((1.1, 2.2, 1.8)),
        "alexsmobs:tasmanian_devil" => Some((0.65, 0.55, 0.4)),
        "alexsmobs:tiger" => Some((1.25, 1.05, 0.85)),
        "alexsmobs:tusklin" => Some((1.5, 1.3, 1.0)),
        "alexsmobs:warped_mosco" => Some((1.9, 3.3, 2.7)),
        "alexsmobs:warped_toad" => Some((1.3, 1.1, 0.75)),
        _ => None,
    }
}

pub fn model(id: &str) -> Option<Arc<Part>> {
    static CACHE: OnceLock<HashMap<&'static str, Arc<Part>>> = OnceLock::new();
    let cache = CACHE.get_or_init(|| {
        let mut m: HashMap<&'static str, Arc<Part>> = HashMap::new();
        m.insert("alexsmobs:anteater", Arc::new(build_am_root(MODEL_ANTEATER, MODEL_ANTEATER_TEX)));
        m.insert("alexsmobs:bison", Arc::new(build_am_root(MODEL_BISON, MODEL_BISON_TEX)));
        m.insert("alexsmobs:bunfungus", Arc::new(build_am_root(MODEL_BUNFUNGUS, MODEL_BUNFUNGUS_TEX)));
        m.insert("alexsmobs:cachalot_whale", Arc::new(build_am_root(MODEL_CACHALOT_WHALE, MODEL_CACHALOT_WHALE_TEX)));
        m.insert("alexsmobs:capuchin_monkey", Arc::new(build_am_root(MODEL_CAPUCHIN_MONKEY, MODEL_CAPUCHIN_MONKEY_TEX)));
        m.insert("alexsmobs:crocodile", Arc::new(build_am_root(MODEL_CROCODILE, MODEL_CROCODILE_TEX)));
        m.insert("alexsmobs:elephant", Arc::new(build_am_root(MODEL_ELEPHANT, MODEL_ELEPHANT_TEX)));
        m.insert("alexsmobs:emu", Arc::new(build_am_root(MODEL_EMU, MODEL_EMU_TEX)));
        m.insert("alexsmobs:enderiophage", Arc::new(build_am_root(MODEL_ENDERIOPHAGE, MODEL_ENDERIOPHAGE_TEX)));
        m.insert("alexsmobs:farseer", Arc::new(build_am_root(MODEL_FARSEER, MODEL_FARSEER_TEX)));
        m.insert("alexsmobs:frilled_shark", Arc::new(build_am_root(MODEL_FRILLED_SHARK, MODEL_FRILLED_SHARK_TEX)));
        m.insert("alexsmobs:froststalker", Arc::new(build_am_root(MODEL_FROSTSTALKER, MODEL_FROSTSTALKER_TEX)));
        m.insert("alexsmobs:gazelle", Arc::new(build_am_root(MODEL_GAZELLE, MODEL_GAZELLE_TEX)));
        m.insert("alexsmobs:gelada_monkey", Arc::new(build_am_root(MODEL_GELADA_MONKEY, MODEL_GELADA_MONKEY_TEX)));
        m.insert("alexsmobs:gorilla", Arc::new(build_am_root(MODEL_GORILLA, MODEL_GORILLA_TEX)));
        m.insert("alexsmobs:guster", Arc::new(build_am_root(MODEL_GUSTER, MODEL_GUSTER_TEX)));
        m.insert("alexsmobs:kangaroo", Arc::new(build_am_root(MODEL_KANGAROO, MODEL_KANGAROO_TEX)));
        m.insert("alexsmobs:moose", Arc::new(build_am_root(MODEL_MOOSE, MODEL_MOOSE_TEX)));
        m.insert("alexsmobs:orca", Arc::new(build_am_root(MODEL_ORCA, MODEL_ORCA_TEX)));
        m.insert("alexsmobs:potoo", Arc::new(build_am_root(MODEL_POTOO, MODEL_POTOO_TEX)));
        m.insert("alexsmobs:rhinoceros", Arc::new(build_am_root(MODEL_RHINOCEROS, MODEL_RHINOCEROS_TEX)));
        m.insert("alexsmobs:sea_bear", Arc::new(build_am_root(MODEL_SEA_BEAR, MODEL_SEA_BEAR_TEX)));
        m.insert("alexsmobs:shoebill", Arc::new(build_am_root(MODEL_SHOEBILL, MODEL_SHOEBILL_TEX)));
        m.insert("alexsmobs:skelewag", Arc::new(build_am_root(MODEL_SKELEWAG, MODEL_SKELEWAG_TEX)));
        m.insert("alexsmobs:snow_leopard", Arc::new(build_am_root(MODEL_SNOW_LEOPARD, MODEL_SNOW_LEOPARD_TEX)));
        m.insert("alexsmobs:straddler", Arc::new(build_am_root(MODEL_STRADDLER, MODEL_STRADDLER_TEX)));
        m.insert("alexsmobs:tasmanian_devil", Arc::new(build_am_root(MODEL_TASMANIAN_DEVIL, MODEL_TASMANIAN_DEVIL_TEX)));
        m.insert("alexsmobs:tiger", Arc::new(build_am_root(MODEL_TIGER, MODEL_TIGER_TEX)));
        m.insert("alexsmobs:tusklin", Arc::new(build_am_root(MODEL_TUSKLIN, MODEL_TUSKLIN_TEX)));
        m.insert("alexsmobs:warped_mosco", Arc::new(build_am_root(MODEL_WARPED_MOSCO, MODEL_WARPED_MOSCO_TEX)));
        m.insert("alexsmobs:warped_toad", Arc::new(build_am_root(MODEL_WARPED_TOAD, MODEL_WARPED_TOAD_TEX)));
        m
    });
    cache.get(id).cloned()
}

pub fn body(m: &Mob) -> Option<(&'static str, &'static str)> {
    match m.kind.id.as_str() {
        "alexsmobs:anteater" => Some(("alexsmobs:anteater#main", "alexsmobs:entity/anteater")),
        "alexsmobs:bison" => Some(("alexsmobs:bison#main", if m.is_baby() { "alexsmobs:entity/bison_baby" } else { "alexsmobs:entity/bison" })),
        "alexsmobs:bunfungus" => Some(("alexsmobs:bunfungus#main", "alexsmobs:entity/bunfungus")),
        "alexsmobs:cachalot_whale" => Some(("alexsmobs:cachalot_whale#main", "alexsmobs:entity/cachalot/cachalot_whale")),
        "alexsmobs:capuchin_monkey" => Some(("alexsmobs:capuchin_monkey#main", "alexsmobs:entity/capuchin_monkey_0")),
        "alexsmobs:crocodile" => Some(("alexsmobs:crocodile#main", "alexsmobs:entity/crocodile_0")),
        "alexsmobs:elephant" => Some(("alexsmobs:elephant#main", if m.extra.flag { "alexsmobs:entity/elephant/elephant_tusks" } else { "alexsmobs:entity/elephant/elephant" })),
        "alexsmobs:emu" => Some(("alexsmobs:emu#main", "alexsmobs:entity/emu")),
        "alexsmobs:enderiophage" => Some(("alexsmobs:enderiophage#main", "alexsmobs:entity/enderiophage")),
        "alexsmobs:farseer" => Some(("alexsmobs:farseer#main", "alexsmobs:entity/farseer/farseer")),
        "alexsmobs:frilled_shark" => Some(("alexsmobs:frilled_shark#main", "alexsmobs:entity/frilled_shark")),
        "alexsmobs:froststalker" => Some(("alexsmobs:froststalker#main", "alexsmobs:entity/froststalker")),
        "alexsmobs:gazelle" => Some(("alexsmobs:gazelle#main", "alexsmobs:entity/gazelle")),
        "alexsmobs:gelada_monkey" => Some(("alexsmobs:gelada_monkey#main", "alexsmobs:entity/gelada_monkey")),
        "alexsmobs:gorilla" => Some(("alexsmobs:gorilla#main", "alexsmobs:entity/gorilla")),
        "alexsmobs:guster" => Some(("alexsmobs:guster#main", "alexsmobs:entity/guster")),
        "alexsmobs:kangaroo" => Some(("alexsmobs:kangaroo#main", "alexsmobs:entity/kangaroo")),
        "alexsmobs:moose" => Some(("alexsmobs:moose#main", if m.is_baby() { "alexsmobs:entity/moose" } else { "alexsmobs:entity/moose_antlered" })),
        "alexsmobs:orca" => Some(("alexsmobs:orca#main", "alexsmobs:entity/orca_ne")),
        "alexsmobs:potoo" => Some(("alexsmobs:potoo#main", "alexsmobs:entity/potoo")),
        "alexsmobs:rhinoceros" => Some(("alexsmobs:rhinoceros#main", "alexsmobs:entity/rhinoceros")),
        "alexsmobs:sea_bear" => Some(("alexsmobs:sea_bear#main", "alexsmobs:entity/sea_bear")),
        "alexsmobs:shoebill" => Some(("alexsmobs:shoebill#main", "alexsmobs:entity/shoebill")),
        "alexsmobs:skelewag" => Some(("alexsmobs:skelewag#main", "alexsmobs:entity/skelewag_0")),
        "alexsmobs:snow_leopard" => Some(("alexsmobs:snow_leopard#main", "alexsmobs:entity/snow_leopard")),
        "alexsmobs:straddler" => Some(("alexsmobs:straddler#main", "alexsmobs:entity/straddler")),
        "alexsmobs:tasmanian_devil" => Some(("alexsmobs:tasmanian_devil#main", "alexsmobs:entity/tasmanian_devil")),
        "alexsmobs:tiger" => Some(("alexsmobs:tiger#main", "alexsmobs:entity/tiger/tiger")),
        "alexsmobs:tusklin" => Some(("alexsmobs:tusklin#main", "alexsmobs:entity/tusklin")),
        "alexsmobs:warped_mosco" => Some(("alexsmobs:warped_mosco#main", "alexsmobs:entity/warped_mosco")),
        "alexsmobs:warped_toad" => Some(("alexsmobs:warped_toad#main", "alexsmobs:entity/warped_toad")),
        _ => None,
    }
}
