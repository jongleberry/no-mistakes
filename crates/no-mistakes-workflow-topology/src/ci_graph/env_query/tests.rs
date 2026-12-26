use super::*;
use serde_yaml::Value;

fn locations(yaml: &str, var: &str) -> Vec<CiEnvLocation> {
    let value: Value = serde_yaml::from_str(yaml).unwrap();
    collect_locations(&value, var)
}

#[test]
fn non_mapping_root_yields_nothing() {
    assert!(locations("- a\n- b\n", "X").is_empty());
}

#[test]
fn reference_requires_standalone_env_context() {
    let matches = |text| references(text, "FOO");
    assert!(matches("echo ${{ env.FOO }}"));
    assert!(matches("${{env.FOO}}"));
    // A property segment named `env` must not match.
    assert!(!matches("${{ github.event.inputs.env.FOO }}"));
    assert!(!matches("${{ env.OTHER }}"));
}

#[test]
fn reference_matches_index_syntax() {
    let matches = |text| references(text, "FOO");
    assert!(matches("${{ env['FOO'] }}"));
    assert!(matches("${{ env[\"FOO\"] }}"));
    assert!(!matches("${{ env['OTHER'] }}"));
}

#[test]
fn formatted_and_hyphenated_references_use_the_exact_variable() {
    let yaml = r#"
jobs:
  prepare:
    steps:
      - run: echo "${{ env.FRUIT }}"
  formatted:
    steps:
      - run: echo "${{ format('{0}', env.FRUIT) }}"
  salad:
    steps:
      - run: echo "${{ env.FRUIT-SALAD }}"
"#;
    let jobs = |var| {
        locations(yaml, var)
            .into_iter()
            .map(|location| location.job.unwrap())
            .collect::<Vec<_>>()
    };
    assert_eq!(jobs("FRUIT"), ["formatted", "prepare"]);
    assert_eq!(jobs("FRUIT-SALAD"), ["salad"]);
    assert!(!references("${{ 'env.FRUIT' }}", "FRUIT"));
    assert!(references("${{ '}}' }} ${{ env.FRUIT }}", "FRUIT"));
}

#[test]
fn null_job_body_is_skipped() {
    let found = locations("jobs:\n  empty:\n  real:\n    env:\n      X: y\n", "X");
    assert_eq!(found.len(), 1);
    assert_eq!(found[0].scope, EnvScope::Job);
}

#[test]
fn workflow_without_jobs_is_handled() {
    let found = locations("env:\n  X: y\n", "X");
    assert_eq!(found.len(), 1);
    assert_eq!(found[0].scope, EnvScope::Workflow);
}

#[test]
fn scalar_to_string_handles_bool_and_non_scalar() {
    assert_eq!(
        super::collect::scalar_to_string(&Value::Bool(true)).as_deref(),
        Some("true")
    );
    assert!(super::collect::scalar_to_string(&Value::Null).is_none());
}
