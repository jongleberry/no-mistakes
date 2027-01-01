use super::{Arc, PlaywrightTestFacts, TestFileOccurrences};

impl PlaywrightTestFacts {
    #[cfg(test)]
    pub(crate) fn empty() -> Self {
        Self::new(
            Arc::new(super::CommonOccurrences::default()),
            super::BTreeMap::new(),
        )
    }

    #[doc(hidden)]
    pub fn all(&self) -> Vec<TestFileOccurrences> {
        self.variants
            .values()
            .map(|variant| TestFileOccurrences {
                common: Arc::clone(&self.common),
                variant: Arc::clone(variant),
            })
            .collect()
    }
}
