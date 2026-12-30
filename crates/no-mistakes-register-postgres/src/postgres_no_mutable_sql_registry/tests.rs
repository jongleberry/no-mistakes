use super::check_with_graph;
use super::writes::mutated_exports;

// Output cases moved to cli_postgres_snapshot_no_mutable_sql_registry.
use no_mistakes_core::codebase::check_facts::{CheckFactMap, CheckFileFacts};
use no_mistakes_core::codebase::dependencies::graph::test_support::from_raw_maps;
use no_mistakes_core::codebase::ts_source::facts::TsFileFacts;
use std::path::PathBuf;
use std::sync::Arc;

#[test]
fn member_writes_abstain_without_facts_or_when_the_writer_did_not_parse() {
    let writer = PathBuf::from("/repo/src/mutate.ts");
    let missing = PathBuf::from("/repo/src/missing.ts");
    let mut facts = {
        let mut __init = CheckFactMap::default();
        __init.graph_files_complete = true;
        __init.graph_files = vec![missing, writer.clone()];
        __init
    };
    facts.ts.insert(
        writer,
        {
            let mut __init = CheckFileFacts::default();
            __init.ts = Arc::new({
                let mut __init = TsFileFacts::default();
                __init.parse_error = Some("boom".into());
                __init
            });
            __init
        }
        .into(),
    );
    let graph = from_raw_maps(
        PathBuf::from("/repo"),
        Default::default(),
        Default::default(),
    );
    assert!(mutated_exports(&graph, &facts, &super::RegistryRoutes::new(&facts)).is_empty());
    assert!(check_with_graph(
        &PathBuf::from("/repo"),
        &no_mistakes_core::config::v2::NoMistakesConfig::default(),
        Some(&graph),
        &facts,
    )
    .unwrap()
    .is_empty());
}
