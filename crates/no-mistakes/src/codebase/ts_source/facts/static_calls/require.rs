//! Module objects loaded by `require()` and `await import()`.

use super::bindings::Bindings;
use super::origin::Origin;
use oxc_ast::ast::Expression;
use oxc_ast::AstKind;

impl<'a> Bindings<'_, 'a> {
    /// Node's `require`, or one made by `createRequire`.
    pub(super) fn is_require(&mut self, callee: &Expression<'a>) -> bool {
        let Expression::Identifier(identifier) = callee.get_inner_expression() else {
            return false;
        };
        if identifier.name != "require" {
            return false;
        }
        let Some(symbol) = self.symbol(identifier) else {
            return true;
        };
        let AstKind::VariableDeclarator(declarator) = self.declaration(symbol).1 else {
            return false;
        };
        matches!(
            declarator.init.as_ref().map(Expression::get_inner_expression),
            Some(Expression::CallExpression(call))
                if call.callee.get_inner_expression().is_specific_id("createRequire")
                    || call.callee.get_inner_expression().is_specific_member_access("module", "createRequire")
        )
    }
}

/// The module a static specifier names.
pub(super) fn static_module(source: &Expression<'_>) -> Origin {
    super::values::literal(source).map_or(Origin::Other, Origin::Module)
}
