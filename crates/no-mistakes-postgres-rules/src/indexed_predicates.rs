//! Judge mandatory predicates using the shared final catalog.
mod options;
use no_mistakes_postgres_engine::{CatalogTable, SchemaCatalog};
use no_mistakes_postgres_sql::{
    statement_facts::index_filter::{IndexFilter, Probe},
    SqlRelationPredicateFact,
};
use no_mistakes_rule_kernel::finding::RuleFinding;
pub use options::{compile_options, CompiledOptions, Options};

pub const RULE_ID: &str = "postgres-indexed-predicates";

pub fn unknown(file: &str, line: usize, reason: &str) -> RuleFinding {
    let message = format!("Cannot determine index coverage ({reason}). Use static predicates and provide the complete table and index definitions.");
    finding(file, line, "unanalyzable", message)
}

fn finding(file: &str, line: usize, target: &str, message: String) -> RuleFinding {
    RuleFinding {
        causes: vec![],
        uncovered_lines: vec![],
        rule: RULE_ID.into(),
        file: file.into(),
        line: line.max(1),
        message,
        import: None,
        target: Some(target.into()),
    }
}

pub fn evaluate(
    opts: &CompiledOptions,
    catalog: &SchemaCatalog,
    file: &str,
    relation: &SqlRelationPredicateFact,
) -> Option<RuleFinding> {
    let filter = relation.index_filter.as_ref()?;
    let name = &relation.table;
    let table = catalog.relation(name);
    if !opts.tables.iter().any(|selected| {
        selected == name
            || table.is_some_and(|t| {
                catalog
                    .relation(selected)
                    .is_some_and(|other| other.name == t.name)
            })
    }) {
        return None;
    }
    let gap = |reason| Some(unknown(file, relation.line, reason));
    let Some(table) = table else {
        return gap("unknown table");
    };
    if filter.indirect || !relation.column_aliases.is_empty() {
        return gap("dynamic predicate, unsupported expression or join-dependent lookup");
    }
    let mut uncertain = filter.uncertain;
    for probe in &filter.probes {
        match coverage(table, filter, probe) {
            Some(true) => return None,
            None => uncertain = true,
            Some(false) => {}
        }
    }
    if uncertain {
        return gap("dynamic predicate, unsupported expression or join-dependent lookup");
    }
    if filter.probes.is_empty() {
        return None;
    }
    if filter
        .columns
        .iter()
        .any(|c| !table.columns.iter().any(|col| col.name == *c))
    {
        return gap("unknown column");
    }
    if !catalog.shape_category_known(
        &table.name,
        no_mistakes_postgres_sql::SchemaCoverageCategory::Indexes,
    ) || table
        .indexes
        .iter()
        .any(|i| i.state_unobserved && !i.migration_lookup_proof)
    {
        return gap("incomplete index inventory");
    }
    let keys = filter
        .probes
        .iter()
        .map(|p| p.key.as_str())
        .collect::<Vec<_>>()
        .join(", ");
    let message = format!("No usable index on {name} leads with a required predicate ({keys}). Add a matching index or filter on an indexed key to avoid a full scan.");
    Some(finding(file, relation.line, name, message))
}

// A constraint alone proves a lookup only when its backing index is absent
// from the inventory. Otherwise evaluate that index like any alternative.
fn implicit_key(table: &CatalogTable, column: &str) -> bool {
    let leads = |cols: &[String]| cols.first().is_some_and(|c| c == column);
    if table.primary_key.as_deref().is_some_and(leads) && !table.indexes.iter().any(|i| i.primary) {
        return true;
    }
    table.unique_constraints.iter().any(|c| {
        leads(&c.columns)
            && !table.indexes.iter().any(|i| {
                i.name == c.name
                    || (i.constraint_backed
                        && i.unique
                        && i.keys
                            .iter()
                            .map(|k| k.column.as_ref())
                            .eq(c.columns.iter().map(Some)))
            })
    })
}

fn coverage(table: &CatalogTable, filter: &IndexFilter, probe: &Probe) -> Option<bool> {
    if probe
        .column
        .as_ref()
        .is_some_and(|col| implicit_key(table, col))
    {
        return Some(true);
    }
    let mut result = Some(false);
    for index in &table.indexes {
        if !(index.migration_lookup_proof || (index.valid && index.ready && index.live))
            || !(index.access_method == "btree" || (!probe.range && index.access_method == "hash"))
        {
            continue;
        }
        let Some(key) = index.keys.first() else {
            continue;
        };
        let matches = match &probe.column {
            Some(column) => key.column.as_ref() == Some(column),
            None => equivalent(&key.expression, &probe.key),
        };
        if !matches {
            continue;
        }
        if index.predicate.is_some() {
            let Some(terms) = &index.predicate_terms else {
                result = None;
                continue;
            };
            if !terms
                .iter()
                .all(|term| filter.conditions.iter().any(|c| equivalent(term, c)))
            {
                continue;
            }
        }
        if probe.range && !key.lookup_ordering {
            result = None;
            continue;
        }
        return Some(true);
    }
    result
}

fn equivalent(a: &str, b: &str) -> bool {
    use no_mistakes_postgres_sql::expression_index::tokens;
    a == b || tokens(a).is_some_and(|left| tokens(b).as_ref() == Some(&left))
}
