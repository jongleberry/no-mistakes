use super::super::{bodies, CompiledOptions};
use crate::codebase::check_facts::SqlFactContext;
use crate::codebase::rules::config_diagnostic::ConfigAnchor;
use crate::codebase::ts_source::SourceStore;
use std::path::Path;

pub(in crate::codebase::rules::postgres_bounded_statements) fn advise_unverified(
    root: &Path,
    sources: &SourceStore,
    facts: &dyn SqlFactContext,
    options: &CompiledOptions,
    anchor: &ConfigAnchor,
) {
    if !options.report_unverified_column_bounds {
        return;
    }
    let unverified: Vec<_> = options
        .column_bounds
        .iter()
        .filter(|(_, bound)| bound.proof.is_none())
        .map(|(key, _)| key.as_str())
        .collect();
    if unverified.is_empty() {
        return;
    }
    let file = anchor.file();
    let source = sources.read_source_path(&root.join(file)).ok();
    bodies::advise(
        facts,
        options,
        "column-bounds-evidence",
        file,
        source.as_deref(),
        anchor.option_line("columnBounds"),
        &format!(
            "{} columnBounds entries rely on their written reason: {}",
            unverified.len(),
            unverified.join(", ")
        ),
    );
}
