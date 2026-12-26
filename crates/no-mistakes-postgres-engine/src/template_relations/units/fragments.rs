//! Templates, and which interpolations are templates this file also reads.
use super::{line, Unit};
use crate::embedded::decoded_lines;
use crate::template_relations::tags::{Bindings, Trust};
use no_mistakes_postgres_sql::template_relations::{render_template, TemplateHole};
use no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers;
use oxc_ast::ast;
use oxc_span::{GetSpan, Span};
use std::collections::HashSet;

/// Nesting beyond this is unread.
pub(super) const MAX_DEPTH: usize = 16;

impl<'a> Bindings<'_, 'a> {
    pub(super) fn template(&self, quasi: &'a ast::TemplateLiteral<'a>, source: &str) -> Unit {
        let quasis: Vec<String> = quasi
            .quasis
            .iter()
            .map(|quasi| no_mistakes_ts_facts::ast::template_quasi_text(quasi).into_owned())
            .collect();
        let mut lines = vec![line(source, quasi.span.start as usize)];
        let mut holes = Vec::new();
        for (index, part) in quasi.quasis.iter().enumerate() {
            let raw = &source[part.span.start as usize..part.span.end as usize];
            let start = line(source, part.span.start as usize);
            // The first line of this piece continues the text's last line.
            lines.extend(
                decoded_lines(raw, &quasis[index], start)
                    .into_iter()
                    .skip(1),
            );
            let (Some(expression), Some(next)) =
                (quasi.expressions.get(index), quasi.quasis.get(index + 1))
            else {
                continue;
            };
            let text = &source[part.span.end as usize..next.span.start as usize];
            let newlines = text.matches('\n').count() as u32;
            let first = line(source, part.span.end as usize);
            lines.extend(first + 1..=first + newlines);
            holes.push(TemplateHole {
                known_fragment: self.is_fragment(expression, 0),
                edges: self.edges(expression, 0),
                newlines,
            });
        }
        Unit {
            line: lines[0],
            end_line: line(source, quasi.span.end as usize),
            start: quasi.span.start,
            lines,
            head: quasis.first().cloned().unwrap_or_default(),
            rendered: render_template(&quasis, &holes),
        }
    }

    /// Whether every SQL text `expression` can be is read somewhere here.
    pub(in crate::template_relations) fn is_fragment(
        &self,
        expression: &'a ast::Expression<'a>,
        depth: usize,
    ) -> bool {
        self.is_fragment_inner(expression, None, depth)
    }

    /// Like `is_fragment`, except a local builder handed to a helper or
    /// otherwise exposed outside template/append/executor uses returns `false`.
    pub(super) fn is_contained_fragment(
        &self,
        expression: &'a ast::Expression<'a>,
        executor_call_starts: &HashSet<u32>,
        depth: usize,
    ) -> bool {
        self.is_fragment_inner(expression, Some(executor_call_starts), depth)
    }

    fn is_fragment_inner(
        &self,
        expression: &'a ast::Expression<'a>,
        executor_call_starts: Option<&HashSet<u32>>,
        depth: usize,
    ) -> bool {
        if depth > MAX_DEPTH {
            return false;
        }
        match unwrap_ts_wrappers(expression) {
            ast::Expression::TaggedTemplateExpression(tagged) => {
                self.tag(&tagged.tag) == Trust::Trusted
                    && executor_call_starts.is_none_or(|starts| {
                        tagged.quasi.expressions.iter().all(|hole| {
                            !self.is_fragment(hole, depth + 1)
                                || self.is_fragment_inner(hole, Some(starts), depth + 1)
                        })
                    })
            }
            ast::Expression::StringLiteral(literal) => literal.value.is_empty(),
            ast::Expression::ConditionalExpression(choice) => {
                self.is_fragment_inner(&choice.consequent, executor_call_starts, depth + 1)
                    && self.is_fragment_inner(&choice.alternate, executor_call_starts, depth + 1)
            }
            ast::Expression::LogicalExpression(logical) => {
                self.is_fragment_inner(&logical.right, executor_call_starts, depth + 1)
                    && (logical.operator == ast::LogicalOperator::And
                        || self.is_fragment_inner(&logical.left, executor_call_starts, depth + 1))
            }
            ast::Expression::Identifier(name) => self
                .symbol(name)
                .filter(|&symbol| {
                    executor_call_starts.is_none_or(|starts| self.not_handed_out(symbol, starts))
                })
                .and_then(|symbol| self.initializer(symbol))
                .is_some_and(|init| self.is_fragment_inner(init, executor_call_starts, depth + 1)),
            ast::Expression::CallExpression(call) => super::receivers::appended_to(call)
                .is_some_and(|receiver| {
                    self.is_fragment_inner(receiver, executor_call_starts, depth + 1)
                }),
            _ => false,
        }
    }

    /// Whether `expression` can reach a trusted template that interpolates a
    /// local builder handed outside template/append/executor uses.
    pub(super) fn has_handed_interpolation(
        &self,
        expression: &'a ast::Expression<'a>,
        executor_call_starts: &HashSet<u32>,
        depth: usize,
    ) -> bool {
        if depth > MAX_DEPTH {
            return false;
        }
        match unwrap_ts_wrappers(expression) {
            ast::Expression::TaggedTemplateExpression(tagged) => {
                self.tag(&tagged.tag) == Trust::Trusted
                    && tagged.quasi.expressions.iter().any(|hole| {
                        (self.is_fragment(hole, depth + 1)
                            && !self.is_fragment_inner(hole, Some(executor_call_starts), depth + 1))
                            || self.has_handed_interpolation(hole, executor_call_starts, depth + 1)
                    })
            }
            ast::Expression::ConditionalExpression(choice) => {
                self.has_handed_interpolation(&choice.consequent, executor_call_starts, depth + 1)
                    || self.has_handed_interpolation(
                        &choice.alternate,
                        executor_call_starts,
                        depth + 1,
                    )
            }
            ast::Expression::LogicalExpression(logical) => {
                self.has_handed_interpolation(&logical.right, executor_call_starts, depth + 1)
                    || (logical.operator != ast::LogicalOperator::And
                        && self.has_handed_interpolation(
                            &logical.left,
                            executor_call_starts,
                            depth + 1,
                        ))
            }
            ast::Expression::Identifier(name) => self
                .symbol(name)
                .and_then(|symbol| self.initializer(symbol))
                .is_some_and(|init| {
                    self.has_handed_interpolation(init, executor_call_starts, depth + 1)
                }),
            ast::Expression::CallExpression(call) => super::receivers::appended_to(call)
                .is_some_and(|receiver| {
                    self.has_handed_interpolation(receiver, executor_call_starts, depth + 1)
                }),
            _ => false,
        }
    }

    /// The literal text of a string, or of a `const` bound to one, and where
    /// it starts.
    pub(super) fn literal(&self, expression: &'a ast::Expression<'a>) -> Option<(String, Span)> {
        match unwrap_ts_wrappers(expression) {
            ast::Expression::StringLiteral(literal) => {
                let text = no_mistakes_ts_facts::ast::js_literal(literal).into_owned();
                Some((text, literal.span()))
            }
            ast::Expression::TemplateLiteral(template) if template.expressions.is_empty() => {
                let text = template.quasis.first()?;
                let text = no_mistakes_ts_facts::ast::template_quasi_text(text);
                Some((text.into_owned(), template.span))
            }
            ast::Expression::Identifier(name) => {
                let init = self.initializer(self.symbol(name)?)?;
                // An alias of a name is not followed, so no cycle can be.
                match unwrap_ts_wrappers(init) {
                    ast::Expression::Identifier(_) => None,
                    _ => self.literal(init),
                }
            }
            _ => None,
        }
    }
}
