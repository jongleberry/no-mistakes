use super::super::validate_v2_config;
use crate::config::v2::schema::{NoMistakesConfig, TestPlanProjectDependency};
use std::path::Path;

#[test]
fn legacy_project_triggers_without_a_top_level_project_still_validate() {
    let mut config = NoMistakesConfig::default();
    let projects = &mut config.test_plan.dotnet.full_suite_triggers.projects;
    projects.insert("all".to_string(), TestPlanProjectDependency::All(true));
    projects.insert(
        "paths".to_string(),
        TestPlanProjectDependency::Patterns(vec!["Clients.sln".to_string()]),
    );
    validate_v2_config(&config, Path::new("config.yml")).unwrap();

    config.test_plan.dotnet.full_suite_triggers.projects.insert(
        "blank".to_string(),
        TestPlanProjectDependency::Patterns(vec![" ".to_string()]),
    );
    let error = validate_v2_config(&config, Path::new("config.yml"))
        .unwrap_err()
        .to_string();
    assert!(error.contains("must not be blank"), "{error}");
}
