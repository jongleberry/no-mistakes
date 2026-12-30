use super::{FileAnalysis, PreparedIntegrationRunnerConfigs, RunnerConfigFactPlan};
use crate::ast::ParsedProgramCache;
use crate::codebase::playwright_hooks::UnresolvedPlaywrightProject;
use crate::integration_tests::types::JestGap;
use anyhow::Result;
use std::cell::RefCell;
use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::{Path, PathBuf};

struct AnalysisCollector {
    analyses: BTreeMap<PathBuf, FileAnalysis>,
}

mod jest_gaps;
mod linked_roots;
mod playwright_projects;
mod vitest_json;
pub(crate) use jest_gaps::take_jest_gaps;
pub(in crate::integration_tests) use linked_roots::{project_linked_dir, record_linked_root};
pub(crate) use linked_roots::{take_linked_roots, LinkedDiscoveryRoot};
pub(in crate::integration_tests) use jest_gaps::{
    forget_ignored_jest_projects, record_jest_gap, record_unresolved_jest_config, without_jest_gaps,
};
pub(in crate::integration_tests) use playwright_projects::record_unresolved_projects;
pub(crate) use playwright_projects::take_unresolved_projects;
pub use vitest_json::VitestPlanGaps;
pub(in crate::integration_tests) use vitest_json::{
    record_plain_config, record_unresolved_vitest_projects, record_vitest_source_gap,
};
pub(crate) use vitest_json::{take_vitest_plan_gaps, with_unresolved_vitest_projects};

struct RequestCache {
    plain_configs: HashSet<PathBuf>,
    unresolved_projects: BTreeMap<PathBuf, UnresolvedPlaywrightProject>,
    linked_roots: Vec<LinkedDiscoveryRoot>,
    jest_gaps: BTreeMap<(PathBuf, JestGap), u32>,
    unresolved_vitest_projects: BTreeMap<PathBuf, u32>,
    vitest_source_gaps: std::collections::BTreeSet<(PathBuf, u32)>,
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
            linked_roots: Vec::new(),
            jest_gaps: BTreeMap::new(),
            unresolved_vitest_projects: BTreeMap::new(),
            vitest_source_gaps: Default::default(),
            fact_plan,
            helper_fact_paths: HashSet::new(),
            helper_facts: HashMap::new(),
            sources,
        }
    }

    fn into_helper_facts(
        mut self,
    ) -> HashMap<PathBuf, crate::codebase::check_facts::CheckFileFacts> {
        if let Some(plan) = &self.fact_plan {
            for path in plan.primary_files.iter().chain(&plan.graph_files) {
                if self.helper_facts.contains_key(path) {
                    continue;
                }
                // Mirror the admission check ordinary collection uses
                // (`collect_fact_map_with_sources`/`_sequential_with_sources`).
                // A primary/graph path can be a non-JS/TS file reached only as
                // a setup-dependency trigger candidate (e.g. a JSON import),
                // and it is never handed to `ParsedProgramCache`, so it must
                // never gain a synthetic TS `parse_error` fact here either.
                if !crate::codebase::dependencies::extract::is_indexable(path) {
                    continue;
                }
                let Some(detail) = self.programs.parse_error(path) else {
                    continue;
                };
                let parse_error =
                    no_mistakes_ts_facts::syntax_error::located(path.display(), &detail);
                self.helper_facts.insert(
                    path.clone(),
                    crate::codebase::check_facts::CheckFileFacts {
                        ts: std::sync::Arc::new(crate::codebase::ts_source::facts::TsFileFacts {
                            parse_error: Some(parse_error.clone()),
                            ..Default::default()
                        }),
                        parse_error: Some(parse_error),
                        parsed: true,
                        ..Default::default()
                    },
                );
            }
        }
        self.helper_facts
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
pub(in crate::integration_tests) use source::{cached_sources, read_request_source, scoped_resolver};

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

mod helper_facts; mod programs;
pub(in crate::integration_tests) use programs::with_program; pub(super) use programs::with_request_program;
