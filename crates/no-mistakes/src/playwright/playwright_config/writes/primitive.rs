use super::super::ast_nav::{lookup, Property};
use super::targets::Target;
use super::{Mutation, SymbolId, Writes};
use oxc_ast::{
    ast::{BindingPattern, Expression},
    AstKind,
};
use oxc_span::Span;

impl Writes<'_, '_> {
    pub(super) fn check_generator_reads(&mut self, profile: Option<&str>) {
        let reads = std::mem::take(&mut self.generator_reads);
        for (id_span, prop, argument) in reads {
            if !self.primitive_property(id_span, &prop, argument.symbol) {
                self.pending.push((argument.unwrapped(), Mutation::Call));
            }
        }
        if !self.pending.is_empty() {
            self.invalidate(profile);
        }
    }

    fn is_terminal_export(&self, node_id: oxc_semantic::NodeId) -> bool {
        let nodes = self.semantic.nodes();
        match nodes.parent_kind(node_id) {
            AstKind::ExportDefaultDeclaration(_) => true,
            AstKind::CallExpression(call)
                if call.arguments.len() == 1
                    && matches!(
                        nodes.ancestor_kinds(node_id).nth(1),
                        Some(AstKind::ExportDefaultDeclaration(_))
                    )
                    && self.config_wrapper(call.callee.get_inner_expression()) =>
            {
                matches!(
                    (nodes.kind(node_id), call.arguments[0].as_expression()),
                    (
                        AstKind::IdentifierReference(id),
                        Some(Expression::Identifier(arg)),
                    ) if id.span == arg.span
                )
            }
            _ => false,
        }
    }

    fn primitive_property(&self, id_span: Span, prop: &str, symbol: SymbolId) -> bool {
        let scope = self.semantic.scoping();
        // A second use can replace the value, including through an alias. Only
        // the argument itself and a direct default export or verified terminal
        // single-argument defineConfig export keep this proof local.
        if !scope.symbol_redeclarations(symbol).is_empty()
            || !scope.get_resolved_references(symbol).all(|reference| {
                self.is_terminal_export(reference.node_id())
                    || matches!(
                        self.semantic.nodes().kind(reference.node_id()),
                        AstKind::IdentifierReference(other) if other.span == id.span
                    )
            })
        {
            return false;
        }
        let object = match self.semantic.symbol_declaration(symbol).kind() {
            AstKind::VariableDeclarator(decl)
                if matches!(decl.id, BindingPattern::BindingIdentifier(_)) =>
            {
                decl.init.as_ref().map(Expression::get_inner_expression)
            }
            _ => None,
        };
        let Some(Expression::ObjectExpression(object)) = object else {
            return false;
        };
        matches!(
            lookup(object, &Default::default(), prop),
            Property::Value(property, _) if matches!(
                property.value.get_inner_expression(),
                Expression::StringLiteral(_)
                    | Expression::BooleanLiteral(_)
                    | Expression::NumericLiteral(_)
                    | Expression::NullLiteral(_)
                    | Expression::BigIntLiteral(_)
            )
        )
    }
}

pub(super) fn static_member_property(value: &Expression<'_>) -> Option<(Span, String)> {
    let Expression::StaticMemberExpression(member) = value.get_inner_expression() else {
        return None;
    };
    let Expression::Identifier(id) = member.object.get_inner_expression() else {
        return None;
    };
    Some((id.span, member.property.name.to_string()))
}
