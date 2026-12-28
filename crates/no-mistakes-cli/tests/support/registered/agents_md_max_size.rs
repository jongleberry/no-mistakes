use crate::{check_runner, codebase, config, test_support};
use codebase::rules::agents_md_max_size::{
    advisories_with_files, advisories_with_files_and_sources, check, RULE_ID,
};
use codebase::rules::{run_filesystem_rules, source_store_for_files, AGENTS_MD_MAX_SIZE};
use codebase::ts_source::{FileInventory, SourceStore};
use config::v2::{
    schema::{RuleDef, RuleScope},
    NoMistakesConfig,
};
use std::path::{Path, PathBuf};
use std::sync::Arc;

fn config_with_rule(yaml: &str) -> NoMistakesConfig {
    let mut config = NoMistakesConfig::default();
    config.rules.push(RuleDef {
        rule: RULE_ID.to_string(),
        scope: Some(RuleScope::Repository),
        options: serde_yaml::from_str(yaml).unwrap(),
        ..Default::default()
    });
    config
}

fn case_root(name: &str) -> PathBuf {
    codebase::ts_resolver::normalize_path(
        &test_support::rule_fixture_root("agents-md-max-size")
            .join("cases")
            .join(name),
    )
}

fn check_prepared(
    root: &Path,
    config: &NoMistakesConfig,
    files: &[PathBuf],
    sources: &SourceStore,
    defer_suppression: bool,
) -> anyhow::Result<Vec<codebase::rules::RuleFinding>> {
    crate::registration::quality::markdown::agents_md_max_size::check_prepared(
        root,
        config,
        files,
        sources,
        defer_suppression,
    )
}

#[test]
fn advisories_report_near_limit_files_without_findings() {
    let root = case_root("advisories-report-near-limit");
    let path = root.join("CLAUDE.md");
    let config = config_with_rule("{maxChars: 20, advisoryCharsRemaining: 10}");
    let files = vec![path];
    let sources = source_store_for_files(&files);

    let findings = check_prepared(&root, &config, &files, &sources, false).unwrap();
    let advisories = advisories_with_files(&root, &config, &files).unwrap();

    assert!(findings.is_empty());
    assert_eq!(advisories.len(), 1);
    assert!(advisories[0].message.contains("11 characters"));
    assert!(advisories[0].message.contains("11 bytes"));
    assert!(advisories[0].message.contains("9 remaining"));
}

#[test]
fn checks_advisories_and_suppressions_share_one_source_read() {
    let root = case_root("checks-advisories-and-suppressions-share-one-source-read");
    let path = root.join("CLAUDE.md");
    let config = config_with_rule("{maxChars: 20, advisoryCharsRemaining: 10}");
    let files = vec![path];
    let sources = source_store_for_files(&files);

    let findings = check_prepared(&root, &config, &files, &sources, false).unwrap();
    let advisories = advisories_with_files_and_sources(&root, &config, &files, &sources).unwrap();

    assert!(findings.is_empty());
    assert_eq!(advisories.len(), 1);
    assert_eq!(sources.physical_read_count(), 1);
}

#[test]
fn prepared_scan_ignores_missing_source_files() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/rules/agents-md-max-size/pass");
    let missing = root.join("missing/AGENTS.md");
    let files = vec![missing];
    let sources = source_store_for_files(&files);
    let findings = check_prepared(
        &root,
        &config_with_rule("{maxChars: 20}"),
        &files,
        &sources,
        false,
    )
    .unwrap();

    assert!(findings.is_empty());
}

#[test]
fn advisories_skip_over_limit_files() {
    let root = case_root("advisories-skip-over-limit-files");
    let path = root.join("CLAUDE.md");
    let config = config_with_rule("{maxChars: 5, advisoryCharsRemaining: 10}");
    let files = vec![path];
    let sources = source_store_for_files(&files);

    let findings = check_prepared(&root, &config, &files, &sources, false).unwrap();
    let advisories = advisories_with_files(&root, &config, &files).unwrap();

    assert_eq!(findings.len(), 1);
    assert!(advisories.is_empty());
}

#[test]
fn advisories_skip_files_outside_threshold() {
    let root = case_root("advisories-skip-files-outside-threshold");
    let path = root.join("CLAUDE.md");
    let config = config_with_rule("{maxChars: 20, advisoryCharsRemaining: 10}");
    let files = vec![path];

    let advisories = advisories_with_files(&root, &config, &files).unwrap();

    assert!(advisories.is_empty());
}

#[test]
fn advisories_skip_unreadable_files() {
    let tmp = tempfile::tempdir().unwrap();
    let path = tmp.path().join("CLAUDE.md");
    let config = config_with_rule("{maxChars: 20, advisoryCharsRemaining: 20}");
    let files = vec![path];

    let advisories = advisories_with_files(tmp.path(), &config, &files).unwrap();

    assert!(advisories.is_empty());
}

#[test]
fn advisories_respect_disable_file_comment() {
    let root = case_root("advisories-respect-disable-file-comment");
    let path = root.join("CLAUDE.md");
    let config = config_with_rule("{maxChars: 100, advisoryCharsRemaining: 100}");
    let files = vec![path];

    let advisories = advisories_with_files(&root, &config, &files).unwrap();

    assert!(advisories.is_empty());
}

#[test]
fn advisories_respect_line_suppressions() {
    let root = case_root("advisories-respect-line-suppressions");
    let path = root.join("CLAUDE.md");
    let config = config_with_rule("{maxChars: 100, advisoryCharsRemaining: 100}");
    let files = vec![path];

    let advisories = advisories_with_files(&root, &config, &files).unwrap();

    assert!(advisories.is_empty());
}

#[test]
fn check_uses_custom_options() {
    let root = case_root("check-uses-custom-options");
    let config = config_with_rule("{maxLines: 5, maxChars: 1000}");
    let findings = check(&root, &config).unwrap();
    assert!(findings.is_empty());
}

#[test]
fn check_uses_custom_filenames() {
    let root = case_root("check-uses-custom-filenames");
    let config = config_with_rule("{maxLines: 2}");
    let findings = check(&root, &config).unwrap();
    assert!(findings.is_empty(), "GEMINI.md not in default set");
    let config2 = config_with_rule("{maxLines: 2, filenames: [\"GEMINI.md\"]}");
    let findings2 = check(&root, &config2).unwrap();
    assert_eq!(findings2.len(), 1);
}

#[test]
fn check_returns_empty_when_no_files() {
    let tmp = tempfile::tempdir().unwrap();
    let config = config_with_rule("{}");
    let findings = check(tmp.path(), &config).unwrap();
    assert!(findings.is_empty());
}

#[test]
fn check_with_files_respects_roots() {
    let root = case_root("check-with-files-respects-roots");
    let sub = root.join("sub");
    let outside = root.join("AGENTS.md");
    let inside = sub.join("AGENTS.md");
    let sub_str = sub.to_str().unwrap();
    let config = config_with_rule(&format!("{{maxLines: 2, roots: [\"{sub_str}\"]}}"));
    let all_files = vec![outside, inside];
    let sources = source_store_for_files(&all_files);
    let findings = check_prepared(&root, &config, &all_files, &sources, false).unwrap();
    assert_eq!(
        findings.len(),
        1,
        "only the file within roots should be flagged"
    );
    assert!(findings[0].file.contains("sub"));
}

#[test]
fn check_with_files_normalizes_relative_roots() {
    let root = case_root("check-with-files-normalizes-relative-roots");
    let sub = root.join("sub");
    let outside = root.join("AGENTS.md");
    let inside = sub.join("AGENTS.md");
    let config = config_with_rule("{maxLines: 2, roots: [\"sub\"]}");
    let all_files = vec![outside, inside];
    let sources = source_store_for_files(&all_files);
    let findings = check_prepared(&root, &config, &all_files, &sources, false).unwrap();
    assert_eq!(findings.len(), 1, "relative root resolves relative to root");
    assert!(findings[0].file.contains("sub"));
}

#[test]
fn check_sorts_findings_deterministically() {
    let root = case_root("check-sorts-findings-deterministically");
    let config = config_with_rule("{maxLines: 1, maxChars: 1}");
    let findings = check(&root, &config).unwrap();
    for i in 1..findings.len() {
        let a = (&findings[i - 1].file, &findings[i - 1].message);
        let b = (&findings[i].file, &findings[i].message);
        assert!(a <= b, "findings not sorted: {:?} > {:?}", a, b);
    }
}

#[test]
fn run_filesystem_rules_executes_agents_md_max_size() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/codebase-analysis/filesystem-rules/fixture/agents-md-max-size");
    let findings = run_filesystem_rules(&root, Some(&root.join(".no-mistakes.yml"))).unwrap();
    assert!(findings
        .iter()
        .any(|finding| finding.rule == AGENTS_MD_MAX_SIZE));
}

#[test]
fn filesystem_entrypoints_match_prepared_inventory_for_agents_md_max_size() {
    for (fixture, config_file, fails) in [("pass", "pass.yml", false), ("fail", "fail.yml", true)] {
        let fixtures = test_support::rule_fixture_root("agents-md-max-size");
        let root = codebase::ts_resolver::normalize_path(&fixtures.join(fixture));
        let config = config::v2::load_v2_config(
            &root,
            Some(&fixtures.parent().unwrap().join("configs").join(config_file)),
        )
        .unwrap();
        let files = codebase::ts_source::discover_files(&root, &config.filesystem.skip_directories);
        assert!(!files.is_empty(), "agents-md-max-size/{fixture} inventory");
        let sources = source_store_for_files(&files);
        let actual = check(&root, &config).unwrap();
        assert_eq!(
            !actual.is_empty(),
            fails,
            "agents-md-max-size/{fixture}: {actual:?}"
        );
        let expected = check_prepared(&root, &config, &files, &sources, false).unwrap();
        assert_eq!(
            serde_json::to_value(&actual).unwrap(),
            serde_json::to_value(expected).unwrap(),
            "agents-md-max-size/{fixture}"
        );
    }
}

#[test]
fn advisory_option_errors_survive_both_suppression_modes() {
    let root = Path::new("/repo");
    let sources = SourceStore::new(Arc::new(FileInventory::from_paths(&[])));
    let mut config = NoMistakesConfig::default();
    config.rules.push(RuleDef {
        rule: AGENTS_MD_MAX_SIZE.into(),
        scope: Some(RuleScope::Repository),
        options: serde_yaml::from_str("{ maxLines: invalid }").unwrap(),
        ..Default::default()
    });
    for include_suppressed in [false, true] {
        let empty = advisories_with_files_and_sources(root, &config, &[], &sources);
        let err = if include_suppressed {
            codebase::rules::agents_md_max_size::advisories_with_files_sources_and_deferred_suppression(
                root, &config, &[], &sources,
            )
        } else {
            empty
        }
        .unwrap_err();
        let message = format!("{err:#}");
        assert!(message.contains("agents-md-max-size"), "{message}");
        assert!(message.contains("options.maxLines"), "{message}");
    }
}

#[test]
fn run_all_includes_filesystem_rule_advisories() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/rules/agents-md-max-size/fixture/advisory");
    let config = root.join(".no-mistakes.yml");

    let results =
        check_runner::run_all_with_evidence(root, Some(config), None, false, false).unwrap();

    assert!(results.rules.is_empty());
    assert!(results.advisories.iter().any(|finding| {
        finding.rule == AGENTS_MD_MAX_SIZE
            && finding.file == "CLAUDE.md"
            && finding.message.contains("8 remaining")
    }));
}

#[test]
fn nonadopting_low_preserves_a_real_filesystem_finding_and_warns() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/codebase-analysis/rule-analysis-policy/fixture");
    let report = |effort| {
        check_runner::run_all_with_options(
            root.clone(),
            Some("nonadopter-agents.yml".into()),
            None,
            false,
            false,
            check_runner::AnalysisOptions {
                effort,
                include_sql_verdicts: false,
                ..Default::default()
            },
        )
        .unwrap()
    };
    let default = report(None);
    assert_eq!(default.rules.len(), 1, "{:?}", default.rules);
    assert_eq!(default.rules[0].rule, AGENTS_MD_MAX_SIZE);
    let low = report(Some(no_mistakes::config::v2::Effort::Low));
    assert_eq!(low.warnings, ["agents-md-max-size: requested effort low; effective effort max because this rule has no low implementation"]);
    assert!(low.analysis_fallbacks.is_empty());
    let mut default_json = check_runner::json_value(&default);
    let mut low_json = check_runner::json_value(&low);
    default_json.as_object_mut().unwrap().remove("warnings");
    low_json.as_object_mut().unwrap().remove("warnings");
    assert_eq!(low_json, default_json);
}
