use super::is_finite_validator;
use super::RegistryRoutes;
use crate::sql_cross_file::fixtures::from_typed_maps;
use crate::sql_cross_file::fixtures::TsFileFacts;
use crate::sql_cross_file::fixtures::{CheckFactMap, CheckFileFacts};
use crate::sql_cross_file::fixtures::{EdgeKind, NodeId};
use no_mistakes_ts_facts::extract::{
    CallableId, ExportedBinding, ImportedBinding, ImportedBindingKind, ValueExpression,
};
use std::path::PathBuf;
use std::sync::Arc;

#[test]
fn member_callees_are_not_finite_validators() {
    let graph = crate::sql_cross_file::fixtures::DepGraph::default();
    let callee = ValueExpression::Member(
        std::sync::Arc::new(ValueExpression::Named {
            name: "schema".into(),
            scope: None,
            offset: 0,
            context: None,
        }),
        "toLowerCase".into(),
    );
    assert!(!is_finite_validator(
        &graph,
        &CheckFactMap::default(),
        &RegistryRoutes::new(&CheckFactMap::default()),
        &PathBuf::from("/repo/src/query.ts"),
        &callee
    ));
}

fn named(name: &str) -> ValueExpression {
    ValueExpression::Named {
        name: name.into(),
        scope: None,
        offset: 0,
        context: None,
    }
}

#[test]
fn imported_literal_helpers_and_parse_errors_are_classified() {
    let importer = PathBuf::from("/repo/src/query.ts");
    let producer = PathBuf::from("/repo/src/schema.ts");
    let mut facts = CheckFactMap::default();
    facts.ts.insert(
        importer.clone(),
        CheckFileFacts {
            ts: Arc::new(TsFileFacts {
                imported_bindings: vec![ImportedBinding {
                    specifier: "./schema".into(),
                    local: "schemaOf".into(),
                    imported: "schemaOf".into(),
                    kind: ImportedBindingKind::Named,
                    is_type_only: false,
                }],
                ..Default::default()
            }),
            ..Default::default()
        }
        .into(),
    );
    facts.ts.insert(
        producer.clone(),
        CheckFileFacts {
            ts: Arc::new(TsFileFacts {
                exported_bindings: vec![ExportedBinding {
                    specifier: None,
                    local: "schemaOf".into(),
                    exported: "schemaOf".into(),
                }],
                callable_scope_ids: vec![(CallableId(1), "schemaOf".into())],
                value_flow: no_mistakes_ts_facts::extract::ValueFlowFacts {
                    returns: vec![(CallableId(1), ValueExpression::Unknown)],
                    ..Default::default()
                },
                ..Default::default()
            }),
            ..Default::default()
        }
        .into(),
    );
    let graph = from_typed_maps(
        [(
            NodeId::file(&importer),
            vec![(NodeId::file(&producer), EdgeKind::Import)],
        )]
        .into_iter()
        .collect(),
    );
    assert!(is_finite_validator(
        &graph,
        &facts,
        &RegistryRoutes::new(&facts),
        &importer,
        &named("schemaOf")
    ));
    facts.ts.insert(
        producer,
        CheckFileFacts {
            ts: Arc::new(TsFileFacts {
                parse_error: Some("boom".into()),
                ..Default::default()
            }),
            ..Default::default()
        }
        .into(),
    );
    assert!(!is_finite_validator(
        &graph,
        &facts,
        &RegistryRoutes::new(&facts),
        &importer,
        &named("schemaOf")
    ));
}

#[test]
fn local_named_callees_without_facts_or_with_parse_errors_are_not_finite() {
    let file = PathBuf::from("/repo/src/query.ts");
    let graph = crate::sql_cross_file::fixtures::DepGraph::default();
    let absent = CheckFactMap::default();
    assert!(!is_finite_validator(
        &graph,
        &absent,
        &RegistryRoutes::new(&absent),
        &file,
        &named("schemaOf")
    ));
    let mut facts = CheckFactMap::default();
    facts.ts.insert(
        file.clone(),
        CheckFileFacts {
            ts: Arc::new(TsFileFacts {
                parse_error: Some("boom".into()),
                ..Default::default()
            }),
            ..Default::default()
        }
        .into(),
    );
    assert!(!is_finite_validator(
        &graph,
        &facts,
        &RegistryRoutes::new(&facts),
        &file,
        &named("schemaOf")
    ));
}

#[test]
#[cfg(feature = "test-instrumentation")]
fn helper_summaries_are_built_once_for_hits_and_misses() {
    let file = PathBuf::from("lookup.ts");
    let graph = crate::sql_cross_file::fixtures::DepGraph::default();
    let mut facts = CheckFactMap::default();
    facts.ts.insert(
        file.clone(),
        Arc::new(CheckFileFacts {
            ts: Arc::new(TsFileFacts {
                callable_bindings: vec![(0, "column".into(), CallableId(1))],
                value_flow: no_mistakes_ts_facts::extract::ValueFlowFacts {
                    returns: vec![(CallableId(1), ValueExpression::Unknown)],
                    ..Default::default()
                },
                ..Default::default()
            }),
            ..Default::default()
        }),
    );
    let routes = RegistryRoutes::new(&facts);
    for _ in 0..100 {
        assert!(is_finite_validator(
            &graph,
            &facts,
            &routes,
            &file,
            &named("column")
        ));
        assert_eq!(
            super::forwarded_argument(&graph, &facts, &routes, &file, &named("missing"), false),
            None
        );
    }
    assert_eq!(routes.helper_builds.get(), 1);
}

#[test]
fn repeated_record_hits_and_misses_scan_each_fact_once() {
    use crate::sql_cross_file::fixtures::{collect_ts_facts, rule_fixture_root};
    let file = rule_fixture_root("postgres-no-unbounded-sql-identifier")
        .join("helper-closed-returns/query.ts");
    let mut facts = collect_ts_facts(std::slice::from_ref(&file));
    let flow = &mut facts.get_mut(&file).unwrap().value_flow;
    for position in 0..100 {
        let name = if position % 2 == 0 {
            "tables"
        } else {
            "changed"
        };
        flow.identifiers
            .record_returns
            .insert(position, (0, name.to_owned()));
    }
    let mut visits = 0;
    let records = super::finite::closed_records(flow, || visits += 1);
    assert!(records.contains(&(0, "tables")));
    assert!(!records.contains(&(0, "changed")));
    assert_eq!(
        visits,
        flow.parameters.len()
            + flow.bindings.len()
            + flow.closed_string_registries.len()
            + flow.registry_mutations.len()
    );
}
