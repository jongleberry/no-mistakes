use super::{source::UtilityRecovery, LocatedStatement};
mod between;
mod bodies;
pub(crate) mod failure;
pub(super) use failure::failed_source;
mod label;
pub(super) mod locations;
mod partition;
mod partition_sound;
mod procedural;
mod queries;
mod query_locks;
mod schema;
mod select_into;
pub(super) use bodies::concatenated_strings;
use bodies::{peel_do_body, recover_chr_encoded};
use partition::recover_partition_change;
pub(crate) use procedural::{procedural_values, BodyState};
use sqlparser::ast::Statement;
use sqlparser::parser::Parser;
use sqlparser::tokenizer::{Token, TokenWithSpan};
use std::sync::Arc;
pub(super) fn parse_chunks_with_function_calls(
    chunks: Vec<Vec<Token>>,
    original: &[TokenWithSpan],
    allow_concurrent_detach: bool,
    procedural_body: bool,
    recursive_views: &super::super::RecursiveViews,
) -> Vec<LocatedStatement> {
    let mut located = super::chunks::located_chunks(original);
    let mut statements = Vec::new();
    let mut transaction_open = false;
    for (chunk_ordinal, chunk) in chunks.into_iter().enumerate() {
        let original = located.next();
        let aligned = original.map(|source| locations::align(&chunk, source));
        let tokens = original.map(Arc::<[TokenWithSpan]>::from);
        let mut handled_procedural = None;
        let mut error_line = None;
        let mut produced = parse_chunk(
            chunk,
            aligned.as_deref(),
            allow_concurrent_detach && !transaction_open,
            (&mut handled_procedural, &mut error_line),
            procedural_body,
        );
        failure::reject_incompatible(&mut produced, original, procedural_body, recursive_views);
        let recognized = handled_procedural.map(|(recognized, _)| recognized);
        if recognized.is_none() {
            failure::partial_chunk(original, &mut produced);
            if !procedural_body
                && produced.is_empty()
                && original.is_some_and(failure::quiet_utility)
            {
                statements.push(LocatedStatement::utility(UtilityRecovery::Standalone));
                continue;
            }
        } else if handled_procedural == Some((true, true))
            && produced.iter().all(LocatedStatement::recovered_expression)
        {
            statements.push(LocatedStatement::certify_do_body(&mut produced));
        }
        if failure::needs_marker(recognized, handled_procedural, &produced) {
            if handled_procedural == Some((true, true)) {
                continue;
            }
            if let Some(t) = &tokens {
                statements.push(failure::marker(
                    t,
                    chunk_ordinal,
                    recognized,
                    &produced,
                    error_line,
                ));
            }
            if produced.is_empty() {
                continue;
            }
        }
        for mut statement in produced {
            if let Some(failure) = &mut statement.recovery_failure {
                failure.error_line = failure.error_line.or(error_line);
                failure.source_order.insert(0, chunk_ordinal);
            }
            match &statement.statement {
                Statement::StartTransaction { .. } => transaction_open = true,
                Statement::Commit { chain, .. }
                | Statement::Rollback {
                    savepoint: None,
                    chain,
                } => {
                    transaction_open = *chain;
                }
                _ => {}
            }
            statement.policy_start = statement
                .policy_start
                .or_else(|| locations::chunk_start(original));
            statement.chunk_tokens = tokens.clone();
            statements.push(statement);
        }
    }
    statements
}
fn parse_chunk(
    chunk: Vec<Token>,
    original: Option<&[TokenWithSpan]>,
    allow_concurrent_detach: bool,
    (handled_procedural, error_line): (&mut Option<(bool, bool)>, &mut Option<usize>),
    procedural_body: bool,
) -> Vec<LocatedStatement> {
    if let Some(body) = peel_do_body(&chunk) {
        let body = locations::align_do_body(&body, original);
        let (produced, status) = procedural::recover_do_body(&body);
        *handled_procedural = Some(status);
        return produced;
    }
    let mut parse_tokens = original.map_or_else(
        || chunk.iter().cloned().map(TokenWithSpan::wrap).collect(),
        |tokens| tokens.to_vec(),
    );
    super::query_compat::rewrite(&mut parse_tokens);
    let create_valid = super::create_compat::valid_original(original);
    super::create_compat::rewrite(&mut parse_tokens);
    let mut targets_valid = create_valid;
<<<<<<< HEAD
    if chunk
        .iter()
        .find(|t| !matches!(t, Token::Whitespace(_)))
        .is_some_and(|t| matches!(t, Token::Word(w) if w.quote_style.is_none() && (w.value.eq_ignore_ascii_case("SELECT") || w.value.eq_ignore_ascii_case("WITH"))))
    {
=======
    if procedural_body && procedural::invalid_standalone_raise(&parse_tokens) {
        return Vec::new();
    }
    if queries::starts_query(&chunk) {
>>>>>>> 0cb0b08999 (Retain evidence for invalid RAISE and unprojected procedural guard reads)
        // Retain a complete query AST, including INTO and its original spans.
        query_locks::rewrite_located(&mut parse_tokens);
        if procedural_body {
            targets_valid &= between::normalize_asymmetric(&mut parse_tokens)
                & select_into::normalize(&mut parse_tokens);
        }
    }
    crate::parse::named_arguments::accept_infix(&mut parse_tokens);
    crate::source::conceal_body_keyword(&mut parse_tokens);
    let mut parser = Parser::new(crate::source::dialect_for(&parse_tokens))
        .with_tokens_with_locations(parse_tokens);
    let parsed = parser.parse_statement();
    *error_line = locations::parser_error_line(&parsed, &parser, original);
    match parsed {
        Ok(statement) if targets_valid && matches!(parser.peek_token().token, Token::EOF) => {
            partition::parsed(statement, allow_concurrent_detach)
        }
        _ if !create_valid => Vec::new(),
        _ => {
            if let Some(tokens) = original {
                if let Some((statement, functions, arbiter)) =
                    crate::source::recover_conflict_calls(tokens)
                {
                    let mut located = LocatedStatement::plain(statement);
                    located.complete = true;
                    located.recovered_functions = functions;
                    located.policy_arbiter = arbiter;
                    return vec![located];
                }
            }
            if let Some((partition_change, named)) =
                recover_partition_change(&chunk, original, allow_concurrent_detach)
            {
                let mut located = LocatedStatement::plain(partition_change);
                located.partition_complete = named;
                return vec![located];
            }
            let recovered = recover_chr_encoded(&chunk, original, allow_concurrent_detach);
            if !recovered.is_empty() {
                return recovered;
            }
            let failed = procedural_body && queries::loop_action_start(&chunk).is_err();
            let expressions = queries::recover(&chunk, original, procedural_body);
            let action_projected = expressions.iter().any(|(_, synthetic)| !synthetic);
            // Preserve guarded DML/DDL recovery alongside the condition.
            let mut projected: Vec<_> = expressions
                .into_iter()
                .map(|(statement, synthetic)| LocatedStatement::functions(statement, synthetic))
                .collect();
            let schema =
                schema::recover(&chunk, original, allow_concurrent_detach, procedural_body);
            let has_schema = schema.is_some();
            *handled_procedural = (failed && has_schema).then_some((false, false));
            if schema.as_ref().is_some_and(|item| item.complete) {
                for item in &mut projected {
                    item.complete = item.recovered_expression();
                }
            }
            projected.extend(schema);
            if !has_schema && !action_projected {
                projected.extend(failure::guarded_action(&chunk, original));
            }
            projected
        }
    }
}
#[cfg(all(test, any(nm_shard_all, nm_shard_2)))]
mod tests;
