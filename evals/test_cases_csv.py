import pathlib
import sys
import unittest

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))

import cases_csv


def _run(fired, passed):
    return {
        "graders": [
            {"name": "skill-fired", "passed": fired},
            {"name": "finds-x", "passed": passed},
        ],
        "error": None,
    }


class CasesCsvTest(unittest.TestCase):
    def test_csv_matches_generated_cases(self):
        self.assertEqual(cases_csv.check(), [])

    def test_wilson_matches_reference_table(self):
        self.assertEqual(cases_csv.wilson(0, 3), (0, 56))
        self.assertEqual(cases_csv.wilson(2, 3), (21, 94))
        self.assertEqual(cases_csv.wilson(3, 3), (44, 100))

    def test_needed_uses_whole_numbers(self):
        self.assertEqual(cases_csv.needed(28, 25), 7)
        self.assertEqual(cases_csv.needed(60, 3), 2)
        self.assertEqual(cases_csv.needed(70, 3), 3)

    def test_result_counts_loading_and_ceiling(self):
        case = {
            "model": "claude-sonnet-5-5",
            "arms": {
                "with": [_run(True, True), _run(False, True), _run(True, False)],
                "without": [_run(False, True)] * 3,
            },
        }
        report = {"startedAt": "2026-12-17T00:00:00Z", "suite": {"judgeModel": "j"}}
        row = cases_csv.result(case, report, "abc", 60)
        self.assertEqual((row["with_passed"], row["loaded"], row["loaded_passed"]), (2, 2, 1))
        self.assertEqual((row["verdict"], row["ceiling"], row["gap"]), ("met", "yes", "-0.33"))

    def test_weighted_rate_weights_cases_not_attempts(self):
        mean, low, high = cases_csv.suite_rate([(1, 3), (3, 3)], [4, 1], draws=200)
        self.assertAlmostEqual(mean, 100 * (4 / 3 + 1) / 5)
        self.assertLess(low, mean)
        self.assertLess(mean, high)

    def test_model_override_is_the_agent_model(self):
        case = {"name": "c", "model": "sonnet", "arms": {"with": [], "without": []}}
        report = {"startedAt": "2026-12-17T00:00:00Z",
                  "suite": {"judgeModel": "j", "modelOverride": "haiku"}}
        self.assertEqual(cases_csv.result(case, report, "abc", 60)["agent_model"], "haiku")

    def test_screens_and_variants_are_refused(self):
        case = {"name": "rules-x", "dir": "evals/rules-x"}
        cases_csv._shipped_report("r", {"suite": {"ablation": "with-without", "root": "/r"}, "cases": [case]})
        with self.assertRaises(SystemExit):
            cases_csv._shipped_report("r", {"suite": {"ablation": "none", "root": "/r"}, "cases": [case]})
        variant = {"name": "rules-x", "dir": "evals-variants/rules-nudge/rules-x"}
        with self.assertRaises(SystemExit):
            cases_csv._shipped_report("r", {"suite": {"ablation": "with-without", "root": "/r"}, "cases": [variant]})

    def test_verdict_follows_the_current_target(self):
        row = {"with_passed": "2", "with_attempts": "3", "target": "60"}
        self.assertEqual(cases_csv._verdict(row), "met")
        self.assertEqual(cases_csv._verdict({**row, "target": "70"}), "missed")
        self.assertEqual(cases_csv._verdict({"target": "60"}), "")

    def test_rate_interval_contains_observed_rate(self):
        cases = [(3, 3)] * 55 + [(2, 3)] * 4 + [(1, 3)] * 2
        mean, low, high = cases_csv.suite_rate(cases, [1] * len(cases), draws=500)
        self.assertLessEqual(low, mean)
        self.assertLessEqual(mean, high)


if __name__ == "__main__":
    unittest.main()
