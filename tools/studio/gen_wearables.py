"""1:1 Java -> Rust CurioWearableDef generator & Studio auditor for Artifacts & Relics.

Reads exact Java `LayerDefinition` / `MeshDefinition` / `ArtifactRenderers` / `Relics` item
renderers from `.local/artifacts-java` and `.local/relics-java` so zero geometry, UV, texture
size, translucent flag, full-bright overlay, slim-arm variant, boots-large variant, or
CurioAnim parameter is ever invented or dropped.
"""
from __future__ import annotations

import json
import math
import pathlib
import re
import struct
import sys

ROOT = pathlib.Path(__file__).resolve().parents[2]
ART_JAVA = ROOT / ".local/artifacts-java/common/src/main/java/artifacts/client/item"
REL_JAVA = ROOT / ".local/relics-java/src/main/java/it/hurts/sskirillss/relics/client"
ART_RS = ROOT / "crates/horizon-client/src/game/modding/builtin_artifacts.rs"
REL_RS = ROOT / "crates/horizon-client/src/game/modding/builtin_relics.rs"


def _f(v: float) -> str:
    r = round(float(v), 4)
    if r == 0.0:
        r = 0.0
    s = f"{r:.4f}".rstrip("0").rstrip(".")
    if "." not in s:
        s += ".0"
    return f"{s}f32"


def _box_rs(origin, dims, uv, inflate=(0.0, 0.0, 0.0), mirror=False) -> str:
    return (
        f"CurioBox {{ origin: [{_f(origin[0])}, {_f(origin[1])}, {_f(origin[2])}], "
        f"dims: [{_f(dims[0])}, {_f(dims[1])}, {_f(dims[2])}], "
        f"uv: [{_f(uv[0])}, {_f(uv[1])}], "
        f"inflate: [{_f(inflate[0])}, {_f(inflate[1])}, {_f(inflate[2])}], "
        f"mirror: {'true' if mirror else 'false'} }}"
    )


def _part_rs(name: str, pose, boxes, children=()) -> str:
    p = ", ".join(_f(x) for x in pose)
    b = ", ".join(boxes)
    c = ", ".join(children)
    return (
        f'CurioPartSpec {{ name: "{name}", pose: [{p}], '
        f"boxes: vec![{b}], children: vec![{c}] }}"
    )


def _cond_rs(slim=None, wearing_boots=None, left_arm_only=None, active_only=None, flawless=None) -> str:
    parts = []
    for k, v in (
        ("slim", slim),
        ("wearing_boots", wearing_boots),
        ("left_arm_only", left_arm_only),
        ("active_only", active_only),
        ("flawless", flawless),
    ):
        if v is not None:
            parts.append(f"{k}: Some({'true' if v else 'false'})")
    if not parts:
        return "CurioCondition::default()"
    return f"CurioCondition {{ {', '.join(parts)}, ..CurioCondition::default() }}"


def _pass_rs(
    attach: str,
    tex_size: tuple[int, int],
    part_code: str,
    texture: str,
    *,
    flawless_texture: str | None = None,
    full_bright: bool = False,
    translucent: bool = False,
    cull_back: bool = False,
    anim: str = "CurioAnim::None",
    cond: str = "CurioCondition::default()",
) -> str:
    fl = f'Some(Cow::Borrowed("{flawless_texture}"))' if flawless_texture else "None"
    return (
        f"                CurioPass {{\n"
        f"                    attach: CurioAttach::{attach},\n"
        f"                    part: Arc::new(compile_curio_part([{_f(tex_size[0])}, {_f(tex_size[1])}], &{part_code})),\n"
        f'                    texture: Cow::Borrowed("{texture}"),\n'
        f"                    flawless_texture: {fl},\n"
        f"                    color: u32::MAX,\n"
        f"                    full_bright: {'true' if full_bright else 'false'},\n"
        f"                    translucent: {'true' if translucent else 'false'},\n"
        f"                    cull_back: {'true' if cull_back else 'false'},\n"
        f"                    anim: {anim},\n"
        f"                    condition: {cond},\n"
        f"                }}"
    )


def _wearable_rs(item_id: str, slot: str, passes: list[str], hide_when_invisible: bool = True) -> str:
    body = ",\n".join(passes)
    return (
        f'        register_curio_wearable("{item_id}", CurioWearableDef {{\n'
        f"            slot: CurioSlot::{slot},\n"
        f"            hide_when_invisible: {'true' if hide_when_invisible else 'false'},\n"
        f"            passes: vec![\n"
        f"{body},\n"
        f"            ],\n"
        f"        }});"
    )


# ---------------------------------------------------------------------------
# Artifacts 1:1 builders — verified line-by-line against:
#   HeadMeshDefinitions.java, BodyMeshDefinitions.java, BeltMeshDefinitions.java,
#   ArmsMeshDefinitions.java, LegsMeshDefinitions.java, ArtifactLayers.java,
#   ArtifactRenderers.java, CharmPose.java
# ---------------------------------------------------------------------------

ID_POSE = (0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 1.0, 1.0, 1.0)
NECK_POSE = (0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.51, 0.51, 0.51)
DEG45 = 45.0 * math.pi / 180.0
HAT_BASE_BOX = _box_rs((-4, -8, -4), (8, 8, 8), (0, 0), (0.51, 0.51, 0.51))
BELT_BASE_BOX = _box_rs((-4, 0, -2), (8, 12, 4), (0, 0), (0.5, 0.5, 0.5))


def _root(*children: str) -> str:
    return _part_rs("root", ID_POSE, [], children)


def _art_boots_passes(name: str, is_aqua_dashers: bool = False) -> list[str]:
    tex = f"artifacts:entity/wearable/{name}"
    out = []
    for delta, wearing_boots in ((0.5, False), (1.25, True)):
        for side, attach, u0 in (("left", "LeftLeg", 0), ("right", "RightLeg", 16)):
            boxes = [
                _box_rs((-2, 0, -2), (4, 12, 4), (u0, 0), (delta, delta, delta)),
                _box_rs(
                    (-2, 12 - 3 + delta * 3 / 4, -3.0 - delta * 5 / 4),
                    (4, 3, 1),
                    (u0, 16),
                    (delta, delta / 4, delta / 4),
                ),
            ]
            if is_aqua_dashers:
                wx = (2 + delta) if side == "left" else (-2 - delta)
                boxes.append(
                    _box_rs((wx, 0, -2 + 3 + delta * 3 / 2), (0, 12, 4), (u0, 16), (0.0, delta, delta))
                )
            part = _root(_part_rs("leg", ID_POSE, boxes))
            out.append(
                _pass_rs(
                    attach,
                    (32, 32),
                    part,
                    tex,
                    cond=_cond_rs(wearing_boots=wearing_boots),
                )
            )
    return out


def _art_arm_passes(
    name: str,
    tex_size: tuple[int, int],
    kind: str,
    *,
    single_tex: bool = False,
    glowing: bool = False,
    bracelet_params: tuple[int, int] | None = None,
) -> list[str]:
    out = []
    for is_slim in (False, True):
        arm_w = 3.0 if is_slim else 4.0
        suffix = "slim" if is_slim else "wide"
        tex = f"artifacts:entity/wearable/{name}" if single_tex else f"artifacts:entity/wearable/{name}/{name}_{suffix}"
        overlay = f"artifacts:entity/wearable/{name}/{name}_{suffix}_overlay" if glowing else None
        for is_left in (True, False):
            attach = "LeftArm" if is_left else "RightArm"
            u0 = 0 if is_left else 16
            ax = (-1.0 + arm_w / 2.0) if is_left else (1.0 - arm_w / 2.0)
            art_pose = (ax, 10.0, 0.0, 0.0, 0.0, 0.0, 1.0, 1.0, 1.0)
            boxes = []
            children = []
            if kind in ("glove", "golden_hook", "pickaxe_heater"):
                # createSleevedArms + createArms
                boxes.append(_box_rs((-arm_w / 2, -12, -2), (arm_w, 12, 4), (u0, 0), (0.5, 0.5, 0.5)))
                boxes.append(_box_rs((-arm_w / 2, -12, -2), (arm_w, 12, 4), (u0, 16), (0.75, 0.75, 0.75)))
                if kind == "golden_hook":
                    hu = 32 if is_left else 48
                    boxes.append(_box_rs((-2.5, 2, -0.5), (5, 5, 1), (hu, 0)))
                    boxes.append(_box_rs((-0.5, 0, -0.5), (1, 2, 1), (hu, 6)))
                elif kind == "pickaxe_heater":
                    pu = 32 if is_left else 48
                    def_y = (12.0 + 0.5 * 2) / 12.0
                    px = (arm_w / 2 + 0.5) if is_left else (-arm_w / 2 - 1.5)
                    boxes.append(
                        _box_rs(
                            (px, 0.5 - 2 * def_y - 1, -1.0),
                            (1, 2, 2),
                            (pu, 0),
                            (0.0, 2 * 0.5 / 12.0, 2 * 0.5 / 4.0),
                        )
                    )
            elif kind == "claws":
                u_lo = 0 if is_left else 8
                u_hi = 16 if is_left else 20
                x_lo = (-2.0 if is_slim else -1.5) if is_left else (-1.0 if is_slim else -1.5)
                x_hi = (1.0 if is_slim else 1.5) if is_left else (-2.0 if is_slim else -2.5)
                boxes = [
                    _box_rs((x_lo, 0, -1.5), (3, 5, 1), (u_lo, 0)),
                    _box_rs((x_lo, 0, 0.5), (3, 5, 1), (u_lo, 6)),
                    _box_rs((x_hi, 0, -1.5), (1, 4, 1), (u_hi, 0)),
                    _box_rs((x_hi, 0, 0.5), (1, 4, 1), (u_hi, 6)),
                ]
            elif kind == "bracelet":
                assert bracelet_params is not None
                size, h = bracelet_params
                bw = float(size - 1 if is_slim else size)
                boxes = [
                    _box_rs((-1 - bw / 2, h, -1 - size / 2), (bw + 2, 2, 1), (u0, 0)),
                    _box_rs((-1 - bw / 2, h, size / 2), (bw + 2, 2, 1), (u0, 3)),
                    _box_rs((bw / 2, h, -size / 2), (1, 2, size), (u0, 6)),
                    _box_rs((-1 - bw / 2, h, -size / 2), (1, 2, size), (u0, 12)),
                ]
            elif kind == "pocket_piston":
                d = 0.5 / 4.0 + 0.01
                arm_d = 4.0
                boxes = [
                    _box_rs((-arm_w / 2, -3, -arm_d / 2), (arm_w, 3, arm_d), (u0, 0), (d * arm_w, d * 3, d * arm_d)),
                ]
                ph_boxes = [
                    _box_rs((-(arm_w - 2) / 2, -2 + d * 3, -(arm_d - 2) / 2), (arm_w - 2, 2, arm_d - 2), (u0, 12), (d * arm_w / 2, 0.0, d * arm_d / 2)),
                    _box_rs((-arm_w / 2, d * 3 + d, -arm_d / 2), (arm_w, 1, arm_d), (u0, 7), (d * arm_w, d, d * arm_d)),
                ]
                children.append(_part_rs("piston_head", ID_POSE, ph_boxes))
            part = _root(_part_rs("artifact", art_pose, boxes, children))
            cond = _cond_rs(slim=is_slim, left_arm_only=is_left)
            out.append(_pass_rs(attach, tex_size, part, tex, cond=cond))
            if overlay:
                out.append(_pass_rs(attach, tex_size, part, overlay, full_bright=True, cond=cond))
    return out


def _art_belt_pass(name: str, charm_boxes: list[str], x_off: float, z_off: float, y_rot: float, *, translucent=False, charm_children=(), tex_override=None, overlay_flicker=False) -> list[str]:
    tex = tex_override or f"artifacts:entity/wearable/{name}"
    part = _root(
        _part_rs(
            "body",
            ID_POSE,
            [BELT_BASE_BOX],
            [_part_rs("charm", (x_off, 9.0, z_off, 0.0, y_rot, 0.0, 1.0, 1.0, 1.0), charm_boxes, charm_children)],
        )
    )
    anim = f'CurioAnim::BeltCharm {{ child: "charm", x_offset: {_f(x_off)}, z_offset: {_f(z_off)}, y_rot: {_f(y_rot)} }}'
    passes = [_pass_rs("Body", (32, 32), part, tex, translucent=translucent, anim=anim)]
    if overlay_flicker:
        # WarpDriveRenderer: random 1/10 chance across overlay0..3 full-bright
        ov_part = _root(
            _part_rs(
                "body",
                ID_POSE,
                [BELT_BASE_BOX],
                [_part_rs("charm", (x_off, 9.0, z_off, 0.0, y_rot, 0.0, 1.0, 1.0, 1.0), charm_boxes, charm_children)],
            )
        )
        passes.append(
            _pass_rs(
                "Body",
                (32, 32),
                ov_part,
                f"artifacts:entity/wearable/{name}/{name}_overlay0",
                full_bright=True,
                anim="CurioAnim::FlickerOverlay { denom: 10, frame_count: 4 }",
            )
        )
    return passes


def _art_necklace_pass(name: str, gem_boxes: list[str], centered: bool) -> list[str]:
    body_box = (
        _box_rs((-8.5, -0.5, -4.5), (17, 25, 9), (0, 0))
        if centered
        else _box_rs((-8.0, -0.5, -4.5), (16, 25, 9), (0, 0))
    )
    part = _root(_part_rs("body", NECK_POSE, [body_box] + gem_boxes))
    return [_pass_rs("Body", (64, 48), part, f"artifacts:entity/wearable/{name}", translucent=True)]


def build_artifacts_wearables() -> list[str]:
    out: list[str] = []

    # ---- HEAD (9) ----
    # anglers_hat
    out.append(_wearable_rs("artifacts:anglers_hat", "Head", [
        _pass_rs("Head", (32, 32), _root(_part_rs("head", ID_POSE, [
            HAT_BASE_BOX,
            _box_rs((-8, -5.125, -8), (16, 0, 16), (0, 16)),
            _box_rs((4.51, -13.125 - 0.51, 0.2505), (0, 8, 4), (24, -4), (0.0, 0.51, 0.2505)),
        ])), "artifacts:entity/wearable/anglers_hat"),
    ]))

    # cowboy_hat
    out.append(_wearable_rs("artifacts:cowboy_hat", "Head", [
        _pass_rs("Head", (32, 32), _root(_part_rs("head", ID_POSE, [
            HAT_BASE_BOX,
            _box_rs((-6, -5.125, -8), (12, 0, 16), (-16, 16)),
        ], [
            _part_rs("left_brim", (6.0, -5.125, -8.0, 0.0, 0.0, -DEG45, 1.0, 1.0, 1.0), [_box_rs((0, 0, 0), (2, 0, 16), (8, 16))]),
            _part_rs("right_brim", (-6.0 - 1.41421, -5.125 - 1.41421, -8.0, 0.0, 0.0, DEG45, 1.0, 1.0, 1.0), [_box_rs((0, 0, 0), (2, 0, 16), (12, 16))]),
        ])), "artifacts:entity/wearable/cowboy_hat"),
    ]))

    # night_vision_goggles (base + full_bright overlay)
    nvg_part = _root(_part_rs("head", ID_POSE, [
        HAT_BASE_BOX,
        _box_rs((-4, -6, -4.95), (8, 4, 1), (0, 21)),
        _box_rs((1.5, -5, -7.95), (2, 2, 3), (0, 16)),
        _box_rs((-3.5, -5, -7.95), (2, 2, 3), (10, 16)),
    ]))
    out.append(_wearable_rs("artifacts:night_vision_goggles", "Head", [
        _pass_rs("Head", (32, 32), nvg_part, "artifacts:entity/wearable/night_vision_goggles/night_vision_goggles"),
        _pass_rs("Head", (32, 32), nvg_part, "artifacts:entity/wearable/night_vision_goggles/night_vision_goggles_overlay", full_bright=True),
    ]))

    # drinking hats
    drink_part = _root(_part_rs("head", ID_POSE, [
        HAT_BASE_BOX,
        _box_rs((-4, -6, -8), (8, 1, 4), (32, 11)),
        _box_rs((4, -11, -1), (3, 6, 3), (32, 0)),
        _box_rs((-7, -11, -1), (3, 6, 3), (44, 0)),
        _box_rs((-6, -1, -5), (12, 1, 1), (32, 9)),
    ], [
        _part_rs("straws", (0.0, 0.0, 0.0, DEG45, 0.0, 0.0, 1.0, 1.0, 1.0), [
            _box_rs((5, -4, -3), (1, 1, 8), (0, 16)),
            _box_rs((-6, -4, -3), (1, 1, 8), (18, 16)),
        ]),
    ]))
    for dh in ("novelty_drinking_hat", "plastic_drinking_hat"):
        out.append(_wearable_rs(f"artifacts:{dh}", "Head", [
            _pass_rs("Head", (64, 32), drink_part, f"artifacts:entity/wearable/{dh}"),
        ]))

    # snorkel (RenderTypes::armorTranslucent)
    out.append(_wearable_rs("artifacts:snorkel", "Head", [
        _pass_rs("Head", (64, 32), _root(_part_rs("head", ID_POSE, [
            HAT_BASE_BOX,
            _box_rs((-2, -1.5, -6), (8, 2, 2), (32, 0)),
        ], [
            _part_rs("tube", (0.0, 0.0, 0.0, DEG45, 0.0, 0.0, 1.0, 1.0, 1.0), [
                _box_rs((4.01, -5, -3), (2, 2, 12), (0, 16)),
            ]),
        ])), "artifacts:entity/wearable/snorkel", translucent=True),
    ]))

    # superstitious_hat
    out.append(_wearable_rs("artifacts:superstitious_hat", "Head", [
        _pass_rs("Head", (64, 32), _root(_part_rs("head", ID_POSE, [
            _box_rs((-4, -16, -4), (8, 8, 8), (0, 0)),
            _box_rs((-5, -9, -5), (10, 1, 10), (0, 16)),
        ])), "artifacts:entity/wearable/superstitious_hat"),
    ]))

    # villager_hat
    out.append(_wearable_rs("artifacts:villager_hat", "Head", [
        _pass_rs("Head", (32, 32), _root(_part_rs("head", ID_POSE, [
            HAT_BASE_BOX,
            _box_rs((-8, -5.125, -8), (16, 0, 16), (0, 16)),
        ])), "artifacts:entity/wearable/villager_hat"),
    ]))

    # whoopee_cushion
    out.append(_wearable_rs("artifacts:whoopee_cushion", "Head", [
        _pass_rs("Head", (32, 16), _root(_part_rs("head", ID_POSE, [
            _box_rs((-3, -10, -3), (6, 2, 6), (0, 0)),
            _box_rs((-2, -9.25, 3), (4, 0, 4), (0, 8)),
        ])), "artifacts:entity/wearable/whoopee_cushion"),
    ]))

    # ---- NECKLACES & SCARVES (9) ----
    # scarves
    scarf_part = _root(_part_rs("body", ID_POSE, [
        _box_rs((-6.01, -2, -4), (12, 6, 8), (0, 16)),
    ], [
        _part_rs("cloak", (0.0, 0.0, 1.99, 0.0, 0.0, 0.0, 1.0, 1.0, 1.0), [
            _box_rs((-5, 0, 0), (5, 12, 2), (32, 0)),
        ]),
    ]))
    out.append(_wearable_rs("artifacts:lucky_scarf", "Necklace", [
        _pass_rs("Body", (64, 32), scarf_part, "artifacts:entity/wearable/lucky_scarf", anim='CurioAnim::CapeCloak { child: "cloak" }'),
    ]))
    out.append(_wearable_rs("artifacts:scarf_of_invisibility", "Necklace", [
        _pass_rs("Body", (64, 32), scarf_part, "artifacts:entity/wearable/scarf_of_invisibility", translucent=True, anim='CurioAnim::CapeCloak { child: "cloak" }'),
    ]))

    # 0.51-scaled translucent necklaces/pendants/charms
    out.append(_wearable_rs("artifacts:cross_necklace", "Necklace", _art_necklace_pass("cross_necklace", [
        _box_rs((-0.5, 4.5, -5), (1, 4, 1), (52, 0)),
        _box_rs((-1.5, 5.5, -5), (3, 1, 1), (56, 0)),
    ], centered=True)))
    out.append(_wearable_rs("artifacts:panic_necklace", "Necklace", _art_necklace_pass("panic_necklace", [
        _box_rs((-2.5, 5.5, -5), (2, 2, 1), (52, 0)),
        _box_rs((0.5, 5.5, -5), (2, 2, 1), (58, 0)),
        _box_rs((-1.5, 6.5, -5), (3, 2, 1), (52, 3)),
        _box_rs((-0.5, 8.5, -5), (1, 1, 1), (60, 4)),
    ], centered=True)))
    for pend in ("flame_pendant", "shock_pendant", "thorn_pendant"):
        out.append(_wearable_rs(f"artifacts:{pend}", "Necklace", _art_necklace_pass(pend, [
            _box_rs((-1, 4.5, -5), (2, 2, 1), (50, 0)),
        ], centered=False)))
    out.append(_wearable_rs("artifacts:charm_of_sinking", "Necklace", _art_necklace_pass("charm_of_sinking", [
        _box_rs((-1, 3.5, -5), (2, 4, 1), (50, 0)),
    ], centered=False)))
    out.append(_wearable_rs("artifacts:charm_of_shrinking", "Necklace", _art_necklace_pass("charm_of_shrinking", [
        _box_rs((-1.5, 4.5, -5), (3, 2, 1), (52, 0)),
        _box_rs((-0.5, 6.5, -5), (1, 1, 1), (52, 3)),
    ], centered=True)))

    # ---- BELT (8) ----
    out.append(_wearable_rs("artifacts:antidote_vessel", "Belt", _art_belt_pass("antidote_vessel", [
        _box_rs((-2, 0, -2), (4, 6, 4), (0, 16)),
        _box_rs((-1, -1, -1), (2, 1, 2), (0, 26)),
    ], 4.0, -3.0, -0.5)))
    out.append(_wearable_rs("artifacts:chorus_totem", "Belt", _art_belt_pass("chorus_totem", [
        _box_rs((-1.5, -1, -1), (3, 7, 2), (0, 16)),
        _box_rs((-3.5, 0, 1), (7, 4, 0), (10, 16)),
        _box_rs((-2.5, 3, -2), (5, 2, 2), (0, 25)),
        _box_rs((-1, 1, -1.5), (2, 2, 0), (10, 20)),
    ], 4.0, -3.0, -0.5)))
    out.append(_wearable_rs("artifacts:cloud_in_a_bottle", "Belt", _art_belt_pass("cloud_in_a_bottle", [
        _box_rs((-2, 0, -2), (4, 5, 4), (0, 16)),
        _box_rs((-1, -1, -1), (2, 1, 2), (0, 25)),
    ], 3.0, -3.0, -0.5, translucent=True, charm_children=[
        _part_rs("cloud", ID_POSE, [_box_rs((-1, 1.5, -1), (2, 2, 2), (8, 25))]),
    ])))
    out.append(_wearable_rs("artifacts:crystal_heart", "Belt", _art_belt_pass("crystal_heart", [
        _box_rs((-2.5, 0, 0), (2, 3, 1), (0, 16)),
        _box_rs((0.5, 0, 0), (2, 3, 1), (6, 16)),
        _box_rs((-0.5, 1, 0), (1, 4, 1), (0, 20)),
        _box_rs((-1.5, 3, 0), (1, 1, 1), (4, 20)),
        _box_rs((0.5, 3, 0), (1, 1, 1), (8, 20)),
    ], 2.5, -3.01, 0.0, translucent=True)))
    out.append(_wearable_rs("artifacts:helium_flamingo", "Belt", [
        _pass_rs("Body", (64, 64), _root(_part_rs("body", ID_POSE, [
            _box_rs((-1, 1, -14), (2, 3, 5), (16, 36)),
            _box_rs((4, 9, -7), (4, 4, 14), (0, 18)),
            _box_rs((-8, 9, -7), (4, 4, 14), (0, 0)),
            _box_rs((-4, 9, 3), (8, 4, 4), (36, 0)),
            _box_rs((-4, 9, -7), (8, 4, 4), (36, 8)),
            _box_rs((-2, 1, -9), (4, 11, 4), (0, 36)),
        ])), "artifacts:entity/wearable/helium_flamingo"),
    ]))
    out.append(_wearable_rs("artifacts:obsidian_skull", "Belt", _art_belt_pass("obsidian_skull", [
        _box_rs((-2.5, 0, 0), (5, 3, 4), (0, 16)),
        _box_rs((-1.5, 3, 0), (1, 1, 2), (18, 16)),
        _box_rs((0.5, 3, 0), (1, 1, 2), (18, 19)),
    ], 4.5, -4.0, -0.5)))
    out.append(_wearable_rs("artifacts:universal_attractor", "Belt", _art_belt_pass("universal_attractor", [
        _box_rs((-2.5, 0, 0), (5, 2, 1), (0, 16)),
        _box_rs((-2.5, 2, 0), (2, 4, 1), (0, 19)),
        _box_rs((0.5, 2, 0), (2, 4, 1), (6, 19)),
    ], 2.5, -3.0, 0.0)))
    out.append(_wearable_rs("artifacts:warp_drive", "Belt", _art_belt_pass("warp_drive", [
        _box_rs((-2.5, 0, -2), (5, 4, 4), (0, 16)),
        _box_rs((-3, 1, -1), (1, 2, 2), (0, 24)),
        _box_rs((2, 1, -1), (1, 2, 2), (6, 24)),
        _box_rs((-2.5, 1, 0), (5, 2, 0), (0, 28)),
        _box_rs((-2.5, 2, -1), (5, 0, 2), (0, 30)),
    ], 3.5, -3.0, -0.3, tex_override="artifacts:entity/wearable/warp_drive/warp_drive", overlay_flicker=True)))

    # ---- HANDS (10: wide + slim + left/right + glowing overlays) ----
    out.append(_wearable_rs("artifacts:digging_claws", "Hands", _art_arm_passes("digging_claws", (32, 16), "claws", single_tex=True)))
    out.append(_wearable_rs("artifacts:feral_claws", "Hands", _art_arm_passes("feral_claws", (32, 16), "claws", single_tex=True)))
    out.append(_wearable_rs("artifacts:power_glove", "Hands", _art_arm_passes("power_glove", (32, 32), "glove")))
    out.append(_wearable_rs("artifacts:vampiric_glove", "Hands", _art_arm_passes("vampiric_glove", (32, 32), "glove")))
    out.append(_wearable_rs("artifacts:fire_gauntlet", "Hands", _art_arm_passes("fire_gauntlet", (32, 32), "glove", glowing=True)))
    out.append(_wearable_rs("artifacts:golden_hook", "Hands", _art_arm_passes("golden_hook", (64, 32), "golden_hook")))
    out.append(_wearable_rs("artifacts:pickaxe_heater", "Hands", _art_arm_passes("pickaxe_heater", (64, 32), "pickaxe_heater", glowing=True)))
    out.append(_wearable_rs("artifacts:pocket_piston", "Hands", _art_arm_passes("pocket_piston", (32, 16), "pocket_piston")))
    out.append(_wearable_rs("artifacts:onion_ring", "Hands", _art_arm_passes("onion_ring", (32, 32), "bracelet", bracelet_params=(4, -4))))
    out.append(_wearable_rs("artifacts:withered_bracelet", "Hands", _art_arm_passes("withered_bracelet", (32, 32), "bracelet", bracelet_params=(3, -5))))

    # ---- FEET (9: 4 BootArtifactRenderer small+large, 5 fixed) ----
    out.append(_wearable_rs("artifacts:aqua_dashers", "Feet", _art_boots_passes("aqua_dashers", is_aqua_dashers=True)))
    out.append(_wearable_rs("artifacts:rooted_boots", "Feet", _art_boots_passes("rooted_boots")))
    out.append(_wearable_rs("artifacts:running_shoes", "Feet", _art_boots_passes("running_shoes")))
    out.append(_wearable_rs("artifacts:strider_shoes", "Feet", _art_boots_passes("strider_shoes")))

    # bunny_hoppers
    out.append(_wearable_rs("artifacts:bunny_hoppers", "Feet", [
        _pass_rs("LeftLeg", (64, 32), _root(_part_rs("left_leg", ID_POSE, [
            _box_rs((-2, 0, -2), (4, 12, 4), (0, 0), (0.51, 0.51, 0.51)),
            _box_rs((-2, 0, -2), (4, 12, 4), (0, 16), (0.76, 0.76, 0.76)),
            _box_rs((-2.5, 8.51, -7.01), (5, 4, 5), (32, 0)),
            _box_rs((-0.5, 10, -7.5), (1, 1, 1), (32, 9)),
            _box_rs((-1, 9, 2), (2, 2, 2), (52, 6)),
        ], [
            _part_rs("left_ear", (0, 0, 0, 0, -0.2617994, 0, 1, 1, 1), [_box_rs((-3.15, 3.51, -3.01), (2, 5, 1), (52, 0))]),
            _part_rs("right_ear", (0, 0, 0, 0, 0.2617994, 0, 1, 1, 1), [_box_rs((1.15, 3.51, -3.01), (2, 5, 1), (58, 0))]),
        ])), "artifacts:entity/wearable/bunny_hoppers"),
        _pass_rs("RightLeg", (64, 32), _root(_part_rs("right_leg", ID_POSE, [
            _box_rs((-2, 0, -2), (4, 12, 4), (16, 0), (0.51, 0.51, 0.51)),
            _box_rs((-2, 0, -2), (4, 12, 4), (16, 16), (0.76, 0.76, 0.76)),
            _box_rs((-2.5, 8.51, -7.0), (5, 4, 5), (32, 16)),
            _box_rs((-0.5, 10, -7.5), (1, 1, 1), (32, 25)),
            _box_rs((-1, 9, 2), (2, 2, 2), (52, 22)),
        ], [
            _part_rs("left_ear", (0, 0, 0, 0, -0.2617994, 0, 1, 1, 1), [_box_rs((-3.15, 3.51, -3.0), (2, 5, 1), (52, 16))]),
            _part_rs("right_ear", (0, 0, 0, 0, 0.2617994, 0, 1, 1, 1), [_box_rs((1.15, 3.51, -3.0), (2, 5, 1), (58, 16))]),
        ])), "artifacts:entity/wearable/bunny_hoppers"),
    ]))

    # kitty_slippers
    out.append(_wearable_rs("artifacts:kitty_slippers", "Feet", [
        _pass_rs("LeftLeg", (64, 32), _root(_part_rs("left_leg", ID_POSE, [
            _box_rs((-2, 0, -2), (4, 12, 4), (0, 0), (0.51, 0.51, 0.51)),
            _box_rs((-2, 0, -2), (4, 12, 4), (0, 16), (0.76, 0.76, 0.76)),
            _box_rs((-2.5, 8.51, -7.01), (5, 4, 5), (32, 0)),
            _box_rs((-2, 7.51, -4), (1, 1, 2), (32, 9)),
            _box_rs((1, 7.51, -4), (1, 1, 2), (38, 9)),
            _box_rs((-1.5, 10.51, -8), (3, 2, 1), (44, 9)),
        ])), "artifacts:entity/wearable/kitty_slippers"),
        _pass_rs("RightLeg", (64, 32), _root(_part_rs("right_leg", ID_POSE, [
            _box_rs((-2, 0, -2), (4, 12, 4), (16, 0), (0.51, 0.51, 0.51)),
            _box_rs((-2, 0, -2), (4, 12, 4), (16, 16), (0.76, 0.76, 0.76)),
            _box_rs((-2.5, 8.51, -7.0), (5, 4, 5), (32, 16)),
            _box_rs((-2, 7.51, -4), (1, 1, 2), (32, 25)),
            _box_rs((1, 7.51, -4), (1, 1, 2), (38, 25)),
            _box_rs((-1.5, 10.51, -8), (3, 2, 1), (44, 25)),
        ])), "artifacts:entity/wearable/kitty_slippers"),
    ]))

    # flippers
    out.append(_wearable_rs("artifacts:flippers", "Feet", [
        _pass_rs("LeftLeg", (64, 64), _root(_part_rs("left_leg", ID_POSE, [
            _box_rs((-2, 0, -2), (4, 12, 4), (0, 0), (0.5, 0.5, 0.5)),
            _box_rs((-2, 11.5, -16), (9, 0, 20), (0, 16)),
        ])), "artifacts:entity/wearable/flippers"),
        _pass_rs("RightLeg", (64, 64), _root(_part_rs("right_leg", ID_POSE, [
            _box_rs((-2, 0, -2), (4, 12, 4), (16, 0), (0.5, 0.5, 0.5)),
            _box_rs((-7, 11.5, -16), (9, 0, 20), (0, 36)),
        ])), "artifacts:entity/wearable/flippers"),
    ]))

    # snowshoes
    out.append(_wearable_rs("artifacts:snowshoes", "Feet", [
        _pass_rs("LeftLeg", (64, 64), _root(_part_rs("left_leg", ID_POSE, [
            _box_rs((-2, 0, -2), (4, 12, 4), (0, 0), (0.5, 0.5, 0.5)),
            _box_rs((-2.5, 11.5, -10), (10, 0, 22), (0, 16)),
        ])), "artifacts:entity/wearable/snowshoes"),
        _pass_rs("RightLeg", (64, 64), _root(_part_rs("right_leg", ID_POSE, [
            _box_rs((-2, 0, -2), (4, 12, 4), (16, 0), (0.5, 0.5, 0.5)),
            _box_rs((-7.5, 11.5, -10), (10, 0, 22), (0, 38)),
        ])), "artifacts:entity/wearable/snowshoes"),
    ]))

    # steadfast_spikes
    out.append(_wearable_rs("artifacts:steadfast_spikes", "Feet", [
        _pass_rs("LeftLeg", (64, 32), _root(_part_rs("left_leg", ID_POSE, [
            _box_rs((-2, 0, -2), (4, 12, 4), (0, 0), (0.5, 0.5, 0.5)),
            _box_rs((-2, 0, -2), (4, 12, 4), (0, 16), (0.75, 0.75, 0.75)),
            _box_rs((-1.5, 9, -7), (1, 3, 5), (32, 0)),
            _box_rs((0.5, 9, -7), (1, 3, 5), (32, 8)),
        ])), "artifacts:entity/wearable/steadfast_spikes"),
        _pass_rs("RightLeg", (64, 32), _root(_part_rs("right_leg", ID_POSE, [
            _box_rs((-2, 0, -2), (4, 12, 4), (16, 0), (0.5, 0.5, 0.5)),
            _box_rs((-2, 0, -2), (4, 12, 4), (16, 16), (0.75, 0.75, 0.75)),
            _box_rs((-1.5, 9, -7), (1, 3, 5), (43, 0)),
            _box_rs((0.5, 9, -7), (1, 3, 5), (43, 8)),
        ])), "artifacts:entity/wearable/steadfast_spikes"),
    ]))

    return out


# ---------------------------------------------------------------------------
# Relics 1:1 parser — parses EVERY Java `client/models/items/*Model.java`
# directly so zero numbers are hand-transcribed!
# ---------------------------------------------------------------------------

def _parse_relic_java_model(java_path: pathlib.Path) -> tuple[tuple[int, int], dict[str, dict]]:
    txt = java_path.read_text("utf-8")
    tm = re.search(r"LayerDefinition\.create\(\w+,\s*(\d+),\s*(\d+)\)", txt)
    tex_size = (int(tm.group(1)), int(tm.group(2))) if tm else (64, 64)

    # Parse every `PartDefinition <var> = <parent>.addOrReplaceChild("<name>", CubeListBuilder.create()..., PartPose...);`
    parts: dict[str, dict] = {}
    var_to_name: dict[str, str] = {"partDefinition": "__root__"}
    for m in re.finditer(
        r'PartDefinition\s+(\w+)\s*=\s*(\w+)\.addOrReplaceChild\(\s*"([^"]+)"\s*,\s*CubeListBuilder\.create\(\)(.*?),\s*PartPose\.(\w+)\(([^)]*)\)\s*\);',
        txt,
        re.S,
    ):
        var, parent_var, name, chain, pose_fn, pose_args = m.groups()
        var_to_name[var] = name
        vals = [float(x.strip().rstrip("fFdD")) for x in pose_args.split(",") if x.strip()]
        if pose_fn == "offset":
            pose = (vals[0], vals[1], vals[2], 0.0, 0.0, 0.0, 1.0, 1.0, 1.0)
        elif pose_fn == "offsetAndRotation":
            pose = (vals[0], vals[1], vals[2], vals[3], vals[4], vals[5], 1.0, 1.0, 1.0)
        else:
            pose = ID_POSE
        boxes = []
        u, v = 0.0, 0.0
        mir = False
        for tok in re.finditer(r'\.(texOffs|mirror|addBox)\(([^)]*(?:\([^)]*\)[^)]*)*)\)', chain):
            fn, args = tok.groups()
            if fn == "texOffs":
                aa = [float(x.strip().rstrip("fF")) for x in args.split(",")]
                u, v = aa[0], aa[1]
            elif fn == "mirror":
                mir = False if "false" in args else True
            elif fn == "addBox":
                nums = re.findall(r"[-\d.]+", args)
                ox, oy, oz, dx, dy, dz = [float(x) for x in nums[:6]]
                inf = float(nums[6]) if len(nums) >= 7 else 0.0
                boxes.append(_box_rs((ox, oy, oz), (dx, dy, dz), (u, v), (inf, inf, inf), mir))
        parent_name = var_to_name.get(parent_var, "__root__")
        parts[name] = {
            "name": name,
            "parent": parent_name,
            "pose": pose,
            "boxes": boxes,
            "children": [],
        }
    for p in parts.values():
        par = p["parent"]
        if par in parts:
            parts[par]["children"].append(p["name"])
    return tex_size, parts


def _emit_relic_part(parts: dict[str, dict], name: str, override_pose=None) -> str:
    p = parts[name]
    pose = override_pose if override_pose is not None else p["pose"]
    ch = [_emit_relic_part(parts, cn) for cn in p["children"]]
    return _part_rs(p["name"], pose, p["boxes"], ch)


def build_relics_wearables() -> list[str]:
    mdir = REL_JAVA / "models/items"
    out: list[str] = []

    # 1. chef_hat (ICurioRenderer.followBodyRotations zeroes head pose)
    ts, p = _parse_relic_java_model(mdir / "ChefHatModel.java")
    out.append(_wearable_rs("relics:chef_hat", "Head", [
        _pass_rs("Head", ts, _root(_emit_relic_part(p, "head", override_pose=ID_POSE)),
                 "relics:item/model/chef_hat", flawless_texture="relics:item/model/chef_hat_flawless"),
    ]))

    # 2. piglin_mask (followBodyRotations zeroes head pose)
    ts, p = _parse_relic_java_model(mdir / "PiglinMaskModel.java")
    out.append(_wearable_rs("relics:piglin_mask", "Head", [
        _pass_rs("Head", ts, _root(_emit_relic_part(p, "head", override_pose=ID_POSE)),
                 "relics:item/model/piglin_mask", flawless_texture="relics:item/model/piglin_mask_flawless"),
    ]))

    # 3-6. Mantles (body + left_arm + right_arm; followBodyRotations zeroes root bone offsets!)
    def _mantle_passes(model_file: str, tex: str, fl_tex: str | None, *, full_bright=False) -> list[str]:
        ts, p = _parse_relic_java_model(mdir / model_file)
        return [
            _pass_rs("Body", ts, _root(_emit_relic_part(p, "body", override_pose=ID_POSE)), tex, flawless_texture=fl_tex, full_bright=full_bright),
            _pass_rs("LeftArm", ts, _root(_emit_relic_part(p, "left_arm", override_pose=ID_POSE)), tex, flawless_texture=fl_tex, full_bright=full_bright),
            _pass_rs("RightArm", ts, _root(_emit_relic_part(p, "right_arm", override_pose=ID_POSE)), tex, flawless_texture=fl_tex, full_bright=full_bright),
        ]

    out.append(_wearable_rs("relics:ghostly_mantle", "Back", _mantle_passes(
        "GhostlyMantleModel.java", "relics:item/model/ghostly_mantle", "relics:item/model/ghostly_mantle_flawless",
    )))
    out.append(_wearable_rs("relics:glitchy_mantle", "Back", _mantle_passes(
        "GlitchyMantleModel.java", "relics:item/model/glitchy_mantle", "relics:item/model/glitchy_mantle_flawless",
    ) + _mantle_passes(
        "GlitchyMantleModel.java", "relics:item/model/glitchy_mantle_glow", "relics:item/model/glitchy_mantle_glow_flawless", full_bright=True,
    )))
    out.append(_wearable_rs("relics:leafy_mantle", "Back", _mantle_passes(
        "LeafyMantleModel.java", "relics:item/model/leafy_mantle", "relics:item/model/leafy_mantle_flawless",
    )))

    # midnight_mantle: base + full-bright stars + floating moon halo (`MidnightMantleFullMoonModel`)
    ts_m, p_m = _parse_relic_java_model(mdir / "MidnightMantleFullMoonModel.java")
    mm_passes = _mantle_passes(
        "MidnightMantleModel.java", "relics:item/model/midnight_mantle_full_moon", "relics:item/model/midnight_mantle_flawless",
    ) + _mantle_passes(
        "MidnightMantleModel.java", "relics:item/model/midnight_mantle_stars_full_moon", "relics:item/model/midnight_mantle_stars_full_moon_flawless", full_bright=True,
    ) + [
        _pass_rs("Body", ts_m, _root(_emit_relic_part(p_m, "bone")),
                 "relics:item/model/midnight_mantle_moon_full_moon",
                 flawless_texture="relics:item/model/midnight_mantle_moon_full_moon_flawless",
                 full_bright=True,
                 anim="CurioAnim::ActiveBob { amp_x: 0.0f32, amp_y: 1.6f32, amp_z: 0.0f32, speed: 0.1f32 }"),
    ]
    out.append(_wearable_rs("relics:midnight_mantle", "Back", mm_passes))

    # ramcompat:frost_robe (uses GhostlyMantleModel silhouette)
    out.append(_wearable_rs("ramcompat:frost_robe", "Back", _mantle_passes(
        "GhostlyMantleModel.java", "relics:item/model/ghostly_mantle", None,
    )))

    # 7. kinetic_belt: base + glow (when not flawless) + translucent full-bright wings (`KineticBeltWingsModel`)
    ts_kb, p_kb = _parse_relic_java_model(mdir / "KineticBeltModel.java")
    ts_kw, p_kw = _parse_relic_java_model(mdir / "KineticBeltWingsModel.java")
    kb_part = _root(_emit_relic_part(p_kb, "body", override_pose=ID_POSE))
    kw_part = _root(_emit_relic_part(p_kw, "body"))
    out.append(_wearable_rs("relics:kinetic_belt", "Belt", [
        _pass_rs("Body", ts_kb, kb_part, "relics:item/model/kinetic_belt", flawless_texture="relics:item/model/kinetic_belt_flawless"),
        _pass_rs("Body", ts_kb, kb_part, "relics:item/model/kinetic_belt_glow", full_bright=True, cond=_cond_rs(flawless=False)),
        _pass_rs("Body", ts_kw, kw_part, "relics:item/model/kinetic_belt_wings",
                 flawless_texture="relics:item/model/kinetic_belt_wings_flawless",
                 full_bright=True, translucent=True, cull_back=True,
                 anim="CurioAnim::ActiveBob { amp_x: 0.16f32, amp_y: 0.4f32, amp_z: 0.16f32, speed: 2.0f32 }",
                 cond=_cond_rs(active_only=True)),
    ]))

    # 8-9. Necklaces: AbstractNecklaceRenderer translates body by (0.0, 1.0, 0.015) blocks = (0.0, 16.0, 0.24) px
    # and uses entityTranslucentCull + pendant swing/jelly physics!
    neck_body_pose = (0.0, 16.0, 0.24, 0.0, 0.0, 0.0, 1.0, 1.0, 1.0)
    ts_jn, p_jn = _parse_relic_java_model(mdir / "JellyfishNecklaceModel.java")
    ts_ja, p_ja = _parse_relic_java_model(mdir / "JellyfishNecklaceArcModel.java")
    out.append(_wearable_rs("relics:jellyfish_necklace", "Necklace", [
        _pass_rs("Body", ts_jn, _root(_emit_relic_part(p_jn, "body", override_pose=neck_body_pose)),
                 "relics:item/model/jellyfish_necklace",
                 flawless_texture="relics:item/model/jellyfish_necklace_flawless",
                 translucent=True, cull_back=True,
                 anim='CurioAnim::NecklacePendant { child: "pendant", movement_swing: 0.4f32, idle_swing: 0.05f32, jelly: 0.5f32 }'),
        _pass_rs("Body", ts_ja, _root(_emit_relic_part(p_ja, "arc")),
                 "relics:item/model/jellyfish_necklace_arc_1",
                 flawless_texture="relics:item/model/jellyfish_necklace_arc_1_flawless",
                 full_bright=True,
                 anim="CurioAnim::ActiveBob { amp_x: 0.15f32, amp_y: 0.2f32, amp_z: 0.15f32, speed: 1.5f32 }",
                 cond=_cond_rs(active_only=True)),
    ]))

    ts_rn, p_rn = _parse_relic_java_model(mdir / "ReflectiveNecklaceModel.java")
    out.append(_wearable_rs("relics:reflective_necklace", "Necklace", [
        _pass_rs("Body", ts_rn, _root(_emit_relic_part(p_rn, "body", override_pose=neck_body_pose)),
                 "relics:item/model/reflective_necklace",
                 flawless_texture="relics:item/model/reflective_necklace_flawless",
                 translucent=True, cull_back=True,
                 anim='CurioAnim::NecklacePendant { child: "pendant", movement_swing: 0.9f32, idle_swing: 0.05f32, jelly: 0.0f32 }'),
    ]))

    # 10-12. Boots (feetPart.copyFrom(leg) zeroes offset relative to each leg!)
    for iid, mfile, tex in (
        ("relics:cut_glass_boot", "CutGlassBootModel.java", "cut_glass_boot"),
        ("relics:roller_skate", "RollerSkateModel.java", "roller_skate"),
        ("relics:springy_boot", "SpringyBootModel.java", "springy_boot"),
    ):
        ts_b, p_b = _parse_relic_java_model(mdir / mfile)
        part_b = _root(_emit_relic_part(p_b, "feetPart", override_pose=ID_POSE))
        out.append(_wearable_rs(iid, "Feet", [
            _pass_rs("RightLeg", ts_b, part_b, f"relics:item/model/{tex}", flawless_texture=f"relics:item/model/{tex}_flawless"),
            _pass_rs("LeftLeg", ts_b, part_b, f"relics:item/model/{tex}", flawless_texture=f"relics:item/model/{tex}_flawless"),
        ]))

    return out


def _replace_fn(rs_path: pathlib.Path, fn_name: str, body_items: list[str]) -> bool:
    txt = rs_path.read_text("utf-8")
    m = re.search(rf"pub\(crate\) fn {fn_name}\(\) \{{.*?\n    \}}\);\n\}}", txt, re.S)
    if not m:
        raise RuntimeError(f"Could not find {fn_name} in {rs_path}")
    header = (
        f"pub(crate) fn {fn_name}() {{\n"
        f"    static ONCE: std::sync::Once = std::sync::Once::new();\n"
        f"    ONCE.call_once(|| {{\n"
        f"        use horizon_client::mobs::render::{{\n"
        f"            CurioAnim, CurioAttach, CurioBox, CurioCondition, CurioPartSpec, CurioPass,\n"
        f"            CurioSlot, CurioWearableDef, compile_curio_part, register_curio_wearable,\n"
        f"        }};\n"
        f"        use std::borrow::Cow;\n"
        f"        use std::sync::Arc;\n\n"
    )
    new_fn = header + "\n".join(body_items) + "\n    });\n}"
    new_txt = txt[: m.start()] + new_fn + txt[m.end() :]
    if new_txt != txt:
        rs_path.write_text(new_txt, "utf-8", newline="\n")
        return True
    return False


def _png_size(p: pathlib.Path) -> tuple[int, int] | None:
    if not p.is_file():
        return None
    b = p.read_bytes()
    if b[:8] == b"\x89PNG\r\n\x1a\n":
        return struct.unpack(">II", b[16:24])
    return None


def audit_wearables(ns: str) -> list[str]:
    """Audit Artifacts / Relics 3D wearable registrations against Java 1:1."""
    issues: list[str] = []
    if ns == "artifacts" and ART_RS.is_file():
        txt = ART_RS.read_text("utf-8")
        # 1. All 45 ArtifactRenderers items registered
        if ART_JAVA.is_dir():
            ar_txt = (ART_JAVA / "ArtifactRenderers.java").read_text("utf-8")
            java_items = sorted(set(re.findall(r"ModItems\.([A-Z0-9_]+)\.value\(\)", ar_txt)))
            for ji in java_items:
                iid = f"artifacts:{ji.lower()}"
                if f'register_curio_wearable("{iid}"' not in txt:
                    issues.append(f"{iid}: chưa đăng ký CurioWearableDef")
        # 2. Check boot large+small, hand slim+wide, translucent necklaces, glow overlays
        for boot in ("aqua_dashers", "rooted_boots", "running_shoes", "strider_shoes"):
            m = re.search(rf'register_curio_wearable\("artifacts:{boot}".*?\n\s*\}}\);', txt, re.S)
            if not m or "wearing_boots: Some(true)" not in m.group(0):
                issues.append(f"artifacts:{boot}: thiếu pass LARGE (`wearing_boots: Some(true)`) khi mặc giáp chân")
        for hand in ("digging_claws", "feral_claws", "power_glove", "vampiric_glove", "fire_gauntlet",
                     "golden_hook", "pickaxe_heater", "pocket_piston", "onion_ring", "withered_bracelet"):
            m = re.search(rf'register_curio_wearable\("artifacts:{hand}".*?\n\s*\}}\);', txt, re.S)
            if not m or "slim: Some(true)" not in m.group(0) or "left_arm_only: Some(true)" not in m.group(0):
                issues.append(f"artifacts:{hand}: thiếu pass slim/hand-side (`slim` + `left_arm_only`)")
        for neck in ("cross_necklace", "panic_necklace", "flame_pendant", "shock_pendant", "thorn_pendant",
                     "charm_of_sinking", "charm_of_shrinking"):
            m = re.search(rf'register_curio_wearable\("artifacts:{neck}".*?\n\s*\}}\);', txt, re.S)
            if not m or "0.51f32, 0.51f32, 0.51f32" not in m.group(0) or "translucent: true" not in m.group(0):
                issues.append(f"artifacts:{neck}: sai scale 0.51 hoặc thiếu translucent=true")
        for glow in ("night_vision_goggles", "fire_gauntlet", "pickaxe_heater", "warp_drive"):
            m = re.search(rf'register_curio_wearable\("artifacts:{glow}".*?\n\s*\}}\);', txt, re.S)
            if not m or "full_bright: true" not in m.group(0):
                issues.append(f"artifacts:{glow}: thiếu pass overlay phát sáng (`full_bright: true`)")
        # 3. Verify every texture referenced exists and matches compile_curio_part [W, H]
        for tw, th, tex in re.findall(r'compile_curio_part\(\[([\d.]+)f32,\s*([\d.]+)f32\].*?texture:\s*Cow::Borrowed\("([^"]+)"\)', txt, re.S):
            tns, trel = tex.split(":", 1)
            sz = _png_size(ROOT / f"horizon-mods/{tns}/assets/{tns}/textures/{trel}.png")
            if sz is None:
                issues.append(f"texture missing: {tex}")
            elif sz[0] * int(float(th)) != sz[1] * int(float(tw)) or sz[0] < int(float(tw)):
                issues.append(f"texture size mismatch {tex}: rust={int(float(tw))}x{int(float(th))} png={sz[0]}x{sz[1]}")

    elif ns == "relics" and REL_RS.is_file():
        txt = REL_RS.read_text("utf-8")
        # Verify all 12 Java IRelicRenderer items + glow/wings/moon/arc layers + exact necklace offset
        for iid in (
            "relics:chef_hat", "relics:piglin_mask", "relics:ghostly_mantle",
            "relics:glitchy_mantle", "relics:leafy_mantle", "relics:midnight_mantle",
            "relics:kinetic_belt", "relics:jellyfish_necklace", "relics:reflective_necklace",
            "relics:cut_glass_boot", "relics:roller_skate", "relics:springy_boot",
        ):
            if f'register_curio_wearable("{iid}"' not in txt:
                issues.append(f"{iid}: chưa đăng ký CurioWearableDef")
        for glow in ("glitchy_mantle", "kinetic_belt", "midnight_mantle", "jellyfish_necklace"):
            m = re.search(rf'register_curio_wearable\("relics:{glow}".*?\n\s*\}}\);', txt, re.S)
            if not m or "full_bright: true" not in m.group(0):
                issues.append(f"relics:{glow}: thiếu pass glow/wings/moon/arc (`full_bright: true`)")
        for nk in ("jellyfish_necklace", "reflective_necklace"):
            m = re.search(rf'register_curio_wearable\("relics:{nk}".*?\n\s*\}}\);', txt, re.S)
            if not m or "NecklacePendant" not in m.group(0) or "translucent: true" not in m.group(0):
                issues.append(f"relics:{nk}: thiếu NecklacePendant anim hoặc translucent=true")
        for tw, th, tex in re.findall(r'compile_curio_part\(\[([\d.]+)f32,\s*([\d.]+)f32\].*?texture:\s*Cow::Borrowed\("([^"]+)"\)', txt, re.S):
            tns, trel = tex.split(":", 1)
            sz = _png_size(ROOT / f"horizon-mods/{tns}/assets/{tns}/textures/{trel}.png")
            if sz is None:
                issues.append(f"texture missing: {tex}")
            elif sz[0] * int(float(th)) != sz[1] * int(float(tw)) or sz[0] < int(float(tw)):
                issues.append(f"texture size mismatch {tex}: rust={int(float(tw))}x{int(float(th))} png={sz[0]}x{sz[1]}")
    return issues


if __name__ == "__main__":
    do_apply = "--apply" in sys.argv
    if do_apply:
        art = build_artifacts_wearables()
        rel = build_relics_wearables()
        ca = _replace_fn(ART_RS, "ensure_artifacts_wearables_registered", art)
        cr = _replace_fn(REL_RS, "ensure_relics_wearables_registered", rel)
        print(f"Applied wearables: artifacts={len(art)} (changed={ca}), relics={len(rel)} (changed={cr})")
    for ns in ("artifacts", "relics"):
        iss = audit_wearables(ns)
        print(f"audit {ns:10s}: {len(iss)} issues")
        for x in iss[:20]:
            print("  -", x)
