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
}
