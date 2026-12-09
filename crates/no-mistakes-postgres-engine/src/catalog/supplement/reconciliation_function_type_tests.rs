use super::supplement_from_value;
use crate::SchemaState;
use no_mistakes_postgres_sql::extract_migration_facts;

#[test]
fn local_composite_types_match_unqualified_generated_identities() {
    let sql = "CREATE TABLE payload (id bigint);
        CREATE FUNCTION echo(payload_row payload) RETURNS integer LANGUAGE sql AS $$ SELECT 1 $$;";
    let facts = extract_migration_facts(sql);
    let state = SchemaState::from_named_files(&[("objects.sql", &facts)]);
    let result = supplement_from_value(
        &state,
        Some("public"),
        serde_json::json!({
            "formatVersion": 2,
            "coverage": "complete",
            "schema": "public",
            "tables": {
                "payload": {
                    "columns": { "id": { "dataType": "bigint", "nullable": true, "ordinalPosition": 1 } },
                    "indexes": {}
                }
            },
            "functions": {
                "echo(payload_row payload)": {
                    "definition": "CREATE OR REPLACE FUNCTION public.echo(payload_row payload)\n RETURNS integer\n LANGUAGE sql\nAS $function$ SELECT 1 $function$",
                    "returnsSet": false
                }
            }
        }),
    )
    .unwrap();
    assert!(result.conflicts.is_empty(), "{:?}", result.conflicts);
}

#[test]
fn builtin_type_names_are_not_local_row_types() {
    let sql = "CREATE TABLE uuid (id bigint);
        CREATE FUNCTION echo_uuid(uuid_value uuid) RETURNS integer LANGUAGE sql AS $$ SELECT 1 $$;";
    let facts = extract_migration_facts(sql);
    let state = SchemaState::from_named_files(&[("objects.sql", &facts)]);
    let result = supplement_from_value(
        &state,
        Some("public"),
        serde_json::json!({
            "formatVersion": 2,
            "coverage": "complete",
            "schema": "public",
            "tables": {
                "uuid": {
                    "columns": { "id": { "dataType": "bigint", "nullable": true, "ordinalPosition": 1 } },
                    "indexes": {}
                }
            },
            "functions": {
                "echo_uuid(uuid_value uuid)": {
                    "definition": "CREATE OR REPLACE FUNCTION public.echo_uuid(uuid_value uuid)
 RETURNS integer
 LANGUAGE sql
AS $function$ SELECT 1 $function$",
                    "returnsSet": false
                }
            }
        }),
    )
    .unwrap();
    assert!(result.conflicts.is_empty(), "{:?}", result.conflicts);
}

#[test]
fn explicit_search_path_can_shadow_builtin_type_names() {
    let sql = "CREATE TABLE uuid (id bigint);
        SET search_path TO public, pg_catalog;
        CREATE FUNCTION echo_uuid_row(uuid_value uuid) RETURNS integer LANGUAGE sql AS $$ SELECT 1 $$;";
    let facts = extract_migration_facts(sql);
    let state = SchemaState::from_named_files(&[("objects.sql", &facts)]);
    let result = supplement_from_value(
        &state,
        Some("public"),
        serde_json::json!({
            "formatVersion": 2,
            "coverage": "complete",
            "schema": "public",
            "tables": {
                "uuid": {
                    "columns": { "id": { "dataType": "bigint", "nullable": true, "ordinalPosition": 1 } },
                    "indexes": {}
                }
            },
            "functions": {
                "echo_uuid_row(uuid_value public.uuid)": {
                    "definition": "CREATE OR REPLACE FUNCTION public.echo_uuid_row(uuid_value uuid)
 RETURNS integer
 LANGUAGE sql
AS $function$ SELECT 1 $function$",
                    "returnsSet": false
                }
            }
        }),
    )
    .unwrap();
    assert!(result.conflicts.is_empty(), "{:?}", result.conflicts);
}

#[test]
fn search_path_composite_types_match_generated_identities() {
    let sql = "CREATE SCHEMA extras;
        CREATE TABLE extras.payload (id bigint);
        CREATE SCHEMA audit;
        CREATE TABLE audit.payload (id bigint);
        SET search_path TO extras, public;
        CREATE FUNCTION public.echo_payload(payload_row payload) RETURNS payload LANGUAGE sql AS $$ SELECT 1 $$;
        SET search_path TO audit, public;";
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
                "echo_payload(payload_row extras.payload)": {
                    "definition": "CREATE OR REPLACE FUNCTION public.echo_payload(payload_row extras.payload)
 RETURNS extras.payload
 LANGUAGE sql
AS $function$ SELECT 1 $function$",
                    "returnsSet": false
                }
            }
        }),
    )
    .unwrap();
    assert!(result.conflicts.is_empty(), "{:?}", result.conflicts);
}

#[test]
fn explicit_volatile_matches_omitted_generated_volatility() {
    let sql = "CREATE FUNCTION read_one() RETURNS integer LANGUAGE sql VOLATILE AS $$ SELECT 1 $$;";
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
                "read_one()": {
                    "definition": "CREATE OR REPLACE FUNCTION public.read_one()
 RETURNS integer
 LANGUAGE sql
AS $function$ SELECT 1 $function$",
                    "returnsSet": false
                }
            }
        }),
    )
    .unwrap();
    assert!(result.conflicts.is_empty(), "{:?}", result.conflicts);
}

#[test]
fn nondefault_volatility_still_conflicts() {
    let sql = "CREATE FUNCTION read_one() RETURNS integer LANGUAGE sql STABLE AS $$ SELECT 1 $$;";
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
                "read_one()": {
                    "definition": "CREATE OR REPLACE FUNCTION public.read_one()
 RETURNS integer
 LANGUAGE sql
AS $function$ SELECT 1 $function$",
                    "returnsSet": false
                }
            }
        }),
    )
    .unwrap();
    assert!(result.conflicts.iter().any(|conflict| {
        conflict.object == "function:public.read_one()" && conflict.field == "definition"
    }));
}
