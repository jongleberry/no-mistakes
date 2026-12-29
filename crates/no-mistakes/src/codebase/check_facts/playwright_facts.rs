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
    pub(crate) uncertain_visits: Vec<(u32, String)>,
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
        planning: bool,
    ) -> Option<TestFileOccurrences> {
        let mut result = self.select(key)?;
        if self.suite_bases.is_empty() {
            return Some(result);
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
                    mapped.value = target.into();
                    resolved.push(mapped);
                }
            }
            planning && keep
        });
        urls.extend(resolved);
        Some(result)
    }

    pub(crate) fn new(
        common: Arc<CommonOccurrences>,
        variants: BTreeMap<PlaywrightOccurrenceKey, Arc<VariantOccurrences>>,
    ) -> Self {
        Self {
            common,
            variants,
            pending_ids: BTreeMap::new(),
            suite_bases: Vec::new(),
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
