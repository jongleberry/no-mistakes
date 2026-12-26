use super::super::check_json_snapshot::{assert_saved_fixture_report, rules_path};
use super::committed_base;

#[test]
fn coverage_patch_aggregate_check_json_snapshot() {
    let base = rules_path("coverage-patch", "fixture", "aggregate/base");
    let patch = rules_path("coverage-patch", "fixture", "aggregate/patch");
    let repository = committed_base(&base);
    let root = repository.path();
    for file in ["small.ts", "large.ts", "excused.mts"] {
        std::fs::copy(patch.join(file), root.join(file)).unwrap();
    }
    let cases = [
        "default",
        "diff",
        "file",
        "fail",
        "overlap",
        "named",
        "invalid",
        "partial",
        "independent",
        "excused",
        "shadowed",
    ]
    .map(|case| (case, root.to_owned(), root.join(format!("{case}.yml"))));
    let results = assert_saved_fixture_report("coverage_patch_aggregate", &cases, &[], &[]);
    for case in ["default", "diff", "overlap", "excused", "shadowed"] {
        assert_eq!(results[case]["exitCode"], 0, "{case}");
    }
    for case in ["file", "fail", "independent"] {
        assert_eq!(results[case]["exitCode"], 1, "{case}");
        let findings = results[case]["report"]["rules"].as_array().unwrap();
        assert_eq!(findings.len(), 1);
        assert_eq!(findings[0]["file"], "small.ts");
        assert_eq!(findings[0]["uncoveredLines"], serde_json::json!([1]));
    }
    let message = results["fail"]["report"]["rules"][0]["message"]
        .as_str()
        .unwrap();
    for detail in ["entry 1", "4/5", "large.ts 4/4", "small.ts 0/1"] {
        assert!(message.contains(detail), "{message}");
    }
}

pub(super) fn assert_unused_exception_cases(results: &serde_json::Value) {
    assert_eq!(results["used-exception"]["exitCode"], 0);
    assert!(results["used-exception"]["report"]["advisories"]
        .as_array()
        .unwrap()
        .is_empty());
    let unused = results["unused-exception"]["report"]["advisories"]
        .as_array()
        .unwrap();
    assert_eq!(unused.len(), 1);
    assert_eq!(unused[0]["rule"], "unused-allow-entry");
    assert_eq!(unused[0]["target"], "src/main.ts#uncovered-lines");
    for case in ["redundant-exception", "redundant-exception-file"] {
        let redundant = results[case]["report"]["advisories"].as_array().unwrap();
        assert_eq!(redundant.len(), 1, "{case}");
        assert_eq!(redundant[0]["rule"], "unused-allow-entry");
        assert_eq!(redundant[0]["target"], "src/main.ts#uncovered-lines");
        assert_eq!(results[case]["exitCode"], 0, "{case}");
    }
    // Two overlapping exceptions: either one alone covers the pool shortfall,
    // so isolated probing would clear both. Greedy probing must report exactly
    // one, and removing that one leaves the diff passing.
    let overlap = results["overlapping-exceptions"]["report"]["advisories"]
        .as_array()
        .unwrap();
    assert_eq!(overlap.len(), 1, "overlapping-exceptions");
    assert_eq!(overlap[0]["rule"], "unused-allow-entry");
    assert_eq!(
        overlap[0]["target"], "src/overlap-a.ts#uncovered-lines",
        "overlapping-exceptions"
    );
    assert_eq!(results["overlapping-exceptions"]["exitCode"], 0);
    // A baseline-file allowance is never probed: the redundant inline
    // exception on the other file cannot hide behind it and must report.
    let hidden = results["baseline-hidden-exception"]["report"]["advisories"]
        .as_array()
        .unwrap();
    assert_eq!(hidden.len(), 1, "baseline-hidden-exception");
    assert_eq!(hidden[0]["rule"], "unused-allow-entry");
    assert_eq!(
        hidden[0]["target"], "src/overlap-b.ts#uncovered-lines",
        "baseline-hidden-exception"
    );
    assert_eq!(results["baseline-hidden-exception"]["exitCode"], 0);
    // A changed executable file missing from LCOV makes the whole diff pool
    // inconclusive: even the proven file's stale exception defers.
    assert!(
        results["unproven-diff"]["report"]["advisories"]
            .as_array()
            .unwrap()
            .iter()
            .all(|finding| finding["rule"] != "unused-allow-entry"),
        "unproven-diff"
    );
    // File aggregation stays file-local: the proven file's stale exception
    // still reports.
    let file_local = results["unproven-file"]["report"]["advisories"]
        .as_array()
        .unwrap();
    assert!(
        file_local
            .iter()
            .any(|finding| finding["rule"] == "unused-allow-entry"
                && finding["target"] == "src/covered.ts#uncovered-lines"),
        "unproven-file"
    );
    assert_eq!(results["partial-exception"]["exitCode"], 0);
    assert!(results["partial-exception"]["report"]["advisories"]
        .as_array()
        .unwrap()
        .is_empty());
    let stale = results["tight-baseline"]["report"]["advisories"]
        .as_array()
        .unwrap();
    assert_eq!(stale.len(), 1);
    assert_eq!(stale[0]["rule"], "unused-allow-entry");
}
