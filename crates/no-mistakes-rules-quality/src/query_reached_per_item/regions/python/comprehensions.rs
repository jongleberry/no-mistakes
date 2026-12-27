use super::{bindings, Expr, PythonVisitor, Visitor};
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
        // Generator construction evaluates the outer iterable immediately.
        self.visit_expr(&first.iter);
        let outer = self.deferred_body;
        self.deferred_body |= deferred;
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
        self.deferred_body = outer;
        self.temporary_shadows.truncate(previous);
        self.loop_stack.pop();
        if let Some(loops) = saved_loops {
            self.loop_stack = loops;
        }
        if let Some(fns) = saved_fns {
            self.fn_stack = fns;
        }
    }

    // A direct synchronous consumer or argument expansion iterates now.
    // Passing an iterator to an arbitrary function need not run its body.
    pub(super) fn visit_consumed_generator(
        &mut self,
        function: &Expr,
        argument: &Expr,
        index: usize,
        shadowed: bool,
    ) -> bool {
        let generator = match argument {
            Expr::Starred(starred) => &*starred.value,
            Expr::Generator(_) if index == 0 => {
                let consumes = match function {
                    Expr::Name(name) if !shadowed => matches!(
                        name.id.as_str(),
                        "sum"
                            | "all"
                            | "any"
                            | "list"
                            | "set"
                            | "dict"
                            | "tuple"
                            | "frozenset"
                            | "sorted"
                    ),
                    Expr::Attribute(attr) => {
                        attr.attr.as_str() == "join" && self.receiver(&attr.value) == Some("str")
                    }
                    _ => false,
                };
                if !consumes {
                    return false;
                }
                argument
            }
            _ => return false,
        };
        let Expr::Generator(generator) = generator else {
            return false;
        };
        if generator.generators.iter().any(|part| part.is_async) {
            return false;
        }
        self.visit_comp(&generator.generators, false, |visitor| {
            visitor.visit_expr(&generator.elt);
        });
        true
    }
}
