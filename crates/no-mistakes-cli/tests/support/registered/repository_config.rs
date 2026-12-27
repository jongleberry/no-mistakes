use std::path::Path;

#[test]
fn repository_rule_applications_exclude_fixture_trees() {
    // docs/configuration/suppressions.md: the disable audit unions every
    // repository rule's files, and options.include does not shrink that union.
    // This reads the repository config so a new rule without that exclude fails.
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let config =
        crate::config::v2::load_v2_config(&root, Some(&root.join(".no-mistakes.yml"))).unwrap();
    for rule in &config.rules {
        for glob in ["fixtures/**", "test-cases/**"] {
            assert!(
                rule.exclude.iter().any(|item| item == glob),
                "{} is missing {glob} in {:?}",
                rule.rule,
                rule.exclude
            );
        }
    }
}

#[test]
fn repository_config_discovery_accepts_the_checked_in_data_files() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    crate::config::v2::load_v2_config(&root, None).expect("the repository's own config must load");
}

#[test]
fn declared_config_rejects_invalid_rule_options() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/rules/options-audit/fixture/issue-4110");
    let config = root.join("invalid-options.yml");
    let error = crate::config::v2::declared_config(&root, Some(&config))
        .unwrap_err()
        .to_string();
    assert!(error.contains("bogusOption"), "{error}");
}

#[test]
fn repository_shorthand_locates_the_id_after_the_name() {
    let root =
        crate::test_support::rule_fixture_root("options-audit").join("issue-8750/repository");
    let path = root.join("historical.yml");
    let config = crate::config::v2::load_v2_config(&root, Some(&path)).unwrap();
    let sources = crate::codebase::rules::source_store_for_files(&[]);
    let line = crate::test_support::registered::first_rule_line(&root, &config, &sources);
    assert_eq!(line, 3);
}
