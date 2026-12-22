use super::parse_bindings::{
    extract_type_path, record_closure_parameters, record_let_binding, record_pattern_bindings,
};
use super::parse_scope::rust_node_scope;
use super::parse_use::{clean_ident, collect_extern_crate, collect_use_declaration};
use super::types::RustFileInvocations;
use crate::codebase::lang_frontends::native_syntax_gaps::collect_tree_syntax_gaps;
use tree_sitter::{Node, Parser};

pub(super) fn parse_rust_file(source: &str) -> RustFileInvocations {
    let mut parser = Parser::new();
    parser
        .set_language(&tree_sitter_rust::LANGUAGE.into())
        .expect("compatible Rust grammar");
    let Some(tree) = parser.parse(source, None) else {
        return RustFileInvocations::default();
    };
    let mut out = RustFileInvocations::default();
    out.block_parents.push(None);
    out.syntax_gaps =
        collect_tree_syntax_gaps(tree.root_node(), |node| rust_node_scope(node, source));
    let mut ctx = WalkCtx {
        source,
        mod_path: Vec::new(),
        impl_type: None,
        caller_scope: None,
        block_id: 0,
        in_expr_block: false,
        out: &mut out,
    };
    ctx.walk(tree.root_node());
    out
}

pub(super) struct WalkCtx<'a> {
    pub(super) source: &'a str,
    pub(super) mod_path: Vec<String>,
    pub(super) impl_type: Option<String>,
    pub(super) caller_scope: Option<String>,
    pub(super) block_id: usize,
    pub(super) in_expr_block: bool,
    pub(super) out: &'a mut RustFileInvocations,
}

impl WalkCtx<'_> {
    pub(super) fn push_block(&mut self) -> usize {
        let (prev, next) = (self.block_id, self.out.block_parents.len());
        self.out.block_parents.push(Some(prev));
        self.block_id = next;
        prev
    }

    pub(super) fn canonical_scope(&self, name: &str) -> String {
        if let Some(caller) = &self.caller_scope {
            return format!("{caller}::{name}#b{}", self.block_id);
        }
        let mut parts = self.mod_path.clone();
        parts.extend(self.impl_type.iter().cloned());
        let leaf = if self.in_expr_block {
            format!("{name}#b{}", self.block_id)
        } else {
            name.to_string()
        };
        parts.push(leaf);
        parts.join("::")
    }

    pub(super) fn walk(&mut self, node: Node<'_>) {
        match node.kind() {
            "use_declaration" => collect_use_declaration(
                node,
                self.source,
                &self.mod_path,
                self.block_id,
                &mut self.out.uses,
            ),
            "extern_crate_declaration" => collect_extern_crate(
                node,
                self.source,
                &self.mod_path,
                self.block_id,
                &mut self.out.uses,
            ),
            "struct_item" | "enum_item" | "type_item" => {
                if let Some(name) = node
                    .child_by_field_name("name")
                    .map(|n| clean_ident(&self.source[n.byte_range()]))
                    .filter(|s| !s.is_empty())
                {
                    self.out.types.push((self.mod_path.clone(), name));
                }
                self.walk_children(node);
            }
            "trait_item" => {
                let name = node
                    .child_by_field_name("name")
                    .map(|n| clean_ident(&self.source[n.byte_range()]))
                    .filter(|s| !s.is_empty());
                if let Some(ref ty) = name {
                    self.out.types.push((self.mod_path.clone(), ty.clone()));
                }
                let prev = std::mem::replace(&mut self.impl_type, name);
                self.walk_children(node);
                self.impl_type = prev;
            }
            "mod_item" => self.walk_mod_item(node),
            "impl_item" => {
                let ty = node
                    .child_by_field_name("type")
                    .and_then(|t| extract_type_path(t, self.source))
                    .map(|s| s.join("::"));
                let prev = std::mem::replace(&mut self.impl_type, ty);
                self.walk_children(node);
                self.impl_type = prev;
            }
            "function_item" => self.walk_function_item(node),
            "block" => {
                let (prev, prev_in) = (
                    self.push_block(),
                    std::mem::replace(&mut self.in_expr_block, true),
                );
                self.walk_children(node);
                (self.block_id, self.in_expr_block) = (prev, prev_in);
            }
            "closure_expression" => {
                let prev = self.push_block();
                record_closure_parameters(node, self.source, self.block_id, &mut self.out.locals);
                self.walk_children(node);
                self.block_id = prev;
            }
            "let_declaration" => {
                if let Some(val) = node.child_by_field_name("value") {
                    self.walk(val);
                }
                if let Some(alternative) = node.child_by_field_name("alternative") {
                    self.walk(alternative);
                }
                record_let_binding(node, self.source, self.block_id, &mut self.out.locals);
            }
            "if_expression" => self.walk_if_expression(node),
            "while_expression" => {
                let prev = self.push_block();
                if let Some(cond) = node.child_by_field_name("condition") {
                    self.walk(cond);
                }
                if let Some(body) = node.child_by_field_name("body") {
                    self.walk(body);
                }
                self.block_id = prev;
            }
            "let_condition" => {
                if let Some(val) = node.child_by_field_name("value") {
                    self.walk(val);
                }
                if let Some(pat) = node.child_by_field_name("pattern") {
                    record_pattern_bindings(
                        pat,
                        self.source,
                        self.block_id,
                        node.end_byte(),
                        &mut self.out.locals,
                    );
                }
            }
            "for_expression" => {
                if let Some(val) = node.child_by_field_name("value") {
                    self.walk(val);
                }
                let prev = self.push_block();
                if let Some(pat) = node.child_by_field_name("pattern") {
                    record_pattern_bindings(
                        pat,
                        self.source,
                        self.block_id,
                        node.start_byte(),
                        &mut self.out.locals,
                    );
                }
                if let Some(body) = node.child_by_field_name("body") {
                    self.walk(body);
                }
                self.block_id = prev;
            }
            "match_arm" => self.walk_match_arm(node),
            "call_expression" => {
                self.record_call_expression(node);
                self.walk_children(node);
            }
            "macro_invocation" => self.walk_macro_invocation(node),
            _ => self.walk_children(node),
        }
    }

    pub(super) fn walk_children(&mut self, node: Node<'_>) {
        let mut cursor = node.walk();
        for child in node.named_children(&mut cursor) {
            self.walk(child);
        }
    }
}
