use super::locations::WorkflowLocations;
use super::matrix::{resolve_runs_on, RunsOn};
use super::options::{
    compile, parse_workflow_job, validate_options, Options, RestrictedLabelPolicy,
};
use super::policy::{self, RestrictedJobCtx};
use super::summary::{check_exact_label_jobs, check_missing_required, UnresolvedContext};
use crate::yaml_document::Document;
use no_mistakes_rule_kernel::file_diagnostics::{AnalysisDiagnostics, Unanalyzable};
use serde_yaml::{Mapping, Value};
use std::collections::{BTreeMap, BTreeSet};

pub(crate) fn fixture_root() -> std::path::PathBuf {
    std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/rules/github-actions-runner-policy/fixture")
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
fn pure_options_compilation_and_job_parsing_validate_inputs() {
    assert_eq!(super::RULE_ID, "github-actions-runner-policy");
    let parsed = parse_workflow_job(".github/workflows/ci.yml:test").unwrap();
    assert_eq!(parsed.workflow, "ci.yml");
    assert_eq!(parsed.job, "test");
    assert_eq!(parsed.display(), "ci.yml:test");
    assert_eq!(parsed.rel_path(), ".github/workflows/ci.yml");
    assert!(parse_workflow_job("./.github/workflows/ci.yml:test").is_some());
    assert!(parse_workflow_job("nested/ci.yml:test").is_none());
    assert!(parse_workflow_job(":test").is_none());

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

    for raw in [
        r#"requiredJobs: { ".github/workflows/ci.yml:build": "fleet-large", "ci.yml:build": "fleet-small" }"#,
        r#"exactLabelJobs: { " fleet-small": ["ci.yml:build"], "fleet-small": [] }"#,
        r#"exactLabelJobs: { "FLEET-SMALL": ["ci.yml:build"], "fleet-small": ["ci.yml:build"] }"#,
        r#"restrictedLabels: { " fleet-small": { "disallowServices": true }, "fleet-small": {} }"#,
        r#"restrictedLabels: { "FLEET-SMALL": { "disallowServices": true }, "fleet-small": {} }"#,
    ] {
        let opts: Options = serde_yaml::from_str(raw).unwrap();
        assert!(validate_options(&opts).is_err(), "{raw}");
    }
    let valid_opts: Options = serde_yaml::from_str(
        r#"requiredJobs: { ".github/workflows/ci.yml:build": "fleet-small", "ci.yml:build": "fleet-small" }"#,
    )
    .unwrap();
    assert!(validate_options(&valid_opts).is_ok());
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

    assert!(matches!(
        resolve("runs-on:\n  group: default\n  labels: [self-hosted, linux]\n"),
        RunsOn::Array
    ));
    assert!(matches!(
        resolve("runs-on:\n  group: default\n  labels: fleet-small\n"),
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
        "strategy:\n  matrix:\n    os: [a]\nruns-on: ${{ matrix.missing }}\n",
        "strategy:\n  matrix:\n    os: [{ nested: 1 }]\nruns-on: ${{ matrix.os }}\n",
        "strategy:\n  matrix:\n    os: [\"  \"]\nruns-on: ${{ matrix.os }}\n",
        "strategy:\n  matrix:\n    os: [\"${{ inputs.x }}\"]\nruns-on: ${{ matrix.os }}\n",
    ] {
        let yaml = bad_job.replace("*base", "{ a: 1 }");
        assert!(
            matches!(resolve(&yaml), RunsOn::Unanalyzable(_)),
            "expected unanalyzable for:\n{yaml}"
        );
    }

    assert!(matches!(
        resolve("strategy:\n  matrix:\n    v: [1, true]\nruns-on: fleet-${{ matrix.v }}\n"),
        RunsOn::Labels(l) if l == BTreeSet::from(["fleet-1".into(), "fleet-true".into()])
    ));

    let nums = (0..25)
        .map(|i| i.to_string())
        .collect::<Vec<_>>()
        .join(", ");
    assert!(matches!(
        resolve(&format!("strategy:\n  matrix:\n    a: [{nums}]\n    b: [{nums}]\nruns-on: ${{{{ matrix.a }}}}-${{{{ matrix.b }}}}\n")),
        RunsOn::Unanalyzable(_)
    ));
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
    match resolve_runs_on(
        &no_merge_appended,
        no_merge_appended.get("runs-on").unwrap(),
    ) {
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
        exact_label_jobs: BTreeMap::from([("fleet-small".into(), vec!["ci.yml:build".into()])]),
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
    let doc = Document::parse_with_scalars(source).unwrap();
    let locs = WorkflowLocations::from_document(&doc);
    let job = doc
        .field(doc.field(doc.roots()[0], "jobs").unwrap(), "build")
        .unwrap();
    let mut diag = AnalysisDiagnostics::default();
    let rctx = RestrictedJobCtx {
        rel: ".github/workflows/ci.yml",
        job_id: "build",
        doc: &doc,
        job,
        locations: &locs,
        unanalyzable: Unanalyzable::Report,
    };
    policy::check_restricted_labels(
        &rctx,
        &BTreeSet::from(["FLEET-SMALL".to_string()]),
        &compiled,
        &mut diag,
    );
    assert_eq!(diag.findings.len(), 2, "{:?}", diag.findings);
    let merge_step = Document::parse_with_scalars("runs-on: fleet-small\nsteps:\n  - <<: { uses: third-party/action@v1 }\n  - <<: { env: { A: '1' } }\n    uses: docker://alpine:3.20\n").unwrap();
    let mut step_diag = AnalysisDiagnostics::default();
    let mctx = RestrictedJobCtx {
        doc: &merge_step,
        job: merge_step.roots()[0],
        ..rctx
    };
    policy::check_restricted_labels(
        &mctx,
        &BTreeSet::from(["fleet-small".to_string()]),
        &compiled,
        &mut step_diag,
    );
    assert_eq!(step_diag.findings.len(), 2, "{:?}", step_diag.findings);
    let mut ign_diag = AnalysisDiagnostics::default();
    let ictx = RestrictedJobCtx {
        unanalyzable: Unanalyzable::Ignore,
        ..mctx
    };
    policy::check_restricted_labels(
        &ictx,
        &BTreeSet::from(["fleet-small".to_string()]),
        &compiled,
        &mut ign_diag,
    );
    assert_eq!(ign_diag.findings.len(), 1, "{:?}", ign_diag.findings);

    assert!(
        matches!(resolve("strategy:\n  matrix:\n    OS: [fleet-small, fleet-large]\n    exclude: [{os: fleet-large}]\nruns-on: ${{ matrix.os }}\n"), RunsOn::Labels(l) if l == BTreeSet::from(["fleet-small".into()]))
    );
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
    assert!(
        matches!(resolve("strategy:\n  matrix:\n    runner: [fleet-small, fleet-large]\n    gate: [\"${{ inputs.gate }}\"]\n    exclude: [{runner: fleet-large, gate: skip}]\nruns-on: ${{ matrix.runner }}\n"), RunsOn::Partial { labels, reason } if labels == BTreeSet::from(["fleet-small".to_owned()]) && reason.contains("exclude"))
    );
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
    assert!(
        matches!(resolve("strategy:\n  matrix:\n    include:\n      - size: small\n      - size: large\n        suffix: -gpu\n      - size: null-case\n        suffix: null\nruns-on: fleet-${{ matrix.size }}${{ matrix.suffix }}\n"), RunsOn::Labels(l) if l == BTreeSet::from(["fleet-small".into(), "fleet-large-gpu".into(), "fleet-null-case".into()]))
    );
    assert!(
        matches!(resolve("strategy:\n  matrix:\n    n: [1.0, -0.0, 0.0, 2.5]\nruns-on: fleet-${{ matrix.n }}\n"), RunsOn::Labels(l) if l == BTreeSet::from(["fleet-1".into(), "fleet--0".into(), "fleet-0".into(), "fleet-2.5".into()]))
    );
    assert!(
        matches!(resolve("strategy:\n  matrix:\n    cfg: [{ Runner: fleet-small }]\nruns-on: ${{ MATRIX.cfg.runner }}\n"), RunsOn::Labels(l) if l == BTreeSet::from(["fleet-small".into()]))
    );
    assert!(
        matches!(resolve("strategy:\n  matrix:\n    runner: [fleet-small, fleet-large]\n    gate: [1]\n    exclude: [{runner: fleet-large, gate: 1.0}]\nruns-on: ${{ matrix.runner }}\n"), RunsOn::Labels(l) if l == BTreeSet::from(["fleet-small".into()]))
    );
    assert!(
        matches!(resolve("strategy:\n  matrix:\n    gate: [1]\n    include: [{gate: 1.0, runner: fleet-small}]\nruns-on: ${{ matrix.runner }}\n"), RunsOn::Labels(l) if l == BTreeSet::from(["fleet-small".into()]))
    );
    assert!(
        matches!(resolve("strategy:\n  matrix:\n    runner: [fleet-small, fleet-large]\n    gate: [1]\n    exclude: [{runner: fleet-large, gate: \"1\"}]\nruns-on: ${{ matrix.runner }}\n"), RunsOn::Labels(l) if l == BTreeSet::from(["fleet-large".into(), "fleet-small".into()]))
    );

    let excluded_opts = compile(Options {
        allowed_labels: None,
        required_jobs: BTreeMap::from([
            ("excluded.yml:legacy".into(), "fleet-small".into()),
            ("legacy".into(), "fleet-small".into()),
        ]),
        exact_label_jobs: BTreeMap::from([(
            "fleet-small".into(),
            vec!["excluded.yml:legacy".into()],
        )]),
        restricted_labels: BTreeMap::new(),
        exclude_paths: vec![".github/workflows/excluded.yml".into()],
    })
    .unwrap();
    let mut excluded_diag = AnalysisDiagnostics::default();
    let excluded_set = BTreeSet::from(["excluded.yml".to_string()]);
    let empty_wf = BTreeSet::new();
    let empty_out_of_scope = BTreeSet::new();
    let empty_jobs = BTreeSet::new();
    let unresolved =
        UnresolvedContext::new(&empty_wf, &excluded_set, &empty_out_of_scope, &empty_jobs);
    check_missing_required(
        &excluded_opts,
        &BTreeSet::new(),
        &BTreeMap::new(),
        &unresolved,
        &mut excluded_diag,
    );
    check_exact_label_jobs(
        &excluded_opts,
        &BTreeMap::new(),
        &BTreeMap::new(),
        &BTreeMap::new(),
        &BTreeMap::new(),
        &unresolved,
        &mut excluded_diag,
    );
    assert!(
        excluded_diag.findings.is_empty(),
        "{:?}",
        excluded_diag.findings
    );
}

#[test]
fn scan_loaded_workflow_handles_empty_document_without_panicking() {
    let opts = compile(Options {
        allowed_labels: None,
        required_jobs: BTreeMap::new(),
        exact_label_jobs: BTreeMap::new(),
        restricted_labels: BTreeMap::new(),
        exclude_paths: Vec::new(),
    })
    .unwrap();
    let empty_doc = Document::empty();
    let scan = super::scan::scan_loaded_workflow(
        ".github/workflows/empty.yml",
        Ok(&empty_doc),
        &opts,
        Unanalyzable::Advise,
        super::policy::RestrictedActionBudget::default(),
        None,
        None,
    );
    assert!(scan.unresolved_workflow);
    assert_eq!(scan.diagnostics.advisories.len(), 1);
    assert!(scan.diagnostics.advisories[0]
        .message
        .contains("workflow root is not a mapping."));
}
