use oxc_ast::{
    ast::{BinaryOperator, CallExpression, Expression, UnaryOperator},
    AstKind,
};
use oxc_semantic::{AstNodes, NodeId, Semantic};
use oxc_span::GetSpan;

pub(super) fn spread_is_current(semantic: &Semantic<'_>, node: NodeId, offset: u32) -> bool {
    matches!(semantic.nodes().parent_kind(node), AstKind::CallExpression(call) if call.span.start == offset)
}

pub(super) fn slot_read_safe(semantic: &Semantic<'_>, node: NodeId) -> bool {
    let nodes = semantic.nodes();
    let span = nodes.kind(node).span();
    match nodes.parent_kind(node) {
        AstKind::BinaryExpression(binary) => matches!(
            binary.operator,
            BinaryOperator::StrictEquality | BinaryOperator::StrictInequality
        ),
        AstKind::IfStatement(statement) => statement.test.span() == span,
        AstKind::ConditionalExpression(expression) => expression.test.span() == span,
        AstKind::UnaryExpression(unary) => unary.operator == UnaryOperator::LogicalNot,
        AstKind::CallExpression(call) => known_path_read(semantic, call),
        _ => false,
    }
}

fn known_path_read(semantic: &Semantic<'_>, call: &CallExpression<'_>) -> bool {
    let Expression::Identifier(id) = call.callee.get_inner_expression() else {
        return false;
    };
    if id.name != "resolve" {
        return false;
    }
    let Some(symbol) = id
        .reference_id
        .get()
        .and_then(|reference| semantic.scoping().get_reference(reference).symbol_id())
    else {
        return false;
    };
    let declaration = semantic.scoping().symbol_declaration(symbol);
    if !matches!(semantic.nodes().kind(declaration), AstKind::ImportSpecifier(specifier) if specifier.imported.name() == "resolve" && !specifier.import_kind.is_type())
    {
        return false;
    }
    semantic.nodes().ancestors(declaration).any(|node| {
        matches!(node.kind(), AstKind::ImportDeclaration(import)
            if matches!(import.source.value.as_str(), Some("node:path" | "path")))
    })
}

pub(super) fn later_write_repeats(semantic: &Semantic<'_>, node: NodeId, offset: u32) -> bool {
    let nodes = semantic.nodes();
    if nodes.kind(nodes.parent_id(node)).span().end < offset {
        return false;
    }
    nodes.ancestors(node).any(|ancestor| {
        matches!(
            ancestor.kind(),
            AstKind::ForStatement(_)
                | AstKind::ForInStatement(_)
                | AstKind::ForOfStatement(_)
                | AstKind::WhileStatement(_)
                | AstKind::DoWhileStatement(_)
        ) && ancestor.kind().span().start <= offset
            && offset < ancestor.kind().span().end
    })
}

pub(super) fn direct_call_block(nodes: &AstNodes<'_>, spread: NodeId) -> Option<NodeId> {
    let statement = nodes.parent_id(nodes.parent_id(spread));
    if !matches!(
        nodes.kind(statement),
        AstKind::ExpressionStatement(_) | AstKind::ReturnStatement(_)
    ) {
        return None;
    }
    let block = nodes.parent_id(statement);
    matches!(nodes.kind(block), AstKind::BlockStatement(_)).then_some(block)
}

pub(super) fn write_dominates(
    nodes: &AstNodes<'_>,
    node: NodeId,
    owner: NodeId,
    forwarding_block: Option<NodeId>,
) -> bool {
    let parent = nodes.parent_id(node);
    if !matches!(nodes.kind(parent), AstKind::ExpressionStatement(_)) {
        return false;
    }
    let mut current = nodes.parent_id(parent);
    loop {
        match nodes.kind(current) {
            AstKind::FunctionBody(_) => return nodes.parent_id(current) == owner,
            AstKind::BlockStatement(_) if Some(current) == forwarding_block => return true,
            AstKind::BlockStatement(_) => current = nodes.parent_id(current),
            _ => return false,
        }
    }
}
