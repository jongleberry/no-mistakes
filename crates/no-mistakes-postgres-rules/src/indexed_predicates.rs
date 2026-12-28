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
    if filter.uncertain || !relation.column_aliases.is_empty() {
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
    if filter
        .probes
        .iter()
        .any(|probe| covered(table, filter, probe))
    {
        return None;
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

fn covered(table: &CatalogTable, filter: &IndexFilter, probe: &Probe) -> bool {
    if let Some(column) = &probe.column {
        if table
            .primary_key
            .iter()
            .chain(table.unique_constraints.iter().map(|c| &c.columns))
            .any(|cols| cols.first() == Some(column))
        {
            return true;
        }
    }
    table.indexes.iter().any(|index| {
        if !(index.migration_lookup_proof || (index.valid && index.ready && index.live))
            || !(index.access_method == "btree" || (!probe.range && index.access_method == "hash"))
        {
            return false;
        }
        let Some(key) = index.keys.first() else {
            return false;
        };
        let matches = match &probe.column {
            Some(column) => key.column.as_ref() == Some(column),
            None => equivalent(&key.expression, &probe.key),
        };
        matches
            && index
                .predicate
                .as_ref()
                .is_none_or(|p| filter.conditions.iter().any(|c| equivalent(p, c)))
    })
}

fn equivalent(a: &str, b: &str) -> bool {
    use no_mistakes_postgres_sql::expression_index::tokens;
    a == b || tokens(a).is_some_and(|left| tokens(b).as_ref() == Some(&left))
}
