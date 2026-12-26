use super::{escapes, member_key, writes_member};
use oxc_ast::AstKind;
use oxc_semantic::Semantic;
use oxc_span::GetSpan;
use oxc_syntax::node::NodeId;
use oxc_syntax::symbol::SymbolId;

/// A namespace member is itself an exported object. Inspect that member
/// as the receiver, so passing `maps.ids` to a mutator counts as an escape.
/// An unknown key or an escaped namespace may expose any map in this module.
pub(in super::super) fn collect(
    semantic: &Semantic<'_>,
    symbol: SymbolId,
    changed: &mut Vec<Option<String>>,
) {
    for reference in semantic.symbol_references(symbol) {
        if reference.is_type() {
            continue;
        }
        let node = reference.node_id();
        if let Some(receiver) = member(semantic, node) {
            if writes_member(semantic, receiver) || escapes::object(semantic, receiver) {
                changed.push(member_key(semantic, node));
            }
        } else {
            changed.push(None);
        }
    }
}

fn member(semantic: &Semantic<'_>, mut node: NodeId) -> Option<NodeId> {
    let nodes = semantic.nodes();
    loop {
        let span = nodes.kind(node).span();
        match nodes.parent_kind(node) {
            AstKind::TSAsExpression(_)
            | AstKind::TSSatisfiesExpression(_)
            | AstKind::TSNonNullExpression(_)
            | AstKind::TSTypeAssertion(_)
            | AstKind::ParenthesizedExpression(_) => node = nodes.parent_id(node),
            AstKind::StaticMemberExpression(access) if access.object.span() == span => {
                return Some(nodes.parent_id(node));
            }
            AstKind::ComputedMemberExpression(access) if access.object.span() == span => {
                return Some(nodes.parent_id(node));
            }
            _ => return None,
        }
    }
}
