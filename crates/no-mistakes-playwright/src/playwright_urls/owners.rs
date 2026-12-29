use super::SuiteUse;
use crate::facts::occurrence::{TestOccurrence, TestOccurrenceScope};
use std::collections::HashMap;

#[derive(Clone)]
struct Owner {
    scope: TestOccurrenceScope,
    name: Option<String>,
}

pub struct RegistrationOwners(HashMap<u32, Owner>);

impl RegistrationOwners {
    /// Unknown registrations keep their identity unless they are nested in
    /// a test or hook. A proven helper always inherits its enclosing scope.
    pub fn new(uses: &[SuiteUse], mut resolve: impl FnMut(&SuiteUse) -> Option<bool>) -> Self {
        let mut receivers = HashMap::new();
        let mut owners = HashMap::new();
        // The visitor emits parents before their nested callbacks.
        for usage in uses.iter().filter(|usage| usage.registration) {
            let Some(&id) = usage.suite_path.last() else {
                continue;
            };
            let resolved = receivers
                .entry((&usage.receiver, &usage.hook))
                .or_insert_with(|| resolve(usage));
            let parent = usage.parent_registration.and_then(|id| owners.get(&id));
            if resolved.unwrap_or(usage.fallback_test && parent.is_none()) {
                owners.insert(
                    id,
                    Owner {
                        scope: usage.callback_scope,
                        name: usage.test_name.clone(),
                    },
                );
            } else if let Some(parent) = parent {
                owners.insert(id, parent.clone());
            }
        }
        Self(owners)
    }

    pub fn apply<T>(&self, item: &mut TestOccurrence<T>) {
        if let Some(owner) = item.suite_path.last().and_then(|id| self.0.get(id)) {
            item.scope = owner.scope;
            item.test_name.clone_from(&owner.name);
        }
    }
}
