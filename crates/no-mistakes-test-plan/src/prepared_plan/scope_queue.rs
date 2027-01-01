use super::scope::SeedScopeRequest;
use no_mistakes_core::codebase::dependencies::extract::is_indexable;
use no_mistakes_core::codebase::ts_source::FileId;
use no_mistakes_core::fx::FxHashSet;
use no_mistakes_core::queue::extract_prefilter::{
    may_call_sender, may_define_sender, source_may_have_queue_facts,
};
use no_mistakes_core::tests::TestFramework;
use std::path::PathBuf;

#[derive(Default)]
pub(super) struct SenderInputs {
    bodies: Vec<PathBuf>,
    callers: Vec<FileId>,
    // Changed or virtual files can lie outside the frozen inventory.
    extra: Vec<PathBuf>,
}

pub(super) fn seed_explicit_queue_route_inputs(
    explicit_inputs: &mut Vec<PathBuf>,
    request: &SeedScopeRequest<'_>,
    server_route_projects: &super::scope_server_routes::ServerRouteProjects,
    backend_route_seed_globset: Option<&globset::GlobSet>,
) -> SenderInputs {
    let mut senders = SenderInputs::default();
    if !matches!(request.args.framework, Some(TestFramework::Playwright))
        || server_route_projects.is_empty()
        || !request.prepared_graph_config.plans_project_queues()
    {
        return senders;
    }
    let roles = request.config.queue_factory_roles();
    let factory_names = request.config.queues.factories.queue_names();
    let candidates = request
        .collected
        .authoritative_files
        .iter()
        .chain(request.discovery_files.iter());
    let mut seen: FxHashSet<_> = explicit_inputs.iter().collect();
    let mut direct = Vec::new();
    for path in candidates {
        if !is_indexable(path) {
            continue;
        }
        // A caller inside a route-scoped project may import its factory
        // from another project, or from a route that is already a seed.
        let Some(source) =
            no_mistakes_rule_kernel::source_access::reread_source(request.sources, path)
        else {
            continue;
        };
        if may_define_sender(&source) {
            senders.bodies.push(path.clone());
        }
        if !seen.insert(path)
            || !server_route_projects.contains_project_path(request.root, path)
            || server_route_projects.matches_seed_path(
                request.root,
                path,
                backend_route_seed_globset,
            )
        {
            continue;
        }
        if source_may_have_queue_facts(&source, &factory_names, &roles) {
            direct.push(path);
        } else if may_call_sender(&source) {
            if let Some(id) = request.sources.inventory().id_for_normalized_path(path) {
                senders.callers.push(id);
            } else {
                senders.extra.push(path.clone());
            }
        }
    }
    explicit_inputs.extend(direct.into_iter().cloned());
    no_mistakes_core::codebase::ts_source::sort_os_str_paths(explicit_inputs);
    explicit_inputs.dedup();
    if senders.callers.is_empty() && senders.extra.is_empty() {
        return SenderInputs::default();
    }
    senders.bodies.sort_unstable();
    senders.bodies.dedup();
    senders
}

impl SenderInputs {
    // Probe only files where the extractor could index a definition. Use
    // the ordinary first wave so callers and bodies are each parsed once.
    pub(super) fn missing(&self, known: impl Fn(&PathBuf) -> bool) -> Vec<PathBuf> {
        self.bodies.iter().filter(|p| !known(p)).cloned().collect()
    }

    pub(super) fn admit(
        &self,
        request: &super::PreparedTestPlanRequest,
        files: &mut super::closure_edges::ClosureFiles,
        frontier: &mut Vec<PathBuf>,
        defines: impl Fn(&PathBuf) -> bool,
    ) {
        if !self.bodies.iter().any(defines)
            && !request
                .prepared_graph_config
                .diff_defines_queue_sender_factory()
        {
            return;
        }
        let inventory = request.sources.inventory();
        let callers = self
            .callers
            .iter()
            .map(|&id| inventory.path(id).expect("request file"));
        for path in callers.chain(self.extra.iter().map(PathBuf::as_path)) {
            if files.included.insert(path.to_owned()) {
                files.paths.push(path.to_owned());
                files.sender_inputs += 1;
                frontier.push(path.to_owned());
            }
        }
    }
}
