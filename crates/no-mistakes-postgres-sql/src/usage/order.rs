use super::SqlCatalogUsage;
use crate::idents::ident_key;
use sqlparser::ast::{Expr, OrderByKind, Query, SelectItem, SetExpr};

impl SqlCatalogUsage {
    pub(super) fn skip_output_aliases(&mut self, query: &Query) {
        let Some(order_by) = &query.order_by else {
            return;
        };
        let OrderByKind::Expressions(items) = &order_by.kind else {
            return;
        };
        let aliases = output_aliases(&query.body);
        for item in items {
            if let Expr::Identifier(name) = &item.expr {
                if aliases.contains(&ident_key(name)) {
                    self.non_column_refs
                        .insert(std::ptr::from_ref(&item.expr).addr());
                }
            }
        }
    }
}

fn output_aliases(body: &SetExpr) -> Vec<String> {
    match body {
        SetExpr::Select(select) => select
            .projection
            .iter()
            .filter_map(|item| match item {
                SelectItem::ExprWithAlias { alias, .. } => Some(ident_key(alias)),
                _ => None,
            })
            .collect(),
        SetExpr::SetOperation { left, .. } => output_aliases(left),
        SetExpr::Query(query) => output_aliases(&query.body),
        _ => Vec::new(),
    }
}
