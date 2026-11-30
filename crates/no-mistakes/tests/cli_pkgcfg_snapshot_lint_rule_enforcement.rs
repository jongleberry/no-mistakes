use super::check_json_snapshot::{assert_saved_fixture_report, rules_path};

#[test]
fn lint_rule_enforcement_check_json_snapshot() {
    let root = rules_path("lint-rule-enforcement", "fixture", ".");
    let cases = [
        "oxlint",
        "missing-extends",
        "eslint",
        "dynamic",
        "catchall",
        "typescript",
        "nested",
        "parent-extends",
        "repeated",
    ]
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
            "src/bom.js",
            "src/file.js",
            "src/inline.js",
            "src/line.js",
            "src/next.js",
            "src/off.js",
            "src/oxlint-comma-hyphen.js",
            "src/oxlint-description.js",
            "src/oxlint-only.js",
            "src/oxlint-qualified.js",
            "src/oxlint-rule-list.js",
            "src/oxlint-whitespace.js",
            "src/warn.js"
        ]
    );
    assert_eq!(files("eslint"), ["src/bom.js", "src/off.js"]);
    assert_eq!(files("dynamic"), ["src/clean.js"]);
    assert_eq!(files("missing-extends"), ["src/clean.js"]);
    assert_eq!(files("catchall"), ["src/extension.ts"]);
    assert_eq!(files("typescript"), ["src/clean.js"]);
    assert_eq!(files("nested"), ["configs/src/nested.js", "src/nested.js"]);
    assert!(files("parent-extends").is_empty());
    assert_eq!(files("repeated"), ["src/off.js"]);
}
