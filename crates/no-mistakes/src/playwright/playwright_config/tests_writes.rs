use super::{load_selected, GraphProjects, TsConfig, VisiblePathSnapshot};
use no_mistakes_playwright::playwright_config::{
    load::load, load_partial_with_sources, UnresolvedProjects,
};

#[test]
fn browser_recovery_preserves_proven_matchers_from_readonly_validated_spread() {
    let root = crate::playwright::test_support::fixture_path(&[
        "codebase-analysis",
        "playwright-readonly-validators",
    ]);
    let snapshot = VisiblePathSnapshot::new(&root);
    let sources = snapshot.source_store_for(&root);
    let tsconfig = TsConfig::default();
    let graph = GraphProjects::new(&tsconfig, sources.clone());
    let path = root.join("env-base-url-readonly-matcher.config.mts");

    let config = load_selected(&root, &[path], None, Some(&sources), Some(&graph)).unwrap();
    assert_eq!(config.projects.len(), 1);
    assert_eq!(config.projects[0].test_match, vec!["**/*.smoke.ts"]);
    assert_eq!(config.projects[0].test_ignore, vec!["**/ignored/**"]);
    assert!(
        config.matcher_warnings(&root).is_empty(),
        "{:?}",
        config.matcher_warnings(&root)
    );
}

#[test]
fn predeclared_for_of_loop_mutation_remains_unresolved_in_graph_selection() {
    let root = crate::playwright::test_support::fixture_path(&[
        "codebase-analysis",
        "playwright-readonly-validators",
    ]);
    let snapshot = VisiblePathSnapshot::new(&root);
    let sources = snapshot.source_store_for(&root);
    let tsconfig = TsConfig::default();
    let graph = GraphProjects::new(&tsconfig, sources.clone());

    let mutated = root.join("predeclared-loop-mutation.config.mts");
    let err = load_selected(&root, &[mutated], None, Some(&sources), Some(&graph))
        .err()
        .expect("mutating predeclared for-of loop must not keep stale directories");
    assert!(err.is::<UnresolvedProjects>(), "{err}");

    let readonly = root.join("predeclared-loop-readonly.config.mts");
    let parsed = load_selected(&root, &[readonly], None, Some(&sources), Some(&graph)).unwrap();
    assert_eq!(parsed.projects.len(), 1);
    assert_eq!(parsed.projects[0].test_dir, "./tests");
}

#[test]
fn callback_arguments_member_escape_pkg_main_await_values_and_deep_box_remain_unresolved() {
    let root = crate::playwright::test_support::fixture_path(&[
        "codebase-analysis",
        "playwright-readonly-validators",
    ]);
    let snapshot = VisiblePathSnapshot::new(&root);
    let sources = snapshot.source_store_for(&root);
    for file in [
        "callback-arguments-mutation.config.mts",
        "local-destructured-escape.config.mts",
        "pkg-dir-mutation.config.cjs",
        "await-passthrough-mutation.config.mts",
        "object-values-mutation.config.mts",
        "deep-box-mutation.config.mts",
    ] {
        let path = root.join(file);
        let (_, failures) = load_partial_with_sources(&root, &path, &sources).unwrap();
        assert_eq!(failures.len(), 1, "{file}");
        assert!(
            failures[0].1.is::<UnresolvedProjects>(),
            "{file}: {}",
            failures[0].1
        );
    }
}

#[test]
fn readonly_imported_and_local_validators_preserve_exported_projects() {
    let root = crate::playwright::test_support::fixture_path(&[
        "codebase-analysis",
        "playwright-readonly-validators",
    ]);
    let snapshot = VisiblePathSnapshot::new(&root);
    let sources = snapshot.source_store_for(&root);
    for file in [
        "reexport.config.mts",
        "namespace.config.mts",
        "default-and-arrow.config.mts",
        "cjs-require.config.cjs",
        "local-destructured.config.mts",
        "local-copy-return.config.mts",
        "recursive-readonly.config.mts",
    ] {
        let path = root.join(file);
        let (parsed, failures) = load_partial_with_sources(&root, &path, &sources).unwrap();
        assert!(failures.is_empty(), "{file}: {failures:?}");
        assert_eq!(parsed.projects.len(), 1, "{file}");
        assert_eq!(parsed.projects[0].test_dir, "./tests", "{file}");
        let standalone = load(&root, &path).unwrap_or_else(|e| panic!("{file}: {e}"));
        assert_eq!(standalone.projects[0].test_dir, "./tests", "{file}");
    }
}

#[test]
fn mutating_escaping_and_cyclic_validators_remain_unresolved() {
    let root = crate::playwright::test_support::fixture_path(&[
        "codebase-analysis",
        "playwright-readonly-validators",
    ]);
    let snapshot = VisiblePathSnapshot::new(&root);
    let sources = snapshot.source_store_for(&root);
    for file in [
        "local-arguments.config.mts",
        "loop-mutation.config.mts",
        "leak-mutation.config.mts",
        "arguments-mutation.config.mts",
        "passthrough-mutation.config.mts",
        "nested-mutation.config.mts",
        "cycle.config.mts",
        "reassigned-let.config.mts",
        "reassigned-fn.config.mts",
        "multi-arg-return.config.mts",
        "local-copy-nested-mutation.config.mts",
        "fallback-loop-mutation.config.mts",
        "object-escape-mutation.config.mts",
        "boxed-escape-mutation.config.mts",
        "array-escape-mutation.config.mts",
        "box-write-mutation.config.mts",
        "recursive-return.config.mts",
        "mutual-recursive-return.config.mts",
        "default-param-omitted.config.mts",
        "default-param-undefined.config.mts",
    ] {
        let path = root.join(file);
        let (_, failures) = load_partial_with_sources(&root, &path, &sources).unwrap();
        assert_eq!(failures.len(), 1, "{file}");
        assert!(
            failures[0].1.is::<UnresolvedProjects>(),
            "{file}: {}",
            failures[0].1
        );
    }
}

#[test]
fn hidden_imported_helper_stays_unresolved_under_prepared_inventory() {
    use crate::codebase::ts_source::{FileInventory, SourceStore};
    use std::sync::Arc;

    let root = crate::playwright::test_support::fixture_path(&[
        "codebase-analysis",
        "playwright-readonly-validators",
    ]);
    let path = root.join("reexport.config.mts");
    let inventory = Arc::new(FileInventory::from_paths(std::slice::from_ref(&path)));
    let sources = SourceStore::new(inventory);
    let (_, failures) = load_partial_with_sources(&root, &path, &sources).unwrap();
    assert_eq!(failures.len(), 1);
    assert!(failures[0].1.is::<UnresolvedProjects>());
    let standalone = load(&root, &path).unwrap();
    assert_eq!(standalone.projects[0].test_dir, "./tests");
}

#[test]
fn dangling_symlink_does_not_hide_readable_index_helper() {
    use crate::codebase::ts_source::{FileClassification, FileInventory, SourceStore};
    use no_mistakes_ts_analysis::source_access::SourceAccess;
    use std::sync::Arc;

    let root = crate::playwright::test_support::fixture_path(&[
        "codebase-analysis",
        "playwright-readonly-validators",
    ])
    .join("dangling-precedes-index");
    let config = root.join("playwright.config.cjs");
    let dangling = root.join("validators.js");
    let index = root.join("validators").join("index.js");

    let inventory = Arc::new(FileInventory::from_test_classifications(vec![
        (config.clone(), FileClassification::TRACKED_REGULAR),
        (dangling.clone(), FileClassification::DANGLING_SYMLINK),
        (index.clone(), FileClassification::TRACKED_REGULAR),
    ]));
    let sources = SourceStore::new(inventory);
    assert_eq!(sources.contains_visible_path(&dangling), Some(false));
    assert_eq!(sources.contains_visible_path(&index), Some(true));

    let parsed = no_mistakes_playwright::playwright_config::load::load_with_sources(
        &root,
        &config,
        Some(&sources),
    )
    .unwrap();
    assert_eq!(parsed.projects.len(), 1);
    assert_eq!(parsed.projects[0].test_dir, "./e2e");
}
