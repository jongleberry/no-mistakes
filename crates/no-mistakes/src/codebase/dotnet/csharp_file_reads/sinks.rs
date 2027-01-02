use super::bindings::declarator_name_and_expr;
use super::clean_ident;
use super::syntax::{arg_name, call_arg_nodes, split_call_target};
use tree_sitter::Node;

pub(super) fn sink_arg<'a>(node: Node<'a>, source: &str) -> Option<Node<'a>> {
    if !is_sink_call(node, source) {
        return None;
    }
    call_arg_nodes(node)
        .into_iter()
        .enumerate()
        .find_map(|(idx, arg)| match arg_name(arg, source) {
            Some("path" | "uri" | "filename") => Some(arg),
            None if idx == 0 => Some(arg),
            _ => None,
        })
}

pub(super) fn is_sink_call(node: Node<'_>, source: &str) -> bool {
    match node.kind() {
        "invocation_expression" => node
            .child_by_field_name("function")
            .and_then(|func| split_call_target(func, source))
            .is_some_and(|(receiver, name)| {
                is_file_sink(receiver.as_deref(), &name)
                    || (name == "Load" && xml_receiver(node, source))
            }),
        "object_creation_expression" => node.child_by_field_name("type").is_some_and(|t| {
            matches!(
                &source[t.byte_range()],
                "StreamReader" | "System.IO.StreamReader"
            )
        }),
        _ => false,
    }
}

fn is_file_sink(receiver: Option<&str>, name: &str) -> bool {
    matches!(
        (receiver, name),
        (
            Some("File" | "System.IO.File"),
            "ReadAllText"
                | "ReadAllTextAsync"
                | "ReadAllLines"
                | "ReadAllLinesAsync"
                | "ReadLines"
                | "ReadLinesAsync"
                | "ReadAllBytes"
                | "ReadAllBytesAsync"
                | "OpenRead"
                | "OpenText"
        ) | (
            Some(
                "XDocument" | "System.Xml.Linq.XDocument" | "XElement" | "System.Xml.Linq.XElement"
            ),
            "Load"
        )
    )
}

fn is_document_type(node: Node<'_>, source: &str) -> bool {
    node.child_by_field_name("type").is_some_and(|ty| {
        matches!(
            &source[ty.byte_range()],
            "XmlDocument" | "System.Xml.XmlDocument"
        )
    })
}

fn xml_receiver(call: Node<'_>, source: &str) -> bool {
    let Some(receiver) = call
        .child_by_field_name("function")
        .and_then(|f| f.child_by_field_name("expression"))
    else {
        return false;
    };
    if receiver.kind() == "object_creation_expression" {
        return is_document_type(receiver, source);
    }
    if receiver.kind() != "identifier" {
        return false;
    }
    let name = clean_ident(receiver, source);
    // Search preceding declarations in enclosing blocks only, so an unrelated
    // Load method or a same-named local in a sibling block cannot add a read.
    let mut current = call;
    while let Some(parent) = current.parent() {
        if parent.kind() == "block" {
            while let Some(prev) = current.prev_named_sibling() {
                current = prev;
                if let Some(found) = local_document(prev, source, &name) {
                    return found;
                }
            }
        }
        if parent.kind() == "method_declaration" {
            break;
        }
        current = parent;
    }
    false
}

fn local_document(statement: Node<'_>, source: &str, name: &str) -> Option<bool> {
    if statement.kind() != "local_declaration_statement" {
        return None;
    }
    let mut c = statement.walk();
    let decl = statement
        .named_children(&mut c)
        .find(|n| n.kind() == "variable_declaration")?;
    let mut cursor = decl.walk();
    for var in decl
        .named_children(&mut cursor)
        .filter(|n| n.kind() == "variable_declarator")
    {
        if let Some((local, value)) = declarator_name_and_expr(var, source) {
            if local == name {
                return Some(
                    is_document_type(decl, source)
                        || (value.kind() == "object_creation_expression"
                            && is_document_type(value, source)),
                );
            }
        }
    }
    None
}
