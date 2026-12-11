use super::{Accessor, Binding};
use oxc_ast::{ast::*, AstKind};
use oxc_semantic::Semantic;
use oxc_syntax::symbol::SymbolId;
use std::collections::HashSet;

pub(super) struct Bindings<'a, 's> {
    pub(super) semantic: &'s Semantic<'a>,
    pub(super) names: &'s HashSet<String>,
}

impl<'a> Bindings<'a, '_> {
    pub(super) fn symbol(&self, identifier: &IdentifierReference<'a>) -> Option<SymbolId> {
        self.semantic
            .scoping()
            .get_reference(identifier.reference_id())
            .symbol_id()
    }

    pub(super) fn identifier(&self, identifier: &IdentifierReference<'a>) -> Option<Accessor> {
        let name = identifier.name.as_str();
        match self.symbol(identifier) {
            Some(symbol) => match self.declaration(symbol) {
                AstKind::ImportSpecifier(specifier) if !specifier.import_kind.is_type() => {
                    let name = specifier.imported.name().as_str();
                    self.import(symbol, name)
                }
                AstKind::Function(_) | AstKind::VariableDeclarator(_)
                    if self.is_callable_definition(symbol) =>
                {
                    self.configured(name, Binding::Local(symbol))
                }
                _ => None,
            },
            None => self.configured(name, Binding::Unresolved),
        }
    }

    pub(super) fn member(&self, object: &Expression<'a>, name: &str) -> Option<Accessor> {
        let Expression::Identifier(identifier) = object.get_inner_expression() else {
            return None;
        };
        let symbol = self.symbol(identifier)?;
        matches!(
            self.declaration(symbol),
            AstKind::ImportNamespaceSpecifier(_)
        )
        .then(|| self.import(symbol, name))
        .flatten()
    }

    pub(super) fn configured(&self, name: &str, binding: Binding) -> Option<Accessor> {
        self.names.contains(name).then(|| Accessor {
            name: name.to_owned(),
            binding,
        })
    }

    fn import(&self, symbol: SymbolId, name: &str) -> Option<Accessor> {
        let node = self.semantic.scoping().symbol_declaration(symbol);
        let AstKind::ImportDeclaration(import) = self.semantic.nodes().parent_kind(node) else {
            return None;
        };
        if import.import_kind.is_type() {
            return None;
        }
        self.configured(
            name,
            Binding::Import {
                source: import.source.value.as_str()?.to_owned(),
                name: name.to_owned(),
            },
        )
    }

    pub(super) fn is_callable_definition(&self, symbol: SymbolId) -> bool {
        match self.declaration(symbol) {
            AstKind::Function(function) => function.body.is_some(),
            AstKind::VariableDeclarator(variable) => matches!(
                variable.init.as_ref().map(Expression::get_inner_expression),
                Some(Expression::ArrowFunctionExpression(_) | Expression::FunctionExpression(_))
            ),
            _ => false,
        }
    }

    pub(super) fn declaration(&self, symbol: SymbolId) -> AstKind<'a> {
        self.semantic
            .nodes()
            .kind(self.semantic.scoping().symbol_declaration(symbol))
    }

    pub(super) fn module_symbol(&self, name: &ModuleExportName<'a>) -> Option<SymbolId> {
        let scope = self.semantic.scoping();
        scope.get_binding(scope.root_scope_id(), name.name().into())
    }

    pub(super) fn local_export(&self, name: &ModuleExportName<'a>, symbol: SymbolId) -> Binding {
        if let ModuleExportName::IdentifierReference(identifier) = name {
            if let Some(accessor) = self.identifier(identifier) {
                return accessor.binding;
            }
        }
        Binding::Local(symbol)
    }
    /// A call through the result of an accessor (including through a member or
    /// a local alias) cannot use its own argument as a catalog key.
    pub(super) fn derived_from<'s>(
        &'s self,
        mut expression: &'s Expression<'a>,
    ) -> Option<&'s Expression<'a>> {
        let mut seen = HashSet::new();
        loop {
            expression = match expression.get_inner_expression() {
                Expression::CallExpression(call) => return Some(&call.callee),
                Expression::StaticMemberExpression(member) => &member.object,
                Expression::ComputedMemberExpression(member) => &member.object,
                Expression::Identifier(identifier) => {
                    let symbol = self.symbol(identifier)?;
                    if !seen.insert(symbol) {
                        return None;
                    }
                    let AstKind::VariableDeclarator(variable) = self.declaration(symbol) else {
                        return None;
                    };
                    variable.init.as_ref()?
                }
                _ => return None,
            };
        }
    }
}

pub(super) fn string_literal<'a>(expression: &'a Expression<'_>) -> Option<&'a str> {
    match expression.get_inner_expression() {
        Expression::StringLiteral(literal) => literal.value.as_str(),
        _ => None,
    }
}
