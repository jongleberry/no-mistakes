//! What `.append` adds to a trusted builder besides templates.
use super::{line, Unit};
use crate::template_relations::tags::Bindings;
use crate::template_relations::Unresolved;
use no_mistakes_postgres_sql::template_relations::render_template;
use oxc_ast::ast;
use oxc_span::GetSpan;
use std::collections::BTreeSet;

impl<'a> Bindings<'_, 'a> {
    pub(super) fn appended(
        &self,
        call: &'a ast::CallExpression<'a>,
        source: &str,
        units: &mut Vec<Unit>,
        unresolved: &mut BTreeSet<(u32, Unresolved)>,
    ) {
        let ast::Expression::StaticMemberExpression(member) = call.callee.without_parentheses()
        else {
            return;
        };
        if member.property.name != "append" || !self.is_fragment(&member.object, 0) {
            return;
        }
        for argument in &call.arguments {
            let start = line(source, argument.span().start as usize);
            let expression = argument.as_expression();
            if expression.is_some_and(|expression| self.is_fragment(expression, 0)) {
                continue;
            }
            let Some((text, offset)) = expression.and_then(|expression| self.literal(expression))
            else {
                unresolved.insert((start, Unresolved::UnreadAppend));
                continue;
            };
            let first = line(source, offset as usize);
            units.push(Unit {
                line: first,
                end_line: first + text.matches('\n').count() as u32,
                head: text.clone(),
                rendered: render_template(&[text], &[]),
            });
        }
    }
}
