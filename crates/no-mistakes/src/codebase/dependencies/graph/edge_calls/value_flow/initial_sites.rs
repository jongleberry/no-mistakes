use crate::codebase::dependencies::graph::{CallSiteExtras, ResolvedCallNodes};

// Refinement mutates resolution only. Keep paths, callers and callee spelling
// on the physical occurrence, and allocate extra state only when present.
struct InitialResolution {
    target: ResolvedCallTarget,
    target_node: Option<Box<NodeId>>,
    extras: Option<Box<CallSiteExtras>>,
}

impl InitialResolution {
    fn capture(site: &ResolvedCallSite) -> Self {
        Self {
            target: site.target.clone(),
            target_node: site.target_node.clone(),
            extras: site.extras.clone(),
        }
    }

    fn target_nodes(&self) -> ResolvedCallNodes<'_> {
        ResolvedCallNodes::new(&self.target, self.target_node.as_deref())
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
