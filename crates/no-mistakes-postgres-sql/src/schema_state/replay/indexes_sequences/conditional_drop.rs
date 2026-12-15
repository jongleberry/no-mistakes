use super::super::{alter, resolve};
use super::feasible_index_owners;
use crate::schema_state::{
    SchemaCoverageCategory as Cat, SchemaIndex, SchemaProvenance, SchemaRelationKind, SchemaState,
    SqlQualifiedName,
};
use std::collections::{BTreeMap, BTreeSet};

#[cfg(test)]
mod tests;

type RelationKey = (String, String);
type IndexTarget<'a> = (RelationKey, &'a SchemaIndex);
const REASON: &str = "conditional DROP INDEX may execute";

pub(in crate::schema_state::replay) fn conditional_drop_index(
    state: &mut SchemaState,
    name: &SqlQualifiedName,
    cascade: bool,
    at: &SchemaProvenance,
) {
    if apply_resolved_drop(state, name, cascade, at).is_none() {
        resolve::poison_all_defined(state, &Cat::ALL, REASON, at);
    }
}

fn apply_resolved_drop(
    state: &mut SchemaState,
    name: &SqlQualifiedName,
    cascade: bool,
    at: &SchemaProvenance,
) -> Option<()> {
    let (owners, unambiguous) = feasible_index_owners(state, name);
    let owner = owners.into_iter().next().filter(|_| unambiguous)?;
    let relation = &state.relations[&owner];
    let index = &relation.indexes[&name.name];
    if index.partition_of.is_some() {
        // PostgreSQL rejects a direct drop of an attached index.
        return (known_attachments(relation) && relation.coverage.partitions.is_proven())
            .then_some(());
    }
    if !cascade && relation.kind == SchemaRelationKind::Table {
        resolve::mark_resolved_gap(state, owner, &[Cat::Indexes], REASON, at);
        return Some(());
    }
    mark_tree(state, owner, &name.name, cascade, at, Default::default())
}

pub(super) fn mark_tree(
    state: &mut SchemaState,
    owner: RelationKey,
    name: &str,
    cascade: bool,
    at: &SchemaProvenance,
    competitors: super::drop::Competitors,
) -> Option<()> {
    let index = &state.relations[&owner].indexes[name];
    let indexes = attached_indexes(state, owner, index)?;
    let constraints: BTreeSet<_> = indexes
        .iter()
        .filter(|(_, index)| index.constraint_backed)
        .map(|(key, _)| key.clone())
        .collect();
    let referrers = if cascade {
        referencing_constraints(state, &indexes, competitors)?
    } else {
        Vec::new()
    };
    let targets: Vec<_> = indexes
        .into_iter()
        .map(|(key, index)| (key, index.name.clone()))
        .collect();
    for (key, name) in targets {
        resolve::mark_index_removal_gap(state, key, &name, REASON, at);
    }
    for key in referrers {
        if !constraints.contains(&key) {
            resolve::mark_non_primary_constraint_gap(state, key, REASON, at);
        }
    }
    for key in constraints {
        resolve::mark_resolved_gap(state, key, &[Cat::Constraints], REASON, at);
    }
    Some(())
}

fn attached_indexes<'a>(
    state: &'a SchemaState,
    owner: RelationKey,
    index: &'a SchemaIndex,
) -> Option<Vec<IndexTarget<'a>>> {
    let root = &state.relations[&owner];
    let partitioned = root.kind == SchemaRelationKind::PartitionedTable;
    if !known_attachments(root) || (partitioned && !root.coverage.partitions.is_proven()) {
        return None;
    }
    let mut indexes = vec![(owner.clone(), index)];
    if !partitioned {
        return Some(indexes);
    }
    let descendants = resolve::drop_descendant_closure(state, vec![owner.clone()], false);
    if !descendants.uncertain.is_empty() {
        return None;
    }
    let mut links = BTreeSet::from([(owner.0, owner.1, index.name.clone())]);
    for key in descendants.dropped.into_iter().skip(1) {
        let relation = &state.relations[&key];
        if !known_attachments(relation) {
            return None;
        }
        for index in relation.indexes.values() {
            if index
                .partition_of
                .as_ref()
                .is_some_and(|parent| links.contains(parent))
            {
                if !index.proven {
                    return None;
                }
                links.insert((key.0.clone(), key.1.clone(), index.name.clone()));
                indexes.push((key.clone(), index));
            }
        }
    }
    Some(indexes)
}

fn known_attachments(relation: &crate::schema_state::SchemaRelation) -> bool {
    relation.coverage.indexes.is_proven() || relation.coverage.index_removals_only()
}

pub(super) fn referencing_constraints(
    state: &SchemaState,
    indexes: &[IndexTarget<'_>],
    competitors: super::drop::Competitors,
) -> Option<Vec<RelationKey>> {
    let mut referenced = BTreeMap::<_, Vec<_>>::new();
    for (owner, columns) in &competitors.keys {
        if !columns.is_empty() {
            referenced.insert(owner.clone(), columns.clone());
        }
    }
    for (owner, index) in indexes {
        if let Some(columns) = alter::referenced_key_columns(index) {
            referenced.entry(owner.clone()).or_default().push(columns);
        }
    }
    if referenced.is_empty() && competitors.unknown.is_empty() {
        return Some(Vec::new());
    }
    let mut affected = Vec::new();
    for (key, relation) in &state.relations {
        if !relation.coverage.constraints.is_proven() {
            if competitors.keys.is_empty() {
                return None;
            }
            if !relation.coverage.non_primary_constraints_proven() {
                continue;
            }
        }
        if relation.foreign_keys.values().any(|fk| {
            if fk.implicit_primary && !competitors.keys.is_empty() {
                return false;
            }
            let owner = (fk.referenced_schema.clone(), fk.referenced_table.clone());
            competitors.unknown.contains(&owner)
                || referenced.get(&owner).is_some_and(|keys| {
                    keys.iter().any(|columns| {
                        columns.len() == fk.referenced_columns.len()
                            && columns
                                .iter()
                                .all(|column| fk.referenced_columns.contains(column))
                    })
                })
        }) {
            affected.push(key.clone());
        }
    }
    Some(affected)
}
