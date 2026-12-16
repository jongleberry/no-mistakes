use crate::flow_index::FlowIndex;
use oxc_ast::ast::{Statement, SwitchStatement};
use oxc_ast_visit::Visit;

impl FlowIndex {
    pub(in crate::ts) fn capture_cursor_switch_break(&mut self) {
        if let Some(exits) = self.switch_cursor_breaks.last_mut() {
            exits.push(self.mutations.clone());
        }
    }

    pub(in crate::ts) fn walk_cursor_switch<'a>(&mut self, stmt: &SwitchStatement<'a>) {
        self.visit_expression(&stmt.discriminant);
        let mut direct = self.mutations.clone();
        let mut fallthrough = None;
        let mut has_default = false;
        self.switch_cursor_breaks.push(Vec::new());
        self.push();
        for case in &stmt.cases {
            self.mutations = direct.clone();
            if let Some(test) = &case.test {
                self.visit_expression(test);
                direct = self.mutations.clone();
            } else {
                has_default = true;
            }
            if let Some(previous) = fallthrough.take() {
                self.join_mutations(previous);
            }
            let mut reaches_next_case = true;
            for statement in &case.consequent {
                self.visit_statement(statement);
                if leaves_case(statement) {
                    reaches_next_case = false;
                    break;
                }
            }
            fallthrough = reaches_next_case.then(|| std::mem::take(&mut self.mutations));
        }
        self.pop();

        // A case that returns has already published loss on that path, and
        // cannot change the cursor state of another case's break or fallthrough.
        let mut exits = self
            .switch_cursor_breaks
            .pop()
            .expect("switch cursor break frame");
        exits.extend(fallthrough);
        if !has_default {
            exits.push(direct);
        }
        let mut exits = exits.into_iter();
        self.mutations = exits.next().unwrap_or_default();
        for exit in exits {
            self.join_mutations(exit);
        }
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
