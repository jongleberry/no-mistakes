use super::check_json_snapshot::{assert_saved_fixture_report, rules_path};

#[test]
fn vitest_lint_prerequisite_controls_the_var_fallback() {
    let root = rules_path("vitest-default-excludes", "lint-prerequisite", ".");
    let cases = [
        "advisory",
        "before",
        "enforced",
        "enforced-mixed",
        "unproven",
        "factories",
        "missing-lint",
        "other-rule",
    ]
    .map(|name| (name, root.clone(), root.join(format!("{name}.yml"))));
    let root = rules_path(
        "vitest-default-excludes",
        "lint-prerequisite-suppressed",
        ".",
    );
    let cases = [
        cases.as_slice(),
        &[("suppressed", root.clone(), root.join("suppressed.yml"))],
    ]
    .concat();
    let report = assert_saved_fixture_report("vitest_lint_prerequisite", &cases, &[], &[]);
    let advisory = &report["advisory"]["report"];
    assert_eq!(advisory["advisories"][0]["rule"], "lint-rule-enforcement");
    assert_eq!(advisory["rules"][0]["rule"], "vitest-default-excludes");
    let before = report["before"]["report"]["rules"].as_array().unwrap();
    assert_eq!(before.len(), 1);
    assert_eq!(before[0]["rule"], "vitest-default-excludes");
    assert_eq!(before[0]["target"], "unanalyzable");
    assert_eq!(report["enforced"]["exitCode"], 0);
    let mixed = report["enforced-mixed"]["report"]["rules"]
        .as_array()
        .unwrap();
    assert_eq!(mixed.len(), 2);
    for (finding, line) in mixed.iter().zip([8, 9]) {
        assert_eq!(finding["line"], line);
        assert_eq!(finding["rule"], "vitest-default-excludes");
        assert_eq!(finding["target"], "unanalyzable");
    }
    let unproven = report["unproven"]["report"]["rules"].as_array().unwrap();
    assert_eq!(unproven.len(), 1);
    assert_eq!(unproven[0]["rule"], "lint-rule-enforcement");
    assert_eq!(
        unproven[0]["causes"][0]["callee"],
        "vitest-default-excludes"
    );
    let suppressed = report["suppressed"]["report"]["rules"].as_array().unwrap();
    assert_eq!(suppressed.len(), 1);
    assert_eq!(suppressed[0]["rule"], "vitest-default-excludes");
    assert_eq!(suppressed[0]["target"], "unanalyzable");
    let factories = report["factories"]["report"]["rules"].as_array().unwrap();
    assert_eq!(factories.len(), 5);
    assert_eq!(factories[0]["rule"], "lint-rule-enforcement");
    assert_eq!(factories[0]["causes"][0]["line"], 7);
    assert_eq!(factories[0]["causes"][1]["line"], 9);
    let mut fallback_lines: Vec<_> = factories[1..]
        .iter()
        .map(|finding| {
            assert_eq!(finding["rule"], "vitest-default-excludes");
            finding["line"].as_u64().unwrap()
        })
        .collect();
    fallback_lines.sort_unstable();
    assert_eq!(fallback_lines, [8, 11, 12, 13]);
    let other = report["other-rule"]["report"]["rules"].as_array().unwrap();
    assert_eq!(other.len(), 2);
    assert_eq!(other[0]["target"], "no-eval");
    assert!(other[0]["causes"].is_null());
    assert_eq!(other[1]["target"], "unanalyzable");
    let missing = report["missing-lint"]["report"]["rules"]
        .as_array()
        .unwrap();
    assert_eq!(missing.len(), 1);
    assert_eq!(missing[0]["rule"], "lint-rule-enforcement");
    assert_eq!(missing[0]["causes"][0]["callee"], "vitest-default-excludes");
}
