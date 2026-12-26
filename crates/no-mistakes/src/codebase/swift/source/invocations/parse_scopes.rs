use super::parse::WalkCtx;
use super::parse_helpers::{clean_ident, extract_type_name};
use super::parse_nav::extract_call_kind;
use super::parse_patterns::{collect_pattern_names, push_swift_local, record_pattern_bindings};
use super::types::{SwiftInvocation, SwiftLocalBinding, SwiftLocalKind};
use crate::codebase::lang_frontends::native_syntax_gaps::node_in_syntax_error;
use tree_sitter::Node;

impl WalkCtx<'_> {
    pub(super) fn record_call(&mut self, node: Node<'_>) {
        let Some(callee) = node.named_child(0) else {
            return;
        };
        let (source_callee, kind) = extract_call_kind(callee, self.source);
        self.out.invocations.push(SwiftInvocation {
            static_context: self.static_context,
            start_byte: node.start_byte(),
            end_byte: node.end_byte(),
            line: node.start_position().row as u32 + 1,
            owner_type: self.current_type(),
            caller_scope: self.caller_scope.clone(),
            block_id: self.block_id,
            source_callee,
            args: super::signature::arguments(node, self.source),
            kind,
            in_error_node: node_in_syntax_error(node),
        });
    }

    pub(super) fn walk_expr_stmt(&mut self, node: Node<'_>) {
        let prev_in = std::mem::replace(&mut self.in_expr_block, true);
        match node.kind() {
            "if_statement" => self.walk_if_statement(node),
            "guard_statement" => self.walk_guard_statement(node),
            "while_statement" => self.walk_while_statement(node),
            "for_statement" => self.walk_for_statement(node),
            "switch_entry" => self.walk_switch_entry(node),
            _ => self.walk_catch_block(node),
        }
        self.in_expr_block = prev_in;
    }

    pub(super) fn walk_while_statement(&mut self, node: Node<'_>) {
        self.walk_condition_stmt(node, false);
    }

    pub(super) fn walk_for_statement(&mut self, node: Node<'_>) {
        if let Some(coll) = node.child_by_field_name("collection") {
            self.walk(coll);
        }
        let prev = self.push_block();
        if let Some(item) = node.child_by_field_name("item") {
            record_pattern_bindings(
                item,
                self.source,
                self.block_id,
                node.start_byte(),
                &mut self.out.locals,
            );
        }
        let mut cursor = node.walk();
        for child in node.named_children(&mut cursor) {
            if node.child_by_field_name("collection") != Some(child)
                && node.child_by_field_name("item") != Some(child)
            {
                self.walk(child);
            }
        }
        self.block_id = prev;
    }

    pub(super) fn walk_switch_entry(&mut self, node: Node<'_>) {
        let prev = self.push_block();
        let mut cursor = node.walk();
        for child in node.named_children(&mut cursor) {
            if child.kind() == "switch_pattern" {
                record_pattern_bindings(
                    child,
                    self.source,
                    self.block_id,
                    child.start_byte(),
                    &mut self.out.locals,
                );
            } else {
                self.walk(child);
            }
        }
        self.block_id = prev;
    }

    pub(super) fn walk_catch_block(&mut self, node: Node<'_>) {
        let prev = self.push_block();
        let mut bound: Vec<String> = Vec::new();
        let mut has_error_pattern = false;
        let mut cursor = node.walk();
        for (idx, child) in node.children(&mut cursor).enumerate() {
            if !child.is_named() {
                continue;
            }
            if node.field_name_for_child(idx as u32) == Some("error") || child.kind() == "pattern" {
                has_error_pattern = true;
                collect_pattern_names(child, self.source, &mut bound);
            }
        }
        if !has_error_pattern {
            bound.push("error".to_string());
        }
        for name in bound {
            push_swift_local(name, self.block_id, node.start_byte(), &mut self.out.locals);
        }
        self.walk_children(node);
        self.block_id = prev;
    }
}

pub(super) fn record_lambda_params(
    node: Node<'_>,
    source: &str,
    block_id: usize,
    locals: &mut Vec<SwiftLocalBinding>,
) {
    let mut stack = vec![node];
    while let Some(cur) = stack.pop() {
        match cur.kind() {
            "lambda_parameter" => {
                let ty = cur
                    .child_by_field_name("type")
                    .and_then(|t| extract_type_name(t, source));
                let name_node = cur
                    .child_by_field_name("name")
                    .or_else(|| cur.child_by_field_name("external_name"));
                if let Some(n) = name_node {
                    push_param(
                        clean_ident(&source[n.byte_range()]),
                        ty,
                        cur.start_byte(),
                        block_id,
                        locals,
                    );
                } else {
                    let mut c = cur.walk();
                    for ch in cur.named_children(&mut c) {
                        if ch.kind() == "simple_identifier" {
                            push_param(
                                clean_ident(&source[ch.byte_range()]),
                                ty.clone(),
                                ch.start_byte(),
                                block_id,
                                locals,
                            );
                        }
                    }
                }
            }
            "lambda_function_type" | "lambda_function_type_parameters" => {
                let mut c = cur.walk();
                for ch in cur.named_children(&mut c) {
                    if matches!(
                        ch.kind(),
                        "lambda_function_type_parameters"
                            | "lambda_parameter"
                            | "simple_identifier"
                    ) {
                        stack.push(ch);
                    }
                }
            }
            "simple_identifier" => {
                push_param(
                    clean_ident(&source[cur.byte_range()]),
                    None,
                    cur.start_byte(),
                    block_id,
                    locals,
                );
            }
            _ => {}
        }
    }
}

pub(super) fn push_param(
    name: String,
    type_name: Option<String>,
    declared_at: usize,
    block_id: usize,
    locals: &mut Vec<SwiftLocalBinding>,
) {
    if !name.is_empty() && name != "_" {
        locals.push(SwiftLocalBinding {
            block_id,
            name,
            kind: SwiftLocalKind::Value { type_name },
            declared_at,
            is_member: false,
        });
    }
}
