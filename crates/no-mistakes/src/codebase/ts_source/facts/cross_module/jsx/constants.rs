use super::{Collector, Expression, SymbolId};

impl<'a> Collector<'_, 'a> {
    pub(super) fn record_const(
        &mut self,
        binding: SymbolId,
        init: &Expression<'a>,
        exported: bool,
    ) {
        let component = match init {
            Expression::ArrowFunctionExpression(arrow) => {
                Some((self.arrow_component(arrow), &arrow.params))
            }
            Expression::FunctionExpression(function) => {
                Some((self.function_component(function), &function.params))
            }
            _ => None,
        };
        if let Some((component, params)) = component {
            self.record_component(binding, component, params, exported);
        } else if !exported
            && matches!(
                init,
                Expression::ObjectExpression(_)
                    | Expression::CallExpression(_)
                    | Expression::ConditionalExpression(_)
                    | Expression::LogicalExpression(_)
            )
            && (self.stable_object(binding)
                || (matches!(init, Expression::ObjectExpression(_))
                    && self.spread_only_binding(binding, false)))
        {
            self.facts.objects.insert(binding, self.jsx_spread(init));
        }
    }
}
