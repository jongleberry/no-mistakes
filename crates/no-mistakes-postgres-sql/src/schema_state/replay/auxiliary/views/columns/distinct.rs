use crate::idents::{ident_key, unwrap_expr};
use crate::output_label::implicit_output_label;
use sqlparser::ast::{Distinct, Expr, Query, Select, SelectItem, SetExpr};
use std::borrow::Cow;

pub(super) fn column_query<'a>(query: &'a Query, select: &Select) -> Option<Cow<'a, Query>> {
    let Some(Distinct::On(keys)) = &select.distinct else {
        return Some(Cow::Borrowed(query));
    };
    let mut source_keys = Vec::new();
    for key in keys {
        if !targets_alias(key, &select.projection)? {
            source_keys.push(key.clone());
        }
    }
    if source_keys.len() == keys.len() {
        return Some(Cow::Borrowed(query));
    }
    let mut query = query.clone();
    let SetExpr::Select(select) = query.body.as_mut() else {
        unreachable!("column query has a SELECT body");
    };
    select.distinct = Some(Distinct::On(source_keys));
    Some(Cow::Owned(query))
}

fn targets_alias(key: &Expr, projection: &[SelectItem]) -> Option<bool> {
    let Expr::Identifier(ident) = unwrap_expr(key) else {
        return Some(false);
    };
    let name = ident_key(ident);
    let mut outputs = projection.iter().filter_map(|item| match item {
        SelectItem::ExprWithAlias { alias, .. } if ident_key(alias) == name => Some(true),
        SelectItem::UnnamedExpr(expr) if implicit_output_label(expr).as_ref() == Some(&name) => {
            Some(false)
        }
        _ => None,
    });
    let alias = outputs.next().unwrap_or(false);
    outputs.next().is_none().then_some(alias)
}
