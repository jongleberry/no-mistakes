//! Whether a local binding's value flows from an unbounded identifier source.
use super::Bindings;
use no_mistakes_ts_facts::extract::ValueExpression;
use no_mistakes_ts_facts::fx::FxHashSet;
use std::path::{Path, PathBuf};

/// A write of a name and the member read from it. The position is the end of an
/// assignment, or the start of the declaration for the initial value.
type JudgedWrite = (PathBuf, usize, String, u32, Vec<String>);

#[derive(Default)]
pub(super) struct Seen {
    pub(super) bindings: FxHashSet<(usize, String, u32)>,
    pub(super) calls: FxHashSet<(u32, u32, String)>,
    /// Writes found to hold no open value. Without these, writes that read their
    /// own name are judged in every order, which takes factorial time.
    pub(super) judged: FxHashSet<JudgedWrite>,
}

impl Bindings<'_> {
    pub fn flows_unbounded(&self, file: &Path, scope: usize, name: &str, at: u32) -> bool {
        self.flows_unbounded_path(file, scope, name, at, &[])
    }

    /// `name` itself, or its member at `members`.
    pub fn member_flows_unbounded(
        &self,
        file: &Path,
        scope: usize,
        name: &str,
        at: u32,
        members: &[String],
    ) -> bool {
        let path: Vec<_> = members.iter().map(String::as_str).collect();
        self.flows_unbounded_path(file, scope, name, at, &path)
    }

    fn flows_unbounded_path(
        &self,
        file: &Path,
        scope: usize,
        name: &str,
        at: u32,
        path: &[&str],
    ) -> bool {
        let mut seen = Seen::default();
        if self.widened_finite_string_flow(file, scope, name, at, &mut seen) {
            return true;
        }
        if let Some(unbounded) = self.assignment_unbounded(file, scope, name, at, path, &mut seen) {
            return unbounded;
        }
        if self.facts.get_ts_facts(file).is_some_and(|ts| {
            ts.value_flow
                .identifiers
                .mutated_each_parameters
                .get(&scope)
                .is_some_and(|names| names.contains(name))
        }) {
            return false;
        }
        let Some(binding) = self.value(file, scope, name, at) else {
            return if path.is_empty() {
                self.parameter_at(file, scope, name, at)
            } else {
                self.unbound_root(file, name, Some(scope), at, path, &mut seen)
            };
        };
        seen.bindings
            .insert((binding.scope, binding.name.clone(), binding.declared_at));
        if path.is_empty() {
            self.expr_unbounded(file, &binding.value, &mut seen)
        } else {
            self.member_unbounded(file, &binding.value, path, &mut seen)
        }
    }

    /// An open parameter named `name` visible from `scope`. A parameter of that
    /// exact scope decides; another function's parameter of the same name does
    /// not. An unresolved scope (0) keeps the file-wide name match. A
    /// `number`-annotated parameter is not an identifier source.
    pub fn parameter(&self, file: &Path, scope: usize, name: &str) -> bool {
        if scope == 0 {
            return self.has_parameter_name(file, name);
        }
        self.scoped_parameters(file, scope, name)
            .iter()
            .any(|parameter| !self.closed_type(file, parameter))
    }

    /// Every parameter of this exact scope and name is numeric or catalog typed.
    pub fn closed_parameter(&self, file: &Path, scope: usize, name: &str) -> bool {
        let named = self.scoped_parameters(file, scope, name);
        scope != 0
            && !named.is_empty()
            && named
                .iter()
                .all(|parameter| self.closed_type(file, parameter))
    }

    /// A parameter in this exact scope whose default holds no unbounded source.
    pub fn plain_parameter(&self, file: &Path, scope: usize, name: &str) -> bool {
        self.scoped_parameters(file, scope, name)
            .iter()
            .any(|parameter| !self.expr_unbounded(file, &parameter.default, &mut Seen::default()))
    }

    pub(super) fn expr_unbounded(
        &self,
        file: &Path,
        value: &ValueExpression,
        seen: &mut Seen,
    ) -> bool {
        if self.env(file, value, &[]).is_some() {
            return true;
        }
        match value {
            ValueExpression::Named {
                name,
                scope,
                offset,
                ..
            } => self.named_unbounded(file, name, scope.unwrap_or(0), *offset, seen),
            ValueExpression::Member(inner, key) => {
                self.member_unbounded(file, inner, &[key.as_str()], seen)
            }
            ValueExpression::Awaited(inner) => self.expr_unbounded(file, inner, seen),
            ValueExpression::Call(start, end) if self.numeric_parameter_bounds_only => {
                super::super::helpers::value_call_at(self.facts, file, *start, *end).is_some_and(
                    |call| {
                        call.arguments.is_empty()
                            && matches!(&call.callee, ValueExpression::Member(receiver, method)
                                if method == "toString"
                                    && self.expr_unbounded(file, receiver, seen)
                                    && !self.identifier_return(file, call, true))
                    },
                )
            }
            ValueExpression::Derived(parts) => parts
                .iter()
                .any(|part| self.expr_unbounded(file, part, seen)),
            ValueExpression::Either(left, right)
            | ValueExpression::ShortCircuit(_, left, right)
            | ValueExpression::Nullish(left, right)
            | ValueExpression::Default(left, right) => {
                self.expr_unbounded(file, left, seen) || self.expr_unbounded(file, right, seen)
            }
            _ => false,
        }
    }

    fn named_unbounded(
        &self,
        file: &Path,
        name: &str,
        scope: usize,
        at: u32,
        seen: &mut Seen,
    ) -> bool {
        if self.widened_finite_string_flow(file, scope, name, at, seen) {
            return true;
        }
        if let Some(unbounded) = self.assignment_unbounded(file, scope, name, at, &[], seen) {
            return unbounded;
        }
        let Some(binding) = self.value(file, scope, name, at) else {
            return self.parameter_at(file, scope, name, at);
        };
        let key = (binding.scope, binding.name.clone(), binding.declared_at);
        if !seen.bindings.insert(key.clone()) {
            return false;
        }
        let found = self.query_projection(file, scope, name, at)
            || self.expr_unbounded(file, &binding.value, seen);
        seen.bindings.remove(&key);
        found
    }
}

mod closed_members;
mod members;
mod returns;

#[cfg(test)]
mod tests;
