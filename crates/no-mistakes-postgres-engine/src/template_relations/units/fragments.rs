//! Templates, and which interpolations are templates this file also reads.
use super::{line, Unit};
use crate::template_relations::tags::{Bindings, Trust};
use no_mistakes_postgres_sql::template_relations::{render_template, TemplateHole};
use no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers;
use oxc_ast::ast;
use oxc_span::GetSpan;

/// Nesting beyond this is unread.
const MAX_DEPTH: usize = 16;

impl<'a> Bindings<'_, 'a> {
    pub(super) fn template(&self, quasi: &'a ast::TemplateLiteral<'a>, source: &str) -> Unit {
        let quasis: Vec<String> = quasi
            .quasis
            .iter()
            .map(|quasi| no_mistakes_ts_facts::ast::template_quasi_text(quasi).into_owned())
            .collect();
        let holes: Vec<_> = quasi
            .expressions
            .iter()
            .zip(quasi.quasis.windows(2))
            .map(|(expression, around)| {
                let text = &source[around[0].span.end as usize..around[1].span.start as usize];
                TemplateHole {
                    known_fragment: self.is_fragment(expression, 0),
                    newlines: text.matches('\n').count() as u32,
                }
            })
            .collect();
        Unit {
            line: line(source, quasi.span.start as usize),
            end_line: line(source, quasi.span.end as usize),
            head: quasis.first().cloned().unwrap_or_default(),
            rendered: render_template(&quasis, &holes),
        }
    }

    /// Whether every SQL text `expression` can be is read somewhere here.
    pub(super) fn is_fragment(&self, expression: &'a ast::Expression<'a>, depth: usize) -> bool {
        if depth > MAX_DEPTH {
            return false;
        }
        match unwrap_ts_wrappers(expression) {
            ast::Expression::TaggedTemplateExpression(tagged) => {
                self.tag(&tagged.tag) == Trust::Trusted
            }
            ast::Expression::StringLiteral(literal) => literal.value.is_empty(),
            ast::Expression::ConditionalExpression(choice) => {
                self.is_fragment(&choice.consequent, depth + 1)
                    && self.is_fragment(&choice.alternate, depth + 1)
            }
            ast::Expression::LogicalExpression(logical) => {
                self.is_fragment(&logical.right, depth + 1)
                    && (logical.operator == ast::LogicalOperator::And
                        || self.is_fragment(&logical.left, depth + 1))
            }
            ast::Expression::Identifier(name) => self
                .symbol(name)
                .and_then(|symbol| self.initializer(symbol))
                .is_some_and(|init| self.is_fragment(init, depth + 1)),
            ast::Expression::CallExpression(call) => {
                matches!(call.callee.without_parentheses(), ast::Expression::StaticMemberExpression(member)
                    if member.property.name == "append"
                        && self.is_fragment(&member.object, depth + 1))
            }
            _ => false,
        }
    }

    /// Whether `.append` on `expression` adds to SQL: a fragment, or a binding
    /// that starts as one, whatever it is reassigned to.
    pub(super) fn is_builder(&self, expression: &'a ast::Expression<'a>) -> bool {
        match unwrap_ts_wrappers(expression) {
            ast::Expression::Identifier(name) => self
                .symbol(name)
                .and_then(|symbol| self.declared(symbol))
                .is_some_and(|init| self.is_fragment(init, 0)),
            ast::Expression::CallExpression(call) => {
                matches!(call.callee.without_parentheses(), ast::Expression::StaticMemberExpression(member)
                    if member.property.name == "append" && self.is_builder(&member.object))
            }
            _ => self.is_fragment(expression, 0),
        }
    }

    /// The literal text of a string, or of a `const` bound to one, and where
    /// it starts.
    pub(super) fn literal(&self, expression: &'a ast::Expression<'a>) -> Option<(String, u32)> {
        match unwrap_ts_wrappers(expression) {
            ast::Expression::StringLiteral(literal) => {
                let text = no_mistakes_ts_facts::ast::js_literal(literal).into_owned();
                Some((text, literal.span().start))
            }
            ast::Expression::TemplateLiteral(template) if template.expressions.is_empty() => {
                let text = template.quasis.first()?;
                let text = no_mistakes_ts_facts::ast::template_quasi_text(text);
                Some((text.into_owned(), template.span.start))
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
