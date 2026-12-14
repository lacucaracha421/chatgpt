import unittest

from haruka_suggestions import consensus, suggest


def tags(works, names=None):
    return {"copyright": works, "character": names or {}}


class SuggestionTests(unittest.TestCase):
    def test_currency_comparison_without_a_name_needs_stronger_work_evidence(self):
        pixai = tags({"genshin_impact": .77, "honkai:_star_rail": .43})
        self.assertIsNone(suggest(pixai, tags({"genshin_impact": .51}, {"minior": .37})))
        self.assertEqual(suggest(pixai, tags({"genshin_impact": .60}))["work"], "genshin_impact")

    def test_weak_work_needs_a_name_that_survives_group_voting(self):
        def example(name):
            return suggest(tags({"sky": .78}), tags({"sky": .56}, {name: .98}))
        first = example("yuna")
        self.assertEqual(consensus([first, first])["character"], "yuna")
        self.assertIsNone(consensus([first, example("sora")]))

    def test_qualified_name_can_resolve_a_close_work_but_not_a_pixai_conflict(self):
        candidate = tags({"sky": .96, "moon": .92}, {"yuna_(sky)": .99})
        self.assertEqual(suggest(tags({}), candidate)["character"], "yuna_(sky)")
        self.assertIsNone(suggest(tags({"moon": .8}), candidate))

    def test_multiple_people_can_share_a_work_without_a_unique_name(self):
        hint = suggest(tags({"sky": .7}), tags({"sky": .8}, {"yuna": .96, "sora": .94}))
        self.assertTrue(hint["agreement"])
        self.assertIsNone(hint["character"])

    def test_a_mixed_group_cannot_supply_a_name_or_override_a_conflicting_work(self):
        first = suggest(tags({}), tags({"sky": .99}, {"yuna": .97}))
        second = suggest(tags({}), tags({"sky": .99}, {"sora": .96}))
        other = suggest(tags({}), tags({"moon": .98}, {"luna": .98}))
        self.assertEqual(consensus([first, first, None])["character"], "yuna")
        self.assertIsNone(consensus([first, first, second])["character"])
        self.assertIsNone(consensus([first, first, other]))
