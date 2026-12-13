#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ReceiverDispatch {
    pub callbacks: FxHashMap<CallableId, IterationReceiver>,
    pub super_access: FxHashMap<usize, (bool, bool)>,
    pub getters: FxHashMap<CallableId, FxHashSet<String>>,
    pub setters: FxHashMap<CallableId, FxHashSet<String>>,
}

// A function callback takes its receiver from the second argument. An
// arrow instead keeps the lexical receiver, even when this argument exists.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IterationReceiver {
    pub binding: Option<(usize, String)>,
    pub instance: bool,
}

impl ImportCollector {
    fn push_member_reference(&mut self, name: String, span: oxc_span::Span, read: bool) {
        let is_super = name.starts_with("super.");
        let index = self.symbol_references.len();
        self.push_value_symbol_reference(name);
        if is_super && index < self.symbol_references.len() {
            let write = self
                .assignment_member
                .is_some_and(|assignment| assignment.span == span);
            self.receiver_dispatch
                .super_access
                .insert(index, (read, write));
        }
    }
}
