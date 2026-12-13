use super::Writes;
use oxc_ast::{
    ast::{BindingPattern, CallExpression, Expression},
    AstKind,
};

impl Writes<'_, '_> {
    // Passing an object to a local helper aliases it only to the corresponding
    // parameter. Follow the same symbol edges as for const aliases.
    pub(super) fn link_arguments(&mut self, call: &CallExpression<'_>) {
        let Expression::Identifier(id) = call.callee.get_inner_expression() else {
            return;
        };
        let Some(symbol) = self.symbol(id) else {
            return;
        };
        let params = match self.semantic.symbol_declaration(symbol).kind() {
            AstKind::Function(function) => &function.params,
            AstKind::VariableDeclarator(decl) => {
                match decl.init.as_ref().map(Expression::get_inner_expression) {
                    Some(Expression::ArrowFunctionExpression(arrow)) => &arrow.params,
                    Some(Expression::FunctionExpression(function)) => &function.params,
                    _ => return,
                }
            }
            _ => return,
        };
        for (param, arg) in params.items.iter().zip(&call.arguments) {
            let Some(expr) = arg.as_expression() else {
                break;
            };
            let (BindingPattern::BindingIdentifier(binding), Expression::Identifier(id)) =
                (&param.pattern, expr.get_inner_expression())
            else {
                continue;
            };
            if let (Some(parameter), Some(argument)) = (binding.symbol_id.get(), self.symbol(id)) {
                self.aliases.entry(parameter).or_default().push(argument);
            }
        }
    }
}
