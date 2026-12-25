use no_mistakes_ts_facts::fx::FxHashSet;
use oxc_ast::ast::{AssignmentExpression, AssignmentTarget, Expression, Program};
use oxc_ast_visit::{walk, Visit};
use oxc_semantic::{Semantic, SymbolId};

/// Symbols assigned `new ...` in a file (for example page objects created in `beforeEach`).
pub(super) fn collect_hook_objects<'ast>(
    program: &'ast Program<'ast>,
    semantic: &Semantic<'ast>,
) -> FxHashSet<SymbolId> {
    let mut visitor = HookObjects {
        semantic,
        objects: FxHashSet::default(),
    };
    visitor.visit_program(program);
    visitor.objects
}

struct HookObjects<'a, 'ast> {
    semantic: &'a Semantic<'ast>,
    objects: FxHashSet<SymbolId>,
}

impl<'ast> Visit<'ast> for HookObjects<'_, 'ast> {
    fn visit_assignment_expression(&mut self, assign: &AssignmentExpression<'ast>) {
        let AssignmentTarget::AssignmentTargetIdentifier(id) = &assign.left else {
            walk::walk_assignment_expression(self, assign);
            return;
        };
        let mut right = assign.right.get_inner_expression();
        while let Expression::AwaitExpression(awaited) = right {
            right = awaited.argument.get_inner_expression();
        }
        if matches!(right, Expression::NewExpression(_)) {
            if let Some(symbol) = id
                .reference_id
                .get()
                .and_then(|ref_id| self.semantic.scoping().get_reference(ref_id).symbol_id())
            {
                self.objects.insert(symbol);
            }
        }
        walk::walk_assignment_expression(self, assign);
    }
}
