//! Shell variable assignments that can affect later commands.

use super::{word, Text};
use std::ops::Range;
use tree_sitter::Node;

mod declarations;
pub(super) use declarations::bare;

pub struct Assignment {
    pub name: String,
    pub value: String,
    pub offset: usize,
    /// Byte range of the value in the top-level script, after quote removal.
    pub value_span: Range<usize>,
    /// The command whose argument or input holds this assignment's script.
    pub parent: Option<usize>,
    pub resolvable: bool,
    /// None preserves the previous export attribute.
    pub exported: Option<bool>,
    pub attribute_only: bool,
    /// Last byte of an enclosing subshell or a function-local declaration.
    pub local_until: Option<usize>,
}

/// One assignment that can persist. Prefix assignments do not persist, and
/// the shell expands the command's words before applying them.
pub(super) fn read(source: &Text, node: Node<'_>, parent: Option<usize>) -> Option<Assignment> {
    read_mode(source, node, parent, false)
}

/// One assignment prefixed to a command. It does not affect that command's own
/// words, but the command and its children inherit it.
pub(super) fn read_prefix(
    source: &Text,
    node: Node<'_>,
    parent: Option<usize>,
) -> Option<Assignment> {
    read_mode(source, node, parent, true)
}

/// The variable a `for` loop assigns. Its values depend on iteration, so the
/// binding is never resolved; recording it invalidates an inherited value both
/// inside the loop and after it.
pub(super) fn read_loop_variable(
    source: &Text,
    node: Node<'_>,
    parent: Option<usize>,
) -> Option<Assignment> {
    let variable = node.child_by_field_name("variable")?;
    let name = &source.text[variable.byte_range()];
    if name.is_empty() || !name.chars().all(is_name_part) {
        return None;
    }
    let at = source.offset(variable.start_byte());
    Some(Assignment {
        name: name.to_owned(),
        value: String::new(),
        offset: at,
        value_span: at..at,
        parent,
        resolvable: false,
        local_until: None,
        exported: None,
        attribute_only: false,
    })
}

fn read_mode(
    source: &Text,
    node: Node<'_>,
    parent: Option<usize>,
    prefix: bool,
) -> Option<Assignment> {
    let command = node
        .parent()
        .filter(|parent| matches!(parent.kind(), "command" | "declaration_command"));
    let builtin = command.and_then(|command| persistent_assignment_builtin(source, command));
    if !prefix && command.is_some() && builtin.is_none() {
        return None;
    }
    let name_node = node.child_by_field_name("name")?;
    let raw_name = &source.text[name_node.byte_range()];
    let name = raw_name.split('[').next()?.trim();
    if name.is_empty() || !name.chars().all(is_name_part) {
        return None;
    }
    let value_node = node.child_by_field_name("value");
    let mut value = value_node.map(|value| word::decode(source, value));
    if let (Some(value), Some(node)) = (value.as_mut(), value_node) {
        value.literal &= node.kind() != "array" && !raw_name.contains('[');
    }
    let value_end = value_node.map_or(node.end_byte(), |value| value.start_byte());
    let operator = &source.text[name_node.end_byte()..value_end];
    let literal = value.as_ref().is_none_or(|value| value.literal);
    let local_until = declarations::local_until(source, node, builtin);
    let resolvable = literal
        && (prefix || unconditional(node, local_until.is_some()))
        && raw_name == name
        && !operator.contains("+=");
    let text = value.as_ref().map_or("", |value| value.text());
    let value_span = if text.is_empty() {
        let at = source.offset(value_end);
        at..at
    } else {
        let value = value.as_ref().expect("non-empty assignment value");
        let start = value.value.offset(0);
        let end = value.value.offset(text.len() - 1) + 1;
        start..end
    };
    Some(Assignment {
        name: name.to_owned(),
        value: text.to_owned(),
        offset: source.offset(node.start_byte()),
        value_span,
        parent,
        resolvable,
        local_until,
        exported: builtin.and_then(|name| declarations::attribute(source, node, name)),
        attribute_only: false,
    })
}

fn persistent_assignment_builtin<'a>(source: &'a Text, command: Node<'_>) -> Option<&'a str> {
    let name = if command.kind() == "declaration_command" {
        command.child(0)?
    } else {
        command.child_by_field_name("name")?
    };
    let text = &source.text[name.byte_range()];
    matches!(
        text,
        "declare" | "export" | "local" | "readonly" | "typeset"
    )
    .then_some(text)
}

fn unconditional(mut node: Node<'_>, scoped: bool) -> bool {
    while let Some(parent) = node.parent() {
        if node.next_sibling().is_some_and(|next| next.kind() == "&") {
            return false;
        }
        match parent.kind() {
            "program" | "redirected_statement" => {}
            "list" if after_shell_operator(parent, node) => return false,
            "list" => {}
            "subshell" | "function_definition" if scoped => return true,
            "if_statement"
            | "elif_clause"
            | "else_clause"
            | "case_statement"
            | "for_statement"
            | "c_style_for_statement"
            | "while_statement"
            | "function_definition"
            | "subshell"
            | "pipeline"
            | "command_substitution"
            | "process_substitution" => return false,
            _ => {}
        }
        node = parent;
    }
    true
}

fn after_shell_operator(list: Node<'_>, node: Node<'_>) -> bool {
    for child in list.children(&mut list.walk()) {
        if child.id() == node.id() {
            return false;
        }
        if matches!(child.kind(), "&&" | "||") {
            return true;
        }
    }
    false
}

fn is_name_part(ch: char) -> bool {
    ch == '_' || ch.is_ascii_alphanumeric()
}
