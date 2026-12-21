use super::parse_helpers::{
    clean_ident, qualified_type_name, record_parameters, record_using_directive,
    record_variable_declaration,
};
use super::parse_receiver::csharp_node_scope;
use super::types::{CSharpFileInvocations, CSharpLocalBinding, CSharpLocalKind};
use crate::codebase::lang_frontends::native_syntax_gaps::collect_tree_syntax_gaps;
use tree_sitter::{Node, Tree};

pub(crate) fn extract_csharp_invocations(tree: &Tree, source: &str) -> CSharpFileInvocations {
    let mut out = CSharpFileInvocations::default();
    out.block_parents.push(None);
    out.syntax_gaps =
        collect_tree_syntax_gaps(tree.root_node(), |node| csharp_node_scope(node, source));
    let mut ctx = WalkCtx {
        source,
        namespaces: Vec::new(),
        types: Vec::new(),
        caller_scope: None,
        caller_decl_idx: None,
        block_id: 0,
        out: &mut out,
    };
    ctx.walk(tree.root_node());
    super::parse_items::disambiguate_overloads(&mut out);
    out
}

pub(super) struct WalkCtx<'a> {
    pub(super) source: &'a str,
    pub(super) namespaces: Vec<String>,
    pub(super) types: Vec<String>,
    pub(super) caller_scope: Option<String>,
    pub(super) caller_decl_idx: Option<usize>,
    pub(super) block_id: usize,
    pub(super) out: &'a mut CSharpFileInvocations,
}

impl WalkCtx<'_> {
    pub(super) fn push_block(&mut self) -> usize {
        let (prev, next) = (self.block_id, self.out.block_parents.len());
        self.out.block_parents.push(Some(prev));
        self.block_id = next;
        prev
    }

    pub(super) fn current_namespace(&self) -> Option<String> {
        (!self.namespaces.is_empty()).then(|| self.namespaces.join("."))
    }

    pub(super) fn current_type(&self) -> Option<String> {
        (!self.types.is_empty()).then(|| self.types.join("."))
    }

    pub(super) fn canonical_scope(&self, member: &str) -> String {
        if let Some(caller) = &self.caller_scope {
            return format!("{caller}.{member}");
        }
        let mut parts = Vec::new();
        if let Some(ns) = self.current_namespace() {
            parts.push(ns);
        }
        if let Some(ty) = self.current_type() {
            parts.push(ty);
        }
        parts.push(member.to_string());
        parts.join(".")
    }

    fn walk(&mut self, node: Node<'_>) {
        match node.kind() {
            "using_directive" => {
                record_using_directive(node, self.source, self.current_namespace(), self.out);
            }
            "file_scoped_namespace_declaration" => {
                if let Some(ns) = node
                    .child_by_field_name("name")
                    .and_then(|n| qualified_type_name(n, self.source))
                {
                    self.namespaces.push(ns);
                }
                self.walk_children(node);
            }
            "namespace_declaration" => {
                let ns = node
                    .child_by_field_name("name")
                    .and_then(|n| qualified_type_name(n, self.source));
                if let Some(ref name) = ns {
                    self.namespaces.push(name.clone());
                }
                self.walk_children(node);
                if ns.is_some() {
                    self.namespaces.pop();
                }
            }
            "class_declaration"
            | "struct_declaration"
            | "record_declaration"
            | "interface_declaration" => self.walk_type_decl(node),
            "method_declaration" | "constructor_declaration" | "local_function_statement" => {
                self.walk_callable(node);
            }
            "property_declaration" => self.walk_property(node),
            "field_declaration" => self.walk_field(node),
            "variable_declaration" => {
                self.walk_children(node);
                record_variable_declaration(node, self.source, self.block_id, &mut self.out.locals);
            }
            "block" | "for_statement" | "foreach_statement" | "using_statement" => {
                let prev = self.push_block();
                if node.kind() == "foreach_statement" {
                    self.record_foreach(node);
                }
                self.walk_children(node);
                self.block_id = prev;
            }
            "lambda_expression" => {
                let prev = self.push_block();
                record_parameters(node, self.source, self.block_id, &mut self.out.locals);
                self.walk_children(node);
                self.block_id = prev;
            }
            "invocation_expression" => {
                self.record_invocation(node);
                self.walk_children(node);
            }
            "object_creation_expression" => {
                self.record_object_creation(node);
                self.walk_children(node);
            }
            _ => self.walk_children(node),
        }
    }

    pub(super) fn walk_children(&mut self, node: Node<'_>) {
        let mut cursor = node.walk();
        for child in node.named_children(&mut cursor) {
            self.walk(child);
        }
    }

    fn walk_property(&mut self, node: Node<'_>) {
        if let (Some(ty), Some(n)) = (
            node.child_by_field_name("type")
                .and_then(|n| qualified_type_name(n, self.source)),
            node.child_by_field_name("name"),
        ) {
            let name = clean_ident(&self.source[n.byte_range()]);
            if !name.is_empty() {
                self.out.locals.push(CSharpLocalBinding {
                    block_id: self.block_id,
                    name,
                    kind: CSharpLocalKind::Value { type_name: Some(ty) },
                    declared_at: 0,
                    is_member: true,
                });
            }
        }
        self.walk_children(node);
    }

    fn walk_field(&mut self, node: Node<'_>) {
        let mut cursor = node.walk();
        for child in node.named_children(&mut cursor) {
            if child.kind() == "variable_declaration" {
                let start = self.out.locals.len();
                record_variable_declaration(
                    child,
                    self.source,
                    self.block_id,
                    &mut self.out.locals,
                );
                for added in &mut self.out.locals[start..] {
                    added.declared_at = 0;
                    added.is_member = true;
                }
            }
        }
        self.walk_children(node);
    }

    fn record_foreach(&mut self, node: Node<'_>) {
        if let Some(n) = node.child_by_field_name("left") {
            let ty = node
                .child_by_field_name("type")
                .and_then(|t| qualified_type_name(t, self.source));
            let name = clean_ident(&self.source[n.byte_range()]);
            if !name.is_empty() {
                self.out.locals.push(CSharpLocalBinding {
                    block_id: self.block_id,
                    name,
                    kind: CSharpLocalKind::Value { type_name: ty },
                    declared_at: node.start_byte(),
                    is_member: false,
                });
            }
        }
    }
}
