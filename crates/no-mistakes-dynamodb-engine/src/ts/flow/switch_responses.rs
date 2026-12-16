use super::expressions::State;
use crate::flow_index::{Binding, FlowIndex};
use oxc_ast::ast::{Statement, SwitchStatement};
use oxc_ast_visit::Visit;

pub(crate) struct CursorSwitch {
    function_base: usize,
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
                self.scopes[owner].insert(name.to_owned(), value);
            }
        }
    }

    pub(in crate::ts) fn capture_cursor_switch_break(&mut self) {
        if self.in_cursor_switch() {
            let state = self.expression_state();
            self.install_expression_state(state.clone());
            self.cursor_switches
                .last_mut()
                .expect("cursor switch frame")
                .breaks
                .push(state);
        }
    }

    pub(in crate::ts) fn walk_cursor_switch<'a>(&mut self, stmt: &SwitchStatement<'a>) {
        self.visit_expression(&stmt.discriminant);
        self.cursor_switches.push(CursorSwitch {
            function_base: self.function_base,
            breaks: Vec::new(),
        });
        self.push();

        // A direct entry sees the tests evaluated before its match. The
        // default entry sees every test and fallthrough sees none of them.
        let entries: Vec<_> = stmt
            .cases
            .iter()
            .map(|case| {
                case.test.as_ref().map(|test| {
                    self.visit_expression(test);
                    let state = self.expression_state();
                    self.install_expression_state(state.clone());
                    state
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
        self.install_expression_state(outgoing.unwrap_or(unmatched));
        self.pop();
    }

    fn walk_cursor_case<'a>(&mut self, statements: &[Statement<'a>]) -> Option<State> {
        for statement in statements {
            self.visit_statement(statement);
            if leaves_case(statement) {
                return None;
            }
        }
        Some(self.expression_state())
    }
}

fn leaves_case(statement: &Statement<'_>) -> bool {
    match statement {
        Statement::ReturnStatement(_) | Statement::ThrowStatement(_) => true,
        Statement::BreakStatement(statement) => statement.label.is_none(),
        Statement::BlockStatement(block) => block.body.last().is_some_and(leaves_case),
        Statement::IfStatement(branch) => {
            leaves_case(&branch.consequent) && branch.alternate.as_ref().is_some_and(leaves_case)
        }
        _ => false,
    }
}
