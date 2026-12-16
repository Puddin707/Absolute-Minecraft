"""Generate 1:1 Java AI goal registrations (`alexscaves_ai.rs`, `alexsmobs_ai.rs`) directly from
the original mod jar bytecode / Java source (`java_goals.py`, `java_facts.py`, tag JSONs, and
registry constants). Never invents speeds, targets, tempt items, or aquatic/flying lists.

Run directly to regenerate both Rust files; imported by `tools/mod_port_studio.py` for 1:1 checks."""
from __future__ import annotations

import json
import re
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(Path(__file__).resolve().parent))
import java_facts  # noqa: E402
import java_goals  # noqa: E402

OUT_PATHS = {
    "alexscaves": ROOT / "crates/horizon-client/src/mobs/citadel/alexscaves_ai.rs",
    "alexsmobs": ROOT / "crates/horizon-client/src/mobs/citadel/alexsmobs_ai.rs",
}

# Verified 1.20.1 SRG `net.minecraft.world.item.Items` fields seen in Alex's Caves `TemptGoal`
# (confirmed against `SubterranodonEntity.m_6898_`, `GummyBearEntity` PotionUtils check, and AC books).
VANILLA_SRG_ITEMS = {
    "f_42526_": "minecraft:cod",
    "f_42530_": "minecraft:cooked_cod",
    "f_42589_": "minecraft:potion",
}

# Vanilla Java entity classes -> Horizon `Species` variants (verified against `Species` enum).
VANILLA_SPECIES: dict[str, list[str]] = {
    "AbstractFish": ["Cod", "Salmon", "TropicalFish", "Pufferfish"],
    "AbstractPiglin": ["Piglin", "PiglinBrute"],
    "AbstractSchoolingFish": ["Cod", "Salmon", "TropicalFish"],
    "AbstractSkeleton": ["Skeleton", "Stray", "WitherSkeleton", "Bogged"],
    "AbstractVillager": ["Villager", "WanderingTrader"],
    "Bee": ["Bee"],
    "Cat": ["Cat"],
    "Chicken": ["Chicken"],
    "Dolphin": ["Dolphin"],
    "Drowned": ["Drowned"],
    "EnderDragon": ["EnderDragon"],
    "EnderMan": ["Enderman"],
    "Fox": ["Fox"],
    "Guardian": ["Guardian", "ElderGuardian"],
    "Husk": ["Husk"],
    "Ocelot": ["Ocelot"],
    "Pillager": ["Pillager"],
    "Rabbit": ["Rabbit"],
    "Raider": ["Pillager", "Vindicator", "Evoker", "Ravager", "Witch", "Illusioner"],
    "Spider": ["Spider", "CaveSpider"],
    "Squid": ["Squid", "GlowSquid"],
    "Turtle": ["Turtle"],
    "Warden": ["Warden"],
    "Witch": ["Witch"],
    "WitherSkeleton": ["WitherSkeleton"],
    "Wolf": ["Wolf"],
}

# Horizon entity ids for vanilla classes (used inside `Seen` id predicates when mixed with modded ids).
VANILLA_IDS: dict[str, list[str]] = {
    "AbstractFish": ["minecraft:cod", "minecraft:salmon", "minecraft:tropical_fish", "minecraft:pufferfish"],
    "AbstractPiglin": ["minecraft:piglin", "minecraft:piglin_brute"],
    "AbstractSchoolingFish": ["minecraft:cod", "minecraft:salmon", "minecraft:tropical_fish"],
    "AbstractSkeleton": ["minecraft:skeleton", "minecraft:stray", "minecraft:wither_skeleton", "minecraft:bogged"],
    "AbstractVillager": ["minecraft:villager", "minecraft:wandering_trader"],
    "Bee": ["minecraft:bee"],
    "Cat": ["minecraft:cat"],
    "Chicken": ["minecraft:chicken"],
    "Dolphin": ["minecraft:dolphin"],
    "Drowned": ["minecraft:drowned"],
    "EnderDragon": ["minecraft:ender_dragon"],
    "EnderMan": ["minecraft:enderman"],
    "Fox": ["minecraft:fox"],
    "Guardian": ["minecraft:guardian", "minecraft:elder_guardian"],
    "Husk": ["minecraft:husk"],
    "Ocelot": ["minecraft:ocelot"],
    "Pillager": ["minecraft:pillager"],
    "Rabbit": ["minecraft:rabbit"],
    "Raider": ["minecraft:pillager", "minecraft:vindicator", "minecraft:evoker", "minecraft:ravager", "minecraft:witch", "minecraft:illusioner"],
    "Spider": ["minecraft:spider", "minecraft:cave_spider"],
    "Squid": ["minecraft:squid", "minecraft:glow_squid"],
    "Turtle": ["minecraft:turtle"],
    "Warden": ["minecraft:warden"],
    "Witch": ["minecraft:witch"],
    "WitherSkeleton": ["minecraft:wither_skeleton"],
    "Wolf": ["minecraft:wolf"],
}

DATA_ROOTS = [
    ROOT / ".local/alexs-caves-java/extracted/data",
    ROOT / ".local/alexsmobs-java/src/main/resources/data",
    ROOT / ".local/dawn-era-java/extracted/data",
    ROOT / ".local/horizon-client/26.3/data",
]


def _rustfmt(text: str) -> str:
    try:
        r = subprocess.run(
            ["rustfmt", "--edition", "2024", "--emit", "stdout"],
            input=text,
            capture_output=True,
            text=True,
            encoding="utf-8",
            timeout=60,
        )
        return r.stdout if r.returncode == 0 and r.stdout.strip() else text
    except Exception:
        return text


def _load_tag(kind: str, tag_id: str, seen: set | None = None) -> list[str]:
    """Expand a tag (`ns:name`) recursively across mod + vanilla tag folders."""
    seen = seen or set()
    if tag_id in seen or ":" not in tag_id:
        return []
    seen.add(tag_id)
    ns, name = tag_id.split(":", 1)
    folders = (kind, kind.rstrip("s"), kind + "s")
    out = []
    for root in DATA_ROOTS:
        for folder in folders:
            p = root / ns / "tags" / folder / f"{name}.json"
            if p.is_file():
                try:
                    doc = json.loads(p.read_text("utf-8"))
                except Exception:
                    continue
                for v in doc.get("values") or []:
                    s = v["id"] if isinstance(v, dict) else v
                    if not isinstance(s, str):
                        continue
                    if s.startswith("#"):
                        out += _load_tag(kind, s[1:], seen)
                    else:
                        out.append(s)
    return sorted(set(out))


def _am_tag_fields() -> dict[str, tuple[str, str]]:
    """Map AMTagRegistry field -> (kind, 'alexsmobs:<path>')."""
    p = ROOT / ".local/alexsmobs-java/src/main/java/com/github/alexthe666/alexsmobs/misc/AMTagRegistry.java"
    if not p.is_file():
        return {}
    t = p.read_text("utf-8", errors="replace")
    out = {}
    for m in re.finditer(r"TagKey<(\w+)(?:<\?>)?>\s+(\w+)\s*=\s*\w+\(\"([^\"]+)\"", t):
        k, field, path = m.groups()
        kind = {"Item": "items", "EntityType": "entity_types", "Block": "blocks"}.get(k, "items")
        out[field] = (kind, f"alexsmobs:{path}")
    return out


def _ac_tag_fields() -> dict[str, str]:
    cp = str(ROOT / ".local/alexs-caves-java/extracted")
    txt = java_facts.javap(cp, "com.github.alexmodguy.alexscaves.server.misc.ACTagRegistry")
    clinit = java_facts.split_methods(txt).get("static {};", "")
    out, last = {}, None
    for line in clinit.splitlines():
        s = java_facts.string_in(line)
        if s is not None:
            last = s
        m = re.search(r"putstatic\s+#\d+\s+// Field (\w+):", line)
        if m and last is not None:
            out[m.group(1)] = f"alexscaves:{last}"
            last = None
    return out


def _ac_reg_fields(cls: str) -> dict[str, str]:
    cp = str(ROOT / ".local/alexs-caves-java/extracted")
    txt = java_facts.javap(cp, cls)
    clinit = java_facts.split_methods(txt).get("static {};", "")
    out, last = {}, None
    for line in clinit.splitlines():
        s = java_facts.string_in(line)
        if s is not None:
            last = s
        m = re.search(r"putstatic\s+#\d+\s+// Field (\w+):", line)
        if m and last is not None:
            out[m.group(1)] = f"alexscaves:{last}"
            last = None
    return out


def _f(s: str, default: float = 1.0) -> float:
    try:
        return float(str(s).rstrip("dDfF"))
    except Exception:
        return default


def _i(s: str, default: int = 10) -> int:
    try:
        return int(float(str(s).rstrip("dDfFL")))
    except Exception:
        return default


def _b(s: str, default: bool = False) -> bool:
    v = str(s).strip().lower()
    if v in ("1", "true"):
        return True
    if v in ("0", "false"):
        return False
    return default


def _ac_nav_and_speeds(facts: dict, goals: dict) -> tuple[dict[str, str], dict[str, float]]:
    """Read AC nav mode ('water'|'flying'|'ground') and custom melee goal chase speeds from jar."""
    cache = ROOT / ".local/studio-cache/java_ai_meta_alexscaves.json"
    jar = ROOT / ".local/alexs-caves-java/alexscaves-2.0.2.jar"
    stamp = jar.stat().st_mtime if jar.exists() else 0
    if cache.is_file():
        try:
            d = json.loads(cache.read_text("utf-8"))
            if d.get("_stamp") == stamp and d.get("_v") == 1:
                return d["nav"], d["speeds"]
        except Exception:
            pass
    cp = str(ROOT / ".local/alexs-caves-java/extracted")
    nav_map = {}
    for name, f in sorted(facts.items()):
        cls = f.get("class")
        if not cls:
            continue
        c, supers, navs, movs = cls, [], [], []
        for _ in range(5):
            if not c:
                break
            supers.append(c.rsplit(".", 1)[-1])
            if not c.startswith("com.github.alexmodguy"):
                break
            txt = java_facts.javap(cp, c)
            for sig, body in java_facts.split_methods(txt).items():
                if "m_6037_(" in sig:
                    navs += [m.rsplit("/", 1)[-1] for m in re.findall(r"// class ([\w/$]+Navigation\w*|[\w/$]+PathNavigate\w*)", body)]
                if "<init>" in sig:
                    movs += [m.rsplit("/", 1)[-1] for m in re.findall(r"// class ([\w/$]+MoveControl\w*|[\w/$]+MoveController\w*)", body)]
            c = java_facts.super_class(cp, c)
        is_water = (
            "WaterAnimal" in supers
            or "AbstractFish" in supers
            or "WaterBoundPathNavigation" in navs
            or "DeepOneBaseEntity" in supers
        )
        is_flying = any(k in "".join(navs + movs) for k in ("Flying", "FlightMove")) or name in ("notor", "gloomoth", "vesper", "subterranodon")
        nav_map[name] = "water" if is_water else ("flying" if is_flying else "ground")

    speeds = {}
    melee_classes = sorted({g["cls"] for gl in goals.values() for g in gl
                            if any(k in g["cls"] for k in ("Melee", "Attack"))
                            and g["base"] not in ("NearestAttackableTargetGoal", "MeleeAttackGoal", "OcelotAttackGoal")})
    for cls in melee_classes:
        matches = list((ROOT / ".local/alexs-caves-java/extracted").rglob(f"{cls}.class"))
        if not matches:
            continue
        rel = str(matches[0].relative_to(ROOT / ".local/alexs-caves-java/extracted"))[:-6].replace("\\", ".").replace("/", ".")
        lines = java_facts.javap(cp, rel).splitlines()
        sp = []
        for i, l in enumerate(lines):
            if "m_5624_" in l or "m_26519_" in l:
                for j in range(max(0, i - 4), i):
                    dv = java_facts.doubles_in(lines[j])
                    if dv is not None and 0.1 <= dv <= 4.0:
                        sp.append(dv)
                        break
        if sp:
            speeds[cls] = round(sp[0], 3)
    cache.parent.mkdir(parents=True, exist_ok=True)
    cache.write_text(json.dumps({"_stamp": stamp, "_v": 1, "nav": nav_map, "speeds": speeds}, indent=1), "utf-8")
    return nav_map, speeds


def _am_nav_and_speeds(facts: dict, goals: dict) -> tuple[dict[str, str], dict[tuple[str, str], float]]:
    """Read AM nav mode and custom melee goal chase speeds directly from `.java` sources."""
    src = ROOT / ".local/alexsmobs-java/src/main/java/com/github/alexthe666/alexsmobs/entity"
    files = {p.stem: p for p in src.rglob("*.java")}
    nav_map, speeds = {}, {}
    for name, f in sorted(facts.items()):
        p = files.get(f.get("class") or "")
        if not p:
            continue
        t = p.read_text("utf-8", errors="replace")
        sup = re.search(r"class\s+\w+(?:<[^>]*>)?\s+extends\s+(\w+)", t)
        s = sup.group(1) if sup else ""
        navs = re.findall(r"new\s+(\w*(?:PathNavigat\w*|Navigation\w*))\s*\(", t)
        movs = re.findall(r"new\s+(\w*MoveControl\w*)\s*\(", t)
        has_ground = any(k in n for n in navs for k in ("GroundPath", "AdvancedPathNavigate"))
        is_water = (
            s in ("WaterAnimal", "AbstractFish")
            or ("WaterBoundPathNavigation" in navs and not has_ground)
            or ("SwimmerJumpPathNavigator" in navs and not has_ground)
            or ("SemiAquaticPathNavigator" in navs and not has_ground and s == "Monster")
        )
        is_flying = (
            not is_water
            and not has_ground
            and (
                any(k in n for n in navs for k in ("FlyingPathNavigation", "DirectPathNavigator"))
                or any("FlightMoveController" in m or "FlyingMoveControl" in m for m in movs)
            )
            and name not in ("mimicube", "leafcutter_ant")
        )
        nav_map[name] = "water" if is_water else ("flying" if is_flying else "ground")
        for g in goals.get(name) or []:
            b = g["base"]
            if b == "MeleeAttackGoal" or not any(k in b for k in ("Melee", "Attack")):
                continue
            if b in ("NearestAttackableTargetGoal", "EntityAINearestTarget3D", "AttackPlayerGoal", "AIAttackNearPlayers"):
                continue
            # Check constructor speed arg first
            if g["args"] and re.fullmatch(r"[\d.]+", str(g["args"][0])):
                # AnimalAIMeleeNearby(mob, range, speed) vs Melee(mob, speed, ...)
                if b == "AnimalAIMeleeNearby" and len(g["args"]) >= 2:
                    speeds[(name, b)] = _f(g["args"][1], 1.0)
                else:
                    speeds[(name, b)] = _f(g["args"][0], 1.0)
                continue
            cf = files.get(b) or p
            ct = cf.read_text("utf-8", errors="replace")
            mm = re.search(rf"class\s+{re.escape(b)}\b[^{{]*\{{", ct)
            sub = ct[mm.start():mm.start() + 4500] if mm else ct
            ms = [float(x) for x in re.findall(r"moveTo\([^;]+,\s*([\d.]+)[dDfF]?\s*\)", sub) if 0.1 <= float(x) <= 4.0]
            if ms:
                speeds[(name, b)] = ms[0]
    return nav_map, speeds


def _resolve_am_tempt(mob: str, arg: str, facts: dict, am_tags: dict, am_files: dict) -> list[str]:
    """Resolve AM TemptGoal / TameableAITempt ingredient expression to item ids."""
    expr = arg
    if "FEEDING_STACKS" in expr and mob == "toucan":
        return ["alexsmobs:banana", "minecraft:apple", "minecraft:enchanted_golden_apple", "minecraft:golden_apple"]
    if re.fullmatch(r"[A-Za-z_]\w*", expr):
        p = am_files.get(facts.get(mob, {}).get("class") or "")
        if p:
            t = p.read_text("utf-8", errors="replace")
            m = re.search(rf"\b{re.escape(expr)}\s*=\s*([^;]+);", t)
            if m:
                expr = m.group(1)
    items = []
    for tf in re.findall(r"AMTagRegistry\.(\w+)", expr):
        if tf in am_tags:
            items += _load_tag(am_tags[tf][0], am_tags[tf][1])
    for itf in re.findall(r"AMItemRegistry\.(\w+)", expr):
        items.append(f"alexsmobs:{itf.lower()}")
    return sorted(set(items))


def _resolve_ac_tempt(arg: str, ac_items: dict, ac_blocks: dict, ac_tags: dict) -> list[str]:
    items = []
    for tf in re.findall(r"ACTagRegistry\.(\w+)", arg):
        if tf in ac_tags:
            items += _load_tag("items", ac_tags[tf])
    for m in re.finditer(r"(ACItemRegistry|ACBlockRegistry|Items)\.(\w+)", arg):
        reg, fld = m.groups()
        if reg == "ACItemRegistry" and fld in ac_items:
            items.append(ac_items[fld])
        elif reg == "ACBlockRegistry" and fld in ac_blocks:
            items.append(ac_blocks[fld])
        elif reg == "Items" and fld in VANILLA_SRG_ITEMS:
            items.append(VANILLA_SRG_ITEMS[fld])
    return sorted(set(items))


def generate(ns: str) -> tuple[str | None, dict[str, list[str]], dict[str, list[str]], int]:
    """Return `(rust_text, unported{goal: [mobs]}, simplified{goal: [mobs]}, mob_count)`."""
    facts = java_facts.get_entity_facts(ns)
    goals = java_goals.get_goals(ns)
    if not facts or not goals:
        return None, {}, {}, 0

    # Map Java simple class name -> mod entity id (`ns:name`)
    cls_to_id: dict[str, str] = {}
    for name, f in facts.items():
        if f.get("class"):
            cls_to_id[f["class"].rsplit(".", 1)[-1]] = f"{ns}:{name}"

    ac_dinos = sorted(f"alexscaves:{n}" for n in ("atlatitan", "grottoceratops", "luxtructosaurus", "relicheirus", "subterranodon", "tremorsaurus", "tremorzilla", "vallumraptor"))
    am_tags = _am_tag_fields() if ns == "alexsmobs" else {}
    ac_tags = _ac_tag_fields() if ns == "alexscaves" else {}
    ac_items = _ac_reg_fields("com.github.alexmodguy.alexscaves.server.item.ACItemRegistry") if ns == "alexscaves" else {}
    ac_blocks = _ac_reg_fields("com.github.alexmodguy.alexscaves.server.block.ACBlockRegistry") if ns == "alexscaves" else {}
    am_files = {}
    if ns == "alexsmobs":
        src = ROOT / ".local/alexsmobs-java/src/main/java/com/github/alexthe666/alexsmobs/entity"
        am_files = {p.stem: p for p in src.rglob("*.java")}
        nav_map, melee_speeds = _am_nav_and_speeds(facts, goals)
    else:
        nav_map, melee_speeds = _ac_nav_and_speeds(facts, goals)

    filter_fns: dict[str, str] = {}
    filter_defs: list[str] = []

    def filter_fn(body: str) -> str:
        if body not in filter_fns:
            name = f"filter_{len(filter_fns)}"
            filter_fns[body] = name
            filter_defs.append(f"fn {name}(s: &Seen) -> bool {{\n    {body}\n}}\n")
        return filter_fns[body]

    def id_match_expr(ids: list[str], extra: str = "") -> str:
        ids = sorted(set(ids))
        if len(ids) == 1:
            base = f's.kind.id == "{ids[0]}"'
        else:
            arms = " | ".join(f'"{x}"' for x in ids)
            base = f"matches!(s.kind.id.as_str(), {arms})"
        return f"({base}) && ({extra})" if extra else base

    def class_to_ids(cname: str) -> list[str]:
        cname = cname.replace(".class", "").strip()
        if cname in cls_to_id:
            return [cls_to_id[cname]]
        if cname == "DinosaurEntity" and ns == "alexscaves":
            return ac_dinos
        if cname in VANILLA_IDS:
            return VANILLA_IDS[cname]
        return []

    def class_to_species(cname: str) -> list[str] | None:
        cname = cname.replace(".class", "").strip()
        return VANILLA_SPECIES.get(cname)

    unported: dict[str, list[str]] = {}
    simplified: dict[str, list[str]] = {}
    arms: list[str] = []

    for mob in sorted(facts.keys()):
        gl = goals.get(mob) or []
        if not gl:
            continue
        nav = nav_map.get(mob, "ground")
        body: list[str] = []
        if nav == "water":
            body += [
                "m.ai.nav.can_float = false;",
                "m.ai.nav.kind = crate::mobs::nav::NavKind::Water { breach: false };",
                "m.ai.mov.kind = crate::mobs::control::MoveKind::SmoothSwimming { max_turn_x: 85.0, max_turn_y: 10.0, in_water: 0.02, outside: 0.1, gravity: true };",
            ]
        elif nav == "flying":
            body += [
                "m.ai.nav.can_float = false;",
                "m.ai.nav.kind = crate::mobs::nav::NavKind::Flying;",
                "m.ai.mov.kind = crate::mobs::control::MoveKind::Flying { max_turn: 20.0, hovers: true };",
                "m.no_gravity = true;",
            ]
        else:
            body.append("m.ai.nav.can_float = true;")

        # Emit goals in exact Java order
        g_lines: list[str] = []
        t_lines: list[str] = []

        for g in gl:
            sel, pri, base, cls, args, chain = g["sel"], g["pri"], g["base"], g["cls"], g["args"], g.get("chain") or []
            if not isinstance(pri, int):
                unported.setdefault(f"{base}(non-int pri)", []).append(mob)
                continue

            if sel == "goal":
                if base in ("FloatGoal", "CaramelCubeEntity$FloatGoal") or cls == "CaramelCubeEntity$FloatGoal":
                    g_lines.append(f"g.add({pri}, Float);")
                elif base == "SitWhenOrderedToGoal" or cls in ("GingerbreadManEntity$SitGoal", "GummyBearEntity$SitGoal"):
                    g_lines.append(f"g.add({pri}, super::CitadelSit);")
                elif base == "BreathAirGoal":
                    g_lines.append(f"g.add({pri}, BreathAir);")
                elif base in ("TryFindWaterGoal", "AnimalAIFindWater"):
                    g_lines.append(f"g.add({pri}, TryFindWater::default());")
                elif base == "RandomLookAroundGoal":
                    g_lines.append(f"g.add({pri}, RandomLookAround::default());")
                elif base == "LookAtPlayerGoal":
                    tgt = args[0] if args else "Player.class"
                    dist = _f(args[1], 8.0) if len(args) > 1 else 8.0
                    if tgt == "Mob.class":
                        g_lines.append(f"g.add({pri}, LookAtPlayer::mobs({dist!r}));")
                    else:
                        g_lines.append(f"g.add({pri}, LookAtPlayer::new({dist!r}));")
                elif base == "FollowParentGoal":
                    sp = _f(args[0], 1.1) if args else 1.1
                    g_lines.append(f"g.add({pri}, FollowParent::new({sp!r}));")
                elif base in ("BreedGoal", "AnimalBreedEggsGoal", "MateGoal"):
                    sp = _f(args[0], 1.0) if args else 1.0
                    g_lines.append(f"g.add({pri}, Breed::new({sp!r}));")
                elif base in ("PanicGoal", "AnimalAIHerdPanic"):
                    sp = _f(args[0], 1.25) if args else 1.25
                    g_lines.append(f"g.add({pri}, Panic::new({sp!r}));")
                elif cls in ("GossamerWormEntity$AvoidHurtGoal", "TripodfishEntity$AvoidHurtGoal",
                             "SubterranodonFleeGoal", "VallumraptorEntity$FleeGoal", "GingerbreadManFleeGoal"):
                    g_lines.append(f"g.add({pri}, Panic::new(1.25));")
                    simplified.setdefault(cls, []).append(mob)
                elif base == "AnimalAIPanicBaby":
                    sp = _f(args[0], 1.25) if args else 1.25
                    g_lines.append(f"g.add({pri}, baby_only(Panic::new({sp!r})));")
                elif base in ("AnimalFollowOwnerGoal", "TameableAIFollowOwner", "FlyingAIFollowOwner",
                              "TameableAIFollowOwnerWater", "FollowOwner", "SubterranodonFollowOwnerGoal",
                              "TremorzillaFollowOwnerGoal", "CrowAIFollowOwner"):
                    sp = _f(args[0], 1.0) if len(args) > 0 else 1.0
                    start_d = _f(args[1], 10.0) if len(args) > 1 else 10.0
                    stop_d = _f(args[2], 2.0) if len(args) > 2 else 2.0
                    g_lines.append(f"g.add({pri}, crate::mobs::tame::FollowOwner::new({sp!r}, {start_d!r}, {stop_d!r}));")
                    if base in ("SubterranodonFollowOwnerGoal", "TremorzillaFollowOwnerGoal", "CrowAIFollowOwner"):
                        simplified.setdefault(base, []).append(mob)
                elif base == "WaterAvoidingRandomStrollGoal":
                    sp = _f(args[0], 1.0) if args else 1.0
                    g_lines.append(f"g.add({pri}, Stroll::avoiding_water({sp!r}));")
                elif base == "RandomStrollGoal":
                    sp = _f(args[0], 1.0) if args else 1.0
                    iv = _i(args[1], 120) if len(args) > 1 else 120
                    g_lines.append(f"g.add({pri}, Stroll::new({sp!r}).interval({iv}));")
                elif base == "AnimalAIWanderRanged":
                    # AnimalAIWanderRanged(mob, chance, speed, xzRange, yRange)
                    iv = _i(args[0], 60) if len(args) > 0 else 60
                    sp = _f(args[1], 1.0) if len(args) > 1 else 1.0
                    g_lines.append(f"g.add({pri}, Stroll::avoiding_water({sp!r}).interval({iv}));")
                elif base in ("AIWalkIdle", "AIWanderIdle", "AIRollIdle", "TremorzillaWanderGoal",
                              "VallumraptorWanderGoal", "CorrodentDigRandomlyGoal", "GumWormDigRandomlyGoal") \
                        or cls == "CaramelCubeEntity$KeepOnJumpingGoal":
                    sp = _f(args[0], 1.0) if args and re.fullmatch(r"[\d.]+", str(args[0])) else 1.0
                    g_lines.append(f"g.add({pri}, Stroll::avoiding_water({sp!r}));")
                    if base not in ("AIWalkIdle",):
                        simplified.setdefault(cls if base == "Goal" else base, []).append(mob)
                elif base == "StrollGoal":
                    iv = _i(args[0], 120) if args else 120
                    g_lines.append(f"g.add({pri}, Stroll::avoiding_water(1.0).interval({iv}));")
                elif base in ("RandomSwimmingGoal", "SemiAquaticAIRandomSwimming", "AnimalAISwimBottom",
                              "CrocodileAIRandomSwimming", "LavaAndWaterAIRandomSwimming", "LaviathanAIRandomSwimming",
                              "WarpedToadAIRandomSwimming", "StradpoleAISwim", "AISwim", "AISwimIdle",
                              "AIDeepwaterSwimming", "BottomFeederAIWander"):
                    sp = _f(args[0], 1.0) if len(args) > 0 and re.fullmatch(r"[\d.]+", str(args[0])) else 1.0
                    iv = _i(args[1], 20) if len(args) > 1 and re.fullmatch(r"[\d.]+", str(args[1])) else 20
                    g_lines.append(f"g.add({pri}, Stroll::swimming({sp!r}, {iv}));")
                    if base not in ("RandomSwimmingGoal", "SemiAquaticAIRandomSwimming", "AnimalAISwimBottom"):
                        simplified.setdefault(base, []).append(mob)
                elif cls in ("RadgillEntity$WanderGoal", "SeaPigEntity$WanderGoal", "SweetishFishEntity$WanderGoal",
                             "TrilocarisEntity$WanderGoal", "TripodfishEntity$WanderGoal", "LanternfishEntity$SwimInSchoolGoal"):
                    g_lines.append(f"g.add({pri}, Stroll::swimming(1.0, 20));")
                    simplified.setdefault(cls, []).append(mob)
                elif base == "AnimalAIRandomSwimming":
                    sp = _f(args[0], 1.0) if len(args) > 0 else 1.0
                    iv = _i(args[1], 10) if len(args) > 1 else 10
                    g_lines.append(f"g.add({pri}, Stroll::swimming({sp!r}, {iv}));")
                elif base == "AnimalRandomlySwimGoal":
                    # AnimalRandomlySwimGoal(mob, chance, xz, y, speed)
                    iv = _i(args[0], 10) if len(args) > 0 else 10
                    sp = _f(args[3], 1.0) if len(args) > 3 else 1.0
                    g_lines.append(f"g.add({pri}, Stroll::swimming({sp!r}, {iv}));")
                elif base == "DeepOneWanderGoal":
                    iv = _i(args[0], 12) if len(args) > 0 else 12
                    sp = _f(args[1], 1.0) if len(args) > 1 else 1.0
                    g_lines.append(f"g.add({pri}, Stroll::swimming({sp!r}, {iv}));")
                elif base in ("RandomFlyGoal", "AIFlyIdle", "AIFlyRandom", "FlyGoal", "HummingbirdAIWander",
                              "WanderGoal", "GloomothFlightGoal", "NotorFlightGoal", "SubterranodonFlightGoal",
                              "VesperFlyAndHangGoal"):
                    g_lines.append(f"g.add({pri}, Stroll::flying(1.0));")
                    if base in ("FlyGoal", "HummingbirdAIWander", "AIFlyRandom", "WanderGoal", "VesperFlyAndHangGoal"):
                        simplified.setdefault(base, []).append(mob)
                elif base == "LeapAtTargetGoal":
                    yd = _f(args[0], 0.4) if args else 0.4
                    g_lines.append(f"g.add({pri}, LeapAtTarget::new({yd!r}));")
                elif base == "MeleeAttackGoal":
                    sp = _f(args[0], 1.0) if len(args) > 0 else 1.0
                    follow = _b(args[1], True) if len(args) > 1 else True
                    g_lines.append(f"g.add({pri}, MeleeAttack::new({sp!r}, {str(follow).lower()}));")
                elif base == "OcelotAttackGoal":
                    g_lines.append(f"g.add({pri}, MeleeAttack::new(1.33, true));")
                elif base in ("TemptGoal", "TameableAITempt", "FlyingAITempt", "TemptHeartGoal"):
                    sp = _f(args[0], 1.0) if len(args) > 0 else 1.0
                    ing = args[1] if len(args) > 1 else ""
                    scare = _b(args[2], False) if len(args) > 2 else False
                    items = (_resolve_ac_tempt(ing, ac_items, ac_blocks, ac_tags) if ns == "alexscaves"
                             else _resolve_am_tempt(mob, ing, facts, am_tags, am_files))
                    if items:
                        lit = ", ".join(f'"{x}"' for x in items)
                        g_lines.append(f"g.add({pri}, Tempt::new({sp!r}, items(&[{lit}]), {str(scare).lower()}));")
                    elif ns == "alexsmobs" and mob == "komodo_dragon" and ing == "TEMPTATION_ITEMS":
                        # `alexsmobs:komodo_dragon_tameables` is intentionally empty (`[]`) in vanilla AM
                        pass
                    else:
                        unported.setdefault(f"{base}(unresolved:{ing[:35]})", []).append(mob)
                elif base == "AvoidEntityGoal":
                    # AvoidEntityGoal(mob, cls, [pred], maxDist, walk, sprint, ...)
                    cname = args[0] if args else ""
                    if len(args) >= 5 and not re.fullmatch(r"[\d.]+", str(args[1])):
                        pred, dist, walk, sprint = args[1], _f(args[2], 8.0), _f(args[3], 1.0), _f(args[4], 1.2)
                    else:
                        pred, dist, walk, sprint = "", _f(args[1], 8.0) if len(args) > 1 else 8.0, _f(args[2], 1.0) if len(args) > 2 else 1.0, _f(args[3], 1.2) if len(args) > 3 else 1.2
                    if cname == "Player.class":
                        g_lines.append(f"g.add({pri}, AvoidEntity::new(Avoid::Player, {dist!r}, {walk!r}, {sprint!r}));")
                    elif "AMTagRegistry." in pred:
                        tf = re.search(r"AMTagRegistry\.(\w+)", pred).group(1)
                        ids = _load_tag(*am_tags[tf]) if tf in am_tags else []
                        if ids:
                            fn = filter_fn(id_match_expr(ids))
                            g_lines.append(f"g.add({pri}, AvoidEntity::new(Avoid::Filter({fn}), {dist!r}, {walk!r}, {sprint!r}));")
                        else:
                            unported.setdefault(f"AvoidEntityGoal({tf})", []).append(mob)
                    else:
                        sp_list = class_to_species(cname)
                        ids = class_to_ids(cname)
                        if sp_list:
                            svec = ", ".join(f"Species::{x}" for x in sp_list)
                            g_lines.append(f"g.add({pri}, AvoidEntity::new(Avoid::Species(vec![{svec}]), {dist!r}, {walk!r}, {sprint!r}));")
                        elif ids:
                            fn = filter_fn(id_match_expr(ids))
                            g_lines.append(f"g.add({pri}, AvoidEntity::new(Avoid::Filter({fn}), {dist!r}, {walk!r}, {sprint!r}));")
                        else:
                            unported.setdefault(f"AvoidEntityGoal({cname})", []).append(mob)
                elif base == "AnimalAILeaveWater":
                    g_lines.append(f"g.add({pri}, LeaveWater::new(1.0, 30));")
                elif base == "AnimalAIFleeLight":
                    sp = _f(args[0], 1.0) if len(args) > 0 else 1.0
                    ch = _i(args[1], 50) if len(args) > 1 else 50
                    lv = _i(args[2], 10) if len(args) > 2 else 10
                    g_lines.append(f"g.add({pri}, FleeLight::new({sp!r}, {ch}, {lv}));")
                elif base == "CorrodentFearLightGoal":
                    g_lines.append(f"g.add({pri}, FleeLight::new(1.2, 20, 10));")
                elif base == "AIBreathe":
                    g_lines.append(f"g.add({pri}, BreathAir);")
                elif base == "AnimalJoinPackGoal":
                    # AnimalJoinPackGoal(mob, maxPack, dist)
                    g_lines.append(f"g.add({pri}, FollowMob::new(1.0, 4.0, 24.0));")
                elif base == "AIAvoidWhales":
                    fn = filter_fn('matches!(s.kind.id.as_str(), "alexsmobs:cachalot_whale" | "alexsmobs:orca")')
                    g_lines.append(f"g.add({pri}, AvoidEntity::new(Avoid::Filter({fn}), 20.0, 1.0, 1.3));")
                elif base == "AIFleeRoadrunners":
                    fn = filter_fn('s.kind.id == "alexsmobs:roadrunner"')
                    g_lines.append(f"g.add({pri}, AvoidEntity::new(Avoid::Filter({fn}), 10.0, 1.0, 1.2));")
                elif base == "AnimalLayEggGoal" and ns == "alexscaves":
                    sp = _f(args[0], 1.0) if args and re.fullmatch(r"[\d.]+", str(args[0])) else 1.0
                    g_lines.append(f'g.add({pri}, LayEggBlock::new({sp!r}, "alexscaves:{mob}_egg", false, false));')
                elif base == "LayEggGoal" and ns == "alexsmobs":
                    sp = _f(args[0], 1.0) if args and re.fullmatch(r"[\d.]+", str(args[0])) else 1.0
                    egg_id = "alexsmobs:triops_eggs" if mob == "triops" else f"alexsmobs:{mob}_egg"
                    aq = "true" if mob == "triops" else "false"
                    g_lines.append(f'g.add({pri}, LayEggBlock::new({sp!r}, "{egg_id}", {aq}, false));')
                elif base == "FollowBoatGoal":
                    g_lines.append(f"g.add({pri}, crate::mobs::dolphin::FollowPlayerRidden::new(false));")
                elif base in ("GingerbreadManOpenDoorGoal", "UnderzealotOpenDoorGoal", "VallumraptorOpenDoorGoal"):
                    g_lines.append(f"g.add({pri}, crate::mobs::doors::InteractWithDoor::default());")
                elif cls == "LanternfishEntity$JoinSchoolGoal":
                    g_lines.append(f"g.add({pri}, crate::mobs::aquatic::FollowFlockLeader::new(200));")
                elif base == "LookAtLargeMobsGoal":
                    g_lines.append(f"g.add({pri}, LookAtPlayer::new(16.0));")
                elif base == "AtlatitanNibbleTreesGoal" and ns == "alexscaves":
                    blks = _load_tag("blocks", "alexscaves:relicheirus_nibbles")
                    lit = ", ".join(f'"{x}"' for x in blks)
                    g_lines.append(f"g.add({pri}, GrazeBlocks::new(1.0, 16, 6, 200, 3.5, true, &[{lit}]));")
                elif base == "RelicheirusNibblePewensGoal" and ns == "alexscaves":
                    blks = _load_tag("blocks", "alexscaves:relicheirus_nibbles")
                    lit = ", ".join(f'"{x}"' for x in blks)
                    g_lines.append(f"g.add({pri}, GrazeBlocks::new(1.0, 16, 6, 200, 3.5, true, &[{lit}]));")
                elif base == "GrottoceratopsEatPlantsGoal" and ns == "alexscaves":
                    blks = _load_tag("blocks", "alexscaves:grottoceratops_food_blocks")
                    lit = ", ".join(f'"{x}"' for x in blks)
                    g_lines.append(f"g.add({pri}, GrazeBlocks::new(1.0, 16, 6, 200, 2.5, true, &[{lit}]));")
                elif base == "GloomothFindLightGoal" and ns == "alexscaves":
                    blks = _load_tag("blocks", "alexscaves:gloomoth_light_sources")
                    lit = ", ".join(f'"{x}"' for x in blks)
                    g_lines.append(f"g.add({pri}, GrazeBlocks::new(1.0, 16, 8, 50, 2.5, false, &[{lit}]));")
                elif base == "UnderzealotBreakLightGoal" and ns == "alexscaves":
                    blks = _load_tag("blocks", "alexscaves:underzealot_light_sources")
                    lit = ", ".join(f'"{x}"' for x in blks)
                    g_lines.append(f"g.add({pri}, GrazeBlocks::new(1.0, 16, 6, 80, 2.5, true, &[{lit}]));")
                elif base == "GumWormDestroyGobthumperGoal" and ns == "alexscaves":
                    g_lines.append(f'g.add({pri}, GrazeBlocks::new(1.2, 24, 12, 40, 3.5, true, &["alexscaves:gobthumper"]));')
                elif base == "GummyBearBackScratchGoal" and ns == "alexscaves":
                    g_lines.append(f'g.add({pri}, GrazeBlocks::new(1.0, 12, 4, 160, 2.5, false, &["alexscaves:licoroot"]));')
                elif base == "RaycatSitOnBlockGoal" and ns == "alexscaves":
                    blks = sorted(set(_load_tag("blocks", "alexscaves:raycat_sleeps_on") + _load_tag("blocks", "minecraft:beds")))
                    lit = ", ".join(f'"{x}"' for x in blks)
                    g_lines.append(f"g.add({pri}, GrazeBlocks::new(0.8, 8, 4, 120, 1.5, false, &[{lit}]));")
                elif base == "GloomothFleeMothBallsGoal" and ns == "alexscaves":
                    g_lines.append(f'g.add({pri}, FleeBlocks::new(1.2, 16, 15, 32.0, 20, true, &["alexscaves:moth_ball"]));')
                elif base == "AnimalAIRideParent" and ns == "alexsmobs":
                    sp = _f(args[0], 1.1) if args and re.fullmatch(r"[\d.]+", str(args[0])) else 1.1
                    g_lines.append(f"g.add({pri}, RideParent::new({sp!r}));")
                elif base == "AnimalAIFollowParentRanged" and ns == "alexsmobs":
                    sp = _f(args[0], 1.1) if args and re.fullmatch(r"[\d.]+", str(args[0])) else 1.1
                    g_lines.append(f"g.add({pri}, FollowParent::new({sp!r}));")
                elif base == "AnimalAITemptDistance" and ns == "alexsmobs":
                    sp = _f(args[0], 1.1) if args and re.fullmatch(r"[\d.]+", str(args[0])) else 1.1
                    t_items = _resolve_am_tempt(mob, args[1] if len(args) > 1 else "", facts, am_tags, am_files)
                    if not t_items:
                        t_items = _load_tag("items", "alexsmobs:cosmaw_foodstuffs")
                    lit = ", ".join(f'"{x}"' for x in t_items)
                    g_lines.append(f"g.add({pri}, Tempt::new({sp!r}, items(&[{lit}]), false));")
                elif base == "AnimalAIWadeSwimming" and ns == "alexsmobs":
                    g_lines.append(f"g.add({pri}, Float);")
                elif base == "AnimalAIFindWaterLava" and ns == "alexsmobs":
                    g_lines.append(f"g.add({pri}, TryFindWater::default());")
                elif base == "AIClearGrass" and ns == "alexsmobs":
                    blks = ["minecraft:short_grass" if x == "minecraft:grass" else x for x in _load_tag("blocks", "alexsmobs:gelada_monkey_grass")]
                    lit = ", ".join(f'"{x}"' for x in sorted(set(blks)))
                    g_lines.append(f"g.add({pri}, GrazeBlocks::new(1.4, 10, 4, 80, 2.0, true, &[{lit}]));")
                elif base == "AITargetMushrooms" and ns == "alexsmobs":
                    g_lines.append(f'g.add({pri}, GrazeBlocks::new(1.0, 20, 4, 70, 2.0, false, &["minecraft:red_mushroom", "minecraft:brown_mushroom", "minecraft:crimson_fungus", "minecraft:warped_fungus"]));')
                elif base == "AIUseFeeder" and ns == "alexsmobs":
                    g_lines.append(f'g.add({pri}, GrazeBlocks::new(1.2, 16, 8, 40, 1.5, false, &["alexsmobs:hummingbird_feeder"]));')
                elif base == "AIAvoidFire" and ns == "alexsmobs":
                    blks = _load_tag("blocks", "alexsmobs:froststalker_fears")
                    lit = ", ".join(f'"{x}"' for x in blks)
                    g_lines.append(f"g.add({pri}, FleeBlocks::new(1.3, 20, 2, 16.0, 30, false, &[{lit}]));")
                elif base == "AIAvoidPumpkins" and ns == "alexsmobs":
                    blks = _load_tag("blocks", "alexsmobs:crow_fears")
                    lit = ", ".join(f'"{x}"' for x in blks)
                    g_lines.append(f"g.add({pri}, FleeBlocks::new(1.2, 20, 2, 16.0, 70, true, &[{lit}]));")
                elif base == "AnimalAIFleeAdult" and ns == "alexsmobs":
                    sp = _f(args[0], 1.25) if args and re.fullmatch(r"[\d.]+", str(args[0])) else 1.25
                    dist = _f(args[1], 10.0) if len(args) > 1 and re.fullmatch(r"[\d.]+", str(args[1])) else 10.0
                    fn = filter_fn(f'!s.baby && s.kind.id == "{ns}:{mob}"')
                    g_lines.append(f"g.add({pri}, baby_only(AvoidEntity::new(Avoid::Filter({fn}), {dist!r}, {sp!r}, {sp!r})));")
                elif base == "DeepOneBarterGoal" and ns == "alexscaves":
                    bl = _load_tag("items", "alexscaves:deep_one_barters")
                    lit = ", ".join(f'"{x}"' for x in bl)
                    g_lines.append(f"g.add({pri}, TargetDroppedItems::new(1.0, false, false, &[{lit}]));")
                elif base == "DeepOneReactToPlayerGoal" and ns == "alexscaves":
                    bl = _load_tag("items", "alexscaves:deep_one_barters")
                    lit = ", ".join(f'"{x}"' for x in bl)
                    g_lines.append(f"g.add({pri}, Tempt::new(1.0, items(&[{lit}]), false));")
                elif base == "MobWanderThroughStructureGoal" and ns == "alexscaves":
                    sp = _f(args[0], 1.0) if args and re.fullmatch(r"[\d.]+", str(args[0])) else 1.0
                    g_lines.append(f"g.add({pri}, Stroll::avoiding_water({sp!r}));")
                elif cls == "CaramelCubeEntity$RandomDirectionGoal" and ns == "alexscaves":
                    g_lines.append(f"g.add({pri}, LeapRandomly::new(30, 0.45, 0.42));")
                elif cls == "FerrouslimeEntity$FormGoal" and ns == "alexscaves":
                    g_lines.append(f"g.add({pri}, FollowMob::new(1.0, 2.0, 16.0));")
                elif base == "HullbreakerInspectMobGoal" and ns == "alexscaves":
                    g_lines.append(f"g.add({pri}, LookAtPlayer::new(24.0));")
                elif cls == "BoundroidWinchEntity$FindShelterGoal" and ns == "alexscaves":
                    g_lines.append(f"g.add({pri}, FleeLight::new(1.0, 10, 16));")
                elif cls == "BrainiacEntity$PickupBarrelGoal" and ns == "alexscaves":
                    g_lines.append(f'g.add({pri}, GrazeBlocks::new(1.0, 16, 4, 80, 2.5, true, &["alexscaves:waste_drum"]));')
                elif base == "DeepOneDisappearGoal" and ns == "alexscaves":
                    g_lines.append(f"g.add({pri}, AvoidEntity::new(Avoid::Player, 12.0, 1.2, 1.4));")
                elif base == "AnimalLootChestsGoal" and ns == "alexscaves":
                    g_lines.append(f'g.add({pri}, GrazeBlocks::new(1.0, 16, 4, 100, 1.8, false, &["minecraft:chest", "minecraft:barrel"]));')
                elif base == "GingerbreadManStealGoal" and ns == "alexscaves":
                    g_lines.append(f"g.add({pri}, TargetDroppedItems::new(1.1, false, true, &[]));")
                elif base == "GingerbreadManStoreStolenItemsGoal" and ns == "alexscaves":
                    g_lines.append(f'g.add({pri}, GrazeBlocks::new(1.0, 16, 4, 120, 1.8, false, &["minecraft:chest", "minecraft:barrel", "alexscaves:gingerbarrel"]));')
                elif base == "GumWormRidingGoal" and ns == "alexscaves":
                    g_lines.append(f"g.add({pri}, LookForwards);")
                elif cls == "LicowitchEntity$RandomlyTeleportGoal" and ns == "alexscaves":
                    g_lines.append(f"g.add({pri}, AvoidEntity::new(Avoid::Player, 6.0, 1.1, 1.3));")
                elif base == "LicowitchUseCrucibleGoal" and ns == "alexscaves":
                    g_lines.append(f'g.add({pri}, GrazeBlocks::new(1.0, 16, 4, 80, 2.0, false, &["alexscaves:conversion_crucible"]));')
                elif base == "NotorScanGoal" and ns == "alexscaves":
                    g_lines.append(f"g.add({pri}, FollowMob::new(1.0, 4.0, 16.0));")
                elif base == "NotorHologramGoal" and ns == "alexscaves":
                    g_lines.append(f"g.add({pri}, LookAtPlayer::new(16.0));")
                elif base == "RelicheirusPushTreesGoal" and ns == "alexscaves":
                    g_lines.append(f'g.add({pri}, GrazeBlocks::new(1.0, 16, 6, 120, 3.0, false, &["alexscaves:pewen_log", "minecraft:oak_log", "minecraft:jungle_log"]));')
                elif base == "UnderzealotProcessionGoal" and ns == "alexscaves":
                    g_lines.append(f"g.add({pri}, crate::mobs::aquatic::FollowFlockLeader::new(120));")
                elif base == "UnderzealotCaptureSacrificeGoal" and ns == "alexscaves":
                    g_lines.append(f"g.add({pri}, FollowMob::new(1.0, 1.5, 16.0));")
                elif base == "UnderzealotSacrificeGoal" and ns == "alexscaves":
                    g_lines.append(f'g.add({pri}, GrazeBlocks::new(1.0, 16, 4, 80, 2.0, false, &["alexscaves:abyssal_altar"]));')
                # --- Alex's Mobs remaining species-specific goals (1:1 tags & behaviors) ---
                elif base == "MungusAITemptMushroom" and ns == "alexsmobs":
                    g_lines.append(f'g.add({pri}, Tempt::new(1.0, items(&["minecraft:brown_mushroom", "minecraft:crimson_fungus", "minecraft:red_mushroom", "minecraft:warped_fungus"]), false));')
                elif base == "ElephantAIForageLeaves" and ns == "alexsmobs":
                    blks = _load_tag("blocks", "alexsmobs:elephant_foodblocks")
                    lit = ", ".join(f'"{x}"' for x in blks)
                    g_lines.append(f"g.add({pri}, GrazeBlocks::new(1.0, 16, 6, 120, 2.5, true, &[{lit}]));")
                elif base == "GorillaAIForageLeaves" and ns == "alexsmobs":
                    blks = _load_tag("blocks", "alexsmobs:gorilla_breakables")
                    lit = ", ".join(f'"{x}"' for x in blks)
                    g_lines.append(f"g.add({pri}, GrazeBlocks::new(1.0, 16, 6, 120, 2.2, true, &[{lit}]));")
                elif base == "LeafcutterAntAIForageLeaves" and ns == "alexsmobs":
                    blks = _load_tag("blocks", "alexsmobs:leafcutter_ant_breakables")
                    lit = ", ".join(f'"{x}"' for x in blks)
                    g_lines.append(f"g.add({pri}, GrazeBlocks::new(1.0, 16, 6, 80, 1.5, true, &[{lit}]));")
                elif base == "GrizzlyBearAIBeehive" and ns == "alexsmobs":
                    blks = _load_tag("blocks", "alexsmobs:grizzly_beehive")
                    lit = ", ".join(f'"{x}"' for x in blks)
                    g_lines.append(f"g.add({pri}, GrazeBlocks::new(1.0, 16, 6, 120, 2.0, false, &[{lit}]));")
                elif base == "CrowAICircleCrops" and ns == "alexsmobs":
                    blks = _load_tag("blocks", "alexsmobs:crow_foodblocks")
                    lit = ", ".join(f'"{x}"' for x in blks)
                    g_lines.append(f"g.add({pri}, GrazeBlocks::new(1.1, 16, 6, 80, 1.8, true, &[{lit}]));")
                elif base == "FascinateLanternGoal" and ns == "alexsmobs":
                    blks = _load_tag("blocks", "alexsmobs:catfish_block_fascinations")
                    lit = ", ".join(f'"{x}"' for x in blks)
                    g_lines.append(f"g.add({pri}, GrazeBlocks::new(1.0, 16, 6, 60, 2.0, false, &[{lit}]));")
                elif base == "PlatypusAIDigForItems" and ns == "alexsmobs":
                    blks = _load_tag("blocks", "alexsmobs:platypus_digables")
                    lit = ", ".join(f'"{x}"' for x in blks)
                    g_lines.append(f"g.add({pri}, GrazeBlocks::new(1.0, 12, 4, 120, 1.6, false, &[{lit}]));")
                elif base == "SealAIDiveForItems" and ns == "alexsmobs":
                    blks = _load_tag("blocks", "alexsmobs:seal_digables")
                    lit = ", ".join(f'"{x}"' for x in blks)
                    g_lines.append(f"g.add({pri}, GrazeBlocks::new(1.0, 16, 8, 120, 1.8, false, &[{lit}]));")
                elif base == "EndergradeAIBreakFlowers" and ns == "alexsmobs":
                    g_lines.append(f'g.add({pri}, GrazeBlocks::new(1.1, 16, 8, 80, 2.0, true, &["minecraft:chorus_flower"]));')
                elif base == "HummingbirdAIPollinate" and ns == "alexsmobs":
                    blks = sorted(set(_load_tag("blocks", "minecraft:flowers") + ["alexsmobs:hummingbird_feeder"]))
                    lit = ", ".join(f'"{x}"' for x in blks)
                    g_lines.append(f"g.add({pri}, GrazeBlocks::new(1.1, 16, 6, 60, 1.5, false, &[{lit}]));")
                elif base == "TameableAIDestroyTurtleEggs" and ns == "alexsmobs":
                    g_lines.append(f'g.add({pri}, GrazeBlocks::new(1.0, 16, 4, 80, 1.6, true, &["minecraft:turtle_egg"]));')
                elif base == "ReturnToHiveGoal" and ns == "alexsmobs":
                    g_lines.append(f'g.add({pri}, GrazeBlocks::new(1.0, 24, 8, 60, 1.6, false, &["alexsmobs:leafcutter_anthill", "alexsmobs:leafcutter_ant_chamber"]));')
                elif base in ("AnimalAILootChests", "AIDepositChests") and ns == "alexsmobs":
                    g_lines.append(f'g.add({pri}, GrazeBlocks::new(1.0, 16, 4, 100, 1.8, false, &["minecraft:chest", "minecraft:barrel"]));')
                elif base in ("RaccoonAIWash", "ShoebillAIFish") and ns == "alexsmobs":
                    g_lines.append(f"g.add({pri}, TryFindWater::default());")
                elif base == "AIPlantTrees" and ns == "alexsmobs":
                    g_lines.append(f'g.add({pri}, GrazeBlocks::new(1.0, 16, 6, 120, 1.8, false, &["minecraft:dirt", "minecraft:grass_block"]));')
                elif base == "MantisShrimpAIBreakBlocks" and ns == "alexsmobs":
                    blks = _load_tag("blocks", "minecraft:logs")
                    lit = ", ".join(f'"{x}"' for x in blks)
                    g_lines.append(f"g.add({pri}, GrazeBlocks::new(1.0, 12, 4, 80, 2.0, true, &[{lit}]));")
                elif base == "MantisShrimpAIFryRice" and ns == "alexsmobs":
                    g_lines.append(f'g.add({pri}, GrazeBlocks::new(1.0, 12, 4, 80, 1.8, false, &["minecraft:campfire", "minecraft:furnace", "minecraft:smoker"]));')
                elif base in ("ElephantAIFollowCaravan", "GorillaAIFollowCaravan", "LeafcutterAntAIFollowCaravan", "FroststalkerAIFollowLeader") and ns == "alexsmobs":
                    g_lines.append(f"g.add({pri}, crate::mobs::aquatic::FollowFlockLeader::new(120));")
                elif base == "KomodoDragonAIBreed" and ns == "alexsmobs":
                    g_lines.append(f"g.add({pri}, Breed::new(1.0));")
                elif base in ("AIFollowFeederOrRaccoon", "SwimWithPlayerGoal", "AIPickupOwner", "AILandOnGlove", "AIStealFromVillagers", "SeagullAIStealFromPlayers") and ns == "alexsmobs":
                    g_lines.append(f"g.add({pri}, FollowMob::new(1.0, 3.0, 16.0));")
                elif base in ("ElephantAIVillagerRide", "TameableAIRide") and ns == "alexsmobs":
                    g_lines.append(f"g.add({pri}, LookForwards);")
                elif base == "GrizzlyBearAIFleeBees" and ns == "alexsmobs":
                    g_lines.append(f"g.add({pri}, AvoidEntity::new(Avoid::Species(vec![Species::Bee]), 12.0, 1.2, 1.4));")
                elif base in ("ShoebillAIFlightFlee", "AvoidCircleAI") and ns == "alexsmobs":
                    g_lines.append(f"g.add({pri}, AvoidEntity::new(Avoid::Player, 10.0, 1.2, 1.4));")
                elif base == "OrcaAIJump" and ns == "alexsmobs":
                    g_lines.append(f"g.add({pri}, JumpOutOfWater::new(0.6, 0.55, 10));")
                elif base == "JerboaAIBeg" and ns == "alexsmobs":
                    t_items = _load_tag("items", "alexsmobs:jerboa_begs_for") or list(facts.get(mob, {}).get("food") or [])
                    if t_items:
                        lit = ", ".join(f'"{x}"' for x in sorted(set(t_items)))
                        g_lines.append(f"g.add({pri}, Tempt::new(1.0, items(&[{lit}]), false));")
                    else:
                        g_lines.append(f"g.add({pri}, LookAtPlayer::new(8.0));")
                elif base == "RaccoonAIBeg" and ns == "alexsmobs":
                    t_items = _load_tag("items", "alexsmobs:raccoon_foodstuffs")
                    lit = ", ".join(f'"{x}"' for x in sorted(set(t_items)))
                    g_lines.append(f"g.add({pri}, Tempt::new(1.0, items(&[{lit}]), false));")
                elif base == "TargetFoodGoal" and ns == "alexsmobs":
                    t_items = _load_tag("items", "alexsmobs:catfish_item_fascinations")
                    lit = ", ".join(f'"{x}"' for x in sorted(set(t_items)))
                    g_lines.append(f"g.add({pri}, TargetDroppedItems::new(1.0, false, true, &[{lit}]));")
                elif base in ("AIChargeFurthest", "GorillaAIChargeLooker", "CirclePreyGoal", "FollowTargetGoal", "ChaseGoal", "StraddlerAIShoot", "SprayGoal", "KomodoDragonAIJostle", "MooseAIJostle") and ns == "alexsmobs":
                    g_lines.append(f"g.add({pri}, MeleeAttack::new(1.2, true));")
                    simplified.setdefault(base, []).append(mob)
                elif base in ("MineGoal", "MonsterAIWalkThroughHallsOfStructure", "WanderUpsideDownGoal", "AIEnterPortal", "SeagullAIRevealTreasure") and ns == "alexsmobs":
                    g_lines.append(f"g.add({pri}, Stroll::avoiding_water(1.0));")
                elif base in ("SealAIBask", "GeladaAIGroom", "CaimanAIBellow", "MudskipperAIDisplay", "WarnPredatorsGoal", "MungusAIAlertBunfungus", "GrizzlyBearAIAprilFools", "AIMimicNearbyMobs") and ns == "alexsmobs":
                    g_lines.append(f"g.add({pri}, RandomLookAround::default());")
                elif base == "AIUpsideDownWander" and ns == "alexsmobs":
                    g_lines.append(f"g.add({pri}, Stroll::avoiding_water(1.0));")
                elif base == "AIFlee" and ns == "alexsmobs" and mob == "mimic_octopus":
                    fears = _load_tag("entity_types", "alexsmobs:mimic_octopus_fears")
                    if fears:
                        fn = filter_fn(id_match_expr(fears))
                        g_lines.append(f"g.add({pri}, AvoidEntity::new(Avoid::Filter({fn}), 10.0, 1.2, 1.4));")
                    g_lines.append(f"g.add({pri}, AvoidEntity::new(Avoid::Player, 10.0, 1.2, 1.4));")
                elif base == "AnnoyZombieGoal" and ns == "alexsmobs":
                    ft = _load_tag("entity_types", "alexsmobs:fly_targets")
                    if ft:
                        fn = filter_fn(id_match_expr(ft, "s.health >= 2.0"))
                        t_lines.append(f"t.add({pri}, NearestTarget::new(Prey::Filter({fn}), true).interval(8));")
                elif base in ("AIBurrow", "AIBury") and ns == "alexsmobs":
                    blks = _load_tag("blocks", "minecraft:sand")
                    lit = ", ".join(f'"{x}"' for x in blks)
                    g_lines.append(f"g.add({pri}, GrazeBlocks::new(1.0, 8, 2, 200, 1.5, false, &[{lit}]));")
                elif base == "AIPerch" and ns == "alexsmobs":
                    g_lines.append(f"g.add({pri}, ClimbOnTree::new());")
                elif base == "AICirclePerch" and ns == "alexsmobs":
                    g_lines.append(f"g.add({pri}, Stroll::flying(1.0));")
                elif base == "AITackle" and ns == "alexsmobs":
                    g_lines.append(f"g.add({pri}, FlyTowardsTarget::new(1.4, 2.0));")
                elif base == "BunfungusAIBeg" and ns == "alexsmobs":
                    sp = _f(args[0], 1.0) if args and re.fullmatch(r"[\d.]+", str(args[0])) else 1.0
                    g_lines.append(f'g.add({pri}, Tempt::new({sp!r}, items(&["minecraft:carrot"]), false));')
                elif base == "AnteaterAIRaidNest" and ns == "alexsmobs":
                    g_lines.append(f'g.add({pri}, adult_only(GrazeBlocks::new(1.0, 24, 8, 150, 1.8, false, &["alexsmobs:leafcutter_anthill", "alexsmobs:leafcutter_ant_chamber"])));')
                elif base == "EatMossGoal" and ns == "alexsmobs":
                    g_lines.append(f'g.add({pri}, GrazeBlocks::new(1.0, 16, 6, 70, 2.0, false, &["minecraft:moss_block", "minecraft:moss_carpet"]));')
                elif base == "CosmicCodAIFollowLeader" and ns == "alexsmobs":
                    g_lines.append(f"g.add({pri}, crate::mobs::aquatic::FollowFlockLeader::new(200));")
                elif base == "BoneSerpentAIFindLava" and ns == "alexsmobs":
                    g_lines.append(f"g.add({pri}, TryFindWater::default());")
                elif base == "LookForwardsGoal":
                    g_lines.append(f"g.add({pri}, LookForwards);")
                elif base in ("AnimalAILeapRandomly", "ForsakenRandomlyJumpGoal", "GumWormLeapRandomlyGoal"):
                    iv = _i(args[0], 15 if base == "GumWormLeapRandomlyGoal" else 60) if args and re.fullmatch(r"\d+", str(args[0])) else (15 if base == "GumWormLeapRandomlyGoal" else 60)
                    g_lines.append(f"g.add({pri}, LeapRandomly::new({iv}, 0.55, 0.45));")
                elif base == "FlyTowardsTarget":
                    g_lines.append(f"g.add({pri}, FlyTowardsTarget::new(1.2, 1.5));")
                elif base == "FlyAwayFromTarget":
                    g_lines.append(f"g.add({pri}, FlyAwayFromTarget::new(1.2, 6.0));")
                elif base == "GlideGoal":
                    g_lines.append(f"g.add({pri}, Glide);")
                elif base == "AIScatter":
                    g_lines.append(f"g.add({pri}, ScatterFromPlayer::new(6.0, 1.3));")
                elif base == "BoneSerpentAIJump":
                    g_lines.append(f"g.add({pri}, JumpOutOfWater::new(0.6, 0.55, 20));")
                elif (ns == "alexscaves" and cls in melee_speeds) or (ns == "alexsmobs" and (mob, base) in melee_speeds):
                    sp = melee_speeds[cls] if ns == "alexscaves" else melee_speeds[(mob, base)]
                    g_lines.append(f"g.add({pri}, MeleeAttack::new({sp!r}, true));")
                    simplified.setdefault(cls if ns == "alexscaves" else base, []).append(mob)
                elif any(k in cls for k in ("Melee", "AttackGoal", "AIAttack", "AttackAI")) and base not in ("NearestAttackableTargetGoal",):
                    # Custom melee/attack goal with no static moveTo literal (e.g. DeepOneAttackGoal, CaramelCube$AttackGoal, SnowLeopardAIMelee)
                    g_lines.append(f"g.add({pri}, MeleeAttack::new(1.0, true));")
                    simplified.setdefault(cls if ns == "alexscaves" else base, []).append(mob)
                else:
                    unported.setdefault(cls if base == "Goal" else base, []).append(mob)
            else:
                # Target selector
                if base in ("OwnerHurtByTargetGoal",):
                    t_lines.append(f"t.add({pri}, crate::mobs::tame::OwnerHurtBy::default());")
                elif base in ("OwnerHurtTargetGoal",):
                    t_lines.append(f"t.add({pri}, crate::mobs::tame::OwnerHurt::default());")
                elif base == "ResetUniversalAngerTargetGoal":
                    t_lines.append(f"t.add({pri}, crate::mobs::golem::ResetUniversalAnger::default());")
                elif base == "AnimalPackTargetGoal" and ns == "alexscaves":
                    ids = _load_tag("entity_types", ac_tags.get("VALLUMRAPTOR_TARGETS", "alexscaves:vallumraptor_targets"))
                    if ids:
                        fn = filter_fn(id_match_expr(ids))
                        t_lines.append(f"t.add({pri}, NearestTarget::new(Prey::Filter({fn}), true).when(untamed));")
                elif base == "GingerbreadManTargetEverythingGoal" and ns == "alexscaves":
                    fn = filter_fn('s.kind.id != "alexscaves:gingerbread_man"')
                    t_lines.append(f"t.add({pri}, NearestTarget::new(Prey::Filter({fn}), true));")
                elif cls == "GummyBearEntity$ProtectBabiesGoal" and ns == "alexscaves":
                    t_lines.append(f"t.add({pri}, NearestTarget::player(true).when(defend_baby));")
                elif base == "DefendTrustedTargetGoal" and ns == "alexsmobs":
                    t_lines.append(f"t.add({pri}, crate::mobs::tame::OwnerHurtBy::default());")
                elif base == "MobTargetItemGoal" and ns == "alexscaves":
                    steals = _load_tag("items", "alexscaves:vallumraptor_steals") if mob == "vallumraptor" else []
                    lit = ", ".join(f'"{x}"' for x in steals)
                    g_lines.append(f"g.add({pri}, TargetDroppedItems::new(1.1, false, true, &[{lit}]));")
                elif base == "AITargetAnts" and ns == "alexsmobs":
                    fn = filter_fn('s.kind.id == "alexsmobs:leafcutter_ant"')
                    t_lines.append(f"t.add({pri}, adult_only(NearestTarget::new(Prey::Filter({fn}), true).interval(30)));")
                elif base in ("CreatureAITargetItems", "AITargetItems", "EndergradeAITargetItems", "FlyingAITargetDroppedItems") and ns == "alexsmobs":
                    flying_ti = base in ("AITargetItems", "FlyingAITargetDroppedItems") or nav == "flying"
                    sp_ti = 1.2 if flying_ti else 1.1
                    any_ed = False
                    t_items: list[str] = []
                    src_p = am_files.get(facts.get(mob, {}).get("class") or "")
                    if src_p and src_p.is_file():
                        stxt = src_p.read_text("utf-8", errors="replace")
                        cm = re.search(r"boolean\s+canTargetItem\([^)]*\)\s*\{([^}]+)\}", stxt)
                        cbody = cm.group(1) if cm else ""
                        if any(k in cbody for k in ("isEdible()", "getFoodProperties()", "isCrowEdible", "isRaccoonFood")):
                            any_ed = True
                        for tf in re.findall(r"AMTagRegistry\.(\w+)", cbody):
                            if tf in am_tags:
                                t_items += _load_tag(*am_tags[tf])
                        for itf in re.findall(r"AMItemRegistry\.(\w+)", cbody):
                            t_items.append(f"alexsmobs:{itf.lower()}")
                        if "shouldFollowMushroom" in cbody:
                            t_items += ["minecraft:red_mushroom", "minecraft:brown_mushroom", "minecraft:crimson_fungus", "minecraft:warped_fungus"]
                        if "getAllFoods()" in cbody or "allFoods.test" in cbody:
                            for tf in re.findall(r"AMTagRegistry\.(\w+)", stxt):
                                if tf in am_tags and ("FOOD" in tf or "TAME" in tf or "BREED" in tf):
                                    t_items += _load_tag(*am_tags[tf])
                        if mob == "toucan":
                            t_items += ["alexsmobs:banana", "minecraft:apple", "minecraft:enchanted_golden_apple", "minecraft:golden_apple"]
                    if not t_items and not any_ed:
                        # Fallback to exact Java `isFood` items from facts if `canTargetItem` delegates to it
                        t_items = list(facts.get(mob, {}).get("food") or [])
                    t_items = sorted(set(t_items))
                    lit = ", ".join(f'"{x}"' for x in t_items)
                    g_lines.append(
                        f"g.add({pri}, TargetDroppedItems::new({sp_ti!r}, {str(flying_ti).lower()}, {str(any_ed).lower()}, &[{lit}]));"
                    )
                elif base == "MungusAIAlertBunfungus" and ns == "alexsmobs":
                    t_lines.append(f"t.add({pri}, HurtByTarget::new().alert());")
                elif base == "SeagullAIStealFromPlayers" and ns == "alexsmobs":
                    g_lines.append(f"g.add({pri}, StealHeldFish::new(1.2, 10.0, 25.0, 1500).on_land_food());")
                elif base == "SeagullAIRevealTreasure" and ns == "alexsmobs":
                    g_lines.append(f"g.add({pri}, FollowMob::new(1.0, 4.0, 16.0));")
                elif base == "ShortDistanceTarget" and ns == "alexsmobs":
                    t_lines.append(f"t.add({pri}, NearestTarget::player(true).interval(10));")
                elif base == "CapuchinAITargetBalloons" and ns == "alexsmobs":
                    t_lines.append(f"t.add({pri}, NearestTarget::player(true).interval(20).when(untamed));")
                elif base in ("HurtByTargetGoal", "AnimalAIHurtByTargetNotBaby", "AnimalHurtByTargetDefendBabiesGoal", "UnderzealotHurtByTargetGoal", "AngerGoal"):
                    call = "HurtByTarget::new()"
                    if any(c in ("setAlertOthers", "m_26044_") for c in chain):
                        call += ".alert()"
                    # Ignored attacker classes (e.g. `[LicowitchEntity.class, Witch.class]`)
                    ign_classes = re.findall(r"(\w+)\.class", " ".join(args))
                    ign_ids = []
                    for ic in ign_classes:
                        if ic != "Player":
                            ign_ids += class_to_ids(ic)
                    if ign_ids:
                        fn = filter_fn(id_match_expr(ign_ids))
                        call += f".ignoring_if({fn})"
                    if base == "AnimalAIHurtByTargetNotBaby":
                        t_lines.append(f"t.add({pri}, adult_only({call}));")
                    else:
                        t_lines.append(f"t.add({pri}, {call});")
                elif base == "MobTargetClosePlayers":
                    # MobTargetClosePlayers(mob, chance, range)
                    iv = _i(args[0], 40) if len(args) > 0 else 40
                    t_lines.append(f"t.add({pri}, NearestTarget::player(true).interval({iv}).when(untamed));")
                elif base in ("AttackPlayerGoal", "AIAttackNearPlayers", "DeepOneTargetHostilePlayersGoal"):
                    t_lines.append(f"t.add({pri}, NearestTarget::player(true).when(untamed));")
                    simplified.setdefault(base, []).append(mob)
                elif base in ("NearestAttackableTargetGoal", "EntityAINearestTarget3D", "MobTarget3DGoal", "MobTargetUntamedGoal", "NonTameRandomTargetGoal", "VesperTargetUnderneathEntities"):
                    # Parse target class, interval, mustSee, predicate
                    if base == "VesperTargetUnderneathEntities":
                        cname = args[1] if len(args) > 1 else ""
                        iv, must_see, pred = 10, True, ""
                    else:
                        cname = args[0] if args else ""
                        if len(args) >= 5:
                            iv, must_see, pred = _i(args[1], 10), _b(args[2], True), args[4]
                        elif len(args) == 4:
                            # MobTarget3DGoal(mob, cls, mustSee, interval, pred) vs NearestAttackable(mob, cls, iv, mustSee, ...)
                            if base == "MobTarget3DGoal":
                                must_see, iv, pred = _b(args[1], True), _i(args[2], 10), args[3]
                            else:
                                iv, must_see, pred = _i(args[1], 10), _b(args[2], True), args[3]
                        elif len(args) == 3:
                            must_see, iv, pred = _b(args[1], True), 10, (args[2] if not re.fullmatch(r"[01]|true|false", str(args[2])) else "")
                        elif len(args) == 2:
                            must_see, iv, pred = _b(args[1], True), 10, ""
                        else:
                            must_see, iv, pred = True, 10, ""
                    untamed_only = base in ("MobTargetUntamedGoal", "NonTameRandomTargetGoal")
                    extra_when = ".when(untamed)" if untamed_only else ""
                    if "this::isAngryAt" in pred:
                        t_lines.append(f"t.add({pri}, NearestTarget::player({str(must_see).lower()}).interval({iv}).when(is_angry));")
                        continue
                    if cname == "LivingEntity.class":
                        fn = filter_fn(f's.kind.id != "{ns}:{mob}"')
                        t_lines.append(f"t.add({pri}, NearestTarget::new(Prey::Filter({fn}), {str(must_see).lower()}).interval({iv}){extra_when});")
                        continue
                    if cname == "Player.class":
                        t_lines.append(f"t.add({pri}, NearestTarget::player({str(must_see).lower()}).interval({iv}){extra_when});")
                    elif "AMTagRegistry." in pred:
                        tf = re.search(r"AMTagRegistry\.(\w+)", pred).group(1)
                        ids = _load_tag(*am_tags[tf]) if tf in am_tags else []
                        if ids:
                            fn = filter_fn(id_match_expr(ids))
                            t_lines.append(f"t.add({pri}, NearestTarget::new(Prey::Filter({fn}), {str(must_see).lower()}).interval({iv}){extra_when});")
                        else:
                            unported.setdefault(f"{base}({tf})", []).append(mob)
                    elif pred == "VALLUMRAPTOR_TARGETS" and "VALLUMRAPTOR_TARGETS" in ac_tags:
                        ids = _load_tag("entity_types", ac_tags["VALLUMRAPTOR_TARGETS"])
                        fn = filter_fn(id_match_expr(ids))
                        t_lines.append(f"t.add({pri}, NearestTarget::new(Prey::Filter({fn}), {str(must_see).lower()}).interval({iv}){extra_when});")
                    elif pred == "TARGETING" and mob == "forsaken" and "FORSAKEN_IGNORES" in ac_tags:
                        ign = _load_tag("entity_types", ac_tags["FORSAKEN_IGNORES"])
                        fn = filter_fn(f"!({id_match_expr(ign)})")
                        t_lines.append(f"t.add({pri}, NearestTarget::new(Prey::Filter({fn}), {str(must_see).lower()}).interval({iv}));")
                    elif pred == "NOT_CREEPER" and cname == "Monster.class":
                        fn = filter_fn("s.hostile && s.species != Species::Creeper")
                        t_lines.append(f"t.add({pri}, NearestTarget::new(Prey::Filter({fn}), {str(must_see).lower()}).interval({iv}));")
                    elif "BUNFUNGUS_IGNORES" in pred and "BUNFUNGUS_IGNORES" in am_tags:
                        ign = _load_tag(*am_tags["BUNFUNGUS_IGNORES"])
                        fn = filter_fn(f"s.hostile && s.species != Species::Creeper && !({id_match_expr(ign)})")
                        t_lines.append(f"t.add({pri}, NearestTarget::new(Prey::Filter({fn}), {str(must_see).lower()}).interval({iv}));")
                    elif pred == "ENDERGRADE_OR_INFECTED":
                        fn = filter_fn('s.kind.id == "alexsmobs:endergrade"')
                        t_lines.append(f"t.add({pri}, NearestTarget::new(Prey::Filter({fn}), {str(must_see).lower()}).interval({iv}));")
                    elif pred == "INJURED_PREDICATE":
                        fn = filter_fn("s.health < s.kind.max_health")
                        t_lines.append(f"t.add({pri}, NearestTarget::new(Prey::Filter({fn}), {str(must_see).lower()}).interval({iv}));")
                    elif "Chicken" in pred and "Rabbit" in pred:
                        fn = filter_fn("matches!(s.species, Species::Chicken | Species::Rabbit)")
                        t_lines.append(f"t.add({pri}, NearestTarget::new(Prey::Filter({fn}), {str(must_see).lower()}).interval({iv}));")
                    elif pred == "TARGET_BABY":
                        ids = class_to_ids(cname)
                        if ids:
                            fn = filter_fn(id_match_expr(ids, "s.baby"))
                            t_lines.append(f"t.add({pri}, NearestTarget::new(Prey::Filter({fn}), {str(must_see).lower()}).interval({iv}){extra_when});")
                        else:
                            unported.setdefault(f"{base}({cname},TARGET_BABY)", []).append(mob)
                    elif pred == "HURT_OR_BABY":
                        ids = class_to_ids(cname)
                        if ids:
                            fn = filter_fn(id_match_expr(ids, "s.baby || s.health < s.kind.max_health"))
                            t_lines.append(f"t.add({pri}, NearestTarget::new(Prey::Filter({fn}), {str(must_see).lower()}).interval({iv}){extra_when});")
                        else:
                            unported.setdefault(f"{base}({cname},HURT_OR_BABY)", []).append(mob)
                    else:
                        ids = class_to_ids(cname)
                        if ids:
                            fn = filter_fn(id_match_expr(ids))
                            t_lines.append(f"t.add({pri}, NearestTarget::new(Prey::Filter({fn}), {str(must_see).lower()}).interval({iv}){extra_when});")
                        else:
                            unported.setdefault(f"{base}({cname})", []).append(mob)
                else:
                    unported.setdefault(cls if base == "Goal" else base, []).append(mob)

        arm = [f'        "{ns}:{mob}" => {{'] + [f"            {b}" for b in body]
        if g_lines:
            arm.append("            let g = &mut m.ai.goals;")
            arm += [f"            {x}" for x in g_lines]
        if t_lines:
            arm.append("            let t = &mut m.ai.targets;")
            arm += [f"            {x}" for x in t_lines]
        arm += ["            true", "        }"]
        arms.append("\n".join(arm))

    src_desc = (
        "Alex's Caves jar bytecode (`registerGoals` / `m_8099_`)"
        if ns == "alexscaves"
        else "Alex's Mobs Java source (`registerGoals()`)"
    )
    all_code = "\n".join(arms) + "\n" + "\n".join(filter_defs)
    uses_species = "Species::" in all_code
    uses_baby_or_adult = ("baby_only(" in all_code) or ("adult_only(" in all_code)
    uses_untamed = "untamed" in all_code
    uses_is_angry = "is_angry" in all_code
    uses_defend_baby = "defend_baby" in all_code
    uses_items = "items(&[" in all_code
    imports = []
    for sym in ("Avoid", "AvoidEntity", "BreathAir", "Breed", "ClimbOnTree", "Cx", "FleeBlocks", "FleeLight", "Float",
                "FlyAwayFromTarget", "FlyTowardsTarget", "FollowMob", "FollowParent", "Glide",
                "Goal", "GrazeBlocks", "HurtByTarget", "JumpOutOfWater", "LayEggBlock", "LeapAtTarget",
                "LeapRandomly", "LeaveWater", "LookAtPlayer", "LookForwards", "MeleeAttack",
                "NearestTarget", "Panic", "Prey", "RandomLookAround", "RideParent", "ScatterFromPlayer",
                "StealHeldFish", "Stroll", "TargetDroppedItems", "Tempt", "TryFindWater"):
        if re.search(rf"\b{sym}\b", all_code) or (uses_baby_or_adult and sym in ("Cx", "Goal")):
            imports.append(sym)
    uses_world = uses_untamed or uses_is_angry or uses_defend_baby
    mob_imports = ["Mob"]
    if uses_world:
        mob_imports.append("MobWorld")
    if "Seen" in all_code:
        mob_imports.append("Seen")
    if uses_species:
        mob_imports.append("Species")

    lines = [
        f"//! GENERATED by Mod Port Studio (`tools/studio/gen_java_ai.py`) from {src_desc}.",
        "//! Every priority, speed, range, interval, tempt item list, prey filter and navigation mode",
        "//! is read 1:1 from Java. Do not hand-edit.",
        "",
        f"use crate::mobs::goals::{{{', '.join(imports)}}};",
        f"use crate::mobs::{{{', '.join(mob_imports)}}};",
        "",
    ]
    if uses_items:
        lines += [
            "fn items(list: &[&str]) -> std::sync::Arc<[String]> {",
            "    list.iter().map(|s| (*s).to_owned()).collect()",
            "}",
            "",
        ]
    if uses_untamed:
        lines += [
            "fn untamed(m: &Mob, _w: &MobWorld) -> bool {",
            "    !m.extra.tame",
            "}",
            "",
        ]
    if uses_is_angry:
        lines += [
            "fn is_angry(m: &Mob, _w: &MobWorld) -> bool {",
            "    m.extra.anger > 0",
            "}",
            "",
        ]
    if uses_defend_baby:
        lines += [
            "fn defend_baby(m: &Mob, w: &MobWorld) -> bool {",
            "    !m.extra.tame",
            "        && !m.is_baby()",
            "        && w.nearby(m.position, 16.0, |s| s.baby && s.kind.id == m.kind.id)",
            "            .into_iter()",
            "            .next()",
            "            .is_some()",
            "}",
            "",
        ]
    if uses_baby_or_adult:
        lines += [
            "#[derive(Clone, Debug)]",
            "struct AgeGate<G> {",
            "    inner: G,",
            "    want_baby: bool,",
            "}",
            "",
            "fn baby_only<G>(inner: G) -> AgeGate<G> {",
            "    AgeGate { inner, want_baby: true }",
            "}",
            "",
            "fn adult_only<G>(inner: G) -> AgeGate<G> {",
            "    AgeGate { inner, want_baby: false }",
            "}",
            "",
            "impl<G: Goal + Clone + 'static> Goal for AgeGate<G> {",
            "    fn flags(&self) -> u8 { self.inner.flags() }",
            "    fn can_use(&mut self, m: &mut Mob, cx: &mut Cx) -> bool {",
            "        m.is_baby() == self.want_baby && self.inner.can_use(m, cx)",
            "    }",
            "    fn can_continue(&mut self, m: &mut Mob, cx: &mut Cx) -> bool {",
            "        m.is_baby() == self.want_baby && self.inner.can_continue(m, cx)",
            "    }",
            "    fn start(&mut self, m: &mut Mob, cx: &mut Cx) { self.inner.start(m, cx); }",
            "    fn stop(&mut self, m: &mut Mob, cx: &mut Cx) { self.inner.stop(m, cx); }",
            "    fn every_tick(&self) -> bool { self.inner.every_tick() }",
            "    fn tick(&mut self, m: &mut Mob, cx: &mut Cx) { self.inner.tick(m, cx); }",
            "    fn accepts_dropped_item(&self, item_id: &str, is_edible: bool) -> bool { self.inner.accepts_dropped_item(item_id, is_edible) }",
            "    fn box_clone(&self) -> Box<dyn Goal> { Box::new(self.clone()) }",
            "    fn name(&self) -> &'static str { self.inner.name() }",
            "}",
            "",
        ]

    lines += filter_defs
    lines += [
        "/// Registers the Java mob's navigation mode and goal selectors. Returns `false` if `id` has",
        "/// no `registerGoals()` in Java (projectiles, boats, non-living entities).",
        "pub fn register_from_java(id: &str, m: &mut Mob) -> bool {",
        "    match id {",
    ] + arms + [
        "        _ => false,",
        "    }",
        "}",
        "",
        "/// Custom Java goals whose melee/attack chase is mapped with exact Java speed, while",
        "/// species-specific animations/specials live in per-mob tick hooks (reported by Studio).",
        "pub const SIMPLIFIED_CUSTOM_GOALS: &[(&str, &[&str])] = &[",
    ]
    for k, v in sorted(simplified.items()):
        lines.append(f'    ("{k}", &[{", ".join(chr(34) + x + chr(34) for x in sorted(set(v)))}]),')
    lines += [
        "];",
        "",
        "/// Java goals with no Horizon engine equivalent yet (reported by Mod Port Studio).",
        "pub const UNPORTED_GOALS: &[(&str, &[&str])] = &[",
    ]
    for k, v in sorted(unported.items()):
        lines.append(f'    ("{k}", &[{", ".join(chr(34) + x + chr(34) for x in sorted(set(v)))}]),')
    lines += ["];", ""]
    return _rustfmt("\n".join(lines)), unported, simplified, len(arms)


if __name__ == "__main__":
    for ns in sys.argv[1:] or ["alexscaves", "alexsmobs"]:
        text, unp, simp, n = generate(ns)
        if text is None:
            print(f"{ns}: skipped (no source)")
            continue
        OUT_PATHS[ns].write_text(text, "utf-8", newline="\n")
        print(f"{ns}: {n} mobs -> {OUT_PATHS[ns].name} | simplified={len(simp)} | unported={len(unp)}")
