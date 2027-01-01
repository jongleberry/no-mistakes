use super::{bodies, CompiledOptions};
use no_mistakes_core::codebase::check_facts::SqlFactContext;
use no_mistakes_core::codebase::rules::config_diagnostic::ConfigAnchor;
use no_mistakes_core::codebase::ts_source::SourceStore;
use no_mistakes_postgres_rules::bounded_statements::messages::unverified_column_bounds_message;
use no_mistakes_rule_kernel::source_access::reread_source;
use std::path::Path;

pub(in crate::postgres_bounded_statements) fn advise_unverified(
    root: &Path,
    sources: &SourceStore,
    facts: &dyn SqlFactContext,
    options: &CompiledOptions,
    anchor: &ConfigAnchor,
) {
    if !options.report_unverified_column_bounds {
        return;
    }
    let Some(message) = unverified_column_bounds_message(&options.column_bounds) else {
        return;
    };
    let file = anchor.file();
    let path = no_mistakes_invocation::RepoPath::resolve_os_path(root, file);
    let source = reread_source(sources, &path);
    bodies::advise(
        facts,
        options,
        "column-bounds-evidence",
        file,
        source.as_deref(),
        anchor.option_line("columnBounds"),
        &message,
    );
}
