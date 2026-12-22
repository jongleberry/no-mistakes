use super::policy::{DisallowedTarget, FlowPolicy, NavCount};
use no_mistakes_ts_facts::fx::FxHashMap;

pub(super) struct Effects<'p> {
    pub policy: &'p FlowPolicy,
    pub cross_file: bool,
    pub navigates: bool,
    pub acts: bool,
    pub uncertain_action: Option<u32>,
    pub next_page: u32,
    pub object_expansions: usize,
    pub pending: FxHashMap<u32, u32>,
    pub unchecked: Vec<u32>,
    pub nav_count: NavCount,
    pub max_returned_nav_count: NavCount,
    pub disallowed_targets: Vec<DisallowedTarget>,
}

impl<'p> Effects<'p> {
    pub(super) fn new(policy: &'p FlowPolicy, cross_file: bool) -> Self {
        Self {
            policy,
            cross_file,
            navigates: false,
            acts: false,
            uncertain_action: None,
            next_page: 1,
            object_expansions: 0,
            pending: FxHashMap::default(),
            unchecked: Vec::new(),
            nav_count: NavCount::Exact(0),
            max_returned_nav_count: NavCount::Exact(0),
            disallowed_targets: Vec::new(),
        }
    }

    pub(super) fn total_nav_count(&self) -> NavCount {
        self.nav_count.max(self.max_returned_nav_count)
    }

    pub(super) fn branch_snapshot(
        &self,
        pending: &FxHashMap<u32, u32>,
        nav_count: NavCount,
        navigates: bool,
        acts: bool,
        uncertain_action: Option<u32>,
    ) -> Self {
        Self {
            policy: self.policy,
            cross_file: self.cross_file,
            navigates,
            acts,
            uncertain_action,
            next_page: self.next_page,
            object_expansions: self.object_expansions,
            pending: pending.clone(),
            unchecked: Vec::new(),
            nav_count,
            max_returned_nav_count: NavCount::Exact(0),
            disallowed_targets: Vec::new(),
        }
    }

    pub(super) fn absorb_branch_side_effects(&mut self, branch: &mut Self) {
        self.cross_file |= branch.cross_file;
        self.next_page = self.next_page.max(branch.next_page);
        self.object_expansions = self.object_expansions.max(branch.object_expansions);
        self.unchecked.append(&mut branch.unchecked);
        self.disallowed_targets
            .append(&mut branch.disallowed_targets);
        self.max_returned_nav_count = self
            .max_returned_nav_count
            .max(branch.max_returned_nav_count);
    }

    pub(super) fn record_returned_branch(&mut self, branch: &Self) {
        self.max_returned_nav_count = self.max_returned_nav_count.max(branch.nav_count);
        self.unchecked.extend(branch.pending.values().copied());
        self.navigates |= branch.navigates;
        self.uncertain_action = self.uncertain_action.or(branch.uncertain_action);
    }

    pub(super) fn restore_continuing_state(&mut self, branch: &Self) {
        self.pending = branch.pending.clone();
        self.nav_count = branch.nav_count;
        self.navigates = branch.navigates;
        self.acts = branch.acts;
        self.uncertain_action = branch.uncertain_action;
    }

    pub(super) fn join_continuing_branches(&mut self, left: &Self, right: &Self) {
        self.pending = left.pending.clone();
        for (&page, &line) in &right.pending {
            self.pending.entry(page).or_insert(line);
        }
        self.nav_count = left.nav_count.max(right.nav_count);
        self.navigates = left.navigates || right.navigates;
        self.acts = left.acts && right.acts;
        self.uncertain_action = left.uncertain_action.or(right.uncertain_action);
    }
}
