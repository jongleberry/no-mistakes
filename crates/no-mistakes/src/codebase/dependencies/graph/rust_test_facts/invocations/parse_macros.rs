use super::parse::WalkCtx;
use super::types::RustCallKind;
use crate::codebase::lang_frontends::native_syntax_gaps::node_in_syntax_error;
use std::cell::RefCell;
use tree_sitter::{Node, Parser};

thread_local! {
    static MACRO_PARSER: RefCell<Parser> = RefCell::new({
        let mut parser = Parser::new();
        parser
            .set_language(&tree_sitter_rust::LANGUAGE.into())
            .expect("compatible Rust grammar");
        parser
    });
}

fn is_std_expr_macro(name: &str) -> bool {
    matches!(
        name,
        "assert"
            | "assert_eq"
            | "assert_ne"
            | "debug_assert"
            | "debug_assert_eq"
            | "debug_assert_ne"
            | "println"
            | "eprintln"
            | "print"
            | "eprint"
            | "format"
            | "format_args"
            | "write"
            | "writeln"
            | "panic"
            | "todo"
            | "unimplemented"
            | "unreachable"
            | "dbg"
            | "vec"
            | "matches"
    )
}

impl WalkCtx<'_> {
    pub(super) fn walk_macro_invocation(&mut self, node: Node<'_>) {
        let Some(macro_node) = node.child_by_field_name("macro") else {
            return;
        };
        let macro_text = self.source[macro_node.byte_range()].trim();
        let short_name = macro_text.rsplit("::").next().unwrap_or(macro_text);
        if !is_std_expr_macro(short_name) {
            self.push_inv(node, format!("{macro_text}!"), RustCallKind::Unknown);
            return;
        }
        let mut cursor = node.walk();
        let Some(tt) = node
            .named_children(&mut cursor)
            .find(|c| c.kind() == "token_tree")
        else {
            self.push_inv(node, format!("{macro_text}!"), RustCallKind::Unknown);
            return;
        };
        let raw = &self.source[tt.byte_range()];
        if raw.len() < 2 {
            return;
        }
        let inner = &raw[1..raw.len() - 1];
        let inner_start = tt.start_byte() + 1;
        let expr_slice = if short_name == "matches" {
            matches_scrutinee_slice(tt, self.source)
        } else {
            inner
        };
        if expr_slice.trim().is_empty() {
            return;
        }
        let (prefix, suffix) = if short_name == "vec" {
            ("fn __m() { [", "]; }")
        } else {
            ("fn __m() { (", "); }")
        };
        let wrapped = format!("{prefix}{expr_slice}{suffix}");
        let parsed = MACRO_PARSER.with(|p| p.borrow_mut().parse(&wrapped, None));
        let Some(tree) = parsed else {
            self.push_inv(node, format!("{macro_text}!"), RustCallKind::Unknown);
            return;
        };
        let before = self.out.invocations.len();
        let parent_err = node_in_syntax_error(node);
        let mut sub = WalkCtx {
            source: &wrapped,
            mod_path: self.mod_path.clone(),
            impl_type: self.impl_type.clone(),
            caller_scope: self.caller_scope.clone(),
            block_id: self.block_id,
            in_expr_block: true,
            out: self.out,
        };
        if let Some(body) = tree
            .root_node()
            .named_child(0)
            .and_then(|f| f.child_by_field_name("body"))
        {
            sub.walk_children(body);
        }
        for inv in &mut self.out.invocations[before..] {
            inv.start_byte = inv.start_byte.saturating_sub(prefix.len()) + inner_start;
            inv.end_byte = inv.end_byte.saturating_sub(prefix.len()) + inner_start;
            inv.line = line_at_byte(self.source, inv.start_byte);
            inv.in_error_node = inv.in_error_node || parent_err;
        }
        if tree.root_node().has_error() && self.out.invocations.len() == before {
            self.push_inv(node, format!("{macro_text}!"), RustCallKind::Unknown);
        }
    }
}

fn line_at_byte(source: &str, byte: usize) -> u32 {
    let clamped = byte.min(source.len());
    source.as_bytes()[..clamped]
        .iter()
        .filter(|&&b| b == b'\n')
        .count() as u32
        + 1
}

fn matches_scrutinee_slice<'a>(tt: Node<'_>, source: &'a str) -> &'a str {
    let inner_start = tt.start_byte() + 1;
    let mut cursor = tt.walk();
    let end = tt
        .children(&mut cursor)
        .find(|c| c.kind() == ",")
        .map_or(tt.end_byte().saturating_sub(1), |c| c.start_byte());
    source.get(inner_start..end).unwrap_or("")
}
