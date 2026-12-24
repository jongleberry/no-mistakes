use super::parse::WalkCtx;
use super::parse_bindings::{record_parameters, record_variable_declaration};
use super::parse_helpers::{
    callable_type_arity, clean_ident, parameter_signature, qualified_type_name,
};
use super::types::{CSharpCallableDecl, CSharpLocalBinding, CSharpLocalKind};
use tree_sitter::Node;

impl WalkCtx<'_> {
    pub(super) fn walk_property(&mut self, node: Node<'_>) {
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
                    kind: CSharpLocalKind::Value {
                        type_name: Some(ty),
                    },
                    declared_at: 0,
                    is_member: true,
                });
            }
        }
        self.walk_children(node);
    }

    pub(super) fn walk_field(&mut self, node: Node<'_>) {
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
    pub(super) fn walk_type_decl(&mut self, node: Node<'_>) {
        let Some(name_node) = node.child_by_field_name("name") else {
            return;
        };
        let name = clean_ident(&self.source[name_node.byte_range()]);
        if name.is_empty() {
            return;
        }
        self.types.push(name);
        self.out.type_decls.push((
            self.current_namespace(),
            self.current_type().unwrap_or_default(),
        ));
        let prev_block = self.push_block();
        self.walk_children(node);
        self.block_id = prev_block;
        self.types.pop();
    }

    pub(super) fn walk_callable(&mut self, node: Node<'_>) {
        let Some(name_node) = node.child_by_field_name("name") else {
            return;
        };
        let name = clean_ident(&self.source[name_node.byte_range()]);
        if name.is_empty() {
            return;
        }
        let is_ctor = node.kind() == "constructor_declaration";
        let scope = self.canonical_scope(if is_ctor { ".ctor" } else { &name });
        let decl_idx = self.out.decls.len();
        if node.kind() == "local_function_statement" {
            let local_idx = self.out.locals.len();
            self.out.locals.push(CSharpLocalBinding {
                block_id: self.block_id,
                name: name.clone(),
                kind: CSharpLocalKind::LocalFn {
                    canonical_scope: scope.clone(),
                },
                declared_at: node.start_byte(),
                is_member: false,
            });
            self.out.local_fn_bindings.push((local_idx, decl_idx));
        }
        self.out.decls.push(CSharpCallableDecl {
            namespace: self.current_namespace(),
            owner_type: self
                .caller_scope
                .is_none()
                .then(|| self.current_type())
                .flatten(),
            name,
            base_scope: scope.clone(),
            canonical_scope: scope.clone(),
            type_arity: callable_type_arity(node),
            param_sig: parameter_signature(node, self.source),
            is_ctor,
            parent_decl_idx: self.caller_decl_idx,
        });
        let (prev_caller, prev_idx, prev_block) = (
            self.caller_scope.replace(scope),
            self.caller_decl_idx.replace(decl_idx),
            self.push_block(),
        );
        record_parameters(node, self.source, self.block_id, &mut self.out.locals);
        self.walk_children(node);
        (self.block_id, self.caller_scope, self.caller_decl_idx) =
            (prev_block, prev_caller, prev_idx);
    }
}
