use super::super::tests::{
    discover_yaml_and_files, rule_fixture_root, TestActionsHost, TestConfig,
};
use super::*;
use crate::script_expressions::StepRun;
use crate::workflow_script_paths::{
    emit::{emit_hits, EmitCtx, Origin},
    scripts::{scan_run, WorkingDir},
    triggers::parse_triggers,
};
use no_mistakes_rule_kernel::config::analysis_policy::Unanalyzable;
use no_mistakes_rule_kernel::config::rules::{RuleDef, RuleScope};
use no_mistakes_rule_kernel::paths::normalize_path;

fn cfg(yaml_options: &str, message: Option<&str>) -> TestConfig {
    TestConfig {
        rules: vec![RuleDef {
            rule: RULE_ID.into(),
            scope: Some(RuleScope::Repository),
            message: message.map(str::to_string),
            options: serde_yaml::from_str(yaml_options).unwrap(),
            ..Default::default()
        }],
        ..Default::default()
    }
}

fn check(root: &Path, config: &TestConfig) -> Vec<RuleFinding> {
    let files = discover_yaml_and_files(root);
    let host = TestActionsHost::new(root, config);
    diagnostics_with_files_and_sources(&host, &files, false)
        .unwrap()
        .findings
}

#[test]
fn validates_options_at_compile() {
    let bad: Options = serde_yaml::from_str("scriptDirs: ['../outside']\n").unwrap();
    assert!(options::compile(bad).is_err());
}

#[test]
fn checks_edge_cases_fixture_composites_include_and_unreadable_paths() {
    assert_eq!(composites::normalize_local_uses("./${{ x }}"), None);

    let root = normalize_path(
        &rule_fixture_root(RULE_ID)
            .parent()
            .unwrap()
            .join("edge-cases"),
    );
    let config = cfg(
        "scriptDirs: [scripts]\ninclude: ['.github/workflows/*.yml']\nunanalyzable: report\n",
        None,
    );
    let findings = check(&root, &config);
    for needle in [
        "invalid workflow YAML",
        "non-string `run` value",
        "dynamic local action",
        "could not be read",
        "containing invalid YAML",
        "scripts/dup.sh",
        "scripts/from-composite.sh",
        "scripts/deep.sh",
        "via `.github/actions/opaque/action.yml`) has a non-string `run` value",
        "via `.github/actions/opaque/action.yml`) uses dynamic local action",
        "Update on.pull_request.paths, on.push.paths-ignore",
    ] {
        assert!(
            findings.iter().any(|f| f.message.contains(needle)),
            "missing `{needle}` in findings: {findings:?}"
        );
    }

    let custom_msg_config = cfg(
        "scriptDirs: [scripts]\nunanalyzable: report\n",
        Some("Custom remediation hint."),
    );
    let missing_file = root.join(".github/workflows/does-not-exist.yml");
    let edge_file = root.join(".github/workflows/edge.yml");
    let files = vec![edge_file, missing_file];
    let host = TestActionsHost::new(&root, &custom_msg_config);
    let with_missing = diagnostics_with_files_and_sources(&host, &files, false)
        .unwrap()
        .findings;
    assert!(with_missing
        .iter()
        .any(|f| f.message.contains("Custom remediation hint.")));
    assert!(with_missing
        .iter()
        .any(|f| f.message.contains("cannot read workflow as UTF-8")));

    let parsed = parse_triggers(
        "on:\n  pull_request:\n    paths:\n      - 'apps/**'\n",
        &serde_yaml::from_str("on:\n  pull_request:\n    paths: ['apps/**']\n").unwrap(),
        &["pull_request".to_string()],
    );
    let hits = scan_run(
        "./scripts/fallback.sh",
        None,
        WorkingDir::Known(String::new()),
        &["scripts".to_string()],
    );
    let mut diag = AnalysisDiagnostics::default();
    let emit_ctx = EmitCtx {
        rel: ".github/workflows/flow.yml",
        source: "jobs:\n  a:\n    steps:\n      - run: ./scripts/fallback.sh\n",
        filters: &parsed.filters,
        unanalyzable: Unanalyzable::Report,
        rule_message: None,
    };
    emit_hits(
        &emit_ctx,
        Origin::Run {
            place: "job `a` step 1",
            located: None,
            script: "./scripts/fallback.sh",
        },
        &hits,
        &mut diag,
    );
    assert_eq!(diag.findings.len(), 1);
    assert_eq!(diag.findings[0].line, 4);

    let mut fallback_diag = AnalysisDiagnostics::default();
    let mismatch_located = StepRun {
        job: "a".to_string(),
        step: 1,
        item_line: 8,
        lines: vec![(9, "echo unrelated".to_string())],
    };
    emit_hits(
        &emit_ctx,
        Origin::Run {
            place: "job `a` step 1",
            located: Some(&mismatch_located),
            script: "./scripts/fallback.sh\necho done",
        },
        &hits,
        &mut fallback_diag,
    );
    assert_eq!(fallback_diag.findings[0].line, 9);

    let main_fixture = normalize_path(&rule_fixture_root(RULE_ID));
    let main_config = cfg("scriptDirs: [scripts, tools/ci]\n", None);
    assert!(check(&main_fixture.join("compliant"), &main_config).is_empty());
    assert!(!check(&main_fixture.join("reported"), &main_config).is_empty());
    assert!(check(&main_fixture.join("unanalyzable"), &main_config).is_empty());

    let empty_dirs = cfg("scriptDirs: []\n", None);
    assert!(check(&main_fixture, &empty_dirs).is_empty());

    let compiled =
        options::compile(serde_yaml::from_str("scriptDirs: [scripts]\n").unwrap()).unwrap();
    let run_host = TestActionsHost::new(&main_fixture, &main_config);
    let run_ctx = RunCtx {
        host: &run_host,
        compiled: &compiled,
        unanalyzable: Unanalyzable::Report,
        rule_message: None,
        defer_suppression: false,
    };
    let no_jobs = workflow::check_source(
        &run_ctx,
        &main_fixture.join(".github/workflows/no-jobs.yml"),
        ".github/workflows/no-jobs.yml",
        "on:\n  pull_request:\n    paths: ['apps/**']\n",
    );
    assert!(no_jobs.findings.is_empty());
    let bad_trigger = workflow::check_source(
        &run_ctx,
        &main_fixture.join(".github/workflows/bad-trigger.yml"),
        ".github/workflows/bad-trigger.yml",
        "on: 42\njobs: {}\n",
    );
    assert_eq!(bad_trigger.findings.len(), 1);
}

#[test]
fn composite_depth_limit_stays_unanalyzable_without_blocking_a_shallower_path() {
    let root = normalize_path(
        &rule_fixture_root(RULE_ID)
            .parent()
            .unwrap()
            .join("depth-limit"),
    );
    let config = cfg("scriptDirs: [scripts]\nunanalyzable: report\n", None);
    let findings = check(&root, &config);
    let depth_diagnostics: Vec<_> = findings
        .iter()
        .filter(|f| f.message.contains("more than 4 levels"))
        .collect();
    assert_eq!(depth_diagnostics.len(), 1, "{findings:?}");
    assert!(depth_diagnostics[0]
        .message
        .contains("only-deep/action.yml"));
    assert!(
        findings
            .iter()
            .any(|f| f.message.contains("scripts/leaf.sh")),
        "{findings:?}"
    );
}

#[test]
fn local_reusable_workflows_and_outside_repo_actions_are_unanalyzable() {
    let root = normalize_path(
        &rule_fixture_root(RULE_ID)
            .parent()
            .unwrap()
            .join("edge-cases"),
    );
    let config = cfg(
        "scriptDirs: [scripts]\ninclude: ['.github/workflows/edge.yml']\nunanalyzable: report\n",
        None,
    );
    let findings = check(&root, &config);
    let find = |needle: &str| findings.iter().find(|f| f.message.contains(needle));
    let reusable = find("local reusable workflow `./.github/workflows/other.yml`");
    assert_eq!(reusable.map(|f| f.line), Some(17), "{findings:?}");
    let outside = find("uses local action `./../outside-action`");
    assert_eq!(outside.map(|f| f.line), Some(36), "{findings:?}");
    let python = find("runs with shell `python`, which this check cannot parse");
    assert!(python.is_some(), "{findings:?}");
}
