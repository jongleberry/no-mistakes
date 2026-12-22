impl EvalCtx<'_> {
    fn eval_passthrough_call(
        &self,
        call: &CallExpression<'_>,
        param_indices: &[usize],
        rest_from: Option<usize>,
    ) -> ClientSlot {
        let hit = call.arguments.iter().enumerate().any(|(i, arg)| match arg {
            oxc_ast::ast::Argument::SpreadElement(sp) => {
                let unwrapped = unwrap_keep_non_null(&sp.argument);
                matches!(unwrapped, Expression::Identifier(id)
                    if self.index.is_typed_client_array(id))
            }
            other => {
                let matches_param =
                    param_indices.contains(&i) || rest_from.is_some_and(|s| i >= s);
                matches_param
                    && other
                        .as_expression()
                        .is_some_and(|e| self.arg_may_hold_client(e))
            }
        });
        if hit {
            ClientSlot::unproven()
        } else {
            ClientSlot::unrelated()
        }
    }

    fn arg_may_hold_client(&self, expr: &Expression<'_>) -> bool {
        if self.eval(expr).state != ClientValue::Unrelated {
            return true;
        }
        let mut cur = expr;
        for _ in 0..8 {
            match cur {
                Expression::ParenthesizedExpression(p) => cur = &p.expression,
                Expression::TSAsExpression(a) => cur = &a.expression,
                Expression::TSSatisfiesExpression(s) => cur = &s.expression,
                Expression::TSTypeAssertion(t) => cur = &t.expression,
                Expression::TSNonNullExpression(n) => cur = &n.expression,
                Expression::AwaitExpression(a) => cur = &a.argument,
                _ => break,
            }
        }
        match cur {
            Expression::Identifier(id) => self.index.is_evidenced_client_binding(id),
            Expression::CallExpression(call) => matches!(
                unwrap_keep_non_null(&call.callee),
                Expression::Identifier(id) if self.index.is_evidenced_client_factory(id)
            ),
            _ => false,
        }
    }
}
