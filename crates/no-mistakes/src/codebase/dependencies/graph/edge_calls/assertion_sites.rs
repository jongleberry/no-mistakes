impl DepGraph {
    pub(crate) fn assertion_call_sites(&self) -> &[ResolvedCallSite] {
        &self.assertion_call_sites.sites
    }
}

impl ResolvedCallSite {
    fn unresolved_inline_accessor(
        path: &Path,
        call: &crate::codebase::dependencies::extract::UnknownCall,
    ) -> Self {
        Self {
            file: path.to_path_buf(),
            caller: call.caller.clone(),
            caller_id: call.caller_id,
            line: call.line,
            offset: call.offset,
            invocation: call.invocation,
            source_callee: if call.invocation == InvocationKind::Get {
                Self::INLINE_GETTER.to_string()
            } else {
                Self::INLINE_SETTER.to_string()
            },
            target: ResolvedCallTarget::Unknown,
            alternatives: Vec::new(),
            returned_from: Vec::new(),
            typed_from: Vec::new(),
            returned_member_from: Vec::new(),
            target_node: None,
        }
    }

    const INLINE_GETTER: &str = "<inline getter>";
    const INLINE_SETTER: &str = "<inline setter>";

    pub(crate) fn is_unresolved_inline_accessor(&self) -> bool {
        matches!(
            (self.invocation, self.source_callee.as_str()),
            (InvocationKind::Get, Self::INLINE_GETTER) | (InvocationKind::Set, Self::INLINE_SETTER)
        )
    }

    pub(crate) fn in_conditional_parameters(&self, facts: &TsFileFacts) -> bool {
        self.caller_id
            .and_then(|owner| facts.value_flow.formal_parameter_spans.get(&owner))
            .is_some_and(|&(start, end)| (start..end).contains(&self.offset))
    }
}

// Factory and returned calls can share a start offset. Match the callee
// spelling used by the value-call index as well as the invocation kind.
type CalleeDefaults = FxHashMap<String, Vec<(usize, bool)>>;
type AssertionDefaults = FxHashMap<PathBuf, FxHashMap<(u32, InvocationKind), CalleeDefaults>>;

#[derive(Default)]
struct AssertionCallSites {
    defaults: AssertionDefaults,
    sites: Vec<ResolvedCallSite>,
    forwarded: FxHashMap<PathBuf, FxHashMap<(u32, InvocationKind), Vec<ForwardedAssertionSite>>>,
    inputs: AssertionInputs,
    parameter_invocations: FxHashMap<PathBuf, FxHashMap<u32, ForwardedAssertionSite>>,
}

/// A member can execute multiple defaults, including non-callback calls.
/// Keep their argument decisions with the projections for this member.
#[derive(Debug, Default, PartialEq, Eq, Hash)]
pub(crate) struct AssertionMember {
    pub(crate) projections: Vec<ForwardedAssertionSite>,
    pub(crate) defaults: Vec<(usize, bool)>,
}

/// The supplied target belongs to one incoming call and one parameter invocation.
#[derive(Debug, PartialEq, Eq, Hash)]
pub(crate) struct ForwardedAssertionSite {
    pub(crate) site: ResolvedCallSite,
    pub(crate) table_members: Option<Vec<AssertionMember>>,
    pub(crate) failed_sources: std::collections::BTreeSet<PathBuf>,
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
    Failed(std::collections::BTreeSet<PathBuf>),
    Parameter(usize),
    Callable(Box<ForwardedAssertionSite>),
}

impl AssertionInput {
    pub(crate) fn callable(&self) -> Option<&ForwardedAssertionSite> {
        match self {
            Self::Callable(projected) => Some(projected),
            _ => None,
        }
    }

    pub(crate) fn has_table_members(&self) -> bool {
        self.callable()
            .and_then(|p| p.table_members.as_ref())
            .is_some_and(|m| !m.is_empty())
    }

    pub(crate) fn proves(&self, site: &ResolvedCallSite) -> bool {
        let Self::Callable(projected) = self else { return false };
        if projected.table_members.is_some() || site.has_unknown_target() || site.targets().is_empty() {
            return false;
        }
        let (target, node) = (&projected.site.target, &projected.site.target_node);
        site.targets().all(|candidate| match node {
            Some(node) => candidate.node == Some(node),
            None => target.as_known() == Some(candidate.target),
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

impl DepGraph {
    pub(crate) fn assertion_defaults(&self, site: &ResolvedCallSite) -> &[(usize, bool)] {
        self.assertion_call_sites.defaults.get(&site.file)
            .and_then(|calls| calls.get(&(site.offset, site.invocation)))
            .and_then(|callees| callees.get(&site.source_callee))
            .map_or(&[], Vec::as_slice)
    }
}

impl ResolvedCallSite {
    pub(crate) fn direct_initializer_slot(&self, facts: &TsFileFacts) -> Option<usize> {
        facts.value_flow.initializers.get(&self.caller_id?)?.iter()
            .find(|init| init.direct_call == Some(self.offset) && self.invocation == InvocationKind::Call)
            .map(|init| init.slot)
    }

    /// False bypasses the entire initializer, including source prerequisites.
    /// True proves only the direct call, never a nested conditional arm.
    pub(crate) fn callback_execution(&self, facts: &TsFileFacts, defaults: &[(usize, bool)]) -> Option<bool> {
        if self.in_conditional_parameters(facts) {
            self.initializer_execution(facts, defaults)
        } else {
            Some(true)
        }
    }

    pub(crate) fn initializer_execution(
        &self, facts: &TsFileFacts, defaults: &[(usize, bool)],
    ) -> Option<bool> {
        let init = facts.value_flow.initializers.get(&self.caller_id?)?
            .iter().find(|init| init.span.contains(&self.offset))?;
        let (_, runs) = defaults.iter().find(|(slot, _)| *slot == init.slot)?;
        if !runs {
            return Some(false);
        }
        (init.direct_call == Some(self.offset) && self.invocation == InvocationKind::Call)
            .then_some(true)
    }
}
