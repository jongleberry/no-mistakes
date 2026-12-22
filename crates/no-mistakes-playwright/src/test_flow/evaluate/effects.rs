use super::policy::{DisallowedTarget, FlowPolicy, NavCount};
use no_mistakes_ts_facts::fx::FxHashMap;

#[derive(Clone)]
pub(super) struct FlowState {
    pub pending: FxHashMap<u32, u32>,
    pub nav_count: NavCount,
    pub navigates: bool,
    pub acts: bool,
    pub uncertain_action: Option<u32>,
}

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
    pub returned_nav_without_action: bool,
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
            returned_nav_without_action: false,
            disallowed_targets: Vec::new(),
        }
    }

    pub(super) fn total_nav_count(&self) -> NavCount {
        self.nav_count.max(self.max_returned_nav_count)
    }

    pub(super) fn clone_state(&self) -> FlowState {
        FlowState {
            pending: self.pending.clone(),
            nav_count: self.nav_count,
            navigates: self.navigates,
            acts: self.acts,
            uncertain_action: self.uncertain_action,
        }
    }

    pub(super) fn branch_from(&self, state: &FlowState) -> Self {
        Self {
            policy: self.policy,
            cross_file: self.cross_file,
            navigates: state.navigates,
            acts: state.acts,
            uncertain_action: state.uncertain_action,
            next_page: self.next_page,
            object_expansions: self.object_expansions,
            pending: state.pending.clone(),
            unchecked: Vec::new(),
            nav_count: state.nav_count,
            max_returned_nav_count: NavCount::Exact(0),
            returned_nav_without_action: false,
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
        self.returned_nav_without_action |= branch.returned_nav_without_action;
    }

    pub(super) fn record_returned_branch(&mut self, branch: &Self) {
        self.max_returned_nav_count = self.max_returned_nav_count.max(branch.nav_count);
        self.unchecked.extend(branch.pending.values().copied());
        self.navigates |= branch.navigates;
        self.returned_nav_without_action |= branch.navigates && !branch.acts;
        self.uncertain_action = self.uncertain_action.or(branch.uncertain_action);
    }

    pub(super) fn merge_continuing_paths(
        &mut self,
        paths: &[Self],
    ) -> Result<bool, (u32, &'static str)> {
        if paths.is_empty() {
            self.acts = self.navigates && !self.returned_nav_without_action;
            return Ok(true);
        }
        let states: Vec<FlowState> = paths.iter().map(Self::clone_state).collect();
        self.merge_continuing_states(&states);
        Ok(false)
    }

    pub(super) fn merge_continuing_states(&mut self, states: &[FlowState]) {
        let first = &states[0];
        self.pending = first.pending.clone();
        self.nav_count = first.nav_count;
        self.navigates = first.navigates;
        let mut missing_action = first.navigates && !first.acts;
        self.uncertain_action = first.uncertain_action;
        for state in &states[1..] {
            for (&page, &line) in &state.pending {
                self.pending.entry(page).or_insert(line);
            }
            self.nav_count = self.nav_count.max(state.nav_count);
            self.navigates |= state.navigates;
            missing_action |= state.navigates && !state.acts;
            self.uncertain_action = self.uncertain_action.or(state.uncertain_action);
        }
        self.acts = self.navigates && !missing_action;
    }
}
