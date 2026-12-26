use super::{
    impact_reason_label, path_confidence, via_details_from_edges, BTreeMap, ImpactReason,
    SelectedTest,
};

pub(super) fn insert_lockfile_candidate(
    candidates: &mut BTreeMap<String, SelectedTest>,
    test_file: String,
    lockfile_rel: &str,
    path: Vec<String>,
    edges: Vec<no_mistakes::codebase::dependencies::graph::EdgeKind>,
) {
    let confidence = path_confidence(&edges);
    let reason = ImpactReason {
        changed_file: lockfile_rel.to_string(),
        path,
        via: edges
            .iter()
            .map(|kind| impact_reason_label(*kind).to_string())
            .collect(),
        via_details: via_details_from_edges(&edges),
    };
    let entry = candidates
        .entry(test_file.clone())
        .or_insert_with(|| SelectedTest {
            kind: None,
            native_scope: Default::default(),
            test_file,
            confidence,
            targets: Vec::new(),
            reasons: Vec::new(),
        });
    entry.targets.clear();
    if confidence > entry.confidence {
        entry.confidence = confidence;
    }
    if !entry.reasons.contains(&reason) {
        entry.reasons.push(reason);
    }
}
