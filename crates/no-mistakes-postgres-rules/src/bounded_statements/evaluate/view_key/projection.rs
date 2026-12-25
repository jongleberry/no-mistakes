//! Where a view's select list puts the columns of the base key.
use no_mistakes_postgres_sql::idents::{ident_key, object_name_ident, unwrap_expr};
use no_mistakes_postgres_sql::statements::expression_keeps_rows;
use sqlparser::ast::{
    Expr, OrderByKind, Query, Select, SelectItem, SelectItemQualifiedWildcardKind,
    WildcardAdditionalOptions,
};
use std::{collections::BTreeSet, sync::Arc};

/// What a wide view may select and order by beside the key.
pub(super) struct Others {
    /// The qualifiers of the joined tables.
    pub(super) joined: Vec<String>,
    pub(super) scalar_functions: Arc<BTreeSet<Vec<String>>>,
}

impl Others {
    /// Whether an item that is not a column of the base leaves one row for each base row.
    fn skips(&self, expr: &Expr) -> bool {
        match unwrap_expr(expr) {
            // Reached only in a view with joins, where the owner of a bare name is unknown.
            Expr::Identifier(_) => true,
            Expr::CompoundIdentifier(_) => qualified_column(expr, &self.joined).is_some(),
            other => expression_keeps_rows(other, self.scalar_functions.clone()),
        }
    }

    pub(super) fn order_keeps_rows(&self, query: &Query) -> bool {
        let Some(OrderByKind::Expressions(items)) = query.order_by.as_ref().map(|by| &by.kind)
        else {
            return true;
        };
        items
            .iter()
            .all(|item| expression_keeps_rows(&item.expr, self.scalar_functions.clone()))
    }
}

/// The view's names for `primary_key`. Without `others`, every item before a base star must
/// be a base column, and the items after it are not read.
pub(super) fn projected(
    select: &Select,
    base_quals: &[String],
    primary_key: &[String],
    bare_columns: bool,
    others: Option<&Others>,
) -> Option<Vec<String>> {
    let mut saw_base_star = false;
    let mut columns = Vec::new();
    for item in &select.projection {
        let (expr, alias) = match item {
            SelectItem::Wildcard(options) if plain_star(options) => {
                saw_base_star = true;
                continue;
            }
            SelectItem::Wildcard(_) => return None,
            SelectItem::QualifiedWildcard(
                SelectItemQualifiedWildcardKind::ObjectName(name),
                options,
            ) if plain_star(options) => {
                saw_base_star |= object_name_ident(name)
                    .is_some_and(|ident| base_quals.iter().any(|qual| qual == &ident_key(ident)));
                continue;
            }
            SelectItem::QualifiedWildcard(_, _) => return None,
            _ if saw_base_star && others.is_none() => continue,
            SelectItem::UnnamedExpr(expr) => (expr, None),
            SelectItem::ExprWithAlias { expr, alias } => (expr, Some(alias)),
            _ => return None,
        };
        match base_column(expr, base_quals, bare_columns) {
            Some(physical) => {
                let visible = alias.map_or_else(|| physical.clone(), ident_key);
                columns.push((physical, visible));
            }
            None if others.is_some_and(|others| others.skips(expr)) => {}
            None => return None,
        }
    }
    if saw_base_star {
        return Some(primary_key.to_vec());
    }
    primary_key
        .iter()
        .map(|column| {
            columns
                .iter()
                .find(|(physical, _)| physical.eq_ignore_ascii_case(column))
                .map(|(_, visible)| visible.clone())
        })
        .collect()
}

fn base_column(expr: &Expr, quals: &[String], bare: bool) -> Option<String> {
    match unwrap_expr(expr) {
        Expr::Identifier(ident) if bare => Some(ident_key(ident)),
        Expr::CompoundIdentifier(_) => qualified_column(expr, quals),
        _ => None,
    }
}

pub(super) fn qualified_column(expr: &Expr, quals: &[String]) -> Option<String> {
    let Expr::CompoundIdentifier(parts) = unwrap_expr(expr) else {
        return None;
    };
    if parts.len() < 2 {
        return None;
    }
    let column = ident_key(parts.last()?);
    let qualifier = ident_key(&parts[parts.len() - 2]);
    quals
        .iter()
        .any(|name| name == &qualifier)
        .then_some(column)
}

fn plain_star(options: &WildcardAdditionalOptions) -> bool {
    options.opt_ilike.is_none()
        && options.opt_exclude.is_none()
        && options.opt_except.is_none()
        && options.opt_replace.is_none()
        && options.opt_rename.is_none()
        && options.opt_alias.is_none()
}
