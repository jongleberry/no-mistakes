use super::super::{EmbeddedSqlCall, EmbeddedSqlOptions};
use std::path::Path;
use syn::{ext::IdentExt, visit::Visit, Path as RustPath};

mod bindings;
pub mod call_sites;
mod callee;
mod collector;
mod execute;
#[cfg(test)]
mod execution_callee_tests;
#[cfg(test)]
mod helper_evaluate_tests;
#[cfg(test)]
mod helper_mutation_tests;
mod literals;
mod macros;
#[cfg(test)]
mod pattern_binding_tests;
#[cfg(test)]
mod pattern_scope_tests;
#[cfg(test)]
mod tests;
#[cfg(test)]
mod text_alternative_opaque_tests;
#[cfg(test)]
mod text_alternative_tests;
#[cfg(test)]
mod text_builder_chain_tests;
#[cfg(test)]
mod text_builder_tests;
#[cfg(test)]
mod text_composition_tests;
#[cfg(test)]
mod text_format_opaque_tests;
#[cfg(test)]
mod text_format_tests;
#[cfg(test)]
mod text_incomplete_tests;
#[cfg(test)]
mod text_input_type_tests;
#[cfg(test)]
mod text_literal_match_tests;
#[cfg(test)]
mod text_mutation_tests;
#[cfg(test)]
mod text_origin_tests;
#[cfg(test)]
mod text_parameter_copy_tests;

pub fn supports(path: &Path, profile: &EmbeddedSqlOptions) -> bool {
    path.extension().is_some_and(|extension| extension == "rs")
        && profile.import_specifier == "sqlx"
        && !profile.executor_names.is_empty()
}

pub fn calls(source: &str) -> syn::Result<Vec<EmbeddedSqlCall>> {
    parsed_calls(&syn::parse_file(source)?)
}

pub fn parsed_calls(file: &syn::File) -> syn::Result<Vec<EmbeddedSqlCall>> {
    Ok(parsed_file(file)?.calls)
}

/// Calls exactly as collected on every execution path, plus the per-execution
/// rendered text and identifier origins read only by the unbounded-identifier rule.
pub fn parsed_file(file: &syn::File) -> syn::Result<RustSqlFile> {
    parsed_file_collecting(file, true)
}

/// `parsed_file` with the execution analysis optional: only the
/// unbounded-identifier rule reads executions, so a configuration without it
/// skips the per-execution records. The flow analysis itself always runs
/// because it enriches the shared call records every Rust SQL rule reads.
pub fn parsed_file_collecting(
    file: &syn::File,
    collect_executions: bool,
) -> syn::Result<RustSqlFile> {
    let mut collector = collector::Collector {
        bindings: bindings::Bindings::collect(&file.items),
        locals: Vec::new(),
        calls: Vec::new(),
    };
    collector.visit_file(file);
    // The flow analysis itself is shared with every other Rust SQL rule —
    // only the per-execution records are the identifier rule's own cost.
    let executions = {
        let mut attached = execute::attach(file, &mut collector.calls, collect_executions);
        std::mem::take(&mut attached.executions)
    };
    Ok(RustSqlFile {
        calls: collector.calls,
        executions,
    })
}

pub struct RustSqlFile {
    pub calls: Vec<EmbeddedSqlCall>,
    pub executions: Vec<crate::RustSqlExecution>,
}

fn resolve(
    bindings: &bindings::Bindings,
    locals: &[bindings::Bindings],
    path: &RustPath,
    is_macro: bool,
) -> Option<String> {
    let first = path.segments.first()?.ident.unraw().to_string();
    if path.leading_colon.is_none() && locals.iter().any(|scope| scope.shadows(&first)) {
        return None;
    }
    bindings.resolve(path, is_macro)
}

fn function_name(name: &str) -> bool {
    matches!(
        name,
        "query"
            | "query_as"
            | "query_scalar"
            | "query_with"
            | "query_as_with"
            | "query_scalar_with"
            | "raw_sql"
    )
}
