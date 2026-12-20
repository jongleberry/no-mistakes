use super::syntax::{arg, binding, calls, functions, scope_end, selector, stable, text};
use tree_sitter::Node;

// Without the SDK import, only follow a package's exported client or factory.
// database/sql also exposes Query and Scan, but cannot supply an SDK client.
pub(super) fn indirect_reads(
    root: Node<'_>,
    source: &str,
    packages: &[(&str, &str)],
) -> Vec<usize> {
    let mut lines = Vec::new();
    for function in functions(root) {
        let imported = |name: &str| {
            packages
                .iter()
                .any(|&(alias, path)| alias == name && path != "database/sql")
                && stable(function, source, name, None)
        };
        let mut clients = Vec::new();
        for call in calls(function) {
            if let Some(id) = binding(call)
                .filter(|_| selector(call, source).is_some_and(|(name, _)| imported(name)))
            {
                let name = text(id, source);
                if stable(function, source, name, Some(id)) {
                    clients.push((name, scope_end(id)));
                }
            }
            let Some(receiver) = possible_read(call, source) else {
                continue;
            };
            let plausible = match receiver.kind() {
                "identifier" => clients
                    .iter()
                    .any(|&(name, end)| name == text(receiver, source) && call.end_byte() <= end),
                "selector_expression" => receiver
                    .child_by_field_name("operand")
                    .is_some_and(|n| imported(text(n, source))),
                "call_expression" => {
                    selector(receiver, source).is_some_and(|(name, _)| imported(name))
                }
                _ => false,
            };
            if plausible {
                lines.push(call.start_position().row + 1);
            }
        }
    }
    lines
}

// Match the method and at least two arguments, excluding a string literal or
// unary expression in the first position. This does not infer argument types.
pub(super) fn possible_read<'a>(call: Node<'a>, source: &str) -> Option<Node<'a>> {
    let function = call.child_by_field_name("function")?;
    let field = function.child_by_field_name("field")?;
    let first = arg(call, 0)?;
    arg(call, 1)?;
    if matches!(text(field, source), "Query" | "Scan" | "GetItem")
        && !matches!(
            first.kind(),
            "interpreted_string_literal" | "raw_string_literal" | "unary_expression"
        )
    {
        function.child_by_field_name("operand")
    } else {
        None
    }
}
