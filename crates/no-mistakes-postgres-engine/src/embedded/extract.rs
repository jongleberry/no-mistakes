use oxc_allocator::Allocator;
use oxc_ast::ast::Program;
use oxc_span::SourceType;
use std::path::Path;

use super::fragment_debug::EmbeddedSqlFileFacts;
use super::options::EmbeddedSqlOptions;
use super::projection::extract_embedded_sql_from_program_with_projections;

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
