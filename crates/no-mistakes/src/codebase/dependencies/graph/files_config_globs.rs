fn prefixed_queue_globs_enqueues(project: &crate::config::v2::schema::Project) -> Vec<String> {
    prefix_project_globs(project.root.as_deref(), project.queues.enqueue_globs())
}

fn prefixed_queue_globs_workers(project: &crate::config::v2::schema::Project) -> Vec<String> {
    prefix_project_globs(project.root.as_deref(), project.queues.worker_globs())
}

fn flatten_queue_globs(
    v2_config: &crate::config::v2::NoMistakesConfig,
    select: fn(&crate::config::v2::schema::Project) -> Vec<String>,
) -> Vec<String> {
    v2_config.projects.values().flat_map(select).collect()
}

fn flatten_queue_glob_clusters(
    v2_config: &crate::config::v2::NoMistakesConfig,
) -> HashMap<String, Option<String>> {
    let mut clusters = HashMap::new();
    for project in v2_config.projects.values() {
        let cluster = project.queues.cluster.clone();
        for glob in prefixed_queue_globs_enqueues(project)
            .into_iter()
            .chain(prefixed_queue_globs_workers(project))
        {
            clusters.entry(glob).or_insert_with(|| cluster.clone());
        }
    }
    clusters
}

fn flatten_trpc_routers(v2_config: &crate::config::v2::NoMistakesConfig) -> Vec<String> {
    v2_config
        .projects
        .values()
        .flat_map(|project| prefix_project_globs(project.root.as_deref(), &project.trpc.routers))
        .collect()
}

fn project_glob_prefix(root: Option<&str>) -> Option<&str> {
    root.map(str::trim)
        .map(|root| root.trim_start_matches("./").trim_end_matches('/'))
        .filter(|root| !root.is_empty() && *root != ".")
}

/// [`prefix_project_globs`] for a message: the project root is not escaped.
pub(crate) fn authored_project_glob(root: Option<&str>, glob: &str) -> String {
    let glob = glob.trim_start_matches("./");
    match project_glob_prefix(root) {
        Some(root) if no_mistakes_rule_kernel::paths::after_directory(root, glob).is_none() => {
            format!("{root}/{glob}")
        }
        _ => glob.to_string(),
    }
}

pub(in crate::codebase::dependencies::graph) fn resolve_graph_playwright_configs(
    root: &Path,
    v2_config: Option<&crate::config::v2::NoMistakesConfig>,
    visible_paths: &[PathBuf],
) -> Vec<PathBuf> {
    if let Some(configs) = v2_config.and_then(|c| c.tests.playwright.configs.as_ref()) {
        return configs
            .values()
            .into_iter()
            .map(|path| crate::config::resolve(root, Path::new(&path)))
            .collect();
    }
    let root = crate::codebase::ts_resolver::normalize_path(root);
    let mut configs: Vec<PathBuf> = visible_paths
        .iter()
        .filter(|path| {
            crate::codebase::ts_resolver::normalize_path(path).parent() == Some(root.as_path())
        })
        .filter(|path| {
            path.file_name()
                .is_some_and(crate::playwright::config::is_playwright_config_name)
        })
        .cloned()
        .collect();
    configs.sort();
    configs
}

#[doc(hidden)]
pub fn prefix_project_globs(root: Option<&str>, globs: &[String]) -> Vec<String> {
    let prefix = project_glob_prefix(root);
    globs
        .iter()
        .map(|glob| {
            let glob = glob.trim_start_matches("./");
            match prefix {
                Some(root) if glob == root => no_mistakes_rule_kernel::paths::literal_path_glob(root),
                Some(root) => no_mistakes_rule_kernel::paths::glob_below_directory(root, glob),
                None => glob.to_string(),
            }
        })
        .collect()
}
