fn resolve_local_action_descriptors(
    root: &Path,
    target: &str,
    universe: &HashSet<PathBuf>,
    action_dirs: &[PathBuf],
    links: Option<&LinkedInputs>,
) -> Vec<PathBuf> {
    let root = crate::codebase::ts_resolver::normalize_path(root);
    let Some(target) = target.strip_prefix("./") else {
        return Vec::new();
    };
    if !is_static_path_token(target) {
        return Vec::new();
    }
    let directory = crate::codebase::ts_resolver::normalize_path(
        &no_mistakes_invocation::RepoPath::resolve_os_path(&root, target),
    );
    if !directory.starts_with(&root)
        || !action_dirs
            .iter()
            .any(|action_dir| directory.starts_with(action_dir))
    {
        return Vec::new();
    }
    for name in ["action.yml", "action.yaml"] {
        let path = crate::codebase::ts_resolver::normalize_path(&directory.join(name));
        let found: Vec<_> = expand_workflow_targets(path, links)
            .into_iter()
            .filter(|p| universe.contains(p))
            .collect();
        if !found.is_empty() {
            return found;
        }
    }
    Vec::new()
}

fn expand_workflow_targets(path: PathBuf, links: Option<&LinkedInputs>) -> Vec<PathBuf> {
    let targets = links
        .map(|links| links.descendant_targets(&path))
        .unwrap_or_default();
    if targets.is_empty() {
        vec![path]
    } else {
        targets
    }
}
