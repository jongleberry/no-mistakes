use super::PlaywrightFactPlan;
use crate::codebase::playwright_facts::DiscoveredTestFile;
use std::path::PathBuf;
use std::sync::Arc;

impl PlaywrightFactPlan {
    #[doc(hidden)]
    pub fn include_flow_tests(&mut self, paths: impl IntoIterator<Item = PathBuf>) {
        Arc::make_mut(&mut self.flow_tests).extend(paths);
    }

    #[doc(hidden)]
    pub fn flow_tests(&self) -> &crate::fx::PathSet {
        &self.flow_tests
    }

    #[doc(hidden)]
    pub fn add_test_selection(
        &mut self,
        settings: &crate::codebase::playwright_facts::Settings,
        files: Arc<Vec<DiscoveredTestFile>>,
        warnings: Vec<String>,
    ) {
        Arc::make_mut(&mut self.test_files_by_settings).insert(
            super::PlaywrightSettingsKey::new(settings),
            (files, Arc::new(warnings)),
        );
    }

    pub(crate) fn test_selections(&self) -> super::super::map::PlaywrightTestFilesBySettings {
        Arc::clone(&self.test_files_by_settings)
    }

    #[doc(hidden)]
    pub fn set_test_files_by_project(
        &mut self,
        mut files: Vec<(Option<String>, Arc<Vec<DiscoveredTestFile>>)>,
    ) {
        files.sort_by(|left, right| left.0.cmp(&right.0));
        files.dedup_by(|left, right| left.0 == right.0);
        self.test_files_by_project = Arc::new(files);
    }

    pub(crate) fn add_test_files_for_project(
        &mut self,
        project: Option<String>,
        files: Arc<Vec<DiscoveredTestFile>>,
    ) {
        let mut test_files = self.test_files_by_project.as_ref().clone();
        match test_files
            .iter_mut()
            .find(|(candidate, _)| candidate == &project)
        {
            Some((_, existing)) => {
                let mut merged = existing.as_ref().clone();
                merged.extend(files.iter().cloned());
                merged.sort_by(|left, right| left.path.cmp(&right.path));
                merged.dedup_by(|left, right| left.path == right.path);
                *existing = Arc::new(merged);
            }
            None => test_files.push((project, files)),
        }
        self.set_test_files_by_project(test_files);
    }

    #[doc(hidden)]
    pub fn test_files_by_project(&self) -> super::super::PlaywrightTestFilesByProject {
        Arc::clone(&self.test_files_by_project)
    }
}
