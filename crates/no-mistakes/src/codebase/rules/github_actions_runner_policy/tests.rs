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

fn resolve(yaml: &str) -> RunsOn {
    let job = yaml_job(yaml);
    resolve_runs_on(&job, job.get("runs-on").unwrap())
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

    assert!(matches!(resolve("runs-on:\n  group: default\n  labels: [self-hosted, linux]\n"), RunsOn::Array));
    assert!(matches!(resolve("runs-on:\n  group: default\n  labels: fleet-small\n"), RunsOn::Unanalyzable(_)));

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
        "strategy:\n  matrix:\n    os: [a]\nruns-on: ${{ matrix.missing }}\n",
        "strategy:\n  matrix:\n    os: [{ nested: 1 }]\nruns-on: ${{ matrix.os }}\n",
        "strategy:\n  matrix:\n    os: [\"  \"]\nruns-on: ${{ matrix.os }}\n",
        "strategy:\n  matrix:\n    os: [\"${{ inputs.x }}\"]\nruns-on: ${{ matrix.os }}\n",
    ] {
        let yaml = bad_job.replace("*base", "{ a: 1 }");
        assert!(matches!(resolve(&yaml), RunsOn::Unanalyzable(_)), "expected unanalyzable for:\n{yaml}");
    }

    assert!(matches!(
        resolve("strategy:\n  matrix:\n    v: [1, true]\nruns-on: fleet-${{ matrix.v }}\n"),
        RunsOn::Labels(l) if l == BTreeSet::from(["fleet-1".into(), "fleet-true".into()])
    ));

    let nums = (0..25).map(|i| i.to_string()).collect::<Vec<_>>().join(", ");
    assert!(matches!(
        resolve(&format!("strategy:\n  matrix:\n    a: [{nums}]\n    b: [{nums}]\nruns-on: ${{{{ matrix.a }}}}-${{{{ matrix.b }}}}\n")),
        RunsOn::Unanalyzable(_)
    ));
}

#[test]
fn locations_and_scan_handle_malformed_and_edge_workflows() {
    let locs = WorkflowLocations::collect(":\n  - [");
    assert_eq!(locs.job_line("missing"), 1);
    assert_eq!(locs.runs_on_line("missing"), 1);
    assert_eq!(locs.services_line("missing"), 1);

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
    assert_eq!(custom.len(), findings.len());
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
        "ci.yml:absent-required": fleet-small
      exactLabelJobs:
        fleet-small:
          - ci.yml:dynamic-runner
          - ci.yml:extra-gpu
"#
        ))
        .unwrap();
        let diag =
            diagnostics_with_files_and_sources(&root, &config, &files, &sources, false).unwrap();
        assert!(
            diag.findings.iter().all(|f| !(f.target.as_deref() == Some("dynamic-runner")
                && (f.message.contains("was not found") || f.message.contains("expects")))),
            "unexpected blocking summary finding under {mode}: {:?}",
            diag.findings
        );
        assert!(diag.findings.iter().any(|f| {
            f.target.as_deref() == Some("absent-required") && f.message.contains("was not found")
        }));
        assert!(diag.findings.iter().any(|f| {
            f.target.as_deref() == Some("extra-gpu") && f.message.contains("exactLabelJobs expects")
        }));
        if mode == "advise" {
            assert!(
                diag.advisories
                    .iter()
                    .any(|a| a.target.as_deref() == Some("dynamic-runner")),
                "expected advisory for dynamic-runner job under advise"
            );
        } else {
            assert!(diag.advisories.is_empty());
            assert!(diag.findings.iter().all(|f| f.target.as_deref() != Some("dynamic-runner")));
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
fn restricted_labels_and_matrix_runner_resolution_preserve_case_semantics() {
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

    let source = "jobs:\n  build:\n    runs-on: FLEET-SMALL\n    services:\n      db:\n        image: postgres:16\n    steps:\n      - uses: docker://alpine:3.20\n";
    let doc = crate::codebase::yaml_document::Document::parse_with_scalars(source).unwrap();
    let locs = WorkflowLocations::from_document(&doc);
    let job = doc.field(doc.field(doc.roots()[0], "jobs").unwrap(), "build").unwrap();
    let mut diag = AnalysisDiagnostics::default();
    let rctx = policy::RestrictedJobCtx {
        rel: ".github/workflows/ci.yml",
        job_id: "build",
        doc: &doc,
        job,
        locations: &locs,
        unanalyzable: crate::config::v2::Unanalyzable::Report,
    };
    policy::check_restricted_labels(&rctx, &BTreeSet::from(["FLEET-SMALL".to_string()]), &compiled, &mut diag);
    assert_eq!(diag.findings.len(), 2, "{:?}", diag.findings);
    let merge_step = crate::codebase::yaml_document::Document::parse_with_scalars("runs-on: fleet-small\nsteps:\n  - \"<<\": { uses: third-party/action@v1 }\n  - \"<<\": { env: { A: '1' } }\n    uses: docker://alpine:3.20\n").unwrap();
    let mut step_diag = AnalysisDiagnostics::default();
    let mctx = policy::RestrictedJobCtx { doc: &merge_step, job: merge_step.roots()[0], ..rctx };
    policy::check_restricted_labels(&mctx, &BTreeSet::from(["fleet-small".to_string()]), &compiled, &mut step_diag);
    assert_eq!(step_diag.findings.len(), 2, "{:?}", step_diag.findings);
    let mut ign_diag = AnalysisDiagnostics::default();
    let ictx = policy::RestrictedJobCtx { unanalyzable: crate::config::v2::Unanalyzable::Ignore, ..mctx };
    policy::check_restricted_labels(&ictx, &BTreeSet::from(["fleet-small".to_string()]), &compiled, &mut ign_diag);
    assert_eq!(ign_diag.findings.len(), 1, "{:?}", ign_diag.findings);

    assert!(matches!(resolve("strategy:\n  matrix:\n    OS: [fleet-small, fleet-large]\n    exclude: [{os: fleet-large}]\nruns-on: ${{ matrix.os }}\n"), RunsOn::Labels(l) if l == BTreeSet::from(["fleet-small".into()])));
    for unanalyzable in [
        "strategy:\n  matrix:\n    runner: [fleet-small, fleet-large]\n    exclude: [{runner: \"${{ inputs.skipRunner }}\"}]\nruns-on: ${{ matrix.runner }}\n",
        "strategy:\n  matrix:\n    runner: [{ \"<<\": { suffix: small } }]\nruns-on: fleet-${{ matrix.runner.suffix }}\n",
        "strategy:\n  matrix:\n    runner: [\"${{ fromJSON('{\\\"suffix\\\":\\\"-gpu\\\"}') }}\"]\nruns-on: fleet${{ matrix.runner.suffix }}\n",
        "strategy:\n  matrix:\n    include: [{ \"<<\": { suffix: -gpu } }]\nruns-on: fleet${{ matrix.suffix }}\n",
        "strategy:\n  matrix:\n    runner: [fleet-small, fleet-large]\n    exclude: [{ \"<<\": { runner: fleet-large } }]\nruns-on: ${{ matrix.runner }}\n",
        "strategy:\n  matrix:\n    n: [1000000000000000.0]\nruns-on: fleet-${{ matrix.n }}\n",
        "strategy:\n  matrix:\n    n: [1000000000000000]\nruns-on: fleet-${{ matrix.n }}\n",
        "strategy:\n  matrix:\n    n: [0.0000001]\nruns-on: fleet-${{ matrix.n }}\n",
        "strategy:\n  matrix:\n    n: [1.2345678901234567]\nruns-on: fleet-${{ matrix.n }}\n",
    ] {
        assert!(matches!(resolve(unanalyzable), RunsOn::Unanalyzable(_)), "{unanalyzable}");
    }
    assert!(matches!(resolve("strategy:\n  matrix:\n    runner: [fleet-small, fleet-large]\n    gate: [\"${{ inputs.gate }}\"]\n    exclude: [{runner: fleet-large, gate: skip}]\nruns-on: ${{ matrix.runner }}\n"), RunsOn::Partial { labels, reason } if labels == BTreeSet::from(["fleet-small".to_owned()]) && reason.contains("exclude")));
    for (source, label) in [
        ("strategy:\n  matrix:\n    os: [linux]\n    include: [{os: linux, runner: a}, {os: \"${{ inputs.os }}\", runner: b}]\nruns-on: ${{ matrix.runner }}\n", "b"),
        ("strategy:\n  matrix:\n    gate: [\"${{ inputs.gate }}\"]\n    include: [{gate: skip, runner: fleet-small}]\nruns-on: ${{ matrix.runner }}\n", "fleet-small"),
    ] {
        assert!(matches!(resolve(source), RunsOn::Partial { labels, reason }
            if labels == BTreeSet::from([label.to_owned()]) && reason.contains("include")));
    }
    for array_yaml in [
        "strategy:\n  matrix:\n    runner: [[self-hosted, linux]]\n    include: [{note: \"${{ inputs.note }}\"}]\nruns-on: ${{ matrix.runner }}\n",
        "strategy:\n  matrix:\n    runner: [[self-hosted, linux]]\n    os: [linux]\n    include: [{os: \"${{ inputs.os }}\", note: example}]\nruns-on: ${{ matrix.runner }}\n",
        "strategy:\n  matrix:\n    runner: [[self-hosted, linux]]\nruns-on:\n  labels: ${{ matrix.runner }}\n",
    ] {
        assert!(matches!(resolve(array_yaml), RunsOn::Array), "{array_yaml}");
    }
    assert!(matches!(resolve("strategy:\n  matrix:\n    include:\n      - size: small\n      - size: large\n        suffix: -gpu\n      - size: null-case\n        suffix: null\nruns-on: fleet-${{ matrix.size }}${{ matrix.suffix }}\n"), RunsOn::Labels(l) if l == BTreeSet::from(["fleet-small".into(), "fleet-large-gpu".into(), "fleet-null-case".into()])));
    assert!(matches!(resolve("strategy:\n  matrix:\n    n: [1.0, -0.0, 2.5]\nruns-on: fleet-${{ matrix.n }}\n"), RunsOn::Labels(l) if l == BTreeSet::from(["fleet-1".into(), "fleet-0".into(), "fleet-2.5".into()])));
    assert!(matches!(resolve("strategy:\n  matrix:\n    cfg: [{ Runner: fleet-small }]\nruns-on: ${{ MATRIX.cfg.runner }}\n"), RunsOn::Labels(l) if l == BTreeSet::from(["fleet-small".into()])));
    assert!(matches!(resolve("strategy:\n  matrix:\n    runner: [fleet-small, fleet-large]\n    gate: [1]\n    exclude: [{runner: fleet-large, gate: 1.0}]\nruns-on: ${{ matrix.runner }}\n"), RunsOn::Labels(l) if l == BTreeSet::from(["fleet-small".into()])));
    assert!(matches!(resolve("strategy:\n  matrix:\n    gate: [1]\n    include: [{gate: 1.0, runner: fleet-small}]\nruns-on: ${{ matrix.runner }}\n"), RunsOn::Labels(l) if l == BTreeSet::from(["fleet-small".into()])));
    assert!(matches!(resolve("strategy:\n  matrix:\n    runner: [fleet-small, fleet-large]\n    gate: [1]\n    exclude: [{runner: fleet-large, gate: \"1\"}]\nruns-on: ${{ matrix.runner }}\n"), RunsOn::Labels(l) if l == BTreeSet::from(["fleet-large".into(), "fleet-small".into()])));
    for conflict in [
        serde_json::json!({ "requiredJobs": { ".github/workflows/ci.yml:build": "fleet-large", "ci.yml:build": "fleet-small" } }),
        serde_json::json!({ "exactLabelJobs": { " fleet-small": ["ci.yml:build"], "fleet-small": [] } }),
        serde_json::json!({ "exactLabelJobs": { "FLEET-SMALL": ["ci.yml:build"], "fleet-small": ["ci.yml:build"] } }),
        serde_json::json!({ "restrictedLabels": { " fleet-small": { "disallowServices": true }, "fleet-small": {} } }),
        serde_json::json!({ "restrictedLabels": { "FLEET-SMALL": { "disallowServices": true }, "fleet-small": {} } }),
    ] {
        assert!(validate_rule(&rule_def(conflict.clone())).is_err(), "{conflict}");
    }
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
    let empty_wf = BTreeSet::new();
    let empty_jobs = BTreeSet::new();
    let unresolved = UnresolvedContext::new(&empty_wf, &excluded_set, &empty_jobs);
    summary::check_missing_required(&excluded_opts, &BTreeSet::new(), &BTreeMap::new(), &unresolved, &mut excluded_diag);
    summary::check_exact_label_jobs(&excluded_opts, &BTreeMap::new(), &BTreeMap::new(), &BTreeMap::new(), &BTreeMap::new(), &unresolved, &mut excluded_diag);
    assert!(excluded_diag.findings.is_empty(), "{:?}", excluded_diag.findings);

    let root = crate::test_support::rule_fixture_root(RULE_ID).join("main");
    let ci = vec![root.join(".github/workflows/ci.yml")];
    let sources = SourceStore::new(std::sync::Arc::new(crate::codebase::ts_source::FileInventory::from_paths(&ci)));
    let arr_cfg: NoMistakesConfig = serde_yaml::from_str("rules:\n  - rule: github-actions-runner-policy\n    scope: repository\n    options:\n      requiredJobs:\n        array-runner: fleet-small\n").unwrap();
    let arr_diag = diagnostics_with_files_and_sources(&root, &arr_cfg, &ci, &sources, false).unwrap();
    assert!(
        arr_diag.findings.iter().any(|f| {
            f.target.as_deref() == Some("array-runner") && f.line == 21
        }),
        "expected a finding on the array declaration: {:?}",
        arr_diag.findings
    );
    assert!(arr_diag.findings.iter().all(|f| !f.message.contains("was not found")), "{:?}", arr_diag.findings);

    let rm_root = crate::test_support::rule_fixture_root(RULE_ID).join("root-merge");
    let rm_ci = vec![rm_root.join(".github/workflows/ci.yml")];
    let rm_src = SourceStore::new(std::sync::Arc::new(crate::codebase::ts_source::FileInventory::from_paths(&rm_ci)));
    let rm_rep: NoMistakesConfig = serde_yaml::from_str("rules:\n  - rule: github-actions-runner-policy\n    scope: repository\n    options:\n      unanalyzable: report\n      requiredJobs:\n        ci.yml:build: fleet-small\n").unwrap();
    let rm_rep_diag = diagnostics_with_files_and_sources(&rm_root, &rm_rep, &rm_ci, &rm_src, false).unwrap();
    assert_eq!(rm_rep_diag.findings.len(), 1, "{:?}", rm_rep_diag.findings);
    assert!(rm_rep_diag.findings[0].message.contains("YAML merge key"), "{:?}", rm_rep_diag.findings);
    let rm_ign: NoMistakesConfig = serde_yaml::from_str("rules:\n  - rule: github-actions-runner-policy\n    scope: repository\n    options:\n      unanalyzable: ignore\n      requiredJobs:\n        ci.yml:build: fleet-small\n").unwrap();
    let rm_ign_diag = diagnostics_with_files_and_sources(&rm_root, &rm_ign, &rm_ci, &rm_src, false).unwrap();
    assert!(rm_ign_diag.findings.is_empty(), "{:?}", rm_ign_diag.findings);
}

#[test]
fn scalar_matrix_restrictions_survive_a_suppressed_array_row() {
    use crate::codebase::ts_source::FileInventory;
    use std::sync::Arc;

    let root = crate::test_support::rule_fixture_root(RULE_ID).join("mixed-array-suppressed");
    let files = vec![root.join(".github/workflows/ci.yml")];
    let sources = SourceStore::new(Arc::new(FileInventory::from_paths(&files)));
    let config = serde_yaml::from_str(&std::fs::read_to_string(root.join("config.yml")).unwrap())
        .unwrap();
    let diagnostics =
        diagnostics_with_files_and_sources(&root, &config, &files, &sources, false).unwrap();

    assert_eq!(diagnostics.findings.len(), 1, "{:?}", diagnostics.findings);
    let finding = &diagnostics.findings[0];
    assert_eq!(finding.line, 9);
    assert!(finding.message.contains("must not declare `services`"));
}
