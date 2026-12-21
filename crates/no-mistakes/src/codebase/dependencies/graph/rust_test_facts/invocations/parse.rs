use super::parse_bindings::{
    extract_type_path, record_closure_parameters, record_fn_parameters, record_let_binding,
};
use super::parse_scope::rust_node_scope;
use super::parse_use::{clean_ident, collect_extern_crate, collect_use_declaration};
use super::types::{RustCallableDecl, RustFileInvocations, RustLocalBinding, RustLocalKind};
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
    pub(super) out: &'a mut RustFileInvocations,
}

impl WalkCtx<'_> {
    fn push_block(&mut self) -> usize {
        let (prev, next) = (self.block_id, self.out.block_parents.len());
        self.out.block_parents.push(Some(prev));
        self.block_id = next;
        prev
    }

    fn canonical_scope(&self, name: &str) -> String {
        if let Some(caller) = &self.caller_scope {
            return format!("{caller}::{name}");
        }
        let mut parts = self.mod_path.clone();
        if let Some(impl_ty) = &self.impl_type {
            parts.push(impl_ty.clone());
        }
        parts.push(name.to_string());
        parts.join("::")
    }

    fn walk(&mut self, node: Node<'_>) {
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
            "struct_item" | "enum_item" | "trait_item" | "type_item" => {
                if let Some(name_node) = node.child_by_field_name("name") {
                    let name = clean_ident(&self.source[name_node.byte_range()]);
                    if !name.is_empty() {
                        self.out.types.push((self.mod_path.clone(), name));
                    }
                }
                self.walk_children(node);
            }
            "mod_item" => self.walk_mod_item(node),
            "impl_item" => {
                let ty = node
                    .child_by_field_name("type")
                    .and_then(|t| extract_type_path(t, self.source))
                    .map(|segs| segs.join("::"));
                let prev = std::mem::replace(&mut self.impl_type, ty);
                self.walk_children(node);
                self.impl_type = prev;
            }
            "function_item" => self.walk_function_item(node),
            "block" => {
                let prev = self.push_block();
                self.walk_children(node);
                self.block_id = prev;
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
                record_let_binding(node, self.source, self.block_id, &mut self.out.locals);
            }
            "call_expression" => {
                self.record_call_expression(node);
                self.walk_children(node);
            }
            _ => self.walk_children(node),
        }
    }

    fn walk_children(&mut self, node: Node<'_>) {
        let mut cursor = node.walk();
        for child in node.named_children(&mut cursor) {
            self.walk(child);
        }
    }

    fn walk_mod_item(&mut self, node: Node<'_>) {
        let Some(name_node) = node.child_by_field_name("name") else {
            return;
        };
        let name = clean_ident(&self.source[name_node.byte_range()]);
        if name.is_empty() {
            return;
        }
        if let Some(body) = node.child_by_field_name("body") {
            self.out
                .inline_mods
                .push((self.mod_path.clone(), name.clone()));
            self.mod_path.push(name);
            let (prev_impl, prev_caller, prev_block) = (
                self.impl_type.take(),
                self.caller_scope.take(),
                self.push_block(),
            );
            self.walk_children(body);
            (self.block_id, self.caller_scope, self.impl_type) =
                (prev_block, prev_caller, prev_impl);
            self.mod_path.pop();
        } else {
            self.out.external_mods.push((self.mod_path.clone(), name));
        }
    }

    fn walk_function_item(&mut self, node: Node<'_>) {
        let Some(name_node) = node.child_by_field_name("name") else {
            return;
        };
        let name = clean_ident(&self.source[name_node.byte_range()]);
        if name.is_empty() {
            return;
        }
        let scope = self.canonical_scope(&name);
        if self.caller_scope.is_some() {
            self.out.locals.push(RustLocalBinding {
                block_id: self.block_id,
                name: name.clone(),
                kind: RustLocalKind::LocalFn {
                    canonical_scope: scope.clone(),
                },
                declared_at: node.start_byte(),
            });
        }
        let owner_type = self
            .impl_type
            .clone()
            .filter(|_| self.caller_scope.is_none());
        let return_type = node
            .child_by_field_name("return_type")
            .and_then(|t| extract_type_path(t, self.source));
        self.out.decls.push(RustCallableDecl {
            mod_path: self.mod_path.clone(),
            owner_type,
            name,
            canonical_scope: scope.clone(),
            return_type,
            block_id: self.block_id,
            start_byte: node.start_byte(),
        });
        let (prev_caller, prev_block) = (self.caller_scope.replace(scope), self.push_block());
        record_fn_parameters(node, self.source, self.block_id, &mut self.out.locals);
        if let Some(body) = node.child_by_field_name("body") {
            self.walk_children(body);
        }
        (self.block_id, self.caller_scope) = (prev_block, prev_caller);
    }
}
