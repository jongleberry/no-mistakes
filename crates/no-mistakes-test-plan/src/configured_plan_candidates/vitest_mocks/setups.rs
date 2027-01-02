use super::VitestMockFilter;
use no_mistakes_core::codebase::dependencies::graph::VitestSetupField;
use no_mistakes_core::codebase::test_discovery::TestRunner;
use no_mistakes_core::fx::FxHashSet;
use std::path::{Path, PathBuf};

impl VitestMockFilter<'_> {
    /// Guaranteed `setupFiles` / `setupFilesAfterEnv` shared by every discovered
    /// Vitest target owning `test`. Returns empty if any target is uncertain or
    /// belongs to a project without setup files.
    pub(super) fn guaranteed_setups(&self, test: &Path) -> Vec<PathBuf> {
        if let Some(cached) = self.setup_cache.borrow().get(test) {
            return cached.clone();
        }
        let result = self.compute_guaranteed_setups(test);
        self.setup_cache
            .borrow_mut()
            .insert(test.to_path_buf(), result.clone());
        result
    }

    fn compute_guaranteed_setups(&self, test: &Path) -> Vec<PathBuf> {
        let Some(targets) = self.discovered.targets_by_path.get(test) else {
            return Vec::new();
        };
        if targets.is_empty() || targets.iter().any(|t| t.runner != "vitest") {
            return Vec::new();
        }
        let rel = crate::plan::relative_path(self.root, test);
        let mut intersection: Option<FxHashSet<PathBuf>> = None;
        for target in targets {
            let matching: Vec<_> = self
                .graph
                .vitest_setup_projects()
                .iter()
                .filter(|p| {
                    p.runner == TestRunner::Vitest
                        && p.config == target.config
                        && p.runner_project == target.project
                        && !p.needs_confirmation
                        && !p.any_folder_tests.contains(test)
                        && p.matches_setup(&rel)
                })
                .collect();
            if matching.is_empty() {
                return Vec::new();
            }
            for project in matching {
                let setups: FxHashSet<PathBuf> = project
                    .setups_for_test(self.root, test)
                    .filter(|(_, field)| {
                        matches!(
                            field,
                            VitestSetupField::SetupFiles | VitestSetupField::SetupFilesAfterEnv
                        )
                    })
                    .map(|(path, _)| path.clone())
                    .collect();
                intersection = Some(match intersection {
                    None => setups,
                    Some(prev) => prev.intersection(&setups).cloned().collect(),
                });
                if intersection.as_ref().is_some_and(FxHashSet::is_empty) {
                    return Vec::new();
                }
            }
        }
        let mut out: Vec<PathBuf> = intersection.unwrap_or_default().into_iter().collect();
        out.sort();
        out
    }
}
