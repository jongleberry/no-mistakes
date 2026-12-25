//! `UPDATE` and `DELETE` statements that are right without the predicate.

use super::{contains_predicate, Read};
use crate::required_predicates::scan::columns::{table_matches, Occurrence};
use no_mistakes_postgres_engine::{SchemaCatalog, SqlRelationPredicateFact};

/// The column of `col IS NULL` or `col IS NOT NULL`, and whether it is the former.
pub(super) fn null_fragment(needle: &str) -> Option<(&str, bool)> {
    let (column, is_null) = match needle.strip_suffix(" is not null") {
        Some(column) => (column, false),
        None => (needle.strip_suffix(" is null")?, true),
    };
    let simple = !column.is_empty()
        && column
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'_');
    simple.then_some((column, is_null))
}

/// Whether the write holding `relations[index]` puts its own condition on
/// `column`, or takes its rows from a `WITH` item that has `required`.
pub(super) fn exempt(
    relations: &[SqlRelationPredicateFact],
    index: usize,
    required: &str,
    column: &str,
    catalog: Option<&SchemaCatalog>,
) -> bool {
    let relation = &relations[index];
    let Some(write) = relation.write.as_deref() else {
        return false;
    };
    let occurrence = Occurrence::new(relation, catalog);
    write.conditioned_columns.iter().any(|(name, qualified)| {
        occurrence.physical_name(name) == Some(column)
            && (*qualified
                || catalog.is_none_or(|catalog| may_own(relations, index, name, catalog)))
    }) || write.claims.iter().any(|claim| {
        let read = Read {
            relations: &claim.relations,
            predicate_sql: &claim.predicate_sql,
        };
        table_matches(&claim.table, &relation.table)
            && contains_predicate(&read, &claim.table, required, catalog)
    })
}

/// Whether a bare `name` can be a column of `relations[index]`: only the schema
/// catalog can show that it is not.
fn may_own(
    relations: &[SqlRelationPredicateFact],
    index: usize,
    name: &str,
    catalog: &SchemaCatalog,
) -> bool {
    let has = |relation| Occurrence::new(relation, Some(catalog)).has_column(catalog, name);
    match has(&relations[index]) {
        Some(known) => known,
        // PostgreSQL rejects an ambiguous name, so a peer that has it owns it.
        None => relations
            .iter()
            .enumerate()
            .all(|(other, peer)| other == index || has(peer) != Some(true)),
    }
}
