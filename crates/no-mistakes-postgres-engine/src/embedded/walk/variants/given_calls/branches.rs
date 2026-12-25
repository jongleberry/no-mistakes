//! The plain text of a returned statement before, inside and after a branch.

use super::super::super::{BindingState, ScopeVisitor};
use crate::embedded::helpers::{sentinel, GivenStep, Sites};
use no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers;
use oxc_ast::ast::Expression;

/// Scope index, name and text of every variable that holds a returned statement.
pub(in crate::embedded::walk) type GivenTexts = Vec<(usize, String, String)>;

impl ScopeVisitor<'_> {
    pub(in crate::embedded::walk::variants) fn given_texts(&self) -> GivenTexts {
        let mut found = Vec::new();
        if self.imported_sites.borrow().is_empty() {
            return found;
        }
        for (index, scope) in self.scopes.iter().enumerate() {
            for (name, binding) in scope {
                let text = binding.sql.as_ref();
                if let Some(text) = text.filter(|text| self.returned_by(text).is_some()) {
                    found.push((index, name.clone(), text.clone()));
                }
            }
        }
        found
    }

    /// Alternatives are not read inside a loop, so a second name for a returned
    /// statement gets its plain text there.
    pub(in crate::embedded::walk::variants) fn share_given_text(
        &mut self,
        name: &str,
        init: Option<&Expression<'_>>,
    ) {
        let Some(Expression::Identifier(source)) = init.map(unwrap_ts_wrappers) else {
            return;
        };
        if self.loop_depth == 0 || self.returned_texts(source.name.as_str()).is_empty() {
            return;
        }
        let known = self.binding(source.name.as_str()).cloned();
        let binding = self.scopes.last_mut().and_then(|scope| scope.get_mut(name));
        if let (Some(known), Some(binding)) = (known, binding) {
            if binding.sql.is_none() {
                binding.sql = known.sql;
                binding.kind = known.kind;
                binding.line = known.line;
            }
        }
    }

    /// Undoes what calls did since `texts` was taken. A variable that got
    /// another value since then keeps that one.
    pub(in crate::embedded::walk::variants) fn restore_given(&mut self, texts: &GivenTexts) {
        for (index, name, text) in texts {
            self.set_given(*index, name, text.clone());
        }
    }

    /// Keeps what the calls in both arms did. `leaves`: the code after the branch
    /// does not run after that arm, so only what a loop or a callback repeats in
    /// there can still be seen.
    pub(in crate::embedded::walk::variants) fn join_given(
        &mut self,
        left: &GivenTexts,
        right: &GivenTexts,
        leaves: (bool, bool),
    ) {
        if let Some(frame) = self.try_leaving_given.last_mut() {
            match leaves {
                (true, false) if !left.is_empty() => frame.push(left.clone()),
                (false, true) if !right.is_empty() => frame.push(right.clone()),
                _ => {}
            }
        }
        for (index, name, right) in right {
            let same = |known: &&(usize, String, String)| known.0 == *index && known.1 == *name;
            let Some((_, _, left)) = left.iter().find(same) else {
                continue;
            };
            let (left, right) = {
                let sites = self.imported_sites.borrow();
                (sites.split(left), sites.split(right))
            };
            if left.0 != right.0 {
                continue;
            }
            let steps = joined(left.1, right.1, leaves);
            let text = self.imported_sites.borrow_mut().after(&left.0, steps);
            self.set_given(*index, name, text);
        }
    }

    fn set_given(&mut self, index: usize, name: &str, text: String) {
        let binding = self
            .scopes
            .get_mut(index)
            .and_then(|scope| scope.get_mut(name));
        let Some(current) = binding.and_then(|binding| binding.sql.as_mut()) else {
            return;
        };
        let sites = self.imported_sites.borrow();
        if *current != text && sites.split(current).0 == sites.split(&text).0 {
            *current = text;
        }
    }

    /// Keeps the joined `given` steps of a helper-returned statement when an
    /// exception phase only ran calls or escapes on the same root statement.
    pub(in crate::embedded::walk) fn join_exception_given(
        sites: &mut Sites,
        old: &BindingState,
        binding: &mut BindingState,
    ) -> bool {
        if (old.kind, old.builder_identity, old.builder_effect_revision)
            != (
                binding.kind,
                binding.builder_identity,
                binding.builder_effect_revision,
            )
        {
            return false;
        }
        let (Some(before), Some(after)) = (old.sql.as_deref(), binding.sql.as_deref()) else {
            return false;
        };
        let Some((range, index)) = sentinel::find_all(before).into_iter().next() else {
            return false;
        };
        if range.start != 0 || !sites.returns_statement(index) {
            return false;
        }
        let (before_root, before_steps) = sites.split(before);
        let (after_root, after_steps) = sites.split(after);
        if before_root != after_root {
            return false;
        }
        if old
            .variants
            .iter()
            .chain(&binding.variants)
            .flatten()
            .any(|value| sites.split(&value.sql).0 != before_root)
        {
            return false;
        }
        let steps = joined(before_steps, after_steps, (false, false));
        binding.sql = Some(sites.after(&before_root, steps));
        true
    }

    pub(in crate::embedded::walk) fn finish_try_leaving_given(&mut self) {
        if let Some(leaving) = self.try_leaving_given.pop() {
            for arm in leaving {
                let current = self.given_texts();
                self.join_given(&current, &arm, (false, false));
            }
        }
    }
}

fn joined(
    mut left: Vec<GivenStep>,
    mut right: Vec<GivenStep>,
    leaves: (bool, bool),
) -> Vec<GivenStep> {
    let same = left.iter().zip(&right).take_while(|(a, b)| a == b).count();
    let (left_rest, right_rest) = (left.split_off(same), right.split_off(same));
    match leaves {
        (true, false) if !left_rest.iter().any(GivenStep::repeats) => left.extend(right_rest),
        (false, true) if !right_rest.iter().any(GivenStep::repeats) => left.extend(left_rest),
        _ if left_rest.is_empty() && right_rest.is_empty() => {}
        _ => left.push(GivenStep::Either(left_rest, right_rest)),
    }
    left
}
