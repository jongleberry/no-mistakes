use super::super::super::{supplement_from_file, CatalogTreatment};
use super::{catalog_fixture_root, load};
use crate::test_support::FsSources;
use crate::SchemaState;
use no_mistakes_postgres_sql::{extract_migration_facts, SchemaCoverageCategory as Category};

#[test]
fn unprojected_view_comment_removal_wins_in_sql_projection() {
    let dir = catalog_fixture_root();
    let sql = "unprojected-view-comment.sql";
    let facts = extract_migration_facts(&std::fs::read_to_string(dir.join(sql)).unwrap());
    let state = SchemaState::from_named_files(&[(sql, &facts)]);
    let result = supplement_from_file(
        &state,
        Some("public"),
        &dir,
        "unprojected-view-comment.json",
        &FsSources,
    )
    .unwrap();

    let conflict = result
        .conflicts
        .iter()
        .find(|conflict| conflict.object == "view:public.account_ids")
        .unwrap();
    assert_eq!(conflict.field, "comment");
    assert_eq!(conflict.migration.line, 3);
    assert!(conflict.migration_value.is_null());
    assert_eq!(conflict.catalog_value, "stale catalog comment");
    assert!(result
        .resolved
        .get(&("public".into(), "account_ids".into()))
        .unwrap()
        .contains(&Category::Columns));
    assert_eq!(
        result
            .project(CatalogTreatment::Sql)
            .unwrap()
            .view_relation("account_ids")
            .unwrap()
            .comment,
        None
    );
    assert_eq!(
        result
            .project(CatalogTreatment::Database)
            .unwrap()
            .view_relation("account_ids")
            .unwrap()
            .comment
            .as_deref(),
        Some("stale catalog comment")
    );
    assert!(result
        .project(CatalogTreatment::Skip)
        .unwrap()
        .view_relation("account_ids")
        .is_none());
}

#[test]
fn unprojected_materialized_views_reconcile_independent_index_evidence() {
    let result = load("view-reconciliation.sql", "view-reconciliation.json");
    let drift = result
        .conflicts
        .iter()
        .find(|conflict| {
            conflict.object == "index:public.drifted_account_ids.drifted_account_ids_id_idx"
        })
        .unwrap();
    assert_eq!(drift.field, "structure");
    assert!(drift.catalog_value.is_null());
    assert!(result.conflicts.iter().any(|conflict| {
        conflict.object == "index:public.drifted_account_ids.database_only_idx"
            && conflict.field == "structure"
            && conflict.migration_value.is_null()
    }));

    let sql = result.project(CatalogTreatment::Sql).unwrap();
    for name in ["cached_account_ids", "drifted_account_ids"] {
        let view = sql.view_relation(name).unwrap();
        assert_eq!(
            view.indexes.as_ref().unwrap()[0].name,
            format!("{name}_id_idx")
        );
        assert!(!view.indexes.as_ref().unwrap()[0].valid);
    }
    let database = result.project(CatalogTreatment::Database).unwrap();
    assert!(database
        .view_relation("drifted_account_ids")
        .unwrap()
        .indexes
        .as_ref()
        .unwrap()
        .iter()
        .any(|index| index.name == "database_only_idx"));
}

#[test]
fn catalog_missing_a_view_conflicts_and_database_projection_removes_it() {
    let result = load("view-reconciliation.sql", "view-reconciliation.json");
    let conflict = result
        .conflicts
        .iter()
        .find(|conflict| conflict.object == "view:public.missing_account_ids")
        .unwrap();
    assert_eq!(conflict.field, "presence");
    assert_eq!(conflict.migration_value, true);
    assert_eq!(conflict.catalog_value, false);
    assert!(result
        .project(CatalogTreatment::Sql)
        .unwrap()
        .view_relation("missing_account_ids")
        .is_some());
    assert!(result
        .project(CatalogTreatment::Database)
        .unwrap()
        .view_relation("missing_account_ids")
        .is_none());
}

#[test]
fn projectable_view_comment_conflict_keeps_the_replayed_comment() {
    let result = load("view-reconciliation.sql", "view-reconciliation.json");
    let conflict = result
        .conflicts
        .iter()
        .find(|conflict| conflict.object == "view:public.projected_account_ids")
        .unwrap();
    assert_eq!(conflict.field, "comment");
    assert_eq!(conflict.migration_value, "migration comment");
    assert_eq!(conflict.catalog_value, "catalog comment");
    assert!(!result.conflicts.iter().any(|conflict| {
        conflict.object == "view:public.projected_account_ids" && conflict.field == "definition"
    }));
    assert!(result
        .resolved
        .get(&("public".into(), "projected_account_ids".into()))
        .unwrap()
        .contains(&Category::Columns));
    assert_eq!(
        result
            .project(CatalogTreatment::Sql)
            .unwrap()
            .view_relation("projected_account_ids")
            .unwrap()
            .comment
            .as_deref(),
        Some("migration comment")
    );
    assert_eq!(
        result
            .project(CatalogTreatment::Database)
            .unwrap()
            .view_relation("projected_account_ids")
            .unwrap()
            .comment
            .as_deref(),
        Some("catalog comment")
    );
}

#[test]
fn unprojected_view_gap_stays_open_without_reconciled_column_evidence() {
    let dir = catalog_fixture_root();
    let sql = "unprojected-view-comment.sql";
    let facts = extract_migration_facts(&std::fs::read_to_string(dir.join(sql)).unwrap());
    let state = SchemaState::from_named_files(&[(sql, &facts)]);
    let result = supplement_from_file(
        &state,
        Some("public"),
        &dir,
        "unprojected-view-comment-no-columns.json",
        &FsSources,
    )
    .unwrap();
    assert!(!result
        .resolved
        .get(&("public".into(), "account_ids".into()))
        .unwrap()
        .contains(&Category::Columns));
    assert!(!result.has_complete_category(Category::Columns));
}
