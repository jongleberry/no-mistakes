type HelperIndex = HashMap<(PathBuf, String, String), Option<HelperKey>>;

fn resolve_target(
    caller: &Path,
    call: &GoHelperCall,
    summaries: &BTreeMap<PathBuf, GoFileHttpSummary>,
    by_dir_pkg: &HelperIndex,
    facts: &LangFactMap,
) -> Option<HelperKey> {
    let caller_sum = summaries.get(caller)?;
    if let Some(alias) = &call.callee_pkg {
        let import_path = caller_sum.imports.get(alias)?;
        let files = facts.files_by_module.get(import_path)?;
        let mut candidates = files.iter().filter(|file| {
            summaries
                .get(*file)
                .is_some_and(|sum| sum.helpers.iter().any(|h| h.name == call.callee_name))
        });
        let file = candidates.next()?;
        return candidates
            .next()
            .is_none()
            .then(|| (file.clone(), call.callee_name.clone()));
    }
    let dir = caller.parent()?.to_path_buf();
    let pkg = caller_sum.package_name.as_deref()?;
    by_dir_pkg
        .get(&(dir, pkg.to_owned(), call.callee_name.clone()))
        .cloned()
        .flatten()
}

// An implicit import binds the package clause, even for a versioned path.
// Keep the path fallback for external packages with no source in this request.
fn bind_imports(summaries: &mut BTreeMap<PathBuf, GoFileHttpSummary>, facts: &LangFactMap) {
    let packages: HashMap<_, _> = facts
        .files_by_module
        .iter()
        .filter_map(|(module, files)| {
            let name = files
                .iter()
                .find_map(|file| summaries.get(file)?.package_name.clone())?;
            Some((module, name))
        })
        .collect();
    for summary in summaries.values_mut() {
        for module in summary.unaliased.drain(..) {
            let name = packages
                .get(&module)
                .cloned()
                .unwrap_or_else(|| module.rsplit('/').next().unwrap_or(&module).to_owned());
            summary.imports.entry(name).or_insert(module);
        }
    }
}

fn record_handlers(
    facts: &mut LangFactMap,
    gaps: &[(PathBuf, usize, String)],
    handler: &Path,
    routes: &[NativeRouteFact],
) {
    for (caller, line, _) in gaps {
        if let Some(file) = facts.files.get_mut(caller) {
            file.mount_handlers.entry(*line).or_default().extend(
                routes
                    .iter()
                    .map(|route| (handler.to_owned(), route.clone())),
            );
        }
    }
}
