use super::options::{self, Options};
use crate::codebase::rules::analysis_policy::AnalysisDiagnostics;
use crate::codebase::rules::github_actions_script_expressions::StepRun;
use crate::codebase::rules::validate_options::validate_rule_options;
use crate::config::v2::{
    schema::{RuleDef, RuleScope},
    NoMistakesConfig, Unanalyzable,
};
use no_mistakes_rules_actions::workflow_script_paths::{
    emit::{emit_hits, EmitCtx, Origin},
    scripts::{scan_run, WorkingDir},
    triggers::parse_triggers,
};
use std::path::{Path, PathBuf};

#[test]
fn validates_options_at_config_load() {
    let cfg = NoMistakesConfig {
        rules: vec![RuleDef {
            rule: super::RULE_ID.into(),
            scope: Some(RuleScope::Repository),
            options: serde_yaml::from_str("scriptDirs: ['../outside']\n").unwrap(),
            ..Default::default()
        }],
        ..Default::default()
    };
    assert!(
        validate_rule_options(Path::new("."), Path::new(".no-mistakes.yml"), &cfg, &|_| None)
            .is_err()
    );
}

#[test]
fn checks_edge_cases_fixture_composites_include_and_unreadable_paths() {
    assert_eq!(super::composites::normalize_local_uses("./${{ x }}"), None);

    let root = crate::codebase::ts_resolver::normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../test-cases/rules/github-actions-workflow-script-paths/edge-cases"),
    );
    let config = NoMistakesConfig {
        rules: vec![RuleDef {
            rule: super::RULE_ID.into(),
            scope: Some(RuleScope::Repository),
            message: None,
            options: serde_yaml::from_str(
                "scriptDirs: [scripts]\ninclude: ['.github/workflows/*.yml']\nunanalyzable: report\n",
            )
            .unwrap(),
            ..Default::default()
        }],
        ..Default::default()
    };
    let findings = super::check(&root, &config).unwrap();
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

    let custom_msg_config = NoMistakesConfig {
        rules: vec![RuleDef {
            rule: super::RULE_ID.into(),
            scope: Some(RuleScope::Repository),
            message: Some("Custom remediation hint.".into()),
            options: serde_yaml::from_str("scriptDirs: [scripts]\nunanalyzable: report\n").unwrap(),
            ..Default::default()
        }],
        ..Default::default()
    };
    let missing_file = root.join(".github/workflows/does-not-exist.yml");
    let edge_file = root.join(".github/workflows/edge.yml");
    let files = vec![edge_file, missing_file];
    let with_missing = super::check_with_files(&root, &custom_msg_config, &files).unwrap();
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

    let main_fixture = crate::codebase::ts_resolver::normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../test-cases/rules/github-actions-workflow-script-paths/fixture"),
    );
    let main_config = NoMistakesConfig {
        rules: vec![RuleDef {
            rule: super::RULE_ID.into(),
            scope: Some(RuleScope::Repository),
            options: serde_yaml::from_str("scriptDirs: [scripts, tools/ci]\n").unwrap(),
            ..Default::default()
        }],
        ..Default::default()
    };
    assert!(super::check(&main_fixture.join("compliant"), &main_config)
        .unwrap()
        .is_empty());
    assert!(!super::check(&main_fixture.join("reported"), &main_config)
        .unwrap()
        .is_empty());
    assert!(
        super::check(&main_fixture.join("unanalyzable"), &main_config)
            .unwrap()
            .is_empty()
    );

    let empty_dirs = NoMistakesConfig {
        rules: vec![RuleDef {
            rule: super::RULE_ID.into(),
            scope: Some(RuleScope::Repository),
            options: serde_yaml::from_str("scriptDirs: []\n").unwrap(),
            ..Default::default()
        }],
        ..Default::default()
    };
    assert!(super::check(&main_fixture, &empty_dirs).unwrap().is_empty());

    let raw_opts: Options = serde_yaml::from_str("scriptDirs: [scripts]\n").unwrap();
    let compiled = options::compile(raw_opts).unwrap();
    let sources = crate::codebase::rules::source_store_for_files(&[]);
    let run_ctx = super::diagnostics::RunCtx {
        root: &main_fixture,
        sources: &sources,
        compiled: &compiled,
        unanalyzable: Unanalyzable::Report,
        rule_message: None,
        defer_suppression: false,
    };
    let no_jobs = super::workflow::check_source(
        &run_ctx,
        &main_fixture.join(".github/workflows/no-jobs.yml"),
        ".github/workflows/no-jobs.yml",
        "on:\n  pull_request:\n    paths: ['apps/**']\n",
    );
    assert!(no_jobs.findings.is_empty());
    let bad_trigger = super::workflow::check_source(
        &run_ctx,
        &main_fixture.join(".github/workflows/bad-trigger.yml"),
        ".github/workflows/bad-trigger.yml",
        "on: 42\njobs: {}\n",
    );
    assert_eq!(bad_trigger.findings.len(), 1);
}

#[test]
fn composite_depth_limit_stays_unanalyzable_without_blocking_a_shallower_path() {
    let root = crate::codebase::ts_resolver::normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../test-cases/rules/github-actions-workflow-script-paths/depth-limit"),
    );
    let config = NoMistakesConfig {
        rules: vec![RuleDef {
            rule: super::RULE_ID.into(),
            scope: Some(RuleScope::Repository),
            options: serde_yaml::from_str("scriptDirs: [scripts]\nunanalyzable: report\n").unwrap(),
            ..Default::default()
        }],
        ..Default::default()
    };
    let findings = super::check(&root, &config).unwrap();
    let depth_diagnostics: Vec<_> = findings
        .iter()
        .filter(|f| f.message.contains("more than 4 levels"))
        .collect();
    assert_eq!(depth_diagnostics.len(), 1, "{findings:?}");
    assert!(depth_diagnostics[0]
        .message
        .contains("only-deep/action.yml"));
    assert!(findings.iter().any(|f| f.message.contains("scripts/leaf.sh")), "{findings:?}");
}

#[test]
fn local_reusable_workflows_and_outside_repo_actions_are_unanalyzable() {
    let root = crate::codebase::ts_resolver::normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../test-cases/rules/github-actions-workflow-script-paths/edge-cases"),
    );
    let config = NoMistakesConfig {
        rules: vec![RuleDef {
            rule: super::RULE_ID.into(),
            scope: Some(RuleScope::Repository),
            options: serde_yaml::from_str(
                "scriptDirs: [scripts]\ninclude: ['.github/workflows/edge.yml']\nunanalyzable: report\n",
            )
            .unwrap(),
            ..Default::default()
        }],
        ..Default::default()
    };
    let findings = super::check(&root, &config).unwrap();
    let find = |needle: &str| findings.iter().find(|f| f.message.contains(needle));
    let reusable = find("local reusable workflow `./.github/workflows/other.yml`");
    assert_eq!(reusable.map(|f| f.line), Some(17), "{findings:?}");
    let outside = find("uses local action `./../outside-action`");
    assert_eq!(outside.map(|f| f.line), Some(36), "{findings:?}");
    let python = find("runs with shell `python`, which this check cannot parse");
    assert!(python.is_some(), "{findings:?}");
}
