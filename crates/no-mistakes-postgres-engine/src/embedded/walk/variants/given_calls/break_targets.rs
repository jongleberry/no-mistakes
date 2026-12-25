//! `given` texts at a `break` that ends a `switch` or a labeled statement.
//!
//! An arm is judged by its last statement, so one that ends in `throw` takes no part in the code
//! after it. An earlier `break` in there still reaches the code after its target.

use super::super::super::ScopeVisitor;
use super::super::switch;
use super::GivenTexts;
use crate::embedded::helpers::GivenStep;
use oxc_ast::ast::{BreakStatement, LabeledStatement, SwitchStatement};
use oxc_ast_visit::Visit;

/// A statement that is being walked and that a `break` can end.
pub(in crate::embedded::walk) struct BreakTarget {
    /// `None` for a `switch`, which a `break` without a label ends.
    label: Option<String>,
    breaks: Vec<GivenTexts>,
}

impl<'a> ScopeVisitor<'a> {
    /// Walks a statement and returns the texts at each `break` that ends it.
    fn with_break_target(
        &mut self,
        label: Option<&str>,
        walk: impl FnOnce(&mut Self),
    ) -> Vec<GivenTexts> {
        self.break_targets.push(BreakTarget {
            label: label.map(str::to_owned),
            breaks: Vec::new(),
        });
        walk(self);
        let target = self.break_targets.pop();
        target.map(|target| target.breaks).unwrap_or_default()
    }

    /// Adds what was known at `breaks` to the code after their target. A call that this code
    /// already knows is not listed twice.
    fn join_breaks(&mut self, breaks: Vec<GivenTexts>) {
        for mut texts in breaks {
            let current = self.given_texts();
            let sites = self.imported_sites.borrow();
            let positions = |text: &str| {
                let mut found = Vec::new();
                collect_positions(&sites.split(text).1, &mut found);
                found
            };
            texts.retain(|(index, name, text)| {
                let known = current
                    .iter()
                    .find(|known| (known.0, &known.1) == (*index, name));
                known.is_some_and(|(_, _, known)| {
                    let known = positions(known);
                    positions(text).iter().any(|at| !known.contains(at))
                })
            });
            drop(sites);
            self.join_given(&current, &texts, (None, None));
        }
    }

    pub(in crate::embedded::walk) fn note_break(&mut self, statement: &BreakStatement<'_>) {
        let label = statement.label.as_ref().map(|label| label.name.as_str());
        // What a loop did before its `break` stays known after the loop.
        if label.is_none() && self.break_ends_loop {
            return;
        }
        // An arm that never runs, such as `if (false)`, reaches no code after its target.
        if self.variant_paths.is_empty() {
            return;
        }
        let texts = self.given_texts();
        let mut targets = self.break_targets.iter_mut().rev();
        if let Some(target) = targets.find(|target| target.label.as_deref() == label) {
            if !texts.is_empty() && !target.breaks.contains(&texts) {
                target.breaks.push(texts);
            }
        }
    }

    pub(in crate::embedded::walk) fn walk_switch(&mut self, statement: &SwitchStatement<'a>) {
        let breaks = self.with_break_target(None, |visitor| {
            switch::statement(visitor, statement);
        });
        self.join_breaks(breaks);
    }

    pub(in crate::embedded::walk) fn walk_labeled(&mut self, statement: &LabeledStatement<'a>) {
        let label = statement.label.name.as_str();
        let breaks = self.with_break_target(Some(label), |visitor| {
            visitor.visit_statement(&statement.body);
        });
        self.join_breaks(breaks);
    }
}

/// Where each call or other use in `steps` stands.
fn collect_positions(steps: &[GivenStep], found: &mut Vec<u32>) {
    for step in steps {
        match step {
            GivenStep::Call(call) => found.push(call.span.0),
            GivenStep::Escaped { at, .. } => found.push(*at),
            GivenStep::Either(left, right) => {
                collect_positions(left, found);
                collect_positions(right, found);
            }
        }
    }
}
