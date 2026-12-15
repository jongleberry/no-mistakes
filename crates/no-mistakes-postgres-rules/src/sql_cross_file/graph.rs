mod resolve;
mod route_index;
mod route_targets;
mod routes;
pub use resolve::{
    possible_exports, unique_export, unique_namespace_member, unique_type_export, UniqueExport,
};
pub use route_index::RegistryRoutes;
pub use routes::registry_route;

#[cfg(test)]
#[path = "graph/resolve_fixture_tests.rs"]
mod resolve_fixture_tests;
#[cfg(test)]
mod tests;

#[cfg(test)]
#[path = "graph/coverage_harness.rs"]
mod coverage_harness;
#[cfg(test)]
#[path = "graph/coverage_resolve_tests.rs"]
mod coverage_resolve_tests;
#[cfg(test)]
#[path = "graph/coverage_routes_tests.rs"]
mod coverage_routes_tests;
#[cfg(test)]
#[path = "graph/coverage_targets_tests.rs"]
mod coverage_targets_tests;
#[cfg(test)]
#[path = "graph/routes_fixture_tests.rs"]
mod routes_fixture_tests;
