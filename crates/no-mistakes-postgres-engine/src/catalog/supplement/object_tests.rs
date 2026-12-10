use super::{static_projection, supplement_from_file, CatalogTreatment};
use crate::test_support::FsSources;
use crate::SchemaState;
use no_mistakes_postgres_sql::extract_migration_facts;

#[test]
fn reconciles_routine_identity_view_definitions_and_observed_index_state() {
    let root = super::tests::fixture_root();
    let file = "group-b-review.sql";
    let facts = extract_migration_facts(&std::fs::read_to_string(root.join(file)).unwrap());
    let state = SchemaState::from_named_files(&[(file, &facts)]);
    let catalog = static_projection(&state, None).unwrap();
    assert!(catalog.migration_index_covers("public.entries", "score", false));
    assert!(catalog
        .unique_keys_for_lock("public.entries", false)
        .contains(&vec!["label".to_owned()]));

    let supplement =
        supplement_from_file(&state, None, &root, "group-b-review.json", &FsSources).unwrap();
    let sql = supplement.project(CatalogTreatment::Sql).unwrap();
    let database = supplement.project(CatalogTreatment::Database).unwrap();
    let skipped = supplement.project(CatalogTreatment::Skip).unwrap();
    for projection in [&sql, &database] {
        assert_eq!(projection.functions().count(), 4);
        assert!(!projection.migration_index_covers("public.entries", "score", false));
        assert!(projection.migration_index_covers("public.entries", "run_id", false));
        let view = projection.materialized_view("public.scoreboard").unwrap();
        assert!(!view.indexes.as_ref().unwrap()[0].valid);
    }
    let rank = |catalog: &crate::SchemaCatalog, expected: &str| {
        assert!(catalog.functions().any(|routine| {
            routine.key == "public.rank_mood(value public.mood)"
                && routine
                    .body
                    .as_deref()
                    .is_some_and(|body| body.trim() == expected)
        }));
    };
    rank(&sql, "SELECT 1 + 1");
    rank(&database, "SELECT 2");
    assert_eq!(skipped.functions().count(), 1);
    for name in ["default_score", "session_label"] {
        assert!(supplement.conflicts.iter().any(|conflict| {
            conflict
                .object
                .starts_with(&format!("function:public.{name}("))
                && conflict.field == "definition"
        }));
    }
    assert!(skipped.materialized_view("public.scoreboard").is_none());

    let view = |catalog: &crate::SchemaCatalog, name: &str| {
        let view = catalog.materialized_view(name).unwrap();
        (
            view.definition.clone(),
            view.indexes.as_ref().unwrap().len(),
        )
    };
    assert_eq!(
        view(&sql, "public.activity_clock"),
        ("SELECT now() AS refreshed_at".into(), 0)
    );
    assert_eq!(view(&database, "public.activity_clock").1, 1);
    assert_eq!(view(&sql, "public.legacy_no_refresh").1, 0);
    assert_eq!(view(&database, "public.legacy_no_refresh").1, 0);
    assert_eq!(view(&sql, "public.obsolete_refresh").1, 1);
    assert_eq!(view(&database, "public.obsolete_refresh").1, 0);
    assert!(!supplement.conflicts.iter().any(|conflict| {
        conflict.object == "view:public.obsolete_refresh" && conflict.field == "definition"
    }));
}
