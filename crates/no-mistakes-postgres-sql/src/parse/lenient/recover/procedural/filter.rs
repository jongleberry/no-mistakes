use super::{is_begin_or_end, BodyState};
use sqlparser::tokenizer::TokenWithSpan;
use std::sync::Arc;

pub(in super::super) fn filter_body(
    statements: Vec<super::super::LocatedStatement>,
    schema_wrapper: bool,
) -> Vec<super::super::LocatedStatement> {
    let mut procedural = BodyState {
        do_body: true,
        ..Default::default()
    };
    let failed_chunks: Vec<*const ()> = statements
        .iter()
        .filter(|item| item.recovery_failure.is_some())
        .filter_map(|item| item.chunk_tokens.as_ref().map(|t| Arc::as_ptr(t).cast()))
        .collect();
    let mut previous: Option<Arc<[TokenWithSpan]>> = None;
    let mut control = false;
    let mut marked_unprojected = false;
    statements
        .into_iter()
        .filter_map(|mut located| {
            if let Some(tokens) = &located.chunk_tokens {
                if previous
                    .as_ref()
                    .is_none_or(|previous| !Arc::ptr_eq(previous, tokens))
                {
                    control = procedural.control_chunk(tokens);
                    marked_unprojected = false;
                    previous = Some(Arc::clone(tokens));
                }
            } else {
                // A lexical failure owns no tokens and cannot inherit a preceding control chunk.
                control = false;
                marked_unprojected = false;
                if schema_wrapper {
                    if let Some(failure) = &mut located.recovery_failure {
                        failure.schema_unanalyzable = false;
                    }
                }
            }
            if is_begin_or_end(&located.statement) {
                let valid_end = matches!(
                    located.statement,
                    sqlparser::ast::Statement::Commit { end: true, .. }
                ) && control;
                if !located.decoded_literal
                    && (super::wrapper::single_token(located.chunk_tokens.as_deref()) || valid_end)
                {
                    return None;
                }
                let at = located
                    .policy_start
                    .unwrap_or(sqlparser::tokenizer::Location::new(1, 1));
                located = super::super::LocatedStatement::failed_source(
                    "DO",
                    at.line as usize,
                    at.column as usize,
                    0,
                );
            } else if control && procedural.unprojected_sql {
                if let Some(failure) = &mut located.recovery_failure {
                    failure.schema_unanalyzable = false;
                    failure.procedural_body = true;
                    marked_unprojected = true;
                } else if !marked_unprojected
                    && located
                        .chunk_tokens
                        .as_ref()
                        .is_none_or(|t| !failed_chunks.contains(&Arc::as_ptr(t).cast()))
                {
                    marked_unprojected = true;
                    located.recovery_failure = located
                        .chunk_tokens
                        .as_deref()
                        .and_then(|tokens| super::super::failure::unrecoverable_chunk(tokens, 0))
                        .or_else(|| {
                            let at = located
                                .policy_start
                                .unwrap_or(sqlparser::tokenizer::Location::new(1, 1));
                            Some(super::super::failed_source(
                                "EXECUTE",
                                at.line as usize,
                                at.column as usize,
                                0,
                            ))
                        });
                    if let Some(failure) = &mut located.recovery_failure {
                        failure.schema_unanalyzable = false;
                        failure.procedural_body = true;
                    }
                }
                return Some(located);
            } else if control {
                if located
                    .recovery_failure
                    .as_ref()
                    .is_some_and(|failure| failure.schema_unanalyzable)
                {
                    return None;
                }
                located.recovery_failure = None;
            }
            if let Some(failure) = &mut located.recovery_failure {
                failure.procedural_body = true;
            }
            Some(located)
        })
        .collect()
}
