"""Generate 1:1 Citadel `setupAnim()` animations directly from:
  * Alex's Mobs Java sources (`Model*.java`) -> `crates/horizon-client/src/mobs/citadel/alexsmobs_anims.rs`
  * Alex's Caves jar bytecode (`*Model.class` `m_6973_`) -> `crates/horizon-client/src/mobs/citadel/alexscaves_anims.rs`

Every `walk`, `flap`, `swing`, `bob`, `chainWave`, `chainFlap`, `chainSwing`, `faceTarget`,
`progressRotationPrev`, `progressPositionPrev`, `ACMath.walkValue`, and bone axis delta uses
the EXACT bone names, axes, speeds, degrees, invert flags, offsets, weights, and divisors from
the original Java mod. Dead special-action branches (`runProgress > 0`, `danceProgress > 0`, etc.)
fold out statically, while `inWater` / `onGround` / `sitting` / `isBaby` bind to live `Mob` state."""
from __future__ import annotations

import math
import re
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(Path(__file__).resolve().parent))
import java_facts  # noqa: E402

OUT_PATHS = {
    "alexscaves": ROOT / "crates/horizon-client/src/mobs/citadel/alexscaves_anims.rs",
    "alexsmobs": ROOT / "crates/horizon-client/src/mobs/citadel/alexsmobs_anims.rs",
}

BONE_FIELD_IDX = {
    "rotationPointX": 0,
    "rotationPointY": 1,
    "rotationPointZ": 2,
    "rotateAngleX": 3,
    "rotateAngleY": 4,
    "rotateAngleZ": 5,
}


def _rustfmt(text: str) -> str:
    try:
        r = subprocess.run(
            ["rustfmt", "--edition", "2024", "--emit", "stdout"],
            input=text, capture_output=True, text=True, encoding="utf-8", timeout=60,
        )
        return r.stdout if r.returncode == 0 and r.stdout.strip() else text
    except Exception:
        return text


# ------------------------------------------------------------------ Symbolic float algebra
class SVal:
    """Symbolic float expression: either an exact constant `c` or a Rust expression `expr`."""
    __slots__ = ("c", "expr", "bone_base")

    def __init__(self, c: float | None = None, expr: str | None = None, bone_base: tuple[str, int] | None = None):
        self.c = c
        self.expr = expr
        self.bone_base = bone_base  # tracks `bone.field + delta` for putfield emission

    @property
    def is_zero(self) -> bool:
        return self.c is not None and abs(self.c) < 1e-7 and self.bone_base is None

    @property
    def is_one(self) -> bool:
        return self.c is not None and abs(self.c - 1.0) < 1e-7 and self.bone_base is None

    @property
    def valid(self) -> bool:
        return self.c is not None or self.expr is not None or self.bone_base is not None

    def rust(self) -> str:
        if self.c is not None:
            v = round(float(self.c), 5)
            if abs(v) < 1e-7:
                return "0.0"
            s = repr(v)
            return s if ("." in s or "e" in s) else s + ".0"
        return self.expr or "0.0"


ZERO = SVal(0.0)
ONE = SVal(1.0)
UNKNOWN = SVal(None, None)


def _add(a: SVal, b: SVal) -> SVal:
    if not a.valid or not b.valid:
        return UNKNOWN
    # Propagate `bone_field + delta`
    if a.bone_base is not None and b.bone_base is None:
        return SVal(c=b.c, expr=b.expr, bone_base=a.bone_base) if (a.c is None and a.expr is None) else SVal(
            expr=_add(SVal(a.c, a.expr), b).rust(), bone_base=a.bone_base
        )
    if b.bone_base is not None and a.bone_base is None:
        return SVal(c=a.c, expr=a.expr, bone_base=b.bone_base) if (b.c is None and b.expr is None) else SVal(
            expr=_add(a, SVal(b.c, b.expr)).rust(), bone_base=b.bone_base
        )
    if a.bone_base is not None or b.bone_base is not None:
        return UNKNOWN
    if a.c is not None and b.c is not None:
        return SVal(a.c + b.c)
    if a.is_zero:
        return b
    if b.is_zero:
        return a
    return SVal(expr=f"({a.rust()} + {b.rust()})")


def _sub(a: SVal, b: SVal) -> SVal:
    if not a.valid or not b.valid:
        return UNKNOWN
    if a.bone_base is not None and b.bone_base is None:
        nb = _neg(b)
        return _add(a, nb)
    if a.bone_base is not None or b.bone_base is not None:
        return UNKNOWN
    if a.c is not None and b.c is not None:
        return SVal(a.c - b.c)
    if b.is_zero:
        return a
    if a.is_zero:
        return _neg(b)
    # `a - (a - b)` is `b` (e.g. ageInTicks - tickCount, where tickCount is age - partial).
    if b.expr and b.expr.startswith("(") and b.expr.endswith(")"):
        inner = b.expr[1:-1]
        prefix = f"{a.rust()} - "
        if inner.startswith(prefix):
            return SVal(expr=inner[len(prefix):])
    return SVal(expr=f"({a.rust()} - {b.rust()})")


def _mul(a: SVal, b: SVal) -> SVal:
    if not a.valid or not b.valid or a.bone_base is not None or b.bone_base is not None:
        return UNKNOWN
    if a.is_zero or b.is_zero:
        return ZERO
    if a.c is not None and b.c is not None:
        return SVal(a.c * b.c)
    if a.is_one:
        return b
    if b.is_one:
        return a
    if a.c is not None and abs(a.c + 1.0) < 1e-7:
        return _neg(b)
    if b.c is not None and abs(b.c + 1.0) < 1e-7:
        return _neg(a)
    # `(x * 5.0) * 0.2` is `x`: a raw 0..5 progress scaled back to its normalized 0..1 form.
    scaled_pair = (
        (a.expr, b.c) if b.c is not None else (b.expr, a.c) if a.c is not None else None
    )
    if scaled_pair:
        sm = re.fullmatch(r"\((\w+) \* ([\d.]+)\)", scaled_pair[0] or "")
        k = scaled_pair[1]
        if sm and k is not None and abs(float(sm.group(2)) * k - 1.0) < 1e-6:
            return SVal(expr=sm.group(1))
    return SVal(expr=f"({a.rust()} * {b.rust()})")


def _div(a: SVal, b: SVal) -> SVal:
    if not a.valid or not b.valid or b.is_zero or a.bone_base is not None or b.bone_base is not None:
        return UNKNOWN
    if a.is_zero:
        return ZERO
    if a.c is not None and b.c is not None:
        return SVal(a.c / b.c)
    if b.is_one:
        return a
    return SVal(expr=f"({a.rust()} / {b.rust()})")


def _neg(a: SVal) -> SVal:
    if not a.valid or a.bone_base is not None:
        return UNKNOWN
    if a.c is not None:
        return SVal(-a.c)
    return SVal(expr=f"(-{a.rust()})")


# ------------------------------------------------------------------ Alex's Caves bytecode extractor
def _desc_param_types(desc: str) -> list[str]:
    inner = desc[1:desc.index(")")]
    out, i = [], 0
    while i < len(inner):
        start = i
        while inner[i] == "[":
            i += 1
        if inner[i] == "L":
            i = inner.index(";", i) + 1
        else:
            i += 1
        out.append(inner[start:i])
    return out


def _is_f_num(line: str) -> float | None:
    v = java_facts.floats_in(line)
    if v is not None:
        return v
    v = java_facts.doubles_in(line)
    if v is not None:
        return v
    m = re.search(r"\biconst_(m1|\d)\b", line)
    if m:
        return -1.0 if m.group(1) == "m1" else float(int(m.group(1)))
    m = re.search(r"\b(?:bipush|sipush)\s+(-?\d+)", line)
    if m:
        return float(int(m.group(1)))
    return None


def _entity_progress_val(meth_name: str) -> SVal:
    """Map entity progress getters in AC setupAnim to live Mob state or 0.0 (inactive special)."""
    low = meth_name.lower()
    if "getwalkanimposition" in low:
        return SVal(expr="s.pos")
    if "getwalkanimspeed" in low:
        return SVal(expr="s.speed")
    if any(k in low for k in ("inwater", "m_20069_", "m_20072_", "isunderwater")):
        return SVal(expr="(if in_water { 1.0 } else { 0.0 })")
    # Progress getters already return the model-facing scale: Alex's Caves divides by the
    # entity's max ticks (`getSitProgress` / `maxSitTicks`) or multiplies by 0.2
    # (`getFlyProgress`), and the Rust `*_p` locals are those same 0..1 values.
    if any(k in low for k in ("swimprogress", "getswimamount", "swimamount", "getinwaterprogress")):
        return SVal(expr="swim_p")
    if any(k in low for k in ("flyprogress", "getflyprogress", "isflying")):
        return SVal(expr="fly_p")
    if any(k in low for k in ("sitprogress", "getsitprogress", "issitting", "m_21827_")):
        return SVal(expr="sit_p")
    if "getgroundprogress" in low or "landprogress" in low or "m_20096_" in low:
        return SVal(expr="ground_p")
    # Special action progress (dance, sleep, roar, dig, attack, charge, burrow, etc.): 0 at rest
    return ZERO


SKIP_HELPERS = {
    "resetToDefaultPose", "animate", "setupAnimForAnimation", "animateDancing",
    "articulateLegs", "positionNeckAndTail", "animateSpirit", "renderToBuffer",
    "m_7695_", "setupAnim", "m_6973_",
}


def _exec_ac_bytecode(
    cp: str,
    cls: str,
    meths: dict[str, str],
    body: str,
    locals_map: dict[int, object],
    valid_bones: set[str],
    out: list[str],
    depth: int = 0,
    helper_depth: int = 0,
) -> None:
    """CFG-aware symbolic executor over JVM bytecode for one method body."""
    insns: list[tuple[int, str, str]] = []
    pc_to_idx: dict[int, int] = {}
    for line in body.splitlines():
        m = re.match(r"\s*(\d+):\s+(\w+)", line)
        if m:
            pc = int(m.group(1))
            pc_to_idx[pc] = len(insns)
            insns.append((pc, m.group(2), line))

    stack: list[object] = []

    def as_val(x) -> SVal:
        return x if isinstance(x, SVal) else ZERO

    def is_bool_true(x) -> bool:
        return isinstance(x, SVal) and x.c is not None and abs(x.c) > 0.5

    def target_idx(line: str) -> int | None:
        tm = re.search(r"\b(?:goto|if\w+)\s+(\d+)", line)
        return pc_to_idx.get(int(tm.group(1))) if tm else None

    ip = 0
    steps = 0
    while 0 <= ip < len(insns) and steps < 5000:
        steps += 1
        pc, op, line = insns[ip]
        ip += 1

        if op in ("return", "freturn", "dreturn", "ireturn", "areturn"):
            break

        # Unconditional jump
        if op == "goto":
            tgt = target_idx(line)
            if tgt is not None and tgt > ip - 1:
                ip = tgt
            continue

        # Float/double/long comparisons
        if op in ("fcmpl", "fcmpg", "dcmpl", "dcmpg", "lcmp"):
            b, a = as_val(stack.pop() if stack else ZERO), as_val(stack.pop() if stack else ZERO)
            if a.c is not None and b.c is not None and a.bone_base is None and b.bone_base is None:
                stack.append(SVal(0.0 if abs(a.c - b.c) < 1e-7 else (1.0 if a.c > b.c else -1.0)))
            else:
                stack.append(UNKNOWN)
            continue

        # Unary conditional jumps (`ifeq`, `ifne`, `iflt`, `ifle`, `ifgt`, `ifge`, `ifnull`, `ifnonnull`)
        if op in ("ifeq", "ifne", "iflt", "ifle", "ifgt", "ifge"):
            v = stack.pop() if stack else ZERO
            tgt = target_idx(line)
            if isinstance(v, SVal) and v.c is not None and v.bone_base is None:
                c = v.c
                take = (
                    (op == "ifeq" and abs(c) < 1e-7)
                    or (op == "ifne" and abs(c) >= 1e-7)
                    or (op == "iflt" and c < -1e-7)
                    or (op == "ifle" and c <= 1e-7)
                    or (op == "ifgt" and c > 1e-7)
                    or (op == "ifge" and c >= -1e-7)
                )
                if take and tgt is not None and tgt > ip - 1:
                    ip = tgt
            # When symbolic (e.g. `swim_p > 0.0`), fall through so weighted calls run (they multiply by `swim_p`)
            continue

        if op in ("ifnull", "ifnonnull"):
            v = stack.pop() if stack else None
            tgt = target_idx(line)
            take = (v is None) if op == "ifnull" else (v is not None)
            if take and tgt is not None and tgt > ip - 1:
                ip = tgt
            continue

        if op in ("if_icmpeq", "if_icmpne", "if_icmplt", "if_icmple", "if_icmpgt", "if_icmpge", "if_acmpeq", "if_acmpne"):
            b = stack.pop() if stack else ZERO
            a = stack.pop() if stack else ZERO
            tgt = target_idx(line)
            if op in ("if_acmpeq", "if_acmpne"):
                eq = (a == b)
                if ((op == "if_acmpeq" and eq) or (op == "if_acmpne" and not eq)) and tgt is not None and tgt > ip - 1:
                    ip = tgt
            elif isinstance(a, SVal) and isinstance(b, SVal) and a.c is not None and b.c is not None:
                ac, bc = a.c, b.c
                take = (
                    (op == "if_icmpeq" and abs(ac - bc) < 1e-7)
                    or (op == "if_icmpne" and abs(ac - bc) >= 1e-7)
                    or (op == "if_icmplt" and ac < bc)
                    or (op == "if_icmple" and ac <= bc)
                    or (op == "if_icmpgt" and ac > bc)
                    or (op == "if_icmpge" and ac >= bc)
                )
                if take and tgt is not None and tgt > ip - 1:
                    ip = tgt
            continue

        num = _is_f_num(line)
        if num is not None and op not in ("iinc",):
            stack.append(SVal(num))
        elif op == "aconst_null":
            stack.append(None)
        elif re.match(r"[afdil]load(?:_(\d))?$", op):
            m = re.match(r"[afdil]load(?:_(\d))?$", op)
            slot = int(m.group(1)) if m.group(1) is not None else int(re.search(r"load\s+(\d+)", line).group(1))
            stack.append(locals_map.get(slot, ZERO if op[0] in "fdil" else None))
        elif re.match(r"[afdil]store(?:_(\d))?$", op):
            m = re.match(r"[afdil]store(?:_(\d))?$", op)
            slot = int(m.group(1)) if m.group(1) is not None else int(re.search(r"store\s+(\d+)", line).group(1))
            locals_map[slot] = stack.pop() if stack else ZERO
        elif op in ("fadd", "dadd", "iadd"):
            b, a = as_val(stack.pop() if stack else ZERO), as_val(stack.pop() if stack else ZERO)
            stack.append(_add(a, b))
        elif op in ("fsub", "dsub", "isub"):
            b, a = as_val(stack.pop() if stack else ZERO), as_val(stack.pop() if stack else ZERO)
            stack.append(_sub(a, b))
        elif op in ("fmul", "dmul", "imul"):
            b, a = as_val(stack.pop() if stack else ZERO), as_val(stack.pop() if stack else ZERO)
            stack.append(_mul(a, b))
        elif op in ("fdiv", "ddiv", "idiv"):
            b, a = as_val(stack.pop() if stack else ZERO), as_val(stack.pop() if stack else ZERO)
            stack.append(_div(a, b))
        elif op in ("fneg", "dneg", "ineg"):
            stack.append(_neg(as_val(stack.pop() if stack else ZERO)))
        elif op in ("i2f", "f2d", "d2f", "i2d", "f2i", "d2i", "l2f", "l2d"):
            pass
        elif op == "dup":
            if stack:
                stack.append(stack[-1])
        elif op == "dup2":
            if len(stack) >= 2:
                stack.extend(stack[-2:])
        elif op in ("pop", "pop2"):
            if stack:
                stack.pop()
            if op == "pop2" and stack:
                stack.pop()
        elif op == "getfield":
            recv = stack.pop() if stack else None
            m = re.search(r"Field (?:[\w/$]+\.)?(\w+):(\S+)", line)
            fname, ftype = (m.group(1), m.group(2)) if m else ("", "")
            if "AdvancedModelBox" in ftype and not ftype.startswith("["):
                stack.append(("bone", fname))
            elif "[Lcom/github/alexthe666/citadel/client/model/AdvancedModelBox;" in ftype:
                stack.append(("bone_arr_field", fname))
            elif isinstance(recv, tuple) and recv[0] == "bone" and fname in BONE_FIELD_IDX:
                stack.append(SVal(bone_base=(recv[1], BONE_FIELD_IDX[fname])))
            elif fname in ("tickCount", "f_19797_"):
                # ageInTicks = tickCount + partialTicks
                stack.append(SVal(expr="(s.age - s.partial)"))
            elif fname in ("shakeTime", "hurtTime"):
                stack.append(SVal(expr="m.hurt_time as f32"))
            else:
                stack.append(ZERO)
        elif op == "getstatic":
            m = re.search(r"Field (?:[\w/$]+\.)?(\w+):(\S+)", line)
            fname = m.group(1) if m else ""
            stack.append(SVal(math.pi) if fname == "PI" else ZERO)
        elif op == "anewarray":
            if stack:
                stack.pop()
            stack.append({"bones": []})
        elif op == "aastore":
            val = stack.pop() if stack else None
            if stack:
                stack.pop()
            arr = stack.pop() if stack else None
            if isinstance(arr, dict) and "bones" in arr and isinstance(val, tuple) and val[0] == "bone":
                arr["bones"].append(val[1])
        elif op == "putfield":
            val = stack.pop() if stack else None
            recv = stack.pop() if stack else None
            m = re.search(r"Field (?:[\w/$]+\.)?(\w+):(\S+)", line)
            fname = m.group(1) if m else ""
            if (
                isinstance(recv, tuple) and recv[0] == "bone" and recv[1] in valid_bones
                and fname in BONE_FIELD_IDX and isinstance(val, SVal)
                and val.bone_base == (recv[1], BONE_FIELD_IDX[fname])
            ):
                delta = SVal(val.c, val.expr)
                if delta.valid and not delta.is_zero:
                    out.append(f'p.get("{recv[1]}")[{BONE_FIELD_IDX[fname]}] += {delta.rust()};')
        elif op in ("invokevirtual", "invokespecial", "invokestatic", "invokeinterface"):
            m = re.search(r"// (?:Method|InterfaceMethod) ([\w/$.\"<>]+):(\([^)]*\)\S+)", line)
            if not m:
                continue
            full_name, desc = m.group(1), m.group(2)
            meth = full_name.rsplit(".", 1)[-1].rsplit("/", 1)[-1]
            ptypes = _desc_param_types(desc)
            args = [stack.pop() if stack else ZERO for _ in range(len(ptypes))][::-1]
            recv = stack.pop() if (op != "invokestatic" and stack) else None

            if op == "invokespecial" and meth in ("setupAnim", "m_6973_"):
                sup = java_facts.super_class(cp, cls)
                if sup:
                    out += _extract_ac_model_anims(cp, sup, valid_bones, depth + 1)
                continue

            # Inline private/protected helper methods on `this` (e.g. `animateLegWalking`, `animateFlight`)
            if (
                op in ("invokevirtual", "invokespecial")
                and isinstance(recv, tuple) and recv[0] == "this"
                and meth not in SKIP_HELPERS
                and meth not in ("walk", "flap", "swing", "bob", "chainWave", "chainSwing", "chainFlap",
                                 "faceTarget", "progressRotationPrev", "progressPositionPrev")
                and desc.endswith(")V")
                and helper_depth < 2
            ):
                # Find matching helper signature in `meths`
                helper_body = None
                for hsig, hbody in meths.items():
                    if f" {meth}(" in hsig and len(hbody.splitlines()) > 5:
                        # match arg count
                        inner_s = hsig[hsig.index("(") + 1:hsig.index(")")]
                        hcnt = 0 if not inner_s.strip() else len(inner_s.split(","))
                        if hcnt == len(ptypes):
                            helper_body = hbody
                            break
                if helper_body is not None:
                    h_locals: dict[int, object] = {0: ("this",)}
                    slot = 1
                    for pt, av in zip(ptypes, args):
                        h_locals[slot] = av
                        slot += 2 if pt in ("D", "J") else 1
                    _exec_ac_bytecode(cp, cls, meths, helper_body, h_locals, valid_bones, out, depth, helper_depth + 1)
                    continue

            # Citadel calls
            if meth in ("walk", "flap", "swing") and len(args) == 8 and isinstance(args[0], tuple) and args[0][0] == "bone":
                bone = args[0][1]
                sp, deg, inv, off, wt, f_arg, f1 = as_val(args[1]), as_val(args[2]), is_bool_true(args[3]), as_val(args[4]), as_val(args[5]), as_val(args[6]), as_val(args[7])
                if bone in valid_bones and not f1.is_zero and not deg.is_zero and all(x.valid and x.bone_base is None for x in (sp, deg, off, wt, f_arg, f1)):
                    out.append(f'{meth}(p, "{bone}", {sp.rust()}, {deg.rust()}, {str(inv).lower()}, {off.rust()}, {wt.rust()}, {f_arg.rust()}, {f1.rust()});')
                continue
            if meth in ("walk", "flap", "swing") and len(args) == 7 and isinstance(recv, tuple) and recv[0] == "bone":
                bone = recv[1]
                sp, deg, inv, off, wt, f_arg, f1 = as_val(args[0]), as_val(args[1]), is_bool_true(args[2]), as_val(args[3]), as_val(args[4]), as_val(args[5]), as_val(args[6])
                if bone in valid_bones and not f1.is_zero and not deg.is_zero and all(x.valid and x.bone_base is None for x in (sp, deg, off, wt, f_arg, f1)):
                    out.append(f'{meth}(p, "{bone}", {sp.rust()}, {deg.rust()}, {str(inv).lower()}, {off.rust()}, {wt.rust()}, {f_arg.rust()}, {f1.rust()});')
                continue
            if meth == "bob" and len(args) == 6 and isinstance(args[0], tuple) and args[0][0] == "bone":
                bone = args[0][1]
                sp, deg, bnc, f_arg, f1 = as_val(args[1]), as_val(args[2]), is_bool_true(args[3]), as_val(args[4]), as_val(args[5])
                if bone in valid_bones and not f1.is_zero and not deg.is_zero and all(x.valid and x.bone_base is None for x in (sp, deg, f_arg, f1)):
                    out.append(f'bob(p, "{bone}", {sp.rust()}, {deg.rust()}, {str(bnc).lower()}, {f_arg.rust()}, {f1.rust()});')
                continue
            if meth == "bob" and len(args) == 5 and isinstance(recv, tuple) and recv[0] == "bone":
                bone = recv[1]
                sp, deg, bnc, f_arg, f1 = as_val(args[0]), as_val(args[1]), is_bool_true(args[2]), as_val(args[3]), as_val(args[4])
                if bone in valid_bones and not f1.is_zero and not deg.is_zero and all(x.valid and x.bone_base is None for x in (sp, deg, f_arg, f1)):
                    out.append(f'bob(p, "{bone}", {sp.rust()}, {deg.rust()}, {str(bnc).lower()}, {f_arg.rust()}, {f1.rust()});')
                continue
            if meth in ("chainWave", "chainSwing", "chainFlap") and len(args) == 6 and isinstance(args[0], dict):
                bones = [b for b in args[0]["bones"] if b in valid_bones]
                sp, deg, roff, f_arg, f1 = as_val(args[1]), as_val(args[2]), as_val(args[3]), as_val(args[4]), as_val(args[5])
                fn_name = {"chainWave": "chain_wave", "chainSwing": "chain_swing", "chainFlap": "chain_flap"}[meth]
                if bones and not f1.is_zero and not deg.is_zero and all(x.valid and x.bone_base is None for x in (sp, deg, roff, f_arg, f1)):
                    blist = ", ".join(f'"{b}"' for b in bones)
                    out.append(f'{fn_name}(p, &[{blist}], {sp.rust()}, {deg.rust()}, f64::from({roff.rust()}), {f_arg.rust()}, {f1.rust()});')
                continue
            if meth == "faceTarget" and len(args) == 4 and isinstance(args[3], dict):
                bones = [b for b in args[3]["bones"] if b in valid_bones]
                div = as_val(args[2])
                if bones and div.valid and not div.is_zero:
                    blist = ", ".join(f'"{b}"' for b in bones)
                    out.append(f'face_target(p, s.y_rot, s.x_rot, {div.rust()}, &[{blist}]);')
                continue
            if meth in ("progressRotationPrev", "progressPositionPrev") and len(args) == 6 and isinstance(args[0], tuple) and args[0][0] == "bone":
                bone = args[0][1]
                prog, x, y, z, mx = as_val(args[1]), as_val(args[2]), as_val(args[3]), as_val(args[4]), as_val(args[5])
                fn_name = "progress_rotation_prev" if meth == "progressRotationPrev" else "progress_position_prev"
                if bone in valid_bones and not prog.is_zero and not mx.is_zero and all(v.valid and v.bone_base is None for v in (prog, x, y, z, mx)):
                    out.append(f'{fn_name}(p, "{bone}", {prog.rust()}, {x.rust()}, {y.rust()}, {z.rust()}, {mx.rust()});')
                continue

            # Return values for math / getters
            if not desc.endswith(")V"):
                if meth == "walkValue" and len(args) == 6:
                    a0, a1, a2, a3, a4, inv = as_val(args[0]), as_val(args[1]), as_val(args[2]), as_val(args[3]), as_val(args[4]), is_bool_true(args[5])
                    if not a1.is_zero and not a4.is_zero and all(x.valid and x.bone_base is None for x in (a0, a1, a2, a3, a4)):
                        stack.append(SVal(expr=f"walk_value({a0.rust()}, {a1.rust()}, {a2.rust()}, {a3.rust()}, {a4.rust()}, {str(inv).lower()})"))
                    else:
                        stack.append(ZERO)
                elif meth in ("min",) and len(args) == 2:
                    a, b = as_val(args[0]), as_val(args[1])
                    if a.c is not None and b.c is not None and a.bone_base is None and b.bone_base is None:
                        stack.append(SVal(min(a.c, b.c)))
                    elif a.valid and b.valid and a.bone_base is None and b.bone_base is None:
                        stack.append(SVal(expr=f"f32::min({a.rust()}, {b.rust()})"))
                    else:
                        stack.append(ZERO)
                elif meth == "max" and len(args) == 2:
                    a, b = as_val(args[0]), as_val(args[1])
                    if a.c is not None and b.c is not None and a.bone_base is None and b.bone_base is None:
                        stack.append(SVal(max(a.c, b.c)))
                    elif a.valid and b.valid and a.bone_base is None and b.bone_base is None:
                        stack.append(SVal(expr=f"f32::max({a.rust()}, {b.rust()})"))
                    else:
                        stack.append(ZERO)
                elif meth in ("clamp", "m_14036_") and len(args) == 3:
                    a, lo, hi = as_val(args[0]), as_val(args[1]), as_val(args[2])
                    if a.c is not None and lo.c is not None and hi.c is not None:
                        stack.append(SVal(max(lo.c, min(hi.c, a.c))))
                    elif a.valid and lo.valid and hi.valid and all(x.bone_base is None for x in (a, lo, hi)):
                        stack.append(SVal(expr=f"f32::clamp({a.rust()}, {lo.rust()}, {hi.rust()})"))
                    else:
                        stack.append(ZERO)
                elif meth == "abs" and len(args) == 1:
                    a = as_val(args[0])
                    if a.c is not None and a.bone_base is None:
                        stack.append(SVal(abs(a.c)))
                    elif a.valid and a.bone_base is None:
                        stack.append(SVal(expr=f"f32::abs({a.rust()})"))
                    else:
                        stack.append(ZERO)
                elif meth in ("sin", "m_14031_") and len(args) == 1:
                    a = as_val(args[0])
                    if a.c is not None and a.bone_base is None:
                        stack.append(SVal(math.sin(a.c)))
                    elif a.valid and a.bone_base is None:
                        stack.append(SVal(expr=f"f32::sin({a.rust()})"))
                    else:
                        stack.append(ZERO)
                elif meth in ("cos", "m_14089_") and len(args) == 1:
                    a = as_val(args[0])
                    if a.c is not None and a.bone_base is None:
                        stack.append(SVal(math.cos(a.c)))
                    elif a.valid and a.bone_base is None:
                        stack.append(SVal(expr=f"f32::cos({a.rust()})"))
                    else:
                        stack.append(ZERO)
                elif meth == "pow" and len(args) == 2:
                    a, b = as_val(args[0]), as_val(args[1])
                    if a.c is not None and b.c is not None and a.bone_base is None and b.bone_base is None:
                        try:
                            stack.append(SVal(math.pow(a.c, b.c)))
                        except ValueError:
                            stack.append(ZERO)
                    elif a.valid and b.valid and a.bone_base is None and b.bone_base is None:
                        stack.append(SVal(expr=f"f32::powf({a.rust()}, {b.rust()})"))
                    else:
                        stack.append(ZERO)
                elif meth in ("rad", "toRadians") and len(args) == 1:
                    a = as_val(args[0])
                    if a.c is not None and a.bone_base is None:
                        stack.append(SVal(a.c * math.pi / 180.0))
                    elif a.valid and a.bone_base is None:
                        stack.append(SVal(expr=f"rad({a.rust()})"))
                    else:
                        stack.append(ZERO)
                elif any(k in full_name or k in meth for k in (
                    "m_20069_", "m_20072_", "m_20096_", "m_21827_", "Progress", "isSitting",
                    "isFlying", "WalkAnimPosition", "WalkAnimSpeed", "SwimAmount", "LandProgress",
                )):
                    stack.append(_entity_progress_val(meth))
                else:
                    stack.append(ZERO)


def _extract_ac_model_anims(cp: str, cls: str, valid_bones: set[str], depth: int = 0) -> list[str]:
    if depth > 3 or not cls.startswith("com.github.alexmodguy"):
        return []
    txt = java_facts.javap(cp, cls)
    meths = java_facts.split_methods(txt)
    code = None
    for sig, body in meths.items():
        if ("setupAnim(" in sig or "m_6973_(" in sig) and "AdvancedModelBox" not in sig:
            if len(body.splitlines()) > 12:
                code = body
                break
    if code is None:
        sup = java_facts.super_class(cp, cls)
        return _extract_ac_model_anims(cp, sup, valid_bones, depth + 1) if sup else []

    locals_map: dict[int, object] = {
        0: ("this",),
        1: ("entity",),
        2: SVal(expr="s.pos"),
        3: SVal(expr="s.speed"),
        4: SVal(expr="s.age"),
        5: SVal(expr="s.y_rot"),
        6: SVal(expr="s.x_rot"),
    }
    out: list[str] = []
    _exec_ac_bytecode(cp, cls, meths, code, locals_map, valid_bones, out, depth, 0)
    return out


# ------------------------------------------------------------------ Alex's Mobs Java source extractor
def _split_args(s: str) -> list[str]:
    out, depth, cur, i, q = [], 0, "", 0, None
    while i < len(s):
        ch = s[i]
        if q:
            cur += ch
            if ch == "\\":
                cur += s[i + 1]
                i += 1
            elif ch == q:
                q = None
        elif ch in "\"'":
            q = ch
            cur += ch
        elif ch in "([{":
            depth += 1
            cur += ch
        elif ch in ")]}":
            depth -= 1
            cur += ch
        elif ch == "," and depth == 0:
            out.append(cur.strip())
            cur = ""
        else:
            cur += ch
        i += 1
    if cur.strip():
        out.append(cur.strip())
    return out


def _balanced(s: str, start: int, o: str = "(", c: str = ")") -> int:
    depth, i = 0, start
    while i < len(s):
        if s[i] == o:
            depth += 1
        elif s[i] == c:
            depth -= 1
            if depth == 0:
                return i + 1
        i += 1
    return len(s)


def _progress_scale(body: str, vname: str) -> float:
    """The Java progress range of local `vname`, read from the model body: the
    max of a `progress*Prev(..., vname, ..., MAX)` call, else `vname * 0.2`
    (raw 0..5 normalized), else 1.0 (already normalized)."""
    pm = re.search(
        rf"progress(?:Rotation|Position)Prev\([^,]+,\s*{re.escape(vname)}\b[^,]*,[^,]+,[^,]+,[^,]+,\s*([0-9.]+)[fF]?\s*\)",
        body,
    )
    if pm:
        return float(pm.group(1))
    if re.search(rf"\b{re.escape(vname)}\s*\*\s*0\.2[fF]?(?![\d])", body):
        return 5.0
    return 1.0


def _eval_am_expr(expr: str, env: dict[str, SVal]) -> SVal:
    """Evaluate a Java arithmetic expression over known locals and `{limbSwing, limbSwingAmount, ageInTicks}`."""
    e = expr.strip()
    if not e:
        return ZERO
    # Strip outer parens if balanced
    while e.startswith("(") and _balanced(e, 0, "(", ")") == len(e):
        e = e[1:-1].strip()
    # Strip Java casts
    e = re.sub(r"\((?:float|double|int)\)", "", e).strip()
    e = re.sub(r"(\d+(?:\.\d*)?|\.\d+)[fFdD]\b", r"\1", e)
    e = e.replace("Math.PI", str(math.pi)).replace("Mth.PI", str(math.pi))
    # Known resting entity getters -> 0.0
    e = re.sub(r"\bentity(?:In)?\.get(?:FacingCamera|Bask|Dance|Sleep|Charge|Attack|Grab|Eat|Stand|Dig|Burrow|Scream|Sting|Spit|Tongue|Roll|Curl|Swell|Inflate|Open|Mouth|Jaw|Clasp|Strike)\w*\([^)]*\)", "0.0", e)
    # Ternary `entity.isInWater() ? A : B` or `young ? A : B` or `entity.isBaby() ? A : B`
    tm = re.fullmatch(r"(.+?)\s*\?\s*([^:]+):(.+)", e)
    if tm:
        cnd, ta, tb = tm.group(1).strip(), tm.group(2).strip(), tm.group(3).strip()
        a, b = _eval_am_expr(ta, env), _eval_am_expr(tb, env)
        if a.valid and b.valid:
            if re.search(r"isInWater|isInWaterOrBubble", cnd):
                neg = cnd.startswith("!")
                return SVal(expr=f"(if {'!' if neg else ''}in_water {{ {a.rust()} }} else {{ {b.rust()} }})")
            if cnd in ("young", "this.young") or "isBaby()" in cnd:
                return SVal(expr=f"(if m.is_baby() {{ {a.rust()} }} else {{ {b.rust()} }})")
            if "onGround()" in cnd:
                neg = cnd.startswith("!")
                return SVal(expr=f"(if {'!' if neg else ''}m.on_ground {{ {a.rust()} }} else {{ {b.rust()} }})")
            # Special state ternary (`isRunning ? fast : normal`) -> take the resting false branch `b`!
            return b
        return UNKNOWN
    # Replace `Maths.rad(X)`
    e = re.sub(r"(?:Maths|AMMath)\.rad\(([^)]+)\)", r"((\1) * 0.017453292)", e)
    # Handle single function call `Math.min`, `Math.max`, `Mth.clamp`, `Math.sin`, `Math.cos`, `Mth.sin`, `Mth.cos`
    fm = re.fullmatch(r"(?:Math|Mth)\.(min|max|clamp|sin|cos|abs)\((.+)\)", e)
    if fm:
        fn, raw_args = fm.group(1), _split_args(fm.group(2))
        vals = [_eval_am_expr(x, env) for x in raw_args]
        if all(v.valid for v in vals):
            if fn in ("min", "max") and len(vals) == 2:
                if vals[0].c is not None and vals[1].c is not None:
                    return SVal(min(vals[0].c, vals[1].c) if fn == "min" else max(vals[0].c, vals[1].c))
                return SVal(expr=f"f32::{fn}({vals[0].rust()}, {vals[1].rust()})")
            if fn == "clamp" and len(vals) == 3:
                if vals[0].c is not None and vals[1].c is not None and vals[2].c is not None:
                    return SVal(max(vals[1].c, min(vals[2].c, vals[0].c)))
                return SVal(expr=f"f32::clamp({vals[0].rust()}, {vals[1].rust()}, {vals[2].rust()})")
            if fn in ("sin", "cos", "abs") and len(vals) == 1:
                if vals[0].c is not None:
                    return SVal({"sin": math.sin, "cos": math.cos, "abs": abs}[fn](vals[0].c))
                return SVal(expr=f"f32::{fn}({vals[0].rust()})")
        return UNKNOWN
    if "(" in e and re.search(r"[A-Za-z_]\w*\s*\(", e):
        return UNKNOWN
    ids = set(re.findall(r"\b[A-Za-z_]\w*\b", e))
    if any(i not in env for i in ids):
        return UNKNOWN
    if all(env[i].c is not None for i in ids):
        try:
            loc = {i: env[i].c for i in ids}
            return SVal(float(eval(e, {"__builtins__": {}}, loc)))
        except Exception:
            return UNKNOWN

    class Sym:
        def __init__(self, v: SVal): self.v = v
        def __add__(self, o): return Sym(_add(self.v, o.v if isinstance(o, Sym) else SVal(float(o))))
        def __radd__(self, o): return Sym(_add(SVal(float(o)), self.v))
        def __sub__(self, o): return Sym(_sub(self.v, o.v if isinstance(o, Sym) else SVal(float(o))))
        def __rsub__(self, o): return Sym(_sub(SVal(float(o)), self.v))
        def __mul__(self, o): return Sym(_mul(self.v, o.v if isinstance(o, Sym) else SVal(float(o))))
        def __rmul__(self, o): return Sym(_mul(SVal(float(o)), self.v))
        def __truediv__(self, o): return Sym(_div(self.v, o.v if isinstance(o, Sym) else SVal(float(o))))
        def __rtruediv__(self, o): return Sym(_div(SVal(float(o)), self.v))
        def __neg__(self): return Sym(_neg(self.v))
        def __pos__(self): return self

    try:
        loc = {i: Sym(env[i]) for i in ids}
        r = eval(e, {"__builtins__": {}}, loc)
        return r.v if isinstance(r, Sym) else SVal(float(r))
    except Exception:
        return UNKNOWN


def _eval_am_cond(cond: str, env: dict[str, SVal]) -> str:
    """Classify an `if (cond)` block in Alex's Mobs:
    returns `'always_true'`, `'always_false'`, or a Rust boolean expression string."""
    c = cond.strip()
    while c.startswith("(") and _balanced(c, 0, "(", ")") == len(c):
        c = c[1:-1].strip()
    # Direct live mob state booleans
    if re.fullmatch(r"!?[\w.]+\.(?:isInWater|isInWaterOrBubble)\(\)", c):
        return "!in_water" if c.startswith("!") else "in_water"
    if re.fullmatch(r"!?[\w.]+\.onGround\(\)", c):
        return "!m.on_ground" if c.startswith("!") else "m.on_ground"
    if re.fullmatch(r"!?[\w.]+\.isSitting\(\)", c):
        return "!m.extra.sitting" if c.startswith("!") else "m.extra.sitting"
    if c in ("young", "this.young") or re.fullmatch(r"[\w.]+\.isBaby\(\)", c):
        return "m.is_baby()"
    if c in ("!young", "!this.young") or re.fullmatch(r"![\w.]+\.isBaby\(\)", c):
        return "!m.is_baby()"
    # Numeric comparison `<lhs> (>|>=|<|<=|==|!=) <rhs>`
    cm = re.fullmatch(r"([^<>=!&|]+?)\s*(>=|<=|==|!=|>|<)\s*([^<>=!&|]+)", c)
    if cm:
        lhs = _eval_am_expr(cm.group(1), env)
        op = cm.group(2)
        rhs = _eval_am_expr(cm.group(3), env)
        if lhs.valid and rhs.valid:
            if lhs.c is not None and rhs.c is not None:
                a, b = lhs.c, rhs.c
                res = {">": a > b, ">=": a >= b, "<": a < b, "<=": a <= b, "==": abs(a - b) < 1e-7, "!=": abs(a - b) >= 1e-7}[op]
                return "always_true" if res else "always_false"
            # Live symbolic comparison (e.g. `flyProgress > 0` where `flyProgress` is `(fly_p * 5.0)`)
            return f"{lhs.rust()} {op} {rhs.rust()}"
    # Compound `&&` / `||` containing any zero progress -> false for `&&`
    if "&&" in c:
        parts = [_eval_am_cond(p, env) for p in c.split("&&")]
        if "always_false" in parts:
            return "always_false"
        live = [p for p in parts if p != "always_true"]
        return "always_true" if not live else " && ".join(live)
    # Any special entity boolean (`entity.isRunning()`, `entity.isCharging()`, `entity.isSpinning()`, `getPrevMimicState() != null`, etc.)
    return "always_false"


def _extract_am_model_anims(java_path: Path, valid_bones: set[str]) -> list[str]:
    t = java_path.read_text("utf-8", errors="replace")
    t = re.sub(r"/\*.*?\*/", "", t, flags=re.S)
    t = re.sub(r"//.*", "", t)
    m = re.search(r"void\s+setupAnim\s*\(([^)]+)\)\s*\{", t)
    if not m:
        return []
    params = [p.strip().split()[-1] for p in m.group(1).split(",") if p.strip()]
    if len(params) < 6:
        return []
    body = t[m.end():_balanced(t, m.end() - 1, "{", "}") - 1]

    env: dict[str, SVal] = {
        params[1]: SVal(expr="s.pos"),
        params[2]: SVal(expr="s.speed"),
        params[3]: SVal(expr="s.age"),
        params[4]: SVal(expr="s.y_rot"),
        params[5]: SVal(expr="s.x_rot"),
    }
    bone_arrays: dict[str, list[str]] = {}
    for am in re.finditer(r"AdvancedModelBox\[\]\s+(\w+)\s*=\s*new\s+AdvancedModelBox\[\]\s*\{([^}]+)\}", body):
        bone_arrays[am.group(1)] = [x.strip() for x in am.group(2).split(",") if x.strip() in valid_bones]

    out: list[str] = []
    # Stack of active brace scopes: each entry is (mode, prev_cond_taken)
    # mode in {"keep", "skip", "emit"}
    scopes: list[tuple[str, bool]] = []

    def is_skipping() -> bool:
        return any(s[0] == "skip" for s in scopes)

    for raw_line in body.splitlines():
        line = raw_line.strip()
        if not line:
            continue

        # Handle `} else if (...) {` or `} else {`
        eim = re.match(r"\}\s*else\s+if\s*\((.+)\)\s*\{$", line)
        if eim and scopes:
            prev_mode, prev_taken = scopes.pop()
            if prev_mode == "emit":
                if not is_skipping():
                    out.append("}")
            if is_skipping() or prev_taken:
                scopes.append(("skip", True))
            else:
                res = _eval_am_cond(eim.group(1), env)
                if res == "always_true":
                    scopes.append(("keep", True))
                elif res == "always_false":
                    scopes.append(("skip", False))
                else:
                    if prev_mode == "emit" and out and out[-1] == "}":
                        out[-1] = f"}} else if {res} {{"
                    else:
                        out.append(f"if {res} {{")
                    scopes.append(("emit", False))
            continue

        if re.match(r"\}\s*else\s*\{$", line) and scopes:
            prev_mode, prev_taken = scopes.pop()
            if prev_mode == "emit":
                if not is_skipping():
                    out.append("} else {")
                scopes.append(("emit", True))
            elif is_skipping() or prev_taken:
                scopes.append(("skip", True))
            else:
                scopes.append(("keep", True))
            continue

        # Closing brace `}`
        if line == "}":
            if scopes:
                prev_mode, _ = scopes.pop()
                if prev_mode == "emit" and not is_skipping():
                    out.append("}")
            continue

        # Opening `if (...) {`
        im = re.match(r"if\s*\((.+)\)\s*\{$", line)
        if im:
            if is_skipping():
                scopes.append(("skip", True))
            else:
                res = _eval_am_cond(im.group(1), env)
                if res == "always_true":
                    scopes.append(("keep", True))
                elif res == "always_false":
                    scopes.append(("skip", False))
                else:
                    out.append(f"if {res} {{")
                    scopes.append(("emit", False))
            continue

        # Track other braces (`for (...) {`, `switch (...) {`, etc.)
        if line.endswith("{"):
            scopes.append(("skip", True))
            continue

        if is_skipping():
            continue

        # Local float declaration or reassignment: `(float )?var = expr;`
        vm = re.match(r"(?:(?:final\s+)?(?:float|double)\s+)?(\w+)\s*=\s*([^;]+);", line)
        if vm and not line.startswith(("this.", "p.", "return")):
            vname, vexpr = vm.group(1), vm.group(2).strip()
            low = vname.lower()
            val = _eval_am_expr(vexpr, env)
            if val.valid:
                env[vname] = val
            else:
                scale = _progress_scale(body, vname)
                def _scaled(sym: str) -> SVal:
                    return SVal(expr=sym) if abs(scale - 1.0) < 1e-6 else SVal(expr=f"({sym} * {scale})")
                if "swimprogress" in low:
                    env[vname] = _scaled("swim_p")
                elif "flyprogress" in low:
                    env[vname] = _scaled("fly_p")
                elif "sitprogress" in low:
                    env[vname] = _scaled("sit_p")
                elif "groundprogress" in low or "landprogress" in low:
                    env[vname] = _scaled("ground_p")
                elif any(k in low for k in ("progress", "time", "lerp")) and "partial" not in low:
                    env[vname] = ZERO
                elif "progress" in vexpr.lower() or "entity" in vexpr.lower():
                    env[vname] = ZERO
                else:
                    env[vname] = UNKNOWN
            continue

        # Citadel calls
        cm = re.match(
            r"(?:this\.)?(walk|flap|swing|bob|chainWave|chainSwing|chainFlap|faceTarget|progressRotationPrev|progressPositionPrev)\s*\((.+)\)\s*;$",
            line,
        )
        if cm:
            meth, arg_s = cm.group(1), cm.group(2)
            args = _split_args(arg_s)
            if meth in ("walk", "flap", "swing") and len(args) == 8:
                bone = args[0].replace("this.", "").strip()
                sp, deg = _eval_am_expr(args[1], env), _eval_am_expr(args[2], env)
                inv = args[3].strip() == "true"
                off, wt = _eval_am_expr(args[4], env), _eval_am_expr(args[5], env)
                f_arg, f1 = _eval_am_expr(args[6], env), _eval_am_expr(args[7], env)
                if bone in valid_bones and not f1.is_zero and not deg.is_zero and all(x.valid for x in (sp, deg, off, wt, f_arg, f1)):
                    out.append(f'{meth}(p, "{bone}", {sp.rust()}, {deg.rust()}, {str(inv).lower()}, {off.rust()}, {wt.rust()}, {f_arg.rust()}, {f1.rust()});')
            elif meth == "bob" and len(args) == 6:
                bone = args[0].replace("this.", "").strip()
                sp, deg = _eval_am_expr(args[1], env), _eval_am_expr(args[2], env)
                bnc = args[3].strip() == "true"
                f_arg, f1 = _eval_am_expr(args[4], env), _eval_am_expr(args[5], env)
                if bone in valid_bones and not f1.is_zero and not deg.is_zero and all(x.valid for x in (sp, deg, f_arg, f1)):
                    out.append(f'bob(p, "{bone}", {sp.rust()}, {deg.rust()}, {str(bnc).lower()}, {f_arg.rust()}, {f1.rust()});')
            elif meth in ("chainWave", "chainSwing", "chainFlap") and len(args) == 6:
                aname = args[0].strip()
                bones = bone_arrays.get(aname) or [x.strip() for x in re.findall(r"\b(\w+)\b", aname) if x in valid_bones]
                sp, deg, roff = _eval_am_expr(args[1], env), _eval_am_expr(args[2], env), _eval_am_expr(args[3], env)
                f_arg, f1 = _eval_am_expr(args[4], env), _eval_am_expr(args[5], env)
                fn_name = {"chainWave": "chain_wave", "chainSwing": "chain_swing", "chainFlap": "chain_flap"}[meth]
                if bones and not f1.is_zero and not deg.is_zero and all(x.valid for x in (sp, deg, roff, f_arg, f1)):
                    blist = ", ".join(f'"{b}"' for b in bones)
                    out.append(f'{fn_name}(p, &[{blist}], {sp.rust()}, {deg.rust()}, f64::from({roff.rust()}), {f_arg.rust()}, {f1.rust()});')
            elif meth == "faceTarget" and len(args) >= 4:
                div = _eval_am_expr(args[2], env)
                bones = [a.replace("this.", "").strip() for a in args[3:] if a.replace("this.", "").strip() in valid_bones]
                if bones and div.valid and not div.is_zero:
                    blist = ", ".join(f'"{b}"' for b in bones)
                    out.append(f'face_target(p, s.y_rot, s.x_rot, {div.rust()}, &[{blist}]);')
            elif meth in ("progressRotationPrev", "progressPositionPrev") and len(args) == 6:
                bone = args[0].replace("this.", "").strip()
                prog = _eval_am_expr(args[1], env)
                x, y, z, mx = _eval_am_expr(args[2], env), _eval_am_expr(args[3], env), _eval_am_expr(args[4], env), _eval_am_expr(args[5], env)
                fn_name = "progress_rotation_prev" if meth == "progressRotationPrev" else "progress_position_prev"
                if bone in valid_bones and not prog.is_zero and not mx.is_zero and all(v.valid for v in (prog, x, y, z, mx)):
                    out.append(f'{fn_name}(p, "{bone}", {prog.rust()}, {x.rust()}, {y.rust()}, {z.rust()}, {mx.rust()});')
            continue

        # Direct head rotation: `this.head.rotateAngleY += netHeadYaw / (180F / (float) Math.PI);`
        hm = re.match(r"(?:this\.)?(\w+)\.rotateAngle([XY])\s*\+=\s*(.+);", line)
        if hm:
            bone, axis, expr = hm.group(1), hm.group(2), hm.group(3)
            if bone in valid_bones:
                if params[4] in expr and axis == "Y":
                    out.append(f'p.get("{bone}")[4] += rad(s.y_rot);')
                elif params[5] in expr and axis == "X":
                    out.append(f'p.get("{bone}")[3] += rad(s.x_rot);')

    # Strip empty `if cond { }` / `if cond { } else { }` blocks cleanly
    cleaned = _prune_empty_ifs(out)
    return cleaned


def _prune_empty_ifs(lines: list[str]) -> list[str]:
    changed = True
    cur = list(lines)
    while changed:
        changed = False
        nxt = []
        i = 0
        while i < len(cur):
            if i + 1 < len(cur) and cur[i].startswith("if ") and cur[i].endswith("{") and cur[i + 1] == "}":
                i += 2
                changed = True
                continue
            if i + 2 < len(cur) and cur[i].startswith("if ") and cur[i].endswith("{") and cur[i + 1] == "} else {" and cur[i + 2] == "}":
                i += 3
                changed = True
                continue
            if i + 1 < len(cur) and cur[i] == "} else {" and cur[i + 1] == "}":
                nxt.append("}")
                i += 2
                changed = True
                continue
            nxt.append(cur[i])
            i += 1
        cur = nxt
    return cur


# ------------------------------------------------------------------ Model bone sets & Rust emitters
def _bones_in_rust_specs(paths: list[Path], spec_name: str) -> dict[str, set[str]]:
    out: dict[str, set[str]] = {}
    for p in paths:
        txt = p.read_text("utf-8", errors="replace")
        for m in re.finditer(rf"static\s+(MODEL_[A-Z0-9_]+)\s*:\s*&\[{spec_name}\]\s*=\s*&\[", txt):
            name = m.group(1)
            end = _balanced(txt, m.end() - 1, "[", "]")
            block = txt[m.end():end]
            out[name] = set(re.findall(r'name:\s*"([^"]+)"', block))
    return out


def _entity_to_model_const(path: Path) -> dict[str, str]:
    txt = path.read_text("utf-8", errors="replace")
    out = {}
    for m in re.finditer(r'm\.insert\(\s*"((?:alexscaves|alexsmobs):[^"]+)"\s*,\s*Arc::new\(build_(?:ac|am)_root\(\s*(MODEL_[A-Z0-9_]+)', txt, re.S):
        out[m.group(1)] = m.group(2)
    return out


def generate(ns: str) -> tuple[str | None, int, int]:
    """Return `(rust_text, entity_count, call_count)`."""
    if ns == "alexscaves":
        cp = str(ROOT / ".local/alexs-caves-java/extracted")
        mdir = ROOT / ".local/alexs-caves-java/extracted/com/github/alexmodguy/alexscaves/client/model"
        mfile = ROOT / "crates/horizon-client/src/mobs/citadel/alexscaves_models.rs"
        if not mdir.is_dir() or not mfile.is_file():
            return None, 0, 0
        bones_map = _bones_in_rust_specs([mfile], "AcPartSpec")
        ent_model = _entity_to_model_const(mfile)
        classes = {p.stem.lower(): p.stem for p in mdir.glob("*Model*.class")}
        arms, total_calls = [], 0
        for eid, mconst in sorted(ent_model.items()):
            cls = classes.get(mconst[6:].replace("_", "").lower())
            if not cls:
                continue
            vb = bones_map.get(mconst, set())
            calls = _extract_ac_model_anims(cp, f"com.github.alexmodguy.alexscaves.client.model.{cls}", vb)
            if not calls:
                continue
            total_calls += len(calls)
            arm = [f'        "{eid}" => {{'] + [f"            {c}" for c in calls] + ["            true", "        }"]
            arms.append("\n".join(arm))
        src_desc = "Alex's Caves jar bytecode (`*Model.setupAnim` / `m_6973_`)"
    elif ns == "alexsmobs":
        sdir = ROOT / ".local/alexsmobs-java/src/main/java/com/github/alexthe666/alexsmobs/client/model"
        p2 = ROOT / "crates/horizon-client/src/mobs/citadel/pack2_geo.rs"
        p3 = ROOT / "crates/horizon-client/src/mobs/citadel/pack3_models.rs"
        if not sdir.is_dir() or not p2.is_file() or not p3.is_file():
            return None, 0, 0
        bones_map = _bones_in_rust_specs([p2, p3], "AmPartSpec")
        ent_model = {**_entity_to_model_const(p2), **_entity_to_model_const(p3)}
        p2_txt = p2.read_text("utf-8", errors="replace")
        for m in re.finditer(r'"(alexsmobs:[^"]+)"\s*=>\s*(?:\(\s*)?(MODEL_[A-Z0-9_]+)', p2_txt):
            ent_model.setdefault(m.group(1), m.group(2))
        jfiles = {p.stem[5:].lower(): p for p in sdir.glob("Model*.java")}
        if "underminerdwarf" in jfiles:
            jfiles.setdefault("underminer", jfiles["underminerdwarf"])
        arms, total_calls = [], 0
        for eid, mconst in sorted(ent_model.items()):
            norm = mconst[6:].lower().replace("_", "")
            if norm.startswith("model"):
                norm = norm[5:]
            if norm.startswith("cavecentipede"):
                norm = "cavecentipede"
            jf = jfiles.get(norm)
            if not jf:
                continue
            vb = bones_map.get(mconst, set())
            calls = _extract_am_model_anims(jf, vb)
            if not calls:
                continue
            total_calls += sum(1 for c in calls if c.endswith(";"))
            arm = [f'        "{eid}" => {{'] + [f"            {c}" for c in calls] + ["            true", "        }"]
            arms.append("\n".join(arm))
        src_desc = "Alex's Mobs Java source (`Model*.java::setupAnim`)"
    else:
        return None, 0, 0

    body_all = "\n".join(arms)
    helpers = [
        h for h in (
            "bob", "chain_flap", "chain_swing", "chain_wave", "face_target", "flap",
            "progress_position_prev", "progress_rotation_prev", "rad", "swing", "walk", "walk_value",
        )
        if re.search(rf"\b{h}\(", body_all)
    ]
    uses_in_water = "in_water" in body_all or "swim_p" in body_all
    uses_swim_p = "swim_p" in body_all
    uses_fly_p = "fly_p" in body_all
    uses_sit_p = "sit_p" in body_all
    uses_ground_p = "ground_p" in body_all

    lines = [
        f"//! GENERATED by Mod Port Studio (`tools/studio/gen_citadel_anims.py`) from {src_desc}.",
        "//! Exact 1:1 Citadel walk/flap/swing/bob/chain/faceTarget/progress calls. Do not hand-edit.",
        "",
        f"use super::{{{', '.join(helpers)}}};" if helpers else "",
        "use crate::mobs::Mob;",
        "use crate::mobs::anim::{Poses, State};",
        "",
        "/// Applies 1:1 Java `setupAnim` pose for `m`; returns `true` when matched.",
        "#[allow(unused_variables, unused_parens, clippy::excessive_precision, clippy::unnecessary_cast, clippy::collapsible_else_if)]",
        "pub fn apply_java_anim(m: &Mob, s: &State, p: &mut Poses) -> bool {",
    ]
    if uses_in_water:
        lines.append("    let in_water = m.fluids.in_water;")
    # Interpolated Citadel progress, normalized 0..1 (`smooth_*_progress` divides Java's 0..5).
    if uses_swim_p:
        lines.append("    let swim_p: f32 = super::smooth_swim_progress(m, s);")
    if uses_fly_p:
        lines.append("    let fly_p: f32 = super::smooth_fly_progress(m, s);")
    if uses_sit_p:
        lines.append("    let sit_p: f32 = super::smooth_sit_progress(m, s);")
    if uses_ground_p:
        lines.append("    let ground_p: f32 = super::smooth_ground_progress(m, s);")
    lines += [
        "    match m.kind.id.as_str() {",
        *arms,
        "        _ => false,",
        "    }",
        "}",
        "",
    ]
    text = "\n".join(lines)
    # The audit's canonical hurt-shake form (`audit_animation_phase_regressions`):
    # `f32::max(hurt_time - partial, 0)` without the redundant argument parentheses.
    text = text.replace(
        "f32::max((m.hurt_time as f32 - s.partial), 0.0)",
        "f32::max(m.hurt_time as f32 - s.partial, 0.0)",
    )
    return _rustfmt(text), len(arms), total_calls


def generate_cached(ns: str) -> tuple[str | None, int, int]:
    """Cached wrapper around `generate(ns)` keyed on generator + jar/source + model files mtimes."""
    import json
    watch = [Path(__file__)]
    if ns == "alexscaves":
        watch += [
            ROOT / ".local/alexs-caves-java/alexscaves-2.0.2.jar",
            ROOT / "crates/horizon-client/src/mobs/citadel/alexscaves_models.rs",
        ]
    elif ns == "alexsmobs":
        watch += [
            ROOT / ".local/alexsmobs-java/src/main/java/com/github/alexthe666/alexsmobs/entity/AMEntityRegistry.java",
            ROOT / "crates/horizon-client/src/mobs/citadel/pack2_geo.rs",
            ROOT / "crates/horizon-client/src/mobs/citadel/pack3_models.rs",
        ]
    else:
        return None, 0, 0
    if not all(p.exists() for p in watch):
        return None, 0, 0
    stamp = [round(p.stat().st_mtime, 3) for p in watch]
    cache = ROOT / ".local/studio-cache" / f"citadel_anims_{ns}.json"
    if cache.is_file():
        try:
            d = json.loads(cache.read_text("utf-8"))
            if d.get("_stamp") == stamp and d.get("_v") == 1:
                return d["text"], int(d["n_mobs"]), int(d["n_calls"])
        except Exception:
            pass
    text, n_mobs, n_calls = generate(ns)
    if text is not None:
        cache.parent.mkdir(parents=True, exist_ok=True)
        cache.write_text(json.dumps({"_stamp": stamp, "_v": 1, "text": text, "n_mobs": n_mobs, "n_calls": n_calls}), "utf-8")
    return text, n_mobs, n_calls


if __name__ == "__main__":
    # `alexsmobs_anims.rs` carries hand-written 1:1 blocks (the laviathan model,
    # the hurt-shake lines) that this generator does not reproduce: diff before
    # writing over it.
    for ns in sys.argv[1:] or ["alexscaves", "alexsmobs"]:
        text, n_mobs, n_calls = generate(ns)
        if text is None:
            print(f"{ns}: skipped")
            continue
        OUT_PATHS[ns].write_text(text, "utf-8", newline="\n")
        print(f"{ns}: {n_mobs} mobs, {n_calls} 1:1 Citadel anim calls -> {OUT_PATHS[ns].name}")
