use super::{assert_saved_fixture_report, case};

#[test]
fn macro_module_subject() {
    let report = assert_saved_fixture_report(
        "macro_module_subject",
        &[case(
            "rust",
            "test-cases/rules/test-correspondence/issue-11173/rust",
            ".no-mistakes.yml",
        )],
        &[],
        &[],
    );

    let rules = report["rust"]["report"]["rules"].as_array().unwrap();
    assert_eq!(rules.len(), 6, "{report}");
    for rule in rules {
        let target = if rule["file"] == "tests/outside.rs" {
            "src/outside.rs"
        } else {
            "unanalyzable"
        };
        assert_eq!(rule["target"], target, "{rule}");
    }
}

#[test]
fn literal_load_subject() {
    let report = assert_saved_fixture_report(
        "literal_load_subject",
        &[case(
            "ruby",
            "test-cases/rules/test-correspondence/issue-11173/ruby",
            ".no-mistakes.yml",
        )],
        &[],
        &[],
    );
    let rules = report["ruby"]["report"]["rules"].as_array().unwrap();
    assert_eq!(rules.len(), 4, "{report}");
    assert!(rules
        .iter()
        .any(|rule| rule["file"] == "spec/lib/seed_spec.rb" && rule["target"] == "lib/seed.rb"));
    assert!(rules
        .iter()
        .any(|rule| rule["file"] == "spec/lib/sibling_spec.rb"));
    let external = rules
        .iter()
        .find(|rule| rule["file"] == "spec/lib/external_spec.rb")
        .unwrap();

    assert_eq!(
        external["message"],
        "spec/lib/external_spec.rb: test has no corresponding source in its expected location"
    );

    assert_eq!(
        rules
            .iter()
            .filter(|rule| rule["target"] == "unanalyzable")
            .count(),
        2
    );
}
