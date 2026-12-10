impl DepGraph {
    pub(crate) fn assertion_call_sites(&self) -> &[ResolvedCallSite] {
        &self.assertion_call_sites.sites
    }
}

#[derive(Default)]
struct AssertionCallSites {
    sites: Vec<ResolvedCallSite>,
    forwarded: FxHashMap<PathBuf, FxHashMap<u32, Vec<ForwardedAssertionSite>>>,
}

/// The supplied target belongs to one incoming call and one parameter invocation.
#[derive(Debug)]
pub(crate) struct ForwardedAssertionSite {
    pub(crate) site: ResolvedCallSite,
    pub(crate) require_all_targets: bool,
}

impl DepGraph {
    pub(crate) fn forwarded_assertion_sites(&self, site: &ResolvedCallSite) -> &[ForwardedAssertionSite] {
        self.assertion_call_sites.forwarded
            .get(&site.file)
            .and_then(|calls| calls.get(&site.offset))
            .map_or(&[], Vec::as_slice)
    }
}
