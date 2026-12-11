use crate::idents::{ident_key, unwrap_expr};
use crate::output_label::implicit_output_label;
use crate::schema_state::{SchemaColumn, SchemaView};
use crate::{parse_postgres_sql, schema_state::replay::alter::expressions::pg_ident};
use sqlparser::ast::{
    Expr, GroupByExpr, Ident, OrderBy, OrderByKind, Query, Select, SelectItem, SetExpr, Statement,
    Value,
};

pub(in crate::schema_state::replay) fn rename_output(
    view: &mut SchemaView,
    columns: &[SchemaColumn],
    old: &str,
    new: &str,
) {
    if view.has_proven_definition() {
        if let Some(definition) = renamed_definition(&view.definition, columns, old, new) {
            view.definition = definition;
        } else {
            view.definition_stale = true;
        }
    }
}

fn renamed_definition(
    definition: &str,
    columns: &[SchemaColumn],
    old: &str,
    new: &str,
) -> Option<String> {
    // Re-render the stored SELECT only when a later DDL statement changes its output.
    let statements = parse_postgres_sql(definition).ok()?;
    let [Statement::Query(query)] = statements.as_slice() else {
        return None;
    };
    let mut aliases = if columns.is_empty() {
        let SetExpr::Select(select) = query.body.as_ref() else {
            return None;
        };
        select
            .projection
            .iter()
            .map(output_name)
            .collect::<Option<Vec<_>>>()?
    } else {
        columns.iter().map(|column| column.name.clone()).collect()
    };
    let mut positions = aliases.iter().enumerate().filter(|(_, name)| *name == old);
    let (position, _) = positions.next()?;
    if positions.next().is_some() {
        return None;
    }
    aliases[position] = new.into();
    let aliases: Vec<_> = aliases.iter().map(|name| pg_ident(name)).collect();
    render(query, &aliases)
}

pub(super) fn render(query: &Query, aliases: &[Ident]) -> Option<String> {
    if aliases.is_empty() {
        return Some(query.to_string());
    }
    let mut query = query.clone();
    let SetExpr::Select(select) = query.body.as_mut() else {
        return None;
    };
    if !can_relabel(select) {
        return None;
    }
    if let Some(order_by) = &mut query.order_by {
        preserve_order(order_by, &select.projection, aliases)?;
    }
    relabel(select, aliases);
    Some(query.to_string())
}

fn can_relabel(select: &Select) -> bool {
    select.distinct.is_none()
        && matches!(&select.group_by, GroupByExpr::Expressions(exprs, modifiers) if exprs.is_empty() && modifiers.is_empty())
        && select.projection.iter().all(|item| {
            matches!(
                item,
                SelectItem::ExprWithAlias { .. } | SelectItem::UnnamedExpr(_)
            )
        })
}

fn preserve_order(
    order_by: &mut OrderBy,
    projection: &[SelectItem],
    aliases: &[Ident],
) -> Option<()> {
    let OrderByKind::Expressions(keys) = &mut order_by.kind else {
        return None;
    };
    for key in keys {
        let Expr::Identifier(ident) = unwrap_expr(&key.expr) else {
            continue;
        };
        let name = ident_key(ident);
        match output_position(projection, &name)? {
            Some(position) if position < aliases.len() => {
                key.expr = Expr::value(Value::Number((position + 1).to_string(), false));
            }
            None if aliases.iter().any(|alias| ident_key(alias) == name) => return None,
            _ => {}
        }
    }
    Some(())
}

fn output_position(projection: &[SelectItem], name: &str) -> Option<Option<usize>> {
    let mut found = None;
    for (position, item) in projection.iter().enumerate() {
        let item_name = output_name(item)?;
        if item_name == name && found.replace(position).is_some() {
            return None;
        }
    }
    Some(found)
}

fn output_name(item: &SelectItem) -> Option<String> {
    match item {
        SelectItem::ExprWithAlias { alias, .. } => Some(ident_key(alias)),
        SelectItem::UnnamedExpr(expr) => implicit_output_label(expr),
        _ => None,
    }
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
