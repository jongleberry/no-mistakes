use super::parse::WalkCtx;
use super::parse_bindings::infer_expr_type_path;
use super::parse_use::{clean_ident, extract_path_segments};
use super::types::{RustCallKind, RustInvocation};
use crate::codebase::lang_frontends::native_syntax_gaps::node_in_syntax_error;
use tree_sitter::Node;

impl WalkCtx<'_> {
    pub(super) fn record_call_expression(&mut self, node: Node<'_>) {
        let Some(func) = node.child_by_field_name("function") else {
            return;
        };
        if func.kind() == "field_expression" {
            let Some(field) = func.child_by_field_name("field") else {
                return;
            };
            let method = clean_ident(&self.source[field.byte_range()]);
            if method.is_empty() {
                return;
            }
            let recv = func.child_by_field_name("value");
            let (receiver_ident, receiver_type_path, is_self) = match recv {
                Some(r) if r.kind() == "self" => (None, None, true),
                Some(r) if r.kind() == "identifier" => {
                    (Some(clean_ident(&self.source[r.byte_range()])), None, false)
                }
                Some(r) => (None, infer_expr_type_path(r, self.source), false),
                None => (None, None, false),
            };
            let callee = self.source[func.byte_range()].trim().to_string();
            self.push_inv(
                node,
                callee,
                RustCallKind::Method {
                    receiver_ident,
                    receiver_type_path,
                    is_self,
                    method,
                },
            );
            return;
        }
        let (segments, absolute) = extract_path_segments(func, self.source);
        if segments.is_empty() {
            return;
        }
        self.push_inv(
            node,
            self.source[func.byte_range()].trim().to_string(),
            RustCallKind::Path { segments, absolute },
        );
    }

    fn push_inv(&mut self, node: Node<'_>, source_callee: String, kind: RustCallKind) {
        self.out.invocations.push(RustInvocation {
            start_byte: node.start_byte(),
            end_byte: node.end_byte(),
            line: node.start_position().row as u32 + 1,
            mod_path: self.mod_path.clone(),
            impl_type: self.impl_type.clone(),
            caller_scope: self.caller_scope.clone(),
            block_id: self.block_id,
            source_callee,
            kind,
            in_error_node: node_in_syntax_error(node),
        });
    }
}
