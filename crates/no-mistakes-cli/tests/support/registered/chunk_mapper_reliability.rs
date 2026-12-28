use no_mistakes_core::codebase::check_facts::{collect_check_facts, CheckFactPlan};
use no_mistakes_core::codebase::dependencies::graph::TsFactLookup;
use no_mistakes_core::codebase::ts_resolver::normalize_path;
use no_mistakes_core::codebase::ts_source::facts::TsFactPlan;
use no_mistakes_core::diagnostics::{
    ensure_ts_facts_hooks_registered, with_observer, InvocationObserver,
};
use no_mistakes_rules_testing::test_reliability::SourceDemand;
use std::path::PathBuf;
use std::sync::Arc;

#[test]
fn chunk_mapper_reuses_prepared_semantics_and_only_builds_on_demand() {
    ensure_ts_facts_hooks_registered();
    let root = normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../test-cases/rules/query-reached-per-item/bounded-shapes/chunk-clamped"),
    );
    for (name, reliability, expected_counts) in [
        ("lexical-batch.mts", true, (1, 0)),
        ("lexical-batch.mts", false, (0, 1)),
        ("carry-8.mts", false, (0, 0)),
        ("carry-32.mts", false, (0, 0)),
        ("slice-element-write.mts", false, (0, 0)),
    ] {
        let file = root.join(name);
        assert!(file.is_file(), "{}", file.display());
        let test_reliability_paths = if reliability {
            [(
                file.clone(),
                SourceDemand {
                    standard_tests: true,
                    ..Default::default()
                },
            )]
            .into_iter()
            .collect()
        } else {
            Default::default()
        };
        let observer = InvocationObserver::new(true);
        let facts = with_observer(Some(observer.clone()), || {
            collect_check_facts(
                &root,
                vec![file.clone()],
                CheckFactPlan {
                    graph: TsFactPlan {
                        function_calls: true,
                        query_chunk_proofs: true,
                        ..Default::default()
                    },
                    test_reliability_paths: Arc::new(test_reliability_paths),
                    ..Default::default()
                },
            )
        });
        let work = observer.snapshot().work;
        let count = |metric| work.get(metric).copied().unwrap_or(0);
        assert_eq!(
            (
                count("ts_facts.prepared_semantic_builds"),
                count("ts_facts.chunk_mapper_semantic_builds"),
            ),
            expected_counts,
            "{name}, reliability={reliability}",
        );
        let calls = &facts.get_ts_facts(&file).unwrap().per_item_calls;
        if let Some(size) = match name {
            "carry-8.mts" => Some(8),
            "carry-32.mts" => Some(32),
            _ => None,
        } {
            let assignments = count("ts_facts.chunk_assignments");
            assert_eq!(
                assignments,
                2 * size,
                "{name} needs one pass and one replay"
            );
            assert!(calls
                .iter()
                .any(|call| call.callee == "read" && !call.bounded_batch));
        }
        assert!(calls
            .iter()
            .any(|call| call.callee == "read" && call.bounded_batch));
    }
}
