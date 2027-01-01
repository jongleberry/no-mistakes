use super::super::{check_with_files, RULE_ID};
use super::load;
use no_mistakes_core::codebase::ts_source::{FileInventory, SourceStore};
use no_mistakes_core::config::v2::{
    schema::{RuleDef, RuleScope},
    NoMistakesConfig,
};
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::sync::Arc;

#[test]
fn sgconfig_upgrades_a_rule_file_before_that_file_is_parsed() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/rules/ast-grep-ignore-freshness/fixture/listed-with-config");
    let tracked = [
        "packages/widgets/rules/orders.yml",
        "packages/widgets/sgconfig.yml",
        "packages/widgets/src/items.ts",
        "src/orders.ts",
    ];
    let tracked_owned: Vec<String> = tracked.iter().map(|item| (*item).to_string()).collect();
    let tracked_set: BTreeSet<&str> = tracked.iter().copied().collect();
    let files = vec![
        "packages/widgets/sgconfig.yml".to_string(),
        "packages/widgets/rules".to_string(),
    ];
    let paths: Vec<_> = tracked.iter().map(|path| root.join(path)).collect();
    let sources = SourceStore::new(Arc::new(FileInventory::from_paths(&paths)));
    let loaded = load(&root, &files, &tracked_owned, &tracked_set, &sources);
    assert!(loaded.findings.is_empty());
    let orders = loaded
        .parsed
        .iter()
        .find(|config| config.relative == "packages/widgets/rules/orders.yml")
        .expect("orders rule");
    assert_eq!(orders.project, "packages/widgets");
}

#[test]
fn root_sgconfig_preserves_empty_project_when_referenced_rule_fails_to_parse() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/rules/ast-grep-ignore-freshness/fixture/tracked");
    let tracked = ["sgconfig.yml", "rules/broken.yml"];
    let tracked_owned: Vec<String> = tracked.iter().map(|item| (*item).to_string()).collect();
    let tracked_set: BTreeSet<&str> = tracked.iter().copied().collect();
    let files = vec!["sgconfig.yml".to_string()];
    let paths: Vec<_> = tracked.iter().map(|path| root.join(path)).collect();
    let sources = SourceStore::new(Arc::new(FileInventory::from_paths(&paths)));
    let loaded = load(&root, &files, &tracked_owned, &tracked_set, &sources);
    assert!(
        loaded.broken_projects.contains(""),
        "{:?}",
        loaded.broken_projects
    );
    assert!(
        !loaded.broken_projects.contains("rules"),
        "{:?}",
        loaded.broken_projects
    );
}

#[test]
fn broken_yaml_suppresses_unknown_source_comment_findings_and_invalid_globs_error() {
    let root = no_mistakes_core::codebase::ts_resolver::normalize_path(
        &Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../test-cases/rules/ast-grep-ignore-freshness/fixture/tracked"),
    );
    let invalid_glob_config = NoMistakesConfig {
        rules: vec![RuleDef {
            rule: RULE_ID.to_string(),
            scope: Some(RuleScope::Repository),
            options: serde_yaml::from_str("files: [sgconfig.yml]\nsourceInclude: ['[']\n").unwrap(),
            ..Default::default()
        }],
        ..Default::default()
    };
    let all_files = [
        root.join("sgconfig.yml"),
        root.join("rules/bad.yml"),
        root.join("src/items.ts"),
    ];
    let err = check_with_files(&root, &invalid_glob_config, &all_files).unwrap_err();
    assert!(err.to_string().contains("sourceInclude"), "{err}");

    let broken_yaml_config = NoMistakesConfig {
        rules: vec![RuleDef {
            rule: RULE_ID.to_string(),
            scope: Some(RuleScope::Repository),
            options: serde_yaml::from_str("files: [sgconfig.yml]\nsourceInclude: ['src/**']\n")
                .unwrap(),
            ..Default::default()
        }],
        ..Default::default()
    };
    for rule_file in ["rules/repeated-doc.yml", "rules/bad.yml"] {
        let files = [
            root.join("sgconfig.yml"),
            root.join(rule_file),
            root.join("src/items.ts"),
        ];
        let findings = check_with_files(&root, &broken_yaml_config, &files).unwrap();
        assert!(
            findings.iter().any(|f| f.file == rule_file),
            "{findings:#?}"
        );
        assert!(
            !findings
                .iter()
                .any(|f| f.file.starts_with("src/") && f.message.contains("unknown rule")),
            "{findings:#?}"
        );
    }
}
