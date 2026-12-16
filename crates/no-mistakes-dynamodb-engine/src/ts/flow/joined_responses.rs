use crate::flow_index::{Binding, FlowIndex};

impl Binding {
    pub(super) fn is_response(self) -> bool {
        matches!(self, Self::Call(_) | Self::ResponseAlternatives(_))
    }
}

impl FlowIndex {
    pub(super) fn join_response_bindings(
        &mut self,
        left: Option<Binding>,
        right: Option<Binding>,
    ) -> Option<Binding> {
        let left = left.filter(|binding| binding.is_response());
        let right = right.filter(|binding| binding.is_response());
        let (first, second) = match (left, right) {
            (Some(first), second) => (first, second),
            (None, Some(first)) => (first, None),
            (None, None) => return None,
        };
        if second.is_none() && matches!(first, Binding::ResponseAlternatives(_)) {
            return Some(first);
        }
        // Share prior alternatives instead of copying the full list at each join.
        let index = self.response_alternatives.len();
        self.response_alternatives.push((first, second));
        Some(Binding::ResponseAlternatives(index))
    }

    pub(super) fn flag_ambiguous_items(&mut self, binding: Binding) {
        let mut pending = vec![binding];
        while let Some(binding) = pending.pop() {
            match binding {
                Binding::ResponseAlternatives(index)
                    if self.visited_ambiguous_items.insert(index) =>
                {
                    let (first, second) = self.response_alternatives[index];
                    pending.push(first);
                    pending.extend(second);
                }
                Binding::Call(call) => self.calls.entry(call).or_default().ambiguous_items = true,
                _ => {}
            }
        }
    }
}
