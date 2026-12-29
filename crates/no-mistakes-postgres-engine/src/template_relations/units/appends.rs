//! What `.append` adds to a trusted builder besides templates.
use super::receivers::{appended_to, Holds};
use super::{line, Unit, Units};
use crate::embedded::decoded_lines;
use crate::template_relations::tags::Bindings;
use crate::template_relations::Unresolved;
use no_mistakes_postgres_sql::template_relations::render_template;
use no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers;
use oxc_ast::ast;
use oxc_span::GetSpan;
use std::collections::{BTreeSet, HashSet};

impl<'a> Bindings<'_, 'a> {
    pub(super) fn appended(
        &self,
        call: &'a ast::CallExpression<'a>,
        source: &str,
        units: &mut Units,
        unresolved: &mut BTreeSet<(u32, Unresolved)>,
    ) {
        let Some(receiver) = appended_to(call) else {
            return;
        };
        match self.holds(receiver, &mut HashSet::new()) {
            Holds::Builder => {}
            Holds::Unknown => {
                self.appended_to_unknown(call, source, unresolved);
                return;
            }
            Holds::Other => return,
        }
        units.dynamic.append(self, call, source);
        self.pieces(receiver, &mut units.composed, &mut HashSet::new());
        for argument in &call.arguments {
            if let Some(expression) = argument.as_expression() {
                self.pieces(expression, &mut units.composed, &mut HashSet::new());
            }
            let start = line(source, argument.span().start as usize);
            let expression = argument.as_expression();
            if expression.is_some_and(|expression| self.is_fragment(expression, 0)) {
                continue;
            }
            let Some((text, span)) = expression.and_then(|expression| self.literal(expression))
            else {
                unresolved.insert((start, Unresolved::UnreadAppend));
                continue;
            };
            units.composed.insert(span.start);
            units.texts.push(Unit::literal(source, text, span));
        }
    }

    /// SQL may be added to a value this cannot trace: `headers.append(k, v)`
    /// takes two arguments, and a builder takes one.
    fn appended_to_unknown(
        &self,
        call: &'a ast::CallExpression<'a>,
        source: &str,
        unresolved: &mut BTreeSet<(u32, Unresolved)>,
    ) {
        let [argument] = call.arguments.as_slice() else {
            return;
        };
        let read = argument
            .as_expression()
            .is_some_and(|expression| self.is_fragment(expression, 0) || never_sql(expression));
        if !read && self.imports_tag_module() {
            let start = line(source, argument.span().start as usize);
            unresolved.insert((start, Unresolved::UnreadAppend));
        }
    }
}

impl Unit {
    pub(super) fn literal(source: &str, text: String, span: oxc_span::Span) -> Self {
        let offset = span.start;
        let raw = &source[offset as usize + 1..span.end as usize - 1];
        let lines = decoded_lines(raw, &text, line(source, offset as usize));
        Self {
            line: lines[0],
            end_line: lines[lines.len() - 1],
            start: offset,
            lines,
            head: text.clone(),
            members: Default::default(),
            rendered: render_template(&[text], &[]),
        }
    }
}

/// Values that cannot be SQL text or a statement.
fn never_sql(expression: &ast::Expression<'_>) -> bool {
    use ast::Expression as E;
    matches!(
        unwrap_ts_wrappers(expression),
        E::NumericLiteral(_)
            | E::BooleanLiteral(_)
            | E::NullLiteral(_)
            | E::ArrayExpression(_)
            | E::ObjectExpression(_)
            | E::NewExpression(_)
            | E::ArrowFunctionExpression(_)
            | E::FunctionExpression(_)
            | E::JSXElement(_)
    )
}
