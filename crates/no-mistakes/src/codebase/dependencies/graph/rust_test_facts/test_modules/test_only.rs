use super::super::RustTestFacts;
use crate::fx::PathSet;
use std::path::Path;

impl RustTestFacts {
    pub fn compiled_only_by_tests(&self, path: &Path, configured: &PathSet) -> bool {
        let targets = self.test_module_targets.get(path);
        let targets = targets.map_or(&[][..], Vec::as_slice);
        let test_target = self.compiled.tests.contains_key(path)
            || targets
                .iter()
                .any(|t| matches!(t.target_flag, "--lib" | "--bin" | "--test"));
        let owner_build_input = self
            .owner(path)
            .is_some_and(|dir| self.build_input(dir, path));
        path.extension().is_some_and(|ext| ext == "rs")
            && !self.compiled.product.contains(path)
            && !self.compiled.product_reads_contains(path)
            && !owner_build_input
            && !self.build_consumers(path).next().is_some()
            && !self.incomplete_build_in_scope(configured)
            && test_target
    }

    fn incomplete_build_in_scope(&self, configured: &PathSet) -> bool {
        let graph = &self.workspace_deps;
        self.compiled.incomplete_builds().any(|dir| {
            if graph.dependency_overrides {
                return true;
            }
            graph.transitive_dependents(dir).iter().any(|dependent| {
                configured.is_empty()
                    || configured.contains(dependent)
                    || graph
                        .packages
                        .get(dependent)
                        .is_some_and(|meta| meta.has_binary)
            })
        })
    }
}
