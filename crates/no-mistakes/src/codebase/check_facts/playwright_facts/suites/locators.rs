use super::super::PlaywrightTestFacts;
use super::{resolve, CheckFileFacts, FileIdMap, Lookup, Path, PlaywrightModuleResolution, Value};
use no_mistakes_playwright::facts::occurrence::TestOccurrenceScope;
use std::collections::{HashMap, HashSet};
use std::sync::Arc;

// Root-relative visits do not need a base URL, but their locators still
// need a test receiver. Resolve only registrations with pending locators.
pub(super) fn registrations(
    test: &PlaywrightTestFacts,
    files: &FileIdMap<CheckFileFacts>,
    resolver: &PlaywrightModuleResolution,
    spec: &Path,
) -> HashSet<u32> {
    let pending: HashSet<_> = test
        .common
        .text_locators
        .iter()
        .flat_map(|locator| locator.suite_path.iter().copied())
        .collect();
    let mut proven = HashMap::new();
    let mut registrations = HashSet::new();
    for usage in test.suite_uses.iter().filter(|usage| usage.registration) {
        let Some(id) = usage.suite_path.last().filter(|id| pending.contains(*id)) else {
            continue;
        };
        // Receiver identity is enough here. Only base URL inference needs
        // the stricter proof that the factory preserves the project page.
        if *proven.entry(&usage.receiver).or_insert_with(|| {
            matches!(
                resolve(files, resolver, spec, &usage.receiver, Lookup::Receiver),
                Some(Value::Test(_))
            )
        }) {
            registrations.insert(*id);
        }
    }
    registrations
}

impl PlaywrightTestFacts {
    // A middleware factory can have the same callback shape and title as
    // a real test. Keep its locators at file scope unless the graph proves
    // the registration that owns the navigation.
    pub(super) fn link_locators(&mut self, registrations: &HashSet<u32>) {
        let locators = &mut Arc::make_mut(&mut self.common).text_locators;
        for locator in locators {
            if !locator
                .suite_path
                .iter()
                .all(|id| registrations.contains(id))
            {
                locator.scope = TestOccurrenceScope::File;
                locator.test_name = None;
            }
            locator.suite_path.clear();
        }
    }
}
