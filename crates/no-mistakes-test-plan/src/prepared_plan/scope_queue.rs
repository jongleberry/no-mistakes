use super::scope::SeedScopeRequest;
use no_mistakes_core::codebase::dependencies::extract::is_indexable;
use no_mistakes_core::fx::PathSet;
use no_mistakes_core::tests::TestFramework;
use std::path::PathBuf;

pub(super) fn seed_explicit_queue_route_inputs(
    explicit_inputs: &mut Vec<PathBuf>,
    request: &SeedScopeRequest<'_>,
    server_route_projects: &super::scope_server_routes::ServerRouteProjects,
    backend_route_seed_globset: Option<&globset::GlobSet>,
) {
    if !matches!(request.args.framework, Some(TestFramework::Playwright))
        || !request.prepared_graph_config.plans_project_queues()
    {
        return;
    }
    let roles = request.config.queue_factory_roles();
    let factory_names = request.config.queues.factories.queue_names();
    let candidates = request
        .collected
        .authoritative_files
        .iter()
        .chain(request.discovery_files.iter());
    let mut seen: PathSet = explicit_inputs.iter().cloned().collect();
    for path in candidates {
        if !seen.insert(path.clone())
            || !is_indexable(path)
            || !server_route_projects.contains_project_path(request.root, path)
            || server_route_projects.matches_seed_path(
                request.root,
                path,
                backend_route_seed_globset,
            )
        {
            continue;
        }
        let queue_facts =
            no_mistakes_rule_kernel::source_access::reread_source(request.sources, path)
                .is_some_and(|source| {
                    no_mistakes_core::queue::extract_prefilter::source_may_have_queue_facts(
                        &source,
                        &factory_names,
                        &roles,
                    )
                });
        if queue_facts {
            explicit_inputs.push(path.clone());
        }
    }
    no_mistakes_core::codebase::ts_source::sort_os_str_paths(explicit_inputs);
    explicit_inputs.dedup();
}
