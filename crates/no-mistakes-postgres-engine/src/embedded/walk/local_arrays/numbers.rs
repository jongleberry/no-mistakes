//! Expressions that print a whole number wherever the query runs, such as the
//! position `values.push(id)` returns.
use super::handle_syntax::is_const;
use no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers;
use oxc_ast::ast::{
    BinaryOperator, BindingPattern, Expression, IdentifierReference, TSType, TSTypeName,
    TSTypeOperatorOperator, VariableDeclarator,
};
use oxc_ast::AstKind;
use oxc_semantic::{NodeId, Semantic};

pub(super) fn whole(semantic: &Semantic<'_>, expr: &Expression<'_>, depth: u8) -> bool {
    let Some(depth) = depth.checked_sub(1) else {
        return false;
    };
    match unwrap_ts_wrappers(expr) {
        Expression::NumericLiteral(number) => {
            number.value.fract() == 0.0 && number.value.abs() < 1e6
        }
        // A negative result is a syntax error in PostgreSQL, never other SQL.
        Expression::BinaryExpression(sum) => {
            matches!(
                sum.operator,
                BinaryOperator::Addition | BinaryOperator::Subtraction
            ) && whole(semantic, &sum.left, depth)
                && whole(semantic, &sum.right, depth)
        }
        Expression::CallExpression(call) => {
            !call.optional
                && matches!(unwrap_ts_wrappers(&call.callee), Expression::StaticMemberExpression(member)
                    if !member.optional && member.property.name == "push" && array(semantic, &member.object))
        }
        Expression::StaticMemberExpression(member) => {
            !member.optional && member.property.name == "length" && array(semantic, &member.object)
        }
        Expression::Identifier(name) => declaration(semantic, name)
            .and_then(|node| constant(semantic, node))
            .and_then(|constant| constant.init.as_ref())
            .is_some_and(|init| whole(semantic, init, depth)),
        _ => false,
    }
}

pub(super) fn declaration(
    semantic: &Semantic<'_>,
    name: &IdentifierReference<'_>,
) -> Option<NodeId> {
    let scoping = semantic.scoping();
    let symbol = scoping
        .get_reference(name.reference_id.get()?)
        .symbol_id()?;
    Some(scoping.symbol_declaration(symbol))
}

fn constant<'s>(semantic: &'s Semantic<'_>, node: NodeId) -> Option<&'s VariableDeclarator<'s>> {
    let AstKind::VariableDeclarator(declarator) = semantic.nodes().kind(node) else {
        return None;
    };
    (is_const(semantic, node) && matches!(declarator.id, BindingPattern::BindingIdentifier(_)))
        .then_some(declarator)
}

/// A name declared as an array: a `const` array literal, or an array type on
/// a variable or a parameter. Any other object can have its own `push`.
pub(super) fn array(semantic: &Semantic<'_>, object: &Expression<'_>) -> bool {
    let Expression::Identifier(name) = unwrap_ts_wrappers(object) else {
        return false;
    };
    let Some(node) = declaration(semantic, name) else {
        return false;
    };
    let (pattern, annotation) = match semantic.nodes().kind(node) {
        AstKind::VariableDeclarator(variable) => (&variable.id, &variable.type_annotation),
        AstKind::FormalParameter(parameter) => (&parameter.pattern, &parameter.type_annotation),
        _ => return false,
    };
    if !matches!(pattern, BindingPattern::BindingIdentifier(_)) {
        return false;
    }
    match annotation {
        Some(annotation) => array_type(&annotation.type_annotation),
        None => constant(semantic, node)
            .and_then(|constant| constant.init.as_ref())
            .is_some_and(|init| matches!(unwrap_ts_wrappers(init), Expression::ArrayExpression(_))),
    }
}

fn array_type(annotation: &TSType<'_>) -> bool {
    match annotation {
        TSType::TSArrayType(_) | TSType::TSTupleType(_) => true,
        TSType::TSTypeOperatorType(operator) => {
            operator.operator == TSTypeOperatorOperator::Readonly
                && array_type(&operator.type_annotation)
        }
        TSType::TSTypeReference(reference) => matches!(
            &reference.type_name,
            TSTypeName::IdentifierReference(name)
                if matches!(name.name.as_str(), "Array" | "ReadonlyArray")
        ),
        _ => false,
    }
}
