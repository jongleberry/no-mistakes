/// Build preimage file maps for queue planning without mixing worker indices
/// or imports from two versions of the same file.
///
/// The first projection resolves all recovered diff facts (preserving
/// exported processors and recovered registrations) and widens failed paths
/// that recovered no facts. When a failed path recovered facts without any
/// worker registration for a file whose live version registers a worker, a
/// second pure-live projection widens that live worker's dispatch so neither
/// recovered exports nor live worker widening are lost.
fn build_removed_queue_projections(
    files: &HashMap<PathBuf, no_mistakes_queue_engine::extract::FileFacts>,
    diff_facts: &HashMap<PathBuf, no_mistakes_queue_engine::extract::FileFacts>,
    diff_failures: &[PathBuf],
) -> Vec<HashMap<PathBuf, no_mistakes_queue_engine::extract::FileFacts>> {
    if diff_facts.is_empty() && diff_failures.is_empty() {
        return Vec::new();
    }
    let mut recovered = files.clone();
    for (path, facts) in diff_facts {
        recovered.insert(path.clone(), facts.clone());
    }
    for path in diff_failures {
        if diff_facts.contains_key(path) {
            continue;
        }
        if let Some(current) = recovered.get_mut(path) {
            make_dispatch_uncertain(current);
        }
    }
    let widened_paths: Vec<&PathBuf> = diff_failures
        .iter()
        .filter(|path| {
            diff_facts
                .get(*path)
                .is_some_and(|facts| facts.workers.is_empty())
                && files.get(*path).is_some_and(|live| !live.workers.is_empty())
        })
        .collect();
    if widened_paths.is_empty() {
        return vec![recovered];
    }
    let mut widened = files.clone();
    for path in widened_paths {
        if let Some(current) = widened.get_mut(path) {
            make_dispatch_uncertain(current);
        }
    }
    vec![recovered, widened]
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
