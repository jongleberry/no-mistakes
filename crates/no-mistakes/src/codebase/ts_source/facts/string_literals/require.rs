//! `require('x')` is a module specifier only while `require` is Node's loader.

use super::super::node_require::CreateRequire;
use oxc_ast::ast::{
    Argument, BindingPattern, CallExpression, Expression, ImportDeclaration, VariableDeclarator,
};

#[derive(Default)]
pub(super) struct Require {
    /// Arguments of `require(...)` calls, reported after all when `require` is rebound.
    pub(super) specifiers: Vec<(u32, String)>,
    rebound: bool,
    factories: CreateRequire,
}

/// The first argument of a `require` call, when it is a static string.
pub(super) fn specifier(call: &CallExpression<'_>) -> Option<(u32, String)> {
    match call.callee.get_inner_expression() {
        Expression::Identifier(callee) if callee.name == "require" => call
            .arguments
            .first()
            .and_then(Argument::as_expression)
            .and_then(super::values::static_value),
        _ => None,
    }
}

impl Require {
    pub(super) fn is_rebound(&self) -> bool {
        self.rebound
    }

    pub(super) fn record_binding(&mut self, name: &str) {
        self.rebound |= name == "require";
    }

    pub(super) fn record_import(&mut self, import: &ImportDeclaration<'_>) {
        for specifier in import.specifiers.iter().flatten() {
            self.record_binding(&specifier.local().name);
        }
        self.factories.record_import(import);
    }

    /// Whether `declarator` is `require = createRequire(...)`, which keeps the loader.
    pub(super) fn record_declarator(&self, declarator: &VariableDeclarator<'_>) -> bool {
        let BindingPattern::BindingIdentifier(id) = &declarator.id else {
            return false;
        };
        let init = declarator.init.as_ref();
        id.name == "require" && init.is_some_and(|init| self.factories.is_loader(init))
    }
}
