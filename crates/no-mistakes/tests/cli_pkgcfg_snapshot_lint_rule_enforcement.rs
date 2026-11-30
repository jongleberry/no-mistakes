use super::check_json_snapshot::{assert_saved_fixture_report, rules_path};

#[test]
fn lint_rule_enforcement_check_json_snapshot() {
    let root = rules_path("lint-rule-enforcement", "fixture", ".");
    let cases = ["oxlint", "missing-extends", "eslint", "dynamic"]
        .map(|name| (name, root.clone(), root.join(format!("{name}.yml"))));
    let report = assert_saved_fixture_report("lint_rule_enforcement", &cases, &[], &[]);
    let files = |name: &str| {
        report[name]["report"]["rules"]
            .as_array()
            .unwrap()
            .iter()
            .map(|finding| finding["file"].as_str().unwrap())
            .collect::<Vec<_>>()
    };
    assert_eq!(
        files("oxlint"),
        [
            "src/file.js",
            "src/inline.js",
            "src/line.js",
            "src/next.js",
            "src/off.js",
            "src/warn.js"
        ]
    );
    assert_eq!(files("eslint"), ["src/off.js"]);
    assert_eq!(files("dynamic"), ["src/clean.js"]);
    assert_eq!(files("missing-extends"), ["src/clean.js"]);
}
