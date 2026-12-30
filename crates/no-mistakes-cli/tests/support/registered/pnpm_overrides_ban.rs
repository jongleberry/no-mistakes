use crate::{codebase, config};
use codebase::rules::source_store_for_files;
use config::v2::{
    schema::{RuleDef, RuleScope},
    NoMistakesConfig,
};
use no_mistakes_register_quality::package_config::pnpm_overrides_ban::{
    diagnostics_with_files_and_sources, included, unavailable_includes, RULE_ID,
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

fn rule_config() -> NoMistakesConfig {
    let mut config = NoMistakesConfig::default();
    config.rules.push(RuleDef {
        rule: RULE_ID.to_string(),
        scope: Some(RuleScope::Repository),
        ..Default::default()
    });
    config
}

fn fixture_root(scenario: &str) -> PathBuf {
    codebase::ts_resolver::normalize_path(
        &Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../test-cases/rules/pnpm-overrides-ban/fixture")
            .join(scenario),
    )
}

#[test]
fn reports_unreadable_workspace_and_invalid_json() {
    let root = fixture_root("unanalyzable");
    let files = vec![
        root.join("pnpm-workspace.yaml"),
        root.join("packages/broken/package.json"),
    ];
    let findings = check_with_files(&root, &rule_config(), &files).unwrap();
    assert_eq!(findings.len(), 2, "{findings:?}");
    assert!(findings
        .iter()
        .all(|finding| finding.target.as_deref() == Some("unanalyzable")));
}

#[test]
fn include_helpers_leave_root_parse_errors_and_nonlocal_sources_to_the_resolver() {
    let root = fixture_root("unanalyzable-includes");
    let malformed = fixture_root("malformed-workspace").join("pnpm-workspace.yaml");
    let unsupported = root.join("unsupported-sources.yaml");
    let sources = source_store_for_files(&[malformed.clone(), unsupported.clone()]);
    for path in [&malformed, &unsupported] {
        let text = sources.read_path(path).unwrap();
        let (findings, failures) = unavailable_includes::collect(&root, &text, &sources, &[]);
        assert!(findings.is_empty());
        assert!(failures.is_empty());
        assert!(included::included_override_findings(&root, path, &text, &sources, &[]).is_empty());
    }
    assert_eq!(sources.physical_read_count(), 2);
}

#[test]
fn reports_unreadable_root_workspace_when_yaml_selected_and_skips_when_only_package_json() {
    let base = codebase::ts_resolver::normalize_path(
        &Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../test-cases/rules/pnpm-overrides-ban/unreadable-root-workspace"),
    );
    let root = base.join("fixture");
    let overrides = root.join("config/overrides.yaml");
    let findings =
        check_with_files(&root, &rule_config(), std::slice::from_ref(&overrides)).unwrap();
    assert_eq!(findings.len(), 1, "{findings:?}");
    assert_eq!(findings[0].file, "pnpm-workspace.yaml");
    assert_eq!(findings[0].target.as_deref(), Some("unanalyzable"));

    let missing_root = root.join("config");
    let empty = check_with_files(
        &missing_root,
        &rule_config(),
        std::slice::from_ref(&overrides),
    )
    .unwrap();
    assert!(empty.is_empty(), "{empty:?}");

    let pkg_only = vec![root.join("package.json")];
    let skipped = check_with_files(&root, &rule_config(), &pkg_only).unwrap();
    assert!(skipped.is_empty(), "{skipped:?}");

    let clean = base.join("clean");
    let clean_overrides = clean.join("config/overrides.yaml");
    let clean_findings = check_with_files(
        &clean,
        &rule_config(),
        std::slice::from_ref(&clean_overrides),
    )
    .unwrap();
    assert_eq!(clean_findings.len(), 1, "{clean_findings:?}");
    assert_eq!(clean_findings[0].file, "config/overrides.yaml");
    assert_ne!(clean_findings[0].target.as_deref(), Some("unanalyzable"));
}
