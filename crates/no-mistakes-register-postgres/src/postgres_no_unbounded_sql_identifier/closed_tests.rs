use super::proven;
use crate::postgres_sql_cross_file::SqlCall;
use crate::postgres_sql_cross_file::{compile, Bindings, Options, Provenance};
use no_mistakes_core::codebase::check_facts::{CheckFactMap, CheckFileFacts};
use no_mistakes_core::codebase::postgres::EmbeddedSqlCall;
use no_mistakes_core::codebase::ts_source::facts::TsFileFacts;
use std::path::PathBuf;
use std::sync::Arc;

#[test]
fn missing_facts_and_unmatched_calls_stay_unproven() {
    let opts = compile("postgres-no-unbounded-sql-identifier", &Options::default()).unwrap();
    let graph = no_mistakes_core::codebase::dependencies::graph::test_support::from_raw_maps(
        PathBuf::from("/repo"),
        Default::default(),
        Default::default(),
    );
    let file = PathBuf::from("src/query.ts");
    let embedded = EmbeddedSqlCall::default();
    let call = SqlCall {
        file: file.clone(),
        span: (10, 20),
        call: &embedded,
    };
    let reference = Provenance::Reference {
        name: "table".into(),
        scope: 0,
        offset: 0,
        members: Vec::new(),
    };
    let facts = CheckFactMap::default();
    let bindings = Bindings::new(&facts);
    assert!(!proven(
        &graph,
        &opts,
        &facts,
        &bindings,
        &call,
        &Provenance::ProcessEnv("SCHEMA".into()),
    ));
    assert!(!proven(&graph, &opts, &facts, &bindings, &call, &reference));

    let mut facts = CheckFactMap::default();
    facts.ts.insert(
        file.clone(),
        {
            let mut __init = CheckFileFacts::default();
            __init.ts = Arc::new(TsFileFacts::default());
            __init
        }
        .into(),
    );
    let bindings = Bindings::new(&facts);
    assert!(!proven(&graph, &opts, &facts, &bindings, &call, &reference));
}
