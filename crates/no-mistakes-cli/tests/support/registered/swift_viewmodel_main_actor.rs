use crate::{codebase, config, test_support};
use codebase::analysis_session::AnalysisSession;
use codebase::rules::source_store_for_files;
use config::v2::{
    schema::{RuleDef, RuleScope},
    NoMistakesConfig,
};
use no_mistakes_register_quality::swift::viewmodel_main_actor::{
    diagnostics_prepared, DEFAULT_MESSAGE, RULE_ID,
};
use no_mistakes_rule_kernel::finding::RuleFinding;
use std::path::{Path, PathBuf};

fn check_with_files(
    root: &Path,
    config: &NoMistakesConfig,
    files: &[PathBuf],
) -> anyhow::Result<Vec<RuleFinding>> {
    let sources = source_store_for_files(files);
    diagnostics_prepared(root, config, files, &sources, None, false).map(|out| out.findings)
}

fn check_with_files_sources_and_deferred_suppression(
    root: &Path,
    config: &NoMistakesConfig,
    files: &[PathBuf],
    sources: &codebase::ts_source::SourceStore,
    defer_suppression: bool,
) -> anyhow::Result<Vec<RuleFinding>> {
    diagnostics_prepared(root, config, files, sources, None, defer_suppression)
        .map(|out| out.findings)
}

fn fixture(name: &str) -> PathBuf {
    codebase::ts_resolver::normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../test-cases/rules/swift-viewmodel-main-actor/fixture")
            .join(name),
    )
}

fn lexical_fixture() -> PathBuf {
    codebase::ts_resolver::normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../fixtures/rules/swift-csharp-lexical-masking"),
    )
}

fn rule_config(yaml: &str) -> NoMistakesConfig {
    NoMistakesConfig {
        rules: vec![RuleDef {
            rule: RULE_ID.to_string(),
            scope: Some(RuleScope::Repository),
            options: serde_yaml::from_str(yaml).unwrap(),
            ..Default::default()
        }],
        ..Default::default()
    }
}

fn run(root: &Path, yaml: &str) -> Vec<RuleFinding> {
    let files = codebase::ts_source::discover_files(root, &[]);
    check_with_files(root, &rule_config(yaml), &files).unwrap()
}

fn run_deferred(root: &Path, yaml: &str, defer: bool) -> Vec<RuleFinding> {
    let files = codebase::ts_source::discover_files(root, &[]);
    let sources = source_store_for_files(&files);
    check_with_files_sources_and_deferred_suppression(
        root,
        &rule_config(yaml),
        &files,
        &sources,
        defer,
    )
    .unwrap()
}

#[test]
fn allow_globs_skip_files() {
    assert!(run(&fixture("fail"), "allow: [\"BrokenViewModel.swift\"]")
        .iter()
        .all(|f| f.file != "BrokenViewModel.swift"));
}

#[test]
fn ignore_non_swift_and_comments() {
    let findings = run(&fixture("fail"), "{}");
    assert!(
        findings.iter().all(|f| f.file.ends_with(".swift")),
        "{findings:?}"
    );
}

#[test]
fn disable_comment_and_custom_message() {
    assert!(run(&fixture("disabled"), "{}").is_empty());
    let findings = run(&fixture("fail"), "message: extra");
    assert!(
        findings
            .iter()
            .any(|f| f.message == format!("{DEFAULT_MESSAGE} extra")),
        "{findings:?}"
    );
    let empty = run(
        &fixture("fail"),
        "message: \"\"\nsuffix: \"\"\nattribute: \"\"",
    );
    assert!(
        empty.iter().all(|f| f.message == DEFAULT_MESSAGE),
        "{empty:?}"
    );
}

#[test]
fn deferred_suppression_keeps_disabled_file() {
    let findings = run_deferred(&fixture("disabled"), "{}", true);
    assert!(
        findings
            .iter()
            .any(|f| f.file.ends_with("DisabledViewModel.swift")),
        "{findings:?}"
    );
}

#[test]
fn custom_suffix_and_attribute() {
    let findings = run(&fixture("custom"), "suffix: Presenter\nattribute: UIActor");
    assert_eq!(findings.len(), 1, "{findings:?}");
    assert_eq!(findings[0].file, "Presenters.swift");
    assert_eq!(findings[0].line, 6);
}

#[test]
fn invalid_allow_glob_errors() {
    let root = fixture("fail");
    let files = codebase::ts_source::discover_files(&root, &[]);
    let error = check_with_files(&root, &rule_config("allow: [\"[\"]"), &files).unwrap_err();
    assert!(
        error
            .to_string()
            .contains("swift-viewmodel-main-actor allow"),
        "{error:#}"
    );
}

#[test]
fn unreadable_selected_source_follows_policy_and_records_gap() {
    let root = test_support::rule_fixture_root("unreadable-selected-files");
    let missing = root.join("Sources/MissingViewModel.swift");
    let allowed = root.join("Sources/AllowedViewModel.swift");
    let latin1 = root.join("Sources/Latin1ViewModel.swift");
    let unselected = root.join("notes/unselected.txt");
    let files = vec![missing.clone(), allowed, latin1, unselected];
    let sources = source_store_for_files(&files);
    let run_policy = |yaml: &str| {
        let mut config = rule_config(yaml);
        config.report_unused_allow_entries = config::v2::DisableDirectivePolicy::Ignore;
        config.rules[0].include = vec!["Sources/*ViewModel*.swift".into()];
        let session = AnalysisSession::disabled();
        let out =
            diagnostics_prepared(&root, &config, &files, &sources, Some(&session), false).unwrap();
        (out, session.check_file_analysis_gaps())
    };
    let (report, report_gaps) = run_policy("allow: [Sources/AllowedViewModel.swift]");
    assert_eq!(report.findings.len(), 1, "{:?}", report.findings);
    assert_eq!(report.findings[0].file, "Sources/MissingViewModel.swift");
    assert_eq!(report.findings[0].target.as_deref(), Some("unanalyzable"));
    assert!(report.findings[0].message.contains("cannot read source"));
    assert!(report.advisories.is_empty());
    assert_eq!(report_gaps, vec![(RULE_ID.to_string(), missing.clone())]);

    let (advise, advise_gaps) =
        run_policy("unanalyzable: advise\nallow: [Sources/AllowedViewModel.swift]");
    assert!(advise.findings.is_empty());
    assert_eq!(advise.advisories, report.findings);
    assert_eq!(advise_gaps, vec![(RULE_ID.to_string(), missing.clone())]);

    let (ignore, ignore_gaps) =
        run_policy("unanalyzable: ignore\nallow: [Sources/AllowedViewModel.swift]");
    assert!(ignore.findings.is_empty() && ignore.advisories.is_empty());
    assert_eq!(ignore_gaps, vec![(RULE_ID.to_string(), missing)]);

    let allowed_missing = [root.join("Sources/MissingViewModel.swift")];
    let allowed_sources = source_store_for_files(&allowed_missing);
    let session = AnalysisSession::disabled();
    let out = diagnostics_prepared(
        &root,
        &rule_config("allow: [Sources/MissingViewModel.swift]"),
        &allowed_missing,
        &allowed_sources,
        Some(&session),
        false,
    )
    .unwrap();
    assert!(out.findings.is_empty() && out.advisories.is_empty());
    assert!(session.check_file_analysis_gaps().is_empty());

    let unselected_only = [root.join("notes/unselected.txt")];
    let unselected_sources = source_store_for_files(&unselected_only);
    let session = AnalysisSession::disabled();
    let out = diagnostics_prepared(
        &root,
        &rule_config("{}"),
        &unselected_only,
        &unselected_sources,
        Some(&session),
        false,
    )
    .unwrap();
    assert!(out.findings.is_empty() && out.advisories.is_empty());
    assert!(session.check_file_analysis_gaps().is_empty());
    assert_eq!(unselected_sources.physical_read_count(), 0);
}

#[test]
fn masks_comments_and_strings_and_uses_the_original_source_for_suppression() {
    let findings = run(&lexical_fixture(), "{}");
    assert_eq!(
        findings
            .iter()
            .map(|finding| (finding.file.as_str(), finding.line))
            .collect::<Vec<_>>(),
        vec![("SwiftViewModel.swift", 13), ("SwiftViewModel.swift", 16)],
        "{findings:#?}"
    );
}

#[test]
fn allow_audit_tracks_overlaps_and_stale_entries() {
    let root = fixture("allow-audit");
    let findings = run_deferred(
        &root,
        "allow: ['dirty.swift', '*dirty.swift', 'clean.swift']",
        false,
    );
    assert_eq!(findings.len(), 1, "{findings:?}");
    assert_eq!(findings[0].rule, "unused-allow-entry");
    assert_eq!(findings[0].target.as_deref(), Some("clean.swift"));
}

#[test]
fn allow_audit_is_silent_when_glob_scope_is_partial() {
    let root = fixture("allow-audit");
    let files = vec![root.join("clean.swift")];
    let inventory = vec![root.join("clean.swift"), root.join("dirty.swift")];
    let sources = source_store_for_files(&inventory);
    let findings = check_with_files_sources_and_deferred_suppression(
        &root,
        &rule_config("allow: ['*.swift']"),
        &files,
        &sources,
        false,
    )
    .unwrap();
    assert!(findings.is_empty(), "{findings:?}");
}

#[test]
fn allow_audit_counts_findings_before_inline_suppression() {
    let findings = run_deferred(
        &fixture("allow-audit"),
        "allow: ['suppressed.swift']",
        false,
    );
    assert!(
        findings
            .iter()
            .all(|finding| finding.rule != "unused-allow-entry"),
        "{findings:?}"
    );
}

#[test]
fn invalid_utf8_still_reports_view_model() {
    let findings = run(&fixture("invalid-utf8"), "{}");
    assert_eq!(
        findings
            .iter()
            .map(|finding| (finding.file.as_str(), finding.line))
            .collect::<Vec<_>>(),
        vec![("ProfileViewModel.swift", 2)],
        "{findings:#?}"
    );
}

#[test]
fn allow_audit_is_silent_for_failed_reads() {
    let root = fixture("allow-audit");
    let files = vec![root.join("missing.swift")];
    let sources = source_store_for_files(&files);
    let findings = check_with_files_sources_and_deferred_suppression(
        &root,
        &rule_config("allow: ['missing.swift']"),
        &files,
        &sources,
        false,
    )
    .unwrap();
    assert!(findings.is_empty(), "{findings:?}");
}
