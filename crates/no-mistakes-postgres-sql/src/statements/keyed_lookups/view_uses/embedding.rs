use crate::fx::FxHashSet;
use crate::idents::{object_name_identity, unwrap_expr, visit_child_exprs, visit_shallow_exprs};
use crate::statements::keyed_lookups::windows::WindowPlan;
use sqlparser::ast::{
    Expr, Function, FunctionArg, FunctionArgExpr, FunctionArguments, Ident, ObjectName,
    OrderByKind, Query, Select,
};

pub(super) fn named_projection_functions(select: &Select, out: &mut FxHashSet<*const Expr>) {
    if !select.named_window.is_empty() {
        for (expr, _) in WindowPlan::new(select, &[]).named_expressions(select) {
            projection_functions(expr, out);
        }
    }
}

pub(super) fn named_order_functions(query: &Query, out: &mut FxHashSet<*const Expr>) {
    let Some(select) = crate::output_label::leftmost_output(&query.body)
        .as_select()
        .filter(|select| !select.named_window.is_empty())
    else {
        return;
    };
    let Some(OrderByKind::Expressions(items)) = query.order_by.as_ref().map(|order| &order.kind)
    else {
        return;
    };
    let order: Vec<_> = items.iter().map(|item| &item.expr).collect();
    for (expr, _) in WindowPlan::new(select, &order).named_expressions(select) {
        projection_functions(expr, out);
    }
}

pub(super) fn projection_functions(expr: &Expr, out: &mut FxHashSet<*const Expr>) {
    let expr = unwrap_expr(expr);
    if let Expr::Function(function) = expr {
        if whole_row(function).is_some() {
            out.insert(std::ptr::from_ref(expr));
        }
        for args in [&function.parameters, &function.args] {
            if let FunctionArguments::List(list) = args {
                visit_shallow_exprs(&list.clauses, &mut |child| projection_functions(child, out));
            }
        }
        visit_shallow_exprs(&function.within_group, &mut |child| {
            projection_functions(child, out);
        });
    }
    visit_child_exprs(expr, &mut |child| projection_functions(child, out));
}

pub(super) enum RowArgument<'a> {
    Bare(&'a Expr, &'a Ident),
    Qualified(Option<&'a Expr>, &'a ObjectName),
}

pub(super) fn whole_row(function: &Function) -> Option<RowArgument<'_>> {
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
        [FunctionArg::Unnamed(row)] => row,
        [FunctionArg::Unnamed(row), FunctionArg::Unnamed(FunctionArgExpr::Expr(_))]
            if matches!(name.as_str(), "row_to_json" | "pg_catalog.row_to_json") =>
        {
            row
        }
        _ => return None,
    };
    if !list.clauses.is_empty() || list.duplicate_treatment.is_some() {
        return None;
    }
    match row {
        FunctionArgExpr::QualifiedWildcard(name) => Some(RowArgument::Qualified(None, name)),
        FunctionArgExpr::Expr(row) => {
            let row = unwrap_expr(row);
            match row {
                Expr::Identifier(alias) => Some(RowArgument::Bare(row, alias)),
                Expr::QualifiedWildcard(name, _) => Some(RowArgument::Qualified(Some(row), name)),
                _ => None,
            }
        }
        _ => None,
    }
}

pub(super) fn qualified_wildcard_args(function: &Function) -> impl Iterator<Item = &ObjectName> {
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
            FunctionArgExpr::QualifiedWildcard(name) => Some(name),
            _ => None,
        }
    })
}
