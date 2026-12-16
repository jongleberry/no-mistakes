use super::{extract_ts_program_facts_with_bindings, has_ts_dynamodb_hint, PreparedDynamoFile};
use crate::facts::{DynamoFileFacts, DynamoLanguage};
use oxc_ast::ast::Program;
use std::path::Path;

/// Extract normalized DynamoDB operation facts from a pre-parsed TS/JS AST.
pub fn extract_ts_program_facts(
    rel_path: &str,
    program: &Program<'_>,
    source: &str,
    custom_wrappers: &[String],
) -> PreparedDynamoFile {
    extract_ts_program_facts_with_bindings(
        rel_path,
        program,
        source,
        custom_wrappers,
        no_mistakes_ts_facts::ast::value_binding_spans(program).into(),
    )
}

/// Extract normalized DynamoDB operation facts from one TypeScript/JavaScript file.
pub fn extract_ts_file_facts(
    path: &Path,
    rel_path: &str,
    source: &str,
    custom_wrappers: &[String],
) -> DynamoFileFacts {
    if !has_ts_dynamodb_hint(source, custom_wrappers) {
        return DynamoFileFacts {
            file: rel_path.to_owned(),
            language: DynamoLanguage::TypeScript,
            operations: Vec::new(),
            unresolved_send_lines: Vec::new(),
            parse_error: None,
        };
    }
    match no_mistakes_ts_facts::ast::with_program(path, source, |program, src| {
        extract_ts_program_facts(rel_path, program, src, custom_wrappers).facts
    }) {
        Ok(facts) => facts,
        Err(error) => DynamoFileFacts {
            file: rel_path.to_owned(),
            language: DynamoLanguage::TypeScript,
            operations: Vec::new(),
            unresolved_send_lines: Vec::new(),
            parse_error: Some(format!("{error:#}")),
        },
    }
}
