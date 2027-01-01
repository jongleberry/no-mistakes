use super::super::super::{domain, TsFileFacts};

pub(super) fn apply(facts: &mut TsFileFacts, domain: domain::DomainFacts) {
    facts.call_sites = domain.call_sites;
    facts.constructors = domain.constructors;
    facts.call_owners = domain.call_owners;
    facts.route_refs = domain.route_refs;
    facts.playwright_routes = domain.playwright_routes;
    facts.route_helpers = domain.route_helpers;
    facts.route_helper_imports = domain.route_helper_imports;
    facts.route_helper_refs = domain.route_helper_refs;
    facts.backend_routes = domain.backend_routes;
    facts.next_route_methods = domain
        .next_route_methods
        .filter(|_| facts.parse_error.is_none());
    facts.queue_usage = domain.queue.usage;
    facts.queue_definitions = domain.queue.definitions;
    facts.queue_project = domain.queue.project;
    facts.http_calls = domain.http_calls;
    facts.project_http_calls = domain.project_http_calls;
    facts.process_spawns = domain.process_spawns;
    facts.pending_shells = domain.pending_shells;
    facts.process_spawn_gaps = domain.process_spawn_gaps;
    facts.server_routes = domain.server_routes.map(Box::new);
    facts.rsc_environment = domain.rsc_environment;
    facts.trpc_procedures = domain.trpc_procedures;
    facts.trpc_calls = domain.trpc_calls;
}
