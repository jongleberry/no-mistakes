use super::{reference, BranchGuard, ImportCollector};
use oxc_ast::ast::{ConditionalExpression, Expression, IfStatement};
use oxc_ast_visit::Visit;
use oxc_span::{GetSpan, Span};

impl ImportCollector {
    /// Visits an `if` test and notes what it proves inside each branch.
    pub fn visit_if_test(&mut self, statement: &IfStatement<'_>) {
        self.visit_expression(&statement.test);
        self.note_branch(&statement.test, true, statement.consequent.span());
        if let Some(alternate) = &statement.alternate {
            self.note_branch(&statement.test, false, alternate.span());
        }
    }

    /// Visits a ternary test and notes what it proves inside each arm.
    pub fn visit_conditional_test(&mut self, expression: &ConditionalExpression<'_>) {
        self.visit_expression(&expression.test);
        self.note_branch(&expression.test, true, expression.consequent.span());
        self.note_branch(&expression.test, false, expression.alternate.span());
    }

    fn note_branch<'a>(&mut self, test: &'a Expression<'a>, outcome: bool, branch: Span) {
        if !self.collect_value_flow {
            return;
        }
        let context = self.current_function_id();
        reference::implied_memberships(test, outcome, &mut |call| {
            let Some((collection, method)) = reference::collection(call) else {
                return;
            };
            self.branch_guards.push(BranchGuard {
                call: call.span.start,
                collection,
                method,
                context,
                // One byte early: a write can start where the branch starts
                // (`ok ? x = input : y`), and only writes after `from` count.
                from: branch.start.saturating_sub(1),
                until: branch.end,
            });
        });
    }

    /// Turns the noted branches into guards. This runs after the whole program
    /// is visited, because a closure written later can still write the subject.
    pub fn record_branch_identifier_guards(&mut self) {
        for guard in std::mem::take(&mut self.branch_guards) {
            let Some(kind) = self.closed_set_kind(guard.call, guard.collection, guard.method)
            else {
                continue;
            };
            self.push_call_guard(guard.call, 0, guard.context, guard.from, guard.until, kind);
        }
    }
}
