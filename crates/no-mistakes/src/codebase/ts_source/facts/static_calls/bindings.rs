//! What a name is bound to, read from the scope analysis of one file.

use super::origin::Origin;
use super::require::static_module;
use oxc_ast::ast::{Expression, IdentifierReference, TSModuleReference, TSTypeName};
use oxc_ast::AstKind;
use oxc_semantic::{NodeId, Semantic, SymbolId};

pub(super) struct Bindings<'s, 'a> {
    pub(super) semantic: &'s Semantic<'a>,
    /// Symbols being followed, so that a cycle of aliases ends.
    following: Vec<SymbolId>,
}

impl<'s, 'a> Bindings<'s, 'a> {
    pub(super) fn new(semantic: &'s Semantic<'a>) -> Self {
        Self {
            semantic,
            following: Vec::new(),
        }
    }

    pub(super) fn symbol(&self, identifier: &IdentifierReference<'a>) -> Option<SymbolId> {
        let reference = identifier.reference_id.get()?;
        self.semantic.scoping().get_reference(reference).symbol_id()
    }

    /// Run `follow` unless `symbol` is already being followed.
    pub(super) fn follow<T>(
        &mut self,
        symbol: SymbolId,
        follow: impl FnOnce(&mut Self) -> T,
    ) -> Option<T> {
        if self.following.contains(&symbol) {
            return None;
        }
        self.following.push(symbol);
        let found = follow(self);
        self.following.pop();
        Some(found)
    }

    pub(super) fn declaration(&self, symbol: SymbolId) -> (NodeId, AstKind<'a>) {
        let node = self.semantic.symbol_declaration(symbol);
        (node.id(), node.kind())
    }

    fn imported_from(&self, specifier: NodeId) -> Option<String> {
        match self.semantic.nodes().parent_kind(specifier) {
            AstKind::ImportDeclaration(import) => Some(import.source.value.display().to_string()),
            _ => None,
        }
    }

    pub(super) fn identifier(&mut self, identifier: &IdentifierReference<'a>) -> Origin {
        match self.symbol(identifier) {
            Some(symbol) => self.bound(symbol),
            None => Origin::Other,
        }
    }

    fn bound(&mut self, symbol: SymbolId) -> Origin {
        let (node, kind) = self.declaration(symbol);
        match kind {
            AstKind::ImportSpecifier(specifier) => {
                self.imported_from(node).map_or(Origin::Other, |module| {
                    Origin::Export(module, specifier.imported.name().to_string())
                })
            }
            AstKind::ImportDefaultSpecifier(_) => {
                self.imported_from(node).map_or(Origin::Other, |module| {
                    Origin::Export(module, "default".to_string())
                })
            }
            AstKind::ImportNamespaceSpecifier(_) => self
                .imported_from(node)
                .map_or(Origin::Other, Origin::Module),
            AstKind::TSImportEqualsDeclaration(import) => match &import.module_reference {
                TSModuleReference::ExternalModuleReference(external) => {
                    Origin::Module(external.expression.value.display().to_string())
                }
                // `import Alias = ns.Name`
                TSModuleReference::QualifiedName(qualified) => match &qualified.left {
                    TSTypeName::IdentifierReference(left) => self
                        .follow(symbol, |bindings| bindings.identifier(left))
                        .unwrap_or(Origin::Other)
                        .member(Some(&qualified.right.name)),
                    _ => Origin::Other,
                },
                TSModuleReference::IdentifierReference(_) => Origin::Other,
            },
            AstKind::VariableDeclarator(declarator) => self
                .follow(symbol, |bindings| bindings.variable(symbol, declarator))
                .unwrap_or(Origin::Other),
            _ => Origin::Other,
        }
    }

    pub(super) fn expression(&mut self, expression: &'a Expression<'a>) -> Origin {
        match expression.get_inner_expression() {
            Expression::Identifier(identifier) => self.identifier(identifier),
            Expression::AwaitExpression(awaited) => match awaited.argument.get_inner_expression() {
                Expression::ImportExpression(import) => static_module(&import.source),
                _ => Origin::Other,
            },
            Expression::CallExpression(call) if self.is_require(&call.callee) => call
                .arguments
                .first()
                .and_then(|argument| argument.as_expression())
                .map_or(Origin::Other, static_module),
            Expression::StaticMemberExpression(member) => self
                .expression(&member.object)
                .member(Some(&member.property.name)),
            Expression::ComputedMemberExpression(member) => {
                let name = self.string(&member.expression);
                self.expression(&member.object).member(name.as_deref())
            }
            Expression::ConditionalExpression(conditional) => Origin::Either(vec![
                self.expression(&conditional.consequent),
                self.expression(&conditional.alternate),
            ]),
            Expression::LogicalExpression(logical) => Origin::Either(vec![
                self.expression(&logical.left),
                self.expression(&logical.right),
            ]),
            _ => Origin::Other,
        }
    }
}
