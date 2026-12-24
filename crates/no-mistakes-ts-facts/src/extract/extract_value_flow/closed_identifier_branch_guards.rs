use super::super::super::completion::statement_completes;
use super::{reference, BranchGuard, GuardKind, ImportCollector};
use oxc_ast::ast::{ConditionalExpression, Expression, IfStatement, Statement};
use oxc_ast_visit::Visit;
use oxc_span::GetSpan;

impl ImportCollector {
    /// Notes a loop, so that a write anywhere in it can reach a use in it.
    pub fn note_loop(&mut self, span: oxc_span::Span) {
        if self.collect_value_flow {
            self.value_flow
                .identifiers
                .loops
                .push((span.start, span.end));
        }
    }

    /// Visits an `if` test and notes what it proves inside each branch.
    pub fn visit_if_test(&mut self, statement: &IfStatement<'_>) {
        self.visit_expression(&statement.test);
        self.note_arm(&statement.test, true, &statement.consequent);
        if let Some(alternate) = &statement.alternate {
            self.note_arm(&statement.test, false, alternate);
        }
    }

    /// Visits a ternary test and notes what it proves inside each arm.
    pub fn visit_conditional_test(&mut self, expression: &ConditionalExpression<'_>) {
        self.visit_expression(&expression.test);
        self.note_arm(&expression.test, true, &expression.consequent);
        self.note_arm(&expression.test, false, &expression.alternate);
    }

    /// Notes what holds after each `if` of a statement list that one arm
    /// always leaves: the rest of the list runs only through the other arm.
    pub fn note_exit_guards<'a>(&mut self, statements: &'a [Statement<'a>]) {
        if !self.collect_value_flow {
            return;
        }
        let Some(until) = statements.last().map(|last| last.span().end) else {
            return;
        };
        for statement in statements {
            let Statement::IfStatement(branch) = statement else {
                continue;
            };
            let outcome = if !statement_completes(&branch.consequent) {
                false
            } else if branch
                .alternate
                .as_ref()
                .is_some_and(|alternate| !statement_completes(alternate))
            {
                true
            } else {
                continue;
            };
            self.note_membership(&branch.test, outcome, branch.span.end, until);
        }
    }

    fn note_arm<'a>(&mut self, test: &'a Expression<'a>, outcome: bool, arm: &impl GetSpan) {
        let span = arm.span();
        // One byte early: a write can start where the arm starts
        // (`ok ? x = input : y`), and only writes after `from` count.
        self.note_membership(test, outcome, span.start.saturating_sub(1), span.end);
    }

    fn note_membership<'a>(
        &mut self,
        test: &'a Expression<'a>,
        outcome: bool,
        from: u32,
        until: u32,
    ) {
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
                from,
                until,
            });
        });
    }

    /// Turns the noted tests into guards. This runs after the whole program is
    /// visited, because a function written later can still write the subject.
    pub fn record_branch_identifier_guards(&mut self) {
        for guard in std::mem::take(&mut self.branch_guards) {
            let Some(captured) = self.finite_guard_calls.get(&guard.call) else {
                continue;
            };
            let kind = GuardKind::ClosedSet {
                collection: guard.collection,
                method: guard.method,
                scope: captured.collection_scope,
            };
            self.push_call_guard(guard.call, 0, guard.context, guard.from, guard.until, kind);
        }
    }
}
