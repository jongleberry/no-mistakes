use super::deprecation_warnings;
use crate::config::source_locations::ConfigPath;
use crate::config::v2::schema::{ConfigProvenance, NoMistakesConfig, TestPlanProjectDependency};
use std::path::{Path, PathBuf};

#[test]
fn deprecation_warnings_normalize_dot_segments_in_config_paths() {
    let mut config = NoMistakesConfig::default();
    config.test_plan.vitest.deprecated_dependencies_key = true;
    config.test_plan.vitest.full_suite_triggers.projects.insert(
        "legacy".to_string(),
        TestPlanProjectDependency::Patterns(vec!["src/**".to_string()]),
    );
    let mut provenance = ConfigProvenance::default();
    let trigger_key = ConfigPath::default()
        .key("testPlan")
        .key("vitest")
        .key("fullSuiteTriggers")
        .key("projects")
        .key("legacy");
    provenance.insert(
        trigger_key,
        PathBuf::from("/repo/./.no-mistakes.yml"),
        ConfigPath::default(),
    );
    config.config_provenance = provenance;

    let warnings = deprecation_warnings(&config, Path::new("/repo/./.no-mistakes.yml"));
    assert_eq!(warnings.len(), 2, "{warnings:?}");
    for warning in &warnings {
        assert!(
            warning.starts_with("warning: /repo/.no-mistakes.yml: "),
            "expected normalized path without /./, got: {warning}"
        );
        assert!(!warning.contains("/./"), "unexpected /./ in: {warning}");
    }
}

#[test]
fn deprecation_warnings_collapse_non_symlink_parent_dir_lexically() {
    let mut config = NoMistakesConfig::default();
    config.test_plan.vitest.deprecated_dependencies_key = true;
    let warnings = deprecation_warnings(&config, Path::new("/nonexistent/sub/../.no-mistakes.yml"));
    assert_eq!(warnings.len(), 1, "{warnings:?}");
    assert!(
        warnings[0].starts_with("warning: /nonexistent/.no-mistakes.yml: "),
        "{warnings:?}"
    );
}

#[cfg(unix)]
#[test]
fn deprecation_warnings_do_not_collapse_parent_dir_across_symlink() {
    let fixture = crate::codebase::ts_resolver::normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../fixtures/config/deprecated-symlink-parent-dir"),
    );
    let mut config = NoMistakesConfig::default();
    config.test_plan.vitest.deprecated_dependencies_key = true;

    let through_link = fixture
        .join("link")
        .join("..")
        .join("real")
        .join(".no-mistakes.yml");
    let canonical = std::fs::canonicalize(&through_link).expect("fixture config should exist");
    let warnings = deprecation_warnings(&config, &through_link);
    assert_eq!(warnings.len(), 1, "{warnings:?}");
    assert!(
        warnings[0].starts_with(&format!("warning: {}: ", canonical.display())),
        "expected canonical path {} in warning, got: {}",
        canonical.display(),
        warnings[0]
    );

    let missing_through_link = fixture
        .join("link")
        .join(".")
        .join("..")
        .join("missing")
        .join(".no-mistakes.yml");
    let missing_warnings = deprecation_warnings(&config, &missing_through_link);
    assert_eq!(missing_warnings.len(), 1, "{missing_warnings:?}");
    let expected_uncollapsed = fixture
        .join("link")
        .join("..")
        .join("missing")
        .join(".no-mistakes.yml");
    assert!(
        missing_warnings[0].starts_with(&format!("warning: {}: ", expected_uncollapsed.display())),
        "expected un-collapsed path {} in warning, got: {}",
        expected_uncollapsed.display(),
        missing_warnings[0]
    );
}
