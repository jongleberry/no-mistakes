//! Reverse queries on a repository that mixes TypeScript and Rust and tracks
//! many files that are neither. Work that is repeated for each tracked file
//! shows up here before it does in a real repository (#8406).

use super::shard;
use criterion::{black_box, Criterion, Throughput};
use no_mistakes::codebase::dependencies::graph::{DepGraph, GraphBuildPlan};
use no_mistakes::codebase::dependencies::NodeId;
use no_mistakes::codebase::ts_resolver::load_tsconfig;
use no_mistakes::codebase::ts_source::discover_visible_paths;
use std::path::PathBuf;

const EXPECTED_FILES: usize = 638;
const EXPECTED_DEPENDENTS: &[&str] = &[
    "crates/report/src/lib.rs",
    "crates/shapes/src/area.rs",
    "crates/shapes/src/lib.rs",
    "crates/shapes/src/scale.rs",
    "src/catalogs/catalog-01.ts",
    "src/index.test.ts",
    "src/index.ts",
];

pub(super) fn bench_dependents_mixed(c: &mut Criterion) {
    if !shard::should_run(shard::GRAPH_CORE) {
        return;
    }
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/performance/dependents-mixed")
        .canonicalize()
        .expect("mixed dependents fixture should exist");
    assert_eq!(discover_visible_paths(&root).len(), EXPECTED_FILES);
    let tsconfig = load_tsconfig(&root.join("tsconfig.json")).expect("fixture tsconfig");
    let config = root.join(".no-mistakes.yml");
    let roots = ["data/set-01/00.json", "crates/shapes/src/shape.rs"]
        .map(|file| NodeId::file(root.join(file)));
    let dependents = || {
        let plan = GraphBuildPlan::all();
        let graph = DepGraph::build_with_plan_and_config(&root, &tsconfig, plan, Some(&config))
            .expect("mixed graph should build");
        graph.dependents_of(black_box(&roots), None, None)
    };

    let entries = dependents();
    let mut files: Vec<_> = entries
        .iter()
        .filter_map(|entry| entry.node.as_file()?.strip_prefix(&root).ok()?.to_str())
        .collect();
    files.sort_unstable();
    assert_eq!(files, EXPECTED_DEPENDENTS);

    let mut group = c.benchmark_group("dependents_mixed");
    group.throughput(Throughput::Elements(EXPECTED_FILES as u64));
    group.bench_function("build_and_query", |b| b.iter(|| black_box(dependents())));
    group.finish();
}
