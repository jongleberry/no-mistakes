use super::{ast, unwrap_ts_wrappers, Execution, Expression, ScopeVisitor, Value};
use oxc_span::Span;

impl ScopeVisitor<'_> {
    fn record_output_proof(&mut self, span: Span, value: Value, expr: Option<&Expression<'_>>) {
        let alternatives = expr.and_then(|expr| self.output_alternatives(expr));
        let state = self.outputs.as_mut().expect("requested outputs");
        state.facts.executions.insert(
            (span.start, span.end),
            Execution {
                alternatives,
                helpers: value.helpers.into_iter().collect(),
                unresolved: value.unresolved,
            },
        );
    }

    pub(in crate::embedded::walk) fn execution_output(
        &mut self,
        call: &ast::CallExpression<'_>,
        expr: &Expression<'_>,
    ) {
        if self.outputs.is_none() {
            return;
        }
        let value = self.output_value(expr, 32).unwrap_or_else(|| {
            let known = match unwrap_ts_wrappers(expr) {
                Expression::StringLiteral(_) => true,
                Expression::TemplateLiteral(t) => t.expressions.is_empty(),
                Expression::Identifier(id) => self
                    .binding(id.name.as_str())
                    .is_some_and(|b| b.sql.is_some()),
                _ => false,
            };
            Value {
                unresolved: !known,
                ..Default::default()
            }
        });
        self.record_output_proof(call.span, value, Some(expr));
    }

    pub(in crate::embedded::walk) fn tag_output(
        &mut self,
        tag: &ast::TaggedTemplateExpression<'_>,
    ) {
        if self.outputs.is_none() {
            return;
        }
        let mut value = self.parts(&tag.quasi.expressions, 32).unwrap_or_default();
        value.unresolved |= !tag.quasi.expressions.is_empty();
        self.record_output_proof(tag.span, value, None);
    }
}
