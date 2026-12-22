use super::syntax::{
    arg, binding, call, calls, children, executable, scope_end, selector, stable, statements, text,
};
use crate::facts::{DynamoOpKind as Kind, DynamoPaginationState as State};
use tree_sitter::Node;

pub(super) struct Read<'a> {
    pub method: &'a str,
    pub line: usize,
    pub loop_range: Option<bool>,
    pub kind: Kind,
    pub pagination: State,
}

pub(super) fn read<'s>(
    function: Node<'_>,
    invocation: Node<'_>,
    source: &'s str,
    sdk: &str,
    clients: &[(&str, usize)],
) -> Option<Read<'s>> {
    let (receiver, method) = selector(invocation, source)?;
    let client = |name: &str| {
        clients
            .iter()
            .any(|&(id, end)| id == name && invocation.end_byte() <= end)
    };
    if client(receiver) {
        let (kind, pagination) = match method {
            "Scan" => (Kind::Scan, State::Unknown),
            "Query" => (Kind::Query, State::Unknown),
            "PutItem" => (Kind::PutItem, State::NotApplicable),
            "UpdateItem" => (Kind::UpdateItem, State::NotApplicable),
            "DeleteItem" => (Kind::DeleteItem, State::NotApplicable),
            "BatchWriteItem" => (Kind::BatchWriteItem, State::NotApplicable),
            "BatchGetItem" => (Kind::BatchGetItem, State::NotApplicable),
            "TransactWriteItems" => (Kind::TransactWriteItems, State::NotApplicable),
            "TransactGetItems" => (Kind::TransactGetItems, State::NotApplicable),
            "GetItem" => (Kind::GetItem, State::NotApplicable),
            _ => return None,
        };
        return Some(Read {
            method,
            line: invocation.start_position().row + 1,
            loop_range: loop_range(invocation),
            kind,
            pagination,
        });
    }
    if receiver != sdk || !client(text(arg(invocation, 0)?, source)) {
        return None;
    }
    let (method, kind) = match method {
        "NewScanPaginator" => ("Scan", Kind::PaginateScan),
        "NewQueryPaginator" => ("Query", Kind::PaginateQuery),
        _ => return None,
    };
    let id = binding(invocation)?;
    let name = text(id, source);
    if !stable(function, source, name, Some(id)) {
        return None;
    }
    // The constructor makes no request. Require NextPage on this binding.
    let end = scope_end(id);
    for next in executable(function, false)
        .filter(|n| n.start_byte() > invocation.end_byte() && n.end_byte() <= end)
    {
        if next.kind() != "for_statement" {
            continue;
        }
        let Some(condition) = next.named_child(0) else {
            continue;
        };
        if selector(condition, source) != Some((name, "HasMorePages")) {
            continue;
        }
        let Some(page) = calls(next).find(|n| selector(*n, source) == Some((name, "NextPage")))
        else {
            continue;
        };
        // Nested or conditional fetches do not prove the loop drains all pages.
        let pagination = statements(next)
            .find(|stmt| call(*stmt) == Some(page))
            .filter(|stmt| !has_early_exit(next, next_page_err(*stmt, source), source))
            .map_or(State::Unknown, |_| State::UnboundedPaginator);
        return Some(Read {
            method,
            kind,
            pagination,
            line: page.start_position().row + 1,
            loop_range: loop_range(page),
        });
    }
    None
}

fn next_page_err<'s>(stmt: Node<'_>, source: &'s str) -> Option<&'s str> {
    if !matches!(
        stmt.kind(),
        "short_var_declaration" | "assignment_statement"
    ) {
        return None;
    }
    let err = stmt.child_by_field_name("left")?.named_child(1)?;
    let name = text(err, source);
    (err.kind() == "identifier" && name != "_").then_some(name)
}

fn is_err_guard(node: Node<'_>, err_var: &str, source: &str) -> bool {
    let Some(cond) = node
        .child_by_field_name("condition")
        .filter(|c| c.kind() == "binary_expression")
    else {
        return false;
    };
    let op = cond
        .child_by_field_name("operator")
        .map(|n| text(n, source));
    let left = cond.child_by_field_name("left").map(|n| text(n, source));
    let right = cond.child_by_field_name("right").map(|n| text(n, source));
    op == Some("!=")
        && (matches!((left, right), (Some(l), Some("nil")) if l == err_var)
            || matches!((left, right), (Some("nil"), Some(r)) if r == err_var))
}

fn has_early_exit(loop_node: Node<'_>, err_var: Option<&str>, source: &str) -> bool {
    let mut stack: Vec<_> = loop_node
        .child_by_field_name("body")
        .into_iter()
        .map(|body| (body, false))
        .collect();
    while let Some((node, nested)) = stack.pop() {
        match node.kind() {
            "func_literal" => continue,
            "return_statement" | "goto_statement" => return true,
            "break_statement" if !nested || node.named_child_count() > 0 => return true,
            "if_statement" if err_var.is_some_and(|e| is_err_guard(node, e, source)) => {
                if let Some(alt) = node.child_by_field_name("alternative") {
                    stack.push((alt, nested));
                }
            }
            kind => {
                let child_nested = nested
                    || matches!(
                        kind,
                        "for_statement"
                            | "expression_switch_statement"
                            | "type_switch_statement"
                            | "select_statement"
                    );
                stack.extend(children(node).map(|child| (child, child_nested)));
            }
        }
    }
    false
}

fn loop_range(call: Node<'_>) -> Option<bool> {
    std::iter::successors(call.parent(), Node::parent)
        .take_while(|node| {
            !matches!(
                node.kind(),
                "func_literal" | "function_declaration" | "method_declaration"
            )
        })
        // Initializers and range expressions execute once, outside the repeated body.
        .find(|node| {
            node.kind() == "for_statement"
                && node
                    .child_by_field_name("body")
                    .is_some_and(|body| body.start_byte() <= call.start_byte())
        })
        .map(|node| children(node).any(|child| child.kind() == "range_clause"))
}
