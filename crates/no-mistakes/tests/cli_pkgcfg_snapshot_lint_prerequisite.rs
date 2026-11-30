use super::check_json_snapshot::{assert_saved_fixture_report, rules_path};

#[test]
fn vitest_lint_prerequisite_controls_the_var_fallback() {
    let root = rules_path("vitest-default-excludes", "lint-prerequisite", ".");
    let cases = ["before", "enforced", "unproven"]
        .map(|name| (name, root.clone(), root.join(format!("{name}.yml"))));
    let report = assert_saved_fixture_report("vitest_lint_prerequisite", &cases, &[], &[]);
    let before = report["before"]["report"]["rules"].as_array().unwrap();
    assert_eq!(before.len(), 1);
    assert_eq!(before[0]["rule"], "vitest-default-excludes");
    assert_eq!(before[0]["target"], "unanalyzable");
    assert_eq!(report["enforced"]["exitCode"], 0);
    let unproven = report["unproven"]["report"]["rules"].as_array().unwrap();
    assert_eq!(unproven.len(), 1);
    assert_eq!(unproven[0]["rule"], "lint-rule-enforcement");
    assert_eq!(
        unproven[0]["causes"][0]["callee"],
        "vitest-default-excludes"
    );
}
