use crate::cli::related_edge_view;
use crate::edge_index::{CanonicalEdge, PreparedRelationshipIndex};
use crate::queue::extract::FileFacts;
use crate::queue::graph::RelatedDirection;
use crate::queue::graph_build::{build_report_and_relationships, public_node};
use crate::queue::graph_model::{InternalProducer, InternalWorker, ProjectReport};
use crate::queue::test_scope::ConfiguredTestScope;
use crate::queue::types::{Edge, EdgeKind, RelationshipNode};
use std::collections::HashMap;
use std::path::{Path, PathBuf};

/// A queue report coupled to its request-scoped typed relationship index.
///
/// This is hidden from the stable serialized API. CLI and N-API projections
/// use it so traversal never recovers node types from `queueFile#job` strings.
#[doc(hidden)]
#[derive(Debug, Clone)]
pub struct PreparedProjectReport {
    pub(crate) report: ProjectReport,
    pub(crate) relationships: PreparedRelationshipIndex<RelationshipNode, EdgeKind>,
    pub(super) topic_clusters: crate::fx::FxHashSet<String>,
}

impl PreparedProjectReport {
    pub fn report(&self) -> &ProjectReport {
        &self.report
    }

    /// One line per queue glob that selects no file. The edge rows have no
    /// field for it.
    pub fn unmatched_glob_warnings(&self) -> impl Iterator<Item = String> + '_ {
        self.report
            .check
            .iter()
            .filter(|finding| finding.kind == "empty-glob")
            .map(|finding| {
                format!(
                    "warning: {}:{}: {}. {}",
                    finding.file,
                    finding.line,
                    finding.message,
                    crate::queue::globs::UNMATCHED_GLOB_EFFECT
                )
            })
    }
}

pub(super) fn build_report(
    root: &Path,
    producers: Vec<InternalProducer>,
    workers: Vec<InternalWorker>,
    facts: &HashMap<PathBuf, FileFacts>,
    test_scope: &ConfiguredTestScope,
) -> ProjectReport {
    let mut report = build_report_and_relationships(
        root,
        producers,
        workers,
        facts,
        test_scope,
        &test_scope.gaps.possible,
    )
    .0;
    test_scope.gaps.apply(&mut report);
    report
}

pub(super) fn build_prepared_report(
    root: &Path,
    producers: Vec<InternalProducer>,
    workers: Vec<InternalWorker>,
    facts: &HashMap<PathBuf, FileFacts>,
    test_scope: &ConfiguredTestScope,
) -> PreparedProjectReport {
    let (mut report, relationships) = build_report_and_relationships(
        root,
        producers,
        workers,
        facts,
        test_scope,
        &test_scope.gaps.possible,
    );
    test_scope.gaps.apply(&mut report);
    let relationships = PreparedRelationshipIndex::from_edges(
        relationships
            .into_iter()
            .map(|edge| CanonicalEdge::new(edge.from, edge.to, edge.kind)),
        |node| public_node(root, node),
    );
    PreparedProjectReport {
        report,
        relationships,
        topic_clusters: Default::default(),
    }
}

impl From<RelatedDirection> for crate::edge_index::EdgeDirection {
    fn from(direction: RelatedDirection) -> Self {
        match direction {
            RelatedDirection::Deps => Self::Dependencies,
            RelatedDirection::Dependents => Self::Dependents,
            RelatedDirection::Both => Self::Both,
        }
    }
}

fn queue_relationship_edge(from: &str, to: &str, kind: &EdgeKind) -> Edge {
    Edge {
        from: from.to_owned(),
        to: to.to_owned(),
        kind: *kind,
    }
}

pub fn related(report: &ProjectReport, roots: &[String], direction: RelatedDirection) -> Vec<Edge> {
    related_edge_view(&report.edges, roots, direction.into())
}

impl PreparedProjectReport {
    // A topic with only one endpoint, or with sites excluded by a filter,
    // has no edge. Its cluster still identifies a topic selector.
    pub(super) fn with_topic_clusters(
        mut self,
        config: &crate::config::v2::NoMistakesConfig,
    ) -> Self {
        self.topic_clusters.extend(
            config
                .projects
                .values()
                .filter_map(|project| project.queues.cluster.clone()),
        );
        self
    }

    pub fn resolve_roots(&self, root: &Path, arguments: &[String]) -> anyhow::Result<Vec<String>> {
        crate::cli::checked_spellings(root, arguments, crate::cli::RootKind::Queue, |name| {
            self.relationships.has_node(name)
                || name.split_once('#').is_some_and(|(cluster, topic)| {
                    !topic.is_empty()
                        && (cluster == super::lang::DEFAULT_CLUSTER
                            || self.topic_clusters.contains(cluster))
                })
        })
    }

    pub fn edge_view(&self, roots: &[String], depth: Option<usize>) -> Vec<Edge> {
        crate::cli::prepared_edge_view(&self.relationships, roots, depth, queue_relationship_edge)
    }

    pub fn related(&self, roots: &[String], direction: RelatedDirection) -> Vec<Edge> {
        crate::cli::prepared_related_view(
            &self.relationships,
            roots,
            direction.into(),
            queue_relationship_edge,
        )
    }
}
