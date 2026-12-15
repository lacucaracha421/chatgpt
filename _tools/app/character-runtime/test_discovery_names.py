import unittest

import numpy as np

from discovery_names import combine, person_name
from haruka_suggestions import suggest


def hint(name):
    scores = {"copyright": {"reverse:1999": .99}, "character": {name: .98}}
    return suggest(scores, scores)


class DiscoveryNamesTests(unittest.TestCase):
    def test_keep_visual_group_attach_single_and_flag_distant_name_match(self):
        vectors = np.eye(3, dtype=np.float32)[[0, 0, 0, 1, 1, 2]]
        hints = [hint("willow")] * 3 + [hint("lucy")] * 3
        groups, details = combine(vectors, [[0, 1]], hints)
        self.assertEqual(groups, [[0, 1, 2], [3, 4, 5]])
        self.assertEqual(details[0]["extras"], [2])
        self.assertTrue(details[1]["named"])
        self.assertEqual(details[1]["review"], [5])

    def test_person_requires_support_and_respects_removed_names(self):
        row = dict(pixai={"copyright": {"reverse:1999": .99}, "character": {"lucy": .99}}, removed=[])
        crop = {"copyright": {"reverse:1999": .98}, "character": {"willow": .97}}
        self.assertEqual(person_name(row, crop, set()), "willow")
        self.assertIsNone(person_name(dict(row, removed=["willow"]), crop, set()))
        row["pixai"]["copyright"] = {"blue_archive": .99}
        self.assertIsNone(person_name(row, crop, set()))

    def test_conflicting_visual_group_does_not_absorb_other_images(self):
        vectors = np.eye(1, dtype=np.float32)[[0, 0, 0, 0]]
        hints = [hint("willow"), hint("lucy"), hint("willow"), hint("willow")]
        groups, details = combine(vectors, [[0, 1]], hints)
        self.assertEqual(groups, [[0, 1], [2, 3]])
        self.assertIsNone(details[0]["tag"])
