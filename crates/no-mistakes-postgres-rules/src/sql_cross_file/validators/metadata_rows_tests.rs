use super::*;
use crate::sql_cross_file::fixtures::CheckFileFacts;
use crate::sql_cross_file::fixtures::{CheckFactMap, DepGraph};

use crate::sql_cross_file::fixtures::collect_ts_facts;
use no_mistakes_ts_facts::path_norm::normalize_path;
use std::path::PathBuf;
use std::sync::Arc;

pub(super) struct Prepared {
    file: PathBuf,
    facts: CheckFactMap,
    graph: DepGraph,
}

pub(super) fn prepared(name: &str) -> Prepared {
    let root = normalize_path(&PathBuf::from(env!("CARGO_MANIFEST_DIR")).join(
        "../../test-cases/rules/postgres-no-unbounded-sql-identifier/fixture/issue-3073-guards",
    ));
    let file = root.join("src").join(name);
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
    Prepared { file, facts, graph }
}

#[test]
fn row_field_proofs_require_the_canonical_closed_helper_and_support_scalar_aliases() {
    let Prepared { file, facts, graph } = prepared("metadata-row-helpers.ts");
    let ts = facts.get_ts_facts(&file).unwrap();
    let bindings = Bindings::new(&facts).with_graph(&graph);
    let calls: Vec<_> = ts
        .value_flow
        .calls
        .iter()
        .filter(|call| call.source_callee == "getRowOrThrow")
        .collect();
    assert_eq!(calls.len(), 5);
    for call in calls {
        let value = ValueExpression::Call(call.offset, call.end);
        assert!(projection(
            &graph,
            &facts,
            &bindings,
            &file,
            &value,
            &["table".into()]
        ));
        assert!(projection(
            &graph,
            &facts,
            &bindings,
            &file,
            &ValueExpression::Member(Arc::new(value.clone()), "schema".into()),
            &[]
        ));
        assert!(!projection(
            &graph,
            &facts,
            &bindings,
            &file,
            &value,
            &["missing".into()]
        ));
    }
    let aliases: Vec<_> = ts
        .value_flow
        .bindings
        .iter()
        .filter(|binding| binding.name == "table")
        .collect();
    assert_eq!(aliases.len(), 2);
    for alias in aliases {
        assert!(projection(
            &graph,
            &facts,
            &bindings,
            &file,
            &alias.value,
            &[]
        ));
    }
    let empty_graph = crate::sql_cross_file::fixtures::DepGraph::default();
    let call = ts
        .value_flow
        .calls
        .iter()
        .find(|call| call.source_callee == "getRowOrThrow")
        .unwrap();
    assert!(!projection(
        &empty_graph,
        &facts,
        &bindings,
        &file,
        &ValueExpression::Call(call.offset, call.end),
        &["table".into()]
    ));
}

#[test]
fn same_named_parameter_calls_do_not_inherit_the_module_helper_proof() {
    let Prepared {
        file, facts, graph, ..
    } = prepared("metadata-row-shadow.ts");
    let ts = facts.get_ts_facts(&file).unwrap();
    assert_eq!(ts.value_flow.metadata_row_helpers.len(), 1);
    let call = ts
        .value_flow
        .calls
        .iter()
        .find(|call| call.source_callee == "scopedRow")
        .unwrap();
    let bindings = Bindings::new(&facts).with_graph(&graph);
    assert!(!projection(
        &graph,
        &facts,
        &bindings,
        &file,
        &ValueExpression::Call(call.offset, call.end),
        &["table".into()]
    ));
}

#[path = "metadata_rows_boundary_tests.rs"]
mod boundary_tests;
