use sqlparser::ast::{GroupByExpr, Ident, Query, Select, SelectItem, SetExpr};

pub(super) fn render(query: &Query, aliases: &[Ident]) -> String {
    if aliases.is_empty() {
        return query.to_string();
    }
    if can_relabel(query) {
        let mut query = query.clone();
        if let SetExpr::Select(select) = query.body.as_mut() {
            relabel(select, aliases);
        }
        query.to_string()
    } else {
        // The original select names remain visible to ORDER BY, GROUP BY, and DISTINCT ON.
        let aliases = aliases
            .iter()
            .map(ToString::to_string)
            .collect::<Vec<_>>()
            .join(", ");
        format!("SELECT * FROM ({query}) AS view_output ({aliases})")
    }
}

fn can_relabel(query: &Query) -> bool {
    let SetExpr::Select(select) = query.body.as_ref() else {
        return false;
    };
    query.order_by.is_none()
        && select.distinct.is_none()
        && matches!(&select.group_by, GroupByExpr::Expressions(exprs, modifiers) if exprs.is_empty() && modifiers.is_empty())
        && select.projection.iter().all(|item| {
            matches!(
                item,
                SelectItem::ExprWithAlias { .. } | SelectItem::UnnamedExpr(_)
            )
        })
}

fn relabel(select: &mut Select, aliases: &[Ident]) {
    for (item, alias) in select.projection.iter_mut().zip(aliases) {
        let expr = match item {
            SelectItem::ExprWithAlias { expr, .. } | SelectItem::UnnamedExpr(expr) => expr.clone(),
            _ => continue,
        };
        *item = SelectItem::ExprWithAlias {
            expr,
            alias: alias.clone(),
        };
    }
}
