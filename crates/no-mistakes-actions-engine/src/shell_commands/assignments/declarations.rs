//! Export attributes on declaration operands, including names without values.

use super::{persistent_assignment_builtin, unconditional, Assignment, Node, Text};

pub(super) fn attribute(source: &Text, operand: Node<'_>, builtin: &str) -> Option<bool> {
    let command = operand.parent()?;
    let mut exported = (builtin == "export").then_some(true);
    for arg in command.named_children(&mut command.walk()) {
        if arg == operand {
            break;
        }
        let flag = &source.text[arg.byte_range()];
        if flag == "--" || !flag.starts_with(['-', '+']) {
            break;
        }
        if flag.contains('f') || flag.contains('p') {
            return None;
        }
        if builtin == "export" && flag.contains('n') {
            exported = Some(false);
        } else if matches!(builtin, "declare" | "typeset" | "local") && flag.contains('x') {
            exported = Some(flag.starts_with('-'));
        }
    }
    exported
}

pub(in crate::shell_commands) fn bare(
    source: &Text,
    node: Node<'_>,
    parent: Option<usize>,
) -> Option<Assignment> {
    let command = node
        .parent()
        .filter(|p| p.kind() == "declaration_command")?;
    let builtin = persistent_assignment_builtin(source, command)?;
    let exported = attribute(source, node, builtin)?;
    let name = &source.text[node.byte_range()];
    if !name.chars().all(super::is_name_part) {
        return None;
    }
    let at = source.offset(node.start_byte());
    Some(Assignment {
        name: name.to_owned(),
        value: String::new(),
        offset: at,
        value_span: at..at,
        parent,
        resolvable: unconditional(node, false),
        local_until: local_until(source, node, Some(builtin)),
        exported: Some(exported),
        attribute_only: true,
    })
}

pub(super) fn local_until(
    source: &Text,
    mut node: Node<'_>,
    builtin: Option<&str>,
) -> Option<usize> {
    while let Some(parent) = node.parent() {
        match parent.kind() {
            "subshell" => return Some(source.offset(parent.end_byte() - 1)),
            "function_definition" => {
                return (builtin == Some("local")).then(|| source.offset(parent.end_byte() - 1))
            }
            _ => node = parent,
        }
    }
    None
}
