//! Shared call-time evidence for direct calls, helper entry points and preloads.
use super::{mocks::Target, preload::Order, PathBuf};
use no_mistakes_rules_testing::test_no_unmocked_dynamic_imports::TestFacts;
use std::collections::HashSet;

pub(super) struct Coverage {
    opaque: HashSet<PathBuf>,
    certain: HashSet<Target>,
    possible: Option<HashSet<Target>>,
}

impl Coverage {
    pub(super) fn at(
        test: &TestFacts,
        pos: &[u32],
        resolve: &dyn Fn(&[String]) -> HashSet<PathBuf>,
    ) -> Self {
        // Literal replacements must agree across callback placements. An opaque
        // factory in any possible placement can affect every export of its module.
        let mut opaque = HashSet::new();
        let mut active = |possible| {
            test.bun.covered_factories(pos, possible, |factories| {
                let mut targets = HashSet::new();
                for factory in factories {
                    let Some(name) = &factory.name else { continue };
                    for path in resolve(std::slice::from_ref(name)) {
                        if let Some(exports) = &factory.exports {
                            targets.extend(
                                exports
                                    .iter()
                                    .map(|export| (path.clone(), Some(export.clone()))),
                            );
                            if possible {
                                targets.insert((path, None));
                            }
                        } else if possible {
                            opaque.insert(path);
                        }
                    }
                }
                targets
            })
        };
        Self {
            certain: active(false).unwrap_or_default(),
            possible: active(true),
            opaque,
        }
    }

    pub(super) fn resolved(&self) -> bool {
        self.possible.is_some()
    }

    pub(super) fn opaque(&self, target: &Target) -> bool {
        !self.resolved() || self.opaque.contains(&target.0)
    }

    // Without an initialized preload, an unnamed local export still needs
    // the module-level gap. It is not evidence about any named replacement.
    pub(super) fn local_order(&self, target: &Target, preloads: &[PathBuf]) -> Order {
        let order = self.order(target);
        if order == Order::Before
            && !preloads.contains(&target.0)
            && self
                .possible
                .as_ref()
                .is_some_and(|set| set.contains(&(target.0.clone(), None)))
        {
            return Order::Unknown;
        }
        order
    }

    pub(super) fn order(&self, target: &Target) -> Order {
        if self.opaque(target) {
            Order::Unknown
        } else if self.certain.contains(target) {
            Order::After
        } else if target.1.is_some()
            && self
                .possible
                .as_ref()
                .is_some_and(|set| set.contains(target))
        {
            Order::Unknown
        } else {
            Order::Before
        }
    }
}
