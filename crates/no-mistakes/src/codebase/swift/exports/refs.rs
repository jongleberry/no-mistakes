//! Calls and qualified references: what a Swift file reaches by `f(…)`, `Module.f(…)` and `Module.Type`.
use super::helpers::{is_ident, mark_qualified_member, text};
use super::{calls, Collector, SwiftCall};
use tree_sitter::Node;

impl Collector<'_> {
    pub(super) fn call(&mut self, node: Node<'_>) {
        let Some(callee) = node.named_child(0) else {
            return;
        };
        let src = self.src;
        let (module, name) = match callee.kind() {
            "simple_identifier" => (None, text(callee, src).trim().trim_matches('`')),
            "navigation_expression" => {
                let target = callee
                    .child_by_field_name("target")
                    .filter(|n| n.kind() == "simple_identifier");
                let suffix = callee
                    .child_by_field_name("suffix")
                    .and_then(|n| n.child_by_field_name("suffix"));
                match (target, suffix) {
                    (Some(t), Some(s)) => {
                        (Some(text(t, src).trim().to_owned()), text(s, src).trim())
                    }
                    _ => return,
                }
            }
            _ => return,
        };
        if module.is_none() && self.shadowed(name, callee.start_byte()) || !is_ident(name) {
            return;
        }
        let (args, trailing_closure) = calls::call_args(node, src);
        self.callees.insert(callee.id());
        self.out.calls.insert(SwiftCall {
            module,
            name: name.to_owned(),
            args,
            trailing_closure,
        });
    }

    pub(super) fn navigation(&mut self, node: Node<'_>) {
        let raw = text(node, self.src);
        let Some((lhs, rhs)) = raw.split_once('.') else {
            return;
        };
        let l = lhs.trim();
        let r = rhs
            .split(&['.', '(', '<', ' '][..])
            .next()
            .unwrap_or("")
            .trim();
        if is_ident(l) && is_ident(r) {
            if !self.callees.contains(&node.id()) {
                self.out.qualified_refs.insert((l.to_owned(), r.to_owned()));
            }
            mark_qualified_member(node, self.src, l, r, self.out);
        }
    }

    pub(super) fn user_type(&mut self, node: Node<'_>) {
        let raw = text(node, self.src);
        let parts: Vec<&str> = raw
            .split('.')
            .map(|s| s.split('<').next().unwrap_or("").trim())
            .collect();
        if parts.len() >= 2 && is_ident(parts[0]) && is_ident(parts[1]) {
            self.out
                .qualified_refs
                .insert((parts[0].to_owned(), parts[1].to_owned()));
            mark_qualified_member(node, self.src, parts[0], parts[1], self.out);
        }
    }
}
