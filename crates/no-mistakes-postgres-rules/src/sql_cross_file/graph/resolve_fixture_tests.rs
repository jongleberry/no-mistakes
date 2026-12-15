use super::*;
use crate::sql_cross_file::fixtures::collect_ts_facts;
use crate::sql_cross_file::fixtures::DepGraph;
use crate::sql_cross_file::fixtures::{CheckFactMap, CheckFileFacts};
use no_mistakes_ts_facts::path_norm::normalize_path;
use std::path::PathBuf;
use std::sync::Arc;

fn prepared() -> (CheckFactMap, DepGraph, PathBuf) {
    let root = normalize_path(
        &crate::sql_cross_file::fixtures::rule_fixture_root("postgres-no-unbounded-sql-identifier")
            .join("3304-crossfile-resolve"),
    );
    let files: Vec<_> = [
        "src/consumer.ts",
        "src/barrel.ts",
        "src/catalog.ts",
        "src/ambiguous-consumer.ts",
        "src/ambiguous.ts",
        "src/other.ts",
    ]
    .iter()
    .map(|file| root.join(file))
    .collect();
    let facts = CheckFactMap {
        files: files.clone(),
        ts: collect_ts_facts(&files)
            .into_iter()
            .map(|(file, ts)| {
                assert!(ts.parse_error.is_none(), "{file:?}: {:?}", ts.parse_error);
                (
                    file,
                    CheckFileFacts {
                        ts: Arc::new(ts),
                        ..Default::default()
                    }
                    .into(),
                )
            })
            .collect(),
    };
    let graph = DepGraph::fixture(&facts);
    (facts, graph, root)
}

#[test]
fn saved_imports_resolve_unique_aliases_and_reject_ambiguous_star_exports() {
    let (facts, graph, root) = prepared();
    let consumer = root.join("src/consumer.ts");
    let unique = unique_export(
        &graph,
        &facts,
        &RegistryRoutes::new(&facts),
        &consumer,
        "registry",
    )
    .unwrap();
    assert_eq!(unique.producer, root.join("src/catalog.ts"));
    assert_eq!(unique.exported, "TABLE_NAMES");

    let table = unique_type_export(&graph, &facts, &consumer, "TableName").unwrap();
    assert_eq!(table.producer, root.join("src/catalog.ts"));
    assert_eq!(table.exported, "TableName");

    let ambiguous_consumer = root.join("src/ambiguous-consumer.ts");
    let candidates = possible_exports(&graph, &facts, &ambiguous_consumer, "TABLE_NAMES");
    assert_eq!(candidates.len(), 2);
    assert_eq!(
        candidates
            .iter()
            .map(|item| item.producer.clone())
            .collect::<Vec<_>>(),
        [root.join("src/catalog.ts"), root.join("src/other.ts")]
    );
    assert!(unique_export(
        &graph,
        &facts,
        &RegistryRoutes::new(&facts),
        &ambiguous_consumer,
        "TABLE_NAMES"
    )
    .is_none());
}
