//! `const filters = ['a']; if (b) filters.push('b'); filters.join(' AND ')`.
//! A list qualifies when nothing but its own function's pushes and joins can
//! see it, so the walk can follow its text in execution order.
use super::handle_syntax::{frame, member_of, parent};
use super::length;
use no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers;
use oxc_ast::ast::{BindingIdentifier, CallExpression, Expression, VariableDeclarator};
use oxc_ast::AstKind;
use oxc_semantic::{NodeId, Semantic};
use oxc_span::{GetSpan, Span};

pub(super) struct List {
    pub(super) separator: String,
    pub(super) pushes: Vec<Span>,
    pub(super) joins: Vec<Span>,
    pub(super) lengths: Vec<Span>,
}

pub(super) fn list(
    semantic: &Semantic<'_>,
    declarator: NodeId,
    declaration: &VariableDeclarator<'_>,
    name: &BindingIdentifier<'_>,
) -> Option<List> {
    let Expression::ArrayExpression(array) = unwrap_ts_wrappers(declaration.init.as_ref()?) else {
        return None;
    };
    let home = frame(semantic, declarator);
    let in_function = matches!(
        semantic.nodes().kind(home),
        AstKind::Function(_) | AstKind::ArrowFunctionExpression(_)
    );
    // A spread or a hole adds items this list does not spell out.
    if !in_function || !array.elements.iter().all(|item| item.is_expression()) {
        return None;
    }
    let mut separator: Option<String> = None;
    let (mut pushes, mut joins, mut lengths) = (Vec::new(), Vec::new(), Vec::new());
    for reference in semantic
        .scoping()
        .get_resolved_references(name.symbol_id.get()?)
    {
        let node = reference.node_id();
        // A nested function runs at a time this walk does not know.
        if frame(semantic, node) != home {
            return None;
        }
        if let Some(read) = length::read(semantic, node) {
            lengths.push(read);
            continue;
        }
        let (called, method, call) = method_call(semantic, node)?;
        match method.as_str() {
            "push" if runs_once_as_statement(semantic, called, home) => {
                if call.arguments.iter().any(|argument| argument.is_spread()) {
                    return None;
                }
                pushes.push(call.span);
            }
            "join" => {
                let text = literal_separator(call)?;
                if separator.get_or_insert_with(|| text.clone()) != &text {
                    return None;
                }
                joins.push(call.span);
            }
            _ => return None,
        }
    }
    Some(List {
        separator: separator?,
        pushes,
        joins,
        lengths,
    })
}

/// The call `array.method(…)` whose receiver is the reference `node`.
pub(super) fn method_call<'s>(
    semantic: &'s Semantic<'_>,
    node: NodeId,
) -> Option<(NodeId, String, &'s CallExpression<'s>)> {
    let (member, method) = member_of(semantic, node)?;
    let (above, callee) = parent(semantic, member);
    let AstKind::CallExpression(call) = semantic.nodes().kind(above) else {
        return None;
    };
    let plain = !call.optional
        && call.callee.span() == callee
        && matches!(unwrap_ts_wrappers(&call.callee), Expression::StaticMemberExpression(member) if !member.optional);
    plain.then_some((above, method?, call))
}

pub(super) fn literal_separator(call: &CallExpression<'_>) -> Option<String> {
    let [argument] = call.arguments.as_slice() else {
        return None;
    };
    match unwrap_ts_wrappers(argument.as_expression()?) {
        Expression::StringLiteral(text) => {
            Some(no_mistakes_ts_facts::ast::js_literal(text).into_owned())
        }
        _ => None,
    }
}

/// Whether `call` is its own statement, or the last operand of a condition
/// that is one, outside every loop. Anywhere else, the walk would read the
/// list before or after the push happens, or count one push for many.
fn runs_once_as_statement(semantic: &Semantic<'_>, call: NodeId, home: NodeId) -> bool {
    let nodes = semantic.nodes();
    let mut current = call;
    loop {
        let (above, operand) = parent(semantic, current);
        let last = match nodes.kind(above) {
            AstKind::ExpressionStatement(_) => break,
            AstKind::LogicalExpression(logical) => logical.left.span() != operand,
            AstKind::ConditionalExpression(branch) => branch.test.span() != operand,
            _ => false,
        };
        if !last {
            return false;
        }
        current = above;
    }
    nodes
        .ancestors(current)
        .take_while(|node| node.id() != home)
        .all(|node| {
            !matches!(
                node.kind(),
                AstKind::ForStatement(_)
                    | AstKind::ForInStatement(_)
                    | AstKind::ForOfStatement(_)
                    | AstKind::WhileStatement(_)
                    | AstKind::DoWhileStatement(_)
            )
        })
}
