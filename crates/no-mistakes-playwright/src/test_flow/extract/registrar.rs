use super::{Collector, Expression, ImportRef};

impl Collector<'_, '_> {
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
        let super::super::Value::Import(import) = self.syntax.value(callee)? else {
            return None;
        };
        Some((import, factory))
    }
}
