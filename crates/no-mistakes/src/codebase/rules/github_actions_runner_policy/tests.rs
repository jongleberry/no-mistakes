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

#[test]
fn matrix_include_matches_original_rows_and_adds_new_keys_without_shared_key() {
    let overwrite = yaml_job(
        r#"
strategy:
  matrix:
    os: [linux]
    include:
      - os: linux
        runner: fleet-old
      - os: linux
        runner: fleet-new
runs-on: ${{ matrix.runner }}
"#,
    );
    match resolve_runs_on(&overwrite, overwrite.get("runs-on").unwrap()) {
        RunsOn::Labels(labels) => assert_eq!(labels, BTreeSet::from(["fleet-new".to_string()])),
        _ => panic!("expected later include to overwrite added key on original combination"),
    }

    let add_only = yaml_job(
        r#"
strategy:
  matrix:
    os: [linux, windows]
    include:
      - runner: fleet-small
runs-on: ${{ matrix.runner }}
"#,
    );
    match resolve_runs_on(&add_only, add_only.get("runs-on").unwrap()) {
        RunsOn::Labels(labels) => {
            assert_eq!(labels, BTreeSet::from(["fleet-small".to_string()]));
        }
        _ => panic!("expected new-key-only include to apply to all original combinations"),
    }

    let no_merge_appended = yaml_job(
        r#"
strategy:
  matrix:
    os: [linux]
    include:
      - os: linux
        runner: fleet-linux
      - os: macos
        runner: fleet-old
      - os: macos
        runner: fleet-new
runs-on: ${{ matrix.runner }}
"#,
    );
    match resolve_runs_on(&no_merge_appended, no_merge_appended.get("runs-on").unwrap()) {
        RunsOn::Labels(labels) => assert_eq!(
            labels,
            BTreeSet::from([
                "fleet-linux".to_string(),
                "fleet-new".to_string(),
                "fleet-old".to_string(),
            ])
        ),
        _ => panic!("expected appended include rows to stay distinct"),
    }
}

#[test]
fn unresolved_jobs_respect_unanalyzable_policy_for_required_and_exact_label_jobs() {
    let root = crate::test_support::rule_fixture_root(RULE_ID).join("main");
    let files = vec![root.join(".github/workflows/ci.yml")];
    let sources = SourceStore::new(std::sync::Arc::new(
        crate::codebase::ts_source::FileInventory::from_paths(&files),
    ));
    for mode in ["advise", "ignore"] {
        let config: NoMistakesConfig = serde_yaml::from_str(&format!(
            r#"
rules:
  - rule: github-actions-runner-policy
    scope: repository
    options:
      unanalyzable: {mode}
      requiredJobs:
        "ci.yml:dynamic-runner": fleet-small
        dynamic-runner: fleet-small
      exactLabelJobs:
        fleet-small:
          - ci.yml:dynamic-runner
"#
        ))
        .unwrap();
        let diag =
            diagnostics_with_files_and_sources(&root, &config, &files, &sources, false).unwrap();
        assert!(
            diag.findings.iter().all(|f| !f.message.contains("was not found")
                && !f.message.contains("expects `ci.yml:dynamic-runner`")),
            "unexpected blocking summary finding under {mode}: {:?}",
            diag.findings
        );
        if mode == "advise" {
            assert!(
                diag.advisories
                    .iter()
                    .any(|a| a.target.as_deref() == Some("dynamic-runner")),
                "expected advisory for dynamic-runner job under advise"
            );
        } else {
            assert!(diag.advisories.is_empty());
        }
    }
}

#[test]
fn matrix_case_insensitive_property_and_array_precedence_over_unanalyzable() {
    let array_after_unresolved = yaml_job(
        r#"
strategy:
  matrix:
    runner:
      - "${{ inputs.runner }}"
      - [self-hosted, linux]
runs-on: ${{ matrix.runner }}
"#,
    );
    assert!(matches!(
        resolve_runs_on(
            &array_after_unresolved,
            array_after_unresolved.get("runs-on").unwrap()
        ),
        RunsOn::Array
    ));

    let case_prop = yaml_job(
        r#"
strategy:
  matrix:
    OS: [fleet-small]
runs-on: ${{ matrix.os }}
"#,
    );
    match resolve_runs_on(&case_prop, case_prop.get("runs-on").unwrap()) {
        RunsOn::Labels(labels) => {
            assert_eq!(labels, BTreeSet::from(["fleet-small".to_string()]));
        }
        _ => panic!("expected case-insensitive top-level matrix property match"),
    }
}

#[test]
fn restricted_and_exact_label_jobs_match_runner_identity_case_insensitively() {
    let compiled = compile(Options {
        allowed_labels: None,
        required_jobs: BTreeMap::new(),
        exact_label_jobs: BTreeMap::from([(
            "fleet-small".into(),
            vec!["ci.yml:build".into()],
        )]),
        restricted_labels: BTreeMap::from([(
            "fleet-small".into(),
            RestrictedLabelPolicy {
                disallow_services: true,
                disallowed_action_prefixes: vec!["docker://".into()],
            },
        )]),
        exclude_paths: Vec::new(),
    })
    .unwrap();

    let job = yaml_job(
        r#"
runs-on: FLEET-SMALL
services:
  db:
    image: postgres:16
steps:
  - uses: docker://alpine:3.20
"#,
    );
    let locs = WorkflowLocations::collect(
        "jobs:\n  build:\n    runs-on: FLEET-SMALL\n    services:\n      db:\n        image: postgres:16\n    steps:\n      - uses: docker://alpine:3.20\n",
    );
    let mut diag = AnalysisDiagnostics::default();
    policy::check_restricted_labels(
        ".github/workflows/ci.yml",
        "build",
        &job,
        &locs,
        &BTreeSet::from(["FLEET-SMALL".to_string()]),
        &compiled,
        &mut diag,
    );
    assert_eq!(diag.findings.len(), 2, "{:?}", diag.findings);

    let mut actual_by_label: BTreeMap<String, BTreeMap<WorkflowJob, usize>> = BTreeMap::new();
    actual_by_label
        .entry("FLEET-SMALL".to_ascii_lowercase())
        .or_default()
        .insert(
            WorkflowJob {
                workflow: "ci.yml".into(),
                job: "build".into(),
            },
            3,
        );
    let mut exact_diag = AnalysisDiagnostics::default();
    let empty_wf = BTreeSet::new();
    let empty_jobs = BTreeSet::new();
    summary::check_exact_label_jobs(
        &compiled,
        &actual_by_label,
        &BTreeMap::new(),
        &BTreeMap::new(),
        &UnresolvedContext {
            workflows: &empty_wf,
            excluded_workflows: &empty_wf,
            jobs: &empty_jobs,
        },
        &mut exact_diag,
    );
    assert!(exact_diag.findings.is_empty(), "{:?}", exact_diag.findings);

    let case_ex = yaml_job("strategy:\n  matrix:\n    OS: [fleet-small, fleet-large]\n    exclude: [{os: fleet-large}]\nruns-on: ${{ matrix.os }}\n");
    assert!(matches!(resolve_runs_on(&case_ex, case_ex.get("runs-on").unwrap()), RunsOn::Labels(l) if l == BTreeSet::from(["fleet-small".to_string()])));
    let dyn_in = yaml_job("strategy:\n  matrix:\n    os: [linux]\n    include: [{os: linux, runner: a}, {os: \"${{ inputs.os }}\", runner: b}]\nruns-on: ${{ matrix.runner }}\n");
    assert!(matches!(resolve_runs_on(&dyn_in, dyn_in.get("runs-on").unwrap()), RunsOn::Unanalyzable(_)));
    let dyn_ex = yaml_job("strategy:\n  matrix:\n    runner: [fleet-small, fleet-large]\n    exclude: [{runner: \"${{ inputs.skipRunner }}\"}]\nruns-on: ${{ matrix.runner }}\n");
    assert!(matches!(resolve_runs_on(&dyn_ex, dyn_ex.get("runs-on").unwrap()), RunsOn::Unanalyzable(_)));
    let dyn_base_ex = yaml_job("strategy:\n  matrix:\n    runner: [fleet-small, fleet-large]\n    gate: [\"${{ inputs.gate }}\"]\n    exclude: [{runner: fleet-large, gate: skip}]\nruns-on: ${{ matrix.runner }}\n");
    assert!(matches!(resolve_runs_on(&dyn_base_ex, dyn_base_ex.get("runs-on").unwrap()), RunsOn::Unanalyzable(_)));
    let dyn_base_in = yaml_job("strategy:\n  matrix:\n    gate: [\"${{ inputs.gate }}\"]\n    include: [{gate: skip, runner: fleet-small}]\nruns-on: ${{ matrix.runner }}\n");
    assert!(matches!(resolve_runs_on(&dyn_base_in, dyn_base_in.get("runs-on").unwrap()), RunsOn::Unanalyzable(_)));
    let arr_with_unrelated_dyn_in = yaml_job("strategy:\n  matrix:\n    runner: [[self-hosted, linux]]\n    include: [{note: \"${{ inputs.note }}\"}]\nruns-on: ${{ matrix.runner }}\n");
    assert!(matches!(resolve_runs_on(&arr_with_unrelated_dyn_in, arr_with_unrelated_dyn_in.get("runs-on").unwrap()), RunsOn::Array));
    let arr_with_other_axis_dyn_in = yaml_job("strategy:\n  matrix:\n    runner: [[self-hosted, linux]]\n    os: [linux]\n    include: [{os: \"${{ inputs.os }}\", note: example}]\nruns-on: ${{ matrix.runner }}\n");
    assert!(matches!(resolve_runs_on(&arr_with_other_axis_dyn_in, arr_with_other_axis_dyn_in.get("runs-on").unwrap()), RunsOn::Array));
    let absent_prop = yaml_job("strategy:\n  matrix:\n    include:\n      - size: small\n      - size: large\n        suffix: -gpu\n      - size: null-case\n        suffix: null\nruns-on: fleet-${{ matrix.size }}${{ matrix.suffix }}\n");
    assert!(matches!(resolve_runs_on(&absent_prop, absent_prop.get("runs-on").unwrap()), RunsOn::Labels(l) if l == BTreeSet::from(["fleet-small".into(), "fleet-large-gpu".into(), "fleet-null-case".into()])));
    let merge_obj = yaml_job("strategy:\n  matrix:\n    runner: [{ \"<<\": { suffix: small } }]\nruns-on: fleet-${{ matrix.runner.suffix }}\n");
    assert!(matches!(resolve_runs_on(&merge_obj, merge_obj.get("runs-on").unwrap()), RunsOn::Unanalyzable(_)));
    let float_num = yaml_job("strategy:\n  matrix:\n    n: [1.0, -0.0, 2.5]\nruns-on: fleet-${{ matrix.n }}\n");
    assert!(matches!(resolve_runs_on(&float_num, float_num.get("runs-on").unwrap()), RunsOn::Labels(l) if l == BTreeSet::from(["fleet-1".into(), "fleet-0".into(), "fleet-2.5".into()])));

    let map_lbl = yaml_job("strategy:\n  matrix:\n    runner: [[self-hosted, linux]]\nruns-on:\n  labels: ${{ matrix.runner }}\n");
    assert!(matches!(resolve_runs_on(&map_lbl, map_lbl.get("runs-on").unwrap()), RunsOn::Array));
    let nested_ci = yaml_job("strategy:\n  matrix:\n    cfg: [{ Runner: fleet-small }]\nruns-on: ${{ matrix.cfg.runner }}\n");
    assert!(matches!(resolve_runs_on(&nested_ci, nested_ci.get("runs-on").unwrap()), RunsOn::Labels(l) if l == BTreeSet::from(["fleet-small".into()])));
    assert!(validate_rule(&rule_def(serde_json::json!({ "requiredJobs": { ".github/workflows/ci.yml:build": "fleet-large", "ci.yml:build": "fleet-small" } }))).is_err());
    assert!(validate_rule(&rule_def(serde_json::json!({ "requiredJobs": { ".github/workflows/ci.yml:build": "fleet-small", "ci.yml:build": "fleet-small" } }))).is_ok());

    let excluded_opts = compile(Options {
        allowed_labels: None,
        required_jobs: BTreeMap::from([("excluded.yml:legacy".into(), "fleet-small".into()), ("legacy".into(), "fleet-small".into())]),
        exact_label_jobs: BTreeMap::from([("fleet-small".into(), vec!["excluded.yml:legacy".into()])]),
        restricted_labels: BTreeMap::new(),
        exclude_paths: vec![".github/workflows/excluded.yml".into()],
    }).unwrap();
    let mut excluded_diag = AnalysisDiagnostics::default();
    let excluded_set = BTreeSet::from(["excluded.yml".to_string()]);
    let unresolved = UnresolvedContext { workflows: &empty_wf, excluded_workflows: &excluded_set, jobs: &empty_jobs };
    summary::check_missing_required(&excluded_opts, &BTreeSet::new(), &BTreeMap::new(), &unresolved, &mut excluded_diag);
    summary::check_exact_label_jobs(&excluded_opts, &BTreeMap::new(), &BTreeMap::new(), &BTreeMap::new(), &unresolved, &mut excluded_diag);
    assert!(excluded_diag.findings.is_empty(), "{:?}", excluded_diag.findings);

    let root = crate::test_support::rule_fixture_root(RULE_ID).join("main");
    let ci = vec![root.join(".github/workflows/ci.yml")];
    let sources = SourceStore::new(std::sync::Arc::new(
        crate::codebase::ts_source::FileInventory::from_paths(&ci),
    ));
    let arr_cfg: NoMistakesConfig = serde_yaml::from_str(
        "rules:\n  - rule: github-actions-runner-policy\n    scope: repository\n    options:\n      requiredJobs:\n        array-runner: fleet-small\n",
    )
    .unwrap();
    let arr_diag = diagnostics_with_files_and_sources(&root, &arr_cfg, &ci, &sources, false).unwrap();
    assert!(arr_diag.findings.iter().all(|f| !f.message.contains("was not found")), "{:?}", arr_diag.findings);
}
