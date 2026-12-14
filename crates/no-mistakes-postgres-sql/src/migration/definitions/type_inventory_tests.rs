use super::{
    opaque::{calls_opaque_function, CONDITIONAL_FORMS, SESSION_NEUTRAL},
    type_inventory::calls_type_inventory_function,
};
use crate::statements::bounds::functions::inventory_tests::{
    AGGREGATES, DATETIME_KEYWORDS, LATER_SCALAR,
};
use crate::statements::{SCALAR_BUILTINS, SET_RETURNING_BUILTINS};
use sqlparser::{dialect::PostgreSqlDialect, parser::Parser};

fn parsed_call(sql: &str) -> (bool, bool) {
    let statements = Parser::parse_sql(&PostgreSqlDialect {}, sql).unwrap();
    assert_eq!(statements.len(), 1, "{sql}");
    (
        calls_opaque_function(&statements[0]),
        calls_type_inventory_function(&statements[0]),
    )
}

#[test]
fn type_inventory_calls_cover_every_inventoried_builtin_spelling() {
    for &name in SCALAR_BUILTINS {
        let bare = format!("SELECT {name}(1)");
        assert_eq!(
            parsed_call(&bare),
            (LATER_SCALAR.contains(&name), true),
            "{bare}"
        );
        let qualified = format!("SELECT pg_catalog.{name}(1)");
        assert_eq!(parsed_call(&qualified), (false, false), "{qualified}");
    }
    for &name in SET_RETURNING_BUILTINS {
        for bare in [
            format!("SELECT {name}(1)"),
            format!("SELECT * FROM {name}(ARRAY[1])"),
            format!("SELECT * FROM LATERAL {name}(ARRAY[1])"),
        ] {
            assert_eq!(parsed_call(&bare), (false, true), "{bare}");
        }
        for qualified in [
            format!("SELECT pg_catalog.{name}(1)"),
            format!("SELECT * FROM pg_catalog.{name}(ARRAY[1])"),
        ] {
            assert_eq!(parsed_call(&qualified), (false, false), "{qualified}");
        }
    }
    for &name in AGGREGATES.iter().chain(SESSION_NEUTRAL) {
        let bare = format!("SELECT {name}(1)");
        assert_eq!(parsed_call(&bare), (false, true), "{bare}");
        let qualified = format!("SELECT pg_catalog.{name}(1)");
        assert_eq!(parsed_call(&qualified), (false, false), "{qualified}");
    }
    for (sql, expected) in [
        (
            "SELECT set_config('work_mem', '64MB', false)",
            (false, true),
        ),
        (
            "SELECT * FROM set_config('work_mem', '64MB', false)",
            (false, true),
        ),
        (
            "SELECT pg_catalog.set_config('work_mem', '64MB', false)",
            (false, false),
        ),
        (
            "SELECT * FROM pg_catalog.set_config('work_mem', '64MB', false)",
            (false, false),
        ),
    ] {
        assert_eq!(parsed_call(sql), expected, "{sql}");
    }
}

#[test]
fn type_inventory_calls_distinguish_syntax_controls_and_specialized_forms() {
    for &name in CONDITIONAL_FORMS {
        for unquoted in [
            format!("SELECT {name}(1, 2)"),
            format!("SELECT * FROM {name}(1, 2)"),
        ] {
            assert_eq!(parsed_call(&unquoted), (false, false), "{unquoted}");
        }
        for quoted in [
            format!("SELECT \"{name}\"(1, 2)"),
            format!("SELECT * FROM \"{name}\"(1, 2)"),
        ] {
            assert_eq!(parsed_call(&quoted), (true, true), "{quoted}");
        }
        let qualified = format!("SELECT pg_catalog.{name}(1, 2)");
        assert_eq!(parsed_call(&qualified), (false, false), "{qualified}");
    }
    for &keyword in DATETIME_KEYWORDS {
        let unquoted = format!("SELECT {keyword}");
        assert_eq!(parsed_call(&unquoted), (false, false), "{unquoted}");
        let quoted = format!("SELECT \"{keyword}\"(1)");
        assert_eq!(parsed_call(&quoted), (true, true), "{quoted}");
    }
    for (sql, expected) in [
        ("SELECT CURRENT_TIMESTAMP(3)", (false, false)),
        ("SELECT floor(123, 2)", (false, true)),
        ("SELECT ceil(123, 2)", (false, true)),
        ("SELECT substr('abc', 1)", (false, true)),
        ("SELECT substring('abc', 1)", (false, true)),
        ("SELECT \"floor\"(1)", (false, true)),
        ("SELECT \"substr\"('abc')", (false, true)),
        ("SELECT * FROM \"unnest\"(ARRAY[1])", (false, true)),
        ("SELECT floor(123 TO day)", (false, false)),
        ("SELECT ceil(123 TO day)", (false, false)),
        ("SELECT substring('abc' FROM 1)", (false, false)),
        ("SELECT substring('abc' FOR 2)", (false, false)),
        (
            "CREATE TABLE public.no_data AS SELECT setval(123) WITH NO DATA",
            (false, false),
        ),
        (
            "CREATE TABLE public.with_data AS SELECT setval(123) WITH DATA",
            (false, true),
        ),
        ("INSERT INTO public.items VALUES (1)", (false, false)),
        ("SELECT ARRAY(SELECT 1)", (false, false)),
        ("SELECT id FROM public.items", (false, false)),
        ("SELECT * FROM unnest(ARRAY[1], ARRAY[2])", (false, false)),
        (
            "SELECT * FROM unnest(ARRAY[1], ARRAY[2]) WITH ORDINALITY",
            (false, false),
        ),
        (
            "SELECT * FROM unnest(ARRAY['a'], ARRAY[NULL])",
            (false, false),
        ),
        ("SELECT * FROM unnest(ids1, ids2)", (false, true)),
        ("SELECT * FROM unnest(ARRAY[$1], ARRAY[2])", (false, true)),
        (
            "SELECT * FROM unnest(ARRAY[setval(123)], ARRAY[2])",
            (false, true),
        ),
        (
            "SELECT * FROM unnest(ARRAY[1::public.probe], ARRAY[2])",
            (false, true),
        ),
        (
            "SELECT * FROM unnest(ARRAY[item_id], ARRAY[2])",
            (false, true),
        ),
        (
            "SELECT * FROM unnest(ARRAY[\"item_id\"], ARRAY[2])",
            (false, true),
        ),
        (
            "SELECT * FROM unnest(ARRAY[1], ARRAY[2]) AS u(a integer, b integer)",
            (false, true),
        ),
    ] {
        assert_eq!(parsed_call(sql), expected, "{sql}");
    }
}
