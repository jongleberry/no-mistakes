mod identity;
mod named_arguments;
mod pg_quote;
#[doc(hidden)]
use crate::erased_visit::VisitErased;
pub use identity::{
    catalog_name_key, object_name_identity, parse_relation_identity, relation_part_key,
    relation_suffix_key, relation_suffix_name, resolve_live_creation_key,
    resolve_live_relation_key, resolve_relation_key,
};
pub(crate) use named_arguments::{named_argument_labels, table_factor_named_argument_labels};
pub use pg_quote::pg_quote_ident;
use sqlparser::ast::{Expr, Visit, Visitor};
use std::collections::HashSet;
use std::ops::ControlFlow;

/// Lowercased identifiers referenced anywhere under `expr`.
pub fn collect_ident_names(expr: &Expr) -> Vec<String> {
    collect_names(expr, |ident| ident.value.to_ascii_lowercase())
}

/// PostgreSQL column identities referenced in an expression.
pub fn collect_column_identities(expr: &Expr) -> Vec<String> {
    collect_names(expr, ident_key)
}

fn collect_names(expr: &Expr, key: fn(&sqlparser::ast::Ident) -> String) -> Vec<String> {
    let mut names = Vec::new();
    collect_idents(expr, &mut names, key);
    names.sort();
    names.dedup();
    names
}

pub fn unwrap_expr(expr: &Expr) -> &Expr {
    match expr {
        Expr::Nested(inner) => unwrap_expr(inner),
        other => other,
    }
}

#[doc(hidden)]
pub fn visit_child_exprs(expr: &Expr, visit: &mut impl FnMut(&Expr)) {
    // Expression-named argument labels are syntax, not column references.
    if let Expr::Function(function) = expr {
        for args in [&function.parameters, &function.args] {
            if let sqlparser::ast::FunctionArguments::List(list) = args {
                visit_function_args(&list.args, visit);
            }
        }
        if let Some(filter) = &function.filter {
            visit(filter);
        }
        return;
    }
    visit_direct_exprs(expr, 1, visit);
}

pub(crate) fn visit_shallow_exprs(node: &impl Visit, visit: &mut impl FnMut(&Expr)) {
    visit_direct_exprs(node, 0, visit);
}

fn visit_direct_exprs(node: &impl Visit, direct_depth: usize, visit: &mut impl FnMut(&Expr)) {
    struct Children<'a, F> {
        visit: &'a mut F,
        depth: usize,
        direct_depth: usize,
        queries: usize,
    }
    impl<F: FnMut(&Expr)> Visitor for Children<'_, F> {
        type Break = ();
        fn pre_visit_expr(&mut self, expr: &Expr) -> ControlFlow<()> {
            if self.depth == self.direct_depth && self.queries == 0 {
                (self.visit)(expr);
            }
            self.depth += 1;
            ControlFlow::Continue(())
        }
        fn post_visit_expr(&mut self, _: &Expr) -> ControlFlow<()> {
            self.depth -= 1;
            ControlFlow::Continue(())
        }
        fn pre_visit_query(&mut self, _: &sqlparser::ast::Query) -> ControlFlow<()> {
            self.queries += 1;
            ControlFlow::Continue(())
        }
        fn post_visit_query(&mut self, _: &sqlparser::ast::Query) -> ControlFlow<()> {
            self.queries -= 1;
            ControlFlow::Continue(())
        }
    }
    let _ = node.visit_erased(&mut Children {
        visit,
        depth: 0,
        direct_depth,
        queries: 0,
    });
}

#[doc(hidden)]
pub fn object_name_key(name: &sqlparser::ast::ObjectName) -> String {
    name.0
        .iter()
        .filter_map(|part| match part {
            sqlparser::ast::ObjectNamePart::Identifier(ident) => Some(ident_key(ident)),
            _ => None,
        })
        .collect::<Vec<_>>()
        .join(".")
}

#[doc(hidden)]
pub fn ident_key(ident: &sqlparser::ast::Ident) -> String {
    if ident.quote_style.is_some() {
        ident.value.clone()
    } else {
        ident.value.to_ascii_lowercase()
    }
}

/// SQL spelling for catalog lookup. Keep qualification and preserve quoted case.
pub fn catalog_object_name(name: &sqlparser::ast::ObjectName) -> Option<String> {
    let parts = name
        .0
        .iter()
        .map(|part| {
            let ident = part.as_ident()?;
            let key = ident_key(ident);
            Some(if ident.quote_style.is_some() {
                format!("\"{}\"", key.replace('"', "\"\""))
            } else {
                key
            })
        })
        .collect::<Option<Vec<_>>>()?;
    (!parts.is_empty()).then(|| parts.join("."))
}

#[doc(hidden)]
pub fn object_name_ident(name: &sqlparser::ast::ObjectName) -> Option<&sqlparser::ast::Ident> {
    name.0.iter().rev().find_map(|part| match part {
        sqlparser::ast::ObjectNamePart::Identifier(ident) => Some(ident),
        _ => None,
    })
}

pub(crate) fn insert_ident(local: &mut HashSet<String>, ident: &sqlparser::ast::Ident) {
    let key = ident_key(ident);
    if !key.is_empty() {
        local.insert(key);
    }
}

fn collect_idents(expr: &Expr, names: &mut Vec<String>, key: fn(&sqlparser::ast::Ident) -> String) {
    match unwrap_expr(expr) {
        Expr::Identifier(ident) => names.push(key(ident)),
        Expr::CompoundIdentifier(parts) => {
            if let Some(ident) = parts.last() {
                names.push(key(ident));
            }
        }
        other => visit_child_exprs(other, &mut |child| collect_idents(child, names, key)),
    }
}

pub(crate) fn visit_function_args(
    args: &[sqlparser::ast::FunctionArg],
    visit: &mut impl FnMut(&Expr),
) {
    for arg in args {
        if let Some(expr) = function_arg_expr(arg) {
            visit(expr);
        }
    }
}

pub(crate) fn function_arg_expr(arg: &sqlparser::ast::FunctionArg) -> Option<&Expr> {
    match arg {
        sqlparser::ast::FunctionArg::Unnamed(sqlparser::ast::FunctionArgExpr::Expr(expr))
        | sqlparser::ast::FunctionArg::Named {
            arg: sqlparser::ast::FunctionArgExpr::Expr(expr),
            ..
        }
        | sqlparser::ast::FunctionArg::ExprNamed {
            arg: sqlparser::ast::FunctionArgExpr::Expr(expr),
            ..
        } => Some(expr),
        _ => None,
    }
}

#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
mod tests;

pub(crate) use super::output_label::implicit_output_label;

pub(crate) fn dot_field_names(chain: &[sqlparser::ast::AccessExpr]) -> impl Iterator<Item = &Expr> {
    chain.iter().filter_map(|access| match access {
        sqlparser::ast::AccessExpr::Dot(field @ Expr::Identifier(_)) => Some(field),
        _ => None,
    })
}
