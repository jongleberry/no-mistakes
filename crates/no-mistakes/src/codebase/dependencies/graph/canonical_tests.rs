use super::{
    insert_first_sorted_alias, GraphFiles, GraphImportResolver, LinkedInputs, TsConfig,
    TsConfigCatalog,
};
use crate::codebase::analysis_session::AnalysisSession;
use std::path::PathBuf;
use std::sync::Arc;

#[test]
fn alias_choice_is_byte_ordered_whatever_the_insertion_order() {
    let first = PathBuf::from("/r/lib-alt.ts");
    let second = PathBuf::from("/r/lib/main.ts");
    let target = PathBuf::from("/r/hidden/shared.ts");
    for order in [[&first, &second], [&second, &first]] {
        let map = dashmap::DashMap::new();
        for alias in order {
            insert_first_sorted_alias(&map, target.clone(), alias.clone());
        }
        assert_eq!(*map.get(&target).unwrap(), first);
    }
}

#[test]
fn prepared_import_scope_rejects_misses_without_losing_real_aliases() {
    let root = crate::test_support::fixture_root("linked-admission");
    let linked = root.join("fixtures/value.ts");
    let real = root.join("lib/value.ts");
    let outside = root.join("main.ts");
    assert!(outside.is_file());
    let config = TsConfig {
        dir: root.clone(),
        ..Default::default()
    };
    let catalog = TsConfigCatalog::forced(&root, config.clone(), None);
    for (directory_link, scoped) in [(false, true), (true, true), (true, false)] {
        let mut files = GraphFiles::from_files(vec![linked.clone()]);
        if directory_link {
            let mut links = crate::fx::fx_map();
            links.insert(root.join("fixtures"), root.join("lib"));
            files.linked_inputs = Some(Arc::new(LinkedInputs {
                root: root.clone(),
                directory_links: links.keys().cloned().collect(),
                links,
                skip: Vec::new(),
            }));
        }
        let session = AnalysisSession::disabled();
        let _resolver = GraphImportResolver::new_lazy(
            &config,
            scoped.then_some(&catalog),
            &files,
            None,
            None,
            &session,
        );
        assert_eq!(files.visible_path(&outside), None);
        assert!(files.canonical_visible.cache.get().is_none());
        assert_eq!(files.visible_path(&real), Some(linked.as_path()));
    }
}

#[test]
fn overlay_cannot_rule_out_ordinary_aliases() {
    let root = crate::test_support::fixture_root("linked-admission");
    let linked = root.join("fixtures/value.ts");
    let files = GraphFiles::from_files(vec![linked.clone()]);
    let overlay = GraphFiles::from_files(vec![root.join("main.ts")]);
    let config = TsConfig::default();
    let catalog = TsConfigCatalog::forced(&root, config.clone(), None);
    let session = AnalysisSession::disabled();
    let _resolver = GraphImportResolver::new_lazy(
        &config,
        Some(&catalog),
        &files,
        Some(&overlay),
        None,
        &session,
    );
    assert!(files.scoped_visible.get().is_none());
    assert_eq!(
        files.visible_path(&root.join("lib/value.ts")),
        Some(linked.as_path())
    );
}

#[test]
fn tiered_projection_uses_both_memberships_for_canonical_misses() {
    let root = crate::test_support::fixture_root("linked-admission");
    let linked = root.join("fixtures/value.ts");
    let mut discovery = GraphFiles::from_files(vec![root.join("main.ts")]);
    let session = AnalysisSession::disabled();
    discovery.set_deferred_skipped_candidates(&root, Arc::new(vec![linked.clone()]), vec![], true);
    discovery.get_or_init_tiers(&session);
    let mut files = GraphFiles::from_files(vec![root.join("main.ts"), linked.clone()]);
    files.project_skipped_imports(&discovery, &session);
    files.active_tiers().unwrap().reachable_visible(&session);
    let directory = root.join("lib");
    assert!(directory.is_dir());
    assert_eq!(files.visible_path(&directory), None);
    assert!(files.canonical_visible.cache.get().is_none());
    assert_eq!(
        files.visible_path(&directory.join("value.ts")),
        Some(linked.as_path())
    );
}
