use super::syntax::{
    arg, binding, call, calls, children, executable, scope_end, selector, stable, statements, text,
};
use crate::facts::{DynamoOpKind as Kind, DynamoPaginationState as State};
use tree_sitter::Node;

pub(super) struct Read<'a> {
    pub method: &'a str,
    pub line: usize,
    pub in_loop: bool,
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
            "GetItem" => (Kind::GetItem, State::NotApplicable),
            _ => return None,
        };
        return Some(Read {
            method,
            line: invocation.start_position().row + 1,
            in_loop: in_loop(invocation, method != "Scan"),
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
        let mut body = statements(next);
        let pagination = if body.next().and_then(call) == Some(page) && body.next().is_none() {
            State::UnboundedPaginator
        } else {
            State::Unknown
        };
        return Some(Read {
            method,
            kind,
            pagination,
            line: page.start_position().row + 1,
            in_loop: in_loop(page, false),
        });
    }
    None
}

fn in_loop(call: Node<'_>, require_range: bool) -> bool {
    std::iter::successors(call.parent(), Node::parent)
        .take_while(|node| {
            !matches!(
                node.kind(),
                "func_literal" | "function_declaration" | "method_declaration"
            )
        })
        // Counter and condition loops can retry a read or advance a cursor.
        // Only attribute a per-row read to the immediately enclosing range.
        .find(|node| node.kind() == "for_statement")
        .is_some_and(|node| {
            !require_range || children(node).any(|child| child.kind() == "range_clause")
        })
}
