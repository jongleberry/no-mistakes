//! Syntax walk that records declarations and the names a C# file mentions.
mod names;

use super::csharp_exports::{CSharpExportFacts, CSharpRef};
use super::csharp_exports_helpers::{
    clean_ident, record_assembly_attr, record_using, strip_generics, text,
};
use super::csharp_exports_scope::{collect_binders, is_scope, pure_path};
use no_mistakes_csharp::ConditionalSource;
use std::collections::HashSet;
use tree_sitter::Node;

pub(super) struct Walker<'a, 'b> {
    src: &'a str,
    ns: Vec<String>,
    scopes: Vec<HashSet<String>>,
    conditional: &'b ConditionalSource<'a>,
    out: &'a mut CSharpExportFacts,
}

impl<'a, 'b> Walker<'a, 'b> {
    pub(super) fn new(
        src: &'a str,
        conditional: &'b ConditionalSource<'a>,
        out: &'a mut CSharpExportFacts,
    ) -> Self {
        Self {
            src,
            ns: Vec::new(),
            scopes: Vec::new(),
            conditional,
            out,
        }
    }

    pub(super) fn walk(&mut self, node: Node<'_>, type_depth: usize, in_type: bool) {
        let scoped = is_scope(node.kind());
        if scoped {
            self.scopes.push(collect_binders(node, self.src));
        }
        self.visit(node, type_depth, in_type);
        if scoped {
            self.scopes.pop();
        }
    }

    fn visit(&mut self, node: Node<'_>, type_depth: usize, in_type: bool) {
        let src = self.src;
        match node.kind() {
            "using_directive" => return record_using(node, src, self.out),
            "global_attribute" => return record_assembly_attr(node, src, self.out),
            "namespace_declaration" | "file_scoped_namespace_declaration" => {
                let name = node
                    .child_by_field_name("name")
                    .map(|n| text(n, src))
                    .unwrap_or_default();
                if !name.is_empty() {
                    self.ns.push(name.to_owned());
                    self.out.namespaces.insert(self.ns.join("."));
                    if node.kind() == "namespace_declaration" {
                        self.children(node, type_depth, in_type);
                        self.ns.pop();
                        return;
                    }
                }
            }
            "class_declaration"
            | "struct_declaration"
            | "interface_declaration"
            | "enum_declaration"
            | "record_declaration"
            | "delegate_declaration" => {
                return self.type_declaration(node, type_depth);
            }
            "qualified_name" | "alias_qualified_name" => {
                return self.qualified_name(node, type_depth, in_type);
            }
            "generic_name" => return self.generic_name(node, type_depth),
            "attribute" => self.attribute(node),
            "member_access_expression" => {
                if pure_path(node) {
                    self.qualified(strip_generics(text(node, src)), 0, node);
                }
            }
            "invocation_expression" => self.reflection(node),
            "identifier" => {
                let ident = clean_ident(text(node, src));
                let shadowed = !in_type && self.scopes.iter().any(|s| s.contains(&ident));
                if !ident.is_empty() && !shadowed {
                    self.bare(ident, 0, node);
                }
            }
            _ => {}
        }
        self.children(node, type_depth, in_type);
    }

    fn children(&mut self, node: Node<'_>, type_depth: usize, in_type: bool) {
        let mut cursor = node.walk();
        for child in node.named_children(&mut cursor) {
            let typed = ["type", "returns"].iter().any(|f| {
                node.child_by_field_name(f)
                    .is_some_and(|t| t.id() == child.id())
            });
            self.walk(child, type_depth, in_type || typed);
        }
    }

    fn attribute(&mut self, node: Node<'_>) {
        let Some(name_node) = node.child_by_field_name("name") else {
            return;
        };
        let raw = strip_generics(&text(name_node, self.src).replace("global::", ""));
        if raw.contains('.') {
            self.qualified(format!("{raw}Attribute"), 0, node);
            self.qualified(raw, 0, node);
        } else if !raw.is_empty() {
            let clean = clean_ident(&raw);
            self.bare(format!("{clean}Attribute"), 0, node);
            self.bare(clean, 0, node);
        }
    }

    fn reflection(&mut self, node: Node<'_>) {
        let fn_text = node
            .child_by_field_name("function")
            .map(|n| text(n, self.src))
            .unwrap_or_default();
        if fn_text.ends_with("Type.GetType") || fn_text.ends_with("Assembly.GetType") {
            self.out.unanalyzable.push((
                node.start_position().row + 1,
                format!(
                    "dynamic reflection call `{fn_text}` prevents static proof of C# consumers"
                ),
            ));
        }
    }

    fn bare(&mut self, name: String, arity: usize, node: Node<'_>) {
        let conditions = self.conditional.guards_at(node.start_byte());
        self.out.bare_refs.insert(CSharpRef {
            name,
            arity,
            conditions,
        });
    }

    fn qualified(&mut self, name: String, arity: usize, node: Node<'_>) {
        let conditions = self.conditional.guards_at(node.start_byte());
        self.out.qualified_refs.insert(CSharpRef {
            name,
            arity,
            conditions,
        });
    }
}
