use super::super::{Effects, Frame, Modules, NavCount};
use crate::test_flow::{ContainerReferences, Statement, SwitchCase};

impl<'a> Frame<'a> {
    pub(super) fn run_switch(
        &self,
        line: u32,
        discriminant: &ContainerReferences,
        cases: &[SwitchCase],
        has_default: bool,
        modules: &dyn Modules<'a>,
        effects: &mut Effects<'_>,
    ) -> Result<bool, (u32, &'static str)> {
        if self.references_fixture(discriminant)
            || cases.iter().any(|case| self.references_fixture(&case.test))
        {
            return Err((
                line,
                "could not analyze Playwright operations inside a switch header",
            ));
        }
        let base = effects.clone_state();
        let mut continuing = Vec::new();
        for start in 0..cases.len() {
            let mut branch_frame = self.clone_for_branch();
            let mut branch_effects = effects.branch_from(&base);
            let mut returned = false;
            for case in &cases[start..] {
                let outcome = branch_frame.run_block(&case.body, modules, &mut branch_effects);
                effects.absorb_branch_side_effects(&mut branch_effects);
                if outcome? {
                    returned = true;
                    break;
                }
                if !case.falls_through {
                    break;
                }
            }
            if returned {
                effects.record_returned_branch(&branch_effects);
            } else {
                continuing.push(branch_effects);
            }
        }
        if !has_default {
            continuing.push(effects.branch_from(&base));
        }
        effects.merge_continuing_paths(&continuing)
    }

    pub(super) fn run_try(
        &self,
        block: &[Statement],
        handler: Option<&[Statement]>,
        finalizer: Option<&[Statement]>,
        modules: &dyn Modules<'a>,
        effects: &mut Effects<'_>,
    ) -> Result<bool, (u32, &'static str)> {
        let base = effects.clone_state();
        let mut try_frame = self.clone_for_branch();
        let mut try_effects = effects.branch_from(&base);
        let try_outcome = try_frame.run_block(block, modules, &mut try_effects);
        effects.absorb_branch_side_effects(&mut try_effects);
        let try_returned = try_outcome?;

        let mut continuing = Vec::new();
        let mut try_catch_returned = NavCount::Exact(0);
        if try_returned {
            try_catch_returned = try_catch_returned.max(try_effects.nav_count);
            effects.record_returned_branch(&try_effects);
        } else {
            continuing.push(try_effects.clone_state());
        }

        if let Some(handler) = handler {
            let mut catch_base = base.clone();
            catch_base.nav_count = try_effects.total_nav_count();
            let mut catch_frame = self.clone_for_branch();
            let mut catch_effects = effects.branch_from(&catch_base);
            let catch_outcome = catch_frame.run_block(handler, modules, &mut catch_effects);
            effects.absorb_branch_side_effects(&mut catch_effects);
            if catch_outcome? {
                try_catch_returned = try_catch_returned.max(catch_effects.nav_count);
                effects.record_returned_branch(&catch_effects);
            } else {
                continuing.push(catch_effects.clone_state());
            }
        }

        let mut all_returned = continuing.is_empty();
        if all_returned {
            effects.acts = effects.navigates && !effects.returned_nav_without_action;
        } else {
            effects.merge_continuing_states(&continuing);
        }

        if let Some(finalizer) = finalizer {
            let mut fin_base = effects.clone_state();
            fin_base.nav_count = NavCount::Exact(0);
            let mut fin_frame = self.clone_for_branch();
            let mut fin_effects = effects.branch_from(&fin_base);
            let fin_outcome = fin_frame.run_block(finalizer, modules, &mut fin_effects);
            effects.absorb_branch_side_effects(&mut fin_effects);
            let fin_returned = fin_outcome?;
            let fin_delta = fin_effects.total_nav_count();
            if !all_returned {
                effects.nav_count = effects.nav_count.add(fin_delta);
                effects.pending = fin_effects.pending;
                effects.navigates |= fin_effects.navigates;
                effects.acts |= fin_effects.acts;
            }
            if try_returned || handler.is_some() && all_returned {
                effects.max_returned_nav_count = effects
                    .max_returned_nav_count
                    .max(try_catch_returned.add(fin_delta));
            }
            all_returned |= fin_returned;
        }
        Ok(all_returned)
    }
}
