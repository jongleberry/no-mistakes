//! Memoized fragment containment and handed-builder checks.
use super::{key, FragmentMemo, MAX_DEPTH};
use crate::template_relations::tags::{Bindings, Trust};
use crate::template_relations::units::receivers;
use no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers;
use oxc_ast::ast;
use std::collections::HashSet;

impl<'a> Bindings<'_, 'a> {
    pub(super) fn is_fragment_inner(
        &self,
        expression: &'a ast::Expression<'a>,
        executor_call_starts: Option<&HashSet<u32>>,
        depth: usize,
        memo: &mut FragmentMemo,
    ) -> bool {
        if depth > MAX_DEPTH {
            return false;
        }
        let expr = unwrap_ts_wrappers(expression);
        let cache_key = key(expr, depth);
        let cache = if executor_call_starts.is_some() {
            &memo.contained
        } else {
            &memo.fragment
        };
        if let Some(&cached) = cache.get(&cache_key) {
            return cached;
        }
        let result = match expr {
            ast::Expression::TaggedTemplateExpression(tagged) => {
                self.tag(&tagged.tag) == Trust::Trusted
                    && executor_call_starts.is_none_or(|starts| {
                        tagged.quasi.expressions.iter().all(|hole| {
                            !self.is_fragment_inner(hole, None, depth + 1, memo)
                                || self.is_fragment_inner(hole, Some(starts), depth + 1, memo)
                        })
                    })
            }
            ast::Expression::StringLiteral(literal) => literal.value.is_empty(),
            ast::Expression::ConditionalExpression(choice) => {
                self.is_fragment_inner(&choice.consequent, executor_call_starts, depth + 1, memo)
                    && self.is_fragment_inner(
                        &choice.alternate,
                        executor_call_starts,
                        depth + 1,
                        memo,
                    )
            }
            ast::Expression::LogicalExpression(logical) => {
                self.is_fragment_inner(&logical.right, executor_call_starts, depth + 1, memo)
                    && (logical.operator == ast::LogicalOperator::And
                        || self.is_fragment_inner(
                            &logical.left,
                            executor_call_starts,
                            depth + 1,
                            memo,
                        ))
            }
            ast::Expression::Identifier(name) => self
                .symbol(name)
                .and_then(|symbol| self.initializer(symbol).map(|init| (symbol, init)))
                .filter(|&(symbol, init)| {
                    executor_call_starts.is_none_or(|starts| {
                        self.is_empty_literal(init, depth + 1, memo)
                            || self.not_handed_out(symbol, starts)
                    })
                })
                .is_some_and(|(_, init)| {
                    self.is_fragment_inner(init, executor_call_starts, depth + 1, memo)
                }),
            ast::Expression::CallExpression(call) => {
                receivers::appended_to(call).is_some_and(|receiver| {
                    self.is_fragment_inner(receiver, executor_call_starts, depth + 1, memo)
                })
            }
            _ => false,
        };
        if executor_call_starts.is_some() {
            memo.contained.insert(cache_key, result);
        } else {
            memo.fragment.insert(cache_key, result);
        }
        result
    }

    pub(super) fn has_handed_interpolation_memo(
        &self,
        expression: &'a ast::Expression<'a>,
        executor_call_starts: &HashSet<u32>,
        depth: usize,
        memo: &mut FragmentMemo,
    ) -> bool {
        if depth > MAX_DEPTH {
            return false;
        }
        let expr = unwrap_ts_wrappers(expression);
        let cache_key = key(expr, depth);
        if let Some(&cached) = memo.handed.get(&cache_key) {
            return cached;
        }
        let result = match expr {
            ast::Expression::TaggedTemplateExpression(tagged) => {
                self.tag(&tagged.tag) == Trust::Trusted
                    && tagged.quasi.expressions.iter().any(|hole| {
                        (self.is_fragment_inner(hole, None, depth + 1, memo)
                            && !self.is_fragment_inner(
                                hole,
                                Some(executor_call_starts),
                                depth + 1,
                                memo,
                            ))
                            || self.has_handed_interpolation_memo(
                                hole,
                                executor_call_starts,
                                depth + 1,
                                memo,
                            )
                    })
            }
            ast::Expression::ConditionalExpression(choice) => {
                self.has_handed_interpolation_memo(
                    &choice.consequent,
                    executor_call_starts,
                    depth + 1,
                    memo,
                ) || self.has_handed_interpolation_memo(
                    &choice.alternate,
                    executor_call_starts,
                    depth + 1,
                    memo,
                )
            }
            ast::Expression::LogicalExpression(logical) => {
                self.has_handed_interpolation_memo(
                    &logical.right,
                    executor_call_starts,
                    depth + 1,
                    memo,
                ) || (logical.operator != ast::LogicalOperator::And
                    && self.has_handed_interpolation_memo(
                        &logical.left,
                        executor_call_starts,
                        depth + 1,
                        memo,
                    ))
            }
            ast::Expression::Identifier(name) => self
                .symbol(name)
                .and_then(|symbol| self.initializer(symbol))
                .is_some_and(|init| {
                    self.has_handed_interpolation_memo(init, executor_call_starts, depth + 1, memo)
                }),
            ast::Expression::CallExpression(call) => {
                receivers::appended_to(call).is_some_and(|receiver| {
                    self.has_handed_interpolation_memo(
                        receiver,
                        executor_call_starts,
                        depth + 1,
                        memo,
                    )
                })
            }
            _ => false,
        };
        memo.handed.insert(cache_key, result);
        result
    }
}
