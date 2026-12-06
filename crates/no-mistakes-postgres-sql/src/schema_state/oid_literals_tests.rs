use super::{literal, regtype_literal, routine_name, single_argument};
use sqlparser::ast::{Expr, SelectItem, SetExpr, Statement};
use std::collections::BTreeMap;

fn expressions() -> BTreeMap<String, Expr> {
    let sql = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../fixtures/postgres/schema-state/ddl-oid-dependency/6_oid_helper_inputs.sql"
    ));
    crate::parse_postgres_sql(sql)
        .unwrap()
        .into_iter()
        .map(|statement| {
            let Statement::Query(query) = statement else {
                panic!("{statement:?}");
            };
            let SetExpr::Select(select) = *query.body else {
                panic!("{:?}", query.body);
            };
            let [SelectItem::ExprWithAlias { expr, alias }] = select.projection.as_slice() else {
                panic!("{:?}", select.projection);
            };
            (alias.value.clone(), expr.clone())
        })
        .collect()
}

#[test]
fn catalog_conversions_extract_only_a_single_literal_argument() {
    let cases = expressions();
    let literal = literal(&cases["catalog_conversion"], "regtype").unwrap();
    assert_eq!(
        literal.clone().into_string().as_deref(),
        Some("public.fixture_status")
    );
    assert!(regtype_literal(&cases["catalog_conversion"]).is_some());
    assert!(regtype_literal(&cases["runtime_conversion"]).is_none());
    assert!(regtype_literal(&cases["missing_conversion_argument"]).is_none());
    for name in [
        "keyword_call",
        "multiple_arguments",
        "aggregate_ordered_call",
    ] {
        let Expr::Function(call) = &cases[name] else {
            panic!("{:?}", cases[name]);
        };
        assert!(single_argument(call).is_none(), "{name}");
    }
}

#[test]
fn regtype_literals_do_not_invent_names_for_oids_null_or_malformed_input() {
    let cases = expressions();
    for name in [
        "numeric_type",
        "null_type",
        "numeric_type_spelling",
        "malformed_type_name",
        "malformed_type_suffix",
    ] {
        assert!(regtype_literal(&cases[name]).is_none(), "{name}");
    }
}

#[test]
fn regprocedure_literals_preserve_scope_and_require_complete_zero_argument_spelling() {
    let cases = expressions();
    for (name, expected_schema, exact_empty_arguments) in [
        ("bare_routine_name", None, true),
        ("nonzero_routine", Some("public"), false),
        ("malformed_routine_suffix", Some("public"), false),
    ] {
        let value = literal(&cases[name], "regprocedure").unwrap();
        let (routine, zero_arguments) = routine_name(value).unwrap();
        assert_eq!(routine.schema.as_deref(), expected_schema, "{name}");
        assert_eq!(routine.name, "local_routine", "{name}");
        assert_eq!(zero_arguments, exact_empty_arguments, "{name}");
    }
    for name in [
        "database_qualified_routine",
        "missing_routine_signature",
        "malformed_routine_name",
        "numeric_routine_spelling",
        "numeric_routine",
        "null_routine",
    ] {
        let value = literal(&cases[name], "regprocedure").unwrap();
        assert!(routine_name(value).is_none(), "{name}");
    }
}
