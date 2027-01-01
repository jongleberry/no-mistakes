use super::{
    alias, callers, export, graph, home, locate, namespace_import, resolution, resolve, site, Facts,
};
use no_mistakes_core::codebase::dependencies::extract::CallableId;
use no_mistakes_core::codebase::dependencies::graph::NodeId;
use no_mistakes_core::codebase::ts_resolver::normalize_path;
use no_mistakes_core::codebase::ts_source::facts::TsFileFacts;
use no_mistakes_core::fx::PathSet;
use std::collections::HashMap;
use std::path::PathBuf;

#[test]
fn reach_memo_repeats_a_miss() {
    let graph = graph(&[]);
    let scan_index = alias::ScanIndex::new(&graph, &[]);
    let reach = alias::Reach::new(&graph, &scan_index);
    let node = NodeId::file("/repo/src/idle.mts");
    assert!(!reach.reaches(&node));
    assert!(!reach.reaches(&node));
}

#[test]
fn a_classified_path_without_facts_uses_the_matching_direct_import() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let from = root.join("src/lib.rs");
    let cargo = normalize_path(&root.join("Cargo.toml"));
    let other = root.join("src/main.rs");
    let resolution = resolution();
    let visible = PathSet::default();

    let linked = graph(&[(&from, &cargo)]);
    let facts = Facts {
        files: HashMap::new(),
    };
    let linked_locate = locate(&linked, &facts, &resolution, &visible);
    assert_eq!(
        resolve::resolve(&linked_locate, &from, "../Cargo.toml"),
        Some(cargo.clone())
    );

    let unlinked = graph(&[(&from, &other)]);
    let unlinked_locate = locate(&unlinked, &facts, &resolution, &visible);
    assert_eq!(
        resolve::resolve(&unlinked_locate, &from, "../Cargo.toml"),
        None
    );
    assert_eq!(
        resolve::resolve(&unlinked_locate, &from, "./no-such-registry-target.mts"),
        None
    );
}

#[test]
fn a_namespace_const_key_selects_an_exported_function_or_its_alias() {
    let caller = PathBuf::from("/repo/src/test.mts");
    let scan = PathBuf::from("/repo/src/scan.mts");
    let graph = graph(&[(&caller, &scan)]);
    let resolution = resolution();
    let visible = PathSet::default();
    let site = site(&caller);
    let caller_facts = {
        let mut __f = TsFileFacts::default();
        __f.imported_bindings = vec![namespace_import("./scan.mts")];
        __f
    };

    let function = Facts {
        files: HashMap::from([
            (caller.clone(), caller_facts.clone()),
            (scan.clone(), {
                let mut __f = TsFileFacts::default();
                __f.exported_bindings = vec![export("sync", "sync", None)];
                __f.callable_scope_ids = vec![(CallableId(7), "sync".to_string())];
                __f
            }),
        ]),
    };
    let function_locate = locate(&graph, &function, &resolution, &visible);
    let node = NodeId::callable(&scan, "sync", CallableId(7));
    assert_eq!(
        alias::function_node(
            &function_locate,
            &site,
            "workers",
            "sync",
            &callers(&scan, 7, "sync")
        ),
        Some(node)
    );

    let aliased = Facts {
        files: HashMap::from([
            (caller, caller_facts),
            (scan.clone(), {
                let mut __f = TsFileFacts::default();
                __f.exported_bindings = vec![export("sync", "sync", None)];
                __f.callable_aliases = vec![super::callable_alias("sync", "processSync")];
                __f.callable_scope_ids = vec![(CallableId(9), "processSync".to_string())];
                __f
            }),
        ]),
    };
    let alias_locate = locate(&graph, &aliased, &resolution, &visible);
    let node = NodeId::callable(&scan, "processSync", CallableId(9));
    assert_eq!(
        alias::function_node(
            &alias_locate,
            &site,
            "workers",
            "sync",
            &callers(&scan, 9, "processSync")
        ),
        Some(node)
    );
}

#[test]
fn repeated_dispatches_reuse_the_session_resolver() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let from = root.join("src/lib.rs");
    let cargo = normalize_path(&root.join("Cargo.toml"));
    let config = no_mistakes_core::codebase::ts_resolver::TsConfig {
        dir: root.clone(),
        paths_dir: root.clone(),
        ..no_mistakes_core::codebase::ts_resolver::TsConfig::default()
    };
    let catalog =
        no_mistakes_core::codebase::ts_resolver::TsConfigCatalog::forced(&root, config, None);
    let observer = no_mistakes_core::diagnostics::InvocationObserver::new(true);
    let session =
        no_mistakes_core::codebase::analysis_session::AnalysisSession::new(Some(observer.clone()));
    let resolution = super::super::super::Resolution {
        catalog: Some(&catalog),
        workspace: None,
        session: Some(session.as_ref()),
    };
    let visible = PathSet::from_iter([from.clone(), cargo.clone()]);
    let linked = graph(&[(&from, &cargo)]);
    let facts = Facts {
        files: HashMap::new(),
    };
    let located = home::Locate {
        graph: &linked,
        facts: &facts,
        resolution: &resolution,
        visible: &visible,
        resolver: resolve::RegistryResolver::prepare(&resolution, &visible),
    };
    assert_eq!(
        resolve::resolve(&located, &from, "../Cargo.toml"),
        Some(cargo.clone())
    );
    let resolved = observer.snapshot().work["resolver.computations"];
    assert!(resolved > 0);
    assert_eq!(
        resolve::resolve(&located, &from, "../Cargo.toml"),
        Some(cargo)
    );
    assert_eq!(observer.snapshot().work["resolver.computations"], resolved);
    assert_eq!(
        resolve::resolve(&located, &from, "./no-such-registry-target.mts"),
        None
    );
    let missed = observer.snapshot().work["resolver.computations"];
    assert!(missed > resolved);
    assert_eq!(
        resolve::resolve(&located, &from, "./no-such-registry-target.mts"),
        None
    );
    assert_eq!(observer.snapshot().work["resolver.computations"], missed);
}
