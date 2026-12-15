use super::{classify, interpolations, text_tag, value_call_at, Bindings, SqlCall};
use crate::sql_cross_file::fixtures::CheckFactMap;
use no_mistakes_ts_facts::extract::ValueExpression;

use no_mistakes_postgres_engine::EmbeddedSqlCall;
use std::collections::BTreeSet;
use std::path::PathBuf;
use std::sync::Arc;

#[test]
fn missing_facts_and_unmatched_calls_add_no_identifier_provenance() {
    let file = PathBuf::from("query.ts");
    let facts = CheckFactMap::default();
    let graph = crate::sql_cross_file::fixtures::DepGraph::default();
    let bindings = Bindings::new(&facts);
    let sql = EmbeddedSqlCall::default();
    let call = SqlCall {
        file: file.clone(),
        span: (1, 2),
        call: &sql,
    };
    assert!(value_call_at(&facts, &file, 1, 2).is_none());
    assert!(interpolations(&graph, &facts, &call, &bindings).is_empty());
    assert!(text_tag::projection_span(
        &bindings,
        &file,
        &ValueExpression::Member(Arc::new(ValueExpression::Call(1, 2)), "text".into()),
    )
    .is_none());
    let mut out = BTreeSet::new();
    classify(
        &graph,
        &facts,
        &file,
        &ValueExpression::Call(1, 2),
        &mut out,
        &bindings,
    );
    assert!(out.is_empty());
}
