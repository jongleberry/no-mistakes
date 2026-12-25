//! `try`/`catch`/`finally` scoping for `given` texts of leaving arms.

use super::super::super::ScopeVisitor;
use super::GivenTexts;

impl ScopeVisitor<'_> {
    pub(in crate::embedded::walk) fn pop_try_leaving_given(&mut self) -> Vec<GivenTexts> {
        let leaving = self.try_leaving_given.pop().unwrap_or_default();
        if let Some(outer) = self.try_leaving_given.last_mut() {
            outer.extend(leaving.iter().cloned());
        }
        leaving
    }

    pub(in crate::embedded::walk) fn join_try_leaving_given(&mut self, leaving: &[GivenTexts]) {
        for arm in leaving {
            let current = self.given_texts();
            self.join_given(&current, arm, (false, false));
        }
    }

    pub(in crate::embedded::walk) fn restore_after_finally(
        &mut self,
        after: &GivenTexts,
        finally_in: &GivenTexts,
    ) {
        for (index, name, after_text) in after {
            let Some(current) = self
                .scopes
                .get(*index)
                .and_then(|scope| scope.get(name))
                .and_then(|binding| binding.sql.as_deref())
            else {
                continue;
            };
            let Some((_, _, in_text)) = finally_in
                .iter()
                .find(|(idx, known, _)| idx == index && known == name)
            else {
                continue;
            };
            let (after_split, in_split, cur_split) = {
                let sites = self.imported_sites.borrow();
                (
                    sites.split(after_text),
                    sites.split(in_text),
                    sites.split(current),
                )
            };
            if cur_split.0 == after_split.0
                && in_split.0 == after_split.0
                && cur_split.1.starts_with(&in_split.1)
            {
                let mut steps = after_split.1;
                steps.extend_from_slice(&cur_split.1[in_split.1.len()..]);
                let text = self
                    .imported_sites
                    .borrow_mut()
                    .after(&after_split.0, steps);
                self.set_given(*index, name, text);
            }
        }
    }
}
