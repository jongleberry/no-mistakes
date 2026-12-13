//! Type-inventory replay's stricter view of executable queries.
use super::opaque::{self, conditional_form, opaque_call};
use crate::erased_visit::VisitErased;
use crate::idents::ident_key;
use crate::statements::{is_array_subquery, is_sql_datetime_keyword};
use sqlparser::ast::{
    Expr, Function, FunctionArg, FunctionArguments, ObjectName, Statement, TableFactor, Visitor,
};
use std::ops::ControlFlow;

/// A stricter query classification used only for fresh type-inventory evidence.
/// Definition tracking can trust a catalog spelling, but type-inventory replay cannot:
/// an exact user overload of that spelling may run instead and create types.
pub(in crate::migration) fn calls_type_inventory_function(statement: &Statement) -> bool {
    opaque::calls_opaque_function(statement)
        || (opaque::executable_query(statement)
            && statement.visit_erased(&mut TypeInventoryCalls).is_break())
}

struct TypeInventoryCalls;

impl Visitor for TypeInventoryCalls {
    type Break = ();

    fn pre_visit_expr(&mut self, expr: &Expr) -> ControlFlow<()> {
        match expr {
            Expr::Function(function) if type_inventory_function(function) => ControlFlow::Break(()),
            _ if crate::routine_syntax::overloadable_builtin_form(expr) => ControlFlow::Break(()),
            _ => ControlFlow::Continue(()),
        }
    }

    fn pre_visit_table_factor(&mut self, factor: &TableFactor) -> ControlFlow<()> {
        if matches!(factor, TableFactor::UNNEST { .. })
            && !crate::routine_syntax::inventory_safe_multi_unnest(factor)
        {
            return ControlFlow::Break(());
        }
        let Some((name, args)) = opaque::table_call(factor) else {
            return ControlFlow::Continue(());
        };
        if !keyword_syntax(name) && overloadable_builtin(name, Some(args)) {
            ControlFlow::Break(())
        } else {
            ControlFlow::Continue(())
        }
    }
}

fn type_inventory_function(function: &Function) -> bool {
    if is_array_subquery(function)
        || keyword_syntax(&function.name)
        || matches!(function.args, FunctionArguments::None)
    {
        return false;
    }
    let args = match &function.args {
        FunctionArguments::List(list) => Some(list.args.as_slice()),
        _ => None,
    };
    overloadable_builtin(&function.name, args)
}

fn overloadable_builtin(name: &ObjectName, args: Option<&[FunctionArg]>) -> bool {
    !explicit_pg_catalog(name) && !opaque_call(name, args)
}

fn keyword_syntax(name: &ObjectName) -> bool {
    conditional_form(name) || is_sql_datetime_keyword(name)
}

fn explicit_pg_catalog(name: &ObjectName) -> bool {
    match name.0.as_slice() {
        [schema, _] => schema
            .as_ident()
            .is_some_and(|schema| ident_key(schema) == "pg_catalog"),
        _ => false,
    }
}
