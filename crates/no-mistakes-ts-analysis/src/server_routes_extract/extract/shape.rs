use super::ServerRouteVisitor;
use crate::server_routes_extract::model::Framework;
use oxc_ast::ast::Program;
use oxc_ast_visit::Visit;
use std::path::Path;

pub fn has_server_route_shape_from_program(
    path: &Path,
    source: &str,
    program: &Program<'_>,
) -> bool {
    let mut visitor = ServerRouteVisitor::new(path, source, program);
    visitor.hono.collect_factories(program);
    visitor.visit_program(program);
    visitor.collect_tanstack_start_routes(program);
    let facts = visitor.facts;
    let has_known_route = facts.routes.iter().any(|route| {
        facts
            .bindings
            .get(&route.binding)
            .is_some_and(|binding| binding.framework != Framework::Heuristic)
    });
    let has_known_mount = facts.mounts.iter().any(|mount| {
        let parent_known = facts
            .bindings
            .get(&mount.parent)
            .is_some_and(|binding| binding.framework != Framework::Heuristic);
        let child_known = facts
            .bindings
            .get(&mount.child)
            .is_some_and(|binding| binding.framework != Framework::Heuristic);
        parent_known && child_known
    });
    // A deferred Hono call is evidence of a route module. Only graph
    // projection has the export facts needed to decide its concrete path.
    !facts.express_paths.is_empty()
        || has_known_route
        || has_known_mount
        || !facts.hono_imports.is_empty()
}
