//! The continuations of `if` and `switch` arms.
use super::helpers::{empty, nonempty, Targets};
use super::walk::Uses;
use crate::native_retry::{branches, Path};
use crate::ts::literals::unwrap_ast;
use oxc_ast::ast::Expression;
use oxc_ast_visit::Visit;
use oxc_syntax::operator::BinaryOperator;

impl<'a> Uses<'_, 'a, '_, '_> {
    pub(super) fn switch_stmt(
        &mut self,
        s: &oxc_ast::ast::SwitchStatement<'a>,
        t: Targets,
    ) -> Path {
        let mut arm = Targets {
            broken: t.next,
            ..t
        };
        let mut result = None;
        for case in s.cases.iter().rev() {
            arm.next = self.block(&case.consequent, arm);
            result = Some(result.map_or(arm.next, |other| branches(arm.next, other)));
        }
        let path = result.unwrap_or(t.next);
        if s.cases.iter().any(|c| c.test.is_none()) {
            path
        } else {
            branches(path, t.next)
        }
    }

    // A parked slot is also compared with null or undefined.
    fn tests_slot(&self, test: &Expression<'_>, equal: bool) -> bool {
        let Some(name) = self.slot else {
            return false;
        };
        let Expression::BinaryExpression(e) = unwrap_ast(test) else {
            return false;
        };
        let operator = match e.operator {
            BinaryOperator::StrictEquality | BinaryOperator::Equality => equal,
            BinaryOperator::StrictInequality | BinaryOperator::Inequality => !equal,
            _ => false,
        };
        operator
            && unwrap_ast(&e.left).is_specific_id(name)
            && (matches!(unwrap_ast(&e.right), Expression::NullLiteral(_))
                || unwrap_ast(&e.right).is_undefined())
    }

    pub(super) fn branch(&mut self, i: &oxc_ast::ast::IfStatement<'a>, t: Targets) -> Path {
        let names = [Some(self.pending), self.slot];
        if self.in_scope {
            let flow = self.scan.flow;
            if self.tests_slot(&i.test, false)
                || names
                    .into_iter()
                    .flatten()
                    .any(|n| nonempty(flow, &i.test, n))
            {
                return self.statement(&i.consequent, t);
            }
            if self.tests_slot(&i.test, true)
                || names.into_iter().flatten().any(|n| empty(flow, &i.test, n))
            {
                return i
                    .alternate
                    .as_ref()
                    .map_or(t.next, |a| self.statement(a, t));
            }
            self.found = false;
            self.visit_expression(&i.test);
            if self.found {
                return Path::Preserve;
            }
        }
        branches(
            self.statement(&i.consequent, t),
            i.alternate
                .as_ref()
                .map_or(t.next, |a| self.statement(a, t)),
        )
    }
}
