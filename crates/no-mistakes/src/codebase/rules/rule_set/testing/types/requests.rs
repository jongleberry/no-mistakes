use crate::codebase::ci_workflows::ParsedWorkflowSet;
use crate::codebase::ts_source::SourceStore;
use no_mistakes_rule_kernel::finding::RuleFinding;
use no_mistakes_testing_engine::vitest_ci_path_coverage::{
    CoverageUnit, Options as VitestCiPathCoverageOptions,
};
use no_mistakes_testing_engine::vitest_project_merge::AnyFolder;
use oxc_ast::ast::Program;
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::sync::Arc;

#[derive(Default)]
pub struct CoveragePatchEvalOutcome {
    pub findings: Vec<RuleFinding>,
    pub advisories: Vec<RuleFinding>,
    pub coverage_incomplete: bool,
    pub unproven_files: BTreeSet<String>,
    pub used_allowance_files: Vec<String>,
}

pub struct CiPathCoverageRequest<'a> {
    pub root: &'a Path,
    pub opts: &'a VitestCiPathCoverageOptions,
    pub files: &'a [PathBuf],
    pub all_files: &'a [PathBuf],
    pub workflows: &'a ParsedWorkflowSet,
    pub sources: &'a SourceStore,
    pub units: &'a [CoverageUnit],
    pub unfiltered: &'a dyn Fn() -> (String, usize),
}

#[derive(Default)]
pub struct CiPathCoverageOutcome {
    pub findings: Vec<RuleFinding>,
    pub unanalyzable: Vec<RuleFinding>,
}

#[derive(Debug, Clone)]
pub struct MappedVitestProject {
    pub name: String,
    pub explicit: bool,
    pub scope: Option<String>,
    pub include: Vec<String>,
    pub unproven_include: Vec<String>,
    pub any_folder: AnyFolder,
    pub exclude: Vec<String>,
}

pub trait PolicySourceAccess {
    fn read_lossy(&self, path: &Path) -> Option<Arc<str>>;
    fn read_strict(&self, path: &Path) -> Option<Arc<str>>;
    fn with_parsed_program_raw(
        &self,
        path: &Path,
        source: Arc<str>,
        f: &mut dyn FnMut(&Program<'_>, &str),
    ) -> bool;
}
