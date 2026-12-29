use super::parse::WalkCtx;
use super::parse_bindings::{record_parameters, record_variable_declaration};
use super::parse_helpers::{
    callable_ident_name, callable_type_arity, clean_ident, parameters, qualified_type_name,
};
use super::parse_receiver::{
    extract_conditional_call, extract_member_binding_call, extract_member_call,
};
use super::types::{
    CSharpCallKind, CSharpCallableDecl, CSharpInvocation, CSharpLocalBinding, CSharpLocalKind,
};
use crate::codebase::dependencies::extract::InvocationKind;
use crate::codebase::lang_frontends::native_syntax_gaps::node_in_syntax_error;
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
        let ty = super::parse_helpers::type_with_arity(name, node);
        let fq = self.canonical_scope(&ty);
        if super::access::has_modifier(node, self.source, "file") {
            self.out.file_local_types.push(fq.clone());
        }
        self.out.type_decls.push(fq);
        self.types.push(ty);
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
        let member = super::access::member_name(node, self.source, &name);
        let scope = self.canonical_scope(&member);
        let decl_idx = self.out.decls.len();
        if let Some(ids) = &mut self.decl_ids {
            ids.push(node.id());
        }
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
            parameters: parameters(node, self.source),
            shape: super::extensions::MethodShape::parse(node, self.source),
            is_ctor: node.kind() == "constructor_declaration",
            conditional: self.conditional,
            access: super::access::accessibility(node, self.source),
            constrained: node
                .named_children(&mut node.walk())
                .any(|n| n.kind() == "type_parameter_constraints_clause"),
            in_interface: super::access::in_interface(node),
            runtime_dispatch: super::parse_arguments::runtime_dispatch(node, self.source),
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

    pub(super) fn record_invocation(&mut self, node: Node<'_>) {
        let Some(func) = node.child_by_field_name("function") else {
            return;
        };
        let mut source_callee = self.source[func.byte_range()].trim().to_string();
        let (kind, type_arity) = match func.kind() {
            "identifier" | "generic_name" => (
                callable_ident_name(func, self.source).map_or(CSharpCallKind::Unknown, |name| {
                    CSharpCallKind::Bare { name }
                }),
                callable_type_arity(func),
            ),
            "member_access_expression" => extract_member_call(func, self.source),
            "conditional_access_expression" => extract_conditional_call(func, self.source),
            "member_binding_expression" => {
                if let Some(parent) = node
                    .parent()
                    .filter(|p| p.kind() == "conditional_access_expression")
                {
                    source_callee = self.source[parent.start_byte()..func.end_byte()]
                        .trim()
                        .to_string();
                    extract_member_binding_call(parent, func, self.source)
                } else {
                    (CSharpCallKind::Unknown, 0)
                }
            }
            _ => (CSharpCallKind::Unknown, 0),
        };
        self.push_invocation(node, source_callee, InvocationKind::Call, type_arity, kind);
    }

    pub(super) fn record_object_creation(&mut self, node: Node<'_>) {
        let (source_callee, kind) = super::parse_arguments::construction(node, self.source);
        self.push_invocation(node, source_callee, InvocationKind::Construct, 0, kind);
    }
    fn push_invocation(
        &mut self,
        node: Node<'_>,
        source_callee: String,
        invocation_kind: InvocationKind,
        type_arity: usize,
        kind: CSharpCallKind,
    ) {
        self.out.invocations.push(CSharpInvocation {
            start_byte: node.start_byte(),
            end_byte: node.end_byte(),
            line: node.start_position().row as u32 + 1,
            namespace: self.current_namespace(),
            owner_type: self.current_type(),
            caller_scope: self.caller_scope.clone(),
            caller_decl_idx: self.caller_decl_idx,
            block_id: self.block_id,
            source_callee,
            invocation_kind,
            type_arity,
            conditional: self.conditional,
            kind,
            arguments: super::parse_arguments::arguments(node, self.source),
            in_error_node: node_in_syntax_error(node),
        });
    }
}
