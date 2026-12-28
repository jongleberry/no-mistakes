use super::PlaywrightOccurrenceKey;
use crate::codebase::playwright_facts::test_file_occurrences::{
    CommonOccurrences, TestFileOccurrences, VariantOccurrences,
};
use no_mistakes_playwright::facts::{occurrence::TestOccurrence, selectors::PlaywrightSelector};
use std::collections::BTreeMap;
use std::sync::Arc;
mod suites;
mod visits;
pub(super) use visits::Visits;

pub struct PlaywrightTestFacts {
    pub(crate) pending_ids:
        BTreeMap<PlaywrightOccurrenceKey, Vec<TestOccurrence<PlaywrightSelector>>>,
    pub(crate) suite_uses: Vec<no_mistakes_playwright::playwright_urls::SuiteUse>,
    pub(crate) uncertain_visits: Vec<(u32, String)>,
    factory_overrides: Vec<Vec<u32>>,
    common: Arc<CommonOccurrences>,
    variants: BTreeMap<PlaywrightOccurrenceKey, Arc<VariantOccurrences>>,
}

impl PlaywrightTestFacts {
    pub(crate) fn new(
        common: Arc<CommonOccurrences>,
        variants: BTreeMap<PlaywrightOccurrenceKey, Arc<VariantOccurrences>>,
    ) -> Self {
        Self {
            common,
            variants,
            pending_ids: BTreeMap::new(),
            factory_overrides: Vec::new(),
            suite_uses: Vec::new(),
            uncertain_visits: Vec::new(),
        }
    }

    pub(crate) fn select(&self, key: &PlaywrightOccurrenceKey) -> Option<TestFileOccurrences> {
        self.variants.get(key).map(|variant| TestFileOccurrences {
            common: Arc::clone(&self.common),
            variant: Arc::clone(variant),
        })
    }

    /// A suite override removes proof of coverage, but the planner still
    /// needs the original relative visit as a candidate.
    pub(crate) fn coverage(&self, key: &PlaywrightOccurrenceKey) -> Option<TestFileOccurrences> {
        let mut selected = self.select(key)?;
        if !self.factory_overrides.is_empty() {
            Arc::make_mut(&mut selected.variant).urls.retain(|url| {
                !no_mistakes_playwright::url::relative_goto(&url.value)
                    || !self
                        .factory_overrides
                        .iter()
                        .any(|scope| url.suite_path.starts_with(scope))
            });
        }
        Some(selected)
    }

    pub(crate) fn resolve_ids(
        &mut self,
        exports: &std::collections::HashMap<
            std::path::PathBuf,
            crate::codebase::playwright_facts::StaticExportValues,
        >,
    ) {
        use no_mistakes_playwright::selectors::extract_playwright::PreparedIds;
        for (key, mut pending) in std::mem::take(&mut self.pending_ids) {
            let variant = self
                .variants
                .get_mut(&key)
                .expect("pending selector variant");
            let selectors = &mut Arc::make_mut(variant).selectors;
            pending.retain_mut(|item| PreparedIds::finish(&mut item.value, exports));
            selectors.append(&mut pending);
            no_mistakes_playwright::facts::occurrence::dedup_occurrences_by_identity(selectors);
        }
    }

    pub(crate) fn common(&self) -> &CommonOccurrences {
        &self.common
    }
}

#[cfg(test)]
mod tests;
