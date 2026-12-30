//! A write on just one path makes a previously tracked receiver uncertain.
use super::{ClientKind, ClientScopes};
use std::collections::HashMap;

pub(in super::super) type Results = HashMap<String, Vec<(String, ClientKind)>>;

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
