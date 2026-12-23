//! `require('x')` is a module specifier only while `require` is Node's loader.

use oxc_ast::ast::{
    Argument, BindingPattern, CallExpression, Expression, ImportDeclaration,
    ImportDeclarationSpecifier, VariableDeclarator,
};

#[derive(Default)]
pub(super) struct Require {
    /// Arguments of `require(...)` calls, reported after all when `require` is rebound.
    pub(super) specifiers: Vec<(u32, String)>,
    rebound: bool,
    /// Local names of `createRequire` and of the `module` object that holds it.
    factories: Vec<String>,
    module_objects: Vec<String>,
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
        let from_module = matches!(import.source.value.as_str(), Some("module" | "node:module"));
        for specifier in import.specifiers.iter().flatten() {
            let local = specifier.local().name.as_str();
            self.record_binding(local);
            match specifier {
                ImportDeclarationSpecifier::ImportSpecifier(named)
                    if from_module && named.imported.name() == "createRequire" =>
                {
                    self.factories.push(local.to_string());
                }
                ImportDeclarationSpecifier::ImportDefaultSpecifier(_)
                | ImportDeclarationSpecifier::ImportNamespaceSpecifier(_)
                    if from_module =>
                {
                    self.module_objects.push(local.to_string());
                }
                _ => {}
            }
        }
    }

    /// Whether `declarator` is `require = createRequire(...)`, which keeps the loader.
    pub(super) fn record_declarator(&self, declarator: &VariableDeclarator<'_>) -> bool {
        let BindingPattern::BindingIdentifier(id) = &declarator.id else {
            return false;
        };
        let init = declarator
            .init
            .as_ref()
            .map(Expression::get_inner_expression);
        let Some(Expression::CallExpression(call)) = init else {
            return false;
        };
        id.name == "require"
            && match call.callee.get_inner_expression() {
                Expression::Identifier(callee) => self
                    .factories
                    .iter()
                    .any(|name| *name == callee.name.as_str()),
                Expression::StaticMemberExpression(member) => {
                    member.property.name == "createRequire"
                        && matches!(&member.object, Expression::Identifier(object)
                            if self.module_objects.iter().any(|name| *name == object.name.as_str()))
                }
                _ => false,
            }
    }
}
