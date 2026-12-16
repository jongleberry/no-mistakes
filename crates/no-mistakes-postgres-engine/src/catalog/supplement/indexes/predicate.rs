use crate::catalog::expressions::normalize_predicate_expression;
use no_mistakes_postgres_sql::{SchemaIndex, SchemaRelation};
pub(super) fn compare<'a>(
    index: &SchemaIndex,
    supplied: &Option<String>,
    column_type: &impl Fn(&str) -> Option<(&'a str, bool)>,
    table: Option<(&SchemaRelation, &crate::catalog::snapshot::SnapshotTable)>,
) -> Option<bool> {
    let normalize = |predicate| {
        normalize_predicate_expression(predicate, column_type, &index.catalog_numeric_aliases)
    };
    if index.predicate.as_deref().map(normalize) == supplied.as_deref().map(normalize) {
        return Some(false);
    }
    let (relation, candidate) = table?;
    index
        .predicate
        .as_deref()
        .zip(supplied.as_deref())
        .is_some_and(|(a, b)| {
            super::super::constraints::varchar_matches(a, b, &index.provenance, relation, candidate)
        })
        .then_some(true)
}
