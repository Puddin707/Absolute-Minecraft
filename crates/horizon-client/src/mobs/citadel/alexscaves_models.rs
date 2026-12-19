//! Citadel 3D models, 3D armor meshes, RenderLayers & animations for Alex's Caves (`alexscaves`).
//! Extracted 1:1 from the compiled Java model classes (`AdvancedEntityModel` & `HumanoidModel` layers).

use super::{
    Poses, State, add_box, anim_progress, bob, face_target, flap, progress_rotation_prev, rad,
    swing, walk,
};
use crate::mobs::{Mob, Part};
use std::collections::HashMap;
use std::f32::consts::PI;
use std::sync::{Arc, OnceLock};

struct AcBox {
    u: f32,
    v: f32,
    pos: [f32; 3],
    size: [f32; 3],
    inflate: f32,
    mirror: bool,
}

struct AcPartSpec {
    name: &'static str,
    pivot: [f32; 3],
    rot: [f32; 3],
    boxes: &'static [AcBox],
    children: &'static [AcPartSpec],
}

fn build_ac_part(spec: &AcPartSpec, tex_size: [f32; 2]) -> Part {
    let mut polys = Vec::new();
    for b in spec.boxes {
        add_box(
            &mut polys,
            tex_size,
            b.pos,
            b.size,
            [b.u, b.v],
            b.inflate,
            b.mirror,
        );
    }
    let children = spec
        .children
        .iter()
        .map(|c| build_ac_part(c, tex_size))
        .collect();
    Part {
        name: spec.name.to_owned(),
        pose: [
            spec.pivot[0],
            spec.pivot[1],
            spec.pivot[2],
            spec.rot[0],
            spec.rot[1],
            spec.rot[2],
            1.0,
            1.0,
            1.0,
        ],
        polygons: polys,
        children,
    }
}

fn build_ac_root(roots: &[AcPartSpec], tex_size: [f32; 2]) -> Part {
    if roots.len() == 1 && roots[0].name == "root" {
        return build_ac_part(&roots[0], tex_size);
    }
    Part {
        name: "root".to_owned(),
        pose: [0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 1.0, 1.0, 1.0],
        polygons: Vec::new(),
        children: roots.iter().map(|r| build_ac_part(r, tex_size)).collect(),
    }
}

static CUBE_16_SPEC: &[AcPartSpec] = &[AcPartSpec {
    name: "body",
    pivot: [0.0, 16.0, 0.0],
    rot: [0.0, 0.0, 0.0],
    boxes: &[AcBox {
        u: 0.0,
        v: 0.0,
        pos: [-8.0, -8.0, -8.0],
        size: [16.0, 16.0, 16.0],
        inflate: 0.0,
        mirror: false,
    }],
    children: &[],
}];
static CUBE_16_FLAT_SPEC: &[AcPartSpec] = &[AcPartSpec {
    name: "body",
    pivot: [0.0, 23.0, 0.0],
    rot: [0.0, 0.0, 0.0],
    boxes: &[AcBox {
        u: 0.0,
        v: 0.0,
        pos: [-8.0, 0.0, -8.0],
        size: [16.0, 1.0, 16.0],
        inflate: 0.0,
        mirror: false,
    }],
    children: &[],
}];
static CUBE_12_SPEC: &[AcPartSpec] = &[AcPartSpec {
    name: "body",
    pivot: [0.0, 18.0, 0.0],
    rot: [0.0, 0.0, 0.0],
    boxes: &[AcBox {
        u: 0.0,
        v: 0.0,
        pos: [-6.0, -6.0, -6.0],
        size: [12.0, 12.0, 12.0],
        inflate: 0.0,
        mirror: false,
    }],
    children: &[],
}];
static CUBE_8_SPEC: &[AcPartSpec] = &[AcPartSpec {
    name: "body",
    pivot: [0.0, 20.0, 0.0],
    rot: [0.0, 0.0, 0.0],
    boxes: &[AcBox {
        u: 0.0,
        v: 0.0,
        pos: [-4.0, -4.0, -4.0],
        size: [8.0, 8.0, 8.0],
        inflate: 0.0,
        mirror: false,
    }],
    children: &[],
}];

static MODEL_ACBOATCHESTMODEL_TEX: [f32; 2] = [64.0, 64.0];
static MODEL_ACBOATCHESTMODEL: &[AcPartSpec] = &[AcPartSpec {
    name: "chest",
    pivot: [2.0, 24.0, 0.0],
    rot: [0.0, 0.0, 0.0],
    boxes: &[
        AcBox {
            u: 0.0,
            v: 18.0,
            pos: [-8.0, -7.0, -6.0],
            size: [12.0, 7.0, 12.0],
            inflate: 0.0,
            mirror: false,
        },
        AcBox {
            u: 0.0,
            v: 0.0,
            pos: [-8.0, -12.0, -6.0],
            size: [12.0, 5.0, 12.0],
            inflate: 0.0,
            mirror: false,
        },
        AcBox {
            u: 0.0,
            v: 1.0,
            pos: [-3.0, -9.0, -7.0],
            size: [2.0, 3.0, 1.0],
            inflate: 0.0,
            mirror: false,
        },
    ],
    children: &[],
}];

static MODEL_ATLATITANMODEL_TEX: [f32; 2] = [512.0, 512.0];
static MODEL_ATLATITANMODEL: &[AcPartSpec] = &[AcPartSpec {
    name: "root",
    pivot: [0.0, 24.0, 0.0],
    rot: [0.0, 0.0, 0.0],
    boxes: &[],
    children: &[AcPartSpec {
        name: "body",
        pivot: [0.0, 0.0, 0.0],
        rot: [0.0, 0.0, 0.0],
        boxes: &[],
        children: &[AcPartSpec {
            name: "hips",
            pivot: [0.0, -65.0, 0.5],
            rot: [0.0, 0.0, 0.0],
            boxes: &[AcBox {
                u: 230.0,
                v: 149.0,
                pos: [-19.0, -24.0, -3.5],
                size: [38.0, 48.0, 41.0],
                inflate: 0.0,
                mirror: false,
            }],
            children: &[
                AcPartSpec {
                    name: "tail",
                    pivot: [0.0, 6.5, 33.0],
                    rot: [0.0, 0.0, 0.0],
                    boxes: &[AcBox {
                        u: 0.0,
                        v: 246.0,
                        pos: [-12.0, -14.5, 2.5],
                        size: [24.0, 29.0, 49.0],
                        inflate: 0.0,
                        mirror: false,
                    }],
                    children: &[AcPartSpec {
                        name: "tail2",
                        pivot: [0.0, 1.5, 49.0],
                        rot: [0.0, 0.0, 0.0],
                        boxes: &[AcBox {
                            u: 245.0,
                            v: 238.0,
                            pos: [-8.0, -10.0, -6.5],
                            size: [16.0, 20.0, 57.0],
                            inflate: 0.0,
                            mirror: false,
                        }],
                        children: &[AcPartSpec {
                            name: "tail3",
                            pivot: [0.0, 0.5, 48.5],
                            rot: [0.0, 0.0, 0.0],
                            boxes: &[AcBox {
                                u: 138.0,
                                v: 174.0,
                                pos: [-5.0, -6.5, -14.0],
                                size: [10.0, 13.0, 72.0],
                                inflate: 0.0,
                                mirror: false,
                            }],
                            children: &[],
                        }],
                    }],
                },
                AcPartSpec {
                    name: "left_Leg",
                    pivot: [18.0, 12.0, 22.5],
                    rot: [0.0, 0.0, 0.0],
                    boxes: &[AcBox {
                        u: 139.0,
                        v: 0.0,
                        pos: [-9.5, -7.0, -15.0],
                        size: [19.0, 35.0, 27.0],
                        inflate: 0.0,
                        mirror: false,
                    }],
                    children: &[AcPartSpec {
                        name: "left_Foot",
                        pivot: [0.0, 23.0, 5.0],
                        rot: [0.0, 0.0, 0.0],
                        boxes: &[
                            AcBox {
                                u: 270.0,
                                v: 315.0,
                                pos: [-6.5, -5.0, -5.0],
                                size: [13.0, 35.0, 17.0],
                                inflate: 0.0,
                                mirror: false,
                            },
                            AcBox {
                                u: 153.0,
                                v: 149.0,
                                pos: [-6.5, 26.0, -9.0],
                                size: [13.0, 4.0, 4.0],
                                inflate: 0.25,
                                mirror: false,
                            },
                            AcBox {
                                u: 153.0,
                                v: 157.0,
                                pos: [-6.5, 26.0, -9.0],
                                size: [13.0, 4.0, 4.0],
                                inflate: 0.0,
                                mirror: false,
                            },
                        ],
                        children: &[],
                    }],
                },
                AcPartSpec {
                    name: "right_Leg",
                    pivot: [-18.0, 12.0, 22.5],
                    rot: [0.0, 0.0, 0.0],
                    boxes: &[AcBox {
                        u: 139.0,
                        v: 0.0,
                        pos: [-9.5, -7.0, -15.0],
                        size: [19.0, 35.0, 27.0],
                        inflate: 0.0,
                        mirror: true,
                    }],
                    children: &[AcPartSpec {
                        name: "right_Foot",
                        pivot: [0.0, 23.0, 5.0],
                        rot: [0.0, 0.0, 0.0],
                        boxes: &[
                            AcBox {
                                u: 270.0,
                                v: 315.0,
                                pos: [-6.5, -5.0, -5.0],
                                size: [13.0, 35.0, 17.0],
                                inflate: 0.0,
                                mirror: true,
                            },
                            AcBox {
                                u: 153.0,
                                v: 149.0,
                                pos: [-6.5, 26.0, -9.0],
                                size: [13.0, 4.0, 4.0],
                                inflate: 0.25,
                                mirror: true,
                            },
                            AcBox {
                                u: 153.0,
                                v: 157.0,
                                pos: [-6.5, 26.0, -9.0],
                                size: [13.0, 4.0, 4.0],
                                inflate: 0.0,
                                mirror: true,
                            },
                        ],
                        children: &[],
                    }],
                },
                AcPartSpec {
                    name: "chest",
                    pivot: [0.0, -9.0, 0.0],
                    rot: [0.0, 0.0, 0.0],
                    boxes: &[AcBox {
                        u: 0.0,
                        v: 123.0,
                        pos: [-24.0, -33.0, -56.5],
                        size: [48.0, 66.0, 57.0],
                        inflate: 0.01,
                        mirror: false,
                    }],
                    children: &[
                        AcPartSpec {
                            name: "right_Arm",
                            pivot: [-23.0, -3.0, -37.5],
                            rot: [0.0, 0.0, 0.0],
                            boxes: &[AcBox {
                                u: 0.0,
                                v: 0.0,
                                pos: [-13.0, -10.0, -11.0],
                                size: [14.0, 44.0, 21.0],
                                inflate: 0.0,
                                mirror: true,
                            }],
                            children: &[AcPartSpec {
                                name: "right_Hand",
                                pivot: [-3.0, 32.0, -9.0],
                                rot: [0.0, 0.0, 0.0],
                                boxes: &[
                                    AcBox {
                                        u: 264.0,
                                        v: 0.0,
                                        pos: [-15.0, -2.0, -2.75],
                                        size: [24.0, 47.0, 29.0],
                                        inflate: 0.0,
                                        mirror: true,
                                    },
                                    AcBox {
                                        u: 20.0,
                                        v: 238.0,
                                        pos: [-8.0, -2.0, -12.75],
                                        size: [0.0, 47.0, 10.0],
                                        inflate: 0.0,
                                        mirror: true,
                                    },
                                    AcBox {
                                        u: 20.0,
                                        v: 238.0,
                                        pos: [2.0, -2.0, -12.75],
                                        size: [0.0, 47.0, 10.0],
                                        inflate: 0.0,
                                        mirror: true,
                                    },
                                    AcBox {
                                        u: 49.0,
                                        v: 0.0,
                                        pos: [9.0, 37.0, 13.25],
                                        size: [8.0, 8.0, 8.0],
                                        inflate: 0.0,
                                        mirror: true,
                                    },
                                ],
                                children: &[
                                    AcPartSpec {
                                        name: "cube_r7",
                                        pivot: [8.9991, 25.5, -2.7496],
                                        rot: [0.0, -0.3927, 0.0],
                                        boxes: &[AcBox {
                                            u: 20.0,
                                            v: 236.0,
                                            pos: [0.0, -27.5, -10.0],
                                            size: [0.0, 47.0, 10.0],
                                            inflate: 0.0,
                                            mirror: true,
                                        }],
                                        children: &[],
                                    },
                                    AcPartSpec {
                                        name: "cube_r8",
                                        pivot: [-15.0, 25.5, -2.75],
                                        rot: [0.0, 0.3927, 0.0],
                                        boxes: &[AcBox {
                                            u: 20.0,
                                            v: 236.0,
                                            pos: [0.0, -27.5, -10.0],
                                            size: [0.0, 47.0, 10.0],
                                            inflate: 0.0,
                                            mirror: true,
                                        }],
                                        children: &[],
                                    },
                                ],
                            }],
                        },
                        AcPartSpec {
                            name: "left_Arm",
                            pivot: [23.0, -3.0, -37.5],
                            rot: [0.0, 0.0, 0.0],
                            boxes: &[AcBox {
                                u: 0.0,
                                v: 0.0,
                                pos: [-1.0, -10.0, -11.0],
                                size: [14.0, 44.0, 21.0],
                                inflate: 0.0,
                                mirror: false,
                            }],
                            children: &[AcPartSpec {
                                name: "left_Hand",
                                pivot: [3.0, 32.0, -9.0],
                                rot: [0.0, 0.0, 0.0],
                                boxes: &[
                                    AcBox {
                                        u: 264.0,
                                        v: 0.0,
                                        pos: [-9.0, -2.0, -2.75],
                                        size: [24.0, 47.0, 29.0],
                                        inflate: 0.0,
                                        mirror: false,
                                    },
                                    AcBox {
                                        u: 20.0,
                                        v: 238.0,
                                        pos: [8.0, -2.0, -12.75],
                                        size: [0.0, 47.0, 10.0],
                                        inflate: 0.0,
                                        mirror: false,
                                    },
                                    AcBox {
                                        u: 20.0,
                                        v: 238.0,
                                        pos: [-2.0, -2.0, -12.75],
                                        size: [0.0, 47.0, 10.0],
                                        inflate: 0.0,
                                        mirror: false,
                                    },
                                    AcBox {
                                        u: 49.0,
                                        v: 0.0,
                                        pos: [-17.0, 37.0, 13.25],
                                        size: [8.0, 8.0, 8.0],
                                        inflate: 0.0,
                                        mirror: false,
                                    },
                                ],
                                children: &[
                                    AcPartSpec {
                                        name: "cube_r9",
                                        pivot: [-8.9991, 25.5, -2.7496],
                                        rot: [0.0, 0.3927, 0.0],
                                        boxes: &[AcBox {
                                            u: 20.0,
                                            v: 236.0,
                                            pos: [0.0, -27.5, -10.0],
                                            size: [0.0, 47.0, 10.0],
                                            inflate: 0.0,
                                            mirror: false,
                                        }],
                                        children: &[],
                                    },
                                    AcPartSpec {
                                        name: "cube_r10",
                                        pivot: [15.0, 25.5, -2.75],
                                        rot: [0.0, -0.3927, 0.0],
                                        boxes: &[AcBox {
                                            u: 20.0,
                                            v: 236.0,
                                            pos: [0.0, -27.5, -10.0],
                                            size: [0.0, 47.0, 10.0],
                                            inflate: 0.0,
                                            mirror: false,
                                        }],
                                        children: &[],
                                    },
                                ],
                            }],
                        },
                        AcPartSpec {
                            name: "neck",
                            pivot: [0.5, -31.0, -33.0],
                            rot: [0.0, 0.0, 0.0],
                            boxes: &[AcBox {
                                u: 0.0,
                                v: 0.0,
                                pos: [-13.5, -14.0, -76.5],
                                size: [26.0, 36.0, 87.0],
                                inflate: 0.0,
                                mirror: false,
                            }],
                            children: &[AcPartSpec {
                                name: "neck2",
                                pivot: [-0.5, -6.0, -75.5],
                                rot: [0.0, 0.0, 0.0],
                                boxes: &[AcBox {
                                    u: 153.0,
                                    v: 44.0,
                                    pos: [-8.0, -2.0, -80.0],
                                    size: [16.0, 26.0, 79.0],
                                    inflate: 0.0,
                                    mirror: false,
                                }],
                                children: &[
                                    AcPartSpec {
                                        name: "head",
                                        pivot: [0.8, 8.0, -75.0],
                                        rot: [0.0, 0.0, 0.0],
                                        boxes: &[
                                            AcBox {
                                                u: 198.0,
                                                v: 315.0,
                                                pos: [-9.8, -4.0, -15.0],
                                                size: [18.0, 22.0, 18.0],
                                                inflate: 0.0,
                                                mirror: false,
                                            },
                                            AcBox {
                                                u: 0.0,
                                                v: 324.0,
                                                pos: [-5.8, -13.0, -23.0],
                                                size: [10.0, 20.0, 20.0],
                                                inflate: 0.0,
                                                mirror: false,
                                            },
                                            AcBox {
                                                u: 264.0,
                                                v: 76.0,
                                                pos: [-11.8, 6.0, -28.0],
                                                size: [22.0, 7.0, 21.0],
                                                inflate: 0.0,
                                                mirror: false,
                                            },
                                            AcBox {
                                                u: 0.0,
                                                v: 65.0,
                                                pos: [-11.3, 11.0, -27.5],
                                                size: [21.0, 6.0, 13.0],
                                                inflate: 0.0,
                                                mirror: false,
                                            },
                                        ],
                                        children: &[AcPartSpec {
                                            name: "jaw",
                                            pivot: [-0.8, 10.5, -8.5],
                                            rot: [0.0, 0.0, 0.0],
                                            boxes: &[
                                                AcBox {
                                                    u: 331.0,
                                                    v: 83.0,
                                                    pos: [-11.0, -1.5, -19.5],
                                                    size: [22.0, 9.0, 21.0],
                                                    inflate: -0.01,
                                                    mirror: false,
                                                },
                                                AcBox {
                                                    u: 360.0,
                                                    v: 0.0,
                                                    pos: [-11.0, 3.0, -19.5],
                                                    size: [22.0, 2.0, 17.0],
                                                    inflate: -0.001,
                                                    mirror: false,
                                                },
                                            ],
                                            children: &[],
                                        }],
                                    },
                                    AcPartSpec {
                                        name: "dewlap",
                                        pivot: [0.0, 24.0, -57.5],
                                        rot: [0.0, 0.0, 0.0],
                                        boxes: &[AcBox {
                                            u: 97.0,
                                            v: 194.0,
                                            pos: [0.0, -4.0, -32.5],
                                            size: [0.0, 26.0, 65.0],
                                            inflate: 0.0,
                                            mirror: false,
                                        }],
                                        children: &[],
                                    },
                                    AcPartSpec {
                                        name: "cube_r11",
                                        pivot: [-7.0, -2.0, -69.0],
                                        rot: [0.0, 0.0, -0.7854],
                                        boxes: &[
                                            AcBox {
                                                u: 227.0,
                                                v: 259.0,
                                                pos: [-4.0, -20.0, 19.0],
                                                size: [8.0, 24.0, 8.0],
                                                inflate: 0.0,
                                                mirror: true,
                                            },
                                            AcBox {
                                                u: 227.0,
                                                v: 259.0,
                                                pos: [-4.0, -20.0, 36.0],
                                                size: [8.0, 24.0, 8.0],
                                                inflate: 0.0,
                                                mirror: true,
                                            },
                                            AcBox {
                                                u: 139.0,
                                                v: 62.0,
                                                pos: [-4.0, -13.0, 1.0],
                                                size: [8.0, 17.0, 8.0],
                                                inflate: 0.0,
                                                mirror: true,
                                            },
                                            AcBox {
                                                u: 139.0,
                                                v: 62.0,
                                                pos: [-4.0, -8.0, 51.0],
                                                size: [8.0, 17.0, 8.0],
                                                inflate: 0.0,
                                                mirror: true,
                                            },
                                        ],
                                        children: &[],
                                    },
                                    AcPartSpec {
                                        name: "cube_r12",
                                        pivot: [7.0, -2.0, -69.0],
                                        rot: [0.0, 0.0, 0.7854],
                                        boxes: &[
                                            AcBox {
                                                u: 227.0,
                                                v: 259.0,
                                                pos: [-4.0, -20.0, 36.0],
                                                size: [8.0, 24.0, 8.0],
                                                inflate: 0.0,
                                                mirror: false,
                                            },
                                            AcBox {
                                                u: 227.0,
                                                v: 259.0,
                                                pos: [-4.0, -20.0, 19.0],
                                                size: [8.0, 24.0, 8.0],
                                                inflate: 0.0,
                                                mirror: false,
                                            },
                                            AcBox {
                                                u: 139.0,
                                                v: 62.0,
                                                pos: [-4.0, -13.0, 2.0],
                                                size: [8.0, 17.0, 8.0],
                                                inflate: 0.0,
                                                mirror: false,
                                            },
                                            AcBox {
                                                u: 139.0,
                                                v: 62.0,
                                                pos: [-4.0, -10.0, 51.0],
                                                size: [8.0, 17.0, 8.0],
                                                inflate: 0.0,
                                                mirror: false,
                                            },
                                        ],
                                        children: &[],
                                    },
                                ],
                            }],
                        },
                        AcPartSpec {
                            name: "cube_r1",
                            pivot: [-24.0, -33.0, -39.0],
                            rot: [0.0, 0.0, -0.7854],
                            boxes: &[AcBox {
                                u: 0.0,
                                v: 123.0,
                                pos: [-6.0, -23.0, 14.5],
                                size: [11.0, 38.0, 11.0],
                                inflate: 0.0,
                                mirror: true,
                            }],
                            children: &[],
                        },
                        AcPartSpec {
                            name: "cube_r2",
                            pivot: [-24.0, -33.0, -2.0],
                            rot: [-0.7854, 0.0, -0.7854],
                            boxes: &[AcBox {
                                u: 0.0,
                                v: 123.0,
                                pos: [-6.0, -15.0, 0.5],
                                size: [11.0, 38.0, 11.0],
                                inflate: 0.0,
                                mirror: true,
                            }],
                            children: &[],
                        },
                        AcPartSpec {
                            name: "cube_r3",
                            pivot: [24.0, -33.0, -2.0],
                            rot: [-0.7854, 0.0, 0.7854],
                            boxes: &[AcBox {
                                u: 0.0,
                                v: 123.0,
                                pos: [-5.0, -15.0, 0.5],
                                size: [11.0, 38.0, 11.0],
                                inflate: 0.0,
                                mirror: false,
                            }],
                            children: &[],
                        },
                        AcPartSpec {
                            name: "cube_r4",
                            pivot: [24.0, -33.0, -39.0],
                            rot: [0.0, 0.0, 0.7854],
                            boxes: &[AcBox {
                                u: 0.0,
                                v: 123.0,
                                pos: [-5.0, -23.0, 14.5],
                                size: [11.0, 38.0, 11.0],
                                inflate: 0.0,
                                mirror: false,
                            }],
                            children: &[],
                        },
                        AcPartSpec {
                            name: "cube_r5",
                            pivot: [-24.0, -33.0, -39.0],
                            rot: [0.3927, 0.0, -0.7854],
                            boxes: &[AcBox {
                                u: 146.0,
                                v: 285.0,
                                pos: [-7.0, -14.0, -6.5],
                                size: [13.0, 51.0, 13.0],
                                inflate: 0.0,
                                mirror: true,
                            }],
                            children: &[],
                        },
                        AcPartSpec {
                            name: "cube_r6",
                            pivot: [24.0, -33.0, -39.0],
                            rot: [0.3927, 0.0, 0.7854],
                            boxes: &[AcBox {
                                u: 146.0,
                                v: 285.0,
                                pos: [-6.0, -14.0, -6.5],
                                size: [13.0, 51.0, 13.0],
                                inflate: 0.0,
                                mirror: false,
                            }],
                            children: &[],
                        },
                    ],
                },
            ],
        }],
    }],
}];

static MODEL_BEHOLDERMODEL_TEX: [f32; 2] = [64.0, 64.0];
static MODEL_BEHOLDERMODEL: &[AcPartSpec] = &[AcPartSpec {
    name: "main",
    pivot: [0.0, 24.0, 0.0],
    rot: [0.0, 0.0, 0.0],
    boxes: &[],
    children: &[AcPartSpec {
        name: "stand",
        pivot: [0.0, 0.0, 0.0],
        rot: [0.0, 0.0, 0.0],
        boxes: &[
            AcBox {
                u: 20.0,
                v: 8.0,
                pos: [-2.0, -4.0, -2.0],
                size: [4.0, 4.0, 4.0],
                inflate: 0.0,
                mirror: false,
            },
            AcBox {
                u: 0.0,
                v: 0.0,
                pos: [0.0, -16.0, -8.0],
                size: [0.0, 14.0, 16.0],
                inflate: 0.0,
                mirror: false,
            },
        ],
        children: &[
            AcPartSpec {
                name: "cube_r1",
                pivot: [0.0, -10.0, 0.0],
                rot: [0.0, -1.5708, 0.0],
                boxes: &[AcBox {
                    u: 0.0,
                    v: 0.0,
                    pos: [0.0, -6.0, -8.0],
                    size: [0.0, 14.0, 16.0],
                    inflate: 0.0,
                    mirror: false,
                }],
                children: &[],
            },
            AcPartSpec {
                name: "eye",
                pivot: [0.0, -9.5, 0.0],
                rot: [0.0, 0.0, 0.0],
                boxes: &[AcBox {
                    u: 1.0,
                    v: 1.0,
                    pos: [-2.5, -2.5, -2.5],
                    size: [5.0, 5.0, 5.0],
                    inflate: 0.0,
                    mirror: false,
                }],
                children: &[],
            },
        ],
    }],
}];

static MODEL_BOUNDROIDMODEL_TEX: [f32; 2] = [128.0, 128.0];
static MODEL_BOUNDROIDMODEL: &[AcPartSpec] = &[AcPartSpec {
    name: "head",
    pivot: [0.0, 13.0, 0.0],
    rot: [0.0, 0.0, 0.0],
    boxes: &[
        AcBox {
            u: 0.0,
            v: 27.0,
            pos: [-6.0, 1.0, -6.0],
            size: [12.0, 5.0, 12.0],
            inflate: 0.0,
            mirror: false,
        },
        AcBox {
            u: 0.0,
            v: 0.0,
            pos: [-11.0, 6.0, -11.0],
            size: [22.0, 5.0, 22.0],
            inflate: 0.0,
            mirror: false,
        },
    ],
    children: &[
        AcPartSpec {
            name: "bump1",
            pivot: [0.0, -1.5, 0.0],
            rot: [0.0, -0.7854, 0.0],
            boxes: &[AcBox {
                u: 0.0,
                v: 0.0,
                pos: [-4.0, -2.5, 0.0],
                size: [8.0, 5.0, 0.0],
                inflate: 0.0,
                mirror: false,
            }],
            children: &[],
        },
        AcPartSpec {
            name: "bump2",
            pivot: [0.0, -1.5, 0.0],
            rot: [0.0, 0.7854, 0.0],
            boxes: &[AcBox {
                u: 0.0,
                v: 0.0,
                pos: [-4.0, -2.5, 0.0],
                size: [8.0, 5.0, 0.0],
                inflate: 0.0,
                mirror: false,
            }],
            children: &[],
        },
    ],
}];

static MODEL_BOUNDROIDWINCHMODEL_TEX: [f32; 2] = [64.0, 64.0];
static MODEL_BOUNDROIDWINCHMODEL: &[AcPartSpec] = &[AcPartSpec {
    name: "body",
    pivot: [0.0, 18.0, 0.0],
    rot: [0.0, 0.0, 0.0],
    boxes: &[
        AcBox {
            u: 20.0,
            v: 41.0,
            pos: [4.0, -1.5, -3.0],
            size: [2.0, 7.0, 6.0],
            inflate: 0.0,
            mirror: false,
        },
        AcBox {
            u: 36.0,
            v: 41.0,
            pos: [-6.0, -1.5, -3.0],
            size: [2.0, 7.0, 6.0],
            inflate: 0.0,
            mirror: false,
        },
        AcBox {
            u: 0.0,
            v: 0.0,
            pos: [-6.0, -10.5, -6.0],
            size: [12.0, 9.0, 12.0],
            inflate: 0.0,
            mirror: false,
        },
    ],
    children: &[
        AcPartSpec {
            name: "coil",
            pivot: [0.0, 2.5, 0.0],
            rot: [0.0, 0.0, 0.0],
            boxes: &[
                AcBox {
                    u: 0.0,
                    v: 21.0,
                    pos: [-4.5, -3.5, -3.5],
                    size: [9.0, 7.0, 7.0],
                    inflate: 0.0,
                    mirror: false,
                },
                AcBox {
                    u: 26.0,
                    v: 29.0,
                    pos: [-4.0, -3.0, -3.0],
                    size: [8.0, 6.0, 6.0],
                    inflate: 0.0,
                    mirror: false,
                },
            ],
            children: &[],
        },
        AcPartSpec {
            name: "lleg",
            pivot: [5.0, -7.5, 5.0],
            rot: [0.0, 0.0, 0.0],
            boxes: &[],
            children: &[AcPartSpec {
                name: "cube_r1",
                pivot: [1.5, -4.0, 1.5],
                rot: [0.0, -1.5708, 0.0],
                boxes: &[AcBox {
                    u: 0.0,
                    v: 35.0,
                    pos: [-2.5, -5.0, -2.5],
                    size: [5.0, 10.0, 5.0],
                    inflate: 0.0,
                    mirror: false,
                }],
                children: &[],
            }],
        },
        AcPartSpec {
            name: "larm",
            pivot: [5.0, -7.5, -5.0],
            rot: [0.0, 0.0, 0.0],
            boxes: &[AcBox {
                u: 0.0,
                v: 35.0,
                pos: [-1.0, -9.0, -4.0],
                size: [5.0, 10.0, 5.0],
                inflate: 0.0,
                mirror: false,
            }],
            children: &[],
        },
        AcPartSpec {
            name: "rleg",
            pivot: [-5.0, -7.5, 5.0],
            rot: [0.0, 0.0, 0.0],
            boxes: &[],
            children: &[AcPartSpec {
                name: "cube_r2",
                pivot: [-1.5, -4.0, 1.5],
                rot: [0.0, 1.5708, 0.0],
                boxes: &[AcBox {
                    u: 0.0,
                    v: 35.0,
                    pos: [-2.5, -5.0, -2.5],
                    size: [5.0, 10.0, 5.0],
                    inflate: 0.0,
                    mirror: true,
                }],
                children: &[],
            }],
        },
        AcPartSpec {
            name: "rarm",
            pivot: [-5.0, -7.5, -5.0],
            rot: [0.0, 0.0, 0.0],
            boxes: &[AcBox {
                u: 0.0,
                v: 35.0,
                pos: [-4.0, -9.0, -4.0],
                size: [5.0, 10.0, 5.0],
                inflate: 0.0,
                mirror: true,
            }],
            children: &[],
        },
    ],
}];

static MODEL_BRAINIACMODEL_TEX: [f32; 2] = [256.0, 256.0];
static MODEL_BRAINIACMODEL: &[AcPartSpec] = &[AcPartSpec {
    name: "torso",
    pivot: [0.0, 3.0, 0.0],
    rot: [0.0, 0.0, 0.0],
    boxes: &[
        AcBox {
            u: 0.0,
            v: 68.0,
            pos: [-5.5, -4.0, -4.0],
            size: [11.0, 14.0, 8.0],
            inflate: 0.0,
            mirror: false,
        },
        AcBox {
            u: 0.0,
            v: 107.0,
            pos: [-5.5, -3.0, -4.0],
            size: [11.0, 13.0, 8.0],
            inflate: 0.25,
            mirror: false,
        },
    ],
    children: &[
        AcPartSpec {
            name: "chest",
            pivot: [0.0, 0.0, 4.0],
            rot: [0.0, 0.0, 0.0],
            boxes: &[AcBox {
                u: 0.0,
                v: 42.0,
                pos: [-8.5, -14.0, -11.0],
                size: [17.0, 14.0, 12.0],
                inflate: 0.0,
                mirror: false,
            }],
            children: &[
                AcPartSpec {
                    name: "larm",
                    pivot: [8.1667, -8.1667, -5.0833],
                    rot: [0.0, 0.0, 0.0],
                    boxes: &[
                        AcBox {
                            u: 0.0,
                            v: 0.0,
                            pos: [0.3333, -1.8333, -4.1667],
                            size: [8.0, 23.0, 9.0],
                            inflate: 0.0,
                            mirror: false,
                        },
                        AcBox {
                            u: 70.0,
                            v: 79.0,
                            pos: [1.3333, -2.8333, -6.1667],
                            size: [8.0, 8.0, 8.0],
                            inflate: 0.0,
                            mirror: false,
                        },
                        AcBox {
                            u: 35.0,
                            v: 98.0,
                            pos: [1.3333, -2.8333, -6.1667],
                            size: [8.0, 8.0, 8.0],
                            inflate: -0.25,
                            mirror: false,
                        },
                        AcBox {
                            u: 35.0,
                            v: 98.0,
                            pos: [1.3333, 9.1667, -2.1667],
                            size: [8.0, 8.0, 8.0],
                            inflate: -0.25,
                            mirror: false,
                        },
                        AcBox {
                            u: 38.0,
                            v: 79.0,
                            pos: [1.3333, 9.1667, -2.1667],
                            size: [8.0, 8.0, 8.0],
                            inflate: 0.0,
                            mirror: false,
                        },
                    ],
                    children: &[AcPartSpec {
                        name: "handMaw",
                        pivot: [8.3333, 21.1667, 0.3333],
                        rot: [0.0, 0.0, 0.0],
                        boxes: &[AcBox {
                            u: 0.0,
                            v: 90.0,
                            pos: [-4.0, 0.0, -4.5],
                            size: [4.0, 8.0, 9.0],
                            inflate: 0.0,
                            mirror: false,
                        }],
                        children: &[AcPartSpec {
                            name: "handMaw3",
                            pivot: [-8.0, 0.0, 0.0],
                            rot: [0.0, 0.0, 0.0],
                            boxes: &[AcBox {
                                u: 92.0,
                                v: 0.0,
                                pos: [0.0, 0.0, -4.5],
                                size: [4.0, 8.0, 9.0],
                                inflate: 0.0,
                                mirror: false,
                            }],
                            children: &[],
                        }],
                    }],
                },
                AcPartSpec {
                    name: "rarm",
                    pivot: [-7.25, -12.25, -6.0],
                    rot: [0.0, 0.0, 0.0],
                    boxes: &[
                        AcBox {
                            u: 56.0,
                            v: 0.0,
                            pos: [-8.25, -3.75, -3.25],
                            size: [9.0, 37.0, 9.0],
                            inflate: 0.0,
                            mirror: false,
                        },
                        AcBox {
                            u: 84.0,
                            v: 38.0,
                            pos: [-10.25, 15.25, -5.25],
                            size: [8.0, 8.0, 8.0],
                            inflate: 0.0,
                            mirror: false,
                        },
                        AcBox {
                            u: 35.0,
                            v: 98.0,
                            pos: [-10.25, 15.25, -5.25],
                            size: [8.0, 8.0, 8.0],
                            inflate: -0.25,
                            mirror: false,
                        },
                    ],
                    children: &[],
                },
                AcPartSpec {
                    name: "head",
                    pivot: [0.0, -7.0, -11.25],
                    rot: [0.0, 0.0, 0.0],
                    boxes: &[AcBox {
                        u: 100.0,
                        v: 54.0,
                        pos: [-3.5, -3.0, -6.25],
                        size: [7.0, 10.0, 7.0],
                        inflate: 0.0,
                        mirror: false,
                    }],
                    children: &[
                        AcPartSpec {
                            name: "brain",
                            pivot: [0.0, 28.0, 7.25],
                            rot: [0.0, 0.0, 0.0],
                            boxes: &[AcBox {
                                u: 46.0,
                                v: 56.0,
                                pos: [-6.5, -41.0, -15.0],
                                size: [13.0, 11.0, 12.0],
                                inflate: 0.0,
                                mirror: false,
                            }],
                            children: &[],
                        },
                        AcPartSpec {
                            name: "tongue",
                            pivot: [0.0, 3.5, -1.75],
                            rot: [0.0, 0.0, 0.0],
                            boxes: &[AcBox {
                                u: 73.0,
                                v: 106.0,
                                pos: [-2.5, -0.5, -21.0],
                                size: [5.0, 1.0, 21.0],
                                inflate: 0.0,
                                mirror: false,
                            }],
                            children: &[AcPartSpec {
                                name: "tongue2",
                                pivot: [0.0, 0.0, -21.0],
                                rot: [0.0, 0.0, 0.0],
                                boxes: &[AcBox {
                                    u: 84.0,
                                    v: 84.0,
                                    pos: [-2.5, -0.5, -21.0],
                                    size: [5.0, 1.0, 21.0],
                                    inflate: 0.0,
                                    mirror: false,
                                }],
                                children: &[],
                            }],
                        },
                    ],
                },
            ],
        },
        AcPartSpec {
            name: "lleg",
            pivot: [3.5, 9.5, 0.0],
            rot: [0.0, 0.0, 0.0],
            boxes: &[
                AcBox {
                    u: 26.0,
                    v: 91.0,
                    pos: [-2.0, 0.5, -2.0],
                    size: [4.0, 11.0, 4.0],
                    inflate: 0.0,
                    mirror: true,
                },
                AcBox {
                    u: 67.0,
                    v: 95.0,
                    pos: [-2.0, 0.5, -2.0],
                    size: [4.0, 11.0, 4.0],
                    inflate: 0.25,
                    mirror: true,
                },
            ],
            children: &[],
        },
        AcPartSpec {
            name: "rleg",
            pivot: [-3.5, 9.5, 0.0],
            rot: [0.0, 0.0, 0.0],
            boxes: &[
                AcBox {
                    u: 26.0,
                    v: 91.0,
                    pos: [-2.0, 0.5, -2.0],
                    size: [4.0, 11.0, 4.0],
                    inflate: 0.0,
                    mirror: false,
                },
                AcBox {
                    u: 67.0,
                    v: 95.0,
                    pos: [-2.0, 0.5, -2.0],
                    size: [4.0, 11.0, 4.0],
                    inflate: 0.25,
                    mirror: false,
                },
            ],
            children: &[],
        },
    ],
}];

static MODEL_BURROWINGARROWMODEL_TEX: [f32; 2] = [32.0, 32.0];
static MODEL_BURROWINGARROWMODEL: &[AcPartSpec] = &[AcPartSpec {
    name: "main",
    pivot: [0.0, 24.0, 0.0],
    rot: [0.0, 0.0, 0.0],
    boxes: &[],
    children: &[AcPartSpec {
        name: "arrow",
        pivot: [0.0, -2.5, 2.0],
        rot: [0.0, 0.0, 0.0],
        boxes: &[AcBox {
            u: 0.0,
            v: 5.0,
            pos: [0.0, -2.5, -6.0],
            size: [0.0, 5.0, 12.0],
            inflate: 0.0,
            mirror: false,
        }],
        children: &[
            AcPartSpec {
                name: "cube_r1",
                pivot: [0.0, 0.0, 0.0],
                rot: [0.0, 0.0, 1.5708],
                boxes: &[AcBox {
                    u: 0.0,
                    v: 0.0,
                    pos: [0.0, -2.5, -6.0],
                    size: [0.0, 5.0, 12.0],
                    inflate: 0.0,
                    mirror: false,
                }],
                children: &[],
            },
            AcPartSpec {
                name: "arrow_head",
                pivot: [0.0, 0.0, -6.0],
                rot: [0.0, 0.0, 0.0],
                boxes: &[],
                children: &[
                    AcPartSpec {
                        name: "ljaw",
                        pivot: [0.0, 0.0, 0.0],
                        rot: [0.0, 0.0, 0.0],
                        boxes: &[],
                        children: &[AcPartSpec {
                            name: "cube_r2",
                            pivot: [0.0, 0.0, 0.0],
                            rot: [-0.6981, 0.0, 0.0],
                            boxes: &[
                                AcBox {
                                    u: 0.0,
                                    v: 7.0,
                                    pos: [-2.0, 0.0, 0.5],
                                    size: [4.0, 3.0, 2.0],
                                    inflate: 0.0,
                                    mirror: false,
                                },
                                AcBox {
                                    u: 0.0,
                                    v: 0.0,
                                    pos: [-2.0, 0.0, -3.5],
                                    size: [4.0, 3.0, 4.0],
                                    inflate: 0.0,
                                    mirror: false,
                                },
                            ],
                            children: &[],
                        }],
                    },
                    AcPartSpec {
                        name: "tjaw",
                        pivot: [0.0, 0.0, 0.0],
                        rot: [0.0, 0.0, 0.0],
                        boxes: &[],
                        children: &[AcPartSpec {
                            name: "cube_r3",
                            pivot: [0.0, 0.0, 0.0],
                            rot: [0.6981, 0.0, 0.0],
                            boxes: &[
                                AcBox {
                                    u: 12.0,
                                    v: 3.0,
                                    pos: [-2.0, -3.0, -3.5],
                                    size: [4.0, 3.0, 4.0],
                                    inflate: 0.01,
                                    mirror: false,
                                },
                                AcBox {
                                    u: 0.0,
                                    v: 22.0,
                                    pos: [-2.0, -3.0, 0.5],
                                    size: [4.0, 3.0, 2.0],
                                    inflate: 0.01,
                                    mirror: false,
                                },
                            ],
                            children: &[],
                        }],
                    },
                ],
            },
        ],
    }],
}];

static MODEL_CANDICORNMODEL_TEX: [f32; 2] = [128.0, 128.0];
static MODEL_CANDICORNMODEL: &[AcPartSpec] = &[AcPartSpec {
    name: "main",
    pivot: [0.0, 24.0, 0.0],
    rot: [0.0, 0.0, 0.0],
    boxes: &[],
    children: &[AcPartSpec {
        name: "body",
        pivot: [0.0, -20.75, 0.0],
        rot: [0.0, 0.0, 0.0],
        boxes: &[
            AcBox {
                u: 0.0,
                v: 39.0,
                pos: [-5.0, -7.25, -11.0],
                size: [10.0, 12.0, 22.0],
                inflate: 0.0,
                mirror: false,
            },
            AcBox {
                u: 0.0,
                v: 0.0,
                pos: [-5.0, -7.25, -11.0],
                size: [10.0, 17.0, 22.0],
                inflate: 0.25,
                mirror: false,
            },
        ],
        children: &[
            AcPartSpec {
                name: "tail1",
                pivot: [0.0, -6.75, 10.5],
                rot: [0.0, 0.0, 0.0],
                boxes: &[AcBox {
                    u: 47.0,
                    v: 56.0,
                    pos: [-3.5, -3.5, 0.5],
                    size: [7.0, 7.0, 17.0],
                    inflate: 0.0,
                    mirror: false,
                }],
                children: &[AcPartSpec {
                    name: "tail2",
                    pivot: [0.0, 0.0, 17.0],
                    rot: [0.0, 0.0, 0.0],
                    boxes: &[AcBox {
                        u: 47.0,
                        v: 22.0,
                        pos: [-3.5, -3.5, 0.5],
                        size: [7.0, 7.0, 17.0],
                        inflate: 0.01,
                        mirror: false,
                    }],
                    children: &[],
                }],
            },
            AcPartSpec {
                name: "saddle",
                pivot: [0.0, -7.75, 0.0],
                rot: [0.0, 0.0, 0.0],
                boxes: &[AcBox {
                    u: 42.0,
                    v: 0.0,
                    pos: [-5.0, 0.5, -5.0],
                    size: [10.0, 11.0, 10.0],
                    inflate: 0.5,
                    mirror: false,
                }],
                children: &[],
            },
            AcPartSpec {
                name: "head",
                pivot: [0.0, -6.4846, -9.8478],
                rot: [0.3927, 0.0, 0.0],
                boxes: &[
                    AcBox {
                        u: 24.0,
                        v: 73.0,
                        pos: [-3.0, -16.0, -4.0],
                        size: [6.0, 6.0, 8.0],
                        inflate: 0.0,
                        mirror: false,
                    },
                    AcBox {
                        u: 0.0,
                        v: 73.0,
                        pos: [-2.0, -10.0, -4.0],
                        size: [4.0, 17.0, 8.0],
                        inflate: 0.0,
                        mirror: false,
                    },
                    AcBox {
                        u: 0.0,
                        v: 0.0,
                        pos: [-2.0, -16.0, -11.0],
                        size: [4.0, 6.0, 7.0],
                        inflate: 0.0,
                        mirror: false,
                    },
                ],
                children: &[
                    AcPartSpec {
                        name: "saddle_head",
                        pivot: [0.0, 2.0, 0.0],
                        rot: [0.0, 0.0, 0.0],
                        boxes: &[
                            AcBox {
                                u: 0.0,
                                v: 0.0,
                                pos: [-3.0, -15.0, -9.0],
                                size: [1.0, 2.0, 2.0],
                                inflate: 0.0,
                                mirror: true,
                            },
                            AcBox {
                                u: 0.0,
                                v: 13.0,
                                pos: [-2.0, -18.0, -7.0],
                                size: [4.0, 6.0, 3.0],
                                inflate: 0.25,
                                mirror: false,
                            },
                            AcBox {
                                u: 0.0,
                                v: 0.0,
                                pos: [2.0, -15.0, -9.0],
                                size: [1.0, 2.0, 2.0],
                                inflate: 0.0,
                                mirror: false,
                            },
                            AcBox {
                                u: 100.0,
                                v: 92.0,
                                pos: [-3.0, -18.0, -4.0],
                                size: [6.0, 6.0, 8.0],
                                inflate: 0.25,
                                mirror: false,
                            },
                        ],
                        children: &[
                            AcPartSpec {
                                name: "left_Rein",
                                pivot: [3.0, -14.0, -8.0],
                                rot: [0.0, 0.0, 0.0],
                                boxes: &[],
                                children: &[AcPartSpec {
                                    name: "cube_r1",
                                    pivot: [0.0, 0.0, 0.0],
                                    rot: [-0.3927, 0.1309, 0.0],
                                    boxes: &[AcBox {
                                        u: 73.0,
                                        v: 105.0,
                                        pos: [0.025, -2.5006, 0.0015],
                                        size: [0.0, 5.0, 18.0],
                                        inflate: 0.0,
                                        mirror: false,
                                    }],
                                    children: &[],
                                }],
                            },
                            AcPartSpec {
                                name: "right_Rein",
                                pivot: [-3.0, -14.0, -8.0],
                                rot: [0.0, 0.0, 0.0],
                                boxes: &[],
                                children: &[AcPartSpec {
                                    name: "cube_r2",
                                    pivot: [0.0, 0.0, 0.0],
                                    rot: [-0.3927, -0.1309, 0.0],
                                    boxes: &[AcBox {
                                        u: 73.0,
                                        v: 105.0,
                                        pos: [-0.025, -2.5006, 0.0015],
                                        size: [0.0, 5.0, 18.0],
                                        inflate: 0.0,
                                        mirror: true,
                                    }],
                                    children: &[],
                                }],
                            },
                        ],
                    },
                    AcPartSpec {
                        name: "mane1",
                        pivot: [0.0, -7.0, 4.0],
                        rot: [0.0, 0.0, 0.0],
                        boxes: &[AcBox {
                            u: 0.0,
                            v: 102.0,
                            pos: [0.0, -9.0, 0.0],
                            size: [0.0, 18.0, 8.0],
                            inflate: 0.0,
                            mirror: false,
                        }],
                        children: &[AcPartSpec {
                            name: "mane2",
                            pivot: [0.0, 0.0, 8.0],
                            rot: [0.0, 0.0, 0.0],
                            boxes: &[AcBox {
                                u: 38.0,
                                v: 102.0,
                                pos: [0.0, -9.0, 0.0],
                                size: [0.0, 18.0, 8.0],
                                inflate: 0.0,
                                mirror: true,
                            }],
                            children: &[AcPartSpec {
                                name: "mane3",
                                pivot: [0.0, 0.0, 8.0],
                                rot: [0.0, 0.0, 0.0],
                                boxes: &[AcBox {
                                    u: 20.0,
                                    v: 102.0,
                                    pos: [0.0, -9.0, 0.0],
                                    size: [0.0, 18.0, 8.0],
                                    inflate: 0.0,
                                    mirror: false,
                                }],
                                children: &[],
                            }],
                        }],
                    },
                    AcPartSpec {
                        name: "left_headTuft",
                        pivot: [3.0, -13.5, 3.0],
                        rot: [0.0, 0.0, 0.0],
                        boxes: &[],
                        children: &[AcPartSpec {
                            name: "cube_r3",
                            pivot: [0.0, 0.0, 0.0],
                            rot: [0.0, -0.7854, 0.0],
                            boxes: &[AcBox {
                                u: 42.0,
                                v: 0.0,
                                pos: [0.0, -2.5, 0.0],
                                size: [5.0, 8.0, 0.0],
                                inflate: 0.0,
                                mirror: false,
                            }],
                            children: &[],
                        }],
                    },
                    AcPartSpec {
                        name: "right_headTuft",
                        pivot: [-3.0, -13.5, 3.0],
                        rot: [0.0, 0.0, 0.0],
                        boxes: &[],
                        children: &[AcPartSpec {
                            name: "cube_r4",
                            pivot: [0.0, 0.0, 0.0],
                            rot: [0.0, 0.7854, 0.0],
                            boxes: &[AcBox {
                                u: 42.0,
                                v: 0.0,
                                pos: [-5.0, -2.5, 0.0],
                                size: [5.0, 8.0, 0.0],
                                inflate: 0.0,
                                mirror: true,
                            }],
                            children: &[],
                        }],
                    },
                    AcPartSpec {
                        name: "left_Ear",
                        pivot: [2.0, -16.0, 3.5],
                        rot: [0.0, 0.0, 0.0],
                        boxes: &[AcBox {
                            u: 15.0,
                            v: 0.0,
                            pos: [-1.0, -3.0, -0.5],
                            size: [2.0, 3.0, 1.0],
                            inflate: 0.0,
                            mirror: false,
                        }],
                        children: &[],
                    },
                    AcPartSpec {
                        name: "right_Ear",
                        pivot: [-2.0, -16.0, 3.5],
                        rot: [0.0, 0.0, 0.0],
                        boxes: &[AcBox {
                            u: 15.0,
                            v: 0.0,
                            pos: [-1.0, -3.0, -0.5],
                            size: [2.0, 3.0, 1.0],
                            inflate: 0.0,
                            mirror: true,
                        }],
                        children: &[],
                    },
                    AcPartSpec {
                        name: "horn",
                        pivot: [0.0, -16.0, -3.0],
                        rot: [0.0, 0.0, 0.0],
                        boxes: &[AcBox {
                            u: 52.0,
                            v: 74.0,
                            pos: [0.0, -12.0, -3.0],
                            size: [0.0, 12.0, 6.0],
                            inflate: 0.0,
                            mirror: false,
                        }],
                        children: &[AcPartSpec {
                            name: "cube_r5",
                            pivot: [0.0, -6.0, 0.0],
                            rot: [0.0, 1.5708, 0.0],
                            boxes: &[AcBox {
                                u: 42.0,
                                v: 40.0,
                                pos: [0.0, -6.0, -3.0],
                                size: [0.0, 12.0, 6.0],
                                inflate: 0.0,
                                mirror: false,
                            }],
                            children: &[],
                        }],
                    },
                ],
            },
            AcPartSpec {
                name: "left_frontLeg",
                pivot: [3.5, 4.75, -9.0],
                rot: [0.0, 0.0, 0.0],
                boxes: &[
                    AcBox {
                        u: 14.0,
                        v: 9.0,
                        pos: [1.5, 6.0, 2.0],
                        size: [0.0, 8.0, 4.0],
                        inflate: 0.0,
                        mirror: false,
                    },
                    AcBox {
                        u: 0.0,
                        v: 39.0,
                        pos: [-1.5, 0.0, -2.0],
                        size: [3.0, 16.0, 4.0],
                        inflate: 0.0,
                        mirror: false,
                    },
                ],
                children: &[],
            },
            AcPartSpec {
                name: "right_frontLeg",
                pivot: [-3.5, 4.75, -9.0],
                rot: [0.0, 0.0, 0.0],
                boxes: &[
                    AcBox {
                        u: 14.0,
                        v: 9.0,
                        pos: [-1.5, 6.0, 2.0],
                        size: [0.0, 8.0, 4.0],
                        inflate: 0.0,
                        mirror: false,
                    },
                    AcBox {
                        u: 0.0,
                        v: 39.0,
                        pos: [-1.5, 0.0, -2.0],
                        size: [3.0, 16.0, 4.0],
                        inflate: 0.0,
                        mirror: true,
                    },
                ],
                children: &[],
            },
            AcPartSpec {
                name: "right_backLeg",
                pivot: [-3.5, 4.75, 9.0],
                rot: [0.0, 0.0, 0.0],
                boxes: &[
                    AcBox {
                        u: 14.0,
                        v: 9.0,
                        pos: [-1.5, 6.0, 2.0],
                        size: [0.0, 8.0, 4.0],
                        inflate: 0.0,
                        mirror: true,
                    },
                    AcBox {
                        u: 0.0,
                        v: 39.0,
                        pos: [-1.5, 0.0, -2.0],
                        size: [3.0, 16.0, 4.0],
                        inflate: 0.0,
                        mirror: true,
                    },
                ],
                children: &[],
            },
            AcPartSpec {
                name: "left_backLeg",
                pivot: [-3.5, 4.75, 9.0],
                rot: [0.0, 0.0, 0.0],
                boxes: &[
                    AcBox {
                        u: 14.0,
                        v: 9.0,
                        pos: [8.5, 6.0, 2.0],
                        size: [0.0, 8.0, 4.0],
                        inflate: 0.0,
                        mirror: false,
                    },
                    AcBox {
                        u: 0.0,
                        v: 39.0,
                        pos: [5.5, 0.0, -2.0],
                        size: [3.0, 16.0, 4.0],
                        inflate: 0.0,
                        mirror: false,
                    },
                ],
                children: &[],
            },
        ],
    }],
}];

static MODEL_CANDYCANEHOOKMODEL_TEX: [f32; 2] = [32.0, 32.0];
static MODEL_CANDYCANEHOOKMODEL: &[AcPartSpec] = &[AcPartSpec {
    name: "root",
    pivot: [0.0, 24.0, 0.0],
    rot: [0.0, 0.0, 0.0],
    boxes: &[],
    children: &[AcPartSpec {
        name: "hook",
        pivot: [0.0, -4.0, 5.0],
        rot: [0.0, 0.0, 0.0],
        boxes: &[AcBox {
            u: 0.0,
            v: 0.0,
            pos: [-1.0, -1.0, -1.0],
            size: [2.0, 2.0, 2.0],
            inflate: 0.0,
            mirror: false,
        }],
        children: &[
            AcPartSpec {
                name: "cube_r1",
                pivot: [0.0, 0.0, 0.0],
                rot: [0.0, 0.0, 0.7854],
                boxes: &[AcBox {
                    u: 0.0,
                    v: 0.0,
                    pos: [0.0, -5.0, -13.0],
                    size: [0.0, 10.0, 14.0],
                    inflate: 0.0,
                    mirror: false,
                }],
                children: &[],
            },
            AcPartSpec {
                name: "cube_r2",
                pivot: [0.0, 0.0, 0.0],
                rot: [0.0, 0.0, -0.7854],
                boxes: &[AcBox {
                    u: 0.0,
                    v: 0.0,
                    pos: [0.0, -5.0, -13.0],
                    size: [0.0, 10.0, 14.0],
                    inflate: 0.0,
                    mirror: false,
                }],
                children: &[],
            },
        ],
    }],
}];

static MODEL_CANIACMODEL_TEX: [f32; 2] = [128.0, 128.0];
static MODEL_CANIACMODEL: &[AcPartSpec] = &[AcPartSpec {
    name: "root",
    pivot: [0.0, 24.0, 0.0],
    rot: [0.0, 0.0, 0.0],
    boxes: &[],
    children: &[AcPartSpec {
        name: "body",
        pivot: [0.0, -19.0, -3.0],
        rot: [0.0, 0.0, 0.0],
        boxes: &[],
        children: &[AcPartSpec {
            name: "pelvis",
            pivot: [0.0, 3.5, 3.0],
            rot: [0.0, 0.0, 0.0],
            boxes: &[AcBox {
                u: 12.0,
                v: 40.0,
                pos: [-5.0, -1.5, -2.0],
                size: [10.0, 3.0, 4.0],
                inflate: 0.0,
                mirror: false,
            }],
            children: &[
                AcPartSpec {
                    name: "spine",
                    pivot: [0.0, -1.5, 2.0],
                    rot: [0.0, 0.0, 0.0],
                    boxes: &[],
                    children: &[
                        AcPartSpec {
                            name: "cube_r1",
                            pivot: [0.0, 0.0, 0.0],
                            rot: [0.3927, 0.0, 0.0],
                            boxes: &[AcBox {
                                u: 0.0,
                                v: 6.0,
                                pos: [-2.0, -4.0, 0.0],
                                size: [4.0, 4.0, 0.0],
                                inflate: 0.0,
                                mirror: false,
                            }],
                            children: &[],
                        },
                        AcPartSpec {
                            name: "chest",
                            pivot: [0.0, -3.7, -1.54],
                            rot: [0.0, 0.0, 0.0],
                            boxes: &[],
                            children: &[
                                AcPartSpec {
                                    name: "cube_r2",
                                    pivot: [0.0, 0.0, 0.0],
                                    rot: [0.3927, 0.0, 0.0],
                                    boxes: &[AcBox {
                                        u: 0.0,
                                        v: 0.0,
                                        pos: [-8.0, -11.9959, -9.9898],
                                        size: [16.0, 12.0, 10.0],
                                        inflate: 0.0,
                                        mirror: false,
                                    }],
                                    children: &[],
                                },
                                AcPartSpec {
                                    name: "neck",
                                    pivot: [0.0, -11.05, -4.56],
                                    rot: [0.0, 0.0, 0.0],
                                    boxes: &[AcBox {
                                        u: 32.0,
                                        v: 0.0,
                                        pos: [-2.0, 0.0, -10.0],
                                        size: [4.0, 0.0, 10.0],
                                        inflate: 0.0,
                                        mirror: false,
                                    }],
                                    children: &[AcPartSpec {
                                        name: "head",
                                        pivot: [0.0, 0.0, -9.4],
                                        rot: [0.0, 0.0, 0.0],
                                        boxes: &[
                                            AcBox {
                                                u: 36.0,
                                                v: 22.0,
                                                pos: [-7.0, -7.25, -4.25],
                                                size: [14.0, 14.0, 4.0],
                                                inflate: 0.0,
                                                mirror: false,
                                            },
                                            AcBox {
                                                u: 0.0,
                                                v: 22.0,
                                                pos: [-7.0, -7.25, -4.25],
                                                size: [14.0, 14.0, 4.0],
                                                inflate: 0.25,
                                                mirror: false,
                                            },
                                        ],
                                        children: &[
                                            AcPartSpec {
                                                name: "right_Eye",
                                                pivot: [-2.5, -0.75, -4.3],
                                                rot: [0.0, 0.0, 0.0],
                                                boxes: &[AcBox {
                                                    u: 0.0,
                                                    v: 78.0,
                                                    pos: [-0.5, -0.5, 0.0],
                                                    size: [1.0, 1.0, 0.0],
                                                    inflate: 0.0,
                                                    mirror: true,
                                                }],
                                                children: &[],
                                            },
                                            AcPartSpec {
                                                name: "left_Eye",
                                                pivot: [2.5, -0.75, -4.3],
                                                rot: [0.0, 0.0, 0.0],
                                                boxes: &[AcBox {
                                                    u: 0.0,
                                                    v: 78.0,
                                                    pos: [-0.5, -0.5, 0.0],
                                                    size: [1.0, 1.0, 0.0],
                                                    inflate: 0.0,
                                                    mirror: false,
                                                }],
                                                children: &[],
                                            },
                                        ],
                                    }],
                                },
                                AcPartSpec {
                                    name: "left_Arm",
                                    pivot: [7.75, -8.8, -6.96],
                                    rot: [0.0, 0.0, 0.0],
                                    boxes: &[
                                        AcBox {
                                            u: 20.0,
                                            v: 47.0,
                                            pos: [0.0, 22.5, 8.5],
                                            size: [3.0, 7.0, 3.0],
                                            inflate: 0.0,
                                            mirror: false,
                                        },
                                        AcBox {
                                            u: 33.0,
                                            v: 40.0,
                                            pos: [0.0, 26.5, 1.5],
                                            size: [3.0, 3.0, 7.0],
                                            inflate: 0.0,
                                            mirror: false,
                                        },
                                        AcBox {
                                            u: 0.0,
                                            v: 40.0,
                                            pos: [0.0, -5.5, -1.5],
                                            size: [3.0, 35.0, 3.0],
                                            inflate: 0.0,
                                            mirror: false,
                                        },
                                    ],
                                    children: &[],
                                },
                                AcPartSpec {
                                    name: "right_Arm",
                                    pivot: [-7.75, -8.8, -6.96],
                                    rot: [0.0, 0.0, 0.0],
                                    boxes: &[
                                        AcBox {
                                            u: 20.0,
                                            v: 47.0,
                                            pos: [-3.0, 22.5, 8.5],
                                            size: [3.0, 7.0, 3.0],
                                            inflate: 0.0,
                                            mirror: true,
                                        },
                                        AcBox {
                                            u: 33.0,
                                            v: 40.0,
                                            pos: [-3.0, 26.5, 1.5],
                                            size: [3.0, 3.0, 7.0],
                                            inflate: 0.0,
                                            mirror: true,
                                        },
                                        AcBox {
                                            u: 0.0,
                                            v: 40.0,
                                            pos: [-3.0, -5.5, -1.5],
                                            size: [3.0, 35.0, 3.0],
                                            inflate: 0.0,
                                            mirror: true,
                                        },
                                    ],
                                    children: &[],
                                },
                            ],
                        },
                    ],
                },
                AcPartSpec {
                    name: "left_Leg",
                    pivot: [3.0, 1.5, 0.0],
                    rot: [0.0, 0.0, 0.0],
                    boxes: &[
                        AcBox {
                            u: 12.0,
                            v: 47.0,
                            pos: [-1.0, 0.0, -1.0],
                            size: [2.0, 14.0, 2.0],
                            inflate: 0.0,
                            mirror: false,
                        },
                        AcBox {
                            u: 32.0,
                            v: 22.0,
                            pos: [-1.0, 12.0, 1.0],
                            size: [2.0, 2.0, 2.0],
                            inflate: 0.0,
                            mirror: false,
                        },
                        AcBox {
                            u: 0.0,
                            v: 0.0,
                            pos: [-1.0, 10.0, 3.0],
                            size: [2.0, 4.0, 2.0],
                            inflate: 0.0,
                            mirror: false,
                        },
                    ],
                    children: &[],
                },
                AcPartSpec {
                    name: "right_Leg",
                    pivot: [-3.0, 1.5, 0.0],
                    rot: [0.0, 0.0, 0.0],
                    boxes: &[
                        AcBox {
                            u: 12.0,
                            v: 47.0,
                            pos: [-1.0, 0.0, -1.0],
                            size: [2.0, 14.0, 2.0],
                            inflate: 0.0,
                            mirror: true,
                        },
                        AcBox {
                            u: 32.0,
                            v: 22.0,
                            pos: [-1.0, 12.0, 1.0],
                            size: [2.0, 2.0, 2.0],
                            inflate: 0.0,
                            mirror: true,
                        },
                        AcBox {
                            u: 0.0,
                            v: 0.0,
                            pos: [-1.0, 10.0, 3.0],
                            size: [2.0, 4.0, 2.0],
                            inflate: 0.0,
                            mirror: true,
                        },
                    ],
                    children: &[],
                },
            ],
        }],
    }],
}];

static MODEL_CARAMELCUBEMODEL_TEX: [f32; 2] = [64.0, 64.0];
static MODEL_CARAMELCUBEMODEL: &[AcPartSpec] = &[AcPartSpec {
    name: "main",
    pivot: [0.0, 24.0, 0.0],
    rot: [0.0, 0.0, 0.0],
    boxes: &[],
    children: &[AcPartSpec {
        name: "caramel_Core",
        pivot: [0.0, -5.5, 0.0],
        rot: [0.0, 0.0, 0.0],
        boxes: &[AcBox {
            u: 32.0,
            v: 12.0,
            pos: [-4.0, -4.0, -4.0],
            size: [8.0, 8.0, 8.0],
            inflate: 0.0,
            mirror: false,
        }],
        children: &[
            AcPartSpec {
                name: "left_Eye",
                pivot: [3.0, -0.5, -4.0],
                rot: [0.0, 0.0, 0.0],
                boxes: &[AcBox {
                    u: 60.0,
                    v: 0.0,
                    pos: [-0.5, -0.5, -0.5],
                    size: [1.0, 1.0, 1.0],
                    inflate: 0.0,
                    mirror: false,
                }],
                children: &[],
            },
            AcPartSpec {
                name: "right_Eye",
                pivot: [-2.0, 0.5, -4.0],
                rot: [0.0, 0.0, 0.0],
                boxes: &[AcBox {
                    u: 60.0,
                    v: 0.0,
                    pos: [-0.5, -0.5, -0.5],
                    size: [1.0, 1.0, 1.0],
                    inflate: 0.0,
                    mirror: false,
                }],
                children: &[],
            },
            AcPartSpec {
                name: "Caramel_Layer",
                pivot: [0.0, 0.0, 0.0],
                rot: [0.0, 0.0, 0.0],
                boxes: &[AcBox {
                    u: 0.0,
                    v: 20.0,
                    pos: [-5.0, -5.0, -5.0],
                    size: [10.0, 10.0, 10.0],
                    inflate: 0.0,
                    mirror: false,
                }],
                children: &[],
            },
            AcPartSpec {
                name: "wrapper",
                pivot: [0.0, 0.0, 0.0],
                rot: [0.0, 0.0, 0.0],
                boxes: &[AcBox {
                    u: 0.0,
                    v: 0.0,
                    pos: [-5.0, -5.0, -5.0],
                    size: [10.0, 10.0, 10.0],
                    inflate: 0.5,
                    mirror: false,
                }],
                children: &[
                    AcPartSpec {
                        name: "left_wrapperTie",
                        pivot: [5.0, 0.0, -0.5],
                        rot: [0.0, 0.0, 0.0],
                        boxes: &[],
                        children: &[AcPartSpec {
                            name: "cube_r1",
                            pivot: [2.0, 2.5, 8.0],
                            rot: [1.5708, -1.5708, 0.0],
                            boxes: &[AcBox {
                                u: 0.0,
                                v: 30.0,
                                pos: [-8.0, -8.0, -2.0],
                                size: [0.0, 10.0, 10.0],
                                inflate: 0.0,
                                mirror: false,
                            }],
                            children: &[],
                        }],
                    },
                    AcPartSpec {
                        name: "right_wrapperTie",
                        pivot: [-5.0, 0.0, -0.5],
                        rot: [0.0, 0.0, 0.0],
                        boxes: &[],
                        children: &[AcPartSpec {
                            name: "cube_r2",
                            pivot: [-2.0, 2.5, 8.0],
                            rot: [1.5708, 1.5708, 0.0],
                            boxes: &[AcBox {
                                u: 0.0,
                                v: 30.0,
                                pos: [8.0, -8.0, -2.0],
                                size: [0.0, 10.0, 10.0],
                                inflate: 0.0,
                                mirror: true,
                            }],
                            children: &[],
                        }],
                    },
                ],
            },
        ],
    }],
}];

static MODEL_CORRODENTMODEL_TEX: [f32; 2] = [128.0, 128.0];
static MODEL_CORRODENTMODEL: &[AcPartSpec] = &[AcPartSpec {
    name: "root",
    pivot: [0.0, 24.0, 0.0],
    rot: [0.0, 0.0, 0.0],
    boxes: &[],
    children: &[AcPartSpec {
        name: "chest",
        pivot: [0.0, -7.0, 5.0],
        rot: [0.0, 0.0, 0.0],
        boxes: &[
            AcBox {
                u: 0.0,
                v: 46.0,
                pos: [-1.0, -10.0, -7.0],
                size: [2.0, 5.0, 14.0],
                inflate: 0.0,
                mirror: false,
            },
            AcBox {
                u: 0.0,
                v: 23.0,
                pos: [-4.0, -5.0, -7.0],
                size: [8.0, 9.0, 14.0],
                inflate: 0.0,
                mirror: false,
            },
        ],
        children: &[
            AcPartSpec {
                name: "head",
                pivot: [0.0, 0.0, -6.5],
                rot: [0.0, 0.0, 0.0],
                boxes: &[
                    AcBox {
                        u: 30.0,
                        v: 28.0,
                        pos: [-5.0, -4.0, -3.5],
                        size: [1.0, 1.0, 2.0],
                        inflate: 0.0,
                        mirror: true,
                    },
                    AcBox {
                        u: 50.0,
                        v: 0.0,
                        pos: [-5.0, -3.0, -7.5],
                        size: [10.0, 6.0, 7.0],
                        inflate: 0.0,
                        mirror: false,
                    },
                    AcBox {
                        u: 30.0,
                        v: 28.0,
                        pos: [4.0, -4.0, -3.5],
                        size: [1.0, 1.0, 2.0],
                        inflate: 0.0,
                        mirror: false,
                    },
                ],
                children: &[
                    AcPartSpec {
                        name: "rwhisker_S",
                        pivot: [4.5, -8.0, -2.5],
                        rot: [0.0, 0.0, 0.0],
                        boxes: &[AcBox {
                            u: 0.0,
                            v: 62.0,
                            pos: [0.0, -5.0, -3.0],
                            size: [0.0, 10.0, 6.0],
                            inflate: 0.0,
                            mirror: false,
                        }],
                        children: &[],
                    },
                    AcPartSpec {
                        name: "rwhisker",
                        pivot: [4.0, -3.0, -7.0],
                        rot: [0.0, 0.0, 0.0],
                        boxes: &[AcBox {
                            u: 0.0,
                            v: 17.0,
                            pos: [0.0, -10.0, -0.5],
                            size: [0.0, 10.0, 6.0],
                            inflate: 0.0,
                            mirror: false,
                        }],
                        children: &[],
                    },
                    AcPartSpec {
                        name: "lwhisker_S",
                        pivot: [-4.5, -8.0, -2.5],
                        rot: [0.0, 0.0, 0.0],
                        boxes: &[AcBox {
                            u: 0.0,
                            v: 62.0,
                            pos: [0.0, -5.0, -3.0],
                            size: [0.0, 10.0, 6.0],
                            inflate: 0.0,
                            mirror: true,
                        }],
                        children: &[],
                    },
                    AcPartSpec {
                        name: "lwhisker",
                        pivot: [-4.0, -3.0, -7.0],
                        rot: [0.0, 0.0, 0.0],
                        boxes: &[AcBox {
                            u: 0.0,
                            v: 17.0,
                            pos: [0.0, -10.0, -0.5],
                            size: [0.0, 10.0, 6.0],
                            inflate: 0.0,
                            mirror: true,
                        }],
                        children: &[],
                    },
                    AcPartSpec {
                        name: "snout",
                        pivot: [0.0, -3.0, -6.0],
                        rot: [0.0, 0.0, 0.0],
                        boxes: &[
                            AcBox {
                                u: 30.0,
                                v: 7.0,
                                pos: [-2.0, 3.0, -9.5],
                                size: [4.0, 7.0, 0.0],
                                inflate: 0.0,
                                mirror: false,
                            },
                            AcBox {
                                u: 48.0,
                                v: 28.0,
                                pos: [-3.0, -2.0, -9.5],
                                size: [6.0, 5.0, 10.0],
                                inflate: 0.0,
                                mirror: false,
                            },
                        ],
                        children: &[AcPartSpec {
                            name: "nose",
                            pivot: [0.0, -1.5, -9.25],
                            rot: [0.0, 0.0, 0.0],
                            boxes: &[AcBox {
                                u: 0.0,
                                v: 9.0,
                                pos: [-2.0, -1.0, -1.0],
                                size: [4.0, 2.0, 2.0],
                                inflate: 0.0,
                                mirror: false,
                            }],
                            children: &[],
                        }],
                    },
                    AcPartSpec {
                        name: "jaw",
                        pivot: [0.0, 0.0, -7.5],
                        rot: [0.0, 0.0, 0.0],
                        boxes: &[
                            AcBox {
                                u: 53.0,
                                v: 43.0,
                                pos: [-3.0, 0.0, -8.0],
                                size: [6.0, 3.0, 9.0],
                                inflate: -0.01,
                                mirror: false,
                            },
                            AcBox {
                                u: 32.0,
                                v: 51.0,
                                pos: [-3.0, -2.99, -8.0],
                                size: [6.0, 3.0, 9.0],
                                inflate: -0.01,
                                mirror: false,
                            },
                        ],
                        children: &[],
                    },
                ],
            },
            AcPartSpec {
                name: "rarmPivot",
                pivot: [4.0, 2.25, -3.5],
                rot: [0.0, 0.0, 0.0],
                boxes: &[],
                children: &[AcPartSpec {
                    name: "rarm",
                    pivot: [0.0, 0.0, 0.0],
                    rot: [0.0, 0.0, 0.0],
                    boxes: &[
                        AcBox {
                            u: 0.0,
                            v: 0.0,
                            pos: [-1.0, -1.25, -1.5],
                            size: [3.0, 6.0, 3.0],
                            inflate: 0.0,
                            mirror: true,
                        },
                        AcBox {
                            u: 23.0,
                            v: 0.0,
                            pos: [-1.0, 4.75, -5.5],
                            size: [7.0, 0.0, 7.0],
                            inflate: 0.0,
                            mirror: true,
                        },
                    ],
                    children: &[],
                }],
            },
            AcPartSpec {
                name: "larmPivot",
                pivot: [-4.0, 2.25, -3.5],
                rot: [0.0, 0.0, 0.0],
                boxes: &[],
                children: &[AcPartSpec {
                    name: "larm",
                    pivot: [0.0, 0.0, 0.0],
                    rot: [0.0, 0.0, 0.0],
                    boxes: &[
                        AcBox {
                            u: 0.0,
                            v: 0.0,
                            pos: [-2.0, -1.25, -1.5],
                            size: [3.0, 6.0, 3.0],
                            inflate: 0.0,
                            mirror: false,
                        },
                        AcBox {
                            u: 23.0,
                            v: 0.0,
                            pos: [-6.0, 4.75, -5.5],
                            size: [7.0, 0.0, 7.0],
                            inflate: 0.0,
                            mirror: false,
                        },
                    ],
                    children: &[],
                }],
            },
            AcPartSpec {
                name: "hipsPivot",
                pivot: [0.0, 0.0, 7.0],
                rot: [0.0, 0.0, 0.0],
                boxes: &[],
                children: &[AcPartSpec {
                    name: "hips",
                    pivot: [0.0, 0.0, 0.0],
                    rot: [0.0, 0.0, 0.0],
                    boxes: &[
                        AcBox {
                            u: 30.0,
                            v: 32.0,
                            pos: [-1.0, -10.0, 0.0],
                            size: [2.0, 5.0, 14.0],
                            inflate: -0.01,
                            mirror: false,
                        },
                        AcBox {
                            u: 0.0,
                            v: 0.0,
                            pos: [-4.0, -5.0, 0.0],
                            size: [8.0, 9.0, 14.0],
                            inflate: -0.01,
                            mirror: false,
                        },
                    ],
                    children: &[
                        AcPartSpec {
                            name: "tail",
                            pivot: [0.0, -5.0, 14.0],
                            rot: [0.0, 0.0, 0.0],
                            boxes: &[AcBox {
                                u: 70.0,
                                v: 8.0,
                                pos: [-2.0, 0.0, 0.0],
                                size: [4.0, 5.0, 14.0],
                                inflate: 0.0,
                                mirror: false,
                            }],
                            children: &[],
                        },
                        AcPartSpec {
                            name: "rlegPivot",
                            pivot: [4.0, 2.25, 11.5],
                            rot: [0.0, 0.0, 0.0],
                            boxes: &[],
                            children: &[AcPartSpec {
                                name: "rleg",
                                pivot: [0.0, 0.0, 0.0],
                                rot: [0.0, 0.0, 0.0],
                                boxes: &[
                                    AcBox {
                                        u: 0.0,
                                        v: 0.0,
                                        pos: [-1.0, -1.25, -1.5],
                                        size: [3.0, 6.0, 3.0],
                                        inflate: 0.0,
                                        mirror: true,
                                    },
                                    AcBox {
                                        u: 23.0,
                                        v: 0.0,
                                        pos: [-1.0, 4.75, -5.5],
                                        size: [7.0, 0.0, 7.0],
                                        inflate: 0.0,
                                        mirror: true,
                                    },
                                ],
                                children: &[],
                            }],
                        },
                        AcPartSpec {
                            name: "llegPivot",
                            pivot: [-4.0, 2.25, 11.5],
                            rot: [0.0, 0.0, 0.0],
                            boxes: &[],
                            children: &[AcPartSpec {
                                name: "lleg",
                                pivot: [0.0, 0.0, 0.0],
                                rot: [0.0, 0.0, 0.0],
                                boxes: &[
                                    AcBox {
                                        u: 0.0,
                                        v: 0.0,
                                        pos: [-2.0, -1.25, -1.5],
                                        size: [3.0, 6.0, 3.0],
                                        inflate: 0.0,
                                        mirror: false,
                                    },
                                    AcBox {
                                        u: 23.0,
                                        v: 0.0,
                                        pos: [-6.0, 4.75, -5.5],
                                        size: [7.0, 0.0, 7.0],
                                        inflate: 0.0,
                                        mirror: false,
                                    },
                                ],
                                children: &[],
                            }],
                        },
                    ],
                }],
            },
        ],
    }],
}];

static MODEL_DARKARROWMODEL_TEX: [f32; 2] = [32.0, 32.0];
static MODEL_DARKARROWMODEL: &[AcPartSpec] = &[AcPartSpec {
    name: "main",
    pivot: [0.0, 21.5, 0.0],
    rot: [0.0, 0.0, 0.0],
    boxes: &[],
    children: &[
        AcPartSpec {
            name: "head",
            pivot: [0.0, 0.0, -4.5],
            rot: [0.0, 0.0, 0.0],
            boxes: &[AcBox {
                u: 0.0,
                v: -2.0,
                pos: [0.0, -2.5, -3.5],
                size: [0.0, 5.0, 7.0],
                inflate: 0.0,
                mirror: false,
            }],
            children: &[AcPartSpec {
                name: "cube_r1",
                pivot: [0.0, 0.0, 3.75],
                rot: [0.0, 0.0, 1.5708],
                boxes: &[AcBox {
                    u: 0.0,
                    v: -2.0,
                    pos: [0.0, -2.5, -7.25],
                    size: [0.0, 5.0, 7.0],
                    inflate: 0.0,
                    mirror: false,
                }],
                children: &[],
            }],
        },
        AcPartSpec {
            name: "stick",
            pivot: [0.0, 0.0, -2.0],
            rot: [0.0, 0.0, 0.0],
            boxes: &[AcBox {
                u: 2.0,
                v: 2.0,
                pos: [0.0, -2.5, 0.0],
                size: [0.0, 5.0, 10.0],
                inflate: 0.0,
                mirror: false,
            }],
            children: &[AcPartSpec {
                name: "cube_r2",
                pivot: [0.0, 0.0, 1.25],
                rot: [0.0, 0.0, 1.5708],
                boxes: &[AcBox {
                    u: 2.0,
                    v: 2.0,
                    pos: [0.0, -2.5, -1.25],
                    size: [0.0, 5.0, 10.0],
                    inflate: 0.0,
                    mirror: false,
                }],
                children: &[],
            }],
        },
    ],
}];

static MODEL_DEEPONEKNIGHTMODEL_TEX: [f32; 2] = [128.0, 128.0];
static MODEL_DEEPONEKNIGHTMODEL: &[AcPartSpec] = &[AcPartSpec {
    name: "body",
    pivot: [0.0, 24.0, 0.0],
    rot: [0.0, 0.0, 0.0],
    boxes: &[
        AcBox {
            u: 86.0,
            v: 105.0,
            pos: [-6.5, -20.0, -4.0],
            size: [13.0, 11.0, 8.0],
            inflate: 0.0,
            mirror: false,
        },
        AcBox {
            u: 0.0,
            v: 0.0,
            pos: [-9.5, -36.0, -6.0],
            size: [19.0, 18.0, 14.0],
            inflate: 0.0,
            mirror: false,
        },
        AcBox {
            u: 0.0,
            v: 82.0,
            pos: [-9.5, -36.0, -6.0],
            size: [19.0, 18.0, 14.0],
            inflate: 0.25,
            mirror: false,
        },
        AcBox {
            u: 50.0,
            v: 41.0,
            pos: [0.0, -41.0, 0.0],
            size: [0.0, 23.0, 16.0],
            inflate: 0.0,
            mirror: false,
        },
    ],
    children: &[
        AcPartSpec {
            name: "cube_r1",
            pivot: [-9.5, -27.0, 8.0],
            rot: [0.0, 0.7854, 0.0],
            boxes: &[AcBox {
                u: 68.0,
                v: 105.0,
                pos: [-2.0, -9.0, 0.0],
                size: [2.0, 18.0, 0.0],
                inflate: 0.0,
                mirror: false,
            }],
            children: &[],
        },
        AcPartSpec {
            name: "cube_r2",
            pivot: [9.5, -27.0, 8.0],
            rot: [0.0, -0.7854, 0.0],
            boxes: &[AcBox {
                u: 68.0,
                v: 105.0,
                pos: [0.0, -9.0, 0.0],
                size: [2.0, 18.0, 0.0],
                inflate: 0.0,
                mirror: true,
            }],
            children: &[],
        },
        AcPartSpec {
            name: "cube_r3",
            pivot: [9.5, -27.0, -6.0],
            rot: [0.0, 0.7854, 0.0],
            boxes: &[AcBox {
                u: 68.0,
                v: 105.0,
                pos: [0.0, -9.0, 0.0],
                size: [2.0, 18.0, 0.0],
                inflate: 0.0,
                mirror: true,
            }],
            children: &[],
        },
        AcPartSpec {
            name: "cube_r4",
            pivot: [-9.5, -27.0, -6.0],
            rot: [0.0, -0.7854, 0.0],
            boxes: &[AcBox {
                u: 68.0,
                v: 105.0,
                pos: [-2.0, -9.0, 0.0],
                size: [2.0, 18.0, 0.0],
                inflate: 0.0,
                mirror: false,
            }],
            children: &[],
        },
        AcPartSpec {
            name: "head",
            pivot: [0.0, -36.0, -1.0],
            rot: [0.0, 0.0, 0.0],
            boxes: &[
                AcBox {
                    u: 0.0,
                    v: 57.0,
                    pos: [-6.5, -2.0, -12.0],
                    size: [13.0, 13.0, 12.0],
                    inflate: 0.0,
                    mirror: false,
                },
                AcBox {
                    u: 68.0,
                    v: 88.0,
                    pos: [-6.5, -5.0, -12.0],
                    size: [13.0, 3.0, 6.0],
                    inflate: 0.0,
                    mirror: false,
                },
                AcBox {
                    u: 98.0,
                    v: 96.0,
                    pos: [-6.5, 0.0, -12.0],
                    size: [13.0, 6.0, 2.0],
                    inflate: 0.25,
                    mirror: false,
                },
            ],
            children: &[
                AcPartSpec {
                    name: "cube_r5",
                    pivot: [0.0, 11.0, -12.0],
                    rot: [-0.7854, 0.0, 0.0],
                    boxes: &[AcBox {
                        u: 29.0,
                        v: 123.0,
                        pos: [-6.5, 0.0, 0.0],
                        size: [13.0, 2.0, 0.0],
                        inflate: 0.0,
                        mirror: false,
                    }],
                    children: &[],
                },
                AcPartSpec {
                    name: "cube_r6",
                    pivot: [0.0, -2.0, 0.0],
                    rot: [-0.7854, 0.0, 0.0],
                    boxes: &[AcBox {
                        u: 29.0,
                        v: 126.0,
                        pos: [-6.5, -2.0, 0.0],
                        size: [13.0, 2.0, 0.0],
                        inflate: 0.0,
                        mirror: false,
                    }],
                    children: &[],
                },
                AcPartSpec {
                    name: "cube_r7",
                    pivot: [0.0, -2.0, -12.0],
                    rot: [0.7854, 0.0, 0.0],
                    boxes: &[AcBox {
                        u: 29.0,
                        v: 126.0,
                        pos: [-6.5, -2.0, 0.0],
                        size: [13.0, 2.0, 0.0],
                        inflate: 0.0,
                        mirror: false,
                    }],
                    children: &[],
                },
                AcPartSpec {
                    name: "cube_r8",
                    pivot: [-6.5, 3.5, 0.0],
                    rot: [0.0, 0.7854, 0.0],
                    boxes: &[AcBox {
                        u: 0.0,
                        v: 113.0,
                        pos: [-2.0, -7.5, 0.0],
                        size: [2.0, 15.0, 0.0],
                        inflate: 0.0,
                        mirror: false,
                    }],
                    children: &[],
                },
                AcPartSpec {
                    name: "cube_r9",
                    pivot: [6.5, 3.5, 0.0],
                    rot: [0.0, -0.7854, 0.0],
                    boxes: &[AcBox {
                        u: 68.0,
                        v: 108.0,
                        pos: [0.0, -7.5, 0.0],
                        size: [2.0, 15.0, 0.0],
                        inflate: 0.0,
                        mirror: true,
                    }],
                    children: &[],
                },
                AcPartSpec {
                    name: "cube_r10",
                    pivot: [6.5, 3.5, -12.0],
                    rot: [0.0, 0.7854, 0.0],
                    boxes: &[AcBox {
                        u: 68.0,
                        v: 108.0,
                        pos: [0.0, -7.5, 0.0],
                        size: [2.0, 15.0, 0.0],
                        inflate: 0.0,
                        mirror: true,
                    }],
                    children: &[],
                },
                AcPartSpec {
                    name: "cube_r11",
                    pivot: [-6.5, 3.5, -12.0],
                    rot: [0.0, -0.7854, 0.0],
                    boxes: &[AcBox {
                        u: 0.0,
                        v: 113.0,
                        pos: [-2.0, -7.5, 0.0],
                        size: [2.0, 15.0, 0.0],
                        inflate: 0.0,
                        mirror: false,
                    }],
                    children: &[],
                },
                AcPartSpec {
                    name: "cube_r12",
                    pivot: [-6.5, 11.0, -6.0],
                    rot: [0.0, 0.0, 0.7854],
                    boxes: &[AcBox {
                        u: 56.0,
                        v: 111.0,
                        pos: [0.0, 0.0, -6.0],
                        size: [0.0, 2.0, 12.0],
                        inflate: 0.0,
                        mirror: true,
                    }],
                    children: &[],
                },
                AcPartSpec {
                    name: "cube_r13",
                    pivot: [6.5, 11.0, -6.0],
                    rot: [0.0, 0.0, -0.7854],
                    boxes: &[AcBox {
                        u: 56.0,
                        v: 111.0,
                        pos: [0.0, 0.0, -6.0],
                        size: [0.0, 2.0, 12.0],
                        inflate: 0.0,
                        mirror: false,
                    }],
                    children: &[],
                },
                AcPartSpec {
                    name: "cube_r14",
                    pivot: [6.5, -2.0, -6.0],
                    rot: [0.0, 0.0, 0.7854],
                    boxes: &[AcBox {
                        u: 56.0,
                        v: 114.0,
                        pos: [0.0, -2.0, -6.0],
                        size: [0.0, 2.0, 12.0],
                        inflate: 0.0,
                        mirror: false,
                    }],
                    children: &[],
                },
                AcPartSpec {
                    name: "cube_r15",
                    pivot: [-6.5, -2.0, -6.0],
                    rot: [0.0, 0.0, -0.7854],
                    boxes: &[AcBox {
                        u: 56.0,
                        v: 114.0,
                        pos: [0.0, -2.0, -6.0],
                        size: [0.0, 2.0, 12.0],
                        inflate: 0.0,
                        mirror: true,
                    }],
                    children: &[],
                },
                AcPartSpec {
                    name: "jaw",
                    pivot: [0.0, 1.75, 2.0],
                    rot: [0.0, 0.0, 0.0],
                    boxes: &[AcBox {
                        u: 30.0,
                        v: 36.0,
                        pos: [-6.5, 0.25, -15.0],
                        size: [13.0, 9.0, 12.0],
                        inflate: 0.25,
                        mirror: false,
                    }],
                    children: &[],
                },
                AcPartSpec {
                    name: "lfin",
                    pivot: [6.5, 0.5, -7.0],
                    rot: [0.0, 0.0, 0.0],
                    boxes: &[AcBox {
                        u: 0.0,
                        v: 0.0,
                        pos: [0.0, -4.5, 0.0],
                        size: [7.0, 11.0, 0.0],
                        inflate: 0.0,
                        mirror: true,
                    }],
                    children: &[],
                },
                AcPartSpec {
                    name: "rfin",
                    pivot: [-6.5, 0.5, -7.0],
                    rot: [0.0, 0.0, 0.0],
                    boxes: &[AcBox {
                        u: 0.0,
                        v: 0.0,
                        pos: [-7.0, -4.5, 0.0],
                        size: [7.0, 11.0, 0.0],
                        inflate: 0.0,
                        mirror: false,
                    }],
                    children: &[],
                },
                AcPartSpec {
                    name: "lure",
                    pivot: [-0.25, -2.0, -11.5],
                    rot: [0.0, 0.0, 0.0],
                    boxes: &[
                        AcBox {
                            u: 81.0,
                            v: 54.0,
                            pos: [0.0, -11.0, -0.5],
                            size: [0.0, 13.0, 5.0],
                            inflate: 0.0,
                            mirror: false,
                        },
                        AcBox {
                            u: 86.0,
                            v: 19.0,
                            pos: [-1.0, -10.0, 0.5],
                            size: [2.0, 2.0, 2.0],
                            inflate: 0.0,
                            mirror: false,
                        },
                    ],
                    children: &[],
                },
            ],
        },
        AcPartSpec {
            name: "lleg",
            pivot: [4.5, -9.5, -1.0],
            rot: [0.0, 0.0, 0.0],
            boxes: &[
                AcBox {
                    u: 58.0,
                    v: 80.0,
                    pos: [-2.0, 0.5, -1.0],
                    size: [4.0, 9.0, 4.0],
                    inflate: -0.001,
                    mirror: true,
                },
                AcBox {
                    u: 44.0,
                    v: 0.0,
                    pos: [-2.0, 9.5, -5.0],
                    size: [8.0, 0.0, 8.0],
                    inflate: -0.001,
                    mirror: true,
                },
            ],
            children: &[],
        },
        AcPartSpec {
            name: "rleg",
            pivot: [-4.5, -9.5, -1.0],
            rot: [0.0, 0.0, 0.0],
            boxes: &[
                AcBox {
                    u: 58.0,
                    v: 80.0,
                    pos: [-2.0, 0.5, -1.0],
                    size: [4.0, 9.0, 4.0],
                    inflate: -0.001,
                    mirror: false,
                },
                AcBox {
                    u: 44.0,
                    v: 0.0,
                    pos: [-6.0, 9.5, -5.0],
                    size: [8.0, 0.0, 8.0],
                    inflate: -0.001,
                    mirror: false,
                },
            ],
            children: &[],
        },
        AcPartSpec {
            name: "rarm",
            pivot: [-9.0, -27.0, 4.5],
            rot: [0.0, 0.0, 0.0],
            boxes: &[
                AcBox {
                    u: 80.0,
                    v: 42.0,
                    pos: [-5.5, 19.0, -4.5],
                    size: [6.0, 4.0, 6.0],
                    inflate: 0.0,
                    mirror: false,
                },
                AcBox {
                    u: 104.0,
                    v: 11.0,
                    pos: [-5.5, -2.0, -4.5],
                    size: [6.0, 21.0, 6.0],
                    inflate: 0.25,
                    mirror: false,
                },
                AcBox {
                    u: 0.0,
                    v: 42.0,
                    pos: [-2.5, 4.0, 1.5],
                    size: [0.0, 13.0, 6.0],
                    inflate: 0.0,
                    mirror: true,
                },
                AcBox {
                    u: 74.0,
                    v: 72.0,
                    pos: [-8.5, -4.0, -5.5],
                    size: [8.0, 8.0, 8.0],
                    inflate: 0.0,
                    mirror: false,
                },
                AcBox {
                    u: 68.0,
                    v: 17.0,
                    pos: [-5.5, -2.0, -4.5],
                    size: [6.0, 21.0, 6.0],
                    inflate: 0.0,
                    mirror: false,
                },
                AcBox {
                    u: 122.0,
                    v: 98.0,
                    pos: [-8.5, 4.0, -1.5],
                    size: [3.0, 15.0, 0.0],
                    inflate: 0.0,
                    mirror: false,
                },
            ],
            children: &[],
        },
        AcPartSpec {
            name: "larm",
            pivot: [9.0, -27.0, 4.5],
            rot: [0.0, 0.0, 0.0],
            boxes: &[
                AcBox {
                    u: 80.0,
                    v: 42.0,
                    pos: [-0.5, 19.0, -4.5],
                    size: [6.0, 4.0, 6.0],
                    inflate: 0.0,
                    mirror: true,
                },
                AcBox {
                    u: 0.0,
                    v: 42.0,
                    pos: [2.5, 4.0, 1.5],
                    size: [0.0, 13.0, 6.0],
                    inflate: 0.0,
                    mirror: false,
                },
                AcBox {
                    u: 74.0,
                    v: 72.0,
                    pos: [0.5, -4.0, -5.5],
                    size: [8.0, 8.0, 8.0],
                    inflate: 0.0,
                    mirror: true,
                },
                AcBox {
                    u: 68.0,
                    v: 17.0,
                    pos: [-0.5, -2.0, -4.5],
                    size: [6.0, 21.0, 6.0],
                    inflate: 0.0,
                    mirror: true,
                },
                AcBox {
                    u: 104.0,
                    v: 11.0,
                    pos: [-0.5, -2.0, -4.5],
                    size: [6.0, 21.0, 6.0],
                    inflate: 0.25,
                    mirror: true,
                },
                AcBox {
                    u: 122.0,
                    v: 98.0,
                    pos: [5.5, 4.0, -1.5],
                    size: [3.0, 15.0, 0.0],
                    inflate: 0.0,
                    mirror: true,
                },
            ],
            children: &[],
        },
        AcPartSpec {
            name: "tail",
            pivot: [0.0, -11.0, 2.5],
            rot: [0.0, 0.0, 0.0],
            boxes: &[AcBox {
                u: 0.0,
                v: 11.0,
                pos: [0.0, -7.0, -4.5],
                size: [0.0, 16.0, 21.0],
                inflate: 0.0,
                mirror: false,
            }],
            children: &[],
        },
    ],
}];

static MODEL_DEEPONEMAGEMODEL_TEX: [f32; 2] = [256.0, 256.0];
static MODEL_DEEPONEMAGEMODEL: &[AcPartSpec] = &[AcPartSpec {
    name: "body",
    pivot: [0.0, 15.0, 0.0],
    rot: [0.0, 0.0, 0.0],
    boxes: &[
        AcBox {
            u: 0.0,
            v: 0.0,
            pos: [-10.5, -19.0, -5.5],
            size: [21.0, 15.0, 21.0],
            inflate: 0.0,
            mirror: false,
        },
        AcBox {
            u: 43.0,
            v: 45.0,
            pos: [-5.5, -4.0, -5.5],
            size: [11.0, 9.0, 11.0],
            inflate: 0.0,
            mirror: false,
        },
        AcBox {
            u: 0.0,
            v: 9.0,
            pos: [0.0, -24.0, -11.5],
            size: [0.0, 20.0, 27.0],
            inflate: 0.0,
            mirror: false,
        },
    ],
    children: &[
        AcPartSpec {
            name: "eye",
            pivot: [0.0, -11.0, 5.0],
            rot: [0.0, 0.0, 0.0],
            boxes: &[AcBox {
                u: 105.0,
                v: 33.0,
                pos: [-4.0, -4.0, 0.0],
                size: [8.0, 8.0, 0.0],
                inflate: 0.0,
                mirror: false,
            }],
            children: &[],
        },
        AcPartSpec {
            name: "smTentaclefront",
            pivot: [0.0, 5.0, -5.5],
            rot: [0.0, 0.0, 0.0],
            boxes: &[AcBox {
                u: 26.0,
                v: 65.0,
                pos: [-5.5, 0.0, 0.0],
                size: [11.0, 10.0, 0.0],
                inflate: 0.0,
                mirror: false,
            }],
            children: &[],
        },
        AcPartSpec {
            name: "smTentacleleft",
            pivot: [5.5, 5.0, 0.0],
            rot: [0.0, 0.0, 0.0],
            boxes: &[AcBox {
                u: 26.0,
                v: 54.0,
                pos: [0.0, 0.0, -5.5],
                size: [0.0, 10.0, 11.0],
                inflate: 0.0,
                mirror: true,
            }],
            children: &[],
        },
        AcPartSpec {
            name: "smTentacleback",
            pivot: [0.0, 5.0, 5.5],
            rot: [0.0, 0.0, 0.0],
            boxes: &[AcBox {
                u: 26.0,
                v: 65.0,
                pos: [-5.5, 0.0, 0.0],
                size: [11.0, 10.0, 0.0],
                inflate: 0.0,
                mirror: false,
            }],
            children: &[],
        },
        AcPartSpec {
            name: "smTentacleright",
            pivot: [-5.5, 5.0, 0.0],
            rot: [0.0, 0.0, 0.0],
            boxes: &[AcBox {
                u: 26.0,
                v: 54.0,
                pos: [0.0, 0.0, -5.5],
                size: [0.0, 10.0, 11.0],
                inflate: 0.0,
                mirror: false,
            }],
            children: &[],
        },
        AcPartSpec {
            name: "bigTentaclerightFront",
            pivot: [-4.0, 5.0, -3.5],
            rot: [0.0, 0.7854, 0.0],
            boxes: &[AcBox {
                u: 10.0,
                v: 0.0,
                pos: [-2.5, 0.0, 0.0],
                size: [5.0, 11.0, 0.0],
                inflate: 0.0,
                mirror: false,
            }],
            children: &[AcPartSpec {
                name: "bigTentaclebottom",
                pivot: [0.0, 11.0, 0.0],
                rot: [0.0, 0.0, 0.0],
                boxes: &[AcBox {
                    u: 0.0,
                    v: 0.0,
                    pos: [-2.5, 0.0, 0.0],
                    size: [5.0, 11.0, 0.0],
                    inflate: 0.0,
                    mirror: false,
                }],
                children: &[],
            }],
        },
        AcPartSpec {
            name: "bigTentacleleftFront",
            pivot: [4.0, 5.0, -3.5],
            rot: [0.0, -0.7854, 0.0],
            boxes: &[AcBox {
                u: 10.0,
                v: 0.0,
                pos: [-2.5, 0.0, 0.0],
                size: [5.0, 11.0, 0.0],
                inflate: 0.0,
                mirror: true,
            }],
            children: &[AcPartSpec {
                name: "bigTentaclebottom2",
                pivot: [0.0, 11.0, 0.0],
                rot: [0.0, 0.0, 0.0],
                boxes: &[AcBox {
                    u: 0.0,
                    v: 0.0,
                    pos: [-2.5, 0.0, 0.0],
                    size: [5.0, 11.0, 0.0],
                    inflate: 0.0,
                    mirror: true,
                }],
                children: &[],
            }],
        },
        AcPartSpec {
            name: "bigTentacleleftBack",
            pivot: [4.0, 5.0, 4.0],
            rot: [0.0, 0.7854, 0.0],
            boxes: &[AcBox {
                u: 10.0,
                v: 0.0,
                pos: [-2.5, 0.0, 0.0],
                size: [5.0, 11.0, 0.0],
                inflate: 0.0,
                mirror: true,
            }],
            children: &[AcPartSpec {
                name: "bigTentaclebottom3",
                pivot: [0.0, 11.0, 0.0],
                rot: [0.0, 0.0, 0.0],
                boxes: &[AcBox {
                    u: 0.0,
                    v: 0.0,
                    pos: [-2.5, 0.0, 0.0],
                    size: [5.0, 11.0, 0.0],
                    inflate: 0.0,
                    mirror: true,
                }],
                children: &[],
            }],
        },
        AcPartSpec {
            name: "bigTentaclerightBack",
            pivot: [-4.0, 5.0, 4.0],
            rot: [0.0, -0.7854, 0.0],
            boxes: &[AcBox {
                u: 10.0,
                v: 0.0,
                pos: [-2.5, 0.0, 0.0],
                size: [5.0, 11.0, 0.0],
                inflate: 0.0,
                mirror: false,
            }],
            children: &[AcPartSpec {
                name: "bigTentaclebottom4",
                pivot: [0.0, 11.0, 0.0],
                rot: [0.0, 0.0, 0.0],
                boxes: &[AcBox {
                    u: 0.0,
                    v: 0.0,
                    pos: [-2.5, 0.0, 0.0],
                    size: [5.0, 11.0, 0.0],
                    inflate: 0.0,
                    mirror: false,
                }],
                children: &[],
            }],
        },
        AcPartSpec {
            name: "bigTentaclerightArm",
            pivot: [-2.5, 3.0, -0.5],
            rot: [0.0, 0.0, 0.0],
            boxes: &[AcBox {
                u: 63.0,
                v: 0.0,
                pos: [-17.0, -10.0, 0.0],
                size: [19.0, 21.0, 0.0],
                inflate: 0.0,
                mirror: false,
            }],
            children: &[],
        },
        AcPartSpec {
            name: "bTendrilRight",
            pivot: [8.5, -4.0, 15.5],
            rot: [0.0, 0.0, 0.0],
            boxes: &[AcBox {
                u: 48.0,
                v: 65.0,
                pos: [-4.0, 0.0, 0.0],
                size: [6.0, 27.0, 0.0],
                inflate: 0.0,
                mirror: false,
            }],
            children: &[],
        },
        AcPartSpec {
            name: "bTendrilLeft",
            pivot: [-8.5, -4.0, 15.5],
            rot: [0.0, 0.0, 0.0],
            boxes: &[AcBox {
                u: 48.0,
                v: 65.0,
                pos: [-2.0, 0.0, 0.0],
                size: [6.0, 27.0, 0.0],
                inflate: 0.0,
                mirror: true,
            }],
            children: &[],
        },
        AcPartSpec {
            name: "fin",
            pivot: [0.0, -21.5, 15.5],
            rot: [0.0, 0.0, 0.0],
            boxes: &[AcBox {
                u: 0.0,
                v: 43.0,
                pos: [0.0, -2.5, 0.0],
                size: [0.0, 20.0, 13.0],
                inflate: 0.0,
                mirror: false,
            }],
            children: &[],
        },
        AcPartSpec {
            name: "bigTentacleleftArm",
            pivot: [2.5, 3.0, -0.5],
            rot: [0.0, 0.0, 0.0],
            boxes: &[AcBox {
                u: 63.0,
                v: 0.0,
                pos: [-2.0, -10.0, 0.0],
                size: [19.0, 21.0, 0.0],
                inflate: 0.0,
                mirror: true,
            }],
            children: &[],
        },
    ],
}];

static MODEL_DEEPONEMODEL_TEX: [f32; 2] = [128.0, 128.0];
static MODEL_DEEPONEMODEL: &[AcPartSpec] = &[AcPartSpec {
    name: "body",
    pivot: [0.1667, 2.1667, 1.5],
    rot: [0.0, 0.0, 0.0],
    boxes: &[
        AcBox {
            u: 0.0,
            v: 12.0,
            pos: [0.3333, -15.1667, -2.5],
            size: [0.0, 19.0, 11.0],
            inflate: 0.0,
            mirror: false,
        },
        AcBox {
            u: 0.0,
            v: 0.0,
            pos: [-6.6667, -10.1667, -6.5],
            size: [13.0, 14.0, 9.0],
            inflate: 0.0,
            mirror: false,
        },
        AcBox {
            u: 45.0,
            v: 15.0,
            pos: [-3.6667, 3.8333, -3.5],
            size: [7.0, 10.0, 5.0],
            inflate: 0.0,
            mirror: false,
        },
    ],
    children: &[
        AcPartSpec {
            name: "tail",
            pivot: [-0.1667, 12.3333, 1.5],
            rot: [0.0, 0.0, 0.0],
            boxes: &[AcBox {
                u: 22.0,
                v: 29.0,
                pos: [0.0, -5.5, 0.0],
                size: [0.0, 12.0, 12.0],
                inflate: 0.0,
                mirror: false,
            }],
            children: &[],
        },
        AcPartSpec {
            name: "head",
            pivot: [-0.1667, -10.1667, -3.5],
            rot: [0.0, 0.0, 0.0],
            boxes: &[
                AcBox {
                    u: 70.0,
                    v: 9.0,
                    pos: [-3.5, -6.0, -8.0],
                    size: [7.0, 5.0, 6.0],
                    inflate: 0.0,
                    mirror: false,
                },
                AcBox {
                    u: 22.0,
                    v: 23.0,
                    pos: [-3.5, -1.0, -8.0],
                    size: [7.0, 9.0, 9.0],
                    inflate: 0.0,
                    mirror: false,
                },
                AcBox {
                    u: 18.0,
                    v: 53.0,
                    pos: [-3.5, -6.0, -2.0],
                    size: [7.0, 5.0, 3.0],
                    inflate: 0.0,
                    mirror: false,
                },
                AcBox {
                    u: 0.0,
                    v: 0.0,
                    pos: [0.5, -3.0, -4.0],
                    size: [2.0, 2.0, 2.0],
                    inflate: 0.0,
                    mirror: false,
                },
                AcBox {
                    u: 0.0,
                    v: 0.0,
                    pos: [-2.5, -3.0, -4.0],
                    size: [2.0, 2.0, 2.0],
                    inflate: 0.0,
                    mirror: true,
                },
            ],
            children: &[
                AcPartSpec {
                    name: "headFins",
                    pivot: [-3.0, -1.0, -2.0],
                    rot: [-0.7854, 0.0, 0.0],
                    boxes: &[
                        AcBox {
                            u: 69.0,
                            v: 20.0,
                            pos: [-5.5, -4.0, 0.0],
                            size: [5.0, 10.0, 0.0],
                            inflate: 0.0,
                            mirror: true,
                        },
                        AcBox {
                            u: 69.0,
                            v: 20.0,
                            pos: [6.5, -4.0, 0.0],
                            size: [5.0, 10.0, 0.0],
                            inflate: 0.0,
                            mirror: false,
                        },
                    ],
                    children: &[],
                },
                AcPartSpec {
                    name: "jaw",
                    pivot: [0.0, 3.0, -0.5],
                    rot: [0.0, 0.0, 0.0],
                    boxes: &[AcBox {
                        u: 44.0,
                        v: 0.0,
                        pos: [-3.5, -1.0, -7.5],
                        size: [7.0, 6.0, 9.0],
                        inflate: 0.25,
                        mirror: false,
                    }],
                    children: &[],
                },
            ],
        },
        AcPartSpec {
            name: "rarm",
            pivot: [-6.1667, -4.1667, -0.75],
            rot: [0.0, 0.0, 0.0],
            boxes: &[
                AcBox {
                    u: 0.0,
                    v: 42.0,
                    pos: [-3.5, -2.0, -3.75],
                    size: [4.0, 19.0, 5.0],
                    inflate: 0.0,
                    mirror: true,
                },
                AcBox {
                    u: 54.0,
                    v: 30.0,
                    pos: [-3.5, 17.0, -3.75],
                    size: [4.0, 4.0, 5.0],
                    inflate: 0.0,
                    mirror: true,
                },
                AcBox {
                    u: 0.0,
                    v: 66.0,
                    pos: [-3.5, -2.0, -3.75],
                    size: [4.0, 19.0, 5.0],
                    inflate: 0.25,
                    mirror: true,
                },
                AcBox {
                    u: 46.0,
                    v: 47.0,
                    pos: [-1.5, -2.0, 1.25],
                    size: [0.0, 19.0, 5.0],
                    inflate: 0.0,
                    mirror: true,
                },
            ],
            children: &[],
        },
        AcPartSpec {
            name: "larm",
            pivot: [5.8333, -4.1667, -2.25],
            rot: [0.0, 0.0, 0.0],
            boxes: &[
                AcBox {
                    u: 0.0,
                    v: 42.0,
                    pos: [-0.5, -2.0, -2.25],
                    size: [4.0, 19.0, 5.0],
                    inflate: 0.0,
                    mirror: false,
                },
                AcBox {
                    u: 0.0,
                    v: 66.0,
                    pos: [-0.5, -2.0, -2.25],
                    size: [4.0, 19.0, 5.0],
                    inflate: 0.25,
                    mirror: false,
                },
                AcBox {
                    u: 54.0,
                    v: 30.0,
                    pos: [-0.5, 17.0, -2.25],
                    size: [4.0, 4.0, 5.0],
                    inflate: 0.0,
                    mirror: false,
                },
                AcBox {
                    u: 46.0,
                    v: 47.0,
                    pos: [1.5, -2.0, 2.75],
                    size: [0.0, 19.0, 5.0],
                    inflate: 0.0,
                    mirror: false,
                },
            ],
            children: &[],
        },
        AcPartSpec {
            name: "rleg",
            pivot: [-2.1667, 13.3333, -1.5],
            rot: [0.0, 0.0, 0.0],
            boxes: &[
                AcBox {
                    u: 56.0,
                    v: 52.0,
                    pos: [-1.5, 0.5, -1.0],
                    size: [3.0, 8.0, 3.0],
                    inflate: 0.0,
                    mirror: true,
                },
                AcBox {
                    u: 65.0,
                    v: 43.0,
                    pos: [-1.5, 0.5, -1.0],
                    size: [3.0, 8.0, 3.0],
                    inflate: 0.25,
                    mirror: true,
                },
                AcBox {
                    u: 29.0,
                    v: 0.0,
                    pos: [-4.5, 8.5, -4.0],
                    size: [6.0, 0.0, 6.0],
                    inflate: 0.0,
                    mirror: true,
                },
            ],
            children: &[],
        },
        AcPartSpec {
            name: "lleg",
            pivot: [1.8333, 13.3333, -1.5],
            rot: [0.0, 0.0, 0.0],
            boxes: &[
                AcBox {
                    u: 56.0,
                    v: 52.0,
                    pos: [-1.5, 0.5, -1.0],
                    size: [3.0, 8.0, 3.0],
                    inflate: 0.0,
                    mirror: false,
                },
                AcBox {
                    u: 65.0,
                    v: 43.0,
                    pos: [-1.5, 0.5, -1.0],
                    size: [3.0, 8.0, 3.0],
                    inflate: 0.25,
                    mirror: false,
                },
                AcBox {
                    u: 29.0,
                    v: 0.0,
                    pos: [-1.5, 8.5, -4.0],
                    size: [6.0, 0.0, 6.0],
                    inflate: 0.0,
                    mirror: false,
                },
            ],
            children: &[],
        },
    ],
}];

static MODEL_EXTINCTIONSPEARMODEL_TEX: [f32; 2] = [32.0, 32.0];
static MODEL_EXTINCTIONSPEARMODEL: &[AcPartSpec] = &[AcPartSpec {
    name: "spear",
    pivot: [0.0, 15.0, 0.0],
    rot: [0.0, 0.0, 0.0],
    boxes: &[
        AcBox {
            u: 0.0,
            v: 0.0,
            pos: [-0.5, -20.0, -0.5],
            size: [1.0, 29.0, 1.0],
            inflate: 0.0,
            mirror: false,
        },
        AcBox {
            u: 12.0,
            v: 0.0,
            pos: [-1.0, -18.0, -1.0],
            size: [2.0, 2.0, 2.0],
            inflate: 0.0,
            mirror: false,
        },
        AcBox {
            u: 4.0,
            v: 0.0,
            pos: [-1.0, -15.0, -1.0],
            size: [2.0, 2.0, 2.0],
            inflate: 0.0,
            mirror: false,
        },
        AcBox {
            u: 4.0,
            v: 19.0,
            pos: [-0.5, -5.0, -0.5],
            size: [1.0, 12.0, 1.0],
            inflate: 0.25,
            mirror: false,
        },
        AcBox {
            u: 8.0,
            v: 10.0,
            pos: [0.0, -18.0, -5.5],
            size: [0.0, 2.0, 5.0],
            inflate: 0.0,
            mirror: false,
        },
        AcBox {
            u: 14.0,
            v: 1.0,
            pos: [0.0, -15.0, -3.5],
            size: [0.0, 2.0, 3.0],
            inflate: 0.0,
            mirror: false,
        },
        AcBox {
            u: 4.0,
            v: 0.0,
            pos: [0.0, -18.0, 0.5],
            size: [0.0, 2.0, 5.0],
            inflate: 0.0,
            mirror: false,
        },
        AcBox {
            u: 8.0,
            v: 14.0,
            pos: [0.0, -15.0, 0.5],
            size: [0.0, 2.0, 3.0],
            inflate: 0.0,
            mirror: false,
        },
        AcBox {
            u: 18.0,
            v: 9.0,
            pos: [0.0, -35.0, -3.5],
            size: [0.0, 16.0, 7.0],
            inflate: 0.0,
            mirror: false,
        },
    ],
    children: &[AcPartSpec {
        name: "spear2",
        pivot: [0.0, -23.0, 0.0],
        rot: [0.0, -1.5708, 0.0],
        boxes: &[AcBox {
            u: 18.0,
            v: 9.0,
            pos: [0.0, -12.0, -3.5],
            size: [0.0, 16.0, 7.0],
            inflate: 0.0,
            mirror: false,
        }],
        children: &[],
    }],
}];

static MODEL_FERROUSLIMEMODEL_TEX: [f32; 2] = [32.0, 32.0];
static MODEL_FERROUSLIMEMODEL: &[AcPartSpec] = &[AcPartSpec {
    name: "ferrouslime",
    pivot: [0.0, 0.0, 0.0],
    rot: [0.0, 0.0, 0.0],
    boxes: &[
        AcBox {
            u: 0.0,
            v: 0.0,
            pos: [-3.0, -3.0, -3.0],
            size: [6.0, 6.0, 6.0],
            inflate: 0.0,
            mirror: false,
        },
        AcBox {
            u: 0.0,
            v: 12.0,
            pos: [-3.5, 0.0, -3.5],
            size: [2.0, 2.0, 2.0],
            inflate: 0.0,
            mirror: false,
        },
        AcBox {
            u: 0.0,
            v: 12.0,
            pos: [1.5, 0.0, -3.5],
            size: [2.0, 2.0, 2.0],
            inflate: 0.0,
            mirror: false,
        },
        AcBox {
            u: 0.0,
            v: 12.0,
            pos: [-1.0, -3.5, -3.5],
            size: [2.0, 2.0, 2.0],
            inflate: 0.0,
            mirror: false,
        },
    ],
    children: &[],
}];

static MODEL_FLOATERMODEL_TEX: [f32; 2] = [64.0, 64.0];
static MODEL_FLOATERMODEL: &[AcPartSpec] = &[AcPartSpec {
    name: "root",
    pivot: [0.0, 24.0, 0.0],
    rot: [0.0, 0.0, 0.0],
    boxes: &[],
    children: &[AcPartSpec {
        name: "main",
        pivot: [0.0, -9.0, 0.0],
        rot: [0.0, 0.0, 0.0],
        boxes: &[AcBox {
            u: 0.0,
            v: 16.0,
            pos: [-6.0, -5.0, -6.0],
            size: [12.0, 10.0, 12.0],
            inflate: 0.0,
            mirror: false,
        }],
        children: &[AcPartSpec {
            name: "propellor",
            pivot: [0.0, 5.0, 0.0],
            rot: [0.0, 0.0, 0.0],
            boxes: &[
                AcBox {
                    u: 0.0,
                    v: 0.0,
                    pos: [-8.0, 4.0, -8.0],
                    size: [16.0, 0.0, 16.0],
                    inflate: 0.0,
                    mirror: false,
                },
                AcBox {
                    u: 36.0,
                    v: 18.0,
                    pos: [-6.0, -6.0, 0.0],
                    size: [12.0, 10.0, 0.0],
                    inflate: 0.0,
                    mirror: false,
                },
            ],
            children: &[AcPartSpec {
                name: "cube_r1",
                pivot: [0.0, 12.0, 0.0],
                rot: [0.0, -1.5708, 0.0],
                boxes: &[AcBox {
                    u: 36.0,
                    v: 18.0,
                    pos: [-6.0, -18.0, 0.0],
                    size: [12.0, 10.0, 0.0],
                    inflate: 0.0,
                    mirror: false,
                }],
                children: &[],
            }],
        }],
    }],
}];

static MODEL_FORSAKENMODEL_TEX: [f32; 2] = [256.0, 256.0];
static MODEL_FORSAKENMODEL: &[AcPartSpec] = &[AcPartSpec {
    name: "root",
    pivot: [0.0, 24.0, 0.0],
    rot: [0.0, 0.0, 0.0],
    boxes: &[],
    children: &[
        AcPartSpec {
            name: "chest",
            pivot: [0.0, -40.5, -3.5],
            rot: [0.3927, 0.0, 0.0],
            boxes: &[
                AcBox {
                    u: 0.0,
                    v: 0.0,
                    pos: [-10.0, -13.5, -12.5],
                    size: [20.0, 26.0, 30.0],
                    inflate: 0.0,
                    mirror: false,
                },
                AcBox {
                    u: 70.0,
                    v: 26.0,
                    pos: [-10.0, 12.5, -12.5],
                    size: [20.0, 6.0, 30.0],
                    inflate: 0.0,
                    mirror: false,
                },
            ],
            children: &[
                AcPartSpec {
                    name: "cube_r1",
                    pivot: [0.0, -13.5, 8.5],
                    rot: [-1.2217, 0.0, 0.0],
                    boxes: &[AcBox {
                        u: 154.0,
                        v: 62.0,
                        pos: [-10.0, -10.0, 0.0],
                        size: [20.0, 10.0, 0.0],
                        inflate: 0.0,
                        mirror: false,
                    }],
                    children: &[],
                },
                AcPartSpec {
                    name: "cube_r2",
                    pivot: [0.0, -13.5, -2.5],
                    rot: [-1.2217, 0.0, 0.0],
                    boxes: &[AcBox {
                        u: 154.0,
                        v: 62.0,
                        pos: [-10.0, -10.0, 0.0],
                        size: [20.0, 10.0, 0.0],
                        inflate: 0.0,
                        mirror: false,
                    }],
                    children: &[],
                },
            ],
        },
        AcPartSpec {
            name: "larm",
            pivot: [9.75, -48.5, -8.0],
            rot: [0.0, 0.0, 0.0],
            boxes: &[AcBox {
                u: 30.0,
                v: 162.0,
                pos: [-1.75, -6.5, -4.0],
                size: [6.0, 25.0, 8.0],
                inflate: 0.01,
                mirror: false,
            }],
            children: &[AcPartSpec {
                name: "lforeArm",
                pivot: [1.5, 15.5, -0.5],
                rot: [0.0, 0.0, 0.0],
                boxes: &[AcBox {
                    u: 148.0,
                    v: 147.0,
                    pos: [-2.5, 1.0, -3.5],
                    size: [5.0, 30.0, 9.0],
                    inflate: 0.0,
                    mirror: false,
                }],
                children: &[AcPartSpec {
                    name: "lhand",
                    pivot: [0.5, 30.0, -1.3333],
                    rot: [0.0, 0.0, 0.0],
                    boxes: &[AcBox {
                        u: 140.0,
                        v: 24.0,
                        pos: [-5.0, 0.0, -12.1667],
                        size: [9.0, 3.0, 14.0],
                        inflate: 0.0,
                        mirror: false,
                    }],
                    children: &[
                        AcPartSpec {
                            name: "lfinger",
                            pivot: [-4.25, 0.0, -11.1667],
                            rot: [0.0, 0.0, 0.0],
                            boxes: &[AcBox {
                                u: 0.0,
                                v: 56.0,
                                pos: [-1.0, -3.0, -10.0],
                                size: [2.0, 6.0, 11.0],
                                inflate: 0.0,
                                mirror: true,
                            }],
                            children: &[],
                        },
                        AcPartSpec {
                            name: "lfinger2",
                            pivot: [3.75, 0.0, -11.1667],
                            rot: [0.0, 0.0, 0.0],
                            boxes: &[AcBox {
                                u: 0.0,
                                v: 56.0,
                                pos: [-1.0, -3.0, -10.0],
                                size: [2.0, 6.0, 11.0],
                                inflate: 0.0,
                                mirror: true,
                            }],
                            children: &[],
                        },
                        AcPartSpec {
                            name: "lfinger3",
                            pivot: [-0.25, 0.0, -11.1667],
                            rot: [0.0, 0.0, 0.0],
                            boxes: &[AcBox {
                                u: 0.0,
                                v: 56.0,
                                pos: [-1.0, -3.0, -10.0],
                                size: [2.0, 6.0, 11.0],
                                inflate: 0.0,
                                mirror: true,
                            }],
                            children: &[],
                        },
                        AcPartSpec {
                            name: "lthumb",
                            pivot: [-4.25, 0.0, 0.8333],
                            rot: [0.0, 0.0, 0.0],
                            boxes: &[AcBox {
                                u: 107.0,
                                v: 68.0,
                                pos: [-1.0, -3.0, -1.0],
                                size: [2.0, 6.0, 9.0],
                                inflate: 0.0,
                                mirror: true,
                            }],
                            children: &[],
                        },
                        AcPartSpec {
                            name: "lthumb2",
                            pivot: [3.5, 0.0, 0.8333],
                            rot: [0.0, 0.0, 0.0],
                            boxes: &[AcBox {
                                u: 107.0,
                                v: 68.0,
                                pos: [-1.0, -3.0, -1.0],
                                size: [2.0, 6.0, 9.0],
                                inflate: 0.0,
                                mirror: false,
                            }],
                            children: &[],
                        },
                    ],
                }],
            }],
        },
        AcPartSpec {
            name: "rarm",
            pivot: [-9.75, -48.5, -8.0],
            rot: [0.0, 0.0, 0.0],
            boxes: &[AcBox {
                u: 30.0,
                v: 162.0,
                pos: [-4.25, -6.5, -4.0],
                size: [6.0, 25.0, 8.0],
                inflate: 0.01,
                mirror: true,
            }],
            children: &[AcPartSpec {
                name: "rforeArm",
                pivot: [-1.5, 15.5, -0.5],
                rot: [0.0, 0.0, 0.0],
                boxes: &[AcBox {
                    u: 148.0,
                    v: 147.0,
                    pos: [-2.5, 1.0, -3.5],
                    size: [5.0, 30.0, 9.0],
                    inflate: 0.0,
                    mirror: true,
                }],
                children: &[AcPartSpec {
                    name: "rhand",
                    pivot: [-0.5, 30.0, -1.3333],
                    rot: [0.0, 0.0, 0.0],
                    boxes: &[AcBox {
                        u: 140.0,
                        v: 24.0,
                        pos: [-4.0, 0.0, -12.1667],
                        size: [9.0, 3.0, 14.0],
                        inflate: 0.0,
                        mirror: true,
                    }],
                    children: &[
                        AcPartSpec {
                            name: "rfinger",
                            pivot: [4.25, 0.0, -11.1667],
                            rot: [0.0, 0.0, 0.0],
                            boxes: &[AcBox {
                                u: 0.0,
                                v: 56.0,
                                pos: [-1.0, -3.0, -10.0],
                                size: [2.0, 6.0, 11.0],
                                inflate: 0.0,
                                mirror: false,
                            }],
                            children: &[],
                        },
                        AcPartSpec {
                            name: "rfinger2",
                            pivot: [-3.75, 0.0, -11.1667],
                            rot: [0.0, 0.0, 0.0],
                            boxes: &[AcBox {
                                u: 0.0,
                                v: 56.0,
                                pos: [-1.0, -3.0, -10.0],
                                size: [2.0, 6.0, 11.0],
                                inflate: 0.0,
                                mirror: false,
                            }],
                            children: &[],
                        },
                        AcPartSpec {
                            name: "rfinger3",
                            pivot: [0.25, 0.0, -11.1667],
                            rot: [0.0, 0.0, 0.0],
                            boxes: &[AcBox {
                                u: 0.0,
                                v: 56.0,
                                pos: [-1.0, -3.0, -10.0],
                                size: [2.0, 6.0, 11.0],
                                inflate: 0.0,
                                mirror: false,
                            }],
                            children: &[],
                        },
                        AcPartSpec {
                            name: "rthumb",
                            pivot: [4.25, 0.0, 0.8333],
                            rot: [0.0, 0.0, 0.0],
                            boxes: &[AcBox {
                                u: 107.0,
                                v: 68.0,
                                pos: [-1.0, -3.0, -1.0],
                                size: [2.0, 6.0, 9.0],
                                inflate: 0.0,
                                mirror: false,
                            }],
                            children: &[],
                        },
                        AcPartSpec {
                            name: "rthumb2",
                            pivot: [-3.5, 0.0, 0.8333],
                            rot: [0.0, 0.0, 0.0],
                            boxes: &[AcBox {
                                u: 107.0,
                                v: 68.0,
                                pos: [-1.0, -3.0, -1.0],
                                size: [2.0, 6.0, 9.0],
                                inflate: 0.0,
                                mirror: true,
                            }],
                            children: &[],
                        },
                    ],
                }],
            }],
        },
        AcPartSpec {
            name: "lupperArm",
            pivot: [9.75, -54.5, 6.0],
            rot: [0.0, 0.0, -1.5708],
            boxes: &[AcBox {
                u: 30.0,
                v: 162.0,
                pos: [-0.75, -6.5, -4.0],
                size: [6.0, 27.0, 8.0],
                inflate: 0.01,
                mirror: false,
            }],
            children: &[AcPartSpec {
                name: "lupperForeArm",
                pivot: [2.5, 17.5, -0.5],
                rot: [0.0, 0.0, 0.0],
                boxes: &[AcBox {
                    u: 79.0,
                    v: 127.0,
                    pos: [-2.5, -1.0, -4.5],
                    size: [5.0, 32.0, 10.0],
                    inflate: 0.0,
                    mirror: false,
                }],
                children: &[AcPartSpec {
                    name: "lupperHand",
                    pivot: [-1.75, 29.5, 0.5],
                    rot: [0.0, 0.0, 0.0],
                    boxes: &[AcBox {
                        u: 0.0,
                        v: 136.0,
                        pos: [-2.5, -1.5, -7.0],
                        size: [5.0, 19.0, 14.0],
                        inflate: 0.0,
                        mirror: false,
                    }],
                    children: &[
                        AcPartSpec {
                            name: "lupperFinger",
                            pivot: [2.5, 16.5, -5.5],
                            rot: [0.0, 0.0, 0.0],
                            boxes: &[
                                AcBox {
                                    u: 0.0,
                                    v: 107.0,
                                    pos: [-2.0, -1.0, -2.0],
                                    size: [6.0, 11.0, 4.0],
                                    inflate: 0.0,
                                    mirror: false,
                                },
                                AcBox {
                                    u: 92.0,
                                    v: 62.0,
                                    pos: [-12.0, 10.0, -1.0],
                                    size: [16.0, 4.0, 2.0],
                                    inflate: 0.0,
                                    mirror: false,
                                },
                            ],
                            children: &[],
                        },
                        AcPartSpec {
                            name: "lupperThumb",
                            pivot: [2.5, -0.5, -6.5],
                            rot: [-1.5708, 0.0, 0.0],
                            boxes: &[
                                AcBox {
                                    u: 0.0,
                                    v: 107.0,
                                    pos: [-2.0, -1.0, -2.0],
                                    size: [6.0, 11.0, 4.0],
                                    inflate: 0.0,
                                    mirror: false,
                                },
                                AcBox {
                                    u: 92.0,
                                    v: 62.0,
                                    pos: [-12.0, 10.0, -1.0],
                                    size: [16.0, 4.0, 2.0],
                                    inflate: 0.0,
                                    mirror: false,
                                },
                            ],
                            children: &[],
                        },
                        AcPartSpec {
                            name: "lupperThumb2",
                            pivot: [2.5, -0.5, 6.5],
                            rot: [1.5708, 0.0, 0.0],
                            boxes: &[
                                AcBox {
                                    u: 0.0,
                                    v: 107.0,
                                    pos: [-2.0, -1.0, -2.0],
                                    size: [6.0, 11.0, 4.0],
                                    inflate: 0.0,
                                    mirror: false,
                                },
                                AcBox {
                                    u: 92.0,
                                    v: 62.0,
                                    pos: [-12.0, 10.0, -1.0],
                                    size: [16.0, 4.0, 2.0],
                                    inflate: 0.0,
                                    mirror: false,
                                },
                            ],
                            children: &[],
                        },
                        AcPartSpec {
                            name: "lupperFinger2",
                            pivot: [2.5, 16.5, 0.0],
                            rot: [0.0, 0.0, 0.0],
                            boxes: &[
                                AcBox {
                                    u: 0.0,
                                    v: 107.0,
                                    pos: [-2.0, -1.0, -2.0],
                                    size: [6.0, 11.0, 4.0],
                                    inflate: 0.0,
                                    mirror: false,
                                },
                                AcBox {
                                    u: 92.0,
                                    v: 62.0,
                                    pos: [-12.0, 10.0, -1.0],
                                    size: [16.0, 4.0, 2.0],
                                    inflate: 0.0,
                                    mirror: false,
                                },
                            ],
                            children: &[],
                        },
                        AcPartSpec {
                            name: "lupperFinger3",
                            pivot: [2.5, 16.5, 5.5],
                            rot: [0.0, 0.0, 0.0],
                            boxes: &[
                                AcBox {
                                    u: 0.0,
                                    v: 107.0,
                                    pos: [-2.0, -1.0, -2.0],
                                    size: [6.0, 11.0, 4.0],
                                    inflate: 0.0,
                                    mirror: false,
                                },
                                AcBox {
                                    u: 92.0,
                                    v: 62.0,
                                    pos: [-12.0, 10.0, -1.0],
                                    size: [16.0, 4.0, 2.0],
                                    inflate: 0.0,
                                    mirror: false,
                                },
                            ],
                            children: &[],
                        },
                    ],
                }],
            }],
        },
        AcPartSpec {
            name: "rupperArm",
            pivot: [-9.75, -54.5, 6.0],
            rot: [0.0, 0.0, 1.5708],
            boxes: &[AcBox {
                u: 30.0,
                v: 162.0,
                pos: [-5.25, -6.5, -4.0],
                size: [6.0, 27.0, 8.0],
                inflate: 0.01,
                mirror: true,
            }],
            children: &[AcPartSpec {
                name: "rupperForeArm",
                pivot: [-2.5, 17.5, -0.5],
                rot: [0.0, 0.0, 0.0],
                boxes: &[AcBox {
                    u: 79.0,
                    v: 127.0,
                    pos: [-2.5, -1.0, -4.5],
                    size: [5.0, 32.0, 10.0],
                    inflate: 0.0,
                    mirror: true,
                }],
                children: &[AcPartSpec {
                    name: "rupperHand",
                    pivot: [1.75, 29.5, 0.5],
                    rot: [0.0, 0.0, 0.0],
                    boxes: &[AcBox {
                        u: 0.0,
                        v: 136.0,
                        pos: [-2.5, -1.5, -7.0],
                        size: [5.0, 19.0, 14.0],
                        inflate: 0.0,
                        mirror: true,
                    }],
                    children: &[
                        AcPartSpec {
                            name: "rupperFinger",
                            pivot: [-2.5, 16.5, -5.5],
                            rot: [0.0, 0.0, 0.0],
                            boxes: &[
                                AcBox {
                                    u: 0.0,
                                    v: 107.0,
                                    pos: [-4.0, -1.0, -2.0],
                                    size: [6.0, 11.0, 4.0],
                                    inflate: 0.0,
                                    mirror: true,
                                },
                                AcBox {
                                    u: 92.0,
                                    v: 62.0,
                                    pos: [-4.0, 10.0, -1.0],
                                    size: [16.0, 4.0, 2.0],
                                    inflate: 0.0,
                                    mirror: true,
                                },
                            ],
                            children: &[],
                        },
                        AcPartSpec {
                            name: "rupperThumb",
                            pivot: [-2.5, -0.5, -6.5],
                            rot: [-1.5708, 0.0, 0.0],
                            boxes: &[
                                AcBox {
                                    u: 0.0,
                                    v: 107.0,
                                    pos: [-4.0, -1.0, -2.0],
                                    size: [6.0, 11.0, 4.0],
                                    inflate: 0.0,
                                    mirror: true,
                                },
                                AcBox {
                                    u: 92.0,
                                    v: 62.0,
                                    pos: [-4.0, 10.0, -1.0],
                                    size: [16.0, 4.0, 2.0],
                                    inflate: 0.0,
                                    mirror: true,
                                },
                            ],
                            children: &[],
                        },
                        AcPartSpec {
                            name: "rupperThumb2",
                            pivot: [-2.5, -0.5, 6.5],
                            rot: [1.5708, 0.0, 0.0],
                            boxes: &[
                                AcBox {
                                    u: 0.0,
                                    v: 107.0,
                                    pos: [-4.0, -1.0, -2.0],
                                    size: [6.0, 11.0, 4.0],
                                    inflate: 0.0,
                                    mirror: true,
                                },
                                AcBox {
                                    u: 92.0,
                                    v: 62.0,
                                    pos: [-4.0, 10.0, -1.0],
                                    size: [16.0, 4.0, 2.0],
                                    inflate: 0.0,
                                    mirror: true,
                                },
                            ],
                            children: &[],
                        },
                        AcPartSpec {
                            name: "rupperFinger2",
                            pivot: [-2.5, 16.5, 0.0],
                            rot: [0.0, 0.0, 0.0],
                            boxes: &[
                                AcBox {
                                    u: 0.0,
                                    v: 107.0,
                                    pos: [-4.0, -1.0, -2.0],
                                    size: [6.0, 11.0, 4.0],
                                    inflate: 0.0,
                                    mirror: true,
                                },
                                AcBox {
                                    u: 92.0,
                                    v: 62.0,
                                    pos: [-4.0, 10.0, -1.0],
                                    size: [16.0, 4.0, 2.0],
                                    inflate: 0.0,
                                    mirror: true,
                                },
                            ],
                            children: &[],
                        },
                        AcPartSpec {
                            name: "rupperFinger3",
                            pivot: [-2.5, 16.5, 5.5],
                            rot: [0.0, 0.0, 0.0],
                            boxes: &[
                                AcBox {
                                    u: 0.0,
                                    v: 107.0,
                                    pos: [-4.0, -1.0, -2.0],
                                    size: [6.0, 11.0, 4.0],
                                    inflate: 0.0,
                                    mirror: true,
                                },
                                AcBox {
                                    u: 92.0,
                                    v: 62.0,
                                    pos: [-4.0, 10.0, -1.0],
                                    size: [16.0, 4.0, 2.0],
                                    inflate: 0.0,
                                    mirror: true,
                                },
                            ],
                            children: &[],
                        },
                    ],
                }],
            }],
        },
        AcPartSpec {
            name: "hips",
            pivot: [0.0, -49.0, 8.0],
            rot: [0.0, 0.0, 0.0],
            boxes: &[],
            children: &[
                AcPartSpec {
                    name: "cube_r3",
                    pivot: [0.0, 0.0, 0.0],
                    rot: [-0.3927, 0.0, 0.0],
                    boxes: &[AcBox {
                        u: 0.0,
                        v: 56.0,
                        pos: [-7.0, -3.0, -2.0],
                        size: [14.0, 22.0, 29.0],
                        inflate: 0.0,
                        mirror: false,
                    }],
                    children: &[],
                },
                AcPartSpec {
                    name: "lthigh",
                    pivot: [6.0, 17.0, 17.0],
                    rot: [-0.7854, -0.7854, -0.3927],
                    boxes: &[AcBox {
                        u: 39.0,
                        v: 127.0,
                        pos: [-2.0, -3.0, -5.0],
                        size: [7.0, 22.0, 13.0],
                        inflate: 0.01,
                        mirror: false,
                    }],
                    children: &[AcPartSpec {
                        name: "lcalf",
                        pivot: [1.5, 19.25, 7.5],
                        rot: [0.0, 0.0, 0.0],
                        boxes: &[AcBox {
                            u: 0.0,
                            v: 107.0,
                            pos: [-2.5, -8.25, -2.5],
                            size: [5.0, 8.0, 21.0],
                            inflate: 0.0,
                            mirror: false,
                        }],
                        children: &[AcPartSpec {
                            name: "lfoot",
                            pivot: [0.0, -2.25, 17.75],
                            rot: [-0.3491, -0.3927, 0.0],
                            boxes: &[AcBox {
                                u: 31.0,
                                v: 107.0,
                                pos: [-4.5, -2.0, -1.0],
                                size: [9.0, 13.0, 3.0],
                                inflate: 0.0,
                                mirror: false,
                            }],
                            children: &[
                                AcPartSpec {
                                    name: "ltoe",
                                    pivot: [-4.0, 10.0, -1.0],
                                    rot: [0.0, 0.0, 0.0],
                                    boxes: &[AcBox {
                                        u: 57.0,
                                        v: 57.0,
                                        pos: [-1.0, -1.0, -2.0],
                                        size: [2.0, 8.0, 5.0],
                                        inflate: 0.0,
                                        mirror: false,
                                    }],
                                    children: &[],
                                },
                                AcPartSpec {
                                    name: "ltoe2",
                                    pivot: [4.0, 10.0, -1.0],
                                    rot: [0.0, 0.0, 0.0],
                                    boxes: &[AcBox {
                                        u: 57.0,
                                        v: 57.0,
                                        pos: [-1.0, -1.0, -2.0],
                                        size: [2.0, 8.0, 5.0],
                                        inflate: 0.0,
                                        mirror: true,
                                    }],
                                    children: &[],
                                },
                                AcPartSpec {
                                    name: "ltoe3",
                                    pivot: [0.0, 10.0, -1.0],
                                    rot: [0.0, 0.0, 0.0],
                                    boxes: &[AcBox {
                                        u: 57.0,
                                        v: 57.0,
                                        pos: [-1.0, -1.0, -2.0],
                                        size: [2.0, 8.0, 5.0],
                                        inflate: 0.0,
                                        mirror: false,
                                    }],
                                    children: &[],
                                },
                            ],
                        }],
                    }],
                },
                AcPartSpec {
                    name: "rthigh",
                    pivot: [-6.0, 17.0, 17.0],
                    rot: [-0.7854, 0.7854, 0.3927],
                    boxes: &[AcBox {
                        u: 39.0,
                        v: 127.0,
                        pos: [-5.0, -3.0, -5.0],
                        size: [7.0, 22.0, 13.0],
                        inflate: 0.01,
                        mirror: true,
                    }],
                    children: &[AcPartSpec {
                        name: "rcalf",
                        pivot: [-1.5, 19.25, 7.5],
                        rot: [0.0, 0.0, 0.0],
                        boxes: &[AcBox {
                            u: 0.0,
                            v: 107.0,
                            pos: [-2.5, -8.25, -2.5],
                            size: [5.0, 8.0, 21.0],
                            inflate: 0.0,
                            mirror: true,
                        }],
                        children: &[AcPartSpec {
                            name: "rfoot",
                            pivot: [0.0, -2.25, 17.75],
                            rot: [-0.3927, 0.3927, 0.0],
                            boxes: &[AcBox {
                                u: 31.0,
                                v: 107.0,
                                pos: [-4.5, -2.0, -1.0],
                                size: [9.0, 13.0, 3.0],
                                inflate: 0.0,
                                mirror: true,
                            }],
                            children: &[
                                AcPartSpec {
                                    name: "rtoe",
                                    pivot: [4.0, 10.0, -1.0],
                                    rot: [0.0, 0.0, 0.0],
                                    boxes: &[AcBox {
                                        u: 57.0,
                                        v: 57.0,
                                        pos: [-1.0, -1.0, -2.0],
                                        size: [2.0, 8.0, 5.0],
                                        inflate: 0.0,
                                        mirror: true,
                                    }],
                                    children: &[],
                                },
                                AcPartSpec {
                                    name: "rtoe2",
                                    pivot: [-4.0, 10.0, -1.0],
                                    rot: [0.0, 0.0, 0.0],
                                    boxes: &[AcBox {
                                        u: 57.0,
                                        v: 57.0,
                                        pos: [-1.0, -1.0, -2.0],
                                        size: [2.0, 8.0, 5.0],
                                        inflate: 0.0,
                                        mirror: false,
                                    }],
                                    children: &[],
                                },
                                AcPartSpec {
                                    name: "rtoe3",
                                    pivot: [0.0, 10.0, -1.0],
                                    rot: [0.0, 0.0, 0.0],
                                    boxes: &[AcBox {
                                        u: 57.0,
                                        v: 57.0,
                                        pos: [-1.0, -1.0, -2.0],
                                        size: [2.0, 8.0, 5.0],
                                        inflate: 0.0,
                                        mirror: true,
                                    }],
                                    children: &[],
                                },
                            ],
                        }],
                    }],
                },
                AcPartSpec {
                    name: "tail",
                    pivot: [0.0, 11.0, 22.4224],
                    rot: [0.0, 0.0, 0.0],
                    boxes: &[AcBox {
                        u: 109.0,
                        v: 132.0,
                        pos: [-2.0, -2.0, -2.4224],
                        size: [4.0, 4.0, 20.0],
                        inflate: 0.01,
                        mirror: false,
                    }],
                    children: &[AcPartSpec {
                        name: "tail2",
                        pivot: [0.0, 0.0, 17.0],
                        rot: [0.0, 0.0, 0.0],
                        boxes: &[AcBox {
                            u: 130.0,
                            v: 0.0,
                            pos: [-1.0, -1.0, 0.5776],
                            size: [2.0, 2.0, 20.0],
                            inflate: 0.01,
                            mirror: false,
                        }],
                        children: &[],
                    }],
                },
            ],
        },
        AcPartSpec {
            name: "neck",
            pivot: [0.0, -44.0, -14.0],
            rot: [0.0, 0.0, 0.0],
            boxes: &[AcBox {
                u: 62.0,
                v: 83.0,
                pos: [-5.0, -13.0, -23.0],
                size: [10.0, 20.0, 24.0],
                inflate: 0.0,
                mirror: false,
            }],
            children: &[
                AcPartSpec {
                    name: "cube_r4",
                    pivot: [0.0, -13.0, -3.0],
                    rot: [-1.2217, 0.0, 0.0],
                    boxes: &[AcBox {
                        u: 92.0,
                        v: 68.0,
                        pos: [-5.0, -8.0, 0.0],
                        size: [10.0, 8.0, 0.0],
                        inflate: 0.0,
                        mirror: false,
                    }],
                    children: &[],
                },
                AcPartSpec {
                    name: "cube_r5",
                    pivot: [0.0, -13.0, -13.0],
                    rot: [-1.2217, 0.0, 0.0],
                    boxes: &[AcBox {
                        u: 106.0,
                        v: 98.0,
                        pos: [-5.0, -8.0, 0.0],
                        size: [10.0, 8.0, 0.0],
                        inflate: 0.0,
                        mirror: false,
                    }],
                    children: &[],
                },
                AcPartSpec {
                    name: "cube_r6",
                    pivot: [0.0, -13.0, -23.0],
                    rot: [-1.2217, 0.0, 0.0],
                    boxes: &[AcBox {
                        u: 66.0,
                        v: 127.0,
                        pos: [-5.0, -8.0, 0.0],
                        size: [10.0, 8.0, 0.0],
                        inflate: 0.0,
                        mirror: false,
                    }],
                    children: &[],
                },
                AcPartSpec {
                    name: "skull",
                    pivot: [0.0, -7.0, -18.0],
                    rot: [0.0, 0.0, 0.0],
                    boxes: &[
                        AcBox {
                            u: 114.0,
                            v: 190.0,
                            pos: [-5.5, 7.0, -21.5],
                            size: [11.0, 6.0, 23.0],
                            inflate: 0.01,
                            mirror: false,
                        },
                        AcBox {
                            u: 106.0,
                            v: 62.0,
                            pos: [-6.0, -2.0, -22.0],
                            size: [12.0, 12.0, 24.0],
                            inflate: 0.01,
                            mirror: false,
                        },
                        AcBox {
                            u: 232.0,
                            v: 0.0,
                            pos: [-6.0, -10.0, -22.5],
                            size: [12.0, 14.0, 0.0],
                            inflate: 0.01,
                            mirror: false,
                        },
                    ],
                    children: &[
                        AcPartSpec {
                            name: "rBigear",
                            pivot: [-4.5, -1.0, 3.0],
                            rot: [0.0, 0.0, -0.7418],
                            boxes: &[
                                AcBox {
                                    u: 0.0,
                                    v: 0.0,
                                    pos: [-10.5, -15.0, -1.0],
                                    size: [10.0, 19.0, 2.0],
                                    inflate: 0.0,
                                    mirror: false,
                                },
                                AcBox {
                                    u: 158.0,
                                    v: 7.0,
                                    pos: [-6.5, -26.0, -1.0],
                                    size: [6.0, 11.0, 2.0],
                                    inflate: 0.0,
                                    mirror: false,
                                },
                            ],
                            children: &[],
                        },
                        AcPartSpec {
                            name: "lBigear",
                            pivot: [4.5, -1.0, 3.0],
                            rot: [0.0, 0.0, 0.7418],
                            boxes: &[
                                AcBox {
                                    u: 0.0,
                                    v: 0.0,
                                    pos: [0.5, -15.0, -1.0],
                                    size: [10.0, 19.0, 2.0],
                                    inflate: 0.0,
                                    mirror: true,
                                },
                                AcBox {
                                    u: 158.0,
                                    v: 7.0,
                                    pos: [0.5, -26.0, -1.0],
                                    size: [6.0, 11.0, 2.0],
                                    inflate: 0.0,
                                    mirror: true,
                                },
                            ],
                            children: &[],
                        },
                        AcPartSpec {
                            name: "rear",
                            pivot: [-4.5, 0.5, 4.5],
                            rot: [0.0, 0.2182, -0.1745],
                            boxes: &[
                                AcBox {
                                    u: 137.0,
                                    v: 132.0,
                                    pos: [-18.5, -0.5, -1.5],
                                    size: [18.0, 9.0, 2.0],
                                    inflate: 0.0,
                                    mirror: false,
                                },
                                AcBox {
                                    u: 0.0,
                                    v: 78.0,
                                    pos: [-28.5, -0.5, -1.5],
                                    size: [10.0, 5.0, 2.0],
                                    inflate: 0.0,
                                    mirror: false,
                                },
                            ],
                            children: &[],
                        },
                        AcPartSpec {
                            name: "lear",
                            pivot: [4.5, 0.5, 4.5],
                            rot: [0.0, -0.2182, 0.1745],
                            boxes: &[
                                AcBox {
                                    u: 137.0,
                                    v: 132.0,
                                    pos: [0.5, -0.5, -1.5],
                                    size: [18.0, 9.0, 2.0],
                                    inflate: 0.0,
                                    mirror: true,
                                },
                                AcBox {
                                    u: 0.0,
                                    v: 78.0,
                                    pos: [18.5, -0.5, -1.5],
                                    size: [10.0, 5.0, 2.0],
                                    inflate: 0.0,
                                    mirror: true,
                                },
                            ],
                            children: &[],
                        },
                        AcPartSpec {
                            name: "jaw",
                            pivot: [0.0, 9.5, 0.0],
                            rot: [0.0, 0.0, 0.0],
                            boxes: &[
                                AcBox {
                                    u: 106.0,
                                    v: 103.0,
                                    pos: [-6.0, 0.5, -22.0],
                                    size: [12.0, 5.0, 24.0],
                                    inflate: 0.0,
                                    mirror: false,
                                },
                                AcBox {
                                    u: 57.0,
                                    v: 62.0,
                                    pos: [-5.0, -4.5, -21.0],
                                    size: [10.0, 5.0, 15.0],
                                    inflate: 0.0,
                                    mirror: false,
                                },
                            ],
                            children: &[],
                        },
                    ],
                },
            ],
        },
    ],
}];

static MODEL_FROSTMINTSPEARMODEL_TEX: [f32; 2] = [32.0, 32.0];
static MODEL_FROSTMINTSPEARMODEL: &[AcPartSpec] = &[AcPartSpec {
    name: "spear",
    pivot: [0.0, 15.0, 0.0],
    rot: [0.0, 0.0, 0.0],
    boxes: &[AcBox {
        u: 0.0,
        v: 0.0,
        pos: [-0.5, -20.0, -0.5],
        size: [1.0, 29.0, 1.0],
        inflate: 0.0,
        mirror: false,
    }],
    children: &[
        AcPartSpec {
            name: "cube_r1",
            pivot: [0.0, -23.0, 0.0],
            rot: [0.7854, 0.0, 0.0],
            boxes: &[AcBox {
                u: 7.0,
                v: 8.0,
                pos: [0.0, -6.0, -6.0],
                size: [0.0, 12.0, 12.0],
                inflate: 0.0,
                mirror: false,
            }],
            children: &[],
        },
        AcPartSpec {
            name: "cube_r2",
            pivot: [0.0, -18.0, 0.0],
            rot: [0.7854, 0.0, 0.0],
            boxes: &[AcBox {
                u: 4.0,
                v: 1.0,
                pos: [0.0, -3.0, -6.0],
                size: [0.0, 9.0, 9.0],
                inflate: 0.0,
                mirror: false,
            }],
            children: &[],
        },
        AcPartSpec {
            name: "cube_r3",
            pivot: [0.0, 8.0, 0.0],
            rot: [0.7854, 0.0, 0.0],
            boxes: &[AcBox {
                u: 20.0,
                v: 1.0,
                pos: [0.0, -3.0, -2.0],
                size: [0.0, 5.0, 5.0],
                inflate: 0.0,
                mirror: false,
            }],
            children: &[],
        },
    ],
}];

static MODEL_GAMMAROACHMODEL_TEX: [f32; 2] = [128.0, 128.0];
static MODEL_GAMMAROACHMODEL: &[AcPartSpec] = &[AcPartSpec {
    name: "body",
    pivot: [0.0, 14.5, 0.0],
    rot: [0.0, 0.0, 0.0],
    boxes: &[
        AcBox {
            u: 33.0,
            v: 22.0,
            pos: [0.0, -6.5, 2.0],
            size: [0.0, 5.0, 11.0],
            inflate: 0.0,
            mirror: false,
        },
        AcBox {
            u: 0.0,
            v: 0.0,
            pos: [-5.0, -2.5, -6.0],
            size: [10.0, 5.0, 19.0],
            inflate: 0.0,
            mirror: false,
        },
    ],
    children: &[
        AcPartSpec {
            name: "bodyThing2",
            pivot: [-5.0, -2.5, 7.5],
            rot: [0.0, 0.0, -0.7854],
            boxes: &[AcBox {
                u: 22.0,
                v: 36.0,
                pos: [0.0, -4.0, -5.5],
                size: [0.0, 5.0, 11.0],
                inflate: 0.0,
                mirror: true,
            }],
            children: &[],
        },
        AcPartSpec {
            name: "bodyThing",
            pivot: [5.0, -2.5, 7.5],
            rot: [0.0, 0.0, 0.7854],
            boxes: &[AcBox {
                u: 22.0,
                v: 36.0,
                pos: [0.0, -4.0, -5.5],
                size: [0.0, 5.0, 11.0],
                inflate: 0.0,
                mirror: false,
            }],
            children: &[],
        },
        AcPartSpec {
            name: "ltail",
            pivot: [3.5, 1.5, 13.0],
            rot: [0.0, 0.0, 0.0],
            boxes: &[AcBox {
                u: 39.0,
                v: 24.0,
                pos: [-3.5, 0.0, 0.0],
                size: [8.0, 0.0, 4.0],
                inflate: 0.0,
                mirror: false,
            }],
            children: &[],
        },
        AcPartSpec {
            name: "rtail",
            pivot: [-3.5, 1.5, 13.0],
            rot: [0.0, 0.0, 0.0],
            boxes: &[AcBox {
                u: 39.0,
                v: 24.0,
                pos: [-4.5, 0.0, 0.0],
                size: [8.0, 0.0, 4.0],
                inflate: 0.0,
                mirror: true,
            }],
            children: &[],
        },
        AcPartSpec {
            name: "mtail",
            pivot: [0.0, 0.5, 13.0],
            rot: [0.0, 0.0, 0.0],
            boxes: &[AcBox {
                u: 30.0,
                v: 7.0,
                pos: [-3.0, 0.0, 0.0],
                size: [6.0, 0.0, 9.0],
                inflate: 0.0,
                mirror: false,
            }],
            children: &[],
        },
        AcPartSpec {
            name: "carapace",
            pivot: [0.0, -2.5, -6.0],
            rot: [0.0, 0.0, 0.0],
            boxes: &[
                AcBox {
                    u: 0.0,
                    v: 41.0,
                    pos: [0.0, -4.0, -2.5],
                    size: [0.0, 5.0, 11.0],
                    inflate: 0.0,
                    mirror: false,
                },
                AcBox {
                    u: 0.0,
                    v: 33.0,
                    pos: [-6.0, -1.0, -0.5],
                    size: [12.0, 5.0, 9.0],
                    inflate: 0.0,
                    mirror: false,
                },
                AcBox {
                    u: 6.0,
                    v: 8.0,
                    pos: [4.0, -3.0, -0.5],
                    size: [2.0, 2.0, 2.0],
                    inflate: 0.0,
                    mirror: false,
                },
                AcBox {
                    u: 0.0,
                    v: 6.0,
                    pos: [-6.0, -3.0, -0.5],
                    size: [2.0, 2.0, 2.0],
                    inflate: 0.0,
                    mirror: false,
                },
            ],
            children: &[AcPartSpec {
                name: "head",
                pivot: [0.0, 2.0, 0.5],
                rot: [0.0, 0.0, 0.0],
                boxes: &[
                    AcBox {
                        u: 42.0,
                        v: 38.0,
                        pos: [-3.5, -1.5, -4.0],
                        size: [7.0, 4.0, 4.0],
                        inflate: 0.0,
                        mirror: false,
                    },
                    AcBox {
                        u: 0.0,
                        v: 0.0,
                        pos: [-3.0, 0.0, -3.5],
                        size: [6.0, 3.0, 3.0],
                        inflate: 0.0,
                        mirror: false,
                    },
                ],
                children: &[
                    AcPartSpec {
                        name: "lantennae",
                        pivot: [2.5, 0.75, -3.0],
                        rot: [0.0, 0.0, 0.0],
                        boxes: &[],
                        children: &[AcPartSpec {
                            name: "antenna1Thing",
                            pivot: [-0.5, 0.0, 0.0],
                            rot: [0.0, 0.0, -0.7854],
                            boxes: &[AcBox {
                                u: 0.0,
                                v: 24.0,
                                pos: [-2.0, 0.0, -7.5],
                                size: [17.0, 0.0, 9.0],
                                inflate: 0.0,
                                mirror: false,
                            }],
                            children: &[],
                        }],
                    },
                    AcPartSpec {
                        name: "rantennae",
                        pivot: [-2.5, 0.75, -3.0],
                        rot: [0.0, 0.0, 0.0],
                        boxes: &[],
                        children: &[AcPartSpec {
                            name: "atenna2Thing",
                            pivot: [0.5, 0.0, 0.0],
                            rot: [0.0, 0.0, 0.7854],
                            boxes: &[AcBox {
                                u: 0.0,
                                v: 24.0,
                                pos: [-15.0, 0.0, -7.5],
                                size: [17.0, 0.0, 9.0],
                                inflate: 0.0,
                                mirror: true,
                            }],
                            children: &[],
                        }],
                    },
                ],
            }],
        },
        AcPartSpec {
            name: "rleg",
            pivot: [-1.5, 2.0, -5.0],
            rot: [0.0, 0.0, 0.0],
            boxes: &[],
            children: &[AcPartSpec {
                name: "cube_r5",
                pivot: [0.0, 0.5, 0.0],
                rot: [0.0, -0.7854, 0.0],
                boxes: &[AcBox {
                    u: 58.0,
                    v: 12.0,
                    pos: [-11.5, -1.0, 0.0],
                    size: [12.0, 8.0, 0.0],
                    inflate: 0.0,
                    mirror: true,
                }],
                children: &[],
            }],
        },
        AcPartSpec {
            name: "rleg2",
            pivot: [-1.5, 2.0, -1.5],
            rot: [0.0, 0.0, 0.0],
            boxes: &[AcBox {
                u: 49.0,
                v: 0.0,
                pos: [-11.5, -3.5, 0.0],
                size: [12.0, 11.0, 0.0],
                inflate: 0.0,
                mirror: true,
            }],
            children: &[],
        },
        AcPartSpec {
            name: "rleg3",
            pivot: [-1.5, 2.0, 2.0],
            rot: [0.0, 0.7854, 0.0],
            boxes: &[AcBox {
                u: 0.0,
                v: 57.0,
                pos: [-20.5, -3.5, 0.0],
                size: [21.0, 11.0, 0.0],
                inflate: 0.0,
                mirror: true,
            }],
            children: &[],
        },
        AcPartSpec {
            name: "lleg",
            pivot: [1.5, 2.0, -5.0],
            rot: [0.0, 0.7854, 0.0],
            boxes: &[AcBox {
                u: 58.0,
                v: 12.0,
                pos: [-0.5, -0.5, 0.0],
                size: [12.0, 8.0, 0.0],
                inflate: 0.0,
                mirror: false,
            }],
            children: &[],
        },
        AcPartSpec {
            name: "lleg2",
            pivot: [1.5, 2.0, -1.5],
            rot: [0.0, 0.0, 0.0],
            boxes: &[AcBox {
                u: 49.0,
                v: 0.0,
                pos: [-0.5, -3.5, 0.0],
                size: [12.0, 11.0, 0.0],
                inflate: 0.0,
                mirror: false,
            }],
            children: &[],
        },
        AcPartSpec {
            name: "lleg3",
            pivot: [1.5, 2.0, 2.0],
            rot: [0.0, -0.7854, 0.0],
            boxes: &[AcBox {
                u: 0.0,
                v: 57.0,
                pos: [-0.5, -3.5, 0.0],
                size: [21.0, 11.0, 0.0],
                inflate: 0.0,
                mirror: false,
            }],
            children: &[],
        },
    ],
}];

static MODEL_GINGERBREADMANMODEL_TEX: [f32; 2] = [32.0, 32.0];
static MODEL_GINGERBREADMANMODEL: &[AcPartSpec] = &[AcPartSpec {
    name: "main",
    pivot: [0.0, 24.0, 0.0],
    rot: [0.0, 0.0, 0.0],
    boxes: &[],
    children: &[AcPartSpec {
        name: "body",
        pivot: [0.0, -6.5, -1.0],
        rot: [0.0, 0.0, 0.0],
        boxes: &[
            AcBox {
                u: 14.0,
                v: 14.0,
                pos: [-2.5, -2.5, -1.0],
                size: [5.0, 5.0, 2.0],
                inflate: 0.26,
                mirror: false,
            },
            AcBox {
                u: 0.0,
                v: 16.0,
                pos: [-2.5, -2.5, -1.0],
                size: [5.0, 5.0, 2.0],
                inflate: 0.01,
                mirror: false,
            },
        ],
        children: &[
            AcPartSpec {
                name: "head",
                pivot: [0.0, -2.5, 0.0],
                rot: [0.0, 0.0, 0.0],
                boxes: &[
                    AcBox {
                        u: 0.0,
                        v: 8.0,
                        pos: [-3.0, -6.0, -1.0],
                        size: [6.0, 6.0, 2.0],
                        inflate: 0.02,
                        mirror: false,
                    },
                    AcBox {
                        u: 0.0,
                        v: 23.0,
                        pos: [3.0, -5.0, -1.0],
                        size: [2.0, 4.0, 2.0],
                        inflate: 0.02,
                        mirror: false,
                    },
                    AcBox {
                        u: 0.0,
                        v: 23.0,
                        pos: [-5.0, -5.0, -1.0],
                        size: [2.0, 4.0, 2.0],
                        inflate: 0.02,
                        mirror: true,
                    },
                    AcBox {
                        u: 13.0,
                        v: 28.0,
                        pos: [-5.0, -5.0, -1.0],
                        size: [2.0, 2.0, 2.0],
                        inflate: 0.02,
                        mirror: true,
                    },
                    AcBox {
                        u: 13.0,
                        v: 28.0,
                        pos: [3.0, -5.0, -1.0],
                        size: [2.0, 2.0, 2.0],
                        inflate: 0.02,
                        mirror: false,
                    },
                    AcBox {
                        u: 0.0,
                        v: 0.0,
                        pos: [-3.0, -6.0, -1.0],
                        size: [6.0, 6.0, 2.0],
                        inflate: 0.27,
                        mirror: false,
                    },
                ],
                children: &[],
            },
            AcPartSpec {
                name: "left_Leg",
                pivot: [2.0, 1.0, 0.0],
                rot: [0.0, 0.0, 0.0],
                boxes: &[],
                children: &[AcPartSpec {
                    name: "cube_r1",
                    pivot: [-1.0, -1.0, 0.0],
                    rot: [0.0, 0.0, -0.3927],
                    boxes: &[
                        AcBox {
                            u: 20.0,
                            v: 21.0,
                            pos: [-1.5, 1.5, -1.0],
                            size: [2.0, 5.0, 2.0],
                            inflate: 0.0,
                            mirror: false,
                        },
                        AcBox {
                            u: 12.0,
                            v: 21.0,
                            pos: [-1.5, 1.5, -1.0],
                            size: [2.0, 5.0, 2.0],
                            inflate: 0.25,
                            mirror: false,
                        },
                    ],
                    children: &[],
                }],
            },
            AcPartSpec {
                name: "right_Leg",
                pivot: [-2.0, 1.0, 0.0],
                rot: [0.0, 0.0, 0.0],
                boxes: &[],
                children: &[AcPartSpec {
                    name: "cube_r2",
                    pivot: [1.0, -1.0, 0.0],
                    rot: [0.0, 0.0, 0.3927],
                    boxes: &[
                        AcBox {
                            u: 20.0,
                            v: 21.0,
                            pos: [-0.5, 1.5, -1.0],
                            size: [2.0, 5.0, 2.0],
                            inflate: 0.0,
                            mirror: true,
                        },
                        AcBox {
                            u: 12.0,
                            v: 21.0,
                            pos: [-0.5, 1.5, -1.0],
                            size: [2.0, 5.0, 2.0],
                            inflate: 0.25,
                            mirror: true,
                        },
                    ],
                    children: &[],
                }],
            },
            AcPartSpec {
                name: "right_Arm",
                pivot: [-2.75, -1.5, 0.0],
                rot: [0.0, 0.0, 0.0],
                boxes: &[
                    AcBox {
                        u: 14.0,
                        v: 6.0,
                        pos: [-3.75, -1.0, -1.0],
                        size: [4.0, 2.0, 2.0],
                        inflate: 0.25,
                        mirror: true,
                    },
                    AcBox {
                        u: 16.0,
                        v: 0.0,
                        pos: [-3.75, -1.0, -1.0],
                        size: [4.0, 2.0, 2.0],
                        inflate: 0.0,
                        mirror: true,
                    },
                ],
                children: &[],
            },
            AcPartSpec {
                name: "left_Arm",
                pivot: [2.75, -1.5, 0.0],
                rot: [0.0, 0.0, 0.0],
                boxes: &[
                    AcBox {
                        u: 14.0,
                        v: 6.0,
                        pos: [-0.25, -1.0, -1.0],
                        size: [4.0, 2.0, 2.0],
                        inflate: 0.25,
                        mirror: false,
                    },
                    AcBox {
                        u: 16.0,
                        v: 0.0,
                        pos: [-0.25, -1.0, -1.0],
                        size: [4.0, 2.0, 2.0],
                        inflate: 0.0,
                        mirror: false,
                    },
                ],
                children: &[],
            },
        ],
    }],
}];

static MODEL_GLOOMOTHMODEL_TEX: [f32; 2] = [64.0, 64.0];
static MODEL_GLOOMOTHMODEL: &[AcPartSpec] = &[AcPartSpec {
    name: "root",
    pivot: [0.0, 17.5, 0.0],
    rot: [0.0, 0.0, 0.0],
    boxes: &[],
    children: &[
        AcPartSpec {
            name: "body",
            pivot: [0.0, 0.0, 0.0],
            rot: [0.0, 0.0, 0.0],
            boxes: &[
                AcBox {
                    u: 31.0,
                    v: 25.0,
                    pos: [-2.5, -2.5, -1.0],
                    size: [5.0, 5.0, 7.0],
                    inflate: 0.0,
                    mirror: false,
                },
                AcBox {
                    u: 0.0,
                    v: 32.0,
                    pos: [-3.0, -4.0, -6.0],
                    size: [6.0, 7.0, 5.0],
                    inflate: 0.0,
                    mirror: false,
                },
            ],
            children: &[
                AcPartSpec {
                    name: "head",
                    pivot: [0.0, -1.0, -5.5],
                    rot: [0.0, 0.0, 0.0],
                    boxes: &[AcBox {
                        u: 0.0,
                        v: 0.0,
                        pos: [-2.5, -2.0, -2.5],
                        size: [5.0, 4.0, 3.0],
                        inflate: 0.0,
                        mirror: false,
                    }],
                    children: &[
                        AcPartSpec {
                            name: "rantennae",
                            pivot: [-1.0, -2.0, -2.5],
                            rot: [0.0, 0.0, 0.0],
                            boxes: &[AcBox {
                                u: 22.0,
                                v: 38.0,
                                pos: [-7.5, -7.0, 0.0],
                                size: [8.0, 7.0, 0.0],
                                inflate: 0.0,
                                mirror: false,
                            }],
                            children: &[],
                        },
                        AcPartSpec {
                            name: "lantennae",
                            pivot: [1.0, -2.0, -2.5],
                            rot: [0.0, 0.0, 0.0],
                            boxes: &[AcBox {
                                u: 22.0,
                                v: 38.0,
                                pos: [-0.5, -7.0, 0.0],
                                size: [8.0, 7.0, 0.0],
                                inflate: 0.0,
                                mirror: true,
                            }],
                            children: &[],
                        },
                    ],
                },
                AcPartSpec {
                    name: "lWing",
                    pivot: [2.5, -2.0, -2.0],
                    rot: [0.0, 0.0, 0.0],
                    boxes: &[],
                    children: &[
                        AcPartSpec {
                            name: "lWing_b",
                            pivot: [0.0, 0.0, 0.0],
                            rot: [0.0, 0.0, 0.0],
                            boxes: &[AcBox {
                                u: 0.0,
                                v: 0.0,
                                pos: [-0.5, 0.0, -12.0],
                                size: [13.0, 0.0, 16.0],
                                inflate: 0.0,
                                mirror: false,
                            }],
                            children: &[],
                        },
                        AcPartSpec {
                            name: "lWing_s",
                            pivot: [0.0, 0.25, 0.0],
                            rot: [0.0, 0.0, 0.0],
                            boxes: &[AcBox {
                                u: 0.0,
                                v: 16.0,
                                pos: [0.0, 0.0, -2.0],
                                size: [11.0, 0.0, 16.0],
                                inflate: 0.0,
                                mirror: false,
                            }],
                            children: &[],
                        },
                    ],
                },
                AcPartSpec {
                    name: "rWing",
                    pivot: [-2.5, -2.0, -2.0],
                    rot: [0.0, 0.0, 0.0],
                    boxes: &[],
                    children: &[
                        AcPartSpec {
                            name: "rWing_b",
                            pivot: [0.0, 0.0, 0.0],
                            rot: [0.0, 0.0, 0.0],
                            boxes: &[AcBox {
                                u: 0.0,
                                v: 0.0,
                                pos: [-12.5, 0.0, -12.0],
                                size: [13.0, 0.0, 16.0],
                                inflate: 0.0,
                                mirror: true,
                            }],
                            children: &[],
                        },
                        AcPartSpec {
                            name: "rWing_s",
                            pivot: [0.0, 0.25, 0.0],
                            rot: [0.0, 0.0, 0.0],
                            boxes: &[AcBox {
                                u: 0.0,
                                v: 16.0,
                                pos: [-11.0, 0.0, -2.0],
                                size: [11.0, 0.0, 16.0],
                                inflate: 0.0,
                                mirror: true,
                            }],
                            children: &[],
                        },
                    ],
                },
            ],
        },
        AcPartSpec {
            name: "legs",
            pivot: [0.0, 2.5, -2.0],
            rot: [0.0, 0.0, 0.0],
            boxes: &[],
            children: &[
                AcPartSpec {
                    name: "lleg",
                    pivot: [1.0, 0.0, -2.0],
                    rot: [0.0, 0.0, 0.0],
                    boxes: &[AcBox {
                        u: 2.0,
                        v: 11.0,
                        pos: [-0.5, 0.0, 0.0],
                        size: [1.0, 4.0, 0.0],
                        inflate: 0.0,
                        mirror: true,
                    }],
                    children: &[],
                },
                AcPartSpec {
                    name: "rleg",
                    pivot: [-1.0, 0.0, -2.0],
                    rot: [0.0, 0.0, 0.0],
                    boxes: &[AcBox {
                        u: 2.0,
                        v: 11.0,
                        pos: [-0.5, 0.0, 0.0],
                        size: [1.0, 4.0, 0.0],
                        inflate: 0.0,
                        mirror: false,
                    }],
                    children: &[],
                },
                AcPartSpec {
                    name: "lleg2",
                    pivot: [1.0, 0.0, 0.0],
                    rot: [0.0, 0.0, 0.0],
                    boxes: &[AcBox {
                        u: 2.0,
                        v: 11.0,
                        pos: [-0.5, 0.0, 0.0],
                        size: [1.0, 4.0, 0.0],
                        inflate: 0.0,
                        mirror: true,
                    }],
                    children: &[],
                },
                AcPartSpec {
                    name: "rleg2",
                    pivot: [-1.0, 0.0, 0.0],
                    rot: [0.0, 0.0, 0.0],
                    boxes: &[AcBox {
                        u: 2.0,
                        v: 11.0,
                        pos: [-0.5, 0.0, 0.0],
                        size: [1.0, 4.0, 0.0],
                        inflate: 0.0,
                        mirror: false,
                    }],
                    children: &[],
                },
                AcPartSpec {
                    name: "rleg3",
                    pivot: [-1.0, 0.0, 2.0],
                    rot: [0.0, 0.0, 0.0],
                    boxes: &[AcBox {
                        u: 2.0,
                        v: 11.0,
                        pos: [-0.5, 0.0, 0.0],
                        size: [1.0, 4.0, 0.0],
                        inflate: 0.0,
                        mirror: false,
                    }],
                    children: &[],
                },
                AcPartSpec {
                    name: "lleg3",
                    pivot: [1.0, 0.0, 2.0],
                    rot: [0.0, 0.0, 0.0],
                    boxes: &[AcBox {
                        u: 2.0,
                        v: 11.0,
                        pos: [-0.5, 0.0, 0.0],
                        size: [1.0, 4.0, 0.0],
                        inflate: 0.0,
                        mirror: true,
                    }],
                    children: &[],
                },
            ],
        },
    ],
}];

static MODEL_GOSSAMERWORMMODEL_TEX: [f32; 2] = [128.0, 128.0];
static MODEL_GOSSAMERWORMMODEL: &[AcPartSpec] = &[AcPartSpec {
    name: "head",
    pivot: [0.0, 23.0, -5.75],
    rot: [0.0, 0.0, 0.0],
    boxes: &[
        AcBox {
            u: 0.0,
            v: 0.0,
            pos: [-4.0, -1.0, -5.25],
            size: [8.0, 2.0, 5.0],
            inflate: 0.0,
            mirror: false,
        },
        AcBox {
            u: 0.0,
            v: 44.0,
            pos: [-8.0, 0.0, -13.25],
            size: [16.0, 0.0, 8.0],
            inflate: 0.0,
            mirror: false,
        },
    ],
    children: &[
        AcPartSpec {
            name: "antennae",
            pivot: [4.0, 0.0, -4.25],
            rot: [0.0, 0.0, 0.0],
            boxes: &[AcBox {
                u: 0.0,
                v: 0.0,
                pos: [-2.0, 0.0, -1.0],
                size: [21.0, 0.0, 30.0],
                inflate: 0.0,
                mirror: false,
            }],
            children: &[],
        },
        AcPartSpec {
            name: "antennae2",
            pivot: [-4.0, 0.0, -4.25],
            rot: [0.0, 0.0, 0.0],
            boxes: &[AcBox {
                u: 0.0,
                v: 0.0,
                pos: [-19.0, 0.0, -1.0],
                size: [21.0, 0.0, 30.0],
                inflate: 0.0,
                mirror: true,
            }],
            children: &[],
        },
        AcPartSpec {
            name: "segment",
            pivot: [0.0, 0.0, -0.75],
            rot: [0.0, 0.0, 0.0],
            boxes: &[AcBox {
                u: 58.0,
                v: 70.0,
                pos: [-2.0, -1.0, 0.5],
                size: [4.0, 2.0, 14.0],
                inflate: 0.0,
                mirror: false,
            }],
            children: &[
                AcPartSpec {
                    name: "rflipperFront",
                    pivot: [2.0, 0.0, 4.5],
                    rot: [0.0, 0.0, 0.0],
                    boxes: &[AcBox {
                        u: 74.0,
                        v: 68.0,
                        pos: [0.0, 0.0, -3.0],
                        size: [17.0, 0.0, 6.0],
                        inflate: 0.0,
                        mirror: false,
                    }],
                    children: &[],
                },
                AcPartSpec {
                    name: "rflipperBack",
                    pivot: [2.0, 0.0, 11.5],
                    rot: [0.0, 0.0, 0.0],
                    boxes: &[AcBox {
                        u: 68.0,
                        v: 48.0,
                        pos: [0.0, 0.0, -3.0],
                        size: [17.0, 0.0, 6.0],
                        inflate: 0.0,
                        mirror: false,
                    }],
                    children: &[],
                },
                AcPartSpec {
                    name: "lflipperFront",
                    pivot: [-2.0, 0.0, 4.5],
                    rot: [0.0, 0.0, 0.0],
                    boxes: &[AcBox {
                        u: 68.0,
                        v: 42.0,
                        pos: [-17.0, 0.0, -3.0],
                        size: [17.0, 0.0, 6.0],
                        inflate: 0.0,
                        mirror: false,
                    }],
                    children: &[],
                },
                AcPartSpec {
                    name: "lflipperBack",
                    pivot: [-2.0, 0.0, 11.5],
                    rot: [0.0, 0.0, 0.0],
                    boxes: &[AcBox {
                        u: 66.0,
                        v: 24.0,
                        pos: [-17.0, 0.0, -3.0],
                        size: [17.0, 0.0, 6.0],
                        inflate: 0.0,
                        mirror: false,
                    }],
                    children: &[],
                },
                AcPartSpec {
                    name: "segment2",
                    pivot: [0.0, 0.0, 14.0],
                    rot: [0.0, 0.0, 0.0],
                    boxes: &[AcBox {
                        u: 58.0,
                        v: 70.0,
                        pos: [-2.0, -1.0, 0.5],
                        size: [4.0, 2.0, 14.0],
                        inflate: 0.0,
                        mirror: false,
                    }],
                    children: &[
                        AcPartSpec {
                            name: "rflipperFront2",
                            pivot: [2.0, 0.0, 4.5],
                            rot: [0.0, 0.0, 0.0],
                            boxes: &[AcBox {
                                u: 66.0,
                                v: 18.0,
                                pos: [0.0, 0.0, -3.0],
                                size: [17.0, 0.0, 6.0],
                                inflate: 0.0,
                                mirror: false,
                            }],
                            children: &[],
                        },
                        AcPartSpec {
                            name: "rflipperBack2",
                            pivot: [2.0, 0.0, 11.5],
                            rot: [0.0, 0.0, 0.0],
                            boxes: &[AcBox {
                                u: 66.0,
                                v: 18.0,
                                pos: [0.0, 0.0, -3.0],
                                size: [17.0, 0.0, 6.0],
                                inflate: 0.0,
                                mirror: false,
                            }],
                            children: &[],
                        },
                        AcPartSpec {
                            name: "lflipperFront2",
                            pivot: [-2.0, 0.0, 4.5],
                            rot: [0.0, 0.0, 0.0],
                            boxes: &[AcBox {
                                u: 66.0,
                                v: 6.0,
                                pos: [-17.0, 0.0, -3.0],
                                size: [17.0, 0.0, 6.0],
                                inflate: 0.0,
                                mirror: false,
                            }],
                            children: &[],
                        },
                        AcPartSpec {
                            name: "lflipperBack2",
                            pivot: [-2.0, 0.0, 11.5],
                            rot: [0.0, 0.0, 0.0],
                            boxes: &[AcBox {
                                u: 66.0,
                                v: 6.0,
                                pos: [-17.0, 0.0, -3.0],
                                size: [17.0, 0.0, 6.0],
                                inflate: 0.0,
                                mirror: false,
                            }],
                            children: &[],
                        },
                        AcPartSpec {
                            name: "segment3",
                            pivot: [0.0, 0.0, 14.0],
                            rot: [0.0, 0.0, 0.0],
                            boxes: &[AcBox {
                                u: 58.0,
                                v: 70.0,
                                pos: [-2.0, -1.0, 0.5],
                                size: [4.0, 2.0, 14.0],
                                inflate: 0.0,
                                mirror: false,
                            }],
                            children: &[
                                AcPartSpec {
                                    name: "rflipperFront3",
                                    pivot: [2.0, 0.0, 4.5],
                                    rot: [0.0, 0.0, 0.0],
                                    boxes: &[AcBox {
                                        u: 66.0,
                                        v: 18.0,
                                        pos: [0.0, 0.0, -3.0],
                                        size: [17.0, 0.0, 6.0],
                                        inflate: 0.0,
                                        mirror: false,
                                    }],
                                    children: &[],
                                },
                                AcPartSpec {
                                    name: "rflipperBack3",
                                    pivot: [2.0, 0.0, 11.5],
                                    rot: [0.0, 0.0, 0.0],
                                    boxes: &[AcBox {
                                        u: 66.0,
                                        v: 18.0,
                                        pos: [0.0, 0.0, -3.0],
                                        size: [17.0, 0.0, 6.0],
                                        inflate: 0.0,
                                        mirror: false,
                                    }],
                                    children: &[],
                                },
                                AcPartSpec {
                                    name: "lflipperFront3",
                                    pivot: [-2.0, 0.0, 4.5],
                                    rot: [0.0, 0.0, 0.0],
                                    boxes: &[AcBox {
                                        u: 66.0,
                                        v: 6.0,
                                        pos: [-17.0, 0.0, -3.0],
                                        size: [17.0, 0.0, 6.0],
                                        inflate: 0.0,
                                        mirror: false,
                                    }],
                                    children: &[],
                                },
                                AcPartSpec {
                                    name: "lflipperBack3",
                                    pivot: [-2.0, 0.0, 11.5],
                                    rot: [0.0, 0.0, 0.0],
                                    boxes: &[AcBox {
                                        u: 66.0,
                                        v: 6.0,
                                        pos: [-17.0, 0.0, -3.0],
                                        size: [17.0, 0.0, 6.0],
                                        inflate: 0.0,
                                        mirror: false,
                                    }],
                                    children: &[],
                                },
                                AcPartSpec {
                                    name: "segment4",
                                    pivot: [0.0, 0.0, 14.0],
                                    rot: [0.0, 0.0, 0.0],
                                    boxes: &[AcBox {
                                        u: 58.0,
                                        v: 70.0,
                                        pos: [-2.0, -1.0, 0.5],
                                        size: [4.0, 2.0, 14.0],
                                        inflate: 0.0,
                                        mirror: false,
                                    }],
                                    children: &[
                                        AcPartSpec {
                                            name: "rflipperFront4",
                                            pivot: [2.0, 0.0, 4.5],
                                            rot: [0.0, 0.0, 0.0],
                                            boxes: &[AcBox {
                                                u: 68.0,
                                                v: 48.0,
                                                pos: [0.0, 0.0, -3.0],
                                                size: [17.0, 0.0, 6.0],
                                                inflate: 0.0,
                                                mirror: false,
                                            }],
                                            children: &[],
                                        },
                                        AcPartSpec {
                                            name: "rflipperBack4",
                                            pivot: [2.0, 0.0, 11.5],
                                            rot: [0.0, 0.0, 0.0],
                                            boxes: &[AcBox {
                                                u: 68.0,
                                                v: 48.0,
                                                pos: [0.0, 0.0, -3.0],
                                                size: [17.0, 0.0, 6.0],
                                                inflate: 0.0,
                                                mirror: false,
                                            }],
                                            children: &[],
                                        },
                                        AcPartSpec {
                                            name: "lflipperFront4",
                                            pivot: [-2.0, 0.0, 4.5],
                                            rot: [0.0, 0.0, 0.0],
                                            boxes: &[AcBox {
                                                u: 66.0,
                                                v: 24.0,
                                                pos: [-17.0, 0.0, -3.0],
                                                size: [17.0, 0.0, 6.0],
                                                inflate: 0.0,
                                                mirror: false,
                                            }],
                                            children: &[],
                                        },
                                        AcPartSpec {
                                            name: "lflipperBack4",
                                            pivot: [-2.0, 0.0, 11.5],
                                            rot: [0.0, 0.0, 0.0],
                                            boxes: &[AcBox {
                                                u: 66.0,
                                                v: 24.0,
                                                pos: [-17.0, 0.0, -3.0],
                                                size: [17.0, 0.0, 6.0],
                                                inflate: 0.0,
                                                mirror: false,
                                            }],
                                            children: &[],
                                        },
                                        AcPartSpec {
                                            name: "segment5",
                                            pivot: [0.0, 0.0, 14.0],
                                            rot: [0.0, 0.0, 0.0],
                                            boxes: &[AcBox {
                                                u: 88.0,
                                                v: 86.0,
                                                pos: [-1.0, -0.5, 0.5],
                                                size: [2.0, 1.0, 14.0],
                                                inflate: 0.0,
                                                mirror: false,
                                            }],
                                            children: &[
                                                AcPartSpec {
                                                    name: "rflipperBack5",
                                                    pivot: [1.0, 0.0, 11.5],
                                                    rot: [0.0, 0.0, 0.0],
                                                    boxes: &[AcBox {
                                                        u: 74.0,
                                                        v: 68.0,
                                                        pos: [-0.25, 0.0, -3.0],
                                                        size: [16.0, 0.0, 6.0],
                                                        inflate: 0.0,
                                                        mirror: false,
                                                    }],
                                                    children: &[],
                                                },
                                                AcPartSpec {
                                                    name: "lflipperBack5",
                                                    pivot: [-1.0, 0.0, 11.5],
                                                    rot: [0.0, 0.0, 0.0],
                                                    boxes: &[AcBox {
                                                        u: 69.0,
                                                        v: 42.0,
                                                        pos: [-15.75, 0.0, -3.0],
                                                        size: [16.0, 0.0, 6.0],
                                                        inflate: 0.0,
                                                        mirror: false,
                                                    }],
                                                    children: &[],
                                                },
                                                AcPartSpec {
                                                    name: "rflipperFront5",
                                                    pivot: [1.0, 0.0, 4.5],
                                                    rot: [0.0, 0.0, 0.0],
                                                    boxes: &[AcBox {
                                                        u: 74.0,
                                                        v: 68.0,
                                                        pos: [-0.25, 0.0, -3.0],
                                                        size: [16.0, 0.0, 6.0],
                                                        inflate: 0.0,
                                                        mirror: false,
                                                    }],
                                                    children: &[],
                                                },
                                                AcPartSpec {
                                                    name: "lflipperFront5",
                                                    pivot: [-1.0, 0.0, 4.5],
                                                    rot: [0.0, 0.0, 0.0],
                                                    boxes: &[AcBox {
                                                        u: 69.0,
                                                        v: 42.0,
                                                        pos: [-15.75, 0.0, -3.0],
                                                        size: [16.0, 0.0, 6.0],
                                                        inflate: 0.0,
                                                        mirror: false,
                                                    }],
                                                    children: &[],
                                                },
                                                AcPartSpec {
                                                    name: "segment6",
                                                    pivot: [0.0, 0.0, 14.0],
                                                    rot: [0.0, 0.0, 0.0],
                                                    boxes: &[AcBox {
                                                        u: 88.0,
                                                        v: 86.0,
                                                        pos: [-1.0, -0.5, 0.5],
                                                        size: [2.0, 1.0, 14.0],
                                                        inflate: 0.0,
                                                        mirror: false,
                                                    }],
                                                    children: &[
                                                        AcPartSpec {
                                                            name: "rflipperBack6",
                                                            pivot: [1.0, 0.0, 10.0],
                                                            rot: [0.0, 0.0, 0.0],
                                                            boxes: &[AcBox {
                                                                u: 88.0,
                                                                v: 80.0,
                                                                pos: [-0.25, 0.0, -1.5],
                                                                size: [16.0, 0.0, 6.0],
                                                                inflate: 0.0,
                                                                mirror: false,
                                                            }],
                                                            children: &[],
                                                        },
                                                        AcPartSpec {
                                                            name: "lflipperBack6",
                                                            pivot: [-1.0, 0.0, 10.0],
                                                            rot: [0.0, 0.0, 0.0],
                                                            boxes: &[AcBox {
                                                                u: 64.0,
                                                                v: 86.0,
                                                                pos: [-15.75, 0.0, -1.5],
                                                                size: [16.0, 0.0, 6.0],
                                                                inflate: 0.0,
                                                                mirror: false,
                                                            }],
                                                            children: &[],
                                                        },
                                                        AcPartSpec {
                                                            name: "rflipperFront6",
                                                            pivot: [1.0, 0.0, 3.0],
                                                            rot: [0.0, 0.0, 0.0],
                                                            boxes: &[AcBox {
                                                                u: 32.0,
                                                                v: 86.0,
                                                                pos: [-0.25, 0.0, -1.5],
                                                                size: [16.0, 0.0, 6.0],
                                                                inflate: 0.0,
                                                                mirror: false,
                                                            }],
                                                            children: &[],
                                                        },
                                                        AcPartSpec {
                                                            name: "lflipperFront6",
                                                            pivot: [-1.0, 0.0, 3.5],
                                                            rot: [0.0, 0.0, 0.0],
                                                            boxes: &[AcBox {
                                                                u: 84.0,
                                                                v: 54.0,
                                                                pos: [-15.75, 0.0, -2.0],
                                                                size: [16.0, 0.0, 6.0],
                                                                inflate: 0.0,
                                                                mirror: false,
                                                            }],
                                                            children: &[],
                                                        },
                                                        AcPartSpec {
                                                            name: "segment7",
                                                            pivot: [0.0, 0.0, 14.0],
                                                            rot: [0.0, 0.0, 0.0],
                                                            boxes: &[AcBox {
                                                                u: 88.0,
                                                                v: 86.0,
                                                                pos: [-1.0, -0.5, 0.5],
                                                                size: [2.0, 1.0, 14.0],
                                                                inflate: 0.0,
                                                                mirror: false,
                                                            }],
                                                            children: &[
                                                                AcPartSpec {
                                                                    name: "rflipperBack7",
                                                                    pivot: [1.0, 0.0, 10.0],
                                                                    rot: [0.0, 0.0, 0.0],
                                                                    boxes: &[AcBox {
                                                                        u: 0.0,
                                                                        v: 84.0,
                                                                        pos: [-0.25, 0.0, -1.5],
                                                                        size: [16.0, 0.0, 6.0],
                                                                        inflate: 0.0,
                                                                        mirror: false,
                                                                    }],
                                                                    children: &[],
                                                                },
                                                                AcPartSpec {
                                                                    name: "lflipperBack7",
                                                                    pivot: [-1.0, 0.0, 10.0],
                                                                    rot: [0.0, 0.0, 0.0],
                                                                    boxes: &[AcBox {
                                                                        u: 82.0,
                                                                        v: 36.0,
                                                                        pos: [-15.75, 0.0, -1.5],
                                                                        size: [16.0, 0.0, 6.0],
                                                                        inflate: 0.0,
                                                                        mirror: false,
                                                                    }],
                                                                    children: &[],
                                                                },
                                                                AcPartSpec {
                                                                    name: "rflipperFront7",
                                                                    pivot: [1.0, 0.0, 3.5],
                                                                    rot: [0.0, 0.0, 0.0],
                                                                    boxes: &[AcBox {
                                                                        u: 82.0,
                                                                        v: 30.0,
                                                                        pos: [-0.25, 0.0, -2.0],
                                                                        size: [16.0, 0.0, 6.0],
                                                                        inflate: 0.0,
                                                                        mirror: false,
                                                                    }],
                                                                    children: &[],
                                                                },
                                                                AcPartSpec {
                                                                    name: "lflipperFront7",
                                                                    pivot: [-1.0, 0.0, 3.5],
                                                                    rot: [0.0, 0.0, 0.0],
                                                                    boxes: &[AcBox {
                                                                        u: 74.0,
                                                                        v: 74.0,
                                                                        pos: [-15.75, 0.0, -2.0],
                                                                        size: [16.0, 0.0, 6.0],
                                                                        inflate: 0.0,
                                                                        mirror: false,
                                                                    }],
                                                                    children: &[],
                                                                },
                                                                AcPartSpec {
                                                                    name: "segment8",
                                                                    pivot: [0.0, 0.0, 14.0],
                                                                    rot: [0.0, 0.0, 0.0],
                                                                    boxes: &[AcBox {
                                                                        u: 20.0,
                                                                        v: 30.0,
                                                                        pos: [-5.0, 0.0, 0.5],
                                                                        size: [10.0, 0.0, 14.0],
                                                                        inflate: 0.0,
                                                                        mirror: false,
                                                                    }],
                                                                    children: &[AcPartSpec {
                                                                        name: "segment9",
                                                                        pivot: [0.0, 0.0, 14.0],
                                                                        rot: [0.0, 0.0, 0.0],
                                                                        boxes: &[AcBox {
                                                                            u: 0.0,
                                                                            v: 30.0,
                                                                            pos: [-5.0, 0.0, 0.5],
                                                                            size: [10.0, 0.0, 14.0],
                                                                            inflate: 0.0,
                                                                            mirror: false,
                                                                        }],
                                                                        children: &[],
                                                                    }],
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
            ],
        },
    ],
}];

static MODEL_GROTTOCERATOPSMODEL_TEX: [f32; 2] = [256.0, 256.0];
static MODEL_GROTTOCERATOPSMODEL: &[AcPartSpec] = &[AcPartSpec {
    name: "body",
    pivot: [0.0, -3.0, 0.0],
    rot: [0.0, 0.0, 0.0],
    boxes: &[AcBox {
        u: 0.0,
        v: 0.0,
        pos: [-11.0, -14.0, -17.5],
        size: [22.0, 30.0, 35.0],
        inflate: 0.0,
        mirror: false,
    }],
    children: &[
        AcPartSpec {
            name: "bodySpikes",
            pivot: [0.0, -2.5, 0.0],
            rot: [0.0, 0.0, 0.0],
            boxes: &[AcBox {
                u: 0.0,
                v: 22.0,
                pos: [0.0, -15.5, -21.5],
                size: [0.0, 31.0, 43.0],
                inflate: 0.0,
                mirror: false,
            }],
            children: &[],
        },
        AcPartSpec {
            name: "rleg",
            pivot: [-11.0, 5.0, 9.5],
            rot: [0.0, 0.0, 0.0],
            boxes: &[AcBox {
                u: 117.0,
                v: 17.0,
                pos: [-5.0, -2.0, -8.0],
                size: [9.0, 15.0, 12.0],
                inflate: 0.0,
                mirror: true,
            }],
            children: &[AcPartSpec {
                name: "rleg2",
                pivot: [-0.5, 8.5, 2.0],
                rot: [0.0, 0.0, 0.0],
                boxes: &[AcBox {
                    u: 126.0,
                    v: 44.0,
                    pos: [-3.0, -1.5, -4.0],
                    size: [6.0, 13.0, 8.0],
                    inflate: 0.0,
                    mirror: true,
                }],
                children: &[AcPartSpec {
                    name: "rfoot",
                    pivot: [0.0, 11.5, -0.5],
                    rot: [0.0, 0.0, 0.0],
                    boxes: &[AcBox {
                        u: 114.0,
                        v: 0.0,
                        pos: [-4.0, 0.0, -6.5],
                        size: [8.0, 2.0, 11.0],
                        inflate: 0.0,
                        mirror: true,
                    }],
                    children: &[],
                }],
            }],
        },
        AcPartSpec {
            name: "lleg",
            pivot: [11.0, 5.0, 9.5],
            rot: [0.0, 0.0, 0.0],
            boxes: &[AcBox {
                u: 117.0,
                v: 17.0,
                pos: [-4.0, -2.0, -8.0],
                size: [9.0, 15.0, 12.0],
                inflate: 0.0,
                mirror: false,
            }],
            children: &[
                AcPartSpec {
                    name: "lleg2",
                    pivot: [0.5, 8.5, 2.0],
                    rot: [0.0, 0.0, 0.0],
                    boxes: &[AcBox {
                        u: 126.0,
                        v: 44.0,
                        pos: [-3.0, -1.5, -4.0],
                        size: [6.0, 13.0, 8.0],
                        inflate: 0.0,
                        mirror: false,
                    }],
                    children: &[],
                },
                AcPartSpec {
                    name: "lfoot",
                    pivot: [0.5, 20.0, 1.5],
                    rot: [0.0, 0.0, 0.0],
                    boxes: &[AcBox {
                        u: 114.0,
                        v: 0.0,
                        pos: [-4.0, 0.0, -6.5],
                        size: [8.0, 2.0, 11.0],
                        inflate: 0.0,
                        mirror: false,
                    }],
                    children: &[],
                },
            ],
        },
        AcPartSpec {
            name: "rarm",
            pivot: [-10.0, 4.0, -12.0],
            rot: [0.0, 0.0, 0.0],
            boxes: &[
                AcBox {
                    u: 0.0,
                    v: 0.0,
                    pos: [-4.0, -2.0, -4.5],
                    size: [6.0, 25.0, 9.0],
                    inflate: 0.0,
                    mirror: true,
                },
                AcBox {
                    u: 79.0,
                    v: 7.0,
                    pos: [-1.0, 17.0, -7.5],
                    size: [3.0, 3.0, 3.0],
                    inflate: 0.0,
                    mirror: true,
                },
                AcBox {
                    u: 105.0,
                    v: 31.0,
                    pos: [-1.0, 20.0, -7.5],
                    size: [3.0, 2.0, 2.0],
                    inflate: 0.0,
                    mirror: true,
                },
            ],
            children: &[],
        },
        AcPartSpec {
            name: "larm",
            pivot: [10.0, 4.0, -12.0],
            rot: [0.0, 0.0, 0.0],
            boxes: &[
                AcBox {
                    u: 0.0,
                    v: 0.0,
                    pos: [-2.0, -2.0, -4.5],
                    size: [6.0, 25.0, 9.0],
                    inflate: 0.0,
                    mirror: false,
                },
                AcBox {
                    u: 79.0,
                    v: 7.0,
                    pos: [-2.0, 17.0, -7.5],
                    size: [3.0, 3.0, 3.0],
                    inflate: 0.0,
                    mirror: false,
                },
                AcBox {
                    u: 105.0,
                    v: 31.0,
                    pos: [-2.0, 20.0, -7.5],
                    size: [3.0, 2.0, 2.0],
                    inflate: 0.0,
                    mirror: false,
                },
            ],
            children: &[],
        },
        AcPartSpec {
            name: "tail",
            pivot: [0.0, -1.0, 16.5],
            rot: [0.0, 0.0, 0.0],
            boxes: &[AcBox {
                u: 65.0,
                v: 75.0,
                pos: [-6.0, -5.0, -1.0],
                size: [12.0, 12.0, 21.0],
                inflate: 0.0,
                mirror: false,
            }],
            children: &[
                AcPartSpec {
                    name: "tailSpike",
                    pivot: [0.0, -5.0, 10.5],
                    rot: [0.0, 0.0, 0.0],
                    boxes: &[AcBox {
                        u: 0.0,
                        v: 98.0,
                        pos: [0.0, -4.0, -9.5],
                        size: [0.0, 12.0, 19.0],
                        inflate: 0.0,
                        mirror: false,
                    }],
                    children: &[],
                },
                AcPartSpec {
                    name: "tail2",
                    pivot: [0.0, 0.0, 19.0],
                    rot: [0.0, 0.0, 0.0],
                    boxes: &[
                        AcBox {
                            u: 26.0,
                            v: 129.0,
                            pos: [-10.0, -3.0, 14.0],
                            size: [7.0, 3.0, 3.0],
                            inflate: 0.0,
                            mirror: true,
                        },
                        AcBox {
                            u: 95.0,
                            v: 46.0,
                            pos: [-3.0, -3.0, -1.0],
                            size: [6.0, 7.0, 19.0],
                            inflate: 0.0,
                            mirror: false,
                        },
                        AcBox {
                            u: 26.0,
                            v: 129.0,
                            pos: [3.0, -3.0, 8.0],
                            size: [7.0, 3.0, 3.0],
                            inflate: 0.0,
                            mirror: false,
                        },
                        AcBox {
                            u: 26.0,
                            v: 129.0,
                            pos: [3.0, -3.0, 14.0],
                            size: [7.0, 3.0, 3.0],
                            inflate: 0.0,
                            mirror: false,
                        },
                        AcBox {
                            u: 26.0,
                            v: 129.0,
                            pos: [-10.0, -3.0, 8.0],
                            size: [7.0, 3.0, 3.0],
                            inflate: 0.0,
                            mirror: true,
                        },
                    ],
                    children: &[AcPartSpec {
                        name: "tail2Spike",
                        pivot: [0.0, -3.0, 9.5],
                        rot: [0.0, 0.0, 0.0],
                        boxes: &[AcBox {
                            u: 131.0,
                            v: 83.0,
                            pos: [0.0, -4.0, -8.5],
                            size: [0.0, 8.0, 17.0],
                            inflate: 0.0,
                            mirror: false,
                        }],
                        children: &[],
                    }],
                },
            ],
        },
        AcPartSpec {
            name: "neck",
            pivot: [0.0, 5.0, -16.5],
            rot: [0.0, 0.0, 0.0],
            boxes: &[AcBox {
                u: 100.0,
                v: 129.0,
                pos: [-5.0, -7.0, -16.0],
                size: [10.0, 14.0, 20.0],
                inflate: 0.0,
                mirror: false,
            }],
            children: &[AcPartSpec {
                name: "head",
                pivot: [0.0, -6.0, -14.0],
                rot: [0.0, 0.0, 0.0],
                boxes: &[
                    AcBox {
                        u: 110.0,
                        v: 72.0,
                        pos: [-8.0, -17.0, -17.0],
                        size: [16.0, 12.0, 8.0],
                        inflate: 0.0,
                        mirror: false,
                    },
                    AcBox {
                        u: 79.0,
                        v: 29.0,
                        pos: [-4.0, 10.0, -17.0],
                        size: [8.0, 2.0, 4.0],
                        inflate: 0.0,
                        mirror: false,
                    },
                    AcBox {
                        u: 46.0,
                        v: 108.0,
                        pos: [-7.0, -5.0, -7.0],
                        size: [14.0, 15.0, 10.0],
                        inflate: 0.0,
                        mirror: false,
                    },
                    AcBox {
                        u: 94.0,
                        v: 108.0,
                        pos: [-11.0, -17.0, 0.0],
                        size: [22.0, 18.0, 3.0],
                        inflate: 0.0,
                        mirror: false,
                    },
                    AcBox {
                        u: 0.0,
                        v: 96.0,
                        pos: [-14.0, -20.0, 0.0],
                        size: [28.0, 21.0, 0.0],
                        inflate: 0.0,
                        mirror: false,
                    },
                    AcBox {
                        u: 79.0,
                        v: 0.0,
                        pos: [-7.0, -9.0, -7.0],
                        size: [3.0, 4.0, 3.0],
                        inflate: 0.0,
                        mirror: false,
                    },
                    AcBox {
                        u: 21.0,
                        v: 0.0,
                        pos: [4.0, -9.0, -7.0],
                        size: [3.0, 4.0, 3.0],
                        inflate: 0.0,
                        mirror: false,
                    },
                    AcBox {
                        u: 0.0,
                        v: 129.0,
                        pos: [-4.0, -5.0, -17.0],
                        size: [8.0, 7.0, 10.0],
                        inflate: 0.0,
                        mirror: false,
                    },
                    AcBox {
                        u: 36.0,
                        v: 142.0,
                        pos: [-4.0, 2.0, -17.0],
                        size: [8.0, 8.0, 4.0],
                        inflate: 0.0,
                        mirror: false,
                    },
                ],
                children: &[AcPartSpec {
                    name: "jaw",
                    pivot: [0.0, 2.0, -6.0],
                    rot: [0.0, 0.0, 0.0],
                    boxes: &[AcBox {
                        u: 65.0,
                        v: 140.0,
                        pos: [-4.0, 0.0, -7.0],
                        size: [8.0, 8.0, 6.0],
                        inflate: 0.0,
                        mirror: false,
                    }],
                    children: &[
                        AcPartSpec {
                            name: "grassBunch",
                            pivot: [2.0, 0.0, -3.5],
                            rot: [0.0, 0.0, 0.0],
                            boxes: &[],
                            children: &[
                                AcPartSpec {
                                    name: "grass",
                                    pivot: [0.0, 0.0, 0.0],
                                    rot: [0.0, 0.0, 0.0],
                                    boxes: &[],
                                    children: &[AcPartSpec {
                                        name: "grass5",
                                        pivot: [2.4246, -0.4275, 0.0],
                                        rot: [0.0, 0.0, -0.3491],
                                        boxes: &[AcBox {
                                            u: 24.0,
                                            v: 165.0,
                                            pos: [-2.4246, -0.4275, -2.5],
                                            size: [5.0, 0.0, 5.0],
                                            inflate: 0.0,
                                            mirror: false,
                                        }],
                                        children: &[],
                                    }],
                                },
                                AcPartSpec {
                                    name: "grass2",
                                    pivot: [0.0, 0.0, 0.0],
                                    rot: [0.0, 0.0, 0.0],
                                    boxes: &[AcBox {
                                        u: 1.0,
                                        v: 165.0,
                                        pos: [0.0, 0.0, -2.5],
                                        size: [5.0, 0.0, 5.0],
                                        inflate: 0.0,
                                        mirror: false,
                                    }],
                                    children: &[],
                                },
                            ],
                        },
                        AcPartSpec {
                            name: "grassBunch2",
                            pivot: [-2.0, 0.0, -3.5],
                            rot: [0.0, 0.0, 0.0],
                            boxes: &[],
                            children: &[
                                AcPartSpec {
                                    name: "grass3",
                                    pivot: [0.0, 0.0, 0.0],
                                    rot: [0.0, 0.0, 0.0],
                                    boxes: &[],
                                    children: &[AcPartSpec {
                                        name: "grass6",
                                        pivot: [-2.4246, -0.4275, 0.0],
                                        rot: [0.0, 0.0, 0.3491],
                                        boxes: &[AcBox {
                                            u: 24.0,
                                            v: 165.0,
                                            pos: [-2.5754, -0.4275, -2.5],
                                            size: [5.0, 0.0, 5.0],
                                            inflate: 0.0,
                                            mirror: true,
                                        }],
                                        children: &[],
                                    }],
                                },
                                AcPartSpec {
                                    name: "grass4",
                                    pivot: [0.0, 0.0, 0.0],
                                    rot: [0.0, 0.0, 0.0],
                                    boxes: &[AcBox {
                                        u: 1.0,
                                        v: 165.0,
                                        pos: [-5.0, 0.0, -2.5],
                                        size: [5.0, 0.0, 5.0],
                                        inflate: 0.0,
                                        mirror: true,
                                    }],
                                    children: &[],
                                },
                            ],
                        },
                    ],
                }],
            }],
        },
    ],
}];

static MODEL_GUMWORMMODEL_TEX: [f32; 2] = [256.0, 256.0];
static MODEL_GUMWORMMODEL: &[AcPartSpec] = &[AcPartSpec {
    name: "main",
    pivot: [0.0, 24.0, -6.0],
    rot: [0.0, 0.0, 0.0],
    boxes: &[],
    children: &[AcPartSpec {
        name: "head",
        pivot: [0.0, -16.5, 35.25],
        rot: [0.0, 0.0, 0.0],
        boxes: &[
            AcBox {
                u: 116.0,
                v: 67.0,
                pos: [-16.5, -16.5, -22.25],
                size: [33.0, 33.0, 22.0],
                inflate: 0.0,
                mirror: false,
            },
            AcBox {
                u: 17.0,
                v: 220.0,
                pos: [-16.5, -16.5, -22.25],
                size: [33.0, 33.0, 3.0],
                inflate: 1.0,
                mirror: false,
            },
        ],
        children: &[
            AcPartSpec {
                name: "bottom_Eye",
                pivot: [0.0, 18.0, -11.75],
                rot: [0.0, 0.0, 0.0],
                boxes: &[],
                children: &[AcPartSpec {
                    name: "cube_r1",
                    pivot: [0.0, 0.0, 0.0],
                    rot: [0.0, 0.0, -1.5708],
                    boxes: &[AcBox {
                        u: 0.0,
                        v: 0.0,
                        pos: [-1.5, -6.0, -6.0],
                        size: [3.0, 12.0, 12.0],
                        inflate: 0.0,
                        mirror: true,
                    }],
                    children: &[],
                }],
            },
            AcPartSpec {
                name: "left_Eye",
                pivot: [18.0, 0.0, -10.75],
                rot: [0.0, 0.0, 0.0],
                boxes: &[AcBox {
                    u: 0.0,
                    v: 0.0,
                    pos: [-1.5, -6.0, -6.0],
                    size: [3.0, 12.0, 12.0],
                    inflate: 0.0,
                    mirror: false,
                }],
                children: &[],
            },
            AcPartSpec {
                name: "right_Eye",
                pivot: [-18.0, 0.0, -10.75],
                rot: [0.0, 0.0, 0.0],
                boxes: &[AcBox {
                    u: 0.0,
                    v: 0.0,
                    pos: [-1.5, -6.0, -6.0],
                    size: [3.0, 12.0, 12.0],
                    inflate: 0.0,
                    mirror: true,
                }],
                children: &[],
            },
            AcPartSpec {
                name: "top_Eye",
                pivot: [0.0, -18.0, -11.75],
                rot: [0.0, 0.0, 0.0],
                boxes: &[],
                children: &[AcPartSpec {
                    name: "cube_r2",
                    pivot: [0.0, 0.0, 0.0],
                    rot: [0.0, 0.0, 1.5708],
                    boxes: &[AcBox {
                        u: 0.0,
                        v: 0.0,
                        pos: [-1.5, -6.0, -6.0],
                        size: [3.0, 12.0, 12.0],
                        inflate: 0.0,
                        mirror: true,
                    }],
                    children: &[],
                }],
            },
            AcPartSpec {
                name: "gum_Strand1",
                pivot: [9.0, 1.0, -35.75],
                rot: [0.0, 0.0, 0.0],
                boxes: &[AcBox {
                    u: 218.0,
                    v: 103.0,
                    pos: [0.0, -18.5, -9.5],
                    size: [0.0, 37.0, 19.0],
                    inflate: 0.0,
                    mirror: false,
                }],
                children: &[],
            },
            AcPartSpec {
                name: "gum_Strand2",
                pivot: [-9.0, 1.0, -35.75],
                rot: [0.0, 0.0, 0.0],
                boxes: &[AcBox {
                    u: 218.0,
                    v: 103.0,
                    pos: [0.0, -18.5, -9.5],
                    size: [0.0, 37.0, 19.0],
                    inflate: 0.0,
                    mirror: false,
                }],
                children: &[],
            },
            AcPartSpec {
                name: "gum_Strand3",
                pivot: [0.0, 1.0, -35.75],
                rot: [0.0, 0.7854, 0.0],
                boxes: &[AcBox {
                    u: 218.0,
                    v: 103.0,
                    pos: [0.0, -18.5, -9.5],
                    size: [0.0, 37.0, 19.0],
                    inflate: 0.0,
                    mirror: true,
                }],
                children: &[],
            },
            AcPartSpec {
                name: "bottom_Jaw",
                pivot: [0.0, 6.5, -22.0],
                rot: [0.0, 0.0, 0.0],
                boxes: &[
                    AcBox {
                        u: 102.0,
                        v: 9.0,
                        pos: [-16.5, 0.0, -36.25],
                        size: [33.0, 10.0, 36.0],
                        inflate: 0.0,
                        mirror: false,
                    },
                    AcBox {
                        u: 0.0,
                        v: 43.0,
                        pos: [-16.5, -10.0, -36.25],
                        size: [33.0, 10.0, 36.0],
                        inflate: 0.0,
                        mirror: false,
                    },
                    AcBox {
                        u: 118.0,
                        v: 210.0,
                        pos: [-16.5, 0.0, -36.25],
                        size: [33.0, 10.0, 36.0],
                        inflate: 1.01,
                        mirror: false,
                    },
                ],
                children: &[],
            },
            AcPartSpec {
                name: "top_Jaw",
                pivot: [0.0, -6.5, -22.25],
                rot: [0.0, 0.0, 0.0],
                boxes: &[
                    AcBox {
                        u: 118.0,
                        v: 165.0,
                        pos: [-16.5, -10.0, -36.0],
                        size: [33.0, 10.0, 36.0],
                        inflate: 1.01,
                        mirror: false,
                    },
                    AcBox {
                        u: 0.0,
                        v: 144.0,
                        pos: [-16.5, 0.0, -36.0],
                        size: [33.0, 10.0, 36.0],
                        inflate: 0.0,
                        mirror: false,
                    },
                    AcBox {
                        u: 0.0,
                        v: 89.0,
                        pos: [-16.5, -10.0, -36.0],
                        size: [33.0, 10.0, 36.0],
                        inflate: 0.0,
                        mirror: false,
                    },
                ],
                children: &[],
            },
        ],
    }],
}];

static MODEL_GUMWORMSEGMENTMODEL_TEX: [f32; 2] = [128.0, 128.0];
static MODEL_GUMWORMSEGMENTMODEL: &[AcPartSpec] = &[AcPartSpec {
    name: "main",
    pivot: [0.0, 24.0, 0.0],
    rot: [0.0, 0.0, 0.0],
    boxes: &[],
    children: &[AcPartSpec {
        name: "segment",
        pivot: [0.0, -16.0, 0.0],
        rot: [0.0, 0.0, 0.0],
        boxes: &[AcBox {
            u: 0.0,
            v: 0.0,
            pos: [-16.0, -16.0, -16.0],
            size: [32.0, 32.0, 32.0],
            inflate: 0.0,
            mirror: false,
        }],
        children: &[
            AcPartSpec {
                name: "gum_back",
                pivot: [0.0, 0.0, 16.5],
                rot: [0.0, 0.0, 0.0],
                boxes: &[AcBox {
                    u: 0.0,
                    v: 64.0,
                    pos: [-16.0, -16.0, 0.0],
                    size: [32.0, 32.0, 0.0],
                    inflate: 0.0,
                    mirror: false,
                }],
                children: &[],
            },
            AcPartSpec {
                name: "gum_front",
                pivot: [0.0, 0.0, -16.5],
                rot: [0.0, 0.0, 0.0],
                boxes: &[AcBox {
                    u: 64.0,
                    v: 64.0,
                    pos: [-16.0, -16.0, 0.0],
                    size: [32.0, 32.0, 0.0],
                    inflate: 0.0,
                    mirror: false,
                }],
                children: &[],
            },
        ],
    }],
}];

static MODEL_GUMBEEPERMODEL_TEX: [f32; 2] = [128.0, 128.0];
static MODEL_GUMBEEPERMODEL: &[AcPartSpec] = &[AcPartSpec {
    name: "root",
    pivot: [0.0, 24.0, 0.0],
    rot: [0.0, 0.0, 0.0],
    boxes: &[],
    children: &[AcPartSpec {
        name: "body",
        pivot: [1.0, -5.0, 0.0],
        rot: [0.0, 0.0, 0.0],
        boxes: &[
            AcBox {
                u: 16.0,
                v: 49.0,
                pos: [-5.0, -7.0, -4.0],
                size: [8.0, 9.0, 8.0],
                inflate: 0.25,
                mirror: false,
            },
            AcBox {
                u: 40.0,
                v: 40.0,
                pos: [-5.0, -7.0, -4.0],
                size: [8.0, 9.0, 8.0],
                inflate: 0.0,
                mirror: false,
            },
        ],
        children: &[
            AcPartSpec {
                name: "coin_Wheel",
                pivot: [-1.0, -4.0, -5.0],
                rot: [0.0, 0.0, 0.0],
                boxes: &[AcBox {
                    u: 0.0,
                    v: 0.0,
                    pos: [0.0, -2.0, -1.0],
                    size: [0.0, 4.0, 2.0],
                    inflate: 0.0,
                    mirror: false,
                }],
                children: &[],
            },
            AcPartSpec {
                name: "right_backLeg",
                pivot: [-4.0, 1.0, 3.0],
                rot: [0.0, 0.0, 0.0],
                boxes: &[AcBox {
                    u: 52.0,
                    v: 26.0,
                    pos: [-3.0, -1.0, -1.0],
                    size: [4.0, 5.0, 4.0],
                    inflate: 0.0,
                    mirror: true,
                }],
                children: &[],
            },
            AcPartSpec {
                name: "left_backLeg",
                pivot: [2.0, 1.0, 3.0],
                rot: [0.0, 0.0, 0.0],
                boxes: &[AcBox {
                    u: 52.0,
                    v: 26.0,
                    pos: [-1.0, -1.0, -1.0],
                    size: [4.0, 5.0, 4.0],
                    inflate: 0.0,
                    mirror: false,
                }],
                children: &[],
            },
            AcPartSpec {
                name: "right_frontLeg",
                pivot: [-4.0, 1.0, -3.0],
                rot: [0.0, 0.0, 0.0],
                boxes: &[AcBox {
                    u: 36.0,
                    v: 26.0,
                    pos: [-3.0, -1.0, -3.0],
                    size: [4.0, 5.0, 4.0],
                    inflate: 0.0,
                    mirror: true,
                }],
                children: &[],
            },
            AcPartSpec {
                name: "left_frontLeg",
                pivot: [2.0, 1.0, -3.0],
                rot: [0.0, 0.0, 0.0],
                boxes: &[AcBox {
                    u: 36.0,
                    v: 26.0,
                    pos: [-1.0, -1.0, -3.0],
                    size: [4.0, 5.0, 4.0],
                    inflate: 0.0,
                    mirror: false,
                }],
                children: &[],
            },
            AcPartSpec {
                name: "head",
                pivot: [-1.0, -7.0, 0.0],
                rot: [0.0, 0.0, 0.0],
                boxes: &[
                    AcBox {
                        u: 0.0,
                        v: 24.0,
                        pos: [-6.0, -14.0, -6.0],
                        size: [12.0, 12.0, 12.0],
                        inflate: 0.0,
                        mirror: false,
                    },
                    AcBox {
                        u: 36.0,
                        v: 12.0,
                        pos: [-6.0, -2.0, -6.0],
                        size: [12.0, 2.0, 12.0],
                        inflate: 0.0,
                        mirror: false,
                    },
                    AcBox {
                        u: 36.0,
                        v: 0.0,
                        pos: [-4.0, -17.0, -4.0],
                        size: [8.0, 3.0, 8.0],
                        inflate: 0.0,
                        mirror: false,
                    },
                ],
                children: &[AcPartSpec {
                    name: "gum_layers",
                    pivot: [-0.5, -7.75, -0.5],
                    rot: [0.0, 0.0, 0.0],
                    boxes: &[],
                    children: &[
                        AcPartSpec {
                            name: "gum_layerFinal",
                            pivot: [0.0, 0.0, 0.0],
                            rot: [0.0, 0.0, 0.0],
                            boxes: &[AcBox {
                                u: 2.0,
                                v: 7.0,
                                pos: [-5.0, 0.25, -5.0],
                                size: [11.0, 6.0, 11.0],
                                inflate: 0.0,
                                mirror: false,
                            }],
                            children: &[],
                        },
                        AcPartSpec {
                            name: "gum_layer6",
                            pivot: [0.0, -3.0, 0.0],
                            rot: [0.0, 0.0, 0.0],
                            boxes: &[AcBox {
                                u: 2.0,
                                v: 6.0,
                                pos: [-5.0, 2.25, -5.0],
                                size: [11.0, 1.0, 11.0],
                                inflate: 0.0,
                                mirror: false,
                            }],
                            children: &[],
                        },
                        AcPartSpec {
                            name: "gum_layer5",
                            pivot: [0.0, -4.0, 0.0],
                            rot: [0.0, 0.0, 0.0],
                            boxes: &[AcBox {
                                u: 2.0,
                                v: 5.0,
                                pos: [-5.0, 2.25, -5.0],
                                size: [11.0, 1.0, 11.0],
                                inflate: 0.0,
                                mirror: false,
                            }],
                            children: &[],
                        },
                        AcPartSpec {
                            name: "gum_layer4",
                            pivot: [0.0, -5.0, 0.0],
                            rot: [0.0, 0.0, 0.0],
                            boxes: &[AcBox {
                                u: 2.0,
                                v: 4.0,
                                pos: [-5.0, 2.25, -5.0],
                                size: [11.0, 1.0, 11.0],
                                inflate: 0.0,
                                mirror: false,
                            }],
                            children: &[],
                        },
                        AcPartSpec {
                            name: "gum_layer3",
                            pivot: [0.0, -6.0, 0.0],
                            rot: [0.0, 0.0, 0.0],
                            boxes: &[AcBox {
                                u: 2.0,
                                v: 3.0,
                                pos: [-5.0, 2.25, -5.0],
                                size: [11.0, 1.0, 11.0],
                                inflate: 0.0,
                                mirror: false,
                            }],
                            children: &[],
                        },
                        AcPartSpec {
                            name: "gum_layer2",
                            pivot: [0.0, -7.0, 0.0],
                            rot: [0.0, 0.0, 0.0],
                            boxes: &[AcBox {
                                u: 2.0,
                                v: 2.0,
                                pos: [-5.0, 2.25, -5.0],
                                size: [11.0, 1.0, 11.0],
                                inflate: 0.0,
                                mirror: false,
                            }],
                            children: &[],
                        },
                        AcPartSpec {
                            name: "gum_layer",
                            pivot: [0.0, -8.0, 0.0],
                            rot: [0.0, 0.0, 0.0],
                            boxes: &[AcBox {
                                u: 2.0,
                                v: 1.0,
                                pos: [-5.0, 2.25, -5.0],
                                size: [11.0, 1.0, 11.0],
                                inflate: 0.0,
                                mirror: false,
                            }],
                            children: &[],
                        },
                    ],
                }],
            },
        ],
    }],
}];

static MODEL_GUMMYBEARMODEL_TEX: [f32; 2] = [128.0, 128.0];
static MODEL_GUMMYBEARMODEL: &[AcPartSpec] = &[AcPartSpec {
    name: "main",
    pivot: [0.0, 24.0, 0.0],
    rot: [0.0, 0.0, 0.0],
    boxes: &[],
    children: &[AcPartSpec {
        name: "body",
        pivot: [0.0, -13.0, 0.5],
        rot: [0.0, 0.0, 0.0],
        boxes: &[AcBox {
            u: 0.0,
            v: 0.0,
            pos: [-8.0, -7.0, -10.5],
            size: [16.0, 14.0, 21.0],
            inflate: 0.01,
            mirror: false,
        }],
        children: &[
            AcPartSpec {
                name: "head",
                pivot: [0.0, 1.5, -10.0],
                rot: [0.0, 0.0, 0.0],
                boxes: &[AcBox {
                    u: 0.0,
                    v: 35.0,
                    pos: [-6.0, -4.5, -7.5],
                    size: [12.0, 9.0, 7.0],
                    inflate: 0.0,
                    mirror: false,
                }],
                children: &[
                    AcPartSpec {
                        name: "nose",
                        pivot: [0.0, 1.5, -7.5],
                        rot: [0.0, 0.0, 0.0],
                        boxes: &[AcBox {
                            u: 0.0,
                            v: 9.0,
                            pos: [-3.0, -2.0, -3.0],
                            size: [6.0, 5.0, 3.0],
                            inflate: 0.0,
                            mirror: false,
                        }],
                        children: &[],
                    },
                    AcPartSpec {
                        name: "left_Ear",
                        pivot: [3.5, -4.49, -4.5],
                        rot: [0.0, 0.0, 0.0],
                        boxes: &[AcBox {
                            u: 34.0,
                            v: 47.0,
                            pos: [-2.5, -2.0, -2.0],
                            size: [5.0, 2.0, 4.0],
                            inflate: 0.0,
                            mirror: false,
                        }],
                        children: &[],
                    },
                    AcPartSpec {
                        name: "right_Ear",
                        pivot: [-3.5, -4.49, -4.5],
                        rot: [0.0, 0.0, 0.0],
                        boxes: &[AcBox {
                            u: 34.0,
                            v: 47.0,
                            pos: [-2.5, -2.0, -2.0],
                            size: [5.0, 2.0, 4.0],
                            inflate: 0.0,
                            mirror: true,
                        }],
                        children: &[],
                    },
                ],
            },
            AcPartSpec {
                name: "tail",
                pivot: [0.0, 2.0, 10.0],
                rot: [0.0, 0.0, 0.0],
                boxes: &[AcBox {
                    u: 0.0,
                    v: 0.0,
                    pos: [-3.0, -3.0, 0.5],
                    size: [6.0, 6.0, 3.0],
                    inflate: 0.0,
                    mirror: false,
                }],
                children: &[],
            },
            AcPartSpec {
                name: "left_Arm",
                pivot: [5.0, 6.5, -7.5],
                rot: [0.0, 0.0, 0.0],
                boxes: &[AcBox {
                    u: 38.0,
                    v: 35.0,
                    pos: [-3.0, 0.5, -3.0],
                    size: [6.0, 6.0, 6.0],
                    inflate: 0.0,
                    mirror: false,
                }],
                children: &[],
            },
            AcPartSpec {
                name: "right_Arm",
                pivot: [-5.0, 6.5, -7.5],
                rot: [0.0, 0.0, 0.0],
                boxes: &[AcBox {
                    u: 38.0,
                    v: 35.0,
                    pos: [-3.0, 0.5, -3.0],
                    size: [6.0, 6.0, 6.0],
                    inflate: 0.0,
                    mirror: true,
                }],
                children: &[],
            },
            AcPartSpec {
                name: "right_Leg",
                pivot: [-5.0, 6.5, 7.5],
                rot: [0.0, 0.0, 0.0],
                boxes: &[AcBox {
                    u: 38.0,
                    v: 35.0,
                    pos: [-3.0, 0.5, -3.0],
                    size: [6.0, 6.0, 6.0],
                    inflate: 0.0,
                    mirror: true,
                }],
                children: &[],
            },
            AcPartSpec {
                name: "left_Leg",
                pivot: [5.0, 6.5, 7.5],
                rot: [0.0, 0.0, 0.0],
                boxes: &[AcBox {
                    u: 38.0,
                    v: 35.0,
                    pos: [-3.0, 0.5, -3.0],
                    size: [6.0, 6.0, 6.0],
                    inflate: 0.0,
                    mirror: false,
                }],
                children: &[],
            },
        ],
    }],
}];

static MODEL_HULLBREAKERMODEL_TEX: [f32; 2] = [512.0, 512.0];
static MODEL_HULLBREAKERMODEL: &[AcPartSpec] = &[AcPartSpec {
    name: "root",
    pivot: [0.0, 0.0, 0.0],
    rot: [0.0, 0.0, 0.0],
    boxes: &[],
    children: &[AcPartSpec {
        name: "body",
        pivot: [0.0, 0.0, -15.0],
        rot: [0.0, 0.0, 0.0],
        boxes: &[AcBox {
            u: 0.0,
            v: 0.0,
            pos: [-12.0, -41.0, -12.0],
            size: [24.0, 41.0, 53.0],
            inflate: 0.0,
            mirror: false,
        }],
        children: &[
            AcPartSpec {
                name: "dorsal",
                pivot: [0.0, -30.5, -8.5],
                rot: [0.0, 0.0, 0.0],
                boxes: &[AcBox {
                    u: 0.0,
                    v: 41.0,
                    pos: [0.0, -67.5, -10.5],
                    size: [0.0, 75.0, 53.0],
                    inflate: 0.0,
                    mirror: false,
                }],
                children: &[],
            },
            AcPartSpec {
                name: "bottomFlipper",
                pivot: [0.0, -1.5, 32.0],
                rot: [0.0, 0.0, 0.0],
                boxes: &[AcBox {
                    u: 122.0,
                    v: 245.0,
                    pos: [0.0, -3.5, -6.0],
                    size: [0.0, 39.0, 32.0],
                    inflate: 0.0,
                    mirror: false,
                }],
                children: &[],
            },
            AcPartSpec {
                name: "lflipper",
                pivot: [12.0, -9.5, -2.0],
                rot: [0.3927, -0.7854, 0.0],
                boxes: &[AcBox {
                    u: 101.0,
                    v: 0.0,
                    pos: [0.0, -31.5, 0.0],
                    size: [47.0, 41.0, 0.0],
                    inflate: 0.0,
                    mirror: false,
                }],
                children: &[],
            },
            AcPartSpec {
                name: "rflipper",
                pivot: [-12.0, -9.5, -2.0],
                rot: [0.3927, 0.7854, 0.0],
                boxes: &[AcBox {
                    u: 101.0,
                    v: 0.0,
                    pos: [-47.0, -31.5, 0.0],
                    size: [47.0, 41.0, 0.0],
                    inflate: 0.0,
                    mirror: true,
                }],
                children: &[],
            },
            AcPartSpec {
                name: "body2",
                pivot: [0.0, -17.0, 40.0],
                rot: [0.0, 0.0, 0.0],
                boxes: &[AcBox {
                    u: 210.0,
                    v: 106.0,
                    pos: [-10.0, -14.0, -2.0],
                    size: [20.0, 28.0, 46.0],
                    inflate: 0.0,
                    mirror: false,
                }],
                children: &[
                    AcPartSpec {
                        name: "tail",
                        pivot: [0.0, 1.5, 43.75],
                        rot: [0.0, 0.0, 0.0],
                        boxes: &[
                            AcBox {
                                u: 0.0,
                                v: 117.0,
                                pos: [0.0, -35.5, 6.25],
                                size: [0.0, 67.0, 52.0],
                                inflate: 0.0,
                                mirror: false,
                            },
                            AcBox {
                                u: 0.0,
                                v: 236.0,
                                pos: [-6.0, -9.5, -2.75],
                                size: [12.0, 19.0, 49.0],
                                inflate: 0.0,
                                mirror: false,
                            },
                        ],
                        children: &[AcPartSpec {
                            name: "tail2",
                            pivot: [0.0, 0.0, 58.25],
                            rot: [0.0, 0.0, 0.0],
                            boxes: &[AcBox {
                                u: 106.0,
                                v: 109.0,
                                pos: [0.0, -35.5, 0.0],
                                size: [0.0, 67.0, 52.0],
                                inflate: 0.0,
                                mirror: false,
                            }],
                            children: &[AcPartSpec {
                                name: "tail3",
                                pivot: [0.0, 0.0, 52.0],
                                rot: [0.0, 0.0, 0.0],
                                boxes: &[
                                    AcBox {
                                        u: 106.0,
                                        v: 42.0,
                                        pos: [0.0, -35.5, 0.0],
                                        size: [0.0, 67.0, 52.0],
                                        inflate: 0.0,
                                        mirror: false,
                                    },
                                    AcBox {
                                        u: 0.0,
                                        v: 0.0,
                                        pos: [-3.5, -5.5, 44.0],
                                        size: [7.0, 7.0, 7.0],
                                        inflate: 0.0,
                                        mirror: false,
                                    },
                                ],
                                children: &[],
                            }],
                        }],
                    },
                    AcPartSpec {
                        name: "dorsal2",
                        pivot: [0.0, -14.5, -3.5],
                        rot: [0.0, 0.0, 0.0],
                        boxes: &[AcBox {
                            u: 104.0,
                            v: 173.0,
                            pos: [0.0, -48.5, -2.5],
                            size: [0.0, 49.0, 55.0],
                            inflate: 0.0,
                            mirror: false,
                        }],
                        children: &[],
                    },
                ],
            },
            AcPartSpec {
                name: "rbarb",
                pivot: [-9.0, -0.5, -3.0],
                rot: [0.0, 0.0, 0.0],
                boxes: &[AcBox {
                    u: 214.0,
                    v: 208.0,
                    pos: [-1.0, 0.5, -1.0],
                    size: [2.0, 17.0, 2.0],
                    inflate: 0.0,
                    mirror: true,
                }],
                children: &[AcPartSpec {
                    name: "rbarb2",
                    pivot: [0.0, 17.0, 0.0],
                    rot: [0.0, 0.0, 0.0],
                    boxes: &[AcBox {
                        u: 214.0,
                        v: 208.0,
                        pos: [-1.0, 0.5, -1.0],
                        size: [2.0, 17.0, 2.0],
                        inflate: 0.0,
                        mirror: true,
                    }],
                    children: &[AcPartSpec {
                        name: "rbarbLure",
                        pivot: [0.0, 17.0, 0.0],
                        rot: [0.0, 0.0, 0.0],
                        boxes: &[
                            AcBox {
                                u: 214.0,
                                v: 208.0,
                                pos: [0.0, 0.5, -3.0],
                                size: [0.0, 24.0, 32.0],
                                inflate: 0.0,
                                mirror: true,
                            },
                            AcBox {
                                u: 30.0,
                                v: 4.0,
                                pos: [-2.5, 21.5, 3.0],
                                size: [5.0, 5.0, 5.0],
                                inflate: 0.0,
                                mirror: true,
                            },
                        ],
                        children: &[],
                    }],
                }],
            },
            AcPartSpec {
                name: "lbarb",
                pivot: [9.0, -0.5, -3.0],
                rot: [0.0, 0.0, 0.0],
                boxes: &[AcBox {
                    u: 214.0,
                    v: 208.0,
                    pos: [-1.0, 0.5, -1.0],
                    size: [2.0, 17.0, 2.0],
                    inflate: 0.0,
                    mirror: false,
                }],
                children: &[AcPartSpec {
                    name: "lbarb2",
                    pivot: [0.0, 17.0, 0.0],
                    rot: [0.0, 0.0, 0.0],
                    boxes: &[AcBox {
                        u: 214.0,
                        v: 208.0,
                        pos: [-1.0, 0.5, -1.0],
                        size: [2.0, 17.0, 2.0],
                        inflate: 0.0,
                        mirror: false,
                    }],
                    children: &[AcPartSpec {
                        name: "lbarbLure",
                        pivot: [0.0, 17.0, 0.0],
                        rot: [0.0, 0.0, 0.0],
                        boxes: &[
                            AcBox {
                                u: 214.0,
                                v: 208.0,
                                pos: [0.0, 0.5, -3.0],
                                size: [0.0, 24.0, 32.0],
                                inflate: 0.0,
                                mirror: false,
                            },
                            AcBox {
                                u: 30.0,
                                v: 4.0,
                                pos: [-2.5, 21.5, 3.0],
                                size: [5.0, 5.0, 5.0],
                                inflate: 0.0,
                                mirror: false,
                            },
                        ],
                        children: &[],
                    }],
                }],
            },
            AcPartSpec {
                name: "head",
                pivot: [1.0, -27.0, -10.0],
                rot: [0.0, 0.0, 0.0],
                boxes: &[
                    AcBox {
                        u: 278.0,
                        v: 255.0,
                        pos: [-10.0, 8.0, -12.0],
                        size: [18.0, 18.0, 13.0],
                        inflate: -0.01,
                        mirror: false,
                    },
                    AcBox {
                        u: 154.0,
                        v: 0.0,
                        pos: [-11.0, 0.0, -52.0],
                        size: [20.0, 26.0, 53.0],
                        inflate: 0.0,
                        mirror: false,
                    },
                    AcBox {
                        u: 0.0,
                        v: 304.0,
                        pos: [-11.0, 0.0, -51.0],
                        size: [20.0, 11.0, 38.0],
                        inflate: 0.0,
                        mirror: false,
                    },
                ],
                children: &[
                    AcPartSpec {
                        name: "teeth1",
                        pivot: [-1.0, 15.0, -51.1464],
                        rot: [0.0, -0.7854, 0.0],
                        boxes: &[AcBox {
                            u: 0.0,
                            v: 304.0,
                            pos: [-6.5, -4.0, -6.5],
                            size: [13.0, 8.0, 13.0],
                            inflate: 0.01,
                            mirror: false,
                        }],
                        children: &[],
                    },
                    AcPartSpec {
                        name: "teeth2",
                        pivot: [-1.0, 11.5, -52.0],
                        rot: [0.0, 0.7854, 0.0],
                        boxes: &[AcBox {
                            u: 278.0,
                            v: 240.0,
                            pos: [-39.0, -11.44, -7.0],
                            size: [32.0, 5.0, 10.0],
                            inflate: 0.07,
                            mirror: true,
                        }],
                        children: &[],
                    },
                    AcPartSpec {
                        name: "teeth3",
                        pivot: [-1.0, 11.5, -52.0],
                        rot: [0.0, -0.7854, 0.0],
                        boxes: &[
                            AcBox {
                                u: 278.0,
                                v: 240.0,
                                pos: [7.0, -11.44, -7.0],
                                size: [32.0, 5.0, 10.0],
                                inflate: 0.07,
                                mirror: false,
                            },
                            AcBox {
                                u: 247.0,
                                v: 0.0,
                                pos: [-7.0, -11.44, -7.0],
                                size: [14.0, 36.0, 14.0],
                                inflate: 0.07,
                                mirror: false,
                            },
                        ],
                        children: &[],
                    },
                    AcPartSpec {
                        name: "jaw",
                        pivot: [-1.0, 26.0, -12.0],
                        rot: [0.0, 0.0, 0.0],
                        boxes: &[
                            AcBox {
                                u: 0.0,
                                v: 0.0,
                                pos: [-9.0, -19.0, -54.0],
                                size: [0.0, 39.0, 14.0],
                                inflate: 0.0,
                                mirror: true,
                            },
                            AcBox {
                                u: 284.0,
                                v: 136.0,
                                pos: [-9.0, 7.0, -54.0],
                                size: [18.0, 0.0, 14.0],
                                inflate: 0.0,
                                mirror: true,
                            },
                            AcBox {
                                u: 0.0,
                                v: 0.0,
                                pos: [9.0, -19.0, -54.0],
                                size: [0.0, 39.0, 14.0],
                                inflate: 0.0,
                                mirror: false,
                            },
                            AcBox {
                                u: 214.0,
                                v: 180.0,
                                pos: [-9.0, 0.0, -40.0],
                                size: [18.0, 7.0, 53.0],
                                inflate: 0.0,
                                mirror: false,
                            },
                        ],
                        children: &[
                            AcPartSpec {
                                name: "teeth4",
                                pivot: [9.0, 0.0, -13.5],
                                rot: [0.0, 0.0, 0.3927],
                                boxes: &[AcBox {
                                    u: 210.0,
                                    v: 20.0,
                                    pos: [0.0, -26.0, -33.5],
                                    size: [0.0, 26.0, 60.0],
                                    inflate: 0.0,
                                    mirror: false,
                                }],
                                children: &[],
                            },
                            AcPartSpec {
                                name: "teeth5",
                                pivot: [-9.0, 0.0, -13.5],
                                rot: [0.0, 0.0, -0.3927],
                                boxes: &[AcBox {
                                    u: 210.0,
                                    v: 20.0,
                                    pos: [0.0, -26.0, -33.5],
                                    size: [0.0, 26.0, 60.0],
                                    inflate: 0.0,
                                    mirror: true,
                                }],
                                children: &[],
                            },
                        ],
                    },
                ],
            },
        ],
    }],
}];

static MODEL_LANTERNFISHMODEL_TEX: [f32; 2] = [16.0, 16.0];
static MODEL_LANTERNFISHMODEL: &[AcPartSpec] = &[AcPartSpec {
    name: "body",
    pivot: [0.0, 22.0, -1.5],
    rot: [0.0, 0.0, 0.0],
    boxes: &[
        AcBox {
            u: 2.0,
            v: 9.0,
            pos: [-1.0, -1.0, -2.5],
            size: [2.0, 2.0, 5.0],
            inflate: 0.0,
            mirror: false,
        },
        AcBox {
            u: 8.0,
            v: 3.0,
            pos: [0.0, 1.0, -1.25],
            size: [0.0, 2.0, 4.0],
            inflate: 0.0,
            mirror: false,
        },
        AcBox {
            u: 7.0,
            v: -1.0,
            pos: [0.0, -2.5, -1.0],
            size: [0.0, 2.0, 3.0],
            inflate: 0.0,
            mirror: false,
        },
    ],
    children: &[
        AcPartSpec {
            name: "tail",
            pivot: [0.0, 0.0, 2.5],
            rot: [0.0, 0.0, 0.0],
            boxes: &[AcBox {
                u: 0.0,
                v: 3.0,
                pos: [0.0, -1.5, 0.0],
                size: [0.0, 3.0, 3.0],
                inflate: 0.0,
                mirror: false,
            }],
            children: &[],
        },
        AcPartSpec {
            name: "rightfin",
            pivot: [1.0, 0.5, -0.5],
            rot: [0.0, 0.0, 0.0],
            boxes: &[AcBox {
                u: 0.0,
                v: 0.0,
                pos: [0.0, -0.5, 0.0],
                size: [1.0, 1.0, 0.0],
                inflate: 0.0,
                mirror: false,
            }],
            children: &[],
        },
        AcPartSpec {
            name: "leftfin",
            pivot: [-1.0, 0.5, -0.5],
            rot: [0.0, 0.0, 0.0],
            boxes: &[AcBox {
                u: 0.0,
                v: 0.0,
                pos: [-1.0, -0.5, 0.0],
                size: [1.0, 1.0, 0.0],
                inflate: 0.0,
                mirror: true,
            }],
            children: &[],
        },
    ],
}];

static MODEL_LICOWITCHMODEL_TEX: [f32; 2] = [64.0, 128.0];
static MODEL_LICOWITCHMODEL: &[AcPartSpec] = &[AcPartSpec {
    name: "main",
    pivot: [0.0, 24.0, 0.0],
    rot: [0.0, 0.0, 0.0],
    boxes: &[],
    children: &[AcPartSpec {
        name: "body",
        pivot: [0.0, -14.0, 0.75],
        rot: [0.0, 0.0, 0.0],
        boxes: &[
            AcBox {
                u: 16.0,
                v: 20.0,
                pos: [-4.0, -10.0, -3.75],
                size: [8.0, 12.0, 6.0],
                inflate: 0.0,
                mirror: false,
            },
            AcBox {
                u: 0.0,
                v: 38.0,
                pos: [-4.0, -10.0, -3.75],
                size: [8.0, 18.0, 6.0],
                inflate: 0.5,
                mirror: false,
            },
        ],
        children: &[
            AcPartSpec {
                name: "dress",
                pivot: [0.0, -1.0, -2.5],
                rot: [0.0, 0.0, 0.0],
                boxes: &[AcBox {
                    u: 9.0,
                    v: 105.0,
                    pos: [-8.0, 0.0, -1.5],
                    size: [16.0, 12.0, 11.0],
                    inflate: 0.0,
                    mirror: false,
                }],
                children: &[],
            },
            AcPartSpec {
                name: "head",
                pivot: [0.0, -10.0, -0.75],
                rot: [0.0, 0.0, 0.0],
                boxes: &[
                    AcBox {
                        u: 0.0,
                        v: 0.0,
                        pos: [-4.0, -10.0, -4.0],
                        size: [8.0, 10.0, 8.0],
                        inflate: 0.0,
                        mirror: false,
                    },
                    AcBox {
                        u: 30.0,
                        v: 61.0,
                        pos: [-5.0, -4.0, -1.0],
                        size: [10.0, 6.0, 7.0],
                        inflate: 0.0,
                        mirror: false,
                    },
                ],
                children: &[
                    AcPartSpec {
                        name: "nose",
                        pivot: [0.0, -3.0, -4.0],
                        rot: [0.0, 0.0, 0.0],
                        boxes: &[
                            AcBox {
                                u: 24.0,
                                v: 0.0,
                                pos: [-1.0, 0.0, -2.0],
                                size: [2.0, 5.0, 2.0],
                                inflate: 0.0,
                                mirror: false,
                            },
                            AcBox {
                                u: 0.0,
                                v: 0.0,
                                pos: [0.0, 2.0, -2.75],
                                size: [1.0, 1.0, 1.0],
                                inflate: -0.25,
                                mirror: false,
                            },
                            AcBox {
                                u: 0.0,
                                v: 0.0,
                                pos: [-1.25, -0.25, -2.25],
                                size: [1.0, 1.0, 1.0],
                                inflate: 0.0,
                                mirror: false,
                            },
                        ],
                        children: &[],
                    },
                    AcPartSpec {
                        name: "hat",
                        pivot: [0.0, -7.05, 0.0],
                        rot: [0.0, 0.0, 0.0],
                        boxes: &[AcBox {
                            u: 0.0,
                            v: 75.0,
                            pos: [-8.0, -3.0, -8.0],
                            size: [16.0, 2.0, 16.0],
                            inflate: 0.0,
                            mirror: false,
                        }],
                        children: &[AcPartSpec {
                            name: "hat2",
                            pivot: [0.3571, -3.0609, 0.7114],
                            rot: [-0.0524, 0.0, 0.0262],
                            boxes: &[
                                AcBox {
                                    u: 0.0,
                                    v: 63.0,
                                    pos: [-3.5524, -4.4966, -3.6046],
                                    size: [7.0, 5.0, 7.0],
                                    inflate: 0.0,
                                    mirror: false,
                                },
                                AcBox {
                                    u: 0.0,
                                    v: 93.0,
                                    pos: [-3.5524, -4.4966, -3.6046],
                                    size: [7.0, 5.0, 7.0],
                                    inflate: 0.25,
                                    mirror: false,
                                },
                            ],
                            children: &[AcPartSpec {
                                name: "hat3",
                                pivot: [0.4651, -4.1322, 0.9235],
                                rot: [-0.1047, 0.0, 0.0524],
                                boxes: &[AcBox {
                                    u: 0.0,
                                    v: 75.0,
                                    pos: [-2.1047, -4.4863, -2.2088],
                                    size: [4.0, 5.0, 4.0],
                                    inflate: 0.0,
                                    mirror: false,
                                }],
                                children: &[AcPartSpec {
                                    name: "hat4",
                                    pivot: [0.724, -4.5446, 1.4457],
                                    rot: [-0.2094, 0.0, 0.1047],
                                    boxes: &[AcBox {
                                        u: 0.0,
                                        v: 84.0,
                                        pos: [-0.6045, -2.4728, -0.7068],
                                        size: [1.0, 3.0, 1.0],
                                        inflate: 0.25,
                                        mirror: false,
                                    }],
                                    children: &[],
                                }],
                            }],
                        }],
                    },
                ],
            },
            AcPartSpec {
                name: "arms",
                pivot: [0.0, -8.0, -0.75],
                rot: [-0.7854, 0.0, 0.0],
                boxes: &[],
                children: &[
                    AcPartSpec {
                        name: "armsCrossed",
                        pivot: [0.0, 4.0, 0.0],
                        rot: [0.0, 0.0, 0.0],
                        boxes: &[AcBox {
                            u: 40.0,
                            v: 38.0,
                            pos: [-4.0, -2.0, -2.0],
                            size: [8.0, 4.0, 4.0],
                            inflate: 0.0,
                            mirror: false,
                        }],
                        children: &[],
                    },
                    AcPartSpec {
                        name: "left_Arm",
                        pivot: [4.0, 0.0, 0.0],
                        rot: [0.0, 0.0, 0.0],
                        boxes: &[
                            AcBox {
                                u: 44.0,
                                v: 22.0,
                                pos: [0.0, -2.0, -2.0],
                                size: [4.0, 8.0, 4.0],
                                inflate: 0.0,
                                mirror: false,
                            },
                            AcBox {
                                u: 28.0,
                                v: 42.0,
                                pos: [0.0, -2.0, -2.0],
                                size: [4.0, 8.0, 4.0],
                                inflate: 0.5,
                                mirror: false,
                            },
                        ],
                        children: &[AcPartSpec {
                            name: "left_Hand",
                            pivot: [2.0, 8.0, 0.0],
                            rot: [0.0, 0.0, 0.0],
                            boxes: &[AcBox {
                                u: 32.0,
                                v: 10.0,
                                pos: [-2.0, -2.0, -2.0],
                                size: [4.0, 4.0, 4.0],
                                inflate: 0.0,
                                mirror: false,
                            }],
                            children: &[],
                        }],
                    },
                    AcPartSpec {
                        name: "right_Arm",
                        pivot: [-4.0, 0.0, 0.0],
                        rot: [0.0, 0.0, 0.0],
                        boxes: &[
                            AcBox {
                                u: 44.0,
                                v: 22.0,
                                pos: [-4.0, -2.0, -2.0],
                                size: [4.0, 8.0, 4.0],
                                inflate: 0.0,
                                mirror: true,
                            },
                            AcBox {
                                u: 28.0,
                                v: 42.0,
                                pos: [-4.0, -2.0, -2.0],
                                size: [4.0, 8.0, 4.0],
                                inflate: 0.5,
                                mirror: true,
                            },
                        ],
                        children: &[AcPartSpec {
                            name: "right_Hand",
                            pivot: [-2.0, 8.0, 0.0],
                            rot: [0.0, 0.0, 0.0],
                            boxes: &[AcBox {
                                u: 32.0,
                                v: 10.0,
                                pos: [-2.0, -2.0, -2.0],
                                size: [4.0, 4.0, 4.0],
                                inflate: 0.0,
                                mirror: true,
                            }],
                            children: &[],
                        }],
                    },
                ],
            },
            AcPartSpec {
                name: "right_Leg",
                pivot: [-2.0, 2.0, -0.75],
                rot: [0.0, 0.0, 0.0],
                boxes: &[
                    AcBox {
                        u: 48.0,
                        v: 75.0,
                        pos: [-2.0, 0.0, -2.0],
                        size: [4.0, 12.0, 4.0],
                        inflate: 0.25,
                        mirror: true,
                    },
                    AcBox {
                        u: 0.0,
                        v: 22.0,
                        pos: [-2.0, 0.0, -2.0],
                        size: [4.0, 12.0, 4.0],
                        inflate: 0.0,
                        mirror: false,
                    },
                ],
                children: &[],
            },
            AcPartSpec {
                name: "left_Leg",
                pivot: [2.0, 2.0, -0.75],
                rot: [0.0, 0.0, 0.0],
                boxes: &[
                    AcBox {
                        u: 0.0,
                        v: 22.0,
                        pos: [-2.0, 0.0, -2.0],
                        size: [4.0, 12.0, 4.0],
                        inflate: 0.0,
                        mirror: false,
                    },
                    AcBox {
                        u: 48.0,
                        v: 75.0,
                        pos: [-2.0, 0.0, -2.0],
                        size: [4.0, 12.0, 4.0],
                        inflate: 0.25,
                        mirror: false,
                    },
                ],
                children: &[],
            },
        ],
    }],
}];

static MODEL_LIMESTONESPEARMODEL_TEX: [f32; 2] = [32.0, 32.0];
static MODEL_LIMESTONESPEARMODEL: &[AcPartSpec] = &[AcPartSpec {
    name: "spear",
    pivot: [0.0, 15.0, 0.0],
    rot: [0.0, 0.0, 0.0],
    boxes: &[
        AcBox {
            u: 0.0,
            v: 0.0,
            pos: [-0.5, -20.0, -0.5],
            size: [1.0, 29.0, 1.0],
            inflate: 0.0,
            mirror: false,
        },
        AcBox {
            u: 12.0,
            v: 0.0,
            pos: [-1.0, -18.0, -1.0],
            size: [2.0, 2.0, 2.0],
            inflate: 0.0,
            mirror: false,
        },
        AcBox {
            u: 4.0,
            v: 0.0,
            pos: [-1.0, -15.0, -1.0],
            size: [2.0, 2.0, 2.0],
            inflate: 0.0,
            mirror: false,
        },
        AcBox {
            u: 4.0,
            v: 19.0,
            pos: [-0.5, -5.0, -0.5],
            size: [1.0, 12.0, 1.0],
            inflate: 0.25,
            mirror: false,
        },
        AcBox {
            u: 8.0,
            v: 10.0,
            pos: [0.0, -18.0, -5.5],
            size: [0.0, 2.0, 5.0],
            inflate: 0.0,
            mirror: false,
        },
        AcBox {
            u: 14.0,
            v: 1.0,
            pos: [0.0, -15.0, -3.5],
            size: [0.0, 2.0, 3.0],
            inflate: 0.0,
            mirror: false,
        },
        AcBox {
            u: 4.0,
            v: 0.0,
            pos: [0.0, -18.0, 0.5],
            size: [0.0, 2.0, 5.0],
            inflate: 0.0,
            mirror: false,
        },
        AcBox {
            u: 8.0,
            v: 14.0,
            pos: [0.0, -15.0, 0.5],
            size: [0.0, 2.0, 3.0],
            inflate: 0.0,
            mirror: false,
        },
        AcBox {
            u: 4.0,
            v: 0.0,
            pos: [0.0, -27.0, -3.5],
            size: [0.0, 8.0, 7.0],
            inflate: 0.0,
            mirror: false,
        },
    ],
    children: &[AcPartSpec {
        name: "spear2",
        pivot: [0.0, -23.0, 0.0],
        rot: [0.0, -1.5708, 0.0],
        boxes: &[AcBox {
            u: 4.0,
            v: 0.0,
            pos: [0.0, -4.0, -3.5],
            size: [0.0, 8.0, 7.0],
            inflate: 0.0,
            mirror: false,
        }],
        children: &[],
    }],
}];

static MODEL_LUXTRUCTOSAURUSMODEL_TEX: [f32; 2] = [512.0, 512.0];
static MODEL_LUXTRUCTOSAURUSMODEL: &[AcPartSpec] = &[AcPartSpec {
    name: "root",
    pivot: [0.0, 24.0, 0.0],
    rot: [0.0, 0.0, 0.0],
    boxes: &[],
    children: &[AcPartSpec {
        name: "body",
        pivot: [0.0, 0.0, 0.0],
        rot: [0.0, 0.0, 0.0],
        boxes: &[],
        children: &[AcPartSpec {
            name: "hips",
            pivot: [0.0, -65.0, 0.5],
            rot: [0.0, 0.0, 0.0],
            boxes: &[AcBox {
                u: 230.0,
                v: 149.0,
                pos: [-19.0, -24.0, -3.5],
                size: [38.0, 48.0, 41.0],
                inflate: 0.0,
                mirror: false,
            }],
            children: &[
                AcPartSpec {
                    name: "tail",
                    pivot: [0.0, 6.5, 33.0],
                    rot: [0.0, 0.0, 0.0],
                    boxes: &[AcBox {
                        u: 0.0,
                        v: 246.0,
                        pos: [-12.0, -14.5, 2.5],
                        size: [24.0, 29.0, 49.0],
                        inflate: 0.0,
                        mirror: false,
                    }],
                    children: &[AcPartSpec {
                        name: "tail2",
                        pivot: [0.0, 1.5, 49.0],
                        rot: [0.0, 0.0, 0.0],
                        boxes: &[AcBox {
                            u: 245.0,
                            v: 238.0,
                            pos: [-8.0, -10.0, -6.5],
                            size: [16.0, 20.0, 57.0],
                            inflate: 0.0,
                            mirror: false,
                        }],
                        children: &[AcPartSpec {
                            name: "tail3",
                            pivot: [0.0, 0.5, 48.5],
                            rot: [0.0, 0.0, 0.0],
                            boxes: &[AcBox {
                                u: 138.0,
                                v: 174.0,
                                pos: [-5.0, -6.5, -14.0],
                                size: [10.0, 13.0, 72.0],
                                inflate: 0.0,
                                mirror: false,
                            }],
                            children: &[],
                        }],
                    }],
                },
                AcPartSpec {
                    name: "left_Leg",
                    pivot: [18.0, 12.0, 22.5],
                    rot: [0.0, 0.0, 0.0],
                    boxes: &[AcBox {
                        u: 139.0,
                        v: 0.0,
                        pos: [-9.5, -7.0, -15.0],
                        size: [19.0, 35.0, 27.0],
                        inflate: 0.0,
                        mirror: false,
                    }],
                    children: &[AcPartSpec {
                        name: "left_Foot",
                        pivot: [0.0, 23.0, 5.0],
                        rot: [0.0, 0.0, 0.0],
                        boxes: &[
                            AcBox {
                                u: 270.0,
                                v: 315.0,
                                pos: [-6.5, -5.0, -5.0],
                                size: [13.0, 35.0, 17.0],
                                inflate: 0.0,
                                mirror: false,
                            },
                            AcBox {
                                u: 153.0,
                                v: 149.0,
                                pos: [-6.5, 26.0, -9.0],
                                size: [13.0, 4.0, 4.0],
                                inflate: 0.25,
                                mirror: false,
                            },
                            AcBox {
                                u: 153.0,
                                v: 157.0,
                                pos: [-6.5, 26.0, -9.0],
                                size: [13.0, 4.0, 4.0],
                                inflate: 0.0,
                                mirror: false,
                            },
                        ],
                        children: &[],
                    }],
                },
                AcPartSpec {
                    name: "right_Leg",
                    pivot: [-18.0, 12.0, 22.5],
                    rot: [0.0, 0.0, 0.0],
                    boxes: &[AcBox {
                        u: 139.0,
                        v: 0.0,
                        pos: [-9.5, -7.0, -15.0],
                        size: [19.0, 35.0, 27.0],
                        inflate: 0.0,
                        mirror: true,
                    }],
                    children: &[AcPartSpec {
                        name: "right_Foot",
                        pivot: [0.0, 23.0, 5.0],
                        rot: [0.0, 0.0, 0.0],
                        boxes: &[
                            AcBox {
                                u: 270.0,
                                v: 315.0,
                                pos: [-6.5, -5.0, -5.0],
                                size: [13.0, 35.0, 17.0],
                                inflate: 0.0,
                                mirror: true,
                            },
                            AcBox {
                                u: 153.0,
                                v: 149.0,
                                pos: [-6.5, 26.0, -9.0],
                                size: [13.0, 4.0, 4.0],
                                inflate: 0.25,
                                mirror: true,
                            },
                            AcBox {
                                u: 153.0,
                                v: 157.0,
                                pos: [-6.5, 26.0, -9.0],
                                size: [13.0, 4.0, 4.0],
                                inflate: 0.0,
                                mirror: true,
                            },
                        ],
                        children: &[],
                    }],
                },
                AcPartSpec {
                    name: "chest",
                    pivot: [0.0, -9.0, 0.0],
                    rot: [0.0, 0.0, 0.0],
                    boxes: &[AcBox {
                        u: 0.0,
                        v: 123.0,
                        pos: [-24.0, -33.0, -56.5],
                        size: [48.0, 66.0, 57.0],
                        inflate: 0.01,
                        mirror: false,
                    }],
                    children: &[
                        AcPartSpec {
                            name: "right_Arm",
                            pivot: [-23.0, -3.0, -37.5],
                            rot: [0.0, 0.0, 0.0],
                            boxes: &[AcBox {
                                u: 0.0,
                                v: 0.0,
                                pos: [-13.0, -10.0, -11.0],
                                size: [14.0, 44.0, 21.0],
                                inflate: 0.0,
                                mirror: true,
                            }],
                            children: &[AcPartSpec {
                                name: "right_Hand",
                                pivot: [-3.0, 32.0, -9.0],
                                rot: [0.0, 0.0, 0.0],
                                boxes: &[
                                    AcBox {
                                        u: 264.0,
                                        v: 0.0,
                                        pos: [-15.0, -2.0, -2.75],
                                        size: [24.0, 47.0, 29.0],
                                        inflate: 0.0,
                                        mirror: true,
                                    },
                                    AcBox {
                                        u: 20.0,
                                        v: 238.0,
                                        pos: [-8.0, -2.0, -12.75],
                                        size: [0.0, 47.0, 10.0],
                                        inflate: 0.0,
                                        mirror: true,
                                    },
                                    AcBox {
                                        u: 20.0,
                                        v: 238.0,
                                        pos: [2.0, -2.0, -12.75],
                                        size: [0.0, 47.0, 10.0],
                                        inflate: 0.0,
                                        mirror: true,
                                    },
                                    AcBox {
                                        u: 49.0,
                                        v: 0.0,
                                        pos: [9.0, 37.0, 13.25],
                                        size: [8.0, 8.0, 8.0],
                                        inflate: 0.0,
                                        mirror: true,
                                    },
                                ],
                                children: &[
                                    AcPartSpec {
                                        name: "cube_r5",
                                        pivot: [8.9991, 25.5, -2.7496],
                                        rot: [0.0, -0.3927, 0.0],
                                        boxes: &[AcBox {
                                            u: 20.0,
                                            v: 236.0,
                                            pos: [0.0, -27.5, -10.0],
                                            size: [0.0, 47.0, 10.0],
                                            inflate: 0.0,
                                            mirror: true,
                                        }],
                                        children: &[],
                                    },
                                    AcPartSpec {
                                        name: "cube_r6",
                                        pivot: [-15.0, 25.5, -2.75],
                                        rot: [0.0, 0.3927, 0.0],
                                        boxes: &[AcBox {
                                            u: 20.0,
                                            v: 236.0,
                                            pos: [0.0, -27.5, -10.0],
                                            size: [0.0, 47.0, 10.0],
                                            inflate: 0.0,
                                            mirror: true,
                                        }],
                                        children: &[],
                                    },
                                ],
                            }],
                        },
                        AcPartSpec {
                            name: "left_Arm",
                            pivot: [23.0, -3.0, -37.5],
                            rot: [0.0, 0.0, 0.0],
                            boxes: &[AcBox {
                                u: 0.0,
                                v: 0.0,
                                pos: [-1.0, -10.0, -11.0],
                                size: [14.0, 44.0, 21.0],
                                inflate: 0.0,
                                mirror: false,
                            }],
                            children: &[AcPartSpec {
                                name: "left_Hand",
                                pivot: [3.0, 32.0, -9.0],
                                rot: [0.0, 0.0, 0.0],
                                boxes: &[
                                    AcBox {
                                        u: 264.0,
                                        v: 0.0,
                                        pos: [-9.0, -2.0, -2.75],
                                        size: [24.0, 47.0, 29.0],
                                        inflate: 0.0,
                                        mirror: false,
                                    },
                                    AcBox {
                                        u: 20.0,
                                        v: 238.0,
                                        pos: [8.0, -2.0, -12.75],
                                        size: [0.0, 47.0, 10.0],
                                        inflate: 0.0,
                                        mirror: false,
                                    },
                                    AcBox {
                                        u: 20.0,
                                        v: 238.0,
                                        pos: [-2.0, -2.0, -12.75],
                                        size: [0.0, 47.0, 10.0],
                                        inflate: 0.0,
                                        mirror: false,
                                    },
                                    AcBox {
                                        u: 49.0,
                                        v: 0.0,
                                        pos: [-17.0, 37.0, 13.25],
                                        size: [8.0, 8.0, 8.0],
                                        inflate: 0.0,
                                        mirror: false,
                                    },
                                ],
                                children: &[
                                    AcPartSpec {
                                        name: "cube_r7",
                                        pivot: [-8.9991, 25.5, -2.7496],
                                        rot: [0.0, 0.3927, 0.0],
                                        boxes: &[AcBox {
                                            u: 20.0,
                                            v: 236.0,
                                            pos: [0.0, -27.5, -10.0],
                                            size: [0.0, 47.0, 10.0],
                                            inflate: 0.0,
                                            mirror: false,
                                        }],
                                        children: &[],
                                    },
                                    AcPartSpec {
                                        name: "cube_r8",
                                        pivot: [15.0, 25.5, -2.75],
                                        rot: [0.0, -0.3927, 0.0],
                                        boxes: &[AcBox {
                                            u: 20.0,
                                            v: 236.0,
                                            pos: [0.0, -27.5, -10.0],
                                            size: [0.0, 47.0, 10.0],
                                            inflate: 0.0,
                                            mirror: false,
                                        }],
                                        children: &[],
                                    },
                                ],
                            }],
                        },
                        AcPartSpec {
                            name: "neck",
                            pivot: [0.5, -31.0, -33.0],
                            rot: [0.0, 0.0, 0.0],
                            boxes: &[AcBox {
                                u: 0.0,
                                v: 0.0,
                                pos: [-13.5, -14.0, -76.5],
                                size: [26.0, 36.0, 87.0],
                                inflate: 0.0,
                                mirror: false,
                            }],
                            children: &[AcPartSpec {
                                name: "neck2",
                                pivot: [-0.5, -6.0, -75.5],
                                rot: [0.0, 0.0, 0.0],
                                boxes: &[AcBox {
                                    u: 153.0,
                                    v: 44.0,
                                    pos: [-8.0, -2.0, -80.0],
                                    size: [16.0, 26.0, 79.0],
                                    inflate: 0.0,
                                    mirror: false,
                                }],
                                children: &[
                                    AcPartSpec {
                                        name: "head",
                                        pivot: [0.8, 8.0, -75.0],
                                        rot: [0.0, 0.0, 0.0],
                                        boxes: &[
                                            AcBox {
                                                u: 198.0,
                                                v: 315.0,
                                                pos: [-9.8, -4.0, -15.0],
                                                size: [18.0, 22.0, 18.0],
                                                inflate: 0.0,
                                                mirror: false,
                                            },
                                            AcBox {
                                                u: 0.0,
                                                v: 324.0,
                                                pos: [-5.8, -13.0, -23.0],
                                                size: [10.0, 20.0, 20.0],
                                                inflate: 0.0,
                                                mirror: false,
                                            },
                                            AcBox {
                                                u: 264.0,
                                                v: 76.0,
                                                pos: [-11.8, 6.0, -28.0],
                                                size: [22.0, 7.0, 21.0],
                                                inflate: 0.0,
                                                mirror: false,
                                            },
                                            AcBox {
                                                u: 0.0,
                                                v: 65.0,
                                                pos: [-11.3, 11.0, -27.5],
                                                size: [21.0, 6.0, 13.0],
                                                inflate: 0.0,
                                                mirror: false,
                                            },
                                        ],
                                        children: &[AcPartSpec {
                                            name: "jaw",
                                            pivot: [-0.8, 10.5, -8.5],
                                            rot: [0.0, 0.0, 0.0],
                                            boxes: &[
                                                AcBox {
                                                    u: 331.0,
                                                    v: 83.0,
                                                    pos: [-11.0, -1.5, -19.5],
                                                    size: [22.0, 9.0, 21.0],
                                                    inflate: -0.01,
                                                    mirror: false,
                                                },
                                                AcBox {
                                                    u: 360.0,
                                                    v: 0.0,
                                                    pos: [-11.0, 3.0, -19.5],
                                                    size: [22.0, 2.0, 17.0],
                                                    inflate: -0.001,
                                                    mirror: false,
                                                },
                                            ],
                                            children: &[],
                                        }],
                                    },
                                    AcPartSpec {
                                        name: "dewlap",
                                        pivot: [0.0, 24.0, -57.5],
                                        rot: [0.0, 0.0, 0.0],
                                        boxes: &[AcBox {
                                            u: 97.0,
                                            v: 194.0,
                                            pos: [0.0, -4.0, -32.5],
                                            size: [0.0, 26.0, 65.0],
                                            inflate: 0.0,
                                            mirror: false,
                                        }],
                                        children: &[],
                                    },
                                    AcPartSpec {
                                        name: "cube_r9",
                                        pivot: [-7.0, -2.0, -69.0],
                                        rot: [0.0, 0.0, -0.7854],
                                        boxes: &[
                                            AcBox {
                                                u: 230.0,
                                                v: 149.0,
                                                pos: [-4.0, -26.0, 2.0],
                                                size: [8.0, 30.0, 8.0],
                                                inflate: 0.0,
                                                mirror: true,
                                            },
                                            AcBox {
                                                u: 227.0,
                                                v: 259.0,
                                                pos: [-4.0, -20.0, 19.0],
                                                size: [8.0, 24.0, 8.0],
                                                inflate: 0.0,
                                                mirror: true,
                                            },
                                            AcBox {
                                                u: 139.0,
                                                v: 62.0,
                                                pos: [-4.0, -13.0, 36.0],
                                                size: [8.0, 17.0, 8.0],
                                                inflate: 0.0,
                                                mirror: true,
                                            },
                                        ],
                                        children: &[],
                                    },
                                    AcPartSpec {
                                        name: "cube_r10",
                                        pivot: [7.0, -2.0, -69.0],
                                        rot: [0.0, 0.0, 0.7854],
                                        boxes: &[
                                            AcBox {
                                                u: 230.0,
                                                v: 149.0,
                                                pos: [-4.0, -26.0, 2.0],
                                                size: [8.0, 30.0, 8.0],
                                                inflate: 0.0,
                                                mirror: false,
                                            },
                                            AcBox {
                                                u: 227.0,
                                                v: 259.0,
                                                pos: [-4.0, -20.0, 19.0],
                                                size: [8.0, 24.0, 8.0],
                                                inflate: 0.0,
                                                mirror: false,
                                            },
                                            AcBox {
                                                u: 139.0,
                                                v: 62.0,
                                                pos: [-4.0, -13.0, 36.0],
                                                size: [8.0, 17.0, 8.0],
                                                inflate: 0.0,
                                                mirror: false,
                                            },
                                        ],
                                        children: &[],
                                    },
                                ],
                            }],
                        },
                        AcPartSpec {
                            name: "cube_r1",
                            pivot: [-24.0, -33.0, -39.0],
                            rot: [0.0, 0.0, -0.7854],
                            boxes: &[AcBox {
                                u: 0.0,
                                v: 123.0,
                                pos: [-6.0, -23.0, 14.5],
                                size: [11.0, 38.0, 11.0],
                                inflate: 0.0,
                                mirror: true,
                            }],
                            children: &[],
                        },
                        AcPartSpec {
                            name: "cube_r2",
                            pivot: [24.0, -33.0, -39.0],
                            rot: [0.0, 0.0, 0.7854],
                            boxes: &[AcBox {
                                u: 0.0,
                                v: 123.0,
                                pos: [-5.0, -23.0, 14.5],
                                size: [11.0, 38.0, 11.0],
                                inflate: 0.0,
                                mirror: false,
                            }],
                            children: &[],
                        },
                        AcPartSpec {
                            name: "cube_r3",
                            pivot: [-24.0, -33.0, -39.0],
                            rot: [0.3927, 0.0, -0.7854],
                            boxes: &[AcBox {
                                u: 146.0,
                                v: 285.0,
                                pos: [-7.0, -40.0, -6.5],
                                size: [13.0, 51.0, 13.0],
                                inflate: 0.0,
                                mirror: true,
                            }],
                            children: &[],
                        },
                        AcPartSpec {
                            name: "cube_r4",
                            pivot: [24.0, -33.0, -39.0],
                            rot: [0.3927, 0.0, 0.7854],
                            boxes: &[AcBox {
                                u: 146.0,
                                v: 285.0,
                                pos: [-6.0, -40.0, -6.5],
                                size: [13.0, 51.0, 13.0],
                                inflate: 0.0,
                                mirror: false,
                            }],
                            children: &[],
                        },
                    ],
                },
            ],
        }],
    }],
}];

static MODEL_MAGNETRONMODEL_TEX: [f32; 2] = [128.0, 128.0];
static MODEL_MAGNETRONMODEL: &[AcPartSpec] = &[
    AcPartSpec {
        name: "wheel",
        pivot: [0.0, 16.0, 0.0],
        rot: [0.0, 0.0, 0.0],
        boxes: &[
            AcBox {
                u: 28.0,
                v: 28.0,
                pos: [-3.0, -8.0, -8.0],
                size: [6.0, 4.0, 16.0],
                inflate: 0.0,
                mirror: false,
            },
            AcBox {
                u: 40.0,
                v: 60.0,
                pos: [-3.0, -4.0, -8.0],
                size: [6.0, 8.0, 4.0],
                inflate: 0.0,
                mirror: false,
            },
            AcBox {
                u: 56.0,
                v: 22.0,
                pos: [-3.0, -4.0, 4.0],
                size: [6.0, 8.0, 4.0],
                inflate: 0.0,
                mirror: false,
            },
            AcBox {
                u: 0.0,
                v: 44.0,
                pos: [-3.0, 4.0, -8.0],
                size: [6.0, 4.0, 16.0],
                inflate: 0.0,
                mirror: false,
            },
        ],
        children: &[],
    },
    AcPartSpec {
        name: "headPivot",
        pivot: [0.0, 0.0, -2.0],
        rot: [0.0, 0.0, 0.0],
        boxes: &[],
        children: &[AcPartSpec {
            name: "head",
            pivot: [0.0, 0.0, 0.0],
            rot: [0.3927, 0.0, 0.0],
            boxes: &[],
            children: &[AcPartSpec {
                name: "headExtra",
                pivot: [0.0, 2.0, 0.0],
                rot: [0.0, -0.7854, 0.0],
                boxes: &[
                    AcBox {
                        u: 52.0,
                        v: 48.0,
                        pos: [-2.0, -5.0, 18.0],
                        size: [6.0, 6.0, 6.0],
                        inflate: 0.0,
                        mirror: false,
                    },
                    AcBox {
                        u: 0.0,
                        v: 22.0,
                        pos: [-8.0, -5.0, 8.0],
                        size: [6.0, 6.0, 16.0],
                        inflate: 0.0,
                        mirror: false,
                    },
                    AcBox {
                        u: 28.0,
                        v: 48.0,
                        pos: [18.0, -5.0, -2.0],
                        size: [6.0, 6.0, 6.0],
                        inflate: 0.0,
                        mirror: false,
                    },
                    AcBox {
                        u: 48.0,
                        v: 0.0,
                        pos: [8.0, -5.0, -8.0],
                        size: [16.0, 6.0, 6.0],
                        inflate: 0.0,
                        mirror: false,
                    },
                    AcBox {
                        u: 0.0,
                        v: 0.0,
                        pos: [-8.0, -5.0, -8.0],
                        size: [16.0, 6.0, 16.0],
                        inflate: 0.0,
                        mirror: false,
                    },
                ],
                children: &[],
            }],
        }],
    },
];

static MODEL_MINEGUARDIANANCHORMODEL_TEX: [f32; 2] = [64.0, 64.0];
static MODEL_MINEGUARDIANANCHORMODEL: &[AcPartSpec] = &[AcPartSpec {
    name: "anchor",
    pivot: [0.0, -1.75, 0.0],
    rot: [0.0, 0.0, 0.0],
    boxes: &[
        AcBox {
            u: 0.0,
            v: 0.0,
            pos: [-6.0, -4.0, 0.0],
            size: [12.0, 14.0, 0.0],
            inflate: 0.0,
            mirror: false,
        },
        AcBox {
            u: 0.0,
            v: 14.0,
            pos: [-2.0, 4.0, -2.0],
            size: [4.0, 16.0, 4.0],
            inflate: 0.0,
            mirror: false,
        },
    ],
    children: &[
        AcPartSpec {
            name: "cube_r1",
            pivot: [0.0, 23.0, 0.0],
            rot: [0.0, 0.0, -0.7854],
            boxes: &[
                AcBox {
                    u: 24.0,
                    v: 0.0,
                    pos: [1.0, -15.0, -2.0],
                    size: [3.0, 3.0, 4.0],
                    inflate: 0.0,
                    mirror: true,
                },
                AcBox {
                    u: 16.0,
                    v: 26.0,
                    pos: [-2.0, -15.0, -2.0],
                    size: [3.0, 11.0, 4.0],
                    inflate: 0.0,
                    mirror: true,
                },
            ],
            children: &[],
        },
        AcPartSpec {
            name: "cube_r2",
            pivot: [0.0, 23.0, 0.0],
            rot: [0.0, 0.0, 0.7854],
            boxes: &[
                AcBox {
                    u: 24.0,
                    v: 0.0,
                    pos: [-4.0, -15.0, -2.0],
                    size: [3.0, 3.0, 4.0],
                    inflate: 0.0,
                    mirror: false,
                },
                AcBox {
                    u: 16.0,
                    v: 26.0,
                    pos: [-1.0, -15.0, -2.0],
                    size: [3.0, 11.0, 4.0],
                    inflate: 0.0,
                    mirror: false,
                },
                AcBox {
                    u: 16.0,
                    v: 14.0,
                    pos: [-4.0, -4.0, -3.0],
                    size: [6.0, 6.0, 6.0],
                    inflate: 0.0,
                    mirror: false,
                },
            ],
            children: &[],
        },
    ],
}];

static MODEL_MINEGUARDIANMODEL_TEX: [f32; 2] = [128.0, 128.0];
static MODEL_MINEGUARDIANMODEL: &[AcPartSpec] = &[AcPartSpec {
    name: "head",
    pivot: [0.0, 24.0, 0.0],
    rot: [0.0, 0.0, 0.0],
    boxes: &[
        AcBox {
            u: 0.0,
            v: 0.0,
            pos: [-6.0, -14.0, -8.0],
            size: [12.0, 12.0, 16.0],
            inflate: 0.0,
            mirror: false,
        },
        AcBox {
            u: 0.0,
            v: 28.0,
            pos: [-8.0, -14.0, -6.0],
            size: [2.0, 12.0, 12.0],
            inflate: 0.0,
            mirror: false,
        },
        AcBox {
            u: 0.0,
            v: 28.0,
            pos: [6.0, -14.0, -6.0],
            size: [2.0, 12.0, 12.0],
            inflate: 0.0,
            mirror: true,
        },
        AcBox {
            u: 16.0,
            v: 40.0,
            pos: [-6.0, -16.0, -6.0],
            size: [12.0, 2.0, 12.0],
            inflate: 0.0,
            mirror: true,
        },
    ],
    children: &[
        AcPartSpec {
            name: "head_r1",
            pivot: [0.0, 0.0, 0.0],
            rot: [0.0, 0.0, -3.1416],
            boxes: &[
                AcBox {
                    u: 16.0,
                    v: 38.0,
                    pos: [-1.5, -2.0, 0.0],
                    size: [3.0, 2.0, 0.0],
                    inflate: 0.0,
                    mirror: true,
                },
                AcBox {
                    u: 16.0,
                    v: 40.0,
                    pos: [-6.0, 0.0, -6.0],
                    size: [12.0, 2.0, 12.0],
                    inflate: 0.0,
                    mirror: true,
                },
            ],
            children: &[],
        },
        AcPartSpec {
            name: "eye",
            pivot: [0.0, -24.0, 0.0],
            rot: [0.0, 0.0, 0.0],
            boxes: &[AcBox {
                u: 8.0,
                v: 0.0,
                pos: [-1.0, 15.0, -8.25],
                size: [2.0, 2.0, 1.0],
                inflate: 0.0,
                mirror: false,
            }],
            children: &[],
        },
        AcPartSpec {
            name: "spikepart0",
            pivot: [0.0, -24.0, 0.0],
            rot: [0.0, 0.0, 0.7854],
            boxes: &[],
            children: &[AcPartSpec {
                name: "spike0",
                pivot: [0.0, 0.0, 0.0],
                rot: [0.0, 0.0, 0.0],
                boxes: &[AcBox {
                    u: 0.0,
                    v: 0.0,
                    pos: [10.25, -4.5, -1.0],
                    size: [2.0, 9.0, 2.0],
                    inflate: 0.0,
                    mirror: false,
                }],
                children: &[],
            }],
        },
        AcPartSpec {
            name: "spikepart1",
            pivot: [0.0, -24.0, 0.0],
            rot: [0.0, 0.0, -0.7854],
            boxes: &[],
            children: &[AcPartSpec {
                name: "spike1",
                pivot: [0.0, 0.0, 0.0],
                rot: [0.0, 0.0, 0.0],
                boxes: &[AcBox {
                    u: 0.0,
                    v: 0.0,
                    pos: [-12.25, -4.5, -1.0],
                    size: [2.0, 9.0, 2.0],
                    inflate: 0.0,
                    mirror: false,
                }],
                children: &[],
            }],
        },
        AcPartSpec {
            name: "spikepart2",
            pivot: [0.0, -24.0, 0.0],
            rot: [0.7854, 0.0, 0.0],
            boxes: &[],
            children: &[AcPartSpec {
                name: "spike2",
                pivot: [0.0, 0.0, 0.0],
                rot: [0.0, 0.0, 0.0],
                boxes: &[AcBox {
                    u: 0.0,
                    v: 0.0,
                    pos: [-1.0, -4.5, -12.25],
                    size: [2.0, 9.0, 2.0],
                    inflate: 0.0,
                    mirror: false,
                }],
                children: &[],
            }],
        },
        AcPartSpec {
            name: "spikepart3",
            pivot: [0.0, -24.0, 0.0],
            rot: [-0.7854, 0.0, 0.0],
            boxes: &[],
            children: &[AcPartSpec {
                name: "spike3",
                pivot: [0.0, 0.0, 0.0],
                rot: [0.0, 0.0, 0.0],
                boxes: &[AcBox {
                    u: 0.0,
                    v: 0.0,
                    pos: [-1.0, -4.5, 10.5],
                    size: [2.0, 9.0, 2.0],
                    inflate: 0.0,
                    mirror: false,
                }],
                children: &[],
            }],
        },
        AcPartSpec {
            name: "spikepart4",
            pivot: [0.0, -24.0, 0.0],
            rot: [0.0, 0.0, 2.3562],
            boxes: &[],
            children: &[AcPartSpec {
                name: "spike4",
                pivot: [0.0, 0.0, 0.0],
                rot: [0.0, 0.0, 0.0],
                boxes: &[AcBox {
                    u: 0.0,
                    v: 0.0,
                    pos: [10.25, -27.5, -1.0],
                    size: [2.0, 9.0, 2.0],
                    inflate: 0.0,
                    mirror: false,
                }],
                children: &[],
            }],
        },
        AcPartSpec {
            name: "spikepart5",
            pivot: [0.0, -24.0, 0.0],
            rot: [0.0, 0.0, -2.3562],
            boxes: &[],
            children: &[AcPartSpec {
                name: "spike5",
                pivot: [0.0, 0.0, 0.0],
                rot: [0.0, 0.0, 0.0],
                boxes: &[AcBox {
                    u: 0.0,
                    v: 0.0,
                    pos: [-12.25, -27.5, -1.0],
                    size: [2.0, 9.0, 2.0],
                    inflate: 0.0,
                    mirror: false,
                }],
                children: &[],
            }],
        },
        AcPartSpec {
            name: "spikepart6",
            pivot: [0.0, -24.0, 0.0],
            rot: [2.3562, 0.0, 0.0],
            boxes: &[],
            children: &[AcPartSpec {
                name: "spike6",
                pivot: [0.0, 0.0, 0.0],
                rot: [0.0, 0.0, 0.0],
                boxes: &[AcBox {
                    u: 0.0,
                    v: 0.0,
                    pos: [-1.0, -28.5, -12.25],
                    size: [2.0, 9.0, 2.0],
                    inflate: 0.0,
                    mirror: false,
                }],
                children: &[],
            }],
        },
        AcPartSpec {
            name: "spikepart7",
            pivot: [0.0, -24.0, 0.0],
            rot: [-2.3562, 0.0, 0.0],
            boxes: &[],
            children: &[AcPartSpec {
                name: "spike7",
                pivot: [0.0, 0.0, 0.0],
                rot: [0.0, 0.0, 0.0],
                boxes: &[AcBox {
                    u: 0.0,
                    v: 0.0,
                    pos: [-1.0, -27.5, 10.25],
                    size: [2.0, 9.0, 2.0],
                    inflate: 0.0,
                    mirror: false,
                }],
                children: &[],
            }],
        },
        AcPartSpec {
            name: "spikepart8",
            pivot: [0.0, -24.0, 0.0],
            rot: [1.5708, -0.7854, 0.0],
            boxes: &[],
            children: &[AcPartSpec {
                name: "spike8",
                pivot: [0.0, 0.0, 0.0],
                rot: [0.0, 0.0, 0.0],
                boxes: &[AcBox {
                    u: 0.0,
                    v: 0.0,
                    pos: [-1.0, -17.5, -17.0],
                    size: [2.0, 9.0, 2.0],
                    inflate: 0.0,
                    mirror: false,
                }],
                children: &[],
            }],
        },
        AcPartSpec {
            name: "spikepart9",
            pivot: [0.0, -24.0, 0.0],
            rot: [1.5708, 0.7854, 0.0],
            boxes: &[],
            children: &[AcPartSpec {
                name: "spike9",
                pivot: [0.0, 0.0, 0.0],
                rot: [0.0, 0.0, 0.0],
                boxes: &[AcBox {
                    u: 0.0,
                    v: 0.0,
                    pos: [-1.0, -17.5, -17.0],
                    size: [2.0, 9.0, 2.0],
                    inflate: 0.0,
                    mirror: false,
                }],
                children: &[],
            }],
        },
        AcPartSpec {
            name: "spikepart10",
            pivot: [0.0, -24.0, 0.0],
            rot: [1.5708, -2.3562, 0.0],
            boxes: &[],
            children: &[AcPartSpec {
                name: "spike10",
                pivot: [0.0, 0.0, 0.0],
                rot: [0.0, 0.0, 0.0],
                boxes: &[AcBox {
                    u: 0.0,
                    v: 0.0,
                    pos: [-1.0, -17.5, -17.0],
                    size: [2.0, 9.0, 2.0],
                    inflate: 0.0,
                    mirror: false,
                }],
                children: &[],
            }],
        },
        AcPartSpec {
            name: "spikepart11",
            pivot: [0.0, -24.0, 0.0],
            rot: [1.5708, 2.3562, 0.0],
            boxes: &[],
            children: &[AcPartSpec {
                name: "spike11",
                pivot: [0.0, 0.0, 0.0],
                rot: [0.0, 0.0, 0.0],
                boxes: &[AcBox {
                    u: 0.0,
                    v: 0.0,
                    pos: [-1.0, -17.5, -17.0],
                    size: [2.0, 9.0, 2.0],
                    inflate: 0.0,
                    mirror: false,
                }],
                children: &[],
            }],
        },
    ],
}];

static MODEL_MUSHROOMCLOUDMODEL_TEX: [f32; 2] = [512.0, 512.0];
static MODEL_MUSHROOMCLOUDMODEL: &[AcPartSpec] = &[AcPartSpec {
    name: "mushroom_cloud",
    pivot: [0.0, 24.0, 0.0],
    rot: [0.0, 0.0, 0.0],
    boxes: &[],
    children: &[AcPartSpec {
        name: "lightBall",
        pivot: [0.0, -19.0, 0.0],
        rot: [0.0, 0.0, 0.0],
        boxes: &[AcBox {
            u: 300.0,
            v: 0.0,
            pos: [-16.0, -16.0, -16.0],
            size: [32.0, 32.0, 32.0],
            inflate: 0.0,
            mirror: false,
        }],
        children: &[
            AcPartSpec {
                name: "lowerCloud",
                pivot: [0.0, 5.0, 0.0],
                rot: [0.0, 0.0, 0.0],
                boxes: &[AcBox {
                    u: 0.0,
                    v: 0.0,
                    pos: [-50.0, -9.0, -50.0],
                    size: [100.0, 16.0, 100.0],
                    inflate: 0.0,
                    mirror: false,
                }],
                children: &[AcPartSpec {
                    name: "lowerCloud_planes",
                    pivot: [0.0, 0.0, 0.0],
                    rot: [0.0, 0.0, 0.0],
                    boxes: &[],
                    children: &[
                        AcPartSpec {
                            name: "cube_r1",
                            pivot: [-16.0, -20.0, 16.0],
                            rot: [0.0, 0.7854, 0.0],
                            boxes: &[AcBox {
                                u: 142.0,
                                v: 342.0,
                                pos: [-66.0, -13.0, 0.0],
                                size: [66.0, 40.0, 0.0],
                                inflate: 0.0,
                                mirror: true,
                            }],
                            children: &[],
                        },
                        AcPartSpec {
                            name: "cube_r2",
                            pivot: [16.0, -20.0, -16.0],
                            rot: [0.0, 0.7854, 0.0],
                            boxes: &[AcBox {
                                u: 142.0,
                                v: 342.0,
                                pos: [0.0, -13.0, 0.0],
                                size: [66.0, 40.0, 0.0],
                                inflate: 0.0,
                                mirror: false,
                            }],
                            children: &[],
                        },
                        AcPartSpec {
                            name: "cube_r3",
                            pivot: [16.0, -20.0, 16.0],
                            rot: [0.0, -0.7854, 0.0],
                            boxes: &[AcBox {
                                u: 142.0,
                                v: 342.0,
                                pos: [0.0, -13.0, 0.0],
                                size: [66.0, 40.0, 0.0],
                                inflate: 0.0,
                                mirror: false,
                            }],
                            children: &[],
                        },
                        AcPartSpec {
                            name: "cube_r4",
                            pivot: [-16.0, -20.0, -16.0],
                            rot: [0.0, -0.7854, 0.0],
                            boxes: &[AcBox {
                                u: 142.0,
                                v: 342.0,
                                pos: [-66.0, -13.0, 0.0],
                                size: [66.0, 40.0, 0.0],
                                inflate: 0.0,
                                mirror: true,
                            }],
                            children: &[],
                        },
                    ],
                }],
            },
            AcPartSpec {
                name: "plume",
                pivot: [0.0, 9.0, 0.0],
                rot: [0.0, 0.0, 0.0],
                boxes: &[],
                children: &[
                    AcPartSpec {
                        name: "cube_r5",
                        pivot: [0.0, -44.8333, 0.0],
                        rot: [0.0, -0.7854, 0.0],
                        boxes: &[AcBox {
                            u: 256.0,
                            v: 220.0,
                            pos: [-32.0, -61.0, 0.0],
                            size: [64.0, 122.0, 0.0],
                            inflate: 0.0,
                            mirror: false,
                        }],
                        children: &[],
                    },
                    AcPartSpec {
                        name: "cube_r6",
                        pivot: [0.0, -44.8333, 0.0],
                        rot: [0.0, 0.7854, 0.0],
                        boxes: &[AcBox {
                            u: 256.0,
                            v: 220.0,
                            pos: [-32.0, -61.0, 0.0],
                            size: [64.0, 122.0, 0.0],
                            inflate: 0.0,
                            mirror: false,
                        }],
                        children: &[],
                    },
                    AcPartSpec {
                        name: "plumeBlast",
                        pivot: [0.0, -80.8333, 0.0],
                        rot: [0.0, 0.0, 0.0],
                        boxes: &[AcBox {
                            u: 240.0,
                            v: 116.0,
                            pos: [-18.0, 0.0, -18.0],
                            size: [36.0, 29.0, 36.0],
                            inflate: 0.0,
                            mirror: false,
                        }],
                        children: &[],
                    },
                    AcPartSpec {
                        name: "plumeRing",
                        pivot: [0.0, -35.8333, 0.0],
                        rot: [0.0, 0.0, 0.0],
                        boxes: &[AcBox {
                            u: 296.0,
                            v: 440.0,
                            pos: [-36.0, 0.0, -36.0],
                            size: [72.0, 0.0, 72.0],
                            inflate: 0.0,
                            mirror: false,
                        }],
                        children: &[],
                    },
                    AcPartSpec {
                        name: "upperCloud",
                        pivot: [0.0, -80.8333, 0.0],
                        rot: [0.0, 0.0, 0.0],
                        boxes: &[AcBox {
                            u: 0.0,
                            v: 116.0,
                            pos: [-40.0, -24.0, -40.0],
                            size: [80.0, 24.0, 80.0],
                            inflate: 0.0,
                            mirror: false,
                        }],
                        children: &[
                            AcPartSpec {
                                name: "upperCloud1",
                                pivot: [0.0, -24.0, 0.0],
                                rot: [0.0, 0.0, 0.0],
                                boxes: &[AcBox {
                                    u: 0.0,
                                    v: 220.0,
                                    pos: [-32.0, -15.0, -32.0],
                                    size: [64.0, 15.0, 64.0],
                                    inflate: 0.0,
                                    mirror: false,
                                }],
                                children: &[],
                            },
                            AcPartSpec {
                                name: "upperCloud_planes",
                                pivot: [0.0, -12.0, 0.0],
                                rot: [0.0, 0.0, 0.0],
                                boxes: &[],
                                children: &[
                                    AcPartSpec {
                                        name: "cube_r7",
                                        pivot: [16.0, 112.0, -16.0],
                                        rot: [0.0, 0.7854, 0.0],
                                        boxes: &[AcBox {
                                            u: 0.0,
                                            v: 299.0,
                                            pos: [-23.0, -152.0, 0.0],
                                            size: [71.0, 69.0, 0.0],
                                            inflate: 0.0,
                                            mirror: false,
                                        }],
                                        children: &[],
                                    },
                                    AcPartSpec {
                                        name: "cube_r8",
                                        pivot: [16.0, 112.0, 16.0],
                                        rot: [0.0, -0.7854, 0.0],
                                        boxes: &[AcBox {
                                            u: 0.0,
                                            v: 299.0,
                                            pos: [-23.0, -152.0, 0.0],
                                            size: [71.0, 69.0, 0.0],
                                            inflate: 0.0,
                                            mirror: false,
                                        }],
                                        children: &[],
                                    },
                                    AcPartSpec {
                                        name: "cube_r9",
                                        pivot: [-16.0, 112.0, 16.0],
                                        rot: [0.0, 0.7854, 0.0],
                                        boxes: &[AcBox {
                                            u: 0.0,
                                            v: 299.0,
                                            pos: [-48.0, -152.0, 0.0],
                                            size: [71.0, 69.0, 0.0],
                                            inflate: 0.0,
                                            mirror: true,
                                        }],
                                        children: &[],
                                    },
                                    AcPartSpec {
                                        name: "cube_r10",
                                        pivot: [-16.0, 112.0, -16.0],
                                        rot: [0.0, -0.7854, 0.0],
                                        boxes: &[AcBox {
                                            u: 0.0,
                                            v: 299.0,
                                            pos: [-48.0, -152.0, 0.0],
                                            size: [71.0, 69.0, 0.0],
                                            inflate: 0.0,
                                            mirror: true,
                                        }],
                                        children: &[],
                                    },
                                ],
                            },
                            AcPartSpec {
                                name: "rings",
                                pivot: [0.0, -55.0, 0.0],
                                rot: [0.0, 0.0, 0.0],
                                boxes: &[],
                                children: &[
                                    AcPartSpec {
                                        name: "upperRing",
                                        pivot: [0.0, -4.0, 0.0],
                                        rot: [0.0, 0.0, 0.0],
                                        boxes: &[AcBox {
                                            u: 296.0,
                                            v: 440.0,
                                            pos: [-36.0, 0.0, -36.0],
                                            size: [72.0, 0.0, 72.0],
                                            inflate: 0.0,
                                            mirror: false,
                                        }],
                                        children: &[],
                                    },
                                    AcPartSpec {
                                        name: "lowerRing",
                                        pivot: [0.0, 4.0, 0.0],
                                        rot: [0.0, 0.0, 0.0],
                                        boxes: &[AcBox {
                                            u: 296.0,
                                            v: 440.0,
                                            pos: [-36.0, 0.0, -36.0],
                                            size: [72.0, 0.0, 72.0],
                                            inflate: 0.0,
                                            mirror: false,
                                        }],
                                        children: &[],
                                    },
                                ],
                            },
                        ],
                    },
                ],
            },
        ],
    }],
}];

static MODEL_NOTORMODEL_TEX: [f32; 2] = [64.0, 64.0];
static MODEL_NOTORMODEL: &[AcPartSpec] = &[AcPartSpec {
    name: "body",
    pivot: [0.0, 20.0, 0.0],
    rot: [0.0, 0.0, 0.0],
    boxes: &[AcBox {
        u: 0.0,
        v: 4.0,
        pos: [-2.0, -2.0, -2.0],
        size: [4.0, 4.0, 4.0],
        inflate: 0.0,
        mirror: false,
    }],
    children: &[
        AcPartSpec {
            name: "propeller",
            pivot: [0.0, -2.0, 0.0],
            rot: [0.0, 0.0, 0.0],
            boxes: &[AcBox {
                u: 0.0,
                v: 0.0,
                pos: [-0.5, -2.0, 0.0],
                size: [1.0, 3.0, 0.0],
                inflate: 0.0,
                mirror: false,
            }],
            children: &[
                AcPartSpec {
                    name: "cube_r1",
                    pivot: [0.0, -1.0, 0.0],
                    rot: [0.0, -1.5708, 0.0],
                    boxes: &[AcBox {
                        u: 0.0,
                        v: 0.0,
                        pos: [-0.5, -1.0, 0.0],
                        size: [1.0, 3.0, 0.0],
                        inflate: 0.0,
                        mirror: false,
                    }],
                    children: &[],
                },
                AcPartSpec {
                    name: "blades",
                    pivot: [0.0, -1.0, 0.0],
                    rot: [0.0, 0.0, 0.0],
                    boxes: &[AcBox {
                        u: 0.0,
                        v: 0.0,
                        pos: [-9.0, 0.0, -2.0],
                        size: [18.0, 0.0, 4.0],
                        inflate: 0.0,
                        mirror: false,
                    }],
                    children: &[],
                },
            ],
        },
        AcPartSpec {
            name: "larm",
            pivot: [-1.5, 2.0, 2.0],
            rot: [0.0, 0.0, 0.0],
            boxes: &[AcBox {
                u: 4.0,
                v: 12.0,
                pos: [-0.5, 0.0, 0.0],
                size: [1.0, 2.0, 0.0],
                inflate: 0.0,
                mirror: false,
            }],
            children: &[],
        },
        AcPartSpec {
            name: "rarm",
            pivot: [1.5, 2.0, 2.0],
            rot: [0.0, 0.0, 0.0],
            boxes: &[AcBox {
                u: 4.0,
                v: 12.0,
                pos: [-0.5, 0.0, 0.0],
                size: [1.0, 2.0, 0.0],
                inflate: 0.0,
                mirror: false,
            }],
            children: &[],
        },
        AcPartSpec {
            name: "rleg",
            pivot: [1.5, 2.0, -2.0],
            rot: [0.0, 0.0, 0.0],
            boxes: &[AcBox {
                u: 4.0,
                v: 12.0,
                pos: [-0.5, 0.0, 0.0],
                size: [1.0, 2.0, 0.0],
                inflate: 0.0,
                mirror: false,
            }],
            children: &[],
        },
        AcPartSpec {
            name: "lleg",
            pivot: [-1.5, 2.0, -2.0],
            rot: [0.0, 0.0, 0.0],
            boxes: &[AcBox {
                u: 4.0,
                v: 12.0,
                pos: [-0.5, 0.0, 0.0],
                size: [1.0, 2.0, 0.0],
                inflate: 0.0,
                mirror: false,
            }],
            children: &[],
        },
    ],
}];

static MODEL_NUCLEEPERMODEL_TEX: [f32; 2] = [128.0, 128.0];
static MODEL_NUCLEEPERMODEL: &[AcPartSpec] = &[AcPartSpec {
    name: "base",
    pivot: [0.0, 15.5, 0.0],
    rot: [0.0, 0.0, 0.0],
    boxes: &[AcBox {
        u: 80.0,
        v: 21.0,
        pos: [-7.0, -36.5, -5.0],
        size: [14.0, 38.0, 10.0],
        inflate: 0.0,
        mirror: false,
    }],
    children: &[
        AcPartSpec {
            name: "coreTop",
            pivot: [0.0, -62.5, 0.0],
            rot: [0.0, 0.0, 0.0],
            boxes: &[AcBox {
                u: 0.0,
                v: 0.0,
                pos: [-8.0, 3.0, -8.0],
                size: [16.0, 8.0, 16.0],
                inflate: 0.0,
                mirror: false,
            }],
            children: &[],
        },
        AcPartSpec {
            name: "head",
            pivot: [0.0, -37.5, 0.0],
            rot: [0.0, 0.0, 0.0],
            boxes: &[
                AcBox {
                    u: 0.0,
                    v: 48.0,
                    pos: [-7.0, -14.0, -7.0],
                    size: [14.0, 14.0, 14.0],
                    inflate: 0.0,
                    mirror: false,
                },
                AcBox {
                    u: 26.0,
                    v: 86.0,
                    pos: [-6.0, -13.5, -6.0],
                    size: [12.0, 12.0, 12.0],
                    inflate: 0.0,
                    mirror: false,
                },
            ],
            children: &[
                AcPartSpec {
                    name: "rpupil",
                    pivot: [-3.5, -9.0, -5.6],
                    rot: [0.0, 0.0, 0.0],
                    boxes: &[AcBox {
                        u: 26.0,
                        v: 86.0,
                        pos: [-0.5, -0.5, -0.5],
                        size: [1.0, 1.0, 1.0],
                        inflate: 0.0,
                        mirror: false,
                    }],
                    children: &[],
                },
                AcPartSpec {
                    name: "lpupil",
                    pivot: [3.5, -9.0, -5.6],
                    rot: [0.0, 0.0, 0.0],
                    boxes: &[AcBox {
                        u: 26.0,
                        v: 86.0,
                        pos: [-0.5, -0.5, -0.5],
                        size: [1.0, 1.0, 1.0],
                        inflate: 0.0,
                        mirror: true,
                    }],
                    children: &[],
                },
            ],
        },
        AcPartSpec {
            name: "rleg2",
            pivot: [-7.0, -1.0, 3.5],
            rot: [0.0, 0.0, 0.0],
            boxes: &[AcBox {
                u: 80.0,
                v: 69.0,
                pos: [-2.0, -2.5, -3.5],
                size: [6.0, 5.0, 12.0],
                inflate: 0.0,
                mirror: false,
            }],
            children: &[AcPartSpec {
                name: "rfoot2",
                pivot: [1.0, -2.5, 4.5],
                rot: [0.0, 0.0, 0.0],
                boxes: &[
                    AcBox {
                        u: 0.0,
                        v: 93.0,
                        pos: [-4.0, 0.0, 0.0],
                        size: [8.0, 12.0, 5.0],
                        inflate: 0.0,
                        mirror: false,
                    },
                    AcBox {
                        u: 1.0,
                        v: 28.0,
                        pos: [0.0, 0.0, 5.0],
                        size: [0.0, 6.0, 3.0],
                        inflate: 0.0,
                        mirror: false,
                    },
                ],
                children: &[],
            }],
        },
        AcPartSpec {
            name: "lleg2",
            pivot: [7.0, -1.0, 3.5],
            rot: [0.0, 0.0, 0.0],
            boxes: &[AcBox {
                u: 80.0,
                v: 69.0,
                pos: [-4.0, -2.5, -3.5],
                size: [6.0, 5.0, 12.0],
                inflate: 0.0,
                mirror: true,
            }],
            children: &[AcPartSpec {
                name: "lfoot2",
                pivot: [-1.0, -2.5, 4.5],
                rot: [0.0, 0.0, 0.0],
                boxes: &[
                    AcBox {
                        u: 0.0,
                        v: 93.0,
                        pos: [-4.0, 0.0, 0.0],
                        size: [8.0, 12.0, 5.0],
                        inflate: 0.0,
                        mirror: true,
                    },
                    AcBox {
                        u: 1.0,
                        v: 28.0,
                        pos: [0.0, 0.0, 5.0],
                        size: [0.0, 6.0, 3.0],
                        inflate: 0.0,
                        mirror: true,
                    },
                ],
                children: &[],
            }],
        },
        AcPartSpec {
            name: "lleg",
            pivot: [7.0, -1.0, -3.5],
            rot: [0.0, 0.0, 0.0],
            boxes: &[AcBox {
                u: 44.0,
                v: 69.0,
                pos: [-4.0, -2.5, -8.5],
                size: [6.0, 5.0, 12.0],
                inflate: 0.0,
                mirror: true,
            }],
            children: &[AcPartSpec {
                name: "lfoot1",
                pivot: [-1.0, -2.5, -4.5],
                rot: [0.0, 0.0, 0.0],
                boxes: &[
                    AcBox {
                        u: 0.0,
                        v: 76.0,
                        pos: [-4.0, 0.0, -5.0],
                        size: [8.0, 12.0, 5.0],
                        inflate: 0.0,
                        mirror: true,
                    },
                    AcBox {
                        u: 0.0,
                        v: 46.0,
                        pos: [0.0, 0.0, -8.0],
                        size: [0.0, 6.0, 5.0],
                        inflate: 0.0,
                        mirror: true,
                    },
                ],
                children: &[],
            }],
        },
        AcPartSpec {
            name: "rleg",
            pivot: [-7.0, -1.0, -3.5],
            rot: [0.0, 0.0, 0.0],
            boxes: &[AcBox {
                u: 44.0,
                v: 69.0,
                pos: [-2.0, -2.5, -8.5],
                size: [6.0, 5.0, 12.0],
                inflate: 0.0,
                mirror: false,
            }],
            children: &[AcPartSpec {
                name: "rfoot",
                pivot: [1.0, -2.5, -4.5],
                rot: [0.0, 0.0, 0.0],
                boxes: &[
                    AcBox {
                        u: 0.0,
                        v: 76.0,
                        pos: [-4.0, 0.0, -5.0],
                        size: [8.0, 12.0, 5.0],
                        inflate: 0.0,
                        mirror: false,
                    },
                    AcBox {
                        u: 0.0,
                        v: 46.0,
                        pos: [0.0, 0.0, -8.0],
                        size: [0.0, 6.0, 5.0],
                        inflate: 0.0,
                        mirror: false,
                    },
                ],
                children: &[],
            }],
        },
        AcPartSpec {
            name: "coreBottom",
            pivot: [0.0, -27.5, 0.0],
            rot: [0.0, 0.0, 0.0],
            boxes: &[AcBox {
                u: 0.0,
                v: 24.0,
                pos: [-8.0, -11.0, -8.0],
                size: [16.0, 8.0, 16.0],
                inflate: 0.0,
                mirror: false,
            }],
            children: &[],
        },
    ],
}];

static MODEL_PEWENBOATMODEL_TEX: [f32; 2] = [128.0, 128.0];
static MODEL_PEWENBOATMODEL: &[AcPartSpec] = &[
    AcPartSpec {
        name: "bottom",
        pivot: [0.0, 22.5, 2.0],
        rot: [0.0, 0.0, 0.0],
        boxes: &[
            AcBox {
                u: 0.0,
                v: 0.0,
                pos: [-10.0, -1.5, -17.0],
                size: [20.0, 3.0, 32.0],
                inflate: 0.0,
                mirror: false,
            },
            AcBox {
                u: 97.0,
                v: 65.0,
                pos: [6.0, 5.5, 2.0],
                size: [2.0, 2.0, 2.0],
                inflate: 0.0,
                mirror: true,
            },
            AcBox {
                u: 80.0,
                v: 49.0,
                pos: [1.0, 1.5, 2.0],
                size: [7.0, 4.0, 8.0],
                inflate: 0.0,
                mirror: true,
            },
            AcBox {
                u: 80.0,
                v: 49.0,
                pos: [-8.0, 1.5, 2.0],
                size: [7.0, 4.0, 8.0],
                inflate: 0.0,
                mirror: false,
            },
            AcBox {
                u: 97.0,
                v: 65.0,
                pos: [-8.0, 5.5, 2.0],
                size: [2.0, 2.0, 2.0],
                inflate: 0.0,
                mirror: false,
            },
        ],
        children: &[],
    },
    AcPartSpec {
        name: "right",
        pivot: [0.0, 24.0, 0.0],
        rot: [0.0, 0.0, 0.0],
        boxes: &[
            AcBox {
                u: 68.0,
                v: 72.0,
                pos: [-10.0, -16.0, 3.0],
                size: [2.0, 13.0, 12.0],
                inflate: 0.0,
                mirror: false,
            },
            AcBox {
                u: 61.0,
                v: 45.0,
                pos: [-10.0, -11.0, -13.0],
                size: [2.0, 8.0, 16.0],
                inflate: 0.0,
                mirror: true,
            },
        ],
        children: &[],
    },
    AcPartSpec {
        name: "left",
        pivot: [0.0, 24.0, 0.0],
        rot: [0.0, 0.0, 0.0],
        boxes: &[
            AcBox {
                u: 0.0,
                v: 61.0,
                pos: [8.0, -11.0, -13.0],
                size: [2.0, 8.0, 16.0],
                inflate: 0.0,
                mirror: false,
            },
            AcBox {
                u: 0.0,
                v: 0.0,
                pos: [8.0, -16.0, 3.0],
                size: [2.0, 13.0, 12.0],
                inflate: 0.0,
                mirror: false,
            },
        ],
        children: &[],
    },
    AcPartSpec {
        name: "back",
        pivot: [0.0, 14.5, 16.0],
        rot: [0.0, 0.0, 0.0],
        boxes: &[AcBox {
            u: 36.0,
            v: 69.0,
            pos: [-10.0, -6.5, -1.0],
            size: [20.0, 13.0, 2.0],
            inflate: 0.0,
            mirror: false,
        }],
        children: &[],
    },
    AcPartSpec {
        name: "front",
        pivot: [0.0, 24.0, 0.0],
        rot: [0.0, 0.0, 0.0],
        boxes: &[AcBox {
            u: 72.0,
            v: 0.0,
            pos: [-10.0, -11.0, -15.0],
            size: [20.0, 8.0, 2.0],
            inflate: 0.0,
            mirror: false,
        }],
        children: &[],
    },
    AcPartSpec {
        name: "paddle_left",
        pivot: [10.5, 12.25, 1.0],
        rot: [0.0, 0.0, 0.5236],
        boxes: &[
            AcBox {
                u: 46.0,
                v: 100.0,
                pos: [-6.0, -1.25, -1.0],
                size: [18.0, 2.0, 2.0],
                inflate: 0.0,
                mirror: false,
            },
            AcBox {
                u: 72.0,
                v: 25.0,
                pos: [8.0, -4.25, -0.9],
                size: [7.0, 6.0, 1.0],
                inflate: 0.0,
                mirror: true,
            },
        ],
        children: &[],
    },
    AcPartSpec {
        name: "paddle_right",
        pivot: [-10.5, 12.25, 1.0],
        rot: [0.0, 0.0, -0.5236],
        boxes: &[
            AcBox {
                u: 46.0,
                v: 100.0,
                pos: [-12.0, -1.25, -1.0],
                size: [18.0, 2.0, 2.0],
                inflate: 0.0,
                mirror: true,
            },
            AcBox {
                u: 72.0,
                v: 25.0,
                pos: [-15.0, -4.25, -0.9],
                size: [7.0, 6.0, 1.0],
                inflate: 0.0,
                mirror: false,
            },
        ],
        children: &[],
    },
    AcPartSpec {
        name: "water_mask",
        pivot: [0.0, 25.0, 0.0],
        rot: [0.0, 0.0, 0.0],
        boxes: &[AcBox {
            u: 0.0,
            v: 0.0,
            pos: [-8.0, -13.0, -13.0],
            size: [16.0, 10.0, 28.0],
            inflate: 0.0,
            mirror: false,
        }],
        children: &[],
    },
    AcPartSpec {
        name: "bb_main",
        pivot: [0.0, 24.0, 0.0],
        rot: [0.0, 0.0, 0.0],
        boxes: &[AcBox {
            u: 0.0,
            v: 35.0,
            pos: [-10.0, -19.0, -15.0],
            size: [20.0, 8.0, 18.0],
            inflate: 0.0,
            mirror: false,
        }],
        children: &[],
    },
];

static MODEL_QUARRYSMASHERMODEL_TEX: [f32; 2] = [128.0, 128.0];
static MODEL_QUARRYSMASHERMODEL: &[AcPartSpec] = &[AcPartSpec {
    name: "body",
    pivot: [0.0, 18.0, 0.0],
    rot: [0.0, 0.0, 0.0],
    boxes: &[
        AcBox {
            u: 20.0,
            v: 41.0,
            pos: [4.0, -1.5, -3.0],
            size: [2.0, 7.0, 6.0],
            inflate: 0.0,
            mirror: false,
        },
        AcBox {
            u: 36.0,
            v: 41.0,
            pos: [-6.0, -1.5, -3.0],
            size: [2.0, 7.0, 6.0],
            inflate: 0.0,
            mirror: false,
        },
        AcBox {
            u: 0.0,
            v: 0.0,
            pos: [-6.0, -10.5, -6.0],
            size: [12.0, 9.0, 12.0],
            inflate: 0.0,
            mirror: false,
        },
    ],
    children: &[
        AcPartSpec {
            name: "cube_r1",
            pivot: [0.0, -6.0, 0.0],
            rot: [0.7854, 0.0, 1.5708],
            boxes: &[
                AcBox {
                    u: 54.0,
                    v: 4.0,
                    pos: [-1.5, -17.5, -2.0],
                    size: [4.0, 4.0, 4.0],
                    inflate: 0.0,
                    mirror: false,
                },
                AcBox {
                    u: 48.0,
                    v: 26.0,
                    pos: [-0.5, -13.5, -1.0],
                    size: [2.0, 7.0, 2.0],
                    inflate: 0.0,
                    mirror: false,
                },
            ],
            children: &[],
        },
        AcPartSpec {
            name: "cube_r2",
            pivot: [0.0, -6.0, 0.0],
            rot: [0.7854, 0.0, -1.5708],
            boxes: &[
                AcBox {
                    u: 54.0,
                    v: 4.0,
                    pos: [-2.5, -17.5, -2.0],
                    size: [4.0, 4.0, 4.0],
                    inflate: 0.0,
                    mirror: true,
                },
                AcBox {
                    u: 48.0,
                    v: 26.0,
                    pos: [-1.5, -13.5, -1.0],
                    size: [2.0, 7.0, 2.0],
                    inflate: 0.0,
                    mirror: true,
                },
            ],
            children: &[],
        },
        AcPartSpec {
            name: "cube_r3",
            pivot: [0.0, -6.0, 0.0],
            rot: [-0.7854, 0.0, -1.5708],
            boxes: &[
                AcBox {
                    u: 54.0,
                    v: 4.0,
                    pos: [-2.5, -17.5, -2.0],
                    size: [4.0, 4.0, 4.0],
                    inflate: 0.0,
                    mirror: true,
                },
                AcBox {
                    u: 48.0,
                    v: 26.0,
                    pos: [-1.5, -13.5, -1.0],
                    size: [2.0, 7.0, 2.0],
                    inflate: 0.0,
                    mirror: true,
                },
            ],
            children: &[],
        },
        AcPartSpec {
            name: "cube_r4",
            pivot: [0.0, -6.0, 0.0],
            rot: [-0.7854, 0.0, 1.5708],
            boxes: &[
                AcBox {
                    u: 54.0,
                    v: 4.0,
                    pos: [-1.5, -17.5, -2.0],
                    size: [4.0, 4.0, 4.0],
                    inflate: 0.0,
                    mirror: false,
                },
                AcBox {
                    u: 48.0,
                    v: 26.0,
                    pos: [-0.5, -13.5, -1.0],
                    size: [2.0, 7.0, 2.0],
                    inflate: 0.0,
                    mirror: false,
                },
            ],
            children: &[],
        },
        AcPartSpec {
            name: "arm2",
            pivot: [0.0, -6.0, 0.0],
            rot: [0.0, 0.0, 0.0],
            boxes: &[
                AcBox {
                    u: 0.0,
                    v: 54.0,
                    pos: [-20.0, -9.5, -4.0],
                    size: [8.0, 13.0, 8.0],
                    inflate: 0.0,
                    mirror: true,
                },
                AcBox {
                    u: 32.0,
                    v: 58.0,
                    pos: [-18.0, -14.5, -2.0],
                    size: [4.0, 5.0, 4.0],
                    inflate: 0.0,
                    mirror: true,
                },
                AcBox {
                    u: 42.0,
                    v: 61.0,
                    pos: [-32.0, -11.5, -4.0],
                    size: [14.0, 0.0, 6.0],
                    inflate: 0.0,
                    mirror: true,
                },
                AcBox {
                    u: 46.0,
                    v: 48.0,
                    pos: [-14.0, -11.5, -2.0],
                    size: [14.0, 0.0, 6.0],
                    inflate: 0.0,
                    mirror: true,
                },
                AcBox {
                    u: 36.0,
                    v: 4.0,
                    pos: [-12.0, -4.5, -2.0],
                    size: [6.0, 5.0, 3.0],
                    inflate: 0.0,
                    mirror: true,
                },
            ],
            children: &[],
        },
        AcPartSpec {
            name: "coil",
            pivot: [0.0, 2.5, 0.0],
            rot: [0.0, 0.0, 0.0],
            boxes: &[
                AcBox {
                    u: 0.0,
                    v: 21.0,
                    pos: [-4.5, -3.5, -3.5],
                    size: [9.0, 7.0, 7.0],
                    inflate: 0.0,
                    mirror: false,
                },
                AcBox {
                    u: 26.0,
                    v: 29.0,
                    pos: [-4.0, -3.0, -3.0],
                    size: [8.0, 6.0, 6.0],
                    inflate: 0.0,
                    mirror: false,
                },
            ],
            children: &[],
        },
        AcPartSpec {
            name: "lleg",
            pivot: [5.0, -7.5, 5.0],
            rot: [0.0, 0.0, 0.0],
            boxes: &[],
            children: &[],
        },
        AcPartSpec {
            name: "larm",
            pivot: [5.0, -7.5, -5.0],
            rot: [0.0, 0.0, 0.0],
            boxes: &[],
            children: &[],
        },
        AcPartSpec {
            name: "rleg",
            pivot: [-5.0, -7.5, 5.0],
            rot: [0.0, 0.0, 0.0],
            boxes: &[],
            children: &[],
        },
        AcPartSpec {
            name: "rarm",
            pivot: [-5.0, -7.5, -5.0],
            rot: [0.0, 0.0, 0.0],
            boxes: &[],
            children: &[],
        },
    ],
}];

static MODEL_RADGILLMODEL_TEX: [f32; 2] = [64.0, 64.0];
static MODEL_RADGILLMODEL: &[AcPartSpec] = &[AcPartSpec {
    name: "body",
    pivot: [0.0, 19.0, 0.0],
    rot: [0.0, 0.0, 0.0],
    boxes: &[
        AcBox {
            u: 0.0,
            v: 0.0,
            pos: [-3.0, -4.0, -6.0],
            size: [6.0, 9.0, 11.0],
            inflate: 0.0,
            mirror: false,
        },
        AcBox {
            u: 38.0,
            v: 40.0,
            pos: [-1.5, -6.0, -5.0],
            size: [3.0, 3.0, 3.0],
            inflate: 0.0,
            mirror: false,
        },
        AcBox {
            u: 26.0,
            v: 40.0,
            pos: [1.75, -5.0, -5.99],
            size: [3.0, 3.0, 3.0],
            inflate: 0.0,
            mirror: false,
        },
        AcBox {
            u: 34.0,
            v: 17.0,
            pos: [-4.75, -5.0, -5.99],
            size: [3.0, 3.0, 3.0],
            inflate: 0.0,
            mirror: false,
        },
        AcBox {
            u: 23.0,
            v: 0.0,
            pos: [-3.0, -4.0, -11.0],
            size: [6.0, 4.0, 5.0],
            inflate: 0.0,
            mirror: false,
        },
    ],
    children: &[
        AcPartSpec {
            name: "tail",
            pivot: [0.0, -1.0, 4.5],
            rot: [0.0, 0.0, 0.0],
            boxes: &[AcBox {
                u: 18.0,
                v: 20.0,
                pos: [-2.0, -3.0, 0.5],
                size: [4.0, 6.0, 8.0],
                inflate: 0.0,
                mirror: false,
            }],
            children: &[
                AcPartSpec {
                    name: "dorsal2",
                    pivot: [0.0, -3.0, 3.0],
                    rot: [0.0, 0.0, 0.0],
                    boxes: &[AcBox {
                        u: 20.0,
                        v: 28.0,
                        pos: [0.0, -6.0, -0.5],
                        size: [0.0, 6.0, 6.0],
                        inflate: 0.0,
                        mirror: false,
                    }],
                    children: &[],
                },
                AcPartSpec {
                    name: "tailfin",
                    pivot: [0.0, 0.0, 8.5],
                    rot: [0.0, 0.0, 0.0],
                    boxes: &[AcBox {
                        u: 5.0,
                        v: 34.0,
                        pos: [0.0, -4.0, -4.0],
                        size: [0.0, 10.0, 14.0],
                        inflate: 0.0,
                        mirror: false,
                    }],
                    children: &[],
                },
            ],
        },
        AcPartSpec {
            name: "dorsal",
            pivot: [0.0, -4.0, -0.5],
            rot: [0.0, 0.0, 0.0],
            boxes: &[AcBox {
                u: 32.0,
                v: 28.0,
                pos: [0.0, -6.0, -0.5],
                size: [0.0, 6.0, 6.0],
                inflate: 0.0,
                mirror: false,
            }],
            children: &[],
        },
        AcPartSpec {
            name: "bottom_fin",
            pivot: [0.0, 4.0, 3.0],
            rot: [0.0, 0.0, 0.0],
            boxes: &[AcBox {
                u: 0.0,
                v: 22.0,
                pos: [0.0, -1.0, -1.0],
                size: [0.0, 6.0, 6.0],
                inflate: 0.0,
                mirror: false,
            }],
            children: &[],
        },
        AcPartSpec {
            name: "lfin",
            pivot: [3.0, 2.5, -1.0],
            rot: [0.0, -0.7854, 0.0],
            boxes: &[AcBox {
                u: 34.0,
                v: 9.0,
                pos: [0.0, -2.5, 0.0],
                size: [6.0, 8.0, 0.0],
                inflate: 0.0,
                mirror: false,
            }],
            children: &[],
        },
        AcPartSpec {
            name: "rfin",
            pivot: [-3.0, 2.5, -1.0],
            rot: [0.0, 0.7854, 0.0],
            boxes: &[AcBox {
                u: 34.0,
                v: 9.0,
                pos: [-6.0, -2.5, 0.0],
                size: [6.0, 8.0, 0.0],
                inflate: 0.0,
                mirror: true,
            }],
            children: &[],
        },
        AcPartSpec {
            name: "jaw",
            pivot: [0.0, 5.0, -6.0],
            rot: [0.0, 0.0, 0.0],
            boxes: &[AcBox {
                u: 0.0,
                v: 34.0,
                pos: [-3.5, -6.0, -5.0],
                size: [7.0, 6.0, 6.0],
                inflate: 0.0,
                mirror: false,
            }],
            children: &[],
        },
    ],
}];

static MODEL_RAYCATMODEL_TEX: [f32; 2] = [64.0, 64.0];
static MODEL_RAYCATMODEL: &[AcPartSpec] = &[AcPartSpec {
    name: "body",
    pivot: [0.0, 17.5, 0.0],
    rot: [0.0, 0.0, 0.0],
    boxes: &[
        AcBox {
            u: 28.0,
            v: 44.0,
            pos: [-2.5, -3.5, -7.0],
            size: [5.0, 7.0, 13.0],
            inflate: 0.25,
            mirror: false,
        },
        AcBox {
            u: 0.0,
            v: 34.0,
            pos: [-2.5, -3.5, -7.0],
            size: [5.0, 7.0, 13.0],
            inflate: 0.0,
            mirror: false,
        },
    ],
    children: &[
        AcPartSpec {
            name: "head",
            pivot: [0.0, -3.0, -7.0],
            rot: [0.0, 0.0, 0.0],
            boxes: &[
                AcBox {
                    u: 20.0,
                    v: 19.0,
                    pos: [-2.5, -1.5, -5.0],
                    size: [5.0, 5.0, 5.0],
                    inflate: 0.0,
                    mirror: false,
                },
                AcBox {
                    u: 40.0,
                    v: 20.0,
                    pos: [-2.5, -0.5, -5.0],
                    size: [5.0, 2.0, 2.0],
                    inflate: 0.0,
                    mirror: false,
                },
                AcBox {
                    u: 38.0,
                    v: 16.0,
                    pos: [0.0, -0.5, -5.0],
                    size: [0.0, 2.0, 2.0],
                    inflate: 0.0,
                    mirror: false,
                },
                AcBox {
                    u: 21.0,
                    v: 0.0,
                    pos: [-1.5, 1.5, -7.0],
                    size: [3.0, 3.0, 2.0],
                    inflate: 0.0,
                    mirror: false,
                },
                AcBox {
                    u: 42.0,
                    v: 16.0,
                    pos: [-0.5, 1.5, -7.0],
                    size: [1.0, 1.0, 2.0],
                    inflate: 0.0,
                    mirror: false,
                },
                AcBox {
                    u: 44.0,
                    v: 54.0,
                    pos: [-2.5, -1.5, -5.0],
                    size: [5.0, 5.0, 5.0],
                    inflate: 0.25,
                    mirror: false,
                },
                AcBox {
                    u: 44.0,
                    v: 54.0,
                    pos: [-2.75, -2.75, -1.75],
                    size: [1.0, 1.0, 2.0],
                    inflate: 0.0,
                    mirror: false,
                },
                AcBox {
                    u: 44.0,
                    v: 54.0,
                    pos: [1.75, -2.75, -1.75],
                    size: [1.0, 1.0, 2.0],
                    inflate: 0.0,
                    mirror: false,
                },
                AcBox {
                    u: 56.0,
                    v: 60.0,
                    pos: [-1.5, 1.5, -7.0],
                    size: [3.0, 3.0, 2.0],
                    inflate: 0.25,
                    mirror: false,
                },
            ],
            children: &[],
        },
        AcPartSpec {
            name: "rarm",
            pivot: [-2.0, -2.0, -5.0],
            rot: [0.0, 0.0, 0.0],
            boxes: &[
                AcBox {
                    u: 56.0,
                    v: 51.0,
                    pos: [-1.0, -2.5, -1.0],
                    size: [2.0, 11.0, 2.0],
                    inflate: 0.25,
                    mirror: true,
                },
                AcBox {
                    u: 0.0,
                    v: 34.0,
                    pos: [-1.0, -2.5, -1.0],
                    size: [2.0, 11.0, 2.0],
                    inflate: 0.0,
                    mirror: true,
                },
            ],
            children: &[],
        },
        AcPartSpec {
            name: "larm",
            pivot: [2.0, -2.0, -5.0],
            rot: [0.0, 0.0, 0.0],
            boxes: &[
                AcBox {
                    u: 56.0,
                    v: 51.0,
                    pos: [-1.0, -2.5, -1.0],
                    size: [2.0, 11.0, 2.0],
                    inflate: 0.25,
                    mirror: false,
                },
                AcBox {
                    u: 0.0,
                    v: 34.0,
                    pos: [-1.0, -2.5, -1.0],
                    size: [2.0, 11.0, 2.0],
                    inflate: 0.0,
                    mirror: false,
                },
            ],
            children: &[],
        },
        AcPartSpec {
            name: "rleg",
            pivot: [-1.5, 2.0, 5.0],
            rot: [0.0, 0.0, 0.0],
            boxes: &[
                AcBox {
                    u: 34.0,
                    v: 0.0,
                    pos: [-1.0, 0.5, -1.0],
                    size: [2.0, 4.0, 2.0],
                    inflate: 0.0,
                    mirror: true,
                },
                AcBox {
                    u: 56.0,
                    v: 58.0,
                    pos: [-1.0, 0.5, -1.0],
                    size: [2.0, 4.0, 2.0],
                    inflate: 0.25,
                    mirror: true,
                },
            ],
            children: &[],
        },
        AcPartSpec {
            name: "lleg",
            pivot: [1.5, 2.0, 5.0],
            rot: [0.0, 0.0, 0.0],
            boxes: &[
                AcBox {
                    u: 56.0,
                    v: 58.0,
                    pos: [-1.0, 0.5, -1.0],
                    size: [2.0, 4.0, 2.0],
                    inflate: 0.25,
                    mirror: false,
                },
                AcBox {
                    u: 34.0,
                    v: 0.0,
                    pos: [-1.0, 0.5, -1.0],
                    size: [2.0, 4.0, 2.0],
                    inflate: 0.0,
                    mirror: false,
                },
            ],
            children: &[],
        },
        AcPartSpec {
            name: "tail",
            pivot: [0.0, -2.5, 6.0],
            rot: [0.0, 0.0, 0.0],
            boxes: &[
                AcBox {
                    u: 48.0,
                    v: 55.0,
                    pos: [-1.0, -1.0, 0.0],
                    size: [2.0, 2.0, 8.0],
                    inflate: 0.0,
                    mirror: false,
                },
                AcBox {
                    u: 22.0,
                    v: 0.0,
                    pos: [0.0, -0.5, 0.0],
                    size: [0.0, 1.0, 8.0],
                    inflate: 0.0,
                    mirror: false,
                },
            ],
            children: &[AcPartSpec {
                name: "tail2",
                pivot: [0.0, 0.0, 8.0],
                rot: [0.0, 0.0, 0.0],
                boxes: &[
                    AcBox {
                        u: 48.0,
                        v: 55.0,
                        pos: [-1.0, -1.0, 0.0],
                        size: [2.0, 2.0, 8.0],
                        inflate: 0.0,
                        mirror: false,
                    },
                    AcBox {
                        u: 42.0,
                        v: 0.0,
                        pos: [0.0, -0.5, 0.0],
                        size: [0.0, 1.0, 8.0],
                        inflate: 0.0,
                        mirror: false,
                    },
                ],
                children: &[],
            }],
        },
    ],
}];

static MODEL_RELICHEIRUSMODEL_TEX: [f32; 2] = [256.0, 256.0];
static MODEL_RELICHEIRUSMODEL: &[AcPartSpec] = &[AcPartSpec {
    name: "body",
    pivot: [0.0, -15.0, 0.0],
    rot: [0.0, 0.0, 0.0],
    boxes: &[],
    children: &[
        AcPartSpec {
            name: "chest",
            pivot: [0.0, -10.5, 3.0],
            rot: [0.0, 0.0, 0.0],
            boxes: &[
                AcBox {
                    u: 34.0,
                    v: 98.0,
                    pos: [-15.0, 28.5, -28.0],
                    size: [30.0, 4.0, 28.0],
                    inflate: 0.0,
                    mirror: false,
                },
                AcBox {
                    u: 0.0,
                    v: 0.0,
                    pos: [-15.0, -8.5, -28.0],
                    size: [30.0, 37.0, 28.0],
                    inflate: 0.0,
                    mirror: false,
                },
                AcBox {
                    u: 0.0,
                    v: 96.0,
                    pos: [-13.5, -1.5, -2.0],
                    size: [27.0, 18.0, 11.0],
                    inflate: 0.0,
                    mirror: false,
                },
            ],
            children: &[
                AcPartSpec {
                    name: "chestFeathers",
                    pivot: [0.0, -8.5, -9.5],
                    rot: [0.0, 0.0, 0.0],
                    boxes: &[AcBox {
                        u: 0.0,
                        v: 113.0,
                        pos: [0.0, -6.0, -18.5],
                        size: [0.0, 14.0, 33.0],
                        inflate: 0.0,
                        mirror: false,
                    }],
                    children: &[],
                },
                AcPartSpec {
                    name: "larm",
                    pivot: [15.0, 20.5, -21.0],
                    rot: [0.0, 0.0, 0.0],
                    boxes: &[
                        AcBox {
                            u: 40.0,
                            v: 160.0,
                            pos: [-2.5, 4.0, 2.5],
                            size: [7.0, 21.0, 15.0],
                            inflate: 0.0,
                            mirror: false,
                        },
                        AcBox {
                            u: 84.0,
                            v: 170.0,
                            pos: [-2.0, 9.0, 3.0],
                            size: [6.0, 8.0, 14.0],
                            inflate: 0.0,
                            mirror: false,
                        },
                        AcBox {
                            u: 130.0,
                            v: 138.0,
                            pos: [-2.5, -4.0, -2.5],
                            size: [7.0, 8.0, 20.0],
                            inflate: 0.0,
                            mirror: false,
                        },
                    ],
                    children: &[
                        AcPartSpec {
                            name: "larmFeathers",
                            pivot: [2.5, 7.5, 17.5],
                            rot: [0.0, 0.0, 0.0],
                            boxes: &[AcBox {
                                u: 154.0,
                                v: 221.0,
                                pos: [0.0, -11.5, 0.0],
                                size: [0.0, 23.0, 6.0],
                                inflate: 0.0,
                                mirror: false,
                            }],
                            children: &[],
                        },
                        AcPartSpec {
                            name: "lhand",
                            pivot: [0.0, 17.5, 10.0],
                            rot: [0.0, 0.0, 0.0],
                            boxes: &[AcBox {
                                u: 84.0,
                                v: 170.0,
                                pos: [-2.0, -0.5, -7.0],
                                size: [6.0, 8.0, 14.0],
                                inflate: 0.0,
                                mirror: false,
                            }],
                            children: &[
                                AcPartSpec {
                                    name: "lhandClaw1",
                                    pivot: [3.0, 7.5, -5.0],
                                    rot: [0.0, 0.0, 0.0],
                                    boxes: &[
                                        AcBox {
                                            u: 151.0,
                                            v: 169.0,
                                            pos: [-12.0, -4.0, -2.0],
                                            size: [1.0, 4.0, 4.0],
                                            inflate: 0.0,
                                            mirror: false,
                                        },
                                        AcBox {
                                            u: 0.0,
                                            v: 88.0,
                                            pos: [-12.0, 0.0, -2.0],
                                            size: [13.0, 4.0, 4.0],
                                            inflate: 0.0,
                                            mirror: false,
                                        },
                                    ],
                                    children: &[],
                                },
                                AcPartSpec {
                                    name: "lhandClaw2",
                                    pivot: [1.0, 7.5, 0.0],
                                    rot: [0.0, 0.0, 0.0],
                                    boxes: &[
                                        AcBox {
                                            u: 151.0,
                                            v: 169.0,
                                            pos: [-10.0, -4.0, -2.0],
                                            size: [1.0, 4.0, 4.0],
                                            inflate: 0.0,
                                            mirror: false,
                                        },
                                        AcBox {
                                            u: 0.0,
                                            v: 88.0,
                                            pos: [-10.0, 0.0, -2.0],
                                            size: [13.0, 4.0, 4.0],
                                            inflate: 0.0,
                                            mirror: false,
                                        },
                                    ],
                                    children: &[],
                                },
                                AcPartSpec {
                                    name: "lhandClaw3",
                                    pivot: [1.0, 7.5, 5.0],
                                    rot: [0.0, 0.0, 0.0],
                                    boxes: &[
                                        AcBox {
                                            u: 151.0,
                                            v: 169.0,
                                            pos: [-10.0, -4.0, -2.0],
                                            size: [1.0, 4.0, 4.0],
                                            inflate: 0.0,
                                            mirror: false,
                                        },
                                        AcBox {
                                            u: 0.0,
                                            v: 88.0,
                                            pos: [-10.0, 0.0, -2.0],
                                            size: [13.0, 4.0, 4.0],
                                            inflate: 0.0,
                                            mirror: false,
                                        },
                                    ],
                                    children: &[],
                                },
                            ],
                        },
                    ],
                },
                AcPartSpec {
                    name: "rarm",
                    pivot: [-15.0, 20.5, -21.5],
                    rot: [0.0, 0.0, 0.0],
                    boxes: &[
                        AcBox {
                            u: 84.0,
                            v: 170.0,
                            pos: [-4.0, 9.0, 3.5],
                            size: [6.0, 8.0, 14.0],
                            inflate: 0.0,
                            mirror: true,
                        },
                        AcBox {
                            u: 40.0,
                            v: 160.0,
                            pos: [-4.5, 4.0, 3.0],
                            size: [7.0, 21.0, 15.0],
                            inflate: 0.0,
                            mirror: true,
                        },
                        AcBox {
                            u: 130.0,
                            v: 138.0,
                            pos: [-4.5, -4.0, -2.0],
                            size: [7.0, 8.0, 20.0],
                            inflate: 0.0,
                            mirror: true,
                        },
                    ],
                    children: &[
                        AcPartSpec {
                            name: "rarmFeathers",
                            pivot: [-2.5, 7.5, 18.0],
                            rot: [0.0, 0.0, 0.0],
                            boxes: &[AcBox {
                                u: 154.0,
                                v: 221.0,
                                pos: [0.0, -11.5, 0.0],
                                size: [0.0, 23.0, 6.0],
                                inflate: 0.0,
                                mirror: true,
                            }],
                            children: &[],
                        },
                        AcPartSpec {
                            name: "rhand",
                            pivot: [0.0, 17.5, 10.5],
                            rot: [0.0, 0.0, 0.0],
                            boxes: &[AcBox {
                                u: 84.0,
                                v: 170.0,
                                pos: [-4.0, -0.5, -7.0],
                                size: [6.0, 8.0, 14.0],
                                inflate: 0.0,
                                mirror: true,
                            }],
                            children: &[
                                AcPartSpec {
                                    name: "rhandClaw1",
                                    pivot: [-3.0, 7.5, -5.0],
                                    rot: [0.0, 0.0, 0.0],
                                    boxes: &[
                                        AcBox {
                                            u: 151.0,
                                            v: 169.0,
                                            pos: [11.0, -4.0, -2.0],
                                            size: [1.0, 4.0, 4.0],
                                            inflate: 0.0,
                                            mirror: true,
                                        },
                                        AcBox {
                                            u: 0.0,
                                            v: 88.0,
                                            pos: [-1.0, 0.0, -2.0],
                                            size: [13.0, 4.0, 4.0],
                                            inflate: 0.0,
                                            mirror: true,
                                        },
                                    ],
                                    children: &[],
                                },
                                AcPartSpec {
                                    name: "rhandClaw2",
                                    pivot: [-1.0, 7.5, 0.0],
                                    rot: [0.0, 0.0, 0.0],
                                    boxes: &[
                                        AcBox {
                                            u: 151.0,
                                            v: 169.0,
                                            pos: [9.0, -4.0, -2.0],
                                            size: [1.0, 4.0, 4.0],
                                            inflate: 0.0,
                                            mirror: true,
                                        },
                                        AcBox {
                                            u: 0.0,
                                            v: 88.0,
                                            pos: [-3.0, 0.0, -2.0],
                                            size: [13.0, 4.0, 4.0],
                                            inflate: 0.0,
                                            mirror: true,
                                        },
                                    ],
                                    children: &[],
                                },
                                AcPartSpec {
                                    name: "rhandClaw3",
                                    pivot: [-1.0, 7.5, 5.0],
                                    rot: [0.0, 0.0, 0.0],
                                    boxes: &[
                                        AcBox {
                                            u: 151.0,
                                            v: 169.0,
                                            pos: [9.0, -4.0, -2.0],
                                            size: [1.0, 4.0, 4.0],
                                            inflate: 0.0,
                                            mirror: true,
                                        },
                                        AcBox {
                                            u: 0.0,
                                            v: 88.0,
                                            pos: [-3.0, 0.0, -2.0],
                                            size: [13.0, 4.0, 4.0],
                                            inflate: 0.0,
                                            mirror: true,
                                        },
                                    ],
                                    children: &[],
                                },
                            ],
                        },
                    ],
                },
                AcPartSpec {
                    name: "neck",
                    pivot: [0.0, 4.5, -23.0],
                    rot: [0.0, 0.0, 0.0],
                    boxes: &[
                        AcBox {
                            u: 116.0,
                            v: 0.0,
                            pos: [-8.0, -28.0, -11.0],
                            size: [16.0, 30.0, 16.0],
                            inflate: 0.0,
                            mirror: false,
                        },
                        AcBox {
                            u: 66.0,
                            v: 138.0,
                            pos: [-8.0, 2.0, -11.0],
                            size: [16.0, 6.0, 16.0],
                            inflate: 0.0,
                            mirror: false,
                        },
                    ],
                    children: &[
                        AcPartSpec {
                            name: "neckFeathers",
                            pivot: [0.0, -28.0, -7.5],
                            rot: [0.0, 0.0, 0.0],
                            boxes: &[AcBox {
                                u: 0.0,
                                v: 49.0,
                                pos: [0.0, -3.0, -9.5],
                                size: [0.0, 22.0, 17.0],
                                inflate: 0.0,
                                mirror: false,
                            }],
                            children: &[],
                        },
                        AcPartSpec {
                            name: "head",
                            pivot: [0.0, -25.0, -1.0],
                            rot: [0.0, 0.0, 0.0],
                            boxes: &[
                                AcBox {
                                    u: 0.0,
                                    v: 160.0,
                                    pos: [-5.0, -27.0, -5.0],
                                    size: [10.0, 31.0, 10.0],
                                    inflate: 0.0,
                                    mirror: false,
                                },
                                AcBox {
                                    u: 168.0,
                                    v: 46.0,
                                    pos: [-3.0, -27.0, -12.0],
                                    size: [6.0, 2.0, 7.0],
                                    inflate: 0.0,
                                    mirror: false,
                                },
                                AcBox {
                                    u: 168.0,
                                    v: 56.0,
                                    pos: [-4.5, -27.0, -17.0],
                                    size: [9.0, 4.0, 5.0],
                                    inflate: 0.0,
                                    mirror: false,
                                },
                            ],
                            children: &[AcPartSpec {
                                name: "jaw",
                                pivot: [0.0, -25.0, -5.0],
                                rot: [0.0, 0.0, 0.0],
                                boxes: &[
                                    AcBox {
                                        u: 88.0,
                                        v: 14.0,
                                        pos: [-3.5, 0.0, -7.0],
                                        size: [7.0, 4.0, 7.0],
                                        inflate: 0.0,
                                        mirror: false,
                                    },
                                    AcBox {
                                        u: 0.0,
                                        v: 19.0,
                                        pos: [-4.5, 2.0, -12.0],
                                        size: [9.0, 2.0, 5.0],
                                        inflate: 0.0,
                                        mirror: false,
                                    },
                                ],
                                children: &[
                                    AcPartSpec {
                                        name: "lwattle",
                                        pivot: [3.0, 4.0, -1.0],
                                        rot: [0.0, 0.0, 0.0],
                                        boxes: &[AcBox {
                                            u: 30.0,
                                            v: 164.0,
                                            pos: [-0.5, 0.0, -1.0],
                                            size: [1.0, 4.0, 2.0],
                                            inflate: 0.0,
                                            mirror: false,
                                        }],
                                        children: &[],
                                    },
                                    AcPartSpec {
                                        name: "rwattle",
                                        pivot: [-3.0, 4.0, -1.0],
                                        rot: [0.0, 0.0, 0.0],
                                        boxes: &[AcBox {
                                            u: 30.0,
                                            v: 164.0,
                                            pos: [-0.5, 0.0, -1.0],
                                            size: [1.0, 4.0, 2.0],
                                            inflate: 0.0,
                                            mirror: false,
                                        }],
                                        children: &[],
                                    },
                                ],
                            }],
                        },
                    ],
                },
            ],
        },
        AcPartSpec {
            name: "hips",
            pivot: [0.0, -10.5, 3.0],
            rot: [0.0, 0.0, 0.0],
            boxes: &[AcBox {
                u: 97.0,
                v: 46.0,
                pos: [-13.0, -0.75, -5.0],
                size: [26.0, 29.0, 19.0],
                inflate: 0.0,
                mirror: false,
            }],
            children: &[
                AcPartSpec {
                    name: "lleg",
                    pivot: [12.0, 23.5, 9.5],
                    rot: [0.0, 0.0, 0.0],
                    boxes: &[AcBox {
                        u: 124.0,
                        v: 166.0,
                        pos: [-4.0, -3.0, -7.5],
                        size: [8.0, 18.0, 11.0],
                        inflate: 0.0,
                        mirror: false,
                    }],
                    children: &[AcPartSpec {
                        name: "lleg2",
                        pivot: [-0.5, 13.0, 1.0],
                        rot: [0.0, 0.0, 0.0],
                        boxes: &[AcBox {
                            u: 0.0,
                            v: 0.0,
                            pos: [-2.5, -2.0, -2.5],
                            size: [5.0, 12.0, 7.0],
                            inflate: 0.0,
                            mirror: false,
                        }],
                        children: &[AcPartSpec {
                            name: "lfoot",
                            pivot: [0.0, 9.5, 1.0],
                            rot: [0.0, 0.0, 0.0],
                            boxes: &[AcBox {
                                u: 88.0,
                                v: 0.0,
                                pos: [-3.5, 0.5, -7.5],
                                size: [7.0, 3.0, 11.0],
                                inflate: 0.0,
                                mirror: false,
                            }],
                            children: &[
                                AcPartSpec {
                                    name: "claw1",
                                    pivot: [-2.5, 0.5, -7.5],
                                    rot: [0.0, 0.0, 0.0],
                                    boxes: &[AcBox {
                                        u: 88.0,
                                        v: 0.0,
                                        pos: [-1.0, 0.0, -3.0],
                                        size: [2.0, 3.0, 3.0],
                                        inflate: 0.0,
                                        mirror: false,
                                    }],
                                    children: &[],
                                },
                                AcPartSpec {
                                    name: "claw2",
                                    pivot: [0.0, 0.5, -7.5],
                                    rot: [0.0, 0.0, 0.0],
                                    boxes: &[AcBox {
                                        u: 88.0,
                                        v: 0.0,
                                        pos: [-1.0, 0.0, -3.0],
                                        size: [2.0, 3.0, 3.0],
                                        inflate: 0.0,
                                        mirror: false,
                                    }],
                                    children: &[],
                                },
                                AcPartSpec {
                                    name: "claw3",
                                    pivot: [2.5, 0.5, -7.5],
                                    rot: [0.0, 0.0, 0.0],
                                    boxes: &[AcBox {
                                        u: 88.0,
                                        v: 0.0,
                                        pos: [-1.0, 0.0, -3.0],
                                        size: [2.0, 3.0, 3.0],
                                        inflate: 0.0,
                                        mirror: false,
                                    }],
                                    children: &[],
                                },
                            ],
                        }],
                    }],
                },
                AcPartSpec {
                    name: "rleg",
                    pivot: [-12.0, 23.5, 9.5],
                    rot: [0.0, 0.0, 0.0],
                    boxes: &[AcBox {
                        u: 124.0,
                        v: 166.0,
                        pos: [-4.0, -3.0, -7.5],
                        size: [8.0, 18.0, 11.0],
                        inflate: 0.0,
                        mirror: true,
                    }],
                    children: &[AcPartSpec {
                        name: "rleg2",
                        pivot: [0.5, 13.0, 1.0],
                        rot: [0.0, 0.0, 0.0],
                        boxes: &[AcBox {
                            u: 0.0,
                            v: 0.0,
                            pos: [-2.5, -2.0, -2.5],
                            size: [5.0, 12.0, 7.0],
                            inflate: 0.0,
                            mirror: true,
                        }],
                        children: &[AcPartSpec {
                            name: "rfoot",
                            pivot: [0.0, 9.5, 1.0],
                            rot: [0.0, 0.0, 0.0],
                            boxes: &[AcBox {
                                u: 88.0,
                                v: 0.0,
                                pos: [-3.5, 0.5, -7.5],
                                size: [7.0, 3.0, 11.0],
                                inflate: 0.0,
                                mirror: true,
                            }],
                            children: &[
                                AcPartSpec {
                                    name: "rclaw1",
                                    pivot: [2.5, 0.5, -7.5],
                                    rot: [0.0, 0.0, 0.0],
                                    boxes: &[AcBox {
                                        u: 88.0,
                                        v: 0.0,
                                        pos: [-1.0, 0.0, -3.0],
                                        size: [2.0, 3.0, 3.0],
                                        inflate: 0.0,
                                        mirror: true,
                                    }],
                                    children: &[],
                                },
                                AcPartSpec {
                                    name: "rclaw2",
                                    pivot: [0.0, 0.5, -7.5],
                                    rot: [0.0, 0.0, 0.0],
                                    boxes: &[AcBox {
                                        u: 88.0,
                                        v: 0.0,
                                        pos: [-1.0, 0.0, -3.0],
                                        size: [2.0, 3.0, 3.0],
                                        inflate: 0.0,
                                        mirror: true,
                                    }],
                                    children: &[],
                                },
                                AcPartSpec {
                                    name: "rclaw3",
                                    pivot: [-2.5, 0.5, -7.5],
                                    rot: [0.0, 0.0, 0.0],
                                    boxes: &[AcBox {
                                        u: 88.0,
                                        v: 0.0,
                                        pos: [-1.0, 0.0, -3.0],
                                        size: [2.0, 3.0, 3.0],
                                        inflate: 0.0,
                                        mirror: true,
                                    }],
                                    children: &[],
                                },
                            ],
                        }],
                    }],
                },
                AcPartSpec {
                    name: "tail",
                    pivot: [0.0, 10.5, 13.0],
                    rot: [0.0, 0.0, 0.0],
                    boxes: &[AcBox {
                        u: 165.0,
                        v: 100.0,
                        pos: [-8.0, -5.0, -2.0],
                        size: [16.0, 16.0, 22.0],
                        inflate: 0.0,
                        mirror: false,
                    }],
                    children: &[AcPartSpec {
                        name: "tail2",
                        pivot: [0.0, 1.0, 19.5],
                        rot: [0.0, 0.0, 0.0],
                        boxes: &[AcBox {
                            u: 88.0,
                            v: 225.0,
                            pos: [-4.0, -2.0, -2.5],
                            size: [8.0, 8.0, 23.0],
                            inflate: 0.0,
                            mirror: false,
                        }],
                        children: &[AcPartSpec {
                            name: "tailFeathers",
                            pivot: [0.0, 1.0, 17.5],
                            rot: [0.0, 0.0, 0.0],
                            boxes: &[AcBox {
                                u: 127.0,
                                v: 167.0,
                                pos: [-12.0, 0.0, -14.0],
                                size: [24.0, 18.0, 38.0],
                                inflate: 0.0,
                                mirror: false,
                            }],
                            children: &[],
                        }],
                    }],
                },
            ],
        },
    ],
}];

static MODEL_SEAPIGMODEL_TEX: [f32; 2] = [48.0, 48.0];
static MODEL_SEAPIGMODEL: &[AcPartSpec] = &[AcPartSpec {
    name: "body",
    pivot: [0.0, 20.0, 0.5],
    rot: [0.0, 0.0, 0.0],
    boxes: &[
        AcBox {
            u: 0.0,
            v: 0.0,
            pos: [-2.5, -3.0, -4.5],
            size: [5.0, 6.0, 9.0],
            inflate: 0.0,
            mirror: false,
        },
        AcBox {
            u: 0.0,
            v: 29.0,
            pos: [-2.5, -2.0, -4.5],
            size: [5.0, 3.0, 9.0],
            inflate: -0.25,
            mirror: false,
        },
    ],
    children: &[
        AcPartSpec {
            name: "rleg1",
            pivot: [-2.0, 2.75, -3.5],
            rot: [0.0, 0.0, 0.0],
            boxes: &[AcBox {
                u: 0.0,
                v: 0.0,
                pos: [-0.5, 0.25, -0.5],
                size: [1.0, 1.0, 1.0],
                inflate: 0.0,
                mirror: false,
            }],
            children: &[],
        },
        AcPartSpec {
            name: "rleg2",
            pivot: [-2.0, 2.75, -1.0],
            rot: [0.0, 0.0, 0.0],
            boxes: &[AcBox {
                u: 0.0,
                v: 0.0,
                pos: [-0.5, 0.25, -0.5],
                size: [1.0, 1.0, 1.0],
                inflate: 0.0,
                mirror: false,
            }],
            children: &[],
        },
        AcPartSpec {
            name: "rleg3",
            pivot: [-2.0, 2.75, 1.5],
            rot: [0.0, 0.0, 0.0],
            boxes: &[AcBox {
                u: 0.0,
                v: 0.0,
                pos: [-0.5, 0.25, -0.5],
                size: [1.0, 1.0, 1.0],
                inflate: 0.0,
                mirror: false,
            }],
            children: &[],
        },
        AcPartSpec {
            name: "rleg4",
            pivot: [-2.0, 2.75, 4.0],
            rot: [0.0, 0.0, 0.0],
            boxes: &[AcBox {
                u: 0.0,
                v: 0.0,
                pos: [-0.5, 0.25, -0.5],
                size: [1.0, 1.0, 1.0],
                inflate: 0.0,
                mirror: false,
            }],
            children: &[],
        },
        AcPartSpec {
            name: "lleg1",
            pivot: [2.0, 2.75, -3.5],
            rot: [0.0, 0.0, 0.0],
            boxes: &[AcBox {
                u: 0.0,
                v: 0.0,
                pos: [-0.5, 0.25, -0.5],
                size: [1.0, 1.0, 1.0],
                inflate: 0.0,
                mirror: true,
            }],
            children: &[],
        },
        AcPartSpec {
            name: "lleg2",
            pivot: [2.0, 2.75, -1.0],
            rot: [0.0, 0.0, 0.0],
            boxes: &[AcBox {
                u: 0.0,
                v: 0.0,
                pos: [-0.5, 0.25, -0.5],
                size: [1.0, 1.0, 1.0],
                inflate: 0.0,
                mirror: true,
            }],
            children: &[],
        },
        AcPartSpec {
            name: "lleg3",
            pivot: [2.0, 2.75, 1.5],
            rot: [0.0, 0.0, 0.0],
            boxes: &[AcBox {
                u: 0.0,
                v: 0.0,
                pos: [-0.5, 0.25, -0.5],
                size: [1.0, 1.0, 1.0],
                inflate: 0.0,
                mirror: true,
            }],
            children: &[],
        },
        AcPartSpec {
            name: "lleg4",
            pivot: [2.0, 2.75, 4.0],
            rot: [0.0, 0.0, 0.0],
            boxes: &[AcBox {
                u: 0.0,
                v: 0.0,
                pos: [-0.5, 0.25, -0.5],
                size: [1.0, 1.0, 1.0],
                inflate: 0.0,
                mirror: true,
            }],
            children: &[],
        },
        AcPartSpec {
            name: "head",
            pivot: [0.0, -0.5, -4.5],
            rot: [0.0, 0.0, 0.0],
            boxes: &[
                AcBox {
                    u: 16.0,
                    v: 6.0,
                    pos: [-2.0, 3.0, -2.0],
                    size: [4.0, 0.0, 3.0],
                    inflate: 0.0,
                    mirror: false,
                },
                AcBox {
                    u: 0.0,
                    v: 15.0,
                    pos: [-2.0, 0.0, -2.0],
                    size: [4.0, 4.0, 3.0],
                    inflate: 0.0,
                    mirror: false,
                },
            ],
            children: &[],
        },
        AcPartSpec {
            name: "lfrontAntennae",
            pivot: [1.75, -2.5, -4.5],
            rot: [0.0, 0.0, 0.0],
            boxes: &[],
            children: &[AcPartSpec {
                name: "cube_r1",
                pivot: [0.0, 0.0, 0.0],
                rot: [0.3927, -0.3927, 0.0],
                boxes: &[AcBox {
                    u: 0.0,
                    v: 14.0,
                    pos: [0.0, -6.5, -8.0],
                    size: [0.0, 7.0, 8.0],
                    inflate: 0.0,
                    mirror: false,
                }],
                children: &[],
            }],
        },
        AcPartSpec {
            name: "rfrontAntennae",
            pivot: [-1.75, -2.5, -4.5],
            rot: [0.0, 0.0, 0.0],
            boxes: &[],
            children: &[AcPartSpec {
                name: "cube_r2",
                pivot: [0.0, 0.0, 0.0],
                rot: [0.3927, 0.3927, 0.0],
                boxes: &[AcBox {
                    u: 0.0,
                    v: 14.0,
                    pos: [0.0, -6.5, -8.0],
                    size: [0.0, 7.0, 8.0],
                    inflate: 0.0,
                    mirror: true,
                }],
                children: &[],
            }],
        },
        AcPartSpec {
            name: "lbackAntennae",
            pivot: [2.0, -3.0, 2.0],
            rot: [0.0, 0.0, 0.0],
            boxes: &[],
            children: &[AcPartSpec {
                name: "cube_r3",
                pivot: [0.0, 0.0, 0.0],
                rot: [-0.3927, 0.0, 0.7854],
                boxes: &[AcBox {
                    u: 20.0,
                    v: 9.0,
                    pos: [0.0, -10.0, -0.5],
                    size: [0.0, 11.0, 6.0],
                    inflate: 0.0,
                    mirror: false,
                }],
                children: &[],
            }],
        },
        AcPartSpec {
            name: "rbackAntennae",
            pivot: [-2.0, -3.0, 2.0],
            rot: [0.0, 0.0, 0.0],
            boxes: &[],
            children: &[AcPartSpec {
                name: "cube_r4",
                pivot: [0.0, 0.0, 0.0],
                rot: [-0.3927, 0.0, -0.7854],
                boxes: &[AcBox {
                    u: 20.0,
                    v: 9.0,
                    pos: [0.0, -10.0, -0.5],
                    size: [0.0, 11.0, 6.0],
                    inflate: 0.0,
                    mirror: true,
                }],
                children: &[],
            }],
        },
    ],
}];

static MODEL_SUBMARINEMODEL_TEX: [f32; 2] = [512.0, 512.0];
static MODEL_SUBMARINEMODEL: &[AcPartSpec] = &[AcPartSpec {
    name: "hull",
    pivot: [0.0, -10.0, 0.0],
    rot: [0.0, 0.0, 0.0],
    boxes: &[
        AcBox {
            u: 103.0,
            v: 0.0,
            pos: [-8.0, -26.0, 7.0],
            size: [16.0, 6.0, 16.0],
            inflate: 0.0,
            mirror: false,
        },
        AcBox {
            u: 0.0,
            v: 66.0,
            pos: [-20.0, -22.0, -7.0],
            size: [40.0, 46.0, 32.0],
            inflate: 0.0,
            mirror: false,
        },
        AcBox {
            u: 152.0,
            v: 161.0,
            pos: [13.0, 8.0, -30.0],
            size: [7.0, 16.0, 23.0],
            inflate: 0.0,
            mirror: false,
        },
        AcBox {
            u: 92.0,
            v: 161.0,
            pos: [-20.0, 8.0, -30.0],
            size: [7.0, 16.0, 23.0],
            inflate: 0.0,
            mirror: false,
        },
        AcBox {
            u: 154.0,
            v: 0.0,
            pos: [-18.0, -20.0, -35.0],
            size: [36.0, 28.0, 28.0],
            inflate: 0.0,
            mirror: false,
        },
        AcBox {
            u: 112.0,
            v: 66.0,
            pos: [-20.0, 8.0, -37.0],
            size: [40.0, 16.0, 7.0],
            inflate: 0.0,
            mirror: false,
        },
        AcBox {
            u: 251.0,
            v: 189.0,
            pos: [-6.0, 8.0, -30.0],
            size: [12.0, 16.0, 6.0],
            inflate: 0.0,
            mirror: false,
        },
        AcBox {
            u: 0.0,
            v: 0.0,
            pos: [-13.0, 15.0, -30.0],
            size: [26.0, 15.0, 51.0],
            inflate: 0.0,
            mirror: false,
        },
    ],
    children: &[
        AcPartSpec {
            name: "rarm",
            pivot: [22.5, 25.5, -7.5],
            rot: [0.0, 0.0, 0.0],
            boxes: &[AcBox {
                u: 255.0,
                v: 91.0,
                pos: [-9.5, -9.5, -43.5],
                size: [19.0, 19.0, 51.0],
                inflate: 0.0,
                mirror: false,
            }],
            children: &[AcPartSpec {
                name: "leftpropeller",
                pivot: [0.0, 0.0, -43.5],
                rot: [0.0, 0.0, 0.0],
                boxes: &[
                    AcBox {
                        u: 189.0,
                        v: 165.0,
                        pos: [-9.5, -9.5, -3.0],
                        size: [19.0, 19.0, 0.0],
                        inflate: 0.0,
                        mirror: false,
                    },
                    AcBox {
                        u: 103.0,
                        v: 22.0,
                        pos: [-2.5, -2.5, -6.0],
                        size: [5.0, 5.0, 6.0],
                        inflate: 0.0,
                        mirror: false,
                    },
                ],
                children: &[],
            }],
        },
        AcPartSpec {
            name: "larm",
            pivot: [-22.5, 25.5, -25.5],
            rot: [0.0, 0.0, 0.0],
            boxes: &[AcBox {
                u: 255.0,
                v: 91.0,
                pos: [-9.5, -9.5, -25.5],
                size: [19.0, 19.0, 51.0],
                inflate: 0.0,
                mirror: true,
            }],
            children: &[AcPartSpec {
                name: "rightpropeller",
                pivot: [0.0, 0.0, -25.5],
                rot: [0.0, 0.0, 0.0],
                boxes: &[
                    AcBox {
                        u: 189.0,
                        v: 165.0,
                        pos: [-9.5, -9.5, -3.0],
                        size: [19.0, 19.0, 0.0],
                        inflate: 0.0,
                        mirror: false,
                    },
                    AcBox {
                        u: 103.0,
                        v: 22.0,
                        pos: [-2.5, -2.5, -6.0],
                        size: [5.0, 5.0, 6.0],
                        inflate: 0.0,
                        mirror: false,
                    },
                ],
                children: &[],
            }],
        },
        AcPartSpec {
            name: "llever",
            pivot: [-7.0, 15.25, -16.0],
            rot: [0.0, 0.0, 0.0],
            boxes: &[AcBox {
                u: 265.0,
                v: 72.0,
                pos: [-1.0, -11.25, -1.0],
                size: [2.0, 16.0, 2.0],
                inflate: 0.0,
                mirror: true,
            }],
            children: &[],
        },
        AcPartSpec {
            name: "rlever",
            pivot: [7.0, 15.0, -16.0],
            rot: [0.0, 0.0, 0.0],
            boxes: &[AcBox {
                u: 265.0,
                v: 72.0,
                pos: [-1.0, -11.0, -1.0],
                size: [2.0, 16.0, 2.0],
                inflate: 0.0,
                mirror: true,
            }],
            children: &[],
        },
        AcPartSpec {
            name: "watermask",
            pivot: [0.0, 5.0, 0.0],
            rot: [0.0, 0.0, 0.0],
            boxes: &[AcBox {
                u: 0.0,
                v: 214.0,
                pos: [-18.0, 0.0, -35.0],
                size: [36.0, 52.0, 28.0],
                inflate: 0.0,
                mirror: false,
            }],
            children: &[],
        },
        AcPartSpec {
            name: "motor",
            pivot: [0.0, 1.0, 25.0],
            rot: [0.0, 0.0, 0.0],
            boxes: &[
                AcBox {
                    u: 0.0,
                    v: 0.0,
                    pos: [-9.0, -8.0, 0.0],
                    size: [18.0, 18.0, 7.0],
                    inflate: 0.0,
                    mirror: false,
                },
                AcBox {
                    u: 153.0,
                    v: 211.0,
                    pos: [-14.0, -13.0, 7.0],
                    size: [28.0, 28.0, 18.0],
                    inflate: 0.0,
                    mirror: false,
                },
            ],
            children: &[AcPartSpec {
                name: "backpropeller",
                pivot: [0.0, 1.0, 7.0],
                rot: [0.0, 0.0, 0.0],
                boxes: &[
                    AcBox {
                        u: 0.0,
                        v: 25.0,
                        pos: [-4.0, -4.0, 0.0],
                        size: [8.0, 8.0, 12.0],
                        inflate: 0.0,
                        mirror: false,
                    },
                    AcBox {
                        u: 0.0,
                        v: 188.0,
                        pos: [-13.0, -13.0, 9.0],
                        size: [26.0, 26.0, 0.0],
                        inflate: 0.0,
                        mirror: false,
                    },
                ],
                children: &[],
            }],
        },
        AcPartSpec {
            name: "periscope",
            pivot: [0.0, -22.0, 3.0],
            rot: [0.0, 0.0, 0.0],
            boxes: &[
                AcBox {
                    u: 0.0,
                    v: 66.0,
                    pos: [-3.0, -20.0, -3.0],
                    size: [6.0, 20.0, 6.0],
                    inflate: 0.0,
                    mirror: false,
                },
                AcBox {
                    u: 199.0,
                    v: 59.0,
                    pos: [-3.0, -20.0, -10.0],
                    size: [6.0, 6.0, 7.0],
                    inflate: 0.25,
                    mirror: false,
                },
                AcBox {
                    u: 103.0,
                    v: 35.0,
                    pos: [-3.0, -20.0, -10.0],
                    size: [6.0, 6.0, 7.0],
                    inflate: 0.0,
                    mirror: false,
                },
            ],
            children: &[],
        },
        AcPartSpec {
            name: "seat",
            pivot: [0.0, 13.5, -11.0],
            rot: [0.0, 0.0, 0.0],
            boxes: &[AcBox {
                u: 165.0,
                v: 93.0,
                pos: [-4.0, -1.5, -4.0],
                size: [8.0, 3.0, 8.0],
                inflate: 0.0,
                mirror: false,
            }],
            children: &[],
        },
    ],
}];

static MODEL_SUBTERRANODONMODEL_TEX: [f32; 2] = [256.0, 256.0];
static MODEL_SUBTERRANODONMODEL: &[AcPartSpec] = &[AcPartSpec {
    name: "body",
    pivot: [0.0, 19.0, -1.0],
    rot: [0.0, 0.0, 0.0],
    boxes: &[AcBox {
        u: 0.0,
        v: 46.0,
        pos: [-5.0, -5.0, -7.0],
        size: [10.0, 10.0, 14.0],
        inflate: 0.0,
        mirror: false,
    }],
    children: &[
        AcPartSpec {
            name: "neck",
            pivot: [0.0, -4.0, -6.5],
            rot: [0.0, 0.0, 0.0],
            boxes: &[AcBox {
                u: 74.0,
                v: 27.0,
                pos: [-2.0, -1.0, -8.5],
                size: [4.0, 5.0, 8.0],
                inflate: 0.0,
                mirror: false,
            }],
            children: &[AcPartSpec {
                name: "head",
                pivot: [0.0, 1.0, -5.5],
                rot: [0.0, 0.0, 0.0],
                boxes: &[
                    AcBox {
                        u: 48.0,
                        v: 46.0,
                        pos: [0.0, -15.0, -13.0],
                        size: [0.0, 12.0, 19.0],
                        inflate: 0.0,
                        mirror: false,
                    },
                    AcBox {
                        u: 0.0,
                        v: 79.0,
                        pos: [-3.0, -6.0, -8.0],
                        size: [6.0, 7.0, 9.0],
                        inflate: 0.0,
                        mirror: false,
                    },
                    AcBox {
                        u: 74.0,
                        v: 10.0,
                        pos: [-1.0, -3.0, -22.0],
                        size: [2.0, 3.0, 14.0],
                        inflate: 0.0,
                        mirror: false,
                    },
                    AcBox {
                        u: 51.0,
                        v: 78.0,
                        pos: [-2.0, -7.0, -32.0],
                        size: [4.0, 9.0, 10.0],
                        inflate: 0.0,
                        mirror: false,
                    },
                ],
                children: &[AcPartSpec {
                    name: "jaw",
                    pivot: [0.0, -1.0, -8.0],
                    rot: [0.0, 0.0, 0.0],
                    boxes: &[
                        AcBox {
                            u: 0.0,
                            v: 0.0,
                            pos: [-1.5, -3.0, -23.5],
                            size: [3.0, 8.0, 9.0],
                            inflate: 0.0,
                            mirror: false,
                        },
                        AcBox {
                            u: 71.0,
                            v: 62.0,
                            pos: [-0.5, -1.0, -15.0],
                            size: [1.0, 3.0, 15.0],
                            inflate: 0.0,
                            mirror: false,
                        },
                    ],
                    children: &[],
                }],
            }],
        },
        AcPartSpec {
            name: "lwing",
            pivot: [4.5, -3.0, -5.0],
            rot: [0.0, 0.0, 0.0],
            boxes: &[
                AcBox {
                    u: 12.0,
                    v: 36.0,
                    pos: [0.5, 0.5, 2.0],
                    size: [26.0, 0.0, 10.0],
                    inflate: 0.0,
                    mirror: false,
                },
                AcBox {
                    u: 72.0,
                    v: 42.0,
                    pos: [0.5, -1.0, -2.0],
                    size: [26.0, 3.0, 4.0],
                    inflate: 0.0,
                    mirror: false,
                },
            ],
            children: &[
                AcPartSpec {
                    name: "lhand",
                    pivot: [25.0, 0.5, -2.0],
                    rot: [0.0, 0.0, 0.0],
                    boxes: &[AcBox {
                        u: 30.0,
                        v: 87.0,
                        pos: [-1.5, 0.0, -4.0],
                        size: [3.0, 3.0, 4.0],
                        inflate: 0.0,
                        mirror: false,
                    }],
                    children: &[],
                },
                AcPartSpec {
                    name: "lwingTip",
                    pivot: [26.5, 0.5, -1.0],
                    rot: [0.0, 0.0, 0.0],
                    boxes: &[
                        AcBox {
                            u: 0.0,
                            v: 0.0,
                            pos: [0.0, 0.0, 1.0],
                            size: [26.0, 0.0, 24.0],
                            inflate: 0.0,
                            mirror: false,
                        },
                        AcBox {
                            u: 72.0,
                            v: 49.0,
                            pos: [0.0, -1.0, -1.0],
                            size: [26.0, 2.0, 2.0],
                            inflate: 0.0,
                            mirror: false,
                        },
                    ],
                    children: &[],
                },
            ],
        },
        AcPartSpec {
            name: "rwing",
            pivot: [-4.5, -3.0, -5.0],
            rot: [0.0, 0.0, 0.0],
            boxes: &[
                AcBox {
                    u: 12.0,
                    v: 36.0,
                    pos: [-26.5, 0.5, 2.0],
                    size: [26.0, 0.0, 10.0],
                    inflate: 0.0,
                    mirror: true,
                },
                AcBox {
                    u: 72.0,
                    v: 42.0,
                    pos: [-26.5, -1.0, -2.0],
                    size: [26.0, 3.0, 4.0],
                    inflate: 0.0,
                    mirror: true,
                },
            ],
            children: &[
                AcPartSpec {
                    name: "rhand",
                    pivot: [-25.0, 2.0, -2.0],
                    rot: [0.0, 0.0, 0.0],
                    boxes: &[AcBox {
                        u: 30.0,
                        v: 87.0,
                        pos: [-1.5, -1.5, -4.0],
                        size: [3.0, 3.0, 4.0],
                        inflate: 0.0,
                        mirror: false,
                    }],
                    children: &[],
                },
                AcPartSpec {
                    name: "rwingTip",
                    pivot: [-26.5, 0.5, -1.0],
                    rot: [0.0, 0.0, 0.0],
                    boxes: &[
                        AcBox {
                            u: 72.0,
                            v: 49.0,
                            pos: [-26.0, -1.0, -1.0],
                            size: [26.0, 2.0, 2.0],
                            inflate: 0.0,
                            mirror: true,
                        },
                        AcBox {
                            u: 0.0,
                            v: 0.0,
                            pos: [-26.0, 0.0, 1.0],
                            size: [26.0, 0.0, 24.0],
                            inflate: 0.0,
                            mirror: true,
                        },
                    ],
                    children: &[],
                },
            ],
        },
        AcPartSpec {
            name: "lleg",
            pivot: [2.0, -2.5, 6.5],
            rot: [0.0, 0.0, 0.0],
            boxes: &[AcBox {
                u: 25.0,
                v: 70.0,
                pos: [-2.0, 0.0, -0.5],
                size: [5.0, 0.0, 13.0],
                inflate: 0.0,
                mirror: false,
            }],
            children: &[AcPartSpec {
                name: "ltalon",
                pivot: [0.5, 0.0, 12.5],
                rot: [0.0, 0.0, 0.0],
                boxes: &[AcBox {
                    u: 98.0,
                    v: 30.0,
                    pos: [-2.5, 0.0, 0.0],
                    size: [5.0, 4.0, 4.0],
                    inflate: 0.0,
                    mirror: false,
                }],
                children: &[],
            }],
        },
        AcPartSpec {
            name: "rleg",
            pivot: [-2.0, -2.5, 6.5],
            rot: [0.0, 0.0, 0.0],
            boxes: &[AcBox {
                u: 25.0,
                v: 70.0,
                pos: [-3.0, 0.0, -0.5],
                size: [5.0, 0.0, 13.0],
                inflate: 0.0,
                mirror: true,
            }],
            children: &[AcPartSpec {
                name: "rtalon",
                pivot: [-0.5, 0.0, 12.5],
                rot: [0.0, 0.0, 0.0],
                boxes: &[AcBox {
                    u: 98.0,
                    v: 30.0,
                    pos: [-2.5, 0.0, 0.0],
                    size: [5.0, 4.0, 4.0],
                    inflate: 0.0,
                    mirror: true,
                }],
                children: &[],
            }],
        },
        AcPartSpec {
            name: "tail",
            pivot: [0.0, -3.5, 6.5],
            rot: [0.0, 0.0, 0.0],
            boxes: &[AcBox {
                u: 41.0,
                v: 46.0,
                pos: [-3.0, 0.0, -0.5],
                size: [6.0, 0.0, 19.0],
                inflate: 0.0,
                mirror: false,
            }],
            children: &[AcPartSpec {
                name: "tailTip",
                pivot: [0.0, 0.0, 18.5],
                rot: [0.0, 0.0, 0.0],
                boxes: &[
                    AcBox {
                        u: 0.0,
                        v: 51.0,
                        pos: [0.0, -5.0, 0.0],
                        size: [0.0, 9.0, 19.0],
                        inflate: 0.0,
                        mirror: false,
                    },
                    AcBox {
                        u: 29.0,
                        v: 46.0,
                        pos: [-3.0, 0.0, 0.0],
                        size: [6.0, 0.0, 19.0],
                        inflate: 0.0,
                        mirror: false,
                    },
                ],
                children: &[],
            }],
        },
    ],
}];

static MODEL_SWEETISHFISHMODEL_TEX: [f32; 2] = [32.0, 32.0];
static MODEL_SWEETISHFISHMODEL: &[AcPartSpec] = &[AcPartSpec {
    name: "root",
    pivot: [0.0, 24.0, -2.0],
    rot: [0.0, 0.0, 0.0],
    boxes: &[],
    children: &[AcPartSpec {
        name: "bodySeg1",
        pivot: [0.0, -2.5, 0.0],
        rot: [0.0, 0.0, 0.0],
        boxes: &[
            AcBox {
                u: 0.0,
                v: 0.0,
                pos: [-1.5, -2.5, -6.0],
                size: [3.0, 5.0, 6.0],
                inflate: 0.0,
                mirror: false,
            },
            AcBox {
                u: 0.0,
                v: 0.0,
                pos: [0.0, -4.5, -2.0],
                size: [0.0, 2.0, 2.0],
                inflate: 0.0,
                mirror: false,
            },
        ],
        children: &[AcPartSpec {
            name: "bodySeg2",
            pivot: [0.0, 0.0, 0.0],
            rot: [0.0, 0.0, 0.0],
            boxes: &[
                AcBox {
                    u: 12.0,
                    v: 6.0,
                    pos: [0.0, -4.5, 0.0],
                    size: [0.0, 2.0, 5.0],
                    inflate: 0.0,
                    mirror: false,
                },
                AcBox {
                    u: 0.0,
                    v: 11.0,
                    pos: [-1.5, -2.5, 0.0],
                    size: [3.0, 5.0, 6.0],
                    inflate: 0.0,
                    mirror: false,
                },
            ],
            children: &[AcPartSpec {
                name: "tail",
                pivot: [0.0, 0.0, 6.0],
                rot: [0.0, 0.0, 0.0],
                boxes: &[AcBox {
                    u: 0.0,
                    v: 18.0,
                    pos: [0.0, -3.5, 0.0],
                    size: [0.0, 7.0, 4.0],
                    inflate: 0.0,
                    mirror: true,
                }],
                children: &[],
            }],
        }],
    }],
}];

static MODEL_TELETORMODEL_TEX: [f32; 2] = [128.0, 128.0];
static MODEL_TELETORMODEL: &[AcPartSpec] = &[AcPartSpec {
    name: "body",
    pivot: [0.0, 24.0, 0.0],
    rot: [0.0, 0.0, 0.0],
    boxes: &[AcBox {
        u: 40.0,
        v: 37.0,
        pos: [-3.0, -16.0, -2.0],
        size: [6.0, 6.0, 4.0],
        inflate: 0.0,
        mirror: false,
    }],
    children: &[
        AcPartSpec {
            name: "head",
            pivot: [0.0, -16.0, 0.0],
            rot: [0.0, 0.0, 0.0],
            boxes: &[
                AcBox {
                    u: 0.0,
                    v: 0.0,
                    pos: [-6.0, -18.0, -6.0],
                    size: [12.0, 17.0, 12.0],
                    inflate: 0.0,
                    mirror: false,
                },
                AcBox {
                    u: 40.0,
                    v: 29.0,
                    pos: [6.0, -9.0, -2.0],
                    size: [9.0, 4.0, 4.0],
                    inflate: 0.0,
                    mirror: false,
                },
                AcBox {
                    u: 20.0,
                    v: 29.0,
                    pos: [9.0, -23.0, -2.0],
                    size: [6.0, 14.0, 4.0],
                    inflate: 0.0,
                    mirror: false,
                },
                AcBox {
                    u: 40.0,
                    v: 29.0,
                    pos: [-15.0, -9.0, -2.0],
                    size: [9.0, 4.0, 4.0],
                    inflate: 0.0,
                    mirror: true,
                },
                AcBox {
                    u: 0.0,
                    v: 29.0,
                    pos: [-15.0, -23.0, -2.0],
                    size: [6.0, 14.0, 4.0],
                    inflate: 0.0,
                    mirror: false,
                },
            ],
            children: &[],
        },
        AcPartSpec {
            name: "rarmPivot",
            pivot: [-3.0, -16.0, 0.0],
            rot: [0.0, 0.0, 0.0],
            boxes: &[],
            children: &[AcPartSpec {
                name: "rarm",
                pivot: [0.0, 0.0, 0.0],
                rot: [0.0, 0.0, 0.0],
                boxes: &[AcBox {
                    u: 34.0,
                    v: 8.0,
                    pos: [-9.0, 0.0, -1.0],
                    size: [9.0, 0.0, 2.0],
                    inflate: 0.0,
                    mirror: true,
                }],
                children: &[],
            }],
        },
        AcPartSpec {
            name: "larmPivot",
            pivot: [3.0, -16.0, 0.0],
            rot: [0.0, 0.0, 0.0],
            boxes: &[],
            children: &[AcPartSpec {
                name: "larm",
                pivot: [0.0, 0.0, 0.0],
                rot: [0.0, 0.0, 0.0],
                boxes: &[AcBox {
                    u: 34.0,
                    v: 8.0,
                    pos: [0.0, 0.0, -1.0],
                    size: [9.0, 0.0, 2.0],
                    inflate: 0.0,
                    mirror: false,
                }],
                children: &[],
            }],
        },
        AcPartSpec {
            name: "rlegcrossed",
            pivot: [-1.5, -10.0, 0.0],
            rot: [0.0, 0.0, 0.0],
            boxes: &[AcBox {
                u: 0.0,
                v: 47.0,
                pos: [-1.5, 0.0, -5.0],
                size: [3.0, 2.0, 5.0],
                inflate: 0.0,
                mirror: true,
            }],
            children: &[],
        },
        AcPartSpec {
            name: "llegcrossed",
            pivot: [1.5, -9.0, -3.0],
            rot: [0.0, 0.0, 0.0],
            boxes: &[AcBox {
                u: 0.0,
                v: 47.0,
                pos: [-1.5, -1.0, -2.0],
                size: [3.0, 2.0, 5.0],
                inflate: 0.0,
                mirror: false,
            }],
            children: &[],
        },
        AcPartSpec {
            name: "rleg",
            pivot: [-2.0, -10.0, 0.0],
            rot: [0.0, 0.0, 0.0],
            boxes: &[AcBox {
                u: 4.0,
                v: 0.0,
                pos: [-1.0, 0.0, 0.0],
                size: [2.0, 6.0, 0.0],
                inflate: 0.0,
                mirror: false,
            }],
            children: &[],
        },
        AcPartSpec {
            name: "lleg",
            pivot: [2.0, -10.0, 0.0],
            rot: [0.0, 0.0, 0.0],
            boxes: &[AcBox {
                u: 4.0,
                v: 0.0,
                pos: [-1.0, 0.0, 0.0],
                size: [2.0, 6.0, 0.0],
                inflate: 0.0,
                mirror: false,
            }],
            children: &[],
        },
    ],
}];

static MODEL_TEPHRAMODEL_TEX: [f32; 2] = [64.0, 64.0];
static MODEL_TEPHRAMODEL: &[AcPartSpec] = &[AcPartSpec {
    name: "main",
    pivot: [0.0, 0.0, 0.0],
    rot: [0.0, 0.0, 0.0],
    boxes: &[AcBox {
        u: 0.0,
        v: 0.0,
        pos: [-7.0, -7.0, -7.0],
        size: [14.0, 14.0, 14.0],
        inflate: 0.0,
        mirror: false,
    }],
    children: &[],
}];

static MODEL_TREMORSAURUSMODEL_TEX: [f32; 2] = [256.0, 256.0];
static MODEL_TREMORSAURUSMODEL: &[AcPartSpec] = &[AcPartSpec {
    name: "body",
    pivot: [0.0, -17.0, 0.0],
    rot: [0.0, 0.0, 0.0],
    boxes: &[
        AcBox {
            u: 0.0,
            v: 0.0,
            pos: [-13.0, -15.0, -20.0],
            size: [26.0, 30.0, 39.0],
            inflate: 0.0,
            mirror: false,
        },
        AcBox {
            u: 91.0,
            v: 0.0,
            pos: [-1.0, -18.0, -9.0],
            size: [2.0, 3.0, 5.0],
            inflate: 0.0,
            mirror: false,
        },
        AcBox {
            u: 91.0,
            v: 0.0,
            pos: [-1.0, -18.0, -18.0],
            size: [2.0, 3.0, 5.0],
            inflate: 0.0,
            mirror: false,
        },
        AcBox {
            u: 91.0,
            v: 0.0,
            pos: [-1.0, -18.0, -2.0],
            size: [2.0, 3.0, 5.0],
            inflate: 0.0,
            mirror: false,
        },
        AcBox {
            u: 91.0,
            v: 0.0,
            pos: [-1.0, -18.0, 5.0],
            size: [2.0, 3.0, 5.0],
            inflate: 0.0,
            mirror: false,
        },
        AcBox {
            u: 91.0,
            v: 0.0,
            pos: [-1.0, -18.0, 12.0],
            size: [2.0, 3.0, 5.0],
            inflate: 0.0,
            mirror: false,
        },
    ],
    children: &[
        AcPartSpec {
            name: "rarm",
            pivot: [-13.0, 11.0, -13.5],
            rot: [0.0, 0.0, -1.2654],
            boxes: &[AcBox {
                u: 16.0,
                v: 24.0,
                pos: [-8.0, 0.0, -1.5],
                size: [8.0, 3.0, 3.0],
                inflate: 0.0,
                mirror: true,
            }],
            children: &[],
        },
        AcPartSpec {
            name: "larm",
            pivot: [13.0, 11.0, -13.5],
            rot: [0.0, 0.0, 1.2654],
            boxes: &[AcBox {
                u: 16.0,
                v: 24.0,
                pos: [0.0, 0.0, -1.5],
                size: [8.0, 3.0, 3.0],
                inflate: 0.0,
                mirror: false,
            }],
            children: &[],
        },
        AcPartSpec {
            name: "rleg",
            pivot: [-11.5, 2.0, 6.5],
            rot: [0.0, 0.0, 0.0],
            boxes: &[AcBox {
                u: 61.0,
                v: 106.0,
                pos: [-6.5, -2.0, -9.5],
                size: [13.0, 26.0, 19.0],
                inflate: 0.0,
                mirror: true,
            }],
            children: &[AcPartSpec {
                name: "rleg2",
                pivot: [0.0, 21.5, 7.0],
                rot: [0.0, 0.0, 0.0],
                boxes: &[AcBox {
                    u: 0.0,
                    v: 0.0,
                    pos: [-3.5, -1.5, -3.5],
                    size: [7.0, 15.0, 9.0],
                    inflate: 0.0,
                    mirror: true,
                }],
                children: &[AcPartSpec {
                    name: "rfoot",
                    pivot: [0.5, 13.5, 1.0],
                    rot: [0.0, 0.0, 0.0],
                    boxes: &[AcBox {
                        u: 125.0,
                        v: 127.0,
                        pos: [-6.0, 0.0, -12.5],
                        size: [11.0, 4.0, 17.0],
                        inflate: 0.0,
                        mirror: true,
                    }],
                    children: &[
                        AcPartSpec {
                            name: "rclaw1",
                            pivot: [4.0, 0.0, -12.5],
                            rot: [0.0, 0.0, 0.0],
                            boxes: &[AcBox {
                                u: 91.0,
                                v: 8.0,
                                pos: [-1.0, 0.0, -4.0],
                                size: [2.0, 4.0, 4.0],
                                inflate: 0.0,
                                mirror: true,
                            }],
                            children: &[],
                        },
                        AcPartSpec {
                            name: "rclaw2",
                            pivot: [-0.5, 0.0, -12.5],
                            rot: [0.0, 0.0, 0.0],
                            boxes: &[AcBox {
                                u: 91.0,
                                v: 8.0,
                                pos: [-1.0, 0.0, -4.0],
                                size: [2.0, 4.0, 4.0],
                                inflate: 0.0,
                                mirror: true,
                            }],
                            children: &[],
                        },
                        AcPartSpec {
                            name: "rclaw3",
                            pivot: [-5.0, 0.0, -12.5],
                            rot: [0.0, 0.0, 0.0],
                            boxes: &[AcBox {
                                u: 91.0,
                                v: 8.0,
                                pos: [-1.0, 0.0, -4.0],
                                size: [2.0, 4.0, 4.0],
                                inflate: 0.0,
                                mirror: true,
                            }],
                            children: &[],
                        },
                    ],
                }],
            }],
        },
        AcPartSpec {
            name: "lleg",
            pivot: [11.5, 2.0, 6.5],
            rot: [0.0, 0.0, 0.0],
            boxes: &[AcBox {
                u: 61.0,
                v: 106.0,
                pos: [-6.5, -2.0, -9.5],
                size: [13.0, 26.0, 19.0],
                inflate: 0.0,
                mirror: false,
            }],
            children: &[AcPartSpec {
                name: "lleg2",
                pivot: [0.0, 21.5, 7.0],
                rot: [0.0, 0.0, 0.0],
                boxes: &[AcBox {
                    u: 0.0,
                    v: 0.0,
                    pos: [-3.5, -1.5, -3.5],
                    size: [7.0, 15.0, 9.0],
                    inflate: 0.0,
                    mirror: false,
                }],
                children: &[AcPartSpec {
                    name: "lfoot",
                    pivot: [-0.5, 13.5, 1.0],
                    rot: [0.0, 0.0, 0.0],
                    boxes: &[AcBox {
                        u: 125.0,
                        v: 127.0,
                        pos: [-5.0, 0.0, -12.5],
                        size: [11.0, 4.0, 17.0],
                        inflate: 0.0,
                        mirror: false,
                    }],
                    children: &[
                        AcPartSpec {
                            name: "lclaw1",
                            pivot: [-4.0, 0.0, -12.5],
                            rot: [0.0, 0.0, 0.0],
                            boxes: &[AcBox {
                                u: 91.0,
                                v: 8.0,
                                pos: [-1.0, 0.0, -4.0],
                                size: [2.0, 4.0, 4.0],
                                inflate: 0.0,
                                mirror: false,
                            }],
                            children: &[],
                        },
                        AcPartSpec {
                            name: "lclaw2",
                            pivot: [0.5, 0.0, -12.5],
                            rot: [0.0, 0.0, 0.0],
                            boxes: &[AcBox {
                                u: 91.0,
                                v: 8.0,
                                pos: [-1.0, 0.0, -4.0],
                                size: [2.0, 4.0, 4.0],
                                inflate: 0.0,
                                mirror: false,
                            }],
                            children: &[],
                        },
                        AcPartSpec {
                            name: "lclaw3",
                            pivot: [5.0, 0.0, -12.5],
                            rot: [0.0, 0.0, 0.0],
                            boxes: &[AcBox {
                                u: 91.0,
                                v: 8.0,
                                pos: [-1.0, 0.0, -4.0],
                                size: [2.0, 4.0, 4.0],
                                inflate: 0.0,
                                mirror: false,
                            }],
                            children: &[],
                        },
                    ],
                }],
            }],
        },
        AcPartSpec {
            name: "neck",
            pivot: [0.0, -5.0, -14.0],
            rot: [0.7854, 0.0, 0.0],
            boxes: &[
                AcBox {
                    u: 44.0,
                    v: 111.0,
                    pos: [-1.0, -19.0, 3.0],
                    size: [2.0, 5.0, 3.0],
                    inflate: 0.0,
                    mirror: false,
                },
                AcBox {
                    u: 0.0,
                    v: 69.0,
                    pos: [-1.0, -26.0, 1.0],
                    size: [2.0, 5.0, 5.0],
                    inflate: 0.0,
                    mirror: false,
                },
                AcBox {
                    u: 91.0,
                    v: 0.0,
                    pos: [-1.0, -26.0, -6.0],
                    size: [2.0, 3.0, 5.0],
                    inflate: 0.0,
                    mirror: false,
                },
                AcBox {
                    u: 0.0,
                    v: 111.0,
                    pos: [-7.0, -23.0, -13.0],
                    size: [14.0, 26.0, 16.0],
                    inflate: 0.0,
                    mirror: false,
                },
            ],
            children: &[AcPartSpec {
                name: "head",
                pivot: [0.0, -17.0, -8.0],
                rot: [-0.5672, 0.0, 0.0],
                boxes: &[
                    AcBox {
                        u: 91.0,
                        v: 0.0,
                        pos: [-7.5, -6.1, -21.0],
                        size: [15.0, 9.0, 21.0],
                        inflate: 0.0,
                        mirror: false,
                    },
                    AcBox {
                        u: 130.0,
                        v: 59.0,
                        pos: [-7.5, -0.1, -7.0],
                        size: [15.0, 3.0, 7.0],
                        inflate: 0.0,
                        mirror: false,
                    },
                    AcBox {
                        u: 0.0,
                        v: 25.0,
                        pos: [2.5, -9.1, -7.0],
                        size: [5.0, 3.0, 6.0],
                        inflate: 0.0,
                        mirror: false,
                    },
                    AcBox {
                        u: 0.0,
                        v: 0.0,
                        pos: [5.5, -11.1, -7.0],
                        size: [2.0, 2.0, 2.0],
                        inflate: 0.0,
                        mirror: false,
                    },
                    AcBox {
                        u: 0.0,
                        v: 0.0,
                        pos: [-7.5, -11.1, -7.0],
                        size: [2.0, 2.0, 2.0],
                        inflate: 0.0,
                        mirror: true,
                    },
                    AcBox {
                        u: 0.0,
                        v: 25.0,
                        pos: [-7.5, -9.1, -7.0],
                        size: [5.0, 3.0, 6.0],
                        inflate: 0.0,
                        mirror: true,
                    },
                    AcBox {
                        u: 0.0,
                        v: 153.0,
                        pos: [-7.5, 2.9, -21.0],
                        size: [15.0, 5.0, 21.0],
                        inflate: 0.0,
                        mirror: false,
                    },
                ],
                children: &[
                    AcPartSpec {
                        name: "glasses",
                        pivot: [0.0, -7.6, -2.5],
                        rot: [0.0, 0.0, 0.0],
                        boxes: &[AcBox {
                            u: 91.0,
                            v: 30.0,
                            pos: [-8.0, -1.5, -5.0],
                            size: [16.0, 3.0, 6.0],
                            inflate: 0.0,
                            mirror: false,
                        }],
                        children: &[],
                    },
                    AcPartSpec {
                        name: "jaw",
                        pivot: [0.0, -0.25, -2.0],
                        rot: [0.0, 0.0, 0.0],
                        boxes: &[
                            AcBox {
                                u: 124.0,
                                v: 73.0,
                                pos: [-8.5, 3.15, -20.0],
                                size: [17.0, 7.0, 15.0],
                                inflate: 0.0,
                                mirror: false,
                            },
                            AcBox {
                                u: 125.0,
                                v: 106.0,
                                pos: [-8.5, -3.85, -20.0],
                                size: [17.0, 7.0, 14.0],
                                inflate: 0.0,
                                mirror: false,
                            },
                            AcBox {
                                u: 57.0,
                                v: 70.0,
                                pos: [-8.5, 0.15, -5.0],
                                size: [17.0, 10.0, 8.0],
                                inflate: 0.0,
                                mirror: false,
                            },
                        ],
                        children: &[],
                    },
                ],
            }],
        },
        AcPartSpec {
            name: "tail",
            pivot: [0.0, -4.0, 18.0],
            rot: [0.0, 0.0, 0.0],
            boxes: &[
                AcBox {
                    u: 135.0,
                    v: 2.0,
                    pos: [-8.0, -9.0, -3.0],
                    size: [16.0, 18.0, 28.0],
                    inflate: 0.0,
                    mirror: false,
                },
                AcBox {
                    u: 91.0,
                    v: 0.0,
                    pos: [-1.0, -12.0, 3.0],
                    size: [2.0, 3.0, 5.0],
                    inflate: 0.0,
                    mirror: false,
                },
                AcBox {
                    u: 91.0,
                    v: 0.0,
                    pos: [-1.0, -12.0, 10.0],
                    size: [2.0, 3.0, 5.0],
                    inflate: 0.0,
                    mirror: false,
                },
                AcBox {
                    u: 0.0,
                    v: 111.0,
                    pos: [-1.0, -11.0, 17.0],
                    size: [2.0, 2.0, 4.0],
                    inflate: 0.0,
                    mirror: false,
                },
            ],
            children: &[AcPartSpec {
                name: "tailTip",
                pivot: [0.0, -2.5, 24.0],
                rot: [0.0, 0.0, 0.0],
                boxes: &[
                    AcBox {
                        u: 0.0,
                        v: 1.0,
                        pos: [0.0, -5.5, 20.0],
                        size: [0.0, 1.0, 3.0],
                        inflate: 0.0,
                        mirror: false,
                    },
                    AcBox {
                        u: 0.0,
                        v: 2.0,
                        pos: [0.0, -5.5, 15.0],
                        size: [0.0, 1.0, 3.0],
                        inflate: 0.0,
                        mirror: false,
                    },
                    AcBox {
                        u: 157.0,
                        v: 64.0,
                        pos: [-4.0, -4.5, -2.0],
                        size: [8.0, 9.0, 31.0],
                        inflate: 0.0,
                        mirror: false,
                    },
                    AcBox {
                        u: 0.0,
                        v: 111.0,
                        pos: [-1.0, -6.5, 9.0],
                        size: [2.0, 2.0, 4.0],
                        inflate: 0.0,
                        mirror: false,
                    },
                    AcBox {
                        u: 0.0,
                        v: 111.0,
                        pos: [-1.0, -6.5, 3.0],
                        size: [2.0, 2.0, 4.0],
                        inflate: 0.0,
                        mirror: false,
                    },
                ],
                children: &[],
            }],
        },
    ],
}];

static MODEL_TREMORZILLAMODEL_TEX: [f32; 2] = [512.0, 512.0];
static MODEL_TREMORZILLAMODEL: &[AcPartSpec] = &[AcPartSpec {
    name: "root",
    pivot: [0.0, 24.0, 0.0],
    rot: [0.0, 0.0, 0.0],
    boxes: &[],
    children: &[AcPartSpec {
        name: "torso",
        pivot: [0.0, -51.0, 0.0],
        rot: [0.0, 0.0, 0.0],
        boxes: &[AcBox {
            u: 0.0,
            v: 0.0,
            pos: [-26.0, -31.0, -28.0],
            size: [52.0, 62.0, 56.0],
            inflate: 0.0,
            mirror: false,
        }],
        children: &[
            AcPartSpec {
                name: "torsoSpikes",
                pivot: [0.0, -28.0671, 27.4673],
                rot: [0.0, 0.0, 0.0],
                boxes: &[],
                children: &[
                    AcPartSpec {
                        name: "torsoSpike1",
                        pivot: [0.0, -15.9329, -24.4673],
                        rot: [0.2618, 0.0, 0.0],
                        boxes: &[AcBox {
                            u: 284.0,
                            v: 262.0,
                            pos: [0.02, -5.0, 9.0],
                            size: [0.0, 54.0, 54.0],
                            inflate: 0.0,
                            mirror: false,
                        }],
                        children: &[],
                    },
                    AcPartSpec {
                        name: "torsoSpike2",
                        pivot: [0.0, -15.9329, -24.4673],
                        rot: [0.3927, -0.3054, -0.3054],
                        boxes: &[AcBox {
                            u: 128.0,
                            v: 290.0,
                            pos: [-10.0, -5.0, 9.0],
                            size: [0.0, 54.0, 54.0],
                            inflate: 0.0,
                            mirror: true,
                        }],
                        children: &[],
                    },
                    AcPartSpec {
                        name: "torsoSpike3",
                        pivot: [0.0, -15.9329, -24.4673],
                        rot: [0.3927, 0.3054, 0.3054],
                        boxes: &[AcBox {
                            u: 128.0,
                            v: 290.0,
                            pos: [10.0, -5.0, 9.0],
                            size: [0.0, 54.0, 54.0],
                            inflate: 0.0,
                            mirror: false,
                        }],
                        children: &[],
                    },
                ],
            },
            AcPartSpec {
                name: "rightLeg",
                pivot: [-24.0, -2.0, -3.0],
                rot: [0.0, 0.0, 0.0],
                boxes: &[
                    AcBox {
                        u: 160.0,
                        v: 24.0,
                        pos: [-20.5, 44.5, -24.0],
                        size: [27.0, 8.0, 8.0],
                        inflate: 0.0,
                        mirror: true,
                    },
                    AcBox {
                        u: 139.0,
                        v: 148.0,
                        pos: [-20.5, 44.5, -24.5],
                        size: [27.0, 8.0, 8.0],
                        inflate: 0.5,
                        mirror: true,
                    },
                    AcBox {
                        u: 1.0,
                        v: 344.0,
                        pos: [-21.0, -11.0, -16.0],
                        size: [28.0, 64.0, 34.0],
                        inflate: 0.0,
                        mirror: true,
                    },
                ],
                children: &[],
            },
            AcPartSpec {
                name: "leftLeg",
                pivot: [24.0, -2.0, -3.0],
                rot: [0.0, 0.0, 0.0],
                boxes: &[
                    AcBox {
                        u: 160.0,
                        v: 24.0,
                        pos: [-6.5, 44.5, -24.0],
                        size: [27.0, 8.0, 8.0],
                        inflate: 0.0,
                        mirror: false,
                    },
                    AcBox {
                        u: 139.0,
                        v: 148.0,
                        pos: [-6.5, 44.5, -24.5],
                        size: [27.0, 8.0, 8.0],
                        inflate: 0.5,
                        mirror: false,
                    },
                    AcBox {
                        u: 1.0,
                        v: 344.0,
                        pos: [-7.0, -11.0, -16.0],
                        size: [28.0, 64.0, 34.0],
                        inflate: 0.0,
                        mirror: false,
                    },
                ],
                children: &[],
            },
            AcPartSpec {
                name: "tail1",
                pivot: [-0.5, 24.0, 16.0],
                rot: [0.0, 0.0, 0.0],
                boxes: &[AcBox {
                    u: 124.0,
                    v: 164.0,
                    pos: [-14.0, -15.0, -6.0],
                    size: [29.0, 34.0, 64.0],
                    inflate: 0.0,
                    mirror: false,
                }],
                children: &[
                    AcPartSpec {
                        name: "tail1Spikes",
                        pivot: [0.5, -15.3829, 26.0],
                        rot: [0.0, 0.0, 0.0],
                        boxes: &[AcBox {
                            u: 156.0,
                            v: 238.0,
                            pos: [0.0, -39.6171, -32.0],
                            size: [0.0, 40.0, 64.0],
                            inflate: 0.0,
                            mirror: false,
                        }],
                        children: &[
                            AcPartSpec {
                                name: "tail1Spike1",
                                pivot: [6.0, 0.3829, 0.0],
                                rot: [0.0, 0.0, 0.3054],
                                boxes: &[AcBox {
                                    u: 156.0,
                                    v: 198.0,
                                    pos: [0.0, -40.0, -32.0],
                                    size: [0.0, 40.0, 64.0],
                                    inflate: 0.0,
                                    mirror: false,
                                }],
                                children: &[],
                            },
                            AcPartSpec {
                                name: "tail1Spike2",
                                pivot: [-6.0, 0.3829, 0.0],
                                rot: [0.0, 0.0, -0.3054],
                                boxes: &[AcBox {
                                    u: 156.0,
                                    v: 198.0,
                                    pos: [0.0, -40.0, -32.0],
                                    size: [0.0, 40.0, 64.0],
                                    inflate: 0.0,
                                    mirror: true,
                                }],
                                children: &[],
                            },
                        ],
                    },
                    AcPartSpec {
                        name: "tail2",
                        pivot: [0.5, -9.0, 54.0],
                        rot: [0.0, 0.0, 0.0],
                        boxes: &[AcBox {
                            u: 140.0,
                            v: 42.0,
                            pos: [-9.0, -4.01, -7.99],
                            size: [18.0, 28.0, 76.0],
                            inflate: -0.01,
                            mirror: false,
                        }],
                        children: &[
                            AcPartSpec {
                                name: "tail2Spikes",
                                pivot: [-0.01, -4.01, 36.01],
                                rot: [0.0, 0.0, 0.0],
                                boxes: &[AcBox {
                                    u: 0.0,
                                    v: 252.0,
                                    pos: [0.0, -28.0, -32.0],
                                    size: [0.0, 28.0, 64.0],
                                    inflate: -0.01,
                                    mirror: false,
                                }],
                                children: &[],
                            },
                            AcPartSpec {
                                name: "tail3",
                                pivot: [0.0, 10.0, 66.0],
                                rot: [0.0, 0.0, 0.0],
                                boxes: &[AcBox {
                                    u: 0.0,
                                    v: 228.0,
                                    pos: [-5.0, -8.0, -2.0],
                                    size: [10.0, 20.0, 68.0],
                                    inflate: 0.0,
                                    mirror: false,
                                }],
                                children: &[
                                    AcPartSpec {
                                        name: "tail3Spikes",
                                        pivot: [0.0, -8.0, 29.0],
                                        rot: [0.0, 0.0, 0.0],
                                        boxes: &[AcBox {
                                            u: 261.0,
                                            v: 38.0,
                                            pos: [0.0, -26.0, -27.0],
                                            size: [0.0, 26.0, 54.0],
                                            inflate: 0.0,
                                            mirror: true,
                                        }],
                                        children: &[],
                                    },
                                    AcPartSpec {
                                        name: "tail4",
                                        pivot: [0.0, 2.0, 66.0],
                                        rot: [0.0, 0.0, 0.0],
                                        boxes: &[AcBox {
                                            u: 248.0,
                                            v: 146.0,
                                            pos: [-3.0, -6.0, -4.0],
                                            size: [6.0, 12.0, 68.0],
                                            inflate: 0.0,
                                            mirror: false,
                                        }],
                                        children: &[],
                                    },
                                ],
                            },
                        ],
                    },
                ],
            },
            AcPartSpec {
                name: "chest",
                pivot: [0.0, -29.565, 17.1508],
                rot: [0.0, 0.0, 0.0],
                boxes: &[],
                children: &[
                    AcPartSpec {
                        name: "cube_r6",
                        pivot: [0.0, -14.6696, -14.0691],
                        rot: [0.3927, 0.0, 0.0],
                        boxes: &[AcBox {
                            u: 0.0,
                            v: 118.0,
                            pos: [-20.0, -29.0, -43.0],
                            size: [40.0, 56.0, 54.0],
                            inflate: 0.0,
                            mirror: false,
                        }],
                        children: &[],
                    },
                    AcPartSpec {
                        name: "neck",
                        pivot: [1.5556, -36.6696, -20.1803],
                        rot: [0.0, 0.0, 0.0],
                        boxes: &[AcBox {
                            u: 252.0,
                            v: 0.0,
                            pos: [-14.5556, -50.0, -33.8889],
                            size: [26.0, 54.0, 38.0],
                            inflate: 0.0,
                            mirror: false,
                        }],
                        children: &[
                            AcPartSpec {
                                name: "neckSpikes",
                                pivot: [-1.5556, -38.0, -0.8889],
                                rot: [0.0, 0.0, 0.0],
                                boxes: &[
                                    AcBox {
                                        u: 0.0,
                                        v: 200.0,
                                        pos: [-0.02, -22.0, -7.0],
                                        size: [0.0, 48.0, 28.0],
                                        inflate: 0.0,
                                        mirror: false,
                                    },
                                    AcBox {
                                        u: 248.0,
                                        v: 118.0,
                                        pos: [-7.0, -20.0, -9.0],
                                        size: [0.0, 48.0, 28.0],
                                        inflate: 0.0,
                                        mirror: true,
                                    },
                                    AcBox {
                                        u: 248.0,
                                        v: 118.0,
                                        pos: [7.0, -20.0, -9.0],
                                        size: [0.0, 48.0, 28.0],
                                        inflate: 0.0,
                                        mirror: false,
                                    },
                                ],
                                children: &[],
                            },
                            AcPartSpec {
                                name: "head",
                                pivot: [-1.5556, -49.0, -20.8889],
                                rot: [0.0, 0.0, 0.0],
                                boxes: &[
                                    AcBox {
                                        u: 335.0,
                                        v: 124.0,
                                        pos: [-13.5, -4.0, -36.0],
                                        size: [27.0, 14.0, 36.0],
                                        inflate: 0.0,
                                        mirror: false,
                                    },
                                    AcBox {
                                        u: 11.0,
                                        v: 443.0,
                                        pos: [-13.5, 10.0, -36.0],
                                        size: [27.0, 5.0, 31.0],
                                        inflate: 0.0,
                                        mirror: false,
                                    },
                                    AcBox {
                                        u: 4.0,
                                        v: 122.0,
                                        pos: [4.5, -13.0, -13.0],
                                        size: [9.0, 5.0, 8.0],
                                        inflate: 0.0,
                                        mirror: false,
                                    },
                                    AcBox {
                                        u: 4.0,
                                        v: 142.0,
                                        pos: [4.5, -8.0, -13.0],
                                        size: [9.0, 4.0, 8.0],
                                        inflate: 0.0,
                                        mirror: false,
                                    },
                                    AcBox {
                                        u: 4.0,
                                        v: 122.0,
                                        pos: [-13.5, -13.0, -13.0],
                                        size: [9.0, 5.0, 8.0],
                                        inflate: 0.0,
                                        mirror: true,
                                    },
                                    AcBox {
                                        u: 430.0,
                                        v: 52.0,
                                        pos: [-13.5, 4.0, -14.0],
                                        size: [27.0, 6.0, 14.0],
                                        inflate: 0.0,
                                        mirror: false,
                                    },
                                    AcBox {
                                        u: 4.0,
                                        v: 142.0,
                                        pos: [-13.5, -8.0, -13.0],
                                        size: [9.0, 4.0, 8.0],
                                        inflate: 0.0,
                                        mirror: true,
                                    },
                                    AcBox {
                                        u: 32.0,
                                        v: 14.0,
                                        pos: [-13.5, -7.0, 0.0],
                                        size: [0.0, 6.0, 8.0],
                                        inflate: 0.0,
                                        mirror: true,
                                    },
                                ],
                                children: &[
                                    AcPartSpec {
                                        name: "rightEar",
                                        pivot: [-13.5, -4.0, 0.0],
                                        rot: [0.0, 0.0, 0.0],
                                        boxes: &[],
                                        children: &[],
                                    },
                                    AcPartSpec {
                                        name: "leftEar",
                                        pivot: [13.5, -4.0, 0.0],
                                        rot: [0.0, 0.0, 0.0],
                                        boxes: &[AcBox {
                                            u: 32.0,
                                            v: 14.0,
                                            pos: [0.0, -3.0, 0.0],
                                            size: [0.0, 6.0, 8.0],
                                            inflate: 0.0,
                                            mirror: false,
                                        }],
                                        children: &[],
                                    },
                                    AcPartSpec {
                                        name: "jaw",
                                        pivot: [0.0, 5.2738, -2.0631],
                                        rot: [0.0, 0.0, 0.0],
                                        boxes: &[
                                            AcBox {
                                                u: 383.0,
                                                v: 3.0,
                                                pos: [-15.0, -1.2738, -11.9369],
                                                size: [30.0, 20.0, 15.0],
                                                inflate: 0.0,
                                                mirror: false,
                                            },
                                            AcBox {
                                                u: 368.0,
                                                v: 346.0,
                                                pos: [-15.0, -9.2738, -35.9369],
                                                size: [30.0, 14.0, 24.0],
                                                inflate: 0.0,
                                                mirror: false,
                                            },
                                            AcBox {
                                                u: 372.0,
                                                v: 202.0,
                                                pos: [-15.0, 4.7262, -35.9369],
                                                size: [30.0, 14.0, 24.0],
                                                inflate: 0.0,
                                                mirror: false,
                                            },
                                        ],
                                        children: &[],
                                    },
                                ],
                            },
                            AcPartSpec {
                                name: "neckSlope",
                                pivot: [-1.5556, -50.0, -24.8889],
                                rot: [1.0105, 0.0, 0.0],
                                boxes: &[AcBox {
                                    u: 426.0,
                                    v: 480.0,
                                    pos: [-13.0, 0.0, -17.0],
                                    size: [26.0, 15.0, 17.0],
                                    inflate: -0.01,
                                    mirror: false,
                                }],
                                children: &[],
                            },
                        ],
                    },
                    AcPartSpec {
                        name: "leftArm",
                        pivot: [17.5, -19.6696, -33.0691],
                        rot: [0.3927, -0.3927, 0.3927],
                        boxes: &[
                            AcBox {
                                u: 312.0,
                                v: 226.0,
                                pos: [16.5, -6.0, -28.0],
                                size: [18.0, 12.0, 20.0],
                                inflate: 0.0,
                                mirror: false,
                            },
                            AcBox {
                                u: 0.0,
                                v: 0.0,
                                pos: [16.5, -6.0, -38.0],
                                size: [18.0, 12.0, 10.0],
                                inflate: 0.0,
                                mirror: false,
                            },
                            AcBox {
                                u: 160.0,
                                v: 0.0,
                                pos: [2.5, -6.0, -8.0],
                                size: [32.0, 12.0, 12.0],
                                inflate: 0.0,
                                mirror: false,
                            },
                        ],
                        children: &[AcPartSpec {
                            name: "leftThumb",
                            pivot: [16.5, 4.0, -22.0],
                            rot: [0.0, 0.0, 0.0],
                            boxes: &[
                                AcBox {
                                    u: 10.0,
                                    v: 34.0,
                                    pos: [-6.0, -2.0, -6.0],
                                    size: [6.0, 4.0, 6.0],
                                    inflate: 0.0,
                                    mirror: false,
                                },
                                AcBox {
                                    u: 0.0,
                                    v: 46.0,
                                    pos: [-6.0, -2.0, -12.0],
                                    size: [6.0, 4.0, 6.0],
                                    inflate: 0.0,
                                    mirror: false,
                                },
                            ],
                            children: &[],
                        }],
                    },
                    AcPartSpec {
                        name: "rightArm",
                        pivot: [-17.5, -19.6696, -33.0691],
                        rot: [0.3927, 0.3927, -0.3927],
                        boxes: &[
                            AcBox {
                                u: 312.0,
                                v: 226.0,
                                pos: [-34.5, -6.0, -28.0],
                                size: [18.0, 12.0, 20.0],
                                inflate: 0.0,
                                mirror: true,
                            },
                            AcBox {
                                u: 0.0,
                                v: 0.0,
                                pos: [-34.5, -6.0, -38.0],
                                size: [18.0, 12.0, 10.0],
                                inflate: 0.0,
                                mirror: true,
                            },
                            AcBox {
                                u: 160.0,
                                v: 0.0,
                                pos: [-34.5, -6.0, -8.0],
                                size: [32.0, 12.0, 12.0],
                                inflate: 0.0,
                                mirror: true,
                            },
                        ],
                        children: &[AcPartSpec {
                            name: "rightThumb",
                            pivot: [-16.5, 4.0, -22.0],
                            rot: [0.0, 0.0, 0.0],
                            boxes: &[
                                AcBox {
                                    u: 10.0,
                                    v: 34.0,
                                    pos: [0.0, -2.0, -6.0],
                                    size: [6.0, 4.0, 6.0],
                                    inflate: 0.0,
                                    mirror: true,
                                },
                                AcBox {
                                    u: 0.0,
                                    v: 46.0,
                                    pos: [0.0, -2.0, -12.0],
                                    size: [6.0, 4.0, 6.0],
                                    inflate: 0.0,
                                    mirror: true,
                                },
                            ],
                            children: &[],
                        }],
                    },
                    AcPartSpec {
                        name: "chestSpikes",
                        pivot: [0.0, -19.8909, -9.5233],
                        rot: [0.0, 0.0, 0.0],
                        boxes: &[],
                        children: &[
                            AcPartSpec {
                                name: "chestSpike1",
                                pivot: [0.0, 5.4558, -4.6274],
                                rot: [0.7854, 0.0, 0.0],
                                boxes: &[AcBox {
                                    u: 128.0,
                                    v: 290.0,
                                    pos: [0.0, -29.0, 11.0],
                                    size: [0.0, 54.0, 54.0],
                                    inflate: 0.0,
                                    mirror: false,
                                }],
                                children: &[],
                            },
                            AcPartSpec {
                                name: "chestSpike2",
                                pivot: [10.0, 0.0, 0.0],
                                rot: [0.7854, 0.2182, 0.2618],
                                boxes: &[AcBox {
                                    u: 236.0,
                                    v: 330.0,
                                    pos: [0.0, -28.4142, -0.1299],
                                    size: [0.0, 54.0, 44.0],
                                    inflate: 0.0,
                                    mirror: false,
                                }],
                                children: &[],
                            },
                            AcPartSpec {
                                name: "chestSpike3",
                                pivot: [-10.0, 0.0, 0.0],
                                rot: [0.7854, -0.2182, -0.2618],
                                boxes: &[AcBox {
                                    u: 236.0,
                                    v: 330.0,
                                    pos: [0.0, -28.4142, -0.1299],
                                    size: [0.0, 54.0, 44.0],
                                    inflate: 0.0,
                                    mirror: true,
                                }],
                                children: &[],
                            },
                        ],
                    },
                ],
            },
        ],
    }],
}];

static MODEL_TRILOCARISMODEL_TEX: [f32; 2] = [64.0, 64.0];
static MODEL_TRILOCARISMODEL: &[AcPartSpec] = &[AcPartSpec {
    name: "body",
    pivot: [0.0, 20.0, 0.0],
    rot: [0.0, 0.0, 0.0],
    boxes: &[
        AcBox {
            u: 21.0,
            v: 18.0,
            pos: [-3.0, -1.0, 0.0],
            size: [6.0, 2.0, 5.0],
            inflate: 0.0,
            mirror: false,
        },
        AcBox {
            u: 16.0,
            v: 8.0,
            pos: [0.0, -2.0, 0.0],
            size: [0.0, 1.0, 5.0],
            inflate: 0.0,
            mirror: false,
        },
    ],
    children: &[
        AcPartSpec {
            name: "legs3",
            pivot: [0.0, 1.0, 1.0],
            rot: [0.0, 0.0, 0.0],
            boxes: &[AcBox {
                u: 0.0,
                v: 5.0,
                pos: [-3.0, 0.0, 0.0],
                size: [6.0, 3.0, 0.0],
                inflate: 0.0,
                mirror: false,
            }],
            children: &[],
        },
        AcPartSpec {
            name: "head",
            pivot: [0.0, 0.0, 0.0],
            rot: [0.0, 0.0, 0.0],
            boxes: &[
                AcBox {
                    u: 0.0,
                    v: 7.0,
                    pos: [0.0, -3.0, -5.0],
                    size: [0.0, 3.0, 5.0],
                    inflate: 0.0,
                    mirror: false,
                },
                AcBox {
                    u: 21.0,
                    v: 9.0,
                    pos: [-4.0, -2.0, -5.0],
                    size: [8.0, 3.0, 5.0],
                    inflate: 0.0,
                    mirror: false,
                },
            ],
            children: &[
                AcPartSpec {
                    name: "rantennae",
                    pivot: [-1.5, -2.0, -5.0],
                    rot: [0.0, 0.0, 0.0],
                    boxes: &[AcBox {
                        u: 42.0,
                        v: 5.0,
                        pos: [-0.5, -4.0, 0.0],
                        size: [1.0, 4.0, 5.0],
                        inflate: 0.0,
                        mirror: false,
                    }],
                    children: &[],
                },
                AcPartSpec {
                    name: "lantennae",
                    pivot: [1.5, -2.0, -5.0],
                    rot: [0.0, 0.0, 0.0],
                    boxes: &[AcBox {
                        u: 42.0,
                        v: 5.0,
                        pos: [-0.5, -4.0, 0.0],
                        size: [1.0, 4.0, 5.0],
                        inflate: 0.0,
                        mirror: true,
                    }],
                    children: &[],
                },
                AcPartSpec {
                    name: "lmandible",
                    pivot: [3.0, 0.5, -5.0],
                    rot: [0.0, 0.0, 0.0],
                    boxes: &[AcBox {
                        u: 0.0,
                        v: 22.0,
                        pos: [-2.0, -0.5, -6.0],
                        size: [3.0, 1.0, 7.0],
                        inflate: 0.0,
                        mirror: false,
                    }],
                    children: &[],
                },
                AcPartSpec {
                    name: "rmandible",
                    pivot: [-3.0, 0.5, -5.0],
                    rot: [0.0, 0.0, 0.0],
                    boxes: &[AcBox {
                        u: 0.0,
                        v: 22.0,
                        pos: [-1.0, -0.5, -6.0],
                        size: [3.0, 1.0, 7.0],
                        inflate: 0.0,
                        mirror: true,
                    }],
                    children: &[],
                },
                AcPartSpec {
                    name: "legs",
                    pivot: [0.0, 1.0, -3.0],
                    rot: [0.0, 0.0, 0.0],
                    boxes: &[AcBox {
                        u: 0.0,
                        v: 5.0,
                        pos: [-3.0, 0.0, 0.0],
                        size: [6.0, 3.0, 0.0],
                        inflate: 0.0,
                        mirror: false,
                    }],
                    children: &[],
                },
                AcPartSpec {
                    name: "legs2",
                    pivot: [0.0, 1.0, -1.0],
                    rot: [0.0, 0.0, 0.0],
                    boxes: &[AcBox {
                        u: 0.0,
                        v: 5.0,
                        pos: [-3.0, 0.0, 0.0],
                        size: [6.0, 3.0, 0.0],
                        inflate: 0.0,
                        mirror: false,
                    }],
                    children: &[],
                },
            ],
        },
        AcPartSpec {
            name: "tailFlipper",
            pivot: [0.0, 0.0, 5.0],
            rot: [0.0, 0.0, 0.0],
            boxes: &[AcBox {
                u: 0.0,
                v: 0.0,
                pos: [-6.0, 0.0, 0.0],
                size: [12.0, 0.0, 5.0],
                inflate: 0.0,
                mirror: false,
            }],
            children: &[],
        },
        AcPartSpec {
            name: "lflippers",
            pivot: [3.0, 1.0, 3.0],
            rot: [0.0, 0.0, 0.0],
            boxes: &[],
            children: &[
                AcPartSpec {
                    name: "lflipper",
                    pivot: [0.0, 0.0, -2.0],
                    rot: [0.0, 0.0, 0.0],
                    boxes: &[AcBox {
                        u: 0.0,
                        v: 8.0,
                        pos: [0.0, 0.0, -1.0],
                        size: [4.0, 0.0, 2.0],
                        inflate: 0.0,
                        mirror: false,
                    }],
                    children: &[],
                },
                AcPartSpec {
                    name: "lflipper2",
                    pivot: [0.0, 0.0, 0.0],
                    rot: [0.0, 0.0, 0.0],
                    boxes: &[AcBox {
                        u: 0.0,
                        v: 8.0,
                        pos: [0.0, 0.0, -1.0],
                        size: [4.0, 0.0, 2.0],
                        inflate: 0.0,
                        mirror: false,
                    }],
                    children: &[],
                },
                AcPartSpec {
                    name: "lflipper3",
                    pivot: [0.0, 0.0, 2.0],
                    rot: [0.0, 0.0, 0.0],
                    boxes: &[AcBox {
                        u: 0.0,
                        v: 8.0,
                        pos: [0.0, 0.0, -1.0],
                        size: [4.0, 0.0, 2.0],
                        inflate: 0.0,
                        mirror: false,
                    }],
                    children: &[],
                },
            ],
        },
        AcPartSpec {
            name: "rflippers",
            pivot: [-3.0, 1.0, 3.0],
            rot: [0.0, 0.0, 0.0],
            boxes: &[],
            children: &[
                AcPartSpec {
                    name: "rflipper",
                    pivot: [0.0, 0.0, -2.0],
                    rot: [0.0, 0.0, 0.0],
                    boxes: &[AcBox {
                        u: 0.0,
                        v: 8.0,
                        pos: [-4.0, 0.0, -1.0],
                        size: [4.0, 0.0, 2.0],
                        inflate: 0.0,
                        mirror: true,
                    }],
                    children: &[],
                },
                AcPartSpec {
                    name: "rflipper2",
                    pivot: [0.0, 0.0, 0.0],
                    rot: [0.0, 0.0, 0.0],
                    boxes: &[AcBox {
                        u: 0.0,
                        v: 8.0,
                        pos: [-4.0, 0.0, -1.0],
                        size: [4.0, 0.0, 2.0],
                        inflate: 0.0,
                        mirror: true,
                    }],
                    children: &[],
                },
                AcPartSpec {
                    name: "rflipper3",
                    pivot: [0.0, 0.0, 2.0],
                    rot: [0.0, 0.0, 0.0],
                    boxes: &[AcBox {
                        u: 0.0,
                        v: 8.0,
                        pos: [-4.0, 0.0, -1.0],
                        size: [4.0, 0.0, 2.0],
                        inflate: 0.0,
                        mirror: true,
                    }],
                    children: &[],
                },
            ],
        },
        AcPartSpec {
            name: "legs4",
            pivot: [0.0, 1.0, 3.0],
            rot: [0.0, 0.0, 0.0],
            boxes: &[AcBox {
                u: 0.0,
                v: 5.0,
                pos: [-3.0, 0.0, 0.0],
                size: [6.0, 3.0, 0.0],
                inflate: 0.0,
                mirror: false,
            }],
            children: &[],
        },
    ],
}];

static MODEL_TRIPODFISHMODEL_TEX: [f32; 2] = [64.0, 64.0];
static MODEL_TRIPODFISHMODEL: &[AcPartSpec] = &[AcPartSpec {
    name: "mainBody",
    pivot: [0.0, 22.0, -2.25],
    rot: [0.0, 0.0, 0.0],
    boxes: &[
        AcBox {
            u: 0.0,
            v: 0.0,
            pos: [-1.5, -3.0, -3.75],
            size: [3.0, 5.0, 11.0],
            inflate: 0.0,
            mirror: false,
        },
        AcBox {
            u: 26.0,
            v: 24.0,
            pos: [-1.5, -1.0, -7.75],
            size: [3.0, 3.0, 4.0],
            inflate: 0.0,
            mirror: false,
        },
    ],
    children: &[
        AcPartSpec {
            name: "dorsalfin",
            pivot: [0.0, -3.0, 1.25],
            rot: [0.0, 0.0, 0.0],
            boxes: &[AcBox {
                u: 0.0,
                v: 7.0,
                pos: [0.0, -5.0, -1.0],
                size: [0.0, 6.0, 9.0],
                inflate: 0.0,
                mirror: false,
            }],
            children: &[],
        },
        AcPartSpec {
            name: "bfin",
            pivot: [0.0, 2.0, 3.75],
            rot: [0.0, 0.0, 0.0],
            boxes: &[AcBox {
                u: 22.0,
                v: 10.0,
                pos: [0.0, -1.0, -1.5],
                size: [0.0, 5.0, 6.0],
                inflate: 0.0,
                mirror: false,
            }],
            children: &[],
        },
        AcPartSpec {
            name: "rpectoralFin",
            pivot: [-1.5, -2.0, -0.75],
            rot: [0.0, 0.0, 0.0],
            boxes: &[AcBox {
                u: 17.0,
                v: 0.0,
                pos: [-7.0, -9.0, 0.0],
                size: [7.0, 11.0, 0.0],
                inflate: 0.0,
                mirror: true,
            }],
            children: &[],
        },
        AcPartSpec {
            name: "lpectoralFin",
            pivot: [1.5, -2.0, -0.75],
            rot: [0.0, 0.0, 0.0],
            boxes: &[AcBox {
                u: 17.0,
                v: 0.0,
                pos: [0.0, -9.0, 0.0],
                size: [7.0, 11.0, 0.0],
                inflate: 0.0,
                mirror: false,
            }],
            children: &[],
        },
        AcPartSpec {
            name: "lpelvicFin",
            pivot: [1.5, 2.0, -0.25],
            rot: [0.0, 0.0, 0.0],
            boxes: &[],
            children: &[AcPartSpec {
                name: "cube_r1",
                pivot: [0.0, 0.0, 1.25],
                rot: [0.0, 0.0, -0.4363],
                boxes: &[AcBox {
                    u: 0.0,
                    v: 18.0,
                    pos: [0.0, -2.0, -1.75],
                    size: [0.0, 19.0, 4.0],
                    inflate: 0.0,
                    mirror: false,
                }],
                children: &[],
            }],
        },
        AcPartSpec {
            name: "rpelvicFin",
            pivot: [-1.5, 2.0, -0.25],
            rot: [0.0, 0.0, 0.0],
            boxes: &[],
            children: &[AcPartSpec {
                name: "cube_r2",
                pivot: [0.0, 0.0, 1.25],
                rot: [0.0, 0.0, 0.4363],
                boxes: &[AcBox {
                    u: 0.0,
                    v: 18.0,
                    pos: [0.0, -2.0, -1.75],
                    size: [0.0, 19.0, 4.0],
                    inflate: 0.0,
                    mirror: true,
                }],
                children: &[],
            }],
        },
        AcPartSpec {
            name: "tail",
            pivot: [0.0, -0.5, 6.75],
            rot: [0.0, 0.0, 0.0],
            boxes: &[AcBox {
                u: 10.0,
                v: 16.0,
                pos: [-1.0, -2.0, 0.5],
                size: [2.0, 4.0, 8.0],
                inflate: 0.0,
                mirror: false,
            }],
            children: &[
                AcPartSpec {
                    name: "ttailFin",
                    pivot: [0.0, -1.5, 8.5],
                    rot: [0.0, 0.0, 0.0],
                    boxes: &[AcBox {
                        u: 16.0,
                        v: 24.0,
                        pos: [0.0, -10.0, 0.0],
                        size: [0.0, 12.0, 4.0],
                        inflate: 0.0,
                        mirror: false,
                    }],
                    children: &[],
                },
                AcPartSpec {
                    name: "btailFin",
                    pivot: [0.0, 1.5, 8.5],
                    rot: [0.0, 0.0, 0.0],
                    boxes: &[AcBox {
                        u: 8.0,
                        v: 24.0,
                        pos: [-0.01, -1.0, 0.0],
                        size: [0.0, 17.0, 4.0],
                        inflate: 0.0,
                        mirror: false,
                    }],
                    children: &[],
                },
            ],
        },
    ],
}];

static MODEL_UNDERZEALOTMODEL_TEX: [f32; 2] = [128.0, 128.0];
static MODEL_UNDERZEALOTMODEL: &[AcPartSpec] = &[AcPartSpec {
    name: "root",
    pivot: [0.0, 24.0, 0.0],
    rot: [0.0, 0.0, 0.0],
    boxes: &[],
    children: &[
        AcPartSpec {
            name: "body",
            pivot: [0.0, -8.0, 1.0],
            rot: [0.0, 0.0, 0.0],
            boxes: &[
                AcBox {
                    u: 0.0,
                    v: 37.0,
                    pos: [-6.5, -7.0, -5.0],
                    size: [13.0, 11.0, 10.0],
                    inflate: 0.0,
                    mirror: false,
                },
                AcBox {
                    u: 0.0,
                    v: 0.0,
                    pos: [-6.5, -7.0, -5.0],
                    size: [13.0, 14.0, 10.0],
                    inflate: 0.25,
                    mirror: false,
                },
            ],
            children: &[
                AcPartSpec {
                    name: "rarm",
                    pivot: [-6.25, -6.0, -0.5],
                    rot: [0.0, 0.0, 0.0],
                    boxes: &[
                        AcBox {
                            u: 34.0,
                            v: 58.0,
                            pos: [-2.75, -1.0, -2.5],
                            size: [2.0, 9.0, 5.0],
                            inflate: 0.0,
                            mirror: true,
                        },
                        AcBox {
                            u: 59.0,
                            v: 62.0,
                            pos: [-2.75, 8.0, -2.5],
                            size: [2.0, 3.0, 5.0],
                            inflate: 0.0,
                            mirror: true,
                        },
                        AcBox {
                            u: 20.0,
                            v: 58.0,
                            pos: [-2.75, -1.0, -2.5],
                            size: [2.0, 9.0, 5.0],
                            inflate: 0.25,
                            mirror: true,
                        },
                    ],
                    children: &[],
                },
                AcPartSpec {
                    name: "larm",
                    pivot: [6.25, -6.0, -0.5],
                    rot: [0.0, 0.0, 0.0],
                    boxes: &[
                        AcBox {
                            u: 34.0,
                            v: 58.0,
                            pos: [0.75, -1.0, -2.5],
                            size: [2.0, 9.0, 5.0],
                            inflate: 0.0,
                            mirror: false,
                        },
                        AcBox {
                            u: 59.0,
                            v: 62.0,
                            pos: [0.75, 8.0, -2.5],
                            size: [2.0, 3.0, 5.0],
                            inflate: 0.0,
                            mirror: false,
                        },
                        AcBox {
                            u: 20.0,
                            v: 58.0,
                            pos: [0.75, -1.0, -2.5],
                            size: [2.0, 9.0, 5.0],
                            inflate: 0.25,
                            mirror: false,
                        },
                    ],
                    children: &[],
                },
                AcPartSpec {
                    name: "head",
                    pivot: [0.0, -7.0, -1.0],
                    rot: [0.0, 0.0, 0.0],
                    boxes: &[
                        AcBox {
                            u: 42.0,
                            v: 14.0,
                            pos: [-6.5, -7.25, -4.0],
                            size: [13.0, 7.0, 10.0],
                            inflate: 0.24,
                            mirror: false,
                        },
                        AcBox {
                            u: 46.0,
                            v: 31.0,
                            pos: [-6.5, -7.0, -4.0],
                            size: [13.0, 7.0, 10.0],
                            inflate: 0.0,
                            mirror: false,
                        },
                    ],
                    children: &[
                        AcPartSpec {
                            name: "cube_r1",
                            pivot: [2.99, -7.49, 6.24],
                            rot: [-0.7854, 0.0, 0.0],
                            boxes: &[AcBox {
                                u: 46.0,
                                v: 0.0,
                                pos: [-6.5, 0.25, 0.25],
                                size: [7.0, 4.0, 7.0],
                                inflate: 0.25,
                                mirror: false,
                            }],
                            children: &[],
                        },
                        AcPartSpec {
                            name: "nose",
                            pivot: [0.0, -5.0, -3.75],
                            rot: [0.0, 0.0, 0.0],
                            boxes: &[
                                AcBox {
                                    u: 42.0,
                                    v: 31.0,
                                    pos: [-2.5, -1.0, -2.25],
                                    size: [5.0, 2.0, 2.0],
                                    inflate: 0.0,
                                    mirror: false,
                                },
                                AcBox {
                                    u: 46.0,
                                    v: 48.0,
                                    pos: [-7.0, -5.0, -1.25],
                                    size: [14.0, 11.0, 0.0],
                                    inflate: 0.0,
                                    mirror: false,
                                },
                            ],
                            children: &[],
                        },
                    ],
                },
            ],
        },
        AcPartSpec {
            name: "rleg",
            pivot: [-3.5, -4.0, 1.0],
            rot: [0.0, 0.0, 0.0],
            boxes: &[AcBox {
                u: 74.0,
                v: 0.0,
                pos: [-2.0, 0.0, -2.0],
                size: [4.0, 4.0, 4.0],
                inflate: 0.0,
                mirror: true,
            }],
            children: &[],
        },
        AcPartSpec {
            name: "lleg",
            pivot: [3.5, -4.0, 1.0],
            rot: [0.0, 0.0, 0.0],
            boxes: &[AcBox {
                u: 74.0,
                v: 0.0,
                pos: [-2.0, 0.0, -2.0],
                size: [4.0, 4.0, 4.0],
                inflate: 0.0,
                mirror: false,
            }],
            children: &[],
        },
    ],
}];

static MODEL_VALLUMRAPTORMODEL_TEX: [f32; 2] = [64.0, 64.0];
static MODEL_VALLUMRAPTORMODEL: &[AcPartSpec] = &[AcPartSpec {
    name: "body",
    pivot: [0.0, 10.5, -1.0],
    rot: [0.0, 0.0, 0.0],
    boxes: &[AcBox {
        u: 0.0,
        v: 0.0,
        pos: [-3.5, -3.5, -6.0],
        size: [7.0, 7.0, 12.0],
        inflate: 0.0,
        mirror: false,
    }],
    children: &[
        AcPartSpec {
            name: "lleg",
            pivot: [3.0, 0.5, 2.5],
            rot: [0.0, 0.0, 0.0],
            boxes: &[AcBox {
                u: 34.0,
                v: 14.0,
                pos: [-1.5, -2.0, -3.5],
                size: [4.0, 8.0, 5.0],
                inflate: 0.0,
                mirror: true,
            }],
            children: &[AcPartSpec {
                name: "lleg2",
                pivot: [0.5, 4.5, 1.0],
                rot: [0.0, 0.0, 0.0],
                boxes: &[AcBox {
                    u: 0.0,
                    v: 48.0,
                    pos: [-1.0, -0.5, -0.5],
                    size: [2.0, 9.0, 2.0],
                    inflate: 0.0,
                    mirror: true,
                }],
                children: &[AcPartSpec {
                    name: "lfoot",
                    pivot: [0.0, 8.5, 0.5],
                    rot: [0.0, 0.0, 0.0],
                    boxes: &[AcBox {
                        u: 20.0,
                        v: 0.0,
                        pos: [-2.5, 0.0, -5.0],
                        size: [5.0, 0.0, 6.0],
                        inflate: 0.0,
                        mirror: true,
                    }],
                    children: &[AcPartSpec {
                        name: "lclaw",
                        pivot: [-2.0, 0.0, -3.0],
                        rot: [0.0, 0.0, 0.0],
                        boxes: &[AcBox {
                            u: 21.0,
                            v: 34.0,
                            pos: [0.0, -5.0, -4.0],
                            size: [0.0, 5.0, 5.0],
                            inflate: 0.0,
                            mirror: true,
                        }],
                        children: &[],
                    }],
                }],
            }],
        },
        AcPartSpec {
            name: "rleg",
            pivot: [-3.0, 0.5, 2.5],
            rot: [0.0, 0.0, 0.0],
            boxes: &[AcBox {
                u: 34.0,
                v: 14.0,
                pos: [-2.5, -2.0, -3.5],
                size: [4.0, 8.0, 5.0],
                inflate: 0.0,
                mirror: false,
            }],
            children: &[AcPartSpec {
                name: "rleg2",
                pivot: [-0.5, 4.75, 1.0],
                rot: [0.0, 0.0, 0.0],
                boxes: &[AcBox {
                    u: 0.0,
                    v: 48.0,
                    pos: [-1.0, -0.75, -0.5],
                    size: [2.0, 9.0, 2.0],
                    inflate: 0.0,
                    mirror: false,
                }],
                children: &[AcPartSpec {
                    name: "rfoot",
                    pivot: [0.0, 8.25, 0.5],
                    rot: [0.0, 0.0, 0.0],
                    boxes: &[AcBox {
                        u: 20.0,
                        v: 0.0,
                        pos: [-2.5, 0.0, -5.0],
                        size: [5.0, 0.0, 6.0],
                        inflate: 0.0,
                        mirror: false,
                    }],
                    children: &[AcPartSpec {
                        name: "rclaw",
                        pivot: [2.0, 0.0, -3.0],
                        rot: [0.0, 0.0, 0.0],
                        boxes: &[AcBox {
                            u: 21.0,
                            v: 34.0,
                            pos: [0.0, -5.0, -4.0],
                            size: [0.0, 5.0, 5.0],
                            inflate: 0.0,
                            mirror: false,
                        }],
                        children: &[],
                    }],
                }],
            }],
        },
        AcPartSpec {
            name: "larm",
            pivot: [3.0, 2.5, -3.0],
            rot: [0.0, 0.0, 0.0],
            boxes: &[
                AcBox {
                    u: 8.0,
                    v: 48.0,
                    pos: [-0.5, -1.0, -1.0],
                    size: [2.0, 6.0, 2.0],
                    inflate: 0.0,
                    mirror: true,
                },
                AcBox {
                    u: 44.0,
                    v: 0.0,
                    pos: [-0.5, 2.0, -4.0],
                    size: [2.0, 3.0, 3.0],
                    inflate: 0.0,
                    mirror: true,
                },
            ],
            children: &[
                AcPartSpec {
                    name: "lhand",
                    pivot: [1.5, 3.5, -4.0],
                    rot: [0.0, 0.0, 0.0],
                    boxes: &[AcBox {
                        u: 0.0,
                        v: 28.0,
                        pos: [-4.0, -1.5, -3.0],
                        size: [4.0, 3.0, 3.0],
                        inflate: 0.0,
                        mirror: true,
                    }],
                    children: &[],
                },
                AcPartSpec {
                    name: "lquill",
                    pivot: [0.5, 5.0, -0.5],
                    rot: [0.0, 0.0, 0.0],
                    boxes: &[AcBox {
                        u: 16.0,
                        v: 47.0,
                        pos: [0.0, 0.0, -3.5],
                        size: [0.0, 3.0, 7.0],
                        inflate: 0.0,
                        mirror: true,
                    }],
                    children: &[],
                },
            ],
        },
        AcPartSpec {
            name: "rarm",
            pivot: [-3.0, 2.5, -3.0],
            rot: [0.0, 0.0, 0.0],
            boxes: &[
                AcBox {
                    u: 8.0,
                    v: 48.0,
                    pos: [-1.5, -1.0, -1.0],
                    size: [2.0, 6.0, 2.0],
                    inflate: 0.0,
                    mirror: false,
                },
                AcBox {
                    u: 44.0,
                    v: 0.0,
                    pos: [-1.5, 2.0, -4.0],
                    size: [2.0, 3.0, 3.0],
                    inflate: 0.0,
                    mirror: false,
                },
            ],
            children: &[
                AcPartSpec {
                    name: "rhand",
                    pivot: [-1.5, 3.5, -4.0],
                    rot: [0.0, 0.0, 0.0],
                    boxes: &[AcBox {
                        u: 0.0,
                        v: 28.0,
                        pos: [0.0, -1.5, -3.0],
                        size: [4.0, 3.0, 3.0],
                        inflate: 0.0,
                        mirror: false,
                    }],
                    children: &[],
                },
                AcPartSpec {
                    name: "rquill",
                    pivot: [-0.5, 5.0, -0.5],
                    rot: [0.0, 0.0, 0.0],
                    boxes: &[AcBox {
                        u: 16.0,
                        v: 47.0,
                        pos: [0.0, 0.0, -3.5],
                        size: [0.0, 3.0, 7.0],
                        inflate: 0.0,
                        mirror: true,
                    }],
                    children: &[],
                },
            ],
        },
        AcPartSpec {
            name: "neck",
            pivot: [0.0, -1.5, -5.0],
            rot: [0.0, 0.0, 0.0],
            boxes: &[AcBox {
                u: 47.0,
                v: 22.0,
                pos: [-1.5, -8.0, -3.0],
                size: [3.0, 9.0, 5.0],
                inflate: 0.0,
                mirror: false,
            }],
            children: &[
                AcPartSpec {
                    name: "head",
                    pivot: [0.0, -8.0, -1.0],
                    rot: [0.0, 0.0, 0.0],
                    boxes: &[
                        AcBox {
                            u: 0.0,
                            v: 0.0,
                            pos: [-1.0, -4.0, -7.0],
                            size: [2.0, 4.0, 4.0],
                            inflate: 0.0,
                            mirror: false,
                        },
                        AcBox {
                            u: 50.0,
                            v: 8.0,
                            pos: [-1.0, -6.0, -8.0],
                            size: [2.0, 6.0, 5.0],
                            inflate: 0.0,
                            mirror: false,
                        },
                        AcBox {
                            u: -9.0,
                            v: 39.0,
                            pos: [-2.0, 2.0, -8.0],
                            size: [4.0, 0.0, 9.0],
                            inflate: 0.0,
                            mirror: false,
                        },
                        AcBox {
                            u: 46.0,
                            v: 56.0,
                            pos: [-2.5, 0.0, -2.0],
                            size: [5.0, 4.0, 4.0],
                            inflate: 0.0,
                            mirror: false,
                        },
                        AcBox {
                            u: 26.0,
                            v: 54.0,
                            pos: [-2.0, 0.0, -8.0],
                            size: [4.0, 4.0, 6.0],
                            inflate: 0.0,
                            mirror: false,
                        },
                    ],
                    children: &[AcPartSpec {
                        name: "jaw",
                        pivot: [0.0, 2.0, -1.5],
                        rot: [0.0, 0.0, 0.0],
                        boxes: &[
                            AcBox {
                                u: 30.0,
                                v: 4.0,
                                pos: [-1.5, 0.0, -6.0],
                                size: [3.0, 2.0, 6.0],
                                inflate: 0.0,
                                mirror: false,
                            },
                            AcBox {
                                u: 2.0,
                                v: 57.0,
                                pos: [-1.5, -1.0, -6.0],
                                size: [3.0, 1.0, 6.0],
                                inflate: 0.0,
                                mirror: false,
                            },
                        ],
                        children: &[],
                    }],
                },
                AcPartSpec {
                    name: "headquill",
                    pivot: [0.0, -8.0, 2.0],
                    rot: [0.0, 0.0, 0.0],
                    boxes: &[AcBox {
                        u: 46.0,
                        v: 27.0,
                        pos: [0.0, -5.0, -5.0],
                        size: [0.0, 14.0, 9.0],
                        inflate: 0.0,
                        mirror: false,
                    }],
                    children: &[],
                },
            ],
        },
        AcPartSpec {
            name: "tail",
            pivot: [0.0, -2.25, 5.0],
            rot: [0.0, 0.0, 0.0],
            boxes: &[AcBox {
                u: 16.0,
                v: 19.0,
                pos: [-1.5, -1.25, 1.0],
                size: [3.0, 3.0, 12.0],
                inflate: 0.0,
                mirror: false,
            }],
            children: &[
                AcPartSpec {
                    name: "tailTip",
                    pivot: [0.0, 0.25, 13.0],
                    rot: [0.0, 0.0, 0.0],
                    boxes: &[AcBox {
                        u: 0.0,
                        v: 5.0,
                        pos: [0.0, -7.5, 0.0],
                        size: [0.0, 9.0, 14.0],
                        inflate: 0.0,
                        mirror: false,
                    }],
                    children: &[],
                },
                AcPartSpec {
                    name: "tailQuill",
                    pivot: [0.0, -1.25, 7.0],
                    rot: [0.0, 0.0, 0.0],
                    boxes: &[AcBox {
                        u: 18.0,
                        v: 36.0,
                        pos: [0.0, -5.0, -6.0],
                        size: [0.0, 6.0, 12.0],
                        inflate: 0.0,
                        mirror: false,
                    }],
                    children: &[],
                },
            ],
        },
    ],
}];

static MODEL_VESPERMODEL_TEX: [f32; 2] = [128.0, 128.0];
static MODEL_VESPERMODEL: &[AcPartSpec] = &[AcPartSpec {
    name: "root",
    pivot: [0.0, 24.0, 0.0],
    rot: [0.0, 0.0, 0.0],
    boxes: &[],
    children: &[
        AcPartSpec {
            name: "torso",
            pivot: [0.0, -10.0, 0.5],
            rot: [0.0, 0.0, 0.0],
            boxes: &[AcBox {
                u: 30.0,
                v: 44.0,
                pos: [-3.5, -4.0, -2.5],
                size: [7.0, 8.0, 5.0],
                inflate: 0.0,
                mirror: false,
            }],
            children: &[],
        },
        AcPartSpec {
            name: "lleg",
            pivot: [2.5, -6.3431, -2.0],
            rot: [0.0, 0.0, 0.0],
            boxes: &[],
            children: &[
                AcPartSpec {
                    name: "cube_r1",
                    pivot: [0.0, 0.3431, 0.0],
                    rot: [0.7854, 0.0, 0.0],
                    boxes: &[AcBox {
                        u: 68.0,
                        v: 32.0,
                        pos: [-2.0, 0.0, -4.0],
                        size: [3.0, 4.0, 4.0],
                        inflate: 0.0,
                        mirror: true,
                    }],
                    children: &[],
                },
                AcPartSpec {
                    name: "lfoot",
                    pivot: [0.0, 6.0, 0.0],
                    rot: [0.0, 0.0, 0.0],
                    boxes: &[AcBox {
                        u: 68.0,
                        v: 26.0,
                        pos: [-1.5, 0.0, -5.0],
                        size: [3.0, 1.0, 5.0],
                        inflate: 0.0,
                        mirror: true,
                    }],
                    children: &[],
                },
            ],
        },
        AcPartSpec {
            name: "rleg",
            pivot: [-2.5, -6.3431, -2.0],
            rot: [0.0, 0.0, 0.0],
            boxes: &[],
            children: &[
                AcPartSpec {
                    name: "cube_r2",
                    pivot: [0.0, 0.3431, 0.0],
                    rot: [0.7854, 0.0, 0.0],
                    boxes: &[AcBox {
                        u: 68.0,
                        v: 32.0,
                        pos: [-1.0, 0.0, -4.0],
                        size: [3.0, 4.0, 4.0],
                        inflate: 0.0,
                        mirror: false,
                    }],
                    children: &[],
                },
                AcPartSpec {
                    name: "rfoot",
                    pivot: [0.0, 6.0, 0.0],
                    rot: [0.0, 0.0, 0.0],
                    boxes: &[AcBox {
                        u: 68.0,
                        v: 26.0,
                        pos: [-1.5, 0.0, -5.0],
                        size: [3.0, 1.0, 5.0],
                        inflate: 0.0,
                        mirror: false,
                    }],
                    children: &[],
                },
            ],
        },
        AcPartSpec {
            name: "head",
            pivot: [0.0, -12.5, 1.0],
            rot: [0.0, 0.0, 0.0],
            boxes: &[
                AcBox {
                    u: 0.0,
                    v: 0.0,
                    pos: [-6.5, -12.5, -10.0],
                    size: [13.0, 13.0, 13.0],
                    inflate: 0.0,
                    mirror: false,
                },
                AcBox {
                    u: 0.0,
                    v: 44.0,
                    pos: [-6.5, -12.5, 3.0],
                    size: [13.0, 13.0, 2.0],
                    inflate: 0.0,
                    mirror: false,
                },
            ],
            children: &[
                AcPartSpec {
                    name: "cube_r3",
                    pivot: [-6.5, -6.0, -10.0],
                    rot: [0.0, 1.309, 0.0],
                    boxes: &[AcBox {
                        u: 32.0,
                        v: 67.0,
                        pos: [-5.0, -6.5, 0.0],
                        size: [5.0, 13.0, 0.0],
                        inflate: 0.0,
                        mirror: true,
                    }],
                    children: &[],
                },
                AcPartSpec {
                    name: "cube_r4",
                    pivot: [-6.5, -6.0, -3.0],
                    rot: [0.0, 1.309, 0.0],
                    boxes: &[AcBox {
                        u: 32.0,
                        v: 67.0,
                        pos: [-5.0, -6.5, 0.0],
                        size: [5.0, 13.0, 0.0],
                        inflate: 0.0,
                        mirror: true,
                    }],
                    children: &[],
                },
                AcPartSpec {
                    name: "cube_r5",
                    pivot: [0.0, 0.5, -3.0],
                    rot: [1.309, 0.0, 0.0],
                    boxes: &[AcBox {
                        u: 52.0,
                        v: 17.0,
                        pos: [-6.5, 0.0, 0.0],
                        size: [13.0, 5.0, 0.0],
                        inflate: 0.0,
                        mirror: false,
                    }],
                    children: &[],
                },
                AcPartSpec {
                    name: "cube_r6",
                    pivot: [0.0, 0.5, -10.0],
                    rot: [1.309, 0.0, 0.0],
                    boxes: &[AcBox {
                        u: 52.0,
                        v: 17.0,
                        pos: [-6.5, 0.0, 0.0],
                        size: [13.0, 5.0, 0.0],
                        inflate: 0.0,
                        mirror: false,
                    }],
                    children: &[],
                },
                AcPartSpec {
                    name: "cube_r7",
                    pivot: [6.5, -6.0, -3.0],
                    rot: [0.0, -1.309, 0.0],
                    boxes: &[AcBox {
                        u: 32.0,
                        v: 67.0,
                        pos: [0.0, -6.5, 0.0],
                        size: [5.0, 13.0, 0.0],
                        inflate: 0.0,
                        mirror: false,
                    }],
                    children: &[],
                },
                AcPartSpec {
                    name: "cube_r8",
                    pivot: [6.5, -6.0, -10.0],
                    rot: [0.0, -1.309, 0.0],
                    boxes: &[AcBox {
                        u: 32.0,
                        v: 67.0,
                        pos: [0.0, -6.5, 0.0],
                        size: [5.0, 13.0, 0.0],
                        inflate: 0.0,
                        mirror: false,
                    }],
                    children: &[],
                },
                AcPartSpec {
                    name: "cube_r9",
                    pivot: [0.0, -12.5, -10.0],
                    rot: [-1.309, 0.0, 0.0],
                    boxes: &[AcBox {
                        u: 26.0,
                        v: 62.0,
                        pos: [-6.5, -5.0, 0.0],
                        size: [13.0, 5.0, 0.0],
                        inflate: 0.0,
                        mirror: false,
                    }],
                    children: &[],
                },
                AcPartSpec {
                    name: "cube_r10",
                    pivot: [0.0, -12.5, -3.0],
                    rot: [-1.309, 0.0, 0.0],
                    boxes: &[AcBox {
                        u: 26.0,
                        v: 62.0,
                        pos: [-6.5, -5.0, 0.0],
                        size: [13.0, 5.0, 0.0],
                        inflate: 0.0,
                        mirror: false,
                    }],
                    children: &[],
                },
                AcPartSpec {
                    name: "nose",
                    pivot: [0.0, -4.0, -9.5],
                    rot: [0.0, 0.0, 0.0],
                    boxes: &[
                        AcBox {
                            u: 49.0,
                            v: 52.0,
                            pos: [-3.5, -2.75, -2.5],
                            size: [7.0, 5.0, 5.0],
                            inflate: 0.0,
                            mirror: false,
                        },
                        AcBox {
                            u: 66.0,
                            v: 62.0,
                            pos: [-3.5, -13.75, -2.5],
                            size: [7.0, 11.0, 0.0],
                            inflate: 0.0,
                            mirror: false,
                        },
                        AcBox {
                            u: 66.0,
                            v: 8.0,
                            pos: [-2.5, 2.25, -2.24],
                            size: [5.0, 2.0, 5.0],
                            inflate: 0.0,
                            mirror: false,
                        },
                    ],
                    children: &[
                        AcPartSpec {
                            name: "cube_r11",
                            pivot: [-7.1955, 4.25, -4.0307],
                            rot: [0.0, -0.3927, 0.0],
                            boxes: &[AcBox {
                                u: 57.0,
                                v: 22.0,
                                pos: [0.0, -2.0, 0.0],
                                size: [6.0, 4.0, 0.0],
                                inflate: 0.0,
                                mirror: true,
                            }],
                            children: &[],
                        },
                        AcPartSpec {
                            name: "cube_r12",
                            pivot: [7.1955, 4.25, -4.0307],
                            rot: [0.0, 0.3927, 0.0],
                            boxes: &[AcBox {
                                u: 57.0,
                                v: 22.0,
                                pos: [-6.0, -2.0, 0.0],
                                size: [6.0, 4.0, 0.0],
                                inflate: 0.0,
                                mirror: false,
                            }],
                            children: &[],
                        },
                        AcPartSpec {
                            name: "cube_r13",
                            pivot: [3.5, -5.75, -2.5],
                            rot: [0.0, 0.3927, 0.0],
                            boxes: &[AcBox {
                                u: 0.0,
                                v: 64.0,
                                pos: [0.0, -8.0, 0.0],
                                size: [7.0, 16.0, 0.0],
                                inflate: 0.0,
                                mirror: false,
                            }],
                            children: &[],
                        },
                        AcPartSpec {
                            name: "cube_r14",
                            pivot: [-3.5, -5.75, -2.5],
                            rot: [0.0, -0.3927, 0.0],
                            boxes: &[AcBox {
                                u: 0.0,
                                v: 64.0,
                                pos: [-7.0, -8.0, 0.0],
                                size: [7.0, 16.0, 0.0],
                                inflate: 0.0,
                                mirror: true,
                            }],
                            children: &[],
                        },
                        AcPartSpec {
                            name: "jaw",
                            pivot: [0.0, 2.25, -0.245],
                            rot: [0.0, 0.0, 0.0],
                            boxes: &[AcBox {
                                u: 14.0,
                                v: 67.0,
                                pos: [-3.0, -1.0, -2.005],
                                size: [6.0, 3.0, 3.0],
                                inflate: 0.0,
                                mirror: false,
                            }],
                            children: &[],
                        },
                    ],
                },
                AcPartSpec {
                    name: "lear",
                    pivot: [5.5, -9.5, -10.0],
                    rot: [0.0, 0.0, 0.0],
                    boxes: &[AcBox {
                        u: 52.0,
                        v: 62.0,
                        pos: [-3.0, -13.0, -1.0],
                        size: [6.0, 15.0, 1.0],
                        inflate: 0.0,
                        mirror: true,
                    }],
                    children: &[],
                },
                AcPartSpec {
                    name: "rear",
                    pivot: [-5.5, -9.5, -10.0],
                    rot: [0.0, 0.0, 0.0],
                    boxes: &[AcBox {
                        u: 52.0,
                        v: 62.0,
                        pos: [-3.0, -13.0, -1.0],
                        size: [6.0, 15.0, 1.0],
                        inflate: 0.0,
                        mirror: false,
                    }],
                    children: &[],
                },
            ],
        },
        AcPartSpec {
            name: "lwing",
            pivot: [3.0, -10.75, 0.5],
            rot: [0.0, 0.0, 0.0],
            boxes: &[
                AcBox {
                    u: 0.0,
                    v: 26.0,
                    pos: [-2.5, 0.75, 0.0],
                    size: [25.0, 18.0, 0.0],
                    inflate: 0.0,
                    mirror: false,
                },
                AcBox {
                    u: 39.0,
                    v: 4.0,
                    pos: [0.5, -1.25, -1.0],
                    size: [17.0, 2.0, 2.0],
                    inflate: 0.0,
                    mirror: false,
                },
            ],
            children: &[
                AcPartSpec {
                    name: "lfinger",
                    pivot: [16.5, -0.75, 0.0],
                    rot: [0.0, 0.0, 0.0],
                    boxes: &[
                        AcBox {
                            u: 42.0,
                            v: 67.0,
                            pos: [-1.0, -4.5, -0.5],
                            size: [2.0, 5.0, 1.0],
                            inflate: 0.0,
                            mirror: false,
                        },
                        AcBox {
                            u: 39.0,
                            v: 8.0,
                            pos: [-1.0, -7.5, -0.5],
                            size: [2.0, 3.0, 1.0],
                            inflate: 0.0,
                            mirror: false,
                        },
                    ],
                    children: &[],
                },
                AcPartSpec {
                    name: "lwingTip",
                    pivot: [17.5, -0.25, 0.005],
                    rot: [0.0, 0.0, 0.0],
                    boxes: &[
                        AcBox {
                            u: 39.0,
                            v: 0.0,
                            pos: [0.0, -1.0, -1.005],
                            size: [17.0, 2.0, 2.0],
                            inflate: 0.0,
                            mirror: false,
                        },
                        AcBox {
                            u: 0.0,
                            v: 80.0,
                            pos: [-11.0, -1.0, 0.005],
                            size: [43.0, 28.0, 0.0],
                            inflate: 0.0,
                            mirror: false,
                        },
                        AcBox {
                            u: 0.0,
                            v: 80.0,
                            pos: [-11.0, -1.0, -0.015],
                            size: [43.0, 28.0, 0.0],
                            inflate: 0.0,
                            mirror: false,
                        },
                    ],
                    children: &[],
                },
            ],
        },
        AcPartSpec {
            name: "rwing",
            pivot: [-3.0, -10.75, 0.5],
            rot: [0.0, 0.0, 0.0],
            boxes: &[
                AcBox {
                    u: 0.0,
                    v: 26.0,
                    pos: [-22.5, 0.75, 0.0],
                    size: [25.0, 18.0, 0.0],
                    inflate: 0.0,
                    mirror: true,
                },
                AcBox {
                    u: 39.0,
                    v: 4.0,
                    pos: [-17.5, -1.25, -1.0],
                    size: [17.0, 2.0, 2.0],
                    inflate: 0.0,
                    mirror: true,
                },
            ],
            children: &[
                AcPartSpec {
                    name: "rfinger",
                    pivot: [-16.5, -0.75, 0.0],
                    rot: [0.0, 0.0, 0.0],
                    boxes: &[
                        AcBox {
                            u: 42.0,
                            v: 67.0,
                            pos: [-1.0, -4.5, -0.5],
                            size: [2.0, 5.0, 1.0],
                            inflate: 0.0,
                            mirror: true,
                        },
                        AcBox {
                            u: 39.0,
                            v: 8.0,
                            pos: [-1.0, -7.5, -0.5],
                            size: [2.0, 3.0, 1.0],
                            inflate: 0.0,
                            mirror: true,
                        },
                    ],
                    children: &[],
                },
                AcPartSpec {
                    name: "rwingTip",
                    pivot: [-17.5, -0.25, 0.005],
                    rot: [0.0, 0.0, 0.0],
                    boxes: &[
                        AcBox {
                            u: 39.0,
                            v: 0.0,
                            pos: [-17.0, -1.0, -1.005],
                            size: [17.0, 2.0, 2.0],
                            inflate: 0.0,
                            mirror: true,
                        },
                        AcBox {
                            u: 0.0,
                            v: 80.0,
                            pos: [-32.0, -1.0, 0.005],
                            size: [43.0, 28.0, 0.0],
                            inflate: 0.0,
                            mirror: true,
                        },
                        AcBox {
                            u: 0.0,
                            v: 80.0,
                            pos: [-32.0, -1.0, -0.015],
                            size: [43.0, 28.0, 0.0],
                            inflate: 0.0,
                            mirror: true,
                        },
                    ],
                    children: &[],
                },
            ],
        },
        AcPartSpec {
            name: "tail",
            pivot: [0.0, -6.0, 3.0],
            rot: [0.0, 0.0, 0.0],
            boxes: &[AcBox {
                u: 43.0,
                v: 8.0,
                pos: [-3.5, 0.0, 0.0],
                size: [7.0, 0.0, 9.0],
                inflate: 0.0,
                mirror: false,
            }],
            children: &[],
        },
    ],
}];

static MODEL_WATCHERMODEL_TEX: [f32; 2] = [128.0, 128.0];
static MODEL_WATCHERMODEL: &[AcPartSpec] = &[AcPartSpec {
    name: "root",
    pivot: [0.0, -2.0, 0.0],
    rot: [0.0, 3.1416, 0.0],
    boxes: &[],
    children: &[
        AcPartSpec {
            name: "body",
            pivot: [0.0, 5.125, -0.5],
            rot: [0.0, 0.0, 0.0],
            boxes: &[
                AcBox {
                    u: 67.0,
                    v: 61.0,
                    pos: [-4.0, -5.125, -2.5],
                    size: [8.0, 12.0, 5.0],
                    inflate: 0.0,
                    mirror: false,
                },
                AcBox {
                    u: 27.0,
                    v: 22.0,
                    pos: [-5.0, -5.875, -3.5],
                    size: [10.0, 22.0, 7.0],
                    inflate: 0.25,
                    mirror: false,
                },
            ],
            children: &[
                AcPartSpec {
                    name: "larm",
                    pivot: [-5.1667, -4.4583, 0.0],
                    rot: [0.0, 0.0, 0.0],
                    boxes: &[
                        AcBox {
                            u: 16.0,
                            v: 61.0,
                            pos: [-4.3333, -0.6667, -3.0],
                            size: [4.0, 5.0, 6.0],
                            inflate: 0.25,
                            mirror: false,
                        },
                        AcBox {
                            u: 56.0,
                            v: 46.0,
                            pos: [-3.3333, 0.3333, -2.5],
                            size: [3.0, 15.0, 5.0],
                            inflate: 0.24,
                            mirror: false,
                        },
                        AcBox {
                            u: 36.0,
                            v: 65.0,
                            pos: [-3.3333, 15.3333, -2.5],
                            size: [3.0, 4.0, 5.0],
                            inflate: 0.0,
                            mirror: false,
                        },
                    ],
                    children: &[],
                },
                AcPartSpec {
                    name: "rarm",
                    pivot: [5.1667, -4.4583, 0.0],
                    rot: [0.0, 0.0, 0.0],
                    boxes: &[
                        AcBox {
                            u: 16.0,
                            v: 61.0,
                            pos: [0.3333, -0.6667, -3.0],
                            size: [4.0, 5.0, 6.0],
                            inflate: 0.25,
                            mirror: true,
                        },
                        AcBox {
                            u: 56.0,
                            v: 46.0,
                            pos: [0.3333, 0.3333, -2.5],
                            size: [3.0, 15.0, 5.0],
                            inflate: 0.24,
                            mirror: true,
                        },
                        AcBox {
                            u: 36.0,
                            v: 65.0,
                            pos: [0.3333, 15.3333, -2.5],
                            size: [3.0, 4.0, 5.0],
                            inflate: 0.0,
                            mirror: true,
                        },
                    ],
                    children: &[],
                },
                AcPartSpec {
                    name: "head",
                    pivot: [0.0, -5.125, 0.5],
                    rot: [0.0, 0.0, 0.0],
                    boxes: &[
                        AcBox {
                            u: 72.0,
                            v: 45.0,
                            pos: [-4.0, -9.0, -4.0],
                            size: [8.0, 9.0, 7.0],
                            inflate: 0.0,
                            mirror: false,
                        },
                        AcBox {
                            u: 34.0,
                            v: 0.0,
                            pos: [-5.0, -10.0, -4.0],
                            size: [10.0, 9.0, 7.0],
                            inflate: 0.26,
                            mirror: false,
                        },
                    ],
                    children: &[
                        AcPartSpec {
                            name: "cube_r1",
                            pivot: [0.0, -10.25, -4.25],
                            rot: [0.7854, 0.0, 0.0],
                            boxes: &[AcBox {
                                u: 54.0,
                                v: 16.0,
                                pos: [-2.0, 0.25, -7.25],
                                size: [4.0, 4.0, 7.0],
                                inflate: 0.25,
                                mirror: false,
                            }],
                            children: &[],
                        },
                        AcPartSpec {
                            name: "rwing",
                            pivot: [0.0, -5.0, 3.0],
                            rot: [0.0, 0.0, 0.0],
                            boxes: &[],
                            children: &[AcPartSpec {
                                name: "cube_r2",
                                pivot: [0.0, 0.0, 0.0],
                                rot: [0.0, 1.1781, 0.0],
                                boxes: &[AcBox {
                                    u: 0.0,
                                    v: 18.0,
                                    pos: [0.0, -9.0, 0.0],
                                    size: [0.0, 17.0, 11.0],
                                    inflate: 0.0,
                                    mirror: false,
                                }],
                                children: &[],
                            }],
                        },
                        AcPartSpec {
                            name: "lwing",
                            pivot: [0.0, -5.0, 3.0],
                            rot: [0.0, 0.0, 0.0],
                            boxes: &[],
                            children: &[AcPartSpec {
                                name: "cube_r3",
                                pivot: [0.0, 0.0, 0.0],
                                rot: [0.0, -1.1781, 0.0],
                                boxes: &[AcBox {
                                    u: 0.0,
                                    v: 18.0,
                                    pos: [0.0, -9.0, 0.0],
                                    size: [0.0, 17.0, 11.0],
                                    inflate: 0.0,
                                    mirror: true,
                                }],
                                children: &[],
                            }],
                        },
                        AcPartSpec {
                            name: "lhorn",
                            pivot: [5.25, -6.0, 0.0],
                            rot: [0.0, 0.0, 0.0],
                            boxes: &[AcBox {
                                u: 0.0,
                                v: 61.0,
                                pos: [0.0, -11.0, 0.0],
                                size: [8.0, 15.0, 0.0],
                                inflate: 0.0,
                                mirror: true,
                            }],
                            children: &[],
                        },
                        AcPartSpec {
                            name: "rhorn",
                            pivot: [-5.25, -6.0, 0.0],
                            rot: [0.0, 0.0, 0.0],
                            boxes: &[AcBox {
                                u: 0.0,
                                v: 61.0,
                                pos: [-8.0, -11.0, 0.0],
                                size: [8.0, 15.0, 0.0],
                                inflate: 0.0,
                                mirror: false,
                            }],
                            children: &[],
                        },
                    ],
                },
            ],
        },
        AcPartSpec {
            name: "rleg",
            pivot: [2.5, 11.5, -0.5],
            rot: [0.0, 0.0, 0.0],
            boxes: &[AcBox {
                u: 61.0,
                v: 27.0,
                pos: [-1.5, -0.5, -1.5],
                size: [3.0, 15.0, 3.0],
                inflate: 0.0,
                mirror: true,
            }],
            children: &[],
        },
        AcPartSpec {
            name: "lleg",
            pivot: [-2.5, 11.5, -0.5],
            rot: [0.0, 0.0, 0.0],
            boxes: &[AcBox {
                u: 61.0,
                v: 27.0,
                pos: [-1.5, -0.5, -1.5],
                size: [3.0, 15.0, 3.0],
                inflate: 0.0,
                mirror: false,
            }],
            children: &[],
        },
    ],
}];

static MODEL_WATERBOLTMODEL_TEX: [f32; 2] = [64.0, 64.0];
static MODEL_WATERBOLTMODEL: &[AcPartSpec] = &[AcPartSpec {
    name: "bb_main",
    pivot: [0.0, 0.0, 0.0],
    rot: [0.0, 0.0, 0.0],
    boxes: &[
        AcBox {
            u: 0.0,
            v: 24.0,
            pos: [-3.0, -3.0, -8.0],
            size: [6.0, 6.0, 11.0],
            inflate: 0.0,
            mirror: false,
        },
        AcBox {
            u: 0.0,
            v: 0.0,
            pos: [0.0, -3.0, -5.0],
            size: [0.0, 6.0, 18.0],
            inflate: 0.0,
            mirror: false,
        },
        AcBox {
            u: 38.0,
            v: -11.0,
            pos: [0.0, 3.0, -8.0],
            size: [0.0, 6.0, 11.0],
            inflate: 0.0,
            mirror: false,
        },
    ],
    children: &[
        AcPartSpec {
            name: "cube_r1",
            pivot: [0.0, -3.0, 4.0],
            rot: [0.0, 0.0, 1.5708],
            boxes: &[AcBox {
                u: 0.0,
                v: 0.0,
                pos: [3.0, -3.0, -9.0],
                size: [0.0, 6.0, 18.0],
                inflate: 0.0,
                mirror: false,
            }],
            children: &[],
        },
        AcPartSpec {
            name: "cube_r2",
            pivot: [3.0, 0.0, -2.5],
            rot: [0.0, 0.0, -1.5708],
            boxes: &[AcBox {
                u: 38.0,
                v: -11.0,
                pos: [0.0, 0.0, -5.5],
                size: [0.0, 6.0, 11.0],
                inflate: 0.0,
                mirror: true,
            }],
            children: &[],
        },
        AcPartSpec {
            name: "cube_r3",
            pivot: [-3.0, 0.0, -2.5],
            rot: [0.0, 0.0, 1.5708],
            boxes: &[AcBox {
                u: 38.0,
                v: -11.0,
                pos: [0.0, 0.0, -5.5],
                size: [0.0, 6.0, 11.0],
                inflate: 0.0,
                mirror: false,
            }],
            children: &[],
        },
        AcPartSpec {
            name: "cube_r4",
            pivot: [0.0, -6.0, -2.5],
            rot: [3.1416, 0.0, 0.0],
            boxes: &[AcBox {
                u: 27.0,
                v: -11.0,
                pos: [0.0, -3.0, -5.5],
                size: [0.0, 6.0, 11.0],
                inflate: 0.0,
                mirror: false,
            }],
            children: &[],
        },
    ],
}];

static MODEL_WAVEMODEL_TEX: [f32; 2] = [128.0, 128.0];
static MODEL_WAVEMODEL: &[AcPartSpec] = &[AcPartSpec {
    name: "main",
    pivot: [0.0, 24.0, 0.0],
    rot: [0.0, 0.0, 0.0],
    boxes: &[AcBox {
        u: 0.0,
        v: 28.0,
        pos: [-13.0, -7.2919, 0.9497],
        size: [26.0, 6.0, 12.0],
        inflate: -0.01,
        mirror: false,
    }],
    children: &[AcPartSpec {
        name: "top",
        pivot: [0.0, -2.0, -4.0],
        rot: [0.7854, 0.0, 0.0],
        boxes: &[AcBox {
            u: 0.0,
            v: 0.0,
            pos: [-13.0, -7.0, 3.0],
            size: [26.0, 11.0, 17.0],
            inflate: 0.0,
            mirror: false,
        }],
        children: &[],
    }],
}];

static ARMOR_DARKNESSARMORMODEL_TEX: [f32; 2] = [128.0, 128.0];
static ARMOR_DARKNESSARMORMODEL: &[AcPartSpec] = &[
    AcPartSpec {
        name: "hood",
        pivot: [-0.0, 24.0, 0.0],
        rot: [-0.0, -0.0, 0.0],
        boxes: &[
            AcBox {
                u: 68.0,
                v: 112.0,
                pos: [-6.0, 22.0, -5.5],
                size: [12.0, 4.0, 12.0],
                inflate: 0.0,
                mirror: false,
            },
            AcBox {
                u: 32.0,
                v: 0.0,
                pos: [-4.0, 24.0, -4.0],
                size: [8.0, 8.0, 8.0],
                inflate: 1.5,
                mirror: false,
            },
        ],
        children: &[],
    },
    AcPartSpec {
        name: "rtail1",
        pivot: [-4.5, 32.25, 2.0],
        rot: [-0.0, -0.0, 0.0],
        boxes: &[AcBox {
            u: 104.0,
            v: 105.0,
            pos: [-7.0, 30.0, 1.0],
            size: [5.0, 5.0, 7.0],
            inflate: 0.0,
            mirror: false,
        }],
        children: &[],
    },
    AcPartSpec {
        name: "rtail2",
        pivot: [-4.5, 32.0, 7.5],
        rot: [-0.0, -0.0, 0.0],
        boxes: &[AcBox {
            u: 104.0,
            v: 108.0,
            pos: [-4.5, 30.0, 6.0],
            size: [0.0, 4.0, 10.0],
            inflate: 0.0,
            mirror: false,
        }],
        children: &[],
    },
    AcPartSpec {
        name: "ltail1",
        pivot: [4.5, 32.25, 2.0],
        rot: [-0.0, -0.0, 0.0],
        boxes: &[AcBox {
            u: 104.0,
            v: 105.0,
            pos: [2.0, 30.0, 1.0],
            size: [5.0, 5.0, 7.0],
            inflate: 0.0,
            mirror: true,
        }],
        children: &[],
    },
    AcPartSpec {
        name: "ltail2",
        pivot: [4.5, 32.0, 7.5],
        rot: [-0.0, -0.0, 0.0],
        boxes: &[AcBox {
            u: 104.0,
            v: 108.0,
            pos: [4.5, 30.0, 6.0],
            size: [0.0, 4.0, 10.0],
            inflate: 0.0,
            mirror: true,
        }],
        children: &[],
    },
    AcPartSpec {
        name: "gem",
        pivot: [-0.0, 24.0, 0.0],
        rot: [-0.0, -0.0, 0.0],
        boxes: &[AcBox {
            u: 57.0,
            v: 123.0,
            pos: [-1.5, 20.0, -3.5],
            size: [3.0, 3.0, 2.0],
            inflate: 0.0,
            mirror: false,
        }],
        children: &[],
    },
    AcPartSpec {
        name: "cape",
        pivot: [-0.0, 25.0, 3.0],
        rot: [-0.0, -0.0, 0.0],
        boxes: &[
            AcBox {
                u: 30.0,
                v: 111.0,
                pos: [-7.0, 24.5, 4.0],
                size: [14.0, 0.0, 11.0],
                inflate: 0.0,
                mirror: false,
            },
            AcBox {
                u: 5.0,
                v: 111.0,
                pos: [-5.0, 24.0, 3.0],
                size: [10.0, 1.0, 16.0],
                inflate: 0.0,
                mirror: false,
            },
        ],
        children: &[],
    },
    AcPartSpec {
        name: "capeTail",
        pivot: [-0.0, 24.5, 17.5],
        rot: [-0.0, -0.0, 0.0],
        boxes: &[AcBox {
            u: -17.0,
            v: 94.0,
            pos: [-7.0, 24.5, 16.0],
            size: [14.0, 0.0, 17.0],
            inflate: 0.0,
            mirror: false,
        }],
        children: &[],
    },
];

static ARMOR_DIVINGARMORMODEL_TEX: [f32; 2] = [64.0, 64.0];
static ARMOR_DIVINGARMORMODEL: &[AcPartSpec] = &[
    AcPartSpec {
        name: "hat",
        pivot: [-0.0, 24.0, 0.0],
        rot: [-0.0, -0.0, 0.0],
        boxes: &[AcBox {
            u: 32.0,
            v: 0.0,
            pos: [-0.0, 24.0, 0.0],
            size: [0.0, 0.0, 0.0],
            inflate: 0.0,
            mirror: false,
        }],
        children: &[],
    },
    AcPartSpec {
        name: "helmet",
        pivot: [-0.0, 24.0, 0.0],
        rot: [-0.0, -0.0, 0.0],
        boxes: &[
            AcBox {
                u: 0.0,
                v: 32.0,
                pos: [-6.0, 25.0, -3.0],
                size: [2.0, 4.0, 4.0],
                inflate: 0.0,
                mirror: false,
            },
            AcBox {
                u: 0.0,
                v: 32.0,
                pos: [4.0, 25.0, -3.0],
                size: [2.0, 4.0, 4.0],
                inflate: 0.0,
                mirror: true,
            },
            AcBox {
                u: 24.0,
                v: 0.0,
                pos: [-3.0, 25.01, -5.0],
                size: [6.0, 6.0, 2.0],
                inflate: 0.0,
                mirror: false,
            },
            AcBox {
                u: 14.0,
                v: 37.0,
                pos: [-4.5, 23.0, -4.5],
                size: [9.0, 2.0, 9.0],
                inflate: 0.0,
                mirror: false,
            },
        ],
        children: &[],
    },
    AcPartSpec {
        name: "chestplate",
        pivot: [-0.0, 24.0, 0.0],
        rot: [-0.0, -0.0, 0.0],
        boxes: &[AcBox {
            u: 40.0,
            v: 4.0,
            pos: [-2.0, 14.0, 2.0],
            size: [4.0, 8.0, 4.0],
            inflate: 0.0,
            mirror: false,
        }],
        children: &[],
    },
    AcPartSpec {
        name: "left_sleeve",
        pivot: [-1.0, 24.0, 0.0],
        rot: [-0.0, -0.0, 0.0],
        boxes: &[AcBox {
            u: 48.0,
            v: 48.0,
            pos: [-3.0, 14.0, -2.0],
            size: [4.0, 12.0, 4.0],
            inflate: 0.0,
            mirror: false,
        }],
        children: &[],
    },
    AcPartSpec {
        name: "right_sleeve",
        pivot: [1.0, 24.0, 0.0],
        rot: [-0.0, -0.0, 0.0],
        boxes: &[AcBox {
            u: 48.0,
            v: 48.0,
            pos: [-1.0, 14.0, -2.0],
            size: [4.0, 12.0, 4.0],
            inflate: 0.0,
            mirror: true,
        }],
        children: &[],
    },
    AcPartSpec {
        name: "left_pants",
        pivot: [-0.0, 23.25, 0.0],
        rot: [-0.0, -0.0, 0.0],
        boxes: &[AcBox {
            u: 32.0,
            v: 48.0,
            pos: [-2.0, 11.25, -2.0],
            size: [4.0, 12.0, 4.0],
            inflate: 0.0,
            mirror: false,
        }],
        children: &[],
    },
    AcPartSpec {
        name: "right_pants",
        pivot: [-0.0, 23.25, 0.0],
        rot: [-0.0, -0.0, 0.0],
        boxes: &[AcBox {
            u: 32.0,
            v: 48.0,
            pos: [-2.0, 11.25, -2.0],
            size: [4.0, 12.0, 4.0],
            inflate: 0.0,
            mirror: true,
        }],
        children: &[],
    },
    AcPartSpec {
        name: "jacket",
        pivot: [-0.0, 24.0, 0.0],
        rot: [-0.0, -0.0, 0.0],
        boxes: &[AcBox {
            u: 0.0,
            v: 48.0,
            pos: [-4.0, 12.0, -2.0],
            size: [8.0, 12.0, 4.0],
            inflate: 0.0,
            mirror: false,
        }],
        children: &[],
    },
];

static ARMOR_GINGERBREADARMORMODEL_TEX: [f32; 2] = [128.0, 128.0];
static ARMOR_GINGERBREADARMORMODEL: &[AcPartSpec] = &[
    AcPartSpec {
        name: "helmet",
        pivot: [-0.0, 24.0, 0.0],
        rot: [-0.0, -0.0, 0.0],
        boxes: &[
            AcBox {
                u: 0.0,
                v: 0.0,
                pos: [-4.0, 24.0, -4.0],
                size: [8.0, 8.0, 8.0],
                inflate: 0.0,
                mirror: false,
            },
            AcBox {
                u: 32.0,
                v: 0.0,
                pos: [-4.0, 24.0, -4.0],
                size: [8.0, 8.0, 8.0],
                inflate: 0.0,
                mirror: false,
            },
            AcBox {
                u: 0.0,
                v: 64.0,
                pos: [-4.0, 24.0, -4.0],
                size: [8.0, 8.0, 8.0],
                inflate: 0.0,
                mirror: false,
            },
        ],
        children: &[],
    },
    AcPartSpec {
        name: "cube_r1",
        pivot: [0.0855, 35.0, 4.4918],
        rot: [-0.0, 90.0, 0.0],
        boxes: &[AcBox {
            u: 27.0,
            v: 101.0,
            pos: [-1.4145, 33.0, 2.4918],
            size: [3.0, 4.0, 4.0],
            inflate: 0.0,
            mirror: false,
        }],
        children: &[],
    },
    AcPartSpec {
        name: "cube_r2",
        pivot: [7.5468, 35.0, -6.4613],
        rot: [-0.0, -90.0, 0.0],
        boxes: &[AcBox {
            u: 27.0,
            v: 101.0,
            pos: [7.0, 33.0, -1.0],
            size: [3.0, 4.0, 4.0],
            inflate: 0.0,
            mirror: false,
        }],
        children: &[],
    },
    AcPartSpec {
        name: "cube_r3",
        pivot: [-0.0, 36.0, 0.0],
        rot: [-0.0, -0.0, -22.5],
        boxes: &[AcBox {
            u: 0.0,
            v: 98.0,
            pos: [-0.0, 33.0, -6.0],
            size: [8.0, 3.0, 11.0],
            inflate: 0.0,
            mirror: true,
        }],
        children: &[],
    },
    AcPartSpec {
        name: "cube_r4",
        pivot: [-0.0, 36.0, 0.0],
        rot: [-0.0, -0.0, 22.5],
        boxes: &[AcBox {
            u: 0.0,
            v: 98.0,
            pos: [-8.0, 33.0, -6.0],
            size: [8.0, 3.0, 11.0],
            inflate: 0.0,
            mirror: false,
        }],
        children: &[],
    },
    AcPartSpec {
        name: "shirt",
        pivot: [-0.0, 24.0, 0.0],
        rot: [-0.0, -0.0, 0.0],
        boxes: &[
            AcBox {
                u: 16.0,
                v: 32.0,
                pos: [-4.0, 12.0, -2.0],
                size: [8.0, 12.0, 4.0],
                inflate: 0.0,
                mirror: false,
            },
            AcBox {
                u: 104.0,
                v: 0.0,
                pos: [-4.0, 12.0, -2.0],
                size: [8.0, 12.0, 4.0],
                inflate: 0.0,
                mirror: false,
            },
            AcBox {
                u: 28.0,
                v: 93.0,
                pos: [-2.5, 17.0, -4.0],
                size: [5.0, 5.0, 2.0],
                inflate: 0.0,
                mirror: false,
            },
        ],
        children: &[],
    },
    AcPartSpec {
        name: "right_arm_gingerbread",
        pivot: [-0.0, 24.0, 0.0],
        rot: [-0.0, -0.0, 0.0],
        boxes: &[
            AcBox {
                u: 32.0,
                v: 64.0,
                pos: [1.0, 21.0, -4.0],
                size: [4.0, 10.0, 8.0],
                inflate: 0.0,
                mirror: true,
            },
            AcBox {
                u: 0.0,
                v: 80.0,
                pos: [-1.0, 14.0, -2.0],
                size: [4.0, 12.0, 4.0],
                inflate: 0.0,
                mirror: true,
            },
            AcBox {
                u: 27.0,
                v: 101.0,
                pos: [3.0, 22.0, -2.0],
                size: [3.0, 4.0, 4.0],
                inflate: 0.0,
                mirror: true,
            },
            AcBox {
                u: 40.0,
                v: 32.0,
                pos: [-1.0, 14.0, -2.0],
                size: [4.0, 12.0, 4.0],
                inflate: 0.0,
                mirror: false,
            },
        ],
        children: &[],
    },
    AcPartSpec {
        name: "left_arm_gingerbread",
        pivot: [-0.0, 24.0, 0.0],
        rot: [-0.0, -0.0, 0.0],
        boxes: &[
            AcBox {
                u: 48.0,
                v: 48.0,
                pos: [-3.0, 14.0, -2.0],
                size: [4.0, 12.0, 4.0],
                inflate: 0.0,
                mirror: false,
            },
            AcBox {
                u: 0.0,
                v: 80.0,
                pos: [-3.0, 14.0, -2.0],
                size: [4.0, 12.0, 4.0],
                inflate: 0.0,
                mirror: false,
            },
            AcBox {
                u: 32.0,
                v: 64.0,
                pos: [-5.0, 21.0, -4.0],
                size: [4.0, 10.0, 8.0],
                inflate: 0.0,
                mirror: false,
            },
            AcBox {
                u: 27.0,
                v: 101.0,
                pos: [-6.0, 22.0, -2.0],
                size: [3.0, 4.0, 4.0],
                inflate: 0.0,
                mirror: false,
            },
        ],
        children: &[],
    },
    AcPartSpec {
        name: "right_leg_gingerbread",
        pivot: [-0.0, 24.0, 0.0],
        rot: [-0.0, -0.0, 0.0],
        boxes: &[
            AcBox {
                u: 35.0,
                v: 112.0,
                pos: [-2.0, 12.0, -2.0],
                size: [4.0, 12.0, 4.0],
                inflate: 0.0,
                mirror: true,
            },
            AcBox {
                u: 0.0,
                v: 112.0,
                pos: [-2.5, 12.0, -2.5],
                size: [5.0, 6.0, 5.0],
                inflate: 0.0,
                mirror: true,
            },
            AcBox {
                u: 0.0,
                v: 32.0,
                pos: [-2.0, 12.0, -2.0],
                size: [4.0, 12.0, 4.0],
                inflate: 0.0,
                mirror: false,
            },
        ],
        children: &[],
    },
    AcPartSpec {
        name: "left_leg_gingerbread",
        pivot: [-0.0, 24.0, 0.0],
        rot: [-0.0, -0.0, 0.0],
        boxes: &[
            AcBox {
                u: 0.0,
                v: 48.0,
                pos: [-2.0, 12.0, -2.0],
                size: [4.0, 12.0, 4.0],
                inflate: 0.0,
                mirror: false,
            },
            AcBox {
                u: 35.0,
                v: 112.0,
                pos: [-2.0, 12.0, -2.0],
                size: [4.0, 12.0, 4.0],
                inflate: 0.0,
                mirror: false,
            },
            AcBox {
                u: 0.0,
                v: 112.0,
                pos: [-2.5, 12.0, -2.5],
                size: [5.0, 6.0, 5.0],
                inflate: 0.0,
                mirror: false,
            },
        ],
        children: &[],
    },
];

static ARMOR_HAZMATARMORMODEL_TEX: [f32; 2] = [128.0, 128.0];
static ARMOR_HAZMATARMORMODEL: &[AcPartSpec] = &[
    AcPartSpec {
        name: "mask",
        pivot: [-0.0, 25.5, -4.0],
        rot: [-0.0, -0.0, 0.0],
        boxes: &[AcBox {
            u: 116.0,
            v: 100.0,
            pos: [-2.0, 22.0, -6.0],
            size: [4.0, 5.0, 2.0],
            inflate: 0.0,
            mirror: false,
        }],
        children: &[],
    },
    AcPartSpec {
        name: "breather1",
        pivot: [-2.5, 24.5, -3.0],
        rot: [-22.5, 45.0, 0.0],
        boxes: &[AcBox {
            u: 78.0,
            v: 99.0,
            pos: [-4.0, 22.5, -7.0],
            size: [3.0, 3.0, 5.0],
            inflate: 0.0,
            mirror: true,
        }],
        children: &[],
    },
    AcPartSpec {
        name: "breather2",
        pivot: [2.5, 24.5, -3.0],
        rot: [-22.5, -45.0, 0.0],
        boxes: &[AcBox {
            u: 78.0,
            v: 99.0,
            pos: [1.0, 22.5, -7.0],
            size: [3.0, 3.0, 5.0],
            inflate: 0.0,
            mirror: false,
        }],
        children: &[],
    },
    AcPartSpec {
        name: "jacket",
        pivot: [-0.0, 0.0, 0.0],
        rot: [-0.0, -0.0, 0.0],
        boxes: &[AcBox {
            u: 16.0,
            v: 32.0,
            pos: [-4.0, 12.0, -2.0],
            size: [8.0, 12.0, 4.0],
            inflate: 0.0,
            mirror: false,
        }],
        children: &[],
    },
    AcPartSpec {
        name: "right_sleeve",
        pivot: [-0.0, 24.0, 0.0],
        rot: [-0.0, -0.0, 0.0],
        boxes: &[AcBox {
            u: 40.0,
            v: 32.0,
            pos: [-1.0, 14.0, -2.0],
            size: [4.0, 12.0, 4.0],
            inflate: 0.0,
            mirror: false,
        }],
        children: &[],
    },
    AcPartSpec {
        name: "right_shoulder_guard",
        pivot: [-0.0, 24.0, 0.0],
        rot: [-0.0, -0.0, 0.0],
        boxes: &[AcBox {
            u: 42.0,
            v: 116.0,
            pos: [-1.0, 22.0, -3.0],
            size: [5.0, 6.0, 6.0],
            inflate: 0.0,
            mirror: true,
        }],
        children: &[],
    },
    AcPartSpec {
        name: "left_sleeve",
        pivot: [-0.0, 24.0, 0.0],
        rot: [-0.0, -0.0, 0.0],
        boxes: &[AcBox {
            u: 48.0,
            v: 49.0,
            pos: [-3.0, 14.0, -2.0],
            size: [4.0, 12.0, 4.0],
            inflate: 0.0,
            mirror: false,
        }],
        children: &[],
    },
    AcPartSpec {
        name: "left_shoulder_guard",
        pivot: [-0.0, 24.0, 0.0],
        rot: [-0.0, -0.0, 0.0],
        boxes: &[AcBox {
            u: 42.0,
            v: 116.0,
            pos: [-4.0, 22.0, -3.0],
            size: [5.0, 6.0, 6.0],
            inflate: 0.0,
            mirror: false,
        }],
        children: &[],
    },
    AcPartSpec {
        name: "right_pants",
        pivot: [-0.0, 24.0, 0.0],
        rot: [-0.0, -0.0, 0.0],
        boxes: &[AcBox {
            u: 0.0,
            v: 32.0,
            pos: [-2.0, 12.0, -2.0],
            size: [4.0, 12.0, 4.0],
            inflate: 0.0,
            mirror: false,
        }],
        children: &[],
    },
    AcPartSpec {
        name: "left_pants",
        pivot: [-0.0, 24.0, 0.0],
        rot: [-0.0, -0.0, 0.0],
        boxes: &[AcBox {
            u: 0.0,
            v: 48.0,
            pos: [-2.0, 12.0, -2.0],
            size: [4.0, 12.0, 4.0],
            inflate: 0.0,
            mirror: false,
        }],
        children: &[],
    },
];

static ARMOR_PRIMORDIALARMORMODEL_TEX: [f32; 2] = [128.0, 128.0];
static ARMOR_PRIMORDIALARMORMODEL: &[AcPartSpec] = &[
    AcPartSpec {
        name: "helmet",
        pivot: [-0.0, 24.0, 0.0],
        rot: [-0.0, -0.0, 0.0],
        boxes: &[
            AcBox {
                u: 100.0,
                v: 116.0,
                pos: [-6.0, 27.0, 2.0],
                size: [12.0, 10.0, 2.0],
                inflate: 0.0,
                mirror: false,
            },
            AcBox {
                u: 64.0,
                v: 116.0,
                pos: [-7.0, 27.0, 2.0],
                size: [14.0, 11.0, 1.0],
                inflate: 0.0,
                mirror: false,
            },
            AcBox {
                u: 114.0,
                v: 91.0,
                pos: [-2.0, 28.0, -7.0],
                size: [4.0, 4.0, 3.0],
                inflate: 0.0,
                mirror: false,
            },
            AcBox {
                u: 95.0,
                v: 85.0,
                pos: [-3.5, 32.0, -6.9],
                size: [7.0, 5.0, 4.0],
                inflate: 0.0,
                mirror: false,
            },
            AcBox {
                u: 120.0,
                v: 108.0,
                pos: [-4.0, 32.0, -4.0],
                size: [2.0, 2.0, 2.0],
                inflate: 0.0,
                mirror: false,
            },
            AcBox {
                u: 120.0,
                v: 112.0,
                pos: [2.0, 32.0, -4.0],
                size: [2.0, 2.0, 2.0],
                inflate: 0.0,
                mirror: true,
            },
        ],
        children: &[],
    },
    AcPartSpec {
        name: "tunic",
        pivot: [-0.0, 24.0, 0.0],
        rot: [-0.0, -0.0, 0.0],
        boxes: &[AcBox {
            u: 16.0,
            v: 32.0,
            pos: [-4.0, 12.0, -2.0],
            size: [8.0, 12.0, 4.0],
            inflate: 0.0,
            mirror: false,
        }],
        children: &[],
    },
    AcPartSpec {
        name: "rightBand",
        pivot: [-0.0, 24.0, 0.0],
        rot: [-0.0, -0.0, 0.0],
        boxes: &[AcBox {
            u: 40.0,
            v: 32.0,
            pos: [-1.0, 14.0, -2.0],
            size: [4.0, 12.0, 4.0],
            inflate: 0.0,
            mirror: false,
        }],
        children: &[],
    },
    AcPartSpec {
        name: "leftBand",
        pivot: [-0.0, 24.0, 0.0],
        rot: [-0.0, -0.0, 0.0],
        boxes: &[AcBox {
            u: 48.0,
            v: 49.0,
            pos: [-3.0, 14.0, -2.0],
            size: [4.0, 12.0, 4.0],
            inflate: 0.0,
            mirror: false,
        }],
        children: &[],
    },
    AcPartSpec {
        name: "rightLegSpines",
        pivot: [-0.0, 24.0, 0.0],
        rot: [-0.0, -0.0, 0.0],
        boxes: &[AcBox {
            u: 0.0,
            v: 32.0,
            pos: [-2.0, 12.0, -2.0],
            size: [4.0, 12.0, 4.0],
            inflate: 0.0,
            mirror: false,
        }],
        children: &[],
    },
    AcPartSpec {
        name: "leftLegSpines",
        pivot: [-0.0, 24.0, 0.0],
        rot: [-0.0, -0.0, 0.0],
        boxes: &[AcBox {
            u: 0.0,
            v: 48.0,
            pos: [-2.0, 12.0, -2.0],
            size: [4.0, 12.0, 4.0],
            inflate: 0.0,
            mirror: false,
        }],
        children: &[],
    },
    AcPartSpec {
        name: "frontFlap",
        pivot: [-0.0, 12.0, -2.0],
        rot: [-0.0, -0.0, 0.0],
        boxes: &[AcBox {
            u: 95.0,
            v: 104.0,
            pos: [-4.1, 6.0, -1.9],
            size: [8.0, 7.0, 4.0],
            inflate: 0.0,
            mirror: false,
        }],
        children: &[],
    },
    AcPartSpec {
        name: "backFlap",
        pivot: [-0.0, 12.0, 2.0],
        rot: [-0.0, -0.0, 0.0],
        boxes: &[AcBox {
            u: 56.0,
            v: 104.0,
            pos: [-3.9, 6.0, -2.1],
            size: [8.0, 7.0, 4.0],
            inflate: 0.0,
            mirror: false,
        }],
        children: &[],
    },
];

static ARMOR_RAINBOUNCEARMORMODEL_TEX: [f32; 2] = [128.0, 128.0];
static ARMOR_RAINBOUNCEARMORMODEL: &[AcPartSpec] = &[
    AcPartSpec {
        name: "right_pants",
        pivot: [-0.0, 24.0, 0.0],
        rot: [-0.0, -0.0, 0.0],
        boxes: &[AcBox {
            u: 0.0,
            v: 32.0,
            pos: [-2.0, 12.0, -2.0],
            size: [4.0, 12.0, 4.0],
            inflate: 0.0,
            mirror: false,
        }],
        children: &[],
    },
    AcPartSpec {
        name: "left_pants",
        pivot: [-0.0, 24.0, 0.0],
        rot: [-0.0, -0.0, 0.0],
        boxes: &[AcBox {
            u: 0.0,
            v: 48.0,
            pos: [-2.0, 12.0, -2.0],
            size: [4.0, 12.0, 4.0],
            inflate: 0.0,
            mirror: false,
        }],
        children: &[],
    },
];

pub fn is_alexscaves_citadel_type(id: &str) -> bool {
    matches!(
        id,
        "alexscaves:atlatitan"
            | "alexscaves:beholder_eye"
            | "alexscaves:boat"
            | "alexscaves:boundroid"
            | "alexscaves:boundroid_winch"
            | "alexscaves:brainiac"
            | "alexscaves:burrowing_arrow"
            | "alexscaves:candicorn"
            | "alexscaves:candy_cane_hook"
            | "alexscaves:caniac"
            | "alexscaves:caramel_cube"
            | "alexscaves:chest_boat"
            | "alexscaves:cinder_brick"
            | "alexscaves:corrodent"
            | "alexscaves:crushed_block"
            | "alexscaves:dark_arrow"
            | "alexscaves:deep_one"
            | "alexscaves:deep_one_knight"
            | "alexscaves:deep_one_mage"
            | "alexscaves:desolate_dagger"
            | "alexscaves:dinosaur_spirit"
            | "alexscaves:extinction_spear"
            | "alexscaves:falling_frostmint"
            | "alexscaves:falling_guano"
            | "alexscaves:falling_tree_block"
            | "alexscaves:ferrouslime"
            | "alexscaves:floater"
            | "alexscaves:forsaken"
            | "alexscaves:frostmint_spear"
            | "alexscaves:gammaroach"
            | "alexscaves:gingerbread_man"
            | "alexscaves:gloomoth"
            | "alexscaves:gossamer_worm"
            | "alexscaves:grottoceratops"
            | "alexscaves:guano"
            | "alexscaves:gum_worm"
            | "alexscaves:gum_worm_segment"
            | "alexscaves:gumball"
            | "alexscaves:gumbeeper"
            | "alexscaves:gummy_bear"
            | "alexscaves:hullbreaker"
            | "alexscaves:ink_bomb"
            | "alexscaves:lanternfish"
            | "alexscaves:licowitch"
            | "alexscaves:limestone_spear"
            | "alexscaves:luxtructosaurus"
            | "alexscaves:magnetic_weapon"
            | "alexscaves:magnetron"
            | "alexscaves:melted_caramel"
            | "alexscaves:mine_guardian"
            | "alexscaves:mine_guardian_anchor"
            | "alexscaves:moving_metal_block"
            | "alexscaves:notor"
            | "alexscaves:nuclear_bomb"
            | "alexscaves:nuclear_explosion"
            | "alexscaves:nucleeper"
            | "alexscaves:quarry_smasher"
            | "alexscaves:radgill"
            | "alexscaves:raycat"
            | "alexscaves:relicheirus"
            | "alexscaves:sea_pig"
            | "alexscaves:seeking_arrow"
            | "alexscaves:soda_bottle_rocket"
            | "alexscaves:spinning_peppermint"
            | "alexscaves:submarine"
            | "alexscaves:subterranodon"
            | "alexscaves:sugar_staff_hex"
            | "alexscaves:sweetish_fish"
            | "alexscaves:teletor"
            | "alexscaves:tephra"
            | "alexscaves:thrown_waste_drum"
            | "alexscaves:tremorsaurus"
            | "alexscaves:tremorzilla"
            | "alexscaves:trilocaris"
            | "alexscaves:tripodfish"
            | "alexscaves:underzealot"
            | "alexscaves:vallumraptor"
            | "alexscaves:vesper"
            | "alexscaves:watcher"
            | "alexscaves:water_bolt"
            | "alexscaves:wave"
    )
}

pub fn override_dimensions_alexscaves(id: &str) -> Option<(f64, f64, f64)> {
    match id {
        "alexscaves:floater" => Some((0.8, 0.8, 0.68)),
        "alexscaves:gum_worm_segment" => Some((0.8, 0.8, 0.68)),
        _ => None,
    }
}

pub fn model(id: &str) -> Option<Arc<Part>> {
    static CACHE: OnceLock<HashMap<&'static str, Arc<Part>>> = OnceLock::new();
    let map = CACHE.get_or_init(|| {
        let mut m: HashMap<&'static str, Arc<Part>> = HashMap::new();
        m.insert(
            "alexscaves:atlatitan",
            Arc::new(build_ac_root(
                MODEL_ATLATITANMODEL,
                MODEL_ATLATITANMODEL_TEX,
            )),
        );
        m.insert(
            "alexscaves:beholder_eye",
            Arc::new(build_ac_root(MODEL_BEHOLDERMODEL, MODEL_BEHOLDERMODEL_TEX)),
        );
        m.insert(
            "alexscaves:boat",
            Arc::new(build_ac_root(
                MODEL_PEWENBOATMODEL,
                MODEL_PEWENBOATMODEL_TEX,
            )),
        );
        m.insert(
            "alexscaves:boundroid",
            Arc::new(build_ac_root(
                MODEL_BOUNDROIDMODEL,
                MODEL_BOUNDROIDMODEL_TEX,
            )),
        );
        m.insert(
            "alexscaves:boundroid_winch",
            Arc::new(build_ac_root(
                MODEL_BOUNDROIDWINCHMODEL,
                MODEL_BOUNDROIDWINCHMODEL_TEX,
            )),
        );
        m.insert(
            "alexscaves:brainiac",
            Arc::new(build_ac_root(MODEL_BRAINIACMODEL, MODEL_BRAINIACMODEL_TEX)),
        );
        m.insert(
            "alexscaves:burrowing_arrow",
            Arc::new(build_ac_root(
                MODEL_BURROWINGARROWMODEL,
                MODEL_BURROWINGARROWMODEL_TEX,
            )),
        );
        m.insert(
            "alexscaves:candicorn",
            Arc::new(build_ac_root(
                MODEL_CANDICORNMODEL,
                MODEL_CANDICORNMODEL_TEX,
            )),
        );
        m.insert(
            "alexscaves:candy_cane_hook",
            Arc::new(build_ac_root(
                MODEL_CANDYCANEHOOKMODEL,
                MODEL_CANDYCANEHOOKMODEL_TEX,
            )),
        );
        m.insert(
            "alexscaves:caniac",
            Arc::new(build_ac_root(MODEL_CANIACMODEL, MODEL_CANIACMODEL_TEX)),
        );
        m.insert(
            "alexscaves:caramel_cube",
            Arc::new(build_ac_root(
                MODEL_CARAMELCUBEMODEL,
                MODEL_CARAMELCUBEMODEL_TEX,
            )),
        );
        m.insert(
            "alexscaves:chest_boat",
            Arc::new(build_ac_root(
                MODEL_ACBOATCHESTMODEL,
                MODEL_ACBOATCHESTMODEL_TEX,
            )),
        );
        m.insert(
            "alexscaves:cinder_brick",
            Arc::new(build_ac_root(CUBE_16_SPEC, [16.0, 16.0])),
        );
        m.insert(
            "alexscaves:corrodent",
            Arc::new(build_ac_root(
                MODEL_CORRODENTMODEL,
                MODEL_CORRODENTMODEL_TEX,
            )),
        );
        m.insert(
            "alexscaves:crushed_block",
            Arc::new(build_ac_root(CUBE_16_SPEC, [16.0, 16.0])),
        );
        m.insert(
            "alexscaves:dark_arrow",
            Arc::new(build_ac_root(
                MODEL_DARKARROWMODEL,
                MODEL_DARKARROWMODEL_TEX,
            )),
        );
        m.insert(
            "alexscaves:deep_one",
            Arc::new(build_ac_root(MODEL_DEEPONEMODEL, MODEL_DEEPONEMODEL_TEX)),
        );
        m.insert(
            "alexscaves:deep_one_knight",
            Arc::new(build_ac_root(
                MODEL_DEEPONEKNIGHTMODEL,
                MODEL_DEEPONEKNIGHTMODEL_TEX,
            )),
        );
        m.insert(
            "alexscaves:deep_one_mage",
            Arc::new(build_ac_root(
                MODEL_DEEPONEMAGEMODEL,
                MODEL_DEEPONEMAGEMODEL_TEX,
            )),
        );
        m.insert(
            "alexscaves:desolate_dagger",
            Arc::new(build_ac_root(CUBE_8_SPEC, [16.0, 16.0])),
        );
        m.insert(
            "alexscaves:dinosaur_spirit",
            Arc::new(build_ac_root(
                MODEL_VALLUMRAPTORMODEL,
                MODEL_VALLUMRAPTORMODEL_TEX,
            )),
        );
        m.insert(
            "alexscaves:extinction_spear",
            Arc::new(build_ac_root(
                MODEL_EXTINCTIONSPEARMODEL,
                MODEL_EXTINCTIONSPEARMODEL_TEX,
            )),
        );
        m.insert(
            "alexscaves:falling_frostmint",
            Arc::new(build_ac_root(CUBE_16_SPEC, [16.0, 16.0])),
        );
        m.insert(
            "alexscaves:falling_guano",
            Arc::new(build_ac_root(CUBE_16_SPEC, [16.0, 16.0])),
        );
        m.insert(
            "alexscaves:falling_tree_block",
            Arc::new(build_ac_root(CUBE_16_SPEC, [16.0, 16.0])),
        );
        m.insert(
            "alexscaves:ferrouslime",
            Arc::new(build_ac_root(
                MODEL_FERROUSLIMEMODEL,
                MODEL_FERROUSLIMEMODEL_TEX,
            )),
        );
        m.insert(
            "alexscaves:floater",
            Arc::new(build_ac_root(MODEL_FLOATERMODEL, MODEL_FLOATERMODEL_TEX)),
        );
        m.insert(
            "alexscaves:forsaken",
            Arc::new(build_ac_root(MODEL_FORSAKENMODEL, MODEL_FORSAKENMODEL_TEX)),
        );
        m.insert(
            "alexscaves:frostmint_spear",
            Arc::new(build_ac_root(
                MODEL_FROSTMINTSPEARMODEL,
                MODEL_FROSTMINTSPEARMODEL_TEX,
            )),
        );
        m.insert(
            "alexscaves:gammaroach",
            Arc::new(build_ac_root(
                MODEL_GAMMAROACHMODEL,
                MODEL_GAMMAROACHMODEL_TEX,
            )),
        );
        m.insert(
            "alexscaves:gingerbread_man",
            Arc::new(build_ac_root(
                MODEL_GINGERBREADMANMODEL,
                MODEL_GINGERBREADMANMODEL_TEX,
            )),
        );
        m.insert(
            "alexscaves:gloomoth",
            Arc::new(build_ac_root(MODEL_GLOOMOTHMODEL, MODEL_GLOOMOTHMODEL_TEX)),
        );
        m.insert(
            "alexscaves:gossamer_worm",
            Arc::new(build_ac_root(
                MODEL_GOSSAMERWORMMODEL,
                MODEL_GOSSAMERWORMMODEL_TEX,
            )),
        );
        m.insert(
            "alexscaves:grottoceratops",
            Arc::new(build_ac_root(
                MODEL_GROTTOCERATOPSMODEL,
                MODEL_GROTTOCERATOPSMODEL_TEX,
            )),
        );
        m.insert(
            "alexscaves:guano",
            Arc::new(build_ac_root(CUBE_8_SPEC, [16.0, 16.0])),
        );
        m.insert(
            "alexscaves:gum_worm",
            Arc::new(build_ac_root(MODEL_GUMWORMMODEL, MODEL_GUMWORMMODEL_TEX)),
        );
        m.insert(
            "alexscaves:gum_worm_segment",
            Arc::new(build_ac_root(
                MODEL_GUMWORMSEGMENTMODEL,
                MODEL_GUMWORMSEGMENTMODEL_TEX,
            )),
        );
        m.insert(
            "alexscaves:gumball",
            Arc::new(build_ac_root(CUBE_8_SPEC, [16.0, 16.0])),
        );
        m.insert(
            "alexscaves:gumbeeper",
            Arc::new(build_ac_root(
                MODEL_GUMBEEPERMODEL,
                MODEL_GUMBEEPERMODEL_TEX,
            )),
        );
        m.insert(
            "alexscaves:gummy_bear",
            Arc::new(build_ac_root(
                MODEL_GUMMYBEARMODEL,
                MODEL_GUMMYBEARMODEL_TEX,
            )),
        );
        m.insert(
            "alexscaves:hullbreaker",
            Arc::new(build_ac_root(
                MODEL_HULLBREAKERMODEL,
                MODEL_HULLBREAKERMODEL_TEX,
            )),
        );
        m.insert(
            "alexscaves:ink_bomb",
            Arc::new(build_ac_root(CUBE_8_SPEC, [16.0, 16.0])),
        );
        m.insert(
            "alexscaves:lanternfish",
            Arc::new(build_ac_root(
                MODEL_LANTERNFISHMODEL,
                MODEL_LANTERNFISHMODEL_TEX,
            )),
        );
        m.insert(
            "alexscaves:licowitch",
            Arc::new(build_ac_root(
                MODEL_LICOWITCHMODEL,
                MODEL_LICOWITCHMODEL_TEX,
            )),
        );
        m.insert(
            "alexscaves:limestone_spear",
            Arc::new(build_ac_root(
                MODEL_LIMESTONESPEARMODEL,
                MODEL_LIMESTONESPEARMODEL_TEX,
            )),
        );
        m.insert(
            "alexscaves:luxtructosaurus",
            Arc::new(build_ac_root(
                MODEL_LUXTRUCTOSAURUSMODEL,
                MODEL_LUXTRUCTOSAURUSMODEL_TEX,
            )),
        );
        m.insert(
            "alexscaves:magnetic_weapon",
            Arc::new(build_ac_root(CUBE_12_SPEC, [16.0, 16.0])),
        );
        m.insert(
            "alexscaves:magnetron",
            Arc::new(build_ac_root(
                MODEL_MAGNETRONMODEL,
                MODEL_MAGNETRONMODEL_TEX,
            )),
        );
        m.insert(
            "alexscaves:melted_caramel",
            Arc::new(build_ac_root(CUBE_16_FLAT_SPEC, [16.0, 16.0])),
        );
        m.insert(
            "alexscaves:mine_guardian",
            Arc::new(build_ac_root(
                MODEL_MINEGUARDIANMODEL,
                MODEL_MINEGUARDIANMODEL_TEX,
            )),
        );
        m.insert(
            "alexscaves:mine_guardian_anchor",
            Arc::new(build_ac_root(
                MODEL_MINEGUARDIANANCHORMODEL,
                MODEL_MINEGUARDIANANCHORMODEL_TEX,
            )),
        );
        m.insert(
            "alexscaves:moving_metal_block",
            Arc::new(build_ac_root(CUBE_16_SPEC, [16.0, 16.0])),
        );
        m.insert(
            "alexscaves:notor",
            Arc::new(build_ac_root(MODEL_NOTORMODEL, MODEL_NOTORMODEL_TEX)),
        );
        m.insert(
            "alexscaves:nuclear_bomb",
            Arc::new(build_ac_root(CUBE_16_SPEC, [16.0, 16.0])),
        );
        m.insert(
            "alexscaves:nuclear_explosion",
            Arc::new(build_ac_root(
                MODEL_MUSHROOMCLOUDMODEL,
                MODEL_MUSHROOMCLOUDMODEL_TEX,
            )),
        );
        m.insert(
            "alexscaves:nucleeper",
            Arc::new(build_ac_root(
                MODEL_NUCLEEPERMODEL,
                MODEL_NUCLEEPERMODEL_TEX,
            )),
        );
        m.insert(
            "alexscaves:quarry_smasher",
            Arc::new(build_ac_root(
                MODEL_QUARRYSMASHERMODEL,
                MODEL_QUARRYSMASHERMODEL_TEX,
            )),
        );
        m.insert(
            "alexscaves:radgill",
            Arc::new(build_ac_root(MODEL_RADGILLMODEL, MODEL_RADGILLMODEL_TEX)),
        );
        m.insert(
            "alexscaves:raycat",
            Arc::new(build_ac_root(MODEL_RAYCATMODEL, MODEL_RAYCATMODEL_TEX)),
        );
        m.insert(
            "alexscaves:relicheirus",
            Arc::new(build_ac_root(
                MODEL_RELICHEIRUSMODEL,
                MODEL_RELICHEIRUSMODEL_TEX,
            )),
        );
        m.insert(
            "alexscaves:sea_pig",
            Arc::new(build_ac_root(MODEL_SEAPIGMODEL, MODEL_SEAPIGMODEL_TEX)),
        );
        m.insert(
            "alexscaves:seeking_arrow",
            Arc::new(build_ac_root(
                MODEL_DARKARROWMODEL,
                MODEL_DARKARROWMODEL_TEX,
            )),
        );
        m.insert(
            "alexscaves:soda_bottle_rocket",
            Arc::new(build_ac_root(CUBE_8_SPEC, [16.0, 16.0])),
        );
        m.insert(
            "alexscaves:spinning_peppermint",
            Arc::new(build_ac_root(CUBE_12_SPEC, [16.0, 16.0])),
        );
        m.insert(
            "alexscaves:submarine",
            Arc::new(build_ac_root(
                MODEL_SUBMARINEMODEL,
                MODEL_SUBMARINEMODEL_TEX,
            )),
        );
        m.insert(
            "alexscaves:subterranodon",
            Arc::new(build_ac_root(
                MODEL_SUBTERRANODONMODEL,
                MODEL_SUBTERRANODONMODEL_TEX,
            )),
        );
        m.insert(
            "alexscaves:sugar_staff_hex",
            Arc::new(build_ac_root(CUBE_16_FLAT_SPEC, [16.0, 16.0])),
        );
        m.insert(
            "alexscaves:sweetish_fish",
            Arc::new(build_ac_root(
                MODEL_SWEETISHFISHMODEL,
                MODEL_SWEETISHFISHMODEL_TEX,
            )),
        );
        m.insert(
            "alexscaves:teletor",
            Arc::new(build_ac_root(MODEL_TELETORMODEL, MODEL_TELETORMODEL_TEX)),
        );
        m.insert(
            "alexscaves:tephra",
            Arc::new(build_ac_root(MODEL_TEPHRAMODEL, MODEL_TEPHRAMODEL_TEX)),
        );
        m.insert(
            "alexscaves:thrown_waste_drum",
            Arc::new(build_ac_root(CUBE_16_SPEC, [16.0, 16.0])),
        );
        m.insert(
            "alexscaves:tremorsaurus",
            Arc::new(build_ac_root(
                MODEL_TREMORSAURUSMODEL,
                MODEL_TREMORSAURUSMODEL_TEX,
            )),
        );
        m.insert(
            "alexscaves:tremorzilla",
            Arc::new(build_ac_root(
                MODEL_TREMORZILLAMODEL,
                MODEL_TREMORZILLAMODEL_TEX,
            )),
        );
        m.insert(
            "alexscaves:trilocaris",
            Arc::new(build_ac_root(
                MODEL_TRILOCARISMODEL,
                MODEL_TRILOCARISMODEL_TEX,
            )),
        );
        m.insert(
            "alexscaves:tripodfish",
            Arc::new(build_ac_root(
                MODEL_TRIPODFISHMODEL,
                MODEL_TRIPODFISHMODEL_TEX,
            )),
        );
        m.insert(
            "alexscaves:underzealot",
            Arc::new(build_ac_root(
                MODEL_UNDERZEALOTMODEL,
                MODEL_UNDERZEALOTMODEL_TEX,
            )),
        );
        m.insert(
            "alexscaves:vallumraptor",
            Arc::new(build_ac_root(
                MODEL_VALLUMRAPTORMODEL,
                MODEL_VALLUMRAPTORMODEL_TEX,
            )),
        );
        m.insert(
            "alexscaves:vesper",
            Arc::new(build_ac_root(MODEL_VESPERMODEL, MODEL_VESPERMODEL_TEX)),
        );
        m.insert(
            "alexscaves:watcher",
            Arc::new(build_ac_root(MODEL_WATCHERMODEL, MODEL_WATCHERMODEL_TEX)),
        );
        m.insert(
            "alexscaves:water_bolt",
            Arc::new(build_ac_root(
                MODEL_WATERBOLTMODEL,
                MODEL_WATERBOLTMODEL_TEX,
            )),
        );
        m.insert(
            "alexscaves:wave",
            Arc::new(build_ac_root(MODEL_WAVEMODEL, MODEL_WAVEMODEL_TEX)),
        );
        m.insert(
            "alexscaves:darkness_armor_model",
            Arc::new(build_ac_root(
                ARMOR_DARKNESSARMORMODEL,
                ARMOR_DARKNESSARMORMODEL_TEX,
            )),
        );
        m.insert(
            "alexscaves:diving_armor_model",
            Arc::new(build_ac_root(
                ARMOR_DIVINGARMORMODEL,
                ARMOR_DIVINGARMORMODEL_TEX,
            )),
        );
        m.insert(
            "alexscaves:gingerbread_armor_model",
            Arc::new(build_ac_root(
                ARMOR_GINGERBREADARMORMODEL,
                ARMOR_GINGERBREADARMORMODEL_TEX,
            )),
        );
        m.insert(
            "alexscaves:hazmat_armor_model",
            Arc::new(build_ac_root(
                ARMOR_HAZMATARMORMODEL,
                ARMOR_HAZMATARMORMODEL_TEX,
            )),
        );
        m.insert(
            "alexscaves:primordial_armor_model",
            Arc::new(build_ac_root(
                ARMOR_PRIMORDIALARMORMODEL,
                ARMOR_PRIMORDIALARMORMODEL_TEX,
            )),
        );
        m.insert(
            "alexscaves:rainbounce_armor_model",
            Arc::new(build_ac_root(
                ARMOR_RAINBOUNCEARMORMODEL,
                ARMOR_RAINBOUNCEARMORMODEL_TEX,
            )),
        );
        m
    });
    map.get(id).cloned()
}

pub fn body(m: &Mob) -> Option<(&'static str, &'static str)> {
    let _st = anim_progress(m);
    match m.kind.id.as_str() {
        "alexscaves:atlatitan" => Some(("alexscaves:atlatitan", "alexscaves:entity/atlatitan")),
        "alexscaves:beholder_eye" => {
            Some(("alexscaves:beholder_eye", "alexscaves:entity/beholder_eye"))
        }
        "alexscaves:boat" => Some(("alexscaves:boat", "alexscaves:entity/boat/pewen_boat")),
        "alexscaves:boundroid" => {
            let tex = if m.extra.ints[0] > 0 {
                "alexscaves:entity/boundroid_scared"
            } else {
                "alexscaves:entity/boundroid"
            };
            Some(("alexscaves:boundroid", tex))
        }
        "alexscaves:boundroid_winch" => Some((
            "alexscaves:boundroid_winch",
            "alexscaves:entity/boundroid_winch",
        )),
        "alexscaves:brainiac" => Some(("alexscaves:brainiac", "alexscaves:entity/brainiac")),
        "alexscaves:burrowing_arrow" => Some((
            "alexscaves:burrowing_arrow",
            "alexscaves:entity/burrowing_arrow",
        )),
        "alexscaves:candicorn" => {
            let tex = match m.extra.variant % 5 {
                1 => "alexscaves:entity/candicorn_1",
                2 => "alexscaves:entity/candicorn_2",
                3 => "alexscaves:entity/candicorn_3",
                4 => "alexscaves:entity/candicorn_4",
                _ => "alexscaves:entity/candicorn_0",
            };
            Some(("alexscaves:candicorn", tex))
        }
        "alexscaves:candy_cane_hook" => Some((
            "alexscaves:candy_cane_hook",
            "alexscaves:entity/candy_cane_hook",
        )),
        "alexscaves:caniac" => Some(("alexscaves:caniac", "alexscaves:entity/caniac")),
        "alexscaves:caramel_cube" => Some((
            "alexscaves:caramel_cube",
            match m.extra.size {
                2 => "alexscaves:entity/caramel_cube/caramel_cube_large",
                1 => "alexscaves:entity/caramel_cube/caramel_cube_medium",
                _ => "alexscaves:entity/caramel_cube/caramel_cube_small",
            },
        )),
        "alexscaves:chest_boat" => Some(("alexscaves:chest_boat", "alexscaves:entity/boat/chest")),
        "alexscaves:cinder_brick" => {
            Some(("alexscaves:cinder_brick", "alexscaves:item/cinder_brick"))
        }
        "alexscaves:corrodent" => Some(("alexscaves:corrodent", "alexscaves:entity/corrodent")),
        "alexscaves:crushed_block" => {
            Some(("alexscaves:crushed_block", "alexscaves:block/limestone"))
        }
        "alexscaves:dark_arrow" => Some(("alexscaves:dark_arrow", "alexscaves:entity/dark_arrow")),
        "alexscaves:deep_one" => {
            Some(("alexscaves:deep_one", "alexscaves:entity/deep_one/deep_one"))
        }
        "alexscaves:deep_one_knight" => Some((
            "alexscaves:deep_one_knight",
            "alexscaves:entity/deep_one/deep_one_knight",
        )),
        "alexscaves:deep_one_mage" => Some((
            "alexscaves:deep_one_mage",
            "alexscaves:entity/deep_one/deep_one_mage",
        )),
        "alexscaves:desolate_dagger" => Some((
            "alexscaves:desolate_dagger",
            "alexscaves:item/desolate_dagger",
        )),
        "alexscaves:dinosaur_spirit" => Some((
            "alexscaves:dinosaur_spirit",
            "alexscaves:entity/vallumraptor",
        )),
        "alexscaves:extinction_spear" => Some((
            "alexscaves:extinction_spear",
            "alexscaves:entity/extinction_spear",
        )),
        "alexscaves:falling_frostmint" => {
            Some(("alexscaves:falling_frostmint", "alexscaves:block/frostmint"))
        }
        "alexscaves:falling_guano" => Some(("alexscaves:falling_guano", "alexscaves:block/guano")),
        "alexscaves:falling_tree_block" => Some((
            "alexscaves:falling_tree_block",
            "alexscaves:block/pewen/pewen_log",
        )),
        "alexscaves:ferrouslime" => {
            Some(("alexscaves:ferrouslime", "alexscaves:entity/ferrouslime"))
        }
        "alexscaves:floater" => Some(("alexscaves:floater", "alexscaves:entity/floater")),
        "alexscaves:forsaken" => Some(("alexscaves:forsaken", "alexscaves:entity/forsaken")),
        "alexscaves:frostmint_spear" => Some((
            "alexscaves:frostmint_spear",
            "alexscaves:entity/frostmint_spear",
        )),
        "alexscaves:gammaroach" => Some(("alexscaves:gammaroach", "alexscaves:entity/gammaroach")),
        "alexscaves:gingerbread_man" => Some((
            "alexscaves:gingerbread_man",
            "alexscaves:entity/gingerbread_man/gingerbread_man_0",
        )),
        "alexscaves:gloomoth" => Some(("alexscaves:gloomoth", "alexscaves:entity/gloomoth")),
        "alexscaves:gossamer_worm" => Some((
            "alexscaves:gossamer_worm",
            "alexscaves:entity/gossamer_worm",
        )),
        "alexscaves:grottoceratops" => {
            let tex = if m.is_baby() {
                "alexscaves:entity/grottoceratops_baby"
            } else {
                "alexscaves:entity/grottoceratops"
            };
            Some(("alexscaves:grottoceratops", tex))
        }
        "alexscaves:guano" => Some(("alexscaves:guano", "alexscaves:item/guano")),
        "alexscaves:gum_worm" => Some(("alexscaves:gum_worm", "alexscaves:entity/gum_worm")),
        "alexscaves:gum_worm_segment" => Some((
            "alexscaves:gum_worm_segment",
            "alexscaves:entity/gum_worm_segment_0",
        )),
        "alexscaves:gumball" => Some(("alexscaves:gumball", "alexscaves:entity/gumball/gumball_0")),
        "alexscaves:gumbeeper" => {
            let tex = if m.extra.charged {
                "alexscaves:entity/gumbeeper_charged"
            } else {
                "alexscaves:entity/gumbeeper"
            };
            Some(("alexscaves:gumbeeper", tex))
        }
        "alexscaves:gummy_bear" => {
            let tex = match m.extra.variant % 5 {
                1 => "alexscaves:entity/gummy_bear_blue",
                2 => "alexscaves:entity/gummy_bear_green",
                3 => "alexscaves:entity/gummy_bear_pink",
                4 => "alexscaves:entity/gummy_bear_yellow",
                _ => "alexscaves:entity/gummy_bear_red",
            };
            Some(("alexscaves:gummy_bear", tex))
        }
        "alexscaves:hullbreaker" => {
            Some(("alexscaves:hullbreaker", "alexscaves:entity/hullbreaker"))
        }
        "alexscaves:ink_bomb" => Some(("alexscaves:ink_bomb", "alexscaves:item/ink_bomb")),
        "alexscaves:lanternfish" => {
            Some(("alexscaves:lanternfish", "alexscaves:entity/lanternfish"))
        }
        "alexscaves:licowitch" => Some(("alexscaves:licowitch", "alexscaves:entity/licowitch")),
        "alexscaves:limestone_spear" => Some((
            "alexscaves:limestone_spear",
            "alexscaves:entity/limestone_spear",
        )),
        "alexscaves:luxtructosaurus" => Some((
            "alexscaves:luxtructosaurus",
            "alexscaves:entity/luxtructosaurus",
        )),
        "alexscaves:magnetic_weapon" => Some((
            "alexscaves:magnetic_weapon",
            "alexscaves:entity/galena_gauntlet",
        )),
        "alexscaves:magnetron" => Some(("alexscaves:magnetron", "alexscaves:entity/magnetron")),
        "alexscaves:melted_caramel" => Some((
            "alexscaves:melted_caramel",
            "alexscaves:entity/caramel_cube/melted_caramel",
        )),
        "alexscaves:mine_guardian" => Some((
            "alexscaves:mine_guardian",
            "alexscaves:entity/mine_guardian",
        )),
        "alexscaves:mine_guardian_anchor" => Some((
            "alexscaves:mine_guardian_anchor",
            "alexscaves:entity/mine_guardian_anchor",
        )),
        "alexscaves:moving_metal_block" => Some((
            "alexscaves:moving_metal_block",
            "alexscaves:block/metal_scaffolding_side",
        )),
        "alexscaves:notor" => Some(("alexscaves:notor", "alexscaves:entity/notor")),
        "alexscaves:nuclear_bomb" => Some((
            "alexscaves:nuclear_bomb",
            "alexscaves:block/nuclear_bomb_side_0",
        )),
        "alexscaves:nuclear_explosion" => Some((
            "alexscaves:nuclear_explosion",
            "alexscaves:entity/mushroom_cloud",
        )),
        "alexscaves:nucleeper" => {
            let tex = if m.extra.charged {
                "alexscaves:entity/nucleeper/nucleeper_charged"
            } else {
                "alexscaves:entity/nucleeper/nucleeper"
            };
            Some(("alexscaves:nucleeper", tex))
        }
        "alexscaves:quarry_smasher" => Some((
            "alexscaves:quarry_smasher",
            "alexscaves:entity/quarry_smasher",
        )),
        "alexscaves:radgill" => Some(("alexscaves:radgill", "alexscaves:entity/radgill")),
        "alexscaves:raycat" => Some(("alexscaves:raycat", "alexscaves:entity/raycat")),
        "alexscaves:relicheirus" => {
            Some(("alexscaves:relicheirus", "alexscaves:entity/relicheirus"))
        }
        "alexscaves:sea_pig" => Some(("alexscaves:sea_pig", "alexscaves:entity/sea_pig")),
        "alexscaves:seeking_arrow" => Some((
            "alexscaves:seeking_arrow",
            "alexscaves:entity/seeking_arrow",
        )),
        "alexscaves:soda_bottle_rocket" => Some((
            "alexscaves:soda_bottle_rocket",
            "alexscaves:item/purple_soda_bottle_rocket",
        )),
        "alexscaves:spinning_peppermint" => Some((
            "alexscaves:spinning_peppermint",
            "alexscaves:item/peppermint_powder",
        )),
        "alexscaves:submarine" => Some((
            "alexscaves:submarine",
            "alexscaves:entity/submarine/submarine",
        )),
        "alexscaves:subterranodon" => Some((
            "alexscaves:subterranodon",
            "alexscaves:entity/subterranodon",
        )),
        "alexscaves:sugar_staff_hex" => Some((
            "alexscaves:sugar_staff_hex",
            "alexscaves:entity/sugar_staff_hex",
        )),
        "alexscaves:sweetish_fish" => {
            let tex = match m.extra.variant % 5 {
                1 => "alexscaves:entity/sweetish_fish_blue",
                2 => "alexscaves:entity/sweetish_fish_green",
                3 => "alexscaves:entity/sweetish_fish_pink",
                4 => "alexscaves:entity/sweetish_fish_yellow",
                _ => "alexscaves:entity/sweetish_fish_red",
            };
            Some(("alexscaves:sweetish_fish", tex))
        }
        "alexscaves:teletor" => Some(("alexscaves:teletor", "alexscaves:entity/teletor")),
        "alexscaves:tephra" => Some(("alexscaves:tephra", "alexscaves:entity/tephra")),
        "alexscaves:thrown_waste_drum" => Some((
            "alexscaves:thrown_waste_drum",
            "alexscaves:block/waste_drum",
        )),
        "alexscaves:tremorsaurus" => {
            Some(("alexscaves:tremorsaurus", "alexscaves:entity/tremorsaurus"))
        }
        "alexscaves:tremorzilla" => Some((
            "alexscaves:tremorzilla",
            "alexscaves:entity/tremorzilla/tremorzilla",
        )),
        "alexscaves:trilocaris" => Some(("alexscaves:trilocaris", "alexscaves:entity/trilocaris")),
        "alexscaves:tripodfish" => Some(("alexscaves:tripodfish", "alexscaves:entity/tripodfish")),
        "alexscaves:underzealot" => {
            Some(("alexscaves:underzealot", "alexscaves:entity/underzealot"))
        }
        "alexscaves:vallumraptor" => {
            // Exact `VallumraptorRenderer.getTextureLocation`:
            // custom name "alan" (case-insensitive) -> alan[_elder];
            // altSkin (`m.extra.variant`): 1 -> retro[_elder], 2 -> tectonic[_elder], else base[_elder].
            let elder = m.extra.flag;
            let is_alan = m
                .custom_name
                .as_deref()
                .is_some_and(|n| n.eq_ignore_ascii_case("alan"));
            let tex = if is_alan {
                if elder {
                    "alexscaves:entity/vallumraptor_alan_elder"
                } else {
                    "alexscaves:entity/vallumraptor_alan"
                }
            } else {
                match (m.extra.variant, elder) {
                    (1, true) => "alexscaves:entity/vallumraptor_retro_elder",
                    (1, false) => "alexscaves:entity/vallumraptor_retro",
                    (2, true) => "alexscaves:entity/vallumraptor_tectonic_elder",
                    (2, false) => "alexscaves:entity/vallumraptor_tectonic",
                    (_, true) => "alexscaves:entity/vallumraptor_elder",
                    (_, false) => "alexscaves:entity/vallumraptor",
                }
            };
            Some(("alexscaves:vallumraptor", tex))
        }
        "alexscaves:vesper" => Some(("alexscaves:vesper", "alexscaves:entity/vesper")),
        "alexscaves:watcher" => Some(("alexscaves:watcher", "alexscaves:entity/watcher")),
        "alexscaves:water_bolt" => Some((
            "alexscaves:water_bolt",
            "alexscaves:entity/deep_one/water_bolt",
        )),
        "alexscaves:wave" => Some(("alexscaves:wave", "alexscaves:entity/deep_one/wave_0")),
        _ => None,
    }
}

/// Builds one of the 6 custom 3D Alex's Caves armor meshes (`DarknessArmorModel`,
/// `DivingArmorModel`, `GingerbreadArmorModel`, `HazmatArmorModel`, `PrimordialArmorModel`,
/// `RainbounceArmorModel`).
pub fn build_alexscaves_armor(armor_id: &str) -> Option<Arc<Part>> {
    match armor_id {
        "DarknessArmorModel" | "darkness" => model("alexscaves:darkness_armor_model"),
        "DivingArmorModel" | "diving" => model("alexscaves:diving_armor_model"),
        "GingerbreadArmorModel" | "gingerbread" => model("alexscaves:gingerbread_armor_model"),
        "HazmatArmorModel" | "hazmat" => model("alexscaves:hazmat_armor_model"),
        "PrimordialArmorModel" | "primordial" => model("alexscaves:primordial_armor_model"),
        "RainbounceArmorModel" | "rainbounce" => model("alexscaves:rainbounce_armor_model"),
        _ => None,
    }
}

/// All 14 Alex's Caves entity `RenderLayer`s:
/// `ACPotionEffectLayer`, `AtlatitanRiderLayer`, `BrainiacBackBarrelLayer`, `CandicornRiderLayer`,
/// `ForsakenHeldMobLayer`, `GumbeeperEnergySwirlLayer`, `GummyBearHeldMobLayer`,
/// `LicowitchPossessionLayer`, `NucleeperEnergySwirlLayer`, `RelicheirusHeldTrilocarisLayer`,
/// `SubterranodonRiderLayer`, `TremorsaurusHeldMobLayer`, `TremorsaurusRiderLayer`,
/// `TremorzillaRiderLayer`.
pub fn layers(m: &Mob) -> Vec<crate::mobs::render::Layer> {
    let mut out = Vec::new();
    let _st = anim_progress(m);
    let push_glow = |out: &mut Vec<crate::mobs::render::Layer>,
                     model: &'static str,
                     tex: &'static str,
                     full_bright: bool,
                     color: u32| {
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
    match m.kind.id.as_str() {
        "alexscaves:brainiac" => push_glow(
            &mut out,
            "alexscaves:brainiac",
            "alexscaves:entity/brainiac_glow",
            true,
            0xFFFF_FFFF,
        ), // BrainiacBackBarrelLayer
        "alexscaves:boundroid_winch" => push_glow(
            &mut out,
            "alexscaves:boundroid_winch",
            "alexscaves:entity/boundroid_winch_glow",
            true,
            0xFFFF_FFFF,
        ),
        "alexscaves:corrodent" => push_glow(
            &mut out,
            "alexscaves:corrodent",
            "alexscaves:entity/corrodent_eyes",
            true,
            0xFFFF_FFFF,
        ),
        "alexscaves:deep_one" => push_glow(
            &mut out,
            "alexscaves:deep_one",
            "alexscaves:entity/deep_one/deep_one_glow",
            true,
            0xFFFF_FFFF,
        ),
        "alexscaves:deep_one_knight" => push_glow(
            &mut out,
            "alexscaves:deep_one_knight",
            "alexscaves:entity/deep_one/deep_one_knight_glow",
            true,
            0xFFFF_FFFF,
        ),
        "alexscaves:deep_one_mage" => push_glow(
            &mut out,
            "alexscaves:deep_one_mage",
            "alexscaves:entity/deep_one/deep_one_mage_glow",
            true,
            0xFFFF_FFFF,
        ),
        "alexscaves:ferrouslime" => push_glow(
            &mut out,
            "alexscaves:ferrouslime",
            "alexscaves:entity/ferrouslime_eyes",
            true,
            0xFFFF_FFFF,
        ),
        "alexscaves:forsaken" => push_glow(
            &mut out,
            "alexscaves:forsaken",
            "alexscaves:entity/forsaken_eyes",
            true,
            0xFFFF_FFFF,
        ), // ForsakenHeldMobLayer
        "alexscaves:gammaroach" => push_glow(
            &mut out,
            "alexscaves:gammaroach",
            "alexscaves:entity/gammaroach_eyes",
            true,
            0xFFFF_FFFF,
        ),
        "alexscaves:gloomoth" => push_glow(
            &mut out,
            "alexscaves:gloomoth",
            "alexscaves:entity/gloomoth_eyespots",
            true,
            0xFFFF_FFFF,
        ),
        "alexscaves:gumbeeper" if m.extra.charged => {
            // GumbeeperEnergySwirlLayer
            push_glow(
                &mut out,
                "alexscaves:gumbeeper",
                "alexscaves:entity/gumbeeper_charged",
                true,
                0xBFFF_E6FF,
            );
        }
        "alexscaves:gummy_bear" => {
            // GummyBearHeldMobLayer
            push_glow(
                &mut out,
                "alexscaves:gummy_bear",
                "alexscaves:entity/gummy_bear_innards",
                false,
                0xD8FF_FFFF,
            );
        }
        "alexscaves:hullbreaker" => push_glow(
            &mut out,
            "alexscaves:hullbreaker",
            "alexscaves:entity/hullbreaker_glow",
            true,
            0xFFFF_FFFF,
        ),
        "alexscaves:lanternfish" => push_glow(
            &mut out,
            "alexscaves:lanternfish",
            "alexscaves:entity/lanternfish_glow",
            true,
            0xFFFF_FFFF,
        ),
        "alexscaves:licowitch" => {
            // LicowitchPossessionLayer
            push_glow(
                &mut out,
                "alexscaves:licowitch",
                "alexscaves:entity/purple_witch",
                true,
                0x8CD8_73FF,
            );
        }
        "alexscaves:magnetron" => {
            let tex = if m.extra.variant % 2 == 1 {
                "alexscaves:entity/magnetron_glow_blue"
            } else {
                "alexscaves:entity/magnetron_glow_red"
            };
            push_glow(&mut out, "alexscaves:magnetron", tex, true, 0xFFFF_FFFF);
            push_glow(
                &mut out,
                "alexscaves:magnetron",
                "alexscaves:entity/magnetron_glow_eyes",
                true,
                0xFFFF_FFFF,
            );
        }
        "alexscaves:notor" => {
            push_glow(
                &mut out,
                "alexscaves:notor",
                "alexscaves:entity/notor_glow",
                true,
                0xFFFF_FFFF,
            );
            push_glow(
                &mut out,
                "alexscaves:notor",
                "alexscaves:entity/notor_eyes",
                true,
                0xFFFF_FFFF,
            );
        }
        "alexscaves:nucleeper" => {
            // NucleeperEnergySwirlLayer
            let col = if m.extra.charged {
                0xE6FF_FFFF
            } else {
                0x73FF_FFFF
            };
            push_glow(
                &mut out,
                "alexscaves:nucleeper",
                "alexscaves:entity/nucleeper/nucleeper_glow",
                true,
                col,
            );
        }
        "alexscaves:radgill" => push_glow(
            &mut out,
            "alexscaves:radgill",
            "alexscaves:entity/radgill_eyes",
            true,
            0xFFFF_FFFF,
        ),
        "alexscaves:raycat" => {
            // `ACRenderTypes` `eye_alpha` + `radiation_glow`
            out.push(crate::mobs::render::Layer {
                model: "alexscaves:raycat".into(),
                texture: "alexscaves:entity/raycat_eyes".into(),
                color: 0xFFFF_FFFF,
                full_bright: true,
                scroll: 0.0,
                bloom_pass: true,
                translucent_eyes: true,
            });
        }
        "alexscaves:teletor" => push_glow(
            &mut out,
            "alexscaves:teletor",
            "alexscaves:entity/teletor_glow",
            true,
            0xFFFF_FFFF,
        ),
        "alexscaves:luxtructosaurus" => out.push(crate::mobs::render::Layer {
            model: "alexscaves:luxtructosaurus".into(),
            texture: "alexscaves:entity/luxtructosaurus_enraged_glow".into(),
            color: 0xFFFF_FFFF,
            full_bright: true,
            scroll: 0.0,
            bloom_pass: true,
            translucent_eyes: true,
        }),
        "alexscaves:watcher" => push_glow(
            &mut out,
            "alexscaves:watcher",
            "alexscaves:entity/watcher_eyespots",
            true,
            0xFFFF_FFFF,
        ),
        "alexscaves:mine_guardian" => {
            if m.extra.flag2 {
                push_glow(
                    &mut out,
                    "alexscaves:mine_guardian",
                    "alexscaves:entity/mine_guardian_sleeping",
                    false,
                    0xFFFF_FFFF,
                );
            } else {
                push_glow(
                    &mut out,
                    "alexscaves:mine_guardian",
                    "alexscaves:entity/mine_guardian_eye",
                    true,
                    0xFFFF_FFFF,
                );
            }
        }
        "alexscaves:quarry_smasher" => push_glow(
            &mut out,
            "alexscaves:quarry_smasher",
            "alexscaves:entity/quarry_smasher_glow",
            true,
            0xFFFF_FFFF,
        ),
        "alexscaves:sea_pig" => out.push(crate::mobs::render::Layer {
            model: "alexscaves:sea_pig".into(),
            texture: "alexscaves:entity/sea_pig_innards".into(),
            color: 0xC8FF_FFFF,
            full_bright: false,
            scroll: 0.0,
            bloom_pass: false,
            translucent_eyes: true,
        }),
        "alexscaves:submarine" => push_glow(
            &mut out,
            "alexscaves:submarine",
            "alexscaves:entity/submarine/submarine_glow",
            true,
            0xFFFF_FFFF,
        ),
        "alexscaves:water_bolt" => out.push(crate::mobs::render::Layer {
            model: "alexscaves:water_bolt".into(),
            texture: "alexscaves:entity/deep_one/water_bolt_overlay".into(),
            color: 0xCCFF_FFFF,
            full_bright: true,
            scroll: 0.04,
            bloom_pass: false,
            translucent_eyes: true,
        }),
        "alexscaves:wave" => {
            let tex = match (m.age / 2) % 4 {
                0 => "alexscaves:entity/deep_one/wave_overlay_0",
                1 => "alexscaves:entity/deep_one/wave_overlay_1",
                2 => "alexscaves:entity/deep_one/wave_overlay_2",
                _ => "alexscaves:entity/deep_one/wave_overlay_3",
            };
            out.push(crate::mobs::render::Layer {
                model: "alexscaves:wave".into(),
                texture: tex.into(),
                color: 0xD8FF_FFFF,
                full_bright: false,
                scroll: 0.0,
                bloom_pass: false,
                translucent_eyes: true,
            });
        }
        "alexscaves:gingerbread_man" if m.extra.tame => {
            push_glow(
                &mut out,
                "alexscaves:gingerbread_man",
                "alexscaves:entity/gingerbread_man/gingerbread_man_team_overlay",
                false,
                0xFFFF_FFFF,
            );
        }
        "alexscaves:tremorzilla" => {
            // TremorzillaRiderLayer + `ACRenderTypes` `radiation_glow` / `blue_radiation_glow`
            let powered = m.extra.charged || m.anim.attack_anim > 0.0 || m.ai.target.is_some();
            let tex = match (m.extra.variant, powered) {
                (1, true) => "alexscaves:entity/tremorzilla/tremorzilla_retro_glow_powered",
                (1, false) => "alexscaves:entity/tremorzilla/tremorzilla_retro_glow",
                (2, true) => "alexscaves:entity/tremorzilla/tremorzilla_tectonic_glow_powered",
                (2, false) => "alexscaves:entity/tremorzilla/tremorzilla_tectonic_glow",
                (_, true) => "alexscaves:entity/tremorzilla/tremorzilla_glow_powered",
                (_, false) => "alexscaves:entity/tremorzilla/tremorzilla_glow",
            };
            out.push(crate::mobs::render::Layer {
                model: "alexscaves:tremorzilla".into(),
                texture: tex.into(),
                color: 0xFFFF_FFFF,
                full_bright: true,
                scroll: 0.0,
                bloom_pass: powered,
                translucent_eyes: true,
            });
        }
        _ => {}
    }
    // `ACPotionEffectLayer`: irradiated / charged mobs display a subtle glowing radiation tint pass
    if m.extra.ints[3] > 0
        && let Some((model_key, base_tex)) = body(m)
    {
        out.push(crate::mobs::render::Layer {
            model: model_key.into(),
            texture: base_tex.into(),
            color: 0x5538_FF45,
            full_bright: true,
            scroll: 0.0,
            bloom_pass: false,
            translucent_eyes: true,
        });
    }
    out
}

pub fn setup_anim(m: &Mob, s: &State, p: &mut Poses) {
    if super::alexscaves_anims::apply_java_anim(m, s, p) {
        return;
    }
    let _st = anim_progress(m);
    let walk_sp = s.speed;
    let walk_pos = s.pos;
    let age = s.age;

    face_target(
        p,
        s.y_rot,
        s.x_rot,
        2.0,
        &["head", "headPivot", "neck", "neckSlope"],
    );

    // Idle breathing / tail sway / mechanical wheels shared across all Alex's Caves creatures
    let idle_tail = 0.35 + walk_sp * 0.65;
    for (idx, bone) in [
        "tail",
        "tail1",
        "tail2",
        "tail3",
        "tail4",
        "tailTip",
        "tailFlipper",
        "btailFin",
        "tailfin",
    ]
    .iter()
    .enumerate()
    {
        swing(
            p,
            bone,
            0.32,
            0.22 + 0.04 * idx as f32,
            false,
            -(idx as f32) * 0.85,
            0.0,
            age,
            idle_tail,
        );
    }
    for (l_ant, r_ant) in [
        ("lantennae", "rantennae"),
        ("lfrontAntennae", "rfrontAntennae"),
        ("lbackAntennae", "rbackAntennae"),
    ] {
        walk(p, l_ant, 0.35, 0.16, false, 0.0, 0.0, age, 1.0);
        walk(p, r_ant, 0.35, 0.16, true, 0.4, 0.0, age, 1.0);
    }
    for bone in ["antennae", "antennae2"] {
        walk(p, bone, 0.3, 0.15, false, 0.0, 0.0, age, 1.0);
    }
    for spin_bone in [
        "wheel",
        "coin_Wheel",
        "propeller",
        "backpropeller",
        "leftpropeller",
        "rightpropeller",
    ] {
        // Monotonic phase (`age` + `walk_pos`): never `age * variable_speed`, which reverses when decelerating.
        p.get(spin_bone)[5] += age * 0.18 + walk_pos * 0.72;
    }

    match m.kind.id.as_str() {
        "alexscaves:subterranodon"
        | "alexscaves:gloomoth"
        | "alexscaves:vesper"
        | "alexscaves:notor" => {
            let flap_spd = if m.kind.id == "alexscaves:gloomoth" {
                0.85
            } else {
                0.55
            };
            for (lw, rw) in [
                ("lwing", "rwing"),
                ("lWing", "rWing"),
                ("lWing_b", "rWing_b"),
                ("lWing_s", "rWing_s"),
                ("lwingTip", "rwingTip"),
                ("leftWing", "rightWing"),
            ] {
                flap(p, lw, flap_spd, 0.65, false, 0.0, 0.0, age, 1.0);
                flap(p, rw, flap_spd, 0.65, true, 0.0, 0.0, age, 1.0);
            }
            for (ll, rl) in [("lleg", "rleg"), ("lleg2", "rleg2"), ("lleg3", "rleg3")] {
                walk(p, ll, 0.4, 0.35, false, 0.0, 0.0, walk_pos, walk_sp);
                walk(p, rl, 0.4, 0.35, true, 0.0, 0.0, walk_pos, walk_sp);
            }
            bob(p, "body", 0.3, 0.35, false, age, 1.0);
        }
        "alexscaves:lanternfish"
        | "alexscaves:radgill"
        | "alexscaves:sweetish_fish"
        | "alexscaves:tripodfish"
        | "alexscaves:sea_pig"
        | "alexscaves:gossamer_worm"
        | "alexscaves:hullbreaker"
        | "alexscaves:deep_one"
        | "alexscaves:deep_one_knight"
        | "alexscaves:deep_one_mage"
        | "alexscaves:trilocaris" => {
            let swim_amp = 0.65 + walk_sp;
            swing(p, "body", 0.42, 0.16, false, 0.0, 0.0, age, swim_amp);
            for (lf, rf) in [
                ("lfin", "rfin"),
                ("leftfin", "rightfin"),
                ("lflipper", "rflipper"),
                ("lflipper2", "rflipper2"),
                ("lflipper3", "rflipper3"),
                ("lflipperFront", "rflipperFront"),
                ("lflipperBack", "rflipperBack"),
                ("lflipperBack2", "rflipperBack2"),
                ("lflipperBack3", "rflipperBack3"),
                ("lflipperBack4", "rflipperBack4"),
                ("lflipperBack5", "rflipperBack5"),
                ("lflipperBack6", "rflipperBack6"),
                ("lflipperBack7", "rflipperBack7"),
            ] {
                flap(p, lf, 0.45, 0.35, false, 0.0, 0.0, age, swim_amp);
                flap(p, rf, 0.45, 0.35, true, 0.0, 0.0, age, swim_amp);
            }
            swing(p, "bottom_fin", 0.45, 0.25, false, 0.6, 0.0, age, swim_amp);
            swing(
                p,
                "bottomFlipper",
                0.45,
                0.25,
                false,
                0.6,
                0.0,
                age,
                swim_amp,
            );
            for (idx, tent) in [
                "bigTentaclebottom",
                "bigTentaclebottom2",
                "bigTentaclebottom3",
                "bigTentaclebottom4",
                "bigTentacleleftArm",
                "bigTentacleleftBack",
                "bigTentacleleftFront",
                "bigTentaclerightArm",
                "bigTentaclerightBack",
                "bigTentaclerightFront",
                "smTentacleback",
                "smTentaclefront",
                "smTentacleleft",
                "smTentacleright",
            ]
            .iter()
            .enumerate()
            {
                let inv = idx % 2 == 1;
                walk(
                    p,
                    tent,
                    0.35,
                    0.35,
                    inv,
                    idx as f32 * 0.5,
                    0.0,
                    age,
                    0.8 + walk_sp,
                );
            }
            for (ll, rl) in [
                ("lleg", "rleg"),
                ("lleg1", "rleg1"),
                ("lleg2", "rleg2"),
                ("lleg3", "rleg3"),
                ("lleg4", "rleg4"),
            ] {
                walk(p, ll, 0.5, 0.55, false, 0.0, 0.0, walk_pos, walk_sp);
                walk(p, rl, 0.5, 0.55, true, 0.0, 0.0, walk_pos, walk_sp);
            }
            for (la, ra) in [("larm", "rarm"), ("leftArm", "rightArm")] {
                walk(p, la, 0.45, 0.45, true, 0.0, 0.0, walk_pos, walk_sp);
                walk(p, ra, 0.45, 0.45, false, 0.0, 0.0, walk_pos, walk_sp);
            }
        }
        _ => {
            // Walk ALL bipedal, quadrupedal, insectoid, and giant boss leg/arm bone names
            for (ll, rl) in [
                ("lleg", "rleg"),
                ("lleg1", "rleg1"),
                ("lleg2", "rleg2"),
                ("lleg3", "rleg3"),
                ("lleg4", "rleg4"),
                ("leftLeg", "rightLeg"),
                ("left_Leg", "right_Leg"),
                ("left_backLeg", "right_backLeg"),
                ("left_leg_gingerbread", "right_leg_gingerbread"),
                ("lthigh", "rthigh"),
                ("lcalf", "rcalf"),
                ("lfoot", "rfoot"),
                ("lfoot1", "rfoot2"),
            ] {
                walk(p, ll, 0.5, 0.65, false, 0.0, 0.0, walk_pos, walk_sp);
                walk(p, rl, 0.5, 0.65, true, 0.0, 0.0, walk_pos, walk_sp);
            }
            for (la, ra) in [
                ("larm", "rarm"),
                ("leftArm", "rightArm"),
                ("left_Arm", "right_Arm"),
                ("left_frontLeg", "right_frontLeg"),
                ("left_arm_gingerbread", "right_arm_gingerbread"),
                ("lupperArm", "rupperArm"),
                ("lforeArm", "rforeArm"),
            ] {
                walk(p, la, 0.5, 0.55, true, 0.0, 0.0, walk_pos, walk_sp);
                walk(p, ra, 0.5, 0.55, false, 0.0, 0.0, walk_pos, walk_sp);
            }
            bob(p, "body", 0.3, 0.25, false, walk_pos, walk_sp);
            bob(p, "chest", 0.3, 0.15, false, walk_pos, walk_sp);
        }
    }

    // Per-species Citadel timed animations & 1:1 `showModel` bone visibility for Alex's Caves creatures
    match m.kind.id.as_str() {
        "alexscaves:boundroid" => anim_boundroid(m, s, p),
        "alexscaves:brainiac" => anim_brainiac(m, s, p),
        "alexscaves:candicorn" => anim_candicorn(m, s, p),
        "alexscaves:caniac" => anim_caniac(m, s, p),
        "alexscaves:corrodent" => anim_corrodent(m, s, p),
        "alexscaves:deep_one" => anim_deep_one(m, s, p),
        "alexscaves:deep_one_knight" => anim_deep_one_knight(m, s, p),
        "alexscaves:deep_one_mage" => anim_deep_one_mage(m, s, p),
        "alexscaves:forsaken" => anim_forsaken(m, s, p),
        "alexscaves:gammaroach" => anim_gammaroach(m, s, p),
        "alexscaves:gingerbread_man" => anim_gingerbread_man(m, s, p),
        "alexscaves:grottoceratops" => anim_grottoceratops(m, s, p),
        "alexscaves:gum_worm_segment" => anim_gum_worm_segment(m, s, p),
        "alexscaves:gummy_bear" => anim_gummy_bear(m, s, p),
        "alexscaves:hullbreaker" => anim_hullbreaker(m, s, p),
        "alexscaves:licowitch" => anim_licowitch(m, s, p),
        "alexscaves:magnetron" => anim_magnetron(m, s, p),
        "alexscaves:mushroom_cloud" => anim_mushroom_cloud(m, s, p),
        "alexscaves:relicheirus" => anim_relicheirus(m, s, p),
        "alexscaves:submarine" => anim_submarine(m, s, p),
        "alexscaves:teletor" => anim_teletor(m, s, p),
        "alexscaves:tremorsaurus" => anim_tremorsaurus(m, s, p),
        "alexscaves:tremorzilla" => anim_tremorzilla(m, s, p),
        "alexscaves:underzealot" => anim_underzealot(m, s, p),
        "alexscaves:vallumraptor" => anim_vallumraptor(m, s, p),
        "alexscaves:vesper" => anim_vesper(m, s, p),
        "alexscaves:watcher" => anim_watcher(m, s, p),
        _ => {
            if m.anim.attack_anim > 0.0 || s.swing > 0.0 {
                let phase = (age * 0.45).sin();
                p.get("head")[3] += rad(phase * 18.0);
                for jaw in ["jaw", "bottom_Jaw", "ljaw"] {
                    p.get(jaw)[3] += rad(phase.abs() * 34.0);
                }
                p.get("top_Jaw")[3] -= rad(phase.abs() * 20.0);
                p.get("tjaw")[3] -= rad(phase.abs() * 18.0);
                for arm in [
                    "larm",
                    "rarm",
                    "left_Arm",
                    "right_Arm",
                    "leftArm",
                    "rightArm",
                    "lupperArm",
                    "rupperArm",
                ] {
                    p.get(arm)[3] += rad(-phase * 35.0);
                }
            }
        }
    }
    let _ = (progress_rotation_prev, PI);
}

#[inline]
fn ac_atk_phase(m: &Mob, s: &State) -> f32 {
    if m.anim.attack_anim > 0.0 || s.swing > 0.0 {
        (s.swing * PI).sin().abs().max(m.anim.attack_anim)
    } else {
        0.0
    }
}

fn anim_boundroid(m: &Mob, s: &State, p: &mut Poses) {
    // `BoundroidModel.showChains`: toggle chain/bump attachments when suspended vs slammed
    let grounded = m.on_ground && !m.extra.flag;
    p.visible("bump1", !grounded);
    p.visible("bump2", !grounded);
    let hover = (s.age * 0.16).sin();
    p.get("head")[1] += hover * 0.5;
}

fn anim_brainiac(m: &Mob, s: &State, p: &mut Poses) {
    let a = ac_atk_phase(m, s);
    let mode = (m.id as usize + (s.age as usize / 40)) % 4;
    // `BrainiacModel`: tongue only extends during tongue-launch attack (`getShootTongueAmount > 0`)
    p.visible("tongue", a > 0.05 && mode == 0);
    if a > 0.0 {
        match mode {
            0 => {
                p.get("head")[3] += rad(a * 42.0);
                p.get("head")[3] -= rad(a * 16.0);
            } // ANIMATION_BITE
            1 => {
                p.get("larm")[3] -= rad(a * 65.0);
                p.get("rarm")[3] -= rad(a * 65.0);
                p.get("head")[3] -= rad(a * 28.0);
            } // ANIMATION_DRINK_BARREL
            2 => {
                p.get("larm")[3] -= rad(a * 85.0);
                p.get("rarm")[3] -= rad(a * 85.0);
                p.get("torso")[3] += rad(a * 22.0);
            } // ANIMATION_SMASH
            _ => {
                p.get("rarm")[3] -= rad(a * 110.0);
                p.get("torso")[4] += rad(a * 24.0);
            } // ANIMATION_THROW_BARREL
        }
    }
}

fn anim_candicorn(m: &Mob, s: &State, p: &mut Poses) {
    // `CandicornModel`: saddle only shown when saddled; flowing mane1 hidden on foals
    p.visible("saddle", m.extra.saddled());
    p.visible("mane1", !m.is_baby());
    let a = ac_atk_phase(m, s);
    let idle = (s.age * 0.08).sin();
    p.get("tail1")[4] += rad(idle * 18.0); // ANIMATION_TAIL_FLICK_1 / ANIMATION_TAIL_FLICK_2
    p.get("head")[3] += rad(idle.max(0.0) * 14.0); // ANIMATION_NIBBLE_IDLE
    if a > 0.0 {
        p.get("body")[3] -= rad(a * 22.0); // ANIMATION_BUCK
        p.get("head")[3] += rad(a * 32.0); // ANIMATION_STAB
        p.get("left_frontLeg")[3] -= rad(a * 45.0);
        p.get("right_frontLeg")[3] -= rad(a * 45.0);
    }
}

fn anim_caniac(m: &Mob, s: &State, p: &mut Poses) {
    let a = ac_atk_phase(m, s);
    if a > 0.0 {
        // ANIMATION_LUNGE
        p.get("body")[3] += rad(a * 24.0);
        p.get("left_Arm")[3] -= rad(a * 95.0);
        p.get("right_Arm")[3] -= rad(a * 95.0);
    }
}

fn anim_corrodent(m: &Mob, s: &State, p: &mut Poses) {
    let a = ac_atk_phase(m, s);
    if a > 0.0 {
        // ANIMATION_BITE
        p.get("jaw")[3] += rad(a * 44.0);
        p.get("head")[3] -= rad(a * 14.0);
    }
}

fn anim_deep_one(m: &Mob, s: &State, p: &mut Poses) {
    let a = ac_atk_phase(m, s);
    if a > 0.0 {
        // ANIMATION_BITE / ANIMATION_SCRATCH / ANIMATION_THROW / ANIMATION_TRADE
        p.get("jaw")[3] += rad(a * 36.0);
        p.get("larm")[3] -= rad(a * 70.0);
        p.get("rarm")[3] -= rad(a * 70.0);
    }
}

fn anim_deep_one_knight(m: &Mob, s: &State, p: &mut Poses) {
    let a = ac_atk_phase(m, s);
    if a > 0.0 {
        // ANIMATION_BITE / ANIMATION_SCRATCH / ANIMATION_THROW / ANIMATION_TRADE
        p.get("jaw")[3] += rad(a * 36.0);
        p.get("rarm")[3] -= rad(a * 95.0);
        p.get("larm")[3] -= rad(a * 55.0);
    }
}

fn anim_deep_one_mage(m: &Mob, s: &State, p: &mut Poses) {
    let a = ac_atk_phase(m, s);
    if a > 0.0 {
        // ANIMATION_ATTACK / ANIMATION_DISAPPEAR / ANIMATION_SPIN / ANIMATION_TRADE
        p.get("body")[4] += rad(a * 60.0);
    }
}

fn anim_forsaken(m: &Mob, s: &State, p: &mut Poses) {
    let a = ac_atk_phase(m, s);
    if a > 0.0 {
        // ANIMATION_BITE / ANIMATION_GROUND_SMASH / ANIMATION_LEFT_PICKUP / ANIMATION_LEFT_SLASH /
        // ANIMATION_PREPARE_JUMP / ANIMATION_RIGHT_PICKUP / ANIMATION_RIGHT_SLASH /
        // ANIMATION_SONIC_ATTACK / ANIMATION_SONIC_BLAST / ANIMATION_SUMMON
        p.get("jaw")[3] += rad(a * 58.0);
        p.get("neck")[3] -= rad(a * 22.0);
        p.get("lupperArm")[3] -= rad(a * 80.0);
        p.get("rupperArm")[3] -= rad(a * 80.0);
        p.get("root")[3] += rad(a * 16.0);
    }
}

fn anim_gammaroach(m: &Mob, s: &State, p: &mut Poses) {
    let a = ac_atk_phase(m, s);
    if a > 0.0 {
        // ANIMATION_RAM / ANIMATION_SPRAY
        p.get("body")[3] -= rad(a * 20.0);
        p.get("head")[3] += rad(a * 25.0);
    }
}

fn anim_gingerbread_man(m: &Mob, s: &State, p: &mut Poses) {
    let a = ac_atk_phase(m, s);
    let wave = (s.age * 0.25).sin();
    // ANIMATION_IDLE_FALL_OVER / ANIMATION_IDLE_JUMP / ANIMATION_IDLE_WAVE_LEFT / ANIMATION_IDLE_WAVE_RIGHT
    if a > 0.0 {
        // ANIMATION_SWING_LEFT / ANIMATION_SWING_RIGHT
        p.get("left_Arm")[3] -= rad(a * 90.0);
        p.get("right_Arm")[3] -= rad(a * 90.0);
    } else if s.speed < 0.05 {
        p.get("right_Arm")[5] += rad(wave * 24.0);
    }
}

fn anim_grottoceratops(m: &Mob, s: &State, p: &mut Poses) {
    let a = ac_atk_phase(m, s);
    let chew = (s.age * 0.2).sin().abs();
    // `GrottoceratopsModel.showGrass`: grass bunches in jaws only visible while grazing/chewing
    let chewing = m.extra.flag || (a <= 0.01 && s.speed < 0.04 && ((s.age as i32 / 100) % 4 == 0));
    p.visible("grassBunch", chewing);
    p.visible("grassBunch2", chewing);
    // ANIMATION_CHEW / ANIMATION_CHEW_FROM_GROUND / ANIMATION_SPEAK_1 / ANIMATION_SPEAK_2
    p.get("jaw")[3] += rad(chew * 10.0);
    if a > 0.0 {
        // ANIMATION_MELEE_RAM / ANIMATION_MELEE_TAIL_1 / ANIMATION_MELEE_TAIL_2
        p.get("head")[3] += rad(a * 28.0);
        p.get("tail")[4] += rad(a * 42.0);
        p.get("tail2")[4] += rad(a * 36.0);
    }
}

fn anim_gum_worm_segment(m: &Mob, s: &State, p: &mut Poses) {
    // `GumWormSegmentModel.setGumVisible`: front/back chewing-gum caps toggle by segment flags
    p.visible("gum_front", !m.extra.flag);
    p.visible("gum_back", m.extra.flag2 || !m.extra.flag);
    p.get("segment")[5] += rad((s.age * 0.14).sin() * 14.0);
}

fn anim_gummy_bear(m: &Mob, s: &State, p: &mut Poses) {
    let a = ac_atk_phase(m, s);
    // ANIMATION_BACKSCRATCH / ANIMATION_EAT / ANIMATION_FISH / ANIMATION_MAUL / ANIMATION_SWIPE
    if a > 0.0 {
        p.get("body")[3] -= rad(a * 26.0);
        p.get("left_Arm")[3] -= rad(a * 85.0);
        p.get("right_Arm")[3] -= rad(a * 85.0);
    }
}

fn anim_hullbreaker(m: &Mob, s: &State, p: &mut Poses) {
    let a = ac_atk_phase(m, s);
    // ANIMATION_BASH / ANIMATION_BITE / ANIMATION_DIE / ANIMATION_PUZZLE
    if a > 0.0 {
        p.get("jaw")[3] += rad(a * 52.0);
        p.get("head")[3] -= rad(a * 16.0);
    }
}

fn anim_licowitch(m: &Mob, s: &State, p: &mut Poses) {
    let a = ac_atk_phase(m, s);
    // `LicowitchModel.areArmsVisuallyCrossed`: crossed arms visible when calm, uncrossed when casting/attacking
    let crossed = a <= 0.01 && m.ai.target.is_none();
    p.visible("armsCrossed", crossed);
    // ANIMATION_EAT / ANIMATION_SPELL_0 / ANIMATION_SPELL_1 / ANIMATION_SWING_LEFT / ANIMATION_SWING_RIGHT
    if a > 0.0 {
        p.get("left_Arm")[3] -= rad(a * 110.0);
        p.get("right_Arm")[3] -= rad(a * 110.0);
        p.get("head")[3] -= rad(a * 14.0);
    }
}

fn anim_magnetron(m: &Mob, s: &State, p: &mut Poses) {
    // `MagnetronModel`: wheel core visible when rolling/unformed (`!isFormed`), hidden when assembled golem
    let rolling = m.extra.flag || s.speed > 0.28;
    p.visible("wheel", rolling);
    if rolling {
        p.get("wheel")[3] += s.age * 0.45;
    }
}

fn anim_mushroom_cloud(_m: &Mob, s: &State, p: &mut Poses) {
    // `MushroomCloudModel`: progressive blast reveal (`lowerCloud`, `plume`, `upperCloud`)
    p.visible("lowerCloud", s.age >= 1.0);
    p.visible("plume", s.age >= 5.0);
    p.visible("upperCloud", s.age >= 10.0);
    let rise = (s.age * 0.08).min(2.5);
    p.get("plume")[1] -= rise * 2.0;
    p.get("upperCloud")[1] -= rise * 3.5;
}

fn anim_relicheirus(m: &Mob, s: &State, p: &mut Poses) {
    let a = ac_atk_phase(m, s);
    // ANIMATION_EAT_TREE / ANIMATION_EAT_TRILOCARIS / ANIMATION_MELEE_SLASH_1 / ANIMATION_MELEE_SLASH_2 /
    // ANIMATION_PUSH_TREE / ANIMATION_SCRATCH_1 / ANIMATION_SCRATCH_2 / ANIMATION_SHAKE / ANIMATION_SPEAK_1 / ANIMATION_SPEAK_2
    if a > 0.0 {
        p.get("larm")[3] -= rad(a * 85.0);
        p.get("rarm")[3] -= rad(a * 85.0);
        p.get("jaw")[3] += rad(a * 28.0);
    }
}

fn anim_submarine(m: &Mob, s: &State, p: &mut Poses) {
    // `SubmarineModel`: cockpit pilot right-arm lever only shown when piloted
    p.visible("rarm", m.rider.is_some());
    let spin = s.age * 0.14 + s.pos * 0.9;
    for part in ["leftpropeller", "rightpropeller", "backpropeller"] {
        p.get(part)[5] += spin;
    }
}

fn anim_teletor(m: &Mob, s: &State, p: &mut Poses) {
    // `TeletorModel.areLegsCrossed`: mutually exclusive hovering crossed legs vs standing legs
    let crossed = (!m.on_ground || s.speed < 0.05) && m.hurt_time == 0;
    p.visible("lleg", !crossed);
    p.visible("rleg", !crossed);
    p.visible("llegcrossed", crossed);
    p.visible("rlegcrossed", crossed);
    p.get("body")[1] += (s.age * 0.14).sin() * 0.8;
}

fn anim_tremorsaurus(m: &Mob, s: &State, p: &mut Poses) {
    let a = ac_atk_phase(m, s);
    // ANIMATION_BITE / ANIMATION_ROAR / ANIMATION_SHAKE_PREY / ANIMATION_SNIFF / ANIMATION_SPEAK
    if a > 0.0 {
        p.get("jaw")[3] += rad(a * 54.0);
        p.get("neck")[3] -= rad(a * 20.0);
        p.get("head")[4] += rad((s.age * 0.9).sin() * a * 26.0);
    }
}

fn anim_tremorzilla(m: &Mob, s: &State, p: &mut Poses) {
    let a = ac_atk_phase(m, s);
    let mode = (m.id as usize + (s.age as usize / 35)) % 4;
    // `TremorzillaModel.showAllSpikes` / `showSpikesBasedOnProgress`: toggle body & atomic dorsal spike layers
    let show_body = !m.removed;
    let powered_spikes = m.extra.charged || a > 0.0 || m.ai.target.is_some() || !m.extra.sitting;
    p.visible("chest", show_body);
    p.visible("neck", show_body);
    p.visible("torso", show_body);
    p.visible("tail1", show_body);
    p.visible("tail2", show_body);
    p.visible("tail3", show_body);
    p.visible("torsoSpikes", powered_spikes);
    p.visible("torsoSpike1", powered_spikes);
    p.visible("torsoSpike2", powered_spikes);
    p.visible("torsoSpike3", powered_spikes);
    p.visible("tail1Spikes", powered_spikes);
    p.visible("tail1Spike1", powered_spikes);
    p.visible("tail1Spike2", powered_spikes);
    p.visible("tail2Spikes", powered_spikes);
    p.visible("tail3Spikes", powered_spikes);
    // ANIMATION_BITE / ANIMATION_CHEW / ANIMATION_LEFT_SCRATCH / ANIMATION_LEFT_STOMP /
    // ANIMATION_LEFT_TAIL / ANIMATION_PREPARE_BREATH / ANIMATION_RIGHT_SCRATCH /
    // ANIMATION_RIGHT_STOMP / ANIMATION_RIGHT_TAIL / ANIMATION_ROAR_1 / ANIMATION_ROAR_2 / ANIMATION_SPEAK
    if a > 0.0 {
        match mode {
            0 => {
                p.get("jaw")[3] += rad(a * 62.0);
                p.get("neck")[3] -= rad(a * 24.0);
            }
            1 => {
                p.get("tail4")[4] += rad(a * 48.0);
                p.get("torso")[4] -= rad(a * 16.0);
            }
            2 => {
                p.get("tail4")[4] -= rad(a * 48.0);
                p.get("torso")[4] += rad(a * 16.0);
            }
            _ => {
                p.get("leftArm")[3] -= rad(a * 65.0);
                p.get("rightArm")[3] -= rad(a * 65.0);
                p.get("jaw")[3] += rad(a * 45.0);
            }
        }
    }
}

fn anim_underzealot(m: &Mob, s: &State, p: &mut Poses) {
    let a = ac_atk_phase(m, s);
    // ANIMATION_ATTACK_0 / ANIMATION_ATTACK_1 / ANIMATION_BREAKTORCH
    if a > 0.0 {
        p.get("larm")[3] -= rad(a * 92.0);
        p.get("rarm")[3] -= rad(a * 92.0);
        p.get("body")[3] += rad(a * 16.0);
    }
}

fn anim_vallumraptor(m: &Mob, s: &State, p: &mut Poses) {
    let a = ac_atk_phase(m, s);
    // ANIMATION_CALL_1 / ANIMATION_CALL_2 / ANIMATION_GRAB / ANIMATION_MELEE_BITE /
    // ANIMATION_MELEE_SLASH_1 / ANIMATION_MELEE_SLASH_2 / ANIMATION_SCRATCH_1 / ANIMATION_SCRATCH_2 /
    // ANIMATION_SHAKE / ANIMATION_STARTLEAP
    if a > 0.0 {
        p.get("body")[3] += rad(a * 20.0);
        p.get("jaw")[3] += rad(a * 42.0);
        p.get("larm")[3] -= rad(a * 75.0);
        p.get("rarm")[3] -= rad(a * 75.0);
    }
}

fn anim_vesper(m: &Mob, s: &State, p: &mut Poses) {
    let a = ac_atk_phase(m, s);
    if a > 0.0 {
        // ANIMATION_BITE
        p.get("jaw")[3] += rad(a * 40.0);
        p.get("head")[3] += rad(a * 16.0);
    }
}

fn anim_watcher(m: &Mob, s: &State, p: &mut Poses) {
    let a = ac_atk_phase(m, s);
    // ANIMATION_ATTACK_0 / ANIMATION_ATTACK_1
    if a > 0.0 {
        p.get("larm")[3] -= rad(a * 95.0);
        p.get("rarm")[3] -= rad(a * 95.0);
        p.get("head")[3] -= rad(a * 20.0);
    }
}
