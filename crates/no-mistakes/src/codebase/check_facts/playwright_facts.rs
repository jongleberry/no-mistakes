use super::PlaywrightOccurrenceKey;
use crate::codebase::playwright_facts::test_file_occurrences::{
    CommonOccurrences, TestFileOccurrences, VariantOccurrences,
};
use no_mistakes_playwright::facts::{occurrence::TestOccurrence, selectors::PlaywrightSelector};
use std::collections::BTreeMap;
use std::sync::Arc;
mod suites;
pub(super) use suites::has_options;
mod visits;
pub(super) use visits::Visits;

pub struct PlaywrightTestFacts {
    pub(crate) pending_ids:
        BTreeMap<PlaywrightOccurrenceKey, Vec<TestOccurrence<PlaywrightSelector>>>,
    pub(crate) suite_uses: Vec<no_mistakes_playwright::playwright_urls::SuiteUse>,
    #[doc(hidden)]
    pub uncertain_visits: Vec<(u32, String)>,
    factory_overrides: Vec<Vec<u32>>,
    suite_bases: Vec<suites::Base>,
    common: Arc<CommonOccurrences>,
    variants: BTreeMap<PlaywrightOccurrenceKey, Arc<VariantOccurrences>>,
}

impl PlaywrightTestFacts {
    /// Coverage follows the innermost suite's URL, but is withheld when any
    /// enclosing suite is uncertain or replaces the page. Keep existing planner
    /// edges for computed options. A literal initializer selects its own page.
    pub(crate) fn suite_occurrences(
        &self,
        key: &PlaywrightOccurrenceKey,
        configless: bool,
    ) -> Option<TestFileOccurrences> {
        let mut result = self.select(key)?;
        self.apply_bases(&mut result, true, configless);
        Some(result)
    }

    fn apply_bases(&self, result: &mut TestFileOccurrences, planning: bool, configless: bool) {
        if self.suite_bases.is_empty() {
            return;
        }
        let urls = &mut Arc::make_mut(&mut result.variant).urls;
        let mut resolved = Vec::new();
        urls.retain(|visit| {
            if !no_mistakes_playwright::url::relative_goto(&visit.value) {
                return true;
            }
            let mut keep = false;
            let mut blocked = false;
            let mut candidates = Vec::new();
            for base in self
                .suite_bases
                .iter()
                .filter(|b| visit.suite_path.starts_with(&b.path))
            {
                keep |= base.retain_project;
                blocked |= base.uncertain || base.url.is_none();
                candidates.push(base);
            }
            if candidates.is_empty() {
                return true;
            }
            if blocked && !planning {
                return false;
            }
            if !blocked {
                candidates = candidates
                    .into_iter()
                    .max_by_key(|base| (!base.registration, base.path.len()))
                    .into_iter()
                    .collect();
                keep = candidates[0].retain_project;
            }
            for base in candidates {
                if let Some(target) = base
                    .url
                    .as_ref()
                    .and_then(|url| url.join(&visit.value).ok())
                {
                    let mut mapped = visit.clone();
                    // Without a config there is no project origin for the route
                    // matcher. Only the suite's own origin can supply a path.
                    mapped.value = if configless
                        && base
                            .url
                            .as_ref()
                            .is_some_and(|url| url.origin() == target.origin())
                    {
                        target.path().to_owned()
                    } else {
                        target.into()
                    };
                    resolved.push(mapped);
                }
            }
            planning && keep
        });
        urls.extend(resolved);
    }

    pub(crate) fn new(
        common: Arc<CommonOccurrences>,
        variants: BTreeMap<PlaywrightOccurrenceKey, Arc<VariantOccurrences>>,
    ) -> Self {
        Self {
            common,
            variants,
            pending_ids: BTreeMap::new(),
            factory_overrides: Vec::new(),
            suite_bases: Vec::new(),
            suite_uses: Vec::new(),
            uncertain_visits: Vec::new(),
        }
    }

    fn remove_overridden_urls(&mut self, overrides: &[Vec<u32>]) {
        for variant in self.variants.values_mut() {
            std::sync::Arc::make_mut(variant).urls.retain(|url| {
                !no_mistakes_playwright::url::relative_goto(&url.value)
                    || !overrides
                        .iter()
                        .any(|scope| url.suite_path.starts_with(scope))
            });
        }
    }

    pub(crate) fn select(&self, key: &PlaywrightOccurrenceKey) -> Option<TestFileOccurrences> {
        self.variants.get(key).map(|variant| TestFileOccurrences {
            common: Arc::clone(&self.common),
            variant: Arc::clone(variant),
        })
    }

    /// Each route group needs the shared text locators to resolve reachable
    /// components. Independent selectors stay in the original group.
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
                        common: Arc::clone(&selected.common),
                    },
                    true,
                ));
            }
        }
        self.apply_bases(&mut selected, false, false);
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

#[cfg(any(test, feature = "test-support"))]
mod tests;
