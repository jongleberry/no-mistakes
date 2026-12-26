use super::parse::WalkCtx;
use super::parse_scope::is_std_expr_macro;
use super::types::{RustCallKind, RustLocalKind, RustTypeRef};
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
        let (wrapped, remap): (String, OffsetMap) = if short_name == "matches" {
            let Some(built) = build_matches_wrapper(tt, self.source) else {
                return;
            };
            built
        } else {
            if inner.trim().is_empty() {
                return;
            }
            let (prefix, suffix) = if short_name == "vec" {
                ("fn __m() { [", "]; }")
            } else {
                ("fn __m() { (", "); }")
            };
            (
                format!("{prefix}{inner}{suffix}"),
                OffsetMap::single(prefix.len(), inner_start),
            )
        };
        let parsed = MACRO_PARSER.with(|p| p.borrow_mut().parse(&wrapped, None));
        let Some(tree) = parsed else {
            self.push_inv(node, format!("{macro_text}!"), RustCallKind::Unknown);
            return;
        };
        let before = self.out.invocations.len();
        let locals_before = self.out.locals.len();
        let decls_before = self.out.decls.len();
        let parent_err = node_in_syntax_error(node);
        let mut macro_decl_scopes = crate::fx::fx_map();
        let mut sub = WalkCtx {
            source: &wrapped,
            mod_path: self.mod_path.clone(),
            impl_type: self.impl_type.clone(),
            impl_block: self.impl_block,
            impl_type_is_concrete: self.impl_type_is_concrete,
            impl_is_trait: self.impl_is_trait,
            caller_scope: self.caller_scope.clone(),
            block_id: self.block_id,
            in_expr_block: true,
            decl_scopes: &mut macro_decl_scopes,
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
            inv.start_byte = remap.map(inv.start_byte);
            inv.end_byte = remap.map(inv.end_byte);
            inv.line = line_at_byte(self.source, inv.start_byte);
            inv.in_error_node = inv.in_error_node || parent_err;
            if let RustCallKind::Method {
                receiver_type: Some(RustTypeRef::CallReturn { call_offset, .. }),
                ..
            } = &mut inv.kind
            {
                *call_offset = remap.map(*call_offset);
            }
        }
        for local in &mut self.out.locals[locals_before..] {
            local.declared_at = remap.map(local.declared_at);
            if let RustLocalKind::Value {
                type_ref: Some(RustTypeRef::CallReturn { call_offset, .. }),
            } = &mut local.kind
            {
                *call_offset = remap.map(*call_offset);
            }
        }
        for decl in &mut self.out.decls[decls_before..] {
            decl.start_byte = remap.map(decl.start_byte);
        }
        if tree.root_node().has_error() && self.out.invocations.len() == before {
            self.push_inv(node, format!("{macro_text}!"), RustCallKind::Unknown);
        }
    }
}

struct OffsetMap {
    a_len: usize,
    split: usize,
    a_origin: usize,
    b_start: usize,
    b_origin: usize,
}

impl OffsetMap {
    fn single(prefix_len: usize, origin: usize) -> Self {
        Self {
            a_len: prefix_len,
            split: usize::MAX,
            a_origin: origin,
            b_start: 0,
            b_origin: 0,
        }
    }

    fn map(&self, wrapped_byte: usize) -> usize {
        if wrapped_byte <= self.split {
            wrapped_byte.saturating_sub(self.a_len) + self.a_origin
        } else {
            wrapped_byte.saturating_sub(self.b_start) + self.b_origin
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

fn build_matches_wrapper(tt: Node<'_>, source: &str) -> Option<(String, OffsetMap)> {
    let inner_start = tt.start_byte() + 1;
    let inner_end = tt.end_byte().saturating_sub(1);
    let mut cursor = tt.walk();
    let Some(comma) = tt.children(&mut cursor).find(|c| c.kind() == ",") else {
        let slice = source.get(inner_start..inner_end)?;
        return (!slice.trim().is_empty()).then(|| {
            let prefix = "fn __m() { (";
            (
                format!("{prefix}{slice}); }}"),
                OffsetMap::single(prefix.len(), inner_start),
            )
        });
    };
    let scrutinee = source.get(inner_start..comma.start_byte())?;
    let rest_origin = comma.end_byte();
    let rest = source.get(rest_origin..inner_end)?;
    let (p1, p2) = ("fn __m() { match (", ") { ");
    let split = p1.len() + scrutinee.len();
    Some((
        format!("{p1}{scrutinee}{p2}{rest} => () }} }}"),
        OffsetMap {
            a_len: p1.len(),
            split,
            a_origin: inner_start,
            b_start: split + p2.len(),
            b_origin: rest_origin,
        },
    ))
}
