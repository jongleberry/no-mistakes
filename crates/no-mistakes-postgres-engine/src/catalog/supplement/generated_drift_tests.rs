use super::supplement_from_value;
use crate::SchemaState;
use no_mistakes_postgres_sql::extract_migration_facts;

#[test]
fn overload_cast_and_quoted_cast_case_report_generated_expression_drift() {
    let sql = "
        CREATE FUNCTION public.f(varchar) RETURNS integer LANGUAGE sql IMMUTABLE AS $$ SELECT 1 $$;
        CREATE FUNCTION public.f(text) RETURNS integer LANGUAGE sql IMMUTABLE AS $$ SELECT 2 $$;
        CREATE TYPE public.\"Foo\" AS ENUM ('x');
        CREATE TYPE public.\"foo\" AS ENUM ('x');
        CREATE FUNCTION public.f(public.\"Foo\") RETURNS integer LANGUAGE sql IMMUTABLE AS $$ SELECT 1 $$;
        CREATE FUNCTION public.f(public.\"foo\") RETURNS integer LANGUAGE sql IMMUTABLE AS $$ SELECT 2 $$;
        CREATE FUNCTION public.f(date) RETURNS integer LANGUAGE sql IMMUTABLE AS $$ SELECT 3 $$;
        CREATE FUNCTION public.f(text) RETURNS integer LANGUAGE sql IMMUTABLE AS $$ SELECT 4 $$;
        CREATE TABLE public.t (
            handle varchar(20),
            flag boolean,
            dur interval,
            a integer GENERATED ALWAYS AS (public.f(handle)) STORED,
            b integer GENERATED ALWAYS AS (public.f('x'::public.\"Foo\")) STORED,
            c integer GENERATED ALWAYS AS (public.f('2020-01-01')) STORED,
            d boolean GENERATED ALWAYS AS ('1 day' = '24:00:00') STORED,
            e integer GENERATED ALWAYS AS (public.f(CASE WHEN flag THEN '2020-01-01' ELSE '2020-01-02' END)) STORED,
            g boolean GENERATED ALWAYS AS (dur = '1 day') STORED
        );
    ";
    let facts = extract_migration_facts(sql);
    let state = SchemaState::from_named_files(&[("01.sql", &facts)]);
    let drifted = supplement_from_value(
        &state,
        Some("public"),
        serde_json::json!({
            "formatVersion": 2,
            "coverage": "complete",
            "schema": "public",
            "tables": {
                "t": {
                    "columns": {
                        "handle": { "dataType": "character varying(20)", "nullable": true, "ordinalPosition": 1 },
                        "flag": { "dataType": "boolean", "nullable": true, "ordinalPosition": 2 },
                        "dur": { "dataType": "interval", "nullable": true, "ordinalPosition": 3 },
                        "a": {
                            "dataType": "integer",
                            "nullable": true,
                            "ordinalPosition": 4,
                            "generated": "stored",
                            "generatedExpression": "public.f((handle)::text)"
                        },
                        "b": {
                            "dataType": "integer",
                            "nullable": true,
                            "ordinalPosition": 5,
                            "generated": "stored",
                            "generatedExpression": "public.f('x'::public.\"foo\")"
                        },
                        "c": {
                            "dataType": "integer",
                            "nullable": true,
                            "ordinalPosition": 6,
                            "generated": "stored",
                            "generatedExpression": "public.f('2020-01-01'::date)"
                        },
                        "d": {
                            "dataType": "boolean",
                            "nullable": true,
                            "ordinalPosition": 7,
                            "generated": "stored",
                            "generatedExpression": "('1 day'::interval = '24:00:00'::interval)"
                        },
                        "e": {
                            "dataType": "integer",
                            "nullable": true,
                            "ordinalPosition": 8,
                            "generated": "stored",
                            "generatedExpression": "public.f(CASE WHEN flag THEN '2020-01-01'::date ELSE '2020-01-02'::date END)"
                        },
                        "g": {
                            "dataType": "boolean",
                            "nullable": true,
                            "ordinalPosition": 9,
                            "generated": "stored",
                            "generatedExpression": "(dur = '1 day'::interval)"
                        }
                    }
                }
            }
        }),
    )
    .unwrap();
    for expected in [
        "column:public.t.a",
        "column:public.t.b",
        "column:public.t.c",
        "column:public.t.d",
        "column:public.t.e",
    ] {
        assert!(
            drifted
                .conflicts
                .iter()
                .any(|c| c.object == expected && c.field == "generatedExpression"),
            "{expected}: {:?}",
            drifted.conflicts
        );
    }
    assert!(
        !drifted
            .conflicts
            .iter()
            .any(|c| c.object == "column:public.t.g"),
        "{:?}",
        drifted.conflicts
    );
}
