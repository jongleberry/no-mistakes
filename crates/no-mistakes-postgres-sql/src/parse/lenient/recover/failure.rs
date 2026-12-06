use super::super::LocatedStatement;
use super::queries;
use crate::erased_visit_fn::visit_statements;
use crate::parse::fingerprint_text;
mod ddl_foreign;
mod ddl_metadata;
pub(crate) mod keywords;
mod owned;
mod source;
pub(in super::super) use source::failed_source;
use source::source_failure;
mod unsupported;
pub(crate) use unsupported::extension_has_version;
pub(in crate::parse::lenient) use unsupported::quiet as quiet_utility;
#[cfg(all(test, any(nm_shard_all, nm_shard_1)))]
mod utility_tests;
use crate::types::SqlUnanalyzableStatement;
use sqlparser::ast::{DiscardObject, Statement};
use sqlparser::keywords::Keyword;
use sqlparser::tokenizer::{Token, TokenWithSpan};
use std::ops::ControlFlow;
use std::sync::Arc;
/// Replace rejected compatibility ASTs with the same leaf marker as parse errors.
pub(super) fn reject_incompatible(
    produced: &mut Vec<LocatedStatement>,
    original: Option<&[TokenWithSpan]>,
    procedural_body: bool,
    recursive_views: &super::super::super::RecursiveViews,
) {
    let rejected = produced
        .iter()
        .any(|item| recursive_views.validate(&item.statement).is_err());
    produced.retain(|item| {
        recursive_views.validate(&item.statement).is_ok()
            && !owned::reject(&item.statement, original)
            && !(procedural_body && owned::multi_row_fetch(&item.statement))
    });
    if rejected {
        produced.extend(original.and_then(|tokens| rejected_schema(tokens, procedural_body)));
    }
}

pub(super) fn guarded_action(
    tokens: &[Token],
    original: Option<&[TokenWithSpan]>,
) -> Option<LocatedStatement> {
    let start = queries::guarded_action_start(tokens)?;
    let suffix = original?.get(start..)?;
    let mut marker = LocatedStatement::functions(
        Statement::Discard {
            object_type: DiscardObject::ALL,
        },
        false,
    );
    marker.recovery_failure = unrecoverable_chunk(suffix, 0);
    marker.recovery_failure.as_mut()?.source_order.clear();
    Some(marker)
}
/// A compatibility AST rejected by validation is a failed schema action,
/// even when a preceding IF condition was recovered for function calls.
/// RecursiveViews::validate currently rejects only CREATE RECURSIVE VIEW ASTs.
pub(super) fn rejected_schema(
    tokens: &[TokenWithSpan],
    procedural_body: bool,
) -> Option<LocatedStatement> {
    let start = tokens.iter().position(|token| {
        matches!(&token.token, Token::Word(word)
            if word.quote_style.is_none() && word.keyword == Keyword::CREATE)
    })?;
    let mut marker = LocatedStatement::functions(
        Statement::Discard {
            object_type: DiscardObject::ALL,
        },
        false,
    );
    marker.recovery_failure = unrecoverable_chunk(&tokens[start..], 0);
    let failure = marker.recovery_failure.as_mut()?;
    failure.procedural_body = procedural_body;
    failure.source_order.clear();
    Some(marker)
}

pub(super) fn unrecoverable_chunk(
    tokens: &[TokenWithSpan],
    ordinal: usize,
) -> Option<SqlUnanalyzableStatement> {
    let (location, head) = super::super::super::statement_head::head(tokens)?;
    let line = location.line.max(1) as usize;
    let column = location.column.max(1) as usize;
    let sql = tokens
        .iter()
        .map(|token| token.token.to_string())
        .collect::<String>();
    let valid_unsupported =
        unsupported::valid(tokens) || ddl_metadata::valid(tokens) || ddl_foreign::valid(tokens);
    Some(SqlUnanalyzableStatement {
        head,
        valid_unsupported,
        cascade_drop: valid_unsupported && is_cascade_drop(tokens),
        ..source_failure(
            &sql,
            line,
            column,
            ordinal,
            fingerprint_text::canonical(tokens, true)
                .collect::<Vec<_>>()
                .join("\0"),
        )
    })
}

fn is_cascade_drop(tokens: &[TokenWithSpan]) -> bool {
    let mut code: Vec<_> = tokens
        .iter()
        .filter(|token| !matches!(token.token, Token::Whitespace(_) | Token::EOF))
        .collect();
    if code
        .last()
        .is_some_and(|token| token.token == Token::SemiColon)
    {
        code.pop();
    }
    let is_word = |token: &TokenWithSpan, expected: &str| {
        matches!(
            &token.token,
            Token::Word(word)
                if word.quote_style.is_none() && word.value.eq_ignore_ascii_case(expected)
        )
    };
    code.len() >= 3
        && code.first().is_some_and(|token| is_word(token, "DROP"))
        && code.last().is_some_and(|token| is_word(token, "CASCADE"))
}
/// Schema uncertainty belongs to the routine wrapper when its body cannot be lexed.
/// Statement consumers retain the exact lexical child captured by fallback instead.
pub(super) fn marker(
    tokens: &Arc<[TokenWithSpan]>,
    ordinal: usize,
    recognized: Option<bool>,
    produced: &[LocatedStatement],
    error_line: Option<usize>,
) -> LocatedStatement {
    let mut marker = LocatedStatement::functions(
        Statement::Discard {
            object_type: DiscardObject::ALL,
        },
        false,
    );
    marker.recovery_failure = unrecoverable_chunk(tokens, ordinal);
    if let Some(failure) = &mut marker.recovery_failure {
        failure.procedural_body = recognized.is_some();
        failure.schema_unanalyzable &= recognized != Some(true);
        failure.error_line = error_line;
    }
    if recognized == Some(false)
        && produced
            .iter()
            .any(|item| item.chunk_tokens.is_none() && item.recovery_failure.is_some())
    {
        if let Some(failure) = &mut marker.recovery_failure {
            failure.statement_unanalyzable = false;
        }
    }
    marker.chunk_tokens = Some(Arc::clone(tokens));
    marker
}

/// Capture partial recovery before an enclosing body replaces the leaf chunk tokens.
pub(super) fn partial_chunk(tokens: Option<&[TokenWithSpan]>, produced: &mut [LocatedStatement]) {
    if produced.iter().all(|item| item.complete)
        || produced.iter().any(|item| item.recovery_failure.is_some())
    {
        return;
    }
    let Some(mut failure) = tokens.and_then(|tokens| unrecoverable_chunk(tokens, 0)) else {
        return;
    };
    failure.source_order.clear();
    failure.schema_unanalyzable = false;
    for item in produced.iter().filter(|item| !item.function_projection) {
        let mut executed = Vec::new();
        crate::statements::walk_executed(&item.statement, &mut executed);
        for statement in executed {
            if matches!(statement, Statement::Insert(_) | Statement::Query(_)) {
                let _: ControlFlow<()> = visit_statements(statement, |statement| {
                    failure.recovered_insert_count +=
                        usize::from(matches!(statement, Statement::Insert(_)));
                    ControlFlow::Continue(())
                });
            }
        }
    }
    if let Some(first) = produced.first_mut() {
        first.recovery_failure = Some(failure);
    }
}

pub(super) fn needs_marker(
    recognized: Option<bool>,
    handled_procedural: Option<(bool, bool)>,
    produced: &[LocatedStatement],
) -> bool {
    produced.is_empty()
        || recognized == Some(false)
        || handled_procedural == Some((true, false))
            && produced.iter().all(|item| {
                item.recovery_failure.is_none()
                    && (item.function_projection
                        || matches!(item.statement, Statement::Execute { .. }))
            })
}

#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
mod tests;
