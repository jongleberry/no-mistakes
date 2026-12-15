use super::*;
use crate::sql_cross_file::fixtures::CheckFileFacts;
use crate::sql_cross_file::fixtures::{CheckFactMap, DepGraph};

use crate::sql_cross_file::fixtures::collect_ts_facts;
use no_mistakes_ts_facts::path_norm::normalize_path;
use std::path::PathBuf;
use std::sync::Arc;

pub(super) fn prepared() -> (PathBuf, CheckFactMap, DepGraph) {
    let root = normalize_path(&PathBuf::from(env!("CARGO_MANIFEST_DIR")).join(
        "../../test-cases/rules/postgres-no-unbounded-sql-identifier/fixture/issue-3073-guards",
    ));
    let file = root.join("src/metadata-helpers.ts");
    let prepared = collect_ts_facts(std::slice::from_ref(&file));
    let ts = prepared.get(&file).unwrap();
    assert!(ts.parse_error.is_none());
    let mut facts = CheckFactMap {
        files: vec![file.clone()],
        ..Default::default()
    };
    facts.ts.insert(
        file.clone(),
        CheckFileFacts {
            ts: Arc::new(ts.clone()),
            ..Default::default()
        }
        .into(),
    );
    let graph = DepGraph::fixture(&facts);
    (file, facts, graph)
}

#[test]
fn canonical_helper_calls_prove_only_guarded_static_metadata_fields() {
    let (file, facts, graph) = prepared();
    let ts = facts.get_ts_facts(&file).unwrap();
    for (name, expected, count) in [
        ("getTableOrThrow", true, 3),
        ("unchecked", false, 1),
        ("withFallback", false, 1),
        ("open", false, 1),
        ("asyncLookup", false, 1),
        ("objectLookup", false, 1),
        ("taintedLookup", false, 1),
        ("rawLookup", false, 1),
    ] {
        let calls: Vec<_> = ts
            .value_flow
            .calls
            .iter()
            .filter(|call| call.source_callee == name)
            .collect();
        assert_eq!(calls.len(), count, "{name}");
        for call in calls {
            assert_eq!(
                helper_call(&graph, &facts, &file, &call.callee),
                expected,
                "{name}"
            );
            assert_eq!(
                helper_call(
                    &graph,
                    &facts,
                    &file,
                    &ValueExpression::Call(call.offset, call.end)
                ),
                expected,
                "{name} binding"
            );
        }
    }
}

#[path = "metadata_boundary_tests.rs"]
mod boundary_tests;
