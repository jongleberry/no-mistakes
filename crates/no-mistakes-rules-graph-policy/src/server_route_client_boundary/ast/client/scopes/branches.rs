//! A write on just one path makes a previously tracked receiver uncertain.
use super::{ClientKind, ClientScopes};
use std::collections::HashMap;

type Results = HashMap<String, (String, ClientKind)>;

impl ClientScopes {
    pub(in super::super) fn clear_result(&mut self, name: &str, var: bool) {
        self.target_scope_mut(var).results.remove(name);
    }

    pub(in super::super) fn results(&self) -> Vec<Results> {
        self.stack.iter().map(|s| s.results.clone()).collect()
    }

    pub(in super::super) fn swap_results(&mut self, other: &mut [Results]) {
        for (scope, results) in self.stack.iter_mut().zip(other) {
            std::mem::swap(&mut scope.results, results);
        }
    }

    pub(in super::super) fn join_results(&mut self, other: Vec<Results>) {
        for (scope, mut results) in self.stack.iter_mut().zip(other) {
            for (name, value) in &mut scope.results {
                if results.remove(name).as_ref() != Some(value) {
                    value.1 = ClientKind::Uncertain;
                }
            }
            for (name, (origin, _)) in results {
                scope.results.insert(name, (origin, ClientKind::Uncertain));
            }
        }
    }
}
