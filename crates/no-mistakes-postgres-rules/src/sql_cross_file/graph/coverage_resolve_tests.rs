use super::coverage_harness::*;
use super::*;
use crate::sql_cross_file::fixtures::collect_ts_facts;
use crate::sql_cross_file::fixtures::from_typed_maps;
use crate::sql_cross_file::fixtures::CheckFactMap;
use crate::sql_cross_file::fixtures::TsFileFacts;
use crate::sql_cross_file::fixtures::{EdgeKind, NodeId};
use no_mistakes_ts_facts::extract::{ImportedBinding, ValueFlowFacts, ValueType};
use std::path::PathBuf;

#[test]
fn type_and_namespace_resolution_reject_missing_ambiguous_and_unreadable_files() {
    let root = PathBuf::from("/repo");
    let importer = root.join("src/query.ts");
    let left = root.join("src/left.ts");
    let right = root.join("src/right.ts");
    let mut facts = CheckFactMap::default();
    assert!(unique_type_export(
        &from_typed_maps(Default::default()),
        &facts,
        &importer,
        "Row"
    )
    .is_none());
    insert(
        &mut facts,
        &importer,
        TsFileFacts {
            imported_bindings: vec![ImportedBinding {
                is_type_only: true,
                ..named_import("Row", "Row", "./left")
            }],
            ..Default::default()
        },
    );
    let empty = from_typed_maps(Default::default());
    assert!(unique_type_export(&empty, &facts, &importer, "Missing").is_none());
    assert!(unique_type_export(&empty, &facts, &importer, "Row").is_none());
    insert(
        &mut facts,
        &left,
        TsFileFacts {
            value_flow: ValueFlowFacts {
                type_exports: vec![export(None, "Row", "Row")],
                type_shapes: [("Row".into(), ValueType::Element("TABLES".into()))]
                    .into_iter()
                    .collect(),
                ..Default::default()
            },
            ..Default::default()
        },
    );
    insert(
        &mut facts,
        &right,
        TsFileFacts {
            value_flow: ValueFlowFacts {
                type_exports: vec![export(None, "Row", "Row")],
                ..Default::default()
            },
            ..Default::default()
        },
    );
    let forward = [(
        NodeId::file(&importer),
        vec![
            (NodeId::file(&left), EdgeKind::Import),
            (NodeId::file(&right), EdgeKind::Import),
        ],
    )]
    .into_iter()
    .collect();
    let graph = from_typed_maps(forward);
    assert!(unique_type_export(&graph, &facts, &importer, "Row").is_none());
    assert!(
        unique_namespace_member(&graph, &facts, &root.join("src/absent.ts"), "ns", "Row").is_none()
    );
    let missing = root.join("src/unreadable.ts");
    let failed = collect_ts_facts(std::slice::from_ref(&missing));
    let failed = failed.get(&missing).expect("missing source");
    assert!(failed.operational_error.is_some());
    assert!(failed.parse_error.is_some());
    assert!(failed.imported_bindings.is_empty());
    facts
        .ts
        .insert(importer.clone(), file_facts(failed.clone()));
    assert!(unique_namespace_member(&graph, &facts, &importer, "ns", "Row").is_none());
}
