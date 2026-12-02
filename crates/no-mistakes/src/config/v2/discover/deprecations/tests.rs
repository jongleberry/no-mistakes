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
