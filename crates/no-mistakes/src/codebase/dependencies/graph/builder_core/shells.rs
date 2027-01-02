// Project once before file edges, symbol edges and diagnostics consume launches.
// Clone only the files that actually launch through a verified local tag.
pub(super) fn local_shells(
    paths: &[PathBuf],
    facts: &dyn TsFactLookup,
    resolver: &dyn ImportResolution,
) -> Option<TsFactMap> {
    use rayon::prelude::*;
    let entries: Vec<_> = paths
        .par_iter()
        .filter_map(|path| {
            let file = facts.get_ts_facts(path)?;
            let mut projected = None;
            for pending in &file.pending_shells {
                if shell_export(path, pending, facts, resolver) {
                    let output = projected.get_or_insert_with(|| file.clone());
                    output.process_spawns.extend_from_slice(&pending.edges);
                    output.process_spawn_gaps.extend_from_slice(&pending.gaps);
                }
            }
            projected.map(|file| (path.clone(), file))
        })
        .collect();
    (!entries.is_empty()).then(|| TsFactMap::from_iter_with_plan(entries, TsFactPlan::default()))
}

fn shell_export(
    path: &std::path::Path,
    pending: &crate::codebase::ts_process_spawn::PendingShell,
    facts: &dyn TsFactLookup,
    resolver: &dyn ImportResolution,
) -> bool {
    let mut target = resolver.resolve(&pending.source, path);
    let mut name = pending.name.as_str();
    let mut seen = FxHashSet::default();
    while let Some(file) = target {
        if !seen.insert((file.clone(), name)) {
            break;
        }
        let Some(module) = facts
            .get_ts_facts(&file)
            .filter(|f| f.parse_error.is_none())
        else {
            break;
        };
        let Some((source, imported)) = module.runtime_reexport(name) else {
            break;
        };
        name = imported;
        if !source.starts_with('.') {
            return source == "bun" && name == "$";
        }
        target = resolver.resolve(source, &file);
    }
    false
}
