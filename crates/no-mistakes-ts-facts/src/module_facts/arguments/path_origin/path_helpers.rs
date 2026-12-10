//! Binding identity for Node path helpers whose component boundaries are trusted.
use super::Projector;
use oxc_ast::{ast::*, AstKind};

impl<'a> Projector<'a, '_> {
    pub(super) fn node_path_helper(&mut self, callee: &Expression<'a>, name: &str) -> bool {
        let (id, namespace) = match callee {
            Expression::Identifier(id) => (id, false),
            Expression::StaticMemberExpression(member) => {
                let Expression::Identifier(id) = member.object.get_inner_expression() else {
                    return false;
                };
                (id, true)
            }
            _ => return false,
        };
        let Some(symbol) = self.binding_symbol(id) else {
            return false;
        };
        let nodes = self.semantic.nodes();
        let declaration = self.semantic.scoping().symbol_declaration(symbol);
        let AstKind::ImportDeclaration(import) = nodes.parent_kind(declaration) else {
            return false;
        };
        if import.import_kind.is_type()
            || !matches!(
                crate::ast::js_literal(&import.source).as_ref(),
                "path" | "node:path"
            )
        {
            return false;
        }
        match nodes.kind(declaration) {
            AstKind::ImportSpecifier(binding) if !namespace => {
                !binding.import_kind.is_type()
                    && matches!(&binding.imported, ModuleExportName::IdentifierName(imported) if imported.name == name)
            }
            AstKind::ImportNamespaceSpecifier(_) => namespace,
            AstKind::ImportDefaultSpecifier(_) => {
                namespace
                    && self.default_import_members_stable(
                        "path",
                        &["join", "resolve", "normalize", "dirname"],
                    )
            }
            _ => false,
        }
    }
}
