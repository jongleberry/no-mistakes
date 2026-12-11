use super::{mutation_target, sort_calls, DdlFunctionReference};
use crate::parse::parse_postgres_sql;
use crate::source::{PostgresSqlFunctionReference, PostgresSqlIdentifier, PostgresSqlName};
use sqlparser::ast::{Statement, TableFactor, TableObject};

fn ident(value: &str) -> PostgresSqlIdentifier {
    PostgresSqlIdentifier {
        value: value.into(),
        quoted: false,
        identity: value.into(),
    }
}

#[test]
fn mutation_target_extracts_table_names_for_insert_and_update() {
    let Statement::Insert(insert) =
        &parse_postgres_sql("INSERT INTO public.t VALUES (1)").unwrap()[0]
    else {
        panic!("expected insert");
    };
    assert!(mutation_target(&Statement::Insert(insert.clone())).is_some());

    let mut non_table_insert = insert.clone();
    let sqlparser::ast::Expr::Function(func) =
        crate::parse::parse_postgres_expression("f()").unwrap()
    else {
        panic!("expected function");
    };
    non_table_insert.table = TableObject::TableFunction(func);
    assert!(mutation_target(&Statement::Insert(non_table_insert)).is_none());

    let Statement::Update(update) = &parse_postgres_sql("UPDATE public.t SET id = 2").unwrap()[0]
    else {
        panic!("expected update");
    };
    let mut non_table_update = update.clone();
    non_table_update.table.relation = TableFactor::NestedJoin {
        table_with_joins: Box::new(update.table.clone()),
        alias: None,
    };
    assert!(mutation_target(&Statement::Update(non_table_update)).is_none());

    let select = &parse_postgres_sql("SELECT 1").unwrap()[0];
    assert!(mutation_target(select).is_none());
}

#[test]
fn sort_calls_orders_by_argument_types_when_name_and_span_match() {
    let make = |args: Option<Vec<&str>>| DdlFunctionReference {
        reference: PostgresSqlFunctionReference {
            name: PostgresSqlName {
                parts: vec![ident("f")],
                sql: "f".into(),
            },
            span: None,
        },
        argument_types: args.map(|items| items.into_iter().map(String::from).collect()),
        count_star: false,
        argument_count: None,
        unsupported_count_syntax: false,
    };
    let mut list = vec![
        make(Some(vec!["text"])),
        make(Some(vec!["integer"])),
        make(Some(vec!["integer"])),
    ];
    sort_calls(&mut list);
    assert_eq!(list.len(), 2);
    assert_eq!(list[0].argument_types, Some(vec!["integer".into()]));
    assert_eq!(list[1].argument_types, Some(vec!["text".into()]));
}
