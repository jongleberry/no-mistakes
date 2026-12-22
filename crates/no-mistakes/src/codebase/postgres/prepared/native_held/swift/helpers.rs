//! Shared Swift AST query and top-level lowering helpers.
use super::super::model::StmtIr;
use super::stmts;
use super::types::call_arg_nodes;
use super::SwiftCtx;
use tree_sitter::Node;

pub(crate) fn find_child<'a>(node: Node<'a>, kind: &str) -> Option<Node<'a>> {
    let mut cur = node.walk();
    let found = node.named_children(&mut cur).find(|c| c.kind() == kind);
    found
}

pub(crate) fn find_descendant<'a>(node: Node<'a>, kind: &str) -> Option<Node<'a>> {
    let mut stack = vec![node];
    while let Some(cur_node) = stack.pop() {
        if cur_node.kind() == kind {
            return Some(cur_node);
        }
        let base = stack.len();
        let mut cur = cur_node.walk();
        stack.extend(cur_node.named_children(&mut cur));
        stack[base..].reverse();
    }
    None
}

pub(super) fn find_call_closure<'a>(expr: Node<'a>) -> Option<Node<'a>> {
    fn unwrap<'a>(n: Node<'a>) -> Option<Node<'a>> {
        match n.kind() {
            "lambda_literal" => Some(n),
            "annotated_lambda" => find_child(n, "lambda_literal"),
            _ => None,
        }
    }
    find_child(expr, "call_suffix")
        .and_then(|s| {
            find_child(s, "lambda_literal")
                .or_else(|| find_child(s, "annotated_lambda").and_then(unwrap))
        })
        .or_else(|| call_arg_nodes(expr).into_iter().find_map(unwrap))
}

pub(super) fn lower_top_items(
    items: Vec<Node<'_>>,
    ctx: &mut SwiftCtx<'_>,
) -> (Vec<StmtIr>, Vec<StmtIr>) {
    let (mut init, mut body) = (Vec::new(), Vec::new());
    for item in items {
        if item.kind() == "property_declaration" {
            let mut tmp = Vec::new();
            stmts::extract_property(item, ctx, &mut tmp);
            init.extend(
                tmp.iter()
                    .filter(|s| {
                        matches!(
                            s,
                            StmtIr::NewPool { .. }
                                | StmtIr::OpaquePool { .. }
                                | StmtIr::NonPool { .. }
                                | StmtIr::Copy { .. }
                        )
                    })
                    .cloned(),
            );
            body.extend(tmp);
        } else {
            stmts::extract_stmt_pub(item, ctx, &mut body);
        }
    }
    (init, body)
}
