use super::parse::WalkCtx;
use super::types::CSharpCallKind;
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
            if Some(child) == test || active == Some(Some(child) == alternative) {
                continue;
            }
            let calls = self.out.invocations.len();
            let decls = self.out.decls.len();
            self.walk(child);
            if active.is_none() {
                // Without the build symbols neither arm is a proven call path.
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
