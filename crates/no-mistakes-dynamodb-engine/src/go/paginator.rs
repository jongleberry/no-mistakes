use super::syntax::{arg, binding, call, selector, stable, statements, text};
use crate::facts::{DynamoOpKind as Kind, DynamoPaginationState as State};
use tree_sitter::Node;

pub(super) struct Read<'a> {
    pub method: &'a str,
    pub line: usize,
    pub kind: Kind,
    pub pagination: State,
}

pub(super) fn read<'s>(
    function: Node<'_>,
    statement: Node<'_>,
    invocation: Node<'_>,
    source: &'s str,
    sdk: &str,
    clients: &[&str],
) -> Option<Read<'s>> {
    let (receiver, method) = selector(invocation, source)?;
    if clients.contains(&receiver) {
        let (kind, pagination) = match method {
            "Scan" => (Kind::Scan, State::Unknown),
            "Query" => (Kind::Query, State::Unknown),
            "GetItem" => (Kind::GetItem, State::NotApplicable),
            _ => return None,
        };
        return Some(Read {
            method,
            line: invocation.start_position().row + 1,
            kind,
            pagination,
        });
    }
    if receiver != sdk || !clients.contains(&text(arg(invocation, 0)?, source)) {
        return None;
    }
    let (method, kind) = match method {
        "NewScanPaginator" => ("Scan", Kind::PaginateScan),
        "NewQueryPaginator" => ("Query", Kind::PaginateQuery),
        _ => return None,
    };
    let id = binding(statement)?;
    let name = text(id, source);
    if !stable(function, source, name, Some(id)) {
        return None;
    }
    // The constructor makes no request. Require NextPage on this binding.
    for next in statements(function).filter(|n| n.start_byte() > statement.end_byte()) {
        if next.kind() != "for_statement" {
            continue;
        }
        let Some(condition) = next.named_child(0) else {
            continue;
        };
        if selector(condition, source) != Some((name, "HasMorePages")) {
            continue;
        }
        let mut body = statements(next);
        let Some(page) = body.next().and_then(call) else {
            continue;
        };
        if selector(page, source) != Some((name, "NextPage")) {
            continue;
        }
        // Only a body consisting of the page fetch alone proves no early exit.
        let pagination = if body.next().is_none() {
            State::UnboundedPaginator
        } else {
            State::Unknown
        };
        return Some(Read {
            method,
            kind,
            pagination,
            line: page.start_position().row + 1,
        });
    }
    None
}
