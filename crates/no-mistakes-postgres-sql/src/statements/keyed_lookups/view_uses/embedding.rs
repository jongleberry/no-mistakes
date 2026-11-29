use crate::fx::FxHashSet;
use crate::idents::{object_name_identity, unwrap_expr, visit_child_exprs};
use sqlparser::ast::{Expr, Function, FunctionArg, FunctionArgExpr, FunctionArguments, Ident};

pub(super) fn projection_functions(expr: &Expr, out: &mut FxHashSet<*const Expr>) {
    let expr = unwrap_expr(expr);
    if let Expr::Function(function) = expr {
        if whole_row(function).is_some() {
            out.insert(std::ptr::from_ref(expr));
        }
    }
    visit_child_exprs(expr, &mut |child| projection_functions(child, out));
}

pub(super) fn whole_row(function: &Function) -> Option<(&Expr, &Ident)> {
    let name = object_name_identity(&function.name);
    if !matches!(
        name.as_str(),
        "to_jsonb"
            | "to_json"
            | "row_to_json"
            | "pg_catalog.to_jsonb"
            | "pg_catalog.to_json"
            | "pg_catalog.row_to_json"
    ) || function.over.is_some()
        || function.filter.is_some()
    {
        return None;
    }
    let FunctionArguments::List(list) = &function.args else {
        return None;
    };
    let row = match list.args.as_slice() {
        [FunctionArg::Unnamed(FunctionArgExpr::Expr(row))] => row,
        [FunctionArg::Unnamed(FunctionArgExpr::Expr(row)), FunctionArg::Unnamed(FunctionArgExpr::Expr(_))]
            if matches!(name.as_str(), "row_to_json" | "pg_catalog.row_to_json") =>
        {
            row
        }
        _ => return None,
    };
    if !list.clauses.is_empty() || list.duplicate_treatment.is_some() {
        return None;
    }
    let row = unwrap_expr(row);
    let Expr::Identifier(alias) = row else {
        return None;
    };
    Some((row, alias))
}

pub(super) fn qualified_wildcard_args(function: &Function) -> impl Iterator<Item = String> + '_ {
    let args = match &function.args {
        FunctionArguments::List(list) => list.args.as_slice(),
        _ => &[],
    };
    args.iter().filter_map(|arg| {
        let expr = match arg {
            FunctionArg::Unnamed(expr)
            | FunctionArg::Named { arg: expr, .. }
            | FunctionArg::ExprNamed { arg: expr, .. } => expr,
        };
        match expr {
            FunctionArgExpr::QualifiedWildcard(name) => Some(object_name_identity(name)),
            _ => None,
        }
    })
}
