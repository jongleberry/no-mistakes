use super::{super::lateral::RowDependency, JoinOutput};

impl JoinOutput {
    pub(in super::super) fn column_dependencies<'a>(
        &'a self,
        column: Option<&'a str>,
    ) -> impl Iterator<Item = RowDependency> + 'a {
        let merged = column.and_then(|column| self.merged_using.get(column));
        let possible_input = merged.is_none_or(|sources| super::super::catalog_only(sources))
            && column.is_none_or(|column| !self.known_columns.contains(column));
        let retained = column
            .into_iter()
            .zip(merged)
            .flat_map(|(column, sources)| {
                sources.iter().map(move |source| {
                    let presence = source.column_presence(column);
                    RowDependency::from(source.index).guarded(presence.as_slice())
                })
            });
        let ordinary = possible_input
            .then_some(self.physical_inputs.iter())
            .into_iter()
            .flatten()
            .filter_map(move |input| {
                let index = input.candidate?;
                let presence = column
                    .filter(|_| !self.renamed)
                    .map(|column| input.column_condition(column, true));
                Some(RowDependency::from(index).guarded(presence.as_slice()))
            });
        retained.chain(ordinary)
    }
}
