mod recovery;
use crate::erased_visit::VisitErased;
use crate::idents::ident_key;
use crate::schema_state::replay::alter::expressions::pg_ident;
use crate::schema_state::{SchemaRelation, SchemaState};
use crate::select_ast::select_from_relation;
pub(super) use recovery::recovery_layout;
use sqlparser::ast::{
    Expr, Ident, ObjectName, Query, SelectItem, SelectItemQualifiedWildcardKind, SetExpr,
    TableAlias, TableFactor, Visitor,
};
use std::{borrow::Cow, ops::ControlFlow};
mod scope;

pub(super) fn freeze<'a>(
    state: &SchemaState,
    mut query: Cow<'a, Query>,
) -> (Option<Cow<'a, Query>>, Option<String>) {
    let Some(first) = unavailable(&query) else {
        return (Some(query), None);
    };
    if let Err(item) = scope::expand(state, query.to_mut(), &Default::default()) {
        return (None, Some(item.unwrap_or(first)));
    }
    match unavailable(&query) {
        Some(item) => (None, Some(item)),
        None => (Some(query), None),
    }
}

fn expand_projection(state: &SchemaState, query: &mut Query, ctes: &scope::Layouts) -> Option<()> {
    if !set_projection_has_wildcard(&query.body) {
        return Some(());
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
    let (key, columns) = scope::source(state, name, alias.as_ref(), ctes)?;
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

pub(super) fn unavailable(query: &Query) -> Option<String> {
    struct ProjectedWildcard(Option<String>);

    impl Visitor for ProjectedWildcard {
        type Break = ();

        fn pre_visit_query(&mut self, query: &Query) -> ControlFlow<()> {
            if set_projection_has_wildcard(&query.body) {
                let SetExpr::Select(select) = query.body.as_ref() else {
                    self.0 = Some("*".into());
                    return ControlFlow::Break(());
                };
                let item = select.projection.iter().find(|item| {
                    matches!(
                        item,
                        SelectItem::Wildcard(_) | SelectItem::QualifiedWildcard(..)
                    )
                });
                self.0 = Some(item.map_or_else(|| "*".into(), ToString::to_string));
                ControlFlow::Break(())
            } else {
                ControlFlow::Continue(())
            }
        }
    }

    let mut visitor = ProjectedWildcard(None);
    let _ = query.visit_erased(&mut visitor);
    visitor.0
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
