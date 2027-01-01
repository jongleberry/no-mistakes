/// Build the preimage file map for queue planning. Complete preimages replace
/// the live entry. An incomplete preimage (in `diff_failures`) that holds no
/// worker registration keeps the live worker entry so its dispatch can be
/// widened, while an incomplete preimage for a non-worker file (such as an
/// imported processor) keeps its recovered facts.
fn build_removed_queue_files(
    files: &HashMap<PathBuf, no_mistakes_queue_engine::extract::FileFacts>,
    diff_facts: &HashMap<PathBuf, no_mistakes_queue_engine::extract::FileFacts>,
    diff_failures: &[PathBuf],
) -> HashMap<PathBuf, no_mistakes_queue_engine::extract::FileFacts> {
    let failed: crate::fx::FxHashSet<&PathBuf> = diff_failures.iter().collect();
    let mut before = files.clone();
    for (path, facts) in diff_facts {
        if failed.contains(path)
            && facts.workers.is_empty()
            && before.get(path).is_some_and(|live| !live.workers.is_empty())
        {
            continue;
        }
        before.insert(path.clone(), facts.clone());
    }
    // Widen live dispatch when no worker registration was recovered. A partial
    // parse that holds a worker registration keeps its recovered jobs.
    for path in diff_failures {
        if diff_facts
            .get(path)
            .is_some_and(|facts| !facts.workers.is_empty())
        {
            continue;
        }
        if let Some(current) = before.get_mut(path) {
            make_dispatch_uncertain(current);
        }
    }
    before
}

/// If a removed side cannot even be decoded, do not let the live file's exact
/// dispatch narrow routes that may have existed before the diff. The broad
/// target is intentionally conservative and stays inside this planning input.
fn make_dispatch_uncertain(facts: &mut no_mistakes_queue_engine::extract::FileFacts) {
    for worker in &mut facts.workers {
        worker.jobs.clear();
        worker.job_imports.clear();
        worker.dynamic_dispatch = true;
        worker.dispatch_uncertain = true;
    }
}
