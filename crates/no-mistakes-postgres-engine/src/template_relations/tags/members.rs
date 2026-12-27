//! Members and factories that may give back a tag without saying so.
use super::{Bindings, Trust};
use crate::embedded::matches_trusted_sql_import;
use no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers;
use oxc_ast::{ast, AstKind};

/// Modules whose calls, such as `styled(Box)`, give CSS tags.
const STYLE_MODULES: &[&str] = &[
    "@emotion/native",
    "@emotion/styled",
    "@linaria/react",
    "styled-components",
    "styled-components/native",
];

/// Where a member chain or a call starts.
enum Root<'a> {
    Import(&'a str),
    /// A local function or class.
    Declared,
    Other,
}

impl<'a> Bindings<'_, 'a> {
    pub(super) fn configured_member(&self, expr: &'a ast::Expression<'a>) -> Option<Trust> {
        let (root, path) = crate::embedded::tags::static_tag(expr)?;
        let symbol = self.symbol(root)?;
        let declaration = self.semantic.scoping().symbol_declaration(symbol);
        let AstKind::ImportSpecifier(import) = self.semantic.nodes().kind(declaration) else {
            return None;
        };
        let source = self.module(declaration)?;
        if import.import_kind.is_type()
            || !crate::embedded::tags::local_members(
                source,
                &no_mistakes_ts_facts::ast::module_export_name(&import.imported),
                root.name.as_str(),
                self.tags,
            )
            .any(|name| name == path)
        {
            return None;
        }
        Some(
            if self.semantic.scoping().symbol_is_mutated(symbol)
                || !crate::embedded::tags::unchanged(&path, &self.writes)
            {
                Trust::Unknown
            } else {
                Trust::Trusted
            },
        )
    }

    /// Whether the file imports from a module of a configured tag. Elsewhere
    /// an unknown value has nothing to do with SQL.
    pub(in crate::template_relations) fn imports_tag_module(&self) -> bool {
        *self.imports.get_or_init(|| {
            self.semantic.nodes().iter().any(|node| match node.kind() {
                AstKind::ImportDeclaration(import) => import
                    .source
                    .value
                    .as_str()
                    .is_some_and(|source| self.tag_module(source)),
                AstKind::TSExternalModuleReference(module) => module
                    .expression
                    .value
                    .as_str()
                    .is_some_and(|source| self.tag_module(source)),
                AstKind::CallExpression(call) => matches!(
                    (&call.callee, call.arguments.first()),
                    (ast::Expression::Identifier(callee), Some(ast::Argument::StringLiteral(source)))
                        if callee.name == "require"
                            && source.value.as_str().is_some_and(|source| self.tag_module(source))
                ),
                _ => false,
            })
        })
    }

    fn tag_module(&self, source: &str) -> bool {
        self.tags
            .iter()
            .any(|tag| matches_trusted_sql_import(source, &tag.name, self.tags))
    }

    /// Whether taking `key` from `object` may give a configured tag. No `key`
    /// is one that cannot be read.
    pub(super) fn may_hold_tag(&self, object: &'a ast::Expression<'a>, key: Option<&str>) -> bool {
        match self.root(object, 0) {
            Root::Import(source) => {
                self.tag_module(source) && key.is_none_or(|key| self.configured(source, key))
            }
            // A static or an assigned property of the file's own declaration.
            Root::Declared => {
                key.is_some_and(|key| self.tags.iter().any(|tag| tag.name == key))
                    && self.imports_tag_module()
            }
            Root::Other => false,
        }
    }

    /// Whether calling `callee` may give a tag: an imported factory, or a local
    /// one in a file that has a tag to give.
    pub(super) fn builds_tag(&self, callee: &'a ast::Expression<'a>) -> bool {
        match self.root(callee, 0) {
            Root::Import(source) => !STYLE_MODULES.contains(&source),
            Root::Declared => self.imports_tag_module(),
            Root::Other => false,
        }
    }

    /// Through members, calls and `const` aliases to what they start from.
    fn root(&self, expression: &'a ast::Expression<'a>, depth: usize) -> Root<'a> {
        if depth > super::MAX_ALIASES {
            return Root::Other;
        }
        match unwrap_ts_wrappers(expression) {
            ast::Expression::StaticMemberExpression(member) => self.root(&member.object, depth + 1),
            ast::Expression::ComputedMemberExpression(member) => {
                self.root(&member.object, depth + 1)
            }
            ast::Expression::CallExpression(call) => self.root(&call.callee, depth + 1),
            ast::Expression::Identifier(name) => {
                let Some(symbol) = self.symbol(name) else {
                    return Root::Other;
                };
                let declaration = self.semantic.scoping().symbol_declaration(symbol);
                match self.semantic.nodes().kind(declaration) {
                    AstKind::ImportSpecifier(_)
                    | AstKind::ImportDefaultSpecifier(_)
                    | AstKind::ImportNamespaceSpecifier(_) => {
                        self.module(declaration).map_or(Root::Other, Root::Import)
                    }
                    AstKind::Function(_) | AstKind::Class(_) => Root::Declared,
                    _ => match self.initializer(symbol) {
                        Some(init) => match unwrap_ts_wrappers(init) {
                            ast::Expression::ArrowFunctionExpression(_)
                            | ast::Expression::FunctionExpression(_)
                            | ast::Expression::ClassExpression(_) => Root::Declared,
                            _ => self.root(init, depth + 1),
                        },
                        None => Root::Other,
                    },
                }
            }
            _ => Root::Other,
        }
    }
}
