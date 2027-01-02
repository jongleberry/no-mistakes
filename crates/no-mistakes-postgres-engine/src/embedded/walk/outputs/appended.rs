use super::{ast, unwrap_ts_wrappers, Expression, ScopeVisitor, SqlOutputKind, Value};
use oxc_span::GetSpan;

impl ScopeVisitor<'_> {
    pub(in crate::embedded::walk) fn note_output_parameter(
        &mut self,
        param: &ast::FormalParameter<'_>,
    ) {
        if let (Some(state), ast::BindingPattern::BindingIdentifier(id)) =
            (&mut self.outputs, &param.pattern)
        {
            state.parameters.insert(id.span.start);
            if self.is_sql_builder(id.name.as_str()) {
                self.outputs
                    .as_mut()
                    .expect("requested outputs")
                    .statement_parameters
                    .insert(id.span.start);
            }
        }
    }

    pub(super) fn statement_parameter(&self, expr: &Expression<'_>) -> bool {
        let Expression::Identifier(id) = unwrap_ts_wrappers(expr) else {
            return false;
        };
        self.binding(id.name.as_str())
            .and_then(|binding| binding.value_identity)
            .is_some_and(|key| {
                self.outputs
                    .as_ref()
                    .is_some_and(|state| state.statement_parameters.contains(&(key.get() - 1)))
            })
    }

    pub(super) fn appended_output(
        &mut self,
        call: &ast::CallExpression<'_>,
        member: &ast::StaticMemberExpression<'_>,
    ) {
        let base = match unwrap_ts_wrappers(&member.object) {
            Expression::CallExpression(inner) => {
                let Some((base, _)) = super::super::composed_builders::links_of(inner) else {
                    return;
                };
                base
            }
            base => base,
        };
        if !self.statement_parameter(base) {
            return;
        }
        let Some(arg) = call.arguments.first() else {
            return;
        };
        let mut value = arg
            .as_expression()
            .and_then(|expr| self.output_value(expr, 32))
            .unwrap_or_else(|| Value {
                text: super::resolve::append::first_static_arg(call, self),
                ..Value::default()
            });
        value.unresolved |=
            call.optional || member.optional || self.control_depth != 0 || self.loop_depth != 0;
        self.publish_output(SqlOutputKind::Appended, arg.span(), value);
    }
}
