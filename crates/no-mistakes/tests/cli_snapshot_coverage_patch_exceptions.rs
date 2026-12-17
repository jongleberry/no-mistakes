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
