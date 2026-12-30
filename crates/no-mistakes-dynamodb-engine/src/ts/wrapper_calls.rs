//! Calls to functions that forward a DynamoDB call.

use super::local_clients::LocalClientIndex;
use super::visit::TsCollector;
use crate::facts::{DynamoOperationFact, DynamoPaginationState};
use oxc_ast::ast::{BindingIdentifier, Expression};
use rustc_hash::FxHashSet;

#[derive(Default)]
pub(super) struct Judged {
    /// Bindings of the functions whose own call was recorded.
    functions: FxHashSet<u32>,
    /// Set for the one fact about to be recorded for a call to such a function.
    pub(super) next_call: bool,
}

impl TsCollector<'_> {
    /// A function's name, and the binding that tells it from others so named.
    pub(super) fn function_name(&self, id: &BindingIdentifier<'_>) -> (String, u32) {
        let binding = self.local_clients.binding_id(id.span.start);
        (id.name.as_str().to_owned(), binding)
    }

    pub(super) fn note_recorded(&mut self, fact: &mut DynamoOperationFact, start: u32) {
        fact.judged_at_definition = std::mem::take(&mut self.judged.next_call);
        // The same local helper received its own page key. Its operation is
        // known, but the argument need not become ExclusiveStartKey.
        if fact.judged_at_definition
            && fact.pagination == DynamoPaginationState::ContinuationTokenDropped
            && self
                .local_clients
                .bindings
                .get(&start)
                .is_some_and(|binding| {
                    self.flow
                        .cursor_arguments
                        .contains(&(start as usize, *binding))
                })
        {
            fact.pagination = DynamoPaginationState::Unknown;
            fact.ambiguous_pagination_response = true;
        }
        if let Some((name, binding)) = &self.current_fn {
            self.judged.functions.insert(*binding);
            self.wrapper_ops
                .entry(name.clone())
                .or_insert(fact.operation);
        }
    }

    /// Whether the callee can only be a function whose own call was recorded.
    /// A configured wrapper forwards what it is given, so it never is.
    pub(super) fn calls_judged_function(&self, callee: &Expression<'_>, name: &str) -> bool {
        let Expression::Identifier(id) = callee else {
            return false;
        };
        !self.imports.custom_wrappers.contains(name)
            && self
                .local_clients
                .bindings
                .get(&id.span.start)
                .is_some_and(|binding| {
                    self.judged.functions.contains(binding)
                        && self.local_clients.names_one_value(*binding)
                })
    }
}

impl LocalClientIndex {
    pub(in crate::ts) fn is_stable_key(&self, binding: u32) -> bool {
        !self.has_eval_or_with && !self.reassigned.contains(&binding)
    }

    /// Declared once and never written, so a use of it means that declaration.
    pub(in crate::ts) fn names_one_value(&self, binding: u32) -> bool {
        self.is_stable_key(binding) && !self.redeclared.contains(&binding)
    }
}
