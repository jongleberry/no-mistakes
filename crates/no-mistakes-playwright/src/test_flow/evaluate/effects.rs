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
    pub(super) opaque_helpers: FxHashMap<u32, std::sync::Arc<str>>,
    pub(super) pending: FxHashMap<u32, Navigation>,
    pub(super) maybe_confirmed: FxHashMap<u32, (u32, &'static str)>,
    pub(super) unchecked: Vec<Navigation>,
    /// A control-flow or untracked-fixture limitation that only matters when cross-file checks run.
    pub(super) deferred_failure: Option<(u32, &'static str)>,
}

impl Effects {
    pub(super) fn note_call(&mut self, name: Option<&std::sync::Arc<str>>) {
        if self.call.is_none() {
            self.call = name.cloned();
        }
    }

    pub(super) fn declared_navigation(
        &mut self,
        page: u32,
        line: u32,
        name: &std::sync::Arc<str>,
        needs_navigation: bool,
    ) {
        // The declaration proves one navigation, but the helper may assert
        // before or after it and may interact. Caller evidence settles each.
        self.opaque_helpers.insert(line, name.clone());
        self.uncertain_action.get_or_insert_with(|| {
            (
                line,
                "could not establish whether the navigation helper performs a user action",
                Some(name.clone()),
            )
        });
        let failure = (line, UNKNOWN_CONFIRMATION);
        if self.pending.contains_key(&page) {
            self.maybe_confirmed.entry(page).or_insert(failure);
        }
        if needs_navigation {
            self.note_navigation(page, line, Some(name));
            self.maybe_confirmed.insert(page, failure);
        }
    }

    pub(super) fn note_navigation(
        &mut self,
        page: u32,
        line: u32,
        helper: Option<&std::sync::Arc<str>>,
    ) {
        self.navigations += 1;
        let opaque = self.maybe_confirmed.remove(&page);
        let navigation = (line, helper.cloned());
        if let Some(previous) = self.pending.insert(page, navigation) {
            if let Some(failure) = opaque {
                self.deferred_failure.get_or_insert(failure);
            } else {
                self.unchecked.push(previous);
            }
        }
    }

    pub(super) fn confirm_page(&mut self, page: u32) {
        self.confirmations += 1;
        self.pending.remove(&page);
        self.maybe_confirmed.remove(&page);
    }

    pub(super) fn snapshot(&self) -> (u32, bool, FxHashMap<u32, Navigation>) {
        (self.navigations, self.acts, self.pending.clone())
    }

    /// Carries monotonic and uncertain state out of any nested block
    /// (branch, switch, try/catch, loop, or helper control-flow tail).
    pub(super) fn merge_nested(&mut self, child: &Effects) {
        self.cross_file |= child.cross_file;
        self.opaque_helpers.extend(child.opaque_helpers.clone());
        self.confirmations = self.confirmations.max(child.confirmations);
        self.next_page = self.next_page.max(child.next_page);
        self.object_expansions = self.object_expansions.max(child.object_expansions);
        self.deferred_failure = self.deferred_failure.or(child.deferred_failure);
        if child.deferred_failure.is_some() {
            self.pending.clear();
            self.maybe_confirmed.clear();
        } else {
            for (&page, &failure) in &child.maybe_confirmed {
                if self.pending.contains_key(&page) {
                    self.maybe_confirmed.entry(page).or_insert(failure);
                }
            }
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
            let reason = "could not establish whether a call on an untracked fixture confirms the navigation";
            for &page in self.pending.keys() {
                self.maybe_confirmed.entry(page).or_insert((line, reason));
            }
        }
    }

    pub(super) fn note_opaque_confirmation(&mut self, line: Option<u32>) {
        self.confirmations += 1;
        if let Some(line) = line {
            let reason = "could not establish whether an assertion on an untracked fixture confirms the navigation";
            for &page in self.pending.keys() {
                self.maybe_confirmed.entry(page).or_insert((line, reason));
            }
        }
    }
}

pub(super) const UNKNOWN_CONFIRMATION: &str =
    "could not establish whether the navigation helper confirms the destination";
impl Effects {
    pub(super) fn new_page<'a>(&mut self) -> super::Runtime<'a> {
        let id = self.next_page;
        self.next_page += 1;
        super::Runtime::Page(id)
    }
}
