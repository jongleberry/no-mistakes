//! Declaration, conditional-branch and qualified-name handling for the export walker.
use super::super::csharp_exports::CSharpDecl;
use super::super::csharp_exports_helpers::{
    clean_ident, extract_vis, is_entrypoint_type, strip_generics, text,
};
use super::super::csharp_exports_scope::{branch_condition, generic_arity};
use super::Walker;
use tree_sitter::Node;

impl Walker<'_> {
    pub(super) fn type_declaration(&mut self, node: Node<'_>, type_depth: usize) {
        let src = self.src;
        let name_node = node.child_by_field_name("name");
        let decl_name = name_node.map(|n| clean_ident(text(n, src)));
        if let (0, Some(vis), Some(name)) = (type_depth, extract_vis(node, src), decl_name) {
            if !name.is_empty() {
                let arity = node
                    .child_by_field_name("type_parameters")
                    .map_or(0, |list| list.named_child_count());
                self.out.decls.push(CSharpDecl {
                    namespace: self.ns.join("."),
                    name,
                    line: name_node.map_or(1, |n| n.start_position().row + 1),
                    vis,
                    is_entrypoint: is_entrypoint_type(node, src),
                    arity,
                });
            }
        }
        let mut cursor = node.walk();
        for child in node.named_children(&mut cursor) {
            if name_node.is_some_and(|n| n.id() == child.id()) {
                continue;
            }
            self.walk(child, type_depth + 1, false);
        }
    }

    /// Children of `#if`/`#elif` hold only under that branch's condition; the alternative under its negation.
    pub(super) fn branches(&mut self, node: Node<'_>, type_depth: usize, in_type: bool) {
        let condition = node.child_by_field_name("condition");
        let alternative = node.child_by_field_name("alternative");
        let (name, positive) =
            condition.map_or((String::new(), true), |c| branch_condition(c, self.src));
        let mut cursor = node.walk();
        for child in node.named_children(&mut cursor) {
            if condition.is_some_and(|c| c.id() == child.id()) {
                continue;
            }
            let holds = if alternative.is_some_and(|a| a.id() == child.id()) {
                !positive
            } else {
                positive
            };
            self.conditions.push((name.clone(), holds));
            self.walk(child, type_depth, in_type);
            self.conditions.pop();
        }
    }

    /// `Lib.Widget` names a type by its path; only the leftmost segment can also be a type name.
    pub(super) fn qualified_name(&mut self, node: Node<'_>, type_depth: usize, in_type: bool) {
        let raw = text(node, self.src).replace("global::", "");
        let arity = node
            .child_by_field_name("name")
            .map_or(0, |n| generic_arity(n, self.src));
        self.qualified(strip_generics(&raw), arity);
        if let Some(qualifier) = node.child_by_field_name("qualifier") {
            self.walk(qualifier, type_depth, in_type);
        }
        if let Some(last) = node
            .child_by_field_name("name")
            .filter(|n| n.kind() == "generic_name")
        {
            self.type_arguments(last, type_depth);
        }
    }

    pub(super) fn generic_name(&mut self, node: Node<'_>, type_depth: usize) {
        let name = node
            .named_child(0)
            .map(|n| clean_ident(text(n, self.src)))
            .unwrap_or_default();
        if !name.is_empty() {
            self.bare(name, generic_arity(node, self.src));
        }
        self.type_arguments(node, type_depth);
    }

    pub(super) fn type_arguments(&mut self, generic: Node<'_>, type_depth: usize) {
        let mut cursor = generic.walk();
        for list in generic
            .named_children(&mut cursor)
            .filter(|n| n.kind() == "type_argument_list")
        {
            self.walk(list, type_depth, true);
        }
    }
}
