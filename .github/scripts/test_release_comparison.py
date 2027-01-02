import json
from pathlib import Path
from subprocess import CalledProcessError, CompletedProcess
import unittest
from unittest.mock import patch

from release_comparison import compare, measure, run

SAMPLE = json.loads(Path("fixtures/release-comparison/sample.json").read_text())


class Comparison(unittest.TestCase):
    def test_findings_and_files(self):
        check = compare("check", SAMPLE["check"], SAMPLE["times"])
        self.assertIn('- rules {"file": "old.ts", "rule": "unique-exports"}', check)
        self.assertIn('+ rules {"file": "new.ts", "rule": "unique-exports"}', check)
        plan = compare("plan", SAMPLE["plan"], SAMPLE["times"])
        self.assertEqual(plan, "- a.test.ts\n+ b.test.ts\nMedian 100 ms -> 120 ms (+20.0%)\n"
                         "Ranges 100..105 ms -> 120..125 ms\n"
                         "Paired delta median +20 ms, range +15..+25 ms")

    def test_grouped_advice_tracks_secondary_rules_once(self):
        reports = [{"rules": [], "advisories": [
            {"rule": "a", "affectedRules": ["a", other]}
        ]} for other in ("b", "c")]
        self.assertEqual(compare("check", reports, [[1], [1]]),
                         '- advisories {"affectedRules": ["a", "b"], "rule": "a"}\n'
                         '+ advisories {"affectedRules": ["a", "c"], "rule": "a"}')

    def test_reordering_and_duplicate_targets_do_not_change_selected_files(self):
        first, second = SAMPLE["plan"]
        files = first["selected_tests"] + second["selected_tests"]
        reports = [{"selected_tests": files}, {"selected_tests": files[::-1] + files}]
        self.assertEqual(compare("plan", reports, [[1], [1]]),
                         "No output changes or median shifts over 10%")

    def test_strict_threshold_in_both_directions(self):
        for value in (90, 110, 100):
            result = compare("check", SAMPLE["check"], [[100], [value]])
            self.assertNotIn("Median", result)
        self.assertIn("-11.0%", compare("check", SAMPLE["check"], [[100], [89]]))

    @patch("release_comparison.run")
    def test_runs_alternate(self, invoke):
        invoke.side_effect = [(report, 10) for report in SAMPLE["plan"]] * 6
        result = measure(("old", "new"), "graph-gates", "tests plan vitest")
        self.assertEqual(result, "- a.test.ts\n+ b.test.ts")
        self.assertEqual([call.args[0] for call in invoke.call_args_list], ["old", "new"] * 6)

    @patch("release_comparison.subprocess.run")
    def test_only_check_accepts_findings_exit(self, execute):
        execute.return_value = CompletedProcess([], 1, json.dumps(SAMPLE["check"][0]))
        self.assertEqual(run("cli", "core-analysis", "check")[0], SAMPLE["check"][0])
        with self.assertRaises(CalledProcessError):
            run("cli", "core-analysis", "tests plan vitest")
        advisory = {"rules": [], "advisories": SAMPLE["check"][0]["rules"]}
        execute.return_value = CompletedProcess([], 1, json.dumps(advisory))
        with self.assertRaisesRegex(ValueError, "without findings"):
            run("cli", "core-analysis", "check")
        execute.return_value = CompletedProcess([], 0, json.dumps(advisory))
        self.assertEqual(run("cli", "core-analysis", "check")[0], advisory)
        execute.return_value = CompletedProcess([], 1, "")
        with self.assertRaises(json.JSONDecodeError):
            run("cli", "core-analysis", "check")

    @patch("release_comparison.subprocess.run")
    def test_measured_reports_must_be_valid(self, execute):
        for command in ("check", "plan"):
            valid = CompletedProcess([], 0, json.dumps(SAMPLE[command][0]))
            execute.side_effect = [valid, valid] + [CompletedProcess([], 0, "{}")] * 10
            with self.assertRaises(ValueError):
                measure(("old", "new"), "core-analysis", command)

    @patch("release_comparison.subprocess.run")
    def test_blocking_incomplete_with_findings(self, execute):
        for consumer in ("rules", "dotnet-test-filter"):
            report = dict(SAMPLE["check"][0], incomplete=[{"consumer": consumer}])
            execute.return_value = CompletedProcess([], 1, json.dumps(report))
            if consumer == "rules":
                with self.assertRaisesRegex(ValueError, "Incomplete"):
                    run("cli", "core-analysis", "check")
            else:
                self.assertEqual(run("cli", "core-analysis", "check")[0], report)


if __name__ == "__main__":
    unittest.main()
