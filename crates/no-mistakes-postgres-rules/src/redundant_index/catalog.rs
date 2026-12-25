use super::findings::{finding, stale_allowlist};
use super::{Options, RULE_ID};
use no_mistakes_postgres_engine::{CatalogCoverage, RelationKind, SchemaCatalog};
use no_mistakes_postgres_sql::idents::relation_suffix_key;
use no_mistakes_rule_kernel::finding::RuleFinding;
use std::collections::BTreeSet;

mod indexes;
mod partial;
pub use indexes::usable as usable_index;

pub struct Diagnostic {
    target: String,
    allow_target: Option<String>,
    raw_target: Option<String>,
    line: usize,
    file: Option<String>,
    message: String,
}

pub fn scan(catalog: &SchemaCatalog, prepared: bool) -> anyhow::Result<Vec<Diagnostic>> {
    anyhow::ensure!(
        catalog.coverage() == CatalogCoverage::Complete
            || (prepared && catalog.coverage() == CatalogCoverage::Partial),
        "{RULE_ID}: schemaCatalogPath requires a complete catalog; regenerate it with `no-mistakes postgres catalog --coverage complete`"
    );
    let mut diagnostics = Vec::new();
    for table in catalog.tables() {
        let line = catalog.table_line(&table.name);
        if table.relation_kind == RelationKind::PartitionedTable
            && catalog.migration_table_location(&table.name).is_none()
        {
            if let Some(message) = partition_coverage(
                table.omitted_partition_leaves,
                catalog.has_descendants(&table.name),
            ) {
                diagnostics.push(Diagnostic::unanalyzable(
                    line,
                    format!("{}: {message}", table.name),
                ));
            }
        }
        diagnostics.extend(partial::vacuous_predicates(catalog, table, line));
        indexes::scan(
            &table.name,
            line,
            &table.indexes,
            table.partition_of.is_some(),
            &mut diagnostics,
        );
    }
    for view in catalog.views().filter(|view| view.materialized) {
        let line = catalog.view_line(&view.name);
        if let Some(indexes) = &view.indexes {
            indexes::scan(&view.name, line, indexes, false, &mut diagnostics);
        } else {
            diagnostics.push(Diagnostic::unanalyzable(line, format!(
                "{}: the catalog does not record indexes for this materialized view. Regenerate it with no-mistakes postgres catalog --coverage complete.",
                view.name,
            )));
        }
    }
    Ok(diagnostics)
}

fn partition_coverage(omitted: Option<u32>, has_descendants: Option<bool>) -> Option<String> {
    match omitted {
        Some(0) => None,
        Some(count) => Some(format!("cannot check indexes on {count} omitted partition leaves; review local indexes on those partitions.")),
        None if has_descendants == Some(false) => None,
        None => Some("cannot verify whether partition leaves were omitted; regenerate the schema catalog or review local indexes on the partitions.".into()),
    }
}

impl Diagnostic {
    fn unanalyzable_index(
        line: usize,
        target: String,
        raw_target: String,
        message: String,
    ) -> Self {
        Self {
            allow_target: Some(target),
            raw_target: Some(raw_target),
            ..Self::unanalyzable(line, message)
        }
    }

    fn unanalyzable(line: usize, message: String) -> Self {
        Self {
            target: "unanalyzable".into(),
            allow_target: None,
            raw_target: None,
            file: None,
            line,
            message,
        }
    }
}

pub fn findings(path: &str, diagnostics: &[Diagnostic], opts: &Options) -> Vec<RuleFinding> {
    findings_with_audit(path, diagnostics, opts, |_| true)
}

pub fn findings_for_catalog(
    path: &str,
    diagnostics: &[Diagnostic],
    opts: &Options,
    catalog: &SchemaCatalog,
) -> Vec<RuleFinding> {
    if catalog.is_migration_only() {
        return findings_with_audit(path, diagnostics, opts, |_| false);
    }
    let mut incomplete = BTreeSet::new();
    let mut deferred_aliases: BTreeSet<_> = catalog
        .indexes_with_unobserved_inventory()
        .map(|(table, index)| indexes::raw_index_target(table, index))
        .collect();
    let relation_indexes = catalog
        .tables()
        .map(|table| (table.name.as_str(), &table.indexes))
        .chain(
            catalog
                .views()
                .filter_map(|view| Some((view.name.as_str(), view.indexes.as_ref()?))),
        );
    for (name, indexes) in relation_indexes {
        if indexes.iter().any(|index| index.state_unobserved) {
            incomplete.insert(name);
            deferred_aliases.extend(
                indexes
                    .iter()
                    .map(|index| indexes::raw_index_target(name, &index.name)),
            );
        }
    }
    findings_with_audit(path, diagnostics, opts, |entry| {
        let prefix = &entry[..entry.len() - relation_suffix_key(entry).len()];
        !deferred_aliases.contains(entry)
            && prefix.strip_suffix('.').is_none_or(|table| {
                !incomplete.contains(table) && !catalog.has_unobserved_index_inventory(table)
            })
    })
}

fn findings_with_audit(
    path: &str,
    diagnostics: &[Diagnostic],
    opts: &Options,
    audit: impl Fn(&str) -> bool,
) -> Vec<RuleFinding> {
    let mut used = BTreeSet::new();
    let mut findings = Vec::new();
    for index in diagnostics {
        let target = index.allow_target.as_ref().unwrap_or(&index.target);
        let mut allowed = false;
        for target in std::iter::once(target).chain(index.raw_target.iter()) {
            if opts.allowed_indexes.contains_key(target) {
                used.insert(target.clone());
                allowed = true;
            }
        }
        if allowed {
            continue;
        }
        findings.push(finding(
            index.file.as_deref().unwrap_or(path),
            index.line,
            index.message.clone(),
            &index.target,
        ));
    }
    used.extend(
        opts.allowed_indexes
            .keys()
            .filter(|entry| !audit(entry))
            .cloned(),
    );
    if diagnostics
        .iter()
        .all(|index| index.target != "unanalyzable")
    {
        findings.extend(stale_allowlist(opts, &used));
    } else {
        let unverified = opts
            .allowed_indexes
            .keys()
            .filter(|entry| !used.contains(*entry));
        findings.extend(unverified.map(|entry| {
            finding(
                path,
                1,
                format!("allowedIndexes entry {entry} could not be verified because catalog analysis was incomplete."),
                "unanalyzable",
            )
        }));
    }
    findings
}
