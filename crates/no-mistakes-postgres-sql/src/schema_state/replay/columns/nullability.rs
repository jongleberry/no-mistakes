use super::super::resolve;
use crate::schema_state::{
    SchemaCoverageCategory, SchemaProvenance, SchemaState, SqlQualifiedName,
};
use std::collections::{BTreeMap, BTreeSet};

type RelationKey = (String, String);

pub(in crate::schema_state::replay) fn set_not_null(
    state: &mut SchemaState,
    table: &SqlQualifiedName,
    column: &str,
    only: bool,
    not_null: bool,
    at: &SchemaProvenance,
) {
    let Some(root) = resolve::relation_key(state, table) else {
        return;
    };
    let relation = &state.relations[&root];
    if !not_null
        && !relation.coverage.constraints.is_proven()
        && relation.primary_key.as_ref().is_some_and(|key| {
            key.uncertain_name_base.is_some() && key.columns.iter().any(|name| name == column)
        })
    {
        let targets = if only {
            vec![root]
        } else {
            resolve::descendant_closure(state, root, true)
        };
        for key in targets {
            state
                .relations
                .get_mut(&key)
                .expect("existing relation")
                .coverage
                .mark_unknown(
                    SchemaCoverageCategory::Columns,
                    "DROP NOT NULL depends on an uncertain primary key drop",
                    at,
                );
        }
        return;
    }
    let only_children: Vec<_> = if only {
        state
            .relations
            .iter()
            .filter(|(_, relation)| {
                relation.partition_of.as_ref() == Some(&root)
                    || relation.inherited_from.contains(&root)
            })
            .map(|(key, _)| key.clone())
            .collect()
    } else {
        Vec::new()
    };
    let Some(target) = state
        .relations
        .get_mut(&root)
        .and_then(|rel| rel.columns.iter_mut().find(|col| col.name == column))
    else {
        return;
    };
    let drops_local_only_not_null = !not_null && target.not_null_no_inherit;
    let drops_inherited_not_null = !not_null && !target.nullable && !drops_local_only_not_null;
    if target.nullable && not_null {
        target.not_null_no_inherit = !only_children.is_empty();
    } else if !not_null {
        target.not_null_no_inherit = false;
        target.not_null_name = None;
    }
    target.local_not_null = not_null;
    target.nullable = !not_null;
    if only || drops_local_only_not_null {
        if drops_inherited_not_null {
            retain_local_not_null(state, &root, &only_children, column);
        }
        return;
    }
    let targets = resolve::descendant_closure(state, root, true);
    let affected: BTreeSet<_> = targets.iter().collect();
    let mut evidence = BTreeMap::new();
    let edits: Vec<_> = targets
        .iter()
        .map(|key| {
            (
                key,
                not_null || inherited_not_null(state, key, column, &affected, &mut evidence),
            )
        })
        .collect();
    for (key, not_null) in edits {
        if let Some(target) = state
            .relations
            .get_mut(key)
            .and_then(|rel| rel.columns.iter_mut().find(|col| col.name == column))
        {
            target.nullable = !not_null;
            if target.nullable {
                target.not_null_name = None;
            }
        }
    }
}

fn inherited_not_null<'a>(
    state: &'a SchemaState,
    key: &'a RelationKey,
    column: &str,
    affected: &BTreeSet<&RelationKey>,
    evidence: &mut BTreeMap<&'a RelationKey, bool>,
) -> bool {
    if let Some(not_null) = evidence.get(key) {
        return *not_null;
    }
    let Some(relation) = state.relations.get(key) else {
        return false;
    };
    let Some(column_info) = relation.columns.iter().find(|col| col.name == column) else {
        return false;
    };
    if !affected.contains(key) {
        return !column_info.nullable;
    }
    evidence.insert(key, false);
    let not_null = column_info.local_not_null
        || column_info.identity.is_some()
        || relation
            .primary_key
            .as_ref()
            .is_some_and(|pk| pk.columns.iter().any(|name| name == column))
        || relation
            .partition_of
            .iter()
            .chain(&relation.inherited_from)
            .any(|parent| {
                relation_column(state, parent, column)
                    .is_some_and(|source| !source.not_null_no_inherit)
                    && inherited_not_null(state, parent, column, affected, evidence)
            });
    evidence.insert(key, not_null);
    not_null
}

fn retain_local_not_null(
    state: &mut SchemaState,
    root: &RelationKey,
    children: &[RelationKey],
    column: &str,
) {
    for key in children {
        let relation = &state.relations[key];
        let has_other_parent = relation
            .partition_of
            .iter()
            .chain(&relation.inherited_from)
            .filter(|parent| *parent != root)
            .any(|parent| {
                relation_column(state, parent, column)
                    .is_some_and(|source| !source.nullable && !source.not_null_no_inherit)
            });
        if !has_other_parent {
            if let Some(target) = state
                .relations
                .get_mut(key)
                .and_then(|relation| relation.columns.iter_mut().find(|item| item.name == column))
                .filter(|target| !target.nullable)
            {
                target.local_not_null = true;
            }
        }
    }
}

fn relation_column<'a>(
    state: &'a SchemaState,
    key: &RelationKey,
    name: &str,
) -> Option<&'a crate::schema_state::SchemaColumn> {
    state
        .relations
        .get(key)?
        .columns
        .iter()
        .find(|column| column.name == name)
}
