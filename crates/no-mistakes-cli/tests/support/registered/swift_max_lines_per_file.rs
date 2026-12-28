use crate::registration::quality::swift::max_lines_per_file::prepared::{
    self, is_test_file, PreparedRule, DEFAULT_SRC_MAX, DEFAULT_TEST_MAX, DEFAULT_TEST_ROOTS,
};
use crate::registration::quality::swift::max_lines_per_file::{
    check, diagnostics_with_files_and_sources, RULE_ID,
};
use crate::{codebase, config};
use codebase::rules::{path_filter::GlobMatcher, run_filesystem_rules, source_store_for_files};
use config::v2::{
    schema::{RuleDef, RuleScope},
    NoMistakesConfig,
};
use no_mistakes_rule_kernel::finding::RuleFinding;
use std::path::{Path, PathBuf};

fn check_with_files(
    root: &Path,
    config: &NoMistakesConfig,
    files: &[PathBuf],
) -> anyhow::Result<Vec<RuleFinding>> {
    let sources = source_store_for_files(files);
    check_with_files_and_sources(root, config, files, &sources)
}

fn check_with_files_and_sources(
    root: &Path,
    config: &NoMistakesConfig,
    files: &[PathBuf],
    sources: &codebase::ts_source::SourceStore,
) -> anyhow::Result<Vec<RuleFinding>> {
    diagnostics_with_files_and_sources(root, config, files, sources, false)
        .map(|output| output.findings)
}

fn check_with_files_sources_and_deferred_suppression(
    root: &Path,
    config: &NoMistakesConfig,
    files: &[PathBuf],
    sources: &codebase::ts_source::SourceStore,
    defer_suppression: bool,
) -> anyhow::Result<Vec<RuleFinding>> {
    diagnostics_with_files_and_sources(root, config, files, sources, defer_suppression)
        .map(|output| output.findings)
}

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

fn fixture(path: &str) -> PathBuf {
    codebase::ts_resolver::normalize_path(
        &Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../test-cases/rules/swift-max-lines-per-file/fixture")
            .join(path),
    )
}

fn default_test_roots() -> GlobMatcher {
    GlobMatcher::new(
        &DEFAULT_TEST_ROOTS
            .iter()
            .map(|pattern| (*pattern).to_string())
            .collect::<Vec<_>>(),
        "testRoots",
    )
    .unwrap()
}

#[test]
fn is_test_file_matches_default_swift_test_roots() {
    let matcher = default_test_roots();
    for path in [
        "/project/Tests/OrderTests.swift",
        "/project/Packages/Core/Tests/CoreTests/OrderTests.swift",
        "/project/src/tests/Helper.swift",
        "/project/tests/Helper.swift",
        "/project/OrderAppTests/OrderTests.swift",
    ] {
        assert!(
            is_test_file(Path::new("/project"), Path::new(path), &matcher),
            "{path}"
        );
    }
    for path in [
        "/project/Sources/OrderService.swift",
        "/project/Sources/OrderTests.swift",
        "/project/Sources/Tests.swift",
    ] {
        assert!(
            !is_test_file(Path::new("/project"), Path::new(path), &matcher),
            "{path}"
        );
    }
}

#[test]
fn custom_test_roots_replace_defaults() {
    let matcher = GlobMatcher::new(&["**/Specs/**".to_string()], "testRoots").unwrap();
    assert!(is_test_file(
        Path::new("/project"),
        Path::new("/project/Specs/BillingSpec.swift"),
        &matcher
    ));
    assert!(!is_test_file(
        Path::new("/project"),
        Path::new("/project/Tests/OrderTests.swift"),
        &matcher
    ));
}

#[test]
fn default_limits_match_rust_and_csharp_max_lines() {
    assert_eq!(DEFAULT_SRC_MAX, 200);
    assert_eq!(DEFAULT_TEST_MAX, 500);
}

#[test]
fn check_rejects_invalid_globs() {
    let root = fixture("pass");
    for (yaml, expected) in [
        ("{excludes: [\"[\"]}", "swift-max-lines-per-file excludes"),
        ("{allow: [\"[\"]}", "swift-max-lines-per-file allow"),
        ("{testRoots: [\"[\"]}", "swift-max-lines-per-file testRoots"),
    ] {
        let error = check(&root, &config_with_rule(yaml))
            .unwrap_err()
            .to_string();
        assert!(error.contains(expected), "{error}");
    }
}

#[test]
fn check_unconfigured_returns_empty() {
    let root = fixture("fail");
    assert!(check(&root, &NoMistakesConfig::default())
        .unwrap()
        .is_empty());
}

#[test]
fn check_respects_disable_file_and_deferred_suppression() {
    let root = fixture("fail");
    let findings = check(&root, &config_with_rule("{srcMax: 3}")).unwrap();
    assert!(findings.iter().all(|f| f.file != "Suppressed.swift"));

    let files = vec![root.join("Suppressed.swift")];
    let sources = source_store_for_files(&files);
    let deferred = check_with_files_sources_and_deferred_suppression(
        &root,
        &config_with_rule("{srcMax: 3}"),
        &files,
        &sources,
        true,
    )
    .unwrap();
    assert_eq!(deferred.len(), 1);
    assert_eq!(deferred[0].file, "Suppressed.swift");
}

#[test]
fn check_with_files_and_sources_reads_once_and_reports_missing() {
    let root = fixture("fail");
    let files = vec![root.join("OverLimit.swift")];
    let sources = source_store_for_files(&files);
    let findings =
        check_with_files_and_sources(&root, &config_with_rule("{srcMax: 3}"), &files, &sources)
            .unwrap();
    assert_eq!(findings.len(), 1);
    assert_eq!(sources.physical_read_count(), 1);

    let missing = vec![root.join("Missing.swift")];
    let missing_sources = source_store_for_files(&missing);
    let missing_findings = check_with_files_and_sources(
        &root,
        &config_with_rule("{srcMax: 3}"),
        &missing,
        &missing_sources,
    )
    .unwrap();
    assert_eq!(missing_findings.len(), 1);
    assert_eq!(missing_findings[0].target.as_deref(), Some("unanalyzable"));
    assert_eq!(missing_sources.physical_read_count(), 1);
}

#[test]
fn check_with_files_allows_globs_and_respects_per_application_options() {
    let root = fixture("fail");
    let mut config = NoMistakesConfig::default();
    config.rules.push(RuleDef {
        rule: RULE_ID.to_string(),
        scope: Some(RuleScope::Repository),
        options: serde_yaml::from_str("{srcMax: 100, roots: [\"sub\"]}").unwrap(),
        ..Default::default()
    });
    config.rules.push(RuleDef {
        rule: RULE_ID.to_string(),
        scope: Some(RuleScope::Repository),
        options: serde_yaml::from_str("{srcMax: 3, roots: [\"sub\"]}").unwrap(),
        ..Default::default()
    });
    let findings = check_with_files(
        &root,
        &config,
        &[
            root.join("OverLimit.swift"),
            root.join("sub/NestedOverLimit.swift"),
        ],
    )
    .unwrap();
    assert_eq!(findings.len(), 1);
    assert_eq!(findings[0].file, "sub/NestedOverLimit.swift");
    assert!(findings[0].message.contains("max 3"));

    let allowed = check(
        &root,
        &config_with_rule(
            "{srcMax: 3, allow: [\"AllowedLegacy.swift\"], excludes: [\"Generated/**\"]}",
        ),
    )
    .unwrap();
    assert!(allowed.iter().all(|f| f.file != "AllowedLegacy.swift"));
    assert!(allowed.iter().all(|f| f.file != "Generated/Schema.swift"));
}

#[test]
fn check_syntax_error_reports_unanalyzable_and_allow_can_suppress_missing() {
    let root = fixture("syntax-error");
    let findings = check(&root, &config_with_rule("{srcMax: 3}")).unwrap();
    let broken = findings
        .iter()
        .find(|f| f.file == "Broken.swift")
        .expect("Broken.swift must be reported");
    assert_eq!(broken.target.as_deref(), Some("unanalyzable"));
    assert!(findings.iter().all(|f| f.file != "SuppressedBroken.swift"));

    let missing = vec![root.join("Missing.swift")];
    let sources = source_store_for_files(&missing);
    let suppressed = check_with_files_and_sources(
        &root,
        &config_with_rule("{srcMax: 3, allow: [\"Missing.swift\"]}"),
        &missing,
        &sources,
    )
    .unwrap();
    assert!(suppressed.is_empty());
}

#[test]
fn prepared_rule_uses_target_roots_when_option_roots_omitted() {
    let prepared = PreparedRule::new(
        &prepared::Options::default(),
        Path::new("/repo"),
        &[PathBuf::from("/repo/Packages/Core")],
    )
    .unwrap();
    assert_eq!(prepared.roots, vec![PathBuf::from("/repo/Packages/Core")]);
}

#[test]
fn run_filesystem_rules_executes_swift_max_lines_per_file() {
    let root = codebase::ts_resolver::normalize_path(
        &Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../test-cases/rules/swift-max-lines-per-file/fixture/fail"),
    );
    let findings = run_filesystem_rules(&root, Some(&root.join(".no-mistakes.yml"))).unwrap();
    assert!(findings.iter().any(|finding| finding.rule == RULE_ID));
}
