use super::super::{CheckFactMap, DepGraph};
use super::usable_ts;
use no_mistakes_core::codebase::analysis_session::AnalysisSession;
use no_mistakes_core::codebase::dependencies::extract::ImportKind;
use no_mistakes_core::codebase::test_filter::TestFileFilter;
use no_mistakes_core::fx::{FxHashMap, FxHashSet};
use std::path::{Path, PathBuf};
use std::sync::Arc;

#[path = "promise_init_reachability.rs"]
mod reachability;

#[derive(Clone, Copy, Default)]
struct PromiseWriteFlags {
    sync_top_level: bool,
    post_await_top_level: bool,
    in_callable: bool,
    first_top_level_await: Option<u32>,
    unconditional_await_end: Option<u32>,
    has_top_level_exec: bool,
}

#[derive(Default)]
struct FileInitEdges {
    static_imports: Vec<PathBuf>,
    runtime_loads: Vec<(PathBuf, ImportKind, u32)>,
    writes: PromiseWriteFlags,
    installer_call: Option<u32>,
}

struct StartupRun {
    root: PathBuf,
    is_test: bool,
    loaded: FxHashSet<PathBuf>,
    override_at: FxHashMap<PathBuf, u32>,
    has_any_override: bool,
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
            if usable_ts(facts, file).is_some_and(|ts| ts.value_flow.callbacks.promise_resolve.any)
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
            let pr = ts.value_flow.callbacks.promise_resolve;
            let mut info = FileInitEdges {
                installer_call: installer_call(file, graph, facts),
                writes: PromiseWriteFlags {
                    sync_top_level: pr.sync_top_level,
                    post_await_top_level: pr.post_await_top_level,
                    in_callable: pr.in_callable,
                    first_top_level_await: pr.first_top_level_await,
                    unconditional_await_end: pr.unconditional_top_level_await_end,
                    has_top_level_exec: pr.has_top_level_exec
                        || ts
                            .imported_bindings
                            .iter()
                            .any(|b| matches!(b.local.as_str(), "console" | "Promise"))
                        || ts.value_flow.bindings.iter().any(|b| {
                            b.scope == 0 && matches!(b.name.as_str(), "console" | "Promise")
                        }),
                },
                ..FileInitEdges::default()
            };
            for imp in &ts.imports {
                if imp.kind == ImportKind::Static && !imp.computed {
                    if let Some(target) = graph.resolved_runtime_import_file_for_kind(
                        file,
                        &imp.specifier,
                        ImportKind::Static,
                    ) {
                        let target = target.to_path_buf();
                        reverse
                            .entry(target.clone())
                            .or_default()
                            .push(file.to_path_buf());
                        info.static_imports.push(target);
                    }
                }
            }
            for (spec, kind, end_offset) in &ts.value_flow.callbacks.top_level_runtime_loads {
                if let Some(target) = graph.resolved_runtime_import_file_for_kind(file, spec, *kind)
                {
                    let target = target.to_path_buf();
                    reverse
                        .entry(target.clone())
                        .or_default()
                        .push(file.to_path_buf());
                    info.runtime_loads.push((target, *kind, *end_offset));
                }
            }
            edges.insert(file.to_path_buf(), info);
        }
        let test_only =
            reachability::collect_test_only_modules(root, &test_filter, facts, graph, session);
        let ancestors = reachability::collect_ancestors(&writers, &reverse);
        let mut has_non_test_parent = FxHashSet::default();
        for parent in &ancestors {
            if test_only.contains(parent) {
                continue;
            }
            if let Some(info) = edges.get(parent) {
                for child in info
                    .static_imports
                    .iter()
                    .chain(info.runtime_loads.iter().map(|(target, _, _)| target))
                {
                    if ancestors.contains(child) {
                        has_non_test_parent.insert(child.clone());
                    }
                }
            }
        }
        let mut runs = Vec::new();
        for candidate in &ancestors {
            let is_test = test_only.contains(candidate);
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
            let mut state = EvalState::default();
            eval_module(candidate, &edges, &mut state);
            runs.push(StartupRun {
                root: candidate.clone(),
                is_test,
                loaded: state.loaded,
                override_at: state.override_at,
                has_any_override: state.any_override_active,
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
                    && if in_function {
                        run.has_any_override
                    } else {
                        run.override_at
                            .get(file)
                            .is_some_and(|&at| call_offset >= at)
                    }
            })
    }
}

include!("promise_init_eval.rs");
