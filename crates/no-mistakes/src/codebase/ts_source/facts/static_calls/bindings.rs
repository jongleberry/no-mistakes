//! What a name is bound to, read from the scope analysis of one file.

use super::super::node_require::CreateRequire;
use super::origin::Origin;
use super::require::static_module;
use super::trace::Traces;
use oxc_ast::ast::{
    ChainElement, Expression, IdentifierReference, MemberExpression, Program, Statement,
    TSModuleReference, TSTypeName,
};
use oxc_ast::AstKind;
use oxc_semantic::{NodeId, Semantic, SymbolId};
use oxc_syntax::operator::AssignmentOperator;

pub(super) struct Bindings<'s, 'a> {
    pub(super) semantic: &'s Semantic<'a>,
    /// Constants being followed, so that a cycle of them ends.
    following: Vec<SymbolId>,
    /// Where aliases lead.
    pub(super) traces: Traces,
    /// The file's `createRequire` imports.
    pub(super) create_require: CreateRequire,
}

impl<'s, 'a> Bindings<'s, 'a> {
    pub(super) fn new(semantic: &'s Semantic<'a>, program: &Program<'a>) -> Self {
        let mut create_require = CreateRequire::default();
        for statement in &program.body {
            if let Statement::ImportDeclaration(import) = statement {
                create_require.record_import(import);
            }
        }
        Self {
            semantic,
            following: Vec::new(),
            traces: Traces::default(),
            create_require,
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
                    TSTypeName::IdentifierReference(left) => self.traced(symbol, |bindings| {
                        bindings
                            .identifier(left)
                            .member(Some(&qualified.right.name))
                    }),
                    _ => Origin::Other,
                },
                TSModuleReference::IdentifierReference(_) => Origin::Other,
            },
            AstKind::VariableDeclarator(declarator) => {
                self.traced(symbol, |bindings| bindings.variable(symbol, declarator))
            }
            _ => Origin::Other,
        }
    }

    pub(super) fn expression(&mut self, expression: &'a Expression<'a>) -> Origin {
        if let Some(member) = member_expression(expression) {
            let name = self.member_name(member);
            return self.expression(member.object()).member(name.as_deref());
        }
        match expression.get_inner_expression() {
            Expression::Identifier(identifier) => self.identifier(identifier),
            Expression::AwaitExpression(awaited) => match awaited.argument.get_inner_expression() {
                Expression::ImportExpression(import) => static_module(&import.source),
                _ => Origin::Other,
            },
            Expression::CallExpression(call) => self.loaded(call),
            // `require?.("m")`
            Expression::ChainExpression(chain) => match &chain.expression {
                ChainElement::CallExpression(call) => self.loaded(call),
                _ => Origin::Other,
            },
            Expression::SequenceExpression(sequence) => sequence
                .expressions
                .last()
                .map_or(Origin::Other, |last| self.expression(last)),
            Expression::AssignmentExpression(assignment) => {
                if assignment.operator == AssignmentOperator::Assign {
                    self.expression(&assignment.right)
                } else if assignment.operator.is_logical() {
                    Origin::either(vec![self.expression(&assignment.right), Origin::Other])
                } else {
                    Origin::Other
                }
            }
            Expression::ConditionalExpression(conditional) => Origin::either(vec![
                self.expression(&conditional.consequent),
                self.expression(&conditional.alternate),
            ]),
            Expression::LogicalExpression(logical) => Origin::either(vec![
                self.expression(&logical.left),
                self.expression(&logical.right),
            ]),
            _ => Origin::Other,
        }
    }

    /// The name a member expression reads, or `None` when this file does not
    /// prove it.
    pub(super) fn member_name(&mut self, member: &'a MemberExpression<'a>) -> Option<String> {
        match member {
            MemberExpression::ComputedMemberExpression(computed) => {
                self.string(&computed.expression)
            }
            MemberExpression::StaticMemberExpression(member) => {
                Some(member.property.name.to_string())
            }
            MemberExpression::PrivateFieldExpression(_) => None,
        }
    }
}

/// The member access `expression` is, also inside an optional chain.
pub(super) fn member_expression<'a>(
    expression: &'a Expression<'a>,
) -> Option<&'a MemberExpression<'a>> {
    match expression.get_inner_expression() {
        Expression::ChainExpression(chain) => match &chain.expression {
            ChainElement::TSNonNullExpression(asserted) => member_expression(&asserted.expression),
            element => element.as_member_expression(),
        },
        other => other.as_member_expression(),
    }
}
