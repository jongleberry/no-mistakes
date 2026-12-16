use super::{normalize, Occurrence, SchemaCatalog, SqlSelectFact};
use no_mistakes_postgres_sql::SqlNullColumn;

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
                relation.null_columns.iter().any(|(test, proven)| {
                    let occurrence = occurrence(select, index, test, catalog);
                    occurrence.physical_name(&test.name) == Some(column)
                        && (*proven
                            || catalog
                                .is_some_and(|catalog| owns_column(select, index, test, catalog)))
                })
            });
        }
    }
    normalize(&select.predicate_sql).contains(&needle)
}

fn occurrence<'a>(
    select: &'a SqlSelectFact,
    index: usize,
    test: &SqlNullColumn,
    catalog: Option<&SchemaCatalog>,
) -> Occurrence<'a> {
    if test.before_join_alias {
        Occurrence::new(&select.relations[index], catalog)
    } else {
        Occurrence::with_null_join(&select.relations, index, catalog)
    }
}

fn owns_column(
    select: &SqlSelectFact,
    index: usize,
    test: &SqlNullColumn,
    catalog: &SchemaCatalog,
) -> bool {
    if let Some(qualified) = &test.qualified_relation {
        // A schemaless bare key is a lookup fallback, not evidence of identity.
        if catalog.table(qualified).is_none() && catalog.declared_schema().is_none() {
            return false;
        }
        return catalog
            .relation(&select.relations[index].table)
            .zip(catalog.relation(qualified))
            .is_some_and(|(source, referenced)| source.name == referenced.name);
    }
    select.relations.iter().enumerate().all(|(other, _)| {
        if other != index
            && test
                .join_peers
                .as_ref()
                .is_some_and(|peers| !peers.contains(&other))
        {
            return true;
        }
        occurrence(select, other, test, Some(catalog)).has_column(catalog, &test.name)
            == Some(other == index)
    })
}
