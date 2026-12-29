use super::{Syntax, Value};
use oxc_ast::{
    ast::{BindingPattern, ComputedMemberExpression, Expression},
    AstKind,
};

impl Syntax<'_, '_> {
    pub(super) fn rest_item(&self, member: &ComputedMemberExpression<'_>) -> Option<Value> {
        let Expression::Identifier(id) = &member.object else {
            return None;
        };
        let symbol = self.symbol(id)?;
        let AstKind::FormalParameterRest(rest) = self.semantic.symbol_declaration(symbol).kind()
        else {
            return None;
        };
        if !matches!(rest.rest.argument, BindingPattern::BindingIdentifier(_)) {
            return None;
        }
        let Expression::NumericLiteral(index) = member.expression.get_inner_expression() else {
            return None;
        };
        if index.value.fract() != 0.0 || !(0.0..f64::from(u32::MAX)).contains(&index.value) {
            return None;
        }
        // A stable binding does not prevent array mutation. Allow only spreads
        // and indexed reads, so no alias or method can reorder the rest tuple.
        let nodes = self.semantic.nodes();
        self.semantic
            .symbol_references(symbol)
            .all(|reference| match nodes.parent_kind(reference.node_id()) {
                AstKind::SpreadElement(_) => true,
                AstKind::ComputedMemberExpression(access) => {
                    matches!(
                        access.expression.get_inner_expression(),
                        Expression::NumericLiteral(_)
                    )
                }
                _ => false,
            })
            .then_some(Value::RestItem(symbol, index.value as usize))
    }
}
