use oxc_ast::AstKind;
use oxc_semantic::{NodeId, Semantic, SymbolId};
use oxc_span::GetSpan;

// An alias or a function receiving the object can replace its require method.
// Passing a property value does not expose the receiver itself.
pub(super) fn may_replace_member(semantic: &Semantic<'_>, symbol: SymbolId) -> bool {
    let nodes = semantic.nodes();
    semantic
        .scoping()
        .get_resolved_references(symbol)
        .any(|reference| may_write_or_escape(nodes, reference.node_id()))
}

fn may_write_or_escape(nodes: &oxc_semantic::AstNodes<'_>, mut node: NodeId) -> bool {
    let mut receiver = true;
    loop {
        let parent = nodes.parent_id(node);
        match nodes.kind(parent) {
            AstKind::StaticMemberExpression(_) | AstKind::ComputedMemberExpression(_) => {
                receiver = false;
                node = parent;
            }
            AstKind::CallExpression(_) | AstKind::VariableDeclarator(_) => return receiver,
            AstKind::ParenthesizedExpression(_)
            | AstKind::TSAsExpression(_)
            | AstKind::TSSatisfiesExpression(_)
            | AstKind::TSNonNullExpression(_)
            | AstKind::TSTypeAssertion(_) => node = parent,
            AstKind::AssignmentExpression(assign) => {
                return assign.left.span() == nodes.kind(node).span();
            }
            AstKind::UpdateExpression(_)
            | AstKind::ForInStatement(_)
            | AstKind::ForOfStatement(_) => return true,
            _ => return false,
        }
    }
}
