use super::*;
use crate::config::v2::{
    schema::{RuleDef, RuleScope},
    NoMistakesConfig,
};
use std::path::Path;

// Output cases moved to the cli_pkgcfg_snapshot modules.

fn config() -> NoMistakesConfig {
    let mut config = NoMistakesConfig::default();
    config.rules.push(RuleDef {
        rule: RULE_ID.to_string(),
        scope: Some(RuleScope::Repository),
        ..Default::default()
    });
    config
}

fn fixture_root(scenario: &str) -> PathBuf {
    crate::codebase::ts_resolver::normalize_path(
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
    let findings = check_with_files(&root, &config(), &files).unwrap();
    assert_eq!(findings.len(), 2, "{findings:?}");
    assert!(findings
        .iter()
        .all(|finding| finding.target.as_deref() == Some("unanalyzable")));
}

#[path = "tests/include_inputs.rs"]
mod include_inputs;

#[test]
fn reports_unreadable_root_workspace_when_yaml_selected_and_skips_when_only_package_json() {
    let base = crate::codebase::ts_resolver::normalize_path(
        &Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../test-cases/rules/pnpm-overrides-ban/unreadable-root-workspace"),
    );
    let root = base.join("fixture");
    let overrides = root.join("config/overrides.yaml");
    let findings = check_with_files(&root, &config(), std::slice::from_ref(&overrides)).unwrap();
    assert_eq!(findings.len(), 1, "{findings:?}");
    assert_eq!(findings[0].file, "pnpm-workspace.yaml");
    assert_eq!(findings[0].target.as_deref(), Some("unanalyzable"));

    let missing_root = root.join("config");
    let empty = check_with_files(&missing_root, &config(), std::slice::from_ref(&overrides)).unwrap();
    assert!(empty.is_empty(), "{empty:?}");

    let pkg_only = vec![root.join("package.json")];
    let skipped = check_with_files(&root, &config(), &pkg_only).unwrap();
    assert!(skipped.is_empty(), "{skipped:?}");

    let clean = base.join("clean");
    let clean_overrides = clean.join("config/overrides.yaml");
    let clean_findings =
        check_with_files(&clean, &config(), std::slice::from_ref(&clean_overrides)).unwrap();
    assert_eq!(clean_findings.len(), 1, "{clean_findings:?}");
    assert_eq!(clean_findings[0].file, "config/overrides.yaml");
    assert_ne!(clean_findings[0].target.as_deref(), Some("unanalyzable"));
}
