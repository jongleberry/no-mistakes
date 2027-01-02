type QueuePlanFiles = HashMap<PathBuf, no_mistakes_queue_engine::extract::FileFacts>;

struct RemovedQueueProjections {
    recovered: QueuePlanFiles,
    widened: Option<QueuePlanFiles>,
    aliases: HashMap<PathBuf, PathBuf>,
}

/// Keep the recovered modules separate from live registrations. A partial
/// rename can omit registrations even if some workers survived parsing.
fn build_removed_queue_projections(
    files: &QueuePlanFiles,
    options: &GraphConfigOptions,
) -> Option<RemovedQueueProjections> {
    let diff_facts = &options.queue_diff_facts;
    let diff_failures = &options.queue_diff_failures;
    let failed_renames = &options.queue_failed_renames;
    if diff_facts.is_empty() && diff_failures.is_empty() {
        return None;
    }
    // Resolve both import spellings against one module at the old location
    // so its relative imports and worker indices keep their original meaning.
    let mut aliases = HashMap::new();
    for (after, before) in failed_renames {
        if diff_facts.contains_key(before) {
            aliases.insert(after.clone(), before.clone());
            aliases.insert(before.clone(), before.clone());
        }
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
    // A failed rename may have several destinations. Same-path edits
    // still use recovered registrations when the fragment contains them.
    let widened_paths = diff_failures
        .iter()
        .filter(|path| {
            diff_facts
                .get(*path)
                .is_some_and(|facts| facts.workers.is_empty())
        })
        .chain(failed_renames.keys());
    let mut widened = None;
    for path in widened_paths {
        if files.get(path).is_some_and(|live| !live.workers.is_empty()) {
            let projection = widened.get_or_insert_with(|| files.clone());
            if let Some(current) = projection.get_mut(path) {
                make_dispatch_uncertain(current);
            }
        }
    }
    Some(RemovedQueueProjections {
        recovered,
        widened,
        aliases,
    })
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
