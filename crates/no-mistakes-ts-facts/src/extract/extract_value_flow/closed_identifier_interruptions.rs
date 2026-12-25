//! Where another function can write a checked value. JavaScript runs one
//! function at a time, so that takes a call, an `await` or a `yield`.
use super::{GuardPlace, ImportCollector};

impl ImportCollector {
    /// Notes the end of a call, `new`, `await` or `yield` of this function:
    /// what stands inside it is evaluated before another function runs. A
    /// `for await` is noted at its start, so that its body counts as after it.
    pub fn note_interruption(&mut self, at: u32) {
        if self.collect_identifier_provenance {
            let context = self.current_function_id();
            self.branch_guards.interruptions.push((context, at));
        }
    }

    /// The end of the range in which only the checking function can have run
    /// since the check. It is before `from` when something runs in between.
    pub(super) fn undisturbed_until(&self, place: &GuardPlace) -> u32 {
        let guards = &self.branch_guards;
        guards
            .interruptions
            .iter()
            .filter(|&&(context, at)| {
                context == place.context
                    && at > place.checked
                    && at <= place.until
                    && !(place.skipped.0 < at && at <= place.skipped.1)
                    && !guards.checks.contains(&at)
            })
            .map(|&(_, at)| self.first_repeat(place.checked, at))
            .min()
            .map_or(place.until, |at| at.min(place.until))
    }

    /// A loop that starts after the check reaches its first statement again
    /// after `at`, so nothing in it is before `at`.
    fn first_repeat(&self, checked: u32, at: u32) -> u32 {
        self.value_flow
            .identifiers
            .loops
            .iter()
            .filter(|&&(start, end)| start >= checked && start <= at && at <= end)
            .map(|&(start, _)| start)
            .fold(at, u32::min)
    }
}
