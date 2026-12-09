use super::{catalog_inputs_skipped, options};
use no_mistakes_postgres_engine::catalog::supplement::{
    supplement_from_value, CatalogTreatment,
};
use no_mistakes_postgres_engine::{SchemaCatalog, SchemaState};
use no_mistakes_postgres_sql::extract_migration_facts;

fn shape(kind: options::Kind) -> options::Shape {
    options::Shape {
        name: "count".into(),
        kind,
        pattern: None,
        exclude: Vec::new(),
    }
}

fn count_catalog(state: &SchemaState, catalog: serde_json::Value) -> SchemaCatalog {
    supplement_from_value(state, Some("public"), catalog)
        .unwrap()
        .project(CatalogTreatment::Skip)
        .unwrap()
}

#[test]
fn skipped_objects_suppress_only_the_count_inputs_they_affect() {
    let sql = "CREATE TYPE job_state AS ENUM ('queued');
        CREATE TABLE job_rows (id bigint, state job_state);";
    let facts = extract_migration_facts(sql);
    let state = SchemaState::from_named_files(&[("objects.sql", &facts)]);
    let observed = serde_json::json!({
        "formatVersion": 2,
        "coverage": "complete",
        "schema": "public",
        "tables": {
            "job_rows": {
                "columns": {
                    "id": { "dataType": "bigint", "nullable": true, "ordinalPosition": 1 },
                    "state": { "dataType": "job_state", "nullable": true, "ordinalPosition": 2 }
                },
                "indexes": {}
            }
        },
        "enums": { "job_state": { "values": ["done"] } }
    });
    let enum_skipped = count_catalog(&state, observed.clone());
    assert!(!enum_skipped.skipped().is_empty());
    assert!(!catalog_inputs_skipped(
        &enum_skipped,
        &shape(options::Kind::Tables)
    ));
    assert!(!catalog_inputs_skipped(
        &enum_skipped,
        &shape(options::Kind::TableColumns {
            columns: vec!["state".into()]
        })
    ));
    assert!(!catalog_inputs_skipped(
        &enum_skipped,
        &shape(options::Kind::TriggerRowLock)
    ));

    let mut missing_column = observed.clone();
    missing_column["tables"]["job_rows"]["columns"]
        .as_object_mut()
        .unwrap()
        .remove("state");
    let column_skipped = count_catalog(&state, missing_column);
    assert!(!catalog_inputs_skipped(
        &column_skipped,
        &shape(options::Kind::Tables)
    ));
    assert!(catalog_inputs_skipped(
        &column_skipped,
        &shape(options::Kind::TableColumns {
            columns: vec!["state".into()]
        })
    ));
    assert!(catalog_inputs_skipped(
        &column_skipped,
        &shape(options::Kind::ColumnName {
            pattern: "state".into()
        })
    ));
    assert!(catalog_inputs_skipped(
        &column_skipped,
        &shape(options::Kind::Indexes)
    ));
    assert!(catalog_inputs_skipped(
        &column_skipped,
        &shape(options::Kind::TableIndexCount { above: 1 })
    ));
    assert!(!catalog_inputs_skipped(
        &column_skipped,
        &shape(options::Kind::TriggerRowLock)
    ));

    let mut missing_table = observed;
    missing_table["tables"] = serde_json::json!({});
    let table_skipped = count_catalog(&state, missing_table);
    assert!(catalog_inputs_skipped(
        &table_skipped,
        &shape(options::Kind::Tables)
    ));
    assert!(catalog_inputs_skipped(
        &table_skipped,
        &shape(options::Kind::TriggerCrossTableWrite)
    ));
}
