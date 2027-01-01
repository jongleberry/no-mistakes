use super::{Expr, Reader, Stmt};
use ruff_python_ast::{helpers::Truthiness, CmpOp, StmtIf, UnaryOp};

pub(super) struct Arm<'a> {
    pub test: Option<&'a Expr>,
    pub body: &'a [Stmt],
    pub guarded: bool,
    pub condition: Option<bool>,
}

impl Reader<'_> {
    pub(super) fn truth(&self, expr: &Expr) -> Option<bool> {
        match expr {
            Expr::UnaryOp(op) if op.op == UnaryOp::Not => self.truth(&op.operand).map(|v| !v),
            Expr::Name(_) | Expr::Attribute(_) if self.name(expr) == "typing.TYPE_CHECKING" => {
                Some(false)
            }
            // Test runners import modules under their own names.
            Expr::Compare(c) if c.ops.len() == 1 => {
                let left = c.first_operand();
                let right = c.comparators().first()?;
                if main_guard(left, right) || main_guard(right, left) {
                    match c.ops[0] {
                        CmpOp::Eq => Some(false),
                        CmpOp::NotEq => Some(true),
                        _ => None,
                    }
                } else {
                    None
                }
            }
            _ => Truthiness::from_expr(expr, |_| false).into_bool(),
        }
    }

    // Include a fallthrough path for joining bindings, even without an else.
    pub(super) fn arms<'a>(&self, branch: &'a StmtIf) -> Vec<Arm<'a>> {
        let first = (Some(branch.test.as_ref()), branch.body.as_slice());
        let rest = branch
            .elif_else_clauses
            .iter()
            .map(|c| (c.test.as_ref(), c.body.as_slice()));
        let mut guarded = false;
        let mut arms = Vec::new();
        for (test, body) in std::iter::once(first).chain(rest).chain([(None, &[][..])]) {
            let condition = test.map_or(Some(true), |expr| self.truth(expr));
            arms.push(Arm {
                test,
                body: if condition == Some(false) { &[] } else { body },
                guarded,
                condition,
            });
            if condition == Some(true) {
                break;
            }
            guarded |= condition.is_none();
        }
        arms
    }
}

fn main_guard(name: &Expr, value: &Expr) -> bool {
    name.as_name_expr().is_some_and(|n| n.id == "__name__")
        && value
            .as_string_literal_expr()
            .is_some_and(|s| s.value.to_str() == "__main__")
}
