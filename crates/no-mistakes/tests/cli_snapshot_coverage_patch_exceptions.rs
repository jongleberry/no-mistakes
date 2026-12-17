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
