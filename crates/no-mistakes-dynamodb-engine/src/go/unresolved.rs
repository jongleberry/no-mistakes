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
    if sdk.is_some() && unrelated(receiver, source) {
        return false;
    }
    let Some(origins) = origins else { return true };
    origins.plausible(receiver, source)
        || sdk.is_some_and(|alias| {
            arg(call, 1)
                .and_then(|n| super::input(n, source, alias, text(field, source)))
                .is_some()
        })
}

// An explicit concrete type is stronger evidence than a coincidentally
// matching method name. Unknown interfaces and factory results stay unresolved.
fn unrelated(receiver: Node<'_>, source: &str) -> bool {
    let Some(function) = std::iter::successors(receiver.parent(), Node::parent)
        .find(|n| matches!(n.kind(), "function_declaration" | "method_declaration"))
    else {
        return false;
    };
    let id = text(receiver, source);
    let mut pending = vec![function];
    while let Some(n) = pending.pop() {
        if n.start_byte() >= receiver.start_byte() {
            continue;
        }
        if n.kind() == "identifier"
            && text(n, source) == id
            && (scope_end(n) >= receiver.end_byte()
                || n.parent()
                    .is_some_and(|p| p.kind() == "parameter_declaration"))
            && stable(function, source, id, Some(n))
        {
            if let Some(ty) = declared_type(n) {
                let ty = text(ty, source).trim_start_matches('*');

                return function.parent().is_some_and(|root| {
                    super::children(root)
                        .filter(|decl| decl.kind() == "type_declaration")
                        .flat_map(super::children)
                        .any(|spec| {
                            spec.kind() == "type_spec"
                                && spec
                                    .child_by_field_name("name")
                                    .is_some_and(|name| text(name, source) == ty)
                                && spec.child_by_field_name("type").is_some_and(plain_struct)
                        })
                });
            }
        }
        pending.extend(super::children(n));
    }
    false
}

fn declared_type(id: Node<'_>) -> Option<Node<'_>> {
    let parent = id.parent()?;
    let value = match parent.kind() {
        "parameter_declaration" | "var_spec" if parent.child_by_field_name("name") == Some(id) => {
            if let Some(ty) = parent.child_by_field_name("type") {
                return Some(ty);
            }
            parent.child_by_field_name("value")?.named_child(0)?
        }
        "expression_list"
            if parent.parent()?.kind() == "short_var_declaration"
                && parent.named_child_count() == 1 =>
        {
            parent
                .parent()?
                .child_by_field_name("right")?
                .named_child(0)?
        }
        _ => return None,
    };
    let value = if value.kind() == "unary_expression" {
        value.named_child(0)?
    } else {
        value
    };
    value.child_by_field_name("type")
}

// An anonymous field can promote SDK methods, including through an alias.
// Only a locally defined struct with exclusively named fields rules that out.
fn plain_struct(body: Node<'_>) -> bool {
    body.kind() == "struct_type"
        && super::children(body)
            .flat_map(super::children)
            .all(|field| field.child_by_field_name("name").is_some())
}
