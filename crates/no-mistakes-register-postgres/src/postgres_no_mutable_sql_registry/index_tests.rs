use super::super::postgres_sql_cross_file::{registry_route, RegistryRoutes};
use super::check_with_graph;
use super::writes::writer_index;
use no_mistakes_core::codebase::check_facts::{CheckFactMap, CheckFileFacts};
use no_mistakes_core::codebase::dependencies::extract::ValueExpression;
use no_mistakes_core::codebase::dependencies::graph::test_support::from_typed_maps;
use no_mistakes_core::codebase::dependencies::graph::{EdgeKind, NodeId, TsFactLookup};
use no_mistakes_core::codebase::ts_source::facts::{collect_ts_facts, TsFactPlan};
use std::path::PathBuf;
use std::sync::Arc;

fn fixture_root(name: &str) -> PathBuf {
    no_mistakes_core::codebase::ts_resolver::normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../test-cases/rules/postgres-no-mutable-sql-registry/fixture")
            .join(name),
    )
}

fn collect_facts(files: Vec<PathBuf>) -> CheckFactMap {
    let collected = collect_ts_facts(
        &files,
        TsFactPlan {
            imports: true,
            function_calls: true,
            value_flow: true,
            ..Default::default()
        },
    );
    let mut facts = CheckFactMap::default();
    facts.files = files;
    for (file, ts) in collected {
        let mut entry = CheckFileFacts::default();
        entry.ts = Arc::new(ts);
        facts.ts.insert(file, Arc::new(entry));
    }
    facts
}

#[test]
fn many_require_routes_index_fact_rows_and_edges_once() {
    let root = fixture_root("fail-many-const-requires");
    let writer = root.join("src/mutate.ts");
    let producer = root.join("src/tables.ts");
    let facts = collect_facts(vec![writer.clone(), producer.clone()]);
    let mut forward = no_mistakes_core::fx::fx_map();
    forward.insert(
        NodeId::file(&writer),
        vec![(NodeId::file(&producer), EdgeKind::Require)],
    );
    let graph = from_typed_maps(root, forward, Default::default());
    let routes = RegistryRoutes::new(&facts);
    // Cold, unused route indexes do not visit or retain any fact rows.
    assert_eq!(routes.work.get(), [0; 3]);
    let ts = facts.get_ts_facts(&writer).unwrap();
    let write_index = writer_index(ts).unwrap();
    let bindings = &ts.value_flow.bindings;
    assert_eq!(bindings.len(), 96);
    let mut first = None;
    for _ in 0..2 {
        for binding in bindings {
            assert!(write_index.member_write(&binding.name));
            let members = if matches!(binding.value, ValueExpression::Member(_, _)) {
                Vec::new()
            } else {
                vec!["tables".into()]
            };
            let result = registry_route(&graph, &routes, &writer, &binding.name, &members)
                .unwrap_or_else(|| {
                    panic!(
                        "missing {} {:?}; work {:?}",
                        binding.name,
                        binding.value,
                        routes.work.get()
                    )
                });
            assert_eq!(result.producer, producer);
            assert_eq!(result.exported, "tables");
        }
        let work = routes.work.get();
        assert_eq!(work[0], 2, "each demanded file is indexed once");
        assert_eq!(
            work[2], 1,
            "the require edge projection is shared across bindings"
        );
        assert!(
            work[1] <= 5 * 96 + 8,
            "actual fact/edge row visits: {work:?}"
        );
        assert!(
            write_index.work > 0 && write_index.work <= 8 * 96,
            "writer row visits: {}",
            write_index.work
        );
        if let Some(prior) = first {
            assert_eq!(work, prior, "lookups must not rebuild indexes");
        }
        first = Some(work);
    }
}

#[test]
fn mixed_import_and_require_routes_keep_typed_targets() {
    let root = fixture_root("mixed-import-require");
    let writer = root.join("src/mutate.ts");
    let esm = root.join("src/esm.ts");
    let common = root.join("src/common.ts");
    let facts = collect_facts(vec![writer.clone(), esm.clone(), common.clone()]);
    let writer_facts = facts.get_ts_facts(&writer).unwrap();
    assert_eq!(writer_facts.imported_bindings.len(), 1);
    assert_eq!(writer_facts.imported_bindings[0].local, "esm");
    assert_eq!(writer_facts.value_flow.commonjs_imported_bindings.len(), 1);
    assert_eq!(
        writer_facts.value_flow.commonjs_imported_bindings[0].local,
        "cjs"
    );
    let graph = from_typed_maps(
        root,
        [(
            NodeId::file(&writer),
            vec![
                (NodeId::file(&esm), EdgeKind::Import),
                (NodeId::file(&common), EdgeKind::Require),
            ],
        )]
        .into_iter()
        .collect(),
        Default::default(),
    );
    let routes = RegistryRoutes::new(&facts);
    for _ in 0..2 {
        for (local, producer) in [("esm", &esm), ("cjs", &common)] {
            let result = registry_route(&graph, &routes, &writer, local, &["tables".into()])
                .unwrap_or_else(|| panic!("missing {local} typed route"));
            assert_eq!(&result.producer, producer);
            assert_eq!(result.exported, "tables");
        }
        assert_eq!(routes.work.get()[2], 2, "each edge kind projects once");
    }
}

#[test]
fn ordinary_esm_lookup_does_not_build_require_or_export_indexes() {
    let root = fixture_root("fail-many-const-requires");
    let file = root.join("src/query.ts");
    let facts = collect_facts(vec![file.clone()]);
    let graph = from_typed_maps(root.clone(), Default::default(), Default::default());
    let routes = RegistryRoutes::new(&facts);
    assert_eq!(routes.work.get(), [0; 3]);
    for _ in 0..2 {
        assert!(registry_route(&graph, &routes, &file, "notARequire", &[]).is_none());
        // Only the two import rows are demanded: the raw query call is not read.
        assert_eq!(routes.work.get(), [1, 2, 0]);
    }
}

#[test]
fn check_with_graph_reports_mutated_commonjs_registry() {
    let (root, config, graph, facts) = super::tests::registry_fixture("fail-many-const-requires");
    let findings = check_with_graph(&root, &config, Some(&graph), &facts).unwrap();
    super::tests::assert_registry_finding(&findings, 3);
}
