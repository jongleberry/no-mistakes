use super::super::PartitionExemption;
use no_mistakes_postgres_engine::{SchemaCatalog, SqlRelationPredicateFact, SqlSelectFact};
use std::collections::BTreeSet;

mod aliases;
mod join_aliases;
mod pending;
pub(super) use aliases::unqualified_candidate;
use aliases::{known_columns, Occurrence};
use pending::{resolve_pending_comparisons, resolve_unqualified};

pub(in super::super) struct EffectiveColumns {
    pub(in super::super) present: BTreeSet<String>,
    pub(in super::super) uncertain: BTreeSet<String>,
    pub(in super::super) unresolved_alias: bool,
}

pub(in super::super) fn effective_columns(
    relations: &[SqlRelationPredicateFact],
    index: usize,
    catalog: Option<&SchemaCatalog>,
) -> EffectiveColumns {
    let relation = &relations[index];
    let target = Occurrence::with_join(relations, index, catalog);
    let mut uncertain = aliases::uncertain_physical_names(&target);
    let unresolved_alias =
        aliases::record_unresolved_aliases(relation, catalog, &target, &mut uncertain);
    let mut columns = EffectiveColumns {
        present: relation
            .constrained_columns
            .iter()
            .filter_map(|column| target.physical_name(column).map(str::to_owned))
            .collect(),
        uncertain,
        unresolved_alias,
    };
    let Some(catalog) = catalog else {
        pending::record_absent_catalog(
            &target,
            &relation.pending_comparisons,
            &mut columns.uncertain,
        );
        pending::apply_inner_scope(relations, index, None, &mut columns);
        return columns;
    };
    if !relation.unqualified_columns.is_empty()
        || !relation.pending_comparisons.is_empty()
        || !relation.join_scoped_columns.is_empty()
    {
        let peers: Vec<_> = relations
            .iter()
            .enumerate()
            .filter(|(other, _)| *other != index)
            .map(|(other, _)| Occurrence::with_join(relations, other, Some(catalog)))
            .collect();
        for column in &relation.unqualified_columns {
            resolve_unqualified(
                &target,
                &peers,
                catalog,
                column,
                false,
                &mut columns.present,
                &mut columns.uncertain,
            );
        }
        resolve_pending_comparisons(
            relations,
            index,
            &target,
            &peers,
            catalog,
            &mut columns.present,
            &mut columns.uncertain,
        );
    }
    pending::apply_inner_scope(relations, index, Some(catalog), &mut columns);
    columns
}

pub(super) fn known_relation(catalog: &SchemaCatalog, relation: &str) -> bool {
    catalog.relation(relation).is_some()
        || catalog.view_relation(relation).is_some()
        || catalog.builtin_relation(relation).is_some()
}

pub(super) fn table_matches(left: &str, right: &str) -> bool {
    let right = right.trim().trim_matches('"');
    left.eq_ignore_ascii_case(right)
        || left
            .rsplit('.')
            .next()
            .is_some_and(|tail| tail.eq_ignore_ascii_case(right))
        || right
            .rsplit('.')
            .next()
            .is_some_and(|tail| left.eq_ignore_ascii_case(tail))
}

pub(super) fn exempt(table: &str, exemptions: &[PartitionExemption]) -> bool {
    exemptions
        .iter()
        .any(|entry| table_matches(table, &entry.table))
}

#[derive(PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum Proof {
    Missing,
    NeedsCatalog,
    Present,
}

impl Proof {
    fn known(present: bool) -> Self {
        if present {
            Self::Present
        } else {
            Self::Missing
        }
    }
}

mod required;
pub(super) use required::{predicate_proof, textual_require, Read};

pub(super) fn import_for(relation: &SqlRelationPredicateFact, column: &str) -> String {
    match &relation.alias {
        Some(alias) => format!("{alias}.{column}"),
        None => format!("{}.{column}", relation.table),
    }
}

pub(super) fn unknown_peer(
    relations: &[SqlRelationPredicateFact],
    index: usize,
    catalog: &SchemaCatalog,
) -> bool {
    relations
        .iter()
        .enumerate()
        .any(|(other, peer)| other != index && !known_columns(catalog, peer))
}
