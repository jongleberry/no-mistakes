use super::{BTreeMap, BTreeSet, RelationKey};
use crate::schema_state::{SchemaProvenance, SchemaRelation, SchemaState};
use sqlparser::ast::{Query, SelectItem, SetExpr, TableFactor};

mod distinct;
mod reads;
mod rows;

// PostgreSQL freezes a NATURAL join at creation and deparses it with USING.
// Limit the proof to one join between two bound, fully known inputs.
pub(super) fn natural_join_columns(
    query: &Query,
    state: &SchemaState,
    dependencies: &BTreeSet<RelationKey>,
) -> Option<BTreeSet<String>> {
    let SetExpr::Select(select) = query.body.as_ref() else {
        return None;
    };
    let [from] = select.from.as_slice() else {
        return None;
    };
    let [join] = from.joins.as_slice() else {
        return None;
    };
    if !matches!(
        crate::usage::join_constraint(&join.join_operator),
        Some(sqlparser::ast::JoinConstraint::Natural)
    ) || query.with.is_some()
        || dependencies.len() != 2
        || ![&from.relation, &join.relation].iter().all(|factor| {
            matches!(factor, TableFactor::Table { args: None, alias, .. }
                if alias.as_ref().is_none_or(|alias| alias.columns.is_empty()))
        })
    {
        return None;
    }
    let columns = |key: &RelationKey| {
        let relation = &state.relations[key];
        relation.coverage.columns.is_proven().then(|| {
            relation
                .columns
                .iter()
                .map(|col| col.name.clone())
                .collect::<BTreeSet<_>>()
        })
    };
    let left = columns(dependencies.first()?)?;
    let right = columns(dependencies.last()?)?;
    Some(left.intersection(&right).cloned().collect())
}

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
    let query = distinct::column_query(query, select, &relation.columns)?;
    let mut columns = reads::collect(&query)?;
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
    super::named::rename_relation(state, old, new);
    super::super::domains::rename_relation_base(state, old, new);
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

pub(in crate::schema_state::replay) fn column_dependents(
    state: &mut SchemaState,
    columns: &BTreeMap<RelationKey, BTreeSet<String>>,
    definite: bool,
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
                Some(used) if used.is_disjoint(removed) => (),
                Some(_) if definite => dropped.push(key.clone()),
                _ => unknown.push(key.clone()),
            }
        }
    }
    if !dropped.is_empty() {
        super::cascade_relation_dependents(state, &dropped, at, false);
    }
    super::dependents::invalidate_possible_removals(
        state,
        &unknown,
        true,
        "view may depend on a dropped column",
        at,
    );
}
