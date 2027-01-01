use super::call_sites::CallSiteFact;
use super::TsFactPlan;
use crate::codebase::ts_http_calls::HttpCall;
use crate::codebase::ts_process_spawn::{LaunchGap, PendingShell, SpawnEdge};
use crate::codebase::ts_routes::defs_backend::extract_backend_routes_with_semantic;
use crate::codebase::ts_routes::refs::{
    extract_route_ref_facts_from_program_with_env, PlaywrightRouteFacts, RouteHelper,
    RouteHelperImport, RouteHelperRef, RouteRef,
};
use crate::queue_analysis_hooks::{self, QueueFileFacts};
use no_mistakes_ts_analysis::fetch_method::FetchMethodEnv;
use oxc_ast::ast::Program;
use std::path::Path;
use std::sync::Arc;
#[path = "domain_types.rs"]
mod domain_types;
#[path = "domain_walk.rs"]
mod domain_walk;
#[path = "effect_calls.rs"]
mod effect_calls;
#[cfg(all(test, any(nm_shard_all, nm_shard_1)))]
#[path = "effect_calls_tests.rs"]
mod effect_calls_tests;
pub use domain_types::{
    BackendRouteFact, CallOwnerFact, EffectCallFact, RscEnvironmentFact, TsFactContext,
};
pub(crate) use effect_calls::collect_effect_calls;
#[path = "project_http_calls.rs"]
mod project_http_calls;
pub(crate) use project_http_calls::ProjectHttpCall;
#[derive(Default)]
pub(crate) struct DomainFacts {
    pub route_refs: Vec<RouteRef>,
    pub playwright_routes: PlaywrightRouteFacts,
    pub route_helpers: Vec<RouteHelper>,
    pub route_helper_imports: Vec<RouteHelperImport>,
    pub route_helper_refs: Vec<RouteHelperRef>,
    pub backend_routes: Vec<BackendRouteFact>,
    pub queue: QueueFileFacts,
    pub http_calls: Vec<HttpCall>,
    pub project_http_calls: Vec<ProjectHttpCall>,
    pub(crate) pending_shells: Vec<PendingShell>,
    pub process_spawns: Vec<SpawnEdge>,
    pub process_spawn_gaps: Vec<LaunchGap>,
    pub server_routes: Option<super::react_analysis::server::FileFacts>,
    pub rsc_environment: Option<RscEnvironmentFact>,
    pub trpc_procedures: crate::codebase::ts_trpc::router::RouterModule,
    pub trpc_calls: Vec<crate::codebase::ts_trpc::TrpcCallFact>,
    pub call_sites: Vec<CallSiteFact>,
    pub(crate) constructors: Vec<CallSiteFact>,
    pub call_owners: Vec<CallOwnerFact>,
}

pub(crate) fn collect_domain_facts(
    program: &Program<'_>,
    path: &Path,
    source: &str,
    plan: TsFactPlan,
    context: &TsFactContext,
    (record_waits, semantic): (bool, Option<&oxc_semantic::Semantic<'_>>),
) -> DomainFacts {
    let scoping = semantic.map(|built| built.scoping());
    let route_file = no_mistakes_invocation::RepoPath::relative_os_display(&context.root, path);
    let fetch_env = if plan.route_refs || plan.http_calls {
        FetchMethodEnv::from_program_with_semantic(program, source, semantic)
    } else {
        FetchMethodEnv::empty()
    };
    let route_ref_facts = if plan.route_refs {
        extract_route_ref_facts_from_program_with_env(program, source, &route_file, &fetch_env)
    } else {
        Default::default()
    };
    let mut backend_routes = Vec::new();
    if plan.backend_routes {
        for extractor in &context.backend_route_extractors {
            if !context.matches_glob(path, &extractor.glob) {
                continue;
            }
            for (route, line) in extract_backend_routes_with_semantic(
                program,
                source,
                &extractor.register_object,
                semantic,
            ) {
                backend_routes.push(BackendRouteFact {
                    register_object: extractor.register_object.clone(),
                    route,
                    line,
                });
            }
        }
    }
    let queue = if plan.queue_usage || plan.queue_factory || plan.queue_project {
        let collect = queue_analysis_hooks::hooks().collect;
        collect(
            program,
            path,
            source,
            plan,
            context,
            (record_waits, scoping),
        )
    } else {
        QueueFileFacts::default()
    };
    let http_prefixes: Vec<&str> = context.http_prefixes.iter().map(String::as_str).collect();
    let fused = domain_walk::collect_fused_domain_calls(
        program,
        source,
        plan,
        &http_prefixes,
        scoping,
        &fetch_env,
    );
    let spawns = if plan.process_spawns {
        context.launch_facts(program, source, path)
    } else {
        Default::default()
    };
    let server_routes = (plan.server_routes && context.matches_server_route(path))
        .then(|| (super::react_analysis::hooks().extract_server_routes)(path, source, program));
    let rsc_environment = plan
        .rsc_environment
        .then(|| classify_rsc_environment(program));
    let trpc_procedures = if plan.trpc_router && context.trpc_router_glob.is_some() {
        crate::codebase::ts_trpc::router::extract_scoped_module(program, scoping)
    } else {
        Default::default()
    };
    DomainFacts {
        route_refs: route_ref_facts.route_refs,
        playwright_routes: route_ref_facts.playwright,
        route_helpers: route_ref_facts.route_helpers,
        route_helper_imports: route_ref_facts.route_helper_imports,
        route_helper_refs: route_ref_facts.route_helper_refs,
        backend_routes,
        queue,
        http_calls: fused.http_calls,
        project_http_calls: project_http_calls::collect(
            program,
            source,
            &route_file,
            context,
            scoping,
            plan.project_http_calls,
        ),
        process_spawns: spawns.edges,
        pending_shells: spawns.pending,
        process_spawn_gaps: spawns.gaps,
        server_routes,
        rsc_environment,
        trpc_procedures,
        trpc_calls: fused.trpc_calls,
        call_sites: fused.call_sites,
        constructors: fused.constructors,
        call_owners: fused.call_owners,
    }
}

pub(crate) fn collect_playwright_navigation(
    plan: TsFactPlan,
    program: &Program<'_>,
    source: &str,
) -> Option<Arc<no_mistakes_playwright::navigation::FileNavigation>> {
    if !plan.playwright_navigation {
        return None;
    }
    no_mistakes_ts_facts::hooks::record_work("playwright.navigation_files", 1);
    let navigation = no_mistakes_playwright::navigation::collect(program, source);
    Some(Arc::new(navigation))
}

fn classify_rsc_environment(program: &Program<'_>) -> RscEnvironmentFact {
    let has_use_server = program
        .directives
        .iter()
        .any(|directive| directive.directive == "use server");
    let has_use_client = program
        .directives
        .iter()
        .any(|directive| directive.directive == "use client");
    match (has_use_server, has_use_client) {
        (true, _) => RscEnvironmentFact::Server,
        (_, true) => RscEnvironmentFact::Client,
        _ => RscEnvironmentFact::Unknown,
    }
}

pub(crate) fn next_mappings(
    path: &std::path::Path,
    program: &oxc_ast::ast::Program<'_>,
    requested: bool,
    failed: bool,
) -> Option<Box<no_mistakes_playwright::nextjs_redirect_destinations::mappings::Mappings>> {
    use no_mistakes_playwright::nextjs_redirect_destinations::mappings;
    let name = path.file_name()?.to_str()?;
    (requested && crate::codebase::config::NEXT_CONFIG_NAMES.contains(&name))
        .then(|| Box::new(mappings::collect(path, (!failed).then_some(program))))
}
