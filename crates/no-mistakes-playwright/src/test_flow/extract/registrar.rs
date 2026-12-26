use super::{Collector, Expression, ImportRef, TestBody};
use oxc_ast::ast::{ArrowFunctionBody, FormalParameters};

impl<'ast> Collector<'_, 'ast> {
    pub(super) fn registrar(&self, callee: &Expression<'_>) -> Option<(ImportRef, bool)> {
        let callee = match callee.get_inner_expression() {
            Expression::AwaitExpression(awaited) => awaited.argument.get_inner_expression(),
            expression => expression,
        };
        let (callee, factory) = match callee {
            Expression::CallExpression(factory) if !factory.optional => (&factory.callee, true),
            _ => (callee, false),
        };
        if !factory {
            if let Some(import) = self.syntax.bound_registrar_factory(callee) {
                return Some((import, true));
            }
        }
        let import = self
            .syntax
            .registrar_import(self.syntax.value(callee).ok()?)?;
        Some((import, factory))
    }

    pub(super) fn collect_test_body<'a>(
        &self,
        callback: &'a Expression<'ast>,
    ) -> Option<(Option<&'a FormalParameters<'ast>>, TestBody)> {
        match callback {
            Expression::ArrowFunctionExpression(cb) => {
                Some((Some(cb.params.as_ref()), self.lower_arrow_body(&cb.body)?))
            }
            Expression::FunctionExpression(cb) if !cb.generator => Some((
                Some(cb.params.as_ref()),
                self.syntax
                    .statements(&cb.body.as_ref()?.statements)
                    .map_or_else(TestBody::Unsupported, TestBody::Statements),
            )),
            Expression::Identifier(_)
            | Expression::ConditionalExpression(_)
            | Expression::StaticMemberExpression(_)
            | Expression::ComputedMemberExpression(_)
            | Expression::CallExpression(_) => {
                Some((self.syntax.browser_params(callback), TestBody::Opaque))
            }
            _ => None,
        }
    }

    fn lower_arrow_body(&self, body: &ArrowFunctionBody<'ast>) -> Option<TestBody> {
        let lowered = match body {
            ArrowFunctionBody::FunctionBody(body) => self.syntax.statements(&body.statements),
            body => self.syntax.concise_body(body.as_expression()?),
        };
        Some(lowered.map_or_else(TestBody::Unsupported, TestBody::Statements))
    }
}
