use super::{normalize, Occurrence, SchemaCatalog, SqlSelectFact};

pub(in super::super) fn contains_predicate(
    select: &SqlSelectFact,
    table: &str,
    required: &str,
    catalog: Option<&SchemaCatalog>,
) -> bool {
    let needle = normalize(required);
    if let Some(column) = needle.strip_suffix(" is null").filter(|name| {
        !name.is_empty() && name.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')
    }) {
        let mut matches = select
            .relations
            .iter()
            .enumerate()
            .filter(|(_, r)| r.table.eq_ignore_ascii_case(table))
            .peekable();
        if matches.peek().is_some() {
            return matches.all(|(index, relation)| {
                let occurrence = Occurrence::with_join(&select.relations, index, catalog);
                relation.null_columns.iter().any(|(name, proven)| {
                    occurrence.physical_name(name) == Some(column)
                        && (*proven
                            || catalog
                                .is_some_and(|catalog| owns_column(select, index, name, catalog)))
                })
            });
        }
    }
    normalize(&select.predicate_sql).contains(&needle)
}

fn owns_column(select: &SqlSelectFact, index: usize, name: &str, catalog: &SchemaCatalog) -> bool {
    select.relations.iter().enumerate().all(|(other, _)| {
        Occurrence::with_join(&select.relations, other, Some(catalog)).has_column(catalog, name)
            == Some(other == index)
    })
}
