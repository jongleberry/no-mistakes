use crate::registration::quality::package_config::exact_versions::{
    check, diagnostics_with_files_and_sources, RULE_ID,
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

fn config_with_options(yaml: &str) -> NoMistakesConfig {
    let mut config = NoMistakesConfig::default();
    config.rules.push(RuleDef {
        rule: RULE_ID.to_string(),
        scope: Some(RuleScope::Repository),
        options: serde_yaml::from_str(yaml).unwrap(),
        ..Default::default()
    });
    config
}

#[test]
fn node_modules_excluded() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join(
        "../../test-cases/rules/package-json-no-exact-versions/fixture/node-modules-excluded",
    );
    let pkg = root.join("node_modules/aa-vendored/package.json");
    let config = config_with_options("{}");
    let findings = check_with_files(&root, &config, &[pkg]).unwrap();
    assert!(findings.is_empty(), "node_modules must be excluded");
}

#[test]
fn node_modules_above_the_root_does_not_exclude_manifests() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join(
        "../../test-cases/rules/package-json-no-exact-versions/fixture/node-modules-excluded/node_modules",
    );
    let pkg = root.join("aa-vendored/package.json");
    let config = config_with_options("{}");
    let findings = check_with_files(&root, &config, &[pkg]).unwrap();
    assert_eq!(findings.len(), 1, "{findings:?}");
    assert_eq!(findings[0].target.as_deref(), Some("aa-vendored-exact"));
}

#[test]
fn check_standalone_produces_no_findings_for_empty_dir() {
    let tmp = tempfile::tempdir().unwrap();
    let config = config_with_options("{}");
    let findings = check(tmp.path(), &config).unwrap();
    assert!(findings.is_empty());
}
