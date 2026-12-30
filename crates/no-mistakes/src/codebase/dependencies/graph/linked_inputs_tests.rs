use super::{LinkedInputs, LinkedResolverScope, LinkedVisible};
use crate::codebase::ts_resolver::{ResolverCacheScopeKey, TsConfig, VisiblePathLookup};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;

struct CountedInventory {
    file: PathBuf,
    copies: AtomicUsize,
}

impl VisiblePathLookup for CountedInventory {
    fn contains_visible(&self, path: &Path) -> bool {
        path == self.file
    }

    fn visible_len(&self) -> usize {
        1
    }

    fn visible_cache_key(&self) -> Vec<PathBuf> {
        self.copies.fetch_add(1, Ordering::Relaxed);
        vec![self.file.clone()]
    }
}

#[test]
fn linked_resolver_scopes_do_not_copy_inventory_per_config() {
    let root = crate::test_support::fixture_root("linked-scope");
    let inventory = Arc::new(CountedInventory {
        file: root.join("lib/value.ts"),
        copies: AtomicUsize::new(0),
    });
    let mut links = crate::fx::fx_map();
    for name in ["outer", "shared/nested", "direct"] {
        let path = root.join(name);
        // Git may check links out as text on Windows.
        let target = std::fs::read_link(&path)
            .unwrap_or_else(|_| PathBuf::from(std::fs::read_to_string(&path).unwrap()));
        links.insert(
            path.clone(),
            crate::codebase::ts_resolver::normalize_path(&path.parent().unwrap().join(target)),
        );
    }
    let inputs = Arc::new(LinkedInputs {
        root: root.clone(),
        directory_links: links.keys().cloned().collect(),
        links,
        skip: Vec::new(),
    });
    let scope = || {
        LinkedResolverScope::new(LinkedVisible {
            ordinary: inventory.clone(),
            inputs: inputs.clone(),
        })
    };
    let lookup = scope();
    for alias in ["outer/nested/value.ts", "direct/value.ts"] {
        assert!(lookup.contains_visible(&root.join(alias)));
    }
    assert!(!lookup.contains_visible(&root.join("outer/nested/missing.ts")));
    let key = |lookup: &LinkedResolverScope, dir| {
        ResolverCacheScopeKey::for_lookup(
            &TsConfig {
                dir,
                ..Default::default()
            },
            Some(lookup),
            None,
            &[],
        )
    };
    for i in 0..32 {
        let dir = root.join(i.to_string());
        assert_eq!(key(&lookup, dir.clone()), key(&lookup, dir));
    }
    assert_ne!(key(&lookup, root.clone()), key(&scope(), root.clone()));
    assert_eq!(inventory.copies.load(Ordering::Relaxed), 0);

    // Explicit inventory requests still return the ordinary files exactly once.
    assert_eq!(lookup.visible_len(), 1);
    assert_eq!(lookup.visible_cache_key(), vec![inventory.file.clone()]);
    assert_eq!(inventory.copies.load(Ordering::Relaxed), 1);
}

#[test]
fn linked_alias_index_is_built_once_and_only_resolves_files_under_targets() {
    use crate::codebase::test_discovery::{
        prepare_test_projects_from_visible_with_sources_and_plan, FrameworkPreparationPlan,
        PreparedTestProjectRequest, TestRunner,
    };
    use crate::codebase::ts_resolver::CatalogBuilder;
    use crate::codebase::ts_source::{SourceStore, VisiblePathSnapshot};
    let fixture = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join(
        "../../test-cases/tests-plan-from-git-diff/linked-target/retarget/js-links/perf-work-bound",
    );
    let run_stages = |with_link: bool| {
        let dir = crate::test_support::materialize_saved_fixture(&fixture);
        let root = dir
            .path()
            .canonicalize()
            .unwrap_or_else(|_| dir.path().to_path_buf());
        let snapshot = VisiblePathSnapshot::new(&root);
        let visible = snapshot.paths_for(&root);
        let sources = snapshot.source_store_for(&root);
        if with_link {
            let mut links = crate::fx::fx_map();
            links.insert(root.join("alias"), root.join("real"));
            let _ = sources.plan_links.set(Arc::new(LinkedInputs {
                root: root.clone(),
                directory_links: links.keys().cloned().collect(),
                links,
                skip: Vec::new(),
            }));
        }
        let ws = crate::codebase::workspaces::load_from_source_store(&root, &sources).unwrap();
        assert_eq!(ws.packages.len(), 6);
        let cat1 = Arc::new(
            CatalogBuilder::new(
                &root,
                std::slice::from_ref(&root),
                &visible,
                Some(sources.as_ref()),
                None,
            )
            .with_visible_covering_ownership()
            .build(),
        );
        let cat2 = Arc::new(
            CatalogBuilder::new(
                &root,
                std::slice::from_ref(&root),
                &visible,
                Some(sources.as_ref()),
                None,
            )
            .with_visible_covering_ownership()
            .build(),
        );
        assert!(cat1.config_paths().len() >= 7 && cat2.config_paths().len() >= 7);
        let config = crate::config::v2::schema::NoMistakesConfig::default();
        let plan = FrameworkPreparationPlan::for_runners([TestRunner::Vitest]);
        let _ = prepare_test_projects_from_visible_with_sources_and_plan(
            &root,
            &config,
            &visible,
            cat2,
            PreparedTestProjectRequest {
                discovery_files: &visible,
                graph: (&[], Default::default(), Default::default()),
                sources: Arc::clone(&sources),
                collect_graph_facts: false,
                playwright: None,
                preparation_plan: &plan,
            },
        );
        (
            SourceStore::linked_alias_index_build_count(&sources),
            SourceStore::linked_alias_resolution_count(&sources),
        )
    };
    assert_eq!(run_stages(false), (0, 0));
    assert_eq!(run_stages(true), (1, 1));
}
