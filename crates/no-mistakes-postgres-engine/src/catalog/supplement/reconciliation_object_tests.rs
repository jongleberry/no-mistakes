use super::reconciliation_object_support::{object_catalog_extra, object_replay_state};
use super::CatalogTreatment;

#[test]
fn replayed_objects_missing_from_catalog_conflict_and_follow_treatment() {
    let state = object_replay_state();
    let result = super::supplement_from_value(
        &state,
        Some("public"),
        object_catalog_extra(
            serde_json::json!({}),
            serde_json::json!({}),
            serde_json::json!({}),
        ),
    )
    .unwrap();
    let objects: Vec<_> = result
        .conflicts
        .iter()
        .map(|conflict| (conflict.object.as_str(), conflict.field))
        .collect();
    assert_eq!(
        objects,
        [
            ("view:public.job_row_ids", "presence"),
            ("view:public.job_row_summary", "presence"),
            (
                "function:public.rank_job_state(public.job_state)",
                "presence"
            ),
            ("enum:public.job_state", "presence"),
        ]
    );
    let sql = result.project(CatalogTreatment::Sql).unwrap();
    assert_eq!(sql.enums().count(), 1);
    assert_eq!(sql.functions().count(), 1);
    assert_eq!(sql.views().count(), 2);
    let database = result.project(CatalogTreatment::Database).unwrap();
    assert_eq!(database.enums().count(), 0);
    assert_eq!(database.functions().count(), 0);
    assert_eq!(database.views().count(), 0);
    let skipped = result.project(CatalogTreatment::Skip).unwrap();
    assert_eq!(skipped.enums().count(), 0);
    assert_eq!(skipped.functions().count(), 0);
    assert_eq!(skipped.views().count(), 0);
    assert!(!skipped.skipped().is_empty());
}

#[test]
fn matching_replayed_objects_do_not_conflict() {
    let state = object_replay_state();
    let result = super::supplement_from_value(
        &state,
        Some("public"),
        object_catalog_extra(
            serde_json::json!({
                "rank_job_state(job_state)": {
                    "definition": "CREATE OR REPLACE FUNCTION public.rank_job_state(state job_state)\n RETURNS integer\n LANGUAGE sql\n IMMUTABLE\nAS $function$ SELECT 1 $function$",
                    "returnsSet": false
                }
            }),
            serde_json::json!({ "job_state": { "values": ["queued", "done"] } }),
            serde_json::json!({
                "job_row_ids": { "materialized": false, "definition": "SELECT id FROM job_rows" },
                "job_row_summary": { "materialized": true, "definition": "SELECT id FROM job_rows" }
            }),
        ),
    )
    .unwrap();
    assert!(result.conflicts.is_empty(), "{:?}", result.conflicts);
    let catalog = result.project(CatalogTreatment::Sql).unwrap();
    let indexes = catalog
        .view_relation("job_row_summary")
        .unwrap()
        .indexes
        .as_ref()
        .unwrap();
    assert_eq!(indexes.len(), 1);
    assert_eq!(indexes[0].name, "job_row_summary_id_idx");
    assert!(!indexes[0].valid);
    assert!(catalog.migration_view_index_usable("job_row_summary", &indexes[0].name));
    assert!(result
        .project(CatalogTreatment::Database)
        .unwrap()
        .migration_view_index_usable("job_row_summary", &indexes[0].name));
}
