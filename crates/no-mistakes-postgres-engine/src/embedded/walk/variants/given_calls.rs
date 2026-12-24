//! Calls that are given a statement which a helper returned.
//!
//! The walk has only a hole for that statement, so it cannot tell here what the
//! call does to it. It lowers the call like a statement of a helper and keeps it
//! with the hole; the projection runs it by the same rules (`helpers::program`).

use super::super::{BindingState, ScopeVisitor};
use super::escape_effects::{arguments, handed_values};
use super::Recovered;
use crate::embedded::helpers::{sentinel, GivenCall};
use crate::embedded::EmbeddedSqlKind;
use no_mistakes_ts_facts::syntax_helpers::{byte_offset_to_line, unwrap_ts_wrappers};
use oxc_ast::ast::{BindingPattern, CallExpression, Expression, VariableDeclarator};

mod lowered;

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
                if let Some(held) = self.held_statements(&name) {
                    found.extend(held.iter().cloned());
                } else if !self.returned_texts(&name).is_empty() {
                    found.push(name);
                }
            }
        }
        found
    }

    /// Every text of `name` that starts with the hole of a helper's statement.
    /// The rules for tracked builders cover any other text.
    fn returned_texts(&self, name: &str) -> Vec<String> {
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
        // Alternatives are not read inside a loop.
        let branch = self.control_depth > 0 && self.loop_depth == 0;
        for (name, call) in given {
            for text in self.returned_texts(&name) {
                let Some(index) = self.returned_by(&text) else {
                    continue;
                };
                let line = byte_offset_to_line(self.source, call.span.0 as usize);
                let changed = {
                    let mut sites = self.imported_sites.borrow_mut();
                    // A lone hole may still be a string, which no call can change.
                    if text == sentinel::encode(index) {
                        sentinel::encode(sites.given(index, call.clone()))
                    } else {
                        let after = sites.given_after(index, call.clone(), line);
                        format!("{text}{}", sentinel::encode(after))
                    }
                };
                // Every name that holds the statement sees the change.
                for binding in self.scopes.iter_mut().flat_map(|scope| scope.values_mut()) {
                    change(binding, &text, &changed, call.span.0, branch);
                }
            }
        }
    }

    /// Remembers a variable that starts as an object or array holding a returned
    /// statement: a call that gets the variable can reach the statement.
    pub(super) fn note_statement_holder(&mut self, declaration: &VariableDeclarator<'_>) {
        let (BindingPattern::BindingIdentifier(id), Some(init)) =
            (&declaration.id, &declaration.init)
        else {
            return;
        };
        if !matches!(
            unwrap_ts_wrappers(init),
            Expression::ObjectExpression(_) | Expression::ArrayExpression(_)
        ) {
            return;
        }
        let held = self.returned_statements(vec![init]);
        if let Some(scope) = self
            .capture_scope(id.name.as_str())
            .filter(|_| !held.is_empty())
        {
            self.statement_holders
                .insert((scope, id.name.to_string()), held);
        }
    }

    fn held_statements(&self, name: &str) -> Option<&Vec<String>> {
        let scope = self.capture_scope(name)?;
        self.statement_holders.get(&(scope, name.to_string()))
    }
}

/// Replaces `text` in one binding. `branch`: leaving the branch restores the
/// alternatives but not the plain text, so only they can say on which path the
/// call was made.
fn change(binding: &mut BindingState, text: &str, changed: &str, position: u32, branch: bool) {
    let mut alternatives = false;
    for value in binding.variants.iter_mut().flatten() {
        if value.sql == text {
            replace(value, changed, position);
            alternatives = true;
        }
    }
    if binding.sql.as_deref() != Some(text) {
        return;
    }
    if branch && alternatives {
        binding.sql = None;
        binding.kind = EmbeddedSqlKind::Dynamic;
    } else {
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
