use super::super::{
    ast_nav::top_level_object_bindings, load_partial_with_sources, load_selected, GraphProjects,
    UnresolvedProjects,
};
use super::{filter_writes_in_file, ImportContext, Mutation};
use crate::codebase::ts_resolver::TsConfig;
use crate::codebase::ts_source::VisiblePathSnapshot;

#[test]
fn filter_writes_in_file_reports_mutation_for_predeclared_loop_write() {
    let root = crate::playwright::test_support::fixture_path(&[
        "codebase-analysis",
        "playwright-readonly-validators",
    ]);
    let snapshot = VisiblePathSnapshot::new(&root);
    let sources = snapshot.source_store_for(&root);
    let path = root.join("predeclared-loop-mutation.config.mts");
    let source = std::fs::read_to_string(&path).unwrap();
    let invalidated = crate::playwright::ast::with_program(&path, &source, |program, _| {
        let mut bindings = top_level_object_bindings(program);
        let filter = filter_writes_in_file(
            program,
            &mut bindings,
            false,
            Some(ImportContext {
                path: &path,
                sources: Some(&sources),
            }),
        );
        assert!(!bindings.contains_key("projects"));
        filter.invalidated
    })
    .unwrap();
    assert_eq!(invalidated.get("projects"), Some(&Mutation::Call));
}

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
