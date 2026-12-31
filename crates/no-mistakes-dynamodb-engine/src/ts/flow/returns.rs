mod alias;
mod carried;
mod cursor;
mod key;
mod properties;
pub(super) use properties::spread_alias;

use super::super::{control_flow::name, literals::unwrap_ast};
use super::expressions::Outcomes;
use crate::flow_index::{Binding, FlowIndex, CURSOR};
use cursor::ReturnCursor;
use oxc_ast::ast::{Expression, ReturnStatement};
use rustc_hash::{FxHashMap, FxHashSet};

struct ReturnProperty {
    bindings: Vec<Binding>,
    uncertain: bool,
    cursors: Vec<ReturnCursor>,
}

impl FlowIndex {
    pub(super) fn visit_flow_return(&mut self, stmt: &ReturnStatement<'_>) {
        self.record_batch_return(stmt);
        if let Some(value) = &stmt.argument {
            self.with_exit(true, |flow| {
                if !flow.forwards_selected_cursor(value) {
                    flow.visit_return_value(value);
                }
            });
            self.credit_matched_item_return(value);
        }
        self.record_pending_cursor_loss();
        self.cursor_flow.live = false;
        if let Some(paths) = self.batch_paths() {
            paths.break_to(None);
        }
    }

    fn visit_return_value(&mut self, value: &Expression<'_>) {
        let Expression::ObjectExpression(object) = unwrap_ast(value) else {
            let property = self.visit_return_property_value(value);
            self.reconcile_cursors(std::iter::once(&property));
            self.record_returned_property(property, false, &FxHashSet::default());
            return;
        };
        let mut properties = FxHashMap::default();
        let may_supply_cursor = self.capture_return_properties(object, &mut properties);
        // Each property keeps the binding it captured, but later properties
        // may have mutated the object behind that binding.
        self.reconcile_cursors(properties.values());
        let forwarded_responses = self.responses_without_known_cursor_loss(properties.values());
        for property in properties.into_values() {
            self.record_returned_property(property, may_supply_cursor, &forwarded_responses);
        }
    }

    fn record_returned_property(
        &mut self,
        property: ReturnProperty,
        may_supply_cursor: bool,
        forwarded_responses: &FxHashSet<usize>,
    ) {
        for binding in property.bindings {
            if matches!(binding, Binding::SavedItems(call) if forwarded_responses.contains(&call)) {
                continue;
            }
            self.record_returned_binding(binding, property.uncertain, may_supply_cursor);
        }
    }

    pub(super) fn return_binding(&self, value: &Expression<'_>) -> Option<Binding> {
        match unwrap_ast(value) {
            Expression::StaticMemberExpression(member) if member.property.name == "Items" => {
                self.field(&name(&member.object)?, "Items")
            }
            Expression::AssignmentExpression(assignment) if assignment.operator.is_assign() => {
                self.binding(assignment.left.get_identifier_name()?)
            }
            _ => self.binding(&name(value)?),
        }
    }

    fn record_returned_binding(
        &mut self,
        binding: Binding,
        uncertain: bool,
        may_supply_cursor: bool,
    ) {
        match binding {
            Binding::Call(key) if !uncertain => {
                let response = self.calls.entry(key).or_default();
                response.returned = true;
                if let Some(state) = self.mutations.get(&key) {
                    response.loss.unread |= state.removed;
                    response.loss.stripped |= state.stripped;
                    response.ambiguous_items |=
                        state.possible_cursor_strip && state.read & CURSOR == 0;
                }
            }
            Binding::SavedItems(key) => {
                let Some(state) = self.mutations.get(&key) else {
                    return;
                };
                if state.cursor_accounted_for() || state.attempted_cursor_read {
                    return;
                }
                let response = self.calls.entry(key).or_default();
                if !state.owes_key() {
                    // A separate exit returning the whole page cannot verify
                    // what the helper did on this items-only exit.
                    response.ambiguous_items |= response.helper_received_key;
                    return;
                }
                if may_supply_cursor || uncertain {
                    // Unknown return keys may themselves carry the cursor.
                    response.ambiguous_items |= may_supply_cursor || state.possible_cursor_strip;
                } else {
                    response.definite_items_return = true;
                    if state.possible_cursor_strip {
                        response.loss.unread |= CURSOR;
                    }
                }
            }
            _ => {}
        }
    }
}
