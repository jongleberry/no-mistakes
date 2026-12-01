use super::{bindings, PythonVisitor, Visitor};
use ruff_python_ast::Comprehension;

impl PythonVisitor {
    pub(super) fn visit_comp(
        &mut self,
        generators: &[Comprehension],
        deferred: bool,
        body: impl FnOnce(&mut Self),
    ) {
        let [first, rest @ ..] = generators else {
            return;
        };
        self.visit_expr(&first.iter);
        let saved_fns = deferred.then(|| std::mem::take(&mut self.fn_stack));
        let saved_loops = deferred.then(|| std::mem::take(&mut self.loop_stack));
        let previous = self.temporary_shadows.len();
        self.loop_stack.push("for");
        self.visit_expr(&first.target);
        self.temporary_shadows
            .extend(bindings::target_names(&first.target));
        for cond in &first.ifs {
            self.visit_expr(cond);
        }
        for gen in rest {
            self.visit_expr(&gen.iter);
            self.visit_expr(&gen.target);
            self.temporary_shadows
                .extend(bindings::target_names(&gen.target));
            for cond in &gen.ifs {
                self.visit_expr(cond);
            }
        }
        body(self);
        self.temporary_shadows.truncate(previous);
        self.loop_stack.pop();
        if let Some(loops) = saved_loops {
            self.loop_stack = loops;
        }
        if let Some(fns) = saved_fns {
            self.fn_stack = fns;
        }
    }
}
