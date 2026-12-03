use super::WildcardOwners;

impl WildcardOwners {
    fn first_child_depth(&self) -> Option<usize> {
        let mut queries = self.queries.iter();
        let mut owner = queries.next()?;
        for query in queries {
            if owner.wrapped_body != Some(query.query) {
                return Some(query.depth);
            }
            owner = query;
        }
        None
    }

    pub(in crate::statements::keyed_lookups) fn qualifier_is_at_root(
        &self,
        qualifier: &str,
    ) -> Option<bool> {
        let child_depth = self.first_child_depth()?;
        self.local
            .iter()
            .rposition(|scope| scope.inputs.qualifiers.contains_key(qualifier))
            .map(|owner| owner < child_depth)
    }

    pub(in crate::statements::keyed_lookups) fn column_is_at_root(
        &self,
        column: &str,
    ) -> Option<bool> {
        let child_depth = self.first_child_depth()?;
        let owner = self.local.iter().rposition(|scope| {
            scope.inputs.columns.contains(column) || scope.inputs.unknown_columns
        })?;
        self.local[owner]
            .inputs
            .columns
            .contains(column)
            .then_some(owner < child_depth)
    }
}
