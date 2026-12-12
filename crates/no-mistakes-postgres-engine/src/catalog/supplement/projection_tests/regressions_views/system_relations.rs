use super::super::super::{supplement_from_value, CatalogTreatment};
use super::{fixture_root, load};
use crate::SchemaState;
use no_mistakes_postgres_sql::extract_migration_facts;

#[test]
fn generated_pg_catalog_evidence_rejects_extension_namesake_column_evidence() {
    let result = load("view-reconciliation.sql", "view-reconciliation.json");
    let conflict = result
        .conflicts
        .iter()
        .find(|conflict| conflict.object == "view:public.extension_counter_ids")
        .unwrap();
    assert_eq!(conflict.field, "definition");
    let sql = result.project(CatalogTreatment::Sql).unwrap();
    let view = sql.view_relation("extension_counter_ids").unwrap();
    assert_eq!(view.columns.as_ref().unwrap()["id"].data_type, "integer");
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
    let sql = result.project(CatalogTreatment::Sql).unwrap();
    let view = sql.view_relation("legacy_system_shadow_names").unwrap();
    assert_eq!(view.columns.as_ref().unwrap()["tmplname"].data_type, "text");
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
    let sql = result.project(CatalogTreatment::Sql).unwrap();
    let view = sql.view_relation("boolean_literal_ids").unwrap();
    assert_eq!(
        view.columns.as_ref().unwrap()["?column?"].data_type,
        "boolean"
    );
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
    let sql = result.project(CatalogTreatment::Sql).unwrap();
    let view = sql.view_relation("unicode_key_ids").unwrap();
    assert_eq!(view.columns.as_ref().unwrap()["k"].data_type, "integer");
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

#[test]
fn keyword_view_columns_reconcile_only_with_column_references() {
    let result = load("view-keywords.sql", "view-keywords.json");
    let mut conflicts: Vec<_> = result
        .conflicts
        .iter()
        .filter(|conflict| conflict.field == "definition")
        .map(|conflict| conflict.object.as_str())
        .collect();
    conflicts.sort_unstable();
    assert_eq!(
        conflicts,
        [
            "view:public.bare_schema",
            "view:public.bare_user",
            "view:public.sort_keyword",
        ]
    );
}
