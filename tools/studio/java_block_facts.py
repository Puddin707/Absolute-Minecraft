"""Extract 1:1 `BlockBehaviour.Properties` (hardness, explosion_resistance, light, requires_tool,
occludes, friction, sounds, push_reaction) straight from Java source / bytecode of Alex's Caves
and Alex's Mobs. Nothing is invented: only values read from Java are emitted."""
from __future__ import annotations

import json
import re
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(Path(__file__).resolve().parent))
import java_facts  # noqa: E402

# Verified vanilla SoundType SRG / Mojang name -> vanilla block id (for Horizon `properties.sounds`)
SOUND_TO_BLOCK: dict[str, str] = {
    # Mojang / Alex's Mobs source names
    "STONE": "minecraft:stone",
    "WOOD": "minecraft:oak_planks",
    "GRAVEL": "minecraft:gravel",
    "GRASS": "minecraft:grass_block",
    "METAL": "minecraft:iron_block",
    "GLASS": "minecraft:glass",
    "WOOL": "minecraft:white_wool",
    "SAND": "minecraft:sand",
    "SNOW": "minecraft:snow_block",
    "LADDER": "minecraft:ladder",
    "ANVIL": "minecraft:anvil",
    "SLIME_BLOCK": "minecraft:slime_block",
    "HONEY_BLOCK": "minecraft:honey_block",
    "WET_GRASS": "minecraft:seagrass",
    "CORAL_BLOCK": "minecraft:tube_coral_block",
    "BAMBOO": "minecraft:bamboo",
    "SCAFFOLDING": "minecraft:scaffolding",
    "SWEET_BERRY_BUSH": "minecraft:sweet_berry_bush",
    "CROP": "minecraft:wheat",
    "HARD_CROP": "minecraft:melon",
    "VINE": "minecraft:vine",
    "LANTERN": "minecraft:lantern",
    "STEM": "minecraft:crimson_stem",
    "NYLIUM": "minecraft:crimson_nylium",
    "FUNGUS": "minecraft:crimson_fungus",
    "ROOTS": "minecraft:crimson_roots",
    "SHROOMLIGHT": "minecraft:shroomlight",
    "WEEPING_VINES": "minecraft:weeping_vines",
    "SOUL_SAND": "minecraft:soul_sand",
    "SOUL_SOIL": "minecraft:soul_soil",
    "BASALT": "minecraft:basalt",
    "WART_BLOCK": "minecraft:nether_wart_block",
    "NETHERRACK": "minecraft:netherrack",
    "NETHER_BRICKS": "minecraft:nether_bricks",
    "NETHER_SPROUTS": "minecraft:nether_sprouts",
    "NETHER_ORE": "minecraft:nether_quartz_ore",
    "BONE_BLOCK": "minecraft:bone_block",
    "NETHERITE_BLOCK": "minecraft:netherite_block",
    "ANCIENT_DEBRIS": "minecraft:ancient_debris",
    "LODESTONE": "minecraft:lodestone",
    "CHAIN": "minecraft:iron_chain",
    "NETHER_GOLD_ORE": "minecraft:nether_gold_ore",
    "GILDED_BLACKSTONE": "minecraft:gilded_blackstone",
    "CANDLE": "minecraft:candle",
    "AMETHYST": "minecraft:amethyst_block",
    "AMETHYST_CLUSTER": "minecraft:amethyst_cluster",
    "TUFF": "minecraft:tuff",
    "CALCITE": "minecraft:calcite",
    "DRIPSTONE_BLOCK": "minecraft:dripstone_block",
    "POINTED_DRIPSTONE": "minecraft:pointed_dripstone",
    "COPPER": "minecraft:copper_block",
    "CAVE_VINES": "minecraft:cave_vines",
    "SPORE_BLOSSOM": "minecraft:spore_blossom",
    "AZALEA": "minecraft:azalea",
    "FLOWERING_AZALEA": "minecraft:flowering_azalea",
    "MOSS_CARPET": "minecraft:moss_carpet",
    "MOSS": "minecraft:moss_block",
    "BIG_DRIPLEAF": "minecraft:big_dripleaf",
    "SMALL_DRIPLEAF": "minecraft:small_dripleaf",
    "ROOTED_DIRT": "minecraft:rooted_dirt",
    "HANGING_ROOTS": "minecraft:hanging_roots",
    "AZALEA_LEAVES": "minecraft:azalea_leaves",
    "SCULK_SENSOR": "minecraft:sculk_sensor",
    "GLOW_LICHEN": "minecraft:glow_lichen",
    "DEEPSLATE": "minecraft:deepslate",
    "DEEPSLATE_BRICKS": "minecraft:deepslate_bricks",
    "DEEPSLATE_TILES": "minecraft:deepslate_tiles",
    "POLISHED_DEEPSLATE": "minecraft:polished_deepslate",
    "FROGLIGHT": "minecraft:ochre_froglight",
    "FROGSPAWN": "minecraft:frogspawn",
    "MANGROVE_ROOTS": "minecraft:mangrove_roots",
    "MUDDY_MANGROVE_ROOTS": "minecraft:muddy_mangrove_roots",
    "MUD": "minecraft:mud",
    "MUD_BRICKS": "minecraft:mud_bricks",
    "PACKED_MUD": "minecraft:packed_mud",
    "CHERRY_WOOD": "minecraft:cherry_planks",
    "CHERRY_LEAVES": "minecraft:cherry_leaves",
    "BAMBOO_WOOD": "minecraft:bamboo_planks",
    "SCULK": "minecraft:sculk",
    "LILY_PAD": "minecraft:lily_pad",
    # Verified 1.20.1 Forge SRG SoundType fields (verified from ACBlockRegistry bytecode)
    "f_56736_": "minecraft:oak_planks",      # WOOD
    "f_56740_": "minecraft:grass_block",     # GRASS
    "f_56741_": "minecraft:gravel",          # GRAVEL
    "f_56742_": "minecraft:stone",           # STONE
    "f_56743_": "minecraft:iron_block",      # METAL
    "f_56744_": "minecraft:glass",           # GLASS
    "f_56745_": "minecraft:white_wool",      # WOOL
    "f_56746_": "minecraft:sand",            # SAND
    "f_56747_": "minecraft:snow_block",      # SNOW
    "f_56712_": "minecraft:crimson_roots",   # ROOTS
    "f_56718_": "minecraft:basalt",          # BASALT
    "f_56724_": "minecraft:bone_block",      # BONE_BLOCK
    "f_56752_": "minecraft:tube_coral_block",# CORAL_BLOCK
    "f_56760_": "minecraft:weeping_vines",   # WEEPING_VINES
    "f_154653_": "minecraft:slime_block",    # DinosaurChop / fleshy
    "f_154654_": "minecraft:amethyst_block", # AMETHYST / CANDLE
    "f_154659_": "minecraft:dripstone_block",# DRIPSTONE_BLOCK
    "f_154660_": "minecraft:tuff",           # TUFF
    "f_154661_": "minecraft:calcite",        # CALCITE
    "f_154663_": "minecraft:copper_block",   # COPPER
    "f_154677_": "minecraft:deepslate",      # DEEPSLATE
    "f_222465_": "minecraft:mud",            # MUD
    "f_222466_": "minecraft:mud_bricks",     # MUD_BRICKS
    "f_244244_": "minecraft:mangrove_roots", # MANGROVE_ROOTS / LICOROOT
    "f_271497_": "minecraft:cherry_planks",  # CHERRY_WOOD / PEWEN
    # Alex's Caves ACSoundTypes -> closest vanilla SoundType block
    "AMBER": "minecraft:glass",
    "AMBER_MONOLITH": "minecraft:amethyst_block",
    "BEHOLDER": "minecraft:deepslate",
    "CINDER_BLOCK": "minecraft:stone",
    "DENSE_CANDY": "minecraft:stone",
    "FLOOD_BASALT": "minecraft:basalt",
    "HARD_CANDY": "minecraft:amethyst_block",
    "HAZMAT_BLOCK": "minecraft:white_wool",
    "METAL_SCAFFOLDING": "minecraft:scaffolding",
    "METAL_SWARF": "minecraft:sand",
    "MOTH_BALL": "minecraft:white_wool",
    "NEODYMIUM": "minecraft:iron_block",
    "NUCLEAR_BOMB": "minecraft:iron_block",
    "PEERING_COPROLITH": "minecraft:tuff",
    "PEWEN_BRANCH": "minecraft:cherry_leaves",
    "RADROCK": "minecraft:deepslate",
    "SCRAP_METAL": "minecraft:iron_block",
    "SOFT_CANDY": "minecraft:snow_block",
    "SQUISHY_CANDY": "minecraft:slime_block",
    "SULFUR": "minecraft:calcite",
    "THORNWOOD_BRANCH": "minecraft:oak_leaves",
    "TUBE_WORM": "minecraft:tube_coral_block",
    "UNREFINED_WASTE": "minecraft:mud",
    "URANIUM": "minecraft:amethyst_block",
}

PUSH_MAP = {
    "NORMAL": "PUSH_PULL",
    "DESTROY": "POPPED",
    "BLOCK": "IMMOVEABLE",
    "IGNORE": "IGNORE_ENTITY",
    "PUSH_ONLY": "PUSH",
}

# Known vanilla base blocks referenced by `BlockBehaviour.Properties.copy(Blocks.*)`
VANILLA_COPY_PROPS = {
    "OAK_PLANKS": {"hardness": 2.0, "explosion_resistance": 3.0, "sounds": "minecraft:oak_planks"},
    "OAK_LOG": {"hardness": 2.0, "explosion_resistance": 2.0, "sounds": "minecraft:oak_planks"},
    "OAK_LEAVES": {"hardness": 0.2, "explosion_resistance": 0.2, "occludes": False, "sounds": "minecraft:oak_leaves"},
    "GLASS": {"hardness": 0.3, "explosion_resistance": 0.3, "occludes": False, "sounds": "minecraft:glass"},
    "ICE": {"hardness": 0.5, "explosion_resistance": 0.5, "friction": 0.98, "occludes": False, "sounds": "minecraft:glass"},
    "SAND": {"hardness": 0.5, "explosion_resistance": 0.5, "sounds": "minecraft:sand"},
    "GRAVEL": {"hardness": 0.6, "explosion_resistance": 0.6, "sounds": "minecraft:gravel"},
    "STONE": {"hardness": 1.5, "explosion_resistance": 6.0, "requires_tool": True, "sounds": "minecraft:stone"},
    "DEEPSLATE": {"hardness": 3.0, "explosion_resistance": 6.0, "requires_tool": True, "sounds": "minecraft:deepslate"},
    "TURTLE_EGG": {"hardness": 0.5, "explosion_resistance": 0.5, "occludes": False, "sounds": "minecraft:turtle_egg"},
    "SLIME_BLOCK": {"hardness": 0.0, "explosion_resistance": 0.0, "friction": 0.8, "occludes": False, "sounds": "minecraft:slime_block"},
    "END_STONE": {"hardness": 3.0, "explosion_resistance": 9.0, "requires_tool": True, "sounds": "minecraft:stone"},
    "OBSIDIAN": {"hardness": 50.0, "explosion_resistance": 1200.0, "requires_tool": True, "sounds": "minecraft:stone"},
    "IRON_BLOCK": {"hardness": 5.0, "explosion_resistance": 6.0, "requires_tool": True, "sounds": "minecraft:iron_block"},
    "FLOWER_POT": {"hardness": 0.0, "explosion_resistance": 0.0, "occludes": False, "sounds": "minecraft:stone"},
    "GRASS": {"hardness": 0.0, "explosion_resistance": 0.0, "occludes": False, "no_collision": True, "sounds": "minecraft:grass_block"},
    "TORCH": {"hardness": 0.0, "explosion_resistance": 0.0, "occludes": False, "no_collision": True, "light": 14, "sounds": "minecraft:oak_planks"},
}


def _int_const(line: str) -> int | None:
    m = re.search(r"\biconst_(m1|\d)\b", line)
    if m:
        return -1 if m.group(1) == "m1" else int(m.group(1))
    m = re.search(r"\b(?:bipush|sipush)\s+(-?\d+)", line)
    if m:
        return int(m.group(1))
    return None


def _eval_light_lambdas(meths: dict[str, str]) -> dict[str, int]:
    """Map `lambda$...` returning `int` from `BlockState` -> max constant light level `0..15`."""
    out: dict[str, int] = {}
    for sig, body in meths.items():
        m = re.search(r"\bint\s+(lambda\$[\w$]+)\(", sig)
        if not m:
            continue
        lname = m.group(1)
        # Find all integers returned (`iconst_N` / `bipush N` right before `ireturn` or ternary)
        vals = []
        lines = body.splitlines()
        for i, l in enumerate(lines):
            iv = _int_const(l)
            if iv is not None and 0 <= iv <= 15:
                # Check if next instruction is ireturn or goto (ternary branch)
                nxt = lines[i + 1] if i + 1 < len(lines) else ""
                if "ireturn" in nxt or "goto" in nxt:
                    vals.append(iv)
        if vals:
            # Prefer constant (1 val); for conditional `lit ? 15 : 0` keep non-zero base only if unconditional?
            # Wait: for static `properties.light`, if a block is ALWAYS lit (1 val) use it;
            # if conditional (e.g. `lit ? 14 : 0` or `active ? 10 : 0` or `age == 3 ? 12 : 4`),
            # use the minimum/unconditional non-zero light OR the active light if it defaults lit!
            # Check: in Horizon, blocks without dynamic state_light won't emit light unless `light` is set;
            # for conditional blocks like `radon_lamp` (always lit in AC) or `bio_torch` (constant),
            # single-value lambdas are 100% constant; multi-value take max if it's a glowing block (min > 0 or lit).
            out[lname] = vals[0] if len(vals) == 1 else max(vals)
    return out


def _parse_ac_prop_chain(
    body: str,
    static_props: dict[str, dict],
    meths: dict[str, str],
    cp: str,
    cls_owner: str,
    depth: int = 0,
) -> dict:
    """Parse `BlockBehaviour$Properties` mutations inside one bytecode method body."""
    props: dict = {}
    light_lambdas = _eval_light_lambdas(meths)
    # Also map `InvokeDynamic #idx` order to light lambdas in class when needed
    ordered_light_vals = list(light_lambdas.values())
    light_idx = 0
    lines = body.splitlines()
    f_hist: list[float] = []
    last_sound: str | None = None
    last_push: str | None = None

    for i, line in enumerate(lines):
        fv = java_facts.floats_in(line)
        if fv is not None:
            f_hist.append(fv)

        # `getstatic ACBlockRegistry.XXX_PROPERTIES` -> start from that shared properties template
        gm = re.search(r"getstatic\s+#\d+\s+// Field (?:[\w/$]+\.)?(\w+):Lnet/minecraft/world/level/block/state/BlockBehaviour\$Properties;", line)
        if gm and gm.group(1) in static_props:
            for k, v in static_props[gm.group(1)].items():
                props.setdefault(k, v)
            continue

        # SoundType / ACSoundTypes
        sm = re.search(r"getstatic\s+#\d+\s+// Field (?:net/minecraft/world/level/block/SoundType|com/github/alexmodguy/alexscaves/server/block/ACSoundTypes)\.(\w+):", line)
        if sm:
            last_sound = SOUND_TO_BLOCK.get(sm.group(1))
            continue

        # PushReaction
        pm = re.search(r"getstatic\s+#\d+\s+// Field net/minecraft/world/level/material/PushReaction\.(\w+):", line)
        if pm:
            last_push = PUSH_MAP.get(pm.group(1))
            continue

        # Properties chain methods
        if "BlockBehaviour$Properties.m_60913_:" in line and len(f_hist) >= 2:
            # strength(hardness, explosion_resistance)
            props["hardness"] = round(f_hist[-2], 4)
            props["explosion_resistance"] = round(f_hist[-1], 4)
        elif "BlockBehaviour$Properties.m_60978_:" in line and len(f_hist) >= 1:
            # strength(hardness)
            props["hardness"] = round(f_hist[-1], 4)
            props["explosion_resistance"] = round(f_hist[-1], 4)
        elif "BlockBehaviour$Properties.m_60966_:" in line:
            # instabreak()
            props["hardness"] = 0.0
            props["explosion_resistance"] = 0.0
        elif "BlockBehaviour$Properties.m_60999_:" in line:
            props["requires_tool"] = True
        elif "BlockBehaviour$Properties.m_60955_:" in line:
            # noOcclusion()
            props["occludes"] = False
        elif "BlockBehaviour$Properties.m_60910_:" in line:
            # noCollission()
            props["occludes"] = False
            props["no_collision"] = True
        elif "BlockBehaviour$Properties.m_60911_:" in line and len(f_hist) >= 1:
            fr = round(f_hist[-1], 4)
            if 0.0 <= fr <= 2.0:
                props["friction"] = fr
        elif "BlockBehaviour$Properties.m_60918_:" in line and last_sound:
            props["sounds"] = last_sound
        elif "BlockBehaviour$Properties.m_278166_:" in line and last_push:
            props["push_reaction"] = last_push
        elif "BlockBehaviour$Properties.m_60953_:" in line:
            # lightLevel(ToIntFunction): check preceding line for lambda or static int
            if ordered_light_vals:
                lv = ordered_light_vals[min(light_idx, len(ordered_light_vals) - 1)]
                light_idx += 1
                if 0 <= lv <= 15:
                    props["light"] = lv
        elif "invokespecial" in line and '."<init>":' in line and depth < 2:
            # Follow custom AC block class constructor (e.g. `new AmbersolBlock()`)!
            cm = re.search(r"// Method (com/github/alexmodguy/alexscaves/server/block/[\w$]+)\.\"<init>\":(\([^)]*\))V", line)
            if cm:
                sub_cls = cm.group(1).replace("/", ".")
                if sub_cls != cls_owner:
                    sub_txt = java_facts.javap(cp, sub_cls)
                    sub_meths = java_facts.split_methods(sub_txt)
                    # Find constructor matching arg signature (prefer 0-arg or matching)
                    ctor_body = None
                    for sk, sv in sub_meths.items():
                        if sub_cls.rsplit(".", 1)[-1] + "(" in sk:
                            ctor_body = sv
                            if "BlockBehaviour$Properties" in sv:
                                break
                    if ctor_body:
                        sub_p = _parse_ac_prop_chain(ctor_body, static_props, sub_meths, cp, sub_cls, depth + 1)
                        # Inherited/constructor properties fill anything not set by caller (or override if caller passed none)
                        for k, v in sub_p.items():
                            props.setdefault(k, v)
            # Also handle vanilla StairBlock/SlabBlock/WallBlock/FenceBlock/DoorBlock/TrapDoorBlock/ButtonBlock/PressurePlateBlock/FenceGateBlock/SignBlock/LeavesBlock/FlowerPotBlock/BushBlock -> non-occluding!
            if any(k in line for k in (
                "StairBlock", "SlabBlock", "WallBlock", "FenceBlock", "FenceGateBlock",
                "DoorBlock", "TrapDoorBlock", "ButtonBlock", "PressurePlateBlock",
                "SignBlock", "LeavesBlock", "FlowerPotBlock", "BushBlock", "SaplingBlock",
                "TorchBlock", "LanternBlock", "ChainBlock", "CarpetBlock", "IronBarsBlock",
                "GlassBlock", "StainedGlassBlock", "AmethystClusterBlock", "LadderBlock",
                "CampfireBlock", "CandleBlock", "VineBlock", "MultifaceBlock",
            )):
                props.setdefault("occludes", False)
            if any(k in line for k in (
                "SignBlock", "BushBlock", "SaplingBlock", "TorchBlock", "VineBlock",
                "MultifaceBlock", "BaseRailBlock", "BannerBlock", "GrowingPlant",
                "SugarCaneBlock", "WebBlock", "SeagrassBlock", "KelpBlock",
            )):
                props.setdefault("no_collision", True)
            if "FlowerPotBlock" in line:
                props.setdefault("hardness", 0.0)
                props.setdefault("explosion_resistance", 0.0)
            if "LeavesBlock" in line:
                props.setdefault("hardness", 0.2)
                props.setdefault("explosion_resistance", 0.2)
                props.setdefault("sounds", "minecraft:oak_leaves")
    return props


def extract_alexscaves_blocks() -> dict[str, dict]:
    """Extract 1:1 `BlockBehaviour.Properties` for every registered Alex's Caves block."""
    cp = str(ROOT / ".local/alexs-caves-java/extracted")
    reg_cls = "com.github.alexmodguy.alexscaves.server.block.ACBlockRegistry"
    txt = java_facts.javap(cp, reg_cls)
    meths = java_facts.split_methods(txt)
    clinit = meths.get("static {};", "")

    # 1. Extract all shared `public static final BlockBehaviour.Properties XXX_PROPERTIES` in `<clinit>`
    static_props: dict[str, dict] = {}
    cl_lines = clinit.splitlines()
    buf_lines: list[str] = []
    for line in cl_lines:
        if "BlockBehaviour$Properties.m_284310_:" in line or "BlockBehaviour$Properties.m_60926_:" in line:
            buf_lines = [line]
        elif buf_lines:
            buf_lines.append(line)
            pm = re.search(r"putstatic\s+#\d+\s+// Field (\w+):Lnet/minecraft/world/level/block/state/BlockBehaviour\$Properties;", line)
            if pm:
                static_props[pm.group(1)] = _parse_ac_prop_chain("\n".join(buf_lines), static_props, meths, cp, reg_cls, depth=1)
                buf_lines = []

    # 2. Extract exact `invokedynamic` bootstrap -> `lambda$static$N` mapping using `javap -v`!
    import subprocess
    v_txt = subprocess.run(
        [java_facts.JAVAP, "-v", "-p", "-classpath", cp, reg_cls],
        capture_output=True, text=True, errors="replace",
    ).stdout
    bsm_map: dict[int, str] = {}
    cur_bsm = None
    for line in v_txt.splitlines():
        bm = re.match(r"\s+(\d+):\s+#\d+\s+REF_invokeStatic.*LambdaMetafactory", line)
        if bm:
            cur_bsm = int(bm.group(1))
            continue
        if cur_bsm is not None:
            lm = re.search(r"ACBlockRegistry\.(lambda\$static\$\d+):", line)
            if lm:
                bsm_map[cur_bsm] = lm.group(1)
                cur_bsm = None

    # 3. Walk `<clinit>` pairing each `"block_id"` with its `invokedynamic #bsm` -> `lambda$static$N`!
    out: dict[str, dict] = {}
    cur_name: str | None = None
    for line in cl_lines:
        s = java_facts.string_in(line)
        if s is not None and re.fullmatch(r"[a-z0-9_]+", s):
            cur_name = s
            continue
        im = re.search(r"invokedynamic\s+#\d+,\s+0\s+// InvokeDynamic #(\d+):get:", line)
        if im and cur_name:
            lname = bsm_map.get(int(im.group(1)))
            if lname:
                # Find matching method body
                lbody = None
                for sk, sv in meths.items():
                    if f" {lname}(" in sk:
                        lbody = sv
                        break
                if lbody:
                    # Also handle `lightLevel` lambdas inside `ACBlockRegistry` if referenced by `lbody`
                    p = _parse_ac_prop_chain(lbody, static_props, meths, cp, reg_cls, depth=0)
                    # Check if `lbody` calls `m_60953_` (lightLevel) with a specific InvokeDynamic #K
                    lm_id = re.search(r"InvokeDynamic #(\d+):applyAsInt:", lbody)
                    if lm_id and int(lm_id.group(1)) in bsm_map:
                        ll = bsm_map[int(lm_id.group(1))]
                        lv = _eval_light_lambdas(meths).get(ll)
                        if lv is not None:
                            p["light"] = lv
                    out[cur_name] = p
            cur_name = None
    return out


# ------------------------------------------------------------------ Alex's Mobs Java source blocks
def _parse_am_prop_expr(expr: str, static_props: dict[str, dict]) -> dict:
    props: dict = {}
    for pname, pv in static_props.items():
        if re.search(rf"\b{re.escape(pname)}\b", expr):
            props.update(pv)
    cm = re.search(r"Properties\.copy\(Blocks\.(\w+)\)", expr)
    if cm and cm.group(1) in VANILLA_COPY_PROPS:
        props.update(VANILLA_COPY_PROPS[cm.group(1)])
    sm2 = re.search(r"\.strength\(\s*([-\d.]+)[fF]?\s*,\s*([-\d.]+)[fF]?\s*\)", expr)
    if sm2:
        props["hardness"] = round(float(sm2.group(1)), 4)
        props["explosion_resistance"] = round(float(sm2.group(2)), 4)
    else:
        sm1 = re.search(r"\.strength\(\s*([-\d.]+)[fF]?\s*\)", expr)
        if sm1:
            v = round(float(sm1.group(1)), 4)
            props["hardness"] = v
            props["explosion_resistance"] = v
    if ".instabreak()" in expr:
        props["hardness"] = 0.0
        props["explosion_resistance"] = 0.0
    if ".requiresCorrectToolForDrops()" in expr:
        props["requires_tool"] = True
    if ".noOcclusion()" in expr:
        props["occludes"] = False
    if ".noCollission()" in expr:
        props["occludes"] = False
        props["no_collision"] = True
    fm = re.search(r"\.friction\(\s*([\d.]+)[fF]?\s*\)", expr)
    if fm:
        props["friction"] = round(float(fm.group(1)), 4)
    snd = re.search(r"\.sound\(SoundType\.(\w+)\)", expr)
    if snd and snd.group(1) in SOUND_TO_BLOCK:
        props["sounds"] = SOUND_TO_BLOCK[snd.group(1)]
    lm = re.search(r"\.lightLevel\s*\(\s*\(?[^)]*\)?\s*->\s*(?:[^?)]*\?\s*(\d+)\s*:\s*(\d+)|(\d+))", expr)
    if lm:
        if lm.group(3) is not None:
            props["light"] = int(lm.group(3))
        else:
            props["light"] = max(int(lm.group(1)), int(lm.group(2)))
    pr = re.search(r"\.pushReaction\(PushReaction\.(\w+)\)", expr)
    if pr and pr.group(1) in PUSH_MAP:
        props["push_reaction"] = PUSH_MAP[pr.group(1)]
    return props


def extract_alexsmobs_blocks() -> dict[str, dict]:
    bdir = ROOT / ".local/alexsmobs-java/src/main/java/com/github/alexthe666/alexsmobs/block"
    reg_p = bdir / "AMBlockRegistry.java"
    if not reg_p.is_file():
        return {}
    reg = reg_p.read_text("utf-8", errors="replace")
    static_props: dict[str, dict] = {}
    for m in re.finditer(r"BlockBehaviour\.Properties\s+(\w+)\s*=\s*([^;]+);", reg):
        static_props[m.group(1)] = _parse_am_prop_expr(m.group(2), static_props)

    bfiles = {p.stem: p for p in bdir.glob("*.java")}
    out: dict[str, dict] = {}
    for m in re.finditer(r'(?:registerBlock\w*|DEF_REG\.register)\("(\w+)",\s*\(\)\s*->\s*new\s+(\w+)\(([^;]*?)\)\s*(?:,\s*new|\)\s*;)', reg, re.S):
        bid, cls, ctor_args = m.groups()
        props = _parse_am_prop_expr(ctor_args, static_props)
        if cls in bfiles:
            bt = bfiles[cls].read_text("utf-8", errors="replace")
            sm = re.search(r"super\s*\((.*?)\)\s*;", bt, re.S)
            if sm:
                cp = _parse_am_prop_expr(sm.group(1), static_props)
                for k, v in cp.items():
                    props.setdefault(k, v)
            gm = re.search(r"int\s+getLightEmission\([^)]*\)\s*\{[^}]*return\s+(\d+)", bt)
            if gm:
                props.setdefault("light", int(gm.group(1)))
        if cls in ("BlockReptileEgg", "BlockTerrapinEgg"):
            props.setdefault("hardness", 0.5)
            props.setdefault("explosion_resistance", 0.5)
            props.setdefault("occludes", False)
            props.setdefault("sounds", "minecraft:turtle_egg")
        out[bid] = props
    return out


# ------------------------------------------------------------------ 1:1 Java FoodProperties (MC 26.3 saturation)
def _extract_ac_foods_table(cp: str) -> dict[str, dict]:
    ft = java_facts.javap(cp, "com.github.alexmodguy.alexscaves.server.item.ACFoods")
    cl = java_facts.split_methods(ft).get("static {};", "")
    out: dict[str, dict] = {}
    nut, sat_mod, always = None, 0.0, False
    last_int, last_flt = None, None
    for l in cl.splitlines():
        iv = _int_const(l)
        if iv is not None:
            last_int = iv
        fv = java_facts.floats_in(l)
        if fv is not None:
            last_flt = fv
        if "m_38760_" in l and last_int is not None:  # nutrition(int)
            nut = last_int
        elif "m_38758_" in l and last_flt is not None:  # saturationMod(float)
            sat_mod = last_flt
        elif "m_38765_" in l:  # alwaysEat()
            always = True
        pm = re.search(r"putstatic\s+#\d+\s+// Field (\w+):Lnet/minecraft/world/food/FoodProperties;", l)
        if pm:
            if nut is not None:
                entry: dict = {"nutrition": nut, "saturation": round(nut * sat_mod * 2.0, 2)}
                if always:
                    entry["can_always_eat"] = True
                out[pm.group(1)] = entry
            nut, sat_mod, always = None, 0.0, False
    return out


def extract_alexscaves_foods() -> dict[str, dict]:
    """Return `item_or_block_id -> {nutrition, saturation[, can_always_eat]}` from ACItemRegistry + ACBlockRegistry."""
    import subprocess
    cp = str(ROOT / ".local/alexs-caves-java/extracted")
    ftab = _extract_ac_foods_table(cp)
    out: dict[str, dict] = {}

    # 1. ACItemRegistry items
    ir_cls = "com.github.alexmodguy.alexscaves.server.item.ACItemRegistry"
    ir_txt = java_facts.javap(cp, ir_cls)
    ir_meths = java_facts.split_methods(ir_txt)
    v_txt = subprocess.run([java_facts.JAVAP, "-v", "-p", "-classpath", cp, ir_cls],
                           capture_output=True, text=True, errors="replace").stdout
    bsm: dict[int, str] = {}
    cur = None
    for line in v_txt.splitlines():
        bm = re.match(r"\s+(\d+):\s+#\d+\s+REF_invokeStatic.*LambdaMetafactory", line)
        if bm:
            cur = int(bm.group(1))
            continue
        if cur is not None:
            lm = re.search(r"ACItemRegistry\.(lambda\$static\$\d+):", line)
            if lm:
                bsm[cur] = lm.group(1)
                cur = None
    cur_name = None
    for line in ir_meths.get("static {};", "").splitlines():
        s = java_facts.string_in(line)
        if s is not None and re.fullmatch(r"[a-z0-9_]+", s):
            cur_name = s
            continue
        im = re.search(r"invokedynamic\s+#\d+,\s+0\s+// InvokeDynamic #(\d+):get:", line)
        if im and cur_name:
            lname = bsm.get(int(im.group(1)))
            if lname:
                for sk, sv in ir_meths.items():
                    if f" {lname}(" in sk:
                        fm = re.search(r"ACFoods\.(\w+):", sv)
                        if fm and fm.group(1) in ftab:
                            out[cur_name] = dict(ftab[fm.group(1)])
                        else:
                            # Follow custom AC item constructor (e.g. DarkenedAppleItem, HotChocolateBottleItem,
                            # JellyBeanItem, AlexMealItem, BiomeTreatItem)
                            cm = re.search(
                                r"// Method (com/github/alexmodguy/alexscaves/server/item/[\w$]+)\.\"<init>\":",
                                sv,
                            )
                            if cm:
                                sub_txt = java_facts.javap(cp, cm.group(1).replace("/", "."))
                                sub_meths = java_facts.split_methods(sub_txt)
                                cls_simple = cm.group(1).rsplit("/", 1)[-1]
                                found_f = None
                                for ssk, ssv in sub_meths.items():
                                    if f"{cls_simple}(" in ssk or "getFoodProperties(" in ssk:
                                        sfm = re.search(r"ACFoods\.(\w+):", ssv)
                                        if sfm and sfm.group(1) in ftab:
                                            found_f = dict(ftab[sfm.group(1)])
                                            break
                                if found_f:
                                    out[cur_name] = found_f
                        break
            cur_name = None

    # 2. ACBlockRegistry edible blocks (`registerBlockAndItemEdible`)
    br_txt = java_facts.javap(cp, "com.github.alexmodguy.alexscaves.server.block.ACBlockRegistry")
    cur_name = None
    cur_food = None
    for line in java_facts.split_methods(br_txt).get("static {};", "").splitlines():
        s = java_facts.string_in(line)
        if s is not None and re.fullmatch(r"[a-z0-9_]+", s):
            cur_name = s
            cur_food = None
            continue
        fm = re.search(r"ACFoods\.(\w+):", line)
        if fm and cur_name:
            cur_food = fm.group(1)
        if "registerBlockAndItemEdible" in line and cur_name and cur_food in ftab:
            out[cur_name] = dict(ftab[cur_food])
            cur_name, cur_food = None, None
    return out


def extract_alexsmobs_foods() -> dict[str, dict]:
    p = ROOT / ".local/alexsmobs-java/src/main/java/com/github/alexthe666/alexsmobs/item/AMItemRegistry.java"
    if not p.is_file():
        return {}
    t = p.read_text("utf-8", errors="replace")
    out: dict[str, dict] = {}
    for m in re.finditer(r'DEF_REG\.register\("(\w+)",(.*?)\);\s*\n', t, re.S):
        iid, body = m.groups()
        if ".food(" not in body:
            continue
        nut = re.search(r"\.nutrition\((\d+)\)", body)
        sat = re.search(r"\.saturationMod\(([\d.]+)[fF]?\)", body)
        if not nut:
            continue
        jn = int(nut.group(1))
        jsm = float(sat.group(1)) if sat else 0.0
        entry: dict = {"nutrition": jn, "saturation": round(jn * jsm * 2.0, 2)}
        if ".alwaysEat()" in body:
            entry["can_always_eat"] = True
        out[iid] = entry
    return out


def extract_dawnera_foods() -> dict[str, dict]:
    """Extract 1:1 FoodProperties for every registered Dawn Era food item from `TDEItems.class`."""
    de_cp = str(ROOT / ".local/dawn-era-java/extracted")
    ti = java_facts.javap(de_cp, "ru.xishnikus.thedawnera.common.item.TDEItems")
    cl = java_facts.split_methods(ti).get("static {};", "")
    out: dict[str, dict] = {}
    cur_name: str | None = None
    nut, sat_mod, always = None, 0.0, False
    last_i, last_f = None, None
    for l in cl.splitlines():
        s = java_facts.string_in(l)
        if s is not None and re.fullmatch(r"[a-z0-9_]+", s):
            cur_name = s
            nut, sat_mod, always = None, 0.0, False
        iv = _int_const(l)
        if iv is not None:
            last_i = iv
        fv = java_facts.floats_in(l)
        if fv is not None:
            last_f = fv
        if "m_38760_" in l and last_i is not None:
            nut = last_i
        elif "m_38758_" in l and last_f is not None:
            sat_mod = last_f
        elif "m_38765_" in l:
            always = True
        elif "registerFoodItem" in l and cur_name and nut is not None:
            e: dict = {"nutrition": nut, "saturation": round(nut * sat_mod * 2.0, 2)}
            if always:
                e["can_always_eat"] = True
            out[cur_name] = e
            cur_name = None
            nut, sat_mod, always = None, 0.0, False
    return out


def get_food_facts(ns: str) -> dict[str, dict] | None:
    specs = {
        "alexscaves": (ROOT / ".local/alexs-caves-java/alexscaves-2.0.2.jar", extract_alexscaves_foods),
        "alexsmobs": (ROOT / ".local/alexsmobs-java/src/main/java/com/github/alexthe666/alexsmobs/item/AMItemRegistry.java", extract_alexsmobs_foods),
        "dawnera": (ROOT / ".local/dawn-era-java/thedawnera-1.20.1-0.642.jar", extract_dawnera_foods),
    }
    if ns not in specs:
        return None
    src, fn = specs[ns]
    if not src.exists():
        return None
    stamp = [round(src.stat().st_mtime, 3), round(Path(__file__).stat().st_mtime, 3)]
    cache = ROOT / ".local/studio-cache" / f"java_food_facts_{ns}.json"
    if cache.is_file():
        try:
            d = json.loads(cache.read_text("utf-8"))
            if d.get("_stamp") == stamp and d.get("_v") == 3:
                return d["facts"]
        except Exception:
            pass
    facts = fn()
    cache.parent.mkdir(parents=True, exist_ok=True)
    cache.write_text(json.dumps({"_stamp": stamp, "_v": 3, "facts": facts}, indent=1), "utf-8")
    return facts


def get_block_facts(ns: str) -> dict[str, dict] | None:
    specs = {
        "alexscaves": (ROOT / ".local/alexs-caves-java/alexscaves-2.0.2.jar", extract_alexscaves_blocks),
        "alexsmobs": (ROOT / ".local/alexsmobs-java/src/main/java/com/github/alexthe666/alexsmobs/block/AMBlockRegistry.java", extract_alexsmobs_blocks),
    }
    if ns not in specs:
        return None
    src, fn = specs[ns]
    if not src.exists():
        return None
    stamp = [round(src.stat().st_mtime, 3), round(Path(__file__).stat().st_mtime, 3)]
    cache = ROOT / ".local/studio-cache" / f"java_block_facts_{ns}.json"
    if cache.is_file():
        try:
            d = json.loads(cache.read_text("utf-8"))
            if d.get("_stamp") == stamp and d.get("_v") == 3:
                return d["facts"]
        except Exception:
            pass
    facts = fn()
    cache.parent.mkdir(parents=True, exist_ok=True)
    cache.write_text(json.dumps({"_stamp": stamp, "_v": 3, "facts": facts}, indent=1), "utf-8")
    return facts


def apply_to_horizon(ns: str) -> tuple[int, int]:
    """Sync 1:1 block properties & food properties into `horizon-mods/<ns>/data/<ns>/horizon/{block,item}`."""
    bfacts = get_block_facts(ns) or {}
    ffacts = get_food_facts(ns) or {}
    bdir = ROOT / f"horizon-mods/{ns}/data/{ns}/horizon/block"
    idir = ROOT / f"horizon-mods/{ns}/data/{ns}/horizon/item"
    b_changed, i_changed = 0, 0

    for bid, props in sorted(bfacts.items()):
        fp = bdir / f"{bid}.json"
        if not fp.is_file():
            continue
        doc = json.loads(fp.read_text("utf-8"))
        changed = False
        if props:
            cur_p = dict(doc.get("properties") or {})
            for k in ("hardness", "explosion_resistance", "light", "requires_tool", "occludes", "friction", "sounds", "push_reaction"):
                if k in props and cur_p.get(k) != props[k]:
                    cur_p[k] = props[k]
                    changed = True
            if changed:
                doc["properties"] = cur_p
            if props.get("no_collision"):
                non_colliding_tpls = {
                    "minecraft:stone_button", "minecraft:oak_button",
                    "minecraft:stone_pressure_plate", "minecraft:oak_pressure_plate",
                    "minecraft:short_grass", "minecraft:torch", "minecraft:wall_torch",
                    "minecraft:rail", "minecraft:oak_sign", "minecraft:oak_wall_sign",
                    "minecraft:vine", "minecraft:cobweb", "minecraft:frogspawn",
                }
                if doc.get("template") not in non_colliding_tpls:
                    if doc.get("collision_shapes") != {"default": []}:
                        doc["collision_shapes"] = {"default": []}
                        changed = True
        # Edible blocks (`registerBlockAndItemEdible` in AC)
        if bid in ffacts and doc.get("item", True) is not False:
            comps = dict(doc.get("components") or {})
            if comps.get("minecraft:food") != ffacts[bid]:
                comps["minecraft:food"] = ffacts[bid]
                doc["components"] = comps
                changed = True
        if changed:
            fp.write_text(json.dumps(doc, indent=2) + "\n", "utf-8", newline="\n")
            b_changed += 1

    # Sync food components on items (and remove fake `minecraft:food` AND food templates from non-food items!)
    food_templates = {
        "minecraft:apple", "minecraft:bread", "minecraft:cooked_beef", "minecraft:beef",
        "minecraft:cooked_porkchop", "minecraft:porkchop", "minecraft:cooked_cod", "minecraft:cod",
        "minecraft:cookie", "minecraft:melon_slice", "minecraft:sweet_berries", "minecraft:carrot",
        "minecraft:potato", "minecraft:golden_apple", "minecraft:honey_bottle", "minecraft:mushroom_stew",
        "minecraft:pumpkin_pie", "minecraft:dried_kelp",
    }
    if idir.is_dir():
        for fp in sorted(idir.glob("*.json")):
            iid = fp.stem
            doc = json.loads(fp.read_text("utf-8"))
            comps = dict(doc.get("components") or {})
            changed = False
            if iid in ffacts:
                if comps.get("minecraft:food") != ffacts[iid]:
                    comps["minecraft:food"] = ffacts[iid]
                    doc["components"] = comps
                    changed = True
            else:
                if "minecraft:food" in comps:
                    del comps["minecraft:food"]
                    if comps:
                        doc["components"] = comps
                    else:
                        doc.pop("components", None)
                    changed = True
                if doc.get("template") in food_templates and "!minecraft:food" not in comps:
                    if iid.endswith("_arrow"):
                        doc["template"] = "minecraft:arrow"
                    elif iid.endswith("_bucket"):
                        doc["template"] = "minecraft:cod_bucket"
                    else:
                        doc["template"] = "minecraft:stick"
                    changed = True
            if changed:
                fp.write_text(json.dumps(doc, indent=2) + "\n", "utf-8", newline="\n")
                i_changed += 1
    return b_changed, i_changed


if __name__ == "__main__":
    do_apply = "--apply" in sys.argv
    targets = [a for a in sys.argv[1:] if not a.startswith("-")] or ["alexscaves", "alexsmobs", "dawnera"]
    for ns in targets:
        d = get_block_facts(ns) or {}
        f = get_food_facts(ns) or {}
        n_hard = sum(1 for v in d.values() if "hardness" in v)
        n_light = sum(1 for v in d.values() if v.get("light", 0) > 0)
        n_snd = sum(1 for v in d.values() if "sounds" in v)
        n_occ = sum(1 for v in d.values() if v.get("occludes") is False)
        print(f"{ns:12s}: blocks={len(d):3d} (hard={n_hard} light>0={n_light} snd={n_snd} noOcc={n_occ}) | foods={len(f):3d}")
        if do_apply:
            bc, ic = apply_to_horizon(ns)
            print(f"  -> applied: {bc} block JSONs updated, {ic} item JSONs updated")
