use super::{PathAnchor, PathOrigin, Projector};
use oxc_ast::{
    ast::{BindingPattern, CallExpression, Expression, ModuleExportName},
    AstKind,
};

impl<'a> Projector<'a, '_> {
    /// Entry captures may use native ESM bindings. The default and CommonJS
    /// objects can have their methods replaced by another module.
    pub(super) fn entry_tmpdir(&mut self, expression: &Expression<'a>, depth: usize) -> bool {
        if depth >= 16 {
            return false;
        }
        let Expression::CallExpression(call) = expression.get_inner_expression() else {
            return false;
        };
        let callee = call.callee.get_inner_expression();
        if !self.entry_path_binding(callee) {
            return false;
        }
        if let Some(base) = self.entry_tmpdir_join_base(call, callee) {
            return self.entry_tmpdir(base, depth + 1);
        }
        call.arguments.is_empty() && self.node_tmpdir(callee)
    }

    fn entry_path_binding(&self, callee: &Expression<'a>) -> bool {
        let receiver = match callee {
            Expression::StaticMemberExpression(member) => member.object.get_inner_expression(),
            callee => callee,
        };
        let Expression::Identifier(id) = receiver else {
            return false;
        };
        self.binding_symbol(id).is_some_and(|symbol| {
            let declaration = self.semantic.scoping().symbol_declaration(symbol);
            match self.semantic.nodes().kind(declaration) {
                AstKind::ImportSpecifier(binding) => {
                    crate::module_facts::modules::name(&binding.imported) != "default"
                }
                AstKind::ImportNamespaceSpecifier(_) => true,
                _ => false,
            }
        })
    }

    fn entry_tmpdir_join_base<'b>(
        &mut self,
        call: &'b CallExpression<'a>,
        callee: &Expression<'a>,
    ) -> Option<&'b Expression<'a>> {
        if matches!(callee, Expression::StaticMemberExpression(member) if member.property.name != "join")
            || !self.node_path_helper(callee, "join", &call.arguments)
        {
            return None;
        }
        let (base, children) = call.arguments.split_first()?;
        let exact_children = children.iter().all(|argument| {
            let Some(Expression::StringLiteral(text)) = argument
                .as_expression()
                .map(Expression::get_inner_expression)
            else {
                return false;
            };
            let path = PathOrigin::literal(&crate::ast::js_literal(text));
            path.anchor == PathAnchor::Relative
                && !path.raw_parent_steps
                && !path.ambiguous_segments
                && !path.inexact_components
        });
        exact_children.then(|| base.as_expression()).flatten()
    }

    pub(super) fn node_tmpdir(&mut self, callee: &Expression<'a>) -> bool {
        let (id, namespace) = match callee {
            Expression::Identifier(id) => (id, false),
            Expression::StaticMemberExpression(member) if member.property.name == "tmpdir" => {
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
        let semantic = self.semantic;
        let declaration = semantic.scoping().symbol_declaration(symbol);
        let imported = match semantic.nodes().kind(declaration) {
            AstKind::ImportSpecifier(binding) if !namespace && !binding.import_kind.is_type() => {
                matches!(&binding.imported, ModuleExportName::IdentifierName(name) if name.name == "tmpdir")
            }
            AstKind::ImportNamespaceSpecifier(_) | AstKind::ImportDefaultSpecifier(_) => namespace,
            AstKind::VariableDeclarator(binding) if self.immutable_binding(symbol) => {
                let matched = match &binding.id {
                    BindingPattern::BindingIdentifier(_) => namespace,
                    BindingPattern::ObjectPattern(pattern) if !namespace => pattern.properties.iter().any(|property| {
                        !property.key.is_computed()
                            && crate::ast::property_key_name(&property.key).as_deref() == Some("tmpdir")
                            && matches!(&property.value, BindingPattern::BindingIdentifier(id) if id.symbol_id.get() == Some(symbol))
                    }),
                    _ => false,
                };
                return matched
                    && binding
                        .init
                        .as_ref()
                        .and_then(|init| self.global_require_source(init))
                        .is_some_and(|source| matches!(source.as_str(), "os" | "node:os"));
            }
            _ => false,
        };
        imported
            && matches!(semantic.nodes().parent_kind(declaration), AstKind::ImportDeclaration(import)
            if !import.import_kind.is_type() && matches!(crate::ast::js_literal(&import.source).as_ref(), "os" | "node:os"))
    }
}

impl PathOrigin {
    pub fn tmpdir(windows: bool) -> Self {
        Self {
            env: Some(if windows { "TEMP" } else { "TMPDIR" }.to_owned()),
            ..Self::anchored(PathAnchor::SharedTemp)
        }
    }
}
