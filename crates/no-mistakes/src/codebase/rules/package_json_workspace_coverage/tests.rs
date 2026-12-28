use super::*;
use crate::config::v2::{
    schema::{RuleDef, RuleScope},
    NoMistakesConfig,
};
use std::path::Path;

fn fixture_root(name: &str) -> PathBuf {
    crate::codebase::ts_resolver::normalize_path(
        &Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../test-cases/rules/package-json-workspace-coverage")
            .join(name),
    )
}

fn config(yaml: &str) -> NoMistakesConfig {
    let mut config = NoMistakesConfig::default();
    config.rules.push(RuleDef {
        rule: RULE_ID.to_string(),
        scope: Some(RuleScope::Repository),
        options: serde_yaml::from_str(yaml).unwrap(),
        ..Default::default()
    });
    config
}

// Finding cases moved to cli_pkgcfg_snapshot_package_json_workspace_coverage.

fn files_named(root: &Path, names: &[&str]) -> Vec<PathBuf> {
    names.iter().map(|name| root.join(name)).collect()
}

// Sibling modules keep this file under the test line cap.
#[path = "tests_coverage.rs"]
mod tests_coverage;

#[test]
fn stale_allowances_require_checked_files_and_raw_findings() {
    let root = crate::codebase::ts_resolver::normalize_path(
        &std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../fixtures/rules/unused-allow-other"),
    );
    let config: NoMistakesConfig =
        serde_yaml::from_str(&std::fs::read_to_string(root.join(".no-mistakes.yml")).unwrap())
            .unwrap();
    let files =
        crate::codebase::ts_source::discover_files(&root, &config.filesystem.skip_directories);
    let findings = super::check_with_files(&root, &config, &files).unwrap();
    assert_eq!(findings.len(), 1, "{findings:?}");
    assert_eq!(findings[0].rule, "unused-allow-entry");
    let findings = super::check_with_files(&root, &config, &[]).unwrap();
    assert!(findings.is_empty(), "{findings:?}");
}

#[test]
fn unreadable_manifest_follows_policy_and_skips_stale_allowlist() {
    let utf8_root = fixture_root("invalid-utf8-manifest");
    let utf8_files = files_named(
        &utf8_root,
        &["package.json", "packages/bad-utf8/package.json"],
    );
    let utf8_sources = super::super::source_store_for_files(&utf8_files);

    let report = super::diagnostics_with_files_and_sources(
        &utf8_root,
        &config("packageRoots: [packages]\nrequireNamedPackage: true\n"),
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

    let advise = super::diagnostics_with_files_and_sources(
        &utf8_root,
        &config("packageRoots: [packages]\nrequireNamedPackage: true\nunanalyzable: advise\n"),
        &utf8_files,
        &utf8_sources,
        false,
    )
    .unwrap();
    assert!(advise.findings.is_empty(), "{:?}", advise.findings);
    assert_eq!(advise.advisories, report.findings);

    let ignore = super::diagnostics_with_files_and_sources(
        &utf8_root,
        &config("packageRoots: [packages]\nrequireNamedPackage: true\nunanalyzable: ignore\n"),
        &utf8_files,
        &utf8_sources,
        false,
    )
    .unwrap();
    assert!(ignore.findings.is_empty() && ignore.advisories.is_empty());

    let mut allow_utf8 = config(
        "packageRoots: [packages]\nrequireNamedPackage: true\nallowlist: [packages/bad-utf8/package.json]\n",
    );
    allow_utf8.report_unused_allow_entries = crate::config::v2::DisableDirectivePolicy::Report;
    let allowed = super::diagnostics_with_files_and_sources(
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
    let deleted_sources = super::super::source_store_for_files(&deleted_files);
    let mut allow_deleted = config(
        "packageRoots: [packages]\nrequireNamedPackage: true\nallowlist: [packages/deleted/package.json]\n",
    );
    allow_deleted.report_unused_allow_entries = crate::config::v2::DisableDirectivePolicy::Report;
    let deleted = super::diagnostics_with_files_and_sources(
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
    let sources = super::super::source_store_for_files(&files);
    let mut cfg = config("packageRoots: [packages]\nrequireNamedPackage: true\n");
    let custom = "Custom workspace coverage guidance.";
    cfg.rules[0].message = Some(custom.to_string());

    let diagnostics =
        super::diagnostics_with_files_and_sources(&root, &cfg, &files, &sources, false).unwrap();
    let deferred = super::check_with_files_sources_and_deferred_suppression(
        &root, &cfg, &files, &sources, false,
    )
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
