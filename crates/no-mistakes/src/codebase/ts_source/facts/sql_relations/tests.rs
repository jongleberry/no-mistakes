use super::*;
use crate::codebase::ts_source::facts::collect::test_support::collect_file_facts_with_sources;
use crate::codebase::ts_source::{FileInventory, SourceStore};

fn tag(module: &str) -> Vec<TrustedSqlTag> {
    vec![TrustedSqlTag {
        module: module.to_string(),
        name: "sql".to_string(),
    }]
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
        &tag("@example/db"),
    );
    // Merging keeps one entry for each tag list of a file.
    named.include(targets.clone());
    named.include(targets);
    let unnamed = TsFactContext::new(path.parent().unwrap());

    let files = FileInventory::from_paths(std::slice::from_ref(&path));
    let sources = SourceStore::new(Arc::new(files));
    let read = |plan, context| {
        collect_file_facts_with_sources(&path, plan, context, &sources)
            .unwrap()
            .sql_relations
    };

    assert_eq!(read(asked, &named).unwrap().len(), 1);
    assert!(read(asked, &unnamed).is_none());
    assert!(read(TsFactPlan::default(), &named).is_none());
    assert!(!TsFactPlan::default().covers(asked));
    assert!(asked.covers(asked));
}
