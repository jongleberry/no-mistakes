use oxc_ast::ast::Expression;
use oxc_ast::AstKind;
use oxc_semantic::Semantic;
use oxc_span::GetSpan;
use oxc_syntax::node::NodeId;
use oxc_syntax::operator::{AssignmentOperator, UnaryOperator};
use oxc_syntax::symbol::SymbolId;

/// The right side of every write to the name, or `None` when a write is not a
/// plain or logical assignment (`++`, `+=`, destructuring, a loop head).
pub(super) fn assignments<'a>(
    semantic: &Semantic<'a>,
    symbol: SymbolId,
) -> Option<Vec<&'a Expression<'a>>> {
    semantic
        .symbol_references(symbol)
        .filter(|reference| reference.is_write())
        .map(|reference| {
            let node = reference.node_id();
            let target = semantic.nodes().kind(node).span();
            match semantic.nodes().parent_kind(node) {
                AstKind::AssignmentExpression(assignment)
                    if assignment.left.span() == target
                        && matches!(
                            assignment.operator,
                            AssignmentOperator::Assign
                                | AssignmentOperator::LogicalOr
                                | AssignmentOperator::LogicalAnd
                                | AssignmentOperator::LogicalNullish
                        ) =>
                {
                    Some(&assignment.right)
                }
                _ => None,
            }
        })
        .collect()
}

/// `let id = null` and `id = undefined` add no string and hide none.
pub(super) fn is_no_value(expression: &Expression<'_>) -> bool {
    matches!(expression, Expression::NullLiteral(_))
        || matches!(expression, Expression::Identifier(id) if id.name == "undefined")
}

pub(super) fn is_rebound(semantic: &Semantic<'_>, symbol: SymbolId) -> bool {
    semantic
        .symbol_references(symbol)
        .any(|reference| reference.is_write())
}

/// `name.key = ...`, `delete name.key`, `name[key]++` or `Object.assign(name, ...)`.
pub(super) fn has_member_write(semantic: &Semantic<'_>, symbol: SymbolId) -> bool {
    semantic
        .symbol_references(symbol)
        .any(|reference| writes_member(semantic, reference.node_id()))
}

fn writes_member(semantic: &Semantic<'_>, reference: NodeId) -> bool {
    let nodes = semantic.nodes();
    let mut node = reference;
    loop {
        let span = nodes.kind(node).span();
        let is_object = match nodes.parent_kind(node) {
            AstKind::StaticMemberExpression(member) => member.object.span() == span,
            AstKind::ComputedMemberExpression(member) => member.object.span() == span,
            AstKind::TSAsExpression(_)
            | AstKind::TSNonNullExpression(_)
            | AstKind::ParenthesizedExpression(_) => true,
            _ => false,
        };
        if !is_object {
            break;
        }
        node = nodes.parent_id(node);
    }
    let span = nodes.kind(node).span();
    if node == reference {
        return matches!(
            nodes.parent_kind(node),
            AstKind::CallExpression(call)
                if call.callee.is_specific_member_access("Object", "assign")
                    && call.arguments.first().is_some_and(|first| first.span() == span)
        );
    }
    match nodes.parent_kind(node) {
        AstKind::AssignmentExpression(assignment) => assignment.left.span() == span,
        AstKind::UnaryExpression(unary) => unary.operator == UnaryOperator::Delete,
        AstKind::UpdateExpression(_)
        | AstKind::ArrayAssignmentTarget(_)
        | AstKind::AssignmentTargetWithDefault(_)
        | AstKind::AssignmentTargetRest(_)
        | AstKind::AssignmentTargetPropertyProperty(_) => true,
        _ => false,
    }
}
