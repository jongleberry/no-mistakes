//! Shared prepared-fact helpers for cross-file SQL identifier provenance.
mod expressions;
mod graph;
mod low;
pub use low::LowProof;
mod recovered;
pub use recovered::classify_sql;
pub mod options;
pub mod prepared;
mod provenance;
mod sql;
mod validators;

pub use expressions::walk_expression;
pub use graph::{
    possible_exports, registry_route, unique_export, unique_namespace_member, unique_type_export,
    RegistryRoutes, UniqueExport,
};
pub use options::{compile, CompiledOptions, Options};
pub use provenance::{
    delimit_identifier_markers, execution_identifier_positions, identifier_position_indexes,
    identifier_sources, identifier_status,
    interpolations, is_process_env, is_process_specifier, is_text_tag, literal_array,
    scans_identifier, Bindings, DetachedTemplateBinds, IdentifierReturns, Provenance,
};
pub use sql::{identifier_placeholder, sql_calls, SqlCall};
pub use validators::{metadata_helper_call, metadata_row_projection};

use no_mistakes_rule_kernel::{finding::RuleFinding, paths::relative_slash_path};
use std::path::Path;
pub fn count(metric: &'static str, amount: u64) {
    if amount == 0 {
        return;
    }
    if let Some(observer) = no_mistakes_rule_kernel::diagnostics::current() {
        observer.increment(metric, amount);
    }
}

pub fn finding(
    root: &Path,
    rule: &str,
    file: &Path,
    line: u32,
    message: String,
    import: Option<String>,
    target: Option<String>,
) -> RuleFinding {
    RuleFinding {
        causes: Vec::new(),
        uncovered_lines: Vec::new(),
        rule: rule.to_string(),
        file: relative_slash_path(root, file),
        line: line as usize,
        message,
        import,
        target,
    }
}

#[cfg(test)]
mod tests;

#[cfg(test)]
mod fixtures;
