use super::{BTreeMap, BTreeSet, CollectedDemand, FactDemand, PathBuf};
use std::path::Path;

#[derive(Default)]
pub(super) struct LiteralSupport {
    pub(super) importer_evidence_needed: bool,
    targets: BTreeSet<PathBuf>,
    followed: BTreeSet<PathBuf>,
    known_follows: BTreeMap<PathBuf, Vec<String>>,
}

impl LiteralSupport {
    pub(super) fn absorb(
        &mut self,
        id: usize,
        results: &[CollectedDemand],
        demands: &BTreeMap<PathBuf, Vec<FactDemand>>,
        pending: &mut BTreeSet<PathBuf>,
        resolve: &impl Fn(&str, &Path) -> Option<PathBuf>,
    ) {
        let hooks = crate::codebase::postgres_analysis::hooks();
        let mut queue = Vec::new();
        for result in results {
            let Some(facts) = result.1.iter().zip(&result.2).find_map(|(variant, facts)| {
                (variant.request == id).then_some(facts.as_ref()).flatten()
            }) else {
                continue;
            };
            self.importer_evidence_needed |= (hooks.needs_importer_evidence)(facts);
            let follow_all = (hooks.literal_import_specifiers)(facts, true);
            if !follow_all.is_empty() {
                let seed = if self.targets.contains(&result.0) {
                    follow_all.clone()
                } else {
                    (hooks.literal_import_specifiers)(facts, false)
                };
                self.known_follows.insert(result.0.clone(), follow_all);
                for specifier in seed {
                    if let Some(target) = resolve(&specifier, &result.0) {
                        queue.push(target);
                    }
                }
            }
        }
        while let Some(target) = queue.pop() {
            if !self.followed.insert(target.clone()) {
                continue;
            }
            if demands.contains_key(&target) {
                self.targets.insert(target.clone());
                pending.insert(target);
            } else if let Some(next) = self.known_follows.get(&target) {
                for specifier in next {
                    if let Some(resolved) = resolve(specifier, &target) {
                        queue.push(resolved);
                    }
                }
            }
        }
    }
}
