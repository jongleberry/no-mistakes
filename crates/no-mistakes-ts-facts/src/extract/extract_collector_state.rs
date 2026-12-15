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
