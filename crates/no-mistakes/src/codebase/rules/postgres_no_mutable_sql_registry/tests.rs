use super::writes::mutated_exports;

// Output cases moved to cli_postgres_snapshot_no_mutable_sql_registry.
use crate::codebase::check_facts::{CheckFactMap, CheckFileFacts};
use crate::codebase::dependencies::graph::test_support::from_raw_maps;
use crate::codebase::ts_source::facts::TsFileFacts;
use std::path::PathBuf;
use std::sync::Arc;

#[test]
fn member_writes_abstain_without_facts_or_when_the_writer_did_not_parse() {
    let writer = PathBuf::from("/repo/src/mutate.ts");
    let missing = PathBuf::from("/repo/src/missing.ts");
    let mut facts = CheckFactMap {
        graph_files_complete: true,
        graph_files: vec![missing, writer.clone()],
        ..Default::default()
    };
    facts.ts.insert(
        writer,
        CheckFileFacts {
            ts: Arc::new(TsFileFacts {
                parse_error: Some("boom".into()),
                ..Default::default()
            }),
            ..Default::default()
        }
        .into(),
    );
    let graph = from_raw_maps(
        PathBuf::from("/repo"),
        Default::default(),
        Default::default(),
    );
    assert!(mutated_exports(&graph, &facts, &super::RegistryRoutes::new(&facts)).is_empty());
}
