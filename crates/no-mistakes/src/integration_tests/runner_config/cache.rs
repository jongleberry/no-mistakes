use super::{FileAnalysis, PreparedIntegrationRunnerConfigs, RunnerConfigFactPlan};
use crate::ast::ParsedProgramCache;
use crate::codebase::playwright_hooks::UnresolvedPlaywrightProject;
use crate::integration_tests::types::JestGap;
use anyhow::Result;
use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::path::{Path, PathBuf};
struct AnalysisCollector {
    analyses: BTreeMap<PathBuf, FileAnalysis>,
}

mod jest_gaps;
mod linked_roots;
mod playwright_projects;
mod vitest_json;
pub(crate) use jest_gaps::take_jest_gaps;
pub(in crate::integration_tests) use jest_gaps::{
    forget_ignored_jest_projects, record_jest_gap, record_jest_gap_at,
    record_unresolved_jest_config, without_jest_gaps,
};
pub(in crate::integration_tests) use linked_roots::linked_visible_files;
pub(crate) use linked_roots::{take_linked_roots, LinkedDiscoveryRoot};
pub use playwright_projects::PlaywrightConfigProjects;
pub(in crate::integration_tests) use playwright_projects::{
    record_playwright_config_projects, record_unresolved_projects,
};
pub(crate) use playwright_projects::{take_playwright_config_projects, take_unresolved_projects};
pub use vitest_json::VitestPlanGaps;
pub(in crate::integration_tests) use vitest_json::{
    record_plain_config, record_storybook_project, record_unresolved_vitest_projects,
    record_vitest_pattern_gap, record_vitest_source_gap,
};
pub(crate) use vitest_json::{take_vitest_plan_gaps, with_unresolved_vitest_projects};

struct RequestCache {
    plain_configs: HashSet<PathBuf>,
    unresolved_projects: BTreeMap<PathBuf, UnresolvedPlaywrightProject>,
    playwright_config_projects: BTreeMap<PathBuf, PlaywrightConfigProjects>,
    linked_roots: Vec<LinkedDiscoveryRoot>,
    jest_gaps: BTreeMap<(PathBuf, JestGap), u32>,
    unresolved_vitest_projects: BTreeMap<PathBuf, u32>,
    storybook_projects: BTreeMap<(PathBuf, Option<String>), bool>,
    vitest_patterns: BTreeSet<(PathBuf, &'static str)>,
    unindexed_vitest_source: bool,
    vitest_source_gaps: BTreeSet<(PathBuf, u32)>,
    programs: ParsedProgramCache,
    fact_plan: Option<RunnerConfigFactPlan>,
    helper_fact_paths: HashSet<PathBuf>,
    helper_facts: HashMap<PathBuf, crate::codebase::check_facts::CheckFileFacts>,
    sources: Option<std::sync::Arc<crate::codebase::ts_source::SourceStore>>,
}

impl RequestCache {
    fn new(
        fact_plan: Option<RunnerConfigFactPlan>,
        sources: Option<std::sync::Arc<crate::codebase::ts_source::SourceStore>>,
    ) -> Self {
        Self {
            plain_configs: HashSet::new(),
            programs: crate::ast::current_request_parse_cache().unwrap_or_default(),
            unresolved_projects: BTreeMap::new(),
            playwright_config_projects: BTreeMap::new(),
            linked_roots: Vec::new(),
            jest_gaps: BTreeMap::new(),
            unresolved_vitest_projects: BTreeMap::new(),
            storybook_projects: Default::default(),
            vitest_patterns: Default::default(),
            unindexed_vitest_source: false,
            vitest_source_gaps: Default::default(),
            fact_plan,
            helper_fact_paths: HashSet::new(),
            helper_facts: HashMap::new(),
            sources,
        }
    }

    fn record_unresolved(&mut self, entry: UnresolvedPlaywrightProject) {
        self.unresolved_projects.insert(entry.path.clone(), entry);
    }
}

thread_local! {
    static ANALYSIS_COLLECTORS: RefCell<Vec<AnalysisCollector>> =
        const { RefCell::new(Vec::new()) };
    static REQUEST_CACHES: RefCell<Vec<RequestCache>> = const { RefCell::new(Vec::new()) };
}

mod source;
pub(super) use source::read_request_source_with_session;
pub use source::with_request_sources;
pub(in crate::integration_tests) use source::{
    cached_sources, read_request_source, read_runner_config, scoped_resolver,
};

impl PreparedIntegrationRunnerConfigs {
    pub(crate) fn with_request_cache<T>(
        &self,
        fact_plan: Option<RunnerConfigFactPlan>,
        collect: impl FnOnce() -> T,
    ) -> (
        T,
        HashMap<PathBuf, crate::codebase::check_facts::CheckFileFacts>,
    ) {
        self.with_request_cache_and_sources(fact_plan, None, collect)
    }

    pub(crate) fn with_request_cache_and_sources<T>(
        &self,
        fact_plan: Option<RunnerConfigFactPlan>,
        sources: Option<std::sync::Arc<crate::codebase::ts_source::SourceStore>>,
        collect: impl FnOnce() -> T,
    ) -> (
        T,
        HashMap<PathBuf, crate::codebase::check_facts::CheckFileFacts>,
    ) {
        crate::ast::with_request_parse_cache(|| {
            REQUEST_CACHES.with(|caches| {
                caches.borrow_mut().push(RequestCache::new(
                    fact_plan,
                    sources.or_else(|| self.sources.clone()),
                ));
            });
            let result = collect();
            let helper_facts = REQUEST_CACHES.with(|caches| {
                caches
                    .borrow_mut()
                    .pop()
                    .expect("runner-config request cache must be active")
                    .into_helper_facts()
            });
            (result, helper_facts)
        })
    }
}

pub(super) fn collect_analyses<T>(
    collect: impl FnOnce() -> T,
) -> (T, BTreeMap<PathBuf, FileAnalysis>) {
    let owns_request_cache = REQUEST_CACHES.with(|caches| {
        let mut caches = caches.borrow_mut();
        if caches.is_empty() {
            caches.push(RequestCache::new(None, None));
            true
        } else {
            false
        }
    });
    ANALYSIS_COLLECTORS.with(|collectors| {
        collectors.borrow_mut().push(AnalysisCollector {
            analyses: BTreeMap::new(),
        });
    });
    let result = collect();
    let analyses = ANALYSIS_COLLECTORS.with(|collectors| {
        collectors
            .borrow_mut()
            .pop()
            .expect("runner-config analysis collector must be active")
            .analyses
    });
    if owns_request_cache {
        REQUEST_CACHES.with(|caches| {
            caches
                .borrow_mut()
                .pop()
                .expect("temporary runner-config request cache must be active");
        });
    }
    (result, analyses)
}

mod helper_facts;
mod programs;
pub(in crate::integration_tests) use programs::with_program;
pub(super) use programs::with_request_program;
