use super::parse::WalkCtx;
use super::types::{CSharpCallKind, CSharpLocalKind};
use tree_sitter::Node;

impl WalkCtx<'_> {
    pub(super) fn walk_if(&mut self, node: Node<'_>) {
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

    pub(super) fn walk_directive(&mut self, node: Node<'_>) {
        let test = node.child_by_field_name("condition");
        let alternative = node.child_by_field_name("alternative");
        let active = test.and_then(|condition| {
            let (name, positive) =
                super::super::csharp_exports_scope::branch_condition(condition, self.source);
            name.parse::<bool>().ok().map(|value| value == positive)
        });
        let mut cursor = node.walk();
        for child in node.named_children(&mut cursor) {
            let in_alternative = Some(child) == alternative;
            if Some(child) == test || active == Some(in_alternative) {
                continue;
            }
            let calls = self.out.invocations.len();
            let decls = self.out.decls.len();
            let bindings = self.out.locals.len();
            let functions = self.out.local_fn_bindings.len();
            self.walk(child);
            if active.is_none() {
                // Without the build symbols neither arm is a proven call path.
                // Keep shadowing, but do not let the last visited branch choose
                // a receiver type or restore a local function during overload indexing.
                self.out.local_fn_bindings.truncate(functions);
                for binding in &mut self.out.locals[bindings..] {
                    if matches!(binding.kind, CSharpLocalKind::LocalFn { .. }) {
                        binding.declared_at = 0;
                    }
                    binding.kind = CSharpLocalKind::Value { type_name: None };
                }
                for call in &mut self.out.invocations[calls..] {
                    call.kind = CSharpCallKind::Conditional;
                }
                for decl in &mut self.out.decls[decls..] {
                    decl.conditional = true;
                }
            }
        }
    }
}
