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
    assert_eq!(
        report["rust"]["report"]["rules"][0]["target"],
        "unanalyzable"
    );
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
    assert_eq!(rules.len(), 2);
    assert!(rules
        .iter()
        .all(|finding| finding["target"] == "unanalyzable"));
}
