use super::super::ast_nav::{lookup, Property};
use super::Writes;
use oxc_ast::{
    ast::{BindingPattern, Expression},
    AstKind,
};

impl Writes<'_, '_> {
    pub(super) fn primitive_property(
        &self,
        value: &Expression<'_>,
        symbol: super::SymbolId,
    ) -> bool {
        let Expression::StaticMemberExpression(member) = value.get_inner_expression() else {
            return false;
        };
        let Expression::Identifier(id) = member.object.get_inner_expression() else {
            return false;
        };
        let scope = self.semantic.scoping();
        // A second use can replace the value, including through an alias. Only
        // the argument itself and a direct default export keep this proof local.
        if !scope.symbol_redeclarations(symbol).is_empty()
            || !scope.get_resolved_references(symbol).all(|reference| {
                matches!(
                    self.semantic.nodes().parent_kind(reference.node_id()),
                    AstKind::ExportDefaultDeclaration(_)
                ) || matches!(self.semantic.nodes().kind(reference.node_id()),
                        AstKind::IdentifierReference(other) if other.span == id.span)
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
            lookup(object, &Default::default(), member.property.name.as_str()),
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
