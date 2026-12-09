use super::super::{supplement_from_file, supplement_from_value, CatalogTreatment};
use crate::test_support::FsSources;
use crate::SchemaState;
use no_mistakes_invocation::RepoPath;
use no_mistakes_postgres_sql::{extract_migration_facts, SchemaCoverageCategory as Category};
use std::path::{Path, PathBuf};

fn workspace_dir() -> &'static Path {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .ancestors()
        .nth(2)
        .unwrap()
}

fn fixture_root() -> PathBuf {
    RepoPath::parse("fixtures/postgres/schema-supplement")
        .unwrap()
        .to_os_path(workspace_dir())
}

fn catalog_fixture_root() -> PathBuf {
    RepoPath::parse("test-cases/codebase-analysis/postgres-catalog-supplement/fixture")
        .unwrap()
        .to_os_path(workspace_dir())
}

fn load(sql: &str, catalog: &str) -> super::super::CatalogSupplement {
    let dir = fixture_root();
    let facts = extract_migration_facts(&std::fs::read_to_string(dir.join(sql)).unwrap());
    let state = SchemaState::from_named_files(&[(sql, &facts)]);
    supplement_from_file(&state, Some("public"), &dir, catalog, &FsSources).unwrap()
}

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
        .is_empty());
}

#[test]
fn catalog_missing_a_view_conflicts_and_database_projection_removes_it() {
    let result = load("view-reconciliation.sql", "view-reconciliation.json");
    let conflict = result
        .conflicts
        .iter()
        .find(|conflict| conflict.object == "view:public.missing_account_ids")
        .unwrap();
    assert_eq!(conflict.field, "relationKind");
    assert_eq!(conflict.migration_value, "view");
    assert!(conflict.catalog_value.is_null());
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

#[test]
fn projectable_view_definition_conflict_rejects_stale_column_evidence() {
    let result = load("view-reconciliation.sql", "view-reconciliation.json");
    let conflict = result
        .conflicts
        .iter()
        .find(|conflict| conflict.object == "view:public.reshaped_account_ids")
        .unwrap();
    assert_eq!(conflict.field, "definition");
    assert_eq!(
        conflict.migration_value,
        "SELECT id FROM public.accounts WHERE id > 0"
    );
    assert_eq!(
        conflict.catalog_value,
        "SELECT id AS id FROM public.accounts"
    );

    let sql = result.project(CatalogTreatment::Sql).unwrap();
    let view = sql.view_relation("reshaped_account_ids").unwrap();
    assert_eq!(
        view.definition,
        "SELECT id FROM public.accounts WHERE id > 0"
    );
    assert!(view.columns.is_none());
    assert!(!result
        .resolved
        .get(&("public".into(), "reshaped_account_ids".into()))
        .unwrap()
        .contains(&Category::Columns));

    let database = result.project(CatalogTreatment::Database).unwrap();
    let view = database.view_relation("reshaped_account_ids").unwrap();
    assert_eq!(view.definition, "SELECT id AS id FROM public.accounts");
    assert_eq!(view.columns.as_ref().unwrap()["id"].data_type, "text");
}

#[test]
fn shadowed_cte_view_definition_conflict_rejects_column_evidence() {
    let result = load("view-reconciliation.sql", "view-reconciliation.json");
    let conflict = result
        .conflicts
        .iter()
        .find(|conflict| conflict.object == "view:public.shadowed_account_ids")
        .unwrap();
    assert_eq!(conflict.field, "definition");
    assert!(result
        .project(CatalogTreatment::Sql)
        .unwrap()
        .view_relation("shadowed_account_ids")
        .unwrap()
        .columns
        .is_none());
}

#[test]
fn pg_prefixed_application_table_reconciles_but_a_system_namesake_conflicts() {
    let result = load("view-reconciliation.sql", "view-reconciliation.json");
    assert!(!result.conflicts.iter().any(|conflict| {
        conflict.object == "view:public.pg_job_ids" && conflict.field == "definition"
    }));
    assert!(result
        .resolved
        .get(&("public".into(), "pg_job_ids".into()))
        .unwrap()
        .contains(&Category::Columns));

    let conflict = result
        .conflicts
        .iter()
        .find(|conflict| conflict.object == "view:public.system_shadow_ids")
        .unwrap();
    assert_eq!(conflict.field, "definition");
    assert!(result
        .project(CatalogTreatment::Sql)
        .unwrap()
        .view_relation("system_shadow_ids")
        .unwrap()
        .columns
        .is_none());
}

#[test]
fn nonrecursive_cte_definition_qualification_difference_reconciles_columns() {
    let result = load("view-reconciliation.sql", "view-reconciliation.json");
    assert!(!result.conflicts.iter().any(|conflict| {
        conflict.object == "view:public.cte_body_account_ids" && conflict.field == "definition"
    }));
    assert!(result
        .resolved
        .get(&("public".into(), "cte_body_account_ids".into()))
        .unwrap()
        .contains(&Category::Columns));
}

#[test]
fn recursive_cte_definition_qualification_difference_stays_a_conflict() {
    let result = load("view-reconciliation.sql", "view-reconciliation.json");
    let conflict = result
        .conflicts
        .iter()
        .find(|conflict| conflict.object == "view:public.recursive_shadowed_account_ids")
        .unwrap();
    assert_eq!(conflict.field, "definition");
    assert!(result
        .project(CatalogTreatment::Sql)
        .unwrap()
        .view_relation("recursive_shadowed_account_ids")
        .unwrap()
        .columns
        .is_none());
}

#[test]
fn redundant_output_alias_and_quotes_reconcile_column_evidence() {
    let result = load("view-reconciliation.sql", "view-reconciliation.json");
    assert!(!result.conflicts.iter().any(|conflict| {
        conflict.object == "view:public.redundant_alias_account_ids"
            && conflict.field == "definition"
    }));
    assert!(result
        .resolved
        .get(&("public".into(), "redundant_alias_account_ids".into()))
        .unwrap()
        .contains(&Category::Columns));
}

#[test]
fn generated_pg_catalog_evidence_rejects_extension_namesake_column_evidence() {
    let result = load("view-reconciliation.sql", "view-reconciliation.json");
    let conflict = result
        .conflicts
        .iter()
        .find(|conflict| conflict.object == "view:public.extension_counter_ids")
        .unwrap();
    assert_eq!(conflict.field, "definition");
    assert!(result
        .project(CatalogTreatment::Sql)
        .unwrap()
        .view_relation("extension_counter_ids")
        .unwrap()
        .columns
        .is_none());
}

#[test]
fn legacy_system_namesake_conflicts_without_generated_pg_catalog_evidence() {
    let dir = fixture_root();
    let sql = "view-reconciliation.sql";
    let facts = extract_migration_facts(&std::fs::read_to_string(dir.join(sql)).unwrap());
    let state = SchemaState::from_named_files(&[(sql, &facts)]);
    let mut catalog: serde_json::Value =
        serde_json::from_reader(std::fs::File::open(dir.join("view-reconciliation.json")).unwrap())
            .unwrap();
    catalog
        .as_object_mut()
        .unwrap()
        .remove("searchPathEvidence");
    let result = supplement_from_value(&state, Some("public"), catalog).unwrap();
    let conflict = result
        .conflicts
        .iter()
        .find(|conflict| conflict.object == "view:public.legacy_system_shadow_names")
        .unwrap();
    assert_eq!(conflict.field, "definition");
    assert!(result
        .project(CatalogTreatment::Sql)
        .unwrap()
        .view_relation("legacy_system_shadow_names")
        .unwrap()
        .columns
        .is_none());
}

#[test]
fn quoted_boolean_name_stays_distinct_from_a_boolean_literal() {
    let result = load("view-reconciliation.sql", "view-reconciliation.json");
    let conflict = result
        .conflicts
        .iter()
        .find(|conflict| conflict.object == "view:public.boolean_literal_ids")
        .unwrap();
    assert_eq!(conflict.field, "definition");
    assert!(result
        .project(CatalogTreatment::Sql)
        .unwrap()
        .view_relation("boolean_literal_ids")
        .unwrap()
        .columns
        .is_none());
}

#[test]
fn unicode_case_distinct_names_do_not_reconcile_column_evidence() {
    let result = load("view-reconciliation.sql", "view-reconciliation.json");
    let conflict = result
        .conflicts
        .iter()
        .find(|conflict| conflict.object == "view:public.unicode_key_ids")
        .unwrap();
    assert_eq!(conflict.field, "definition");
    assert!(result
        .project(CatalogTreatment::Sql)
        .unwrap()
        .view_relation("unicode_key_ids")
        .unwrap()
        .columns
        .is_none());
}

#[test]
fn keyword_output_alias_quotes_reconcile_column_evidence() {
    let result = load("view-reconciliation.sql", "view-reconciliation.json");
    assert!(!result.conflicts.iter().any(|conflict| {
        conflict.object == "view:public.keyword_alias_account_ids" && conflict.field == "definition"
    }));
    assert_eq!(
        result
            .project(CatalogTreatment::Sql)
            .unwrap()
            .view_relation("keyword_alias_account_ids")
            .unwrap()
            .columns
            .as_ref()
            .unwrap()["true"]
            .data_type,
        "integer"
    );
}
