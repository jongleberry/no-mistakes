use super::*;
use std::sync::{Arc, Condvar, Mutex};

#[derive(Default)]
struct BatchProbe {
    workers: Mutex<std::collections::HashSet<std::thread::ThreadId>>,
    entered: Condvar,
}

thread_local! {
    // Only the two workers in the fixture pool participate.
    static PROBE: std::cell::OnceCell<Arc<BatchProbe>> = const { std::cell::OnceCell::new() };
}

pub(super) fn observe_batch() {
    PROBE.with(|probe| {
        let Some(probe) = probe.get() else { return };
        let mut workers = probe.workers.lock().unwrap();
        workers.insert(std::thread::current().id());
        probe.entered.notify_all();
        // Hold the first batch until another worker enters the second one.
        // A serial fallback times out instead of hanging the test suite.
        let (workers, _) = probe
            .entered
            .wait_timeout_while(workers, std::time::Duration::from_secs(10), |ids| {
                ids.len() < 2
            })
            .unwrap();
        assert_eq!(workers.len(), 2);
    });
}

use no_mistakes_core::codebase::check_facts::{collect_check_facts, CheckFactPlan};
use no_mistakes_core::codebase::dependencies::graph::GraphBuildPlan;
use no_mistakes_core::codebase::ts_resolver::{normalize_path, TsConfig};
use no_mistakes_core::codebase::ts_source::facts::TsFactPlan;

fn call_graph(root: &Path) -> DepGraph {
    let tsconfig = TsConfig {
        dir: root.to_path_buf(),
        paths_dir: root.to_path_buf(),
        ..Default::default()
    };
    DepGraph::build_with_plan(
        root,
        &tsconfig,
        GraphBuildPlan {
            calls: true,
            ..Default::default()
        },
    )
    .unwrap()
}

#[test]
fn file_batches_preserve_callback_order_and_global_ordinals() {
    let root = normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../test-cases/rules/query-reached-per-item/callback-param-edge-cases"),
    );
    let graph = call_graph(&root);
    let paths = [
        "barrel.mjs",
        "deep1.mjs",
        "deep2.mjs",
        "deep3.mjs",
        "deep4.mjs",
        "deep5.mjs",
        "helpers.mjs",
        "sink.mjs",
        "ts_entry.mts",
        "ts_legacy.ts",
    ]
    .map(|file| root.join("src").join(file));
    let facts = collect_check_facts(
        &root,
        paths.to_vec(),
        CheckFactPlan {
            graph: TsFactPlan {
                value_flow: true,
                function_calls: true,
                per_item_calls: true,
                ..Default::default()
            },
            ..Default::default()
        },
    );
    let probe = Arc::new(BatchProbe::default());
    let workers = Arc::clone(&probe);
    let batches = rayon::ThreadPoolBuilder::new()
        .num_threads(2)
        .start_handler(move |_| {
            PROBE.with(|slot| {
                slot.get_or_init(|| Arc::clone(&workers));
            });
        })
        .build()
        .unwrap()
        .install(|| files::collect_with(&graph, &facts, observe_batch));
    assert_eq!(probe.workers.lock().unwrap().len(), 2);
    assert_eq!(
        batches
            .iter()
            .map(|batch| batch.calls.len())
            .collect::<Vec<_>>(),
        [8, 2]
    );
    assert_eq!(
        batches
            .iter()
            .flat_map(|batch| batch.calls.keys())
            .collect::<Vec<_>>(),
        paths.iter().collect::<Vec<_>>()
    );
    assert!(batches.iter().all(|batch| !batch.direct.is_empty()));
    let build = |workers| {
        rayon::ThreadPoolBuilder::new()
            .num_threads(workers)
            .build()
            .unwrap()
            .install(|| PerItemParamIndex::build(&root, &Default::default(), &graph, &facts, None))
    };
    let serial = build(1);
    let parallel = build(4);
    assert_eq!(serial.file_call_indices, parallel.file_call_indices);
    assert_eq!(serial.file_params, parallel.file_params);
    assert_eq!(serial.file_eager, parallel.file_eager);
    assert_eq!(serial.positions.sites, parallel.positions.sites);
    assert_eq!(serial.positions.custom, parallel.positions.custom);
    assert_eq!(serial.callers_by_target, parallel.callers_by_target);
    assert!(!parallel.callers_by_target.is_empty());
    for (key, ordinals) in &parallel.callers_by_target {
        assert!(ordinals.is_sorted());
        for &ordinal in ordinals {
            assert!(graph.resolved_call_sites()[ordinal]
                .target_nodes()
                .any(|node| node_callable_key(&facts, node).as_ref() == Some(key)));
        }
    }
    let direct = |index: &PerItemParamIndex| {
        index
            .direct_params
            .iter()
            .map(|site| {
                (
                    site.file.clone(),
                    site.offset,
                    site.owner,
                    site.param_idx,
                    site.iter_site.clone(),
                )
            })
            .collect::<Vec<_>>()
    };
    let actual = direct(&parallel);
    assert_eq!(actual, direct(&serial));
    assert!(actual.is_sorted_by(|left, right| left.0 <= right.0));
    let expected_files: Vec<_> = batches
        .iter()
        .flat_map(|batch| batch.direct.values().flatten().map(|site| &site.file))
        .collect();
    assert_eq!(
        actual.iter().map(|item| &item.0).collect::<Vec<_>>(),
        expected_files
    );
}

#[test]
fn offset_lookup_includes_all_equal_positions_and_no_neighbors() {
    let root = normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../test-cases/rules/query-reached-per-item/fixture"),
    );
    let graph = call_graph(&root);
    let mut sites = graph.resolved_call_sites()[..4].to_vec();
    for (site, offset) in sites.iter_mut().zip([1, 3, 3, 5]) {
        site.offset = offset;
    }
    let mut matches = super::super::eager::at_offset(&sites, 3);
    assert!(std::ptr::eq(matches.next().unwrap(), &sites[1]));
    assert!(std::ptr::eq(matches.next().unwrap(), &sites[2]));
    assert!(matches.next().is_none());
    assert!(super::super::eager::at_offset(&sites, 2).next().is_none());
}
