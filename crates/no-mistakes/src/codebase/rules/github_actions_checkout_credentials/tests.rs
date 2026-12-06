use super::super::github_actions_workflow_files::gha_kind;
use super::{check, check_with_files, RULE_ID};
use crate::config::v2::schema::{RuleDef, RuleScope};
use crate::config::v2::NoMistakesConfig;
use no_mistakes_rule_kernel::finding::RuleFinding;
use std::path::{Path, PathBuf};

const WORKFLOW: &str = ".github/workflows/ci.yml";
const ACTION: &str = ".github/actions/local/action.yml";

fn step_of(message: &str) -> usize {
    message
        .split("step ")
        .nth(1)
        .and_then(|rest| rest.split([' ', '`']).next())
        .and_then(|step| step.parse().ok())
        .unwrap_or(0)
}

pub(super) fn fixture_root(scenario: &str) -> PathBuf {
    crate::codebase::ts_resolver::normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../test-cases/rules/github-actions-checkout-credentials/fixture")
            .join(scenario),
    )
}

fn fixture_files(scenario: &str) -> &'static [&'static str] {
    match scenario {
        "fail" => &[
            ".github/workflows/ci.yml",
            ".github/workflows/compact.yml",
            ".github/workflows/edges.yml",
            ".github/workflows/empty-job.yml",
            ".github/workflows/inherited.yml",
            ".github/workflows/job-overrides-read.yml",
            ".github/workflows/scopes.yml",
            ".github/workflows/shape.yml",
            ".no-mistakes.yml",
        ],
        "suppression" => &[
            ".github/workflows/ci.yml",
            ".github/workflows/compact.yml",
            ".github/workflows/disabled.yml",
            ".no-mistakes.yml",
        ],
        "assume-unspecified" => &[
            ".github/workflows/missing.yml",
            ".github/workflows/callable.yml",
            ".github/workflows/callable-write.yml",
            ".github/workflows/read.yml",
            ".github/workflows/write.yml",
            ".github/workflows/token.yml",
            ".github/workflows/persist-false.yml",
            ".github/workflows/null-permissions.yml",
            ".github/workflows/suppressed.yml",
            ".no-mistakes.yml",
            ".no-mistakes.off.yml",
        ],
        "flow" => &[".github/workflows/ci.yml", ".no-mistakes.yml"],
        other => panic!("unknown fixture scenario {other}"),
    }
}

fn load_fixture(scenario: &str) -> (PathBuf, NoMistakesConfig, Vec<PathBuf>) {
    let root = fixture_root(scenario);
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

fn saved_config(root: &Path, name: &str) -> NoMistakesConfig {
    serde_yaml::from_str(&std::fs::read_to_string(root.join(name)).unwrap()).unwrap()
}

fn finding_ids(findings: &[RuleFinding]) -> Vec<String> {
    let mut got: Vec<String> = findings
        .iter()
        .map(|finding| {
            let file = Path::new(&finding.file)
                .file_name()
                .and_then(|name| name.to_str())
                .unwrap_or("");
            format!("{file}:{}", finding.target.as_deref().unwrap_or(""))
        })
        .collect();
    got.sort();
    got
}

fn assert_checkout_lines(root: &Path, findings: &[RuleFinding]) {
    for finding in findings {
        let line = std::fs::read_to_string(root.join(&finding.file))
            .unwrap()
            .lines()
            .nth(finding.line - 1)
            .unwrap_or("")
            .to_string();
        assert!(
            line.contains("uses: actions/checkout@v4"),
            "{line} for {}",
            finding.file
        );
    }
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
        RULE_ID,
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
    assert!(check_with_files(Path::new("."), &enabled_config(), &[])
        .unwrap()
        .is_empty());
    let mut config = enabled_config();
    config.rules[0].options = serde_yaml::from_str("nope: true").unwrap();
    let error = check_with_files(Path::new("."), &config, &[]).unwrap_err();
    assert!(error.to_string().contains("invalid options"), "{error}");
    assert!(error.to_string().contains(RULE_ID), "{error}");
}

#[test]
fn ignore_policy_preserves_definite_persisted_write_findings() {
    let (root, config, files) = load_fixture("fail");
    let findings = check_with_files(&root, &config, &files).unwrap();
    for finding in &findings {
        if finding.line == 1 {
            continue;
        }
        let text = std::fs::read_to_string(root.join(&finding.file)).unwrap();
        let line = text.lines().nth(finding.line - 1).unwrap();
        assert!(
            line.contains("uses:")
                && (line.contains("actions/checkout")
                    || line.contains("Actions/Checkout")
                    || line.contains("uses: >-"))
                && !line.trim_start().starts_with("echo"),
            "{}:{} `{line}`",
            finding.file,
            finding.line
        );
    }
    let compact = std::fs::read_to_string(root.join(".github/workflows/compact.yml")).unwrap();
    let shape = std::fs::read_to_string(root.join(".github/workflows/shape.yml")).unwrap();
    let located = |file: &str, job: &str, step: usize| {
        findings
            .iter()
            .find(|finding| {
                finding.file.ends_with(file)
                    && finding.target.as_deref() == Some(job)
                    && step_of(&finding.message) == step
            })
            .unwrap_or_else(|| panic!("missing {file} {job} step {step}"))
            .line
    };
    fn nth_line(text: &str, line: usize) -> &str {
        text.lines().nth(line - 1).expect("line")
    }
    assert!(nth_line(&compact, located("compact.yml", "a", 2)).starts_with("    - uses:"));
    assert!(nth_line(&compact, located("compact.yml", "b", 2)).starts_with("      - uses:"));
    assert_eq!(
        nth_line(&shape, located("shape.yml", "quoted-trap", 2)).trim(),
        "- uses: actions/checkout@v4"
    );
    assert!(nth_line(&shape, located("shape.yml", "folded", 1)).contains("uses: >-"));
    assert_eq!(
        nth_line(&shape, located("shape.yml", "mixed", 2)).trim(),
        "- uses: actions/checkout@v4"
    );
    assert!(
        nth_line(&shape, located("shape.yml", "capitalized", 1)).contains("Actions/Checkout@v4")
    );

    let (root, config, files) = load_fixture("flow");
    let findings = check_with_files(&root, &config, &files).unwrap();
    let flow = std::fs::read_to_string(root.join(".github/workflows/ci.yml")).unwrap();
    assert!(
        findings.iter().any(|finding| {
            !flow
                .lines()
                .nth(finding.line - 1)
                .unwrap()
                .contains("actions/checkout")
        }),
        "the flow finding line is not the uses text"
    );
}

#[test]
fn suppression_directives_hide_file_line_and_next_line() {
    let (root, config, files) = load_fixture("suppression");
    let raw = check_with_files(&root, &config, &files).unwrap();
    assert_eq!(raw.len(), 6, "{raw:?}");
    let findings = crate::codebase::rules::run_filesystem_rules(&root, None).unwrap();
    assert_eq!(findings.len(), 2, "{findings:?}");
    let compact = findings
        .iter()
        .find(|finding| finding.file.ends_with("compact.yml"))
        .unwrap();
    let text = std::fs::read_to_string(root.join(".github/workflows/compact.yml")).unwrap();
    let line = text.lines().nth(compact.line - 1).unwrap();
    assert!(line.contains("uses: actions/checkout@v4"), "{line}");
    assert!(!line.trim_start().starts_with("echo"), "{line}");
}

#[test]
fn saved_fixture_keeps_declared_bounds_and_optional_unspecified_assumptions() {
    let (root, config, files) = load_fixture("assume-unspecified");
    let findings = check_with_files(&root, &config, &files).unwrap();
    assert_eq!(
        finding_ids(&findings),
        vec![
            "callable-write.yml:build".to_string(),
            "callable.yml:build".to_string(),
            "missing.yml:build".to_string(),
            "suppressed.yml:build".to_string(),
            "write.yml:build".to_string(),
        ]
    );
    assert_checkout_lines(&root, &findings);
    for finding in &findings {
        if finding.file.ends_with("write.yml") {
            assert!(finding
                .message
                .contains("workflow permissions grant contents: write"));
            assert!(!finding.message.contains("assumeWriteWhenUnspecified"));
        } else {
            assert!(finding.message.contains("assumeWriteWhenUnspecified"));
        }
    }

    let off = saved_config(&root, ".no-mistakes.off.yml");
    let off_findings = check_with_files(&root, &off, &files).unwrap();
    assert_checkout_lines(&root, &off_findings);

    let filtered =
        crate::codebase::rules::run_filesystem_rules(&root, Some(&root.join(".no-mistakes.yml")))
            .unwrap();
    assert!(filtered
        .iter()
        .all(|finding| !finding.file.ends_with("suppressed.yml")));
    assert_eq!(filtered.len() + 1, findings.len());

    let filtered_off = crate::codebase::rules::run_filesystem_rules(
        &root,
        Some(&root.join(".no-mistakes.off.yml")),
    )
    .unwrap();
    assert_eq!(finding_ids(&filtered_off), finding_ids(&off_findings));
}

#[test]
fn checkout_uses_variants_are_classified_from_saved_workflow() {
    let root = fixture_root("3304-uses");
    let config = saved_config(&root, ".no-mistakes.yml");
    let files = vec![root.join(".github/workflows/ci.yml")];
    let findings = check_with_files(&root, &config, &files).unwrap();
    assert_eq!(findings.len(), 4, "{findings:?}");
    let mut targets: Vec<_> = findings
        .iter()
        .map(|finding| finding.target.as_deref().unwrap())
        .collect();
    targets.sort_unstable();
    assert_eq!(targets, ["case", "comment", "quoted", "slash"]);
    assert!(findings
        .iter()
        .all(|finding| finding.file == ".github/workflows/ci.yml"));
}

#[test]
fn saved_default_branch_conventions_are_explicit_and_cannot_whitelist_pr_refs() {
    let root = fixture_root("ref-safety");
    for suffix in [
        "empty",
        "expression",
        "heads-empty",
        "pull-root",
        "pull",
        "type",
    ] {
        let name = format!(".no-mistakes.invalid-default-{suffix}.yml");
        let error = check(&root, &saved_config(&root, &name))
            .unwrap_err()
            .to_string();
        assert!(error.contains("defaultBranch"), "{error}");
        if suffix != "type" {
            assert!(
                error.contains("nonempty literal base branch name"),
                "{error}"
            );
        }
    }
}
