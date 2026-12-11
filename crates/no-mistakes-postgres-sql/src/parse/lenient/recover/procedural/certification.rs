use crate::fx::FxHashSet;
use sqlparser::ast::{DiscardObject, Statement};
use sqlparser::tokenizer::{Location, Span, Token, TokenWithSpan};

use super::super::super::source::has_relation_or_lock;
use super::super::LocatedStatement;
use super::wrapper::{self, Part};
use super::{ranges, word};

mod projection;
mod query;
mod settings;
mod syntax;
pub(super) use settings::is_set_config;

pub(in super::super) fn recover_do_body(sql: &str) -> (Vec<LocatedStatement>, (bool, bool)) {
    let tokens = crate::parse::unicode::tokenize_escape_continuations(sql, false);
    let lexed = !sql.trim().is_empty() && !tokens.is_empty();
    let mut produced = super::filter_body(
        super::super::super::parse_with_sources(sql, true, false, true),
        !lexed,
    );
    let normalized = ranges::normalize(&tokens);
    let located: Vec<_> = normalized
        .iter()
        .filter(|item| !matches!(item.token, Token::Whitespace(_)))
        .collect();
    let code: Vec<_> = located.iter().map(|item| &item.token).collect();
    let coverage = Coverage::new(&produced);
    let mut result = Certification::default();
    let wrapper_complete = lexed
        && wrapper::walk(
            &code,
            || {},
            |part, range| {
                let located = &located[range.clone()];
                let code = &code[range];
                if matches!(part, Part::Action)
                    && !word(code[0], "EXECUTE")
                    && coverage.complete_actions.contains(&part_span(located))
                {
                    return;
                }
                result.observe(syntax::effects(part, code, located), located, &coverage);
            },
        );
    if lexed && !wrapper_complete {
        projection::recover_incomplete_body(&tokens, &mut result.projected);
    }
    if !result.projected.is_empty() {
        let mut projected = expression_statement();
        projected.recovered_functions = result.projected;
        produced.push(projected);
    }
    let has_set_config = result.set_config || settings::has_executed_set_config(&produced);
    let has_leaf_failure = produced.iter().any(|item| item.recovery_failure.is_some());
    // Keep existing leaf diagnostics single-reported and retain schema-recognized wrappers.
    let recognized = lexed && ((wrapper_complete && !has_set_config) || has_leaf_failure);
    let relation_free = wrapper_complete
        && !has_set_config
        && result.uncovered.is_none()
        && produced.iter().all(LocatedStatement::recovered_expression);
    if let Some(span) = result.uncovered.filter(|_| {
        recognized
            && !has_leaf_failure
            && produced.iter().any(|item| {
                !item.function_projection && !matches!(item.statement, Statement::Execute { .. })
            })
    }) {
        // A recovered sibling can coexist with an unprojected action.
        let start = normalized.partition_point(|token| token.span.start < span.start);
        let end = normalized.partition_point(|token| token.span.start < span.end);
        let mut marker = expression_statement();
        marker.recovery_failure =
            super::super::failure::unrecoverable_chunk(&normalized[start..end], 0);
        if let Some(failure) = &mut marker.recovery_failure {
            failure.procedural_body = true;
            failure.schema_unanalyzable = false;
        }
        produced.push(marker);
    }
    (produced, (recognized, relation_free))
}

fn expression_statement() -> LocatedStatement {
    LocatedStatement::functions(
        Statement::Discard {
            object_type: DiscardObject::ALL,
        },
        false,
    )
}

fn part_span(tokens: &[&TokenWithSpan]) -> (Location, Location) {
    (tokens[0].span.start, tokens[tokens.len() - 1].span.end)
}

fn complete_action(item: &LocatedStatement) -> Option<(Location, Location)> {
    if !item.complete || item.decoded_literal {
        return None;
    }
    // A guarded SQL action starts after its procedural prefix and owns the
    // remainder of the chunk.
    let last = item
        .chunk_tokens
        .as_deref()?
        .iter()
        .rfind(|token| !matches!(token.token, Token::Whitespace(_)))?;
    Some((item.policy_start(), last.span.end))
}

struct Coverage {
    complete_actions: FxHashSet<(Location, Location)>,
    calls: FxHashSet<(usize, usize)>,
}

impl Coverage {
    fn new(produced: &[LocatedStatement]) -> Self {
        let mut complete_actions = FxHashSet::default();
        let mut calls = Vec::new();
        for item in produced {
            calls.extend(item.recovered_functions.iter().cloned());
            if item.function_projection {
                crate::function_calls::collect_projected(
                    &item.statement,
                    &mut calls,
                    item.synthetic_select,
                );
            } else if item.recovery_failure.is_none() {
                crate::function_calls::collect(&item.statement, &mut calls);
                complete_actions.extend(complete_action(item));
            }
        }
        Self {
            complete_actions,
            calls: calls
                .into_iter()
                .map(|call| (call.line, call.column))
                .collect(),
        }
    }
}

#[derive(Default)]
struct Certification {
    projected: Vec<crate::SqlFunctionCallFact>,
    uncovered: Option<Span>,
    set_config: bool,
}

impl Certification {
    fn observe(
        &mut self,
        effects: syntax::Effects,
        source: &[&TokenWithSpan],
        coverage: &Coverage,
    ) {
        let mut safe = !effects.opaque;
        let mut calls = Vec::new();
        for expression in effects.expressions {
            safe &= !has_relation_or_lock(&expression);
            crate::function_calls::collect_expression(&expression, &mut calls, None, false);
        }
        self.set_config |= calls.iter().any(is_set_config);
        if effects.project {
            self.projected.append(&mut calls);
        }
        if let Some(query) = effects.query {
            safe &= !has_relation_or_lock(&query);
            crate::function_calls::collect(&query, &mut calls);
        }
        self.set_config |= calls.iter().any(is_set_config);
        safe &= calls
            .iter()
            .all(|call| coverage.calls.contains(&(call.line, call.column)));
        if !safe && self.uncovered.is_none() {
            let (start, end) = part_span(source);
            self.uncovered = Some(Span { start, end });
        }
    }
}

#[cfg(all(test, any(nm_shard_all, nm_shard_2)))]
mod recovery_tests;
#[cfg(all(test, any(nm_shard_all, nm_shard_2)))]
mod tests;
