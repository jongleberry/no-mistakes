use super::super::PlaywrightTestFacts;
use super::{resolve, CheckFileFacts, FileIdMap, Lookup, Path, Value};
use no_mistakes_playwright::playwright_urls::RegistrationOwners;
use std::sync::Arc;

pub(super) fn registrations(
    test: &PlaywrightTestFacts,
    files: &FileIdMap<CheckFileFacts>,
    resolver: &resolve::writes::Scope<'_>,
    spec: &Path,
) -> RegistrationOwners {
    RegistrationOwners::new(&test.suite_uses, |receiver| {
        match resolve(files, resolver, spec, receiver, Lookup::Receiver) {
            Some(Value::Test(_)) => Some(true),
            // A function can forward to Playwright without returning a test.
            None | Some(Value::UnknownTest | Value::Function(_)) => None,
            Some(_) => Some(false),
        }
    })
}

impl PlaywrightTestFacts {
    pub(super) fn link_locators(&mut self, registrations: &RegistrationOwners) {
        for locator in &mut Arc::make_mut(&mut self.common).text_locators {
            registrations.apply(locator);
            locator.suite_path.clear();
        }
        for variant in self.variants.values_mut() {
            for url in &mut Arc::make_mut(variant).urls {
                registrations.apply(url);
            }
        }
    }
}
