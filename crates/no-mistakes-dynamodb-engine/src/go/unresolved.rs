use super::syntax::{arg, binding, scope_end, selector, stable, text};
use tree_sitter::Node;

// In files with no SDK import or with database/sql, require evidence for
// this receiver or input. Query and Scan alone also match SQL calls.
pub(super) struct Origins<'s> {
    clients: Vec<(&'s str, usize)>,
    imported: Vec<&'s str>,
}

impl<'s> Origins<'s> {
    pub(super) fn new(function: Node<'_>, source: &'s str, packages: &[(&'s str, &str)]) -> Self {
        let imported = packages
            .iter()
            .filter(|&&(name, path)| path != "database/sql" && stable(function, source, name, None))
            .map(|p| p.0)
            .collect();
        Self {
            clients: Vec::new(),
            imported,
        }
    }

    pub(super) fn observe(&mut self, call: Node<'_>, function: Node<'_>, source: &'s str) {
        if let Some(id) = binding(call).filter(|_| {
            selector(call, source).is_some_and(|(name, _)| self.imported.contains(&name))
        }) {
            let name = text(id, source);
            if stable(function, source, name, Some(id)) {
                self.clients.push((name, scope_end(id)));
            }
        }
    }

    fn plausible(&self, receiver: Node<'_>, source: &str) -> bool {
        match receiver.kind() {
            "identifier" => self
                .clients
                .iter()
                .any(|&(name, end)| name == text(receiver, source) && receiver.end_byte() <= end),
            "selector_expression" => receiver
                .child_by_field_name("operand")
                .is_some_and(|n| self.imported.contains(&text(n, source))),
            "call_expression" => {
                selector(receiver, source).is_some_and(|(name, _)| self.imported.contains(&name))
            }
            _ => false,
        }
    }
}

// Match the method and at least two arguments, excluding a string literal or
// unary expression in the first position. This does not infer argument types.
fn candidate<'a>(call: Node<'a>, source: &str) -> Option<(Node<'a>, Node<'a>)> {
    let function = call.child_by_field_name("function")?;
    let field = function.child_by_field_name("field")?;
    let first = arg(call, 0)?;
    arg(call, 1)?;
    if matches!(
        text(field, source),
        "Query"
            | "Scan"
            | "GetItem"
            | "PutItem"
            | "UpdateItem"
            | "DeleteItem"
            | "BatchWriteItem"
            | "BatchGetItem"
            | "TransactWriteItems"
            | "TransactGetItems"
    ) && !matches!(
        first.kind(),
        "interpreted_string_literal" | "raw_string_literal" | "unary_expression"
    ) {
        Some((function.child_by_field_name("operand")?, field))
    } else {
        None
    }
}

pub(super) fn possible_read(
    call: Node<'_>,
    source: &str,
    sdk: Option<&str>,
    origins: Option<&Origins<'_>>,
) -> bool {
    let Some((receiver, field)) = candidate(call, source) else {
        return false;
    };
    let Some(origins) = origins else { return true };
    origins.plausible(receiver, source)
        || sdk.is_some_and(|alias| {
            arg(call, 1)
                .and_then(|n| super::input(n, source, alias, text(field, source)))
                .is_some()
        })
}
