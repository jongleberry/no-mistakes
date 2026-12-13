use super::{opaque::calls_opaque_function, type_inventory::calls_type_inventory_function};
use sqlparser::{dialect::PostgreSqlDialect, parser::Parser};

fn parsed_calls(sql: &str) -> (Vec<bool>, Vec<bool>) {
    let statements = Parser::parse_sql(&PostgreSqlDialect {}, sql).unwrap();
    (
        statements.iter().map(calls_opaque_function).collect(),
        statements
            .iter()
            .map(calls_type_inventory_function)
            .collect(),
    )
}

fn parsed_call(sql: &str) -> (bool, bool) {
    let (opaque, type_inventory) = parsed_calls(sql);
    (opaque[0], type_inventory[0])
}

#[test]
fn type_inventory_calls_treat_builtin_spellings_as_overloadable() {
    let sql = "SELECT setval(123);
             SELECT coalesce(1, 2);
             SELECT \"coalesce\"(1, 2);
             SELECT * FROM generate_series(1, 2);
             SELECT * FROM LATERAL generate_series(1, 2);
             SELECT * FROM pg_catalog.generate_series(1, 2);
             SELECT pg_catalog.setval(123);
             CREATE TABLE public.no_data AS SELECT setval(123) WITH NO DATA;
             CREATE TABLE public.with_data AS SELECT setval(123) WITH DATA;
             INSERT INTO public.items VALUES (1);
             SELECT ARRAY(SELECT 1);
             SELECT id FROM public.items;
             SELECT now();
             SELECT CURRENT_TIMESTAMP;
             SELECT CURRENT_TIMESTAMP(3);
             SELECT * FROM coalesce(1, 2);
             SELECT * FROM \"coalesce\"(1, 2);";
    assert_eq!(
        parsed_calls(sql),
        (
            vec![
                false, false, true, false, false, false, false, false, false, false, false, false,
                false, false, false, false, true,
            ],
            vec![
                true, false, true, true, true, false, false, false, true, false, false, false,
                true, false, false, false, true,
            ],
        )
    );
}

#[test]
fn type_inventory_calls_cover_specialized_overloadable_forms() {
    for (sql, expected) in [
        ("SELECT floor(123)", true),
        ("SELECT ceil(123, 2)", true),
        ("SELECT floor(123 TO day)", false),
        ("SELECT substr('abc')", true),
        ("SELECT substring('abc')", true),
        ("SELECT substring('abc', 1)", true),
        ("SELECT substring('abc' FROM 1)", false),
        ("SELECT * FROM unnest(ARRAY[1])", true),
        ("SELECT * FROM unnest(ARRAY[1], ARRAY[2])", false),
        (
            "SELECT * FROM unnest(ARRAY[1], ARRAY[2]) WITH ORDINALITY",
            false,
        ),
        ("SELECT * FROM unnest(ARRAY['a'], ARRAY[NULL])", false),
        ("SELECT * FROM unnest(ids1, ids2)", true),
        ("SELECT * FROM unnest(ARRAY[$1], ARRAY[2])", true),
        ("SELECT * FROM unnest(ARRAY[setval(123)], ARRAY[2])", true),
        (
            "SELECT * FROM unnest(ARRAY[1::public.probe], ARRAY[2])",
            true,
        ),
        ("SELECT * FROM unnest(ARRAY[item_id], ARRAY[2])", true),
        ("SELECT * FROM unnest(ARRAY[\"item_id\"], ARRAY[2])", true),
        (
            "SELECT * FROM unnest(ARRAY[1], ARRAY[2]) AS u(a integer, b integer)",
            true,
        ),
    ] {
        assert_eq!(parsed_call(sql), (false, expected), "{sql}");
    }
}
