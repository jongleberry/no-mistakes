use no_mistakes_postgres_sql::idents::{ident_key, unwrap_expr};
use sqlparser::ast::{
    Expr, Query, Select, SelectItem, SetExpr, SetQuantifier, TableAliasColumnDef, TableFactor,
};

pub(super) fn query_columns(query: &Query) -> Option<Vec<String>> {
    query
        .pipe_operators
        .is_empty()
        .then(|| columns(&query.body, &[]))
        .flatten()
}

fn columns(body: &SetExpr, aliases: &[TableAliasColumnDef]) -> Option<Vec<String>> {
    match body {
        SetExpr::Select(select) => select_columns(select, aliases),
        SetExpr::Query(query) if query.pipe_operators.is_empty() => columns(&query.body, aliases),
        SetExpr::SetOperation {
            left,
            set_quantifier,
            ..
        } if !matches!(
            set_quantifier,
            SetQuantifier::ByName | SetQuantifier::AllByName | SetQuantifier::DistinctByName
        ) =>
        {
            columns(left, aliases)
        }
        _ => None,
    }
}

fn select_columns(select: &Select, aliases: &[TableAliasColumnDef]) -> Option<Vec<String>> {
    if let [SelectItem::Wildcard(options)] = select.projection.as_slice() {
        if *options == Default::default() {
            return derived_columns(select, aliases);
        }
    }
    select
        .projection
        .iter()
        .enumerate()
        .map(|(index, item)| match item {
            SelectItem::ExprWithAlias { .. } | SelectItem::UnnamedExpr(_) => aliases
                .get(index)
                .map(|alias| ident_key(&alias.name))
                .or_else(|| column_name(item)),
            _ => None,
        })
        .collect()
}

fn derived_columns(select: &Select, aliases: &[TableAliasColumnDef]) -> Option<Vec<String>> {
    let [source] = select.from.as_slice() else {
        return None;
    };
    let TableFactor::Derived {
        subquery,
        alias: Some(alias),
        ..
    } = &source.relation
    else {
        return None;
    };
    if !source.joins.is_empty() || !subquery.pipe_operators.is_empty() {
        return None;
    }
    let mut layout = columns(&subquery.body, &alias.columns)?;
    for (name, alias) in layout.iter_mut().zip(aliases) {
        *name = ident_key(&alias.name);
    }
    Some(layout)
}

fn column_name(item: &SelectItem) -> Option<String> {
    match item {
        SelectItem::ExprWithAlias { alias, .. } => Some(ident_key(alias)),
        SelectItem::UnnamedExpr(expr) => match unwrap_expr(expr) {
            Expr::Identifier(ident) => Some(ident_key(ident)),
            Expr::CompoundIdentifier(parts) => parts.last().map(ident_key),
            _ => None,
        },
        _ => None,
    }
}
