use super::{resolve, BTreeMap, BTreeSet, RelationKey};
use crate::erased_visit::VisitErased;
use crate::idents::ident_key;
use crate::schema_state::{
    SchemaCoverageCategory as Cat, SchemaProvenance, SchemaRelation, SchemaState, SqlQualifiedName,
};
use sqlparser::ast::{Expr, Query, SelectItem, SetExpr, TableFactor, Visitor};
use std::ops::ControlFlow;

pub(super) fn direct_columns(query: &Query, relation: &SchemaRelation) -> Option<BTreeSet<String>> {
    let SetExpr::Select(select) = query.body.as_ref() else {
        return None;
    };
    let [source] = select.from.as_slice() else {
        return None;
    };
    let TableFactor::Table {
        args: None, alias, ..
    } = &source.relation
    else {
        return None;
    };
    if !relation.coverage.columns.is_proven()
        || query.with.is_some()
        || query.order_by.is_some()
        || !source.joins.is_empty()
        || alias
            .as_ref()
            .is_some_and(|alias| !alias.columns.is_empty())
    {
        return None;
    }
    let mut visitor = Columns {
        visited_query: false,
        columns: BTreeSet::new(),
    };
    if query.visit_erased(&mut visitor).is_break() {
        return None;
    }
    if select.projection.iter().any(|item| {
        matches!(
            item,
            SelectItem::Wildcard(_) | SelectItem::QualifiedWildcard(..)
        )
    }) {
        visitor
            .columns
            .extend(relation.columns.iter().map(|col| col.name.clone()));
    }
    Some(visitor.columns)
}

struct Columns {
    visited_query: bool,
    columns: BTreeSet<String>,
}

impl Visitor for Columns {
    type Break = ();

    fn pre_visit_query(&mut self, _: &Query) -> ControlFlow<()> {
        if std::mem::replace(&mut self.visited_query, true) {
            ControlFlow::Break(())
        } else {
            ControlFlow::Continue(())
        }
    }

    fn pre_visit_expr(&mut self, expression: &Expr) -> ControlFlow<()> {
        let ident = match expression {
            Expr::Identifier(ident) => Some(ident),
            Expr::CompoundIdentifier(parts) => parts.last(),
            _ => None,
        };
        if let Some(ident) = ident {
            self.columns.insert(ident_key(ident));
        }
        ControlFlow::Continue(())
    }
}

pub(in crate::schema_state::replay) fn rename_relation_dependency(
    state: &mut SchemaState,
    old: &RelationKey,
    new: &RelationKey,
    at: &SchemaProvenance,
) {
    super::named::rename_relation(state, old, new);
    super::super::relations::invalidate_policy_relation_references(state, [old], at);
    for rel in state.relations.values_mut() {
        if let Some(view) = &mut rel.view {
            if view.dependencies.remove(old) {
                view.dependencies.insert(new.clone());
                view.definition_stale = true;
            }
            if view.regclass_dependencies.remove(old) {
                view.regclass_dependencies.insert(new.clone());
                view.definition_stale = true;
            }
        }
        for trigger in rel.triggers.values_mut() {
            let changes_reference = trigger.referenced_table.as_ref() == Some(old);
            if changes_reference {
                trigger.referenced_table = Some(new.clone());
                trigger.ast.referenced_table_name =
                    Some(super::super::relations::object_name(&new.0, &new.1));
            }
            if trigger.inherited_from.as_ref() == Some(old) {
                trigger.inherited_from = Some(new.clone());
            }
            let changes_target = (&rel.schema, &rel.name) == (&new.0, &new.1);
            if changes_target {
                trigger.ast.table_name = super::super::relations::object_name(&new.0, &new.1);
            }
            if changes_reference || changes_target {
                trigger.definition = trigger.ast.to_string();
            }
        }
    }
}

pub(in crate::schema_state::replay) fn rename_column_dependency(
    state: &mut SchemaState,
    targets: &[RelationKey],
    old: &str,
    new: &str,
    at: &SchemaProvenance,
) {
    super::super::relations::invalidate_policy_relation_references(state, targets, at);
    for view in state
        .relations
        .values_mut()
        .filter_map(|rel| rel.view.as_mut())
    {
        if !view.dependencies.iter().any(|key| targets.contains(key)) {
            continue;
        }
        let depends_on_column = match &mut view.direct_columns {
            Some(columns) if columns.contains(old) => {
                columns.remove(old);
                columns.insert(new.to_string());
                true
            }
            Some(_) => false,
            None => true,
        };
        if depends_on_column {
            view.definition_stale = true;
        }
    }
}

pub(in crate::schema_state::replay) fn column_dependents(
    state: &mut SchemaState,
    columns: &BTreeMap<RelationKey, BTreeSet<String>>,
    at: &SchemaProvenance,
) {
    let mut dropped = Vec::new();
    let mut unknown = Vec::new();
    for (key, view) in state
        .relations
        .iter()
        .filter_map(|(key, rel)| rel.view.as_ref().map(|view| (key, view)))
    {
        for removed in view.dependencies.iter().filter_map(|key| columns.get(key)) {
            match &view.direct_columns {
                Some(used) if !used.is_disjoint(removed) => dropped.push(key.clone()),
                Some(_) => (),
                None => unknown.push(key.clone()),
            }
        }
    }
    if !dropped.is_empty() {
        super::cascade_relation_dependents(state, &dropped, at);
    }
    unknown.sort_unstable();
    unknown.dedup();
    for (schema, name) in unknown {
        let target = SqlQualifiedName {
            schema: Some(schema),
            name,
        };
        if let Some(view) = resolve::existing_mut(state, &target).and_then(|rel| rel.view.as_mut())
        {
            view.dependencies_complete = false;
            resolve::apply_opaque(
                state,
                Some(&target),
                &[Cat::Columns, Cat::Indexes, Cat::Triggers],
                "view may depend on a dropped column",
                at,
            );
        }
    }
}
