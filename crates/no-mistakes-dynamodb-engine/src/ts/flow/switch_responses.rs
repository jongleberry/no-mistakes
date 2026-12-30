use super::expressions::State;
use crate::flow_index::{Binding, FlowIndex};
use oxc_ast::ast::{Expression, Statement, SwitchStatement};
use oxc_ast_visit::Visit;

pub(crate) struct CursorSwitch {
    function_base: usize,
    scope_depth: usize,
    try_depth: usize,
    breaks: Vec<State>,
}

impl FlowIndex {
    pub(super) fn in_cursor_switch(&self) -> bool {
        self.current.is_none()
            && self
                .cursor_switches
                .last()
                .is_some_and(|frame| frame.function_base == self.function_base)
    }

    pub(in crate::ts) fn bind_outer_switch_assignment(
        &mut self,
        name: &str,
        value: Option<Binding>,
    ) {
        if self.in_cursor_switch() {
            if let Some(owner) = self.enclosing_binding_scope(name) {
                let frame = self.cursor_switches.last().expect("cursor switch frame");
                let previous = self.scopes[owner].get(name).copied().flatten();
                let value = if frame.try_depth > 0 && previous != value {
                    // A try or catch assignment may be bypassed. Keep every
                    // possible origin when the exceptional edge is unmodeled.
                    self.join_response_bindings(previous, value)
                } else {
                    value
                };
                self.scopes[owner].insert(name.to_owned(), value);
            }
        }
    }

    pub(in crate::ts) fn capture_cursor_switch_break(&mut self) {
        if self.in_cursor_switch() {
            let mut state = self.expression_state();
            self.install_expression_state(state.clone());
            let frame = self
                .cursor_switches
                .last_mut()
                .expect("cursor switch frame");
            state.bindings.truncate(frame.scope_depth);
            frame.breaks.push(state);
        }
    }

    pub(in crate::ts) fn walk_cursor_switch(&mut self, stmt: &SwitchStatement<'_>) {
        self.visit_expression(&stmt.discriminant);
        let presence = self.carried_presence_tests(&stmt.discriminant);
        let boolean = self.exact_carried_keys(&stmt.discriminant).is_empty();
        self.push();
        self.cursor_switches.push(CursorSwitch {
            function_base: self.function_base,
            scope_depth: self.scopes.len(),
            try_depth: 0,
            breaks: Vec::new(),
        });

        // A direct entry sees the tests evaluated before its match. The
        // default entry sees every test and fallthrough sees none of them.
        let entries: Vec<_> = stmt
            .cases
            .iter()
            .map(|case| {
                case.test.as_ref().map(|test| {
                    self.visit_expression(test);
                    let mut matched = self.expression_state();
                    self.install_expression_state(matched.clone());
                    if let Some((calls, present)) = &presence {
                        if !boolean && self.absence_literal(test) {
                            for &call in calls {
                                matched.mutations.entry(call).or_default().cursor_absent = true;
                            }
                        } else if let (true, Expression::BooleanLiteral(value)) = (boolean, test) {
                            // Matching true excludes false from the remaining
                            // cases only when the discriminant is boolean.
                            let absent = if value.value != *present {
                                &mut matched.mutations
                            } else {
                                &mut self.mutations
                            };
                            for &call in calls {
                                absent.entry(call).or_default().cursor_absent = true;
                            }
                        }
                    }
                    matched
                })
            })
            .collect();
        let unmatched = self.expression_state();
        let mut fallthrough = None;
        for (case, direct) in stmt.cases.iter().zip(entries) {
            let direct = direct.unwrap_or_else(|| unmatched.clone());
            let entry = self.join_expression_states(Some(direct), fallthrough.take());
            self.install_expression_state(entry.expect("switch case entry"));
            fallthrough = self.walk_cursor_case(&case.consequent);
        }

        // Returning cases publish their own findings. Only paths that reach
        // the join contribute response bindings or field mutations here.
        let frame = self.cursor_switches.pop().expect("cursor switch frame");
        let mut outgoing = if stmt.cases.iter().all(|case| case.test.is_some()) {
            self.join_expression_states(fallthrough, Some(unmatched.clone()))
        } else {
            fallthrough
        };
        for path in frame.breaks {
            outgoing = self.join_expression_states(outgoing, Some(path));
        }
        if outgoing.is_none() {
            self.terminal_cursor_switches.insert(stmt.span.start);
        } else {
            self.terminal_cursor_switches.remove(&stmt.span.start);
        }
        self.install_expression_state(outgoing.unwrap_or(unmatched));
        self.pop();
    }

    pub(in crate::ts) fn enter_cursor_try(&mut self) -> Option<usize> {
        let index = self
            .in_cursor_switch()
            .then(|| self.cursor_switches.len() - 1)?;
        self.cursor_switches[index].try_depth += 1;
        Some(index)
    }

    pub(in crate::ts) fn leave_cursor_try(&mut self, index: Option<usize>) {
        if let Some(index) = index {
            self.cursor_switches[index].try_depth -= 1;
        }
    }

    fn walk_cursor_case(&mut self, statements: &[Statement<'_>]) -> Option<State> {
        let mut continues = true;
        for statement in statements {
            // A declaration's body can run through an earlier call even when
            // the declaration follows a terminal statement.
            if continues || matches!(statement, Statement::FunctionDeclaration(_)) {
                self.visit_statement(statement);
                continues &= !self.leaves_cursor_case(statement);
            }
        }
        continues.then(|| self.expression_state())
    }

    pub(super) fn leaves_cursor_case(&self, statement: &Statement<'_>) -> bool {
        match statement {
            Statement::ReturnStatement(_) | Statement::ThrowStatement(_) => true,
            Statement::BreakStatement(statement) => statement.label.is_none(),
            Statement::BlockStatement(block) => block
                .body
                .last()
                .is_some_and(|stmt| self.leaves_cursor_case(stmt)),
            Statement::IfStatement(branch) => {
                self.leaves_cursor_case(&branch.consequent)
                    && branch
                        .alternate
                        .as_ref()
                        .is_some_and(|stmt| self.leaves_cursor_case(stmt))
            }
            Statement::SwitchStatement(switch) => {
                self.terminal_cursor_switches.contains(&switch.span.start)
            }
            _ => false,
        }
    }
}
