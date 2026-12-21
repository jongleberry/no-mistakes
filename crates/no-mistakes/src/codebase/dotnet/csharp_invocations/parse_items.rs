use super::parse::WalkCtx;
use super::parse_helpers::{
    callable_ident_name, clean_ident, qualified_type_name, record_parameters,
};
use super::parse_receiver::extract_receiver;
use super::types::{
    CSharpCallKind, CSharpCallableDecl, CSharpInvocation, CSharpLocalBinding, CSharpLocalKind,
};
use crate::codebase::dependencies::extract::InvocationKind;
use crate::codebase::lang_frontends::native_syntax_gaps::node_in_syntax_error;
use tree_sitter::Node;

impl WalkCtx<'_> {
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
        if node.kind() == "local_function_statement" {
            self.out.locals.push(CSharpLocalBinding {
                block_id: self.block_id,
                name: name.clone(),
                kind: CSharpLocalKind::LocalFn {
                    canonical_scope: scope.clone(),
                },
                declared_at: node.start_byte(),
            });
        }
        self.out.decls.push(CSharpCallableDecl {
            namespace: self.current_namespace(),
            owner_type: self
                .caller_scope
                .is_none()
                .then(|| self.current_type())
                .flatten(),
            name,
            canonical_scope: scope.clone(),
            is_ctor,
        });
        let (prev_caller, prev_block) = (self.caller_scope.replace(scope), self.push_block());
        record_parameters(node, self.source, self.block_id, &mut self.out.locals);
        self.walk_children(node);
        (self.block_id, self.caller_scope) = (prev_block, prev_caller);
    }

    pub(super) fn record_invocation(&mut self, node: Node<'_>) {
        let Some(func) = node.child_by_field_name("function") else {
            return;
        };
        let source_callee = self.source[func.byte_range()].trim().to_string();
        let kind = match func.kind() {
            "identifier" | "generic_name" => {
                let Some(name) = callable_ident_name(func, self.source) else {
                    return;
                };
                CSharpCallKind::Bare { name }
            }
            "member_access_expression" => {
                let Some(name_node) = func.child_by_field_name("name") else {
                    return;
                };
                let Some(member) = callable_ident_name(name_node, self.source) else {
                    return;
                };
                let Some(expr) = func.child_by_field_name("expression") else {
                    return;
                };
                let (chain, created, is_this) = extract_receiver(expr, self.source);
                CSharpCallKind::Member {
                    receiver_chain: chain,
                    receiver_created_type: created,
                    is_this,
                    member,
                }
            }
            _ => return,
        };
        self.out.invocations.push(CSharpInvocation {
            start_byte: node.start_byte(),
            end_byte: node.end_byte(),
            line: node.start_position().row as u32 + 1,
            namespace: self.current_namespace(),
            owner_type: self.current_type(),
            caller_scope: self.caller_scope.clone(),
            block_id: self.block_id,
            source_callee,
            invocation_kind: InvocationKind::Call,
            kind,
            in_error_node: node_in_syntax_error(node),
        });
    }

    pub(super) fn record_object_creation(&mut self, node: Node<'_>) {
        let Some(ty_node) = node.child_by_field_name("type") else {
            return;
        };
        let Some(type_name) = qualified_type_name(ty_node, self.source) else {
            return;
        };
        self.out.invocations.push(CSharpInvocation {
            start_byte: node.start_byte(),
            end_byte: node.end_byte(),
            line: node.start_position().row as u32 + 1,
            namespace: self.current_namespace(),
            owner_type: self.current_type(),
            caller_scope: self.caller_scope.clone(),
            block_id: self.block_id,
            source_callee: type_name.clone(),
            invocation_kind: InvocationKind::Construct,
            kind: CSharpCallKind::Construct { type_name },
            in_error_node: node_in_syntax_error(node),
        });
    }
}
