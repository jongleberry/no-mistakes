use serde::Deserialize;
use std::collections::BTreeMap;

#[derive(Clone, Deserialize, Default)]
#[serde(default, rename_all = "camelCase", deny_unknown_fields)]
pub struct WorkflowSelector {
    pub path: String,
    pub job: String,
    pub step_id: String,
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
pub struct Options {
    pub project_filters: BTreeMap<String, Vec<String>>,
    pub source_globs_by_project: BTreeMap<String, Vec<String>>,
    pub workflows: Vec<WorkflowSelector>,
    pub include_vitest_project_globs: Option<bool>,
    pub include_full_suite_triggers: Option<bool>,
    pub explicit_projects_only: bool,
}

#[derive(Debug)]
pub struct CoverageUnit {
    pub project: String,
    pub source: CoverageSource,
    pub patterns: Vec<String>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum CoverageSource {
    TestInclude,
    FullSuiteTrigger,
    ConfiguredSource,
}

impl CoverageSource {
    pub fn label(self) -> &'static str {
        match self {
            CoverageSource::TestInclude => "test include",
            CoverageSource::FullSuiteTrigger => "full-suite trigger",
            CoverageSource::ConfiguredSource => "configured source",
        }
    }

    pub fn uses_all_files(self) -> bool {
        self != CoverageSource::TestInclude
    }
}
