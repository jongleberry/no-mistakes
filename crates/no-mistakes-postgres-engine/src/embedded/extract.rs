use oxc_ast::ast::Program;
use std::path::Path;

use super::fragment_debug::EmbeddedSqlFileFacts;
use super::options::EmbeddedSqlOptions;
use super::projection::extract_embedded_sql_from_program_with_projections;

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
