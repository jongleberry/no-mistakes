use crate::registration::quality::package_config::workspace_coverage::{
    diagnostics_with_files_and_sources, RULE_ID,
};
use crate::{codebase, config};
use codebase::rules::source_store_for_files;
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
    diagnostics_with_files_and_sources(root, config, files, &sources, false)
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

fn fixture_root(name: &str) -> PathBuf {
    codebase::ts_resolver::normalize_path(
        &Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../test-cases/rules/package-json-workspace-coverage")
            .join(name),
    )
}

fn rule_config(yaml: &str) -> NoMistakesConfig {
    let mut config = NoMistakesConfig::default();
    config.rules.push(RuleDef {
        rule: RULE_ID.to_string(),
        scope: Some(RuleScope::Repository),
        options: serde_yaml::from_str(yaml).unwrap(),
        ..Default::default()
    });
    config
}

fn files_named(root: &Path, names: &[&str]) -> Vec<PathBuf> {
    names.iter().map(|name| root.join(name)).collect()
}

#[test]
fn stale_allowances_require_checked_files_and_raw_findings() {
    let root = codebase::ts_resolver::normalize_path(
        &Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/rules/unused-allow-other"),
    );
    let cfg = config::v2::load_v2_config(&root, Some(&root.join(".no-mistakes.yml"))).unwrap();
    let files = codebase::ts_source::discover_files(&root, &cfg.filesystem.skip_directories);
    let findings = check_with_files(&root, &cfg, &files).unwrap();
    assert_eq!(findings.len(), 1, "{findings:?}");
    assert_eq!(findings[0].rule, "unused-allow-entry");
    let findings = check_with_files(&root, &cfg, &[]).unwrap();
    assert!(findings.is_empty(), "{findings:?}");
}

#[test]
fn unreadable_manifest_follows_policy_and_skips_stale_allowlist() {
    let utf8_root = fixture_root("invalid-utf8-manifest");
    let utf8_files = files_named(
        &utf8_root,
        &["package.json", "packages/bad-utf8/package.json"],
    );
    let utf8_sources = source_store_for_files(&utf8_files);

    let report = diagnostics_with_files_and_sources(
        &utf8_root,
        &rule_config("packageRoots: [packages]\nrequireNamedPackage: true\n"),
        &utf8_files,
        &utf8_sources,
        false,
    )
    .unwrap();
    assert_eq!(report.findings.len(), 1, "{:?}", report.findings);
    assert_eq!(report.findings[0].file, "packages/bad-utf8/package.json");
    assert_eq!(report.findings[0].line, 1);
    assert_eq!(report.findings[0].target.as_deref(), Some("unanalyzable"));
    assert!(report.findings[0]
        .message
        .contains("cannot be parsed as JSON, so its `name` field is not checked"));
    assert!(report.advisories.is_empty());

    let advise = diagnostics_with_files_and_sources(
        &utf8_root,
        &rule_config("packageRoots: [packages]\nrequireNamedPackage: true\nunanalyzable: advise\n"),
        &utf8_files,
        &utf8_sources,
        false,
    )
    .unwrap();
    assert!(advise.findings.is_empty(), "{:?}", advise.findings);
    assert_eq!(advise.advisories, report.findings);

    let ignore = diagnostics_with_files_and_sources(
        &utf8_root,
        &rule_config("packageRoots: [packages]\nrequireNamedPackage: true\nunanalyzable: ignore\n"),
        &utf8_files,
        &utf8_sources,
        false,
    )
    .unwrap();
    assert!(ignore.findings.is_empty() && ignore.advisories.is_empty());

    let mut allow_utf8 = rule_config(
        "packageRoots: [packages]\nrequireNamedPackage: true\nallowlist: [packages/bad-utf8/package.json]\n",
    );
    allow_utf8.report_unused_allow_entries = config::v2::DisableDirectivePolicy::Report;
    let allowed = diagnostics_with_files_and_sources(
        &utf8_root,
        &allow_utf8,
        &utf8_files,
        &utf8_sources,
        false,
    )
    .unwrap();
    assert!(allowed.findings.is_empty() && allowed.advisories.is_empty());

    let covered_root = fixture_root("invalid-package-json-covered");
    let deleted_files = files_named(
        &covered_root,
        &[
            "package.json",
            "packages/deleted/package.json",
            "packages/healthy/package.json",
        ],
    );
    let deleted_sources = source_store_for_files(&deleted_files);
    let mut allow_deleted = rule_config(
        "packageRoots: [packages]\nrequireNamedPackage: true\nallowlist: [packages/deleted/package.json]\n",
    );
    allow_deleted.report_unused_allow_entries = config::v2::DisableDirectivePolicy::Report;
    let deleted = diagnostics_with_files_and_sources(
        &covered_root,
        &allow_deleted,
        &deleted_files,
        &deleted_sources,
        false,
    )
    .unwrap();
    assert!(deleted.findings.is_empty(), "{:?}", deleted.findings);
    assert!(deleted.advisories.is_empty(), "{:?}", deleted.advisories);
}

#[test]
fn configured_message_preserves_rule_finding_text() {
    let root = fixture_root("invalid-package-json-uncovered");
    let files = files_named(
        &root,
        &[
            "package.json",
            "packages/bad/package.json",
            "packages/healthy/package.json",
        ],
    );
    let sources = source_store_for_files(&files);
    let mut cfg = rule_config("packageRoots: [packages]\nrequireNamedPackage: true\n");
    let custom = "Custom workspace coverage guidance.";
    cfg.rules[0].message = Some(custom.to_string());

    let diagnostics =
        diagnostics_with_files_and_sources(&root, &cfg, &files, &sources, false).unwrap();
    let deferred =
        check_with_files_sources_and_deferred_suppression(&root, &cfg, &files, &sources, false)
            .unwrap();
    for findings in [&diagnostics.findings, &deferred] {
        assert_eq!(findings.len(), 2, "{findings:?}");
        assert!(
            findings
                .iter()
                .all(|f| f.message.starts_with(custom) && f.message != custom),
            "{findings:?}"
        );
        assert!(
            findings
                .iter()
                .any(|f| f.target.as_deref() == Some("packages/bad")
                    && f.message.contains("package directory is not covered")),
            "{findings:?}"
        );
        assert!(
            findings
                .iter()
                .any(|f| f.target.as_deref() == Some("unanalyzable")
                    && f.message.contains("cannot be parsed as JSON")),
            "{findings:?}"
        );
    }
    assert!(diagnostics.advisories.is_empty());
}

#[test]
fn absent_outside_package_is_reported_unmatched() {
    let root = fixture_root("scoped-app");
    let mut narrowed = rule_config("packageRoots: [packages]\n");
    narrowed.rules[0].include = vec!["packages/**".to_string(), "pnpm-workspace.yaml".to_string()];
    let without_app = files_named(&root, &["pnpm-workspace.yaml", "packages/api/package.json"]);
    let missing = check_with_files(&root, &narrowed, &without_app).unwrap();
    assert!(
        missing
            .iter()
            .any(|finding| finding.message.contains("apps/*")),
        "{missing:?}"
    );
}

#[test]
fn invalid_workspace_globs_fail_the_check() {
    let root = fixture_root("invalid-glob");
    let error = check_with_files(
        &root,
        &rule_config("packageRoots: [packages]\n"),
        &files_named(&root, &["pnpm-workspace.yaml", "packages/api/package.json"]),
    )
    .unwrap_err();
    assert!(!error.to_string().is_empty());
}

#[test]
fn invalid_packages_field_fails_the_check() {
    let root = fixture_root("invalid-packages");
    let error = check_with_files(
        &root,
        &rule_config("packageRoots: [packages]\n"),
        &files_named(&root, &["pnpm-workspace.yaml", "packages/api/package.json"]),
    )
    .unwrap_err();
    assert!(error
        .to_string()
        .contains("packages field must be a list of strings"));
}
