use super::{vitest_scope_is_descendant, DepGraph, FxHashMap, Path, PathBuf, VitestSetupProject};
use crate::codebase::test_discovery::TestRunner;
use crate::codebase::ts_source::relative_slash_path;

// Only confirmed owners in descendant scopes can displace a candidate.
// Remember a representative for the sole config, or that multiple configs own
// the path. Either way each subsequent eligibility check is a lookup.
#[derive(Default)]
pub(super) struct NestedOwners {
    by_scope: FxHashMap<String, FxHashMap<PathBuf, Owner>>,
}

enum Owner {
    Single(usize),
    Multiple,
}

impl DepGraph {
    pub(super) fn has_nested_playwright_owner(
        &self,
        project: &VitestSetupProject,
        path: &Path,
    ) -> bool {
        let Some(scope) = project.scope.as_deref() else {
            return false;
        };
        let owners = self
            .playwright_owners
            .get_or_init(|| self.nested_playwright_owners());
        match owners.by_scope.get(scope).and_then(|tests| tests.get(path)) {
            Some(Owner::Single(index)) => {
                self.vitest_setup_projects[*index].config != project.config
            }
            Some(Owner::Multiple) => true,
            None => false,
        }
    }

    fn nested_playwright_owners(&self) -> NestedOwners {
        let mut index = NestedOwners::default();
        let projects = self
            .vitest_setup_projects
            .iter()
            .enumerate()
            .filter(|(_, project)| project.runner == TestRunner::Playwright)
            .filter_map(|(i, project)| Some((i, project, project.scope.as_deref()?)));
        for (_, _, scope) in projects.clone() {
            index.by_scope.entry(scope.to_owned()).or_default();
        }
        for (i, project, scope) in projects {
            let mut ancestors = index
                .by_scope
                .iter_mut()
                .filter(|(ancestor, _)| vitest_scope_is_descendant(ancestor, scope))
                .map(|(_, tests)| tests)
                .collect::<Vec<_>>();
            if ancestors.is_empty() {
                continue;
            }
            for test in &project.tests {
                if !project.matches_setup(&relative_slash_path(&self.root, test)) {
                    continue;
                }
                for tests in &mut ancestors {
                    let owner = tests.entry(test.clone()).or_insert(Owner::Single(i));
                    if matches!(owner, Owner::Single(other) if self.vitest_setup_projects[*other].config != project.config)
                    {
                        *owner = Owner::Multiple;
                    }
                }
            }
        }
        index
    }
}
