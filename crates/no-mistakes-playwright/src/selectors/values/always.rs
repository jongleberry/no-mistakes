use oxc_ast::AstKind;
use oxc_semantic::Semantic;
use oxc_span::GetSpan;
use oxc_syntax::node::NodeId;
use oxc_syntax::symbol::SymbolId;

/// Whether a write happens each time the declaring scope runs: its statement
/// stands directly there. `if`, `switch`, `try`, a loop with its head, a nested
/// function, a destructuring default and `??=`, `||=` or `&&=` make it
/// conditional.
pub(super) fn always_runs(semantic: &Semantic<'_>, symbol: SymbolId, write: NodeId) -> bool {
    let nodes = semantic.nodes();
    let mut node = write;
    loop {
        let parent = nodes.parent_id(node);
        let span = nodes.kind(node).span();
        match nodes.kind(parent) {
            AstKind::AssignmentExpression(assignment) if assignment.operator.is_logical() => {
                return false;
            }
            // `[a = (name = x)] = list` writes only when the list has no value.
            AstKind::AssignmentTargetWithDefault(target) if target.init.span() == span => {
                return false;
            }
            AstKind::AssignmentTargetPropertyIdentifier(target)
                if target.init.as_ref().is_some_and(|init| init.span() == span) =>
            {
                return false;
            }
            AstKind::AssignmentExpression(_)
            | AstKind::UpdateExpression(_)
            | AstKind::ArrayAssignmentTarget(_)
            | AstKind::ObjectAssignmentTarget(_)
            | AstKind::AssignmentTargetRest(_)
            | AstKind::AssignmentTargetWithDefault(_)
            | AstKind::AssignmentTargetPropertyIdentifier(_)
            | AstKind::AssignmentTargetPropertyProperty(_)
            | AstKind::SequenceExpression(_)
            | AstKind::ParenthesizedExpression(_) => node = parent,
            AstKind::ExpressionStatement(_) => {
                return stands_in_scope(semantic, symbol, parent);
            }
            _ => return false,
        }
    }
}

fn stands_in_scope(semantic: &Semantic<'_>, symbol: SymbolId, statement: NodeId) -> bool {
    let nodes = semantic.nodes();
    let mut parent = nodes.parent_id(statement);
    match nodes.kind(parent) {
        // A function's scope belongs to the function, not to its body.
        AstKind::FunctionBody(_) => parent = nodes.parent_id(parent),
        AstKind::Program(_) | AstKind::BlockStatement(_) | AstKind::StaticBlock(_) => {}
        _ => return false,
    }
    let scoping = semantic.scoping();
    parent == scoping.get_node_id(scoping.symbol_scope_id(symbol))
}
