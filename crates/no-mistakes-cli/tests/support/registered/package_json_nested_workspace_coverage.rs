use crate::{codebase, config};
use codebase::rules::source_store_for_files;
use config::v2::{
    schema::{RuleDef, RuleScope},
    NoMistakesConfig,
};
use no_mistakes_register_quality::package_config::nested_workspace_coverage::{
    check_with_files_and_sources, workspace, RULE_ID,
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

fn fixture_root(name: &str) -> PathBuf {
    codebase::ts_resolver::normalize_path(
        &Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../test-cases/rules/package-json-nested-workspace-coverage")
            .join(name),
    )
}

fn rule_config(options: &str) -> NoMistakesConfig {
    let mut config = NoMistakesConfig::default();
    config.rules.push(RuleDef {
        rule: RULE_ID.to_string(),
        scope: Some(RuleScope::Repository),
        options: serde_yaml::from_str(options).unwrap(),
        ..Default::default()
    });
    config
}

fn files(root: &Path) -> Vec<PathBuf> {
    let mut paths = Vec::new();
    let app_manifest = root.join("apps/package.json");
    if app_manifest.exists() {
        paths.push(app_manifest);
    }
    if root.join("apps/api/package.json").exists() {
        paths.push(root.join("apps/api/package.json"));
    }
    for package in ["utils", "unused", "signing"] {
        let path = root.join("packages").join(package).join("package.json");
        if path.exists() {
            paths.push(path);
        }
    }
    let deploy_environment = root.join("ts-shared/deploy-environment/package.json");
    if deploy_environment.exists() {
        paths.push(deploy_environment);
    }
    for path in [
        root.join("web/package.json"),
        root.join("web-tools/package.json"),
    ] {
        if path.exists() {
            paths.push(path);
        }
    }
    for path in [
        root.join("lambdas/image/package.json"),
        root.join("lambdas/image/task/package.json"),
    ] {
        if path.exists() {
            paths.push(path);
        }
    }
    paths
}

#[test]
fn invalid_root_globs_fail_closed() {
    let root = fixture_root("valid");
    let error = check_with_files(
        &root,
        &rule_config("roots: ['[']\ndependencyNamePrefixes: ['@shared/']\n"),
        &files(&root),
    )
    .expect_err("invalid root glob must fail");
    assert!(
        error.to_string().contains("error parsing glob")
            || error.to_string().contains("invalid")
            || error.to_string().contains('['),
        "{error:#}"
    );
}

#[test]
fn lossy_package_json_still_finds_workspaces_line() {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join(
        "../../test-cases/rules/package-json-nested-workspace-coverage/invalid-utf8/package.json",
    );
    let sources = source_store_for_files(std::slice::from_ref(&path));
    assert_eq!(workspace::line(&path, &sources), 4);
}
