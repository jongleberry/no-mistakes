// Resolve the imported declaration, preserving any class and method suffix.
fn imported_task<'a>(
    facts: &LangFactMap,
    names: &'a BTreeMap<PathBuf, Names>,
    modules: &Modules,
    source: &Path,
    job: &str,
) -> Option<&'a String> {
    for (index, _) in job.rmatch_indices('.') {
        let providers = [job[..index].to_owned()];
        let member = &job[index + 1..];
        let end = member.find('.').unwrap_or(member.len());
        if let Some((path, mut original)) = declaration(
            facts,
            names,
            modules,
            source,
            &providers,
            &member[..end],
            false,
        ) {
            original.push_str(&member[end..]);
            return names.get(&path)?.task_names.get(&original);
        }
    }
    None
}

fn link_tasks(
    facts: &mut LangFactMap,
    names: &BTreeMap<PathBuf, Names>,
    modules: &Modules,
    source: &Path,
    scope: &Names,
) {
    let jobs = scope
        .enqueues
        .values()
        .map(|(job, line, imported)| {
            let worker = if *imported {
                imported_task(facts, names, modules, source, job)
            } else {
                scope.task_names.get(job)
            };
            (worker.unwrap_or(job).clone(), *line)
        })
        .unzip();
    let file = facts.files.get_mut(source).expect("parsed Python file");
    (file.queue_enqueues, file.enqueue_lines) = jobs;
    (file.queue_workers, file.worker_lines) = scope.workers.values().cloned().unzip();
}
