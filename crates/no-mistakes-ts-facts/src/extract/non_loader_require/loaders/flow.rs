//! Straight-line control-flow checks for reassigned `require` targets.
use oxc_ast::AstKind;
use oxc_semantic::{NodeId, Semantic};
use oxc_span::GetSpan;

pub(super) fn straight_line_loader(
    semantic: &Semantic<'_>,
    decl_node: NodeId,
    call_node: NodeId,
    writes: &[(NodeId, bool)],
) -> bool {
    let Some(container) = decl_container(semantic, decl_node) else {
        return false;
    };
    if !call_in_straight_line(semantic, call_node, container) {
        return false;
    }
    let nodes = semantic.nodes();
    let call_start = nodes.kind(call_node).span().start;
    let mut last_prior: Option<(u32, bool)> = None;
    for &(assign_id, is_loader) in writes {
        let stmt = nodes.parent_id(assign_id);
        let direct = matches!(nodes.kind(stmt), AstKind::ExpressionStatement(_))
            && nodes.parent_id(stmt) == container;
        if direct {
            let end = nodes.kind(assign_id).span().end;
            if end <= call_start && last_prior.is_none_or(|(prev, _)| end > prev) {
                last_prior = Some((end, is_loader));
            }
        } else if !is_loader {
            return false;
        }
    }
    last_prior.is_some_and(|(_, ok)| ok)
}

fn decl_container(semantic: &Semantic<'_>, decl_node: NodeId) -> Option<NodeId> {
    let nodes = semantic.nodes();
    let var_decl = nodes.parent_id(decl_node);
    if !matches!(nodes.kind(var_decl), AstKind::VariableDeclaration(_)) {
        return None;
    }
    let mut parent = nodes.parent_id(var_decl);
    if matches!(
        nodes.kind(parent),
        AstKind::ExportNamedDeclaration(_) | AstKind::ExportDeclaration(_)
    ) {
        parent = nodes.parent_id(parent);
    }
    matches!(
        nodes.kind(parent),
        AstKind::Program(_) | AstKind::FunctionBody(_) | AstKind::BlockStatement(_)
    )
    .then_some(parent)
}

fn call_in_straight_line(semantic: &Semantic<'_>, call_node: NodeId, container: NodeId) -> bool {
    for anc in semantic.nodes().ancestors(call_node) {
        if anc.id() == container {
            return true;
        }
        if matches!(
            anc.kind(),
            AstKind::Function(_)
                | AstKind::ArrowFunctionExpression(_)
                | AstKind::ForStatement(_)
                | AstKind::ForInStatement(_)
                | AstKind::ForOfStatement(_)
                | AstKind::WhileStatement(_)
                | AstKind::DoWhileStatement(_)
                | AstKind::SwitchStatement(_)
                | AstKind::TryStatement(_)
        ) {
            return false;
        }
    }
    false
}
