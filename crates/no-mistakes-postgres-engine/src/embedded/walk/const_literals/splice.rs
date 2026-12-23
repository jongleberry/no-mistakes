//! Splicing same-file constants into a template's text.

use super::{ScopeVisitor, Splice};
use crate::embedded::{tags, unpublished_sql_text};
use no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers;
use oxc_ast::ast::{Expression, TemplateLiteral};
use oxc_span::GetSpan;

impl ScopeVisitor<'_> {
    pub(in crate::embedded::walk) fn spliced_template(
        &self,
        template: &TemplateLiteral<'_>,
        depth: u8,
    ) -> Option<String> {
        if depth == 0 {
            return None;
        }
        let mut out = String::new();
        for (index, quasi) in template.quasis.iter().enumerate() {
            out.push_str(&tags::quasi_text(quasi, false));
            if let Some(expr) = template.expressions.get(index) {
                let piece = self.spliced_piece(expr, depth, index as u32 + 1)?;
                out.push_str(&piece);
                self.literal_objects
                    .expansions
                    .borrow_mut()
                    .insert(expr.span().start, piece);
            }
        }
        Some(out)
    }
    fn spliced_piece(&self, expr: &Expression<'_>, depth: u8, placeholder: u32) -> Option<String> {
        match unwrap_ts_wrappers(expr) {
            Expression::StringLiteral(literal) => {
                Some(no_mistakes_ts_facts::ast::js_literal(literal).into_owned())
            }
            Expression::TemplateLiteral(template) if template.expressions.is_empty() => {
                unpublished_sql_text(expr)
            }
            Expression::TemplateLiteral(template) => self.spliced_template(template, depth - 1),
            Expression::Identifier(ident) => {
                super::super::imported::constants::identifier_piece(self, ident)
            }
            Expression::StaticMemberExpression(member) => {
                super::super::frozen_alias::splice_member(
                    self,
                    member,
                    placeholder,
                    crate::embedded::helpers::SiteKind::PlainClause,
                )
            }
            Expression::CallExpression(call) => super::super::imported::clause::piece(self, call),
            _ => None,
        }
    }
    pub(in crate::embedded::walk) fn spliced_member(
        &self,
        member: &oxc_ast::ast::StaticMemberExpression<'_>,
        placeholder: u32,
    ) -> Option<String> {
        let Expression::Identifier(ident) = unwrap_ts_wrappers(&member.object) else {
            return None;
        };
        let name = ident.name.to_string();
        let literal = {
            let objects = &self.literal_objects;
            if objects.poisoned.contains(&name) {
                return None;
            }
            objects
                .object(&self.scopes, &name)?
                .get(member.property.name.as_str())
                .cloned()
        }?;
        let mut literals = self.literal_objects.literals.borrow_mut();
        let id = literals.len();
        literals.push(Splice {
            name,
            literal,
            placeholder,
        });
        Some(format!("\u{0}{id}\u{0}"))
    }
    pub(in crate::embedded::walk) fn closed_splice(
        &self,
        name: String,
        literal: String,
    ) -> Option<String> {
        let mut literals = self.literal_objects.literals.borrow_mut();
        let id = literals.len();
        literals.push(Splice {
            name,
            literal,
            placeholder: 1,
        });
        Some(format!("\u{0}{id}\u{0}"))
    }
}
