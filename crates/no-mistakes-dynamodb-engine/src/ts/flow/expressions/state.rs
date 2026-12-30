use crate::flow_index::{batch_paths::Path, cursor_loop::KeySlot, Binding, FlowIndex};
use rustc_hash::FxHashMap;

// Keep read evidence separate by result until all short-circuit successors run.
#[derive(Clone)]
pub(in crate::ts::flow) struct State {
    pub(in crate::ts::flow) mutations: FxHashMap<usize, crate::flow_index::Fields>,
    pub(in crate::ts::flow) keys: FxHashMap<KeySlot, Vec<usize>>,
    pub(in crate::ts::flow) live: bool,
    pub(in crate::ts::flow) bindings: Vec<FxHashMap<String, Option<Binding>>>,
    pub(in crate::ts::flow) paths: Vec<Path>,
    pub(in crate::ts::flow) items: Vec<Binding>,
}

#[derive(Default)]
pub(in crate::ts::flow) struct Outcomes {
    pub(in crate::ts::flow) truthy: Option<State>,
    pub(in crate::ts::flow) falsy: Option<State>,
    pub(in crate::ts::flow) nullish: Option<State>,
}

impl FlowIndex {
    pub(in crate::ts::flow) fn expression_state(&mut self) -> State {
        State {
            mutations: std::mem::take(&mut self.mutations),
            keys: std::mem::take(&mut self.cursor_flow.keys),
            live: self.cursor_flow.live,
            bindings: std::mem::take(&mut self.scopes),
            paths: self.batch_switch(Vec::new()),
            items: Vec::new(),
        }
    }

    pub(in crate::ts::flow) fn install_expression_state(&mut self, state: State) {
        self.mutations = state.mutations;
        self.cursor_flow.keys = state.keys;
        self.cursor_flow.live = state.live;
        self.scopes = state.bindings;
        self.batch_switch(state.paths);
    }
}
