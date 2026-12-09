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

#[test]
fn generated_definition_spellings_and_omitted_returns_set_match() {
    let sql = "CREATE FUNCTION normalize_case(IN X int) RETURNS int LANGUAGE SQL IMMUTABLE AS $$ SELECT 1 $$;";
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
                "normalize_case(x integer)": {
                    "definition": "CREATE OR REPLACE FUNCTION public.normalize_case(x integer)\n RETURNS integer\n LANGUAGE sql\n IMMUTABLE\nAS $function$ SELECT 1 $function$"
                }
            }
        }),
    )
    .unwrap();
    assert!(result.conflicts.is_empty(), "{:?}", result.conflicts);
}

#[test]
fn explicit_returns_set_metadata_still_conflicts() {
    let sql = "CREATE FUNCTION many_rows() RETURNS SETOF integer LANGUAGE sql AS $$ SELECT 1 $$;";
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
                "many_rows()": {
                    "definition": "CREATE OR REPLACE FUNCTION public.many_rows()\n RETURNS SETOF integer\n LANGUAGE sql\nAS $function$ SELECT 1 $function$",
                    "returnsSet": false
                }
            }
        }),
    )
    .unwrap();
    assert!(result.conflicts.iter().any(|conflict| {
        conflict.object == "function:public.many_rows()" && conflict.field == "returnsSet"
    }));
}

#[test]
fn postgres_type_alias_spellings_match_generated_definitions() {
    for (input, output) in [
        ("int2", "smallint"),
        ("int4", "integer"),
        ("int8", "bigint"),
        ("bool", "boolean"),
    ] {
        assert_type_spelling_matches(input, output);
    }
}

fn assert_type_spelling_matches(input: &str, output: &str) {
    let name = format!("type_{input}");
    let sql = format!(
        "CREATE FUNCTION {name}(x {input}) RETURNS {input} LANGUAGE sql AS $$ SELECT NULL $$;"
    );
    let facts = extract_migration_facts(&sql);
    let state = SchemaState::from_named_files(&[("objects.sql", &facts)]);
    let mut functions = serde_json::Map::new();
    functions.insert(
        format!("{name}(x {output})"),
        serde_json::json!({
            "definition": format!("CREATE OR REPLACE FUNCTION public.{name}(x {output})\n RETURNS {output}\n LANGUAGE sql\nAS $function$ SELECT NULL $function$")
        }),
    );
    let result = supplement_from_value(
        &state,
        Some("public"),
        serde_json::json!({
            "formatVersion": 2,
            "coverage": "complete",
            "schema": "public",
            "functions": functions
        }),
    )
    .unwrap();
    assert!(
        result.conflicts.is_empty(),
        "{input}: {:?}",
        result.conflicts
    );
}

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
        SET search_path TO extras, public;
        CREATE FUNCTION public.echo_payload(payload_row payload) RETURNS integer LANGUAGE sql AS $$ SELECT 1 $$;";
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
                    "definition": "CREATE OR REPLACE FUNCTION public.echo_payload(payload_row payload)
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
