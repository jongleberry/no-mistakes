use super::{DeadExportsReport, DeadResult};
use crate::codebase::queries::lang_refs;
use anyhow::Result;

pub fn language_report_with_prepared(
    file: &std::path::Path,
    names: &[String],
    prepared: lang_refs::PreparedLangContext<'_>,
) -> Result<Option<DeadExportsReport>> {
    Ok(
        lang_refs::language_dead_rows_with_prepared(file, names, prepared)?
            .map(language_dead_report),
    )
}

pub(super) fn reject_unsupported_component(target: &super::super::shared::Target) -> Result<()> {
    // Embedded scripts provide graph edges, but the standalone export parser
    // cannot interpret component markup or compiler-generated exports.
    if target
        .abs_file
        .extension()
        .is_some_and(|ext| ext.eq_ignore_ascii_case("vue") || ext.eq_ignore_ascii_case("svelte"))
    {
        let file = super::rel_str(&target.abs_file, &target.root);
        anyhow::bail!(
            "{file}: dead-exports does not support Vue or Svelte components. Use dependents to find importers."
        );
    }
    Ok(())
}

pub(super) fn language_dead_report(rows: lang_refs::DeadExportRows) -> DeadExportsReport {
    let generated = rows.generated;
    let results: Vec<DeadResult> = rows
        .rows
        .into_iter()
        .map(|row| DeadResult {
            name: row.name,
            reason: row.reason,
            additional_reasons: Vec::new(),
            referenced: row.referenced,
            importer_count: row.importer_count,
            uncertain: row.uncertain,
            generated,
        })
        .collect();
    let any_dead = results.iter().any(DeadResult::dead);
    DeadExportsReport {
        file: rows.file,
        generated,
        results,
        any_dead,
        diagnostics: rows.diagnostics,
    }
}
