use super::*;
use crate::codebase::ts_source::facts::collect::test_support::collect_file_facts_with_sources;
use crate::codebase::ts_source::{FileInventory, SourceStore};
use no_mistakes_postgres_engine::{EmbeddedSqlOptions, TrustedSqlTag};

fn target(module: &str, executors: Option<EmbeddedSqlOptions>) -> TemplateRelationOptions {
    TemplateRelationOptions {
        identifier_helpers: Default::default(),
        constants: Default::default(),
        tags: vec![TrustedSqlTag {
            module: module.to_string(),
            name: "sql".to_string(),
        }],
        executors,
    }
}

/// Only a plan that asks, for a file a request names, reads templates.
#[test]
fn sql_relations_are_read_only_for_a_requested_file() {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/codebase-analysis/sql-relations/fixture/src/matching.ts");
    let asked = TsFactPlan {
        sql_relations: true,
        ..TsFactPlan::default()
    };
    let mut named = TsFactContext::new(path.parent().unwrap());
    let mut targets = TsFactContext::default();
    add_target(
        Arc::make_mut(&mut targets.sql_relation_targets),
        &path,
        &target("@example/db", None),
    );
    let mut with_executors = TsFactContext::default();
    add_target(
        Arc::make_mut(&mut with_executors.sql_relation_targets),
        &path,
        &target(
            "@example/db",
            Some(EmbeddedSqlOptions::configured("@example/db", &[])),
        ),
    );
    // Merging keeps one entry per distinct option set of a file.
    named.include(targets.clone());
    named.include(targets);
    named.include(with_executors);
    let unnamed = TsFactContext::new(path.parent().unwrap());

    let files = FileInventory::from_paths(std::slice::from_ref(&path));
    let sources = SourceStore::new(Arc::new(files));
    let read = |plan, context| {
        collect_file_facts_with_sources(&path, plan, context, &sources)
            .unwrap()
            .sql_relations
    };

    assert_eq!(read(asked, &named).unwrap().len(), 2);
    assert!(read(asked, &unnamed).is_none());
    assert!(read(TsFactPlan::default(), &named).is_none());
    assert!(!TsFactPlan::default().covers(asked));
    assert!(asked.covers(asked));
}
