"""Synthetic regression cases for the optional illustration study tool."""
import unittest

import numpy as np

from illustration_accents import accents


class TestAccents(unittest.TestCase):
    def setUp(self):
        self.draft = np.full((80, 120, 3), 140, dtype=np.uint8)
        self.source = self.draft.copy()

    def test_long_features_have_one_constant_colour_each(self):
        self.source[14:18, 6:103] = [30, 20, 10]
        self.source[40:43, 15:97] = [255, 243, 210]
        commands = accents(self.source, self.draft)
        self.assertEqual(len(commands), 2)
        self.assertEqual({c["fill"] for c in commands}, {"#1E140A", "#FFF3D2"})
        for c in commands:
            self.assertEqual(c["type"], "path_shape")
            self.assertEqual(c["segments"][0]["type"], "move_to")
            self.assertEqual(c["segments"][-1]["type"], "close")
        self.assertEqual(accents(self.source, self.draft, 1), commands[:1])
        self.assertEqual(accents(self.source, self.source), [])

    def test_reject_dot_noise_and_closed_ring(self):
        self.source[4:7, 10:13] = 0
        self.source[28:61, 30:72] = 0
        self.source[31:58, 33:69] = 140
        self.assertEqual(accents(self.source, self.draft), [])

    def test_inputs_and_budget(self):
        with self.assertRaises(ValueError):
            accents(self.source[1:], self.draft)
        with self.assertRaises(ValueError):
            accents(self.source, self.draft, -1)
        self.assertEqual(accents(self.source, self.draft, 0), [])


if __name__ == "__main__":
    unittest.main()
