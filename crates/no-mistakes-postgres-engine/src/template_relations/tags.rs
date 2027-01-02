//! What each tag is bound to. Spelling never decides.
use crate::embedded::{matches_trusted_sql_import, TrustedSqlTag};
use no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers;
use oxc_ast::{ast, AstKind};
use oxc_semantic::{Semantic, SymbolId};
use std::cell::OnceCell;

mod members;

/// Alias chains longer than this are unknown.
const MAX_ALIASES: usize = 16;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Trust {
    /// Bound to a configured tag.
    Trusted,
    /// Bound to something else: another import, or a local function or class.
    Other,
    Unknown,
}

pub(super) struct Bindings<'s, 'a> {
    pub(super) semantic: &'s Semantic<'a>,
    pub(super) tags: &'s [TrustedSqlTag],
    pub(super) identifier_helpers: &'s std::collections::BTreeMap<TrustedSqlTag, usize>,
    /// Whether the file imports a tag module, asked once per file.
    pub(super) imports: OnceCell<bool>,
    pub(super) writes: std::collections::HashSet<String>,
}

impl<'a> Bindings<'_, 'a> {
    pub(super) fn symbol(&self, reference: &ast::IdentifierReference<'a>) -> Option<SymbolId> {
        let reference = reference.reference_id.get()?;
        self.semantic.scoping().get_reference(reference).symbol_id()
    }

    /// The initializer of a variable that is only ever assigned once.
    pub(super) fn initializer(&self, symbol: SymbolId) -> Option<&'a ast::Expression<'a>> {
        if self.semantic.scoping().symbol_is_mutated(symbol) {
            return None;
        }
        let declaration = self.semantic.scoping().symbol_declaration(symbol);
        let AstKind::VariableDeclarator(declarator) = self.semantic.nodes().kind(declaration)
        else {
            return None;
        };
        matches!(declarator.id, ast::BindingPattern::BindingIdentifier(_))
            .then_some(declarator.init.as_ref())
            .flatten()
    }

    pub(super) fn tag(&self, tag: &'a ast::Expression<'a>) -> Trust {
        self.expression(tag, 0)
    }

    fn expression(&self, expression: &'a ast::Expression<'a>, depth: usize) -> Trust {
        match unwrap_ts_wrappers(expression) {
            ast::Expression::Identifier(name) => self.identifier(name, depth),
            ast::Expression::StaticMemberExpression(member) => {
                if let Some(trust) = self.configured_member(expression) {
                    return trust;
                }
                let name = member.property.name.as_str();
                match self.namespace(&member.object) {
                    Some(source) if self.configured(source, name) => Trust::Trusted,
                    _ if self.may_hold_tag(&member.object, Some(name)) => Trust::Unknown,
                    _ => self.derived(&member.object, depth),
                }
            }
            ast::Expression::ComputedMemberExpression(member) => {
                let key = match &member.expression {
                    ast::Expression::StringLiteral(key) => key.value.as_str(),
                    _ => None,
                };
                if self.may_hold_tag(&member.object, key) {
                    Trust::Unknown
                } else {
                    self.derived(&member.object, depth)
                }
            }
            ast::Expression::CallExpression(call) => match self.derived(&call.callee, depth) {
                Trust::Other if !self.builds_tag(&call.callee) => Trust::Other,
                _ => Trust::Unknown,
            },
            _ => Trust::Unknown,
        }
    }

    /// Something taken from a binding: a method of the tag is not the tag.
    fn derived(&self, root: &'a ast::Expression<'a>, depth: usize) -> Trust {
        match self.expression(root, depth) {
            Trust::Other => Trust::Other,
            _ => Trust::Unknown,
        }
    }

    pub(super) fn configured(&self, source: &str, imported: &str) -> bool {
        matches_trusted_sql_import(source, imported, self.tags)
    }

    /// The module of a `import * as name` binding.
    pub(super) fn namespace(&self, expression: &'a ast::Expression<'a>) -> Option<&'a str> {
        let ast::Expression::Identifier(name) = unwrap_ts_wrappers(expression) else {
            return None;
        };
        let declaration = self
            .semantic
            .scoping()
            .symbol_declaration(self.symbol(name)?);
        match self.semantic.nodes().kind(declaration) {
            AstKind::ImportNamespaceSpecifier(_) => self.module(declaration),
            _ => None,
        }
    }

    pub(super) fn module(&self, specifier: oxc_semantic::NodeId) -> Option<&'a str> {
        match self.semantic.nodes().parent_kind(specifier) {
            AstKind::ImportDeclaration(import) if !import.import_kind.is_type() => {
                import.source.value.as_str()
            }
            _ => None,
        }
    }

    fn imported(&self, specifier: oxc_semantic::NodeId, imported: &str) -> Trust {
        match self.module(specifier) {
            Some(source) if self.configured(source, imported) => Trust::Trusted,
            _ => Trust::Other,
        }
    }

    fn identifier(&self, name: &ast::IdentifierReference<'a>, depth: usize) -> Trust {
        let Some(symbol) = self.symbol(name) else {
            // `String.raw` is the language's own tag.
            return if name.name == "String" {
                Trust::Other
            } else {
                Trust::Unknown
            };
        };
        if depth > MAX_ALIASES || self.semantic.scoping().symbol_is_mutated(symbol) {
            return Trust::Unknown;
        }
        let declaration = self.semantic.scoping().symbol_declaration(symbol);
        match self.semantic.nodes().kind(declaration) {
            AstKind::ImportSpecifier(specifier) if !specifier.import_kind.is_type() => {
                let imported = no_mistakes_ts_facts::ast::module_export_name(&specifier.imported);
                self.imported(declaration, imported.as_ref())
            }
            AstKind::ImportDefaultSpecifier(_) => self.imported(declaration, "default"),
            AstKind::ImportNamespaceSpecifier(_) => Trust::Other,
            AstKind::Function(_) | AstKind::Class(_) => Trust::Other,
            AstKind::VariableDeclarator(_) => match self.initializer(symbol) {
                Some(init) => match unwrap_ts_wrappers(init) {
                    ast::Expression::ArrowFunctionExpression(_)
                    | ast::Expression::FunctionExpression(_) => Trust::Other,
                    ast::Expression::Identifier(_) | ast::Expression::StaticMemberExpression(_) => {
                        self.expression(init, depth + 1)
                    }
                    _ => Trust::Unknown,
                },
                None => Trust::Unknown,
            },
            _ => Trust::Unknown,
        }
    }
}
