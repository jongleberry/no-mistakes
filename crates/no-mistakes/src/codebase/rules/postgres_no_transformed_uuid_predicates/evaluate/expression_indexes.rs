use no_mistakes_postgres_sql::erased_visit_mut::VisitMutErased;
use super::Columns;
use crate::codebase::postgres::statements::SqlTransformedColumnUseFact;
use sqlparser::ast::{Expr, InTarget, VisitorMut};
use sqlparser::dialect::PostgreSqlDialect;
use sqlparser::tokenizer::{Token, Tokenizer};
use std::ops::ControlFlow;
#[cfg(all(test, any(nm_shard_all, nm_shard_2)))]
#[path = "expression_index_casts_tests.rs"]
mod cast_tests;
#[path = "expression_index_casts.rs"]
mod casts;

#[path = "expression_index_nesting.rs"]
mod expression_index_nesting;

pub(super) type IndexCache =
    dashmap::DashMap<(usize, String), (std::sync::Arc<Expr>, bool), rustc_hash::FxBuildHasher>;

impl Columns<'_> {
    pub(super) fn may_use_expression_index(
        &self,
        use_: &SqlTransformedColumnUseFact,
        table: &str,
    ) -> bool {
        if !use_.index_operand || !use_.expression_single_relation {
            return false;
        }
        let key = (
            std::sync::Arc::as_ptr(&use_.expression) as usize,
            table.to_string(),
        );
        self.expression_indexes
            .entry(key)
            .or_insert_with(|| {
                (
                    use_.expression.clone(),
                    self.compute_expression_index(use_, table),
                )
            })
            .value()
            .1
    }
    fn compute_expression_index(&self, use_: &SqlTransformedColumnUseFact, table: &str) -> bool {
        if !self.references_match(use_, table) {
            return false;
        }
        let Some(table) = self.catalog.bounded_relation(table) else {
            return false;
        };
        let mut expression = (*use_.expression).clone();
        if expression.visit_mut_erased(&mut Unqualify).is_break() {
            return false;
        }
        expression_index_nesting::strip_redundant_nesting(&mut expression);
        let expression = expression.to_string();
        let expression_tokens = tokens(&expression);
        table.indexes.iter().any(|index| {
            (index.state_unobserved || (index.valid && index.ready && index.live))
                && index.predicate.is_none()
                && index.access_method.eq_ignore_ascii_case("btree")
                && index.keys.first().is_some_and(|key| {
                    (index.state_unobserved || key.ordering_supported)
                        && key.column.is_none()
                        && (crate::codebase::postgres::expression_matches(
                            &key.expression, &expression, false,
                        ) || expression_tokens.as_ref().is_some_and(|tokens| {
                            catalog_tokens(&key.expression).as_ref() == Some(tokens)
                        }))
                })
        })
    }
}

struct Unqualify;
impl VisitorMut for Unqualify {
    type Break = ();
    fn pre_visit_expr(&mut self, expr: &mut Expr) -> ControlFlow<()> {
        match expr {
            Expr::CompoundIdentifier(parts) => {
                *expr = Expr::Identifier(parts.last().expect("compound identifier").clone());
            }
            Expr::Subquery(_)
            | Expr::Exists { .. }
            | Expr::In {
                target: InTarget::Subquery(_),
                ..
            } => {
                return ControlFlow::Break(());
            }
            _ => {}
        }
        ControlFlow::Continue(())
    }
}

fn catalog_tokens(expression: &str) -> Option<Vec<Token>> {
    let raw = tokens(expression)?;
    let Some(mut parsed) = crate::codebase::postgres::parse_postgres_expression(expression) else {
        return Some(raw);
    };
    expression_index_nesting::strip_redundant_nesting(&mut parsed);
    match tokens(&parsed.to_string()) {
        Some(normalized) if parentheses_only(&raw, &normalized) => Some(normalized),
        _ => Some(raw),
    }
}

fn parentheses_only(left: &[Token], right: &[Token]) -> bool {
    fn significant(tokens: &[Token]) -> impl Iterator<Item = &Token> {
        tokens
            .iter()
            .filter(|token| !matches!(token, Token::LParen | Token::RParen))
    }
    significant(left).eq(significant(right))
}

fn tokens(expression: &str) -> Option<Vec<Token>> {
    let mut tokens: Vec<_> = Tokenizer::new(&PostgreSqlDialect {}, expression)
        .tokenize()
        .ok()?
        .into_iter()
        .filter(|token| !matches!(token, Token::Whitespace(_)))
        .map(|token| match token {
            Token::Word(mut word) if word.quote_style.is_none() => {
                word.value.make_ascii_lowercase();
                Token::Word(word)
            }
            other => other,
        })
        .collect();
    casts::normalize(&mut tokens);
    normalize_rows(&mut tokens);
    while matches!(tokens.first(), Some(Token::LParen)) {
        let mut depth = 0;
        let enclosing = tokens.iter().enumerate().all(|(index, token)| {
            match token {
                Token::LParen => depth += 1,
                Token::RParen => depth -= 1,
                _ => {}
            }
            depth > 0 || index == tokens.len() - 1
        });
        if !enclosing || depth != 0 || tokens.last() != Some(&Token::RParen) {
            break;
        }
        tokens.pop();
        tokens.remove(0);
    }
    Some(tokens)
}

fn normalize_rows(tokens: &mut Vec<Token>) {
    let mut parentheses = Vec::new();
    let mut remove = vec![false; tokens.len()];
    for (index, token) in tokens.iter().enumerate() {
        match token {
            Token::LParen => parentheses.push((index, false)),
            Token::Comma => {
                if let Some((_, comma)) = parentheses.last_mut() {
                    *comma = true;
                }
            }
            Token::RParen => {
                let Some((open, true)) = parentheses.pop() else {
                    continue;
                };
                if open > 0
                    && matches!(&tokens[open - 1], Token::Word(word) if word.quote_style.is_none() && word.value.eq_ignore_ascii_case("row"))
                    && (open < 2 || tokens[open - 2] != Token::Period)
                {
                    remove[open - 1] = true;
                }
            }
            _ => {}
        }
    }
    let mut index = 0;
    tokens.retain(|_| {
        let keep = !remove[index];
        index += 1;
        keep
    });
}

#[cfg(all(test, any(nm_shard_all, nm_shard_1)))]
#[path = "expression_index_fallback_tests.rs"]
mod expression_index_fallback_tests;
