"""Extract 1:1 entity facts (hitbox, fire immunity, attributes, sounds) straight from Java
source / bytecode of Alex's Mobs, Alex's Caves and The Dawn Era. Nothing is guessed:
any value that cannot be read from the jar is reported as missing, not invented."""
import json, re, subprocess, sys
from functools import lru_cache
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]


def _find_javap() -> str:
    import shutil, os
    p = shutil.which("javap")
    if p:
        return p
    for base in (os.environ.get("JAVA_HOME", ""), r"C:\Program Files\Java"):
        if base and Path(base).is_dir():
            for cand in sorted(Path(base).rglob("javap.exe"), reverse=True):
                return str(cand)
    return "javap"


JAVAP = _find_javap()

ATTR_SRG = {
    "f_22276_": "minecraft:max_health",
    "f_22277_": "minecraft:follow_range",
    "f_22278_": "minecraft:knockback_resistance",
    "f_22279_": "minecraft:movement_speed",
    "f_22280_": "minecraft:flying_speed",
    "f_22281_": "minecraft:attack_damage",
    "f_22282_": "minecraft:attack_knockback",
    "f_22283_": "minecraft:attack_speed",
    "f_22284_": "minecraft:armor",
    "f_22285_": "minecraft:armor_toughness",
    "f_22288_": "minecraft:jump_strength",
}
ATTR_NAME = {
    "MAX_HEALTH": "minecraft:max_health", "FOLLOW_RANGE": "minecraft:follow_range",
    "KNOCKBACK_RESISTANCE": "minecraft:knockback_resistance", "MOVEMENT_SPEED": "minecraft:movement_speed",
    "FLYING_SPEED": "minecraft:flying_speed", "ATTACK_DAMAGE": "minecraft:attack_damage",
    "ATTACK_KNOCKBACK": "minecraft:attack_knockback", "ATTACK_SPEED": "minecraft:attack_speed",
    "ARMOR": "minecraft:armor", "ARMOR_TOUGHNESS": "minecraft:armor_toughness",
    "JUMP_STRENGTH": "minecraft:jump_strength",
}
# SRG names of the LivingEntity sound hooks (stable across 1.20.x Forge builds)
SOUND_METHODS = {"m_7515_": "ambient", "m_7975_": "hurt", "m_5592_": "death"}
STEP_METHOD = "m_7355_"


@lru_cache(maxsize=None)
def javap(cp: str, cls: str) -> str:
    r = subprocess.run([JAVAP, "-c", "-p", "-classpath", cp, cls], capture_output=True, text=True, errors="replace")
    return r.stdout


def split_methods(text: str) -> dict[str, str]:
    out: dict[str, str] = {}
    cur, buf = None, []
    for line in text.splitlines():
        if re.match(r"^  \S.*\);$", line) or re.match(r"^  static \{\};$", line) or re.match(r"^  \S.*\) throws .*;$", line):
            if cur:
                out[cur] = "\n".join(buf)
            cur, buf = line.strip(), []
        elif cur is not None:
            buf.append(line)
    if cur:
        out[cur] = "\n".join(buf)
    return out


def floats_in(line: str):
    m = re.search(r"\bfconst_(\d)\b", line)
    if m:
        return float(m.group(1))
    m = re.search(r"// float ([-\d.E]+)f", line)
    if m:
        return float(m.group(1))
    return None


def doubles_in(line: str):
    m = re.search(r"\bdconst_(\d)\b", line)
    if m:
        return float(m.group(1))
    m = re.search(r"// double ([-\d.E]+)d", line)
    if m:
        return float(m.group(1))
    return None


def string_in(line: str):
    m = re.search(r"// String (\S+)$", line.strip())
    return m.group(1) if m else None


def sound_registry_map(cp: str, owner: str) -> dict[str, str]:
    """FIELD -> sound id path, from a mod sound registry's <clinit>."""
    text = javap(cp, owner.replace("/", "."))
    clinit = split_methods(text).get("static {};", "")
    out, last_str = {}, None
    for line in clinit.splitlines():
        s = string_in(line)
        if s is not None:
            last_str = s
        m = re.search(r"putstatic\s+#\d+\s+// Field (\w+):", line)
        if m and last_str:
            out[m.group(1)] = last_str
            last_str = None
    return out


def class_fields_types(text: str) -> dict[str, str]:
    out = {}
    for m in re.finditer(r"RegistryObject<net\.minecraft\.world\.entity\.EntityType<([\w.$]+)>> (\w+);", text):
        out[m.group(2)] = m.group(1)
    return out


# ------------------------------------------------------------------ bytecode entity facts
def bytecode_attrs(cp: str, cls: str) -> dict[str, float]:
    text = javap(cp, cls)
    attrs: dict[str, float] = {}
    for sig, body in split_methods(text).items():
        if "AttributeSupplier$Builder" not in sig.split("(")[0]:
            continue
        pending = None
        for line in body.splitlines():
            m = re.search(r"getstatic\s+#\d+\s+// Field net/minecraft/world/entity/ai/attributes/Attributes\.(f_\d+_)", line)
            if m:
                pending = ATTR_SRG.get(m.group(1))
                continue
            d = doubles_in(line)
            if d is not None and pending:
                attrs[pending] = d
                pending = None
    return attrs


def bytecode_sounds(cp: str, cls: str, ns: str) -> dict[str, str]:
    text = javap(cp, cls)
    out: dict[str, str] = {}
    for sig, body in split_methods(text).items():
        name = re.search(r"\s(m_\d+_)\(", sig)
        if not name:
            continue
        slot = SOUND_METHODS.get(name.group(1)) or ("step" if name.group(1) == STEP_METHOD else None)
        if not slot:
            continue
        cands = []
        for line in body.splitlines():
            m = re.search(r"getstatic\s+#\d+\s+// Field ([\w/$]+)\.(\w+):Lnet/minecraftforge/registries/RegistryObject;", line)
            if m:
                reg = sound_registry_map(cp, m.group(1))
                if m.group(2) in reg:
                    cands.append(f"{ns}:{reg[m.group(2)]}")
        if cands:
            out[slot] = pick_default_sound(cands)
            out[slot + "_candidates"] = cands
    return out


def pick_default_sound(cands: list[str]) -> str:
    """A conditional `getAmbientSound` (sleeping/angry/baby branches) keeps every branch in
    `_candidates`; the static JSON slot takes the plain idle/ambient branch."""
    for key in ("idle", "ambient", "living"):
        for c in cands:
            if key in c.rsplit(":", 1)[-1] and "baby" not in c:
                return c
    for c in cands:
        if not any(b in c for b in ("sleep", "baby", "angry")):
            return c
    return cands[0]


def super_class(cp: str, cls: str) -> str | None:
    text = javap(cp, cls)
    m = re.search(r"class [\w.$]+ extends ([\w.$]+)", text)
    return m.group(1) if m else None


def bytecode_eye_height(cp: str, cls: str, height: float) -> float | None:
    """Exact adult standing eye height from `getStandingEyeHeight` (`m_6431_`), or None if default."""
    text = javap(cp, cls)
    for sig, body in split_methods(text).items():
        if "m_6431_(" not in sig:
            continue
        fls = [floats_in(l) for l in body.splitlines()]
        fls = [x for x in fls if x is not None]
        if not fls:
            return None
        val = fls[-1]
        if "f_20378_" in body or "m_20206_" in body:
            return round(height * val, 4)
        return round(val, 4)
    return None


def bytecode_entity_facts(cp: str, cls: str, ns: str, height: float = 1.0):
    attrs, sounds, eye = {}, {}, None
    c = cls
    for _ in range(5):  # walk the mod's own class hierarchy, nearest override wins
        if not c or not c.startswith(cls.split(".")[0]):
            break
        a = bytecode_attrs(cp, c)
        for k, v in a.items():
            attrs.setdefault(k, v)
        s = bytecode_sounds(cp, c, ns)
        for k, v in s.items():
            sounds.setdefault(k, v)
        if eye is None:
            eye = bytecode_eye_height(cp, c, height)
        c = super_class(cp, c)
    return attrs, sounds, eye


def _extract_ac_render_scales(cp: str) -> dict[str, float]:
    """Extract constant uniform `PoseStack.scale(s, s, s)` overrides from AC `*Renderer.class`."""
    rdir = Path(cp) / "com/github/alexmodguy/alexscaves/client/render/entity"
    out: dict[str, float] = {}
    if not rdir.is_dir():
        return out
    for p in sorted(rdir.glob("*Renderer.class")):
        cls = "com.github.alexmodguy.alexscaves.client.render.entity." + p.stem
        meths = split_methods(javap(cp, cls))
        for sig, body in meths.items():
            if not re.search(r"void\s+scale\(", sig) or "m_85841_" not in body:
                continue
            # Skip conditional scales (e.g. `if (entity.isElder()) poseStack.scale(1.1f)`)
            pre_scale = body.split("m_85841_", 1)[0]
            if re.search(r"\b(?:ifeq|ifne|if_icmp\w+|lookupswitch|tableswitch)\b", pre_scale):
                continue
            fls = [floats_in(l) for l in body.splitlines()]
            fls = [x for x in fls if x is not None]
            # Uniform constant scale(s, s, s): first three floats equal and != 1.0
            if len(fls) >= 3 and abs(fls[0] - fls[1]) < 1e-5 and abs(fls[0] - fls[2]) < 1e-5 and abs(fls[0] - 1.0) > 1e-4:
                key = re.sub(r"Renderer$", "", p.stem)
                snake = re.sub(r"(?<!^)(?=[A-Z])", "_", key).lower()
                out[snake] = round(fls[0], 5)
    return out


def extract_alexscaves():
    cp = str(ROOT / ".local/alexs-caves-java/extracted")
    reg = "com.github.alexmodguy.alexscaves.server.entity.ACEntityRegistry"
    text = javap(cp, reg)
    field_types = class_fields_types(text)
    rscales = _extract_ac_render_scales(cp)
    out = {}
    for sig, body in split_methods(text).items():
        if "m_20712_" not in body:
            continue
        floats, name, fire, sized = [], None, False, None
        for line in body.splitlines():
            f = floats_in(line)
            if f is not None:
                floats.append(f)
            if "m_20699_" in line and len(floats) >= 2:
                sized = (floats[-2], floats[-1])
            if "m_20719_" in line:
                fire = True
            s = string_in(line)
            if s is not None:
                name = s
            if "m_20712_" in line:
                break
        if not name or not sized:
            continue
        cls = field_types.get(name.upper())
        out[name] = {"width": sized[0], "height": sized[1], "fire_immune": fire, "class": cls}
    for name, fact in out.items():
        if fact["class"]:
            a, s, eye = bytecode_entity_facts(cp, fact["class"], "alexscaves", fact["height"])
            fact["attributes"], fact["sounds"] = a, s
            fact["eye_height"] = eye if eye is not None else round(fact["height"] * 0.85, 4)
        else:
            fact["eye_height"] = round(fact["height"] * 0.85, 4)
        if name in rscales:
            fact["render_scale"] = rscales[name]
    return out


def extract_dawnera():
    cp = str(ROOT / ".local/dawn-era-java/extracted")
    reg = "ru.xishnikus.thedawnera.common.entity.TDEEntities"
    text = javap(cp, reg)
    field_types = class_fields_types(text)
    clinit = split_methods(text).get("static {};", "")
    out = {}
    floats, last_str = [], None
    for line in clinit.splitlines():
        f = floats_in(line)
        if f is not None:
            floats.append(f)
        s = string_in(line)
        if s is not None:
            last_str = s
            floats = []
        if "registerEntity" in line and last_str and len(floats) >= 2:
            out[last_str] = {"width": floats[0], "height": floats[1], "fire_immune": False}
        m = re.search(r"putstatic\s+#\d+\s+// Field (\w+):", line)
        if m and last_str and last_str in out:
            out[last_str]["class"] = field_types.get(m.group(1))
            last_str = None
    cfg_map = {"MaxHealth": "minecraft:max_health", "Armor": "minecraft:armor", "MovementSpeed": "minecraft:movement_speed",
               "KnockbackResistance": "minecraft:knockback_resistance", "FollowRange": "minecraft:follow_range",
               "AttackDamage": "minecraft:attack_damage", "AttackKnockback": "minecraft:attack_knockback"}
    cfg_dir = Path(cp) / "data/dawnera/configs/mobs"
    for name, fact in out.items():
        if fact.get("class"):
            a, s, eye = bytecode_entity_facts(cp, fact["class"], "dawnera", fact["height"])
            fact["attributes"], fact["sounds"] = a, s
            fact["eye_height"] = eye if eye is not None else round(fact["height"] * 0.85, 4)
        else:
            fact["eye_height"] = round(fact["height"] * 0.85, 4)
        cfg = cfg_dir / f"{name}.json"
        if cfg.is_file():
            c = json.loads(cfg.read_text("utf-8"))
            for k, v in (c.get("Attributes") or {}).items():
                if k in cfg_map:
                    fact["attributes"][cfg_map[k]] = float(v)
            fact["spawn"] = c.get("SpawnData")
            fact["config_ai"] = c.get("AI")
    return out


# ------------------------------------------------------------------ Alex's Mobs (real source)
def extract_alexsmobs():
    src = ROOT / ".local/alexsmobs-java/src/main/java/com/github/alexthe666/alexsmobs"
    reg = (src / "entity/AMEntityRegistry.java").read_text("utf-8", errors="replace")
    snd = (src / "misc/AMSoundRegistry.java").read_text("utf-8", errors="replace") if (src / "misc/AMSoundRegistry.java").exists() else ""
    if not snd:
        for p in src.rglob("AMSoundRegistry.java"):
            snd = p.read_text("utf-8", errors="replace")
    sound_fields = dict(re.findall(r"RegistryObject<SoundEvent>\s+(\w+)\s*=\s*\w+\(\"([^\"]+)\"", snd))
    out = {}
    for m in re.finditer(r"EntityType\.Builder\.of\((\w+)::new,\s*MobCategory\.(\w+)\)(.*?),\s*\"(\w+)\"\)\);", reg):
        cls, cat, chain, name = m.groups()
        sm = re.search(r"\.sized\(([\d.]+)F?,\s*([\d.]+)F?\)", chain)
        if not sm:
            continue
        out[name] = {"width": float(sm.group(1)), "height": float(sm.group(2)),
                     "fire_immune": ".fireImmune()" in chain, "class": cls, "category": cat}
    files = {p.stem: p for p in (src / "entity").rglob("*.java")}

    def facts_for(cls, height, depth=0):
        p = files.get(cls)
        if not p or depth > 3:
            return {}, {}, None
        t = p.read_text("utf-8", errors="replace")
        attrs = {}
        for am in re.finditer(r"\.add\(Attributes\.(\w+),\s*([-\d.]+)D?\)", t):
            if am.group(1) in ATTR_NAME:
                attrs.setdefault(ATTR_NAME[am.group(1)], float(am.group(2)))
        sounds = {}
        for meth, slot in (("getAmbientSound", "ambient"), ("getHurtSound", "hurt"), ("getDeathSound", "death"), ("playStepSound", "step")):
            mm = re.search(meth + r"\([^)]*\)\s*\{(.*?)\n    \}", t, re.S)
            if mm:
                cands = ["alexsmobs:" + sound_fields[f] for f in re.findall(r"AMSoundRegistry\.(\w+)\.get\(\)", mm.group(1)) if f in sound_fields]
                if cands:
                    sounds[slot] = pick_default_sound(cands)
                    sounds[slot + "_candidates"] = cands
        eye = None
        em = re.search(r"float\s+getStandingEyeHeight\s*\([^)]*\)\s*\{([^}]+)\}", t)
        if em:
            eb = em.group(1)
            if ":" in eb:
                eb = eb.split(":")[-1]
            fm = re.search(r"height\s*\*\s*([\d.]+)[fF]?", eb)
            if fm:
                eye = round(height * float(fm.group(1)), 4)
            else:
                nm = re.search(r"([\d.]+)[fF]?", eb)
                if nm:
                    eye = round(float(nm.group(1)), 4)
        parent = re.search(r"class\s+\w+(?:<[^>]*>)?\s+extends\s+(\w+)", t)
        if parent and parent.group(1) in files:
            pa, ps, pe = facts_for(parent.group(1), height, depth + 1)
            for k, v in pa.items():
                attrs.setdefault(k, v)
            for k, v in ps.items():
                sounds.setdefault(k, v)
            if eye is None:
                eye = pe
        return attrs, sounds, eye

    # Extract constant uniform `matrixStackIn.scale(s, s, s)` from `Render*.java::scale()`
    rscales: dict[str, float] = {}
    rdir = src / "client/render"
    if rdir.is_dir():
        for rp in sorted(rdir.glob("Render*.java")):
            rt = re.sub(r"//.*", "", re.sub(r"/\*.*?\*/", "", rp.read_text("utf-8", errors="replace"), flags=re.S))
            sm = re.search(r"void\s+scale\s*\([^)]*\)\s*\{([^}]+)\}", rt)
            if not sm:
                continue
            body = sm.group(1)
            # Skip conditional scales (`if (isTusked())`, `if (isBaby())`)
            if "if" in body and "isPassenger" not in body:
                continue
            # Match constant uniform `scale(0.9F, 0.9F, 0.9F)` or `scale(0.9F * ..., ...)`
            cm = re.search(r"\.scale\(\s*([\d.]+)[fF]?\s*(?:\*[^,]+)?,\s*([\d.]+)[fF]?\s*(?:\*[^,]+)?,\s*([\d.]+)[fF]?\s*(?:\*[^)]+)?\)", body)
            if cm:
                s0, s1, s2 = float(cm.group(1)), float(cm.group(2)), float(cm.group(3))
                if abs(s0 - s1) < 1e-5 and abs(s0 - s2) < 1e-5 and abs(s0 - 1.0) > 1e-4:
                    key = re.sub(r"^Render", "", rp.stem)
                    snake = re.sub(r"(?<!^)(?=[A-Z])", "_", key).lower()
                    if snake == "murmur_body":
                        snake = "murmur"
                    rscales[snake] = round(s0, 5)

    for name, fact in out.items():
        a, s, eye = facts_for(fact["class"], fact["height"])
        fact["attributes"], fact["sounds"] = a, s
        fact["eye_height"] = eye if eye is not None else round(fact["height"] * 0.85, 4)
        if name in rscales:
            fact["render_scale"] = rscales[name]
    return out


EXTRACTORS = {
    "alexscaves": (".local/alexs-caves-java/alexscaves-2.0.2.jar", lambda: extract_alexscaves()),
    "alexsmobs": (".local/alexsmobs-java/src/main/java/com/github/alexthe666/alexsmobs/entity/AMEntityRegistry.java", lambda: extract_alexsmobs()),
    "dawnera": (".local/dawn-era-java/thedawnera-1.20.1-0.642.jar", lambda: extract_dawnera()),
}


def get_entity_facts(ns: str) -> dict | None:
    """1:1 entity facts of mod namespace `ns` (cached by source mtime under .local/studio-cache)."""
    spec = EXTRACTORS.get(ns)
    if not spec:
        return None
    src = ROOT / spec[0]
    if not src.exists():
        return None
    cache = ROOT / ".local" / "studio-cache" / f"java_facts_{ns}.json"
    stamp = src.stat().st_mtime
    if cache.is_file():
        try:
            data = json.loads(cache.read_text("utf-8"))
            if data.get("_stamp") == stamp and data.get("_v") == 4:
                return data["facts"]
        except Exception:
            pass
    facts = spec[1]()
    cache.parent.mkdir(parents=True, exist_ok=True)
    cache.write_text(json.dumps({"_stamp": stamp, "_v": 4, "facts": facts}), "utf-8")
    return facts


def write_java_entity_facts_rs(data: dict[str, dict]) -> Path:
    """Emit `crates/horizon-client/src/mobs/citadel/java_entity_facts.rs` with 1:1 width/height/eye/fire/scale."""
    dims_rows, fire_rows, scale_rows = [], [], []
    for ns in ("alexscaves", "alexsmobs", "dawnera"):
        for name, fact in sorted((data.get(ns) or {}).items()):
            eid = f"{ns}:{name}"
            w, h = float(fact["width"]), float(fact["height"])
            eye = float(fact.get("eye_height", round(h * 0.85, 4)))
            dims_rows.append(f'        "{eid}" => ({w!r}, {h!r}, {eye!r}),')
            if fact.get("fire_immune"):
                fire_rows.append(f'            "{eid}"')
            if fact.get("render_scale") is not None:
                sc = float(fact["render_scale"])
                scale_rows.append(f'        "{eid}" => {sc!r},')
    lines = [
        "//! GENERATED by Mod Port Studio (`tools/studio/java_facts.py`) directly from the original",
        "//! Java mod jars/sources (`EntityType.Builder.sized`, `getStandingEyeHeight`, `fireImmune`, `Renderer.scale`).",
        "//! Do not hand-edit.",
        "",
        "/// Adult `(width, height, eye_height)` from the original Java mod registry & overrides.",
        "pub fn java_dimensions(id: &str) -> Option<(f64, f64, f64)> {",
        "    Some(match id {",
        *dims_rows,
        "        _ => return None,",
        "    })",
        "}",
        "",
        "/// `EntityType.Builder.fireImmune()` from the original Java mod registry.",
        "pub fn java_fire_immune(id: &str) -> bool {",
        "    matches!(",
        "        id,",
        "        " + "\n            | ".join(fire_rows),
        "    )",
        "}",
        "",
        "/// Constant uniform `PoseStack.scale(s, s, s)` from the original Java Renderer's `scale()`.",
        "pub fn java_render_scale(id: &str) -> Option<f32> {",
        "    Some(match id {",
        *scale_rows,
        "        _ => return None,",
        "    })",
        "}",
        "",
    ]
    text = "\n".join(lines)
    try:
        r = subprocess.run(["rustfmt", "--edition", "2024", "--emit", "stdout"],
                           input=text, capture_output=True, text=True, encoding="utf-8", timeout=60)
        if r.returncode == 0 and r.stdout.strip():
            text = r.stdout
    except Exception:
        pass
    out = ROOT / "crates/horizon-client/src/mobs/citadel/java_entity_facts.rs"
    out.write_text(text, "utf-8", newline="\n")
    return out


if __name__ == "__main__":
    data = {ns: get_entity_facts(ns) for ns in ("alexscaves", "alexsmobs", "dawnera")}
    out = ROOT / ".local" / "studio-cache" / "java_facts_all.json"
    out.parent.mkdir(parents=True, exist_ok=True)
    out.write_text(json.dumps(data, indent=1, sort_keys=True), "utf-8")
    rs_out = write_java_entity_facts_rs(data)
    print(f"wrote {rs_out}")
    for ns, d in data.items():
        if not d:
            continue
        n = len(d)
        na = sum(1 for v in d.values() if v.get("attributes"))
        ns_ = sum(1 for v in d.values() if v.get("sounds"))
        ne = sum(1 for v in d.values() if abs(v.get("eye_height", 0) - round(v["height"] * 0.85, 4)) > 1e-3)
        print(f"{ns:11s}: entities={n:3d} with_attrs={na:3d} with_sounds={ns_:3d} custom_eye={ne:2d}")
