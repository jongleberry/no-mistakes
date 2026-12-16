use super::literals::unwrap_ast;
use crate::flow_index::FlowIndex;
use oxc_ast::ast::{Expression, SwitchStatement};
use oxc_ast_visit::Visit;

impl FlowIndex {
    pub(super) fn record_switch_break(&mut self) {
        if self.current.is_none() {
            self.capture_cursor_switch_break();
        }
        if let Some(paths) = self.batch_paths() {
            if let Some(exits) = paths.switches.last_mut() {
                exits.append(&mut paths.live);
            }
        }
    }

    pub(super) fn walk_batch_switch<'a>(&mut self, stmt: &SwitchStatement<'a>) {
        if self.current.is_none() {
            self.walk_cursor_switch(stmt);
            return;
        }
        self.visit_expression(&stmt.discriminant);
        let Some(paths) = self.batch_paths() else {
            return;
        };
        paths.switches.push(Vec::new());
        let entry = std::mem::take(&mut paths.live);
        self.push();
        let mut has_default = false;
        for case in &stmt.cases {
            has_default |= case.test.is_none();
            if let Some(test) = &case.test {
                self.visit_expression(test);
                if let Some(paths) = self.batch_paths() {
                    paths.unsupported |= !matches!(
                        unwrap_ast(test),
                        Expression::StringLiteral(_)
                            | Expression::NumericLiteral(_)
                            | Expression::BooleanLiteral(_)
                            | Expression::NullLiteral(_)
                    );
                }
            }
            // Each case can match directly or be reached by fallthrough.
            self.batch_join(entry.clone());
            for statement in &case.consequent {
                self.visit_statement(statement);
            }
        }
        self.pop();
        if !has_default {
            self.batch_join(entry);
        }
        if let Some(paths) = self.batch_paths() {
            let exits = paths.switches.pop().expect("switch exit frame");
            paths.join(exits);
        }
    }
}
