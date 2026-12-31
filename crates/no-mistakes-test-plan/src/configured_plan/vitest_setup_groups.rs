use no_mistakes_core::integration_tests::types::ConfigProject;
use no_mistakes_core::tests::{SelectedTest, TestFramework, TestPlanGroupResult, Warning};
use no_mistakes_core::codebase::test_discovery::DiscoveredTests;
use std::collections::{BTreeMap, HashSet};
use std::path::{Path, PathBuf};

#[derive(Clone, Copy)]
pub struct VitestSetupFallbackInputs<'a> {
    pub framework: TestFramework,
    pub root: &'a Path,
    pub changed_files: &'a [PathBuf],
    pub deleted_files: &'a [PathBuf],
    pub projects: Option<&'a [ConfigProject]>,
    pub discovered: &'a DiscoveredTests,
    pub has_global_limit: bool,
    pub all_test_count: usize,
}

pub struct VitestSetupSelection<'a> {
    pub counted: &'a HashSet<String>,
    pub used: &'a mut HashSet<String>,
    pub selected_map: &'a mut BTreeMap<PathBuf, SelectedTest>,
    pub group_results: &'a mut Vec<TestPlanGroupResult>,
    pub fallback_reasons: &'a mut Vec<String>,
}

pub struct VitestSetupFallback<'a> {
    inputs: VitestSetupFallbackInputs<'a>,
    checked_dependency_group: bool,
    pub diagnostics: Vec<Warning>,
}

impl<'a> VitestSetupFallback<'a> {
    pub fn new(inputs: VitestSetupFallbackInputs<'a>) -> Self {
        Self {
            inputs,
            checked_dependency_group: false,
            diagnostics: Vec::new(),
        }
    }

    pub fn apply_dependency_group(
        &mut self,
        selection: VitestSetupSelection<'_>,
        result_index: usize,
        remaining_group: usize,
        remaining_global: usize,
    ) -> usize {
        self.checked_dependency_group = true;
        self.apply(
            selection,
            Some((result_index, remaining_group)),
            remaining_global,
        )
        .unwrap_or_default()
    }

    pub fn checked_dependency_group(&self) -> bool {
        self.checked_dependency_group
    }

    pub fn into_lockfile_diagnostics(self, used: &HashSet<String>) -> Vec<Warning> {
        if self.checked_dependency_group
            || !matches!(
                self.inputs.framework,
                TestFramework::Vitest | TestFramework::Jest | TestFramework::Playwright
            )
        {
            return self.diagnostics;
        }
        super::vitest_setup_fallback::selection_for_framework(
            self.inputs.framework,
            self.inputs.root,
            (self.inputs.changed_files, self.inputs.deleted_files),
            self.inputs.projects,
            self.inputs.discovered,
            used,
            0,
        )
        .map_or_else(Vec::new, |fallback| fallback.diagnostics)
    }

    pub fn apply_without_dependency_group(
        &mut self,
        selection: VitestSetupSelection<'_>,
        remaining_global: usize,
    ) {
        self.apply(selection, None, remaining_global);
    }

    fn apply(
        &mut self,
        selection: VitestSetupSelection<'_>,
        dependency_group: Option<(usize, usize)>,
        remaining_global: usize,
    ) -> Option<usize> {
        super::vitest_setup_fallback::apply_selection(
            &self.inputs,
            selection,
            &mut self.diagnostics,
            dependency_group,
            remaining_global,
        )
    }
}
