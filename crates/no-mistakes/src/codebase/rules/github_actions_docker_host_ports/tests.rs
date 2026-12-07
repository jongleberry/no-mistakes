use super::{gha_kind, RULE_ID};
use crate::config::v2::schema::{RuleDef, RuleScope};
use crate::config::v2::NoMistakesConfig;
use std::path::{Path, PathBuf};

const WORKFLOW: &str = ".github/workflows/ci.yml";
const ACTION: &str = ".github/actions/local/action.yml";

fn spec_of(message: &str) -> String {
    message
        .split(" in `")
        .nth(1)
        .and_then(|rest| rest.split('`').next())
        .unwrap_or("")
        .to_string()
}

fn nth_line(text: &str, line: usize) -> &str {
    text.lines().nth(line - 1).expect("line")
}

fn fixture_files(scenario: &str) -> &'static [&'static str] {
    match scenario {
        "3304-wrappers" => &[
            ".github/workflows/ci.yml",
            ".github/workflows/matrix.yml",
            ".no-mistakes.yml",
        ],
        "suppression" => &[
            ".github/workflows/ci.yml",
            ".github/workflows/compact.yml",
            ".github/workflows/disabled.yml",
            ".github/workflows/duplicate.yml",
            ".no-mistakes.yml",
        ],
        other => panic!("unknown fixture scenario {other}"),
    }
}

fn load_fixture(scenario: &str) -> (PathBuf, NoMistakesConfig, Vec<PathBuf>) {
    let root = crate::codebase::ts_resolver::normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../test-cases/rules/github-actions-docker-host-ports/fixture")
            .join(scenario),
    );
    let config =
        serde_yaml::from_str(&std::fs::read_to_string(root.join(".no-mistakes.yml")).unwrap())
            .unwrap();
    let files = fixture_files(scenario)
        .iter()
        .map(|name| root.join(name))
        .collect();
    (root, config, files)
}

fn enabled_config() -> NoMistakesConfig {
    let mut config = NoMistakesConfig::default();
    config.rules.push(RuleDef {
        rule: RULE_ID.to_string(),
        scope: Some(RuleScope::Repository),
        ..Default::default()
    });
    config
}

#[test]
fn kind_selection_reports_missing_workflows() {
    assert_eq!(gha_kind(".github/workflows/ci.yml"), Some(false));
    assert!(gha_kind(".github/workflows/nested/ci.yaml").is_none());
    assert_eq!(gha_kind(ACTION), Some(true));
    assert_eq!(gha_kind(".github/actions/node/action.yaml"), Some(true));
    assert!(gha_kind(".github/workflows/ci.json").is_none());
    assert!(gha_kind(".github/actions/build/ci.yml").is_none());
    assert!(gha_kind("docs/ci.yml").is_none());
    let sources = crate::codebase::rules::source_store_for_files(&[]);
    let root = tempfile::tempdir().unwrap();
    let paths = [root.path().join("README.md"), root.path().join(WORKFLOW)];
    let (findings, failures) = super::super::github_actions_workflow_files::scan_yaml_files(
        root.path(),
        &paths,
        &sources,
        super::RULE_ID,
        &gha_kind,
        &|_, _, _, _| panic!("a missing source is not judged"),
    );
    assert!(findings.is_empty());
    assert_eq!(failures.len(), 1);
    assert_eq!(failures[0].file, WORKFLOW);
    assert_eq!(failures[0].target.as_deref(), Some("unanalyzable"));
}

#[test]
fn omitted_options_run_and_unknown_options_are_rejected() {
    assert!(
        super::check_with_files(Path::new("."), &enabled_config(), &[])
            .unwrap()
            .is_empty()
    );
    let mut config = enabled_config();
    config.rules[0].options = serde_yaml::from_str("nope: true").unwrap();
    let error = super::check_with_files(Path::new("."), &config, &[]).unwrap_err();
    assert!(error.to_string().contains("invalid options"), "{error}");
}

#[test]
fn suppression_directives_hide_file_line_and_next_line() {
    let (root, config, files) = load_fixture("suppression");
    let sources = crate::codebase::rules::source_store_for_files(&files);
    let raw = super::diagnostics_with_files_and_sources(&root, &config, &files, &sources, true)
        .unwrap()
        .findings;
    assert_eq!(raw.len(), 10, "{raw:?}");
    let duplicate: Vec<_> = raw.iter().filter(|f| f.file.ends_with("duplicate.yml")).collect();
    assert_eq!(duplicate.len(), 2, "{duplicate:?}");
    assert!(duplicate.iter().any(|f| f.line == 8 && f.message.contains("service `a`")));
    assert!(duplicate.iter().any(|f| f.line == 12 && f.message.contains("service `b`")));
    let findings = crate::codebase::rules::run_filesystem_rules(&root, None).unwrap();
    assert_eq!(findings.len(), 4, "{findings:?}");
    assert!(findings.iter().any(|f| {
        f.file.ends_with("duplicate.yml") && f.line == 8 && f.message.contains("service `a`")
    }));
    assert!(findings.iter().all(|f| !f.message.contains("service `b`")));
    assert!(findings.iter().any(|f| {
        f.target.as_deref() == Some("service") && f.message.contains("in `6011:5432`")
    }));
    assert!(findings.iter().all(|f| !f.message.contains("6008:5432")));
    let ci = findings.iter().find(|f| f.file.ends_with("ci.yml")).unwrap();
    assert!(ci.message.contains("step 3"), "{ci:?}");
    assert_eq!(spec_of(&ci.message), "6379:6379");
    let compact = findings.iter().find(|f| f.file.ends_with("compact.yml")).unwrap();
    assert_eq!(compact.target.as_deref(), Some("b"));
    assert!(compact.message.contains("step 2"), "{compact:?}");
    let text = std::fs::read_to_string(root.join(".github/workflows/compact.yml")).unwrap();
    let line = nth_line(&text, compact.line);
    assert!(line.contains("docker run -p 5432:5432") && !line.trim_start().starts_with("echo"), "{line}");
}

#[test]
fn saved_workflow_covers_optional_wrapper_arguments_and_port_variables() {
    let (root, config, files) = load_fixture("3304-wrappers");
    let findings = super::check_with_files(&root, &config, &files).unwrap();
    let finding = findings
        .iter()
        .filter(|f| f.file.ends_with("ci.yml"))
        .find(|f| f.message.contains("in `15432:5432`"))
        .expect("literal timeout mapping");
    assert_eq!(finding.line, 9, "{finding:?}");
    let source = std::fs::read_to_string(root.join(".github/workflows/ci.yml")).unwrap();
    assert_eq!(
        nth_line(&source, finding.line),
        "      - run: timeout -k 5s 30s docker run --publish 15432:5432 postgres"
    );
    let mut observed: Vec<_> = findings
        .iter()
        .map(|f| {
            let file = if f.file.ends_with("ci.yml") {
                "ci.yml"
            } else if f.file.ends_with("matrix.yml") {
                "matrix.yml"
            } else {
                panic!("unexpected workflow path: {f:?}");
            };
            (file.to_string(), f.line, spec_of(&f.message))
        })
        .collect();
    observed.sort();
    assert_eq!(
        observed,
        [
            ("ci.yml".into(), 5, "1:2".into()),
            ("ci.yml".into(), 7, "1:2".into()),
            ("ci.yml".into(), 9, "15432:5432".into()),
            ("ci.yml".into(), 16, "9:5432/udp".into()),
            ("ci.yml".into(), 17, "[::1]:8:5432/tcp".into()),
            ("matrix.yml".into(), 5, "6001:5432".into()),
            ("matrix.yml".into(), 6, "6002:5432".into()),
            ("matrix.yml".into(), 7, "6003:5432".into()),
            ("matrix.yml".into(), 8, "6004:5432".into()),
            ("matrix.yml".into(), 9, "6005:5432".into()),
        ]
    );
}
