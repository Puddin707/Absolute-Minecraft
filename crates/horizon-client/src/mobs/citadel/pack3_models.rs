//! Citadel 3D models, textures, dimensions & animations for the remaining 69 Alex's Mobs entities.
//! Extracted 1:1 from `.local/alexsmobs-java` (`AdvancedEntityModel` Java sources).

use super::{Poses, State, add_box, bob, face_target, flap, rad, swing, walk};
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
        .map(|c| build_am_part(c, tex_size))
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

static CUBE_16_FLAT_SPEC: &[AmPartSpec] = &[AmPartSpec {
    name: "body",
    pivot: [0.0, 23.0, 0.0],
    rot: [0.0, 0.0, 0.0],
    boxes: &[AmBox {
        u: 0.0,
        v: 0.0,
        pos: [-8.0, 0.0, -8.0],
        size: [16.0, 1.0, 16.0],
        inflate: 0.0,
        mirror: false,
    }],
    children: &[],
}];

static CUBE_8_SPEC: &[AmPartSpec] = &[AmPartSpec {
    name: "body",
    pivot: [0.0, 20.0, 0.0],
    rot: [0.0, 0.0, 0.0],
    boxes: &[AmBox {
        u: 0.0,
        v: 0.0,
        pos: [-4.0, -4.0, -4.0],
        size: [8.0, 8.0, 8.0],
        inflate: 0.0,
        mirror: false,
    }],
    children: &[],
}];

static MODEL_MODELALLIGATORSNAPPINGTURTLE_TEX: [f32; 2] = [128.0, 128.0];
static MODEL_MODELALLIGATORSNAPPINGTURTLE: &[AmPartSpec] = &[AmPartSpec {
    name: "root",
    pivot: [0.0, 24.0, 0.0],
    rot: [0.0, 0.0, 0.0],
    boxes: &[],
    children: &[AmPartSpec {
        name: "body",
        pivot: [0.0, 0.0, 0.0],
        rot: [0.0, 0.0, 0.0],
        boxes: &[AmBox {
            u: 0.0,
            v: 22.0,
            pos: [-7.0, -6.0, -8.0],
            size: [14.0, 6.0, 16.0],
            inflate: 0.0,
            mirror: false,
        }],
        children: &[
            AmPartSpec {
                name: "arm_left",
                pivot: [6.1, -1.7, -6.4],
                rot: [0.0, 0.5672, 0.0436],
                boxes: &[AmBox {
                    u: 47.0,
                    v: 45.0,
                    pos: [-0.5, -1.5, -2.0],
                    size: [9.0, 3.0, 4.0],
                    inflate: 0.0,
                    mirror: false,
                }],
                children: &[],
            },
            AmPartSpec {
                name: "arm_right",
                pivot: [-6.1, -1.7, -6.4],
                rot: [0.0, -0.5672, -0.0436],
                boxes: &[AmBox {
                    u: 47.0,
                    v: 45.0,
                    pos: [-8.5, -1.5, -2.0],
                    size: [9.0, 3.0, 4.0],
                    inflate: 0.0,
                    mirror: true,
                }],
                children: &[],
            },
            AmPartSpec {
                name: "leg_left",
                pivot: [6.1, -1.7, 6.6],
                rot: [0.0, -0.6109, 0.0436],
                boxes: &[AmBox {
                    u: 45.0,
                    v: 22.0,
                    pos: [-0.5, -1.5, -3.0],
                    size: [8.0, 3.0, 5.0],
                    inflate: 0.0,
                    mirror: false,
                }],
                children: &[],
            },
            AmPartSpec {
                name: "leg_right",
                pivot: [-6.1, -1.7, 6.6],
                rot: [0.0, 0.6109, -0.0436],
                boxes: &[AmBox {
                    u: 45.0,
                    v: 22.0,
                    pos: [-7.5, -1.5, -3.0],
                    size: [8.0, 3.0, 5.0],
                    inflate: 0.0,
                    mirror: true,
                }],
                children: &[],
            },
            AmPartSpec {
                name: "shell",
                pivot: [0.0, -6.0, 0.0],
                rot: [0.0, 0.0, 0.0],
                boxes: &[AmBox {
                    u: 0.0,
                    v: 0.0,
                    pos: [-8.0, -1.0, -9.0],
                    size: [16.0, 3.0, 18.0],
                    inflate: 0.0,
                    mirror: false,
                }],
                children: &[
                    AmPartSpec {
                        name: "spikes_left",
                        pivot: [4.0, -2.0, 0.0],
                        rot: [0.0, 0.0, 0.0],
                        boxes: &[AmBox {
                            u: 0.0,
                            v: 45.0,
                            pos: [-4.0, -1.0, -8.0],
                            size: [7.0, 2.0, 16.0],
                            inflate: 0.0,
                            mirror: false,
                        }],
                        children: &[],
                    },
                    AmPartSpec {
                        name: "spikes_right",
                        pivot: [-4.0, -2.0, 0.0],
                        rot: [0.0, 0.0, 0.0],
                        boxes: &[AmBox {
                            u: 0.0,
                            v: 45.0,
                            pos: [-3.0, -1.0, -8.0],
                            size: [7.0, 2.0, 16.0],
                            inflate: 0.0,
                            mirror: true,
                        }],
                        children: &[],
                    },
                ],
            },
            AmPartSpec {
                name: "neck",
                pivot: [0.0, -2.0, -8.0],
                rot: [0.0, 0.0, 0.0],
                boxes: &[AmBox {
                    u: 51.0,
                    v: 9.0,
                    pos: [-3.5, -3.0, -3.0],
                    size: [7.0, 5.0, 3.0],
                    inflate: 0.0,
                    mirror: false,
                }],
                children: &[AmPartSpec {
                    name: "head",
                    pivot: [0.0, -0.75, -3.05],
                    rot: [0.0, 0.0, 0.0],
                    boxes: &[AmBox {
                        u: 51.0,
                        v: 0.0,
                        pos: [-3.0, -2.25, -4.95],
                        size: [6.0, 3.0, 5.0],
                        inflate: 0.0,
                        mirror: false,
                    }],
                    children: &[
                        AmPartSpec {
                            name: "head_inside",
                            pivot: [0.0, 0.0, 0.0],
                            rot: [0.0, 0.0, 0.0],
                            boxes: &[AmBox {
                                u: 73.0,
                                v: 0.0,
                                pos: [-3.0, -2.25, -4.95],
                                size: [6.0, 3.0, 5.0],
                                inflate: 0.0,
                                mirror: false,
                            }],
                            children: &[],
                        },
                        AmPartSpec {
                            name: "jaw",
                            pivot: [0.0, 1.15, 0.15],
                            rot: [-0.2182, 0.0, 0.0],
                            boxes: &[AmBox {
                                u: 51.0,
                                v: 53.0,
                                pos: [-2.5, -0.5, -5.0],
                                size: [5.0, 2.0, 5.0],
                                inflate: 0.0,
                                mirror: false,
                            }],
                            children: &[],
                        },
                    ],
                }],
            },
            AmPartSpec {
                name: "tail",
                pivot: [0.0, -2.5, 8.0],
                rot: [0.0, 0.0, 0.0],
                boxes: &[AmBox {
                    u: 31.0,
                    v: 45.0,
                    pos: [-1.5, -1.5, 0.0],
                    size: [3.0, 3.0, 9.0],
                    inflate: 0.0,
                    mirror: false,
                }],
                children: &[],
            },
        ],
    }],
}];

static MODEL_MODELANACONDA_TEX: [f32; 2] = [128.0, 128.0];
static MODEL_MODELANACONDA: &[AmPartSpec] = &[AmPartSpec {
    name: "root",
    pivot: [0.0, 21.0, 0.0],
    rot: [0.0, 0.0, 0.0],
    boxes: &[],
    children: &[AmPartSpec {
        name: "part",
        pivot: [0.0, 0.0, 0.0],
        rot: [0.0, 0.0, 0.0],
        boxes: &[
            AmBox {
                u: 62.0,
                v: 32.0,
                pos: [-3.5, -3.0, -9.0],
                size: [7.0, 3.0, 10.0],
                inflate: 0.0,
                mirror: false,
            },
            AmBox {
                u: 67.0,
                v: 0.0,
                pos: [-3.5, -1.0, -9.0],
                size: [7.0, 0.0, 10.0],
                inflate: 0.0,
                mirror: false,
            },
        ],
        children: &[AmPartSpec {
            name: "jaw",
            pivot: [0.0, 0.0, 0.0],
            rot: [0.0, 0.0, 0.0],
            boxes: &[
                AmBox {
                    u: 52.0,
                    v: 55.0,
                    pos: [-3.5, -1.0, -9.0],
                    size: [7.0, 4.0, 10.0],
                    inflate: 0.0,
                    mirror: false,
                },
                AmBox {
                    u: 66.0,
                    v: 11.0,
                    pos: [-3.5, 0.0, -9.0],
                    size: [7.0, 0.0, 10.0],
                    inflate: 0.0,
                    mirror: false,
                },
            ],
            children: &[],
        }],
    }],
}];

static MODEL_MODELBANANASLUG_TEX: [f32; 2] = [64.0, 64.0];
static MODEL_MODELBANANASLUG: &[AmPartSpec] = &[AmPartSpec {
    name: "root",
    pivot: [0.0, 24.0, 0.0],
    rot: [0.0, 0.0, 0.0],
    boxes: &[],
    children: &[AmPartSpec {
        name: "body",
        pivot: [0.0, -2.0, -2.0],
        rot: [0.0, 0.0, 0.0],
        boxes: &[AmBox {
            u: 18.0,
            v: 23.0,
            pos: [-2.5, -2.0, -4.0],
            size: [5.0, 4.0, 7.0],
            inflate: 0.0,
            mirror: false,
        }],
        children: &[
            AmPartSpec {
                name: "goo",
                pivot: [0.0, 2.0, 0.0],
                rot: [0.0, 0.0, 0.0],
                boxes: &[AmBox {
                    u: 0.0,
                    v: 0.0,
                    pos: [-2.5, -0.001, 0.0],
                    size: [5.0, 0.0, 17.0],
                    inflate: 0.0,
                    mirror: false,
                }],
                children: &[],
            },
            AmPartSpec {
                name: "leftAntenna",
                pivot: [2.0, -1.0, -4.0],
                rot: [0.0, 0.0, -0.0873],
                boxes: &[AmBox {
                    u: 0.0,
                    v: 0.0,
                    pos: [0.0, -1.0, -5.0],
                    size: [0.0, 3.0, 5.0],
                    inflate: 0.0,
                    mirror: false,
                }],
                children: &[],
            },
            AmPartSpec {
                name: "rightAntenna",
                pivot: [-2.0, -1.0, -4.0],
                rot: [0.0, 0.0, 0.0873],
                boxes: &[AmBox {
                    u: 0.0,
                    v: 0.0,
                    pos: [0.0, -1.0, -5.0],
                    size: [0.0, 3.0, 5.0],
                    inflate: 0.0,
                    mirror: true,
                }],
                children: &[],
            },
            AmPartSpec {
                name: "tail",
                pivot: [0.0, 0.0, 3.0],
                rot: [0.0, 0.0, 0.0],
                boxes: &[AmBox {
                    u: 0.0,
                    v: 18.0,
                    pos: [-2.0, -1.0, 0.0],
                    size: [4.0, 3.0, 8.0],
                    inflate: 0.0,
                    mirror: false,
                }],
                children: &[],
            },
        ],
    }],
}];

static MODEL_MODELBONESERPENTHEAD_TEX: [f32; 2] = [128.0, 128.0];
static MODEL_MODELBONESERPENTHEAD: &[AmPartSpec] = &[AmPartSpec {
    name: "head",
    pivot: [0.0, 16.0, 8.0],
    rot: [0.0, 0.0, 0.0],
    boxes: &[],
    children: &[
        AmPartSpec {
            name: "hornL",
            pivot: [4.1, -7.0, -1.0],
            rot: [0.6545, 0.3927, 0.0],
            boxes: &[AmBox {
                u: 61.0,
                v: 42.0,
                pos: [-0.1, -3.0, -5.0],
                size: [5.0, 5.0, 16.0],
                inflate: 0.0,
                mirror: false,
            }],
            children: &[],
        },
        AmPartSpec {
            name: "hornR",
            pivot: [-4.1, -7.0, -1.0],
            rot: [0.6545, -0.3927, 0.0],
            boxes: &[AmBox {
                u: 61.0,
                v: 42.0,
                pos: [-4.9, -3.0, -5.0],
                size: [5.0, 5.0, 16.0],
                inflate: 0.0,
                mirror: true,
            }],
            children: &[],
        },
        AmPartSpec {
            name: "middlehorn",
            pivot: [-2.9, -6.0, -1.0],
            rot: [0.6545, 0.0, 0.0],
            boxes: &[AmBox {
                u: 67.0,
                v: 67.0,
                pos: [-0.1, -4.0, -5.0],
                size: [6.0, 6.0, 22.0],
                inflate: 0.0,
                mirror: false,
            }],
            children: &[],
        },
        AmPartSpec {
            name: "headtop",
            pivot: [0.0, -2.5, 0.0],
            rot: [0.0, 0.0, 0.0],
            boxes: &[AmBox {
                u: 0.0,
                v: 0.0,
                pos: [-9.0, -4.5, -30.0],
                size: [18.0, 11.0, 30.0],
                inflate: 0.0,
                mirror: false,
            }],
            children: &[],
        },
        AmPartSpec {
            name: "jaw",
            pivot: [0.0, 2.5, -2.0],
            rot: [0.0, 0.0, 0.0],
            boxes: &[AmBox {
                u: 0.0,
                v: 42.0,
                pos: [-8.0, -1.5, -26.0],
                size: [16.0, 7.0, 28.0],
                inflate: 0.0,
                mirror: false,
            }],
            children: &[],
        },
    ],
}];

static MODEL_MODELCAIMAN_TEX: [f32; 2] = [128.0, 128.0];
static MODEL_MODELCAIMAN: &[AmPartSpec] = &[AmPartSpec {
    name: "root",
    pivot: [0.0, 24.0, 0.0],
    rot: [0.0, 0.0, 0.0],
    boxes: &[],
    children: &[AmPartSpec {
        name: "body",
        pivot: [0.0, -4.0, 0.0],
        rot: [0.0, 0.0, 0.0],
        boxes: &[AmBox {
            u: 0.0,
            v: 0.0,
            pos: [-4.0, -3.0, -8.0],
            size: [8.0, 6.0, 16.0],
            inflate: 0.0,
            mirror: false,
        }],
        children: &[
            AmPartSpec {
                name: "leftLeg",
                pivot: [4.0, 1.0, 6.0],
                rot: [0.0, 0.0, 0.0],
                boxes: &[AmBox {
                    u: 56.0,
                    v: 13.0,
                    pos: [-1.0, -1.0, -4.0],
                    size: [3.0, 4.0, 5.0],
                    inflate: 0.0,
                    mirror: false,
                }],
                children: &[AmPartSpec {
                    name: "leftFoot",
                    pivot: [1.0, 3.0, -3.0],
                    rot: [0.0, 0.0, 0.0],
                    boxes: &[AmBox {
                        u: 26.0,
                        v: 55.0,
                        pos: [-2.0, -0.01, -4.0],
                        size: [5.0, 0.0, 5.0],
                        inflate: 0.0,
                        mirror: false,
                    }],
                    children: &[],
                }],
            },
            AmPartSpec {
                name: "rightLeg",
                pivot: [-4.0, 1.0, 6.0],
                rot: [0.0, 0.0, 0.0],
                boxes: &[AmBox {
                    u: 56.0,
                    v: 13.0,
                    pos: [-2.0, -1.0, -4.0],
                    size: [3.0, 4.0, 5.0],
                    inflate: 0.0,
                    mirror: true,
                }],
                children: &[AmPartSpec {
                    name: "rightFoot",
                    pivot: [-1.0, 3.0, -3.0],
                    rot: [0.0, 0.0, 0.0],
                    boxes: &[AmBox {
                        u: 26.0,
                        v: 55.0,
                        pos: [-3.0, -0.01, -4.0],
                        size: [5.0, 0.0, 5.0],
                        inflate: 0.0,
                        mirror: true,
                    }],
                    children: &[],
                }],
            },
            AmPartSpec {
                name: "leftArm",
                pivot: [4.2, 0.2, -5.5],
                rot: [0.0, 0.0, 0.0],
                boxes: &[AmBox {
                    u: 0.0,
                    v: 0.0,
                    pos: [-1.2, -1.2, -1.5],
                    size: [3.0, 5.0, 3.0],
                    inflate: 0.0,
                    mirror: false,
                }],
                children: &[AmPartSpec {
                    name: "leftHand",
                    pivot: [0.3, 3.8, -0.5],
                    rot: [0.0, 0.0, 0.0],
                    boxes: &[AmBox {
                        u: 55.0,
                        v: 39.0,
                        pos: [-2.5, -0.01, -4.0],
                        size: [5.0, 0.0, 5.0],
                        inflate: 0.0,
                        mirror: false,
                    }],
                    children: &[],
                }],
            },
            AmPartSpec {
                name: "rightArm",
                pivot: [-4.2, 0.2, -5.5],
                rot: [0.0, 0.0, 0.0],
                boxes: &[AmBox {
                    u: 0.0,
                    v: 0.0,
                    pos: [-1.8, -1.2, -1.5],
                    size: [3.0, 5.0, 3.0],
                    inflate: 0.0,
                    mirror: true,
                }],
                children: &[AmPartSpec {
                    name: "rightHand",
                    pivot: [-0.3, 3.8, -0.5],
                    rot: [0.0, 0.0, 0.0],
                    boxes: &[AmBox {
                        u: 55.0,
                        v: 39.0,
                        pos: [-2.5, -0.01, -4.0],
                        size: [5.0, 0.0, 5.0],
                        inflate: 0.0,
                        mirror: true,
                    }],
                    children: &[],
                }],
            },
            AmPartSpec {
                name: "tail1",
                pivot: [0.0, 0.0, 7.0],
                rot: [0.0, 0.0, 0.0],
                boxes: &[
                    AmBox {
                        u: 0.0,
                        v: 23.0,
                        pos: [-3.0, -2.0, 1.0],
                        size: [6.0, 5.0, 11.0],
                        inflate: 0.0,
                        mirror: false,
                    },
                    AmBox {
                        u: 24.0,
                        v: 23.0,
                        pos: [-2.0, -3.0, 7.0],
                        size: [4.0, 1.0, 5.0],
                        inflate: 0.0,
                        mirror: false,
                    },
                    AmBox {
                        u: 50.0,
                        v: 28.0,
                        pos: [-4.0, -2.0, 1.0],
                        size: [8.0, 0.0, 6.0],
                        inflate: 0.0,
                        mirror: false,
                    },
                ],
                children: &[AmPartSpec {
                    name: "tail2",
                    pivot: [0.0, 1.0, 12.0],
                    rot: [0.0, 0.0, 0.0],
                    boxes: &[
                        AmBox {
                            u: 39.0,
                            v: 13.0,
                            pos: [-1.5, -2.0, 0.0],
                            size: [3.0, 4.0, 10.0],
                            inflate: 0.0,
                            mirror: false,
                        },
                        AmBox {
                            u: 43.0,
                            v: 45.0,
                            pos: [-1.5, -4.0, 0.0],
                            size: [3.0, 2.0, 10.0],
                            inflate: 0.0,
                            mirror: false,
                        },
                    ],
                    children: &[AmPartSpec {
                        name: "tail3",
                        pivot: [0.0, 0.0, 10.0],
                        rot: [0.0, 0.0, 0.0],
                        boxes: &[AmBox {
                            u: 15.0,
                            v: 55.0,
                            pos: [0.0, -3.0, 0.0],
                            size: [0.0, 5.0, 10.0],
                            inflate: 0.0,
                            mirror: false,
                        }],
                        children: &[],
                    }],
                }],
            },
            AmPartSpec {
                name: "head",
                pivot: [0.0, 0.0, -10.0],
                rot: [0.0, 0.0, 0.0],
                boxes: &[
                    AmBox {
                        u: 0.0,
                        v: 52.0,
                        pos: [-3.5, -5.0, -3.0],
                        size: [7.0, 7.0, 5.0],
                        inflate: 0.0,
                        mirror: false,
                    },
                    AmBox {
                        u: 58.0,
                        v: 0.0,
                        pos: [-2.5, -6.0, -3.0],
                        size: [5.0, 1.0, 3.0],
                        inflate: 0.0,
                        mirror: false,
                    },
                ],
                children: &[
                    AmPartSpec {
                        name: "bottomJaw",
                        pivot: [0.0, -3.0, -2.0],
                        rot: [0.0, 0.0, 0.0],
                        boxes: &[
                            AmBox {
                                u: 0.0,
                                v: 40.0,
                                pos: [-3.0, 0.0, -10.0],
                                size: [6.0, 2.0, 9.0],
                                inflate: 0.0,
                                mirror: false,
                            },
                            AmBox {
                                u: 22.0,
                                v: 44.0,
                                pos: [-3.0, -1.0, -10.0],
                                size: [6.0, 1.0, 9.0],
                                inflate: 0.0,
                                mirror: false,
                            },
                        ],
                        children: &[],
                    },
                    AmPartSpec {
                        name: "topJaw",
                        pivot: [0.0, -4.0, -3.0],
                        rot: [0.0, 0.0, 0.0],
                        boxes: &[
                            AmBox {
                                u: 33.0,
                                v: 0.0,
                                pos: [-3.5, -1.0, -10.0],
                                size: [7.0, 2.0, 10.0],
                                inflate: 0.0,
                                mirror: false,
                            },
                            AmBox {
                                u: 25.0,
                                v: 30.0,
                                pos: [-3.5, 1.0, -10.0],
                                size: [7.0, 3.0, 10.0],
                                inflate: 0.0,
                                mirror: false,
                            },
                        ],
                        children: &[],
                    },
                ],
            },
        ],
    }],
}];

static MODEL_MODELCATFISHLARGE_TEX: [f32; 2] = [128.0, 128.0];
static MODEL_MODELCATFISHLARGE: &[AmPartSpec] = &[AmPartSpec {
    name: "root",
    pivot: [0.0, 24.0, 0.0],
    rot: [0.0, 0.0, 0.0],
    boxes: &[],
    children: &[AmPartSpec {
        name: "body",
        pivot: [0.0, -8.0, 0.0],
        rot: [0.0, 0.0, 0.0],
        boxes: &[AmBox {
            u: 0.0,
            v: 0.0,
            pos: [-10.0, -7.0, -14.0],
            size: [20.0, 15.0, 26.0],
            inflate: 0.0,
            mirror: false,
        }],
        children: &[
            AmPartSpec {
                name: "left_fin",
                pivot: [10.0, 5.0, -5.0],
                rot: [0.0, 0.0, 0.6981],
                boxes: &[AmBox {
                    u: 0.0,
                    v: 0.0,
                    pos: [0.0, 0.0, -2.0],
                    size: [5.0, 0.0, 8.0],
                    inflate: 0.0,
                    mirror: false,
                }],
                children: &[],
            },
            AmPartSpec {
                name: "right_fin",
                pivot: [-10.0, 5.0, -5.0],
                rot: [0.0, 0.0, -0.6981],
                boxes: &[AmBox {
                    u: 0.0,
                    v: 0.0,
                    pos: [-5.0, 0.0, -2.0],
                    size: [5.0, 0.0, 8.0],
                    inflate: 0.0,
                    mirror: true,
                }],
                children: &[],
            },
            AmPartSpec {
                name: "dorsal_fin",
                pivot: [0.0, -7.0, -5.0],
                rot: [-0.0873, 0.0, 0.0],
                boxes: &[AmBox {
                    u: 0.0,
                    v: 0.0,
                    pos: [0.0, -7.0, 0.0],
                    size: [0.0, 7.0, 8.0],
                    inflate: 0.0,
                    mirror: false,
                }],
                children: &[],
            },
            AmPartSpec {
                name: "tail",
                pivot: [0.0, -2.0, 13.0],
                rot: [0.0, 0.0, 0.0],
                boxes: &[
                    AmBox {
                        u: 0.0,
                        v: 41.0,
                        pos: [-6.0, -5.0, -1.0],
                        size: [12.0, 11.0, 20.0],
                        inflate: 0.0,
                        mirror: false,
                    },
                    AmBox {
                        u: 0.0,
                        v: 56.0,
                        pos: [0.0, 6.0, -1.0],
                        size: [0.0, 4.0, 16.0],
                        inflate: 0.0,
                        mirror: false,
                    },
                    AmBox {
                        u: 16.0,
                        v: 18.0,
                        pos: [0.0, -7.0, 4.0],
                        size: [0.0, 2.0, 5.0],
                        inflate: 0.0,
                        mirror: false,
                    },
                ],
                children: &[AmPartSpec {
                    name: "tail_fin",
                    pivot: [0.0, 0.0, 17.0],
                    rot: [0.0, 0.0, 0.0],
                    boxes: &[AmBox {
                        u: 44.0,
                        v: 18.0,
                        pos: [0.0, -10.0, -5.0],
                        size: [0.0, 17.0, 23.0],
                        inflate: 0.0,
                        mirror: false,
                    }],
                    children: &[],
                }],
            },
            AmPartSpec {
                name: "head",
                pivot: [0.0, -5.0, -15.0],
                rot: [0.0, 0.0, 0.0],
                boxes: &[AmBox {
                    u: 56.0,
                    v: 64.0,
                    pos: [-9.5, -2.0, -7.0],
                    size: [19.0, 13.0, 8.0],
                    inflate: 0.0,
                    mirror: false,
                }],
                children: &[
                    AmPartSpec {
                        name: "left_BigWhisker",
                        pivot: [9.5, 6.0, -5.0],
                        rot: [0.0, -0.4363, 0.2618],
                        boxes: &[AmBox {
                            u: 66.0,
                            v: 0.0,
                            pos: [0.0, 0.0, 0.0],
                            size: [15.0, 8.0, 0.0],
                            inflate: 0.0,
                            mirror: false,
                        }],
                        children: &[],
                    },
                    AmPartSpec {
                        name: "right_BigWhisker",
                        pivot: [-9.5, 6.0, -5.0],
                        rot: [0.0, 0.4363, -0.2618],
                        boxes: &[AmBox {
                            u: 66.0,
                            v: 0.0,
                            pos: [-15.0, 0.0, 0.0],
                            size: [15.0, 8.0, 0.0],
                            inflate: 0.0,
                            mirror: true,
                        }],
                        children: &[],
                    },
                    AmPartSpec {
                        name: "left_SmallWhisker",
                        pivot: [9.5, 8.0, -6.0],
                        rot: [0.0, 0.0436, 0.3054],
                        boxes: &[AmBox {
                            u: 0.0,
                            v: 15.0,
                            pos: [0.0, 0.0, 0.0],
                            size: [7.0, 6.0, 0.0],
                            inflate: 0.0,
                            mirror: false,
                        }],
                        children: &[],
                    },
                    AmPartSpec {
                        name: "right_SmallWhisker",
                        pivot: [-9.5, 8.0, -6.0],
                        rot: [0.0, -0.0436, -0.3054],
                        boxes: &[AmBox {
                            u: 0.0,
                            v: 15.0,
                            pos: [-7.0, 0.0, 0.0],
                            size: [7.0, 6.0, 0.0],
                            inflate: 0.0,
                            mirror: true,
                        }],
                        children: &[],
                    },
                ],
            },
        ],
    }],
}];

static MODEL_MODELCAVECENTIPEDE_TEX: [f32; 2] = [128.0, 128.0];
static MODEL_MODELCAVECENTIPEDE_HEAD: &[AmPartSpec] = &[AmPartSpec {
    name: "root",
    pivot: [0.0, 24.0, 21.0],
    rot: [0.0, 0.0, 0.0],
    boxes: &[],
    children: &[AmPartSpec {
        name: "head",
        pivot: [0.0, -7.875, -20.625],
        rot: [0.0, 0.0, 0.0],
        boxes: &[AmBox {
            u: 0.0,
            v: 62.0,
            pos: [-7.0, -3.125, -5.375],
            size: [14.0, 7.0, 13.0],
            inflate: 0.0,
            mirror: false,
        }],
        children: &[
            AmPartSpec {
                name: "head2",
                pivot: [0.0, -2.125, -6.375],
                rot: [0.0, 0.0, 0.0],
                boxes: &[AmBox {
                    u: 0.0,
                    v: 0.0,
                    pos: [-2.0, -1.0, -1.0],
                    size: [4.0, 2.0, 2.0],
                    inflate: 0.0,
                    mirror: false,
                }],
                children: &[],
            },
            AmPartSpec {
                name: "antenna_left",
                pivot: [1.2, -2.125, -5.775],
                rot: [-0.2618, 0.48, -0.2618],
                boxes: &[],
                children: &[AmPartSpec {
                    name: "antenna_left_r1",
                    pivot: [0.5, 0.0, 0.0],
                    rot: [0.1309, 0.0, 0.0873],
                    boxes: &[AmBox {
                        u: 55.0,
                        v: 17.0,
                        pos: [-1.0, 0.0, -1.0],
                        size: [23.0, 0.0, 10.0],
                        inflate: 0.0,
                        mirror: false,
                    }],
                    children: &[],
                }],
            },
            AmPartSpec {
                name: "antenna_right",
                pivot: [-1.2, -2.125, -5.775],
                rot: [-0.2618, -0.48, 0.2618],
                boxes: &[],
                children: &[AmPartSpec {
                    name: "antenna_right_r1",
                    pivot: [-0.5, 0.0, 0.0],
                    rot: [0.1309, 0.0, -0.0873],
                    boxes: &[AmBox {
                        u: 55.0,
                        v: 17.0,
                        pos: [-22.0, 0.0, -1.0],
                        size: [23.0, 0.0, 10.0],
                        inflate: 0.0,
                        mirror: true,
                    }],
                    children: &[],
                }],
            },
            AmPartSpec {
                name: "fangs",
                pivot: [0.0, 1.875, -6.375],
                rot: [0.0, 0.0, 0.0],
                boxes: &[AmBox {
                    u: 62.0,
                    v: 28.0,
                    pos: [-7.0, 0.0, -5.0],
                    size: [14.0, 0.0, 6.0],
                    inflate: 0.0,
                    mirror: false,
                }],
                children: &[],
            },
        ],
    }],
}];

static MODEL_MODELCAVECENTIPEDE_BODY: &[AmPartSpec] = &[AmPartSpec {
    name: "root",
    pivot: [0.0, 24.0, 21.0],
    rot: [0.0, 0.0, 0.0],
    boxes: &[],
    children: &[AmPartSpec {
        name: "body",
        pivot: [0.0, -7.6, -21.0],
        rot: [0.0, 0.0, 0.0],
        boxes: &[AmBox {
            u: 0.0,
            v: 0.0,
            pos: [-8.0, -5.4, -8.0],
            size: [16.0, 10.0, 16.0],
            inflate: 0.0,
            mirror: false,
        }],
        children: &[
            AmPartSpec {
                name: "leftLegBodyF",
                pivot: [7.6, 3.6, 5.0],
                rot: [0.0, 0.0, -0.5672],
                boxes: &[AmBox {
                    u: 42.0,
                    v: 62.0,
                    pos: [0.0, -2.0, -1.0],
                    size: [10.0, 3.0, 2.0],
                    inflate: 0.0,
                    mirror: false,
                }],
                children: &[AmPartSpec {
                    name: "leftLeg2BodyF",
                    pivot: [9.1, 0.5, 0.1],
                    rot: [0.0, 0.0, 1.4835],
                    boxes: &[AmBox {
                        u: 0.0,
                        v: 53.0,
                        pos: [-5.0, -4.0, -0.1],
                        size: [15.0, 6.0, 0.0],
                        inflate: 0.0,
                        mirror: false,
                    }],
                    children: &[],
                }],
            },
            AmPartSpec {
                name: "rightLegBodyF",
                pivot: [-7.6, 3.6, 5.0],
                rot: [0.0, 0.0, 0.5672],
                boxes: &[AmBox {
                    u: 42.0,
                    v: 62.0,
                    pos: [-10.0, -2.0, -1.0],
                    size: [10.0, 3.0, 2.0],
                    inflate: 0.0,
                    mirror: true,
                }],
                children: &[AmPartSpec {
                    name: "rightLegBodyF2",
                    pivot: [-9.1, 0.5, 0.1],
                    rot: [0.0, 0.0, -1.4835],
                    boxes: &[AmBox {
                        u: 0.0,
                        v: 53.0,
                        pos: [-10.0, -4.0, -0.1],
                        size: [15.0, 6.0, 0.0],
                        inflate: 0.0,
                        mirror: true,
                    }],
                    children: &[],
                }],
            },
            AmPartSpec {
                name: "leftLegBodyB",
                pivot: [7.6, 3.6, -5.0],
                rot: [0.0, 0.0, -0.5672],
                boxes: &[AmBox {
                    u: 42.0,
                    v: 62.0,
                    pos: [0.0, -2.0, -1.0],
                    size: [10.0, 3.0, 2.0],
                    inflate: 0.0,
                    mirror: false,
                }],
                children: &[AmPartSpec {
                    name: "leftLeg2BodyB",
                    pivot: [9.1, 0.5, 0.1],
                    rot: [0.0, 0.0, 1.4835],
                    boxes: &[AmBox {
                        u: 0.0,
                        v: 53.0,
                        pos: [-5.0, -4.0, -0.1],
                        size: [15.0, 6.0, 0.0],
                        inflate: 0.0,
                        mirror: false,
                    }],
                    children: &[],
                }],
            },
            AmPartSpec {
                name: "rightLegBodyB",
                pivot: [-7.6, 3.6, -5.0],
                rot: [0.0, 0.0, 0.5672],
                boxes: &[AmBox {
                    u: 42.0,
                    v: 62.0,
                    pos: [-10.0, -2.0, -1.0],
                    size: [10.0, 3.0, 2.0],
                    inflate: 0.0,
                    mirror: true,
                }],
                children: &[AmPartSpec {
                    name: "rightLegBodyB2",
                    pivot: [-9.1, 0.5, 0.1],
                    rot: [0.0, 0.0, -1.4835],
                    boxes: &[AmBox {
                        u: 0.0,
                        v: 53.0,
                        pos: [-10.0, -4.0, -0.1],
                        size: [15.0, 6.0, 0.0],
                        inflate: 0.0,
                        mirror: true,
                    }],
                    children: &[],
                }],
            },
        ],
    }],
}];

static MODEL_MODELCAVECENTIPEDE_TAIL: &[AmPartSpec] = &[AmPartSpec {
    name: "root",
    pivot: [0.0, 24.0, 21.0],
    rot: [0.0, 0.0, 0.0],
    boxes: &[],
    children: &[AmPartSpec {
        name: "tail",
        pivot: [0.0, -7.6, -21.0],
        rot: [0.0, 0.0, 0.0],
        boxes: &[AmBox {
            u: 0.0,
            v: 27.0,
            pos: [-7.0, -4.2, -8.0],
            size: [14.0, 9.0, 16.0],
            inflate: 0.0,
            mirror: false,
        }],
        children: &[
            AmPartSpec {
                name: "leftLegTailF",
                pivot: [6.6, 3.6, -5.0],
                rot: [0.2269, -0.1833, -0.5585],
                boxes: &[AmBox {
                    u: 42.0,
                    v: 62.0,
                    pos: [0.0, -2.0, -1.0],
                    size: [10.0, 3.0, 2.0],
                    inflate: 0.0,
                    mirror: false,
                }],
                children: &[AmPartSpec {
                    name: "leftLeg2TailF",
                    pivot: [9.1, 0.5, 0.1],
                    rot: [0.0, 0.0, 1.4835],
                    boxes: &[AmBox {
                        u: 0.0,
                        v: 53.0,
                        pos: [-5.0, -4.0, 0.0],
                        size: [15.0, 6.0, 0.0],
                        inflate: 0.0,
                        mirror: false,
                    }],
                    children: &[],
                }],
            },
            AmPartSpec {
                name: "rightLegTailF",
                pivot: [-6.6, 3.6, -5.0],
                rot: [0.2269, 0.1833, 0.5585],
                boxes: &[AmBox {
                    u: 42.0,
                    v: 62.0,
                    pos: [-10.0, -2.0, -1.0],
                    size: [10.0, 3.0, 2.0],
                    inflate: 0.0,
                    mirror: true,
                }],
                children: &[AmPartSpec {
                    name: "rightLeg2TailF",
                    pivot: [-9.1, 0.5, 0.1],
                    rot: [0.0, 0.0, -1.4835],
                    boxes: &[AmBox {
                        u: 0.0,
                        v: 53.0,
                        pos: [-10.0, -4.0, 0.0],
                        size: [15.0, 6.0, 0.0],
                        inflate: 0.0,
                        mirror: true,
                    }],
                    children: &[],
                }],
            },
            AmPartSpec {
                name: "leftLegTailB",
                pivot: [6.6, 3.6, 4.0],
                rot: [0.4977, -0.6749, -0.7314],
                boxes: &[AmBox {
                    u: 42.0,
                    v: 62.0,
                    pos: [0.0, -2.0, -1.0],
                    size: [10.0, 3.0, 2.0],
                    inflate: 0.0,
                    mirror: false,
                }],
                children: &[AmPartSpec {
                    name: "leftLegTailB2",
                    pivot: [9.1, 0.5, 0.1],
                    rot: [0.0, 0.0, 1.4835],
                    boxes: &[AmBox {
                        u: 0.0,
                        v: 53.0,
                        pos: [-5.0, -4.0, 0.0],
                        size: [15.0, 6.0, 0.0],
                        inflate: 0.0,
                        mirror: false,
                    }],
                    children: &[],
                }],
            },
            AmPartSpec {
                name: "rightLegTailB",
                pivot: [-6.6, 3.6, 4.0],
                rot: [0.4977, 0.6749, 0.7314],
                boxes: &[AmBox {
                    u: 42.0,
                    v: 62.0,
                    pos: [-10.0, -2.0, -1.0],
                    size: [10.0, 3.0, 2.0],
                    inflate: 0.0,
                    mirror: true,
                }],
                children: &[AmPartSpec {
                    name: "rightLegTailB2",
                    pivot: [-9.1, 0.5, 0.1],
                    rot: [0.0, 0.0, -1.4835],
                    boxes: &[AmBox {
                        u: 0.0,
                        v: 53.0,
                        pos: [-10.0, -4.0, 0.0],
                        size: [15.0, 6.0, 0.0],
                        inflate: 0.0,
                        mirror: true,
                    }],
                    children: &[],
                }],
            },
            AmPartSpec {
                name: "leftTail",
                pivot: [2.5, -0.1, 8.0],
                rot: [0.3054, 0.3927, 0.0],
                boxes: &[AmBox {
                    u: 62.0,
                    v: 35.0,
                    pos: [-0.5, -1.1, -1.0],
                    size: [2.0, 3.0, 12.0],
                    inflate: 0.0,
                    mirror: false,
                }],
                children: &[AmPartSpec {
                    name: "leftTailEnd",
                    pivot: [0.0, 0.0, 11.0],
                    rot: [-0.5672, 0.0, 0.0],
                    boxes: &[AmBox {
                        u: 38.0,
                        v: 30.0,
                        pos: [0.5, -1.1, -1.0],
                        size: [0.0, 8.0, 23.0],
                        inflate: 0.0,
                        mirror: false,
                    }],
                    children: &[],
                }],
            },
            AmPartSpec {
                name: "rightTail",
                pivot: [-2.5, -0.1, 8.0],
                rot: [0.3054, -0.3927, 0.0],
                boxes: &[AmBox {
                    u: 62.0,
                    v: 35.0,
                    pos: [-1.5, -1.1, -1.0],
                    size: [2.0, 3.0, 12.0],
                    inflate: 0.0,
                    mirror: true,
                }],
                children: &[AmPartSpec {
                    name: "rightTailEnd",
                    pivot: [0.0, 0.0, 11.0],
                    rot: [-0.5672, 0.0, 0.0],
                    boxes: &[AmBox {
                        u: 38.0,
                        v: 30.0,
                        pos: [-0.5, -1.1, -1.0],
                        size: [0.0, 8.0, 23.0],
                        inflate: 0.0,
                        mirror: true,
                    }],
                    children: &[],
                }],
            },
        ],
    }],
}];

static MODEL_MODELCOMBJELLY_TEX: [f32; 2] = [64.0, 64.0];
static MODEL_MODELCOMBJELLY: &[AmPartSpec] = &[AmPartSpec {
    name: "root",
    pivot: [0.0, 24.0, 0.0],
    rot: [0.0, 0.0, 0.0],
    boxes: &[],
    children: &[AmPartSpec {
        name: "body",
        pivot: [0.0, -13.0, 0.0],
        rot: [0.0, 0.0, 0.0],
        boxes: &[AmBox {
            u: 0.0,
            v: 0.0,
            pos: [-5.0, -2.0, -5.0],
            size: [10.0, 15.0, 10.0],
            inflate: 0.0,
            mirror: false,
        }],
        children: &[AmPartSpec {
            name: "inner_body",
            pivot: [0.0, -3.0, 0.0],
            rot: [0.0, 0.0, 0.0],
            boxes: &[AmBox {
                u: 40.0,
                v: 6.0,
                pos: [-3.0, -1.0, -3.0],
                size: [6.0, 13.0, 6.0],
                inflate: 0.0,
                mirror: false,
            }],
            children: &[],
        }],
    }],
}];

static MODEL_MODELCOSMAW_TEX: [f32; 2] = [128.0, 128.0];
static MODEL_MODELCOSMAW: &[AmPartSpec] = &[AmPartSpec {
    name: "root",
    pivot: [0.0, 24.0, 0.0],
    rot: [0.0, 0.0, 0.0],
    boxes: &[],
    children: &[AmPartSpec {
        name: "body",
        pivot: [0.0, -10.0, 0.0],
        rot: [0.0, 0.0, 0.0],
        boxes: &[AmBox {
            u: 0.0,
            v: 0.0,
            pos: [-6.5, -7.0, -20.0],
            size: [13.0, 14.0, 32.0],
            inflate: 0.0,
            mirror: false,
        }],
        children: &[
            AmPartSpec {
                name: "leftArm",
                pivot: [5.0, 7.0, -12.2],
                rot: [0.0, 0.0, 0.0],
                boxes: &[
                    AmBox {
                        u: 17.0,
                        v: 47.0,
                        pos: [-1.0, 0.0, -0.8],
                        size: [2.0, 4.0, 3.0],
                        inflate: 0.0,
                        mirror: false,
                    },
                    AmBox {
                        u: 0.0,
                        v: 13.0,
                        pos: [0.0, 2.0, 1.2],
                        size: [0.0, 4.0, 3.0],
                        inflate: 0.0,
                        mirror: false,
                    },
                ],
                children: &[],
            },
            AmPartSpec {
                name: "rightArm",
                pivot: [-5.0, 7.0, -12.2],
                rot: [0.0, 0.0, 0.0],
                boxes: &[
                    AmBox {
                        u: 17.0,
                        v: 47.0,
                        pos: [-1.0, 0.0, -0.8],
                        size: [2.0, 4.0, 3.0],
                        inflate: 0.0,
                        mirror: true,
                    },
                    AmBox {
                        u: 0.0,
                        v: 13.0,
                        pos: [0.0, 2.0, 1.2],
                        size: [0.0, 4.0, 3.0],
                        inflate: 0.0,
                        mirror: true,
                    },
                ],
                children: &[],
            },
            AmPartSpec {
                name: "leftFin",
                pivot: [4.5, -6.0, 0.0],
                rot: [0.0, 0.0, 0.0],
                boxes: &[AmBox {
                    u: 33.0,
                    v: 47.0,
                    pos: [0.0, 0.0, -5.0],
                    size: [9.0, 0.0, 27.0],
                    inflate: 0.0,
                    mirror: false,
                }],
                children: &[],
            },
            AmPartSpec {
                name: "rightFin",
                pivot: [-4.5, -6.0, 0.0],
                rot: [0.0, 0.0, 0.0],
                boxes: &[AmBox {
                    u: 33.0,
                    v: 47.0,
                    pos: [-9.0, 0.0, -5.0],
                    size: [9.0, 0.0, 27.0],
                    inflate: 0.0,
                    mirror: true,
                }],
                children: &[],
            },
            AmPartSpec {
                name: "mouthArm1",
                pivot: [0.0, -3.0, -20.0],
                rot: [1.0908, 0.0, 0.0],
                boxes: &[AmBox {
                    u: 65.0,
                    v: 75.0,
                    pos: [-2.0, -1.0, -20.0],
                    size: [4.0, 4.0, 22.0],
                    inflate: 0.0,
                    mirror: false,
                }],
                children: &[AmPartSpec {
                    name: "mouthArm2",
                    pivot: [0.0, 3.0, -20.0],
                    rot: [-1.0472, 0.0, 0.0],
                    boxes: &[AmBox {
                        u: 79.0,
                        v: 32.0,
                        pos: [-2.0, -4.0, -17.0],
                        size: [4.0, 4.0, 17.0],
                        inflate: -0.1,
                        mirror: false,
                    }],
                    children: &[AmPartSpec {
                        name: "mouth",
                        pivot: [0.0, -1.4, -16.7],
                        rot: [0.0, 0.0, 0.0],
                        boxes: &[],
                        children: &[
                            AmPartSpec {
                                name: "topJaw",
                                pivot: [0.0, 0.0, -1.0],
                                rot: [0.0, 0.0, 0.0],
                                boxes: &[AmBox {
                                    u: 0.0,
                                    v: 13.0,
                                    pos: [-2.5, -3.0, -7.0],
                                    size: [5.0, 3.0, 8.0],
                                    inflate: 0.0,
                                    mirror: false,
                                }],
                                children: &[],
                            },
                            AmPartSpec {
                                name: "lowerJaw",
                                pivot: [0.0, -1.0, 0.3],
                                rot: [0.0, 0.0, 0.0],
                                boxes: &[AmBox {
                                    u: 0.0,
                                    v: 0.0,
                                    pos: [-3.0, 0.0, -9.0],
                                    size: [6.0, 3.0, 9.0],
                                    inflate: 0.0,
                                    mirror: false,
                                }],
                                children: &[],
                            },
                        ],
                    }],
                }],
            },
            AmPartSpec {
                name: "eyesBase",
                pivot: [0.0, -7.0, -11.0],
                rot: [0.0, 0.0, 0.0],
                boxes: &[AmBox {
                    u: 3.0,
                    v: 69.0,
                    pos: [-11.0, -1.0, -1.0],
                    size: [23.0, 2.0, 2.0],
                    inflate: 0.0,
                    mirror: false,
                }],
                children: &[
                    AmPartSpec {
                        name: "leftEye",
                        pivot: [13.0, 0.0, 0.0],
                        rot: [0.0, 0.0, 0.0],
                        boxes: &[AmBox {
                            u: 0.0,
                            v: 47.0,
                            pos: [-1.0, -3.0, -3.0],
                            size: [2.0, 6.0, 6.0],
                            inflate: 0.0,
                            mirror: false,
                        }],
                        children: &[],
                    },
                    AmPartSpec {
                        name: "rightEye",
                        pivot: [-12.0, 0.0, 1.0],
                        rot: [0.0, 0.0, 0.0],
                        boxes: &[AmBox {
                            u: 0.0,
                            v: 47.0,
                            pos: [-1.0, -3.0, -4.0],
                            size: [2.0, 6.0, 6.0],
                            inflate: 0.0,
                            mirror: true,
                        }],
                        children: &[],
                    },
                ],
            },
            AmPartSpec {
                name: "tail",
                pivot: [0.0, -1.8, 11.6],
                rot: [0.0, 0.0, 0.0],
                boxes: &[AmBox {
                    u: 59.0,
                    v: 0.0,
                    pos: [-4.5, -5.0, 0.0],
                    size: [9.0, 11.0, 20.0],
                    inflate: 0.0,
                    mirror: false,
                }],
                children: &[
                    AmPartSpec {
                        name: "leftLeg",
                        pivot: [3.0, 5.8, 3.2],
                        rot: [0.0, 0.0, 0.0],
                        boxes: &[
                            AmBox {
                                u: 19.0,
                                v: 13.0,
                                pos: [-1.0, 0.0, -0.8],
                                size: [2.0, 4.0, 3.0],
                                inflate: 0.0,
                                mirror: false,
                            },
                            AmBox {
                                u: 0.0,
                                v: 0.0,
                                pos: [0.0, 2.0, 1.2],
                                size: [0.0, 4.0, 3.0],
                                inflate: 0.0,
                                mirror: false,
                            },
                        ],
                        children: &[],
                    },
                    AmPartSpec {
                        name: "rightLeg",
                        pivot: [-3.0, 5.8, 3.2],
                        rot: [0.0, 0.0, 0.0],
                        boxes: &[
                            AmBox {
                                u: 19.0,
                                v: 13.0,
                                pos: [-1.0, 0.0, -0.8],
                                size: [2.0, 4.0, 3.0],
                                inflate: 0.0,
                                mirror: true,
                            },
                            AmBox {
                                u: 0.0,
                                v: 0.0,
                                pos: [0.0, 2.0, 1.2],
                                size: [0.0, 4.0, 3.0],
                                inflate: 0.0,
                                mirror: true,
                            },
                        ],
                        children: &[],
                    },
                    AmPartSpec {
                        name: "tailFin",
                        pivot: [0.0, 1.0, 7.0],
                        rot: [0.0, 0.0, 0.0],
                        boxes: &[AmBox {
                            u: 0.0,
                            v: 47.0,
                            pos: [0.0, -10.0, -3.0],
                            size: [0.0, 19.0, 32.0],
                            inflate: 0.0,
                            mirror: false,
                        }],
                        children: &[],
                    },
                ],
            },
        ],
    }],
}];

static MODEL_MODELCOSMICCOD_TEX: [f32; 2] = [32.0, 32.0];
static MODEL_MODELCOSMICCOD: &[AmPartSpec] = &[AmPartSpec {
    name: "root",
    pivot: [0.0, 24.0, 0.0],
    rot: [0.0, 0.0, 0.0],
    boxes: &[],
    children: &[AmPartSpec {
        name: "body",
        pivot: [0.0, -2.0, -2.0],
        rot: [0.0, 0.0, 0.0],
        boxes: &[
            AmBox {
                u: 0.0,
                v: 0.0,
                pos: [-1.0, -1.0, -5.0],
                size: [2.0, 3.0, 8.0],
                inflate: 0.0,
                mirror: false,
            },
            AmBox {
                u: 15.0,
                v: 15.0,
                pos: [0.0, -3.0, -2.0],
                size: [0.0, 2.0, 5.0],
                inflate: 0.0,
                mirror: false,
            },
        ],
        children: &[
            AmPartSpec {
                name: "left_fin",
                pivot: [1.0, 2.0, 0.0],
                rot: [0.0, 0.0, -0.829],
                boxes: &[AmBox {
                    u: 0.0,
                    v: 12.0,
                    pos: [0.0, 0.0, -1.0],
                    size: [0.0, 2.0, 2.0],
                    inflate: 0.0,
                    mirror: false,
                }],
                children: &[],
            },
            AmPartSpec {
                name: "right_fin",
                pivot: [-1.0, 2.0, 0.0],
                rot: [0.0, 0.0, 0.829],
                boxes: &[AmBox {
                    u: 0.0,
                    v: 12.0,
                    pos: [0.0, 0.0, -1.0],
                    size: [0.0, 2.0, 2.0],
                    inflate: 0.0,
                    mirror: true,
                }],
                children: &[],
            },
            AmPartSpec {
                name: "mouth",
                pivot: [0.0, 1.0, -5.0],
                rot: [0.0, 0.0, 0.0],
                boxes: &[AmBox {
                    u: 0.0,
                    v: 0.0,
                    pos: [-1.0, -2.0, -1.0],
                    size: [2.0, 2.0, 1.0],
                    inflate: 0.0,
                    mirror: false,
                }],
                children: &[],
            },
            AmPartSpec {
                name: "tail",
                pivot: [0.0, 0.0, 3.0],
                rot: [0.0, 0.0, 0.0],
                boxes: &[AmBox {
                    u: 15.0,
                    v: 6.0,
                    pos: [-0.5, -1.0, 0.0],
                    size: [1.0, 2.0, 6.0],
                    inflate: 0.0,
                    mirror: false,
                }],
                children: &[AmPartSpec {
                    name: "tail_tip",
                    pivot: [0.0, 0.0, 6.0],
                    rot: [0.0, 0.0, 0.0],
                    boxes: &[AmBox {
                        u: 0.0,
                        v: 12.0,
                        pos: [0.0, -3.0, -1.0],
                        size: [0.0, 5.0, 7.0],
                        inflate: 0.0,
                        mirror: false,
                    }],
                    children: &[],
                }],
            },
        ],
    }],
}];

static MODEL_MODELDEVILSHOLEPUPFISH_TEX: [f32; 2] = [32.0, 32.0];
static MODEL_MODELDEVILSHOLEPUPFISH: &[AmPartSpec] = &[AmPartSpec {
    name: "root",
    pivot: [0.0, 24.0, 0.0],
    rot: [0.0, 0.0, 0.0],
    boxes: &[],
    children: &[AmPartSpec {
        name: "body",
        pivot: [0.0, -2.0, 0.0],
        rot: [0.0, 0.0, 0.0],
        boxes: &[AmBox {
            u: 0.0,
            v: 0.0,
            pos: [-1.5, -2.0, -5.0],
            size: [3.0, 4.0, 9.0],
            inflate: 0.0,
            mirror: false,
        }],
        children: &[
            AmPartSpec {
                name: "bottom_fin",
                pivot: [0.0, 2.0, 1.0],
                rot: [0.0, 0.0, 0.0],
                boxes: &[AmBox {
                    u: 0.0,
                    v: 0.0,
                    pos: [0.0, 0.0, 0.0],
                    size: [0.0, 2.0, 3.0],
                    inflate: 0.0,
                    mirror: false,
                }],
                children: &[],
            },
            AmPartSpec {
                name: "dorsal_fin",
                pivot: [0.0, -2.0, 0.0],
                rot: [0.0, 0.0, 0.0],
                boxes: &[AmBox {
                    u: 11.0,
                    v: 14.0,
                    pos: [0.0, -3.0, -2.0],
                    size: [0.0, 3.0, 5.0],
                    inflate: 0.0,
                    mirror: false,
                }],
                children: &[],
            },
            AmPartSpec {
                name: "tail",
                pivot: [0.0, -1.0, 4.0],
                rot: [0.0, 0.0, 0.0],
                boxes: &[AmBox {
                    u: 0.0,
                    v: 14.0,
                    pos: [0.0, -3.0, 0.0],
                    size: [0.0, 6.0, 5.0],
                    inflate: 0.0,
                    mirror: false,
                }],
                children: &[],
            },
            AmPartSpec {
                name: "left_fin",
                pivot: [1.5, 1.0, -2.0],
                rot: [0.0, 0.48, 0.0],
                boxes: &[AmBox {
                    u: 0.0,
                    v: 14.0,
                    pos: [0.0, -1.0, 0.0],
                    size: [0.0, 2.0, 2.0],
                    inflate: 0.0,
                    mirror: false,
                }],
                children: &[],
            },
            AmPartSpec {
                name: "right_fin",
                pivot: [-1.5, 1.0, -2.0],
                rot: [0.0, -0.48, 0.0],
                boxes: &[AmBox {
                    u: 0.0,
                    v: 14.0,
                    pos: [0.0, -1.0, 0.0],
                    size: [0.0, 2.0, 2.0],
                    inflate: 0.0,
                    mirror: true,
                }],
                children: &[],
            },
        ],
    }],
}];

static MODEL_MODELDROPBEAR_TEX: [f32; 2] = [128.0, 128.0];
static MODEL_MODELDROPBEAR: &[AmPartSpec] = &[AmPartSpec {
    name: "root",
    pivot: [0.0, 24.0, 0.0],
    rot: [0.0, 0.0, 0.0],
    boxes: &[],
    children: &[AmPartSpec {
        name: "body",
        pivot: [0.0, -13.0, 8.0],
        rot: [0.0, 0.0, 0.0],
        boxes: &[AmBox {
            u: 0.0,
            v: 31.0,
            pos: [-6.0, -8.0, -7.0],
            size: [12.0, 13.0, 13.0],
            inflate: 0.0,
            mirror: false,
        }],
        children: &[
            AmPartSpec {
                name: "leg_left",
                pivot: [3.4, 5.0, 2.5],
                rot: [0.0, 0.0, 0.0],
                boxes: &[AmBox {
                    u: 0.0,
                    v: 58.0,
                    pos: [-2.5, 0.0, -2.5],
                    size: [5.0, 8.0, 5.0],
                    inflate: 0.0,
                    mirror: false,
                }],
                children: &[],
            },
            AmPartSpec {
                name: "leg_right",
                pivot: [-3.4, 5.0, 2.5],
                rot: [0.0, 0.0, 0.0],
                boxes: &[AmBox {
                    u: 0.0,
                    v: 58.0,
                    pos: [-2.5, 0.0, -2.5],
                    size: [5.0, 8.0, 5.0],
                    inflate: 0.0,
                    mirror: true,
                }],
                children: &[],
            },
            AmPartSpec {
                name: "front_body",
                pivot: [0.0, -2.0, -7.0],
                rot: [0.0, 0.0, 0.0],
                boxes: &[AmBox {
                    u: 0.0,
                    v: 0.0,
                    pos: [-8.0, -8.0, -14.0],
                    size: [16.0, 16.0, 14.0],
                    inflate: 0.0,
                    mirror: false,
                }],
                children: &[
                    AmPartSpec {
                        name: "head",
                        pivot: [0.0, -1.0, -14.0],
                        rot: [0.0, 0.0, 0.0],
                        boxes: &[AmBox {
                            u: 42.0,
                            v: 49.0,
                            pos: [-5.0, -5.0, -9.0],
                            size: [10.0, 8.0, 9.0],
                            inflate: 0.0,
                            mirror: false,
                        }],
                        children: &[
                            AmPartSpec {
                                name: "nose",
                                pivot: [0.0, -0.5, -9.5],
                                rot: [0.0, 0.0, 0.0],
                                boxes: &[AmBox {
                                    u: 0.0,
                                    v: 7.0,
                                    pos: [-1.0, -1.5, -0.5],
                                    size: [2.0, 3.0, 1.0],
                                    inflate: 0.0,
                                    mirror: false,
                                }],
                                children: &[],
                            },
                            AmPartSpec {
                                name: "ear_left",
                                pivot: [2.75, -2.75, -3.5],
                                rot: [0.0, 0.0, 0.0],
                                boxes: &[
                                    AmBox {
                                        u: 21.0,
                                        v: 58.0,
                                        pos: [-0.75, -5.25, -1.5],
                                        size: [6.0, 6.0, 3.0],
                                        inflate: 0.0,
                                        mirror: false,
                                    },
                                    AmBox {
                                        u: 0.0,
                                        v: 0.0,
                                        pos: [2.25, 0.75, -1.5],
                                        size: [3.0, 3.0, 3.0],
                                        inflate: 0.0,
                                        mirror: false,
                                    },
                                ],
                                children: &[],
                            },
                            AmPartSpec {
                                name: "ear_right",
                                pivot: [-2.75, -2.75, -3.5],
                                rot: [0.0, 0.0, 0.0],
                                boxes: &[
                                    AmBox {
                                        u: 21.0,
                                        v: 58.0,
                                        pos: [-5.25, -5.25, -1.5],
                                        size: [6.0, 6.0, 3.0],
                                        inflate: 0.0,
                                        mirror: true,
                                    },
                                    AmBox {
                                        u: 0.0,
                                        v: 0.0,
                                        pos: [-5.25, 0.75, -1.5],
                                        size: [3.0, 3.0, 3.0],
                                        inflate: 0.0,
                                        mirror: true,
                                    },
                                ],
                                children: &[],
                            },
                            AmPartSpec {
                                name: "jaw",
                                pivot: [0.0, 1.0, 0.0],
                                rot: [0.0, 0.0, 0.0],
                                boxes: &[AmBox {
                                    u: 47.0,
                                    v: 0.0,
                                    pos: [-5.0, 0.0, -9.0],
                                    size: [10.0, 4.0, 9.0],
                                    inflate: 0.0,
                                    mirror: false,
                                }],
                                children: &[],
                            },
                        ],
                    },
                    AmPartSpec {
                        name: "arm_left",
                        pivot: [6.75, 3.0, -8.75],
                        rot: [0.0, 0.0, 0.0],
                        boxes: &[AmBox {
                            u: 56.0,
                            v: 26.0,
                            pos: [-1.75, -3.0, -2.25],
                            size: [5.0, 14.0, 5.0],
                            inflate: 0.0,
                            mirror: false,
                        }],
                        children: &[AmPartSpec {
                            name: "claws_left",
                            pivot: [0.25, 11.0, -2.25],
                            rot: [0.0, 0.0, 0.0],
                            boxes: &[AmBox {
                                u: 61.0,
                                v: 14.0,
                                pos: [-3.0, 0.0, -2.0],
                                size: [6.0, 2.0, 5.0],
                                inflate: 0.0,
                                mirror: false,
                            }],
                            children: &[],
                        }],
                    },
                    AmPartSpec {
                        name: "arm_right",
                        pivot: [-6.75, 3.0, -8.75],
                        rot: [0.0, 0.0, 0.0],
                        boxes: &[AmBox {
                            u: 56.0,
                            v: 26.0,
                            pos: [-3.25, -3.0, -2.25],
                            size: [5.0, 14.0, 5.0],
                            inflate: 0.0,
                            mirror: true,
                        }],
                        children: &[AmPartSpec {
                            name: "claws_right",
                            pivot: [-0.25, 11.0, -2.25],
                            rot: [0.0, 0.0, 0.0],
                            boxes: &[AmBox {
                                u: 61.0,
                                v: 14.0,
                                pos: [-3.0, 0.0, -2.0],
                                size: [6.0, 2.0, 5.0],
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

static MODEL_MODELENDERGRADE_TEX: [f32; 2] = [64.0, 64.0];
static MODEL_MODELENDERGRADE: &[AmPartSpec] = &[AmPartSpec {
    name: "root",
    pivot: [0.0, 24.0, 0.0],
    rot: [0.0, 0.0, 0.0],
    boxes: &[],
    children: &[AmPartSpec {
        name: "bodymain",
        pivot: [0.0, -9.0, -1.0],
        rot: [0.0, 0.0, 0.0],
        boxes: &[AmBox {
            u: 0.0,
            v: 0.0,
            pos: [-4.5, -3.5, 0.0],
            size: [9.0, 9.0, 10.0],
            inflate: 0.0,
            mirror: false,
        }],
        children: &[
            AmPartSpec {
                name: "legbackL",
                pivot: [3.5, 3.5, 7.0],
                rot: [0.0, 0.0, 0.0],
                boxes: &[AmBox {
                    u: 11.0,
                    v: 45.0,
                    pos: [-1.5, -1.5, -2.0],
                    size: [3.0, 7.0, 4.0],
                    inflate: 0.0,
                    mirror: false,
                }],
                children: &[],
            },
            AmPartSpec {
                name: "legbackR",
                pivot: [-3.5, 3.5, 7.0],
                rot: [0.0, 0.0, 0.0],
                boxes: &[AmBox {
                    u: 11.0,
                    v: 45.0,
                    pos: [-1.5, -1.5, -2.0],
                    size: [3.0, 7.0, 4.0],
                    inflate: 0.0,
                    mirror: true,
                }],
                children: &[],
            },
            AmPartSpec {
                name: "legmidL",
                pivot: [3.5, 3.5, 1.0],
                rot: [0.0, 0.0, 0.0],
                boxes: &[AmBox {
                    u: 39.0,
                    v: 0.0,
                    pos: [-1.5, -1.5, -2.0],
                    size: [3.0, 7.0, 4.0],
                    inflate: 0.0,
                    mirror: false,
                }],
                children: &[],
            },
            AmPartSpec {
                name: "legmidR",
                pivot: [-3.5, 3.5, 1.0],
                rot: [0.0, 0.0, 0.0],
                boxes: &[AmBox {
                    u: 39.0,
                    v: 0.0,
                    pos: [-1.5, -1.5, -2.0],
                    size: [3.0, 7.0, 4.0],
                    inflate: 0.0,
                    mirror: true,
                }],
                children: &[],
            },
            AmPartSpec {
                name: "bodyfront",
                pivot: [0.0, 0.5, 0.0],
                rot: [0.0, 0.0, 0.0],
                boxes: &[AmBox {
                    u: 25.0,
                    v: 29.0,
                    pos: [-4.0, -3.5, -8.0],
                    size: [8.0, 8.0, 8.0],
                    inflate: 0.0,
                    mirror: false,
                }],
                children: &[
                    AmPartSpec {
                        name: "head",
                        pivot: [0.0, -0.5, -8.0],
                        rot: [0.0, 0.0, 0.0],
                        boxes: &[AmBox {
                            u: 35.0,
                            v: 16.0,
                            pos: [-3.0, -2.0, -4.0],
                            size: [6.0, 6.0, 4.0],
                            inflate: 0.0,
                            mirror: false,
                        }],
                        children: &[AmPartSpec {
                            name: "mouth",
                            pivot: [0.0, 1.5, -4.5],
                            rot: [0.0, 0.0, 0.0],
                            boxes: &[AmBox {
                                u: 26.0,
                                v: 46.0,
                                pos: [-1.5, -1.5, -2.5],
                                size: [3.0, 3.0, 3.0],
                                inflate: 0.0,
                                mirror: false,
                            }],
                            children: &[],
                        }],
                    },
                    AmPartSpec {
                        name: "legfrontL",
                        pivot: [3.5, 3.0, -5.0],
                        rot: [0.0, 0.0, 0.0],
                        boxes: &[AmBox {
                            u: 0.0,
                            v: 37.0,
                            pos: [-1.5, -1.5, -2.0],
                            size: [3.0, 7.0, 4.0],
                            inflate: 0.0,
                            mirror: false,
                        }],
                        children: &[],
                    },
                    AmPartSpec {
                        name: "legfrontR",
                        pivot: [-3.5, 3.0, -5.0],
                        rot: [0.0, 0.0, 0.0],
                        boxes: &[AmBox {
                            u: 0.0,
                            v: 37.0,
                            pos: [-1.5, -1.5, -2.0],
                            size: [3.0, 7.0, 4.0],
                            inflate: 0.0,
                            mirror: true,
                        }],
                        children: &[],
                    },
                ],
            },
            AmPartSpec {
                name: "tail",
                pivot: [0.5, -1.0, 9.9],
                rot: [-0.1745, 0.0, 0.0],
                boxes: &[AmBox {
                    u: 0.0,
                    v: 20.0,
                    pos: [-4.0, -1.5, -2.4],
                    size: [7.0, 7.0, 9.0],
                    inflate: 0.0,
                    mirror: false,
                }],
                children: &[],
            },
        ],
    }],
}];

static MODEL_MODELFART_TEX: [f32; 2] = [64.0, 64.0];
static MODEL_MODELFART: &[AmPartSpec] = &[AmPartSpec {
    name: "main",
    pivot: [0.0, 0.0, 0.0],
    rot: [0.0, 0.0, 0.0],
    boxes: &[AmBox {
        u: 0.0,
        v: 0.0,
        pos: [-4.0, -4.0, -5.0],
        size: [8.0, 8.0, 11.0],
        inflate: 0.0,
        mirror: false,
    }],
    children: &[
        AmPartSpec {
            name: "cube_r1",
            pivot: [0.0, 0.0, 0.5],
            rot: [0.0, 0.0, -0.7854],
            boxes: &[AmBox {
                u: 0.0,
                v: 20.0,
                pos: [0.0, -4.0, -2.5],
                size: [0.0, 8.0, 11.0],
                inflate: 0.0,
                mirror: true,
            }],
            children: &[],
        },
        AmPartSpec {
            name: "cube_r2",
            pivot: [0.0, 0.0, 0.5],
            rot: [0.0, 0.0, 0.7854],
            boxes: &[AmBox {
                u: 0.0,
                v: 20.0,
                pos: [0.0, -4.0, -2.5],
                size: [0.0, 8.0, 11.0],
                inflate: 0.0,
                mirror: false,
            }],
            children: &[],
        },
    ],
}];

static MODEL_MODELFLUTTER_TEX: [f32; 2] = [64.0, 64.0];
static MODEL_MODELFLUTTER: &[AmPartSpec] = &[AmPartSpec {
    name: "root",
    pivot: [0.0, 24.0, 0.0],
    rot: [0.0, 0.0, 0.0],
    boxes: &[],
    children: &[AmPartSpec {
        name: "body",
        pivot: [0.0, -3.9, 0.0],
        rot: [0.0, 0.0, 0.0],
        boxes: &[
            AmBox {
                u: 0.0,
                v: 13.0,
                pos: [-3.5, -3.0, -3.5],
                size: [7.0, 5.0, 7.0],
                inflate: 0.0,
                mirror: false,
            },
            AmBox {
                u: 0.0,
                v: 0.0,
                pos: [-3.5, -3.0, -3.5],
                size: [7.0, 5.0, 7.0],
                inflate: -0.2,
                mirror: false,
            },
        ],
        children: &[
            AmPartSpec {
                name: "eyes",
                pivot: [0.0, -1.0, -3.0],
                rot: [0.0, 0.0, 0.0],
                boxes: &[AmBox {
                    u: 23.0,
                    v: 30.0,
                    pos: [-1.5, -0.5, 0.0],
                    size: [3.0, 1.0, 0.0],
                    inflate: 0.0,
                    mirror: false,
                }],
                children: &[],
            },
            AmPartSpec {
                name: "petals",
                pivot: [0.0, -3.0, 0.0],
                rot: [0.0, 0.0, 0.0],
                boxes: &[],
                children: &[
                    AmPartSpec {
                        name: "front_petal",
                        pivot: [0.0, 0.0, -1.5],
                        rot: [1.1781, 0.0, 0.0],
                        boxes: &[AmBox {
                            u: 0.0,
                            v: 26.0,
                            pos: [-3.5, -7.0, 0.0],
                            size: [7.0, 7.0, 0.0],
                            inflate: 0.0,
                            mirror: false,
                        }],
                        children: &[],
                    },
                    AmPartSpec {
                        name: "left_petal",
                        pivot: [1.5, 0.0, 0.0],
                        rot: [1.1781, -1.5708, 0.0],
                        boxes: &[AmBox {
                            u: 0.0,
                            v: 26.0,
                            pos: [-3.5, -7.0, 0.0],
                            size: [7.0, 7.0, 0.0],
                            inflate: 0.0,
                            mirror: false,
                        }],
                        children: &[],
                    },
                    AmPartSpec {
                        name: "right_petal",
                        pivot: [-1.5, 0.0, 0.0],
                        rot: [1.1781, 1.5708, 0.0],
                        boxes: &[AmBox {
                            u: 0.0,
                            v: 26.0,
                            pos: [-3.5, -7.0, 0.0],
                            size: [7.0, 7.0, 0.0],
                            inflate: 0.0,
                            mirror: true,
                        }],
                        children: &[],
                    },
                    AmPartSpec {
                        name: "back_petal",
                        pivot: [0.0, 0.0, 1.5],
                        rot: [1.1781, 3.1416, 0.0],
                        boxes: &[AmBox {
                            u: 0.0,
                            v: 26.0,
                            pos: [-3.5, -7.0, 0.0],
                            size: [7.0, 7.0, 0.0],
                            inflate: 0.0,
                            mirror: false,
                        }],
                        children: &[],
                    },
                ],
            },
            AmPartSpec {
                name: "left_arm",
                pivot: [3.0, 1.9, -3.0],
                rot: [0.0, -0.7418, 0.0],
                boxes: &[AmBox {
                    u: 0.0,
                    v: 0.0,
                    pos: [-0.5, 0.0, -2.0],
                    size: [1.0, 2.0, 2.0],
                    inflate: 0.0,
                    mirror: false,
                }],
                children: &[],
            },
            AmPartSpec {
                name: "left_leg",
                pivot: [3.0, 1.9, 3.0],
                rot: [-3.1416, -0.7418, 3.1416],
                boxes: &[AmBox {
                    u: 0.0,
                    v: 0.0,
                    pos: [-0.5, 0.0, -2.0],
                    size: [1.0, 2.0, 2.0],
                    inflate: 0.0,
                    mirror: false,
                }],
                children: &[],
            },
            AmPartSpec {
                name: "right_leg",
                pivot: [-3.0, 1.9, 3.0],
                rot: [-3.1416, 0.7418, -3.1416],
                boxes: &[AmBox {
                    u: 0.0,
                    v: 0.0,
                    pos: [-0.5, 0.0, -2.0],
                    size: [1.0, 2.0, 2.0],
                    inflate: 0.0,
                    mirror: true,
                }],
                children: &[],
            },
            AmPartSpec {
                name: "right_arm",
                pivot: [-3.0, 1.9, -3.0],
                rot: [0.0, 0.7418, 0.0],
                boxes: &[AmBox {
                    u: 0.0,
                    v: 0.0,
                    pos: [-0.5, 0.0, -2.0],
                    size: [1.0, 2.0, 2.0],
                    inflate: 0.0,
                    mirror: true,
                }],
                children: &[],
            },
        ],
    }],
}];

static MODEL_MODELFLYINGFISH_TEX: [f32; 2] = [64.0, 64.0];
static MODEL_MODELFLYINGFISH: &[AmPartSpec] = &[AmPartSpec {
    name: "root",
    pivot: [0.0, 24.0, 0.0],
    rot: [0.0, 0.0, 0.0],
    boxes: &[],
    children: &[AmPartSpec {
        name: "body",
        pivot: [0.0, -2.0, -2.0],
        rot: [0.0, 0.0, 0.0],
        boxes: &[
            AmBox {
                u: 11.0,
                v: 16.0,
                pos: [-1.5, -2.0, -4.0],
                size: [3.0, 4.0, 8.0],
                inflate: 0.0,
                mirror: false,
            },
            AmBox {
                u: 10.0,
                v: 6.0,
                pos: [-1.5, -2.0, -5.0],
                size: [3.0, 3.0, 1.0],
                inflate: 0.0,
                mirror: false,
            },
        ],
        children: &[
            AmPartSpec {
                name: "left_pectoralFin",
                pivot: [1.5, 0.0, -1.0],
                rot: [-0.7503, -1.3169, -0.8498],
                boxes: &[AmBox {
                    u: 0.0,
                    v: 0.0,
                    pos: [0.0, 0.0, -2.0],
                    size: [13.0, 0.0, 5.0],
                    inflate: 0.0,
                    mirror: false,
                }],
                children: &[],
            },
            AmPartSpec {
                name: "right_pectoralFin",
                pivot: [-1.5, 0.0, -1.0],
                rot: [-0.7503, 1.3169, 0.8498],
                boxes: &[AmBox {
                    u: 0.0,
                    v: 0.0,
                    pos: [-13.0, 0.0, -2.0],
                    size: [13.0, 0.0, 5.0],
                    inflate: 0.0,
                    mirror: true,
                }],
                children: &[],
            },
            AmPartSpec {
                name: "tail",
                pivot: [0.0, -1.0, 4.0],
                rot: [0.0, 0.0, 0.0],
                boxes: &[
                    AmBox {
                        u: 26.0,
                        v: 6.0,
                        pos: [-1.0, -1.0, 0.0],
                        size: [2.0, 3.0, 8.0],
                        inflate: 0.0,
                        mirror: false,
                    },
                    AmBox {
                        u: 0.0,
                        v: 0.0,
                        pos: [0.0, -2.0, 2.0],
                        size: [0.0, 1.0, 2.0],
                        inflate: 0.0,
                        mirror: false,
                    },
                ],
                children: &[
                    AmPartSpec {
                        name: "tail_fin",
                        pivot: [0.0, 1.0, 6.0],
                        rot: [0.0, 0.0, 0.0],
                        boxes: &[AmBox {
                            u: 0.0,
                            v: 6.0,
                            pos: [0.0, -5.0, -1.0],
                            size: [0.0, 8.0, 9.0],
                            inflate: 0.0,
                            mirror: false,
                        }],
                        children: &[],
                    },
                    AmPartSpec {
                        name: "left_pelvicFin",
                        pivot: [1.0, 2.0, 1.0],
                        rot: [0.0, 0.0, -0.5672],
                        boxes: &[AmBox {
                            u: 0.0,
                            v: 6.0,
                            pos: [0.0, 0.0, 0.0],
                            size: [0.0, 4.0, 4.0],
                            inflate: 0.0,
                            mirror: false,
                        }],
                        children: &[],
                    },
                    AmPartSpec {
                        name: "right_pelvicFin",
                        pivot: [-1.0, 2.0, 1.0],
                        rot: [0.0, 0.0, 0.5672],
                        boxes: &[AmBox {
                            u: 0.0,
                            v: 6.0,
                            pos: [0.0, 0.0, 0.0],
                            size: [0.0, 4.0, 4.0],
                            inflate: 0.0,
                            mirror: true,
                        }],
                        children: &[],
                    },
                ],
            },
        ],
    }],
}];

static MODEL_MODELGIANTSQUID_TEX: [f32; 2] = [128.0, 128.0];
static MODEL_MODELGIANTSQUID: &[AmPartSpec] = &[AmPartSpec {
    name: "root",
    pivot: [0.0, 24.0, 0.0],
    rot: [0.0, 0.0, 0.0],
    boxes: &[],
    children: &[AmPartSpec {
        name: "head",
        pivot: [0.0, -5.0, 0.0],
        rot: [0.0, 0.0, 0.0],
        boxes: &[AmBox {
            u: 43.0,
            v: 35.0,
            pos: [-5.0, -9.0, -5.0],
            size: [10.0, 14.0, 10.0],
            inflate: 0.0,
            mirror: false,
        }],
        children: &[
            AmPartSpec {
                name: "beak",
                pivot: [0.0, 5.0, 0.0],
                rot: [0.0, 0.0, 0.0],
                boxes: &[AmBox {
                    u: 41.0,
                    v: 0.0,
                    pos: [-1.5, 0.0, -2.0],
                    size: [3.0, 2.0, 4.0],
                    inflate: 0.0,
                    mirror: false,
                }],
                children: &[],
            },
            AmPartSpec {
                name: "left_FrontTentacle",
                pivot: [1.5, 5.0, -4.0],
                rot: [0.0, 0.0, 0.0],
                boxes: &[AmBox {
                    u: 18.0,
                    v: 70.0,
                    pos: [-1.0, 0.0, -1.0],
                    size: [2.0, 20.0, 2.0],
                    inflate: 0.0,
                    mirror: false,
                }],
                children: &[AmPartSpec {
                    name: "left_FrontTentacleEnd",
                    pivot: [0.0, 20.0, 0.0],
                    rot: [0.0, 0.0, 0.0],
                    boxes: &[AmBox {
                        u: 18.0,
                        v: 70.0,
                        pos: [-1.0, 0.0, -1.0],
                        size: [2.0, 20.0, 2.0],
                        inflate: 0.0,
                        mirror: false,
                    }],
                    children: &[],
                }],
            },
            AmPartSpec {
                name: "left_FrontMidTentacle",
                pivot: [4.0, 5.0, -2.0],
                rot: [0.0, -1.5708, 0.0],
                boxes: &[AmBox {
                    u: 18.0,
                    v: 70.0,
                    pos: [-1.0, 0.0, -1.0],
                    size: [2.0, 20.0, 2.0],
                    inflate: 0.0,
                    mirror: false,
                }],
                children: &[AmPartSpec {
                    name: "left_FrontMidTentacleEnd",
                    pivot: [0.0, 20.0, 0.0],
                    rot: [0.0, 0.0, 0.0],
                    boxes: &[AmBox {
                        u: 18.0,
                        v: 70.0,
                        pos: [-1.0, 0.0, -1.0],
                        size: [2.0, 20.0, 2.0],
                        inflate: 0.0,
                        mirror: false,
                    }],
                    children: &[],
                }],
            },
            AmPartSpec {
                name: "right_FrontMidTentacle",
                pivot: [-4.0, 5.0, -2.0],
                rot: [0.0, 1.5708, 0.0],
                boxes: &[AmBox {
                    u: 18.0,
                    v: 70.0,
                    pos: [-1.0, 0.0, -1.0],
                    size: [2.0, 20.0, 2.0],
                    inflate: 0.0,
                    mirror: true,
                }],
                children: &[AmPartSpec {
                    name: "right_FrontMidTentacleEnd",
                    pivot: [0.0, 20.0, 0.0],
                    rot: [0.0, 0.0, 0.0],
                    boxes: &[AmBox {
                        u: 18.0,
                        v: 70.0,
                        pos: [-1.0, 0.0, -1.0],
                        size: [2.0, 20.0, 2.0],
                        inflate: 0.0,
                        mirror: true,
                    }],
                    children: &[],
                }],
            },
            AmPartSpec {
                name: "left_BackMidTentacle",
                pivot: [4.0, 5.0, 2.0],
                rot: [0.0, -1.3963, 0.0],
                boxes: &[AmBox {
                    u: 18.0,
                    v: 70.0,
                    pos: [-1.0, 0.0, -1.0],
                    size: [2.0, 20.0, 2.0],
                    inflate: 0.0,
                    mirror: false,
                }],
                children: &[AmPartSpec {
                    name: "left_BackMidTentacleEnd",
                    pivot: [0.0, 20.0, 0.0],
                    rot: [0.0, 0.0, 0.0],
                    boxes: &[AmBox {
                        u: 18.0,
                        v: 70.0,
                        pos: [-1.0, 0.0, -1.0],
                        size: [2.0, 20.0, 2.0],
                        inflate: 0.0,
                        mirror: false,
                    }],
                    children: &[],
                }],
            },
            AmPartSpec {
                name: "right_BackMidTentacle",
                pivot: [-4.0, 5.0, 2.0],
                rot: [0.0, 1.3963, 0.0],
                boxes: &[AmBox {
                    u: 18.0,
                    v: 70.0,
                    pos: [-1.0, 0.0, -1.0],
                    size: [2.0, 20.0, 2.0],
                    inflate: 0.0,
                    mirror: true,
                }],
                children: &[AmPartSpec {
                    name: "right_BackMidTentacleEnd",
                    pivot: [0.0, 20.0, 0.0],
                    rot: [0.0, 0.0, 0.0],
                    boxes: &[AmBox {
                        u: 18.0,
                        v: 70.0,
                        pos: [-1.0, 0.0, -1.0],
                        size: [2.0, 20.0, 2.0],
                        inflate: 0.0,
                        mirror: true,
                    }],
                    children: &[],
                }],
            },
            AmPartSpec {
                name: "left_BackTentacle",
                pivot: [2.0, 5.0, 4.0],
                rot: [0.0, 3.1416, 0.0],
                boxes: &[AmBox {
                    u: 18.0,
                    v: 70.0,
                    pos: [-1.0, 0.0, -1.0],
                    size: [2.0, 20.0, 2.0],
                    inflate: 0.0,
                    mirror: false,
                }],
                children: &[AmPartSpec {
                    name: "left_BackTentacleEnd",
                    pivot: [0.0, 20.0, 0.0],
                    rot: [0.0, 0.0, 0.0],
                    boxes: &[AmBox {
                        u: 18.0,
                        v: 70.0,
                        pos: [-1.0, 0.0, -1.0],
                        size: [2.0, 20.0, 2.0],
                        inflate: 0.0,
                        mirror: false,
                    }],
                    children: &[],
                }],
            },
            AmPartSpec {
                name: "right_BackTentacle",
                pivot: [-2.0, 5.0, 4.0],
                rot: [0.0, -3.1416, 0.0],
                boxes: &[AmBox {
                    u: 18.0,
                    v: 70.0,
                    pos: [-1.0, 0.0, -1.0],
                    size: [2.0, 20.0, 2.0],
                    inflate: 0.0,
                    mirror: true,
                }],
                children: &[AmPartSpec {
                    name: "right_BackTentacleEnd",
                    pivot: [0.0, 20.0, 0.0],
                    rot: [0.0, 0.0, 0.0],
                    boxes: &[AmBox {
                        u: 18.0,
                        v: 70.0,
                        pos: [-1.0, 0.0, -1.0],
                        size: [2.0, 20.0, 2.0],
                        inflate: 0.0,
                        mirror: true,
                    }],
                    children: &[],
                }],
            },
            AmPartSpec {
                name: "right_FrontTentacle",
                pivot: [-1.5, 5.0, -4.0],
                rot: [0.0, 0.0, 0.0],
                boxes: &[AmBox {
                    u: 18.0,
                    v: 70.0,
                    pos: [-1.0, 0.0, -1.0],
                    size: [2.0, 20.0, 2.0],
                    inflate: 0.0,
                    mirror: true,
                }],
                children: &[AmPartSpec {
                    name: "right_tentacleEnd",
                    pivot: [0.0, 20.0, 0.0],
                    rot: [0.0, 0.0, 0.0],
                    boxes: &[AmBox {
                        u: 18.0,
                        v: 70.0,
                        pos: [-1.0, 0.0, -1.0],
                        size: [2.0, 20.0, 2.0],
                        inflate: 0.0,
                        mirror: true,
                    }],
                    children: &[],
                }],
            },
            AmPartSpec {
                name: "left_arm",
                pivot: [3.0, 5.0, 0.0],
                rot: [0.0, -1.5708, 0.0],
                boxes: &[AmBox {
                    u: 32.0,
                    v: 66.0,
                    pos: [-1.0, 0.0, -1.0],
                    size: [2.0, 20.0, 2.0],
                    inflate: 0.0,
                    mirror: false,
                }],
                children: &[AmPartSpec {
                    name: "left_arm2",
                    pivot: [0.0, 20.0, 0.0],
                    rot: [0.0, 0.0, 0.0],
                    boxes: &[AmBox {
                        u: 45.0,
                        v: 60.0,
                        pos: [-1.0, 0.0, -1.0],
                        size: [2.0, 35.0, 2.0],
                        inflate: 0.0,
                        mirror: false,
                    }],
                    children: &[AmPartSpec {
                        name: "left_arm3",
                        pivot: [0.0, 35.0, 0.0],
                        rot: [0.0, 0.0, 0.0],
                        boxes: &[AmBox {
                            u: 45.0,
                            v: 60.0,
                            pos: [-1.0, 0.0, -1.0],
                            size: [2.0, 35.0, 2.0],
                            inflate: 0.0,
                            mirror: false,
                        }],
                        children: &[AmPartSpec {
                            name: "left_arm4",
                            pivot: [0.0, 35.0, 0.0],
                            rot: [0.0, 0.0, 0.0],
                            boxes: &[AmBox {
                                u: 45.0,
                                v: 60.0,
                                pos: [-1.0, 0.0, -1.0],
                                size: [2.0, 35.0, 2.0],
                                inflate: 0.0,
                                mirror: false,
                            }],
                            children: &[AmPartSpec {
                                name: "left_hand",
                                pivot: [0.0, 35.0, 0.0],
                                rot: [0.0, 0.0, 0.0],
                                boxes: &[AmBox {
                                    u: 54.0,
                                    v: 60.0,
                                    pos: [-3.0, 0.0, -1.3],
                                    size: [6.0, 14.0, 3.0],
                                    inflate: 0.0,
                                    mirror: false,
                                }],
                                children: &[],
                            }],
                        }],
                    }],
                }],
            },
            AmPartSpec {
                name: "right_arm",
                pivot: [-3.0, 5.0, 0.0],
                rot: [0.0, 1.5708, 0.0],
                boxes: &[AmBox {
                    u: 32.0,
                    v: 66.0,
                    pos: [-1.0, 0.0, -1.0],
                    size: [2.0, 20.0, 2.0],
                    inflate: 0.0,
                    mirror: true,
                }],
                children: &[AmPartSpec {
                    name: "right_arm2",
                    pivot: [0.0, 20.0, 0.0],
                    rot: [0.0, 0.0, 0.0],
                    boxes: &[AmBox {
                        u: 45.0,
                        v: 60.0,
                        pos: [-1.0, 0.0, -1.0],
                        size: [2.0, 35.0, 2.0],
                        inflate: 0.0,
                        mirror: true,
                    }],
                    children: &[AmPartSpec {
                        name: "right_arm3",
                        pivot: [0.0, 35.0, 0.0],
                        rot: [0.0, 0.0, 0.0],
                        boxes: &[AmBox {
                            u: 45.0,
                            v: 60.0,
                            pos: [-1.0, 0.0, -1.0],
                            size: [2.0, 35.0, 2.0],
                            inflate: 0.0,
                            mirror: true,
                        }],
                        children: &[AmPartSpec {
                            name: "right_arm4",
                            pivot: [0.0, 35.0, 0.0],
                            rot: [0.0, 0.0, 0.0],
                            boxes: &[AmBox {
                                u: 45.0,
                                v: 60.0,
                                pos: [-1.0, 0.0, -1.0],
                                size: [2.0, 35.0, 2.0],
                                inflate: 0.0,
                                mirror: true,
                            }],
                            children: &[AmPartSpec {
                                name: "right_hand",
                                pivot: [0.0, 35.0, 0.0],
                                rot: [0.0, 0.0, 0.0],
                                boxes: &[AmBox {
                                    u: 54.0,
                                    v: 60.0,
                                    pos: [-3.0, 0.0, -1.3],
                                    size: [6.0, 14.0, 3.0],
                                    inflate: 0.0,
                                    mirror: true,
                                }],
                                children: &[],
                            }],
                        }],
                    }],
                }],
            },
            AmPartSpec {
                name: "left_eye",
                pivot: [5.9, 0.5, 0.0],
                rot: [0.0, 0.0, 0.0],
                boxes: &[AmBox {
                    u: 53.0,
                    v: 19.0,
                    pos: [-1.5, -3.5, -3.5],
                    size: [3.0, 7.0, 7.0],
                    inflate: 0.0,
                    mirror: false,
                }],
                children: &[AmPartSpec {
                    name: "left_pupil_pivot",
                    pivot: [1.55, 0.0, 0.0],
                    rot: [0.0, 0.0, 0.0],
                    boxes: &[],
                    children: &[AmPartSpec {
                        name: "left_pupil",
                        pivot: [0.0, 0.0, 0.0],
                        rot: [0.0, 0.0, 0.0],
                        boxes: &[AmBox {
                            u: 0.0,
                            v: 0.0,
                            pos: [0.0, -2.5, -2.5],
                            size: [0.0, 5.0, 5.0],
                            inflate: 0.0,
                            mirror: false,
                        }],
                        children: &[],
                    }],
                }],
            },
            AmPartSpec {
                name: "right_eye",
                pivot: [-5.9, 0.5, 0.0],
                rot: [0.0, 0.0, 0.0],
                boxes: &[AmBox {
                    u: 53.0,
                    v: 19.0,
                    pos: [-1.5, -3.5, -3.5],
                    size: [3.0, 7.0, 7.0],
                    inflate: 0.0,
                    mirror: true,
                }],
                children: &[AmPartSpec {
                    name: "right_pupil_pivot",
                    pivot: [-1.55, 0.0, 0.0],
                    rot: [0.0, 0.0, 0.0],
                    boxes: &[],
                    children: &[AmPartSpec {
                        name: "right_pupil",
                        pivot: [0.0, 0.0, 0.0],
                        rot: [0.0, 0.0, 0.0],
                        boxes: &[AmBox {
                            u: 0.0,
                            v: 0.0,
                            pos: [0.0, -2.5, -2.5],
                            size: [0.0, 5.0, 5.0],
                            inflate: 0.0,
                            mirror: true,
                        }],
                        children: &[],
                    }],
                }],
            },
            AmPartSpec {
                name: "mantle",
                pivot: [0.0, -5.0, 0.0],
                rot: [0.0, 0.0, 0.0],
                boxes: &[AmBox {
                    u: 0.0,
                    v: 0.0,
                    pos: [-7.0, -31.0, -6.0],
                    size: [14.0, 32.0, 12.0],
                    inflate: 0.0,
                    mirror: false,
                }],
                children: &[AmPartSpec {
                    name: "mantle_end",
                    pivot: [0.0, -31.0, 0.0],
                    rot: [0.0, 0.0, 0.0],
                    boxes: &[AmBox {
                        u: 53.0,
                        v: 0.0,
                        pos: [-4.0, -7.0, -4.0],
                        size: [8.0, 10.0, 8.0],
                        inflate: 0.0,
                        mirror: false,
                    }],
                    children: &[
                        AmPartSpec {
                            name: "left_membrane",
                            pivot: [0.0, -2.0, 0.0],
                            rot: [0.0, 0.0, 0.0],
                            boxes: &[AmBox {
                                u: 0.0,
                                v: 45.0,
                                pos: [0.0, -12.0, 0.0],
                                size: [17.0, 24.0, 0.0],
                                inflate: 0.0,
                                mirror: false,
                            }],
                            children: &[],
                        },
                        AmPartSpec {
                            name: "right_membrane",
                            pivot: [0.0, -2.0, 0.0],
                            rot: [0.0, 0.0, 0.0],
                            boxes: &[AmBox {
                                u: 0.0,
                                v: 45.0,
                                pos: [-17.0, -12.0, 0.0],
                                size: [17.0, 24.0, 0.0],
                                inflate: 0.0,
                                mirror: true,
                            }],
                            children: &[],
                        },
                    ],
                }],
            },
        ],
    }],
}];

static MODEL_MODELGUSTER_TEX: [f32; 2] = [128.0, 128.0];
static MODEL_MODELGUSTER: &[AmPartSpec] = &[AmPartSpec {
    name: "root",
    pivot: [0.0, 24.0, 0.0],
    rot: [0.0, 0.0, 0.0],
    boxes: &[],
    children: &[
        AmPartSpec {
            name: "tornado",
            pivot: [0.0, -4.0, 0.0],
            rot: [0.0, 0.0, 0.0],
            boxes: &[AmBox {
                u: 65.0,
                v: 72.0,
                pos: [-4.0, -4.0, -4.0],
                size: [8.0, 8.0, 8.0],
                inflate: 0.0,
                mirror: false,
            }],
            children: &[AmPartSpec {
                name: "tornado2",
                pivot: [0.0, -8.0, 0.0],
                rot: [0.0, 0.0, 0.0],
                boxes: &[AmBox {
                    u: 0.0,
                    v: 72.0,
                    pos: [-8.0, -4.0, -8.0],
                    size: [16.0, 8.0, 16.0],
                    inflate: 0.0,
                    mirror: false,
                }],
                children: &[
                    AmPartSpec {
                        name: "tornadomid",
                        pivot: [0.0, 6.0, 0.0],
                        rot: [0.0, 0.0, 0.0],
                        boxes: &[AmBox {
                            u: 16.0,
                            v: 96.0,
                            pos: [-14.0, -4.0, -14.0],
                            size: [28.0, 4.0, 28.0],
                            inflate: 0.0,
                            mirror: false,
                        }],
                        children: &[],
                    },
                    AmPartSpec {
                        name: "tornado3",
                        pivot: [0.0, -8.0, 0.0],
                        rot: [0.0, 0.0, 0.0],
                        boxes: &[AmBox {
                            u: 0.0,
                            v: 39.0,
                            pos: [-12.0, -4.0, -12.0],
                            size: [24.0, 8.0, 24.0],
                            inflate: 0.0,
                            mirror: false,
                        }],
                        children: &[AmPartSpec {
                            name: "tornado4",
                            pivot: [0.0, -8.0, 0.0],
                            rot: [0.0, 0.0, 0.0],
                            boxes: &[AmBox {
                                u: 0.0,
                                v: 0.0,
                                pos: [-15.0, -4.0, -15.0],
                                size: [30.0, 8.0, 30.0],
                                inflate: 0.0,
                                mirror: false,
                            }],
                            children: &[],
                        }],
                    },
                ],
            }],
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
                    boxes: &[AmBox {
                        u: 8.0,
                        v: 13.0,
                        pos: [-3.0, -4.0, 0.0],
                        size: [6.0, 8.0, 0.0],
                        inflate: 0.0,
                        mirror: false,
                    }],
                    children: &[],
                },
                AmPartSpec {
                    name: "eye_right",
                    pivot: [-4.0, 0.0, 0.0],
                    rot: [0.0, 0.0, 0.0],
                    boxes: &[AmBox {
                        u: 8.0,
                        v: 13.0,
                        pos: [-3.0, -4.0, 0.0],
                        size: [6.0, 8.0, 0.0],
                        inflate: 0.0,
                        mirror: true,
                    }],
                    children: &[],
                },
            ],
        },
    ],
}];

static MODEL_MODELHAMMERHEADSHARK_TEX: [f32; 2] = [128.0, 128.0];
static MODEL_MODELHAMMERHEADSHARK: &[AmPartSpec] = &[AmPartSpec {
    name: "root",
    pivot: [0.0, 24.0, 0.0],
    rot: [0.0, 0.0, 0.0],
    boxes: &[],
    children: &[AmPartSpec {
        name: "main_body",
        pivot: [0.0, -6.0, 0.0],
        rot: [0.0, 0.0, 0.0],
        boxes: &[AmBox {
            u: 0.0,
            v: 0.0,
            pos: [-5.0, -4.0, -14.0],
            size: [10.0, 10.0, 25.0],
            inflate: 0.0,
            mirror: false,
        }],
        children: &[
            AmPartSpec {
                name: "head",
                pivot: [0.0, -1.0, -14.5],
                rot: [0.0, 0.0, 0.0],
                boxes: &[AmBox {
                    u: 40.0,
                    v: 55.0,
                    pos: [-4.0, -1.0, -6.5],
                    size: [8.0, 7.0, 7.0],
                    inflate: 0.0,
                    mirror: false,
                }],
                children: &[AmPartSpec {
                    name: "head_hammer",
                    pivot: [0.0, 1.5, -7.0],
                    rot: [0.0, 0.0, 0.0],
                    boxes: &[AmBox {
                        u: 32.0,
                        v: 36.0,
                        pos: [-11.0, -1.5, -3.5],
                        size: [22.0, 3.0, 7.0],
                        inflate: 0.0,
                        mirror: false,
                    }],
                    children: &[],
                }],
            },
            AmPartSpec {
                name: "finL",
                pivot: [6.0, 6.0, -6.5],
                rot: [0.0, -0.2182, 0.2618],
                boxes: &[AmBox {
                    u: 47.0,
                    v: 47.0,
                    pos: [-1.0, -1.0, -1.0],
                    size: [14.0, 1.0, 6.0],
                    inflate: 0.0,
                    mirror: false,
                }],
                children: &[],
            },
            AmPartSpec {
                name: "finR",
                pivot: [-6.0, 6.0, -6.5],
                rot: [0.0, 0.2182, -0.2618],
                boxes: &[AmBox {
                    u: 47.0,
                    v: 47.0,
                    pos: [-13.0, -1.0, -1.0],
                    size: [14.0, 1.0, 6.0],
                    inflate: 0.0,
                    mirror: true,
                }],
                children: &[],
            },
            AmPartSpec {
                name: "topfin",
                pivot: [0.0, -4.0, -3.5],
                rot: [-0.2182, 0.0, 0.0],
                boxes: &[AmBox {
                    u: 0.0,
                    v: 0.0,
                    pos: [-1.0, -13.0, -2.0],
                    size: [2.0, 14.0, 7.0],
                    inflate: 0.0,
                    mirror: false,
                }],
                children: &[],
            },
            AmPartSpec {
                name: "tail1",
                pivot: [0.0, -0.3, 11.75],
                rot: [0.0, 0.0, 0.0],
                boxes: &[AmBox {
                    u: 0.0,
                    v: 36.0,
                    pos: [-4.0, -2.5, -0.75],
                    size: [8.0, 8.0, 15.0],
                    inflate: 0.0,
                    mirror: false,
                }],
                children: &[
                    AmPartSpec {
                        name: "tail_finL",
                        pivot: [3.0, 5.3, 5.75],
                        rot: [0.0, -0.48, 1.0036],
                        boxes: &[AmBox {
                            u: 64.0,
                            v: 55.0,
                            pos: [0.0, -1.0, 0.0],
                            size: [8.0, 1.0, 4.0],
                            inflate: 0.0,
                            mirror: false,
                        }],
                        children: &[],
                    },
                    AmPartSpec {
                        name: "tail_finR",
                        pivot: [-3.0, 5.3, 5.75],
                        rot: [0.0, 0.48, -1.0036],
                        boxes: &[AmBox {
                            u: 64.0,
                            v: 55.0,
                            pos: [-8.0, -1.0, 0.0],
                            size: [8.0, 1.0, 4.0],
                            inflate: 0.0,
                            mirror: true,
                        }],
                        children: &[],
                    },
                    AmPartSpec {
                        name: "topfintail",
                        pivot: [0.0, -2.7, 9.75],
                        rot: [-0.2182, 0.0, 0.0],
                        boxes: &[AmBox {
                            u: 0.0,
                            v: 36.0,
                            pos: [-0.5, -4.0237, -1.7836],
                            size: [1.0, 5.0, 4.0],
                            inflate: 0.0,
                            mirror: false,
                        }],
                        children: &[],
                    },
                    AmPartSpec {
                        name: "tail2",
                        pivot: [0.0, 0.3, 14.75],
                        rot: [0.0, 0.0, 0.0],
                        boxes: &[AmBox {
                            u: 46.0,
                            v: 0.0,
                            pos: [-2.5, -2.0, -0.5],
                            size: [5.0, 6.0, 14.0],
                            inflate: 0.0,
                            mirror: false,
                        }],
                        children: &[AmPartSpec {
                            name: "tail3",
                            pivot: [0.0, 0.0, 12.0],
                            rot: [0.0, 0.0, 0.0],
                            boxes: &[],
                            children: &[
                                AmPartSpec {
                                    name: "tailbottomend",
                                    pivot: [-0.5, 1.5, 0.0],
                                    rot: [-2.7489, 0.0, 0.0],
                                    boxes: &[AmBox {
                                        u: 17.0,
                                        v: 60.0,
                                        pos: [0.0, -11.5, -2.5],
                                        size: [1.0, 14.0, 6.0],
                                        inflate: 0.0,
                                        mirror: false,
                                    }],
                                    children: &[],
                                },
                                AmPartSpec {
                                    name: "tailtopend",
                                    pivot: [0.0, -0.5, 0.0],
                                    rot: [-0.829, 0.0, 0.0],
                                    boxes: &[AmBox {
                                        u: 0.0,
                                        v: 60.0,
                                        pos: [-1.0, -16.5, -1.5],
                                        size: [2.0, 19.0, 6.0],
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
    }],
}];

static MODEL_MODELHUMMINGBIRD_TEX: [f32; 2] = [32.0, 32.0];
static MODEL_MODELHUMMINGBIRD: &[AmPartSpec] = &[AmPartSpec {
    name: "root",
    pivot: [0.0, 24.0, 0.0],
    rot: [0.0, 0.0, 0.0],
    boxes: &[],
    children: &[AmPartSpec {
        name: "body",
        pivot: [0.0, -0.5, -0.5],
        rot: [0.2618, 0.0, 0.0],
        boxes: &[AmBox {
            u: 0.0,
            v: 6.0,
            pos: [-1.5, -4.7, -1.4],
            size: [3.0, 5.0, 3.0],
            inflate: 0.0,
            mirror: false,
        }],
        children: &[
            AmPartSpec {
                name: "head",
                pivot: [0.0, -4.4, 0.6],
                rot: [-0.2182, 0.0, 0.0],
                boxes: &[
                    AmBox {
                        u: 10.0,
                        v: 12.0,
                        pos: [-1.5, -3.1, -2.1],
                        size: [3.0, 3.0, 3.0],
                        inflate: 0.1,
                        mirror: false,
                    },
                    AmBox {
                        u: 12.0,
                        v: 0.0,
                        pos: [-0.5, -2.1, -5.2],
                        size: [1.0, 1.0, 3.0],
                        inflate: 0.0,
                        mirror: false,
                    },
                ],
                children: &[],
            },
            AmPartSpec {
                name: "wingL",
                pivot: [1.5, -4.5, 0.5],
                rot: [0.0, 0.0, 0.0],
                boxes: &[],
                children: &[AmPartSpec {
                    name: "wingL_r1",
                    pivot: [-0.3, 0.0, -1.0],
                    rot: [0.0, 0.0, -0.0873],
                    boxes: &[AmBox {
                        u: 0.0,
                        v: 15.0,
                        pos: [0.0, 0.0, -0.1],
                        size: [1.0, 5.0, 2.0],
                        inflate: 0.0,
                        mirror: false,
                    }],
                    children: &[],
                }],
            },
            AmPartSpec {
                name: "wingR",
                pivot: [-1.5, -4.5, 0.5],
                rot: [0.0, 0.0, 0.0],
                boxes: &[],
                children: &[AmPartSpec {
                    name: "wingR_r1",
                    pivot: [0.3, 0.0, -1.0],
                    rot: [0.0, 0.0, 0.0873],
                    boxes: &[AmBox {
                        u: 0.0,
                        v: 15.0,
                        pos: [-1.0, 0.0, -0.1],
                        size: [1.0, 5.0, 2.0],
                        inflate: 0.0,
                        mirror: true,
                    }],
                    children: &[],
                }],
            },
            AmPartSpec {
                name: "tail",
                pivot: [0.0, -0.1, 1.5],
                rot: [-0.48, 0.0, 0.0],
                boxes: &[AmBox {
                    u: 0.0,
                    v: 0.0,
                    pos: [-1.5, 0.0, 0.0],
                    size: [3.0, 0.0, 5.0],
                    inflate: 0.0,
                    mirror: false,
                }],
                children: &[],
            },
            AmPartSpec {
                name: "legL",
                pivot: [0.9, -0.7, -1.1],
                rot: [-0.2618, 0.0, 0.0],
                boxes: &[AmBox {
                    u: 0.0,
                    v: 0.0,
                    pos: [-0.5, 0.0, -1.0],
                    size: [1.0, 1.0, 1.0],
                    inflate: 0.0,
                    mirror: false,
                }],
                children: &[],
            },
            AmPartSpec {
                name: "legR",
                pivot: [-0.9, -0.7, -1.1],
                rot: [-0.2618, 0.0, 0.0],
                boxes: &[AmBox {
                    u: 0.0,
                    v: 0.0,
                    pos: [-0.5, 0.0, -1.0],
                    size: [1.0, 1.0, 1.0],
                    inflate: 0.0,
                    mirror: true,
                }],
                children: &[],
            },
        ],
    }],
}];

static MODEL_MODELKOMODODRAGON_TEX: [f32; 2] = [128.0, 128.0];
static MODEL_MODELKOMODODRAGON: &[AmPartSpec] = &[AmPartSpec {
    name: "root",
    pivot: [0.0, 24.0, 0.0],
    rot: [0.0, 0.0, 0.0],
    boxes: &[],
    children: &[AmPartSpec {
        name: "body",
        pivot: [0.0, -11.0, -1.0],
        rot: [0.0, 0.0, 0.0],
        boxes: &[AmBox {
            u: 0.0,
            v: 0.0,
            pos: [-5.0, -4.0, -11.0],
            size: [10.0, 9.0, 23.0],
            inflate: 0.0,
            mirror: false,
        }],
        children: &[
            AmPartSpec {
                name: "neck",
                pivot: [0.0, -1.0, -10.0],
                rot: [0.0, 0.0, 0.0],
                boxes: &[AmBox {
                    u: 0.0,
                    v: 60.0,
                    pos: [-3.5, -3.0, -7.0],
                    size: [7.0, 7.0, 6.0],
                    inflate: 0.0,
                    mirror: false,
                }],
                children: &[AmPartSpec {
                    name: "head",
                    pivot: [0.0, -1.0, -7.0],
                    rot: [0.0, 0.0, 0.0],
                    boxes: &[AmBox {
                        u: 44.0,
                        v: 0.0,
                        pos: [-3.5, -2.0, -10.0],
                        size: [7.0, 5.0, 10.0],
                        inflate: 0.0,
                        mirror: false,
                    }],
                    children: &[AmPartSpec {
                        name: "tongue",
                        pivot: [0.0, 1.0, -10.0],
                        rot: [0.0, 0.0, 0.0],
                        boxes: &[AmBox {
                            u: 60.0,
                            v: 26.0,
                            pos: [-1.5, 0.0, -7.0],
                            size: [3.0, 0.0, 7.0],
                            inflate: 0.0,
                            mirror: false,
                        }],
                        children: &[],
                    }],
                }],
            },
            AmPartSpec {
                name: "tail1",
                pivot: [0.0, -1.0, 11.0],
                rot: [-0.4014, 0.0, 0.0],
                boxes: &[AmBox {
                    u: 0.0,
                    v: 33.0,
                    pos: [-3.0, -2.0, 1.0],
                    size: [6.0, 6.0, 20.0],
                    inflate: 0.0,
                    mirror: false,
                }],
                children: &[AmPartSpec {
                    name: "tail2",
                    pivot: [0.0, 1.0, 20.0],
                    rot: [0.4014, 0.0, 0.0],
                    boxes: &[AmBox {
                        u: 35.0,
                        v: 42.0,
                        pos: [-1.5, -2.0, 1.0],
                        size: [3.0, 4.0, 18.0],
                        inflate: 0.0,
                        mirror: false,
                    }],
                    children: &[],
                }],
            },
            AmPartSpec {
                name: "left_shoulder",
                pivot: [1.5, 2.0, -5.5],
                rot: [0.0, 0.0, 0.0],
                boxes: &[],
                children: &[AmPartSpec {
                    name: "left_arm",
                    pivot: [4.5, 0.0, -0.5],
                    rot: [0.0, 0.0, 0.0],
                    boxes: &[
                        AmBox {
                            u: 0.0,
                            v: 33.0,
                            pos: [-2.0, -3.0, -2.0],
                            size: [4.0, 12.0, 4.0],
                            inflate: 0.0,
                            mirror: false,
                        },
                        AmBox {
                            u: 57.0,
                            v: 34.0,
                            pos: [-4.0, 8.99, -5.0],
                            size: [8.0, 0.0, 7.0],
                            inflate: 0.0,
                            mirror: false,
                        },
                    ],
                    children: &[],
                }],
            },
            AmPartSpec {
                name: "right_shoulder",
                pivot: [-1.5, 2.0, -5.5],
                rot: [0.0, 0.0, 0.0],
                boxes: &[],
                children: &[AmPartSpec {
                    name: "right_arm",
                    pivot: [-4.5, 0.0, -0.5],
                    rot: [0.0, 0.0, 0.0],
                    boxes: &[
                        AmBox {
                            u: 0.0,
                            v: 33.0,
                            pos: [-2.0, -3.0, -2.0],
                            size: [4.0, 12.0, 4.0],
                            inflate: 0.0,
                            mirror: true,
                        },
                        AmBox {
                            u: 57.0,
                            v: 34.0,
                            pos: [-4.0, 8.99, -5.0],
                            size: [8.0, 0.0, 7.0],
                            inflate: 0.0,
                            mirror: true,
                        },
                    ],
                    children: &[],
                }],
            },
            AmPartSpec {
                name: "left_hip",
                pivot: [1.5, 2.0, 7.5],
                rot: [0.0, 0.0, 0.0],
                boxes: &[],
                children: &[AmPartSpec {
                    name: "left_leg",
                    pivot: [2.5, 0.0, 0.5],
                    rot: [0.0, 0.0, 0.0],
                    boxes: &[
                        AmBox {
                            u: 0.0,
                            v: 0.0,
                            pos: [-1.0, -3.0, -2.0],
                            size: [4.0, 12.0, 5.0],
                            inflate: 0.0,
                            mirror: false,
                        },
                        AmBox {
                            u: 33.0,
                            v: 33.0,
                            pos: [-3.0, 8.99, -5.0],
                            size: [8.0, 0.0, 7.0],
                            inflate: 0.0,
                            mirror: false,
                        },
                    ],
                    children: &[],
                }],
            },
            AmPartSpec {
                name: "right_hip",
                pivot: [-1.5, 2.0, 7.5],
                rot: [0.0, 0.0, 0.0],
                boxes: &[],
                children: &[AmPartSpec {
                    name: "right_leg",
                    pivot: [-2.5, 0.0, 0.5],
                    rot: [0.0, 0.0, 0.0],
                    boxes: &[
                        AmBox {
                            u: 0.0,
                            v: 0.0,
                            pos: [-3.0, -3.0, -2.0],
                            size: [4.0, 12.0, 5.0],
                            inflate: 0.0,
                            mirror: true,
                        },
                        AmBox {
                            u: 33.0,
                            v: 33.0,
                            pos: [-5.0, 8.99, -5.0],
                            size: [8.0, 0.0, 7.0],
                            inflate: 0.0,
                            mirror: true,
                        },
                    ],
                    children: &[],
                }],
            },
        ],
    }],
}];

static MODEL_MODELLAVIATHAN_TEX: [f32; 2] = [256.0, 256.0];
static MODEL_MODELLAVIATHAN: &[AmPartSpec] = &[AmPartSpec {
    name: "root",
    pivot: [0.0, 24.0, 0.0],
    rot: [0.0, 0.0, 0.0],
    boxes: &[],
    children: &[AmPartSpec {
        name: "body",
        pivot: [0.0, 0.0, 0.0],
        rot: [0.0, 0.0, 0.0],
        boxes: &[AmBox {
            u: 0.0,
            v: 0.0,
            pos: [-20.0, -27.0, -31.0],
            size: [40.0, 27.0, 64.0],
            inflate: 0.0,
            mirror: false,
        }],
        children: &[
            AmPartSpec {
                name: "leftArm",
                pivot: [20.0, -9.0, -28.0],
                rot: [0.0, 0.0, 0.0],
                boxes: &[
                    AmBox {
                        u: 150.0,
                        v: 151.0,
                        pos: [0.0, -2.0, -3.0],
                        size: [21.0, 4.0, 13.0],
                        inflate: 0.0,
                        mirror: false,
                    },
                    AmBox {
                        u: 0.0,
                        v: 49.0,
                        pos: [13.0, -1.9, 1.0],
                        size: [10.0, 0.0, 14.0],
                        inflate: 0.0,
                        mirror: false,
                    },
                ],
                children: &[],
            },
            AmPartSpec {
                name: "rightArm",
                pivot: [-20.0, -9.0, -28.0],
                rot: [0.0, 0.0, 0.0],
                boxes: &[
                    AmBox {
                        u: 150.0,
                        v: 151.0,
                        pos: [-21.0, -2.0, -3.0],
                        size: [21.0, 4.0, 13.0],
                        inflate: 0.0,
                        mirror: true,
                    },
                    AmBox {
                        u: 0.0,
                        v: 49.0,
                        pos: [-23.0, -1.9, 1.0],
                        size: [10.0, 0.0, 14.0],
                        inflate: 0.0,
                        mirror: true,
                    },
                ],
                children: &[],
            },
            AmPartSpec {
                name: "leftLeg",
                pivot: [20.0, -8.0, 21.0],
                rot: [0.0, 0.0, 0.0],
                boxes: &[
                    AmBox {
                        u: 65.0,
                        v: 151.0,
                        pos: [0.0, -2.0, -5.0],
                        size: [25.0, 4.0, 17.0],
                        inflate: 0.0,
                        mirror: false,
                    },
                    AmBox {
                        u: 0.0,
                        v: 30.0,
                        pos: [23.0, -1.9, -4.0],
                        size: [4.0, 0.0, 18.0],
                        inflate: 0.0,
                        mirror: false,
                    },
                ],
                children: &[],
            },
            AmPartSpec {
                name: "rightLeg",
                pivot: [-20.0, -8.0, 21.0],
                rot: [0.0, 0.0, 0.0],
                boxes: &[
                    AmBox {
                        u: 65.0,
                        v: 151.0,
                        pos: [-25.0, -2.0, -5.0],
                        size: [25.0, 4.0, 17.0],
                        inflate: 0.0,
                        mirror: true,
                    },
                    AmBox {
                        u: 0.0,
                        v: 30.0,
                        pos: [-27.0, -1.9, -4.0],
                        size: [4.0, 0.0, 18.0],
                        inflate: 0.0,
                        mirror: true,
                    },
                ],
                children: &[],
            },
            AmPartSpec {
                name: "tail",
                pivot: [0.0, -20.0, 33.0],
                rot: [0.0, 0.0, 0.0],
                boxes: &[AmBox {
                    u: 92.0,
                    v: 92.0,
                    pos: [-7.0, -4.0, 0.0],
                    size: [14.0, 9.0, 49.0],
                    inflate: 0.0,
                    mirror: false,
                }],
                children: &[],
            },
            AmPartSpec {
                name: "neck",
                pivot: [0.0, -19.0, -32.0],
                rot: [0.0, 0.0, 0.0],
                boxes: &[
                    AmBox {
                        u: 0.0,
                        v: 138.0,
                        pos: [-7.0, -5.0, -35.0],
                        size: [14.0, 11.0, 36.0],
                        inflate: 0.0,
                        mirror: false,
                    },
                    AmBox {
                        u: 0.0,
                        v: 0.0,
                        pos: [-1.0, -7.0, -34.0],
                        size: [2.0, 2.0, 6.0],
                        inflate: 0.0,
                        mirror: false,
                    },
                    AmBox {
                        u: 0.0,
                        v: 0.0,
                        pos: [-1.0, -7.0, -25.0],
                        size: [2.0, 2.0, 6.0],
                        inflate: 0.0,
                        mirror: false,
                    },
                    AmBox {
                        u: 0.0,
                        v: 0.0,
                        pos: [-1.0, -7.0, -16.0],
                        size: [2.0, 2.0, 6.0],
                        inflate: 0.0,
                        mirror: false,
                    },
                    AmBox {
                        u: 0.0,
                        v: 0.0,
                        pos: [-1.0, -7.0, -7.0],
                        size: [2.0, 2.0, 6.0],
                        inflate: 0.0,
                        mirror: false,
                    },
                ],
                children: &[AmPartSpec {
                    name: "neck2",
                    pivot: [0.0, 0.0, -35.0],
                    rot: [0.0, 0.0, 0.0],
                    boxes: &[
                        AmBox {
                            u: 145.0,
                            v: 0.0,
                            pos: [-5.0, -4.0, -39.0],
                            size: [10.0, 9.0, 39.0],
                            inflate: 0.0,
                            mirror: false,
                        },
                        AmBox {
                            u: 0.0,
                            v: 0.0,
                            pos: [-1.0, -6.0, -35.0],
                            size: [2.0, 2.0, 6.0],
                            inflate: 0.0,
                            mirror: false,
                        },
                        AmBox {
                            u: 0.0,
                            v: 0.0,
                            pos: [-1.0, -6.0, -26.0],
                            size: [2.0, 2.0, 6.0],
                            inflate: 0.0,
                            mirror: false,
                        },
                        AmBox {
                            u: 0.0,
                            v: 0.0,
                            pos: [-1.0, -6.0, -17.0],
                            size: [2.0, 2.0, 6.0],
                            inflate: 0.0,
                            mirror: false,
                        },
                        AmBox {
                            u: 0.0,
                            v: 0.0,
                            pos: [-1.0, -6.0, -8.0],
                            size: [2.0, 2.0, 6.0],
                            inflate: 0.0,
                            mirror: false,
                        },
                    ],
                    children: &[AmPartSpec {
                        name: "head",
                        pivot: [0.0, -1.0, -40.0],
                        rot: [0.0, 0.0, 0.0],
                        boxes: &[
                            AmBox {
                                u: 0.0,
                                v: 0.0,
                                pos: [-6.0, -5.0, -16.0],
                                size: [12.0, 12.0, 17.0],
                                inflate: 0.0,
                                mirror: false,
                            },
                            AmBox {
                                u: 0.0,
                                v: 49.0,
                                pos: [1.0, -10.0, -14.0],
                                size: [3.0, 5.0, 3.0],
                                inflate: 0.0,
                                mirror: false,
                            },
                            AmBox {
                                u: 0.0,
                                v: 41.0,
                                pos: [-3.0, -7.0, -8.0],
                                size: [2.0, 2.0, 2.0],
                                inflate: 0.0,
                                mirror: false,
                            },
                            AmBox {
                                u: 27.0,
                                v: 30.0,
                                pos: [0.0, -8.0, -4.0],
                                size: [2.0, 3.0, 2.0],
                                inflate: 0.0,
                                mirror: false,
                            },
                        ],
                        children: &[
                            AmPartSpec {
                                name: "bottom_jaw",
                                pivot: [0.0, 2.0, -16.0],
                                rot: [0.0, 0.0, 0.0],
                                boxes: &[
                                    AmBox {
                                        u: 27.0,
                                        v: 30.0,
                                        pos: [-4.0, 0.0, -9.0],
                                        size: [8.0, 3.0, 9.0],
                                        inflate: 0.0,
                                        mirror: false,
                                    },
                                    AmBox {
                                        u: 0.0,
                                        v: 92.0,
                                        pos: [-3.5, -2.0, -9.0],
                                        size: [7.0, 2.0, 9.0],
                                        inflate: 0.0,
                                        mirror: false,
                                    },
                                ],
                                children: &[],
                            },
                            AmPartSpec {
                                name: "top_jaw",
                                pivot: [0.0, 2.0, -16.0],
                                rot: [0.0, 0.0, 0.0],
                                boxes: &[
                                    AmBox {
                                        u: 103.0,
                                        v: 92.0,
                                        pos: [-3.0, -4.0, -9.0],
                                        size: [6.0, 4.0, 9.0],
                                        inflate: 0.0,
                                        mirror: false,
                                    },
                                    AmBox {
                                        u: 0.0,
                                        v: 104.0,
                                        pos: [-3.0, 0.0, -9.0],
                                        size: [6.0, 2.0, 9.0],
                                        inflate: 0.0,
                                        mirror: false,
                                    },
                                    AmBox {
                                        u: 0.0,
                                        v: 30.0,
                                        pos: [-2.0, -4.0, -11.0],
                                        size: [4.0, 8.0, 2.0],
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
            AmPartSpec {
                name: "shell",
                pivot: [0.0, -27.0, 1.0],
                rot: [0.0, 0.0, 0.0],
                boxes: &[AmBox {
                    u: 0.0,
                    v: 92.0,
                    pos: [-16.0, -7.0, -19.0],
                    size: [32.0, 7.0, 38.0],
                    inflate: 0.0,
                    mirror: false,
                }],
                children: &[],
            },
            AmPartSpec {
                name: "vent1",
                pivot: [10.5, -27.0, -26.5],
                rot: [0.0, 0.0, 0.0],
                boxes: &[AmBox {
                    u: 224.0,
                    v: 65.0,
                    pos: [-2.5, -10.0, -2.5],
                    size: [5.0, 10.0, 5.0],
                    inflate: 0.0,
                    mirror: false,
                }],
                children: &[],
            },
            AmPartSpec {
                name: "vent2",
                pivot: [7.0, -27.0, 27.0],
                rot: [0.0, 0.0, 0.0],
                boxes: &[AmBox {
                    u: 216.0,
                    v: 104.0,
                    pos: [-2.0, -7.0, -2.0],
                    size: [4.0, 7.0, 4.0],
                    inflate: 0.0,
                    mirror: false,
                }],
                children: &[],
            },
            AmPartSpec {
                name: "vent3",
                pivot: [-6.5, -27.0, 24.5],
                rot: [0.0, 0.0, 0.0],
                boxes: &[AmBox {
                    u: 182.0,
                    v: 103.0,
                    pos: [-2.5, -14.0, -2.5],
                    size: [5.0, 14.0, 5.0],
                    inflate: 0.0,
                    mirror: false,
                }],
                children: &[],
            },
            AmPartSpec {
                name: "vent4",
                pivot: [-6.0, -27.0, -23.0],
                rot: [0.0, 0.0, 0.0],
                boxes: &[AmBox {
                    u: 226.0,
                    v: 124.0,
                    pos: [-3.0, -13.0, -3.0],
                    size: [6.0, 13.0, 6.0],
                    inflate: 0.0,
                    mirror: false,
                }],
                children: &[],
            },
        ],
    }],
}];

static MODEL_MODELLEAFCUTTERANT_TEX: [f32; 2] = [32.0, 32.0];
static MODEL_MODELLEAFCUTTERANT: &[AmPartSpec] = &[AmPartSpec {
    name: "root",
    pivot: [0.0, 24.0, 0.0],
    rot: [0.0, 0.0, 0.0],
    boxes: &[],
    children: &[AmPartSpec {
        name: "body",
        pivot: [0.0, -4.0, 0.125],
        rot: [0.0, 0.0, 0.0],
        boxes: &[AmBox {
            u: 14.0,
            v: 5.0,
            pos: [-1.0, -0.4, -2.125],
            size: [2.0, 2.0, 5.0],
            inflate: 0.0,
            mirror: false,
        }],
        children: &[
            AmPartSpec {
                name: "legfront_left",
                pivot: [1.0, 1.0, -1.125],
                rot: [0.0, 0.2618, 0.0],
                boxes: &[AmBox {
                    u: 0.0,
                    v: 19.0,
                    pos: [0.0, -1.0, 0.0],
                    size: [4.0, 4.0, 0.0],
                    inflate: 0.0,
                    mirror: false,
                }],
                children: &[],
            },
            AmPartSpec {
                name: "legfront_right",
                pivot: [-1.0, 1.0, -1.125],
                rot: [0.0, -0.2618, 0.0],
                boxes: &[AmBox {
                    u: 0.0,
                    v: 19.0,
                    pos: [-4.0, -1.0, 0.0],
                    size: [4.0, 4.0, 0.0],
                    inflate: 0.0,
                    mirror: true,
                }],
                children: &[],
            },
            AmPartSpec {
                name: "legmid_left",
                pivot: [1.0, 1.0, 0.875],
                rot: [0.0, 0.0, 0.0],
                boxes: &[AmBox {
                    u: 0.0,
                    v: 19.0,
                    pos: [0.0, -1.0, 0.0],
                    size: [4.0, 4.0, 0.0],
                    inflate: 0.0,
                    mirror: false,
                }],
                children: &[],
            },
            AmPartSpec {
                name: "legmid_right",
                pivot: [-1.0, 1.0, 0.875],
                rot: [0.0, 0.0, 0.0],
                boxes: &[AmBox {
                    u: 0.0,
                    v: 19.0,
                    pos: [-4.0, -1.0, 0.0],
                    size: [4.0, 4.0, 0.0],
                    inflate: 0.0,
                    mirror: true,
                }],
                children: &[],
            },
            AmPartSpec {
                name: "legback_left",
                pivot: [1.0, 1.0, 2.875],
                rot: [0.0, -0.3491, 0.0],
                boxes: &[AmBox {
                    u: 0.0,
                    v: 19.0,
                    pos: [0.0, -1.0, 0.0],
                    size: [4.0, 4.0, 0.0],
                    inflate: 0.0,
                    mirror: false,
                }],
                children: &[],
            },
            AmPartSpec {
                name: "legback_right",
                pivot: [-1.0, 1.0, 2.875],
                rot: [0.0, 0.3491, 0.0],
                boxes: &[AmBox {
                    u: 0.0,
                    v: 19.0,
                    pos: [-4.0, -1.0, 0.0],
                    size: [4.0, 4.0, 0.0],
                    inflate: 0.0,
                    mirror: true,
                }],
                children: &[],
            },
            AmPartSpec {
                name: "abdomen",
                pivot: [0.0, 0.0, 2.875],
                rot: [0.0, 0.0, 0.0],
                boxes: &[AmBox {
                    u: 0.0,
                    v: 0.0,
                    pos: [-2.0, -3.0, 0.0],
                    size: [4.0, 4.0, 5.0],
                    inflate: 0.0,
                    mirror: false,
                }],
                children: &[],
            },
            AmPartSpec {
                name: "head",
                pivot: [0.0, -0.5, -2.125],
                rot: [0.0, 0.0, 0.0],
                boxes: &[AmBox {
                    u: 0.0,
                    v: 10.0,
                    pos: [-2.0, -2.0, -4.0],
                    size: [4.0, 3.0, 5.0],
                    inflate: 0.0,
                    mirror: false,
                }],
                children: &[
                    AmPartSpec {
                        name: "leaf",
                        pivot: [0.0, 1.0, -5.0],
                        rot: [0.3491, 0.0, 0.0],
                        boxes: &[],
                        children: &[AmPartSpec {
                            name: "leaf_r1",
                            pivot: [0.0, 0.0, 2.0],
                            rot: [0.5672, 0.0, 0.0],
                            boxes: &[AmBox {
                                u: 6.0,
                                v: 5.0,
                                pos: [0.0, -14.0, -6.0],
                                size: [0.0, 14.0, 13.0],
                                inflate: 0.0,
                                mirror: false,
                            }],
                            children: &[],
                        }],
                    },
                    AmPartSpec {
                        name: "antenna_left",
                        pivot: [0.0, -2.0, -4.0],
                        rot: [-0.3927, -0.2618, 0.1745],
                        boxes: &[AmBox {
                            u: 12.0,
                            v: 13.0,
                            pos: [0.0, 0.0, -6.0],
                            size: [5.0, 0.0, 6.0],
                            inflate: 0.0,
                            mirror: false,
                        }],
                        children: &[],
                    },
                    AmPartSpec {
                        name: "antenna_right",
                        pivot: [0.0, -2.0, -4.0],
                        rot: [-0.3927, 0.2618, -0.1745],
                        boxes: &[AmBox {
                            u: 12.0,
                            v: 13.0,
                            pos: [-5.0, 0.0, -6.0],
                            size: [5.0, 0.0, 6.0],
                            inflate: 0.0,
                            mirror: true,
                        }],
                        children: &[],
                    },
                    AmPartSpec {
                        name: "fangs",
                        pivot: [0.0, 1.0, -5.0],
                        rot: [0.0, 0.0, 0.0],
                        boxes: &[AmBox {
                            u: 14.0,
                            v: 0.0,
                            pos: [-1.0, -1.0, -1.0],
                            size: [2.0, 1.0, 2.0],
                            inflate: 0.0,
                            mirror: false,
                        }],
                        children: &[],
                    },
                ],
            },
        ],
    }],
}];

static MODEL_MODELLOBSTER_TEX: [f32; 2] = [64.0, 64.0];
static MODEL_MODELLOBSTER: &[AmPartSpec] = &[AmPartSpec {
    name: "root",
    pivot: [0.0, 24.0, 0.0],
    rot: [0.0, 0.0, 0.0],
    boxes: &[],
    children: &[AmPartSpec {
        name: "body",
        pivot: [0.0, -1.0, 0.0],
        rot: [0.0, 0.0, 0.0],
        boxes: &[AmBox {
            u: 0.0,
            v: 11.0,
            pos: [-2.0, -1.4, -7.0],
            size: [4.0, 2.0, 7.0],
            inflate: 0.0,
            mirror: false,
        }],
        children: &[
            AmPartSpec {
                name: "antenna_left",
                pivot: [1.4, -0.5, -7.0],
                rot: [-0.3054, -0.4363, 0.0],
                boxes: &[AmBox {
                    u: 18.0,
                    v: 18.0,
                    pos: [0.0, -0.9, -5.0],
                    size: [0.0, 1.0, 5.0],
                    inflate: 0.0,
                    mirror: false,
                }],
                children: &[],
            },
            AmPartSpec {
                name: "antenna_right",
                pivot: [-1.4, -0.5, -7.0],
                rot: [-0.3054, 0.4363, 0.0],
                boxes: &[AmBox {
                    u: 18.0,
                    v: 20.0,
                    pos: [0.0, -0.9, -5.0],
                    size: [0.0, 1.0, 5.0],
                    inflate: 0.0,
                    mirror: true,
                }],
                children: &[],
            },
            AmPartSpec {
                name: "arm_left",
                pivot: [1.7, -0.4, -5.0],
                rot: [0.0, 0.6981, 0.3491],
                boxes: &[AmBox {
                    u: 15.0,
                    v: 5.0,
                    pos: [0.0, 0.0, -0.5],
                    size: [4.0, 0.0, 1.0],
                    inflate: 0.0,
                    mirror: false,
                }],
                children: &[AmPartSpec {
                    name: "hand_left",
                    pivot: [4.0, 0.4, 0.4],
                    rot: [0.0, 0.6981, 0.0],
                    boxes: &[AmBox {
                        u: 0.0,
                        v: 21.0,
                        pos: [0.0, -1.0, -1.9],
                        size: [3.0, 1.0, 2.0],
                        inflate: 0.0,
                        mirror: false,
                    }],
                    children: &[],
                }],
            },
            AmPartSpec {
                name: "arm_right",
                pivot: [-1.7, -0.4, -5.0],
                rot: [0.0, -0.6981, -0.3491],
                boxes: &[AmBox {
                    u: 15.0,
                    v: 6.0,
                    pos: [-4.0, 0.0, -0.5],
                    size: [4.0, 0.0, 1.0],
                    inflate: 0.0,
                    mirror: true,
                }],
                children: &[AmPartSpec {
                    name: "hand_right",
                    pivot: [-4.0, 0.4, 0.4],
                    rot: [0.0, -0.6981, 0.0],
                    boxes: &[AmBox {
                        u: 0.0,
                        v: 25.0,
                        pos: [-3.0, -1.0, -1.9],
                        size: [3.0, 1.0, 2.0],
                        inflate: 0.0,
                        mirror: true,
                    }],
                    children: &[],
                }],
            },
            AmPartSpec {
                name: "tail",
                pivot: [0.0, -0.4, 0.0],
                rot: [0.0, 0.0, 0.0],
                boxes: &[AmBox {
                    u: 0.0,
                    v: 0.0,
                    pos: [-1.5, -1.0, 0.0],
                    size: [3.0, 2.0, 8.0],
                    inflate: 0.0,
                    mirror: false,
                }],
                children: &[AmPartSpec {
                    name: "tail2",
                    pivot: [0.0, 0.0, 6.0],
                    rot: [0.0, 0.0, 0.0],
                    boxes: &[AmBox {
                        u: 15.0,
                        v: 0.0,
                        pos: [-4.0, 0.0, 0.0],
                        size: [8.0, 0.0, 4.0],
                        inflate: 0.0,
                        mirror: false,
                    }],
                    children: &[],
                }],
            },
            AmPartSpec {
                name: "legs_left",
                pivot: [2.0, 0.1, -1.45],
                rot: [0.0, 0.0, 0.3054],
                boxes: &[AmBox {
                    u: 16.0,
                    v: 11.0,
                    pos: [0.0, 0.0, -3.55],
                    size: [3.0, 0.0, 5.0],
                    inflate: 0.0,
                    mirror: false,
                }],
                children: &[],
            },
            AmPartSpec {
                name: "legs_right",
                pivot: [-2.0, 0.1, -1.45],
                rot: [0.0, 0.0, -0.3054],
                boxes: &[AmBox {
                    u: 25.0,
                    v: 11.0,
                    pos: [-3.0, 0.0, -3.55],
                    size: [3.0, 0.0, 5.0],
                    inflate: 0.0,
                    mirror: true,
                }],
                children: &[],
            },
        ],
    }],
}];

static MODEL_MODELMANEDWOLF_TEX: [f32; 2] = [64.0, 64.0];
static MODEL_MODELMANEDWOLF: &[AmPartSpec] = &[AmPartSpec {
    name: "root",
    pivot: [0.0, 24.0, 0.0],
    rot: [0.0, 0.0, 0.0],
    boxes: &[],
    children: &[AmPartSpec {
        name: "body",
        pivot: [0.0, -17.0, 2.0],
        rot: [0.0, 0.0, 0.0],
        boxes: &[
            AmBox {
                u: 0.0,
                v: 0.0,
                pos: [-3.0, -4.0, -10.0],
                size: [6.0, 8.0, 17.0],
                inflate: 0.0,
                mirror: false,
            },
            AmBox {
                u: 0.0,
                v: 26.0,
                pos: [-3.5, -4.4, -10.1],
                size: [7.0, 5.0, 8.0],
                inflate: 0.0,
                mirror: false,
            },
        ],
        children: &[
            AmPartSpec {
                name: "neck",
                pivot: [0.0, -1.0, -9.0],
                rot: [-0.6545, 0.0, 0.0],
                boxes: &[
                    AmBox {
                        u: 30.0,
                        v: 0.0,
                        pos: [-2.5, -3.0, -6.0],
                        size: [5.0, 5.0, 7.0],
                        inflate: 0.0,
                        mirror: false,
                    },
                    AmBox {
                        u: 42.0,
                        v: 39.0,
                        pos: [-1.5, -6.0, -5.0],
                        size: [3.0, 3.0, 6.0],
                        inflate: 0.0,
                        mirror: false,
                    },
                ],
                children: &[AmPartSpec {
                    name: "head_pivot",
                    pivot: [0.0, -0.8, -6.0],
                    rot: [0.6545, 0.0, 0.0],
                    boxes: &[],
                    children: &[AmPartSpec {
                        name: "head",
                        pivot: [0.0, 0.0, 0.0],
                        rot: [0.0, 0.0, 0.0],
                        boxes: &[
                            AmBox {
                                u: 0.0,
                                v: 40.0,
                                pos: [-3.0, -2.0, -4.0],
                                size: [6.0, 5.0, 5.0],
                                inflate: 0.0,
                                mirror: false,
                            },
                            AmBox {
                                u: 44.0,
                                v: 22.0,
                                pos: [-1.5, 0.0, -8.0],
                                size: [3.0, 3.0, 4.0],
                                inflate: 0.0,
                                mirror: false,
                            },
                        ],
                        children: &[
                            AmPartSpec {
                                name: "left_ear_pivot",
                                pivot: [2.0, -2.0, -1.6],
                                rot: [0.0, 0.0, 0.0],
                                boxes: &[],
                                children: &[AmPartSpec {
                                    name: "left_ear",
                                    pivot: [0.0, 0.0, 0.0],
                                    rot: [-0.0479, -0.2129, 0.2233],
                                    boxes: &[AmBox {
                                        u: 47.0,
                                        v: 13.0,
                                        pos: [-1.0, -5.0, -0.4],
                                        size: [3.0, 6.0, 1.0],
                                        inflate: 0.0,
                                        mirror: false,
                                    }],
                                    children: &[],
                                }],
                            },
                            AmPartSpec {
                                name: "right_ear_pivot",
                                pivot: [-2.0, -2.0, -1.6],
                                rot: [0.0, 0.0, 0.0],
                                boxes: &[],
                                children: &[AmPartSpec {
                                    name: "right_ear",
                                    pivot: [0.0, 0.0, 0.0],
                                    rot: [-0.0479, 0.2129, -0.2233],
                                    boxes: &[AmBox {
                                        u: 47.0,
                                        v: 13.0,
                                        pos: [-2.0, -5.0, -0.4],
                                        size: [3.0, 6.0, 1.0],
                                        inflate: 0.0,
                                        mirror: true,
                                    }],
                                    children: &[],
                                }],
                            },
                        ],
                    }],
                }],
            },
            AmPartSpec {
                name: "tail",
                pivot: [0.0, -2.0, 7.0],
                rot: [0.0, 0.0, 0.0],
                boxes: &[AmBox {
                    u: 31.0,
                    v: 26.0,
                    pos: [-2.0, -1.0, -1.0],
                    size: [4.0, 14.0, 4.0],
                    inflate: 0.0,
                    mirror: false,
                }],
                children: &[],
            },
            AmPartSpec {
                name: "left_arm",
                pivot: [1.8, 5.0, -8.0],
                rot: [0.0, 0.0, 0.0],
                boxes: &[AmBox {
                    u: 0.0,
                    v: 0.0,
                    pos: [-1.0, -1.0, -1.0],
                    size: [2.0, 13.0, 2.0],
                    inflate: 0.0,
                    mirror: false,
                }],
                children: &[],
            },
            AmPartSpec {
                name: "right_arm",
                pivot: [-1.8, 5.0, -8.0],
                rot: [0.0, 0.0, 0.0],
                boxes: &[AmBox {
                    u: 0.0,
                    v: 0.0,
                    pos: [-1.0, -1.0, -1.0],
                    size: [2.0, 13.0, 2.0],
                    inflate: 0.0,
                    mirror: true,
                }],
                children: &[],
            },
            AmPartSpec {
                name: "left_leg",
                pivot: [2.0, 3.0, 5.0],
                rot: [0.0, 0.0, 0.0],
                boxes: &[AmBox {
                    u: 23.0,
                    v: 42.0,
                    pos: [-0.8, -2.0, -0.9],
                    size: [2.0, 16.0, 3.0],
                    inflate: 0.0,
                    mirror: false,
                }],
                children: &[],
            },
            AmPartSpec {
                name: "right_leg",
                pivot: [-2.0, 3.0, 5.0],
                rot: [0.0, 0.0, 0.0],
                boxes: &[AmBox {
                    u: 23.0,
                    v: 42.0,
                    pos: [-1.2, -2.0, -0.9],
                    size: [2.0, 16.0, 3.0],
                    inflate: 0.0,
                    mirror: true,
                }],
                children: &[],
            },
        ],
    }],
}];

static MODEL_MODELMANTISSHRIMP_TEX: [f32; 2] = [128.0, 128.0];
static MODEL_MODELMANTISSHRIMP: &[AmPartSpec] = &[AmPartSpec {
    name: "root",
    pivot: [0.0, 24.0, 0.0],
    rot: [0.0, 0.0, 0.0],
    boxes: &[],
    children: &[AmPartSpec {
        name: "body",
        pivot: [0.0, -14.0, -5.0],
        rot: [0.0, 0.0, 0.0],
        boxes: &[AmBox {
            u: 0.0,
            v: 0.0,
            pos: [-6.0, -2.0, 0.0],
            size: [12.0, 10.0, 25.0],
            inflate: 0.0,
            mirror: false,
        }],
        children: &[
            AmPartSpec {
                name: "tail",
                pivot: [0.0, 0.0, 21.0],
                rot: [-0.2182, 0.0, 0.0],
                boxes: &[AmBox {
                    u: 50.0,
                    v: 0.0,
                    pos: [-7.0, 0.0, 0.0],
                    size: [14.0, 9.0, 9.0],
                    inflate: 0.0,
                    mirror: false,
                }],
                children: &[],
            },
            AmPartSpec {
                name: "legs_front",
                pivot: [0.0, 5.0, -7.0],
                rot: [0.0, 0.0, 0.0],
                boxes: &[AmBox {
                    u: 0.0,
                    v: 61.0,
                    pos: [-5.0, 0.0, 0.0],
                    size: [10.0, 9.0, 8.0],
                    inflate: 0.0,
                    mirror: false,
                }],
                children: &[],
            },
            AmPartSpec {
                name: "legs_back",
                pivot: [0.0, 8.0, 1.0],
                rot: [0.0, 0.0, 0.0],
                boxes: &[AmBox {
                    u: 0.0,
                    v: 36.0,
                    pos: [-5.0, 0.0, 0.0],
                    size: [10.0, 6.0, 18.0],
                    inflate: 0.0,
                    mirror: false,
                }],
                children: &[],
            },
            AmPartSpec {
                name: "head",
                pivot: [0.0, 4.0, 2.0],
                rot: [0.3491, 0.0, 0.0],
                boxes: &[AmBox {
                    u: 49.0,
                    v: 53.0,
                    pos: [-6.0, -14.0, -8.0],
                    size: [12.0, 14.0, 8.0],
                    inflate: 0.1,
                    mirror: false,
                }],
                children: &[
                    AmPartSpec {
                        name: "flapper_left",
                        pivot: [4.0, -14.0, -8.0],
                        rot: [-0.48, 0.2182, 0.0],
                        boxes: &[AmBox {
                            u: 50.0,
                            v: 19.0,
                            pos: [0.0, 0.0, 0.0],
                            size: [14.0, 5.0, 0.0],
                            inflate: 0.0,
                            mirror: false,
                        }],
                        children: &[],
                    },
                    AmPartSpec {
                        name: "flapper_right",
                        pivot: [-4.0, -14.0, -8.0],
                        rot: [-0.48, -0.2182, 0.0],
                        boxes: &[AmBox {
                            u: 50.0,
                            v: 19.0,
                            pos: [-14.0, 0.0, 0.0],
                            size: [14.0, 5.0, 0.0],
                            inflate: 0.0,
                            mirror: true,
                        }],
                        children: &[],
                    },
                    AmPartSpec {
                        name: "eye_left",
                        pivot: [3.0, -14.0, -4.0],
                        rot: [0.0, 0.0, 0.0],
                        boxes: &[AmBox {
                            u: 0.0,
                            v: 15.0,
                            pos: [-2.0, -4.0, -2.0],
                            size: [4.0, 4.0, 4.0],
                            inflate: 0.0,
                            mirror: false,
                        }],
                        children: &[],
                    },
                    AmPartSpec {
                        name: "eye_right",
                        pivot: [-3.0, -14.0, -4.0],
                        rot: [0.0, 0.0, 0.0],
                        boxes: &[AmBox {
                            u: 0.0,
                            v: 15.0,
                            pos: [-2.0, -4.0, -2.0],
                            size: [4.0, 4.0, 4.0],
                            inflate: 0.0,
                            mirror: true,
                        }],
                        children: &[],
                    },
                    AmPartSpec {
                        name: "arm_left",
                        pivot: [4.0, -1.0, -8.0],
                        rot: [0.0, 0.0, 0.0],
                        boxes: &[AmBox {
                            u: 0.0,
                            v: 36.0,
                            pos: [-2.5, -9.0, -2.0],
                            size: [5.0, 10.0, 3.0],
                            inflate: 0.0,
                            mirror: false,
                        }],
                        children: &[AmPartSpec {
                            name: "fist_left",
                            pivot: [-1.0, -7.0, -1.0],
                            rot: [0.0, 0.0, 0.0],
                            boxes: &[AmBox {
                                u: 0.0,
                                v: 0.0,
                                pos: [-1.0, -1.0, -4.0],
                                size: [4.0, 10.0, 4.0],
                                inflate: 0.0,
                                mirror: false,
                            }],
                            children: &[],
                        }],
                    },
                    AmPartSpec {
                        name: "arm_right",
                        pivot: [-4.0, -1.0, -8.0],
                        rot: [0.0, 0.0, 0.0],
                        boxes: &[AmBox {
                            u: 0.0,
                            v: 36.0,
                            pos: [-2.5, -9.0, -2.0],
                            size: [5.0, 10.0, 3.0],
                            inflate: 0.0,
                            mirror: true,
                        }],
                        children: &[AmPartSpec {
                            name: "fist_right",
                            pivot: [1.0, -7.0, -1.0],
                            rot: [0.0, 0.0, 0.0],
                            boxes: &[AmBox {
                                u: 0.0,
                                v: 0.0,
                                pos: [-3.0, -1.0, -4.0],
                                size: [4.0, 10.0, 4.0],
                                inflate: 0.0,
                                mirror: true,
                            }],
                            children: &[],
                        }],
                    },
                    AmPartSpec {
                        name: "whisker_left",
                        pivot: [1.0, -14.0, -8.0],
                        rot: [0.0, -0.3927, 0.0],
                        boxes: &[AmBox {
                            u: 39.0,
                            v: 39.0,
                            pos: [0.0, 0.0, -13.0],
                            size: [8.0, 0.0, 13.0],
                            inflate: 0.0,
                            mirror: false,
                        }],
                        children: &[],
                    },
                    AmPartSpec {
                        name: "whisker_right",
                        pivot: [-1.0, -14.0, -8.0],
                        rot: [0.0, 0.3927, 0.0],
                        boxes: &[AmBox {
                            u: 39.0,
                            v: 39.0,
                            pos: [-8.0, 0.0, -13.0],
                            size: [8.0, 0.0, 13.0],
                            inflate: 0.0,
                            mirror: true,
                        }],
                        children: &[],
                    },
                ],
            },
        ],
    }],
}];

static MODEL_MODELMIMICOCTOPUS_TEX: [f32; 2] = [64.0, 64.0];
static MODEL_MODELMIMICOCTOPUS: &[AmPartSpec] = &[AmPartSpec {
    name: "root",
    pivot: [0.0, 24.0, 0.0],
    rot: [0.0, 0.0, 0.0],
    boxes: &[],
    children: &[AmPartSpec {
        name: "body",
        pivot: [0.0, -3.0, 0.0],
        rot: [0.0, 0.0, 0.0],
        boxes: &[AmBox {
            u: 30.0,
            v: 24.0,
            pos: [-3.0, -2.0, -4.0],
            size: [6.0, 4.0, 7.0],
            inflate: 0.0,
            mirror: false,
        }],
        children: &[
            AmPartSpec {
                name: "leftEye",
                pivot: [2.0, -2.0, -2.5],
                rot: [0.0, 0.0, 0.0],
                boxes: &[AmBox {
                    u: 35.0,
                    v: 18.0,
                    pos: [-1.0, -1.0, -1.5],
                    size: [2.0, 1.0, 3.0],
                    inflate: 0.0,
                    mirror: false,
                }],
                children: &[AmPartSpec {
                    name: "leftEyeSpike",
                    pivot: [-1.0, -1.0, -1.5],
                    rot: [0.0, 0.0, 0.0],
                    boxes: &[AmBox {
                        u: 0.0,
                        v: 0.0,
                        pos: [0.0, -4.0, 0.0],
                        size: [0.0, 4.0, 2.0],
                        inflate: 0.0,
                        mirror: false,
                    }],
                    children: &[],
                }],
            },
            AmPartSpec {
                name: "rightEye",
                pivot: [-2.0, -2.0, -2.5],
                rot: [0.0, 0.0, 0.0],
                boxes: &[AmBox {
                    u: 35.0,
                    v: 18.0,
                    pos: [-1.0, -1.0, -1.5],
                    size: [2.0, 1.0, 3.0],
                    inflate: 0.0,
                    mirror: true,
                }],
                children: &[AmPartSpec {
                    name: "rightEyeSpike",
                    pivot: [1.0, -1.0, -1.5],
                    rot: [0.0, 0.0, 0.0],
                    boxes: &[AmBox {
                        u: 0.0,
                        v: 0.0,
                        pos: [0.0, -4.0, 0.0],
                        size: [0.0, 4.0, 2.0],
                        inflate: 0.0,
                        mirror: true,
                    }],
                    children: &[],
                }],
            },
            AmPartSpec {
                name: "creeperPivots1",
                pivot: [0.0, 0.0, 0.0],
                rot: [0.0, 0.0, 0.0],
                boxes: &[],
                children: &[
                    AmPartSpec {
                        name: "leftFrontArm1",
                        pivot: [2.0, 2.0, -4.0],
                        rot: [0.0, 0.6109, 0.0],
                        boxes: &[
                            AmBox {
                                u: 26.0,
                                v: 0.0,
                                pos: [-1.0, -1.0, -1.0],
                                size: [16.0, 2.0, 2.0],
                                inflate: 0.0,
                                mirror: false,
                            },
                            AmBox {
                                u: 35.0,
                                v: 11.0,
                                pos: [11.0, -4.0, -1.0],
                                size: [4.0, 3.0, 2.0],
                                inflate: 0.0,
                                mirror: false,
                            },
                        ],
                        children: &[],
                    },
                    AmPartSpec {
                        name: "leftFrontArm2",
                        pivot: [2.0, 2.0, -2.3],
                        rot: [0.0, 0.3054, 0.0],
                        boxes: &[
                            AmBox {
                                u: 0.0,
                                v: 26.0,
                                pos: [-1.0, -1.0, -1.0],
                                size: [16.0, 2.0, 2.0],
                                inflate: 0.0,
                                mirror: false,
                            },
                            AmBox {
                                u: 35.0,
                                v: 5.0,
                                pos: [11.0, -4.0, -1.0],
                                size: [4.0, 3.0, 2.0],
                                inflate: 0.0,
                                mirror: false,
                            },
                        ],
                        children: &[],
                    },
                ],
            },
            AmPartSpec {
                name: "creeperPivots2",
                pivot: [0.0, 0.0, 0.0],
                rot: [0.0, 0.0, 0.0],
                boxes: &[],
                children: &[
                    AmPartSpec {
                        name: "leftBackArm1",
                        pivot: [2.0, 2.0, -1.0],
                        rot: [0.0, -0.2182, 0.0],
                        boxes: &[
                            AmBox {
                                u: 0.0,
                                v: 21.0,
                                pos: [-1.0, -1.0, -1.0],
                                size: [16.0, 2.0, 2.0],
                                inflate: 0.0,
                                mirror: false,
                            },
                            AmBox {
                                u: 13.0,
                                v: 31.0,
                                pos: [11.0, -4.0, -1.0],
                                size: [4.0, 3.0, 2.0],
                                inflate: 0.0,
                                mirror: false,
                            },
                        ],
                        children: &[],
                    },
                    AmPartSpec {
                        name: "leftBackArm2",
                        pivot: [2.0, 2.0, 1.0],
                        rot: [0.0, -0.6981, 0.0],
                        boxes: &[
                            AmBox {
                                u: 0.0,
                                v: 16.0,
                                pos: [-1.0, -1.0, -1.0],
                                size: [16.0, 2.0, 2.0],
                                inflate: 0.0,
                                mirror: false,
                            },
                            AmBox {
                                u: 0.0,
                                v: 31.0,
                                pos: [11.0, -4.0, -1.0],
                                size: [4.0, 3.0, 2.0],
                                inflate: 0.0,
                                mirror: false,
                            },
                        ],
                        children: &[],
                    },
                ],
            },
            AmPartSpec {
                name: "creeperPivots3",
                pivot: [0.0, 0.0, 0.0],
                rot: [0.0, 0.0, 0.0],
                boxes: &[],
                children: &[
                    AmPartSpec {
                        name: "rightFrontArm1",
                        pivot: [-2.0, 2.0, -4.0],
                        rot: [0.0, -0.6109, 0.0],
                        boxes: &[
                            AmBox {
                                u: 26.0,
                                v: 0.0,
                                pos: [-15.0, -1.0, -1.0],
                                size: [16.0, 2.0, 2.0],
                                inflate: 0.0,
                                mirror: true,
                            },
                            AmBox {
                                u: 35.0,
                                v: 11.0,
                                pos: [-15.0, -4.0, -1.0],
                                size: [4.0, 3.0, 2.0],
                                inflate: 0.0,
                                mirror: true,
                            },
                        ],
                        children: &[],
                    },
                    AmPartSpec {
                        name: "rightFrontArm2",
                        pivot: [-2.0, 2.0, -2.3],
                        rot: [0.0, -0.3054, 0.0],
                        boxes: &[
                            AmBox {
                                u: 0.0,
                                v: 26.0,
                                pos: [-15.0, -1.0, -1.0],
                                size: [16.0, 2.0, 2.0],
                                inflate: 0.0,
                                mirror: true,
                            },
                            AmBox {
                                u: 35.0,
                                v: 5.0,
                                pos: [-15.0, -4.0, -1.0],
                                size: [4.0, 3.0, 2.0],
                                inflate: 0.0,
                                mirror: true,
                            },
                        ],
                        children: &[],
                    },
                ],
            },
            AmPartSpec {
                name: "creeperPivots4",
                pivot: [0.0, 0.0, 0.0],
                rot: [0.0, 0.0, 0.0],
                boxes: &[],
                children: &[
                    AmPartSpec {
                        name: "rightBackArm1",
                        pivot: [-2.0, 2.0, -1.0],
                        rot: [0.0, 0.2182, 0.0],
                        boxes: &[
                            AmBox {
                                u: 0.0,
                                v: 21.0,
                                pos: [-15.0, -1.0, -1.0],
                                size: [16.0, 2.0, 2.0],
                                inflate: 0.0,
                                mirror: true,
                            },
                            AmBox {
                                u: 13.0,
                                v: 31.0,
                                pos: [-15.0, -4.0, -1.0],
                                size: [4.0, 3.0, 2.0],
                                inflate: 0.0,
                                mirror: true,
                            },
                        ],
                        children: &[],
                    },
                    AmPartSpec {
                        name: "rightBackArm2",
                        pivot: [-2.0, 2.0, 1.0],
                        rot: [0.0, 0.6981, 0.0],
                        boxes: &[
                            AmBox {
                                u: 0.0,
                                v: 16.0,
                                pos: [-15.0, -1.0, -1.0],
                                size: [16.0, 2.0, 2.0],
                                inflate: 0.0,
                                mirror: true,
                            },
                            AmBox {
                                u: 0.0,
                                v: 31.0,
                                pos: [-15.0, -4.0, -1.0],
                                size: [4.0, 3.0, 2.0],
                                inflate: 0.0,
                                mirror: true,
                            },
                        ],
                        children: &[],
                    },
                ],
            },
            AmPartSpec {
                name: "mantle",
                pivot: [0.0, -1.0, 2.0],
                rot: [0.0, 0.0, 0.0],
                boxes: &[AmBox {
                    u: 0.0,
                    v: 0.0,
                    pos: [-4.0, -4.0, -2.0],
                    size: [8.0, 6.0, 9.0],
                    inflate: 0.0,
                    mirror: false,
                }],
                children: &[],
            },
        ],
    }],
}];

static MODEL_MODELMIMICUBE_TEX: [f32; 2] = [64.0, 64.0];
static MODEL_MODELMIMICUBE: &[AmPartSpec] = &[AmPartSpec {
    name: "root",
    pivot: [0.0, 24.0, 0.0],
    rot: [0.0, 0.0, 0.0],
    boxes: &[],
    children: &[
        AmPartSpec {
            name: "body",
            pivot: [0.0, 0.0, 0.0],
            rot: [0.0, 0.0, 0.0],
            boxes: &[AmBox {
                u: 0.0,
                v: 0.0,
                pos: [-8.0, -14.0, -8.0],
                size: [16.0, 14.0, 16.0],
                inflate: 0.0,
                mirror: false,
            }],
            children: &[],
        },
        AmPartSpec {
            name: "innerbody",
            pivot: [0.0, -7.0, 0.0],
            rot: [0.0, 0.0, 0.0],
            boxes: &[AmBox {
                u: 0.0,
                v: 31.0,
                pos: [-4.0, -4.0, -4.0],
                size: [8.0, 8.0, 8.0],
                inflate: 0.0,
                mirror: false,
            }],
            children: &[
                AmPartSpec {
                    name: "mouth",
                    pivot: [2.0, 4.0, -5.0],
                    rot: [0.0, 0.0, 0.0],
                    boxes: &[AmBox {
                        u: 0.0,
                        v: 12.0,
                        pos: [-2.0, -2.0, 0.0],
                        size: [2.0, 2.0, 1.0],
                        inflate: 0.0,
                        mirror: false,
                    }],
                    children: &[],
                },
                AmPartSpec {
                    name: "eye_left",
                    pivot: [3.5, -1.5, -4.0],
                    rot: [0.0, 0.0, 0.3054],
                    boxes: &[AmBox {
                        u: 0.0,
                        v: 6.0,
                        pos: [-1.5, -1.5, -1.0],
                        size: [3.0, 3.0, 2.0],
                        inflate: 0.0,
                        mirror: false,
                    }],
                    children: &[],
                },
                AmPartSpec {
                    name: "eye_right",
                    pivot: [-3.5, -0.5, -4.0],
                    rot: [0.0, 0.0, -0.3927],
                    boxes: &[AmBox {
                        u: 0.0,
                        v: 0.0,
                        pos: [-1.5, -1.5, -1.0],
                        size: [3.0, 3.0, 2.0],
                        inflate: 0.0,
                        mirror: false,
                    }],
                    children: &[],
                },
            ],
        },
    ],
}];

static MODEL_MODELMUDSKIPPER_TEX: [f32; 2] = [64.0, 64.0];
static MODEL_MODELMUDSKIPPER: &[AmPartSpec] = &[AmPartSpec {
    name: "root",
    pivot: [0.0, 24.0, 0.0],
    rot: [0.0, 0.0, 0.0],
    boxes: &[],
    children: &[AmPartSpec {
        name: "head",
        pivot: [0.0, -2.0, -5.0],
        rot: [0.0, 0.0, 0.0],
        boxes: &[AmBox {
            u: 0.0,
            v: 15.0,
            pos: [-3.5, -3.0, -4.0],
            size: [7.0, 5.0, 6.0],
            inflate: 0.0,
            mirror: false,
        }],
        children: &[
            AmPartSpec {
                name: "eyes",
                pivot: [0.0, -3.0, -1.5],
                rot: [0.0, 0.0, 0.0],
                boxes: &[AmBox {
                    u: 19.0,
                    v: 0.0,
                    pos: [-2.5, -2.0, -1.5],
                    size: [5.0, 2.0, 3.0],
                    inflate: 0.0,
                    mirror: false,
                }],
                children: &[],
            },
            AmPartSpec {
                name: "tail",
                pivot: [0.0, 0.0, 3.0],
                rot: [0.0, 0.0, 0.0],
                boxes: &[
                    AmBox {
                        u: 0.0,
                        v: 0.0,
                        pos: [-2.0, -2.0, -1.0],
                        size: [4.0, 4.0, 10.0],
                        inflate: 0.0,
                        mirror: false,
                    },
                    AmBox {
                        u: 23.0,
                        v: 9.0,
                        pos: [0.0, -4.0, 4.0],
                        size: [0.0, 2.0, 6.0],
                        inflate: 0.0,
                        mirror: false,
                    },
                ],
                children: &[
                    AmPartSpec {
                        name: "dorsalFin",
                        pivot: [0.0, -2.0, -2.0],
                        rot: [0.0, 0.0, 0.0],
                        boxes: &[AmBox {
                            u: 0.0,
                            v: 27.0,
                            pos: [0.0, -5.0, -1.0],
                            size: [0.0, 5.0, 7.0],
                            inflate: 0.0,
                            mirror: false,
                        }],
                        children: &[],
                    },
                    AmPartSpec {
                        name: "tailFin",
                        pivot: [0.0, 0.0, 9.0],
                        rot: [0.0, 0.0, 0.0],
                        boxes: &[AmBox {
                            u: 20.0,
                            v: 20.0,
                            pos: [0.0, -3.0, -1.0],
                            size: [0.0, 6.0, 7.0],
                            inflate: 0.0,
                            mirror: false,
                        }],
                        children: &[],
                    },
                    AmPartSpec {
                        name: "leftFin",
                        pivot: [2.0, 2.0, -1.0],
                        rot: [0.0, 0.0, 0.0],
                        boxes: &[AmBox {
                            u: 28.0,
                            v: 18.0,
                            pos: [0.0, 0.0, 0.0],
                            size: [3.0, 0.0, 3.0],
                            inflate: 0.0,
                            mirror: false,
                        }],
                        children: &[],
                    },
                    AmPartSpec {
                        name: "rightFin",
                        pivot: [-2.0, 2.0, -1.0],
                        rot: [0.0, 0.0, 0.0],
                        boxes: &[AmBox {
                            u: 28.0,
                            v: 18.0,
                            pos: [-3.0, 0.0, 0.0],
                            size: [3.0, 0.0, 3.0],
                            inflate: 0.0,
                            mirror: true,
                        }],
                        children: &[],
                    },
                ],
            },
        ],
    }],
}];

static MODEL_MODELMUNGUS_TEX: [f32; 2] = [64.0, 64.0];
static MODEL_MODELMUNGUS: &[AmPartSpec] = &[AmPartSpec {
    name: "root",
    pivot: [0.0, 24.0, 0.0],
    rot: [0.0, 0.0, 0.0],
    boxes: &[],
    children: &[AmPartSpec {
        name: "body",
        pivot: [0.0, -7.0, 0.0],
        rot: [0.0, 0.0, 0.0],
        boxes: &[AmBox {
            u: 0.0,
            v: 0.0,
            pos: [-6.0, -16.0, -4.0],
            size: [12.0, 16.0, 8.0],
            inflate: 0.0,
            mirror: false,
        }],
        children: &[
            AmPartSpec {
                name: "hair",
                pivot: [0.0, -16.0, 0.0],
                rot: [0.0, 0.0, 0.0],
                boxes: &[AmBox {
                    u: 33.0,
                    v: 0.0,
                    pos: [-5.0, -5.0, 0.0],
                    size: [10.0, 5.0, 0.0],
                    inflate: 0.0,
                    mirror: false,
                }],
                children: &[],
            },
            AmPartSpec {
                name: "eye",
                pivot: [0.0, -11.0, -4.1],
                rot: [0.0, 0.0, 0.0],
                boxes: &[AmBox {
                    u: 0.0,
                    v: 0.0,
                    pos: [-1.0, -1.0, 0.0],
                    size: [2.0, 2.0, 1.0],
                    inflate: 0.0,
                    mirror: false,
                }],
                children: &[],
            },
            AmPartSpec {
                name: "leg_left",
                pivot: [3.0, 0.0, 0.0],
                rot: [0.0, 0.0, 0.0],
                boxes: &[AmBox {
                    u: 0.0,
                    v: 39.0,
                    pos: [-2.0, 0.0, -3.0],
                    size: [5.0, 7.0, 6.0],
                    inflate: 0.0,
                    mirror: false,
                }],
                children: &[],
            },
            AmPartSpec {
                name: "leg_right",
                pivot: [-3.0, 0.0, 0.0],
                rot: [0.0, 0.0, 0.0],
                boxes: &[AmBox {
                    u: 0.0,
                    v: 25.0,
                    pos: [-3.0, 0.0, -3.0],
                    size: [5.0, 7.0, 6.0],
                    inflate: 0.0,
                    mirror: false,
                }],
                children: &[],
            },
            AmPartSpec {
                name: "nose",
                pivot: [0.0, -9.0, -4.0],
                rot: [0.0, 0.0, 0.0],
                boxes: &[AmBox {
                    u: 35.0,
                    v: 43.0,
                    pos: [-1.0, 0.0, -2.0],
                    size: [2.0, 5.0, 2.0],
                    inflate: 0.0,
                    mirror: false,
                }],
                children: &[],
            },
            AmPartSpec {
                name: "sack",
                pivot: [0.0, -7.0, 4.0],
                rot: [0.0, 0.0, 0.0],
                boxes: &[AmBox {
                    u: 23.0,
                    v: 25.0,
                    pos: [-4.0, -8.0, 0.0],
                    size: [8.0, 10.0, 3.0],
                    inflate: 0.0,
                    mirror: false,
                }],
                children: &[],
            },
        ],
    }],
}];

static MODEL_MODELMURMURBODY_TEX: [f32; 2] = [128.0, 128.0];
static MODEL_MODELMURMURBODY: &[AmPartSpec] = &[AmPartSpec {
    name: "root",
    pivot: [0.0, 24.0, 0.0],
    rot: [0.0, 0.0, 0.0],
    boxes: &[],
    children: &[AmPartSpec {
        name: "body",
        pivot: [0.0, -14.0, 0.0],
        rot: [0.0, 0.0, 0.0],
        boxes: &[
            AmBox {
                u: 0.0,
                v: 0.0,
                pos: [-7.0, -13.0, -5.0],
                size: [14.0, 14.0, 10.0],
                inflate: 0.0,
                mirror: false,
            },
            AmBox {
                u: 72.0,
                v: 20.0,
                pos: [-7.0, 1.0, -5.0],
                size: [14.0, 13.0, 10.0],
                inflate: 0.0,
                mirror: false,
            },
        ],
        children: &[AmPartSpec {
            name: "arms",
            pivot: [0.0, -8.5, -1.0],
            rot: [0.0, 0.0, 0.0],
            boxes: &[AmBox {
                u: 0.0,
                v: 25.0,
                pos: [-9.0, -2.5, -8.0],
                size: [18.0, 5.0, 10.0],
                inflate: 0.0,
                mirror: false,
            }],
            children: &[],
        }],
    }],
}];

static MODEL_MODELMURMURHEAD_TEX: [f32; 2] = [128.0, 128.0];
static MODEL_MODELMURMURHEAD: &[AmPartSpec] = &[AmPartSpec {
    name: "root",
    pivot: [0.0, 24.0, 0.0],
    rot: [0.0, 0.0, 0.0],
    boxes: &[],
    children: &[AmPartSpec {
        name: "head",
        pivot: [0.0, -1.0, 0.0],
        rot: [0.0, 0.0, 0.0],
        boxes: &[
            AmBox {
                u: 37.0,
                v: 41.0,
                pos: [-4.5, -8.0, -4.5],
                size: [9.0, 9.0, 9.0],
                inflate: 0.0,
                mirror: false,
            },
            AmBox {
                u: 0.0,
                v: 41.0,
                pos: [-4.5, -8.0, -4.5],
                size: [9.0, 9.0, 9.0],
                inflate: 0.2,
                mirror: false,
            },
        ],
        children: &[
            AmPartSpec {
                name: "backHair",
                pivot: [0.0, -5.0, 5.0],
                rot: [0.0, 0.0, 0.0],
                boxes: &[AmBox {
                    u: 49.0,
                    v: 0.0,
                    pos: [-5.5, -2.0, -1.5],
                    size: [11.0, 20.0, 3.0],
                    inflate: 0.0,
                    mirror: false,
                }],
                children: &[],
            },
            AmPartSpec {
                name: "leftHair",
                pivot: [4.5, -5.0, 1.0],
                rot: [0.0, 0.0, 0.0],
                boxes: &[AmBox {
                    u: 17.0,
                    v: 60.0,
                    pos: [-1.0, -2.0, -2.5],
                    size: [2.0, 16.0, 5.0],
                    inflate: 0.0,
                    mirror: false,
                }],
                children: &[],
            },
            AmPartSpec {
                name: "rightHair",
                pivot: [-4.5, -5.0, 1.0],
                rot: [0.0, 0.0, 0.0],
                boxes: &[AmBox {
                    u: 17.0,
                    v: 60.0,
                    pos: [-1.0, -2.0, -2.5],
                    size: [2.0, 16.0, 5.0],
                    inflate: 0.0,
                    mirror: true,
                }],
                children: &[],
            },
        ],
    }],
}];

static MODEL_MODELPLATYPUS_TEX: [f32; 2] = [64.0, 64.0];
static MODEL_MODELPLATYPUS: &[AmPartSpec] = &[AmPartSpec {
    name: "root",
    pivot: [0.0, 24.0, 0.0],
    rot: [0.0, 0.0, 0.0],
    boxes: &[],
    children: &[AmPartSpec {
        name: "body",
        pivot: [0.0, -2.6, -0.1],
        rot: [0.0, 0.0, 0.0],
        boxes: &[AmBox {
            u: 0.0,
            v: 2.0,
            pos: [-3.5, -3.4, -5.9],
            size: [7.0, 6.0, 11.0],
            inflate: 0.0,
            mirror: false,
        }],
        children: &[
            AmPartSpec {
                name: "head",
                pivot: [0.0, -0.4, -5.9],
                rot: [0.0, 0.0, 0.0],
                boxes: &[AmBox {
                    u: 5.0,
                    v: 51.0,
                    pos: [-3.0, -2.5, -4.0],
                    size: [6.0, 5.0, 4.0],
                    inflate: 0.0,
                    mirror: false,
                }],
                children: &[
                    AmPartSpec {
                        name: "beak",
                        pivot: [0.0, 2.0, -5.0],
                        rot: [0.0, 0.0, 0.0],
                        boxes: &[AmBox {
                            u: 28.0,
                            v: 0.0,
                            pos: [-2.0, -2.0, -3.0],
                            size: [4.0, 2.0, 4.0],
                            inflate: 0.0,
                            mirror: false,
                        }],
                        children: &[],
                    },
                    AmPartSpec {
                        name: "fedora",
                        pivot: [0.0, -2.6, -1.9],
                        rot: [0.0, 0.0, 0.0],
                        boxes: &[
                            AmBox {
                                u: 23.0,
                                v: 20.0,
                                pos: [-4.0, 0.0, -4.0],
                                size: [8.0, 0.0, 8.0],
                                inflate: 0.0,
                                mirror: false,
                            },
                            AmBox {
                                u: 29.0,
                                v: 30.0,
                                pos: [-2.0, -2.0, -2.0],
                                size: [4.0, 2.0, 4.0],
                                inflate: 0.0,
                                mirror: false,
                            },
                        ],
                        children: &[],
                    },
                ],
            },
            AmPartSpec {
                name: "arm_left",
                pivot: [3.5, 2.1, -4.9],
                rot: [0.0, 0.0, 0.0],
                boxes: &[AmBox {
                    u: 7.0,
                    v: 39.0,
                    pos: [0.0, -0.5, 0.0],
                    size: [3.0, 1.0, 3.0],
                    inflate: 0.0,
                    mirror: false,
                }],
                children: &[],
            },
            AmPartSpec {
                name: "arm_right",
                pivot: [-3.5, 2.1, -4.9],
                rot: [0.0, 0.0, 0.0],
                boxes: &[AmBox {
                    u: 7.0,
                    v: 39.0,
                    pos: [-3.0, -0.5, 0.0],
                    size: [3.0, 1.0, 3.0],
                    inflate: 0.0,
                    mirror: true,
                }],
                children: &[],
            },
            AmPartSpec {
                name: "leg_left",
                pivot: [3.5, 2.1, 2.6],
                rot: [0.0, 0.0, 0.0],
                boxes: &[AmBox {
                    u: 27.0,
                    v: 43.0,
                    pos: [0.0, -0.5, -0.5],
                    size: [3.0, 1.0, 3.0],
                    inflate: 0.0,
                    mirror: false,
                }],
                children: &[],
            },
            AmPartSpec {
                name: "leg_right",
                pivot: [-3.5, 2.1, 2.6],
                rot: [0.0, 0.0, 0.0],
                boxes: &[AmBox {
                    u: 27.0,
                    v: 43.0,
                    pos: [-3.0, -0.5, -0.5],
                    size: [3.0, 1.0, 3.0],
                    inflate: 0.0,
                    mirror: true,
                }],
                children: &[],
            },
            AmPartSpec {
                name: "tail",
                pivot: [0.0, -0.4, 5.1],
                rot: [0.0, 0.0, 0.0],
                boxes: &[AmBox {
                    u: 0.0,
                    v: 24.0,
                    pos: [-3.0, -1.0, 0.0],
                    size: [6.0, 3.0, 8.0],
                    inflate: 0.0,
                    mirror: false,
                }],
                children: &[],
            },
        ],
    }],
}];

static MODEL_MODELPOLLENBALL_TEX: [f32; 2] = [8.0, 8.0];
static MODEL_MODELPOLLENBALL: &[AmPartSpec] = &[AmPartSpec {
    name: "root",
    pivot: [0.0, 0.0, 0.0],
    rot: [0.0, 0.0, 0.0],
    boxes: &[AmBox {
        u: 0.0,
        v: 0.0,
        pos: [-1.0, -1.0, -1.0],
        size: [2.0, 2.0, 2.0],
        inflate: 0.0,
        mirror: false,
    }],
    children: &[],
}];

static MODEL_MODELRAINFROG_TEX: [f32; 2] = [64.0, 64.0];
static MODEL_MODELRAINFROG: &[AmPartSpec] = &[AmPartSpec {
    name: "root",
    pivot: [0.0, 24.0, 0.0],
    rot: [0.0, 0.0, 0.0],
    boxes: &[],
    children: &[AmPartSpec {
        name: "body",
        pivot: [0.0, -3.0, -0.5],
        rot: [0.0, 0.0, 0.0],
        boxes: &[AmBox {
            u: 0.0,
            v: 0.0,
            pos: [-3.5, -3.0, -4.5],
            size: [7.0, 5.0, 9.0],
            inflate: 0.0,
            mirror: false,
        }],
        children: &[
            AmPartSpec {
                name: "tongue",
                pivot: [0.0, -1.0, -4.5],
                rot: [0.0, 0.0, 0.0],
                boxes: &[AmBox {
                    u: 0.0,
                    v: 0.0,
                    pos: [-1.0, 0.0, -2.0],
                    size: [2.0, 0.0, 2.0],
                    inflate: 0.0,
                    mirror: false,
                }],
                children: &[],
            },
            AmPartSpec {
                name: "left_arm",
                pivot: [3.5, 0.0, -3.0],
                rot: [0.0, 0.0, 0.0],
                boxes: &[AmBox {
                    u: 0.0,
                    v: 15.0,
                    pos: [-3.0, -0.01, -2.0],
                    size: [4.0, 3.0, 4.0],
                    inflate: 0.0,
                    mirror: false,
                }],
                children: &[],
            },
            AmPartSpec {
                name: "right_arm",
                pivot: [-3.5, 0.0, -3.0],
                rot: [0.0, 0.0, 0.0],
                boxes: &[AmBox {
                    u: 0.0,
                    v: 15.0,
                    pos: [-1.0, -0.01, -2.0],
                    size: [4.0, 3.0, 4.0],
                    inflate: 0.0,
                    mirror: true,
                }],
                children: &[],
            },
            AmPartSpec {
                name: "left_leg",
                pivot: [2.5, 1.25, 2.25],
                rot: [0.0, 0.0, 0.0],
                boxes: &[
                    AmBox {
                        u: 15.0,
                        v: 21.0,
                        pos: [-0.5, -1.25, -0.25],
                        size: [2.0, 3.0, 2.0],
                        inflate: 0.0,
                        mirror: false,
                    },
                    AmBox {
                        u: 17.0,
                        v: 15.0,
                        pos: [-0.5, 1.749, -2.25],
                        size: [4.0, 0.0, 4.0],
                        inflate: 0.0,
                        mirror: false,
                    },
                ],
                children: &[],
            },
            AmPartSpec {
                name: "right_leg",
                pivot: [-2.5, 1.25, 2.25],
                rot: [0.0, 0.0, 0.0],
                boxes: &[
                    AmBox {
                        u: 15.0,
                        v: 21.0,
                        pos: [-1.5, -1.25, -0.25],
                        size: [2.0, 3.0, 2.0],
                        inflate: 0.0,
                        mirror: true,
                    },
                    AmBox {
                        u: 17.0,
                        v: 15.0,
                        pos: [-3.5, 1.749, -2.25],
                        size: [4.0, 0.0, 4.0],
                        inflate: 0.0,
                        mirror: true,
                    },
                ],
                children: &[],
            },
            AmPartSpec {
                name: "left_eye",
                pivot: [1.5, -3.0, -2.5],
                rot: [0.0, 0.0, 0.0],
                boxes: &[AmBox {
                    u: 0.0,
                    v: 23.0,
                    pos: [-1.0, -1.0, -2.0],
                    size: [2.0, 1.0, 3.0],
                    inflate: 0.0,
                    mirror: false,
                }],
                children: &[],
            },
            AmPartSpec {
                name: "right_eye",
                pivot: [-1.5, -3.0, -2.5],
                rot: [0.0, 0.0, 0.0],
                boxes: &[AmBox {
                    u: 0.0,
                    v: 23.0,
                    pos: [-1.0, -1.0, -2.0],
                    size: [2.0, 1.0, 3.0],
                    inflate: 0.0,
                    mirror: true,
                }],
                children: &[],
            },
        ],
    }],
}];

static MODEL_MODELROCKYROLLER_TEX: [f32; 2] = [128.0, 128.0];
static MODEL_MODELROCKYROLLER: &[AmPartSpec] = &[AmPartSpec {
    name: "root",
    pivot: [0.0, 24.0, 0.0],
    rot: [0.0, 0.0, 0.0],
    boxes: &[],
    children: &[AmPartSpec {
        name: "body",
        pivot: [0.0, -16.0, 0.0],
        rot: [0.0, 0.0, 0.0],
        boxes: &[
            AmBox {
                u: 0.0,
                v: 29.0,
                pos: [-9.0, -8.0, -10.0],
                size: [18.0, 16.0, 20.0],
                inflate: 0.0,
                mirror: false,
            },
            AmBox {
                u: 64.0,
                v: 85.0,
                pos: [0.0, 1.0, -13.0],
                size: [15.0, 0.0, 28.0],
                inflate: 0.0,
                mirror: false,
            },
            AmBox {
                u: 64.0,
                v: 85.0,
                pos: [-15.0, 1.0, -13.0],
                size: [15.0, 0.0, 28.0],
                inflate: 0.0,
                mirror: true,
            },
        ],
        children: &[
            AmPartSpec {
                name: "HSpikes_r1",
                pivot: [-0.5, -4.0, 1.0],
                rot: [0.0, 0.0, 0.0873],
                boxes: &[AmBox {
                    u: 0.0,
                    v: 0.0,
                    pos: [-14.5, 0.0, -14.0],
                    size: [15.0, 0.0, 28.0],
                    inflate: 0.0,
                    mirror: true,
                }],
                children: &[],
            },
            AmPartSpec {
                name: "HSpikes_r2",
                pivot: [0.5, -4.0, 1.0],
                rot: [0.0, 0.0, -0.0873],
                boxes: &[AmBox {
                    u: 0.0,
                    v: 0.0,
                    pos: [-0.5, 0.0, -14.0],
                    size: [15.0, 0.0, 28.0],
                    inflate: 0.0,
                    mirror: false,
                }],
                children: &[],
            },
            AmPartSpec {
                name: "VSpikes_r1",
                pivot: [-6.0, 4.0, 1.0],
                rot: [0.0, 0.0, -0.1745],
                boxes: &[AmBox {
                    u: 1.0,
                    v: 69.0,
                    pos: [0.0, -18.0, -14.0],
                    size: [0.0, 18.0, 28.0],
                    inflate: 0.0,
                    mirror: false,
                }],
                children: &[],
            },
            AmPartSpec {
                name: "VSpikes_r2",
                pivot: [6.0, 4.0, 1.0],
                rot: [0.0, 0.0, 0.1745],
                boxes: &[AmBox {
                    u: 1.0,
                    v: 69.0,
                    pos: [0.0, -18.0, -14.0],
                    size: [0.0, 18.0, 28.0],
                    inflate: 0.0,
                    mirror: true,
                }],
                children: &[],
            },
            AmPartSpec {
                name: "VSpikes_r3",
                pivot: [-2.0, 2.0, 1.0],
                rot: [0.0, 0.0, -0.0436],
                boxes: &[AmBox {
                    u: 49.0,
                    v: 38.0,
                    pos: [0.0, -16.0, -14.0],
                    size: [0.0, 18.0, 28.0],
                    inflate: 0.0,
                    mirror: true,
                }],
                children: &[],
            },
            AmPartSpec {
                name: "VSpikes_r4",
                pivot: [2.0, 2.0, 1.0],
                rot: [0.0, 0.0, 0.0436],
                boxes: &[AmBox {
                    u: 49.0,
                    v: 38.0,
                    pos: [0.0, -16.0, -14.0],
                    size: [0.0, 18.0, 28.0],
                    inflate: 0.0,
                    mirror: false,
                }],
                children: &[],
            },
            AmPartSpec {
                name: "tail",
                pivot: [0.0, 7.0, 10.0],
                rot: [-0.6109, 0.0, 0.0],
                boxes: &[
                    AmBox {
                        u: 59.0,
                        v: 0.0,
                        pos: [-2.0, -2.0, 0.0],
                        size: [4.0, 4.0, 12.0],
                        inflate: 0.0,
                        mirror: false,
                    },
                    AmBox {
                        u: 19.0,
                        v: 8.0,
                        pos: [0.0, -4.0, 8.0],
                        size: [0.0, 2.0, 4.0],
                        inflate: 0.0,
                        mirror: false,
                    },
                ],
                children: &[],
            },
            AmPartSpec {
                name: "head",
                pivot: [0.0, 6.0, -10.6],
                rot: [0.2618, 0.0, 0.0],
                boxes: &[
                    AmBox {
                        u: 0.0,
                        v: 0.0,
                        pos: [-3.0, -3.0, -4.0],
                        size: [6.0, 6.0, 5.0],
                        inflate: 0.0,
                        mirror: false,
                    },
                    AmBox {
                        u: 21.0,
                        v: 15.0,
                        pos: [0.0, -5.0, -4.0],
                        size: [0.0, 2.0, 3.0],
                        inflate: 0.0,
                        mirror: false,
                    },
                ],
                children: &[],
            },
            AmPartSpec {
                name: "left_arm",
                pivot: [4.0, 8.0, -7.0],
                rot: [0.0, 0.0, 0.0],
                boxes: &[
                    AmBox {
                        u: 0.0,
                        v: 29.0,
                        pos: [-1.0, 0.0, -1.0],
                        size: [3.0, 5.0, 3.0],
                        inflate: 0.0,
                        mirror: false,
                    },
                    AmBox {
                        u: 18.0,
                        v: 0.0,
                        pos: [0.0, 3.0, 2.0],
                        size: [2.0, 2.0, 2.0],
                        inflate: 0.0,
                        mirror: false,
                    },
                ],
                children: &[],
            },
            AmPartSpec {
                name: "right_arm",
                pivot: [-4.0, 8.0, -7.0],
                rot: [0.0, 0.0, 0.0],
                boxes: &[
                    AmBox {
                        u: 0.0,
                        v: 29.0,
                        pos: [-2.0, 0.0, -1.0],
                        size: [3.0, 5.0, 3.0],
                        inflate: 0.0,
                        mirror: true,
                    },
                    AmBox {
                        u: 18.0,
                        v: 0.0,
                        pos: [-2.0, 3.0, 2.0],
                        size: [2.0, 2.0, 2.0],
                        inflate: 0.0,
                        mirror: true,
                    },
                ],
                children: &[],
            },
            AmPartSpec {
                name: "left_leg",
                pivot: [6.0, 9.0, 6.0],
                rot: [0.0, 0.0, 0.0],
                boxes: &[AmBox {
                    u: 0.0,
                    v: 12.0,
                    pos: [-3.0, -1.0, -3.0],
                    size: [5.0, 8.0, 5.0],
                    inflate: 0.0,
                    mirror: false,
                }],
                children: &[],
            },
            AmPartSpec {
                name: "right_leg",
                pivot: [-6.0, 9.0, 6.0],
                rot: [0.0, 0.0, 0.0],
                boxes: &[AmBox {
                    u: 0.0,
                    v: 12.0,
                    pos: [-2.0, -1.0, -3.0],
                    size: [5.0, 8.0, 5.0],
                    inflate: 0.0,
                    mirror: true,
                }],
                children: &[],
            },
        ],
    }],
}];

static MODEL_MODELSEAGULL_TEX: [f32; 2] = [64.0, 64.0];
static MODEL_MODELSEAGULL: &[AmPartSpec] = &[AmPartSpec {
    name: "root",
    pivot: [0.0, 24.0, 0.0],
    rot: [0.0, 0.0, 0.0],
    boxes: &[],
    children: &[AmPartSpec {
        name: "body",
        pivot: [0.0, -6.6, -0.5],
        rot: [0.0, 0.0, 0.0],
        boxes: &[AmBox {
            u: 0.0,
            v: 0.0,
            pos: [-2.0, -2.5, -4.5],
            size: [4.0, 5.0, 9.0],
            inflate: 0.0,
            mirror: false,
        }],
        children: &[
            AmPartSpec {
                name: "tail",
                pivot: [0.0, -1.5, 4.5],
                rot: [-0.3927, 0.0, 0.0],
                boxes: &[AmBox {
                    u: 18.0,
                    v: 0.0,
                    pos: [-1.5, 0.0, 0.0],
                    size: [3.0, 2.0, 5.0],
                    inflate: 0.0,
                    mirror: false,
                }],
                children: &[],
            },
            AmPartSpec {
                name: "head",
                pivot: [0.0, -0.5, -4.0],
                rot: [0.0, 0.0, 0.0],
                boxes: &[AmBox {
                    u: 16.0,
                    v: 26.0,
                    pos: [-1.5, -6.0, -1.5],
                    size: [3.0, 8.0, 3.0],
                    inflate: 0.0,
                    mirror: false,
                }],
                children: &[AmPartSpec {
                    name: "beak",
                    pivot: [0.0, -4.0, -1.5],
                    rot: [0.0, 0.0, 0.0],
                    boxes: &[AmBox {
                        u: 11.0,
                        v: 15.0,
                        pos: [-1.0, -1.0, -4.0],
                        size: [2.0, 2.0, 4.0],
                        inflate: 0.0,
                        mirror: false,
                    }],
                    children: &[],
                }],
            },
            AmPartSpec {
                name: "left_wing",
                pivot: [2.0, -1.5, -2.5],
                rot: [0.0, 0.0, 0.0],
                boxes: &[AmBox {
                    u: 0.0,
                    v: 15.0,
                    pos: [0.0, -1.0, -1.0],
                    size: [1.0, 4.0, 8.0],
                    inflate: 0.0,
                    mirror: false,
                }],
                children: &[AmPartSpec {
                    name: "left_wingtip",
                    pivot: [1.5, 0.0, 8.0],
                    rot: [0.0, 0.0, 0.0],
                    boxes: &[],
                    children: &[AmPartSpec {
                        name: "left_wingtip_r1",
                        pivot: [-1.0, 1.0, -3.0],
                        rot: [0.2182, 0.0, 0.0],
                        boxes: &[AmBox {
                            u: 19.0,
                            v: 15.0,
                            pos: [0.0, -1.5, 0.0],
                            size: [0.0, 3.0, 7.0],
                            inflate: 0.0,
                            mirror: false,
                        }],
                        children: &[],
                    }],
                }],
            },
            AmPartSpec {
                name: "right_wing",
                pivot: [-2.0, -1.5, -2.5],
                rot: [0.0, 0.0, 0.0],
                boxes: &[AmBox {
                    u: 0.0,
                    v: 15.0,
                    pos: [-1.0, -1.0, -1.0],
                    size: [1.0, 4.0, 8.0],
                    inflate: 0.0,
                    mirror: true,
                }],
                children: &[AmPartSpec {
                    name: "right_wingtip",
                    pivot: [-1.5, 0.0, 8.0],
                    rot: [0.0, 0.0, 0.0],
                    boxes: &[],
                    children: &[AmPartSpec {
                        name: "right_wingtip_r1",
                        pivot: [1.0, 1.0, -3.0],
                        rot: [0.2182, 0.0, 0.0],
                        boxes: &[AmBox {
                            u: 19.0,
                            v: 15.0,
                            pos: [0.0, -1.5, 0.0],
                            size: [0.0, 3.0, 7.0],
                            inflate: 0.0,
                            mirror: true,
                        }],
                        children: &[],
                    }],
                }],
            },
            AmPartSpec {
                name: "left_leg",
                pivot: [1.0, 2.5, 2.0],
                rot: [0.0, 0.0, 0.0],
                boxes: &[AmBox {
                    u: 27.0,
                    v: 8.0,
                    pos: [-1.0, 0.0, -3.0],
                    size: [3.0, 4.0, 3.0],
                    inflate: 0.0,
                    mirror: false,
                }],
                children: &[],
            },
            AmPartSpec {
                name: "right_leg",
                pivot: [-1.0, 2.5, 2.0],
                rot: [0.0, 0.0, 0.0],
                boxes: &[AmBox {
                    u: 27.0,
                    v: 8.0,
                    pos: [-2.0, 0.0, -3.0],
                    size: [3.0, 4.0, 3.0],
                    inflate: 0.0,
                    mirror: true,
                }],
                children: &[],
            },
        ],
    }],
}];

static MODEL_MODELSEAL_TEX: [f32; 2] = [128.0, 128.0];
static MODEL_MODELSEAL: &[AmPartSpec] = &[AmPartSpec {
    name: "root",
    pivot: [0.0, 24.0, 0.0],
    rot: [0.0, 0.0, 0.0],
    boxes: &[],
    children: &[AmPartSpec {
        name: "body",
        pivot: [0.0, -3.0, 0.0],
        rot: [0.0, 0.0, 0.0],
        boxes: &[AmBox {
            u: 0.0,
            v: 0.0,
            pos: [-6.5, -6.0, -9.0],
            size: [13.0, 9.0, 18.0],
            inflate: 0.0,
            mirror: false,
        }],
        children: &[
            AmPartSpec {
                name: "tail",
                pivot: [0.0, 1.0, 9.0],
                rot: [0.0, 0.0, 0.0],
                boxes: &[AmBox {
                    u: 0.0,
                    v: 28.0,
                    pos: [-4.0, -4.0, 0.0],
                    size: [8.0, 6.0, 14.0],
                    inflate: 0.0,
                    mirror: false,
                }],
                children: &[
                    AmPartSpec {
                        name: "leftLeg",
                        pivot: [2.0, -0.2, 13.4],
                        rot: [0.0, 0.3491, 0.0],
                        boxes: &[AmBox {
                            u: 45.0,
                            v: 0.0,
                            pos: [-1.0, -2.0, 0.0],
                            size: [2.0, 4.0, 8.0],
                            inflate: 0.0,
                            mirror: false,
                        }],
                        children: &[],
                    },
                    AmPartSpec {
                        name: "rightLeg",
                        pivot: [-2.0, -0.2, 13.4],
                        rot: [0.0, -0.3491, 0.0],
                        boxes: &[AmBox {
                            u: 45.0,
                            v: 0.0,
                            pos: [-1.0, -2.0, 0.0],
                            size: [2.0, 4.0, 8.0],
                            inflate: 0.0,
                            mirror: true,
                        }],
                        children: &[],
                    },
                ],
            },
            AmPartSpec {
                name: "leftArm",
                pivot: [7.5, 2.5, -4.0],
                rot: [0.0, 0.0, 0.0],
                boxes: &[
                    AmBox {
                        u: 31.0,
                        v: 28.0,
                        pos: [-1.0, -0.5, -2.0],
                        size: [8.0, 1.0, 5.0],
                        inflate: 0.0,
                        mirror: false,
                    },
                    AmBox {
                        u: 0.0,
                        v: 7.0,
                        pos: [7.0, 0.5, -2.0],
                        size: [0.0, 2.0, 5.0],
                        inflate: 0.0,
                        mirror: false,
                    },
                ],
                children: &[],
            },
            AmPartSpec {
                name: "rightArm",
                pivot: [-7.5, 2.5, -4.0],
                rot: [0.0, 0.0, 0.0],
                boxes: &[
                    AmBox {
                        u: 31.0,
                        v: 28.0,
                        pos: [-7.0, -0.5, -2.0],
                        size: [8.0, 1.0, 5.0],
                        inflate: 0.0,
                        mirror: true,
                    },
                    AmBox {
                        u: 0.0,
                        v: 7.0,
                        pos: [-7.0, 0.5, -2.0],
                        size: [0.0, 2.0, 5.0],
                        inflate: 0.0,
                        mirror: true,
                    },
                ],
                children: &[],
            },
            AmPartSpec {
                name: "head",
                pivot: [0.0, -1.0, -5.0],
                rot: [0.0, 0.0, 0.0],
                boxes: &[
                    AmBox {
                        u: 35.0,
                        v: 39.0,
                        pos: [-3.5, -3.0, -9.0],
                        size: [7.0, 6.0, 10.0],
                        inflate: 0.0,
                        mirror: false,
                    },
                    AmBox {
                        u: 0.0,
                        v: 0.0,
                        pos: [-2.5, 0.0, -12.0],
                        size: [5.0, 3.0, 3.0],
                        inflate: 0.0,
                        mirror: false,
                    },
                ],
                children: &[
                    AmPartSpec {
                        name: "leftWhisker",
                        pivot: [2.5, 2.0, -11.0],
                        rot: [0.0, -0.2182, 0.0],
                        boxes: &[AmBox {
                            u: 0.0,
                            v: 7.0,
                            pos: [0.0, -2.0, 0.0],
                            size: [2.0, 3.0, 0.0],
                            inflate: 0.0,
                            mirror: false,
                        }],
                        children: &[],
                    },
                    AmPartSpec {
                        name: "rightWhisker",
                        pivot: [-2.5, 2.0, -11.0],
                        rot: [0.0, 0.2182, 0.0],
                        boxes: &[AmBox {
                            u: 0.0,
                            v: 7.0,
                            pos: [-2.0, -2.0, 0.0],
                            size: [2.0, 3.0, 0.0],
                            inflate: 0.0,
                            mirror: true,
                        }],
                        children: &[],
                    },
                ],
            },
        ],
    }],
}];

static MODEL_MODELSKREECHER_TEX: [f32; 2] = [64.0, 64.0];
static MODEL_MODELSKREECHER: &[AmPartSpec] = &[AmPartSpec {
    name: "root",
    pivot: [0.0, 24.0, 0.0],
    rot: [0.0, 0.0, 0.0],
    boxes: &[],
    children: &[AmPartSpec {
        name: "body",
        pivot: [0.0, -14.0, 0.0],
        rot: [-0.3927, 0.0, 0.0],
        boxes: &[AmBox {
            u: 0.0,
            v: 26.0,
            pos: [-3.0, -5.0, -1.5],
            size: [6.0, 6.0, 3.0],
            inflate: 0.0,
            mirror: false,
        }],
        children: &[
            AmPartSpec {
                name: "head",
                pivot: [0.0, -5.0, -1.0],
                rot: [0.5236, 0.0, 0.0],
                boxes: &[AmBox {
                    u: 0.0,
                    v: 13.0,
                    pos: [-5.0, -7.0, -4.2],
                    size: [10.0, 7.0, 5.0],
                    inflate: -0.1,
                    mirror: false,
                }],
                children: &[AmPartSpec {
                    name: "upperJaw",
                    pivot: [0.0, -7.0, 0.8],
                    rot: [0.0, 0.0, 0.0],
                    boxes: &[AmBox {
                        u: 0.0,
                        v: 0.0,
                        pos: [-6.0, 0.0, -4.8],
                        size: [12.0, 7.0, 5.0],
                        inflate: 0.0,
                        mirror: false,
                    }],
                    children: &[
                        AmPartSpec {
                            name: "leftEye",
                            pivot: [3.0, 1.6, -3.8],
                            rot: [0.0, 0.0, 0.0],
                            boxes: &[AmBox {
                                u: 34.0,
                                v: 16.0,
                                pos: [-2.0, -2.0, -3.0],
                                size: [4.0, 4.0, 4.0],
                                inflate: 0.0,
                                mirror: false,
                            }],
                            children: &[],
                        },
                        AmPartSpec {
                            name: "rightEye",
                            pivot: [-3.0, 1.6, -3.8],
                            rot: [0.0, 0.0, 0.0],
                            boxes: &[AmBox {
                                u: 34.0,
                                v: 16.0,
                                pos: [-2.0, -2.0, -3.0],
                                size: [4.0, 4.0, 4.0],
                                inflate: 0.0,
                                mirror: true,
                            }],
                            children: &[],
                        },
                    ],
                }],
            },
            AmPartSpec {
                name: "leftLeg",
                pivot: [2.0, 2.0, 0.0],
                rot: [0.0, -0.3054, 0.0],
                boxes: &[AmBox {
                    u: 27.0,
                    v: 25.0,
                    pos: [0.0, -1.0, -5.0],
                    size: [0.0, 6.0, 7.0],
                    inflate: 0.0,
                    mirror: false,
                }],
                children: &[AmPartSpec {
                    name: "leftFoot",
                    pivot: [0.0, 2.0, -4.0],
                    rot: [0.0, 0.0, 0.0],
                    boxes: &[AmBox {
                        u: 1.0,
                        v: 48.0,
                        pos: [-1.0, 0.0, -4.0],
                        size: [1.0, 6.0, 6.0],
                        inflate: 0.0,
                        mirror: false,
                    }],
                    children: &[],
                }],
            },
            AmPartSpec {
                name: "rightLeg",
                pivot: [-2.0, 2.0, 0.0],
                rot: [0.0, 0.3054, 0.0],
                boxes: &[AmBox {
                    u: 27.0,
                    v: 25.0,
                    pos: [0.0, -1.0, -5.0],
                    size: [0.0, 6.0, 7.0],
                    inflate: 0.0,
                    mirror: true,
                }],
                children: &[AmPartSpec {
                    name: "rightFoot",
                    pivot: [0.0, 2.0, -4.0],
                    rot: [0.0, 0.0, 0.0],
                    boxes: &[AmBox {
                        u: 1.0,
                        v: 48.0,
                        pos: [0.0, 0.0, -4.0],
                        size: [1.0, 6.0, 6.0],
                        inflate: 0.0,
                        mirror: true,
                    }],
                    children: &[],
                }],
            },
            AmPartSpec {
                name: "leftArmPivot",
                pivot: [4.0, -3.0, 0.0],
                rot: [0.0, 0.0, 0.0],
                boxes: &[],
                children: &[AmPartSpec {
                    name: "leftArm",
                    pivot: [0.0, 0.0, 0.0],
                    rot: [1.5708, -1.1781, -1.5708],
                    boxes: &[AmBox {
                        u: 17.0,
                        v: 34.0,
                        pos: [-1.0, -1.0, -1.0],
                        size: [2.0, 16.0, 2.0],
                        inflate: 0.0,
                        mirror: false,
                    }],
                    children: &[AmPartSpec {
                        name: "leftHand",
                        pivot: [0.0, 15.0, 0.0],
                        rot: [0.0, 0.0, 0.0],
                        boxes: &[AmBox {
                            u: 31.0,
                            v: 9.0,
                            pos: [-4.0, -0.1, -2.0],
                            size: [8.0, 3.0, 4.0],
                            inflate: 0.0,
                            mirror: false,
                        }],
                        children: &[],
                    }],
                }],
            },
            AmPartSpec {
                name: "rightArmPivot",
                pivot: [-4.0, -3.0, 0.0],
                rot: [0.0, 0.0, 0.0],
                boxes: &[],
                children: &[AmPartSpec {
                    name: "rightArm",
                    pivot: [0.0, 0.0, 0.0],
                    rot: [1.5708, 1.1781, 1.5708],
                    boxes: &[AmBox {
                        u: 17.0,
                        v: 34.0,
                        pos: [-1.0, -1.0, -1.0],
                        size: [2.0, 16.0, 2.0],
                        inflate: 0.0,
                        mirror: true,
                    }],
                    children: &[AmPartSpec {
                        name: "rightHand",
                        pivot: [0.0, 15.0, 0.0],
                        rot: [0.0, 0.0, 0.0],
                        boxes: &[AmBox {
                            u: 31.0,
                            v: 9.0,
                            pos: [-4.0, -0.1, -2.0],
                            size: [8.0, 3.0, 4.0],
                            inflate: 0.0,
                            mirror: true,
                        }],
                        children: &[],
                    }],
                }],
            },
        ],
    }],
}];

static MODEL_MODELSKUNK_TEX: [f32; 2] = [64.0, 64.0];
static MODEL_MODELSKUNK: &[AmPartSpec] = &[AmPartSpec {
    name: "root",
    pivot: [0.0, 24.0, 0.0],
    rot: [0.0, 0.0, 0.0],
    boxes: &[],
    children: &[AmPartSpec {
        name: "body",
        pivot: [0.0, -3.0, 0.0],
        rot: [0.0, 0.0, 0.0],
        boxes: &[AmBox {
            u: 0.0,
            v: 0.0,
            pos: [-3.5, -4.0, -4.5],
            size: [7.0, 6.0, 9.0],
            inflate: 0.0,
            mirror: false,
        }],
        children: &[
            AmPartSpec {
                name: "leftLeg",
                pivot: [4.0, 2.0, 4.0],
                rot: [0.0, -0.7418, 0.0],
                boxes: &[AmBox {
                    u: 0.0,
                    v: 33.0,
                    pos: [-1.0, -1.0, -3.0],
                    size: [2.0, 2.0, 4.0],
                    inflate: 0.0,
                    mirror: false,
                }],
                children: &[],
            },
            AmPartSpec {
                name: "rightLeg",
                pivot: [-4.0, 2.0, 4.0],
                rot: [0.0, 0.7418, 0.0],
                boxes: &[AmBox {
                    u: 0.0,
                    v: 33.0,
                    pos: [-1.0, -1.0, -3.0],
                    size: [2.0, 2.0, 4.0],
                    inflate: 0.0,
                    mirror: true,
                }],
                children: &[],
            },
            AmPartSpec {
                name: "leftArm",
                pivot: [3.5, 2.0, -3.0],
                rot: [0.0, -0.5672, 0.0],
                boxes: &[AmBox {
                    u: 32.0,
                    v: 31.0,
                    pos: [-1.0, -1.0, -3.0],
                    size: [2.0, 2.0, 4.0],
                    inflate: 0.0,
                    mirror: false,
                }],
                children: &[],
            },
            AmPartSpec {
                name: "rightArm",
                pivot: [-3.5, 2.0, -3.0],
                rot: [0.0, 0.5672, 0.0],
                boxes: &[AmBox {
                    u: 32.0,
                    v: 31.0,
                    pos: [-1.0, -1.0, -3.0],
                    size: [2.0, 2.0, 4.0],
                    inflate: 0.0,
                    mirror: true,
                }],
                children: &[],
            },
            AmPartSpec {
                name: "tail",
                pivot: [0.0, -1.0, 4.5],
                rot: [0.0, 0.0, 0.0],
                boxes: &[
                    AmBox {
                        u: 0.0,
                        v: 16.0,
                        pos: [-3.0, -10.0, 0.0],
                        size: [6.0, 12.0, 4.0],
                        inflate: 0.0,
                        mirror: false,
                    },
                    AmBox {
                        u: 21.0,
                        v: 16.0,
                        pos: [-3.0, -10.0, 4.0],
                        size: [6.0, 7.0, 5.0],
                        inflate: 0.0,
                        mirror: false,
                    },
                ],
                children: &[],
            },
            AmPartSpec {
                name: "head",
                pivot: [0.0, 0.0, -5.5],
                rot: [0.0, 0.0, 0.0],
                boxes: &[
                    AmBox {
                        u: 24.0,
                        v: 0.0,
                        pos: [-3.0, -2.0, -3.0],
                        size: [6.0, 4.0, 4.0],
                        inflate: 0.0,
                        mirror: false,
                    },
                    AmBox {
                        u: 21.0,
                        v: 29.0,
                        pos: [-2.0, 0.0, -6.0],
                        size: [4.0, 2.0, 3.0],
                        inflate: 0.0,
                        mirror: false,
                    },
                ],
                children: &[],
            },
        ],
    }],
}];

static MODEL_MODELSOULVULTURE_TEX: [f32; 2] = [128.0, 128.0];
static MODEL_MODELSOULVULTURE: &[AmPartSpec] = &[AmPartSpec {
    name: "root",
    pivot: [0.0, 24.0, 0.0],
    rot: [0.0, 0.0, 0.0],
    boxes: &[],
    children: &[AmPartSpec {
        name: "body",
        pivot: [0.0, -5.0, 4.0],
        rot: [-0.3054, 0.0, 0.0],
        boxes: &[
            AmBox {
                u: 0.0,
                v: 15.0,
                pos: [-3.0, -6.0, -9.0],
                size: [6.0, 6.0, 10.0],
                inflate: 0.0,
                mirror: false,
            },
            AmBox {
                u: 26.0,
                v: 25.0,
                pos: [-3.5, -6.5, -9.2],
                size: [7.0, 6.0, 7.0],
                inflate: 0.0,
                mirror: false,
            },
        ],
        children: &[
            AmPartSpec {
                name: "leftWing",
                pivot: [3.0, -2.0, -7.0],
                rot: [1.1345, -1.3265, 0.3491],
                boxes: &[
                    AmBox {
                        u: 36.0,
                        v: 15.0,
                        pos: [-1.0, -1.0, -1.0],
                        size: [7.0, 2.0, 2.0],
                        inflate: 0.0,
                        mirror: false,
                    },
                    AmBox {
                        u: 0.0,
                        v: 0.0,
                        pos: [-1.0, 0.0, 0.0],
                        size: [24.0, 0.0, 14.0],
                        inflate: 0.0,
                        mirror: false,
                    },
                ],
                children: &[],
            },
            AmPartSpec {
                name: "rightWing",
                pivot: [-3.0, -2.0, -7.0],
                rot: [1.1345, 1.3265, -0.3491],
                boxes: &[
                    AmBox {
                        u: 36.0,
                        v: 15.0,
                        pos: [-6.0, -1.0, -1.0],
                        size: [7.0, 2.0, 2.0],
                        inflate: 0.0,
                        mirror: true,
                    },
                    AmBox {
                        u: 0.0,
                        v: 0.0,
                        pos: [-23.0, 0.0, 0.0],
                        size: [24.0, 0.0, 14.0],
                        inflate: 0.0,
                        mirror: true,
                    },
                ],
                children: &[],
            },
            AmPartSpec {
                name: "heart",
                pivot: [0.0, 0.0, -6.0],
                rot: [0.0, 0.0, 0.0],
                boxes: &[AmBox {
                    u: 0.0,
                    v: 15.0,
                    pos: [-1.0, -2.0, -1.0],
                    size: [2.0, 2.0, 2.0],
                    inflate: 0.0,
                    mirror: false,
                }],
                children: &[],
            },
            AmPartSpec {
                name: "leftLeg",
                pivot: [3.0, 0.0, 0.0],
                rot: [0.7418, 0.0, 0.0],
                boxes: &[AmBox {
                    u: 0.0,
                    v: 6.0,
                    pos: [-1.0, -1.0, -4.0],
                    size: [1.0, 4.0, 4.0],
                    inflate: 0.0,
                    mirror: false,
                }],
                children: &[AmPartSpec {
                    name: "leftFoot",
                    pivot: [0.0, 3.0, -4.0],
                    rot: [-0.4363, 0.0, 0.0],
                    boxes: &[AmBox {
                        u: 0.0,
                        v: 0.0,
                        pos: [-2.0, 0.0, -2.0],
                        size: [3.0, 2.0, 3.0],
                        inflate: 0.0,
                        mirror: false,
                    }],
                    children: &[],
                }],
            },
            AmPartSpec {
                name: "rightLeg",
                pivot: [-3.0, 0.0, 0.0],
                rot: [0.7418, 0.0, 0.0],
                boxes: &[AmBox {
                    u: 0.0,
                    v: 6.0,
                    pos: [0.0, -1.0, -4.0],
                    size: [1.0, 4.0, 4.0],
                    inflate: 0.0,
                    mirror: true,
                }],
                children: &[AmPartSpec {
                    name: "rightFoot",
                    pivot: [0.0, 3.0, -4.0],
                    rot: [-0.4363, 0.0, 0.0],
                    boxes: &[AmBox {
                        u: 0.0,
                        v: 0.0,
                        pos: [-1.0, 0.0, -2.0],
                        size: [3.0, 2.0, 3.0],
                        inflate: 0.0,
                        mirror: true,
                    }],
                    children: &[],
                }],
            },
            AmPartSpec {
                name: "neck",
                pivot: [0.0, -2.5, -10.0],
                rot: [0.48, 0.0, 0.0],
                boxes: &[AmBox {
                    u: 17.0,
                    v: 39.0,
                    pos: [-1.5, -1.5, -7.0],
                    size: [3.0, 3.0, 8.0],
                    inflate: 0.0,
                    mirror: false,
                }],
                children: &[AmPartSpec {
                    name: "head",
                    pivot: [0.0, -2.5, -6.0],
                    rot: [-0.1745, 0.0, 0.0],
                    boxes: &[
                        AmBox {
                            u: 0.0,
                            v: 32.0,
                            pos: [-2.5, -3.0, -5.0],
                            size: [5.0, 4.0, 7.0],
                            inflate: 0.0,
                            mirror: false,
                        },
                        AmBox {
                            u: 23.0,
                            v: 15.0,
                            pos: [-1.5, -2.0, -11.0],
                            size: [3.0, 3.0, 6.0],
                            inflate: 0.0,
                            mirror: false,
                        },
                        AmBox {
                            u: 32.0,
                            v: 39.0,
                            pos: [-1.5, 1.0, -11.0],
                            size: [3.0, 1.0, 2.0],
                            inflate: 0.0,
                            mirror: false,
                        },
                    ],
                    children: &[],
                }],
            },
        ],
    }],
}];

static MODEL_MODELSPECTRE_TEX: [f32; 2] = [256.0, 256.0];
static MODEL_MODELSPECTRE: &[AmPartSpec] = &[AmPartSpec {
    name: "root",
    pivot: [0.0, 24.0, 0.0],
    rot: [0.0, 0.0, 0.0],
    boxes: &[],
    children: &[AmPartSpec {
        name: "body",
        pivot: [0.0, -0.5, 0.0],
        rot: [0.0, -0.7854, 0.0],
        boxes: &[AmBox {
            u: 43.0,
            v: 0.0,
            pos: [-12.0, -5.5, -12.0],
            size: [24.0, 6.0, 24.0],
            inflate: 0.0,
            mirror: false,
        }],
        children: &[
            AmPartSpec {
                name: "spine",
                pivot: [0.0, -5.5, 0.0],
                rot: [0.0, 0.7854, 0.0],
                boxes: &[AmBox {
                    u: 0.0,
                    v: 0.0,
                    pos: [0.0, -3.0, -14.0],
                    size: [0.0, 8.0, 42.0],
                    inflate: 0.0,
                    mirror: false,
                }],
                children: &[AmPartSpec {
                    name: "tail",
                    pivot: [0.0, 1.0, 28.0],
                    rot: [0.0, 0.0, 0.0],
                    boxes: &[AmBox {
                        u: 76.0,
                        v: 31.0,
                        pos: [0.0, -6.0, 0.0],
                        size: [0.0, 11.0, 27.0],
                        inflate: 0.0,
                        mirror: false,
                    }],
                    children: &[],
                }],
            },
            AmPartSpec {
                name: "wing_left_p",
                pivot: [12.0, -2.5, -12.0],
                rot: [0.0, 0.0, 0.0],
                boxes: &[],
                children: &[AmPartSpec {
                    name: "wing_left",
                    pivot: [0.0, 0.0, 0.0],
                    rot: [0.0, 0.0, 0.0],
                    boxes: &[AmBox {
                        u: 76.0,
                        v: 76.0,
                        pos: [0.0, -1.5, 0.0],
                        size: [26.0, 3.0, 23.0],
                        inflate: 0.0,
                        mirror: false,
                    }],
                    children: &[],
                }],
            },
            AmPartSpec {
                name: "wing_right_p",
                pivot: [-12.0, -2.5, 12.0],
                rot: [0.0, 1.5708, 0.0],
                boxes: &[],
                children: &[AmPartSpec {
                    name: "wing_right",
                    pivot: [0.0, 0.0, 0.0],
                    rot: [0.0, 0.0, 0.0],
                    boxes: &[AmBox {
                        u: 0.0,
                        v: 51.0,
                        pos: [-26.0, -1.5, 0.0],
                        size: [26.0, 3.0, 23.0],
                        inflate: 0.0,
                        mirror: false,
                    }],
                    children: &[],
                }],
            },
        ],
    }],
}];

static MODEL_MODELSQUIDGRAPPLE_TEX: [f32; 2] = [128.0, 128.0];
static MODEL_MODELSQUIDGRAPPLE: &[AmPartSpec] = &[AmPartSpec {
    name: "root",
    pivot: [0.0, 24.0, 0.0],
    rot: [0.0, 0.0, 0.0],
    boxes: &[],
    children: &[AmPartSpec {
        name: "tentacle",
        pivot: [0.0, -1.7, 0.0],
        rot: [-1.5708, 0.0, 0.0],
        boxes: &[AmBox {
            u: 54.0,
            v: 60.0,
            pos: [-3.0, -7.0, -1.3],
            size: [6.0, 14.0, 3.0],
            inflate: 0.0,
            mirror: false,
        }],
        children: &[],
    }],
}];

static MODEL_MODELSTRADDLEBOARD_TEX: [f32; 2] = [128.0, 128.0];
static MODEL_MODELSTRADDLEBOARD: &[AmPartSpec] = &[AmPartSpec {
    name: "root",
    pivot: [0.0, 24.0, 0.0],
    rot: [0.0, 0.0, 0.0],
    boxes: &[],
    children: &[AmPartSpec {
        name: "body",
        pivot: [0.0, 0.0, 0.0],
        rot: [0.0, 0.0, 0.0],
        boxes: &[AmBox {
            u: 0.0,
            v: 0.0,
            pos: [-6.0, -2.0, -10.0],
            size: [12.0, 2.0, 26.0],
            inflate: 0.0,
            mirror: false,
        }],
        children: &[
            AmPartSpec {
                name: "hair_left",
                pivot: [6.0, -2.0, 0.0],
                rot: [0.0, 0.0, 0.8727],
                boxes: &[AmBox {
                    u: 0.0,
                    v: 29.0,
                    pos: [0.0, -10.0, -2.0],
                    size: [0.0, 10.0, 24.0],
                    inflate: 0.0,
                    mirror: false,
                }],
                children: &[],
            },
            AmPartSpec {
                name: "hair_right",
                pivot: [-6.0, -2.0, 0.0],
                rot: [0.0, 0.0, -0.8727],
                boxes: &[AmBox {
                    u: 0.0,
                    v: 29.0,
                    pos: [0.0, -10.0, -2.0],
                    size: [0.0, 10.0, 24.0],
                    inflate: 0.0,
                    mirror: true,
                }],
                children: &[],
            },
            AmPartSpec {
                name: "spikes",
                pivot: [0.0, -1.5, 13.5],
                rot: [0.0, 0.0, 0.0],
                boxes: &[AmBox {
                    u: 25.0,
                    v: 29.0,
                    pos: [-4.0, -5.5, -3.5],
                    size: [8.0, 11.0, 7.0],
                    inflate: 0.0,
                    mirror: false,
                }],
                children: &[],
            },
            AmPartSpec {
                name: "front",
                pivot: [0.0, 0.0, -10.0],
                rot: [-0.1309, 0.0, 0.0],
                boxes: &[AmBox {
                    u: 48.0,
                    v: 40.0,
                    pos: [-5.0, -2.0, -8.0],
                    size: [10.0, 2.0, 8.0],
                    inflate: 0.0,
                    mirror: false,
                }],
                children: &[AmPartSpec {
                    name: "spikes_front",
                    pivot: [0.0, -4.0, -3.5],
                    rot: [0.0, 0.0, 0.0],
                    boxes: &[AmBox {
                        u: 0.0,
                        v: 0.0,
                        pos: [-2.0, -2.0, -2.5],
                        size: [4.0, 4.0, 5.0],
                        inflate: 0.0,
                        mirror: false,
                    }],
                    children: &[],
                }],
            },
        ],
    }],
}];

static MODEL_MODELSTRADPOLE_TEX: [f32; 2] = [64.0, 64.0];
static MODEL_MODELSTRADPOLE: &[AmPartSpec] = &[AmPartSpec {
    name: "root",
    pivot: [0.0, 24.0, 0.0],
    rot: [0.0, 0.0, 0.0],
    boxes: &[],
    children: &[AmPartSpec {
        name: "body",
        pivot: [0.0, -4.0, 0.0],
        rot: [0.0, 0.0, 0.0],
        boxes: &[AmBox {
            u: 0.0,
            v: 0.0,
            pos: [-4.0, -4.0, -4.0],
            size: [8.0, 8.0, 8.0],
            inflate: 0.0,
            mirror: false,
        }],
        children: &[
            AmPartSpec {
                name: "hair_left",
                pivot: [4.0, -4.0, 0.0],
                rot: [0.0, 0.0, 1.1345],
                boxes: &[AmBox {
                    u: 0.0,
                    v: 17.0,
                    pos: [0.0, 0.0, -3.0],
                    size: [9.0, 0.0, 8.0],
                    inflate: 0.0,
                    mirror: false,
                }],
                children: &[],
            },
            AmPartSpec {
                name: "hair_right",
                pivot: [-4.0, -4.0, 0.0],
                rot: [0.0, 0.0, -1.1345],
                boxes: &[AmBox {
                    u: 0.0,
                    v: 17.0,
                    pos: [-9.0, 0.0, -3.0],
                    size: [9.0, 0.0, 8.0],
                    inflate: 0.0,
                    mirror: true,
                }],
                children: &[],
            },
            AmPartSpec {
                name: "tail",
                pivot: [0.0, 0.0, 4.0],
                rot: [0.0, 0.0, 0.0],
                boxes: &[AmBox {
                    u: 24.0,
                    v: 24.0,
                    pos: [0.0, -4.0, 0.0],
                    size: [0.0, 8.0, 14.0],
                    inflate: 0.0,
                    mirror: false,
                }],
                children: &[],
            },
        ],
    }],
}];

static MODEL_MODELSUGARGLIDER_TEX: [f32; 2] = [64.0, 64.0];
static MODEL_MODELSUGARGLIDER: &[AmPartSpec] = &[AmPartSpec {
    name: "root",
    pivot: [0.0, 24.0, 0.0],
    rot: [0.0, 0.0, 0.0],
    boxes: &[],
    children: &[AmPartSpec {
        name: "body",
        pivot: [0.0, -2.0, -1.0],
        rot: [0.0, 0.0, 0.0],
        boxes: &[AmBox {
            u: 0.0,
            v: 0.0,
            pos: [-2.0, -1.0, -3.0],
            size: [4.0, 3.0, 7.0],
            inflate: 0.0,
            mirror: false,
        }],
        children: &[
            AmPartSpec {
                name: "leftArm",
                pivot: [1.0, 1.0, -3.0],
                rot: [0.0, 0.0, 0.2094],
                boxes: &[AmBox {
                    u: 12.0,
                    v: 11.0,
                    pos: [-1.0, 0.0, -2.0],
                    size: [6.0, 0.0, 6.0],
                    inflate: 0.0,
                    mirror: false,
                }],
                children: &[],
            },
            AmPartSpec {
                name: "rightArm",
                pivot: [-1.0, 1.0, -3.0],
                rot: [0.0, 0.0, -0.2094],
                boxes: &[AmBox {
                    u: 12.0,
                    v: 11.0,
                    pos: [-5.0, 0.0, -2.0],
                    size: [6.0, 0.0, 6.0],
                    inflate: 0.0,
                    mirror: true,
                }],
                children: &[],
            },
            AmPartSpec {
                name: "leftLeg",
                pivot: [1.0, 1.0, 3.0],
                rot: [0.0, 0.0, 0.2094],
                boxes: &[AmBox {
                    u: 15.0,
                    v: 0.0,
                    pos: [-1.0, 0.0, -2.0],
                    size: [6.0, 0.0, 5.0],
                    inflate: 0.0,
                    mirror: false,
                }],
                children: &[],
            },
            AmPartSpec {
                name: "rightLeg",
                pivot: [-1.0, 1.0, 3.0],
                rot: [0.0, 0.0, -0.2094],
                boxes: &[AmBox {
                    u: 15.0,
                    v: 0.0,
                    pos: [-5.0, 0.0, -2.0],
                    size: [6.0, 0.0, 5.0],
                    inflate: 0.0,
                    mirror: true,
                }],
                children: &[],
            },
            AmPartSpec {
                name: "tail",
                pivot: [0.0, 0.0, 4.0],
                rot: [0.0, 0.0, 0.0],
                boxes: &[AmBox {
                    u: 0.0,
                    v: 11.0,
                    pos: [-1.0, -1.0, 0.0],
                    size: [2.0, 2.0, 8.0],
                    inflate: 0.0,
                    mirror: false,
                }],
                children: &[],
            },
            AmPartSpec {
                name: "head",
                pivot: [0.0, 0.0, -3.0],
                rot: [0.0, 0.0, 0.0],
                boxes: &[
                    AmBox {
                        u: 17.0,
                        v: 18.0,
                        pos: [-2.5, -2.0, -4.0],
                        size: [5.0, 4.0, 4.0],
                        inflate: 0.0,
                        mirror: false,
                    },
                    AmBox {
                        u: 0.0,
                        v: 22.0,
                        pos: [-1.5, 0.0, -5.0],
                        size: [3.0, 2.0, 1.0],
                        inflate: 0.0,
                        mirror: false,
                    },
                ],
                children: &[
                    AmPartSpec {
                        name: "leftEar",
                        pivot: [2.2, -1.6, -2.9],
                        rot: [0.0, -0.6109, 0.0],
                        boxes: &[AmBox {
                            u: 0.0,
                            v: 0.0,
                            pos: [0.0, -2.0, 0.0],
                            size: [2.0, 2.0, 1.0],
                            inflate: 0.0,
                            mirror: false,
                        }],
                        children: &[],
                    },
                    AmPartSpec {
                        name: "rightEar",
                        pivot: [-2.2, -1.6, -2.9],
                        rot: [0.0, 0.6109, 0.0],
                        boxes: &[AmBox {
                            u: 0.0,
                            v: 0.0,
                            pos: [-2.0, -2.0, 0.0],
                            size: [2.0, 2.0, 1.0],
                            inflate: 0.0,
                            mirror: true,
                        }],
                        children: &[],
                    },
                ],
            },
        ],
    }],
}];

static MODEL_MODELSUNBIRD_TEX: [f32; 2] = [256.0, 256.0];
static MODEL_MODELSUNBIRD: &[AmPartSpec] = &[AmPartSpec {
    name: "root",
    pivot: [0.0, 24.0, 0.0],
    rot: [0.0, 0.0, 0.0],
    boxes: &[],
    children: &[AmPartSpec {
        name: "body",
        pivot: [0.0, -13.0, 0.0],
        rot: [0.0, 0.0, 0.0],
        boxes: &[AmBox {
            u: 106.0,
            v: 38.0,
            pos: [-7.0, -5.0, -11.0],
            size: [14.0, 12.0, 23.0],
            inflate: 0.0,
            mirror: false,
        }],
        children: &[
            AmPartSpec {
                name: "neck",
                pivot: [0.0, -1.0, -12.0],
                rot: [0.0, 0.0, 0.0],
                boxes: &[AmBox {
                    u: 0.0,
                    v: 38.0,
                    pos: [-3.0, -3.0, -12.0],
                    size: [6.0, 6.0, 13.0],
                    inflate: 0.0,
                    mirror: false,
                }],
                children: &[AmPartSpec {
                    name: "head",
                    pivot: [0.0, 1.0, -13.0],
                    rot: [0.0, 0.0, 0.0],
                    boxes: &[
                        AmBox {
                            u: 0.0,
                            v: 0.0,
                            pos: [-4.0, -5.0, -7.0],
                            size: [8.0, 8.0, 8.0],
                            inflate: 0.0,
                            mirror: false,
                        },
                        AmBox {
                            u: 12.0,
                            v: 17.0,
                            pos: [-2.0, -2.0, -12.0],
                            size: [4.0, 3.0, 5.0],
                            inflate: 0.0,
                            mirror: false,
                        },
                        AmBox {
                            u: 0.0,
                            v: 0.0,
                            pos: [-1.0, 1.0, -12.0],
                            size: [2.0, 1.0, 1.0],
                            inflate: 0.0,
                            mirror: false,
                        },
                    ],
                    children: &[AmPartSpec {
                        name: "hair",
                        pivot: [0.0, -5.0, 0.0],
                        rot: [0.0, 0.0, 0.0],
                        boxes: &[AmBox {
                            u: 0.0,
                            v: 17.0,
                            pos: [0.0, -8.0, -9.0],
                            size: [0.0, 8.0, 11.0],
                            inflate: 0.0,
                            mirror: false,
                        }],
                        children: &[],
                    }],
                }],
            },
            AmPartSpec {
                name: "left_wing",
                pivot: [8.0, -3.0, -8.0],
                rot: [0.0, 0.0, 0.0],
                boxes: &[AmBox {
                    u: 0.0,
                    v: 119.0,
                    pos: [-1.0, -3.0, -5.2],
                    size: [15.0, 5.0, 6.0],
                    inflate: 0.0,
                    mirror: false,
                }],
                children: &[AmPartSpec {
                    name: "left_wing1",
                    pivot: [0.0, -1.0, 0.0],
                    rot: [0.0, 0.0, 0.0],
                    boxes: &[AmBox {
                        u: 103.0,
                        v: 80.0,
                        pos: [-1.0, 0.0, -8.0],
                        size: [33.0, 0.0, 37.0],
                        inflate: 0.0,
                        mirror: false,
                    }],
                    children: &[AmPartSpec {
                        name: "left_wing2",
                        pivot: [32.0, 0.0, 0.0],
                        rot: [0.0, 0.0, 0.0],
                        boxes: &[AmBox {
                            u: 0.0,
                            v: 0.0,
                            pos: [0.0, 0.0, -8.0],
                            size: [50.0, 0.0, 37.0],
                            inflate: 0.0,
                            mirror: false,
                        }],
                        children: &[],
                    }],
                }],
            },
            AmPartSpec {
                name: "right_wing",
                pivot: [-8.0, -3.0, -8.0],
                rot: [0.0, 0.0, 0.0],
                boxes: &[AmBox {
                    u: 0.0,
                    v: 119.0,
                    pos: [-14.0, -3.0, -5.2],
                    size: [15.0, 5.0, 6.0],
                    inflate: 0.0,
                    mirror: true,
                }],
                children: &[AmPartSpec {
                    name: "right_wing1",
                    pivot: [0.0, -1.0, 0.0],
                    rot: [0.0, 0.0, 0.0],
                    boxes: &[AmBox {
                        u: 103.0,
                        v: 80.0,
                        pos: [-32.0, 0.0, -8.0],
                        size: [33.0, 0.0, 37.0],
                        inflate: 0.0,
                        mirror: true,
                    }],
                    children: &[AmPartSpec {
                        name: "right_wing2",
                        pivot: [-32.0, 0.0, 0.0],
                        rot: [0.0, 0.0, 0.0],
                        boxes: &[AmBox {
                            u: 0.0,
                            v: 0.0,
                            pos: [-50.0, 0.0, -8.0],
                            size: [50.0, 0.0, 37.0],
                            inflate: 0.0,
                            mirror: true,
                        }],
                        children: &[],
                    }],
                }],
            },
            AmPartSpec {
                name: "tail1",
                pivot: [0.0, -5.0, 12.0],
                rot: [0.0, 0.0, 0.0],
                boxes: &[AmBox {
                    u: 0.0,
                    v: 80.0,
                    pos: [-23.0, 0.0, 0.0],
                    size: [32.0, 0.0, 38.0],
                    inflate: 0.0,
                    mirror: false,
                }],
                children: &[AmPartSpec {
                    name: "tail2",
                    pivot: [-6.0, 0.0, 38.0],
                    rot: [0.0, 0.0, 0.0],
                    boxes: &[AmBox {
                        u: 0.0,
                        v: 38.0,
                        pos: [-16.0, 0.0, 0.0],
                        size: [32.0, 0.0, 41.0],
                        inflate: 0.0,
                        mirror: false,
                    }],
                    children: &[],
                }],
            },
            AmPartSpec {
                name: "left_leg",
                pivot: [3.0, 8.0, 8.0],
                rot: [0.0, 0.0, 0.0],
                boxes: &[AmBox {
                    u: 0.0,
                    v: 58.0,
                    pos: [-2.0, -1.0, -5.0],
                    size: [5.0, 4.0, 8.0],
                    inflate: 0.0,
                    mirror: false,
                }],
                children: &[AmPartSpec {
                    name: "left_foot",
                    pivot: [0.5, 3.0, -2.0],
                    rot: [0.0436, 0.0, 0.0],
                    boxes: &[AmBox {
                        u: 22.0,
                        v: 66.0,
                        pos: [-2.0, 0.0, -5.0],
                        size: [4.0, 3.0, 5.0],
                        inflate: 0.0,
                        mirror: false,
                    }],
                    children: &[],
                }],
            },
            AmPartSpec {
                name: "right_leg",
                pivot: [-3.0, 8.0, 8.0],
                rot: [0.0, 0.0, 0.0],
                boxes: &[AmBox {
                    u: 0.0,
                    v: 58.0,
                    pos: [-3.0, -1.0, -5.0],
                    size: [5.0, 4.0, 8.0],
                    inflate: 0.0,
                    mirror: true,
                }],
                children: &[AmPartSpec {
                    name: "right_foot",
                    pivot: [-0.5, 3.0, -2.0],
                    rot: [0.0436, 0.0, 0.0],
                    boxes: &[AmBox {
                        u: 22.0,
                        v: 66.0,
                        pos: [-2.0, 0.0, -5.0],
                        size: [4.0, 3.0, 5.0],
                        inflate: 0.0,
                        mirror: true,
                    }],
                    children: &[],
                }],
            },
        ],
    }],
}];

static MODEL_MODELTARANTULAHAWK_TEX: [f32; 2] = [128.0, 128.0];
static MODEL_MODELTARANTULAHAWK: &[AmPartSpec] = &[AmPartSpec {
    name: "root",
    pivot: [0.0, 24.0, 0.0],
    rot: [0.0, 0.0, 0.0],
    boxes: &[],
    children: &[AmPartSpec {
        name: "body",
        pivot: [0.0, -15.0, 0.0],
        rot: [0.0, 0.0, 0.0],
        boxes: &[AmBox {
            u: 33.0,
            v: 54.0,
            pos: [-3.0, -3.0, -5.0],
            size: [6.0, 6.0, 10.0],
            inflate: 0.0,
            mirror: false,
        }],
        children: &[
            AmPartSpec {
                name: "wing_left",
                pivot: [1.0, -3.0, -3.0],
                rot: [0.0, 0.0, -0.1309],
                boxes: &[AmBox {
                    u: 0.0,
                    v: 0.0,
                    pos: [0.0, 0.0, -1.0],
                    size: [20.0, 0.0, 21.0],
                    inflate: 0.0,
                    mirror: false,
                }],
                children: &[],
            },
            AmPartSpec {
                name: "wing_right",
                pivot: [-1.0, -3.0, -3.0],
                rot: [0.0, 0.0, 0.1309],
                boxes: &[AmBox {
                    u: 0.0,
                    v: 0.0,
                    pos: [-20.0, 0.0, -1.0],
                    size: [20.0, 0.0, 21.0],
                    inflate: 0.0,
                    mirror: true,
                }],
                children: &[],
            },
            AmPartSpec {
                name: "legback_left",
                pivot: [2.0, 3.0, 3.0],
                rot: [0.0, -0.3054, 0.0],
                boxes: &[AmBox {
                    u: 0.0,
                    v: 41.0,
                    pos: [0.0, -3.0, 0.0],
                    size: [21.0, 15.0, 0.0],
                    inflate: 0.0,
                    mirror: false,
                }],
                children: &[],
            },
            AmPartSpec {
                name: "legback_right",
                pivot: [-2.0, 3.0, 3.0],
                rot: [0.0, 0.3054, 0.0],
                boxes: &[AmBox {
                    u: 0.0,
                    v: 41.0,
                    pos: [-21.0, -3.0, 0.0],
                    size: [21.0, 15.0, 0.0],
                    inflate: 0.0,
                    mirror: true,
                }],
                children: &[],
            },
            AmPartSpec {
                name: "legmid_left",
                pivot: [2.0, 3.0, 0.0],
                rot: [0.0, 0.0, 0.0],
                boxes: &[AmBox {
                    u: 43.0,
                    v: 38.0,
                    pos: [0.0, -3.0, 0.0],
                    size: [19.0, 15.0, 0.0],
                    inflate: 0.0,
                    mirror: false,
                }],
                children: &[],
            },
            AmPartSpec {
                name: "legmid_right",
                pivot: [-2.0, 3.0, 0.0],
                rot: [0.0, 0.0, 0.0],
                boxes: &[AmBox {
                    u: 43.0,
                    v: 38.0,
                    pos: [-19.0, -3.0, 0.0],
                    size: [19.0, 15.0, 0.0],
                    inflate: 0.0,
                    mirror: true,
                }],
                children: &[],
            },
            AmPartSpec {
                name: "legfront_left",
                pivot: [2.0, 3.0, -3.0],
                rot: [0.0, 0.2618, 0.0],
                boxes: &[AmBox {
                    u: 41.0,
                    v: 22.0,
                    pos: [0.0, -3.0, 0.0],
                    size: [19.0, 15.0, 0.0],
                    inflate: 0.0,
                    mirror: false,
                }],
                children: &[],
            },
            AmPartSpec {
                name: "legfront_right",
                pivot: [-2.0, 3.0, -3.0],
                rot: [0.0, -0.2618, 0.0],
                boxes: &[AmBox {
                    u: 41.0,
                    v: 22.0,
                    pos: [-19.0, -3.0, 0.0],
                    size: [19.0, 15.0, 0.0],
                    inflate: 0.0,
                    mirror: true,
                }],
                children: &[],
            },
            AmPartSpec {
                name: "head",
                pivot: [0.0, 0.0, -5.0],
                rot: [0.0, 0.0, 0.0],
                boxes: &[AmBox {
                    u: 0.0,
                    v: 57.0,
                    pos: [-4.0, -2.0, -4.0],
                    size: [8.0, 7.0, 4.0],
                    inflate: 0.0,
                    mirror: false,
                }],
                children: &[
                    AmPartSpec {
                        name: "fang_left",
                        pivot: [1.0, 4.5, -3.3],
                        rot: [0.0, 0.0, 0.0],
                        boxes: &[AmBox {
                            u: 0.0,
                            v: 22.0,
                            pos: [-1.0, -1.0, -1.0],
                            size: [3.0, 4.0, 1.0],
                            inflate: 0.0,
                            mirror: false,
                        }],
                        children: &[],
                    },
                    AmPartSpec {
                        name: "fang_right",
                        pivot: [-1.0, 4.5, -3.3],
                        rot: [0.0, 0.0, 0.0],
                        boxes: &[AmBox {
                            u: 0.0,
                            v: 22.0,
                            pos: [-2.0, -1.0, -1.0],
                            size: [3.0, 4.0, 1.0],
                            inflate: 0.0,
                            mirror: true,
                        }],
                        children: &[],
                    },
                    AmPartSpec {
                        name: "antenna_left",
                        pivot: [1.0, -2.0, -4.0],
                        rot: [0.0, -0.3927, -0.3491],
                        boxes: &[AmBox {
                            u: 0.0,
                            v: 0.0,
                            pos: [0.0, 0.0, -8.0],
                            size: [0.0, 11.0, 8.0],
                            inflate: 0.0,
                            mirror: false,
                        }],
                        children: &[],
                    },
                    AmPartSpec {
                        name: "antenna_right",
                        pivot: [-1.0, -2.0, -4.0],
                        rot: [0.0, 0.3927, 0.3491],
                        boxes: &[AmBox {
                            u: 0.0,
                            v: 0.0,
                            pos: [0.0, 0.0, -8.0],
                            size: [0.0, 11.0, 8.0],
                            inflate: 0.0,
                            mirror: true,
                        }],
                        children: &[],
                    },
                ],
            },
            AmPartSpec {
                name: "abdomen",
                pivot: [0.0, -2.0, 5.0],
                rot: [0.0, 0.0, 0.0],
                boxes: &[AmBox {
                    u: 0.0,
                    v: 22.0,
                    pos: [-4.0, 0.0, 0.0],
                    size: [8.0, 6.0, 12.0],
                    inflate: 0.0,
                    mirror: false,
                }],
                children: &[AmPartSpec {
                    name: "stinger",
                    pivot: [0.0, 3.0, 12.0],
                    rot: [0.0, 0.0, 0.0],
                    boxes: &[AmBox {
                        u: 9.0,
                        v: 0.0,
                        pos: [0.0, 0.0, 0.0],
                        size: [0.0, 1.0, 5.0],
                        inflate: 0.0,
                        mirror: false,
                    }],
                    children: &[],
                }],
            },
        ],
    }],
}];

static MODEL_MODELTERRAPIN_TEX: [f32; 2] = [64.0, 64.0];
static MODEL_MODELTERRAPIN: &[AmPartSpec] = &[AmPartSpec {
    name: "root",
    pivot: [0.0, 24.0, 0.0],
    rot: [0.0, 0.0, 0.0],
    boxes: &[],
    children: &[AmPartSpec {
        name: "body",
        pivot: [0.0, -2.0, 0.0],
        rot: [0.0, 0.0, 0.0],
        boxes: &[AmBox {
            u: 0.0,
            v: 14.0,
            pos: [-3.5, -1.0, -4.0],
            size: [7.0, 2.0, 8.0],
            inflate: 0.0,
            mirror: false,
        }],
        children: &[
            AmPartSpec {
                name: "head",
                pivot: [0.0, -1.3, -5.0],
                rot: [0.0, 0.0, 0.0],
                boxes: &[AmBox {
                    u: 0.0,
                    v: 25.0,
                    pos: [-1.5, -1.5, -4.0],
                    size: [3.0, 3.0, 5.0],
                    inflate: 0.0,
                    mirror: false,
                }],
                children: &[],
            },
            AmPartSpec {
                name: "tail",
                pivot: [0.0, 0.5, 4.0],
                rot: [0.0, 0.0, 0.0],
                boxes: &[AmBox {
                    u: 28.0,
                    v: 26.0,
                    pos: [-0.5, -0.5, 0.0],
                    size: [1.0, 1.0, 3.0],
                    inflate: 0.0,
                    mirror: false,
                }],
                children: &[],
            },
            AmPartSpec {
                name: "shell",
                pivot: [0.0, 0.0, 0.0],
                rot: [0.0, 0.0, 0.0],
                boxes: &[AmBox {
                    u: 0.0,
                    v: 0.0,
                    pos: [-4.5, -3.0, -5.0],
                    size: [9.0, 3.0, 10.0],
                    inflate: 0.0,
                    mirror: false,
                }],
                children: &[],
            },
            AmPartSpec {
                name: "left_arm",
                pivot: [4.0, 0.0, -3.6],
                rot: [0.0, 0.0, 0.0],
                boxes: &[AmBox {
                    u: 0.0,
                    v: 0.0,
                    pos: [-1.0, -1.0, -1.0],
                    size: [2.0, 3.0, 2.0],
                    inflate: 0.0,
                    mirror: false,
                }],
                children: &[AmPartSpec {
                    name: "left_hand",
                    pivot: [0.0, 2.0, -1.0],
                    rot: [0.0, 0.0, 0.0],
                    boxes: &[AmBox {
                        u: 28.0,
                        v: 22.0,
                        pos: [-1.0, -0.01, -2.0],
                        size: [3.0, 0.0, 3.0],
                        inflate: 0.0,
                        mirror: false,
                    }],
                    children: &[],
                }],
            },
            AmPartSpec {
                name: "right_arm",
                pivot: [-4.0, 0.0, -3.6],
                rot: [0.0, 0.0, 0.0],
                boxes: &[AmBox {
                    u: 0.0,
                    v: 0.0,
                    pos: [-1.0, -1.0, -1.0],
                    size: [2.0, 3.0, 2.0],
                    inflate: 0.0,
                    mirror: true,
                }],
                children: &[AmPartSpec {
                    name: "right_hand",
                    pivot: [0.0, 2.0, -1.0],
                    rot: [0.0, 0.0, 0.0],
                    boxes: &[AmBox {
                        u: 28.0,
                        v: 22.0,
                        pos: [-2.0, 0.0, -2.0],
                        size: [3.0, 0.0, 3.0],
                        inflate: 0.0,
                        mirror: true,
                    }],
                    children: &[],
                }],
            },
            AmPartSpec {
                name: "left_leg",
                pivot: [4.0, 0.0, 4.4],
                rot: [0.0, 0.0, 0.0],
                boxes: &[AmBox {
                    u: 17.0,
                    v: 25.0,
                    pos: [-1.0, -1.0, -2.0],
                    size: [2.0, 3.0, 3.0],
                    inflate: 0.0,
                    mirror: false,
                }],
                children: &[AmPartSpec {
                    name: "left_foot",
                    pivot: [0.0, 2.0, 0.0],
                    rot: [0.0, 0.0, 0.0],
                    boxes: &[AmBox {
                        u: 23.0,
                        v: 14.0,
                        pos: [-1.0, -0.01, -5.0],
                        size: [3.0, 0.0, 5.0],
                        inflate: 0.0,
                        mirror: false,
                    }],
                    children: &[],
                }],
            },
            AmPartSpec {
                name: "right_leg",
                pivot: [-4.0, 0.0, 4.4],
                rot: [0.0, 0.0, 0.0],
                boxes: &[AmBox {
                    u: 17.0,
                    v: 25.0,
                    pos: [-1.0, -1.0, -2.0],
                    size: [2.0, 3.0, 3.0],
                    inflate: 0.0,
                    mirror: true,
                }],
                children: &[AmPartSpec {
                    name: "right_foot",
                    pivot: [0.0, 2.0, 0.0],
                    rot: [0.0, 0.0, 0.0],
                    boxes: &[AmBox {
                        u: 23.0,
                        v: 14.0,
                        pos: [-2.0, 0.0, -4.0],
                        size: [3.0, 0.0, 5.0],
                        inflate: 0.0,
                        mirror: true,
                    }],
                    children: &[],
                }],
            },
        ],
    }],
}];

static MODEL_MODELTOUCAN_TEX: [f32; 2] = [64.0, 64.0];
static MODEL_MODELTOUCAN: &[AmPartSpec] = &[AmPartSpec {
    name: "root",
    pivot: [0.0, 24.0, 0.0],
    rot: [0.0, 0.0, 0.0],
    boxes: &[],
    children: &[AmPartSpec {
        name: "body",
        pivot: [0.0, -4.3, 0.6],
        rot: [-0.3491, 0.0, 0.0],
        boxes: &[AmBox {
            u: 0.0,
            v: 0.0,
            pos: [-2.0, -3.0, -5.0],
            size: [4.0, 4.0, 7.0],
            inflate: 0.0,
            mirror: false,
        }],
        children: &[
            AmPartSpec {
                name: "tail",
                pivot: [0.0, -2.0, 2.0],
                rot: [0.3927, 0.0, 0.0],
                boxes: &[AmBox {
                    u: 18.0,
                    v: 7.0,
                    pos: [-1.5, -1.0, 0.0],
                    size: [3.0, 2.0, 5.0],
                    inflate: 0.0,
                    mirror: false,
                }],
                children: &[],
            },
            AmPartSpec {
                name: "left_wing",
                pivot: [2.0, -2.0, -3.0],
                rot: [0.1309, 0.0, 0.0],
                boxes: &[AmBox {
                    u: 11.0,
                    v: 16.0,
                    pos: [0.0, -1.0, -1.0],
                    size: [1.0, 4.0, 6.0],
                    inflate: 0.0,
                    mirror: false,
                }],
                children: &[AmPartSpec {
                    name: "left_wingtip",
                    pivot: [0.3, 0.1, 3.0],
                    rot: [0.0, 0.0, 0.0],
                    boxes: &[AmBox {
                        u: 20.0,
                        v: 21.0,
                        pos: [0.0, -1.0, -1.0],
                        size: [0.0, 3.0, 6.0],
                        inflate: 0.0,
                        mirror: false,
                    }],
                    children: &[],
                }],
            },
            AmPartSpec {
                name: "right_wing",
                pivot: [-2.0, -2.0, -3.0],
                rot: [0.1309, 0.0, 0.0],
                boxes: &[AmBox {
                    u: 11.0,
                    v: 16.0,
                    pos: [-1.0, -1.0, -1.0],
                    size: [1.0, 4.0, 6.0],
                    inflate: 0.0,
                    mirror: true,
                }],
                children: &[AmPartSpec {
                    name: "right_wingtip",
                    pivot: [-0.3, 0.1, 3.0],
                    rot: [0.0, 0.0, 0.0],
                    boxes: &[AmBox {
                        u: 20.0,
                        v: 21.0,
                        pos: [0.0, -1.0, -1.0],
                        size: [0.0, 3.0, 6.0],
                        inflate: 0.0,
                        mirror: true,
                    }],
                    children: &[],
                }],
            },
            AmPartSpec {
                name: "left_leg",
                pivot: [1.5, 1.0, 1.0],
                rot: [0.3491, 0.0, 0.0],
                boxes: &[AmBox {
                    u: 0.0,
                    v: 0.0,
                    pos: [-0.5, 0.0, -2.0],
                    size: [1.0, 3.0, 2.0],
                    inflate: 0.0,
                    mirror: false,
                }],
                children: &[],
            },
            AmPartSpec {
                name: "right_leg",
                pivot: [-1.5, 1.0, 1.0],
                rot: [0.3491, 0.0, 0.0],
                boxes: &[AmBox {
                    u: 0.0,
                    v: 0.0,
                    pos: [-0.5, 0.0, -2.0],
                    size: [1.0, 3.0, 2.0],
                    inflate: 0.0,
                    mirror: true,
                }],
                children: &[],
            },
            AmPartSpec {
                name: "head",
                pivot: [0.0, -2.0, -4.0],
                rot: [0.48, 0.0, 0.0],
                boxes: &[AmBox {
                    u: 0.0,
                    v: 24.0,
                    pos: [-1.5, -4.0, -2.0],
                    size: [3.0, 5.0, 3.0],
                    inflate: 0.0,
                    mirror: false,
                }],
                children: &[AmPartSpec {
                    name: "beak",
                    pivot: [0.0, -4.0, -1.8],
                    rot: [0.0, 0.0, 0.0],
                    boxes: &[AmBox {
                        u: 0.0,
                        v: 12.0,
                        pos: [-1.0, 0.0, -6.0],
                        size: [2.0, 3.0, 6.0],
                        inflate: 0.0,
                        mirror: false,
                    }],
                    children: &[],
                }],
            },
        ],
    }],
}];

static MODEL_MODELTRIOPS_TEX: [f32; 2] = [64.0, 64.0];
static MODEL_MODELTRIOPS: &[AmPartSpec] = &[AmPartSpec {
    name: "root",
    pivot: [0.0, 24.0, 0.0],
    rot: [0.0, 0.0, 0.0],
    boxes: &[],
    children: &[AmPartSpec {
        name: "body",
        pivot: [0.0, -2.0, -2.0],
        rot: [0.0, 0.0, 0.0],
        boxes: &[AmBox {
            u: 0.0,
            v: 0.0,
            pos: [-3.5, -1.1, -3.5],
            size: [7.0, 3.0, 7.0],
            inflate: 0.0,
            mirror: false,
        }],
        children: &[
            AmPartSpec {
                name: "leftAntenna",
                pivot: [3.5, 2.0, -2.0],
                rot: [0.0, 0.0, 0.0],
                boxes: &[AmBox {
                    u: 15.0,
                    v: 21.0,
                    pos: [-1.0, -1.0, 0.0],
                    size: [4.0, 1.0, 3.0],
                    inflate: 0.0,
                    mirror: false,
                }],
                children: &[],
            },
            AmPartSpec {
                name: "rightAntenna",
                pivot: [-3.5, 2.0, -2.0],
                rot: [0.0, 0.0, 0.0],
                boxes: &[AmBox {
                    u: 15.0,
                    v: 21.0,
                    pos: [-3.0, -1.0, 0.0],
                    size: [4.0, 1.0, 3.0],
                    inflate: 0.0,
                    mirror: true,
                }],
                children: &[],
            },
            AmPartSpec {
                name: "leftLegs",
                pivot: [0.0, 1.9, 0.0],
                rot: [0.0, 0.0, 0.0873],
                boxes: &[AmBox {
                    u: 22.0,
                    v: 0.0,
                    pos: [0.0, 0.0, -2.0],
                    size: [3.0, 0.0, 4.0],
                    inflate: 0.0,
                    mirror: false,
                }],
                children: &[],
            },
            AmPartSpec {
                name: "rightLegs",
                pivot: [0.0, 1.9, 0.0],
                rot: [0.0, 0.0, -0.0873],
                boxes: &[AmBox {
                    u: 22.0,
                    v: 0.0,
                    pos: [-3.0, 0.0, -2.0],
                    size: [3.0, 0.0, 4.0],
                    inflate: 0.0,
                    mirror: true,
                }],
                children: &[],
            },
            AmPartSpec {
                name: "tail1",
                pivot: [0.0, 1.0, 2.3],
                rot: [0.0, 0.0, 0.0],
                boxes: &[
                    AmBox {
                        u: 0.0,
                        v: 18.0,
                        pos: [-1.5, -1.0, -0.8],
                        size: [3.0, 2.0, 4.0],
                        inflate: 0.0,
                        mirror: false,
                    },
                    AmBox {
                        u: 22.0,
                        v: 11.0,
                        pos: [1.5, 1.0, -0.8],
                        size: [2.0, 0.0, 4.0],
                        inflate: 0.0,
                        mirror: false,
                    },
                    AmBox {
                        u: 22.0,
                        v: 11.0,
                        pos: [-3.5, 1.0, -0.8],
                        size: [2.0, 0.0, 4.0],
                        inflate: 0.0,
                        mirror: true,
                    },
                ],
                children: &[AmPartSpec {
                    name: "tail2",
                    pivot: [0.0, 0.2, 3.2],
                    rot: [0.0, 0.0, 0.0],
                    boxes: &[AmBox {
                        u: 11.0,
                        v: 14.0,
                        pos: [-1.5, -1.2, 0.0],
                        size: [3.0, 2.0, 4.0],
                        inflate: 0.0,
                        mirror: false,
                    }],
                    children: &[
                        AmPartSpec {
                            name: "leftTailFlipper",
                            pivot: [0.7, -1.0, 4.8],
                            rot: [0.2618, 0.2618, 0.0],
                            boxes: &[AmBox {
                                u: 0.0,
                                v: 11.0,
                                pos: [0.0, 0.0, -1.0],
                                size: [1.0, 0.0, 6.0],
                                inflate: 0.0,
                                mirror: false,
                            }],
                            children: &[],
                        },
                        AmPartSpec {
                            name: "rightTailFlipper",
                            pivot: [-0.7, -1.0, 4.8],
                            rot: [0.2618, -0.2618, 0.0],
                            boxes: &[AmBox {
                                u: 0.0,
                                v: 11.0,
                                pos: [-1.0, 0.0, -1.0],
                                size: [1.0, 0.0, 6.0],
                                inflate: 0.0,
                                mirror: true,
                            }],
                            children: &[],
                        },
                    ],
                }],
            },
        ],
    }],
}];

static MODEL_MODELUNDERMINERDWARF_TEX: [f32; 2] = [128.0, 128.0];
static MODEL_MODELUNDERMINERDWARF: &[AmPartSpec] = &[AmPartSpec {
    name: "body",
    pivot: [0.0, 12.0, 0.0],
    rot: [0.0, 0.0, 0.0],
    boxes: &[AmBox {
        u: 0.0,
        v: 36.0,
        pos: [-5.0, -10.0, -3.0],
        size: [10.0, 11.0, 6.0],
        inflate: 0.0,
        mirror: false,
    }],
    children: &[
        AmPartSpec {
            name: "head",
            pivot: [0.0, -10.02, 0.0],
            rot: [0.0, 0.0, 0.0],
            boxes: &[
                AmBox {
                    u: 30.0,
                    v: 24.0,
                    pos: [-5.0, -8.0, -5.0],
                    size: [10.0, 8.0, 9.0],
                    inflate: 0.0,
                    mirror: false,
                },
                AmBox {
                    u: 0.0,
                    v: 15.0,
                    pos: [-5.0, -8.0, -5.0],
                    size: [10.0, 8.0, 9.0],
                    inflate: 0.1,
                    mirror: false,
                },
            ],
            children: &[
                AmPartSpec {
                    name: "helmet",
                    pivot: [0.0, 0.0, 0.0],
                    rot: [0.0, 0.0, 0.0],
                    boxes: &[AmBox {
                        u: 0.0,
                        v: 0.0,
                        pos: [-6.0, -10.0, -5.5],
                        size: [12.0, 4.0, 10.0],
                        inflate: 0.1,
                        mirror: false,
                    }],
                    children: &[],
                },
                AmPartSpec {
                    name: "beard",
                    pivot: [0.0, 0.1, -4.1],
                    rot: [0.0, 0.0, 0.0],
                    boxes: &[AmBox {
                        u: 0.0,
                        v: 54.0,
                        pos: [-5.0, 0.0, -1.0],
                        size: [10.0, 9.0, 2.0],
                        inflate: 0.0,
                        mirror: false,
                    }],
                    children: &[],
                },
            ],
        },
        AmPartSpec {
            name: "leftArm",
            pivot: [7.0, -9.0, 0.0],
            rot: [0.0, 0.0, 0.0],
            boxes: &[AmBox {
                u: 45.0,
                v: 0.0,
                pos: [-2.0, -1.0, -2.5],
                size: [4.0, 13.0, 5.0],
                inflate: 0.0,
                mirror: false,
            }],
            children: &[],
        },
        AmPartSpec {
            name: "rightArm",
            pivot: [-7.0, -9.0, 0.0],
            rot: [0.0, 0.0, 0.0],
            boxes: &[AmBox {
                u: 45.0,
                v: 0.0,
                pos: [-2.0, -1.0, -2.5],
                size: [4.0, 13.0, 5.0],
                inflate: 0.0,
                mirror: true,
            }],
            children: &[],
        },
        AmPartSpec {
            name: "leftLeg",
            pivot: [2.0, 2.0, 0.0],
            rot: [0.0, 0.0, 0.0],
            boxes: &[AmBox {
                u: 33.0,
                v: 42.0,
                pos: [-2.0, -1.0, -3.0],
                size: [5.0, 11.0, 6.0],
                inflate: 0.0,
                mirror: false,
            }],
            children: &[],
        },
        AmPartSpec {
            name: "rightLeg",
            pivot: [-2.0, 2.0, 0.0],
            rot: [0.0, 0.0, 0.0],
            boxes: &[AmBox {
                u: 33.0,
                v: 42.0,
                pos: [-3.0, -1.0, -3.0],
                size: [5.0, 11.0, 6.0],
                inflate: 0.0,
                mirror: true,
            }],
            children: &[],
        },
    ],
}];

static MODEL_MODELVOIDWORM_TEX: [f32; 2] = [256.0, 256.0];
static MODEL_MODELVOIDWORM: &[AmPartSpec] = &[AmPartSpec {
    name: "root",
    pivot: [0.0, 24.0, 0.0],
    rot: [0.0, 0.0, 0.0],
    boxes: &[],
    children: &[AmPartSpec {
        name: "neck",
        pivot: [0.0, -10.0, 20.0],
        rot: [0.0, 0.0, 0.0],
        boxes: &[AmBox {
            u: 0.0,
            v: 53.0,
            pos: [-10.0, -10.0, -28.0],
            size: [20.0, 20.0, 28.0],
            inflate: 0.0,
            mirror: false,
        }],
        children: &[
            AmPartSpec {
                name: "topfrills_left",
                pivot: [10.0, -10.0, -20.0],
                rot: [0.0, 0.0, 0.7854],
                boxes: &[AmBox {
                    u: 71.0,
                    v: 76.0,
                    pos: [0.0, -9.0, -7.0],
                    size: [0.0, 9.0, 26.0],
                    inflate: 0.0,
                    mirror: false,
                }],
                children: &[],
            },
            AmPartSpec {
                name: "topfrills_right",
                pivot: [-10.0, -10.0, -20.0],
                rot: [0.0, 0.0, -0.7854],
                boxes: &[AmBox {
                    u: 71.0,
                    v: 76.0,
                    pos: [0.0, -9.0, -7.0],
                    size: [0.0, 9.0, 26.0],
                    inflate: 0.0,
                    mirror: true,
                }],
                children: &[],
            },
            AmPartSpec {
                name: "bottomfrills_left",
                pivot: [10.0, 10.0, -20.0],
                rot: [0.0, 0.0, 2.3562],
                boxes: &[AmBox {
                    u: 71.0,
                    v: 76.0,
                    pos: [0.0, -9.0, -7.0],
                    size: [0.0, 9.0, 26.0],
                    inflate: 0.0,
                    mirror: false,
                }],
                children: &[],
            },
            AmPartSpec {
                name: "bottomfrills_right",
                pivot: [-10.0, 10.0, -20.0],
                rot: [0.0, 0.0, -2.3562],
                boxes: &[AmBox {
                    u: 71.0,
                    v: 76.0,
                    pos: [0.0, -9.0, -7.0],
                    size: [0.0, 9.0, 26.0],
                    inflate: 0.0,
                    mirror: true,
                }],
                children: &[],
            },
            AmPartSpec {
                name: "head",
                pivot: [0.0, 0.0, -28.0],
                rot: [0.0, 0.0, 0.0],
                boxes: &[
                    AmBox {
                        u: 0.0,
                        v: 0.0,
                        pos: [-17.0, -17.0, -18.0],
                        size: [34.0, 34.0, 18.0],
                        inflate: 0.0,
                        mirror: false,
                    },
                    AmBox {
                        u: 25.0,
                        v: 102.0,
                        pos: [17.0, -5.0, -14.0],
                        size: [2.0, 10.0, 10.0],
                        inflate: 0.0,
                        mirror: false,
                    },
                    AmBox {
                        u: 0.0,
                        v: 102.0,
                        pos: [-19.0, -5.0, -14.0],
                        size: [2.0, 10.0, 10.0],
                        inflate: 0.0,
                        mirror: false,
                    },
                ],
                children: &[
                    AmPartSpec {
                        name: "eye_bottom_r1",
                        pivot: [0.0, 18.0, -9.0],
                        rot: [0.0, 0.0, 1.5708],
                        boxes: &[AmBox {
                            u: 0.0,
                            v: 53.0,
                            pos: [-1.0, -5.0, -5.0],
                            size: [2.0, 10.0, 10.0],
                            inflate: 0.0,
                            mirror: false,
                        }],
                        children: &[],
                    },
                    AmPartSpec {
                        name: "eye_top_r1",
                        pivot: [0.0, -18.0, -9.0],
                        rot: [0.0, 0.0, 1.5708],
                        boxes: &[AmBox {
                            u: 69.0,
                            v: 54.0,
                            pos: [-1.0, -5.0, -5.0],
                            size: [2.0, 10.0, 10.0],
                            inflate: 0.0,
                            mirror: false,
                        }],
                        children: &[],
                    },
                    AmPartSpec {
                        name: "topjaw",
                        pivot: [0.0, 3.0, -18.0],
                        rot: [0.0, 0.0, 0.0],
                        boxes: &[AmBox {
                            u: 98.0,
                            v: 64.0,
                            pos: [-5.0, -10.0, -16.0],
                            size: [10.0, 10.0, 16.0],
                            inflate: 0.0,
                            mirror: false,
                        }],
                        children: &[],
                    },
                    AmPartSpec {
                        name: "bottomjaw",
                        pivot: [0.0, -3.0, -17.9],
                        rot: [0.0, 0.0, 0.0],
                        boxes: &[AmBox {
                            u: 89.0,
                            v: 37.0,
                            pos: [-5.0, 0.0, -16.0],
                            size: [10.0, 10.0, 16.0],
                            inflate: -0.1,
                            mirror: false,
                        }],
                        children: &[],
                    },
                ],
            },
        ],
    }],
}];

static MODEL_MODELVOIDWORMSHOT_TEX: [f32; 2] = [64.0, 64.0];
static MODEL_MODELVOIDWORMSHOT: &[AmPartSpec] = &[AmPartSpec {
    name: "root",
    pivot: [0.0, 24.0, 0.0],
    rot: [0.0, 0.0, 0.0],
    boxes: &[],
    children: &[
        AmPartSpec {
            name: "glass",
            pivot: [0.0, -5.0, 0.0],
            rot: [0.0, 0.0, 0.0],
            boxes: &[AmBox {
                u: 0.0,
                v: 21.0,
                pos: [-4.0, -4.0, -4.0],
                size: [8.0, 8.0, 8.0],
                inflate: 0.0,
                mirror: false,
            }],
            children: &[],
        },
        AmPartSpec {
            name: "cube",
            pivot: [0.0, -5.0, 0.0],
            rot: [0.0, 0.0, 0.0],
            boxes: &[AmBox {
                u: 0.0,
                v: 0.0,
                pos: [-5.0, -5.0, -5.0],
                size: [10.0, 10.0, 10.0],
                inflate: 0.0,
                mirror: false,
            }],
            children: &[],
        },
    ],
}];

pub fn is_pack3_citadel_type(id: &str) -> bool {
    matches!(
        id,
        "alexsmobs:alligator_snapping_turtle"
            | "alexsmobs:anaconda"
            | "alexsmobs:banana_slug"
            | "alexsmobs:bone_serpent"
            | "alexsmobs:cachalot_echo"
            | "alexsmobs:caiman"
            | "alexsmobs:catfish"
            | "alexsmobs:centipede_body"
            | "alexsmobs:centipede_head"
            | "alexsmobs:centipede_tail"
            | "alexsmobs:cockroach_egg"
            | "alexsmobs:comb_jelly"
            | "alexsmobs:cosmaw"
            | "alexsmobs:cosmic_cod"
            | "alexsmobs:devils_hole_pupfish"
            | "alexsmobs:dropbear"
            | "alexsmobs:emu_egg"
            | "alexsmobs:endergrade"
            | "alexsmobs:enderiophage_rocket"
            | "alexsmobs:fart"
            | "alexsmobs:flutter"
            | "alexsmobs:flying_fish"
            | "alexsmobs:giant_squid"
            | "alexsmobs:gust"
            | "alexsmobs:hammerhead_shark"
            | "alexsmobs:hemolymph"
            | "alexsmobs:hummingbird"
            | "alexsmobs:ice_shard"
            | "alexsmobs:komodo_dragon"
            | "alexsmobs:laviathan"
            | "alexsmobs:leafcutter_ant"
            | "alexsmobs:lobster"
            | "alexsmobs:maned_wolf"
            | "alexsmobs:mantis_shrimp"
            | "alexsmobs:mimic_octopus"
            | "alexsmobs:mimicube"
            | "alexsmobs:mud_ball"
            | "alexsmobs:mudskipper"
            | "alexsmobs:mungus"
            | "alexsmobs:murmur"
            | "alexsmobs:murmur_head"
            | "alexsmobs:platypus"
            | "alexsmobs:pollen_ball"
            | "alexsmobs:rain_frog"
            | "alexsmobs:rocky_roller"
            | "alexsmobs:sand_shot"
            | "alexsmobs:seagull"
            | "alexsmobs:seal"
            | "alexsmobs:shark_tooth_arrow"
            | "alexsmobs:skreecher"
            | "alexsmobs:skunk"
            | "alexsmobs:soul_vulture"
            | "alexsmobs:spectre"
            | "alexsmobs:squid_grapple"
            | "alexsmobs:straddleboard"
            | "alexsmobs:stradpole"
            | "alexsmobs:sugar_glider"
            | "alexsmobs:sunbird"
            | "alexsmobs:tarantula_hawk"
            | "alexsmobs:tendon_segment"
            | "alexsmobs:terrapin"
            | "alexsmobs:tossed_item"
            | "alexsmobs:toucan"
            | "alexsmobs:triops"
            | "alexsmobs:underminer"
            | "alexsmobs:vine_lasso"
            | "alexsmobs:void_portal"
            | "alexsmobs:void_worm"
            | "alexsmobs:void_worm_shot"
    )
}

pub fn override_dimensions_pack3(id: &str) -> Option<(f64, f64, f64)> {
    match id {
        _ => None,
    }
}

pub fn model(id: &str) -> Option<Arc<Part>> {
    static CACHE: OnceLock<HashMap<&'static str, Arc<Part>>> = OnceLock::new();
    let map = CACHE.get_or_init(|| {
        let mut m: HashMap<&'static str, Arc<Part>> = HashMap::new();
        m.insert(
            "alexsmobs:alligator_snapping_turtle",
            Arc::new(build_am_root(
                MODEL_MODELALLIGATORSNAPPINGTURTLE,
                MODEL_MODELALLIGATORSNAPPINGTURTLE_TEX,
            )),
        );
        m.insert(
            "alexsmobs:anaconda",
            Arc::new(build_am_root(MODEL_MODELANACONDA, MODEL_MODELANACONDA_TEX)),
        );
        m.insert(
            "alexsmobs:banana_slug",
            Arc::new(build_am_root(
                MODEL_MODELBANANASLUG,
                MODEL_MODELBANANASLUG_TEX,
            )),
        );
        m.insert(
            "alexsmobs:bone_serpent",
            Arc::new(build_am_root(
                MODEL_MODELBONESERPENTHEAD,
                MODEL_MODELBONESERPENTHEAD_TEX,
            )),
        );
        m.insert(
            "alexsmobs:cachalot_echo",
            Arc::new(build_am_root(CUBE_8_SPEC, [16.0, 16.0])),
        );
        m.insert(
            "alexsmobs:caiman",
            Arc::new(build_am_root(MODEL_MODELCAIMAN, MODEL_MODELCAIMAN_TEX)),
        );
        m.insert(
            "alexsmobs:catfish",
            Arc::new(build_am_root(
                MODEL_MODELCATFISHLARGE,
                MODEL_MODELCATFISHLARGE_TEX,
            )),
        );
        m.insert(
            "alexsmobs:centipede_body",
            Arc::new(build_am_root(
                MODEL_MODELCAVECENTIPEDE_BODY,
                MODEL_MODELCAVECENTIPEDE_TEX,
            )),
        );
        m.insert(
            "alexsmobs:centipede_head",
            Arc::new(build_am_root(
                MODEL_MODELCAVECENTIPEDE_HEAD,
                MODEL_MODELCAVECENTIPEDE_TEX,
            )),
        );
        m.insert(
            "alexsmobs:centipede_tail",
            Arc::new(build_am_root(
                MODEL_MODELCAVECENTIPEDE_TAIL,
                MODEL_MODELCAVECENTIPEDE_TEX,
            )),
        );
        m.insert(
            "alexsmobs:cockroach_egg",
            Arc::new(build_am_root(CUBE_8_SPEC, [16.0, 16.0])),
        );
        m.insert(
            "alexsmobs:comb_jelly",
            Arc::new(build_am_root(
                MODEL_MODELCOMBJELLY,
                MODEL_MODELCOMBJELLY_TEX,
            )),
        );
        m.insert(
            "alexsmobs:cosmaw",
            Arc::new(build_am_root(MODEL_MODELCOSMAW, MODEL_MODELCOSMAW_TEX)),
        );
        m.insert(
            "alexsmobs:cosmic_cod",
            Arc::new(build_am_root(
                MODEL_MODELCOSMICCOD,
                MODEL_MODELCOSMICCOD_TEX,
            )),
        );
        m.insert(
            "alexsmobs:devils_hole_pupfish",
            Arc::new(build_am_root(
                MODEL_MODELDEVILSHOLEPUPFISH,
                MODEL_MODELDEVILSHOLEPUPFISH_TEX,
            )),
        );
        m.insert(
            "alexsmobs:dropbear",
            Arc::new(build_am_root(MODEL_MODELDROPBEAR, MODEL_MODELDROPBEAR_TEX)),
        );
        m.insert(
            "alexsmobs:emu_egg",
            Arc::new(build_am_root(CUBE_8_SPEC, [16.0, 16.0])),
        );
        m.insert(
            "alexsmobs:endergrade",
            Arc::new(build_am_root(
                MODEL_MODELENDERGRADE,
                MODEL_MODELENDERGRADE_TEX,
            )),
        );
        m.insert(
            "alexsmobs:enderiophage_rocket",
            Arc::new(build_am_root(CUBE_8_SPEC, [16.0, 16.0])),
        );
        m.insert(
            "alexsmobs:fart",
            Arc::new(build_am_root(MODEL_MODELFART, MODEL_MODELFART_TEX)),
        );
        m.insert(
            "alexsmobs:flutter",
            Arc::new(build_am_root(MODEL_MODELFLUTTER, MODEL_MODELFLUTTER_TEX)),
        );
        m.insert(
            "alexsmobs:flying_fish",
            Arc::new(build_am_root(
                MODEL_MODELFLYINGFISH,
                MODEL_MODELFLYINGFISH_TEX,
            )),
        );
        m.insert(
            "alexsmobs:giant_squid",
            Arc::new(build_am_root(
                MODEL_MODELGIANTSQUID,
                MODEL_MODELGIANTSQUID_TEX,
            )),
        );
        m.insert(
            "alexsmobs:gust",
            Arc::new(build_am_root(MODEL_MODELGUSTER, MODEL_MODELGUSTER_TEX)),
        );
        m.insert(
            "alexsmobs:hammerhead_shark",
            Arc::new(build_am_root(
                MODEL_MODELHAMMERHEADSHARK,
                MODEL_MODELHAMMERHEADSHARK_TEX,
            )),
        );
        m.insert(
            "alexsmobs:hemolymph",
            Arc::new(build_am_root(CUBE_8_SPEC, [16.0, 16.0])),
        );
        m.insert(
            "alexsmobs:hummingbird",
            Arc::new(build_am_root(
                MODEL_MODELHUMMINGBIRD,
                MODEL_MODELHUMMINGBIRD_TEX,
            )),
        );
        m.insert(
            "alexsmobs:ice_shard",
            Arc::new(build_am_root(CUBE_8_SPEC, [16.0, 16.0])),
        );
        m.insert(
            "alexsmobs:komodo_dragon",
            Arc::new(build_am_root(
                MODEL_MODELKOMODODRAGON,
                MODEL_MODELKOMODODRAGON_TEX,
            )),
        );
        m.insert(
            "alexsmobs:laviathan",
            Arc::new(build_am_root(
                MODEL_MODELLAVIATHAN,
                MODEL_MODELLAVIATHAN_TEX,
            )),
        );
        m.insert(
            "alexsmobs:leafcutter_ant",
            Arc::new(build_am_root(
                MODEL_MODELLEAFCUTTERANT,
                MODEL_MODELLEAFCUTTERANT_TEX,
            )),
        );
        m.insert(
            "alexsmobs:lobster",
            Arc::new(build_am_root(MODEL_MODELLOBSTER, MODEL_MODELLOBSTER_TEX)),
        );
        m.insert(
            "alexsmobs:maned_wolf",
            Arc::new(build_am_root(
                MODEL_MODELMANEDWOLF,
                MODEL_MODELMANEDWOLF_TEX,
            )),
        );
        m.insert(
            "alexsmobs:mantis_shrimp",
            Arc::new(build_am_root(
                MODEL_MODELMANTISSHRIMP,
                MODEL_MODELMANTISSHRIMP_TEX,
            )),
        );
        m.insert(
            "alexsmobs:mimic_octopus",
            Arc::new(build_am_root(
                MODEL_MODELMIMICOCTOPUS,
                MODEL_MODELMIMICOCTOPUS_TEX,
            )),
        );
        m.insert(
            "alexsmobs:mimicube",
            Arc::new(build_am_root(MODEL_MODELMIMICUBE, MODEL_MODELMIMICUBE_TEX)),
        );
        m.insert(
            "alexsmobs:mud_ball",
            Arc::new(build_am_root(CUBE_8_SPEC, [16.0, 16.0])),
        );
        m.insert(
            "alexsmobs:mudskipper",
            Arc::new(build_am_root(
                MODEL_MODELMUDSKIPPER,
                MODEL_MODELMUDSKIPPER_TEX,
            )),
        );
        m.insert(
            "alexsmobs:mungus",
            Arc::new(build_am_root(MODEL_MODELMUNGUS, MODEL_MODELMUNGUS_TEX)),
        );
        m.insert(
            "alexsmobs:murmur",
            Arc::new(build_am_root(
                MODEL_MODELMURMURBODY,
                MODEL_MODELMURMURBODY_TEX,
            )),
        );
        m.insert(
            "alexsmobs:murmur_head",
            Arc::new(build_am_root(
                MODEL_MODELMURMURHEAD,
                MODEL_MODELMURMURHEAD_TEX,
            )),
        );
        m.insert(
            "alexsmobs:platypus",
            Arc::new(build_am_root(MODEL_MODELPLATYPUS, MODEL_MODELPLATYPUS_TEX)),
        );
        m.insert(
            "alexsmobs:pollen_ball",
            Arc::new(build_am_root(
                MODEL_MODELPOLLENBALL,
                MODEL_MODELPOLLENBALL_TEX,
            )),
        );
        m.insert(
            "alexsmobs:rain_frog",
            Arc::new(build_am_root(MODEL_MODELRAINFROG, MODEL_MODELRAINFROG_TEX)),
        );
        m.insert(
            "alexsmobs:rocky_roller",
            Arc::new(build_am_root(
                MODEL_MODELROCKYROLLER,
                MODEL_MODELROCKYROLLER_TEX,
            )),
        );
        m.insert(
            "alexsmobs:sand_shot",
            Arc::new(build_am_root(CUBE_8_SPEC, [16.0, 16.0])),
        );
        m.insert(
            "alexsmobs:seagull",
            Arc::new(build_am_root(MODEL_MODELSEAGULL, MODEL_MODELSEAGULL_TEX)),
        );
        m.insert(
            "alexsmobs:seal",
            Arc::new(build_am_root(MODEL_MODELSEAL, MODEL_MODELSEAL_TEX)),
        );
        m.insert(
            "alexsmobs:shark_tooth_arrow",
            Arc::new(build_am_root(CUBE_8_SPEC, [16.0, 16.0])),
        );
        m.insert(
            "alexsmobs:skreecher",
            Arc::new(build_am_root(
                MODEL_MODELSKREECHER,
                MODEL_MODELSKREECHER_TEX,
            )),
        );
        m.insert(
            "alexsmobs:skunk",
            Arc::new(build_am_root(MODEL_MODELSKUNK, MODEL_MODELSKUNK_TEX)),
        );
        m.insert(
            "alexsmobs:soul_vulture",
            Arc::new(build_am_root(
                MODEL_MODELSOULVULTURE,
                MODEL_MODELSOULVULTURE_TEX,
            )),
        );
        m.insert(
            "alexsmobs:spectre",
            Arc::new(build_am_root(MODEL_MODELSPECTRE, MODEL_MODELSPECTRE_TEX)),
        );
        m.insert(
            "alexsmobs:squid_grapple",
            Arc::new(build_am_root(
                MODEL_MODELSQUIDGRAPPLE,
                MODEL_MODELSQUIDGRAPPLE_TEX,
            )),
        );
        m.insert(
            "alexsmobs:straddleboard",
            Arc::new(build_am_root(
                MODEL_MODELSTRADDLEBOARD,
                MODEL_MODELSTRADDLEBOARD_TEX,
            )),
        );
        m.insert(
            "alexsmobs:stradpole",
            Arc::new(build_am_root(
                MODEL_MODELSTRADPOLE,
                MODEL_MODELSTRADPOLE_TEX,
            )),
        );
        m.insert(
            "alexsmobs:sugar_glider",
            Arc::new(build_am_root(
                MODEL_MODELSUGARGLIDER,
                MODEL_MODELSUGARGLIDER_TEX,
            )),
        );
        m.insert(
            "alexsmobs:sunbird",
            Arc::new(build_am_root(MODEL_MODELSUNBIRD, MODEL_MODELSUNBIRD_TEX)),
        );
        m.insert(
            "alexsmobs:tarantula_hawk",
            Arc::new(build_am_root(
                MODEL_MODELTARANTULAHAWK,
                MODEL_MODELTARANTULAHAWK_TEX,
            )),
        );
        m.insert(
            "alexsmobs:tendon_segment",
            Arc::new(build_am_root(CUBE_8_SPEC, [16.0, 16.0])),
        );
        m.insert(
            "alexsmobs:terrapin",
            Arc::new(build_am_root(MODEL_MODELTERRAPIN, MODEL_MODELTERRAPIN_TEX)),
        );
        m.insert(
            "alexsmobs:tossed_item",
            Arc::new(build_am_root(CUBE_8_SPEC, [16.0, 16.0])),
        );
        m.insert(
            "alexsmobs:toucan",
            Arc::new(build_am_root(MODEL_MODELTOUCAN, MODEL_MODELTOUCAN_TEX)),
        );
        m.insert(
            "alexsmobs:triops",
            Arc::new(build_am_root(MODEL_MODELTRIOPS, MODEL_MODELTRIOPS_TEX)),
        );
        m.insert(
            "alexsmobs:underminer",
            Arc::new(build_am_root(
                MODEL_MODELUNDERMINERDWARF,
                MODEL_MODELUNDERMINERDWARF_TEX,
            )),
        );
        m.insert(
            "alexsmobs:vine_lasso",
            Arc::new(build_am_root(CUBE_8_SPEC, [16.0, 16.0])),
        );
        m.insert(
            "alexsmobs:void_portal",
            Arc::new(build_am_root(CUBE_16_FLAT_SPEC, [16.0, 16.0])),
        );
        m.insert(
            "alexsmobs:void_worm",
            Arc::new(build_am_root(MODEL_MODELVOIDWORM, MODEL_MODELVOIDWORM_TEX)),
        );
        m.insert(
            "alexsmobs:void_worm_shot",
            Arc::new(build_am_root(
                MODEL_MODELVOIDWORMSHOT,
                MODEL_MODELVOIDWORMSHOT_TEX,
            )),
        );
        m
    });
    map.get(id).cloned()
}

pub fn body(m: &Mob) -> Option<(&'static str, &'static str)> {
    match m.kind.id.as_str() {
        "alexsmobs:alligator_snapping_turtle" => Some((
            "alexsmobs:alligator_snapping_turtle",
            "alexsmobs:entity/alligator_snapping_turtle",
        )),
        "alexsmobs:anaconda" => Some(("alexsmobs:anaconda", "alexsmobs:entity/anaconda")),
        "alexsmobs:banana_slug" => Some((
            "alexsmobs:banana_slug",
            "alexsmobs:entity/banana_slug/banana_slug_0",
        )),
        "alexsmobs:bone_serpent" => Some((
            "alexsmobs:bone_serpent",
            "alexsmobs:entity/bone_serpent_head",
        )),
        "alexsmobs:cachalot_echo" => Some((
            "alexsmobs:cachalot_echo",
            "alexsmobs:entity/cachalot/cachalot_whale",
        )),
        "alexsmobs:caiman" => Some(("alexsmobs:caiman", "alexsmobs:entity/caiman")),
        "alexsmobs:catfish" => Some(("alexsmobs:catfish", "alexsmobs:entity/catfish_large")),
        "alexsmobs:centipede_body" => Some((
            "alexsmobs:centipede_body",
            "alexsmobs:entity/cave_centipede",
        )),
        "alexsmobs:centipede_head" => Some((
            "alexsmobs:centipede_head",
            "alexsmobs:entity/cave_centipede",
        )),
        "alexsmobs:centipede_tail" => Some((
            "alexsmobs:centipede_tail",
            "alexsmobs:entity/cave_centipede",
        )),
        "alexsmobs:cockroach_egg" => Some((
            "alexsmobs:cockroach_egg",
            "alexsmobs:item/cockroach_ootheca",
        )),
        "alexsmobs:comb_jelly" => {
            Some(("alexsmobs:comb_jelly", "alexsmobs:entity/comb_jelly_blue"))
        }
        "alexsmobs:cosmaw" => Some(("alexsmobs:cosmaw", "alexsmobs:entity/cosmaw")),
        "alexsmobs:cosmic_cod" => Some(("alexsmobs:cosmic_cod", "alexsmobs:entity/cosmic_cod")),
        "alexsmobs:devils_hole_pupfish" => Some((
            "alexsmobs:devils_hole_pupfish",
            "alexsmobs:entity/devils_hole_pupfish",
        )),
        "alexsmobs:dropbear" => Some(("alexsmobs:dropbear", "alexsmobs:entity/dropbear")),
        "alexsmobs:emu_egg" => Some(("alexsmobs:emu_egg", "alexsmobs:item/emu_egg")),
        "alexsmobs:endergrade" => Some(("alexsmobs:endergrade", "alexsmobs:entity/endergrade")),
        "alexsmobs:enderiophage_rocket" => Some((
            "alexsmobs:enderiophage_rocket",
            "alexsmobs:item/enderiophage_rocket",
        )),
        "alexsmobs:fart" => Some(("alexsmobs:fart", "alexsmobs:entity/fart")),
        "alexsmobs:flutter" => Some(("alexsmobs:flutter", "alexsmobs:entity/flutter")),
        "alexsmobs:flying_fish" => {
            Some(("alexsmobs:flying_fish", "alexsmobs:entity/flying_fish_0"))
        }
        "alexsmobs:giant_squid" => Some(("alexsmobs:giant_squid", "alexsmobs:entity/giant_squid")),
        "alexsmobs:gust" => Some(("alexsmobs:gust", "alexsmobs:entity/guster")),
        "alexsmobs:hammerhead_shark" => Some((
            "alexsmobs:hammerhead_shark",
            "alexsmobs:entity/hammerhead_shark",
        )),
        "alexsmobs:hemolymph" => Some(("alexsmobs:hemolymph", "alexsmobs:entity/hemolymph")),
        "alexsmobs:hummingbird" => {
            Some(("alexsmobs:hummingbird", "alexsmobs:entity/hummingbird_0"))
        }
        "alexsmobs:ice_shard" => Some(("alexsmobs:ice_shard", "alexsmobs:entity/ice_shard")),
        "alexsmobs:komodo_dragon" => {
            Some(("alexsmobs:komodo_dragon", "alexsmobs:entity/komodo_dragon"))
        }
        "alexsmobs:laviathan" => Some(("alexsmobs:laviathan", "alexsmobs:entity/laviathan")),
        "alexsmobs:leafcutter_ant" => Some((
            "alexsmobs:leafcutter_ant",
            "alexsmobs:entity/leafcutter_ant",
        )),
        "alexsmobs:lobster" => Some(("alexsmobs:lobster", "alexsmobs:entity/lobster_red")),
        "alexsmobs:maned_wolf" => Some(("alexsmobs:maned_wolf", "alexsmobs:entity/maned_wolf")),
        "alexsmobs:mantis_shrimp" => Some((
            "alexsmobs:mantis_shrimp",
            "alexsmobs:entity/mantis_shrimp_0",
        )),
        "alexsmobs:mimic_octopus" => {
            Some(("alexsmobs:mimic_octopus", "alexsmobs:entity/mimic_octopus"))
        }
        "alexsmobs:mimicube" => Some(("alexsmobs:mimicube", "alexsmobs:entity/mimicube")),
        "alexsmobs:mud_ball" => Some(("alexsmobs:mud_ball", "alexsmobs:entity/mud_ball")),
        "alexsmobs:mudskipper" => Some(("alexsmobs:mudskipper", "alexsmobs:entity/mudskipper")),
        "alexsmobs:mungus" => Some(("alexsmobs:mungus", "alexsmobs:entity/mungus")),
        "alexsmobs:murmur" => Some(("alexsmobs:murmur", "alexsmobs:entity/murmur")),
        "alexsmobs:murmur_head" => Some(("alexsmobs:murmur_head", "alexsmobs:entity/murmur")),
        "alexsmobs:platypus" => Some(("alexsmobs:platypus", "alexsmobs:entity/platypus")),
        "alexsmobs:pollen_ball" => Some(("alexsmobs:pollen_ball", "alexsmobs:entity/pollen_ball")),
        "alexsmobs:rain_frog" => Some(("alexsmobs:rain_frog", "alexsmobs:entity/rain_frog_0")),
        "alexsmobs:rocky_roller" => {
            Some(("alexsmobs:rocky_roller", "alexsmobs:entity/rocky_roller"))
        }
        "alexsmobs:sand_shot" => Some(("alexsmobs:sand_shot", "alexsmobs:entity/sand_shot")),
        "alexsmobs:seagull" => Some(("alexsmobs:seagull", "alexsmobs:entity/seagull")),
        "alexsmobs:seal" => Some(("alexsmobs:seal", "alexsmobs:entity/seal/seal_arctic_0")),
        "alexsmobs:shark_tooth_arrow" => Some((
            "alexsmobs:shark_tooth_arrow",
            "alexsmobs:entity/shark_tooth_arrow",
        )),
        "alexsmobs:skreecher" => Some(("alexsmobs:skreecher", "alexsmobs:entity/skreecher")),
        "alexsmobs:skunk" => Some(("alexsmobs:skunk", "alexsmobs:entity/skunk")),
        "alexsmobs:soul_vulture" => Some((
            "alexsmobs:soul_vulture",
            "alexsmobs:entity/soul_vulture/soul_vulture",
        )),
        "alexsmobs:spectre" => Some(("alexsmobs:spectre", "alexsmobs:entity/spectre")),
        "alexsmobs:squid_grapple" => {
            Some(("alexsmobs:squid_grapple", "alexsmobs:entity/giant_squid"))
        }
        "alexsmobs:straddleboard" => {
            Some(("alexsmobs:straddleboard", "alexsmobs:entity/straddleboard"))
        }
        "alexsmobs:stradpole" => Some(("alexsmobs:stradpole", "alexsmobs:entity/stradpole")),
        "alexsmobs:sugar_glider" => {
            Some(("alexsmobs:sugar_glider", "alexsmobs:entity/sugar_glider"))
        }
        "alexsmobs:sunbird" => Some(("alexsmobs:sunbird", "alexsmobs:entity/sunbird")),
        "alexsmobs:tarantula_hawk" => Some((
            "alexsmobs:tarantula_hawk",
            "alexsmobs:entity/tarantula_hawk",
        )),
        "alexsmobs:tendon_segment" => Some((
            "alexsmobs:tendon_segment",
            "alexsmobs:entity/tendon_whip_claw",
        )),
        "alexsmobs:terrapin" => Some((
            "alexsmobs:terrapin",
            "alexsmobs:entity/terrapin/terrapin_black",
        )),
        "alexsmobs:tossed_item" => Some(("alexsmobs:tossed_item", "alexsmobs:item/pocket_sand")),
        "alexsmobs:toucan" => Some(("alexsmobs:toucan", "alexsmobs:entity/toucan/toucan_0")),
        "alexsmobs:triops" => Some(("alexsmobs:triops", "alexsmobs:entity/triops")),
        "alexsmobs:underminer" => {
            Some(("alexsmobs:underminer", "alexsmobs:entity/underminer_dwarf"))
        }
        "alexsmobs:vine_lasso" => Some(("alexsmobs:vine_lasso", "alexsmobs:entity/vine_lasso")),
        "alexsmobs:void_portal" => Some((
            "alexsmobs:void_portal",
            "alexsmobs:entity/void_worm/void_worm_shot_portal",
        )),
        "alexsmobs:void_worm" => Some((
            "alexsmobs:void_worm",
            "alexsmobs:entity/void_worm/void_worm_head",
        )),
        "alexsmobs:void_worm_shot" => Some((
            "alexsmobs:void_worm_shot",
            "alexsmobs:entity/void_worm/void_worm_shot",
        )),
        _ => None,
    }
}

pub fn setup_anim(m: &Mob, s: &State, p: &mut Poses) -> bool {
    if !is_pack3_citadel_type(&m.kind.id) {
        return false;
    }
    if super::alexsmobs_anims::apply_java_anim(m, s, p) {
        return true;
    }
    let walk_sp = s.speed;
    let walk_pos = s.pos;
    let age = s.age;
    face_target(
        p,
        s.y_rot,
        s.x_rot,
        2.0,
        &["head", "head_pivot", "neck", "neck2"],
    );

    // Continuous tail wave & antennae across all Pack 3 species
    let tail_amp = 0.4 + walk_sp * 0.6;
    for (idx, bone) in [
        "tail",
        "tail1",
        "tail2",
        "tail3",
        "tailFin",
        "tail_fin",
        "tail_tip",
        "leftTail",
        "rightTail",
        "leftTailEnd",
        "rightTailEnd",
    ]
    .iter()
    .enumerate()
    {
        swing(
            p,
            bone,
            0.36,
            0.24 + 0.03 * (idx % 4) as f32,
            false,
            -(idx as f32) * 0.75,
            0.0,
            age,
            tail_amp,
        );
    }
    for (la, ra) in [
        ("leftAntenna", "rightAntenna"),
        ("antenna_left", "antenna_right"),
    ] {
        walk(p, la, 0.35, 0.18, false, 0.0, 0.0, age, 1.0);
        walk(p, ra, 0.35, 0.18, true, 0.4, 0.0, age, 1.0);
    }

    match m.kind.id.as_str() {
        "alexsmobs:hummingbird"
        | "alexsmobs:seagull"
        | "alexsmobs:toucan"
        | "alexsmobs:sunbird"
        | "alexsmobs:tarantula_hawk"
        | "alexsmobs:sugar_glider"
        | "alexsmobs:soul_vulture"
        | "alexsmobs:spectre"
        | "alexsmobs:cosmaw" => {
            let spd = if m.kind.id == "alexsmobs:hummingbird" {
                1.4
            } else {
                0.55
            };
            for (lw, rw) in [
                ("left_wing", "right_wing"),
                ("leftWing", "rightWing"),
                ("wing_left", "wing_right"),
                ("wingL", "wingR"),
                ("left_wing1", "right_wing1"),
                ("left_wing2", "right_wing2"),
                ("left_wingtip", "right_wingtip"),
            ] {
                flap(p, lw, spd, 0.72, false, 0.0, 0.0, age, 1.0);
                flap(p, rw, spd, 0.72, true, 0.0, 0.0, age, 1.0);
            }
            for (ll, rl) in [
                ("left_leg", "right_leg"),
                ("leftLeg", "rightLeg"),
                ("legL", "legR"),
                ("leftFoot", "rightFoot"),
            ] {
                walk(p, ll, 0.45, 0.45, false, 0.0, 0.0, walk_pos, walk_sp);
                walk(p, rl, 0.45, 0.45, true, 0.0, 0.0, walk_pos, walk_sp);
            }
            bob(p, "body", 0.35, 0.3, false, age, 1.0);
        }
        "alexsmobs:catfish"
        | "alexsmobs:comb_jelly"
        | "alexsmobs:cosmic_cod"
        | "alexsmobs:devils_hole_pupfish"
        | "alexsmobs:flying_fish"
        | "alexsmobs:giant_squid"
        | "alexsmobs:hammerhead_shark"
        | "alexsmobs:mimic_octopus"
        | "alexsmobs:mudskipper"
        | "alexsmobs:stradpole"
        | "alexsmobs:triops"
        | "alexsmobs:void_worm"
        | "alexsmobs:bone_serpent" => {
            let swim_amp = 0.65 + walk_sp;
            swing(p, "body", 0.42, 0.16, false, 0.0, 0.0, age, swim_amp);
            for (lf, rf) in [
                ("left_fin", "right_fin"),
                ("leftFin", "rightFin"),
                ("finL", "finR"),
                ("left_pectoralFin", "right_pectoralFin"),
                ("left_pelvicFin", "right_pelvicFin"),
                ("leftTailFlipper", "rightTailFlipper"),
            ] {
                flap(p, lf, 0.48, 0.38, false, 0.0, 0.0, age, swim_amp);
                flap(p, rf, 0.48, 0.38, true, 0.0, 0.0, age, swim_amp);
            }
            for (idx, tent) in [
                "left_FrontTentacle",
                "right_FrontTentacle",
                "left_FrontMidTentacle",
                "right_FrontMidTentacle",
                "left_BackMidTentacle",
                "right_BackMidTentacle",
                "left_BackTentacle",
                "right_BackTentacle",
                "left_FrontTentacleEnd",
                "right_FrontTentacleEnd",
                "left_BackTentacleEnd",
                "right_BackTentacleEnd",
                "leftFrontArm1",
                "rightFrontArm1",
                "leftBackArm1",
                "rightBackArm1",
                "leftFrontArm2",
                "rightFrontArm2",
                "leftBackArm2",
                "rightBackArm2",
                "left_arm",
                "right_arm",
                "left_arm2",
                "right_arm2",
                "tentacle",
            ]
            .iter()
            .enumerate()
            {
                walk(
                    p,
                    tent,
                    0.38,
                    0.38,
                    idx % 2 == 1,
                    idx as f32 * 0.45,
                    0.0,
                    age,
                    0.8 + walk_sp,
                );
            }
            walk(p, "leftLegs", 0.55, 0.4, false, 0.0, 0.0, age, swim_amp);
            walk(p, "rightLegs", 0.55, 0.4, true, 0.0, 0.0, age, swim_amp);
        }
        _ => {
            // Walk ALL quadruped, biped, insect, crustacean, and centipede bone naming patterns
            for (ll, rl) in [
                ("left_leg", "right_leg"),
                ("leg_left", "leg_right"),
                ("leftLeg", "rightLeg"),
                ("legL", "legR"),
                ("leftFoot", "rightFoot"),
                ("left_foot", "right_foot"),
                ("legs_left", "legs_right"),
                ("leftLegs", "rightLegs"),
                ("legfrontL", "legfrontR"),
                ("legmidL", "legmidR"),
                ("legbackL", "legbackR"),
                ("legfront_left", "legfront_right"),
                ("legmid_left", "legmid_right"),
                ("legback_left", "legback_right"),
                ("leftLegBodyF", "rightLegBodyF"),
                ("leftLegBodyB", "rightLegBodyB"),
                ("leftLeg2BodyF", "rightLegBodyF2"),
                ("leftLeg2BodyB", "rightLegBodyB2"),
                ("leftLegTailF", "rightLegTailF"),
                ("leftLegTailB", "rightLegTailB"),
            ] {
                walk(p, ll, 0.5, 0.65, false, 0.0, 0.0, walk_pos, walk_sp);
                walk(p, rl, 0.5, 0.65, true, 0.0, 0.0, walk_pos, walk_sp);
            }
            for (la, ra) in [
                ("arm_left", "arm_right"),
                ("left_arm", "right_arm"),
                ("leftArm", "rightArm"),
                ("legs_front", "legs_back"),
                ("claws_left", "claws_right"),
            ] {
                walk(p, la, 0.5, 0.55, true, 0.0, 0.0, walk_pos, walk_sp);
                walk(p, ra, 0.5, 0.55, false, 0.0, 0.0, walk_pos, walk_sp);
            }
            walk(p, "arms", 0.45, 0.4, false, 0.0, 0.0, walk_pos, walk_sp);
            bob(p, "body", 0.3, 0.25, false, walk_pos, walk_sp);
        }
    }
    if m.anim.attack_anim > 0.0 || s.swing > 0.0 {
        let phase = (age * 0.45).sin();
        p.get("head")[3] += rad(phase * 18.0);
        for jaw in ["jaw", "bottomJaw", "bottom_jaw", "bottomjaw", "lowerJaw"] {
            p.get(jaw)[3] += rad(phase.abs() * 34.0);
        }
        for upper in ["topJaw", "top_jaw", "topjaw", "upperJaw"] {
            p.get(upper)[3] -= rad(phase.abs() * 18.0);
        }
        for arm in [
            "arm_left",
            "arm_right",
            "left_arm",
            "right_arm",
            "leftArm",
            "rightArm",
        ] {
            p.get(arm)[3] += rad(-phase * 35.0);
        }
    }
    true
}

/// Real overlay RenderLayers for Alex's Mobs Pack 2–4 entities (`LayerBasicGlow`, `LayerTigerEyes`,
/// `LayerCentipedeHeadEyes`, `LayerElephantOverlays`, `LayerEndergradeSaddle`, `LayerCrimsonMosquitoBlood`,
/// `LayerLeafcutterAntLeaf`, `LayerTusklinGear`, `LayerVoidWormGlow`, etc.).
/// Every texture path is verified against `horizon-mods/alexsmobs/assets/alexsmobs/textures/entity/`.
pub fn layers(m: &Mob) -> Vec<crate::mobs::render::Layer> {
    let mut out = Vec::new();
    let push = |out: &mut Vec<crate::mobs::render::Layer>,
                model: &'static str,
                tex: &'static str,
                full_bright: bool,
                bloom_pass: bool,
                translucent_eyes: bool,
                color: u32| {
        out.push(crate::mobs::render::Layer {
            model: model.into(),
            texture: tex.into(),
            color,
            full_bright,
            scroll: 0.0,
            bloom_pass,
            translucent_eyes,
        });
    };
    match m.kind.id.as_str() {
        "alexsmobs:void_worm" => push(
            &mut out,
            "alexsmobs:void_worm#main",
            "alexsmobs:entity/void_worm/void_worm_head_glow",
            true,
            true,
            true,
            0xFFFF_FFFF,
        ),
        "alexsmobs:void_worm_part" => {
            let tex = if m.extra.flag {
                "alexsmobs:entity/void_worm/void_worm_tail_glow"
            } else {
                "alexsmobs:entity/void_worm/void_worm_body_glow"
            };
            push(
                &mut out,
                "alexsmobs:void_worm_part#main",
                tex,
                true,
                true,
                true,
                0xFFFF_FFFF,
            );
        }
        "alexsmobs:soul_vulture" => {
            push(
                &mut out,
                "alexsmobs:soul_vulture#main",
                "alexsmobs:entity/soul_vulture/soul_vulture_glow",
                true,
                true,
                true,
                0xFFFF_FFFF,
            );
            let flame = match (m.age / 3) % 3 {
                0 => "alexsmobs:entity/soul_vulture/soul_vulture_flames_0",
                1 => "alexsmobs:entity/soul_vulture/soul_vulture_flames_1",
                _ => "alexsmobs:entity/soul_vulture/soul_vulture_flames_2",
            };
            push(
                &mut out,
                "alexsmobs:soul_vulture#main",
                flame,
                true,
                true,
                true,
                0xFFFF_FFFF,
            );
        }
        // `RenderWarpedMosco.WarpedMoscoGlowLayer`
        "alexsmobs:warped_mosco" => push(
            &mut out,
            "alexsmobs:warped_mosco#main",
            "alexsmobs:entity/warped_mosco_glow",
            true,
            true,
            true,
            0xFFFF_FFFF,
        ),
        // `RenderSunbird.LayerScorch`
        "alexsmobs:sunbird" => push(
            &mut out,
            "alexsmobs:sunbird#main",
            "alexsmobs:entity/sunbird_glow",
            true,
            true,
            true,
            0xFFFF_FFFF,
        ),
        // `RenderSpectre.SpectreMembraneLayer`
        "alexsmobs:spectre" => push(
            &mut out,
            "alexsmobs:spectre#main",
            "alexsmobs:entity/spectre_glow",
            true,
            false,
            true,
            0xCCFF_FFFF,
        ),
        // `RenderSkreecher.LayerScorch`
        "alexsmobs:skreecher" => push(
            &mut out,
            "alexsmobs:skreecher#main",
            "alexsmobs:entity/skreecher_glow",
            true,
            false,
            true,
            0xFFFF_FFFF,
        ),
        // `RenderCosmaw.LayerHeldItem` + glow
        "alexsmobs:cosmaw" => push(
            &mut out,
            "alexsmobs:cosmaw#main",
            "alexsmobs:entity/cosmaw_glow",
            true,
            false,
            true,
            0xFFFF_FFFF,
        ),
        // `RenderLaviathan.LayerOverlays`
        "alexsmobs:laviathan" => push(
            &mut out,
            "alexsmobs:laviathan#main",
            "alexsmobs:entity/laviathan_glow",
            true,
            true,
            true,
            0xFFFF_FFFF,
        ),
        "alexsmobs:enderiophage" => {
            let tex = match m.extra.variant {
                1 => "alexsmobs:entity/enderiophage_nether_glow",
                2 => "alexsmobs:entity/enderiophage_overworld_glow",
                _ => "alexsmobs:entity/enderiophage_glow",
            };
            push(
                &mut out,
                "alexsmobs:enderiophage#main",
                tex,
                true,
                false,
                true,
                0xFFFF_FFFF,
            );
        }
        // `RenderFarseer.LayerOverlay`
        "alexsmobs:farseer" => push(
            &mut out,
            "alexsmobs:farseer#main",
            "alexsmobs:entity/farseer/farseer_eye",
            true,
            false,
            true,
            0xFFFF_FFFF,
        ),
        "alexsmobs:tiger" => {
            let tex = if m.extra.variant == 1 {
                "alexsmobs:entity/tiger/tiger_white_eyes"
            } else if m.ai.target.is_some() {
                "alexsmobs:entity/tiger/tiger_angry_eyes"
            } else {
                "alexsmobs:entity/tiger/tiger_eyes"
            };
            push(
                &mut out,
                "alexsmobs:tiger#main",
                tex,
                true,
                false,
                true,
                0xFFFF_FFFF,
            );
        }
        "alexsmobs:centipede_head" => push(
            &mut out,
            "alexsmobs:centipede_head#main",
            "alexsmobs:entity/cave_centipede_eyes",
            true,
            false,
            true,
            0xFFFF_FFFF,
        ),
        // `RenderDropBear.EyeLayer`
        "alexsmobs:dropbear" => push(
            &mut out,
            "alexsmobs:dropbear#main",
            "alexsmobs:entity/dropbear_eyes",
            true,
            false,
            true,
            0xFFFF_FFFF,
        ),
        "alexsmobs:cosmic_cod" => push(
            &mut out,
            "alexsmobs:cosmic_cod#main",
            "alexsmobs:entity/cosmic_cod_eyes",
            true,
            false,
            true,
            0xFFFF_FFFF,
        ),
        "alexsmobs:flutter" => push(
            &mut out,
            "alexsmobs:flutter#main",
            "alexsmobs:entity/flutter_eyes",
            true,
            false,
            true,
            0xFFFF_FFFF,
        ),
        "alexsmobs:guster" => {
            let tex = if m.extra.variant == 2 {
                "alexsmobs:entity/guster_eye_soul"
            } else {
                "alexsmobs:entity/guster_eye"
            };
            push(
                &mut out,
                "alexsmobs:guster#main",
                tex,
                true,
                false,
                true,
                0xFFFF_FFFF,
            );
        }
        // `RenderMimicOctopus.OverlayLayer`
        "alexsmobs:mimic_octopus" => {
            push(
                &mut out,
                "alexsmobs:mimic_octopus#main",
                "alexsmobs:entity/mimic_octopus_eyes",
                true,
                false,
                true,
                0xFFFF_FFFF,
            );
            push(
                &mut out,
                "alexsmobs:mimic_octopus#main",
                "alexsmobs:entity/mimic_octopus_overlay",
                false,
                false,
                false,
                0xFFFF_FFFF,
            );
        }
        // `RenderCombJelly.RainbowLayer`
        "alexsmobs:comb_jelly" => {
            let rgb = crate::mobs::render::jeb_wool_rgb(m.age as f32);
            let col = 0xB800_0000 | (crate::mobs::render::abgr(rgb) & 0x00FF_FFFF);
            push(
                &mut out,
                "alexsmobs:comb_jelly#main",
                "alexsmobs:entity/comb_jelly_overlay",
                true,
                false,
                true,
                col,
            );
        }
        "alexsmobs:endergrade" if m.extra.saddled() => {
            push(
                &mut out,
                "alexsmobs:endergrade#main",
                "alexsmobs:entity/endergrade_saddle",
                false,
                false,
                false,
                0xFFFF_FFFF,
            );
        }
        // `RenderKomodoDragon.LayerSaddle`
        "alexsmobs:komodo_dragon" if m.extra.saddled() => {
            push(
                &mut out,
                "alexsmobs:komodo_dragon#main",
                "alexsmobs:entity/komodo_dragon_saddle",
                false,
                false,
                false,
                0xFFFF_FFFF,
            );
        }
        // `RenderBananaSlug.LayerSlime`
        "alexsmobs:banana_slug" => {
            push(
                &mut out,
                "alexsmobs:banana_slug#main",
                "alexsmobs:entity/banana_slug/banana_slug_0",
                false,
                false,
                true,
                0x55FF_FFFF,
            );
        }
        // `RenderBlueJay.LayerShiny`
        "alexsmobs:blue_jay" if m.extra.flag || m.extra.ints[0] > 0 => {
            push(
                &mut out,
                "alexsmobs:blue_jay#main",
                "alexsmobs:entity/blue_jay_shiny",
                true,
                false,
                true,
                0xCCFF_FFFF,
            );
        }
        // `RenderSeal.SealTearsLayer`
        "alexsmobs:seal" if m.extra.flag => {
            push(
                &mut out,
                "alexsmobs:seal#main",
                "alexsmobs:entity/seal/seal_arctic_0",
                false,
                false,
                true,
                0x55AA_DDFF,
            );
        }
        // `RenderStraddler.StradpoleLayer`
        "alexsmobs:straddler" if m.extra.ints[0] > 0 => {
            push(
                &mut out,
                "alexsmobs:straddler#main",
                "alexsmobs:entity/straddler",
                true,
                false,
                true,
                0x44FF_8844,
            );
        }
        // `RenderToucan.LayerGlint` / `LayerHeldItem`
        "alexsmobs:toucan" if m.extra.flag => {
            push(
                &mut out,
                "alexsmobs:toucan#main",
                "alexsmobs:entity/toucan/toucan_0",
                true,
                false,
                true,
                0x55FF_DD88,
            );
        }
        "alexsmobs:tusklin" => {
            if m.extra.saddled() {
                push(
                    &mut out,
                    "alexsmobs:tusklin#main",
                    "alexsmobs:entity/tusklin_saddle",
                    false,
                    false,
                    false,
                    0xFFFF_FFFF,
                );
            }
            if m.extra.flag2 {
                push(
                    &mut out,
                    "alexsmobs:tusklin#main",
                    "alexsmobs:entity/tusklin_hooves",
                    false,
                    false,
                    false,
                    0xFFFF_FFFF,
                );
            }
        }
        "alexsmobs:elephant" if m.extra.saddled() => {
            push(
                &mut out,
                "alexsmobs:elephant#main",
                "alexsmobs:entity/elephant/elephant_chest",
                false,
                false,
                false,
                0xFFFF_FFFF,
            );
        }
        "alexsmobs:leafcutter_ant" if m.extra.flag => {
            push(
                &mut out,
                "alexsmobs:leafcutter_ant#main",
                "alexsmobs:entity/leafcutter_ant_leaf_0",
                false,
                false,
                false,
                0xFFFF_FFFF,
            );
        }
        // `RenderBison.LayerSnow`
        "alexsmobs:bison" if m.extra.variant == 1 => {
            let tex = if m.is_baby() {
                "alexsmobs:entity/bison_baby_snowy"
            } else {
                "alexsmobs:entity/bison_snowy"
            };
            push(
                &mut out,
                "alexsmobs:bison#main",
                tex,
                false,
                false,
                false,
                0xFFFF_FFFF,
            );
        }
        // `RenderMoose.LayerSnow`
        "alexsmobs:moose" if m.extra.variant == 1 => {
            let tex = if m.extra.flag2 {
                "alexsmobs:entity/moose_snowy"
            } else {
                "alexsmobs:entity/moose_snowy_antlered"
            };
            push(
                &mut out,
                "alexsmobs:moose#main",
                tex,
                false,
                false,
                false,
                0xFFFF_FFFF,
            );
        }
        // `RenderAlligatorSnappingTurtle.AlligatorSnappingTurtleMossLayer`
        "alexsmobs:alligator_snapping_turtle" if m.extra.ints[0] > 0 || m.extra.variant > 0 => {
            push(
                &mut out,
                "alexsmobs:alligator_snapping_turtle#main",
                "alexsmobs:entity/alligator_snapping_turtle_moss",
                false,
                false,
                false,
                0xFFFF_FFFF,
            );
        }
        // `RenderFrilledShark.TeethLayer` + depressurized skin
        "alexsmobs:frilled_shark" => {
            push(
                &mut out,
                "alexsmobs:frilled_shark#main",
                "alexsmobs:entity/frilled_shark_teeth",
                false,
                false,
                false,
                0xFFFF_FFFF,
            );
            if !m.fluids.in_water {
                push(
                    &mut out,
                    "alexsmobs:frilled_shark#main",
                    "alexsmobs:entity/frilled_shark_depressurized",
                    false,
                    false,
                    false,
                    0xFFFF_FFFF,
                );
            }
        }
        // `RenderGiantSquid.LayerDepressurization`
        "alexsmobs:giant_squid" if !m.fluids.in_water => {
            push(
                &mut out,
                "alexsmobs:giant_squid#main",
                "alexsmobs:entity/giant_squid_depressurized",
                false,
                false,
                false,
                0xFFFF_FFFF,
            );
        }
        // `RenderBunfungus.LayerHeldItem` + sleeping overlay
        "alexsmobs:bunfungus" if m.extra.sitting => {
            push(
                &mut out,
                "alexsmobs:bunfungus#main",
                "alexsmobs:entity/bunfungus_sleeping",
                false,
                false,
                false,
                0xFFFF_FFFF,
            );
        }
        // `RenderPlatypus.FedoraLayer`
        "alexsmobs:platypus"
            if m.extra.flag
                || m.custom_name
                    .as_deref()
                    .is_some_and(|n| n.eq_ignore_ascii_case("perry")) =>
        {
            push(
                &mut out,
                "alexsmobs:platypus#main",
                "alexsmobs:entity/platypus_fedora",
                false,
                false,
                false,
                0xFFFF_FFFF,
            );
        }
        // `RenderRhinoceros.PotionLayer`
        "alexsmobs:rhinoceros" if m.extra.ints[1] > 0 || m.extra.flag => {
            push(
                &mut out,
                "alexsmobs:rhinoceros#main",
                "alexsmobs:entity/rhinoceros_potion",
                true,
                false,
                true,
                0xCCFF_FFFF,
            );
        }
        // `RenderSeagull.LayerHeldItem` + Wingull variant
        "alexsmobs:seagull"
            if m.custom_name
                .as_deref()
                .is_some_and(|n| n.eq_ignore_ascii_case("wingull")) =>
        {
            push(
                &mut out,
                "alexsmobs:seagull#main",
                "alexsmobs:entity/seagull_wingull",
                false,
                false,
                false,
                0xFFFF_FFFF,
            );
        }
        // `RenderMungus.MungusSackLayer` + `MungusMushroomLayer`
        "alexsmobs:mungus" => {
            push(
                &mut out,
                "alexsmobs:mungus#main",
                "alexsmobs:entity/mungus_sack",
                false,
                false,
                false,
                0xFFFF_FFFF,
            );
            if m.extra.flag2 {
                push(
                    &mut out,
                    "alexsmobs:mungus#main",
                    "alexsmobs:entity/mungus_beam_overlay",
                    true,
                    true,
                    true,
                    0xCCFF_FFFF,
                );
            }
        }
        // `RenderTerrapin.TurtleOverlayLayer`
        "alexsmobs:terrapin" => {
            let shell_tex = match (m.extra.variant as usize) % 6 {
                0 => "alexsmobs:entity/terrapin/overlay/terrapin_shell_pattern_0",
                1 => "alexsmobs:entity/terrapin/overlay/terrapin_shell_pattern_1",
                2 => "alexsmobs:entity/terrapin/overlay/terrapin_shell_pattern_2",
                3 => "alexsmobs:entity/terrapin/overlay/terrapin_shell_pattern_3",
                4 => "alexsmobs:entity/terrapin/overlay/terrapin_shell_pattern_4",
                _ => "alexsmobs:entity/terrapin/overlay/terrapin_shell_pattern_5",
            };
            let skin_tex = match ((m.extra.variant >> 3) as usize) % 4 {
                0 => "alexsmobs:entity/terrapin/overlay/terrapin_skin_pattern_0",
                1 => "alexsmobs:entity/terrapin/overlay/terrapin_skin_pattern_1",
                2 => "alexsmobs:entity/terrapin/overlay/terrapin_skin_pattern_2",
                _ => "alexsmobs:entity/terrapin/overlay/terrapin_skin_pattern_3",
            };
            push(
                &mut out,
                "alexsmobs:terrapin#main",
                shell_tex,
                false,
                false,
                false,
                0xFFFF_FFFF,
            );
            push(
                &mut out,
                "alexsmobs:terrapin#main",
                skin_tex,
                false,
                false,
                false,
                0xFFFF_FFFF,
            );
        }
        // `RenderCrocodile.CrownLayer`
        "alexsmobs:crocodile" if m.extra.tame => {
            push(
                &mut out,
                "alexsmobs:crocodile#main",
                "alexsmobs:entity/crocodile_crown",
                false,
                false,
                false,
                0xFFFF_FFFF,
            );
        }
        "alexsmobs:straddleboard" => {
            push(
                &mut out,
                "alexsmobs:straddleboard#main",
                "alexsmobs:entity/straddleboard_overlay",
                false,
                false,
                false,
                0xFFFF_FFFF,
            );
        }
        // `LayerMimicubeTexture` / `LayerMimicubeHeldItem` / `LayerMimicubeHelmet`:
        // translucent outer slime membrane + combat highlight when actively mimicking equipment
        "alexsmobs:mimicube" => {
            push(
                &mut out,
                "alexsmobs:mimicube#main",
                "alexsmobs:entity/mimicube_outer",
                false,
                false,
                true,
                0xA8FF_FFFF,
            );
            if m.ai.target.is_some() {
                push(
                    &mut out,
                    "alexsmobs:mimicube#main",
                    "alexsmobs:entity/mimicube",
                    true,
                    false,
                    true,
                    0x44CC_88FF,
                );
            }
        }
        // `LayerCockroachMaracas`: dancing maraca cockroach shimmer tint when holding maracas
        "alexsmobs:cockroach" if (m.extra.variant & 1) != 0 => {
            push(
                &mut out,
                "alexsmobs:cockroach#main",
                "alexsmobs:entity/cockroach",
                true,
                false,
                true,
                0x55FF_DD66,
            );
        }
        // `LayerKangarooArmor` / `LayerKangarooBaby`: armored combat kangaroo & joey pouch tint
        "alexsmobs:kangaroo" if m.extra.tame && (m.extra.ints[1] > 0 || m.extra.flag) => {
            let tint = if m.extra.ints[1] > 0 {
                0x66A0_C8FF
            } else {
                0x44FF_E2A8
            };
            push(
                &mut out,
                "alexsmobs:kangaroo#main",
                "alexsmobs:entity/kangaroo",
                false,
                false,
                true,
                tint,
            );
        }
        // `LayerAnteaterBaby` / `LayerAnteaterTongueItem`: peter variant / feeding highlight
        "alexsmobs:anteater" if m.extra.variant == 1 => {
            push(
                &mut out,
                "alexsmobs:anteater#main",
                "alexsmobs:entity/anteater_peter",
                false,
                false,
                false,
                0xFFFF_FFFF,
            );
        }
        // `LayerCachalotWhaleCapturedSquid`: albino / hunting overlay
        "alexsmobs:cachalot_whale" if m.extra.variant == 1 => {
            push(
                &mut out,
                "alexsmobs:cachalot_whale#main",
                "alexsmobs:entity/cachalot/cachalot_whale_albino",
                false,
                false,
                false,
                0xFFFF_FFFF,
            );
        }
        _ => {}
    }
    out
}
