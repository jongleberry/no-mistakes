use super::findings::{finding, stale_allowlist};
use super::{Options, RULE_ID};
use no_mistakes_postgres_engine::{CatalogCoverage, RelationKind, SchemaCatalog};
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

pub fn has_complete_index_state(catalog: &SchemaCatalog) -> bool {
    !catalog.is_migration_only()
        && !catalog
            .tables()
            .flat_map(|table| &table.indexes)
            .chain(
                catalog
                    .views()
                    .filter_map(|view| view.indexes.as_ref())
                    .flatten(),
            )
            .any(|index| index.state_unobserved)
}

pub fn findings(path: &str, diagnostics: &[Diagnostic], opts: &Options) -> Vec<RuleFinding> {
    findings_with_index_state(path, diagnostics, opts, true)
}

pub fn findings_with_index_state(
    path: &str,
    diagnostics: &[Diagnostic],
    opts: &Options,
    complete_index_state: bool,
) -> Vec<RuleFinding> {
    let mut used = BTreeSet::new();
    let mut findings = Vec::new();
    for index in diagnostics {
        let target = index.allow_target.as_ref().unwrap_or(&index.target);
        let mut allowed = false;
        for target in std::iter::once(target).chain(index.raw_target.iter()) {
            if opts.allowed_indexes.contains(target) {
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
    if !complete_index_state {
        return findings;
    }
    if diagnostics
        .iter()
        .all(|index| index.target != "unanalyzable")
    {
        findings.extend(stale_allowlist(opts, &used));
    } else {
        findings.extend(opts.allowed_indexes.difference(&used).map(|entry| {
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
