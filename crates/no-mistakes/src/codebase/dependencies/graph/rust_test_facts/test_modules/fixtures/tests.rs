use crate::codebase::dependencies::graph::rust_test_facts::collect;
use crate::codebase::dependencies::graph::{EdgeKind, NodeId, PathInterner};
use crate::codebase::ts_source::VisiblePathSnapshot;
use crate::diagnostics::{InvocationGuard, InvocationObserver};
use crate::fx::{fx_set, PathSet};
use std::path::{Path, PathBuf};
use std::sync::Arc;

fn fixture_root(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/test-plan/cargo-workspace-plan")
        .join(name)
        .canonicalize()
        .unwrap()
}

fn file_arc(node: &NodeId) -> &Arc<Path> {
    match node {
        NodeId::File(path) => path.as_arc(),
        other => panic!("expected file node, got {other:?}"),
    }
}

#[test]
fn dispatch_keeps_the_parent_edge_of_a_stand_in_without_tests() {
    use crate::codebase::dependencies::graph::from_raw_maps;
    let root = fixture_root("dispatch-features");
    let child = root.join("app/src/preview.rs");
    let parent = NodeId::file(root.join("app/src/lib.rs"));
    for defer in [false, true] {
        let snapshot = VisiblePathSnapshot::new(&root);
        let files = snapshot.paths_for(&root);
        let sources = snapshot.source_store_for(&root);
        let interner = PathInterner::new();
        let (facts, edges) = collect(&root, &files, &sources, &interner, true, defer, None);
        assert!(facts.stands_in(&child));
        assert_eq!(facts.deferred_fixture_readers.is_some(), defer);
        let mut graph = from_raw_maps(root.clone(), Default::default(), Default::default());
        graph.rust_test_facts = facts;
        graph.append_canonical_edges(edges);
        if defer {
            let seeds = super::demand::RustFixtureSeeds {
                nodes: vec![parent.clone()],
            };
            super::demand::materialize_rust_fixture_edges(
                &mut graph, &root, &files, &seeds, &sources, &interner,
            );
        }
        assert!(graph
            .rust_test_facts
            .unjudgeable_test_macro_files
            .contains(&child));
        assert!(
            graph
                .dependents_of_node(&parent)
                .into_iter()
                .flatten()
                .any(|(file, kind)| *kind == EdgeKind::RustUse
                    && file.as_file() == Some(child.as_path())),
            "defer = {defer}"
        );
    }
}

#[test]
fn fixture_edges_reuse_interned_destinations_across_readers() {
    let root = fixture_root("includes-fixture");
    let snapshot = VisiblePathSnapshot::new(&root);
    let files = snapshot.paths_for(&root);
    let sources = snapshot.source_store_for(&root);
    let interner = PathInterner::new();
    let observer = InvocationObserver::new(true);
    let (_, edges) = {
        let _guard = InvocationGuard::install(Arc::clone(&observer));
        collect(&root, &files, &sources, &interner, true, false, None)
    };
    let interns = observer
        .snapshot()
        .work
        .get("rust.fixture_file_interns")
        .copied()
        .unwrap_or(0);

    let resource_edges: Vec<_> = edges
        .into_iter()
        .filter(|(_, _, kind)| *kind == EdgeKind::Resource)
        .collect();
    let mut seen_pairs = fx_set();
    let mut readers = fx_set();
    let mut targets = fx_set();
    let data_file = root.join("fixtures/cat/case/data.txt");
    let mut data_arcs = Vec::new();
    for (src, dst, _) in &resource_edges {
        assert!(
            seen_pairs.insert((src.clone(), dst.clone())),
            "duplicate resource edge"
        );
        readers.insert(file_arc(src).to_path_buf());
        let dst_arc = file_arc(dst);
        targets.insert(dst_arc.to_path_buf());
        if dst_arc.as_ref() == data_file.as_path() {
            data_arcs.push(dst_arc);
        }
    }
    assert!(
        data_arcs.len() >= 4,
        "expected >=4 readers of data.txt, got {}",
        data_arcs.len()
    );
    for arc in &data_arcs[1..] {
        assert!(Arc::ptr_eq(data_arcs[0], arc));
    }
    assert_eq!(interns, (readers.len() + targets.len()) as u64);
}

#[test]
fn fixture_edges_deduplicate_per_reader_and_scope_exact_superseding() {
    let root = fixture_root("fixture-dedup");
    let snapshot = VisiblePathSnapshot::new(&root);
    let files = snapshot.paths_for(&root);
    let sources = snapshot.source_store_for(&root);
    let interner = PathInterner::new();
    let observer = InvocationObserver::new(true);
    let (facts, edges) = {
        let _guard = InvocationGuard::install(Arc::clone(&observer));
        collect(&root, &files, &sources, &interner, true, false, None)
    };
    let interns = observer
        .snapshot()
        .work
        .get("rust.fixture_file_interns")
        .copied()
        .unwrap_or(0);

    let resource_edges: Vec<_> = edges
        .into_iter()
        .filter(|(_, _, kind)| *kind == EdgeKind::Resource)
        .collect();
    assert_eq!(resource_edges.len(), 2, "{resource_edges:?}");
    assert!(Arc::ptr_eq(
        file_arc(&resource_edges[0].1),
        file_arc(&resource_edges[1].1),
    ));
    assert_eq!(interns, 3);

    let data_file = root.join("fixtures/data.txt");
    let computed = facts
        .computed_fixture_readers
        .get(&data_file)
        .expect("computed reader should be recorded");
    assert!(computed.contains(&root.join("tests/computed_only.rs")));
    assert!(!computed.contains(&root.join("tests/both.rs")));
}

#[test]
fn excluded_default_build_script_keeps_its_package_uncertain() {
    let root = fixture_root("script-modules");
    let snapshot = VisiblePathSnapshot::new(&root);
    let sources = snapshot.source_store_for(&root);
    let mut files = snapshot.paths_for(&root);
    let script = root.join("glint/build.rs");
    assert!(files.contains(&script));
    Arc::make_mut(&mut files).retain(|path| path != &script);
    let (facts, _) = collect(
        &root,
        &files,
        &sources,
        &PathInterner::new(),
        true,
        false,
        None,
    );

    let glint = root.join("glint");
    assert!(facts.build_input(&glint, &glint.join("src/build.rs")));
    let kite = root.join("kite");
    assert!(!facts.build_input(&kite, &kite.join("src/lib.rs")));
}

#[test]
fn literal_fragment_fixture_edges_deduplicate_overlapping_paths() {
    let root = fixture_root("../literal-resource");
    let snapshot = VisiblePathSnapshot::new(&root);
    let files = snapshot.paths_for(&root);
    let sources = snapshot.source_store_for(&root);
    let (_, edges) = collect(
        &root,
        &files,
        &sources,
        &PathInterner::new(),
        true,
        false,
        None,
    );
    let fragment = root.join("tests/data/rows.rs");
    let mut targets: Vec<_> = edges
        .iter()
        .filter(|(src, _, kind)| *kind == EdgeKind::Resource && file_arc(src).as_ref() == fragment)
        .map(|(_, dst, _)| file_arc(dst).to_path_buf())
        .collect();
    targets.sort();
    assert_eq!(
        targets,
        [
            root.join("fixtures/group/a.txt"),
            root.join("fixtures/group/b.txt")
        ]
    );
}

#[test]
fn demand_scoped_fixtures_skip_unreachable_and_materialize_reachable_targets() {
    use crate::codebase::dependencies::graph::rust_test_facts::{
        materialize_rust_fixture_edges, RustFixtureSeeds,
    };
    use crate::codebase::dependencies::graph::{DepGraph, GraphBuildPlan, GraphFiles};
    use crate::codebase::ts_resolver::TsConfig;
    let root = fixture_root("includes-fixture");
    let snapshot = VisiblePathSnapshot::new(&root);
    let files = snapshot.paths_for(&root);
    let sources = snapshot.source_store_for(&root);
    let data_file = root.join("fixtures/cat/case/data.txt");
    let build_with_seed = |seed: PathBuf| {
        let interner = PathInterner::new();
        let (facts, edges) = collect(&root, &files, &sources, &interner, true, true, None);
        let mut graph = DepGraph::build_with_plan_files_config_and_facts(
            &root,
            &TsConfig::default(),
            GraphBuildPlan::default(),
            &GraphFiles::from_files(files.to_vec()),
            None,
            None,
        )
        .unwrap();
        graph.rust_test_facts = facts;
        graph.append_canonical_edges(edges);
        let seeds = RustFixtureSeeds {
            nodes: vec![NodeId::file(seed)],
        };
        let observer = InvocationObserver::new(true);
        {
            let _guard = InvocationGuard::install(Arc::clone(&observer));
            materialize_rust_fixture_edges(&mut graph, &root, &files, &seeds, &sources, &interner);
        }
        let interns = observer
            .snapshot()
            .work
            .get("rust.fixture_file_interns")
            .copied()
            .unwrap_or(0);
        (graph, interns)
    };

    let (unrelated_graph, unrelated_interns) = build_with_seed(root.join("Cargo.toml"));
    assert_eq!(unrelated_interns, 0);
    assert!(unrelated_graph
        .dependents_of_node(&NodeId::file(&data_file))
        .is_none());

    let (full_facts, full_edges) = collect(
        &root,
        &files,
        &sources,
        &PathInterner::new(),
        true,
        false,
        None,
    );
    let full_readers: std::collections::BTreeSet<_> = full_edges
        .into_iter()
        .filter(|(_, dst, kind)| *kind == EdgeKind::Resource && file_arc(dst).as_ref() == data_file)
        .map(|(src, _, _)| file_arc(&src).to_path_buf())
        .collect();
    assert!(full_readers.len() >= 4);

    let (reached_graph, reached_interns) = build_with_seed(data_file.clone());
    assert!(reached_interns > 0);
    let reached_readers: std::collections::BTreeSet<_> = reached_graph
        .dependents_of_node(&NodeId::file(&data_file))
        .into_iter()
        .flatten()
        .filter(|(_, kind)| **kind == EdgeKind::Resource)
        .map(|(src, _)| file_arc(src).to_path_buf())
        .collect();
    assert_eq!(reached_readers, full_readers);
    assert_eq!(
        reached_graph
            .rust_test_facts
            .computed_fixture_readers
            .get(&data_file),
        full_facts.computed_fixture_readers.get(&data_file),
    );
}

#[test]
fn demand_scoped_fixtures_preserve_computed_fixture_readers() {
    use crate::codebase::dependencies::graph::rust_test_facts::{
        materialize_rust_fixture_edges, RustFixtureSeeds,
    };
    use crate::codebase::dependencies::graph::{DepGraph, GraphBuildPlan, GraphFiles};
    use crate::codebase::ts_resolver::TsConfig;
    let root = fixture_root("fixture-dedup");
    let snapshot = VisiblePathSnapshot::new(&root);
    let files = snapshot.paths_for(&root);
    let sources = snapshot.source_store_for(&root);
    let data_file = root.join("fixtures/data.txt");
    let interner = PathInterner::new();
    let (facts, edges) = collect(&root, &files, &sources, &interner, true, true, None);
    let mut graph = DepGraph::build_with_plan_files_config_and_facts(
        &root,
        &TsConfig::default(),
        GraphBuildPlan::default(),
        &GraphFiles::from_files(files.to_vec()),
        None,
        None,
    )
    .unwrap();
    graph.rust_test_facts = facts;
    graph.append_canonical_edges(edges);
    let seeds = RustFixtureSeeds {
        nodes: vec![NodeId::file(&data_file)],
    };
    materialize_rust_fixture_edges(&mut graph, &root, &files, &seeds, &sources, &interner);
    let computed = graph
        .rust_test_facts
        .computed_fixture_readers
        .get(&data_file)
        .expect("computed reader should be recorded");
    assert!(computed.contains(&root.join("tests/computed_only.rs")));
    assert!(!computed.contains(&root.join("tests/both.rs")));
}

#[test]
fn fixture_round_shares_only_equivalent_resolutions() {
    use super::demand::FixtureRound;
    let root = fixture_root("includes-fixture");
    let a = root.join("tests/file_reader.rs");
    let b = root.join("tests/root_reader.rs");
    let other = root.join("tests");
    let data = root.join("fixtures/cat/case/data.txt");
    let calls = std::cell::Cell::new(0);
    for reachable in [false, true] {
        let mut round = FixtureRound::default();
        let resolve = || {
            calls.set(calls.get() + 1);
            reachable.then_some(data.as_path()).into_iter()
        };
        for (file, owner) in [(&a, &root), (&b, &root), (&a, &other)] {
            for spec in ["repo:fixtures", "manifest:fixtures", "file:fixtures"] {
                let hits = round.resolve(file, owner, spec, resolve);
                assert_eq!(hits.len(), usize::from(reachable));
            }
        }
    }
    // Each round has one repository scope, two manifest scopes and two files.
    assert_eq!(calls.get(), 10);
}

#[test]
fn product_repo_fixture_suffix_keeps_a_mounted_file_out_of_test_only() {
    let root = fixture_root("unlisted-binary");
    let snapshot = VisiblePathSnapshot::new(&root);
    let files = snapshot.paths_for(&root);
    let sources = snapshot.source_store_for(&root);
    let (facts, _) = collect(
        &root,
        &files,
        &sources,
        &PathInterner::new(),
        true,
        false,
        None,
    );
    let configured = PathSet::default();
    let data = root.join("tool/fixtures/data.rs");
    assert!(files.contains(&data));
    assert!(!facts.compiled.product.contains(&data));
    assert!(facts.compiled.tests.contains_key(&data));
    assert!(facts.compiled_only_by_tests(&root.join("tool/src/testonly.rs"), &configured));
    assert!(!facts.compiled_only_by_tests(&data, &configured));
}

#[test]
fn deferred_product_reads_precede_classification_and_reuse_the_index() {
    let root = fixture_root("unlisted-binary");
    let snapshot = VisiblePathSnapshot::new(&root);
    let files = snapshot.paths_for(&root);
    let sources = snapshot.source_store_for(&root);
    use crate::codebase::dependencies::graph::{DepGraph, GraphBuildPlan, GraphFiles};
    use crate::codebase::ts_resolver::TsConfig;
    let interner = PathInterner::new();
    let observer = InvocationObserver::new(true);
    let _guard = InvocationGuard::install(Arc::clone(&observer));
    let (facts, edges) = collect(&root, &files, &sources, &interner, true, true, None);
    let configured = PathSet::default();
    let data = root.join("tool/fixtures/data.rs");
    assert!(files.contains(&data));
    assert!(!facts.compiled.product.contains(&data));
    assert!(facts.compiled.tests.contains_key(&data));
    assert!(facts.compiled_only_by_tests(&root.join("tool/src/testonly.rs"), &configured));
    assert!(!facts.compiled_only_by_tests(&data, &configured));
    let mut graph = DepGraph::build_with_plan_files_config_and_facts(
        &root,
        &TsConfig::default(),
        GraphBuildPlan::default(),
        &GraphFiles::from_files(files.to_vec()),
        None,
        None,
    )
    .unwrap();
    graph.rust_test_facts = facts;
    graph.append_canonical_edges(edges);
    let seeds = super::demand::RustFixtureSeeds {
        nodes: vec![NodeId::file(&data)],
    };
    super::demand::materialize_rust_fixture_edges(
        &mut graph, &root, &files, &seeds, &sources, &interner,
    );
    assert_eq!(observer.snapshot().work["rust.fixture_indexes"], 1);
    assert!(!graph
        .rust_test_facts
        .compiled_only_by_tests(&data, &configured));
}

#[test]
fn incomplete_build_trees_keep_test_only_files_out_of_test_only() {
    let root = fixture_root("unlisted-incomplete-build");
    let snapshot = VisiblePathSnapshot::new(&root);
    let files = snapshot.paths_for(&root);
    let sources = snapshot.source_store_for(&root);
    let (facts, _) = collect(
        &root,
        &files,
        &sources,
        &PathInterner::new(),
        true,
        false,
        None,
    );
    let configured = PathSet::from_iter([root.join("app")]);
    for file in ["tool/src/testonly.rs", "other/src/testonly.rs"] {
        assert!(
            !facts.compiled_only_by_tests(&root.join(file), &configured),
            "{file}"
        );
    }
}
