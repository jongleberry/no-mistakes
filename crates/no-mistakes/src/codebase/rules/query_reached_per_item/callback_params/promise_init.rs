use super::super::{CheckFactMap, DepGraph};
use super::usable_ts;
use crate::codebase::analysis_session::AnalysisSession;
use crate::codebase::dependencies::extract::ImportKind;
use crate::codebase::test_filter::TestFileFilter;
use crate::config::v2::NoMistakesConfig;
use crate::fx::{FxHashMap, FxHashSet};
use std::collections::{BTreeSet, VecDeque};
use std::path::{Path, PathBuf};
use std::sync::Arc;

#[derive(Default)]
struct FileInitEdges {
    static_imports: Vec<PathBuf>,
    runtime_loads: Vec<(PathBuf, u32)>,
}

struct StartupRun {
    root: PathBuf,
    is_test: bool,
    loaded: FxHashSet<PathBuf>,
    override_at: FxHashMap<PathBuf, u32>,
}

#[derive(Default)]
pub(super) struct PromiseOverrideIndex {
    writers: FxHashSet<PathBuf>,
    runs: Vec<StartupRun>,
}

impl PromiseOverrideIndex {
    pub(super) fn build(
        root: &Path,
        config: &NoMistakesConfig,
        graph: &DepGraph,
        facts: &CheckFactMap,
        session: Option<&AnalysisSession>,
    ) -> Self {
        let mut writers = FxHashSet::default();
        for file in facts.graph_file_universe() {
            if usable_ts(facts, file).is_some_and(|ts| ts.value_flow.callbacks.writes_promise_resolve)
            {
                writers.insert(file.to_path_buf());
            }
        }
        if writers.is_empty() {
            return Self::default();
        }
        let test_filter = test_filter_for(root, config, facts, session);
        let mut edges: FxHashMap<PathBuf, FileInitEdges> = FxHashMap::default();
        let mut reverse: FxHashMap<PathBuf, Vec<PathBuf>> = FxHashMap::default();
        for file in facts.graph_file_universe() {
            let Some(ts) = usable_ts(facts, file) else {
                continue;
            };
            let mut info = FileInitEdges::default();
            for imp in &ts.imports {
                if imp.kind == ImportKind::Static && !imp.computed {
                    if let Some(target) =
                        graph.resolved_import_file_for_kind(file, &imp.specifier, ImportKind::Static)
                    {
                        let target = target.to_path_buf();
                        reverse.entry(target.clone()).or_default().push(file.to_path_buf());
                        info.static_imports.push(target);
                    }
                }
            }
            for (spec, kind, end_offset) in &ts.value_flow.callbacks.top_level_runtime_loads {
                if let Some(target) = graph.resolved_import_file_for_kind(file, spec, *kind) {
                    let target = target.to_path_buf();
                    reverse.entry(target.clone()).or_default().push(file.to_path_buf());
                    info.runtime_loads.push((target, *end_offset));
                }
            }
            edges.insert(file.to_path_buf(), info);
        }
        let ancestors = collect_ancestors(&writers, &reverse);
        let mut has_non_test_parent = FxHashSet::default();
        for parent in &ancestors {
            if test_filter.is_match(root, parent) {
                continue;
            }
            if let Some(info) = edges.get(parent) {
                for child in info
                    .static_imports
                    .iter()
                    .chain(info.runtime_loads.iter().map(|(target, _)| target))
                {
                    if ancestors.contains(child) {
                        has_non_test_parent.insert(child.clone());
                    }
                }
            }
        }
        let mut runs = Vec::new();
        for candidate in &ancestors {
            let is_test = test_filter.is_match(root, candidate);
            let info = edges.get(candidate);
            let out_count = info.map_or(0, |e| e.static_imports.len() + e.runtime_loads.len());
            let has_runtime = info.is_some_and(|e| !e.runtime_loads.is_empty());
            if !(is_test
                || !has_non_test_parent.contains(candidate)
                || out_count >= 2
                || writers.contains(candidate)
                || has_runtime)
            {
                continue;
            }
            let mut visited = FxHashSet::default();
            let mut loaded = FxHashSet::default();
            let mut override_at = FxHashMap::default();
            let mut active = false;
            eval_module(
                candidate,
                &edges,
                &writers,
                &mut visited,
                &mut active,
                &mut loaded,
                &mut override_at,
            );
            runs.push(StartupRun {
                root: candidate.clone(),
                is_test,
                loaded,
                override_at,
            });
        }
        Self { writers, runs }
    }

    pub(super) fn is_overridden(
        &self,
        entry: &Path,
        file: &Path,
        call_offset: u32,
        in_function: bool,
    ) -> bool {
        self.writers.contains(file)
            || self.runs.iter().any(|run| {
                (!run.is_test || run.root == entry)
                    && run.loaded.contains(entry)
                    && run
                        .override_at
                        .get(file)
                        .is_some_and(|&at| in_function || call_offset >= at)
            })
    }
}

include!("promise_init_eval.rs");
