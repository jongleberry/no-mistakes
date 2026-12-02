use super::locations::WorkflowLocations;
use super::matrix::{resolve_runs_on, RunsOn};
use super::options::{compile, parse_workflow_job, validate_rule, Options, RestrictedLabelPolicy};
use super::*;
use crate::config::v2::schema::RuleDef;
use serde_yaml::{Mapping, Value};
use std::collections::{BTreeMap, BTreeSet};

fn rule_def(options: serde_json::Value) -> RuleDef {
    serde_json::from_value(serde_json::json!({
        "rule": RULE_ID,
        "scope": "repository",
        "options": options
    }))
    .unwrap()
}

fn yaml_job(yaml: &str) -> Mapping {
    serde_yaml::from_str::<Value>(yaml)
        .unwrap()
        .as_mapping()
        .unwrap()
        .clone()
}

#[test]
fn options_validation_accepts_valid_and_rejects_invalid_inputs() {
    assert!(validate_rule(&rule_def(serde_json::json!({}))).is_ok());
    assert!(validate_rule(&rule_def(serde_json::json!({
        "allowedLabels": ["fleet-small"],
        "requiredJobs": { ".github/workflows/ci.yml:build": "fleet-small", "deploy": "fleet-small" },
        "exactLabelJobs": { "fleet-small": [".github/workflows/ci.yml:build", "nightly.yml:eval"] },
        "restrictedLabels": { "fleet-small": { "disallowServices": true, "disallowedActionPrefixes": ["docker://"] } },
        "excludePaths": [".github/workflows/excluded.yml"]
    })))
    .is_ok());

    for invalid in [
        serde_json::json!({ "allowedLabels": [] }),
        serde_json::json!({ "allowedLabels": ["  "] }),
        serde_json::json!({ "requiredJobs": { " ": "fleet-small" } }),
        serde_json::json!({ "requiredJobs": { "ci.yml:": "fleet-small" } }),
        serde_json::json!({ "requiredJobs": { "build": " " } }),
        serde_json::json!({ "exactLabelJobs": { " ": ["ci.yml:build"] } }),
        serde_json::json!({ "exactLabelJobs": { "fleet-small": ["build"] } }),
        serde_json::json!({ "exactLabelJobs": { "fleet-small": ["sub/ci.yml:build"] } }),
        serde_json::json!({ "restrictedLabels": { " ": { "disallowServices": true } } }),
        serde_json::json!({ "restrictedLabels": { "fleet-small": { "disallowedActionPrefixes": [" "] } } }),
        serde_json::json!({ "excludePaths": ["[unclosed"] }),
        serde_json::json!({ "unknownField": true }),
    ] {
        assert!(validate_rule(&rule_def(invalid.clone())).is_err(), "{invalid}");
    }

    let parsed = parse_workflow_job(".github/workflows/ci.yml:test").unwrap();
    assert_eq!(parsed.workflow, "ci.yml");
    assert_eq!(parsed.job, "test");
    assert_eq!(parsed.display(), "ci.yml:test");
    assert_eq!(parsed.rel_path(), ".github/workflows/ci.yml");
    assert!(parse_workflow_job("./.github/workflows/ci.yml:test").is_some());
    assert!(parse_workflow_job("nested/ci.yml:test").is_none());
    assert!(parse_workflow_job(":test").is_none());
}

#[test]
fn matrix_resolution_handles_static_include_exclude_arrays_and_unanalyzable() {
    let job = yaml_job(
        r#"
strategy:
  matrix:
    include:
      - name: a
        runner: fleet-small
      - name: b
        runner: fleet-large
runs-on: ${{ matrix.runner }}
"#,
    );
    match resolve_runs_on(&job, job.get("runs-on").unwrap()) {
        RunsOn::Labels(labels) => {
            assert_eq!(
                labels,
                BTreeSet::from(["fleet-large".to_string(), "fleet-small".to_string()])
            );
        }
        _ => panic!("expected static matrix labels"),
    }

    let array_mapping = yaml_job(
        r#"
runs-on:
  group: default
  labels: [self-hosted, linux]
"#,
    );
    assert!(matches!(
        resolve_runs_on(&array_mapping, array_mapping.get("runs-on").unwrap()),
        RunsOn::Array
    ));

    let group_mapping = yaml_job(
        r#"
runs-on:
  group: default
  labels: fleet-small
"#,
    );
    assert!(matches!(
        resolve_runs_on(&group_mapping, group_mapping.get("runs-on").unwrap()),
        RunsOn::Unanalyzable(_)
    ));

    for bad_job in [
        "runs-on: 42\n",
        "runs-on: \"   \"\n",
        "runs-on: ${{ matrix.os\n",
        "runs-on: ${{ inputs.os }}\n",
        "runs-on: ${{ matrix.os }}\n",
        "strategy:\n  <<: *base\n  matrix:\n    os: [a]\nruns-on: ${{ matrix.os }}\n",
        "strategy:\n  matrix:\n    <<: *base\n    os: [a]\nruns-on: ${{ matrix.os }}\n",
        "strategy:\n  matrix:\n    os: ${{ fromJSON(inputs.os) }}\nruns-on: ${{ matrix.os }}\n",
        "strategy:\n  matrix:\n    os: [a]\n    exclude: bad\nruns-on: ${{ matrix.os }}\n",
        "strategy:\n  matrix:\n    os: [a]\n    exclude: [bad]\nruns-on: ${{ matrix.os }}\n",
        "strategy:\n  matrix:\n    os: [a]\n    include: bad\nruns-on: ${{ matrix.os }}\n",
        "strategy:\n  matrix:\n    os: [a]\n    include: [bad]\nruns-on: ${{ matrix.os }}\n",
        "strategy:\n  matrix:\n    os: [a]\n    exclude:\n      - os: a\nruns-on: ${{ matrix.os }}\n",
        "strategy:\n  matrix:\n    os: [a]\nruns-on: ${{ matrix.missing }}\n",
        "strategy:\n  matrix:\n    os: [{ nested: 1 }]\nruns-on: ${{ matrix.os }}\n",
        "strategy:\n  matrix:\n    os: [\"  \"]\nruns-on: ${{ matrix.os }}\n",
        "strategy:\n  matrix:\n    os: [\"${{ inputs.x }}\"]\nruns-on: ${{ matrix.os }}\n",
    ] {
        let yaml = bad_job.replace("*base", "{ a: 1 }");
        let parsed = yaml_job(&yaml);
        assert!(
            matches!(
                resolve_runs_on(&parsed, parsed.get("runs-on").unwrap()),
                RunsOn::Unanalyzable(_)
            ),
            "expected unanalyzable for:\n{yaml}"
        );
    }

    let numeric_matrix = yaml_job(
        r#"
strategy:
  matrix:
    v: [1, true]
runs-on: fleet-${{ matrix.v }}
"#,
    );
    match resolve_runs_on(&numeric_matrix, numeric_matrix.get("runs-on").unwrap()) {
        RunsOn::Labels(labels) => {
            assert_eq!(
                labels,
                BTreeSet::from(["fleet-1".to_string(), "fleet-true".to_string()])
            );
        }
        _ => panic!("expected scalar string conversion"),
    }

    let huge = yaml_job(&format!(
        "strategy:\n  matrix:\n    a: [{}]\n    b: [{}]\nruns-on: ${{{{ matrix.a }}}}-${{{{ matrix.b }}}}\n",
        (0..25).map(|i| i.to_string()).collect::<Vec<_>>().join(", "),
        (0..25).map(|i| i.to_string()).collect::<Vec<_>>().join(", "),
    ));
    assert!(matches!(
        resolve_runs_on(&huge, huge.get("runs-on").unwrap()),
        RunsOn::Unanalyzable(_)
    ));
}

#[test]
fn locations_and_scan_handle_malformed_and_edge_workflows() {
    let locs = WorkflowLocations::collect(":\n  - [");
    assert_eq!(locs.job_line("missing"), 1);
    assert_eq!(locs.runs_on_line("missing"), 1);
    assert_eq!(locs.services_line("missing"), 1);
    assert_eq!(locs.step_uses_line("missing", 0), 1);

    let root = crate::test_support::rule_fixture_root(RULE_ID).join("main");
    let config_path = crate::test_support::rule_fixture_root(RULE_ID)
        .parent()
        .unwrap()
        .join("configs/default.yml");
    let mut config: NoMistakesConfig =
        serde_yaml::from_str(&std::fs::read_to_string(config_path).unwrap()).unwrap();
    let findings = check(&root, &config).unwrap();
    assert!(!findings.is_empty());

    // Custom rule message override + empty exactLabelJobs + unqualified missing requiredJobs.
    config.rules[0].message = Some("custom runner message".into());
    let custom = check(&root, &config).unwrap();
    assert!(custom.iter().all(|f| f.message == "custom runner message"));

    let compiled = compile(Options {
        allowed_labels: None,
        required_jobs: BTreeMap::from([("ghost".into(), "fleet-small".into())]),
        exact_label_jobs: BTreeMap::from([("fleet-gpu".into(), Vec::new())]),
        restricted_labels: BTreeMap::from([(
            "fleet-small".into(),
            RestrictedLabelPolicy {
                disallow_services: false,
                disallowed_action_prefixes: Vec::new(),
            },
        )]),
        exclude_paths: Vec::new(),
    })
    .unwrap();
    assert!(compiled.allowed_labels.is_none());
}
