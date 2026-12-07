use super::{compile, evaluate, Options};
use no_mistakes_postgres_engine::catalog::supplement::{supplement_from_value, CatalogTreatment};
use no_mistakes_postgres_engine::SchemaState;
use no_mistakes_postgres_sql::extract_migration_facts;

#[test]
fn skipped_narrowing_check_excludes_column_from_peer_matching() {
    let sql = "
        CREATE TABLE orders (
            flag bigint,
            status text,
            CONSTRAINT orders_status_chk CHECK (status IN ('open', 'closed')),
            CONSTRAINT orders_narrow_chk CHECK (status = 'open' AND flag > 0)
        );
        CREATE TABLE invoices (
            status text,
            CONSTRAINT invoices_status_chk CHECK (status IN ('open', 'closed'))
        );
    ";
    let facts = extract_migration_facts(sql);
    let state = SchemaState::from_named_files(&[("01.sql", &facts)]);
    let supplement = supplement_from_value(
        &state,
        Some("public"),
        serde_json::json!({
            "coverage": "complete",
            "formatVersion": 2,
            "schema": "public",
            "tables": {
                "orders": {
                    "columns": {
                        "flag": {"dataType": "integer", "nullable": true, "ordinalPosition": 1},
                        "status": {"dataType": "text", "nullable": true, "ordinalPosition": 2}
                    },
                    "checkConstraints": {
                        "orders_status_chk": {"definition": "CHECK ((status = ANY (ARRAY['open'::text, 'closed'::text])))", "validated": true},
                        "orders_narrow_chk": {"definition": "CHECK (((status = 'open'::text) AND (flag > 0)))", "validated": true}
                    }
                },
                "invoices": {
                    "columns": {
                        "status": {"dataType": "text", "nullable": true, "ordinalPosition": 1}
                    },
                    "checkConstraints": {
                        "invoices_status_chk": {"definition": "CHECK ((status = ANY (ARRAY['open'::text, 'closed'::text])))", "validated": true}
                    }
                }
            }
        }),
    )
    .unwrap();
    let catalog = supplement.project(CatalogTreatment::Skip).unwrap();
    let options: Options = serde_yaml::from_str("schemaCatalogPath: schema.json").unwrap();
    let compiled = compile(&options, None).unwrap();
    let eval = evaluate(&catalog, &compiled, "schema.json");
    let order_finding = eval
        .findings
        .iter()
        .find(|finding| finding.target.as_deref() == Some("column:orders.status"))
        .expect("orders.status keeps surviving bounded finding");
    assert!(!order_finding.message.contains("invoices.status"));
}
