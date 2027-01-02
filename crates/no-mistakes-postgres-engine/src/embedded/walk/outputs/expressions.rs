//! Inspect only value positions. A condition or a discarded sequence prefix
//! does not contribute to the value. Opaque composition is never complete.
use super::{ast, resolve, unwrap_ts_wrappers, Expression, ScopeVisitor, TrustedSqlTag, Value};

impl ScopeVisitor<'_> {
    fn output_helper(&self, callee: &Expression<'_>) -> Option<&TrustedSqlTag> {
        let state = self.outputs.as_ref()?;
        if self.with_depth != 0 {
            return None;
        }
        match unwrap_ts_wrappers(callee) {
            Expression::Identifier(id) if !self.shadowed_locally(id.name.as_str()) => {
                state.helpers.get(id.name.as_str())
            }
            Expression::StaticMemberExpression(member) => {
                let Expression::Identifier(id) = unwrap_ts_wrappers(&member.object) else {
                    return None;
                };
                if self.shadowed_locally(id.name.as_str()) {
                    return None;
                }
                let module = state.namespaces.get(id.name.as_str())?;
                self.executor_options
                    .sql_output_helpers
                    .as_ref()?
                    .iter()
                    .find(|h| &h.module == module && h.name == member.property.name.as_str())
            }
            _ => None,
        }
    }

    pub(super) fn output_expression(&self, expr: &Expression<'_>, depth: u8) -> Option<Value> {
        match unwrap_ts_wrappers(expr) {
            Expression::StaticMemberExpression(member) if member.property.name == "text" => {
                // A string snapshots contributors. Later writes to the builder
                // cannot mutate this copy or prove the SQL complete.
                let part = self.output_value(&member.object, depth)?;
                Some(Value {
                    helpers: part.helpers,
                    unresolved: true,
                    ..Value::default()
                })
            }
            Expression::CallExpression(call) => self.output_invocation(expr, call, depth),
            Expression::ConditionalExpression(c) => {
                self.parts([&c.consequent, &c.alternate], depth)
            }
            Expression::LogicalExpression(e) => self.parts([&e.left, &e.right], depth),
            Expression::BinaryExpression(e) if e.operator == ast::BinaryOperator::Addition => {
                self.parts([&e.left, &e.right], depth)
            }
            Expression::AwaitExpression(e) => self.parts([&e.argument], depth),
            Expression::TemplateLiteral(t) => self.parts(&t.expressions, depth),
            Expression::SequenceExpression(e) => self.output_value(e.expressions.last()?, depth),
            _ => None,
        }
    }

    pub(super) fn parts<'a, 'b: 'a>(
        &self,
        parts: impl IntoIterator<Item = &'a Expression<'b>>,
        depth: u8,
    ) -> Option<Value> {
        let mut value = None;
        for expr in parts {
            if let Some(part) = self.output_value(expr, depth) {
                value.get_or_insert_with(Value::default).combine(&part);
            }
        }
        value
    }

    fn output_invocation(
        &self,
        expr: &Expression<'_>,
        call: &ast::CallExpression<'_>,
        depth: u8,
    ) -> Option<Value> {
        if let Some(helper) = self.output_helper(&call.callee) {
            let mut helpers = std::collections::BTreeSet::from([helper.clone()]);
            for argument in call.arguments.iter().filter_map(|arg| arg.as_expression()) {
                if let Some(part) = self.output_value(argument, depth) {
                    helpers.extend(part.helpers);
                }
            }
            return Some(Value {
                helpers,
                origins: [call.span.start].into(),
                unresolved: true,
                ..Default::default()
            });
        }
        if let Some((base, links)) = super::super::composed_builders::links_of(call) {
            let mut value = self.output_value(base, depth)?;
            for link in links {
                self.append_output(&mut value, link, depth);
            }
            let (text, kind) = resolve::compose::classify_init(expr, true, self);
            value.unresolved |= kind == crate::EmbeddedSqlKind::Dynamic || text.is_none();
            value.text = text.or(value.text);
            return Some(value);
        }
        if self.proven_executor(&call.callee) {
            return None;
        }
        self.parts(
            call.arguments.iter().filter_map(|arg| arg.as_expression()),
            depth,
        )
    }
}
