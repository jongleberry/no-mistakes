use no_mistakes_ts_facts::fx::FxHashMap;

/// The test line of a navigation, and the helper that made it.
pub(super) type Navigation = (u32, Option<std::sync::Arc<str>>);

#[derive(Clone, Default)]
pub(super) struct Effects {
    pub(super) cross_file: bool,
    pub(super) acts: bool,
    pub(super) uncertain_action: Option<(u32, &'static str, Option<std::sync::Arc<str>>)>,
    pub(super) navigations: u32,
    pub(super) confirmations: u32,
    /// The call a failure happened in.
    pub(super) call: Option<std::sync::Arc<str>>,
    pub(super) next_page: u32,
    pub(super) object_expansions: usize,
    pub(super) pending: FxHashMap<u32, Navigation>,
    pub(super) unchecked: Vec<Navigation>,
    /// A control-flow limitation that only matters when cross-file checks run.
    pub(super) deferred_failure: Option<(u32, &'static str)>,
}

impl Effects {
    pub(super) fn note_call(&mut self, name: Option<&std::sync::Arc<str>>) {
        if self.call.is_none() {
            self.call = name.cloned();
        }
    }

    pub(super) fn snapshot(&self) -> (u32, bool, FxHashMap<u32, Navigation>) {
        (self.navigations, self.acts, self.pending.clone())
    }

    /// Carries monotonic and uncertain state out of any nested block
    /// (branch, switch, try/catch, loop, or helper control-flow tail).
    pub(super) fn merge_nested(&mut self, child: &Effects) {
        self.cross_file |= child.cross_file;
        self.confirmations = self.confirmations.max(child.confirmations);
        self.next_page = self.next_page.max(child.next_page);
        self.object_expansions = self.object_expansions.max(child.object_expansions);
        self.deferred_failure = self.deferred_failure.or(child.deferred_failure);
        if child.deferred_failure.is_some() {
            self.pending.clear();
        }
        if self.uncertain_action.is_none() {
            self.uncertain_action.clone_from(&child.uncertain_action);
        }
        if self.call.is_none() {
            self.call.clone_from(&child.call);
        }
    }

    pub(super) fn note_opaque_call(
        &mut self,
        line: Option<u32>,
        helper: Option<&std::sync::Arc<str>>,
    ) {
        self.confirmations += 1;
        if let Some(line) = line {
            if self.uncertain_action.is_none() {
                self.uncertain_action = Some((
                    line,
                    "could not establish whether a call on an untracked fixture performs a user action",
                    helper.cloned(),
                ));
            }
            if !self.pending.is_empty() {
                self.deferred_failure.get_or_insert((
                    line,
                    "could not establish whether a call on an untracked fixture confirms the navigation",
                ));
                self.pending.clear();
            }
        }
    }

    pub(super) fn note_opaque_confirmation(&mut self, line: Option<u32>) {
        self.confirmations += 1;
        if let Some(line) = line {
            if !self.pending.is_empty() {
                self.deferred_failure.get_or_insert((
                    line,
                    "could not establish whether an assertion on an untracked fixture confirms the navigation",
                ));
                self.pending.clear();
            }
        }
    }
}
