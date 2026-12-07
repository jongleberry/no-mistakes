use crate::erased_visit::VisitErased;
use crate::idents::ident_key;
use crate::schema_state::replay::alter::expressions::pg_ident;
use crate::schema_state::{SchemaRelation, SchemaState};
use crate::select_ast::select_from_relation;
use sqlparser::ast::{
    Expr, Ident, ObjectName, Query, SelectItem, SelectItemQualifiedWildcardKind, SetExpr,
    TableAlias, TableFactor, Visitor,
};
use std::{borrow::Cow, ops::ControlFlow};

pub(super) fn freeze<'a>(state: &SchemaState, mut query: Cow<'a, Query>) -> Option<Cow<'a, Query>> {
    if !has_projection_wildcard(&query) {
        return Some(query);
    }
    expand_projection(state, query.to_mut())?;
    (!has_projection_wildcard(&query)).then_some(query)
}

fn expand_projection(state: &SchemaState, query: &mut Query) -> Option<()> {
    if query.with.is_some() {
        return None;
    }
    if let SetExpr::Table(table) = query.body.as_ref() {
        let schema = table.schema_name.as_ref()?;
        let name = table.table_name.as_ref()?;
        let key = (ident_key(schema), ident_key(name));
        let columns = known_columns(state, &key)?;
        let relation = ObjectName::from(vec![schema.clone(), name.clone()]);
        *query.body = select_from_relation(relation, column_items(&columns).collect());
        return Some(());
    }
    let SetExpr::Select(select) = query.body.as_mut() else {
        return None;
    };
    let [source] = select.from.as_slice() else {
        return None;
    };
    if !source.joins.is_empty() {
        return None;
    }
    let TableFactor::Table {
        name,
        alias,
        args: None,
        ..
    } = &source.relation
    else {
        return None;
    };
    let [schema, table] = name.0.as_slice() else {
        return None;
    };
    let key = (ident_key(schema.as_ident()?), ident_key(table.as_ident()?));
    if alias
        .as_ref()
        .is_some_and(|alias| !alias.columns.is_empty())
    {
        return None;
    }
    let columns = known_columns(state, &key)?;
    let mut projection = Vec::new();
    for item in std::mem::take(&mut select.projection) {
        match item {
            SelectItem::Wildcard(options) if options == Default::default() => {
                projection.extend(column_items(&columns));
            }
            SelectItem::QualifiedWildcard(
                SelectItemQualifiedWildcardKind::ObjectName(name),
                options,
            ) if options == Default::default() && matches_source(&name, &key, alias.as_ref()) => {
                projection.extend(column_items(&columns));
            }
            item @ (SelectItem::ExprWithAlias { .. } | SelectItem::UnnamedExpr(_)) => {
                projection.push(item);
            }
            _ => return None,
        }
    }
    select.projection = projection;
    Some(())
}

fn matches_source(name: &ObjectName, key: &super::RelationKey, alias: Option<&TableAlias>) -> bool {
    match (name.0.as_slice(), alias) {
        ([table], None) => table
            .as_ident()
            .is_some_and(|name| ident_key(name) == key.1),
        ([table], Some(alias)) => table
            .as_ident()
            .is_some_and(|name| ident_key(name) == ident_key(&alias.name)),
        ([schema, table], None) => {
            schema
                .as_ident()
                .is_some_and(|name| ident_key(name) == key.0)
                && table
                    .as_ident()
                    .is_some_and(|name| ident_key(name) == key.1)
        }
        _ => false,
    }
}

fn known_columns(state: &SchemaState, key: &super::RelationKey) -> Option<Vec<Ident>> {
    let SchemaRelation {
        columns, coverage, ..
    } = state.relations.get(key)?;
    (coverage.columns.is_proven() && !columns.is_empty()).then(|| {
        columns
            .iter()
            .map(|column| pg_ident(&column.name))
            .collect()
    })
}

fn column_items(columns: &[Ident]) -> impl Iterator<Item = SelectItem> + '_ {
    columns
        .iter()
        .cloned()
        .map(|column| SelectItem::UnnamedExpr(Expr::Identifier(column)))
}

fn has_projection_wildcard(query: &Query) -> bool {
    struct ProjectedWildcard;

    impl Visitor for ProjectedWildcard {
        type Break = ();

        fn pre_visit_query(&mut self, query: &Query) -> ControlFlow<()> {
            if set_projection_has_wildcard(&query.body) {
                ControlFlow::Break(())
            } else {
                ControlFlow::Continue(())
            }
        }
    }

    query.visit_erased(&mut ProjectedWildcard).is_break()
}

fn set_projection_has_wildcard(body: &SetExpr) -> bool {
    match body {
        SetExpr::Select(select) => select.projection.iter().any(|item| {
            matches!(
                item,
                SelectItem::Wildcard(_) | SelectItem::QualifiedWildcard(..)
            )
        }),
        SetExpr::SetOperation { left, right, .. } => {
            set_projection_has_wildcard(left) || set_projection_has_wildcard(right)
        }
        SetExpr::Table(_) => true,
        _ => false,
    }
}
