fn resolve_target(
    caller: &Path,
    call: &GoHelperCall,
    summaries: &BTreeMap<PathBuf, GoFileHttpSummary>,
    by_dir_pkg: &HashMap<(PathBuf, String, String), HelperKey>,
    facts: &LangFactMap,
) -> Option<HelperKey> {
    let caller_sum = summaries.get(caller)?;
    if let Some(alias) = &call.callee_pkg {
        let import_path = caller_sum.imports.get(alias)?;
        let files = facts.files_by_module.get(import_path)?;
        for file in files {
            if let Some(sum) = summaries.get(file) {
                if sum.helpers.iter().any(|h| h.name == call.callee_name) {
                    return Some((file.clone(), call.callee_name.clone()));
                }
            }
        }
        return None;
    }
    let dir = caller.parent()?.to_path_buf();
    let pkg = caller_sum.package_name.as_deref()?;
    by_dir_pkg
        .get(&(dir, pkg.to_owned(), call.callee_name.clone()))
        .cloned()
}
