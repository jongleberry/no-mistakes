use super::{bindings, Expr, PythonVisitor, Visitor};
use ruff_python_ast::{CmpOp, Comprehension, ExprCall, ExprCompare, StmtAssign};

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
        if deferred {
            self.visit_expr(&first.iter);
        } else {
            self.visit_iterable(&first.iter, first.is_async);
        }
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
            self.visit_iterable(&gen.iter, gen.is_async);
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

    // A generator expression in an iterable position runs as part of this
    // operation. Constructing one to store or return still defers the body.
    pub(super) fn visit_iterable(&mut self, expr: &Expr, asynchronous: bool) {
        if let Expr::Generator(generator) = expr {
            if asynchronous || !generator.generators.iter().any(|part| part.is_async) {
                self.visit_comp(&generator.generators, false, |visitor| {
                    visitor.visit_expr(&generator.elt);
                });
                return;
            }
        }
        self.visit_expr(expr);
    }

    pub(super) fn visit_assignment(&mut self, assign: &StmtAssign) {
        if assign
            .targets
            .iter()
            .any(|target| matches!(target, Expr::Tuple(_) | Expr::List(_)))
        {
            self.visit_iterable(&assign.value, false);
        } else {
            self.visit_expr(&assign.value);
        }
        for target in &assign.targets {
            self.visit_expr(target);
        }
    }

    pub(super) fn visit_comparison(&mut self, compare: &ExprCompare) {
        for (index, operand) in compare.operands.iter().enumerate() {
            if index > 0 && matches!(compare.ops[index - 1], CmpOp::In | CmpOp::NotIn) {
                self.visit_iterable(operand, false);
            } else {
                self.visit_expr(operand);
            }
        }
    }

    pub(super) fn consumes(
        &self,
        call: &ExprCall,
        callee: &str,
        index: usize,
        shadowed: bool,
    ) -> bool {
        if !shadowed && matches!(callee, "reduce" | "functools.reduce") {
            return index == 1;
        }
        if callee == "dict.fromkeys" && self.binding("dict").is_none() {
            return index == 0;
        }
        match &*call.func {
            Expr::Name(name) if !shadowed && index == 0 => match name.id.as_str() {
                // With multiple arguments these compare the arguments themselves.
                "min" | "max" => call.arguments.args.len() == 1,
                "sum" | "all" | "any" | "list" | "set" | "dict" | "tuple" | "frozenset"
                | "sorted" | "bytes" | "bytearray" => true,
                _ => false,
            },
            Expr::Attribute(attr) => match (self.receiver(&attr.value), attr.attr.as_str()) {
                (Some("str"), "join")
                | (Some("list"), "extend")
                | (Some("dict"), "update" | "fromkeys") => index == 0,
                (
                    Some("set"),
                    "difference"
                    | "difference_update"
                    | "intersection"
                    | "intersection_update"
                    | "isdisjoint"
                    | "issubset"
                    | "issuperset"
                    | "symmetric_difference"
                    | "symmetric_difference_update"
                    | "union"
                    | "update",
                ) => true,
                _ => false,
            },
            _ => false,
        }
    }
}
