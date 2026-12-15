use super::module_path;
use oxc_ast::{
    ast::{BindingPattern, Expression},
    AstKind,
};
use oxc_semantic::Semantic;
use oxc_span::{GetSpan, Span};
use std::collections::HashSet;

pub(in super::super) fn static_property_name<'s, 'a: 's>(
    semantic: &'s Semantic<'a>,
    mut expression: &'s Expression<'a>,
) -> Option<String> {
    let mut seen = HashSet::new();
    let scoping = semantic.scoping();
    loop {
        if let Some(name) = module_path(expression) {
            return Some(name);
        }
        let Expression::Identifier(id) = expression.get_inner_expression() else {
            return None;
        };
        let symbol = scoping.get_reference(id.reference_id()).symbol_id()?;
        if !seen.insert(symbol)
            || !scoping.symbol_flags(symbol).is_const_variable()
            || !scoping.symbol_redeclarations(symbol).is_empty()
            || scoping
                .get_resolved_references(symbol)
                .any(|reference| reference.is_write())
        {
            return None;
        }
        let AstKind::VariableDeclarator(variable) =
            semantic.nodes().kind(scoping.symbol_declaration(symbol))
        else {
            return None;
        };
        if id.span.start < variable.span.end
            || !matches!(
                &variable.id,
                BindingPattern::BindingIdentifier(binding) if binding.symbol_id.get() == Some(symbol)
            )
        {
            return None;
        }
        expression = variable.init.as_ref()?;
    }
}

pub(in super::super) fn inner_loader_span(expression: &Expression<'_>) -> Span {
    match expression.get_inner_expression() {
        Expression::ChainExpression(chain) => chain.expression.span(),
        other => other.span(),
    }
}
