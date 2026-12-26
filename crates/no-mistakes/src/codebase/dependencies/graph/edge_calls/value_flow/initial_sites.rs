use crate::codebase::dependencies::graph::ResolvedCallNodes;

// Refinement mutates resolution only. Keep paths, callers and callee spelling
// on the physical occurrence, and allocate extra state only when present.
struct InitialResolution {
    target: ResolvedCallTarget,
    details: Option<Box<ResolutionDetails>>,
}

#[derive(Default)]
struct ResolutionDetails {
    target_node: Option<NodeId>,
    alternatives: Vec<ResolvedCallSite>,
    typed_from: Vec<(String, String)>,
    returned_from: Vec<(String, String)>,
    returned_member_from: Vec<(String, String, String)>,
}

impl InitialResolution {
    fn capture(site: &ResolvedCallSite) -> Self {
        let has_details = site.target_node.is_some()
            || !site.alternatives.is_empty()
            || !site.typed_from.is_empty()
            || !site.returned_from.is_empty()
            || !site.returned_member_from.is_empty();
        Self {
            target: site.target.clone(),
            details: has_details.then(|| {
                Box::new(ResolutionDetails {
                    target_node: site.target_node.clone(),
                    alternatives: site.alternatives.clone(),
                    typed_from: site.typed_from.clone(),
                    returned_from: site.returned_from.clone(),
                    returned_member_from: site.returned_member_from.clone(),
                })
            }),
        }
    }

    fn target_nodes(&self) -> ResolvedCallNodes<'_> {
        let node = self.details.as_ref().and_then(|d| d.target_node.as_ref());
        ResolvedCallNodes::new(&self.target, node)
    }
}

fn initial_sites(
    sites: &[ResolvedCallSite],
    admitted: impl Iterator<Item = usize>,
) -> (Vec<usize>, Vec<InitialResolution>) {
    let admitted: Vec<_> = admitted.collect();
    let originals = admitted
        .iter()
        .map(|index| {
            #[cfg(all(test, feature = "test-instrumentation"))]
            initial_sites_tests::record_clone();
            InitialResolution::capture(&sites[*index])
        })
        .collect();
    (admitted, originals)
}
