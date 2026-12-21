use super::parse::WalkCtx;
use super::parse_helpers::clean_ident;
use super::types::{SwiftLocalBinding, SwiftLocalKind};
use tree_sitter::Node;

impl WalkCtx<'_> {
    pub(super) fn walk_if_statement(&mut self, node: Node<'_>) {
        let prev = self.push_block();
        let mut in_else = false;
        let mut pending_bindings: Vec<String> = Vec::new();
        let mut cursor = node.walk();
        for (idx, child) in node.children(&mut cursor).enumerate() {
            if child.kind() == "else" {
                self.block_id = prev;
                in_else = true;
                continue;
            }
            if !child.is_named() {
                continue;
            }
            let field = node.field_name_for_child(idx as u32);
            if !in_else && (field == Some("bound_identifier") || child.kind() == "pattern") {
                collect_pattern_names(child, self.source, &mut pending_bindings);
            } else if !in_else && child.kind() == "statements" {
                for name in pending_bindings.drain(..) {
                    push_swift_local(
                        name,
                        self.block_id,
                        child.start_byte(),
                        &mut self.out.locals,
                    );
                }
                self.walk(child);
            } else {
                self.walk(child);
            }
        }
        self.block_id = prev;
    }

    pub(super) fn walk_guard_statement(&mut self, node: Node<'_>) {
        let outer = self.block_id;
        let prev = self.push_block();
        let mut bound_names: Vec<String> = Vec::new();
        let mut cursor = node.walk();
        for (idx, child) in node.children(&mut cursor).enumerate() {
            if !child.is_named() {
                continue;
            }
            let field = node.field_name_for_child(idx as u32);
            if field == Some("bound_identifier") || child.kind() == "pattern" {
                collect_pattern_names(child, self.source, &mut bound_names);
            } else {
                self.walk(child);
            }
        }
        for name in bound_names {
            push_swift_local(name, outer, node.end_byte(), &mut self.out.locals);
        }
        self.block_id = prev;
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
