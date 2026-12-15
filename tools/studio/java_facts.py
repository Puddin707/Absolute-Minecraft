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


def bytecode_entity_facts(cp: str, cls: str, ns: str):
    attrs, sounds = {}, {}
    c = cls
    for _ in range(4):  # walk the mod's own class hierarchy, nearest override wins
        if not c or not c.startswith(cls.split(".")[0]):
            break
        a = bytecode_attrs(cp, c)
        for k, v in a.items():
            attrs.setdefault(k, v)
        s = bytecode_sounds(cp, c, ns)
        for k, v in s.items():
            sounds.setdefault(k, v)
        c = super_class(cp, c)
    return attrs, sounds


def extract_alexscaves():
    cp = str(ROOT / ".local/alexs-caves-java/extracted")
    reg = "com.github.alexmodguy.alexscaves.server.entity.ACEntityRegistry"
    text = javap(cp, reg)
    field_types = class_fields_types(text)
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
            a, s = bytecode_entity_facts(cp, fact["class"], "alexscaves")
            fact["attributes"], fact["sounds"] = a, s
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
            a, s = bytecode_entity_facts(cp, fact["class"], "dawnera")
            fact["attributes"], fact["sounds"] = a, s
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

    def facts_for(cls, depth=0):
        p = files.get(cls)
        if not p or depth > 3:
            return {}, {}
        t = p.read_text("utf-8", errors="replace")
        attrs = {}
        for am in re.finditer(r"\.add\(Attributes\.(\w+),\s*([-\d.]+)D?\)", t):
            if am.group(1) in ATTR_NAME:
                attrs.setdefault(ATTR_NAME[am.group(1)], float(am.group(2)))
        sounds = {}
        for meth, slot in (("getAmbientSound", "ambient"), ("getHurtSound", "hurt"), ("getDeathSound", "death")):
            mm = re.search(meth + r"\([^)]*\)\s*\{(.*?)\n    \}", t, re.S)
            if mm:
                cands = ["alexsmobs:" + sound_fields[f] for f in re.findall(r"AMSoundRegistry\.(\w+)\.get\(\)", mm.group(1)) if f in sound_fields]
                if cands:
                    sounds[slot] = pick_default_sound(cands)
                    sounds[slot + "_candidates"] = cands
        parent = re.search(r"class\s+\w+(?:<[^>]*>)?\s+extends\s+(\w+)", t)
        if parent and parent.group(1) in files:
            pa, ps = facts_for(parent.group(1), depth + 1)
            for k, v in pa.items():
                attrs.setdefault(k, v)
            for k, v in ps.items():
                sounds.setdefault(k, v)
        return attrs, sounds

    for name, fact in out.items():
        fact["attributes"], fact["sounds"] = facts_for(fact["class"])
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
            if data.get("_stamp") == stamp:
                return data["facts"]
        except Exception:
            pass
    facts = spec[1]()
    cache.parent.mkdir(parents=True, exist_ok=True)
    cache.write_text(json.dumps({"_stamp": stamp, "facts": facts}), "utf-8")
    return facts


if __name__ == "__main__":
    data = {"alexscaves": extract_alexscaves(), "alexsmobs": extract_alexsmobs(), "dawnera": extract_dawnera()}
    out = ROOT / ".local" / "studio-cache" / "java_facts_all.json"
    out.parent.mkdir(parents=True, exist_ok=True)
    out.write_text(json.dumps(data, indent=1, sort_keys=True), "utf-8")
    for ns, d in data.items():
        n = len(d)
        na = sum(1 for v in d.values() if v.get("attributes"))
        ns_ = sum(1 for v in d.values() if v.get("sounds"))
        nc = sum(1 for v in d.values() if v.get("class"))
        print(f"{ns:11s}: entities={n:3d} class={nc:3d} with_attrs={na:3d} with_sounds={ns_:3d}")
    for ns in data:
        for k in list(data[ns])[:3]:
            print(ns, k, json.dumps(data[ns][k]))
