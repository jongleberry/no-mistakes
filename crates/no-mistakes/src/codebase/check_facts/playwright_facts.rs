use super::PlaywrightOccurrenceKey;
use crate::codebase::playwright_facts::test_file_occurrences::{
    CommonOccurrences, TestFileOccurrences, VariantOccurrences,
};
use no_mistakes_playwright::facts::{occurrence::TestOccurrence, selectors::PlaywrightSelector};
use std::collections::BTreeMap;
use std::sync::Arc;
mod suites;
pub(super) use suites::has_factory_declaration;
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

    /// Related queries still need the affected relative visits as possible
    /// edges. Keep selectors and all other visits on the original file.
    pub(crate) fn coverage(
        &self,
        key: &PlaywrightOccurrenceKey,
    ) -> Option<Vec<(TestFileOccurrences, bool)>> {
        let mut selected = self.select(key)?;
        let mut groups = Vec::new();
        if !self.factory_overrides.is_empty() {
            let urls: Vec<_> = Arc::make_mut(&mut selected.variant)
                .urls
                .extract_if(.., |url| {
                    no_mistakes_playwright::url::relative_goto(&url.value)
                        && self
                            .factory_overrides
                            .iter()
                            .any(|scope| url.suite_path.starts_with(scope))
                })
                .collect();
            if !urls.is_empty() {
                groups.push((
                    TestFileOccurrences {
                        variant: Arc::new(VariantOccurrences {
                            urls,
                            ..Default::default()
                        }),
                        ..Default::default()
                    },
                    true,
                ));
            }
        }
        groups.push((selected, false));
        Some(groups)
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
