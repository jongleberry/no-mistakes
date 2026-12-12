use super::super::binding::view_search_path;
use crate::idents::ident_key;
use crate::schema_state::replay::possible_tables::may_have_untracked_binding;
use crate::schema_state::{
    SchemaRelationKind, SchemaState, SchemaView, SqlSchemaCreateView, ViewQueryEvidence,
};
use crate::usage::SqlCatalogUsage;
use sqlparser::ast::{
    Expr, Query, Select, SelectItem, SelectItemQualifiedWildcardKind, SetExpr, TableFactor,
};
use std::collections::BTreeSet;

pub(in crate::schema_state::replay::auxiliary::views) fn recovery_layout(
    state: &SchemaState,
    create: &SqlSchemaCreateView,
    known_path: bool,
) -> Option<(String, String, Vec<String>)> {
    let select = simple_select(&create.query)?;
    let [source] = select.from.as_slice() else {
        return None;
    };
    let qualifier = match select.projection.as_slice() {
        [SelectItem::Wildcard(options)]
            if source.joins.is_empty() && options == &Default::default() =>
        {
            None
        }
        [SelectItem::QualifiedWildcard(
            SelectItemQualifiedWildcardKind::ObjectName(name),
            options,
        )] if options == &Default::default() => Some(ident_key(name.0.last()?.as_ident()?)),
        _ => return None,
    };
    let (schema, name) = table(select, qualifier.as_deref())?;
    if source.joins.is_empty() && (schema.is_some() || !name.starts_with("pg_")) {
        return None;
    }
    let owner = match schema {
        Some(schema) => schema,
        None if known_path => {
            // A saved inventory can disprove a built-in namesake, but it cannot
            // establish which application tables existed at creation.
            let mut owner = None;
            for schema in view_search_path(state) {
                let key = (schema.clone(), name.clone());
                if may_have_untracked_binding(state, &schema, &name)
                    || state.possible_tables.contains_key(&key)
                {
                    return None;
                }
                if state.relations.contains_key(&key) {
                    owner = Some(schema);
                    break;
                }
            }
            owner?
        }
        None => return None,
    };
    let relation = state.relations.get(&(owner.clone(), name.clone()))?;
    if relation.may_be_absent()
        || !relation.coverage.columns.is_proven()
        || !matches!(
            relation.kind,
            SchemaRelationKind::Table | SchemaRelationKind::PartitionedTable
        )
    {
        return None;
    }
    let columns = relation
        .columns
        .iter()
        .map(|column| column.name.clone())
        .collect();
    Some((owner, name, columns))
}

fn simple_select(query: &Query) -> Option<&Select> {
    let SetExpr::Select(select) = query.body.as_ref() else {
        return None;
    };
    query.with.is_none().then_some(select)
}

fn table(select: &Select, qualifier: Option<&str>) -> Option<(Option<String>, String)> {
    let [source] = select.from.as_slice() else {
        return None;
    };
    let mut matched = None;
    for factor in
        std::iter::once(&source.relation).chain(source.joins.iter().map(|join| &join.relation))
    {
        let TableFactor::Table {
            name,
            alias,
            args: None,
            ..
        } = factor
        else {
            return None;
        };
        let (schema, name) = match name.0.as_slice() {
            [name] => (None, ident_key(name.as_ident()?)),
            [schema, name] => (
                Some(ident_key(schema.as_ident()?)),
                ident_key(name.as_ident()?),
            ),
            _ => return None,
        };
        let visible = alias
            .as_ref()
            .map_or_else(|| name.clone(), |alias| ident_key(&alias.name));
        if qualifier.is_some_and(|q| q != visible) {
            continue;
        }
        if matched.is_some()
            || alias
                .as_ref()
                .is_some_and(|alias| !alias.columns.is_empty())
        {
            return None;
        }
        matched = Some((schema, name));
    }
    matched
}

impl SchemaView {
    /// Compare the ordered expansion only after catalog namespace reconciliation.
    pub fn reconcile_projection(
        &self,
        authored: &mut ViewQueryEvidence,
        observed: &Query,
        relations: &BTreeSet<(String, String)>,
    ) -> Option<()> {
        let Some((owner, name, columns)) = &self.wildcard_layout else {
            return Some(());
        };
        let select = simple_select(observed)?;
        // A set of relation identities cannot tell which namesake a bare
        // wildcard selected when the join includes both schemas.
        if !relations.contains(&(owner.clone(), name.clone()))
            || relations
                .iter()
                .any(|(schema, table)| table == name && schema != owner)
            || select.projection.len() != columns.len()
        {
            return None;
        }
        for (item, column) in select.projection.iter().zip(columns) {
            let expr = match item {
                SelectItem::UnnamedExpr(expr) | SelectItem::ExprWithAlias { expr, .. } => expr,
                _ => return None,
            };
            let (qualifier, ident) = match expr {
                Expr::Identifier(ident) => (None, ident),
                Expr::CompoundIdentifier(parts) if parts.len() == 2 => {
                    (Some(ident_key(&parts[0])), &parts[1])
                }
                _ => return None,
            };
            let (schema, table) = table(select, qualifier.as_deref())?;
            if table != *name
                || schema.as_ref().is_some_and(|s| s != owner)
                || ident_key(ident) != *column
            {
                return None;
            }
        }
        let SetExpr::Select(original) = authored.query.body.as_mut() else {
            return None;
        };
        // Rebuild from the migration layout. An alias supplied by a stale
        // export could otherwise hide an input read in the authored ORDER BY.
        // Keep the wildcard qualifier so a column named like another join
        // alias cannot be mistaken for a reference to that entire row.
        let qualifier = match original.projection.as_slice() {
            [SelectItem::QualifiedWildcard(SelectItemQualifiedWildcardKind::ObjectName(name), _)] => {
                Some(name.0.last()?.as_ident()?)
            }
            _ => None,
        };
        original.projection = columns
            .iter()
            .map(|name| {
                let column = crate::idents::pg_ident(name);
                SelectItem::UnnamedExpr(match qualifier {
                    Some(table) => Expr::CompoundIdentifier(vec![table.clone(), column]),
                    None => Expr::Identifier(column),
                })
            })
            .collect();
        authored.usage = SqlCatalogUsage::collect_query(&authored.query);
        Some(())
    }
}
