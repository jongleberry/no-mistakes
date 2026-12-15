use super::{BTreeSet, RelationKey};
use crate::schema_state::{SchemaProvenance, SchemaRelation, SchemaRelationKind, SchemaState};
use sqlparser::ast::{Query, SelectItem, SetExpr, TableFactor};

mod dependents;
pub(in crate::schema_state::replay) use dependents::column_dependents;
pub(in crate::schema_state::replay::auxiliary) use dependents::column_dependents_in;
mod distinct;
mod natural;
mod reads;
mod rows;

pub(super) use natural::natural_join_columns;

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
        || !source.joins.is_empty()
        || alias
            .as_ref()
            .is_some_and(|alias| !alias.columns.is_empty())
    {
        return None;
    }
    let query = distinct::column_query(query, select, &relation.columns)?;
    let mut columns = reads::collect(query.as_ref())?;
    if select.projection.iter().any(|item| {
        matches!(
            item,
            SelectItem::Wildcard(_) | SelectItem::QualifiedWildcard(..)
        )
    }) {
        columns.extend(relation.columns.iter().map(|col| col.name.clone()));
    }
    Some(columns)
}

pub(in crate::schema_state::replay) fn rename_relation_dependency(
    state: &mut SchemaState,
    old: &RelationKey,
    new: &RelationKey,
    at: &SchemaProvenance,
) {
    state.move_competing_indexes(old, new);
    super::named::rename_relation(state, old, new);
    super::super::domains::rename_relation_base(state, old, new);
    super::super::relations::invalidate_policy_relation_references(state, [old], at);
    let moved = (old.0 != new.0)
        .then_some(new)
        .and_then(|key| state.relations.get(key)?.view.as_ref()?.creation_step);
    for rel in state.relations.values_mut() {
        for col in &mut rel.columns {
            if col.row_type.as_ref() == Some(old) {
                col.row_type = Some(new.clone());
            }
        }
        if let Some(view) = &mut rel.view {
            if matches!((moved, rel.provenance.replay_step), (Some(start), Some(end)) if start <= end)
            {
                view.move_candidate(old, &new.0);
            }
            if view.dependencies.remove(old) {
                view.dependencies.insert(new.clone());
                view.definition_stale = true;
            }
            if view.regclass_dependencies.remove(old) {
                view.regclass_dependencies.insert(new.clone());
                view.definition_stale = true;
            }
            if view.row_type_dependencies.remove(old) {
                view.row_type_dependencies.insert(new.clone());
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

pub(super) fn view_kind(materialized: bool) -> SchemaRelationKind {
    match materialized {
        true => SchemaRelationKind::MaterializedView,
        false => SchemaRelationKind::View,
    }
}

// A bare qualifier binds to a column first. Freeze that decision before
// later DDL can add or drop a shadowing column on either input.
pub(super) fn row_names(
    state: &SchemaState,
    query: &Query,
    dependencies: &BTreeSet<RelationKey>,
    complete: bool,
) -> BTreeSet<String> {
    use crate::idents::ident_key;
    let SetExpr::Select(select) = query.body.as_ref() else {
        return BTreeSet::new();
    };
    if !complete
        || dependencies
            .iter()
            .any(|key| !state.relations[key].coverage.columns.is_proven())
    {
        return BTreeSet::new();
    }
    select
        .from
        .iter()
        .flat_map(|from| {
            std::iter::once(&from.relation).chain(from.joins.iter().map(|join| &join.relation))
        })
        .filter_map(|factor| {
            let TableFactor::Table { alias, name, .. } = factor else {
                return None;
            };
            Some(ident_key(match alias {
                Some(alias) => &alias.name,
                None => name.0.last()?.as_ident()?,
            }))
        })
        .filter(|name| {
            dependencies.iter().all(|key| {
                state.relations[key]
                    .columns
                    .iter()
                    .all(|col| &col.name != name)
            })
        })
        .collect()
}
