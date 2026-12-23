//! Module objects loaded by `require()` and `await import()`.

use super::bindings::Bindings;
use super::origin::Origin;
use oxc_ast::ast::{CallExpression, Expression};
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
        let init = declarator.init.as_ref();
        init.is_some_and(|init| self.create_require.is_loader(init))
    }

    /// The module object a `require(...)` call loads.
    pub(super) fn loaded(&mut self, call: &CallExpression<'a>) -> Origin {
        if !self.is_require(&call.callee) {
            return Origin::Other;
        }
        call.arguments
            .first()
            .and_then(|argument| argument.as_expression())
            .map_or(Origin::Other, static_module)
    }
}

/// The module a static specifier names.
pub(super) fn static_module(source: &Expression<'_>) -> Origin {
    super::values::literal(source).map_or(Origin::Other, Origin::Module)
}
