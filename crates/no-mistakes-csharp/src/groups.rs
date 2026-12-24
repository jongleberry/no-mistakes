use super::ConditionalSource;

impl ConditionalSource<'_> {
    pub fn overlapping_conditional_groups(
        &self,
        range: std::ops::Range<usize>,
    ) -> Vec<std::ops::Range<usize>> {
        let groups: std::collections::BTreeSet<usize> = self
            .regions
            .iter()
            .filter(|region| region.range.start < range.end && range.start < region.range.end)
            .map(|region| region.group)
            .collect();
        self.regions
            .iter()
            .filter(|region| groups.contains(&region.group))
            .map(|region| region.range.clone())
            .collect()
    }

    pub fn has_conditional_code(&self, range: std::ops::Range<usize>) -> bool {
        self.regions
            .iter()
            .any(|region| region.range.start < range.end && range.start < region.range.end)
    }
}
