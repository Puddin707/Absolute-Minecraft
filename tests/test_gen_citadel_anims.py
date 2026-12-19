"""The Citadel anim generator keeps progress values on one scale.

Java's Citadel progress values are raw `0..5`; the generated Rust locals are
normalized `0..1`, so a Java `progress * 0.2` must collapse to the local itself
instead of being applied twice.
"""
import sys
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "tools" / "studio"))

import gen_citadel_anims as gen  # noqa: E402


class MulScaleTest(unittest.TestCase):
    def test_raw_progress_times_java_normalizer_collapses(self):
        raw = gen.SVal(expr="(fly_p * 5.0)")
        self.assertEqual(gen._mul(raw, gen.SVal(0.2)).rust(), "fly_p")
        self.assertEqual(gen._mul(gen.SVal(0.2), raw).rust(), "fly_p")

    def test_any_reciprocal_pair_collapses(self):
        raw = gen.SVal(expr="(sit_p * 10.0)")
        self.assertEqual(gen._mul(raw, gen.SVal(0.1)).rust(), "sit_p")

    def test_unrelated_product_stays(self):
        self.assertEqual(
            gen._mul(gen.SVal(expr="(fly_p * 5.0)"), gen.SVal(0.3)).rust(),
            "((fly_p * 5.0) * 0.3)",
        )


class SubSimplifyTest(unittest.TestCase):
    def test_a_minus_a_minus_b_is_b(self):
        age = gen.SVal(expr="s.age")
        tick_count = gen.SVal(expr="(s.age - s.partial)")
        self.assertEqual(gen._sub(age, tick_count).rust(), "s.partial")

    def test_other_subtractions_stay(self):
        self.assertEqual(
            gen._sub(gen.SVal(expr="s.age"), gen.SVal(expr="s.speed")).rust(),
            "(s.age - s.speed)",
        )


class ProgressScaleTest(unittest.TestCase):
    def test_the_java_range_comes_from_the_model_body(self):
        body = "progressRotationPrev(body, flyProgress, 0, 1, 0, 5.0F);"
        self.assertEqual(gen._progress_scale(body, "flyProgress"), 5.0)
        body = "float f = sitProgress * 0.2F;"
        self.assertEqual(gen._progress_scale(body, "sitProgress"), 5.0)
        self.assertEqual(gen._progress_scale("nothing here", "flyProgress"), 1.0)


if __name__ == "__main__":
    unittest.main()
