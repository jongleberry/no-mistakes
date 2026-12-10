use super::*;

impl<'a> Projector<'a, '_> {
    pub(super) fn awaited_disposable_origin(
        &mut self,
        awaited: &AwaitExpression<'a>,
        key: &str,
    ) -> Option<PathOrigin> {
        if key != "path" {
            return None;
        }
        let Expression::CallExpression(call) = awaited.argument.get_inner_expression() else {
            return None;
        };
        self.disposable_factory(call, true)
            .then(|| super::super::composite::disposable_origin(call))
    }

    pub(in super::super) fn disposable_factory(
        &mut self,
        call: &CallExpression<'a>,
        asynchronous: bool,
    ) -> bool {
        let (identifier, member) = match call.callee.get_inner_expression() {
            Expression::Identifier(identifier) => (identifier.as_ref(), None),
            Expression::StaticMemberExpression(member) => {
                let Expression::Identifier(identifier) = member.object.get_inner_expression()
                else {
                    return false;
                };
                (identifier.as_ref(), Some(member.property.name.as_str()))
            }
            _ => return false,
        };
        let Some(symbol) = self.binding_symbol(identifier) else {
            return false;
        };
        let declaration = self.semantic.scoping().symbol_declaration(symbol);
        let expected = if asynchronous {
            "mkdtempDisposable"
        } else {
            "mkdtempDisposableSync"
        };
        let matches = match self.semantic.nodes().kind(declaration) {
            AstKind::ImportSpecifier(binding) => {
                !binding.import_kind.is_type()
                    && member.is_none()
                    && crate::module_facts::modules::name(&binding.imported) == expected
            }
            AstKind::ImportNamespaceSpecifier(_) => {
                member == Some(expected) && self.import_members_stable(symbol, &[expected])
            }
            AstKind::ImportDefaultSpecifier(_) => {
                let module = if asynchronous { "fs/promises" } else { "fs" };
                member == Some(expected) && self.default_import_members_stable(module, &[expected])
            }
            _ => false,
        };
        if !matches {
            return false;
        }
        matches!(self.semantic.nodes().parent_kind(declaration),
        AstKind::ImportDeclaration(import) if !import.import_kind.is_type()
            && if asynchronous {
                matches!(crate::ast::js_literal(&import.source).as_ref(), "node:fs/promises" | "fs/promises")
            } else {
                matches!(crate::ast::js_literal(&import.source).as_ref(), "node:fs" | "fs")
            })
    }
}
