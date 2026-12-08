use super::load;
use crate::codebase::ts_source::{FileInventory, SourceStore};
use std::collections::BTreeSet;
use std::path::PathBuf;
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
    assert!(loaded.broken_projects.contains(""), "{:?}", loaded.broken_projects);
    assert!(
        !loaded.broken_projects.contains("rules"),
        "{:?}",
        loaded.broken_projects
    );
}
