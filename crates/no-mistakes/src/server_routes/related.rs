use crate::cli::related_edge_view;
use crate::cli::traversal::{IndexedTraversableEdge, TraversableEdge};
use crate::server_routes::graph::RelatedDirection;
use crate::server_routes::model::{PreparedProjectReport, ProjectReport};
use crate::server_routes::types::{Edge, EdgeKind};

impl From<RelatedDirection> for crate::edge_index::EdgeDirection {
    fn from(direction: RelatedDirection) -> Self {
        match direction {
            RelatedDirection::Deps => Self::Dependencies,
            RelatedDirection::Dependents => Self::Dependents,
            RelatedDirection::Both => Self::Both,
        }
    }
}

impl From<(String, String, crate::server_routes::types::EdgeKind)> for Edge {
    fn from((from, to, kind): (String, String, crate::server_routes::types::EdgeKind)) -> Self {
        Self {
            from,
            to,
            kind,
            calls: Vec::new(),
            uncertain: false,
        }
    }
}

pub fn related(report: &ProjectReport, roots: &[String], direction: RelatedDirection) -> Vec<Edge> {
    related_edge_view(&report.edges, roots, direction.into())
}

impl PreparedProjectReport {
    fn project(&self, from: &str, to: &str, kind: EdgeKind) -> Edge {
        let mut edge: Edge = crate::cli::project_relationship_edge(from, to, &kind);
        if kind == EdgeKind::ClientCall {
            let (file, route) = if from.starts_with('/') {
                (to, from)
            } else {
                (from, to)
            };
            let edges = &self.report.edges;
            if let Ok(i) = edges.binary_search_by(|e| {
                (e.from.as_str(), e.to.as_str(), e.kind).cmp(&(file, route, kind))
            }) {
                edge.calls.clone_from(&edges[i].calls);
                edge.uncertain = edges[i].uncertain;
            }
        }
        edge
    }

    pub fn resolve_roots(
        &self,
        root: &std::path::Path,
        arguments: &[String],
    ) -> anyhow::Result<Vec<String>> {
        crate::cli::checked_spellings(root, arguments, crate::cli::RootKind::Server, |name| {
            self.relationships.has_node(name)
        })
    }

    pub fn edge_view(&self, roots: &[String], depth: Option<usize>) -> Vec<Edge> {
        crate::cli::prepared_edge_view(&self.relationships, roots, depth, |from, to, kind| {
            self.project(from, to, *kind)
        })
    }

    pub fn related(&self, roots: &[String], direction: RelatedDirection) -> Vec<Edge> {
        crate::cli::prepared_related_view(
            &self.relationships,
            roots,
            direction.into(),
            |from, to, kind| self.project(from, to, *kind),
        )
    }
}

impl TraversableEdge for Edge {
    type Kind = EdgeKind;

    fn source(&self) -> &str {
        &self.from
    }

    fn target(&self) -> &str {
        &self.to
    }

    fn kind(&self) -> Self::Kind {
        self.kind
    }
}

impl IndexedTraversableEdge for Edge {
    fn reversed(&self) -> Self {
        Self {
            from: self.to.clone(),
            to: self.from.clone(),
            kind: self.kind,
            calls: self.calls.clone(),
            uncertain: self.uncertain,
        }
    }
}
