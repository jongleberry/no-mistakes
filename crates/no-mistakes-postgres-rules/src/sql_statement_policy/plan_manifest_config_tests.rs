use super::plan_manifest_tests::{compile_err, compile_options, MANIFEST};
use super::*;
use std::path::Path;

#[test]
fn manifests_compile_without_a_plan_directory_and_enable_the_check() {
    let policy = compile_options(&serde_yaml::from_str(MANIFEST).unwrap()).unwrap();
    assert!(checks(&policy).iter().any(|check| check == "plan-evidence"));
    let evidence = policy.plan_evidence.unwrap();
    assert!(evidence.has_manifests());
    assert!(!evidence.has_scenarios());
    let (findings, directory) =
        plan_evidence::collect(Path::new("."), &[], &evidence, |_| false).unwrap();
    assert!(findings.is_empty());
    assert!(directory.is_none());
}

#[test]
fn manifests_without_executors_name_the_option() {
    let error = compile_err(
        r#"
bannedStatements: []
planEvidence:
  shapes: [distinct]
  scenarioManifests:
    - file: ids.mts
      binding: EXPLAIN_SCENARIO_IDS
"#,
    );
    assert!(error.contains("scenarioManifests"), "{error}");
    assert!(error.contains("requires configured executors"), "{error}");
}

#[test]
fn omitted_directory_without_manifests_is_a_config_error() {
    let error = compile_err(
        r#"
bannedStatements: []
planEvidence:
  shapes: [distinct]
"#,
    );
    assert!(
        error.contains("directory is required unless scenarioManifests is set"),
        "{error}"
    );
}

#[test]
fn manifest_entries_reject_empty_absolute_and_duplicate_bindings() {
    for (yaml, needle) in [
        (
            r#"
executorNames: [query]
bannedStatements: []
planEvidence:
  shapes: [distinct]
  scenarioManifests: []
"#,
            "expected at least one manifest export",
        ),
        (
            r#"
executorNames: [query]
bannedStatements: []
planEvidence:
  shapes: [distinct]
  scenarioManifests:
    - file: /tmp/ids.mts
      binding: IDS
"#,
            "repository-relative file",
        ),
        (
            r#"
executorNames: [query]
bannedStatements: []
planEvidence:
  shapes: [distinct]
  scenarioManifests:
    - file: ids.mts
      binding: 1bad
"#,
            "invalid binding",
        ),
        (
            r#"
executorNames: [query]
bannedStatements: []
planEvidence:
  shapes: [distinct]
  scenarioManifests:
    - file: ./ids.mts
      binding: IDS
    - file: ids.mts
      binding: IDS
"#,
            "duplicate manifest export",
        ),
    ] {
        let error = compile_err(yaml);
        assert!(error.contains(needle), "{error}");
    }
}

#[test]
fn embedded_scenarios_still_require_a_directory() {
    let error = compile_err(
        r#"
executorNames: [query]
bannedStatements: []
planEvidence:
  shapes: [distinct]
  scenarioManifests:
    - file: ids.mts
      binding: IDS
  embeddedScenarios:
    - id: jobs
      sql: SELECT DISTINCT id FROM items
"#,
    );
    assert!(
        error.contains("directory is required when embeddedScenarios is set"),
        "{error}"
    );
}
