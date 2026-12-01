use super::SqlCatalogUsage;
use crate::idents::{ident_key, unwrap_expr};
use sqlparser::ast::{Distinct, Expr, OrderByKind, Query, Select, SelectItem, SetExpr};

impl SqlCatalogUsage {
    pub(super) fn skip_output_aliases(&mut self, query: &Query) {
        let Some(order_by) = &query.order_by else {
            return;
        };
        let OrderByKind::Expressions(items) = &order_by.kind else {
            return;
        };
        let aliases = output_aliases(&query.body);
        self.skip_names(items.iter().map(|item| &item.expr), &aliases);
    }

    pub(super) fn skip_distinct_aliases(&mut self, select: &Select) {
        if let Some(Distinct::On(exprs)) = &select.distinct {
            self.skip_names(exprs.iter(), &projection_aliases(select));
        }
    }

    fn skip_names<'a>(&mut self, exprs: impl Iterator<Item = &'a Expr>, aliases: &[String]) {
        for expr in exprs {
            let inner = unwrap_expr(expr);
            if matches!(inner, Expr::Identifier(name) if aliases.contains(&ident_key(name))) {
                self.non_column_refs
                    .insert(std::ptr::from_ref(inner).addr());
            }
        }
    }
}

fn projection_aliases(select: &Select) -> Vec<String> {
    select
        .projection
        .iter()
        .filter_map(|item| match item {
            SelectItem::ExprWithAlias { alias, .. } => Some(ident_key(alias)),
            SelectItem::UnnamedExpr(Expr::Function(function)) => function
                .name
                .0
                .last()
                .and_then(|part| part.as_ident())
                .map(ident_key),
            _ => None,
        })
        .collect()
}

fn output_aliases(body: &SetExpr) -> Vec<String> {
    match body {
        SetExpr::Select(select) => projection_aliases(select),
        SetExpr::SetOperation { left, .. } => output_aliases(left),
        SetExpr::Query(query) => output_aliases(&query.body),
        _ => Vec::new(),
    }
}
