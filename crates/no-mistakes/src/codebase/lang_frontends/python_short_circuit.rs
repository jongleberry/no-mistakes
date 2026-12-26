impl<'a> Reader<'a> {
    fn boolean(&mut self, op: &'a ruff_python_ast::ExprBoolOp) {
        let mut exits: Option<Branch> = None;
        for (index, value) in op.values.iter().enumerate() {
            self.visit_expr(value);
            if index + 1 == op.values.len() {
                break;
            }
            if let Expr::BooleanLiteral(flag) = value {
                if flag.value == matches!(op.op, ruff_python_ast::BoolOp::Or) {
                    break;
                }
                continue;
            }
            // An unknown operand may stop evaluation before the next write.
            match &mut exits {
                Some(state) => state.merge(Branch::save(self), self),
                None => exits = Some(Branch::save(self)),
            }
        }
        if let Some(mut state) = exits {
            state.merge(Branch::save(self), self);
            state.restore(self);
        }
    }

    fn conditional_expression(&mut self, branch: &'a ruff_python_ast::ExprIf) {
        self.visit_expr(&branch.test);
        if let Expr::BooleanLiteral(flag) = &*branch.test {
            self.visit_expr(if flag.value {
                &branch.body
            } else {
                &branch.orelse
            });
            return;
        }
        let initial = Branch::save(self);
        self.visit_expr(&branch.body);
        let mut joined = Branch::save(self);
        initial.restore(self);
        self.visit_expr(&branch.orelse);
        joined.merge(Branch::save(self), self);
        joined.restore(self);
    }
}
