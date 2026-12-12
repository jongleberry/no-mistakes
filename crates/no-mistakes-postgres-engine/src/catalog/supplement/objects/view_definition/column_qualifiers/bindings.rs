use no_mistakes_postgres_sql::idents::ident_key;
use sqlparser::ast::{Select, TableFactor};

// Sources are purely syntactic: stripping a qualifier is only attempted in
// non-correlated single-source queries, where removal cannot change name
// resolution no matter what the source's columns are. Anything non-trivial
// (joins, derived tables, table functions) counts as unknown and blocks stripping.
pub(super) fn collect(select: &Select) -> (Vec<String>, usize) {
    let mut bindings = Vec::new();
    let mut unknown = 0;
    for table in &select.from {
        factor(&table.relation, &mut bindings, &mut unknown);
        for join in &table.joins {
            factor(&join.relation, &mut bindings, &mut unknown);
        }
    }
    (bindings, unknown)
}

fn factor(factor: &TableFactor, bindings: &mut Vec<String>, unknown: &mut usize) {
    let TableFactor::Table {
        name,
        alias,
        args: None,
        ..
    } = factor
    else {
        *unknown += 1;
        return;
    };
    let binding = alias
        .as_ref()
        .map(|alias| ident_key(&alias.name))
        .or_else(|| {
            name.0
                .last()
                .and_then(|part| part.as_ident())
                .map(ident_key)
        });
    match binding {
        Some(binding) => bindings.push(binding),
        None => *unknown += 1,
    }
}
