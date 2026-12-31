//! A write on just one path makes a previously tracked receiver uncertain.
use super::{ClientKind, ClientScope, ClientScopes};
use std::collections::HashMap;

pub(in super::super) type Results = HashMap<String, Vec<(String, ClientKind)>>;

impl ClientScopes {
    pub(in super::super) fn require_parameter(&mut self) {
        self.target_scope_mut(false).require_parameter = true;
    }

    pub(in super::super) fn parameter_shadows_require(&self) -> bool {
        self.stack
            .iter()
            .rev()
            .find(|s| Self::name_present(s, "require"))
            .is_some_and(|s| s.require_parameter)
    }

    pub(in super::super) fn uncertain(&self, name: &str) -> bool {
        self.stack
            .iter()
            .rev()
            .find(|s| Self::name_present(s, name))
            .is_some_and(|s| s.uncertain.contains(name))
    }

    pub(in super::super) fn mark_uncertain(&mut self, name: String) {
        self.resolved_scope_mut(&name).uncertain.insert(name);
    }

    pub(in super::super) fn clear_result(&mut self, name: &str, var: bool) {
        self.target_scope_mut(var).results.remove(name);
    }

    pub(in super::super) fn results(&self) -> Vec<ClientScope> {
        self.stack.clone()
    }

    pub(in super::super) fn swap_results(&mut self, other: &mut Vec<ClientScope>) {
        std::mem::swap(&mut self.stack, other);
    }

    pub(in super::super) fn join_results(&mut self, other: Vec<ClientScope>) {
        for (scope, alternate) in self.stack.iter_mut().zip(other) {
            scope.uncertain.extend(alternate.uncertain);
            // Keep all possible roles so a later call can distinguish a
            // possible client method from an unrelated operation.
            for (current, other) in [
                (&mut scope.client_names, alternate.client_names),
                (
                    &mut scope.client_callee_names,
                    alternate.client_callee_names,
                ),
                (
                    &mut scope.client_factory_callee_names,
                    alternate.client_factory_callee_names,
                ),
            ] {
                scope
                    .uncertain
                    .extend(current.symmetric_difference(&other).cloned());
                current.extend(other);
            }
            scope.shadowed_names.extend(alternate.shadowed_names);
            let mut results = alternate.results;
            for (name, origins) in &mut scope.results {
                let alternate = results.remove(name).unwrap_or_default();
                if *origins != alternate {
                    // Resolution can prove either path to be a client, even
                    // when the other factory returns an ordinary collection.
                    origins.extend(alternate);
                    uncertain(origins);
                }
            }
            for (name, mut origins) in results {
                uncertain(&mut origins);
                scope.results.insert(name, origins);
            }
        }
    }
}

fn uncertain(origins: &mut Vec<(String, ClientKind)>) {
    for (_, kind) in &mut *origins {
        *kind = ClientKind::Uncertain;
    }
    origins.sort_unstable_by(|a, b| a.0.cmp(&b.0));
    origins.dedup();
}
