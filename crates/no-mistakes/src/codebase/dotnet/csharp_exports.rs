//! Export-visibility facts for `production-exports-only-used-by-tests`, read from the
//! syntax tree the dotnet frontend already parsed for each file.
use super::csharp_exports_helpers::{
    clean_ident, extract_vis, is_entrypoint_type, record_assembly_attr, record_using,
    strip_generics, text,
};
use std::collections::BTreeSet;
use tree_sitter::{Node, Tree};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum CSharpVis {
    Public,
    Internal,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct CSharpDecl {
    pub(crate) namespace: String,
    pub(crate) name: String,
    pub(crate) line: usize,
    pub(crate) vis: CSharpVis,
    pub(crate) is_entrypoint: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct CSharpExportFacts {
    pub(crate) namespaces: BTreeSet<String>,
    pub(crate) usings: Vec<(String, bool)>,
    pub(crate) aliases: Vec<(String, String, bool)>,
    pub(crate) static_usings: Vec<String>,
    pub(crate) internals_visible_to: Vec<String>,
    pub(crate) decls: Vec<CSharpDecl>,
    pub(crate) qualified_refs: BTreeSet<String>,
    pub(crate) bare_refs: BTreeSet<String>,
    pub(crate) unanalyzable: Vec<(usize, String)>,
}

pub(crate) fn extract_export_facts(tree: &Tree, source: &str) -> CSharpExportFacts {
    let mut out = CSharpExportFacts::default();
    if tree.root_node().has_error() {
        out.unanalyzable.push((
            first_tree_error_line(tree.root_node()),
            "C# syntax error prevents static proof of production consumers".to_owned(),
        ));
    }
    walk(tree.root_node(), source, &mut Vec::new(), 0, &mut out);
    out
}

pub(crate) fn first_tree_error_line(root: Node<'_>) -> usize {
    let mut stack = vec![root];
    while let Some(node) = stack.pop() {
        if node.is_error() || node.is_missing() {
            return node.start_position().row + 1;
        }
        let mut cursor = node.walk();
        for child in node.children(&mut cursor) {
            if child.has_error() {
                stack.push(child);
            }
        }
    }
    1
}

fn walk(
    node: Node<'_>,
    src: &str,
    ns: &mut Vec<String>,
    type_depth: usize,
    out: &mut CSharpExportFacts,
) {
    match node.kind() {
        "using_directive" => {
            record_using(node, src, out);
            return;
        }
        "namespace_declaration" => {
            let name = node
                .child_by_field_name("name")
                .map(|n| text(n, src))
                .unwrap_or_default();
            if !name.is_empty() {
                ns.push(name.to_owned());
                out.namespaces.insert(ns.join("."));
                walk_children(node, src, ns, type_depth, out);
                ns.pop();
                return;
            }
        }
        "file_scoped_namespace_declaration" => {
            let name = node
                .child_by_field_name("name")
                .map(|n| text(n, src))
                .unwrap_or_default();
            if !name.is_empty() {
                ns.push(name.to_owned());
                out.namespaces.insert(ns.join("."));
            }
        }
        "global_attribute" => {
            record_assembly_attr(node, src, out);
            return;
        }
        "class_declaration"
        | "struct_declaration"
        | "interface_declaration"
        | "enum_declaration"
        | "record_declaration"
        | "delegate_declaration" => {
            let decl_name = node
                .child_by_field_name("name")
                .map(|n| clean_ident(text(n, src)));
            if type_depth == 0 {
                if let (Some(vis), Some(name)) = (extract_vis(node, src), decl_name.as_ref()) {
                    if !name.is_empty() {
                        let line = node
                            .child_by_field_name("name")
                            .map_or(1, |n| n.start_position().row + 1);
                        out.decls.push(CSharpDecl {
                            namespace: ns.join("."),
                            name: name.clone(),
                            line,
                            vis,
                            is_entrypoint: is_entrypoint_type(node, src),
                        });
                    }
                }
            }
            let mut cursor = node.walk();
            for child in node.named_children(&mut cursor) {
                if node
                    .child_by_field_name("name")
                    .is_some_and(|n| n.id() == child.id())
                {
                    continue;
                }
                walk(child, src, ns, type_depth + 1, out);
            }
            return;
        }
        "qualified_name" | "alias_qualified_name" => {
            let q = text(node, src).replace("global::", "");
            if !q.is_empty() {
                out.qualified_refs.insert(strip_generics(&q));
            }
        }
        "attribute" => {
            if let Some(name_node) = node.child_by_field_name("name") {
                let raw = strip_generics(&text(name_node, src).replace("global::", ""));
                if raw.contains('.') {
                    out.qualified_refs.insert(raw.clone());
                    out.qualified_refs.insert(format!("{raw}Attribute"));
                } else if !raw.is_empty() {
                    let clean = clean_ident(&raw);
                    out.bare_refs.insert(clean.clone());
                    out.bare_refs.insert(format!("{clean}Attribute"));
                }
            }
        }
        "invocation_expression" => {
            let fn_text = node
                .child_by_field_name("function")
                .map(|n| text(n, src))
                .unwrap_or_default();
            if fn_text.ends_with("Type.GetType") || fn_text.ends_with("Assembly.GetType") {
                out.unanalyzable.push((
                    node.start_position().row + 1,
                    format!(
                        "dynamic reflection call `{fn_text}` prevents static proof of C# consumers"
                    ),
                ));
            }
        }
        "identifier" => {
            let ident = clean_ident(text(node, src));
            if !ident.is_empty() {
                out.bare_refs.insert(ident);
            }
        }
        _ => {}
    }
    walk_children(node, src, ns, type_depth, out);
}

fn walk_children(
    node: Node<'_>,
    src: &str,
    ns: &mut Vec<String>,
    type_depth: usize,
    out: &mut CSharpExportFacts,
) {
    let mut cursor = node.walk();
    for child in node.named_children(&mut cursor) {
        walk(child, src, ns, type_depth, out);
    }
}
