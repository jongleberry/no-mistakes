use super::parse::WalkCtx;
use super::parse_bindings::{
    extract_type_path, infer_expr_type_ref, record_fn_parameters, record_pattern_bindings,
};
use super::parse_scope::extract_mod_path_attr;
use super::parse_use::{clean_ident, extract_path_segments};
use super::types::{
    RustCallKind, RustCallableDecl, RustExternalMod, RustInvocation, RustLocalBinding,
    RustLocalKind,
};
use crate::codebase::lang_frontends::native_syntax_gaps::node_in_syntax_error;
use tree_sitter::Node;

impl WalkCtx<'_> {
    pub(super) fn record_call_expression(&mut self, node: Node<'_>) {
        let Some(func) = node.child_by_field_name("function") else {
            return;
        };
        let callee = self.source[func.byte_range()].trim().to_string();
        if func.kind() == "field_expression" {
            let method = func
                .child_by_field_name("field")
                .map(|f| clean_ident(&self.source[f.byte_range()]))
                .filter(|m| !m.is_empty());
            let Some(method) = method else {
                self.push_inv(node, callee, RustCallKind::Unknown);
                return;
            };
            let recv = func.child_by_field_name("value");
            let (receiver_ident, receiver_type, is_self) = match recv {
                Some(r) if r.kind() == "self" => (None, None, true),
                Some(r) if r.kind() == "identifier" => {
                    (Some(clean_ident(&self.source[r.byte_range()])), None, false)
                }
                Some(r) => (None, infer_expr_type_ref(r, self.source), false),
                None => (None, None, false),
            };
            self.push_inv(
                node,
                callee,
                RustCallKind::Method {
                    receiver_ident,
                    receiver_type,
                    is_self,
                    method,
                },
            );
            return;
        }
        let (segments, absolute) = extract_path_segments(func, self.source);
        let kind = if segments.is_empty() {
            RustCallKind::Unknown
        } else {
            RustCallKind::Path { segments, absolute }
        };
        self.push_inv(node, callee, kind);
    }

    pub(super) fn push_inv(&mut self, node: Node<'_>, source_callee: String, kind: RustCallKind) {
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

    pub(super) fn walk_if_expression(&mut self, node: Node<'_>) {
        let prev = self.push_block();
        if let Some(cond) = node.child_by_field_name("condition") {
            self.walk(cond);
        }
        if let Some(cons) = node.child_by_field_name("consequence") {
            self.walk(cons);
        }
        self.block_id = prev;
        if let Some(alt) = node.child_by_field_name("alternative") {
            self.walk(alt);
        }
    }

    pub(super) fn walk_match_arm(&mut self, node: Node<'_>) {
        let prev = self.push_block();
        if let Some(mp) = node.child_by_field_name("pattern") {
            let mut cursor = mp.walk();
            for child in mp.named_children(&mut cursor) {
                if mp.child_by_field_name("condition") == Some(child) {
                    self.walk(child);
                } else {
                    record_pattern_bindings(
                        child,
                        self.source,
                        self.block_id,
                        child.start_byte(),
                        &mut self.out.locals,
                    );
                }
            }
        }
        if let Some(val) = node.child_by_field_name("value") {
            self.walk(val);
        }
        self.block_id = prev;
    }

    pub(super) fn walk_mod_item(&mut self, node: Node<'_>) {
        let Some(name) = node
            .child_by_field_name("name")
            .map(|n| clean_ident(&self.source[n.byte_range()]))
            .filter(|s| !s.is_empty())
        else {
            return;
        };
        if let Some(body) = node.child_by_field_name("body") {
            self.out
                .inline_mods
                .push((self.mod_path.clone(), name.clone()));
            self.mod_path.push(name);
            if self.caller_scope.is_none() && !self.in_expr_block {
                self.decl_scopes.insert(node.id(), self.mod_path.join("::"));
            }
            let (prev_impl, prev_caller, prev_block, prev_in) = (
                self.impl_type.take(),
                self.caller_scope.take(),
                self.push_block(),
                std::mem::replace(&mut self.in_expr_block, false),
            );
            self.walk_children(body);
            (
                self.block_id,
                self.caller_scope,
                self.impl_type,
                self.in_expr_block,
            ) = (prev_block, prev_caller, prev_impl, prev_in);
            self.mod_path.pop();
        } else {
            self.out.external_mods.push(RustExternalMod {
                mod_path: self.mod_path.clone(),
                name,
                explicit_path: extract_mod_path_attr(node, self.source),
            });
        }
    }

    pub(super) fn walk_function_item(&mut self, node: Node<'_>) {
        let Some(name) = node
            .child_by_field_name("name")
            .map(|n| clean_ident(&self.source[n.byte_range()]))
            .filter(|s| !s.is_empty())
        else {
            return;
        };
        let is_local_fn = self.caller_scope.is_some() || self.in_expr_block;
        let scope = self.canonical_scope(&name);
        self.decl_scopes.insert(node.id(), scope.clone());
        if is_local_fn {
            self.out.locals.push(RustLocalBinding {
                block_id: self.block_id,
                name: name.clone(),
                kind: RustLocalKind::LocalFn {
                    canonical_scope: scope.clone(),
                },
                declared_at: node.start_byte(),
            });
        }
        let owner_type = self.impl_type.clone().filter(|_| !is_local_fn);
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
            is_local_fn,
        });
        let (prev_caller, prev_block) = (self.caller_scope.replace(scope), self.push_block());
        record_fn_parameters(node, self.source, self.block_id, &mut self.out.locals);
        if let Some(body) = node.child_by_field_name("body") {
            self.walk_children(body);
        }
        (self.block_id, self.caller_scope) = (prev_block, prev_caller);
    }
}
