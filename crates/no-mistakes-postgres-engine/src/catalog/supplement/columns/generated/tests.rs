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
        "dur" => Some("interval"),
        "due_date" => Some("date"),
        "flag" => Some("boolean"),
        _ => None,
    }
}

fn assert_equiv(known: &str, supplied: &str, target: Option<&str>, expected: bool) {
    assert_eq!(
        equivalent_generated_expression(
            &Some(known.into()),
            &Some(supplied.into()),
            target,
            col_type,
        ),
        expected,
        "{known} vs {supplied}"
    );
}

#[test]
fn generated_expression_tolerates_type_justified_casts_and_rejects_drift() {
    assert_equiv(
        "cents / 100.0",
        "((cents)::numeric / 100.0)",
        Some("numeric"),
        true,
    );
    // Rejects integer division changed to numeric division.
    assert_equiv(
        "cents / 100",
        "((cents)::numeric / 100)",
        Some("numeric"),
        false,
    );
    assert_equiv("a + b", "((a)::bigint + b)", Some("bigint"), true);
    assert_equiv("a + b", "((a)::numeric + b)", Some("bigint"), false);
    assert_equiv("' '", "' '::text", Some("text"), true);
    assert_equiv(
        "varchar_col || 'x'",
        "(varchar_col)::text || 'x'::text",
        Some("text"),
        true,
    );
    assert_equiv(
        "cents || 'x'",
        "(cents)::text || 'x'::text",
        Some("text"),
        false,
    );
    assert_equiv(
        "(cents)::numeric / 100.0",
        "cents / 100.0",
        Some("numeric"),
        false,
    );
    assert_equiv(
        "(cents)::numeric / 100.0",
        "(cents)::double precision / 100.0",
        Some("numeric"),
        false,
    );
    assert_equiv(
        "cents / 100.0",
        "((cents)::numeric(10,2) / 100.0)",
        Some("numeric"),
        false,
    );
    assert_equiv("cents", "cents::smallint", Some("smallint"), false);
    assert_equiv(
        "status = 'open'",
        "((status)::text = 'open'::text)",
        Some("boolean"),
        true,
    );
    assert_equiv(
        "length(label)",
        "length((label)::text)",
        Some("integer"),
        false,
    );
    assert_equiv(
        "public.f(label)",
        "public.f((label)::text)",
        Some("integer"),
        false,
    );
    assert_equiv(
        "pg_catalog.length(label)",
        "pg_catalog.length((label)::text)",
        Some("integer"),
        true,
    );
    assert_equiv(
        "pg_catalog.length(code)",
        "pg_catalog.length((code)::text)",
        Some("integer"),
        false,
    );
    assert_equiv(
        "pg_catalog.length(id)",
        "pg_catalog.length((id)::text)",
        Some("integer"),
        false,
    );
    assert_equiv(
        "code || 'x'",
        "(code)::text || 'x'::text",
        Some("text"),
        true,
    );
    assert_equiv(
        "code = 'ab'",
        "((code)::text = 'ab'::text)",
        Some("boolean"),
        false,
    );
    assert_equiv(
        "array_position(code || codes, 'a ')",
        "array_position((code)::text || codes, 'a '::text)",
        Some("integer"),
        false,
    );
    assert_equiv(
        "code || char_codes",
        "(code)::text || char_codes",
        Some("character[]"),
        false,
    );
    assert_equiv(
        "varchar_col || ' ' || code",
        "((varchar_col)::text || ' '::text) || (code)::text",
        Some("text"),
        true,
    );
    assert_equiv(
        "prefix || lower(handle)",
        "((prefix)::text || lower(handle))",
        Some("text"),
        false,
    );
    assert_equiv(
        "prefix || pg_catalog.lower(handle)",
        "((prefix)::text || pg_catalog.lower(handle))",
        Some("text"),
        true,
    );
    assert_equiv(
        "prefix || trim(both from handle)",
        "((prefix)::text || TRIM(BOTH FROM handle))",
        Some("text"),
        true,
    );
    assert_equiv(
        "prefix || substring(handle from 1 for 2)",
        "((prefix)::text || SUBSTRING(handle FROM 1 FOR 2))",
        Some("text"),
        true,
    );
    assert_equiv(
        "prefix || coalesce(handle, 'x')",
        "((prefix)::text || COALESCE(handle, 'x'::text))",
        Some("text"),
        true,
    );
    assert_equiv(
        "prefix || concat(id, handle)",
        "((prefix)::text || concat(id, handle))",
        Some("text"),
        false,
    );
    assert_equiv(
        "prefix || pg_catalog.concat(id, handle)",
        "((prefix)::text || pg_catalog.concat(id, handle))",
        Some("text"),
        true,
    );
    assert_equiv(
        "(handle || lower(prefix)) IS NULL",
        "(handle || (lower(prefix))::text) IS NULL",
        Some("boolean"),
        false,
    );
    assert_equiv(
        "code || lower(prefix)",
        "((code)::text || lower(prefix))",
        Some("text"),
        false,
    );
    assert_equiv(
        "prefix || lower(range_col)",
        "((prefix)::text || lower(range_col))",
        Some("text"),
        false,
    );
    assert_equiv(
        "prefix || custom.lower(handle)",
        "((prefix)::text || custom.lower(handle))",
        Some("text"),
        false,
    );
    assert_equiv(
        "code || coalesce(codes, ARRAY['a'])",
        "((code)::text || COALESCE(codes, ARRAY['a'::text]))",
        Some("text[]"),
        false,
    );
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
        ("'1 day' = '24:00:00'", "'1 day'::text = '24:00:00'::text"),
        ("dur = '1 day'", "dur = '1 day'::interval"),
        ("'1 day' = dur", "'1 day'::interval = dur"),
        (
            "CASE status WHEN 'open' THEN 1 ELSE 0 END",
            "CASE (status)::text WHEN 'open'::text THEN 1 ELSE 0 END",
        ),
        (
            "CASE '1 day' WHEN '24:00:00' THEN 1 ELSE 0 END",
            "CASE '1 day'::text WHEN '24:00:00'::text THEN 1 ELSE 0 END",
        ),
        (
            "CASE WHEN flag THEN due_date ELSE '2020-01-01' END",
            "CASE WHEN flag THEN due_date ELSE '2020-01-01'::date END",
        ),
        (
            "COALESCE(due_date, '2020-01-01')",
            "COALESCE(due_date, '2020-01-01'::date)",
        ),
        ("COALESCE(NULL, 'a')", "COALESCE(NULL, 'a'::text)"),
        (
            "due_date BETWEEN '2020-01-01' AND '2020-12-31'",
            "due_date BETWEEN '2020-01-01'::date AND '2020-12-31'::date",
        ),
    ] {
        assert_equiv(known, supplied, None, true);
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
        (
            "'1 day' = '24:00:00'",
            "'1 day'::interval = '24:00:00'::interval",
        ),
        ("dur = '1 day'", "dur = '1 day'::text"),
        (
            "unknown_fn(id) = '1 day'",
            "unknown_fn(id) = '1 day'::interval",
        ),
        (
            "public.f(CASE WHEN flag THEN '2020-01-01' ELSE '2020-01-02' END)",
            "public.f(CASE WHEN flag THEN '2020-01-01'::date ELSE '2020-01-02'::date END)",
        ),
        (
            "public.f(COALESCE('2020-01-01', '2020-01-02'))",
            "public.f(COALESCE('2020-01-01'::date, '2020-01-02'::date))",
        ),
        (
            "CASE WHEN flag THEN handle ELSE due_date END",
            "CASE WHEN flag THEN handle ELSE '2020-01-01'::date END",
        ),
        (
            "CASE status WHEN 'open' THEN 1 END",
            "CASE WHEN status = 'open' THEN 1 END",
        ),
        ("COALESCE(NULL, NULL)", "COALESCE(NULL, 'a'::text)"),
        ("('a', 'b')", "('a'::date, 'b'::text)"),
    ] {
        assert_equiv(known, supplied, None, false);
    }
}
