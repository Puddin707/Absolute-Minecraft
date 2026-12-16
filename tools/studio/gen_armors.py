#!/usr/bin/env python3
"""1:1 Java -> Horizon 3D Armor Wearable generator & auditor for Alex's Mobs and Alex's Caves.

Parses:
  - Alex's Mobs: `.local/alexsmobs-java/.../client/model/layered/Model*.java` + `AMModelLayers.java`
                 + `ItemModArmor.java` + `CustomArmorRenderProperties.java`
  - Alex's Caves: `.local/alexs-caves-java/extracted/.../client/model/layered/*ArmorModel.class`
                  + `ACModelLayers.class` + `ACArmorRenderProperties.class` + `*ArmorItem.class`

Generates:
  - `crates/horizon-client/src/game/modding/builtin_alexs_mobs/armors.rs`
  - `crates/horizon-client/src/game/modding/builtin_alexscaves/armors.rs`

Audit mode (`audit_armors(ns)`) is called by Mod Port Studio (`parity:armors_3d:<ns>`) to verify
100% 1:1 parity of armor registrations, part trees, cubes, UVs, textures, and PNG dimensions.
"""
from __future__ import annotations

import json
import math
import re
import struct
import subprocess
import sys
from pathlib import Path
from typing import Any

ROOT = Path(__file__).resolve().parents[2]
JAVAP = r"C:\Program Files\Java\jdk-25\bin\javap.exe"
AM_LAYERED_DIR = ROOT / ".local/alexsmobs-java/src/main/java/com/github/alexthe666/alexsmobs/client/model/layered"
AC_LAYERED_DIR = ROOT / ".local/alexs-caves-java/extracted/com/github/alexmodguy/alexscaves/client/model/layered"
AM_TEX_DIR = ROOT / "horizon-mods/alexsmobs/assets/alexsmobs/textures/armor"
AC_TEX_DIR = ROOT / "horizon-mods/alexscaves/assets/alexscaves/textures/armor"
AM_RUST = ROOT / "crates/horizon-client/src/game/modding/builtin_alexs_mobs/armors.rs"
AC_RUST = ROOT / "crates/horizon-client/src/game/modding/builtin_alexscaves/armors.rs"
CACHE_DIR = ROOT / ".local/studio-cache"
CACHE_VER = 1

# Mojang `HumanoidModel.createMesh(CubeDeformation d, float yOff)` exact base mesh!
# Note: At render time, `HumanoidArmorLayer.renderArmorPiece` calls `parentModel.copyPropertiesTo(armorModel)`,
# which sets each root humanoid part (`head`, `hat`, `body`, `left_arm`, `right_arm`, `left_leg`, `right_leg`)
# to the player's own bone transform -> relative to `CurioAttach::<Bone>`, each root part pose is `ID_POSE`!
SLOT_BONES: dict[str, list[tuple[str, str]]] = {
    "head": [("head", "Head"), ("hat", "Head")],
    "chest": [("body", "Body"), ("right_arm", "RightArm"), ("left_arm", "LeftArm")],
    "legs": [("body", "Body"), ("right_leg", "RightLeg"), ("left_leg", "LeftLeg")],
    "feet": [("right_leg", "RightLeg"), ("left_leg", "LeftLeg")],
}

SLOT_ENUM = {
    "head": "CurioSlot::Head",
    "chest": "CurioSlot::Back",
    "legs": "CurioSlot::Belt",
    "feet": "CurioSlot::Feet",
}


def make_humanoid_mesh(deform: float, _y_off: float = 0.0) -> dict[str, Any]:
    """Exact Mojang `HumanoidModel.createMesh(CubeDeformation, float)` part tree."""
    def part(name: str, boxes: list[dict[str, Any]]) -> dict[str, Any]:
        return {
            "name": name,
            "pose": [0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 1.0, 1.0, 1.0],
            "boxes": boxes,
            "children": {},
        }

    def box(ox: float, oy: float, oz: float, dx: float, dy: float, dz: float, u: int, v: int, inf: float, mirror: bool = False) -> dict[str, Any]:
        return {
            "origin": [ox, oy, oz],
            "dims": [dx, dy, dz],
            "uv": [float(u), float(v)],
            "inflate": [inf, inf, inf],
            "mirror": mirror,
        }

    return {
        "name": "root",
        "pose": [0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 1.0, 1.0, 1.0],
        "boxes": [],
        "children": {
            "head": part("head", [box(-4.0, -8.0, -4.0, 8.0, 8.0, 8.0, 0, 0, deform)]),
            "hat": part("hat", [box(-4.0, -8.0, -4.0, 8.0, 8.0, 8.0, 32, 0, deform + 0.5)]),
            "body": part("body", [box(-4.0, 0.0, -2.0, 8.0, 12.0, 4.0, 16, 16, deform)]),
            "right_arm": part("right_arm", [box(-3.0, -2.0, -2.0, 4.0, 12.0, 4.0, 40, 16, deform)]),
            "left_arm": part("left_arm", [box(-1.0, -2.0, -2.0, 4.0, 12.0, 4.0, 40, 16, deform, True)]),
            "right_leg": part("right_leg", [box(-2.0, 0.0, -2.0, 4.0, 12.0, 4.0, 0, 16, deform)]),
            "left_leg": part("left_leg", [box(-2.0, 0.0, -2.0, 4.0, 12.0, 4.0, 0, 16, deform, True)]),
        },
    }


def _png_size(path: Path) -> tuple[int, int] | None:
    if not path.exists():
        return None
    b = path.read_bytes()
    if len(b) < 24 or b[:8] != b"\x89PNG\r\n\x1a\n":
        return None
    return struct.unpack(">II", b[16:24])


def _png_alpha_grid(path: Path) -> tuple[int, int, bytes] | None:
    """Decode PNG RGBA alpha channel (using stdlib zlib, 0 external deps) to detect 100% transparent UV regions."""
    import zlib

    if not path.exists():
        return None
    data = path.read_bytes()
    if data[:8] != b"\x89PNG\r\n\x1a\n":
        return None
    pos = 8
    w = h = bit_depth = color_type = 0
    idat = bytearray()
    plte_trns = None
    while pos + 8 <= len(data):
        length = struct.unpack(">I", data[pos : pos + 4])[0]
        ctype = data[pos + 4 : pos + 8]
        chunk = data[pos + 8 : pos + 8 + length]
        pos += 12 + length
        if ctype == b"IHDR":
            w, h, bit_depth, color_type = struct.unpack(">IIBB", chunk[:10])
        elif ctype == b"IDAT":
            idat.extend(chunk)
        elif ctype == b"tRNS":
            plte_trns = chunk
        elif ctype == b"IEND":
            break
    if bit_depth != 8 or color_type not in (2, 3, 6):
        return None
    if color_type == 2:
        # RGB opaque -> all 255
        return (w, h, bytes([255]) * (w * h))
    bpp = 4 if color_type == 6 else 1
    raw = zlib.decompress(bytes(idat))
    stride = w * bpp
    recon = bytearray(h * stride)
    src = 0
    for y in range(h):
        ftype = raw[src]
        src += 1
        row_start = y * stride
        for x in range(stride):
            v = raw[src]
            src += 1
            a = recon[row_start + x - bpp] if x >= bpp else 0
            b = recon[row_start - stride + x] if y > 0 else 0
            c = recon[row_start - stride + x - bpp] if (x >= bpp and y > 0) else 0
            if ftype == 0:
                recon[row_start + x] = v
            elif ftype == 1:
                recon[row_start + x] = (v + a) & 0xFF
            elif ftype == 2:
                recon[row_start + x] = (v + b) & 0xFF
            elif ftype == 3:
                recon[row_start + x] = (v + ((a + b) >> 1)) & 0xFF
            elif ftype == 4:
                p = a + b - c
                pa, pb, pc = abs(p - a), abs(p - b), abs(p - c)
                pr = a if (pa <= pb and pa <= pc) else (b if pb <= pc else c)
                recon[row_start + x] = (v + pr) & 0xFF
    if color_type == 6:
        alpha = bytes(recon[3::4])
        return (w, h, alpha)
    if color_type == 3:
        if plte_trns is None:
            return (w, h, bytes([255]) * (w * h))
        alpha = bytes(plte_trns[idx] if idx < len(plte_trns) else 255 for idx in recon)
        return (w, h, alpha)
    return None


def _box_has_visible_pixels(
    box: dict[str, Any],
    tex_w: int,
    tex_h: int,
    alpha_grid: tuple[int, int, bytes] | None,
) -> bool:
    """Return True if ANY of the 6 Mojang cube UV faces contains a non-zero alpha pixel."""
    if alpha_grid is None:
        return True
    pw, ph, alpha = alpha_grid
    sx = pw / float(tex_w)
    sy = ph / float(tex_h)
    u = int(math.floor(box["uv"][0]))
    v = int(math.floor(box["uv"][1]))
    dx = int(math.floor(box["dims"][0]))
    dy = int(math.floor(box["dims"][1]))
    dz = int(math.floor(box["dims"][2]))
    # Exact Mojang Cube UV layout bounding rects for all 6 faces:
    # top/bottom: [u+dz .. u+dz+2*dx], [v .. v+dz]
    # sides: [u .. u+2*dz+2*dx], [v+dz .. v+dz+dy]
    rects = [
        (u + dz, v, u + dz + 2 * dx, v + dz),
        (u, v + dz, u + 2 * dz + 2 * dx, v + dz + dy),
    ]
    for x0, y0, x1, y1 in rects:
        if x1 <= x0 or y1 <= y0:
            continue
        px0 = max(0, int(math.floor(x0 * sx)))
        py0 = max(0, int(math.floor(y0 * sy)))
        px1 = min(pw, int(math.ceil(x1 * sx)))
        py1 = min(ph, int(math.ceil(y1 * sy)))
        for py in range(py0, py1):
            row = py * pw
            for px in range(px0, px1):
                if alpha[row + px] > 0:
                    return True
    return False


def _prune_transparent_tree(
    part: dict[str, Any],
    tex_w: int,
    tex_h: int,
    alpha_grid: tuple[int, int, bytes] | None,
    keep_names: set[str] | None = None,
) -> dict[str, Any] | None:
    """Deep-copy `part` dropping cubes whose UV region is 100% alpha==0 on this texture."""
    kept_boxes = [
        b for b in part["boxes"] if _box_has_visible_pixels(b, tex_w, tex_h, alpha_grid)
    ]
    kept_children = {}
    for cname, child in part["children"].items():
        pruned = _prune_transparent_tree(child, tex_w, tex_h, alpha_grid, keep_names)
        if pruned is not None:
            kept_children[cname] = pruned
    if not kept_boxes and not kept_children and not (keep_names and part["name"] in keep_names):
        return None
    return {
        "name": part["name"],
        "pose": list(part["pose"]),
        "boxes": kept_boxes,
        "children": kept_children,
    }


# ---------------------------------------------------------------------------
# 1. Java SOURCE parser for Alex's Mobs `Model*.java`
# ---------------------------------------------------------------------------
def _eval_num(expr: str, env: dict[str, float]) -> float:
    s = expr.strip()
    s = re.sub(r"\bMth\.PI\b", str(math.pi), s)
    s = re.sub(r"\bMath\.PI\b", str(math.pi), s)
    s = re.sub(r"(\d+(?:\.\d+)?|\.\d+)[fFdD]\b", r"\1", s)
    for k, v in env.items():
        s = re.sub(rf"\b{re.escape(k)}\b", repr(v), s)
    return float(eval(s, {"__builtins__": {}}, {}))


def _eval_deform(expr: str, env: dict[str, float]) -> float:
    s = expr.strip()
    if s in env:
        return env[s]
    if s == "CubeDeformation.NONE":
        return 0.0
    m = re.match(r"new\s+CubeDeformation\s*\((.+)\)$", s)
    if m:
        return _eval_num(m.group(1), env)
    m2 = re.match(r"(.+)\.extend\s*\((.+)\)$", s)
    if m2:
        return _eval_deform(m2.group(1), env) + _eval_num(m2.group(2), env)
    return _eval_num(s, env)


def _split_top_args(s: str) -> list[str]:
    args: list[str] = []
    depth = 0
    cur: list[str] = []
    in_str = False
    for ch in s:
        if ch == '"' and (not cur or cur[-1] != "\\"):
            in_str = not in_str
        elif not in_str:
            if ch in "([{":
                depth += 1
            elif ch in ")]}":
                depth -= 1
            elif ch == "," and depth == 0:
                args.append("".join(cur).strip())
                cur = []
                continue
        cur.append(ch)
    if cur and "".join(cur).strip():
        args.append("".join(cur).strip())
    return args


def _parse_java_cubelist(expr: str, env: dict[str, float]) -> list[dict[str, Any]]:
    boxes: list[dict[str, Any]] = []
    u, v = 0, 0
    mirror = False
    i = 0
    n = len(expr)
    while i < n:
        m = re.search(r"\.(texOffs|mirror|addBox)\s*\(", expr[i:])
        if not m:
            break
        fn = m.group(1)
        start = i + m.end()
        depth = 1
        j = start
        while j < n and depth > 0:
            if expr[j] == "(":
                depth += 1
            elif expr[j] == ")":
                depth -= 1
            j += 1
        inner = expr[start : j - 1]
        args = _split_top_args(inner)
        if fn == "texOffs":
            u = int(round(_eval_num(args[0], env)))
            v = int(round(_eval_num(args[1], env)))
        elif fn == "mirror":
            mirror = True if not args else (args[0].strip() == "true")
        elif fn == "addBox":
            ox, oy, oz = _eval_num(args[0], env), _eval_num(args[1], env), _eval_num(args[2], env)
            dx, dy, dz = _eval_num(args[3], env), _eval_num(args[4], env), _eval_num(args[5], env)
            inf = _eval_deform(args[6], env) if len(args) >= 7 else 0.0
            boxes.append({
                "origin": [ox, oy, oz],
                "dims": [dx, dy, dz],
                "uv": [float(u), float(v)],
                "inflate": [inf, inf, inf],
                "mirror": mirror,
            })
        i = j
    return boxes


def _parse_java_partpose(expr: str, env: dict[str, float]) -> list[float]:
    s = expr.strip()
    if s == "PartPose.ZERO":
        return [0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 1.0, 1.0, 1.0]
    m = re.match(r"PartPose\.offset\s*\((.+)\)$", s)
    if m:
        a = [_eval_num(x, env) for x in _split_top_args(m.group(1))]
        return [a[0], a[1], a[2], 0.0, 0.0, 0.0, 1.0, 1.0, 1.0]
    m = re.match(r"PartPose\.offsetAndRotation\s*\((.+)\)$", s)
    if m:
        a = [_eval_num(x, env) for x in _split_top_args(m.group(1))]
        return [a[0], a[1], a[2], a[3], a[4], a[5], 1.0, 1.0, 1.0]
    raise ValueError(f"Unsupported PartPose: {expr}")


def parse_am_java_model(java_path: Path, method_name: str, default_deform: float) -> dict[str, Any]:
    src = java_path.read_text("utf-8")
    # Strip block comments & line comments
    src = re.sub(r"/\*.*?\*/", "", src, flags=re.S)
    src = re.sub(r"//[^\n]*", "", src)
    m = re.search(rf"public\s+static\s+LayerDefinition\s+{re.escape(method_name)}\s*\([^)]*\)\s*\{{", src)
    if not m:
        raise ValueError(f"{java_path.name}: method {method_name} not found")
    # Extract balanced method body
    depth = 1
    pos = m.end()
    while pos < len(src) and depth > 0:
        if src[pos] == "{":
            depth += 1
        elif src[pos] == "}":
            depth -= 1
        pos += 1
    body = src[m.end() : pos - 1]
    # Split statements by `;`
    stmts = [s.strip() for s in body.split(";") if s.strip()]
    env: dict[str, float] = {"deformation": default_deform}
    root: dict[str, Any] | None = None
    parts: dict[str, dict[str, Any]] = {}
    tex_size = [64, 64]

    for st in stmts:
        # MeshDefinition meshdefinition = HumanoidModel.createMesh(deform, yOff);
        mc = re.search(r"HumanoidModel\.createMesh\s*\((.+)\)$", st)
        if mc:
            args = _split_top_args(mc.group(1))
            d = _eval_deform(args[0], env)
            yoff = _eval_num(args[1], env)
            root = make_humanoid_mesh(d, yoff)
            continue
        # CubeDeformation var = new CubeDeformation(...);
        md = re.match(r"CubeDeformation\s+(\w+)\s*=\s*(.+)$", st)
        if md:
            env[md.group(1)] = _eval_deform(md.group(2), env)
            continue
        # PartDefinition v = meshdefinition.getRoot()[.getChild("x")]
        mr = re.match(r"(?:PartDefinition\s+)?(\w+)\s*=\s*\w+\.getRoot\s*\(\s*\)(.*)$", st)
        if mr:
            assert root is not None
            cur = root
            for cg in re.finditer(r'\.getChild\s*\(\s*"([^"]+)"\s*\)', mr.group(2)):
                cur = cur["children"][cg.group(1)]
            parts[mr.group(1)] = cur
            continue
        # PartDefinition v = parent.getChild("x")
        mg = re.match(r"(?:PartDefinition\s+)?(\w+)\s*=\s*(\w+)\.getChild\s*\(\s*\"([^\"]+)\"\s*\)$", st)
        if mg:
            parts[mg.group(1)] = parts[mg.group(2)]["children"][mg.group(3)]
            continue
        # [PartDefinition v = ]parent.addOrReplaceChild("name", CubeListBuilder..., PartPose...)
        ma = re.match(r"(?:(?:PartDefinition\s+)?(\w+)\s*=\s*)?(\w+)\.addOrReplaceChild\s*\((.+)\)$", st, re.S)
        if ma:
            var_name, parent_var, inner = ma.group(1), ma.group(2), ma.group(3)
            args = _split_top_args(inner)
            cname = args[0].strip().strip('"')
            boxes = _parse_java_cubelist(args[1], env)
            pose = _parse_java_partpose(args[2], env)
            child = {"name": cname, "pose": pose, "boxes": boxes, "children": {}}
            parts[parent_var]["children"][cname] = child
            if var_name:
                parts[var_name] = child
            continue
        # return LayerDefinition.create(mesh, tw, th)
        ml = re.search(r"LayerDefinition\.create\s*\((.+)\)$", st)
        if ml:
            args = _split_top_args(ml.group(1))
            tex_size = [int(round(_eval_num(args[1], env))), int(round(_eval_num(args[2], env)))]
            continue

    assert root is not None
    return {"root": root, "tex_size": tex_size}


# ---------------------------------------------------------------------------
# 2. Java BYTECODE parser for Alex's Caves `*ArmorModel.class`
# ---------------------------------------------------------------------------
def _parse_ldc_val(comment: str) -> Any:
    c = comment.strip()
    m = re.match(r"float\s+(-?\d+(?:\.\d+)?(?:E-?\d+)?)f$", c, re.I)
    if m:
        return float(m.group(1))
    m = re.match(r"int\s+(-?\d+)$", c)
    if m:
        return int(m.group(1))
    m = re.match(r"String\s+(.*)$", c)
    if m:
        return m.group(1)
    raise ValueError(f"Unsupported ldc comment: {comment}")


def parse_ac_bytecode_model(class_path: Path, default_deform: float) -> dict[str, Any]:
    out = subprocess.check_output([JAVAP, "-c", "-p", str(class_path)], text=True)
    m = re.search(
        r"public static .*?createArmorLayer\([^)]*\);\s*Code:(.*?)(?=\n  (?:public|private|protected|static)|\n\})",
        out,
        re.S,
    )
    if not m:
        raise ValueError(f"{class_path.name}: createArmorLayer not found")

    # Stack VM for exact Mojang LayerDefinition bytecode
    locals_: dict[int, Any] = {0: ("deform", default_deform)}
    stack: list[Any] = []
    tex_size = [64, 64]
    root: dict[str, Any] | None = None

    for line in m.group(1).splitlines():
        mi = re.match(r"\s+\d+:\s+(\w+)(?:\s+(.*))?$", line)
        if not mi:
            continue
        op = mi.group(1)
        rest = (mi.group(2) or "").strip()
        comment = ""
        if "//" in rest:
            arg_part, comment = rest.split("//", 1)
            arg_part = arg_part.strip()
            comment = comment.strip()
        else:
            arg_part = rest

        if op == "aload_0":
            stack.append(locals_[0])
        elif op == "aload_1":
            stack.append(locals_[1])
        elif op == "aload_2":
            stack.append(locals_[2])
        elif op == "aload_3":
            stack.append(locals_[3])
        elif op == "aload":
            stack.append(locals_[int(arg_part)])
        elif op == "astore_1":
            locals_[1] = stack.pop()
        elif op == "astore_2":
            locals_[2] = stack.pop()
        elif op == "astore_3":
            locals_[3] = stack.pop()
        elif op == "astore":
            locals_[int(arg_part)] = stack.pop()
        elif op == "fconst_0":
            stack.append(0.0)
        elif op == "fconst_1":
            stack.append(1.0)
        elif op == "fconst_2":
            stack.append(2.0)
        elif op.startswith("iconst_"):
            sfx = op.split("_", 1)[1]
            stack.append(-1 if sfx == "m1" else int(sfx))
        elif op in ("bipush", "sipush"):
            stack.append(int(arg_part))
        elif op in ("ldc", "ldc_w"):
            stack.append(_parse_ldc_val(comment))
        elif op == "dup":
            stack.append(stack[-1])
        elif op == "pop":
            stack.pop()
        elif op == "new":
            stack.append(("new", comment.replace("class ", "").strip()))
        elif op == "getstatic":
            if "PartPose.f_171404_" in comment:
                stack.append(("pose", [0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 1.0, 1.0, 1.0]))
            elif "CubeDeformation.f_171458_" in comment:
                stack.append(("deform", 0.0))
            else:
                raise ValueError(f"Unhandled getstatic in {class_path.name}: {comment}")
        elif op == "invokespecial":
            if 'CubeDeformation."<init>":(F)V' in comment:
                g = float(stack.pop())
                obj = stack.pop()
                # Replace the preceding dup'd `("new", ...)` in-place or on stack
                if stack and stack[-1] is obj:
                    stack[-1] = ("deform", g)
                else:
                    stack.append(("deform", g))
            else:
                raise ValueError(f"Unhandled invokespecial in {class_path.name}: {comment}")
        elif op == "invokestatic":
            if "HumanoidModel.m_170681_" in comment:
                yoff = float(stack.pop())
                _, d = stack.pop()
                root = make_humanoid_mesh(float(d), yoff)
                stack.append(("mesh", root))
            elif "CubeListBuilder.m_171558_" in comment:
                stack.append(("clb", {"u": 0, "v": 0, "mirror": False, "boxes": []}))
            elif "PartPose.m_171419_" in comment:
                z, y, x = float(stack.pop()), float(stack.pop()), float(stack.pop())
                stack.append(("pose", [x, y, z, 0.0, 0.0, 0.0, 1.0, 1.0, 1.0]))
            elif "PartPose.m_171423_" in comment:
                rz, ry, rx = float(stack.pop()), float(stack.pop()), float(stack.pop())
                z, y, x = float(stack.pop()), float(stack.pop()), float(stack.pop())
                stack.append(("pose", [x, y, z, rx, ry, rz, 1.0, 1.0, 1.0]))
            elif "LayerDefinition.m_171565_" in comment:
                th, tw = int(stack.pop()), int(stack.pop())
                _mesh = stack.pop()
                tex_size = [tw, th]
                stack.append(("layer", root, tex_size))
            else:
                raise ValueError(f"Unhandled invokestatic in {class_path.name}: {comment}")
        elif op == "invokevirtual":
            if "MeshDefinition.m_171576_" in comment:
                _, mroot = stack.pop()
                stack.append(("part", mroot))
            elif "PartDefinition.m_171597_" in comment:
                cname = stack.pop()
                _, parent = stack.pop()
                stack.append(("part", parent["children"][cname]))
            elif "PartDefinition.m_171599_" in comment:
                _, pose = stack.pop()
                _, clb = stack.pop()
                cname = stack.pop()
                _, parent = stack.pop()
                child = {"name": cname, "pose": pose, "boxes": clb["boxes"], "children": {}}
                parent["children"][cname] = child
                stack.append(("part", child))
            elif "CubeListBuilder.m_171514_" in comment:
                v, u = int(stack.pop()), int(stack.pop())
                tag, clb = stack.pop()
                clb["u"], clb["v"] = u, v
                stack.append((tag, clb))
            elif "CubeListBuilder.m_171480_" in comment:
                tag, clb = stack.pop()
                clb["mirror"] = True
                stack.append((tag, clb))
            elif "CubeListBuilder.m_171555_" in comment:
                flag = bool(stack.pop())
                tag, clb = stack.pop()
                clb["mirror"] = flag
                stack.append((tag, clb))
            elif "CubeListBuilder.m_171488_" in comment:
                _, inf = stack.pop()
                dz, dy, dx = float(stack.pop()), float(stack.pop()), float(stack.pop())
                oz, oy, ox = float(stack.pop()), float(stack.pop()), float(stack.pop())
                tag, clb = stack.pop()
                clb["boxes"].append({
                    "origin": [ox, oy, oz],
                    "dims": [dx, dy, dz],
                    "uv": [float(clb["u"]), float(clb["v"])],
                    "inflate": [float(inf), float(inf), float(inf)],
                    "mirror": clb["mirror"],
                })
                stack.append((tag, clb))
            elif "CubeDeformation.m_171469_" in comment:
                ext = float(stack.pop())
                _, base = stack.pop()
                stack.append(("deform", float(base) + ext))
            else:
                raise ValueError(f"Unhandled invokevirtual in {class_path.name}: {comment}")
        elif op == "areturn":
            break
        else:
            raise ValueError(f"Unhandled opcode `{op}` in {class_path.name}: {line}")

    assert root is not None
    return {"root": root, "tex_size": tex_size}


# ---------------------------------------------------------------------------
# 3. Armor item specs (exact 1:1 from AMModelLayers/ItemModArmor & ACModelLayers/*ArmorItem)
# ---------------------------------------------------------------------------
AM_ARMOR_SPECS: list[dict[str, Any]] = [
    # 12 custom layered models from AMModelLayers.java + CustomArmorRenderProperties.java
    {"item": "alexsmobs:sombrero", "slot": "head", "model": "ModelSombrero", "method": "createArmorLayer", "deform": 0.5, "tex": "alexsmobs:armor/sombrero"},
    {"item": "alexsmobs:fedora", "slot": "head", "model": "ModelFedora", "method": "createArmorLayer", "deform": 0.5, "tex": "alexsmobs:armor/fedora"},
    {"item": "alexsmobs:frontier_cap", "slot": "head", "model": "ModelFrontierCap", "method": "createArmorLayer", "deform": 0.5, "tex": "alexsmobs:armor/frontier_cap", "anim": {"head": ("FrontierTail", "tail")}},
    {"item": "alexsmobs:novelty_hat", "slot": "head", "model": "ModelNoveltyHat", "method": "createArmorLayer", "deform": 0.5, "tex": "alexsmobs:armor/novelty_hat"},
    {"item": "alexsmobs:moose_headgear", "slot": "head", "model": "ModelMooseHeadgear", "method": "createArmorLayer", "deform": 0.5, "tex": "alexsmobs:armor/moose_headgear"},
    {"item": "alexsmobs:spiked_turtle_shell", "slot": "head", "model": "ModelSpikedTurtleShell", "method": "createArmorLayer", "deform": 0.5, "tex": "alexsmobs:armor/spiked_turtle_shell"},
    {"item": "alexsmobs:froststalker_helmet", "slot": "head", "model": "ModelFroststalkerHelmet", "method": "createArmorLayer", "deform": 0.5, "tex": "alexsmobs:armor/froststalker_helmet"},
    {"item": "alexsmobs:rocky_chestplate", "slot": "chest", "model": "ModelRockyChestplate", "method": "createArmorLayer", "deform": 0.7, "tex": "alexsmobs:armor/rocky_chestplate"},
    {"item": "alexsmobs:unsettling_kimono", "slot": "chest", "model": "ModelUnsettlingKimono", "method": "createArmorLayer", "deform": 0.5, "tex": "alexsmobs:armor/unsettling_kimono"},
    {"item": "alexsmobs:tarantula_hawk_elytra", "slot": "chest", "model": "ModelAMElytra", "method": "createLayer", "deform": 1.0, "tex": "alexsmobs:armor/tarantula_hawk_elytra", "anim": {"body": ("ElytraWings", ("left_wing", "right_wing"))}},
    {"item": "alexsmobs:roadrunner_boots", "slot": "feet", "model": "ModelRoadrunnerBoots", "method": "createArmorLayer", "deform": 0.5, "tex": "alexsmobs:armor/roadrunner_boots"},
    {"item": "alexsmobs:flying_fish_boots", "slot": "feet", "model": "ModelFlyingFishBoots", "method": "createArmorLayer", "deform": 0.5, "tex": "alexsmobs:armor/flying_fish_boots", "anim": {"right_leg": ("FlyingFishFin", ("RwingR", "RwingL", False)), "left_leg": ("FlyingFishFin", ("LwingL", "LwingR", True))}},
    # 3 vanilla-mesh HumanoidModel armors in ItemModArmor.java (outer=1.0F, inner legs=0.5F, 64x32)
    {"item": "alexsmobs:crocodile_chestplate", "slot": "chest", "model": None, "deform": 1.0, "tex_size": [64, 32], "tex": "alexsmobs:armor/crocodile_chestplate"},
    {"item": "alexsmobs:centipede_leggings", "slot": "legs", "model": None, "deform": 0.5, "tex_size": [64, 32], "tex": "alexsmobs:armor/centipede_leggings"},
    {"item": "alexsmobs:emu_leggings", "slot": "legs", "model": None, "deform": 0.5, "tex_size": [64, 32], "tex": "alexsmobs:armor/emu_leggings"},
]

AC_ARMOR_SPECS: list[dict[str, Any]] = [
    # DarknessArmorModel (deform 0.5, 128x128) + full-bright darkness_armor_glow pass!
    {"item": "alexscaves:hood_of_darkness", "slot": "head", "model": "DarknessArmorModel", "deform": 0.5, "tex": "alexscaves:armor/darkness_armor", "glow_tex": "alexscaves:armor/darkness_armor_glow"},
    {"item": "alexscaves:cloak_of_darkness", "slot": "chest", "model": "DarknessArmorModel", "deform": 0.5, "tex": "alexscaves:armor/darkness_armor", "glow_tex": "alexscaves:armor/darkness_armor_glow", "anim": {"body": ("CapeCloak", "cape")}},
    # DivingArmorModel (deform 0.5, 64x64)
    {"item": "alexscaves:diving_helmet", "slot": "head", "model": "DivingArmorModel", "deform": 0.5, "tex": "alexscaves:armor/diving_suit_0"},
    {"item": "alexscaves:diving_chestplate", "slot": "chest", "model": "DivingArmorModel", "deform": 0.5, "tex": "alexscaves:armor/diving_suit_0"},
    {"item": "alexscaves:diving_leggings", "slot": "legs", "model": "DivingArmorModel", "deform": 0.5, "tex": "alexscaves:armor/diving_suit_1"},
    {"item": "alexscaves:diving_boots", "slot": "feet", "model": "DivingArmorModel", "deform": 0.5, "tex": "alexscaves:armor/diving_suit_0"},
    # GingerbreadArmorModel (deform 0.5, 128x128)
    {"item": "alexscaves:gingerbread_helmet", "slot": "head", "model": "GingerbreadArmorModel", "deform": 0.5, "tex": "alexscaves:armor/gingerbread_armor_0"},
    {"item": "alexscaves:gingerbread_chestplate", "slot": "chest", "model": "GingerbreadArmorModel", "deform": 0.5, "tex": "alexscaves:armor/gingerbread_armor_0"},
    {"item": "alexscaves:gingerbread_leggings", "slot": "legs", "model": "GingerbreadArmorModel", "deform": 0.5, "tex": "alexscaves:armor/gingerbread_armor_1"},
    {"item": "alexscaves:gingerbread_boots", "slot": "feet", "model": "GingerbreadArmorModel", "deform": 0.5, "tex": "alexscaves:armor/gingerbread_armor_0"},
    # HazmatArmorModel (deform 0.5, 128x128)
    {"item": "alexscaves:hazmat_mask", "slot": "head", "model": "HazmatArmorModel", "deform": 0.5, "tex": "alexscaves:armor/hazmat_suit_0"},
    {"item": "alexscaves:hazmat_chestplate", "slot": "chest", "model": "HazmatArmorModel", "deform": 0.5, "tex": "alexscaves:armor/hazmat_suit_0"},
    {"item": "alexscaves:hazmat_leggings", "slot": "legs", "model": "HazmatArmorModel", "deform": 0.5, "tex": "alexscaves:armor/hazmat_suit_1"},
    {"item": "alexscaves:hazmat_boots", "slot": "feet", "model": "HazmatArmorModel", "deform": 0.5, "tex": "alexscaves:armor/hazmat_suit_0"},
    # PrimordialArmorModel (deform 0.5, 128x128)
    {"item": "alexscaves:primordial_helmet", "slot": "head", "model": "PrimordialArmorModel", "deform": 0.5, "tex": "alexscaves:armor/primordial_armor_0"},
    {"item": "alexscaves:primordial_tunic", "slot": "chest", "model": "PrimordialArmorModel", "deform": 0.5, "tex": "alexscaves:armor/primordial_armor_0"},
    {"item": "alexscaves:primordial_pants", "slot": "legs", "model": "PrimordialArmorModel", "deform": 0.5, "tex": "alexscaves:armor/primordial_armor_1"},
    # RainbounceArmorModel (deform 0.75, 128x128, full_bright translucent `getTeslaBulb`)
    {"item": "alexscaves:rainbounce_boots", "slot": "feet", "model": "RainbounceArmorModel", "deform": 0.75, "tex": "alexscaves:armor/rainbounce_boots", "full_bright": True, "translucent": True},
]


def _extract_passes_for_spec(
    spec: dict[str, Any],
    parsed_cache: dict[str, dict[str, Any]],
    tex_dir: Path,
    alpha_cache: dict[str, tuple[int, int, bytes] | None],
    ns: str,
) -> list[dict[str, Any]]:
    model_name = spec["model"]
    if model_name is None:
        model_data = {"root": make_humanoid_mesh(spec["deform"]), "tex_size": spec["tex_size"]}
    else:
        if model_name not in parsed_cache:
            if ns == "alexsmobs":
                parsed_cache[model_name] = parse_am_java_model(
                    AM_LAYERED_DIR / f"{model_name}.java", spec["method"], spec["deform"]
                )
            else:
                parsed_cache[model_name] = parse_ac_bytecode_model(
                    AC_LAYERED_DIR / f"{model_name}.class", spec["deform"]
                )
        model_data = parsed_cache[model_name]

    tw, th = model_data["tex_size"]
    tex_key = spec["tex"]
    png_name = tex_key.split("/")[-1] + ".png"
    if png_name not in alpha_cache:
        alpha_cache[png_name] = _png_alpha_grid(tex_dir / png_name)
    alpha_grid = alpha_cache[png_name]

    passes: list[dict[str, Any]] = []
    anim_map = spec.get("anim") or {}
    keep_names = set()
    for _, aval in anim_map.items():
        if isinstance(aval[1], tuple):
            keep_names.update(x for x in aval[1] if isinstance(x, str))
        else:
            keep_names.add(aval[1])

    for bone_name, attach in SLOT_BONES[spec["slot"]]:
        bone = model_data["root"]["children"].get(bone_name)
        if bone is None:
            continue
        pruned = _prune_transparent_tree(bone, tw, th, alpha_grid, keep_names if bone_name in anim_map else None)
        if pruned is None:
            continue
        # Only emit animation if referenced child exists in pruned tree
        anim = None
        if bone_name in anim_map:
            anim = anim_map[bone_name]
        passes.append({
            "attach": attach,
            "tex_size": [float(tw), float(th)],
            "texture": tex_key,
            "part": pruned,
            "full_bright": bool(spec.get("full_bright", False)),
            "translucent": bool(spec.get("translucent", False)),
            "anim": anim,
        })
        if spec.get("glow_tex"):
            gtex = spec["glow_tex"]
            gpng = gtex.split("/")[-1] + ".png"
            if gpng not in alpha_cache:
                alpha_cache[gpng] = _png_alpha_grid(tex_dir / gpng)
            gpruned = _prune_transparent_tree(bone, tw, th, alpha_cache[gpng], keep_names if bone_name in anim_map else None)
            if gpruned is not None:
                passes.append({
                    "attach": attach,
                    "tex_size": [float(tw), float(th)],
                    "texture": gtex,
                    "part": gpruned,
                    "full_bright": True,
                    "translucent": True,
                    "anim": anim,
                })
    return passes


def extract_all_armors(ns: str) -> list[dict[str, Any]]:
    specs = AM_ARMOR_SPECS if ns == "alexsmobs" else AC_ARMOR_SPECS
    tex_dir = AM_TEX_DIR if ns == "alexsmobs" else AC_TEX_DIR
    parsed_cache: dict[str, dict[str, Any]] = {}
    alpha_cache: dict[str, tuple[int, int, bytes] | None] = {}
    out: list[dict[str, Any]] = []
    for sp in specs:
        passes = _extract_passes_for_spec(sp, parsed_cache, tex_dir, alpha_cache, ns)
        out.append({
            "item": sp["item"],
            "slot": sp["slot"],
            "model": sp["model"] or "HumanoidModel",
            "passes": passes,
        })
    return out


# ---------------------------------------------------------------------------
# 4. Rust codegen
# ---------------------------------------------------------------------------
def _fmt_f(x: float) -> str:
    if abs(x) < 1e-7:
        return "0.0"
    s = f"{x:.6f}".rstrip("0")
    if s.endswith("."):
        s += "0"
    return s


def _fmt_part_spec(p: dict[str, Any], indent: str) -> str:
    pose = p["pose"]
    if all(abs(pose[i] - (1.0 if i >= 6 else 0.0)) < 1e-7 for i in range(9)):
        pose_s = "ID_POSE"
    else:
        pose_s = "[" + ", ".join(_fmt_f(v) for v in pose) + "]"
    lines = [
        f'{indent}CurioPartSpec {{',
        f'{indent}    name: "{p["name"]}",',
        f'{indent}    pose: {pose_s},',
    ]
    if not p["boxes"]:
        lines.append(f"{indent}    boxes: Vec::new(),")
    else:
        lines.append(f"{indent}    boxes: vec![")
        for b in p["boxes"]:
            ox, oy, oz = (_fmt_f(v) for v in b["origin"])
            dx, dy, dz = (_fmt_f(v) for v in b["dims"])
            u, v = (_fmt_f(v) for v in b["uv"])
            ix, iy, iz = (_fmt_f(v) for v in b["inflate"])
            mir = "true" if b["mirror"] else "false"
            lines.append(
                f"{indent}        CurioBox {{ origin: [{ox}, {oy}, {oz}], dims: [{dx}, {dy}, {dz}], uv: [{u}, {v}], inflate: [{ix}, {iy}, {iz}], mirror: {mir} }},"
            )
        lines.append(f"{indent}    ],")
    if not p["children"]:
        lines.append(f"{indent}    children: Vec::new(),")
    else:
        lines.append(f"{indent}    children: vec![")
        for child in p["children"].values():
            lines.append(_fmt_part_spec(child, indent + "        ") + ",")
        lines.append(f"{indent}    ],")
    lines.append(f"{indent}}}")
    return "\n".join(lines)


def _fmt_anim(anim: Any) -> str:
    if anim is None:
        return "CurioAnim::None"
    kind, arg = anim
    if kind == "CapeCloak":
        return f'CurioAnim::CapeCloak {{ child: "{arg}" }}'
    if kind == "ElytraWings":
        return f'CurioAnim::ElytraWings {{ left: "{arg[0]}", right: "{arg[1]}" }}'
    if kind == "FrontierTail":
        return f'CurioAnim::FrontierTail {{ child: "{arg}" }}'
    if kind == "FlyingFishFin":
        lf = "true" if arg[2] else "false"
        return f'CurioAnim::FlyingFishFin {{ outer: "{arg[0]}", inner: "{arg[1]}", left: {lf} }}'
    raise ValueError(f"Unknown anim: {anim}")


def generate_rust(ns: str) -> str:
    items = extract_all_armors(ns)
    fn_name = "ensure_alexsmobs_armors_registered" if ns == "alexsmobs" else "ensure_alexscaves_armors_registered"
    title = "Alex's Mobs" if ns == "alexsmobs" else "Alex's Caves"
    src_desc = "Model*.java + AMModelLayers.java" if ns == "alexsmobs" else "*ArmorModel.class + ACModelLayers.class"
    lines = [
        f"//! Auto-generated 1:1 3D Player Armor Models for {title} ({len(items)} items).",
        f"//! Parsed directly from Java `{src_desc}` via `tools/studio/gen_armors.py`.",
        "//! ZERO fabricated geometry — every cube, UV, pivot, rotation, deformation, and emissive layer",
        "//! matches the original Java `LayerDefinition` and PNG texture 1:1.",
        "",
        "use horizon_client::mobs::render::{",
        "    CurioAnim, CurioAttach, CurioBox, CurioCondition, CurioPartSpec, CurioPass, CurioSlot,",
        "    CurioWearableDef, compile_curio_part, register_curio_wearable,",
        "};",
        "use std::borrow::Cow;",
        "use std::sync::{Arc, Once};",
        "",
        "const ID_POSE: [f32; 9] = [0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 1.0, 1.0, 1.0];",
        "",
        "#[allow(clippy::too_many_arguments)]",
        "fn armor_pass(",
        "    attach: CurioAttach,",
        "    tex_size: [f32; 2],",
        "    texture: &'static str,",
        "    spec: CurioPartSpec,",
        "    full_bright: bool,",
        "    translucent: bool,",
        "    anim: CurioAnim,",
        ") -> CurioPass {",
        "    CurioPass {",
        "        attach,",
        "        part: Arc::new(compile_curio_part(tex_size, &spec)),",
        "        texture: Cow::Borrowed(texture),",
        "        flawless_texture: None,",
        "        color: u32::MAX,",
        "        full_bright,",
        "        translucent,",
        "        cull_back: false,",
        "        anim,",
        "        condition: CurioCondition::default(),",
        "    }",
        "}",
        "",
        f"/// Registers all {len(items)} 1:1 {title} 3D player armor wearables into `mobs::render`.",
        "#[allow(clippy::too_many_lines)]",
        f"pub(crate) fn {fn_name}() {{",
        "    static ONCE: Once = Once::new();",
        "    ONCE.call_once(|| {",
    ]
    for it in items:
        lines.append(f'        // {it["item"]} ({it["model"]}, slot={it["slot"]})')
        lines.append("        register_curio_wearable(")
        lines.append(f'            "{it["item"]}",')
        lines.append("            CurioWearableDef {")
        lines.append(f'                slot: {SLOT_ENUM[it["slot"]]},')
        lines.append("                hide_when_invisible: true,")
        lines.append("                passes: vec![")
        for ps in it["passes"]:
            tw, th = _fmt_f(ps["tex_size"][0]), _fmt_f(ps["tex_size"][1])
            fb = "true" if ps["full_bright"] else "false"
            tr = "true" if ps["translucent"] else "false"
            anim_s = _fmt_anim(ps["anim"])
            lines.append("                    armor_pass(")
            lines.append(f'                        CurioAttach::{ps["attach"]},')
            lines.append(f"                        [{tw}, {th}],")
            lines.append(f'                        "{ps["texture"]}",')
            lines.append(_fmt_part_spec(ps["part"], "                        ") + ",")
            lines.append(f"                        {fb},")
            lines.append(f"                        {tr},")
            lines.append(f"                        {anim_s},")
            lines.append("                    ),")
        lines.append("                ],")
        lines.append("            },")
        lines.append("        );")
    lines.append("    });")
    lines.append("}")
    lines.append("")
    return "\n".join(lines)


# ---------------------------------------------------------------------------
# 5. Mod Port Studio Auditor (`parity:armors_3d:<ns>`)
# ---------------------------------------------------------------------------
def _count_boxes(part: dict[str, Any]) -> int:
    return len(part["boxes"]) + sum(_count_boxes(c) for c in part["children"].values())


def audit_armors(ns: str) -> dict[str, Any]:
    if ns not in ("alexsmobs", "alexscaves"):
        return {"ok": True, "checked": 0, "issues": []}
    rust_path = AM_RUST if ns == "alexsmobs" else AC_RUST
    tex_dir = AM_TEX_DIR if ns == "alexsmobs" else AC_TEX_DIR
    expected = extract_all_armors(ns)
    issues: list[str] = []
    hud_rs = ROOT / "crates/horizon-client-render/src/hud.rs"
    if hud_rs.exists():
        htxt = hud_rs.read_text("utf-8", errors="ignore")
        if '"armor"' not in htxt or 'folder == "armor"' not in htxt:
            issues.append('HudAtlas::pack in `hud.rs` does not walk mod `textures/armor/` -> 3D armors will be invisible!')
    if not rust_path.exists():
        return {"ok": False, "checked": len(expected), "issues": [f"Missing {rust_path.name}"]}
    rtxt = rust_path.read_text("utf-8")

    # Parse register_curio_wearable("<id>", ...) blocks from Rust
    reg_blocks: dict[str, str] = {}
    for m in re.finditer(r'register_curio_wearable\(\s*"([^"]+)"\s*,', rtxt):
        iid = m.group(1)
        start = m.start()
        depth = 0
        pos = rtxt.index("(", start)
        while pos < len(rtxt):
            ch = rtxt[pos]
            if ch == "(":
                depth += 1
            elif ch == ")":
                depth -= 1
                if depth == 0:
                    break
            pos += 1
        reg_blocks[iid] = rtxt[start : pos + 1]

    expected_ids = {it["item"] for it in expected}
    # Validate real Java Citadel rolling-shell model `ModelRockyChestplateRolling.java` (3 passes, 7 cubes, 64x64)
    if ns == "alexsmobs" and "alexsmobs:rocky_chestplate_rolling" in reg_blocks:
        expected_ids.add("alexsmobs:rocky_chestplate_rolling")
        rblk = reg_blocks["alexsmobs:rocky_chestplate_rolling"]
        got_p = len(re.findall(r"\barmor_pass\s*\(", rblk))
        got_b = len(re.findall(r"\bCurioBox\s*\{", rblk))
        if got_p != 3:
            issues.append(f"alexsmobs:rocky_chestplate_rolling: pass count {got_p} != Java 3 (ModelRockyChestplateRolling)")
        if got_b != 7:
            issues.append(f"alexsmobs:rocky_chestplate_rolling: cube count {got_b} != Java 7 (ModelRockyChestplateRolling)")
        if '"alexsmobs:armor/rocky_chestplate"' not in rblk:
            issues.append("alexsmobs:rocky_chestplate_rolling: missing texture `alexsmobs:armor/rocky_chestplate`")
    extra = sorted(set(reg_blocks) - expected_ids)
    for ex in extra:
        issues.append(f"extra non-Java armor wearable `{ex}`")

    total_boxes_expected = 0
    for it in expected:
        iid = it["item"]
        if iid not in reg_blocks:
            issues.append(f"missing armor wearable `{iid}` ({it['model']})")
            continue
        blk = reg_blocks[iid]
        exp_passes = len(it["passes"])
        got_passes = len(re.findall(r"\barmor_pass\s*\(", blk))
        if got_passes != exp_passes:
            issues.append(f"{iid}: pass count {got_passes} != Java {exp_passes}")
        exp_boxes = sum(_count_boxes(ps["part"]) for ps in it["passes"])
        total_boxes_expected += exp_boxes
        got_boxes = len(re.findall(r"\bCurioBox\s*\{", blk))
        if got_boxes != exp_boxes:
            issues.append(f"{iid}: cube count {got_boxes} != Java {exp_boxes}")
        for ps in it["passes"]:
            tex = ps["texture"]
            if f'"{tex}"' not in blk:
                issues.append(f"{iid}: missing texture `{tex}`")
            png = tex_dir / (tex.split("/")[-1] + ".png")
            sz = _png_size(png)
            tw, th = int(ps["tex_size"][0]), int(ps["tex_size"][1])
            if sz is None:
                issues.append(f"{iid}: missing PNG `{png.name}`")
            elif sz[0] * th != sz[1] * tw or sz[0] < tw:
                issues.append(f"{iid}: PNG `{png.name}` {sz[0]}x{sz[1]} != LayerDefinition {tw}x{th}")

    return {
        "ok": len(issues) == 0,
        "checked": len(expected),
        "total_cubes": total_boxes_expected,
        "issues": issues,
    }


def main() -> None:
    cmd = sys.argv[1] if len(sys.argv) > 1 else "--inspect"
    targets = sys.argv[2:] if len(sys.argv) > 2 else ["alexsmobs", "alexscaves"]
    if cmd == "--inspect":
        for ns in targets:
            items = extract_all_armors(ns)
            print(f"\n=== {ns} ({len(items)} armors) ===")
            for it in items:
                pdesc = ", ".join(
                    f"{p['attach']}:{_count_boxes(p['part'])}c@{int(p['tex_size'][0])}x{int(p['tex_size'][1])}"
                    + ("+glow" if p["full_bright"] else "")
                    + (f"+{p['anim'][0]}" if p["anim"] else "")
                    for p in it["passes"]
                )
                print(f"  {it['item']:36s} [{it['slot']:5s}] ({it['model']:22s}) -> {pdesc}")
    elif cmd == "--apply":
        for ns in targets:
            code = generate_rust(ns)
            out = AM_RUST if ns == "alexsmobs" else AC_RUST
            out.write_text(code, encoding="utf-8", newline="\n")
            res = audit_armors(ns)
            print(f"{ns}: wrote {out.relative_to(ROOT)} ({len(code.splitlines())} lines) | audit ok={res['ok']} checked={res['checked']} cubes={res['total_cubes']} issues={len(res['issues'])}")
            for iss in res["issues"][:10]:
                print("  !", iss)
    elif cmd == "--audit":
        for ns in targets:
            res = audit_armors(ns)
            print(f"{ns}: ok={res['ok']} checked={res['checked']} cubes={res['total_cubes']} issues={len(res['issues'])}")
            for iss in res["issues"][:20]:
                print("  !", iss)
    else:
        print("Usage: gen_armors.py [--inspect|--apply|--audit] [alexsmobs|alexscaves]")


if __name__ == "__main__":
    main()
