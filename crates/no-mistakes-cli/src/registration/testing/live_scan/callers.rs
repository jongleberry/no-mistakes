use super::{parameter, Path, ResolvedCallSite, RuleDef, RuleFinding};

// A runner group supplies evidence about a scan. The same invocation can have
// different caller blockers in different projects. Match symbol_block::route's
// preference for a reference to the exact function over a namespace import.
#[derive(Default)]
pub(in super::super) struct CallerFindings(
    no_mistakes_core::fx::FxHashMap<(std::path::PathBuf, u32), (bool, RuleFinding)>,
);

impl CallerFindings {
    pub(in super::super) fn record(
        &mut self,
        root: &Path,
        application: &RuleDef,
        site: &ResolvedCallSite,
        cause: &super::super::owned::Cause,
    ) {
        use no_mistakes_rules_testing::test_no_live_repository_scan::cause::CauseKind;
        let indirect = cause.kind != CauseKind::NonDirectReference;
        let finding = parameter(root, application, site, cause);
        let key = (site.file.clone(), site.offset);
        self.insert(key, (indirect, finding));
    }

    pub(in super::super) fn merge(&mut self, group: Self) {
        for (key, candidate) in group.0 {
            self.insert(key, candidate);
        }
    }

    fn insert(&mut self, key: (std::path::PathBuf, u32), (indirect, finding): (bool, RuleFinding)) {
        if self.0.get(&key).is_none_or(|(priority, prior)| {
            (indirect, &finding.message) < (*priority, &prior.message)
        }) {
            self.0.insert(key, (indirect, finding));
        }
    }

    pub(in super::super) fn adds_sites(&self, known: &Self) -> bool {
        self.0.keys().any(|key| !known.0.contains_key(key))
    }

    pub(in super::super) fn into_findings(self) -> impl Iterator<Item = RuleFinding> {
        self.0.into_values().map(|(_, finding)| finding)
    }
}

#[cfg(test)]
#[path = "findings/callers/tests.rs"]
mod tests;
