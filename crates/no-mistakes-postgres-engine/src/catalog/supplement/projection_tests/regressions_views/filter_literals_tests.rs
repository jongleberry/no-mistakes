use super::super::super::CatalogTreatment;
use super::load;

#[test]
fn replayed_filtered_count_accepts_deparsed_text_literal_cast() {
    let result = load("filtered-count-text.sql", "filtered-count-text.json");
    assert!(result.conflicts.is_empty(), "{:?}", result.conflicts);
    let sql = result.project(CatalogTreatment::Sql).unwrap();
    let view = sql.view_relation("active_jobs").unwrap();
    assert_eq!(view.columns.as_ref().unwrap()["total"].data_type, "bigint");
}

#[test]
fn replayed_filtered_count_reconciles_paired_varchar_casts() {
    let result = load("filtered-count-varchar.sql", "filtered-count-varchar.json");
    assert!(result.conflicts.is_empty(), "{:?}", result.conflicts);
    let sql = result.project(CatalogTreatment::Sql).unwrap();
    let view = sql.view_relation("active_jobs").unwrap();
    assert_eq!(view.columns.as_ref().unwrap()["total"].data_type, "bigint");
}
