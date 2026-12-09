use super::{supplement_from_value, CatalogTreatment};
use crate::SchemaState;
use no_mistakes_postgres_sql::extract_migration_facts;

#[test]
fn builtin_and_application_types_with_the_same_name_stay_distinct_overloads() {
    let sql = "CREATE FUNCTION rank(native_value uuid) RETURNS integer LANGUAGE sql IMMUTABLE AS $$ SELECT 1 $$;";
    let facts = extract_migration_facts(sql);
    let state = SchemaState::from_named_files(&[("objects.sql", &facts)]);
    let result = supplement_from_value(
        &state,
        Some("public"),
        serde_json::json!({
            "formatVersion": 2,
            "coverage": "complete",
            "schema": "public",
            "functions": {
                "rank(enum_value public.uuid)": {
                    "definition": "CREATE OR REPLACE FUNCTION public.rank(enum_value public.uuid)\n RETURNS integer\n LANGUAGE sql\n IMMUTABLE\nAS $function$ SELECT 1 $function$",
                    "returnsSet": false
                }
            }
        }),
    )
    .unwrap();
    assert!(result.conflicts.iter().any(|conflict| {
        conflict.object == "function:public.rank(uuid)" && conflict.field == "presence"
    }));
    let catalog = result.project(CatalogTreatment::Sql).unwrap();
    assert_eq!(catalog.functions().count(), 2);
}
