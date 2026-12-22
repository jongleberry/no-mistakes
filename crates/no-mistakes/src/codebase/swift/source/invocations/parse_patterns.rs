use super::parse::WalkCtx;
use super::parse_helpers::clean_ident;
use super::types::{SwiftLocalBinding, SwiftLocalKind};
use tree_sitter::Node;

impl WalkCtx<'_> {
    pub(super) fn walk_if_statement(&mut self, node: Node<'_>) {
        self.walk_condition_stmt(node, false);
    }

    pub(super) fn walk_guard_statement(&mut self, node: Node<'_>) {
        self.walk_condition_stmt(node, true);
    }

    pub(super) fn walk_condition_stmt(&mut self, node: Node<'_>, export_after: bool) {
        let outer = self.block_id;
        let prev = self.push_block();
        let (mut in_else, mut saw_eq) = (false, false);
        let mut pending: Vec<String> = Vec::new();
        let mut exported: Vec<String> = Vec::new();
        let mut cursor = node.walk();
        for (idx, child) in node.children(&mut cursor).enumerate() {
            if child.kind() == "else" {
                self.block_id = outer;
                in_else = true;
                pending.clear();
                saw_eq = false;
                continue;
            }
            if !child.is_named() {
                if !in_else && !pending.is_empty() {
                    if child.kind() == "=" {
                        saw_eq = true;
                    } else if matches!(child.kind(), "," | "{") {
                        flush_swift_locals(
                            &mut pending,
                            self.block_id,
                            child.start_byte(),
                            &mut self.out.locals,
                        );
                        saw_eq = false;
                    }
                }
                continue;
            }
            let field = node.field_name_for_child(idx as u32);
            if !in_else && (field == Some("bound_identifier") || child.kind() == "pattern") {
                let before = pending.len();
                collect_pattern_names(child, self.source, &mut pending);
                if export_after {
                    exported.extend_from_slice(&pending[before..]);
                }
                saw_eq = false;
            } else if !in_else && child.kind() == "statements" {
                flush_swift_locals(
                    &mut pending,
                    self.block_id,
                    child.start_byte(),
                    &mut self.out.locals,
                );
                saw_eq = false;
                self.walk(child);
            } else if !in_else && saw_eq && !pending.is_empty() {
                self.walk(child);
                flush_swift_locals(
                    &mut pending,
                    self.block_id,
                    child.end_byte(),
                    &mut self.out.locals,
                );
                saw_eq = false;
            } else {
                self.walk(child);
            }
        }
        if export_after {
            flush_swift_locals(&mut exported, outer, node.end_byte(), &mut self.out.locals);
        }
        self.block_id = prev;
    }
}

pub(super) fn record_pattern_bindings(
    node: Node<'_>,
    source: &str,
    block_id: usize,
    declared_at: usize,
    locals: &mut Vec<SwiftLocalBinding>,
) {
    let mut names = Vec::new();
    collect_pattern_names(node, source, &mut names);
    for name in names {
        push_swift_local(name, block_id, declared_at, locals);
    }
}

pub(super) fn collect_pattern_names(node: Node<'_>, source: &str, out: &mut Vec<String>) {
    let mut stack = vec![node];
    while let Some(cur) = stack.pop() {
        match cur.kind() {
            "pattern" => {
                if let Some(bound) = cur.child_by_field_name("bound_identifier") {
                    out.push(clean_ident(&source[bound.byte_range()]));
                }
                let mut c = cur.walk();
                let named: Vec<_> = cur.named_children(&mut c).collect();
                if named.is_empty() && cur.child_by_field_name("bound_identifier").is_none() {
                    out.push(clean_ident(&source[cur.byte_range()]));
                } else {
                    for child in named {
                        if cur.child_by_field_name("bound_identifier") != Some(child)
                            && !matches!(
                                child.kind(),
                                "type_annotation" | "user_type" | "type_identifier"
                            )
                        {
                            stack.push(child);
                        }
                    }
                }
            }
            "simple_identifier" => {
                out.push(clean_ident(&source[cur.byte_range()]));
            }
            "switch_pattern" | "value_binding_pattern" | "tuple_pattern" | "pattern_item" => {
                let mut c = cur.walk();
                for child in cur.named_children(&mut c) {
                    if !matches!(
                        child.kind(),
                        "type_annotation" | "user_type" | "type_identifier"
                    ) {
                        stack.push(child);
                    }
                }
            }
            _ => {}
        }
    }
}

pub(super) fn flush_swift_locals(
    names: &mut Vec<String>,
    block_id: usize,
    declared_at: usize,
    locals: &mut Vec<SwiftLocalBinding>,
) {
    for name in names.drain(..) {
        push_swift_local(name, block_id, declared_at, locals);
    }
}

pub(super) fn push_swift_local(
    name: String,
    block_id: usize,
    declared_at: usize,
    locals: &mut Vec<SwiftLocalBinding>,
) {
    if !name.is_empty() && name != "_" {
        locals.push(SwiftLocalBinding {
            block_id,
            name,
            kind: SwiftLocalKind::Value { type_name: None },
            declared_at,
            is_member: false,
        });
    }
}
