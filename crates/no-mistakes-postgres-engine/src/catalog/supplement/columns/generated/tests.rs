use super::super::super::supplement_from_value;
use super::equivalent_generated_expression;
use crate::SchemaState;
use no_mistakes_postgres_sql::extract_migration_facts;

fn col_type(name: &str) -> Option<&'static str> {
    match name {
        "cents" | "a" | "id" => Some("integer"),
        "b" => Some("bigint"),
        "varchar_col" | "status" | "label" | "prefix" => Some("character varying"),
        "handle" => Some("text"),
        "range_col" => Some("int4range"),
        "code" => Some("character(4)"),
        "codes" => Some("text[]"),
        "char_codes" => Some("character(4)[]"),
        _ => None,
    }
}

#[test]
fn generated_expression_tolerates_type_justified_casts_and_rejects_drift() {
    assert!(equivalent_generated_expression(
        &Some("cents / 100.0".into()),
        &Some("((cents)::numeric / 100.0)".into()),
        Some("numeric"),
        col_type,
    ));
    // Rejects integer division changed to numeric division.
    assert!(!equivalent_generated_expression(
        &Some("cents / 100".into()),
        &Some("((cents)::numeric / 100)".into()),
        Some("numeric"),
        col_type,
    ));
    assert!(equivalent_generated_expression(
        &Some("a + b".into()),
        &Some("((a)::bigint + b)".into()),
        Some("bigint"),
        col_type,
    ));
    assert!(!equivalent_generated_expression(
        &Some("a + b".into()),
        &Some("((a)::numeric + b)".into()),
        Some("bigint"),
        col_type,
    ));
    assert!(equivalent_generated_expression(
        &Some("' '".into()),
        &Some("' '::text".into()),
        Some("text"),
        col_type,
    ));
    assert!(equivalent_generated_expression(
        &Some("varchar_col || 'x'".into()),
        &Some("(varchar_col)::text || 'x'::text".into()),
        Some("text"),
        col_type,
    ));
    assert!(!equivalent_generated_expression(
        &Some("cents || 'x'".into()),
        &Some("(cents)::text || 'x'::text".into()),
        Some("text"),
        col_type,
    ));
    assert!(!equivalent_generated_expression(
        &Some("(cents)::numeric / 100.0".into()),
        &Some("cents / 100.0".into()),
        Some("numeric"),
        col_type,
    ));
    assert!(!equivalent_generated_expression(
        &Some("(cents)::numeric / 100.0".into()),
        &Some("(cents)::double precision / 100.0".into()),
        Some("numeric"),
        col_type,
    ));
    assert!(!equivalent_generated_expression(
        &Some("cents / 100.0".into()),
        &Some("((cents)::numeric(10,2) / 100.0)".into()),
        Some("numeric"),
        col_type,
    ));
    assert!(!equivalent_generated_expression(
        &Some("cents".into()),
        &Some("cents::smallint".into()),
        Some("smallint"),
        col_type,
    ));
    assert!(equivalent_generated_expression(
        &Some("status = 'open'".into()),
        &Some("((status)::text = 'open'::text)".into()),
        Some("boolean"),
        col_type,
    ));
    assert!(!equivalent_generated_expression(
        &Some("length(label)".into()),
        &Some("length((label)::text)".into()),
        Some("integer"),
        col_type,
    ));
    assert!(!equivalent_generated_expression(
        &Some("public.f(label)".into()),
        &Some("public.f((label)::text)".into()),
        Some("integer"),
        col_type,
    ));
    assert!(equivalent_generated_expression(
        &Some("pg_catalog.length(label)".into()),
        &Some("pg_catalog.length((label)::text)".into()),
        Some("integer"),
        col_type,
    ));
    assert!(!equivalent_generated_expression(
        &Some("pg_catalog.length(code)".into()),
        &Some("pg_catalog.length((code)::text)".into()),
        Some("integer"),
        col_type,
    ));
    assert!(!equivalent_generated_expression(
        &Some("pg_catalog.length(id)".into()),
        &Some("pg_catalog.length((id)::text)".into()),
        Some("integer"),
        col_type,
    ));
    assert!(equivalent_generated_expression(
        &Some("code || 'x'".into()),
        &Some("(code)::text || 'x'::text".into()),
        Some("text"),
        col_type,
    ));
    assert!(!equivalent_generated_expression(
        &Some("code = 'ab'".into()),
        &Some("((code)::text = 'ab'::text)".into()),
        Some("boolean"),
        col_type,
    ));
    assert!(!equivalent_generated_expression(
        &Some("array_position(code || codes, 'a ')".into()),
        &Some("array_position((code)::text || codes, 'a '::text)".into()),
        Some("integer"),
        col_type,
    ));
    assert!(!equivalent_generated_expression(
        &Some("code || char_codes".into()),
        &Some("(code)::text || char_codes".into()),
        Some("character[]"),
        col_type,
    ));
    assert!(equivalent_generated_expression(
        &Some("varchar_col || ' ' || code".into()),
        &Some("((varchar_col)::text || ' '::text) || (code)::text".into()),
        Some("text"),
        col_type,
    ));
    assert!(!equivalent_generated_expression(
        &Some("prefix || lower(handle)".into()),
        &Some("((prefix)::text || lower(handle))".into()),
        Some("text"),
        col_type,
    ));
    assert!(equivalent_generated_expression(
        &Some("prefix || pg_catalog.lower(handle)".into()),
        &Some("((prefix)::text || pg_catalog.lower(handle))".into()),
        Some("text"),
        col_type,
    ));
    assert!(equivalent_generated_expression(
        &Some("prefix || trim(both from handle)".into()),
        &Some("((prefix)::text || TRIM(BOTH FROM handle))".into()),
        Some("text"),
        col_type,
    ));
    assert!(equivalent_generated_expression(
        &Some("prefix || substring(handle from 1 for 2)".into()),
        &Some("((prefix)::text || SUBSTRING(handle FROM 1 FOR 2))".into()),
        Some("text"),
        col_type,
    ));
    assert!(equivalent_generated_expression(
        &Some("prefix || coalesce(handle, 'x')".into()),
        &Some("((prefix)::text || COALESCE(handle, 'x'::text))".into()),
        Some("text"),
        col_type,
    ));
    assert!(!equivalent_generated_expression(
        &Some("prefix || concat(id, handle)".into()),
        &Some("((prefix)::text || concat(id, handle))".into()),
        Some("text"),
        col_type,
    ));
    assert!(equivalent_generated_expression(
        &Some("prefix || pg_catalog.concat(id, handle)".into()),
        &Some("((prefix)::text || pg_catalog.concat(id, handle))".into()),
        Some("text"),
        col_type,
    ));
    assert!(!equivalent_generated_expression(
        &Some("(handle || lower(prefix)) IS NULL".into()),
        &Some("(handle || (lower(prefix))::text) IS NULL".into()),
        Some("boolean"),
        col_type,
    ));
    assert!(!equivalent_generated_expression(
        &Some("code || lower(prefix)".into()),
        &Some("((code)::text || lower(prefix))".into()),
        Some("text"),
        col_type,
    ));
    assert!(!equivalent_generated_expression(
        &Some("prefix || lower(range_col)".into()),
        &Some("((prefix)::text || lower(range_col))".into()),
        Some("text"),
        col_type,
    ));
    assert!(!equivalent_generated_expression(
        &Some("prefix || custom.lower(handle)".into()),
        &Some("((prefix)::text || custom.lower(handle))".into()),
        Some("text"),
        col_type,
    ));
    assert!(!equivalent_generated_expression(
        &Some("code || coalesce(codes, ARRAY['a'])".into()),
        &Some("((code)::text || COALESCE(codes, ARRAY['a'::text]))".into()),
        Some("text[]"),
        col_type,
    ));
}

#[test]
fn local_unqualified_overload_in_generated_expression_still_reports_drift() {
    let sql = "
        CREATE FUNCTION public.lower(varchar) RETURNS text[] LANGUAGE sql IMMUTABLE AS $$ SELECT ARRAY[$1::text] $$;
        CREATE TABLE public.t (
            prefix text,
            handle varchar(20),
            flag boolean GENERATED ALWAYS AS ((prefix || lower(handle)) IS NULL) STORED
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
                        "prefix": { "dataType": "text", "nullable": true, "ordinalPosition": 1 },
                        "handle": { "dataType": "character varying(20)", "nullable": true, "ordinalPosition": 2 },
                        "flag": {
                            "dataType": "boolean",
                            "nullable": true,
                            "ordinalPosition": 3,
                            "generated": "stored",
                            "generatedExpression": "((prefix || (lower(handle))::text) IS NULL)"
                        }
                    }
                }
            }
        }),
    )
    .unwrap();
    assert!(
        drifted
            .conflicts
            .iter()
            .any(|c| c.object == "column:public.t.flag" && c.field == "generatedExpression"),
        "{:?}",
        drifted.conflicts
    );
}

#[test]
fn generated_expression_covers_options_compound_forms_and_function_variants() {
    assert!(equivalent_generated_expression(
        &None, &None, None, col_type
    ));
    assert!(!equivalent_generated_expression(
        &Some("cents".into()),
        &None,
        None,
        col_type
    ));
    assert!(!equivalent_generated_expression(
        &None,
        &Some("cents".into()),
        None,
        col_type
    ));
    assert!(equivalent_generated_expression(
        &Some("cents + 1".into()),
        &Some("cents + 1".into()),
        None,
        col_type,
    ));
    assert!(!equivalent_generated_expression(
        &Some("cents +".into()),
        &Some("cents + 1".into()),
        None,
        col_type,
    ));
    assert!(equivalent_generated_expression(
        &Some("-(cents / 100.0)".into()),
        &Some("-((cents)::numeric / 100.0)".into()),
        Some("numeric"),
        col_type,
    ));
    assert!(equivalent_generated_expression(
        &Some("(cents / 100.0, 'a')".into()),
        &Some("(((cents)::numeric / 100.0), 'a'::text)".into()),
        None,
        col_type,
    ));
    assert!(equivalent_generated_expression(
        &Some("cents / 100.0 BETWEEN 0 AND 10".into()),
        &Some("((cents)::numeric / 100.0) BETWEEN 0 AND 10".into()),
        Some("boolean"),
        col_type,
    ));
    assert!(equivalent_generated_expression(
        &Some("CASE WHEN status = 'open' THEN 'y' ELSE 'n' END".into()),
        &Some("CASE WHEN ((status)::text = 'open'::text) THEN 'y'::text ELSE 'n'::text END".into()),
        Some("text"),
        col_type,
    ));
    assert!(!equivalent_generated_expression(
        &Some("CASE status WHEN 'open' THEN 1 END".into()),
        &Some("CASE status WHEN 'open' THEN 1 ELSE 0 END".into()),
        Some("integer"),
        col_type,
    ));
    assert!(!equivalent_generated_expression(
        &Some("length(label)".into()),
        &Some("lower((label)::text)".into()),
        Some("integer"),
        col_type,
    ));
    assert!(equivalent_generated_expression(
        &Some("count(*) + cents / 100.0".into()),
        &Some("count(*) + ((cents)::numeric / 100.0)".into()),
        Some("numeric"),
        col_type,
    ));
    assert!(!equivalent_generated_expression(
        &Some("foo(a)".into()),
        &Some("foo(DISTINCT a)".into()),
        None,
        col_type,
    ));
    assert!(!equivalent_generated_expression(
        &Some("foo()".into()),
        &Some("foo(a)".into()),
        None,
        col_type,
    ));
}

#[test]
fn builtin_text_function_casts_and_quoted_cast_case() {
    for (known, supplied) in [
        (
            "pg_catalog.btrim(label, label)",
            "pg_catalog.btrim((label)::text, (label)::text)",
        ),
        (
            "pg_catalog.left(label, 2)",
            "pg_catalog.left((label)::text, 2)",
        ),
        (
            "pg_catalog.substr(label, 1, 2)",
            "pg_catalog.substr((label)::text, 1, 2)",
        ),
        (
            "pg_catalog.lpad(label, 4, label)",
            "pg_catalog.lpad((label)::text, 4, (label)::text)",
        ),
        (
            "pg_catalog.strpos(label, label)",
            "pg_catalog.strpos((label)::text, (label)::text)",
        ),
        (
            "pg_catalog.replace(label, 'a', 'b')",
            "pg_catalog.replace((label)::text, 'a'::text, 'b'::text)",
        ),
        (
            "pg_catalog.split_part(label, ',', 1)",
            "pg_catalog.split_part((label)::text, ','::text, 1)",
        ),
        (
            "pg_catalog.regexp_replace(label, 'a', 'b')",
            "pg_catalog.regexp_replace((label)::text, 'a'::text, 'b'::text)",
        ),
        (
            "public.f('x'::PUBLIC.\"Foo\")",
            "public.f('x'::public.\"Foo\")",
        ),
        ("(cents)::BIGINT", "(cents)::pg_catalog.int8"),
        (
            "public.f(cents / 100.0)",
            "public.f(((cents)::numeric / 100.0))",
        ),
    ] {
        assert!(
            equivalent_generated_expression(
                &Some(known.into()),
                &Some(supplied.into()),
                None,
                col_type
            ),
            "expected equivalent: {known} vs {supplied}"
        );
    }
    for (known, supplied) in [
        (
            "pg_catalog.unknown_fn(label)",
            "pg_catalog.unknown_fn((label)::text)",
        ),
        (
            "pg_catalog.lower(DISTINCT label)",
            "pg_catalog.lower(DISTINCT (label)::text)",
        ),
        (
            "public.f('x'::public.\"Foo\")",
            "public.f('x'::public.\"foo\")",
        ),
        ("(cents)::\"bigint\"", "(cents)::pg_catalog.int8"),
        ("'x'::public.\"Foo\"[]", "'x'::public.\"foo\"[]"),
        ("public.f('2020-01-01')", "public.f('2020-01-01'::date)"),
        ("public.f('2020-01-01')", "public.f('2020-01-01'::text)"),
        (
            "pg_catalog.replace(label, 'a', 'b')",
            "pg_catalog.replace((label)::text, 'a'::date, 'b'::text)",
        ),
    ] {
        assert!(
            !equivalent_generated_expression(
                &Some(known.into()),
                &Some(supplied.into()),
                None,
                col_type
            ),
            "expected drift: {known} vs {supplied}"
        );
    }
}
