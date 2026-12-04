use oxc_allocator::Allocator;
use oxc_ast::ast::{Argument, CallExpression, Expression, Program};
use oxc_span::SourceType;
use std::path::Path;

#[cfg(not(any(test, feature = "test-instrumentation")))]
macro_rules! record_embedded_collection {
    ($($counter:tt)*) => {};
}
#[cfg(any(test, feature = "test-instrumentation"))]
macro_rules! record_embedded_collection {
    () => {
        record_embedded_collection!("postgres.embedded.collections");
    };
    ($counter:literal) => {
        if let Some(observer) = $crate::hooks::current_observer() {
            observer.increment($counter, 1);
        }
    };
}
mod bindings;
mod byte_origins;
mod call;
#[cfg(test)]
mod configured_sql_tag_tests;
#[cfg(test)]
mod statement_api_tests;
#[cfg(test)]
mod tests;
pub use byte_origins::SqlByteOrigins;
pub use call::MAX_FROZEN_OBJECT_SQL_VARIANTS;
pub use call::{EmbeddedSqlCall, EmbeddedSqlKind, EmbeddedSqlVariant, MAX_EMBEDDED_SQL_VARIANTS};
mod dml_kind;
pub mod helpers;
#[cfg(test)]
mod nullable_executor_tests;
mod options;
#[cfg(test)]
mod parent_fields_tests;
mod placeholders;
pub use placeholders::{
    count_placeholders, internal_bind, publish_placeholders_with_positions, renumber_placeholders,
    INTERNAL_BIND, INTERNAL_PLACEHOLDER,
};
pub mod relative;
pub mod undeclared;
mod unproven;
#[doc(hidden)]
pub use bindings::member_query_receiver;
pub use undeclared::{
    summarize_undeclared_executor_types, UndeclaredExecutorType, UndeclaredExecutorTypeSummary,
};
pub use unproven::{
    has_diagnostic_leading_statement, member_query_text, query_text_alternatives,
    retain_unproven_spans, UnprovenMemberQuery,
};
pub mod scoped_bindings;
pub mod site_identity;
mod source_positions;
pub use source_positions::EmbeddedSqlSourcePosition;
mod tags;
#[doc(hidden)]
pub use tags::is_string_raw_tag_spelling;
mod text;
pub use tags::matches_trusted_sql_import;
pub(super) use text::unpublished_sql_text;
pub use text::{executed_query_text, render_hole, sql_text};
pub mod walk;
pub use bindings::{executor_bindings, is_database_call};
pub use dml_kind::{
    recovered_sql_may_select, recovered_sql_may_write_columns, recovered_sql_needs_insert_check,
};
pub use options::{EmbeddedSqlOptions, ExecutorOption, SqlIdentifierAssertion, TrustedSqlTag};
pub use relative::{
    package_name, package_root_for_specifier, project_relative_scoped_facts, PendingRelativeScope,
};
pub fn extract_embedded_sql_from_source(
    path: &Path,
    source: &str,
    options: &EmbeddedSqlOptions,
) -> EmbeddedSqlFileFacts {
    let allocator = Allocator::default();
    let source_type = SourceType::from_path(path).unwrap_or_else(|_| SourceType::ts());
    let parsed = no_mistakes_ts_facts::ast::parse(path, &allocator, source, source_type);
    extract_embedded_sql_from_program(path, &parsed.program, source, options)
}
pub fn extract_embedded_sql_from_program(
    path: &Path,
    program: &Program<'_>,
    source: &str,
    options: &EmbeddedSqlOptions,
) -> EmbeddedSqlFileFacts {
    extract_embedded_sql_from_program_with_demand(path, program, source, options, false)
}

pub fn extract_embedded_sql_from_program_with_demand(
    path: &Path,
    program: &Program<'_>,
    source: &str,
    options: &EmbeddedSqlOptions,
    head_calls_only: bool,
) -> EmbeddedSqlFileFacts {
    extract_embedded_sql_from_program_with_projections(
        path,
        program,
        source,
        options,
        (head_calls_only, false),
    )
}
mod projection;
pub use projection::extract_embedded_sql_from_program_with_projections;
pub use projection::{extract_with_scope_demand, extract_with_scopes, SqlProjectionDemand};

mod fragment_debug;
pub use fragment_debug::{CallSqlFragment, CallSqlFragmentAssembly, CallSqlPrefixEnd};
pub use fragment_debug::{EmbeddedSqlFileFacts, EmbeddedSqlFragment};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParamAppendOwner {
    /// Identity of the helper and builder parameter this append extends.
    pub id: u32,
    /// Explicit `if`/`else` arms enclosing the append, outermost first.
    pub branches: Vec<(u32, bool)>,
}

pub(super) fn first_call_argument<'a>(call: &'a CallExpression<'a>) -> Option<&'a Expression<'a>> {
    match call.arguments.first()? {
        Argument::SpreadElement(_) => None,
        other => other.as_expression(),
    }
}

#[cfg(all(test, any(nm_shard_all, nm_shard_1)))]
mod append_mutation_tests;
#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
mod chain_composition_tests;
#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
mod chain_dynamic_prefix_tests;
#[cfg(all(test, any(nm_shard_all, nm_shard_1)))]
mod chain_reassignment_destructuring_tests;
#[cfg(all(test, any(nm_shard_all, nm_shard_2)))]
mod chain_tests;
#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
mod compose_classification_tests;
#[cfg(all(test, any(nm_shard_all, nm_shard_2)))]
mod conditional_clause_tests;
#[cfg(all(test, any(nm_shard_all, nm_shard_1)))]
mod const_splice_tests;
#[cfg(test)]
mod default_export_constants_tests;
#[cfg(all(test, any(nm_shard_all, nm_shard_2)))]
mod detached_tests;
#[cfg(all(test, any(nm_shard_all, nm_shard_1)))]
mod dml_kind_tests;
#[cfg(all(test, any(nm_shard_all, nm_shard_2)))]
mod executor_obligations_tests;
#[cfg(all(test, any(nm_shard_all, nm_shard_1)))]
mod head_demand_tests;
#[cfg(all(test, any(nm_shard_all, nm_shard_1)))]
mod helper_body_tests;
#[cfg(all(test, any(nm_shard_all, nm_shard_1)))]
mod imported_sql_tag_tests;
#[cfg(all(test, any(nm_shard_all, nm_shard_2)))]
mod nested_sql_fragment_tests;
#[cfg(all(test, any(nm_shard_all, nm_shard_2)))]
mod positional_parameter_tests;
#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
mod resolution_gaps_tests;
#[cfg(all(test, any(nm_shard_all, nm_shard_2)))]
mod scoped_bindings_tests;
#[cfg(all(test, any(nm_shard_all, nm_shard_2)))]
mod spliced_names_tests;
#[cfg(all(test, any(nm_shard_all, nm_shard_2)))]
mod trusted_sql_tag_tests;
#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
mod undeclared_tests;
#[cfg(all(test, any(nm_shard_all, nm_shard_1)))]
mod value_hole_tests;
#[cfg(all(test, any(nm_shard_all, nm_shard_1)))]
#[path = "embedded/variants/tests.rs"]
mod variants_tests;

#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
mod transaction_branch_tests;
#[cfg(all(test, any(nm_shard_all, nm_shard_2)))]
mod transaction_callback_tests;
#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
mod transaction_import_tests;
#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
mod transaction_isolation_tests;
#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
mod transaction_tests;

#[cfg(all(test, any(nm_shard_all, nm_shard_1)))]
mod exact_origins_tests;

#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
mod template_recovery_fixture_tests;

#[cfg(all(test, any(nm_shard_all, nm_shard_1)))]
#[path = "embedded/placeholder_bind_tests.rs"]
mod placeholder_bind_tests;
