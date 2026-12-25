#[derive(Clone, Copy, Default)]
struct DecoratorApplications {
    member: bool,
    any: bool,
    static_started: bool,
}
struct AggregateAliasCandidate {
    binding_scope: usize,
    lexical_scope_depth: usize,
    local: String,
    target: String,
    declared_at: u32,
    owner: Option<String>,
    owner_id: Option<CallableId>,
}
#[derive(Default)]
struct CallableAssignmentState {
    assignments: Vec<extract_value_flow::CallableAssignment>,
    uses: FxHashSet<(usize, String)>,
    module_bindings: FxHashSet<String>,
}
impl ImportCollector {
    fn is_mutable_module_binding(&self, name: &str) -> bool {
        self.callable_assignment_state
            .as_ref()
            .is_some_and(|state| state.module_bindings.contains(name))
    }
}
