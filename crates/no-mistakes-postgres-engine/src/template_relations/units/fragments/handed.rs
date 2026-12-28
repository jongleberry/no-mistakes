//! Detects handed SQL builders anywhere inside an interpolation hole,
//! including mixed conditional/logical branches such as `flag ? where : id`.
use super::{key, FragmentMemo, MAX_DEPTH};
use crate::template_relations::tags::{Bindings, Trust};
use crate::template_relations::units::receivers;
use no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers;
use oxc_ast::ast;
use std::collections::HashSet;

impl<'a> Bindings<'_, 'a> {
    // A handoff can mutate the builder even if another branch is a bind value.
    fn may_be_builder(
        &self,
        expression: &'a ast::Expression<'a>,
        depth: usize,
        memo: &mut FragmentMemo,
    ) -> bool {
        if depth > MAX_DEPTH {
            return false;
        }
        let expr = unwrap_ts_wrappers(expression);
        let cache_key = key(expr, depth);
        if let Some(&cached) = memo.possible_builder.get(&cache_key) {
            return cached;
        }
        let result = match expr {
            ast::Expression::ConditionalExpression(choice) => {
                self.may_be_builder(&choice.consequent, depth + 1, memo)
                    || self.may_be_builder(&choice.alternate, depth + 1, memo)
            }
            ast::Expression::LogicalExpression(logical) => {
                self.may_be_builder(&logical.right, depth + 1, memo)
                    || (logical.operator != ast::LogicalOperator::And
                        && self.may_be_builder(&logical.left, depth + 1, memo))
            }
            ast::Expression::Identifier(name) => self
                .symbol(name)
                .and_then(|symbol| self.initializer(symbol))
                .is_some_and(|init| self.may_be_builder(init, depth + 1, memo)),
            ast::Expression::CallExpression(call) => receivers::appended_to(call)
                .is_some_and(|receiver| self.may_be_builder(receiver, depth + 1, memo)),
            ast::Expression::TaggedTemplateExpression(tagged) => {
                self.tag(&tagged.tag) == Trust::Trusted
            }
            _ => false,
        };
        memo.possible_builder.insert(cache_key, result);
        result
    }

    pub(super) fn hole_reaches_handed_builder(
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
        if let Some(&cached) = memo.handed_hole.get(&cache_key) {
            return cached;
        }
        let result = match expr {
            ast::Expression::TaggedTemplateExpression(tagged) => {
                self.tag(&tagged.tag) == Trust::Trusted
                    && tagged.quasi.expressions.iter().any(|hole| {
                        self.hole_reaches_handed_builder(
                            hole,
                            executor_call_starts,
                            depth + 1,
                            memo,
                        )
                    })
            }
            ast::Expression::ConditionalExpression(choice) => {
                self.hole_reaches_handed_builder(
                    &choice.consequent,
                    executor_call_starts,
                    depth + 1,
                    memo,
                ) || self.hole_reaches_handed_builder(
                    &choice.alternate,
                    executor_call_starts,
                    depth + 1,
                    memo,
                )
            }
            ast::Expression::LogicalExpression(logical) => {
                self.hole_reaches_handed_builder(
                    &logical.right,
                    executor_call_starts,
                    depth + 1,
                    memo,
                ) || (logical.operator != ast::LogicalOperator::And
                    && self.hole_reaches_handed_builder(
                        &logical.left,
                        executor_call_starts,
                        depth + 1,
                        memo,
                    ))
            }
            ast::Expression::Identifier(name) => self
                .symbol(name)
                .and_then(|symbol| self.initializer(symbol).map(|init| (symbol, init)))
                .is_some_and(|(symbol, init)| {
                    (self.may_be_builder(init, depth + 1, memo)
                        && !self.not_handed_out(symbol, executor_call_starts))
                        || self.hole_reaches_handed_builder(
                            init,
                            executor_call_starts,
                            depth + 1,
                            memo,
                        )
                }),
            ast::Expression::CallExpression(call) => {
                receivers::appended_to(call).is_some_and(|r| {
                    self.hole_reaches_handed_builder(r, executor_call_starts, depth + 1, memo)
                })
            }
            _ => false,
        };
        memo.handed_hole.insert(cache_key, result);
        result
    }
}
