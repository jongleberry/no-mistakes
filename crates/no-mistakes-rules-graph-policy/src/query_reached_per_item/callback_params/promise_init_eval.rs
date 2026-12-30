use no_mistakes_core::config::v2::NoMistakesConfig;

fn test_filter_for(
    root: &Path,
    config: &NoMistakesConfig,
    facts: &CheckFactMap,
    session: Option<&AnalysisSession>,
) -> Arc<TestFileFilter> {
    if let Some(session) = session {
        session.test_file_filter_with_visible(root, config, Some(facts.graph_file_universe()))
    } else {
        Arc::new(TestFileFilter::from_visible(
            root,
            config,
            facts.graph_file_universe(),
        ))
    }
}

#[derive(Default, Clone, Copy)]
struct ModuleEvalSummary {
    awaits_post_await_override: bool,
    reaches_callable_writer: bool,
}

#[derive(Default)]
struct EvalState {
    visited: FxHashSet<PathBuf>,
    summaries: FxHashMap<PathBuf, ModuleEvalSummary>,
    loaded: FxHashSet<PathBuf>,
    override_at: FxHashMap<PathBuf, u32>,
    sync_override_active: bool,
    async_override_active: bool,
    any_override_active: bool,
}

fn record_override_at(override_at: &mut FxHashMap<PathBuf, u32>, file: &Path, offset: u32) {
    let entry = override_at.entry(file.to_path_buf()).or_insert(offset);
    *entry = (*entry).min(offset);
}

fn eval_module(
    file: &Path,
    edges: &FxHashMap<PathBuf, FileInitEdges>,
    state: &mut EvalState,
) -> ModuleEvalSummary {
    if !state.visited.insert(file.to_path_buf()) {
        return state.summaries.get(file).copied().unwrap_or_default();
    }
    state.loaded.insert(file.to_path_buf());
    let Some(info) = edges.get(file) else {
        return ModuleEvalSummary::default();
    };
    let mut summary = ModuleEvalSummary::default();
    for dep in &info.static_imports {
        let dep_summary = eval_module(dep, edges, state);
        summary.awaits_post_await_override |= dep_summary.awaits_post_await_override;
        summary.reaches_callable_writer |= dep_summary.reaches_callable_writer;
    }
    if summary.awaits_post_await_override || state.sync_override_active {
        record_override_at(&mut state.override_at, file, 0);
    } else if state.async_override_active {
        if let Some(await_off) = info.writes.first_top_level_await {
            record_override_at(&mut state.override_at, file, await_off);
        }
    }
    if info.writes.in_callable {
        summary.reaches_callable_writer = true;
        state.any_override_active = true;
    }
    if info.writes.sync_top_level
        || (summary.reaches_callable_writer && info.writes.has_top_level_exec)
    {
        state.sync_override_active = true;
        state.any_override_active = true;
        record_override_at(&mut state.override_at, file, 0);
    }
    // Completion of an async dependency orders the importer, not its siblings.
    let sync_prefix = state.sync_override_active;
    state.sync_override_active |= summary.awaits_post_await_override;
    if info.writes.post_await_top_level {
        state.async_override_active = true;
        state.any_override_active = true;
        summary.awaits_post_await_override = true;
        // Calls before the suspending await still see the previous global.
        let boundary = info.writes.unconditional_await_end.unwrap_or(0);
        record_override_at(&mut state.override_at, file, boundary);
    }
    eval_runtime_loads(file, info, edges, state, &mut summary);
    if let Some(offset) = info.installer_call {
        record_override_at(&mut state.override_at, file, offset);
        summary.awaits_post_await_override = true;
        state.async_override_active = true;
    }
    if summary.awaits_post_await_override {
        state.sync_override_active = sync_prefix;
    }
    state.summaries.insert(file.to_path_buf(), summary);
    summary
}

fn eval_runtime_loads(
    file: &Path,
    info: &FileInitEdges,
    edges: &FxHashMap<PathBuf, FileInitEdges>,
    state: &mut EvalState,
    summary: &mut ModuleEvalSummary,
) {
    for (dep, kind, end_offset) in &info.runtime_loads {
        // The awaited import itself finishes at the boundary. Its initializer
        // runs before this module resumes and replaces Promise.resolve.
        if info.writes.post_await_top_level
            && info
                .writes
                .unconditional_await_end
                .is_none_or(|boundary| *end_offset > boundary)
        {
            state.sync_override_active = true;
        }
        if info.installer_call.is_some_and(|at| at < *end_offset) {
            state.sync_override_active = true;
        }
        let dep_summary = eval_module(dep, edges, state);
        summary.reaches_callable_writer |= dep_summary.reaches_callable_writer;
        let awaited_dynamic = *kind == ImportKind::Dynamic;
        if awaited_dynamic && dep_summary.awaits_post_await_override {
            summary.awaits_post_await_override = true;
        }
        if state.sync_override_active
            || (awaited_dynamic
                && (state.async_override_active || dep_summary.awaits_post_await_override))
            || (dep_summary.reaches_callable_writer && info.writes.has_top_level_exec)
        {
            record_override_at(&mut state.override_at, file, *end_offset);
        }
    }
}

fn installer_call(file: &Path, graph: &DepGraph, facts: &CheckFactMap) -> Option<u32> {
    use super::export_lookup::{lookup_exported_binding, ExportLookup};
    let calls = &usable_ts(facts, file)?
        .value_flow
        .callbacks
        .startup_import_calls;
    calls
        .iter()
        .filter_map(|(specifier, name, offset)| {
            let dep = graph.resolved_runtime_import_file_for_kind(file, specifier, ImportKind::Dynamic)?;
            let ExportLookup::Target(target, local) =
                lookup_exported_binding(graph, facts, dep, name, 0)
            else {
                return None;
            };
            let ts = usable_ts(facts, &target)?;
            let id = super::value_proof::exact_local_callable(ts, &local, 0)?;
            (!ts.value_flow.generator_callables.contains(&id)
                && ts.value_flow.callbacks.promise_writers.contains(&id))
                .then_some(*offset)
        })
        .min()
}
