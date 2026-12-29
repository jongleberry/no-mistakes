use super::super::PlaywrightTestFacts;
use super::{resolve, CheckFileFacts, FileIdMap, Lookup, Path, Value};
use no_mistakes_playwright::facts::occurrence::{TestOccurrence, TestOccurrenceScope};
use std::collections::HashMap;
use std::sync::Arc;

#[derive(Clone)]
pub(super) struct Owner {
    scope: TestOccurrenceScope,
    name: Option<String>,
}

pub(super) fn registrations(
    test: &PlaywrightTestFacts,
    files: &FileIdMap<CheckFileFacts>,
    resolver: &resolve::writes::Scope<'_>,
    spec: &Path,
) -> HashMap<u32, Owner> {
    let mut proven = HashMap::new();
    let mut registrations = HashMap::new();
    // The visitor emits parents first. Helpers inherit the closest proven
    // registration, or the native context already on the occurrence.
    for usage in test.suite_uses.iter().filter(|usage| usage.registration) {
        let Some(&id) = usage.suite_path.last() else {
            continue;
        };
        // Only base URL inference needs proof that the factory preserves page.
        if *proven.entry(&usage.receiver).or_insert_with(|| {
            matches!(
                resolve(files, resolver, spec, &usage.receiver, Lookup::Receiver),
                Some(Value::Test(_))
            )
        }) {
            registrations.insert(
                id,
                Owner {
                    scope: usage.callback_scope,
                    name: usage.test_name.clone(),
                },
            );
        } else if let Some(parent) = usage
            .parent_registration
            .and_then(|id| registrations.get(&id))
        {
            registrations.insert(id, parent.clone());
        }
    }
    registrations
}

fn link<T>(item: &mut TestOccurrence<T>, registrations: &HashMap<u32, Owner>) {
    if let Some(owner) = item.suite_path.last().and_then(|id| registrations.get(id)) {
        item.scope = owner.scope;
        item.test_name.clone_from(&owner.name);
    }
}

impl PlaywrightTestFacts {
    pub(super) fn link_locators(&mut self, registrations: &HashMap<u32, Owner>) {
        for locator in &mut Arc::make_mut(&mut self.common).text_locators {
            link(locator, registrations);
            locator.suite_path.clear();
        }
        for variant in self.variants.values_mut() {
            for url in &mut Arc::make_mut(variant).urls {
                link(url, registrations);
            }
        }
    }
}
