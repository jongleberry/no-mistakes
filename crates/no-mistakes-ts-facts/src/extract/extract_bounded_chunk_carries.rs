impl<'a> ChunkCalls<'_, 'a> {
    // A copy between enclosing bindings can carry an item across iterations.
    // Lexical locals and definite var resets still need ordered evaluation.
    fn record_carry_edge(
        &mut self,
        target: &'a str,
        assignment: &AssignmentExpression<'a>,
        local: Option<MutableChunkBinding>,
    ) {
        let Expression::Identifier(source) = assignment.right.get_inner_expression() else {
            return;
        };
        let name = source.name.as_str();
        if local.is_none() && !self.mutable_items.contains_key(name) {
            self.carry_edges.entry(name).or_default().push((target, assignment.span.start));
        }
    }

    fn propagate_carries(&mut self) {
        let mut pending: Vec<_> = self.carried_items.keys().copied().collect();
        while let Some(source) = pending.pop() {
            for (target, offset) in self.carry_edges.remove(source).into_iter().flatten() {
                if let std::collections::hash_map::Entry::Vacant(entry) = self.carried_items.entry(target) {
                    entry.insert(offset);
                    pending.push(target);
                }
            }
        }
    }
}
