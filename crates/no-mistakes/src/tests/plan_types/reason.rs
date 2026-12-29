use super::{ImpactEdgeDetail, PathNode};
use no_mistakes::codebase::dependencies::graph::{EdgeKind, NodeId};
use serde::{Deserialize, Serialize};
use std::sync::Arc;

/// A trigger and its evidence. Multiple triggers can share the same walk.
/// Flattening keeps the original field order and optional metadata on the wire.
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq, Eq, Hash)]
pub struct ImpactReason {
    pub changed_file: String,
    #[serde(flatten)]
    chain: Arc<ReasonPath>,
}

#[derive(Serialize, Deserialize, Debug, Clone, PartialEq, Eq, Hash)]
pub struct ReasonPath {
    pub path: Vec<PathNode>,
    #[serde(flatten)]
    edges: Arc<ReasonEdges>,
}

impl std::ops::Deref for ReasonPath {
    type Target = ReasonEdges;

    fn deref(&self) -> &Self::Target {
        &self.edges
    }
}

#[derive(Serialize, Deserialize, Debug, Clone, PartialEq, Eq, Hash)]
pub struct ReasonEdges {
    pub via: Vec<String>,
    #[serde(default, skip_serializing_if = "all_via_details_none")]
    pub via_details: Vec<Option<ImpactEdgeDetail>>,
}

fn all_via_details_none(details: &[Option<ImpactEdgeDetail>]) -> bool {
    details.iter().all(Option::is_none)
}

impl std::ops::Deref for ImpactReason {
    type Target = ReasonPath;

    fn deref(&self) -> &Self::Target {
        &self.chain
    }
}

impl ImpactReason {
    pub fn new(
        changed_file: String,
        path: Vec<String>,
        via: Vec<String>,
        via_details: Vec<Option<ImpactEdgeDetail>>,
    ) -> Self {
        Self {
            changed_file,
            chain: Arc::new(ReasonPath {
                path: path.into_iter().map(PathNode::from).collect(),
                edges: Arc::new(ReasonEdges { via, via_details }),
            }),
        }
    }

    pub(in crate::tests) fn append_hop(&mut self, file: String, via: String) {
        let chain = Arc::make_mut(&mut self.chain);
        chain.path.push(file.into());
        let edges = Arc::make_mut(&mut chain.edges);
        edges.via.push(via);
        edges.via_details.resize(edges.via.len(), None);
    }
}

/// Package walks derive labels and metadata entirely from ordered edge kinds.
/// Resource paths with per-file provenance use the ordinary constructor.
#[derive(Default)]
pub(in crate::tests) struct PackageReasons {
    budget: Option<(usize, crate::fx::FxHashSet<String>)>,
    names: std::collections::HashMap<NodeId, PathNode>,
    edges: std::collections::HashMap<Vec<EdgeKind>, Arc<ReasonEdges>>,
}

impl PackageReasons {
    pub(in crate::tests) fn with_limit(limit: usize) -> Self {
        Self {
            budget: (limit != usize::MAX).then(|| (limit, Default::default())),
            ..Default::default()
        }
    }

    // The same reader can occur in several package walks and lockfiles.
    pub(in crate::tests) fn count_only(&mut self, file: &str) -> bool {
        let Some((limit, seen)) = &mut self.budget else {
            return false;
        };
        if seen.len() <= *limit && !seen.contains(file) {
            seen.insert(file.to_owned());
        }
        seen.len() > *limit
    }

    pub(in crate::tests) fn name(&mut self, node: &NodeId, root: &std::path::Path) -> PathNode {
        self.names
            .entry(node.clone())
            .or_insert_with(|| crate::tests::plan::slash_node_name(node, root).into())
            .clone()
    }

    pub(in crate::tests) fn reason(
        &mut self,
        file: &str,
        path: Vec<PathNode>,
        edges: Vec<EdgeKind>,
    ) -> ImpactReason {
        let shared = self.edges.entry(edges).or_insert_with_key(|kinds| {
            Arc::new(ReasonEdges {
                via: kinds
                    .iter()
                    .map(|kind| crate::tests::plan::impact_reason_label(*kind).to_string())
                    .collect(),
                via_details: crate::tests::via_details_from_edges(kinds),
            })
        });
        ImpactReason {
            changed_file: file.to_owned(),
            chain: Arc::new(ReasonPath {
                path,
                edges: Arc::clone(shared),
            }),
        }
    }
}

impl super::SelectedTest {
    pub(in crate::tests) fn without_reasons(test_file: String) -> Self {
        Self {
            test_file,
            confidence: super::Confidence::High,
            kind: None,
            native_scope: Default::default(),
            targets: Vec::new(),
            reasons: Vec::new(),
        }
    }

    pub(in crate::tests) fn retarget(&mut self, file: &str) {
        for reason in &mut self.reasons {
            if reason.changed_file != file {
                file.clone_into(&mut reason.changed_file);
            }
        }
    }

    pub(in crate::tests) fn append_evidence(&mut self, seed: &mut Self) {
        self.confidence = self.confidence.max(seed.confidence);
        self.reasons.append(&mut seed.reasons);
        self.targets.append(&mut seed.targets);
        self.targets.sort();
        self.targets.dedup();
    }

    pub(in crate::tests) fn unique_reasons(mut self) -> Self {
        self.dedup_reasons_from(0);
        self
    }

    /// Preserve the first occurrence, including the order of ties within a
    /// changed file. Borrow the evidence so the set never clones path strings.
    pub(in crate::tests) fn dedup_reasons_from(&mut self, start: usize) {
        if self.reasons.len() < 2 || start == self.reasons.len() {
            return;
        }
        let mut seen = std::collections::HashSet::with_capacity(self.reasons.len());
        let keep = self
            .reasons
            .iter()
            .enumerate()
            .map(|(i, reason)| seen.insert(reason) || i < start)
            .collect::<Vec<_>>();
        let mut flags = keep.into_iter();
        self.reasons
            .retain(|_| flags.next().expect("one flag per reason"));
    }
}

impl super::TestPlan {
    pub(in crate::tests) fn attribute_cargo_fallback(&mut self) {
        let [changed] = self.changed_files.as_slice() else {
            return;
        };
        for test in &mut self.selected_tests {
            for reason in &mut test.reasons {
                if reason.via == ["cargo package fallback"] {
                    reason.changed_file.clone_from(changed);
                    Arc::make_mut(&mut reason.chain).path[0] = changed.clone().into();
                }
            }
        }
    }
}
