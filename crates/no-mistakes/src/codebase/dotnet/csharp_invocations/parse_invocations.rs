use super::parse::WalkCtx;
use super::parse_conditional::{
    extract_conditional_call, extract_conditional_invocation, extract_member_binding_call,
};
use super::parse_helpers::{callable_ident_name, callable_type_arity, qualified_type_name};
use super::parse_receiver::extract_member_call;
use super::types::{CSharpCallKind, CSharpInvocation};
use crate::codebase::dependencies::extract::InvocationKind;
use crate::codebase::lang_frontends::native_syntax_gaps::node_in_syntax_error;
use tree_sitter::Node;

impl WalkCtx<'_> {
    pub(super) fn record_invocation(&mut self, node: Node<'_>) {
        if node.parent().is_some_and(|parent| {
            parent.kind() == "conditional_access_expression"
                && parent.child_by_field_name("condition") == Some(node)
        }) {
            return;
        }
        let Some(func) = node.child_by_field_name("function") else {
            return;
        };
        let conditional = no_mistakes_csharp::conditional_access_context(node);
        let mut source_callee = self.source[func.byte_range()].trim().to_string();
        if let Some(context) = conditional {
            source_callee = self.source[context.outermost.start_byte()..func.end_byte()]
                .trim()
                .to_string();
        }
        let (kind, type_arity) = if let Some(context) = conditional {
            if context.initial_chain {
                extract_conditional_invocation(func, context.nearest, self.source)
            } else {
                (CSharpCallKind::Unknown, 0)
            }
        } else {
            match func.kind() {
                "identifier" | "generic_name" => (
                    callable_ident_name(func, self.source)
                        .map_or(CSharpCallKind::Unknown, |name| CSharpCallKind::Bare {
                            name,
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
            }
        };
        let site = conditional.map_or(node, |context| context.outermost);
        self.push_invocation(
            node,
            site,
            source_callee,
            InvocationKind::Call,
            type_arity,
            kind,
        );
    }

    pub(super) fn record_object_creation(&mut self, node: Node<'_>) {
        let type_name = node
            .child_by_field_name("type")
            .and_then(|ty| qualified_type_name(ty, self.source));
        let (source_callee, kind) = match type_name {
            Some(type_name) => (type_name.clone(), CSharpCallKind::Construct { type_name }),
            None => (
                self.source[node.byte_range()].trim().to_string(),
                CSharpCallKind::Unknown,
            ),
        };
        self.push_invocation(
            node,
            node,
            source_callee,
            InvocationKind::Construct,
            0,
            kind,
        );
    }

    fn push_invocation(
        &mut self,
        node: Node<'_>,
        site: Node<'_>,
        source_callee: String,
        invocation_kind: InvocationKind,
        type_arity: usize,
        kind: CSharpCallKind,
    ) {
        self.out.invocations.push(CSharpInvocation {
            start_byte: site.start_byte(),
            end_byte: node.end_byte(),
            line: site.start_position().row as u32 + 1,
            namespace: self.current_namespace(),
            owner_type: self.current_type(),
            caller_scope: self.caller_scope.clone(),
            caller_decl_idx: self.caller_decl_idx,
            block_id: self.block_id,
            source_callee,
            invocation_kind,
            type_arity,
            kind,
            in_error_node: node_in_syntax_error(node),
        });
    }
}
