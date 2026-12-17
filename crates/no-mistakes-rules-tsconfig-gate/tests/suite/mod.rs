use no_mistakes_rule_kernel::paths::normalize_path;
use no_mistakes_rule_kernel::source_access::RuleSources;
use no_mistakes_rules_tsconfig_gate::application::{
    resolve_gate_projects_against_tracked, scan_application, tracked_tsconfigs, Options,
};
use no_mistakes_rules_tsconfig_gate::no_check::{non_enforcing_tsconfigs, NoCheckSources};
use no_mistakes_rules_tsconfig_gate::workflow::local_actions::LocalActionCatalog;
use no_mistakes_rules_tsconfig_gate::workflow::{
    default_working_directory, effective_working_directory, workflow_load_findings,
};
use no_mistakes_rules_tsconfig_gate::{
    is_tsconfig_path, workflow as gate_workflow, ProjectSourceInputs,
};
use no_mistakes_workflow_topology::ci_workflows::{
    ParsedWorkflowDocument, ParsedWorkflowSet, WorkflowDocumentError, WorkflowDocumentErrorKind,
};
use serde_yaml::Value;
use std::collections::{BTreeMap, BTreeSet, HashSet};
use std::path::{Path, PathBuf};
use std::sync::Arc;

mod command_scan_dispatchers;
mod command_scan_review;
mod literal_braces;
mod no_check;
mod reusable_schema;
mod runner_tests;
mod workflow;
mod workflow_contracts;
mod workflow_inputs;
mod workflow_scaling;
mod workflow_schema;

struct FsNoCheckSources(HashSet<PathBuf>);

impl RuleSources for FsNoCheckSources {
    fn read_path(&self, path: &Path) -> Result<Arc<str>, Arc<std::io::Error>> {
        std::fs::read_to_string(path)
            .map(Arc::from)
            .map_err(Arc::new)
    }

    fn read_source_path(&self, path: &Path) -> Result<Arc<str>, Arc<std::io::Error>> {
        self.read_path(path)
    }
}

impl NoCheckSources for FsNoCheckSources {
    fn contains_normalized_path(&self, normalized_path: &Path) -> bool {
        self.0.contains(normalized_path)
    }
}

fn discover_no_check_sources(root: &Path) -> FsNoCheckSources {
    let paths = ignore::WalkBuilder::new(root)
        .hidden(false)
        .require_git(false)
        .build()
        .filter_map(Result::ok)
        .filter(|entry| entry.file_type().is_some_and(|ft| ft.is_file()))
        .map(|entry| normalize_path(entry.path()))
        .collect();
    FsNoCheckSources(paths)
}

fn project_inputs(tracked: &BTreeSet<String>) -> ProjectSourceInputs {
    tracked
        .iter()
        .map(|project| (project.clone(), BTreeSet::from([project.clone()])))
        .collect()
}

fn ci_typechecked_projects(
    workflows: &ParsedWorkflowSet,
    tracked: &BTreeSet<String>,
    project_source_inputs: &ProjectSourceInputs,
) -> BTreeSet<String> {
    ci_typechecked_projects_with_stats(workflows, tracked, project_source_inputs).0
}

fn ci_typechecked_projects_with_stats(
    workflows: &ParsedWorkflowSet,
    tracked: &BTreeSet<String>,
    project_source_inputs: &ProjectSourceInputs,
) -> (BTreeSet<String>, usize) {
    let tracked_paths = tracked.iter().map(PathBuf::from).collect::<Vec<_>>();
    gate_workflow::ci_typechecked_projects_with_local_actions_and_stats(
        Path::new("."),
        workflows,
        tracked,
        &tracked_paths,
        project_source_inputs,
        &LocalActionCatalog::default(),
    )
}

fn fixture_root(name: &str) -> PathBuf {
    normalize_path(
        &Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../fixtures/rules/tsconfig-gate-coverage")
            .join(name),
    )
}

fn add_static_runners(workflow: &mut Value) {
    workflow.as_mapping_mut().expect("workflow mapping").insert(
        Value::String("on".to_string()),
        Value::String("push".to_string()),
    );
    let jobs = workflow
        .get_mut("jobs")
        .and_then(Value::as_mapping_mut)
        .expect("workflow jobs mapping");
    for job in jobs.values_mut() {
        job.as_mapping_mut().expect("workflow job mapping").insert(
            Value::String("runs-on".to_string()),
            Value::String("ubuntu-latest".to_string()),
        );
    }
}

#[test]
fn directory_project_arguments_resolve_only_against_tracked_tsconfigs() {
    let tracked = BTreeSet::from([
        "app/tsconfig.json".to_string(),
        "app.json/tsconfig.json".to_string(),
        "tsconfig.json".to_string(),
    ]);
    let gate_projects = BTreeSet::from([
        "app".to_string(),
        "app.json".to_string(),
        ".".to_string(),
        "missing".to_string(),
    ]);

    assert_eq!(
        resolve_gate_projects_against_tracked(&gate_projects, &tracked),
        BTreeSet::from([
            "app/tsconfig.json".to_string(),
            "app.json/tsconfig.json".to_string(),
            "missing".to_string(),
            "tsconfig.json".to_string(),
        ])
    );
}

#[test]
fn tsconfig_inventory_keeps_only_tracked_compiler_configs() {
    let root = Path::new("/repo");
    let paths = vec![
        root.join("tsconfig.json"),
        root.join("tools/tsconfig.build.json"),
        root.join("node_modules/library/tsconfig.json"),
        root.join("tsconfig"),
    ];
    assert_eq!(
        tracked_tsconfigs(root, &paths),
        BTreeSet::from([
            "tools/tsconfig.build.json".to_string(),
            "tsconfig.json".to_string()
        ])
    );
    assert!(is_tsconfig_path("nested/tsconfig.extra.json"));
    assert!(!is_tsconfig_path("tsconfig."));
    assert!(!is_tsconfig_path("nested/tsconfig.json.bak"));
}

#[test]
fn pure_helpers_keep_workflow_working_directory_boundaries_static() {
    let configured: Value =
        serde_yaml::from_str("defaults:\n  run:\n    working-directory: packages/app\n").unwrap();
    let dynamic: Value =
        serde_yaml::from_str("defaults:\n  run:\n    working-directory: ${{ matrix.package }}\n")
            .unwrap();
    assert_eq!(default_working_directory(&configured), Some("packages/app"));
    assert_eq!(
        effective_working_directory(&configured, Some(".".into())),
        Some("packages/app".into())
    );
    assert_eq!(
        effective_working_directory(&dynamic, Some(".".into())),
        None
    );
    assert_eq!(
        effective_working_directory(&Value::Null, Some("fallback".into())),
        Some("fallback".into())
    );
}

#[test]
fn workflow_load_errors_are_rendered_for_both_failure_kinds() {
    let workflows = ParsedWorkflowSet {
        documents: vec![
            ParsedWorkflowDocument {
                source: None,
                path: ".github/workflows/read.yml".into(),
                value: Err(WorkflowDocumentError {
                    kind: WorkflowDocumentErrorKind::Read,
                    message: "permission denied".into(),
                }),
            },
            ParsedWorkflowDocument {
                source: None,
                path: ".github/workflows/parse.yml".into(),
                value: Err(WorkflowDocumentError {
                    kind: WorkflowDocumentErrorKind::Parse,
                    message: "invalid YAML".into(),
                }),
            },
        ],
    };
    let findings = workflow_load_findings(&workflows);
    assert_eq!(findings.len(), 2);
    assert!(findings[0]
        .message
        .contains("could not parse workflow YAML"));
    assert!(findings[1].message.contains("could not read workflow file"));
}

#[test]
fn ci_scanner_skips_workflow_shapes_without_static_runnable_steps() {
    let incomplete: Value = serde_yaml::from_str(
        "on: push\njobs:\n  no-steps:\n    runs-on: ubuntu-latest\n  incomplete:\n    runs-on: ubuntu-latest\n    steps:\n      - working-directory: ${{ matrix.dir }}\n        run: tsc --noEmit\n      - name: no command\n",
    )
    .unwrap();
    let workflows = ParsedWorkflowSet {
        documents: vec![
            ParsedWorkflowDocument {
                source: None,
                path: ".github/workflows/no-jobs.yml".into(),
                value: Ok(Value::Null),
            },
            ParsedWorkflowDocument {
                source: None,
                path: ".github/workflows/incomplete.yml".into(),
                value: Ok(incomplete),
            },
        ],
    };
    assert!(ci_typechecked_projects(&workflows, &BTreeSet::new(), &BTreeMap::new()).is_empty());
}

#[test]
fn ci_scanner_honors_static_posix_shell_overrides_and_defaults() {
    let mut workflow: Value = serde_yaml::from_str(
        "defaults:\n  run:\n    shell: python\njobs:\n  workflow-default-python:\n    steps:\n      - run: tsc --noEmit --project workflow-default-python/tsconfig.json\n  job-default-bash-template:\n    defaults:\n      run:\n        shell: 'bash --noprofile --norc -eo pipefail {0}'\n    steps:\n      - run: tsc --noEmit --project job-default-bash-template/tsconfig.json\n  step-override-sh-template:\n    steps:\n      - shell: 'sh -e {0}'\n        run: tsc --noEmit --project step-override-sh-template/tsconfig.json\n  unsupported-template:\n    defaults:\n      run:\n        shell: bash\n    steps:\n      - shell: 'bash -c {0}'\n        run: tsc --noEmit --project unsupported-template/tsconfig.json\n  dynamic-shell:\n    steps:\n      - shell: ${{ matrix.shell }}\n        run: tsc --noEmit --project dynamic-shell/tsconfig.json\n",
    )
    .unwrap();
    add_static_runners(&mut workflow);
    let workflows = ParsedWorkflowSet {
        documents: vec![ParsedWorkflowDocument {
            source: None,
            path: ".github/workflows/shells.yml".into(),
            value: Ok(workflow),
        }],
    };

    let expected = BTreeSet::from([
        "job-default-bash-template/tsconfig.json".to_string(),
        "step-override-sh-template/tsconfig.json".to_string(),
    ]);
    assert_eq!(
        ci_typechecked_projects(&workflows, &expected, &project_inputs(&expected)),
        expected
    );
}

#[test]
fn ci_scanner_rejects_an_empty_shell_setting() {
    let mut workflow: Value = serde_yaml::from_str(
        "jobs:\n  empty-shell:\n    steps:\n      - shell: ''\n        run: tsc --noEmit --project app/tsconfig.json\n",
    )
    .unwrap();
    add_static_runners(&mut workflow);
    let workflows = ParsedWorkflowSet {
        documents: vec![ParsedWorkflowDocument {
            source: None,
            path: ".github/workflows/empty-shell.yml".into(),
            value: Ok(workflow),
        }],
    };
    let tracked = BTreeSet::from(["app/tsconfig.json".to_string()]);
    assert!(ci_typechecked_projects(&workflows, &tracked, &project_inputs(&tracked)).is_empty());
}

#[test]
fn ci_scanner_accepts_only_execution_preserving_shell_template_flags() {
    let mut workflow: Value = serde_yaml::from_str(
        "jobs:\n  bare-bash:\n    steps:\n      - shell: bash\n        run: tsc --noEmit --project bare-bash/tsconfig.json\n  bash-flags:\n    steps:\n      - shell: 'bash -eu -o pipefail {0}'\n        run: tsc --noEmit --project bash-flags/tsconfig.json\n  sh-flags:\n    steps:\n      - shell: 'sh -ux {0}'\n        run: tsc --noEmit --project sh-flags/tsconfig.json\n  syntax-check-only:\n    steps:\n      - shell: 'bash -n {0}'\n        run: tsc --noEmit --project syntax-check-only/tsconfig.json\n  version-only:\n    steps:\n      - shell: 'bash --version {0}'\n        run: tsc --noEmit --project version-only/tsconfig.json\n  shell-without-script-template:\n    steps:\n      - shell: 'bash -e'\n        run: tsc --noEmit --project shell-without-script-template/tsconfig.json\n  sh-pipefail:\n    steps:\n      - shell: 'sh -o pipefail {0}'\n        run: tsc --noEmit --project sh-pipefail/tsconfig.json\n  empty-short-flag:\n    steps:\n      - shell: 'bash - {0}'\n        run: tsc --noEmit --project empty-short-flag/tsconfig.json\n  bare-template-word:\n    steps:\n      - shell: 'bash pipefail {0}'\n        run: tsc --noEmit --project bare-template-word/tsconfig.json\n",
    )
    .unwrap();
    add_static_runners(&mut workflow);
    let workflows = ParsedWorkflowSet {
        documents: vec![ParsedWorkflowDocument {
            source: None,
            path: ".github/workflows/template-flags.yml".into(),
            value: Ok(workflow),
        }],
    };

    let expected = BTreeSet::from([
        "bare-bash/tsconfig.json".to_string(),
        "bash-flags/tsconfig.json".to_string(),
        "sh-flags/tsconfig.json".to_string(),
    ]);
    assert_eq!(
        ci_typechecked_projects(&workflows, &expected, &project_inputs(&expected)),
        expected
    );
}

#[test]
fn application_scan_combines_allowlist_and_missing_gate_findings() {
    let tracked = BTreeSet::from(["app/tsconfig.json".to_string()]);
    let options = Options {
        allow_projects: BTreeMap::from([
            ("missing/tsconfig.json".to_string(), "obsolete".to_string()),
            ("app/tsconfig.json".to_string(), "".to_string()),
        ]),
    };
    let empty = BTreeSet::new();
    let findings = scan_application(
        &options,
        &tracked,
        &tracked,
        no_mistakes_rules_tsconfig_gate::application::GateRegistrations {
            ci_projects: &empty,
            local_projects: &empty,
            non_enforcing: &empty,
        },
        ".no-mistakes.yml",
        &no_mistakes_rule_kernel::allow_usage::AllowUsage::new(options.allow_projects.len()),
    );
    assert_eq!(findings.len(), 3, "{findings:#?}");
    assert!(findings
        .iter()
        .any(|finding| finding.message.contains("no CI typecheck registration")));
    assert!(findings
        .iter()
        .any(|finding| finding.message.contains("no local typecheck registration")));
}

#[test]
fn blank_allowlist_reasons_do_not_claim_normalized_paths() {
    let tracked = BTreeSet::from(["app/tsconfig.json".to_string()]);
    let options = Options {
        allow_projects: BTreeMap::from([
            ("./app/tsconfig.json".to_string(), "".to_string()),
            (
                "app/tsconfig.json".to_string(),
                "reasoned exemption".to_string(),
            ),
        ]),
    };

    let empty = BTreeSet::new();
    let findings = scan_application(
        &options,
        &tracked,
        &tracked,
        no_mistakes_rules_tsconfig_gate::application::GateRegistrations {
            ci_projects: &empty,
            local_projects: &empty,
            non_enforcing: &empty,
        },
        ".no-mistakes.yml",
        &no_mistakes_rule_kernel::allow_usage::AllowUsage::new(options.allow_projects.len()),
    );

    assert_eq!(findings.len(), 1, "{findings:#?}");
    assert!(findings[0].message.contains("non-empty reason"));
}
