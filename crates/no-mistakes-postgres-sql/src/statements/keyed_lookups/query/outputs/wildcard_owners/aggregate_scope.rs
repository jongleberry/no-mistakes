use super::WildcardOwners;

impl WildcardOwners {
    pub(in crate::statements::keyed_lookups) fn qualifier_is_at_root(
        &self,
        qualifier: &str,
    ) -> Option<bool> {
        let child_depth = self.queries.get(1)?.depth;
        self.local
            .iter()
            .rposition(|scope| scope.inputs.qualifiers.contains_key(qualifier))
            .map(|owner| owner < child_depth)
    }

    pub(in crate::statements::keyed_lookups) fn column_is_at_root(
        &self,
        column: &str,
    ) -> Option<bool> {
        let child_depth = self.queries.get(1)?.depth;
        let owner = self.local.iter().rposition(|scope| {
            scope.inputs.columns.contains(column) || scope.inputs.unknown_columns
        })?;
        Some(owner < child_depth && self.local[owner].inputs.columns.contains(column))
    }
}
