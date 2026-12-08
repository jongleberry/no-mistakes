use super::{supplement_from_value, CatalogTreatment};
use crate::SchemaState;
use no_mistakes_postgres_sql::extract_migration_facts;
use serde_json::json;

#[test]
fn unnamed_allocated_index_under_uncertain_inventory_is_not_proven() {
    let sql = "
        CREATE TABLE t (id integer, expr integer);
        CREATE INDEX ON t ((id + 1));
        CREATE INDEX ON t (expr);
    ";
    let facts = extract_migration_facts(sql);
    let state = SchemaState::from_named_files(&[("01.sql", &facts)]);
    let relation = state.relation("public", "t").unwrap();
    assert!(!relation.indexes["t_expr_idx"].proven);

    let result = supplement_from_value(
        &state,
        Some("public"),
        json!({
            "formatVersion": 2,
            "coverage": "complete",
            "schema": "public",
            "tables": {
                "t": {
                    "columns": {
                        "id": { "dataType": "integer", "nullable": true, "ordinalPosition": 1 },
                        "expr": { "dataType": "integer", "nullable": true, "ordinalPosition": 2 }
                    },
                    "indexes": {
                        "t_expr_idx": {
                            "accessMethod": "btree",
                            "definition": "CREATE INDEX t_expr_idx ON public.t USING btree (((id + 1)))",
                            "keys": [{ "column": null, "expression": "(id + 1)", "orderingSupported": true }],
                            "valid": true, "ready": true, "live": true
                        },
                        "t_expr_idx1": {
                            "accessMethod": "btree",
                            "definition": "CREATE INDEX t_expr_idx1 ON public.t USING btree (expr)",
                            "keys": [{ "column": "expr", "expression": "expr", "orderingSupported": true }],
                            "valid": true, "ready": true, "live": true
                        }
                    }
                }
            }
        }),
    )
    .unwrap();
    assert!(result.conflicts.is_empty(), "{:?}", result.conflicts);
    let catalog = result.project(CatalogTreatment::Sql).unwrap();
    let names: Vec<_> = catalog
        .table("t")
        .unwrap()
        .indexes
        .iter()
        .map(|index| index.name.as_str())
        .collect();
    assert_eq!(names, ["t_expr_idx", "t_expr_idx1"]);
}
