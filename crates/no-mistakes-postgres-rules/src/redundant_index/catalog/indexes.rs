use super::super::redundancy::{coverage, Coverage};
use super::Diagnostic;
use no_mistakes_postgres_engine::CatalogIndexInfo;
use no_mistakes_postgres_sql::SqlCreateIndexMetadata;
mod project;
use project::{needs_review, project};

struct Index<'a> {
    catalog: &'a CatalogIndexInfo,
    metadata: SqlCreateIndexMetadata,
    gap: Option<&'static str>,
    collations: Vec<Option<String>>,
}

impl Index<'_> {
    fn protected(&self) -> bool {
        self.catalog.primary
            || self.catalog.constraint_backed
            || self.catalog.attached_partition == Some(true)
    }
}

pub(super) fn scan(
    name: &str,
    line: usize,
    indexes: &[CatalogIndexInfo],
    partition: bool,
    diagnostics: &mut Vec<Diagnostic>,
) {
    let mut report = |index: &CatalogIndexInfo, reason: &str| {
        let target = format!("{name}.{}", index.name);
        diagnostics.push(Diagnostic::unanalyzable_index(line, target.clone(), raw_index_target(name, &index.name), format!(
            "{target}: cannot verify postgres-redundant-index because {reason}; regenerate the catalog or review its definition.",
        )));
    };
    let mut indexes: Vec<_> = indexes
        .iter()
        .filter_map(|index| match project(index) {
            Ok(value) => value,
            Err(reason) => {
                report(index, reason);
                None
            }
        })
        .collect();
    for index in &indexes {
        if let Some(reason) = index.gap.filter(|_| needs_review(index, &indexes)) {
            report(index.catalog, reason);
        }
    }
    indexes.retain(|index| index.gap.is_none());
    for index in &indexes {
        if index.catalog.unique || index.protected() {
            continue;
        }
        if let Some((kind, covering)) = indexes
            .iter()
            .filter_map(|other| catalog_coverage(index, other).map(|kind| (kind, other)))
            .min_by(|a, b| a.0.cmp(&b.0))
        {
            if partition && index.catalog.attached_partition.is_none() {
                let target = format!("{name}.{}", index.catalog.name);
                diagnostics.push(Diagnostic::unanalyzable_index(line, target.clone(), raw_index_target(name, &index.catalog.name), format!(
                    "{target}: cannot verify whether the index is attached to a parent index; regenerate the schema catalog.",
                )));
                continue;
            }
            let target = format!("{name}.{}", index.catalog.name);
            let relation = match kind {
                Coverage::Prefix => "its keys are a strict prefix of",
                Coverage::Protected if index.metadata.columns.len() == 1 => "its key is covered by",
                Coverage::Protected => "its keys are covered by",
                Coverage::Twin(_) => "its keys and included columns match",
            };
            diagnostics.push(Diagnostic {
                line,
                file: None,
                message: format!(
                    "{target}: redundant index — {relation} {} with the same predicate; drop it",
                    covering.catalog.name,
                ),
                target,
                allow_target: None,
                raw_target: Some(raw_index_target(name, &index.catalog.name)),
            });
        }
    }
}

pub fn usable(catalog: &CatalogIndexInfo) -> bool {
    catalog.valid && catalog.ready && catalog.live
}

fn catalog_coverage(index: &Index<'_>, covering: &Index<'_>) -> Option<Coverage> {
    let keep = covering.catalog;
    let kind = coverage(&index.metadata, &covering.metadata, covering.protected())?;
    if kind != Coverage::Prefix
        && index
            .catalog
            .keys
            .iter()
            .zip(&keep.keys)
            .any(|(a, b)| a.collation != b.collation || a.opclass != b.opclass)
    {
        return None;
    }
    Some(kind)
}

pub(super) fn raw_index_target(relation: &str, stored: &str) -> String {
    use no_mistakes_postgres_sql::idents::{catalog_name_key, relation_suffix_name};
    let name = relation_suffix_name(&catalog_name_key(stored));
    format!("{relation}.{name}")
}
