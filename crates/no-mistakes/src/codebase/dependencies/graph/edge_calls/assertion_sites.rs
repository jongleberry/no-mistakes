impl DepGraph {
    pub(crate) fn assertion_call_sites(&self) -> &[ResolvedCallSite] {
        &self.assertion_call_sites.sites
    }
}

#[derive(Default)]
struct AssertionCallSites {
    sites: Vec<ResolvedCallSite>,
    forwarded: FxHashMap<PathBuf, FxHashMap<(u32, InvocationKind), Vec<ForwardedAssertionSite>>>,
    inputs: AssertionInputs,
    parameter_invocations: FxHashMap<PathBuf, FxHashMap<u32, ForwardedAssertionSite>>,
}

/// The supplied target belongs to one incoming call and one parameter invocation.
#[derive(Debug, PartialEq, Eq, Hash)]
pub(crate) struct ForwardedAssertionSite {
    pub(crate) site: ResolvedCallSite,
    pub(crate) table_members: Option<Vec<Vec<ForwardedAssertionSite>>>,
    pub(crate) canonical_parameter: Option<usize>,
}

impl DepGraph {
    pub(crate) fn forwarded_assertion_sites(
        &self,
        site: &ResolvedCallSite,
    ) -> &[ForwardedAssertionSite] {
        self.assertion_call_sites
            .forwarded
            .get(&site.file)
            .and_then(|calls| calls.get(&(site.offset, site.invocation)))
            .map_or(&[], Vec::as_slice)
    }
}

type AssertionInputs =
    FxHashMap<PathBuf, FxHashMap<(u32, InvocationKind), Vec<(usize, AssertionInput)>>>;

#[derive(PartialEq, Eq, Hash)]
pub(crate) enum AssertionInput {
    Parameter(usize),
    Callable(ResolvedCallTarget, Option<NodeId>),
}

impl AssertionInput {
    pub(crate) fn proves(&self, site: &ResolvedCallSite) -> bool {
        let Self::Callable(target, node) = self else {
            return false;
        };
        !site.has_unknown_target()
            && !site.targets().is_empty()
            && site.targets().all(|candidate| {
                if let Some(node) = node {
                    candidate.node == Some(node)
                } else {
                    target.as_known() == Some(candidate.target)
                }
            })
    }
}

impl DepGraph {
    pub(crate) fn assertion_inputs(&self, site: &ResolvedCallSite) -> &[(usize, AssertionInput)] {
        self.assertion_call_sites
            .inputs
            .get(&site.file)
            .and_then(|calls| calls.get(&(site.offset, site.invocation)))
            .map_or(&[], Vec::as_slice)
    }

    pub(crate) fn assertion_parameter_invocation(
        &self,
        site: &ResolvedCallSite,
    ) -> Option<&ForwardedAssertionSite> {
        self.assertion_call_sites
            .parameter_invocations
            .get(&site.file)?
            .get(&site.offset)
            .filter(|projected| {
                projected.site.invocation == site.invocation
                    && projected.site.caller_id == site.caller_id
                    && projected.site.source_callee == site.source_callee
            })
    }
}
