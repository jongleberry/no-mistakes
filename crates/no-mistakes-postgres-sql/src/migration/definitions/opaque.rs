//! Statements that run code the migration analysis cannot see.
use crate::erased_visit::VisitErased;
use crate::idents::{ident_key, object_name_ident};
use crate::statements::{is_array_subquery, is_inventoried_builtin};
use sqlparser::ast::{
    Expr, Function, FunctionArg, FunctionArgExpr, FunctionArguments, ObjectName, Statement,
    TableFactor, Value, Visitor,
};
use std::ops::ControlFlow;

/// Built-in functions outside the shared inventories that cannot change definitions,
/// `search_path`, or temporary relations.
const SESSION_NEUTRAL: &[&str] = &[
    "currval",
    "current_setting",
    "first_value",
    "jsonb_set",
    "lag",
    "last_value",
    "lead",
    "nextval",
    "ntile",
    "pg_advisory_lock",
    "pg_advisory_unlock",
    "pg_advisory_xact_lock",
    "pg_try_advisory_lock",
    "pg_try_advisory_xact_lock",
    "row_number",
    "setval",
];

/// SQL conditional syntax forms represented as function AST nodes; quoting calls an ordinary
/// function instead.
const CONDITIONAL_FORMS: &[&str] = &["coalesce", "greatest", "least", "nullif"];

/// A query, DML statement, or `CREATE TABLE ... AS` that calls a function outside the
/// built-in inventory, or `set_config` with a parameter name that is not a literal.
pub(in crate::migration) fn calls_opaque_function(statement: &Statement) -> bool {
    match statement {
        Statement::Query(_)
        | Statement::Insert(_)
        | Statement::Update(_)
        | Statement::Delete(_)
        | Statement::Merge(_) => {}
        Statement::CreateTable(table)
            if table.query.is_some() && table.with_data.is_none_or(|clause| clause.data) => {}
        _ => return false,
    }
    statement.visit_erased(&mut OpaqueCalls).is_break()
}

pub(crate) fn opaque_default(expr: &Expr) -> bool {
    expr.visit_erased(&mut OpaqueCalls).is_break()
}

struct OpaqueCalls;

impl Visitor for OpaqueCalls {
    type Break = ();

    fn pre_visit_expr(&mut self, expr: &Expr) -> ControlFlow<()> {
        match expr {
            Expr::Function(function) if opaque_function(function) => ControlFlow::Break(()),
            _ => ControlFlow::Continue(()),
        }
    }

    fn pre_visit_table_factor(&mut self, factor: &TableFactor) -> ControlFlow<()> {
        let (name, args) = match factor {
            TableFactor::Table {
                name,
                args: Some(args),
                ..
            } => (name, args.args.as_slice()),
            TableFactor::Function { name, args, .. } => (name, args.as_slice()),
            _ => return ControlFlow::Continue(()),
        };
        if opaque_call(name, Some(args)) {
            ControlFlow::Break(())
        } else {
            ControlFlow::Continue(())
        }
    }
}

fn opaque_function(function: &Function) -> bool {
    if is_array_subquery(function) {
        return false;
    }
    let args = match &function.args {
        FunctionArguments::List(list) => Some(list.args.as_slice()),
        _ => None,
    };
    opaque_call(&function.name, args)
}

fn opaque_call(name: &ObjectName, args: Option<&[FunctionArg]>) -> bool {
    if is_named(name, "set_config") {
        return !args.is_some_and(literal_first_argument);
    }
    !known(name)
}

fn known(name: &ObjectName) -> bool {
    let bare = name.0.len() == 1;
    is_inventoried_builtin(name)
        || (bare
            && object_name_ident(name).is_some_and(|ident| {
                let key = ident_key(ident);
                SESSION_NEUTRAL.contains(&key.as_str())
                    || (ident.quote_style.is_none() && CONDITIONAL_FORMS.contains(&key.as_str()))
            }))
}

fn is_named(name: &ObjectName, expected: &str) -> bool {
    let in_catalog = match name.0.as_slice() {
        [_] => true,
        [schema, _] => schema
            .as_ident()
            .is_some_and(|schema| ident_key(schema) == "pg_catalog"),
        _ => false,
    };
    in_catalog && object_name_ident(name).is_some_and(|ident| ident_key(ident) == expected)
}

fn literal_first_argument(args: &[FunctionArg]) -> bool {
    matches!(
        args.first(),
        Some(FunctionArg::Unnamed(FunctionArgExpr::Expr(Expr::Value(value))))
            if matches!(
                value.value,
                Value::SingleQuotedString(_)
                    | Value::EscapedStringLiteral(_)
                    | Value::DollarQuotedString(_)
            )
    )
}
