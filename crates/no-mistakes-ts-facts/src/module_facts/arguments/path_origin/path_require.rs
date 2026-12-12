//! Require bindings and safe use of the mutable Node path object.
use super::Projector;
use oxc_ast::{ast::*, AstKind};
use oxc_semantic::SymbolId;
use oxc_span::GetSpan;

impl<'a> Projector<'a, '_> {
    pub(super) fn required_path_helper(
        &mut self,
        id: &IdentifierReference<'a>,
        symbol: SymbolId,
        namespace: bool,
        name: &str,
    ) -> bool {
        if !matches!(name, "join" | "resolve") || !self.immutable_binding(symbol) {
            return false;
        }
        let declaration = self.semantic.scoping().symbol_declaration(symbol);
        let AstKind::VariableDeclarator(binding) = self.semantic.nodes().kind(declaration) else {
            return false;
        };
        if id.span.start < binding.span.end
            || !binding
                .init
                .as_ref()
                .and_then(|init| self.global_require_source(init))
                .is_some_and(|module| matches!(module.as_str(), "path" | "node:path"))
        {
            return false;
        }
        match &binding.id {
            BindingPattern::BindingIdentifier(_) => namespace && self.path_object_calls_only(symbol),
            BindingPattern::ObjectPattern(pattern) if !namespace => pattern.properties.iter().any(|property| {
                !property.key.is_computed()
                    && crate::ast::property_key_name(&property.key).as_deref() == Some(name)
                    && matches!(&property.value, BindingPattern::BindingIdentifier(local) if local.symbol_id.get() == Some(symbol))
            }),
            _ => false,
        }
    }

    pub(super) fn path_object_calls_only(&self, symbol: SymbolId) -> bool {
        let semantic = self.semantic;
        !self.exported.contains(&symbol.index())
            && semantic.scoping().get_resolved_references(symbol).all(|reference| {
                let member = semantic.nodes().parent_id(reference.node_id());
                let AstKind::StaticMemberExpression(access) = semantic.nodes().kind(member) else {
                    return false;
                };
                if matches!(access.property.name.as_str(), "sep" | "delimiter") {
                    return !super::member_mutations::member_assignment_target(semantic.nodes(), member);
                }
                matches!(access.property.name.as_str(),
                    "basename" | "dirname" | "extname" | "format" | "isAbsolute" | "join"
                        | "normalize" | "parse" | "relative" | "resolve" | "toNamespacedPath")
                    && matches!(semantic.nodes().parent_kind(member),
                        AstKind::CallExpression(call) if call.callee.get_inner_expression().span() == access.span)
            })
    }
}
