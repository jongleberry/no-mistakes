use super::{CompiledOptions, RULE_ID};
use crate::codebase::postgres::{CatalogCoverage, RelationKind, SchemaCatalog};
use no_mistakes_postgres_rules::redundant_index::findings::{finding, stale_allowlist};
use no_mistakes_rule_kernel::finding::RuleFinding;
use std::collections::BTreeSet;

mod indexes;
mod partial;
pub(super) mod twins;

pub(super) struct Diagnostic {
    target: String,
    allow_target: Option<String>,
    raw_target: Option<String>,
    line: usize,
    message: String,
}

pub(super) fn scan(catalog: &SchemaCatalog) -> anyhow::Result<Vec<Diagnostic>> {
    anyhow::ensure!(
        catalog.coverage() == CatalogCoverage::Complete,
        "{RULE_ID}: schemaCatalogPath requires a complete catalog; regenerate it with `no-mistakes postgres catalog --coverage complete`"
    );
    let mut diagnostics = Vec::new();
    for table in catalog.tables() {
        let line = catalog.table_line(&table.name);
        if table.relation_kind == RelationKind::PartitionedTable {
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
        diagnostics.extend(partial::vacuous_predicates(table, line));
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
            line,
            message,
        }
    }
}

pub(super) fn findings(
    path: &str,
    diagnostics: &[Diagnostic],
    opts: &CompiledOptions,
) -> Vec<RuleFinding> {
    let mut used = BTreeSet::new();
    let mut findings = Vec::new();
    for index in diagnostics {
        let target = index.allow_target.as_ref().unwrap_or(&index.target);
        let mut allowed = false;
        for target in std::iter::once(target).chain(index.raw_target.iter()) {
            if opts.eval.allowed_indexes.contains(target) {
                used.insert(target.clone());
                allowed = true;
            }
        }
        if allowed {
            continue;
        }
        findings.push(finding(
            path,
            index.line,
            index.message.clone(),
            &index.target,
        ));
    }
    if diagnostics
        .iter()
        .all(|index| index.target != "unanalyzable")
    {
        findings.extend(stale_allowlist(&opts.eval, &used));
    } else {
        findings.extend(opts.eval.allowed_indexes.difference(&used).map(|entry| {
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
