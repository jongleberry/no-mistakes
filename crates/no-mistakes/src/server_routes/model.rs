pub use crate::codebase::ts_source::facts::react_analysis::server::{
    FileFacts, ImportBinding, RouteSite,
};
use crate::edge_index::PreparedRelationshipIndex;
use crate::server_routes::types::{EdgeKind, RelationshipNode};
use serde::Serialize;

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
        crate::cli::checked_spellings(root, arguments, crate::cli::RootKind::Server, |name| {
            self.routes
                .iter()
                .any(|route| route.route == name || route.file == name)
        })
    }

    /// The routes whose file or route is one of `names`; every route without names.
    pub fn routes_named(&self, names: &[String]) -> Vec<&crate::server_routes::types::ServerRoute> {
        self.routes
            .iter()
            .filter(|route| {
                names.is_empty() || names.contains(&route.file) || names.contains(&route.route)
            })
            .collect()
    }
}
