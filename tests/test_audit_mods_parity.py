"""Unit tests for `tools/audit_mods_parity.py` using synthetic temporary fixtures."""

from __future__ import annotations

import json
import struct
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path
from unittest.mock import patch

REPO_ROOT = Path(__file__).resolve().parent.parent
if str(REPO_ROOT) not in sys.path:
    sys.path.insert(0, str(REPO_ROOT))

from tools import audit_mods_parity as amp


class _ClassBuilder:
    """Minimal pure-Python JVM classfile assembler for synthetic bytecode tests."""

    def __init__(self, this_class: str, super_class: str = "java/lang/Object") -> None:
        self.cp: list[bytes] = [b""]  # 1-based indexing
        self.this_cls = self.add_class(this_class)
        self.super_cls = self.add_class(super_class)
        self.methods: list[tuple[int, int, int, bytes]] = []
        self.bootstrap_methods: list[tuple[int, list[int]]] = []

    def _add_cp(self, entry: bytes) -> int:
        self.cp.append(entry)
        return len(self.cp) - 1

    def add_utf8(self, text: str) -> int:
        raw = text.encode("utf-8")
        return self._add_cp(b"\x01" + struct.pack(">H", len(raw)) + raw)

    def add_float(self, val: float) -> int:
        return self._add_cp(b"\x04" + struct.pack(">f", val))

    def add_class(self, internal_name: str) -> int:
        return self._add_cp(b"\x07" + struct.pack(">H", self.add_utf8(internal_name)))

    def add_string(self, text: str) -> int:
        return self._add_cp(b"\x08" + struct.pack(">H", self.add_utf8(text)))

    def add_name_and_type(self, name: str, desc: str) -> int:
        return self._add_cp(
            b"\x0c" + struct.pack(">HH", self.add_utf8(name), self.add_utf8(desc))
        )

    def add_fieldref(self, cls: str, name: str, desc: str) -> int:
        return self._add_cp(
            b"\x09"
            + struct.pack(">HH", self.add_class(cls), self.add_name_and_type(name, desc))
        )

    def add_methodref(self, cls: str, name: str, desc: str, interface: bool = False) -> int:
        tag = b"\x0b" if interface else b"\x0a"
        return self._add_cp(
            tag + struct.pack(">HH", self.add_class(cls), self.add_name_and_type(name, desc))
        )

    def add_method_handle(self, kind: int, ref_idx: int) -> int:
        return self._add_cp(b"\x0f" + struct.pack(">BH", kind, ref_idx))

    def add_invokedynamic(self, bm_idx: int, name: str, desc: str) -> int:
        nat = self.add_name_and_type(name, desc)
        return self._add_cp(b"\x12" + struct.pack(">HH", bm_idx, nat))

    def add_bootstrap(self, mh_idx: int, args: list[int]) -> int:
        self.bootstrap_methods.append((mh_idx, args))
        return len(self.bootstrap_methods) - 1

    def add_method(self, name: str, desc: str, code: bytes, flags: int = 0x0008) -> None:
        self.methods.append((flags, self.add_utf8(name), self.add_utf8(desc), code))

    def build(self) -> bytes:
        code_attr_name = self.add_utf8("Code")
        bm_attr_name = self.add_utf8("BootstrapMethods") if self.bootstrap_methods else 0

        out = bytearray()
        out.extend(b"\xca\xfe\xba\xbe")
        out.extend(struct.pack(">HH", 0, 61))
        out.extend(struct.pack(">H", len(self.cp)))
        for entry in self.cp[1:]:
            out.extend(entry)
        out.extend(struct.pack(">HHH", 0x0021, self.this_cls, self.super_cls))
        out.extend(struct.pack(">HH", 0, 0))  # 0 interfaces, 0 fields

        out.extend(struct.pack(">H", len(self.methods)))
        for flags, name_i, desc_i, code in self.methods:
            out.extend(struct.pack(">HHHH", flags, name_i, desc_i, 1))
            code_payload = (
                struct.pack(">HHI", 8, 4, len(code))
                + code
                + struct.pack(">HH", 0, 0)
            )
            out.extend(struct.pack(">HI", code_attr_name, len(code_payload)))
            out.extend(code_payload)

        if self.bootstrap_methods:
            bm_buf = bytearray(struct.pack(">H", len(self.bootstrap_methods)))
            for mh_idx, args in self.bootstrap_methods:
                bm_buf.extend(struct.pack(">HH", mh_idx, len(args)))
                for a in args:
                    bm_buf.extend(struct.pack(">H", a))
            out.extend(struct.pack(">H", 1))
            out.extend(struct.pack(">HI", bm_attr_name, len(bm_buf)))
            out.extend(bm_buf)
        else:
            out.extend(struct.pack(">H", 0))
        return bytes(out)


def _write_text(path: Path, text: str) -> None:
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(text, encoding="utf-8")


def _write_json(path: Path, obj: object) -> None:
    _write_text(path, json.dumps(obj, indent=2))


def _seed_minimal_horizon_repo(repo: Path) -> None:
    """Create a minimal synthetic repo layout with valid manifests, JSON, and Rust stubs."""
    for spec in amp.MOD_SPECS:
        if spec.horizon_mod_dir:
            mod_dir = repo / spec.horizon_mod_dir
            _write_text(
                mod_dir / "horizon-mod.toml",
                f'id = "{spec.mod_id}"\nname = "{spec.mod_id}"\nversion = "1.0.0"\napi = "0.2"\n'
                f'namespaces = {json.dumps(list(spec.namespaces))}\n',
            )
            ns = spec.namespaces[0]
            _write_json(mod_dir / "assets" / ns / "lang" / "en_us.json", {})
            _write_json(mod_dir / "assets" / ns / "lang" / "vi_vn.json", {})
        for rf in spec.rust_files:
            _write_text(repo / rf, "// clean rust module\n")
    _write_text(repo / "crates/horizon-client/src/mobs/citadel.rs", "")
    _write_text(repo / "crates/horizon-client/src/mobs/citadel/pack1_models.rs", "")
    _write_text(repo / "crates/horizon-client/src/mobs/species.rs", "")


class AuditModsParityTests(unittest.TestCase):
    def test_missing_local_skips_gracefully_exit_zero_and_require_local_fails(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            repo = Path(tmp)
            _seed_minimal_horizon_repo(repo)
            missing_local = repo / ".local_missing"
            rc = amp.main(
                [
                    "--repo-root",
                    str(repo),
                    "--local-dir",
                    str(missing_local),
                ]
            )
            self.assertEqual(rc, 0)

            rc_req = amp.main(
                [
                    "--repo-root",
                    str(repo),
                    "--local-dir",
                    str(missing_local),
                    "--require-local",
                ]
            )
            self.assertEqual(rc_req, 2)

    def test_comment_stripping_ignores_commented_registrations(self) -> None:
        src = '''
        public class RelicsItems {
            public static final DeferredRegister<Item> ITEMS = DeferredRegister.create(BuiltInRegistries.ITEM, "relics");
            // public static final DeferredHolder<Item, Item> PHANTOM = ITEMS.register("phantom_boot", PhantomBootItem::new);
            /* public static final DeferredHolder<Item, Item> OLD = ITEMS.register("old_relic", OldItem::new); */
            public static final DeferredHolder<Item, Item> CHORUS = ITEMS.register("chorus_staff", ChorusStaffItem::new);
            public static final String KEEP = "// not a comment /* keep */";
        }
        '''
        stripped = amp.strip_c_comments(src)
        self.assertNotIn("phantom_boot", stripped)
        self.assertNotIn("old_relic", stripped)
        self.assertIn("chorus_staff", stripped)
        self.assertIn("// not a comment /* keep */", stripped)

        with tempfile.TemporaryDirectory() as tmp:
            java_root = Path(tmp)
            _write_text(
                java_root / "src/main/java/it/hurts/sskirillss/relics/init/RelicsItems.java",
                src,
            )
            spec = amp.MOD_SPEC_MAP["relics"]
            facts = amp.ExtractedFacts()
            amp.extract_java_source_facts(spec, java_root, facts)
            self.assertEqual(facts.registries["item"], {"chorus_staff"})

    def test_ec_ad_classfile_constant_pool_parser(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            class_root = Path(tmp) / "com/eternal_creations/archies_dino_mod"

            # 1. ADBlocks.class: registers "amber_ore" -> field AMBER_ORE
            cb_blk = _ClassBuilder(
                "com/eternal_creations/archies_dino_mod/common/block/ADBlocks"
            )
            s_blk = cb_blk.add_string("amber_ore")
            reg_blk = cb_blk.add_methodref(
                "com/eternal_creations/archies_dino_mod/common/block/ADBlocks",
                "registerBlock",
                "(Ljava/lang/String;Ljava/util/function/Supplier;)Ljava/lang/Object;",
            )
            f_blk = cb_blk.add_fieldref(
                "com/eternal_creations/archies_dino_mod/common/block/ADBlocks",
                "AMBER_ORE",
                "Ljava/lang/Object;",
            )
            cb_blk.add_method(
                "<clinit>",
                "()V",
                b"\x13" + struct.pack(">H", s_blk)
                + b"\x01"
                + b"\xb8" + struct.pack(">H", reg_blk)
                + b"\xb3" + struct.pack(">H", f_blk)
                + b"\xb1",
            )
            (class_root / "common/block").mkdir(parents=True)
            (class_root / "common/block/ADBlocks.class").write_bytes(cb_blk.build())

            # 2. ADItems.class: registers "lush_core" via registerItem + block item via ADBlocks.AMBER_ORE
            cb_itm = _ClassBuilder(
                "com/eternal_creations/archies_dino_mod/common/items/ADItems"
            )
            s_itm = cb_itm.add_string("lush_core")
            reg_itm = cb_itm.add_methodref(
                "com/eternal_creations/archies_dino_mod/platform/services/ICommonHelper",
                "registerItem",
                "(Ljava/lang/String;Ljava/util/function/Function;)Ljava/lang/Object;",
                interface=True,
            )
            get_blk = cb_itm.add_fieldref(
                "com/eternal_creations/archies_dino_mod/common/block/ADBlocks",
                "AMBER_ORE",
                "Ljava/lang/Object;",
            )
            reg_blk_itm = cb_itm.add_methodref(
                "com/eternal_creations/archies_dino_mod/common/items/ADItems",
                "registerBlock",
                "(Ljava/lang/Object;)Ljava/lang/Object;",
            )
            cb_itm.add_method(
                "<clinit>",
                "()V",
                b"\x13" + struct.pack(">H", s_itm)
                + b"\x01"
                + b"\xb9" + struct.pack(">H", reg_itm) + b"\x03\x00"
                + b"\xb2" + struct.pack(">H", get_blk)
                + b"\xb8" + struct.pack(">H", reg_blk_itm)
                + b"\xb1",
            )
            (class_root / "common/items").mkdir(parents=True)
            (class_root / "common/items/ADItems.class").write_bytes(cb_itm.build())

            # 3. ADEntityTypes.class: registers "therimoss" with lambda$static$0 calling method_17687(2.4f, 3.5f)
            ent_cls = "com/eternal_creations/archies_dino_mod/common/entity/ADEntityTypes"
            cb_ent = _ClassBuilder(ent_cls)
            f_w = cb_ent.add_float(2.4)
            f_h = cb_ent.add_float(3.5)
            sized_m = cb_ent.add_methodref(
                "net/minecraft/class_1299$class_1300",
                "method_17687",
                "(FF)Lnet/minecraft/class_1299$class_1300;",
            )
            cb_ent.add_method(
                "lambda$static$0",
                "(Lnet/minecraft/class_1299$class_1300;)Lnet/minecraft/class_1299$class_1300;",
                b"\x13" + struct.pack(">H", f_w)
                + b"\x13" + struct.pack(">H", f_h)
                + b"\xb6" + struct.pack(">H", sized_m)
                + b"\xb0",
            )
            metafactory_ref = cb_ent.add_methodref(
                "java/lang/invoke/LambdaMetafactory",
                "metafactory",
                "(Ljava/lang/invoke/MethodHandles$Lookup;Ljava/lang/String;Ljava/lang/invoke/MethodType;Ljava/lang/invoke/MethodType;Ljava/lang/invoke/MethodHandle;Ljava/lang/invoke/MethodType;)Ljava/lang/invoke/CallSite;",
            )
            bm_mh = cb_ent.add_method_handle(6, metafactory_ref)
            lam_ref = cb_ent.add_methodref(
                ent_cls,
                "lambda$static$0",
                "(Lnet/minecraft/class_1299$class_1300;)Lnet/minecraft/class_1299$class_1300;",
            )
            lam_mh = cb_ent.add_method_handle(6, lam_ref)
            bm_idx = cb_ent.add_bootstrap(bm_mh, [lam_mh])
            indy = cb_ent.add_invokedynamic(bm_idx, "apply", "()Ljava/util/function/Function;")
            s_ent = cb_ent.add_string("therimoss")
            reg_ent = cb_ent.add_methodref(ent_cls, "register", "(Ljava/lang/String;)Ljava/lang/Object;")
            cb_ent.add_method(
                "<clinit>",
                "()V",
                b"\x13" + struct.pack(">H", s_ent)
                + b"\xba" + struct.pack(">H", indy) + b"\x00\x00"
                + b"\xb8" + struct.pack(">H", reg_ent)
                + b"\xb1",
            )
            (class_root / "common/entity").mkdir(parents=True)
            (class_root / "common/entity/ADEntityTypes.class").write_bytes(cb_ent.build())

            # 4. ADSoundEvents.class: registerMobSound("therimoss.idle") -> mob.therimoss.idle
            snd_cls = "com/eternal_creations/archies_dino_mod/common/sound/ADSoundEvents"
            cb_snd = _ClassBuilder(snd_cls)
            s_snd = cb_snd.add_string("therimoss.idle")
            reg_snd = cb_snd.add_methodref(
                snd_cls, "registerMobSound", "(Ljava/lang/String;)Ljava/lang/Object;"
            )
            cb_snd.add_method(
                "<clinit>",
                "()V",
                b"\x12" + struct.pack(">B", s_snd)
                + b"\xb8" + struct.pack(">H", reg_snd)
                + b"\xb1",
            )
            (class_root / "common/sound").mkdir(parents=True)
            (class_root / "common/sound/ADSoundEvents.class").write_bytes(cb_snd.build())

            facts = amp.ExtractedFacts()
            amp.extract_classfile_facts(class_root, facts, use_javap=False)
            self.assertEqual(facts.registries["block"], {"amber_ore"})
            self.assertEqual(facts.registries["item"], {"lush_core", "amber_ore"})
            self.assertEqual(facts.registries["entity_type"], {"therimoss"})
            self.assertEqual(facts.hitboxes["therimoss"], (2.4, 3.5))
            self.assertEqual(facts.registries["sound_event"], {"mob.therimoss.idle"})

    def test_waystones_discriminated_expansion(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            repo = Path(tmp)
            _seed_minimal_horizon_repo(repo)
            java_root = repo / ".local/waystones-java/Waystones"
            api = java_root / "common/src/main/java/net/blay09/mods/waystones/api"
            _write_text(
                api / "WaystoneTypes.java",
                'public class WaystoneTypes { public static final X A = new BuiltinWaystoneType("andesite", 0); }',
            )
            _write_text(
                api / "SharestoneTypes.java",
                'public class SharestoneTypes { public static final X C = new BuiltinSharestoneType("copper", 0); }',
            )
            _write_text(
                api / "PortstoneTypes.java",
                'public class PortstoneTypes { public static final X U = new BuiltinPortstoneType("unscoped"); public static final X C = new BuiltinPortstoneType("copper"); }',
            )
            _write_text(
                api / "WarpStoneTypes.java",
                'public class WarpStoneTypes { public static final X U = new BuiltinWarpStoneType("unscoped"); public static final X C = new BuiltinWarpStoneType("copper"); }',
            )
            _write_text(
                java_root / "common/src/main/java/net/blay09/mods/waystones/block/ModBlocks.java",
                'public class ModBlocks { static void init(Balm b) { warpPlate = blocks.register("warp_plate", X::new).withDefaultItem(); } }',
            )
            _write_text(
                java_root / "common/src/main/java/net/blay09/mods/waystones/item/ModItems.java",
                'public class ModItems { static void init(Balm i) { blank = items.register("blank_scroll", X::new); } }',
            )

            h_mod = repo / "horizon-mods/waystones"
            for blk in ("andesite_waystone", "copper_sharestone", "portstone", "copper_portstone", "warp_plate"):
                _write_json(h_mod / f"data/waystones/horizon/block/{blk}.json", {"template": "minecraft:stone"})
            for itm in ("blank_scroll", "warp_stone", "copper_warp_stone"):
                _write_json(h_mod / f"data/waystones/horizon/item/{itm}.json", {"template": "minecraft:stick"})

            report = amp.build_report(repo, repo / ".local", ["waystones"])
            cats = report["mods"][0]["categories"]
            self.assertEqual(cats["registries.block"]["status"], "pass")
            self.assertEqual(cats["registries.item"]["status"], "pass")

    def test_singular_plural_and_astemir_extension_normalization(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            repo = Path(tmp)
            _seed_minimal_horizon_repo(repo)
            java_res = repo / ".local/alexsmobs-java/src/main/resources"
            _write_json(java_res / "data/alexsmobs/recipes/bear_fur.json", {})
            _write_json(java_res / "data/alexsmobs/loot_tables/entities/grizzly_bear.json", {})
            _write_json(java_res / "data/alexsmobs/advancements/root.json", {})
            _write_json(java_res / "data/alexsmobs/tags/blocks/bear_blocks.json", {})
            _write_json(java_res / "data/alexsmobs/forge/biome_modifier/spawn_bear.json", {})
            valid_astemir = {"texture_width": 64, "texture_height": 64, "bones": [{"name": "root"}]}
            _write_json(java_res / "assets/alexsmobs/models/entity/grizzly_bear.astemirmodel", valid_astemir)

            h_mod = repo / "horizon-mods/alexsmobs"
            _write_json(h_mod / "data/alexsmobs/recipe/bear_fur.json", {})
            _write_json(h_mod / "data/alexsmobs/loot_table/entities/grizzly_bear.json", {})
            _write_json(h_mod / "data/alexsmobs/advancement/root.json", {})
            _write_json(h_mod / "data/alexsmobs/tags/block/bear_blocks.json", {})
            _write_json(h_mod / "data/alexsmobs/neoforge/biome_modifier/spawn_bear.json", {})
            _write_json(h_mod / "assets/alexsmobs/models/entity/grizzly_bear.json", valid_astemir)

            # Also verify multi-root merging (`generated` + `main`) for artifacts
            art_gen = repo / ".local/artifacts-java/common/src/generated/resources"
            art_main = repo / ".local/artifacts-java/common/src/main/resources"
            _write_json(art_gen / "data/artifacts/recipe/eternal_steak.json", {})
            _write_json(art_main / "assets/artifacts/lang/en_us.json", {"item.artifacts.umbrella": "Umbrella"})
            _write_json(repo / "horizon-mods/artifacts/data/artifacts/recipe/eternal_steak.json", {})
            _write_json(repo / "horizon-mods/artifacts/assets/artifacts/lang/en_us.json", {"item.artifacts.umbrella": "Umbrella"})

            report = amp.build_report(repo, repo / ".local", ["alexsmobs", "artifacts"])
            am_cats = report["mods"][0]["categories"]
            for cat in ("recipes", "loot_tables", "advancements", "tags", "biome_modifiers", "models_blockstates"):
                self.assertEqual(am_cats[cat]["status"], "pass", msg=f"{cat} failed: {am_cats[cat]}")
            art_cats = report["mods"][1]["categories"]
            self.assertEqual(art_cats["recipes"]["status"], "pass")
            self.assertEqual(art_cats["localization_keys"]["status"], "pass")

    def test_hitbox_mismatch_and_hardcoded_ui_detection(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            repo = Path(tmp)
            _seed_minimal_horizon_repo(repo)
            _write_text(
                repo / ".local/alexsmobs-java/src/main/java/com/github/alexthe666/alexsmobs/entity/AMEntityRegistry.java",
                'DEF_REG.register("grizzly_bear", () -> EntityType.Builder.of(X::new, C).sized(1.6F, 1.8F));',
            )
            _write_text(
                repo / "crates/horizon-client/src/mobs/citadel.rs",
                'pub fn override_dimensions(id: &str) { match id { "alexsmobs:grizzly_bear" => (1.7, 1.9, 1.4), _ => (0.6, 1.8, 1.6) } }',
            )
            _write_text(
                repo / "crates/horizon-client/src/game/modding/builtin_carry_on.rs",
                'fn a() { let x = Text::literal(format!("📦 Đang bê: {}", b)); }\n'
                'fn b(msg: String) { let y = Text::literal(format!("§e{msg}")); let z = Text::literal(format!("§a✨ {msg}")); }\n',
            )

            report = amp.build_report(repo, repo / ".local", ["alexsmobs", "carry_on"])
            hb = report["mods"][0]["categories"]["hitboxes"]
            self.assertEqual(hb["status"], "fail")
            self.assertEqual(hb["mismatched"][0]["entity"], "grizzly_bear")
            self.assertEqual(hb["mismatched"][0]["java"], [1.6, 1.8])
            self.assertEqual(hb["mismatched"][0]["horizon"], [1.7, 1.9])

            ui = report["mods"][1]["categories"]["ui_hardcoded_strings"]
            self.assertEqual(ui["status"], "fail")
            self.assertEqual(len(ui["mismatched"]), 1)
            self.assertIn("Đang bê", ui["mismatched"][0])

    def test_report_only_vs_strict_exit_codes_and_json_output(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            repo = Path(tmp)
            _seed_minimal_horizon_repo(repo)
            _write_text(
                repo / ".local/artifacts-java/common/src/main/java/artifacts/registry/ModItems.java",
                'public class ModItems { public static final Holder<Item> A = register("umbrella", X::new); }',
            )
            json_out = repo / "out/report.json"

            # Gap exists (`umbrella` missing) -> --report-only exits 0 and writes JSON
            with patch.object(sys, "argv", [
                "audit_mods_parity.py",
                "--repo-root", str(repo),
                "--local-dir", str(repo / ".local"),
                "--mod", "artifacts",
                "--report-only",
                "--json", str(json_out),
            ]):
                rc_report = amp.main()
            self.assertEqual(rc_report, 0)
            self.assertTrue(json_out.is_file())
            parsed = json.loads(json_out.read_text(encoding="utf-8"))
            self.assertEqual(parsed["summary"]["mods_audited"], 1)
            self.assertEqual(
                parsed["mods"][0]["categories"]["registries.item"]["missing"],
                ["umbrella"],
            )

            # --strict exits 1 via real CLI subprocess using sys.executable
            proc_fail = subprocess.run(
                [
                    sys.executable,
                    str(REPO_ROOT / "tools/audit_mods_parity.py"),
                    "--repo-root", str(repo),
                    "--local-dir", str(repo / ".local"),
                    "--mod", "artifacts",
                    "--strict",
                ],
                capture_output=True,
                text=True,
                check=False,
            )
            self.assertEqual(proc_fail.returncode, 1)

            # Fix the missing item -> --strict exits 0
            _write_json(
                repo / "horizon-mods/artifacts/data/artifacts/horizon/item/umbrella.json",
                {"template": "minecraft:stick"},
            )
            rc_pass = amp.main(
                [
                    "--repo-root", str(repo),
                    "--local-dir", str(repo / ".local"),
                    "--mod", "artifacts",
                    "--strict",
                ]
            )
            self.assertEqual(rc_pass, 0)

    def test_java_register_ignores_string_concat_phantom_items(self) -> None:
        src = """
        public class AMItemRegistry {
            public static final DeferredRegister<Item> DEF_REG = DeferredRegister.create(ForgeRegistries.ITEMS, "alexsmobs");
            public static final RegistryObject<Item> GRIZZLY_FUR = DEF_REG.register("grizzly_fur", () -> new Item(new Item.Properties()));
            public static final RegistryObject<Item> BEAR_PAT = registerPatternItem("bear", "bear_tag");
            public static void initDynamic(int i, String name) {
                DEF_REG.register("dimensional_carver_shard_" + i, () -> new ItemInventoryOnly(new Item.Properties()));
                DEF_REG.register("banner_pattern_" + name, () -> new BannerPatternItem(tag, new Item.Properties()));
            }
        }
        """
        with tempfile.TemporaryDirectory() as tmp:
            java_root = Path(tmp)
            _write_text(
                java_root / "src/main/java/com/github/alexthe666/alexsmobs/item/AMItemRegistry.java",
                src,
            )
            facts = amp.ExtractedFacts()
            amp.extract_java_source_facts(amp.MOD_SPEC_MAP["alexsmobs"], java_root, facts)
            expected = {
                "grizzly_fur",
                "banner_pattern_bear",
                *(f"dimensional_carver_shard_{i}" for i in range(11)),
            }
            self.assertEqual(facts.registries["item"], expected)
            self.assertNotIn("banner_pattern_", facts.registries["item"])
            self.assertNotIn("dimensional_carver_shard_", facts.registries["item"])

    def test_ec_ad_register_totem_and_switch_wide_opcodes(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            class_root = Path(tmp) / "com/eternal_creations/archies_dino_mod"

            cb_blk = _ClassBuilder(
                "com/eternal_creations/archies_dino_mod/common/block/ADBlocks"
            )
            s_totem = cb_blk.add_string("lush_totem")
            reg_blk = cb_blk.add_methodref(
                "com/eternal_creations/archies_dino_mod/common/block/ADBlocks",
                "registerBlock",
                "(Ljava/lang/String;Ljava/util/function/Supplier;)Ljava/lang/Object;",
            )
            f_totem = cb_blk.add_fieldref(
                "com/eternal_creations/archies_dino_mod/common/block/ADBlocks",
                "LUSH_TOTEM",
                "Ljava/lang/Object;",
            )
            cb_blk.add_method(
                "<clinit>",
                "()V",
                b"\x13" + struct.pack(">H", s_totem)
                + b"\x01"
                + b"\xb8" + struct.pack(">H", reg_blk)
                + b"\xb3" + struct.pack(">H", f_totem)
                + b"\xb1",
            )
            (class_root / "common/block").mkdir(parents=True)
            (class_root / "common/block/ADBlocks.class").write_bytes(cb_blk.build())

            cb_itm = _ClassBuilder(
                "com/eternal_creations/archies_dino_mod/common/items/ADItems"
            )
            get_totem = cb_itm.add_fieldref(
                "com/eternal_creations/archies_dino_mod/common/block/ADBlocks",
                "LUSH_TOTEM",
                "Ljava/lang/Object;",
            )
            reg_totem = cb_itm.add_methodref(
                "com/eternal_creations/archies_dino_mod/common/items/ADItems",
                "registerTotem",
                "(Ljava/lang/Object;)Ljava/lang/Object;",
            )
            s_post = cb_itm.add_string("post_switch_wide")
            reg_itm = cb_itm.add_methodref(
                "com/eternal_creations/archies_dino_mod/platform/services/ICommonHelper",
                "registerItem",
                "(Ljava/lang/String;Ljava/util/function/Function;)Ljava/lang/Object;",
                interface=True,
            )
            code = bytearray()
            # pc=0: tableswitch (pad=3, default=0, low=1, high=2, 2 offsets)
            code.extend(b"\xaa\x00\x00\x00")
            code.extend(struct.pack(">iii", 0, 1, 2))
            code.extend(struct.pack(">ii", 0, 0))
            # pc=24: nop; pc=25: lookupswitch (pad=2, default=0, npairs=1, pair=(5,0))
            code.extend(b"\x00\xab\x00\x00")
            code.extend(struct.pack(">ii", 0, 1))
            code.extend(struct.pack(">ii", 5, 0))
            # wide aload 1 (4B) + wide iinc 1, 1 (6B)
            code.extend(b"\xc4\x19\x00\x01")
            code.extend(b"\xc4\x84\x00\x01\x00\x01")
            # ldc_w "post_switch_wide" + registerItem + getstatic LUSH_TOTEM + registerTotem + return
            code.extend(b"\x13" + struct.pack(">H", s_post) + b"\x01")
            code.extend(b"\xb9" + struct.pack(">H", reg_itm) + b"\x03\x00")
            code.extend(b"\xb2" + struct.pack(">H", get_totem))
            code.extend(b"\xb8" + struct.pack(">H", reg_totem))
            code.append(0xB1)
            cb_itm.add_method("<clinit>", "()V", bytes(code))
            (class_root / "common/items").mkdir(parents=True)
            (class_root / "common/items/ADItems.class").write_bytes(cb_itm.build())

            facts = amp.ExtractedFacts()
            amp.extract_classfile_facts(class_root, facts, use_javap=False)
            self.assertIn("lush_totem", facts.registries["block"])
            self.assertEqual(facts.registries["item"], {"lush_totem", "post_switch_wide"})

    def test_rust_lifetime_comment_stripping(self) -> None:
        rust_src = (
            "fn f1(a: &'static str, b: &'_ str) {\n"
            "    let _ = '\"';\n"
            "    let _ = '/';\n"
            "    let _raw = br#\"// not comment\"#;\n"
            "    // Text::literal(\"COMMENTED_OUT\")\n"
            "    // ParticleType::Smoke\n"
            "    /* outer /* inner // comment */ Text::literal(\"BLOCK_COMMENTED\") */\n"
            "}\n"
            "fn f2<'a>(c: &'a str) {\n"
            "    let _ = Text::literal(\"REAL_UI\");\n"
            "}\n"
        )
        stripped = amp.strip_rust_comments(rust_src)
        self.assertNotIn("COMMENTED_OUT", stripped)
        self.assertNotIn("BLOCK_COMMENTED", stripped)
        self.assertNotIn("ParticleType::Smoke", stripped)
        self.assertIn("REAL_UI", stripped)

        with tempfile.TemporaryDirectory() as tmp:
            repo = Path(tmp)
            _seed_minimal_horizon_repo(repo)
            rust_rel = "crates/horizon-client/src/game/modding/builtin_curios.rs"
            _write_text(repo / rust_rel, rust_src)
            hits = amp.scan_hardcoded_ui_strings(repo / rust_rel, rust_rel)
            self.assertEqual(len(hits), 1)
            self.assertIn("REAL_UI", hits[0])
            facts = amp.extract_horizon_facts(amp.MOD_SPEC_MAP["curios"], repo, {}, set())
            self.assertEqual(facts.particle_fallbacks, [])

    def test_ui_hardcoded_strings_u00a7_and_legacy_indirect_calls(self) -> None:
        rust_src = (
            "fn ui(atlas: &Atlas, msg: &str, title: &str, lv: u32, x: u32, enabled: bool) {\n"
            "    let _ok1 = Text::literal(format!(\"\\u{00a7}e{msg}\"));\n"
            "    let _ok2 = Text::literal(format!(\"§a{msg}\"));\n"
            "    let _ok3 = Text::legacy(format!(\"\\u{00a7}7{msg}\"));\n"
            "    let _ok4 = Text::literal(if enabled { \"\\u{00a7}cX\" } else { \"\\u{00a7}e*\" });\n"
            "    let _ok5 = lang::get(\"curios.name\");\n"
            "    let _ok6 = Text::literal(if \"Yoda Literal\" == title && \"Alpha\" != \"Beta\" { \"\" } else { title });\n"
            "    let dist_str = format!(\"{}km\", 12);\n"
            "    batch.text(atlas, &dist_str, 0.0, 0.0, 0, false);\n"
            "    let _bad1 = Text::legacy(\"§aGrizzly Bear is Following\");\n"
            "    let label = if title == \"curios.name\" { \"Curios (30 Slots)\" } else { title };\n"
            "    let _bad2 = Text::literal(label);\n"
            "    let line = format!(\"Lv.{lv}/10 XP:{}\", x);\n"
            "    batch.text(atlas, &line, 0.0, 0.0, 0, false);\n"
            "    draw_text(\"Direct HUD Label\");\n"
            "}\n"
        )
        with tempfile.TemporaryDirectory() as tmp:
            p = Path(tmp) / "builtin_test.rs"
            _write_text(p, rust_src)
            hits = amp.scan_hardcoded_ui_strings(p, "builtin_test.rs")
            joined = "\n".join(hits)
            self.assertEqual(len(hits), 4, msg=f"Unexpected hits:\n{joined}")
            self.assertIn("Grizzly Bear is Following", joined)
            self.assertIn("Curios (30 Slots)", joined)
            self.assertIn("Lv.{lv}/10 XP:{}", joined)
            self.assertIn("Direct HUD Label", joined)
            self.assertNotIn("00a7", joined)
            self.assertNotIn("km", joined)
            self.assertNotIn("Yoda Literal", joined)
            self.assertNotIn("Alpha", joined)
            self.assertNotIn("Beta", joined)

    def test_eval_float_sized_bounding_and_scientific_attributes(self) -> None:
        self.assertAlmostEqual(amp.eval_simple_float("14F / 16F") or 0.0, 0.875)
        self.assertEqual(amp.eval_simple_float("-0.0D"), 0.0)

        with tempfile.TemporaryDirectory() as tmp:
            java_root = Path(tmp)
            _write_text(
                java_root / "src/main/java/com/github/alexthe666/alexsmobs/entity/AMEntityRegistry.java",
                'DEF_REG.register("alpha", () -> Builder.of(X::new, C).sized(14F / 16F, 1.5e-1F));\n'
                'DEF_REG.register("no_sized", () -> Builder.of(Y::new, C));\n'
                'DEF_REG.register("after_no_sized", () -> Builder.of(Z::new, C).sized(0.9F, 1.1F));\n',
            )
            _write_text(
                java_root / "src/main/java/com/github/alexthe666/alexsmobs/entity/EntityTestMob.java",
                "public class EntityTestMob {\n"
                "    public static Builder createAttributes() {\n"
                "        return Mob.createMobAttributes()\n"
                "            .add(Attributes.MOVEMENT_SPEED, 1.5E-1D)\n"
                "            .add(Attributes.ATTACK_DAMAGE, -0.0D);\n"
                "    }\n"
                "}\n",
            )
            facts = amp.ExtractedFacts()
            amp.extract_java_source_facts(amp.MOD_SPEC_MAP["alexsmobs"], java_root, facts)
            self.assertEqual(facts.hitboxes["alpha"], (0.875, 0.15))
            self.assertNotIn("no_sized", facts.hitboxes)
            self.assertEqual(facts.hitboxes["after_no_sized"], (0.9, 1.1))
            self.assertAlmostEqual(facts.entity_attributes["test_mob"]["minecraft:movement_speed"], 0.15)
            self.assertEqual(facts.entity_attributes["test_mob"]["minecraft:attack_damage"], 0.0)

    def test_pack_mcmeta_valid_and_orphan_png_mcmeta(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            repo = Path(tmp)
            _seed_minimal_horizon_repo(repo)
            art = repo / "horizon-mods/artifacts"
            _write_json(art / "pack.mcmeta", {"pack": {"pack_format": 34, "description": "ok"}})
            (art / "assets/artifacts/textures/item").mkdir(parents=True, exist_ok=True)
            (art / "assets/artifacts/textures/item/a.png").write_bytes(b"PNG")
            _write_json(art / "assets/artifacts/textures/item/a.png.mcmeta", {"animation": {}})

            report_ok = amp.build_report(repo, repo / ".local", ["artifacts"], ["json_validity"])
            jv_ok = report_ok["mods"][0]["categories"]["json_validity"]
            self.assertEqual(jv_ok["status"], "pass", msg=str(jv_ok))

            _write_json(art / "assets/artifacts/textures/item/orphan.png.mcmeta", {"animation": {}})
            report_bad = amp.build_report(repo, repo / ".local", ["artifacts"], ["json_validity"])
            jv_bad = report_bad["mods"][0]["categories"]["json_validity"]
            self.assertEqual(jv_bad["status"], "fail")
            self.assertTrue(any("orphan.png.mcmeta" in e for e in jv_bad["mismatched"]))

    def test_astemir_model_1_binary_container_validation(self) -> None:
        def _pack_astemir(payload: bytes) -> bytes:
            name = b"main.png"
            tex = b"PNG!"
            return (
                b"ASTEMIR-MODEL-1"
                + struct.pack("<I", 1)
                + struct.pack("<I", len(name))
                + name
                + struct.pack("<I", len(tex))
                + tex
                + struct.pack("<I", len(payload))
                + payload
            )

        with tempfile.TemporaryDirectory() as tmp:
            repo = Path(tmp)
            _seed_minimal_horizon_repo(repo)
            valid_json = json.dumps(
                {"texture_width": 64, "texture_height": 64, "bones": [{"name": "root"}]}
            ).encode("utf-8")
            model_path = repo / "horizon-mods/alexsmobs/assets/alexsmobs/models/entity/dino.astemirmodel"
            model_path.parent.mkdir(parents=True, exist_ok=True)
            model_path.write_bytes(_pack_astemir(valid_json))

            rep_ok = amp.build_report(
                repo, repo / ".local", ["alexsmobs"], ["json_validity", "models_blockstates"]
            )
            cats_ok = rep_ok["mods"][0]["categories"]
            self.assertEqual(cats_ok["json_validity"]["status"], "pass", msg=str(cats_ok["json_validity"]))

            # Truncated / corrupt JSON payload fails json_validity
            model_path.write_bytes(_pack_astemir(b"{bad"))
            rep_bad = amp.build_report(repo, repo / ".local", ["alexsmobs"], ["json_validity"])
            self.assertEqual(rep_bad["mods"][0]["categories"]["json_validity"]["status"], "fail")

            # Empty {} model JSON also fails Astemir schema validation
            model_path.write_bytes(_pack_astemir(b"{}"))
            rep_empty = amp.build_report(repo, repo / ".local", ["alexsmobs"], ["json_validity"])
            self.assertEqual(rep_empty["mods"][0]["categories"]["json_validity"]["status"], "fail")

    def test_sounds_json_non_dict_and_missing_event_target(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            repo = Path(tmp)
            _seed_minimal_horizon_repo(repo)
            art = repo / "horizon-mods/artifacts/assets/artifacts"
            _write_json(art / "sounds.json", ["not_a_dict"])
            rep_list = amp.build_report(
                repo, repo / ".local", ["artifacts"], ["json_validity", "sounds_ogg"]
            )
            self.assertEqual(rep_list["mods"][0]["categories"]["json_validity"]["status"], "fail")

            (art / "sounds/item").mkdir(parents=True, exist_ok=True)
            (art / "sounds/item/ping.ogg").write_bytes(b"OggS")
            _write_json(
                art / "sounds.json",
                {
                    "real_ev": {"sounds": ["item/ping"]},
                    "good_alias": {"sounds": [{"type": "event", "name": "artifacts:real_ev"}]},
                    "bad_alias": {"sounds": [{"type": "event", "name": "artifacts:missing_ev"}]},
                },
            )
            rep_ev = amp.build_report(
                repo, repo / ".local", ["artifacts"], ["json_validity", "sounds_ogg"]
            )
            snd_cat = rep_ev["mods"][0]["categories"]["sounds_ogg"]
            self.assertEqual(snd_cat["status"], "fail")
            self.assertEqual(len(snd_cat["mismatched"]), 1)
            self.assertIn("missing_ev", snd_cat["mismatched"][0])

    def test_sounds_json_non_list_sounds_array_rejected_without_crash(self) -> None:
        for bad_sounds in (None, 123, "item/ping"):
            with self.subTest(bad_sounds=bad_sounds):
                with tempfile.TemporaryDirectory() as tmp:
                    repo = Path(tmp)
                    _seed_minimal_horizon_repo(repo)
                    art = repo / "horizon-mods/artifacts/assets/artifacts"
                    _write_json(art / "sounds.json", {"ev": {"sounds": bad_sounds}})

                    rep = amp.build_report(
                        repo, repo / ".local", ["artifacts"], ["json_validity", "sounds_ogg"]
                    )
                    cats = rep["mods"][0]["categories"]
                    jv = cats["json_validity"]
                    self.assertEqual(jv["status"], "fail")
                    self.assertTrue(
                        any("`sounds` must be a JSON array" in e for e in jv["mismatched"]),
                        msg=f"Expected array error in {jv}",
                    )
                    snd = cats["sounds_ogg"]
                    self.assertEqual(snd["mismatched"], [])
                    self.assertNotEqual(snd["status"], "fail")

                    # Non-strict mode (used for Java reference trees) must also skip safely
                    facts = amp.ExtractedFacts()
                    amp.extract_resource_tree(
                        [repo / "horizon-mods/artifacts"],
                        {"artifacts"},
                        set(),
                        facts,
                        validate_json_and_refs=False,
                    )
                    self.assertIn("artifacts:ev", facts.sound_events_json)
                    self.assertEqual(facts.json_errors, [])

    def test_sounds_json_invalid_elements_rejected_without_crash(self) -> None:
        cases: list[tuple[list[object], list[str]]] = [
            (
                [123, None, {}],
                [
                    "`sounds` element must be a string or object",
                    "`sounds` object element requires a non-empty string `name`",
                ],
            ),
            (
                [{"name": 123}],
                ["`sounds` object element requires a non-empty string `name`"],
            ),
            (
                [{"type": "event", "name": 123}],
                ["`sounds` object element requires a non-empty string `name`"],
            ),
            (
                [{"name": ["a"]}],
                ["`sounds` object element requires a non-empty string `name`"],
            ),
            (
                [""],
                ["`sounds` string element must be non-empty"],
            ),
            (
                [{"name": None}],
                ["`sounds` object element requires a non-empty string `name`"],
            ),
            (
                [{"name": "item/ping", "type": 123}],
                ["`sounds` object element `type` must be 'file' or 'event'"],
            ),
            (
                ["   "],
                ["invalid sound resource location `   `"],
            ),
            (
                ["ns:"],
                ["invalid sound resource location `ns:`"],
            ),
            (
                ["artifacts:"],
                ["invalid sound resource location `artifacts:`"],
            ),
            (
                [":name"],
                ["invalid sound resource location `:name`"],
            ),
            (
                ["artifacts:a:b"],
                ["invalid sound resource location `artifacts:a:b`"],
            ),
            (
                ["item/ping\n"],
                ["invalid sound resource location `item/ping\n`"],
            ),
            (
                [{"name": "   "}],
                ["invalid sound resource location `   `"],
            ),
            (
                [{"name": "artifacts:"}],
                ["invalid sound resource location `artifacts:`"],
            ),
            (
                [{"name": ":name"}],
                ["invalid sound resource location `:name`"],
            ),
            (
                [{"type": "event", "name": "artifacts:"}],
                ["invalid sound resource location `artifacts:`"],
            ),
            (
                [{"type": "event", "name": ":ev"}],
                ["invalid sound resource location `:ev`"],
            ),
        ]
        for bad_items, expected_substrings in cases:
            with self.subTest(bad_items=bad_items):
                with tempfile.TemporaryDirectory() as tmp:
                    repo = Path(tmp)
                    _seed_minimal_horizon_repo(repo)
                    art = repo / "horizon-mods/artifacts/assets/artifacts"
                    _write_json(art / "sounds.json", {"ev": {"sounds": bad_items}})

                    rep = amp.build_report(
                        repo, repo / ".local", ["artifacts"], ["json_validity", "sounds_ogg"]
                    )
                    cats = rep["mods"][0]["categories"]
                    jv = cats["json_validity"]
                    self.assertEqual(jv["status"], "fail", msg=f"Expected fail in {jv}")
                    for expected in expected_substrings:
                        self.assertTrue(
                            any(expected in e for e in jv["mismatched"]),
                            msg=f"Expected {expected!r} in {jv}",
                        )
                    snd = cats["sounds_ogg"]
                    self.assertEqual(snd["mismatched"], [])
                    self.assertNotEqual(snd["status"], "fail")

                    # Non-strict mode (used for Java reference trees) must remain crash-free
                    facts = amp.ExtractedFacts()
                    amp.extract_resource_tree(
                        [repo / "horizon-mods/artifacts"],
                        {"artifacts"},
                        set(),
                        facts,
                        validate_json_and_refs=False,
                    )
                    self.assertIn("artifacts:ev", facts.sound_events_json)
                    self.assertEqual(facts.json_errors, [])

    def test_localization_keys_skip_na_summary_accounting(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            repo = Path(tmp)
            _seed_minimal_horizon_repo(repo)
            _write_json(
                repo / "horizon-mods/waystones/assets/waystones/lang/en_us.json",
                {"k1": "A"},
            )
            _write_json(
                repo / "horizon-mods/waystones/assets/waystones/lang/vi_vn.json",
                {},
            )
            _write_json(
                repo / "horizon-mods/curios/assets/curios/lang/en_us.json",
                {"c1": "B"},
            )
            _write_json(
                repo / "horizon-mods/curios/assets/curios/lang/vi_vn.json",
                {},
            )
            report = amp.build_report(
                repo,
                repo / "nonexistent_local",
                ["waystones", "curios"],
                ["localization_keys"],
            )
            ws_loc = report["mods"][0]["categories"]["localization_keys"]
            cu_loc = report["mods"][1]["categories"]["localization_keys"]
            self.assertEqual(ws_loc["status"], "skip")
            self.assertEqual(cu_loc["status"], "na")
            self.assertEqual(ws_loc["mismatched"], [])
            self.assertEqual(cu_loc["mismatched"], [])
            self.assertEqual(ws_loc["vi_vn_missing_count"], 1)
            self.assertEqual(cu_loc["vi_vn_missing_count"], 1)
            self.assertEqual(report["summary"]["total_mismatched"], 0)

    def test_ec_ad_ai_goals_extracts_setup_ai_and_brain_mobs(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            class_root = Path(tmp) / "com/eternal_creations/archies_dino_mod"
            # 1. Goal-based mob using *AI.class#setupAI
            cb_th = _ClassBuilder(
                "com/eternal_creations/archies_dino_mod/common/entity/mob/therimoss/ai/TherimossAI"
            )
            goal_cls = cb_th.add_class(
                "com/eternal_creations/archies_dino_mod/common/entity/mob/therimoss/ai/GoalTherimossEatPile"
            )
            cb_th.add_method("setupAI", "()V", b"\xbb" + struct.pack(">H", goal_cls) + b"\xb1")
            (class_root / "common/entity/mob/therimoss/ai").mkdir(parents=True)
            (class_root / "common/entity/mob/therimoss/ai/TherimossAI.class").write_bytes(cb_th.build())

            # 2. Brain-based mob using *AI.class#initRoarActivity
            cb_sc = _ClassBuilder(
                "com/eternal_creations/archies_dino_mod/common/entity/mob/sculksaur/ai/SculksaurAI"
            )
            roar_cls = cb_sc.add_class(
                "com/eternal_creations/archies_dino_mod/common/entity/mob/sculksaur/ai/SculksaurRoar"
            )
            state_cls = cb_sc.add_class(
                "com/eternal_creations/archies_dino_mod/common/entity/mob/sculksaur/ai/SculksaurState"
            )
            cb_sc.add_method(
                "initRoarActivity",
                "()V",
                b"\xbb" + struct.pack(">H", roar_cls)
                + b"\xbb" + struct.pack(">H", state_cls)
                + b"\xb1",
            )
            (class_root / "common/entity/mob/sculksaur/ai").mkdir(parents=True)
            (class_root / "common/entity/mob/sculksaur/ai/SculksaurAI.class").write_bytes(cb_sc.build())

            facts = amp.ExtractedFacts()
            amp.extract_classfile_facts(class_root, facts, use_javap=False)
            self.assertIn("GoalTherimossEatPile", facts.ai_goals.get("therimoss", set()))
            self.assertIn("SculksaurRoar", facts.ai_goals.get("sculksaur", set()))
            self.assertNotIn("SculksaurState", facts.ai_goals.get("sculksaur", set()))


if __name__ == "__main__":
    unittest.main()
