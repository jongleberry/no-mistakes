use super::super::control_flow::name;
use crate::flow_index::{Binding, FlowIndex, CURSOR};
use oxc_ast::ast::{Expression, ObjectPropertyKind, ReturnStatement};
use oxc_ast_visit::Visit;

impl FlowIndex {
    pub(super) fn visit_flow_return<'a>(&mut self, stmt: &ReturnStatement<'a>) {
        self.record_batch_return(stmt);
        if let Some(value) = &stmt.argument {
            if !self.forwards_selected_cursor(value) {
                self.visit_expression(value);
            }
        }
        self.return_response(stmt);
        if let Some(paths) = self.batch_paths() {
            paths.break_to(None);
        }
    }

    fn returned_value(&mut self, value: &Expression<'_>) {
        match name(value).and_then(|id| self.binding(&id)) {
            Some(Binding::Call(key)) => {
                let response = self.calls.entry(key).or_default();
                response.returned = true;
                if let Some(state) = self.mutations.get(&key) {
                    response.loss.unread |= state.removed;
                    response.loss.stripped |= state.stripped;
                    response.ambiguous_items |=
                        state.possible_cursor_strip && state.read & CURSOR == 0;
                }
            }
            Some(Binding::SavedItems(key))
                if self.mutations.get(&key).is_some_and(|state| {
                    state.possible_cursor_strip
                        && state.read & CURSOR == 0
                        && !state.attempted_cursor_read
                }) =>
            {
                self.calls.entry(key).or_default().loss.unread |= CURSOR;
            }
            _ => {}
        }
    }

    pub(super) fn return_response(&mut self, stmt: &ReturnStatement<'_>) {
        if let Some(value) = &stmt.argument {
            self.returned_value(value);
            if let Expression::ObjectExpression(obj) = value {
                for prop in &obj.properties {
                    if let ObjectPropertyKind::ObjectProperty(p) = prop {
                        self.returned_value(&p.value);
                    }
                }
            }
        }
    }
}
