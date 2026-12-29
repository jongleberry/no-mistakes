use crate::registration::quality::package_config::registry_only::{
    check, diagnostics_with_files_and_sources, scan::check_package_json_with_sources, Options,
    RULE_ID,
};
use crate::{codebase, config};
use codebase::rules::{manifest_analysis::ClassifiedFinding, source_store_for_files};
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

fn check_package_json(path: &Path, root: &Path) -> Vec<RuleFinding> {
    let sources = source_store_for_files(&[path.to_path_buf()]);
    check_package_json_with_sources(path, root, &sources)
        .into_iter()
        .map(ClassifiedFinding::into_public)
        .collect()
}

fn fixture(path: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/rules/package-json-registry-only/fixture")
        .join(path)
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
    let root = fixture("node-modules-excluded");
    let pkg = root.join("node_modules/some-pkg/package.json");
    let config = config_with_options("{}");
    let files = vec![pkg];
    let findings = check_with_files(&root, &config, &files).unwrap();
    assert!(findings.is_empty(), "node_modules must be excluded");
}

#[test]
fn check_standalone_produces_no_findings_for_empty_dir() {
    let tmp = tempfile::tempdir().unwrap();
    let config = config_with_options("{}");
    let findings = check(tmp.path(), &config).unwrap();
    assert!(findings.is_empty());
}

#[test]
fn absolute_scope_path_is_supported() {
    let root = fixture("absolute-scope");
    let pkg_dir = root.join("a");
    let abs_scope = pkg_dir.to_string_lossy().to_string();
    let config = config_with_options(&format!("scopes:\n  - {abs_scope}\n"));
    let files = vec![pkg_dir.join("package.json")];
    let findings = check_with_files(&root, &config, &files).unwrap();
    assert_eq!(
        findings.len(),
        1,
        "absolute scope should include the package"
    );
}

#[test]
fn absolute_lockfile_path_is_resolved_correctly() {
    let root = fixture("lockfile-integrity");
    let lockfile = root.join("pnpm-lock.yaml");
    let abs_path = lockfile.to_string_lossy().to_string();
    let config = config_with_options(&format!("lockfile: {abs_path}"));
    let findings = check_with_files(&root, &config, &[]).unwrap();
    assert!(
        findings.is_empty(),
        "registry-only lockfile with absolute path should pass"
    );
}

#[test]
fn lockfile_format_requires_lockfile_option() {
    let opts: Options = serde_yaml::from_str("lockfileFormat: bun").unwrap();
    assert!(opts.validate().is_err());
    let valid: Options =
        serde_yaml::from_str("lockfile: custom.lock\nlockfileFormat: bun").unwrap();
    assert!(valid.validate().is_ok());
}

#[test]
fn unreadable_package_json_is_unanalyzable() {
    let root = fixture("missing-input");
    let findings = check_package_json(&root.join("missing/package.json"), &root);
    assert_eq!(findings.len(), 1);
    assert_eq!(findings[0].target.as_deref(), Some("unanalyzable"));
}

#[test]
fn configured_lockfile_reads_each_selected_project_once() {
    let root = fixture("project-lockfile-scope");
    let files = [
        root.join("web/package.json"),
        root.join("admin/package.json"),
    ];
    let sources = source_store_for_files(&files);
    for name in ["both-projects.yml", "web-only.yml", "excluded-admin.yml"] {
        let mut config = config::v2::load_v2_config(&root, Some(&root.join(name))).unwrap();
        for policy in ["report", "advise", "ignore"] {
            config.rules[0].options =
                serde_yaml::from_str(&format!("lockfile: pnpm-lock.yaml\nunanalyzable: {policy}"))
                    .unwrap();
            diagnostics_with_files_and_sources(&root, &config, &files, &sources, false).unwrap();
        }
    }
    assert_eq!(sources.physical_read_count(), 4);
}
