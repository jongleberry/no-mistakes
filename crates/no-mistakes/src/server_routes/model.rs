pub use crate::codebase::ts_source::facts::react_analysis::server::{
    FileFacts, ImportBinding, RouteSite,
};
use crate::edge_index::PreparedRelationshipIndex;
use crate::server_routes::types::{EdgeKind, RelationshipNode};
use serde::Serialize;
use std::collections::HashSet;

#[doc(hidden)]
#[derive(Debug, Clone)]
pub struct PreparedProjectReport {
    pub report: ProjectReport,
    pub(crate) relationships: PreparedRelationshipIndex<RelationshipNode, EdgeKind>,
}

impl PreparedProjectReport {
    pub fn report(&self) -> &ProjectReport {
        &self.report
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProjectReport {
    pub summary: crate::server_routes::types::Summary,
    pub routes: Vec<crate::server_routes::types::ServerRoute>,
    pub edges: Vec<crate::server_routes::types::Edge>,
    pub diagnostics: Vec<crate::server_routes::types::Diagnostic>,
}

impl ProjectReport {
    pub fn resolve_roots(
        &self,
        root: &std::path::Path,
        arguments: &[String],
    ) -> anyhow::Result<Vec<String>> {
        if arguments.is_empty() {
            return Ok(Vec::new());
        }
        let known: HashSet<_> = self
            .routes
            .iter()
            .flat_map(|route| [route.route.as_str(), route.file.as_str()])
            .collect();
        crate::cli::checked_spellings(root, arguments, crate::cli::RootKind::Server, |name| {
            known.contains(name)
        })
    }

    /// The routes whose file or route is one of `names`; every route without names.
    pub fn routes_named(&self, names: &[String]) -> Vec<&crate::server_routes::types::ServerRoute> {
        let names: HashSet<_> = names.iter().map(String::as_str).collect();
        self.routes
            .iter()
            .filter(|route| {
                names.is_empty()
                    || names.contains(route.file.as_str())
                    || names.contains(route.route.as_str())
            })
            .collect()
    }
}

/// A file filter selects registrations. Ancestor mounts can still supply
/// prefixes even when the ancestor's own routes are outside the selection.
pub(super) fn mount_evidence(routes: &FileFacts) -> FileFacts {
    FileFacts {
        evidence_only: true,
        commonjs_middleware: routes.commonjs_middleware,
        commonjs_forwards: routes.commonjs_forwards.clone(),
        express_factories: routes.express_factories.clone(),
        express_path_names: routes
            .express_paths
            .iter()
            .map(|(name, _)| name.clone())
            .collect(),
        express_mounts: routes.express_mounts.clone(),
        dynamic_mount_lines: routes.dynamic_mount_lines.clone(),
        commonjs_mounts: routes.commonjs_mounts.clone(),
        commonjs_export: super::mounts::child::commonjs_export(routes),
        route_bindings: routes.route_bindings.clone(),
        route_mounts: routes.route_mounts.clone(),
        hono_exports: routes.hono_exports.clone(),
        reexports: routes.reexports.clone(),
        imports: routes.imports.clone(),
        exports: routes.exports.clone(),
        bindings: routes.bindings.clone(),
        mounts: routes.mounts.clone(),
        hono_mount_lines: routes.hono_mount_lines.clone(),
        ..FileFacts::default()
    }
}
