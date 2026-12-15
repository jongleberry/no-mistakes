use super::{Accessor, Binding};
use oxc_ast::{
    ast::{Expression, IdentifierReference, ModuleExportName},
    AstKind,
};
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
                    let exported = specifier.imported.name().as_str();
                    let name = if self.names.contains(name) && !self.names.contains(exported) {
                        name
                    } else {
                        exported
                    };
                    self.import(symbol, name, exported)
                }
                AstKind::ImportDefaultSpecifier(_) => self.import(symbol, name, "default"),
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
        .then(|| self.import(symbol, name, name))
        .flatten()
    }

    pub(super) fn configured(&self, name: &str, binding: Binding) -> Option<Accessor> {
        self.names.contains(name).then(|| Accessor {
            name: name.to_owned(),
            binding,
        })
    }

    fn import(&self, symbol: SymbolId, name: &str, exported: &str) -> Option<Accessor> {
        Some(Accessor {
            name: name.to_owned(),
            binding: Binding::Import {
                source: self.import_source(symbol)?.to_owned(),
                name: exported.to_owned(),
            },
        })
    }

    fn import_source(&self, symbol: SymbolId) -> Option<&'a str> {
        let node = self.semantic.scoping().symbol_declaration(symbol);
        let AstKind::ImportDeclaration(import) = self.semantic.nodes().parent_kind(node) else {
            return None;
        };
        if import.import_kind.is_type() {
            return None;
        }
        import.source.value.as_str()
    }

    pub(super) fn namespace_source(&self, identifier: &IdentifierReference<'a>) -> Option<&'a str> {
        let symbol = self.symbol(identifier)?;
        if matches!(
            self.declaration(symbol),
            AstKind::ImportNamespaceSpecifier(_)
        ) {
            self.import_source(symbol)
        } else {
            None
        }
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

    pub(super) fn local_initializer(
        &self,
        identifier: &IdentifierReference<'a>,
    ) -> Option<&Expression<'a>> {
        let AstKind::VariableDeclarator(variable) = self.declaration(self.symbol(identifier)?)
        else {
            return None;
        };
        variable.init.as_ref()
    }

    /// A call through the result of an accessor cannot use its own argument
    /// as a catalog key. Keep track of member selection across local aliases.
    pub(super) fn derived_from<'s>(
        &'s self,
        mut expression: &'s Expression<'a>,
    ) -> Option<(&'s Expression<'a>, bool)> {
        let mut seen = HashSet::new();
        let mut has_member = false;
        loop {
            expression = match expression.get_inner_expression() {
                Expression::CallExpression(call) => return Some((&call.callee, has_member)),
                Expression::StaticMemberExpression(member) => {
                    has_member = true;
                    &member.object
                }
                Expression::ComputedMemberExpression(member) => {
                    has_member = true;
                    &member.object
                }
                Expression::Identifier(identifier) => {
                    if !seen.insert(self.symbol(identifier)?) {
                        return None;
                    }
                    self.local_initializer(identifier)?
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
