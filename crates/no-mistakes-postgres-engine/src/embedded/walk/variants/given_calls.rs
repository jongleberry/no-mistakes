//! Calls that are given a statement which a helper returned.
//!
//! The walk has only a hole for that statement, so it cannot tell here what the
//! call does to it. It lowers the call like a statement of a helper and keeps it
//! with the hole; the projection runs it by the same rules (`helpers::program`).

use super::super::{BindingState, ScopeVisitor};
use super::escape_effects::{arguments, handed_values};
use super::Recovered;
use crate::embedded::helpers::{sentinel, GivenCall, GivenStep};
use no_mistakes_ts_facts::syntax_helpers::{byte_offset_to_line, unwrap_ts_wrappers};
use oxc_ast::ast::{CallExpression, Expression};

mod branches;
mod lowered;
pub(super) use branches::GivenTexts;

impl ScopeVisitor<'_> {
    /// Each returned statement that `call` gets, by name, except `composed`,
    /// whose new text the walk already wrote.
    pub(in crate::embedded::walk) fn given_calls(
        &self,
        call: &CallExpression<'_>,
        composed: Option<&String>,
    ) -> Vec<(String, GivenCall)> {
        // `.append(value)` copies the text of its argument.
        let appends = unwrap_ts_wrappers(&call.callee)
            .as_member_expression()
            .is_some_and(|member| {
                member
                    .static_property_name()
                    .is_some_and(|name| name == "append")
            });
        if appends || self.known_builder_consumer(call) {
            return Vec::new();
        }
        let mut given: Vec<(String, GivenCall)> = Vec::new();
        for name in self.returned_statements(arguments(call)) {
            let texts = self.returned_texts(&name);
            if composed != Some(&name)
                && given
                    .iter()
                    .all(|(known, _)| self.returned_texts(known) != texts)
            {
                let call = self.given_call(call, &name);
                given.push((name, call));
            }
        }
        given
    }

    /// The names of the returned statements that `values` hand over.
    fn returned_statements(&self, values: Vec<&Expression<'_>>) -> Vec<String> {
        let mut found = Vec::new();
        for value in handed_values(values) {
            for name in self.builder_result_names(value) {
                if !self.returned_texts(&name).is_empty() {
                    found.push(name);
                }
            }
        }
        found
    }

    /// Every text of `name` that starts with the hole of a helper's statement.
    /// The rules for tracked builders cover any other text.
    pub(in crate::embedded::walk) fn returned_texts(&self, name: &str) -> Vec<String> {
        let Some(binding) = self
            .binding(name)
            .filter(|binding| binding.initialized && binding.builder_identity.is_none())
        else {
            return Vec::new();
        };
        let mut texts: Vec<String> = Vec::new();
        let variants = binding.variants.iter().flatten().map(|value| &value.sql);
        for text in binding.sql.iter().chain(variants) {
            if self.returned_by(text).is_some() && !texts.contains(text) {
                texts.push(text.clone());
            }
        }
        texts
    }

    /// The helper call whose statement `text` starts with.
    fn returned_by(&self, text: &str) -> Option<usize> {
        let (range, index) = sentinel::find_all(text).into_iter().next()?;
        let sites = self.imported_sites.borrow();
        (range.start == 0 && sites.returns_statement(index)).then_some(index)
    }

    pub(in crate::embedded::walk) fn apply_given_calls(&mut self, given: Vec<(String, GivenCall)>) {
        for (name, call) in given {
            let position = call.span.0;
            self.apply_given_step(&name, GivenStep::Call(call), position);
        }
    }

    pub(in crate::embedded::walk) fn escape_returned_statement(&mut self, name: &str, at: u32) {
        let texts = self.returned_texts(name);
        if texts.is_empty() {
            return;
        }
        let line = byte_offset_to_line(self.source, at as usize);
        let repeated = self.append_crosses_function(name)
            || texts.iter().any(|text| self.outlives_the_walked_code(text));
        self.apply_given_step(name, GivenStep::Escaped { at, line, repeated }, at);
    }

    fn apply_given_step(&mut self, name: &str, step: GivenStep, position: u32) {
        for text in self.returned_texts(name) {
            let changed = {
                let mut sites = self.imported_sites.borrow_mut();
                let (root, mut steps) = sites.split(&text);
                steps.push(step.clone());
                sites.after(&root, steps)
            };
            // Every name that holds the statement sees the change.
            for binding in self.scopes.iter_mut().flat_map(|scope| scope.values_mut()) {
                change(binding, &text, &changed, position);
            }
        }
    }
}

/// Replaces `text` in one binding.
fn change(binding: &mut BindingState, text: &str, changed: &str, position: u32) {
    for value in binding.variants.iter_mut().flatten() {
        if value.sql == text {
            replace(value, changed, position);
        }
    }
    if binding.sql.as_deref() == Some(text) {
        binding.sql = Some(changed.to_string());
    }
}

fn replace(value: &mut Recovered, changed: &str, position: u32) {
    let (before, after) = (value.sql.len(), changed.len());
    value.origins.resize(after, position);
    value.invocations =
        std::mem::take(&mut value.invocations).remap(|at| if at == before { after } else { at });
    value.sql = changed.to_string();
}
