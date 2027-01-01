//! Top-level C# AST walk for collecting usings, fields, methods, constructors, accessors, and local functions.
use super::control::collect_type_fields;
use super::find_child;
use std::collections::BTreeSet;
use tree_sitter::Node;

pub(super) fn walk_top<'a>(
    node: Node<'a>,
    src: &[u8],
    fields: &[(String, String)],
    usings: &mut BTreeSet<String>,
    methods: &mut Vec<(Node<'a>, Vec<(String, String)>)>,
) {
    match node.kind() {
        "using_directive" => {
            let mut cur = node.walk();
            for child in node.named_children(&mut cur) {
                if matches!(child.kind(), "identifier" | "qualified_name") {
                    let name = child.utf8_text(src).unwrap_or("");
                    usings.insert(name.to_owned());
                    if let Some(last) = name.rsplit('.').next() {
                        usings.insert(last.to_owned());
                    }
                }
            }
        }
        "class_declaration" | "struct_declaration" | "record_declaration" => {
            let mut next_fields = fields.to_vec();
            next_fields.extend(collect_type_fields(node, src));
            walk_children(node, src, &next_fields, usings, methods);
        }
        "method_declaration" | "constructor_declaration" => {
            methods.push((node, fields.to_vec()));
            let mut next_fields = fields.to_vec();
            collect_param_bindings(node, src, &mut next_fields);
            walk_children(node, src, &next_fields, usings, methods);
        }
        "accessor_declaration" | "local_function_statement" => {
            methods.push((node, fields.to_vec()));
            walk_children(node, src, fields, usings, methods);
        }
        "property_declaration" => {
            if find_child(node, "arrow_expression_clause").is_some() {
                methods.push((node, fields.to_vec()));
            }
            walk_children(node, src, fields, usings, methods);
        }
        _ => walk_children(node, src, fields, usings, methods),
    }
}

fn walk_children<'a>(
    node: Node<'a>,
    src: &[u8],
    fields: &[(String, String)],
    usings: &mut BTreeSet<String>,
    methods: &mut Vec<(Node<'a>, Vec<(String, String)>)>,
) {
    let mut cur = node.walk();
    for child in node.named_children(&mut cur) {
        walk_top(child, src, fields, usings, methods);
    }
}

fn collect_param_bindings(node: Node<'_>, src: &[u8], out: &mut Vec<(String, String)>) {
    let Some(params) = node.child_by_field_name("parameters") else {
        return;
    };
    let mut cur = params.walk();
    for p in params
        .named_children(&mut cur)
        .filter(|n| n.kind() == "parameter")
    {
        if let (Some(n), Some(t)) = (
            p.child_by_field_name("name")
                .and_then(|x| x.utf8_text(src).ok()),
            p.child_by_field_name("type")
                .and_then(|x| x.utf8_text(src).ok()),
        ) {
            out.push((n.to_owned(), t.to_owned()));
        }
    }
}
