use super::super::super::completion::statement_completes;
use super::{reference, BranchGuard, GuardKind, GuardPlace, ImportCollector};
use oxc_ast::ast::{ConditionalExpression, Expression, IfStatement, Statement};
use oxc_ast_visit::Visit;
use oxc_span::{GetSpan, Span};

impl ImportCollector {
    /// Notes a loop, so that a write anywhere in it can reach a use in it.
    pub fn note_loop(&mut self, span: Span) {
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
        let consequent = statement.consequent.span();
        self.note_arm(&statement.test, true, consequent, consequent.start);
        if let Some(alternate) = &statement.alternate {
            self.note_arm(&statement.test, false, alternate.span(), consequent.start);
        }
    }

    /// Visits a ternary test and notes what it proves inside each arm.
    pub fn visit_conditional_test(&mut self, expression: &ConditionalExpression<'_>) {
        self.visit_expression(&expression.test);
        let consequent = expression.consequent.span();
        let alternate = expression.alternate.span();
        self.note_arm(&expression.test, true, consequent, consequent.start);
        self.note_arm(&expression.test, false, alternate, consequent.start);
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
            let consequent = branch.consequent.span();
            let (outcome, left) = if !statement_completes(&branch.consequent) {
                (false, consequent)
            } else {
                match &branch.alternate {
                    Some(alternate) if !statement_completes(alternate) => (true, alternate.span()),
                    _ => continue,
                }
            };
            let range = (branch.span.end, until);
            self.note_membership(&branch.test, outcome, (left.start, left.end), range);
        }
    }

    /// `first` is where the arms start; the other arm ends before this one.
    fn note_arm<'a>(&mut self, test: &'a Expression<'a>, outcome: bool, arm: Span, first: u32) {
        // One byte early: a write can start where the arm starts
        // (`ok ? x = input : y`), and only writes after `from` count.
        let from = arm.start.saturating_sub(1);
        self.note_membership(test, outcome, (first, arm.start), (from, arm.end));
    }

    fn note_membership<'a>(
        &mut self,
        test: &'a Expression<'a>,
        outcome: bool,
        skipped: (u32, u32),
        (from, until): (u32, u32),
    ) {
        if !self.collect_value_flow {
            return;
        }
        let context = self.current_function_id();
        reference::implied_memberships(test, outcome, &mut |call| {
            let Some((collection, method)) = reference::collection(call) else {
                return;
            };
            self.branch_guards.checks.insert(call.span.end);
            self.branch_guards.tests.push(BranchGuard {
                call: call.span.start,
                collection,
                method,
                place: GuardPlace {
                    context,
                    checked: call.span.end,
                    skipped,
                    from,
                    until,
                },
            });
        });
    }

    /// Turns the noted tests into guards. This runs after the whole program is
    /// visited, because a function written later can still write the subject.
    pub fn record_branch_identifier_guards(&mut self) {
        for guard in std::mem::take(&mut self.branch_guards.tests) {
            let Some(captured) = self.finite_guard_calls.get(&guard.call) else {
                continue;
            };
            let kind = GuardKind::ClosedSet {
                collection: guard.collection,
                method: guard.method,
                scope: captured.collection_scope,
            };
            self.push_call_guard(guard.call, 0, guard.place, kind);
        }
    }
}
