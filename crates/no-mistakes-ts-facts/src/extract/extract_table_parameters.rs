impl ImportCollector {
    /// Parameters that the value flow leaves out: `...tasks`, the rest of a
    /// destructured object, and a computed key. Those of this function that it
    /// follows start at `first`.
    fn record_table_parameters(
        &mut self,
        params: &oxc_ast::ast::FormalParameters<'_>,
        owner: CallableId,
        first: usize,
    ) {
        if !self.collects_table_calls() {
            return;
        }
        let scope = self.current_lexical_scope_id();
        let left_out: Vec<_> = params
            .items
            .iter()
            .flat_map(|param| binding_names(&param.pattern))
            .filter(|name| {
                let followed = &self.value_flow.parameters[first..];
                !followed.iter().any(|param| param.name == *name)
            })
            .map(|name| (name, None))
            .collect();
        let rest = params.rest.iter().flat_map(|rest| {
            let list = binding_identifier_name(&rest.rest.argument).is_some();
            let place = list.then_some((owner, params.items.len()));
            binding_names(&rest.rest.argument)
                .into_iter()
                .map(move |name| (name, place))
        });
        self.table_calls.facts.other_parameters.extend(
            left_out
                .into_iter()
                .chain(rest)
                .map(|(name, place)| ((scope, name), place)),
        );
    }
}
