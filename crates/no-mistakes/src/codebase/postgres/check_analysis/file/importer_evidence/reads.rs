//! The uses of an imported literal list that cannot hand out a row or write
//! one: `.length`, `list[i].field`, and a field-only iteration callback.

use oxc_ast::ast::{BindingIdentifier, BindingPattern, Expression, UnaryOperator};
use oxc_ast::AstKind;
use oxc_semantic::{NodeId, Semantic, SymbolId};
use oxc_span::GetSpan;

/// Methods whose result holds only what the callback returns, or nothing.
const METHODS: [&str; 5] = ["every", "findIndex", "forEach", "map", "some"];

pub(super) fn only_reads(semantic: &Semantic<'_>, binding: &BindingIdentifier<'_>) -> bool {
    let Some(symbol) = binding.symbol_id.get() else {
        return false;
    };
    references(semantic, symbol).all(|node| {
        let (id, parent) = parent(semantic, node);
        match parent {
            AstKind::StaticMemberExpression(member) => {
                (member.property.name == "length" && only_evaluated(semantic, id))
                    || (METHODS.contains(&member.property.name.as_str())
                        && field_callback(semantic, id))
            }
            AstKind::ComputedMemberExpression(member) => {
                member.object.span() == semantic.nodes().kind(node).span()
                    && reads_field(semantic, id)
            }
            _ => false,
        }
    })
}

/// Value references only: `typeof list` in a type cannot write.
fn references<'s>(
    semantic: &'s Semantic<'_>,
    symbol: SymbolId,
) -> impl Iterator<Item = NodeId> + 's {
    semantic
        .scoping()
        .get_resolved_references(symbol)
        .filter(|reference| !reference.is_type())
        .map(|reference| reference.node_id())
}

/// The nearest ancestor that is not a wrapper with no effect on the value.
/// A cast is not skipped, so it refuses.
fn parent<'a>(semantic: &Semantic<'a>, mut node: NodeId) -> (NodeId, AstKind<'a>) {
    loop {
        node = semantic.nodes().parent_id(node);
        match semantic.nodes().kind(node) {
            AstKind::ParenthesizedExpression(_)
            | AstKind::TSNonNullExpression(_)
            | AstKind::TSSatisfiesExpression(_)
            | AstKind::ChainExpression(_) => {}
            kind => return (node, kind),
        }
    }
}

/// `row.field`, evaluated only: the value is a string, so it shares nothing.
fn reads_field(semantic: &Semantic<'_>, row: NodeId) -> bool {
    let (field, kind) = parent(semantic, row);
    matches!(kind, AstKind::StaticMemberExpression(_)) && only_evaluated(semantic, field)
}

/// Whether the member at `node` is not written, deleted or called. A cast does
/// not change what a target writes to, so this looks through every TS wrapper.
/// A called member may be an inherited method that returns the row.
fn only_evaluated(semantic: &Semantic<'_>, mut node: NodeId) -> bool {
    let kind = loop {
        match semantic.nodes().parent_kind(node) {
            AstKind::ParenthesizedExpression(_)
            | AstKind::TSNonNullExpression(_)
            | AstKind::TSSatisfiesExpression(_)
            | AstKind::TSAsExpression(_)
            | AstKind::TSTypeAssertion(_)
            | AstKind::TSInstantiationExpression(_)
            | AstKind::ChainExpression(_) => node = semantic.nodes().parent_id(node),
            kind => break kind,
        }
    };
    let span = semantic.nodes().kind(node).span();
    match kind {
        AstKind::UpdateExpression(_)
        | AstKind::ArrayAssignmentTarget(_)
        | AstKind::AssignmentTargetRest(_)
        | AstKind::AssignmentTargetWithDefault(_)
        | AstKind::AssignmentTargetPropertyProperty(_)
        | AstKind::ObjectAssignmentTarget(_) => false,
        AstKind::AssignmentExpression(assign) => assign.left.span() != span,
        AstKind::ForOfStatement(stmt) => stmt.left.span() != span,
        AstKind::ForInStatement(stmt) => stmt.left.span() != span,
        AstKind::UnaryExpression(unary) => unary.operator != UnaryOperator::Delete,
        AstKind::CallExpression(call) => call.callee.span() != span,
        AstKind::TaggedTemplateExpression(tagged) => tagged.tag.span() != span,
        _ => true,
    }
}

/// `list.map(row => row.field)`: the one argument is an inline arrow taking the
/// row, and every use of the row reads a field.
fn field_callback(semantic: &Semantic<'_>, member: NodeId) -> bool {
    let AstKind::CallExpression(call) = parent(semantic, member).1 else {
        return false;
    };
    let [argument] = call.arguments.as_slice() else {
        return false;
    };
    let Some(Expression::ArrowFunctionExpression(arrow)) = argument.as_expression() else {
        return false;
    };
    let [param] = arrow.params.items.as_slice() else {
        return false;
    };
    let BindingPattern::BindingIdentifier(row) = &param.pattern else {
        return false;
    };
    arrow.params.rest.is_none()
        && row.symbol_id.get().is_some_and(|symbol| {
            references(semantic, symbol).all(|node| reads_field(semantic, node))
        })
}
