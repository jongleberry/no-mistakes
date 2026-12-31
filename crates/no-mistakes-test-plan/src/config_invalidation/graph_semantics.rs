/// Settings which affect the graph shared by every framework. A change here
/// cannot safely be attributed to one runner, so every framework fails open.
/// Resource-only project roots remain scoped through
/// `framework_trigger_projects`; roots that resolve routes or Next.js layout
/// ownership are retained below because they change shared graph semantics.
#[derive(PartialEq)]
struct GlobalGraphSemantics {
    frontend_root: Option<String>,
    assert_no_fetch: Option<bool>,
    react_traits: Option<ReactTraitsConfig>,
    filesystem: FilesystemConfig,
    infra: InfraConfig,
    queues: QueuesTopLevelConfig,
    effects: BTreeMap<String, EffectKindConfig>,
    projects: BTreeMap<String, GraphProjectSemantics>,
    // Only these rule options are read by graph configuration preparation.
    rules: Vec<RuleDef>,
    language_frontends: serde_json::Value,
}

#[derive(PartialEq)]
struct GraphProjectSemantics {
    type_: Option<ProjectType>,
    root: Option<String>,
    routes: Vec<String>,
    queues: QueueConfig,
    rewrites: Vec<RewriteRule>,
}

fn global_graph_semantics(config: &NoMistakesConfig) -> GlobalGraphSemantics {
    let projects = config
        .projects
        .iter()
        .map(|(name, project)| {
            (
                name.clone(),
                GraphProjectSemantics {
                    type_: project.type_.clone(),
                    root: graph_project_root(project),
                    routes: project.routes.clone(),
                    queues: project.queues.clone(),
                    rewrites: project.rewrites.clone(),
                },
            )
        })
        .collect();
    GlobalGraphSemantics {
        frontend_root: config.frontend_root.clone(),
        assert_no_fetch: config.assert_no_fetch,
        react_traits: config.react_traits.clone(),
        filesystem: config.filesystem.clone(),
        infra: config.infra.clone(),
        queues: config.queues.clone(),
        effects: config.effects.clone(),
        projects,
        rules: graph_rules(config),
        language_frontends: serde_json::json!({
            "python": &config.tests.python,
            "go": &config.tests.go,
            "rust": &config.tests.rust,
            "rails": &config.tests.rails,
            "php": &config.tests.php,
            "java": &config.tests.java,
            "kotlin": &config.tests.kotlin,
            "elixir": &config.tests.elixir,
            "dart": &config.tests.dart,
        }),
    }
}

fn graph_project_root(project: &Project) -> Option<String> {
    let server_routes =
        !project.routes.is_empty() && matches!(project.type_, None | Some(ProjectType::Server));
    (server_routes || project.type_ == Some(ProjectType::Nextjs))
        .then(|| project.root.clone())
        .flatten()
}

fn graph_rules(config: &NoMistakesConfig) -> Vec<RuleDef> {
    const GRAPH_RULES: [&str; 4] = [
        "route-consistency",
        "queue-dashboard-reachability",
        "http-route-static-paths",
        "http-call-static-paths",
    ];
    config
        .rules
        .iter()
        .filter(|rule| GRAPH_RULES.contains(&rule.rule.as_str()))
        .cloned()
        .collect()
}
