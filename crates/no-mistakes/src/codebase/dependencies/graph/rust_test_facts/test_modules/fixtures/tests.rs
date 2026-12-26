use crate::codebase::dependencies::graph::rust_test_facts::collect;
use crate::codebase::dependencies::graph::{EdgeKind, NodeId, PathInterner};
use crate::codebase::ts_source::VisiblePathSnapshot;
use crate::diagnostics::{InvocationGuard, InvocationObserver};
use crate::fx::fx_set;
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
fn fixture_edges_reuse_interned_destinations_across_readers() {
    let root = fixture_root("includes-fixture");
    let snapshot = VisiblePathSnapshot::new(&root);
    let files = snapshot.paths_for(&root);
    let sources = snapshot.source_store_for(&root);
    let interner = PathInterner::new();
    let observer = InvocationObserver::new(true);
    let (_, edges) = {
        let _guard = InvocationGuard::install(Arc::clone(&observer));
        collect(&root, &files, &sources, &interner, true)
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
        collect(&root, &files, &sources, &interner, true)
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
    let (facts, _) = collect(&root, &files, &sources, &PathInterner::new(), true);

    let glint = root.join("glint");
    assert!(facts.build_input(&glint, &glint.join("src/build.rs"), false));
    let kite = root.join("kite");
    assert!(!facts.build_input(&kite, &kite.join("src/lib.rs"), false));
}

#[test]
fn literal_fragment_fixture_edges_deduplicate_overlapping_paths() {
    let root = fixture_root("../literal-resource");
    let snapshot = VisiblePathSnapshot::new(&root);
    let files = snapshot.paths_for(&root);
    let sources = snapshot.source_store_for(&root);
    let (_, edges) = collect(&root, &files, &sources, &PathInterner::new(), true);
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
